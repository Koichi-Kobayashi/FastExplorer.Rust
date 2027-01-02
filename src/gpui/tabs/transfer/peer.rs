//! 同一プロセスのウィンドウ間では GPUI のハンドルを使う。
//! メニューの表示番号は再利用されるため、宛先の検索には使わない。
use super::{Explorer, Page, TabUi, group, index};
use crate::{gui::profile::MAX_TABS, language::fill};
use gpui::{App, Context, EntityId, Window, WindowHandle};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::gui::tabs) struct Peer {
    window: WindowHandle<Explorer>,
    number: usize,
    // 左右を切り替えたり右ペインを作り直した場合、古いメニューの操作を適用しない。
    right: Option<EntityId>,
    active: u64,
}

impl Peer {
    pub(in crate::gui::tabs) fn label(self, moving: bool) -> String {
        fill(
            if moving {
                "ウィンドウ #{0} に移動"
            } else {
                "ウィンドウ #{0} に複製"
            },
            self.number,
        )
    }
}

impl Explorer {
    fn destination(&self, source: &Self, cx: &App) -> Option<Peer> {
        if self.window == source.window
            || self.workspace.entity_id() != source.workspace.entity_id()
        {
            return None;
        }
        self.receiver(cx)
    }

    pub(super) fn receiver(&self, cx: &App) -> Option<Peer> {
        if self.any_pane_blocked(cx) {
            return None;
        }
        let right = if self.layout.shown && self.layout.right_active {
            Some(self.layout.right.as_ref()?)
        } else {
            None
        };
        let pane = right.map_or(self, |r| r.read(cx));
        if pane.pages.len() >= MAX_TABS
            || pane.editing
            || pane.tab_ui.popup.is_some()
            || pane.dialog_open()
            || pane.special.applying()
        {
            return None;
        }
        Some(Peer {
            window: self.window.downcast()?,
            number: self.identity.number()?,
            right: right.map(|r| r.entity_id()),
            active: pane.tab().id,
        })
    }

    pub(in crate::gui::tabs) fn peers(&self, cx: &App) -> Vec<Peer> {
        let mut peers: Vec<_> = cx
            .windows()
            .into_iter()
            .filter(|w| *w != self.window)
            .filter_map(|handle| {
                handle
                    .downcast::<Self>()?
                    .read(cx)
                    .ok()?
                    .destination(self, cx)
            })
            .collect();
        peers.sort_by_key(|peer| peer.number);
        peers
    }

    pub(in crate::gui::tabs) fn send_to_peer(
        &mut self,
        i: usize,
        peer: Peer,
        moving: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.window == peer.window.into()
            || self.any_pane_blocked(cx)
            || self.dialog_open()
            || self.editing
            || self.special.applying()
        {
            return;
        }
        let Some(source) = self.pages.get(i) else {
            return;
        };
        // 受領先が閉じた場合や状態が変わった場合は元を残す。await を挟まず、
        // 元のページを借りたまま別のウィンドウの更新と受領確認まで行う。
        let accepted = peer.window.update(cx, |root, target, cx| {
            if root.destination(self, cx) != Some(peer) {
                return false;
            }
            let accepted = if peer.right.is_some() {
                root.layout.right.as_ref().is_some_and(|right| {
                    right.update(cx, |pane, cx| {
                        pane.accept_peer(source, &self.tab_ui, moving, target, cx)
                    })
                })
            } else {
                root.accept_peer(source, &self.tab_ui, moving, target, cx)
            };
            if accepted {
                target.activate_window();
            }
            accepted
        });
        if moving && matches!(accepted, Ok(true)) {
            self.finish_tab_move(i, window, cx);
        }
    }

    pub(super) fn accept_peer(
        &mut self,
        source: &Page,
        tabs: &TabUi,
        moving: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let id = self.next_id;
        let Some(next_id) = id.checked_add(1) else {
            return false;
        };
        let Some(at) = receive_page(&mut self.pages, &mut self.tab_ui, source, tabs, id, moving)
        else {
            return false;
        };
        self.next_id = next_id;
        self.activate(at, window, cx);
        self.tab().id == id
    }
}

