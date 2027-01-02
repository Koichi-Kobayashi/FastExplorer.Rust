//! Shell 名前空間の一覧。ごみ箱の項目はファイルのパスに変換せず、Shell の識別子で操作する。
//! ネットワークの一覧から共有を開いた時点で初めて通常のファイル一覧に切り替える。
use super::{
    Explorer,
    model::Action,
    view::{Palette, glyph},
};
use crate::{
    language::{self, Language, fill, item_count, selected_count, tr},
    network::Browser,
    recycle_order::{Field, Order, Sort},
};
use fast_explorer::shell::NetworkItem;
use fast_explorer::{
    entries::{self, Entry},
    navigation::{self, Virtual},
    shell::recycle::{self, Command, Snapshot},
};
use gpui::{
    ClickEvent, Context, Div, KeyDownEvent, MouseButton, ScrollStrategy, Stateful, Window, div,
    prelude::*, px, rgb, uniform_list,
};
use std::{
    collections::BTreeSet,
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

mod menu;
mod tag_files;
pub(super) use tag_files::TagSelection;
mod reconnect;

const HEIGHT: f32 = 28.;

#[derive(Clone)]
enum Source {
    Bin(Arc<Snapshot>),
    Network(Arc<Vec<NetworkItem>>),
    Tag(Arc<Vec<PathBuf>>),
}

impl Source {
    fn len(&self) -> usize {
        match self {
            Self::Bin(data) => data.rows.len(),
            Self::Network(items) => items.len(),
            Self::Tag(paths) => paths.len(),
        }
    }

    fn name(&self, i: usize) -> &OsStr {
        match self {
            Self::Bin(data) => data.rows[i].display_name(),
            Self::Network(items) => OsStr::new(&items[i].name),
            Self::Tag(paths) => paths[i].as_os_str(),
        }
    }

    // フィルターは表示順の添字だけを変える。選択後の照合では元の Snapshot を使う。
    fn filter(&self, query: &str, cancel: &AtomicBool) -> Arc<Vec<usize>> {
        let order = Arc::new((0..self.len()).collect());
        if query.trim().is_empty() {
            return order;
        }
        let mut names = Vec::with_capacity(self.len());
        for i in 0..self.len() {
            if cancel.load(Ordering::Relaxed) {
                return Default::default();
            }
            names.push(Entry::new(self.name(i).into(), 0, 0, 0));
        }
        entries::filter_indices(&names, &order, query, || cancel.load(Ordering::Relaxed))
    }
}

struct Pending(Arc<AtomicBool>);
impl Drop for Pending {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

enum Request {
    Bin(Command),
    Unassign(super::profile::TagTarget),
}
struct Prompt {
    command: Request,
    // 確認時に対象を確定する。確認中の再取得・タブ切り替えでこの情報は破棄される。
    targets: Arc<[usize]>,
    accept: bool,
}

#[derive(Default)]
struct Selection {
    rows: BTreeSet<usize>,
    anchor: Option<usize>,
    cursor: Option<usize>,
    row_focus: bool,
}
impl Selection {
    fn select(&mut self, row: usize, ctrl: bool, shift: bool) {
        self.row_focus = false;
        if !ctrl {
            self.rows.clear()
        }
        if shift && let Some(anchor) = self.anchor {
            self.rows.extend(anchor.min(row)..=anchor.max(row));
        } else {
            if !self.rows.insert(row) {
                self.rows.remove(&row);
            }
            self.anchor = Some(row);
        }
        self.cursor = Some(row);
    }
    fn all(&mut self, len: usize) {
        self.row_focus = false;
        self.rows = (0..len).collect();
        self.anchor = (!self.rows.is_empty()).then_some(0);
        self.cursor = self.anchor;
    }
    fn targets(&self, visible: &[usize]) -> Option<Vec<usize>> {
        if self.rows.is_empty() {
            return None;
        }
        self.rows.iter().map(|&i| visible.get(i).copied()).collect()
    }
}

#[derive(Default)]
pub(super) struct Special {
    location: Option<(u64, PathBuf)>,
    filter: String,
    menu: Option<gpui::Point<gpui::Pixels>>,
    sort: Sort,
    explorer_order: bool,
    resort: bool,
    pending: Option<Pending>,
    source: Option<Source>,
    files: Arc<Vec<tag_files::TagFile>>,
    visible: Arc<Vec<usize>>,
    selection: Selection,
    prompt: Option<Prompt>,
    applying: bool,
    refresh: bool,
    message: String,
    opening: Option<Pending>,
    reconnect: Option<Pending>,
}

impl Special {
    pub(super) fn confirming(&self) -> bool {
        self.prompt.is_some()
    }
    pub(super) fn applying(&self) -> bool {
        self.applying
    }
    pub(super) fn reset(&mut self) {
        if self.location.is_some() {
            *self = Self {
                applying: self.applying,
                sort: self.sort,
                refresh: true,
                ..Self::default()
            };
        }
    }

    fn at(&self, id: u64, path: &Path) -> bool {
        self.location
            .as_ref()
            .is_some_and(|(tab, current)| *tab == id && current.as_os_str() == path.as_os_str())
    }

    fn begin(&mut self) -> Arc<AtomicBool> {
        let token = Arc::new(AtomicBool::new(false));
        self.opening = None;
        self.reconnect = None;
        self.pending = Some(Pending(token.clone()));
        self.selection = Selection::default();
        self.visible = Default::default();
        self.prompt = None;
        self.menu = None;
        self.message.clear();
        token
    }

    fn finish(&mut self, token: &Arc<AtomicBool>, result: Result<Update, String>) -> bool {
        if !self
            .pending
            .as_ref()
            .is_some_and(|p| Arc::ptr_eq(&p.0, token))
        {
            return false;
        }
        self.pending = None;
        match result {
            Ok(update) => {
                self.files = update.files;
                self.visible = update.visible;
                self.source = Some(update.source);
                self.selection = update.selection;
                self.message = update.message;
                update.disconnected
            }
            Err(message) => {
                // 最新の識別子を取得できない間は再操作させない。
                self.source = None;
                self.message = message;
                false
            }
        }
    }

    pub(super) fn status(&self) -> String {
        if self.applying && !matches!(self.source, Some(Source::Network(_) | Source::Tag(_))) {
            return tr("Windowsで操作中…").into();
        }
        if self.pending.is_some() {
            return tr("読み込み中…").into();
        }
        let mut status = item_count(self.visible.len());
        if !self.selection.rows.is_empty() {
            status.push('　');
            status.push_str(&selected_count(self.selection.rows.len()));
        }
        if let Some(Source::Bin(source)) = &self.source
            && source.skipped > 0
        {
            status.push('　');
            status.push_str(&fill(
                "詳細を取得できなかった{0}件を除外しました。",
                source.skipped,
            ));
        }
        status
    }

    // 行・見出しのクリックが届いた時点で別の一覧に差し替わっていたら無効。
    // 選択後から確認までの間も、表示行と元の Shell 項目の対応を固定する。
    fn matches_view(&self, visible: &Arc<Vec<usize>>) -> bool {
        self.pending.is_none() && self.prompt.is_none() && Arc::ptr_eq(visible, &self.visible)
    }

    fn ask(&mut self, command: Command) {
        if self.prompt.is_some() || self.pending.is_some() || self.applying {
            return;
        }
        let Some(Source::Bin(snapshot)) = &self.source else {
            return;
        };
        let Some(targets) = self.selection.targets(&self.visible) else {
            return;
        };
        if targets.iter().all(|&i| i < snapshot.rows.len()) {
            self.prompt = Some(Prompt {
                command: Request::Bin(command),
                targets: targets.into(),
                accept: false,
            });
        }
    }

    fn destination(&self, row: usize) -> Option<Action> {
        let i = *self.visible.get(row)?;
        match self.source.as_ref()? {
            Source::Network(items) => items
                .get(i)
                .filter(|item| !item.is_device())
                .map(|item| Action::Visit(item.path.clone())),
            Source::Tag(paths) => {
                // タグ管理画面と同じく、保存済みのファイルを実行せず格納場所で選択する。
                let path = paths.get(i)?.clone();
                Some(if path.parent().is_some() {
                    Action::Reveal(path)
                } else {
                    Action::Visit(path)
                })
            }
            Source::Bin(_) => None,
        }
    }

    pub(super) fn same_members(&self, members: Option<&Arc<Vec<PathBuf>>>) -> bool {
        match (&self.source, members) {
            (Some(Source::Tag(current)), Some(paths)) => Arc::ptr_eq(current, paths),
            (None, None) => true,
            _ => false,
        }
    }
}

struct Update {
    source: Source,
    files: Arc<Vec<tag_files::TagFile>>,
    visible: Arc<Vec<usize>>,
    selection: Selection,
    message: String,
    disconnected: bool,
}

impl Update {
    // ワーカー上で通常版と同じ比較順を使う。Snapshot 内の行番号は一切書き換えない。
    // 選択・アンカー・現在行も名前でなく元の行番号に従って移す。
    fn sorted(mut self, sort: Sort, explorer_order: bool) -> Self {
        let Source::Bin(snapshot) = &self.source else {
            return self;
        };
        let order = Order::new(snapshot, Some(sort));
        let old = &self.visible;
        let visible = if old.len() == snapshot.rows.len() {
            (0..old.len())
                .map(|i| order.row(i, explorer_order))
                .collect::<Vec<_>>()
        } else {
            let mut filtered = old.as_ref().clone();
            filtered.sort_unstable_by_key(|&i| order.position(i, explorer_order));
            filtered
        };
        let selection = &mut self.selection;
        if !selection.rows.is_empty() || selection.cursor.is_some() || selection.anchor.is_some() {
            // 絞り込み中は表示されていない元行があるため、逆引き表を作る。
            let mut positions = vec![usize::MAX; snapshot.rows.len()];
            for (position, &index) in visible.iter().enumerate() {
                positions[index] = position;
            }
            let remap = |row: usize| {
                old.get(row)
                    .map(|&index| positions[index])
                    .filter(|&i| i != usize::MAX)
            };
            selection.rows = selection.rows.iter().copied().filter_map(remap).collect();
            selection.cursor = selection.cursor.and_then(remap);
            selection.anchor = selection.anchor.and_then(remap);
        }
        self.visible = Arc::new(visible);
        self
    }

    fn new(source: Source, query: &str, cancel: &AtomicBool) -> Self {
        Self::filtered(source, query, cancel, None)
    }

    fn filtered(
        source: Source,
        query: &str,
        cancel: &AtomicBool,
        cache: Option<Arc<Vec<tag_files::TagFile>>>,
    ) -> Self {
        let mut visible = source.filter(query, cancel);
        let mut files = Arc::default();
        if let Source::Tag(paths) = &source {
            files = cache.unwrap_or_else(|| tag_files::inspect(paths, cancel));
            tag_files::filtered(&files, &mut visible);
        }
        Self {
            source,
            files,
            visible,
            selection: Selection::default(),
            message: String::new(),
            disconnected: false,
        }
    }
}

// Shell の COM 初期化は STA が必要。ワーカーが使う COM の状態に依存しない専用スレッドで呼ぶ。
fn recycle_work(
    language: Language,
    prompt: Option<(Prompt, Arc<Snapshot>)>,
    query: &str,
    cancel: Arc<AtomicBool>,
    sort: Sort,
    explorer_order: bool,
) -> Result<Update, String> {
    let query = query.to_owned();
    std::thread::Builder::new()
        .name("gpui-recycle".into())
        .spawn(move || {
            // 表示言語はスレッドごとの設定。この処理専用の STA にも引き継ぐ。
            language.activate();
            let mut targets = Vec::new();
            let mut error = None;
            if let Some((prompt, snapshot)) = &prompt {
                targets = prompt
                    .targets
                    .iter()
                    .map(|&i| snapshot.rows.get(i))
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| tr("選択内容を確認してください"))?;
                if targets.is_empty() {
                    return Err(tr("選択内容を確認してください").into());
                }
                // apply が Shell を再列挙して全件の PIDL・削除日時・元の場所を再照合する。
                // 受付後の処理は画面遷移で中断せず、再表示だけをキャンセルする。
                let Request::Bin(command) = prompt.command else {
                    return Err(tr("選択内容を確認してください").into());
                };
                error = recycle::apply(command, &targets).err();
            }
            if cancel.load(Ordering::Relaxed) {
                return Err(String::new());
            }
            let snapshot = Arc::new(recycle::list(|| cancel.load(Ordering::Relaxed)).map_err(
                |e| {
                    format!(
                        "{} {e}",
                        tr("ごみ箱を再取得できません。F5 で更新してください。")
                    )
                },
            )?);
            let mut result = Update::new(Source::Bin(snapshot.clone()), &query, &cancel);
            if !targets.is_empty() {
                // Windows 側のキャンセルや一部スキップを成功とみなさない。
                let remaining = snapshot.remaining(&targets);
                result.selection.rows = result
                    .visible
                    .iter()
                    .enumerate()
                    .filter_map(|(i, id)| remaining.contains(id).then_some(i))
                    .collect();
                result.selection.cursor = result.selection.rows.first().copied();
                result.selection.anchor = result.selection.cursor;
                result.message = format!(
                    "{}　{}",
                    fill("対象 {0} 件", targets.len()),
                    fill("再取得後も残っている項目 {0} 件", remaining.len())
                );
                if snapshot.skipped > 0 {
                    result.message.push('　');
                    result.message.push_str(tr(
                        "一部の項目を読み取れなかったため、結果を確認できない場合があります。",
                    ));
                }
                if let Some(error) = error {
                    result.message = format!(
                        "{} {error}　{}",
                        tr("操作を完了できませんでした。"),
                        result.message
                    )
                }
            }
            Ok(result.sorted(sort, explorer_order))
        })
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| {
            language.with_active(|| {
                tr("ごみ箱の処理を完了できませんでした。更新してください。").to_owned()
            })
        })?
}

