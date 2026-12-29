//! 初回のピン留め。明示的に空にした一覧や、設定だけを移行した環境には追加しない。
use super::*;
use fast_explorer::{navigation::BIN, shell::Place};
use std::io::Write;

impl Shared {
    // 既存設定が読めた場合は追加のファイル確認を省く。検出できない場合も既存扱い。
    // タグ DB や最初のセッションが作成される前に設定スレッドで一度だけ判定する。
    pub(crate) fn new_profile(&self, local: &Path) -> bool {
        fn absent(path: PathBuf) -> bool {
            matches!(fs::symlink_metadata(path), Err(e) if e.kind() == io::ErrorKind::NotFound)
        }
        self.read_error.is_none()
            && self.data.as_object().is_some_and(|d| d.is_empty())
            && ["window_settings.json", "favorites.json", "data.db"]
                .iter()
                .all(|name| absent(self.root.join(name)))
            && [
                "library-v1.txt",
                "session-v1.txt",
                "preferences-v1.txt",
                "tags-v1.txt",
                "columns-v1.txt",
            ]
            .iter()
            .all(|name| absent(local.join(name)))
    }

    pub(crate) fn initial_favorites(
        &mut self,
        legacy: &Path,
        places: &(Vec<Place>, Vec<Place>),
    ) -> io::Result<Library> {
        let mut rows = Vec::new();
        let mut paths = std::collections::HashSet::new();
        let mut add = |path: &Path, label: &str, key: Option<&str>| -> io::Result<()> {
            let Some(path) = path.to_str().filter(|_| Favorite::accepts(path)) else {
                return Ok(());
            };
            if paths.insert(file::upper(path)) {
                rows.push(json!({"Id":file::guid()?, "Name":label, "Path":path,
                    "NameResourceKey":key, "IsPinned":key.is_some()}));
            }
            Ok(())
        };
        // Shell がすでに解決したパスを使う。ユーザーフォルダーと OneDrive は含めない。
        for (label, key) in [
            ("デスクトップ", "Desktop"),
            ("ダウンロード", "Downloads"),
            ("ドキュメント", "Documents"),
            ("ピクチャ", "Pictures"),
            ("ミュージック", "Music"),
            ("ビデオ", "Videos"),
        ] {
            if let Some(p) = places.0.iter().find(|p| !p.cloud && p.label == label) {
                add(&p.path, label, Some(key))?;
            }
        }
        add(Path::new(BIN), "ごみ箱", Some("RecycleBin"))?;
        // 接続待ちのドライブを起こさず、容量を取得済みの固定ディスクのみ登録する。
        for drive in &places.1 {
            if !drive.network && drive.capacity.is_some() {
                add(&drive.path, &drive.label, None)?;
            }
        }

        let path = self.favorites();
        fs::create_dir_all(&self.root)?;
        {
            let _lock = file::Mutex::acquire(
                &format!(
                    r"Local\FastExplorer.SettingsWrite.{}",
                    file::identity(&path)?
                ),
                2000,
            )?;
            if !path.try_exists()? {
                let mut tmp = tempfile::NamedTempFile::new_in(&self.root)?;
                serde_json::to_writer_pretty(&mut tmp, &rows)?;
                tmp.flush()?;
                tmp.as_file().sync_all()?;
                // 判定後に別プロセスが作成した場合も、相手のファイルを優先する。
                if let Err(e) = tmp.persist_noclobber(&path)
                    && e.error.kind() != io::ErrorKind::AlreadyExists
                {
                    return Err(e.error);
                }
            }
        }
        self.library(Library::read(legacy)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(label: &str, path: &str) -> Place {
        Place {
            label: label.to_owned(),
            path: PathBuf::from(path),
            cloud: false,
            network: false,
            capacity: None,
        }
    }

    #[test]
    fn initial_pins_use_known_paths_and_only_ready_fixed_drives() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let mut shared = Shared::open(tmp.path().to_owned());
        let legacy = tmp.path().join("library-v1.txt");
        assert!(shared.new_profile(tmp.path()));
        let known = vec![
            place("ユーザーフォルダー", r"C:\user"),
            place("ダウンロード", r"E:\受信"),
            place("デスクトップ", r"C:\desk"),
            place("ドキュメント", r"C:\DESK"),
            place("ピクチャ", r"C:\画像"),
            place("ミュージック", r"C:\音楽"),
            place("ビデオ", r"C:\映像"),
            Place {
                cloud: true,
                ..place("OneDrive", r"C:\cloud")
            },
        ];
        let drives = vec![
            Place {
                capacity: Some((5, 10)),
                ..place("OS (C:)", r"C:\")
            },
            place("D:", r"D:\"),
            Place {
                network: true,
                ..place("Z:", r"Z:\")
            },
        ];
        let list = shared.initial_favorites(&legacy, &(known, drives))?;
        assert_eq!(
            list.favorites
                .iter()
                .map(|f| f.path.to_str().unwrap())
                .collect::<Vec<_>>(),
            [
                r"C:\desk",
                r"E:\受信",
                r"C:\画像",
                r"C:\音楽",
                r"C:\映像",
                BIN,
                r"C:\"
            ]
        );
        assert!(list.favorites[..6].iter().all(|f| f.pinned));
        assert!(!list.favorites[6].pinned);
        let rows = file::read(&shared.favorites(), json!([]))?;
        assert_eq!(rows[0]["NameResourceKey"], "Desktop");
        assert_eq!(rows[5]["NameResourceKey"], "RecycleBin");
        assert!(!shared.new_profile(tmp.path()));
        let reopened = Shared::open(tmp.path().into()).library(Library::default())?;
        assert_eq!(reopened.favorites, list.favorites);
        Ok(())
    }

    #[test]
    fn never_seed_a_migrated_profile_or_replace_a_concurrent_empty_list() -> io::Result<()> {
        for marker in [
            "favorites.json",
            "window_settings.json",
            "library-v1.txt",
            "session-v1.txt",
            "preferences-v1.txt",
            "data.db",
        ] {
            let tmp = tempfile::tempdir()?;
            fs::write(
                tmp.path().join(marker),
                if marker == "window_settings.json" {
                    "{}"
                } else {
                    "[]"
                },
            )?;
            assert!(
                !Shared::open(tmp.path().into()).new_profile(tmp.path()),
                "{marker}"
            );
        }
        let tmp = tempfile::tempdir()?;
        let mut shared = Shared::open(tmp.path().into());
        assert!(shared.new_profile(tmp.path()));
        let path = shared.favorites();
        let legacy = tmp.path().join("library-v1.txt");
        let places = (vec![place("デスクトップ", r"C:\desk")], Vec::new());
        fs::write(&path, b" [ ] ")?;
        assert!(
            shared
                .initial_favorites(&legacy, &places)?
                .favorites
                .is_empty()
        );
        assert_eq!(fs::read(&path)?, b" [ ] ");
        fs::write(&path, b"[broken")?;
        assert!(shared.initial_favorites(&legacy, &places).is_err());
        assert_eq!(fs::read(&path)?, b"[broken");
        Ok(())
    }
}
