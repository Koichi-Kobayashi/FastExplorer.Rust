//! 起動済みのアプリや本物のプロファイルに触れない相互運用テスト。
use super::*;
use crate::library::Favorite;
use crate::tags::{Tag, Targets, sqlite};
use eframe::egui::ThemePreference;
use std::time::{Duration, Instant};

mod quick_access;
mod restore;
mod session_merge;
mod session_repair;

// Prepare-Interop.ps1 -FavoritesOnly で得た、互換パッチ不要な現行 WPF の実 DLL。
// 通常プロファイルを渡せないよう、呼び出し側の一時ディレクトリを必須にする。
pub(super) fn wpf_peer(
    profile: &tempfile::TempDir,
    action: &str,
) -> io::Result<std::process::Command> {
    use std::os::windows::process::CommandExt;
    use windows::Win32::System::Threading::CREATE_NO_WINDOW;

    let root = profile.path();
    assert!(root.is_absolute());
    fs::write(root.join(".interop-test"), action)?;
    let mut peer = std::process::Command::new("dotnet");
    // 親コンソールの制御イベントから検証用dotnetを分離する。
    // お気に入りの相互試験は従来どおり標準入出力のパイプで同期する。
    peer.creation_flags(CREATE_NO_WINDOW.0)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("target/wpf-favorites"))
        .env("FAST_EXPLORER_SETTINGS_DIR", root)
        .args([
            "exec",
            "--runtimeconfig",
            "FastExplorer.runtimeconfig.json",
            "--depsfile",
            "FastExplorer.deps.json",
            "Peer.dll",
            action,
        ]);
    Ok(peer)
}

#[test]
fn saving_only_language_preserves_other_settings_and_unknown_keys() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("window_settings.json");
    let legacy = tmp.path().join("preferences-v1.txt");
    fs::write(&legacy, "language=ja-JP\nresident=true\nfuture=keep\n")?;
    fs::write(
        &path,
        r#"{"LanguageCode":"ja-JP","Theme":"Dark","Unknown":42}"#,
    )?;
    let mut shared = Shared::open(tmp.path().into());
    shared.preferences(&legacy)?;
    let english = crate::language::Language::parse("en-US");
    shared.save_language(english)?;
    Preferences::save_language(&legacy, english)?;
    assert_eq!(
        file::read(&path, json!({}))?,
        json!({"LanguageCode":"en-US","Theme":"Dark","Unknown":42})
    );
    assert_eq!(
        fs::read_to_string(&legacy)?,
        "resident=true\nfuture=keep\nlanguage=en-US\n"
    );
    Ok(())
}

#[test]
fn wpf_bottom_right_background_overrides_local_settings_and_round_trips() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("window_settings.json");
    let legacy = tmp.path().join("preferences-v1.txt");
    fs::write(&legacy, "align_x=Start\nalign_y=Center\n").unwrap();
    let original = json!({
        "BackgroundImagePath": r"C:\画像\背景.png",
        "BackgroundImageStretch": "HalfSize",
        "BackgroundImageOpacity": 0.09,
        "BackgroundImageHorizontalAlignment": "End",
        "BackgroundImageVerticalAlignment": "End"
    });
    fs::write(&path, original.to_string()).unwrap();
    let mut shared = Shared::open(tmp.path().into());
    let (prefs, design) = shared.preferences(&legacy).unwrap();
    let expected = Design::parse(
        "background=C:\\画像\\背景.png\nstretch=HalfSize\nopacity=9\nalign_x=End\nalign_y=End",
    );
    assert_eq!(design, expected);

    // 左上に変更してから右下に戻し、差分保存を経たファイルをWPF版が解釈できることを確認。
    let mut top_left = design.clone();
    top_left.read_shared(&json!({
        "BackgroundImageHorizontalAlignment": "Start",
        "BackgroundImageVerticalAlignment": "Start"
    }));
    shared.save_preferences(&prefs, &top_left).unwrap();
    let changed = file::read(&path, json!({})).unwrap();
    assert_eq!(changed["BackgroundImageHorizontalAlignment"], "Start");
    assert_eq!(changed["BackgroundImageVerticalAlignment"], "Start");
    shared.save_preferences(&prefs, &design).unwrap();
    assert_eq!(file::read(&path, json!({})).unwrap(), original);
}

