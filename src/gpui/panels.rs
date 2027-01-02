//! ペイン内のメニュー、設定、コマンド、タグとお気に入り。表示のたびにディスクを読まない。
#[path = "commands.rs"]
mod commands;
#[path = "help.rs"]
mod help;
#[path = "menu.rs"]
mod menu;
#[path = "settings.rs"]
mod settings;
use super::{
    Explorer,
    input::{InputEvent, TextInput},
    model::{Action, Tab},
    operations::Command,
    profile::TagTarget,
    view::{Palette, button, glyph},
};
use crate::{
    archive::Mode,
    language::{Language, tr},
};
use fast_explorer::shell::menu::associations;
use fast_explorer::{
    navigation,
    shell::{self, Operation},
};
use gpui::{
    AnyElement, Context, Div, Entity, Focusable, KeyDownEvent, MouseButton, Pixels, Point,
    Stateful, Window, anchored, deferred, div, prelude::*, px, rgb, rgba,
};
use std::path::{Path, PathBuf};

struct Programs {
    _loading: gpui::Task<()>,
    choices: Option<Vec<associations::Choice>>,
}

// メニューを開いたときの行を記録する。並べ替えや再読み込みで位置が変わっても、
// 別の項目や表示中の親フォルダーへ操作を振り替えない。
#[derive(Clone, Copy, PartialEq)]
struct MenuRow {
    tab: u64,
    generation: navigation::Generation,
    listing: usize,
    row: usize,
    index: usize,
}

impl MenuRow {
    fn capture(tab: &Tab, row: usize) -> Option<Self> {
        let (_, visible) = tab.visible_snapshot();
        Some(Self {
            tab: tab.id,
            // 再読み込みで同じアドレスが再利用されるため、取得世代も照合する。
            generation: tab.listing_generation(),
            listing: tab.listing_id(),
            row,
            index: *visible.get(row)?,
        })
    }

    fn entry(self, tab: &Tab) -> Option<&fast_explorer::entries::Entry> {
        if tab.selection_count() != 1
            || !tab.selected(self.row)
            || Self::capture(tab, self.row) != Some(self)
        {
            return None;
        }
        tab.entry(self.row)
    }

    fn path(self, tab: &Tab) -> Option<PathBuf> {
        Some(tab.history.current()?.join(&self.entry(tab)?.name))
    }

    fn directory(self, tab: &Tab) -> Option<&std::ffi::OsStr> {
        self.entry(tab)
            .filter(|entry| entry.directory)
            .map(|entry| entry.name.as_os_str())
    }

    fn folder_path(self, tab: &Tab) -> Option<PathBuf> {
        Some(tab.history.current()?.join(self.directory(tab)?))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Menu(Point<Pixels>, Option<MenuRow>),
    Settings,
    Commands,
    Favorites,
    Tags,
    Guide,
    Changes,
}
impl Panel {
    fn title(self) -> &'static str {
        tr(match self {
            Self::Settings => "設定",
            Self::Commands => "コマンドを入力",
            Self::Favorites => "お気に入り",
            Self::Tags => "タグ",
            Self::Guide => "操作ガイド",
            Self::Changes => "更新履歴",
            Self::Menu(..) => "ファイル操作",
        })
    }
}

pub struct Panels {
    settings: Option<Box<settings::Dialog>>,
    chapter: Option<usize>,
    rename_tag: Option<TagTarget>,
    remove_tag: Option<TagTarget>,
    slash: commands::State,
    current: Option<Panel>,
    programs: Option<Programs>,
    search: Entity<TextInput>,
    note: Option<String>,
    tag: Option<String>,
    pub(super) prefix: super::prefix::Prefix,
}

impl Panels {
    pub(super) fn blocks_refresh(&self) -> bool {
        self.current.is_some()
    }
    pub fn new(window: &mut Window, cx: &mut Context<Explorer>) -> Self {
        let search = cx.new(|cx| TextInput::named("検索", cx));
        cx.subscribe_in(
            &search,
            window,
            |this, field, event, window, cx| match event {
                InputEvent::Changed => {
                    this.panels.slash = Default::default();
                    cx.notify()
                }
                InputEvent::Cancel => this.close_panel(window, cx),
                InputEvent::Submit => {
                    let text = field.read(cx).text().trim().to_owned();
                    if text.is_empty() {
                        return;
                    }
                    match this.panels.current {
                        Some(Panel::Commands) => {
                            if this.submit_slash(&text, window, cx) {
                                return;
                            }
                            if let Some((_, cmd)) =
                                this.actions(false, None).into_iter().find(|(label, _)| {
                                    label.to_lowercase().contains(&text.to_lowercase())
                                })
                            {
                                this.execute(cmd, window, cx);
                            } else if PathBuf::from(&text).is_absolute() {
                                this.close_panel(window, cx);
                                this.go(Action::Visit(text.into()), cx);
                            }
                        }
                        Some(Panel::Tags) => {
                            if let Some(old) = this.panels.rename_tag.take() {
                                let result = old.rename(&mut this.library.borrow_mut(), &text);
                                if result.is_ok() {
                                    this.panels.tag = Some(old.key);
                                    field.update(cx, |input, cx| input.set_text(String::new(), cx));
                                } else if old.check(&this.library.borrow()).is_ok() {
                                    this.panels.rename_tag = Some(old);
                                } else {
                                    field.update(cx, |input, cx| input.set_text(String::new(), cx));
                                }
                                this.tag_result(result, cx);
                                return;
                            }
                            let paths = this.selected_paths();
                            let mut library = this.library.borrow_mut();
                            let Some(key) = library.find_or_create_tag(&text) else {
                                this.panels.note = Some(
                                    tr(library
                                        .can_create()
                                        .err()
                                        .unwrap_or("同じ名前のタグがあります"))
                                    .into(),
                                );
                                cx.notify();
                                return;
                            };
                            this.panels.note = None;
                            let Some(members) = library.tags.get_mut(&key) else {
                                return;
                            };
                            let tagged = std::sync::Arc::make_mut(members);
                            for path in paths {
                                if !tagged.contains(&path) {
                                    tagged.push(path)
                                }
                            }
                            this.panels.tag = Some(key);
                            field.update(cx, |input, cx| input.set_text(String::new(), cx));
                            drop(library);
                            this.tag_result(Ok(()), cx);
                        }
                        Some(Panel::Favorites) => {
                            let path = this.tab().path();
                            if path.is_absolute() {
                                let mut lib = this.library.borrow_mut();
                                if let Some(row) =
                                    lib.favorites.iter_mut().find(|item| item.0 == path)
                                {
                                    row.1 = text
                                } else {
                                    lib.favorites.push((path.to_owned(), text, true));
                                }
                                field.update(cx, |input, cx| input.set_text(String::new(), cx));
                                cx.notify();
                            }
                        }
                        _ => {}
                    }
                }
            },
        )
        .detach();
        Self {
            settings: None,
            chapter: None,
            rename_tag: None,
            remove_tag: None,
            slash: Default::default(),
            current: None,
            programs: None,
            search,
            note: None,
            tag: None,
            prefix: Default::default(),
        }
    }
    pub fn clear_transient(&mut self) {
        self.settings = None;
        self.note = None;
        self.prefix.reset();
        self.current = None;
        self.programs = None;
    }
}

