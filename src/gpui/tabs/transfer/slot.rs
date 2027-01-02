//! ドロップ先は受け取り側が直前に描いたタブ欄から決める。
//! 縦横とも、表示行の番号と、折りたたんだタブを含む挿入位置は別物。
use super::{Explorer, Page, TabUi, index};
use crate::gui::tabs::{Unit, group_range};
use gpui::{Bounds, Pixels, Point};

// 隣接タブの ID・所属・ロック状態。別プロセスからの読み込み中にも
// タブは閉じたり並べ替えたりできるので、添字の一致だけでは受け取らない。
type Neighbor = (u64, Option<u64>, bool);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::gui::tabs) struct Slot {
    pub index: usize,
    pub group: Option<u64>,
    previous: Option<Neighbor>,
    next: Option<Neighbor>,
    expanded: bool,
}

impl Slot {
    fn new(pages: &[Page], index: usize, group: Option<u64>, expanded: bool) -> Self {
        let neighbor = |p: &Page| (p.tab.id, p.tab.group, p.tab.locked);
        Self {
            index,
            group,
            previous: index
                .checked_sub(1)
                .and_then(|i| pages.get(i))
                .map(neighbor),
            next: pages.get(index).map(neighbor),
            expanded,
        }
    }

    pub(super) fn at_tab(pages: &[Page], index: usize, after: bool) -> Option<Self> {
        let group = pages.get(index)?.tab.group;
        Some(Self::new(pages, index + usize::from(after), group, true))
    }

    pub(super) fn valid(&self, pages: &[Page], tabs: &TabUi) -> bool {
        self.index <= pages.len()
            && self.group.is_none_or(|id| {
                tabs.groups
                    .get(&id)
                    .is_some_and(|g| g.expanded == self.expanded)
            })
            && *self == Self::new(pages, self.index, self.group, self.expanded)
    }
}

impl Explorer {
    pub(super) fn tab_slot(&self, position: Point<Pixels>) -> Option<Slot> {
        let scroll = &self.tab_ui.scroll;
        let offset = scroll.offset();
        locate(
            &self.pages,
            &self.tab_ui,
            self.vertical,
            self.tab_strip(),
            position,
            |i| scroll.bounds_for_item(i).map(|bounds| bounds + offset),
        )
    }
}

