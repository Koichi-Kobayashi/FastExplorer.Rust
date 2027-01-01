//! Windowsとの連携処理。既知のフォルダー、既定アプリ、ファイル操作、クリップボードを扱う。

mod cloud_places;
pub mod drop_data;
pub mod menu;
mod network;
pub use network::{NetworkCategory, NetworkItem, open_network_device, visit_network_entries};
mod onedrive;
pub mod picker;
pub mod recycle;
pub mod rename;
pub mod shortcut;
pub mod terminal;
mod transferred;
use crate::entries::wide;
use std::{
    ffi::OsString,
    fs, io,
    os::windows::ffi::OsStringExt,
    path::{Component, Path, PathBuf},
};
pub use transferred::{Receipt, SourceCheck, TransferIssues, TransferProgress, TransferStage};
use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
        Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives},
        System::{
            Com::*,
            DataExchange::*,
            Memory::*,
            Ole::{CF_HDROP, CF_UNICODETEXT},
        },
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{GUID, PCWSTR, Result, w},
};

pub struct Place {
    pub cloud: bool,
    pub capacity: Option<(u64, u64)>,
    pub label: String,
    pub path: PathBuf,
    pub network: bool,
}

pub fn places() -> Vec<Place> {
    // ドキュメントやダウンロードの実際の保存先は、ユーザーごとにWindowsへ問い合わせる。
    let known = [
        ("ユーザーフォルダー", FOLDERID_Profile),
        ("デスクトップ", FOLDERID_Desktop),
        ("ダウンロード", FOLDERID_Downloads),
        ("ドキュメント", FOLDERID_Documents),
        ("ピクチャ", FOLDERID_Pictures),
        ("ミュージック", FOLDERID_Music),
        ("ビデオ", FOLDERID_Videos),
    ];
    let mut places: Vec<_> = known
        .into_iter()
        .filter_map(|(label, id)| {
            known_path(&id).ok().map(|path| Place {
                cloud: false,
                capacity: None,
                label: label.into(),
                path,
                network: false,
            })
        })
        .chain(onedrive::detect())
        .collect();
    cloud_places::add_photos(&mut places);
    places
}

// ドライブ名も空き容量と同じワーカーで取得する。ラベル未設定ならドライブ文字を残す。
fn volume_name(root: &[u16]) -> Option<String> {
    let mut buffer = [0; 261];
    // root は末尾が NUL のドライブのルートパス。出力先の長さはスライスから渡される。
    unsafe {
        windows::Win32::Storage::FileSystem::GetVolumeInformationW(
            PCWSTR(root.as_ptr()),
            Some(&mut buffer),
            None,
            None,
            None,
            None,
        )
    }
    .ok()?;
    let len = buffer.iter().position(|&c| c == 0)?;
    (len != 0).then(|| String::from_utf16_lossy(&buffer[..len]))
}

pub fn drives() -> Vec<Place> {
    // 割り当て済みのドライブ文字だけを取得する。この時点では各ドライブの中身を読まない。
    let mask = unsafe { GetLogicalDrives() };
    (0..26)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| {
            let label = format!("{}:", char::from(b'A' + i));
            let path = PathBuf::from(format!("{label}\\"));
            // DRIVE_REMOTE = 4。ドライブの種類もワーカー上でまとめて取得する。
            let root = wide(path.as_os_str());
            let kind = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
            let network = kind == 4;
            // 空き容量は固定ディスクだけを対象にする。未接続の共有先や光学ドライブを起こさない。
            let (mut free, mut total) = (0, 0);
            let capacity = if kind == 3
                && unsafe {
                    windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
                        PCWSTR(root.as_ptr()),
                        Some(&mut free),
                        Some(&mut total),
                        None,
                    )
                }
                .is_ok()
                && total > 0
            {
                Some((free, total))
            } else {
                None
            };
            // ネットワークやメディア待ちのドライブは名前の取得で起こさない。
            let label = if kind == 3
                && let Some(name) = volume_name(&root)
            {
                format!("{name} ({label})")
            } else {
                label
            };
            Place {
                capacity,
                cloud: false,
                label,
                path,
                network,
            }
        })
        .collect()
}

/// ダウンロードの移動先はユーザーごとに異なる。列挙ワーカーでWindowsに問い合わせる。
pub fn is_downloads(path: &Path) -> bool {
    known_path(&FOLDERID_Downloads).is_ok_and(|p| p == path)
}

fn known_path(id: &GUID) -> Result<PathBuf> {
    // Windowsが確保した文字列をRust側にコピーし、元のメモリは対応するAPIで解放する。
    unsafe {
        let value = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None)?;
        let path = PathBuf::from(OsString::from_wide(value.as_wide()));
        CoTaskMemFree(Some(value.0.cast()));
        Ok(path)
    }
}

#[derive(Clone, Copy)]
pub enum NewItem {
    Folder,
    TextFile,
}

impl NewItem {
    /// 作成に成功した名前を返す。一覧の再読み込み後に同じ項目を選択するために使う。
    pub fn create(self, parent: &Path) -> io::Result<OsString> {
        self.create_open(parent).map(|(name, _)| name)
    }

