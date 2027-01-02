//! 一覧の「現在行」と「選択中の項目」を分ける。Ctrl で移動しても、
//! 次の Shift 選択の起点や、ファイル操作の対象は動かさない。
use super::{Explorer, columns::Mode, model::Tab, view::Palette};
use gpui::{Div, KeyDownEvent, ScrollStrategy, div, prelude::*, px, rgb};

pub(super) fn focus_outline(p: Palette) -> Div {
    div()
        .absolute()
        .inset_0()
        .border_1()
        .border_color(rgb(p.accent))
}

// 表示順で数える。最初の上移動は末尾、下移動は先頭から始める。
pub(super) fn target(
    key: &str,
    cursor: Option<usize>,
    len: usize,
    stride: usize,
    page: usize,
) -> Option<usize> {
    let last = len.checked_sub(1)?;
    let delta = match key {
        "home" => return Some(0),
        "end" => return Some(last),
        "up" | "down" => stride,
        "left" | "right" => 1,
        "pageup" | "pagedown" => page.max(1),
        _ => return None,
    };
    let current = cursor.filter(|&row| row < len);
    Some(if matches!(key, "up" | "left" | "pageup") {
        current.map_or(last, |row| row.saturating_sub(delta))
    } else {
        current.map_or(0, |row| row.saturating_add(delta).min(last))
    })
}

impl Tab {
    pub(super) fn focus_row(&mut self, row: usize, toggle: bool) {
        if self.loading || !self.details || row >= self.len() {
            return;
        }
        if toggle {
            self.select(row, true, false);
        } else {
            self.cursor = Some(row);
        }
        self.header = None;
        self.row_focus = true;
    }
}

impl Explorer {
    pub(super) fn list_key(&mut self, event: &KeyDownEvent) -> bool {
        let key = event.keystroke.key.as_str();
        let m = event.keystroke.modifiers;
        if m.alt || m.platform || self.tab().history.current().is_none() {
            return false;
        }
        let details = self.columns.mode() == Mode::Details;
        if details && matches!(key, "left" | "right") {
            if !m.control && !m.shift {
                self.scroll_columns(px(if key == "left" { 40. } else { -40. }));
            }
            return true;
        }
        let page = &mut self.pages[self.active];
        if details && key == "space" && m.control && !m.shift {
            if !event.is_held
                && let Some(row) = page.tab.cursor
            {
                page.tab.focus_row(row, true);
            }
            return true;
        }
        let stride = self.columns.items_per_row();
        let height = page.scroll.0.borrow().base_handle.bounds().size.height;
        let count = ((f32::from(height) / self.columns.row_height()).floor() as usize).max(1);
        let Some(row) = target(key, page.tab.cursor, page.tab.len(), stride, count * stride) else {
            return false;
        };
        if page.tab.loading {
            return true;
        }
        if details && m.control && !m.shift {
            page.tab.focus_row(row, false);
        } else {
            page.tab.select(row, false, m.shift);
        }
        page.scroll
            .scroll_to_item(page.tab.line(row) / stride, ScrollStrategy::Nearest);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_uses_visible_positions_and_clamps_at_both_ends() {
        let row = |key, cur| target(key, cur, 23, 3, 12);
        for key in ["up", "pageup", "left"] {
            assert_eq!(row(key, None), Some(22));
            assert_eq!(row(key, Some(0)), Some(0));
        }
        for key in ["down", "pagedown", "right"] {
            assert_eq!(row(key, None), Some(0));
            assert_eq!(row(key, Some(22)), Some(22));
        }
        assert_eq!(row("down", Some(2)), Some(5));
        assert_eq!(row("right", Some(2)), Some(3));
        assert_eq!(row("pagedown", Some(3)), Some(15));
        assert_eq!(row("pageup", Some(15)), Some(3));
        assert_eq!(row("home", Some(5)), Some(0));
        assert_eq!(row("end", Some(5)), Some(22));
        assert_eq!(target("end", None, 0, 1, 0), None);
        assert_eq!(row("a", Some(5)), None);
    }
}
