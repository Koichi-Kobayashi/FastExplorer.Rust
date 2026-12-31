//! 自ウィンドウ内では egui で宛先を追跡する。ここで Shell にドラッグを渡すと、
//! ドロップが終わるまで自分の一覧を再描画できず、宛先を確定できない。
use super::*;
use crate::{
    app::tag_view::{Action, Results, TaggedSelection},
    file_drop::{TabProbe, captured_pointer},
};

pub(super) struct Drag {
    row: usize,
    selected: TaggedSelection,
    pending: Option<(egui::Pos2, egui::Vec2)>,
    probe: Option<(usize, TabProbe)>,
}

#[derive(Clone, Copy)]
pub(super) struct Pointer {
    pub pos: egui::Pos2,
    pub released: bool,
}

impl Pointer {
    fn read(ui: &Ui) -> Option<(Option<egui::Pos2>, Self)> {
        let (press, pos, released) = ui.input(|i| {
            if !i.focused
                || i.key_pressed(egui::Key::Escape)
                || i.modifiers.alt
                || i.modifiers.shift
                || i.pointer.button_down(egui::PointerButton::Secondary)
                || i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::WindowFocused(false)))
            {
                return None;
            }
            // 高速な操作では押下と移動、さらに解放も同じフレームに届く。
            // egui の press_origin は解放時には消えるので元のイベントを使う。
            let mut press = None;
            let mut release = None;
            for event in &i.events {
                if let egui::Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pressed,
                    pos,
                    modifiers,
                } = event
                {
                    if modifiers.alt || modifiers.shift || release.is_some() {
                        return None;
                    }
                    if *pressed {
                        press = Some(*pos);
                    } else {
                        release = Some(*pos);
                    }
                }
            }
            (release.is_some() || i.pointer.primary_down()).then(|| {
                (
                    press,
                    release.or_else(|| i.pointer.latest_pos()),
                    release.is_some(),
                )
            })
        })?;
        Some((
            press,
            Self {
                pos: pos.or_else(|| captured_pointer(ui))?,
                released,
            },
        ))
    }
}

impl Drag {
    pub fn track(
        ui: &Ui,
        view: &mut Results,
        body: Rect,
        cols: &Columns,
        enabled: bool,
    ) -> Option<Pointer> {
        let previous = view.interaction.local_drag.take();
        if !enabled || view.loading() {
            return None;
        }
        let (press, pointer) = Pointer::read(ui)?;
        let mut drag = if let Some(pos) = press {
            let table = &view.table;
            let name = cols.cell(
                body.translate(vec2(-table.horizontal_offset, 0.)),
                Column::Name,
            );
            if !body.intersect(ui.clip_rect()).intersect(name).contains(pos) {
                return None;
            }
            let index = ((pos.y - body.top() + table.offset) / table.row_height()) as usize;
            Self {
                row: *table.order.visible.get(index)?,
                selected: view.drag_snapshot()?,
                pending: Some((pos, file_drag::drag_threshold(ui.ctx().pixels_per_point()))),
                probe: None,
            }
        } else {
            previous.filter(|drag| view.holds_drag(&drag.selected))?
        };
        if let Some((origin, threshold)) = drag.pending.take() {
            let delta = (pointer.pos - origin).abs();
            if delta.x < threshold.x && delta.y < threshold.y {
                if !pointer.released {
                    drag.pending = Some((origin, threshold));
                    view.interaction.local_drag = Some(drag);
                }
                return None;
            }
            drag.selected = view.begin_local_drag(drag.row)?;
        }
        view.interaction.local_drag = Some(drag);
        Some(pointer)
    }

    pub fn update(
        ui: &Ui,
        view: &mut Results,
        pointer: Pointer,
        landing: Option<(usize, Rect)>,
        p: Palette,
        out: &mut Vec<Message>,
    ) {
        let Some(mut drag) = view.interaction.local_drag.take() else {
            return;
        };
        if !out.is_empty() || !view.holds_drag(&drag.selected) {
            return;
        };
        if !ui.ctx().content_rect().contains(pointer.pos) {
            // 一度だけ渡す。Shell 側でボタンを離したあとに二重転送しない。
            if !pointer.released {
                out.push(view.action(drag.row, Action::DragCopy));
            }
            return;
        }
        let previous = drag.probe.take();
        if let Some((row, outline)) = landing
            && (!pointer.released || previous.as_ref().is_none_or(|(i, _)| *i == row))
            && let Some((mut transfer, probe)) = view.offer_local_copy(
                &drag.selected,
                row,
                previous.map(|(_, probe)| probe),
                ui.ctx(),
            )
        {
            if pointer.released {
                if !probe.rejected() {
                    transfer.tab_probe = Some(probe);
                    out.push(Message::DropFiles(transfer));
                }
                return;
            } else if probe.rejected() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
            }
            // 拒否済みでも同じ宛先を毎フレーム検査し直さない。
            if probe.ready() {
                file_drag::paint_target(
                    ui,
                    p,
                    outline,
                    &transfer.destination,
                    pointer.pos,
                    transfer.effect,
                );
            }
            drag.probe = Some((row, probe));
        } else {
            ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
        }
        if !pointer.released {
            view.interaction.local_drag = Some(drag);
        }
    }
}
