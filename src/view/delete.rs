//! ごみ箱への移動と完全削除の確認。見出しと配置を揃え、取り消せない操作は「いいえ」を既定にする。
use super::*;

pub(super) fn choice(ui: &mut Ui, permanent: bool) -> Option<bool> {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let no = ui.add_sized(
            [116., 34.],
            egui::Button::new(tr(if permanent {
                "いいえ"
            } else {
                "キャンセル"
            })),
        );
        let yes = ui.add_sized(
            [132., 34.],
            egui::Button::new(tr(if permanent {
                "はい"
            } else {
                "ごみ箱に移動"
            })),
        );
        if permanent && !yes.has_focus() && !no.has_focus() {
            no.request_focus();
        }
        if no.clicked() {
            Some(false)
        } else if yes.clicked() {
            Some(true)
        } else {
            None
        }
    })
    .inner
}

pub(super) fn show(ui: &Ui, edit: &Edit, tab: &Tab, p: Palette) -> Option<Message> {
    let (title, message) = match &edit.kind {
        EditKind::Recycle(_) => {
            let name = tab
                .single_path()
                .and_then(|path| path.file_name().map(|s| s.to_string_lossy().into_owned()))
                .unwrap_or_else(|| {
                    crate::language::selected_count(tab.selection.count(tab.order.visible.len()))
                });
            (
                tr("ごみ箱に移動"),
                crate::language::fill("「{0}」をごみ箱に移動しますか？", name),
            )
        }
        EditKind::Permanent(plan) => plan.question(),
        EditKind::DeleteFailure => (tr("操作を完了できませんでした。"), edit.text.clone()),
        _ => return None,
    };
    let permanent = matches!(edit.kind, EditKind::Permanent(_));
    let dialog =
        egui::Modal::new(ui.scope_id().with(("delete-question", edit.id))).show(ui.ctx(), |ui| {
            let width = (ui.ctx().content_rect().width() - 40.).clamp(280., 424.);
            ui.set_width(width);
            ui.spacing_mut().item_spacing = vec2(8., 12.);
            egui::Frame::NONE
                .fill(p.bar)
                .inner_margin(14.)
                .corner_radius(7)
                .show(ui, |ui| {
                    ui.set_width(width - 28.);
                    ui.horizontal(|ui| {
                        let (_, icon) = ui.allocate_space(vec2(25., 25.));
                        glyph(ui, icon, '\u{e74d}', p.accent, 20.);
                        ui.heading(title);
                    });
                });
            ui.add(egui::Label::new(message).wrap());
            if permanent {
                ui.strong(tr("この操作は元に戻すことができません。"));
            }
            ui.separator();
            if matches!(edit.kind, EditKind::DeleteFailure) {
                let close = ui.add_sized([116., 34.], egui::Button::new(tr("閉じる")));
                close.request_focus();
                return close.clicked().then_some(Message::Cancel);
            }
            choice(ui, permanent).map(|approved| match (approved, permanent) {
                (false, _) => Message::Cancel,
                (true, true) => Message::ConfirmPermanent(edit.id),
                (true, false) => Message::Submit,
            })
        });
    if dialog.should_close() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        Some(Message::Cancel)
    } else {
        dialog.inner
    }
}
