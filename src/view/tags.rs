//! タグの設定と検索。同じダイアログを一覧・タブ・サイドバーから開ける。
use super::*;
use crate::tags::{Edit as TagEdit, Tag, Tags, Targets};
use std::sync::{Arc, Weak};

mod interaction;
pub(crate) use interaction::Interaction;

pub(super) fn color(tag: &Tag) -> Color {
    let [r, g, b] = tag.color;
    Color::from_rgb(r, g, b)
}

/// DB の読み込み前や、タグが削除された後も、キーからタブを識別できるようにする。
pub(super) fn location_title<'a>(path: &'a Path, tags: &'a Tags) -> std::borrow::Cow<'a, str> {
    if let Some(key) = fast_explorer::navigation::tag_key(path)
        && let Some(id) = tags.id_for_key(key)
        && tags.definitions.contains_key(&id)
    {
        return tags.label(id).into();
    }
    location_label(path)
}

pub(super) struct Details<'a> {
    pub(super) delete_focus: &'a mut delete::Focus,
    pub tags: &'a Tags,
    pub settings: &'a columns::Settings,
    pub drag: &'a mut Option<ColumnDrag>,
    pub preferences: crate::preferences::Preferences,
    pub can_resize: bool,
}

pub(super) fn tab(
    ui: &mut Ui,
    p: Palette,
    key: &str,
    view: &mut crate::app::tag_view::Results,
    details: Details<'_>,
    out: &mut Vec<Message>,
) -> isize {
    use crate::app::tag_view::Action;
    let Details {
        delete_focus,
        tags,
        settings,
        drag,
        preferences,
        can_resize,
    } = details;
    let tag = view.id.and_then(|id| tags.definitions.get(&id));
    let data = view.items.clone();
    let items = data.as_deref();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.;
        let (icon, _) = ui.allocate_exact_size(vec2(20., 26.), Sense::hover());
        glyph(
            ui,
            icon,
            '\u{e8ec}',
            tag.map(color).unwrap_or(p.accent),
            16.,
        );
        let title = view.id.map_or(key, |id| tags.label(id));
        ui.add(egui::Label::new(egui::RichText::new(title).strong()).truncate())
            .on_hover_text(format!("tag:{key}"));
        if let Some(items) = items {
            ui.weak(crate::language::item_count(items.len()));
            let count = view.table.selection.count(items.len());
            if count != 0 {
                ui.weak(crate::language::selected_count(count));
            }
        }
        if let Some(id) = view.id
            && ui.button(tr("タグの管理")).clicked()
        {
            out.push(Message::ShowTags(Some(id)));
        }
    });
    ui.separator();
    let Some(items) = items else {
        ui.weak(if view.loading() {
            tr("読み込み中…")
        } else {
            tr("読み込みに失敗しました")
        });
        return 1;
    };
    if items.is_empty() {
        ui.weak(tr("項目はありません"));
        return 1;
    }
    let size = view.table.font_size;
    let clock = crate::dates::Clock::new(preferences.dates);
    let row = view.table.row_height();
    let (_, header) = ui.allocate_space(vec2(ui.available_width(), HEADER));
    let list = ui.available_rect_before_wrap();
    let mut cols = Columns::new(
        // 自動幅の名前列から引くのは初期幅だけ。パスの幅変更が名前列の縮小に
        // 相殺されると、広いウィンドウでつまみがポインターに追従しなくなる。
        list.with_max_x(list.right() - interaction::PathColumn::default().width),
        size,
        settings.layout.for_cloud(false),
        settings.widths(view.table.folder_key),
        preferences.full_row,
    );
    view.interaction.path.insert(&mut cols);
    view.poll_drag(ui);
    let enabled = ui.is_enabled() && !egui::Popup::is_any_open(ui.ctx());
    if can_resize && enabled {
        cols.drag(ui, &view.table, header, drag, out);
    } else {
        *drag = None;
    }
    let body = cols.body(ui, list, items.len() as f32 * row);
    delete_focus.body = Some(body.intersect(ui.clip_rect()));
    let width = cols.total.max(body.width());
    let mut sub = child(ui, list, "tag-rows");
    if let Some(pos) = view.table.reveal_position.take() {
        view.table.offset = reveal_offset(view.table.offset, body.height(), pos, row);
    }
    let preview = interaction::selection(
        ui,
        view,
        body,
        &cols,
        enabled && can_resize && drag.is_none(),
    );
    let scroll = ScrollArea::both()
        .id_salt(("tag-items", key))
        .auto_shrink([false, false])
        .list_body(list, body)
        .scroll_offset(vec2(view.table.horizontal_offset, view.table.offset))
        .animated(false)
        .show_rows(&mut sub, row, items.len(), |ui, rows| {
            ui.set_clip_rect(ui.clip_rect().intersect(body));
            ui.set_min_width(width);
            for position in rows.clone() {
                let i = view.table.order.visible[position];
                let item = &items[i];
                let path = item.path.as_ref();
                let (_, r) = ui.allocate_space(vec2(width, row));
                // 仮想スクロールで画面内の行番号が変わってもメニューの対象は固定する。
                let response = ui.interact(
                    r,
                    ui.scope_id()
                        .with(("tag-row", key, std::ptr::from_ref(items), path)),
                    Sense::click_and_drag(),
                );
                let modifiers = accessibility::selection_modifiers(&response);
                let name = cols.cell(r, Column::Name);
                if preview.is_none() {
                    if response.secondary_clicked() {
                        view.context_select(i);
                    } else if response.middle_clicked() {
                        view.select(i);
                    } else if response.clicked() {
                        view.click(i, modifiers.ctrl, modifiers.shift);
                    } else if enabled
                        && can_resize
                        && !view.loading()
                        && response.drag_started_by(egui::PointerButton::Primary)
                        && ui.input(|i| {
                            !i.modifiers.alt
                                && !i.modifiers.shift
                                && i.pointer
                                    .press_origin()
                                    .is_some_and(|pos| name.intersect(body).contains(pos))
                        })
                    {
                        view.context_select(i);
                        out.push(view.action(i, Action::DragCopy));
                    }
                }
                let previous = view.table.selection.contains(i);
                let selected = preview
                    .as_ref()
                    .map_or(previous, |v| v.selected(position, previous));
                if selected || response.hovered() {
                    ui.painter()
                        .rect_filled(r, 4, if selected { p.active_tab } else { p.hover });
                }
                if view.table.row_focus && view.table.cursor == Some(i) {
                    ui.painter()
                        .rect_stroke(r, 4, (1., p.accent), egui::StrokeKind::Inside);
                }
                let entry = &view.table.entries[i];
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::Button,
                        true,
                        selected,
                        path.to_string_lossy(),
                    )
                });
                let icon = if item.directory {
                    '\u{e8b7}'
                } else {
                    '\u{e8a5}'
                };
                glyph(ui, name.with_max_x(name.left() + 22.), icon, p.muted, 15.);
                let text = name.with_min_x(name.left() + 26.);
                label(ui, text, &entry.name.to_string_lossy(), p.text, size);
                let full_path = view.interaction.path.cell(&cols, r);
                if ui.is_rect_visible(full_path) {
                    label(ui, full_path, &path.to_string_lossy(), p.muted, size);
                }
                for c in cols.layout.order {
                    let cell = cols.cell(r, c);
                    if !cell.is_positive() || !ui.is_rect_visible(cell) {
                        continue;
                    }
                    match c {
                        Column::Size => {
                            ui.painter_at(cell).text(
                                cell.right_center(),
                                Align2::RIGHT_CENTER,
                                display_size(entry),
                                FontId::proportional(size),
                                p.text,
                            );
                        }
                        Column::Kind => {
                            if let Some(kind) = kind_text(entry) {
                                label(ui, cell, &kind, p.muted, size);
                            }
                        }
                        Column::Modified | Column::Created => {
                            let time = if c == Column::Modified {
                                entry.modified
                            } else {
                                entry.created
                            };
                            if time != 0 {
                                label(ui, cell, &clock.text(time), p.text, size);
                                if let Some(delay) = clock.refresh_after(time) {
                                    ui.ctx().request_repaint_after(delay);
                                }
                            }
                        }
                        Column::Tags => column(ui, tags, path, cell, p.text, size),
                        _ => {}
                    }
                }
                if preview.is_some() {
                    continue;
                }
                if response.double_clicked() && !modifiers.ctrl && !modifiers.shift {
                    out.push(view.action(i, Action::Open));
                } else if response.middle_clicked() && item.directory {
                    out.push(view.action(i, Action::NewTab));
                }
                if let Some(current_id) = view.id {
                    response.context_menu(|ui| {
                        use crate::preferences::menu::Item as Command;
                        let mut button = |ui: &mut Ui, text: &str, action| {
                            if ui.button(text).clicked() {
                                out.push(view.action(i, action));
                                ui.close();
                            }
                        };
                        let single = view.table.selection.count(items.len()) == 1;
                        // 通常一覧と同じコマンド名・設定順を使い、タグ結果から実行できるものだけを出す。
                        let command = |kind| {
                            let action = match kind {
                                Command::Open => Action::Open,
                                Command::OpenWith => Action::OpenWith,
                                Command::OpenInNewTab => Action::NewTab,
                                Command::OpenInNewWindow => Action::NewWindow,
                                Command::OpenTerminal => Action::Terminal,
                                Command::PinToSidebar => Action::Pin,
                                Command::CopyPath => Action::CopyPath,
                                Command::Copy => Action::Copy,
                                Command::Cut => Action::Cut,
                                Command::Paste => Action::Paste,
                                Command::Tag => Action::Edit,
                                Command::Properties if !single => Action::GroupProperties,
                                Command::Properties => Action::Properties,
                                Command::Delete => Action::Recycle,
                                _ => return None,
                            };
                            action
                                .available(item, single)
                                .then_some((kind.title(), action))
                        };
                        let mut favorites = preferences.menu.items().filter_map(command).peekable();
                        if favorites.peek().is_some() {
                            ui.menu_button(tr("★ よく使う操作"), |ui| {
                                for (label, action) in favorites {
                                    button(ui, label, action);
                                }
                            });
                            ui.separator();
                        }
                        if single {
                            for (label, action) in [
                                Command::Open,
                                Command::OpenWith,
                                Command::OpenInNewTab,
                                Command::OpenInNewWindow,
                                Command::OpenTerminal,
                                Command::PinToSidebar,
                            ]
                            .into_iter()
                            .filter_map(command)
                            {
                                button(ui, label, action);
                            }
                            if path.parent().is_some() {
                                button(ui, tr("上位フォルダー"), Action::Parent);
                            }
                        } else {
                            ui.weak(crate::language::selected_count(
                                view.table.selection.count(items.len()),
                            ));
                        }
                        button(ui, tr("パスをコピー"), Action::CopyPath);
                        ui.separator();
                        button(ui, tr("切り取り（Ctrl+X）"), Action::Cut);
                        button(ui, tr("コピー（Ctrl+C）"), Action::Copy);
                        if single && item.directory && path.parent().is_some() {
                            button(ui, tr("貼り付け（Ctrl+V）"), Action::Paste);
                        }
                        ui.separator();
                        if single {
                            button(ui, tr("タグの割り当てを編集"), Action::Edit);
                        }
                        for (label, add) in
                            [("選択項目に付ける", true), ("選択項目から外す", false)]
                        {
                            ui.menu_button(tr(label), |ui| {
                                ScrollArea::vertical().max_height(300.).show(ui, |ui| {
                                    for (&id, _) in tags.ordered() {
                                        button(ui, tags.label(id), Action::Assign(id, add));
                                    }
                                });
                            });
                        }
                        button(ui, tr("新しいタグを作成…"), Action::Create);
                        button(
                            ui,
                            &format!("{} ({})", tr("選択項目から外す"), tags.label(current_id)),
                            Action::Unassign,
                        );
                        ui.separator();
                        button(ui, tr("ごみ箱へ（Delete）"), Action::Recycle);
                        button(ui, tr("プロパティ"), Action::Properties);
                    });
                }
                response.on_hover_text(path.to_string_lossy());
            }
            rows
        });
    let offset = scroll.state.clamped_offset();
    view.table.offset = offset.y;
    view.table.horizontal_offset = offset.x;
    let y = body.top() + items.len() as f32 * row - offset.y;
    if let Some(preview) = &preview {
        preview.paint(ui, body, p);
    } else if y < body.bottom()
        && ui
            .interact(
                body.with_min_y(y),
                ui.scope_id().with("tag-blank"),
                Sense::click(),
            )
            .clicked()
    {
        view.clear();
    }
    // ヘッダーの通常一覧用 Sort は外へ渡さず、対象を特定するチケットを付ける。
    let mut changes = Vec::new();
    if let Some(sort) = interaction::path_header(
        ui,
        view,
        &cols,
        p,
        header,
        scroll.inner.clone(),
        can_resize && enabled,
    ) {
        out.push(sort);
    }
    if let Some(c) = cols.header(ui, &view.table, p, header, *drag, &mut changes)
        && can_resize
    {
        let width = fit_width(ui, &view.table, c, scroll.inner, &clock, tags, Some(items));
        changes.push(Message::Columns(Change::Width(
            view.table.folder_key,
            c,
            width,
        )));
    }
    for change in changes {
        match change {
            Message::Sort(column) => out.push(view.sort_request(column)),
            Message::Columns(_) | Message::ColumnMenu(_) => out.push(change),
            _ => {}
        }
    }
    ((body.height() / row).floor() as isize - 1).max(1)
}

