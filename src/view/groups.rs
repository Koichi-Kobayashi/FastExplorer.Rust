//! タブグループの見出しと名前・色の編集。
use super::*;
use crate::app::groups::{Group, GroupAction};

pub struct Editor {
    id: u64,
    creating: bool,
    draft: Group,
    focus: bool,
    composing: bool,
}

impl Editor {
    pub fn create(tab: u64) -> Self {
        Self {
            creating: true,
            ..Self::edit(
                tab,
                Group {
                    name: String::new(),
                    ..Default::default()
                },
            )
        }
    }
    pub fn edit(id: u64, draft: Group) -> Self {
        Self {
            id,
            draft,
            creating: false,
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
            ui.heading(if self.creating {
                tr("新しいタブグループ")
            } else {
                tr("グループ名と色を編集")
            });
            let field = ui.add(
                TextEdit::singleline(&mut self.draft.name)
                    .hint_text(tr("グループ名"))
                    .desired_width(f32::INFINITY)
                    .char_limit(80),
            );
            if std::mem::take(&mut self.focus) {
                field.request_focus();
            }
            ui.horizontal(|ui| {
                ui.label(tr("色"));
                for rgb in [
                    [30, 144, 255],
                    [112, 121, 135],
                    [211, 74, 57],
                    [225, 146, 36],
                    [42, 161, 110],
                    [150, 105, 214],
                    [214, 83, 142],
                ] {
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
                    if resp.clicked() {
                        self.draft.color = rgb;
                    }
                }
                ui.color_edit_button_srgb(&mut self.draft.color);
            });
            ui.horizontal(|ui| {
                let valid = !self.draft.name.trim().is_empty()
                    && !self.draft.name.contains(char::is_control);
                if ui
                    .add_enabled(
                        valid,
                        egui::Button::new(if self.creating {
                            tr("作成")
                        } else {
                            tr("保存")
                        }),
                    )
                    .clicked()
                    || valid && enter && field.lost_focus()
                {
                    self.draft.name = self.draft.name.trim().into();
                    let group = self.draft.clone();
                    out.push(Message::Group(if self.creating {
                        GroupAction::Create(self.id, group)
                    } else {
                        GroupAction::Change(self.id, group)
                    }));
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

pub(super) fn header(
    ui: &mut Ui,
    p: Palette,
    id: u64,
    g: &Group,
    size: egui::Vec2,
    out: &mut Vec<Message>,
) -> Rect {
    let (_, r) = ui.allocate_space(size);
    let response = hit(ui, r, ui.scope_id().with(("group", id)), &g.name);
    if response.hovered() {
        ui.painter().rect_filled(r.shrink(2.0), 5, p.hover);
    }
    let [red, green, blue] = g.color;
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
