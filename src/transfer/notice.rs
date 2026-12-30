//! 転送前の確認と、Windows が通知した結果だけに基づく完了案内。
use super::*;
use crate::journal::copies::{MAX_BYTES, MAX_ITEMS};

#[derive(Default)]
pub(super) struct Estimate {
    items: usize,
    bytes: u64,
    first: Option<PathBuf>,
}

impl Estimate {
    // 比較のためにフォルダーの中身を全件走査しない。実際の履歴は公開名で報告する。
    pub(super) fn add(&mut self, path: &Path, size: u64) {
        self.items += 1;
        self.bytes = self.bytes.saturating_add(size);
        if self.first.is_none() && (self.items > MAX_ITEMS || self.bytes > MAX_BYTES) {
            self.first = Some(path.into());
        }
    }

    pub(super) fn exceeded(&self) -> bool {
        self.first.is_some()
    }
}

impl Plan {
    pub(super) fn has_notice(&self) -> bool {
        self.estimate.exceeded() || self.layout.delegated().len() != 0
    }
}

pub(crate) fn details(ui: &mut Ui, text: &str) {
    let size = ui.ctx().content_rect().size();
    ui.set_max_width((size.x - 90.).clamp(120., 560.));
    crate::view::ScrollArea::vertical()
        .max_height((size.y * 0.45).clamp(60., 300.))
        .show(ui, |ui| ui.add(egui::Label::new(text).wrap()));
}

fn path_label(ui: &mut Ui, path: &Path) {
    let text = path.to_string_lossy();
    ui.add(egui::Label::new(text.as_ref()).truncate())
        .on_hover_ui(|ui| details(ui, &text));
}

impl Review {
    pub(super) fn show_notice(&mut self, ui: &Ui, out: &mut Vec<Message>) {
        let mut cancel = false;
        let mut accept = false;
        let response = egui::Modal::new(egui::Id::unique("transfer-summary")).show(ui.ctx(), |ui| {
            let size = ui.ctx().content_rect().size();
            ui.set_width((size.x - 74.).clamp(240., 700.));
            ui.spacing_mut().item_spacing = egui::vec2(8., 6.);
            ui.heading(tr("転送前の確認"));
            ui.strong(tr("転送先"));
            path_label(ui, &self.plan.destination);
            crate::view::ScrollArea::vertical()
                .id_salt("transfer-notice")
                .max_height((size.y - 185.).clamp(70., 420.))
                .show(ui, |ui| {
                    let count = self.plan.layout.delegated().len();
                    if count > 0 {
                        ui.strong(fill("Windows で結合するフォルダー {0} 件", count));
                        ui.label(tr("競合は Windows が処理します。結合した内容はこのアプリでは元に戻せません。"));
                        for path in self.plan.layout.delegated().take(3) {
                            path_label(ui, path);
                        }
                        if count > 3 {
                            ui.label("…");
                        }
                    }
                    if let Some(path) = &self.plan.estimate.first {
                        ui.label(tr("コピー履歴は 1 操作につき 4,096 項目、256 MiB までです。上限を超えたコピーは元に戻せません。"));
                        path_label(ui, path);
                    }
                });
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                cancel = ui.button(tr("キャンセル")).clicked();
                accept = ui.button(tr("続行")).clicked();
            });
        });
        if response.should_close() || cancel {
            out.clear();
            out.push(Message::ResolveTransfer(false));
        } else if accept {
            self.acknowledged = true;
            if self.choices.is_empty() {
                out.push(Message::ResolveTransfer(true));
            } else {
                ui.ctx().request_repaint();
            }
        }
    }
}

pub(super) fn failure(error: &str, confirmed: usize, waiting: usize, target: &Path) -> String {
    // Shell の一括処理内の成否は推測しない。未着手は後続のバッチのみ。
    let mut message = tr(error).to_owned();
    if confirmed > 0 {
        message.push_str("  ");
        message.push_str(&fill("転送先で確認した項目 {0} 件", confirmed));
    }
    if waiting > 0 {
        message.push_str("  ");
        message.push_str(&fill("未着手 {0} 件", waiting));
    }
    format!("{message}  {}　{}", tr("転送先"), target.display())
}

