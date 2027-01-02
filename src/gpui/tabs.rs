//! ペイン単位のタブ操作。縦横で同じ表示順と履歴を使い、操作対象は不変の ID で識別する。
#[path = "../tab_history.rs"]
mod history;
mod transfer;
pub(super) use transfer::remote::Remote;

use super::{
    Explorer, Page,
    input::{InputEvent, TextInput},
    model::Action,
    toolbar::with_hint,
    view::{Palette, glyph},
};
use crate::language::{fill, tr};
use fast_explorer::navigation::{self, Direction};
use gpui::{
    AnyElement, Context, Div, Entity, EntityId, Focusable, KeyDownEvent, MouseButton,
    MouseDownEvent, Pixels, Point, ScrollHandle, Stateful, Window, anchored, deferred, div,
    prelude::*, px, rgb,
};
use history::TabHistory;
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
};

const COLORS: [[u8; 3]; 8] = [
    [30, 144, 255],
    [125, 89, 207],
    [211, 73, 152],
    [214, 69, 69],
    [226, 137, 11],
    [60, 157, 73],
    [12, 156, 164],
    [106, 123, 142],
];

fn color([r, g, b]: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, r, g, b])
}

pub(super) use crate::interop::values::Group;

struct Closed {
    page: Page,
    index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Unit {
    Tab(u64),
    Group(u64),
}

struct Editor {
    target: Unit,
    name: Entity<TextInput>,
    color: [u8; 3],
}

enum Popup {
    Menu(Unit),
    Closed,
    Edit(Editor),
}

pub(super) struct TabUi {
    pub groups: BTreeMap<u64, Group>,
    pub(super) external_hover: super::dnd::ExternalHover,
    history: TabHistory,
    closed: Vec<Closed>,
    redirects: HashMap<u64, Page>,
    popup: Option<(Point<Pixels>, Popup)>,
    // メニュー表示中に別のウィンドウが開閉しても、選択肢を入れ替えない。
    remote_peers: Vec<crate::tab_transport::Peer>,
    // ドラッグ表示の寿命を越えて、前の操作を次のファイルドロップに持ち越さない。
    tab_drag: Option<gpui::WeakEntity<Drag>>,
    guide: Option<(usize, gpui::Bounds<Pixels>)>,
    scroll: ScrollHandle,
}

impl TabUi {
    pub fn new(active: u64) -> Self {
        Self {
            groups: BTreeMap::new(),
            external_hover: Default::default(),
            history: TabHistory::new(active),
            closed: Vec::new(),
            redirects: HashMap::new(),
            popup: None,
            remote_peers: Vec::new(),
            tab_drag: None,
            guide: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub(super) fn popup_open(&self) -> bool {
        self.popup.is_some()
    }

    // 最初の所属タブの位置にグループを集め、各グループ内でロック済みを手前に置く。
    fn normalize(&mut self, pages: &mut [Page], active: u64) -> usize {
        let mut ranks = HashMap::new();
        let mut first = HashMap::new();
        for (i, page) in pages.iter_mut().enumerate() {
            let tab = &mut page.tab;
            tab.group = tab.group.filter(|g| self.groups.contains_key(g));
            let rank = match tab.group {
                Some(g) => *first.entry(g).or_insert(i + 1),
                None if tab.locked => 0,
                None => i + 1,
            };
            ranks.insert(tab.id, rank);
        }
        pages.sort_by_key(|p| (ranks[&p.tab.id], !p.tab.locked));
        self.groups.retain(|id, _| {
            first.contains_key(id) || self.closed.iter().any(|c| c.page.tab.group == Some(*id))
        });
        index(pages, active).unwrap_or(0)
    }

    fn items(&self, pages: &[Page]) -> Vec<Unit> {
        let mut result = Vec::new();
        let mut last = None;
        for page in pages {
            let group = page.tab.group;
            if let Some(id) = group
                && group != last
            {
                result.push(Unit::Group(id));
            }
            last = group;
            if group
                .and_then(|id| self.groups.get(&id))
                .is_none_or(|g| g.expanded)
            {
                result.push(Unit::Tab(page.tab.id));
            }
        }
        result
    }

    // 添字は変更後に別のページを指し得る。先にIDを控えて並べ替え後に引き直す。
    fn edit_order(
        &mut self,
        pages: &mut [Page],
        active: usize,
        edit: impl FnOnce(&mut Self, &mut [Page]),
    ) -> usize {
        let id = pages[active].tab.id;
        edit(self, pages);
        self.normalize(pages, id)
    }

    fn assign(&mut self, pages: &mut [Page], tab: u64, group: Option<u64>) {
        let Some(from) = index(pages, tab) else {
            return;
        };
        if let Some(g) = group {
            let Some(target) = self.groups.get_mut(&g) else {
                return;
            };
            target.expanded = true;
        }
        let old = pages[from].tab.group;
        if old == group {
            return;
        }
        // 既存グループの末尾に挿入。グループから外す場合は元グループの直後へ。
        let dest = pages.iter().rposition(|p| p.tab.group == group.or(old));
        pages[from].tab.group = group;
        if let Some(at) = dest {
            slide(pages, from..from + 1, at + 1);
        }
    }

    fn reorder(&mut self, pages: &mut [Page], unit: Unit, target: Option<Unit>) {
        if target == Some(unit) {
            return;
        }
        match unit {
            Unit::Tab(id) => {
                let Some(from) = index(pages, id) else { return };
                match target {
                    Some(Unit::Tab(other)) => {
                        let Some(to) = index(pages, other) else {
                            return;
                        };
                        if pages[from].tab.locked != pages[to].tab.locked {
                            return;
                        }
                        pages[from].tab.group = pages[to].tab.group;
                        slide(pages, from..from + 1, to + usize::from(to > from));
                    }
                    Some(Unit::Group(g)) => self.assign(pages, id, Some(g)),
                    None => {
                        pages[from].tab.group = None;
                        let end = pages.len();
                        slide(pages, from..from + 1, end);
                    }
                }
            }
            Unit::Group(g) => {
                let Some(range) = group_range(pages, g) else {
                    return;
                };
                // グループをドラッグした場合、移動先のグループも分断しない。
                let dest = match target {
                    Some(Unit::Group(group)) => group_range(pages, group),
                    Some(Unit::Tab(id)) => index(pages, id).and_then(|i| {
                        pages[i]
                            .tab
                            .group
                            .map_or(Some(i..i + 1), |id| group_range(pages, id))
                    }),
                    None => Some(pages.len()..pages.len()),
                };
                if let Some(to) = dest {
                    slide(
                        pages,
                        range.clone(),
                        if range.start < to.start {
                            to.end
                        } else {
                            to.start
                        },
                    );
                }
            }
        }
    }

    fn remember(&mut self, mut page: Page, index: usize, selected: u64) {
        self.redirects.remove(&page.tab.id);
        self.history.close(page.tab.id, selected);
        page.tab.suspend();
        self.closed.insert(0, Closed { page, index });
        self.closed.truncate(20);
    }
}

fn visible_tab_hit(
    strip: gpui::Bounds<Pixels>,
    item: gpui::Bounds<Pixels>,
    offset: Point<Pixels>,
    position: Point<Pixels>,
) -> bool {
    strip.contains(&position) && item.contains(&(position - offset))
}

fn index(pages: &[Page], id: u64) -> Option<usize> {
    pages.iter().position(|p| p.tab.id == id)
}

fn group_range(pages: &[Page], group: u64) -> Option<std::ops::Range<usize>> {
    let member = |p: &Page| p.tab.group == Some(group);
    Some(pages.iter().position(member)?..pages.iter().rposition(member)? + 1)
}

// コピーせずに連続したタブを挿入境界まで移動する。
fn slide(pages: &mut [Page], range: std::ops::Range<usize>, to: usize) {
    if to < range.start {
        pages[to..range.end].rotate_right(range.len());
    } else if to > range.end {
        pages[range.start..to].rotate_left(range.len());
    }
}

impl Explorer {
    pub(super) fn reset_tabs(&mut self) {
        let active = self.tab().id;
        let groups = std::mem::take(&mut self.tab_ui.groups);
        self.tab_ui = TabUi::new(active);
        self.tab_ui.groups = groups;
        self.normalize_pages();
        self.reveal_tab();
    }

    fn normalize_pages(&mut self) {
        let id = self.tab().id;
        self.active = self.tab_ui.normalize(&mut self.pages, id);
    }

    pub(super) fn tab_strip(&self) -> gpui::Bounds<Pixels> {
        self.tab_ui.scroll.bounds()
    }

    // GPUI のドラッグ通知にはスクロールで隠れた子要素も含まれる。
    // 待機中のタブの並べ替え、折りたたみ、スクロールもここで再確認する。
    pub(super) fn tab_under_pointer(&self, id: u64, position: Point<Pixels>) -> bool {
        let scroll = &self.tab_ui.scroll;
        self.tab_ui
            .items(&self.pages)
            .iter()
            .position(|u| *u == Unit::Tab(id))
            .and_then(|i| scroll.bounds_for_item(i + usize::from(self.vertical)))
            .is_some_and(|bounds| {
                visible_tab_hit(self.tab_strip(), bounds, scroll.offset(), position)
            })
    }

    fn reveal_tab(&self) {
        if let Some(i) = self
            .tab_ui
            .items(&self.pages)
            .iter()
            .position(|u| *u == Unit::Tab(self.tab().id))
        {
            self.tab_ui
                .scroll
                .scroll_to_item(i + usize::from(self.vertical));
        }
    }

    fn select_page(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(page) = self.pages.get(i) else {
            return;
        };
        if self.active != i {
            self.ops.paste_wait.clear();
        }
        self.active = i;
        self.tab_ui.external_hover.cancel();
        self.completion.clear();
        self.tab_ui.history.select(page.tab.id);
        if let Some(id) = page.tab.group
            && let Some(group) = self.tab_ui.groups.get_mut(&id)
        {
            group.expanded = true;
        }
        self.filter
            .update(cx, |field, cx| field.set_text(page.tab.filter.clone(), cx));
        self.tab_ui.popup = None;
        self.editing = false;
        self.reveal_tab();
        if self.tab().needs_load() {
            self.go(Action::Refresh, cx);
        }
        cx.notify();
    }

    pub(super) fn activate(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.select_page(i, cx);
        self.focus_list(window, cx);
    }

    pub(super) fn insert_page(&mut self, at: usize, page: Page, cx: &mut Context<Self>) {
        self.active = at.min(self.pages.len());
        self.pages.insert(self.active, page);
        self.normalize_pages();
        self.select_page(self.active, cx);
    }

    pub(super) fn add(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let page = Page::new(self.next_id, path);
        self.next_id += 1;
        let at = if self.vertical && self.general.after {
            self.active + 1
        } else {
            self.pages.len()
        };
        self.insert_page(at, page, cx);
        self.focus_list(window, cx);
    }

    pub(super) fn close(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        // キー・中クリック・メニューのどれからも、最後のロックタブを閉じさせない。
        if self.pages.get(i).is_none_or(|page| page.tab.locked) {
            return;
        }
        if self.pages.len() == 1 {
            self.close_pane(window, cx);
            return;
        }
        let page = self.pages.remove(i);
        self.active = (self.active - usize::from(i < self.active)).min(self.pages.len() - 1);
        self.tab_ui
            .remember(page, i, self.pages[self.active].tab.id);
        self.normalize_pages();
        self.activate(self.active, window, cx);
    }

    fn reopen(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = self
            .tab_ui
            .closed
            .iter()
            .position(|entry| entry.page.tab.id == id)
        {
            let Closed { mut page, index } = self.tab_ui.closed.remove(i);
            // 閉じる直前の非同期処理が遅れて戻っても、復元後のタブとは混同しない。
            page.tab.id = self.next_id;
            self.next_id += 1;
            self.insert_page(index, page, cx);
            self.focus_list(window, cx);
        }
    }

    // ロック中のタブの履歴は変更しない。移動先を読み込めたときだけ新しいタブを開く。
    pub(super) fn redirect_locked(&mut self, action: &Action, cx: &mut Context<Self>) -> bool {
        let Some(path) = self.tab().locked_target(action) else {
            return false;
        };
        let source = self.tab().id;
        let mut page = Page::new(self.next_id, path);
        self.next_id += 1;
        page.tab.group = self.tab().group;
        let id = page.tab.id;
        self.tab_ui.redirects.remove(&source);
        let load = if matches!(action, Action::Reveal(_)) {
            action.clone()
        } else {
            Action::Refresh
        };
        let Some(job) = page.tab.request(load) else {
            self.insert_page(self.active + 1, page, cx);
            return true;
        };
        self.tab_ui.redirects.insert(source, page);
        let task = cx.background_spawn(async move { job.run() });
        cx.spawn(async move |this, cx| {
            let outcome = task.await;
            let _ = this.update(cx, |this, cx| {
                let Some(pending) = this.tab_ui.redirects.get_mut(&source) else {
                    return;
                };
                if pending.tab.id != id || !pending.tab.apply(outcome) {
                    return;
                }
                let Some(mut page) = this.tab_ui.redirects.remove(&source) else {
                    return;
                };
                let Some(i) = index(&this.pages, source) else {
                    return;
                };
                if !this.pages[i].tab.locked {
                    return;
                }
                if let Some(error) = page.tab.error.take() {
                    this.pages[i].tab.error = Some(error);
                } else {
                    page.tab.group = this.pages[i].tab.group;
                    if this.active == i {
                        this.insert_page(i + 1, page, cx);
                    } else {
                        let active = this.tab().id;
                        this.pages.insert(i + 1, page);
                        this.active = this.tab_ui.normalize(&mut this.pages, active);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        true
    }

    fn switch_history(
        &mut self,
        direction: Direction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(id) = self.tab_ui.history.peek(direction)
            && let Some(i) = index(&self.pages, id)
        {
            self.tab_ui.history.step(direction);
            self.activate(i, window, cx);
        }
    }

    pub(super) fn tab_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = event.keystroke.key.as_str();
        let m = event.keystroke.modifiers;
        if let Some((_, popup)) = &self.tab_ui.popup {
            // 入力欄の変換確定や Esc は TextInput の処理を優先する。
            if matches!(popup, Popup::Edit(_)) {
                return true;
            }
            if key == "escape" {
                self.tab_ui.popup = None;
                self.focus_list(window, cx);
            }
        } else if !m.control
            || m.alt
            || !matches!(
                key,
                "w" | "t" | "tab" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
            )
        {
            return false;
        } else if !self.focus.is_focused(window) || event.is_held {
            // 入力途中の下書きと IME を維持する。長押しによる連続開閉もここで止める。
            cx.stop_propagation();
            return true;
        } else if m.shift && key == "t" {
            if let Some(entry) = self.tab_ui.closed.first() {
                self.reopen(entry.page.tab.id, window, cx);
            }
        } else if key == "t" {
            self.add(PathBuf::new(), window, cx);
        } else if key == "w" && !m.shift {
            self.close(self.active, window, cx);
        } else if key == "tab" {
            let n = self.pages.len();
            let step = if m.shift { n - 1 } else { 1 };
            self.activate((self.active + step) % n, window, cx);
        } else if !m.shift {
            let i = if key == "9" {
                self.pages.len() - 1
            } else {
                usize::from(key.as_bytes()[0] - b'1')
            };
            self.activate(i, window, cx);
        } else {
            return false;
        }
        cx.stop_propagation();
        true
    }
}

#[derive(Clone, Copy)]
enum Cmd {
    Lock,
    Duplicate,
    Close,
    Before,
    After,
    Others,
    GroupEdit,
    Assign(Option<u64>),
    Ungroup,
    AddMember,
    OtherPane(bool),
    NewWindow,
    MoveWindow,
    Existing(transfer::peer::Peer, bool),
    RemoteWindow(crate::tab_transport::Peer, bool),
    Layout,
    Restore(u64),
    Clear,
}

impl Explorer {
    fn commands_for(&self, popup: &Popup, cx: &gpui::App) -> Vec<(String, Cmd)> {
        use Cmd::*;
        let mut items = Vec::new();
        match popup {
            Popup::Menu(Unit::Tab(id)) => {
                let Some(i) = index(&self.pages, *id) else {
                    return items;
                };
                let tab = &self.pages[i].tab;
                items.push((
                    if tab.locked {
                        tr("タブのロックを解除")
                    } else {
                        tr("タブをロック")
                    }
                    .into(),
                    Lock,
                ));
                items.push((tr("タブを複製").into(), Duplicate));
                if !tab.loading {
                    items.push((tr("新しいウィンドウにタブを複製").into(), NewWindow));
                }
                if self.pages[i].can_move() {
                    items.push((tr("新しいウィンドウへ移動").into(), MoveWindow));
                }
                if !tab.loading && !self.any_pane_blocked(cx) {
                    for peer in self.peers(cx) {
                        items.push((peer.label(false), Existing(peer, false)));
                        if self.pages[i].can_move() {
                            items.push((peer.label(true), Existing(peer, true)));
                        }
                    }
                    for &peer in &self.tab_ui.remote_peers {
                        items.push((
                            fill("ウィンドウ #{0} に複製", peer.number),
                            RemoteWindow(peer, false),
                        ));
                        if self.pages[i].can_move() {
                            items.push((
                                fill("ウィンドウ #{0} に移動", peer.number),
                                RemoteWindow(peer, true),
                            ));
                        }
                    }
                }
                items.push((tr("反対側のペインへ複製").into(), OtherPane(true)));
                if self.pages[i].can_move() {
                    items.push((tr("反対側のペインへ移動").into(), OtherPane(false)));
                }
                items.push((tr("新しいグループを作成…").into(), GroupEdit));
                for (&g, group) in &self.tab_ui.groups {
                    if tab.group != Some(g) && group_range(&self.pages, g).is_some() {
                        items.push((fill("「{0}」に追加", &group.name), Assign(Some(g))));
                    }
                }
                if tab.group.is_some() {
                    items.push((tr("グループから外す").into(), Assign(None)));
                }
                items.push((
                    if self.vertical {
                        tr("横タブに切り替え")
                    } else {
                        tr("縦タブに切り替え")
                    }
                    .into(),
                    Layout,
                ));
                if self.pages[..i].iter().any(|p| !p.tab.locked) {
                    items.push((
                        if self.vertical {
                            tr("これより上のタブを閉じる")
                        } else {
                            tr("これより左のタブを閉じる")
                        }
                        .into(),
                        Before,
                    ));
                }
                if self.pages[i + 1..].iter().any(|p| !p.tab.locked) {
                    items.push((
                        if self.vertical {
                            tr("これより下のタブを閉じる")
                        } else {
                            tr("これより右のタブを閉じる")
                        }
                        .into(),
                        After,
                    ));
                }
                if self.pages.iter().any(|p| p.tab.id != *id && !p.tab.locked) {
                    items.push((tr("他のタブをすべて閉じる").into(), Others));
                }
                if !tab.locked {
                    items.push((tr("タブを閉じる").into(), Close));
                }
            }
            Popup::Menu(Unit::Group(_)) => {
                items.push((tr("グループ名と色を編集…").into(), GroupEdit));
                items.push((tr("グループに新しいタブを追加").into(), AddMember));
                items.push((tr("グループを解除").into(), Ungroup));
            }
            Popup::Closed => {
                for closed in &self.tab_ui.closed {
                    let tab = &closed.page.tab;
                    let label = if tab.history.is_home() {
                        tr("ホーム").into()
                    } else {
                        tab.path().to_string_lossy().into_owned()
                    };
                    items.push((label, Restore(tab.id)));
                }
                if !items.is_empty() {
                    items.push((tr("閉じたタブの履歴を消去").into(), Clear));
                }
            }
            Popup::Edit(_) => {}
        }
        items
    }

    fn tab_command(&mut self, cmd: Cmd, window: &mut Window, cx: &mut Context<Self>) {
        let Some((position, popup)) = self.tab_ui.popup.take() else {
            return;
        };
        self.focus_list(window, cx);
        match (popup, cmd) {
            (Popup::Closed, Cmd::Restore(id)) => self.reopen(id, window, cx),
            (Popup::Closed, Cmd::Clear) => {
                self.tab_ui.closed.clear();
                self.normalize_pages();
            }
            (Popup::Menu(target), Cmd::GroupEdit) => self.edit_group(target, position, window, cx),
            (Popup::Menu(Unit::Group(g)), Cmd::Ungroup) => {
                self.tab_ui.groups.remove(&g);
                for closed in &mut self.tab_ui.closed {
                    if closed.page.tab.group == Some(g) {
                        closed.page.tab.group = None
                    }
                }
                self.normalize_pages();
            }
            (Popup::Menu(Unit::Group(g)), Cmd::AddMember) => {
                if let Some(range) = group_range(&self.pages, g) {
                    let mut page = Page::new(self.next_id, PathBuf::new());
                    self.next_id += 1;
                    page.tab.group = Some(g);
                    self.insert_page(range.end, page, cx);
                }
            }
            (Popup::Menu(Unit::Tab(id)), cmd) => {
                let Some(i) = index(&self.pages, id) else {
                    return;
                };
                match cmd {
                    Cmd::Duplicate => {
                        let mut page = self.pages[i].duplicate(self.next_id);
                        self.next_id += 1;
                        // 同じペインでの複製は、従来どおりロックを外して開く。
                        page.tab.locked = false;
                        self.insert_page(i + 1, page, cx);
                    }
                    Cmd::Lock => self.toggle_tab_lock(i, cx),
                    Cmd::Assign(group) => {
                        self.active =
                            self.tab_ui
                                .edit_order(&mut self.pages, self.active, |ui, pages| {
                                    ui.assign(pages, id, group)
                                });
                    }
                    Cmd::Layout => {
                        self.vertical = !self.vertical;
                        self.tab_ui.scroll = ScrollHandle::new();
                        self.sync_appearance(cx);
                    }
                    Cmd::Close => return self.close(i, window, cx),
                    Cmd::Others | Cmd::Before | Cmd::After => {
                        // まとめて閉じてもロック中のタブは残す。最後に一度だけ一覧を更新する。
                        let close = |n: usize| match cmd {
                            Cmd::Before => n < i,
                            Cmd::After => n > i,
                            _ => n != i,
                        };
                        let selected = if close(self.active) && !self.tab().locked {
                            id
                        } else {
                            self.tab().id
                        };
                        for n in (0..self.pages.len()).rev() {
                            if close(n) && !self.pages[n].tab.locked {
                                self.tab_ui.remember(self.pages.remove(n), n, selected);
                            }
                        }
                        self.active = self.tab_ui.normalize(&mut self.pages, selected);
                        self.activate(self.active, window, cx);
                    }
                    Cmd::OtherPane(copy) => return self.send_tab(i, copy, cx),
                    Cmd::NewWindow => return self.open_window(i, cx),
                    Cmd::MoveWindow => return self.transfer_window(i, true, cx),
                    Cmd::Existing(peer, moving) => {
                        return self.send_to_peer(i, peer, moving, window, cx);
                    }
                    Cmd::RemoteWindow(peer, moving) => {
                        return self.send_remote(i, peer, moving, None, cx);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        self.reveal_tab();
        cx.notify();
    }

    fn edit_group(
        &mut self,
        target: Unit,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (value, color) = match target {
            Unit::Tab(_) => (
                tr("新しいタブグループ").to_owned(),
                COLORS[self.tab_ui.groups.len() % COLORS.len()],
            ),
            Unit::Group(g) => {
                let Some(group) = self.tab_ui.groups.get(&g) else {
                    return;
                };
                (group.name.clone(), group.color)
            }
        };
        let name = cx.new(|cx| TextInput::named("グループ名", cx));
        name.update(cx, |field, cx| {
            field.set_text(value, cx);
            field.select_all(cx);
            window.focus(&field.focus_handle(cx), cx);
        });
        cx.subscribe_in(&name, window, |this, _, event, window, cx| match event {
            InputEvent::Submit => this.save_group(window, cx),
            InputEvent::Cancel => this.dismiss_tabs(window, cx),
            InputEvent::Changed => cx.notify(),
        })
        .detach();
        self.tab_ui.popup = Some((
            position,
            Popup::Edit(Editor {
                target,
                name,
                color,
            }),
        ));
        cx.notify();
    }

    fn save_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, Popup::Edit(editor))) = &self.tab_ui.popup else {
            return;
        };
        let name = editor.name.read(cx).text().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let color = editor.color;
        match editor.target {
            Unit::Tab(tab) => {
                let Some(id) = (1..=u64::MAX).find(|id| !self.tab_ui.groups.contains_key(id))
                else {
                    return;
                };
                self.tab_ui.groups.insert(
                    id,
                    Group {
                        name,
                        color,
                        expanded: true,
                    },
                );
                self.active = self
                    .tab_ui
                    .edit_order(&mut self.pages, self.active, |ui, pages| {
                        ui.assign(pages, tab, Some(id))
                    });
            }
            Unit::Group(g) => {
                if let Some(group) = self.tab_ui.groups.get_mut(&g) {
                    group.name = name;
                    group.color = color;
                }
            }
        }
        self.reveal_tab();
        self.dismiss_tabs(window, cx);
    }

    fn dismiss_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tab_ui.popup = None;
        self.focus_list(window, cx);
    }

    pub(super) fn tab_overlay(&self, p: Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (position, popup) = self.tab_ui.popup.as_ref()?;
        let mut menu = div()
            .id("tab-popup")
            .occlude()
            .on_mouse_down_out(cx.listener(|this, _, window, cx| {
                this.dismiss_tabs(window, cx);
                cx.stop_propagation();
            }))
            .flex()
            .flex_col()
            .bg(rgb(p.surface))
            .text_color(rgb(p.text))
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(8.))
            .shadow_md()
            .p(px(6.))
            .w(px(248.))
            .max_h(px(390.))
            .overflow_y_scroll();
        if let Popup::Edit(editor) = popup {
            let enabled = !editor.name.read(cx).text().trim().is_empty();
            let colors = COLORS.into_iter().enumerate().map(|(i, c)| {
                div()
                    .id(("tab-color", i))
                    .size(px(23.))
                    .rounded(px(12.))
                    .bg(rgb(color(c)))
                    .when(editor.color == c, |d| {
                        d.border_2().border_color(rgb(p.text))
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some((_, Popup::Edit(e))) = &mut this.tab_ui.popup {
                            e.color = c;
                            cx.notify();
                        }
                    }))
            });
            menu =
                menu.p(px(12.))
                    .gap(px(10.))
                    .child(tr("グループ名"))
                    .child(
                        div()
                            .h(px(30.))
                            .px(px(6.))
                            .border_1()
                            .border_color(rgb(p.accent))
                            .rounded(px(4.))
                            .child(editor.name.clone()),
                    )
                    .child(div().flex().justify_between().children(colors))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(
                                menu_item(0, p)
                                    .flex_1()
                                    .justify_center()
                                    .child(tr("キャンセル"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.dismiss_tabs(window, cx)
                                    })),
                            )
                            .child(
                                menu_item(1, p)
                                    .flex_1()
                                    .justify_center()
                                    .bg(rgb(p.select))
                                    .child(tr("保存"))
                                    .when(!enabled, |d| d.opacity(0.5))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.save_group(window, cx)
                                    })),
                            ),
                    );
        } else {
            if matches!(popup, Popup::Closed) {
                menu = menu.w(px(360.)).child(
                    div()
                        .p(px(7.))
                        .text_color(rgb(p.sub))
                        .child(tr("閉じたタブの履歴（Ctrl+Shift+T）")),
                );
            }
            for (i, (label, cmd)) in self.commands_for(popup, cx).into_iter().enumerate() {
                menu = menu.child(
                    menu_item(i, p)
                        .when_some(
                            match cmd {
                                Cmd::Assign(Some(g)) => self.tab_ui.groups.get(&g).map(|g| g.color),
                                _ => None,
                            },
                            |d, c| d.child(dot(c)),
                        )
                        .child(div().flex_1().truncate().child(label))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.tab_command(cmd, window, cx);
                        })),
                );
            }
        }
        Some(
            deferred(
                anchored()
                    .position(*position)
                    .snap_to_window_with_margin(px(8.))
                    .child(menu),
            )
            .priority(3)
            .into_any_element(),
        )
    }
}

