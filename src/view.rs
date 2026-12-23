//! アプリの状態からWinUIの画面を組み立てる。
//! ボタン入力などはメッセージとして `app.rs` に送り、そこで状態を更新する。

use crate::{
    app::{Action, EditKind, Explorer, Message, Tab},
    context_menu, keyboard,
};
use fast_explorer::{
    entries::{Column, Entry, display_size, display_time},
    navigation::{Direction, breadcrumbs},
    shell::NewItem,
};
use std::{
    cell::Cell, fmt::Write, os::windows::ffi::OsStrExt, path::Path, rc::Rc, sync::Arc,
    time::Instant,
};
use windows_reactor::*;

// WPF版の標準密度。仮想行と余白の当たり判定で同じ高さを使う。
const ROW_HEIGHT: f64 = 24.0;
pub const INITIAL_WINDOW_WIDTH: f64 = 1160.0;
pub const INITIAL_WINDOW_HEIGHT: f64 = 760.0;
const PANE_WIDTH: f64 = 200.0;
const ROW_INSET: f64 = 6.0;
const SCROLLBAR_SPACE: f64 = 16.0;
const CLICK_SLOP: f64 = 4.0;
// WPF版の App.xaml.cs にある UpdateFileDetailsPalette の既定色。
// 背景、操作バー、列見出し、行の順に少しずつ明るくする。
#[derive(Clone, Copy)]
struct Palette {
    window: Color,
    bar: Color,
    header: Color,
    list: Color,
    stroke: Color,
    selection: Color,
}

impl Palette {
    fn for_scheme(scheme: ColorScheme) -> Self {
        match scheme {
            ColorScheme::Light => Self {
                window: Color::rgb(245, 245, 245),
                bar: Color::rgb(252, 252, 252),
                header: Color::rgb(253, 253, 253),
                list: Color::rgb(254, 254, 254),
                stroke: Color::rgb(224, 224, 224),
                selection: Color::argb(16, 0, 0, 0),
            },
            ColorScheme::Dark => Self {
                window: Color::rgb(30, 30, 30),
                bar: Color::rgb(37, 37, 38),
                header: Color::rgb(41, 41, 42),
                list: Color::rgb(46, 46, 47),
                stroke: Color::rgb(63, 63, 70),
                selection: Color::argb(25, 255, 255, 255),
            },
        }
    }
}

fn name_column_width(width: f64) -> f64 {
    let details_width: f64 = columns(width)[2..]
        .iter()
        .map(|value| match value {
            GridLength::Pixel(pixels) => *pixels,
            _ => 0.0,
        })
        .sum();
    (width - details_width + ROW_INSET).max(0.0)
}

fn columns(width: f64) -> [GridLength; 5] {
    let narrow = width < 710.0;
    [
        GridLength::Pixel(28.0),
        GridLength::Star(1.0),
        GridLength::Pixel(if narrow { 84.0 } else { 100.0 }),
        GridLength::Pixel(if narrow { 66.0 } else { 90.0 }),
        GridLength::Pixel(if narrow { 140.0 } else { 200.0 }),
    ]
}

const HEADERS: [(Column, &str); 4] = [
    (Column::Name, "名前"),
    (Column::Size, "サイズ"),
    (Column::Kind, "種類"),
    (Column::Modified, "更新日時"),
];
const COMMANDS: [(Action, &str, Symbol); 8] = [
    (Action::CopyPath, "現在のパスをコピー", Symbol::Link),
    (
        Action::Create(NewItem::Folder),
        "新しいフォルダー（Ctrl+N）",
        Symbol::NewFolder,
    ),
    (
        Action::Create(NewItem::TextFile),
        "新しいテキスト ドキュメント（Ctrl+Shift+N）",
        Symbol::Document,
    ),
    (Action::Copy, "コピー", Symbol::Copy),
    (Action::Cut, "切り取り", Symbol::Cut),
    (Action::Paste, "貼り付け", Symbol::Paste),
    (Action::Rename, "名前変更", Symbol::Edit),
    (Action::Recycle, "ごみ箱へ", Symbol::Delete),
];

// 高DPIでも同じ感覚で操作できるよう、画面の拡大率に依存しない座標で比較する。
pub(crate) fn same_click_area(first: (f64, f64), second: (f64, f64)) -> bool {
    (first.0 - second.0).abs() <= CLICK_SLOP && (first.1 - second.1).abs() <= CLICK_SLOP
}

