//! タブグループの見出しと名前・色の編集。
use super::*;
use crate::app::groups::{Group, GroupAction};

pub struct Editor {
    id: u64,
    original: [u8; 3],
    draft: Group,
    focus: bool,
    composing: bool,
}

impl Editor {
    #[cfg(test)]
    pub fn create(id: u64) -> Self {
        Self::edit(id, Group::default())
    }
    pub fn edit(id: u64, draft: Group) -> Self {
        Self {
            id,
            original: draft.color,
            draft,
            focus: true,
            composing: false,
        }
    }

    pub fn show(&mut self, ui: &Ui, out: &mut Vec<Message>) -> bool {
        let mut close = false;
        let mut enter = false;
        ui.input(|i| {
            let mut ime = self.composing;
            for event in &i.events {
                if let egui::Event::Ime(e) = event {
                    ime = true;
                    self.composing =
                        matches!(e,egui::ImeEvent::Preedit{text,..} if !text.is_empty());
                }
            }
            if !ime {
                enter = i.key_pressed(egui::Key::Enter);
                close = i.key_pressed(egui::Key::Escape);
            }
        });
        let response = egui::Modal::new(Id::unique("group-editor")).show(ui.ctx(), |ui| {
            ui.set_width(360.0);
            ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
            ui.heading(tr("グループ名と色を編集"));
            let field = ui.add(
                TextEdit::singleline(&mut self.draft.name)
                    .hint_text(tr("グループ名"))
                    .desired_width(f32::INFINITY),
            );
            if std::mem::take(&mut self.focus) {
                field.request_focus();
                if let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), field.id) {
                    use egui::text::{CCursor, CCursorRange};
                    state.cursor.set_char_range(Some(CCursorRange::two(
                        CCursor::new(0),
                        CCursor::new(self.draft.name.chars().count()),
                    )));
                    state.store(ui.ctx(), field.id);
                }
            }
            ui.horizontal(|ui| {
                ui.label(tr("色"));
                for rgb in colors(self.original) {
                    let (r, resp) = ui.allocate_exact_size(vec2(25.0, 25.0), Sense::click());
                    ui.painter().circle_filled(
                        r.center(),
                        8.0,
                        Color::from_rgb(rgb[0], rgb[1], rgb[2]),
                    );
                    if self.draft.color == rgb {
                        ui.painter().circle_stroke(
                            r.center(),
                            11.0,
                            (1.5, ui.visuals().text_color()),
                        );
                    }
                    if resp
                        .on_hover_ui(|ui| {
                            ui.label(format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]));
                        })
                        .clicked()
                    {
                        self.draft.color = rgb;
                    }
                }
                ui.color_edit_button_srgb(&mut self.draft.color);
            });
            ui.horizontal(|ui| {
                let valid = !self.draft.name.trim().is_empty()
                    && !self.draft.name.contains(char::is_control);
                let save = ui.add_enabled(valid, egui::Button::new(tr("保存")));
                if !close && (save.clicked() || valid && enter && field.lost_focus()) {
                    self.draft.name = self.draft.name.trim().into();
                    out.push(Message::Group(GroupAction::Change(
                        self.id,
                        self.draft.clone(),
                    )));
                    close = true;
                }
                if ui.button(tr("キャンセル")).clicked() {
                    close = true;
                }
            });
        });
        close || response.backdrop_response.clicked()
    }
}

// WPFと同じ7色を同じ順で並べ、独自色は編集開始時の値に戻せるよう末尾に加える。
fn colors(original: [u8; 3]) -> impl Iterator<Item = [u8; 3]> {
    const SWATCHES: [[u8; 3]; 7] = [
        [30, 144, 255],
        [60, 179, 113],
        [218, 165, 32],
        [255, 69, 0],
        [147, 112, 219],
        [255, 20, 147],
        [128, 128, 128],
    ];
    SWATCHES
        .into_iter()
        .chain((!SWATCHES.contains(&original)).then_some(original))
}