#[derive(Clone, Copy)]
enum Run {
    Shell(bool, Option<Palette>),
    File(Command),
    Archive(Mode),
    Open,
    OpenTab,
    OpenWith,
    PinToStart,
    Terminal,
    Favorite,
    Pin,
    Settings,
    Tags,
    NewShortcut,
    PasteShortcut,
    Split,
    Refresh,
    Preview,
    Window,
    Grid,
    Home,
}

fn line(id: usize, label: impl Into<String>, p: Palette) -> Stateful<Div> {
    div()
        .id(("option", id))
        .flex()
        .flex_none()
        .items_center()
        .h(px(31.))
        .px(px(10.))
        .gap(px(8.))
        .rounded(px(4.))
        .cursor_pointer()
        .hover(|d| d.bg(rgb(p.hover)))
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
}

// 表示用のスライスだけを短くする。設定で件数を減らしても元の履歴は残す。
fn recent_sections<'a>(
    general: &super::general::General,
    lib: &'a super::profile::Library,
) -> [(&'static str, &'a [PathBuf]); 2] {
    let folders = if general.quick {
        general.recent_folders
    } else {
        0
    };
    let files = if general.recent { 10 } else { 0 };
    [
        (
            "最近使用したフォルダー",
            &lib.recent[..lib.recent.len().min(folders)],
        ),
        (
            "最近使用したファイル",
            &lib.files[..lib.files.len().min(files)],
        ),
    ]
}

impl Explorer {
    #[cfg(test)]
    pub(super) fn submit_test_tag_name(
        &mut self,
        key: &str,
        name: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sidebar_tags(Some(key.into()), w, cx);
        self.panels.rename_tag = self.library.borrow().target(key);
        self.panels.search.update(cx, |field, cx| {
            field.set_text(name.into(), cx);
            cx.emit(InputEvent::Submit);
            cx.emit(InputEvent::Cancel);
        });
    }

    pub fn row_tags(&self, i: usize) -> String {
        let lib = self.library.borrow();
        if lib.tags.is_empty() {
            return String::new();
        }
        let Some(entry) = self.tab().entry(i) else {
            return String::new();
        };
        let path = self.tab().path().join(&entry.name);
        lib.ordered_tags()
            .filter(|(_, paths)| paths.contains(&path))
            .map(|(name, _)| lib.tag_label(name))
            .collect::<Vec<_>>()
            .join("、")
    }
    pub fn visit_active(
        &mut self,
        path: PathBuf,
        new_tab: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dialog_open() {
            return;
        }
        if self.layout.right_active
            && self.layout.shown
            && let Some(right) = &self.layout.right
        {
            right.update(cx, |other, cx| {
                other.visit_active(path, new_tab, window, cx)
            });
        } else if new_tab {
            self.add(path, window, cx)
        } else {
            self.focus_list(window, cx);
            self.go(Action::Visit(path), cx)
        }
    }
    pub fn favorite(&self, pin: bool, cx: &mut Context<Self>) {
        self.favorite_path(self.tab().path(), pin, cx);
    }

