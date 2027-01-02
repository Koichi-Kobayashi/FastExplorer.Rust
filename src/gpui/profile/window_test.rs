//! テスト用の保存先だけを使い、実際の GPUI 窓でセッションを検証する。
use super::*;
use crate::gui::{window::Launch, window_options, window_test::desktop};
use gpui::{AppContext, AsyncApp, WindowHandle};
use std::time::Instant;

mod tag_actions;

async fn request_close(window: WindowHandle<Explorer>, cx: &mut AsyncApp) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE},
    };
    window
        .update(cx, |_, w, _| {
            let RawWindowHandle::Win32(handle) =
                HasWindowHandle::window_handle(w).unwrap().as_raw()
            else {
                panic!("Windows 専用の検証です")
            };
            // このテスト自身が作った窓に限り、OS の閉じる要求を送る。
            unsafe {
                PostMessageW(
                    Some(HWND(handle.hwnd.get() as *mut _)),
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                )
            }
            .unwrap();
        })
        .unwrap();
    for _ in 0..100 {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(20))
            .await;
        if window
            .read_with(cx, |root, _| root.save_failure.is_some())
            .unwrap_or(true)
        {
            return;
        }
    }
    panic!("閉じる要求に応答しませんでした");
}

#[test]
#[ignore = "隔離した設定でタグの解除と再起動を確認"]
fn unassigning_multiple_files_refreshes_both_panes_and_survives_restart() {
    desktop(async |cx| {
        let dir = tempfile::tempdir().unwrap();
        let files = ["報告書.txt", "図😀.txt"].map(|name| dir.path().join(name));
        for path in &files {
            std::fs::write(path, b"keep").unwrap();
        }
        let read = || Profile::read(dir.path()).unwrap();
        read().write(json!({
            "IsSplitPaneEnabled":true,"LeftPaneTabPaths":["tag:資料"],"RightPaneTabPaths":["tag:資料"],
            "Tags":{"資料":files}
        })).unwrap();
        let mut win = open(read(), Launch::Restore, cx).await;
        for phase in 0..3 {
            if phase == 2 {
                win = open(read(), Launch::Restore, cx).await;
            }
            let ready = |root: &Explorer, cx: &gpui::App| {
                let lib = root.library.borrow();
                let members = &lib.tags["資料"];
                members.len() == if phase == 0 { 2 } else { 0 }
                    && [root, root.layout.right.as_ref().unwrap().read(cx)]
                        .iter()
                        .all(|pane| {
                            pane.special.same_members(Some(members))
                                && pane.virtual_item_key(0).is_some() == (phase == 0)
                        })
            };
            for _ in 0..100 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(25))
                    .await;
                if win.read_with(cx, ready).unwrap() {
                    break;
                }
            }
            assert!(win.read_with(cx, ready).unwrap());
            win.update(cx, |root, w, cx| {
                if phase == 0 {
                    root.test_unassign_selection(w, cx);
                } else {
                    assert!(root.prepare_close(w, cx));
                    w.remove_window();
                }
            })
            .unwrap();
        }
        for path in &files {
            assert_eq!(std::fs::read(path).unwrap(), b"keep");
        }
    });
}

#[test]
#[ignore = "対話デスクトップで GPUI の検証窓を開くため、単独で実行"]
fn last_child_keeps_parent_session_after_os_close() {
    desktop(async |cx| {
        let dir = tempfile::tempdir().unwrap();
        let read = || Profile::read(dir.path()).unwrap();
        read().write(json!({"TabPaths":["tag:親"]})).unwrap();
        let parent = open(read(), Launch::Restore, cx).await;
        let workspace = parent
            .update(cx, |root, _, _| {
                root.dark = Some(true);
                root.workspace.clone()
            })
            .unwrap();
        let child = cx
            .open_window(window_options(), move |w, cx| {
                cx.new(|cx| {
                    let mut app = Explorer::new(
                        Saved::new("tag:子".into()),
                        Instant::now(),
                        false,
                        workspace,
                        w,
                        cx,
                    );
                    app.install_window(w, cx);
                    app
                })
            })
            .await
            .unwrap();
        request_close(parent, cx).await;
        assert!(read().data.get("Theme").is_none());
        child
            .update(cx, |app, w, cx| {
                app.library
                    .borrow_mut()
                    .favorites
                    .push(("tag:子".into(), "追加".into(), true));
                app.close_pane(w, cx);
                assert!(app.save_failure.is_none());
            })
            .unwrap();
        let result = read().data;
        assert_eq!(result["Theme"], "Dark");
        assert_eq!(result["TabPaths"], json!(["tag:親"]));
        assert_eq!(result["Favorites"][0]["Name"], "追加");
    });
}

