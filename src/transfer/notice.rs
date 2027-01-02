//! 転送前の確認と、Windows が通知した結果だけに基づく完了案内。
use super::*;
use crate::journal::copies::{EXTENDED_BYTES, EXTENDED_ITEMS, MAX_BYTES, MAX_ITEMS};

// ファイルごとにハンドルを開く補助調査は先頭の一部に限定する。
const STREAM_SAMPLE: usize = 512;

#[derive(Default)]
pub(super) struct Estimate {
    items: usize,
    bytes: u64,
    first: Option<PathBuf>,
    unchecked: Option<PathBuf>,
    roots: usize,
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

    fn beyond_extension(&self) -> bool {
        self.items > EXTENDED_ITEMS || self.bytes > EXTENDED_BYTES
    }

    fn count_child(&mut self, path: impl FnOnce() -> PathBuf, count: usize, bytes: u64) -> bool {
        if !self.account(count, bytes) {
            return false;
        }
        self.first.get_or_insert_with(path);
        // 単一の木では、既定値を超えても拡張で収まる可能性がある。同じ制限時間内で
        // 拡張上限まで確認し、収まらないことが判明したらそこで列挙を終える。
        self.roots != 1 || self.beyond_extension()
    }

    fn unverified(&mut self, path: &Path) {
        self.unchecked.get_or_insert_with(|| path.to_owned());
    }

    pub(super) fn warning(&self) -> Option<&Path> {
        // 未集計の部分があっても、別の項目で超過を確認できればそちらを優先する。
        self.first.as_deref().or(self.unchecked.as_deref())
    }

    pub(super) fn can_extend(&self) -> bool {
        // 複数の木なら、全体が上限を超えても収まる木は履歴に残せる。
        self.warning().is_some() && !(self.roots == 1 && self.beyond_extension())
    }

    pub(super) fn include(&mut self, path: &Path, size: u64, directory: bool) {
        self.roots += 1;
        self.add(path, size);
        if self.exceeded() {
            return;
        }
        if directory {
            self.folders.push(path.to_owned());
        } else if self.files.len() < STREAM_SAMPLE {
            self.files.push(path.to_owned());
        } else {
            self.unverified(path);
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
        let start = Instant::now();
        self.scan_until(progress, || start.elapsed() >= Duration::from_millis(150));
    }

    fn scan_until(&mut self, progress: &TransferProgress, mut expired: impl FnMut() -> bool) {
        let tree = self.folders.first().filter(|_| self.roots == 1).cloned();
        let mut stop = |estimate: &mut Self, path: &Path| {
            if progress.cancelled() {
                true
            } else if expired() {
                estimate.unverified(path);
                true
            } else {
                false
            }
        };
        self.count_children(&mut stop);
        if self.beyond_extension()
            && let Some(tree) = tree
        {
            self.first = Some(tree);
        }
    }

    fn count_children(&mut self, stop: &mut impl FnMut(&mut Self, &Path) -> bool) {
        use std::os::windows::fs::MetadataExt;
        use windows::Win32::Storage::FileSystem::{
            FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_REPARSE_POINT,
        };
        let folders = std::mem::take(&mut self.folders);
        let mut files = std::mem::take(&mut self.files);
        if (folders.is_empty() && files.is_empty()) || self.exceeded() {
            return;
        }
        let skip = FILE_ATTRIBUTE_OFFLINE.0 | FILE_ATTRIBUTE_REPARSE_POINT.0;
        for root in folders {
            if stop(self, &root) {
                return;
            }
            if !merge::local_folder(&root) {
                self.unverified(&root);
                continue;
            }
            let mut pending = vec![root];
            while let Some(folder) = pending.pop() {
                if stop(self, &folder) {
                    return;
                }
                if !folder
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_dir() && m.file_attributes() & skip == 0)
                {
                    self.unverified(&folder);
                    continue;
                }
                let Ok(children) = std::fs::read_dir(&folder) else {
                    self.unverified(&folder);
                    continue;
                };
                for child in children {
                    if stop(self, &folder) {
                        return;
                    }
                    let Ok(child) = child else {
                        self.unverified(&folder);
                        break;
                    };
                    let Ok(meta) = child.metadata() else {
                        self.unverified(&child.path());
                        continue;
                    };
                    if meta.file_attributes() & skip != 0 {
                        self.unverified(&child.path());
                        continue;
                    }
                    if self.count_child(|| child.path(), 1, meta.len()) {
                        return;
                    }
                    if meta.is_dir() {
                        pending.push(child.path());
                    } else if files.len() < STREAM_SAMPLE {
                        files.push(child.path());
                    } else if self.unchecked.is_none() {
                        self.unverified(&child.path());
                    }
                }
            }
        }
        // 通常の列挙を優先し、残り時間だけで名前付きストリームの項目数と容量を足す。
        // 履歴の作成時にはこの概算を使わず、コピー結果を最初から検証する。
        let mut checked_parent = None;
        for file in &files {
            if stop(self, file) {
                return;
            }
            let Some(parent) = file.parent() else {
                self.unverified(file);
                continue;
            };
            if checked_parent != Some(parent) {
                if !merge::local_folder(parent) {
                    self.unverified(file);
                    continue;
                }
                checked_parent = Some(parent);
            }
            let Ok((count, size)) = crate::journal::copies::stream_totals(file) else {
                self.unverified(file);
                continue;
            };
            if self.count_child(|| file.clone(), count, size) {
                return;
            }
        }
    }
}

