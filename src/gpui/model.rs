//! タブごとの表示状態。ディスクへのアクセスと一覧の並べ替えは Job::run 内で行う。
mod pending_paste;
mod tab_selection;
mod tag_order;
#[path = "watch.rs"]
pub(crate) mod watch;
use crate::sections::{self, By, Section};
use fast_explorer::{
    entries::{self, Column, Entry, Method, Sort},
    navigation::{Direction, Generation, History},
};
pub(super) use pending_paste::PendingPaste;
use std::{
    collections::{BTreeSet, HashSet},
    io,
    ops::Range,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};
pub(super) use tab_selection::SelectionOffer;

#[derive(Clone)]
pub enum Action {
    Visit(PathBuf),
    Reveal(PathBuf),
    Back,
    BackToParent(PathBuf),
    Forward,
    Up,
    Refresh,
    Sort(Column),
    UpdateOrder,
    Group(By),
    Fold(String),
    Filter(String),
    Scope(Scope),
    ClearFilter,
    ToggleHidden,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Scope {
    #[default]
    All,
    Files,
    Folders,
}

// 表示順とファイル本体は別々に保持する。フィルター変更時には Arc だけを複製する。
#[derive(Clone, Default)]
struct Listing {
    entries: Arc<Vec<Entry>>,
    sorted: Arc<Vec<usize>>,
    visible: Arc<Vec<usize>>,
    sections: Arc<Vec<Section>>,
    // グループ表示中のみ作る逆引き。1 件ずつ選択を登録せず、グループ全体を選べる。
    positions: Arc<Vec<usize>>,
    by: By,
    folded: Arc<BTreeSet<String>>,
    downloads: Option<bool>,
    tag_stamp: tag_order::Stamp,
    sort: Sort,
    files_first: bool,
    show_hidden: bool,
    filter: String,
    scope: Scope,
}

// 選択は表示行番号ではなく Entry の添字で保持する。全選択時は除外した項目だけを記録する。
#[derive(Clone, Default, PartialEq)]
struct Selection {
    all: bool,
    group: Option<Arc<GroupRange>>,
    group_count: usize,
    exceptions: HashSet<usize>,
}

#[derive(PartialEq)]
struct GroupRange {
    positions: Arc<Vec<usize>>,
    rows: Range<usize>,
}

impl Selection {
    fn contains(&self, index: usize) -> bool {
        let base = self.all
            || self.group.as_ref().is_some_and(|group| {
                group
                    .positions
                    .get(index)
                    .is_some_and(|row| group.rows.contains(row))
            });
        base ^ self.exceptions.contains(&index)
    }

    fn toggle(&mut self, index: usize) {
        if self.group.is_some() {
            if self.contains(index) {
                self.group_count -= 1;
            } else {
                self.group_count += 1;
            }
        }
        if !self.exceptions.remove(&index) {
            self.exceptions.insert(index);
        }
    }
}

struct PendingLoad {
    cancelled: Arc<AtomicBool>,
    accepts_paste: bool,
    select_first: bool,
}

pub struct Tab {
    pub id: u64,
    pub group: Option<u64>,
    pub locked: bool,
    pub history: History,
    pub sort: Sort,
    pub filter: String,
    pub scope: Scope,
    pub show_hidden: bool,
    pub by: Option<By>,
    pub details: bool,
    folded: Arc<BTreeSet<String>>,
    pub loading: bool,
    pub error: Option<String>,
    pub enumerate_ms: f64,
    pub sort_ms: f64,
    pub raw_count: usize,
    pub cursor: Option<usize>,
    pub(super) row_focus: bool,
    pub(super) header: Option<super::grouping::HeaderFocus>,
    anchor: Option<usize>,
    selection: Arc<Selection>,
    listing: Option<Listing>,
    generation: Generation,
    pending: Option<PendingLoad>,
}

impl Tab {
    pub fn new(id: u64, path: PathBuf) -> Self {
        let mut history = History::default();
        history.visit(path);
        Self {
            id,
            group: None,
            locked: false,
            history,
            sort: Sort::default(),
            filter: String::new(),
            scope: Scope::All,
            show_hidden: false,
            by: None,
            details: true,
            folded: Default::default(),
            loading: false,
            error: None,
            enumerate_ms: 0.,
            sort_ms: 0.,
            raw_count: 0,
            cursor: None,
            row_focus: false,
            header: None,
            anchor: None,
            selection: Arc::default(),
            listing: None,
            generation: Generation::default(),
            pending: None,
        }
    }

    pub(super) fn folded_sections(&self) -> &BTreeSet<String> {
        &self.folded
    }

    pub(super) fn restore_folded_sections(&mut self, folded: BTreeSet<String>) {
        self.folded = Arc::new(folded);
    }

    // 新しいタブの履歴・選択は独立させ、確定済みの一覧だけ Arc で共有する。
    // 実行中のワーカーは元の Entity に結果を返すので、転送先では新しく読み込む。
    pub(super) fn duplicate(&self, id: u64) -> Self {
        let mut copy = Self::new(id, PathBuf::new());
        copy.history = self.history.clone();
        copy.locked = self.locked;
        copy.group = self.group;
        copy.sort = self.sort;
        copy.filter = self.filter.clone();
        copy.scope = self.scope;
        copy.show_hidden = self.show_hidden;
        copy.by = self.by;
        copy.details = self.details;
        copy.folded = self.folded.clone();
        if !self.loading && self.error.is_none() {
            copy.listing = self.listing.clone();
            copy.cursor = self.cursor;
            copy.row_focus = self.row_focus;
            copy.anchor = self.anchor;
            copy.selection = self.selection.clone();
            copy.enumerate_ms = self.enumerate_ms;
            copy.sort_ms = self.sort_ms;
            copy.raw_count = self.raw_count;
        }
        copy
    }

    /// アドレス入力の列挙が失敗しても、元のタブの履歴・選択・処理中の読み込みを残す。
    pub(super) fn prepare_address(
        &self,
        action: Action,
        next_id: u64,
        cancel: Arc<AtomicBool>,
    ) -> Option<(Self, Job)> {
        let mut draft = if let Some(path) = self.locked_target(&action) {
            let mut tab = Self::new(next_id, path);
            tab.group = self.group;
            tab
        } else {
            let mut tab = self.duplicate(self.id);
            // 同じタブ ID で旧フォルダーの遅延応答を受け取らないよう世代も引き継ぐ。
            tab.generation = self.generation;
            tab
        };
        let mut job = draft.request(action)?;
        draft.pending.as_mut()?.cancelled = cancel.clone();
        job.cancelled = cancel;
        Some((draft, job))
    }

    pub(super) fn matches_copy(&self, copy: &Self) -> bool {
        !self.loading
            && !copy.loading
            && self.error.is_none()
            && copy.error.is_none()
            && self.history == copy.history
            && self.locked == copy.locked
            && self.group == copy.group
            && self.sort == copy.sort
            && self.filter == copy.filter
            && self.scope == copy.scope
            && self.show_hidden == copy.show_hidden
            && self.by == copy.by
            && self.details == copy.details
            && self.folded == copy.folded
            && self.cursor == copy.cursor
            && self.row_focus == copy.row_focus
            && self.anchor == copy.anchor
            && self.selection == copy.selection
            && self.listing_id() == copy.listing_id()
    }

    pub fn path(&self) -> &Path {
        self.history.location().unwrap_or(Path::new(""))
    }