fn selection(ui: &Ui, response: &egui::Response, selected: bool, text: &str) {
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, text));
    let v = ui.visuals();
    if selected || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(
            response.rect,
            5,
            if selected {
                v.selection.bg_fill
            } else {
                v.widgets.hovered.weak_bg_fill
            },
        );
    }
}

// 名前もパスも左端に揃える。長い場合にだけ全文をヒントで表示する。
fn list_button(
    ui: &mut Ui,
    text: &str,
    width: f32,
    selected: bool,
    tags: &[&Tag],
) -> egui::Response {
    let (r, response) = ui.allocate_exact_size(vec2(width.max(1.), 30.), Sense::click());
    selection(ui, &response, selected, text);
    let v = ui.visuals();
    let mut name = r.shrink2(vec2(8., 0.));
    for &tag in tags {
        glyph(
            ui,
            name.with_max_x(name.left() + 17.),
            '\u{e8ec}',
            color(tag),
            15.,
        );
        name.min.x += 22.;
    }
    let font = FontId::proportional(14.);
    let line = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, v.text_color());
    let clipped = line.size().x > name.width();
    ui.painter_at(name).galley(
        name.left_center() - vec2(0., line.size().y * 0.5),
        line,
        v.text_color(),
    );
    if clipped {
        response.on_hover_text(text)
    } else {
        response
    }
}

