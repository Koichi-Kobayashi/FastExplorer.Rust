//! 一覧の選択をコマンド実行時に確定し、Shell と履歴の処理はワーカーで行う。
mod paste_wait;
mod properties;
mod sort_file;
mod transfer;
use super::{
    Explorer,
    input::{InputEvent, TextInput},
    model::{Action, Tab},
    view::Palette,
};
use crate::journal::{self, Group, History, ParentCache, Step, Version, permanent};
use crate::language::{fill, tr};
use fast_explorer::{
    entries::Entry,
    shell::{self, NewItem, Operation},
};
use gpui::{
    Context, Div, Entity, Focusable, KeyDownEvent, ScrollStrategy, Window, div, prelude::*, px,
    rgb, rgba,
};
use std::{
    collections::HashSet,
    ffi::OsString,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use transfer::Paste;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Command {
    Copy,
    Cut,
    Paste,
    CopyPath,
    Rename,
    SortFile,
    NewFile,
    NewFolder,
    Properties,
    Recycle,
    DeletePermanently,
    Undo,
    Redo,
}

struct Rename {
    tag: Option<Box<super::special::TagSelection>>,
    id: u64,
    row: usize,
    path: PathBuf,
    hint: journal::rename::Hint,
}

// 一覧の実体と表示順を共有し、同じパス・同じ行番号でも再列挙後なら区別する。
#[cfg_attr(test, derive(Clone))]
struct Selection {
    tab: u64,
    folder: PathBuf,
    entries: Arc<Vec<Entry>>,
    visible: Arc<Vec<usize>>,
    indices: Vec<usize>,
}

impl Selection {
    fn capture(tab: &Tab) -> Self {
        let (entries, indices) = tab.selection_snapshot();
        Self {
            tab: tab.id,
            folder: tab.path().to_owned(),
            entries,
            visible: tab.visible_snapshot().1,
            indices,
        }
    }

    fn unchanged(&self, current: &Self) -> bool {
        self.tab == current.tab
            && self.folder == current.folder
            && Arc::ptr_eq(&self.entries, &current.entries)
            && Arc::ptr_eq(&self.visible, &current.visible)
            && !self.indices.is_empty()
            && self.indices == current.indices
    }
}

const SELECTION_CHANGED: &str = "一覧または選択が変わったため削除を中止しました";

enum DeleteSelection {
    Folder(Selection),
    Tagged(Box<super::special::TagSelection>),
}

impl DeleteSelection {
    fn describe(&self, mut text: String) -> String {
        if let Self::Tagged(selected) = self {
            // 同名でも親が異なるので、仮想一覧からの削除はフルパスを示す。
            // 大量選択でも描画ごとに全パスを文字列化しない。総数は確認文に表示する。
            for path in selected.paths().take(20) {
                text.push('\n');
                text.push_str(&path.to_string_lossy());
            }
            if selected.paths().nth(20).is_some() {
                text.push_str("\n…");
            }
        }
        text
    }
}

// 確認と実行には同じ対象を使う。現在の選択は照合にのみ使用する。
enum Question {
    Properties(Box<properties::Dialog>),
    Sort(Box<sort_file::Dialog>),
    Recycle(journal::RecyclePlan, DeleteSelection),
    Permanent(DeleteSelection, permanent::Plan),
    Transfer(Box<Paste>),
}

enum After {
    Item(PathBuf, bool),
    // Shell の採番後の名前をそのまま渡す。全項目に親パスを複製しない。
    Transferred(PathBuf, HashSet<OsString>),
}

enum Effect {
    Notice(String),
    RetryRename {
        plan: Box<journal::rename::Pending>,
        attempted: String,
        note: String,
        tag: Option<Box<super::special::TagSelection>>,
    },
    Ask(Question),
    Changed {
        folders: HashSet<PathBuf>,
        record: Group,
        // 置換や結合後の親など、通常の移動履歴に残らない項目もタグを追随させる。
        extra_moves: Vec<(PathBuf, PathBuf)>,
        note: String,
        select: Option<After>,
    },
    Replayed(bool, journal::Report),
}

type Result = std::result::Result<Effect, String>;

pub(super) struct Operations {
    editor: Entity<TextInput>,
    rename: Option<Rename>,
    pub(super) history: History,
    question: Option<Question>,
    confirm: bool,
    busy: bool,
    transfer: Option<Arc<shell::TransferProgress>>,
    pub(super) paste_wait: paste_wait::Wait,
    status: Option<String>,
    sequence: u64,
    select: Option<(u64, PathBuf, bool)>,
    last_space: Option<sort_file::Press>,
    sort_scroll: gpui::ScrollHandle,
}

impl Operations {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Explorer>) -> Self {
        let editor = cx.new(|cx| TextInput::named("名前の変更", cx));
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.ops.paste_wait.clear();
            }
            // IME の候補ウィンドウに一時的に移った場合は、編集中の内容を維持する。
            if !window.is_window_active() && !this.ops.editor.read(cx).composing() {
                this.cancel_rename(window, cx);
            }
        })
        .detach();
        cx.on_blur(&editor.read(cx).focus_handle(cx), window, |this, _, cx| {
            if this.ops.rename.take().is_some() {
                this.ops.status = None;
                cx.notify();
            }
        })
        .detach();
        cx.subscribe_in(&editor, window, |this, field, event, window, cx| {
            match event {
                InputEvent::Changed => return,
                InputEvent::Cancel => {
                    this.ops.rename = None;
                    this.ops.status = None;
                }
                InputEvent::Submit => {
                    let name = field.read(cx).text().to_owned();
                    if let Err(error) = shell::validate_name(&name) {
                        this.ops.status = Some(error.to_string());
                        cx.notify();
                        return;
                    }
                    if let Some(edit) = this.ops.rename.take()
                        && edit.path.file_name() != Some(name.as_ref())
                        && this.edit_current(&edit)
                    {
                        this.run_operation(
                            move || rename(edit.path, name, edit.hint, edit.tag),
                            cx,
                        );
                    }
                }
            }
            this.focus_list(window, cx);
        })
        .detach();
        Self {
            editor,
            rename: None,
            history: History::default(),
            question: None,
            confirm: false,
            busy: false,
            transfer: None,
            paste_wait: Default::default(),
            status: None,
            sequence: 0,
            select: None,
            last_space: None,
            sort_scroll: gpui::ScrollHandle::new(),
        }
    }

    pub(super) fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    pub(super) fn transfer_progress(&self) -> Option<&Arc<shell::TransferProgress>> {
        self.transfer.as_ref()
    }

    pub(super) fn modal(&self) -> bool {
        self.question.is_some()
    }

    pub(super) fn blocks_refresh(&self) -> bool {
        self.modal() || self.busy || self.rename.is_some()
    }
}

