//! 実パスの解決中に選択・押下が変わった場合、Shell に古いドラッグを渡さない。
use super::*;
use crate::file_drop::{TabProbe, Transfer, ole::Hover};
use eframe::egui;
use fast_explorer::shell::menu::Prepared;
use std::sync::OnceLock;

impl Item {
    // タグの仮想パスは宛先にしない。一覧を作った時点の実フォルダーを固定する。
    pub(crate) fn offer_drop(
        &self,
        hover: &Hover,
        previous: Option<TabProbe>,
        ctx: &egui::Context,
    ) -> Option<(Transfer, TabProbe)> {
        let Identity::Item(source) = self.identity.as_ref()? else {
            return None;
        };
        if !self.directory {
            return None;
        }
        let effect = hover.confirm(&self.path, false)?;
        let transfer = hover.transfer(self.path.to_path_buf(), false, effect)?;
        let probe = match previous {
            Some(old) if old.matches(&transfer) => old,
            // 離した瞬間の行入れ替わりや、直前のホバーがないドロップは受け付けない。
            _ if hover.released => return None,
            _ => TabProbe::start_checked(&transfer, ctx, Some(source.clone())),
        };
        hover.set_probe(probe.clone());
        // 拒否済みの検証結果もホバー中は保持し、毎フレームの再照会を避ける。
        (!hover.released || !probe.rejected()).then_some((transfer, probe))
    }
}

#[derive(Clone)]
pub(super) struct Drag {
    pressed_at: f64,
    prepared: Arc<OnceLock<Result<Prepared, String>>>,
}

impl Drag {
    pub(super) fn begin(ctx: &egui::Context) -> Option<Self> {
        let drag = Self {
            pressed_at: ctx.input(|i| i.pointer.press_start_time())?,
            prepared: Arc::default(),
        };
        drag.held(ctx).then_some(drag)
    }

    pub(super) fn held(&self, ctx: &egui::Context) -> bool {
        !egui::Popup::is_any_open(ctx)
            && ctx.input(|i| {
                i.focused
                    && i.pointer.press_start_time() == Some(self.pressed_at)
                    && i.pointer.primary_down()
                    && !i.pointer.primary_released()
                    && !i.pointer.button_down(egui::PointerButton::Secondary)
                    && !i.key_pressed(egui::Key::Escape)
                    && !i.modifiers.alt
                    && !i.modifiers.shift
            })
    }

    // PIDL の生成はワーカー側。低速なファイルシステムで待った後も全件照合する。
    pub(super) fn prepare(self, selection: &TaggedSelection, task: &Task) -> bool {
        let result = Prepared::prepare(&selection.paths(), || task.is_cancelled())
            .map_err(|e| e.to_string());
        selection.validate(task, Action::DragCopy) && self.prepared.set(result).is_ok()
    }

    pub(super) fn start(&self) -> Result<(), String> {
        if let Some(result) = self.prepared.get() {
            result
                .as_ref()
                .map_err(Clone::clone)?
                .drag_copy()
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

impl Results {
    pub fn poll_drag(&mut self, ui: &egui::Ui) {
        if self
            .pending
            .as_ref()
            .and_then(|p| p.drag.as_ref())
            .is_some_and(|d| !ui.is_enabled() || !d.held(ui.ctx()))
        {
            self.pending = None;
        }
    }
}
