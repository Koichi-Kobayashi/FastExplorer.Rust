//! お気に入りを探す画面と、登録内容を編集する画面。
use super::*;
use crate::library::{Edit as ChangeFavorite, Favorite, Library};

pub struct Dialog {
    query: String,
    draft: Option<Favorite>,
    focus: bool,
    selected: usize,
    composing: bool,
}

impl Dialog {
    pub fn new(library: &Library, path: Option<&Path>) -> Self {
        Self {
            query: String::new(),
            draft: path.map(|p| library.find(p).cloned().unwrap_or_else(|| Favorite::new(p))),
            focus: true,
            selected: 0,
            composing: false,
        }
    }

    pub fn show(&mut self, ui: &Ui, app: &Explorer, out: &mut Vec<Message>) -> bool {
        let mut close = false;
        let mut enter = false;
        let mut move_by = 0;
        ui.ctx().input(|i| {
            let mut ime = self.composing;
            for e in &i.events {
                if let egui::Event::Ime(event) = e {
                    ime = true;
                    self.composing =
                        matches!(event,egui::ImeEvent::Preedit{text,..} if !text.is_empty());
                }
            }
            if !ime {
                close = i.key_pressed(egui::Key::Escape);
                enter = i.key_pressed(egui::Key::Enter);
                move_by = isize::from(i.key_pressed(egui::Key::ArrowDown))
                    - isize::from(i.key_pressed(egui::Key::ArrowUp));
            }
        });
        let p = Palette::themed(ui.visuals().dark_mode, app.preferences.scheme);
        let height = (ui.max_rect().height() - 155.0).clamp(120.0, 350.0);
        let modal = egui::Modal::new(Id::unique("favorites")).show(ui.ctx(), |ui| {
            ui.set_width(520.0);
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            if let Some(f) = &mut self.draft {
                let exists = app.library.find(&f.path).is_some();
                ui.heading(if exists {
                    tr("お気に入りの編集")
                } else {
                    tr("お気に入りに追加")
                });
                ui.add(egui::Label::new(f.path.to_string_lossy()).truncate())
                    .on_hover_text(f.path.display().to_string());
                let name = ui.add(
                    TextEdit::singleline(&mut f.name)
                        .id_salt("favorite-name")
                        .hint_text(tr("表示名"))
                        .desired_width(f32::INFINITY),
                );
                if std::mem::take(&mut self.focus) {
                    name.request_focus()
                }
                ui.checkbox(&mut f.pinned, tr("ナビゲーションにピン留め"));
                ui.horizontal(|ui| {
                    let valid = !f.name.trim().is_empty() && !f.name.contains(char::is_control);
                    if ui
                        .add_enabled(
                            valid,
                            egui::Button::new(if exists { tr("保存") } else { tr("追加") }),
                        )
                        .clicked()
                        || (valid && enter && name.lost_focus())
                    {
                        out.push(Message::FavoriteEdit(ChangeFavorite::Save(f.clone())));
                        close = true;
                    }
                    if ui.button(tr("キャンセル")).clicked() {
                        close = true
                    }
                    if exists && ui.button(tr("お気に入りから削除")).clicked() {
                        out.push(Message::FavoriteEdit(ChangeFavorite::Remove(
                            f.path.clone(),
                        )));
                        close = true;
                    }
                });
                return;
            }
            ui.horizontal(|ui| {
                ui.heading(tr("お気に入り"));
                if let Some(path) = app.tabs[app.active]
                    .history
                    .location()
                    .filter(|p| Favorite::accepts(p))
                    && ui
                        .button(if app.library.find(path).is_some() {
                            tr("現在の登録を編集")
                        } else {
                            tr("現在のフォルダーを追加")
                        })
                        .clicked()
                {
                    out.push(Message::Favorites(Some(path.into())));
                    close = true;
                }
                if ui.button(tr("閉じる")).clicked() {
                    close = true
                }
            });
            let query = ui.add(
                TextEdit::singleline(&mut self.query)
                    .id_salt("favorite-search")
                    .hint_text(tr("名前またはパスで検索"))
                    .desired_width(f32::INFINITY),
            );
            if std::mem::take(&mut self.focus) {
                query.request_focus()
            }
            if query.changed() {
                self.selected = 0;
            }
            let items = app.library.search(&self.query);
            self.selected = self
                .selected
                .saturating_add_signed(move_by)
                .min(items.len().saturating_sub(1));
            if items.is_empty() {
                ui.label(if app.library.favorites.is_empty() {
                    tr("お気に入りはありません")
                } else {
                    tr("一致する項目はありません")
                });
            }
            ScrollArea::vertical().max_height(height).show(ui, |ui| {
                let mut group = None;
                for (index, f) in items.iter().enumerate() {
                    if group != Some(f.pinned) {
                        ui.strong(if f.pinned {
                            tr("ピン留め済み")
                        } else {
                            tr("その他")
                        });
                        group = Some(f.pinned);
                    }
                    ui.push_id(f.path.as_os_str(), |ui| {
                        let (_, line) = ui.allocate_space(vec2(ui.available_width(), 47.0));
                        let area =
                            rect(line.left(), line.top(), line.width() - 108.0, line.height());
                        let display = sidebar::favorite_name(f, &app.places.0);
                        let response = hit(ui, area, ui.scope_id().with("open"), display)
                            .on_hover_text(f.path.display().to_string());
                        if index == self.selected {
                            ui.painter().rect_filled(area, 5, p.selection);
                            if move_by != 0 || query.changed() {
                                response.scroll_to_me(None);
                            }
                        } else if response.hovered() {
                            ui.painter().rect_filled(area, 5, p.hover);
                        }
                        label(
                            ui,
                            area.shrink2(vec2(8.0, 0.0)).with_max_y(area.top() + 24.0),
                            display,
                            p.text,
                            14.0,
                        );
                        label(
                            ui,
                            area.shrink2(vec2(8.0, 0.0)).with_min_y(area.top() + 24.0),
                            &f.path.to_string_lossy(),
                            p.muted,
                            12.0,
                        );
                        let button =
                            |n: f32| rect(area.right() + n * 36.0, line.top() + 7.0, 32.0, 32.0);
                        if response.clicked()
                            || (index == self.selected && enter && query.lost_focus())
                        {
                            out.push(Message::Navigate(f.path.clone()));
                            close = true;
                        }
                        if tool(
                            ui,
                            p,
                            button(0.0),
                            if f.pinned { '\u{e77a}' } else { '\u{e718}' },
                            if f.pinned {
                                tr("ピン留めを外す")
                            } else {
                                tr("ピン留め")
                            },
                            true,
                        ) {
                            let mut edited = (*f).clone();
                            edited.pinned = !f.pinned;
                            out.push(Message::FavoriteEdit(ChangeFavorite::Save(edited)));
                            self.focus = true;
                        }
                        if tool(ui, p, button(1.0), '\u{e8f1}', tr("新しいタブで開く"), true)
                            || response.middle_clicked()
                        {
                            out.push(Message::OpenInTab(f.path.clone()));
                            close = true;
                        }
                        if tool(ui, p, button(2.0), '\u{e70f}', "編集・削除", true) {
                            self.draft = Some((*f).clone());
                            self.focus = true;
                        }
                    });
                }
            });
        });
        close || modal.backdrop_response.clicked()
    }
}