#[test]
fn pinned_recycle_bin_round_trips_without_allowing_arbitrary_shell_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let mut shared = Shared::open(tmp.path().into());
    let legacy = tmp.path().join("library-v1.txt");
    let bin = fast_explorer::navigation::BIN;
    fs::write(
        shared.favorites(),
        json!([
            {"Path":bin,"Name":"Recycle Bin","NameResourceKey":"RecycleBin","IsPinned":true},
            {"Path":"shell:Other","IsPinned":true},
            {"Path":"relative","IsPinned":true}
        ])
        .to_string(),
    )
    .unwrap();
    let mut list = shared.library(Library::default()).unwrap();
    assert_eq!(list.favorites.len(), 1);
    let mut item = list.favorites.pop().unwrap();
    assert!(item.pinned);
    assert_eq!(item.path, Path::new(bin));
    item.pinned = false;
    shared
        .save_library(&legacy, Edit::Save(item.clone()))
        .unwrap();
    assert_eq!(Library::read(&legacy).unwrap().favorites, [item]);
    let json = file::read(&shared.favorites(), json!([])).unwrap();
    assert_eq!(json[0]["NameResourceKey"], "RecycleBin");
    assert_eq!(json[0]["IsPinned"], false);
    assert_eq!(json.as_array().unwrap().len(), 3);
}

#[test]
fn virtual_favorites_keep_literal_keys_across_pin_rename_and_remove() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let mut shared = Shared::open(tmp.path().into());
    let legacy = tmp.path().join("library-v1.txt");
    let valid = [
        "tag:資料/É",
        r"tag:資料\É",
        "tag:資料/É/",
        "TAG:%TEMP%:📁",
        "SHELL:NetworkPlacesFolder",
        r"\\server",
        "//backup/",
        "shell:recyclebinfolder",
    ];
    // 同じ表示名、別のキー。未対応の項目は表示せず、保存時も元の JSON に残す。
    let mut rows: Vec<_> = valid
        .iter()
        .map(|path| json!({"Path":path,"Name":"作業","IsPinned":true,"Extra":42}))
        .collect();
    let unsupported = [
        "shell:Other",
        "shell:RecycleBinFolder/",
        "tag:  ",
        "tag:\nbad",
        "relative",
    ];
    rows.extend(unsupported.map(|path| json!({"Path":path})));
    fs::write(shared.favorites(), json!(rows).to_string())?;

    let list = shared.library(Library::default())?;
    assert_eq!(list.favorites.len(), valid.len());
    for path in valid {
        let item = list.find(Path::new(path)).unwrap();
        assert_eq!(item.path.as_os_str(), path);
        assert!(item.pinned);
    }
    let mut edited = list.find(Path::new(r"TAG:資料\é")).unwrap().clone();
    edited.name = "別の名前".into();
    edited.pinned = false;
    shared.save_library(&legacy, Edit::Save(edited.clone()))?;
    // 旧形式も独立して書き戻せ、区切り文字の異なるキーを上書きしない。
    Library::save(&legacy, Edit::Save(list.favorites[0].clone()))?;
    let local = Library::read(&legacy)?;
    assert_eq!(local.favorites.len(), 2);
    assert_eq!(local.find(Path::new(valid[1])), Some(&edited));
    assert!(local.find(Path::new(valid[0])).unwrap().pinned);
    let list = shared.save_library(&legacy, Edit::Remove(valid[2].into()))?;
    assert!(list.find(Path::new(valid[2])).is_none());
    rows.remove(2);
    rows[1]["Name"] = json!(edited.name);
    rows[1]["IsPinned"] = json!(false);
    assert_eq!(file::read(&shared.favorites(), json!([]))?, json!(rows));
    for path in unsupported {
        assert!(!Favorite::accepts(Path::new(path)));
    }
    // ファイルやフォルダーの履歴には、仮想パスを操作対象として渡さない。
    assert!(crate::library::decode("tag:資料/É").is_err());
    assert!(crate::library::decode("shell:NetworkPlacesFolder").is_err());
    Ok(())
}

#[test]
fn legacy_and_unknown_json_survive() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("window_settings.json");
    fs::write(
        &path,
        r#"{/* old */"Theme":"Dark","Other":{"url":"//,]","value":18446744073709551619,},}"#,
    )
    .unwrap();
    let mut shared = Shared::open(tmp.path().into());
    let (mut p, d) = shared.preferences(&tmp.path().join("legacy")).unwrap();
    assert_eq!(p.theme, ThemePreference::Dark);
    p.swipe = true;
    shared.save_preferences(&p, &d).unwrap();
    let result = file::read(&path, json!({})).unwrap();
    assert_eq!(result["Other"]["url"], "//,]");
    assert_eq!(result["Other"]["value"].to_string(), "18446744073709551619");
    fs::write(&path, b"{broken").unwrap();
    assert!(shared.save_preferences(&p, &d).is_err());
    assert_eq!(fs::read(path).unwrap(), b"{broken");
}