// WPF 版の色・表示順・操作列は 80/100/80 DIP が基本。
// 幅の狭い設定ペインでは各列を縮め、必ずタグ名と両ボタンの場所を残す。
fn definition_cells(row: Rect) -> [Rect; 5] {
    let color = (row.width() * 0.13).min(80.);
    let order = (row.width() * 0.23).min(100.);
    let action = (row.width() * 0.18).min(80.);
    let name = row.width() - color - order - action * 2.;
    let mut x = row.left();
    [color, name, order, action, action].map(|width| {
        let cell = rect(x, row.top(), width, row.height());
        x += width;
        cell
    })
}

fn definition_header(ui: &mut Ui, width: f32) {
    let (_, row) = ui.allocate_space(vec2(width, 26.));
    ui.painter()
        .rect_filled(row, 4., ui.visuals().faint_bg_color);
    for (cell, text) in
        definition_cells(row)
            .into_iter()
            .zip(["色", "タグ名", "表示順", "編集", "削除"])
    {
        // 入力欄と同じ訳語を使い、列見出しでは末尾のコロンを外す。
        let title = tr(text).trim_end_matches([':', '：']);
        ui.place(cell, egui::Label::new(title).selectable(false).truncate());
    }
}

fn definition_action(ui: &mut Ui, cell: Rect, text: &str, enabled: bool) -> egui::Response {
    let area = cell.shrink2(vec2(2., 1.));
    let mut button = ui.new_child(UiBuilder::new().max_rect(area).layout(
        egui::Layout::centered_and_justified(egui::Direction::TopDown),
    ));
    button.set_clip_rect(ui.clip_rect().intersect(area));
    button.spacing_mut().button_padding.x = 3.;
    button.spacing_mut().interact_size.x = 0.;
    button
        .add_enabled(enabled, egui::Button::new(text).truncate())
        .on_hover_text(text)
}

