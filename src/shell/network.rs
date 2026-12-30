//! 「ネットワーク」直下の機器と、サーバー直下の共有を区別する。
//! COMの参照とPIDLは列挙したSTA内に閉じ込め、画面には説明と識別子だけを渡す。
use super::*;
use crate::navigation::{NETWORK, Virtual, server_name, virtual_place};
use windows::{
    Win32::{
        Foundation::{E_INVALIDARG, ERROR_DUP_NAME, ERROR_NOT_FOUND, ERROR_TIMEOUT, PROPERTYKEY},
        Storage::EnhancedStorage::PKEY_Devices_CategoryIds,
        System::{
            Com::StructuredStorage::{
                PROPVARIANT, PropVariantGetElementCount, PropVariantGetStringElem,
            },
            Variant::{VT_BSTR, VT_LPWSTR, VT_VECTOR},
        },
    },
    core::{BSTR, Interface, PWSTR},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NetworkCategory {
    Computer,
    Scanner,
    Printer,
    Other,
    Multifunction,
    Share,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkItem {
    /// PCと共有はUNC。機器はShellの解析名で、ファイル名として扱わない。
    pub path: PathBuf,
    pub name: String,
    pub category: NetworkCategory,
}

impl NetworkItem {
    // NASなどのComputer分類にはUNCを持たない機器も含まれる。
    pub fn is_device(&self) -> bool {
        self.category != NetworkCategory::Share
            && virtual_place(&self.path) != Some(Virtual::Server)
    }

    pub fn is_valid_for(&self, folder: &Path) -> bool {
        let Some(path) = self.path.to_str() else {
            return false;
        };
        if self.name.trim().is_empty()
            || self.name.chars().any(char::is_control)
            || path.chars().any(char::is_control)
        {
            return false;
        }
        match virtual_place(folder) {
            Some(Virtual::Server) => {
                self.category == NetworkCategory::Share && is_share(folder, &self.path)
            }
            Some(Virtual::Network) => {
                self.category != NetworkCategory::Share
                    && if server_name(path).is_some() {
                        self.category != NetworkCategory::Other
                    } else {
                        device_identity(path)
                    }
            }
            _ => false,
        }
    }
}

// 受信した機器の識別子をURLや実行コマンドとして解釈しない。
// 起動時はこの形式チェックに加えてネットワーク直下のShell項目と再照合する。
fn device_identity(path: &str) -> bool {
    [
        r"::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\",
        r"shell:::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\",
        "uuid:",
        "urn:",
        r"SWD\",
        r"\\?\SWD#",
    ]
    .iter()
    .any(|prefix| {
        path.split_at_checked(prefix.len())
            .is_some_and(|(head, tail)| {
                head.eq_ignore_ascii_case(prefix) && !tail.trim().is_empty()
            })
    })
}

// WPFと同じくIDの完全一致または「.」で区切られた下位分類だけを採用する。
// 機器名は利用者が変更でき、言語でも変わるため判定に使わない。
fn classify(ids: &[String], server: bool) -> NetworkCategory {
    let has = |values: &[&str]| {
        ids.iter().any(|id| {
            values.iter().any(|value| {
                id.split_at_checked(value.len())
                    .is_some_and(|(head, tail)| {
                        head.eq_ignore_ascii_case(value)
                            && (tail.is_empty() || tail.starts_with('.'))
                    })
            })
        })
    };
    if has(&["MFP", "PrintFax.MFP"]) {
        NetworkCategory::Multifunction
    } else if has(&["Scanners", "Scanner", "Imaging.Scanner"]) {
        NetworkCategory::Scanner
    } else if has(&["Printers", "Printer", "PrintFax.Printer"]) {
        NetworkCategory::Printer
    } else if server || has(&["Computers", "Computer", "Storage.NAS"]) {
        NetworkCategory::Computer
    } else {
        NetworkCategory::Other
    }
}

fn take_string(text: PWSTR) -> Option<String> {
    if text.is_null() {
        return None;
    }
    // GetDisplayName / PropVariantGetStringElem が確保した文字列を1回だけ解放する。
    unsafe {
        let value = text.to_string().ok();
        CoTaskMemFree(Some(text.0.cast()));
        value
    }
}

fn category_ids(value: &PROPVARIANT) -> Vec<String> {
    if matches!(value.vt(), VT_BSTR | VT_LPWSTR) {
        return BSTR::try_from(value)
            .ok()
            .map(|s| s.to_string())
            .into_iter()
            .collect();
    }
    if value.vt().0 != (VT_VECTOR.0 | VT_LPWSTR.0) {
        return Vec::new();
    }
    unsafe {
        (0..PropVariantGetElementCount(value).min(256))
            .filter_map(|i| take_string(PropVariantGetStringElem(value, i).ok()?))
            .collect()
    }
}

fn category(child: &IShellItem, server: bool) -> NetworkCategory {
    // System.Devices.CategoryIds が空のプロバイダーではPNP-XのIDを参照する。
    const PNPX: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0x656a3bb3_ecc0_43fd_8477_4ae0404a96cd),
        pid: 0x3004,
    };
    if let Ok(details) = child.cast::<IShellItem2>() {
        for key in [PKEY_Devices_CategoryIds, PNPX] {
            if let Ok(value) = unsafe { details.GetProperty(&key) } {
                let ids = category_ids(&value);
                if !ids.is_empty() {
                    return classify(&ids, server);
                }
            }
        }
    }
    classify(&[], server)
}