    /// 作成したファイルのハンドルを呼び出し側に渡す。パスを開き直さずに識別子を取得できる。
    pub fn create_exact(self, path: &Path) -> io::Result<Option<fs::File>> {
        match self {
            Self::Folder => fs::create_dir(path).map(|()| None),
            Self::TextFile => fs::File::create_new(path).map(Some),
        }
    }

    pub fn create_open(self, parent: &Path) -> io::Result<(OsString, Option<fs::File>)> {
        self.create_localized(parent, self.default_stem())
    }

    pub fn default_stem(self) -> &'static str {
        match self {
            Self::Folder => "新しいフォルダー",
            Self::TextFile => "新しいテキスト ドキュメント",
        }
    }

    /// 翻訳されるのは名前だけ。拡張子と連番は共通で、作成前に名前を検証する。
    pub fn create_localized(
        self,
        parent: &Path,
        stem: &str,
    ) -> io::Result<(OsString, Option<fs::File>)> {
        validate_name(stem)?;
        let extension = if matches!(self, Self::Folder) {
            ""
        } else {
            ".txt"
        };
        for number in 0..=u32::MAX {
            let name = if number == 0 {
                format!("{stem}{extension}")
            } else {
                format!("{stem} ({number}){extension}")
            };
            let path = parent.join(&name);
            // 存在確認と作成の間に別のアプリが同名のファイルを作ることがある。
            // create_new と create_dir は既存の項目を上書きせずに失敗する。
            match self.create_exact(&path) {
                Ok(file) => return Ok((name.into(), file)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                // Windowsでは同名のフォルダーがあるとファイル作成がアクセス拒否になる場合がある。
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied && path.is_dir() => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::other("使用できる名前が見つかりませんでした"))
    }
}

/// 画面から依頼されるファイル操作。結果はステータス欄に表示できる形で返す。
pub enum Operation {
    Terminal(PathBuf),
    Open(PathBuf),
    CopyPath(PathBuf),
    Clipboard(Vec<PathBuf>, bool),
    Paste(PathBuf),
    CopyTo(Vec<PathBuf>, PathBuf, bool),
    Rename(PathBuf, String),
    NewFolder(PathBuf, String),
    Recycle(Vec<PathBuf>),
}

impl Operation {
    pub fn run(self) -> std::result::Result<(), String> {
        match self {
            Self::Open(path) => open(&path),
            Self::Terminal(path) => {
                terminal::open(&path).map_err(|e| format!("ターミナルを開けませんでした（{e}）"))
            }
            Self::CopyPath(path) => clipboard_path(&path).map_err(|e| e.to_string()),
            Self::Clipboard(paths, cut) => clipboard_write(&paths, cut).map_err(|e| e.to_string()),
            Self::Paste(destination) => {
                let (paths, cut, sequence) = clipboard_read().map_err(|e| e.to_string())?;
                if paths.is_empty() {
                    return Err("クリップボードにファイルがありません".into());
                }
                Self::CopyTo(paths, destination, cut).run()?;
                if cut {
                    complete_cut(sequence);
                }
                Ok(())
            }
            Self::CopyTo(paths, destination, cut) => transfer(&paths, &destination, cut, false),
            Self::Rename(path, name) => {
                validate_name(&name).map_err(|e| e.to_string())?;
                let path = std::path::absolute(&path).map_err(|e| rename_error(&path, e))?;
                let target = path.with_file_name(name);
                rename::open(&path)
                    .and_then(|file| rename::rename_handle(&file, &target))
                    .map_err(|e| rename_error(&path, e))
            }
            Self::NewFolder(parent, name) => {
                validate_name(&name).map_err(|e| e.to_string())?;
                fs::create_dir(parent.join(name)).map_err(|e| e.to_string())
            }
            Self::Recycle(paths) => with_file_operation(
                FOFX_RECYCLEONDELETE | FOF_ALLOWUNDO | FOF_WANTNUKEWARNING,
                |operation| unsafe {
                    for path in &paths {
                        operation.DeleteItem(&item(path)?, None)?;
                    }
                    Ok(())
                },
            ),
        }
    }
}

// 先に存在を調べても、実際の変更までに他のアプリが同じ名前で作成することがある。
// Windowsに一度で処理を依頼し、上書きも衝突時の自動採番も許可しない。
pub fn move_without_replace(source: &Path, target: &Path) -> Result<()> {
    use windows::{
        Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW},
        core::HSTRING,
    };
    unsafe {
        MoveFileExW(
            &HSTRING::from(source.as_os_str()),
            &HSTRING::from(target.as_os_str()),
            MOVE_FILE_FLAGS(0),
        )
    }
}

