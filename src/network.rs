//! Windows Shellのネットワーク一覧。ユーザーが開いたときだけ子プロセスで取得する。
use fast_explorer::{
    navigation::{Virtual, virtual_place},
    shell,
};
use std::{
    io::{self, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(45);
const CACHE: Duration = Duration::from_secs(15);
type Items = Result<Vec<PathBuf>, String>;
pub const ARG: &str = "--network-worker";
const LIMIT: usize = 8 * 1024 * 1024;

fn valid_query(path: &Path) -> bool {
    matches!(
        virtual_place(path),
        Some(Virtual::Network | Virtual::Server)
    )
}

// Shellの列挙子が戻らない場合でも専用の子だけを終了する。PC名はコマンドラインに載せない。
// 入力はネットワーク画面かサーバー1台のみ。共有内のファイルを再帰的には読まない。
pub fn serve() -> io::Result<()> {
    std::thread::Builder::new()
        .name("network-timeout".into())
        .spawn(|| {
            std::thread::sleep(TIMEOUT);
            std::process::exit(2);
        })?;
    let mut input = String::new();
    io::stdin().lock().take(65537).read_to_string(&mut input)?;
    let folder = Path::new(&input);
    if input.len() > 65536 || !valid_query(folder) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut output = Vec::new();
    match shell::network_items(folder, || false) {
        Err(error) => {
            output.push(1);
            output.extend_from_slice(error.to_string().as_bytes());
        }
        Ok(paths) => {
            output.push(0);
            for path in paths {
                let Some(name) = path.to_str() else { continue };
                if output.len() + name.len() + 1 > LIMIT {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                output.extend_from_slice(name.as_bytes());
                output.push(0);
            }
        }
    }
    io::stdout().lock().write_all(&output)
}

fn decode(folder: &Path, bytes: &[u8]) -> Items {
    let invalid = || "ネットワークの検索結果を確認できませんでした。".to_owned();
    let Some((&flag, payload)) = bytes.split_first() else {
        return Err(invalid());
    };
    if bytes.len() > LIMIT || !valid_query(folder) {
        return Err(invalid());
    }
    let text = std::str::from_utf8(payload).map_err(|_| invalid())?;
    if flag == 1 {
        return Err(format!("ネットワークの場所を取得できませんでした。{text}"));
    }
    if flag != 0 || (!text.is_empty() && !text.ends_with('\0')) {
        return Err(invalid());
    }
    let server = virtual_place(folder) == Some(Virtual::Server);
    text.split_terminator('\0')
        .map(|name| {
            let path = Path::new(name);
            let valid = if server {
                shell::is_share(folder, path)
            } else {
                virtual_place(path) == Some(Virtual::Server)
            };
            if valid {
                Ok(path.to_owned())
            } else {
                Err(invalid())
            }
        })
        .collect()
}

fn query(folder: &Path) -> Items {
    if !valid_query(folder) {
        return Err("ネットワークの場所を確認してください。".into());
    }
    let name = folder.to_str().ok_or("サーバー名を確認してください。")?;
    if name.len() > 65536 {
        return Err("サーバー名が長すぎます。".into());
    }
    let output = (|| -> io::Result<_> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg(ARG)
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let sent = child
            .stdin
            .take()
            .ok_or(io::ErrorKind::BrokenPipe)?
            .write_all(name.as_bytes());
        let result = child.wait_with_output()?;
        sent?;
        Ok(result)
    })()
    .map_err(|e| format!("ネットワークの検索を開始できませんでした。{e}"))?;
    if !output.status.success() {
        return Err("ネットワークの検索が中断されました。F5で更新してください。".into());
    }
    decode(folder, &output.stdout)
}

struct Request {
    folder: PathBuf,
    start: Instant,
    result: OnceLock<(Instant, Items)>,
}

// COMの同期呼び出しから戻らない場合も、UIと列挙用ワーカーは待たせない。
// 同じ場所を見ている別のタブからも実行中の要求を共用できる。
static REQUESTS: Mutex<Vec<Arc<Request>>> = Mutex::new(Vec::new());

impl Request {
    fn reusable(&self, now: Instant, folder: &Path, refresh: bool) -> bool {
        match self.result.get() {
            // 応答がまだない場合でも期限を過ぎた要求は再利用しない。
            None => now.duration_since(self.start) < TIMEOUT,
            Some((at, result)) => {
                result.is_ok()
                    && at.duration_since(self.start) < TIMEOUT
                    && now.duration_since(*at) < CACHE
                    && !(refresh && self.folder == folder)
            }
        }
    }
}

pub struct Browser(Arc<Request>);
impl Browser {
    pub fn open(folder: &Path, refresh: bool) -> Self {
        let mut cache = REQUESTS.lock().unwrap_or_else(|err| err.into_inner());
        let now = Instant::now();
        cache.retain(|r| r.reusable(now, folder, refresh));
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
                let items = query(&source.folder);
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
fn a_failed_or_expired_search_does_not_consume_a_retry_slot() {
    let now = Instant::now();
    let folder = Path::new(fast_explorer::navigation::NETWORK);
    let request = Request {
        folder: folder.into(),
        start: now,
        result: OnceLock::new(),
    };
    assert!(request.reusable(now, folder, true));
    assert!(!request.reusable(now + TIMEOUT, folder, false));
    request.result.set((now, Ok(vec![]))).unwrap();
    assert!(request.reusable(now, folder, false));
    assert!(!request.reusable(now, folder, true));
    assert!(!request.reusable(now + CACHE, folder, false));
    let failed = Request {
        folder: folder.into(),
        start: now,
        result: OnceLock::from((now, Err("切断".into()))),
    };
    assert!(!failed.reusable(now, folder, false));
}

#[test]
fn network_worker_accepts_only_direct_shares_on_the_expected_pc() {
    let folder = Path::new(r"\\Example");
    let root = Path::new(fast_explorer::navigation::NETWORK);
    assert!(decode(root, &[0]).unwrap().is_empty());
    assert_eq!(decode(root, b"\0\\\\Example\0").unwrap(), [folder]);
    let data = "\0\\\\example\\共有😀\0";
    assert_eq!(
        decode(folder, data.as_bytes()).unwrap(),
        [Path::new(r"\\example\共有😀")]
    );
    assert!(decode(root, data.as_bytes()).is_err());
    for bad in [
        "\0\\\\Example\\..\\file\0",
        "\0\\\\Other\\test\0",
        "\0C:\\local\0",
        "\0\\\\Example\\partial",
        "\u{1}disconnected",
    ] {
        assert!(decode(folder, bad.as_bytes()).is_err());
    }
    assert!(decode(Path::new(r"C:\local"), &[0]).is_err());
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
