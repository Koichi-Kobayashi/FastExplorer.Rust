//! 別プロセスのSTAでのみ利用する。Gitの作業ツリーを自前で走査せず、
//! WindowsのShellと、登録済みのアイコンオーバーレイに状態を問い合わせる。
use super::*;
use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::Path};
use windows::{
    Win32::{
        Foundation::{S_FALSE, S_OK},
        Storage::FileSystem::{GetFileAttributesW, INVALID_FILE_ATTRIBUTES},
        System::Registry::*,
    },
    core::{GUID, Interface, PWSTR, w},
};

struct Handler {
    identifier: IShellIconOverlayIdentifier,
    priority: i32,
    png: Arc<[u8]>,
    enabled: bool,
}

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

#[test]
fn cloud_resources_are_local_fixed_drive_icons() -> Result<()> {
    // テストプロセスではサードパーティのShell拡張を初期化しない。
    let apartment = ComApartment::initialize()?;
    let factory =
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? };
    let mut reader = Reader {
        handlers: Vec::new(),
        resources: Default::default(),
        refreshed: std::time::Instant::now(),
        factory,
        _apartment: apartment,
    };
    let icon = r"%SystemRoot%\System32\shell32.dll,3";
    let png = reader.resource(icon).expect("Windowsのフォルダーアイコン");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(Arc::ptr_eq(&png, &reader.resource(icon).unwrap()));
    for invalid in [
        r"\\server\icon.ico",
        r"icons\test.dll,0",
        r"C:\dir\..\icon.ico",
        r"C:\data.txt:icon.ico",
        r"C:\bad.txt",
    ] {
        assert!(reader.resource(invalid).is_none());
    }
    Ok(())
}

