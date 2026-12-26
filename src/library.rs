//! お気に入りはフォルダーへの参照。表示名の変更や登録の解除で実物を操作しない。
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
    pub fn new(path: &Path) -> Self {
        Self {
            path: path.into(),
            name: path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned(),
            pinned: false,
        }
    }
}

#[derive(Clone)]
pub enum Edit {
    Save(Favorite),
    Remove(PathBuf),
}

#[derive(Default)]
pub struct Library {
    pub favorites: Vec<Favorite>,
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "保存データの形式を確認してください",
    )
}

// パスの大文字小文字の違いを吸収する。存在確認でネットワークへの接続は行わない。
fn same(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.to_str(),b.to_str()),(Some(l),Some(r)) if l.eq_ignore_ascii_case(r))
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

    pub fn search(&self, query: &str) -> Vec<&Favorite> {
        let key = query.trim().to_lowercase();
        let mut results: Vec<_> = self
            .favorites
            .iter()
            .filter(|item| {
                key.is_empty()
                    || item.name.to_lowercase().contains(&key)
                    || item.path.to_string_lossy().to_lowercase().contains(&key)
            })
            .collect();
        results.sort_by_key(|f| !f.pinned);
        results
    }

    fn apply(&mut self, edit: Edit) -> io::Result<()> {
        match edit {
            Edit::Save(mut f) => {
                f.name = f.name.trim().to_owned();
                if f.name.is_empty() || f.name.contains(char::is_control) || !f.path.is_absolute() {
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
                _ => return Err(invalid()),
            };
            let name = fields.next().ok_or_else(invalid)?.to_owned();
            let path = decode(fields.next().ok_or_else(invalid)?)?;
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
        assert_eq!(list.search("見積")[0].name, "見積 Backup");
        assert_eq!(list.search(r"\data\"), vec![&a]);
        assert_eq!(list.search("backup").len(), 1);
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
    fn paths_are_lossless_and_absolute() {
        let p = PathBuf::from(OsString::from_wide(&[67, 58, 92, 0xd800]));
        assert_eq!(decode(&encode(&p)).unwrap(), p);
        assert!(decode("relative").is_err());
        assert!(decode("#ああああ").is_err());
    }
}
