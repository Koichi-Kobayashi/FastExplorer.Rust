//! 既存ウィンドウへのタブ移動。座標は受け側のDPIと、直前に描いたタブ欄で判定する。
use super::*;
use crate::app::TabSlot;
use fast_explorer::navigation::Generation;
use std::{fs::File, io::Write, path::PathBuf};
use windows::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::ScreenToClient,
};

pub(super) struct Receipt {
    right: bool,
    id: u64,
    path: PathBuf,
    generation: Generation,
    previous: u64,
    previous_side: bool,
    touched: bool,
    pipe: File,
}

impl Desktop {
    fn destination(&self, pos: egui::Pos2) -> Option<(bool, TabSlot)> {
        if self.split
            && let Some(right) = &self.right
            && let Some(slot) = right.view.tab_slot(&right.explorer, pos)
        {
            return Some((true, slot));
        }
        self.left
            .view
            .tab_slot(&self.left.explorer, pos)
            .map(|slot| (false, slot))
    }

    pub(super) fn receive_tab(
        &mut self,
        hwnd: HWND,
        scale: f32,
        session: session::Session,
        point: Option<POINT>,
        pipe: File,
    ) {
        let position = if let Some(mut point) = point {
            // 送信側の画面倍率は使わない。座標変換失敗時は受け渡し自体を中止する。
            if !unsafe { ScreenToClient(hwnd, &mut point) }.as_bool() {
                return;
            }
            Some(egui::pos2(point.x as f32 / scale, point.y as f32 / scale))
        } else {
            None
        };
        self.receive_at(session, position, pipe);
    }

    pub(super) fn receive_at(
        &mut self,
        session: session::Session,
        position: Option<egui::Pos2>,
        mut pipe: File,
    ) {
        if self.modal_owner().is_some() || self.active().explorer.edit.is_some() {
            return;
        }
        let (right, slot) = if let Some(pos) = position {
            let Some(target) = self.destination(pos) else {
                // タブ欄以外へのドロップと明示できた場合だけ送信側で新しい窓を開く。
                let _ = pipe.write_all(&[2]);
                return;
            };
            target
        } else {
            let right = self.right_active;
            (
                right,
                TabSlot {
                    index: self.active().explorer.tabs.len(),
                    group: None,
                },
            )
        };
        let previous_side = self.right_active;
        let pane = self.pane(right);
        let app = &mut pane.explorer;
        let previous = app.tabs[app.active].id;
        if let Some((id, path)) = app.accept_tab(session, slot, &pane.workers) {
            let generation = app.tabs[app.active].request;
            self.right_active = right;
            self.tab_receipt = Some(Receipt {
                right,
                id,
                path,
                generation,
                previous,
                previous_side,
                touched: false,
                pipe,
            });
        }
    }

    pub(super) fn finish_tab_receipt(&mut self, ctx: &egui::Context) {
        let Some(mut receipt) = self.tab_receipt.take() else {
            return;
        };
        if receipt.right && !self.split {
            return;
        }
        let active = self.right_active;
        let app = &mut self.pane(receipt.right).explorer;
        let tab = &app.tabs[app.active];
        // 読み込みを待つ間に別の場所へ移動したタブを、元の転送要求で閉じない。
        if tab.id != receipt.id || tab.request != receipt.generation {
            return;
        }
        receipt.touched |= active != receipt.right
            || ctx.input(|input| {
                input.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::PointerButton { pressed: true, .. }
                            | egui::Event::Key { pressed: true, .. }
                            | egui::Event::Text(_)
                            | egui::Event::MouseWheel { .. }
                    )
                })
            });
        // 読み込み失敗時は絞り込みの結果が届かない。即座に失敗を返して待機を解く。
        if tab.loading || (tab.error.is_none() && tab.filtering()) {
            self.tab_receipt = Some(receipt);
            return;
        }
        let success = tab.error.is_none() && tab.history.location() == Some(receipt.path.as_path());
        let acknowledged = receipt.pipe.write_all(&[u8::from(success)]).is_ok();
        if (!success || !acknowledged)
            && !receipt.touched
            && app.discard_import(receipt.id, receipt.previous, receipt.generation)
        {
            self.right_active = receipt.previous_side && self.split;
            ctx.request_repaint();
        }
    }
}
