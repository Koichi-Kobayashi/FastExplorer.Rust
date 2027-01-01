//! UNC共有と割り当て済みのネットワークドライブは、同期I/Oの終了を待たずに
//! 読み込みを打ち切れるようにする。サーバー直下の共有一覧は network.rs が扱う。
use super::*;
use std::{
    path::{Component, Prefix},
    sync::atomic::{AtomicU32, Ordering},
};

// 未取得・再割当直後のドライブも期限付きで処理する。通常の起動先となる
// Windows のシステムドライブは初回のドライブ列挙を待たず通常ワーカーへ送る。
static MAPPED: std::sync::LazyLock<AtomicU32> =
    std::sync::LazyLock::new(|| AtomicU32::new(mapped_mask(&[])));

pub(crate) fn invalidate_drives() {
    MAPPED.store(mapped_mask(&[]), Ordering::Relaxed);
}

impl Tab {
    pub(crate) fn can_go_back(&self) -> bool {
        self.pending_server.is_some() || self.history.back().is_some()
    }

    pub(super) fn show_or_wait_for_network(
        &mut self,
        ticket: u64,
        path: &Path,
        browser: crate::network::Browser,
        context: &Workers,
    ) {
        if self
            .history
            .location()
            .is_some_and(|old| !same_location(old, path) || self.network.is_some())
        {
            self.pending_server = Some(Box::new((ticket, browser)));
            context.wake.request_repaint();
        } else {
            // 新規・復元直後のタブには移動元がない。専用画面で待機・再試行する。
            self.receive(ticket, &Ok(Loaded::default()));
            self.timing = None;
            self.network = Some(browser);
        }
    }

    pub(super) fn cancel_network_search(&mut self, context: &Workers) -> bool {
        if self.pending_server.take().is_none() {
            return false;
        }
        // 探索は他のタブと共有される。このタブだけを切り離し、遅れた応答を無効にする。
        self.request.advance();
        self.pending = None;
        self.pending_path = None;
        self.pending_view = None;
        self.loading = false;
        self.select_first = false;
        if self.history.current().is_some() {
            // 探索を始める直前に中断した絞り込みや並べ替えがあれば再開する。
            self.request_order(context);
        }
        true
    }
}

impl Explorer {
    // 共有一覧の取得には既存の子プロセスを使う。列挙待ちに追加のスレッドを占有しない。
    pub(crate) fn poll_servers(&mut self, workers: &Workers) {
        let mut ready = Vec::new();
        let mut pending = false;
        for tab in &mut self.tabs {
            let Some((ticket, browser)) = tab.pending_server.as_deref_mut() else {
                continue;
            };
            let Some((rows, error)) = browser.poll() else {
                pending = true;
                continue;
            };
            // 制限時間内に一部が返った場合は、その一覧と警告を一緒に表示する。
            let empty = rows.is_empty();
            let result = match error {
                // ルートの切断は空の一覧内に案内と再試行ボタンを表示する。
                Some(error) if empty && !browser.disconnected() => Err(io::Error::other(error)),
                _ => Ok(Loaded::default()),
            };
            ready.push(Message::Loaded(tab.id, *ticket, Arc::new(result)));
        }
        if pending {
            workers
                .ctx()
                .request_repaint_after(Duration::from_millis(120));
        }
        for message in ready {
            self.update(message, workers);
        }
    }
}

fn prefix(path: &Path) -> Option<Prefix<'_>> {
    match path.components().next()? {
        Component::Prefix(p) => Some(p.kind()),
        _ => None,
    }
}

fn drive_bit(prefix: Option<Prefix<'_>>) -> u32 {
    match prefix {
        Some(Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) => {
            1 << (letter.to_ascii_uppercase() - b'A')
        }
        _ => 0,
    }
}

fn mapped_mask(drives: &[Place]) -> u32 {
    static SYSTEM: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| {
        std::env::var_os("SystemDrive").map_or(0, |path| drive_bit(prefix(Path::new(&path))))
    });
    // 新しい割り当てが前回の一覧になくても、ローカルと決めつけない。
    let mut mask = !*SYSTEM;
    for drive in drives {
        let bit = drive_bit(prefix(&drive.path));
        if drive.network {
            mask |= bit;
        } else {
            mask &= !bit;
        }
    }
    mask
}

pub(super) fn refresh_drives(drives: &[Place]) {
    MAPPED.store(mapped_mask(drives), Ordering::Relaxed);
}

fn remote(path: &Path, mapped: u32) -> bool {
    let device = prefix(path);
    matches!(device, Some(Prefix::UNC(..) | Prefix::VerbatimUNC(..)))
        || mapped & drive_bit(device) != 0
}