    /// ロック中は履歴の位置を変えず、移動する先だけを別のタブに渡す。
    pub fn locked_target(&self, action: &Action) -> Option<PathBuf> {
        if !self.locked {
            return None;
        }
        let target = match action {
            Action::Visit(path) | Action::BackToParent(path) => path.clone(),
            Action::Reveal(path) => path.parent()?.to_owned(),
            Action::Back => self.history.back()?.to_owned(),
            Action::Forward => self.history.forward()?.to_owned(),
            Action::Up => self.history.parent()?,
            _ => return None,
        };
        // タグのキー中では「/」と「\」を同一視しない。
        let different = if fast_explorer::navigation::tag_key(&target).is_some() {
            target.as_os_str() != self.path().as_os_str()
        } else {
            target != self.path()
        };
        different.then_some(target)
    }

    pub fn needs_load(&self) -> bool {
        self.listing.is_none()
            && self.error.is_none()
            && !self.loading
            && self.history.current().is_some()
    }

    /// 閉じたタブには履歴と表示条件だけを残し、全ファイルのキャッシュを解放する。
    pub fn suspend(&mut self) {
        self.cancel();
        self.generation.advance();
        self.listing = None;
        self.loading = false;
        self.raw_count = 0;
        self.error = None;
        self.clear_selection();
    }

    pub fn len(&self) -> usize {
        self.listing.as_ref().map_or(0, |l| l.visible.len())
    }

    pub fn filtered(&self) -> bool {
        self.scope != Scope::All || !self.filter.trim().is_empty()
    }

    pub fn grouped_by(&self) -> By {
        self.by
            .unwrap_or_else(|| self.listing.as_ref().map_or(By::None, |l| l.by))
    }

    pub fn sections(&self) -> &[Section] {
        // アイコン表示へ切り替えた直後は、整列ジョブが古い一覧を差し替えるまで見出しを隠す。
        self.listing
            .as_ref()
            .filter(|_| self.details)
            .map_or(&[], |l| l.sections.as_slice())
    }

    pub fn lines(&self) -> usize {
        self.len() + self.sections().len()
    }

    pub fn before(&self, line: usize) -> usize {
        sections::before(self.sections(), line, self.len())
    }

    pub fn line(&self, row: usize) -> usize {
        sections::line(self.sections(), row)
    }

    pub fn select_section(&mut self, index: usize) {
        let Some(list) = &self.listing else { return };
        let Some(group) = self.sections().get(index).filter(|s| !s.folded) else {
            return;
        };
        let rows = group.start..group.start + group.count;
        self.row_focus = false;
        self.header = None;
        self.cursor = Some(rows.start);
        self.anchor = self.cursor;
        self.selection = Arc::new(Selection {
            group_count: rows.len(),
            group: Some(Arc::new(GroupRange {
                positions: list.positions.clone(),
                rows,
            })),
            ..Default::default()
        });
    }

    pub(super) fn listing_generation(&self) -> Generation {
        self.generation
    }

    /// 並べ替えや絞り込みで元の一覧を共有している間は同じ識別子を返す。
    pub fn listing_id(&self) -> usize {
        self.listing
            .as_ref()
            .map_or(0, |l| Arc::as_ptr(&l.entries) as usize)
    }

    pub(super) fn visible_snapshot(&self) -> (Arc<Vec<Entry>>, Arc<Vec<usize>>) {
        self.listing
            .as_ref()
            .map(|l| (l.entries.clone(), l.visible.clone()))
            .unwrap_or_default()
    }

    pub fn entry(&self, row: usize) -> Option<&Entry> {
        let list = self.listing.as_ref()?;
        list.entries.get(*list.visible.get(row)?)
    }

    fn cancel(&mut self) {
        if let Some(old) = self.pending.take() {
            old.cancelled.store(true, Ordering::Relaxed);
        }
    }

    // 履歴なしで開いたタブでも、親に移動して「進む」で元の場所へ戻れるようにする。
    pub fn backspace(&self) -> Option<Action> {
        if self.history.back().is_some() {
            Some(Action::Back)
        } else if self.history.location().is_some() && !self.history.is_home() {
            Some(Action::BackToParent(
                self.history.parent().unwrap_or_default(),
            ))
        } else {
            None
        }
    }

    pub fn mouse_back(&self, use_history: bool) -> Action {
        if use_history
            || (self.history.back().is_some()
                && self.history.back() == self.history.current().and_then(Path::parent))
        {
            Action::Back
        } else {
            Action::Up
        }
    }

    pub fn needs_order_update(
        &self,
        source: &super::profile::Library,
        explorer_order: bool,
    ) -> bool {
        !self.loading
            && self.listing.as_ref().is_some_and(|list| {
                list.files_first != (explorer_order && self.sort.descending)
                    || (self.sort.column == Column::Tags && !list.tag_stamp.matches(source))
            })
    }

    pub fn request(&mut self, action: Action) -> Option<Job> {
        self.start(action, false)
    }

    // F5、Ctrl+R、ツールバーなどの手動更新では、読み込み中も一覧を残す。
    // 貼り付け直後やタブ転送には別の選択ルールがあるので、通常の request と分ける。
    pub(super) fn request_view(&mut self, action: Action) -> Option<Job> {
        let keep = matches!(action, Action::Refresh) && self.listing.is_some();
        self.start(action, keep)
    }

