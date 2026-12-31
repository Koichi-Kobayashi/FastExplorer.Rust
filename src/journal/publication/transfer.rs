//! 比較画面で「置換」を選んだ通常ファイルだけを扱う。
//! 移動元は失敗時に消してはいけないため、展開用の一括ロールバックには登録しない。
use super::*;
use fast_explorer::shell;

// Shell の通知では、8.3 形式の親が長い表記に展開される場合がある。
// 表記が違うときは作業フォルダーの実体を照合し、必ずロック中の親から開き直す。
fn staged_output(stage: &copies::Stage, reported: &Path) -> io::Result<PathBuf> {
    let parent = reported.parent().ok_or_else(changed)?;
    if parent != stage.0 && !Version::read(parent)?.same_directory(stage.1.ok_or_else(changed)?) {
        return Err(changed());
    }
    let leaf = reported.file_name().ok_or_else(changed)?;
    if leaf.as_encoded_bytes().contains(&b':') {
        return Err(changed());
    }
    Ok(stage.0.join(leaf))
}

#[derive(Debug)]
pub(crate) struct Comparison {
    source: TargetVersion,
    target: TargetVersion,
    from: Location,
    to: Location,
}

impl Comparison {
    pub(crate) fn capture(
        source: &Path,
        from_version: Version,
        target: &Path,
        to_version: Version,
        check: impl Fn() -> io::Result<()>,
    ) -> io::Result<Self> {
        if to_version.attrs & FILE_ATTRIBUTE_READONLY.0 != 0 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let mut parents = ParentCache::default();
        let mut parent = |p: &Path| parents.capture(p.parent()?);
        Ok(Self {
            from: parent(source).ok_or_else(changed)?,
            to: parent(target).ok_or_else(changed)?,
            source: TargetVersion::capture(source, from_version, &check)?,
            target: TargetVersion::capture(target, to_version, check)?,
        })
    }

    // 全置換の照合を済ませるまで、通常の項目も含めて転送を開始しない。
    pub(crate) fn lock(&self, from: &Path, to: &Path, moving: bool) -> io::Result<Replacement> {
        let mut parents = Vec::new();
        self.from
            .guard_folder(from.parent().ok_or_else(changed)?, &mut parents)?;
        self.to
            .guard_folder(to.parent().ok_or_else(changed)?, &mut parents)?;
        // ドライブの表記が同じでもマウント先によって実際のボリュームは異なる。
        // ハンドルでの移動ができないときに削除を伴う処理へ切り替えない。
        if moving && self.source.entry.volume != self.target.entry.volume {
            return Err(io::ErrorKind::CrossesDevices.into());
        }
        Ok(Replacement {
            from: from.to_owned(),
            to: to.to_owned(),
            moving,
            source: self.source.clone().hold(from, moving, || Ok(()))?,
            target: self.target.clone().lock(to, || Ok(()))?,
            _parents: parents,
        })
    }
}

pub(crate) struct Replacement {
    pub from: PathBuf,
    pub to: PathBuf,
    pub moving: bool,
    source: VerifiedTarget,
    target: VerifiedTarget,
    _parents: Vec<File>,
}

impl Replacement {
    pub(crate) fn publish(
        self,
        progress: &std::sync::Arc<shell::TransferProgress>,
    ) -> io::Result<Backup> {
        let check = || -> io::Result<()> {
            if progress.cancelled() {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    crate::language::tr("転送をキャンセルしました").to_owned(),
                ));
            }
            Ok(())
        };
        check()?;
        let Self {
            from,
            to,
            moving,
            source,
            target,
            _parents,
        } = self;
        source.version.check_entry(&source.original)?;
        if moving {
            return replace_confirmed(&to, target, || rename_handle(&source.original, &to));
        }

        // Shellには空の作業先だけを渡す。比較したファイルをShellに上書きさせない。
        let stage = copies::Stage::create(to.parent().ok_or_else(changed)?)?;
        let _folder = guard_directory(&stage.0, stage.1.ok_or_else(changed)?)?;
        let mut receipt = shell::Receipt {
            progress: Some(progress.clone()),
            ..Default::default()
        };
        let result = shell::stage_copies(std::slice::from_ref(&from), &stage.0, &mut receipt);
        let publish = || {
            check()?;
            result.map_err(io::Error::other)?;
            let [(original, path)] = receipt.copies.as_slice() else {
                return Err(changed());
            };
            if *original != from {
                return Err(changed());
            }
            let path = staged_output(&stage, path)?;
            let mut output = copies::open(&path, true)?;
            let version = Version::inspect(&output)?;
            let mut streams = Vec::new();
            let copy = TargetVersion::read(&path, &mut output, version, &mut streams, &check)?;
            if copy.content != source.version.content || copy.streams != source.version.streams {
                return Err(changed());
            }
            // 新しいストリームが追加された場合も古い同意で続けない。
            let applied = source.version.check_entry(&source.original).and_then(|()| {
                // 既存ファイルの退避と置換は一組。開始した後は途中で中止しない。
                check()?;
                replace_confirmed(&to, target, || {
                    copy.check_entry(&output)?;
                    rename_handle(&output, &to)
                })
            });
            if applied.is_err() && copy.check_entry(&output).is_ok() {
                // 同じ内容を確認できた作業用コピーだけ片付ける。
                let _ = dispose(&output);
            }
            applied
        };
        publish().map_err(|e| {
            if std::fs::read_dir(&stage.0).is_ok_and(|mut entries| entries.next().is_some()) {
                io::Error::new(
                    e.kind(),
                    format!(
                        "{e}。作業用のコピーを {} に保管しました。",
                        stage.0.display()
                    ),
                )
            } else {
                e
            }
        })
    }
}

#[cfg(test)]
#[test]
fn shell_receipt_accepts_another_spelling_only_for_the_guarded_stage() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let stage = copies::Stage::create(root.path())?;
    let alias = std::fs::canonicalize(&stage.0)?;
    let _lease = guard_directory(&stage.0, stage.1.ok_or_else(changed)?)?;
    assert_eq!(
        staged_output(&stage, &alias.join("資料.txt"))?,
        stage.0.join("資料.txt")
    );
    assert!(staged_output(&stage, &root.path().join("資料.txt")).is_err());
    assert!(staged_output(&stage, &alias.join("資料.txt:extra")).is_err());
    Ok(())
}