#[test]
#[ignore = "対話デスクトップで GPUI の検証窓を開くため、単独で実行"]
fn protected_session_requires_explicit_discard_or_recovery_after_edits() {
    desktop(async |cx| {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        for original in [
            "{".to_owned(),
            json!({"TabPaths":["tag:品質","future:unsupported"],"KeepRunningInBackground":true})
                .to_string(),
        ] {
            std::fs::write(&file, &original).unwrap();
            let profile = Profile::open_normal(Some(dir.path()));
            assert!(profile.warning.is_some());
            let window = open(profile, Launch::Restore, cx).await;
            window
                .update(cx, |root, _, _| {
                    root.dark = Some(true);
                    root.library.borrow_mut().favorites.push((
                        "tag:品質".into(),
                        "品質".into(),
                        true,
                    ));
                })
                .unwrap();
            request_close(window, cx).await;
            window
                .update(cx, |root, w, cx| {
                    assert!(matches!(root.save_failure, Some(SaveFailure::Pending(_))));
                    root.retry_close(w, cx);
                    assert!(matches!(root.save_failure, Some(SaveFailure::Pending(_))));
                    root.recover_settings(cx);
                    let Some(SaveFailure::Recovered(copy)) = &root.save_failure else {
                        panic!("設定の退避に失敗しました");
                    };
                    assert_eq!(copy.parent(), Some(dir.path()));
                    assert_ne!(copy, &file);
                    let saved = json_file::read(copy, json!({})).unwrap();
                    assert_eq!(saved["Theme"], "Dark");
                    assert_eq!(saved["Favorites"][0]["Path"], "tag:品質");
                    if original != "{" {
                        assert_eq!(saved["TabPaths"], json!(["tag:品質"]));
                        assert_eq!(saved["KeepRunningInBackground"], true);
                    }
                    w.remove_window();
                })
                .unwrap();
            assert_eq!(std::fs::read_to_string(&file).unwrap(), original);
        }
    });
}

#[test]
#[ignore = "対話デスクトップで GPUI の検証窓を開くため、単独で実行"]
fn competing_windows_merge_or_stay_open_for_recovery_and_retry() {
    desktop(async |cx| {
        let dir = tempfile::tempdir().unwrap();
        let read = || Profile::read(dir.path()).unwrap();
        read().write(json!({"TabPaths":["tag:元"]})).unwrap();
        // 別プロセスと同じくディスク以外の保存状態を共有しない。
        let a = open(read(), Launch::Restore, cx).await;
        let b = open(read(), Launch::Restore, cx).await;
        cx.background_executor()
            .timer(std::time::Duration::from_millis(130))
            .await;
        a.update(cx, |root, w, cx| {
            root.pages.push(Page::new(20, "tag:資料".into()));
            root.pages[1].tab.locked = true;
            root.active = 1;
            root.library
                .borrow_mut()
                .favorites
                .push(("tag:資料".into(), "資料".into(), true));
            assert!(root.prepare_close(w, cx));
            w.remove_window();
        })
        .unwrap();
        b.update(cx, |root, w, cx| {
            root.library
                .borrow_mut()
                .favorites
                .push(("tag:品質".into(), "品質".into(), false));
            assert!(root.prepare_close(w, cx));
            w.remove_window();
        })
        .unwrap();
        let doc = read();
        assert_eq!(doc.data["TabPaths"], json!(["tag:元", "tag:資料"]));
        assert_eq!(doc.data["TabLocks"], json!([false, true]));
        assert_eq!(doc.data["SelectedTabIndex"], 1);
        assert_eq!(doc.data["Favorites"][1]["Name"], "品質");
        let window = open(doc, Launch::Restore, cx).await;
        let mut changed = read().data;
        changed["Theme"] = json!("Light");
        read().write(changed.clone()).unwrap();
        window
            .update(cx, |root, _, _| {
                assert_eq!(root.tab().path(), Path::new("tag:資料"));
                root.dark = Some(true);
            })
            .unwrap();
        request_close(window, cx).await;
        cx.background_executor()
            .timer(std::time::Duration::from_millis(100))
            .await;
        window
            .update(cx, |root, w, cx| {
                let Some(SaveFailure::Pending(reason)) = &root.save_failure else {
                    panic!("警告がありません")
                };
                assert!(reason.contains("Theme"));
                assert!(!root.prepare_close(w, cx));
                root.retry_close(w, cx);
                assert!(matches!(root.save_failure, Some(SaveFailure::Pending(_))));
                root.recover_settings(cx);
                let Some(SaveFailure::Recovered(path)) = &root.save_failure else {
                    panic!("退避失敗")
                };
                assert_eq!(path.parent(), Some(dir.path()));
                assert_eq!(json_file::read(path, json!({})).unwrap()["Theme"], "Dark");
                assert_eq!(read().data, changed);
                root.save_failure = None;
                root.dark = Some(false);
                root.sidebar = !root.sidebar;
                root.retry_close(w, cx);
                assert!(root.save_failure.is_none());
                assert_eq!(read().data["IsNavigationPaneOpen"], root.sidebar);
            })
            .unwrap();
        assert_eq!(read().data["Theme"], "Light");
    });
}