fn definition_button(
    ui: &mut Ui,
    id: Id,
    cells: &[Rect; 5],
    tag: &Tag,
    selected: bool,
) -> egui::Response {
    let [icon, name, order, ..] = *cells;
    let response = ui.interact(icon.union(order), id, Sense::click());
    selection(ui, &response, selected, &tag.name);
    if !ui.is_rect_visible(response.rect) {
        return response;
    }
    sidebar::tag_icon(ui, icon.center(), color(tag), ui.visuals().panel_fill);
    let ink = ui.visuals().text_color();
    let mut clipped = false;
    for (cell, value, align) in [
        (name, tag.name.clone(), Align2::LEFT_CENTER),
        (order, tag.order.to_string(), Align2::CENTER_CENTER),
    ] {
        let mut job =
            egui::text::LayoutJob::simple(value, FontId::proportional(14.), ink, cell.width());
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('…');
        let line = ui.painter().layout_job(job);
        clipped |= line.elided;
        let pos = align.align_size_within_rect(line.size(), cell).min;
        ui.painter_at(cell).galley(pos, line, ink);
    }
    if clipped {
        response.on_hover_ui(|ui| {
            ui.label(&tag.name);
            ui.label(format!("{} {}", tr("表示順"), tag.order));
        })
    } else {
        response
    }
}

pub fn column(ui: &Ui, tags: &Tags, path: &Path, mut area: Rect, text: Color, size: f32) {
    for tag in tags.badges(path) {
        if area.width() < 20.0 {
            break;
        }
        glyph(
            ui,
            area.with_max_x(area.left() + 16.0),
            '\u{e8ec}',
            color(tag),
            size,
        );
        area.min.x += 19.0;
        let bounds = ui.painter_at(area).text(
            area.left_center(),
            Align2::LEFT_CENTER,
            &tag.name,
            FontId::proportional(size),
            text,
        );
        area.min.x = bounds.right() + 10.0;
    }
}