    fn start(&mut self, action: Action, keep: bool) -> Option<Job> {
        if !matches!(&action, Action::Fold(label) if self.header_focused(label)) {
            self.header = None;
        }
        let reload = !matches!(
            action,
            Action::Sort(_)
                | Action::UpdateOrder
                | Action::Filter(_)
                | Action::Scope(_)
                | Action::ClearFilter
                | Action::ToggleHidden
                | Action::Group(_)
                | Action::Fold(_)
        );
        // 表示条件だけの変更や、指定ファイルを選択するための移動には貼り付けを予約しない。
        let accepts_paste = reload && !matches!(action, Action::Reveal(_));
        let moving = reload && !matches!(action, Action::Refresh);
        let previous_path = matches!(
            action,
            Action::Back | Action::BackToParent(_) | Action::Forward | Action::Up
        )
        .then(|| self.path().to_owned());
        let mut reveal = None;
        match action {
            Action::Visit(path) => self.history.visit(path),
            Action::Reveal(path) => {
                reveal = path.file_name().map(|n| n.to_owned());
                self.history.visit(path.parent()?.to_owned());
                // 明示したファイルを、以前のフォルダーの条件で隠さない。
                self.scope = Scope::All;
                self.filter.clear();
            }
            Action::Up => self.history.visit(self.history.parent()?),
            Action::BackToParent(path) => self.history.back_to_parent(path),
            Action::Back if self.history.back().is_some() => self.history.step(Direction::Back),
            Action::Forward if self.history.forward().is_some() => {
                self.history.step(Direction::Forward)
            }
            Action::Back | Action::Forward => return None,
            Action::Refresh => {}
            Action::Group(by) => {
                self.by = Some(by);
                self.folded = Default::default();
            }
            Action::Fold(label) => {
                let folded = Arc::make_mut(&mut self.folded);
                if !folded.remove(&label) {
                    folded.insert(label);
                }
            }
            Action::Sort(column) => {
                self.sort = Sort {
                    column,
                    descending: self.sort.column == column && !self.sort.descending,
                };
            }
            Action::UpdateOrder => {}
            Action::Filter(query) => {
                if self.filter == query {
                    return None;
                }
                self.filter = query;
            }
            Action::Scope(scope) => {
                if self.scope == scope || self.history.current().is_none() {
                    return None;
                }
                self.scope = scope;
            }
            Action::ClearFilter => {
                if self.scope == Scope::All && self.filter.is_empty() {
                    return None;
                }
                self.scope = Scope::All;
                self.filter.clear();
            }
            Action::ToggleHidden => self.show_hidden = !self.show_hidden,
        }
        if moving {
            self.by = None;
            self.folded = Default::default();
        }
        if let Some(previous_path) = previous_path
            && previous_path.parent() == Some(self.path())
        {
            reveal = previous_path.file_name().map(|n| n.to_owned());
        }
        self.cancel();
        let ticket = self.generation.advance();
        self.error = None;
        let previous = if reload && !keep {
            self.clear_selection();
            self.raw_count = 0;
            self.enumerate_ms = 0.;
            self.sort_ms = 0.;
            self.listing.take()
        } else {
            self.listing.clone()
        };
        // ホーム、ごみ箱、ネットワーク、共有の一覧には専用画面がある。
        // 仮想パスを通常の列挙やファイル操作に渡さない。
        self.loading = self.history.current().is_some();
        if !self.loading {
            self.scope = Scope::All;
            return None;
        }
        let before_selection = previous
            .as_ref()
            .filter(|list| {
                keep || !reload
                    && (list.filter != self.filter || list.scope != self.scope)
                    && (self.cursor.is_some() || self.selection_count() > 0)
            })
            .map(|_| watch::Version::capture(self));
        let cancelled = Arc::new(AtomicBool::new(false));
        self.pending = Some(PendingLoad {
            cancelled: cancelled.clone(),
            accepts_paste,
            select_first: false,
        });
        Some(Job {
            reveal,
            id: self.id,
            ticket,
            cancelled,
            path: self.path().to_owned(),
            previous,
            reload,
            sort: self.sort,
            files_first: false,
            tags: Default::default(),
            tags_changed: false,
            show_hidden: self.show_hidden,
            by: if self.details {
                self.by
            } else {
                Some(By::None)
            },
            folded: self.folded.clone(),
            filter: self.filter.clone(),
            scope: self.scope,
            before_selection,
        })
    }

    pub fn apply(&mut self, outcome: Outcome) -> bool {
        // Win32 の呼び出し中に移動した場合も、到着の遅れた結果を適用しない。
        if outcome.id != self.id || !self.loading || !self.generation.accepts(outcome.ticket) {
            return false;
        }
        let select_first = self.pending.take().is_some_and(|p| p.select_first);
        self.loading = false;
        let header = self.header.take();
        match outcome.result {
            Ok(list) => {
                if let Some(old) = &self.listing
                    && Arc::ptr_eq(&old.entries, &list.entries)
                    && old.show_hidden == list.show_hidden
                    && old.filter == list.filter
                    && old.scope == list.scope
                    && old.by == list.by
                    && Arc::ptr_eq(&old.folded, &list.folded)
                {
                    // 並べ替えの前後でカーソルと範囲選択の起点を同じ項目に合わせる。
                    let remap = |row: usize| {
                        let index = old.visible.get(row)?;
                        if list.positions.is_empty() {
                            list.visible.iter().position(|i| i == index)
                        } else {
                            list.positions
                                .get(*index)
                                .copied()
                                .filter(|&i| i < list.visible.len())
                        }
                    };
                    self.cursor = self.cursor.and_then(remap);
                    self.anchor = self.anchor.and_then(remap);
                } else if let Some((before, restored)) = outcome.restored
                    && before.matches(self)
                {
                    restored.apply(self);
                } else {
                    self.clear_selection();
                }
                self.raw_count = list.entries.len();
                self.enumerate_ms = outcome.enumerate_ms;
                self.sort_ms = outcome.sort_ms;
                self.folded = list.folded.clone();
                self.listing = Some(list);
                if select_first {
                    self.submit_filter();
                } else if let Some(i) = outcome.reveal {
                    self.select(i, false, false);
                } else if let Some(header) = header {
                    self.restore_header(header);
                }
            }
            Err(error) => self.error = Some(error.to_string()),
        }
        true
    }

    pub fn selected(&self, row: usize) -> bool {
        self.listing
            .as_ref()
            .and_then(|list| list.visible.get(row))
            .is_some_and(|&i| self.selection.contains(i))
    }

    pub(super) fn submit_filter(&mut self) {
        if let Some(load) = &mut self.pending {
            load.select_first = true;
        } else if self.len() > 0 {
            self.select(0, false, false);
        }
    }

    pub(super) fn first_pending(&self) -> bool {
        self.pending.as_ref().is_some_and(|p| p.select_first)
    }

    fn cancel_first(&mut self) {
        if let Some(load) = &mut self.pending {
            load.select_first = false;
        }
    }

    pub(super) fn deselect(&mut self) {
        self.cancel_first();
        self.selection = Arc::default();
        self.anchor = self.cursor;
        self.header = None;
        self.row_focus = false;
    }

    // Ctrl+矢印では現在行だけが動く。開く・名前変更などは必ず選択中の項目を使う。
    pub(super) fn selected_row(&self) -> Option<usize> {
        if self.selection_count() == 0 {
            return None;
        }
        self.cursor
            .filter(|&i| self.selected(i))
            .or_else(|| (0..self.len()).find(|&i| self.selected(i)))
    }

    /// 非同期の操作には表示順の添字と共有参照だけを渡し、ファイル情報の複製を避ける。
    pub(super) fn selection_snapshot(&self) -> (Arc<Vec<Entry>>, Vec<usize>) {
        let Some(list) = self.listing.as_ref() else {
            return Default::default();
        };
        let indices = list
            .visible
            .iter()
            .enumerate()
            .filter_map(|(row, &index)| self.selected(row).then_some(index))
            .collect();
        (list.entries.clone(), indices)
    }

    pub fn selection_count(&self) -> usize {
        let n = self.selection.exceptions.len();
        if self.selection.group.is_some() {
            self.selection.group_count
        } else if self.selection.all {
            self.len().saturating_sub(n)
        } else {
            n
        }
    }

    pub fn clear_selection(&mut self) {
        self.cancel_first();
        self.row_focus = false;
        self.header = None;
        self.cursor = None;
        self.anchor = None;
        self.selection = Arc::default();
    }

    pub fn select_all(&mut self) {
        self.cancel_first();
        self.row_focus = false;
        self.header = None;
        if self.len() > 0 {
            self.selection = Arc::new(Selection {
                all: true,
                ..Default::default()
            });
            self.anchor = Some(*self.cursor.get_or_insert(0));
        }
    }

