//! タブ、選択、履歴など、画面に表示する状態を管理する。
//!
//! 操作や読み込み結果は `Message` として届く。`update` で状態を更新し、
//! `view.rs` がその状態から画面を組み立てる。

pub mod commands;
pub mod cut;
mod filtered_selection;
pub mod groups;
mod home_history;
pub(crate) mod network_load;
mod panes;
mod paste_wait;
mod permanent;
mod recycle;
#[cfg(test)]
mod refresh_tests;
mod rename_delay;
mod rename_follow;
mod rename_paths;
pub mod sections;
mod startup;
mod tabs;
mod tag_sort;
pub mod tag_view;
pub mod watch;
pub(crate) use startup::Prefetch;

use crate::{
    columns::{self, Change, Settings},
    context_menu::{self, HistoryCommand, RowCommand},
    file_drop::{self, Outcome, Transfer},
    keyboard::Key,
    library::{self, Library},
    preferences::{Density, Preferences},
    settings::{ResultMessage, Save, Store},
    tags::{self, Tags},
    type_ahead::{Input, TypeAhead},
    view,
    worker::{Task, Workers},
};
use eframe::egui;
use fast_explorer::{
    entries::{self, Column, Entry, Method, Sort},
    icons::{self, IconKey},
    navigation::{Direction, Generation, History, Virtual, same_location},
    shell::{self, NewItem, Operation, Place},
};
use std::{
    collections::{HashMap, HashSet},
    ffi::{OsStr, OsString},
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::POINT, UI::Input::KeyboardAndMouse::GetDoubleClickTime};

// 現行版の実ファイル10万件で列挙時間の中央値・最大値が最小だった方式。docs/performance.md 参照。
const ENUMERATION: Method = Method::Basic;

#[derive(Clone, Copy)]
pub enum Action {
    Archive(crate::archive::Mode),
    GroupBy(sections::By),
    Layout(view::grid::Mode),
    Order(Sort),
    NewShortcut,
    ClassicBackground(POINT),
    Refresh,
    Terminal,
    Pin,
    Properties,
    Open,
    Copy,
    CopyPath,
    Cut,
    Paste,
    PasteShortcut,
    PinToStart,
    Rename,
    Create(NewItem),
    Recycle,
}

#[derive(Clone)]
enum Destination {
    Visit(PathBuf),
    Address(PathBuf),
    BackToParent(PathBuf),
    Step(Direction),
    Refresh,
    Reconcile,
    Paste(Arc<HashSet<OsString>>, Option<RowState>),
    Reveal(ItemChange),
}

#[derive(Clone)]
pub enum ItemChange {
    // 作成直後にF2へ進まない出力（圧縮・展開、ショートカット）を選択する。
    Published(OsString),
    Transferred(Arc<HashSet<OsString>>),
    Opened(PathBuf),
    Recycled(Arc<crate::journal::Recycled>),
    Created {
        name: OsString,
        rename: bool,
        record: crate::journal::Group,
    },
    Renamed(PathBuf, OsString, rename_paths::Completion),
}

type OperationResult = Result<Option<ItemChange>, String>;

/// 詳細表示のダブルクリックは、全行選択でも名前列だけが「開く」で、他の列は親へ移動する。
#[derive(Clone, Copy)]
pub struct RowClick {
    pub on_name: bool,
    // 再クリックでの編集は、修飾キーなしで名前セル内を押したときだけ。
    pub name_cell: bool,
    pub position: (f64, f64),
    pub when: Instant,
}

impl RowClick {
    fn follows(self, previous: Self) -> bool {
        self.on_name == previous.on_name
            && view::same_click_area(previous.position, self.position)
            && self.when.saturating_duration_since(previous.when) <= double_click_delay()
    }
}

pub(crate) fn double_click_delay() -> Duration {
    // 行・余白・タブで同じ Windows のダブルクリック間隔を使う。
    Duration::from_millis(u64::from(unsafe { GetDoubleClickTime() }))
}

/// ワーカーで名前を解決した後、ウィンドウのあるスレッドで表示するもの。
#[derive(Clone, Copy)]
pub enum ShellUi {
    Classic(POINT),
    Properties,
}

/// 画面の操作や、バックグラウンド処理から返ってきた結果。
#[derive(Clone)]
pub enum Message {
    RecycleReady(u64, Result<Arc<crate::journal::RecyclePlan>, String>),
    ConfirmRecycle(u64),
    DeleteReady(
        permanent::Scope,
        Option<Arc<crate::journal::permanent::Plan>>,
    ),
    ConfirmPermanent(u64),
    Deleted(
        u64,
        Generation,
        Option<Arc<crate::journal::permanent::Report>>,
    ),
    Replayed(bool, u64, Generation, Option<Arc<crate::journal::Report>>),
    ShowBin,
    BinRead(bool),
    BinReady(Arc<()>, Arc<Result<view::recycle::Update, String>>),
    BinSort(Arc<()>, view::recycle::Field),
    BinSorted(Arc<()>, Option<Arc<view::recycle::Order>>),
    BinDrag(view::recycle::Drag),
    SortSpace(Instant),
    SortFolders(Arc<()>, Arc<Vec<view::sort_file::Candidate>>),
    FolderChanged(u64, Option<Arc<watch::Change>>),
    Command,
    Suggestions(u64, Arc<Vec<commands::Choice>>),
    Complete(usize, bool),
    ToggleSplit,
    ViewMode(view::grid::Mode),
    ViewMenu(POINT),
    Section(u64, u64, usize, bool),
    Start,
    Places(Arc<(Vec<Place>, Vec<Place>)>, shell::Media),
    DriveMedia(Arc<(Vec<Place>, Vec<Place>)>, Arc<Vec<Place>>),
    Navigate(PathBuf),
    OpenInTab(PathBuf),
    Favorites(Option<PathBuf>),
    FavoriteEdit(library::Edit),
    ShowTags(Option<u64>),
    TagEdit(Arc<tags::Tags>, tags::Edit),
    CommandRows(Option<Arc<commands::Rows>>),
    DecideCommand(Arc<commands::CommandPrompt>, bool),
    Home,
    OpenRecent(PathBuf),
    OpenNetworkDevice(Box<fast_explorer::shell::NetworkItem>),
    NetworkOpened(u64, Instant, Result<(), String>),
    RecentFiles(u64, Arc<Vec<PathBuf>>),
    RecentFolders(u64, Arc<Vec<PathBuf>>),
    Tagged(Arc<()>, Option<Arc<tag_view::Rows>>),
    TagSort(Arc<()>, Column),
    TagRow(Arc<()>, usize, tag_view::Action),
    TagSelection(Arc<()>, Arc<Selection>, usize, tag_view::Action),
    TagRowReady(Arc<()>, bool),
    History(Direction),
    Up,
    Refresh,
    AddTab,
    ClosedTabMenu,
    CloseTab(u64),
    ToggleTabLock(u64),
    Switch(Option<usize>),
    TabHistory(Direction),
    Vertical(bool),
    Settings,
    Preferences(Preferences, crate::background::Design),
    TabMenu(u64, POINT, bool),
    MoveTab(u64, u64),
    AppendTab(u64, u64),
    TabStripMenu,
    DetachTab(u64, POINT),
    Group(groups::GroupAction),
    GroupMenu(u64, POINT),
    FocusTab(u64),
    Loaded(u64, u64, Arc<io::Result<Loaded>>),
    Sorted(
        u64,
        u64,
        Option<Arc<ListOrder>>,
        Option<Arc<filtered_selection::Restored>>,
    ),
    Filter,
    FilterScope(sections::Scope),
    ClearFilter,
    Sort(Column),
    Row(u64, u64, usize, bool, bool, RowClick),
    Marquee {
        tab_id: u64,
        revision: u64,
        rows: std::ops::Range<usize>,
        append: bool,
        upwards: bool,
    },
    BlankMenu(u64, u64, POINT),
    StatusMenu(POINT),
    ColumnMenu(POINT),
    Columns(Change),
    BlankListClick(u64, u64, (f64, f64), Instant),
    TreeExpand(PathBuf, bool),
    TreeLoaded(PathBuf, Arc<io::Result<Vec<OsString>>>),
    Pane(bool),
    SidebarWidth(u16),
    Keyboard(Key),
    TypeAhead(Input, Instant),
    PrefixResult(u64, Option<usize>),
    EditAddress,
    AddressAncestor(u64, PathBuf),
    EditText(String),
    FilterText(u64, String),
    LeaveEditor(u64),
    Submit,
    Cancel,
    Action(Action),
    RowMenu(u64, u64, usize, POINT),
    RowMenuReady(
        Arc<()>,
        Result<Arc<crate::journal::RecyclePlan>, String>,
        bool,
    ),
    OperationDone(u64, Generation, bool, Arc<OperationResult>),
    RenameRejected(
        u64,
        Generation,
        Box<crate::journal::rename::Pending>,
        String,
        String,
    ),
    WindowReady(
        Option<(u64, Generation)>,
        Result<(), crate::window_transfer::TransferError>,
    ),
    ShellReady(
        u64,
        Generation,
        ShellUi,
        Arc<Result<shell::menu::Prepared, String>>,
    ),
    PrepareDrag(std::sync::Weak<file_drop::DragTicket>, u64, u64, usize),
    DragReady(
        std::sync::Weak<file_drop::DragTicket>,
        u64,
        u64,
        Arc<Result<shell::menu::Prepared, String>>,
    ),
    DropFiles(Transfer),
    DropDone(Arc<Outcome>),
    ReviewTransfer(Arc<crate::transfer::Plan>),
    ResolveTransfer(bool),
    ArchiveOptions(bool),
    PropertyAction(crate::properties::Action),
    PropertyReady(Arc<()>, Result<crate::properties::Info, String>),
    SecurityReady(Arc<()>, Result<crate::properties::Permissions, String>),
    PreviewReady(u64, Arc<crate::preview::Content>),
    Icons(Arc<Vec<(IconKey, Option<egui::ColorImage>)>>),
    Overlay(u64, Arc<crate::overlay::Pictures>, bool),
}

// 並べ替え結果と絞り込み結果を一緒に差し替え、異なる世代の混在を防ぐ。
#[derive(Default)]
pub struct ListOrder {
    tag_source: tag_sort::Source,
    pub sections: Vec<sections::Section>,
    grouping: sections::Settings,
    sorted: Arc<Vec<usize>>,
    pub visible: Arc<Vec<usize>>,
    totals: SelectionTotals,
    sort: Sort,
    files_first: bool,
    filter: String,
}

impl ListOrder {
    #[cfg(test)]
    fn new(
        entries: &[Entry],
        sorted: Arc<Vec<usize>>,
        sort: Sort,
        filter: String,
        cancelled: impl Fn() -> bool,
    ) -> Self {
        Self::build(entries, sorted, sort, filter, false, cancelled)
    }

    fn build(
        entries: &[Entry],
        mut sorted: Arc<Vec<usize>>,
        sort: Sort,
        filter: String,
        files_first: bool,
        cancelled: impl Fn() -> bool,
    ) -> Self {
        // フォルダーとファイルはそれぞれ整列済み。設定だけを変えた場合は
        // 2つの区間を入れ替えればよく、再列挙や全件の名前比較は不要。
        if let (Some(&first), Some(&last)) = (sorted.first(), sorted.last()) {
            let dirs_first = entries[first].directory;
            if dirs_first == files_first && dirs_first != entries[last].directory && !cancelled() {
                let boundary = sorted.partition_point(|&i| entries[i].directory == dirs_first);
                Arc::make_mut(&mut sorted).rotate_left(boundary);
            }
        }
        let visible = entries::filter_indices(entries, &sorted, &filter, &cancelled);
        // Ctrl+A の瞬間に全件を走査しないよう、表示対象の集計もワーカーで済ませる。
        let totals = SelectionTotals::from_rows(entries, &visible, cancelled);
        Self {
            tag_source: Default::default(),
            sections: Vec::new(),
            grouping: Default::default(),
            sorted,
            visible,
            totals,
            sort,
            files_first,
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
            self.totals = SelectionTotals::from_rows(entries, &self.visible, || false);
        }
        Some(index)
    }
}

// 「両方保持」などの確定後の名前を、再取得した一覧のインデックスへ変換する。
// 10万件あってもUIスレッドでは、完成済みの選択と先頭の位置を受け取るだけ。
struct TransferredRows {
    selected: Arc<Selection>,
    index: usize,
    position: usize,
}

impl TransferredRows {
    fn find(
        entries: &[Entry],
        order: &ListOrder,
        names: &HashSet<OsString>,
        task: &Task,
    ) -> Option<Self> {
        let mut selection = Selection::default();
        let mut first = None;
        for (position, &index) in order.visible.iter().enumerate() {
            if task.is_cancelled() {
                return None;
            }
            let entry = &entries[index];
            if names.contains(&entry.name) {
                first.get_or_insert((position, index));
                selection.toggle(index, entry);
            }
        }
        let (position, index) = first?;
        Some(Self {
            selected: Arc::new(selection),
            index,
            position,
        })
    }
}

// F5 では、貼り付け直後と違って先頭の選択行へスクロールしない。
// 主行と Shift の基点は、Ctrl で選択を外した行にも残るため別々に照合する。
#[derive(Clone, Default)]
struct RowState {
    selection: Arc<Selection>,
    cursor: Option<usize>,
    anchor: Option<usize>,
}

impl RowState {
    fn capture(tab: &Tab) -> Self {
        Self {
            selection: tab.selection.clone(),
            cursor: tab.cursor,
            anchor: tab.anchor,
        }
    }

    fn matches(&self, tab: &Tab) -> bool {
        Arc::ptr_eq(&self.selection, &tab.selection)
            && self.cursor == tab.cursor
            && self.anchor == tab.anchor
    }
}

struct RefreshedRows {
    before: RowState,
    after: RowState,
}

impl RefreshedRows {
    fn capture(tab: &Tab) -> impl FnOnce(&[Entry], &ListOrder, &Task) -> Option<Self> + use<> {
        let old = tab.entries.clone();
        let visible = tab.order.visible.clone();
        let before = RowState::capture(tab);
        move |entries, order, task| {
            let count = before.selection.count(visible.len());
            let mut after = RowState::default();
            if count == 0 && before.cursor.is_none() && before.anchor.is_none() {
                return Some(Self { before, after });
            }
            // 同じフォルダー内なので名前で照合できる。全選択でもパスや文字列を複製しない。
            let mut names = HashMap::with_capacity(count);
            for &i in visible.iter() {
                if task.is_cancelled() {
                    return None;
                }
                if before.selection.contains(i)
                    || before.cursor == Some(i)
                    || before.anchor == Some(i)
                {
                    names.insert(old[i].name.as_os_str(), i);
                }
            }
            // 全選択に近いときは、新しい一覧の集計から対象外の行だけを引く。
            // Ctrl+A 後に増えた行は除外し、10 万件全ての行番号を持つ集合も作らない。
            let mut selected = if count > order.visible.len() / 2 {
                Selection {
                    all: true,
                    totals: order.totals,
                    ..Default::default()
                }
            } else {
                Selection::default()
            };
            let mut first = None;
            // 同じ表記を優先し、見つからなかった名前だけ Windows の大文字小文字を無視して再照合。
            let mut folded = HashMap::new();
            for retry in [false, true] {
                if retry {
                    if names.is_empty() {
                        break;
                    }
                    for (&name, &index) in &names {
                        if task.is_cancelled() {
                            return None;
                        }
                        if let Some(text) = name.to_str() {
                            folded.insert(crate::interop::file::upper(text), index);
                        }
                    }
                }
                for &i in order.visible.iter() {
                    if task.is_cancelled() {
                        return None;
                    }
                    let entry = &entries[i];
                    let previous = if retry {
                        if folded.is_empty() {
                            break;
                        }
                        if selected.contains(i)
                            || after.cursor == Some(i)
                            || after.anchor == Some(i)
                        {
                            continue;
                        }
                        entry
                            .name
                            .to_str()
                            .and_then(|s| folded.remove(&crate::interop::file::upper(s)))
                    } else {
                        names.remove(entry.name.as_os_str())
                    };
                    let keep = previous.is_some_and(|row| before.selection.contains(row));
                    if selected.contains(i) != keep {
                        selected.toggle(i, entry);
                    }
                    let Some(previous) = previous else { continue };
                    if keep {
                        first.get_or_insert(i);
                    }
                    if before.cursor == Some(previous) {
                        after.cursor = Some(i);
                    }
                    if before.anchor == Some(previous) {
                        after.anchor = Some(i);
                    }
                }
            }
            after.selection = Arc::new(selected);
            after.cursor = after.cursor.or(first);
            after.anchor = after.anchor.or(after.cursor);
            Some(Self { before, after })
        }
    }
}

#[derive(Default)]
pub struct Loaded {
    watch: watch::Pending,
    entries: Arc<Vec<Entry>>,
    order: Arc<ListOrder>,
    reselect: Option<usize>,
    transferred: Option<TransferredRows>,
    refreshed: Option<RefreshedRows>,
    address_file: bool,
    enumerate: Duration,
    sort: Duration,
}

// タブとグループはそれぞれ番号を持つ。同じ番号でも取り違えないように区別する。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TabUnit {
    Single(u64),
    Group(u64),
}

/// 別ウィンドウのタブを受け取る直前に、受け側のタブ欄から決める挿入位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TabSlot {
    pub index: usize,
    pub group: Option<u64>,
}

pub enum PaneAction {
    Toggle,
    Move(TabUnit),
    Command { right: bool, input: String },
}

/// 1ペインの状態。タブの履歴と一覧は独立させ、保存先は左右で共有する。
pub struct Explorer {
    watcher: watch::Watcher,
    startup: Option<(u64, Generation, Workers)>,
    pub completion: commands::Completion,
    pub pane_action: Option<PaneAction>,
    pub restored_split: Option<(crate::session::Split, Option<Box<Prefetch>>)>,
    column_version: u64,
    last_width_visit: Option<(u64, u64)>,
    typing: TypeAhead,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub tab_history: crate::tab_history::TabHistory,
    pub groups: groups::Groups,
    pub group_editor: Option<view::groups::Editor>,
    redirects: HashMap<u64, Tab>,
    pub vertical: bool,
    pub tab_width: u16,
    pub tab_scroll: f32,
    next_tab: u64,
    // 左右で閉じた順番と復元中の状態だけを共有する。選択履歴は各ペインに残す。
    closed: std::rc::Rc<std::cell::RefCell<ClosedTabs>>,
    right_pane: bool,
    pub places_dirty: bool,
    places_loading: bool,
    pub places: Arc<(Vec<Place>, Vec<Place>)>,
    pub tree: std::collections::HashMap<PathBuf, TreeState>,
    pub pane: bool,
    pub edit: Option<Edit>,
    // パスの移動に失敗したときだけ再編集する。移動先のタブと読み込み世代も照合する。
    address_retry: Option<(u64, Generation, String)>,
    pub(crate) rename_delay: rename_delay::Delay,
    rename_follow: rename_follow::Follow,
    rename_hint: Option<RenameTarget>,
    edit_id: u64,
    pending_row_menu: Option<recycle::PendingMenu>,
    pub busy: bool,
    pub transfer_progress: Option<Arc<shell::TransferProgress>>,
    pub transfer_report: Option<(String, Arc<crate::transfer::IssueReport>)>,
    transfer_target: Option<paste_wait::Target>,
    journal: crate::journal::History,
    pub note: String,
    pub restore_warning: Option<String>,
    initial: Option<PathBuf>,
    pub probe: Probe,
    pub icons: IconCache,
    pub preview: crate::preview::Preview,
    pub columns: Settings,
    store: Option<std::rc::Rc<Store>>,
    waiting_session: bool,
    waiting_preferences: bool,
    save_session_on_close: bool,
    pub can_repair_session: bool,
    pub repair_requested: bool,
    pub session_protected: bool,
    pub export_requested: bool,
    pub library: Arc<Library>,
    pub tags: Arc<Tags>,
    pub tag_view: Option<tag_view::Results>,
    pub tag_dialog: Option<view::tags::Dialog>,
    pub review: Option<crate::transfer::Review>,
    pub command_prompt: Option<Arc<commands::CommandPrompt>>,
    pub sort_dialog: Option<view::sort_file::Dialog>,
    pub archive: Option<Arc<crate::archive::Job>>,
    pub archive_options: Option<crate::archive::Options>,
    pub properties: Option<crate::properties::Dialog>,
    last_space: Option<(u64, PathBuf, Instant)>,
    pub favorites: Option<view::favorites::Dialog>,
    pub preferences: Preferences,
    // 保存済みの次回起動言語と、このウィンドウで現在表示している言語を分ける。
    pub display_language: crate::language::Language,
    pub background: crate::background::Background,
    pub options: Option<view::preferences::Dialog>,
    pub library_ready: bool,
    recent_files: home_history::Recent,
    recent_folders: home_history::Recent,
    pub columns_loading: bool,
}

/// 画面に現れた種類だけをまとめて取得し、登録済みのテクスチャを使い回す。
#[derive(Default)]
pub struct IconCache {
    pub cut: cut::Snapshot,
    pub overlays: crate::overlay::Cache,
    entries: HashMap<IconKey, Option<egui::TextureHandle>>,
    pending: Vec<IconKey>,
    loading: bool,
}

impl IconCache {
    pub fn image(&mut self, entry: &Entry) -> Option<egui::TextureId> {
        self.by_key(IconKey::for_entry(entry))
    }

    /// 競合一覧でも拡張子だけを渡す。共有先や実行ファイル自体は開かない。
    pub(crate) fn file_image(&mut self, path: &Path) -> Option<egui::TextureId> {
        let suffix = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_uppercase();
        self.by_key(IconKey::Extension(suffix))
    }

    fn by_key(&mut self, key: IconKey) -> Option<egui::TextureId> {
        if let Some(image) = self.entries.get(&key) {
            return image.as_ref().map(|tex| tex.id());
        }
        if self.entries.len() < 128 {
            self.entries.insert(key.clone(), None);
            self.pending.push(key);
        }
        None
    }
}

/// 性能測定用の記録。出力先を指定した起動で有効になる。
pub struct Probe {
    pub path: Option<PathBuf>,
    pub start: Instant,
    pub rows: u64,
    pub benchmark: bool,
    pub measure_frames: bool,
    pub published: Option<Instant>,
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

enum RenameTarget {
    Folder(crate::journal::rename::Hint),
    Tagged(tag_view::Rename),
}

pub enum EditKind {
    Command,
    Filter,
    Address,
    Rename(PathBuf),
    Recycle(recycle::Prompt),
    Permanent(permanent::Prompt),
    DeleteFailure,
}

pub struct Edit {
    pub id: u64,
    pub kind: EditKind,
    pub text: String,
}

// 実行中の条件を覚えておく。同じ要求が届いたとき、進行中の仕事をやり直さずに済む。
#[derive(PartialEq)]
struct OrderRequest {
    tag_source: tag_sort::Source,
    sort: Sort,
    files_first: bool,
    filter: String,
    grouping: sections::Settings,
}

/// タブごとに現在のフォルダー、ファイル一覧、並び順、選択状態を保持する。
pub struct Tab {
    tag_source: tag_sort::Source,
    watch: watch::Subscription,
    pub preview: Option<f32>,
    pending_view: Option<crate::session::ViewState>,
    pub bin: Option<Box<view::recycle::Dialog>>,
    pub network: Option<crate::network::Browser>,
    pending_server: Option<Box<(u64, crate::network::Browser)>>,
    pub mode: view::grid::Mode,
    grouping: sections::Settings,
    pub id: u64,
    pub group: Option<u64>,
    pub locked: bool,
    pub history: History,
    pub entries: Arc<Vec<Entry>>,
    // ファイルの情報はそのままに、表示順だけを entries 内の位置の並びで表す。
    pub order: Arc<ListOrder>,
    pub filter: String,
    // 列挙の間に入力した最新の条件を、結果の到着後にだけ適用する。
    filter_during_load: bool,
    select_first: bool,
    pub sort: Sort,
    pub dataset: u64,
    pub order_revision: u64,
    pub offset: f32,
    pub horizontal_offset: f32,
    pub folder_key: u64,
    pub font_size: f32,
    density: Density,
    explorer_order: bool,
    pub reveal_position: Option<usize>,
    pub cursor: Option<usize>,
    pub section_focus: Option<sections::Focus>,
    pub row_focus: bool,
    pub selection: Arc<Selection>,
    pub loading: bool,
    pub error: Option<String>,
    pub pending_path: Option<PathBuf>,
    pending_paste: Option<paste_wait::Pending>,
    deferred: bool,
    pub timing: Option<(Duration, Duration)>,
    pub request: Generation,
    sort_request: Generation,
    pending: Option<Destination>,
    load_task: Option<Task>,
    sort_task: Option<(Task, Arc<OrderRequest>)>,
    anchor: Option<usize>,
    last_click: Option<(usize, RowClick)>,
    last_blank_click: Option<((f64, f64), Instant)>,
}

// 閉じた後に必要なのは場所と表示条件だけ。大量のファイル情報や画面部品は残さない。
struct ClosedTab {
    right: bool,
    view: crate::session::ViewState,
    font_size: f32,
    density: Density,
    mode: view::grid::Mode,
    id: u64,
    group: Option<u64>,
    locked: bool,
    index: usize,
    history: History,
    sort: Sort,
    filter: String,
    scope: sections::Scope,
}

#[derive(Default)]
struct ClosedTabs {
    recent: Vec<ClosedTab>,
    // 開いたままのタブ番号は左右で重複する。履歴にはウィンドウ単位の番号を発行する。
    serial: u64,
    paired: bool,
    prune: bool,
    loading_right: bool,
    ready: Option<RestoredTab>,
    // 読み込み中に別のタブが閉じられると履歴の順番が変わるため、位置ではなくIDで探す。
    restoring: Option<(u64, Tab)>,
}

// 列挙中に分割を解除することもあるので、挿入先と選択は読み込み成功後に確定する。
pub(crate) struct RestoredTab {
    pub(crate) right: bool,
    index: usize,
    tab: Tab,
}

impl ClosedTabs {
    const LIMIT: usize = 20;

    fn record(&mut self, mut tab: Tab, index: usize, right: bool) {
        tab.cancel_tasks();
        let view = tab.view_state();
        // 初めての読み込みが完了する前に閉じた場合だけ、移動先を記録する。
        if tab.history.location().is_none() {
            let Some(path) = tab.pending_path else { return };
            tab.history.visit(path);
        }
        self.serial = self.serial.wrapping_add(1);
        self.recent.insert(
            0,
            ClosedTab {
                right,
                view,
                font_size: tab.font_size,
                density: tab.density,
                mode: tab.mode,
                id: self.serial,
                locked: tab.locked,
                group: tab.group,
                index,
                history: tab.history,
                sort: tab.sort,
                filter: tab.filter,
                scope: tab.grouping.scope,
            },
        );
        if self.recent.len() > Self::LIMIT {
            self.prune = true;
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
        if self.restoring.is_some() || self.ready.is_some() {
            return None;
        }
        let entry = self.recent.iter().find(|entry| entry.id == closed_id)?;
        // 古いタブへの読み込み結果が届いても混ざらないよう、新しいIDを割り当てる。
        let mut tab = Tab::new(new_id);
        tab.locked = entry.locked;
        tab.group = entry.group;
        tab.history.visit(entry.history.location()?.to_owned());
        tab.sort = entry.sort;
        tab.mode = entry.mode;
        tab.font_size = entry.font_size;
        tab.density = entry.density;
        tab.restore_view(entry.view);
        tab.filter.clone_from(&entry.filter);
        tab.grouping.scope = entry.scope;
        Some(&mut self.restoring.insert((closed_id, tab)).1)
    }

    fn finish(
        &mut self,
        id: u64,
        ticket: u64,
        value: &io::Result<Loaded>,
    ) -> Result<Option<RestoredTab>, String> {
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
            return Err(crate::language::fill(
                "タブを復元できませんでした（{0}）",
                error,
            ));
        }
        tab.receive(ticket, value);
        let Some(position) = self.recent.iter().position(|entry| entry.id == closed_id) else {
            return Ok(None);
        };
        let entry = self.recent.remove(position);
        tab.history = entry.history;
        // 復元の読み込み中にグループを解除した可能性がある。
        tab.group = entry.group;
        Ok(Some(RestoredTab {
            right: entry.right,
            index: entry.index,
            tab,
        }))
    }
}

// 全選択からの部分解除でも、選択中のファイルだけを合計する。
// フォルダーの中は調べない。合計は単一ファイルの上限を超え得るので u128 を使う。
#[derive(Clone, Copy, Default)]
struct SelectionTotals {
    files: usize,
    archives: usize,
    bytes: u128,
    index_xor: usize,
}

impl SelectionTotals {
    fn from_rows(entries: &[Entry], rows: &[usize], cancelled: impl Fn() -> bool) -> Self {
        let mut totals = Self::default();
        for chunk in rows.chunks(1024) {
            if cancelled() {
                break;
            }
            for &index in chunk {
                totals.change(index, &entries[index], true);
            }
        }
        totals
    }

