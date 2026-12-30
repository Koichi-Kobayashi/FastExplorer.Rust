//! 画面を閉じる前に設定スレッドの保存結果を待つ。別窓の更新を強制上書きしない。
use super::*;
use crate::{language::tr, settings::Save};
use std::{
    io,
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
};

#[derive(Default)]
pub(super) enum Gate {
    #[default]
    Idle,
    Writing(Receiver<io::Result<()>>),
    Failed(String),
    Approved,
    RepairPrompt,
    Repairing(Receiver<io::Result<PathBuf>>),
    Exporting(Receiver<io::Result<PathBuf>>),
    Exported(PathBuf),
    RepairFailed(String),
}

fn result<T>(rx: &Receiver<io::Result<T>>) -> Option<io::Result<T>> {
    match rx.try_recv() {
        Ok(value) => Some(value),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err(io::ErrorKind::BrokenPipe.into())),
    }
}

impl Gate {
    pub fn blocked(&self) -> bool {
        !matches!(self, Self::Idle | Self::Approved)
    }

    pub fn take_approval(&mut self) -> bool {
        if !matches!(self, Self::Approved) {
            return false;
        }
        *self = Self::Idle;
        true
    }

    pub fn begin(&mut self, app: &Explorer, state: session::Session) {
        let (tx, rx) = mpsc::channel();
        app.queue_setting(Save::FinishSession(state, tx));
        *self = Self::Writing(rx);
    }

    pub fn export(&mut self, app: &Explorer, session: crate::session::Session) {
        let (tx, rx) = mpsc::channel();
        app.queue_setting(Save::ExportSession(session, tx));
        *self = Self::Exporting(rx);
    }

    fn poll(&mut self, app: &mut Explorer) {
        match self {
            Self::Exporting(rx) => {
                if let Some(done) = result(rx) {
                    *self = match done {
                        Ok(dir) => Self::Exported(dir),
                        Err(e) => Self::RepairFailed(e.to_string()),
                    };
                }
            }
            Self::Writing(rx) => {
                if let Some(done) = result(rx) {
                    *self = match done {
                        Ok(()) => Self::Approved,
                        Err(e) => Self::Failed(e.to_string()),
                    };
                }
            }
            Self::Repairing(rx) => {
                if let Some(done) = result(rx) {
                    *self = match done {
                        Ok(path) => {
                            app.session_repaired(&path);
                            Self::Idle
                        }
                        Err(e) => Self::RepairFailed(e.to_string()),
                    };
                }
            }
            _ => {}
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, app: &mut Explorer, closing: bool) {
        self.poll(app);
        if self.blocked() {
            let cancel = closing || ctx.input(|i| i.key_pressed(egui::Key::Escape));
            egui::Modal::new(egui::Id::unique("session-save")).show(ctx, |ui| {
                ui.set_max_width(440.);
                match self {
                    Self::Exported(path) => {
                        ui.heading(tr("タブの保存先"));
                        ui.add(egui::Label::new(path.display().to_string()).wrap().selectable(true));
                        if ui.button(tr("閉じる")).clicked() || cancel {
                            *self = Self::Idle;
                        }
                    }
                    Self::Writing(_) | Self::Repairing(_) | Self::Exporting(_) => {
                        ui.label(tr("保存中…"));
                        ctx.request_repaint_after(std::time::Duration::from_millis(100));
                    }
                    Self::RepairPrompt => {
                        ui.heading(tr("タブの所属を修復"));
                        ui.label(tr("設定をバックアップし、存在しないグループへの所属だけを解除します。タブは残ります。"));
                        ui.horizontal(|ui| {
                            if ui.button(tr("キャンセル")).clicked() || cancel {
                                *self = Self::Idle;
                            } else if ui.button(tr("タブの所属を修復")).clicked() {
                                let (tx, rx) = mpsc::channel();
                                app.queue_setting(Save::RepairSession(tx));
                                *self = Self::Repairing(rx);
                                ctx.request_repaint();
                            }
                        });
                    }
                    Self::Failed(error) | Self::RepairFailed(error) => {
                        ui.heading(tr("タブの状態を保存できませんでした"));
                        ui.label(tr(error));
                        let can_exit = matches!(self, Self::Failed(_));
                        ui.horizontal(|ui| {
                            if ui.button(tr("キャンセル")).clicked() || cancel {
                                *self = Self::Idle;
                            } else if can_exit && ui.button(tr("保存せずに閉じる")).clicked() {
                                *self = Self::Approved;
                            }
                        });
                    }
                    _ => {}
                }
            });
        }
        if matches!(self, Self::Approved) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if !self.blocked() {
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_requires_an_acknowledgement_and_never_reuses_an_old_success() {
        let app = &mut Explorer::create(None);
        let (tx, rx) = mpsc::channel();
        let mut gate = Gate::Writing(rx);
        gate.poll(app);
        assert!(gate.blocked());
        tx.send(Err(io::Error::other("競合"))).unwrap();
        gate.poll(app);
        assert!(matches!(gate, Gate::Failed(_)));
        assert!(!gate.take_approval());
        let (tx, rx) = mpsc::channel();
        gate = Gate::Writing(rx);
        tx.send(Ok(())).unwrap();
        gate.poll(app);
        assert!(gate.take_approval());
        assert!(!gate.take_approval());
        let (tx, rx) = mpsc::channel();
        gate = Gate::Writing(rx);
        drop(tx);
        gate.poll(app);
        assert!(matches!(gate, Gate::Failed(_)));
    }
}