pub(super) fn limit(path: &Path) -> Option<Duration> {
    remote(path, MAPPED.load(Ordering::Relaxed)).then_some(crate::network::TIMEOUT)
}

pub(super) fn submit(
    context: &Workers,
    id: u64,
    ticket: u64,
    limit: Option<Duration>,
    load: impl FnOnce(Task) -> Message + Send + 'static,
) -> Task {
    let failure = |error| Message::Loaded(id, ticket, Arc::new(Err(error)));
    let failed = failure(io::Error::other("読み込み結果を受信できませんでした"));
    let Some(limit) = limit else {
        return context.submit(load, failed);
    };
    // 通常の読み込み失敗と同じ経路に乗せる。移動前の履歴・一覧・選択は維持される。
    let timeout = failure(io::Error::new(
        io::ErrorKind::TimedOut,
        crate::language::tr("ネットワークへの接続がタイムアウトしました。"),
    ));
    context.submit_share(limit, load, failed, timeout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::Browser;

    fn start_search(tab: &mut Tab, path: &Path, browser: Browser, workers: &Workers) -> u64 {
        let ticket = tab.request.advance();
        tab.loading = true;
        tab.pending = Some(Destination::Visit(path.into()));
        tab.pending_path = Some(path.into());
        tab.show_or_wait_for_network(ticket, path, browser, workers);
        ticket
    }

    #[test]
    fn disconnected_network_opens_with_retry_and_keeps_history() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        let path = Path::new(fast_explorer::navigation::NETWORK);
        let tab = app.current();
        tab.history.visit(PathBuf::new());
        let browser = Browser::simulated_server(path, Some(crate::network::OFFLINE_NOTE));
        start_search(tab, path, browser, &workers);
        app.poll_servers(&workers);
        let tab = app.current();
        assert_eq!(tab.history.location(), Some(path));
        assert_eq!(tab.history.back(), Some(Path::new("")));
        assert!(!tab.loading && tab.error.is_none());
        assert!(tab.network.as_ref().is_some_and(Browser::disconnected));
    }

    #[test]
    fn toolbar_back_at_home_detaches_only_its_own_pending_network_search() {
        let ctx = egui::Context::default();
        view::install_fonts(&ctx);
        let workers = Workers::new(ctx.clone());
        let mut app = Explorer::create(None);
        app.tabs.push(Tab::new(1));
        let path = Path::new(fast_explorer::navigation::NETWORK);
        let (browsers, complete) = Browser::simulated_shared(path);
        for (tab, browser) in app.tabs.iter_mut().zip(browsers) {
            tab.history.visit(PathBuf::new());
            start_search(tab, path, browser, &workers);
        }
        app.poll_servers(&workers);
        assert!(
            app.tabs
                .iter()
                .all(|t| t.can_go_back() && t.loading && t.history.is_home())
        );

        // 実際の操作バーの先頭ボタンを押す。ウィンドウ、Shell、実機器は使わない。
        let mut screen = view::Screen::default();
        screen.split = true;
        let pos = egui::pos2(24., 104.);
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for events in [
            vec![],
            vec![egui::Event::PointerMoved(pos), button(true)],
            vec![button(false)],
        ] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(820., 520.),
                )),
                events,
                ..Default::default()
            };
            let mut messages = Vec::new();
            ctx.run_ui(input, |ui| messages = screen.draw(ui, &mut app))
                .textures_delta
                .clear();
            for message in messages {
                assert!(matches!(message, Message::History(Direction::Back)));
                app.update(message, &workers);
            }
        }
        assert!(!app.tabs[0].can_go_back() && !app.tabs[0].loading);
        assert!(app.tabs[0].history.is_home() && app.tabs[1].loading);
        complete();
        app.poll_servers(&workers);
        assert!(app.tabs[0].history.is_home() && app.tabs[0].network.is_none());
        assert_eq!(app.tabs[1].history.location(), Some(path));
        assert_eq!(app.tabs[1].history.back(), Some(Path::new("")));
        app.active = 1;
        app.update(Message::History(Direction::Back), &workers);
        assert!(app.tabs[1].history.is_home());
        assert_eq!(app.tabs[1].history.forward(), Some(path));
    }

    #[test]
    fn back_during_server_search_keeps_both_history_stacks_and_ignores_late_replies() {
        let workers = Workers::new(egui::Context::default());
        let server = Path::new(r"\\test-server");
        for back in [
            Message::Keyboard(Key::Back),
            Message::Keyboard(Key::MouseBack),
            Message::TypeAhead(Input::Backspace, Instant::now()),
        ] {
            let mut app = Explorer::create(None);
            app.preferences.mouse_parent = true;
            let tab = app.current();
            tab.history.visit(PathBuf::new());
            tab.history.visit("tag:元".into());
            tab.history.visit("tag:次".into());
            tab.history.step(Direction::Back);
            let before = tab.entries.clone();
            let selection = tab.selection.clone();
            let ([browser, _], complete) = Browser::simulated_shared(server);
            let ticket = start_search(tab, server, browser, &workers);
            app.update(back, &workers);
            complete();
            app.poll_servers(&workers);
            app.update(
                Message::Loaded(0, ticket, Arc::new(Ok(Loaded::default()))),
                &workers,
            );
            let tab = app.current();
            assert!(!tab.loading && tab.pending_path.is_none() && tab.pending.is_none());
            assert!(!tab.request.accepts(ticket));
            assert_eq!(tab.history.location(), Some(Path::new("tag:元")));
            assert_eq!(tab.history.forward(), Some(Path::new("tag:次")));
            assert_eq!(tab.history.back(), Some(Path::new("")));
            assert!(Arc::ptr_eq(&before, &tab.entries) && Arc::ptr_eq(&selection, &tab.selection));
            assert!(tab.network.is_none() && tab.error.is_none());
        }
    }

    #[test]
    fn cancelling_network_refresh_keeps_the_committed_browser_even_if_locked() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        let tab = app.current();
        let path = Path::new(fast_explorer::navigation::NETWORK);
        tab.history.visit(path.into());
        tab.locked = true;
        tab.network = Some(Browser::simulated_server(path, None));
        let ([browser, _], complete) = Browser::simulated_shared(path);
        start_search(tab, path, browser, &workers);
        tab.pending = Some(Destination::Refresh);
        app.update(Message::History(Direction::Back), &workers);
        complete();
        app.poll_servers(&workers);
        let tab = app.current();
        assert!(!tab.loading && !tab.can_go_back() && tab.locked);
        assert_eq!(tab.history.location(), Some(path));
        assert!(tab.network.as_mut().unwrap().poll().is_some());
    }

    #[test]
    fn server_transition_cannot_leave_an_invisible_filter_editor() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        let server = Path::new(r"\\test-server");
        let tab = app.current();
        tab.history.visit(r"C:\通常".into());
        let ticket = tab.request.advance();
        tab.loading = true;
        tab.pending_server = Some(Box::new((
            ticket,
            crate::network::Browser::simulated_server(server, None),
        )));
        app.update(crate::app::Message::Filter, &workers);
        assert!(app.edit.is_none());
    }

    #[test]
    fn server_failure_preserves_the_previous_location_and_forward_history_until_retry() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        let server = Path::new(r"\\test-server");
        let source = Path::new(fast_explorer::navigation::NETWORK);
        app.current().history.visit(source.into());
        app.current().history.visit(r"C:\次".into());
        app.current().history.step(Direction::Back);
        for error in [Some("access denied"), None] {
            let tab = app.current();
            // Tab::load と同じ初期状態にし、実際の接続だけを模擬結果に置き換える。
            tab.error = None;
            let ticket = tab.request.advance();
            tab.loading = true;
            tab.pending = Some(Destination::Visit(server.into()));
            tab.pending_path = Some(server.into());
            let probe = crate::network::Browser::simulated_server(server, error);
            tab.pending_server = Some(Box::new((ticket, probe)));
            app.poll_servers(&workers);
            let tab = app.current();
            assert!(!tab.loading && tab.pending_server.is_none());
            assert_eq!(tab.error.as_deref(), error);
            if error.is_some() {
                assert_eq!(tab.history.location(), Some(source));
                assert_eq!(tab.history.forward(), Some(Path::new(r"C:\次")));
            } else {
                assert_eq!(tab.history.location(), Some(server));
                assert!(tab.history.forward().is_none());
                assert!(tab.network.is_some());
            }
        }
    }

    #[test]
    fn route_unc_and_known_mappings_without_opening_the_path() {
        let drive = |path: &str, network| Place {
            label: String::new(),
            path: path.into(),
            capacity: None,
            network,
            cloud: false,
        };
        let mask = mapped_mask(&[drive(r"C:\", false), drive(r"Z:\", true)]);
        for path in [r"\\pc\共有", "//pc/share/sub", r"\\?\UNC\pc\share\資料"] {
            assert_eq!(
                limit(Path::new(path)),
                Some(Duration::from_secs(45)),
                "{path}"
            );
        }
        for path in [r"z:\資料", r"\\?\Z:\file.txt"] {
            assert!(remote(Path::new(path), mask));
            assert!(!remote(
                Path::new(path),
                mapped_mask(&[drive(r"Z:\", false)])
            ));
        }
        for path in [
            r"C:\資料",
            r"\\?\C:\資料",
            "relative",
            "shell:NetworkPlacesFolder",
        ] {
            assert!(!remote(Path::new(path), mask), "{path}");
        }
    }

    #[test]
    fn unclassified_letters_are_timed_until_the_local_drive_is_confirmed() {
        let unknown = mapped_mask(&[]);
        let letter = (b'A'..=b'Z')
            .find(|n| unknown & (1 << (n - b'A')) != 0)
            .unwrap();
        let path = PathBuf::from(format!("{}:\\", letter as char));
        let mut drive = Place {
            path: path.clone(),
            label: String::new(),
            capacity: None,
            network: false,
            cloud: false,
        };
        assert!(remote(&path, unknown));
        assert!(!remote(&path, mapped_mask(std::slice::from_ref(&drive))));
        drive.network = true;
        assert!(remote(&path, mapped_mask(&[drive])));
    }

    #[test]
    fn remote_retry_commits_only_its_own_result_after_a_timeout() {
        // 実際の共有に触れず、45秒経過後の失敗、再試行、旧応答の順で注入する。
        let mut tab = Tab::new(10);
        let source = Path::new("tag:元");
        let share = Path::new(r"\\mock\共有");
        assert_eq!(limit(share), Some(Duration::from_secs(45)));
        tab.history.visit(source.into());
        tab.history.visit("tag:次".into());
        tab.history.step(Direction::Back);
        let start = |tab: &mut Tab| {
            tab.pending = Some(Destination::Visit(share.into()));
            tab.pending_path = Some(share.into());
            tab.loading = true;
            tab.error = None;
            tab.request.advance()
        };
        let expired = start(&mut tab);
        tab.receive(expired, &Err(io::ErrorKind::TimedOut.into()));
        assert!(tab.error.is_some() && !tab.loading);
        let retry = start(&mut tab);
        tab.receive(expired, &Ok(Loaded::default()));
        assert!(tab.loading && tab.pending_path.as_deref() == Some(share));
        assert_eq!(tab.history.location(), Some(source));
        assert_eq!(tab.history.forward(), Some(Path::new("tag:次")));
        tab.receive(retry, &Ok(Loaded::default()));
        assert!(tab.error.is_none() && !tab.loading);
        assert_eq!(tab.history.location(), Some(share));
        assert_eq!(tab.history.back(), Some(source));
        assert!(tab.history.forward().is_none());
    }

    #[test]
    fn denied_or_timed_out_share_keeps_existing_list_and_history_for_retry() {
        let workers = Workers::new(egui::Context::default());
        let mut tab = Tab::new(11);
        let source = Path::new(r"C:\元");
        let share = Path::new(r"\\mock\共有");
        tab.history.visit(source.into());
        tab.history.visit(r"C:\次".into());
        tab.history.step(Direction::Back);
        let original = tab.entries.clone();
        for kind in [io::ErrorKind::TimedOut, io::ErrorKind::PermissionDenied] {
            let ticket = tab.request.advance();
            tab.pending = Some(Destination::Visit(share.into()));
            tab.pending_path = Some(share.into());
            tab.loading = true;
            let limit = if kind == io::ErrorKind::TimedOut {
                Some(Duration::ZERO)
            } else {
                limit(share)
            };
            let id = tab.id;
            tab.load_task = Some(submit(&workers, id, ticket, limit, move |_| {
                Message::Loaded(
                    id,
                    ticket,
                    Arc::new(Err(io::ErrorKind::PermissionDenied.into())),
                )
            }));
            let start = Instant::now();
            let msg = loop {
                if let Some(message) = workers.next() {
                    break message;
                }
                assert!(start.elapsed() < Duration::from_secs(5));
                std::thread::yield_now();
            };
            let Message::Loaded(loaded, received, result) = msg else {
                panic!()
            };
            assert_eq!((loaded, received), (id, ticket));
            assert_eq!(result.as_ref().as_ref().err().unwrap().kind(), kind);
            tab.receive(received, &result);
            assert!(tab.error.is_some() && !tab.loading && tab.pending_path.is_none());
            assert_eq!(tab.history.current(), Some(source));
            assert_eq!(tab.history.forward(), Some(Path::new(r"C:\次")));
            assert!(Arc::ptr_eq(&original, &tab.entries));

            // 遅れて同じ世代の成功通知が届いても、失敗した移動を確定しない。
            tab.receive(ticket, &Ok(Loaded::default()));
            assert_eq!(tab.history.current(), Some(source));
            assert!(Arc::ptr_eq(&original, &tab.entries));
        }
    }
}