fn locate(
    pages: &[Page],
    tabs: &TabUi,
    vertical: bool,
    strip: Bounds<Pixels>,
    position: Point<Pixels>,
    child: impl Fn(usize) -> Option<Bounds<Pixels>>,
) -> Option<Slot> {
    if !strip.contains(&position) {
        return None;
    }
    let axis = |p: Point<Pixels>| if vertical { p.y } else { p.x };
    let at = axis(position);
    // 縦タブだけ先頭に「タブ」の見出しがある。＋とその先の余白はグループ外。
    if vertical && at < child(0)?.bottom() {
        return Some(Slot::new(pages, 0, None, true));
    }
    let items = tabs.items(pages);
    let start = usize::from(vertical);
    let add = child(start + items.len())?;
    if add.is_empty() {
        return None;
    }
    if at >= axis(add.origin) {
        return Some(Slot::new(pages, pages.len(), None, true));
    }
    // 画面外の行は除き、部分的に見えている行は見える範囲を二分する。
    // 行間の余白も、通常版と同様に最寄りの見出しを基準とする。
    let mut nearest = None;
    for (i, unit) in items.into_iter().enumerate() {
        let visible = child(start + i)?.intersect(&strip);
        if visible.is_empty() {
            continue;
        }
        let center = axis(visible.center());
        // 端に数 px だけ見える行の中心が隣の行を奪わないよう、直下の行を優先する。
        if at >= axis(visible.origin) && at < axis(visible.bottom_right()) {
            nearest = Some((unit, center));
            break;
        }
        if nearest.is_none_or(|(_, old)| (at - center).abs() < (at - old).abs()) {
            nearest = Some((unit, center));
        }
    }
    let (unit, center) = nearest?;
    match unit {
        Unit::Tab(id) => Slot::at_tab(pages, index(pages, id)?, at > center),
        Unit::Group(id) => {
            let end = group_range(pages, id)?.end;
            Some(Slot::new(
                pages,
                end,
                Some(id),
                tabs.groups.get(&id)?.expanded,
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::tabs::Group;
    use gpui::{point, px, size};

    fn pages() -> Vec<Page> {
        (1..=3)
            .map(|id| Page::new(id, Default::default()))
            .collect()
    }

    #[test]
    fn horizontal_drop_uses_the_visible_halves_and_ignores_other_panes() {
        let pages = pages();
        let tabs = TabUi::new(1);
        let rect = |x, width| Bounds::new(point(px(x), px(80.)), size(px(width), px(40.)));
        // スクロール後。1 は画面外、2 は右端 20 px だけ、3 は全体が見える。
        let hit = |x, y| {
            locate(
                &pages,
                &tabs,
                false,
                rect(200., 300.),
                point(px(x), px(y)),
                |i| Some(rect(20. + i as f32 * 100., 100.)),
            )
        };
        assert!(hit(199., 100.).is_none());
        assert!(hit(201., 79.).is_none());
        assert_eq!(hit(203., 100.).unwrap().index, 1);
        assert_eq!(hit(218., 100.).unwrap().index, 2);
        assert_eq!(hit(229., 100.).unwrap().index, 2);
        assert_eq!(hit(301., 100.).unwrap().index, 3);
        assert_eq!(hit(499., 100.).unwrap().index, 3);
        assert!(hit(500., 100.).is_none());
    }

    #[test]
    fn vertical_caption_group_members_and_add_button_use_distinct_slots() {
        let mut pages = pages();
        let mut tabs = TabUi::new(1);
        pages[1].tab.group = Some(8);
        pages[2].tab.group = Some(8);
        tabs.groups.insert(
            8,
            Group {
                expanded: false,
                ..Group::default()
            },
        );
        let hit = |tabs: &TabUi, y| {
            locate(
                &pages,
                tabs,
                true,
                Bounds::new(Point::default(), size(px(150.), px(300.))),
                point(px(45.), px(y)),
                |i| {
                    Some(Bounds::new(
                        point(px(0.), px(i as f32 * 34.)),
                        size(px(150.), px(31.)),
                    ))
                },
            )
        };
        assert_eq!(hit(&tabs, 10.).unwrap().index, 0);
        let header = hit(&tabs, 72.).unwrap();
        assert_eq!((header.index, header.group), (3, Some(8)));
        assert!(header.valid(&pages, &tabs));
        assert_eq!(hit(&tabs, 110.).unwrap().group, None);
        tabs.groups.get_mut(&8).unwrap().expanded = true;
        assert!(!header.valid(&pages, &tabs));
        assert_eq!(hit(&tabs, 110.), Slot::at_tab(&pages, 1, false));
        assert_eq!(hit(&tabs, 130.), Slot::at_tab(&pages, 1, true));
        assert_eq!(hit(&tabs, 158.).unwrap().group, Some(8));
        assert_eq!(hit(&tabs, 178.).unwrap().group, None);
        assert_eq!(hit(&tabs, 290.).unwrap().index, 3);
    }

    #[test]
    fn sliver_of_group_header_cannot_steal_drop_on_first_visible_member() {
        let mut pages = pages();
        let mut tabs = TabUi::new(1);
        pages[0].tab.group = Some(8);
        tabs.groups.insert(
            8,
            Group {
                expanded: true,
                ..Group::default()
            },
        );
        let hit = locate(
            &pages,
            &tabs,
            false,
            Bounds::new(point(px(98.), px(0.)), size(px(250.), px(32.))),
            point(px(103.), px(10.)),
            |i| {
                Some(Bounds::new(
                    point(px(i as f32 * 100.), px(0.)),
                    size(px(100.), px(32.)),
                ))
            },
        );
        assert_eq!(hit, Slot::at_tab(&pages, 0, false));
    }

    #[test]
    fn pending_drop_rejects_replacements_lock_changes_and_reordering() {
        let mut pages = pages();
        let tabs = TabUi::new(1);
        let slot = Slot::at_tab(&pages, 1, false).unwrap();
        assert!(slot.valid(&pages, &tabs));
        pages.swap(1, 2);
        assert!(!slot.valid(&pages, &tabs));
        pages.swap(1, 2);
        pages[0].tab.locked = true;
        assert!(!slot.valid(&pages, &tabs));
        pages[0].tab.locked = false;
        pages[1] = Page::new(4, Default::default());
        assert!(!slot.valid(&pages, &tabs));
    }
}
