//! ファイルの転送。ドラッグ中はパスの比較だけを行い、実際のアクセスはワーカーに任せる。
use crate::app::{SelectedPaths, Tab};
use crate::{app::Message, transfer::Plan};
use eframe::egui::{self, Pos2, Ui};
pub mod ole;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use windows::Win32::{Foundation::HWND, Graphics::Gdi::ScreenToClient};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Copy,
    Move,
}

impl Effect {
    pub fn for_drag(parent: &Path, destination: &Path, ctrl: bool, shift: bool) -> Self {
        // 同じドライブ（UNCなら同じ共有）のときだけ既定で移動する。
        let same_drive = parent.components().next() == destination.components().next();
        if ctrl || (!shift && !same_drive) {
            Self::Copy
        } else {
            Self::Move
        }
    }
}

pub fn same_folder(a: &Path, b: &Path) -> bool {
    a == b || a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

pub fn blocked(path: &Path, destination: &Path) -> bool {
    // 元の場所、自分自身、自分の配下への転送は受け付けない。
    path.parent()
        .is_none_or(|parent| same_folder(parent, destination))
        || destination.ancestors().any(|dir| same_folder(dir, path))
}

// 準備が終わってWindowsに処理を渡した時点で印を付ける。
// Windows側のマウス解放を再びアプリ内ドロップとして処理しないために使う。
pub type DragTicket = std::sync::OnceLock<()>;

#[derive(Clone)]
pub enum Items {
    Clipboard,
    Command(PathBuf),
    Sort(PathBuf, bool),
    Selection(SelectedPaths),
    Paths(Vec<PathBuf>),
    External(fast_explorer::shell::drop_data::Files),
}

#[derive(Clone)]
pub struct Transfer {
    pub items: Items,
    pub destination: PathBuf,
    pub effect: Effect,
}

#[derive(Clone)]
pub struct Outcome {
    pub sources: Vec<PathBuf>,
    pub mixed: bool,
    pub destination: PathBuf,
    pub result: Result<(), String>,
    pub history: Arc<Vec<crate::journal::Step>>,
    pub tag_paths: Arc<Vec<(PathBuf, PathBuf)>>,
    pub created: Arc<std::collections::HashSet<std::ffi::OsString>>,
    pub skipped: usize,
    pub unrecorded: usize,
}

impl Outcome {
    pub fn failed(destination: PathBuf) -> Self {
        Self {
            destination,
            sources: Vec::new(),
            mixed: false,
            result: Err("ファイル転送を完了できませんでした".into()),
            history: Arc::default(),
            tag_paths: Arc::default(),
            created: Arc::default(),
            skipped: 0,
            unrecorded: 0,
        }
    }
}

impl Transfer {
    pub fn from_row(tab: &Tab, index: usize, destination: PathBuf, effect: Effect) -> Option<Self> {
        let parent = tab.history.current()?;
        let path = parent.join(&tab.entries.get(index)?.name);
        if blocked(&path, &destination) {
            return None;
        }
        let items = if tab.selection.contains(index) {
            Items::Selection(tab.selected_paths(parent.to_owned()))
        } else {
            Items::Paths(vec![path])
        };
        Some(Self {
            items,
            destination,
            effect,
        })
    }

    pub fn run(self, track_moves: bool) -> Message {
        let destination = self.destination;
        let create_today = matches!(&self.items, Items::Sort(_, true));
        let paste = matches!(&self.items, Items::Clipboard);
        let mut moving = self.effect == Effect::Move;
        let mut sequence = None;
        let mut failed = Outcome::failed(destination.clone());
        let paths = match self.items {
            Items::Command(path) if !destination.is_dir() => {
                return transfer_as(path, destination, moving, track_moves);
            }
            Items::Command(path) | Items::Sort(path, _) => vec![path],
            Items::Selection(selection) => selection.collect(),
            Items::Paths(paths) => paths,
            Items::External(files) => files.paths().collect(),
            Items::Clipboard => match fast_explorer::shell::clipboard_read() {
                Ok((mut paths, cut, seq)) => {
                    moving = cut;
                    sequence = cut.then_some(seq);
                    if cut {
                        crate::app::cut::retain_pending(seq, &mut paths);
                    }
                    paths
                }
                Err(e) => {
                    failed.result = Err(e.to_string());
                    return Message::DropDone(Arc::new(failed));
                }
            },
        };
        // 貼り付けで同じフォルダーに複製する場合は、Windows標準の採番を利用する。
        if paths.is_empty() {
            failed.result = Err("転送するファイルがありません".into());
        } else if !destination.is_absolute()
            || paths.iter().any(|path| {
                // コピーなら複製、切り取りならその項目だけスキップする。
                let same_parent =
                    paste && path.parent().is_some_and(|p| same_folder(p, &destination));
                !path.is_absolute() || (!same_parent && blocked(path, &destination))
            })
        {
            failed.result = Err("元の場所や選択したフォルダーの中には移動できません".into());
        } else if create_today && let Err(e) = prepare_today(&paths[0], &destination) {
            failed.result = Err(format!("仕分け先を準備できません（{e}）"));
        } else {
            return Plan::new(paths, destination, moving, sequence).start(track_moves);
        }
        Message::DropDone(Arc::new(failed))
    }
}

// 指定先が既存のフォルダーなら通常の競合確認を使う。新しいパスなら最終名をShellに渡す。
fn transfer_as(path: PathBuf, target: PathBuf, moving: bool, track_moves: bool) -> Message {
    use crate::journal::{Step, Version};
    let Some(parent) = target.parent() else {
        return Message::DropDone(Arc::new(Outcome::failed(target)));
    };
    let mut outcome = Outcome::failed(parent.to_owned());
    if !target.is_absolute()
        || target
            .ancestors()
            .any(|ancestor| same_folder(&path, ancestor))
    {
        outcome.result = Err("元の項目やその配下を転送先にはできません".into());
    } else if !matches!(target.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
    {
        outcome.result = Err("同名の項目があるか、転送先を確認できません".into());
    } else if !moving {
        let mut budget = crate::journal::copies::Budget::default();
        outcome.result = crate::journal::copies::copy_new(
            &[path],
            parent,
            target.file_name(),
            &mut budget,
            Arc::make_mut(&mut outcome.history),
            Arc::make_mut(&mut outcome.created),
        );
        outcome.unrecorded = budget.unrecorded;
    } else {
        let before = Version::read(&path).ok().and_then(|version| {
            crate::journal::ParentCache::default().prepare(&path, &target, version)
        });
        let mut receipt = fast_explorer::shell::Receipt {
            track_moves,
            ..Default::default()
        };
        outcome.result = fast_explorer::shell::transfer_as(&path, &target, moving, &mut receipt);
        let created = receipt.names;
        outcome.tag_paths = Arc::new(receipt.moves);
        outcome.sources.extend(path.parent().map(Path::to_owned));
        if let Some(step) = before {
            outcome.history = Arc::new(Step::renamed_moves(vec![step], parent, &created));
        }
        if outcome.result.is_ok() && created.is_empty() {
            outcome.skipped = 1;
        }
        outcome.created = Arc::new(created);
    }
    Message::DropDone(Arc::new(outcome))
}

fn prepare_today(source: &Path, path: &Path) -> std::io::Result<()> {
    // 移動を確定する前に元の項目がなくなった場合、空のフォルダーを作らない。
    std::fs::symlink_metadata(source)?;
    match std::fs::create_dir(path) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            use std::os::windows::fs::MetadataExt;
            use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
            let info = path.symlink_metadata()?;
            if info.is_dir() && info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 {
                Ok(())
            } else {
                Err(std::io::Error::other(
                    "今日だけの移動先が通常のフォルダーではありません",
                ))
            }
        }
        other => other,
    }
}

