//! ファイルの転送。ドラッグ中はパスの比較だけを行い、実際のアクセスはワーカーに任せる。
use crate::app::{SelectedPaths, Tab};
use crate::{
    app::Message,
    transfer::{Plan, Source},
};
use eframe::egui::{self, Pos2, Ui};
pub mod ole;
mod tab;
use std::path::{Path, PathBuf};
use std::sync::Arc;
pub(crate) use tab::TabProbe;
use windows::Win32::{Foundation::HWND, Graphics::Gdi::ScreenToClient};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Copy,
    Move,
}

// 表示用の Effect と、複数のドライブが混在していても守る転送条件を分ける。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragPolicy {
    Copy,
    ByDrive,
    SameDriveOnly,
}

impl DragPolicy {
    pub fn from_keys(ctrl: bool, shift: bool, alt: bool, tab: bool) -> Option<Self> {
        // WPF 同様、タブではリンク操作や別ドライブへの移動指定を受け付けない。
        // 一覧での Ctrl+Shift は Ctrl を優先。Shift でも別ドライブの元は残す。
        // 一覧でもリンク指定を同じドライブへの移動に読み替えない。
        if (alt && !ctrl) || (tab && (alt || (ctrl && shift))) {
            None
        } else if ctrl {
            Some(Self::Copy)
        } else if tab && shift {
            Some(Self::SameDriveOnly)
        } else {
            Some(Self::ByDrive)
        }
    }

    pub fn effect(self, source: &Path, destination: &Path) -> Option<Effect> {
        if !source.is_absolute() || !destination.is_absolute() {
            None
        } else if self == Self::Copy {
            Some(Effect::Copy)
        } else if crate::transfer::same_root(source, destination) {
            Some(Effect::Move)
        } else {
            (self == Self::ByDrive).then_some(Effect::Copy)
        }
    }

    fn filter(self, paths: &mut Vec<PathBuf>, destination: &Path, tab: bool) -> usize {
        // 一覧では無効な項目だけをスキップ。タブは全件が有効な場合のみ処理する。
        let count = paths.len();
        paths
            .retain(|path| self.effect(path, destination).is_some() && !blocked(path, destination));
        if tab && paths.len() != count {
            paths.clear();
        }
        count - paths.len()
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
    Clipboard(Option<u32>),
    Command(PathBuf),
    Sort(PathBuf, bool),
    Selection(SelectedPaths),
    Tagged(crate::app::tag_view::TaggedSelection),
    Paths(Vec<PathBuf>),
    External {
        files: fast_explorer::shell::drop_data::Files,
        origins: Option<ole::Origins>,
        policy: DragPolicy,
        tab: bool,
    },
}

#[derive(Clone)]
pub struct Transfer {
    pub tab_probe: Option<TabProbe>,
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
    pub issue_report: Option<Arc<crate::transfer::IssueReport>>,
    pub history: Arc<Vec<crate::journal::Step>>,
    pub tag_paths: Arc<Vec<(PathBuf, PathBuf)>>,
    pub created: Arc<std::collections::HashSet<std::ffi::OsString>>,
    pub skipped: usize,
    pub recorded_copies: usize,
    pub unrecorded: usize,
    pub unrecorded_paths: Vec<PathBuf>,
    pub renamed: crate::journal::copies::Renamed,
}

impl Outcome {
    pub fn failed(destination: PathBuf) -> Self {
        Self {
            destination,
            sources: Vec::new(),
            mixed: false,
            result: Err("ファイル転送を完了できませんでした".into()),
            issue_report: None,
            history: Arc::default(),
            tag_paths: Arc::default(),
            created: Arc::default(),
            skipped: 0,
            recorded_copies: 0,
            unrecorded: 0,
            unrecorded_paths: Vec::new(),
            renamed: Default::default(),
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
            tab_probe: None,
            items,
            destination,
            effect,
        })
    }

    #[cfg(test)]
    pub fn run(self, track_moves: bool) -> Message {
        self.run_tracked(track_moves, Arc::default())
    }

