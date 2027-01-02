//! テスト用の保存先だけを使い、実際の GPUI 窓でセッションを検証する。
use super::*;
use crate::gui::{window::Launch, window_options, window_test::desktop};
use gpui::{AppContext, AsyncApp, WindowHandle};
use std::time::Instant;

async fn open(mut profile: Profile, launch: Launch, cx: &mut AsyncApp) -> WindowHandle<Explorer> {
    let (saved, split, _) = launch.open(&mut profile);
    cx.open_window(window_options(), move |w, cx| {
        cx.new(|cx| {
            let workspace = cx.new(|cx| Workspace::new(Library::load(&profile.data), cx));
            let mut root = Explorer::new(saved, Instant::now(), false, workspace, w, cx);
            root.setup_appearance(&profile.data);
            root.profile = profile;
            root.install_window(w, cx);
            if split {
                root.split(w, cx);
            }
            root
        })
    })
    .await
    .unwrap()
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
                root.capture_session(cx).unwrap();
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