// 保存されるタブグループは変更せず、同じペインの見出しと所属タブだけに仮の色を使う。
pub(super) fn displayed_color(app: &Explorer, id: u64) -> [u8; 3] {
    app.group_editor
        .as_ref()
        .filter(|editor| editor.id == id)
        .map_or_else(|| app.groups[&id].color, |editor| editor.draft.color)
}

#[test]
fn preview_preserves_custom_colors_and_long_names_until_apply() {
    use crate::session::Session;
    use egui::{Event, Key};
    let mut app = Explorer::create(None);
    let custom = [99, 110, 10];
    let group = Group {
        name: "元の名前".into(),
        color: custom,
        expanded: true,
    };
    app.groups.insert(1, group.clone());
    app.groups.insert(2, group.clone());
    app.tabs[0].group = Some(1);
    assert_eq!(colors([30, 144, 255]).count(), 7);
    assert_eq!(colors(custom).last(), Some(custom));
    let text = "日本語📁".repeat(30);
    for key in [Key::Escape, Key::Enter] {
        let mut messages = Vec::new();
        let ctx = egui::Context::default();
        let mut editor = Editor::edit(1, group.clone());
        let mut render = |editor: &mut Editor, events| {
            let mut closed = false;
            ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    closed = editor.show(ui, &mut messages);
                },
            )
            .textures_delta
            .clear();
            closed
        };
        render(&mut editor, vec![]);
        render(&mut editor, vec![Event::Text(text.clone())]);
        assert_eq!(editor.draft.name, text);
        let orange = [255, 69, 0];
        editor.draft.color = orange;
        app.group_editor = Some(editor);
        assert_eq!(displayed_color(&app, 1), orange);
        assert_eq!(displayed_color(&app, 2), custom);
        assert_eq!(Session::capture(&app, None).groups[&1], group);
        let mut editor = app.group_editor.take().unwrap();
        assert!(render(
            &mut editor,
            vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }]
        ));
        assert_eq!(displayed_color(&app, 1), custom);
        if key == Key::Escape {
            assert!(messages.is_empty());
        } else {
            let [Message::Group(GroupAction::Change(1, saved))] = messages.as_slice() else {
                panic!("保存時だけ確定値を通知");
            };
            assert_eq!(saved.name, text);
            assert_eq!(saved.color, orange);
        }
    }
}

pub(super) fn header(
    ui: &mut Ui,
    p: Palette,
    id: u64,
    app: &Explorer,
    size: egui::Vec2,
    out: &mut Vec<Message>,
) -> Rect {
    let g = &app.groups[&id];
    let (_, r) = ui.allocate_space(size);
    let response = hit(ui, r, ui.scope_id().with(("group", id)), &g.name);
    if response.hovered() {
        ui.painter().rect_filled(r.shrink(2.0), 5, p.hover);
    }
    let [red, green, blue] = displayed_color(app, id);
    let y = r.center().y;
    glyph(
        ui,
        rect(r.left() + 3.0, r.top(), 20.0, r.height()),
        if g.expanded { '\u{e70d}' } else { '\u{e76c}' },
        p.muted,
        10.0,
    );
    ui.painter().circle_filled(
        pos2(r.left() + 29.0, y),
        4.0,
        Color::from_rgb(red, green, blue),
    );
    label(ui, r.with_min_x(r.left() + 40.0), &g.name, p.text, 13.0);
    if accessibility::toggle(&response, g.expanded, || format!("TabGroup/{id}")) {
        out.push(Message::Group(GroupAction::Toggle(id)));
    }
    if response.secondary_clicked()
        && let Some(point) = context_menu::cursor_position()
    {
        out.push(Message::GroupMenu(id, point));
    }
    response.on_hover_text(&g.name);
    // 画面外の見出しにもキーボードで移動できるよう、実際の行の範囲を返す。
    r
}
