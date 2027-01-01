//! 転送先の同名ファイルを比較してからShellに渡す。UIはファイルを開かず、
//! 比較結果の届いていない行でもスキップやキャンセルを選べる。
use crate::language::{fill, tr};
mod notice;
pub(crate) use notice::{IssueReport, completion, details, history_note};
mod merge;
mod paste;
#[cfg(test)]
mod replacement_tests;
mod review;
#[cfg(test)]
pub(crate) mod source_tests;
use crate::{
    app::Message,
    file_drop::Outcome,
    journal::publication::transfer::{Comparison, Replacement},
    journal::{ParentCache, TransferSource, Version},
};
use eframe::egui::{self, Ui};
use fast_explorer::shell::TransferProgress;
use paste::{Mode, Routing};
pub(crate) use paste::{Source, same_root};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Choice {
    #[default]
    Pending,
    Replace,
    Skip,
    Both,
}

#[derive(Debug)]
struct Details(Version, Version, Result<Comparison, String>);

#[derive(Default)]
struct Batches {
    normal: Vec<PathBuf>,
    both: Vec<PathBuf>,
    replacements: Vec<Replacement>,
}

struct Conflict {
    index: usize,
    target: PathBuf,
    details: OnceLock<Result<Details, String>>,
}
impl Conflict {
    fn versions(&self, source: &Path) -> Result<(Version, Version), String> {
        let read = |p: &Path| Version::read(p).map_err(|e| format!("{}（{e}）", p.display()));
        Ok((read(source)?, read(&self.target)?))
    }

    #[cfg(test)]
    fn read(&self, source: &Path) -> Result<Details, String> {
        self.compare(source, &AtomicBool::new(false))
    }

    fn compare(&self, source: &Path, stop: &AtomicBool) -> Result<Details, String> {
        let (a, b) = self.versions(source)?;
        // 元と先の本文を読めない場合でも、日時と長さで「両方保持」は選べる。
        let proof = Comparison::capture(source, a, &self.target, b, || {
            if stop.load(Ordering::Acquire) {
                Err(std::io::ErrorKind::Interrupted.into())
            } else {
                Ok(())
            }
        })
        .map_err(|e| e.to_string());
        Ok(Details(a, b, proof))
    }

    fn ready(&self, choice: Choice) -> bool {
        match choice {
            Choice::Pending => false,
            Choice::Skip => true,
            Choice::Replace => matches!(self.details.get(), Some(Ok(Details(_, _, Ok(_))))),
            Choice::Both => matches!(self.details.get(), Some(Ok(_))),
        }
    }
}

#[derive(Clone, Default)]
struct Originals {
    // 取得できなかったパスも記録し、後から同名の項目で補わない。
    entries: HashMap<PathBuf, Option<TransferSource>>,
    merged: Vec<PathBuf>,
}

impl Originals {
    fn selected(paths: &[PathBuf], progress: &TransferProgress) -> Self {
        let mut originals = Self::default();
        if paths.len() > 1 {
            originals.entries.reserve(paths.len());
            let mut parents = ParentCache::default();
            for source in paths {
                if progress.cancelled() {
                    break;
                }
                originals.capture(source, &mut parents);
            }
        }
        originals
    }

    fn capture(&mut self, path: &Path, parents: &mut ParentCache) {
        self.entries
            .entry(path.to_owned())
            .or_insert_with(|| TransferSource::capture(path, parents));
    }

    fn check(&self, path: &Path, parents: &mut ParentCache) -> Result<(), String> {
        if let Some(Some(expected)) = self.entries.get(path)
            && TransferSource::capture(path, parents).as_ref() == Some(expected)
        {
            return Ok(());
        }
        Err(fill(
            "転送元の項目または親フォルダーを再確認できません。{0}",
            path.display(),
        ))
    }
}

pub struct Plan {
    drop_location: Option<crate::journal::DropLocation>,
    paths: Vec<PathBuf>,
    originals: Option<Arc<Originals>>,
    routing: Routing,
    destination: PathBuf,
    track_moves: bool,
    conflicts: Vec<Conflict>,
    layout: merge::Layout,
    empty_move: bool,
    estimate: notice::Estimate,
}

impl Plan {
    #[cfg(test)]
    pub fn new(paths: Vec<PathBuf>, destination: PathBuf, moving: bool, cut: Option<u32>) -> Self {
        let source = cut.map_or(Source::Explicit, Source::Cut);
        Self::prepare(paths, destination, moving, source, Arc::default())
    }

    #[cfg(test)]
    pub(crate) fn for_drop(
        paths: Vec<PathBuf>,
        destination: PathBuf,
        moving: bool,
        skipped: usize,
    ) -> Self {
        Self::prepare(
            paths,
            destination,
            moving,
            Source::Drop(skipped),
            Arc::default(),
        )
    }

    pub(crate) fn checked_tab(mut self, location: crate::journal::DropLocation) -> Self {
        self.drop_location = Some(location);
        self
    }

    // OLE の Drop はワーカーの実行より先に戻る。その間に同名の別物が
    // 作られても実行・競合解決・Shell 委譲の各段階で元の ID と照合する。
    pub(crate) fn preserve_drop_sources(&mut self, origins: &crate::file_drop::ole::Origins) {
        let selected = self.originals.get_or_insert_with(Arc::default);
        let selected = Arc::make_mut(selected);
        for (path, source) in origins.iter() {
            selected.entries.insert(path.clone(), source.clone());
        }
    }

