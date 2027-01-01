//! WPF版と同じ順で親項目を並べる。幅を縮めた場合も、同じ子項目をポップアップに表示する。
use super::*;
use crate::library::Favorite;
use fast_explorer::{
    navigation::{NETWORK, Virtual, same_location, tag_key, virtual_place},
    shell::Place,
};
use std::borrow::Cow;

// egui の座標は論理ピクセル。拡大率にかかわらず親項目と設定の中心をそろえる。
const ROW: f32 = 40.;
const ICON_X: f32 = 24.;
const TEXT_X: f32 = 44.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Group {
    Pinned,
    Drives,
    Tags,
    Cloud,
}

impl Group {
    const ORDER: [Self; 4] = [Self::Pinned, Self::Drives, Self::Tags, Self::Cloud];

    fn title(self) -> (&'static str, char) {
        match self {
            Self::Pinned => (tr("ピン留め"), '\u{e718}'),
            Self::Drives => (tr("ドライブ"), '\u{eda2}'),
            Self::Tags => (tr("タグ"), '\u{e8ec}'),
            Self::Cloud => (tr("クラウドドライブ"), '\u{e753}'),
        }
    }
}

#[test]
fn sidebar_keyboard_operates_only_the_focused_navigation_control() {
    use egui::{Event, Key, Modifiers};
    let mut app = Explorer::create(None);
    app.pane = false;
    let ctx = egui::Context::default();
    super::install_fonts(&ctx);
    let mut screen = Screen::default();
    let mut draw = |app: &Explorer, events| {
        let mut input = egui::RawInput {
            events,
            ..Default::default()
        };
        screen.shortcuts(&mut input, &ctx);
        let mut out = std::mem::take(&mut screen.shortcuts);
        ctx.run_ui(input, |ui| {
            let (_, messages) = screen.navigation(ui, app, false);
            out.extend(messages);
        })
        .textures_delta
        .clear();
        out
    };
    draw(&app, vec![]);
    let send = |key, modifiers| {
        vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]
    };
    let toggle = egui::Id::unique("nav-toggle");
    ctx.memory_mut(|m| m.request_focus(toggle));
    draw(&app, vec![]);
    for (key, expected) in [
        (Key::ArrowRight, true),
        (Key::ArrowRight, true),
        (Key::ArrowLeft, false),
    ] {
        let messages = draw(&app, send(key, Modifiers::NONE));
        assert!(matches!(messages.as_slice(), [Message::Pane(value)] if *value == expected));
        app.pane = expected;
        draw(&app, vec![]);
    }
    assert!(matches!(
        draw(&app, send(Key::ArrowRight, Modifiers::ALT)).as_slice(),
        [Message::Keyboard(crate::keyboard::Key::Forward)]
    ));
    // 縮小時のグループは Enter でポップアップを開く。背後のファイルを開かない。
    let group = egui::Id::unique(("nav-group", Group::Pinned));
    ctx.memory_mut(|m| m.request_focus(group));
    draw(&app, vec![]);
    assert!(draw(&app, send(Key::Enter, Modifiers::NONE)).is_empty());
    assert!(egui::Popup::is_any_open(&ctx));
    assert!(draw(&app, send(Key::Escape, Modifiers::NONE)).is_empty());
    assert!(!egui::Popup::is_any_open(&ctx));

    ctx.memory_mut(|m| m.surrender_focus(group));
    assert!(matches!(
        draw(&app, send(Key::Enter, Modifiers::NONE)).as_slice(),
        [Message::Keyboard(crate::keyboard::Key::Enter)]
    ));
}