/// タイトルバー、タブ、ナビゲーションペインを組み合わせてメイン画面を作る。
pub fn explorer(app: &Explorer, context: &mut ViewContext<Explorer>) -> View {
    context.on_color_scheme(context.callback(Message::Scheme));
    let colors = Palette::for_scheme(app.scheme);
    context.window_title("Fast Explorer");
    context.on_window_size(context.callback(Message::WindowSize));
    context.window_visuals(
        WindowVisuals::new()
            .client_size(INITIAL_WINDOW_WIDTH, INITIAL_WINDOW_HEIGHT)
            .constraints(WindowConstraints {
                min_width: Some(770.0),
                min_height: Some(440.0),
                ..Default::default()
            })
            .backdrop(WindowBackdrop::Mica),
    );

    let sender = context.sender();
    let probe = Rc::clone(&app.probe);
    context.use_effect("start", (), move || {
        let hook = keyboard::Hook::install(sender.clone());
        match &hook {
            Ok(hook) => {
                if let Some(error) = hook.mouse_error() {
                    probe.write(&format!("mouse_error,{error}"));
                }
            }
            Err(error) => probe.write(&format!("keyboard_error,{error}")),
        }
        let _ = sender.send(Message::Start);
        Some(Box::new(move || drop(hook)))
    });

    if let Some(id) = app.pending_tab {
        let sender = context.sender();
        context.use_effect("activate-new-tab", id, move || {
            // 新しいタブは、WinUIの一覧に追加された後で選択する。
            let _ = sender.send(Message::ActivateNewTab(id));
            None
        });
    }

    if let Some(edit) = &app.edit {
        let input = app.input.clone();
        context.use_effect("editor-focus", edit.id, move || {
            let _ = input.request_focus();
            None
        });
    }

    let tab = &app.tabs[app.active];
    if app.probe.path.is_some()
        && let Some((enumerate, sort)) = tab.timing
    {
        let probe = Rc::clone(&app.probe);
        let length = tab.entries.len();
        let id = tab.id;
        let revision = tab.order_revision;
        context.use_effect("list-published", (id, revision), move || {
            probe.write(&format!(
                "list_published,{id},{revision},{length},{:.3},{:.3},{:.3},{}",
                probe.start.elapsed().as_secs_f64() * 1000.0,
                enumerate.as_secs_f64() * 1000.0,
                sort.as_secs_f64() * 1000.0,
                probe.rows.get()
            ));
            None
        });
    }

    let tabs = TabView::new()
        .vertical_alignment(VerticalAlignment::Stretch)
        .selected_index(app.active)
        .is_add_tab_button_visible(true)
        .on_add_tab_button_click(context.message(Message::AddTab))
        .on_close_requested({
            let sender = context.sender();
            move |tag: String| {
                if let Ok(id) = tag.parse() {
                    let _ = sender.send(Message::CloseTab(id));
                }
            }
        })
        .on_selection_changed(context.callback(Message::Switch))
        .slots([SlotView::collection(
            TabViewSlot::TabItems,
            app.tabs.iter().map(|tab| {
                let path = tab
                    .pending_path
                    .as_deref()
                    .or_else(|| tab.history.current());
                let title = path.map_or_else(
                    || "ホーム".into(),
                    |path| {
                        path.file_name()
                            .unwrap_or(path.as_os_str())
                            .to_string_lossy()
                            .into_owned()
                    },
                );
                (
                    tab.id,
                    TabViewItem::new()
                        .header(title)
                        .tag(tab.id.to_string())
                        .is_closable(app.tabs.len() > 1)
                        .content(tab_content(app, tab, context)),
                )
            }),
        )]);
    let split = SplitView::new()
        .open_pane_length(PANE_WIDTH)
        .compact_pane_length(0.0)
        .display_mode(SplitViewDisplayMode::Inline)
        .is_pane_open(app.pane)
        .slots([
            SlotView::new(
                SplitViewSlot::Pane,
                Border::new()
                    .background(colors.window)
                    .border_brush(colors.stroke)
                    .border_thickness(Thickness::new(0.0, 0.0, 1.0, 0.0))
                    .content(sidebar(app, context)),
            ),
            SlotView::new(SplitViewSlot::Content, tabs),
        ]);
    Grid::new()
        .background(colors.window)
        .rows([GridLength::Auto, GridLength::Star(1.0)])
        .key_accelerators(KeyAccelerators::new([KeyAccelerator::new(
            AcceleratorKey::R,
            AcceleratorModifiers::Control,
            context.message(Message::Refresh),
        )]))
        .children((
            TitleBar::new()
                .title("Fast Explorer")
                .is_pane_toggle_button_visible(true)
                .on_pane_toggle_requested(context.message(Message::Pane(!app.pane))),
            Grid::new().grid_row(1).children((split,)),
        ))
}

