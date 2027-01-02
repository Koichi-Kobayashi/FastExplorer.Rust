//! プロセス間のタブ移動専用。セッションには選択を保存しない。
use super::{
    Entry, Job, Listing, Outcome, Selection, Tab,
    watch::{Restored, identity},
};
use std::{
    collections::HashMap,
    ffi::OsString,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    os::windows::ffi::{OsStrExt, OsStringExt},
    sync::Arc,
};

// Ctrl+矢印で選択外へ現在行が動くので、選択・現在行・Shift の起点は独立に扱う。
const SELECTED: u8 = 1;
const CURSOR: u8 = 2;
const ANCHOR: u8 = 4;
const FOCUS: u8 = 8;

pub(in crate::gui) struct SelectionOffer {
    entries: Arc<Vec<Entry>>,
    visible: Arc<Vec<usize>>,
    selected: Arc<Selection>,
    cursor: Option<usize>,
    anchor: Option<usize>,
    row_focus: bool,
}

impl Tab {
    // ここは UI スレッド。全選択でも一覧と選択状態の参照だけを渡す。
    pub(in crate::gui) fn outgoing_selection(&self) -> Option<SelectionOffer> {
        if self.selection_count() == 0 && self.cursor.is_none() && self.anchor.is_none() {
            return None;
        }
        let (entries, visible) = self.visible_snapshot();
        Some(SelectionOffer {
            entries,
            visible,
            selected: self.selection.clone(),
            cursor: self.cursor,
            anchor: self.anchor,
            row_focus: self.row_focus,
        })
    }
}

// 通常は監視更新と同じ識別情報と役割だけを渡す。UTF-16 のまま保存して
// Unicode に変換できない名前も置換文字で別のファイルと取り違えない。
type Item = (Vec<u16>, bool, u64, u8);
// 配列の区切り、作成時刻（u64）、種別、役割を含めた 1 件あたりの上限。
const ITEM_OVERHEAD: usize = 40;
// 先頭の識別子 1 バイトと、全項目の照合値 8 バイト。
const DENSE_HEADER: usize = 9;

impl SelectionOffer {
    fn roles(&self, row: usize, index: usize) -> u8 {
        let mut roles = if self.selected.contains(index) {
            SELECTED
        } else {
            0
        };
        if Some(row) == self.cursor {
            roles |= CURSOR;
            if self.row_focus {
                roles |= FOCUS;
            }
        }
        if Some(row) == self.anchor {
            roles |= ANCHOR;
        }
        roles
    }

    pub(in crate::gui) fn encode(self, limit: usize) -> io::Result<Vec<u8>> {
        // Ctrl+A ならファイル名を 1 件も変換せずに大量選択と判定できる。
        if self.selected.all
            && self
                .visible
                .len()
                .saturating_sub(self.selected.exceptions.len())
                > limit / ITEM_OVERHEAD
        {
            return self.dense(limit);
        }
        let mut items = Vec::new();
        let mut budget = limit;
        for (row, &index) in self.visible.iter().enumerate() {
            let roles = self.roles(row, index);
            if roles != 0 {
                let (name, dir, created) = identity(&self.entries[index]);
                let name = name.encode_wide().collect::<Vec<_>>();
                // JSON 内の u16 は最大 5 桁。大量選択で巨大な配列を作る前に切り替える。
                let Some(left) = budget.checked_sub(ITEM_OVERHEAD + 6 * name.len()) else {
                    return self.dense(limit);
                };
                budget = left;
                items.push((name, dir, created, roles));
            }
        }
        if items.is_empty() {
            return Err(invalid());
        }
        Ok(serde_json::to_vec(&items)?)
    }

