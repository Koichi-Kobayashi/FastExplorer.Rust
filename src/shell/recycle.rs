//! ごみ箱は通常のフォルダーと分ける。Shellが列挙した識別子は照合のみに使い、
//! 表示名から復元先や削除対象のパスを組み立てない。
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::{
    Win32::{
        Foundation::{E_INVALIDARG, PROPERTYKEY},
        System::SystemServices::SFGAO_FOLDER,
        UI::Shell::PropertiesSystem::PSGetPropertyKeyFromName,
    },
    core::{Interface, PWSTR, s},
};

#[derive(Debug, Default, PartialEq, Eq, Hash)]
pub struct Row {
    identity: Box<[u8]>,
    pub name: OsString,
    pub origin: OsString,
    pub deleted: u64,
    pub modified: Option<u64>,
    pub size: Option<u64>,
    pub directory: bool,
}

impl Row {
    // Shellの表示名が元のフルパスになる環境でも、名前列は末尾だけを表示する。
    // 再照合には取得時の情報をそのまま使い、表示用の加工を持ち込まない。
    pub fn display_name(&self) -> &std::ffi::OsStr {
        Path::new(&self.name).file_name().unwrap_or(&self.name)
    }

    // WPFの拡張子列と同じく、ドットを含む末尾だけを使う。元のパスは開かない。
    pub fn kind(&self) -> &std::ffi::OsStr {
        let name = self.display_name();
        if !self.directory
            && let Some(dot) = name.as_encoded_bytes().iter().rposition(|&b| b == b'.')
            && dot + 1 < name.len()
        {
            // 同じOsStrのASCII文字の直前は必ず文字境界。未対のサロゲートも変換せず保持する。
            return unsafe {
                std::ffi::OsStr::from_encoded_bytes_unchecked(&name.as_encoded_bytes()[dot..])
            };
        }
        std::ffi::OsStr::new("")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Restore,
    PermanentDelete,
}

fn property(name: PCWSTR) -> Result<PROPERTYKEY> {
    let mut key = PROPERTYKEY::default();
    unsafe {
        PSGetPropertyKeyFromName(name, &mut key)?;
    }
    Ok(key)
}

struct Keys {
    origin: PROPERTYKEY,
    deleted: PROPERTYKEY,
    size: PROPERTYKEY,
    modified: Option<PROPERTYKEY>,
}
impl Keys {
    fn get() -> Result<Self> {
        Ok(Self {
            origin: property(w!("System.Recycle.DeletedFrom"))?,
            deleted: property(w!("System.Recycle.DateDeleted"))?,
            size: property(w!("System.Size"))?,
            modified: property(w!("System.DateModified")).ok(),
        })
    }
}

fn take_string(text: PWSTR) -> OsString {
    if text.is_null() {
        return OsString::new();
    }
    // GetString/GetDisplayName が確保したUTF-16を所有するOsStringに移す。
    unsafe {
        let result = OsString::from_wide(text.as_wide());
        CoTaskMemFree(Some(text.0.cast()));
        result
    }
}

struct Id(*mut Common::ITEMIDLIST);
impl Drop for Id {
    fn drop(&mut self) {
        unsafe {
            CoTaskMemFree(Some(self.0.cast()));
        }
    }
}

fn describe(item: &IShellItem, keys: &Keys) -> Result<(Row, Id)> {
    let detail: IShellItem2 = item.cast()?;
    unsafe {
        let id = Id(SHGetIDListFromObject(item)?);
        let len = ILGetSize(Some(id.0)) as usize;
        if len < 3 {
            return Err(E_INVALIDARG.into());
        }
        // Shellから得た有効なPIDLの長さだけをコピーする。スレッド間でポインターは渡さない。
        let identity = std::slice::from_raw_parts(id.0.cast::<u8>(), len).into();
        let name = take_string(item.GetDisplayName(SIGDN_NORMALDISPLAY)?);
        let origin = take_string(detail.GetString(&keys.origin)?);
        let time = detail.GetFileTime(&keys.deleted)?;
        let deleted = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
        if deleted == 0 || origin.is_empty() || name.is_empty() {
            return Err(E_INVALIDARG.into());
        }
        let size = detail.GetUInt64(&keys.size).ok();
        let modified = keys
            .modified
            .as_ref()
            .and_then(|key| detail.GetFileTime(key).ok())
            .map(|t| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime))
            .filter(|&time| time != 0);
        // 元の場所には別の項目が存在し得るため、必ずごみ箱の項目自身に問い合わせる。
        // Shell が属性を返せない場合のみ、WPF 版と同様に拡張子で補う。
        let directory = item
            .GetAttributes(SFGAO_FOLDER)
            .map(|flags| flags.contains(SFGAO_FOLDER))
            .unwrap_or_else(|_| {
                Path::new(&name)
                    .extension()
                    .is_none_or(|ext| ext.is_empty())
            });
        Ok((
            Row {
                identity,
                name,
                origin,
                deleted,
                modified,
                size,
                directory,
            },
            id,
        ))
    }
}