#[test]
fn stale_session_does_not_overwrite_split_or_unknown_fields() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("window_settings.json");
    let dir = tmp.path().to_str().unwrap();
    let initial = json!({"TabPaths":[dir,dir],"TabLocks":[true,false],"TabGroupIds":[null,"A"],
        "TabGroups":[{"Id":"A","Header":"仕事","Color":"#FF123456","IsExpanded":false,"More":{"kind":3}}]});
    fs::write(&path, initial.to_string()).unwrap();
    let mut first = Shared::open(tmp.path().into());
    let mut stale = Shared::open(tmp.path().into());
    let mut s = first.restore(&tmp.path().join("none")).unwrap().unwrap();
    let mut right = stale.restore(&tmp.path().join("none")).unwrap().unwrap();
    right.tabs.remove(0);
    s.split = Some(crate::session::Split {
        visible: true,
        right_active: true,
        ratio: 650,
        right: Box::new(right),
    });
    first.save_session(&s).unwrap();
    s.split = None;
    assert!(stale.save_session(&s).is_err());
    let result = file::read(&path, json!({})).unwrap();
    assert_eq!(result["IsSplitPaneEnabled"], true);
    assert_eq!(result["LeftPaneTabGroups"][0]["More"]["kind"], 3);
    assert_eq!(result["RightPaneTabPaths"].as_array().unwrap().len(), 1);
}

#[test]
fn unsupported_db_and_system_tags_are_protected() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path();
    assert!(sqlite::save(path, crate::tags::Edit::Remove(1)).is_err());
    let c = rusqlite::Connection::open(path.join("data.db")).unwrap();
    c.execute("UPDATE meta SET value='99' WHERE key='schema_version'", [])
        .unwrap();
    assert!(sqlite::save(path, crate::tags::Edit::Add(Tag::default(), None)).is_err());
    assert_eq!(
        c.query_row("SELECT count(*) FROM tag_keys", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        5
    );
}

#[test]
fn legacy_tags_import_once_without_replacing_existing_keys() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let old = root.join("tags-v1.txt");
    let tag = Tag {
        name: "仕事".into(),
        ..Default::default()
    };
    let folder = root.join("取引先😀");
    crate::tags::Tags::save(
        &old,
        crate::tags::Edit::Add(tag.clone(), Some(Targets::Single(folder.clone()))),
    )
    .unwrap();
    let original = fs::read(&old).unwrap();
    sqlite::save(root, crate::tags::Edit::Add(tag, None)).unwrap();
    let data = sqlite::read(root, &old).unwrap();
    assert_eq!(data.definitions.len(), 6);
    assert!(data.has(&folder, 6));
    sqlite::save(
        root,
        crate::tags::Edit::Assign(6, Targets::Single(folder.clone()), false),
    )
    .unwrap();
    assert!(!sqlite::read(root, &old).unwrap().has(&folder, 6));
    assert_eq!(fs::read(old).unwrap(), original);
}

