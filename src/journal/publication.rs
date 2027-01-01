//! 書庫展開と同名ファイルの置換で、反映が終わるまで元ファイルを保管する。
//! 通常の「元に戻す」の履歴には追加しない。削除や名前変更には照合済みのハンドルを使う。
use super::*;
use copies::streams;
pub(crate) mod transfer;

// 同じファイルを同じ長さで編集し、更新日時を元に戻した場合も検出する。
// 確認画面を出す前に読み、利用者の回答を待つ間はハンドルを持たない。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TargetVersion {
    pub(crate) entry: Version,
    content: [u8; 32],
    streams: streams::Streams,
}

impl TargetVersion {
    fn read(
        path: &Path,
        file: &mut File,
        entry: Version,
        locks: &mut Vec<File>,
        check: &impl Fn() -> io::Result<()>,
    ) -> io::Result<Self> {
        if entry.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0 || Version::inspect(file)? != entry {
            return Err(changed());
        }
        let content = copies::digest_checked(file, entry, check)?;
        let streams = streams::capture_with(path, file, locks, |stream, version| {
            copies::digest_checked(stream, version, check)
        })?;
        let saved = Self {
            entry,
            content,
            streams,
        };
        saved.check_entry(file)?;
        Ok(saved)
    }

    fn check_entry(&self, file: &File) -> io::Result<()> {
        let names = streams::names(file)?;
        if Version::inspect(file)? != self.entry
            || names.len() != self.streams.len()
            || names.iter().any(|name| !self.streams.contains_key(name))
        {
            return Err(changed());
        }
        Ok(())
    }

    pub(crate) fn capture(
        path: &Path,
        entry: Version,
        check: impl Fn() -> io::Result<()>,
    ) -> io::Result<Self> {
        Self::read(
            path,
            &mut copies::open(path, false)?,
            entry,
            &mut Vec::new(),
            &check,
        )
    }

    pub(crate) fn lock(
        self,
        path: &Path,
        check: impl Fn() -> io::Result<()>,
    ) -> io::Result<VerifiedTarget> {
        self.hold(path, true, check)
    }

    fn hold(
        self,
        path: &Path,
        rename: bool,
        check: impl Fn() -> io::Result<()>,
    ) -> io::Result<VerifiedTarget> {
        let mut original = copies::open(path, rename)?;
        let mut locks = Vec::new();
        if Self::read(path, &mut original, self.entry, &mut locks, &check)? != self {
            return Err(changed());
        }
        Ok(VerifiedTarget {
            original,
            version: self,
            _streams: locks,
        })
    }
}

// 最終照合に使ったハンドルをそのまま退避・復元に使う。
#[derive(Debug)]
pub(crate) struct VerifiedTarget {
    original: File,
    version: TargetVersion,
    _streams: Vec<File>,
}

#[derive(Debug)]
pub(crate) struct Backup {
    path: PathBuf,
    verified: VerifiedTarget,
}

// エラーメッセージからパスを切り出さず、復旧に必要な名前だけを残す。
// ファイルの保護・破棄・復元は従来どおり照合済みのハンドルで行う。
#[derive(Default)]
pub(crate) struct Remaining {
    pub(crate) examples: Vec<(PathBuf, Option<PathBuf>)>,
    pub(crate) omitted: usize,
}

impl Remaining {
    fn record(&mut self, target: &Path, backup: Option<&Path>) {
        if self.examples.len() < 128 {
            self.examples
                .push((target.to_owned(), backup.map(Path::to_owned)));
        } else {
            self.omitted += 1;
        }
    }
}

impl Backup {
    fn restore(self, target: &Path, remaining: &mut Remaining) -> io::Result<()> {
        // 退避中に同じ名前で保存されたファイルは置き換えない。
        rename_handle(&self.verified.original, target).map_err(|e| {
            remaining.record(target, Some(&self.path));
            io::Error::other(format!(
                "元の内容を {} に保管しました。復元エラー: {e}",
                self.path.display()
            ))
        })
    }

    pub(crate) fn discard(self) -> io::Result<()> {
        self.discard_with(|_| {})
    }

    fn discard_with(self, failed: impl FnOnce(&Path)) -> io::Result<()> {
        let original = &self.verified.original;
        self.verified
            .version
            .check_entry(original)
            .and_then(|()| dispose(original))
            .map_err(|e| {
                failed(&self.path);
                io::Error::other(format!(
                    "退避ファイル {} が残っています。{e}",
                    self.path.display()
                ))
            })
    }
}

pub(crate) fn replace_confirmed(
    target: &Path,
    verified: VerifiedTarget,
    publish: impl FnOnce() -> io::Result<()>,
) -> io::Result<Backup> {
    replace_reporting(target, verified, publish, &mut Remaining::default())
}

fn replace_reporting(
    target: &Path,
    verified: VerifiedTarget,
    publish: impl FnOnce() -> io::Result<()>,
    remaining: &mut Remaining,
) -> io::Result<Backup> {
    if verified.version.entry.attrs & FILE_ATTRIBUTE_READONLY.0 != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    verified.version.check_entry(&verified.original)?;
    let path = target.with_file_name(format!(
        ".fastexplorer-replaced-{}.tmp",
        crate::interop::file::guid()?
    ));
    rename_handle(&verified.original, &path)?;
    let backup = Backup { path, verified };
    if let Err(error) = publish() {
        if let Err(restore) = backup.restore(target, remaining) {
            return Err(io::Error::other(format!("{error}。{restore}")));
        }
        return Err(error);
    }
    Ok(backup)
}

