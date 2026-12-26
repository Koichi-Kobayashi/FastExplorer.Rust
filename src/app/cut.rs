//! クリップボードの切り取り表示。左右のペインと全タブが同じ結果を共有する。
//! ここからファイルを開いたりクリップボードに書き込んだりはしない。
use super::*;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use windows::Win32::System::{
    DataExchange::{GetClipboardSequenceNumber, IsClipboardFormatAvailable},
    Ole::CF_HDROP,
};

#[derive(Clone, Default)]
pub struct Snapshot(Arc<HashSet<PathBuf>>);

fn key(path: PathBuf) -> PathBuf {
    // 通常のWindowsフォルダーでは大文字小文字を区別しない。
    // UTF-16のまま保持すべき名前は、代替文字に変換せずそのまま比較する。
    match path.to_str() {
        Some(text) => PathBuf::from(text.to_lowercase()),
        None => path,
    }
}

impl Snapshot {
    fn new(paths: Vec<PathBuf>) -> Self {
        Self(Arc::new(paths.into_iter().map(key).collect()))
    }

    /// WPF版のCutOpacityExtensionと同じく、隠し属性はアイコンだけに優先する。
    pub fn opacity(&self, parent: Option<&Path>, entry: &Entry) -> (f32, f32) {
        let cut = !self.0.is_empty()
            && parent.is_some_and(|p| self.0.contains(&key(p.join(&entry.name))));
        let name = if cut { 0.55 } else { 1.0 };
        (if entry.hidden { 0.5 } else { name }, name)
    }
}

type Reading = Option<(u32, Snapshot)>;

#[derive(Default)]
pub struct Monitor {
    sequence: Option<u32>,
    snapshot: Snapshot,
    reading: Option<Receiver<Reading>>,
    retries: u8,
    after: Option<Instant>,
}

impl Monitor {
    fn apply(&mut self, current: u32, reading: Reading) {
        if let Some((sequence, snapshot)) = reading {
            // 読み込み中に別のコピーが行われたら、古い結果を画面に戻さない。
            if sequence == current {
                self.snapshot = snapshot;
                self.sequence = Some(sequence);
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
        if self.sequence == Some(current) {
            return self.snapshot.clone();
        }
        if !self.snapshot.0.is_empty() {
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
        assert_eq!(monitor.snapshot.0.len(), 1);
        monitor.apply(4, Some((4, Snapshot::default())));
        monitor.apply(4, Some((3, items)));
        assert_eq!(monitor.sequence, Some(4));
        assert!(monitor.snapshot.0.is_empty());
    }
}
