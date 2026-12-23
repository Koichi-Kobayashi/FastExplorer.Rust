//! タブ、選択、履歴など、画面に表示する状態を管理する。
//!
//! 操作や読み込み結果は `Message` として届く。`update` で状態を更新し、
//! `view.rs` がその状態から画面を組み立てる。

use crate::{
    context_menu::{self, HistoryCommand, RowCommand},
    keyboard::Key,
    view,
};
use fast_explorer::{
    entries::{self, Column, Entry, Method, Sort},
    icons::{self, IconBatch, IconKey},
    navigation::{Direction, Generation, History},
    shell::{self, NewItem, Operation, Place},
};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    ffi::{OsStr, OsString},
    io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::POINT, UI::Input::KeyboardAndMouse::GetDoubleClickTime};
use windows_reactor::{
    Component, ComponentContext, ComponentTask, ElementRef, EncodedImage, LocalSender, TextBox,
    View, ViewContext, VirtualSource, WindowSize,
};

// 実測で1万件の列挙時間の中央値が最も短く、10万件でも遅い回の時間を抑えられた方式。
const ENUMERATION: Method = Method::Large;

thread_local! {
    static EDITING: Cell<bool> = const { Cell::new(false) };
}

pub fn handles_key(key: Key) -> bool {
    // 編集中は確定・取消だけをアプリ側で処理し、Ctrl+Aなどのキーは入力欄に渡す。
    if EDITING.get() {
        return matches!(key, Key::Escape | Key::Enter);
    }
    !matches!(key, Key::Escape | Key::Enter)
}

#[derive(Clone, Copy)]
pub enum Action {
    Open,
    Copy,
    CopyPath,
    Cut,
    Paste,
    Rename,
    Create(NewItem),
    Recycle,
}

#[derive(Clone)]
enum Destination {
    Visit(PathBuf),
    Step(Direction),
    Refresh,
    Reveal(ItemChange),
}

#[derive(Clone)]
pub enum ItemChange {
    Created(OsString),
    Renamed(OsString),
}

type OperationResult = Result<Option<ItemChange>, String>;

/// 画面の操作や、バックグラウンド処理から返ってきた結果。
#[derive(Clone)]
pub enum Message {
    Start,
    Places(Arc<(Vec<Place>, Vec<Place>)>),
    Navigate(PathBuf),
    Home,
    History(Direction),
    Up,
    Refresh,
    AddTab,
    ClosedTabMenu,
    ActivateNewTab(u64),
    CloseTab(u64),
    Switch(Option<usize>),
    Loaded(u64, u64, Arc<io::Result<Loaded>>),
    Sorted(u64, u64, Option<Arc<ListOrder>>),
    Filter,
    ClearFilter,
    Scheme(windows_reactor::ColorScheme),
    Sort(Column),
    Row(u64, u64, usize, bool, bool, Instant),
    BlankMenu(u64, u64, POINT),
    BlankListClick(u64, u64, (f64, f64), Instant),
    TreeExpand(PathBuf, bool),
    TreeLoaded(PathBuf, Arc<io::Result<Vec<OsString>>>),
    Pane(bool),
    WindowSize(WindowSize),
    Keyboard(Key),
    EditAddress,
    AddressAncestor(u64, PathBuf),
    EditText(String),
    FilterText(u64, String),
    Submit,
    Cancel,
    Action(Action),
    RowMenu(u64, u64, usize, POINT),
    OperationDone(u64, Generation, bool, Arc<OperationResult>),
    DropFiles(Vec<PathBuf>),
    LoadIcons,
    Icons(Arc<IconBatch>),
}

// 並べ替え結果と絞り込み結果を一緒に差し替え、異なる世代の混在を防ぐ。
#[derive(Default)]
pub struct ListOrder {
    sorted: Arc<Vec<usize>>,
    pub visible: Arc<Vec<usize>>,
    sort: Sort,
    filter: String,
}

impl ListOrder {
    fn new(
        entries: &[Entry],
        sorted: Arc<Vec<usize>>,
        sort: Sort,
        filter: String,
        cancelled: impl Fn() -> bool,
    ) -> Self {
        let visible = entries::filter_indices(entries, &sorted, &filter, cancelled);
        Self {
            sorted,
            visible,
            sort,
            filter,
        }
    }

    // 選択する行の検索もワーカーで行う。作成・変更した名前が絞り込みで隠れる場合だけ解除する。
    fn find_item(&mut self, entries: &[Entry], name: &OsStr, reveal: bool) -> Option<usize> {
        let index = entries
            .iter()
            .position(|e| (reveal || e.directory) && e.name == name)?;
        if !Arc::ptr_eq(&self.visible, &self.sorted) && !self.visible.contains(&index) {
            if !reveal {
                return None;
            }
            self.filter.clear();
            self.visible = Arc::clone(&self.sorted);
        }
        Some(index)
    }
}

pub struct Loaded {
    entries: Arc<Vec<Entry>>,
    order: Arc<ListOrder>,
    reselect: Option<usize>,
    enumerate: Duration,
    sort: Duration,
}

/// ウィンドウ全体の状態。各タブの中身と、タブ間で共通の設定を持つ。
pub struct Explorer {
    pub tabs: Vec<Tab>,
    pub active: usize,
    next_tab: u64,
    closed: ClosedTabs,
    pub pending_tab: Option<u64>,
    pub places: Arc<(Vec<Place>, Vec<Place>)>,
    pub tree: std::collections::HashMap<PathBuf, TreeState>,
    pub pane: bool,
    pub scheme: windows_reactor::ColorScheme,
    pub window_width: f64,
    pub window_height: f64,
    pub edit: Option<Edit>,
    edit_id: u64,
    pub input: ElementRef<TextBox>,
    pub busy: bool,
    pub note: String,
    initial: Option<PathBuf>,
    pub probe: Rc<Probe>,
    pub icons: Rc<RefCell<IconCache>>,
}

/// 拡張子やフォルダー種別ごとに、取得したアイコンを再利用する。
#[derive(Default)]
pub struct IconCache {
    entries: HashMap<IconKey, Option<EncodedImage>>,
    pending: Vec<IconKey>,
    loading: bool,
}

