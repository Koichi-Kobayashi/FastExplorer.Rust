//! ホバー中と転送開始時で同じ宛先を使う。ファイルシステムへのアクセスはワーカーだけで行う。
use super::*;
use crate::{journal::DropLocation, language::fill, worker::Workers};
use std::sync::OnceLock;

#[derive(Clone)]
pub(crate) struct TabProbe(Arc<Check>);

struct Check {
    folder: PathBuf,
    items: Items,
    tagged: Option<crate::journal::TransferSource>,
    result: OnceLock<Result<DropLocation, String>>,
}

impl Check {
    fn validate(&self, cancelled: impl Fn() -> bool) -> Result<DropLocation, String> {
        let paths = match &self.items {
            Items::Paths(paths) => paths.clone(),
            Items::Selection(selected) => selected.clone().collect(),
            // タグは複数の親にまたがる。パスの展開と実体確認はワーカーで行い、
            // 1件でも同じ親や自分の配下へのコピーならまとめて拒否する。
            Items::Tagged(selected) => {
                let paths = selected.paths();
                if paths.iter().any(|p| blocked(p, &self.folder)) || !selected.can_copy(&cancelled)
                {
                    return Err("選択内容を確認してください".into());
                }
                paths
            }
            Items::External {
                files, policy, tab, ..
            } => {
                let mut paths = files.paths().collect();
                policy.filter(&mut paths, &self.folder, *tab);
                paths
            }
            _ => return Err("転送するファイルがありません".into()),
        };
        let location =
            DropLocation::capture(&self.folder, &paths, cancelled).map_err(|e| self.error(e))?;
        // タグ一覧は表示後に別のフォルダーに置き換わっている可能性がある。
        if self
            .tagged
            .as_ref()
            .is_some_and(|source| !source.matches_destination(&location))
        {
            return Err(fill("{0} を確認できません。", self.folder.display()));
        }
        Ok(location)
    }

    fn error(&self, error: std::io::Error) -> String {
        format!(
            "{}（{error}）",
            fill("{0} を確認できません。", self.folder.display())
        )
    }
}

impl TabProbe {
    pub(crate) fn tagged(
        folder: PathBuf,
        source: crate::journal::TransferSource,
        sequence: u32,
    ) -> Self {
        Self(Arc::new(Check {
            folder,
            items: Items::Clipboard(Some(sequence)),
            tagged: Some(source),
            result: OnceLock::new(),
        }))
    }

    pub fn start(transfer: &Transfer, ctx: &egui::Context) -> Self {
        Self::start_checked(transfer, ctx, None)
    }

    pub(crate) fn start_checked(
        transfer: &Transfer,
        ctx: &egui::Context,
        tagged: Option<crate::journal::TransferSource>,
    ) -> Self {
        let check = Arc::new(Check {
            folder: transfer.destination.clone(),
            items: transfer.items.clone(),
            tagged,
            result: OnceLock::new(),
        });
        let weak = Arc::downgrade(&check);
        let ctx = ctx.clone();
        Workers::probe_drop(move || {
            if let Some(check) = weak.upgrade() {
                check
                    .result
                    .get_or_init(|| check.validate(|| weak.strong_count() == 1));
                ctx.request_repaint();
            }
        });
        Self(check)
    }

    pub fn matches(&self, transfer: &Transfer) -> bool {
        self.0.folder == transfer.destination
            && match (&self.0.items, &transfer.items) {
                (Items::Paths(a), Items::Paths(b)) => a == b,
                (Items::Selection(a), Items::Selection(b)) => a.same_selection(b),
                (Items::Tagged(a), Items::Tagged(b)) => a.same_drag(b),
                (
                    _,
                    Items::External {
                        files, policy, tab, ..
                    },
                ) => self.matches_external(files, *policy, *tab),
                _ => false,
            }
    }