impl Explorer {
    /// コマンドで名前を明示した時は自動採番せず、既存の項目があれば失敗する。
    pub(super) fn create_named(&mut self, name: String, folder: bool, cx: &mut Context<Self>) {
        let parent = self.tab().path().to_owned();
        self.run_operation(
            move || {
                shell::validate_name(&name).map_err(|e| e.to_string())?;
                let path = parent.join(&name);
                let kind = if folder {
                    NewItem::Folder
                } else {
                    NewItem::TextFile
                };
                let file = kind.create_exact(&path).map_err(|e| e.to_string())?;
                Ok(Effect::Changed {
                    folders: HashSet::from([parent]),
                    record: Step::created(&path, file),
                    extra_moves: Vec::new(),
                    note: format!("「{name}」を作成しました"),
                    select: Some(After::Item(path, false)),
                })
            },
            cx,
        );
    }

    /// /ren も F2 の編集欄で対象と新しい名前を確認してから確定する。
    pub(super) fn suggest_rename(
        &mut self,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.operation(Command::Rename, window, cx);
        if self.ops.rename.is_some() {
            self.ops
                .editor
                .update(cx, |field, cx| field.set_text(name, cx));
        }
    }

    /// ドロップではクリップボードに触れず、競合がない場合も確認してから実行する。
    pub(super) fn confirm_drop(
        &mut self,
        paths: Vec<PathBuf>,
        folder: PathBuf,
        moving: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.ops.blocks_refresh() || self.packing.modal() || paths.is_empty() {
            return;
        }
        self.focus_list(window, cx);
        self.run_transfer(
            Arc::default(),
            move |progress| {
                Paste::prepare_with_progress(
                    paths,
                    folder,
                    moving,
                    transfer::Origin::Drop,
                    progress,
                )
            },
            cx,
        );
    }

    pub(super) fn confirm_external(
        &mut self,
        paths: Vec<PathBuf>,
        folder: PathBuf,
        sources: Option<Arc<Vec<journal::TransferSource>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(sources) = sources {
            if self.ops.blocks_refresh() || self.packing.modal() || paths.is_empty() {
                return;
            }
            self.focus_list(window, cx);
            self.run_transfer(
                Arc::default(),
                move |progress| Paste::prepare_external_move(paths, folder, &sources, progress),
                cx,
            );
        } else {
            self.confirm_drop(paths, folder, false, window, cx);
        }
    }

    pub(super) fn selected_paths(&self) -> Vec<PathBuf> {
        let tab = self.tab();
        let (entries, indices) = tab.selection_snapshot();
        indices
            .into_iter()
            .map(|i| tab.path().join(&entries[i].name))
            .collect()
    }

    pub(super) fn can_operate(&self, command: Command) -> bool {
        use Command::*;
        if self.ops.blocks_refresh() || self.packing.modal() {
            return false;
        }
        let tab = self.tab();
        match command {
            Undo | Redo => self.ops.history.can_replay(command == Redo),
            _ if tab.loading || tab.history.is_home() || !tab.path().is_absolute() => false,
            Paste | NewFolder | NewFile | Properties => true,
            SortFile => tab.selection_count() == 1,
            _ => tab.selection_count() > 0,
        }
    }

