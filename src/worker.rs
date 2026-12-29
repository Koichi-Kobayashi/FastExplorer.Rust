//! 一覧の読み込みなど、時間のかかる処理を画面とは別のスレッドに渡す。
use crate::app::Message;
use eframe::egui;
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

type Job = Box<dyn FnOnce() + Send>;

/// 描画環境が完成するまでは、完了した処理を受信箱に入れるだけでよい。
/// 初回描画で受信箱を確認するので、通知先の登録よりも結果が先に届いても失われない。
#[derive(Default, Clone)]
pub struct Wake(Arc<OnceLock<egui::Context>>);

impl Wake {
    pub fn request_repaint(&self) {
        if let Some(ctx) = self.0.get() {
            ctx.request_repaint();
        }
    }
}

#[derive(Clone, Default)]
pub struct Task(Arc<AtomicBool>);

impl Task {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

pub struct Workers {
    queue: mpsc::SyncSender<Job>,
    sender: mpsc::Sender<Message>,
    results: mpsc::Receiver<Message>,
    pub wake: Wake,
}

impl Workers {
    // 仕事を実行するスレッドは共用し、結果の受信箱だけを左右に分ける。
    pub fn for_pane(&self) -> Self {
        let (sender, results) = mpsc::channel();
        Self {
            queue: self.queue.clone(),
            sender,
            results,
            wake: self.wake.clone(),
        }
    }

    #[cfg(test)]
    pub fn new(ctx: egui::Context) -> Self {
        let w = Self::prepare();
        w.attach(ctx);
        w
    }

    pub fn attach(&self, ctx: egui::Context) {
        let _ = self.wake.0.set(ctx);
    }

    pub fn ctx(&self) -> egui::Context {
        self.wake.0.get().cloned().unwrap_or_default()
    }

    pub fn prepare() -> Self {
        let (sender, results) = mpsc::channel();
        Self {
            queue: Self::queue(4),
            sender,
            results,
            wake: Wake::default(),
        }
    }

    fn queue(count: usize) -> mpsc::SyncSender<Job> {
        // フォルダー移動やキー入力ごとに新しいスレッドを作らない。
        let (queue, jobs) = mpsc::sync_channel::<Job>(64);
        let jobs = Arc::new(Mutex::new(jobs));
        for _ in 0..count {
            let jobs = jobs.clone();
            let _ = std::thread::Builder::new().spawn(move || {
                loop {
                    // ロックは次の仕事を取り出す間だけ保持し、作業は並列に行う。
                    let job = jobs.lock().ok().and_then(|queue| queue.recv().ok());
                    let Some(job) = job else { break };
                    job();
                }
            });
        }
        queue
    }

    pub fn next(&self) -> Option<Message> {
        self.results.try_recv().ok()
    }

    pub fn submit(
        &self,
        work: impl FnOnce(Task) -> Message + Send + 'static,
        failed: Message,
    ) -> Task {
        self.enqueue(&self.queue, work, failed)
    }

    // 切断された共有先の存在確認や Shell の同期呼び出しは途中で止められない。
    // ホームを使ったときだけ、WPF 版と同じ上限 2 本の専用キューを左右で共有する。
    pub fn submit_home(
        &self,
        work: impl FnOnce(Task) -> Message + Send + 'static,
        failed: Message,
    ) -> Task {
        static HOME: OnceLock<mpsc::SyncSender<Job>> = OnceLock::new();
        self.enqueue(HOME.get_or_init(|| Self::queue(2)), work, failed)
    }

    fn enqueue(
        &self,
        queue: &mpsc::SyncSender<Job>,
        work: impl FnOnce(Task) -> Message + Send + 'static,
        failed: Message,
    ) -> Task {
        let task = Task::default();
        let token = task.clone();
        let sender = self.sender.clone();
        let ctx = self.wake.clone();
        let fallback = failed.clone();
        let job = move || {
            if token.is_cancelled() {
                return;
            }
            let result =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(token.clone())))
                    .unwrap_or(fallback);
            if !token.is_cancelled() && sender.send(result).is_ok() {
                ctx.request_repaint();
            }
        };
        // キューが満杯でもUIスレッドを待たせない。
        if queue.try_send(Box::new(job)).is_err() {
            let _ = self.sender.send(failed);
            self.wake.request_repaint();
        }
        task
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_results_survive_late_ui_attachment() {
        let workers = Workers::prepare();
        // GUIよりも先に届いた結果を模擬する。
        assert!(workers.sender.send(Message::Refresh).is_ok());
        workers.wake.request_repaint();
        workers.attach(egui::Context::default());
        assert!(matches!(workers.next(), Some(Message::Refresh)));
        assert!(workers.next().is_none());
        let _ = workers.submit(|_| Message::Home, Message::Cancel);
        let result = workers
            .results
            .recv_timeout(std::time::Duration::from_secs(5));
        assert!(matches!(result, Ok(Message::Home)));
    }
}