fn describe(child: &IShellItem, folder: &Path, root: bool) -> Option<NetworkItem> {
    let mut path =
        take_string(unsafe { child.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING).ok()? })?;
    let server = server_name(&path).is_some();
    if root && !server && !device_identity(&path) {
        return None;
    }
    if server || !root {
        path = path.trim_end_matches(['/', '\\']).replace('/', "\\");
    }
    if !root && !is_share(folder, Path::new(&path)) {
        return None;
    }
    let name = unsafe { child.GetDisplayName(SIGDN_NORMALDISPLAY) }
        .ok()
        .and_then(take_string)
        .filter(|name| !name.trim().is_empty() && !name.chars().any(char::is_control))
        .unwrap_or_else(|| path.rsplit('\\').next().unwrap_or(&path).to_owned());
    let entry = NetworkItem {
        path: path.into(),
        name,
        category: if root {
            category(child, server)
        } else {
            NetworkCategory::Share
        },
    };
    entry.is_valid_for(folder).then_some(entry)
}

struct Pidl(*mut Common::ITEMIDLIST);
impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast())) }
    }
}

fn enumerate(
    folder: &Path,
    expired: impl Fn() -> bool,
    mut visit: impl FnMut(NetworkItem, IShellItem) -> Result<()>,
) -> Result<()> {
    let network = virtual_place(folder) == Some(Virtual::Network);
    children(folder, &expired, |child| {
        if let Some(entry) = describe(&child, folder, network)
            && !expired()
        {
            visit(entry, child)?;
        }
        Ok(())
    })
}

fn children(
    folder: &Path,
    expired: impl Fn() -> bool,
    mut visit: impl FnMut(IShellItem) -> Result<()>,
) -> Result<()> {
    if expired() {
        return Ok(());
    }
    unsafe {
        let (root, flags): (IShellItem, i32) = match virtual_place(folder) {
            // 機器は非フォルダーの場合がある。サーバーの下では共有フォルダーだけを要求する。
            Some(Virtual::Network) => (
                SHGetKnownFolderItem(&FOLDERID_NetworkFolder, KF_FLAG_DEFAULT, None)?,
                SHCONTF_FOLDERS.0 | SHCONTF_NONFOLDERS.0,
            ),
            Some(Virtual::Server) => {
                let path = folder.to_string_lossy().replace('/', "\\");
                (
                    item(Path::new(path.trim_end_matches('\\')))?,
                    SHCONTF_FOLDERS.0,
                )
            }
            _ => return Err(E_INVALIDARG.into()),
        };
        let parent: IShellFolder = root.BindToHandler(None, &BHID_SFObject)?;
        let mut items = None;
        parent
            .EnumObjects(HWND::default(), flags as u32, &mut items)
            .ok()?;
        // 空の一覧ではS_FALSEとnullが返る場合もある。
        let Some(items) = items else { return Ok(()) };
        let parent_id = Pidl(SHGetIDListFromObject(&root)?);
        while !expired() {
            let mut ids = [std::ptr::null_mut()];
            let mut count = 0;
            let status = items.Next(&mut ids, Some(&mut count));
            let id = Pidl(ids[0]);
            status.ok()?;
            if count == 0 || expired() {
                break;
            }
            if id.0.is_null() {
                return Err(E_INVALIDARG.into());
            }
            let child: IShellItem = SHCreateItemWithParent(Some(parent_id.0), &parent, id.0)?;
            visit(child)?;
        }
    }
    Ok(())
}

