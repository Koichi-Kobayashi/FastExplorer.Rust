//! 実際の GPUI 窓にだけキーを届ける。対象は毎回作る専用ディレクトリに限定する。
use super::*;
use crate::gui::window_test::key;
use std::fs;

async fn wait(
    win: WindowHandle<Explorer>,
    cx: &mut AsyncApp,
    phase: &str,
    ready: impl Fn(&Explorer) -> bool,
) {
    for _ in 0..120 {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(25))
            .await;
        if win.read_with(cx, |root, _| ready(root)).unwrap() {
            return;
        }
    }
    let status = win
        .read_with(cx, |root, _| root.ops.status().map(str::to_owned))
        .unwrap();
    panic!("{phase}: {status:?}");
}

async fn tagged(dir: &Path, paths: &[PathBuf], cx: &mut AsyncApp) -> WindowHandle<Explorer> {
    let cfg = dir.join("settings");
    fs::create_dir(&cfg).unwrap();
    Profile::read(&cfg)
        .unwrap()
        .write(json!({"TabPaths":["tag:確認"],"Tags":{"確認":paths}}))
        .unwrap();
    let win = open(Profile::read(&cfg).unwrap(), Launch::Restore, cx).await;
    wait(win, cx, "タグの表示", |app| {
        app.virtual_item_key(paths.len() - 1).is_some()
    })
    .await;
    win.update(cx, |root, w, cx| root.focus_list(w, cx))
        .unwrap();
    key(win, "ctrl-a", false, cx);
    wait(win, cx, "選択", |app| {
        app.tag_selection()
            .is_some_and(|s| s.paths().count() == paths.len())
    })
    .await;
    win
}

#[test]
#[ignore = "タグ一覧の F2 と Esc・確定・Undo・Redo を専用窓で確認"]
fn tagged_rename_uses_leaf_and_replays_tag_assignment() {
    desktop(async |cx| {
        let dir = tempfile::tempdir_in(std::env::current_dir().unwrap().join("target")).unwrap();
        let path = dir.path().join("初期😀.txt");
        let next = dir.path().join("変更🌸.txt");
        let conflict = dir.path().join("既存.txt");
        fs::write(&conflict, b"keep").unwrap();
        fs::write(&path, b"original").unwrap();
        let win = tagged(dir.path(), std::slice::from_ref(&path), cx).await;
        for accept in [false, true] {
            key(win, "f2", false, cx);
            wait(win, cx, "行内編集", |app| app.rename_input(0).is_some()).await;
            if accept {
                win.update(cx, |app, _, cx| {
                    app.rename_input(0).unwrap().update(cx, |input, cx| {
                        input.set_text("既存.txt".into(), cx);
                    });
                })
                .unwrap();
                key(win, "enter", false, cx);
                wait(win, cx, "同名衝突後の再編集", |app| {
                    app.rename_input(0).is_some()
                })
                .await;
                assert_eq!(fs::read(&conflict).unwrap(), b"keep");
                assert_eq!(fs::read(&path).unwrap(), b"original");
            }
            win.update(cx, |app, _, cx| {
                app.rename_input(0).unwrap().update(cx, |input, cx| {
                    assert_eq!(
                        input.text(),
                        if accept {
                            "既存.txt"
                        } else {
                            "初期😀.txt"
                        }
                    );
                    input.set_text("変更🌸.txt".into(), cx);
                });
            })
            .unwrap();
            key(win, if accept { "enter" } else { "escape" }, false, cx);
            if !accept {
                assert!(path.exists() && !next.exists());
            }
        }
        for (chord, expected) in [
            (None, &next),
            (Some("ctrl-z"), &path),
            (Some("ctrl-y"), &next),
        ] {
            if let Some(k) = chord {
                key(win, k, false, cx);
            }
            wait(win, cx, "タグの追従", |app| {
                !app.ops.blocks_refresh()
                    && app.library.borrow().tags["確認"][0] == *expected
                    && app.virtual_item_key(0).is_some()
            })
            .await;
            assert_eq!(fs::read(expected).unwrap(), b"original");
        }
        win.update(cx, |_, w, _| w.remove_window()).unwrap();
    });
}

async fn confirm(win: WindowHandle<Explorer>, cx: &mut AsyncApp) {
    key(win, "tab", false, cx);
    key(win, "enter", false, cx);
    wait(win, cx, "実行の完了", |app| !app.ops.blocks_refresh()).await;
}

#[test]
#[ignore = "テスト用フォルダーでのみ実行。確認後の同名差し替えと完全削除を検査"]
fn tagged_delete_confirms_and_rejects_replacement_in_another_parent() {
    desktop(async |cx| {
        let dir = tempfile::tempdir_in(std::env::current_dir().unwrap().join("target")).unwrap();
        let files = ["甲", "乙"].map(|p| {
            let folder = dir.path().join(p);
            fs::create_dir(&folder).unwrap();
            let file = folder.join("同名😀.txt");
            fs::write(&file, b"first").unwrap();
            file
        });
        let win = tagged(dir.path(), &files, cx).await;
        for shortcut in ["delete", "shift-delete"] {
            key(win, shortcut, false, cx);
            wait(win, cx, "削除確認", |app| app.ops.modal()).await;
            key(win, "enter", false, cx);
            assert!(files.iter().all(|path| path.exists()));
        }
        key(win, "shift-delete", false, cx);
        wait(win, cx, "完全削除確認", |app| app.ops.modal()).await;
        let backup = dir.path().join("退避.txt");
        fs::rename(&files[1], &backup).unwrap();
        fs::write(&files[1], b"new").unwrap();
        confirm(win, cx).await;
        assert_eq!(fs::read(&files[0]).unwrap(), b"first");
        assert_eq!(fs::read(&files[1]).unwrap(), b"new");
        wait(win, cx, "再取得", |app| {
            app.virtual_item_key(1).is_some()
        })
        .await;
        key(win, "ctrl-a", false, cx);
        key(win, "shift-delete", false, cx);
        wait(win, cx, "再確認", |app| app.ops.modal()).await;
        confirm(win, cx).await;
        assert!(files.iter().all(|path| !path.exists()));
        assert_eq!(fs::read(backup).unwrap(), b"first");
        win.update(cx, |_, w, _| w.remove_window()).unwrap();
    });
}

#[test]
#[ignore = "実ごみ箱に新しい検証用ファイルだけを送り、同じ履歴で取り消す"]
fn tagged_recycle_and_undo_only_new_test_file() {
    desktop(async |cx| {
        let dir = tempfile::Builder::new()
            .prefix("gpui-tag-bin-")
            .rand_bytes(16)
            .tempdir_in(std::env::current_dir().unwrap().join("target"))
            .unwrap();
        let path = dir.path().join("検証用😀.txt");
        fs::write(&path, b"undo").unwrap();
        let win = tagged(dir.path(), std::slice::from_ref(&path), cx).await;
        key(win, "delete", false, cx);
        wait(win, cx, "ごみ箱の確認", |app| app.ops.modal()).await;
        confirm(win, cx).await;
        assert!(!path.exists());
        key(win, "ctrl-z", false, cx);
        wait(win, cx, "元に戻す", |app| {
            path.exists() && app.virtual_item_key(0).is_some() && !app.ops.blocks_refresh()
        })
        .await;
        assert_eq!(fs::read(path).unwrap(), b"undo");
        win.update(cx, |_, w, _| w.remove_window()).unwrap();
    });
}