pub fn rename_error(path: &Path, error: io::Error) -> String {
    // OpenOptions は Win32 の番号、windows クレートは HRESULT を返す。
    let Some(code) = error.raw_os_error().map(|code| code as u32) else {
        return error.to_string();
    };
    if !matches!(code >> 16, 0 | 0x8007) {
        return format!("名前を変更できませんでした。{error}");
    }
    match code & 0xffff {
        32 => "ほかのアプリで使用中です。閉じてから再試行してください。".into(),
        33 => "ロックされています。解除後に再試行してください。".into(),
        5 if path.is_dir() => {
            "フォルダーへのアクセスが拒否されました。中のファイルが使用中でないか確認してください。"
                .into()
        }
        5 => "名前を変更する権限がありません。".into(),
        80 | 183 => "同じ名前のファイルまたはフォルダーが既に存在します。".into(),
        2 | 3 => "名前を変更する項目が見つかりません。".into(),
        206 => "パスまたはファイル名が長すぎます。".into(),
        123 | 161 | 267 => "パスが無効です。".into(),
        51 | 53 | 54 | 58 | 59 | 64 | 67 | 1201 | 1222 | 1231 | 1232 => {
            format!("ネットワーク接続を確認してください。{error}")
        }
        _ => format!("名前を変更できませんでした。{error}"),
    }
}

/// 一時フォルダーに作ったファイルやディレクトリを、空いている名前で公開する。
pub fn publish_unique(
    source: &Path,
    parent: &Path,
    stem: OsString,
    suffix: &str,
) -> io::Result<OsString> {
    publish_numbered(source, parent, stem, suffix, 1)
}

/// 同一フォルダーでの「 - コピー」は無番号が1件目。既存の書庫などは (1) から採番する。
pub fn publish_numbered(
    source: &Path,
    parent: &Path,
    stem: OsString,
    suffix: &str,
    first_number: u16,
) -> io::Result<OsString> {
    for n in 0u32..10_000 {
        let mut name = stem.clone();
        if n > 0 {
            name.push(format!(" ({})", n - 1 + u32::from(first_number)));
        }
        name.push(suffix);
        validate_name(
            name.to_str()
                .ok_or_else(|| io::Error::other("出力名を変換できません"))?,
        )?;
        let target = parent.join(&name);
        if publish_staged(&target, || move_without_replace(source, &target))? {
            return Ok(name);
        }
    }
    Err(io::Error::other("空いている出力名が見つかりません"))
}

// 展開直後など、一時ファイルを他のプロセスが短時間開いている場合に備える。
// 呼び出し元はワーカーのみ。移動は毎回上書き禁止とし、衝突したら次の候補に進む。
fn publish_staged(target: &Path, mut attempt: impl FnMut() -> Result<()>) -> io::Result<bool> {
    use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION};

    let mut delays = [10, 30, 60, 100].into_iter();
    loop {
        let Err(error) = attempt() else {
            return Ok(true);
        };
        if target.try_exists()? {
            return Ok(false);
        }
        let code = error.code();
        if (code == ERROR_ACCESS_DENIED.to_hresult()
            || code == ERROR_SHARING_VIOLATION.to_hresult())
            && let Some(ms) = delays.next()
        {
            std::thread::sleep(std::time::Duration::from_millis(ms));
            continue;
        }
        return Err(io::Error::other(error));
    }
}

#[test]
fn retry_publish_respects_new_collision() -> io::Result<()> {
    use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION};
    let dir = tempfile::tempdir()?;
    let target = dir.path().join("output");
    let mut attempts = 0;
    assert!(publish_staged(&target, || {
        attempts += 1;
        match attempts {
            1 => Err(ERROR_ACCESS_DENIED.to_hresult().into()),
            2 => Err(ERROR_SHARING_VIOLATION.to_hresult().into()),
            _ => Ok(()),
        }
    })?);
    assert_eq!(attempts, 3);
    let source = dir.path().join("source");
    fs::write(&source, "NEW")?;
    attempts = 0;
    assert!(!publish_staged(&target, || {
        attempts += 1;
        if attempts == 1 {
            return Err(ERROR_SHARING_VIOLATION.to_hresult().into());
        }
        fs::write(&target, "KEEP").unwrap();
        move_without_replace(&source, &target)
    })?);
    assert_eq!(attempts, 2);
    assert_eq!(fs::read(&target)?, b"KEEP");
    assert_eq!(fs::read(&source)?, b"NEW");
    Ok(())
}

pub fn validate_name(name: &str) -> io::Result<()> {
    let invalid = |message| io::Error::new(io::ErrorKind::InvalidInput, message);
    if name.trim().is_empty() {
        return Err(invalid("名前を入力してください"));
    }
    if name.ends_with(['.', ' ']) {
        return Err(invalid("名前の末尾にピリオドや空白は使えません"));
    }
    // NTFSの上限はUTF-16で255単位。絵文字の中には2単位使うものがある。
    if name.encode_utf16().count() > 255 {
        return Err(invalid("名前が長すぎます。短い名前に変更してください"));
    }
    // 拡張子を付けてもWindowsの予約名は使えない。例として CON.txt や LPT1 がある。
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    let port_number = stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"));
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || matches!(
        port_number,
        Some("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
    ) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Windowsの予約名は使用できません",
        ));
    }
    let mut parts = Path::new(name).components();
    if matches!(parts.next(), Some(Component::Normal(_)))
        && parts.next().is_none()
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && !name.chars().any(char::is_control)
    {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "名前に使用できない文字があります",
        ))
    }
}

