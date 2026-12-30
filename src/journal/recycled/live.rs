//! 通常のテストでは起動しない、Windows の実際のごみ箱を使う試験。
//! 一時ファイルを自分で作成し、移動通知の識別子を照合できた項目だけを操作する。
use super::*;
use std::{fs, io::Write, time::Duration};

struct Probe {
    path: PathBuf,
    original: Version,
    before: recycle::Snapshot,
}

impl Probe {
    fn create() -> io::Result<Self> {
        let before = recycle::list(|| false)?;
        // 失敗時に再帰削除しない。最後に空であることを条件にディレクトリを消す。
        let dir = tempfile::Builder::new()
            .prefix("fe-bin-")
            .rand_bytes(14)
            .tempdir_in(std::env::current_dir()?.join("target"))?
            .keep();
        let name = format!("検証-{}", dir.file_name().unwrap().to_string_lossy());
        let path = dir.join(&name);
        eprintln!("今回のテスト対象 {name}");
        assert!(!before.rows.iter().any(|r| Path::new(&r.origin) == dir));
        File::create_new(&path)?.write_all(name.as_bytes())?;
        let original = Version::read(&path)?;
        Ok(Self {
            path,
            original,
            before,
        })
    }

    // 既存の項目は読み取り比較だけに使う。失敗時も内容をログに出さない。
    fn check(&self, wanted: Option<&recycle::Row>) -> io::Result<()> {
        self.check_many(wanted.as_slice())
    }

    fn check_many(&self, wanted: &[&recycle::Row]) -> io::Result<()> {
        let dir = self.path.parent().unwrap();
        let baseline: HashSet<_> = self.before.rows.iter().collect();
        assert_eq!(baseline.len(), self.before.rows.len());
        for _ in 0..30 {
            let now = recycle::list(|| false)?;
            let (ours, others): (Vec<_>, Vec<_>) =
                now.rows.iter().partition(|r| Path::new(&r.origin) == dir);
            assert!(
                now.skipped == self.before.skipped
                    && others.len() == baseline.len()
                    && others.into_iter().collect::<HashSet<_>>() == baseline,
                "テスト対象以外の一覧情報が変化したため中止"
            );
            if ours.len() == wanted.len() && wanted.iter().all(|row| ours.contains(row)) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Err(io::Error::other(
            "ごみ箱のテスト項目と移動通知が一致しません",
        ))
    }

    fn restored(&self) -> io::Result<()> {
        self.check(None)?;
        assert_eq!(Version::read(&self.path)?, self.original);
        assert!(
            fs::read(&self.path)? == self.path.file_name().unwrap().to_str().unwrap().as_bytes()
        );
        Ok(())
    }

    fn moved<'a>(&self, group: &'a Group) -> io::Result<&'a recycle::Row> {
        let [step] = group.as_slice() else {
            panic!("移動履歴が1件ではありません")
        };
        let Kind::Recycled(row) = &step.kind else {
            panic!("移動通知がありません")
        };
        assert!(step.from == self.path && step.version == self.original && absent(&self.path));
        assert!(
            Path::new(&row.origin) == self.path.parent().unwrap()
                && row.display_name() == self.path.file_name().unwrap()
                && !row.directory
                && row.size == Some(self.original.size)
        );
        self.check(Some(row))?;
        Ok(row)
    }

    fn recycle(&self) -> io::Result<Group> {
        self.restored()?;
        let plan = prepare_recycle(vec![self.path.clone()], || false).map_err(io::Error::other)?;
        let result = plan.execute();
        if let Some(reason) = result.failure {
            return Err(io::Error::other(reason));
        }
        assert_eq!(result.unrecorded, 0);
        self.moved(&result.record)?;
        Ok(result.record)
    }
}

#[test]
#[ignore = "Windowsの実際のごみ箱を使い、作成したテストファイルだけを完全削除する"]
fn windows_recycle_roundtrip() -> io::Result<()> {
    // 通常の live は Windows の削除確認を残す。確認済み経路の試験は別途明示する。
    let confirmed = match std::env::var("FAST_EXPLORER_TEST_RECYCLE").as_deref() {
        Ok("live") => false,
        Ok("live-confirmed") => true,
        _ => panic!("実際のごみ箱を使う試験は明示的に有効にしてください"),
    };
    let test = Probe::create()?;
    let first = test.recycle()?;
    eprintln!("PASS ごみ箱への移動、移動通知と再列挙結果の一致");
    assert!(restore_from_bin(&[test.moved(&first)?]).map_err(io::Error::other)?);
    test.restored()?;
    eprintln!("PASS 元の場所に復元、ファイルID・属性・内容の一致");

    let mut history = History::default();
    history.record(test.recycle()?);
    for redo in [false, true, false, true] {
        let group = history.next(redo).unwrap();
        if redo {
            test.restored()?;
        } else {
            test.moved(&group)?;
        }
        let report = history.job(redo).unwrap()();
        assert_eq!(report.done.len(), 1, "{}", report.note());
        history.finish(redo, &report);
        assert!(history.next(redo).is_none());
        let next = history.next(!redo).unwrap();
        if redo {
            test.moved(&next)?;
            eprintln!("PASS やり直し、最新の移動通知と再列挙結果の一致");
        } else {
            test.restored()?;
            eprintln!("PASS 元に戻す、ファイルID・属性・内容の一致");
        }
    }

    let latest = history.next(false).unwrap();
    let row = test.moved(&latest)?;
    eprintln!("完全削除の対象は今回の移動通知に一致した1件のみ");
    if confirmed {
        recycle::delete_confirmed(&[row]).map_err(io::Error::other)?;
    } else {
        recycle::apply(recycle::Command::PermanentDelete, &[row])?;
    }
    test.check(None)?;
    assert!(absent(&test.path));
    fs::remove_dir(test.path.parent().unwrap())?;
    eprintln!("PASS 完全削除、元の場所とごみ箱に残存なし、既存項目の一覧一致");
    Ok(())
}

