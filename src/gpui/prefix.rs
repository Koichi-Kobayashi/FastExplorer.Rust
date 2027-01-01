//! 一覧の先頭一致検索。長い一覧を走査する間も UI スレッドを止めない。
use super::{Explorer, model::Tab, search::find_match};
use gpui::{Context, KeyDownEvent, ScrollStrategy, prelude::*};
use std::{
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
pub(super) struct Prefix {
    text: String,
    last: Option<Instant>,
    tab: u64,
    order: Weak<Vec<usize>>,
    position: Option<usize>,
    skip: usize,
    pending: Option<Arc<AtomicBool>>,
    deferred: Option<KeyDownEvent>,
}

impl Drop for Prefix {
    fn drop(&mut self) {
        if let Some(cancel) = self.pending.take() {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl Prefix {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    fn matches_list(&self, tab: &Tab) -> bool {
        self.tab == tab.id
            && !tab.loading
            && self
                .order
                .upgrade()
                .is_some_and(|order| Arc::ptr_eq(&order, &tab.visible_snapshot().1))
    }

    fn expired(&self, now: Instant) -> bool {
        self.last
            .is_none_or(|t| now.saturating_duration_since(t) >= Duration::from_secs(1))
    }

    fn edit(&mut self, text: Option<&str>, now: Instant) {
        self.last = Some(now);
        self.deferred = None;
        let repeated = text.is_some_and(|s| {
            self.text.eq_ignore_ascii_case(s)
                || (!s.is_ascii() && self.text.to_uppercase() == s.to_uppercase())
        });
        if let Some(cancel) = self.pending.take() {
            cancel.store(true, Ordering::Relaxed);
            if repeated {
                self.skip += 1;
            }
        }
        if repeated {
            return;
        }
        if let Some(text) = text {
            self.text.push_str(text);
        } else if let Some((i, _)) = self.text.grapheme_indices(true).next_back() {
            self.text.truncate(i);
        }
        self.position = None;
        self.skip = 0;
    }
}

impl Explorer {
    // 検索結果が届く前の選択へ操作を実行しない。削除キーは保留せず破棄する。
    pub(super) fn prefix_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let prefix = &self.panels.prefix;
        if prefix.text.is_empty() {
            return false;
        }
        if !prefix.matches_list(self.tab()) {
            self.panels.prefix.reset();
            return false;
        }
        let key = event.keystroke.key.as_str();
        let m = event.keystroke.modifiers;
        if !m.control && !m.alt && !m.shift && key == "backspace" && !prefix.expired(Instant::now())
        {
            self.update_prefix(None, cx);
            return true;
        }
        if prefix.pending.is_some() {
            if key == "delete" {
                self.panels.prefix.deferred = None;
                return true;
            }
            if matches!(key, "enter" | "f2") || (m.control && matches!(key, "c" | "x")) {
                self.panels.prefix.deferred = Some(event.clone());
                return true;
            }
        }
        if m.control || m.alt || (key.chars().count() != 1 && key != "shift") {
            self.panels.prefix.reset();
        }
        false
    }

    pub(super) fn prefix_search(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let key = &event.keystroke;
        if key.modifiers.control
            || key.modifiers.alt
            || key.key.chars().count() != 1
            || self.tab().loading
            || self.tab().len() == 0
        {
            return false;
        }
        self.update_prefix(Some(&key.key), cx);
        true
    }

    fn update_prefix(&mut self, text: Option<&str>, cx: &mut Context<Self>) {
        let now = Instant::now();
        let tab = &self.pages[self.active].tab;
        let (entries, order) = tab.visible_snapshot();
        let prefix = &mut self.panels.prefix;
        if prefix.expired(now) || !prefix.matches_list(tab) {
            prefix.reset();
        }
        prefix.edit(text, now);
        if prefix.text.is_empty() {
            prefix.reset();
            return;
        }
        prefix.tab = tab.id;
        prefix.order = Arc::downgrade(&order);
        let start = prefix.position.map_or(0, |row| row + 1);
        let skip = prefix.skip;
        let input: Vec<_> = prefix.text.encode_utf16().collect();
        let cancel = Arc::new(AtomicBool::new(false));
        prefix.pending = Some(cancel.clone());
        let check = cancel.clone();
        let work = cx.background_spawn(async move {
            find_match(&entries, &order, &input, start, skip, || {
                check.load(Ordering::Relaxed)
            })
        });
        cx.spawn(async move |this, cx| {
            let row = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                if !this.focus.is_focused(window)
                    || this.dialog_open()
                    || !this.panels.prefix.matches_list(this.tab())
                {
                    this.panels.prefix.reset();
                    return;
                }
                let prefix = &mut this.panels.prefix;
                prefix.pending = None;
                prefix.skip = 0;
                prefix.position = row;
                let deferred = prefix.deferred.take();
                if let Some(row) = row {
                    let page = &mut this.pages[this.active];
                    page.tab.select(row, false, false);
                    page.scroll.scroll_to_item(
                        page.tab.line(row) / this.columns.items_per_row(),
                        ScrollStrategy::Nearest,
                    );
                    cx.notify();
                    if let Some(event) = deferred {
                        this.key(&event, window, cx);
                    }
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_text_cancels_old_job_and_backspace_erases_one_grapheme() {
        let mut prefix = Prefix::default();
        let now = Instant::now();
        prefix.edit(Some("A"), now);
        let stale = Arc::new(AtomicBool::new(false));
        prefix.pending = Some(stale.clone());
        prefix.edit(Some("a"), now);
        assert!(stale.load(Ordering::Relaxed));
        assert_eq!((prefix.text.as_str(), prefix.skip), ("A", 1));
        prefix.edit(Some("ば👨‍👩‍👧"), now);
        prefix.edit(None, now);
        assert_eq!(prefix.text, "Aば");
        prefix.edit(None, now);
        assert_eq!((prefix.text.as_str(), prefix.skip), ("A", 0));
        assert!(!prefix.expired(now + Duration::from_millis(999)));
        assert!(prefix.expired(now + Duration::from_secs(1)));
    }
}