    fn change(&mut self, index: usize, entry: &Entry, add: bool) {
        // 同じ番号を2回 XOR すると打ち消し合う。選択が1件に戻ったとき、
        // 全件を探し直さず残った1件の番号をそのまま使える。
        self.index_xor ^= index;
        if !entry.directory {
            // メニュー表示時にネットワークやクラウドのファイルは開かない。
            // 空 ZIP の終端レコードと 7z の固定ヘッダーに足りるかだけを先に確認。
            // 分割書庫はヘッダー自体が次の片に続く場合がある。
            let archive = usize::from(match entry.extension() {
                "ZIP" => entry.size >= 22,
                "7Z" => entry.size >= sevenz_rust2::SIGNATURE_HEADER_SIZE,
                "001" if entry.size > 0 => Path::new(&entry.name)
                    .file_stem()
                    .and_then(|stem| Path::new(stem).extension())
                    .is_some_and(|ext| {
                        ext.eq_ignore_ascii_case("zip") || ext.eq_ignore_ascii_case("7z")
                    }),
                _ => false,
            });
            if add {
                self.archives += archive;
                self.files += 1;
                self.bytes += u128::from(entry.size);
            } else {
                self.archives -= archive;
                self.files -= 1;
                self.bytes -= u128::from(entry.size);
            }
        }
    }
}

/// 通常は選択した行番号だけを保存する。全選択中は除外した行番号だけを保存する。
#[derive(Clone, Default)]
pub struct Selection {
    all: bool,
    exceptions: HashSet<usize>,
    totals: SelectionTotals,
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
    pub fn file_bytes(&self) -> Option<u128> {
        (self.totals.files != 0).then_some(self.totals.bytes)
    }
    fn toggle(&mut self, index: usize, entry: &Entry) {
        self.totals.change(index, entry, !self.contains(index));
        if !self.exceptions.remove(&index) {
            self.exceptions.insert(index);
        }
    }
}

/// ファイル操作を始めた時点の選択。フルパスの組み立てはバックグラウンド処理で行う。
#[derive(Clone)]
pub struct SelectedPaths {
    parent: PathBuf,
    entries: Arc<Vec<Entry>>,
    order: Arc<Vec<usize>>,
    selection: Arc<Selection>,
}

impl SelectedPaths {
    pub(crate) fn archive_base(&self) -> &Path {
        &self.parent
    }

    pub(crate) fn tag_counts(
        &self,
        tags: &crate::tags::Tags,
    ) -> (usize, std::collections::BTreeMap<u64, usize>) {
        let count = self.selection.count(self.order.len());
        // 非表示行がないときは選択した行だけに直接アクセスする。
        let counts = if !self.selection.all && self.order.len() == self.entries.len() {
            let names = self
                .selection
                .exceptions
                .iter()
                .filter_map(|&i| self.entries.get(i).map(|entry| entry.name.as_os_str()));
            tags.menu_counts(&self.parent, names)
        } else {
            tags.menu_counts(
                &self.parent,
                self.rows().map(|entry| entry.name.as_os_str()),
            )
        };
        (count, counts)
    }

    pub(crate) fn tag_targets_present(&self) -> bool {
        // 設定スレッドのトランザクション開始前に、選択していた項目がまだあるか調べる。
        self.rows().all(|entry| {
            self.parent
                .join(&entry.name)
                .metadata()
                .is_ok_and(|current| current.is_dir() == entry.directory)
        })
    }

    pub(crate) fn same_selection(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.selection, &other.selection)
            && Arc::ptr_eq(&self.entries, &other.entries)
            && Arc::ptr_eq(&self.order, &other.order)
            && self.parent == other.parent
    }

    pub fn only_archives(&self) -> bool {
        // 右クリックのたびに10万件を走査せず、選択時の集計結果を使う。
        let count = self.selection.count(self.order.len());
        count > 0 && self.selection.totals.archives == count
    }
    fn rows(&self) -> impl Iterator<Item = &Entry> {
        // 全選択でも絞り込みで隠れた項目にはファイル操作を行わない。
        self.order
            .iter()
            .filter(|&&index| self.selection.contains(index))
            .map(|&index| &self.entries[index])
    }

    pub fn collect(self) -> Vec<PathBuf> {
        self.rows()
            .map(|entry| self.parent.join(&entry.name))
            .collect()
    }
}

impl Tab {
    fn scroll_columns(&mut self, direction: i8) {
        // 明細は行選択を動かさず横へ。右端は描画時の ScrollArea が制限する。
        self.horizontal_offset = (self.horizontal_offset + 40. * f32::from(direction)).max(0.);
    }

    pub(crate) fn view_state(&self) -> crate::session::ViewState {
        let mut state = self
            .pending_view
            .unwrap_or_else(|| crate::session::ViewState {
                preview: self.preview,
                x: self.horizontal_offset,
                y: self.offset,
                by: (self.order_revision != 0 && self.history.current().is_some())
                    .then_some(self.grouping.by),
            });
        state.preview = self.preview;
        state
    }

    fn restore_view(&mut self, state: crate::session::ViewState) {
        self.preview = state.preview;
        // 空の一覧を描画するとスクロール位置が0に補正されるため、読み込み完了まで待つ。
        self.pending_view = self.history.current().is_some().then_some(state);
    }

