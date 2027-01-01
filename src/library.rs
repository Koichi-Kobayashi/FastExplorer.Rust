//! お気に入りはフォルダーへの参照。表示名の変更や登録の解除で実物を操作しない。
use fast_explorer::navigation::{location_name, virtual_place};
use std::{
    ffi::OsString,
    fs,
    io::{self, Write},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq)]
pub struct Favorite {
    pub path: PathBuf,
    pub name: String,
    pub pinned: bool,
}

impl Favorite {
    // お気に入りには一覧が扱える仮想パスだけを許可する。任意の shell: URI は開かない。
    pub(crate) fn accepts(path: &Path) -> bool {
        !path.as_os_str().as_encoded_bytes().contains(&0)
            && (path.is_absolute() || virtual_place(path).is_some())
    }

    pub fn new(path: &Path) -> Self {
        Self {
            path: path.into(),
            name: location_name(path).into_owned(),
            pinned: false,
        }
    }
}

#[derive(Clone)]
pub enum Edit {
    Save(Favorite),
    Remove(PathBuf),
    Folder(PathBuf),
    File(PathBuf),
    ClearRecent,
}

#[derive(Default)]
pub struct Library {
    pub favorites: Vec<Favorite>,
    pub folders: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "保存データの形式を確認してください",
    )
}

// パスの大文字小文字の違いを吸収する。存在確認でネットワークへの接続は行わない。
fn same(a: &Path, b: &Path) -> bool {
    // Path の比較では「a/b」「a\b」「a/b/」が同じになる。タグのキーは
    // 区切りも含めて JSON 側と同じ大文字変換だけで比較し、別の登録を編集しない。
    let kind = virtual_place(a);
    if kind != virtual_place(b) {
        return false;
    }
    if kind.is_some() {
        let (Some(l), Some(r)) = (a.to_str(), b.to_str()) else {
            return false;
        };
        return l.eq_ignore_ascii_case(r)
            || ((!l.is_ascii() || !r.is_ascii())
                && crate::interop::file::upper(l) == crate::interop::file::upper(r));
    }
    if a == b || a.as_os_str().eq_ignore_ascii_case(b.as_os_str()) {
        return true;
    }
    // 大文字小文字と区切りが同時に違うときも、JSON の照合と同じ結果にする。
    let mut right = b.components();
    a.components().all(|left| {
        let Some(other) = right.next() else { return false };
        let (l, r) = (left.as_os_str(), other.as_os_str());
        left == other || l.eq_ignore_ascii_case(r) || ((!l.is_ascii() || !r.is_ascii())
            && matches!((l.to_str(),r.to_str()),(Some(l),Some(r)) if crate::interop::file::upper(l) == crate::interop::file::upper(r)))
    }) && right.next().is_none()
}

// 通常は読みやすい文字列で保存する。Unicodeに変換できないWindowsの名前だけ
// UTF-16の各要素を4桁の16進数で記録し、別のファイル名への変化を防ぐ。
pub fn encode(path: &Path) -> String {
    if let Some(s) = path.to_str().filter(|s| !s.contains(char::is_control)) {
        return s.to_owned();
    }
    use std::fmt::Write;
    let mut s = String::from("#");
    for n in path.as_os_str().encode_wide() {
        let _ = write!(s, "{n:04x}");
    }
    s
}

pub fn decode(s: &str) -> io::Result<PathBuf> {
    let path = if let Some(hex) = s.strip_prefix('#') {
        if !hex.is_ascii() || !hex.len().is_multiple_of(4) {
            return Err(invalid());
        }
        let w = (0..hex.len())
            .step_by(4)
            .map(|i| u16::from_str_radix(&hex[i..i + 4], 16).map_err(|_| invalid()))
            .collect::<io::Result<Vec<_>>>()?;
        PathBuf::from(OsString::from_wide(&w))
    } else {
        PathBuf::from(s)
    };
    if !path.is_absolute() || path.as_os_str().encode_wide().any(|n| n == 0) {
        return Err(invalid());
    }
    Ok(path)
}

impl Library {
    pub fn find(&self, path: &Path) -> Option<&Favorite> {
        self.favorites.iter().find(|f| same(&f.path, path))
    }