    pub(crate) fn prepare(
        mut paths: Vec<PathBuf>,
        destination: PathBuf,
        moving: bool,
        source: Source,
        progress: Arc<TransferProgress>,
    ) -> Self {
        let routing = Routing::new(&mut paths, &destination, moving, source);
        // 低速な転送先の照会やフォルダーの結合探索を始める前に、選択項目を固定する。
        let originals = Originals::selected(&paths, &progress);
        Self::discover(paths, destination, routing, originals, progress)
    }

    fn discover(
        paths: Vec<PathBuf>,
        destination: PathBuf,
        routing: Routing,
        mut originals: Originals,
        progress: Arc<TransferProgress>,
    ) -> Self {
        let mut plan = Self {
            drop_location: None,
            routing,
            originals: None,
            paths: Vec::with_capacity(paths.len()),
            destination,
            track_moves: false,
            conflicts: Vec::new(),
            layout: merge::Layout::new(progress),
            empty_move: false,
            estimate: notice::Estimate::default(),
        };
        for source in paths {
            if plan.layout.progress.cancelled() {
                break;
            }
            let Some(name) = source.file_name() else {
                plan.paths.push(source);
                continue;
            };
            let target = plan.destination.join(name);
            let moving = plan.routing.mode.moves(&source, &target);
            let existing = if crate::file_drop::same_folder(&source, &target) {
                None
            } else {
                target.symlink_metadata().ok()
            };
            let info = if moving && existing.is_none() {
                None
            } else {
                source.symlink_metadata().ok()
            };
            if let Some(existing) = existing {
                if let Some(path) =
                    merge::collision_link(&source, info.as_ref(), &target, &existing)
                {
                    plan.layout.reject_link(path);
                    break;
                }
                if existing.is_file() && info.as_ref().is_some_and(|m| m.is_file()) {
                    if originals.entries.is_empty() {
                        originals.capture(&source, &mut ParentCache::default());
                    }
                    plan.conflict(target);
                } else if merge::plain_dir(&existing) && info.as_ref().is_some_and(merge::plain_dir)
                {
                    // 結合後も最上位の同一性は捨てない。展開で増えた子だけ追加する。
                    let mut parents = ParentCache::default();
                    originals.capture(&source, &mut parents);
                    let Some(files) = plan.layout.expand(&source, &target) else {
                        plan.paths.push(source);
                        continue;
                    };
                    plan.add_merge(source, files, moving, &mut originals, &mut parents);
                    continue;
                }
            }
            if !moving && let Some(meta) = info.as_ref() {
                plan.estimate
                    .include(&source, meta.len(), merge::plain_dir(meta));
            }
            if plan.estimate.exceeded() && originals.entries.is_empty() {
                originals.capture(&source, &mut ParentCache::default());
            }
            plan.paths.push(source);
        }
        if plan.layout.blocked.is_none() {
            // 単独の通常コピーは確認画面が必要な場合だけ照合を追加する。
            // 見積もりの前に得た実体を保存し、確認中の同名差し替えを検出する。
            let candidate = if originals.entries.is_empty()
                && let Some(path) = plan.estimate.single_root()
            {
                Some((
                    path.clone(),
                    TransferSource::capture(path, &mut ParentCache::default()),
                ))
            } else {
                None
            };
            plan.estimate.scan(&plan.layout.progress);
            if plan.estimate.warning().is_some()
                && let Some((path, entry)) = candidate
            {
                originals.entries.insert(path, entry);
            }
        }
        if !originals.entries.is_empty() {
            plan.originals = Some(Arc::new(originals));
        }
        plan
    }

    fn add_merge(
        &mut self,
        source: PathBuf,
        files: Vec<merge::Item>,
        moving: bool,
        originals: &mut Originals,
        parents: &mut ParentCache,
    ) {
        self.empty_move |= moving && files.is_empty();
        originals.merged.push(source);
        for file in files {
            if self.layout.progress.cancelled() {
                break;
            }
            // 結合した親はコピーしない。比較時に取得済みの子のサイズを使う。
            if !(moving || file.directory && self.layout.is_delegated(&file.source)) {
                self.estimate
                    .include(&file.source, file.size, file.directory);
            }
            originals.capture(&file.source, parents);
            if let Some(dest) = file.conflict {
                self.conflict(dest);
            }
            self.paths.push(file.source);
        }
    }

    // 確認画面から一度だけ要求できる。登録済みの項目とその順序は維持し、
    // Windows に渡す予定だった木を、最後まで比較できた場合だけ子に置き換える。
    fn extend_comparison(&mut self) -> Result<(), String> {
        let invalid = "比較情報または選択が不足しています";
        if !self.layout.can_extend() {
            return Err(invalid.into());
        }
        let mut originals = self.originals.take().ok_or(invalid)?;
        let selected = Arc::get_mut(&mut originals).ok_or(invalid)?;
        let mut parents = ParentCache::default();
        self.layout.extend();
        let mut conflicts = std::mem::take(&mut self.conflicts).into_iter().peekable();
        for (i, source) in std::mem::take(&mut self.paths).into_iter().enumerate() {
            self.check_cancel()?;
            if let Some(files) = self.layout.retry(&source, &self.destination)? {
                selected.check(&source, &mut parents)?;
                let moving = self.routing.mode.moves(&source, &self.destination);
                self.add_merge(source, files, moving, selected, &mut parents);
                continue;
            }
            if let Some(mut conflict) = conflicts.next_if(|c| c.index == i) {
                conflict.index = self.paths.len();
                self.conflicts.push(conflict);
            }
            self.paths.push(source);
        }
        self.originals = Some(originals);
        self.estimate.scan(&self.layout.progress);
        self.check_cancel()
    }