impl IconCache {
    pub fn image(&mut self, entry: &Entry, sender: &LocalSender<Message>) -> Option<EncodedImage> {
        let key = IconKey::for_entry(entry);
        if let Some(image) = self.entries.get(&key) {
            return image.clone();
        }
        if self.entries.len() < 128 {
            // 取得予定のキーも先に登録し、同じ種類の行が続いても要求を重複させない。
            self.entries.insert(key.clone(), None);
            self.pending.push(key);
            if !self.loading && self.pending.len() == 1 {
                let _ = sender.send(Message::LoadIcons);
            }
        }
        None
    }
}

/// 性能測定用の記録。出力先を指定した起動で有効になる。
pub struct Probe {
    pub path: Option<PathBuf>,
    pub start: Instant,
    pub rows: Cell<u64>,
}

impl Probe {
    pub fn write(&self, line: &str) {
        if let Some(path) = &self.path {
            use std::io::Write;
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let _ = writeln!(file, "{line}");
            }
        }
    }
}

pub struct TreeState {
    pub expanded: bool,
    pub children: Option<Arc<io::Result<Vec<OsString>>>>,
}

pub enum EditKind {
    Filter,
    Address,
    Rename(PathBuf),
    Recycle(SelectedPaths),
}

pub struct Edit {
    pub id: u64,
    pub kind: EditKind,
    pub text: String,
}

/// タブごとに現在のフォルダー、ファイル一覧、並び順、選択状態を保持する。
pub struct Tab {
    pub id: u64,
    pub history: History,
    pub entries: Arc<Vec<Entry>>,
    // ファイルの情報はそのままに、表示順だけを entries 内の位置の並びで表す。
    pub order: Arc<ListOrder>,
    pub filter: String,
    select_first: bool,
    pub sort: Sort,
    pub dataset: u64,
    pub order_revision: u64,
    pub source: RefCell<Option<VirtualSource>>,
    pub selection: Arc<Selection>,
    pub loading: bool,
    pub error: Option<String>,
    pub pending_path: Option<PathBuf>,
    pub timing: Option<(Duration, Duration)>,
    request: Generation,
    sort_request: Generation,
    pending: Option<Destination>,
    load_task: Option<ComponentTask>,
    sort_task: Option<ComponentTask>,
    anchor: Option<usize>,
    last_click: Option<(usize, Instant)>,
    last_blank_click: Option<((f64, f64), Instant)>,
}

// 閉じた後に必要なのは場所と表示条件だけ。大量のファイル情報や画面部品は残さない。
struct ClosedTab {
    id: u64,
    index: usize,
    history: History,
    sort: Sort,
    filter: String,
}

#[derive(Default)]
struct ClosedTabs {
    recent: Vec<ClosedTab>,
    // 読み込み中に別のタブが閉じられると履歴の順番が変わるため、位置ではなくIDで探す。
    restoring: Option<(u64, Tab)>,
}

impl ClosedTabs {
    const LIMIT: usize = 20;

    fn record(&mut self, mut tab: Tab, index: usize) {
        tab.cancel_tasks();
        // 初めての読み込みが完了する前に閉じた場合だけ、移動先を記録する。
        if tab.history.current().is_none() {
            let Some(path) = tab.pending_path else { return };
            tab.history.visit(path);
        }
        self.recent.insert(
            0,
            ClosedTab {
                id: tab.id,
                index,
                history: tab.history,
                sort: tab.sort,
                filter: tab.filter,
            },
        );
        if self.recent.len() > Self::LIMIT {
            // 復元中のタブが最古の場合は、その次に古い履歴を外す。
            let oldest = self.recent.len() - 1;
            let pinned = self
                .restoring
                .as_ref()
                .is_some_and(|(id, _)| *id == self.recent[oldest].id);
            self.recent.remove(if pinned { oldest - 1 } else { oldest });
        }
    }

    fn prepare(&mut self, closed_id: u64, new_id: u64) -> Option<&mut Tab> {
        if self.restoring.is_some() {
            return None;
        }
        let entry = self.recent.iter().find(|entry| entry.id == closed_id)?;
        // 古いタブへの読み込み結果が届いても混ざらないよう、新しいIDを割り当てる。
        let mut tab = Tab::new(new_id);
        tab.history.visit(entry.history.current()?.to_owned());
        tab.sort = entry.sort;
        tab.filter.clone_from(&entry.filter);
        Some(&mut self.restoring.insert((closed_id, tab)).1)
    }

    fn finish(
        &mut self,
        id: u64,
        ticket: u64,
        value: &io::Result<Loaded>,
    ) -> Result<Option<(usize, Tab)>, String> {
        let Some((_, tab)) = &self.restoring else {
            return Ok(None);
        };
        if tab.id != id || !tab.request.accepts(ticket) {
            return Ok(None);
        }
        let Some((closed_id, mut tab)) = self.restoring.take() else {
            return Ok(None);
        };
        // フォルダーが見つからない場合などは履歴を残し、後から再試行できるようにする。
        if let Err(error) = value {
            return Err(format!("タブを復元できませんでした（{error}）"));
        }
        tab.receive(ticket, value);
        let Some(position) = self.recent.iter().position(|entry| entry.id == closed_id) else {
            return Ok(None);
        };
        let entry = self.recent.remove(position);
        tab.history = entry.history;
        Ok(Some((entry.index, tab)))
    }
}

/// 通常は選択した行番号だけを保存する。全選択中は除外した行番号だけを保存する。
#[derive(Clone, Default)]
pub struct Selection {
    all: bool,
    exceptions: HashSet<usize>,
}

impl Selection {
    pub fn contains(&self, index: usize) -> bool {
        self.all ^ self.exceptions.contains(&index)
    }
    pub fn count(&self, length: usize) -> usize {
        if self.all {
            length.saturating_sub(self.exceptions.len())
        } else {
            self.exceptions.len()
        }
    }
    fn toggle(&mut self, index: usize) {
        if !self.exceptions.remove(&index) {
            self.exceptions.insert(index);
        }
    }
}

/// ファイル操作を始めた時点の選択。フルパスの組み立てはバックグラウンド処理で行う。
pub struct SelectedPaths {
    parent: PathBuf,
    entries: Arc<Vec<Entry>>,
    order: Arc<Vec<usize>>,
    selection: Arc<Selection>,
}