fn tab_content(app: &Explorer, tab: &Tab, context: &ViewContext<Explorer>) -> View {
    let active = app.tabs[app.active].id == tab.id;
    let edit = app.edit.as_ref().filter(|_| active);
    let loc = tab
        .pending_path
        .as_deref()
        .or_else(|| tab.history.current());
    let (address, address_action) = address_controls(app, tab, loc, context);
    let colors = Palette::for_scheme(app.scheme);
    let address_bar = Grid::new()
        .margin(Thickness::xy(8.0, 4.0))
        .column_spacing(4.0)
        .columns([
            GridLength::Auto,
            GridLength::Star(1.0),
            GridLength::Auto,
            GridLength::Auto,
        ])
        .children((
            nav_button(
                "ホーム",
                Symbol::Home,
                0,
                !app.places.0.is_empty(),
                Message::Home,
                context,
            ),
            address,
            address_action,
            nav_button(
                "閉じたタブの履歴（直前のタブを復元するには Ctrl+Shift+T）",
                Symbol::Clock,
                3,
                app.can_restore(),
                Message::ClosedTabMenu,
                context,
            ),
        ));
    let selected = tab.selection.count(tab.order.visible.len());
    let commands =
        StackPanel::new()
            .grid_column(4)
            .orientation(Orientation::Horizontal)
            .spacing(2.0)
            .keyed_children(COMMANDS.into_iter().enumerate().map(
                |(i, (action, label, symbol))| {
                    let enabled = !app.busy
                        && app
                            .edit
                            .as_ref()
                            .is_none_or(|edit| matches!(edit.kind, EditKind::Filter))
                        && !tab.loading
                        && !tab.filtering()
                        && tab.history.current().is_some()
                        && match action {
                            Action::Create(_) | Action::Paste | Action::CopyPath => true,
                            Action::Rename => selected == 1,
                            _ => selected > 0,
                        };
                    (
                        i,
                        nav_button(label, symbol, 0, enabled, Message::Action(action), context),
                    )
                },
            ));
    let command_bar = Grid::new()
        .margin(Thickness::xy(8.0, 5.0))
        .column_spacing(2.0)
        .columns([
            GridLength::Auto,
            GridLength::Auto,
            GridLength::Auto,
            GridLength::Auto,
            GridLength::Auto,
            GridLength::Star(1.0),
        ])
        .children((
            nav_button(
                "戻る",
                Symbol::Back,
                0,
                tab.history.back().is_some(),
                Message::History(Direction::Back),
                context,
            ),
            nav_button(
                "上へ",
                Symbol::Up,
                1,
                loc.and_then(Path::parent).is_some(),
                Message::Up,
                context,
            ),
            nav_button(
                "進む",
                Symbol::Forward,
                2,
                tab.history.forward().is_some(),
                Message::History(Direction::Forward),
                context,
            ),
            nav_button(
                "更新",
                Symbol::Refresh,
                3,
                tab.history.current().is_some(),
                Message::Refresh,
                context,
            ),
            commands,
            filter_control(app, tab, context, colors),
        ));
    let row_width = app.window_width - if app.pane { PANE_WIDTH } else { 0.0 } - SCROLLBAR_SPACE;
    let content_width = (row_width - 2.0 * ROW_INSET).max(0.0);
    let header = Grid::new()
        .width(content_width)
        .horizontal_alignment(HorizontalAlignment::Left)
        .columns(columns(content_width))
        .margin(Thickness::xy(ROW_INSET, 0.0))
        .keyed_children(HEADERS.into_iter().enumerate().map(|(i, (column, name))| {
            let label = if tab.sort.column == column {
                format!("{name}  {}", if tab.sort.descending { "▾" } else { "▴" })
            } else {
                name.to_owned()
            };
            (
                i,
                Grid::new()
                    .grid_column(if i == 0 { 0 } else { (i + 1) as i32 })
                    .grid_column_span(if i == 0 { 2 } else { 1 })
                    .height(28.0)
                    .children((
                        TextBlock::new()
                            .font_size(13.0)
                            .vertical_alignment(VerticalAlignment::Center)
                            .text(label.clone()),
                        Button::new()
                            .min_height(0.0)
                            .style(ButtonStyle::Subtle)
                            .horizontal_alignment(HorizontalAlignment::Stretch)
                            .vertical_alignment(VerticalAlignment::Stretch)
                            .automation_name(label)
                            .is_enabled(!tab.loading)
                            .on_click(context.message(Message::Sort(column)))
                            .content(View::empty()),
                    )),
            )
        }));

    let row_source = source(app, tab, context, content_width);
    // ItemsRepeaterは、画面内とその周辺に必要な行だけを作る。
    let viewer = ScrollViewer::new()
        .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
        .automation_id("files-viewport")
        .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
        .content(ItemsRepeater::new().virtual_source(row_source));
    // フォルダーが変わると一覧を作り直す。同じフォルダーの更新ではスクロール領域を再利用する。
    let rows = View::keyed_fragment([(tab.dataset, viewer)]);
    let status = if let Some(error) = &tab.error {
        error.clone()
    } else if tab.loading {
        "読み込み中…".into()
    } else if tab.filtering() {
        "絞り込み中…".into()
    } else if active && app.busy {
        "処理中…".into()
    } else if active && !app.note.is_empty() {
        app.note.clone()
    } else if active && app.restoring_tab() {
        "閉じたタブを読み込み中…".into()
    } else {
        let mut status = if tab.filter.trim().is_empty() {
            format!("{} 項目", tab.entries.len())
        } else {
            format!(
                "{} 件 / {} 項目",
                tab.order.visible.len(),
                tab.entries.len()
            )
        };
        if selected > 0 {
            let _ = write!(status, "    {selected} 項目を選択");
        }
        status
    };
    let status_line = Border::new()
        .grid_row(5)
        .background(colors.bar)
        .border_brush(colors.stroke)
        .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
        .padding(Thickness::xy(12.0, 6.0))
        .content(
            TextBlock::new()
                .text(status)
                .font_size(12.0)
                .text_trimming(TextTrimming::CharacterEllipsis),
        );
    let editor = edit.map_or_else(View::empty, |edit| {
        let (label, submit) = match &edit.kind {
            EditKind::Address | EditKind::Filter => return View::empty(),
            EditKind::Rename(_) => ("新しい名前", "変更"),
            EditKind::Recycle(_) => ("選択項目をごみ箱に移動しますか？", "移動"),
        };
        let field: View = if matches!(edit.kind, EditKind::Recycle(_)) {
            TextBlock::new().text(label).grid_column(0).into()
        } else {
            TextBox::new()
                .element_ref(&app.input)
                .automation_name(label)
                .placeholder_text(label)
                .text(edit.text.clone())
                .on_text_changed(context.callback(Message::EditText))
                .into()
        };
        Grid::new()
            .grid_row(2)
            .margin(Thickness::xy(12.0, 4.0))
            .column_spacing(6.0)
            .columns([GridLength::Star(1.0), GridLength::Auto, GridLength::Auto])
            .children((
                field,
                Button::new()
                    .grid_column(1)
                    .style(ButtonStyle::Accent)
                    .on_click(context.message(Message::Submit))
                    .content(submit),
                Button::new()
                    .grid_column(2)
                    .on_click(context.message(Message::Cancel))
                    .content("キャンセル"),
            ))
    });
    let list = Border::new()
        .grid_row(4)
        .background(colors.list)
        .drop_policy(
            DragDropPolicy::new().storage_items(DragDropAction::new(DragDropOperation::Copy)),
        )
        .on_drop(context.callback(|data| {
            match data {
                DroppedData::StorageItems(items) => Message::DropFiles(
                    items
                        .into_iter()
                        .filter(|i| !i.path.is_empty())
                        .map(|i| i.path.into())
                        .collect(),
                ),
                _ => Message::DropFiles(Vec::new()),
            }
        }))
        .content(Grid::new().children((
            // 一覧の差し替えと余白の追加・削除を同じ子要素の集合で処理しない。
            Border::new().content(rows),
            blank_list_area(app, tab, context),
        )));
    Grid::new()
        .rows([
            GridLength::Auto,
            GridLength::Auto,
            GridLength::Auto,
            GridLength::Auto,
            GridLength::Star(1.0),
            GridLength::Auto,
        ])
        .children((
            bar_surface(0, colors.bar, colors.stroke, address_bar),
            bar_surface(1, colors.bar, colors.stroke, command_bar),
            editor,
            bar_surface(3, colors.header, colors.stroke, header),
            list,
            status_line,
        ))
}