fn registered() -> Vec<GUID> {
    let mut ids = Vec::new();
    let mut raw = HKEY::default();
    // 読み取り専用。OSと同じビット数で登録されているプロバイダーだけを扱う。
    unsafe {
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE,w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\ShellIconOverlayIdentifiers"),None,KEY_READ,&mut raw).is_err(){return ids;}
        let key = Key(raw);
        for i in 0..256 {
            let mut name = [0u16; 256];
            let mut len = 255;
            if RegEnumKeyExW(
                key.0,
                i,
                Some(PWSTR(name.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
            .is_err()
            {
                break;
            }
            let mut value = [0u16; 64];
            let mut bytes = 126;
            if RegGetValueW(
                key.0,
                PCWSTR(name.as_ptr()),
                None,
                RRF_RT_REG_SZ,
                None,
                Some(value.as_mut_ptr().cast()),
                Some(&mut bytes),
            )
            .is_ok()
                && let Ok(id) = CLSIDFromString(PCWSTR(value.as_ptr()))
                && !ids.contains(&id)
            {
                ids.push(id);
            }
        }
    }
    ids
}

impl Handler {
    fn open(factory: &IWICImagingFactory, id: GUID) -> Option<Self> {
        // COMのラッパーはS_FALSEも成功とみなすため、ここではHRESULTを直接判別する。
        unsafe {
            let identifier: IShellIconOverlayIdentifier =
                CoCreateInstance(&id, None, CLSCTX_INPROC_SERVER).ok()?;
            let mut file = vec![0u16; 32768];
            let (mut index, mut flags, mut priority) = (0, 0, 0);
            let api = identifier.vtable();
            if (api.GetOverlayInfo)(
                identifier.as_raw(),
                PWSTR(file.as_mut_ptr()),
                file.len() as i32,
                &mut index,
                &mut flags,
            ) != S_OK
                || flags & 1 == 0
                || (api.GetPriority)(identifier.as_raw(), &mut priority) != S_OK
                || !(0..=100).contains(&priority)
            {
                return None;
            }
            let end = file.iter().position(|&v| v == 0)?;
            if !Path::new(&OsString::from_wide(&file[..end])).is_absolute() {
                return None;
            }
            let mut icon = HICON::default();
            ExtractIconExW(
                PCWSTR(file.as_ptr()),
                if flags & 2 == 0 { 0 } else { index },
                None,
                Some(&mut icon),
                1,
            );
            if icon.is_invalid() {
                return None;
            }
            let png = encode_icon(factory, Icon(icon)).ok()?;
            Some(Self {
                identifier,
                priority,
                png,
                enabled: true,
            })
        }
    }

    fn matches(&mut self, path: PCWSTR, attributes: u32) -> bool {
        if !self.enabled {
            return false;
        }
        // S_OK だけが一致。S_FALSE は正常な不一致。失敗した拡張は次の行から呼ばない。
        let status = unsafe {
            (self.identifier.vtable().IsMemberOf)(self.identifier.as_raw(), path, attributes)
        };
        self.enabled = status == S_OK || status == S_FALSE;
        status == S_OK
    }
}

pub struct Reader {
    handlers: Vec<Handler>,
    resources: std::collections::HashMap<String, Option<Arc<[u8]>>>,
    refreshed: std::time::Instant,
    factory: IWICImagingFactory,
    // Rustのフィールドは宣言順に破棄される。COMの解放は必ず最後。
    _apartment: ComApartment,
}

pub struct Picture {
    pub base: Arc<[u8]>,
    pub badge: Option<Arc<[u8]>>,
    pub shell_overlay: bool,
}

// 状態プロパティの画像参照で共有先へのアクセスやクラウドのダウンロードを起こさない。
// パスはローカル固定ドライブに限定し、親から順に再解析ポイントやプレースホルダーを除く。
fn resource_icon(reference: &str) -> Option<Icon> {
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Storage::FileSystem::*;
    if reference.is_empty() || reference.contains(['\0', '\r', '\n']) {
        return None;
    }
    let mut expanded = reference.to_owned();
    for key in [
        "SystemRoot",
        "windir",
        "SystemDrive",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "LocalAppData",
        "ProgramData",
    ] {
        let name = format!("%{key}%");
        if let Some(index) = expanded
            .to_ascii_lowercase()
            .find(&name.to_ascii_lowercase())
        {
            expanded.replace_range(index..index + name.len(), &std::env::var(key).ok()?);
        }
    }
    let mut file = wide(OsStr::new(&expanded));
    if file.len() > 260 || expanded.contains('%') {
        return None;
    }
    let index = unsafe { PathParseIconLocationW(PWSTR(file.as_mut_ptr())) };
    let path = std::path::PathBuf::from(OsString::from_wide(
        &file[..file.iter().position(|&c| c == 0)?],
    ));
    let location = path.to_str()?;
    if !path.is_absolute()
        || !location.as_bytes().first()?.is_ascii_alphabetic()
        || !location[1..].starts_with(":\\")
        || location[2..].contains([':', '/'])
        || !matches!(
            path.extension()?.to_str()?.to_ascii_lowercase().as_str(),
            "dll" | "exe" | "ico"
        )
    {
        return None;
    }
    let mut parts = path.ancestors().collect::<Vec<_>>();
    let root = wide(parts.pop()?.as_os_str());
    if unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) } != 3 {
        return None;
    }
    let blocked = FILE_ATTRIBUTE_REPARSE_POINT.0
        | FILE_ATTRIBUTE_OFFLINE.0
        | FILE_ATTRIBUTE_RECALL_ON_OPEN.0
        | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0;
    for parent in parts.into_iter().rev() {
        if parent.file_name()?.to_str()?.ends_with(['.', ' '])
            || parent.symlink_metadata().ok()?.file_attributes() & blocked != 0
        {
            return None;
        }
    }
    let mut icon = HICON::default();
    let hr =
        unsafe { SHDefExtractIconW(PCWSTR(file.as_ptr()), index, 0, Some(&mut icon), None, 32) };
    if icon.is_invalid() {
        return None;
    }
    (hr == S_OK).then_some(Icon(icon))
}

impl Reader {
    pub fn new() -> Result<Self> {
        let apartment = ComApartment::initialize()?;
        let factory =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? };
        let mut handlers = registered()
            .into_iter()
            .filter_map(|id| Handler::open(&factory, id))
            .collect::<Vec<_>>();
        handlers.sort_by_key(|h| h.priority);
        Ok(Self {
            handlers,
            resources: Default::default(),
            refreshed: std::time::Instant::now(),
            factory,
            _apartment: apartment,
        })
    }

    /// クラウド状態欄の追加アイコン。参照が同じ行では再度ファイルを開かない。
    pub fn resource(&mut self, reference: &str) -> Option<Arc<[u8]>> {
        if self.refreshed.elapsed().as_secs() >= 60 || self.resources.len() >= 128 {
            self.resources.clear();
            self.refreshed = std::time::Instant::now();
        }
        if let Some(cached) = self.resources.get(reference) {
            return cached.clone();
        }
        let image = resource_icon(reference).and_then(|icon| encode_icon(&self.factory, icon).ok());
        self.resources.insert(reference.to_owned(), image.clone());
        image
    }

    pub fn get(&mut self, path: &Path, large: bool) -> Option<Picture> {
        if !path.is_absolute() {
            return None;
        }
        let mut name = wide(path.as_os_str());
        // PathBufは区切り文字の混在を許すが、Shell拡張はWindows形式を要求する。
        for unit in &mut name {
            if *unit == u16::from(b'/') {
                *unit = u16::from(b'\\');
            }
        }
        let raw = PCWSTR(name.as_ptr());
        let mut info = SHFILEINFOW::default();
        let mut flags = SHGFI_ICON
            | if large {
                SHGFI_LARGEICON
            } else {
                SHGFI_SMALLICON
            }
            | SHGFI_SYSICONINDEX
            | SHGFI_ADDOVERLAYS
            | SHGFI_OVERLAYINDEX;
        // MAX_PATHを超えたときはShellの項目識別子を作って渡す。
        let result = unsafe {
            let mut pidl = std::ptr::null_mut();
            let key = if name.len() > 260 {
                SHParseDisplayName(raw, None, &mut pidl, 0, None).ok()?;
                if pidl.is_null() {
                    return None;
                }
                flags |= SHGFI_PIDL;
                PCWSTR(pidl.cast())
            } else {
                raw
            };
            let result = SHGetFileInfoW(
                key,
                Default::default(),
                Some(&mut info),
                size_of::<SHFILEINFOW>() as u32,
                flags,
            );
            if !pidl.is_null() {
                CoTaskMemFree(Some(pidl.cast()))
            }
            result
        };
        if info.hIcon.is_invalid() {
            return None;
        }
        let icon = Icon(info.hIcon);
        if result == 0 {
            return None;
        }
        let shell_overlay = (1..=15).contains(&((info.iIcon as u32) >> 24));
        // 詳細表示用の小さなアイコンを拡大すると縁がぼやける。
        // 大きな表示では同じシステム番号の高解像度版を試し、取れなければ元のHICONに戻る。
        let icon = if large {
            use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
            let overlay = if shell_overlay {
                (info.iIcon as u32 >> 24) << 8
            } else {
                0
            };
            let larger = unsafe {
                SHGetImageList::<IImageList>(SHIL_EXTRALARGE as i32).and_then(|list| {
                    list.GetIcon(info.iIcon & 0x00ff_ffff, ILD_TRANSPARENT.0 | overlay)
                })
            };
            larger
                .ok()
                .filter(|h| !h.is_invalid())
                .map(Icon)
                .unwrap_or(icon)
        } else {
            icon
        };
        let badge = if shell_overlay {
            None
        } else {
            let attributes = unsafe { GetFileAttributesW(raw) };
            if attributes == INVALID_FILE_ATTRIBUTES {
                return None;
            }
            self.handlers
                .iter_mut()
                .find_map(|h| h.matches(raw, attributes).then(|| h.png.clone()))
        };
        Some(Picture {
            base: encode_icon(&self.factory, icon).ok()?,
            badge,
            shell_overlay,
        })
    }
}