async fn open(mut profile: Profile, launch: Launch, cx: &mut AsyncApp) -> WindowHandle<Explorer> {
    profile.activate_language();
    let (saved, split, _) = launch.open(&mut profile);
    cx.open_window(window_options(), move |w, cx| {
        cx.new(|cx| {
            let workspace = cx.new(|_| Workspace::new(Library::load(&profile.data)));
            let mut root = Explorer::new(saved, Instant::now(), false, workspace, w, cx);
            root.setup_appearance(&profile.data);
            root.profile = profile;
            if split {
                root.split(w, cx);
            }
            root.install_window(w, cx);
            root
        })
    })
    .await
    .unwrap()
}

#[test]
#[ignore = "対話デスクトップで GPUI の検証窓を開くため、単独で実行"]
fn language_survives_split_recreation_child_window_and_restart() {
    desktop(async |cx| {
        let dir = tempfile::tempdir().unwrap();
        let read = || Profile::read(dir.path()).unwrap();
        read()
            .write(json!({"LanguageCode":"ja-JP","TabPaths":["tag:品質"]}))
            .unwrap();
        let parent = open(read(), Launch::Restore, cx).await;
        let check = |expected| assert_eq!(crate::language::current().code(), expected);
        parent
            .update(cx, |root, w, cx| {
                check("ja-JP");
                root.settings(w, cx);
                root.choose_language(Language::shared("en-US"), cx);
                assert!(root.accept_settings(w, cx));
                root.split(w, cx);
                assert!(root.layout.shown);
                check("en-US");
                root.split(w, cx);
                assert!(!root.layout.shown);
                root.split(w, cx);
                root.layout
                    .right
                    .as_ref()
                    .unwrap()
                    .update(cx, |pane, cx| pane.close_pane(w, cx));
            })
            .unwrap();
        parent
            .update(cx, |root, w, cx| {
                assert!(root.layout.right.is_none());
                root.split(w, cx);
                assert!(root.layout.shown);
                check("en-US");
                root.open_folder_window("tag:子".into(), cx);
            })
            .unwrap();
        for _ in 0..100 {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(20))
                .await;
            if cx.update(|cx| cx.windows().len() == 2) {
                break;
            }
        }
        let child = cx.update(|cx| {
            cx.windows()
                .into_iter()
                .find(|w| *w != parent.into())
                .unwrap()
                .downcast::<Explorer>()
                .unwrap()
        });
        parent
            .update(cx, |root, w, cx| {
                root.settings(w, cx);
                root.choose_language(Language::shared("fr-FR"), cx);
                assert!(root.accept_settings(w, cx));
            })
            .unwrap();
        child
            .update(cx, |root, w, cx| {
                root.split(w, cx);
                assert!(root.layout.shown);
                check("fr-FR");
            })
            .unwrap();
        request_close(child, cx).await;
        request_close(parent, cx).await;
        assert_eq!(read().data["LanguageCode"], "fr-FR");
        // 再起動前のスレッドの値が残っただけでは合格しないようにする。
        Language::shared("ja-JP").activate();
        let restored = open(read(), Launch::Restore, cx).await;
        restored
            .update(cx, |root, w, _| {
                assert!(root.layout.shown && root.layout.right.is_some());
                check("fr-FR");
                w.remove_window();
            })
            .unwrap();
    });
}