    pub(super) fn operation(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use Command::*;
        if !self.can_operate(command) {
            return;
        }
        self.focus_list(window, cx);
        let folder = self.tab().path().to_owned();
        match command {
            Rename => self.start_rename(window, cx),
            SortFile => self.open_sort_file(cx),
            // 複数選択時は従来どおり Windows のプロパティに任せる。
            Properties if self.tab().selection_count() < 2 => self.open_properties(cx),
            Properties => self.windows_properties(None, window, cx),
            Undo | Redo => {
                let redo = command == Redo;
                if let Some(job) = self.ops.history.job(redo) {
                    self.run_operation(move || Ok(Effect::Replayed(redo, job())), cx);
                }
            }
            NewFile | NewFolder => self.run_operation(
                move || {
                    let kind = if command == NewFolder {
                        NewItem::Folder
                    } else {
                        NewItem::TextFile
                    };
                    let (name, file) = kind.create_open(&folder).map_err(|e| e.to_string())?;
                    let path = folder.join(&name);
                    Ok(Effect::Changed {
                        folders: HashSet::from([folder]),
                        record: Step::created(&path, file),
                        extra_moves: Vec::new(),
                        note: format!("「{}」を作成しました", name.to_string_lossy()),
                        select: Some(After::Item(path, true)),
                    })
                },
                cx,
            ),
            Paste => self.paste(folder, None, cx),
            _ => {
                let selected = Selection::capture(self.tab());
                self.run_operation(
                    move || {
                        let rows = selected.indices.iter().map(|&i| &selected.entries[i]);
                        if command == DeletePermanently {
                            let plan = permanent::Plan::capture(&folder, rows)
                                .ok_or("完全削除の対象を確認できませんでした")?;
                            return Ok(Effect::Ask(Question::Permanent(
                                DeleteSelection::Folder(selected),
                                plan,
                            )));
                        }
                        let paths: Vec<_> = rows.map(|e| folder.join(&e.name)).collect();
                        let count = paths.len();
                        let verb = match command {
                            Recycle => {
                                // 確認前の対象と親の ID を保存し、Shell への送出直前にも照合する。
                                let plan = journal::prepare_recycle(paths, || false)?;
                                if !plan.matches_rows(
                                    selected.indices.iter().map(|&i| &selected.entries[i]),
                                ) {
                                    return Err(SELECTION_CHANGED.into());
                                }
                                return Ok(Effect::Ask(Question::Recycle(
                                    plan,
                                    DeleteSelection::Folder(selected),
                                )));
                            }
                            Copy | Cut => {
                                Operation::Clipboard(paths, command == Cut).run()?;
                                if command == Cut {
                                    "を切り取りました"
                                } else {
                                    "をコピーしました"
                                }
                            }
                            CopyPath => {
                                shell::menu::Command::CopyPaths
                                    .run(&paths)
                                    .map_err(|e| e.to_string())?;
                                "のパスをコピーしました"
                            }
                            _ => return Err("この項目には使用できません".into()),
                        };
                        Ok(Effect::Notice(format!("{count} 件{verb}")))
                    },
                    cx,
                );
            }
        }
    }

    pub(super) fn paste_tag_folder(&mut self, cx: &mut Context<Self>) {
        if self.ops.blocks_refresh() || self.dialog_open() {
            return;
        }
        let Some(selected) = self.tag_selection() else {
            return;
        };
        let Some((folder, _)) = selected.paste_target() else {
            self.ops.status = Some(tr("選択内容を確認してください").into());
            cx.notify();
            return;
        };
        let folder = folder.clone();
        let sequence = paste_wait::clipboard_sequence();
        self.run_transfer(
            Arc::default(),
            move |progress| {
                Paste::read_for(folder, progress, Some(sequence), Some(Box::new(selected)))
            },
            cx,
        );
    }

    pub(super) fn delete_tag_files(
        &mut self,
        permanent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.ops.blocks_refresh() || self.dialog_open() || self.special.applying() {
            return;
        }
        let Some(selected) = self.tag_selection() else {
            return;
        };
        self.focus_list(window, cx);
        self.run_operation(
            move || {
                let plan = selected.deletion()?;
                let source = DeleteSelection::Tagged(Box::new(selected));
                Ok(Effect::Ask(if permanent {
                    Question::Permanent(source, permanent::Plan::tagged(Arc::new(plan)))
                } else {
                    Question::Recycle(plan, source)
                }))
            },
            cx,
        );
    }