fn bar_surface(row: i32, background: Color, stroke: Color, content: View) -> View {
    Border::new()
        .grid_row(row)
        .background(background)
        .border_brush(stroke)
        .border_thickness(Thickness::new(0.0, 0.0, 0.0, 1.0))
        .content(content)
}

fn filter_control(
    app: &Explorer,
    tab: &Tab,
    context: &ViewContext<Explorer>,
    colors: Palette,
) -> View {
    let editor = app
        .edit
        .as_ref()
        .filter(|edit| tab.id == app.tabs[app.active].id && matches!(edit.kind, EditKind::Filter));
    let field: View = if let Some(edit) = editor {
        let id = edit.id;
        TextBox::new()
            .automation_id("filter-input")
            .automation_name("この一覧を絞り込む")
            .element_ref(&app.input)
            .placeholder_text("この一覧を絞り込む")
            .text(tab.filter.clone())
            .on_text_changed(context.callback(move |text| Message::FilterText(id, text)))
            .into()
    } else {
        Button::new()
            .style(ButtonStyle::Subtle)
            .automation_name("この一覧を絞り込む")
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .horizontal_content_alignment(HorizontalAlignment::Left)
            .is_enabled(!tab.loading && app.edit.is_none())
            .on_click(context.message(Message::Filter))
            .content(
                TextBlock::new()
                    .font_size(13.0)
                    .opacity(if tab.filter.is_empty() { 0.65 } else { 1.0 })
                    .text_trimming(TextTrimming::CharacterEllipsis)
                    .text(if tab.filter.is_empty() {
                        "この一覧を絞り込む"
                    } else {
                        &tab.filter
                    }),
            )
    };
    let clear = if !tab.filter.is_empty() && editor.is_none() && app.edit.is_none() {
        nav_button(
            "絞り込みを解除",
            Symbol::Cancel,
            1,
            !tab.loading,
            Message::ClearFilter,
            context,
        )
    } else {
        View::empty()
    };
    Border::new()
        .grid_column(5)
        .max_width(200.0)
        .horizontal_alignment(HorizontalAlignment::Left)
        .width(
            (app.window_width - if app.pane { PANE_WIDTH } else { 0.0 } - 462.0)
                .clamp(115.0, 200.0),
        )
        .margin(Thickness::new(6.0, 0.0, 0.0, 0.0))
        .corner_radius(4.0)
        .background(colors.list)
        .border_brush(colors.stroke)
        .height(34.0)
        .border_thickness(if editor.is_some() { 0.0 } else { 1.0 })
        .content(
            Grid::new()
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .children((field, clear)),
        )
}