// PostDeleteItemのShell項目はコールバックの中だけ有効。
// 一覧と同じ方法で識別子と属性をコピーし、COMオブジェクトは保持しない。
pub(super) fn from_notice(item: &IShellItem) -> Result<Row> {
    describe(item, &Keys::get()?).map(|(row, _)| row)
}

fn for_each_item(
    cancel: &impl Fn() -> bool,
    mut visit: impl FnMut(&IShellItem) -> Result<()>,
) -> Result<()> {
    unsafe {
        let root: IShellItem =
            SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = root.BindToHandler(None, &BHID_EnumItems)?;
        while !cancel() {
            let mut batch = [None];
            let mut fetched = 0;
            items.Next(&mut batch, Some(&mut fetched))?;
            let [Some(item)] = batch else {
                break;
            };
            if fetched == 0 {
                break;
            }
            visit(&item)?;
        }
    }
    Ok(())
}

fn enumerate(cancel: &impl Fn() -> bool, mut visit: impl FnMut(Row, Id)) -> Result<usize> {
    let keys = Keys::get()?;
    let mut skipped = 0;
    for_each_item(cancel, |item| {
        match describe(item, &keys) {
            Ok((row, id)) => visit(row, id),
            Err(_) => skipped += 1,
        }
        Ok(())
    })?;
    Ok(skipped)
}

// PostDeleteItemの実パスに一致した項目だけ、通常の一覧と同じ方法でPIDLを取得する。
// パスから直接作り直したPIDLは一覧とバイト列が異なる場合があり、復元には使えない。
pub(super) fn resolve_stored(
    stored: Vec<(PathBuf, PathBuf)>,
    same_file: impl Fn(&Path, &Path) -> bool,
) -> Result<Vec<(PathBuf, Row)>> {
    let _com = ComApartment::initialize()?;
    let keys = Keys::get()?;
    match_stored(stored, same_file, |wanted| {
        for_each_item(&|| false, |item| {
            if let Some(path) = item_path(item) {
                note_stored(wanted, &path, || describe(item, &keys).map(|(row, _)| row));
            }
            Ok(())
        })
    })
}

fn note_stored(
    wanted: &mut std::collections::HashMap<PathBuf, Option<Row>>,
    path: &Path,
    describe: impl FnOnce() -> Result<Row>,
) {
    let Some(slot) = wanted.get_mut(path) else {
        return;
    };
    if slot.is_none()
        && let Ok(row) = describe()
    {
        *slot = Some(row);
    } else {
        // 情報を取得できない行や重複した行だけを除外する。同じパスが再度現れても
        // 採用しない。列挙自体に失敗した場合は、従来どおり全件の照合を中止する。
        wanted.remove(path);
    }
}

