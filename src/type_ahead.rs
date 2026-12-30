//! 一覧での先頭一致検索。Ctrl+Fとは独立し、表示する行や順序は変更しない。
use crate::{
    app::{Message, Tab},
    keyboard::Key,
    worker::{Task, Workers},
};
use fast_explorer::{entries::Entry, navigation::Generation};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use unicode_segmentation::UnicodeSegmentation;

const TIMEOUT: Duration = Duration::from_secs(1);

#[derive(Clone)]
pub enum Input {
    Text(String),
    Backspace,
    Reset,
}

#[derive(Default)]
pub struct TypeAhead {
    prefix: String,
    last: Option<Instant>,
    scope: Option<(u64, u64)>,
    bin: Option<crate::view::recycle::SearchScope>,
    generation: Generation,
    task: Option<Task>,
    after_match: Option<Key>,
    // 前回一致した表示位置と、結果を待つ間に押された同じ文字の回数。
    position: Option<usize>,
    skip: usize,
}

impl TypeAhead {
    pub fn pending(&self) -> bool {
        self.task.is_some()
    }

    // 文字とEnterなどが同じフレームに届いても、検索前の項目には実行しない。
    pub fn defer(&mut self, key: Key) -> bool {
        if !self.pending() {
            return false;
        }
        match key {
            Key::Enter | Key::Rename | Key::Copy | Key::Cut | Key::EditTags => {
                self.after_match = Some(key)
            }
            // まだ選択を確認できない項目の削除は予約しない。
            Key::Recycle | Key::PermanentDelete => self.after_match = None,
            _ => return false,
        }
        true
    }

    fn cancel(&mut self) {
        self.after_match = None;
        if let Some(task) = self.task.take() {
            task.cancel();
        }
    }

    pub fn reset(&mut self) {
        self.cancel();
        self.prefix.clear();
        self.last = None;
        self.scope = None;
        self.bin = None;
        self.position = None;
        self.skip = 0;
    }

    fn expired(&self, now: Instant) -> bool {
        self.last
            .is_some_and(|t| now.saturating_duration_since(t) >= TIMEOUT)
    }

    // 別タブや並べ替え前の検索語に Backspace を渡さない。
    pub fn active_for(&self, tab: &Tab, now: Instant) -> bool {
        !self.prefix.is_empty() && self.same_list(tab) && !self.expired(now)
    }

    fn same_list(&self, tab: &Tab) -> bool {
        self.scope == Some((tab.id, tab.order_revision))
            && match (&self.bin, &tab.bin) {
                (None, None) => true,
                (Some(scope), Some(bin)) => scope.accepts(bin),
                _ => false,
            }
    }

    fn edit(&mut self, input: Input, now: Instant) {
        if self.expired(now) {
            self.reset();
        }
        match input {
            Input::Reset => return self.reset(),
            Input::Backspace => {
                // 絵文字や濁点付きの文字を、見た目の1文字単位で消す。
                let Some((i, _)) = self.prefix.grapheme_indices(true).next_back() else {
                    return;
                };
                self.prefix.truncate(i);
            }
            Input::Text(text) => {
                if self.prefix.eq_ignore_ascii_case(&text)
                    || (!text.is_ascii() && self.prefix.to_uppercase() == text.to_uppercase())
                {
                    if self.pending() {
                        self.skip += 1;
                    }
                    self.last = Some(now);
                    return;
                }
                self.prefix.push_str(&text);
            }
        }
        self.last = Some(now);
        self.position = None;
        self.skip = 0;
    }

    pub fn input(&mut self, input: Input, now: Instant, tab: &Tab, workers: &Workers) {
        let scope = (tab.id, tab.order_revision);
        if !self.same_list(tab) {
            self.reset();
        }
        self.edit(input, now);
        self.cancel();
        if self.prefix.is_empty() {
            self.reset();
            return;
        }
        self.scope = Some(scope);
        let ticket = self.generation.advance();
        let prefix: Vec<_> = self.prefix.encode_utf16().collect();
        let start = self.position.map_or(0, |pos| pos + 1);
        let skip = self.skip;
        if let Some(bin) = &tab.bin {
            let Some((scope, search)) = bin.search(prefix, start, skip) else {
                self.reset();
                return;
            };
            self.bin = Some(scope);
            self.task = Some(workers.submit(
                move |token| Message::PrefixResult(ticket, search(token)),
                Message::PrefixResult(ticket, None),
            ));
            return;
        }
        let entries = Arc::clone(&tab.entries);
        let order = Arc::clone(&tab.order.visible);
        self.task = Some(workers.submit(
            move |token| {
                let pos = find_match(&entries, &order, &prefix, start, skip, || {
                    token.is_cancelled()
                });
                Message::PrefixResult(ticket, pos)
            },
            Message::PrefixResult(ticket, None),
        ));
    }