fn blank_list_area(app: &Explorer, tab: &Tab, context: &ViewContext<Explorer>) -> View {
    let rows_height = tab.order.visible.len() as f64 * ROW_HEIGHT;
    if rows_height >= app.window_height {
        return View::empty();
    }

    let tab_id = tab.id;
    let dataset = tab.dataset;
    let press = Rc::new(Cell::new(None));
    let release = Rc::clone(&press);
    let sender = context.sender();
    // ScrollViewerが入力を処理するため、最後の行より下にクリックを受ける面を置く。
    // スクロールバーの領域は空けておく。
    Border::new()
        .margin(Thickness::new(0.0, rows_height, SCROLLBAR_SPACE, 0.0))
        .background(Color::transparent())
        .on_pointer_pressed(move |pointer: PointerEventInfo| {
            let (control, shift) = keyboard::modifiers();
            press.set(
                ((pointer.is_left_button_pressed ^ pointer.is_right_button_pressed)
                    && !pointer.is_middle_button_pressed
                    && !control
                    && !shift)
                    .then_some((
                        pointer.is_right_button_pressed,
                        (pointer.window_x, pointer.window_y),
                    )),
            );
        })
        .on_pointer_released(move |pointer: PointerEventInfo| {
            let position = (pointer.window_x, pointer.window_y);
            let Some((right, start)) = release.take() else {
                return;
            };
            if pointer.is_left_button_pressed
                || pointer.is_right_button_pressed
                || !same_click_area(start, position)
            {
                return;
            }
            if right {
                if let Some(point) = context_menu::cursor_position() {
                    let _ = sender.send(Message::BlankMenu(tab_id, dataset, point));
                }
            } else {
                let _ = sender.send(Message::BlankListClick(
                    tab_id,
                    dataset,
                    position,
                    Instant::now(),
                ));
            }
        })
        .content(View::empty())
}