impl Plan {
    pub(super) fn has_notice(&self) -> bool {
        self.estimate.warning().is_some()
            || self.layout.delegated().len() != 0
            || self.layout.extended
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
                    if self.plan.layout.extended || count > 0 {
                        ui.strong(review::summary(self.plan.conflicts.len(), count > 0));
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
                    let estimate = &self.plan.estimate;
                    if let Some(path) = estimate.warning() {
                        if !estimate.can_extend() {
                            ui.label(tr("この項目は16,384項目または1 GiBを超えるため、履歴を拡張しても元に戻せません。"));
                        } else {
                            if !estimate.exceeded() {
                                ui.label(tr("コピー履歴に収まるか確認できなかった項目があります。"));
                            }
                            ui.label(tr("コピー履歴の既定の上限は 1 操作につき 4,096 項目、256 MiB までです。上限を超えたコピーは元に戻せません。"));
                        }
                        path_label(ui, path);
                    }
                    if estimate.can_extend() {
                        ui.checkbox(&mut self.extended, tr("今回だけ履歴を拡張する（合計16,384項目・1 GiBまで）"));
                        ui.label(tr("記録に時間がかかります。フォルダー内の項目も合計に含みます。"));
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

// Shell のエラー文は転送ワーカーで一度だけ取得し、UIには表示用の情報だけを渡す。
// 結果の履歴やタグ、ファイル操作のためのハンドルは保持しない。
pub(crate) struct IssueReport {
    heading: &'static str,
    rows: Vec<(String, String)>,
    omitted: usize,
}

impl IssueReport {
    pub(crate) fn title(&self) -> &str {
        tr(self.heading)
    }
    pub(crate) fn extracted(rows: Vec<(String, String)>, omitted: usize) -> Arc<Self> {
        Arc::new(Self {
            heading: "展開結果",
            rows,
            omitted,
        })
    }

    pub(crate) fn new(issues: &fast_explorer::shell::TransferIssues) -> Option<Arc<Self>> {
        if issues.examples.is_empty() && issues.stopped.is_none() {
            return None;
        }
        let mut rows =
            Vec::with_capacity(issues.examples.len() + usize::from(issues.stopped.is_some()));
        if let Some((path, code)) = &issues.stopped {
            let reason = if *code == windows::Win32::Foundation::E_ABORT {
                fill("転送元の項目または親フォルダーを再確認できません。{0}", "")
                    .trim_end()
                    .into()
            } else {
                windows::core::Error::from_hresult(*code).to_string()
            };
            rows.push((path.display().to_string(), reason));
        }
        rows.extend(issues.examples.iter().map(|(path, code)| {
            (
                path.display().to_string(),
                windows::core::Error::from_hresult(*code).to_string(),
            )
        }));
        Some(Arc::new(Self {
            heading: "転送エラーの詳細",
            rows,
            omitted: issues.omitted,
        }))
    }

    pub(crate) fn show(&self, ui: &mut Ui) {
        let size = ui.ctx().content_rect().size();
        ui.strong(self.title());
        if self.omitted > 0 {
            ui.label(fill("詳細を省略した通知 {0} 件", self.omitted));
        }
        ui.separator();
        // 折り返した長いパスで画面外へはみ出さないよう、一覧は各2行で固定する。
        // 表示範囲の行だけを組み立て、マウスを置いた行では全文も確認できる。
        let height = ui.text_style_height(&egui::TextStyle::Body).max(18.);
        let space = ui.spacing().item_spacing.y;
        crate::view::ScrollArea::vertical()
            .max_height((size.y * 0.55).clamp(64., 360.))
            .show_rows(ui, height * 2. + space, self.rows.len(), |ui, range| {
                for index in range {
                    let (path, reason) = &self.rows[index];
                    let width = ui.available_width();
                    for text in [path, reason] {
                        ui.add_sized([width, height], egui::Label::new(text.as_str()).truncate())
                            .on_hover_ui(|ui| details(ui, text));
                    }
                }
            });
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
        && issues.child_errors == 0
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
        ("フォルダー内のエラー通知 {0} 件", issues.child_errors),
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
    if let Some((path, reason)) = &issues.stopped {
        if *reason == windows::Win32::Foundation::E_ABORT {
            parts.push(fill(
                "転送元の項目または親フォルダーを再確認できません。{0}",
                path.display(),
            ));
        } else {
            parts.push(path.display().to_string());
        }
    }
    // ステータスバーと読み上げの要約は従来通り3件まで。残りは詳細画面に表示する。
    for (source, hr) in issues.examples.iter().take(3) {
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
    fn error_report_keeps_more_notifications_than_the_status_summary() {
        use windows::Win32::Foundation::E_ACCESSDENIED;
        let target = Path::new(r"C:\先");
        assert!(IssueReport::new(&Default::default()).is_none());
        let issues = fast_explorer::shell::TransferIssues {
            failed: 1,
            child_errors: 135,
            omitted: 8,
            examples: (1..=128)
                .map(|i| {
                    (
                        PathBuf::from(format!(r"C:\資料\項目{i:03}.txt")),
                        E_ACCESSDENIED,
                    )
                })
                .collect(),
            ..Default::default()
        };
        for language in crate::language::Language::all() {
            language.with_active(|| {
                let summary = completion(Ok(()), 4, 3, 1, 0, &issues, target).unwrap_err();
                assert!(summary.contains("項目003.txt") && !summary.contains("項目004.txt"));
                assert!(summary.contains(&fill("フォルダー内のエラー通知 {0} 件", 135)));
                assert!(summary.contains(&fill("結果未確認 {0} 件", 1)));
                let report = IssueReport::new(&issues).unwrap();
                assert_eq!(report.omitted, 8);
                assert_eq!(report.rows.len(), 128);
                assert!(report.rows[127].0.ends_with("項目128.txt"));
                assert!(!report.rows[127].1.is_empty());
            });
        }
    }

    #[test]
    fn incomplete_copy_estimates_offer_review_without_claiming_an_overflow() {
        let progress = TransferProgress::default();
        for (path, directory, timeout) in [
            (Path::new(r"\\test-server\share\未集計"), true, false),
            (Path::new(r"\\test-server\share\資料.txt"), false, false),
            (Path::new(r"C:\時間切れ"), true, true),
            (Path::new(r"C:\時間切れ\資料.txt"), false, true),
        ] {
            // UNC はドライブ照会前に、時間切れは属性照会前に打ち切る。実際の接続はしない。
            // 転送先の実体確認を通してから、見積もりの警告だけを検査する。
            let destination = tempfile::tempdir().unwrap();
            let mut plan = Plan::new(Vec::new(), destination.path().into(), false, None);
            plan.estimate.include(path, 0, directory);
            plan.estimate.scan_until(&progress, || timeout);
            assert_eq!(plan.estimate.warning(), Some(path));
            assert!(!plan.estimate.exceeded());
            assert!(plan.estimate.can_extend());
            assert!(matches!(plan.start(false), Message::ReviewTransfer(_)));
        }
        let mut estimate = Estimate::default();
        for _ in 0..STREAM_SAMPLE {
            estimate.include(Path::new("集計候補"), 0, false);
        }
        assert!(estimate.warning().is_none());
        let extra = Path::new("未確認のストリーム");
        estimate.include(extra, 0, false);
        assert_eq!(estimate.warning(), Some(extra));
        assert_eq!(estimate.files.len(), STREAM_SAMPLE);
        let large = Path::new("上限超過");
        estimate.include(large, MAX_BYTES + 1, false);
        assert!(estimate.exceeded());
        assert_eq!(estimate.warning(), Some(large));
    }

    #[test]
    fn a_single_tree_can_extend_until_the_full_transfer_limit() -> std::io::Result<()> {
        let temp = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
        if !merge::local_folder(temp.path()) {
            return Ok(());
        }
        let path = temp.path().join("末尾");
        std::fs::write(&path, b"x")?;
        std::fs::write(temp.path().join("末尾:追記"), b"y")?;
        let scan = |items, bytes| {
            let mut estimate = Estimate::default();
            estimate.include(temp.path(), 0, true);
            // 集計済みの木の末尾の2件（本文とストリーム）だけ実際に調べる。
            estimate.items = items;
            estimate.bytes = bytes;
            estimate.scan_until(&TransferProgress::default(), || false);
            estimate
        };
        let regular = scan(MAX_ITEMS - 2, MAX_BYTES - 2);
        assert!(regular.warning().is_none());
        for estimate in [
            scan(MAX_ITEMS, 0),
            scan(EXTENDED_ITEMS - 2, EXTENDED_BYTES - 2),
        ] {
            assert_eq!(estimate.warning(), Some(path.as_path()));
            assert!(estimate.exceeded() && estimate.can_extend());
        }
        let mut estimate = scan(EXTENDED_ITEMS - 1, 0);
        assert_eq!(estimate.warning(), Some(temp.path()));
        assert!(estimate.exceeded() && estimate.beyond_extension());
        assert!(!estimate.can_extend());
        // 追加比較で別の木を個別に処理できるようになれば、その分には拡張を選べる。
        estimate.include(Path::new("別の木"), 0, true);
        assert!(estimate.can_extend());
        let oversized = scan(0, EXTENDED_BYTES - 1);
        assert_eq!(oversized.warning(), Some(temp.path()));
        assert!(!oversized.can_extend());
        let mut file = Estimate::default();
        file.include(&path, EXTENDED_BYTES + 1, false);
        assert!(file.exceeded() && !file.can_extend());
        Ok(())
    }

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
                roots: usize::from(items != 0 || bytes != 0),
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
        assert!(estimate.warning().is_none());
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
        let destination = tempfile::tempdir().unwrap();
        let mut plan = Plan::new(Vec::new(), destination.path().into(), false, None);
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
            let mut frame = ctx.run_ui(input, |ui| {
                review.show(ui, &mut out, &mut Default::default())
            });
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
    fn child_errors_are_not_subtracted_from_the_number_of_top_level_items() {
        use windows::Win32::Foundation::{E_ABORT, E_ACCESSDENIED};
        let folder = Path::new(r"C:\先");
        let mut issues = fast_explorer::shell::TransferIssues {
            child_errors: 1,
            examples: vec![(r"C:\元\資料\子.txt".into(), E_ACCESSDENIED)],
            ..Default::default()
        };
        // 親の成功通知だけでは中のすべてが転送されたと断定しない。
        assert!(completion(Ok(()), 1, 1, 1, 0, &issues, folder).is_err());
        issues.failed = 1;
        issues.stopped = Some((r"C:\元\確認不可.txt".into(), E_ABORT));
        for language in crate::language::Language::all() {
            language.with_active(|| {
                let message = completion(Ok(()), 4, 3, 1, 0, &issues, folder).unwrap_err();
                for label in [
                    "{0} 件失敗",
                    "フォルダー内のエラー通知 {0} 件",
                    "未着手 {0} 件",
                    "結果未確認 {0} 件",
                ] {
                    assert!(message.contains(&fill(label, 1)), "{message}");
                }
                assert!(message.contains("子.txt") && message.contains("確認不可.txt"));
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
            ..Default::default()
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