    fn favorite_path(&self, path: &Path, pin: bool, cx: &mut Context<Self>) {
        if !path.is_absolute() {
            return;
        }
        let mut lib = self.library.borrow_mut();
        if let Some(i) = lib
            .favorites
            .iter()
            .position(|v| crate::file_drop::same_folder(&v.0, path))
        {
            if pin {
                lib.favorites[i].2 = true
            } else {
                lib.favorites.remove(i);
            }
        } else {
            lib.favorites.push((
                path.to_owned(),
                navigation::location_name(path).into_owned(),
                true,
            ))
        }
        cx.notify();
    }
    pub fn library_button(&self, p: Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        self.sidebar_button("favorites", "\u{e734}", Panel::Favorites, p, cx)
    }
    pub(super) fn sidebar_tags(
        &mut self,
        name: Option<String>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.panels.tag = name;
        self.show_panel(Panel::Tags, w, cx);
    }
    fn sidebar_button(
        &self,
        id: &'static str,
        code: &'static str,
        panel: Panel,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .pl(px(17.))
            .h(px(38.))
            .rounded(px(5.))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(p.hover)))
            .child(glyph(code))
            .when(self.sidebar, |d| d.child(panel.title()))
            .on_click(cx.listener(move |this, _, w, cx| this.show_panel(panel, w, cx)))
    }
    pub fn recent_view(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let lib = self.library.borrow();
        let mut section = div().flex().flex_col().gap(px(4.));
        for (n, (title, paths)) in recent_sections(&self.general, &lib).into_iter().enumerate() {
            if paths.is_empty() {
                continue;
            }
            section = section.child(self.home_header(3 + n, title, p, cx));
            if self.folded_home[3 + n] {
                continue;
            }
            for (i, path) in paths.iter().enumerate() {
                let target = path.clone();
                section = section.child(
                    line(100 + n * 10 + i, path.to_string_lossy().into_owned(), p).on_click(
                        cx.listener(move |this, _, w, cx| {
                            this.focus_list(w, cx);
                            if n == 0 {
                                this.go(Action::Visit(target.clone()), cx)
                            } else {
                                this.run_shell(Operation::Open(target.clone()), cx)
                            }
                        }),
                    ),
                );
            }
        }
        section
    }
    fn show_panel(&mut self, panel: Panel, w: &mut Window, cx: &mut Context<Self>) {
        self.focus_list(w, cx);
        self.panels.programs = None;
        self.panels.current = Some(panel);
        self.panels.chapter = None;
        self.panels.rename_tag = None;
        self.panels.remove_tag = None;
        self.panels.slash = Default::default();
        self.panels.note = None;
        self.panels.search.update(cx, |field, cx| {
            field.set_text(String::new(), cx);
            if matches!(panel, Panel::Commands | Panel::Favorites | Panel::Tags) {
                w.focus(&field.focus_handle(cx), cx)
            }
        });
    }
    pub fn commands_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_panel(Panel::Commands, window, cx)
    }
    fn close_panel(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.panels.settings = None;
        self.panels.current = None;
        self.panels.programs = None;
        self.focus_list(w, cx)
    }
    pub fn file_menu(
        &mut self,
        row: Option<usize>,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(i) = row
            && !self.tab().selected(i)
        {
            self.pages[self.active].tab.select(i, false, false)
        }
        let target = match row {
            Some(i) => {
                let Some(item) = MenuRow::capture(self.tab(), i) else {
                    return;
                };
                Some(item)
            }
            None => None,
        };
        self.show_panel(Panel::Menu(position, target), window, cx);
        cx.stop_propagation();
    }
    fn actions(&self, blank: bool, palette: Option<Palette>) -> Vec<(&'static str, Run)> {
        use Command::*;
        use Run::*;
        let mut a = Vec::new();
        let folder_action = match self.panels.current {
            Some(Panel::Menu(_, Some(row))) => row.directory(self.tab()).is_some(),
            _ => true,
        };
        let n = self.tab().selection_count();
        let selected = (!blank && n > 0)
            .then(|| self.tab().selected_row().and_then(|i| self.tab().entry(i)))
            .flatten();
        if !blank && n > 0 {
            if n == 1 {
                a.extend([
                    ("開く", Open),
                    ("新しいタブで開く", OpenTab),
                    ("アプリを指定して開く", OpenWith),
                ]);
            }
            a.extend([
                ("切り取り", File(Cut)),
                ("コピー", File(Copy)),
                ("パスをコピー", File(CopyPath)),
                ("名前の変更", File(Rename)),
                ("タグ", Tags),
                ("ファイルの仕分け", File(SortFile)),
                ("ごみ箱に移動", File(Recycle)),
                ("完全に削除…", File(DeletePermanently)),
                ("プロパティ", File(Properties)),
                ("ZIPに圧縮", Archive(Mode::Zip(6))),
                ("7zに圧縮", Archive(Mode::Seven(5))),
            ]);
            if selected.is_some_and(|e| {
                !e.directory
                    && crate::archive::archive_path(std::path::Path::new(&e.name))
                        .extension()
                        .is_some_and(|v| {
                            v.eq_ignore_ascii_case("zip") || v.eq_ignore_ascii_case("7z")
                        })
            }) {
                a.extend([
                    ("同名のフォルダーに展開", Archive(Mode::Extract)),
                    ("ここに展開", Archive(Mode::Here)),
                    ("ここに展開（スマート）", Archive(Mode::Smart)),
                    ("ファイルを展開", Archive(Mode::Choose)),
                ]);
            }
        }
        if blank || n == 0 {
            a.push(("プロパティ", File(Properties)));
        }
        a.extend([
            ("貼り付け", File(Paste)),
            ("新しいフォルダー", File(NewFolder)),
            ("新しいテキスト ドキュメント", File(NewFile)),
            ("ファイル操作を元に戻す", File(Undo)),
            ("やり直し", File(Redo)),
            ("ショートカット…", NewShortcut),
            ("ショートカットを貼り付け", PasteShortcut),
            ("ターミナルで開く", Terminal),
            ("お気に入り", Favorite),
            ("ピン留め", Pin),
            ("表示形式", Grid),
            ("プレビュー", Preview),
            ("更新", Refresh),
            ("左右分割", Split),
            ("新しいウィンドウで開く", Window),
            ("ホーム", Home),
            ("設定", Settings),
        ]);
        if Self::start_target(self.panels.current, self.tab()).is_some() {
            a.push(("スタートメニューにショートカットを作る", PinToStart));
        }
        a.retain(|(_, cmd)| match cmd {
            OpenWith => selected.is_some_and(|e| !e.directory),
            File(c) => self.can_operate(*c),
            OpenTab => selected.is_some_and(|e| e.directory),
            Window => folder_action,
            Terminal | Favorite | Pin => folder_action && self.tab().history.current().is_some(),
            NewShortcut | PasteShortcut => self.tab().history.current().is_some(),
            _ => true,
        });
        if matches!(self.panels.current, Some(Panel::Menu(..))) {
            a.sort_by_key(|(_, cmd)| {
                cmd.item()
                    .and_then(|item| self.general.menu.items().position(|v| v == item))
                    .unwrap_or(usize::MAX)
            });
            if self.tab().history.current().is_some() {
                let background = blank || n == 0;
                if let Some(p) = palette {
                    a.push(("シェル拡張機能", Shell(background, Some(p))));
                }
                if self.general.legacy {
                    a.push(("従来のWindowsメニューを表示", Shell(background, None)));
                }
            }
        }
        a.into_iter().map(|(name, cmd)| (tr(name), cmd)).collect()
    }
    fn start_target(panel: Option<Panel>, tab: &Tab) -> Option<PathBuf> {
        match panel? {
            Panel::Menu(_, Some(row)) => row.path(tab),
            Panel::Menu(_, None) => tab.history.current().map(Path::to_owned),
            _ => None,
        }
    }

    fn show_programs(&mut self, extension: std::ffi::OsString, cx: &mut Context<Self>) {
        let job = cx.background_spawn(async move { associations::choices(extension) });
        // 閉じると更新タスクと起動用チャネルを破棄。開き直したメニューには結果を渡さない。
        let loading = cx.spawn(async move |weak, cx| {
            let choices = job.await;
            let _ = weak.update(cx, |this, cx| {
                if let Some(menu) = &mut this.panels.programs {
                    menu.choices = Some(choices);
                    cx.notify();
                }
            });
        });
        self.panels.programs = Some(Programs {
            _loading: loading,
            choices: None,
        });
        cx.notify();
    }

    fn launch_program(
        &mut self,
        row: MenuRow,
        selection: Option<associations::Selection>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_panel(w, cx);
        let Some(path) = row.path(self.tab()) else {
            return;
        };
        let job = cx.background_spawn(async move {
            match selection {
                Some(key) => associations::open(path, key),
                None => shell::menu::Command::OpenWith.run(&[path]),
            }
        });
        cx.spawn(async move |weak, cx| {
            if let Err(error) = job.await {
                let _ = weak.update(cx, |this, cx| {
                    if let Some(page) = this.pages.iter_mut().find(|p| p.tab.id == row.tab) {
                        page.tab.error = Some(error.to_string());
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    fn execute(&mut self, cmd: Run, w: &mut Window, cx: &mut Context<Self>) {
        let menu = self.panels.current;
        if let (Run::OpenWith, Some(Panel::Menu(_, Some(row)))) = (cmd, menu) {
            let Some(entry) = row.entry(self.tab()).filter(|e| !e.directory) else {
                self.close_panel(w, cx);
                return;
            };
            if let Some(ext) = Path::new(&entry.name).extension().filter(|s| !s.is_empty()) {
                self.show_programs(ext.to_owned(), cx);
            } else {
                self.launch_program(row, None, w, cx);
            }
            return;
        }
        self.close_panel(w, cx);
        if let Some(Panel::Menu(_, Some(row))) = menu
            && matches!(cmd, Run::Terminal | Run::Window | Run::Favorite | Run::Pin)
        {
            let Some(path) = row.folder_path(self.tab()) else {
                return;
            };
            match cmd {
                Run::Terminal => self.run_shell(Operation::Terminal(path), cx),
                Run::Window => self.open_folder_window(path, cx),
                _ => self.favorite_path(&path, matches!(cmd, Run::Pin), cx),
            }
            return;
        }
        match cmd {
            Run::Shell(blank, palette) => self.shell_menu(blank, palette, w, cx),
            Run::File(c) => self.operation(c, w, cx),
            Run::Archive(mode) => self.start_archive(mode, w, cx),
            Run::Terminal => self.run_shell(Operation::Terminal(self.tab().path().to_owned()), cx),
            Run::Open | Run::OpenTab => {
                if let Some(i) = self.tab().selected_row() {
                    self.open(i, matches!(cmd, Run::OpenTab), w, cx)
                }
            }
            Run::Favorite | Run::Pin => self.favorite(matches!(cmd, Run::Pin), cx),
            Run::Settings => self.settings(w, cx),
            Run::Tags => self.show_panel(Panel::Tags, w, cx),
            Run::Grid => self.toggle_icons(cx),
            Run::Home => self.go(Action::Visit(PathBuf::new()), cx),
            Run::Preview => self.preview.toggle(cx),
            Run::Split => self.split(w, cx),
            Run::Refresh => self.go(Action::Refresh, cx),
            Run::Window => self.open_window(self.active, cx),
            Run::OpenWith | Run::NewShortcut | Run::PasteShortcut | Run::PinToStart => {
                let paths = if matches!(cmd, Run::PinToStart) {
                    let Some(path) = Self::start_target(menu, self.tab()) else {
                        return;
                    };
                    vec![path]
                } else {
                    self.selected_paths()
                };
                let dir = self.tab().path().to_owned();
                let owner = shell::picker::Owner::current();
                let job = cx.background_spawn(async move {
                    match cmd {
                        Run::OpenWith => shell::menu::Command::OpenWith
                            .run(&paths)
                            .map_err(|e| e.to_string()),
                        Run::PinToStart => {
                            shell::shortcut::start_menu(&paths[0]).map_err(|e| e.to_string())
                        }
                        Run::NewShortcut => shell::shortcut::choose_target(owner, &dir).map(|_| ()),
                        _ => shell::shortcut::paste(&dir)
                            .map(|_| ())
                            .map_err(|e| e.to_string()),
                    }
                });
                cx.spawn(async move |weak, cx| {
                    let result = job.await;
                    let _ = weak.update(cx, |this, cx| {
                        if let Err(e) = result {
                            this.pages[this.active].tab.error = Some(e)
                        } else if !matches!(cmd, Run::OpenWith | Run::PinToStart) {
                            this.go(Action::Refresh, cx)
                        }
                        cx.notify()
                    });
                })
                .detach()
            }
        }
        cx.notify();
    }
    pub fn panel_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.slash_key(event, window, cx) {
            return true;
        }
        let key = event.keystroke.key.as_str();
        let m = event.keystroke.modifiers;
        if self.panels.current.is_some() {
            if self.settings_key(event, cx) {
                return true;
            }
            if key == "escape" {
                self.close_panel(window, cx);
            }
            return true;
        }
        if m.control && m.shift && key == "p" {
            self.commands_panel(window, cx);
            cx.stop_propagation();
            return true;
        }
        false
    }

    fn tag_result(&mut self, result: Result<(), &'static str>, cx: &mut Context<Self>) {
        self.panels.remove_tag = None;
        self.panels.note = result.err().map(|reason| tr(reason).to_owned());
        if result.is_ok() {
            // タグは同一プロセス全窓の共有データ。外観設定まで書き換えない。
            self.workspace.update(cx, |_, cx| cx.notify());
        }
        cx.notify();
    }

    fn request_tag_removal(&mut self, target: &TagTarget, cx: &mut Context<Self>) {
        let result = if let Some(pending) = self
            .panels
            .remove_tag
            .take()
            .filter(|t| t.key == target.key)
        {
            let result = pending.remove(&mut self.library.borrow_mut());
            if result.is_ok() {
                self.panels.tag = None;
            }
            result
        } else {
            let lib = self.library.borrow();
            let ready = target
                .check(&lib)
                .and_then(|()| lib.can_remove(&target.key));
            if ready.is_ok() {
                self.panels.remove_tag = Some(target.clone());
                self.panels.note = None;
                cx.notify();
                return;
            }
            ready
        };
        self.tag_result(result, cx);
    }

    fn edit_library(&self, panel: Panel, p: Palette, cx: &mut Context<Self>) -> Div {
        let lib = self.library.borrow();
        let mut body = div().flex().flex_col().gap(px(4.));
        let text = self.panels.search.read(cx).text().to_lowercase();
        if panel == Panel::Favorites {
            for (i, (path, name, pinned)) in lib.favorites.iter().enumerate() {
                let name = lib.favorite_label(path, name);
                if !name.to_lowercase().contains(&text)
                    && !path.to_string_lossy().to_lowercase().contains(&text)
                {
                    continue;
                }
                let target = path.clone();
                let pin_path = path.clone();
                let remove_path = path.clone();
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .child(line(i, name, p).flex_1().on_click(cx.listener(
                            move |this, _, w, cx| {
                                this.close_panel(w, cx);
                                this.visit_active(target.clone(), false, w, cx)
                            },
                        )))
                        .child(
                            button(("pin", i), "\u{e718}", p)
                                .when(*pinned, |d| d.bg(rgb(p.select)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(v) = this.library.borrow_mut().favorites.get_mut(i)
                                        && v.0 == pin_path
                                    {
                                        v.2 = !v.2
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(button(("remove", i), "\u{e711}", p).on_click(cx.listener(
                            move |this, _, _, cx| {
                                let mut lib = this.library.borrow_mut();
                                if lib.favorites.get(i).is_some_and(|f| f.0 == remove_path) {
                                    lib.favorites.remove(i);
                                }
                                cx.notify();
                            },
                        ))),
                );
            }
        } else {
            if let Some(error) = &lib.tag_import_error {
                body = body.child(div().text_color(rgb(p.sub)).child(error.clone()));
            }
            for (i, (name, paths)) in lib.ordered_tags().enumerate() {
                let label = lib.tag_label(name);
                if self.panels.rename_tag.is_none()
                    && !name.to_lowercase().contains(&text)
                    && !label.to_lowercase().contains(&text)
                {
                    continue;
                }
                let Some(target) = lib.target(name) else {
                    continue;
                };
                let tag = name.clone();
                let apply = target.clone();
                let color = lib.tag_color(name);
                let editable = lib.can_edit(name);
                let icon = button(("tag-color", i), "\u{e8ec}", p).text_color(rgb(color));
                let icon = if editable.is_ok() {
                    let change = target.clone();
                    icon.on_click(cx.listener(move |this, _, _, cx| {
                        let result = change.cycle_color(&mut this.library.borrow_mut());
                        this.tag_result(result, cx);
                    }))
                } else {
                    icon.cursor_default()
                };
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .child(icon)
                        .child(
                            line(i, format!("{}  ({})", label, paths.len()), p)
                                .flex_1()
                                .when(self.panels.tag.as_ref() == Some(name), |d| {
                                    d.bg(rgb(p.select))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.panels.tag = Some(tag.clone());
                                    this.panels.remove_tag = None;
                                    this.panels.note = None;
                                    if this.panels.rename_tag.take().is_some() {
                                        this.panels
                                            .search
                                            .update(cx, |f, cx| f.set_text(String::new(), cx));
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            button(("tag-apply", i), "\u{e710}", p).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let paths = this.selected_paths();
                                    let result =
                                        apply.toggle(&mut this.library.borrow_mut(), paths);
                                    this.tag_result(result, cx);
                                },
                            )),
                        ),
                );
                if self.panels.tag.as_ref() == Some(name) {
                    let mut actions = div().flex().items_center().flex_wrap().gap(px(8.));
                    if editable.is_ok() {
                        let old = target.clone();
                        let old_label = label.to_owned();
                        actions = actions.child(line(21000 + i, tr("名前の変更"), p).on_click(
                            cx.listener(move |this, _, w, cx| {
                                let check = old.check(&this.library.borrow());
                                if check.is_err() {
                                    this.tag_result(check, cx);
                                    return;
                                }
                                this.panels.rename_tag = Some(old.clone());
                                this.panels.remove_tag = None;
                                this.panels.note = None;
                                this.panels.search.update(cx, |field, cx| {
                                    field.set_text(old_label.clone(), cx);
                                    field.select_all(cx);
                                    w.focus(&field.focus_handle(cx), cx);
                                });
                                cx.notify();
                            }),
                        ));
                    }
                    if let Err(reason) = lib.can_remove(name) {
                        actions = actions.child(div().text_color(rgb(p.sub)).child(tr(reason)));
                    } else if self.panels.rename_tag.is_none() {
                        let confirm = self.panels.remove_tag.as_ref().is_some_and(|pending| {
                            pending.key == *name && pending.check(&lib).is_ok()
                        });
                        let caption = if confirm {
                            "タグだけを削除します。もう一度押して確定"
                        } else {
                            "タグを削除"
                        };
                        actions = actions.child(line(25000 + i, tr(caption), p).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.request_tag_removal(&target, cx);
                            }),
                        ));
                    }
                    body = body.child(actions);
                    for (n, path) in paths.iter().enumerate() {
                        let target = path.clone();
                        body = body.child(
                            line(100000 + n, path.to_string_lossy().into_owned(), p).on_click(
                                cx.listener(move |this, _, w, cx| {
                                    this.close_panel(w, cx);
                                    this.go(Action::Reveal(target.clone()), cx)
                                }),
                            ),
                        );
                    }
                }
            }
        }
        body
    }
    fn panel_input(&self, mut panel: Stateful<Div>, current: Panel, p: Palette) -> Stateful<Div> {
        if matches!(current, Panel::Commands | Panel::Favorites | Panel::Tags) {
            let help = match current {
                Panel::Tags if self.panels.rename_tag.is_some() => {
                    "新しいタグ名を入力して Enter で確定"
                }
                Panel::Tags => "名前を入力して Enter で作成・割り当て。＋ で選択項目への付け外し",
                Panel::Favorites => {
                    "絞り込み、または表示名を入力して Enter で現在のフォルダーを登録"
                }
                _ => "操作名または絶対パスを入力。/ でコマンド一覧",
            };
            panel = panel
                .child(div().text_color(rgb(p.sub)).child(tr(help)))
                .child(
                    div()
                        .flex_none()
                        .p(px(6.))
                        .border_1()
                        .rounded(px(4.))
                        .border_color(rgb(p.accent))
                        .child(self.panels.search.clone()),
                );
        }
        if let Some(note) = &self.panels.note {
            panel = panel.child(div().text_color(rgb(p.accent)).child(note.clone()));
        }
        panel
    }

    pub fn panel_overlay(
        &self,
        p: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let current = self.panels.current?;
        if let Some(dialog) = self.panels.settings.as_deref() {
            return Some(self.settings_overlay(dialog, window, cx));
        }
        let mut panel = div()
            .id("panel-content")
            .flex()
            .flex_col()
            .occlude()
            .bg(rgb(p.surface))
            .rounded(px(10.))
            .border_1()
            .border_color(rgb(p.line))
            .shadow_lg()
            .p(px(14.))
            .gap(px(8.));
        let mut content = div()
            .id("options")
            .flex()
            .flex_col()
            .min_h_0()
            .overflow_y_scroll();
        if !matches!(current, Panel::Menu(..)) {
            panel = panel.child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(div().text_size(px(18.)).child(current.title()))
                    .child(
                        button("panel-close", "\u{e711}", p)
                            .on_click(cx.listener(|this, _, w, cx| this.close_panel(w, cx))),
                    ),
            );
        }
        panel = self.panel_input(panel, current, p);
        match current {
            Panel::Commands
                if self
                    .panels
                    .search
                    .read(cx)
                    .text()
                    .trim_start()
                    .starts_with('/') =>
            {
                content = content.child(self.slash_options(p, cx))
            }
            Panel::Menu(_, Some(row)) if self.panels.programs.is_some() => {
                let choices = self
                    .panels
                    .programs
                    .as_ref()
                    .and_then(|m| m.choices.as_ref());
                content = content.child(line(0, tr("別のアプリを選択…"), p).on_click(
                    cx.listener(move |this, _, w, cx| this.launch_program(row, None, w, cx)),
                ));
                if let Some(choices) = choices {
                    let mut others = false;
                    for (i, app) in choices.iter().enumerate() {
                        if !app.recommended && !others {
                            others = true;
                            content = content.child(
                                div().text_color(rgb(p.sub)).child(tr("その他のプログラム")),
                            );
                        }
                        let key = app.selection.clone();
                        content = content.child(line(i + 1, app.title.clone(), p).on_click(
                            cx.listener(move |this, _, w, cx| {
                                this.launch_program(row, Some(key.clone()), w, cx)
                            }),
                        ));
                    }
                } else {
                    content = content.child(tr("読み込み中…"));
                }
            }
            Panel::Commands | Panel::Menu(..) => {
                let query = self.panels.search.read(cx).text().to_lowercase();
                for (i, (label, cmd)) in self
                    .actions(matches!(current, Panel::Menu(_, None)), Some(p))
                    .into_iter()
                    .enumerate()
                {
                    if !label.to_lowercase().contains(&query) {
                        continue;
                    }
                    content = content.child(
                        line(i, label, p)
                            .on_click(cx.listener(move |this, _, w, cx| this.execute(cmd, w, cx))),
                    );
                }
            }
            Panel::Settings | Panel::Guide | Panel::Changes => return None,
            Panel::Favorites | Panel::Tags => {
                content = content.child(self.edit_library(current, p, cx))
            }
        }
        panel = panel.child(content);
        if let Panel::Menu(position, _) = current {
            return Some(
                deferred(
                    anchored()
                        .position(position)
                        .snap_to_window_with_margin(px(8.))
                        .child(
                            panel
                                .w(px(236.))
                                .max_h(px(398.))
                                .p(px(5.))
                                .on_mouse_down_out(cx.listener(|this, _, w, cx| {
                                    this.close_panel(w, cx);
                                    cx.stop_propagation()
                                })),
                        ),
                )
                .priority(3)
                .into_any_element(),
            );
        }
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .bg(rgba(0x00000055))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    panel
                        .w(px(610.))
                        .max_w(gpui::relative(0.94))
                        .max_h(gpui::relative(0.90))
                        .p(px(22.)),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_commands_require_the_original_single_directory() -> std::io::Result<()> {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("子");
        std::fs::create_dir(&folder)?;
        std::fs::write(root.path().join("資料.txt"), [])?;
        let mut tab = Tab::new(1, root.path().to_owned());
        let load = tab.request(Action::Refresh).unwrap().run();
        assert!(tab.apply(load));
        let dir = (0..2).find(|&i| tab.entry(i).unwrap().directory).unwrap();
        let file = 1 - dir;
        let row = MenuRow::capture(&tab, dir).unwrap();
        tab.select(dir, false, false);
        let menu = Some(Panel::Menu(Point::default(), Some(row)));
        assert_eq!(Explorer::start_target(menu, &tab), Some(folder.clone()));
        assert_eq!(row.folder_path(&tab), Some(folder));
        tab.select(file, true, false);
        assert_eq!(Explorer::start_target(menu, &tab), None);
        assert_eq!(row.folder_path(&tab), None);
        tab.select(file, false, false);
        assert_eq!(
            MenuRow::capture(&tab, file).unwrap().folder_path(&tab),
            None
        );
        let load = tab.request(Action::Refresh).unwrap().run();
        assert!(tab.apply(load));
        tab.select(dir, false, false);
        assert_eq!(row.folder_path(&tab), None);
        assert_eq!(Explorer::start_target(menu, &tab), None);
        Ok(())
    }

    #[test]
    #[ignore = "対話デスクトップで GPUI の検証窓を開くため、単独で実行"]
    fn file_menu_lists_associations_and_releases_them_without_launching() {
        use crate::gui::window_test;
        window_test::desktop(async |cx| {
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().join("資料.txt");
            std::fs::write(&path, []).unwrap();
            let win = window_test::folder(temp.path().to_owned(), cx).await;
            win.update(cx, |root, w, cx| {
                root.file_menu(Some(0), Point::default(), w, cx);
                assert_eq!(
                    Explorer::start_target(root.panels.current, root.tab()),
                    Some(path)
                );
                let actions = root.actions(false, None);
                assert!(
                    actions
                        .iter()
                        .any(|(_, cmd)| matches!(cmd, Run::PinToStart))
                );
                assert!(actions.iter().any(|(_, cmd)| matches!(cmd, Run::OpenWith)));
                root.execute(Run::OpenWith, w, cx);
            })
            .unwrap();
            for _ in 0..100 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(50))
                    .await;
                if win
                    .read_with(cx, |root, _| {
                        root.panels.programs.as_ref().unwrap().choices.is_some()
                    })
                    .unwrap()
                {
                    break;
                }
            }
            win.update(cx, |root, w, cx| {
                let apps = root
                    .panels
                    .programs
                    .as_ref()
                    .unwrap()
                    .choices
                    .as_ref()
                    .unwrap();
                eprintln!("関連付けの候補数 {}", apps.len());
                assert!(apps.iter().all(|a| !a.title.is_empty()));
                assert!(
                    apps.windows(2)
                        .all(|p| p[0].recommended || !p[1].recommended)
                );
                root.close_panel(w, cx);
                assert!(root.panels.programs.is_none());
                root.file_menu(None, Point::default(), w, cx);
                assert_eq!(
                    Explorer::start_target(root.panels.current, root.tab()).as_deref(),
                    Some(temp.path())
                );
                assert!(
                    !root
                        .actions(true, None)
                        .iter()
                        .any(|(_, cmd)| matches!(cmd, Run::OpenWith))
                );
                w.remove_window();
            })
            .unwrap();
        });
    }

    #[test]
    #[ignore = "対話デスクトップで GPUI の検証窓を開くため、単独で実行"]
    fn tag_confirmation_rechecks_members_changed_in_another_window() {
        use crate::gui::{
            profile::{Saved, Workspace},
            window_options, window_test,
        };
        use gpui::AppContext;
        use std::time::Instant;
        window_test::desktop(async |cx| {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join("資料.txt");
            std::fs::write(&file, b"sample").unwrap();
            let shared = cx.new(|_| Workspace::default());
            let mut windows = Vec::new();
            for _ in 0..2 {
                let workspace = shared.clone();
                let window = cx
                    .open_window(window_options(), move |w, cx| {
                        cx.new(|cx| {
                            Explorer::new(
                                Saved::new(PathBuf::new()),
                                Instant::now(),
                                false,
                                workspace,
                                w,
                                cx,
                            )
                        })
                    })
                    .await
                    .unwrap();
                windows.push(window);
            }
            let pending = windows[0]
                .update(cx, |app, w, cx| {
                    let key = app.library.borrow_mut().find_or_create_tag("作業").unwrap();
                    let target = app.library.borrow().target(&key).unwrap();
                    app.sidebar_tags(Some(key), w, cx);
                    app.request_tag_removal(&target, cx);
                    assert!(app.panels.remove_tag.is_some());
                    target
                })
                .unwrap();
            windows[1]
                .update(cx, |app, _, cx| {
                    let target = app.library.borrow().target("作業").unwrap();
                    let result = target.toggle(&mut app.library.borrow_mut(), vec![file.clone()]);
                    app.tag_result(result, cx);
                })
                .unwrap();
            cx.background_executor()
                .timer(std::time::Duration::from_millis(110))
                .await;
            windows[0]
                .update(cx, |app, w, cx| {
                    app.request_tag_removal(&pending, cx);
                    assert!(app.panels.remove_tag.is_none());
                    assert!(app.panels.note.is_some());
                    assert_eq!(
                        app.library.borrow().tags["作業"].as_slice(),
                        std::slice::from_ref(&file)
                    );
                    let used = app.library.borrow().target("作業").unwrap();
                    app.request_tag_removal(&used, cx);
                    assert!(app.panels.remove_tag.is_none());
                    used.toggle(&mut app.library.borrow_mut(), vec![file.clone()])
                        .unwrap();
                    let empty = app.library.borrow().target("作業").unwrap();
                    app.request_tag_removal(&empty, cx);
                    assert!(app.panels.remove_tag.is_some());
                    app.request_tag_removal(&empty, cx);
                    assert!(!app.library.borrow().tags.contains_key("作業"));
                    assert_eq!(std::fs::read(&file).unwrap(), b"sample");
                    w.remove_window();
                })
                .unwrap();
            windows[1].update(cx, |_, w, _| w.remove_window()).unwrap();
        });
    }

    #[test]
    #[ignore = "対話デスクトップで GPUI の検証窓を開くため、単独で実行"]
    fn folder_menu_pins_and_opens_the_child_and_keeps_the_parent_in_place() {
        use crate::gui::{
            profile::{Saved, Workspace},
            window_options, window_test,
        };
        use gpui::AppContext;
        use std::time::{Duration, Instant};
        window_test::desktop(async |cx| {
            let temp = tempfile::tempdir().unwrap();
            let base = temp.path().to_owned();
            let child = base.join("子フォルダー");
            std::fs::create_dir(&child).unwrap();
            std::fs::write(child.join("中身.txt"), b"sample").unwrap();
            let workspace = cx.new(|_| Workspace::default());
            let path = base.clone();
            let parent = cx
                .open_window(window_options(), move |w, cx| {
                    cx.new(|cx| {
                        let mut saved = Saved::new(path);
                        let tab = &mut saved.pages[0].tab;
                        let load = tab.request(Action::Refresh).unwrap().run();
                        assert!(tab.apply(load));
                        let mut root =
                            Explorer::new(saved, Instant::now(), false, workspace, w, cx);
                        root.setup_appearance(&serde_json::Value::Null);
                        root
                    })
                })
                .await
                .unwrap();
            parent
                .update(cx, |root, w, cx| {
                    for row in [Some(0), Some(0), None] {
                        root.file_menu(row, Point::default(), w, cx);
                        let actions = root.actions(row.is_none(), None);
                        assert!(actions.iter().any(|(_, cmd)| matches!(cmd, Run::Terminal)));
                        assert!(actions.iter().any(|(_, cmd)| matches!(cmd, Run::Pin)));
                        assert!(
                            actions
                                .iter()
                                .any(|(_, cmd)| matches!(cmd, Run::PinToStart))
                        );
                        assert!(!actions.iter().any(|(_, cmd)| matches!(cmd, Run::OpenWith)));
                        root.execute(Run::Pin, w, cx);
                    }
                    let pinned: Vec<_> = root
                        .library
                        .borrow()
                        .favorites
                        .iter()
                        .filter(|f| f.2)
                        .map(|f| f.0.clone())
                        .collect();
                    assert_eq!(pinned, [child.clone(), base.clone()]);
                    root.file_menu(Some(0), Point::default(), w, cx);
                    assert!(
                        root.actions(false, None)
                            .iter()
                            .any(|(_, cmd)| matches!(cmd, Run::Window))
                    );
                    root.execute(Run::Window, w, cx);
                })
                .unwrap();
            for _ in 0..100 {
                cx.background_executor()
                    .timer(Duration::from_millis(30))
                    .await;
                if let Some(other) = cx.update(|cx| {
                    cx.windows()
                        .into_iter()
                        .find(|w| *w != parent.into())
                        .and_then(|w| w.downcast::<Explorer>())
                }) && other
                    .read_with(cx, |pane, _| {
                        pane.tab().path() == child
                            && pane.tab().entry(0).is_some_and(|e| e.name == "中身.txt")
                    })
                    .unwrap()
                {
                    assert!(
                        parent
                            .read_with(cx, |pane, _| pane.tab().path() == base)
                            .unwrap()
                    );
                    other.update(cx, |_, w, _| w.remove_window()).unwrap();
                    parent.update(cx, |_, w, _| w.remove_window()).unwrap();
                    return;
                }
            }
            panic!("新しいウィンドウに子フォルダーの内容が表示されません");
        });
    }

    #[test]
    fn home_recent_sections_have_independent_limits_and_keep_hidden_items() {
        let mut lib = super::super::profile::Library::default();
        lib.recent
            .extend((0..12).map(|n| PathBuf::from(format!(r"C:\資料{n}"))));
        lib.files
            .extend((0..12).map(|n| PathBuf::from(format!(r"C:\文書{n}.txt"))));
        let mut general = super::super::general::General::default();
        general.set_recent_folders(3);
        let [(_, folders), (_, files)] = recent_sections(&general, &lib);
        assert_eq!(folders, &lib.recent[..3]);
        assert_eq!(files, &lib.files[..10]);
        general.quick = false;
        assert!(recent_sections(&general, &lib)[0].1.is_empty());
        assert_eq!(recent_sections(&general, &lib)[1].1.len(), 10);
        general.quick = true;
        general.recent = false;
        general.set_recent_folders(10);
        let [(_, folders), (_, files)] = recent_sections(&general, &lib);
        assert_eq!(folders, &lib.recent[..10]);
        assert!(files.is_empty());
        assert_eq!((lib.recent.len(), lib.files.len()), (12, 12));
    }
}