    pub fn select(&mut self, row: usize, ctrl: bool, shift: bool) {
        self.cancel_first();
        let Some(list) = &self.listing else { return };
        let Some(&index) = list.visible.get(row) else {
            return;
        };
        self.row_focus = false;
        self.header = None;
        if !ctrl {
            self.selection = Arc::default();
        }
        let selected = Arc::make_mut(&mut self.selection);
        if shift && let Some(anchor) = self.anchor {
            let range = &list.visible[anchor.min(row)..=anchor.max(row)];
            if range.len() == list.visible.len() {
                *selected = Selection {
                    all: true,
                    ..Default::default()
                };
            } else if selected.group.is_some() {
                for &index in range {
                    if !selected.contains(index) {
                        selected.toggle(index);
                    }
                }
            } else if selected.all {
                for index in range {
                    selected.exceptions.remove(index);
                }
            } else {
                selected.exceptions.extend(range);
            }
        } else {
            self.anchor = Some(row);
            selected.toggle(index);
        }
        self.cursor = Some(row);
    }
}

impl Drop for Tab {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub struct Job {
    tags: tag_order::Tags,
    tags_changed: bool,
    reveal: Option<std::ffi::OsString>,
    id: u64,
    ticket: u64,
    cancelled: Arc<AtomicBool>,
    path: PathBuf,
    previous: Option<Listing>,
    reload: bool,
    sort: Sort,
    files_first: bool,
    by: Option<By>,
    folded: Arc<BTreeSet<String>>,
    show_hidden: bool,
    filter: String,
    scope: Scope,
    before_selection: Option<watch::Version>,
}

pub struct Outcome {
    restored: Option<(watch::Version, watch::Restored)>,
    pub scroll_selection: bool,
    pub reveal: Option<usize>,
    pub id: u64,
    ticket: u64,
    result: io::Result<Listing>,
    enumerate_ms: f64,
    sort_ms: f64,
}

impl Job {
    pub fn with_folder_order(mut self, explorer_order: bool) -> Self {
        self.files_first = explorer_order && self.sort.descending;
        self
    }

    pub fn with_tags(mut self, source: &super::profile::Library) -> Self {
        if self.sort.column == Column::Tags {
            self.tags_changed = self
                .previous
                .as_ref()
                .is_none_or(|list| !list.tag_stamp.matches(source));
            self.tags = tag_order::Tags::capture(source);
        }
        self
    }

    pub fn failure(&self) -> Outcome {
        Outcome {
            restored: None,
            scroll_selection: false,
            reveal: None,
            id: self.id,
            ticket: self.ticket,
            result: Err(io::Error::other("一覧の読み込み処理が中断されました")),
            enumerate_ms: 0.,
            sort_ms: 0.,
        }
    }

