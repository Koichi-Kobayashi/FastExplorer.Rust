//! 実パスの解決中に選択・押下が変わった場合、Shell に古いドラッグを渡さない。
use super::*;
use crate::file_drop::{Effect, Items, TabProbe, Transfer, ole::Hover};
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
                    && !i
                        .pointer
                        .latest_pos()
                        .is_some_and(|p| i.content_rect().contains(p))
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

impl TaggedSelection {
    pub(crate) fn same_drag(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.rows, &other.rows) && Arc::ptr_eq(&self.selection, &other.selection)
    }

    pub(crate) fn can_copy(&self, cancelled: impl Fn() -> bool) -> bool {
        self.validate_until(Action::DragCopy, cancelled)
    }
}

impl Results {
    // 同じ UI スレッドで Shell のドラッグを開始すると、戻るまで宛先の行を
    // 描画・判定できない。ウィンドウ内では選択のスナップショットだけを持つ。
    pub(crate) fn drag_snapshot(&self) -> Option<TaggedSelection> {
        Some(TaggedSelection {
            rows: self.items.clone()?,
            selection: self.table.selection.clone(),
        })
    }

    pub(crate) fn begin_local_drag(&mut self, row: usize) -> Option<TaggedSelection> {
        if self.loading()
            || !matches!(
                self.items.as_ref()?.get(row)?.identity,
                Some(Identity::Item(_))
            )
        {
            return None;
        }
        self.context_select(row);
        self.drag_snapshot()
    }

    pub(crate) fn holds_drag(&self, selected: &TaggedSelection) -> bool {
        !self.loading() && selected.matches(self)
    }

    pub(crate) fn offer_local_copy(
        &self,
        selected: &TaggedSelection,
        folder_row: usize,
        previous: Option<TabProbe>,
        ctx: &egui::Context,
    ) -> Option<(Transfer, TabProbe)> {
        if !self.holds_drag(selected) || selected.selection.contains(folder_row) {
            return None;
        }
        let item = selected.rows.get(folder_row)?;
        let Identity::Item(source) = item.identity.as_ref()? else {
            return None;
        };
        if !item.directory {
            return None;
        }
        let transfer = Transfer {
            tab_probe: None,
            items: Items::Tagged(selected.clone()),
            destination: item.path.to_path_buf(),
            effect: Effect::Copy,
        };
        let probe = previous
            .filter(|old| old.matches(&transfer))
            .unwrap_or_else(|| TabProbe::start_checked(&transfer, ctx, Some(source.clone())));
        Some((transfer, probe))
    }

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