    fn conflict(&mut self, target: PathBuf) {
        self.conflicts.push(Conflict {
            index: self.paths.len(),
            target,
            details: OnceLock::new(),
        });
    }

    fn check_cancel(&self) -> Result<(), String> {
        self.layout.check_cancel()
    }

    pub fn start(mut self, track_moves: bool) -> Message {
        self.track_moves = track_moves;
        if let Err(error) = self.check_cancel() {
            let mut outcome = Outcome::failed(self.destination.clone());
            outcome.result = Err(error);
            return Message::DropDone(Arc::new(outcome));
        }
        if let Some(error) = &self.layout.blocked {
            let mut outcome = Outcome::failed(self.destination.clone());
            outcome.result = Err(error.clone());
            return Message::DropDone(Arc::new(outcome));
        }
        if self.conflicts.is_empty() && !self.has_notice() {
            self.execute(&[])
        } else {
            Message::ReviewTransfer(Arc::new(self))
        }
    }

    fn ready(&self, choices: &[Choice]) -> bool {
        choices.len() == self.conflicts.len()
            && self
                .conflicts
                .iter()
                .zip(choices)
                .all(|(c, &choice)| c.ready(choice))
    }

    fn batches(&self, choices: &[Choice]) -> Result<Batches, String> {
        if !self.ready(choices) {
            return Err("比較情報または選択が不足しています".into());
        }
        self.layout.validate(self.routing.mode)?;
        let mut batches = Batches::default();
        let mut conflicts = self.conflicts.iter().zip(choices).peekable();
        let mut parents = ParentCache::default();
        if let Some(originals) = &self.originals {
            for folder in &originals.merged {
                self.check_cancel()?;
                originals.check(folder, &mut parents)?;
            }
        }
        for (i, path) in self.paths.iter().enumerate() {
            self.check_cancel()?;
            let conflict = conflicts.next_if(|(c, _)| c.index == i);
            if matches!(conflict, Some((_, Choice::Skip))) {
                continue;
            }
            if let Some(originals) = &self.originals {
                originals.check(path, &mut parents)?;
            }
            if let Some((c, &choice)) = conflict {
                // ファイル名だけでなく、確認画面が使用したID、更新日時、長さ、属性を再照合。
                let Some(Ok(Details(a, b, proof))) = c.details.get() else {
                    return Err("比較情報または選択が不足しています".into());
                };
                if c.versions(path)? != (*a, *b) {
                    return Err(format!(
                        "確認中に項目が変更されたため転送を中止しました。{}",
                        path.display()
                    ));
                }
                if choice == Choice::Both {
                    batches.both.push(path.clone());
                } else {
                    let moving = self.routing.mode.moves(path, &c.target);
                    let protection = proof.as_ref().map_err(Clone::clone)?;
                    let replacement = protection.lock(path, &c.target, moving).map_err(|e| {
                        format!(
                            "転送元または置換先を再確認できません。{}（{e}）",
                            c.target.display()
                        )
                    })?;
                    batches.replacements.push(replacement);
                }
                continue;
            }
            batches.normal.push(path.clone());
        }
        Ok(batches)
    }

    fn execute(&self, choices: &[Choice]) -> Message {
        self.execute_with_history(choices, false)
    }

    fn execute_with_history(&self, choices: &[Choice], extended: bool) -> Message {
        self.execute_batches(choices, self.receipts(extended))
    }

    fn receipts(&self, extended: bool) -> merge::Completed {
        merge::Completed {
            budget: crate::journal::copies::Budget::new(extended),
            check_source: self.originals.as_ref().map(|originals| {
                let originals = originals.clone();
                Arc::new(move |path: &Path| {
                    originals.check(path, &mut ParentCache::default()).is_ok()
                }) as fast_explorer::shell::SourceCheck
            }),
            track_moves: self.track_moves || self.routing.needs_receipts(),
            ..Default::default()
        }
    }

    fn execute_batches(&self, choices: &[Choice], mut completed: merge::Completed) -> Message {
        let skipped = self.routing.skipped + choices.iter().filter(|&&c| c == Choice::Skip).count();
        let result = (|| {
            self.check_cancel()?;
            let _leases = self
                .drop_location
                .as_ref()
                .map(|location| location.guard(&self.destination))
                .transpose()
                .map_err(|e| {
                    format!(
                        "{}（{e}）",
                        fill("{0} を確認できません。", self.destination.display())
                    )
                })?;
            let Batches {
                normal,
                both,
                replacements,
            } = self.batches(choices)?;
            let mode = self.routing.mode;
            // 既存の空の木どうしの結合には、Shell に送る子がない。
            let mut moved = self.empty_move;
            for item in replacements {
                self.check_cancel()?;
                moved |= item.moving;
                completed.replace(item, &self.destination, &self.layout.progress)?;
            }
            for (keep_both, batch) in [(false, normal), (true, both)] {
                for (moving, items) in mode.split(batch, &self.destination) {
                    if !items.is_empty() {
                        self.check_cancel()?;
                        self.layout.transfer(
                            &items,
                            &self.destination,
                            moving,
                            keep_both,
                            &mut completed,
                        )?;
                        moved |= moving;
                    }
                }
            }
            self.check_cancel()?;
            if moved {
                self.layout.finish_move(mode, &mut completed)?;
            }
            Ok(())
        })();
        completed.finish_history();
        self.routing.finish(&completed.tag_paths);
        let result = notice::completion(
            result,
            self.paths.len() + self.routing.skipped,
            completed.submitted,
            completed.confirmed,
            skipped,
            &completed.issues,
            &self.destination,
        );
        Message::DropDone(Arc::new(Outcome {
            sources: self.routing.sources.clone(),
            mixed: self.routing.mode == Mode::Mixed,
            destination: self.destination.clone(),
            result,
            issue_report: IssueReport::new(&completed.issues),
            history: Arc::new(completed.history),
            tag_paths: Arc::new(completed.tag_paths),
            created: Arc::new(completed.created),
            skipped: skipped + completed.issues.skipped,
            recorded_copies: completed.budget.recorded,
            unrecorded: completed.budget.unrecorded,
            unrecorded_paths: completed.budget.examples,
            renamed: completed.budget.renamed,
        }))
    }
}