fn menu_item(i: usize, p: Palette) -> Stateful<Div> {
    div()
        .id(("tab-menu-item", i))
        .flex_none()
        .h(px(29.))
        .px(px(7.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(4.))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(p.hover)))
}
fn dot(c: [u8; 3]) -> Div {
    div()
        .flex_none()
        .size(px(8.))
        .rounded(px(4.))
        .bg(rgb(color(c)))
}

#[derive(Clone)]
struct Drag {
    route: transfer::guide::Route,
    owner: EntityId,
    unit: Unit,
    label: String,
    palette: Palette,
}

impl Render for Drag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .rounded(px(5.))
            .shadow_md()
            .bg(rgb(self.palette.select))
            .text_color(rgb(self.palette.text))
            .text_size(px(13.))
            .py(px(5.))
            .px(px(12.))
            .max_w(px(220.))
            .truncate()
            .child(self.label.clone())
    }
}

fn icon_button(id: impl Into<gpui::ElementId>, code: &'static str, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(28.))
        .rounded(px(4.))
        .hover(move |s| s.bg(rgb(p.hover)))
        .child(glyph(code))
}

impl Explorer {
    pub(super) fn tab_history_controls(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let mut bar = div().flex().items_center().gap(px(2.));
        for (id, code, direction, label) in [
            ("tab-back", "\u{e72b}", Direction::Back, "前に選択したタブ"),
            (
                "tab-forward",
                "\u{e72a}",
                Direction::Forward,
                "次に選択したタブ",
            ),
        ] {
            let button = with_hint(icon_button(id, code, p), tr(label), p);
            bar = bar.child(if self.tab_ui.history.peek(direction).is_some() {
                button.on_click(cx.listener(move |this, _, window, cx| {
                    this.switch_history(direction, window, cx)
                }))
            } else {
                button.opacity(0.4)
            });
        }
        let button = with_hint(
            icon_button("closed-tabs", "\u{e81c}", p),
            tr("閉じたタブの履歴（Ctrl+Shift+T）"),
            p,
        );
        bar.child(if self.tab_ui.closed.is_empty() {
            button.opacity(0.4)
        } else {
            button.on_click(cx.listener(|this, _, window, cx| {
                this.tab_ui.popup = Some((window.mouse_position(), Popup::Closed));
                this.focus_list(window, cx);
                cx.stop_propagation();
            }))
        })
    }