// 表示中の行だけ呼び出す。名前が長くてもバッジ用の幅は残す。
pub fn badges(ui: &Ui, tags: &Tags, path: &Path, mut area: Rect) -> Rect {
    for (index, tag) in tags.badges(path).take(3).enumerate() {
        if area.width() < 42.0 {
            break;
        }
        let dot = area.with_min_x(area.right() - 15.0);
        glyph(ui, dot, '\u{e8ec}', color(tag), 12.0);
        if ui.rect_contains_pointer(dot) {
            ui.interact(
                dot,
                ui.scope_id().with(("badge", path, index)),
                Sense::hover(),
            )
            .on_hover_text(&tag.name);
        }
        area.max.x -= 16.0;
    }
    area
}

#[derive(Default)]
pub struct Dialog {
    snapshot: Weak<Tags>,
    // フォーカス復帰で一覧が更新されても、編集中のIDの意味を途中で変えない。
    // Arcで共有するので、割り当て済みのパス一覧は複製しない。
    before: Option<Arc<Tags>>,
    results: Vec<Arc<Path>>,
    selected: Option<PathBuf>,
    // 一覧の Ctrl+K から直接開いた場合は、保存・キャンセルで一覧に戻る。
    direct: bool,
    changes: std::collections::BTreeMap<u64, bool>,
    draft: Option<(Option<u64>, Tag)>,
    targets: Option<Targets>,
    confirm: Option<u64>,
    filter: Option<u64>,
    query: String,
    focus: bool,
}

impl Dialog {
    pub fn assign_tagged(
        path: PathBuf,
        tags: Arc<Tags>,
        selected: crate::app::tag_view::TaggedSelection,
    ) -> Self {
        Self {
            targets: Some(Targets::Tagged(selected)),
            ..Self::assign(path, tags)
        }
    }

    pub fn assign(path: PathBuf, tags: Arc<Tags>) -> Self {
        Self {
            selected: Some(path),
            before: Some(tags),
            direct: true,
            ..Self::default()
        }
    }

    // サイドバーで選んだタグに絞って、既存のタグ検索画面を開く。
    pub fn filtered(filter: Option<u64>) -> Self {
        Self {
            filter,
            ..Self::default()
        }
    }

    pub fn create(targets: Targets) -> Self {
        Self {
            draft: Some((None, Tag::default())),
            targets: Some(targets),
            focus: true,
            ..Self::default()
        }
    }

    pub fn show(&mut self, ui: &Ui, tags: &Arc<Tags>, out: &mut Vec<Message>) -> bool {
        let response = egui::Modal::new(Id::unique("tags")).show(ui.ctx(), |ui| {
            ui.set_width((ui.ctx().content_rect().width() - 64.).clamp(380., 620.));
            ui.spacing_mut().item_spacing = vec2(8., 9.);
            self.content(ui, tags, out, false)
        });
        response.inner || response.should_close()
    }