    pub(super) fn matches_external(
        &self,
        files: &fast_explorer::shell::drop_data::Files,
        policy: DragPolicy,
        tab: bool,
    ) -> bool {
        let Items::External {
            files: previous,
            policy: old,
            tab: on_tab,
            ..
        } = &self.0.items
        else {
            return false;
        };
        // 最後の DragOver から Drop の間にも Ctrl は変化する。Copy と ByDrive は
        // 同じ項目を検査するので宛先の確認を再利用し、転送方法は解放時の指定に従う。
        // SameDriveOnly は別ドライブの項目を除外するため、切り替えるときは再検査する。
        tab == *on_tab
            && previous.same_payload(files)
            && (*old == DragPolicy::SameDriveOnly) == (policy == DragPolicy::SameDriveOnly)
    }

    pub fn ready(&self) -> bool {
        matches!(self.0.result.get(), Some(Ok(_)))
    }

    pub fn rejected(&self) -> bool {
        matches!(self.0.result.get(), Some(Err(_)))
    }

    pub(super) fn plan(
        &self,
        paths: Vec<PathBuf>,
        folder: PathBuf,
        moving: bool,
        source: Source,
        progress: Arc<fast_explorer::shell::TransferProgress>,
    ) -> Result<Plan, String> {
        let check = &self.0;
        if folder != check.folder {
            return Err(fill("{0} を確認できません。", folder.display()));
        }
        // tag: 自体は貼り付け先にならない。選択した実フォルダーだけを受け付け、
        // 確認画面の間も通常のタブ転送と同じ宛先検査を使う。
        if let Some(expected) = &check.tagged
            && matches!(&check.items, Items::Clipboard(_))
        {
            let current = DropLocation::capture(&folder, &paths, || progress.cancelled())
                .map_err(|e| check.error(e))?;
            if !expected.matches_destination(&current) {
                return Err(fill("{0} を確認できません。", folder.display()));
            }
            return Ok(Plan::prepare(paths, folder, moving, source, progress).checked_tab(current));
        }
        // 素早く離した場合やキューが満杯の場合は、転送ワーカーで同じ検証を完了する。
        let saved = check
            .result
            .get_or_init(|| check.validate(|| progress.cancelled()))
            .as_ref()
            .map_err(Clone::clone)?;
        let _leases = saved.guard(&folder).map_err(|e| check.error(e))?;
        // ホバー中に選択元が別種類へ変わった場合も、現在の全件で権限と包含関係を再確認。
        let current = DropLocation::capture(&folder, &paths, || progress.cancelled())
            .map_err(|e| check.error(e))?;
        Ok(Plan::prepare(paths, folder, moving, source, progress).checked_tab(current))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io};

    #[test]
    fn tagged_paste_rejects_replaced_folder_before_transfer() -> io::Result<()> {
        use crate::journal::{ParentCache, TransferSource};
        let dir = tempfile::tempdir()?;
        let folder = dir.path().join("先");
        let file = dir.path().join("資料.txt");
        fs::create_dir(&folder)?;
        fs::write(&file, "test")?;
        let source = TransferSource::capture(&folder, &mut ParentCache::default()).unwrap();
        let probe = TabProbe::tagged(folder.clone(), source, 7);
        assert!(
            probe
                .plan(
                    vec![file.clone()],
                    folder.clone(),
                    false,
                    Source::Explicit,
                    Arc::default()
                )
                .is_ok()
        );
        fs::rename(&folder, dir.path().join("旧"))?;
        fs::create_dir(&folder)?;
        assert!(
            probe
                .plan(
                    vec![file.clone()],
                    folder.clone(),
                    false,
                    Source::Explicit,
                    Arc::default()
                )
                .is_err()
        );
        assert_eq!(fs::read(&file)?, b"test");
        assert_eq!(fs::read_dir(folder)?.count(), 0);
        Ok(())
    }