    fn tab_drop(
        row: Stateful<Div>,
        target: Option<Unit>,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let owner = cx.entity_id();
        row.drag_over::<Drag>(move |s, drag, _, _| {
            if drag.owner == owner {
                s.bg(rgb(p.select))
            } else {
                s
            }
        })
        .on_drop(cx.listener(move |this, drag: &Drag, _, cx| {
            // 左右のペインでは同じ数値のタブ ID があり得る。
            if drag.owner == cx.entity_id() {
                this.active = this
                    .tab_ui
                    .edit_order(&mut this.pages, this.active, |ui, pages| {
                        ui.reorder(pages, drag.unit, target)
                    });
                this.reveal_tab();
                cx.notify();
            }
        }))
    }

    fn tab_row(
        &self,
        unit: Unit,
        label: String,
        active: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let id = match unit {
            Unit::Tab(id) => ("tab", id),
            Unit::Group(id) => ("tab-group", id),
        };
        let drag = Drag {
            route: Default::default(),
            owner: cx.entity_id(),
            unit,
            label,
            palette: p,
        };
        let pane = cx.weak_entity();
        let row = div()
            .id(id)
            .flex()
            .items_center()
            .flex_none()
            .rounded(px(5.))
            .gap(px(5.))
            .h(px(31.))
            .when(!self.vertical, |d| d.w(px(164.)))
            .px(px(3.))
            .when(active, |d| d.bg(rgb(p.select)))
            .when(!active, |d| d.hover(move |s| s.bg(rgb(p.hover))))
            .child(
                div()
                    .flex_none()
                    .w(px(3.))
                    .h(px(16.))
                    .rounded(px(2.))
                    .when(active, |d| d.bg(rgb(p.accent))),
            )
            .on_drag(drag, move |item, _, _, cx| {
                let view = cx.new(|_| item.clone());
                let _ = pane.update(cx, |this, _| {
                    this.tab_ui.tab_drag =
                        matches!(item.unit, Unit::Tab(_)).then(|| view.downgrade());
                });
                view
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    if matches!(unit, Unit::Tab(_)) {
                        this.tab_ui.remote_peers = crate::tab_transport::targets();
                    }
                    this.tab_ui.popup = Some((event.position, Popup::Menu(unit)));
                    this.focus_list(window, cx);
                    cx.stop_propagation();
                }),
            );
        Self::tab_drop(row, Some(unit), p, cx)
    }

    fn toggle_tab_lock(&mut self, i: usize, cx: &mut Context<Self>) {
        let tab = &mut self.pages[i].tab;
        tab.locked = !tab.locked;
        self.tab_ui.redirects.remove(&tab.id);
        self.normalize_pages();
        self.reveal_tab();
        cx.notify();
    }

    pub(super) fn tabs(&self, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut tabs = div()
            .id("tabs")
            .role(gpui::Role::TabList)
            .accessibility_id(if self.layout.secondary {
                "Tabs.Right"
            } else {
                "Tabs.Left"
            })
            .aria_label(tr("タブ"))
            .aria_orientation(if self.vertical {
                gpui::Orientation::Vertical
            } else {
                gpui::Orientation::Horizontal
            })
            .flex()
            .flex_none()
            .gap(px(3.))
            .bg(rgb(p.bar))
            .p(px(6.))
            .border_color(rgb(p.line))
            .track_scroll(&self.tab_ui.scroll)
            .on_drag_move(cx.listener(Self::preview_tab))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::release_tab))
            .when(self.vertical, |d| {
                d.flex_col()
                    .w(px(self.layout.tab_width))
                    .border_r_1()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .flex_none()
                            .h(px(31.))
                            .px(px(7.))
                            .pt(px(4.))
                            .text_color(rgb(p.sub))
                            .child(tr("タブ")),
                    )
            })
            .when(!self.vertical, |d| {
                d.h(px(44.)).border_b_1().overflow_x_scroll()
            });
        let mut last_group = None;
        for (i, page) in self.pages.iter().enumerate() {
            let tab = &page.tab;
            let group = tab.group.and_then(|id| self.tab_ui.groups.get(&id));
            let first = last_group != tab.group;
            last_group = tab.group;
            if let (Some(id), Some(group)) = (tab.group, group) {
                if first {
                    let active = !group.expanded && self.tab().group == Some(id);
                    let code = if group.expanded {
                        "\u{e70d}"
                    } else {
                        "\u{e76c}"
                    };
                    let mut header = self
                        .tab_row(Unit::Group(id), group.name.clone(), active, p, cx)
                        .role(gpui::Role::Button)
                        .accessibility_id(format!("TabGroup.{id}"))
                        .aria_label(group.name.clone())
                        .aria_expanded(group.expanded);
                    let change = move |this: &mut Self,
                                       window: &mut Window,
                                       cx: &mut Context<Self>,
                                       value: Option<bool>| {
                        if let Some(group) = this.tab_ui.groups.get_mut(&id) {
                            group.expanded = value.unwrap_or(!group.expanded);
                            this.focus_list(window, cx);
                            cx.notify();
                        }
                    };
                    for (request, expanded) in [
                        (gpui::AccessibleAction::Expand, true),
                        (gpui::AccessibleAction::Collapse, false),
                    ] {
                        header = Self::navigation_action(
                            header,
                            cx,
                            request,
                            move |this, window, cx| change(this, window, cx, Some(expanded)),
                        );
                    }
                    tabs = tabs.child(
                        Self::accessible_navigation(header, cx, move |this, w, cx| {
                            change(this, w, cx, None)
                        })
                        .child(glyph(code).text_size(px(10.)).text_color(rgb(p.sub)))
                        .child(dot(group.color))
                        .child(div().flex_1().truncate().child(group.name.clone()))
                        .on_click(
                            cx.listener(move |this, _, window, cx| change(this, window, cx, None)),
                        ),
                    );
                }
                if !group.expanded {
                    continue;
                }
            }
            let active = i == self.active;
            let id = tab.id;
            let tag_key = navigation::tag_key(tab.path());
            let text = tag_key
                .map(|key| self.library.borrow().tag_label(key).to_owned())
                .unwrap_or_else(|| tab_location(tab.path()));
            let icon_color = tag_key
                .map(|key| self.library.borrow().tag_color(key))
                .unwrap_or(if active { p.accent } else { p.sub });
            let code = match tab.history.special() {
                Some(navigation::Virtual::Tag) => "\u{e8ec}",
                Some(navigation::Virtual::RecycleBin) => "\u{e74d}",
                Some(navigation::Virtual::Server | navigation::Virtual::Network) => "\u{e774}",
                None if tab.history.is_home() => "\u{e80f}",
                None => "\u{e8b7}",
            };
            let button = if tab.locked {
                with_hint(
                    icon_button(("unlock", id), "\u{e72e}", p),
                    tr("タブのロックを解除"),
                    p,
                )
                .size(px(21.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(i) = index(&this.pages, id)
                        && this.pages[i].tab.locked
                    {
                        this.toggle_tab_lock(i, cx);
                    }
                }))
            } else {
                with_hint(
                    icon_button(("close", id), "\u{e711}", p),
                    tr("タブを閉じる"),
                    p,
                )
                .size(px(21.))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    if let Some(i) = index(&this.pages, id) {
                        this.close(i, window, cx);
                    }
                }))
            };
            let row = self
                .tab_row(Unit::Tab(id), text.clone(), active, p, cx)
                .role(gpui::Role::Tab)
                .accessibility_id(format!("Tab.{id}"))
                .aria_label(text.clone())
                .aria_selected(active)
                .when(tab.locked, |d| d.aria_description(tr("ロック中のタブ")))
                .when_some(group, |d, g| {
                    let d = d.border_color(rgb(color(g.color)));
                    if self.vertical {
                        d.ml(px(7.)).border_l_2()
                    } else {
                        d.border_b_2()
                    }
                })
                .child(glyph(code).text_size(px(13.)).text_color(rgb(icon_color)))
                .child(div().flex_1().truncate().child(text))
                .child(button)
                .on_mouse_down(
                    MouseButton::Middle,
                    cx.listener(move |this, _, window, cx| {
                        if let Some(i) = index(&this.pages, id) {
                            this.close(i, window, cx);
                        }
                        cx.stop_propagation();
                    }),
                )
                .on_click(
                    cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                        if let Some(i) = index(&this.pages, id) {
                            this.activate(i, window, cx);
                            if event.click_count() == 2 {
                                this.toggle_tab_lock(i, cx);
                            }
                        }
                    }),
                );
            let row = Self::accessible_navigation(row, cx, move |this, w, cx| {
                if let Some(i) = index(&this.pages, id) {
                    this.activate(i, w, cx);
                }
            });
            tabs = tabs.child(self.file_tab_target(row, tab, p, cx));
        }
        let add = div()
            .id("add")
            .role(gpui::Role::Button)
            .aria_label(tr("新しいタブ"))
            .flex()
            .items_center()
            .flex_none()
            .gap(px(8.))
            .h(px(31.))
            .px(px(9.))
            .cursor_pointer()
            .hover(move |s| s.bg(rgb(p.hover)))
            .rounded(px(5.))
            .text_color(rgb(p.accent))
            .child(glyph("\u{e710}"))
            .when(self.vertical, |d| d.child(tr("新しいタブ")))
            .on_click(cx.listener(|this, _, window, cx| this.add(PathBuf::new(), window, cx)));
        let add =
            Self::accessible_navigation(add, cx, |this, w, cx| this.add(PathBuf::new(), w, cx));
        tabs.child(Self::tab_drop(add, None, p, cx))
            .child(self.tab_ui.external_hover.watch_end())
            .when_some(self.tab_ui.guide, |tabs, (_, line)| {
                // 絶対座標で最後に重ね、タブの幅やスクロールの添字を変えない。
                tabs.child(
                    gpui::canvas(
                        |_, _, _| (),
                        move |_, _, window, _| {
                            window.paint_quad(gpui::fill(line, rgb(p.accent)).corner_radii(px(1.)));
                        },
                    )
                    .absolute()
                    .size_full(),
                )
            })
    }
}