// タブ ID・グループ ID はペイン内でのみ有効。読み込みや展開を始める前に
// 複製した履歴、選択、表示方法、スクロール位置を確認し、宛先の ID に付け替える。
fn receive_page(
    pages: &mut Vec<Page>,
    tabs: &mut TabUi,
    source: &Page,
    source_tabs: &TabUi,
    id: u64,
    moving: bool,
) -> Option<usize> {
    if pages.len() >= MAX_TABS
        || index(pages, id).is_some()
        || source.tab.loading
        || (moving && !source.can_move())
    {
        return None;
    }
    let mut copy = source.duplicate(id);
    if moving
        && (!source.tab.matches_copy(&copy.tab)
            || source.offset_y() != copy.offset_y()
            || source.list_style.to_json() != copy.list_style.to_json())
    {
        return None;
    }
    if source.tab.group.is_some() {
        let (_, incoming) = group(source, source_tabs)?;
        let group_id = tabs
            .groups
            .iter()
            .find(|(_, g)| g.name == incoming.name && g.color == incoming.color)
            .map(|(&id, _)| id)
            .or_else(|| (1..=u64::MAX).find(|n| !tabs.groups.contains_key(n)))?;
        tabs.groups
            .entry(group_id)
            .or_insert_with(|| incoming.clone());
        copy.tab.group = Some(group_id);
    }
    pages.push(copy);
    let selected = tabs.normalize(pages, id);
    (pages[selected].tab.id == id).then_some(selected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::tabs::Group;

    fn grouped() -> (Page, TabUi) {
        let mut source = Page::new(1, r"C:\資料".into());
        source.tab.history.visit("tag:品質".into());
        source.tab.filter = "仕様😀".into();
        source.tab.group = Some(1);
        source.restore_y = 112.;
        let mut tabs = TabUi::new(1);
        tabs.groups.insert(
            1,
            Group {
                name: "開発".into(),
                color: [10, 20, 30],
                expanded: false,
            },
        );
        (source, tabs)
    }

    #[test]
    fn incoming_group_does_not_replace_an_unrelated_group_with_the_same_id() {
        let (source, source_tabs) = grouped();
        let mut tabs = TabUi::new(1);
        let mut pages = vec![Page::new(1, r"D:\work".into())];
        pages[0].tab.group = Some(1);
        tabs.groups.insert(1, Group::default());
        let at = receive_page(&mut pages, &mut tabs, &source, &source_tabs, 2, true).unwrap();
        let received = &pages[at];
        assert_eq!(received.tab.id, 2);
        assert!(received.tab.history == source.tab.history);
        assert_eq!(received.tab.filter, source.tab.filter);
        assert_eq!(received.offset_y(), 112.);
        assert_eq!(received.tab.group, Some(2));
        assert_eq!(tabs.groups.get(&2), source_tabs.groups.get(&1));
        assert_eq!(tabs.groups.get(&1), Some(&Group::default()));
        assert_eq!(pages[0].tab.group, Some(1));
        assert_eq!(source.tab.group, Some(1));
    }

    #[test]
    fn locked_copy_joins_matching_group_and_is_selected_after_ordering() {
        let (mut source, source_tabs) = grouped();
        let mut tabs = TabUi::new(1);
        let mut pages = vec![Page::new(1, r"D:\work".into())];
        pages[0].tab.group = Some(9);
        tabs.groups.insert(9, source_tabs.groups[&1].clone());
        source.tab.locked = true;
        assert!(receive_page(&mut pages, &mut tabs, &source, &source_tabs, 2, true).is_none());
        assert_eq!(pages.len(), 1);
        let at = receive_page(&mut pages, &mut tabs, &source, &source_tabs, 2, false).unwrap();
        assert_eq!(at, 0);
        assert!(pages[at].tab.locked);
        assert_eq!(pages[at].tab.group, Some(9));
        assert_eq!(pages[1].tab.id, 1);
        assert_eq!(tabs.groups.len(), 1);
    }

    #[test]
    fn stale_transfer_is_refused_without_mutating_either_pane() {
        let (mut source, mut source_tabs) = grouped();
        let mut tabs = TabUi::new(1);
        let mut pages = vec![Page::new(1, r"D:\work".into())];
        assert!(receive_page(&mut pages, &mut tabs, &source, &source_tabs, 1, true).is_none());
        source.tab.loading = true;
        assert!(receive_page(&mut pages, &mut tabs, &source, &source_tabs, 2, false).is_none());
        source.tab.loading = false;
        source.tab.error = Some("unreadable".into());
        assert!(receive_page(&mut pages, &mut tabs, &source, &source_tabs, 2, true).is_none());
        source.tab.error = None;
        source_tabs.groups.clear();
        assert!(receive_page(&mut pages, &mut tabs, &source, &source_tabs, 2, true).is_none());
        assert!(tabs.groups.is_empty());
        assert_eq!(pages.len(), 1);
        assert_eq!(source.tab.id, 1);
    }
}