pub(super) fn favorite_name<'a>(f: &'a Favorite, places: &'a [Place]) -> &'a str {
    let key = match virtual_place(&f.path) {
        Some(Virtual::RecycleBin) => "ごみ箱",
        Some(Virtual::Network) => "ネットワーク",
        Some(Virtual::Tag) if f.path.as_os_str().eq_ignore_ascii_case(&f.name) => {
            return tag_key(&f.path).unwrap_or(&f.name);
        }
        Some(_) => return &f.name,
        None => {
            let Some(place) = places
                .iter()
                .find(|place| !place.cloud && same_folder(&place.path, &f.path))
            else {
                return &f.name;
            };
            &place.label
        }
    };
    // 実フォルダー名・既定の訳名に限って現在の言語に合わせる。保存された名前は変更しない。
    let original = f.path.file_name().unwrap_or(f.path.as_os_str());
    if original.eq_ignore_ascii_case(&f.name) || crate::language::is_translation(key, &f.name) {
        tr(key)
    } else {
        &f.name
    }
}

// 既知の場所との比較だけに使う。タグキーの「/」と「\」は別物なので
// ファイルシステム上のフォルダーと同じ正規化は行わない。
pub(super) fn same_folder(left: &Path, right: &Path) -> bool {
    fast_explorer::navigation::folder_suffix(left, right)
        .is_some_and(|tail| tail.as_os_str().is_empty())
}

fn drive_name(drive: &Place) -> Cow<'_, str> {
    if drive.capacity.is_some() && drive.label.ends_with(':') {
        crate::language::fill("ローカルディスク ({0})", &drive.label).into()
    } else {
        drive.label.as_str().into()
    }
}

fn next_line(ui: &mut Ui) -> Rect {
    ui.allocate_space(vec2(ui.available_width(), ROW)).1
}

// 一覧のキー処理は egui の描画より先に走る。直前のボタンと現在の
// キーボードフォーカスが同じ時だけ、Enter などをサイドメニューへ渡す。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Focus {
    Toggle,
    Item,
}

pub(super) fn focus(ctx: &egui::Context) -> Option<Focus> {
    let id = ctx.memory(|m| m.focused())?;
    if id == Id::unique("nav-toggle") {
        return Some(Focus::Toggle);
    }
    let last = ctx.data(|data| data.get_temp::<Id>(Id::unique("nav-focused-item")));
    (last == Some(id)).then_some(Focus::Item)
}

fn button(ui: &Ui, p: Palette, line: Rect, id: Id, name: &str, selected: bool) -> Response {
    let response = hit(ui, line, id, name);
    if response.has_focus() {
        ui.data_mut(|data| data.insert_temp(Id::unique("nav-focused-item"), id));
    }
    let bg = line.shrink2(vec2(4., 2.));
    if selected || response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(bg, 5, if selected { p.selection } else { p.hover });
    }
    if selected {
        ui.painter()
            .rect_filled(rect(bg.left(), bg.top() + 10., 3., 16.), 2, p.accent);
    }
    response
}

fn item(ui: &Ui, p: Palette, line: Rect, icon: char, name: &str, indent: f32) {
    let center = pos2(line.left() + indent + ICON_X, line.center().y);
    if icon == '\u{eda2}' {
        // フォントのドライブ記号は正面の細い枠だけなので、WPF版と同じく上面も描く。
        let stroke = egui::Stroke::new(1., p.text);
        let front = Rect::from_center_size(center + vec2(0., 3.), vec2(15., 5.));
        ui.painter()
            .rect_stroke(front, 1.5, stroke, egui::StrokeKind::Middle);
        ui.painter().add(egui::Shape::line(
            vec![
                front.left_top() + vec2(0., 1.),
                center + vec2(-4.5, -5.5),
                center + vec2(4.5, -5.5),
                front.right_top() + vec2(0., 1.),
            ],
            stroke,
        ));
        ui.painter()
            .circle_filled(front.center() + vec2(4.5, 0.), 0.8, p.text);
    } else {
        glyph(
            ui,
            Rect::from_center_size(center, vec2(24., ROW)),
            icon,
            p.text,
            14.,
        );
    }
    let text = line
        .with_min_x(line.left() + indent + TEXT_X)
        .with_max_x(line.right() - 6.);
    label(ui, text, name, p.text, 14.);
}