    // 設定から開いた場合は同じ右ペイン内で編集する。モーダルを重ねて切り替えない。
    pub fn content(
        &mut self,
        ui: &mut Ui,
        tags: &Arc<Tags>,
        out: &mut Vec<Message>,
        embedded: bool,
    ) -> bool {
        let previous = self.filter;
        if self
            .filter
            .is_some_and(|id| !tags.definitions.contains_key(&id))
        {
            self.filter = None;
        }
        let size = ui.ctx().content_rect().size();
        let mut close = false;
        let source = self.before.clone();
        let tags = source.as_ref().unwrap_or(tags);
        if let Some(path) = &self.selected {
            ui.heading(tr("タグの割り当て"));
            ui.label(path.to_string_lossy());
            ui.separator();
            if tags.definitions.is_empty() {
                ui.weak(tr("まだタグがありません。「新しいタグ」から作成できます。"));
            }
            ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                for (&id, tag) in tags.ordered() {
                    let original = tags.has(path, id);
                    let mut checked = self.changes.get(&id).copied().unwrap_or(original);
                    ui.horizontal(|ui| {
                        ui.colored_label(color(tag), "●");
                        if ui.checkbox(&mut checked, tags.label(id)).changed() {
                            if original == checked {
                                self.changes.remove(&id);
                            } else {
                                self.changes.insert(id, checked);
                            }
                        }
                    });
                }
            });
            let mut done = false;
            let mut create = false;
            ui.horizontal(|ui| {
                if self.direct {
                    create = ui
                        .add_enabled(
                            self.changes.is_empty(),
                            egui::Button::new(tr("＋ 新しいタグ")),
                        )
                        .clicked();
                }
                if ui
                    .add_enabled(!self.changes.is_empty(), egui::Button::new(tr("保存")))
                    .clicked()
                {
                    let changes = std::mem::take(&mut self.changes);
                    let edit = if let Some(Targets::Tagged(selected)) = self.targets.take() {
                        TagEdit::SetTagged(selected, changes)
                    } else {
                        TagEdit::Set(path.clone(), changes)
                    };
                    out.push(Message::TagEdit(tags.clone(), edit));
                    done = true;
                }
                done |= ui.button(tr("キャンセル")).clicked();
            });
            if create {
                *self = Self::create(
                    self.targets
                        .take()
                        .unwrap_or_else(|| Targets::Single(path.clone())),
                );
                return false;
            }
            if done {
                self.changes.clear();
                self.selected = None;
                self.before = None;
            }
            return done && self.direct;
        }
        if let Some((id, tag)) = &mut self.draft {
            ui.heading(if id.is_some() {
                tr("タグの編集")
            } else {
                tr("新しいタグを作成")
            });
            ui.separator();
            let field = ui.add(
                TextEdit::singleline(&mut tag.name)
                    .hint_text(tr("タグ名"))
                    .char_limit(80)
                    .desired_width(f32::INFINITY),
            );
            if std::mem::take(&mut self.focus) {
                field.request_focus();
            }
            ui.horizontal(|ui| {
                ui.label(tr("色"));
                ui.color_edit_button_srgb(&mut tag.color);
                let [r, g, b] = tag.color;
                ui.label(format!("#{r:02X}{g:02X}{b:02X}"));
                ui.colored_label(color(tag), tag.name.trim());
            });
            ui.horizontal(|ui| {
                ui.label(tr("表示順"));
                ui.add(
                    egui::DragValue::new(&mut tag.order)
                        .range(i32::MIN..=i32::MAX)
                        .clamp_existing_to_range(false),
                );
                ui.weak(tr("小さい順に表示。同じ場合はタグ名順"));
            });
            let name = tag.name.trim();
            let duplicate = tags
                .definitions
                .iter()
                .any(|(key, t)| Some(*key) != *id && t.name.to_lowercase() == name.to_lowercase());
            if duplicate {
                ui.label(tr("同じ名前のタグがあります"));
            }
            let mut cancel = false;
            ui.horizontal(|ui| {
                let button = if self.targets.is_some() {
                    tr("作成して付ける")
                } else {
                    tr("保存")
                };
                // ダイアログを開いた後に他のウィンドウから更新される場合もある。
                let editable = id.is_none_or(|key| tags.can_edit(key));
                if ui
                    .add_enabled(editable && !name.is_empty(), egui::Button::new(button))
                    .clicked()
                {
                    let edit = match *id {
                        Some(key) => TagEdit::Update(key, tag.clone()),
                        None => TagEdit::Add(tag.clone(), self.targets.clone()),
                    };
                    out.push(Message::TagEdit(tags.clone(), edit));
                    cancel = true;
                }
                cancel |= ui.button(tr("キャンセル")).clicked();
            });
            if cancel {
                self.draft = None;
                self.before = None;
                close = self.targets.is_some();
            }
            return close;
        }
        if let Some(id) = self.confirm {
            ui.heading(tr("タグを削除"));
            if let Some(tag) = tags.definitions.get(&id) {
                let allowed = tags.can_remove(id);
                if allowed {
                    ui.label(crate::language::fill(
                        "タグ「{0}」を削除しますか？",
                        &tag.name,
                    ));
                } else {
                    ui.label(remove_hint(tags, id));
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(allowed, egui::Button::new(tr("タグを削除")))
                        .clicked()
                    {
                        out.push(Message::TagEdit(tags.clone(), TagEdit::Remove(id)));
                        self.filter = None;
                        self.confirm = None;
                    }
                    if ui.button(tr("キャンセル")).clicked() {
                        self.confirm = None;
                    }
                });
            } else {
                self.confirm = None;
            }
            if self.confirm.is_none() {
                self.before = None;
            }
            return false;
        }
        ui.horizontal(|ui| {
            if !embedded {
                ui.heading(tr("タグの管理"));
            }
            if ui.button(tr("＋ 新しいタグ")).clicked() {
                self.draft = Some((None, Tag::default()));
                self.focus = true;
            }
        });
        ui.separator();
        let height = if embedded {
            (size.y - 370.).clamp(140., 600.)
        } else {
            (size.y - 260.).clamp(120., 380.)
        };
        // 共通の縦スクロールバーに最後の削除ボタンが重ならないようにする。
        let width = (ui.available_width() - scroll::gutter(ui, ui.max_rect())).max(1.);
        if tags.definitions.is_empty() {
            ui.weak(tr("まだタグがありません。「新しいタグ」から作成できます。"));
        } else {
            definition_header(ui, width);
        }
        ScrollArea::vertical()
            .id_salt("definitions")
            // 内容幅に合わせて縮むと、上で確保したスクロールバーの余白まで消えてしまう。
            .auto_shrink([false, true])
            .max_height(height * 0.4)
            .show(ui, |ui| {
                if list_button(ui, tr("すべてのタグ"), width, self.filter.is_none(), &[]).clicked()
                {
                    self.filter = None;
                }
                for (&id, tag) in tags.ordered() {
                    let (row_id, row) = ui.allocate_space(vec2(width, 30.));
                    let cells = definition_cells(row);
                    let selected = self.filter == Some(id);
                    let label = tags.label(id);
                    let display = (label != tag.name).then(|| Tag {
                        name: label.to_owned(),
                        ..tag.clone()
                    });
                    let response = definition_button(
                        ui,
                        row_id,
                        &cells,
                        display.as_ref().unwrap_or(tag),
                        selected,
                    );
                    // サイドバーから一覧の下の方のタグを開いたときも、選択行を最初に見せる。
                    if selected && self.snapshot.strong_count() == 0 {
                        response.scroll_to_me(None);
                    }
                    if response.clicked() {
                        self.filter = Some(id);
                    }
                    if definition_action(ui, cells[3], tr("編集"), tags.can_edit(id))
                        .on_disabled_hover_text(tr("システムタグは編集・削除できません"))
                        .clicked()
                    {
                        self.draft = Some((Some(id), tag.clone()));
                        self.before = Some(tags.clone());
                        self.focus = true;
                    }
                    if definition_action(ui, cells[4], tr("削除"), tags.can_remove(id))
                        .on_disabled_hover_text(remove_hint(tags, id))
                        .clicked()
                    {
                        self.confirm = Some(id);
                        self.before = Some(tags.clone());
                    }
                }
            });
        ui.separator();
        let input = ui.add(
            TextEdit::singleline(&mut self.query)
                .hint_text(tr("タグ名・ファイル名・パスで検索"))
                .desired_width(f32::INFINITY),
        );
        // 検索条件か読み込み済みのデータが変わったフレームだけ検索する。
        if previous != self.filter
            || input.changed()
            || !self.snapshot.ptr_eq(&Arc::downgrade(tags))
        {
            self.results = tags.search(self.filter, &self.query);
            self.snapshot = Arc::downgrade(tags);
        }
        let paths = &self.results;
        ui.strong(format!("{}  ({})", tr("タグ付きの項目"), paths.len()));
        ScrollArea::vertical()
            .id_salt(("tagged", self.filter, &self.query))
            .max_height(height * 0.6)
            .show_rows(ui, 30.0, paths.len(), |ui, rows| {
                for i in rows {
                    let path = paths[i].as_ref();
                    let badges: Vec<_> = tags.badges(path).take(3).collect();
                    if list_button(
                        ui,
                        &path.to_string_lossy(),
                        ui.available_width(),
                        false,
                        &badges,
                    )
                    .on_hover_ui(|ui| {
                        for tag in badges {
                            ui.colored_label(color(tag), &tag.name);
                        }
                        ui.label(tr("タグの割り当てを編集"));
                    })
                    .clicked()
                    {
                        self.selected = Some(path.into());
                        self.before = Some(tags.clone());
                    }
                }
            });
        ui.separator();
        !embedded && ui.button(tr("閉じる")).clicked()
    }
}