// 仮想フォルダーの既定名だけを翻訳し、同名の実フォルダーやタグの名前は保持する。
pub(super) fn tab_location(path: &std::path::Path) -> String {
    if path.as_os_str().is_empty() {
        return tr("ホーム").into();
    }
    match navigation::virtual_place(path) {
        Some(navigation::Virtual::RecycleBin) => tr("ごみ箱").into(),
        Some(navigation::Virtual::Network) => tr("ネットワーク").into(),
        _ => navigation::location_name(path).into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Unit::{Group as Header, Tab};

    #[test]
    #[ignore = "GPUI 検証窓を単独で実行"]
    fn locked_tabs_repeat_and_edit_shortcuts_in_a_window() {
        use crate::gui::{
            profile::{Saved, Workspace},
            window_options,
            window_test::{desktop, key},
        };
        use std::time::{Duration, Instant};
        desktop(async |cx| {
            let dir = tempfile::tempdir().unwrap();
            let mut saved = Saved::new(dir.path().into());
            saved.pages[0].tab.locked = true;
            let win = cx
                .open_window(window_options(), move |w, cx| {
                    let shared = cx.new(|_| Workspace::default());
                    cx.new(|cx| Explorer::new(saved, Instant::now(), false, shared, w, cx))
                })
                .await
                .unwrap();
            win.update(cx, |root, w, cx| {
                w.activate_window();
                root.focus_list(w, cx);
            })
            .unwrap();
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            key(win, "ctrl-w", false, cx);
            win.update(cx, |root, w, cx| {
                let popup = Popup::Menu(Unit::Tab(root.tab().id));
                assert!(
                    !root
                        .commands_for(&popup, cx)
                        .iter()
                        .any(|(_, cmd)| matches!(cmd, Cmd::Close))
                );
                root.close(0, w, cx);
                assert!(root.tab().locked);
            })
            .unwrap();
            for _ in 0..2 {
                key(win, "ctrl-t", false, cx);
                key(win, "ctrl-t", true, cx);
            }
            assert_eq!(win.read_with(cx, |root, _| root.pages.len()).unwrap(), 3);
            for _ in 0..2 {
                key(win, "ctrl-w", false, cx);
                key(win, "ctrl-w", true, cx);
            }
            assert_eq!(
                win.read_with(cx, |root, _| root.tab_ui.closed.len())
                    .unwrap(),
                2
            );
            for name in ["ctrl-l", "ctrl-f"] {
                key(win, name, false, cx);
                cx.background_executor()
                    .timer(Duration::from_millis(70))
                    .await;
                win.update(cx, |root, w, cx| {
                    let field = if name == "ctrl-l" {
                        &root.address
                    } else {
                        &root.filter
                    };
                    assert!(field.read(cx).focus_handle(cx).is_focused(w));
                    field.update(cx, |f, cx| f.set_text("資料😀".into(), cx));
                })
                .unwrap();
                for shortcut in [
                    "ctrl-w",
                    "ctrl-shift-t",
                    "ctrl-t",
                    "ctrl-tab",
                    "ctrl-1",
                    "f5",
                ] {
                    key(win, shortcut, false, cx);
                }
                win.update(cx, |root, w, cx| {
                    assert_eq!(root.pages.len(), 1);
                    assert_eq!(root.tab_ui.closed.len(), 2);
                    let field = if name == "ctrl-l" {
                        &root.address
                    } else {
                        &root.filter
                    };
                    assert_eq!(field.read(cx).text(), "資料😀");
                    assert!(field.read(cx).focus_handle(cx).is_focused(w));
                    root.focus_list(w, cx);
                })
                .unwrap();
            }
            key(win, "ctrl-shift-t", false, cx);
            key(win, "ctrl-shift-t", true, cx);
            win.update(cx, |root, w, cx| {
                assert_eq!(root.pages.len(), 2);
                root.close(0, w, cx);
                assert_eq!(root.pages.len(), 2);
                root.toggle_tab_lock(0, cx);
                root.close(0, w, cx);
                assert_eq!(root.pages.len(), 1);
                w.remove_window();
            })
            .unwrap();
        });
    }

    #[test]
    fn translated_menu_preserves_user_names_and_localizes_virtual_locations() {
        use std::path::Path;
        for language in crate::language::Language::all().skip(1) {
            language.with_active(|| {
                for key in ["反対側のペインへ複製", "拡大", "縮小", "この一覧を絞り込む"]
                {
                    assert_ne!(tr(key), key);
                }
                assert_eq!(tab_location(Path::new("")), tr("ホーム"));
                assert_eq!(tab_location(Path::new(navigation::BIN)), tr("ごみ箱"));
                assert_eq!(
                    tab_location(Path::new(navigation::NETWORK)),
                    tr("ネットワーク")
                );
                assert_eq!(tab_location(Path::new(r"C:\ホーム")), "ホーム");
                assert_eq!(tab_location(Path::new("tag:ごみ箱")), "ごみ箱");
                assert!(fill("「{0}」に追加", "重要{0}😀").contains("重要{0}😀"));
            });
        }
    }

    #[test]
    fn clipped_tab_cannot_switch_from_another_pane_or_the_header() {
        let point = |x, y| gpui::point(px(x), px(y));
        let rect = |x, y| gpui::Bounds::new(point(x, y), gpui::size(px(160.), px(32.)));
        let strip = rect(20., 60.);
        let tab = rect(180., 60.);
        assert!(!visible_tab_hit(
            strip,
            tab,
            point(0., 0.),
            point(210., 70.)
        ));
        assert!(visible_tab_hit(
            strip,
            tab,
            point(-100., 0.),
            point(100., 70.)
        ));
        assert!(!visible_tab_hit(
            strip,
            tab,
            point(-100., 0.),
            point(210., 70.)
        ));
        assert!(!visible_tab_hit(
            strip,
            strip,
            point(0., -20.),
            point(60., 55.)
        ));
        assert!(visible_tab_hit(
            strip,
            strip,
            point(0., -20.),
            point(60., 65.)
        ));
    }

    fn setup() -> (Vec<Page>, TabUi) {
        let mut tabs = TabUi::new(2);
        let mut pages: Vec<_> = (1..=5).map(|i| Page::new(i, PathBuf::new())).collect();
        tabs.groups.insert(
            10,
            Group {
                name: "仕事".into(),
                color: COLORS[0],
                expanded: true,
            },
        );
        pages[1].tab.group = Some(10);
        pages[2].tab.group = Some(10);
        (pages, tabs)
    }

    #[test]
    fn moving_active_tab_and_changing_group_preserve_its_identity() {
        let (mut pages, mut tabs) = setup();
        let selected = tabs.edit_order(&mut pages, 0, |ui, p| ui.reorder(p, Tab(1), None));
        assert_eq!(pages[selected].tab.id, 1);
        assert_eq!(selected, 4);
        let selected = tabs.edit_order(&mut pages, selected, |ui, p| ui.assign(p, 1, Some(10)));
        assert_eq!(pages[selected].tab.id, 1);
        assert_eq!(pages[selected].tab.group, Some(10));
    }

    #[test]
    fn locks_and_collapse_keep_the_selected_id_and_order() {
        let (mut pages, mut tabs) = setup();
        pages[2].tab.locked = true;
        pages[4].tab.locked = true;
        let selected = tabs.normalize(&mut pages, 2);
        assert_eq!(pages[selected].tab.id, 2);
        assert_eq!(
            tabs.items(&pages),
            [Tab(5), Tab(1), Header(10), Tab(3), Tab(2), Tab(4)]
        );
        tabs.groups.get_mut(&10).unwrap().expanded = false;
        assert_eq!(tabs.items(&pages), [Tab(5), Tab(1), Header(10), Tab(4)]);
        assert_eq!(pages[selected].tab.id, 2);
    }

    #[test]
    fn restored_locked_tag_keeps_its_selection_if_promoted() {
        let mut saved = super::super::profile::Saved::load(
            &serde_json::json!({
                "TabPaths":[null, r"C:\資料", "tag:品質"],
                "TabLocks":[false, false, true],
                "SelectedTabIndex":2
            }),
            "",
        )
        .unwrap();
        let id = saved.pages[saved.active].tab.id;
        let active = TabUi::new(id).normalize(&mut saved.pages, id);
        assert_eq!(active, 0);
        assert_eq!(saved.pages[active].tab.path().to_str(), Some("tag:品質"));
    }

    #[test]
    fn drag_moves_entire_group_and_tab_assignment_keeps_group_contiguous() {
        let (mut pages, mut tabs) = setup();
        tabs.reorder(&mut pages, Header(10), Some(Tab(5)));
        assert_eq!(
            tabs.items(&pages),
            [Tab(1), Tab(4), Tab(5), Header(10), Tab(2), Tab(3)]
        );
        tabs.reorder(&mut pages, Tab(1), Some(Header(10)));
        assert_eq!(
            tabs.items(&pages),
            [Tab(4), Tab(5), Header(10), Tab(2), Tab(3), Tab(1)]
        );
        tabs.assign(&mut pages, 3, None);
        assert_eq!(
            tabs.items(&pages),
            [Tab(4), Tab(5), Header(10), Tab(2), Tab(1), Tab(3)]
        );
        tabs.reorder(&mut pages, Tab(2), Some(Tab(4)));
        assert_eq!(
            tabs.items(&pages),
            [Tab(2), Tab(4), Tab(5), Header(10), Tab(1), Tab(3)]
        );
    }

    #[test]
    fn closed_group_metadata_survives_until_last_member_leaves_history() {
        let (mut pages, mut tabs) = setup();
        pages[1].tab.locked = true;
        tabs.history.select(3);
        tabs.remember(pages.remove(2), 2, 2);
        assert!(tabs.history.peek(Direction::Forward).is_none());
        tabs.remember(pages.remove(1), 1, 1);
        tabs.normalize(&mut pages, 1);
        assert!(tabs.groups.contains_key(&10));
        assert!(tabs.closed[0].page.tab.locked);
        assert_eq!(tabs.closed[0].index, 1);
        let closed = tabs.closed.remove(0);
        pages.insert(closed.index, closed.page);
        let selected = tabs.normalize(&mut pages, 2);
        assert_eq!(pages[selected].tab.group, Some(10));
        tabs.remember(pages.remove(selected), selected, 1);
        for i in 6..=25 {
            tabs.remember(Page::new(i, PathBuf::new()), 0, 1);
        }
        tabs.normalize(&mut pages, 1);
        assert_eq!(tabs.closed.len(), 20);
        assert!(tabs.groups.is_empty());
    }
}
