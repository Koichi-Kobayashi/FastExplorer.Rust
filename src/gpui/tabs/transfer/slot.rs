//! ドロップ先は受け取り側が直前に描いたタブ欄から決める。
//! 縦横とも、表示行の番号と、折りたたんだタブを含む挿入位置は別物。
use super::{Explorer, Page, TabUi, index};
use crate::gui::tabs::{Unit, group_range};
use gpui::{Bounds, Pixels, Point, px};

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

// 表示上の挿入線と実際のドロップ先を同じ判定から求める。
struct Landing {
    slot: Slot,
    marker: Option<Bounds<Pixels>>,
}

impl Explorer {
    pub(super) fn tab_slot(&self, position: Point<Pixels>) -> Option<Slot> {
        Some(self.tab_landing(position)?.slot)
    }

    pub(super) fn tab_marker(&self, position: Point<Pixels>) -> Option<Bounds<Pixels>> {
        self.tab_landing(position)?.marker
    }

    pub(super) fn marker_at(&self, bounds: Bounds<Pixels>, after: bool) -> Option<Bounds<Pixels>> {
        marker(self.vertical, self.tab_strip(), bounds, after)
    }

    fn tab_landing(&self, position: Point<Pixels>) -> Option<Landing> {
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

fn marker(
    vertical: bool,
    strip: Bounds<Pixels>,
    bounds: Bounds<Pixels>,
    after: bool,
) -> Option<Bounds<Pixels>> {
    if bounds.is_empty() || strip.is_empty() {
        return None;
    }
    // タブ欄の端でも線が欠けないよう、中心を境界から最大 1 DIP 内側に寄せる。
    // 展開したグループの末尾が画面外の場合は、欄の端に線を残す。
    let mut line = bounds;
    if vertical {
        let edge = if after { bounds.bottom() } else { bounds.top() };
        line.size.height = px(2.).min(strip.size.height);
        let last = strip.top() + (strip.size.height - line.size.height);
        line.origin.y = (edge - px(1.)).clamp(strip.top(), last);
    } else {
        let edge = if after { bounds.right() } else { bounds.left() };
        line.size.width = px(2.).min(strip.size.width);
        let last = strip.left() + (strip.size.width - line.size.width);
        line.origin.x = (edge - px(1.)).clamp(strip.left(), last);
    }
    let line = line.intersect(&strip);
    (!line.is_empty()).then_some(line)
}

fn locate(
    pages: &[Page],
    tabs: &TabUi,
    vertical: bool,
    strip: Bounds<Pixels>,
    position: Point<Pixels>,
    child: impl Fn(usize) -> Option<Bounds<Pixels>>,
) -> Option<Landing> {
    if !strip.contains(&position) {
        return None;
    }
    let axis = |p: Point<Pixels>| if vertical { p.y } else { p.x };
    let at = axis(position);
    let landing = |slot: Slot, row: usize, after: bool| {
        // 移動元は未ロック。normalize が同じグループのロックタブを先頭に
        // 固定するため、そこに重ねたときは最後のロックタブの後ろを示す。
        let locked = pages[slot.index..]
            .iter()
            .take_while(|p| p.tab.locked && p.tab.group == slot.group)
            .count();
        let (row, after) = if locked > 0 {
            (row + usize::from(after) + locked - 1, true)
        } else {
            (row, after)
        };
        let marker = child(row).and_then(|b| marker(vertical, strip, b, after));
        Some(Landing { slot, marker })
    };
    // 縦タブだけ先頭に「タブ」の見出しがある。＋とその先の余白はグループ外。
    if vertical && at < child(0)?.bottom() {
        return landing(Slot::new(pages, 0, None, true), 1, false);
    }
    let items = tabs.items(pages);
    let start = usize::from(vertical);
    let add = child(start + items.len())?;
    if add.is_empty() {
        return None;
    }
    if at >= axis(add.origin) {
        return landing(
            Slot::new(pages, pages.len(), None, true),
            start + items.len(),
            false,
        );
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
            nearest = Some((unit, center, start + i));
            break;
        }
        if nearest.is_none_or(|(_, old, _)| (at - center).abs() < (at - old).abs()) {
            nearest = Some((unit, center, start + i));
        }
    }
    let (unit, center, row) = nearest?;
    match unit {
        Unit::Tab(id) => {
            let after = at > center;
            landing(Slot::at_tab(pages, index(pages, id)?, after)?, row, after)
        }
        Unit::Group(id) => {
            let range = group_range(pages, id)?;
            let expanded = tabs.groups.get(&id)?.expanded;
            let last = if expanded { row + range.len() } else { row };
            landing(Slot::new(pages, range.end, Some(id), expanded), last, true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::tabs::Group;
    use gpui::{point, size};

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
        for (x, index, line) in [
            (203., 1, 200.),
            (218., 2, 219.),
            (229., 2, 219.),
            (301., 3, 319.),
            (499., 3, 319.),
        ] {
            let landing = hit(x, 100.).unwrap();
            assert_eq!(landing.slot.index, index);
            assert_eq!(landing.marker, Some(rect(line, 2.)));
        }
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
        let line = |y| Some(Bounds::new(point(px(0.), px(y)), size(px(150.), px(2.))));
        let caption = hit(&tabs, 10.).unwrap();
        assert_eq!(caption.slot.index, 0);
        assert_eq!(caption.marker, line(33.));
        let collapsed = hit(&tabs, 72.).unwrap();
        assert_eq!(collapsed.marker, line(98.));
        let header = collapsed.slot;
        assert_eq!((header.index, header.group), (3, Some(8)));
        assert!(header.valid(&pages, &tabs));
        assert_eq!(hit(&tabs, 110.).unwrap().slot.group, None);
        tabs.groups.get_mut(&8).unwrap().expanded = true;
        assert!(!header.valid(&pages, &tabs));
        assert_eq!(hit(&tabs, 72.).unwrap().marker, line(166.));
        let slot = |y| hit(&tabs, y).map(|landing| landing.slot);
        assert_eq!(slot(110.), Slot::at_tab(&pages, 1, false));
        assert_eq!(slot(130.), Slot::at_tab(&pages, 1, true));
        assert_eq!(slot(158.).unwrap().group, Some(8));
        assert_eq!(slot(178.).unwrap().group, None);
        assert_eq!(slot(290.).unwrap().index, 3);
        assert_eq!(hit(&tabs, 290.).unwrap().marker, line(169.));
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
        assert_eq!(
            hit.map(|landing| landing.slot),
            Slot::at_tab(&pages, 0, false)
        );
    }

    #[test]
    fn marker_follows_the_fixed_tabs_and_stays_inside_the_strip() {
        let mut pages = pages();
        pages[0].tab.locked = true;
        pages[1].tab.locked = true;
        let tabs = TabUi::new(1);
        let hit = |width, x| {
            locate(
                &pages,
                &tabs,
                false,
                Bounds::new(point(px(40.), px(12.)), size(px(width), px(30.))),
                point(px(x), px(20.)),
                |i| {
                    Some(Bounds::new(
                        point(px(40. + i as f32 * 100.), px(10.)),
                        size(px(100.), px(35.)),
                    ))
                },
            )
            .and_then(|landing| landing.marker)
        };
        let line = |x| Some(Bounds::new(point(px(x), px(12.)), size(px(2.), px(30.))));
        assert_eq!(hit(400., 45.), line(239.));
        assert_eq!(hit(400., 115.), line(239.));
        assert_eq!(hit(180., 45.), line(218.));
        assert_eq!(hit(180., 205.), line(218.));
    }

    #[test]
    fn scrolled_group_header_points_to_the_clipped_group_end() {
        let mut pages = pages();
        let mut tabs = TabUi::new(1);
        pages[1].tab.group = Some(8);
        pages[2].tab.group = Some(8);
        tabs.groups.insert(
            8,
            Group {
                expanded: true,
                ..Group::default()
            },
        );
        let strip = Bounds::new(point(px(440.), px(130.)), size(px(180.), px(50.)));
        let landing = locate(&pages, &tabs, true, strip, point(px(530.), px(135.)), |i| {
            Some(Bounds::new(
                point(px(445.), px(50. + i as f32 * 34.)),
                size(px(170.), px(31.)),
            ))
        })
        .unwrap();
        assert_eq!((landing.slot.index, landing.slot.group), (3, Some(8)));
        assert_eq!(
            landing.marker,
            Some(Bounds::new(
                point(px(445.), px(178.)),
                size(px(170.), px(2.))
            ))
        );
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