pub struct Review {
    inspecting: Option<usize>,
    expanded: Option<usize>,
    extended: bool,
    retry: bool,
    plan: Arc<Plan>,
    acknowledged: bool,
    choices: Vec<Choice>,
    pending: usize,
    cancel: Arc<AtomicBool>,
}
impl Drop for Review {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

impl Review {
    pub fn new(plan: Arc<Plan>, ctx: egui::Context) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let review = Self {
            inspecting: None,
            expanded: None,
            extended: plan.estimate.extend_history,
            retry: false,
            choices: vec![Choice::Pending; plan.conflicts.len()],
            pending: plan.conflicts.len(),
            acknowledged: false,
            plan,
            cancel,
        };
        // 追加探索の選択中は比較用ワーカーに計画を共有しない。
        if !review.plan.layout.can_extend() {
            review.lookup(ctx);
        }
        review
    }

    fn lookup(&self, ctx: egui::Context) {
        let plan = &self.plan;
        if plan.conflicts.is_empty() {
            return;
        }
        let stop = self.cancel.clone();
        let lookup = plan.clone();
        let worker = std::thread::Builder::new()
            .name("transfer-details".into())
            .spawn(move || {
                let mut last = Instant::now();
                for conflict in &lookup.conflicts {
                    if stop.load(Ordering::Acquire) {
                        return;
                    }
                    let _ = conflict
                        .details
                        .set(conflict.compare(&lookup.paths[conflict.index], &stop));
                    if last.elapsed() >= Duration::from_millis(80) {
                        ctx.request_repaint();
                        last = Instant::now();
                    }
                }
                ctx.request_repaint();
            });
        if let Err(e) = worker {
            for conflict in &plan.conflicts {
                let _ = conflict.details.set(Err(e.to_string()));
            }
        }
    }
    pub fn submit(mut self, ctx: &crate::worker::Workers) {
        let failed = Outcome::failed(self.plan.destination.clone());
        let plan = self.plan.clone();
        let choices = std::mem::take(&mut self.choices);
        let language = crate::language::current();
        let acknowledged = self.acknowledged;
        let extended = self.extended && plan.estimate.can_extend();
        let retry = self.retry;
        drop(self);
        _ = ctx.submit(
            move |_| {
                language.with_active(|| {
                    if retry {
                        let mut plan = plan;
                        let result = Arc::get_mut(&mut plan)
                            .ok_or_else(|| "比較情報または選択が不足しています".to_owned())
                            .and_then(|plan| {
                                plan.estimate.extend_history = extended;
                                plan.extend_comparison()
                            });
                        if let Err(error) = result {
                            let mut outcome = Outcome::failed(plan.destination.clone());
                            outcome.result = Err(error);
                            return Message::DropDone(Arc::new(outcome));
                        }
                        // 再探索だけで転送を開始しない。結果を表示して改めて同意を得る。
                        return Message::ReviewTransfer(plan);
                    }
                    if plan.has_notice() && !acknowledged {
                        return Message::DropDone(Arc::new(Outcome::failed(
                            plan.destination.clone(),
                        )));
                    }
                    plan.execute_with_history(&choices, extended)
                })
            },
            Message::DropDone(Arc::new(failed)),
        );
    }
    pub fn show(&mut self, ui: &Ui, out: &mut Vec<Message>, icons: &mut crate::app::IconCache) {
        if !self.acknowledged && self.plan.has_notice() {
            self.show_notice(ui, out);
            return;
        }
        // 詳細を読んでいる間は一覧の決定・キャンセル操作にキーを渡さない。
        if let Some(index) = self.inspecting {
            if self.show_comparison(ui, index) {
                self.inspecting = None;
            }
            return;
        }
        let mut cancel = false;
        let response =
            egui::Modal::new(egui::Id::unique("transfer-conflicts")).show(ui.ctx(), |ui| {
                let size = ui.ctx().content_rect().size();
                ui.set_width((size.x - 74.).clamp(430., 896.));
                ui.spacing_mut().item_spacing = egui::vec2(8., 6.);
                ui.heading(review::summary(
                    self.choices.len(),
                    self.plan.layout.delegated().len() != 0,
                ));
                let verb = match self.plan.routing.mode {
                    Mode::Move => tr("移動先"),
                    Mode::Copy => tr("コピー先"),
                    Mode::Mixed => tr("転送先"),
                };
                let path = format!("{verb}　{}", self.plan.destination.display());
                ui.add(egui::Label::new(path.as_str()).truncate())
                    .on_hover_text(&path);
                // 一括操作は言語によって長くなる。比較行の高さを変えず、ここだけ折り返す。
                ui.horizontal_wrapped(|ui| {
                    ui.strong(tr("すべてに適用"));
                    for (choice, text) in OPTIONS {
                        if ui.button(tr(text)).clicked() {
                            self.choices.fill(choice);
                            self.pending = 0;
                        }
                    }
                    if ui.button(tr("選択を解除")).clicked() {
                        self.choices.fill(Choice::Pending);
                        self.pending = self.choices.len();
                    }
                });
                ui.separator();
                let clock = crate::dates::Clock::new(crate::dates::Format::Universal);
                // 展開は1件だけ。表示行を1つ差し込むことで、全件の高さの計算や再構成を避ける。
                let expanded = self.expanded;
                let count = self.choices.len() + usize::from(expanded.is_some());
                crate::view::ScrollArea::vertical()
                    .id_salt("transfer-list")
                    .max_height((size.y - 254.).clamp(108., 520.))
                    .show_rows(ui, 110., count, |ui, rows| {
                        for pos in rows {
                            let (index, detail) = review::row_at(pos, expanded);
                            let conflict = &self.plan.conflicts[index];
                            let source = &self.plan.paths[conflict.index];
                            if detail {
                                ui.push_id(("paths", index), |ui| {
                                    review::inline_paths(ui, source, conflict);
                                });
                                continue;
                            }
                            let mut header = review::Header {
                                expanded: expanded == Some(index),
                                image: icons.file_image(source),
                            };
                            let choice = &mut self.choices[index];
                            let pending = *choice == Choice::Pending;
                            ui.push_id(index, |ui| {
                                ui.allocate_ui(egui::vec2(ui.available_width(), 110.), |ui| {
                                    if conflict.row(
                                        ui,
                                        source,
                                        &self.plan.destination,
                                        &clock,
                                        choice,
                                        &mut header,
                                    ) {
                                        self.inspecting = Some(index);
                                    }
                                });
                            });
                            if header.expanded != (expanded == Some(index)) {
                                self.expanded = header.expanded.then_some(index);
                            }
                            if pending && *choice != Choice::Pending {
                                self.pending -= 1;
                            }
                        }
                    });
                ui.separator();
                ui.weak(tr("置換は元に戻せません。"));
                ui.horizontal(|ui| {
                    let ready = self.pending == 0 && self.plan.ready(&self.choices);
                    if self.pending != 0 {
                        ui.label(fill("未選択 {0} 件", self.pending));
                    } else if !ready {
                        ui.label(tr("比較情報を確認してください"));
                    } else {
                        ui.label(tr("すべて選択済み"));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr("キャンセル")).clicked() {
                            cancel = true;
                        }
                        if ui
                            .add_enabled(ready, egui::Button::new(tr("続行")))
                            .clicked()
                        {
                            out.push(Message::ResolveTransfer(true));
                        }
                    });
                });
            });
        if response.should_close() || cancel {
            out.clear();
            out.push(Message::ResolveTransfer(false));
        }
    }
}