    // 大量の Ctrl+A などでパイプの上限を超える場合のみ、全項目を識別情報順に
    // 並べて役割を 1 バイトずつ送る。照合できなければ移動自体を取りやめる。
    fn dense(&self, limit: usize) -> io::Result<Vec<u8>> {
        if self.visible.is_empty() || self.visible.len() + DENSE_HEADER > limit {
            return Err(invalid());
        }
        let mut bytes = Vec::with_capacity(self.visible.len() + DENSE_HEADER);
        bytes.resize(DENSE_HEADER, 0);
        let mut hash = DefaultHasher::new();
        for (row, index) in ordered(&self.entries, &self.visible) {
            let roles = self.roles(row, index);
            (identity(&self.entries[index]), roles).hash(&mut hash);
            bytes.push(roles);
        }
        bytes[1..DENSE_HEADER].copy_from_slice(&hash.finish().to_le_bytes());
        Ok(bytes)
    }
}

fn ordered(entries: &[Entry], visible: &[usize]) -> Vec<(usize, usize)> {
    let mut rows = visible.iter().copied().enumerate().collect::<Vec<_>>();
    rows.sort_unstable_by_key(|&(_, index)| identity(&entries[index]));
    rows
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

#[derive(Default)]
struct Matched {
    restored: Restored,
    row_focus: bool,
}

impl Matched {
    fn add(&mut self, row: usize, index: usize, roles: u8) {
        if roles & CURSOR != 0 {
            self.restored.cursor = Some(row);
            self.row_focus = roles & FOCUS != 0;
        }
        if roles & ANCHOR != 0 {
            self.restored.anchor = Some(row);
        }
        if (roles & SELECTED != 0) != self.restored.selection.all {
            self.restored.selection.exceptions.insert(index);
        }
    }

    fn read(list: &Listing, bytes: &[u8]) -> io::Result<Self> {
        let mut result = Self::default();
        let mut seen = 0;
        let mut validate = |roles: u8| {
            if roles & !(SELECTED | CURSOR | ANCHOR | FOCUS) != 0
                || roles & FOCUS != 0 && roles & CURSOR == 0
                || seen & roles & (CURSOR | ANCHOR) != 0
            {
                return Err(invalid());
            }
            seen |= roles;
            Ok(())
        };
        if bytes.first() == Some(&0) {
            if bytes.len() != list.visible.len() + DENSE_HEADER {
                return Err(invalid());
            }
            let flags = &bytes[DENSE_HEADER..];
            result.restored.selection.all =
                flags.iter().filter(|&&r| r & SELECTED != 0).count() > flags.len() / 2;
            let mut hash = DefaultHasher::new();
            for ((row, index), &roles) in
                ordered(&list.entries, &list.visible).into_iter().zip(flags)
            {
                validate(roles)?;
                (identity(&list.entries[index]), roles).hash(&mut hash);
                result.add(row, index, roles);
            }
            if bytes[1..DENSE_HEADER] != hash.finish().to_le_bytes() {
                return Err(invalid());
            }
        } else {
            let items: Vec<Item> = serde_json::from_slice(bytes).map_err(|_| invalid())?;
            let mut wanted = HashMap::with_capacity(items.len());
            for (name, dir, created, roles) in items {
                validate(roles)?;
                let name = OsString::from_wide(&name);
                if roles == 0
                    || name.is_empty()
                    || name == "."
                    || name == ".."
                    || name
                        .as_encoded_bytes()
                        .iter()
                        .any(|b| matches!(b, 0 | b'\\' | b'/' | b':'))
                    || wanted.insert(name, (dir, created, roles)).is_some()
                {
                    return Err(invalid());
                }
            }
            // 行番号を流用せず、絞り込み・並べ替え後に残る同じ項目だけを復元する。
            for (row, &index) in list.visible.iter().enumerate() {
                let (name, dir, created) = identity(&list.entries[index]);
                if let Some(&(d, c, roles)) = wanted.get(name)
                    && (dir, created) == (d, c)
                {
                    result.add(row, index, roles);
                }
            }
        }
        if seen == 0 {
            return Err(invalid());
        }
        Ok(result)
    }
}

pub(in crate::gui) struct Transferred(Outcome, Matched);

impl Job {
    pub(in crate::gui) fn run_transferred(self, selection: &[u8]) -> io::Result<Transferred> {
        let result = self.run();
        let matched = if selection.is_empty() {
            Matched::default()
        } else {
            Matched::read(result.result.as_ref().map_err(|_| invalid())?, selection)?
        };
        Ok(Transferred(result, matched))
    }
}

impl Transferred {
    pub(in crate::gui) fn apply(self, tab: &mut Tab) -> bool {
        if !tab.apply(self.0) || tab.error.is_some() {
            return false;
        }
        tab.row_focus = self.1.row_focus;
        self.1.restored.apply(tab);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(entries: Vec<Entry>) -> Listing {
        Listing {
            visible: Arc::new((0..entries.len()).collect()),
            entries: Arc::new(entries),
            ..Default::default()
        }
    }

    #[test]
    fn large_select_all_is_bounded_and_checks_every_identity_before_accepting() -> io::Result<()> {
        let count = 100_000;
        let mut tab = Tab::new(1, Default::default());
        let mut listing = list(
            (0..count)
                .map(|i| Entry::new(format!("item-{i:06}").into(), 0, 0, 0))
                .collect(),
        );
        tab.listing = Some(listing.clone());
        tab.select_all();
        tab.select(13, true, false);
        let bytes = tab.outgoing_selection().unwrap().encode(1024 * 1024)?;
        assert_eq!(bytes.len(), count + DENSE_HEADER);
        assert!(tab.outgoing_selection().unwrap().encode(count).is_err());
        drop(tab);
        Arc::make_mut(&mut listing.visible).reverse();
        let restored = Matched::read(&listing, &bytes)?.restored;
        assert!(restored.selection.all);
        assert_eq!(restored.selection.exceptions.len(), 1);
        assert!(!restored.selection.contains(13));
        assert_eq!(restored.anchor, Some(count - 14));
        assert_eq!(restored.cursor, Some(count - 14));
        // 同じ件数・同じ名前でも作成時刻が変われば別のファイル。
        Arc::get_mut(&mut listing.entries).unwrap()[1].created += 1;
        assert!(Matched::read(&listing, &bytes).is_err());
        assert!(Matched::read(&listing, &bytes[1..]).is_err());
        Ok(())
    }

    #[test]
    fn malformed_roles_or_names_cannot_replace_a_valid_tab() {
        let listing = Listing::default();
        let item = |n, roles| (vec![n], false, 123, roles);
        for items in [
            vec![],
            vec![item(65, 0)],
            vec![item(65, 16)],
            vec![item(65, FOCUS)],
            vec![item(65, ANCHOR), item(66, ANCHOR)],
            vec![item(65, CURSOR), item(66, CURSOR)],
            vec![item(65, SELECTED), item(65, ANCHOR)],
            vec![item(0, SELECTED)],
            vec![item(47, SELECTED)],
        ] {
            assert!(Matched::read(&listing, &serde_json::to_vec(&items).unwrap()).is_err());
        }
    }

    #[test]
    fn renamed_or_replaced_files_do_not_receive_selection_or_focus() -> io::Result<()> {
        let name = OsString::from_wide(&[0xd83d]);
        let mut tab = Tab::new(1, Default::default());
        assert!(tab.outgoing_selection().is_none());
        tab.listing = Some(list(vec![Entry::new(name.clone(), 0, 0, 0)]));
        tab.select(0, false, false);
        tab.row_focus = true;
        let bytes = tab.outgoing_selection().unwrap().encode(1024)?;
        let mut listing = list(vec![Entry::new(name, 0, 0, 0)]);
        let matched = Matched::read(&listing, &bytes)?;
        assert!(matched.row_focus && matched.restored.selection.contains(0));
        Arc::get_mut(&mut listing.entries).unwrap()[0].directory = true;
        let matched = Matched::read(&listing, &bytes)?;
        assert!(!matched.row_focus && !matched.restored.selection.contains(0));
        assert_eq!(matched.restored.cursor, None);
        assert_eq!(matched.restored.anchor, None);
        Ok(())
    }
}
