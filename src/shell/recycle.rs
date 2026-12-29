//! ごみ箱は通常のフォルダーと分ける。Shellが列挙した識別子は照合のみに使い、
//! 表示名から復元先や削除対象のパスを組み立てない。
use super::*;
use windows::{
    Win32::{
        Foundation::{E_INVALIDARG, PROPERTYKEY},
        System::SystemServices::SFGAO_FOLDER,
        UI::Shell::PropertiesSystem::PSGetPropertyKeyFromName,
    },
    core::{Interface, PWSTR, s},
};

#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Row {
    identity: Box<[u8]>,
    pub name: OsString,
    pub origin: OsString,
    pub deleted: u64,
    pub size: Option<u64>,
    pub directory: bool,
}

impl Row {
    // Shellの表示名が元のフルパスになる環境でも、名前列は末尾だけを表示する。
    // 再照合には取得時の情報をそのまま使い、表示用の加工を持ち込まない。
    pub fn display_name(&self) -> &std::ffi::OsStr {
        Path::new(&self.name).file_name().unwrap_or(&self.name)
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
}
impl Keys {
    fn get() -> Result<Self> {
        Ok(Self {
            origin: property(w!("System.Recycle.DeletedFrom"))?,
            deleted: property(w!("System.Recycle.DateDeleted"))?,
            size: property(w!("System.Size"))?,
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

fn enumerate(cancel: &impl Fn() -> bool, mut visit: impl FnMut(Row, Id)) -> Result<usize> {
    let keys = Keys::get()?;
    let mut skipped = 0;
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
            match describe(&item, &keys) {
                Ok((row, id)) => visit(row, id),
                Err(_) => skipped += 1,
            }
        }
    }
    Ok(skipped)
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

pub fn apply(command: Command, targets: &[&Row]) -> Result<()> {
    // Windowsのごみ箱を再列挙し、選択時と識別子・削除日時・元の場所が全て一致する項目だけを使用。
    // 1件でも失われていたら何も実行しない。選択が空のときにフォルダー全体を渡さない。
    let mut wanted: std::collections::HashSet<&Row> = targets.iter().copied().collect();
    if wanted.is_empty() || wanted.len() != targets.len() {
        return Err(E_INVALIDARG.into());
    }
    let _com = ComApartment::initialize()?;
    let mut found = Vec::new();
    enumerate(&|| false, |row, id| {
        if wanted.remove(&row) {
            found.push(id);
        }
    })?;
    if !wanted.is_empty() {
        return Err(E_INVALIDARG.into());
    }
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
            size: None,
            directory: false,
        };
        let path = row(r"C:\写真\春🌸.png");
        let leaf = row("春🌸.png");
        assert_eq!(path.display_name(), leaf.display_name());
        assert_ne!(path, leaf);
    }

    #[test]
    fn same_name_and_timestamp_do_not_select_a_replacement() {
        let row = |identity: u8| Row {
            identity: vec![identity].into(),
            name: "写真📷.png".into(),
            origin: "ピクチャ".into(),
            deleted: 123,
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
    fn empty_or_duplicate_requests_fail_before_shell_access() {
        let item = Row {
            identity: vec![1, 2, 3].into(),
            name: "元.txt".into(),
            origin: "資料".into(),
            deleted: 123,
            size: Some(0),
            directory: false,
        };
        for command in [Command::Restore, Command::PermanentDelete] {
            assert!(apply(command, &[]).is_err());
            assert!(apply(command, &[&item, &item]).is_err());
        }
    }
}