    fn start_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.tab();
        let Some(row) = tab.selected_row() else {
            return;
        };
        let Some(entry) = tab.entry(row) else { return };
        // 置換文字を含んだ別のファイル名を保存しない。
        let Some(name) = entry.name.to_str() else {
            self.ops.status = Some("この名前はテキストとして編集できません".into());
            return;
        };
        let edit = Rename {
            tag: None,
            id: tab.id,
            row,
            path: tab.path().join(&entry.name),
            hint: entry.into(),
        };
        let line = tab.line(row);
        let multiple = tab.selection_count() > 1;
        self.ops.editor.update(cx, |input, cx| {
            input.set_text(name.into(), cx);
            input.select_name(entry.directory, cx);
            window.focus(&input.focus_handle(cx), cx);
        });
        // 複数選択時も編集対象は選択中の現在行（なければ先頭の選択行）だけ。
        if multiple {
            self.pages[self.active].tab.select(row, false, false);
        }
        self.ops.rename = Some(edit);
        self.ops.status = None;
        self.pages[self.active]
            .scroll
            .scroll_to_item(line / self.columns.items_per_row(), ScrollStrategy::Nearest);
        cx.notify();
    }

    fn edit_current(&self, edit: &Rename) -> bool {
        edit.id == self.tab().id
            && match &edit.tag {
                Some(tag) => tag.current(self),
                None => {
                    edit.path.parent() == Some(self.tab().path())
                        && self.tab().entry(edit.row).is_some_and(|entry| {
                            edit.path.file_name() == Some(entry.name.as_os_str())
                        })
                }
            }
    }

    pub(super) fn rename_input(&self, row: usize) -> Option<Entity<TextInput>> {
        let edit = self.ops.rename.as_ref()?;
        (edit.row == row && self.edit_current(edit)).then(|| self.ops.editor.clone())
    }

    pub(super) fn rename_tag_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ops.blocks_refresh() || self.dialog_open() {
            return;
        }
        let Some(selected) = self.tag_selection() else {
            return;
        };
        let Some((row, path, entry, hint)) = selected.rename_info() else {
            self.ops.status = Some(tr("選択内容を確認してください").into());
            cx.notify();
            return;
        };
        let Some(name) = entry.name.to_str() else {
            return;
        };
        self.ops.rename = Some(Rename {
            tag: Some(Box::new(selected)),
            id: self.tab().id,
            row,
            path,
            hint,
        });
        self.ops.editor.update(cx, |input, cx| {
            input.set_text(name.into(), cx);
            input.select_name(entry.directory, cx);
            window.focus(&input.focus_handle(cx), cx);
        });
        self.ops.status = None;
        self.pages[self.active]
            .scroll
            .scroll_to_item(row, ScrollStrategy::Nearest);
        cx.notify();
    }

    // キャプチャ時に編集中の状態だけを解除する。押された列・タブ等のイベントはそのまま通す。
    pub(super) fn dismiss_rename(
        &mut self,
        _: &gpui::MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cancel_rename(window, cx);
    }

    fn cancel_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ops.rename.take().is_some() {
            self.ops.status = None;
            self.focus_list(window, cx);
        }
    }

    // Shell の通知は高頻度なので、転送中のペインだけが最新の値を定期的に確認する。
    // 確認画面を挟んで同じ転送を再開しても、前の監視は引き継がない。
    fn run_transfer(
        &mut self,
        progress: Arc<shell::TransferProgress>,
        job: impl FnOnce(Arc<shell::TransferProgress>) -> Result + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.ops.transfer = Some(progress.clone());
        let mut previous = progress.stage();
        self.run_operation(move || job(progress), cx);
        let sequence = self.ops.sequence;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let watching = this.update(cx, |this, cx| {
                    let Some(active) = this.ops.transfer_progress() else {
                        return false;
                    };
                    if sequence != this.ops.sequence || active.cancelled() {
                        return false;
                    }
                    let stage = active.stage();
                    if stage != previous {
                        previous = stage;
                        cx.notify();
                    }
                    true
                });
                if !matches!(watching, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    fn run_operation(
        &mut self,
        job: impl FnOnce() -> Result + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let id = self.tab().id;
        let folder = self.tab().path().to_owned();
        self.ops.paste_wait.clear();
        // Shell が一時的にフォーカスを移すこともある。実際の選択と一覧の世代を比べる。
        let before = super::model::watch::Version::capture(self.tab());
        let transferring = self.ops.transfer.is_some();
        self.ops.busy = true;
        self.ops.sequence = self.ops.sequence.wrapping_add(1);
        self.ops.status = Some(tr("処理中…").into());
        cx.notify();
        // ワーカーは複数の操作に再利用される。開始元の表示言語を処理中だけ引き継ぐ。
        let language = crate::language::current();
        let task = cx.background_spawn(async move { language.with_active(job) });
        cx.spawn(async move |this, cx| {
            let outcome = task.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.ops.busy = false;
                this.ops.status = None;
                let cancelled = this.ops.transfer.take().is_some_and(|p| p.cancelled());
                match outcome {
                    // 準備完了と中止が行き違った場合、確認画面を開かない。
                    // 既に変更があれば下の Changed で必ず履歴とタグを反映する。
                    Ok(Effect::Ask(_)) if cancelled => {
                        this.ops.status = Some(tr("転送をキャンセルしました").into());
                    }
                    Err(note) | Ok(Effect::Notice(note)) => this.ops.status = Some(note),
                    Ok(Effect::RetryRename {
                        plan,
                        attempted,
                        note,
                        tag,
                    }) => {
                        // 確定を待つ間に別の行や入力欄へ移った場合は、フォーカスを奪わない。
                        if this.tab().id == id
                            && this.tab().path() == folder
                            && before.matches(this.tab())
                            && this.focus.is_focused(window)
                            && window.is_window_active()
                            && !this.dialog_open()
                            && this.ops.rename.is_none()
                        {
                            // 仮想一覧の選択は通常タブの選択とは独立。元の行が残る場合だけ戻す。
                            if let Some(tag) = tag {
                                if tag.current(this) {
                                    this.rename_tag_file(window, cx);
                                }
                            } else if this.can_operate(Command::Rename) {
                                this.start_rename(window, cx);
                            }
                            if let Some(edit) = &mut this.ops.rename {
                                edit.hint.retry = Some(plan);
                                this.ops
                                    .editor
                                    .update(cx, |field, cx| field.set_text(attempted, cx));
                            }
                        }
                        this.ops.status = Some(note);
                    }
                    Ok(Effect::Ask(question)) => {
                        // ネットワーク上での事前確認中に移動した場合、別の一覧で確認を出さない。
                        if !question.matches_selection(this) {
                            this.ops.status = Some(question.selection_error().into());
                        } else if this.tab().id == id && this.tab().path() == folder {
                            this.ops.question = Some(question);
                            this.ops.confirm = false;
                        } else {
                            this.ops.status =
                                Some(tr("表示先が変わったため操作を中止しました").into());
                        }
                    }
                    Ok(Effect::Changed {
                        folders,
                        record,
                        extra_moves,
                        note,
                        select,
                    }) => {
                        let changed_tags = {
                            let mut library = this.library.borrow_mut();
                            library.follow_transfer(&record, true, &extra_moves)
                        };
                        if changed_tags {
                            this.sync_appearance(cx);
                        }
                        if !record.is_empty() {
                            this.ops.history.record(record);
                        } else if !note.is_empty() {
                            this.ops.history.invalidate_redo();
                        }
                        this.ops.status = (!note.is_empty()).then_some(note);
                        this.ops.select = None;
                        match select {
                            Some(After::Transferred(destination, names)) => {
                                let target = (this.tab().id == id
                                    && this.tab().path() == destination
                                    && transferring
                                    && before.matches(this.tab())
                                    && !names.is_empty())
                                .then_some((id, names));
                                this.refresh_transfer(&folders, target, cx);
                            }
                            other => {
                                if let Some(After::Item(path, rename)) = other
                                    && fast_explorer::navigation::tag_key(&folder).is_none()
                                {
                                    this.ops.select = Some((id, path, rename));
                                }
                                if this.tab().history.special()
                                    == Some(fast_explorer::navigation::Virtual::Tag)
                                {
                                    this.refresh_replayed(folders, cx);
                                } else {
                                    this.reload_folders(&folders, cx);
                                }
                            }
                        }
                    }
                    Ok(Effect::Replayed(redo, report)) => {
                        // 部分成功では完了した項目だけが対象。別ファイルに差し替わった項目には触れない。
                        if this
                            .library
                            .borrow_mut()
                            .follow_tag_moves(&report.done, redo)
                        {
                            this.sync_appearance(cx);
                        }
                        this.ops.history.finish(redo, &report);
                        this.ops.status = Some(report.note());
                        this.refresh_replayed(report.affected.keys().cloned().collect(), cx);
                    }
                }
                // 処理通知が常時選択件数を隠さないようにする。新しい処理の表示は消さない。
                if this.ops.status.is_some() {
                    let sequence = this.ops.sequence;
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(Duration::from_secs(6)).await;
                        let _ = this.update(cx, |this, cx| {
                            if this.ops.sequence == sequence && this.ops.rename.is_none() {
                                this.ops.status = None;
                                cx.notify();
                            }
                        });
                    })
                    .detach();
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn refresh_transfer(
        &mut self,
        folders: &HashSet<PathBuf>,
        mut target: Option<(u64, HashSet<OsString>)>,
        cx: &mut Context<Self>,
    ) {
        if self.tab().history.special() == Some(fast_explorer::navigation::Virtual::Tag)
            && !folders.is_empty()
        {
            self.special.reset();
        }
        for page in &mut self.pages {
            if !folders.contains(page.tab.path()) {
                continue;
            }
            let names = target
                .take_if(|(id, _)| page.tab.id == *id)
                .map(|(_, names)| names);
            if let Some(run) = page.tab.transfer_refresh(
                names,
                self.general.explorer_order,
                &self.library.borrow(),
            ) {
                Self::receive(cx.background_spawn(async move { run() }), cx);
            }
        }
    }

    pub(super) fn reload_folders(&mut self, folders: &HashSet<PathBuf>, cx: &mut Context<Self>) {
        for page in &mut self.pages {
            if folders.contains(page.tab.path())
                && let Some(job) = page.tab.request(Action::Refresh)
            {
                let job = job
                    .with_folder_order(self.general.explorer_order)
                    .with_tags(&self.library.borrow());
                Self::receive(cx.background_spawn(async move { job.run() }), cx);
            }
        }
    }

    pub(super) fn operation_loaded(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.resume_paste(id, window, cx);
        // ワーカーの完了前に別のタブに移った利用者からフォーカスを奪わない。
        let Some((_, path, edit)) = self.ops.select.take_if(|(pending, ..)| *pending == id) else {
            return;
        };
        let tab = self.tab();
        if tab.id != id || path.parent() != Some(tab.path()) {
            return;
        }
        let Some(row) = (0..tab.len()).find(|&i| {
            tab.entry(i)
                .is_some_and(|e| Some(e.name.as_os_str()) == path.file_name())
        }) else {
            return;
        };
        let page = &mut self.pages[self.active];
        page.tab.select(row, false, false);
        page.scroll.scroll_to_item(
            page.tab.line(row) / self.columns.items_per_row(),
            ScrollStrategy::Nearest,
        );
        if edit && self.focus.is_focused(window) && self.can_operate(Command::Rename) {
            self.start_rename(window, cx);
        }
        cx.notify();
    }

    pub(super) fn operation_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = &event.keystroke;
        if self.property_key(event, window, cx) {
            cx.stop_propagation();
            return true;
        }
        if self.sort_file_key(event, window, cx) {
            cx.stop_propagation();
            return true;
        }
        if self.ops.modal() {
            if !event.is_held {
                if let Some(Question::Transfer(plan)) = &mut self.ops.question
                    && plan.picker_key(&key.key)
                {
                    cx.stop_propagation();
                    cx.notify();
                    return true;
                }
                let reviewing =
                    matches!(&self.ops.question, Some(Question::Transfer(plan)) if plan.choosing());
                match key.key.as_str() {
                    "escape" => self.answer(false, window, cx),
                    "enter" if reviewing => self.answer(true, window, cx),
                    _ if reviewing => {}
                    "left" | "right" | "tab" => {
                        self.ops.confirm = !self.ops.confirm;
                        cx.notify();
                    }
                    "enter" | "space" => self.answer(self.ops.confirm, window, cx),
                    _ => {}
                }
            }
        } else {
            if !self.focus.is_focused(window) {
                return false;
            }
            let m = key.modifiers;
            if key.key == "e" && m.control && !m.alt {
                if !event.is_held {
                    use crate::archive::Mode;
                    self.start_archive(
                        if m.shift { Mode::Smart } else { Mode::Choose },
                        window,
                        cx,
                    );
                }
                cx.stop_propagation();
                return true;
            }
            let Some(command) = shortcut(&key.key, m.control, m.alt, m.shift) else {
                return false;
            };
            if command == Command::Paste && self.tab().loading {
                if !event.is_held && !self.ops.blocks_refresh() && !self.dialog_open() {
                    self.ops.paste_wait.arm(self.tab());
                }
            } else if !event.is_held {
                self.operation(command, window, cx);
            }
        }
        cx.stop_propagation();
        true
    }

    fn answer(&mut self, accepted: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(Question::Properties(dialog)) = &mut self.ops.question
            && dialog.review(accepted)
        {
            self.ops.confirm = false;
            cx.notify();
            return;
        }
        if accepted
            && let Some(Question::Sort(dialog)) = &mut self.ops.question
            && !dialog.advance()
        {
            self.ops.confirm = false;
            cx.notify();
            return;
        }
        if accepted
            && let Some(Question::Transfer(plan)) = &mut self.ops.question
            && !plan.advance()
        {
            self.ops.confirm = false;
            cx.notify();
            return;
        }
        let Some(question) = self.ops.question.take() else {
            return;
        };
        self.focus_list(window, cx);
        if accepted && !question.matches_selection(self) {
            self.ops.status = Some(question.selection_error().into());
            cx.notify();
        } else if accepted {
            match &question {
                Question::Transfer(plan) => {
                    self.run_transfer(plan.progress.clone(), move |_| question.execute(), cx)
                }
                Question::Sort(dialog) => {
                    self.run_transfer(dialog.progress.clone(), move |_| question.execute(), cx)
                }
                _ => self.run_operation(move || question.execute(), cx),
            }
        }
    }

    pub(super) fn operation_overlay(
        &self,
        p: Palette,
        viewport: gpui::Size<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let question = self.ops.question.as_ref()?;
        let (title, body, action) = match question {
            Question::Properties(dialog) if !dialog.confirming() => {
                return Some(dialog.overlay(p, cx));
            }
            Question::Properties(dialog) => dialog.question(),
            Question::Sort(dialog) if dialog.choosing() => {
                return Some(dialog.overlay(&self.ops.sort_scroll, p, cx));
            }
            Question::Sort(dialog) => dialog.question(),
            Question::Recycle(plan, selection) => {
                let paths = plan.paths();
                let question = match paths {
                    [path] => fill(
                        "「{0}」をごみ箱に移動しますか？",
                        path.file_name()?.to_string_lossy(),
                    ),
                    _ => format!("選択した {} 件の項目をごみ箱に移動しますか？", paths.len()),
                };
                ("ごみ箱に移動", selection.describe(question), "移動")
            }
            Question::Permanent(selection, plan) => {
                let (title, text) = plan.question();
                (
                    title,
                    selection.describe(format!("{text} この操作は元に戻せません。")),
                    "完全に削除する",
                )
            }
            Question::Transfer(plan) if plan.choosing() => {
                return Some(plan.overlay(p, viewport, cx));
            }
            Question::Transfer(plan) => plan.question(),
        };
        let button = |name: &'static str, accepted| {
            div()
                .id(name)
                .role(gpui::Role::Button)
                .accessibility_id(if accepted {
                    "Operation.Accept"
                } else {
                    "Operation.Cancel"
                })
                .aria_label(tr(name))
                .px(px(18.))
                .py(px(7.))
                .rounded_md()
                .bg(rgb(p.bar))
                .border_1()
                .border_color(rgb(p.line))
                .when(self.ops.confirm == accepted, |d| {
                    d.bg(rgb(p.select)).border_color(rgb(p.accent))
                })
                .cursor_pointer()
                .hover(|s| s.bg(rgb(p.hover)))
                .child(tr(name))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.answer(accepted, window, cx);
                }))
        };
        // 覆われた一覧でのクリック、ドラッグ、ホイールをすべて遮断する。
        let transfer = matches!(question, Question::Transfer(_));
        let (width, body) = match question {
            Question::Transfer(plan) => plan.confirmation(viewport.width, body, p),
            _ => (px(400.), div().child(body)),
        };
        let overlay = div()
            .when(transfer, |d| {
                d.flex_none().w(viewport.width).h(viewport.height)
            })
            .when(!transfer, |d| d.absolute().inset_0())
            .occlude()
            .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
            .on_mouse_move(|_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .bg(rgba(0x00000055))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("operation-confirmation")
                    .role(gpui::Role::AlertDialog)
                    .accessibility_id("Operation.Confirm")
                    .aria_label(tr(title))
                    .w(width)
                    .max_w_full()
                    .max_h_full()
                    .flex()
                    .flex_col()
                    .gap(px(15.))
                    .p(px(20.))
                    .rounded_lg()
                    .bg(rgb(p.surface))
                    .border_1()
                    .border_color(rgb(p.line))
                    .text_color(rgb(p.text))
                    .when(transfer, |d| d.shadow_lg())
                    .child(
                        div()
                            .text_size(px(if transfer { 19. } else { 17. }))
                            .child(tr(title)),
                    )
                    .child(
                        div()
                            .id("operation-body")
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(body),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(10.))
                            .child(button(action, true))
                            .child(button("キャンセル", false)),
                    ),
            );
        // 分割時も比較画面と最終確認は同じ中心に表示し、両方のペインを覆う。
        Some(if transfer {
            div().absolute().inset_0().child(
                gpui::deferred(
                    gpui::anchored()
                        .position(gpui::Point::default())
                        .snap_to_window()
                        .child(overlay),
                )
                .priority(5),
            )
        } else {
            overlay
        })
    }
}

