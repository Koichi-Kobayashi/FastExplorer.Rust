//! 初回のピン留め。明示的に空にした一覧や、設定だけを移行した環境には追加しない。
mod drives;
use super::*;
pub(crate) use drives::Pending;
use fast_explorer::{
    navigation::{BIN, NETWORK},
    shell::Place,
};
use std::io::Write;

impl Pending {
    pub(crate) fn finish(mut self, shared: &mut Shared, legacy: &Path) -> io::Result<Library> {
        self.collect_ready();
        shared.initial_favorites(legacy, &self.places, &self.labels)
    }
}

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

    fn initial_favorites(
        &mut self,
        legacy: &Path,
        places: &(Vec<Place>, Vec<Place>),
        labels: &[Option<String>],
    ) -> io::Result<Library> {
        let mut rows = Vec::new();
        let mut paths = std::collections::HashSet::new();
        let mut add =
            |path: &Path, label: &str, key: Option<&str>, pinned: bool| -> io::Result<()> {
                let Some(path) = path.to_str().filter(|_| Favorite::accepts(path)) else {
                    return Ok(());
                };
                if paths.insert(file::upper(path)) {
                    rows.push(json!({"Id":file::guid()?, "Name":label, "Path":path,
                    "NameResourceKey":key, "IsPinned":pinned}));
                }
                Ok(())
            };
        // Shell がすでに解決したパスを使う。
        for (label, key) in [
            ("デスクトップ", "Desktop"),
            ("ダウンロード", "Downloads"),
            ("ドキュメント", "Documents"),
            ("ピクチャ", "Pictures"),
            ("ミュージック", "Music"),
            ("ビデオ", "Videos"),
        ] {
            if let Some(p) = places.0.iter().find(|p| !p.cloud && p.label == label) {
                add(&p.path, label, Some(key), true)?;
            }
        }
        add(Path::new(BIN), "ごみ箱", Some("RecycleBin"), true)?;
        for (drive, label) in places.1.iter().zip(labels) {
            if let Some(label) = label {
                // 容量を取得済みの固定ドライブだけ、サイドバーと同じ既定名を使う。
                // 編集済みの名前やネットワークドライブには適用しない。
                if drive.capacity.is_some() && !drive.network && label.ends_with(':') {
                    let name = crate::language::fill("ローカルディスク ({0})", label);
                    add(&drive.path, &name, None, false)?;
                } else {
                    add(&drive.path, label, None, false)?;
                }
            }
        }
        // WPF の初期登録先はユーザープロファイル直下の OneDrive に限る。
        // Shell が検出・存在確認したものだけ使い、別の同期先を追加で探しに行かない。
        if let Some(profile) = places
            .0
            .iter()
            .find(|p| !p.cloud && p.label == "ユーザーフォルダー")
        {
            let expected = profile.path.join("OneDrive");
            if let Some(folder) = places.0.iter().find(|p| {
                p.cloud
                    && p.path
                        .as_os_str()
                        .eq_ignore_ascii_case(expected.as_os_str())
            }) {
                add(&folder.path, "OneDrive", None, false)?;
            }
        }
        add(Path::new(NETWORK), "ネットワーク", Some("Network"), false)?;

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
    fn initial_pins_use_known_paths_and_only_ready_drives_in_wpf_order() -> io::Result<()> {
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
            Place {
                cloud: true,
                ..place("OneDrive", r"C:\user\OneDrive")
            },
        ];
        let drives = vec![
            Place {
                capacity: Some((5, 10)),
                ..place("OS (C:)", r"C:\")
            },
            place("D:", r"D:\"),
            place("E:", r"E:\"),
            Place {
                network: true,
                ..place("Z:", r"Z:\")
            },
        ];
        let labels = [
            Some("OS (C:)".into()),
            None,
            Some("USB (E:)".into()),
            Some("Z:".into()),
        ];
        let list = shared.initial_favorites(&legacy, &(known, drives), &labels)?;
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
                r"C:\",
                r"E:\",
                r"Z:\",
                r"C:\user\OneDrive",
                NETWORK,
            ]
        );
        assert!(list.favorites[..6].iter().all(|f| f.pinned));
        assert!(list.favorites[6..].iter().all(|f| !f.pinned));
        let rows = file::read(&shared.favorites(), json!([]))?;
        assert_eq!(rows[0]["NameResourceKey"], "Desktop");
        assert_eq!(rows[5]["NameResourceKey"], "RecycleBin");
        assert_eq!(rows[7]["Name"], "USB (E:)");
        assert_eq!(rows[9]["Name"], "OneDrive");
        assert!(rows[9]["NameResourceKey"].is_null());
        assert_eq!(rows[10]["NameResourceKey"], "Network");
        assert!(!shared.new_profile(tmp.path()));
        let reopened = Shared::open(tmp.path().into()).library(Library::default())?;
        assert_eq!(reopened.favorites, list.favorites);
        Ok(())
    }

    #[test]
    fn unlabeled_fixed_drive_uses_the_sidebar_name_only_on_initial_registration() -> io::Result<()>
    {
        let tmp = tempfile::tempdir()?;
        let mut shared = Shared::open(tmp.path().to_owned());
        let drives = vec![Place {
            capacity: Some((10, 20)),
            ..place("D:", r"D:\")
        }];
        let list = shared.initial_favorites(
            &tmp.path().join("library-v1.txt"),
            &(Vec::new(), drives),
            &[Some("D:".into())],
        )?;
        assert_eq!(list.favorites[1].name, "ローカルディスク (D:)");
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
                .initial_favorites(&legacy, &places, &[])?
                .favorites
                .is_empty()
        );
        assert_eq!(fs::read(&path)?, b" [ ] ");
        fs::write(&path, b"[broken")?;
        assert!(shared.initial_favorites(&legacy, &places, &[]).is_err());
        assert_eq!(fs::read(&path)?, b"[broken");
        Ok(())
    }
}