    pub fn run(self) -> Outcome {
        let mut enumerate_ms = 0.;
        let mut sort_ms = 0.;
        let cancelled = || self.cancelled.load(Ordering::Relaxed);
        let before = self
            .before_selection
            .and_then(|version| Some((version, self.previous.clone()?)));
        let result = (|| {
            // 移動前の大量の Entry は、可能な限りワーカー側で解放する。
            let previous = self.previous.filter(|_| !self.reload);
            let can_reuse = previous.as_ref().is_some_and(|list| {
                !self.tags_changed
                    && list.sort.column == self.sort.column
                    && list.show_hidden == self.show_hidden
            });
            let mut list = if let Some(list) = previous {
                list
            } else {
                let start = Instant::now();
                let entries = entries::enumerate(&self.path, Method::Basic, cancelled)?;
                enumerate_ms = start.elapsed().as_secs_f64() * 1000.;
                Listing {
                    entries: Arc::new(entries),
                    ..Listing::default()
                }
            };
            if cancelled() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let start = Instant::now();
            if !can_reuse {
                let mut order = if self.sort.column == Column::Tags {
                    list.tag_stamp = self.tags.stamp();
                    self.tags
                        .sort(&list.entries, &self.path, self.sort, cancelled)
                } else {
                    list.tag_stamp = Default::default();
                    entries::sort_indices(&list.entries, self.sort)
                };
                if !self.show_hidden {
                    order.retain(|&i| !list.entries[i].hidden);
                }
                list.sorted = Arc::new(order);
            } else if list.sort != self.sort {
                list.sorted = Arc::new(entries::reverse_sections(&list.entries, &list.sorted));
            }
            // 通常版と同じく、整列済みのフォルダーとファイルの区間だけを入れ替える。
            // フィルターだけ変えた場合は添字配列も共有し、列挙や名前の比較を繰り返さない。
            if let (Some(&first), Some(&last)) = (list.sorted.first(), list.sorted.last()) {
                let dirs_first = list.entries[first].directory;
                if dirs_first == self.files_first
                    && dirs_first != list.entries[last].directory
                    && !cancelled()
                {
                    let boundary = list
                        .sorted
                        .partition_point(|&i| list.entries[i].directory == dirs_first);
                    Arc::make_mut(&mut list.sorted).rotate_left(boundary);
                }
            }
            sort_ms = start.elapsed().as_secs_f64() * 1000.;
            list.sort = self.sort;
            list.files_first = self.files_first;
            list.show_hidden = self.show_hidden;
            list.filter = self.filter;
            list.scope = self.scope;
            list.visible =
                entries::filter_indices(&list.entries, &list.sorted, &list.filter, cancelled);
            if self.scope != Scope::All && !cancelled() {
                let folders = self.scope == Scope::Folders;
                Arc::make_mut(&mut list.visible).retain(|&i| list.entries[i].directory == folders);
            }
            if cancelled() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            // 絞り込みの一文字ごとに Windows の既知のフォルダーを引き直さない。
            let downloads = matches!(self.by, None | Some(By::Date))
                && *list
                    .downloads
                    .get_or_insert_with(|| fast_explorer::shell::is_downloads(&self.path));
            list.by = self
                .by
                .unwrap_or(if downloads { By::Date } else { By::None });
            list.folded = self.folded;
            if list.by != By::None {
                let reveal = self.reveal.as_ref().and_then(|name| {
                    list.visible
                        .iter()
                        .copied()
                        .find(|&i| list.entries[i].name.eq_ignore_ascii_case(name))
                });
                let mut folded = list.folded.as_ref().clone();
                list.sections = Arc::new(sections::arrange(
                    &list.entries,
                    &mut list.visible,
                    list.by,
                    downloads,
                    &mut folded,
                    reveal,
                    cancelled,
                ));
                if cancelled() {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                if folded.len() != list.folded.len() {
                    list.folded = Arc::new(folded);
                }
                let mut positions = vec![usize::MAX; list.entries.len()];
                for (row, &index) in list.visible.iter().enumerate() {
                    positions[index] = row;
                }
                list.positions = Arc::new(positions);
            } else {
                list.sections = Default::default();
                list.positions = Default::default();
            }
            Ok(list)
        })();
        // 10万件の一覧でもUIスレッドで全件を走査しない。
        let reveal = self.reveal.and_then(|name| {
            let list = result.as_ref().ok()?;
            list.visible
                .iter()
                .position(|&i| list.entries[i].name.eq_ignore_ascii_case(&name))
        });
        let restored = before.and_then(|(version, old)| {
            let list = result.as_ref().ok()?;
            let restored = if self.reload {
                watch::Restored::build(&old, &version, list, &self.cancelled)?
            } else {
                version.filter(&old.visible, list, &self.cancelled)?
            };
            Some((version, restored))
        });
        Outcome {
            restored,
            scroll_selection: false,
            reveal,
            id: self.id,
            ticket: self.ticket,
            result,
            enumerate_ms,
            sort_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(tab: &mut Tab, action: Action) {
        let result = tab.request(action).unwrap().run();
        assert!(tab.apply(result));
        assert!(tab.error.is_none(), "{:?}", tab.error);
    }

    #[test]
    fn manual_refresh_matches_identity_and_respects_later_input() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        for name in ["B.txt", "D.txt", "F.txt"] {
            std::fs::write(dir.path().join(name), b"")?;
        }
        let mut tab = Tab::new(1, dir.path().into());
        run(&mut tab, Action::Refresh);
        tab.select(0, false, false);
        tab.select(1, true, false);
        std::fs::write(dir.path().join("A.txt"), b"")?;
        let pending = tab.request_view(Action::Refresh).unwrap();
        assert_eq!((tab.len(), tab.selection_count()), (3, 2));
        assert!(tab.apply(pending.run()));
        assert_eq!((tab.cursor, tab.anchor), (Some(2), Some(2)));
        assert!(tab.selected(1) && tab.selected(2) && !tab.selected(0));
        tab.select(3, false, true);
        assert!(tab.selected(2) && tab.selected(3) && !tab.selected(1));

        let pending = tab.request_view(Action::Refresh).unwrap();
        tab.deselect();
        let result = pending.run();
        let reselect = tab.reselect(&result).unwrap();
        assert!(tab.apply(reselect(result)));
        assert_eq!(tab.selection_count(), 0);
        assert_eq!((tab.cursor, tab.anchor), (Some(3), Some(3)));

        let pending = tab.request_view(Action::Refresh).unwrap();
        std::fs::write(dir.path().join("C.txt"), b"")?;
        tab.select_all();
        let result = pending.run();
        let reselect = tab.reselect(&result).unwrap();
        assert!(tab.apply(reselect(result)));
        assert_eq!(tab.selection_count(), 4);
        assert!(!tab.selected(2));
        // 作成時刻だけ違う同名ファイルを模擬する。実ファイルには触れない。
        let list = tab.listing.as_mut().unwrap();
        let i = list.visible[0];
        Arc::get_mut(&mut list.entries).unwrap()[i].created ^= 1;
        let refresh = tab.request_view(Action::Refresh).unwrap();
        assert!(tab.apply(refresh.run()));
        assert!(!tab.selected(0) && !tab.selected(2));
        assert_eq!(tab.selection_count(), 3);
        Ok(())
    }

    #[test]
    fn filter_enter_selects_only_first_match_before_or_after_completion() {
        let mut tab = sample();
        tab.select_all();
        let job = tab.request_view(Action::Filter("file".into())).unwrap();
        tab.submit_filter();
        assert!(tab.first_pending());
        assert!(tab.apply(job.run()));
        assert_eq!(
            (tab.cursor, tab.anchor, tab.selection_count()),
            (Some(0), Some(0), 1)
        );
        tab.select_all();
        tab.submit_filter();
        assert_eq!((tab.selected_row(), tab.selection_count()), (Some(0), 1));
        let job = tab.request_view(Action::Filter("missing".into())).unwrap();
        tab.submit_filter();
        assert!(tab.apply(job.run()));
        assert_eq!((tab.cursor, tab.selection_count()), (None, 0));
        let job = tab.request_view(Action::ClearFilter).unwrap();
        tab.submit_filter();
        tab.deselect();
        assert!(tab.apply(job.run()));
        assert_eq!(tab.selection_count(), 0);
    }

    #[test]
    fn newer_navigation_supersedes_old_jobs_and_keeps_history_per_tab() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let sub = root.path().join("資料😀");
        std::fs::create_dir(&sub)?;
        let mut first = Tab::new(1, root.path().into());
        let mut second = Tab::new(2, sub.clone());
        let outdated = first.request(Action::Refresh).unwrap().run();
        let cancelled = first.request(Action::Refresh).unwrap();
        let current = first.request(Action::Visit(sub.clone())).unwrap();
        let other = second.request(Action::Refresh).unwrap();
        assert!(!second.apply(outdated));
        assert!(second.apply(other.run()));
        let stale = cancelled.run();
        assert_eq!(
            stale.result.as_ref().err().unwrap().kind(),
            io::ErrorKind::Interrupted
        );
        assert!(!first.apply(stale));
        assert!(first.loading);
        assert!(first.apply(current.run()));
        assert_eq!(first.len(), 0);
        run(&mut first, Action::Back);
        assert_eq!(first.raw_count, 1);
        assert_eq!(first.path(), root.path());
        assert_eq!(first.entry(0).unwrap().name, "資料😀");
        assert!(first.selected(0));
        run(&mut first, Action::Reveal(sub.clone()));
        assert!(first.selected(0));
        assert_eq!(second.path(), sub);
        assert!(second.history.back().is_none());
        run(&mut first, Action::Forward);
        run(&mut first, Action::Up);
        assert_eq!(first.path(), root.path());
        assert!(first.request(Action::Visit(PathBuf::new())).is_none());
        assert!(first.history.is_home() && !first.loading);
        assert_eq!(first.len(), 0);
        Ok(())
    }

    #[test]
    fn backspace_preserves_forward_and_mouse_parent_respects_history() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path().join("日本語😀");
        let sibling = root.path().join("別の場所");
        std::fs::create_dir(&dir)?;
        std::fs::create_dir(&sibling)?;
        let mut tab = Tab::new(1, dir.clone());
        let up = tab.backspace().unwrap();
        tab.locked = true;
        assert_eq!(tab.locked_target(&up).as_deref(), Some(root.path()));
        tab.locked = false;
        run(&mut tab, up);
        assert_eq!(tab.path(), root.path());
        run(&mut tab, Action::Forward);
        assert_eq!(tab.path(), dir);
        assert!(matches!(tab.mouse_back(false), Action::Back));
        run(&mut tab, Action::Visit(sibling));
        assert!(matches!(tab.mouse_back(true), Action::Back));
        assert!(matches!(tab.mouse_back(false), Action::Up));
        let back = tab.backspace().unwrap();
        run(&mut tab, back);
        assert_eq!(tab.path(), dir);
        assert!(Tab::new(2, PathBuf::new()).backspace().is_none());
        Ok(())
    }

    #[test]
    fn missing_folder_does_not_show_rows_from_previous_location() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        std::fs::write(root.path().join("example.txt"), b"")?;
        let mut tab = Tab::new(1, root.path().into());
        run(&mut tab, Action::Refresh);
        tab.select_all();
        let job = tab
            .request(Action::Visit(root.path().join("missing")))
            .unwrap();
        assert!(tab.apply(job.run()));
        assert!(tab.error.is_some() && !tab.loading);
        assert_eq!((tab.len(), tab.selection_count()), (0, 0));
        run(&mut tab, Action::Back);
        assert_eq!(tab.len(), 1);
        let pending = tab.request(Action::Refresh).unwrap();
        drop(tab);
        assert!(pending.cancelled.load(Ordering::Relaxed));
        Ok(())
    }

    // 隠し属性・フォルダー属性は合成データで確認し、実ファイルの属性は変更しない。
    pub(super) fn sample() -> Tab {
        let mut tab = Tab::new(1, PathBuf::from(r"C:\sample"));
        tab.listing = Some(Listing {
            entries: Arc::new(vec![
                Entry::new("file10".into(), 0, 10, 0),
                Entry::new("file2".into(), 0, 200, 0),
                Entry::new("folder".into(), 0x10, 0, 0),
                Entry::new("hidden".into(), 0x02, 5, 0),
                Entry::new("file1".into(), 0, 1, 0),
            ]),
            ..Listing::default()
        });
        run(&mut tab, Action::ToggleHidden);
        assert_eq!(tab.len(), 5);
        run(&mut tab, Action::ToggleHidden);
        tab
    }