impl SelectedPaths {
    fn collect(self) -> Vec<PathBuf> {
        // 全選択でも絞り込みで隠れた項目にはファイル操作を行わない。
        self.order
            .iter()
            .filter(|&&index| self.selection.contains(index))
            .map(|&index| self.parent.join(&self.entries[index].name))
            .collect()
    }
}

impl Tab {
    fn new(id: u64) -> Self {
        Self {
            id,
            history: History::default(),
            entries: Arc::default(),
            order: Arc::default(),
            filter: String::new(),
            select_first: false,
            sort: Sort::default(),
            request: Generation::default(),
            sort_request: Generation::default(),
            pending: None,
            pending_path: None,
            load_task: None,
            sort_task: None,
            source: RefCell::new(None),
            selection: Arc::default(),
            anchor: None,
            last_click: None,
            last_blank_click: None,
            dataset: 0,
            order_revision: 0,
            loading: false,
            error: None,
            timing: None,
        }
    }

    // フォルダーを読む処理とソートを別スレッドに任せ、読み込み中も画面を操作できるようにする。
    fn load(&mut self, target: Destination, context: &ComponentContext<Explorer>) {
        let path = match &target {
            Destination::Visit(path) => Some(path.as_path()),
            Destination::Step(Direction::Back) => self.history.back(),
            Destination::Step(Direction::Forward) => self.history.forward(),
            Destination::Refresh | Destination::Reveal(_) => self.history.current(),
        };
        let Some(path) = path.map(Path::to_path_buf) else {
            return;
        };
        let previous = self.history.current();
        let reveal = matches!(target, Destination::Reveal(_));
        let reselect = match &target {
            Destination::Reveal(ItemChange::Created(name) | ItemChange::Renamed(name)) => {
                Some(name.clone())
            }
            _ => previous
                .filter(|old| old.parent() == Some(&path))
                .and_then(Path::file_name)
                .map(OsString::from),
        };
        let filter = if previous == Some(&path) {
            self.filter.clone()
        } else {
            String::new()
        };
        self.select_first = false;
        self.pending_path = Some(path.clone());
        self.last_blank_click = None;
        self.pending = Some(target);
        self.loading = true;
        self.error = None;
        self.cancel_tasks();
        self.sort_request.advance();
        let ticket = self.request.advance();
        let id = self.id;
        let sort = self.sort;
        self.load_task = Some(context.spawn_background_with_rejection(
            move |token| {
                let start = Instant::now();
                let result = entries::enumerate(&path, ENUMERATION, || token.is_cancelled()).map(
                    |entries| {
                        let enumerate = start.elapsed();
                        let start = Instant::now();
                        let order = if token.is_cancelled() {
                            Vec::new()
                        } else {
                            entries::sort_indices(&entries, sort)
                        };
                        let sort_time = start.elapsed();
                        let mut order =
                            ListOrder::new(&entries, Arc::new(order), sort, filter, || {
                                token.is_cancelled()
                            });
                        let reselect =
                            reselect.and_then(|name| order.find_item(&entries, &name, reveal));
                        Loaded {
                            entries: Arc::new(entries),
                            reselect,
                            order: Arc::new(order),
                            enumerate,
                            sort: sort_time,
                        }
                    },
                );
                Message::Loaded(id, ticket, Arc::new(result))
            },
            Message::Loaded(
                id,
                ticket,
                Arc::new(Err(io::Error::other("読み込み結果を受信できませんでした"))),
            ),
        ));
    }

    fn accepts_operation(&self, id: u64, generation: Generation) -> bool {
        self.id == id && self.request == generation && !self.loading
    }

    fn cancel_tasks(&mut self) {
        if let Some(task) = self.load_task.take() {
            task.cancel();
        }
        if let Some(task) = self.sort_task.take() {
            task.cancel();
        }
    }

    // 新規作成した項目が見つかった場合だけ、名前編集の対象パスを返す。
    fn receive(&mut self, ticket: u64, value: &io::Result<Loaded>) -> Option<PathBuf> {
        // 短時間に別のフォルダーへ移動すると、古い読み込みが後から届くことがある。
        if !self.request.accepts(ticket) {
            return None;
        }
        let pending = self.pending.take()?;
        let created = matches!(pending, Destination::Reveal(ItemChange::Created(_)));
        self.load_task = None;
        self.loading = false;
        self.pending_path = None;
        match value {
            Ok(data) => {
                // 読み込みが成功してから履歴と一覧を切り替える。失敗時は元の一覧にエラーを添える。
                let moved = match pending {
                    Destination::Visit(path) => {
                        let changed = self.history.current() != Some(&path);
                        self.history.visit(path);
                        changed
                    }
                    Destination::Step(direction) => {
                        self.history.step(direction);
                        true
                    }
                    Destination::Refresh | Destination::Reveal(_) => false,
                };
                if moved {
                    self.dataset = self.dataset.wrapping_add(1);
                }
                self.entries = Arc::clone(&data.entries);
                self.set_order(&data.order);
                self.timing = Some((data.enumerate, data.sort));
                self.selection = Arc::default();
                self.anchor = None;
                self.last_click = None;
                if let Some(index) = data.reselect {
                    self.select(index, false, false);
                    if created {
                        return self.path(index);
                    }
                }
            }
            Err(error) => {
                self.filter.clone_from(&self.order.filter);
                self.sort = self.order.sort;
                self.error = Some(error.to_string());
            }
        }
        None
    }

    fn set_order(&mut self, order: &Arc<ListOrder>) {
        if self.order.filter != order.filter {
            self.selection = Arc::default();
            self.anchor = None;
            self.last_click = None;
            self.last_blank_click = None;
            self.dataset = self.dataset.wrapping_add(1);
        }
        self.filter.clone_from(&order.filter);
        self.order = Arc::clone(order);
        self.invalidate_order();
        if self.select_first {
            self.select_first = false;
            self.select_top();
        }
    }

    fn select_top(&mut self) {
        if let Some(&first) = self.order.visible.first() {
            self.select(first, false, false);
        }
    }

    pub fn filtering(&self) -> bool {
        self.filter != self.order.filter
    }

    fn invalidate_order(&mut self) {
        self.order_revision = self.order_revision.wrapping_add(1);
        self.source.get_mut().take();
    }

