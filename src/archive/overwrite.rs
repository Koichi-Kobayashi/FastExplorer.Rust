//! 一時展開した出力のうち、既存フォルダーと重なる部分だけを調べる。
//! 確認待ちの間は元ファイルをロックせず、反映前に全件の識別子と更新日時を再検査する。
use super::*;
use crate::{
    interop::file::upper,
    journal::{self, Version},
    language::{fill, tr},
};
use eframe::egui;
use fast_explorer::shell::move_without_replace;
use std::{collections::HashSet, sync::mpsc};
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_READONLY};

#[derive(Clone, Copy)]
pub(super) enum Answer {
    Replace,
    Number,
    Cancel,
}

pub(super) struct Question {
    pub lines: Vec<String>,
    pub sender: mpsc::Sender<Answer>,
}

impl Question {
    pub fn show(&self, ui: &mut egui::Ui) -> bool {
        ui.strong(tr("ファイルの上書き確認"));
        ui.label(fill(
            "同じ名前のファイルが {0} 件あります。上書きしますか？",
            self.lines.len(),
        ));
        ui.weak(tr("書庫名 → 上書き先"));
        let row = ui.text_style_height(&egui::TextStyle::Body);
        egui::ScrollArea::vertical()
            .max_height(180.)
            .auto_shrink([false, true])
            .show_rows(ui, row, self.lines.len(), |ui, range| {
                for i in range {
                    let text = &self.lines[i];
                    ui.add(egui::Label::new(text.as_str()).truncate())
                        .on_hover_text(text);
                }
            });
        ui.separator();
        // Enter の押しっぱなしや Esc と同じフレームのクリックでは上書きしない。
        let mut answer = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("キャンセル")).clicked() {
                answer = Some(Answer::Cancel);
            }
            if ui.button(tr("連番を付ける")).clicked() {
                answer = Some(Answer::Number);
            }
            if ui.button(tr("上書きする")).clicked() {
                answer = Some(Answer::Replace);
            }
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            answer = Some(Answer::Cancel);
        }
        if let Some(answer) = answer {
            let _ = self.sender.send(answer);
            return true;
        }
        false
    }
}

struct Item {
    staged: PathBuf,
    target: PathBuf,
    replacement: Option<Replacement>,
}

struct Replacement {
    previous: Version,
    incoming: Version,
}

#[derive(Default)]
struct Plan {
    folders: Vec<(PathBuf, Version)>,
    items: Vec<Item>,
    conflicts: Vec<String>,
}

fn current(path: &Path) -> io::Result<Option<Version>> {
    match Version::read(path) {
        Ok(version) => Ok(Some(version)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) if e.kind() == io::ErrorKind::Other => Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!("{} は置換できません。{e}", path.display()),
        )),
        Err(e) => Err(io::Error::new(
            e.kind(),
            format!("{} を確認できません。{e}", path.display()),
        )),
    }
}

// 最初の衝突で一度だけ作成する。短いファイル名などの別名でも同じ書庫を保護する。
struct Inputs {
    paths: HashSet<String>,
    versions: HashSet<Version>,
}

impl Inputs {
    fn new(sources: &[PathBuf]) -> Self {
        Self {
            paths: sources
                .iter()
                .map(|p| upper(&p.to_string_lossy()))
                .collect(),
            versions: sources
                .iter()
                .filter_map(|p| Version::read(p).ok())
                .collect(),
        }
    }

    fn contains(&self, path: &Path, key: &str, version: Version) -> bool {
        if self.paths.contains(key) || self.versions.contains(&version) {
            return true;
        }
        // 分割書庫の .002 以降も展開先として使わない。
        if path
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|s| s.len() >= 3 && s.bytes().all(|b| b.is_ascii_digit()))
        {
            let first = path.with_extension("001");
            return self.paths.contains(&upper(&first.to_string_lossy()))
                || Version::read(&first).is_ok_and(|v| self.versions.contains(&v));
        }
        false
    }
}

