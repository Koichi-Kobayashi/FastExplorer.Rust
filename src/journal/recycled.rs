//! ごみ箱は同名の項目を複数保持できる。Windowsから返ったその項目だけを復元し、
//! やり直しでは復元した実体を再確認して、新しいごみ箱の識別子に入れ替える。
use super::*;
use fast_explorer::{
    entries::Entry,
    shell::{self, recycle},
};

const CHANGED: &str = "削除対象を確認できないか、項目が変更されました";
const UNCONFIRMED: &str = "ごみ箱への移動を確認できません";
const RESTORE_BLOCKED: &str = "復元先に同名の項目があるか、確認できません";

struct Target {
    step: Step,
    // リンクやクラウドの再解析ポイントは項目自体を確認して移動し、履歴には入れない。
    reversible: bool,
}

pub struct RecyclePlan {
    paths: Vec<PathBuf>,
    targets: Arc<HashMap<PathBuf, Target>>,
}

pub struct Recycled {
    pub requested: usize,
    pub record: Group,
    pub unrecorded: usize,
    pub failure: Option<String>,
}

fn absent(path: &Path) -> bool {
    matches!(path.symlink_metadata(), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

fn from_notice(mut step: Step, row: recycle::Row) -> Option<Step> {
    // 完了通知だけでなく、元の場所から無くなったことも確認する。
    let parent = step.from.parent()?;
    if !absent(&step.from) || !parent.as_os_str().eq_ignore_ascii_case(&row.origin) {
        return None;
    }
    step.kind = Kind::Recycled(Arc::new(row));
    Some(step)
}

fn identify(path: &Path) -> io::Result<(Version, bool)> {
    // OPEN_REPARSE_POINT で開いた同じハンドルを使う。リンク先を開き直さない。
    let file = handle(path, false)?;
    match Version::inspect(&file) {
        Ok(version) => Ok((version, true)),
        Err(_) => Version::inspect_entry(&file, true).map(|version| (version, false)),
    }
}

// ごみ箱の一覧からの復元には、Ctrl+Zと違って移動前の履歴がない。
// Shellへの操作対象は常にPIDLで固定し、パスは結果の読み取り確認にだけ使う。
struct RestoreCheck {
    original: PathBuf,
    version: Version,
}

impl RestoreCheck {
    fn capture(row: &recycle::Row, stored: &Path) -> Option<Self> {
        let folder = Path::new(&row.origin);
        let name = row.display_name();
        if !folder.is_absolute()
            || !stored.is_absolute()
            || Path::new(name).file_name() != Some(name)
            || name.encode_wide().any(|c| c == b':' as u16)
        {
            return None;
        }
        let mut original = folder.join(name);
        let version = identify(stored).ok()?.0;
        // Windowsが既知の拡張子を表示名から省略している場合に補う。
        // ZIP等はShell上でフォルダー扱いになるため実体の属性で判定する。
        if version.attrs & FILE_ATTRIBUTE_DIRECTORY.0 == 0
            && let Some(ext) = stored.extension()
            && original
                .extension()
                .is_none_or(|s| !s.eq_ignore_ascii_case(ext))
        {
            original.add_extension(ext);
        }
        Some(Self {
            original: fast_explorer::entries::extended(&original),
            version,
        })
    }

    fn reserve(self, destinations: &mut HashSet<OsString>) -> Option<Self> {
        // WPF版と同じく既存項目は置き換えない。一括依頼ではまだ先の復元が
        // 実行されていないので、同じ場所を指す別の削除世代もここで除く。
        if !absent(&self.original) {
            return None;
        }
        let key = match self.original.to_str() {
            Some(path) => OsString::from(crate::interop::file::upper(path)),
            None => self.original.as_os_str().to_ascii_uppercase(),
        };
        destinations.insert(key).then_some(self)
    }
}

fn verify_restoration(mut checks: Vec<RestoreCheck>, mut wait: impl FnMut()) -> bool {
    // Shellの反映に時間がかかっても復元を再実行しない。待機回数は選択全体で共有する。
    for attempt in 0..10 {
        let mut invalid = false;
        checks.retain(|check| match identify(&check.original) {
            Ok((version, _)) if version == check.version => false,
            Err(e) if e.kind() == io::ErrorKind::NotFound => true,
            _ => {
                invalid = true;
                false
            }
        });
        if invalid || checks.is_empty() {
            return !invalid;
        }
        if attempt < 9 {
            wait();
        }
    }
    false
}

pub fn restore_from_bin(targets: &[&recycle::Row]) -> Result<bool, String> {
    let mut destinations = HashSet::new();
    let checks = recycle::restore_with_receipt(targets, |row, stored| {
        RestoreCheck::capture(row, stored)?.reserve(&mut destinations)
    })
    .map_err(|e| e.to_string())?;
    let skipped = checks.len() != targets.len();
    let verified = verify_restoration(checks, || {
        std::thread::sleep(std::time::Duration::from_millis(50))
    });
    if skipped {
        return Err(RESTORE_BLOCKED.into());
    }
    Ok(verified)
}

// 確認ダイアログを出す前にワーカーで記録する。確認中にハンドルは保持しない。
pub fn prepare_recycle(
    paths: Vec<PathBuf>,
    cancelled: impl Fn() -> bool,
) -> Result<RecyclePlan, String> {
    let mut parents = ParentCache::default();
    let mut targets = HashMap::with_capacity(paths.len());
    if paths.is_empty() {
        return Err("選択内容を確認してください".into());
    }
    for path in &paths {
        if cancelled() {
            return Err("選択内容を確認してください".into());
        }
        if !path.is_absolute()
            || path
                .file_name()
                .is_none_or(|name| name.encode_wide().any(|c| c == b':' as u16))
            || targets.contains_key(path)
        {
            return Err("選択内容を確認してください".into());
        }
        let (version, reversible) = identify(path).map_err(|_| CHANGED)?;
        let step = parents.prepare(path, path, version).ok_or(CHANGED)?;
        targets.insert(path.clone(), Target { step, reversible });
    }
    Ok(RecyclePlan {
        paths,
        targets: Arc::new(targets),
    })
}

impl RecyclePlan {
    pub(crate) fn matches_source(&self, path: &Path, source: &TransferSource) -> bool {
        self.targets
            .get(path)
            .is_some_and(|target| source.matches_step(&target.step))
    }

    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }

    pub fn matches_rows<'a>(&self, mut rows: impl Iterator<Item = &'a Entry>) -> bool {
        self.paths.iter().all(|path| {
            let Some(row) = rows.next() else { return false };
            let v = self.targets[path].step.version;
            path.file_name() == Some(row.name.as_os_str())
                && row.directory == (v.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0)
                && (row.created == 0 || row.created == v.created)
                && (row.directory
                    || row.modified == 0
                    || (row.modified == v.modified && row.size == v.size))
        }) && rows.next().is_none()
    }

    // タグ一覧の完全削除も、確認前に取得した複数の親・実体の組をそのまま使う。
    // ここでは Shell の呼び出しやごみ箱への移動を行わない。
    pub(super) fn steps(&self) -> impl Iterator<Item = &Step> {
        self.paths.iter().map(|path| &self.targets[path].step)
    }

    pub(super) fn first_changed(&self) -> Option<&Path> {
        let mut guards = Guards::default();
        self.paths.iter().find_map(|path| {
            let target = &self.targets[path];
            (!target
                .step
                .can_recycle(path, target.reversible, &mut guards))
            .then_some(path.as_path())
        })
    }

    fn current(&self) -> bool {
        self.first_changed().is_none()
    }

    pub fn execute(&self) -> Recycled {
        // 確認中の変更は1件目の移動前に検出し、Shellの各PreDeleteItemでも再度照合する。
        if !self.current() {
            return Recycled {
                requested: self.paths.len(),
                record: Arc::default(),
                unrecorded: 0,
                failure: Some(CHANGED.into()),
            };
        }
        self.submit()
    }

    // 全件の事前確認から実際にShellが各項目を処理するまでの間にも、対象は変わり得る。
    fn submit(&self) -> Recycled {
        let check = self.targets.clone();
        let mut receipt = shell::Receipt::default();
        let failure = shell::recycle_recorded(
            &self.paths,
            move |path| {
                check.get(path).is_some_and(|target| {
                    target
                        .step
                        .can_recycle(path, target.reversible, &mut Guards::default())
                })
            },
            |source, stored| {
                self.targets
                    .get(source)
                    .is_some_and(|t| t.step.matches_stored(stored))
            },
            &mut receipt,
        )
        .err();
        self.finish(receipt.recycled, failure, from_notice)
    }

    fn finish<T>(
        &self,
        notifications: Vec<(PathBuf, T)>,
        mut failure: Option<String>,
        verify: impl Fn(Step, T) -> Option<Step>,
    ) -> Recycled {
        // 重複通知はどちらが正しいか判別できない。最後の1件で上書きしない。
        let mut notices = HashMap::with_capacity(notifications.len());
        for (path, row) in notifications {
            notices
                .entry(path)
                .and_modify(|item| *item = None)
                .or_insert(Some(row));
        }
        let mut record = Vec::new();
        let mut unrecorded = 0;
        for path in &self.paths {
            let target = &self.targets[path];
            // Shellの中断前に完了したものだけを元の選択順で記録する。
            // パスが消えただけでは、別のアプリによる移動との区別ができない。
            if let Some(Some(row)) = notices.remove(path)
                && let Some(step) = verify(target.step.clone(), row)
            {
                if target.reversible {
                    record.push(step);
                } else {
                    unrecorded += 1;
                }
            }
        }
        if record.len() + unrecorded != self.paths.len() || !notices.is_empty() {
            failure.get_or_insert_with(|| UNCONFIRMED.to_owned());
        }
        Recycled {
            requested: self.paths.len(),
            record: Arc::new(record),
            unrecorded,
            failure,
        }
    }
}