const OPTIONS: [(Choice, &str); 3] = [
    (Choice::Replace, "置換"),
    (Choice::Skip, "スキップ"),
    (Choice::Both, "両方保持"),
];

impl Conflict {
    fn row(
        &self,
        ui: &mut Ui,
        source: &Path,
        root: &Path,
        clock: &crate::dates::Clock,
        choice: &mut Choice,
        header: &mut review::Header,
    ) -> bool {
        ui.spacing_mut().item_spacing.y = 3.;
        // 同名ファイルでもサブフォルダーで判別できる。ホバーで省略前のパスを示す。
        let title = self
            .target
            .strip_prefix(root)
            .unwrap_or(&self.target)
            .display()
            .to_string();
        let from = tr("元");
        let to = tr("先");
        ui.horizontal(|ui| {
            header.show(ui);
            ui.add(egui::Label::new(egui::RichText::new(title).strong()).truncate())
                .on_hover_text(format!(
                    "{from}　{}\n{to}　{}",
                    source.display(),
                    self.target.display()
                ));
        });
        match self.details.get() {
            Some(Ok(Details(a, b, _))) => {
                ui.add(egui::Label::new(review::line(clock, from, a, b)).truncate())
                    .on_hover_text(source.display().to_string());
                ui.add(egui::Label::new(review::line(clock, to, b, a)).truncate())
                    .on_hover_text(self.target.display().to_string());
            }
            Some(Err(e)) => {
                let message = tr("比較できません。スキップまたはキャンセルしてください。");
                ui.add(egui::Label::new(message).truncate())
                    .on_hover_text(format!("{message}\n{e}"));
                ui.add_space(19.);
            }
            None => {
                ui.label(tr("比較情報を取得中…"));
                ui.add_space(19.);
            }
        }
        ui.horizontal(|ui| {
            for (action, text) in OPTIONS {
                if action == Choice::Replace
                    && let Some(Ok(Details(_, _, Err(error)))) = self.details.get()
                {
                    ui.add_enabled(false, egui::Button::selectable(false, tr(text)))
                        .on_disabled_hover_text(error);
                } else {
                    ui.selectable_value(choice, action, tr(text));
                }
            }
            ui.button(tr("詳細")).clicked()
        })
        .inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelling_before_dispatch_preserves_source_and_destination() -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        let target = dir.path().join("移動先");
        let source = dir.path().join("資料");
        std::fs::create_dir(&target)?;
        std::fs::write(&source, b"original")?;
        let progress = Arc::new(fast_explorer::shell::TransferProgress::default());
        let plan = Plan::prepare(
            vec![source.clone()],
            target.clone(),
            true,
            Source::Explicit,
            progress.clone(),
        );
        progress.cancel();
        let Message::DropDone(outcome) = plan.start(true) else {
            panic!("中止した転送は確認画面を開かない");
        };
        assert!(outcome.result.is_err());
        assert!(outcome.history.is_empty());
        assert_eq!(std::fs::read(source)?, b"original");
        assert_eq!(std::fs::read_dir(target)?.count(), 0);
        Ok(())
    }