impl Explorer {
    #[cfg(test)]
    pub(super) fn test_unassign_selection(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.special.selection.all(self.special.visible.len());
        self.ask_unassign(cx);
        assert!(self.special.confirming());
        self.answer_special(false, w, cx);
        assert_eq!(self.library.borrow().tags["資料"].len(), 2);
        self.ask_unassign(cx);
        self.answer_special(true, w, cx);
        assert!(self.library.borrow().tags["資料"].is_empty());
    }

    fn current_special(&self) -> bool {
        if !self.special.at(self.tab().id, self.tab().path())
            || self.special.filter != self.tab().filter
            || self.special.pending.is_some()
            || self.special.resort
        {
            return false;
        }
        match (&self.special.source, self.tab().history.special()) {
            (Some(Source::Tag(_)), Some(Virtual::Tag)) => {
                let lib = self.library.borrow();
                !lib.tag_import_pending
                    && self.special.same_members(
                        navigation::tag_key(self.tab().path()).and_then(|key| lib.tags.get(key)),
                    )
            }
            (Some(Source::Bin(_)), Some(Virtual::RecycleBin)) => !self.special.applying,
            (Some(Source::Network(_)), Some(Virtual::Network | Virtual::Server)) => true,
            _ => false,
        }
    }

    fn ensure_special(&mut self, kind: Virtual, cx: &mut Context<Self>) {
        // 表示名が変わっても、仮想パスの固定キーから同じメンバーを参照する。
        // 未登録のキーでもタブは残す。SQLite の読み取りや仮想パスのファイル列挙は行わない。
        let members = navigation::tag_key(self.tab().path())
            .and_then(|key| self.library.borrow().tags.get(key).cloned());
        let same = self.special.at(self.tab().id, self.tab().path())
            && (kind != Virtual::Tag || self.special.same_members(members.as_ref()));
        let sort = self.special.sort;
        let explorer_order = self.general.explorer_order;
        let resort = kind == Virtual::RecycleBin
            && self.special.prompt.is_none()
            && self.special.pending.is_none()
            && (self.special.resort || self.special.explorer_order != explorer_order);
        if same
            && !resort
            && (self.special.filter == self.tab().filter || self.special.reconnect.is_some())
        {
            return;
        }
        if self.special.applying && kind == Virtual::RecycleBin {
            return;
        }
        let path = self.tab().path().to_owned();
        let query = self.tab().filter.clone();
        let refresh = std::mem::take(&mut self.special.refresh);
        if !same {
            self.special.source = members.map(Source::Tag);
            self.special.location = Some((self.tab().id, path.clone()));
        }
        let keep = same && resort && self.special.filter == query;
        self.special.filter = query.clone();
        self.special.resort = false;
        self.special.explorer_order = explorer_order;
        // タブ切り替えや更新時には、タブごとに保持しているスクロール位置を引き継ぐ。
        let page = &mut self.pages[self.active];
        page.restore_scroll();
        let source = self.special.source.clone();
        let cached = match &source {
            Some(Source::Tag(paths)) if same && self.special.files.len() == paths.len() => {
                Some(self.special.files.clone())
            }
            _ => None,
        };
        if !same {
            self.special.files = Arc::default();
        }
        let previous = keep.then(|| {
            (
                self.special.visible.clone(),
                std::mem::take(&mut self.special.selection),
                std::mem::take(&mut self.special.message),
            )
        });
        let token = self.special.begin();
        let check = token.clone();
        let executor = cx.background_executor().clone();
        let language = language::current();
        let work = cx.background_spawn(async move {
            if let Some(source) = source {
                let result = if let Some((visible, selection, message)) = previous {
                    Update {
                        files: Arc::default(),
                        source,
                        visible,
                        selection,
                        message,
                        disconnected: false,
                    }
                } else {
                    Update::filtered(source, &query, &check, cached)
                };
                return Ok(result.sorted(sort, explorer_order));
            }
            match kind {
                Virtual::Tag => Err(language.with_active(|| {
                    tr("このタグは GPUI 版に登録されていません。タブは保持されます。").into()
                })),
                Virtual::RecycleBin => {
                    recycle_work(language, None, &query, check, sort, explorer_order)
                }
                Virtual::Network | Virtual::Server => {
                    // Browser は shell::network_items を専用プロセスで実行する。
                    // 検索中の別タブとは要求を共用し、応答のないサーバーは期限切れにする。
                    let mut browser = Browser::open(&path, refresh, None);
                    loop {
                        if check.load(Ordering::Relaxed) {
                            return Err(String::new());
                        }
                        // poll は失敗理由を呼び出し側の言語で組み立てる。await 中には
                        // ワーカーを別の処理が使えるよう、言語の切り替えを呼び出し内に限定。
                        if let Some((rows, error)) = language.with_active(|| browser.poll()) {
                            let items = rows
                                .iter()
                                .filter_map(|row| match row {
                                    crate::network::Row::Entry(item) => Some(item.clone()),
                                    crate::network::Row::Heading(_) => None,
                                })
                                .collect();
                            let mut update =
                                Update::new(Source::Network(Arc::new(items)), &query, &check);
                            update.message = error.unwrap_or_default();
                            update.disconnected =
                                kind == Virtual::Network && browser.disconnected();
                            return Ok(update);
                        }
                        executor.timer(Duration::from_millis(90)).await;
                    }
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                if this.special.finish(&token, result) {
                    this.wait_for_reconnect(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn answer_special(&mut self, accepted: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = self.special.prompt.take() else {
            return;
        };
        self.focus_list(window, cx);
        if !accepted
            || self.special.applying
            || !self.special.at(self.tab().id, self.tab().path())
            || self.tab().filter != self.special.filter
            || self.special.pending.is_some()
        {
            return;
        }
        if let Request::Unassign(target) = prompt.command {
            self.unassign_tag(target, &prompt.targets, cx);
            return;
        }
        let Some(Source::Bin(snapshot)) = self.special.source.take() else {
            return;
        };
        let token = self.special.begin();
        let check = token.clone();
        let query = self.special.filter.clone();
        let sort = self.special.sort;
        let explorer_order = self.special.explorer_order;
        self.special.applying = true;
        let language = language::current();
        let work = cx.background_spawn(async move {
            recycle_work(
                language,
                Some((prompt, snapshot)),
                &query,
                check,
                sort,
                explorer_order,
            )
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.special.applying = false;
                this.special.finish(&token, result);
                cx.notify();
            });
        })
        .detach();
    }

    fn visit_special_row(
        &mut self,
        row: usize,
        new_tab: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.current_special() || self.special.prompt.is_some() {
            return;
        }
        if let Some(Source::Network(items)) = &self.special.source
            && let Some(item) = self.special.visible.get(row).and_then(|i| items.get(*i))
            && item.is_device()
        {
            // 機器の Shell 識別子を通常のパスとして起動しない。表示中の機器を再照合する。
            if new_tab || self.special.opening.is_some() {
                return;
            }
            let item = item.clone();
            let stop = Arc::new(AtomicBool::new(false));
            self.special.opening = Some(Pending(stop.clone()));
            self.special.message = tr("ネットワーク機器を開いています…").into();
            let check = stop.clone();
            let start = std::time::Instant::now();
            let job = cx.background_spawn(async move {
                fast_explorer::shell::open_network_device(&item, || {
                    check.load(Ordering::Acquire) || start.elapsed() >= crate::network::TIMEOUT
                })
                .map_err(|e| e.to_string())
            });
            cx.spawn(async move |this, cx| {
                let result = job.await;
                let _ = this.update(cx, |this, cx| {
                    if this
                        .special
                        .opening
                        .as_ref()
                        .is_some_and(|pending| Arc::ptr_eq(&pending.0, &stop))
                    {
                        this.special.opening = None;
                        this.special.message = result.err().map_or_else(String::new, |e| {
                            format!("{} {e}", tr("ネットワーク機器を開けませんでした。"))
                        });
                        cx.notify();
                    }
                });
            })
            .detach();
            cx.notify();
            return;
        }
        let Some(action) = self.special.destination(row) else {
            return;
        };
        match action {
            Action::Visit(path) if new_tab => self.add(path, window, cx),
            action => {
                if new_tab {
                    self.add(PathBuf::new(), window, cx);
                }
                self.go(action, cx);
            }
        }
    }

    pub(super) fn special_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.focus.is_focused(window) || self.ops.modal() {
            return false;
        }
        let Some(kind) = self.tab().history.special() else {
            return false;
        };
        let key = event.keystroke.key.as_str();
        let m = event.keystroke.modifiers;
        let len = self.special.visible.len();
        if self.special.menu.take().is_some() {
            cx.stop_propagation();
            cx.notify();
            return true;
        }
        if let Some(prompt) = &mut self.special.prompt {
            if !event.is_held {
                match key {
                    "tab" | "left" | "right" => prompt.accept = !prompt.accept,
                    "escape" => self.answer_special(false, window, cx),
                    "enter" | "space" => {
                        let accept = prompt.accept;
                        self.answer_special(accept, window, cx);
                    }
                    _ => {}
                }
            }
        } else {
            // 古いタブに残っている選択から別の一覧のコマンドを起動しない。
            if !self.current_special()
                && matches!(
                    key,
                    "a" | "c"
                        | "x"
                        | "enter"
                        | "delete"
                        | "space"
                        | "home"
                        | "end"
                        | "up"
                        | "down"
                        | "pageup"
                        | "pagedown"
                )
                && !m.alt
            {
                cx.stop_propagation();
                return true;
            }
            match key {
                "escape" => self.special.selection = Selection::default(),
                "a" if m.control => self.special.selection.all(len),
                "delete" if kind == Virtual::RecycleBin && !event.is_held => {
                    self.special.ask(Command::PermanentDelete)
                }
                "enter" if !event.is_held => {
                    if kind == Virtual::RecycleBin {
                        self.special.ask(Command::Restore);
                    } else if let Some(row) = self
                        .special
                        .selection
                        .cursor
                        .filter(|row| self.special.selection.rows.contains(row))
                        .or_else(|| self.special.selection.rows.first().copied())
                    {
                        self.visit_special_row(row, m.control, window, cx);
                    }
                }
                "space" if m.control && !m.alt && !m.shift => {
                    let selection = &mut self.special.selection;
                    if !event.is_held
                        && let Some(row) = selection.cursor.filter(|&i| i < len)
                    {
                        selection.select(row, true, false);
                        selection.row_focus = true;
                    }
                }
                "home" | "end" | "up" | "down" | "pageup" | "pagedown" if len > 0 && !m.alt => {
                    let scroll = &self.pages[self.active].scroll;
                    let visible = ((f32::from(scroll.0.borrow().base_handle.bounds().size.height)
                        / HEIGHT)
                        .floor() as usize)
                        .max(1);
                    let selection = &mut self.special.selection;
                    if let Some(row) =
                        super::list_keys::target(key, selection.cursor, len, 1, visible)
                    {
                        if m.control && !m.shift {
                            selection.cursor = Some(row);
                            selection.row_focus = true;
                        } else {
                            selection.select(row, false, m.shift);
                        }
                        scroll.scroll_to_item(row, ScrollStrategy::Nearest);
                    }
                }
                // 仮想フォルダー内の「貼り付け」等を通常のファイル操作に流さない。
                "x" if kind == Virtual::Tag
                    && m.control
                    && !event.is_held
                    && !m.shift
                    && !m.alt =>
                {
                    self.copy_tag_selection(menu::TagClipboard::Cut, cx)
                }
                "delete" if kind == Virtual::Tag && !event.is_held && !m.alt && !m.control => {
                    self.delete_tag_files(m.shift, window, cx)
                }
                "f2" if kind == Virtual::Tag
                    && !m.control
                    && !m.shift
                    && !m.alt
                    && !event.is_held =>
                {
                    self.rename_tag_file(window, cx)
                }
                "v" if kind == Virtual::Tag
                    && m.control
                    && !m.alt
                    && !m.shift
                    && !event.is_held =>
                {
                    self.paste_tag_folder(cx)
                }
                "delete" | "f2" => {}
                "c" if kind == Virtual::Tag && m.control && !m.alt && !event.is_held => self
                    .copy_tag_selection(
                        if m.shift {
                            menu::TagClipboard::Paths
                        } else {
                            menu::TagClipboard::Copy
                        },
                        cx,
                    ),
                "x" | "v" | "c" | "n" if m.control => {}
                _ => return false,
            }
        }
        cx.stop_propagation();
        cx.notify();
        true
    }

    pub(super) fn virtual_item_key(&self, row: usize) -> Option<u64> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let view = &self.special;
        if view.prompt.is_some() || !self.current_special() {
            return None;
        }
        let source = view.source.as_ref()?;
        let &index = view.visible.get(row)?;
        if index >= source.len() {
            return None;
        }
        // ごみ箱には同じ表示名でも別の項目がある。取得した一覧と元の添字も照合する。
        let mut hash = DefaultHasher::new();
        (
            self.tab().id,
            self.tab().path().as_os_str(),
            Arc::as_ptr(&view.visible),
            index,
            source.name(index),
        )
            .hash(&mut hash);
        Some(hash.finish())
    }

    pub(super) fn virtual_item_action(&mut self, row: usize, action: gpui::AccessibleAction) {
        let selection = &mut self.special.selection;
        match action {
            gpui::AccessibleAction::Click => selection.select(row, true, false),
            gpui::AccessibleAction::Focus => {
                selection.cursor = Some(row);
                selection.row_focus = true;
            }
            _ => {}
        }
    }

    fn special_row(
        &self,
        row: usize,
        details: bool,
        p: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let key = if window.is_a11y_active() {
            self.virtual_item_key(row)
        } else {
            None
        };
        let mut line = div()
            .id(("special-item", key.unwrap_or(row as u64)))
            .w_full()
            .h(px(HEIGHT))
            .flex()
            .items_center()
            .border_b_1()
            .border_color(rgb(p.line))
            .px(px(8.))
            .gap(px(8.));
        let Some(source) = &self.special.source else {
            return line;
        };
        let indices = self
            .special
            .prompt
            .as_ref()
            .map_or(self.special.visible.as_slice(), |p| p.targets.as_ref());
        let Some(&i) = indices.get(row) else {
            return line;
        };
        let visible = self.special.visible.clone();
        match source {
            Source::Bin(snapshot) => {
                let Some(item) = snapshot.rows.get(i) else {
                    return line;
                };
                line = line
                    .child(flex_text(
                        item.display_name().to_string_lossy().into_owned(),
                    ))
                    .child(
                        flex_text(item.origin.to_string_lossy().into_owned())
                            .text_color(rgb(p.sub)),
                    )
                    .child(
                        div()
                            .w(px(131.))
                            .truncate()
                            .child(entries::display_time(item.deleted)),
                    )
                    .when(details, |line| {
                        line.child(
                            div()
                                .w(px(80.))
                                .truncate()
                                .child(item.kind().to_string_lossy().into_owned()),
                        )
                        .child(
                            div().w(px(131.)).truncate().child(entries::display_time(
                                item.modified.unwrap_or(item.deleted),
                            )),
                        )
                    })
                    .child(
                        div().w(px(80.)).truncate().text_right().child(
                            item.size
                                .map(|n| format!("{} KB", n.div_ceil(1024)))
                                .unwrap_or_default(),
                        ),
                    );
            }
            Source::Network(items) => {
                let Some(item) = items.get(i) else {
                    return line;
                };
                let (category, icon) = crate::network::network_info(item.category);
                line = line
                    .child(glyph(icon.to_string()).text_color(rgb(p.accent)))
                    .child(flex_text(item.name.clone()))
                    .child(div().text_color(rgb(p.sub)).child(tr(category)));
                if !item.is_device() {
                    line = line.on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(move |this, _, window, cx| {
                            if this.special.matches_view(&visible) {
                                this.visit_special_row(row, true, window, cx);
                            }
                            cx.stop_propagation();
                        }),
                    );
                }
            }
            Source::Tag(paths) => {
                let Some(path) = paths.get(i) else {
                    return line;
                };
                if let Some(editor) = self.rename_input(row) {
                    return line.bg(rgb(p.select)).child(glyph("\u{e8ec}")).child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .on_mouse_down_out(cx.listener(Self::dismiss_rename))
                            .child(editor),
                    );
                }
                let color = navigation::tag_key(self.tab().path())
                    .map_or(p.accent, |key| self.library.borrow().tag_color(key));
                line = line
                    .child(glyph("\u{e8ec}").text_color(rgb(color)))
                    .child(flex_text(path.to_string_lossy().into_owned()))
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(move |this, _, window, cx| {
                            if this.special.matches_view(&visible) {
                                this.visit_special_row(row, true, window, cx);
                            }
                            cx.stop_propagation();
                        }),
                    );
            }
        }
        if self.special.prompt.is_some() {
            return line;
        }
        let selected = self.special.selection.rows.contains(&row);
        if let Some(key) = key {
            line = self.accessible_row(
                line,
                source.name(i).to_string_lossy().into_owned().into(),
                super::accessibility::Row {
                    position: row,
                    key,
                    selected,
                    current: self.special.selection.cursor == Some(row),
                },
                window,
                cx,
            );
        }
        let view = self.special.visible.clone();
        self.with_special_menu(line, Some(row), cx)
            .when(selected, |d| d.bg(rgb(p.select)))
            .when(
                self.special.selection.row_focus && self.special.selection.cursor == Some(row),
                |d| d.child(super::list_keys::focus_outline(p)),
            )
            .when(!selected, |d| d.hover(move |s| s.bg(rgb(p.hover))))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if !this.special.matches_view(&view)
                    || !this.current_special()
                    || row >= this.special.visible.len()
                {
                    return;
                }
                this.focus_list(window, cx);
                let m = event.modifiers();
                this.special.selection.select(row, m.control, m.shift);
                if event.click_count() == 2 && !m.control && !m.shift {
                    this.visit_special_row(row, false, window, cx);
                }
            }))
    }

    fn bin_header(&self, field: Field, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let title = tr(match field {
            Field::Name => "名前",
            Field::Origin => "元の場所",
            Field::Deleted => "削除日時",
            Field::Modified => "更新日時",
            Field::Kind => "種類",
            Field::Size => "サイズ",
        });
        let current = self.special.sort;
        let label = if field == current.field {
            format!("{} {}", title, if current.descending { "↓" } else { "↑" })
        } else {
            title.to_owned()
        };
        let cell = div()
            .id(("recycle-header", field as usize))
            .truncate()
            .when(matches!(field, Field::Name | Field::Origin), |d| {
                d.flex_1().min_w_0()
            })
            .when(matches!(field, Field::Deleted | Field::Modified), |d| {
                d.w(px(131.))
            })
            .when(matches!(field, Field::Kind | Field::Size), |d| d.w(px(80.)))
            .when(field == Field::Size, |d| d.text_right())
            .child(label.clone());
        if self.special.prompt.is_some() {
            return cell;
        }
        let visible = self.special.visible.clone();
        cell.cursor_pointer()
            .role(gpui::Role::Button)
            .aria_label(label)
            .hover(move |d| d.bg(rgb(p.hover)))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                if !this.special.matches_view(&visible) || !this.current_special() {
                    return;
                }
                this.focus_list(window, cx);
                this.special.sort = current.clicked(field);
                this.special.resort = true;
                cx.notify();
            }))
    }

    fn special_actions(&self, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut actions = div()
            .id("special-actions")
            .flex()
            .flex_wrap()
            .gap(px(7.))
            .items_center()
            .flex_none()
            .py(px(6.))
            .px(px(8.));
        if let Some(prompt) = &self.special.prompt {
            let (question, action) = match &prompt.command {
                Request::Bin(Command::Restore) => {
                    ("選択した項目を元の場所に復元しますか？", "復元する")
                }
                Request::Bin(Command::PermanentDelete) => (
                    "選択した項目を完全に削除しますか？ この操作は取り消せません。",
                    "完全に削除する",
                ),
                Request::Unassign(_) => (
                    "選択した項目からこのタグを外しますか？ ファイルは削除されません。",
                    "タグを外す",
                ),
            };
            actions = actions
                .role(gpui::Role::AlertDialog)
                .aria_label(tr(question))
                .child(div().w_full().child(tr(question)))
                .child(fill("対象 {0} 件", prompt.targets.len()));
            for (label, accept) in [("キャンセル", false), (action, true)] {
                let targets = prompt.targets.clone();
                actions =
                    actions.child(
                        button(label, p)
                            .when(accept == prompt.accept, |d| {
                                d.bg(rgb(p.select)).border_color(rgb(p.accent))
                            })
                            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                // 直前のボタンをダブルクリックしても、2回目を確認として扱わない。
                                if event.click_count() == 1
                                    && this.special.prompt.as_ref().is_some_and(|current| {
                                        Arc::ptr_eq(&targets, &current.targets)
                                    })
                                {
                                    this.answer_special(accept, window, cx);
                                }
                            })),
                    );
            }
        } else {
            let ready = !self.special.selection.rows.is_empty();
            for (label, command) in [
                ("復元…", Command::Restore),
                ("完全に削除…", Command::PermanentDelete),
            ] {
                let view = self.special.visible.clone();
                actions = actions.child(button(label, p).when(!ready, |d| d.opacity(0.45)).when(
                    ready,
                    |d| {
                        d.on_click(cx.listener(move |this, _, window, cx| {
                            if !this.special.matches_view(&view) || !this.current_special() {
                                cx.stop_propagation();
                                return;
                            }
                            this.focus_list(window, cx);
                            this.special.ask(command);
                            cx.stop_propagation();
                        }))
                    },
                ));
            }
            let view = self.special.visible.clone();
            actions = actions.child(button("すべて選択", p).on_click(cx.listener(
                move |this, _, window, cx| {
                    if this.special.matches_view(&view) && this.current_special() {
                        this.focus_list(window, cx);
                        this.special.selection.all(this.special.visible.len());
                    }
                },
            )));
        }
        actions
    }

    pub(super) fn special_view(&mut self, p: Palette, cx: &mut Context<Self>) -> Div {
        let mut root = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .bg(rgb(p.surface));
        let Some(kind) = self.tab().history.special() else {
            return root;
        };
        // タグの初回取り込み中は「登録なし」という空の結果を確定しない。
        if kind == Virtual::Tag {
            self.special.pause_network();
            let lib = self.library.borrow();
            if lib.tag_import_pending {
                return root.child(div().p(px(16.)).child(tr("読み込み中…")));
            }
            if let Some(error) = &lib.tag_import_error {
                root = root.child(div().p(px(10.)).child(error.clone()));
            }
        }
        self.ensure_special(kind, cx);
        let bin = kind == Virtual::RecycleBin;
        if bin && self.special.applying {
            return root.child(div().p(px(16.)).child(tr("Windowsで操作中…")));
        }
        if self.special.pending.is_some() {
            return root.child(div().p(px(16.)).child(tr("読み込み中…")));
        }
        if !self.special.message.is_empty() {
            root = root.child(
                div()
                    .px(px(10.))
                    .py(px(6.))
                    .child(self.special.message.clone()),
            );
        }
        if self.special.source.is_none() {
            return root;
        }
        let details = bin
            && f32::from(
                self.pages[self.active]
                    .scroll
                    .0
                    .borrow()
                    .base_handle
                    .bounds()
                    .size
                    .width,
            ) >= 800.;
        if bin || self.special.prompt.is_some() {
            root = root.child(self.special_actions(p, cx));
        }
        if bin {
            root = root.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(HEIGHT))
                    .px(px(8.))
                    .gap(px(8.))
                    .bg(rgb(p.bar))
                    .when(self.special.prompt.is_none(), |d| d.pr(px(18.)))
                    .child(self.bin_header(Field::Name, p, cx))
                    .child(self.bin_header(Field::Origin, p, cx))
                    .child(self.bin_header(Field::Deleted, p, cx))
                    .when(details, |d| {
                        d.child(self.bin_header(Field::Kind, p, cx))
                            .child(self.bin_header(Field::Modified, p, cx))
                    })
                    .child(self.bin_header(Field::Size, p, cx)),
            );
        }
        let confirm = self.special.prompt.as_ref();
        let len = confirm.map_or(self.special.visible.len(), |x| x.targets.len());
        if len == 0 {
            let empty = if !self.tab().filter.is_empty() {
                "一致する項目はありません"
            } else if matches!(&self.special.source, Some(Source::Bin(data)) if data.skipped > 0) {
                "一部の項目を読み取れなかったため、結果を確認できない場合があります。"
            } else if bin {
                "ごみ箱は空です"
            } else if kind == Virtual::Tag {
                "このタグに登録された項目はありません。"
            } else {
                "利用できるネットワーク項目がありません。"
            };
            let body = div()
                .id("virtual-list")
                .p(px(16.))
                .text_color(rgb(p.sub))
                .child(tr(empty));
            return root.child(self.accessible_list(body, 0));
        }
        // 確認時は対象だけを表示し、元一覧のスクロール位置は動かさない。
        let id = if confirm.is_some() {
            "recycle-targets"
        } else {
            "special-list"
        };
        let mut list = uniform_list(
            (id, self.tab().id),
            len,
            cx.processor(move |this, range: std::ops::Range<usize>, window, cx| {
                range
                    .map(|row| this.special_row(row, details, p, window, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .size_full();
        let mut body = div().relative().flex_1().min_h_0().overflow_hidden();
        if confirm.is_none() {
            list = list.track_scroll(&self.pages[self.active].scroll);
            body = body.pr(px(10.)).child(list).child(self.scrollbar(p, cx));
            let body = self.with_special_menu(body.id("virtual-list"), None, cx);
            root.child(self.accessible_list(body, len))
                .children(self.special_menu(p, cx))
        } else {
            // 削除・復元の確認中は対象の表示専用。選択や起動の要求を渡さない。
            root.child(body.child(list))
        }
    }
}

fn flex_text(text: impl Into<gpui::SharedString>) -> Div {
    div().flex_1().min_w_0().truncate().child(text.into())
}

fn button(label: &'static str, p: Palette) -> Stateful<Div> {
    div()
        .id(label)
        .role(gpui::Role::Button)
        .aria_label(tr(label))
        .rounded(px(5.))
        .px(px(10.))
        .py(px(5.))
        .bg(rgb(p.bar))
        .cursor_pointer()
        .border_1()
        .border_color(rgb(p.line))
        .hover(move |s| s.bg(rgb(p.hover)))
        .child(tr(label))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fast_explorer::navigation::{BIN, NETWORK};

    #[test]
    fn recycle_headers_preserve_exact_targets_and_anchor_after_filtering() {
        let mut snapshot = Snapshot::default();
        for (name, deleted) in [
            ("資料10.txt", 4),
            ("資料2.txt", 3),
            ("別名.txt", 2),
            ("資料2.txt", 3),
        ] {
            let mut row = recycle::Row::default();
            row.name = name.into();
            row.deleted = deleted;
            snapshot.rows.push(row);
        }
        let source = Source::Bin(Arc::new(snapshot));
        let sort = Sort::default().clicked(Field::Name);
        let mut result = Update::new(source.clone(), "資料", &AtomicBool::new(false));
        assert_eq!(result.visible.as_slice(), &[0, 1, 3]);
        result.selection.select(0, false, false);
        result.selection.select(2, true, false);
        let old = result.visible.clone();
        let result = result.sorted(sort, false);
        assert_eq!(result.visible.as_slice(), &[1, 3, 0]);
        assert_eq!(result.selection.cursor, Some(1));
        assert_eq!(result.selection.anchor, Some(1));
        let mut special = Special {
            source: Some(source),
            visible: result.visible,
            selection: result.selection,
            ..Default::default()
        };
        assert!(!special.matches_view(&old));
        assert!(special.matches_view(&special.visible));
        special.ask(Command::Restore);
        let prompt = special.prompt.as_ref().unwrap();
        assert!(!prompt.accept);
        assert_eq!(prompt.targets.as_ref(), &[3, 0]);
        assert!(!special.matches_view(&special.visible));
        special.prompt = None;
        special.selection.select(0, false, true);
        special.ask(Command::PermanentDelete);
        let prompt = special.prompt.as_ref().unwrap();
        assert!(!prompt.accept);
        assert_eq!(prompt.targets.as_ref(), &[1, 3]);
    }

    #[test]
    fn sorting_an_unfiltered_bin_uses_explorer_group_order_and_never_reuses_target_ids() {
        let mut snapshot = Snapshot::default();
        for (directory, deleted) in [(false, 2), (true, 5), (false, 4)] {
            let mut row = recycle::Row::default();
            row.name = "同名".into();
            row.directory = directory;
            row.deleted = deleted;
            snapshot.rows.push(row);
        }
        let source = Source::Bin(Arc::new(snapshot));
        let mut result =
            Update::new(source, "", &AtomicBool::new(false)).sorted(Sort::default(), false);
        assert_eq!(result.visible.as_slice(), &[1, 2, 0]);
        result.selection.select(0, false, false);
        let result = result.sorted(Sort::default(), true);
        assert_eq!(result.visible.as_slice(), &[2, 0, 1]);
        assert_eq!(result.selection.targets(&result.visible), Some(vec![1]));
        let mut special = Special {
            source: Some(result.source),
            visible: result.visible,
            selection: result.selection,
            ..Default::default()
        };
        special.ask(Command::Restore);
        let old = special.prompt.take().unwrap().targets;
        special.ask(Command::PermanentDelete);
        assert!(!Arc::ptr_eq(
            &old,
            &special.prompt.as_ref().unwrap().targets
        ));
    }

    #[test]
    fn filtered_selection_maps_to_snapshot_indices_and_rejects_stale_rows() {
        let mut selection = Selection::default();
        let visible = [3, 7, 14, 21, 26];
        assert!(selection.targets(&visible).is_none());
        selection.select(1, false, false);
        selection.select(3, false, true);
        selection.select(2, true, false);
        assert_eq!(selection.targets(&visible), Some(vec![7, 21]));
        assert!(selection.targets(&visible[..3]).is_none());
        selection.all(visible.len());
        assert_eq!(selection.targets(&visible), Some(visible.to_vec()));
    }

    #[test]
    fn recycle_status_and_empty_locations_follow_the_ui_language() {
        let view = Special {
            source: Some(Source::Bin(Arc::new(Snapshot {
                skipped: 3,
                ..Default::default()
            }))),
            ..Default::default()
        };
        for lang in Language::all().skip(1) {
            lang.with_active(|| {
                for key in [
                    "このフォルダーは空です",
                    "ごみ箱は空です",
                    "このタグに登録された項目はありません。",
                    "このタグは GPUI 版に登録されていません。タブは保持されます。",
                    "ごみ箱を再取得できません。F5 で更新してください。",
                    "再取得後も残っている項目 {0} 件",
                    "利用できるネットワーク項目がありません。",
                ] {
                    assert_ne!(tr(key), key);
                }
                assert!(
                    view.status()
                        .contains(&fill("詳細を取得できなかった{0}件を除外しました。", 3))
                );
                assert!(fill("再取得後も残っている項目 {0} 件", 7).contains('7'));
            });
        }
    }

    #[test]
    fn stale_recycle_selection_reports_in_requested_language_before_shell_access() {
        // 空のスナップショットに存在しない行を指定し、Shell には渡さない。
        let lang = Language::parse("en-US");
        let stale = Prompt {
            command: Request::Bin(Command::Restore),
            targets: Arc::from([0]),
            accept: false,
        };
        let result = recycle_work(
            lang,
            Some((stale, Arc::default())),
            "",
            Arc::default(),
            Sort::default(),
            false,
        );
        assert_eq!(
            result.err().as_deref(),
            Some(lang.with_active(|| tr("選択内容を確認してください")))
        );
    }

    #[test]
    fn new_request_cancels_previous_search_and_ignores_its_late_result() {
        let mut view = Special::default();
        let old = view.begin();
        let current = view.begin();
        assert!(old.load(Ordering::Relaxed));
        view.finish(&old, Err("古い検索".into()));
        assert!(view.message.is_empty() && view.pending.is_some());
        view.finish(&current, Err("現在の検索".into()));
        assert_eq!(view.message, "現在の検索");
        assert!(view.pending.is_none());
    }

    #[test]
    fn same_folder_in_different_tabs_cannot_reuse_a_confirmation() {
        let mut view = Special {
            location: Some((1, BIN.into())),
            prompt: Some(Prompt {
                command: Request::Bin(Command::PermanentDelete),
                targets: Arc::from([0]),
                accept: false,
            }),
            ..Special::default()
        };
        assert!(view.at(1, Path::new(BIN)));
        assert!(!view.at(2, Path::new(BIN)));
        assert!(!view.at(1, Path::new(NETWORK)));
        view.reset();
        assert!(view.prompt.is_none());
        view.source = Some(Source::Bin(Arc::default()));
        view.ask(Command::PermanentDelete);
        assert!(view.prompt.is_none());
    }

    #[test]
    fn network_filter_opens_only_the_visible_share() {
        // UNC 共有のルートは file_name() を持たず、Shell は表示名を独立して返す。
        let source = Source::Network(Arc::new(
            ["shared", "写真"]
                .into_iter()
                .map(|name| NetworkItem {
                    name: name.into(),
                    path: PathBuf::from(format!(r"\\example\{name}")),
                    category: fast_explorer::shell::NetworkCategory::Share,
                })
                .collect(),
        ));
        let view = Special {
            visible: source.filter("*写真", &AtomicBool::new(false)),
            source: Some(source),
            ..Special::default()
        };
        assert!(
            matches!(view.destination(0), Some(Action::Visit(path)) if path == Path::new(r"\\example\写真"))
        );
        assert!(view.destination(1).is_none());
    }

    #[test]
    fn device_filter_uses_display_name_and_never_visits_a_shell_id_as_a_folder() {
        let source = Source::Network(Arc::new(vec![NetworkItem {
            name: "共有プリンター".into(),
            path: PathBuf::new(),
            category: fast_explorer::shell::NetworkCategory::Printer,
        }]));
        let view = Special {
            visible: source.filter("*プリンター", &AtomicBool::new(false)),
            source: Some(source),
            ..Special::default()
        };
        assert_eq!(view.visible.len(), 1);
        assert!(view.destination(0).is_none());
    }

    #[test]
    fn tag_filter_reveals_the_member_and_invalidates_the_snapshot_on_edit() {
        let mut paths = Arc::new(vec![
            PathBuf::from(r"C:\資料\a.txt"),
            PathBuf::from(r"D:\検査\品質.txt"),
        ]);
        let source = Source::Tag(paths.clone());
        let view = Special {
            location: Some((1, "tag:分類/品質".into())),
            visible: source.filter("*品質.txt", &AtomicBool::new(false)),
            source: Some(source),
            ..Special::default()
        };
        assert!(matches!(view.destination(0),Some(Action::Reveal(path)) if path == paths[1]));
        assert!(view.destination(1).is_none());
        assert!(!view.at(1, Path::new(r"tag:分類\品質")));
        assert!(view.same_members(Some(&paths)));
        Arc::make_mut(&mut paths).clear();
        assert!(!view.same_members(Some(&paths)));
        assert!(!view.same_members(None));
    }
}
