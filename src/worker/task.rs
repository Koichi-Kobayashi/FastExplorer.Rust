//! バックグラウンドの要求を取り消すための UI に依存しないトークン。
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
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
    pub fn finish_once(&self) -> bool {
        !self.0.swap(true, Ordering::Relaxed)
    }
}
