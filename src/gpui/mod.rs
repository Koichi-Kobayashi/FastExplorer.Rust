//! GPUI 内の 1 ペインを表す。左右の履歴、選択、非同期ジョブを独立して管理する。

mod address;
mod background;
mod columns;
mod dnd;
mod general;
mod grouping;
mod input;
mod listing;
mod model;
pub(crate) use model::watch;
mod operations;
mod packing;
mod panels;
mod prefix;
mod preview;
mod probe;
mod profile;
mod scrollbar;
#[path = "../type_ahead/search.rs"]
mod search;
mod sidebar;
mod special;
mod split;
mod tabs;
mod toolbar;
mod view;
mod window;

use fast_explorer::shell::{self, Operation, Place};
use gpui::{
    App, Application, Context, Entity, FocusHandle, Focusable, KeyDownEvent, ScrollStrategy, Task,
    TitlebarOptions, UniformListScrollHandle, Window, WindowOptions, prelude::*, px, size,
};
use input::{InputEvent, TextInput};
use model::{Action, Outcome, Tab};
use std::{path::PathBuf, rc::Rc, sync::Arc, time::Instant};

struct Page {
    list_style: columns::TabStyle,
    tab: Tab,
    scroll: UniformListScrollHandle,
    restore_y: f32,
}
impl Page {
    // 行単位に丸めると末尾の行が再起動後に見切れる。保存した DIP をそのまま復元し、
    // 一覧の長さが変わった場合の上限判定はレイアウト後の uniform_list に任せる。
    fn restore_scroll(&mut self) {
        if self.restore_y > 0. {
            let handle = &self.scroll.0.borrow().base_handle;
            handle.set_offset(gpui::point(handle.offset().x, px(-self.restore_y)));
            self.restore_y = 0.;
        }
    }

    fn new(id: u64, path: PathBuf) -> Self {
        Self {
            tab: Tab::new(id, path),
            list_style: Default::default(),
            scroll: UniformListScrollHandle::new(),
            restore_y: 0.,
        }
    }
}

struct Explorer {
    tree: sidebar::Tree,
    toolbar: toolbar::State,
    folded_home: [bool; 5],

    identity: crate::window_identity::Identity,
    background: background::Background,
    general: general::General,
    gesture: general::Gesture,
    watch: model::watch::Watch,
    packing: packing::Packing,
    special: special::Special,
    preview: preview::Preview,
    tab_ui: tabs::TabUi,
    ops: operations::Operations,
    layout: split::Layout,
    columns: columns::Columns,
    profile: profile::Profile,
    library: Rc<std::cell::RefCell<profile::Library>>,
    workspace: Entity<profile::Workspace>,
    _workspace_subscription: gpui::Subscription,
    scheme: crate::preferences::colors::Scheme,
    panels: panels::Panels,
    window: gpui::AnyWindowHandle,
    pages: Vec<Page>,
    active: usize,
    next_id: u64,
    focus: FocusHandle,
    address: Entity<TextInput>,
    completion: address::Completion,
    filter: Entity<TextInput>,
    editing: bool,
    sidebar: bool,
    vertical: bool,
    dragging: Option<(f32, f32, f32)>,
    dark: Option<bool>,
    places: Vec<Place>,
    drives: Vec<Place>,
    icons: listing::Icons,
    logo: Arc<gpui::Image>,
    probe: Option<probe::Probe>,
}

