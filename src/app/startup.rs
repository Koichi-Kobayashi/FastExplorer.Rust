//! セッションを読み取った時点で、復元する一覧の準備を描画環境の初期化と並行して始める。
use super::*;
use crate::session::Session;

pub(crate) struct Prefetch {
    pub(super) tab: Tab,
    pub(super) inbox: Workers,
}

impl Prefetch {
    pub(crate) fn start(
        session: &Session,
        inbox: Workers,
        explorer_order: bool,
    ) -> Option<Box<Self>> {
        let saved = session.tabs.get(session.active)?;
        // タグ順は後から届くタグ情報が必要。仮想パスと UNC も従来の読み込みに任せる。
        if saved.sort.column == Column::Tags
            || !saved.path.is_absolute()
            || !matches!(saved.path.components().next(), Some(std::path::Component::Prefix(p)) if matches!(p.kind(), std::path::Prefix::Disk(_)))
        {
            return None;
        }
        let mut tab = Tab::new(0);
        tab.history.visit(saved.path.clone());
        // load はここで並び順・絞り込み・表示形式を取り込む。復元後に設定すると
        // 初回の一覧だけ既定順になり、画面を開いてから再計算が必要になる。
        tab.sort = saved.sort;
        tab.explorer_order = explorer_order;
        tab.filter.clone_from(&saved.filter);
        tab.mode = saved.mode;
        tab.restore_view(saved.view);
        tab.deferred = true;
        // 初期化中の結果は専用の受信箱に届く。実行用スレッドは通常の移動と共用する。
        tab.load(Destination::Refresh, &inbox);
        Some(Box::new(Self { tab, inbox }))
    }
}

impl Explorer {
    pub(crate) fn poll_startup(&mut self, ctx: &Workers) {
        let Some((id, request, inbox)) = &self.startup else {
            return;
        };
        if !self
            .tabs
            .iter()
            .any(|t| t.id == *id && t.request == *request && t.loading)
        {
            self.startup = None;
            return;
        }
        // 間に合わなかった場合も待機や再列挙をせず、次の描画で受け取る。
        if let Some(Message::Loaded(_, ticket, result)) = inbox.next() {
            let id = *id;
            self.startup = None;
            self.update(Message::Loaded(id, ticket, result), ctx);
        }
    }
}

#[cfg(test)]
mod profile_tests;

#[cfg(test)]
mod tests {
    use super::*;
    fn session() -> Session {
        let path = env!("CARGO_MANIFEST_DIR");
        Session::parse(&format!(
            "1 false true\n-\n0\tfalse\t13\t\t\n0\tfalse\t13\t{path}\t\n"
        ))
        .unwrap()
    }

    #[test]
    fn ready_session_uses_the_first_listing_and_cancels_stale_work() {
        let workers = Workers::new(egui::Context::default());
        let mut saved = session();
        let view = crate::session::ViewState {
            x: 44.0,
            y: 88.0,
            preview: Some(255.0),
            by: Some(sections::By::Kind),
        };
        saved.tabs[1].view = view;
        let start = Prefetch::start(&saved, workers.for_pane(), false).unwrap();
        let request = start.tab.request;
        let mut app = Explorer::create(None);
        app.restore_with_prefetch(saved, Some(start), None);
        app.activate_deferred(&workers);
        let deadline = Instant::now() + Duration::from_secs(10);
        while app.current().loading {
            assert!(Instant::now() < deadline);
            app.poll_startup(&workers);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(app.current().request == request);
        assert!(app.current().entries.iter().any(|e| e.name == "Cargo.toml"));
        assert!(app.tabs[0].history.is_home());
        assert_eq!(app.current().view_state(), view);
        assert!(app.current().pending_view.is_none());
        let saved = session();
        let start = Prefetch::start(&saved, workers.for_pane(), false).unwrap();
        let task = start.tab.load_task.clone().unwrap();
        app.restore_with_prefetch(saved, Some(start), None);
        app.update(Message::Home, &workers);
        app.poll_startup(&workers);
        assert!(app.current().history.is_home() && task.is_cancelled() && app.startup.is_none());
    }

    #[test]
    fn no_prefetch_for_hidden_virtual_unc_or_tag_sorted_tabs() {
        let workers = Workers::new(egui::Context::default());
        let mut saved = session();
        saved.active = 0;
        assert!(Prefetch::start(&saved, workers.for_pane(), false).is_none());
        saved.active = 1;
        saved.tabs[1].sort.column = Column::Tags;
        assert!(Prefetch::start(&saved, workers.for_pane(), false).is_none());
        saved.tabs[1].sort = Sort::default();
        for path in [r"\\test-server\shared", fast_explorer::navigation::BIN] {
            saved.tabs[1].path = path.into();
            assert!(Prefetch::start(&saved, workers.for_pane(), false).is_none());
        }
    }
}