pub(crate) struct ComApartment;
impl ComApartment {
    pub(crate) fn initialize() -> Result<Self> {
        // COMはWindowsの機能を呼び出す仕組み。利用するスレッドごとに初期化し、Dropで終了する。
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        Ok(Self)
    }
}
impl Drop for ComApartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

// Shell は短い 8.3 形式のパスを長い表記に展開することがある。
// 宛先と完了通知の両方を同じ方法で取り出して比較する。
fn item_path(item: &IShellItem) -> Option<PathBuf> {
    unsafe {
        let value = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        if value.is_null() {
            return None;
        }
        let path = PathBuf::from(OsString::from_wide(value.as_wide()));
        CoTaskMemFree(Some(value.0.cast()));
        Some(path)
    }
}

fn item(path: &Path) -> Result<IShellItem> {
    // APIに渡すパスは末尾に0を付け、呼び出しが終わるまでメモリ上に残す。
    unsafe { SHCreateItemFromParsingName(PCWSTR(wide(path.as_os_str()).as_ptr()), None) }
}

/// WPF版と同じ順序で、アプリ内の履歴を優先し、残りをクイックアクセスから補う。
/// 共有先の確認を伴うためワーカー上でだけ呼ぶ。Shellから得たパスは保存しない。
pub fn recent_files(
    history: Vec<PathBuf>,
    include_windows: bool,
    cancelled: impl Fn() -> bool,
) -> Vec<PathBuf> {
    let mut result = Vec::<PathBuf>::new();
    let mut seen = std::collections::HashSet::new();
    let mut add = |path: PathBuf| {
        if path.is_absolute()
            && seen.insert(path.to_string_lossy().to_lowercase())
            && path.is_file()
        {
            result.push(path);
        }
        result.len() >= 10
    };
    for path in history {
        if cancelled() || add(path) {
            return result;
        }
    }
    if include_windows && !cancelled() {
        // Shellが使えない環境ではアプリ内の履歴だけを返す。
        let _ = quick_access(&cancelled, add);
    }
    result
}

/// Windowsの「ネットワーク」または指定されたPCの直下だけを列挙する。
/// 共有へのログインやドライブの割り当てはアプリから行わない。
pub fn network_items(folder: &Path, expired: impl Fn() -> bool) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    visit_network_items(folder, expired, |path| {
        found.push(path);
        Ok(())
    })?;
    found.sort_unstable();
    found.dedup();
    Ok(found)
}

/// 途中で接続が止まっても、それまでに取得したPCと共有を呼び出し側に残す。
pub fn visit_network_items(
    folder: &Path,
    expired: impl Fn() -> bool,
    mut visit: impl FnMut(PathBuf) -> Result<()>,
) -> Result<()> {
    // 従来のパス専用APIに機器の仮想識別子が混ざらないようにする。
    visit_network_entries(folder, expired, |entry| {
        if !entry.is_device() {
            visit(entry.path)?;
        }
        Ok(())
    })
}

pub fn is_share(server: &Path, path: &Path) -> bool {
    let (Some(host), Some(item)) = (server.to_str(), path.to_str()) else {
        return false;
    };
    let Some((pc, share)) = item.trim_end_matches('\\').rsplit_once('\\') else {
        return false;
    };
    crate::navigation::server_name(host).is_some_and(|name| {
        crate::navigation::server_name(pc).is_some_and(|other| name.eq_ignore_ascii_case(other))
    }) && !matches!(share, "" | "." | "..")
        && !share.contains(['/', ':'])
        && !share.chars().any(char::is_control)
}