// Windowsの領域外へマウスが出た後、eguiから座標が取れない場合に使う。
pub fn captured_pointer(ui: &Ui) -> Option<Pos2> {
    let hwnd = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow() };
    if hwnd.is_invalid() {
        return None;
    }
    client_pointer(ui, hwnd)
}

fn client_pointer(ui: &Ui, hwnd: HWND) -> Option<Pos2> {
    let mut point = crate::context_menu::cursor_position()?;
    // このフレームのウィンドウと、書き込み可能なPOINTを渡す。
    unsafe { ScreenToClient(hwnd, &mut point) }.ok().ok()?;
    Some(egui::pos2(point.x as f32, point.y as f32) / ui.ctx().pixels_per_point())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_effect_respects_drive_and_forced_operation() {
        let source = Path::new(r"C:\A");
        let local = Path::new(r"C:\B");
        let remote = Path::new(r"D:\B");
        assert_eq!(Effect::for_drag(source, local, false, false), Effect::Move);
        assert_eq!(Effect::for_drag(source, remote, false, false), Effect::Copy);
        assert_eq!(Effect::for_drag(source, local, true, false), Effect::Copy);
        assert_eq!(Effect::for_drag(source, remote, false, true), Effect::Move);
        assert_eq!(Effect::for_drag(source, local, true, true), Effect::Copy);
    }

    #[test]
    fn reject_target_inside_source_and_same_directory() {
        let source = Path::new(r"C:\元\資料");
        assert!(blocked(source, source));
        assert!(blocked(source, Path::new(r"c:\元")));
        assert!(blocked(source, Path::new(r"C:\元\資料\子")));
        assert!(!blocked(source, Path::new(r"C:\元\資料2")));
    }
}