impl Plan {
    fn prepare(
        job: &Job,
        outputs: &[extraction::Output],
        dest: &Path,
        sources: &[PathBuf],
    ) -> io::Result<Self> {
        let mut plan = Self::default();
        for ancestor in dest.ancestors().collect::<Vec<_>>().into_iter().rev() {
            let version = Version::read(ancestor).map_err(|e| {
                io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!("{} の上書き保護ができません。{e}", ancestor.display()),
                )
            })?;
            plan.folders.push((ancestor.to_owned(), version));
        }
        let mut inputs = None;
        let mut seen = HashSet::new();
        let mut stack = Vec::new();
        for (origin, from, stem, ext) in outputs.iter().rev() {
            let mut name = stem.clone();
            name.push(ext);
            validate_name(
                name.to_str()
                    .ok_or_else(|| io::Error::other("出力名を変換できません"))?,
            )?;
            stack.push((*origin, from.clone(), dest.join(name)));
        }
        while let Some((origin, staged, target)) = stack.pop() {
            job.check()?;
            let previous = current(&target)?;
            let key = upper(&target.to_string_lossy());
            let replacement = if let Some(v) = previous {
                let folder = v.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
                let source = fs::symlink_metadata(&staged)?;
                if source.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                    return Err(io::Error::other("一時出力がリンクに変更されました"));
                }
                if folder != source.is_dir() {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        format!(
                            "ファイルとフォルダーの名前が重なります。{}",
                            target.display()
                        ),
                    ));
                }
                if folder {
                    plan.folders.push((target.clone(), v));
                    for entry in fs::read_dir(staged)? {
                        job.check()?;
                        let entry = entry?;
                        stack.push((origin, entry.path(), target.join(entry.file_name())));
                    }
                    continue;
                }
                if v.attrs & FILE_ATTRIBUTE_READONLY.0 != 0
                    || inputs
                        .get_or_insert_with(|| Inputs::new(sources))
                        .contains(&target, &key, v)
                {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        format!(
                            "読み取り専用ファイルと展開元の書庫は上書きできません。{}",
                            target.display()
                        ),
                    ));
                }
                let archive = sources[origin]
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy();
                let name = target.file_name().unwrap_or_default().to_string_lossy();
                let parent = target.parent().unwrap_or(dest);
                plan.conflicts
                    .push(format!("{archive} → {name}  ({})", parent.display()));
                Some(Replacement {
                    previous: v,
                    incoming: Version::read(&staged)?,
                })
            } else {
                None
            };
            // 書庫同士の同名出力を順番に上書きすると、最初の書庫の内容が失われる。
            if !seen.insert(key) {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!(
                        "書庫間で展開先が重複しています。「連番を付ける」を選んでください。{}",
                        target.display()
                    ),
                ));
            }
            plan.items.push(Item {
                staged,
                target,
                replacement,
            });
        }
        Ok(plan)
    }

    fn verify(&self, job: &Job) -> io::Result<Vec<File>> {
        // 最初のファイルを動かす前に、全親フォルダーを上から順に保護する。
        let mut guards = Vec::new();
        for (path, expected) in &self.folders {
            job.check()?;
            guards.push(journal::guard_directory(path, *expected)?);
        }
        for item in &self.items {
            job.check()?;
            if current(&item.target)? != item.replacement.as_ref().map(|r| r.previous) {
                return Err(io::Error::other(format!(
                    "確認中に展開先が変更されました。{}",
                    item.target.display()
                )));
            }
            if let Some(r) = &item.replacement
                && Version::read(&item.staged)? != r.incoming
            {
                return Err(io::Error::other("確認中に一時ファイルが変更されました"));
            }
        }
        Ok(guards)
    }

    fn publish(self, job: &Job) -> io::Result<()> {
        job.check()?;
        job.finishing.store(true, Relaxed);
        for (n, item) in self.items.into_iter().enumerate() {
            // 常に置換禁止の移動を使う。確認後に新たに作成されたファイルは残す。
            let result = match item.replacement {
                Some(r) => {
                    journal::publish_replacement(&item.staged, r.incoming, &item.target, r.previous)
                }
                None => move_without_replace(&item.staged, &item.target).map_err(io::Error::other),
            };
            result.map_err(|e| {
                io::Error::other(format!(
                    "{n}件反映後に展開を中止しました。{}。{e}",
                    item.target.display()
                ))
            })?;
        }
        Ok(())
    }
}