#[test]
fn shell_results_must_be_shares_on_the_selected_host() {
    let valid = |s: &str| is_share(Path::new(r"\\Example"), Path::new(s));
    assert!(valid(r"\\example\共有\"));
    assert!(is_share(
        Path::new("//Example/"),
        Path::new(r"\\example\共有")
    ));
    assert!(!valid(r"\\other\share"));
    assert!(!valid(r"\\Example\share\dir"));
    assert!(!valid(r"\\Example\.."));
}

fn quick_access(cancelled: impl Fn() -> bool, mut add: impl FnMut(PathBuf) -> bool) -> Result<()> {
    let _com = ComApartment::initialize()?;
    // 列挙子と各項目のCOM参照は、この関数を抜ける前に同じスレッドで解放される。
    unsafe {
        let root: IShellItem = SHCreateItemFromParsingName(
            w!("shell:::{679F85CB-0220-4080-B29B-5540CC05AAB6}"),
            None,
        )?;
        let items: IEnumShellItems = root.BindToHandler(None, &BHID_EnumItems)?;
        while !cancelled() {
            let mut batch = [None];
            let mut fetched = 0;
            items.Next(&mut batch, Some(&mut fetched))?;
            let [Some(item)] = batch else { break };
            if fetched == 0 || cancelled() {
                break;
            }
            if let Some(path) = item_path(&item)
                && add(path)
            {
                break;
            }
        }
    }
    Ok(())
}

fn open(path: &Path) -> std::result::Result<(), String> {
    let _apartment = ComApartment::initialize().map_err(|e| e.to_string())?;
    // パスはこの呼び出し中にだけ参照される。ファイルを関連付けられたアプリで開く。
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide(path.as_os_str()).as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    open_result(result.0 as usize)
}

fn open_result(code: usize) -> std::result::Result<(), String> {
    // ShellExecuteWでは32以下の戻り値自体がエラーの理由を表す。
    if code > 32 {
        return Ok(());
    }
    let reason = match code as u32 {
        SE_ERR_FNF | SE_ERR_PNF => {
            "ファイルまたはフォルダーが見つかりません。F5で一覧を更新してください。"
        }
        SE_ERR_ACCESSDENIED => "アクセスが拒否されました。",
        SE_ERR_SHARE => "別のアプリがファイルを使用しています。",
        SE_ERR_NOASSOC | SE_ERR_ASSOCINCOMPLETE => {
            "関連付けを確認するか、右クリックで「アプリを指定して開く」を選んでください。"
        }
        SE_ERR_DDEBUSY | SE_ERR_DDEFAIL | SE_ERR_DDETIMEOUT => {
            "アプリから応答がありません。しばらく待って再試行してください。"
        }
        _ => "既定のアプリを起動できません。",
    };
    Err(format!("ファイルを開けませんでした。{reason}（{code}）"))
}

#[test]
fn open_reports_shell_errors_without_starting_an_application() {
    assert!(open_result(33).is_ok());
    for (code, message) in [
        (2, "F5"),
        (5, "アクセス"),
        (31, "アプリを指定"),
        (32, "起動"),
    ] {
        assert!(open_result(code).unwrap_err().contains(message));
    }
}

/// 通常転送ではWindowsの確認を有効にし、「両方保持」の組だけ自動採番を依頼する。
pub fn transfer(
    paths: &[PathBuf],
    destination: &Path,
    cut: bool,
    keep_both: bool,
) -> std::result::Result<(), String> {
    transfer_recorded(paths, destination, cut, keep_both, &mut Default::default())
}

pub fn transfer_recorded(
    paths: &[PathBuf],
    destination: &Path,
    cut: bool,
    keep_both: bool,
    receipt: &mut Receipt,
) -> std::result::Result<(), String> {
    transfer_items(paths, destination, cut, keep_both, None, receipt, false)
}

/// コマンド入力で名前まで指定された場合だけ使う。同名項目が発生しても上書きしない。
pub fn transfer_as(
    source: &Path,
    destination: &Path,
    cut: bool,
    receipt: &mut Receipt,
) -> std::result::Result<(), String> {
    let parent = destination
        .parent()
        .ok_or("保存先のフォルダーを指定してください")?;
    let name = destination
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .ok_or("保存する名前を指定してください")?;
    validate_name(name).map_err(|e| e.to_string())?;
    let name = windows::core::HSTRING::from(name);
    transfer_items(
        &[source.to_owned()],
        parent,
        cut,
        true,
        Some(name),
        receipt,
        false,
    )
}

/// 履歴の照合に使う一時領域へまとめてコピーする。作業途中のパスを
/// Windows側の「元に戻す」に登録しない。採番された名前は完了通知から得る。
pub fn stage_copies(
    paths: &[PathBuf],
    stage: &Path,
    receipt: &mut Receipt,
) -> std::result::Result<(), String> {
    transfer_items(paths, stage, false, true, None, receipt, true)
}

fn transfer_items(
    paths: &[PathBuf],
    destination: &Path,
    cut: bool,
    keep_both: bool,
    new_name: Option<windows::core::HSTRING>,
    receipt: &mut Receipt,
    staging: bool,
) -> std::result::Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    let mut flags = if staging {
        FILEOPERATION_FLAGS(0)
    } else {
        FOFX_ADDUNDORECORD
    };
    if keep_both {
        flags |= FOF_RENAMEONCOLLISION | FOFX_PRESERVEFILEEXTENSIONS;
    }
    let created = std::sync::Arc::new(std::sync::Mutex::new(Receipt {
        track_moves: receipt.track_moves,
        ..Default::default()
    }));
    let mut result = with_observer(flags, |operation| unsafe {
        let target = item(destination)?;
        let destination: std::sync::Arc<Path> = item_path(&target)
            .unwrap_or_else(|| destination.into())
            .into();
        let observer = |original| -> IFileOperationProgressSink {
            transferred::Completed {
                progress_only: None,
                destination: destination.clone(),
                receipt: created.clone(),
                original,
                check_delete: None,
                check_source: receipt
                    .check_source
                    .as_ref()
                    .map(|check| (check.clone(), receipt.progress.clone())),
            }
            .into()
        };
        // 通常の複数項目では元の照合用のイベントを使い回す。単一の移動でも
        // 元の名前を保持して、失敗・中断した対象を通知できるようにする。
        let common = observer((paths.len() == 1).then(|| paths[0].clone()));
        let requested = new_name
            .as_ref()
            .map_or(PCWSTR::null(), |name| PCWSTR(name.as_ptr()));
        for path in paths {
            if receipt.progress.as_ref().is_some_and(|p| p.cancelled()) {
                return Err(windows::Win32::Foundation::ERROR_CANCELLED
                    .to_hresult()
                    .into());
            }
            let source = item(path)?;
            if cut {
                let specific = (receipt.track_moves || receipt.check_source.is_some())
                    .then(|| observer(Some(path.clone())));
                operation.MoveItem(
                    &source,
                    &target,
                    requested,
                    specific.as_ref().unwrap_or(&common),
                )?;
            } else {
                let specific = (staging || receipt.check_source.is_some())
                    .then(|| observer(Some(path.clone())));
                operation.CopyItem(
                    &source,
                    &target,
                    requested,
                    specific.as_ref().unwrap_or(&common),
                )?;
            }
        }
        let cookie = if let Some(progress) = &receipt.progress {
            progress.report(TransferStage::Shell(None));
            let sink: IFileOperationProgressSink = transferred::Completed {
                progress_only: Some(progress.clone()),
                destination: destination.clone(),
                receipt: created.clone(),
                original: None,
                check_delete: None,
                check_source: None,
            }
            .into();
            Some(operation.Advise(&sink)?)
        } else {
            None
        };
        // キュー作成中の失敗なら PerformOperations は呼ばれず、全件が未着手。
        receipt.submitted += paths.len();
        Ok(cookie)
    });
    if let Ok(mut finished) = created.lock() {
        // Shell全体の戻り値が成功でも、個々の中断・失敗は次のバッチに持ち越さない。
        // 成功通知はこの後で必ず回収し、選択・取り消し・タグを失わないようにする。
        if result.is_ok() {
            if finished.issues.interrupted != 0 {
                result = Err("ファイル操作が中断されました。一覧を更新しました".into());
            } else if finished.issues.failed != 0 || finished.issues.child_errors != 0 {
                result = Err("ファイル転送を完了できませんでした".into());
            }
        }
        receipt.issues.append(std::mem::take(&mut finished.issues));
        receipt.names.extend(finished.names.drain());
        receipt.copies.append(&mut finished.copies);
        // 完了通知が届いても、スキップや中断で元が残っているときはタグを変更しない。
        let moved = finished.moves.drain(..).filter(|(from, to)| {
            matches!(from.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
                && to.symlink_metadata().is_ok()
        });
        receipt.moves.extend(moved);
    }
    result
}

/// 項目ごとの通知で、実際にごみ箱に入ったものと移動前のパスを対応付ける。
/// Windowsによる警告を維持し、直前の照合に失敗したら処理を中止する。
/// 通知が実ファイルを指す場合は same_file で元の項目と同じ実体か検証する。
pub fn recycle_recorded(
    paths: &[PathBuf],
    check: impl Fn(&Path) -> bool + Send + Sync + 'static,
    same_file: impl Fn(&Path, &Path) -> bool,
    receipt: &mut Receipt,
) -> std::result::Result<(), String> {
    use std::sync::{Arc, Mutex};
    let result = Arc::new(Mutex::new(Receipt::default()));
    let watch = Arc::new(transferred::RecycleCheck {
        check: Box::new(check),
        stored: Mutex::default(),
    });
    let status = with_file_operation(
        FOFX_RECYCLEONDELETE | FOF_ALLOWUNDO | FOF_WANTNUKEWARNING,
        |operation| unsafe {
            for path in paths {
                let observer: IFileOperationProgressSink = transferred::Completed {
                    progress_only: None,
                    destination: Arc::from(Path::new("")),
                    receipt: result.clone(),
                    original: Some(path.clone()),
                    check_delete: Some(watch.clone()),
                    check_source: None,
                }
                .into();
                operation.DeleteItem(&item(path)?, &observer)?;
            }
            Ok(())
        },
    );
    if let Ok(mut completed) = result.lock() {
        receipt.recycled.append(&mut completed.recycled);
    }
    // コールバックのロックを解放してからShellの一覧を取得する。
    let stored = watch
        .stored
        .lock()
        .map(|mut items| std::mem::take(&mut *items))
        .unwrap_or_default();
    if !stored.is_empty() {
        match recycle::resolve_stored(stored, same_file) {
            Ok(rows) => receipt.recycled.extend(rows),
            Err(_) if status.is_ok() => return Err("ごみ箱への移動を確認できません".into()),
            Err(_) => return status,
        }
    }
    status
}

fn with_file_operation(
    flags: FILEOPERATION_FLAGS,
    queue: impl FnOnce(&IFileOperation) -> Result<()>,
) -> std::result::Result<(), String> {
    with_observer(flags, |operation| queue(operation).map(|()| None))
}

fn with_observer(
    flags: FILEOPERATION_FLAGS,
    queue: impl FnOnce(&IFileOperation) -> Result<Option<u32>>,
) -> std::result::Result<(), String> {
    let _apartment = ComApartment::initialize().map_err(|e| e.to_string())?;
    // ファイル操作のオブジェクトは、このスレッドのCOM環境で作成・使用・解放する。
    let outcome = unsafe {
        (|| {
            let operation: IFileOperation =
                CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
            operation.SetOperationFlags(flags)?;
            let cookie = queue(&operation)?;
            let performed = operation.PerformOperations();
            if let Some(cookie) = cookie {
                let _ = operation.Unadvise(cookie);
            }
            let aborted = operation.GetAnyOperationsAborted();
            performed?;
            aborted
        })()
    };
    match outcome {
        Ok(aborted) if aborted.as_bool() => {
            Err("ファイル操作が中断されました。一覧を更新しました".into())
        }
        Ok(_) => Ok(()),
        Err(error)
            if error.code() == windows::Win32::Foundation::ERROR_CANCELLED.to_hresult()
                || matches!(
                    error.code(),
                    windows::Win32::UI::Shell::COPYENGINE_E_CANCELLED
                        | windows::Win32::UI::Shell::COPYENGINE_E_USER_CANCELLED
                ) =>
        {
            Err("ファイル操作が中断されました。一覧を更新しました".into())
        }
        Err(error) => Err(error.to_string()),
    }
}

struct Clipboard;
impl Clipboard {
    fn open(owner: Option<HWND>) -> Result<Self> {
        // 開いたクリップボードは、同じスレッドでDropが実行されたときに閉じる。
        unsafe { OpenClipboard(owner)? };
        Ok(Self)
    }
}
impl Drop for Clipboard {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

struct ClipboardOwner(HWND);
impl Drop for ClipboardOwner {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

struct Block(Option<HGLOBAL>);
impl Block {
    fn new(bytes: &[u8]) -> Result<Self> {
        // クリップボードへの登録に成功すると、確保したメモリをWindowsが管理する。
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE, bytes.len())?;
            let block = Self(Some(handle));
            let dest = GlobalLock(handle).cast::<u8>();
            if dest.is_null() {
                return Err(windows::core::Error::from_win32());
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), dest, bytes.len());
            let _ = GlobalUnlock(handle);
            Ok(block)
        }
    }

    fn publish(mut self, format: u32) -> Result<()> {
        if let Some(handle) = self.0 {
            unsafe {
                SetClipboardData(format, Some(HANDLE(handle.0)))?;
            }
            self.0 = None;
        }
        Ok(())
    }
}
impl Drop for Block {
    fn drop(&mut self) {
        if let Some(handle) = self.0 {
            let _ = unsafe { GlobalFree(Some(handle)) };
        }
    }
}

fn preferred_effect() -> Result<u32> {
    let id = unsafe { RegisterClipboardFormatW(w!("Preferred DropEffect")) };
    if id == 0 {
        Err(windows::core::Error::from_win32())
    } else {
        Ok(id)
    }
}

fn file_drop_bytes(paths: &[PathBuf]) -> Vec<u8> {
    // エクスプローラーと受け渡しできるDROPFILES形式。ヘッダーに続けてUTF-16のパスを並べ、
    // 各パスの末尾を0で区切り、一覧全体の末尾にはさらに0を置く。
    let mut bytes: Vec<_> = [20u32, 0, 0, 0, 1]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    for path in paths {
        bytes.extend(
            wide(path.as_os_str())
                .into_iter()
                .flat_map(u16::to_le_bytes),
        );
    }
    bytes.extend([0, 0]);
    bytes
}

fn clipboard_write(paths: &[PathBuf], cut: bool) -> Result<()> {
    let drop_block = Block::new(&file_drop_bytes(paths))?;
    let effect = Block::new(&(if cut { 2u32 } else { 1 }).to_le_bytes())?;
    let effect_format = preferred_effect()?;
    publish_clipboard(|| {
        drop_block.publish(u32::from(CF_HDROP.0))?;
        effect.publish(effect_format)
    })
}

fn clipboard_path(path: &Path) -> Result<()> {
    // パスのコピーは、メモ帳などにも貼り付けられる終端付きのUTF-16テキストを渡す。
    let bytes: Vec<_> = wide(path.as_os_str())
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    let block = Block::new(&bytes)?;
    publish_clipboard(|| block.publish(u32::from(CF_UNICODETEXT.0)))
}

fn publish_clipboard(publish: impl FnOnce() -> Result<()>) -> Result<()> {
    // データ登録時のクリップボードの所有者として、このスレッドに一時ウィンドウを作る。
    let owner = ClipboardOwner(unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            PCWSTR::null(),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )?
    });
    let _clipboard = Clipboard::open(Some(owner.0))?;
    unsafe {
        EmptyClipboard()?;
    }
    publish()
}