impl Step {
    // 元の名前や削除日時だけでは特定できない。ごみ箱に移った実体のIDも照合する。
    fn matches_stored(&self, stored: &Path) -> bool {
        identify(stored).is_ok_and(|(v, _)| v == self.version)
    }

    fn can_recycle(&self, path: &Path, reversible: bool, guards: &mut Guards) -> bool {
        path.as_os_str() == self.from.as_os_str()
            && guards.check(self).is_ok()
            && identify(path).ok() == Some((self.version, reversible))
    }

    fn restore_checked(&self, restore: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        if !absent(&self.from) {
            return Err(io::Error::other(RESTORE_BLOCKED));
        }
        restore()?;
        self.wait_for_restore(|| std::thread::sleep(std::time::Duration::from_millis(50)))
    }

    fn wait_for_restore(&self, mut wait: impl FnMut()) -> io::Result<()> {
        // WPF と同じく Shell の反映だけを最大10回確認する。復元操作は繰り返さない。
        // 別のファイルが先に現れたら、それ以上待たずにやり直し履歴への登録を止める。
        for attempt in 0..10 {
            match Version::read(&self.from) {
                Ok(current) if current == self.version => return Ok(()),
                Err(e) if e.kind() == io::ErrorKind::NotFound && attempt < 9 => wait(),
                _ => break,
            }
        }
        Err(io::Error::other("復元された項目を確認できません"))
    }