    pub fn run_tracked(
        self,
        track_moves: bool,
        progress: Arc<fast_explorer::shell::TransferProgress>,
    ) -> Message {
        let destination = self.destination;
        let create_today = matches!(&self.items, Items::Sort(_, true));
        let paste = matches!(&self.items, Items::Clipboard(_));
        let drag = matches!(
            &self.items,
            Items::Selection(_) | Items::Tagged(_) | Items::Paths(_) | Items::External { .. }
        );
        let mut moving = self.effect == Effect::Move;
        let mut skipped = 0;
        let mut sequence = None;
        let mut failed = Outcome::failed(destination.clone());
        let mut incoming = None;
        let paths = match self.items {
            Items::Command(path) if !destination.is_dir() => {
                return transfer_as(path, destination, moving, track_moves, progress);
            }
            Items::Command(path) | Items::Sort(path, _) => vec![path],
            Items::Selection(selection) => selection.collect(),
            Items::Tagged(selected) => {
                if moving || self.tab_probe.is_none() || !selected.can_copy(|| progress.cancelled())
                {
                    failed.result = Err("選択内容を確認してください".into());
                    return Message::DropDone(Arc::new(failed));
                }
                selected.paths()
            }
            Items::Paths(paths) => paths,
            Items::External {
                files,
                policy,
                tab,
                origins,
            } => {
                incoming = origins;
                // 先頭が別ドライブでも、後続に同じドライブの項目が含まれる場合がある。
                moving = policy != DragPolicy::Copy;
                let mut paths = files.paths().collect();
                skipped = policy.filter(&mut paths, &destination, tab);
                paths
            }
            Items::Clipboard(expected) => match fast_explorer::shell::clipboard_read() {
                Ok((_, _, seq)) if expected.is_some_and(|number| number != seq) => {
                    failed.result =
                        Err("クリップボードが変更されたため、貼り付けを中止しました".into());
                    return Message::DropDone(Arc::new(failed));
                }
                Ok((mut paths, cut, seq)) => {
                    moving = cut;
                    sequence = cut.then_some(seq);
                    if cut {
                        crate::app::cut::retain_pending(seq, &mut paths);
                    }
                    paths
                }
                Err(e) => {
                    failed.result = Err(if e.code() == windows::Win32::Foundation::E_INVALIDARG {
                        fast_explorer::shell::INVALID_DROP_EFFECT.into()
                    } else {
                        e.to_string()
                    });
                    return Message::DropDone(Arc::new(failed));
                }
            },
        };
        // 同じフォルダーへの複製名は、作業場所から公開するときに確定する。
        if progress.cancelled() {
            failed.result = Err("転送をキャンセルしました".into());
        } else if paths.is_empty() {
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
            failed.result = Err(
                crate::language::current().setting_error("仕分け先を準備できません（{0}）", &e)
            );
        } else {
            let source = if drag {
                Source::Drop(skipped)
            } else {
                sequence.map_or(Source::Explicit, Source::Cut)
            };
            let mut plan = if let Some(probe) = self.tab_probe {
                match probe.plan(paths, destination, moving, source, progress) {
                    Ok(plan) => plan,
                    Err(e) => {
                        failed.result = Err(e);
                        return Message::DropDone(Arc::new(failed));
                    }
                }
            } else {
                Plan::prepare(paths, destination, moving, source, progress)
            };
            if let Some(origins) = incoming {
                plan.preserve_drop_sources(&origins);
            }
            return plan.start(track_moves);
        }
        Message::DropDone(Arc::new(failed))
    }
}