fn shortcut(key: &str, ctrl: bool, alt: bool, shift: bool) -> Option<Command> {
    use Command::*;
    Some(match (key, ctrl, alt, shift) {
        ("c", true, false, false) => Copy,
        ("x", true, false, false) => Cut,
        ("v", true, false, false) => Paste,
        ("c", true, false, true) => CopyPath,
        ("z", true, false, false) => Undo,
        ("y", true, false, false) | ("z", true, false, true) => Redo,
        ("n", true, false, false) => NewFolder,
        ("n", true, false, true) => NewFile,
        ("f2", false, false, false) => Rename,
        ("enter", false, true, false) => Properties,
        ("delete", false, false, false) => Recycle,
        ("delete", false, false, true) => DeletePermanently,
        _ => return None,
    })
}

// 確認画面や編集欄を開いている間に、同名の別項目に差し替わっていないか照合する。
fn check_identity(path: &Path, created: u64) -> std::result::Result<(), String> {
    if created != 0
        && path
            .symlink_metadata()
            .map_err(|e| e.to_string())?
            .creation_time()
            != created
    {
        return Err("対象が変更されています。一覧を更新してください".into());
    }
    Ok(())
}

fn rename(
    path: PathBuf,
    name: String,
    hint: journal::rename::Hint,
    tag: Option<Box<super::special::TagSelection>>,
) -> Result {
    let plan = journal::rename::Pending::capture(&path, &name, hint)
        .map_err(|error| shell::rename_error(&path, error))?;
    let target = path.with_file_name(&name);
    let folder = path
        .parent()
        .ok_or("親フォルダーが見つかりません")?
        .to_owned();
    let record = match crate::app::watch::during_rename(&path, plan.directory(), || plan.execute())
    {
        Ok(record) => record,
        Err(error) => {
            let note = shell::rename_error(&path, error);
            // 同名衝突では同じ実体に対してだけ再試行する。親も含む照合はワーカーで行う。
            if plan.still_current() {
                return Ok(Effect::RetryRename {
                    plan: Box::new(plan),
                    attempted: name,
                    note,
                    tag,
                });
            }
            return Err(note);
        }
    };
    Ok(Effect::Changed {
        folders: HashSet::from([folder]),
        record,
        extra_moves: Vec::new(),
        note: format!("「{name}」に名前を変更しました"),
        select: Some(After::Item(target, false)),
    })
}

