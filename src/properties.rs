//! 単一項目のプロパティ。内容を読まず、同じハンドルで属性の照合と更新を行う。
use crate::language::tr;
use crate::{app::Message, dates, journal::Version, worker::Workers};
use eframe::egui;
use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    sync::Arc,
};
use windows::Win32::{Foundation::HANDLE, Storage::FileSystem::*};

const EDITABLE: u32 = FILE_ATTRIBUTE_READONLY.0
    | FILE_ATTRIBUTE_HIDDEN.0
    | FILE_ATTRIBUTE_SYSTEM.0
    | FILE_ATTRIBUTE_ARCHIVE.0;

#[derive(Clone, Copy)]
pub struct Info {
    size: u64,
    attributes: u32,
    times: [u64; 3],
    // リンクなど、同じ項目であると確認できない場合は読み取りだけ許可する。
    version: Option<Version>,
    parent: Option<Version>,
}

fn open(path: &Path, writing: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0);
    options.access_mode(FILE_READ_ATTRIBUTES.0 | if writing { FILE_WRITE_ATTRIBUTES.0 } else { 0 });
    if writing {
        // 照合してから書き終わるまで名前変更や他の書き込みを許可しない。
        options.share_mode(FILE_SHARE_READ.0);
    }
    options.open(path)
}

impl Info {
    fn read(path: &Path) -> io::Result<Self> {
        let file = open(path, false)?;
        let m = file.metadata()?;
        Ok(Self {
            size: m.file_size(),
            attributes: m.file_attributes(),
            times: [m.creation_time(), m.last_write_time(), m.last_access_time()],
            version: Version::inspect(&file).ok(),
            parent: path.parent().and_then(|p| Version::read(p).ok()),
        })
    }