#[test]
fn launch_request_rejects_another_implementation_or_relative_path() {
    let parse = |target: &str, kind: &str, path: &str| {
        launch::parse(vec![
            target.into(),
            "ab".repeat(16).into(),
            kind.into(),
            path.into(),
        ])
    };
    assert!(parse("WPF", "Open", r"C:\").is_err());
    assert!(parse("Rust", "Open", "relative").is_err());
    assert!(parse("Rust", "Other", r"C:\").is_err());
    for kind in ["Open", "NewWindow"] {
        assert_eq!(
            parse("Rust", kind, r"C:\").unwrap().as_deref(),
            Some(Path::new(r"C:\"))
        );
    }
}

// scripts/Test-Interop.ps1 からだけ起動。親が発行した専用ディレクトリ以外は拒否する。
#[test]
#[ignore = "C# と同じ隔離プロファイルを使用"]
fn peer() {
    let root = directory().unwrap();
    assert!(root.join(".interop-test").is_file());
    let mode = std::env::var("FAST_INTEROP_CASE").unwrap();
    let mut shared = Shared::open(root.clone());
    let file = root.join("window_settings.json");
    let legacy = root.join("session-v1.txt");
    let (mut p, d) = shared
        .preferences(&root.join("preferences-v1.txt"))
        .unwrap();
    let db = root.join("data.db");
    let folder = root.join("日本語😀");
    let label = Tag {
        name: "Rust新規".into(),
        order: 72,
        color: [2, 3, 4],
    };
    let add = || crate::tags::Edit::Add(label.clone(), Some(Targets::Single(folder.clone())));
    let save_width = || {
        crate::columns::shared::save_width(
            &root,
            &folder,
            crate::columns::Change::Width(0, fast_explorer::entries::Column::Name, 321.0),
            ticks(),
        )
        .unwrap();
    };
    match mode.as_str() {
        "from-csharp" => {
            assert_eq!(p.theme, ThemePreference::Dark);
            assert_eq!(p.density, crate::preferences::Density::Comfortable);
            let mut s = shared.restore(&legacy).unwrap().unwrap();
            assert!(s.vertical && s.tabs[0].locked && s.active == 1);
            assert!(!s.groups[&1].expanded);
            let right = s.split.as_mut().unwrap();
            assert!(right.visible && right.right.tabs.len() == 2);
            right.right.tabs.pop();
            s.groups.get_mut(&1).unwrap().name = "Rust改名".into();
            p.theme = ThemePreference::Light;
            shared.save_preferences(&p, &d).unwrap();
            shared.save_session(&s).unwrap();
            let settings: serde_json::Value =
                serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
            assert_eq!(settings["KeepRunningInBackground"], true);
            let list = shared.library(Library::default()).unwrap();
            assert_eq!(list.find(&folder).unwrap().name, "WPF");
            shared
                .save_library(
                    &root.join("library-v1.txt"),
                    Edit::Save(Favorite {
                        path: folder.clone(),
                        name: "Rust".into(),
                        pinned: false,
                    }),
                )
                .unwrap();
            let tags = sqlite::read(&root, &root.join("tags-v1.txt")).unwrap();
            let id = *tags
                .definitions
                .iter()
                .find(|(_, t)| t.name == "CSharp")
                .unwrap()
                .0;
            assert!(tags.has(&folder, id));
            sqlite::save(
                &root,
                crate::tags::Edit::Update(
                    id,
                    Tag {
                        name: "Rust更新".into(),
                        ..Default::default()
                    },
                ),
            )
            .unwrap();
            sqlite::save(&root, add()).unwrap();
            save_width();
        }
        "create" => {
            p.theme = ThemePreference::Dark;
            shared.save_preferences(&p, &d).unwrap();
            let s = Session::parse(&format!(
                "0 true true\n-\nG\t1\t10\t20\t30\ttrue\t共同\n1:L0\tfalse\t13\t{}\t\n",
                folder.display()
            ))
            .unwrap();
            shared.save_session(&s).unwrap();
            sqlite::save(&root, add()).unwrap();
        }
        "check" => {
            assert_eq!(p.theme, ThemePreference::Light);
            let s = shared.restore(&legacy).unwrap().unwrap();
            assert_eq!(s.groups[&1].name, "C#再編集");
            assert!(
                sqlite::read(&root, &root.join("tags-v1.txt"))
                    .unwrap()
                    .definitions
                    .values()
                    .any(|t| t.name == "CSharp更新")
            );
        }
        "race" => {
            fs::write(root.join("rust.ready"), "").unwrap();
            let t = Instant::now();
            while !root.join("csharp.ready").exists() {
                assert!(t.elapsed() < Duration::from_secs(15));
                std::thread::sleep(Duration::from_millis(5));
            }
            p.swipe = true;
            shared.save_preferences(&p, &d).unwrap();
            shared
                .save_library(&root.join("library-v1.txt"), Edit::Folder(folder.clone()))
                .unwrap();
            sqlite::save(&root, add()).unwrap();
        }
        "blocked" => {
            // WAL 中の読み取りには未コミットの名前変更が見えてはいけない。
            let mut database = sqlite::Database::default();
            let tags = database.read(&root, &root.join("tags-v1.txt")).unwrap();
            assert_eq!(tags.definitions[&1].name, "Home");
            save_width();
            // 保存スレッドが通常待機だけを許可した場合。テスト専用の save は
            // 最初の問い合わせで待機を断るので、製品と同じ経路を通す。
            let mut initial_wait = false;
            let mut interrupted = false;
            let start = Instant::now();
            let error = database
                .save_with_status(&root, &tags, add(), |interval, initial| {
                    if initial {
                        initial_wait = true;
                        std::thread::sleep(interval);
                        true
                    } else {
                        interrupted = true;
                        false
                    }
                })
                .err()
                .expect("write must be blocked");
            assert_eq!(
                error
                    .get_ref()
                    .and_then(|e| e.downcast_ref::<rusqlite::Error>())
                    .and_then(|e| e.sqlite_error_code()),
                Some(rusqlite::ErrorCode::DatabaseBusy)
            );
            assert!(start.elapsed() >= Duration::from_millis(1500));
            assert!(initial_wait && interrupted);
            let current = database.read(&root, &root.join("tags-v1.txt")).unwrap();
            assert_eq!(current.definitions, tags.definitions);

            // 次の保存は待機を継続。実際の競合が確認できてからWPFに解放を依頼する。
            let mut waiting = false;
            let (saved, _) = database
                .save_with_status(&root, &tags, add(), |interval, _| {
                    if !waiting {
                        fs::write(root.join("release"), "").unwrap();
                        waiting = true;
                    }
                    std::thread::sleep(interval);
                    true
                })
                .unwrap();
            assert!(waiting);
            assert_eq!(saved.definitions.len(), tags.definitions.len() + 1);
            assert_eq!(saved.definitions[&1].name, "Home");
        }
        "rust-writer" => {
            // WPFとRustのどちらから読んでも、確定前の改名は見えない。
            fs::create_dir_all(&folder).unwrap();
            sqlite::save(&root, add()).unwrap();
            save_width();
            let mut c = rusqlite::Connection::open(&db).unwrap();
            let tx = c
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                .unwrap();
            assert_eq!(
                tx.execute(
                    "UPDATE tag_keys SET display_name='Rust確定' WHERE display_name='Rust新規'",
                    [],
                )
                .unwrap(),
                1
            );
            fs::write(root.join("holding"), "").unwrap();
            let start = Instant::now();
            while !root.join("release").exists() {
                assert!(start.elapsed() < Duration::from_secs(20));
                std::thread::sleep(Duration::from_millis(5));
            }
            tx.commit().unwrap();
        }
        "stale-writer" => {
            let mut database = sqlite::Database::default();
            let legacy_tags = root.join("tags-v1.txt");
            let before = database.read(&root, &legacy_tags).unwrap();
            let (&id, _) = before
                .definitions
                .iter()
                .find(|(_, t)| t.name == "Rust新規")
                .unwrap();
            assert!(before.has(&folder, id));
            let edit = crate::tags::Edit::Update(
                id,
                Tag {
                    name: "古い編集".into(),
                    ..label
                },
            );
            let mut waited = false;
            let error = database
                .save_with_status(&root, &before, edit, |interval, _| {
                    if !waited {
                        fs::write(root.join("release"), "").unwrap();
                        waited = true;
                    }
                    std::thread::sleep(interval);
                    true
                })
                .err()
                .expect("古い編集は拒否される");
            assert!(waited);
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
            let current = database.read(&root, &legacy_tags).unwrap();
            assert_eq!(current.definitions[&id].name, "Rust確定");
            assert!(current.has(&folder, id));
        }
        "recover" => {
            fs::write(root.join("recovering"), "").unwrap();
            p.swipe = true;
            shared.save_preferences(&p, &d).unwrap();
            sqlite::save(&root, add()).unwrap();
        }
        "ready" => launch::notify_wpf().unwrap(),
        "bench" => {
            let c = rusqlite::Connection::open(db).unwrap();
            println!(
                "SQLite {} {:?}",
                rusqlite::version(),
                c.prepare("PRAGMA compile_options")
                    .unwrap()
                    .query_map([], |r| r.get::<_, String>(0))
                    .unwrap()
                    .flatten()
                    .collect::<Vec<_>>()
            );
            let mut database = sqlite::Database::default();
            for i in 0..11 {
                let start = Instant::now();
                let mut store = Shared::open(root.clone());
                let (mut p, design) = store.preferences(&legacy).unwrap();
                let loaded = start.elapsed();
                let _ = store.restore(&legacy).unwrap();
                let session = start.elapsed();
                p.swipe = !p.swipe;
                store.save_preferences(&p, &design).unwrap();
                let saved = start.elapsed();
                let before = database.read(&root, &root.join("tags-v1.txt")).unwrap();
                let read = start.elapsed();
                database
                    .save(
                        &root,
                        &before,
                        crate::tags::Edit::Assign(1, Targets::Single(folder.clone()), i % 2 == 0),
                    )
                    .unwrap();
                let written = start.elapsed();
                if i > 0 {
                    println!(
                        "sample,Rust,{},{},{},{},{}",
                        loaded.as_micros(),
                        (session - loaded).as_micros(),
                        (saved - session).as_micros(),
                        (read - saved).as_micros(),
                        (written - read).as_micros()
                    );
                }
            }
        }
        _ => panic!("unknown test case"),
    }
    assert!(file.is_file());
}