fn prepare_move(from: &Path, to: &Path, parents: &mut ParentCache) -> Option<Step> {
    parents.prepare(from, to, Version::read(from).ok()?)
}

impl Question {
    fn selection_error(&self) -> &'static str {
        if matches!(self, Self::Transfer(_)) {
            tr("表示先が変わったため操作を中止しました")
        } else {
            SELECTION_CHANGED
        }
    }

    fn matches_selection(&self, app: &Explorer) -> bool {
        let tab = app.tab();
        match self {
            Self::Recycle(_, selected) | Self::Permanent(selected, _) => match selected {
                DeleteSelection::Folder(s) => !tab.loading && s.unchanged(&Selection::capture(tab)),
                DeleteSelection::Tagged(s) => s.current(app),
            },
            Self::Transfer(plan) => plan.tag.as_ref().is_none_or(|s| s.current(app)),
            _ => true,
        }
    }

    fn execute(self) -> Result {
        match self {
            Self::Properties(dialog) => dialog.execute(),
            Self::Sort(dialog) => dialog.execute(),
            Self::Recycle(plan, _) => {
                let folders = plan
                    .paths()
                    .iter()
                    .filter_map(|p| p.parent().map(Path::to_owned))
                    .collect();
                let done = plan.execute();
                let note = done.failure.unwrap_or_else(|| {
                    completed(
                        "{0} 件をごみ箱に移動しました",
                        done.record.len() + done.unrecorded,
                        done.unrecorded,
                    )
                });
                Ok(Effect::Changed {
                    folders,
                    record: done.record,
                    extra_moves: Vec::new(),
                    note,
                    select: None,
                })
            }
            Self::Permanent(selected, plan) => {
                let report = plan.execute();
                let mut note = format!("{} 件を完全に削除しました", report.done);
                if let Some((name, error)) = report.first_error {
                    note.push_str(&format!(
                        " / {} 件失敗  {} ({error})",
                        report.failed,
                        name.to_string_lossy()
                    ));
                }
                Ok(Effect::Changed {
                    folders: match selected {
                        DeleteSelection::Folder(s) => HashSet::from([s.folder]),
                        DeleteSelection::Tagged(s) => s
                            .paths()
                            .filter_map(|p| p.parent().map(Path::to_owned))
                            .collect(),
                    },
                    record: Group::default(),
                    extra_moves: Vec::new(),
                    note,
                    select: None,
                })
            }
            Self::Transfer(paste) => paste.execute(),
        }
    }
}