fn match_stored(
    stored: Vec<(PathBuf, PathBuf)>,
    same_file: impl Fn(&Path, &Path) -> bool,
    scan: impl FnOnce(&mut std::collections::HashMap<PathBuf, Option<Row>>) -> Result<()>,
) -> Result<Vec<(PathBuf, Row)>> {
    let mut wanted = std::collections::HashMap::with_capacity(stored.len());
    for (_, path) in &stored {
        if !path.is_absolute() || wanted.insert(path.clone(), None).is_some() {
            return Err(E_INVALIDARG.into());
        }
    }
    scan(&mut wanted)?;
    Ok(stored
        .into_iter()
        .filter_map(|(source, path)| {
            let row = wanted.remove(&path)??;
            same_file(&source, &path).then_some((source, row))
        })
        .collect())
}

#[derive(Default)]
pub struct Snapshot {
    pub rows: Vec<Row>,
    pub skipped: usize,
}

impl Snapshot {
    // 削除日時が同じ同名の項目でも、Shellの識別子が異なる場合は別の項目。
    pub fn remaining(&self, previous: &[&Row]) -> std::collections::BTreeSet<usize> {
        if previous.is_empty() {
            return Default::default();
        }
        let wanted: std::collections::HashSet<_> = previous.iter().copied().collect();
        self.rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| wanted.contains(r).then_some(i))
            .collect()
    }
}

pub fn list(cancel: impl Fn() -> bool) -> Result<Snapshot> {
    let _com = ComApartment::initialize()?;
    let mut rows = Vec::new();
    let skipped = enumerate(&cancel, |row, _| rows.push(row))?;
    // 初期表示も画面側のワーカーで並べ替える。完全同値の項目用に列挙順を残す。
    Ok(Snapshot { rows, skipped })
}

// 同名・同日時の別項目や、列挙中に置き換わった項目は渡さない。
// 1 件でも欠落・重複・属性の不一致があれば選択全体を無効にする。
fn match_items<T>(
    targets: &[&Row],
    scan: impl FnOnce(&mut dyn FnMut(Row, T)) -> Result<usize>,
) -> Result<Vec<T>> {
    let mut wanted: std::collections::HashMap<_, _> = targets
        .iter()
        .map(|&row| (row.identity.as_ref(), (row, None)))
        .collect();
    if wanted.is_empty() || wanted.len() != targets.len() || wanted.contains_key(&[][..]) {
        return Err(E_INVALIDARG.into());
    }
    let mut invalid = false;
    scan(&mut |row, id| {
        if let Some((selected, found)) = wanted.get_mut(row.identity.as_ref()) {
            if **selected != row || found.is_some() {
                invalid = true;
            } else {
                *found = Some(id);
            }
        }
    })?;
    if invalid {
        return Err(E_INVALIDARG.into());
    }
    targets
        .iter()
        .map(|row| {
            wanted
                .remove(row.identity.as_ref())
                .and_then(|(_, id)| id)
                .ok_or_else(|| E_INVALIDARG.into())
        })
        .collect()
}

pub struct PreparedDrag {
    root: Id,
    // children は各絶対 PIDL の末尾を参照する。ドラッグが終わるまで所有者を保持する。
    _owners: Vec<Id>,
    children: Vec<*const Common::ITEMIDLIST>,
}

// Shell のタスクアロケーターで取得した不変の PIDL だけを渡す。
// COM オブジェクトは持ち越さず、どのスレッドでも CoTaskMemFree で解放できる。
unsafe impl Send for PreparedDrag {}
unsafe impl Sync for PreparedDrag {}

pub fn prepare_drag(targets: &[&Row], cancel: impl Fn() -> bool) -> Result<PreparedDrag> {
    let _com = ComApartment::initialize()?;
    let ids = match_items(targets, |visit| enumerate(&cancel, visit))?;
    let root = Id(unsafe { SHGetKnownFolderIDList(&FOLDERID_RecycleBinFolder, 0, None)? });
    let mut children = Vec::with_capacity(ids.len());
    for id in &ids {
        // 別の親に属する PIDL の末尾を、ごみ箱の子として解釈してはいけない。
        if cancel() || root.0.is_null() || !unsafe { ILIsParent(root.0, id.0, true) }.as_bool() {
            return Err(E_INVALIDARG.into());
        }
        let child = unsafe { ILFindLastID(id.0) };
        if child.is_null() {
            return Err(E_INVALIDARG.into());
        }
        children.push(child.cast_const());
    }
    Ok(PreparedDrag {
        root,
        _owners: ids,
        children,
    })
}

