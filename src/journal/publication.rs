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

impl Backup {
    fn restore(self, target: &Path) -> io::Result<()> {
        // 退避中に同じ名前で保存されたファイルは置き換えない。
        rename_handle(&self.verified.original, target).map_err(|e| {
            io::Error::other(format!(
                "元の内容を {} に保管しました。復元エラー: {e}",
                self.path.display()
            ))
        })
    }

    pub(crate) fn discard(self) -> io::Result<()> {
        let original = &self.verified.original;
        self.verified
            .version
            .check_entry(original)
            .and_then(|()| dispose(original))
            .map_err(|e| {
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
        if let Err(restore) = backup.restore(target) {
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
    fn rollback(self) -> io::Result<()> {
        // 新規フォルダーは子から片付ける。別のアプリが追加した項目やストリームが
        // 残っていれば削除しない。パスを使った再試行や再帰削除もしない。
        if let Some(version) = self.directory {
            drop(self.output);
            return inspect_merge_folder(&self.target, version, true)
                .map_err(|e| io::Error::other(format!("{}。{e}", self.target.display())));
        }
        let removed = dispose(&self.output);
        drop(self.output);
        if let Some(backup) = self.backup {
            // 削除できなかった場合も元ファイルの退避先を知らせる。
            backup.restore(&self.target)?;
        }
        removed.map_err(|e| io::Error::other(format!("{}。{e}", self.target.display())))
    }
}

#[derive(Default)]
pub(crate) struct Batch(Vec<Change>);

impl Batch {
    pub(crate) fn run(apply: impl FnOnce(&mut Self) -> io::Result<()>) -> io::Result<()> {
        let mut batch = Self::default();
        let result = apply(&mut batch);
        // 一つ戻せなくても残りの復元を続ける。反映成功後の退避ファイルの
        // 片付けに失敗したときは、確定済みのファイルを巻き戻さない。
        let mut warnings = Vec::new();
        for change in batch.0.into_iter().rev() {
            let cleanup = if result.is_err() {
                change.rollback()
            } else {
                change.backup.map_or(Ok(()), Backup::discard)
            };
            if let Err(error) = cleanup {
                warnings.push(error.to_string());
            }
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
        self.0.push(Change {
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
            Some(replace_confirmed(&target, previous, publish)?)
        } else {
            publish()?;
            None
        };
        self.0.push(Change {
            target,
            output,
            directory: None,
            backup,
        });
        Ok(())
    }
}
