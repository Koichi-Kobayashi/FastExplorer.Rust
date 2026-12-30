//! ごみ箱はウィンドウ内の全タブで同じ場所を表示する。変更を受けた側で
//! 再取得を予約し、非表示のタブでは次に表示するまで Shell を呼び出さない。
use super::*;
use crate::app::ItemChange;

impl Desktop {
    pub(super) fn invalidate_bins(&mut self) {
        self.left.invalidate_bins();
        if let Some(right) = &mut self.right {
            right.invalidate_bins();
        }
    }
}

impl Pane {
    pub(super) fn invalidate_bins(&mut self) {
        for tab in &mut self.explorer.tabs {
            if let Some(bin) = &mut tab.bin {
                bin.request_refresh();
            }
        }
    }

    pub(super) fn track_bin_change(&mut self, message: &Message) -> bool {
        let changed = match message {
            Message::OperationDone(_, _, _, result) => {
                matches!(result.as_ref(), Ok(Some(ItemChange::Recycled(_))))
            }
            Message::Replayed(_, _, _, Some(report)) => {
                report.done.iter().any(|step| step.changes_bin())
            }
            // 通常の読み込み完了を他のペインに通知すると、左右で更新が連鎖してしまう。
            Message::BinReady(token, _) => self
                .explorer
                .tabs
                .iter()
                .filter_map(|tab| tab.bin.as_ref())
                .any(|bin| bin.completing_change(token)),
            _ => false,
        };
        if changed {
            self.invalidate_bins();
        }
        changed
    }
}

pub(super) fn refresh_visible(app: &mut Explorer, ui: &Ui, workers: &Workers) {
    if let Some(bin) = &mut app.tabs[app.active].bin
        && bin.refresh_ready()
        && ui.is_enabled()
        && !app.busy
        && app.edit.is_none()
        && !egui::Popup::is_any_open(ui.ctx())
        && !ui.input(|input| input.pointer.any_down())
    {
        // クリックした行に対する選択を先に処理し、次のフレームで再取得に入る。
        if ui.input(|input| input.pointer.any_released()) {
            ui.ctx().request_repaint();
        } else {
            bin.start(workers, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::App;
    use std::sync::Arc;

    #[test]
    fn reactivating_marks_both_panes_including_inactive_tabs_without_loading() {
        let ctx = egui::Context::default();
        let mut desktop = Desktop::new(
            Explorer::create(None),
            Workers::new(ctx.clone()),
            None,
            None,
        );
        desktop.enable_right();
        let mut hidden = Explorer::create(None).tabs.remove(0);
        hidden.id = 100;
        desktop.left.explorer.tabs.push(hidden);
        for pane in [&mut desktop.left, desktop.right.as_mut().unwrap()] {
            for tab in &mut pane.explorer.tabs {
                tab.bin = Some(Box::default());
            }
        }
        // 画面の描画直前まで。Shell が実際のごみ箱を列挙することはない。
        let mut input = egui::RawInput {
            events: vec![
                egui::Event::WindowFocused(false),
                egui::Event::WindowFocused(true),
            ],
            ..Default::default()
        };
        desktop.raw_input_hook(&ctx, &mut input);
        for pane in [&desktop.left, desktop.right.as_ref().unwrap()] {
            for tab in &pane.explorer.tabs {
                let bin = tab.bin.as_ref().unwrap();
                assert!(bin.refresh_ready() && !bin.pending());
            }
        }
    }

    #[test]
    fn recycle_completion_schedules_peers_but_an_ordinary_bin_read_never_does() {
        let mut app = Explorer::create(None);
        app.tabs[0].bin = Some(Box::default());
        let mut pane = Pane {
            explorer: app,
            workers: Workers::new(egui::Context::default()),
            view: Default::default(),
        };
        let read = Message::BinReady(Arc::new(()), Arc::new(Err("テスト".into())));
        assert!(!pane.track_bin_change(&read));
        assert!(!pane.explorer.tabs[0].bin.as_ref().unwrap().refresh_ready());
        let result = crate::journal::Recycled {
            requested: 1,
            record: Arc::default(),
            unrecorded: 1,
            failure: None,
        };
        let completed = Message::OperationDone(
            1,
            Default::default(),
            true,
            Arc::new(Ok(Some(ItemChange::Recycled(Arc::new(result))))),
        );
        assert!(pane.track_bin_change(&completed));
        assert!(pane.explorer.tabs[0].bin.as_ref().unwrap().refresh_ready());
    }
}
