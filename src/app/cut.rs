//! クリップボードの切り取り表示。左右のペインと全タブが同じ結果を共有する。
//! ここからファイルを開いたりクリップボードに書き込んだりはしない。
use super::*;
mod completed;
use completed::{COMPLETED, Completed, Paths, key};
use std::sync::{
    atomic::Ordering,
    mpsc::{self, Receiver, TryRecvError},
};
use windows::Win32::System::{
    DataExchange::{GetClipboardSequenceNumber, IsClipboardFormatAvailable},
    Ole::CF_HDROP,
};

#[derive(Clone, Default)]
pub struct Snapshot {
    paths: Paths,
    moved: Option<Paths>,
}

pub(crate) fn mark_moved(sequence: u32, paths: Vec<PathBuf>) {
    COMPLETED.mark(sequence, paths, || unsafe { GetClipboardSequenceNumber() });
}

pub(crate) fn retain_pending(sequence: u32, paths: &mut Vec<PathBuf>) {
    COMPLETED.retain_pending(sequence, paths);
}

impl Snapshot {
    fn new(paths: Vec<PathBuf>) -> Self {
        Self {
            paths: Arc::new(paths.iter().map(|path| key(path)).collect()),
            moved: None,
        }
    }

    fn contains(&self, path: &Path) -> bool {
        let path = key(path);
        self.paths.contains(&path) && self.moved.as_ref().is_none_or(|done| !done.contains(&path))
    }

    /// WPF版のCutOpacityExtensionと同じく、隠し属性はアイコンだけに優先する。
    pub fn opacity(&self, parent: Option<&Path>, entry: &Entry) -> (f32, f32) {
        let cut =
            !self.paths.is_empty() && parent.is_some_and(|p| self.contains(&p.join(&entry.name)));
        let name = if cut { 0.55 } else { 1.0 };
        (if entry.hidden { 0.5 } else { name }, name)
    }
}

type Reading = Option<(u32, Snapshot)>;

#[derive(Default)]
pub struct Monitor {
    sequence: Option<u32>,
    revision: u64,
    snapshot: Snapshot,
    reading: Option<Receiver<Reading>>,
    retries: u8,
    after: Option<Instant>,
}

impl Monitor {
    // 同じクリップボード番号でも転送の完了で表示が変わる。
    // 通常フレームは更新番号の確認のみ。ファイル数に比例する処理を描画側で行わない。
    fn cached(&mut self, current: u32, completed: &Completed) -> bool {
        if self.sequence != Some(current) {
            return false;
        }
        let revision = completed.revision.load(Ordering::Acquire);
        if self.revision != revision {
            self.snapshot.moved = completed.paths(current);
            // 完了した元パスは同じ世代の切り取り項目の部分集合。
            // 全件が移動済みになった後は、行ごとのパス生成も止める。
            if self
                .snapshot
                .moved
                .as_ref()
                .is_some_and(|done| done.len() == self.snapshot.paths.len())
            {
                self.snapshot = Snapshot::default();
            }
            self.revision = revision;
        }
        true
    }

