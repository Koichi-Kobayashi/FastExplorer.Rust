//! 左右のペインは同じ窓の座標を使う。ドロップ先が受け取った後だけ元のタブを閉じる。
use super::Explorer;
use gpui::{Context, Pixels, Point, Window};

impl Explorer {
    // 右から左へ移す間、右の Entity は既に更新中。左から右を再び借りる
    // any_pane_blocked は使わず、それぞれのペインを一度ずつ確認する。
    pub(super) fn pane_allows_tab_drop(&self) -> bool {
        !self.editing
            && !self.tab_ui.popup_open()
            && !self.dialog_open()
            && !self.ops.blocks_refresh()
            && !self.special.applying()
            && !self.remote.sending()
    }

    pub(super) fn drop_in_window(
        &mut self,
        i: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.pane_allows_tab_drop() {
            return;
        }
        let Some(page) = self.pages.get(i) else {
            return;
        };
        let from_right = self.layout.secondary;
        let target = if from_right {
            window.root::<Self>().flatten()
        } else if self.layout.shown {
            self.layout.right.clone()
        } else {
            None
        };
        let owner = cx.entity_id();
        let Some(target) = target.filter(|pane| pane.entity_id() != owner) else {
            return;
        };
        let focus = target.update(cx, |other, cx| {
            if other.layout.secondary == from_right || !other.pane_allows_tab_drop() {
                return None;
            }
            // 分割を隠したり作り直した直後に、古い右ペインの操作を受け取らない。
            if from_right
                && (!other.layout.shown || other.layout.right.as_ref()?.entity_id() != owner)
            {
                return None;
            }
            let slot = other.tab_slot(position)?;
            if !other.accept_peer(page, &self.tab_ui, true, Some(slot), window, cx) {
                return None;
            }
            if from_right {
                other.layout.right_active = false;
            }
            Some(other.focus.clone())
        });
        if let Some(focus) = focus {
            // 最後のタブならホームに戻す。このとき一旦元の一覧にフォーカスが
            // 移るので、最後に受け取り側へ戻して次のキー操作をそのペインに届ける。
            self.finish_tab_move(i, window, cx);
            if !from_right {
                self.layout.right_active = true;
            }
            window.focus(&focus, cx);
        }
    }
}
