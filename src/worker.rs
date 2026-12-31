//! 一覧の読み込みなど、時間のかかる処理を画面とは別のスレッドに渡す。
use crate::app::Message;
use eframe::egui;
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::{
    cell::RefCell,
    time::{Duration, Instant},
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

    // 共有の読み込みでは、完了・期限切れ・キャンセルのうち最初の1件だけを採用する。
    fn finish_once(&self) -> bool {
        !self.0.swap(true, Ordering::Relaxed)
    }
}

struct Waiting {
    task: Task,
    until: Instant,
    timeout: Message,
}

pub struct Workers {
    queue: mpsc::SyncSender<Job>,
    sender: mpsc::Sender<Message>,
    results: mpsc::Receiver<Message>,
    waiting: RefCell<Vec<Waiting>>,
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
            waiting: RefCell::default(),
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
            waiting: RefCell::default(),
            wake: Wake::default(),
        }
    }

    // 起動直後、ほかの仕事を投入する前に使う。描画環境の準備中に読み終えた結果を
    // そのまま作成コールバックへ渡し、UIのイベントや再描画は発生させない。
    pub fn preload<T: Send + 'static>(
        &self,
        load: impl FnOnce() -> T + Send + 'static,
    ) -> mpsc::Receiver<T> {
        let (tx, rx) = mpsc::channel();
        let _ = self.queue.try_send(Box::new(move || {
            let _ = tx.send(load());
        }));
        rx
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

    // ドラッグ中の事前確認は描画スレッドも通常のファイル転送も待たせない。
    pub(crate) fn probe_drop(work: impl FnOnce() + Send + 'static) {
        static DROPS: OnceLock<mpsc::SyncSender<Job>> = OnceLock::new();
        let _ = DROPS
            .get_or_init(|| Self::queue(2))
            .try_send(Box::new(work));
    }

    pub fn next(&self) -> Option<Message> {
        self.results.try_recv().ok().or_else(|| {
            if self.waiting.borrow().is_empty() {
                None
            } else {
                self.next_timeout(Instant::now())
            }
        })
    }

    // 同期I/Oが返るまで待つと、切断された共有先で期限切れを通知できない。
    // 最も近い期限にだけ画面を起こす。共有先ごとに待機スレッドは作らない。
    fn next_timeout(&self, now: Instant) -> Option<Message> {
        let mut waiting = self.waiting.borrow_mut();
        waiting.retain(|job| !job.task.is_cancelled());
        while let Some((index, job)) = waiting.iter().enumerate().min_by_key(|(_, job)| job.until) {
            if job.until > now {
                if let Some(ctx) = self.wake.0.get() {
                    ctx.request_repaint_after(job.until - now);
                }
                break;
            }
            let job = waiting.swap_remove(index);
            if job.task.finish_once() {
                return Some(job.timeout);
            }
        }
        None
    }

    pub fn submit(
        &self,
        work: impl FnOnce(Task) -> Message + Send + 'static,
        failed: Message,
    ) -> Task {
        self.enqueue(&self.queue, work, failed, None)
    }

    // 切断された共有先の存在確認や Shell の同期呼び出しは途中で止められない。
    // ホームや機器を開いたときだけ、上限2本の専用キューを左右で共有する。
    pub fn submit_home(
        &self,
        work: impl FnOnce(Task) -> Message + Send + 'static,
        failed: Message,
    ) -> Task {
        static HOME: OnceLock<mpsc::SyncSender<Job>> = OnceLock::new();
        self.enqueue(HOME.get_or_init(|| Self::queue(2)), work, failed, None)
    }

    pub fn submit_share(
        &self,
        limit: Duration,
        work: impl FnOnce(Task) -> Message + Send + 'static,
        failed: Message,
        timeout: Message,
    ) -> Task {
        // 応答しない共有が複数あっても、ローカル一覧やホームのワーカーは空けておく。
        static SHARES: OnceLock<mpsc::SyncSender<Job>> = OnceLock::new();
        let until = Instant::now() + limit;
        let task = self.enqueue(
            SHARES.get_or_init(|| Self::queue(2)),
            work,
            failed,
            Some(until),
        );
        if !task.is_cancelled() {
            self.waiting.borrow_mut().push(Waiting {
                task: task.clone(),
                until,
                timeout,
            });
            if let Some(ctx) = self.wake.0.get() {
                ctx.request_repaint_after(until.saturating_duration_since(Instant::now()));
            }
        }
        task
    }

    fn enqueue(
        &self,
        queue: &mpsc::SyncSender<Job>,
        work: impl FnOnce(Task) -> Message + Send + 'static,
        failed: Message,
        until: Option<Instant>,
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
            if until.is_some_and(|end| Instant::now() >= end) {
                ctx.request_repaint();
                return;
            }
            let result =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(token.clone())))
                    .unwrap_or(fallback);
            if let Some(end) = until {
                if Instant::now() >= end {
                    ctx.request_repaint();
                    return;
                }
                if !token.finish_once() {
                    return;
                }
            } else if token.is_cancelled() {
                return;
            }
            if sender.send(result).is_ok() {
                ctx.request_repaint();
            }
        };
        // キューが満杯でもUIスレッドを待たせない。
        if queue.try_send(Box::new(job)).is_err() {
            if until.is_some() {
                task.cancel();
            }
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
    fn stalled_share_expires_once_and_local_work_can_finish_first() {
        let workers = Workers::new(egui::Context::default());
        let (ready, started) = mpsc::channel();
        let (release, blocked) = mpsc::channel();
        let (done, returned) = mpsc::channel();
        let wait = Duration::from_secs(5);
        let limit = Duration::from_secs(45);
        let _task = workers.submit_share(
            limit,
            move |task| {
                ready.send(()).unwrap();
                let _ = blocked.recv_timeout(wait);
                let _ = done.send(task.is_cancelled());
                Message::AddTab
            },
            Message::Cancel,
            Message::Refresh,
        );
        started.recv_timeout(wait).unwrap();
        let _local = workers.submit(|_| Message::Home, Message::Cancel);
        assert!(matches!(
            workers.results.recv_timeout(wait),
            Ok(Message::Home)
        ));
        let later = Instant::now() + limit;
        assert!(matches!(
            workers.next_timeout(later),
            Some(Message::Refresh)
        ));
        assert!(workers.next_timeout(later).is_none());
        release.send(()).unwrap();
        assert!(returned.recv_timeout(wait).unwrap());
        assert!(
            workers
                .results
                .recv_timeout(Duration::from_millis(50))
                .is_err()
        );
    }

    #[test]
    fn completed_and_cancelled_shares_do_not_time_out_later() {
        let workers = Workers::prepare();
        let limit = Duration::from_secs(45);
        let _ready =
            workers.submit_share(limit, |_| Message::Home, Message::Cancel, Message::Refresh);
        assert!(matches!(
            workers.results.recv_timeout(Duration::from_secs(5)),
            Ok(Message::Home)
        ));
        let cancelled = workers.submit_share(
            Duration::ZERO,
            |_| Message::AddTab,
            Message::Cancel,
            Message::Refresh,
        );
        cancelled.cancel();
        assert!(workers.next_timeout(Instant::now() + limit).is_none());
        assert!(workers.next().is_none());
    }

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
