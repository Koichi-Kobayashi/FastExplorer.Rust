//! 単一項目のプロパティ。内容を読まず、同じハンドルで属性の照合と更新を行う。
mod security;
use crate::language::tr;
use crate::{app::Message, dates, journal::Version, worker::Workers};
use eframe::egui;
pub use security::Permissions;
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
    location: Option<Location>,
}

// 親を照合できなかったときと、もともと親のないドライブルートを区別する。
#[derive(Clone, Copy)]
enum Location {
    Parent(Version),
    Drive(u8),
}

fn drive_root(path: &Path) -> Option<u8> {
    use std::path::{Component, Prefix};
    let mut parts = path.components();
    let Component::Prefix(prefix) = parts.next()? else {
        return None;
    };
    match prefix.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)
            if parts.next() == Some(Component::RootDir) && parts.next().is_none() =>
        {
            Some(letter.to_ascii_uppercase())
        }
        _ => None,
    }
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
    fn editable(self) -> bool {
        self.version.is_some() && self.location.is_some()
    }

    fn read(path: &Path) -> io::Result<Self> {
        let file = open(path, false)?;
        let m = file.metadata()?;
        Ok(Self {
            size: m.file_size(),
            attributes: m.file_attributes(),
            times: [m.creation_time(), m.last_write_time(), m.last_access_time()],
            version: Version::inspect(&file).ok(),
            location: match path.parent() {
                Some(p) => Version::read(p).ok().map(Location::Parent),
                None => drive_root(path).map(Location::Drive),
            },
        })
    }

    fn apply(&self, path: &Path, requested: u32) -> io::Result<()> {
        let changed =
            || io::Error::other("対象か保存場所が変わりました。プロパティを開き直してください。");
        // 隣の項目の追加で変わる親の更新時刻は比較しない。親のID・作成日時・属性を
        // 照合し、属性を書き終えるまで親の名前変更と削除を防ぐ。
        // ルートはドライブ文字を確認し、以下で媒体とディレクトリ自体のIDも再照合する。
        let _parent = match (self.location, path.parent()) {
            (Some(Location::Parent(expected)), Some(parent)) => {
                Some(crate::journal::guard_directory(parent, expected).map_err(|_| changed())?)
            }
            (Some(Location::Drive(letter)), None) if drive_root(path) == Some(letter) => None,
            _ => return Err(changed()),
        };
        let file = open(path, true)?;
        let now = Version::inspect(&file)?;
        // フォルダー直下の追加・削除ではフォルダー自身の更新日時も変わる。
        // 実体・作成日時・属性が同じ場合に限って許可し、通常ファイルの変更は拒否する。
        if !self
            .version
            .is_some_and(|expected| now == expected || now.same_directory(expected))
        {
            return Err(changed());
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
    Security,
}

#[derive(PartialEq)]
enum Page {
    General,
    Details,
    Security,
}

pub struct Dialog {
    pub path: PathBuf,
    pub token: Arc<()>,
    pub saving: bool,
    data: Option<Info>,
    flags: u32,
    error: String,
    page: Page,
    security_task: Option<crate::worker::Task>,
    security: Option<Result<Permissions, String>>,
}

impl Drop for Dialog {
    fn drop(&mut self) {
        if let Some(task) = self.security_task.take() {
            task.cancel();
        }
    }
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
            page: Page::General,
            security_task: None,
            security: None,
        }
    }

    pub fn save(&mut self, ctx: &Workers) {
        let Some(info) = self.data else { return };
        if self.saving || !info.editable() || (info.attributes ^ self.flags) & EDITABLE == 0 {
            return;
        }
        if let Some(task) = self.security_task.take() {
            task.cancel();
        }
        self.page = Page::General;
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
                ui.selectable_value(&mut self.page, Page::General, tr("全般"));
                ui.selectable_value(&mut self.page, Page::Details, tr("詳細"));
                ui.selectable_value(&mut self.page, Page::Security, tr("セキュリティ"));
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
                if self.page == Page::Security {
                    if let Some(result) = &self.security {
                        match result {
                            Ok(permissions) => permissions.show(ui),
                            Err(error) => {
                                ui.colored_label(ui.visuals().error_fg_color, error);
                            }
                        }
                    } else if data.version.is_none() {
                        ui.weak(tr(
                            "アクセス許可などの詳細は「Windows のプロパティ…」で確認できます。",
                        ));
                    } else {
                        ui.label(tr("情報を読み込んでいます…"));
                        if !self.saving && self.security_task.is_none() {
                            action = Some(Action::Security);
                        }
                    }
                } else if self.page == Page::Details {
                    for (label, time) in [tr("作成日時"), tr("更新日時"), tr("アクセス日時")]
                        .into_iter()
                        .zip(data.times)
                    {
                        line(ui, label, &dates::property_time(time));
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
                if self.page == Page::General {
                    let editable = data.editable();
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
                        let changed = self.data.is_some_and(|d| {
                            d.editable() && (d.attributes ^ self.flags) & EDITABLE != 0
                        });
                        if ui
                            .add_enabled(
                                changed,
                                egui::Button::new(tr(if self.saving {
                                    "保存中…"
                                } else {
                                    "属性を保存"
                                })),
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
    fn only_an_identifiable_drive_root_can_omit_the_parent_check() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().ancestors().last().unwrap();
        assert!(root.has_root() && root.parent().is_none());
        // 実ドライブに対しては取得だけを行い、書き込み要求は発行しない。
        let info = Info::read(root)?;
        assert_ne!(info.attributes & FILE_ATTRIBUTE_DIRECTORY.0, 0);
        assert_eq!(
            info.editable(),
            info.version.is_some() && drive_root(root).is_some()
        );
        assert!(
            !Info {
                version: None,
                ..info
            }
            .editable()
        );
        assert_eq!(drive_root(Path::new(r"c:\")), Some(b'C'));
        assert_eq!(drive_root(Path::new(r"\\?\D:\")), Some(b'D'));
        for path in [
            r"C:",
            r"\",
            r"\\server\share\",
            r"\\.\PhysicalDrive0",
            r"C:\dir",
            r"C:\dir\..",
        ] {
            assert_eq!(drive_root(Path::new(path)), None);
        }
        // ルートを開いた後で対象パスが子フォルダーに変わった場合は、開く前に拒否する。
        assert!(info.apply(temp.path(), 0).is_err());
        Ok(())
    }

    #[test]
    fn directory_contents_can_change_but_attributes_or_identity_cannot() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("対象");
        std::fs::create_dir(&path)?;
        // 即時作成時に時刻の分解能へ依存しないよう、テスト対象だけを過去に設定。
        open(&path, true)?.set_modified(std::time::UNIX_EPOCH)?;
        let before = Info::read(&path)?;
        std::fs::write(path.join("追加.txt"), b"new child")?;
        assert_ne!(Info::read(&path)?.times[1], before.times[1]);
        before.apply(&path, before.attributes | FILE_ATTRIBUTE_HIDDEN.0)?;
        let hidden = Info::read(&path)?;
        assert_ne!(hidden.attributes & FILE_ATTRIBUTE_HIDDEN.0, 0);
        assert!(before.apply(&path, before.attributes).is_err());
        hidden.apply(&path, before.attributes)?;
        let previous = Info::read(&path)?;
        std::fs::rename(&path, temp.path().join("移動先"))?;
        std::fs::create_dir(&path)?;
        assert!(previous.apply(&path, FILE_ATTRIBUTE_HIDDEN.0).is_err());
        assert_eq!(Info::read(&path)?.attributes & FILE_ATTRIBUTE_HIDDEN.0, 0);
        Ok(())
    }

    #[test]
    fn all_four_file_attributes_round_trip_without_changing_content_or_write_time() -> io::Result<()>
    {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("対象.txt");
        std::fs::write(&path, b"unchanged")?;
        let original = Info::read(&path)?;
        original.apply(&path, original.attributes ^ EDITABLE)?;
        let toggled = Info::read(&path)?;
        toggled.apply(&path, original.attributes)?;
        let restored = Info::read(&path)?;
        assert_eq!(toggled.attributes ^ original.attributes, EDITABLE);
        assert_eq!(restored.attributes, original.attributes);
        assert_eq!(restored.times[..2], original.times[..2]);
        assert_eq!(std::fs::read(&path)?, b"unchanged");
        std::fs::write(&path, b"different size")?;
        assert!(restored.apply(&path, FILE_ATTRIBUTE_HIDDEN.0).is_err());
        Ok(())
    }

    #[test]
    fn sibling_changes_are_allowed_but_replaced_parent_is_not() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let parent = temp.path().join("元");
        let child = parent.join("対象");
        std::fs::create_dir_all(&child)?;
        let before = Info::read(&child)?;
        std::fs::write(parent.join("隣"), b"neighbor")?;
        before.apply(&child, before.attributes | FILE_ATTRIBUTE_HIDDEN.0)?;
        let hidden = Info::read(&child)?;
        assert_ne!(hidden.attributes & FILE_ATTRIBUTE_HIDDEN.0, 0);
        hidden.apply(&child, before.attributes)?;
        let before = Info::read(&child)?;
        let other = temp.path().join("移動後");
        std::fs::rename(&parent, &other)?;
        std::fs::create_dir(&parent)?;
        std::fs::rename(other.join("対象"), &child)?;
        assert!(before.apply(&child, FILE_ATTRIBUTE_HIDDEN.0).is_err());
        assert_eq!(Info::read(&child)?.attributes & FILE_ATTRIBUTE_HIDDEN.0, 0);
        let no_parent = Info {
            location: None,
            ..before
        };
        assert!(!no_parent.editable());
        Ok(())
    }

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