pub(super) fn draw(ui: &mut Ui, app: &Explorer, p: Palette, r: Rect, out: &mut Vec<Message>) {
    let toggle = rect(r.left() + 4., r.top(), ROW, ROW);
    let name = tr("ナビゲーションペイン");
    let response = button(ui, p, toggle, Id::unique("nav-toggle"), name, false);
    glyph(ui, toggle, '\u{e700}', p.text, 13.);
    if accessibility::toggle(&response.on_hover_text(name), app.pane, || {
        "NavigationToggleButton".into()
    }) {
        out.push(Message::Pane(!app.pane));
    }

    let top = r.top() + 55.;
    let bottom = r.bottom() - 47.;
    let divider = if ui.visuals().dark_mode {
        p.stroke
    } else {
        Color::from_white_alpha(185)
    };
    for y in [top, bottom] {
        ui.painter()
            .hline(r.left() + 4.0..=r.right() - 8.0, y, (1., divider));
    }
    let settings = strip(r, bottom + 4., ROW);
    let response = button(
        ui,
        p,
        settings,
        ui.scope_id().with("nav-settings"),
        tr("設定"),
        false,
    );
    item(
        ui,
        p,
        settings,
        '\u{e713}',
        if app.pane { tr("設定") } else { "" },
        0.,
    );
    if response.on_hover_text(tr("設定と操作ガイド")).clicked() {
        out.push(Message::Settings);
    }

    let middle = r.with_min_y(top + 5.).with_max_y(bottom - 4.);
    if !middle.is_positive() {
        return;
    }
    let mut sub = child(ui, middle, "navigation");
    sub.ctx().accesskit_node_builder(sub.unique_id(), |node| {
        node.set_role(egui::accesskit::Role::Navigation);
        node.set_author_id("RootNavigation");
        node.set_label(name);
    });
    // 展開時のスクロール量をアイコンだけの表示に持ち込まない。
    ScrollArea::vertical()
        .id_salt(("sidebar", app.pane))
        .auto_shrink([false, false])
        .show(&mut sub, |ui| {
            let history = &app.tabs[app.active].history;
            let mut root = |key, name, icon, selected| {
                let line = next_line(ui);
                let response = button(ui, p, line, ui.scope_id().with(key), name, selected);
                item(ui, p, line, icon, if app.pane { name } else { "" }, 0.);
                response.on_hover_text(name)
            };
            let home = root("nav-home", tr("ホーム"), '\u{e80f}', history.is_home());
            if home.clicked() {
                out.push(Message::Home);
            } else if home.middle_clicked() {
                out.push(Message::OpenInTab(PathBuf::new()));
            }
            if root("nav-favorites", tr("お気に入り"), '\u{e734}', false).clicked()
                && app.library_ready
            {
                out.push(Message::Favorites(None));
            }
            for group in Group::ORDER {
                group_row(ui, app, p, group, out);
            }
            let network = Path::new(NETWORK);
            let line = next_line(ui);
            let response = button(
                ui,
                p,
                line,
                ui.scope_id().with("nav-network"),
                tr("ネットワーク"),
                history.special() == Some(Virtual::Network),
            );
            item(
                ui,
                p,
                line,
                '\u{e774}',
                if app.pane {
                    tr("ネットワーク")
                } else {
                    ""
                },
                0.,
            );
            navigate(response.on_hover_text(tr("ネットワーク")), network, out);

            // 余白にだけ開閉用のクリック領域を置き、項目やスクロールバーとの二重動作を防ぐ。
            let blank = ui.clip_rect().with_min_y(ui.next_widget_position().y);
            if app.preferences.toggle_blank
                && blank.is_positive()
                && hit(
                    ui,
                    blank,
                    ui.scope_id().with("nav-blank"),
                    "ナビゲーションの開閉",
                )
                .clicked()
            {
                out.push(Message::Pane(!app.pane));
            }
        });
}