fn remove_hint(tags: &Tags, id: u64) -> &'static str {
    if tags.can_edit(id) {
        tr("使用中のタグは削除できません")
    } else {
        tr("システムタグは編集・削除できません")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Language;
    use egui::{Event, PointerButton, RawInput, Shape};

    #[test]
    fn direct_assignment_closes_on_save_or_cancel_and_keeps_the_opening_snapshot()
    -> std::io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let initial = Arc::new(crate::tags::sqlite::save(
            tmp.path(),
            TagEdit::Add(
                Tag {
                    name: "確認".into(),
                    ..Tag::default()
                },
                None,
            ),
        )?);
        let id = initial.id_for_key("確認").unwrap();
        let target = tmp.path().join("資料.txt");
        let newer = Arc::new(Tags::default());
        for save in [true, false] {
            let ctx = egui::Context::default();
            crate::view::install_fonts(&ctx);
            let mut dialog = Dialog::assign(target.clone(), initial.clone());
            dialog.changes.insert(id, true);
            let mut draw = |events| {
                let mut messages = vec![];
                let mut closed = false;
                let mut frame = ctx.run_ui(
                    RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_width(520.);
                        closed = dialog.content(ui, &newer, &mut messages, false);
                    },
                );
                frame.textures_delta.clear();
                (closed, messages, frame.shapes)
            };
            let label = tr(if save { "保存" } else { "キャンセル" });
            let (_, _, shapes) = draw(vec![]);
            let pos = shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    Shape::Text(t) if t.galley.text() == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap();
            let event = |pressed| Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: Default::default(),
            };
            draw(vec![Event::PointerMoved(pos), event(true)]);
            let (closed, messages, _) = draw(vec![event(false)]);
            assert!(closed);
            if save {
                assert!(matches!(messages.as_slice(),
                    [Message::TagEdit(before, TagEdit::Set(path, changes))]
                    if Arc::ptr_eq(before, &initial) && path == &target && changes.get(&id) == Some(&true)));
            } else {
                assert!(messages.is_empty());
            }
        }
        Ok(())
    }

    #[test]
    fn definition_columns_fit_narrow_and_wide_panels_in_every_language() {
        let ctx = egui::Context::default();
        crate::view::install_fonts(&ctx);
        let tag = Tag {
            name: "日本語の長いタグ名😀".repeat(5),
            order: i64::from(i32::MAX),
            ..Default::default()
        };
        for language in Language::all() {
            let previous = language.activate();
            for width in [210., 360., 680.] {
                let mut frame = ctx.run_ui(RawInput::default(), |ui| {
                    let mut panel = child(ui, rect(10., 10., width, 150.), "test-tags");
                    definition_header(&mut panel, width);
                    let (id, row) = panel.allocate_space(vec2(width, 30.));
                    let cells = definition_cells(row);
                    assert!(cells.iter().all(|cell| cell.is_positive()));
                    assert!((cells[4].right() - row.right()).abs() < 0.01);
                    let filter = definition_button(&mut panel, id, &cells, &tag, false);
                    let edit = definition_action(&mut panel, cells[3], tr("編集"), true);
                    let delete = definition_action(&mut panel, cells[4], tr("削除"), true);
                    assert!(filter.rect.right() <= edit.rect.left());
                    assert!(edit.rect.right() <= delete.rect.left());
                    assert!(delete.rect.right() <= row.right() + 0.5);
                    assert!(panel.min_rect().width() <= width + 0.5);
                });
                // 描画テストでは GPU を使わないので、フォントの転送データを明示的に破棄する。
                frame.textures_delta.clear();
                for label in ["色", "タグ名", "表示順", "編集", "削除"] {
                    let header = tr(label).trim_end_matches([':', '：']);
                    assert!(
                        frame.shapes.iter().any(|shape| {
                            matches!(&shape.shape, Shape::Text(t) if t.galley.text() == header)
                        }),
                        "{} {header}",
                        language.code()
                    );
                }
                assert!(frame.shapes.iter().any(|shape| {
                    matches!(&shape.shape, Shape::Text(t) if t.galley.text() == "2147483647")
                }));
            }
            previous.activate();
        }
    }

    #[test]
    fn definition_order_filters_without_triggering_edit_or_remove() {
        let ctx = egui::Context::default();
        crate::view::install_fonts(&ctx);
        let tag = Tag {
            name: "テスト".into(),
            ..Default::default()
        };
        let row = rect(20., 40., 260., 30.);
        let cells = definition_cells(row);
        let draw = |events, enabled| {
            let mut clicks = [false; 3];
            let mut frame = ctx.run_ui(
                RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    let id = ui.scope_id().with("test-tag");
                    clicks = [
                        definition_button(ui, id, &cells, &tag, false).clicked(),
                        definition_action(ui, cells[3], tr("編集"), enabled).clicked(),
                        definition_action(ui, cells[4], tr("削除"), enabled).clicked(),
                    ];
                },
            );
            frame.textures_delta.clear();
            clicks
        };
        for enabled in [true, false] {
            draw(vec![], enabled);
            for (index, cell) in cells.iter().enumerate() {
                let pos = cell.center();
                let button = |pressed| Event::PointerButton {
                    pos,
                    pressed,
                    button: PointerButton::Primary,
                    modifiers: Default::default(),
                };
                draw(vec![Event::PointerMoved(pos), button(true)], enabled);
                assert_eq!(
                    draw(vec![button(false)], enabled),
                    [index < 3, index == 3 && enabled, index == 4 && enabled,]
                );
            }
        }
    }
}