fn address_controls(
    app: &Explorer,
    tab: &Tab,
    path: Option<&Path>,
    context: &ViewContext<Explorer>,
) -> (View, View) {
    if let Some(edit) = app
        .edit
        .as_ref()
        .filter(|edit| app.tabs[app.active].id == tab.id && matches!(edit.kind, EditKind::Address))
    {
        return (
            TextBox::new()
                .grid_column(1)
                .automation_id("address-input")
                .automation_name("フォルダーのパス")
                .placeholder_text("フォルダーのパス")
                .element_ref(&app.input)
                .text(edit.text.clone())
                .on_text_changed(context.callback(Message::EditText))
                .into(),
            StackPanel::new()
                .grid_column(2)
                .orientation(Orientation::Horizontal)
                .spacing(4.0)
                .children((
                    Button::new()
                        .style(ButtonStyle::Accent)
                        .on_click(context.message(Message::Submit))
                        .content("移動"),
                    Button::new()
                        .on_click(context.message(Message::Cancel))
                        .content("キャンセル"),
                )),
        );
    }

    let items = path.map(breadcrumbs).unwrap_or_default();
    let id = tab.id;
    let address = if items.is_empty() {
        Button::new()
            .grid_column(1)
            .horizontal_alignment(HorizontalAlignment::Stretch)
            .horizontal_content_alignment(HorizontalAlignment::Left)
            .on_click(context.message(Message::EditAddress))
            .content("フォルダーのパスを入力")
    } else {
        let bar = BreadcrumbBar::new()
            .grid_column(1)
            .automation_id("address-breadcrumbs")
            .items_source(items.iter().map(|item| item.label.clone()));
        let sender = context.sender();
        bar.on_item_clicked(move |label: String| {
            if let Some(item) = items.iter().find(|item| item.label == label) {
                let _ = sender.send(Message::AddressAncestor(id, item.path.clone()));
            }
        })
        .into()
    };
    (
        address,
        nav_button(
            "パスを編集",
            Symbol::Edit,
            2,
            true,
            Message::EditAddress,
            context,
        ),
    )
}

fn nav_button(
    label: &str,
    glyph: Symbol,
    column: i32,
    enabled: bool,
    action: Message,
    context: &ViewContext<Explorer>,
) -> View {
    // 標準ボタンの内部余白はテーマによって異なる。アイコンを同じグリッドの
    // 背面に置くことで、狭いボタンでも画像全体を中央に表示できる。
    Grid::new()
        .grid_column(column)
        .width(34.0)
        .height(32.0)
        .children((
            SymbolIcon::new()
                .symbol(glyph)
                .horizontal_alignment(HorizontalAlignment::Center)
                .vertical_alignment(VerticalAlignment::Center)
                .opacity(if enabled { 1.0 } else { 0.35 }),
            Button::new()
                .min_width(0.0)
                .horizontal_alignment(HorizontalAlignment::Stretch)
                .vertical_alignment(VerticalAlignment::Stretch)
                .style(ButtonStyle::Subtle)
                .is_enabled(enabled)
                .automation_name(label)
                .on_click(context.message(action))
                .content(View::empty())
                .tooltip(label),
        ))
}