fn group_row(ui: &mut Ui, app: &Explorer, p: Palette, group: Group, out: &mut Vec<Message>) {
    let (name, icon) = group.title();
    let line = next_line(ui);
    let id = Id::unique(("nav-group", group));
    let response = button(ui, p, line, id, name, false);
    item(ui, p, line, icon, if app.pane { name } else { "" }, 0.);
    if group == Group::Tags && response.secondary_clicked() {
        out.push(Message::ShowTags(None));
    }
    let state = id.with("collapsed");
    if !app.pane {
        // 手動でペインを開き直すと全グループを展開する。ドライブのツリーは保持する。
        ui.data_mut(|data| data.remove::<bool>(state));
        let response = response.on_hover_text(name);
        // 縮小時は子項目がポップアップに移る。実際の開閉状態を使えば、
        // 外側のクリックで閉じた後も UI Automation に古い状態が残らない。
        let popup = egui::Popup::default_response_id(&response);
        let open = egui::Popup::is_id_open(ui.ctx(), popup);
        let toggle =
            accessibility::toggle(&response, open, || format!("NavigationGroup/{group:?}"));
        egui::Popup::from_response(&response)
            .open_memory(toggle.then_some(egui::SetOpenCommand::Toggle))
            .align(egui::RectAlign::RIGHT_START)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .width(PANE)
            .show(|ui| {
                ui.set_width(PANE);
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                let heading = next_line(ui);
                item(ui, p, heading, icon, name, 0.);
                let before = out.len();
                ScrollArea::vertical()
                    .max_height(ui.ctx().content_rect().height() * 0.65)
                    .show(ui, |ui| {
                        children(ui, app, p, group, out);
                    });
                // ツリーの矢印では閉じず、移動先を選んだ時点で閉じる。
                if out[before..]
                    .iter()
                    .any(|msg| !matches!(msg, Message::TreeExpand(..)))
                {
                    ui.close();
                }
            });
        return;
    }
    // 初期状態は展開。子の表示状態だけを覚え、切り替えてもツリーの読み込み結果は捨てない。
    // clicked() も egui の状態を読む。書き込みロックを取る前に入力を確認する。
    let mut collapsed = ui.data(|data| data.get_temp::<bool>(state).unwrap_or(false));
    if accessibility::toggle(&response, !collapsed, || {
        format!("NavigationGroup/{group:?}")
    }) {
        collapsed = !collapsed;
        ui.data_mut(|data| data.insert_temp(state, collapsed));
        ui.ctx().request_repaint();
    }
    if collapsed || response.hovered() {
        glyph(
            ui,
            line.with_min_x(line.right() - 30.),
            if collapsed { '\u{e76c}' } else { '\u{e70d}' },
            p.muted,
            10.,
        );
    }
    if !collapsed {
        children(ui, app, p, group, out);
    }
}

fn navigate(response: Response, path: &Path, out: &mut Vec<Message>) {
    if response.middle_clicked() {
        out.push(Message::OpenInTab(path.into()));
    } else if response.clicked() {
        out.push(Message::Navigate(path.into()));
    }
}