    fn apply(&self, path: &Path, requested: u32) -> io::Result<()> {
        let file = open(path, true)?;
        let now = Version::inspect(&file)?;
        let parent = path.parent().and_then(|p| Version::read(p).ok());
        if self.version != Some(now) || self.parent.is_none() || self.parent != parent {
            return Err(io::Error::other(
                "対象か保存場所が変わりました。プロパティを開き直してください。",
            ));
        }
        let flags = (now.attrs & !(EDITABLE | FILE_ATTRIBUTE_NORMAL.0)) | (requested & EDITABLE);
        // 時刻の0は変更しない指定。画面に出していない属性はそのまま残す。
        let info = FILE_BASIC_INFO {
            FileAttributes: if flags == 0 {
                FILE_ATTRIBUTE_NORMAL.0
            } else {
                flags
            },
            ..Default::default()
        };
        unsafe {
            SetFileInformationByHandle(
                HANDLE(file.as_raw_handle()),
                FileBasicInfo,
                std::ptr::from_ref(&info).cast(),
                size_of::<FILE_BASIC_INFO>() as u32,
            )?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub enum Action {
    Close,
    Windows,
    Save,
}

pub struct Dialog {
    pub path: PathBuf,
    pub token: Arc<()>,
    pub saving: bool,
    data: Option<Info>,
    flags: u32,
    error: String,
    details: bool,
}

impl Dialog {
    pub fn load(path: PathBuf, ctx: &Workers) -> Self {
        let token = Arc::new(());
        let current = token.clone();
        let source = path.clone();
        let language = crate::language::current();
        _ = ctx.submit(
            move |_| {
                let result = Info::read(&source)
                    .map_err(|e| language.setting_error("情報を取得できませんでした。{0}", &e));
                Message::PropertyReady(current, result)
            },
            Message::PropertyReady(token.clone(), Err(tr("情報を取得できませんでした").into())),
        );
        Self {
            path,
            token,
            saving: false,
            data: None,
            flags: 0,
            error: String::new(),
            details: false,
        }
    }

    pub fn save(&mut self, ctx: &Workers) {
        let Some(info) = self.data else { return };
        if self.saving || (info.attributes ^ self.flags) & EDITABLE == 0 {
            return;
        }
        self.saving = true;
        self.error.clear();
        self.token = Arc::new(());
        let token = self.token.clone();
        let path = self.path.clone();
        let flags = self.flags;
        let language = crate::language::current();
        _ = ctx.submit(
            move |_| {
                let result = info
                    .apply(&path, flags)
                    .map(|()| info)
                    .map_err(|e| language.setting_error("属性を保存できませんでした。{0}", &e));
                Message::PropertyReady(token, result)
            },
            Message::PropertyReady(
                self.token.clone(),
                Err(tr("属性の保存結果を確認できませんでした").into()),
            ),
        );
    }

    pub fn finish(&mut self, result: Result<Info, String>) -> bool {
        let saved = self.saving && result.is_ok();
        self.saving = false;
        match result {
            Ok(data) => {
                self.flags = data.attributes;
                self.data = Some(data);
            }
            Err(error) => self.error = error,
        }
        saved
    }

    pub fn show(&mut self, ui: &egui::Ui) -> Option<Action> {
        let mut action = None;
        let dialog = egui::Modal::new(egui::Id::unique("item-properties")).show(ui.ctx(), |ui| {
            ui.set_width(520.);
            ui.spacing_mut().item_spacing = egui::vec2(10., 10.);
            ui.weak(tr("プロパティ"));
            let name = self
                .path
                .file_name()
                .unwrap_or(self.path.as_os_str())
                .to_string_lossy();
            ui.add(
                egui::Label::new(egui::RichText::new(name.as_ref()).strong().size(18.)).truncate(),
            )
            .on_hover_text(name.as_ref());
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.details, false, tr("全般"));
                ui.selectable_value(&mut self.details, true, tr("詳細"));
            });
            ui.separator();
            // 遅れて届くメタデータやタブ切り替えで、見出しとボタンを上下させない。
            let body_bottom = ui.cursor().top() + 182.;
            if let Some(data) = self.data {
                let directory = data.attributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
                let line = |ui: &mut egui::Ui, label: &str, value: &str| {
                    ui.horizontal(|ui| {
                        ui.allocate_ui(egui::vec2(92., 20.), |ui| {
                            ui.set_min_width(92.);
                            ui.weak(label);
                        });
                        ui.add(egui::Label::new(value).truncate().selectable(true))
                            .on_hover_text(value);
                    });
                };
                if self.details {
                    let clock = dates::Clock::new(dates::Format::Universal);
                    for (label, time) in [tr("作成日時"), tr("更新日時"), tr("アクセス日時")]
                        .into_iter()
                        .zip(data.times)
                    {
                        line(ui, label, &clock.text(time).replace('-', "/"));
                    }
                    ui.separator();
                    ui.weak(tr(
                        "アクセス許可などの詳細は「Windows のプロパティ…」で確認できます。",
                    ));
                } else {
                    let kind = if directory {
                        tr("ファイル フォルダー").to_owned()
                    } else if let Some(ext) = self.path.extension() {
                        crate::language::fill("{0} ファイル", ext.to_string_lossy().to_uppercase())
                    } else {
                        tr("ファイル").into()
                    };
                    line(ui, tr("種類"), &kind);
                    let parent = self.path.parent().unwrap_or(&self.path).to_string_lossy();
                    line(ui, tr("場所"), &parent);
                    if !directory {
                        let bytes = if data.size == 1 {
                            tr("1 バイト").to_owned()
                        } else {
                            format!("{} {}", data.size, tr("バイト"))
                        };
                        let size =
                            format!("{} ({bytes})", crate::view::status_size(data.size.into()));
                        line(ui, tr("サイズ"), &size);
                    }
                }
                if !self.details {
                    let editable = data.version.is_some() && data.parent.is_some();
                    ui.separator();
                    ui.add_enabled_ui(editable && !self.saving, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (label, flag) in [
                                (tr("読み取り専用"), FILE_ATTRIBUTE_READONLY),
                                (tr("隠しファイル"), FILE_ATTRIBUTE_HIDDEN),
                                (tr("システム"), FILE_ATTRIBUTE_SYSTEM),
                                (tr("アーカイブ"), FILE_ATTRIBUTE_ARCHIVE),
                            ] {
                                let mut checked = self.flags & flag.0 != 0;
                                if ui.checkbox(&mut checked, label).changed() {
                                    self.flags ^= flag.0;
                                }
                            }
                        });
                    });
                    if !editable {
                        ui.weak(tr("対象を識別できないため、表示のみです。"));
                    }
                }
            } else if self.error.is_empty() {
                ui.label(tr("情報を読み込んでいます…"));
            }
            ui.add_space((body_bottom - ui.cursor().top()).max(0.));
            if !self.error.is_empty() {
                ui.colored_label(ui.visuals().error_fg_color, &self.error);
            }
            ui.separator();
            ui.add_enabled_ui(!self.saving, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(tr("Windows のプロパティ…")).clicked() {
                        action = Some(Action::Windows);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr("閉じる")).clicked() {
                            action = Some(Action::Close);
                        }
                        let changed = self
                            .data
                            .is_some_and(|d| (d.attributes ^ self.flags) & EDITABLE != 0);
                        if ui
                            .add_enabled(
                                changed,
                                egui::Button::new(if self.saving {
                                    "保存中…"
                                } else {
                                    "属性を保存"
                                }),
                            )
                            .clicked()
                        {
                            action = Some(Action::Save);
                        }
                    });
                })
            });
        });
        if dialog.should_close() && !self.saving {
            Some(Action::Close)
        } else {
            action
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_only_requested_attributes_and_reject_same_name_replacement() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("試験.txt");
        std::fs::write(&path, b"first")?;
        let before = Info::read(&path)?;
        before.apply(&path, before.attributes | FILE_ATTRIBUTE_HIDDEN.0)?;
        let hidden = Info::read(&path)?;
        assert!(hidden.attributes & FILE_ATTRIBUTE_HIDDEN.0 != 0);
        assert_eq!(before.times[1], hidden.times[1]);
        hidden.apply(&path, before.attributes)?;
        let old = Info::read(&path)?;
        std::fs::rename(&path, dir.path().join("original"))?;
        std::fs::write(&path, b"second")?;
        assert!(old.apply(&path, FILE_ATTRIBUTE_HIDDEN.0).is_err());
        assert_eq!(Info::read(&path)?.attributes & FILE_ATTRIBUTE_HIDDEN.0, 0);
        Ok(())
    }
}
