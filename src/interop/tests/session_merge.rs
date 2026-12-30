use super::*;

fn open(root: &Path) -> io::Result<(Shared, Session)> {
    let mut shared = Shared::open(root.to_owned());
    let s = shared.restore(&root.join("session-v1.txt"))?.unwrap();
    assert!(shared.session_warning.is_none());
    Ok((shared, s))
}

#[test]
fn language_restart_keeps_the_original_comparison_through_handoff() -> io::Result<()> {
    use crate::settings::{Save, Store};
    use crate::window_transfer::decode_language_restart;
    use std::sync::mpsc;

    #[derive(Clone, Copy)]
    enum Peer {
        None,
        EarlierTabs,
        LaterTabs,
        Placement,
    }
    let workers = crate::worker::Workers::new(eframe::egui::Context::default());
    for peer in [
        Peer::None,
        Peer::EarlierTabs,
        Peer::LaterTabs,
        Peer::Placement,
    ] {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let path = root.join("window_settings.json");
        let local = root.join("session-v1.txt");
        fs::write(
            &path,
            json!({"TabPaths":[""], "Width":900, "LanguageCode":"ja-JP", "Future":42}).to_string(),
        )?;
        let (mut parent, mut state) = open(root)?;
        let (mut other, mut newer) = open(root)?;
        state.tabs[0].path = root.join("再起動した窓");
        if matches!(peer, Peer::Placement) {
            newer.window.as_mut().unwrap().bounds[2] += 120;
        } else {
            newer.tabs[0].path = root.join("別の窓");
        }
        if matches!(peer, Peer::EarlierTabs | Peer::Placement) {
            other.persist_session(&newer, &local)?;
        }
        // 言語の保存で parent.data が再読込されても比較元は更新しない。
        parent.preferences(&root.join("preferences-v1.txt"))?;
        parent.save_language(crate::language::Language::parse("en-US"))?;
        let mut payload = format!("{}\n", parent.baseline.restart_header()?).into_bytes();
        state.write_to(&mut payload)?;
        let (received, baseline) = decode_language_restart(&payload[..])?;
        assert_eq!(received, state);
        let child = Store::start_in(workers.for_pane(), false, root.into(), root.into())?;
        assert!(child.save(Save::InheritSession(baseline.unwrap())));
        if matches!(peer, Peer::LaterTabs) {
            // 子が設定を開いた後、終了直前にも別窓から保存する。
            let end = Instant::now() + Duration::from_secs(10);
            while child.poll().is_none() {
                assert!(Instant::now() < end);
                std::thread::sleep(Duration::from_millis(2));
            }
            other.persist_session(&newer, &local)?;
        }
        let prior = fs::read(&local).ok();
        let (tx, rx) = mpsc::channel();
        assert!(child.save(Save::FinishSession(received, tx)));
        drop(child);
        let result = rx.try_recv().unwrap();
        let (latest, saved) = open(root)?;
        assert_eq!(latest.data["Future"], 42);
        assert_eq!(latest.data["LanguageCode"], "en-US");
        if matches!(peer, Peer::EarlierTabs | Peer::LaterTabs) {
            assert!(result.is_err());
            assert_eq!(saved.tabs[0].path, newer.tabs[0].path);
            assert_eq!(fs::read(&local)?, prior.unwrap());
        } else {
            result?;
            assert_eq!(saved.tabs[0].path, state.tabs[0].path);
            assert_eq!(saved.window, newer.window);
        }
    }
    Ok(())
}

#[test]
fn placement_and_tabs_survive_in_either_save_order() -> io::Result<()> {
    for placement_first in [true, false] {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let path = root.join("window_settings.json");
        let local = root.join("session-v1.txt");
        // 配列の一部を省略した旧形式。幅だけを変えた窓はタブ配列を補完しない。
        fs::write(
            &path,
            json!({
                "Width":900, "TabPaths":[r"C:\元"],
                "TabGroups":[{"Id":"G","Header":"作業","Extra":{"keep":1}}],
                "TabGroupIds":["G"], "FutureTabPaths":["初期値"]
            })
            .to_string(),
        )?;
        let (mut a, mut first) = open(root)?;
        let (mut b, mut second) = open(root)?;
        first.window.as_mut().unwrap().bounds[2] += 200;
        first.vertical = true;
        second.tabs[0].path = r"C:\変更".into();
        second.pane = false;
        file::update(&path, json!({}), |data| {
            data["FutureTabPaths"] = json!(["別の窓で保存"]);
            Ok(())
        })?;
        if placement_first {
            a.persist_session(&first, &local)?;
            assert!(a.data.get("TabLocks").is_none());
            b.persist_session(&second, &local)?;
        } else {
            b.persist_session(&second, &local)?;
            let saved = fs::read(&local)?;
            a.persist_session(&first, &local)?;
            assert_eq!(fs::read(&local)?, saved);
        }
        let (latest, restored) = open(root)?;
        assert_eq!(restored.window, first.window);
        assert_eq!(restored.tabs[0].path, Path::new(r"C:\変更"));
        assert!(restored.vertical && !restored.pane);
        assert_eq!(latest.data["FutureTabPaths"], json!(["別の窓で保存"]));
        assert_eq!(latest.data["TabGroups"][0]["Extra"]["keep"], 1);
        assert_eq!(latest.data["TabGroupIds"], json!(["G"]));
    }
    Ok(())
}

#[test]
fn initial_window_offsets_keep_first_placement_and_allow_second_window_to_retire() -> io::Result<()>
{
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let path = root.join("window_settings.json");
    let local = root.join("session-v1.txt");
    fs::write(&path, r#"{"KeepRunningInBackground":true,"TabPaths":[""]}"#)?;
    let (mut a, mut first) = open(root)?;
    let (mut b, mut next) = open(root)?;
    first.window = Some(crate::session::Window {
        bounds: [15, 20, 1015, 720],
        maximized: false,
    });
    next.window = Some(crate::session::Window {
        bounds: [45, 50, 1045, 750],
        maximized: false,
    });
    a.persist_session(&first, &local)?;
    b.persist_session(&next, &local)?;
    let (_, restored) = open(root)?;
    assert_eq!(restored.window, first.window);
    assert_eq!(restored.tabs, first.tabs);
    Ok(())
}

#[test]
fn stale_split_keeps_the_newer_arrays_and_still_saves_placement() -> io::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path();
    let path = root.join("window_settings.json");
    let local = root.join("session-v1.txt");
    fs::write(&path, json!({"Width":900,"TabPaths":[""]}).to_string())?;
    let (mut a, mut next) = open(root)?;
    let (mut b, mut stale) = open(root)?;
    next.tabs[0].locked = true;
    next.split = Some(crate::session::Split {
        visible: true,
        right_active: true,
        ratio: 600,
        right: Box::new(Session::parse("0 true false\n-\n0\tfalse\t13\t\t\n")?),
    });
    a.persist_session(&next, &local)?;
    let saved = fs::read(&local)?;
    stale.tabs[0].path = r"C:\古い".into();
    stale.window.as_mut().unwrap().bounds[2] += 150;
    for _ in 0..2 {
        assert!(b.persist_session(&stale, &local).is_err());
        let (latest, restored) = open(root)?;
        assert_eq!(restored.window, stale.window);
        assert!(restored.split.unwrap().visible);
        assert_eq!(latest.data["TabPaths"], json!([""]));
        assert_eq!(latest.data["LeftPaneTabLocks"], json!([true]));
        assert_eq!(latest.data["RightPaneTabPaths"], json!([""]));
        assert_eq!(fs::read(&local)?, saved);
    }
    Ok(())
}