    fn request_order(&mut self, context: &ComponentContext<Explorer>) {
        if let Some(task) = self.sort_task.take() {
            task.cancel();
        }
        let ticket = self.sort_request.advance();
        let sort = self.sort;
        let filter = self.filter.clone();
        let id = self.id;
        let entries = Arc::clone(&self.entries);
        // 文字入力だけならソート済みの配列を使い回す。
        let cached = (self.order.sort == sort).then(|| Arc::clone(&self.order.sorted));
        self.sort_task = Some(context.spawn_background_with_rejection(
            move |token| {
                let sorted =
                    cached.unwrap_or_else(|| Arc::new(entries::sort_indices(&entries, sort)));
                let order = ListOrder::new(&entries, sorted, sort, filter, || token.is_cancelled());
                Message::Sorted(id, ticket, Some(Arc::new(order)))
            },
            Message::Sorted(id, ticket, None),
        ));
    }

    fn select(&mut self, index: usize, control: bool, shift: bool) {
        if !control {
            self.selection = Arc::default();
        }
        let selected = Arc::make_mut(&mut self.selection);
        if shift
            && let Some(anchor) = self.anchor
            && let Some(a) = self.order.visible.iter().position(|&i| i == anchor)
            && let Some(b) = self.order.visible.iter().position(|&i| i == index)
        {
            for &i in &self.order.visible[a.min(b)..=a.max(b)] {
                if !selected.contains(i) {
                    selected.toggle(i);
                }
            }
        } else {
            selected.toggle(index);
            self.anchor = Some(index);
        }
        self.source.get_mut().take();
    }

    fn path(&self, index: usize) -> Option<PathBuf> {
        Some(self.history.current()?.join(&self.entries.get(index)?.name))
    }

    fn selected_paths(&self, parent: PathBuf) -> SelectedPaths {
        SelectedPaths {
            parent,
            entries: Arc::clone(&self.entries),
            order: Arc::clone(&self.order.visible),
            selection: Arc::clone(&self.selection),
        }
    }
}

impl Component for Explorer {
    type Input = Option<PathBuf>;
    type Message = Message;

