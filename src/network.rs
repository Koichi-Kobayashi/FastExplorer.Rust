//! Windows Shellのネットワーク一覧。ユーザーが開いたときだけ専用スレッドで取得する。
use fast_explorer::shell;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(45);
const CACHE: Duration = Duration::from_secs(15);
type Items = Result<Vec<PathBuf>, String>;
struct Request {
    folder: PathBuf,
    start: Instant,
    result: OnceLock<(Instant, Items)>,
}

// COMの同期呼び出しから戻らない場合も、UIと列挙用ワーカーは待たせない。
// 同じ場所を見ている別のタブからも実行中の要求を共用できる。
static REQUESTS: Mutex<Vec<Arc<Request>>> = Mutex::new(Vec::new());

pub struct Browser(Arc<Request>);
impl Browser {
    pub fn open(folder: &Path, refresh: bool) -> Self {
        let mut cache = REQUESTS.lock().unwrap_or_else(|err| err.into_inner());
        let now = Instant::now();
        cache.retain(|r| match r.result.get() {
            None => true,
            Some((at, result)) => {
                result.is_ok()
                    && at.duration_since(r.start) < TIMEOUT
                    && now.duration_since(*at) < CACHE
                    && !(refresh && r.folder == folder)
            }
        });
        if let Some(job) = cache.iter().find(|job| job.folder == folder) {
            return Self(job.clone());
        }
        let job = Arc::new(Request {
            folder: folder.into(),
            start: now,
            result: OnceLock::new(),
        });
        if cache.iter().filter(|r| r.result.get().is_none()).count() >= 2 {
            let _ = job.result.set((
                now,
                Err("他のネットワーク検索が進行中です。しばらく待って更新してください。".into()),
            ));
            return Self(job);
        }
        if cache.len() >= 16
            && let Some(i) = cache.iter().position(|r| r.result.get().is_some())
        {
            cache.remove(i);
        }
        cache.push(job.clone());
        let source = job.clone();
        if let Err(error) = std::thread::Builder::new()
            .name("shell-network".into())
            .spawn(move || {
                let items =
                    shell::network_items(&source.folder, || source.start.elapsed() >= TIMEOUT)
                        .map_err(|e| format!("ネットワークの場所を取得できませんでした。{e}"));
                let _ = source.result.set((Instant::now(), items));
            })
        {
            let _ = job.result.set((now, Err(error.to_string())));
        }
        Self(job)
    }

    pub fn poll(&self) -> Option<Result<&[PathBuf], &str>> {
        let result = self.0.result.get();
        let end = result.map_or_else(Instant::now, |(at, _)| *at);
        if end.duration_since(self.0.start) >= TIMEOUT {
            return Some(Err(
                "検索がタイムアウトしました。接続を確認してF5で更新してください。",
            ));
        }
        result.map(|(_, v)| v.as_deref().map_err(String::as_str))
    }
}

#[test]
fn a_late_reply_cannot_replace_the_timeout() {
    let browser = Browser(Arc::new(Request {
        folder: PathBuf::new(),
        start: Instant::now() - TIMEOUT,
        result: OnceLock::new(),
    }));
    assert!(browser.poll().unwrap().is_err());
    browser
        .0
        .result
        .set((Instant::now(), Ok(Vec::new())))
        .unwrap();
    assert!(browser.poll().unwrap().is_err());
}
