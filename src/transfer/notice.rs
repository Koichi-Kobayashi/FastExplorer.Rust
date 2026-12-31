//! 転送前の確認と、Windows が通知した結果だけに基づく完了案内。
use super::*;
use crate::journal::copies::{MAX_BYTES, MAX_ITEMS};

// ファイルごとにハンドルを開く補助調査は先頭の一部に限定する。
const STREAM_SAMPLE: usize = 512;

#[derive(Default)]
pub(super) struct Estimate {
    items: usize,
    bytes: u64,
    first: Option<PathBuf>,
    pub(super) extend_history: bool,
    folders: Vec<PathBuf>,
    files: Vec<PathBuf>,
}

impl Estimate {
    // 最初に上限を超えた名前を案内する。実際の履歴は公開名で報告する。
    fn account(&mut self, count: usize, size: u64) -> bool {
        self.items += count;
        self.bytes = self.bytes.saturating_add(size);
        self.items > MAX_ITEMS || self.bytes > MAX_BYTES
    }

    fn add(&mut self, path: &Path, size: u64) {
        if self.first.is_none() && self.account(1, size) {
            self.first = Some(path.into());
        }
    }

    pub(super) fn exceeded(&self) -> bool {
        self.first.is_some()
    }

    pub(super) fn include(&mut self, path: &Path, size: u64, directory: bool) {
        self.add(path, size);
        if self.exceeded() {
            return;
        }
        if directory {
            self.folders.push(path.to_owned());
        } else if self.files.len() < STREAM_SAMPLE {
            self.files.push(path.to_owned());
        }
    }

    pub(super) fn single_root(&self) -> Option<&PathBuf> {
        match (self.folders.as_slice(), self.files.as_slice()) {
            ([path], []) | ([], [path]) => Some(path),
            _ => None,
        }
    }

    // 競合検査の時間を使わないよう、全選択項目を調べた後にワーカーで一度だけ見積もる。
    // 内容は読まず、固定ドライブ上でリンク・オフライン属性のない木だけを短時間調べる。
    // 見積もりが不完全でも、転送後の履歴作成時には必ず実際の内容を検証する。
    pub(super) fn scan(&mut self, progress: &TransferProgress) {
        use std::os::windows::fs::MetadataExt;
        use windows::Win32::Storage::FileSystem::{
            FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_REPARSE_POINT,
        };
        let folders = std::mem::take(&mut self.folders);
        let mut files = std::mem::take(&mut self.files);
        if (folders.is_empty() && files.is_empty()) || self.exceeded() {
            return;
        }
        let start = Instant::now();
        let stop = || progress.cancelled() || start.elapsed() >= Duration::from_millis(150);
        let skip = FILE_ATTRIBUTE_OFFLINE.0 | FILE_ATTRIBUTE_REPARSE_POINT.0;
        for root in folders {
            if stop() {
                return;
            }
            if !merge::local_folder(&root) {
                continue;
            }
            let mut pending = vec![root];
            while let Some(folder) = pending.pop() {
                if stop() {
                    return;
                }
                if !folder
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_dir() && m.file_attributes() & skip == 0)
                {
                    continue;
                }
                let Ok(children) = std::fs::read_dir(&folder) else {
                    continue;
                };
                for child in children {
                    if stop() {
                        return;
                    }
                    let Ok(child) = child else { break };
                    let Ok(meta) = child.metadata() else { continue };
                    if meta.file_attributes() & skip != 0 {
                        continue;
                    }
                    if self.account(1, meta.len()) {
                        self.first = Some(child.path());
                        return;
                    }
                    if meta.is_dir() {
                        pending.push(child.path());
                    } else if files.len() < STREAM_SAMPLE {
                        files.push(child.path());
                    }
                }
            }
        }
        // 通常の列挙を優先し、残り時間だけで名前付きストリームの項目数と容量を足す。
        // 履歴の作成時にはこの概算を使わず、コピー結果を最初から検証する。
        let mut checked_parent = None;
        for file in &files {
            if stop() {
                return;
            }
            let Some(parent) = file.parent() else {
                continue;
            };
            if checked_parent != Some(parent) {
                if !merge::local_folder(parent) {
                    continue;
                }
                checked_parent = Some(parent);
            }
            if let Ok((count, size)) = crate::journal::copies::stream_totals(file)
                && self.account(count, size)
            {
                self.first = Some(file.clone());
                return;
            }
        }
    }
}

impl Plan {
    pub(super) fn has_notice(&self) -> bool {
        self.estimate.exceeded() || self.layout.delegated().len() != 0 || self.layout.extended
    }
}