pub fn complete_cut(sequence: u32) {
    // 貼り付けの途中でユーザーがコピーし直したときは、新しい内容を保護する。
    if let Ok(_clipboard) = Clipboard::open(None) {
        unsafe {
            if GetClipboardSequenceNumber() == sequence {
                let _ = EmptyClipboard();
            }
        }
    }
}

pub fn clipboard_read() -> Result<(Vec<PathBuf>, bool, u32)> {
    read_file_drop(false)
}

/// 表示用。コピーされたファイルや文字列の内容は読み取らない。
pub fn clipboard_cut_paths() -> Result<(Vec<PathBuf>, u32)> {
    read_file_drop(true).map(|(paths, _, sequence)| (paths, sequence))
}

pub const INVALID_DROP_EFFECT: &str =
    "クリップボードの操作指定を確認できないため、貼り付けを中止しました";

fn invalid_drop_effect() -> windows::core::Error {
    windows::core::Error::new(
        windows::Win32::Foundation::E_INVALIDARG,
        INVALID_DROP_EFFECT,
    )
}

fn clipboard_intent(preferred: Option<&[u8]>, legacy_cut: bool) -> Result<bool> {
    // Windowsの明示的なMOVEだけを切り取りとして扱う。COPY|LINKはコピー可能。
    // 旧マーカーだけ、COPY|MOVE、読めない値を移動の根拠にしない。
    match preferred {
        None if !legacy_cut => Ok(false),
        Some([a, b, c, d, ..]) => match u32::from_le_bytes([*a, *b, *c, *d]) {
            1 | 5 => Ok(false),
            2 => Ok(true),
            _ => Err(invalid_drop_effect()),
        },
        _ => Err(invalid_drop_effect()),
    }
}