// Shell のドラッグ中はネストしたメッセージ処理で自分のドロップ先も呼ばれる。
// ごみ箱の内部ファイルを通常のファイルとして再転送しない。
static DRAGGING: AtomicBool = AtomicBool::new(false);

pub fn drag_active() -> bool {
    DRAGGING.load(Ordering::Acquire)
}

impl PreparedDrag {
    // ウィンドウを所有する STA でのみ実行。移動・削除をアプリ側で追加実行しない。
    pub fn drag(&self) -> Result<bool> {
        use windows::Win32::{
            System::Ole::{DROPEFFECT_COPY, DROPEFFECT_MOVE, OleInitialize, OleUninitialize},
            UI::Input::KeyboardAndMouse::{
                GetActiveWindow, GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON,
            },
        };
        struct Ole;
        impl Drop for Ole {
            fn drop(&mut self) {
                unsafe { OleUninitialize() };
            }
        }
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                DRAGGING.store(false, Ordering::Release);
            }
        }
        unsafe {
            OleInitialize(None)?;
            let _ole = Ole;
            // WPF 版と同じく、ごみ箱と子の PIDL から Shell 専用データを作る。
            // 生成できない場合に元のパスの FileDrop へフォールバックしない。
            let data: IDataObject =
                SHCreateDataObject(Some(self.root.0), Some(&self.children), None)?;
            let owner = GetActiveWindow();
            let (primary, secondary) = if GetSystemMetrics(SM_SWAPBUTTON) == 0 {
                (VK_LBUTTON, VK_RBUTTON)
            } else {
                (VK_RBUTTON, VK_LBUTTON)
            };
            if owner.is_invalid()
                || owner != GetForegroundWindow()
                || GetAsyncKeyState(i32::from(primary.0)) >= 0
                || GetAsyncKeyState(i32::from(secondary.0)) < 0
                || GetAsyncKeyState(i32::from(VK_ESCAPE.0)) < 0
                || DRAGGING.swap(true, Ordering::AcqRel)
            {
                return Ok(false);
            }
            let _guard = Guard;
            SHDoDragDrop(Some(owner), &data, None, DROPEFFECT_COPY | DROPEFFECT_MOVE)?;
            Ok(true)
        }
    }
}

fn checked_ids(targets: &[&Row]) -> Result<Vec<Id>> {
    // Windowsのごみ箱を再列挙し、選択時と識別子・削除日時・元の場所が全て一致する項目だけを使用。
    // 1件でも失われていたら何も実行しない。選択が空のときにフォルダー全体を渡さない。
    match_items(targets, |visit| enumerate(&|| false, visit))
}

/// アプリの確認画面で「はい」が選択された場合のみ呼び出す。
/// Windowsには元のパスも保管先の実ファイルも渡さず、ごみ箱の項目そのものを指定する。
pub fn delete_confirmed(targets: &[&Row]) -> std::result::Result<(), String> {
    with_file_operation(FOF_NOCONFIRMATION, |operation| {
        let ids = checked_ids(targets)?;
        for id in &ids {
            // 全件をキューに積めた場合だけ、with_file_operation が処理を開始する。
            unsafe {
                let item: IShellItem = SHCreateItemFromIDList(id.0)?;
                operation.DeleteItem(&item, None)?;
            }
        }
        Ok(())
    })
}

/// 検証に通った項目だけを元の順に復元する。操作先は常にShellのPIDLで指定する。
pub fn restore_with_receipt<T>(
    targets: &[&Row],
    mut capture: impl FnMut(&Row, &Path) -> Option<T>,
) -> Result<Vec<T>> {
    let _com = ComApartment::initialize()?;
    let ids = checked_ids(targets)?;
    let checked = targets.iter().zip(ids).filter_map(|(row, id)| {
        // checked_ids が所有する有効な絶対PIDLを、所有者の生存中にだけ参照する。
        let item: IShellItem = unsafe { SHCreateItemFromIDList(id.0) }.ok()?;
        let receipt = capture(row, &item_path(&item)?)?;
        Some((id, receipt))
    });
    // 照合できない項目を元の配列から復元してしまわないよう、対象と記録を同時に絞る。
    let (accepted, receipts): (Vec<_>, Vec<_>) = checked.unzip();
    if !accepted.is_empty() {
        invoke(Command::Restore, &accepted)?;
    }
    Ok(receipts)
}