// 行のデータと選択状態が変わるまでは、同じ一覧ソースを使い回す。
fn source(
    app: &Explorer,
    tab: &Tab,
    context: &ViewContext<Explorer>,
    content_width: f64,
) -> VirtualSource {
    let mut cached = tab.source.borrow_mut();
    cached
        .get_or_insert_with(|| {
            let colors = Palette::for_scheme(app.scheme);
            let entries = Arc::clone(&tab.entries);
            let order = Arc::clone(&tab.order.visible);
            let key_entries = Arc::clone(&entries);
            let key_order = Arc::clone(&order);
            let selection = Arc::clone(&tab.selection);
            let sender = context.sender();
            let probe = Rc::clone(&app.probe);
            let icons = Rc::clone(&app.icons);
            let id = tab.id;
            let revision = tab.order_revision;
            VirtualSource::new(
                revision,
                order.len(),
                move |position| {
                    let name = &key_entries[key_order[position]].name;
                    if let Some(text) = name.to_str() {
                        return text.to_owned();
                    }
                    // 行を見分けるキーにファイル名を使う。UTF-8で表せない名前も、
                    // ファイル名に使えないNULを先頭に付け、別の名前との重複を防ぐ。
                    let mut key = String::from("\0");
                    for unit in name.encode_wide() {
                        let _ = write!(key, "{unit:04x}");
                    }
                    key
                },
                move |position| {
                    if probe.path.is_some() {
                        probe.rows.set(probe.rows.get() + 1);
                    }
                    let index = order[position];
                    let entry = &entries[index];
                    let name = entry.name.to_string_lossy().into_owned();
                    let icon = icons.borrow_mut().image(entry, &sender);
                    let row_sender = sender.clone();
                    let menu_sender = sender.clone();
                    let right_pressed = Rc::new(Cell::new(false));
                    let right_released = Rc::clone(&right_pressed);
                    let button = Button::new()
                        .width(content_width + 2.0 * ROW_INSET)
                        .height(ROW_HEIGHT)
                        .min_height(0.0)
                        .automation_id("file-row")
                        .automation_name(name.clone())
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .horizontal_content_alignment(HorizontalAlignment::Stretch)
                        .vertical_content_alignment(VerticalAlignment::Center)
                        .style(ButtonStyle::Subtle)
                        .on_click(move || {
                            let (control, shift) = keyboard::modifiers();
                            let _ = row_sender.send(Message::Row(
                                id,
                                revision,
                                index,
                                control,
                                shift,
                                Instant::now(),
                            ));
                        })
                        .content(View::empty());
                    Border::new()
                        .horizontal_alignment(HorizontalAlignment::Left)
                        .on_pointer_pressed(move |pointer: PointerEventInfo| {
                            right_pressed.set(pointer.is_right_button_pressed);
                        })
                        .on_pointer_released(move |pointer: PointerEventInfo| {
                            if right_released.replace(false)
                                && !pointer.is_right_button_pressed
                                && let Some(point) = context_menu::cursor_position()
                            {
                                let _ =
                                    menu_sender.send(Message::RowMenu(id, revision, index, point));
                            }
                        })
                        .content(
                            Grid::new().children((
                                // 選択中もボタンのテンプレートはそのまま使い、背面の色だけを変える。
                                Border::new()
                                    .background(colors.selection)
                                    .horizontal_alignment(HorizontalAlignment::Left)
                                    .width(name_column_width(content_width))
                                    .opacity(if selection.contains(index) { 1.0 } else { 0.0 })
                                    .content(View::empty()),
                                // 文字とアイコンには行高全体を使い、手前のボタンが行の入力を受ける。
                                file_row(entry, name, icon, content_width),
                                button,
                            )),
                        )
                },
            )
        })
        .clone()
}

fn file_row(entry: &Entry, name: String, image: Option<EncodedImage>, content_width: f64) -> View {
    let icon: View = if let Some(image) = image {
        Image::new()
            .source_data(image)
            .width(18.0)
            .height(18.0)
            .horizontal_alignment(HorizontalAlignment::Left)
            .into()
    } else {
        SymbolIcon::new()
            .symbol(if entry.directory {
                Symbol::Folder
            } else {
                Symbol::Document
            })
            .horizontal_alignment(HorizontalAlignment::Left)
            .into()
    };
    // 仮想化レイアウトでは行が内容の幅だけで測定されるため、見出しと同じ幅を指定する。
    Grid::new()
        .width(content_width)
        .height(ROW_HEIGHT)
        .margin(Thickness::xy(ROW_INSET, 0.0))
        .columns(columns(content_width))
        .children((
            icon,
            cell(name, 1),
            cell(display_size(entry), 2).horizontal_alignment(HorizontalAlignment::Right),
            cell(
                if entry.directory {
                    String::new()
                } else {
                    Path::new(&entry.name)
                        .extension()
                        .filter(|ext| !ext.is_empty())
                        .map(|ext| format!(".{}", ext.to_string_lossy()))
                        .unwrap_or_default()
                },
                3,
            ),
            cell(display_time(entry.modified), 4),
        ))
}

fn cell(text: String, column: i32) -> TextBlock {
    TextBlock::new()
        .grid_column(column)
        .vertical_alignment(VerticalAlignment::Center)
        .font_size(13.0)
        .margin(Thickness::new(0.0, 0.0, 8.0, 0.0))
        .text_trimming(TextTrimming::CharacterEllipsis)
        .text(text)
}