    #[test]
    fn explorer_order_reuses_rows_and_keeps_selection_in_each_pane() {
        let lib = crate::gui::profile::Library::default();
        let mut tab = sample();
        let order = |tab: &mut Tab, action, explorer_order| {
            let outcome = tab
                .request(action)
                .unwrap()
                .with_folder_order(explorer_order)
                .run();
            assert!(tab.apply(outcome));
            assert!(!tab.needs_order_update(&lib, explorer_order));
        };
        assert!(!tab.needs_order_update(&lib, true));
        tab.select(0, false, false);
        order(&mut tab, Action::Sort(Column::Name), true);
        assert!(tab.selected(3));
        assert_eq!((tab.cursor, tab.anchor), (Some(3), Some(3)));
        let descending = tab.listing.clone().unwrap();
        assert_eq!(descending.visible.as_ref(), &[0, 1, 4, 2]);
        let mut copy = tab.duplicate(7);
        assert!(copy.needs_order_update(&lib, false));
        order(&mut copy, Action::UpdateOrder, false);
        assert_eq!(copy.cursor, Some(0));
        assert_eq!(copy.entry(0).unwrap().name, "folder");
        assert_eq!(tab.entry(0).unwrap().name, "file10");
        assert!(Arc::ptr_eq(
            &descending.entries,
            &copy.listing.as_ref().unwrap().entries
        ));
        order(&mut tab, Action::Filter("file?".into()), true);
        assert!(Arc::ptr_eq(
            &descending.sorted,
            &tab.listing.as_ref().unwrap().sorted
        ));
        order(&mut tab, Action::Filter(String::new()), true);
        order(&mut tab, Action::Sort(Column::Name), true);
        assert_eq!(
            tab.listing.as_ref().unwrap().visible.as_ref(),
            &[2, 4, 1, 0]
        );
        order(&mut tab, Action::Sort(Column::Size), true);
        order(&mut tab, Action::Sort(Column::Size), true);
        assert_eq!(
            tab.listing.as_ref().unwrap().visible.as_ref(),
            &[1, 0, 4, 2]
        );
        order(&mut tab, Action::ToggleHidden, true);
        assert_eq!(
            tab.listing.as_ref().unwrap().visible.as_ref(),
            &[1, 0, 3, 4, 2]
        );
    }

    #[test]
    fn duplicate_keeps_history_and_selection_without_sharing_pending_jobs() {
        let mut original = sample();
        original.history.visit(r"C:\次".into());
        original.history.step(Direction::Back);
        original.select_all();
        original.select(0, true, false);
        let mut copy = original.duplicate(28);
        assert!(original.matches_copy(&copy));
        assert_eq!(copy.id, 28);
        assert_eq!(copy.history.forward(), Some(Path::new(r"C:\次")));
        copy.select(0, true, false);
        assert!(!original.matches_copy(&copy));
        assert!(!original.selected(0));
        copy.history.step(Direction::Forward);
        assert_ne!(original.path(), copy.path());
        let job = original.request(Action::Refresh).unwrap();
        let duplicate = original.duplicate(29);
        assert!(duplicate.needs_load());
        assert!(!original.matches_copy(&duplicate));
        drop(duplicate);
        assert!(!job.cancelled.load(Ordering::Relaxed));
    }

    #[test]
    fn grouping_indexes_visible_rows_and_leaves_headers_after_folding_everything() {
        let mut tab = sample();
        let id = tab.listing_id();
        run(&mut tab, Action::ToggleHidden);
        run(&mut tab, Action::Group(By::Name));
        assert_eq!(tab.listing_id(), id);
        assert_eq!((tab.lines(), tab.len()), (7, 5));
        assert_eq!(tab.sections()[0].label, "F");
        assert_eq!(tab.sections()[0].count, 4);
        for row in 0..tab.len() {
            let line = tab.line(row);
            assert!(sections::section(tab.sections(), line).is_none());
            assert_eq!(tab.before(line), row);
        }
        run(&mut tab, Action::Fold("F".into()));
        assert_eq!(tab.line(0), 2);
        assert_eq!(tab.before(1), 0);
        assert_eq!(tab.entry(0).unwrap().name, "hidden");
        run(&mut tab, Action::Fold("H".into()));
        assert_eq!((tab.lines(), tab.len()), (2, 0));
        assert_eq!(tab.before(2), 0);
        tab.select_section(1);
        assert_eq!(tab.selection_count(), 0);
        run(&mut tab, Action::Fold("F".into()));
        assert_eq!((tab.lines(), tab.len()), (6, 4));
        run(&mut tab, Action::Group(By::None));
        assert_eq!((tab.lines(), tab.len()), (5, 5));
        assert!(tab.listing.as_ref().unwrap().positions.is_empty());
    }

    #[test]
    fn section_keys_can_select_one_group_even_when_all_groups_are_closed() {
        let mut tab = sample();
        run(&mut tab, Action::ToggleHidden);
        run(&mut tab, Action::Group(By::Name));
        assert!(tab.move_header("enter").is_none());
        tab.select(4, false, false);
        let (row, fold) = tab.move_header("left").unwrap();
        assert_eq!(row, 5);
        run(&mut tab, fold.unwrap());
        assert!(tab.header_focused("H"));
        assert!(tab.move_header("left").unwrap().1.is_none());
        assert_eq!(tab.move_header("up").unwrap().0, 0);
        let fold = tab.move_header("left").unwrap().1.unwrap();
        run(&mut tab, fold);
        assert_eq!(tab.len(), 0);
        assert_eq!(tab.move_header("down").unwrap().0, 1);
        let open = tab.move_header("enter").unwrap().1.unwrap();
        run(&mut tab, open);
        assert_eq!(tab.selection_count(), 1);
        assert_eq!(
            tab.entry(tab.selected_row().unwrap()).unwrap().name,
            "hidden"
        );
        assert!(tab.header_focused("H"));
        tab.move_header("up");
        let open = tab.move_header("right").unwrap().1.unwrap();
        run(&mut tab, open);
        assert_eq!(tab.selection_count(), 0);
        assert!(tab.move_header("enter").unwrap().1.is_none());
        assert_eq!(tab.selection_count(), 4);
        tab.focus_row(1, false);
        assert!(tab.header.is_none());
    }

    #[test]
    fn canceled_open_does_not_select_files_after_filter_or_escape() {
        let mut tab = sample();
        run(&mut tab, Action::Group(By::Name));
        run(&mut tab, Action::Fold("F".into()));
        tab.move_header("up");
        let action = tab.move_header("enter").unwrap().1.unwrap();
        let stale = tab.request(action).unwrap();
        assert!(tab.move_header("down").is_none());
        run(&mut tab, Action::Filter("file".into()));
        assert!(!tab.apply(stale.run()));
        assert!(tab.header.is_none() && tab.selection_count() == 0);
        run(&mut tab, Action::Fold("F".into()));
        tab.move_header("up");
        let action = tab.move_header("enter").unwrap().1.unwrap();
        let current = tab.request(action).unwrap();
        tab.clear_selection();
        assert!(tab.apply(current.run()));
        assert!(tab.header.is_none() && tab.selection_count() == 0);
    }