    #[test]
    fn tagged_drop_rejects_a_folder_replaced_before_or_after_hover() -> io::Result<()> {
        use crate::journal::{ParentCache, TransferSource};
        let dir = tempfile::tempdir()?;
        let folder = dir.path().join("先");
        let file = dir.path().join("資料.txt");
        fs::create_dir(&folder)?;
        fs::write(&file, "test")?;
        let expected = TransferSource::capture(&folder, &mut ParentCache::default()).unwrap();
        let transfer = Transfer {
            destination: folder.clone(),
            effect: Effect::Copy,
            items: Items::Paths(vec![file.clone()]),
            tab_probe: None,
        };
        let start = || {
            TabProbe::start_checked(&transfer, &egui::Context::default(), Some(expected.clone()))
        };
        let plan = |probe: &TabProbe| {
            probe.plan(
                vec![file.clone()],
                folder.clone(),
                false,
                Source::Drop(0),
                Arc::default(),
            )
        };
        let before = start();
        assert!(plan(&before).is_ok());
        fs::rename(&folder, dir.path().join("旧"))?;
        fs::create_dir(&folder)?;
        assert!(plan(&before).is_err());
        assert!(plan(&start()).is_err());
        assert_eq!(fs::read(&file)?, b"test");
        assert_eq!(fs::read_dir(folder)?.count(), 0);
        Ok(())
    }

    #[test]
    fn tab_rejects_same_parent_and_descendant_under_verbatim_aliases() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let parent = dir.path().join("元");
        let child = parent.join("子");
        fs::create_dir_all(&child)?;
        let file = parent.join("資料.txt");
        fs::write(&file, "first")?;
        let other = dir.path().join("他.txt");
        fs::write(&other, "second")?;
        // canonicalize の拡張パス表記は通常パスと文字列で一致しない。
        let alias = fs::canonicalize(&parent)?;
        assert!(!same_folder(&parent, &alias));
        assert!(DropLocation::capture(&alias, &[other, file], || false).is_err());
        assert!(DropLocation::capture(&alias.join("子"), &[parent], || false).is_err());
        assert_eq!(fs::read_dir(child)?.count(), 0);
        Ok(())
    }

    #[test]
    fn tab_rejects_swapped_destination_even_before_conflict_discovery() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let folder = dir.path().join("先");
        let file = dir.path().join("資料.txt");
        fs::create_dir(&folder)?;
        fs::write(&file, "test")?;
        let mut transfer = Transfer {
            destination: folder.clone(),
            effect: Effect::Move,
            items: Items::Paths(vec![file.clone()]),
            tab_probe: None,
        };
        let probe = TabProbe::start(&transfer, &egui::Context::default());
        assert!(
            probe
                .0
                .result
                .get_or_init(|| probe.0.validate(|| false))
                .is_ok()
        );
        transfer.tab_probe = Some(probe);
        fs::rename(&folder, dir.path().join("旧"))?;
        fs::create_dir(&folder)?;
        let Message::DropDone(outcome) = transfer.run(false) else {
            panic!()
        };
        assert!(outcome.result.is_err());
        assert!(outcome.created.is_empty());
        assert_eq!(fs::read(&file)?, b"test");
        assert_eq!(fs::read_dir(folder)?.count(), 0);
        Ok(())
    }

    #[test]
    fn quick_tab_drop_checks_mixed_files_and_folders() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let folder = dir.path().join("先");
        let file = dir.path().join("資料.txt");
        let sub = dir.path().join("新規");
        fs::create_dir(&folder)?;
        fs::create_dir(&sub)?;
        fs::write(&file, "test")?;
        let mut transfer = Transfer {
            destination: folder.clone(),
            effect: Effect::Copy,
            items: Items::Paths(vec![file.clone(), sub]),
            tab_probe: None,
        };
        transfer.tab_probe = Some(TabProbe::start(&transfer, &egui::Context::default()));
        let Message::DropDone(outcome) = transfer.run(false) else {
            panic!()
        };
        assert!(outcome.result.is_ok(), "{:?}", outcome.result);
        assert_eq!(fs::read(folder.join("資料.txt"))?, b"test");
        assert!(folder.join("新規").is_dir());
        assert!(file.exists());
        Ok(())
    }
}
