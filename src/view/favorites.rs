//! お気に入りを探す画面と、登録内容を編集する画面。
use super::*;
use crate::library::{Edit as ChangeFavorite, Favorite, Library};

fn pin(favorite: &Favorite) -> Message {
    let mut edited = favorite.clone();
    edited.pinned = !edited.pinned;
    Message::FavoriteEdit(ChangeFavorite::Save(edited))
}

// ピン一覧と検索結果のどちらからでも、同じ登録に対して直接操作する。
// 登録の削除はファイル操作に渡さず、お気に入りの保存処理だけに送る。
pub(super) fn menu(response: &Response, p: Palette, f: &Favorite, nested: bool) -> Option<Message> {
    if !nested && !response.secondary_clicked() && !response.context_menu_opened() {
        return None;
    }
    let mut action = None;
    // egui の共有枠は1つ。縮小時は親のピン一覧が使用中のため、子だけ別に開閉する。
    let ctx = &response.ctx;
    let key = response.id.with("pin-context");
    let mut open = true;
    let mut popup = egui::Popup::context_menu(response);
    if nested {
        let pass = ctx.cumulative_pass_nr();
        let pos = if response.secondary_clicked() {
            response.interact_pointer_pos()?
        } else {
            let (last, pos) = ctx.data(|d| d.get_temp::<(u64, egui::Pos2)>(key))?;
            if last + 1 != pass {
                return None;
            }
            pos
        };
        ctx.data_mut(|d| d.insert_temp(key, (pass, pos)));
        popup = popup.at_position(pos).open_bool(&mut open);
    }
    popup
        .width(214.)
        .frame(
            egui::Frame::popup(&response.ctx.global_style())
                .fill(p.list)
                .stroke((1., p.stroke)),
        )
        .show(|ui| {
            if ui.button(tr("新しいタブで開く")).clicked() {
                action = Some(Message::OpenInTab(f.path.clone()));
            } else if ui
                .button(tr(if f.pinned {
                    "ピン留めを外す"
                } else {
                    "ピン留め"
                }))
                .clicked()
            {
                action = Some(pin(f));
            } else if ui.button(tr("編集")).clicked() {
                action = Some(Message::Favorites(Some(f.path.clone())));
            } else if ui.button(tr("お気に入りから削除")).clicked() {
                action = Some(Message::FavoriteEdit(ChangeFavorite::Remove(
                    f.path.clone(),
                )));
            }
            if action.is_some() {
                ui.close();
            }
        });
    if !open {
        ctx.data_mut(|d| d.remove::<(u64, egui::Pos2)>(key));
    }
    action
}

pub struct Dialog {
    query: String,
    draft: Option<Favorite>,
    focus: bool,
    selected: usize,
    selected_path: Option<PathBuf>,
    composing: bool,
}

impl Dialog {
    pub fn new(library: &Library, path: Option<&Path>) -> Self {
        Self {
            query: String::new(),
            draft: path.map(|p| library.find(p).cloned().unwrap_or_else(|| Favorite::new(p))),
            focus: true,
            selected: 0,
            selected_path: None,
            composing: false,
        }
    }

    // 保存は非同期。通知までの間に再描画されても、ピンの移動後は同じ場所を開く。
    fn select_result(&mut self, items: &[&Favorite], changed: bool, move_by: isize) -> bool {
        let previous = self.selected;
        if changed {
            self.selected = 0;
            self.selected_path = None;
        } else if let Some(path) = &self.selected_path
            && let Some(index) = items
                .iter()
                .position(|f| f.path.as_os_str() == path.as_os_str())
        {
            self.selected = index;
        }
        self.selected = self
            .selected
            .saturating_add_signed(move_by)
            .min(items.len().saturating_sub(1));
        let path = items.get(self.selected).map(|f| f.path.as_os_str());
        if self.selected_path.as_ref().map(|p| p.as_os_str()) != path {
            self.selected_path = path.map(PathBuf::from);
        }
        changed || move_by != 0 || self.selected != previous
    }