/// 取り消し・単独試験など、画面で完全削除を確認していない場合はWindowsの確認を維持する。
pub fn apply(command: Command, targets: &[&Row]) -> Result<()> {
    let _com = ComApartment::initialize()?;
    invoke(command, &checked_ids(targets)?)
}

fn invoke(command: Command, found: &[Id]) -> Result<()> {
    let ids: Vec<_> = found.iter().map(|id| id.0.cast_const()).collect();
    unsafe {
        let items = SHCreateShellItemArrayFromIDLists(&ids)?;
        let context: IContextMenu = items.BindToHandler(None, &BHID_SFUIObject)?;
        // Windows側の競合・確認ダイアログを抑制せず、操作を一括して依頼する。
        let info = CMINVOKECOMMANDINFO {
            cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
            fMask: SEE_MASK_NOASYNC,
            lpVerb: match command {
                Command::Restore => s!("undelete"),
                Command::PermanentDelete => s!("delete"),
            },
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        context.InvokeCommand(&info)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stored_notices_match_only_the_exact_paths_and_verified_files() -> Result<()> {
        // 同名・同時刻の行があっても、通知先の実パスと実体の両方で照合する。
        let pairs: Vec<(PathBuf, PathBuf)> = ["a", "b", "c", "d"]
            .map(|key| {
                (
                    PathBuf::from(r"C:\元").join(key).join("同名"),
                    PathBuf::from(r"C:\保管").join(key),
                )
            })
            .into();
        let verified = match_stored(
            pairs.clone(),
            |source, path| {
                assert_eq!(source.parent().unwrap().file_name(), path.file_name());
                !path.ends_with("b")
            },
            |wanted| {
                assert_eq!(wanted.len(), 4);
                // c は一覧にない。b は実体が異なる。並び順には依存しない。
                for i in [3, 1, 0] {
                    *wanted.get_mut(&pairs[i].1).unwrap() = Some(Row {
                        name: "同名".into(),
                        identity: vec![i as u8].into(),
                        ..Default::default()
                    });
                }
                Ok(())
            },
        )?;
        assert_eq!(verified.len(), 2);
        for ((path, row), i) in verified.iter().zip([0, 3]) {
            assert_eq!(path, &pairs[i].0);
            assert_eq!(row.identity.as_ref(), &[i as u8]);
        }
        Ok(())
    }

    #[test]
    fn unreadable_or_ambiguous_rows_do_not_discard_other_receipts() -> Result<()> {
        let pairs: Vec<_> = ["a", "b", "c", "d"]
            .map(|name| {
                (
                    PathBuf::from(r"C:\元").join(name),
                    PathBuf::from(r"C:\保管").join(name),
                )
            })
            .into();
        let verified = match_stored(
            pairs.clone(),
            |_, _| true,
            |wanted| {
                let readable = || Ok(Row::default());
                note_stored(wanted, &pairs[0].1, readable);
                note_stored(wanted, &pairs[1].1, || Err(E_INVALIDARG.into()));
                note_stored(wanted, &pairs[2].1, readable);
                // 読み取り失敗後の再登場と、2件以上の重複はどちらも判別できない。
                for i in [1, 2, 2] {
                    note_stored(wanted, &pairs[i].1, || panic!("再採用しない"));
                }
                note_stored(wanted, &pairs[3].1, readable);
                Ok(())
            },
        )?;
        assert_eq!(verified.len(), 2);
        assert_eq!(verified[0].0, pairs[0].0);
        assert_eq!(verified[1].0, pairs[3].0);
        Ok(())
    }

    #[test]
    fn duplicate_or_relative_storage_paths_fail_before_enumeration() {
        let pair = (PathBuf::from(r"C:\元\名前"), PathBuf::from(r"C:\保管\a"));
        for input in [
            vec![pair.clone(), pair],
            vec![(PathBuf::from(r"C:\元\名前"), PathBuf::from("relative"))],
        ] {
            assert!(match_stored(input, |_, _| unreachable!(), |_| unreachable!()).is_err());
        }
    }

    #[test]
    fn resolve_property_names_without_opening_recycle_bin() -> Result<()> {
        let _com = ComApartment::initialize()?;
        let _ = Keys::get()?;
        Ok(())
    }

    #[test]
    fn shell_path_and_leaf_have_the_same_visible_name_but_keep_their_identity() {
        let row = |name: &str| Row {
            identity: vec![1].into(),
            name: name.into(),
            origin: r"C:\写真".into(),
            deleted: 123,
            modified: None,
            size: None,
            directory: false,
        };
        let path = row(r"C:\写真\春🌸.png");
        let leaf = row("春🌸.png");
        assert_eq!(path.display_name(), leaf.display_name());
        assert_eq!(path.kind(), ".png");
        assert_eq!(row("日本語.原稿.文書").kind(), ".文書");
        assert_eq!(row(".gitignore").kind(), ".gitignore");
        assert!(row("末尾.").kind().is_empty());
        let mut directory = row("folder.ext");
        directory.directory = true;
        assert!(directory.kind().is_empty());
        assert_ne!(path, leaf);
    }

    #[test]
    fn same_name_and_timestamp_do_not_select_a_replacement() {
        let row = |identity: u8| Row {
            identity: vec![identity].into(),
            name: "写真📷.png".into(),
            origin: "ピクチャ".into(),
            deleted: 123,
            modified: None,
            size: Some(512),
            directory: false,
        };
        let previous = [row(1), row(2)];
        let next = Snapshot {
            rows: vec![row(3), row(2)],
            skipped: 0,
        };
        assert_eq!(next.remaining(&[&previous[0], &previous[1]]), [1].into());
    }

    #[test]
    fn all_commands_match_every_identifier_or_reject_the_whole_request() {
        // 仮の識別子だけで照合を検証。実際のごみ箱や元の場所に触れない。
        let row = |id: u8| Row {
            identity: vec![id].into(),
            name: "同名.txt".into(),
            origin: r"C:\元".into(),
            deleted: 123,
            modified: None,
            size: Some(10),
            directory: false,
        };
        let a = row(1);
        let b = row(2);
        let scan = |entries: Vec<Row>| {
            match_items(&[&a, &b], |visit| {
                for item in entries {
                    let id = item.identity[0];
                    visit(item, id);
                }
                Ok(0)
            })
        };
        assert_eq!(scan(vec![row(2), row(3), row(1)]).unwrap(), [1, 2]);
        assert!(scan(vec![row(1), row(3)]).is_err());
        assert!(scan(vec![row(1), row(2), row(2)]).is_err());
        let mut changed = row(2);
        changed.deleted += 1;
        assert!(scan(vec![row(1), changed]).is_err());
        let mut reused = row(1);
        reused.origin = r"D:\別の場所".into();
        assert!(match_items::<u8>(&[&a, &reused], |_| unreachable!()).is_err());
        assert!(scan(vec![row(1), row(2), reused]).is_err());
        assert!(match_items::<u8>(&[&a, &a], |_| unreachable!()).is_err());
        assert!(match_items::<u8>(&[], |_| unreachable!()).is_err());
    }

    #[test]
    fn empty_or_duplicate_requests_fail_before_shell_access() {
        let item = Row {
            identity: vec![1, 2, 3].into(),
            name: "元.txt".into(),
            origin: "資料".into(),
            deleted: 123,
            modified: None,
            size: Some(0),
            directory: false,
        };
        for command in [Command::Restore, Command::PermanentDelete] {
            assert!(apply(command, &[&Row::default()]).is_err());
            assert!(apply(command, &[]).is_err());
            assert!(apply(command, &[&item, &item]).is_err());
        }
    }
}