impl Job {
    pub(super) fn publish_confirmed(
        &self,
        outputs: Vec<extraction::Output>,
        dest: &Path,
        sources: &[PathBuf],
    ) -> io::Result<OsString> {
        use extraction::Collision;
        let Some((_, _, stem, ext)) = outputs.first() else {
            return Err(io::Error::other("展開する項目がありません"));
        };
        let mut first = stem.clone();
        first.push(ext);
        let mut plan = match Plan::prepare(self, &outputs, dest, sources) {
            // 直接展開で置換できない場合のみ、従来の上書きしない保存へ戻す。
            // 明示した設定、確認後の変更、反映開始後の失敗では再試行しない。
            Err(e)
                if self.extraction.collision.is_none()
                    && matches!(
                        e.kind(),
                        io::ErrorKind::AlreadyExists | io::ErrorKind::Unsupported
                    ) =>
            {
                return self.publish_new(outputs, dest, Collision::Number);
            }
            result => result?,
        };
        let answer = if plan.conflicts.is_empty() {
            Answer::Replace
        } else {
            self.ask_overwrite(std::mem::take(&mut plan.conflicts))?
        };
        if matches!(answer, Answer::Cancel) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "上書きをキャンセルしました",
            ));
        }
        let _guards = plan.verify(self)?;
        if matches!(answer, Answer::Number) {
            return self.publish_new(outputs, dest, Collision::Number);
        }
        plan.publish(self)?;
        Ok(first)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_staged_file_is_rejected_before_any_publication() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let target = dir.path().join("既存");
        let staged = dir.path().join("一時");
        fs::write(&target, "original")?;
        fs::write(&staged, "extracted")?;
        let job = Job::new(Mode::Here);
        let outputs = [(0, staged.clone(), "既存".into(), String::new())];
        let sources = [dir.path().join("test.zip")];
        let plan = Plan::prepare(&job, &outputs, dir.path(), &sources)?;
        fs::write(&staged, "modified by another app")?;
        assert!(plan.verify(&job).is_err());
        assert!(plan.publish(&job).is_err());
        assert_eq!(fs::read_to_string(target)?, "original");
        Ok(())
    }

    #[test]
    fn a_failed_publication_restores_the_original_without_leaving_a_backup() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("資料.txt");
        fs::write(&path, "original").unwrap();
        journal::replace_confirmed(&path, Version::read(&path).unwrap(), || {
            assert!(!path.exists());
            Err(io::Error::other("反映失敗"))
        })
        .unwrap_err();
        assert_eq!(fs::read_to_string(path).unwrap(), "original");
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_racing_save_blocks_restoration_and_the_error_names_the_preserved_backup() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("資料.txt");
        fs::write(&path, "original").unwrap();
        let err = journal::replace_confirmed(&path, Version::read(&path).unwrap(), || {
            fs::write(&path, "concurrent save")?;
            Err(io::Error::other("反映失敗"))
        })
        .unwrap_err();
        assert_eq!(fs::read_to_string(&path).unwrap(), "concurrent save");
        let backup = fs::read_dir(temp.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p != &path)
            .unwrap();
        assert!(err.to_string().contains(backup.to_str().unwrap()));
        assert_eq!(fs::read_to_string(backup).unwrap(), "original");
    }

    #[test]
    fn source_archive_and_later_volumes_are_never_overwrite_targets() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("資料.7z.001");
        fs::write(&path, "one").unwrap();
        let inputs = Inputs::new(std::slice::from_ref(&path));
        for (name, protected) in [("資料.7Z.002", true), ("別.7z.002", false)] {
            let other = temp.path().join(name);
            fs::write(&other, "another file").unwrap();
            let key = upper(&other.to_string_lossy());
            assert_eq!(
                inputs.contains(&other, &key, Version::read(&other).unwrap()),
                protected
            );
            assert!(inputs.contains(&other, &key, Version::read(&path).unwrap()));
        }
    }
}