fn read_clipboard_intent(format: u32) -> Result<bool> {
    // クリップボードを開いている間だけ先頭DWORDを借り、必ず解放してから判定する。
    unsafe {
        if IsClipboardFormatAvailable(format).is_err() {
            let legacy = RegisterClipboardFormatW(w!("FastExplorer.CutOperation"));
            return clipboard_intent(
                None,
                legacy != 0 && IsClipboardFormatAvailable(legacy).is_ok(),
            );
        }
        let block = HGLOBAL(
            GetClipboardData(format)
                .map_err(|_| invalid_drop_effect())?
                .0,
        );
        if GlobalSize(block) < 4 {
            return Err(invalid_drop_effect());
        }
        let ptr = GlobalLock(block).cast::<[u8; 4]>();
        if ptr.is_null() {
            return Err(invalid_drop_effect());
        }
        let bytes = ptr.read_unaligned();
        let _ = GlobalUnlock(block);
        clipboard_intent(Some(&bytes), false)
    }
}

#[test]
fn clipboard_intent_never_treats_ambiguous_or_truncated_data_as_a_move() {
    assert!(!clipboard_intent(None, false).unwrap());
    assert!(clipboard_intent(None, true).is_err());
    for legacy in [false, true] {
        for value in [1u32, 2, 5] {
            assert_eq!(
                clipboard_intent(Some(&value.to_le_bytes()), legacy).unwrap(),
                value == 2
            );
        }
        for value in [0u32, 3, 4, 6, 7, 10, u32::MAX] {
            assert!(clipboard_intent(Some(&value.to_le_bytes()), legacy).is_err());
        }
        for len in 0..4 {
            assert!(clipboard_intent(Some(&[2, 0, 0][..len]), legacy).is_err());
        }
    }
    assert!(clipboard_intent(Some(&[2, 0, 0, 0, 0]), false).unwrap());
}