    fn apply(&mut self, current: u32, reading: Reading) {
        if let Some((sequence, snapshot)) = reading {
            // 読み込み中に別のコピーが行われたら、古い結果を画面に戻さない。
            if sequence == current {
                self.snapshot = snapshot;
                self.sequence = Some(sequence);
                // 読み取りの開始後に同じ世代の転送が完了していても、古い表示を復活させない。
                self.revision = 0;
                self.retries = 0;
            }
        } else if self.retries < 3 {
            self.retries += 1;
            self.after = Some(Instant::now() + Duration::from_millis(120));
        } else {
            self.sequence = Some(current);
            self.retries = 0;
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) -> Snapshot {
        // 描画やフォーカス復帰のタイミングで番号だけ照合。待機中は定期的に再描画しない。
        let current = unsafe { GetClipboardSequenceNumber() };
        if self.cached(current, &COMPLETED) {
            return self.snapshot.clone();
        }
        if !self.snapshot.paths.is_empty() {
            self.snapshot = Snapshot::default();
        }
        if let Some(rx) = &self.reading {
            let result = match rx.try_recv() {
                Ok(value) => value,
                Err(TryRecvError::Empty) => return self.snapshot.clone(),
                Err(TryRecvError::Disconnected) => None,
            };
            self.reading = None;
            self.apply(current, result);
            self.cached(current, &COMPLETED);
        }
        if let Some(after) = self.after.take().filter(|t| *t > Instant::now()) {
            self.after = Some(after);
            ctx.request_repaint_after(after.saturating_duration_since(Instant::now()));
        } else if self.sequence != Some(current) {
            // 文字列などの場合は形式だけで判定できる。ワーカーの起動も不要。
            if unsafe { IsClipboardFormatAvailable(u32::from(CF_HDROP.0)) }.is_err() {
                self.sequence = Some(current);
                return self.snapshot.clone();
            }
            // 他プロセスが遅延提供するデータの待ち時間をUIに持ち込まない。
            let (tx, rx) = mpsc::channel();
            let wake = ctx.clone();
            if std::thread::Builder::new()
                .name("cut-items".into())
                .spawn(move || {
                    let reading = shell::clipboard_cut_paths()
                        .ok()
                        .map(|(paths, seq)| (seq, Snapshot::new(paths)));
                    let _ = tx.send(reading);
                    wake.request_repaint();
                })
                .is_ok()
            {
                self.reading = Some(rx);
            } else {
                self.sequence = Some(current);
            }
        }
        self.snapshot.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_retry_refreshes_cached_and_delayed_snapshots_without_an_os_clipboard() {
        let completed = Completed::default();
        let a = PathBuf::from(r"C:\a");
        let b = PathBuf::from(r"C:\b");
        let original = Snapshot::new(vec![a.clone(), b.clone()]);
        let mut monitor = Monitor::default();
        monitor.apply(17, Some((17, original.clone())));
        assert!(monitor.cached(17, &completed));
        assert!(monitor.snapshot.contains(&a));
        completed.mark(17, vec![a.clone()], || 17);
        assert!(monitor.cached(17, &completed));
        assert!(!monitor.snapshot.contains(&a));
        assert!(monitor.snapshot.contains(&b));
        // 完了通知の重複で描画用の集合を作り直さない。
        let revision = monitor.revision;
        completed.mark(17, vec![a.clone()], || 17);
        assert!(monitor.cached(17, &completed));
        assert_eq!(monitor.revision, revision);
        monitor.apply(17, Some((17, original.clone())));
        assert!(monitor.cached(17, &completed));
        assert!(!monitor.snapshot.contains(&a));
        completed.mark(17, vec![b.clone()], || 17);
        assert!(monitor.cached(17, &completed));
        assert!(monitor.snapshot.paths.is_empty());
        assert!(!monitor.snapshot.contains(&b));
        assert!(!monitor.cached(18, &completed));
        monitor.apply(18, Some((18, original)));
        assert!(monitor.cached(18, &completed));
        assert!(monitor.snapshot.contains(&a) && monitor.snapshot.contains(&b));
    }

    #[test]
    fn cut_opacity_is_limited_to_the_original_folder() {
        let snapshot = Snapshot::new(vec![r"C:\資料\A😀.txt".into()]);
        let item = Entry::new("a😀.TXT".into(), 0, 0, 0);
        let folder = Some(Path::new(r"c:\資料"));
        assert_eq!(snapshot.opacity(folder, &item), (0.55, 0.55));
        assert_eq!(
            snapshot.opacity(Some(Path::new(r"D:\資料")), &item),
            (1.0, 1.0)
        );
        let hidden = Entry::new(item.name, 2, 0, 0);
        assert_eq!(snapshot.opacity(folder, &hidden), (0.5, 0.55));
        assert_eq!(Snapshot::default().opacity(folder, &hidden), (0.5, 1.0));
    }

    #[test]
    fn late_cut_cannot_replace_a_new_copy() {
        let mut monitor = Monitor::default();
        let items = Snapshot::new(vec![r"C:\a".into()]);
        monitor.apply(3, Some((3, items.clone())));
        assert_eq!(monitor.snapshot.paths.len(), 1);
        monitor.apply(4, Some((4, Snapshot::default())));
        monitor.apply(4, Some((3, items)));
        assert_eq!(monitor.sequence, Some(4));
        assert!(monitor.snapshot.paths.is_empty());
    }
}