    fn recycle_again<T>(&self, action: impl FnOnce(Self) -> io::Result<T>) -> io::Result<T> {
        if !self.confirmed() {
            return Err(changed());
        }
        action(self.clone())
    }

    fn can_restore(&self, stored: &Path) -> bool {
        identify(stored).ok() == Some((self.version, true)) && absent(&self.from)
    }

    pub(super) fn replay_recycle(&self, redo: bool, row: &recycle::Row) -> io::Result<Self> {
        if !redo {
            self.restore_checked(|| {
                // ごみ箱の再列挙中にも同名ファイルが作られ得る。復元依頼の直前に
                // 保管実体と復元先の両方を再照合し、失敗時は取り消し履歴を残す。
                let receipts = recycle::restore_with_receipt(&[row], |_, stored| {
                    self.can_restore(stored).then_some(())
                })?;
                if receipts.is_empty() {
                    return Err(io::Error::other(RESTORE_BLOCKED));
                }
                Ok(())
            })?;
            return Ok(self.clone());
        }
        self.recycle_again(|expected| {
            let mut receipt = shell::Receipt::default();
            let result = shell::recycle_recorded(
                std::slice::from_ref(&self.from),
                move |path| expected.can_recycle(path, true, &mut Guards::default()),
                |source, stored| source == self.from && self.matches_stored(stored),
                &mut receipt,
            );
            if receipt.recycled.len() == 1
                && let Some((source, notice)) = receipt.recycled.pop()
                && source == self.from
                && let Some(next) = from_notice(self.clone(), notice)
            {
                return Ok(next);
            }
            result.map_err(io::Error::other)?;
            Err(io::Error::other(UNCONFIRMED))
        })
    }
}