fn sidebar(app: &Explorer, context: &ViewContext<Explorer>) -> View {
    let mut nodes: Vec<KeyedView> = app
        .places
        .0
        .iter()
        .enumerate()
        .map(|(i, place)| {
            let icon: View = match place.label.as_str() {
                "ホーム" => SymbolIcon::new().symbol(Symbol::Home).into(),
                "デスクトップ" => FontIcon::new().glyph("\u{e7f4}").into(), // TVMonitor
                "ダウンロード" => SymbolIcon::new().symbol(Symbol::Download).into(),
                "ドキュメント" => SymbolIcon::new().symbol(Symbol::Document).into(),
                "ピクチャ" => SymbolIcon::new().symbol(Symbol::Pictures).into(),
                _ => SymbolIcon::new().symbol(Symbol::Folder).into(),
            };
            (
                i,
                place_button(app, &place.label, &place.path, icon, context),
            )
                .into()
        })
        .collect();
    nodes.push(
        (
            "pc",
            TextBlock::new()
                .text("ドライブ")
                .font_weight(FontWeight::SEMI_BOLD)
                .margin(Thickness::new(10.0, 16.0, 0.0, 4.0)),
        )
            .into(),
    );
    nodes.extend(app.places.1.iter().enumerate().map(|(i, drive)| {
        (
            i + 100,
            folder_node(app, &drive.label, &drive.path, context),
        )
            .into()
    }));
    ScrollViewer::new()
        .vertical_scroll_bar_visibility(ScrollBarVisibility::Auto)
        .content(
            StackPanel::new()
                .spacing(2.0)
                .margin(Thickness::xy(6.0, 12.0))
                .keyed_children(nodes),
        )
}

fn folder_node(app: &Explorer, label: &str, path: &Path, context: &ViewContext<Explorer>) -> View {
    let state = app.tree.get(path);
    let expanded = state.is_some_and(|state| state.expanded);
    let children = if expanded {
        match state.and_then(|s| s.children.as_deref()) {
            Some(Ok(children)) if children.is_empty() => "サブフォルダーなし".into(),
            Some(Ok(children)) => StackPanel::new()
                .margin(Thickness::new(8.0, 0.0, 0.0, 0.0))
                .keyed_children(children.iter().enumerate().map(|(i, name)| {
                    (
                        i,
                        folder_node(app, &name.to_string_lossy(), &path.join(name), context),
                    )
                })),
            Some(Err(error)) => TextBlock::new()
                .text(error.to_string())
                .text_wrapping(TextWrapping::Wrap)
                .into(),
            None => "読み込み中…".into(),
        }
    } else {
        View::empty()
    };
    let icon = if path.parent().is_none() {
        FontIcon::new().glyph("\u{eda2}").into() // HardDrive
    } else {
        SymbolIcon::new().symbol(Symbol::Folder).into()
    };
    let toggle = Button::new()
        .style(ButtonStyle::Subtle)
        .width(34.0)
        .min_width(0.0)
        .automation_name(format!(
            "{label} を{}",
            if expanded {
                "折りたたむ"
            } else {
                "展開"
            }
        ))
        .on_click(context.message(Message::TreeExpand(path.to_owned(), !expanded)))
        .content(
            TextBlock::new()
                .text(if expanded { "⌄" } else { "›" })
                .font_size(16.0),
        );
    StackPanel::new().children((
        Grid::new()
            .columns([GridLength::Auto, GridLength::Star(1.0)])
            .children((
                toggle,
                Border::new()
                    .grid_column(1)
                    .content(place_button(app, label, path, icon, context)),
            )),
        children,
    ))
}

fn place_button(
    app: &Explorer,
    label: &str,
    path: &Path,
    icon: View,
    context: &ViewContext<Explorer>,
) -> View {
    let selected = app.tabs[app.active].history.current() == Some(path);
    let button = Button::new()
        .style(ButtonStyle::Subtle)
        .automation_name(label)
        .height(38.0)
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .horizontal_content_alignment(HorizontalAlignment::Stretch)
        .on_click(context.message(Message::Navigate(path.to_owned())))
        .content(
            Grid::new()
                .columns([GridLength::Pixel(22.0), GridLength::Star(1.0)])
                .column_spacing(9.0)
                .children((
                    icon,
                    TextBlock::new()
                        .grid_column(1)
                        .text(label)
                        .text_trimming(TextTrimming::CharacterEllipsis),
                )),
        );
    Border::new()
        .corner_radius(4.0)
        .background(if selected {
            Palette::for_scheme(app.scheme).selection
        } else {
            Color::transparent()
        })
        .content(button)
}