pub(crate) fn history_note(status: &str, outcome: &Outcome) -> String {
    let count = fill(
        "取り消し対象外のコピーが {0} 件あります",
        outcome.unrecorded,
    );
    let scope = if outcome.history.is_empty() {
        tr("Ctrl+Z は前の履歴が対象です。")
    } else {
        tr("Ctrl+Z は記録済みの項目だけが対象です。")
    };
    let mut note = format!("{count}  {scope}  {status}");
    for path in &outcome.unrecorded_paths {
        note.push_str("  ");
        note.push_str(&path.to_string_lossy());
    }
    if outcome.unrecorded > outcome.unrecorded_paths.len() {
        note.push_str(" …");
    }
    note
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_estimate_prompts_only_beyond_the_count_or_size_limit() {
        let path = Path::new(r"C:\選択\資料.dat");
        let mut estimate = Estimate::default();
        for _ in 0..MAX_ITEMS {
            estimate.add(path, 0);
        }
        assert!(!estimate.exceeded());
        estimate.add(path, 0);
        assert!(estimate.exceeded());
        let mut plan = Plan::new(Vec::new(), r"C:\受取".into(), false, None);
        plan.estimate.add(path, MAX_BYTES);
        assert!(!plan.has_notice());
        plan.estimate.add(path, 1);
        assert!(plan.has_notice());
        assert!(matches!(plan.start(false), Message::ReviewTransfer(_)));
    }

    #[test]
    fn long_paths_stay_inside_the_notice_and_escape_cancels_without_a_transfer() {
        let ctx = egui::Context::default();
        crate::view::install_fonts(&ctx);
        let name = "長い名前{0}".repeat(200);
        let path = Path::new(&name);
        let mut plan = Plan::new(Vec::new(), path.into(), false, None);
        plan.estimate.add(path, MAX_BYTES + 1);
        let mut review = Review::new(Arc::new(plan), ctx.clone());
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(770., 440.));
        let mut draw = |events| {
            let mut out = Vec::new();
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut frame = ctx.run_ui(input, |ui| review.show(ui, &mut out));
            frame.textures_delta.clear();
            (frame, out)
        };
        let _ = draw(Vec::new());
        let (frame, messages) = draw(Vec::new());
        assert!(messages.is_empty());
        for button in [tr("続行"), tr("キャンセル")] {
            assert!(frame.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Text(t)
                    if t.galley.text() == button && screen.contains(t.pos)
                        && screen.contains(t.pos + t.galley.size()))
            }));
        }
        let (_, messages) = draw(vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(matches!(
            messages.as_slice(),
            [Message::ResolveTransfer(false)]
        ));
    }

    #[test]
    fn copy_history_reports_exact_total_and_bounded_published_paths() {
        let folder = Path::new(r"C:\受取");
        let mut budget = crate::journal::copies::Budget::default();
        for n in 2..=8 {
            budget.omit(folder, std::ffi::OsStr::new(&format!("資料 ({n}).txt")));
        }
        let mut outcome = Outcome::failed(folder.into());
        outcome.unrecorded = budget.unrecorded;
        outcome.unrecorded_paths = budget.examples;
        assert_eq!(outcome.unrecorded, 7);
        assert_eq!(outcome.unrecorded_paths.len(), 3);
        for language in crate::language::Language::all() {
            language.with_active(|| {
                let note = history_note("ok", &outcome);
                assert!(note.contains('7') && note.contains(r"C:\受取\資料 (2).txt"));
                assert!(!note.contains("(5)") && note.ends_with('…'));
                let error = failure("error", 2, 4, folder);
                assert!(error.contains(&fill("転送先で確認した項目 {0} 件", 2)));
                assert!(error.contains(&fill("未着手 {0} 件", 4)));
                assert!(!failure("error", 0, 0, folder).contains(&fill("未着手 {0} 件", 0)));
            });
        }
    }
}
