//! 展開先へ移動できた名前だけを一覧へ返す。作業用フォルダーの名前は返さない。
use super::*;
use crate::{
    app::ItemChange,
    language::{fill, tr},
    transfer::IssueReport,
};
use std::{
    collections::HashSet,
    sync::{Arc, OnceLock},
};

#[derive(Default)]
pub(super) struct Published {
    selection: OnceLock<Selection>,
    report: OnceLock<Arc<IssueReport>>,
}

enum Selection {
    NewFolders(Arc<HashSet<OsString>>),
    MergedOnly,
}

// 詳細表示は先頭128件まで。大量展開時もUIスレッドでは一覧を複製しない。
#[derive(Default)]
pub(super) struct Batch {
    names: HashSet<OsString>,
    examples: Vec<(String, String)>,
    count: usize,
    renamed: bool,
}

impl Batch {
    pub(super) fn record(&mut self, folder: &Path, name: OsString, numbered: bool, select: bool) {
        self.count += 1;
        self.renamed |= numbered;
        let example = || {
            (
                folder.join(&name).display().to_string(),
                tr(if numbered {
                    "連番で保存"
                } else {
                    "展開済み"
                })
                .to_owned(),
            )
        };
        if self.examples.len() < 128 {
            self.examples.push(example());
        } else if numbered
            && let Some(row) = self
                .examples
                .iter_mut()
                .rev()
                .find(|r| r.1 == tr("展開済み"))
        {
            *row = example();
        }
        if select {
            self.names.insert(name);
        }
    }

    pub(super) fn finish(self, job: &Job, failed: bool) {
        if (failed || self.renamed) && self.count > 0 {
            let skipped = self.count - self.examples.len();
            let _ = job
                .output
                .report
                .set(IssueReport::extracted(self.examples, skipped));
        }
        if !failed && !self.names.is_empty() {
            let _ = job
                .output
                .selection
                .set(Selection::NewFolders(Arc::new(self.names)));
        }
    }
}

impl Job {
    pub(super) fn report_remaining(&self, remaining: crate::journal::publication::Remaining) {
        let rows = remaining
            .examples
            .into_iter()
            .map(|(target, backup)| {
                let detail = match backup {
                    Some(path) => fill("元の内容の退避先　{0}", path.display()),
                    None => tr("展開の取り消し後も項目が残っています。").to_owned(),
                };
                (target.display().to_string(), detail)
            })
            .collect();
        let _ = self
            .output
            .report
            .set(IssueReport::extracted(rows, remaining.omitted));
    }

    pub(super) fn merged_only(&self) {
        let _ = self.output.selection.set(Selection::MergedOnly);
    }

    pub(crate) fn published_change(&self, first: OsString) -> Option<ItemChange> {
        match self.output.selection.get() {
            Some(Selection::NewFolders(names)) => Some(ItemChange::Transferred(names.clone())),
            // 既存フォルダー配下だけが変化したときは、通常の再読込で元の選択を維持する。
            Some(Selection::MergedOnly) => None,
            // 圧縮した書庫や、直下に展開した単独ファイル。
            None => Some(ItemChange::Published(first)),
        }
    }

    pub(crate) fn output_report(&self) -> Option<Arc<IssueReport>> {
        self.output.report.get().cloned()
    }
}

pub(super) fn unpack_error(
    source: &Path,
    index: usize,
    total: usize,
    error: io::Error,
) -> io::Error {
    if error.kind() == io::ErrorKind::Interrupted {
        return error;
    }
    let name = source
        .file_name()
        .unwrap_or(source.as_os_str())
        .to_string_lossy();
    let reason = error.to_string();
    io::Error::new(
        error.kind(),
        format!(
            "{name} ({} / {total})　{}　{}",
            index + 1,
            tr(&reason),
            fill("出力前に中止しました。未出力 {0} 件", total)
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failure_before_publication_identifies_the_archive_in_every_language() {
        for language in crate::language::Language::all() {
            language.with_active(|| {
                let e = unpack_error(
                    Path::new("壊れた😀.7z"),
                    1,
                    3,
                    io::Error::other("test error"),
                );
                let reason = e.to_string();
                assert!(reason.contains("壊れた😀.7z (2 / 3)") && reason.contains("test error"));
                assert!(reason.ends_with(&fill("出力前に中止しました。未出力 {0} 件", 3)));
            })
        }
    }
    #[test]
    fn incomplete_publication_lists_only_confirmed_outputs_without_reselecting() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let staged = dir.path().join("作業");
        fs::write(&staged, b"first")?;
        let job = Job::new(Mode::Extract);
        let result = job.publish_new(
            vec![
                (0, staged, "先頭".into(), String::new()),
                (1, dir.path().join("存在しない"), "次".into(), String::new()),
            ],
            dir.path(),
            extraction::Collision::Number,
        );
        assert!(result.is_err() && job.output.selection.get().is_none());
        assert!(job.output_report().is_some());
        assert_eq!(fs::read(dir.path().join("先頭"))?, b"first");
        assert!(!dir.path().join("次").exists());
        Ok(())
    }
}