    #[test]
    fn group_selection_is_stable_under_sort_and_respects_ctrl_and_shift() {
        let mut tab = sample();
        run(&mut tab, Action::Group(By::Kind));
        assert_eq!(tab.sections().len(), 2);
        tab.select_section(1);
        assert_eq!(tab.selection_count(), 3);
        assert!(tab.selection.exceptions.is_empty());
        assert!(!tab.selected(0));
        tab.select(0, true, false);
        tab.select(2, true, false);
        assert_eq!(tab.selection_count(), 3);
        assert_eq!(tab.selection_snapshot().1, [2, 4, 0]);
        run(&mut tab, Action::Sort(Column::Name));
        assert_eq!(tab.selection_snapshot().1, [2, 0, 4]);
        tab.select(3, true, true);
        assert_eq!(tab.selection_count(), 4);
        assert!(tab.selected(2));
        run(&mut tab, Action::Filter("file2".into()));
        assert_eq!((tab.lines(), tab.selection_count()), (2, 1));
        assert_eq!(
            tab.entry(tab.selected_row().unwrap()).unwrap().name,
            "file2"
        );
        run(&mut tab, Action::Group(By::Date));
        assert_eq!(tab.sections().len(), 1);
        tab.select_all();
        assert_eq!(tab.selection_count(), 1);
    }

    #[test]
    fn failed_initial_worker_does_not_prevent_retry_or_override_a_newer_job() {
        let mut tab = sample();
        let first = tab.request(Action::Group(By::Name)).unwrap();
        let newer = tab.request(Action::Group(By::Kind)).unwrap();
        assert!(!tab.apply(first.failure()));
        assert!(tab.apply(newer.failure()));
        assert!(tab.error.is_some() && !tab.loading);
        run(&mut tab, Action::Group(By::Name));
        assert_eq!(tab.lines(), 5);
    }

    #[test]
    fn virtual_folders_never_start_ordinary_directory_jobs() {
        use fast_explorer::navigation::{BIN, NETWORK, Virtual};
        let mut tab = sample();
        for (path, expected) in [
            ("tag:品質", Virtual::Tag),
            (BIN, Virtual::RecycleBin),
            (NETWORK, Virtual::Network),
            (r"\\example", Virtual::Server),
        ] {
            assert!(tab.request(Action::Visit(path.into())).is_none());
            assert_eq!(tab.history.special(), Some(expected));
            assert!(!tab.needs_load() && !tab.loading);
            assert_eq!(tab.len(), 0);
            assert!(tab.request(Action::Refresh).is_none());
            assert!(tab.request(Action::Filter("*.txt".into())).is_none());
        }
        assert!(tab.request(Action::Up).is_none());
        assert_eq!(tab.history.special(), Some(Virtual::Network));
        // 共有の配下だけは通常フォルダーのジョブを作る。実際の通信は行わない。
        let share = tab
            .request(Action::Visit(r"\\example\share".into()))
            .unwrap();
        assert!(tab.request(Action::Back).is_none());
        assert!(share.cancelled.load(Ordering::Relaxed));
        assert_eq!(tab.history.special(), Some(Virtual::Network));
    }

    #[test]
    fn locked_navigation_keeps_source_and_suspended_tab_rejects_pending_jobs() {
        let mut tab = sample();
        tab.history.visit(PathBuf::from(r"C:\sample\子"));
        tab.locked = true;
        for action in [Action::Back, Action::Up] {
            assert_eq!(
                tab.locked_target(&action),
                Some(PathBuf::from(r"C:\sample"))
            );
        }
        assert_eq!(tab.path(), Path::new(r"C:\sample\子"));
        assert_eq!(
            tab.locked_target(&Action::Visit(PathBuf::new())),
            Some(PathBuf::new())
        );
        assert_eq!(tab.locked_target(&Action::Refresh), None);
        assert_eq!(tab.locked_target(&Action::Sort(Column::Name)), None);
        let job = tab.request(Action::Filter("file".into())).unwrap();
        tab.suspend();
        assert!(job.cancelled.load(Ordering::Relaxed));
        assert!(!tab.apply(job.run()));
        assert_eq!(tab.len(), 0);
        assert!(tab.needs_load());
        assert!(tab.locked);
        assert_eq!(tab.filter, "file");
        assert_eq!(tab.history.back(), Some(Path::new(r"C:\sample")));
    }

    #[test]
    fn selection_snapshot_preserves_display_order_across_filters() {
        let mut tab = sample();
        tab.select_all();
        tab.select(2, true, false);
        let (entries, indices) = tab.selection_snapshot();
        assert_eq!(indices, [2, 4, 0]);
        run(&mut tab, Action::Filter("file2".into()));
        assert_eq!(tab.selection_count(), 0);
        assert_eq!(entries[indices[1]].name, "file1");
    }

    #[test]
    fn tags_follow_labels_reassignment_and_cached_rows_in_both_directions() {
        use crate::gui::profile::Library;
        let mut tab = sample();
        let mut library = Library::default();
        let sort = |tab: &mut Tab, action, lib: &Library| {
            let result = tab.request(action).unwrap().with_tags(lib).run();
            assert!(tab.apply(result));
            assert!(!tab.needs_order_update(lib, false));
        };
        sort(&mut tab, Action::Sort(Column::Tags), &library);
        let listing = tab.listing_id();
        tab.select(2, false, false);
        library
            .tags
            .insert("key2".into(), Arc::new(vec![tab.path().join("file2")]));
        library
            .tags
            .insert("key1".into(), Arc::new(vec![tab.path().join("file1")]));
        library.tag_labels.insert("key1".into(), "Zulu".into());
        library.tag_labels.insert("key2".into(), "Alpha".into());
        assert!(tab.needs_order_update(&library, false));
        sort(&mut tab, Action::UpdateOrder, &library);
        assert_eq!(tab.entry(1).unwrap().name, "file10");
        assert_eq!(tab.entry(3).unwrap().name, "file1");
        sort(&mut tab, Action::Sort(Column::Tags), &library);
        assert_eq!(tab.entry(0).unwrap().name, "folder");
        assert_eq!(tab.entry(1).unwrap().name, "file1");
        assert!(tab.selected(2));
        library.tag_labels.insert("key1".into(), "AAA".into());
        assert!(tab.needs_order_update(&library, false));
        sort(&mut tab, Action::UpdateOrder, &library);
        assert_eq!(tab.cursor, Some(1));
        assert!(tab.selected(1));
        Arc::make_mut(library.tags.get_mut("key2").unwrap()).clear();
        assert!(tab.needs_order_update(&library, false));
        sort(&mut tab, Action::UpdateOrder, &library);
        assert_eq!(tab.entry(1).unwrap().name, "file1");
        assert_eq!(listing, tab.listing_id());
    }

    #[test]
    fn scope_combines_with_wildcards_and_preserves_only_visible_selection() {
        let mut tab = sample();
        let id = tab.listing_id();
        let sorted = tab.listing.as_ref().unwrap().sorted.clone();
        run(&mut tab, Action::Scope(Scope::Files));
        assert!(tab.filtered());
        assert_eq!(tab.len(), 3);
        tab.select_all();
        run(&mut tab, Action::Filter("file?".into()));
        assert_eq!(tab.selection_count(), 2);
        let mut copy = tab.duplicate(9);
        run(&mut copy, Action::Scope(Scope::Folders));
        assert_eq!(copy.len(), 0);
        assert_eq!(tab.scope, Scope::Files);
        run(&mut tab, Action::ClearFilter);
        assert!(!tab.filtered());
        assert_eq!(tab.len(), 4);
        assert_eq!(tab.selection_count(), 2);
        assert!(tab.selected(1) && tab.selected(2));
        assert!(!tab.selected(0) && !tab.selected(3));
        assert_eq!(tab.cursor, Some(1));
        assert_eq!(tab.listing_id(), id);
        assert!(Arc::ptr_eq(&sorted, &tab.listing.as_ref().unwrap().sorted));
        run(&mut tab, Action::Scope(Scope::Folders));
        assert_eq!(tab.len(), 1);
        assert!(tab.entry(0).unwrap().directory);
        assert_eq!(tab.selection_count(), 0);
    }