#[cfg(test)]
mod live;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn prepare_recycle(paths: Vec<PathBuf>) -> Result<RecyclePlan, String> {
        super::prepare_recycle(paths, || false)
    }

    #[test]
    fn restore_reserves_only_free_distinct_destinations_before_shell_access() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let folder = temp.path();
        let mut destinations = HashSet::new();
        let mut row = recycle::Row::default();
        row.origin = folder.into();
        // Shellの表示上はフォルダーでも、保管されているのは拡張子付きの書庫。
        row.directory = true;
        row.name = "資料".into();
        let stored = folder.join("$R1.zip");
        fs::write(&stored, b"archived")?;
        let original = folder.join("資料.zip");
        fs::write(&original, b"keep")?;
        let reserve = |row: &recycle::Row, path: &Path, seen: &mut HashSet<OsString>| {
            RestoreCheck::capture(row, path)?.reserve(seen)
        };
        assert!(reserve(&row, &stored, &mut destinations).is_none());
        assert!(destinations.is_empty());
        let second = folder.join("$R2.zip");
        fs::write(&second, b"second")?;
        row.name = "別の資料A.zip".into();
        let accepted = reserve(&row, &second, &mut destinations).unwrap();
        assert!(accepted.original.ends_with("別の資料A.zip"));
        row.name = "別の資料a".into();
        assert!(reserve(&row, &stored, &mut destinations).is_none());
        assert_eq!(destinations.len(), 1);
        fs::rename(&second, &accepted.original)?;
        assert!(verify_restoration(vec![accepted], || panic!("反映済み")));
        assert_eq!(fs::read(original)?, b"keep");
        assert_eq!(fs::read(stored)?, b"archived");
        Ok(())
    }

    #[test]
    fn undo_rechecks_stored_identity_and_conflict_after_enumeration() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("元の名前");
        let stored = temp.path().join("保管中");
        let replacement = temp.path().join("別物");
        fs::write(&source, b"same")?;
        fs::write(&replacement, b"same")?;
        let plan = prepare_recycle(vec![source.clone()]).unwrap();
        let step = &plan.targets[&source].step;
        fs::rename(&source, &stored)?;
        assert!(step.can_restore(&stored));
        assert!(!step.can_restore(&replacement));
        fs::create_dir(&source)?;
        assert!(!step.can_restore(&stored));
        assert!(source.is_dir());
        assert_eq!(fs::read(stored)?, b"same");
        Ok(())
    }

    #[test]
    fn restore_checks_hidden_extensions_and_rejects_an_unrelated_destination() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let stored = tmp.path().join("$R123.txt");
        let original = tmp.path().join("報告書📄.txt");
        fs::write(&stored, b"content")?;
        let mut row = recycle::Row::default();
        row.name = "報告書📄".into();
        row.origin = tmp.path().into();
        let check = RestoreCheck::capture(&row, &stored).unwrap();
        assert!(verify_restoration(vec![check], || fs::rename(
            &stored, &original
        )
        .unwrap()));
        fs::rename(&original, &stored)?;
        row.name = "報告書📄.txt".into();
        let check = RestoreCheck::capture(&row, &stored).unwrap();
        fs::write(&original, b"content")?;
        assert!(!verify_restoration(vec![check], || panic!(
            "別の実体がある"
        )));
        assert_eq!(fs::read(&stored)?, b"content");
        Ok(())
    }

    #[test]
    fn restore_checks_share_a_single_wait_budget_and_keep_folder_names() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let stored = tmp.path().join("$R123.ext");
        fs::create_dir(&stored)?;
        let mut row = recycle::Row::default();
        row.name = "資料".into();
        row.origin = tmp.path().into();
        row.directory = true;
        let first = RestoreCheck::capture(&row, &stored).unwrap();
        assert!(first.original.ends_with("資料"));
        row.name = "未復元".into();
        let second = RestoreCheck::capture(&row, &stored).unwrap();
        let mut waits = 0;
        assert!(!verify_restoration(vec![first, second], || waits += 1));
        assert_eq!(waits, 9);
        Ok(())
    }

    #[test]
    fn stored_file_must_still_be_the_original_file() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("テスト");
        let stored = dir.path().join("保管");
        let replacement = dir.path().join("別物");
        fs::write(&source, b"sample")?;
        fs::write(&replacement, b"sample")?;
        let step = ParentCache::default()
            .prepare(&source, &source, Version::read(&source)?)
            .unwrap();
        fs::rename(&source, &stored)?;
        assert!(step.matches_stored(&stored));
        fs::rename(&stored, &source)?;
        assert!(!step.matches_stored(&stored));
        fs::rename(&replacement, &stored)?;
        assert!(!step.matches_stored(&stored));
        Ok(())
    }

    #[test]
    fn late_restore_accepts_only_the_original_and_never_repeats_the_operation() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let original = temp.path().join("待機.txt");
        let parked = temp.path().join("保管中");
        fs::write(&original, b"source")?;
        assert!(super::prepare_recycle(vec![original.clone()], || true).is_err());
        let plan = prepare_recycle(vec![original.clone()]).unwrap();
        let step = &plan.targets[&original].step;
        fs::rename(&original, &parked)?;
        let mut waits = 0;
        step.wait_for_restore(|| {
            waits += 1;
            if waits == 2 {
                fs::rename(&parked, &original).unwrap();
            }
        })?;
        assert_eq!(waits, 2);
        fs::rename(&original, &parked)?;
        fs::write(&original, b"other")?;
        assert!(
            step.wait_for_restore(|| panic!("別のファイルがある"))
                .is_err()
        );
        assert_eq!(fs::read(parked)?, b"source");
        assert_eq!(fs::read(original)?, b"other");
        Ok(())
    }

    #[test]
    fn confirmation_requires_the_original_selection_and_known_targets() -> Result<(), String> {
        let temp = tempfile::tempdir().unwrap();
        let a = temp.path().join("A");
        let b = temp.path().join("B");
        fs::write(&a, b"a").unwrap();
        fs::create_dir(&b).unwrap();
        for paths in [
            vec![],
            vec![a.clone(), a.clone()],
            vec![a.clone(), temp.path().join("missing")],
            vec![a.join("file:stream")],
            vec![PathBuf::from("relative")],
        ] {
            assert!(prepare_recycle(paths).is_err());
        }
        let plan = prepare_recycle(vec![a.clone(), b.clone()])?;
        let mut rows = [
            Entry::new("A".into(), 0, 1, plan.targets[&a].step.version.modified),
            Entry::new("B".into(), FILE_ATTRIBUTE_DIRECTORY.0, 0, 0),
        ];
        assert!(plan.matches_rows(rows.iter()));
        assert!(!plan.matches_rows(rows.iter().rev()));
        assert!(!plan.matches_rows(rows[..1].iter()));
        assert!(!plan.matches_rows(rows.iter().chain(&rows)));
        rows[0].size += 1;
        assert!(!plan.matches_rows(rows.iter()));
        rows[0].size -= 1;
        rows[1].created = plan.targets[&b].step.version.created + 1;
        assert!(!plan.matches_rows(rows.iter()));
        Ok(())
    }

    #[test]
    fn changed_item_or_ancestor_stops_the_whole_request_before_shell_access() -> io::Result<()> {
        for replace_parent in [false, true] {
            let temp = tempfile::tempdir()?;
            let parent = temp.path().join("親");
            let old = temp.path().join("元");
            fs::create_dir(&parent)?;
            let a = temp.path().join("先頭");
            let b = parent.join("最後");
            fs::write(&a, b"first")?;
            fs::write(&b, b"last")?;
            let plan = prepare_recycle(vec![a.clone(), b.clone()]).unwrap();
            assert!(plan.current());
            let expected = &plan.targets[&b].step;
            assert!(!expected.can_recycle(&a, true, &mut Guards::default()));
            if replace_parent {
                fs::rename(&parent, &old)?;
                fs::create_dir(&parent)?;
                fs::rename(old.join("最後"), &b)?;
                assert!(expected.confirmed());
            } else {
                fs::rename(&b, &old)?;
                fs::write(&b, b"last")?;
            }
            assert!(!plan.current());
            assert!(!expected.can_recycle(&b, true, &mut Guards::default()));
            assert_eq!(fs::read(&a)?, b"first");
            assert_eq!(fs::read(&b)?, b"last");
        }
        Ok(())
    }

    #[test]
    fn only_unique_receipts_count_and_links_are_checked_but_not_recorded() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let a = temp.path().join("A");
        let b = temp.path().join("B");
        let c = temp.path().join("C");
        let link = temp.path().join("link");
        fs::write(&a, b"a")?;
        fs::write(&b, b"b")?;
        fs::write(&c, b"link target")?;
        fs::hard_link(&c, &link)?;
        let plan = prepare_recycle(vec![a.clone(), b.clone(), link.clone()]).unwrap();
        assert!(plan.current());
        assert!(!plan.targets[&link].reversible);
        // 実際の削除やShell呼び出しは行わず、移動と通知を別々に再現する。
        let verify = |step: Step, ()| absent(&step.from).then_some(step);
        let cancelled = plan.finish(vec![], None, verify);
        assert_eq!(cancelled.failure.as_deref(), Some(UNCONFIRMED));
        assert!(cancelled.record.is_empty());
        fs::rename(&a, temp.path().join("parked-a"))?;
        fs::rename(&link, temp.path().join("parked-link"))?;
        let partial = plan.finish(
            vec![(link.clone(), ()), (a.clone(), ())],
            Some("中断".into()),
            verify,
        );
        assert_eq!(
            (partial.requested, partial.record.len(), partial.unrecorded),
            (3, 1, 1)
        );
        assert_eq!(partial.record[0].from, a);
        assert_eq!(partial.failure.as_deref(), Some("中断"));
        fs::rename(&b, temp.path().join("parked-b"))?;
        let invalid = plan.finish(vec![(b.clone(), ()), (b.clone(), ())], None, verify);
        assert_eq!(invalid.failure.as_deref(), Some(UNCONFIRMED));
        assert!(invalid.record.is_empty());
        assert_eq!(invalid.unrecorded, 0);
        let done = plan.finish(
            vec![(b.clone(), ()), (link, ()), (a.clone(), ())],
            None,
            verify,
        );
        assert!(done.failure.is_none());
        assert_eq!(done.unrecorded, 1);
        assert_eq!(done.record.len(), 2);
        assert_eq!(done.record[0].from, a);
        assert_eq!(done.record[1].from, b);
        assert_eq!(fs::read(c)?, b"link target");
        Ok(())
    }

    // テストでは実際のごみ箱や削除APIを使用せず、別名への移動で復元結果を再現する。
    #[test]
    fn restore_conflicts_and_replaced_files_block_recycling() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("資料😀.txt");
        let parked = temp.path().join("保管");
        fs::write(&file, "original")?;
        let step = ParentCache::default()
            .prepare(&file, &file, Version::read(&file)?)
            .unwrap();
        assert!(
            step.restore_checked(|| panic!("同名ファイルを保持"))
                .is_err()
        );
        fs::rename(&file, &parked)?;
        assert!(step.restore_checked(|| Ok(())).is_err());
        step.restore_checked(|| fs::rename(&parked, &file))?;
        step.recycle_again(|expected| {
            assert_eq!(Version::read(&file)?, expected.version);
            assert!(expected.can_recycle(&file, true, &mut Guards::default()));
            assert!(!expected.can_recycle(&parked, true, &mut Guards::default()));
            Ok(())
        })?;
        fs::rename(&file, &parked)?;
        assert!(
            step.restore_checked(|| fs::write(&file, "original"))
                .is_err()
        );
        assert!(
            step.recycle_again::<()>(|_| panic!("別の項目に操作しない"))
                .is_err()
        );
        assert_eq!(fs::read_to_string(&file)?, "original");
        assert_eq!(fs::read_to_string(&parked)?, "original");
        Ok(())
    }
}