    fn create(initial: &Self::Input, _: &ComponentContext<Self>) -> Self {
        Self {
            tabs: vec![Tab::new(0)],
            active: 0,
            next_tab: 1,
            closed: ClosedTabs::default(),
            pending_tab: None,
            places: Arc::default(),
            tree: Default::default(),
            pane: true,
            scheme: Default::default(),
            window_width: view::INITIAL_WINDOW_WIDTH,
            window_height: view::INITIAL_WINDOW_HEIGHT,
            edit: None,
            edit_id: 0,
            input: ElementRef::new(),
            busy: false,
            note: String::new(),
            initial: initial.clone(),
            probe: Rc::new(Probe {
                path: std::env::var_os("FAST_EXPLORER_METRICS").map(PathBuf::from),
                start: Instant::now(),
                rows: Cell::new(0),
            }),
            icons: Rc::default(),
        }
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        match message {
            Message::Start => {
                if let Some(path) = self.initial.take() {
                    self.current().load(Destination::Visit(path), context);
                }
                _ = context.spawn_background(|_| {
                    Message::Places(Arc::new((shell::places(), shell::drives())))
                });
            }
            Message::Places(places) => {
                self.places = places;
                if self.tabs[0].history.current().is_none()
                    && !self.tabs[0].loading
                    && self.tabs[0].error.is_none()
                    && let Some(path) = self.home()
                {
                    self.tabs[0].load(Destination::Visit(path), context);
                }
            }
            Message::Navigate(path) => self.navigate(path, context),
            Message::Home => {
                if let Some(path) = self.home() {
                    self.navigate(path, context);
                }
            }
            Message::History(direction) => {
                self.cancel_edit();
                self.current().load(Destination::Step(direction), context)
            }
            Message::Up => {
                if let Some(path) = self
                    .current()
                    .history
                    .current()
                    .and_then(Path::parent)
                    .map(Path::to_path_buf)
                {
                    self.navigate(path, context);
                }
            }
            Message::Refresh => {
                self.cancel_edit();
                self.current().load(Destination::Refresh, context);
            }
            Message::AddTab => {
                let path = self
                    .current()
                    .history
                    .current()
                    .map(Path::to_path_buf)
                    .or_else(|| self.home());
                self.add_tab(path, context);
            }
            Message::ClosedTabMenu if self.can_restore() => {
                let items = self
                    .closed
                    .recent
                    .iter()
                    .filter_map(|entry| Some((entry.id, entry.history.current()?)));
                match context_menu::closed_tabs(items) {
                    Ok(Some(HistoryCommand::Restore(id))) => self.restore_tab(id, context),
                    Ok(Some(HistoryCommand::Clear)) => self.closed.recent.clear(),
                    Ok(None) => {}
                    Err(error) => self.note = error.to_string(),
                }
            }
            Message::ClosedTabMenu => {}
            Message::ActivateNewTab(id) => {
                if self.pending_tab == Some(id) {
                    self.pending_tab = None;
                    if let Some(index) = self.tabs.iter().position(|tab| tab.id == id) {
                        self.switch(index);
                    }
                }
            }
            Message::CloseTab(id) => {
                if let Some(index) = self.tabs.iter().position(|t| t.id == id) {
                    if self.tabs.len() == 1 {
                        return;
                    }
                    self.closed.record(self.tabs.remove(index), index);
                    self.switch(if index < self.active {
                        self.active - 1
                    } else {
                        self.active.min(self.tabs.len() - 1)
                    });
                }
            }
            Message::Switch(Some(index)) if index < self.tabs.len() && self.active != index => {
                self.switch(index)
            }
            Message::Switch(_) => {}
            Message::Loaded(id, ticket, result) => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                    if let Some(path) = tab.receive(ticket, &result)
                        && self.tabs[self.active].id == id
                        && self.edit.is_none()
                    {
                        self.start_rename(path);
                    }
                } else {
                    match self.closed.finish(id, ticket, &result) {
                        Ok(Some((index, tab))) => self.insert_tab(index, tab),
                        Ok(None) => {}
                        Err(error) => self.note = error,
                    }
                }
            }
            Message::Sorted(id, ticket, order) => {
                if let Some(tab) = self
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == id && t.sort_request.accepts(ticket))
                {
                    tab.sort_task = None;
                    if let Some(order) = order {
                        tab.set_order(&order);
                    } else {
                        tab.filter.clone_from(&tab.order.filter);
                        tab.sort = tab.order.sort;
                        tab.select_first = false;
                        tab.error = Some("一覧の更新結果を受信できませんでした".into());
                    }
                }
            }
            Message::Sort(column) => {
                self.finish_filter_edit();
                let tab = self.current();
                if !tab.loading {
                    tab.sort = Sort {
                        column,
                        descending: tab.sort.column == column && !tab.sort.descending,
                    };
                    tab.request_order(context);
                }
            }
            Message::Scheme(scheme) => {
                if self.scheme != scheme {
                    self.scheme = scheme;
                    self.invalidate_row_views();
                }
            }
            Message::Filter => {
                if self.edit.is_none() && !self.current().loading {
                    self.begin_edit(EditKind::Filter, String::new());
                    self.note.clear();
                }
            }
            Message::ClearFilter => {
                self.cancel_edit();
                let tab = self.current();
                if !tab.loading && !tab.filter.is_empty() {
                    tab.filter.clear();
                    tab.request_order(context);
                }
            }
            Message::Row(id, revision, index, control, shift, when) => {
                self.finish_filter_edit();
                let tab = self.current();
                if tab.id != id
                    || tab.order_revision != revision
                    || tab.filtering()
                    || index >= tab.entries.len()
                {
                    return;
                }
                tab.last_blank_click = None;
                let delay = Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }));
                let open = !control
                    && !shift
                    && tab.last_click.is_some_and(|(previous, time)| {
                        previous == index && when.saturating_duration_since(time) <= delay
                    });
                tab.last_click = if open || control || shift {
                    None
                } else {
                    Some((index, when))
                };
                if open {
                    self.open_row(index, context);
                } else {
                    self.current().select(index, control, shift);
                }
            }
            Message::BlankMenu(id, dataset, point) => {
                self.finish_filter_edit();
                let tab = &mut self.tabs[self.active];
                if tab.id != id
                    || tab.dataset != dataset
                    || tab.loading
                    || self.edit.is_some()
                    || self.busy
                {
                    return;
                }
                tab.last_blank_click = None;
                tab.last_click = None;
                match context_menu::background(point) {
                    Ok(Some(action)) => self.action(action, context),
                    Ok(None) => {}
                    Err(error) => self.note = error.to_string(),
                }
            }
            Message::BlankListClick(id, dataset, position, when) => {
                self.finish_filter_edit();
                if self.edit.is_some() {
                    return;
                }
                let tab = self.current();
                if tab.id != id || tab.dataset != dataset || tab.loading {
                    return;
                }
                tab.last_click = None;
                let delay = Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }));
                let double_click = tab.last_blank_click.take().is_some_and(|(previous, time)| {
                    when.saturating_duration_since(time) <= delay
                        && view::same_click_area(previous, position)
                });
                if double_click {
                    self.update(Message::Up, context);
                } else {
                    tab.last_blank_click = Some((position, when));
                }
            }
            Message::TreeExpand(path, expanded) => {
                // 初めて展開したフォルダーの直下だけを読み、次回は取得済みの子項目を使う。
                if let Some(state) = self.tree.get_mut(&path) {
                    state.expanded = expanded;
                } else if expanded {
                    self.tree.insert(
                        path.clone(),
                        TreeState {
                            expanded,
                            children: None,
                        },
                    );
                    _ = context.spawn_background_with_rejection(
                        {
                            let path = path.clone();
                            move |token| {
                                let result =
                                    entries::enumerate(&path, ENUMERATION, || token.is_cancelled())
                                        .map(|rows| {
                                            let rows: Vec<_> =
                                                rows.into_iter().filter(|r| r.directory).collect();
                                            let mut names: Vec<_> = rows
                                                .iter()
                                                .map(|row| Some(row.name.clone()))
                                                .collect();
                                            entries::sort_indices(&rows, Sort::default())
                                                .into_iter()
                                                .filter_map(|i| names[i].take())
                                                .collect()
                                        });
                                Message::TreeLoaded(path, Arc::new(result))
                            }
                        },
                        Message::TreeLoaded(
                            path,
                            Arc::new(Err(io::Error::other("読み込み結果を受信できませんでした"))),
                        ),
                    );
                }
            }
            Message::TreeLoaded(path, result) => {
                if let Some(state) = self.tree.get_mut(&path) {
                    state.children = Some(result);
                }
            }
            Message::Pane(open) => {
                if self.pane != open {
                    self.pane = open;
                    self.invalidate_row_views();
                }
            }
            Message::WindowSize(size) => {
                if size.height > 0.0 {
                    self.window_height = size.height;
                }
                if size.width > 0.0 && self.window_width != size.width {
                    self.window_width = size.width;
                    self.invalidate_row_views();
                }
            }
            Message::Keyboard(key) => self.keyboard(key, context),
            Message::EditAddress => {
                let tab = &self.tabs[self.active];
                let path = tab
                    .pending_path
                    .as_deref()
                    .or_else(|| tab.history.current());
                let text = path
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                self.begin_edit(EditKind::Address, text);
            }
            Message::AddressAncestor(id, path) => {
                let tab = self.current();
                if tab.id == id && (tab.loading || tab.history.current() != Some(&path)) {
                    self.navigate(path, context);
                }
            }
            Message::EditText(text) => {
                if let Some(edit) = &mut self.edit {
                    if matches!(edit.kind, EditKind::Rename(_)) && edit.text != text {
                        self.note.clear();
                    }
                    edit.text = text;
                }
            }
            Message::FilterText(id, text) => {
                if self
                    .edit
                    .as_ref()
                    .is_some_and(|edit| edit.id == id && matches!(edit.kind, EditKind::Filter))
                {
                    let tab = self.current();
                    if !tab.loading && tab.filter != text {
                        tab.filter = text;
                        tab.request_order(context);
                    }
                }
            }
            Message::Submit => self.submit(context),
            Message::Cancel if self.editing_filter() => self.update(Message::ClearFilter, context),
            Message::Cancel => self.cancel_edit(),
            Message::Action(action) => self.action(action, context),
            Message::RowMenu(id, revision, index, point) => {
                self.finish_filter_edit();
                let tab = self.current();
                if tab.id != id
                    || tab.order_revision != revision
                    || tab.filtering()
                    || tab.loading
                    || index >= tab.entries.len()
                {
                    return;
                }
                tab.last_click = None;
                if !tab.selection.contains(index) {
                    tab.select(index, false, false);
                }
                match context_menu::choose(point, tab.entries[index].directory) {
                    Ok(Some(RowCommand::OpenInNewTab)) => {
                        if let Some(path) = tab.path(index) {
                            self.add_tab(Some(path), context);
                        }
                    }
                    Ok(Some(RowCommand::Action(Action::Open))) => self.open_row(index, context),
                    Ok(Some(RowCommand::Action(action))) => {
                        if matches!(action, Action::Rename) {
                            tab.select(index, false, false);
                        }
                        self.action(action, context);
                    }
                    Ok(None) => {}
                    Err(error) => self.note = error.to_string(),
                }
            }
            Message::OperationDone(id, generation, refresh, result) => {
                self.busy = false;
                if let Err(error) = result.as_ref() {
                    self.note = error.clone();
                }
                // 操作中に別の場所へ移動したら、移動先の一覧や選択には触れない。
                let Some(index) = self
                    .tabs
                    .iter()
                    .position(|t| t.accepts_operation(id, generation))
                else {
                    return;
                };
                if index == self.active && matches!(result.as_ref(), Ok(None)) {
                    self.note = "操作が完了しました".into();
                }
                if refresh {
                    let target = match result.as_ref() {
                        Ok(Some(change)) => Destination::Reveal(change.clone()),
                        _ => Destination::Refresh,
                    };
                    self.tabs[index].load(target, context);
                }
            }
            Message::DropFiles(paths) => {
                if !paths.is_empty()
                    && !self.current().loading
                    && let Some(path) = self.current().history.current().map(Path::to_path_buf)
                {
                    self.run(Operation::CopyTo(paths, path, false), true, context);
                }
            }
            Message::LoadIcons => self.load_icons(context),
            Message::Icons(batch) => {
                let mut cache = self.icons.borrow_mut();
                cache.loading = false;
                let mut changed = false;
                for (key, data) in batch.iter() {
                    if let Some(data) = data {
                        cache
                            .entries
                            .insert(key.clone(), Some(EncodedImage::new(Arc::clone(data))));
                        changed = true;
                    }
                }
                drop(cache);
                if changed {
                    for tab in &mut self.tabs {
                        tab.source.get_mut().take();
                    }
                }
                self.load_icons(context);
            }
        }
    }

    fn view(&self, _: &Self::Input, context: &mut ViewContext<Self>) -> View {
        view::explorer(self, context)
    }
}

