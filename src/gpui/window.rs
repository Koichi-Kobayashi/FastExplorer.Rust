//! 通常版と同様に、処理中のウィンドウを閉じず、最後のウィンドウを閉じたら終了する。
use super::Explorer;
use gpui::{App, Context, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
impl Explorer {
    fn close_blocked(&self) -> bool {
        self.ops.blocks_refresh()
            || self.packing.modal()
            || self.panels.blocks_refresh()
            || self.special.applying()
    }

    pub(super) fn any_pane_blocked(&self, cx: &App) -> bool {
        self.close_blocked()
            || self
                .layout
                .right
                .as_ref()
                .is_some_and(|pane| pane.read(cx).close_blocked())
    }

    pub(super) fn refresh_identity(&mut self, window: &Window, force: bool) {
        if !self.layout.secondary
            && self.probe.is_none()
            && let Ok(handle) = HasWindowHandle::window_handle(window)
            && let RawWindowHandle::Win32(handle) = handle.as_raw()
        {
            self.identity
                .refresh(HWND(handle.hwnd.get() as *mut _), force);
        }
    }

    pub(super) fn install_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_identity(window, true);
        if let Err(e) = super::dnd::inbound::install(window, cx) {
            self.pages[self.active].tab.error = Some(format!(
                "{} ({e})",
                crate::language::tr("ドラッグを準備できませんでした")
            ));
        }
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            weak.update(cx, |this, cx| {
                // 設定中の Alt+F4 はダイアログだけに届ける。
                if this.accept_settings(window, cx) {
                    return false;
                }
                !this.any_pane_blocked(cx)
            })
            .unwrap_or(true)
        });
        cx.observe_window_activation(window, |this, window, cx| {
            let old = this.identity.visible_number();
            this.refresh_identity(window, true);
            if this.identity.visible_number() != old {
                cx.notify();
            }
        })
        .detach();
    }
}
