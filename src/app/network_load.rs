//! UNC共有と割り当て済みのネットワークドライブは、同期I/Oの終了を待たずに
//! 読み込みを打ち切れるようにする。サーバー直下の共有一覧は network.rs が扱う。
use super::*;
use std::{
    path::{Component, Prefix},
    sync::atomic::{AtomicU32, Ordering},
};

// 既存のドライブ一覧が判定した A〜Z の割り当てをペイン間で共有する。
// パス入力やタブ復元のたびにUIスレッドでネットワークへ問い合わせない。
static MAPPED: AtomicU32 = AtomicU32::new(0);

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
            let result = match error {
                Some(error) if rows.is_empty() => Err(io::Error::other(error)),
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
    drives
        .iter()
        .filter(|d| d.network)
        .fold(0, |mask, drive| mask | drive_bit(prefix(&drive.path)))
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
            assert!(!remote(Path::new(path), mapped_mask(&[])));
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
