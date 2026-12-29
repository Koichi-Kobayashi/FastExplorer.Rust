//! タグの設定と検索。同じダイアログを一覧・タブ・サイドバーから開ける。
use super::*;
use crate::tags::{Edit as TagEdit, Tag, Tags, Targets};
use std::sync::{Arc, Weak};

pub(super) fn color(tag: &Tag) -> Color {
    let [r, g, b] = tag.color;
    Color::from_rgb(r, g, b)
}

/// DB の読み込み前や、タグが削除された後も、キーからタブを識別できるようにする。
pub(super) fn location_title<'a>(path: &'a Path, tags: &'a Tags) -> std::borrow::Cow<'a, str> {
    if let Some(key) = fast_explorer::navigation::tag_key(path)
        && let Some(id) = tags.id_for_key(key)
        && let Some(tag) = tags.definitions.get(&id)
    {
        return tag.name.as_str().into();
    }
    location_label(path)
}

pub(super) fn tab(
    ui: &mut Ui,
    p: Palette,
    key: &str,
    view: &mut crate::app::tag_view::Results,
    tags: &Tags,
    out: &mut Vec<Message>,
) {
    let tag = view.id.and_then(|id| tags.definitions.get(&id));
    let items = view.items.as_deref();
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
        let title = tag.map_or(key, |t| t.name.as_str());
        ui.add(egui::Label::new(egui::RichText::new(title).strong()).truncate())
            .on_hover_text(format!("tag:{key}"));
        if let Some(items) = items {
            ui.weak(crate::language::item_count(items.len()));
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
        return;
    };
    if items.is_empty() {
        ui.weak(tr("項目はありません"));
        return;
    }
    ScrollArea::vertical()
        .id_salt(("tag-items", key))
        .show_rows(ui, 30., items.len(), |ui, rows| {
            for i in rows {
                let item = &items[i];
                let path = item.path.as_ref();
                let (r, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::click());
                if view.selected == Some(i) || response.hovered() {
                    ui.painter().rect_filled(
                        r,
                        4,
                        if view.selected == Some(i) {
                            p.active_tab
                        } else {
                            p.hover
                        },
                    );
                }
                let icon = if item.directory {
                    '\u{e8b7}'
                } else {
                    '\u{e8a5}'
                };
                glyph(ui, r.with_max_x(r.left() + 30.), icon, p.muted, 15.);
                let text = r.with_min_x(r.left() + 34.);
                let split = text.left() + text.width() * 0.4;
                label(
                    ui,
                    text.with_max_x(split - 6.),
                    &fast_explorer::navigation::location_name(path),
                    p.text,
                    14.,
                );
                label(
                    ui,
                    text.with_min_x(split),
                    &path.to_string_lossy(),
                    p.muted,
                    13.,
                );
                if response.clicked() {
                    view.selected = Some(i);
                }
                if response.double_clicked() {
                    out.push(if item.directory {
                        Message::Navigate(path.into())
                    } else {
                        Message::OpenRecent(path.into())
                    });
                } else if response.middle_clicked() && item.directory {
                    out.push(Message::OpenInTab(path.into()));
                }
                response.on_hover_text(path.to_string_lossy());
            }
        });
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
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, text));
    let v = ui.visuals();
    if selected || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(
            r,
            5,
            if selected {
                v.selection.bg_fill
            } else {
                v.widgets.hovered.weak_bg_fill
            },
        );
    }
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
    for tag in tags.badges(path).take(3) {
        if area.width() < 42.0 {
            break;
        }
        let dot = area.with_min_x(area.right() - 15.0);
        glyph(ui, dot, '\u{e8ec}', color(tag), 12.0);
        if ui.rect_contains_pointer(dot) {
            ui.interact(
                dot,
                ui.scope_id().with(("badge", path, &tag.name)),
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
    results: Vec<Arc<Path>>,
    selected: Option<PathBuf>,
    changes: std::collections::BTreeMap<u64, bool>,
    draft: Option<(Option<u64>, Tag)>,
    targets: Option<Targets>,
    confirm: Option<u64>,
    filter: Option<u64>,
    query: String,
    focus: bool,
}

impl Dialog {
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
        if let Some(path) = &self.selected {
            ui.heading(tr("タグの割り当て"));
            ui.label(path.to_string_lossy());
            ui.separator();
            ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                for (&id, tag) in tags.ordered() {
                    let original = tags.has(path, id);
                    let mut checked = self.changes.get(&id).copied().unwrap_or(original);
                    ui.horizontal(|ui| {
                        ui.colored_label(color(tag), "●");
                        if ui.checkbox(&mut checked, &tag.name).changed() {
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
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!self.changes.is_empty(), egui::Button::new(tr("保存")))
                    .clicked()
                {
                    out.push(Message::TagEdit(TagEdit::Set(
                        path.clone(),
                        std::mem::take(&mut self.changes),
                    )));
                    done = true;
                }
                done |= ui.button(tr("キャンセル")).clicked();
            });
            if done {
                self.changes.clear();
                self.selected = None;
            }
            return false;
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
                ui.add(egui::DragValue::new(&mut tag.order).range(0..=i32::MAX as u32));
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
                    .add_enabled(
                        editable && !name.is_empty() && !duplicate,
                        egui::Button::new(button),
                    )
                    .clicked()
                {
                    let edit = match *id {
                        Some(key) => TagEdit::Update(key, tag.clone()),
                        None => TagEdit::Add(tag.clone(), self.targets.clone()),
                    };
                    out.push(Message::TagEdit(edit));
                    cancel = true;
                }
                cancel |= ui.button(tr("キャンセル")).clicked();
            });
            if cancel {
                self.draft = None;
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
                        out.push(Message::TagEdit(TagEdit::Remove(id)));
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
        if tags.definitions.is_empty() {
            ui.weak(tr("まだタグがありません。「新しいタグ」から作成できます。"));
        }
        ScrollArea::vertical()
            .id_salt("definitions")
            .max_height(height * 0.4)
            .show(ui, |ui| {
                if list_button(
                    ui,
                    tr("すべてのタグ"),
                    ui.available_width(),
                    self.filter.is_none(),
                    &[],
                )
                .clicked()
                {
                    self.filter = None;
                }
                for (&id, tag) in tags.ordered() {
                    ui.horizontal(|ui| {
                        let response = list_button(
                            ui,
                            &tag.name,
                            ui.available_width() - 132.,
                            self.filter == Some(id),
                            &[tag],
                        );
                        // サイドバーから一覧の下の方のタグを開いたときも、選択行を最初に見せる。
                        if self.filter == Some(id) && self.snapshot.strong_count() == 0 {
                            response.scroll_to_me(None);
                        }
                        if response.clicked() {
                            self.filter = Some(id);
                        }
                        if ui
                            .add_enabled(tags.can_edit(id), egui::Button::new(tr("編集")))
                            .on_disabled_hover_text(tr("システムタグは編集・削除できません"))
                            .clicked()
                        {
                            self.draft = Some((Some(id), tag.clone()));
                            self.focus = true;
                        }
                        if ui
                            .add_enabled(tags.can_remove(id), egui::Button::new(tr("削除")))
                            .on_disabled_hover_text(remove_hint(tags, id))
                            .clicked()
                        {
                            self.confirm = Some(id);
                        }
                    });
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