impl Explorer {
    fn invalidate_row_views(&mut self) {
        for tab in &mut self.tabs {
            tab.source.get_mut().take();
        }
    }
    fn load_icons(&self, context: &ComponentContext<Self>) {
        let mut cache = self.icons.borrow_mut();
        if cache.loading || cache.pending.is_empty() {
            return;
        }
        let keys = std::mem::take(&mut cache.pending);
        cache.loading = true;
        _ = context.spawn_background_with_rejection(
            move |token| Message::Icons(Arc::new(icons::load_batch(keys, || token.is_cancelled()))),
            Message::Icons(Arc::default()),
        );
    }
    fn current(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    fn home(&self) -> Option<PathBuf> {
        self.places.0.first().map(|place| place.path.clone())
    }

    fn navigate(&mut self, path: PathBuf, context: &ComponentContext<Self>) {
        self.cancel_edit();
        self.note.clear();
        self.current().load(Destination::Visit(path), context);
    }

    fn add_tab(&mut self, path: Option<PathBuf>, context: &ComponentContext<Self>) {
        let mut tab = Tab::new(self.next_tab);
        self.next_tab = self.next_tab.wrapping_add(1);
        if let Some(path) = path {
            tab.load(Destination::Visit(path), context);
        }
        self.insert_tab(self.tabs.len(), tab);
    }

    fn insert_tab(&mut self, index: usize, tab: Tab) {
        let index = index.min(self.tabs.len());
        // WinUIに挿入されるまで、今見ているタブがずれないようにする。
        if index <= self.active {
            self.active += 1;
        }
        self.pending_tab = Some(tab.id);
        self.tabs.insert(index, tab);
    }

    pub fn restoring_tab(&self) -> bool {
        self.closed.restoring.is_some()
    }

    pub fn can_restore(&self) -> bool {
        !self.closed.recent.is_empty() && !self.restoring_tab()
    }

    fn restore_tab(&mut self, id: u64, context: &ComponentContext<Self>) {
        if let Some(tab) = self.closed.prepare(id, self.next_tab) {
            self.next_tab = self.next_tab.wrapping_add(1);
            self.note.clear();
            tab.load(Destination::Refresh, context);
        }
    }

    fn switch(&mut self, index: usize) {
        self.cancel_edit();
        self.active = index;
        self.current().last_blank_click = None;
        self.note.clear();
    }

    fn keyboard(&mut self, key: Key, context: &ComponentContext<Self>) {
        let message = match key {
            Key::NewTab => Message::AddTab,
            Key::NewFolder => Message::Action(Action::Create(NewItem::Folder)),
            Key::NewTextFile => Message::Action(Action::Create(NewItem::TextFile)),
            Key::ReopenTab => {
                if let Some(entry) = self.closed.recent.first() {
                    self.restore_tab(entry.id, context);
                }
                return;
            }
            Key::CloseTab => Message::CloseTab(self.current().id),
            Key::NextTab => Message::Switch(Some((self.active + 1) % self.tabs.len())),
            Key::PreviousTab => {
                Message::Switch(Some((self.active + self.tabs.len() - 1) % self.tabs.len()))
            }
            Key::Address => Message::EditAddress,
            Key::Filter => Message::Filter,
            Key::Refresh => Message::Refresh,
            Key::Rename => Message::Action(Action::Rename),
            Key::Escape => Message::Cancel,
            Key::Enter => Message::Submit,
            Key::Copy => Message::Action(Action::Copy),
            Key::Cut => Message::Action(Action::Cut),
            Key::Paste => Message::Action(Action::Paste),
            Key::Back => Message::History(Direction::Back),
            Key::Forward => Message::History(Direction::Forward),
            Key::Up => Message::Up,
            Key::Recycle => Message::Action(Action::Recycle),
            Key::SelectAll => {
                let tab = self.current();
                tab.selection = Arc::new(Selection {
                    all: true,
                    exceptions: HashSet::new(),
                });
                tab.source.get_mut().take();
                return;
            }
        };
        self.update(message, context);
    }

    fn editing_filter(&self) -> bool {
        self.edit
            .as_ref()
            .is_some_and(|edit| matches!(edit.kind, EditKind::Filter))
    }

    fn finish_filter_edit(&mut self) {
        if self.editing_filter() {
            self.cancel_edit();
        }
    }

    fn start_rename(&mut self, path: PathBuf) {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.note.clear();
        self.begin_edit(EditKind::Rename(path), name);
    }

    fn begin_edit(&mut self, kind: EditKind, text: String) {
        self.edit_id = self.edit_id.wrapping_add(1);
        self.edit = Some(Edit {
            id: self.edit_id,
            kind,
            text,
        });
        EDITING.set(true);
    }

    fn cancel_edit(&mut self) {
        if self
            .edit
            .as_ref()
            .is_some_and(|e| matches!(e.kind, EditKind::Rename(_)))
        {
            self.note.clear();
        }
        self.edit = None;
        EDITING.set(false);
    }

    fn submit(&mut self, context: &ComponentContext<Self>) {
        // 無効な名前なら入力欄を残し、同じ場所で修正できるようにする。
        if let Some(Edit {
            kind: EditKind::Rename(_),
            text,
            ..
        }) = &self.edit
            && let Err(error) = shell::validate_name(text)
        {
            self.note = error.to_string();
            let _ = self.input.request_focus();
            return;
        }
        let Some(edit) = self.edit.take() else { return };
        EDITING.set(false);
        match edit.kind {
            EditKind::Filter => {
                let tab = self.current();
                if tab.sort_task.is_some() {
                    tab.select_first = true;
                } else {
                    tab.select_top();
                }
            }
            EditKind::Address => {
                let path = PathBuf::from(edit.text.trim().trim_matches('"'));
                if path.as_os_str().is_empty() {
                    return;
                }
                let path = if path.is_relative() {
                    self.current()
                        .history
                        .current()
                        .map_or_else(|| path.clone(), |parent| parent.join(&path))
                } else {
                    path
                };
                match std::path::absolute(path) {
                    Ok(path) => self.navigate(path, context),
                    Err(error) => self.note = error.to_string(),
                }
            }
            EditKind::Rename(path) => {
                self.note.clear();
                if path.file_name() == Some(edit.text.as_ref()) {
                    return;
                }
                self.run_background(
                    move || {
                        let name = OsString::from(&edit.text);
                        Operation::Rename(path, edit.text).run()?;
                        Ok(Some(ItemChange::Renamed(name)))
                    },
                    true,
                    context,
                );
            }
            EditKind::Recycle(paths) => self.run_background(
                move || Operation::Recycle(paths.collect()).run().map(|()| None),
                true,
                context,
            ),
        }
    }

    fn action(&mut self, action: Action, context: &ComponentContext<Self>) {
        self.finish_filter_edit();
        if self.busy || self.edit.is_some() {
            return;
        }
        let tab = self.current();
        if tab.loading || tab.filtering() {
            return;
        }
        let Some(parent) = tab.history.current().map(Path::to_path_buf) else {
            return;
        };
        match action {
            Action::CopyPath => self.run(Operation::CopyPath(parent), false, context),
            Action::Paste => self.run(Operation::Paste(parent), true, context),
            Action::Create(kind) => self.run_background(
                move || {
                    kind.create(&parent)
                        .map(|name| Some(ItemChange::Created(name)))
                        .map_err(|e| e.to_string())
                },
                true,
                context,
            ),
            Action::Open => {
                if let Some(i) = tab
                    .order
                    .visible
                    .iter()
                    .copied()
                    .find(|&i| tab.selection.contains(i))
                {
                    self.open_row(i, context);
                }
            }
            Action::Rename if tab.selection.count(tab.order.visible.len()) == 1 => {
                if let Some(path) = tab
                    .order
                    .visible
                    .iter()
                    .copied()
                    .find(|&i| tab.selection.contains(i))
                    .and_then(|i| tab.path(i))
                {
                    self.start_rename(path);
                }
            }
            Action::Rename => {}
            Action::Copy | Action::Cut | Action::Recycle => {
                if tab.selection.count(tab.order.visible.len()) == 0 {
                    return;
                }
                let paths = tab.selected_paths(parent);
                if matches!(action, Action::Recycle) {
                    self.begin_edit(EditKind::Recycle(paths), String::new());
                } else {
                    self.run_background(
                        move || {
                            Operation::Clipboard(paths.collect(), matches!(action, Action::Cut))
                                .run()
                                .map(|()| None)
                        },
                        false,
                        context,
                    );
                }
            }
        }
    }

    fn open_row(&mut self, index: usize, context: &ComponentContext<Self>) {
        let tab = self.current();
        if tab.loading {
            return;
        }
        if let Some(path) = tab.path(index) {
            if tab.entries[index].directory {
                self.navigate(path, context);
            } else {
                self.run(Operation::Open(path), false, context);
            }
        }
    }

    fn run(&mut self, operation: Operation, refresh: bool, context: &ComponentContext<Self>) {
        self.run_background(move || operation.run().map(|()| None), refresh, context);
    }

    fn run_background(
        &mut self,
        operation: impl FnOnce() -> OperationResult + Send + 'static,
        refresh: bool,
        context: &ComponentContext<Self>,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.note.clear();
        let id = self.current().id;
        let generation = self.current().request;
        _ = context.spawn_background_with_rejection(
            move |_| Message::OperationDone(id, generation, refresh, Arc::new(operation())),
            Message::OperationDone(
                id,
                generation,
                refresh,
                Arc::new(Err("ファイル操作の結果を受信できませんでした".into())),
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_operation_does_not_select_in_another_folder_or_tab() {
        let mut tab = Tab::new(7);
        let original = tab.request;
        assert!(tab.accepts_operation(7, original));
        assert!(!tab.accepts_operation(8, original));
        tab.request.advance();
        assert!(!tab.accepts_operation(7, original));
    }

    #[test]
    fn created_item_is_selected_and_only_hidden_items_clear_the_filter() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
        let entries = entries::enumerate(&root, ENUMERATION, || false).unwrap();
        let sorted = Arc::new(entries::sort_indices(&entries, Sort::default()));
        let mut order =
            ListOrder::new(&entries, sorted, Sort::default(), "app.rs".into(), || false);
        let app = order
            .find_item(&entries, OsStr::new("app.rs"), true)
            .unwrap();
        assert_eq!(order.filter, "app.rs");
        assert_eq!(order.visible.as_slice(), [app]);
        let name = OsString::from("main.rs");
        let index = order.find_item(&entries, &name, true).unwrap();
        assert!(order.filter.is_empty());
        assert!(Arc::ptr_eq(&order.visible, &order.sorted));
        let data = Ok(Loaded {
            entries: Arc::new(entries),
            order: Arc::new(order),
            reselect: Some(index),
            enumerate: Duration::ZERO,
            sort: Duration::ZERO,
        });
        let mut tab = Tab::new(1);
        tab.history.visit(root.clone());
        tab.pending = Some(Destination::Reveal(ItemChange::Created(name.clone())));
        let ticket = tab.request.advance();
        assert_eq!(tab.receive(ticket, &data), Some(root.join(&name)));
        assert!(tab.selection.contains(index));
        tab.pending = Some(Destination::Reveal(ItemChange::Renamed(name)));
        let ticket = tab.request.advance();
        assert_eq!(tab.receive(ticket, &data), None);
        assert!(tab.selection.contains(index));
    }

    fn sample_tab(id: u64) -> Tab {
        let mut tab = Tab::new(id);
        tab.history.visit("資料".into());
        tab.history.visit("資料/報告".into());
        tab.history.visit("資料/報告/提出済み".into());
        tab.history.step(Direction::Back);
        tab.sort = Sort {
            column: Column::Size,
            descending: true,
        };
        tab.filter = "*.txt".into();
        tab
    }

    #[test]
    fn closed_tabs_keep_twenty_locations_without_file_lists() {
        let mut closed = ClosedTabs::default();
        for id in 1..=21 {
            let tab = sample_tab(id);
            let entries = Arc::downgrade(&tab.entries);
            closed.record(tab, 0);
            assert!(entries.upgrade().is_none());
        }
        assert_eq!(closed.recent.len(), 20);
        assert_eq!(closed.recent[0].id, 21);
        assert_eq!(closed.recent[19].id, 2);
        assert!(closed.prepare(1, 22).is_none());
        assert!(closed.prepare(2, 22).is_some());
        closed.record(sample_tab(23), 0);
        assert_eq!(closed.recent.len(), 20);
        assert_eq!(closed.recent[19].id, 2);
    }

    #[test]
    fn restore_keeps_history_and_view_when_another_tab_closes() {
        let mut closed = ClosedTabs::default();
        closed.record(sample_tab(1), 2);
        closed.record(sample_tab(2), 0);
        let tab = closed.prepare(1, 3).unwrap();
        assert_eq!(tab.sort, sample_tab(1).sort);
        assert_eq!(tab.filter, "*.txt");
        let data = Ok(Loaded {
            entries: Arc::default(),
            order: Arc::new(ListOrder {
                sort: tab.sort,
                filter: tab.filter.clone(),
                ..Default::default()
            }),
            reselect: None,
            enumerate: Duration::ZERO,
            sort: Duration::ZERO,
        });
        tab.pending = Some(Destination::Refresh);
        let ticket = tab.request.advance();
        assert!(closed.prepare(2, 4).is_none());
        closed.record(sample_tab(5), 1);
        assert!(closed.finish(1, ticket, &data).unwrap().is_none());
        assert!(closed.finish(3, ticket + 1, &data).unwrap().is_none());
        let (index, restored) = closed.finish(3, ticket, &data).unwrap().unwrap();
        assert_eq!((index, restored.id), (2, 3));
        assert_eq!(restored.history.current(), Some(Path::new("資料/報告")));
        assert_eq!(restored.history.back(), Some(Path::new("資料")));
        assert_eq!(
            restored.history.forward(),
            Some(Path::new("資料/報告/提出済み"))
        );
        assert_eq!(restored.filter, "*.txt");
        assert_eq!(
            closed.recent.iter().map(|t| t.id).collect::<Vec<_>>(),
            [5, 2]
        );
    }

    #[test]
    fn failed_restore_can_retry_initial_loading_path() {
        let mut closed = ClosedTabs::default();
        let mut tab = Tab::new(1);
        tab.pending_path = Some("読み込み中".into());
        closed.record(tab, 0);
        let ticket = closed.prepare(1, 2).unwrap().request.advance();
        let failure = Err(io::Error::from(io::ErrorKind::NotFound));
        assert!(closed.finish(2, ticket, &failure).is_err());
        let retry = closed.prepare(1, 3).unwrap();
        assert_eq!(retry.history.current(), Some(Path::new("読み込み中")));
    }

    #[test]
    fn filtered_select_all_collects_only_visible_paths() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut tab = Tab::new(1);
        tab.entries = Arc::new(entries::enumerate(&root, ENUMERATION, || false).unwrap());
        let sorted = Arc::new(entries::sort_indices(&tab.entries, Sort::default()));
        let filtered = ListOrder::new(
            &tab.entries,
            sorted.clone(),
            Sort::default(),
            "app.rs".into(),
            || false,
        );
        tab.set_order(&Arc::new(filtered));
        tab.selection = Arc::new(Selection {
            all: true,
            ..Default::default()
        });
        assert_eq!(
            tab.selected_paths(root.clone()).collect(),
            [root.join("app.rs")]
        );
        let cleared = ListOrder::new(
            &tab.entries,
            sorted.clone(),
            Sort::default(),
            String::new(),
            || false,
        );
        tab.set_order(&Arc::new(cleared));
        assert!(Arc::ptr_eq(&tab.order.visible, &sorted));
        assert_eq!(tab.selection.count(tab.order.visible.len()), 0);
    }
}