    fn new(id: u64) -> Self {
        Self {
            tag_source: Default::default(),
            watch: Default::default(),
            locked: false,
            preview: None,
            pending_view: None,
            bin: None,
            network: None,
            pending_server: None,
            mode: Default::default(),
            grouping: Default::default(),
            group: None,
            id,
            history: History::default(),
            entries: Arc::default(),
            order: Arc::default(),
            filter: String::new(),
            filter_during_load: false,
            select_first: false,
            sort: Sort::default(),
            request: Generation::default(),
            sort_request: Generation::default(),
            pending: None,
            pending_path: None,
            pending_paste: None,
            deferred: false,
            load_task: None,
            sort_task: None,
            offset: 0.0,
            horizontal_offset: 0.0,
            folder_key: 0,
            font_size: Density::default().sizes().1,
            density: Density::default(),
            explorer_order: false,
            reveal_position: None,
            cursor: None,
            section_focus: None,
            row_focus: false,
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
    fn load(&mut self, target: Destination, context: &Workers) {
        let restoring = self.deferred;
        self.deferred = false;
        let path = match &target {
            Destination::Visit(path)
            | Destination::Address(path)
            | Destination::BackToParent(path) => Some(path.as_path()),
            Destination::Step(Direction::Back) => self.history.back(),
            Destination::Step(Direction::Forward) => self.history.forward(),
            Destination::Refresh
            | Destination::Reconcile
            | Destination::Paste(..)
            | Destination::Reveal(_) => self.history.location(),
        };
        let Some(path) = path.map(Path::to_path_buf) else {
            return;
        };
        let previous = self.history.current();
        if previous != Some(&path) {
            self.pending_view = None;
        }
        let saved_by = self.pending_view.and_then(|state| state.by);
        let grouping = (!restoring && previous == Some(&path) && self.order_revision != 0)
            .then(|| self.grouping.clone());
        let details = self.mode == view::grid::Mode::Details;
        let hide_hidden = self.grouping.hide_hidden;
        let scope = self.filter_scope();
        let address = matches!(target, Destination::Address(_));
        let reveal = matches!(target, Destination::Reveal(_));
        let renamed = matches!(target, Destination::Reveal(ItemChange::Renamed(..)));
        self.filter_during_load = false;
        // 完全削除中にユーザーが選び直した行や、削除できずに残った行を名前で引き継ぐ。
        let preserve =
            matches!(target, Destination::Reconcile).then(|| self.selected_paths(path.clone()));
        let refresh = (matches!(target, Destination::Refresh)
            && previous.is_some()
            && !restoring
            && self.pending_view.is_none())
        .then(|| RefreshedRows::capture(self));
        let transferred = match &target {
            Destination::Reveal(ItemChange::Transferred(names)) | Destination::Paste(names, _) => {
                Some(names.clone())
            }
            _ => None,
        };
        let reselect = match &target {
            Destination::Address(_) => None,
            Destination::Reveal(ItemChange::Published(name)) => Some(name.clone()),
            Destination::Reveal(
                ItemChange::Created { name, .. } | ItemChange::Renamed(_, name, _),
            ) => Some(name.clone()),
            _ => previous
                .filter(|old| old.parent() == Some(&path))
                .and_then(Path::file_name)
                .map(OsString::from),
        };
        // 同じ場所の更新では既存の通知を使い、二重に監視しない。
        let start_watch = previous != Some(&path) || !self.watch.active();
        // WPF 版と同じく、通常フォルダー間の移動ではタブの絞り込みを維持する。
        // ホームやタグなど絞り込み欄のない画面からは、見えない条件を持ち込まない。
        let filter = if previous.is_some() {
            self.filter.clone()
        } else {
            String::new()
        };
        self.select_first = address;
        self.pending_path = Some(path.clone());
        self.pending_paste = None;
        self.last_blank_click = None;
        self.pending = Some(target);
        self.loading = true;
        self.error = None;
        self.cancel_tasks();
        self.sort_request.advance();
        let ticket = self.request.advance();
        let special = fast_explorer::navigation::virtual_place(&path);
        if matches!(special, Some(Virtual::Network | Virtual::Server)) {
            // ルートもPC直下も、探索中は元の一覧を保ち、戻るで中止できるようにする。
            let refresh = matches!(self.pending, Some(Destination::Refresh)) && !restoring;
            let browser = crate::network::Browser::open(&path, refresh, self.network.as_mut());
            self.show_or_wait_for_network(ticket, &path, browser, context);
            return;
        }
        if path.as_os_str().is_empty() || special.is_some() {
            // 仮想フォルダーでは履歴だけを先に切り替え、Shellの列挙結果は後で受け取る。
            self.receive(ticket, &Ok(Loaded::default()));
            self.timing = None;
            if special == Some(Virtual::RecycleBin) {
                let bin = self.bin.get_or_insert_with(Default::default);
                bin.set_explorer_order(self.explorer_order);
                bin.start(context, false);
            }
            return;
        }
        let id = self.id;
        let sort = self.sort;
        let explorer_order = self.explorer_order;
        let restoring_view = restoring || self.pending_view.is_some();
        let tag_source = self.tag_source.clone();
        self.load_task = Some(network_load::submit(
            context,
            id,
            ticket,
            network_load::limit(&path),
            move |token| {
                let start = Instant::now();
                // パスを直接入力したときだけファイルかどうかを確認する。
                // ファイルなら親フォルダーと対象行を表示し、自動では実行しない。
                let mut path = path;
                let address_file = address && path.is_file();
                let reselect = if address_file {
                    let name = path.file_name().map(OsString::from);
                    path.pop();
                    name
                } else {
                    reselect
                };
                let watch = if start_watch && !token.is_cancelled() {
                    watch::Pending::start(&path)
                } else {
                    watch::Pending::default()
                };
                let result = entries::enumerate(&path, ENUMERATION, || token.is_cancelled()).map(
                    |entries| {
                        let enumerate = start.elapsed();
                        // 既知のフォルダーの照合は列挙ワーカーで一度だけ行う。
                        // 保存順の復元や更新では元の指定を保ち、二度目のソートを避ける。
                        let downloads = grouping
                            .as_ref()
                            .map_or_else(|| shell::is_downloads(&path), |g| g.downloads);
                        let sort = sections::opening_sort(
                            sort,
                            downloads,
                            restoring_view || grouping.is_some(),
                        );
                        let files_first = explorer_order && sort.descending;
                        let start = Instant::now();
                        let order = if token.is_cancelled() {
                            Vec::new()
                        } else {
                            tag_source.sort(&entries, sort, &path, &token)
                        };
                        let sort_time = start.elapsed();
                        let mut order = ListOrder::build(
                            &entries,
                            Arc::new(order),
                            sort,
                            filter,
                            files_first,
                            || token.is_cancelled(),
                        );
                        if sort.column == Column::Tags {
                            order.tag_source = tag_source;
                        }
                        let reselect = reselect.and_then(|name| {
                            // 改名で条件から外れた場合は、他の行まで表示し直さない。
                            if renamed
                                && !order.filter.is_empty()
                                && !order.visible.iter().any(|&i| entries[i].name == name)
                            {
                                return None;
                            }
                            order.find_item(&entries, &name, reveal || address_file)
                        });
                        let mut grouping = grouping.unwrap_or_else(|| sections::Settings {
                            downloads,
                            hide_hidden,
                            scope,
                            by: if !details {
                                sections::By::None
                            } else {
                                saved_by.unwrap_or(if downloads {
                                    sections::By::Date
                                } else {
                                    sections::By::None
                                })
                            },
                            ..Default::default()
                        });
                        if let Some(index) = reselect
                            && (reveal || address_file)
                        {
                            if entries[index].hidden {
                                grouping.hide_hidden = false;
                            }
                            if !grouping.scope.accepts(&entries[index]) {
                                grouping.scope = sections::Scope::All;
                            }
                        }
                        let reselect = reselect.filter(|&i| grouping.includes(&entries[i]));
                        order.group(&entries, grouping, reselect, || token.is_cancelled());
                        let transferred = transferred
                            .or_else(|| {
                                preserve.map(|old| {
                                    Arc::new(old.rows().map(|entry| entry.name.clone()).collect())
                                })
                            })
                            .and_then(|names| {
                                TransferredRows::find(&entries, &order, &names, &token)
                            });
                        Loaded {
                            watch,
                            transferred,
                            refreshed: refresh
                                .and_then(|restore| restore(&entries, &order, &token)),
                            address_file,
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
        ));
    }

    fn accepts_operation(&self, id: u64, generation: Generation) -> bool {
        self.id == id && self.request == generation && !self.loading
    }

    fn cancel_tasks(&mut self) {
        self.pending_server = None;
        if let Some(task) = self.load_task.take() {
            task.cancel();
        }
        if let Some((task, _)) = self.sort_task.take() {
            task.cancel();
        }
    }

    // F5 の待機中に Esc や Ctrl+A で選び直した場合、古い選択は使わない。
    // 列挙・ソート済みの結果と監視ハンドルを引き継ぎ、選択の照合だけをやり直す。
    fn refresh_selection_changed(
        &mut self,
        ticket: u64,
        result: &mut Arc<io::Result<Loaded>>,
        context: &Workers,
    ) -> bool {
        if !self.request.accepts(ticket) {
            return false;
        }
        let Ok(data) = result.as_ref() else {
            return false;
        };
        match &self.pending {
            Some(Destination::Refresh)
                if data
                    .refreshed
                    .as_ref()
                    .is_some_and(|rows| !rows.before.matches(self)) => {}
            // 貼り付け後の再読込中に選び直した場合も、F5 と同じ照合で新しい選択を優先する。
            Some(Destination::Paste(_, before))
                if data.transferred.is_none()
                    || !before.as_ref().is_some_and(|rows| rows.matches(self)) =>
            {
                self.pending = Some(Destination::Refresh);
            }
            _ => return false,
        }
        let Some(Ok(data)) = Arc::get_mut(result) else {
            self.load(Destination::Refresh, context);
            return true;
        };
        let mut data = std::mem::take(data);
        data.transferred = None;
        let restore = RefreshedRows::capture(self);
        let id = self.id;
        let ticket = self.request.advance();
        self.load_task = Some(network_load::submit(
            context,
            id,
            ticket,
            None,
            move |task| {
                data.refreshed = restore(&data.entries, &data.order, &task);
                Message::Loaded(id, ticket, Arc::new(Ok(data)))
            },
        ));
        true
    }

    // 新規作成した項目が見つかった場合だけ、名前編集の対象パスを返す。
    fn receive(&mut self, ticket: u64, value: &io::Result<Loaded>) -> Option<PathBuf> {
        // 短時間に別のフォルダーへ移動すると、古い読み込みが後から届くことがある。
        if !self.request.accepts(ticket) {
            return None;
        }
        let pending = self.pending.take()?;
        let server = self.pending_server.take();
        let created = matches!(
            pending,
            Destination::Reveal(ItemChange::Created { rename: true, .. })
        );
        let view = self.pending_view.take();
        let select_first = std::mem::take(&mut self.select_first);
        self.load_task = None;
        self.loading = false;
        self.pending_path = None;
        match value {
            Ok(data) => {
                // 読み込みが成功してから履歴と一覧を切り替える。失敗時は元の一覧にエラーを添える。
                let moved = match pending {
                    Destination::Visit(mut path) | Destination::Address(mut path) => {
                        if data.address_file {
                            path.pop();
                        }
                        let changed = self
                            .history
                            .location()
                            .is_none_or(|old| !same_location(old, &path));
                        self.history.visit(path);
                        changed
                    }
                    Destination::Step(direction) => {
                        self.history.step(direction);
                        true
                    }
                    Destination::BackToParent(parent) => {
                        self.history.back_to_parent(parent);
                        true
                    }
                    Destination::Refresh
                    | Destination::Reconcile
                    | Destination::Paste(..)
                    | Destination::Reveal(_) => false,
                };
                if moved {
                    self.watch = Default::default();
                    self.bin = None;
                    self.network = None;
                    self.offset = 0.0;
                    self.horizontal_offset = 0.0;
                    self.dataset = self.dataset.wrapping_add(1);
                }
                self.watch.adopt(&data.watch);
                if let Some(server) = server {
                    self.network = Some(server.1);
                }
                self.folder_key = self
                    .history
                    .current()
                    .map(columns::folder_key)
                    .unwrap_or_default();
                self.entries = Arc::clone(&data.entries);
                if data.order.grouping.downloads {
                    self.sort = data.order.sort;
                }
                self.clear_list_focus();
                self.set_order(&data.order);
                if !moved && let Some(state) = view {
                    self.offset = state.y;
                    self.horizontal_offset = state.x;
                }
                self.timing = Some((data.enumerate, data.sort));
                self.selection = Arc::default();
                self.anchor = None;
                self.cursor = None;
                self.reveal_position = None;
                self.last_click = None;
                if let Some(rows) = &data.refreshed {
                    self.selection = rows.after.selection.clone();
                    self.cursor = rows.after.cursor;
                    self.anchor = rows.after.anchor;
                } else if let Some(rows) = &data.transferred {
                    self.selection = rows.selected.clone();
                    self.anchor = Some(rows.index);
                    self.cursor = Some(rows.index);
                    self.reveal_position = Some(rows.position);
                } else if let Some(index) = data.reselect {
                    self.select(index, false, false);
                    self.reveal_position = self.order.visible.iter().position(|&i| i == index);
                    if created {
                        return self.path(index);
                    }
                } else if select_first {
                    self.select_top();
                }
            }
            Err(error) => {
                self.filter.clone_from(&self.order.filter);
                self.grouping.clone_from(&self.order.grouping);
                self.sort = self.order.sort;
                self.error = Some(commands::load_error(Some(&pending), error));
            }
        }
        None
    }

    fn set_order(&mut self, order: &Arc<ListOrder>) {
        self.reveal_position = None;
        let changed = self.order.filter != order.filter
            || self.order.grouping.scope != order.grouping.scope
            || self.order.grouping.by != order.grouping.by;
        if changed {
            self.clear_list_focus();
        }
        if self.order.filter != order.filter || self.order.grouping != order.grouping {
            self.selection = Arc::default();
            self.anchor = None;
            // 見出しの開閉だけなら、その見出しより上の行は変わらない。
            // 末尾を折りたたんだときはScrollAreaが新しい末尾まで補正する。
            if changed {
                self.offset = 0.0;
            }
            self.cursor = None;
            self.last_click = None;
            self.last_blank_click = None;
            self.dataset = self.dataset.wrapping_add(1);
        }
        self.filter.clone_from(&order.filter);
        self.grouping.clone_from(&order.grouping);
        self.order = Arc::clone(order);
        self.invalidate_order();
        self.restore_section_focus();
        if self.select_first {
            self.select_first = false;
            self.select_top();
        }
    }

    fn select_top(&mut self) {
        if let Some(&first) = self.order.visible.first() {
            self.select(first, false, false);
            self.reveal_position = Some(0);
        }
    }

    pub fn filter_scope(&self) -> sections::Scope {
        if self.history.current().is_some() {
            self.grouping.scope
        } else {
            sections::Scope::All
        }
    }

    pub fn has_filter(&self) -> bool {
        !self.filter.trim().is_empty() || self.filter_scope() != sections::Scope::All
    }

    pub fn filtering(&self) -> bool {
        self.filter != self.order.filter || self.grouping != self.order.grouping
    }

    fn invalidate_order(&mut self) {
        self.order_revision = self.order_revision.wrapping_add(1);
    }

    fn files_first(&self) -> bool {
        self.explorer_order && self.sort.descending
    }

    fn request_order(&mut self, context: &Workers) {
        let request = OrderRequest {
            tag_source: self.sort_source(),
            sort: self.sort,
            files_first: self.files_first(),
            filter: self.filter.clone(),
            grouping: self.grouping.clone(),
        };
        if self
            .sort_task
            .as_ref()
            .is_some_and(|(_, pending)| **pending == request)
        {
            return;
        }
        if let Some((task, _)) = self.sort_task.take() {
            task.cancel();
        }
        // すぐに元の順序へ戻した場合も、受信待ちの古い結果は必ず無効にする。
        let ticket = self.sort_request.advance();
        if self.order.sort == request.sort
            && self.order.tag_source == request.tag_source
            && self.order.files_first == request.files_first
            && self.order.filter == request.filter
            && self.order.grouping == request.grouping
            && self.order.sorted.len() == self.entries.len()
        {
            if self.select_first {
                self.select_first = false;
                self.select_top();
            }
            return;
        }
        let id = self.id;
        let entries = Arc::clone(&self.entries);
        let sort = request.sort;
        let cached = (self.order.sort.column == sort.column
            && self.order.tag_source == request.tag_source
            && self.order.sorted.len() == entries.len())
        .then(|| (Arc::clone(&self.order.sorted), self.order.sort == sort));
        let parent = if sort.column == Column::Tags && cached.is_none() {
            self.history
                .current()
                .map(Path::to_owned)
                .unwrap_or_default()
        } else {
            PathBuf::new()
        };
        let pending = Arc::new(request);
        let request = pending.clone();
        let restore = ((self.order.filter != request.filter
            || self.order.grouping.scope != request.grouping.scope)
            && self.order.grouping.by == request.grouping.by
            && self.order.grouping.hide_hidden == request.grouping.hide_hidden
            && self.order.grouping.folded == request.grouping.folded
            && !self.select_first)
            .then(|| filtered_selection::Restored::prepare(self));
        let task = context.submit(
            move |token| {
                // 絞り込みだけなら共有、向きだけなら区間ごとに反転、別の列なら比較し直す。
                let sorted = match cached {
                    Some((indices, true)) => indices,
                    Some((indices, false)) => {
                        Arc::new(entries::reverse_sections(&entries, &indices))
                    }
                    None => Arc::new(request.tag_source.sort(&entries, sort, &parent, &token)),
                };
                let mut order = ListOrder::build(
                    &entries,
                    sorted,
                    sort,
                    request.filter.clone(),
                    request.files_first,
                    || token.is_cancelled(),
                );
                order.tag_source = request.tag_source.clone();
                order.group(&entries, request.grouping.clone(), None, || {
                    token.is_cancelled()
                });
                let rows = restore.and_then(|prepare| prepare(&order, &entries, &token));
                Message::Sorted(id, ticket, Some(Arc::new(order)), rows.map(Arc::new))
            },
            Message::Sorted(id, ticket, None, None),
        );
        self.sort_task = Some((task, pending));
    }

    fn columns_changed(
        &mut self,
        previous: columns::Layout,
        current: columns::Layout,
        context: &Workers,
    ) {
        // ユーザーが現在の並べ替え列を隠したときだけ、名前順に戻す。
        if previous.visible(self.sort.column)
            && !current.visible(self.sort.column)
            && self.history.special().is_none()
        {
            self.sort = Sort::default();
            if !self.loading {
                self.request_order(context);
            }
        }
    }

    // 余白のメニューからは非表示の列も選べる。更新・再起動でその順序を解除しない。
    fn ensure_order(&mut self, context: &Workers) {
        if self.history.special().is_none()
            && !self.loading
            && self.sort_task.is_none()
            && (self.order.files_first != self.files_first()
                || self.sort != self.order.sort
                || self.order.tag_source != self.sort_source())
        {
            self.request_order(context);
        }
    }

    fn set_density(&mut self, density: Density) {
        if self.density != density {
            let old = self.row_height();
            self.density = density;
            self.font_size = density.sizes().1;
            self.offset *= self.row_height() / old;
        }
    }

    pub fn icon_side(&self) -> f32 {
        let (_, font, icon) = self.density.sizes();
        (icon * self.font_size / font).round().clamp(12.0, 40.0)
    }

    pub fn row_height(&self) -> f32 {
        let (height, font, _) = self.density.sizes();
        (height * self.font_size / font).round()
    }

    fn zoom(&mut self, direction: i8) {
        let old_height = self.row_height();
        // WPF版と同じ増減率と上限。拡大後も画面上端の項目を維持する。
        self.font_size = match direction {
            0 => self.density.sizes().1,
            1.. => (self.font_size * 1.1).min(24.0),
            _ => (self.font_size * 0.9).max(8.0),
        };
        self.offset *= self.row_height() / old_height;
    }

    pub fn single_index(&self) -> Option<usize> {
        (self.selection.count(self.order.visible.len()) == 1)
            .then_some(self.selection.totals.index_xor)
    }

    pub fn single_path(&self) -> Option<PathBuf> {
        self.path(self.single_index()?)
    }

    fn select_all(&mut self) {
        self.selection = Arc::new(Selection {
            all: true,
            totals: self.order.totals,
            ..Default::default()
        });
    }

    // 矩形とShiftクリックは、並べ替え・絞り込み後の表示位置を使う。
    // 元の一覧で隣り合わない項目もあるので、visibleを通して番号を戻す。
    fn add_rows(&mut self, rows: std::ops::Range<usize>) {
        if rows.len() == self.order.visible.len() {
            self.select_all();
            return;
        }
        let selected = Arc::make_mut(&mut self.selection);
        for &i in &self.order.visible[rows] {
            if !selected.contains(i) {
                selected.toggle(i, &self.entries[i]);
            }
        }
    }

    fn select_marquee(&mut self, rows: std::ops::Range<usize>, append: bool, upwards: bool) {
        self.clear_list_focus();
        self.last_click = None;
        self.last_blank_click = None;
        if rows.is_empty() && append {
            return;
        }
        if !append {
            self.selection = Arc::default();
        }
        // 次のShift選択はドラッグを終えた側の行から始める。
        let slice = &self.order.visible[rows.clone()];
        self.cursor = if upwards { slice.first() } else { slice.last() }.copied();
        self.anchor = self.cursor;
        self.reveal_position = None;
        if !rows.is_empty() {
            self.add_rows(rows);
        }
    }

    fn select(&mut self, index: usize, control: bool, shift: bool) {
        self.clear_list_focus();
        self.cursor = Some(index);
        if !control {
            self.selection = Arc::default();
        }
        if shift
            && let Some(anchor) = self.anchor
            && let Some(a) = self.order.visible.iter().position(|&i| i == anchor)
            && let Some(b) = self.order.visible.iter().position(|&i| i == index)
        {
            self.add_rows(a.min(b)..a.max(b) + 1);
        } else {
            Arc::make_mut(&mut self.selection).toggle(index, &self.entries[index]);
            self.anchor = Some(index);
        }
    }

    // 表示順で移動する。Shiftを押している間は範囲の終点だけを変える。
    fn move_cursor(&mut self, movement: crate::keyboard::Movement, extend: bool) {
        if let Some(bin) = &mut self.bin {
            bin.move_cursor(movement, extend);
            return;
        }
        if !self.loading {
            self.move_in_order(movement, extend);
        }
    }

    fn move_in_order(&mut self, movement: crate::keyboard::Movement, extend: bool) {
        let Some((to, index)) = self.cursor_target(movement) else {
            return;
        };
        self.select(index, false, extend);
        self.reveal_position = Some(to);
        self.last_click = None;
    }

    // 改名確定直後の矢印連打や F2 で、同じ一覧をキーの数だけ先頭から探し直さない。
    // 行番号は再ソートや選択変更で古くなるため、項目が一致したときだけ再利用する。
    fn visible_position(&self, index: usize) -> Option<usize> {
        let rows = &self.order.visible;
        self.reveal_position
            .filter(|&position| rows.get(position) == Some(&index))
            .or_else(|| rows.iter().position(|&i| i == index))
    }

    fn cursor_target(&self, movement: crate::keyboard::Movement) -> Option<(usize, usize)> {
        use crate::keyboard::Movement::*;
        let rows = &self.order.visible;
        if self.filtering() || rows.is_empty() {
            return None;
        }
        let last = rows.len() - 1;
        let to = match movement {
            First => 0,
            Last => last,
            By(delta) => self
                .cursor
                .and_then(|cursor| self.visible_position(cursor))
                .map_or(if delta < 0 { last } else { 0 }, |pos| {
                    pos.saturating_add_signed(delta).min(last)
                }),
        };
        Some((to, rows[to]))
    }

    pub fn path(&self, index: usize) -> Option<PathBuf> {
        Some(self.history.current()?.join(&self.entries.get(index)?.name))
    }

    pub fn selected_paths(&self, parent: PathBuf) -> SelectedPaths {
        SelectedPaths {
            parent,
            entries: Arc::clone(&self.entries),
            order: Arc::clone(&self.order.visible),
            selection: Arc::clone(&self.selection),
        }
    }
}

impl Explorer {
    pub fn refresh_tags(&self) {
        if let Some(store) = &self.store {
            store.save(Save::RefreshTags);
        }
    }

    fn save_tags(&mut self, edit: tags::Edit) {
        self.save_tag_edit(self.tags.clone(), edit);
    }

    fn save_tag_edit(&mut self, before: Arc<tags::Tags>, edit: tags::Edit) {
        if !self
            .store
            .as_ref()
            .is_some_and(|s| s.save(Save::Tags(before, edit)))
        {
            self.note = crate::language::tr("タグを保存できません").into();
        }
    }

    fn tag_command(&mut self, command: context_menu::TagCommand, targets: tags::Targets) {
        use context_menu::TagCommand::*;
        self.cancel_edit();
        match command {
            Add => self.tag_dialog = Some(view::tags::Dialog::create(targets)),
            Manage => self.tag_dialog = Some(Default::default()),
            Toggle(id) => self.save_tags(tags::Edit::Toggle(id, targets)),
            Assign(id, add) => self.save_tags(tags::Edit::Assign(id, targets, add)),
        }
    }

    pub fn create(initial: Option<PathBuf>) -> Self {
        Self {
            completion: Default::default(),
            watcher: Default::default(),
            startup: None,
            waiting_session: initial.is_none(),
            waiting_preferences: false,
            pane_action: None,
            restored_split: None,
            column_version: 0,
            last_width_visit: None,
            save_session_on_close: false,
            can_repair_session: false,
            repair_requested: false,
            session_protected: false,
            export_requested: false,
            typing: TypeAhead::default(),
            tabs: vec![Tab::new(0)],
            active: 0,
            tab_history: crate::tab_history::TabHistory::new(0),
            groups: Default::default(),
            group_editor: None,
            redirects: HashMap::new(),
            vertical: false,
            tab_width: 180,
            tab_scroll: 0.0,
            next_tab: 1,
            closed: Default::default(),
            right_pane: false,
            places_dirty: false,
            places_loading: false,
            places: Arc::default(),
            tree: Default::default(),
            pane: true,
            edit: None,
            address_retry: None,
            rename_delay: rename_delay::Delay::default(),
            rename_follow: Default::default(),
            rename_hint: None,
            edit_id: 0,
            pending_row_menu: None,
            busy: false,
            transfer_progress: None,
            transfer_report: None,
            transfer_target: None,
            journal: Default::default(),
            note: String::new(),
            restore_warning: None,
            initial,
            probe: Probe {
                path: std::env::var_os("FAST_EXPLORER_METRICS").map(PathBuf::from),
                start: Instant::now(),
                rows: 0,
                benchmark: std::env::var("FAST_EXPLORER_BENCHMARK").as_deref() == Ok("startup")
                    && std::env::var_os("FAST_EXPLORER_SETTINGS_DIR").is_some(),
                published: None,
                measure_frames: false,
            },
            icons: IconCache::default(),
            preview: Default::default(),
            columns: Settings::default(),
            store: None,
            library: Arc::default(),
            tags: Arc::default(),
            tag_view: None,
            tag_dialog: None,
            review: None,
            command_prompt: None,
            sort_dialog: None,
            archive: None,
            archive_options: None,
            properties: None,
            last_space: None,
            favorites: None,
            preferences: Preferences::default(),
            display_language: Default::default(),
            background: Default::default(),
            options: None,
            library_ready: false,
            recent_files: Default::default(),
            recent_folders: Default::default(),
            columns_loading: false,
        }
    }

    pub fn modal_open(&self) -> bool {
        matches!(
            self.edit.as_ref().map(|e| &e.kind),
            Some(EditKind::Recycle(_) | EditKind::Permanent(_) | EditKind::DeleteFailure)
        ) || self.favorites.is_some()
            || self
                .tabs
                .get(self.active)
                .and_then(|tab| tab.bin.as_ref())
                .is_some_and(|b| b.blocked())
            || self.review.is_some()
            || self.command_prompt.is_some()
            || self.options.is_some()
            || self.group_editor.is_some()
            || self.tag_dialog.is_some()
            || self.sort_dialog.is_some()
            || self.archive_options.is_some()
            || self.properties.is_some()
            || self.archive.is_some()
    }

    pub fn current_layout(&self) -> columns::Layout {
        let cloud = self.tabs[self.active]
            .history
            .current()
            .is_some_and(|path| {
                self.places
                    .0
                    .iter()
                    .any(|place| place.contains_cloud_path(path))
            });
        self.columns.layout.for_cloud(cloud)
    }

    // タブや場所が変わった時だけ、実際に使う幅の参照日時を保存スレッドに渡す。
    pub fn visit_widths(&mut self) {
        let tab = &self.tabs[self.active];
        let visit = (tab.id, tab.folder_key);
        if self.last_width_visit == Some(visit) || tab.loading || self.columns_loading {
            return;
        }
        self.last_width_visit = Some(visit);
        if let Some(path) = tab.history.current()
            && self.columns.visit(tab.folder_key)
            && let Some(store) = &self.store
        {
            store.save(Save::VisitWidths(path.to_owned(), crate::interop::ticks()));
        }
    }

    fn apply_preferences(&mut self, prefs: Preferences, context: &Workers) {
        if self.preferences.hide_windows_history != prefs.hide_windows_history {
            self.recent_files.reset();
        }
        if self.preferences.recent_folders != prefs.recent_folders {
            self.recent_folders.reset();
        }
        context.ctx().set_theme(prefs.theme);
        self.preferences = prefs;
        for tab in &mut self.tabs {
            tab.set_density(prefs.density);
            if tab.explorer_order != prefs.explorer_order {
                tab.explorer_order = prefs.explorer_order;
                if let Some(bin) = tab.bin.as_mut() {
                    bin.set_explorer_order(prefs.explorer_order);
                    continue;
                }
                if !tab.loading && tab.sort.descending && !tab.deferred && !tab.history.is_home() {
                    tab.request_order(context);
                }
            }
        }
    }

    // 起動時に画面全体が変わる設定だけを待つ。一覧やアイコンの取得は表示後も続ける。
    pub fn waiting_for_appearance(&self) -> bool {
        self.store.is_some() && (self.waiting_preferences || self.waiting_session)
    }

    pub fn poll_settings(&mut self, context: &Workers) -> Option<crate::session::Window> {
        let mut window = None;
        while let Some(result) = self.store.as_deref().and_then(Store::poll) {
            match result {
                ResultMessage::Preferences(Ok((prefs, design))) => {
                    self.waiting_preferences = false;
                    self.display_language = prefs.language;
                    self.background.configure(design, context.ctx());
                    self.apply_preferences(prefs, context);
                }
                ResultMessage::Preferences(Err(e)) => {
                    self.waiting_preferences = false;
                    self.note = self
                        .display_language
                        .setting_error("表示設定を読み書きできません（{0}）", &e)
                }
                ResultMessage::RestoreWarning(warning) => {
                    self.note = warning.lines().next().unwrap_or_default().to_owned();
                    self.restore_warning = Some(warning);
                }
                ResultMessage::Session {
                    result,
                    left,
                    right,
                    writable,
                    repairable,
                } => {
                    self.can_repair_session = repairable && self.waiting_session;
                    self.session_protected = !writable && self.waiting_session;
                    self.save_session_on_close = writable && self.waiting_session;
                    match result {
                        Ok(Some(session)) if self.waiting_session => {
                            window = session.window;
                            self.restore_with_prefetch(session, left, right);
                        }
                        Err(e) => {
                            self.note = self
                                .display_language
                                .setting_error("前回の状態を復元できません（{0}）", &e)
                        }
                        _ => {}
                    }
                    self.waiting_session = false;
                }
                ResultMessage::Widths(rows) => {
                    self.columns.import_shared_widths(rows);
                    self.last_width_visit = None;
                    self.column_version += 1;
                }
                ResultMessage::Columns(result) => {
                    self.column_version += 1;
                    self.columns_loading = false;
                    match result {
                        Ok(settings) => self.columns = settings,
                        Err(e) => {
                            self.note = self
                                .display_language
                                .setting_error("列設定を読み書きできません（{0}）", &e)
                        }
                    }
                }
                ResultMessage::Tags(Ok(tags)) => self.tags = Arc::new(tags),
                ResultMessage::TagMove(result) => {
                    let notice = match result {
                        Ok(tags) => {
                            self.tags = Arc::new(tags);
                            self.display_language.with_active(|| {
                                crate::language::tr("再試行でタグの移動を保存しました").to_owned()
                            })
                        }
                        Err(e) => self.display_language.setting_error(
                            "ファイル操作後にタグの移動を確認できません。割り当てを確認してください（{0}）",
                            &e,
                        ),
                    };
                    if !self.note.is_empty() {
                        self.note.push(' ');
                    }
                    self.note.push_str(&notice);
                }
                ResultMessage::Tags(Err(e)) => {
                    self.note = self
                        .display_language
                        .setting_error("タグを読み書きできません（{0}）", &e)
                }
                ResultMessage::Library(Ok(list)) => {
                    if list.files != self.library.files || !self.library_ready {
                        self.recent_files.reset();
                    }
                    if list.folders != self.library.folders || !self.library_ready {
                        self.recent_folders.reset();
                    }
                    self.library = Arc::new(list);
                    self.library_ready = true;
                }
                ResultMessage::Library(Err(e)) => {
                    self.note = self
                        .display_language
                        .setting_error("お気に入り・履歴を読み書きできません（{0}）", &e)
                }
            }
        }
        self.poll_startup(context);
        window
    }

    pub fn restore_session(&mut self, session: crate::session::Session) {
        self.restore_with_prefetch(session, None, None);
    }

    pub(crate) fn restore_with_prefetch(
        &mut self,
        session: crate::session::Session,
        mut prefetch: Option<Box<Prefetch>>,
        right: Option<Box<Prefetch>>,
    ) {
        self.startup = None;
        if session.active >= session.tabs.len() {
            return;
        }
        self.restored_split = session.split.map(|state| (state, right));
        self.tabs.clear();
        self.active = session.active;
        self.pane = session.pane;
        self.vertical = session.vertical;
        self.tab_width = session.tab_width;
        self.tab_scroll = session.tab_scroll;
        self.groups = session.groups;
        for (index, saved) in session.tabs.into_iter().enumerate() {
            let mut tab = if index == self.active
                && let Some(ready) = prefetch.take()
            {
                self.startup = Some((self.next_tab, ready.tab.request, ready.inbox));
                ready.tab
            } else {
                Tab::new(self.next_tab)
            };
            tab.id = self.next_tab;
            self.next_tab = self.next_tab.wrapping_add(1);
            tab.history.visit(saved.path);
            tab.locked = saved.locked;
            tab.group = saved.group;
            tab.deferred = !tab.loading && !tab.history.is_home();
            tab.sort = saved.sort;
            tab.mode = saved.mode;
            tab.restore_view(saved.view);
            tab.density = self.preferences.density;
            tab.explorer_order = self.preferences.explorer_order;
            tab.font_size = saved.font;
            tab.filter = saved.filter;
            self.tabs.push(tab);
        }
        self.normalize_tabs();
        self.tab_history = crate::tab_history::TabHistory::new(self.tabs[self.active].id);
    }

    pub fn activate_deferred(&mut self, context: &Workers) {
        // 復元したタブを初めて表示するときだけ読み込む。非表示の共有先には接続しない。
        if self.current().deferred {
            self.current().load(Destination::Refresh, context);
        }
    }

    pub(crate) fn settings_locations(&self) -> Option<&crate::settings::Locations> {
        self.store.as_deref().map(|store| &store.locations)
    }

    pub fn queue_setting(&self, change: Save) {
        if let Some(store) = &self.store {
            store.save(change);
        }
    }

    pub fn saves_session(&self) -> bool {
        self.save_session_on_close
    }

    pub(crate) fn session_repaired(&mut self, backup: &Path) {
        self.can_repair_session = false;
        self.session_protected = false;
        self.save_session_on_close = true;
        self.note = crate::language::fill(
            "タブの所属を修復しました。バックアップ先 {0}",
            backup.display(),
        );
        // ほかの読み込み警告は残す。
        if let Some(warning) = self.restore_warning.take() {
            let remaining = warning
                .lines()
                .filter(|line| !line.contains("対応するグループがありません"))
                .collect::<Vec<_>>()
                .join("\n");
            if !remaining.is_empty() {
                self.restore_warning = Some(remaining);
            }
        }
    }

    pub fn save_session(&self, session: crate::session::Session) {
        if self.save_session_on_close
            && let Some(store) = &self.store
        {
            store.save(Save::Session(session));
        }
    }

    // USB接続や設定の変更が連続しても同時に列挙するのは1回だけ。
    pub fn refresh_places(&mut self, ctx: &Workers) {
        if self.places_loading {
            self.places_dirty = true;
            return;
        }
        self.places_dirty = false;
        self.places_loading = true;
        _ = ctx.submit(
            |_| {
                let places = shell::places();
                let (drives, media) = shell::drive_overview();
                Message::Places(Arc::new((places, drives)), media)
            },
            Message::Places(self.places.clone(), shell::Media::default()),
        );
    }

    fn replace_places(&mut self, places: Arc<(Vec<Place>, Vec<Place>)>) {
        network_load::refresh_drives(&places.1);
        // 取り外されたドライブの展開状態や古い子フォルダーは再接続時に持ち越さない。
        self.tree
            .retain(|path, _| places.1.iter().any(|drive| path.starts_with(&drive.path)));
        self.places = places;
    }

    fn invalidate_recent(&mut self) {
        self.recent_files.reset();
        self.recent_folders.reset();
    }

    pub fn stop_typing(&mut self) {
        self.address_retry = None;
        self.last_space = None;
        self.typing.reset();
    }

    pub fn update(&mut self, message: Message, context: &Workers) {
        // 別のステータスに切り替わったら、以前の一時的なエラー一覧を手放す。
        self.transfer_report
            .take_if(|(summary, _)| *summary != self.note);
        // 操作元のタブが閉じられた後でも、成功した改名は残りのタブに反映する。
        self.follow_folder_changes(&message, context);
        // 一覧の別操作で検索を終了する。アイコンなどの到着で入力は途切れさせない。
        if !matches!(
            message,
            Message::TypeAhead(..)
                | Message::Suggestions(..)
                | Message::FolderChanged(..)
                | Message::BinReady(..)
                | Message::BinSorted(..)
                | Message::PrefixResult(..)
                | Message::Icons(_)
                | Message::PreviewReady(..)
                | Message::Overlay(..)
                | Message::TreeLoaded(..)
                | Message::Places(..)
                | Message::DriveMedia(..)
                | Message::RecentFiles(..)
                | Message::RecentFolders(..)
                | Message::Tagged(..)
                | Message::TagRowReady(..)
                | Message::Loaded(..)
                | Message::Sorted(..)
                | Message::OperationDone(..)
                | Message::DropDone(..)
                | Message::NetworkOpened(..)
                | Message::DeleteReady(..)
                | Message::RecycleReady(..)
                | Message::Deleted(..)
                | Message::RenameRejected(..)
                | Message::Replayed(..)
                | Message::CommandRows(..)
                | Message::WindowReady(..)
                | Message::DragReady(..)
                | Message::PropertyReady(..)
                | Message::SecurityReady(..)
                | Message::SortFolders(..)
                | Message::ShellReady(..)
                | Message::RowMenuReady(..)
        ) {
            self.pending_row_menu = None;
            self.address_retry = None;
            self.rename_delay.cancel();
            if !matches!(message, Message::Keyboard(_)) {
                self.rename_follow.cancel();
            }
            if let Message::Keyboard(key) = message
                && self.typing.defer(key)
            {
                return;
            }
            if !matches!(message, Message::SortSpace(_)) {
                self.last_space = None;
            }
            self.typing.reset();
            // 読み込み待ちにユーザーが操作した場合は、その操作を優先する。
            if !matches!(message, Message::Start) {
                self.waiting_session = false;
            }
        }
        match message {
            Message::SortFolders(token, folders) => {
                if let Some(dialog) = &mut self.sort_dialog {
                    dialog.accept(&token, &folders);
                }
            }
            Message::SortSpace(when) => {
                let tab = &self.tabs[self.active];
                if self.busy
                    || tab.loading
                    || tab.filtering()
                    || self.modal_open()
                    || self.edit.is_some()
                {
                    self.last_space = None;
                    return;
                }
                let Some(path) = tab.single_path() else {
                    self.last_space = None;
                    return;
                };
                if self.last_space.take().is_some_and(|(id, first, time)| {
                    id == tab.id
                        && path == first
                        && when.saturating_duration_since(time) <= Duration::from_millis(500)
                }) {
                    self.sort_dialog = Some(view::sort_file::Dialog::open(path, self, context));
                } else {
                    self.last_space = Some((tab.id, path, when));
                }
            }
            Message::TypeAhead(input, when) => {
                self.pending_row_menu = None;
                self.last_space = None;
                let tab = &self.tabs[self.active];
                if self.edit.is_some() || self.modal_open() || self.busy {
                    self.typing.reset();
                    return;
                }
                // 空フォルダーでも移動できるよう、一覧の件数を調べる前に判定する。
                if matches!(input, Input::Backspace) && !self.typing.active_for(tab, when) {
                    self.backspace(context);
                    return;
                }
                if tab.loading
                    || tab.filtering()
                    || (tab.bin.is_none() && tab.order.visible.is_empty())
                {
                    self.typing.reset();
                    return;
                }
                self.typing.input(input, when, tab, context);
            }
            Message::PrefixResult(ticket, pos) => {
                let tab = &mut self.tabs[self.active];
                if let Some((pos, key)) = self.typing.finish(ticket, pos, tab) {
                    if let Some(bin) = &mut tab.bin {
                        // ごみ箱では検索で選択するだけ。Enterなどを元パスへ転送しない。
                        bin.select_match(pos);
                        return;
                    }
                    let Some(&index) = tab.order.visible.get(pos) else {
                        return;
                    };
                    tab.select(index, false, false);
                    tab.last_click = None;
                    tab.last_blank_click = None;
                    tab.reveal_position = Some(pos);
                    tab.horizontal_offset = 0.0;
                    self.note.clear();
                    if let Some(key) = key {
                        self.update(Message::Keyboard(key), context);
                    }
                }
            }
            Message::Start => {
                if let Some(path) = self.initial.take() {
                    self.current().load(Destination::Visit(path), context);
                } else {
                    self.current().history.visit(PathBuf::new());
                }
                match Store::start(context.for_pane(), self.waiting_session) {
                    Ok(store) => {
                        self.store = Some(std::rc::Rc::new(store));
                        self.columns_loading = true;
                        self.waiting_preferences = true;
                    }
                    Err(e) => {
                        self.note = self
                            .display_language
                            .setting_error("設定を保存できません（{0}）", &e)
                    }
                }
                self.refresh_places(context);
            }
            Message::Places(places, media) => {
                self.places_loading = false;
                if !self.places_dirty {
                    // 初回のお気に入り用にも、通常の場所一覧を再利用する。
                    if self.places.0.is_empty()
                        && !places.0.is_empty()
                        && let Some(store) = &self.store
                    {
                        store.save(Save::InitialPlaces(places.clone()));
                    }
                    if !media.is_empty() {
                        // 最初の一覧はすぐに表示する。遅い機器の問い合わせは別のキューへ。
                        let ticket = places.clone();
                        _ = context.submit_home(
                            move |_| Message::DriveMedia(ticket, Arc::new(media.query())),
                            Message::DriveMedia(places.clone(), Arc::default()),
                        );
                    }
                    self.replace_places(places);
                }
            }
            Message::DriveMedia(ticket, ready) => {
                // 更新中や取り外し後のドライブに、以前の媒体の名前と容量を重ねない。
                if !self.places_dirty
                    && !self.places_loading
                    && Arc::ptr_eq(&ticket, &self.places)
                    && !ready.is_empty()
                {
                    drop(ticket);
                    for drive in &mut Arc::make_mut(&mut self.places).1 {
                        if !drive.network
                            && drive.capacity.is_none()
                            && let Some(info) = ready.iter().find(|d| d.path == drive.path)
                        {
                            drive.label.clone_from(&info.label);
                            drive.capacity = info.capacity;
                        }
                    }
                }
            }
            Message::Tagged(ticket, items) => {
                if let Some(view) = &mut self.tag_view {
                    view.receive(&ticket, items);
                }
            }
            Message::TagSort(ticket, column) => self.sort_tag_view(&ticket, column, context),
            Message::TagRow(ticket, row, action) => {
                self.request_tag_action(ticket, row, action, context)
            }
            Message::TagSelection(ticket, selection, row, action) => {
                if self
                    .active_tag_view()
                    .is_some_and(|view| Arc::ptr_eq(&selection, &view.table.selection))
                {
                    self.request_tag_action(ticket, row, action, context);
                }
            }
            Message::TagRowReady(token, valid) => self.finish_tag_action(&token, valid, context),
            Message::RecentFiles(ticket, paths) => self.recent_files.receive(ticket, paths),
            Message::RecentFolders(ticket, paths) => self.recent_folders.receive(ticket, paths),
            Message::Navigate(path) => self.navigate(path, context),
            Message::OpenInTab(path) => self.add_tab(Some(path), context),
            Message::ShowBin => {
                if !self.busy && !self.modal_open() {
                    self.navigate(fast_explorer::navigation::BIN.into(), context);
                }
            }
            Message::BinRead(confirmed) => {
                if let Some(dialog) = &mut self.current().bin {
                    dialog.start(context, confirmed);
                }
            }
            Message::BinDrag(action) => view::recycle::handle_drag(self, action, context),
            Message::BinReady(token, result) => {
                for dialog in self.tabs.iter_mut().filter_map(|tab| tab.bin.as_mut()) {
                    dialog.finish(token.clone(), &result);
                }
            }
            Message::BinSort(token, field) => {
                if !self.modal_open()
                    && let Some(dialog) = &mut self.current().bin
                {
                    dialog.sort(&token, field, context);
                }
            }
            Message::BinSorted(token, order) => {
                for dialog in self.tabs.iter_mut().filter_map(|tab| tab.bin.as_mut()) {
                    dialog.sorted(&token, order.as_ref());
                }
            }
            Message::ShowTags(filter) => {
                self.cancel_edit();
                self.tag_dialog = Some(view::tags::Dialog::filtered(filter));
            }
            Message::TagEdit(before, edit) => self.save_tag_edit(before, edit),
            Message::CommandRows(rows) => self.command_rows(rows, context),
            Message::DecideCommand(prompt, approved) => {
                self.decide_command(prompt, approved, context)
            }
            Message::Favorites(path) => {
                self.cancel_edit();
                self.favorites = Some(view::favorites::Dialog::new(&self.library, path.as_deref()));
            }
            Message::FavoriteEdit(edit) => {
                self.note.clear();
                if !self
                    .store
                    .as_ref()
                    .is_some_and(|s| s.save(Save::Library(edit)))
                {
                    self.note = crate::language::tr("お気に入りを保存できません").into();
                }
            }
            Message::Home => self.navigate(PathBuf::new(), context),
            Message::OpenRecent(path) => self.run(Operation::Open(path), false, context),
            Message::OpenNetworkDevice(item) => {
                let tab = self.current();
                if let Some(network) = &mut tab.network {
                    let id = tab.id;
                    network.activate(*item, |start, target| {
                        context.ctx().request_repaint_after(crate::network::TIMEOUT);
                        context.submit_home(
                            move |task| {
                                let status =
                                    fast_explorer::shell::open_network_device(&target, || {
                                        task.is_cancelled()
                                            || start.elapsed() >= crate::network::TIMEOUT
                                    })
                                    .map_err(|e| e.to_string());
                                Message::NetworkOpened(id, start, status)
                            },
                            Message::NetworkOpened(id, start, Err(String::new())),
                        )
                    });
                }
            }
            Message::NetworkOpened(id, start, result) => {
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id)
                    && let Some(network) = &mut tab.network
                {
                    network.opened(start, result);
                }
            }
            Message::History(direction) => {
                self.cancel_edit();
                if matches!(direction, Direction::Back)
                    && self.current().cancel_network_search(context)
                {
                    return;
                }
                if self.current().locked {
                    let history = &self.tabs[self.active].history;
                    let target = match direction {
                        Direction::Back => history.back(),
                        Direction::Forward => history.forward(),
                    };
                    if let Some(path) = target {
                        self.navigate(path.to_owned(), context);
                    }
                    return;
                }
                self.current().load(Destination::Step(direction), context)
            }
            Message::Up => {
                if let Some(path) = self.current().history.parent() {
                    self.navigate(path, context);
                }
            }
            Message::Refresh => {
                self.places_dirty = true;
                self.cancel_edit();
                if self.current().history.is_home() {
                    self.invalidate_recent();
                }
                self.current().load(Destination::Refresh, context);
            }
            Message::AddTab => self.add_tab(None, context),
            Message::ClosedTabMenu if !self.restoring_tab() => {
                let item = {
                    let closed = self.closed.borrow();
                    context_menu::closed_tabs(
                        closed
                            .recent
                            .iter()
                            .filter_map(|entry| Some((entry.id, entry.history.location()?))),
                    )
                };
                match item {
                    Ok(Some(HistoryCommand::Restore(id))) => self.restore_tab(id, context),
                    Ok(Some(HistoryCommand::Clear)) => {
                        {
                            let mut closed = self.closed.borrow_mut();
                            closed.recent.clear();
                            closed.prune = true;
                        }
                        self.prune_groups();
                    }
                    Ok(None) => {}
                    Err(error) => self.note = error.to_string(),
                }
            }
            Message::ClosedTabMenu => {}
            Message::ToggleTabLock(id) => {
                if let Some(index) = self.tabs.iter().position(|t| t.id == id) {
                    self.tab_command(index, context_menu::TabCommand::ToggleLock, context);
                }
            }
            Message::CloseTab(id) => {
                // Ctrl+W・中クリック・メニューのどこからでもロックを守る。
                if self.tabs.len() > 1
                    && let Some(index) = self.tabs.iter().position(|t| t.id == id && !t.locked)
                {
                    self.remove_tab(index);
                }
            }
            Message::Vertical(vertical) => self.vertical = vertical,
            Message::Settings => {
                self.cancel_edit();
                self.options = Some(view::preferences::Dialog::new(
                    self.preferences,
                    self.background.design(),
                ));
            }
            Message::Preferences(prefs, design) => {
                self.background.configure(design.clone(), context.ctx());
                self.apply_preferences(prefs, context);
                if !self
                    .store
                    .as_ref()
                    .is_some_and(|s| s.save(Save::Preferences(prefs, design)))
                {
                    self.note = crate::language::tr("表示設定を保存できません").into();
                }
            }
            Message::Group(action) => self.group_action(action, context),
            Message::GroupMenu(id, point) => match context_menu::group(point, id) {
                Ok(Some(action)) => self.group_action(action, context),
                Ok(None) => {}
                Err(e) => self.note = e.to_string(),
            },
            Message::DetachTab(id, point) => self.detach_tab(id, point, context),
            Message::TabStripMenu => {
                if self.vertical
                    && !self.modal_open()
                    && self.edit.is_none()
                    && let Some(point) = context_menu::cursor_position()
                {
                    match context_menu::tab_strip(point, self.can_restore()) {
                        Ok(Some(action)) => self.tab_command(self.active, action, context),
                        Ok(None) => {}
                        Err(e) => self.note = e.to_string(),
                    }
                }
            }
            Message::AppendTab(id, last) => {
                // 空白へのドロップは末尾のグループに入れない。ドラッグ中に末尾・
                // ロック・編集状態が変わった場合は古い移動要求を適用しない。
                if self.vertical
                    && !self.busy
                    && !self.modal_open()
                    && self.edit.is_none()
                    && let Some(index) =
                        self.tabs.iter().position(|tab| tab.id == id && !tab.locked)
                    && self.tabs.last().is_some_and(|tab| tab.id == last)
                {
                    self.tabs[index].group = None;
                    self.move_tab(index, self.tabs.len() - 1);
                    self.normalize_tabs();
                    self.prune_groups();
                }
            }
            Message::MoveTab(id, target) => {
                if let Some(index) = self.tabs.iter().position(|t| t.id == id)
                    && let Some(to) = self.tabs.iter().position(|t| t.id == target)
                    && self.tabs[index].locked == self.tabs[to].locked
                {
                    self.tabs[index].group = self.tabs[to].group;
                    self.move_tab(index, to);
                    self.normalize_tabs();
                    self.prune_groups();
                }
            }
            Message::TabMenu(id, point, split) => {
                if let Some(index) = self.tabs.iter().position(|t| t.id == id) {
                    match context_menu::tab(point, self, index, split) {
                        Ok(Some(action)) => self.tab_command(index, action, context),
                        Ok(None) => {}
                        Err(e) => self.note = e.to_string(),
                    }
                }
            }
            Message::FocusTab(id) => {
                // 縦横とも見出しのIDで移動する。入力後に隠れたメンバーは展開しない。
                if let Some(index) = self.tabs.iter().position(|tab| tab.id == id)
                    && self.active != index
                    && self.tabs[index]
                        .group
                        .and_then(|group| self.groups.get(&group))
                        .is_none_or(|g| g.expanded)
                {
                    self.switch(index);
                }
            }
            Message::TabHistory(direction) => {
                if let Some(id) = self.tab_history.peek(direction)
                    && let Some(index) = self.tabs.iter().position(|t| t.id == id)
                {
                    self.tab_history.step(direction);
                    self.switch(index);
                }
            }
            Message::Switch(Some(index)) if index < self.tabs.len() && self.active != index => {
                self.switch(index)
            }
            Message::Switch(_) => {}
            Message::Loaded(id, ticket, mut result) => {
                self.finish_address(id, ticket, result.is_err());
                if self.finish_redirect(id, ticket, &result) {
                    return;
                }
                if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                    if tab.refresh_selection_changed(ticket, &mut result, context) {
                        return;
                    }
                    let visit = tab.request.accepts(ticket)
                        && result.is_ok()
                        && matches!(
                            tab.pending,
                            Some(
                                Destination::Visit(_)
                                    | Destination::Address(_)
                                    | Destination::BackToParent(_)
                                    | Destination::Step(_)
                            )
                        );
                    let paste = tab.take_pending_paste(ticket, result.as_ref());
                    let follow = self.rename_follow.before_load(tab, ticket);
                    let deferred = (tab.filter_during_load && tab.request.accepts(ticket))
                        .then(|| (tab.filter.clone(), tab.grouping.scope, tab.select_first));
                    let rename = tab.receive(ticket, &result);
                    if let Some((text, scope, first)) = deferred {
                        tab.filter_during_load = false;
                        if tab.history.current().is_some()
                            && (tab.filter != text || tab.grouping.scope != scope)
                        {
                            tab.filter = text;
                            tab.grouping.scope = scope;
                            tab.select_first = first;
                            tab.request_order(context);
                        }
                    }
                    if visit
                        && let Some(path) = tab.history.current()
                        && let Some(store) = &self.store
                    {
                        store.save(Save::Library(library::Edit::Folder(path.into())));
                    }
                    tab.ensure_order(context);
                    if let Some(path) = rename
                        && self.tabs[self.active].id == id
                        && self.edit.is_none()
                    {
                        self.start_rename(path);
                    } else if let Some(follow) = follow {
                        self.resume_rename(follow, context);
                    } else if let Some(paste) = paste {
                        self.finish_paste(paste, context);
                    }
                } else {
                    // 別ペインの同じ番号・世代の古い結果では復元を完了しない。
                    let finished = {
                        let mut closed = self.closed.borrow_mut();
                        if closed.loading_right != self.right_pane {
                            return;
                        }
                        closed.finish(id, ticket, &result)
                    };
                    match finished {
                        Ok(Some(restored)) => self.complete_restore(restored, context),
                        Ok(None) => {}
                        Err(error) => self.note = error,
                    }
                }
            }
            Message::Sorted(id, ticket, order, restored) => {
                if let Some(tab) = self
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == id && t.sort_request.accepts(ticket))
                {
                    tab.sort_task = None;
                    if let Some(order) = order {
                        tab.apply_order(&order, restored.as_deref());
                    } else {
                        tab.filter.clone_from(&tab.order.filter);
                        tab.grouping.clone_from(&tab.order.grouping);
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
            Message::Filter => {
                // 共有一覧へ遷移中は移動元が通常フォルダーでも、移動後に入力欄を表示できない。
                if self.edit.is_none()
                    && self.current().pending_server.is_none()
                    && self.current().history.current().is_some()
                {
                    self.begin_edit(EditKind::Filter, self.tabs[self.active].filter.clone());
                    self.note.clear();
                }
            }
            Message::FilterScope(_) | Message::ClearFilter => {
                self.cancel_edit();
                let tab = self.current();
                let scope = match message {
                    Message::FilterScope(scope) if tab.history.current().is_some() => scope,
                    Message::FilterScope(_) => return,
                    _ => sections::Scope::All,
                };
                let clear = matches!(message, Message::ClearFilter) && !tab.filter.is_empty();
                if clear || tab.grouping.scope != scope {
                    if clear {
                        tab.filter.clear();
                    }
                    tab.grouping.scope = scope;
                    if tab.loading {
                        tab.filter_during_load = true;
                    } else {
                        tab.request_order(context);
                    }
                }
            }
            Message::Marquee {
                tab_id,
                revision,
                rows,
                append,
                upwards,
            } => {
                let tab = self.current();
                if tab.id != tab_id
                    || tab.order_revision != revision
                    || tab.loading
                    || tab.filtering()
                    || tab.order.visible.get(rows.clone()).is_none()
                {
                    return;
                }
                tab.select_marquee(rows, append, upwards);
                self.finish_filter_edit();
                self.note.clear();
            }
            Message::Row(id, revision, index, control, shift, click) => {
                self.cancel_edit();
                self.note.clear();
                let tab = self.current();
                if tab.id != id
                    || tab.order_revision != revision
                    || tab.filtering()
                    || index >= tab.entries.len()
                {
                    return;
                }
                tab.last_blank_click = None;
                let double_click = !control
                    && !shift
                    && tab
                        .last_click
                        .is_some_and(|(previous, last)| previous == index && click.follows(last));
                tab.last_click = if double_click || control || shift {
                    None
                } else {
                    Some((index, click))
                };
                if !double_click {
                    let reselect =
                        click.name_cell && !control && !shift && tab.single_index() == Some(index);
                    tab.select(index, control, shift);
                    if reselect && !self.busy {
                        self.rename_delay
                            .schedule(id, revision, index, click.when, context);
                    }
                } else if click.on_name {
                    self.open_row(index, context);
                } else {
                    self.update(Message::Up, context);
                }
            }
            Message::ColumnMenu(point) => {
                if self.columns_loading || self.edit.is_some() {
                    return;
                }
                let tag_key = self.active_tag_view().map(|view| view.table.folder_key);
                let key = tag_key.unwrap_or(self.tabs[self.active].folder_key);
                match context_menu::columns(point, self.current_layout(), key, tag_key.is_some()) {
                    Ok(Some(change)) => self.update(Message::Columns(change), context),
                    Ok(None) => {}
                    Err(e) => self.note = e.to_string(),
                }
            }
            Message::Columns(change) => {
                if self.columns_loading {
                    return;
                }
                self.column_version += 1;
                let previous = self.columns.layout;
                self.columns.edit(change, self.store.as_deref());
                if matches!(change, Change::Width(..) | Change::ResetWidths(..))
                    && let Some(store) = &self.store
                    && let Some(folder) = self.tabs[self.active].history.current()
                {
                    store.save(Save::Width(
                        folder.to_owned(),
                        change,
                        crate::interop::ticks(),
                    ));
                }
                if !matches!(change, Change::Width(..)) {
                    self.current().horizontal_offset = 0.0;
                }
                if matches!(change, Change::Show(..) | Change::ResetLayout) {
                    for tab in &mut self.tabs {
                        tab.columns_changed(previous, self.columns.layout, context);
                    }
                }
            }
            Message::StatusMenu(point) => {
                if !self.busy
                    && let Some(path) = self.current().single_path()
                {
                    match context_menu::status_path(point) {
                        Ok(Some(())) => self.run(Operation::CopyPath(path), false, context),
                        Ok(None) => {}
                        Err(error) => self.note = error.to_string(),
                    }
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
                let Some(folder) = tab.history.current() else {
                    return;
                };
                match context_menu::background(
                    point,
                    self.preferences,
                    folder.into(),
                    tab.grouping.by,
                    tab.mode,
                    tab.sort,
                ) {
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
                let double_click = tab.last_blank_click.take().is_some_and(|(previous, time)| {
                    when.saturating_duration_since(time) <= double_click_delay()
                        && view::same_click_area(previous, position)
                });
                if double_click {
                    self.update(Message::Up, context);
                } else {
                    tab.last_blank_click = Some((position, when));
                    tab.selection = Arc::default();
                    tab.anchor = None;
                    tab.cursor = None;
                    self.note.clear();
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
                    _ = context.submit(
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
            Message::Pane(open) => self.pane = open,
            Message::SidebarWidth(width) => {
                self.preferences.sidebar_width = Some(width);
                if !self
                    .store
                    .as_ref()
                    .is_some_and(|s| s.save(Save::SidebarWidth(width)))
                {
                    self.note = crate::language::tr("表示設定を保存できません").into();
                }
            }
            Message::ToggleSplit => self.pane_action = Some(PaneAction::Toggle),
            Message::ViewMenu(point) => match context_menu::view_mode(
                point,
                self.tabs[self.active].mode,
                self.tabs[self.active].grouping.by,
                self.tabs[self.active]
                    .history
                    .current()
                    .map(|_| self.tabs[self.active].sort),
            ) {
                Ok(Some(message)) => self.update(message, context),
                Ok(None) => {}
                Err(e) => self.note = e.to_string(),
            },
            Message::Section(id, revision, index, select) => {
                let tab = self.current();
                if tab.id != id || tab.order_revision != revision || tab.loading || tab.filtering()
                {
                    return;
                }
                tab.clear_list_focus();
                let Some(section) = tab.order.sections.get(index) else {
                    return;
                };
                if select && !section.folded {
                    tab.select_marquee(section.start..section.start + section.count, false, false);
                } else {
                    if section.folded {
                        tab.grouping.folded.remove(&section.label);
                    } else {
                        tab.grouping.folded.insert(section.label.clone());
                    }
                    tab.request_order(context);
                }
            }
            Message::ViewMode(mode) => {
                let tab = self.current();
                if tab.mode != mode {
                    tab.mode = mode;
                    if mode != view::grid::Mode::Details && tab.grouping.by != sections::By::None {
                        tab.grouping.by = sections::By::None;
                        tab.grouping.folded.clear();
                        tab.request_order(context);
                    }
                    tab.offset = 0.0;
                    tab.horizontal_offset = 0.0;
                    tab.last_click = None;
                    tab.reveal_position = tab
                        .cursor
                        .and_then(|idx| tab.order.visible.iter().position(|&i| i == idx));
                }
            }
            Message::Keyboard(key) => self.keyboard(key, context),
            Message::Suggestions(ticket, rows) => self.completion.receive(ticket, rows),
            Message::FolderChanged(serial, change) => self.folder_changed(serial, change, context),
            Message::Command => {
                self.begin_edit(EditKind::Command, "/".into());
                self.completion.change("/", true);
            }
            Message::Complete(index, submit) => self.complete(index, submit, context),
            Message::EditAddress => {
                let tab = &self.tabs[self.active];
                let path = tab
                    .pending_path
                    .as_deref()
                    .or_else(|| tab.history.location());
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
                    if matches!(edit.kind, EditKind::Address | EditKind::Command) {
                        self.completion
                            .change(&text, matches!(edit.kind, EditKind::Command));
                    }
                    edit.text = text;
                }
            }
            Message::LeaveEditor(id) => {
                // Tab でフォーカスを移す場合、実行や名前変更は確定せず、
                // 反映済みの絞り込み条件と選択はそのまま残す。
                if self.edit.as_ref().is_some_and(|edit| {
                    edit.id == id
                        && matches!(
                            edit.kind,
                            EditKind::Filter
                                | EditKind::Address
                                | EditKind::Rename(_)
                                | EditKind::Command
                        )
                }) {
                    self.cancel_edit();
                }
            }
            Message::FilterText(id, text) => {
                if self
                    .edit
                    .as_ref()
                    .is_some_and(|edit| edit.id == id && matches!(edit.kind, EditKind::Filter))
                {
                    if let Some(edit) = self.edit.as_mut() {
                        edit.text.clone_from(&text);
                    }
                    let tab = self.current();
                    if tab.filter != text {
                        tab.filter = text;
                        if tab.loading {
                            tab.filter_during_load = true;
                        } else {
                            tab.request_order(context);
                        }
                    }
                }
            }
            Message::DeleteReady(scope, plan) => self.delete_ready(scope, plan),
            Message::RecycleReady(id, result) => self.recycle_ready(id, result),
            Message::ConfirmRecycle(id) => self.confirm_recycle(id, context),
            Message::ConfirmPermanent(id) => self.confirm_permanent(id, context),
            Message::Deleted(id, generation, report) => {
                self.deleted(id, generation, report.as_deref(), context)
            }
            Message::Submit => self.submit(context),
            Message::Cancel if self.editing_filter() => self.update(Message::ClearFilter, context),
            Message::Cancel => {
                self.current().pending_paste = None;
                self.cancel_edit();
            }
            Message::Action(action) => self.action(action, context),
            Message::RowMenu(id, revision, index, point) => {
                self.prepare_row_menu(id, revision, index, point, context);
            }
            Message::RowMenuReady(token, plan, can_extract) => {
                let Some((index, point, prompt)) = self.take_row_menu(&token) else {
                    return;
                };
                let prefs = self.preferences;
                let tags = self.tags.clone();
                let tab = self.current();
                let single = tab.selection.count(tab.order.visible.len()) == 1;
                let path = if single { tab.path(index) } else { None };
                let Some(folder) = tab.history.current() else {
                    return;
                };
                match context_menu::choose(
                    point,
                    tab.entries[index].directory,
                    can_extract,
                    prefs,
                    &tags,
                    path.as_deref(),
                    tab.selected_paths(folder.into()),
                ) {
                    Ok(Some(RowCommand::ArchiveOptions(mode))) => {
                        self.archive_options = Some(
                            crate::archive::Options::new(mode, single)
                                .with_default_name(path.as_deref().unwrap_or(folder)),
                        );
                    }
                    Ok(Some(RowCommand::Archive(mode))) => {
                        self.action(Action::Archive(mode), context)
                    }
                    Ok(Some(RowCommand::Tag(cmd))) => {
                        if let Some(parent) = tab.history.current() {
                            let targets =
                                tags::Targets::Selection(tab.selected_paths(parent.into()));
                            self.tag_command(cmd, targets);
                        }
                    }
                    Ok(Some(RowCommand::Terminal)) => {
                        if let Some(path) = tab.path(index) {
                            self.run(Operation::Terminal(path), false, context);
                        }
                    }
                    Ok(Some(RowCommand::PinToStart)) => {
                        if let Some(path) = tab.path(index) {
                            self.start_shortcut(path, context);
                        }
                    }
                    Ok(Some(RowCommand::Pin)) => {
                        if let Some(path) = tab.path(index) {
                            self.pin_folder(path, context);
                        }
                    }
                    Ok(Some(RowCommand::Classic)) => {
                        let Some(parent) = tab.history.current() else {
                            return;
                        };
                        let paths = tab.selected_paths(parent.into());
                        self.classic(
                            point,
                            move || shell::menu::Prepared::new(&paths.collect()),
                            context,
                        );
                    }
                    Ok(Some(RowCommand::Application(key))) => {
                        if let Some(file) = path {
                            let language = self.display_language;
                            self.run_background(
                                move || {
                                    shell::menu::associations::open(file.clone(), key)
                                        .map_err(|e| language.open_with_error(e))?;
                                    Ok(Some(ItemChange::Opened(file)))
                                },
                                false,
                                context,
                            );
                        }
                    }
                    Ok(Some(RowCommand::Properties)) => {
                        self.update(Message::Keyboard(Key::Properties), context);
                    }
                    Ok(Some(RowCommand::Shell(command))) => {
                        let Some(parent) = tab.history.current() else {
                            return;
                        };
                        let paths = tab.selected_paths(parent.into());
                        self.run_background(
                            move || {
                                command
                                    .run(&paths.collect())
                                    .map(|()| None)
                                    .map_err(|e| e.to_string())
                            },
                            false,
                            context,
                        );
                    }
                    Ok(Some(RowCommand::NewWindow)) => {
                        if let Some(path) = tab.path(index) {
                            self.launch_tab(None, path, false, None, context);
                        }
                    }
                    Ok(Some(RowCommand::OpenInNewTab)) => {
                        if let Some(path) = tab.path(index) {
                            self.add_tab(Some(path), context);
                        }
                    }
                    Ok(Some(RowCommand::Action(Action::Open))) => self.open_row(index, context),
                    Ok(Some(RowCommand::Recycle)) => self.context_recycle(prompt, plan),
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
            Message::ShellReady(id, generation, action, prepared) => {
                self.busy = false;
                if !self.current().accepts_operation(id, generation)
                    || self.modal_open()
                    || self.edit.is_some()
                {
                    return;
                }
                match prepared
                    .as_ref()
                    .as_ref()
                    .map_err(Clone::clone)
                    .and_then(|menu| {
                        match action {
                            ShellUi::Classic(point) => menu.show(point),
                            // 表示要求の受理は属性の変更ではない。再読込で複数選択を消さない。
                            ShellUi::Properties => menu.show_properties().map(|()| false),
                        }
                        .map_err(|e| e.to_string())
                    }) {
                    Ok(true) => self.current().load(Destination::Refresh, context),
                    Ok(false) => {}
                    Err(e) => self.note = e,
                }
            }
            Message::WindowReady(source, result) => {
                self.busy = false;
                match result {
                    Err(e) => self.note = e.message(),
                    Ok(()) => {
                        if let Some((id, generation)) = source {
                            // 待ち時間中にロック、移動、編集を始めたタブは閉じない。
                            if self.edit.is_none()
                                && !self.modal_open()
                                && let Some(index) = self.tabs.iter().position(|t| {
                                    !t.locked
                                        && !t.loading
                                        && !t.filtering()
                                        && t.accepts_operation(id, generation)
                                })
                            {
                                // 最後の1枚も受領通知が届いてからホームに差し替える。
                                self.remove_tab(index);
                            } else {
                                self.note = crate::language::tr(
                                    "別のウィンドウに複製しました。元のタブは保持します",
                                )
                                .into();
                            }
                        }
                    }
                }
            }
            Message::Replayed(redo, id, generation, result) => {
                self.busy = false;
                let Some(report) = result else {
                    self.note = crate::language::tr("履歴の操作を完了できませんでした").into();
                    return;
                };
                self.journal.finish(redo, &report);
                self.note = report.note();
                if self.tags.follows_move(&report.done, false) {
                    self.save_tags(tags::Edit::Moved(report.done.clone(), redo));
                }
                for tab in &mut self.tabs {
                    if !tab.loading
                        && !tab.deferred
                        && let Some(names) =
                            tab.history.current().and_then(|p| report.affected.get(p))
                    {
                        let target = if tab.accepts_operation(id, generation) && !names.is_empty() {
                            Destination::Reveal(ItemChange::Transferred(names.clone()))
                        } else {
                            Destination::Refresh
                        };
                        tab.load(target, context);
                    }
                }
            }
            Message::RenameRejected(id, generation, pending, attempted, error) => {
                self.rename_follow.cancel();
                self.busy = false;
                // 待っている間に移動・選択変更・別の編集があればフォーカスを奪わない。
                let tab = &self.tabs[self.active];
                let (path, _) = pending.paths();
                if tab.accepts_operation(id, generation)
                    && tab.single_path().as_deref() == Some(path)
                    && self.edit.is_none()
                    && !self.modal_open()
                {
                    self.start_rename(path.to_path_buf());
                    if let (Some(edit), Some(RenameTarget::Folder(hint))) =
                        (&mut self.edit, &mut self.rename_hint)
                    {
                        edit.text = attempted;
                        hint.retry = Some(pending);
                    } else {
                        self.cancel_edit();
                    }
                }
                self.note = crate::language::tr(&error).into();
            }
            Message::OperationDone(id, generation, refresh, result) => {
                self.busy = false;
                // 出力前の中止や保存先ダイアログのEscでは、選択をそのまま残す。
                // 確定中の失敗は出力済みの項目があり得るため、一覧を再取得する。
                let archive = self.archive.take();
                let published = archive
                    .as_ref()
                    .is_none_or(|job| job.finishing.load(std::sync::atomic::Ordering::Relaxed));
                let refresh = refresh && published;
                if refresh
                    && result.is_ok()
                    && !matches!(result.as_ref(), Ok(Some(ItemChange::Recycled(_))))
                {
                    self.journal.invalidate_redo();
                }
                if let Ok(Some(ItemChange::Recycled(done))) = result.as_ref() {
                    if !done.record.is_empty() || done.unrecorded != 0 {
                        self.journal.record(done.record.clone());
                    }
                    self.note = recycle::notice(done);
                }
                if let Ok(Some(ItemChange::Created { record, .. })) = result.as_ref() {
                    self.journal.record(record.clone());
                }
                if let Ok(Some(ItemChange::Renamed(old, name, change))) = result.as_ref() {
                    self.journal.record(change.record.clone());
                    self.save_tags(if change.record.is_empty() {
                        tags::Edit::Rename(old.clone(), old.with_file_name(name))
                    } else {
                        tags::Edit::Moved(change.record.clone(), true)
                    });
                }
                if let Ok(Some(ItemChange::Opened(path))) = result.as_ref()
                    && let Some(store) = &self.store
                {
                    store.save(Save::Library(library::Edit::File(path.clone())));
                }
                if let Err(error) = result.as_ref() {
                    // ワーカーでは言語が未設定。固定の文言だけを翻訳し、OSの詳細は保つ。
                    self.note = crate::language::tr(error).to_owned();
                    self.rename_follow.cancel();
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
                    self.note = crate::language::tr("操作が完了しました").into();
                }
                if let Some(report) = archive.as_ref().and_then(|job| job.output_report()) {
                    if result.is_ok() {
                        self.note = crate::language::tr("展開結果").to_owned();
                    }
                    self.transfer_report = Some((self.note.clone(), report));
                }
                if refresh {
                    // タグ一覧は保存完了時の新しいパスで再検索する。古いタグ情報で
                    // 仮想タブを先に読み直すと、選択を引き継ぐ前に行が消えてしまう。
                    if index == self.active
                        && let Ok(Some(ItemChange::Renamed(old, name, _))) = result.as_ref()
                        && self.follow_tag_rename(old, name)
                    {
                        return;
                    }
                    let target = match result.as_ref() {
                        Ok(Some(change)) => Destination::Reveal(change.clone()),
                        _ => Destination::Refresh,
                    };
                    self.tabs[index].load(target, context);
                    self.rename_follow.reloading(&self.tabs[index], generation);
                }
            }
            Message::PrepareDrag(token, id, revision, index) => {
                let Some(tab) = self
                    .tabs
                    .iter()
                    .find(|tab| tab.id == id && tab.order_revision == revision)
                else {
                    return;
                };
                let Some(path) = tab.path(index) else { return };
                let Some(parent) = tab.history.current() else {
                    return;
                };
                let selection = tab
                    .selection
                    .contains(index)
                    .then(|| tab.selected_paths(parent.to_owned()));
                let failed = Message::DragReady(
                    token.clone(),
                    id,
                    revision,
                    Arc::new(Err(
                        crate::language::tr("ドラッグを準備できませんでした").into()
                    )),
                );
                _ = context.submit(
                    move |_| {
                        let paths = match selection {
                            Some(selected) => selected.collect(),
                            None => vec![path],
                        };
                        let result =
                            shell::menu::Prepared::prepare(&paths, || token.strong_count() == 0);
                        Message::DragReady(
                            token,
                            id,
                            revision,
                            Arc::new(result.map_err(|e| e.to_string())),
                        )
                    },
                    failed,
                );
            }
            Message::DragReady(token, id, revision, result) => {
                // 準備中にEsc、ボタンの解放、タブを閉じる操作があればWindowsに渡さない。
                let Some(ticket) = token.upgrade() else {
                    return;
                };
                if self.busy
                    || self.edit.is_some()
                    || self.modal_open()
                    || context.ctx().input(|i| {
                        i.key_pressed(egui::Key::Escape)
                            || i.pointer.primary_released()
                            || i.pointer
                                .latest_pos()
                                .is_some_and(|p| i.content_rect().contains(p))
                    })
                {
                    return;
                }
                let Some(tab) = self
                    .tabs
                    .iter_mut()
                    .find(|t| t.id == id && t.order_revision == revision && !t.loading)
                else {
                    return;
                };
                if ticket.set(()).is_err() {
                    return;
                }
                match result
                    .as_ref()
                    .as_ref()
                    .map_err(Clone::clone)
                    .and_then(|data| data.drag().map_err(|e| e.to_string()))
                {
                    Ok(true) => tab.load(Destination::Refresh, context),
                    Ok(false) => {}
                    Err(e) => {
                        self.note = crate::language::fill(
                            "ドラッグを開始できませんでした。{0}",
                            crate::language::tr(&e.to_string()),
                        )
                    }
                }
            }
            Message::DropFiles(transfer) => {
                if self.busy || self.edit.is_some() {
                    return;
                }
                self.busy = true;
                self.note.clear();
                self.current().last_click = None;
                self.current().last_blank_click = None;
                let tab = &self.tabs[self.active];
                self.transfer_target = tab
                    .history
                    .current()
                    .filter(|path| {
                        file_drop::same_folder(path, &transfer.destination)
                            || (matches!(transfer.items, file_drop::Items::Command(_))
                                && transfer
                                    .destination
                                    .parent()
                                    .is_some_and(|parent| file_drop::same_folder(path, parent)))
                    })
                    .map(|_| {
                        paste_wait::Target::new(
                            tab,
                            matches!(transfer.items, file_drop::Items::Clipboard(_)),
                        )
                    });
                let failed = Outcome::failed(transfer.destination.clone());
                let progress = Arc::default();
                self.transfer_progress = Some(Arc::clone(&progress));
                self.transfer_report = None;
                // 未確認の Shell 通知は共有割当だけに使用する。履歴の移動先は
                // このフラグと独立して記録されるので個人用だけなら通知を増やさない。
                let track_moves = !self.tags.empty();
                let language = crate::language::current();
                _ = context.submit(
                    move |_| language.with_active(|| transfer.run_tracked(track_moves, progress)),
                    Message::DropDone(Arc::new(failed)),
                );
            }
            Message::ReviewTransfer(plan) => {
                self.busy = false;
                self.review = Some(crate::transfer::Review::new(plan, context.ctx()));
            }
            Message::PropertyAction(action) => {
                use crate::properties::Action;
                let Some(dialog) = &mut self.properties else {
                    return;
                };
                if dialog.saving {
                    return;
                }
                match action {
                    Action::Close => self.properties = None,
                    Action::Save => dialog.save(context),
                    Action::Security => dialog.load_security(context),
                    Action::Windows => {
                        let path = dialog.path.clone();
                        self.properties = None;
                        self.prepare_shell(
                            ShellUi::Properties,
                            move || shell::menu::Prepared::new(&[path]),
                            context,
                        );
                    }
                }
            }
            Message::SecurityReady(token, result) => {
                if let Some(dialog) = &mut self.properties
                    && Arc::ptr_eq(&token, &dialog.token)
                {
                    dialog.finish_security(result);
                }
            }
            Message::PropertyReady(token, result) => {
                if let Some(dialog) = &mut self.properties
                    && Arc::ptr_eq(&token, &dialog.token)
                    && dialog.finish(result)
                {
                    let path = dialog.path.clone();
                    self.properties = None;
                    self.note = crate::language::tr("属性を保存しました").into();
                    let tab = self.current();
                    let action = if path.parent() == tab.history.current()
                        && let Some(name) = path.file_name()
                    {
                        Destination::Reveal(ItemChange::Published(name.into()))
                    } else {
                        Destination::Refresh
                    };
                    tab.load(action, context);
                }
            }
            Message::ArchiveOptions(accepted) => {
                if let Some(options) = self.archive_options.take()
                    && accepted
                    && let Some(job) = options.into_job()
                {
                    self.start_archive(job, context);
                }
            }
            Message::ResolveTransfer(accepted) => {
                if let Some(review) = self.review.take() {
                    if accepted {
                        self.busy = true;
                        review.submit(context);
                    } else {
                        self.transfer_target = None;
                        self.transfer_progress = None;
                        self.note = crate::language::tr("転送をキャンセルしました").into();
                    }
                }
            }
            Message::DropDone(outcome) => {
                self.transfer_progress = None;
                self.busy = false;
                if !outcome.history.is_empty() {
                    self.journal.record(outcome.history.clone());
                } else if !outcome.created.is_empty() {
                    self.journal.invalidate_redo();
                }
                if !outcome.sources.is_empty()
                    && self
                        .tags
                        .follows_move(&outcome.history, !outcome.tag_paths.is_empty())
                {
                    self.save_tags(tags::Edit::Transferred(
                        outcome.history.clone(),
                        outcome.tag_paths.clone(),
                    ));
                }
                self.note = match &outcome.result {
                    Ok(()) if outcome.skipped > 0 => crate::language::fill(
                        "転送処理が終了しました。{0} 件をスキップしました",
                        outcome.skipped,
                    ),
                    Ok(()) if outcome.mixed => crate::language::tr("転送が完了しました").into(),
                    Ok(()) if !outcome.sources.is_empty() => {
                        crate::language::tr("移動しました").into()
                    }
                    Ok(()) => crate::language::tr("コピーしました").into(),
                    Err(error) => crate::language::tr(error).into(),
                };
                if outcome.unrecorded > 0 {
                    self.note = crate::transfer::history_note(&self.note, &outcome);
                }
                outcome.renamed.append_to(&mut self.note);
                self.transfer_report = outcome
                    .issue_report
                    .as_ref()
                    .map(|report| (self.note.clone(), report.clone()));
                let target = self.transfer_target.take();
                // タブの切り替え後や一部だけ転送された場合も、関係する一覧を更新する。
                for (index, tab) in self.tabs.iter_mut().enumerate() {
                    if !tab.loading
                        && tab.history.current().is_some_and(|path| {
                            file_drop::same_folder(path, &outcome.destination)
                                || outcome
                                    .sources
                                    .iter()
                                    .any(|source| file_drop::same_folder(source, path))
                        })
                    {
                        let action = target.as_ref().map_or(Destination::Refresh, |target| {
                            target.destination(
                                tab,
                                &outcome.created,
                                index == self.active && self.edit.is_none(),
                            )
                        });
                        tab.load(action, context);
                    }
                }
            }
            Message::PreviewReady(id, result) => self.preview.accept(id, result),
            Message::Icons(batch) => {
                self.icons.loading = false;
                for (key, image) in batch.iter() {
                    if let Some(image) = image {
                        let handle = context.ctx().load_texture(
                            "shell",
                            image.clone(),
                            egui::TextureOptions::LINEAR,
                        );
                        self.icons.entries.insert(key.clone(), Some(handle));
                    }
                }
            }
            Message::Overlay(ticket, images, ok) => {
                self.icons
                    .overlays
                    .receive(ticket, &images, ok, &context.ctx())
            }
        }
    }

    pub fn load_icons(&mut self, context: &Workers) {
        let cache = &mut self.icons;
        if cache.loading || cache.pending.is_empty() {
            return;
        }
        let keys = std::mem::take(&mut cache.pending);
        cache.loading = true;
        _ = context.submit(
            move |token| {
                let batch = icons::load_batch(keys, || token.is_cancelled())
                    .into_iter()
                    .map(|(key, bytes)| {
                        let image = bytes
                            .and_then(|data| {
                                image::load_from_memory_with_format(&data, image::ImageFormat::Png)
                                    .ok()
                            })
                            .map(|bitmap| {
                                let rgba = bitmap.to_rgba8();
                                egui::ColorImage::from_rgba_unmultiplied(
                                    [rgba.width() as usize, rgba.height() as usize],
                                    &rgba,
                                )
                            });
                        (key, image)
                    })
                    .collect();
                Message::Icons(Arc::new(batch))
            },
            Message::Icons(Arc::default()),
        );
    }

    fn current(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    // WPF の NavigateToParent と同様に、直前の場所が親でなくても履歴を優先する。
    fn backspace(&mut self, context: &Workers) {
        self.stop_typing();
        let tab = &self.tabs[self.active];
        if tab.can_go_back() {
            self.update(Message::History(Direction::Back), context);
        } else if tab.history.location().is_some() && !tab.history.is_home() {
            // ドライブ直下からはホームへ。ロック中は元タブの履歴を変更しない。
            let parent = tab.history.parent().unwrap_or_default();
            if tab.locked {
                self.navigate(parent, context);
            } else {
                self.current()
                    .load(Destination::BackToParent(parent), context);
            }
        }
    }

    fn navigate(&mut self, path: PathBuf, context: &Workers) {
        self.navigate_to(path, false, context);
    }

    fn navigate_to(&mut self, path: PathBuf, address: bool, context: &Workers) {
        let target = if address {
            Destination::Address
        } else {
            Destination::Visit
        };
        self.cancel_edit();
        self.note.clear();
        if self.current().locked
            && self
                .current()
                .history
                .location()
                .is_none_or(|old| !same_location(old, &path))
        {
            let source = self.current().id;
            if self
                .redirects
                .get(&source)
                .is_some_and(|t| t.pending_path.as_ref() == Some(&path))
            {
                return;
            }
            self.cancel_redirect(source);
            let mut tab = Tab::new(self.next_tab);
            self.next_tab = self.next_tab.wrapping_add(1);
            tab.group = self.current().group;
            tab.load(target(path), context);
            if tab.loading {
                self.redirects.insert(source, tab);
            } else {
                self.insert_tab(self.active + 1, tab);
            }
            return;
        }
        self.current().load(target(path), context);
    }

    fn add_tab(&mut self, path: Option<PathBuf>, context: &Workers) {
        let (path, index, group) = if let Some(path) = path {
            // フォルダーを指定して別タブで開く場合は、選択タブの所属を継承しない。
            let index = if self.vertical && self.preferences.after_selected {
                self.active + 1
            } else {
                self.tabs.len()
            };
            (path, index, None)
        } else {
            let source = &self.tabs[self.active];
            let path = source
                .pending_path
                .clone()
                .or_else(|| source.history.location().map(Path::to_owned))
                .unwrap_or_default();
            let (index, group) = self.new_tab_position();
            (path, index, group)
        };
        let mut tab = Tab::new(self.next_tab);
        self.next_tab = self.next_tab.wrapping_add(1);
        tab.group = group;
        tab.load(Destination::Visit(path), context);
        self.insert_tab(index, tab);
    }

    fn remove_tab(&mut self, index: usize) {
        let next = self.after_close(index);
        let id = self.tabs[index].id;
        self.cancel_redirect(id);
        self.closed
            .borrow_mut()
            .record(self.tabs.remove(index), index, self.right_pane);
        self.ensure_home_if_empty();
        self.prune_groups();
        self.tab_history.close(id, self.tabs[next].id);
        self.switch(next);
    }

    fn insert_tab(&mut self, index: usize, mut tab: Tab) {
        tab.set_density(self.preferences.density);
        tab.explorer_order = self.preferences.explorer_order;
        let index = index.min(self.tabs.len());
        self.tabs.insert(index, tab);
        self.switch(index);
        self.normalize_tabs();
    }

    pub fn restoring_tab(&self) -> bool {
        let closed = self.closed.borrow();
        closed.restoring.is_some() || closed.ready.is_some()
    }

    pub fn can_restore(&self) -> bool {
        !self.closed.borrow().recent.is_empty() && !self.restoring_tab()
    }

    fn restore_tab(&mut self, id: u64, context: &Workers) {
        // ホームはディスクの読み直しが不要なので、その場で元の履歴を引き継げる。
        if self.restoring_tab() {
            return;
        }
        let mut closed = self.closed.borrow_mut();
        closed.loading_right = self.right_pane;
        if let Some(pos) = closed
            .recent
            .iter()
            .position(|t| t.id == id && t.history.current().is_none())
        {
            let entry = closed.recent.remove(pos);
            drop(closed);
            let mut tab = Tab::new(self.next_tab);
            self.next_tab = self.next_tab.wrapping_add(1);
            tab.history = entry.history;
            tab.locked = entry.locked;
            tab.group = entry.group;
            tab.sort = entry.sort;
            tab.mode = entry.mode;
            tab.density = entry.density;
            tab.font_size = entry.font_size;
            tab.preview = entry.view.preview;
            self.complete_restore(
                RestoredTab {
                    right: entry.right,
                    index: entry.index,
                    tab,
                },
                context,
            );
            return;
        }
        if let Some(tab) = closed.prepare(id, self.next_tab) {
            tab.explorer_order = self.preferences.explorer_order;
            self.next_tab = self.next_tab.wrapping_add(1);
            self.note.clear();
            tab.load(Destination::Refresh, context);
        }
    }

    fn complete_restore(&mut self, restored: RestoredTab, context: &Workers) {
        if self.closed.borrow().paired {
            self.closed.borrow_mut().ready = Some(restored);
        } else {
            self.insert_restored(restored, context);
        }
    }

    pub(crate) fn take_restored(&self) -> (Option<RestoredTab>, bool) {
        let mut closed = self.closed.borrow_mut();
        (closed.ready.take(), std::mem::take(&mut closed.prune))
    }

    pub(crate) fn insert_restored(&mut self, restored: RestoredTab, context: &Workers) {
        let RestoredTab {
            right,
            index,
            mut tab,
        } = restored;
        // 読み込んだ側と受け入れる側の番号は別管理。仮想フォルダーの処理も受け側で開始する。
        if self.closed.borrow().loading_right != self.right_pane {
            tab.id = self.next_tab;
            self.next_tab = self.next_tab.wrapping_add(1);
        }
        if right != self.right_pane || tab.group.is_some_and(|id| !self.groups.contains_key(&id)) {
            tab.group = None;
        }
        tab.explorer_order = self.preferences.explorer_order;
        if tab.history.special().is_some() {
            tab.load(Destination::Refresh, context);
        } else if tab.history.current().is_some() {
            tab.ensure_order(context);
        }
        self.insert_tab(index, tab);
    }

    fn switch(&mut self, index: usize) {
        self.cancel_paste_selection();
        if let Some(id) = self.tabs[index].group
            && let Some(group) = self.groups.get_mut(&id)
        {
            group.expanded = true;
        }
        self.tab_history.select(self.tabs[index].id);
        self.typing.reset();
        self.cancel_edit();
        self.active = index;
        self.current().last_blank_click = None;
        self.note.clear();
    }

    fn keyboard(&mut self, key: Key, context: &Workers) {
        if self.follow_rename_key(key) {
            return;
        }
        if self.tag_key_command(key, context) {
            return;
        }
        if !matches!(key, Key::Group(_)) {
            self.current().section_focus = None;
        }
        let message = match key {
            Key::Horizontal(direction) => {
                let tab = self.current();
                if tab.mode == crate::view::grid::Mode::Details && tab.history.current().is_some() {
                    tab.scroll_columns(direction);
                }
                return;
            }
            Key::Group(action) => return self.current().group_key(action, context),
            Key::FocusRow(movement) => return self.current().focus_row(movement),
            Key::ToggleRow => return self.current().toggle_cursor(),
            Key::Undo | Key::Redo => {
                if self.busy
                    || self.edit.is_some()
                    || self.modal_open()
                    || self.journal.is_executing()
                {
                    return;
                }
                let redo = matches!(key, Key::Redo);
                let Some(job) = self.journal.job(redo) else {
                    self.note = if redo {
                        crate::language::tr("やり直せる操作はありません")
                    } else {
                        crate::language::tr("元に戻せる操作はありません")
                    }
                    .into();
                    return;
                };
                self.busy = true;
                self.note.clear();
                let tab = self.current();
                let (id, generation) = (tab.id, tab.request);
                _ = context.submit(
                    move |_| Message::Replayed(redo, id, generation, Some(Arc::new(job()))),
                    Message::Replayed(redo, id, generation, None),
                );
                return;
            }
            Key::NewTab => Message::AddTab,
            Key::EditTags => return self.edit_selected_tags(context),
            Key::NewFolder => Message::Action(Action::Create(NewItem::Folder)),
            Key::NewTextFile => Message::Action(Action::Create(NewItem::TextFile)),
            Key::ReopenTab => {
                let latest = self.closed.borrow().recent.first().map(|t| t.id);
                if let Some(id) = latest {
                    self.restore_tab(id, context);
                }
                return;
            }
            Key::CloseTab => Message::CloseTab(self.current().id),
            Key::NextTab => Message::Switch(Some(self.cycle_tab(false))),
            Key::PreviousTab => Message::Switch(Some(self.cycle_tab(true))),
            Key::Address => Message::EditAddress,
            Key::Filter => Message::Filter,
            Key::Preview => {
                let tab = self.current();
                if tab.history.current().is_some() {
                    tab.preview = tab.preview.is_none().then_some(350.0);
                }
                return;
            }
            Key::Refresh => Message::Refresh,
            Key::Rename => Message::Action(Action::Rename),
            Key::Enter if self.tabs[self.active].bin.is_some() => {
                // ごみ箱の表示名を通常のパスとして開かず、選択中の項目の復元確認だけを開く。
                if !self.busy
                    && self.edit.is_none()
                    && !self.modal_open()
                    && !egui::Popup::is_any_open(&context.ctx())
                    && let Some(bin) = &mut self.current().bin
                {
                    bin.ask_restore();
                }
                return;
            }
            Key::Enter => {
                self.enter_selected(context);
                return;
            }
            Key::Properties => {
                if self.selected_tag_action(tag_view::Action::Properties, context)
                    || self.busy
                    || self.modal_open()
                    || self.edit.is_some()
                {
                    return;
                }
                let tab = self.current();
                let Some(folder) = tab.history.current() else {
                    return;
                };
                if tab.loading || tab.filtering() {
                    return;
                }
                if let Some(path) = tab.single_path() {
                    self.properties = Some(crate::properties::Dialog::load(path, context));
                    return;
                }
                if tab.selection.count(tab.order.visible.len()) > 1 {
                    let paths = tab.selected_paths(folder.into());
                    self.prepare_shell(
                        ShellUi::Properties,
                        move || shell::menu::Prepared::new(&paths.collect()),
                        context,
                    );
                    return;
                }
                Message::Action(Action::Properties)
            }
            Key::Move(movement, extend) => {
                self.note.clear();
                self.current().move_cursor(movement, extend);
                return;
            }
            Key::Zoom(direction) => {
                self.current().zoom(direction);
                return;
            }
            Key::Copy => Message::Action(Action::Copy),
            Key::Extract(smart) => Message::Action(Action::Archive(if smart {
                crate::archive::Mode::Smart
            } else {
                crate::archive::Mode::Choose
            })),
            Key::Cut => Message::Action(Action::Cut),
            Key::Paste if self.current().loading => {
                self.wait_for_paste();
                return;
            }
            Key::Paste => Message::Action(Action::Paste),
            Key::MouseBack
                if self.preferences.mouse_parent
                    && self.tabs[self.active].pending_server.is_none() =>
            {
                let history = &self.tabs[self.active].history;
                // 直前が親なら履歴を戻すと「進む」で元の子フォルダーへ戻れる。
                if history.back().is_some()
                    && history.back() == history.current().and_then(Path::parent)
                {
                    Message::History(Direction::Back)
                } else {
                    Message::Up
                }
            }
            // 親への新規移動は「進む」の履歴を消す。通常はツールバーと同じ履歴を使う。
            Key::MouseBack | Key::Back => Message::History(Direction::Back),
            Key::Forward => Message::History(Direction::Forward),
            Key::Up => Message::Up,
            Key::PermanentDelete => {
                self.prepare_permanent(context);
                return;
            }
            Key::Recycle if self.current().bin.is_some() => {
                // ごみ箱内の Delete も元の場所には触れず、専用の完全削除確認へ進む。
                self.prepare_permanent(context);
                return;
            }
            Key::Recycle => Message::Action(Action::Recycle),
            Key::ClearSelection => {
                self.current().pending_paste = None;
                // マウス操作を Esc で中止するときは、操作前の選択を維持する。
                let ctx = context.ctx();
                if self.edit.is_some()
                    || self.modal_open()
                    || egui::Popup::is_any_open(&ctx)
                    || ctx.input(|i| i.pointer.primary_down() || i.pointer.primary_released())
                {
                    return;
                }
                let tab = self.current();
                if let Some(bin) = &mut tab.bin {
                    bin.clear_selection();
                } else {
                    // WPF と同じく現在行にフォーカスを残し、次の Shift 選択はそこから始める。
                    tab.selection = Arc::default();
                    tab.anchor = tab.cursor;
                    tab.last_click = None;
                    tab.last_blank_click = None;
                }
                return;
            }
            Key::SelectAll if self.current().bin.is_some() => {
                if let Some(bin) = self.current().bin.as_mut() {
                    bin.select_all();
                }
                return;
            }
            Key::SelectAll => {
                self.note.clear();
                self.current().select_all();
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
        let tab = self.current();
        tab.reveal_position = tab
            .single_index()
            .and_then(|index| tab.visible_position(index));
        tab.horizontal_offset = 0.0;
        self.begin_edit(EditKind::Rename(path), name);
    }

    fn begin_edit(&mut self, kind: EditKind, text: String) {
        self.completion.clear();
        self.typing.reset();
        self.rename_hint = match &kind {
            EditKind::Rename(path) => {
                rename_paths::hint(&self.tabs[self.active], path).map(RenameTarget::Folder)
            }
            _ => None,
        };
        self.edit_id = self.edit_id.wrapping_add(1);
        self.edit = Some(Edit {
            id: self.edit_id,
            kind,
            text,
        });
    }

    fn cancel_edit(&mut self) {
        self.completion.clear();
        self.rename_hint = None;
        if self
            .edit
            .as_ref()
            .is_some_and(|e| matches!(e.kind, EditKind::Rename(_)))
        {
            self.note.clear();
        }
        self.edit = None;
    }

    fn submit(&mut self, context: &Workers) {
        // ごみ箱への移動は確認中の項目に対する専用の通知だけを受け付ける。
        if matches!(
            self.edit.as_ref().map(|edit| &edit.kind),
            Some(EditKind::Recycle(_))
        ) {
            return;
        }
        // 無効な名前なら入力欄を残し、同じ場所で修正できるようにする。
        if let Some(Edit {
            kind: EditKind::Rename(_),
            text,
            ..
        }) = &self.edit
        {
            // WPF と同じく空の入力では元の名前に戻す。ファイル操作は発行しない。
            if text.trim().is_empty() {
                self.cancel_edit();
                return;
            }
            if let Err(error) = shell::validate_name(text.trim()) {
                self.note = crate::language::tr(&error.to_string()).to_owned();
                self.edit_id = self.edit_id.wrapping_add(1);
                if let Some(edit) = self.edit.as_mut() {
                    edit.id = self.edit_id;
                }
                return;
            }
        }
        let Some(edit) = self.edit.take() else { return };
        self.completion.clear();
        match edit.kind {
            EditKind::Filter => {
                let tab = self.current();
                if tab.loading || tab.sort_task.is_some() {
                    tab.select_first = true;
                } else {
                    tab.select_top();
                }
            }
            EditKind::Address => self.address(&edit.text, context),
            EditKind::Command => self.execute(&edit.text, context),
            // 通常の入力確定では完全削除しない。確認画面の「はい」だけが実行できる。
            EditKind::Permanent(_) | EditKind::DeleteFailure | EditKind::Recycle(_) => {}
            EditKind::Rename(path) => {
                self.note.clear();
                let name = edit.text.trim();
                if path.file_name() != Some(OsStr::new(name)) {
                    self.rename(path, name.to_owned(), context);
                } else {
                    self.rename_hint = None;
                }
                for key in std::mem::take(&mut self.rename_follow.after_submit) {
                    self.keyboard(key, context);
                }
            }
        }
    }

    fn rename(&mut self, path: PathBuf, text: String, context: &Workers) {
        let hint = self.rename_hint.take();
        if self.busy {
            return;
        }
        let tab = &self.tabs[self.active];
        // /ren は編集欄を経由しない。コマンドで確定した一覧の行を同様に照合する。
        // タグ一覧が差し替わった場合、同じ名前の通常行へは操作を引き継がない。
        let hint = match hint {
            Some(RenameTarget::Tagged(target)) => target.hint(self, &path),
            Some(RenameTarget::Folder(hint)) => Some(hint),
            None => rename_paths::hint(tab, &path),
        };
        let Some(hint) = hint else {
            self.note = crate::language::tr("対象を確認できませんでした").into();
            return;
        };
        self.busy = true;
        self.rename_follow.begin(tab, &path);
        let (id, generation) = (tab.id, tab.request);
        let done = move |result| Message::OperationDone(id, generation, true, Arc::new(result));
        _ = context.submit(
            move |_| {
                let pending = match crate::journal::rename::Pending::capture(&path, &text, hint) {
                    Ok(pending) => pending,
                    Err(error) => return done(Err(shell::rename_error(&path, error))),
                };
                let directory = pending.directory();
                let record = match watch::during_rename(&path, directory, || pending.execute()) {
                    Ok(record) => record,
                    Err(error) => {
                        let error = shell::rename_error(&path, error);
                        if pending.still_current() {
                            return Message::RenameRejected(
                                id,
                                generation,
                                Box::new(pending),
                                text,
                                error,
                            );
                        }
                        return done(Err(error));
                    }
                };
                done(Ok(Some(ItemChange::Renamed(
                    path,
                    text.into(),
                    rename_paths::Completion { record, directory },
                ))))
            },
            done(Err("名前変更の結果を受信できませんでした".into())),
        );
    }

    fn pin_folder(&mut self, path: PathBuf, context: &Workers) {
        if !self.library_ready {
            return;
        }
        let mut favorite = self
            .library
            .find(&path)
            .cloned()
            .unwrap_or_else(|| library::Favorite::new(&path));
        favorite.pinned = true;
        self.update(
            Message::FavoriteEdit(library::Edit::Save(favorite)),
            context,
        );
    }

    fn classic(
        &mut self,
        point: POINT,
        prepare: impl FnOnce() -> windows::core::Result<shell::menu::Prepared> + Send + 'static,
        context: &Workers,
    ) {
        self.prepare_shell(ShellUi::Classic(point), prepare, context);
    }

    fn prepare_shell(
        &mut self,
        action: ShellUi,
        prepare: impl FnOnce() -> windows::core::Result<shell::menu::Prepared> + Send + 'static,
        context: &Workers,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        let tab = self.current();
        let (id, generation) = (tab.id, tab.request);
        let done = move |result| Message::ShellReady(id, generation, action, Arc::new(result));
        _ = context.submit(
            move |_| done(prepare().map_err(|e| e.to_string())),
            done(Err(crate::language::tr(match action {
                ShellUi::Properties => "プロパティを表示できませんでした",
                ShellUi::Classic(_) => "メニューを準備できませんでした",
            })
            .into())),
        );
    }

    fn start_shortcut(&mut self, target: PathBuf, context: &Workers) {
        self.run_background(
            move || {
                shell::shortcut::start_menu(&target)
                    .map(|()| None)
                    .map_err(|e| e.to_string())
            },
            false,
            context,
        );
    }

    fn start_archive(&mut self, job: crate::archive::Job, context: &Workers) {
        let tab = &self.tabs[self.active];
        let Some(parent) = tab.history.current() else {
            return;
        };
        if self.busy || tab.loading || tab.filtering() || self.edit.is_some() {
            return;
        }
        let paths = tab.selected_paths(parent.into());
        if !job.mode.packing()
            && (!paths.only_archives()
                || (job.mode == crate::archive::Mode::Choose
                    && tab.selection.count(tab.order.visible.len()) != 1))
        {
            self.note = crate::language::tr(
                "展開するZIPまたは7zを選択してください。展開先を指定する場合は1件だけ選択します",
            )
            .into();
            return;
        }
        let owner = shell::picker::Owner::current();
        let job = Arc::new(job);
        self.transfer_report = None;
        self.archive = Some(job.clone());
        self.run_background(
            move || {
                job.run(paths, owner)
                    .map(|name| name.and_then(|first| job.published_change(first)))
            },
            true,
            context,
        );
    }

    fn action(&mut self, action: Action, context: &Workers) {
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
            Action::Archive(mode) => self.start_archive(crate::archive::Job::new(mode), context),
            Action::Layout(mode) => self.update(Message::ViewMode(mode), context),
            Action::Order(sort) => {
                // 列見出しのクリックとは違い、チェック済みの項目を選び直しても反転しない。
                tab.sort = sort;
                tab.request_order(context);
            }
            Action::NewShortcut => {
                let (id, generation) = (tab.id, tab.request);
                let owner = shell::picker::Owner::current();
                self.busy = true;
                self.note.clear();
                let done = move |result: OperationResult| {
                    // キャンセルや作成失敗では再列挙せず、元の行選択を残す。
                    Message::OperationDone(id, generation, result.is_ok(), Arc::new(result))
                };
                _ = context.submit(
                    move |_| {
                        done(
                            shell::shortcut::choose_target(owner, &parent)
                                .map(|name| Some(ItemChange::Published(name))),
                        )
                    },
                    done(Err("ショートカットを作成できませんでした".into())),
                );
            }
            Action::GroupBy(by) => {
                tab.mode = view::grid::Mode::Details;
                tab.grouping.by = by;
                tab.grouping.folded.clear();
                tab.request_order(context);
            }
            Action::ClassicBackground(point) => self.classic(
                point,
                move || shell::menu::Prepared::background(parent),
                context,
            ),
            Action::CopyPath => self.run(Operation::CopyPath(parent), false, context),
            Action::Terminal => self.run(Operation::Terminal(parent), false, context),
            Action::Pin => self.pin_folder(parent, context),
            Action::PinToStart => self.start_shortcut(parent, context),
            Action::PasteShortcut => self.run_background(
                move || {
                    shell::shortcut::paste(&parent)
                        .map(|name| Some(ItemChange::Published(name)))
                        .map_err(|e| e.to_string())
                },
                true,
                context,
            ),
            Action::Refresh => self.update(Message::Refresh, context),
            Action::Properties => {
                self.properties = Some(crate::properties::Dialog::load(parent, context));
            }
            Action::Paste => self.update(
                Message::DropFiles(Transfer {
                    tab_probe: None,
                    items: file_drop::Items::Clipboard(None),
                    destination: parent,
                    effect: file_drop::Effect::Copy,
                }),
                context,
            ),
            Action::Create(kind) => {
                // ワーカーではUIスレッドの表示言語を参照できないため、依頼時に名前を決める。
                let stem = crate::language::tr(kind.default_stem());
                self.run_background(
                    move || {
                        kind.create_localized(&parent, stem)
                            .map(|(name, file)| {
                                Some(ItemChange::Created {
                                    record: crate::journal::Step::created(
                                        &parent.join(&name),
                                        file,
                                    ),
                                    name,
                                    rename: true,
                                })
                            })
                            .map_err(|e| e.to_string())
                    },
                    true,
                    context,
                )
            }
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
            Action::Rename => {
                // 複数選択中の F2 でも編集対象は現在の 1 行だけに限定する。
                if tab.selection.count(tab.order.visible.len()) > 1
                    && let Some(index) =
                        tab.cursor
                            .filter(|&i| tab.selection.contains(i))
                            .or_else(|| {
                                tab.order
                                    .visible
                                    .iter()
                                    .copied()
                                    .find(|&i| tab.selection.contains(i))
                            })
                {
                    tab.select(index, false, false);
                }
                if let Some(path) = tab.single_path() {
                    self.start_rename(path);
                }
            }
            Action::Copy | Action::Cut | Action::Recycle => {
                if tab.selection.count(tab.order.visible.len()) == 0 {
                    return;
                }
                let paths = tab.selected_paths(parent);
                if matches!(action, Action::Recycle) {
                    self.prepare_recycle(paths, context);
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

    fn open_row(&mut self, index: usize, context: &Workers) {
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

    fn run(&mut self, operation: Operation, refresh: bool, context: &Workers) {
        let language = crate::language::current();
        self.run_background(
            move || {
                // ライブラリがエラーを日本語の文字列にまとめる前に、コマンド欄と同じく
                // 操作時の言語で案内し、Windows が返した詳細は残す。
                if let Operation::Terminal(path) = &operation {
                    use shell::terminal::{Program, open_with};
                    return open_with(Program::Default, path)
                        .map(|_| None)
                        .map_err(|e| {
                            language.setting_error("ターミナルを開けませんでした（{0}）", &e)
                        });
                }
                let opened = if let Operation::Open(path) = &operation {
                    Some(ItemChange::Opened(path.clone()))
                } else {
                    None
                };
                operation.run().map(|()| opened)
            },
            refresh,
            context,
        );
    }

    fn run_background(
        &mut self,
        operation: impl FnOnce() -> OperationResult + Send + 'static,
        refresh: bool,
        context: &Workers,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.note.clear();
        let id = self.current().id;
        let generation = self.current().request;
        _ = context.submit(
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
mod archive_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflict_file_icons_share_the_list_cache_without_touching_source_files() {
        let mut icons = IconCache::default();
        icons.file_image(Path::new(r"\\server\share\比較.txT"));
        icons.image(&Entry::new("名前.Txt".into(), 0, 1, 0));
        icons.file_image(Path::new(".env"));
        icons.file_image(Path::new("README"));
        assert_eq!(
            icons.pending,
            [
                IconKey::Extension("TXT".into()),
                IconKey::Extension(String::new())
            ]
        );
    }

    #[test]
    fn window_move_waits_for_confirmation_and_preserves_changed_tabs() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.tabs.push(Tab::new(9));
        let source = Some((9, app.tabs[1].request));
        app.update(
            Message::WindowReady(
                source,
                Err(crate::window_transfer::TransferError::Interrupted),
            ),
            &workers,
        );
        assert_eq!(app.tabs.len(), 2);
        app.tabs[1].locked = true;
        app.update(Message::WindowReady(source, Ok(())), &workers);
        assert_eq!(app.tabs.len(), 2);
        app.tabs[1].locked = false;
        app.update(Message::WindowReady(None, Ok(())), &workers);
        assert_eq!(app.tabs.len(), 2);
        app.update(Message::WindowReady(source, Ok(())), &workers);
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(app.tabs[0].id, 0);
    }

    #[test]
    fn last_tab_becomes_home_only_after_an_acknowledged_move() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(r"C:\資料".into());
        app.current().filter = "検索".into();
        assert!(app.detachable(0).is_none());
        app.current().filter.clear();
        let source = Some((0, app.current().request));
        assert_eq!(app.detachable(0), Some(0));
        app.update(Message::CloseTab(0), &workers);
        app.update(
            Message::WindowReady(
                source,
                Err(crate::window_transfer::TransferError::Interrupted),
            ),
            &workers,
        );
        app.update(Message::WindowReady(None, Ok(())), &workers);
        assert_eq!(app.tabs[0].id, 0);
        assert!(!app.can_restore());
        app.current().request.advance();
        app.update(Message::WindowReady(source, Ok(())), &workers);
        assert_eq!(app.tabs[0].id, 0);
        let current = Some((0, app.current().request));
        app.update(Message::WindowReady(current, Ok(())), &workers);
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(app.active, 0);
        assert_ne!(app.tabs[0].id, 0);
        assert!(app.tabs[0].history.is_home());
        assert!(app.can_restore());
        assert_eq!(app.closed.borrow().recent.len(), 1);
    }

    #[test]
    fn restored_tabs_load_only_the_active_folder() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(PathBuf::new());
        let mut other = Tab::new(1);
        other.history.visit(std::env::temp_dir());
        other.filter = "*.txt".into();
        app.tabs.push(other);
        let session = crate::session::Session::capture(&app, None);
        let mut restored = Explorer::create(None);
        restored.restore_session(session);
        restored.activate_deferred(&workers);
        assert!(restored.current().history.is_home());
        assert!(restored.tabs[1].deferred);
        assert!(!restored.tabs[1].loading);
        restored.switch(1);
        restored.activate_deferred(&workers);
        assert!(restored.current().loading);
        assert!(!restored.current().deferred);
        assert_eq!(restored.current().filter, "*.txt");
        let generation = restored.current().request;
        restored.activate_deferred(&workers);
        assert!(generation == restored.current().request);
        restored.current().cancel_tasks();
    }

    #[test]
    fn cloud_column_follows_the_open_folder_in_each_pane() {
        let mut left = Explorer::create(None);
        left.columns.apply_shared(&serde_json::json!({
            "DetailsColumns": [{"Id":"CloudStatus", "IsVisible":true, "DisplayIndex":1}]
        }));
        left.current().history.visit(r"C:\OneDrive".into());
        // 検出前は WPF の表示設定だけで状態列を出さない。
        assert!(!left.current_layout().visible(Column::Cloud));
        let root = |path: &str| Place {
            label: "OneDrive".into(),
            path: path.into(),
            network: false,
            capacity: None,
            cloud: true,
        };
        left.replace_places(Arc::new((
            vec![
                root(r"C:\OneDrive"),
                root(r"D:\OneDrive - 会社"),
                root(r"E:\OneDrive - Équipe"),
            ],
            vec![],
        )));
        let mut right = Explorer::create(None);
        right.sync_library(&left);
        right.columns = left.columns.clone();
        for path in [
            r"C:\",
            r"C:\OneDriveBackup",
            r"C:\OneDrive\..\資料",
            r"X:\OneDrive",
            "",
            fast_explorer::navigation::BIN,
        ] {
            right.current().history.visit(path.into());
            assert!(!right.current_layout().available(Column::Cloud), "{path}");
            assert!(!right.current_layout().visible(Column::Cloud), "{path}");
            assert!(left.current_layout().visible(Column::Cloud));
        }
        for path in [
            r"c:\onedrive\資料",
            r"D:\OneDrive - 会社\共有\仕事",
            r"e:\onedrive - équipe\製品",
        ] {
            right.current().history.visit(path.into());
            assert!(right.current_layout().visible(Column::Cloud), "{path}");
        }
        right.columns.edit(Change::Show(Column::Cloud, false), None);
        assert!(right.current_layout().available(Column::Cloud));
        assert!(!right.current_layout().visible(Column::Cloud));
    }

    #[test]
    fn drive_media_ignores_replaced_roots_and_updates_both_panes() {
        let mut left = Explorer::create(None);
        let mut right = Explorer::create(None);
        let workers = Workers::new(egui::Context::default());
        let drive = |letter: &str, network, capacity| Place {
            label: letter.into(),
            path: format!(r"{letter}\").into(),
            network,
            capacity,
            cloud: false,
        };
        let roots = || {
            Arc::new((
                vec![],
                vec![
                    drive("C:", false, Some((4, 5))),
                    drive("E:", false, None),
                    drive("M:", true, None),
                ],
            ))
        };
        left.places = roots();
        right.sync_library(&left);
        let mut usb = drive("E:", false, Some((10, 20)));
        usb.label = "USB (E:)".into();
        let response = Arc::new(vec![
            usb,
            drive("C:", false, Some((2, 9))),
            drive("M:", false, Some((1, 8))),
        ]);
        let message = |ticket| Message::DriveMedia(ticket, response.clone());
        left.update(message(roots()), &workers);
        assert_eq!(left.places.1[1].capacity, None);
        left.places_dirty = true;
        left.update(message(left.places.clone()), &workers);
        assert_eq!(left.places.1[1].capacity, None);
        left.places_dirty = false;
        left.update(message(left.places.clone()), &workers);
        right.sync_library(&left);
        assert_eq!(right.places.1[0].capacity, Some((4, 5)));
        assert_eq!(right.places.1[1].capacity, Some((10, 20)));
        assert_eq!(right.places.1[1].label, "USB (E:)");
        assert_eq!(right.places.1[2].capacity, None);
        assert!(Arc::ptr_eq(&right.places, &left.places));
    }

    #[test]
    fn drive_removal_and_redirected_known_folders_reach_both_panes() {
        let mut left = Explorer::create(None);
        let mut right = Explorer::create(None);
        let place = |s: &str| Place {
            label: "ドキュメント".into(),
            path: s.into(),
            network: false,
            capacity: None,
            cloud: false,
        };
        left.replace_places(Arc::new((
            vec![place(r"C:\Docs")],
            vec![place(r"X:\"), place(r"Y:\")],
        )));
        right.sync_library(&left);
        for drive in [r"X:\test", r"Y:\test"] {
            right.tree.insert(
                drive.into(),
                TreeState {
                    expanded: true,
                    children: None,
                },
            );
        }
        left.replace_places(Arc::new((vec![place(r"Y:\移動先")], vec![place(r"Y:\")])));
        right.sync_library(&left);
        assert_eq!(right.places.0[0].path, Path::new(r"Y:\移動先"));
        assert_eq!(right.tree.len(), 1);
        assert!(right.tree.contains_key(Path::new(r"Y:\test")));
    }

    #[test]
    fn mouse_history_reselects_child_and_returns_focus_to_the_list() {
        use egui::{Event, PointerButton as Button};
        let (mut app, mut screen) = list_screen(0);
        app.vertical = true;
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let child = root.join("src");
        app.current().history.visit(root.into());
        app.current().history.visit(child.clone());
        let workers = Workers::new(screen.ctx.clone());
        screen.draw(&mut app, vec![]);
        let send = |app: &mut Explorer, screen: &mut TestScreen, event: Event| {
            let mut input = egui::RawInput {
                events: vec![event],
                ..Default::default()
            };
            screen.screen.shortcuts(&mut input, &screen.ctx);
            for message in screen.draw(app, input.events) {
                app.update(message, &workers);
            }
            let limit = Instant::now() + Duration::from_secs(10);
            while app.current().loading {
                assert!(Instant::now() < limit);
                if let Some(msg) = workers.next() {
                    app.update(msg, &workers);
                } else {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        };
        let side = |button, pressed| Event::PointerButton {
            button,
            pressed,
            pos: egui::pos2(241., 167.),
            modifiers: Default::default(),
        };
        send(&mut app, &mut screen, side(Button::Extra1, true));
        assert_eq!(app.current().single_path(), Some(child.clone()));
        send(&mut app, &mut screen, side(Button::Extra1, false));
        assert_eq!(app.current().history.current(), Some(root));
        send(&mut app, &mut screen, side(Button::Extra2, true));
        assert_eq!(app.current().history.current(), Some(child.as_path()));
        send(&mut app, &mut screen, side(Button::Extra1, true));
        send(
            &mut app,
            &mut screen,
            Event::Key {
                key: egui::Key::Enter,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            },
        );
        assert_eq!(app.current().history.current(), Some(child.as_path()));
        app.current().history.visit(root.join("tests"));
        send(&mut app, &mut screen, side(Button::Extra1, true));
        assert_eq!(app.current().history.current(), Some(child.as_path()));
        send(&mut app, &mut screen, side(Button::Extra2, true));
        assert_eq!(
            app.current().history.current(),
            Some(root.join("tests").as_path())
        );
        app.preferences.mouse_parent = true;
        send(&mut app, &mut screen, side(Button::Extra1, true));
        assert_eq!(app.current().history.current(), Some(root));
    }

    #[test]
    fn home_cancels_pending_load_and_restores_without_a_file_path() {
        let workers = Workers::new(egui::Context::default());
        let (mut app, mut screen) = list_screen(8);
        let previous = app.current().history.current().unwrap().to_owned();
        let old = app.current().request.advance();
        app.current().pending = Some(Destination::Visit("old".into()));
        app.update(Message::Home, &workers);
        app.current().receive(old, &Ok(Loaded::default()));
        assert!(app.current().history.is_home());
        assert!(app.current().history.current().is_none());
        assert!(app.current().entries.is_empty());
        assert_eq!(app.current().history.back(), Some(previous.as_path()));
        app.update(Message::Action(Action::Paste), &workers);
        assert!(!app.busy);
        screen.draw(&mut app, vec![]);
        app.update(Message::AddTab, &workers);
        app.update(Message::CloseTab(0), &workers);
        app.update(Message::Keyboard(Key::ReopenTab), &workers);
        assert_eq!(app.tabs.len(), 2);
        assert!(app.current().history.is_home());
        assert_eq!(app.current().history.back(), Some(previous.as_path()));
        assert!(!app.current().loading);
        app.current().history.step(Direction::Back);
        app.update(Message::History(Direction::Forward), &workers);
        assert!(app.current().history.is_home());
    }

    #[test]
    fn control_boundaries_and_escape_follow_the_visible_rows() {
        use egui::{Event, Key as K, Modifiers};
        let (mut app, mut screen) = list_screen(6);
        let workers = Workers::new(screen.ctx.clone());
        let tab = app.current();
        // 絞り込み後の表示順と、ファイル列挙時の添字を意図的に変える。
        tab.set_order(&Arc::new(ListOrder::new(
            &tab.entries,
            Arc::new(vec![5, 3, 2, 0]),
            Sort::default(),
            String::new(),
            || false,
        )));
        tab.select(3, false, false);
        let mut send = |app: &mut Explorer, key, ctrl, shift| {
            let mut input = egui::RawInput {
                events: vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers {
                        ctrl,
                        command: ctrl,
                        shift,
                        ..Default::default()
                    },
                }],
                ..Default::default()
            };
            screen.screen.shortcuts(&mut input, &screen.ctx);
            for message in screen.draw(app, input.events) {
                app.update(message, &workers);
            }
        };
        send(&mut app, K::End, true, true);
        assert_eq!(app.current().cursor, Some(0));
        assert_eq!(app.current().selection.count(4), 3);
        send(&mut app, K::Home, true, true);
        assert_eq!(app.current().selection.count(4), 2);
        assert_eq!(app.current().cursor, Some(5));
        send(&mut app, K::Escape, false, false);
        assert_eq!(app.current().selection.count(4), 0);
        assert_eq!(app.current().cursor, Some(5));
        send(&mut app, K::End, true, true);
        assert_eq!(app.current().selection.count(4), 4);
        send(&mut app, K::Home, true, false);
        assert_eq!(app.current().cursor, Some(5));
        assert_eq!(app.current().selection.count(4), 4);
        send(&mut app, K::End, true, false);
        assert_eq!(app.current().cursor, Some(0));
        assert_eq!(app.current().selection.count(4), 4);
        send(&mut app, K::ArrowUp, true, false);
        assert_eq!(app.current().cursor, Some(2));
        assert_eq!(app.current().anchor, Some(5));
        send(&mut app, K::Space, true, false);
        assert!(!app.current().selection.contains(2));
        assert_eq!(app.current().selection.count(4), 3);
    }

    #[test]
    fn marquee_uses_display_order_and_adds_only_once() {
        let mut tab = Tab::new(1);
        tab.entries = Arc::new(vec![
            Entry::new("A.txt".into(), 0, 1, 0),
            Entry::new("別.log".into(), 0, 100, 0),
            Entry::new("B.txt".into(), 0, 2, 0),
            Entry::new("C.txt".into(), 0, 4, 0),
        ]);
        tab.set_order(&Arc::new(ListOrder::new(
            &tab.entries,
            Arc::new(vec![3, 2, 1, 0]),
            Sort::default(),
            "*.txt".into(),
            || false,
        )));
        tab.select_marquee(1..3, false, true);
        assert_eq!(tab.cursor, Some(2));
        assert_eq!(tab.anchor, Some(2));
        assert_eq!(tab.selection.file_bytes(), Some(3));
        tab.select_marquee(0..2, true, false);
        assert_eq!(tab.selection.count(3), 3);
        assert_eq!(tab.selection.file_bytes(), Some(7));
        tab.select_marquee(3..3, true, true);
        assert_eq!(tab.selection.count(3), 3);
        tab.select_marquee(3..3, false, true);
        assert_eq!(tab.cursor, None);
        assert_eq!(tab.selection.count(3), 0);
        tab.select_marquee(0..3, false, false);
        assert!(tab.selection.all);
        assert_eq!(tab.selection.file_bytes(), Some(7));
    }

    fn pointer(x: f32, y: f32, pressed: bool, ctrl: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos: egui::pos2(x, y),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers {
                ctrl,
                ..Default::default()
            },
        }
    }

    // 本番と同じ画面にマウス操作を送り、描画後に届くメッセージを確認する。
    fn list_screen(count: usize) -> (Explorer, TestScreen) {
        let mut app = Explorer::create(None);
        app.probe.path = None;
        let tab = app.current();
        tab.history.visit(PathBuf::from("テスト"));
        tab.entries = Arc::new(
            (0..count)
                .map(|i| Entry::new(format!("資料{i}.txt").into(), 0, 1, 0))
                .collect(),
        );
        tab.order = Arc::new(ListOrder::new(
            &tab.entries,
            Arc::new((0..count).collect()),
            Sort::default(),
            String::new(),
            || false,
        ));
        let ctx = egui::Context::default();
        view::install_fonts(&ctx);
        (
            app,
            TestScreen {
                ctx,
                screen: view::Screen::default(),
            },
        )
    }

    #[test]
    fn property_dialog_close_preserves_the_selected_paths_and_ignores_stale_security()
    -> io::Result<()> {
        use crate::properties::Action as PropertyAction;
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("資料1.txt");
        std::fs::write(&path, b"sample")?;
        let (mut app, screen) = list_screen(2);
        let ctx = Workers::new(screen.ctx.clone());
        app.current().history.visit(temp.path().to_owned());
        app.current().select(1, false, false);
        app.update(Message::Keyboard(crate::keyboard::Key::Properties), &ctx);
        let dialog = app.properties.as_ref().unwrap();
        assert_eq!(dialog.path, path);
        let stale = dialog.token.clone();
        app.update(Message::PropertyAction(PropertyAction::Close), &ctx);
        assert_eq!(app.current().single_path(), Some(path));
        app.current().select(0, true, false);
        let selected = || temp.path().to_owned();
        let paths = app.current().selected_paths(selected()).collect();
        assert_eq!(paths.len(), 2);
        // 余白の場合は現在のフォルダー。シェルには選択を変えずに同じ2件を渡せる。
        app.update(Message::Action(Action::Properties), &ctx);
        assert_eq!(app.properties.as_ref().unwrap().path, temp.path());
        app.update(Message::SecurityReady(stale, Err("別の項目".into())), &ctx);
        let dialog = app.properties.as_ref().unwrap();
        assert!(!dialog.has_security_result());
        let current = dialog.token.clone();
        app.update(
            Message::SecurityReady(current, Err("取得失敗".into())),
            &ctx,
        );
        assert!(app.properties.as_ref().unwrap().has_security_result());
        app.update(Message::PropertyAction(PropertyAction::Close), &ctx);
        assert!(app.properties.is_none());
        assert_eq!(app.current().selected_paths(selected()).collect(), paths);
        Ok(())
    }

    struct TestScreen {
        ctx: egui::Context,
        screen: view::Screen,
    }

    impl TestScreen {
        fn draw(&mut self, app: &mut Explorer, events: Vec<egui::Event>) -> Vec<Message> {
            self.draw_at(app, egui::vec2(1160., 760.), 1., events)
        }

        fn draw_at(
            &mut self,
            app: &mut Explorer,
            size: egui::Vec2,
            scale: f32,
            events: Vec<egui::Event>,
        ) -> Vec<Message> {
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&input.viewport_id)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            if app.edit.is_some() {
                self.screen.edit_input(&mut input);
            }
            let mut messages = Vec::new();
            let mut frame = self
                .ctx
                .run_ui(input, |ui| messages = self.screen.draw(ui, app));
            // テストではGPUに転送しないので、フォント画像などの更新を明示的に破棄する。
            frame.textures_delta.clear();
            messages
        }
    }

    #[test]
    fn rename_keeps_input_on_conflict_then_reselects_and_opens_the_new_folder()
    -> std::io::Result<()> {
        let root = tempfile::tempdir()?;
        let source = root.path().join("資料0.txt");
        let other = root.path().join("資料1.txt");
        std::fs::create_dir(&source)?;
        std::fs::create_dir(&other)?;
        std::fs::write(other.join("目印"), b"keep")?;
        let (mut app, screen) = list_screen(2);
        let workers = Workers::new(screen.ctx);
        let wait = |app: &mut Explorer| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while app.busy || app.current().loading {
                assert!(Instant::now() < deadline);
                if let Some(message) = workers.next() {
                    app.update(message, &workers);
                } else {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        };
        app.current().history.visit(root.path().to_owned());
        app.update(Message::Refresh, &workers);
        wait(&mut app);
        app.current().select(0, false, false);
        app.update(Message::Keyboard(Key::Rename), &workers);
        app.update(Message::EditText("資料1.txt".into()), &workers);
        app.update(Message::Submit, &workers);
        wait(&mut app);
        assert_eq!(app.current().single_path(), Some(source));
        assert_eq!(app.edit.as_ref().unwrap().text, "資料1.txt");
        assert!(app.note.contains("同じ名前"), "{}", app.note);
        assert_eq!(std::fs::read(other.join("目印"))?, b"keep");
        app.update(Message::EditText("新しい名前😀".into()), &workers);
        app.update(Message::Submit, &workers);
        wait(&mut app);
        let renamed = root.path().join("新しい名前😀");
        assert!(app.edit.is_none());
        assert_eq!(app.current().single_path(), Some(renamed.clone()));
        app.update(Message::Keyboard(Key::Enter), &workers);
        wait(&mut app);
        assert_eq!(app.current().history.current(), Some(renamed.as_path()));
        Ok(())
    }

    #[test]
    fn rename_ime_consumes_confirmation_and_preserves_focus_until_escape() {
        use egui::{Event, ImeEvent};
        let (mut app, mut screen) = list_screen(2);
        let workers = Workers::new(screen.ctx.clone());
        app.current().select(0, false, false);
        app.update(Message::Keyboard(Key::Rename), &workers);
        let key = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        let preedit = |text: &str| {
            Event::Ime(ImeEvent::Preedit {
                text: text.into(),
                active_range_chars: None,
            })
        };
        for events in [
            vec![],
            vec![preedit("にほん")],
            vec![key(egui::Key::Escape), preedit("")],
            vec![preedit("にほん")],
            vec![
                key(egui::Key::Enter),
                Event::Ime(ImeEvent::Commit("日本".into())),
            ],
        ] {
            for message in screen.draw(&mut app, events) {
                assert!(!matches!(message, Message::Cancel | Message::Submit));
                app.update(message, &workers);
            }
            assert!(screen.ctx.memory(|m| m.focused().is_some()));
        }
        assert!(app.edit.as_ref().unwrap().text.contains("日本"));
        let messages = screen.draw(&mut app, vec![key(egui::Key::Escape)]);
        assert!(matches!(messages.as_slice(), [Message::Cancel]));
        app.update(Message::Cancel, &workers);
        assert!(app.edit.is_none());
        assert_eq!(app.current().single_index(), Some(0));
    }

    #[test]
    fn resizing_preview_in_one_frame_does_not_select_the_blank_area() {
        let (mut app, mut screen) = list_screen(2);
        app.current().select(1, false, false);
        app.current().preview = Some(350.0);
        screen.draw(&mut app, vec![]);
        let messages = screen.draw(
            &mut app,
            vec![
                pointer(807.0, 400.0, true, false),
                egui::Event::PointerMoved(egui::pos2(934.0, 400.0)),
                pointer(934.0, 400.0, false, false),
            ],
        );
        assert_eq!(app.current().preview, Some(223.0));
        let ctx = Workers::new(screen.ctx.clone());
        for msg in messages {
            app.update(msg, &ctx)
        }
        assert_eq!(app.current().single_index(), Some(1));
    }

    #[test]
    fn sidebar_blank_toggle_is_opt_in_and_separate_from_rows() {
        let (mut app, mut screen) = list_screen(5);
        for enabled in [false, true] {
            app.preferences.toggle_blank = enabled;
            screen.draw(&mut app, vec![]);
            screen.draw(&mut app, vec![pointer(72.0, 439.0, true, false)]);
            let events = screen.draw(&mut app, vec![pointer(72.0, 439.0, false, false)]);
            assert_eq!(
                events.iter().any(|m| matches!(m, Message::Pane(false))),
                enabled
            );
        }
    }
    #[test]
    fn sidebar_groups_keep_pins_under_their_heading_and_network_in_the_compact_rail() {
        let (mut app, mut screen) = list_screen(1);
        let path = PathBuf::from(r"C:\ピン留め先");
        let mut pin = library::Favorite::new(&path);
        pin.pinned = true;
        Arc::get_mut(&mut app.library).unwrap().favorites.push(pin);
        let mut click = |app: &mut Explorer, x, y| {
            screen.draw(app, vec![]);
            screen.draw(
                app,
                vec![
                    egui::Event::PointerMoved(egui::pos2(x, y)),
                    pointer(x, y, true, false),
                ],
            );
            screen.draw(app, vec![pointer(x, y, false, false)])
        };
        // 上余白60、行高40。3行目がピン留め、4行目がその子フォルダー。
        assert!(
            matches!(click(&mut app, 80., 200.).as_slice(), [Message::Navigate(p)] if p == &path)
        );
        assert!(click(&mut app, 80., 160.).is_empty());
        assert!(click(&mut app, 80., 200.).is_empty());
        app.pane = false;
        // 縮小時の7行目は、ピン留め数や展開状態にかかわらずネットワーク。
        assert!(
            matches!(click(&mut app, 24., 320.).as_slice(), [Message::Navigate(p)] if p == Path::new(fast_explorer::navigation::NETWORK))
        );
        assert!(matches!(
            click(&mut app, 24., 736.).as_slice(),
            [Message::Settings]
        ));
    }

    #[test]
    fn file_drag_uses_the_pressed_row_or_the_full_selection_and_honors_ctrl() {
        use crate::file_drop::{Effect, Items};
        let (mut app, mut screen) = list_screen(4);
        let root = PathBuf::from(r"C:\テスト");
        let tab = app.current();
        tab.history.visit(root.clone());
        Arc::get_mut(&mut tab.entries).unwrap()[0] = Entry::new("受取".into(), 0x10, 0, 0);
        tab.select_marquee(1..3, false, false);
        screen.draw(&mut app, vec![]);
        let mut drag = |y, x, ctrl| {
            screen.draw(
                &mut app,
                vec![
                    pointer(290.0, y, true, false),
                    egui::Event::PointerMoved(egui::pos2(x, 167.0)),
                    pointer(x, 167.0, false, ctrl),
                ],
            )
        };
        let messages = drag(191.0, 290.0, true);
        let [Message::DropFiles(transfer)] = messages.as_slice() else {
            panic!("転送要求がありません")
        };
        assert_eq!(transfer.effect, Effect::Copy);
        assert_eq!(transfer.destination, root.join("受取"));
        let Items::Selection(selected) = &transfer.items else {
            panic!("複数選択を保持していません")
        };
        assert_eq!(
            selected.clone().collect(),
            [root.join("資料1.txt"), root.join("資料2.txt")]
        );
        let messages = drag(239.0, 290.0, false);
        let [Message::DropFiles(transfer)] = messages.as_slice() else {
            panic!("転送要求がありません")
        };
        assert_eq!(transfer.effect, Effect::Move);
        assert!(
            matches!(&transfer.items, Items::Paths(paths) if paths == &vec![root.join("資料3.txt")])
        );
        // サイズ列へのドロップは元の場所と同じ。フォルダーそのものへのドロップも無効。
        assert!(drag(191.0, 820.0, false).is_empty());
        assert!(drag(167.0, 370.0, false).is_empty());
    }

    #[test]
    fn file_drag_scrolls_and_external_drop_checks_the_highlighted_folder() {
        let (mut app, mut test) = list_screen(100_000);
        let tab = app.current();
        let root = tempfile::tempdir().unwrap();
        tab.history.visit(root.path().into());
        Arc::get_mut(&mut tab.entries).unwrap()[0] = Entry::new("受取".into(), 0x10, 0, 0);
        test.draw(&mut app, vec![]);
        // 実際の列幅で横バーの有無が変わる。本文上の名前列から本文の端へ動かす。
        let body = test.screen.list_body();
        let row = app.current().row_height();
        let x = body.left() + row;
        let bottom = body.bottom() - 1.;
        test.draw(
            &mut app,
            vec![
                pointer(x, body.top() + 1.5 * row, true, false),
                egui::Event::PointerMoved(egui::pos2(x, bottom)),
            ],
        );
        test.draw(&mut app, vec![]);
        assert!(app.current().offset > 0.0);
        let offset = app.current().offset;
        test.draw(&mut app, vec![pointer(x, bottom, false, false)]);
        test.draw(&mut app, vec![]);
        assert_eq!(app.current().offset, offset);
        app.current().offset = 0.0;
        let folder = egui::pos2(x, body.top() + 0.5 * row);
        let target = root.path().join("受取");
        std::fs::create_dir(&target).unwrap();
        for moving in [false, true] {
            let name = if moving {
                "移動😀.txt"
            } else {
                "コピー😀.txt"
            };
            let file = root.path().join(name);
            std::fs::write(&file, b"original").unwrap();
            test.screen.external = Some(file_drop::ole::test_drop(folder, &file, &target, moving));
            let messages = test.draw(&mut app, vec![]);
            let [Message::DropFiles(t)] = messages.as_slice() else {
                panic!("外部ドロップ")
            };
            assert_eq!(t.effect == file_drop::Effect::Move, moving);
            assert_eq!(t.destination, target);
            let Message::DropDone(result) = t.clone().run(true) else {
                panic!("転送結果")
            };
            assert!(result.result.is_ok(), "{:?}", result.result);
            assert_eq!(file.exists(), !moving);
            assert_eq!(std::fs::read(target.join(name)).unwrap(), b"original");
            assert_eq!(result.tag_paths.len(), usize::from(moving));
        }
        test.screen.external = Some(file_drop::ole::test_drop(
            folder,
            &root.path().join("コピー😀.txt"),
            &root.path().join("古い行"),
            true,
        ));
        assert!(test.draw(&mut app, vec![]).is_empty());
    }

    #[test]
    fn file_drag_edges_follow_column_width_window_size_and_dpi() {
        use egui::{Event::PointerMoved, pos2, vec2};
        for scale in [1., 1.25, 1.5, 2.] {
            let (mut app, mut test) = list_screen(100);
            let workers = Workers::new(test.ctx.clone());
            app.current().select_marquee(1..3, false, false);
            // 列の拡大で横バーを出し、ウィンドウの拡大でふたたび消す。
            for (size, width, horizontal) in [
                (vec2(1440., 760.), 100., false),
                (vec2(1440., 760.), 800., true),
                (vec2(2080., 640.), 800., false),
            ] {
                app.columns
                    .edit(Change::Width(0, Column::Size, width), None);
                app.current().offset = 0.;
                test.draw_at(&mut app, size, scale, vec![]);
                assert_eq!(test.ctx.pixels_per_point(), scale);
                let list = test.screen.swipe_area.unwrap();
                let body = test.screen.list_body();
                assert_eq!(body.bottom() < list.bottom(), horizontal);
                assert!(body.right() < list.right());
                let row = app.current().row_height();
                let x = body.left() + row;
                let bottom = pos2(x, body.bottom() - 1.);
                let mut frame = |events| {
                    let mut input = egui::RawInput {
                        events,
                        ..Default::default()
                    };
                    test.screen.shortcuts(&mut input, &test.ctx);
                    for message in test.draw_at(&mut app, size, scale, input.events) {
                        assert!(!matches!(message, Message::DropFiles(_)));
                        app.update(message, &workers);
                    }
                    app.current().offset
                };
                frame(vec![
                    pointer(x, body.top() + row * 1.5, true, false),
                    PointerMoved(bottom),
                ]);
                let down = frame(vec![]);
                assert!(down > 0.);
                // 下端から横バー（またはステータスバー）および縦バーへ出たら停止。
                for outside in [
                    pos2(x, body.bottom() + 1.),
                    pos2(body.right() + 1., bottom.y),
                    body.center(),
                ] {
                    assert_eq!(frame(vec![PointerMoved(outside)]), down);
                    assert_eq!(frame(vec![]), down);
                }
                assert!(frame(vec![PointerMoved(pos2(x, body.top() + 1.))]) < down);
                frame(vec![PointerMoved(bottom)]);
                let before_cancel = frame(vec![]);
                assert!(before_cancel > 0.);
                let escape = |pressed| egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                };
                assert_eq!(frame(vec![escape(true)]), before_cancel);
                assert_eq!(frame(vec![]), before_cancel);
                assert_eq!(
                    frame(vec![escape(false), pointer(x, bottom.y, false, false)]),
                    before_cancel
                );
                assert_eq!(app.current().selection.count(100), 2);
            }
        }
    }

    #[test]
    fn vertical_arrows_focus_headers_skip_collapsed_members_and_keep_scroll() {
        use egui::Key::{ArrowDown, ArrowUp, Enter};
        let (mut app, mut screen) = list_screen(4);
        let workers = Workers::new(screen.ctx.clone());
        app.vertical = true;
        app.groups.insert(
            4,
            groups::Group {
                expanded: false,
                ..Default::default()
            },
        );
        for id in 1..=35 {
            let mut tab = Tab::new(id);
            tab.history.visit(PathBuf::new());
            tab.group = (id < 3).then_some(4);
            app.tabs.push(tab);
        }
        screen.draw(&mut app, vec![]);
        let mut send = |app: &mut Explorer, event| {
            let mut input = egui::RawInput {
                events: vec![event],
                ..Default::default()
            };
            screen.screen.shortcuts(&mut input, &screen.ctx);
            for message in screen.draw(app, input.events) {
                app.update(message, &workers);
            }
            screen.draw(app, vec![]);
        };
        let key = |key| egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        send(&mut app, pointer(285.0, 142.0, true, false));
        send(&mut app, pointer(285.0, 142.0, false, false));
        send(&mut app, key(ArrowDown));
        assert_eq!(app.current().id, 0);
        send(&mut app, key(ArrowDown));
        assert_eq!(app.current().id, 3);
        assert!(!app.groups[&4].expanded);
        send(&mut app, key(ArrowUp));
        send(&mut app, key(Enter));
        assert!(app.groups[&4].expanded);
        send(&mut app, key(ArrowDown));
        assert_eq!(app.current().id, 1);
        for _ in 0..25 {
            send(&mut app, key(ArrowDown));
        }
        assert_eq!(app.current().id, 26);
        let scroll = app.tab_scroll;
        assert!(scroll > 0.0);
        app.update(Message::MoveTab(26, 27), &workers);
        app.update(Message::CloseTab(35), &workers);
        screen.draw(&mut app, vec![]);
        assert_eq!(app.current().id, 26);
        assert_eq!(app.tab_scroll, scroll);
    }

    #[test]
    fn tab_header_double_click_locks_and_protects_the_selected_tab() {
        for vertical in [false, true] {
            let (mut app, mut screen) = list_screen(4);
            let workers = Workers::new(screen.ctx.clone());
            app.vertical = vertical;
            app.tabs.push(Tab::new(7));
            let (x, y) = if vertical { (285., 177.) } else { (510., 20.) };
            screen.draw(&mut app, vec![]);
            for _ in 0..2 {
                let clicks = screen.draw(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(egui::pos2(x, y)),
                        pointer(x, y, true, false),
                        pointer(x, y, false, false),
                    ],
                );
                for message in clicks {
                    app.update(message, &workers);
                }
            }
            assert_eq!(app.active, 0);
            assert_eq!(app.current().id, 7);
            assert!(app.current().locked);
            app.update(Message::Keyboard(Key::CloseTab), &workers);
            assert_eq!(app.tabs.len(), 2);
            assert!(!app.can_restore());
            app.update(Message::ToggleTabLock(7), &workers);
            assert!(!app.current().locked);
            app.update(Message::Keyboard(Key::CloseTab), &workers);
            assert_eq!(app.tabs.len(), 1);
        }
    }

    #[test]
    fn right_click_on_tab_add_button_requests_history_in_both_layouts() {
        for vertical in [false, true] {
            let (mut app, mut screen) = list_screen(4);
            app.vertical = vertical;
            screen.draw(&mut app, vec![]);
            let pos = if vertical {
                egui::pos2(285., 190.)
            } else {
                egui::pos2(500., 20.)
            };
            let click = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: Default::default(),
            };
            let messages = screen.draw(
                &mut app,
                vec![egui::Event::PointerMoved(pos), click(true), click(false)],
            );
            assert!(matches!(messages.as_slice(), [Message::ClosedTabMenu]));
        }
    }

    #[test]
    fn horizontal_tab_scroll_drag_does_not_reorder_tabs() {
        let (mut app, mut screen) = list_screen(4);
        app.vertical = false;
        app.tabs.extend((1..35).map(Tab::new));
        screen.draw(&mut app, vec![]);
        screen.draw(
            &mut app,
            vec![egui::Event::PointerMoved(egui::pos2(294., 31.))],
        );
        screen.draw(&mut app, vec![pointer(294., 31., true, false)]);
        screen.draw(
            &mut app,
            vec![egui::Event::PointerMoved(egui::pos2(517., 31.))],
        );
        let messages = screen.draw(&mut app, vec![pointer(517., 31., false, false)]);
        assert!(messages.is_empty());
        // スクロール後、元の先頭位置に別のタブが来ている。
        screen.draw(
            &mut app,
            vec![egui::Event::PointerMoved(egui::pos2(294., 18.))],
        );
        screen.draw(&mut app, vec![pointer(294., 18., true, false)]);
        let click = screen.draw(&mut app, vec![pointer(294., 18., false, false)]);
        assert!(matches!(click.as_slice(), [Message::Switch(Some(i))] if *i > 0));
    }

    #[test]
    fn tab_drag_detaches_only_an_unlocked_tab_outside_the_whole_window() {
        for vertical in [false, true] {
            let (mut app, mut screen) = list_screen(3);
            app.vertical = vertical;
            assert_eq!(app.detachable(0), Some(0));
            screen.draw(&mut app, vec![]);
            let (x, y) = if vertical { (285., 142.) } else { (280., 20.) };
            let mut drop_tab = |app: &mut Explorer, tx: f32| {
                screen.draw(
                    app,
                    vec![
                        pointer(x, y, true, false),
                        egui::Event::PointerMoved(egui::pos2(tx, 340.)),
                    ],
                );
                screen.draw(app, vec![pointer(tx, 340., false, false)])
            };
            assert!(drop_tab(&mut app, 630.).is_empty());
            assert!(matches!(
                drop_tab(&mut app, -80.).as_slice(),
                [Message::DetachTab(0, _)]
            ));
            app.tabs[0].locked = true;
            assert!(drop_tab(&mut app, -80.).is_empty());
            app.tabs[0].locked = false;
            app.tabs[0].loading = true;
            assert!(app.detachable(0).is_none());
        }
    }

    #[test]
    fn tab_drag_uses_tab_ids_in_both_layouts() {
        for vertical in [false, true] {
            let (mut app, mut screen) = list_screen(4);
            app.vertical = vertical;
            app.tabs.push(Tab::new(7));
            screen.draw(&mut app, vec![]);
            let (x, y, tx, ty) = if vertical {
                // ペイン単体のテスト。共通タイトルバーに移した旧上段の40ptは含めない。
                (285.0, 142.0, 285.0, 177.0)
            } else {
                (280.0, 20.0, 510.0, 20.0)
            };
            screen.draw(
                &mut app,
                vec![
                    pointer(x, y, true, false),
                    egui::Event::PointerMoved(egui::pos2(tx, ty)),
                ],
            );
            let messages = screen.draw(&mut app, vec![pointer(tx, ty, false, false)]);
            assert!(matches!(messages.as_slice(), [Message::MoveTab(0, 7)]));
        }
    }

    #[test]
    fn details_scroll_sideways_without_changing_the_active_row() {
        let (mut app, screen) = list_screen(4);
        let workers = Workers::new(screen.ctx.clone());
        app.current().history.visit(PathBuf::from(r"C:\test"));
        app.current().select(2, false, false);
        app.update(Message::Keyboard(Key::Horizontal(1)), &workers);
        assert!(app.current().horizontal_offset > 0.);
        assert_eq!(app.current().cursor, Some(2));
        for _ in 0..2 {
            app.update(Message::Keyboard(Key::Horizontal(-1)), &workers);
        }
        assert_eq!(app.current().horizontal_offset, 0.);
        assert!(app.current().selection.contains(2));
    }

    #[test]
    fn hover_switch_keeps_the_original_drag_source() {
        let (mut app, mut screen) = list_screen(4);
        let workers = Workers::new(screen.ctx.clone());
        app.current().history.visit(PathBuf::from(r"C:\元"));
        let mut other = Tab::new(2);
        other.history.visit(PathBuf::from(r"D:\転送先"));
        app.tabs.push(other);
        screen.draw(&mut app, vec![]);
        let hover = egui::Event::PointerMoved(egui::pos2(520.0, 20.0));
        let start = screen.draw(&mut app, vec![pointer(270., 191., true, false), hover]);
        assert!(start.is_empty());
        // WPF のホバー期限700msを越えた次の描画でだけ切り替える。
        std::thread::sleep(Duration::from_millis(725));
        let messages = screen.draw(&mut app, vec![]);
        assert!(matches!(messages.as_slice(), [Message::Switch(Some(1))]));
        app.update(Message::Switch(Some(1)), &workers);
        let dropped = screen.draw(&mut app, vec![pointer(295., 286., false, false)]);
        let [Message::DropFiles(t)] = dropped.as_slice() else {
            panic!("転送要求がありません")
        };
        assert_eq!(t.destination, Path::new(r"D:\転送先"));
        assert!(
            matches!(&t.items, file_drop::Items::Paths(paths) if paths == &[PathBuf::from(r"C:\元\資料1.txt")])
        );
    }

    #[test]
    fn outbound_drag_cancels_when_returning_or_releasing_before_shell_is_ready() {
        let (mut app, mut screen) = list_screen(4);
        app.current().history.visit(PathBuf::from(r"C:\元"));
        screen.draw(&mut app, vec![]);
        let outside = || egui::Event::PointerMoved(egui::pos2(1175., 215.));
        let start = screen.draw(&mut app, vec![pointer(270., 191., true, false), outside()]);
        let [Message::PrepareDrag(token, _, _, 1)] = start.as_slice() else {
            panic!("準備要求がありません")
        };
        assert_eq!(token.strong_count(), 1);
        assert!(screen.draw(&mut app, vec![outside()]).is_empty());
        screen.draw(
            &mut app,
            vec![egui::Event::PointerMoved(egui::pos2(700., 220.))],
        );
        assert!(token.upgrade().is_none());
        let again = screen.draw(&mut app, vec![outside()]);
        let [Message::PrepareDrag(token, _, _, 1)] = again.as_slice() else {
            panic!("再準備されていません")
        };
        assert!(
            screen
                .draw(&mut app, vec![pointer(1175., 215., false, false)])
                .is_empty()
        );
        assert!(token.upgrade().is_none());
    }

    #[test]
    fn file_drag_targets_other_tabs_and_cancels_on_escape_or_new_order() {
        let (mut app, mut screen) = list_screen(4);
        app.current().history.visit(PathBuf::from(r"C:\元"));
        let mut other = Tab::new(2);
        other.history.visit(PathBuf::from(r"D:\転送先"));
        app.tabs.push(other);
        screen.draw(&mut app, vec![]);
        let press = || {
            vec![
                pointer(270.0, 191.0, true, false),
                egui::Event::PointerMoved(egui::pos2(520.0, 20.0)),
            ]
        };
        let release = || vec![pointer(520.0, 20.0, false, false)];
        screen.draw(&mut app, press());
        let messages = screen.draw(&mut app, release());
        assert!(matches!(messages.as_slice(), [Message::DropFiles(t)]
            if t.effect == file_drop::Effect::Copy && t.destination == Path::new(r"D:\転送先")));
        screen.draw(&mut app, press());
        app.current().invalidate_order();
        assert!(screen.draw(&mut app, release()).is_empty());
        screen.draw(&mut app, press());
        screen.draw(
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        assert!(screen.draw(&mut app, release()).is_empty());
    }

    #[test]
    fn type_ahead_commits_only_the_latest_result_and_reveals_the_visible_row() {
        let (mut app, mut screen) = list_screen(100_000);
        let workers = Workers::new(egui::Context::default());
        let now = Instant::now();
        let typed = |text: &str| Message::TypeAhead(Input::Text(text.into()), now);
        let wait = |app: &mut Explorer| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while app.typing.pending() {
                assert!(Instant::now() < deadline);
                if let Some(result) = workers.next() {
                    app.update(result, &workers);
                } else {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        };
        app.update(typed("資"), &workers);
        app.update(typed("料99999"), &workers);
        wait(&mut app);
        assert_eq!(app.current().single_index(), Some(99_999));
        screen.draw(&mut app, vec![]);
        assert_eq!(screen.screen.visible_rows.end, 100_000);
        assert!(screen.screen.visible_rows.len() < 32);
        app.update(typed("該当なし"), &workers);
        wait(&mut app);
        assert_eq!(app.current().single_index(), Some(99_999));
        app.update(Message::TypeAhead(Input::Reset, now), &workers);
        app.update(typed("資料0"), &workers);
        app.current().invalidate_order();
        wait(&mut app);
        assert_eq!(app.current().single_index(), Some(99_999));
        assert!(app.current().filter.is_empty());

        // 連打した時点では、最初のワーカーからの結果もまだ適用していない。
        for _ in 0..3 {
            app.update(typed("資"), &workers);
        }
        wait(&mut app);
        assert_eq!(app.current().single_index(), Some(2));
        app.update(typed("資"), &workers);
        wait(&mut app);
        assert_eq!(app.current().single_index(), Some(3));
        app.update(typed("資"), &workers);
        app.insert_tab(1, Tab::new(1));
        app.switch(0);
        assert!(!app.typing.pending());
        assert_eq!(app.current().single_index(), Some(3));
        app.update(typed("資料12"), &workers);
        app.update(Message::Keyboard(Key::Rename), &workers);
        assert!(app.edit.is_none());
        wait(&mut app);
        assert_eq!(app.edit.as_ref().unwrap().text, "資料12.txt");
    }

    #[test]
    fn double_click_on_column_edge_fits_only_visible_rows_without_sorting() {
        // 2回のダブルクリックが連続クリックにならないよう、各位置で新しい画面を描く。
        let fit = |first_row: usize| {
            let (mut app, mut screen) = list_screen(100_000);
            let tab = app.current();
            tab.folder_key = 42;
            tab.offset = first_row as f32 * tab.row_height();
            let long_name = format!("{}.txt", "長い名前の資料😀".repeat(6));
            Arc::get_mut(&mut tab.entries).unwrap()[50] = Entry::new(long_name.into(), 0, 1, 0);
            app.columns
                .edit(Change::Width(42, Column::Name, 240.0), None);
            screen.draw(&mut app, vec![]);
            // サイドバーの右端から、余白・名前列・境界の半幅を考慮してクリック位置を求める。
            let edge = view::PANE + 6.0 + 240.0 - 4.0;
            let mut click = || {
                screen.draw(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(egui::pos2(edge, 140.0)),
                        pointer(edge, 140.0, true, false),
                        pointer(edge, 140.0, false, false),
                    ],
                )
            };
            assert!(click().is_empty());
            let messages = click();
            let [Message::Columns(Change::Width(42, Column::Name, width))] = messages.as_slice()
            else {
                panic!("対象の列幅変更だけが必要です");
            };
            *width
        };
        assert!(fit(0) < 240.0);
        assert!(fit(50) > 300.0);
    }

    #[test]
    fn last_row_is_fully_visible_above_the_horizontal_scrollbar() {
        let (mut app, mut screen) = list_screen(100);
        app.columns
            .edit(Change::Width(0, Column::Size, 800.0), None);
        app.current().offset = 10_000.;
        screen.draw(&mut app, vec![]);
        // 一覧下端は733。横バーの操作幅12と右端の余白5を引いた716が最終行の下端。
        let last_bottom = 155. + 100. * app.current().row_height() - app.current().offset;
        assert_eq!(last_bottom, 716.);
        let pos = egui::pos2(290., last_bottom - app.current().row_height() * 0.5);
        screen.draw(&mut app, vec![egui::Event::PointerMoved(pos)]);
        let click = screen.draw(
            &mut app,
            vec![
                pointer(pos.x, pos.y, true, false),
                pointer(pos.x, pos.y, false, false),
            ],
        );
        assert!(matches!(click.as_slice(), [Message::Row(_, _, 99, ..)]));
    }

    #[test]
    fn horizontal_scroll_preserves_selection_and_moves_name_hit_area() {
        // 下端が余白の場合と、行がバーの下まで続く場合の両方を確認する。
        for count in [6, 100] {
            let (mut app, mut screen) = list_screen(count);
            app.columns
                .edit(Change::Width(0, Column::Name, 240.0), None);
            app.columns
                .edit(Change::Width(0, Column::Size, 800.0), None);
            app.current().select_marquee(1..4, false, false);
            screen.draw(&mut app, vec![]);
            let drag = |x| egui::Event::PointerMoved(egui::pos2(x, 728.0));
            for events in [
                vec![drag(500.0), pointer(500.0, 728.0, true, false)],
                vec![drag(620.0)],
                vec![pointer(620.0, 728.0, false, false)],
            ] {
                assert!(screen.draw(&mut app, events).is_empty());
            }
            assert!(app.current().horizontal_offset > 100.0);
            let messages = screen.draw(
                &mut app,
                vec![
                    drag(1140.0),
                    pointer(1140.0, 728.0, true, false),
                    pointer(1140.0, 728.0, false, false),
                ],
            );
            assert!(messages.is_empty());
            assert_eq!(app.current().selection.count(count), 3);
            screen.draw(&mut app, vec![]);
            let messages = screen.draw(
                &mut app,
                vec![
                    egui::Event::PointerMoved(egui::pos2(400.0, 167.0)),
                    pointer(400.0, 167.0, true, false),
                    pointer(400.0, 167.0, false, false),
                ],
            );
            assert!(matches!(
                messages.as_slice(),
                [Message::Row(_, _, 0, _, _, RowClick { on_name: false, .. })]
            ));
        }
    }

    #[test]
    fn row_click_uses_current_name_boundary_and_rejects_unrelated_clicks() {
        let (mut app, mut screen) = list_screen(3);
        app.columns
            .edit(Change::Width(0, Column::Name, 240.0), None);
        screen.draw(&mut app, vec![]);
        let mut click = |x| {
            let messages = screen.draw(
                &mut app,
                vec![
                    egui::Event::PointerMoved(egui::pos2(x, 167.0)),
                    pointer(x, 167.0, true, false),
                    pointer(x, 167.0, false, false),
                ],
            );
            let [Message::Row(_, _, 0, _, _, click)] = messages.as_slice() else {
                panic!("行クリックが届いていません");
            };
            *click
        };
        let edge = view::PANE + 6.0 + 240.0 - 4.0;
        let name = click(edge - 1.0);
        let details = click(edge + 1.0);
        assert!(name.on_name);
        assert!(!details.on_name);
        assert!(!details.follows(name));
        assert!(click(edge + 2.0).follows(details));
        assert!(!click(600.0).follows(details));
    }

    #[test]
    fn vertical_tab_divider_meets_both_headers_rows_and_status_bar() {
        for (split, scale) in [(false, 1.), (true, 1.25), (true, 1.5), (false, 2.)] {
            let (mut app, mut screen) = list_screen(3);
            app.vertical = true;
            app.preferences.horizontal_lines = true;
            screen.screen.split = split;
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1160., 760.),
                )),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&input.viewport_id)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let mut frame = screen.ctx.run_ui(input, |ui| {
                screen.screen.draw(ui, &mut app);
            });
            frame.textures_delta.clear();
            let list = screen.screen.swipe_area.unwrap();
            let lines = frame
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::LineSegment { points, .. } => Some(*points),
                    _ => None,
                })
                .collect::<Vec<_>>();
            // 境界線の座標はドラッグ領域の幅を仮定せず、実際の描画結果から取得する。
            let [top, _] = lines
                .iter()
                .find(|[a, b]| a.x == b.x && a.y > 0. && a.y < list.top() && b.y > list.bottom())
                .expect("縦タブの境界線");
            assert_eq!(top.x, list.left());
            assert!(lines.iter().any(|[a, b]| a.x < top.x && *b == *top));
            for y in [
                top.y,
                list.top(),
                list.top() + app.current().row_height(),
                list.bottom(),
            ] {
                // スクロール領域での物理ピクセルへの丸めだけ許容する。
                assert!(
                    lines.iter().any(|[a, b]| {
                        a.y == b.y
                            && (a.y - y).abs() <= 1. / scale
                            && (a.x - top.x).abs() <= 1. / scale
                            && b.x > top.x
                    }),
                    "scale={scale}, y={y}"
                );
            }
        }
    }

    #[test]
    fn vertical_tab_divider_double_click_never_opens_a_row_or_parent() {
        for y in [128., 450.] {
            let (mut app, mut screen) = list_screen(3);
            app.vertical = true;
            app.tab_width = 220;
            // 線の右側で、一覧の先頭行または余白と重なる位置をダブルクリックする。
            let x = view::PANE + 218.;
            screen.draw(&mut app, vec![egui::Event::PointerMoved(egui::pos2(x, y))]);
            for _ in 0..2 {
                for pressed in [true, false] {
                    assert!(
                        screen
                            .draw(&mut app, vec![pointer(x, y, pressed, false)])
                            .is_empty()
                    );
                }
            }
            assert_eq!(app.tab_width, 180);
        }
    }

    #[test]
    fn first_drag_from_inside_vertical_tab_divider_can_widen_either_pane() {
        // 以前はマウスが強調表示の左寄りにあると、押してもドラッグを開始しなかった。
        for split in [false, true] {
            let (mut app, mut screen) = list_screen(5);
            app.vertical = true;
            app.current().select(2, false, false);
            screen.screen.split = split;
            screen.screen.inactive = split;
            let x = if split { 0. } else { view::PANE } + 170.;
            let y = 192.;
            screen.draw(&mut app, vec![egui::Event::PointerMoved(egui::pos2(x, y))]);
            for event in [
                pointer(x, y, true, false),
                egui::Event::PointerMoved(egui::pos2(x + 64., y)),
                pointer(x + 64., y, false, false),
            ] {
                assert!(screen.draw(&mut app, vec![event]).is_empty());
            }
            assert_eq!(app.tab_width, 244);
            assert_eq!(app.current().single_index(), Some(2));
        }
    }

    #[test]
    fn sidebar_drag_commits_once_and_compact_rail_stays_fixed() {
        let (mut app, mut screen) = list_screen(5);
        app.preferences.toggle_blank = true;
        app.vertical = true;
        screen.draw(&mut app, vec![]);
        let y = 500.;
        let x = view::PANE - 6.;
        assert!(
            screen
                .draw(&mut app, vec![pointer(x, y, true, false)])
                .is_empty()
        );
        assert!(
            screen
                .draw(
                    &mut app,
                    vec![egui::Event::PointerMoved(egui::pos2(x + 64., y))]
                )
                .is_empty()
        );
        let messages = screen.draw(&mut app, vec![pointer(x + 64., y, false, false)]);
        assert!(matches!(messages.as_slice(), [Message::SidebarWidth(314)]));
        assert_eq!(app.tab_width, 180);
        app.preferences.sidebar_width = Some(314);
        app.pane = false;
        screen.draw(&mut app, vec![]);
        let events = screen.draw(
            &mut app,
            vec![pointer(49., y, true, false), pointer(110., y, false, false)],
        );
        assert!(!events.iter().any(|m| matches!(m, Message::SidebarWidth(_))));
        app.pane = true;
        screen.draw(&mut app, vec![]);
        let events = screen.draw(
            &mut app,
            vec![
                pointer(308., y, true, false),
                pointer(240., y, false, false),
            ],
        );
        assert!(matches!(events.as_slice(), [Message::SidebarWidth(246)]));
    }

    #[test]
    fn sidebar_drag_loses_capture_on_blur() {
        let (mut app, mut screen) = list_screen(0);
        app.preferences.sidebar_width = Some(320);
        let x = 314.;
        let y = 295.;
        screen.draw(&mut app, vec![egui::Event::PointerMoved(egui::pos2(x, y))]);
        screen.draw(&mut app, vec![pointer(x, y, true, false)]);
        screen.draw(
            &mut app,
            vec![egui::Event::PointerMoved(egui::pos2(371., y))],
        );
        screen.draw(&mut app, vec![egui::Event::WindowFocused(false)]);
        let events = screen.draw(&mut app, vec![pointer(405., y, false, false)]);
        assert!(!events.iter().any(|m| matches!(m, Message::SidebarWidth(_))));
        assert_eq!(screen.screen.swipe_area.unwrap().left(), 320.);
    }

    #[test]
    fn sidebar_double_click_resets_width() {
        let (mut app, mut screen) = list_screen(0);
        app.preferences.sidebar_width = Some(320);
        let x = 314.;
        let y = 295.;
        screen.draw(&mut app, vec![egui::Event::PointerMoved(egui::pos2(x, y))]);
        let mut click = || {
            screen.draw(&mut app, vec![pointer(x, y, true, false)]);
            screen.draw(&mut app, vec![pointer(x, y, false, false)])
        };
        assert!(click().is_empty());
        assert!(matches!(click().as_slice(), [Message::SidebarWidth(250)]));
    }

    #[test]
    fn resize_vertical_tabs_does_not_select_files() {
        let (mut app, mut screen) = list_screen(5);
        app.vertical = true;
        screen.draw(&mut app, vec![]);
        let drag = |from, to| {
            let x = view::PANE + from;
            let end = view::PANE + to;
            vec![
                pointer(x, 208.0, true, false),
                egui::Event::PointerMoved(egui::pos2(end, 208.0)),
                pointer(end, 208.0, false, false),
            ]
        };
        let messages = screen.draw(&mut app, drag(178.0, 232.0));
        assert!(messages.is_empty());
        assert_eq!(app.tab_width, 234);
        screen.draw(&mut app, drag(232.0, 520.0));
        assert_eq!(app.tab_width, 320);
        screen.draw(&mut app, drag(318.0, 10.0));
        assert_eq!(app.tab_width, 96);
    }

    #[test]
    fn escape_cancels_only_the_recycle_question() {
        // 架空の一覧を使い、実ファイルには触れずに確認画面とEscだけを検証する。
        let (mut app, mut screen) = list_screen(2);
        let workers = Workers::new(screen.ctx.clone());
        app.current().select(0, false, false);
        let selected = app.current().single_path().unwrap();
        app.update(Message::Action(Action::Recycle), &workers);
        assert!(app.modal_open());
        assert!(screen.draw(&mut app, vec![]).is_empty());
        let messages = screen.draw(
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        assert!(matches!(messages.as_slice(), [Message::Cancel]));
        app.update(Message::Cancel, &workers);
        assert!(!app.modal_open());
        assert_eq!(app.current().single_path(), Some(selected));
    }

    #[test]
    fn escape_dismisses_sort_without_moving_anything() {
        let (mut app, mut screen) = list_screen(1);
        app.current().select(0, false, false);
        let source = app.current().single_path().unwrap();
        app.sort_dialog = Some(view::sort_file::Dialog::new(source.clone(), &app));
        screen.draw(&mut app, vec![]);
        let messages = screen.draw(
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        assert!(messages.is_empty());
        assert!(!app.modal_open());
        assert_eq!(app.current().single_path(), Some(source));
    }

    #[test]
    fn sorting_requires_the_same_single_selection_and_two_presses() {
        let (mut app, _) = list_screen(2);
        let ctx = Workers::new(egui::Context::default());
        let now = Instant::now();
        let space = |ms| Message::SortSpace(now + Duration::from_millis(ms));
        app.current().select(0, false, false);
        app.update(space(0), &ctx);
        app.update(space(501), &ctx);
        assert!(!app.modal_open());
        app.current().select(1, false, false);
        app.update(space(510), &ctx);
        assert!(!app.modal_open());
        app.update(space(1010), &ctx);
        assert!(app.sort_dialog.is_some());
        app.sort_dialog = None;
        app.current().select_all();
        app.update(space(1050), &ctx);
        app.update(space(1150), &ctx);
        assert!(!app.modal_open());
    }

    #[test]
    fn detail_menu_uses_name_even_when_the_whole_row_is_highlighted() -> std::io::Result<()> {
        let root = tempfile::tempdir()?;
        for i in 0..3 {
            std::fs::write(root.path().join(format!("資料{i}.txt")), "x")?;
        }
        for full_row in [false, true] {
            let (mut app, mut screen) = list_screen(3);
            let workers = Workers::new(screen.ctx.clone());
            app.preferences.full_row = full_row;
            app.columns.edit(Change::Width(0, Column::Name, 240.), None);
            let tab = app.current();
            tab.history.visit(root.path().to_owned());
            tab.select(0, false, false);
            tab.select(1, true, false);
            let row = tab.row_height();
            screen.draw(&mut app, vec![]);
            let mut right = |app: &mut Explorer, x: f32, y: f32| {
                let pos = egui::pos2(x, y);
                let click = |pressed| egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                screen.draw(
                    app,
                    vec![egui::Event::PointerMoved(pos), click(true), click(false)],
                )
            };
            let name = view::PANE + 32.;
            let background = right(&mut app, 820., 167.);
            assert!(matches!(background.as_slice(), [Message::BlankMenu(..)]));
            // メニュー表示前の対象決定までを実行し、実際のShell操作は行わない。
            let menu = right(&mut app, name, 167.);
            assert!(matches!(menu.as_slice(), [Message::RowMenu(_, _, 0, _)]));
            app.update(menu[0].clone(), &workers);
            assert_eq!(app.current().selection.count(3), 2);
            let menu = right(&mut app, name, 167. + row * 2.);
            assert!(matches!(menu.as_slice(), [Message::RowMenu(_, _, 2, _)]));
            app.update(menu[0].clone(), &workers);
            assert_eq!(app.current().single_index(), Some(2));
        }
        Ok(())
    }

    #[test]
    fn group_heading_right_click_is_neither_a_file_nor_background() {
        let (mut app, mut screen) = list_screen(3);
        let tab = app.current();
        let mut order = ListOrder::new(
            &tab.entries,
            tab.order.sorted.clone(),
            tab.sort,
            String::new(),
            || false,
        );
        order.group(
            &tab.entries,
            sections::Settings {
                by: sections::By::Kind,
                ..Default::default()
            },
            None,
            || false,
        );
        assert!(!order.sections.is_empty());
        tab.set_order(&Arc::new(order));
        screen.draw(&mut app, vec![]);
        let pos = egui::pos2(view::PANE + 32., 167.);
        for button in [egui::PointerButton::Secondary, egui::PointerButton::Primary] {
            let click = |pressed| egui::Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let commands = screen.draw(
                &mut app,
                vec![egui::Event::PointerMoved(pos), click(true), click(false)],
            );
            if button == egui::PointerButton::Primary {
                assert!(matches!(
                    commands.as_slice(),
                    [Message::Section(_, _, 0, false)]
                ));
            } else {
                assert!(commands.is_empty());
            }
        }
    }

    #[test]
    fn full_row_keeps_selection_but_double_click_outside_name_goes_up() {
        let workers = Workers::new(egui::Context::default());
        let (mut app, mut screen) = list_screen(3);
        app.preferences.full_row = true;
        app.columns
            .edit(Change::Width(0, Column::Name, 240.0), None);
        screen.draw(&mut app, vec![]);
        let click = |app: &mut Explorer, screen: &mut TestScreen, x| {
            let messages = screen.draw(
                app,
                vec![
                    egui::Event::PointerMoved(egui::pos2(x, 167.0)),
                    pointer(x, 167.0, true, false),
                    pointer(x, 167.0, false, false),
                ],
            );
            let [message @ Message::Row(_, _, 0, _, _, _)] = messages.as_slice() else {
                panic!("行クリックが届いていません");
            };
            message.clone()
        };
        let edge = view::PANE + 6.0 + 240.0 - 4.0;
        assert!(matches!(
            click(&mut app, &mut screen, edge - 1.0),
            Message::Row(_, _, _, _, _, RowClick { on_name: true, .. })
        ));
        let details = click(&mut app, &mut screen, edge + 1.0);
        assert!(matches!(
            details,
            Message::Row(_, _, _, _, _, RowClick { on_name: false, .. })
        ));
        app.update(details.clone(), &workers);
        assert_eq!(app.current().single_index(), Some(0));
        // テスト用の相対パス「テスト」の親は空パス（ホーム）。実際のファイルは開かない。
        app.update(details, &workers);
        assert!(app.current().history.is_home());
    }

    #[test]
    fn full_row_keeps_blank_marquee() {
        let (mut app, mut screen) = list_screen(5);
        app.preferences.full_row = true;
        screen.draw(&mut app, vec![]);
        let mut gesture = |y, to| {
            screen.draw(
                &mut app,
                vec![
                    egui::Event::PointerMoved(egui::pos2(800.0, y)),
                    pointer(800.0, y, true, false),
                    egui::Event::PointerMoved(egui::pos2(800.0, to)),
                    pointer(800.0, to, false, false),
                ],
            )
        };
        assert!(matches!(
            gesture(167.0, 167.0).as_slice(),
            [Message::Row(_, _, 0, _, _, RowClick { on_name: false, .. })]
        ));
        assert!(
            !gesture(167.0, 220.0)
                .iter()
                .any(|m| matches!(m, Message::Marquee { .. }))
        );
        assert!(
            matches!(gesture(310.0,220.0).as_slice(),[Message::Marquee{rows,..}] if *rows==(2..5))
        );
    }

    #[test]
    fn marquee_starts_in_detail_columns_or_blank_space_and_keeps_clicks() {
        let (mut app, mut screen) = list_screen(5);
        screen.draw(&mut app, vec![]);
        let mut gesture = |x, y, to, ctrl| {
            screen.draw(
                &mut app,
                vec![
                    egui::Event::PointerMoved(egui::pos2(x, y)),
                    pointer(x, y, true, ctrl),
                    egui::Event::PointerMoved(egui::pos2(x, to)),
                    pointer(x, to, false, false),
                ],
            )
        };
        assert!(gesture(view::PANE + 30.0, 167.0, 220.0, false).is_empty());
        assert!(matches!(
            gesture(800.0, 167.0, 167.0, false).as_slice(),
            [Message::Row(_, _, 0, ..)]
        ));
        assert!(matches!(
            gesture(800.0, 167.0, 220.0, true).as_slice(),
            [Message::Marquee { rows, append: true, upwards: false, .. }] if *rows == (0..3)
        ));
        assert!(matches!(
            gesture(view::PANE + 30.0, 310.0, 220.0, false).as_slice(),
            [Message::Marquee { rows, append: false, upwards: true, .. }] if *rows == (2..5)
        ));
        assert!(matches!(
            gesture(view::PANE + 30.0, 310.0, 310.0, false).as_slice(),
            [Message::BlankListClick(..)]
        ));
    }

    #[test]
    fn marquee_scrolls_without_committing_and_cancels_on_escape_or_new_order() {
        let (mut app, mut screen) = list_screen(100_000);
        let workers = Workers::new(egui::Context::default());
        app.current().select(99, false, false);
        screen.draw(&mut app, vec![]);
        let start = || {
            vec![
                pointer(800.0, 167.0, true, false),
                egui::Event::PointerMoved(egui::pos2(800.0, 730.0)),
            ]
        };
        let release = || vec![pointer(800.0, 730.0, false, false)];
        assert!(screen.draw(&mut app, start()).is_empty());
        for _ in 0..6 {
            screen.draw(&mut app, vec![]);
        }
        assert!(app.current().offset > 0.0);
        assert_eq!(app.current().single_index(), Some(99));
        screen.draw(
            &mut app,
            vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
        );
        assert!(screen.draw(&mut app, release()).is_empty());
        assert_eq!(app.current().single_index(), Some(99));
        app.current().offset = 0.0;
        screen.draw(&mut app, start());
        for _ in 0..6 {
            screen.draw(&mut app, vec![]);
        }
        let messages = screen.draw(&mut app, release());
        assert!(
            matches!(messages.as_slice(), [Message::Marquee { rows, .. }] if rows.start == 0 && rows.end > 24)
        );
        app.current().invalidate_order();
        for message in messages {
            app.update(message, &workers);
        }
        assert_eq!(app.current().single_index(), Some(99));
    }

    #[test]
    fn folding_keeps_scroll_and_changing_grouping_resets_it() {
        let (mut app, _) = list_screen(100);
        let tab = app.current();
        let build = |tab: &Tab, by: sections::By, folded: bool| {
            let mut order = ListOrder::new(
                &tab.entries,
                tab.order.sorted.clone(),
                tab.sort,
                String::new(),
                || false,
            );
            let mut settings = sections::Settings {
                by,
                ..Default::default()
            };
            if folded {
                settings.folded.insert(tab.order.sections[0].label.clone());
            }
            order.group(&tab.entries, settings, None, || false);
            Arc::new(order)
        };
        let expanded = build(tab, sections::By::Kind, false);
        tab.set_order(&expanded);
        tab.offset = 399.0;
        let folded = build(tab, sections::By::Kind, true);
        tab.set_order(&folded);
        assert_eq!(tab.offset, 399.);
        tab.set_order(&expanded);
        assert_eq!(tab.offset, 399.);
        tab.set_order(&build(tab, sections::By::Name, false));
        assert_eq!(tab.offset, 0.);
    }

    #[test]
    fn archive_candidates_require_minimum_size_but_allow_headers_split_across_volumes() {
        for (name, size, candidate) in [
            ("a.zip", 21, false),
            ("a.zip", 22, true),
            ("b.7Z", 31, false),
            ("b.7Z", 32, true),
            ("c.zip.001", 0, false),
            ("c.ZIP.001", 1, true),
            ("d.7z.001", 1, true),
            ("d.7z.002", 32, false),
            ("e.txt.001", 32, false),
        ] {
            let mut totals = SelectionTotals::default();
            let entry = Entry::new(name.into(), 0, size, 0);
            totals.change(0, &entry, true);
            assert_eq!(totals.archives, usize::from(candidate), "{name} {size}");
            totals.change(0, &entry, false);
            assert_eq!(totals.archives, 0);
        }
    }

    #[test]
    fn archive_menu_uses_selection_totals_and_cancel_keeps_selection() {
        let (mut app, screen) = list_screen(4);
        let workers = Workers::new(screen.ctx.clone());
        let tab = app.current();
        tab.entries = Arc::new(vec![
            Entry::new("folder.zip".into(), 0x10, 0, 0),
            Entry::new("a.zip".into(), 0, 22, 0),
            Entry::new("b.7Z".into(), 0, 32, 0),
        ]);
        tab.set_order(&Arc::new(ListOrder::new(
            &tab.entries,
            Arc::new(vec![0, 1, 2]),
            Sort::default(),
            String::new(),
            || false,
        )));
        let only_archives = |tab: &Tab| tab.selected_paths(PathBuf::new()).only_archives();
        assert!(!only_archives(tab));
        tab.select_all();
        assert!(!only_archives(tab));
        tab.select(0, true, false);
        assert!(only_archives(tab));
        tab.select(2, false, false);
        let (id, generation) = (tab.id, tab.request);
        app.archive = Some(Arc::new(crate::archive::Job::new(
            crate::archive::Mode::Choose,
        )));
        let old = crate::language::Language::parse("en-US").activate();
        app.update(
            Message::OperationDone(
                id,
                generation,
                true,
                Arc::new(Err("上書きをキャンセルしました".into())),
            ),
            &workers,
        );
        old.activate();
        assert_eq!(app.note, "Overwrite canceled");
        assert!(!app.current().loading);
        assert!(app.current().selection.contains(2));
        assert!(!app.current().selection.contains(1));
    }

    #[test]
    fn selected_status_tracks_filtered_rows_and_ctrl_click() {
        let mut tab = Tab::new(1);
        let root = PathBuf::from(r"C:\資料");
        tab.history.visit(root.clone());
        tab.entries = Arc::new(vec![
            Entry::new("非表示.log".into(), 0, 99, 0),
            Entry::new("表示1".into(), 0x10, 1000, 0),
            Entry::new("表示2😀.txt".into(), 0, 1234, 0),
            Entry::new("表示3.txt".into(), 0, 0, 0),
        ]);
        let order = Arc::new(ListOrder::new(
            &tab.entries,
            Arc::new(vec![1, 2, 3, 0]),
            Sort::default(),
            "表示*".into(),
            || false,
        ));
        tab.set_order(&order);
        tab.select(1, false, false);
        assert_eq!(tab.selection.file_bytes(), None);
        assert_eq!(tab.single_path(), Some(root.join("表示1")));
        tab.select(3, false, true);
        assert_eq!(tab.selection.file_bytes(), Some(1234));
        assert_eq!(tab.single_path(), None);
        tab.select_all();
        assert_eq!(tab.selection.file_bytes(), Some(1234));
        tab.select(1, true, false);
        tab.select(3, true, false);
        assert_eq!(tab.single_path(), Some(root.join("表示2😀.txt")));
        tab.select(2, true, false);
        assert_eq!(tab.selection.file_bytes(), None);
        tab.select(3, true, false);
        assert_eq!(tab.selection.file_bytes(), Some(0));
        let mut expanded = ListOrder::new(
            &tab.entries,
            order.sorted.clone(),
            Sort::default(),
            order.filter.clone(),
            || false,
        );
        expanded.find_item(&tab.entries, OsStr::new("非表示.log"), true);
        tab.set_order(&Arc::new(expanded));
        assert_eq!(tab.selection.file_bytes(), None);
        tab.select_all();
        assert_eq!(tab.selection.file_bytes(), Some(1333));
    }

    #[test]
    fn menu_toggle_decides_once_for_the_selection_and_rejects_missing_targets()
    -> std::io::Result<()> {
        use crate::tags::{Edit, Tag, Targets, sqlite};
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let files = ["資料0.txt", "資料1.txt", "資料2.txt"].map(|name| root.join(name));
        for path in &files {
            std::fs::write(path, b"x")?;
        }
        let first = sqlite::save(
            root,
            Edit::Add(
                Tag {
                    name: "分類".into(),
                    ..Default::default()
                },
                Some(Targets::Single(files[0].clone())),
            ),
        )?;
        let id = first.id_for_key("分類").unwrap();
        let mut db = sqlite::Database::default();
        let (mut app, _) = list_screen(3);
        let tab = app.current();
        tab.select(0, false, false);
        tab.select(1, true, false);
        let selected = tab.selected_paths(root.into());
        assert_eq!(selected.tag_counts(&first), (2, [(id, 1)].into()));
        let toggle = || Edit::Toggle(id, Targets::Selection(selected.clone()));
        let all = db.save(root, &first, toggle())?;
        assert_eq!(selected.tag_counts(&all), (2, [(id, 2)].into()));
        assert!(!all.has(&files[2], id));
        // 古いメニューではまだ一部だけに付いていても、DBでは全件なので全件解除。
        let none = db.save(root, &first, toggle())?;
        assert_eq!(selected.tag_counts(&none), (2, Default::default()));
        tab.select_all();
        assert_eq!(
            tab.selected_paths(root.into()).tag_counts(&all),
            (3, [(id, 2)].into())
        );
        std::fs::rename(&files[1], root.join("移動後.txt"))?;
        assert!(db.save(root, &none, toggle()).is_err());
        let unchanged = db.read(root, &root.join("unused"))?;
        assert!(!unchanged.has(&files[0], id));
        assert!(!unchanged.has(&files[1], id));
        Ok(())
    }

    #[test]
    fn layout_choices_keep_the_same_selection_cursor_and_keyboard_focus() {
        let (mut app, _) = list_screen(4);
        let workers = Workers::new(egui::Context::default());
        let tab = app.current();
        tab.select(1, false, false);
        tab.select(3, true, false);
        tab.row_focus = true;
        for (mode, _) in view::grid::Mode::CHOICES {
            for command in [
                Message::Action(Action::Layout(mode)),
                Message::ViewMode(mode),
            ] {
                app.update(command, &workers);
                let tab = app.current();
                assert_eq!(tab.mode, mode);
                assert_eq!(tab.cursor, Some(3));
                assert!(tab.row_focus);
                assert!(tab.selection.contains(1) && tab.selection.contains(3));
                assert_eq!(tab.selection.count(4), 2);
            }
        }
    }

    #[test]
    fn background_sort_respects_direction_and_hidden_column_after_refresh() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.current().history.visit("一覧".into());
        let sort = Sort {
            column: Column::Created,
            descending: true,
        };
        app.action(Action::Order(sort), &workers);
        let tab = app.current();
        assert_eq!(tab.sort, sort);
        tab.ensure_order(&workers);
        assert_eq!(tab.sort, sort);
        assert!(tab.sort_task.is_some());
    }

    #[test]
    fn duplicate_sort_and_quick_reversal_do_not_resubmit_the_same_work() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        let tab = app.current();
        tab.entries = Arc::new(vec![Entry::new("a".into(), 0, 0, 0)]);
        tab.set_order(&Arc::new(ListOrder::new(
            &tab.entries,
            Arc::new(vec![0]),
            Sort::default(),
            String::new(),
            || false,
        )));
        let original = tab.order.clone();
        tab.sort.descending = true;
        tab.request_order(&workers);
        let task = tab.sort_task.as_ref().unwrap().0.clone();
        let generation = tab.sort_request;
        tab.request_order(&workers);
        assert!(tab.sort_request == generation);
        assert!(!task.is_cancelled());
        tab.sort.descending = false;
        tab.request_order(&workers);
        assert!(task.is_cancelled());
        assert!(tab.sort_request != generation);
        assert!(tab.sort_task.is_none());
        assert!(Arc::ptr_eq(&tab.order, &original));
        tab.filter = "a".into();
        tab.request_order(&workers);
        assert!(tab.sort_task.is_some());
    }

    #[test]
    fn switching_folder_order_reuses_the_sorted_groups() {
        let dir = windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY.0;
        let entries = [
            Entry::new("資料2".into(), dir, 0, 0),
            Entry::new("資料10".into(), dir, 0, 0),
            Entry::new("資料2.txt".into(), 0, 2, 0),
            Entry::new("資料10.txt".into(), 0, 10, 0),
        ];
        let sort = Sort {
            column: Column::Name,
            descending: true,
        };
        let original = Arc::new(entries::sort_indices(&entries, sort));
        let files = ListOrder::build(
            &entries,
            original.clone(),
            sort,
            String::new(),
            true,
            || false,
        );
        assert_eq!(*files.visible, [3, 2, 1, 0]);
        assert_eq!(*original, [1, 0, 3, 2]);
        let filtered = ListOrder::build(
            &entries,
            files.sorted.clone(),
            sort,
            "資料".into(),
            true,
            || false,
        );
        assert!(Arc::ptr_eq(&files.sorted, &filtered.sorted));
        let dirs = ListOrder::build(
            &entries,
            filtered.sorted,
            sort,
            String::new(),
            false,
            || false,
        );
        assert_eq!(dirs.visible, original);
        let mut tab = Tab::new(3);
        tab.explorer_order = true;
        assert!(!tab.files_first());
        tab.sort = sort;
        assert!(tab.files_first());
    }

    #[test]
    fn density_updates_all_tabs_and_preserves_the_first_visible_row() {
        let (mut app, mut screen) = list_screen(100);
        let workers = Workers::new(screen.ctx.clone());
        app.tabs.push(Tab::new(8));
        app.current().offset = 240.0;
        for density in [Density::Compact, Density::Comfortable, Density::Standard] {
            let prefs = Preferences {
                density,
                horizontal_lines: true,
                vertical_lines: true,
                ..Default::default()
            };
            app.apply_preferences(prefs, &workers);
            let (height, font, icon) = density.sizes();
            for tab in &app.tabs {
                assert_eq!(
                    (tab.row_height(), tab.font_size, tab.icon_side()),
                    (height, font, icon)
                );
            }
            screen.draw(&mut app, vec![]);
            assert_eq!(app.current().offset, height * 10.0);
            app.current().zoom(1);
            app.current().zoom(0);
            assert_eq!(app.current().font_size, font);
        }
        app.vertical = true;
        app.preferences.after_selected = true;
        app.update(Message::AddTab, &workers);
        assert_eq!(app.active, 1);
        assert_eq!(app.tabs[2].id, 8);
        app.current().cancel_tasks();
    }

    #[test]
    fn zoom_keeps_top_row_and_is_local_to_tab() {
        let mut tab = Tab::new(1);
        tab.offset = 2400.0;
        for _ in 0..20 {
            tab.zoom(1);
        }
        assert_eq!(tab.font_size, 24.0);
        assert_eq!(Tab::new(2).row_height(), 24.0);
        assert!((tab.offset / tab.row_height() - 100.0).abs() < 0.001);
        for _ in 0..20 {
            tab.zoom(-1);
        }
        assert_eq!(tab.font_size, 8.0);
        tab.zoom(0);
        assert_eq!(tab.row_height(), 24.0);
        assert!((tab.offset - 2400.0).abs() < 0.01);
    }

    #[test]
    fn every_layout_virtualizes_100000_items_and_reaches_the_last_item() {
        use crate::keyboard;
        let (mut app, mut screen) = list_screen(100_000);
        let workers = Workers::new(screen.ctx.clone());
        for (mode, _) in view::grid::Mode::CHOICES {
            app.update(Message::ViewMode(mode), &workers);
            app.current().move_cursor(keyboard::Movement::First, false);
            screen.draw(&mut app, vec![]);
            let top = screen.screen.visible_rows.clone();
            assert_eq!(top.start, 0);
            assert!((1..=128).contains(&top.len()));
            app.current().move_cursor(keyboard::Movement::Last, false);
            screen.draw(&mut app, vec![]);
            let end = screen.screen.visible_rows.clone();
            assert_eq!(end.end, 100_000);
            assert!((1..=128).contains(&end.len()));
            println!("{mode:?}: {top:?}, {end:?}");
        }
    }

    #[test]
    fn egui_virtualizes_100000_rows_and_restores_scroll() {
        use crate::keyboard::Movement;
        let (mut app, mut test) = list_screen(100_000);
        let mut draw = |app: &mut Explorer| {
            test.draw(app, vec![]);
            test.screen.visible_rows.clone()
        };
        let top = draw(&mut app);
        assert_eq!(top.start, 0);
        assert!((1..=30).contains(&top.len()));
        app.current().move_cursor(Movement::Last, false);
        let bottom = draw(&mut app);
        assert_eq!(bottom.end, 100_000);
        assert!((1..=30).contains(&bottom.len()));
        app.insert_tab(1, Tab::new(1));
        assert!(draw(&mut app).is_empty());
        app.switch(0);
        assert_eq!(draw(&mut app), bottom);
        app.current().move_cursor(Movement::By(-1), true);
        assert_eq!(app.current().selection.count(100_000), 2);
        app.current().move_cursor(Movement::By(1), true);
        assert_eq!(app.current().selection.count(100_000), 1);
        app.current().move_cursor(Movement::First, false);
        assert_eq!(draw(&mut app), top);
        println!("egui show_rows: top={top:?}, bottom={bottom:?}");
    }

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
    fn folder_filter_survives_navigation_and_can_be_cleared_on_an_empty_result() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let child = root.path().join("子フォルダー");
        std::fs::create_dir(&child)?;
        std::fs::write(child.join("資料1.TXT"), b"1")?;
        std::fs::write(child.join("別.log"), b"2")?;
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        let wait = |app: &mut Explorer| {
            let deadline = Instant::now() + Duration::from_secs(10);
            while app.current().loading || app.current().sort_task.is_some() {
                assert!(Instant::now() < deadline);
                if let Some(message) = workers.next() {
                    app.update(message, &workers);
                } else {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            assert!(app.current().error.is_none());
        };

        // 復元したタブで条件に合う名前は子の中だけ。親に戻っても子は選択しない。
        app.current().history.visit(root.path().into());
        app.current().filter = "資料?.txt".into();
        app.current().deferred = true;
        app.activate_deferred(&workers);
        wait(&mut app);
        assert!(app.current().order.visible.is_empty());
        app.update(Message::Navigate(child.clone()), &workers);
        wait(&mut app);
        assert_eq!(app.current().filter, "資料?.txt");
        assert_eq!(app.current().order.visible.len(), 1);
        app.update(Message::Up, &workers);
        wait(&mut app);
        assert!(app.current().order.visible.is_empty());
        assert!(app.current().single_index().is_none());
        for message in [Message::History(Direction::Back), Message::Refresh] {
            app.update(message, &workers);
            wait(&mut app);
            assert_eq!(app.current().history.current(), Some(child.as_path()));
            assert_eq!(app.current().order.visible.len(), 1);
        }
        app.update(Message::History(Direction::Forward), &workers);
        wait(&mut app);
        assert!(app.current().order.visible.is_empty());
        app.update(Message::Filter, &workers);
        assert_eq!(app.edit.as_ref().unwrap().text, "資料?.txt");
        app.update(Message::Cancel, &workers);
        wait(&mut app);
        assert!(app.current().filter.is_empty());
        assert_eq!(app.current().order.visible.len(), 1);

        // アドレス欄でファイル自体を指定した場合は、従来どおりその行の表示を優先する。
        let file = child.join("別.log");
        app.current().filter = "資料?.txt".into();
        app.navigate_to(file.clone(), true, &workers);
        wait(&mut app);
        assert!(app.current().filter.is_empty());
        assert_eq!(app.current().single_path(), Some(file));
        Ok(())
    }

    #[test]
    fn folder_filter_stays_out_of_new_tabs_and_virtual_views() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(r"C:\資料".into());
        app.current().filter = "*.txt".into();
        app.update(Message::OpenInTab(PathBuf::new()), &workers);
        assert!(app.current().filter.is_empty());
        app.switch(0);
        assert_eq!(app.current().filter, "*.txt");
        app.update(Message::Navigate("tag:仕事".into()), &workers);
        assert_eq!(app.current().history.special(), Some(Virtual::Tag));
        assert!(app.current().filter.is_empty());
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
            watch: Default::default(),
            address_file: false,
            entries: Arc::new(entries),
            order: Arc::new(order),
            reselect: Some(index),
            transferred: None,
            refreshed: None,
            enumerate: Duration::ZERO,
            sort: Duration::ZERO,
        });
        let mut tab = Tab::new(1);
        tab.history.visit(root.clone());
        tab.pending = Some(Destination::Reveal(ItemChange::Created {
            name: name.clone(),
            rename: true,
            record: Arc::default(),
        }));
        let ticket = tab.request.advance();
        assert_eq!(tab.receive(ticket, &data), Some(root.join(&name)));
        assert!(tab.selection.contains(index));
        tab.pending = Some(Destination::Reveal(ItemChange::Renamed(
            "old".into(),
            name,
            Default::default(),
        )));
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
            closed.record(tab, 0, false);
            assert!(entries.upgrade().is_none());
        }
        assert_eq!(closed.recent.len(), 20);
        assert_eq!(closed.recent[0].id, 21);
        assert_eq!(closed.recent[19].id, 2);
        assert!(closed.prepare(1, 22).is_none());
        assert!(closed.prepare(2, 22).is_some());
        closed.record(sample_tab(23), 0, true);
        assert_eq!(closed.recent.len(), 20);
        assert_eq!(closed.recent[19].id, 2);
    }

    #[test]
    fn pasted_items_follow_visible_order_and_skip_hidden_files() {
        let entries = [
            Entry::new("既存.txt".into(), 0, 1, 0),
            Entry::new("資料.txt".into(), 0, 2, 0),
            Entry::new("資料 (2).txt".into(), 0, 3, 0),
            Entry::new("別の画像.png".into(), 0, 4, 0),
        ];
        let order = ListOrder::new(
            &entries,
            Arc::new(vec![2, 0, 3, 1]),
            Sort::default(),
            "*.txt".into(),
            || false,
        );
        let names = HashSet::from([
            "資料 (2).txt".into(),
            "資料.txt".into(),
            "別の画像.png".into(),
        ]);
        let task = Task::default();
        let rows = TransferredRows::find(&entries, &order, &names, &task).unwrap();
        assert_eq!((rows.position, rows.index), (0, 2));
        assert!(rows.selected.contains(1) && rows.selected.contains(2));
        assert!(!rows.selected.contains(0) && !rows.selected.contains(3));
        assert_eq!(rows.selected.file_bytes(), Some(5));
        task.cancel();
        assert!(TransferredRows::find(&entries, &order, &names, &task).is_none());
    }

    #[test]
    fn restore_keeps_history_and_view_when_another_tab_closes() {
        let mut closed = ClosedTabs::default();
        let mut original = sample_tab(1);
        original.preview = Some(276.0);
        original.font_size = 20.0;
        original.offset = 288.5;
        original.horizontal_offset = 120.0;
        closed.record(original, 2, false);
        closed.record(sample_tab(2), 0, true);
        let tab = closed.prepare(1, 3).unwrap();
        assert_eq!(tab.sort, sample_tab(1).sort);
        assert_eq!(tab.filter, "*.txt");
        let data = Ok(Loaded {
            watch: Default::default(),
            address_file: false,
            entries: Arc::default(),
            order: Arc::new(ListOrder {
                sort: tab.sort,
                filter: tab.filter.clone(),
                ..Default::default()
            }),
            reselect: None,
            transferred: None,
            refreshed: None,
            enumerate: Duration::ZERO,
            sort: Duration::ZERO,
        });
        tab.pending = Some(Destination::Refresh);
        let ticket = tab.request.advance();
        assert!(closed.prepare(2, 4).is_none());
        closed.record(sample_tab(5), 1, false);
        assert!(closed.finish(1, ticket, &data).unwrap().is_none());
        assert!(closed.finish(3, ticket + 1, &data).unwrap().is_none());
        let RestoredTab {
            index,
            tab: restored,
            right,
        } = closed.finish(3, ticket, &data).unwrap().unwrap();
        assert!(!right);
        assert_eq!((index, restored.id), (2, 3));
        assert_eq!(restored.font_size, 20.0);
        assert_eq!(restored.preview, Some(276.0));
        assert_eq!(
            (restored.horizontal_offset, restored.offset),
            (120.0, 288.5)
        );
        assert_eq!(restored.history.current(), Some(Path::new("資料/報告")));
        assert_eq!(restored.history.back(), Some(Path::new("資料")));
        assert_eq!(
            restored.history.forward(),
            Some(Path::new("資料/報告/提出済み"))
        );
        assert_eq!(restored.filter, "*.txt");
        assert_eq!(
            closed.recent.iter().map(|t| t.id).collect::<Vec<_>>(),
            [3, 2]
        );
    }

    #[test]
    fn failed_restore_can_retry_initial_loading_path() {
        let mut closed = ClosedTabs::default();
        let mut tab = Tab::new(1);
        tab.pending_path = Some("読み込み中".into());
        closed.record(tab, 0, false);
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
        tab.select_all();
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
        let restore = filtered_selection::Restored::prepare(&tab);
        let restored = restore(&cleared, &tab.entries, &Task::default());
        tab.apply_order(&Arc::new(cleared), restored.as_ref());
        assert!(Arc::ptr_eq(&tab.order.visible, &sorted));
        assert_eq!(tab.selection.count(tab.order.visible.len()), 1);
        assert_eq!(
            tab.selected_paths(root.clone()).collect(),
            [root.join("app.rs")]
        );
    }
}
