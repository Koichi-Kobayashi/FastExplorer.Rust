//! 実際の保存先を確認し、必要な時だけ共有 JSON の現状を退避する。
use super::{Explorer, Ui, egui, heading, rule, tr};
use crate::{interop::file::Backup, settings::Save};
use std::{io, path::Path, sync::mpsc};

type Result = io::Result<Option<Backup>>;

#[derive(Default)]
pub(super) enum Panel {
    #[default]
    Ready,
    Saving(mpsc::Receiver<Result>),
    Finished(Result),
}

fn path_row(ui: &mut Ui, folder: &Path) {
    let path = folder.to_string_lossy();
    ui.horizontal_wrapped(|ui| {
        if ui.button(tr("パスをコピー")).clicked() {
            ui.ctx().copy_text(path.to_string());
        }
        ui.add(egui::Label::new(path.as_ref()).wrap());
    });
}

impl Panel {
    pub fn show(&mut self, ui: &mut Ui, app: &Explorer) {
        rule(ui);
        heading(ui, tr("設定の保存先"));
        let Some(locations) = app.settings_locations() else {
            ui.label(tr("設定フォルダーが見つかりません"));
            return;
        };
        ui.strong("window_settings.json  /  favorites.json");
        path_row(ui, &locations.shared);
        ui.strong(tr("Rust版の個別設定"));
        path_row(ui, &locations.local);
        rule(ui);
        if let Self::Saving(rx) = self {
            match rx.try_recv() {
                Ok(result) => *self = Self::Finished(result),
                Err(mpsc::TryRecvError::Disconnected) => {
                    *self = Self::Finished(Err(io::ErrorKind::BrokenPipe.into()))
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if ui
            .add_enabled(
                !matches!(self, Self::Saving(_)),
                egui::Button::new(tr("保存済みの共有JSONをバックアップ")),
            )
            .clicked()
        {
            let (tx, rx) = mpsc::channel();
            app.queue_setting(Save::Backup(tx));
            *self = Self::Saving(rx);
        }
        match self {
            Self::Ready => {}
            Self::Saving(_) => {
                ui.spinner();
            }
            Self::Finished(Ok(Some(backup))) => {
                ui.strong(backup.files.join("  /  "));
                path_row(ui, &backup.folder);
            }
            Self::Finished(Ok(None)) => {
                ui.label(tr("バックアップ対象のJSONがありません。"));
            }
            Self::Finished(Err(e)) => {
                ui.label(crate::language::fill("バックアップに失敗しました。{0}", e));
            }
        }
        ui.label(tr("破損したJSONもそのままコピーします。復旧時は両版を終了し、WPF版が常駐していれば通知領域から終了してください。原本を別名で残してから正常な同名のJSONだけを上の共有先に戻してください。"));
    }
}