    #[test]
    fn conflict_review_keeps_names_and_localizes_counts_at_minimum_size() -> std::io::Result<()> {
        use crate::language::{Language, current};
        let dir = tempfile::tempdir()?;
        let folder = dir.path().join("先");
        let name = "資料{0}.txt";
        let source = dir.path().join(name);
        std::fs::create_dir(&folder)?;
        std::fs::write(&source, b"source")?;
        std::fs::write(folder.join(name), b"dest")?;
        let plan = Plan::new(vec![source.clone()], folder, false, None);
        let conflict = &plan.conflicts[0];
        // ワーカーを起動せず、ファイルシステムの時刻精度によらない比較結果を渡す。
        let Details(mut a, b, proof) = conflict.read(&source).unwrap();
        a.modified = b.modified + 1;
        conflict.details.set(Ok(Details(a, b, proof))).unwrap();
        let mut review = Review {
            inspecting: None,
            expanded: None,
            extended: false,
            retry: false,
            plan: Arc::new(plan),
            acknowledged: false,
            choices: vec![Choice::Pending],
            pending: 1,
            cancel: Arc::default(),
        };
        let previous = current();
        let ctx = egui::Context::default();
        crate::view::install_fonts(&ctx);
        for language in Language::all() {
            language.activate();
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(770., 440.));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut draw = |ui: &mut Ui| review.show(ui, &mut Vec::new(), &mut Default::default());
            ctx.run_ui(input.clone(), &mut draw).textures_delta.clear();
            let mut frame = ctx.run_ui(input, draw);
            frame.textures_delta.clear();
            let from = format!("{}　6 {}", tr("元"), tr("バイト"));
            for expected in [
                fill("同じ名前のファイルが {0} 件あります", 1),
                fill("未選択 {0} 件", 1),
                tr("選択を解除").to_owned(),
                tr("キャンセル").to_owned(),
                name.to_owned(),
                from.clone(),
                format!("{}　4 {}", tr("先"), tr("バイト")),
            ] {
                assert!(
                    frame.shapes.iter().any(|shape| {
                        matches!(&shape.shape, egui::Shape::Text(t)
                        if t.galley.text().starts_with(&expected)
                            && (expected != from || t.galley.text().ends_with(tr("新しい")))
                            && screen.contains(t.pos)
                            && t.pos.x + t.galley.size().x <= screen.right())
                    }),
                    "{} {expected}",
                    language.code()
                );
            }
        }
        previous.activate();
        Ok(())
    }

    #[test]
    fn shell_reports_created_names_including_automatic_renames() -> std::io::Result<()> {
        let temp = tempfile::tempdir()?;
        let first = temp.path().join("資料.txt");
        let second = temp.path().join("🗂️.txt");
        let destination = temp.path().join("コピー先");
        std::fs::create_dir(&destination)?;
        std::fs::write(&first, b"one")?;
        std::fs::write(&second, b"two")?;
        let plan = Plan::new(
            vec![first.clone(), second],
            destination.clone(),
            false,
            None,
        );
        let Message::DropDone(done) = plan.start(false) else {
            panic!("衝突なし")
        };
        assert!(done.result.is_ok(), "{:?}", done.result);
        assert_eq!(done.created.len(), 2);
        assert_eq!(done.history.len(), 2);
        assert!(!done.history.iter().any(crate::journal::Step::moves_tags));
        assert!(done.created.contains(std::ffi::OsStr::new("資料.txt")));

        let plan = Plan::new(vec![first.clone()], destination.clone(), false, None);
        let conflict = &plan.conflicts[0];
        conflict.details.set(conflict.read(&first)).unwrap();
        let Message::DropDone(done) = plan.execute(&[Choice::Both]) else {
            panic!("両方保持")
        };
        assert!(done.result.is_ok(), "{:?}", done.result);
        assert_eq!(done.created.len(), 1);
        let created = done.created.iter().next().unwrap();
        assert_ne!(created, "資料.txt");
        assert_eq!(std::fs::read(destination.join(created))?, b"one");
        let undo = crate::journal::replay(&done.history, false);
        assert_eq!(undo.done.len(), 1, "{}", undo.note());
        assert!(!destination.join(created).try_exists()?);
        assert_eq!(std::fs::read(destination.join("資料.txt"))?, b"one");
        let redo = crate::journal::replay(&undo.done, true);
        assert_eq!(redo.done.len(), 1, "{}", redo.note());
        assert_eq!(std::fs::read(destination.join(created))?, b"one");
        let Message::DropDone(skipped) = plan.execute(&[Choice::Skip]) else {
            panic!("スキップ")
        };
        assert!(skipped.created.is_empty());
        Ok(())
    }

    #[test]
    fn undo_and_redo_keep_both_leave_existing_file_untouched() -> std::io::Result<()> {
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("記録.txt");
        let folder = temp.path().join("移動先");
        let original = folder.join("記録.txt");
        std::fs::create_dir(&folder)?;
        std::fs::write(&source, b"moved")?;
        std::fs::write(&original, b"existing")?;
        let plan = Plan::new(vec![source.clone()], folder.clone(), true, None);
        let conflict = &plan.conflicts[0];
        conflict.details.set(conflict.read(&source)).unwrap();
        let Message::DropDone(outcome) = plan.execute(&[Choice::Both]) else {
            panic!()
        };
        assert!(outcome.result.is_ok(), "{:?}", outcome.result);
        assert_eq!(outcome.history.len(), 1);
        let numbered = folder.join(outcome.created.iter().next().unwrap());
        assert_ne!(original, numbered);
        assert_eq!(std::fs::read(&numbered)?, b"moved");
        let undo = crate::journal::replay(&outcome.history, false);
        assert_eq!(undo.done.len(), 1, "{}", undo.note());
        assert!(undo.affected[temp.path()].contains(source.file_name().unwrap()));
        assert_eq!(std::fs::read(&source)?, b"moved");
        assert_eq!(std::fs::read(&original)?, b"existing");
        let redo = crate::journal::replay(&undo.done, true);
        assert_eq!(redo.done.len(), 1, "{}", redo.note());
        assert_eq!(std::fs::read(numbered)?, b"moved");
        assert_eq!(std::fs::read(original)?, b"existing");
        Ok(())
    }

    #[test]
    fn merging_copies_only_selected_files_and_preserves_the_folder_structure() -> std::io::Result<()>
    {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("コピー先");
        let source = temp.path().join("資料");
        let input = source.join("月別");
        let output = root.join("資料/月別");
        std::fs::create_dir_all(input.join("新規"))?;
        std::fs::create_dir_all(&output)?;
        std::fs::write(input.join("競合.txt"), b"new")?;
        std::fs::write(input.join("新規/表.txt"), b"nested")?;
        std::fs::write(output.join("競合.txt"), b"old")?;
        let plan = Plan::new(vec![source.clone()], root.clone(), false, None);
        assert_eq!(plan.conflicts.len(), 1);
        assert_eq!(plan.conflicts[0].target, output.join("競合.txt"));
        let Message::DropDone(done) = plan.execute(&[Choice::Skip]) else {
            panic!()
        };
        assert!(done.result.is_ok(), "{:?}", done.result);
        assert_eq!(done.skipped, 1);
        assert_eq!(
            done.created.as_ref(),
            &std::collections::HashSet::from(["資料".into()])
        );
        assert_eq!(std::fs::read(output.join("競合.txt"))?, b"old");
        assert_eq!(std::fs::read(output.join("新規/表.txt"))?, b"nested");
        assert_eq!(std::fs::read(input.join("競合.txt"))?, b"new");
        let undo = crate::journal::replay(&done.history, false);
        assert_eq!(undo.done.len(), 1, "{}", undo.note());
        assert!(!output.join("新規").try_exists()?);
        assert_eq!(std::fs::read(output.join("競合.txt"))?, b"old");
        let redo = crate::journal::replay(&undo.done, true);
        assert_eq!(redo.done.len(), 1, "{}", redo.note());
        assert_eq!(std::fs::read(output.join("新規/表.txt"))?, b"nested");
        let moving = Plan::new(vec![source.clone()], root.clone(), true, None);
        // 直前にコピーした「新規/表.txt」も次の移動では競合する。
        assert_eq!(moving.conflicts.len(), 2);
        assert!(
            moving
                .conflicts
                .iter()
                .any(|c| c.target == output.join("新規/表.txt"))
        );
        let plan = Plan::new(vec![source], root, false, None);
        std::fs::create_dir(output.join("別の作業"))?;
        assert!(
            plan.batches(&vec![Choice::Skip; plan.conflicts.len()])
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn nested_move_keeps_skipped_source_and_numbers_collisions() -> std::io::Result<()> {
        use std::fs;
        // 子の移動と親2階層の削除をすべてUndoできることが前提。
        // 継承のみの親を使う journal::merged と同じ場所で試験する。
        let temp = tempfile::tempdir_in(std::env::current_dir()?.join("target"))?;
        let root = temp.path().join("先");
        let source = temp.path().join("資料");
        let from = source.join("月別");
        let target = root.join("資料/月別");
        fs::create_dir_all(&from)?;
        fs::create_dir_all(&target)?;
        fs::write(from.join("同名.txt"), b"new")?;
        fs::write(from.join("追加.txt"), b"extra")?;
        fs::write(target.join("同名.txt"), b"old")?;
        let plan = Plan::new(vec![source.clone()], root.clone(), true, None);
        assert_eq!(plan.conflicts.len(), 1);
        let Message::DropDone(done) = plan.execute(&[Choice::Skip]) else {
            panic!()
        };
        assert!(done.result.is_ok(), "{:?}", done.result);
        assert_eq!(done.sources, [temp.path().to_owned()]);
        assert_eq!(done.skipped, 1);
        assert_eq!(fs::read(from.join("同名.txt"))?, b"new");
        assert_eq!(fs::read(target.join("同名.txt"))?, b"old");
        assert_eq!(fs::read(target.join("追加.txt"))?, b"extra");
        assert!(!from.join("追加.txt").exists());
        assert!(done.created.contains(std::ffi::OsStr::new("資料")));
        assert_eq!(done.history.len(), 1);
        let undo = crate::journal::replay(&done.history, false);
        assert_eq!(undo.done.len(), 1, "{}", undo.note());
        assert_eq!(fs::read(from.join("追加.txt"))?, b"extra");
        assert_eq!(fs::read(target.join("同名.txt"))?, b"old");
        assert_eq!(fs::read(from.join("同名.txt"))?, b"new");
        let redo = crate::journal::replay(&undo.done, true);
        assert_eq!(redo.done.len(), 1, "{}", redo.note());
        assert_eq!(fs::read(target.join("追加.txt"))?, b"extra");
        let plan = Plan::new(vec![source.clone()], root.clone(), true, None);
        let conflict = &plan.conflicts[0];
        conflict
            .details
            .set(conflict.read(&from.join("同名.txt")))
            .unwrap();
        let Message::DropDone(done) = plan.execute(&[Choice::Both]) else {
            panic!()
        };
        assert!(done.result.is_ok(), "{:?}", done.result);
        // 「同名.txt」の移動と、整理した「月別」「資料」の2階層。
        assert_eq!(done.history.len(), 3);
        let numbered = done
            .history
            .iter()
            .find(|step| step.moves_tags() && step.from == from.join("同名.txt"))
            .unwrap();
        assert_eq!(numbered.to.parent(), Some(target.as_path()));
        assert_eq!(fs::read(&numbered.to)?, b"new");
        assert_eq!(fs::read(target.join("同名.txt"))?, b"old");
        assert!(!source.exists());
        // 同名の親が先に作られたら、その中には1件も戻さない。
        fs::create_dir(&source)?;
        fs::write(source.join("保持"), b"keep")?;
        let conflict = crate::journal::replay(&done.history, false);
        assert!(conflict.done.is_empty());
        assert_eq!(fs::read(source.join("保持"))?, b"keep");
        assert!(!from.try_exists()?);
        fs::rename(&source, temp.path().join("別の場所"))?;
        let mut steps = done.history.clone();
        for redo in [false, true, false, true] {
            let report = crate::journal::replay(&steps, redo);
            assert_eq!(report.done.len(), 3, "{}", report.note());
            assert_eq!(source.exists(), !redo);
            if redo {
                assert_eq!(fs::read(&numbered.to)?, b"new");
            } else {
                assert_eq!(fs::read(from.join("同名.txt"))?, b"new");
                assert!(!numbered.to.try_exists()?);
            }
            assert_eq!(fs::read(target.join("同名.txt"))?, b"old");
            assert_eq!(fs::read(target.join("追加.txt"))?, b"extra");
            steps = report.done;
        }
        Ok(())
    }

    #[test]
    fn merge_cleanup_never_removes_replaced_or_nonempty_directories() -> std::io::Result<()> {
        use crate::journal::inspect_merge_folder;
        use std::fs;
        let dir = tempfile::tempdir()?;
        let folder = dir.path().join("元");
        fs::create_dir(&folder)?;
        let expected = Version::read(&folder)?;
        fs::write(folder.join("追加.txt"), b"more")?;
        assert!(inspect_merge_folder(&folder, expected, true).is_err());
        assert_eq!(fs::read(folder.join("追加.txt"))?, b"more");
        fs::rename(&folder, dir.path().join("退避"))?;
        fs::create_dir(&folder)?;
        assert!(inspect_merge_folder(&folder, expected, true).is_err());
        assert!(folder.is_dir());
        let stream = dir.path().join("元:補足");
        fs::write(&stream, b"keep")?;
        let expected = Version::read(&folder)?;
        assert!(inspect_merge_folder(&folder, expected, false).is_err());
        assert!(inspect_merge_folder(&folder, expected, true).is_err());
        assert_eq!(fs::read(&stream)?, b"keep");
        Ok(())
    }

    #[test]
    fn cannot_replace_changed_file_and_skip_does_not_wait() -> std::io::Result<()> {
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("資料📕.txt");
        let folder = temp.path().join("受取先");
        std::fs::create_dir(&folder)?;
        let target = folder.join(source.file_name().unwrap());
        std::fs::write(&source, b"new")?;
        std::fs::write(&target, b"old")?;
        let plan = Plan::new(vec![source.clone()], folder, false, None);
        use Choice::*;
        assert!(!plan.ready(&[Pending]));
        assert!(!plan.ready(&[Replace]));
        assert!(plan.ready(&[Skip]));
        let skipped = plan.batches(&[Skip]).unwrap();
        assert!(
            skipped.normal.is_empty() && skipped.both.is_empty() && skipped.replacements.is_empty()
        );
        let conflict = &plan.conflicts[0];
        conflict.details.set(conflict.read(&source)).unwrap();
        let both = plan.batches(&[Both]).unwrap();
        assert!(both.normal.is_empty() && both.replacements.is_empty());
        assert_eq!(both.both, vec![source.clone()]);
        {
            let replace = plan.batches(&[Replace]).unwrap();
            assert!(replace.normal.is_empty() && replace.both.is_empty());
            assert_eq!(replace.replacements.len(), 1);
            assert_eq!(replace.replacements[0].from, source);
        }
        std::fs::write(&target, b"another version")?;
        assert!(plan.batches(&[Replace]).is_err());
        assert_eq!(std::fs::read(&target)?, b"another version");
        Ok(())
    }
}