pub(crate) fn details(ui: &mut Ui, text: &str) {
    let size = ui.ctx().content_rect().size();
    ui.set_max_width((size.x - 90.).clamp(120., 560.));
    crate::view::ScrollArea::vertical()
        .max_height((size.y * 0.45).clamp(60., 300.))
        .show(ui, |ui| ui.add(egui::Label::new(text).wrap()));
}

fn path_label(ui: &mut Ui, path: &Path) {
    let text = path.to_string_lossy();
    ui.add(egui::Label::new(text.as_ref()).truncate())
        .on_hover_ui(|ui| details(ui, &text));
}

impl Review {
    pub(super) fn show_notice(&mut self, ui: &Ui, out: &mut Vec<Message>) {
        let mut cancel = false;
        let mut accept = false;
        let mut retry = false;
        let response = egui::Modal::new(egui::Id::unique("transfer-summary")).show(ui.ctx(), |ui| {
            let size = ui.ctx().content_rect().size();
            ui.set_width((size.x - 74.).clamp(240., 700.));
            ui.spacing_mut().item_spacing = egui::vec2(8., 6.);
            ui.heading(tr("転送前の確認"));
            ui.strong(tr("転送先"));
            path_label(ui, &self.plan.destination);
            crate::view::ScrollArea::vertical()
                .id_salt("transfer-notice")
                .max_height((size.y - 185.).clamp(70., 420.))
                .show(ui, |ui| {
                    let count = self.plan.layout.delegated().len();
                    if self.plan.layout.extended {
                        ui.strong(fill("同じ名前のファイルが {0} 件あります", self.plan.conflicts.len()));
                    }
                    if count > 0 {
                        ui.strong(fill("Windows で結合するフォルダー {0} 件", count));
                        ui.label(tr("競合は Windows が処理します。結合した内容はこのアプリでは元に戻せません。"));
                        for path in self.plan.layout.delegated().take(3) {
                            path_label(ui, path);
                        }
                        if count > 3 {
                            ui.label("…");
                        }
                        if self.plan.layout.can_extend() {
                            retry = ui.button(tr("結合する内容を追加で比較する（最大16,384件・30秒）")).clicked();
                        }
                    }
                    if let Some(path) = &self.plan.estimate.first {
                        ui.label(tr("コピー履歴の既定の上限は 1 操作につき 4,096 項目、256 MiB までです。上限を超えたコピーは元に戻せません。"));
                        path_label(ui, path);
                        ui.checkbox(&mut self.extended, tr("今回だけ履歴を拡張する（合計16,384項目・1 GiBまで）"));
                        ui.label(tr("記録に時間がかかります。単一のフォルダーは子を含め4,096項目までです。"));
                    }
                });
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                cancel = ui.button(tr("キャンセル")).clicked();
                accept = ui.button(tr("続行")).clicked();
            });
        });
        if response.should_close() || cancel {
            out.clear();
            out.push(Message::ResolveTransfer(false));
        } else if retry {
            self.retry = true;
            out.push(Message::ResolveTransfer(true));
        } else if accept {
            self.acknowledged = true;
            if self.choices.is_empty() {
                out.push(Message::ResolveTransfer(true));
            } else {
                if self.plan.layout.can_extend() {
                    self.lookup(ui.ctx().clone());
                }
                ui.ctx().request_repaint();
            }
        }
    }
}

// Shell に送った項目と、送る前に中止した項目を分ける。Windows の中で
// 完了通知がないものを「未着手」「失敗」「成功」のいずれにも決めつけない。
pub(crate) fn completion(
    result: Result<(), String>,
    requested: usize,
    submitted: usize,
    confirmed: usize,
    skipped_before_submission: usize,
    issues: &fast_explorer::shell::TransferIssues,
    target: &Path,
) -> Result<(), String> {
    let waiting = requested.saturating_sub(submitted + skipped_before_submission);
    let unknown =
        submitted.saturating_sub(confirmed + issues.failed + issues.interrupted + issues.skipped);
    if result.is_ok()
        && issues.failed == 0
        && issues.interrupted == 0
        && waiting == 0
        && unknown == 0
    {
        return Ok(());
    }
    let mut parts = Vec::new();
    if let Err(error) = result {
        parts.push(tr(&error).to_owned());
    }
    for (label, count) in [
        ("転送先で確認した項目 {0} 件", confirmed),
        ("{0} 件失敗", issues.failed),
        ("中断 {0} 件", issues.interrupted),
        (
            "スキップ {0} 件",
            skipped_before_submission + issues.skipped,
        ),
        ("未着手 {0} 件", waiting),
        ("結果未確認 {0} 件", unknown),
    ] {
        if count > 0 {
            parts.push(fill(label, count));
        }
    }
    for (source, hr) in &issues.examples {
        parts.push(format!(
            "{}（{}）",
            source.display(),
            windows::core::Error::from_hresult(*hr)
        ));
    }
    parts.push(format!("{}　{}", tr("転送先"), target.display()));
    Err(parts.join("  "))
}

