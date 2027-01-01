//! ペイン内のメニュー、設定、コマンド、タグとお気に入り。表示のたびにディスクを読まない。
#[path = "commands.rs"]
mod commands;
#[path = "menu.rs"]
mod menu;
use super::{
    Explorer,
    input::{InputEvent, TextInput},
    model::Action,
    operations::Command,
    view::{Palette, button, glyph},
};
use crate::{
    archive::Mode,
    language::{Language, tr},
    preferences::colors::COLORS,
};
use fast_explorer::{
    navigation,
    shell::{self, Operation},
};
use gpui::{
    AnyElement, Context, Div, Entity, Focusable, KeyDownEvent, MouseButton, Pixels, Point,
    Stateful, Window, anchored, deferred, div, prelude::*, px, rgb, rgba,
};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq)]
enum Panel {
    Menu(Point<Pixels>, bool),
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
            Self::Menu(..) => "操作",
        })
    }
}

pub struct Panels {
    section: usize,
    rename_tag: Option<String>,
    remove_tag: Option<String>,
    slash: commands::State,
    current: Option<Panel>,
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
        let search = cx.new(TextInput::new);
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
                                if !this.library.borrow_mut().rename_tag(&old, &text) {
                                    this.panels.note = Some("同じ名前のタグがあります".into());
                                    this.panels.rename_tag = Some(old);
                                } else {
                                    this.panels.note = None;
                                    this.panels.tag =
                                        Some(if this.library.borrow().tags.contains_key(&old) {
                                            old
                                        } else {
                                            text
                                        });
                                    field.update(cx, |input, cx| input.set_text(String::new(), cx));
                                }
                                this.sync_appearance(cx);
                                return;
                            }
                            let paths = this.selected_paths();
                            let mut library = this.library.borrow_mut();
                            let key = library
                                .tags
                                .keys()
                                .find(|s| library.tag_label(s) == text)
                                .cloned()
                                .unwrap_or(text);
                            let tagged = std::sync::Arc::make_mut(
                                library.tags.entry(key.clone()).or_default(),
                            );
                            for path in paths {
                                if !tagged.contains(&path) {
                                    tagged.push(path)
                                }
                            }
                            this.panels.tag = Some(key);
                            field.update(cx, |input, cx| input.set_text(String::new(), cx));
                            drop(library);
                            this.sync_appearance(cx);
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
            section: 0,
            rename_tag: None,
            remove_tag: None,
            slash: Default::default(),
            current: None,
            search,
            note: None,
            tag: None,
            prefix: Default::default(),
        }
    }
    pub fn clear_transient(&mut self) {
        self.note = None;
        self.prefix.reset();
        self.current = None;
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

impl Explorer {
    pub fn row_tags(&self, i: usize) -> String {
        let lib = self.library.borrow();
        if lib.tags.is_empty() {
            return String::new();
        }
        let Some(entry) = self.tab().entry(i) else {
            return String::new();
        };
        let path = self.tab().path().join(&entry.name);
        lib.tags
            .iter()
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
        let path = self.tab().path();
        if !path.is_absolute() {
            return;
        }
        let mut lib = self.library.borrow_mut();
        if let Some(i) = lib.favorites.iter().position(|v| v.0 == path) {
            if pin {
                lib.favorites[i].2 = !lib.favorites[i].2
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
        for (n, (title, paths)) in [
            ("最近使用したフォルダー", &lib.recent),
            ("最近使用したファイル", &lib.files),
        ]
        .into_iter()
        .enumerate()
        {
            if paths.is_empty() || (n == 1 && !self.general.recent) {
                continue;
            }
            section = section.child(self.home_header(3 + n, title, p, cx));
            if self.folded_home[3 + n] {
                continue;
            }
            for (i, path) in paths.iter().take(10).enumerate() {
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
        self.panels.current = Some(panel);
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
    pub fn settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_panel(Panel::Settings, window, cx)
    }
    pub fn commands_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_panel(Panel::Commands, window, cx)
    }
    fn close_panel(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.panels.current = None;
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
        self.show_panel(Panel::Menu(position, row.is_none()), window, cx);
        cx.stop_propagation();
    }
    fn actions(&self, blank: bool, palette: Option<Palette>) -> Vec<(&'static str, Run)> {
        use Command::*;
        use Run::*;
        let mut a = Vec::new();
        let n = self.tab().selection_count();
        if !blank && n > 0 {
            if n == 1 {
                a.extend([
                    ("開く", Open),
                    ("新しいタブで開く", OpenTab),
                    ("プログラムから開く", OpenWith),
                ]);
            }
            a.extend([
                ("切り取り", File(Cut)),
                ("コピー", File(Copy)),
                ("パスのコピー", File(CopyPath)),
                ("名前の変更", File(Rename)),
                ("タグ", Tags),
                ("ファイルの仕分け", File(SortFile)),
                ("ごみ箱に移動", File(Recycle)),
                ("完全に削除", File(DeletePermanently)),
                ("プロパティ", File(Properties)),
                ("ZIPに圧縮", Archive(Mode::Zip(6))),
                ("7zに圧縮", Archive(Mode::Seven(5))),
            ]);
            if self
                .tab()
                .cursor
                .and_then(|i| self.tab().entry(i))
                .is_some_and(|e| {
                    !e.directory
                        && crate::archive::archive_path(std::path::Path::new(&e.name))
                            .extension()
                            .is_some_and(|v| {
                                v.eq_ignore_ascii_case("zip") || v.eq_ignore_ascii_case("7z")
                            })
                })
            {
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
            ("新しいテキストファイル", File(NewFile)),
            ("元に戻す", File(Undo)),
            ("やり直し", File(Redo)),
            ("ショートカットの作成", NewShortcut),
            ("ショートカットの貼り付け", PasteShortcut),
            ("ターミナルで開く", Terminal),
            ("お気に入り", Favorite),
            ("ピン留め", Pin),
            ("表示切替", Grid),
            ("プレビュー", Preview),
            ("更新", Refresh),
            ("左右分割", Split),
            ("新しいウィンドウ", Window),
            ("ホーム", Home),
            ("設定", Settings),
        ]);
        a.retain(|(_, cmd)| match cmd {
            File(c) => self.can_operate(*c),
            OpenTab => self
                .tab()
                .cursor
                .and_then(|i| self.tab().entry(i))
                .is_some_and(|e| e.directory),
            Terminal | NewShortcut | PasteShortcut | Favorite | Pin => {
                self.tab().history.current().is_some()
            }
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
                    a.push(("Shell extensions", Shell(background, Some(p))));
                }
                if self.general.legacy {
                    a.push(("その他のオプションを表示", Shell(background, None)));
                }
            }
        }
        a.into_iter().map(|(name, cmd)| (tr(name), cmd)).collect()
    }
    fn execute(&mut self, cmd: Run, w: &mut Window, cx: &mut Context<Self>) {
        self.close_panel(w, cx);
        match cmd {
            Run::Shell(blank, palette) => self.shell_menu(blank, palette, w, cx),
            Run::File(c) => self.operation(c, w, cx),
            Run::Archive(mode) => self.start_archive(mode, w, cx),
            Run::Terminal => self.run_shell(Operation::Terminal(self.tab().path().to_owned()), cx),
            Run::Open | Run::OpenTab => {
                if let Some(i) = self.tab().cursor {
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
            Run::OpenWith | Run::NewShortcut | Run::PasteShortcut => {
                let paths = self.selected_paths();
                let dir = self.tab().path().to_owned();
                let owner = shell::picker::Owner::current();
                let job = cx.background_spawn(async move {
                    match cmd {
                        Run::OpenWith => shell::menu::Command::OpenWith
                            .run(&paths)
                            .map_err(|e| e.to_string()),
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
                        } else if !matches!(cmd, Run::OpenWith) {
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

    fn edit_library(&self, panel: Panel, p: Palette, cx: &mut Context<Self>) -> Div {
        let lib = self.library.borrow();
        let mut body = div().flex().flex_col().gap(px(4.));
        let text = self.panels.search.read(cx).text().to_lowercase();
        if panel == Panel::Favorites {
            for (i, (path, name, pinned)) in lib.favorites.iter().enumerate() {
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
            for (i, (name, paths)) in lib.tags.iter().enumerate() {
                let label = lib.tag_label(name);
                if self.panels.rename_tag.is_none()
                    && !name.to_lowercase().contains(&text)
                    && !label.to_lowercase().contains(&text)
                {
                    continue;
                }
                let tag = name.clone();
                let key = name.clone();
                let color_key = name.clone();
                let color = lib.tag_color(name);
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .child(
                            button(("tag-color", i), "\u{e8ec}", p)
                                .text_color(rgb(color))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let colors = super::profile::Library::COLORS;
                                    let next =
                                        (colors.iter().position(|v| *v == color).unwrap_or(0) + 1)
                                            % colors.len();
                                    this.library
                                        .borrow_mut()
                                        .tag_colors
                                        .insert(color_key.clone(), colors[next]);
                                    this.sync_appearance(cx);
                                })),
                        )
                        .child(
                            line(i, format!("{}  ({})", label, paths.len()), p)
                                .flex_1()
                                .when(self.panels.tag.as_ref() == Some(name), |d| {
                                    d.bg(rgb(p.select))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.panels.tag = Some(tag.clone());
                                    cx.notify()
                                })),
                        )
                        .child(
                            button(("tag-apply", i), "\u{e710}", p).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let paths = this.selected_paths();
                                    let mut lib = this.library.borrow_mut();
                                    let members = std::sync::Arc::make_mut(
                                        lib.tags.entry(key.clone()).or_default(),
                                    );
                                    let remove = paths.iter().all(|v| members.contains(v));
                                    for path in paths {
                                        if remove {
                                            members.retain(|v| v != &path)
                                        } else if !members.contains(&path) {
                                            members.push(path)
                                        }
                                    }
                                    drop(lib);
                                    this.sync_appearance(cx)
                                },
                            )),
                        ),
                );
                if self.panels.tag.as_ref() == Some(name) {
                    let old = name.clone();
                    let old_label = label.to_owned();
                    let remove = name.clone();
                    let confirm = self.panels.remove_tag.as_ref() == Some(name);
                    body = body.child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(line(21000 + i, tr("名前の変更"), p).on_click(cx.listener(
                                move |this, _, w, cx| {
                                    this.panels.rename_tag = Some(old.clone());
                                    this.panels.remove_tag = None;
                                    this.panels.search.update(cx, |field, cx| {
                                        field.set_text(old_label.clone(), cx);
                                        field.select_all(cx);
                                        w.focus(&field.focus_handle(cx), cx);
                                    });
                                    cx.notify();
                                },
                            )))
                            .child(
                                line(
                                    25000 + i,
                                    if confirm {
                                        "タグだけを削除します。もう一度押して確定"
                                    } else {
                                        "タグを削除"
                                    },
                                    p,
                                )
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        if confirm {
                                            let mut lib = this.library.borrow_mut();
                                            lib.tags.remove(&remove);
                                            lib.tag_colors.remove(&remove);
                                            lib.tag_labels.remove(&remove);
                                            drop(lib);
                                            this.panels.tag = None;
                                            this.panels.remove_tag = None;
                                            this.sync_appearance(cx);
                                        } else {
                                            this.panels.remove_tag = Some(remove.clone());
                                            cx.notify();
                                        }
                                    },
                                )),
                            ),
                    );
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
    fn settings_view(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        match self.panels.section {
            1 => return self.general_options(p, cx),
            2 => return self.list_options(p, cx),
            3 => return self.background_options(p, cx),
            4 => return self.toolbar_options(p, cx),
            5 => return self.menu_options(p, cx),
            _ => {}
        }
        let mut body = div().flex().flex_col().gap(px(10.)).child(tr("テーマ"));
        let mut choices = div().flex().gap(px(8.));
        for (i, (label, dark)) in [
            ("システムに合わせる", None),
            ("ライト", Some(false)),
            ("ダーク", Some(true)),
        ]
        .into_iter()
        .enumerate()
        {
            choices = choices.child(
                line(i, tr(label), p)
                    .when(self.dark == dark, |d| d.bg(rgb(p.select)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dark = dark;
                        this.sync_appearance(cx);
                    })),
            );
        }
        body = body.child(choices).child(tr("テーマカラー"));
        let mut colors = div().flex().flex_wrap().gap(px(6.));
        for (i, c) in COLORS.iter().copied().enumerate() {
            colors = colors.child(
                div()
                    .id(("color", i))
                    .cursor_pointer()
                    .size(px(28.))
                    .rounded(px(8.))
                    .bg(rgb(c.main.0))
                    .border_2()
                    .border_color(rgb(if self.scheme == c { p.accent } else { p.line }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.scheme = c;
                        this.sync_appearance(cx)
                    })),
            );
        }
        body = body
            .child(colors)
            .child(self.scheme.display_name())
            .child(tr("言語"));
        let mut langs = div().flex().flex_wrap().gap(px(4.));
        for (i, lang) in Language::all().enumerate() {
            langs = langs.child(
                line(100 + i, lang.name(), p)
                    .when(lang == crate::language::current(), |d| d.bg(rgb(p.select)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        lang.activate();
                        this.sync_appearance(cx);
                    })),
            );
        }
        body = body.child(langs);
        for (i, (label, panel)) in [
            ("お気に入り", Panel::Favorites),
            ("タグ", Panel::Tags),
            ("操作ガイド", Panel::Guide),
            ("更新履歴", Panel::Changes),
        ]
        .into_iter()
        .enumerate()
        {
            body = body.child(
                line(i + 500, tr(label), p)
                    .on_click(cx.listener(move |this, _, w, cx| this.show_panel(panel, w, cx))),
            );
        }
        body.child(format!(
            "Fast Explorer  {} · GPUI",
            env!("CARGO_PKG_VERSION")
        ))
    }
    pub fn panel_overlay(&self, p: Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let current = self.panels.current?;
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
            .id(("options", self.panels.section))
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
        if current == Panel::Settings {
            let mut row = div()
                .flex()
                .flex_none()
                .flex_wrap()
                .gap(px(5.))
                .pb(px(6.))
                .border_b_1()
                .border_color(rgb(p.line));
            for (i, label) in [
                "外観",
                "全般",
                "一覧とタブ",
                "背景画像",
                "操作バー",
                "右クリックメニュー",
            ]
            .into_iter()
            .enumerate()
            {
                row = row.child(
                    line(i + 9100, tr(label), p)
                        .when(self.panels.section == i, |d| {
                            d.bg(rgb(p.select)).text_color(rgb(p.accent))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.panels.section = i;
                            cx.notify();
                        })),
                );
            }
            panel = panel.child(row);
        }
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
            panel = panel.child(div().text_color(rgb(p.sub)).child(help)).child(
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
            Panel::Commands | Panel::Menu(..) => {
                let query = self.panels.search.read(cx).text().to_lowercase();
                for (i, (label, cmd)) in self
                    .actions(matches!(current, Panel::Menu(_, true)), Some(p))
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
            Panel::Settings => content = content.child(self.settings_view(p, cx)),
            Panel::Guide | Panel::Changes => {
                let doc = if current == Panel::Guide {
                    include_str!("../../docs/guide.md")
                } else {
                    include_str!("../../CHANGELOG.md")
                };
                for text in doc.lines().filter(|l| !l.is_empty()) {
                    content =
                        content.child(div().mb(px(5.)).child(text.trim_start_matches('#').trim()));
                }
            }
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
