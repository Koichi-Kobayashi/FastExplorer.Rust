//! 挿入線のプレビュー。ドラッグ中は物理座標だけを送り、受信した窓が
//! 自分の表示倍率とスクロール位置で線を描く。タブの転送はボタンを離したときだけ。
use super::{
    Explorer,
    drag::{client_position, screen_point, top_window},
    index,
};
use crate::{
    gui::{
        profile::MAX_TABS,
        tabs::{Drag, Unit},
    },
    window_identity,
};
use gpui::{App, Bounds, Context, DragMoveEvent, Pixels, Point, Window};
use std::cell::Cell;
use windows::Win32::{
    Foundation::{HWND, LPARAM, POINT, WPARAM},
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

pub(super) const SHOW: u32 = WM_APP + 0x4fe;
pub(super) const CLEAR: u32 = WM_APP + 0x4ff;

// 64 ビットの LPARAM に符号付きの画面座標を二つ載せる。左のモニターでは X が負になる。
fn pack(at: POINT) -> LPARAM {
    LPARAM((((at.y as i64) << 32) | at.x as u32 as i64) as isize)
}

pub(super) fn unpack(at: LPARAM) -> POINT {
    POINT {
        x: at.0 as i32,
        y: (at.0 as i64 >> 32) as i32,
    }
}

// ドラッグ中の表示用 Entity だけが送信先を記憶する。Esc でもドロップでも、
// その Entity が解放されたら直前の宛先から線を消す。
#[derive(Default, Clone)]
pub(in crate::gui::tabs) struct Route(Cell<Option<(HWND, HWND)>>);

impl Route {
    fn send(&self, destination: Option<(HWND, HWND, POINT)>) {
        let next = destination.map(|(source, target, _)| (source, target));
        if let Some((source, target)) = self.0.replace(next)
            && next != Some((source, target))
            && window_identity::number(target).is_some()
        {
            let _ =
                unsafe { PostMessageW(Some(target), CLEAR, WPARAM(source.0 as usize), LPARAM(0)) };
        }
        if let Some((source, target, at)) = destination {
            let _ =
                unsafe { PostMessageW(Some(target), SHOW, WPARAM(source.0 as usize), pack(at)) };
        }
    }
}

impl Drop for Route {
    fn drop(&mut self) {
        self.send(None);
    }
}

impl Explorer {
    pub(in crate::gui::tabs) fn preview_tab(
        &mut self,
        event: &DragMoveEvent<Drag>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = event.dragged_item().downcast_ref::<Drag>() else {
            return;
        };
        if item.owner != cx.entity_id() {
            return;
        }
        let Some(view) = self.tab_ui.tab_drag.as_ref().and_then(|d| d.upgrade()) else {
            return;
        };
        let destination = screen_point(window, event.event.position).and_then(|(source, at)| {
            let target = top_window(at)?;
            if !window.is_window_active() || window_identity::number(target).is_none() {
                return None;
            }
            let Unit::Tab(id) = item.unit else {
                return None;
            };
            if target != source && !self.pages[index(&self.pages, id)?].can_move() {
                return None;
            }
            Some((source, target, at))
        });
        view.read(cx).route.send(destination);
    }

    fn dragged_tab(&self, cx: &App) -> Option<usize> {
        let view = self.tab_ui.tab_drag.as_ref()?.upgrade()?;
        let Unit::Tab(id) = view.read(cx).unit else {
            return None;
        };
        index(&self.pages, id)
    }

    // 同じペイン内の並べ替えは TabUi::reorder と同じく、手前へは前、
    // 奥へは後ろに入る。グループ見出しはグループ末尾を示す。
    fn reorder_marker(&self, pos: Point<Pixels>, from: usize) -> Option<Bounds<Pixels>> {
        let strip = self.tab_strip();
        if !strip.contains(&pos) {
            return None;
        }
        let scroll = &self.tab_ui.scroll;
        let items = self.tab_ui.items(&self.pages);
        let source = &self.pages[from].tab;
        for i in 0..=items.len() {
            let bounds = (scroll.bounds_for_item(i + usize::from(self.vertical))?
                + scroll.offset())
            .intersect(&strip);
            if !bounds.contains(&pos) {
                continue;
            }
            return match items.get(i) {
                Some(Unit::Tab(id)) => {
                    let to = index(&self.pages, *id)?;
                    if from == to || source.locked != self.pages[to].tab.locked {
                        return None;
                    }
                    self.marker_at(bounds, from < to)
                }
                Some(Unit::Group(id)) if source.group == Some(*id) => None,
                _ if source.locked => None,
                _ => self.tab_marker(pos),
            };
        }
        None
    }

    pub(super) fn show_tab_guide(
        &mut self,
        sender: usize,
        at: Option<POINT>,
        cx: &mut Context<Self>,
    ) {
        let Some(hwnd) = self.remote.hwnd() else {
            return;
        };
        let right = self.layout.right.clone().filter(|_| self.layout.shown);
        let local = sender == hwnd.0 as usize;
        let pos = at
            .filter(|_| {
                (!local || cx.has_active_drag())
                    && !self.any_pane_blocked(cx)
                    && self.pane_allows_tab_drop()
                    && window_identity::number(HWND(sender as *mut _)).is_some()
            })
            .and_then(|at| client_position(hwnd, at));
        let movable = |pane: &Self| {
            pane.dragged_tab(cx)
                .is_some_and(|i| pane.pages[i].can_move() && pane.pane_allows_tab_drop())
        };
        let can_cross =
            !local || movable(self) || right.as_ref().is_some_and(|r| movable(r.read(cx)));
        let marker = |pane: &Self, cx: &App| {
            let pos = pos?;
            if !pane.pane_allows_tab_drop() {
                return None;
            }
            if local {
                if let Some(from) = pane.dragged_tab(cx) {
                    return pane.reorder_marker(pos, from);
                }
                if !can_cross {
                    return None;
                }
            }
            if pane.pages.len() >= MAX_TABS {
                return None;
            }
            pane.tab_marker(pos)
        };
        let line = marker(self, cx);
        self.set_guide(sender, line, cx);
        if let Some(right) = right {
            let line = marker(right.read(cx), cx);
            right.update(cx, |pane, cx| pane.set_guide(sender, line, cx));
        }
    }

    fn set_guide(&mut self, sender: usize, line: Option<Bounds<Pixels>>, cx: &mut Context<Self>) {
        let guide = &mut self.tab_ui.guide;
        if line.is_none() && guide.is_some_and(|(owner, _)| owner != sender) {
            return;
        }
        let next = line.map(|bounds| (sender, bounds));
        if *guide != next {
            *guide = next;
            cx.notify();
        }
    }
}

#[test]
fn signed_monitor_coordinates_survive_preview_messages() {
    for (x, y) in [(-75000, 1080), (0, 0), (65536, -82700)] {
        let at = POINT { x, y };
        assert_eq!(unpack(pack(at)), at);
    }
}
