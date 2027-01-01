//! ごみ箱からの外部ドラッグ。元のパスを通常の転送処理に渡さない。
use super::*;
use std::{
    sync::Weak,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub enum Drag {
    Prepare(Arc<()>),
    Ready(Arc<()>, Arc<Result<recycle::PreparedDrag, String>>),
    Refresh(Arc<()>),
}

pub(super) struct Pending {
    token: Arc<()>,
    pressed_at: f64,
    selection: Weak<BTreeSet<usize>>,
    task: Option<Task>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.cancel();
        }
    }
}

fn held(ctx: &egui::Context, pressed_at: f64) -> bool {
    ctx.input(|i| {
        i.focused
            // 他のタブを見ている間に離して押し直した場合も前の操作を引き継がない。
            && i.pointer.press_start_time() == Some(pressed_at)
            && i.pointer.primary_down()
            && !i.pointer.primary_released()
            && !i.pointer.button_down(egui::PointerButton::Secondary)
            && !i.key_pressed(egui::Key::Escape)
    })
}

impl Dialog {
    pub(super) fn begin_drag(&mut self, position: usize, pressed_at: f64, out: &mut Vec<Message>) {
        // 選択済みの行をつかんだ場合は複数選択を解除しない。
        let row = self.order.row(position, self.explorer_order);
        if !self.selection.contains(&row) {
            self.select(position, false, false);
        }
        let token = Arc::new(());
        self.drag = Some(Pending {
            token: token.clone(),
            pressed_at,
            selection: Arc::downgrade(&self.selection),
            task: None,
        });
        out.push(Message::BinDrag(Drag::Prepare(token)));
    }

    fn accepts_drag(&self, token: &Arc<()>) -> bool {
        self.can_act()
            && !self.blocked()
            && self.drag.as_ref().is_some_and(|drag| {
                Arc::ptr_eq(&drag.token, token)
                    && drag.selection.ptr_eq(&Arc::downgrade(&self.selection))
            })
    }

    pub(super) fn poll_drag(&mut self, ui: &Ui, out: &mut Vec<Message>) {
        if let Some(drag) = self.drag.as_ref()
            && (!ui.is_enabled() || self.blocked() || !held(ui.ctx(), drag.pressed_at))
        {
            self.drag = None;
        }
        // 外部 Shell の反映を待ち、300ms 後とその 700ms 後に再照合する。
        // ワーカーを sleep で占有せず、確認や別操作が進行中なら次の描画へ延期。
        if let Some((due, again)) = self.drag_refresh {
            let now = Instant::now();
            if now < due {
                ui.ctx().request_repaint_after(due - now);
            } else if ui.is_enabled()
                && !self.pending()
                && !self.blocked()
                && self.drag.is_none()
                && !ui.input(|i| i.pointer.any_down())
            {
                self.drag_refresh = again.then(|| (now + Duration::from_millis(700), false));
                out.push(Message::BinDrag(Drag::Refresh(self.request.clone())));
            }
        }
    }
}

pub fn handle_drag(app: &mut Explorer, action: Drag, workers: &Workers) {
    if app.busy || app.edit.is_some() || app.modal_open() {
        return;
    }
    let Some(bin) = app.tabs[app.active].bin.as_mut() else {
        return;
    };
    match action {
        Drag::Prepare(token) if bin.accepts_drag(&token) => {
            let data = bin.data.clone();
            let selection = bin.selection.clone();
            let Some(drag) = bin.drag.as_mut() else {
                return;
            };
            if drag.task.is_some() || !held(&workers.ctx(), drag.pressed_at) {
                return;
            }
            let failed = Message::BinDrag(Drag::Ready(
                token.clone(),
                Arc::new(Err(
                    crate::language::tr("ドラッグを準備できませんでした").into()
                )),
            ));
            drag.task = Some(workers.submit(
                move |task| {
                    let rows = selected_rows(&data.rows, &selection);
                    let result = if rows.len() != selection.len() {
                        Err("選択内容を確認してください".into())
                    } else {
                        recycle::prepare_drag(&rows, || task.is_cancelled())
                            .map_err(|e| e.to_string())
                    };
                    Message::BinDrag(Drag::Ready(token, Arc::new(result)))
                },
                failed,
            ));
        }
        Drag::Ready(token, result) if bin.accepts_drag(&token) => {
            let Some(drag) = bin.drag.take() else {
                return;
            };
            if !held(&workers.ctx(), drag.pressed_at) {
                return;
            }
            // 実際にドラッグを開始するのはウィンドウを所有するスレッドだけ。
            match result
                .as_ref()
                .as_ref()
                .map_err(Clone::clone)
                .and_then(|prepared| prepared.drag().map_err(|e| e.to_string()))
            {
                Ok(true) => {
                    let delay = Duration::from_millis(300);
                    bin.drag_refresh = Some((Instant::now() + delay, true));
                    workers.ctx().request_repaint_after(delay);
                }
                Ok(false) => {}
                Err(e) => bin.notice = format!("{} {e}", tr("操作を完了できませんでした。")),
            }
        }
        Drag::Refresh(request)
            if Arc::ptr_eq(&bin.request, &request)
                && !bin.pending()
                && !bin.blocked()
                && bin.drag.is_none() =>
        {
            bin.start(workers, false);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bin_drag_uses_the_pressed_selection_and_rejects_delayed_results() {
        // 画面上の行番号だけを模擬する。Shell の列挙・ドラッグ開始は行わない。
        let mut dialog = Dialog::default();
        dialog.select(0, false, false);
        dialog.select(2, true, false);
        let mut out = vec![];
        dialog.begin_drag(2, 1., &mut out);
        let [Message::BinDrag(Drag::Prepare(token))] = out.as_slice() else {
            panic!()
        };
        assert!(dialog.accepts_drag(token));
        assert_eq!(selected_rows(&[10, 11, 12], &dialog.selection), [&10, &12]);
        dialog.select(1, false, false);
        assert!(!dialog.accepts_drag(token));
        dialog.begin_drag(0, 2., &mut vec![]);
        assert!(!dialog.accepts_drag(token));
        assert_eq!(selected_rows(&[10, 11, 12], &dialog.selection), [&10]);
        let current = dialog.drag.as_ref().unwrap().token.clone();
        assert!(dialog.accepts_drag(&current));
        dialog.ask_permanent();
        assert!(!dialog.accepts_drag(&current));
        dialog.cancel_permanent();
        dialog.stale = true;
        assert!(!dialog.accepts_drag(&current));
    }

    #[test]
    fn discarding_a_drag_cancels_only_its_preparation() {
        let mut dialog = Dialog::default();
        dialog.begin_drag(1, 1., &mut vec![]);
        let task = Task::default();
        dialog.drag.as_mut().unwrap().task = Some(task.clone());
        dialog.drag = None;
        assert!(task.is_cancelled());
        assert!(dialog.selection.contains(&1));
    }

    #[test]
    fn pressing_again_cannot_resume_the_previous_bin_drag() {
        let ctx = egui::Context::default();
        let button = |time, pressed| {
            let input = egui::RawInput {
                time: Some(time),
                focused: true,
                events: vec![egui::Event::PointerButton {
                    pos: egui::pos2(20., 30.),
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }],
                ..Default::default()
            };
            ctx.run_ui(input, |_| {}).textures_delta.clear();
        };
        button(1., true);
        assert!(held(&ctx, 1.));
        button(2., false);
        assert!(!held(&ctx, 1.));
        button(3., true);
        assert!(held(&ctx, 3.));
        assert!(!held(&ctx, 1.));
    }
}