    // すでに別のタブに移った場合や、入力・並び順が変わった場合は古い結果を捨てる。
    pub fn finish(
        &mut self,
        ticket: u64,
        pos: Option<usize>,
        tab: &Tab,
    ) -> Option<(usize, Option<Key>)> {
        if !self.generation.accepts(ticket) || self.task.take().is_none() {
            return None;
        }
        if !self.same_list(tab) || tab.loading || tab.filtering() {
            self.reset();
            return None;
        }
        self.skip = 0;
        self.position = pos;
        let key = self.after_match.take();
        pos.map(|position| (position, key))
    }
}

fn find_match(
    entries: &[Entry],
    order: &[usize],
    prefix: &[u16],
    start: usize,
    skip: usize,
    cancelled: impl Fn() -> bool,
) -> Option<usize> {
    find_position(order.len(), start, skip, cancelled, |pos| {
        entries[order[pos]].starts_with_name(prefix)
    })
}

pub(crate) fn find_position(
    count: usize,
    start: usize,
    mut skip: usize,
    cancelled: impl Fn() -> bool,
    mut matches_at: impl FnMut(usize) -> bool,
) -> Option<usize> {
    // 通常は最初の一致で終了。連打が先行した場合だけ、指定回数分の候補を進める。
    let start = start.min(count);
    let positions = (start..count).chain(0..start);
    let mut matches = 0;
    for pos in positions.clone() {
        if cancelled() {
            return None;
        }
        if matches_at(pos) {
            if skip == 0 {
                return Some(pos);
            }
            matches += 1;
            skip -= 1;
        }
    }
    if matches == 0 {
        return None;
    }
    // 連打が候補数を超えても、再走査は1周以内に収める。
    positions
        .take_while(|_| !cancelled())
        .filter(|&pos| matches_at(pos))
        .nth(skip % matches)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_expires_after_one_second_and_backspace_removes_a_grapheme() {
        let mut search = TypeAhead::default();
        let now = Instant::now();
        search.edit(Input::Text("資料ば👨‍👩‍👧".into()), now);
        search.edit(Input::Backspace, now);
        assert_eq!(search.prefix, "資料ば");
        search.edit(Input::Backspace, now);
        assert_eq!(search.prefix, "資料");
        search.edit(Input::Text("A".into()), now + Duration::from_millis(999));
        assert_eq!(search.prefix, "資料A");
        search.edit(Input::Text("B".into()), now + Duration::from_millis(1999));
        assert_eq!(search.prefix, "B");
        search.edit(Input::Text("b".into()), now + Duration::from_secs(2));
        assert_eq!(search.prefix, "B");
        search.edit(Input::Backspace, now + Duration::from_secs(3));
        assert!(search.prefix.is_empty());
    }

    #[test]
    fn prefix_uses_only_visible_names_in_display_order_and_wraps() {
        let entries: Vec<_> = ["資料😄", "ab2", "名前ab", "AB1", "ab非表示"]
            .into_iter()
            .map(|name| Entry::new(name.into(), 0, 0, 0))
            .collect();
        let order = [2, 3, 0, 1];
        let find = |text: &str, start, skip| {
            find_match(
                &entries,
                &order,
                &text.encode_utf16().collect::<Vec<_>>(),
                start,
                skip,
                || false,
            )
        };
        assert_eq!(find("ab", 0, 0), Some(1));
        assert_eq!(find("ab", 2, 0), Some(3));
        assert_eq!(find("ab", 4, 0), Some(1));
        assert_eq!(find("aB", 2, 5), Some(1));
        assert_eq!(find("資料😄", 0, 0), Some(2));
        assert_eq!(find("ab非", 0, 0), None);
        assert_eq!(find("*", 0, 0), None);
        assert_eq!(find_match(&entries, &order, &[97], 0, 0, || true), None);
    }
}
