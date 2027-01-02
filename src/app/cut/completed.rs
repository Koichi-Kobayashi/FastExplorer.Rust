//! クリップボードの世代ごとに、移動済みの元パスを両方の UI で同じ規則で扱う。
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

pub(super) type Paths = Arc<HashSet<PathBuf>>;

pub(super) fn key(path: &Path) -> PathBuf {
    // 通常のWindowsフォルダーでは大文字小文字を区別しない。
    // UTF-16のまま保持すべき名前は、代替文字に変換せずそのまま比較する。
    match path.to_str() {
        Some(text) => PathBuf::from(crate::interop::file::upper(text)),
        None => path.to_owned(),
    }
}

// 同じ切り取りから複数回貼り付ける場合、移動に成功した元パスだけを除外する。
// OS のクリップボードは消さず、コピーやスキップした項目を再利用できるようにする。
#[derive(Default)]
pub(crate) struct Completed {
    moved: Mutex<Option<(u32, Paths)>>,
    pub(super) revision: AtomicU64,
}

pub(crate) static COMPLETED: LazyLock<Completed> = LazyLock::new(Completed::default);

impl Completed {
    pub(crate) fn mark(&self, sequence: u32, paths: Vec<PathBuf>, current: impl FnOnce() -> u32) {
        if paths.is_empty() {
            return;
        }
        let keys: HashSet<_> = paths.iter().map(|path| key(path)).collect();
        let mut moved = self.moved.lock().unwrap_or_else(|e| e.into_inner());
        // 遅れて届いた転送結果で、同じパスを切り取り直した後の表示を消さない。
        if sequence != current() {
            return;
        }
        if let Some((previous, done)) = moved.as_mut()
            && *previous == sequence
        {
            if keys.is_subset(done) {
                return;
            }
            Arc::make_mut(done).extend(keys);
        } else {
            *moved = Some((sequence, Arc::new(keys)));
        }
        self.revision.fetch_add(1, Ordering::Release);
    }

    pub(super) fn paths(&self, sequence: u32) -> Option<Paths> {
        self.moved
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .filter(|(seq, _)| *seq == sequence)
            .map(|(_, done)| done.clone())
    }

    pub(crate) fn retain_pending(&self, sequence: u32, paths: &mut Vec<PathBuf>) {
        if let Some(done) = self.paths(sequence) {
            paths.retain(|path| !done.contains(&key(path)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_retry_skips_only_completed_moves_and_preserves_order() {
        let completed = Completed::default();
        let paths: Vec<PathBuf> = [
            r"C:\資料\Ａ😀.txt",
            r"D:\資料\Ａ😀.txt", // 別ドライブへコピーしただけの項目
            r"C:\資料\未完了",   // 一部しか移動できなかった親
            r"C:\資料\B.txt",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect();
        completed.mark(11, vec![r"c:\資料\Ａ😀.TXT".into()], || 11);
        completed.mark(
            11,
            vec![r"C:\資料\未完了\子".into(), paths[3].clone()],
            || 11,
        );
        let mut remaining = paths.clone();
        completed.retain_pending(11, &mut remaining);
        assert_eq!(remaining, paths[1..3]);
        let mut next = paths.clone();
        completed.retain_pending(12, &mut next);
        assert_eq!(next, paths);
    }

    #[test]
    fn cut_retry_rejects_late_completion_after_recut() {
        let completed = Completed::default();
        let a = PathBuf::from(r"C:\a");
        let b = PathBuf::from(r"C:\b");
        completed.mark(8, vec![a.clone()], || 8);
        completed.mark(9, vec![b.clone()], || 9);
        completed.mark(8, vec![a.clone()], || 9);
        let mut remaining = vec![a.clone(), b];
        completed.retain_pending(9, &mut remaining);
        assert_eq!(remaining, [a]);
    }
}
