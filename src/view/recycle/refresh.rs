//! ごみ箱の自動更新。確認中の対象、選択のドラッグ、並べ替えを中断しない。
use super::*;

impl Dialog {
    pub(crate) fn completing_change(&self, token: &Arc<()>) -> bool {
        // 外部へのドロップ後は2度照合する。2回目を予約している1回目だけ他タブにも知らせる。
        (self.running || self.drag_refresh.is_some()) && Arc::ptr_eq(&self.request, token)
    }

    pub(crate) fn request_refresh(&mut self) {
        // 復元・完全削除のワーカーは Shell 操作後に自分で一覧を取得する。
        // 二重に読み込むと、部分成功の通知や失敗時の操作禁止が消えてしまう。
        if !self.running {
            self.refresh_due = true;
        }
    }

    pub(crate) fn refresh_ready(&self) -> bool {
        self.refresh_due
            && !self.pending()
            && !self.blocked()
            && !self.marquee.pressed()
            && self.drag.is_none()
            && self.drag_refresh.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_during_a_command_does_not_erase_its_result_or_retry_on_failure() {
        let mut dialog = Dialog::default();
        dialog.running = true;
        dialog.pending = Some(Task::default());
        let request = dialog.request.clone();
        assert!(dialog.completing_change(&request));
        assert!(!dialog.completing_change(&Arc::new(())));
        dialog.request_refresh();
        dialog.finish(request.clone(), &Err("テスト用の読み込み失敗".into()));
        assert!(!dialog.completing_change(&request));
        assert!(dialog.stale && !dialog.refresh_ready());
    }

    #[test]
    fn refresh_waits_for_prompt_sort_read_and_drag() {
        let mut dialog = Dialog::restore_prompt_for_test();
        dialog.request_refresh();
        dialog.request_refresh();
        assert!(!dialog.refresh_ready());
        dialog.confirm = None;
        dialog.sorting = Some(Task::default());
        assert!(!dialog.refresh_ready());
        dialog.sorting = None;
        dialog.pending = Some(Task::default());
        assert!(!dialog.refresh_ready());
        dialog.pending = None;
        dialog.begin_drag(0, 0., &mut vec![]);
        assert!(!dialog.refresh_ready());
        dialog.drag = None;
        dialog.drag_refresh = Some((std::time::Instant::now(), false));
        assert!(dialog.completing_change(&dialog.request));
        assert!(!dialog.refresh_ready());
        dialog.drag_refresh = None;
        assert!(!dialog.completing_change(&dialog.request));
        assert!(dialog.refresh_ready());
    }
}