pub(crate) fn history_note(status: &str, outcome: &Outcome) -> String {
    let count = fill(
        "取り消し対象外のコピーが {0} 件あります",
        outcome.unrecorded,
    );
    let scope = if outcome.history.is_empty() {
        tr("Ctrl+Z は前の履歴が対象です。")
    } else {
        tr("Ctrl+Z は記録済みの項目だけが対象です。")
    };
    let recorded = fill("取り消し可能なコピー {0} 件", outcome.recorded_copies);
    let mut note = format!("{count}  {scope}  {recorded}  {status}");
    for path in &outcome.unrecorded_paths {
        note.push_str("  ");
        note.push_str(&path.to_string_lossy());
    }
    if outcome.unrecorded > outcome.unrecorded_paths.len() {
        note.push_str(" …");
    }
    note
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_estimate_includes_named_streams_once_for_files_and_trees() -> std::io::Result<()> {
        use std::fs;
        let temp = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
        if !merge::local_folder(temp.path()) {
            return Ok(());
        }
        let path = temp.path().join("資料");
        fs::write(&path, b"x")?;
        fs::write(temp.path().join("資料:検証"), b"abc")?;
        fs::write(temp.path().join("資料:空"), b"")?;
        // 既に見積もった分だけを合成し、実データは4バイトに留める。
        let estimate = |root: &Path, items, bytes| {
            let mut estimate = Estimate {
                items,
                bytes,
                ..Default::default()
            };
            let directory = root == temp.path();
            estimate.include(root, u64::from(!directory), directory);
            assert_eq!(estimate.single_root().map(PathBuf::as_path), Some(root));
            estimate.scan(&TransferProgress::default());
            estimate
        };
        for (root, count) in [(path.as_path(), 3), (temp.path(), 4)] {
            let exact = estimate(root, MAX_ITEMS - count, MAX_BYTES - 4);
            assert_eq!((exact.items, exact.bytes), (MAX_ITEMS, MAX_BYTES));
            assert!(!exact.exceeded());
            assert_eq!(estimate(root, 0, MAX_BYTES - 3).first.as_ref(), Some(&path));
            assert_eq!(
                estimate(root, MAX_ITEMS - count + 1, 0).first.as_ref(),
                Some(&path)
            );
        }
        let progress = TransferProgress::default();
        progress.cancel();
        let mut cancelled = Estimate::default();
        cancelled.include(&path, 1, false);
        cancelled.scan(&progress);
        assert_eq!((cancelled.items, cancelled.bytes), (1, 1));
        assert!(cancelled.files.is_empty());
        Ok(())
    }

    #[test]
    fn nested_copy_estimate_covers_direct_and_merged_trees_before_transfer() -> std::io::Result<()>
    {
        use std::fs;
        let temp = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
        if !merge::fixed_drive(temp.path()) {
            return Ok(());
        }
        let source = temp.path().join("資料");
        let destination = temp.path().join("先");
        let folder = source.join("下位");
        fs::create_dir_all(&folder)?;
        fs::create_dir(&destination)?;
        let path = folder.join("容量の検査");
        let file = fs::File::create(&path)?;
        // ファイル終端だけ設定し、本文を転送しない。
        for merging in [false, true] {
            if merging {
                fs::create_dir(destination.join("資料"))?;
            }
            file.set_len(MAX_BYTES)?;
            let prepare = || Plan::new(vec![source.clone()], destination.clone(), false, None);
            let small = prepare();
            assert!(!small.has_notice());
            assert_eq!(small.estimate.items, if merging { 2 } else { 3 });
            file.set_len(MAX_BYTES + 1)?;
            let plan = prepare();
            assert_eq!(plan.estimate.first.as_ref(), Some(&path));
            assert!(plan.originals.is_some());
            assert!(matches!(plan.start(false), Message::ReviewTransfer(_)));
            assert!(!destination.join("資料/下位").try_exists()?);
        }
        Ok(())
    }

    #[test]
    fn cancelled_estimate_does_not_visit_children() -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        std::fs::write(dir.path().join("中止"), b"data")?;
        let progress = TransferProgress::default();
        progress.cancel();
        let mut estimate = Estimate::default();
        estimate.include(dir.path(), 0, true);
        estimate.scan(&progress);
        assert_eq!((estimate.items, estimate.bytes), (1, 0));
        assert!(estimate.folders.is_empty());
        Ok(())
    }

    #[test]
    fn copy_estimate_prompts_only_beyond_the_count_or_size_limit() {
        let path = Path::new(r"C:\選択\資料.dat");
        let mut estimate = Estimate::default();
        for _ in 0..MAX_ITEMS {
            estimate.add(path, 0);
        }
        assert!(!estimate.exceeded());
        estimate.add(path, 0);
        assert!(estimate.exceeded());
        let mut plan = Plan::new(Vec::new(), r"C:\受取".into(), false, None);
        plan.estimate.add(path, MAX_BYTES);
        assert!(!plan.has_notice());
        plan.estimate.add(path, 1);
        assert!(plan.has_notice());
        assert!(matches!(plan.start(false), Message::ReviewTransfer(_)));
    }

    #[test]
    fn long_paths_stay_inside_the_notice_and_escape_cancels_without_a_transfer() {
        let ctx = egui::Context::default();
        crate::view::install_fonts(&ctx);
        let name = "長い名前{0}".repeat(200);
        let path = Path::new(&name);
        let mut plan = Plan::new(Vec::new(), path.into(), false, None);
        plan.estimate.add(path, MAX_BYTES + 1);
        let mut review = Review::new(Arc::new(plan), ctx.clone());
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(770., 440.));
        let mut draw = |events| {
            let mut out = Vec::new();
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut frame = ctx.run_ui(input, |ui| review.show(ui, &mut out));
            frame.textures_delta.clear();
            (frame, out)
        };
        let _ = draw(Vec::new());
        let (frame, messages) = draw(Vec::new());
        assert!(messages.is_empty());
        for button in [tr("続行"), tr("キャンセル")] {
            assert!(frame.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Text(t)
                    if t.galley.text() == button && screen.contains(t.pos)
                        && screen.contains(t.pos + t.galley.size()))
            }));
        }
        let (_, messages) = draw(vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(matches!(
            messages.as_slice(),
            [Message::ResolveTransfer(false)]
        ));
    }

    #[test]
    fn copy_history_reports_exact_total_and_bounded_published_paths() {
        let folder = Path::new(r"C:\受取");
        let mut budget = crate::journal::copies::Budget::default();
        for n in 2..=8 {
            budget.omit(folder, std::ffi::OsStr::new(&format!("資料 ({n}).txt")));
        }
        let mut outcome = Outcome::failed(folder.into());
        outcome.unrecorded = budget.unrecorded;
        outcome.unrecorded_paths = budget.examples;
        assert_eq!(outcome.unrecorded, 7);
        assert_eq!(outcome.unrecorded_paths.len(), 3);
        for language in crate::language::Language::all() {
            language.with_active(|| {
                let note = history_note("ok", &outcome);
                assert!(note.contains('7') && note.contains(r"C:\受取\資料 (2).txt"));
                assert!(!note.contains("(5)") && note.ends_with('…'));
                assert!(note.contains(&fill("取り消し可能なコピー {0} 件", 0)));
                let error =
                    completion(Err("error".into()), 6, 2, 2, 0, &Default::default(), folder)
                        .unwrap_err();
                assert!(error.contains(&fill("転送先で確認した項目 {0} 件", 2)));
                assert!(error.contains(&fill("未着手 {0} 件", 4)));
                assert!(
                    !completion(Err("error".into()), 0, 0, 0, 0, &Default::default(), folder)
                        .unwrap_err()
                        .contains(&fill("未着手 {0} 件", 0))
                );
            });
        }
    }

    #[test]
    fn mixed_transfer_distinguishes_cancelled_failed_skipped_unknown_and_waiting() {
        use fast_explorer::shell::TransferIssues;
        let path = Path::new(r"C:\元\日本語😀.txt");
        let target = Path::new(r"C:\先");
        let issues = TransferIssues {
            failed: 1,
            interrupted: 1,
            skipped: 1,
            examples: vec![(path.into(), windows::Win32::Foundation::E_ACCESSDENIED)],
        };
        for language in crate::language::Language::all() {
            language.with_active(|| {
                // 10件のうち事前スキップ2、送出6（成功2・失敗1・中断1・無視1・不明1）、未着手2。
                let msg = completion(Ok(()), 10, 6, 2, 2, &issues, target).unwrap_err();
                for (label, count) in [
                    ("転送先で確認した項目 {0} 件", 2),
                    ("{0} 件失敗", 1),
                    ("中断 {0} 件", 1),
                    ("スキップ {0} 件", 3),
                    ("未着手 {0} 件", 2),
                    ("結果未確認 {0} 件", 1),
                ] {
                    assert!(msg.contains(&fill(label, count)), "{msg}");
                }
                assert!(msg.contains("日本語😀.txt") && msg.contains(r"C:\先"));
            });
        }
        assert!(completion(Ok(()), 5, 2, 2, 3, &Default::default(), target).is_ok());
    }
}