#[test]
#[ignore = "対話デスクトップで GPUI の検証窓を開くため、単独で実行"]
fn renamed_tag_remains_open_in_both_panes_and_after_restart() {
    use crate::gui::model::Action;
    desktop(async |cx| {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("報告書.txt");
        std::fs::write(&file, b"sample").unwrap();
        let read = || Profile::read(dir.path()).unwrap();
        read().write(json!({
            "IsSplitPaneEnabled":true,"LeftPaneTabPaths":["tag:資料"],"RightPaneTabPaths":["tag:資料"],
            "Tags":{"資料":[file]},"TagColors":{"資料":42},
            "Favorites":[{"Name":"資料","Path":"tag:資料","IsPinned":true}]
        })).unwrap();
        for first in [true, false] {
            let win = open(read(), Launch::Restore, cx).await;
            if first {
                win.update(cx, |root, w, cx| {
                    root.submit_test_tag_name("資料", "文書", w, cx)
                })
                .unwrap();
                win.update(cx, |root, _, cx| {
                    root.go(Action::Visit(PathBuf::new()), cx);
                    assert_eq!(root.tab().history.back(), Some(Path::new("tag:資料")));
                    root.go(Action::Back, cx);
                })
                .unwrap();
            }
            for _ in 0..80 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(25))
                    .await;
                if win
                    .read_with(cx, |root, cx| {
                        let library = root.library.borrow();
                        let right = root.layout.right.as_ref().unwrap().read(cx);
                        [root, right]
                            .iter()
                            .all(|pane| pane.special.same_members(Some(&library.tags["資料"])))
                    })
                    .unwrap()
                {
                    break;
                }
            }
            win.update(cx, |root, w, cx| {
                {
                    let library = root.library.borrow();
                    assert_eq!(library.tag_label("資料"), "文書");
                    assert_eq!(library.tags["資料"].as_slice(), std::slice::from_ref(&file));
                    assert_eq!(library.favorites[0].0, Path::new("tag:資料"));
                    for pane in [&*root, root.layout.right.as_ref().unwrap().read(cx)] {
                        assert_eq!(pane.tab().path(), Path::new("tag:資料"));
                        assert!(pane.special.same_members(Some(&library.tags["資料"])));
                    }
                }
                assert!(root.prepare_close(w, cx));
                w.remove_window();
            })
            .unwrap();
        }
    });
}

#[test]
#[ignore = "対話デスクトップで GPUI の検証窓を開くため、単独で実行"]
fn independent_window_saves_preferences_and_restores_previous_split() {
    desktop(async |cx| {
        let dir = tempfile::tempdir().unwrap();
        let read = || Profile::read(dir.path()).unwrap();
        let saved = json!({
            "IsSplitPaneEnabled":true, "LeftPaneTabPaths":["","tag:品質"],
            "SelectedLeftPaneTabIndex":1, "LeftPaneTabLocks":[false,true],
            "RightPaneTabPaths":["tag:資料"], "Ratio":0.37, "Width":1400, "X":100,
            "RightActive":true, "TabPaths":["tag:元"]
        });
        read().write(saved.clone()).unwrap();
        let window = open(read(), Launch::Single(dir.path().into(), None), cx).await;
        window
            .update(cx, |root, w, cx| {
                assert!(!root.layout.shown);
                root.split(w, cx);
                assert_eq!(
                    root.layout.right.as_ref().unwrap().read(cx).tab().path(),
                    Path::new("")
                );
                root.dark = Some(true);
                {
                    let mut lib = root.workspace.read(cx).library.borrow_mut();
                    lib.favorites.push((dir.path().into(), "作業".into(), true));
                    lib.tags
                        .insert("品質".into(), Arc::new(vec![dir.path().into()]));
                }
                assert!(root.prepare_close(w, cx));
                w.remove_window();
            })
            .unwrap();
        let doc = read();
        for (key, value) in saved.as_object().unwrap() {
            assert_eq!(&doc.data[key], value, "{key}");
        }
        assert_eq!(doc.data["Favorites"][0]["Name"], "作業");
        assert_eq!(doc.data["Tags"]["品質"][0], json!(dir.path()));
        let restored = open(doc, Launch::Restore, cx).await;
        restored
            .update(cx, |root, w, cx| {
                assert_eq!(root.dark, Some(true));
                assert!(root.layout.shown && root.tab().locked);
                assert_eq!(root.tab().path(), Path::new("tag:品質"));
                assert_eq!(
                    root.layout.right.as_ref().unwrap().read(cx).tab().path(),
                    Path::new("tag:資料")
                );
                w.remove_window();
            })
            .unwrap();
    });
}