#[test]
#[ignore = "専用ファイル2件のうち変更された1件を中止し、もう1件だけをごみ箱と往復する"]
fn windows_partial_recycle_keeps_only_completed_history() -> io::Result<()> {
    assert_eq!(
        std::env::var("FAST_EXPLORER_TEST_RECYCLE").as_deref(),
        Ok("live-partial")
    );
    let test = Probe::create()?;
    let root = test.path.parent().unwrap();
    let second = root.join("途中で変更する検証用ファイル");
    let mut file = File::create_new(&second)?;
    let plan = prepare_recycle(vec![test.path.clone(), second.clone()], || false)
        .map_err(io::Error::other)?;
    assert!(plan.current());

    // 全件の事前確認直後に、2件目のサイズを変える。ShellのPreDeleteItemによる
    // 本番の再照合で中止させるため、アクセス権の変更やファイルのロックは不要。
    let marker = b"changed after confirmation";
    file.write_all(marker)?;
    drop(file);
    let changed = Version::read(&second)?;
    assert!(!plan.current());
    let unchanged = || -> io::Result<()> {
        assert_eq!(Version::read(&second)?, changed);
        assert_eq!(fs::read(&second)?, marker);
        Ok(())
    };
    let result = plan.submit();
    unchanged()?;
    assert_eq!((result.requested, result.unrecorded), (2, 0));
    assert!(result.failure.is_some());
    test.moved(&result.record)?;
    eprintln!("PASS 2件目をShellの直前照合で中止し、移動した1件だけを記録");

    let mut history = History::default();
    history.record(result.record);
    for redo in [false, true, false] {
        let report = history.job(redo).unwrap()();
        assert_eq!(report.done.len(), 1, "{}", report.note());
        assert!(report.failed.is_empty());
        history.finish(redo, &report);
        assert!(history.next(redo).is_none());
        unchanged()?;
        if redo {
            test.moved(&history.next(false).unwrap())?;
        } else {
            test.restored()?;
        }
    }
    // 削除するのは復元を確認した検証ファイルと、変更後も手元に残った検証ファイルだけ。
    for (path, expected) in [(&test.path, test.original), (&second, changed)] {
        let handle = handle(path, true)?;
        assert_eq!(Version::inspect(&handle)?, expected);
        dispose(&handle)?;
    }
    fs::remove_dir(root)?;
    eprintln!("PASS 完了した1件だけを取り消し・やり直し・再復元、既存項目の一覧一致");
    Ok(())
}

#[test]
#[ignore = "専用のファイルと空フォルダーだけを実際のごみ箱に移し、競合を解消して両方を復元する"]
fn windows_restore_skips_an_occupied_destination() -> io::Result<()> {
    assert_eq!(
        std::env::var("FAST_EXPLORER_TEST_RECYCLE").as_deref(),
        Ok("live-conflict")
    );
    let test = Probe::create()?;
    let root = test.path.parent().unwrap();
    let folder = root.join("復元対象の空フォルダー");
    fs::create_dir(&folder)?;
    let version = Version::read(&folder)?;
    test.restored()?;
    let plan = prepare_recycle(vec![test.path.clone(), folder.clone()], || false)
        .map_err(io::Error::other)?;
    let result = plan.execute();
    assert_eq!(result.failure, None);
    assert_eq!(result.record.len(), 2);
    let row = |path: &Path| {
        let step = result.record.iter().find(|step| step.from == path).unwrap();
        let Kind::Recycled(row) = &step.kind else {
            panic!("移動通知なし")
        };
        assert!(Path::new(&row.origin) == root && row.display_name() == path.file_name().unwrap());
        row.as_ref()
    };
    let file_row = row(&test.path);
    let dir_row = row(&folder);
    assert!(dir_row.directory && absent(&folder) && absent(&test.path));
    test.check_many(&[file_row, dir_row])?;

    // 同名ファイルを先に作る。競合側には上書きも自動改名も行わず、フォルダーだけ戻る。
    let marker = b"Fast Explorer temporary conflict";
    File::create_new(&test.path)?.write_all(marker)?;
    let occupied = Version::read(&test.path)?;
    let outcome = restore_from_bin(&[file_row, dir_row]);
    test.check(Some(file_row))?;
    assert_eq!(outcome, Err(RESTORE_BLOCKED.into()));
    assert_eq!(Version::read(&folder)?, version);
    assert!(fs::read_dir(&folder)?.next().is_none());
    assert_eq!(Version::read(&test.path)?, occupied);
    assert_eq!(fs::read(&test.path)?, marker);
    eprintln!("PASS 同名のファイルを変更せず、空フォルダーだけを復元");
    fs::remove_file(&test.path)?;
    assert!(restore_from_bin(&[file_row]).map_err(io::Error::other)?);
    test.restored()?;
    fs::remove_file(&test.path)?;
    fs::remove_dir(&folder)?;
    fs::remove_dir(root)?;
    eprintln!("PASS 競合解消後に本来のファイルを復元、内容・ファイルID・既存項目の一覧一致");
    Ok(())
}
