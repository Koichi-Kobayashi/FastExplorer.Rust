//! 配下の変更通知ハンドルが開いたままだと、NTFS で親を改名できない。
//! 列挙から監視スレッドへ引き渡す途中のハンドルも対象にする。
use super::*;
use fast_explorer::navigation::folder_suffix;
use std::sync::{Mutex, Weak};

static WATCHES: Mutex<Vec<Weak<Tracked>>> = Mutex::new(Vec::new());

pub(super) struct Tracked {
    path: PathBuf,
    pub(super) handle: Mutex<Option<Notification>>,
    pub(super) resume: AtomicBool,
}

impl Tracked {
    pub(super) fn open(path: &Path) -> Option<Arc<Self>> {
        let slot = Arc::new(Self {
            path: path.to_owned(),
            handle: Mutex::new(Some(Notification::open(path)?)),
            resume: AtomicBool::new(false),
        });
        let mut watches = WATCHES.lock().unwrap_or_else(|e| e.into_inner());
        watches.retain(|w| w.strong_count() != 0);
        watches.push(Arc::downgrade(&slot));
        Some(slot)
    }
}

// 改名のワーカーからだけ呼ぶ。別ペインの通知待ちやディスク操作の間、
// 登録一覧をロックし続けない。無関係なタブの監視も止めない。
pub(crate) fn during_rename<T, E>(
    path: &Path,
    directory: bool,
    operation: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    if !directory {
        return operation();
    }
    let mut affected: Vec<_> = WATCHES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .filter_map(Weak::upgrade)
        .filter(|slot| folder_suffix(&slot.path, path).is_some())
        .collect();
    affected.retain(|slot| {
        slot.handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .is_some()
    });
    let result = operation();
    // 成功時はタブの追従処理が新しいパスを登録する。失敗時も休止中の変更を取り込む。
    if result.is_err() {
        for slot in affected {
            let reopened = Notification::open(&slot.path);
            let mut handle = slot.handle.lock().unwrap_or_else(|e| e.into_inner());
            *handle = reopened;
            slot.resume.store(true, Ordering::Release);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_rename_rearms_children_but_never_pauses_siblings() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let old = root.path().join("abc");
        let child = old.join("child");
        let sibling = root.path().join("abcd");
        std::fs::create_dir_all(&child)?;
        std::fs::create_dir(&sibling)?;
        let watched = Tracked::open(&child).unwrap();
        let other = Tracked::open(&sibling).unwrap();
        let result = during_rename(&old, true, || {
            assert!(watched.handle.lock().unwrap().is_none());
            assert!(other.handle.lock().unwrap().is_some());
            Err::<(), _>(io::ErrorKind::AlreadyExists)
        });
        assert_eq!(result, Err(io::ErrorKind::AlreadyExists));
        assert!(watched.handle.lock().unwrap().is_some());
        assert!(watched.resume.load(Ordering::Acquire));
        Ok(())
    }
}