    pub fn search<'a>(
        &'a self,
        query: &str,
        display: impl Fn(&'a Favorite) -> &'a str,
    ) -> Vec<&'a Favorite> {
        let key = query.trim().to_lowercase();
        let mut results: Vec<_> = self
            .favorites
            .iter()
            .filter(|&item| {
                // 表示名の翻訳後も保存名・パスで探せる。空の検索では翻訳を行わない。
                key.is_empty()
                    || item.name.to_lowercase().contains(&key)
                    || item.path.to_string_lossy().to_lowercase().contains(&key)
                    || display(item).to_lowercase().contains(&key)
            })
            .collect();
        results.sort_by_key(|f| !f.pinned);
        results
    }

    fn remember(items: &mut Vec<PathBuf>, path: PathBuf) {
        if !path.is_absolute() {
            return;
        }
        items.retain(|p| !same(p, &path));
        items.insert(0, path);
        items.truncate(20);
    }

    pub(crate) fn apply(&mut self, edit: Edit) -> io::Result<()> {
        match edit {
            Edit::Save(mut f) => {
                f.name = f.name.trim().to_owned();
                if f.name.is_empty()
                    || f.name.contains(char::is_control)
                    || !Favorite::accepts(&f.path)
                {
                    return Err(invalid());
                }
                if let Some(old) = self
                    .favorites
                    .iter_mut()
                    .find(|old| same(&old.path, &f.path))
                {
                    *old = f;
                } else {
                    self.favorites.push(f)
                }
            }
            Edit::Remove(path) => self.favorites.retain(|f| !same(&f.path, &path)),
            Edit::Folder(path) => Self::remember(&mut self.folders, path),
            Edit::File(path) => Self::remember(&mut self.files, path),
            Edit::ClearRecent => {
                self.folders.clear();
                self.files.clear();
            }
        }
        Ok(())
    }

    pub fn read(file: &Path) -> io::Result<Self> {
        let mut list = Self::default();
        let text = match fs::read_to_string(file) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(list),
            Err(e) => return Err(e),
        };
        for line in text.lines() {
            let mut fields = line.split('\t');
            let pinned = match fields.next() {
                Some("P") => true,
                Some("F") => false,
                Some(kind @ ("D" | "R")) => {
                    let path = decode(fields.next().ok_or_else(invalid)?)?;
                    if fields.next().is_some() {
                        return Err(invalid());
                    }
                    list.apply(if kind == "D" {
                        Edit::Folder(path)
                    } else {
                        Edit::File(path)
                    })?;
                    continue;
                }
                _ => return Err(invalid()),
            };
            let name = fields.next().ok_or_else(invalid)?.to_owned();
            // 履歴やタグの割り当てに使う decode は実パス限定のままにする。
            let encoded = fields.next().ok_or_else(invalid)?;
            let path = if virtual_place(Path::new(encoded)).is_some() {
                encoded.into()
            } else {
                decode(encoded)?
            };
            if fields.next().is_some() {
                return Err(invalid());
            }
            list.apply(Edit::Save(Favorite { path, name, pinned }))?;
        }
        Ok(list)
    }

    pub fn save(file: &Path, edit: Edit) -> io::Result<Self> {
        let _lock = crate::settings::lock(file)?;
        // 他のウィンドウで行った変更を読み込み、破損時には元のファイルを残す。
        let mut list = Self::read(file)?;
        list.apply(edit)?;
        let tmp = file.with_extension("tmp");
        let mut out = io::BufWriter::new(fs::File::create(&tmp)?);
        for f in &list.favorites {
            writeln!(
                out,
                "{}\t{}\t{}",
                if f.pinned { "P" } else { "F" },
                f.name,
                encode(&f.path)
            )?;
        }
        // 読み込み時に先頭へ追加するため、古い記録から順に保存する。
        for (kind, items) in [("D", &list.folders), ("R", &list.files)] {
            for path in items.iter().rev() {
                writeln!(out, "{kind}\t{}", encode(path))?;
            }
        }
        out.flush()?;
        drop(out);
        fs::rename(tmp, file)?;
        Ok(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn favorites_search_pin_rename_and_remove() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!(
            "FastExplorer-favorites-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir)?;
        let file = dir.join("test.txt");
        let a = Favorite::new(Path::new(r"C:\Data\見積😀"));
        let mut b = Favorite::new(&dir);
        Library::save(&file, Edit::Save(a.clone()))?;
        Library::save(&file, Edit::Save(b.clone()))?;
        b.pinned = true;
        b.name = "  見積 Backup  ".into();
        Library::save(&file, Edit::Save(b))?;
        let list = Library::read(&file)?;
        assert_eq!(list.search("見積", |f| &f.name)[0].name, "見積 Backup");
        assert_eq!(list.search(r"\data\", |f| &f.name), vec![&a]);
        assert_eq!(list.search("backup", |f| &f.name).len(), 1);
        assert_eq!(list.favorites.len(), 2);
        assert_eq!(
            Library::save(&file, Edit::Remove(dir.clone()))?.favorites,
            vec![a.clone()]
        );
        fs::write(&file, "invalid")?;
        assert!(Library::save(&file, Edit::Save(a)).is_err());
        assert_eq!(fs::read_to_string(&file)?, "invalid");
        fs::remove_dir_all(dir)
    }
    #[test]
    fn history_keeps_latest_without_duplicates() -> io::Result<()> {
        let mut list = Library::default();
        for i in 0..60 {
            list.apply(Edit::Folder(format!(r"C:\test\{i}").into()))?;
        }
        list.apply(Edit::Folder(r"c:\test\42".into()))?;
        list.apply(Edit::File(r"C:\資料😀.txt".into()))?;
        assert_eq!(list.folders.len(), 20);
        assert_eq!(list.folders[0], Path::new(r"c:\test\42"));
        assert_eq!(list.folders[1], Path::new(r"C:\test\59"));
        assert_eq!(list.files.len(), 1);
        list.apply(Edit::ClearRecent)?;
        assert!(list.folders.is_empty() && list.files.is_empty());
        Ok(())
    }

    #[test]
    fn paths_are_lossless_and_absolute() {
        let p = PathBuf::from(OsString::from_wide(&[67, 58, 92, 0xd800]));
        assert_eq!(decode(&encode(&p)).unwrap(), p);
        assert!(decode("relative").is_err());
        assert!(decode("#ああああ").is_err());
    }
}