struct Change {
    target: PathBuf,
    output: File,
    directory: Option<Version>,
    backup: Option<Backup>,
}

impl Change {
    fn rollback(self, remaining: &mut Remaining) -> io::Result<()> {
        // 新規フォルダーは子から片付ける。別のアプリが追加した項目やストリームが
        // 残っていれば削除しない。パスを使った再試行や再帰削除もしない。
        if let Some(version) = self.directory {
            drop(self.output);
            return inspect_merge_folder(&self.target, version, true)
                .inspect_err(|_| remaining.record(&self.target, None))
                .map_err(|e| io::Error::other(format!("{}。{e}", self.target.display())));
        }
        let removed = dispose(&self.output);
        drop(self.output);
        if let Some(backup) = self.backup {
            // 削除できなかった場合も元ファイルの退避先を知らせる。
            backup.restore(&self.target, remaining)?;
        }
        removed
            .inspect_err(|_| remaining.record(&self.target, None))
            .map_err(|e| io::Error::other(format!("{}。{e}", self.target.display())))
    }
}

#[derive(Default)]
pub(crate) struct Batch {
    changes: Vec<Change>,
    remaining: Remaining,
}

impl Batch {
    pub(crate) fn run(apply: impl FnOnce(&mut Self) -> io::Result<()>) -> io::Result<()> {
        Self::run_reporting(apply, |_| {})
    }

    pub(crate) fn run_reporting(
        apply: impl FnOnce(&mut Self) -> io::Result<()>,
        report: impl FnOnce(Remaining),
    ) -> io::Result<()> {
        let mut batch = Self::default();
        let result = apply(&mut batch);
        // 一つ戻せなくても残りの復元を続ける。反映成功後の退避ファイルの
        // 片付けに失敗したときは、確定済みのファイルを巻き戻さない。
        let mut warnings = Vec::new();
        for change in batch.changes.into_iter().rev() {
            let cleanup = if result.is_err() {
                change.rollback(&mut batch.remaining)
            } else {
                change.backup.map_or(Ok(()), |backup| {
                    backup.discard_with(|path| batch.remaining.record(&change.target, Some(path)))
                })
            };
            if let Err(error) = cleanup {
                warnings.push(error.to_string());
            }
        }
        if !batch.remaining.examples.is_empty() {
            report(batch.remaining);
        }
        match result {
            Ok(()) if warnings.is_empty() => Ok(()),
            Ok(()) => Err(io::Error::other(format!(
                "全件反映済みです。{}",
                warnings.join("\n")
            ))),
            Err(e) if warnings.is_empty() => Err(e),
            Err(e) => Err(io::Error::other(format!(
                "{e}。復元できなかった項目があります。{}",
                warnings.join("\n")
            ))),
        }
    }

    pub(crate) fn directory(&mut self, target: PathBuf) -> io::Result<()> {
        // 子の名前を確定する際にWindowsが親への追加権限を要求するため、
        // 作成ハンドルから同一性を再照合した移動防止用のハンドルへ切り替える。
        let created = create_directory(&target)?;
        let version = Version::inspect(&created)?;
        drop(created);
        let output = guard_directory(&target, version).map_err(|e| {
            io::Error::other(format!(
                "新しいフォルダーを保護できません。{}。{e}",
                target.display()
            ))
        })?;
        self.changes.push(Change {
            target,
            output,
            directory: Some(version),
            backup: None,
        });
        Ok(())
    }

    pub(crate) fn file(
        &mut self,
        staged: &Path,
        target: PathBuf,
        expected: Option<(VerifiedTarget, Version)>,
    ) -> io::Result<()> {
        let output = handle(staged, true)?;
        let version = Version::inspect(&output)?;
        if version.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0 {
            return Err(io::Error::other("一時ファイルがフォルダーに変更されました"));
        }
        let publish = || rename_handle(&output, &target);
        let backup = if let Some((previous, incoming)) = expected {
            if version != incoming {
                return Err(io::Error::other("一時ファイルが変更されました"));
            }
            Some(replace_reporting(
                &target,
                previous,
                publish,
                &mut self.remaining,
            )?)
        } else {
            publish()?;
            None
        };
        self.changes.push(Change {
            target,
            output,
            directory: None,
            backup,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_restore_reports_the_original_and_backup_as_separate_paths() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("元。内容📁.txt");
        std::fs::write(&path, "original")?;
        let locked = TargetVersion::capture(&path, Version::read(&path)?, || Ok(()))?
            .lock(&path, || Ok(()))?;
        let mut report = None;
        let error = Batch::run_reporting(
            |batch| {
                replace_reporting(
                    &path,
                    locked,
                    || {
                        std::fs::write(&path, "concurrent")?;
                        Err(io::Error::other("反映中に競合"))
                    },
                    &mut batch.remaining,
                )?;
                Ok(())
            },
            |remaining| report = Some(remaining),
        )
        .unwrap_err();
        let report = report.unwrap();
        assert_eq!(report.examples.len(), 1);
        let (target, backup) = &report.examples[0];
        assert_eq!(target, &path);
        let backup = backup.as_ref().unwrap();
        assert!(error.to_string().contains(backup.to_str().unwrap()));
        assert_eq!(std::fs::read_to_string(backup)?, "original");
        assert_eq!(std::fs::read_to_string(target)?, "concurrent");
        Ok(())
    }

    #[test]
    fn cleanup_detail_limits_paths_and_counts_the_rest() {
        let mut report = Remaining::default();
        for _ in 0..135 {
            report.record(Path::new("name"), None);
        }
        assert_eq!(report.examples.len(), 128);
        assert_eq!(report.omitted, 7);
    }
}