impl Explorer {
    fn new(
        saved: profile::Saved,
        start: Instant,
        secondary: bool,
        workspace: Entity<profile::Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let library = workspace.read(cx).library.clone();
        // 読み込み完了時だけ、残っているすべてのペインにタグを反映する。
        let workspace_subscription = cx.observe(&workspace, |_, _, cx| cx.notify());
        let focus = cx.focus_handle();
        if !secondary {
            window.focus(&focus, cx);
        }
        cx.on_focus_in(&focus, window, |this, window, cx| {
            if this.layout.secondary {
                cx.emit(split::Event::Focus);
            } else if this.focus.is_focused(window) {
                this.layout.right_active = false;
            }
        })
        .detach();
        let address = cx.new(TextInput::new);
        let filter = cx.new(|cx| TextInput::with_placeholder("この一覧を絞り込む", cx));
        if !secondary {
            for handle in [
                focus.clone(),
                address.read(cx).focus_handle(cx),
                filter.read(cx).focus_handle(cx),
            ] {
                cx.on_focus(&handle, window, |this, _, cx| {
                    if this.layout.right_active {
                        this.layout.right_active = false;
                        cx.notify();
                    }
                })
                .detach();
            }
        }
        cx.on_blur(&address.read(cx).focus_handle(cx), window, |this, _, cx| {
            if this.editing {
                this.completion.clear();
                this.editing = false;
                cx.notify();
            }
        })
        .detach();
        cx.subscribe_in(&address, window, |this, field, event, window, cx| {
            match event {
                InputEvent::Changed => {
                    this.suggest(field.read(cx).text().to_owned(), cx);
                    return;
                }
                InputEvent::Submit => {
                    let value = field.read(cx).text().to_owned();
                    this.submit_path(&value, cx);
                }
                InputEvent::Cancel => this.completion.clear(),
            }
            this.focus_list(window, cx);
        })
        .detach();
        cx.subscribe_in(
            &filter,
            window,
            |this, field, event, window, cx| match event {
                InputEvent::Changed => {
                    this.go(Action::Filter(field.read(cx).text().to_owned()), cx)
                }
                InputEvent::Cancel => {
                    field.update(cx, |field, cx| field.set_text(String::new(), cx));
                    this.go(Action::Filter(String::new()), cx);
                    this.focus_list(window, cx);
                }
                InputEvent::Submit => this.focus_list(window, cx),
            },
        )
        .detach();
        // 接続に時間が掛かるドライブがあっても、既知フォルダーと一覧を先に表示できる。
        for drives in [false, true] {
            let task = cx.background_spawn(async move {
                if drives {
                    shell::drives()
                } else {
                    shell::places()
                }
            });
            cx.spawn(async move |this, cx| {
                let items = task.await;
                let _ = this.update(cx, |this, cx| {
                    if drives {
                        this.drives = items;
                    } else {
                        this.places = items;
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        let mut app = Self {
            tree: Default::default(),
            toolbar: Default::default(),
            folded_home: [false; 5],

            identity: Default::default(),
            background: Default::default(),
            general: Default::default(),
            gesture: Default::default(),
            watch: Default::default(),
            window: window.window_handle(),
            tab_ui: tabs::TabUi::new(saved.pages[saved.active].tab.id),
            ops: operations::Operations::new(window, cx),
            scheme: Default::default(),
            panels: panels::Panels::new(window, cx),
            profile: profile::Profile::empty(),
            layout: split::Layout {
                secondary,
                ..Default::default()
            },
            columns: Default::default(),
            packing: Default::default(),
            special: Default::default(),
            preview: Default::default(),
            library,
            workspace,
            _workspace_subscription: workspace_subscription,
            next_id: saved.pages.len() as u64 + 1,
            pages: saved.pages,
            active: saved.active,
            focus,
            address,
            completion: Default::default(),
            filter,
            editing: false,
            sidebar: true,
            vertical: true,
            dark: None,
            dragging: None,
            places: vec![],
            drives: vec![],
            icons: Default::default(),
            logo: Arc::new(gpui::Image::from_bytes(
                gpui::ImageFormat::Png,
                include_bytes!("../../assets/icon-64.png").to_vec(),
            )),
            probe: if secondary {
                None
            } else {
                probe::Probe::new(start, window, cx)
            },
        };
        app.tab_ui.groups = saved.groups;
        app.reset_tabs();
        app.filter
            .update(cx, |input, cx| input.set_text(app.tab().filter.clone(), cx));
        app
    }

    fn tab(&self) -> &Tab {
        &self.pages[self.active].tab
    }
    fn dialog_open(&self) -> bool {
        self.ops.modal()
            || self.packing.modal()
            || self.panels.blocks_refresh()
            || self.special.confirming()
    }

    fn focus_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.panels.prefix.reset();
        self.editing = false;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn edit(&mut self, address: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.completion.clear();
        self.editing = address;
        let field = if address { &self.address } else { &self.filter };
        field.update(cx, |field, cx| {
            if address {
                field.set_text(self.tab().path().to_string_lossy().into_owned(), cx);
            }
            field.select_all(cx);
            window.focus(&field.focus_handle(cx), cx);
        });
        cx.notify();
    }

    fn receive(task: Task<Outcome>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let outcome = task.await;
            let id = outcome.id;
            let reveal = outcome.reveal;
            let _ = this.update(cx, |app, cx| {
                let Some(page) = app.pages.iter_mut().find(|p| p.tab.id == id) else {
                    return;
                };
                if !page.tab.apply(outcome) {
                    return;
                }
                if page.tab.error.is_none() {
                    if let Some(row) = reveal {
                        page.scroll.scroll_to_item(
                            page.tab.line(row) / app.columns.items_per_row(),
                            ScrollStrategy::Nearest,
                        );
                        page.restore_y = 0.;
                    } else {
                        page.restore_scroll();
                    }
                    let handle = app.window;
                    let weak = cx.weak_entity();
                    cx.defer(move |cx| {
                        let _ = handle.update(cx, |_, window, cx| {
                            let _ =
                                weak.update(cx, |this, cx| this.operation_loaded(id, window, cx));
                        });
                    });
                    if app.tab().id == id {
                        profile::Library::remember(
                            &mut app.library.borrow_mut().recent,
                            app.tab().path().to_owned(),
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn go(&mut self, action: Action, cx: &mut Context<Self>) {
        if !matches!(action, Action::Refresh)
            && (self.ops.modal() || self.packing.modal() || self.special.confirming())
        {
            return;
        }
        self.completion.clear();
        if self.redirect_locked(&action, cx) {
            return;
        }
        self.panels.clear_transient();
        if matches!(action, Action::Refresh) {
            self.special.reset();
        }
        let page = &mut self.pages[self.active];
        let keep_position = matches!(action, Action::Refresh | Action::Fold(_));
        let home = page.tab.history.is_home();
        let job = page.tab.request(action);
        if !keep_position
            && (job.is_some()
                || home != page.tab.history.is_home()
                || page.tab.history.special().is_some())
        {
            page.scroll = UniformListScrollHandle::new();
        }
        if let Some(job) = job {
            let job = job
                .with_folder_order(self.general.explorer_order)
                .with_tags(&self.library.borrow());
            Self::receive(cx.background_spawn(async move { job.run() }), cx);
        }
        cx.notify();
    }

    fn open(&mut self, row: usize, new_tab: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.tab().entry(row) else {
            return;
        };
        let path = self.tab().path().join(&entry.name);
        if entry.directory {
            if new_tab {
                self.add(path, window, cx);
            } else {
                self.go(Action::Visit(path), cx);
            }
        } else {
            profile::Library::remember(&mut self.library.borrow_mut().files, path.clone());
            self.run_shell(Operation::Open(path), cx);
        }
    }

    fn run_shell(&self, op: Operation, cx: &mut Context<Self>) {
        let id = self.tab().id;
        let job = cx.background_spawn(async move { op.run() });
        cx.spawn(async move |this, cx| {
            if let Err(message) = job.await {
                let _ = this.update(cx, |this, cx| {
                    if let Some(page) = this.pages.iter_mut().find(|p| p.tab.id == id) {
                        page.tab.error = Some(message);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // 右側は左側の子 Entity。右のダイアログやテキスト欄のキーを左で再処理しない。
        if self.layout.shown
            && self
                .layout
                .right
                .as_ref()
                .is_some_and(|right| right.read(cx).focus.contains_focused(window, cx))
        {
            return;
        }
        let key = event.keystroke.key.as_str();
        let m = event.keystroke.modifiers;
        if key == "escape" && cx.stop_active_drag(window) {
            cx.stop_propagation();
            return;
        }
        if self.focus.is_focused(window) && !self.dialog_open() && self.prefix_key(event, cx) {
            cx.stop_propagation();
            return;
        }
        if self.sidebar_key(event, cx)
            || self.toolbar_key(event, cx)
            || self.address_key(event, window, cx)
            || self.archive_key(event, window, cx)
            || (self.ops.modal() && self.operation_key(event, window, cx))
            || self.panel_key(event, window, cx)
            || self.tab_key(event, window, cx)
            || self.special_key(event, window, cx)
            || self.operation_key(event, window, cx)
        {
            return;
        }
        if key == "escape" && self.columns.dismiss() {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // Ctrl+A や左右キーは編集中の IME / テキスト欄を優先する。
        let global = m.control && matches!(key, "t" | "w" | "tab" | "l" | "f");
        if !global && !self.focus.is_focused(window) {
            return;
        }
        match key {
            "f6" => self.switch_pane(window, cx),
            "f3" => self.split(window, cx),
            "0" if m.control => self.columns.zoom(0),
            "=" | "+" if m.control => self.columns.zoom(10),
            "-" if m.control => self.columns.zoom(-10),
            "p" if m.alt => self.preview.toggle(cx),
            "d" if m.control => self.favorite(false, cx),
            "," if m.control => self.settings(window, cx),
            "t" if m.control => self.add(PathBuf::new(), window, cx),
            "w" if m.control => self.close(self.active, window, cx),
            "tab" if m.control => {
                let n = self.pages.len();
                let step = if m.shift { n - 1 } else { 1 };
                self.activate((self.active + step) % n, window, cx);
            }
            "l" if m.control => self.edit(true, window, cx),
            "d" if m.alt => self.edit(true, window, cx),
            "f" if m.control && !self.tab().history.is_home() => self.edit(false, window, cx),
            "h" if m.control => self.go(Action::ToggleHidden, cx),
            "left" if m.alt => self.go(Action::Back, cx),
            "right" if m.alt => self.go(Action::Forward, cx),
            "up" if m.alt => self.go(Action::Up, cx),
            "backspace" if !m.alt && !m.control && !m.shift => {
                if let Some(action) = self.tab().backspace() {
                    self.go(action, cx);
                }
            }
            "f5" => self.go(Action::Refresh, cx),
            "enter" => {
                if let Some(i) = self.tab().cursor {
                    self.open(i, m.control, window, cx);
                }
            }
            "a" if m.control => self.pages[self.active].tab.select_all(),
            "escape" => self.pages[self.active].tab.clear_selection(),
            "home" | "end" | "up" | "down" | "left" | "right" | "pageup" | "pagedown"
                if self.tab().len() > 0 =>
            {
                let step = self.columns.items_per_row();
                let page = &mut self.pages[self.active];
                let last = page.tab.len() - 1;
                let cur = page.tab.cursor.unwrap_or(0);
                let count = (f32::from(page.scroll.0.borrow().base_handle.bounds().size.height)
                    / self.columns.row_height())
                .floor() as usize
                    * self.columns.items_per_row();
                let row = match key {
                    "home" => 0,
                    "end" => last,
                    "up" => cur.saturating_sub(step),
                    "left" => cur.saturating_sub(1),
                    "down" => page.tab.cursor.map_or(0, |i| (i + step).min(last)),
                    "pageup" => cur.saturating_sub(count),
                    "pagedown" => (cur + count).min(last),
                    _ => page.tab.cursor.map_or(0, |i| (i + 1).min(last)),
                };
                page.tab.select(row, false, m.shift);
                page.scroll.scroll_to_item(
                    page.tab.line(row) / self.columns.items_per_row(),
                    ScrollStrategy::Nearest,
                );
            }
            _ => {
                if self.prefix_search(event, cx) {
                    cx.stop_propagation();
                }
                return;
            }
        }
        self.panels.prefix.reset();
        cx.stop_propagation();
        cx.notify();
    }
}

// GUI サブシステムの exe では標準エラー出力が見えないため、描画環境の初期化失敗を通知する。
fn startup_error(message: String) {
    use windows::{
        Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW},
        core::{HSTRING, w},
    };
    if let Some(log) = std::env::var_os("FAST_EXPLORER_ERROR_LOG") {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
        {
            let _ = writeln!(file, "{message}");
            return;
        }
    }
    // 文字列は同期呼び出しが戻るまで有効。
    unsafe {
        let _ = MessageBoxW(
            None,
            &HSTRING::from(message),
            w!("Fast Explorer (GPUI)"),
            MB_OK | MB_ICONERROR,
        );
    }
}

fn window_options() -> WindowOptions {
    WindowOptions {
        window_min_size: Some(size(px(770.), px(440.))),
        titlebar: Some(TitlebarOptions {
            title: Some("Fast Explorer (GPUI)".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        ..Default::default()
    }
}

pub(super) fn run() {
    let start = Instant::now();
    let mut args = std::env::args_os().skip(1);
    let arg = args.next();
    let child = arg.as_deref() == Some(std::ffi::OsStr::new("--new-window"));
    // 別ウィンドウでも仮想パスを作業フォルダー配下の実パスに変換しない。
    let initial = if child { args.next() } else { arg }.and_then(|path| {
        let path = PathBuf::from(path);
        if fast_explorer::navigation::virtual_place(&path).is_some() {
            Some(path)
        } else {
            std::path::absolute(path).ok()
        }
    });
    let mut profile = profile::Profile::load();
    let restore = initial.is_none() && !child;
    let split = restore && profile::flag(&profile.data["IsSplitPaneEnabled"], false);
    let mut saved = if restore {
        profile::Saved::load(&profile.data, if split { "LeftPane" } else { "" })
            .or_else(|| profile::Saved::load(&profile.data, ""))
            .unwrap_or_else(|| profile::Saved::new(PathBuf::new()))
    } else {
        profile::Saved::new(initial.unwrap_or_default())
    };
    if !restore {
        profile.detach();
    }
    // 描画環境の初期化と最初のアクティブタブの列挙を重ねる。
    let tags = (saved.pages[saved.active].tab.sort.column == fast_explorer::entries::Column::Tags)
        .then(|| profile::Library::load(&profile.data));
    let first = saved.pages[saved.active]
        .tab
        .request(Action::Refresh)
        .and_then(|job| {
            let job = job.with_folder_order(general::General::explorer_order(&profile.data));
            let job = if let Some(lib) = &tags {
                job.with_tags(lib)
            } else {
                job
            };
            let failure = job.failure();
            std::thread::Builder::new()
                .spawn(move || job.run())
                .ok()
                .map(|worker| (worker, failure))
        });
    let platform = match gpui_platform_windows::WindowsPlatform::new(false) {
        Ok(platform) => platform,
        Err(error) => {
            startup_error(format!("描画環境を初期化できませんでした。\n{error:#}"));
            return;
        }
    };
    Application::with_platform(Rc::new(platform)).run(move |cx: &mut App| {
        input::bind(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let (bounds, display_id) = profile.bounds(cx);
        let options = WindowOptions {
            display_id,
            window_bounds: Some(bounds),
            ..window_options()
        };
        let opening = cx.open_window(options, move |window, cx| {
            cx.new(|cx| {
                let library = tags.unwrap_or_else(|| profile::Library::load(&profile.data));
                let workspace = cx.new(|cx| profile::Workspace::new(library, cx));
                let mut app = Explorer::new(saved, start, false, workspace, window, cx);
                app.setup_appearance(&profile.data);
                app.profile = profile;
                app.import_shared_tags(cx);
                app.install_window(window, cx);
                if split {
                    app.split(window, cx);
                    if profile::flag(&app.profile.data["RightActive"], false) {
                        app.switch_pane(window, cx);
                    }
                }
                cx.on_release(|this, cx| {
                    if let Err(e) = this.capture_session(cx) {
                        startup_error(format!(
                            "GPUI 版の設定を保存できませんでした。既存ファイルはそのままです。\n{e}"
                        ));
                    }
                })
                .detach();
                if let Some((worker, failure)) = first {
                    Explorer::receive(
                        cx.background_spawn(async move { worker.join().unwrap_or(failure) }),
                        cx,
                    );
                } else if app.tab().loading {
                    app.go(Action::Refresh, cx);
                }
                app
            })
        });
        cx.spawn(async move |cx| match opening.await {
            Ok(_) => cx.update(|cx| cx.activate(true)),
            Err(error) => {
                startup_error(format!("ウィンドウを作成できませんでした。\n{error:#}"));
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
}