fn completed(message: &str, count: usize, unrecorded: usize) -> String {
    let mut note = fill(message, count);
    if unrecorded != 0 {
        note.push_str(&fill("（{0} 件は元に戻せません）", unrecorded));
    }
    note
}

// 元フォルダーの子に作業用フォルダーを作ってからコピーを始めると、
// その中にコピー元が再帰的に含まれる。ジャンクションも解決した上で事前に断る。
use crate::file_drop::nested;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_retry_cannot_change_a_replacement_with_the_same_name() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("資料.txt");
        let conflict = temp.path().join("既存.txt");
        std::fs::write(&path, b"abc").unwrap();
        std::fs::write(&conflict, b"keep").unwrap();
        let hint = || journal::rename::Hint::from(&Entry::new("資料.txt".into(), 0, 3, 0));
        let Ok(Effect::RetryRename {
            plan, attempted, ..
        }) = rename(path.clone(), "既存.txt".into(), hint(), None)
        else {
            panic!("同名エラー後の再編集情報がありません");
        };
        assert_eq!(attempted, "既存.txt");
        std::fs::rename(&path, temp.path().join("元.txt")).unwrap();
        std::fs::write(&path, b"new").unwrap();
        let mut retry = hint();
        retry.retry = Some(plan);
        assert!(rename(path.clone(), "変更.txt".into(), retry, None).is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"new");
        assert_eq!(std::fs::read(conflict).unwrap(), b"keep");
        assert!(!temp.path().join("変更.txt").exists());
    }

    #[test]
    fn rename_checks_the_listed_file_and_replays_in_both_directions() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("資料.txt");
        let target = temp.path().join("確認中.txt");
        std::fs::write(&path, b"abc").unwrap();
        let hint = |size| journal::rename::Hint::from(&Entry::new("資料.txt".into(), 0, size, 0));
        assert!(rename(path.clone(), "確認中.txt".into(), hint(2), None).is_err());
        assert!(path.exists() && !target.exists());
        let Effect::Changed { record, .. } =
            rename(path.clone(), "確認中.txt".into(), hint(3), None).unwrap()
        else {
            panic!("名前変更が記録されませんでした");
        };
        let mut history = History::default();
        history.record(record);
        for redo in [false, true] {
            assert!(history.can_replay(redo));
            let job = history.job(redo).unwrap();
            assert!(!history.can_replay(redo));
            let report = job();
            history.finish(redo, &report);
            assert_eq!(path.exists(), !redo);
            assert_eq!(target.exists(), redo);
        }
    }

    #[test]
    fn delete_rejects_a_changed_selection_or_reloaded_listing() {
        let original = Selection {
            tab: 4,
            folder: PathBuf::from(r"C:\test"),
            entries: Arc::new(vec![
                Entry::new("one".into(), 0, 0, 0),
                Entry::new("two".into(), 0, 0, 0),
            ]),
            visible: Arc::new(vec![0, 1]),
            indices: vec![1],
        };
        let mut current = original.clone();
        assert!(original.unchanged(&current));
        current.indices = vec![0];
        assert!(!original.unchanged(&current));
        current = original.clone();
        current.tab += 1;
        assert!(!original.unchanged(&current));
        current = original.clone();
        current.folder.push("child");
        assert!(!original.unchanged(&current));
        current = original.clone();
        current.visible = Arc::new(vec![1, 0]);
        assert!(!original.unchanged(&current));
        current = original.clone();
        current.entries = Arc::new(vec![
            Entry::new("one".into(), 0, 0, 0),
            Entry::new("two".into(), 0, 0, 0),
        ]);
        assert!(!original.unchanged(&current));
    }

    #[test]
    fn creation_keys_match_the_existing_file_manager() {
        assert_eq!(shortcut("n", true, false, false), Some(Command::NewFolder));
        assert_eq!(shortcut("n", true, false, true), Some(Command::NewFile));
        assert_eq!(shortcut("n", false, false, true), None);
    }

    #[test]
    fn permanent_delete_requires_only_shift_and_delete() {
        assert_eq!(
            shortcut("delete", false, false, false),
            Some(Command::Recycle)
        );
        assert_eq!(
            shortcut("delete", false, false, true),
            Some(Command::DeletePermanently)
        );
        assert_eq!(shortcut("delete", true, false, true), None);
        assert_eq!(shortcut("delete", false, true, true), None);
        assert_eq!(shortcut("backspace", false, false, true), None);
    }

    #[test]
    fn copying_a_folder_into_itself_is_rejected_by_component() {
        let source = Path::new(r"C:\写真");
        assert!(nested(source, Path::new(r"c:\写真")));
        assert!(nested(source, Path::new(r"C:\写真\2026")));
        assert!(!nested(source, Path::new(r"C:\写真集")));
    }

    #[test]
    fn partial_history_is_not_reported_as_fully_undoable() {
        assert_eq!(
            completed("{0} 件をコピーしました", 3, 0),
            "3 件をコピーしました"
        );
        assert!(completed("{0} 件を移動しました", 4, 2).contains("2 件は元に戻せません"));
    }
}