fn children(ui: &mut Ui, app: &Explorer, p: Palette, group: Group, out: &mut Vec<Message>) {
    let current = app.tabs[app.active].history.location();
    // 子のないグループは、折りたたみ時でも空のポップアップにならないようにする。
    let start = ui.next_widget_position().y;
    match group {
        Group::Pinned | Group::Cloud => {
            let mut folder = |name: &str, path: &Path, icon, favorite: Option<&Favorite>| {
                let line = next_line(ui);
                if ui.is_rect_visible(line) {
                    // タグの区切り文字を Path のハッシュで同一視しない。
                    let id = ui.scope_id().with((group, path.as_os_str()));
                    let selected = current.is_some_and(|active| same_location(active, path));
                    let response = button(ui, p, line, id, name, selected);
                    item(ui, p, line, icon, name, 30.);
                    if let Some(f) = favorite
                        && let Some(action) = favorites::menu(&response, p, f, !app.pane)
                    {
                        out.push(action);
                    }
                    navigate(response.on_hover_text(path.to_string_lossy()), path, out);
                }
            };
            if group == Group::Pinned {
                for f in app.library.favorites.iter().filter(|f| f.pinned) {
                    let icon = match virtual_place(&f.path) {
                        Some(Virtual::RecycleBin) => '\u{e74d}',
                        Some(Virtual::Network | Virtual::Server) => '\u{e774}',
                        Some(Virtual::Tag) => '\u{e8ec}',
                        None => '\u{e8b7}',
                    };
                    folder(favorite_name(f, &app.places.0), &f.path, icon, Some(f));
                }
            } else {
                let folders = app
                    .places
                    .0
                    .iter()
                    .filter(|place| place.cloud || place.is_photos_shortcut());
                let volumes = app
                    .places
                    .1
                    .iter()
                    .filter(|place| place.google_drive_candidate());
                for place in folders.chain(volumes) {
                    folder(&place.label, &place.path, '\u{e753}', None);
                }
            }
        }
        Group::Drives => {
            for drive in &app.places.1 {
                tree(ui, app, p, &drive.path, Some(drive), 0, out);
            }
        }
        Group::Tags => {
            for (&id, tag) in app.tags.ordered() {
                let line = next_line(ui);
                if ui.is_rect_visible(line) {
                    let name = app.tags.label(id);
                    // 表示名は変更できるため、履歴と同じ固定キーを常に使う。
                    let path = app
                        .tags
                        .key_for_id(id)
                        .map(|key| PathBuf::from(format!("tag:{key}")))
                        .filter(|path| tag_key(path).is_some());
                    let selected = current
                        .zip(path.as_deref())
                        .is_some_and(|(active, target)| same_location(active, target));
                    let response =
                        button(ui, p, line, ui.scope_id().with((group, id)), name, selected);
                    tag_icon(
                        ui,
                        pos2(line.left() + 54., line.center().y),
                        tags::color(tag),
                        p.window,
                    );
                    label(ui, line.with_min_x(line.left() + 76.), name, p.text, 14.);
                    let response = response.on_hover_text(name);
                    if response.secondary_clicked() {
                        out.push(Message::ShowTags(Some(id)));
                    } else if let Some(path) = path {
                        navigate(response, &path, out);
                    }
                }
            }
        }
    }
    if ui.next_widget_position().y == start && (group == Group::Tags || !app.pane) {
        let line = next_line(ui);
        let empty = if group == Group::Tags {
            tr("タグなし")
        } else {
            tr("項目はありません")
        };
        label(
            ui,
            line.with_min_x(line.left() + TEXT_X),
            empty,
            p.muted,
            14.,
        );
        if group == Group::Tags
            && hit(ui, line, ui.scope_id().with("new-tag"), tr("タグの管理")).clicked()
        {
            out.push(Message::ShowTags(None));
        }
    }
}

// 輪郭だけの親アイコンと区別できるよう、子のタグは登録色で塗り、右上に穴を開ける。
pub(super) fn tag_icon(ui: &Ui, center: egui::Pos2, color: Color, background: Color) {
    let points = [
        (-8., 0.),
        (0., -8.),
        (7., -8.),
        (8., -7.),
        (8., 0.),
        (0., 8.),
        (-2., 8.),
        (-8., 2.),
    ];
    ui.painter().add(egui::Shape::convex_polygon(
        points
            .into_iter()
            .map(|(x, y)| center + vec2(x, y))
            .collect(),
        color,
        egui::Stroke::NONE,
    ));
    ui.painter()
        .circle_filled(center + vec2(4., -4.), 1.2, background);
}