    pub fn show(&mut self, ui: &Ui, app: &Explorer, out: &mut Vec<Message>) -> bool {
        let mut close = false;
        let mut enter = false;
        let mut move_by = 0;
        let menu_open = egui::Popup::is_any_open(ui.ctx());
        ui.ctx().input(|i| {
            let mut ime = self.composing;
            for e in &i.events {
                if let egui::Event::Ime(event) = e {
                    ime = true;
                    self.composing =
                        matches!(event,egui::ImeEvent::Preedit{text,..} if !text.is_empty());
                }
            }
            if !ime && !menu_open {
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
            let items = app
                .library
                .search(&self.query, |f| sidebar::favorite_name(f, &app.places.0));
            let scroll = self.select_result(&items, query.changed(), move_by);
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
                            if scroll {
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
                        if (menu_open || response.secondary_clicked())
                            && let Some(action) = menu(&response, p, f, false)
                        {
                            if matches!(action, Message::FavoriteEdit(_)) {
                                self.selected_path = Some(f.path.clone());
                                self.focus = true;
                            } else {
                                close = true;
                            }
                            out.push(action);
                        } else if response.clicked()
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
                            out.push(pin(f));
                            self.selected_path = Some(f.path.clone());
                            self.focus = true;
                        }
                        if tool(ui, p, button(1.0), '\u{e8f1}', tr("新しいタブで開く"), true)
                            || response.middle_clicked()
                        {
                            out.push(Message::OpenInTab(f.path.clone()));
                            close = true;
                        }
                        if tool(ui, p, button(2.0), '\u{e70f}', tr("編集"), true) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton};
    use std::sync::Arc;

    #[test]
    fn translated_search_keeps_the_saved_name_and_path_available() {
        let mut f = Favorite::new(Path::new(r"C:\移動先\登録先"));
        f.name = "ダウンロード".into();
        let place = fast_explorer::shell::Place {
            path: r"c:/移動先/登録先/".into(),
            label: f.name.clone(),
            cloud: false,
            capacity: None,
            network: false,
        };
        let library = Library {
            favorites: vec![f],
            ..Default::default()
        };
        for language in crate::language::Language::all() {
            language.with_active(|| {
                for query in [tr("ダウンロード"), "ダウンロード", "移動先"] {
                    let found = library.search(query, |item| {
                        sidebar::favorite_name(item, std::slice::from_ref(&place))
                    });
                    assert_eq!(found.len(), 1, "{}", language.code());
                    assert_eq!(found[0].name, "ダウンロード");
                }
            });
        }
    }

    fn action_click(pos: egui::Pos2, button: PointerButton) -> Vec<Event> {
        let press = |pressed| Event::PointerButton {
            pos,
            pressed,
            button,
            modifiers: Default::default(),
        };
        vec![Event::PointerMoved(pos), press(true), press(false)]
    }

    #[test]
    fn right_click_actions_use_the_clicked_favorite_in_list_and_compact_pins() {
        for nested in [false, true] {
            for name in [
                "新しいタブで開く",
                "ピン留めを外す",
                "編集",
                "お気に入りから削除",
            ] {
                let ctx = egui::Context::default();
                let mut favorite = Favorite::new(Path::new(r"C:\登録"));
                favorite.pinned = true;
                let draw = |events| {
                    let mut action = None;
                    let mut frame = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(rect(0., 0., 640., 420.)),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            let response =
                                hit(ui, rect(10., 10., 180., 42.), Id::unique("row"), "登録");
                            action = menu(&response, Palette::new(false), &favorite, nested);
                        },
                    );
                    frame.textures_delta.clear();
                    let at = frame.shapes.iter().find_map(|s| match &s.shape {
                        egui::Shape::Text(t) if t.galley.text() == name => {
                            Some(t.pos + t.galley.size() * 0.5)
                        }
                        _ => None,
                    });
                    (at, action)
                };
                draw(vec![]);
                assert!(
                    draw(action_click(pos2(60., 28.), PointerButton::Secondary))
                        .1
                        .is_none()
                );
                let target = draw(vec![]).0.expect("右クリックで操作を表示");
                let action = draw(action_click(target, PointerButton::Primary)).1;
                match action {
                    Some(Message::OpenInTab(p)) if name == "新しいタブで開く" => {
                        assert_eq!(p, favorite.path)
                    }
                    Some(Message::Favorites(Some(p))) if name == "編集" => {
                        assert_eq!(p, favorite.path)
                    }
                    Some(Message::FavoriteEdit(ChangeFavorite::Save(f)))
                        if name == "ピン留めを外す" =>
                    {
                        assert!(!f.pinned);
                        assert_eq!(f.path, favorite.path);
                    }
                    Some(Message::FavoriteEdit(ChangeFavorite::Remove(p)))
                        if name == "お気に入りから削除" =>
                    {
                        assert_eq!(p, favorite.path)
                    }
                    _ => panic!("操作対象が違います {name}"),
                }
            }
        }
    }

    #[test]
    fn enter_after_async_pin_reorder_opens_the_same_search_result() {
        let ctx = egui::Context::default();
        crate::view::install_fonts(&ctx);
        let mut app = Explorer::create(None);
        let mut library = Library::default();
        for path in [r"C:\結果1", r"C:\別", r"C:\結果2", r"C:\結果3"] {
            library.favorites.push(Favorite::new(Path::new(path)));
        }
        let mut dialog = Dialog::new(&library, None);
        dialog.query = "結果".into();
        let before = library.search(&dialog.query, |f| &f.name);
        dialog.select_result(&before, false, 1);
        let target = before[1].path.clone();
        let Message::FavoriteEdit(change) = pin(before[1]) else {
            unreachable!()
        };
        // 保存完了前の描画では選択位置を変えない。
        assert!(!dialog.select_result(&before, false, 0));
        library.apply(change).unwrap();
        app.library = Arc::new(library);
        let mut draw = |events| {
            let mut out = Vec::new();
            ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(rect(0., 0., 900., 720.)),
                    events,
                    ..Default::default()
                },
                |ui| {
                    dialog.show(ui, &app, &mut out);
                },
            )
            .textures_delta
            .clear();
            out
        };
        draw(vec![]);
        draw(vec![]);
        let result = draw(vec![Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }]);
        assert!(matches!(result.as_slice(), [Message::Navigate(p)] if *p == target));
        assert_eq!(dialog.selected, 0);
        assert_eq!(app.library.favorites[2].path, target);
    }
}