fn read_file_drop(cut_only: bool) -> Result<(Vec<PathBuf>, bool, u32)> {
    let effect_format = preferred_effect()?;
    let _clipboard = Clipboard::open(None)?;
    // クリップボードのデータはWindowsが管理している。開いている間に必要な値をコピーする。
    unsafe {
        if cut_only
            && (IsClipboardFormatAvailable(u32::from(CF_HDROP.0)).is_err()
                || IsClipboardFormatAvailable(effect_format).is_err())
        {
            return Ok((vec![], false, GetClipboardSequenceNumber()));
        }
        let cut = match read_clipboard_intent(effect_format) {
            Ok(value) => value,
            Err(_) if cut_only => false,
            Err(error) => return Err(error),
        };
        if cut_only && !cut {
            return Ok((vec![], false, GetClipboardSequenceNumber()));
        }
        let files = HDROP(GetClipboardData(u32::from(CF_HDROP.0))?.0);
        Ok((read_hdrop(files), cut, GetClipboardSequenceNumber()))
    }
}

// 呼び出し中は、借りたDROPFILESのメモリを解放しない。
unsafe fn read_hdrop(files: HDROP) -> Vec<PathBuf> {
    unsafe {
        let mut paths = Vec::new();
        for index in 0..DragQueryFileW(files, u32::MAX, None) {
            let length = DragQueryFileW(files, index, None) as usize;
            if length == 0 {
                continue;
            }
            let mut buffer = vec![0; length + 1];
            let actual = DragQueryFileW(files, index, Some(&mut buffer)) as usize;
            if actual == length {
                paths.push(PathBuf::from(OsString::from_wide(&buffer[..actual])));
            }
        }
        paths
    }
}