fn tree(
    ui: &mut Ui,
    app: &Explorer,
    p: Palette,
    path: &Path,
    drive: Option<&Place>,
    depth: usize,
    out: &mut Vec<Message>,
) {
    let node = app.tree.get(path);
    let open = node.is_some_and(|n| n.expanded);
    let line = next_line(ui);
    if ui.is_rect_visible(line) {
        let left = line.left() + 30. + (depth as f32 * 14.).min(92.);
        let arrow = rect(left, line.top(), 25., ROW);
        let toggle = hit(
            ui,
            arrow,
            ui.scope_id().with(("expand", path)),
            &path.to_string_lossy(),
        );
        if accessibility::toggle(&toggle, open, || {
            format!("NavigationTree/{}", path.display())
        }) {
            out.push(Message::TreeExpand(path.to_owned(), !open));
        }
        glyph(
            ui,
            arrow,
            if open { '\u{e70d}' } else { '\u{e76c}' },
            p.muted,
            9.,
        );
        let name = drive.map_or_else(
            || {
                path.file_name()
                    .unwrap_or(path.as_os_str())
                    .to_string_lossy()
            },
            drive_name,
        );
        let body = line.with_min_x(arrow.right());
        let response = button(
            ui,
            p,
            body,
            ui.scope_id().with(("tree", path)),
            &name,
            app.tabs[app.active].history.current() == Some(path),
        );
        if drive.is_some() {
            label(ui, body, &name, p.text, 14.);
        } else {
            glyph(
                ui,
                body.with_max_x(body.left() + 22.),
                '\u{e8b7}',
                p.text,
                14.,
            );
            label(ui, body.with_min_x(body.left() + 28.), &name, p.text, 14.);
        }
        navigate(response.on_hover_text(path.to_string_lossy()), path, out);
    }
    if open {
        match node.and_then(|n| n.children.as_deref()) {
            Some(Ok(names)) => {
                for name in names {
                    tree(ui, app, p, &path.join(name), None, depth + 1, out);
                }
            }
            state => {
                let line = next_line(ui);
                label(
                    ui,
                    line.with_min_x(line.left() + 55.),
                    if state.is_none() {
                        tr("読み込み中…")
                    } else {
                        "読み込めません"
                    },
                    p.muted,
                    12.,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopening_the_navigation_pane_expands_previously_folded_groups() {
        let ctx = egui::Context::default();
        crate::view::install_fonts(&ctx);
        let mut app = Explorer::create(None);
        let draw = |app: &Explorer| {
            ctx.run_ui(Default::default(), |ui| {
                for group in Group::ORDER {
                    group_row(ui, app, Palette::new(false), group, &mut Vec::new());
                }
            })
            .textures_delta
            .clear();
        };
        let state = |group| Id::unique(("nav-group", group)).with("collapsed");
        app.pane = true;
        for group in Group::ORDER {
            ctx.data_mut(|d| d.insert_temp(state(group), true));
        }
        draw(&app);
        assert!(ctx.data(|d| d.get_temp::<bool>(state(Group::Pinned)).unwrap_or(false)));
        app.pane = false;
        draw(&app);
        app.pane = true;
        draw(&app);
        for group in Group::ORDER {
            assert!(!ctx.data(|d| d.get_temp::<bool>(state(group)).unwrap_or(false)));
        }
    }

    #[test]
    fn tag_buttons_navigate_manage_or_open_a_new_tab_using_the_original_key() -> std::io::Result<()>
    {
        use crate::tags::{Edit, Tag, sqlite};
        use egui::{Event, PointerButton, RawInput};
        let root = tempfile::tempdir()?;
        let named = |name: &str| Tag {
            name: name.into(),
            order: 0,
            ..Default::default()
        };
        let tags = sqlite::save(root.path(), Edit::Add(named("品質 QA"), None))?;
        let id = tags.id_for_key("品質_qa").unwrap();
        let mut app = Explorer::create(None);
        app.tags = std::sync::Arc::new(sqlite::save(root.path(), Edit::Update(id, named("確認")))?);
        let ctx = egui::Context::default();
        crate::view::install_fonts(&ctx);
        let draw = |app: &Explorer, events| {
            let mut out = Vec::new();
            ctx.run_ui(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let mut panel = child(ui, rect(10., 10., 240., 300.), "test-tags");
                    children(&mut panel, app, Palette::new(false), Group::Tags, &mut out);
                },
            )
            .textures_delta
            .clear();
            out
        };
        let click = |app: &Explorer, button| {
            let pos = pos2(110., 30.);
            let event = |pressed| Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Default::default(),
            };
            draw(app, vec![Event::PointerMoved(pos), event(true)]);
            draw(app, vec![event(false)])
        };
        for expanded in [true, false] {
            app.pane = expanded;
            draw(&app, vec![]);
            assert!(matches!(click(&app, PointerButton::Secondary).as_slice(),
                [Message::ShowTags(Some(key))] if *key == id));
            assert!(matches!(click(&app, PointerButton::Middle).as_slice(),
                [Message::OpenInTab(path)] if path == Path::new("tag:品質_qa")));
            let mut events = click(&app, PointerButton::Primary);
            assert!(matches!(events.as_slice(),
                [Message::Navigate(path)] if path == Path::new("tag:品質_qa")));
            app.update(
                events.pop().unwrap(),
                &crate::worker::Workers::new(ctx.clone()),
            );
            assert_eq!(app.tabs.len(), 1);
            assert_eq!(
                app.tabs[app.active].history.location(),
                Some(Path::new("tag:品質_qa"))
            );
            assert!(app.tag_dialog.is_none());
        }
        Ok(())
    }

    fn place(label: &str, path: &str) -> Place {
        Place {
            cloud: false,
            capacity: None,
            label: label.into(),
            path: path.into(),
            network: false,
        }
    }

    #[test]
    fn pins_translate_only_default_names_at_known_locations() {
        let locations = [place("ダウンロード", r"D:\Downloads")];
        let mut favorite = Favorite::new(&locations[0].path);
        assert_eq!(favorite_name(&favorite, &locations), "ダウンロード");
        favorite.name = "作業用".into();
        assert_eq!(favorite_name(&favorite, &locations), "作業用");
        let custom = Favorite::new(Path::new(r"E:\Downloads"));
        assert_eq!(favorite_name(&custom, &locations), "Downloads");
        let mut bin = Favorite::new(Path::new(fast_explorer::navigation::BIN));
        bin.name = "Recycle Bin".into();
        assert_eq!(favorite_name(&bin, &locations), "ごみ箱");
        let mut network = Favorite::new(Path::new("SHELL:networkplacesfolder"));
        network.name = "Network".into();
        assert_eq!(favorite_name(&network, &locations), "ネットワーク");
        network.name = "職場".into();
        assert_eq!(favorite_name(&network, &locations), "職場");
        let mut tag = Favorite::new(Path::new("tag:資料/部署"));
        tag.name = "tag:資料/部署".into();
        assert_eq!(favorite_name(&tag, &locations), "資料/部署");
        tag.name = "職場の資料".into();
        assert_eq!(favorite_name(&tag, &locations), "職場の資料");
    }

    #[test]
    fn named_and_unnamed_drives_are_distinct_from_network_drives() {
        let mut drive = place("C:", r"C:\");
        drive.capacity = Some((1, 2));
        assert_eq!(drive_name(&drive), "ローカルディスク (C:)");
        drive.label = "OS (C:)".into();
        assert_eq!(drive_name(&drive), "OS (C:)");
        let mut network = place("Z:", r"Z:\");
        network.network = true;
        assert_eq!(drive_name(&network), "Z:");
    }
}
