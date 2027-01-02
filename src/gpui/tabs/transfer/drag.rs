//! Windows は、窓の外でボタンを離してもドラッグ元にマウスイベントを送る。
//! GPUI の画面上の距離 (DIP) は窓ごとに異なるので、窓の間では物理座標を使う。
use super::{Explorer, index};
use crate::{
    gui::{tabs::Unit, window::drop_bounds, window_options},
    tab_transport,
};
use gpui::{Bounds, Context, MouseUpEvent, Pixels, Point, Window, point, px};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::{ClientToScreen, ScreenToClient},
    UI::{
        HiDpi::GetDpiForWindow,
        WindowsAndMessaging::{GA_ROOT, GetAncestor, WindowFromPoint},
    },
};

#[cfg(test)]
mod window_test;

fn physical(position: Point<Pixels>, scale: f32) -> POINT {
    POINT {
        x: (f32::from(position.x) * scale).round() as i32,
        y: (f32::from(position.y) * scale).round() as i32,
    }
}

fn logical(position: POINT, dpi: u32) -> Option<Point<Pixels>> {
    if dpi == 0 {
        return None;
    }
    let scale = dpi as f32 / 96.;
    Some(point(
        px(position.x as f32 / scale),
        px(position.y as f32 / scale),
    ))
}

pub(super) fn screen_point(window: &Window, position: Point<Pixels>) -> Option<(HWND, POINT)> {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    let source = HWND(handle.hwnd.get() as *mut _);
    let mut at = physical(position, window.scale_factor());
    unsafe { ClientToScreen(source, &mut at) }
        .as_bool()
        .then_some((source, at))
}

pub(super) fn top_window(at: POINT) -> Option<HWND> {
    let child = unsafe { WindowFromPoint(at) };
    if child.is_invalid() {
        return None;
    }
    let root = unsafe { GetAncestor(child, GA_ROOT) };
    (!root.is_invalid()).then_some(root)
}

// 読み込みの待ち時間に窓が閉じたり、ほかの窓が重なった場合も再確認する。
pub(super) fn client_position(hwnd: HWND, mut at: POINT) -> Option<Point<Pixels>> {
    if top_window(at)? != hwnd || !unsafe { ScreenToClient(hwnd, &mut at) }.as_bool() {
        return None;
    }
    logical(at, unsafe { GetDpiForWindow(hwnd) })
}

impl Explorer {
    pub(in crate::gui::tabs) fn release_tab(
        &mut self,
        event: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.tab_ui.tab_drag.take().and_then(|drag| drag.upgrade()) else {
            return;
        };
        let drag = view.read(cx);
        let Unit::Tab(id) = drag.unit else { return };
        if !cx.has_active_drag() || drag.owner != cx.entity_id() || !window.is_window_active() {
            return;
        }
        let Some(i) = index(&self.pages, id) else {
            return;
        };
        if !self.pages[i].can_move()
            || self.tab_ui.popup.is_some()
            || self.editing
            || self.dialog_open()
            || self.any_pane_blocked(cx)
            || self.special.applying()
        {
            return;
        }
        if Bounds::new(Point::default(), window.viewport_size()).contains(&event.position) {
            self.drop_in_window(i, event.position, window, cx);
            return;
        }
        // 現在のカーソル位置ではなく、ボタンを離した瞬間の位置を固定する。
        let Some((source, at)) = screen_point(window, event.position) else {
            return;
        };
        if let Some(target) = top_window(at) {
            if target == source {
                return;
            }
            if let Some(peer) = self.drop_peer(target, at, cx) {
                return self.send_to_peer(i, peer, true, window, cx);
            }
            if let Some(peer) = tab_transport::targets()
                .into_iter()
                .find(|peer| peer.hwnd == target.0 as isize)
            {
                return self.send_remote(i, peer, true, Some(at), cx);
            }
            // 別の窓が受け取りを拒否した場合に、予期しない新規窓を開かない。
            if crate::window_identity::number(target).is_some() {
                return;
            }
        }
        // デスクトップなどへ切り離す。移動先の倍率と作業領域に合わせて配置する。
        let mut options = window_options();
        if let Some((bounds, display)) = drop_bounds(at, window.viewport_size(), cx) {
            options.window_bounds = Some(bounds);
            options.display_id = display;
        }
        self.open_transferred_tab(i, true, options, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_uses_signed_screen_pixels_and_the_receivers_dpi() {
        for dpi in [96, 120, 144, 192] {
            let at = POINT { x: -713, y: 517 };
            assert_eq!(physical(logical(at, dpi).unwrap(), dpi as f32 / 96.), at);
        }
        let at = physical(point(px(-88.), px(160.)), 1.25);
        assert_eq!(at, POINT { x: -110, y: 200 });
        assert_eq!(logical(at, 192), Some(point(px(-55.), px(100.))));
        assert!(logical(at, 0).is_none());
    }
}