pub fn visit_network_entries(
    folder: &Path,
    expired: impl Fn() -> bool,
    mut visit: impl FnMut(NetworkItem) -> Result<()>,
) -> Result<()> {
    let _com = ComApartment::initialize()?;
    enumerate(folder, expired, |entry, _| visit(entry))
}

// 名前だけでは同名機器を区別できない。重複や別の機能への差し替えも拒否する。
fn match_device<T>(
    selected: &NetworkItem,
    found: &mut Option<T>,
    current: &NetworkItem,
    item: T,
) -> Result<()> {
    // Pathの比較では末尾の区切りなどが正規化されるため、識別子を直接照合する。
    if selected.path.as_os_str() == current.path.as_os_str() {
        if found.is_some() {
            return Err(ERROR_DUP_NAME.to_hresult().into());
        }
        if selected.name != current.name || selected.category != current.category {
            return Err(ERROR_NOT_FOUND.to_hresult().into());
        }
        *found = Some(item);
    }
    Ok(())
}

/// ユーザーが機器を開いたときだけ、列挙し直した項目の既定動作をSTA上で実行する。
pub fn open_network_device(selected: &NetworkItem, expired: impl Fn() -> bool) -> Result<()> {
    let root = Path::new(NETWORK);
    if !selected.is_device() || !selected.is_valid_for(root) {
        return Err(E_INVALIDARG.into());
    }
    if expired() {
        return Err(ERROR_TIMEOUT.to_hresult().into());
    }
    let _com = ComApartment::initialize()?;
    let mut found = None;
    enumerate(root, &expired, |entry, item| {
        match_device(selected, &mut found, &entry, item)
    })?;
    if expired() {
        return Err(ERROR_TIMEOUT.to_hresult().into());
    }
    let Some(item) = found else {
        return Err(ERROR_NOT_FOUND.to_hresult().into());
    };
    unsafe {
        let id = Pidl(SHGetIDListFromObject(&item)?);
        if id.0.is_null() || ILGetSize(Some(id.0)) < 3 {
            return Err(E_INVALIDARG.into());
        }
        // 解析名は渡さない。PIDLを解放する前にShellへの引き渡しを終える。
        let mut execute = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_IDLIST | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            lpIDList: id.0.cast(),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        if expired() {
            return Err(ERROR_TIMEOUT.to_hresult().into());
        }
        ShellExecuteExW(&mut execute)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use NetworkCategory::*;
    use windows::Win32::System::Com::StructuredStorage::InitPropVariantFromStringVector;

    fn entry(path: &str, category: NetworkCategory) -> NetworkItem {
        NetworkItem {
            path: path.into(),
            name: "同じ名前".into(),
            category,
        }
    }

    #[test]
    #[ignore = "Windowsのネットワーク直下の分類件数だけを照合する"]
    fn native_network_category_counts() -> Result<()> {
        // 名前や識別子を記録しない。個々の機器の起動や共有先の列挙は行わない。
        let _com = ComApartment::initialize()?;
        let root = Path::new(NETWORK);
        let mut raw = 0;
        let mut counts = std::collections::BTreeMap::new();
        let mut excluded = 0;
        children(
            root,
            || false,
            |child| {
                raw += 1;
                if let Some(entry) = describe(&child, root, true) {
                    assert!(entry.is_valid_for(root));
                    assert_ne!(entry.category, Share);
                    *counts.entry(entry.category).or_insert(0) += 1;
                } else {
                    excluded += 1;
                }
                Ok(())
            },
        )?;
        eprintln!("Windows Shell {raw} 件、除外 {excluded} 件、分類 {counts:?}");
        assert_eq!(raw, excluded + counts.values().sum::<i32>());
        Ok(())
    }

    #[test]
    fn classifies_windows_ids_with_wpf_precedence_and_token_boundaries() {
        for (id, expected) in [
            ("Computers.Server", Computer),
            ("Computer", Computer),
            ("Storage.NAS", Computer),
            ("Imaging.Scanner", Scanner),
            ("Scanners", Scanner),
            ("Scanner.X", Scanner),
            ("Printers", Printer),
            ("Printer", Printer),
            ("printfax.PRINTER.Laser", Printer),
            ("PrintFax.MFP", Multifunction),
            ("MFP", Multifunction),
            ("NetworkInfrastructure.Router", Other),
            ("PrinterName", Other),
            ("X.Printer", Other),
        ] {
            assert_eq!(classify(&[id.into()], false), expected, "{id}");
        }
        let ids = ["Printer".into(), "Scanners".into(), "MFP".into()];
        assert_eq!(classify(&ids, true), Multifunction);
        assert_eq!(classify(&ids[..2], true), Scanner);
        assert_eq!(classify(&[], true), Computer);
        assert_eq!(classify(&[], false), Other);
    }

    #[test]
    fn reads_single_and_vector_category_properties() {
        let ids = unsafe {
            InitPropVariantFromStringVector(Some(&[w!("PrintFax.Printer"), w!("MFP")])).unwrap()
        };
        assert_eq!(category_ids(&ids), ["PrintFax.Printer", "MFP"]);
        assert_eq!(
            category_ids(&PROPVARIANT::from("Storage.NAS")),
            ["Storage.NAS"]
        );
        assert!(category_ids(&PROPVARIANT::default()).is_empty());
        assert!(category_ids(&PROPVARIANT::from(43u32)).is_empty());
    }

    #[test]
    fn namespace_separates_devices_from_unc_navigation() {
        let root = Path::new(NETWORK);
        let server = Path::new(r"\\server");
        let share = entry(r"\\SERVER\資料", Share);
        assert!(share.is_valid_for(server));
        assert!(!share.is_valid_for(root));
        assert!(!share.is_device());
        let unc = entry(r"\\server", Computer);
        assert!(unc.is_valid_for(root));
        assert!(!unc.is_device());
        let nas = entry("uuid:nas", Computer);
        assert!(nas.is_valid_for(root));
        assert!(nas.is_device());
        assert!(!nas.is_valid_for(server));
        let shell = entry(
            r"::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\uuid:scanner",
            Scanner,
        );
        assert!(shell.is_valid_for(root));
        assert!(shell.is_device());
        for path in [
            r"C:\tool.exe",
            r"\\server\share",
            "shell:RecycleBinFolder",
            "https://example.org",
            "../bad",
            "uuid:",
            "uuid:a\0b",
            r"\\?\C:\bad",
            "",
        ] {
            assert!(!entry(path, Other).is_valid_for(root), "{path}");
        }
        assert!(!entry("uuid:printer", Share).is_valid_for(root));
        assert!(!entry("uuid:printer", Share).is_valid_for(server));
        assert!(!entry(r"\\server", Other).is_valid_for(root));
        assert!(
            !NetworkItem {
                name: "\n".into(),
                ..nas
            }
            .is_valid_for(root)
        );
    }

    #[test]
    fn only_a_unique_fresh_identity_with_matching_metadata_can_be_opened() {
        let target = entry("uuid:1", Scanner);
        let mut found = None;
        match_device(&target, &mut found, &entry("uuid:2", Scanner), 1).unwrap();
        match_device(&target, &mut found, &entry("uuid:1/", Scanner), 2).unwrap();
        assert!(found.is_none());
        assert!(match_device(&target, &mut found, &entry("uuid:1", Printer), 3).is_err());
        assert!(found.is_none());
        match_device(&target, &mut found, &target, 4).unwrap();
        assert_eq!(found, Some(4));
        assert!(match_device(&target, &mut found, &target, 5).is_err());
        // 期限切れならCOMやネットワークに触れる前に戻る。
        assert_eq!(
            open_network_device(&target, || true).unwrap_err().code(),
            ERROR_TIMEOUT.to_hresult()
        );
    }
}