    #[test]
    fn rapid_filters_and_escape_do_not_reselect_canceled_rows() {
        let mut tab = sample();
        tab.select(1, false, false);
        let first = tab.request(Action::Scope(Scope::Folders)).unwrap();
        let next = tab.request(Action::Scope(Scope::Files)).unwrap();
        assert!(!tab.apply(first.run()));
        tab.clear_selection();
        assert!(tab.apply(next.run()));
        assert_eq!(tab.len(), 3);
        assert_eq!(tab.selection_count(), 0);
        tab.select_all();
        let next = tab.request(Action::Filter("file2".into())).unwrap();
        tab.select(1, true, false);
        assert!(tab.apply(next.run()));
        assert_eq!(tab.selection_count(), 0);
    }

    #[test]
    fn scope_follows_folder_navigation_but_cannot_hide_a_requested_file() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let sub = root.path().join("資料");
        std::fs::create_dir(&sub)?;
        let file = sub.join("新着.txt");
        std::fs::write(&file, "")?;
        let mut tab = Tab::new(1, root.path().into());
        run(&mut tab, Action::Scope(Scope::Folders));
        assert_eq!(tab.len(), 1);
        run(&mut tab, Action::Visit(sub));
        assert_eq!(tab.scope, Scope::Folders);
        assert_eq!(tab.len(), 0);
        run(&mut tab, Action::Filter("*.png".into()));
        run(&mut tab, Action::Reveal(file));
        assert!(!tab.filtered());
        assert_eq!(tab.selected_row(), Some(0));
        assert!(tab.request(Action::Visit("tag:品質".into())).is_none());
        assert!(tab.request(Action::Scope(Scope::Files)).is_none());
        assert!(!tab.filtered());
        Ok(())
    }

    #[test]
    fn natural_order_reverse_and_filter_share_the_original_entries() {
        let mut tab = sample();
        assert_eq!((tab.raw_count, tab.len()), (5, 4));
        assert_eq!(tab.entry(0).unwrap().name, "folder");
        assert_eq!(tab.entry(2).unwrap().name, "file2");
        tab.select(1, false, false);
        run(&mut tab, Action::Sort(Column::Name));
        assert_eq!(tab.entry(0).unwrap().name, "folder");
        assert_eq!(tab.entry(1).unwrap().name, "file10");
        assert!(tab.selected(3) && tab.cursor == Some(3));
        let original = tab.listing.clone().unwrap();
        run(&mut tab, Action::Filter("FILE?".into()));
        let filtered = tab.listing.as_ref().unwrap();
        assert!(Arc::ptr_eq(&filtered.entries, &original.entries));
        assert!(Arc::ptr_eq(&filtered.sorted, &original.sorted));
        assert_eq!((tab.len(), tab.selection_count()), (2, 1));
        assert_eq!((tab.cursor, tab.anchor), (Some(1), Some(1)));
        assert_eq!(tab.entry(0).unwrap().name, "file2");
        run(&mut tab, Action::Filter(String::new()));
        run(&mut tab, Action::Sort(Column::Size));
        assert_eq!(tab.entry(3).unwrap().name, "file2");
    }

    #[test]
    fn large_tab_shares_indices_and_selects_all_without_a_per_row_set() {
        // 実ファイルを大量に作らず、表示モデルの 10 万行を検証する。
        let mut tab = Tab::new(1, PathBuf::from(r"C:\sample"));
        let entries = (1..=100_000)
            .rev()
            .map(|i| Entry::new(format!("file{i}.txt").into(), 0, i, 0))
            .collect::<Vec<_>>();
        tab.listing = Some(Listing {
            entries: Arc::new(entries),
            ..Listing::default()
        });
        run(&mut tab, Action::ToggleHidden);
        let source = tab.listing.clone().unwrap();
        assert!(Arc::ptr_eq(&source.sorted, &source.visible));
        assert_eq!(tab.entry(99_999).unwrap().name, "file100000.txt");
        tab.select_all();
        tab.select(99_999, true, false);
        assert_eq!(tab.selection_count(), 99_999);
        assert_eq!(tab.selection.exceptions.len(), 1);
        run(&mut tab, Action::Filter("file100000".into()));
        assert_eq!((tab.len(), tab.selection_count()), (1, 0));
        assert!(Arc::ptr_eq(
            &source.sorted,
            &tab.listing.as_ref().unwrap().sorted
        ));
    }

    #[test]
    fn ctrl_move_keeps_selection_and_shift_anchor_until_space_toggles_the_row() {
        let mut tab = sample();
        tab.focus_row(2, false);
        assert_eq!(tab.selected_row(), None);
        tab.select(0, false, false);
        tab.select(2, true, false);
        tab.focus_row(1, false);
        assert_eq!(tab.anchor, Some(2));
        assert!(tab.row_focus && tab.selected(0) && tab.selected(2));
        assert_eq!(tab.selected_row(), Some(0));
        tab.select(3, false, true);
        assert!(!tab.row_focus && tab.selected(2) && tab.selected(3));
        assert_eq!(tab.selection_count(), 2);
        tab.focus_row(1, true);
        assert_eq!(tab.selection_count(), 3);
        assert_eq!(tab.selected_row(), Some(1));
        tab.focus_row(1, true);
        assert_eq!(tab.selection_count(), 2);
        assert_eq!(tab.selected_row(), Some(2));
        tab.clear_selection();
        assert!(!tab.row_focus && tab.cursor.is_none());
    }

    #[test]
    fn keyboard_focus_is_local_and_ignores_pending_lists_and_invalid_rows() {
        let mut tab = sample();
        tab.select_all();
        tab.focus_row(1, true);
        let mut copy = tab.duplicate(2);
        copy.focus_row(1, true);
        assert!(copy.selected(1) && !tab.selected(1));
        tab.focus_row(12, false);
        assert_eq!(tab.cursor, Some(1));
        let job = tab.request(Action::Filter("file2".into())).unwrap();
        tab.focus_row(2, true);
        assert_eq!(tab.cursor, Some(1));
        assert!(tab.apply(job.run()));
        // 現在行の file1 は対象外。もともと選択されていた file2 は残る。
        assert_eq!((tab.cursor, tab.anchor), (Some(0), Some(0)));
        assert_eq!(tab.selected_row(), Some(0));
        assert_eq!(tab.entry(0).unwrap().name, "file2");
    }

    #[test]
    fn range_selection_extends_from_anchor_and_select_all_uses_exceptions() {
        let mut tab = sample();
        tab.select(1, false, false);
        tab.select(3, false, true);
        assert_eq!(tab.selection_count(), 3);
        tab.select(0, false, true);
        assert_eq!(tab.selection_count(), 2);
        assert!(tab.selected(0) && tab.selected(1));
        tab.select(3, true, false);
        assert_eq!(tab.selection_count(), 3);
        tab.select_all();
        assert!(tab.selection.exceptions.is_empty());
        tab.select(2, true, false);
        assert!(!tab.selected(2));
        assert_eq!(tab.selection_count(), 3);
        tab.select(0, true, true);
        assert_eq!(tab.selection_count(), 4);
        tab.select(usize::MAX, false, true);
        assert_eq!(tab.selection_count(), 4);
    }
}