// 指定先が既存のフォルダーなら通常の競合確認を使う。新しいパスなら最終名をShellに渡す。
pub(crate) fn transfer_as(
    path: PathBuf,
    target: PathBuf,
    moving: bool,
    track_moves: bool,
    progress: Arc<fast_explorer::shell::TransferProgress>,
) -> Message {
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
        let mut published = fast_explorer::shell::Receipt {
            progress: Some(progress),
            ..Default::default()
        };
        let result = crate::journal::copies::copy_new(
            &[path],
            parent,
            target.file_name(),
            &mut budget,
            Arc::make_mut(&mut outcome.history),
            &mut published,
        );
        outcome.result = crate::transfer::completion(
            result,
            1,
            published.submitted,
            published.names.len(),
            0,
            &published.issues,
            parent,
        );
        outcome.skipped = published.issues.skipped;
        outcome.issue_report = crate::transfer::IssueReport::new(&published.issues);
        outcome.created = Arc::new(published.names);
        outcome.recorded_copies = budget.recorded;
        outcome.unrecorded = budget.unrecorded;
        outcome.unrecorded_paths = budget.examples;
        outcome.renamed = budget.renamed;
    } else {
        let before = Version::read(&path).ok().and_then(|version| {
            crate::journal::ParentCache::default().prepare(&path, &target, version)
        });
        let mut receipt = fast_explorer::shell::Receipt {
            progress: Some(progress),
            track_moves,
            ..Default::default()
        };
        let result = fast_explorer::shell::transfer_as(&path, &target, moving, &mut receipt);
        outcome.result = crate::transfer::completion(
            result,
            1,
            receipt.submitted,
            receipt.names.len(),
            0,
            &receipt.issues,
            parent,
        );
        let created = receipt.names;
        outcome.tag_paths = Arc::new(receipt.moves);
        outcome.sources.extend(path.parent().map(Path::to_owned));
        if let Some(step) = before {
            outcome.history = Arc::new(Step::renamed_moves(vec![step], parent, &created));
        }
        outcome.skipped = receipt.issues.skipped;
        outcome.issue_report = crate::transfer::IssueReport::new(&receipt.issues);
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
    fn sort_destination_errors_translate_the_operation_and_reason() -> std::io::Result<()> {
        // 仕分け先が既存のファイルなら、Shell に転送を渡す前に中止する。
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("入力.txt");
        let destination = dir.path().join("今日");
        std::fs::write(&source, "original")?;
        std::fs::write(&destination, "keep")?;
        let transfer = Transfer {
            tab_probe: None,
            items: Items::Sort(source.clone(), true),
            destination: destination.clone(),
            effect: Effect::Move,
        };
        for language in crate::language::Language::all() {
            let Message::DropDone(done) = language.with_active(|| transfer.clone().run(false))
            else {
                panic!("仕分け先のエラーが返りません");
            };
            let error = done.result.as_ref().unwrap_err();
            let japanese = language.code() == "ja-JP";
            assert_eq!(error.contains("仕分け先"), japanese);
            assert_eq!(error.contains("今日だけの移動先"), japanese);
        }
        assert_eq!(std::fs::read_to_string(source)?, "original");
        assert_eq!(std::fs::read_to_string(destination)?, "keep");
        Ok(())
    }

    #[test]
    fn drop_effect_respects_drive_and_forced_operation() {
        let source = Path::new(r"C:\A");
        let local = Path::new(r"C:\B");
        let remote = Path::new(r"D:\B");
        let choose = |folder: &Path, ctrl, shift, alt, tab| {
            DragPolicy::from_keys(ctrl, shift, alt, tab)?.effect(source, folder)
        };
        for tab in [false, true] {
            assert_eq!(choose(local, false, false, false, tab), Some(Effect::Move));
            assert_eq!(choose(remote, false, false, false, tab), Some(Effect::Copy));
            assert_eq!(choose(local, true, false, false, tab), Some(Effect::Copy));
            assert_eq!(choose(local, false, true, false, tab), Some(Effect::Move));
        }
        assert_eq!(
            choose(remote, false, true, false, false),
            Some(Effect::Copy)
        );
        assert_eq!(choose(local, true, true, false, false), Some(Effect::Copy));
        assert_eq!(choose(remote, false, true, false, true), None);
        assert_eq!(choose(local, true, true, false, true), None);
        assert_eq!(choose(local, false, false, true, true), None);
        assert_eq!(choose(local, false, false, true, false), None);
        assert_eq!(choose(local, false, true, true, false), None);
    }

    #[test]
    fn tab_checks_every_external_source_before_accepting_a_move() {
        let target = Path::new(r"C:\先");
        let originals = vec![PathBuf::from(r"C:\元\A"), PathBuf::from(r"D:\元\B")];
        let mut paths = originals.clone();
        assert_eq!(
            DragPolicy::SameDriveOnly.filter(&mut paths, target, true),
            2
        );
        assert!(paths.is_empty());
        let mut paths = originals.clone();
        assert_eq!(DragPolicy::ByDrive.filter(&mut paths, target, true), 0);
        assert_eq!(paths, originals);
        paths.push(target.join("既存"));
        assert_eq!(
            DragPolicy::SameDriveOnly.filter(&mut paths, target, false),
            2
        );
        assert_eq!(paths, originals[..1]);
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
