//! Windows Shellのネットワーク一覧。ユーザーが開いたときだけ子プロセスで取得する。
use fast_explorer::{
    navigation::{Virtual, virtual_place},
    shell,
};
use std::{
    collections::BTreeMap,
    io::{self, BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(45);
const CACHE: Duration = Duration::from_secs(15);
pub const ARG: &str = "--network-worker";
const LIMIT: usize = 8 * 1024 * 1024;
const INVALID: &str = "ネットワークの検索結果を確認できませんでした。";
const TIMEOUT_NOTE: &str = "検索がタイムアウトしました。接続を確認してF5で更新してください。";

fn valid_query(path: &Path) -> bool {
    matches!(
        virtual_place(path),
        Some(Virtual::Network | Virtual::Server)
    )
}

// 表示と移動には元の表記を使う。比較時だけ //PC/ と \\pc を同じ場所として扱う。
fn key(path: &Path) -> String {
    path.to_string_lossy()
        .trim_end_matches(['/', '\\'])
        .replace('/', "\\")
        .to_lowercase()
}

fn disconnected_root(folder: &Path, code: i32) -> bool {
    virtual_place(folder) == Some(Virtual::Network)
        && matches!(code as u32, 0x800704c6 | 0x800704cf)
}

// 1行ごとに送信しておけば、後続のShell呼び出しが戻らず子が終了しても取得済みの行が残る。
// PC名はコマンドラインに載せない。共有内のファイルを再帰的には読まない。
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
    let mut output = io::stdout().lock();
    let mut budget = LIMIT;
    let mut send = |line: &str| -> io::Result<()> {
        budget = budget
            .checked_sub(line.len() + 1)
            .ok_or(io::ErrorKind::InvalidData)?;
        output.write_all(line.as_bytes())?;
        output.write_all(&[0])?;
        output.flush()
    };
    let result = shell::visit_network_items(
        folder,
        || false,
        |path| {
            if let Some(name) = path.to_str() {
                send(name)?;
            }
            Ok(())
        },
    );
    match result {
        // WPF版と同様、ネットワーク自体がない場合のルートは空。特定PCの失敗は通知する。
        Err(e) if !disconnected_root(folder, e.code().0) => send(&format!("!{e}")),
        _ => send(""),
    }
}

#[derive(Debug)]
struct Failure(&'static str, String);

impl From<&'static str> for Failure {
    fn from(label: &'static str) -> Self {
        Self(label, String::new())
    }
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Self("ネットワークの検索を開始できませんでした。", e.to_string())
    }
}

impl Failure {
    fn text(&self) -> String {
        let message = crate::language::tr(self.0);
        if self.1.is_empty() {
            message.to_owned()
        } else {
            format!("{message} {}", self.1)
        }
    }
}

// NUL区切りでPCまたは共有を受信する。空の行は正常終了、! はShellからのエラー。
// 子の出力は信用せず、完全な行と列挙対象の直下にあるUNCだけを採用する。
fn receive(job: &Request, input: impl Read) -> Result<(), Failure> {
    let mut reader = BufReader::new(input.take((LIMIT + 1) as u64));
    let mut line = Vec::new();
    let mut count = 0;
    let server = virtual_place(&job.folder) == Some(Virtual::Server);
    if !valid_query(&job.folder) {
        return Err(INVALID.into());
    }
    loop {
        line.clear();
        count += reader.read_until(0, &mut line)?;
        if count > LIMIT || line.pop() != Some(0) {
            return Err(INVALID.into());
        }
        let name = std::str::from_utf8(&line).map_err(|_| INVALID)?;
        if name.is_empty() {
            return if reader.fill_buf()?.is_empty() {
                Ok(())
            } else {
                Err(INVALID.into())
            };
        }
        if let Some(error) = name.strip_prefix('!') {
            return Err(Failure(
                "ネットワークの場所を取得できませんでした。",
                error.into(),
            ));
        }
        let path = Path::new(name);
        let valid = if server {
            shell::is_share(&job.folder, path)
        } else {
            virtual_place(path) == Some(Virtual::Server)
        };
        if !valid {
            return Err(INVALID.into());
        }
        let mut rows = job.rows.lock().unwrap_or_else(|e| e.into_inner());
        if job.start.elapsed() >= TIMEOUT {
            return Err(TIMEOUT_NOTE.into());
        }
        rows.entry(key(path)).or_insert_with(|| path.to_owned());
    }
}

fn query(job: &Request) -> Result<(), Failure> {
    let folder = &job.folder;
    if !valid_query(folder) {
        return Err(INVALID.into());
    }
    let name = folder.to_str().ok_or(INVALID)?;
    if name.len() > 65536 {
        return Err(INVALID.into());
    }
    let mut child = Command::new(std::env::current_exe()?)
        .arg(ARG)
        .creation_flags(0x08000000)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    // 異常終了や入力エラーでもパイプを閉じ、専用プロセスを回収する。
    let result = (|| {
        child
            .stdin
            .take()
            .ok_or_else(|| io::Error::from(io::ErrorKind::BrokenPipe))?
            .write_all(name.as_bytes())?;
        receive(
            job,
            child
                .stdout
                .take()
                .ok_or_else(|| io::Error::from(io::ErrorKind::BrokenPipe))?,
        )
    })();
    let status = child.wait()?;
    if status.code() == Some(2) {
        return Err(TIMEOUT_NOTE.into());
    }
    if !status.success() {
        return Err("ネットワークの検索が中断されました。F5で更新してください。".into());
    }
    result
}

struct Listing {
    at: Instant,
    paths: Arc<[PathBuf]>,
    error: Option<Failure>,
}

struct Request {
    folder: PathBuf,
    key: String,
    start: Instant,
    rows: Mutex<BTreeMap<String, PathBuf>>,
    result: OnceLock<Listing>,
}

// 同じ場所を見ている別のタブからも実行中の要求を共用できる。
static REQUESTS: Mutex<Vec<Arc<Request>>> = Mutex::new(Vec::new());

impl Request {
    fn new(folder: &Path) -> Self {
        Self {
            folder: folder.into(),
            key: key(folder),
            start: Instant::now(),
            rows: Mutex::default(),
            result: OnceLock::new(),
        }
    }

    fn reusable(&self, now: Instant) -> bool {
        match self.result.get() {
            None => now.duration_since(self.start) < TIMEOUT,
            Some(done) => done.error.is_none() && now.duration_since(done.at) < CACHE,
        }
    }

    fn finish(&self, status: Result<(), Failure>) -> &Listing {
        // タイムアウトと通常の完了のどちらが先でも、結果を確定するのは一度だけ。
        self.result.get_or_init(|| {
            let at = Instant::now();
            let error = if at.duration_since(self.start) >= TIMEOUT {
                Some(TIMEOUT_NOTE.into())
            } else {
                status.err()
            };
            let rows = std::mem::take(&mut *self.rows.lock().unwrap_or_else(|e| e.into_inner()));
            let paths = if error.as_ref().is_none_or(|e| e.0 == TIMEOUT_NOTE) {
                rows.into_values().collect()
            } else {
                Arc::default()
            };
            Listing { at, paths, error }
        })
    }
}

// F5の実行中は別タブの有効なキャッシュを残す。新しい成功があればそちらを優先する。
fn cached(
    cache: &mut Vec<Arc<Request>>,
    now: Instant,
    name: &str,
    refresh: bool,
) -> Option<Arc<Request>> {
    cache.retain(|r| r.reusable(now));
    let mut matching = cache.iter().rev().filter(|job| job.key == name);
    if !refresh && let Some(hit) = matching.clone().find(|job| job.result.get().is_some()) {
        return Some(hit.clone());
    }
    matching.find(|job| job.result.get().is_none()).cloned()
}

pub struct Browser {
    job: Arc<Request>,
    // 過去の表示はこのタブだけに属する。部分結果を成功キャッシュへ混ぜない。
    previous: Option<Arc<[PathBuf]>>,
    merged: bool,
}

impl Browser {
    pub fn open(folder: &Path, refresh: bool, previous: Option<Self>) -> Self {
        let mut cache = REQUESTS.lock().unwrap_or_else(|err| err.into_inner());
        let name = key(folder);
        let previous = previous
            .filter(|browser| refresh && browser.job.key == name)
            .and_then(|browser| {
                browser
                    .previous
                    .or_else(|| browser.job.result.get().map(|r| r.paths.clone()))
            });
        if let Some(job) = cached(&mut cache, Instant::now(), &name, refresh) {
            return Self {
                job,
                previous,
                merged: false,
            };
        }
        let job = Arc::new(Request::new(folder));
        if cache.iter().filter(|r| r.result.get().is_none()).count() >= 2 {
            job.finish(Err(
                "他のネットワーク検索が進行中です。しばらく待って更新してください。".into(),
            ));
            return Self {
                job,
                previous,
                merged: false,
            };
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
                source.finish(query(&source));
            })
        {
            job.finish(Err(error.into()));
        }
        Self {
            job,
            previous,
            merged: false,
        }
    }

    pub fn poll(&mut self) -> Option<(&[PathBuf], Option<String>)> {
        let job = &self.job;
        let done = job.result.get().or_else(|| {
            (job.start.elapsed() >= TIMEOUT).then(|| job.finish(Err(TIMEOUT_NOTE.into())))
        })?;
        let Some(error) = &done.error else {
            self.previous = None;
            return Some((&done.paths, None));
        };
        if !self.merged
            && let Some(old) = &self.previous
            && !done.paths.is_empty()
        {
            let mut all = BTreeMap::new();
            for path in old.iter().chain(done.paths.iter()) {
                all.insert(key(path), path.clone());
            }
            self.previous = Some(all.into_values().collect());
            self.merged = true;
        }
        Some((
            self.previous.as_deref().unwrap_or(&done.paths),
            Some(error.text()),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fast_explorer::navigation::NETWORK;

    fn begin(path: &str) -> Browser {
        Browser {
            job: Arc::new(Request::new(Path::new(path))),
            previous: None,
            merged: false,
        }
    }

    fn complete(job: &Request, bytes: &[u8]) {
        job.finish(receive(job, bytes));
    }

    #[test]
    fn failed_and_expired_searches_release_their_retry_slot() {
        let job = Request::new(Path::new(NETWORK));
        assert!(job.reusable(job.start));
        assert!(!job.reusable(job.start + TIMEOUT));
        let done = job.finish(Ok(()));
        assert!(job.reusable(done.at));
        assert!(!job.reusable(done.at + CACHE));
        let failed = Request::new(Path::new(NETWORK));
        failed.finish(Err(INVALID.into()));
        assert!(!failed.reusable(Instant::now()));
    }

    #[test]
    fn refresh_keeps_a_valid_snapshot_for_other_tabs_and_shares_the_next_query() {
        let old = begin(r"\\PC");
        let refresh = begin("//pc/");
        let name = key(Path::new(r"\\pc\"));
        complete(&old.job, b"\0");
        let mut cache = vec![old.job.clone(), refresh.job.clone()];
        let mut get = |force| cached(&mut cache, Instant::now(), &name, force).unwrap();
        assert!(Arc::ptr_eq(&get(false), &old.job));
        assert!(Arc::ptr_eq(&get(true), &refresh.job));
        complete(&refresh.job, b"\0");
        assert!(Arc::ptr_eq(&get(false), &refresh.job));
    }

    #[test]
    fn network_worker_accepts_only_direct_shares_on_the_expected_pc() {
        let folder = r"\\Example";
        let mut root = begin(NETWORK);
        complete(&root.job, b"\\\\Example\0\\\\example\0\0");
        assert_eq!(root.poll().unwrap().0, [Path::new(folder)]);
        let data = "\\\\example\\共有😀\0\0";
        let mut browser = begin(folder);
        complete(&browser.job, data.as_bytes());
        assert_eq!(browser.poll().unwrap().0, [Path::new(r"\\example\共有😀")]);
        assert!(receive(&begin(NETWORK).job, data.as_bytes()).is_err());
        for bad in [
            "\\\\Example\\..\\file\0\0",
            "\\\\Other\\test\0\0",
            "C:\\local\0\0",
            "\\\\Example\\partial",
            "\\\\Example\\complete\0",
            "!disconnected\0",
            "\0extra",
        ] {
            assert!(receive(&begin(folder).job, bad.as_bytes()).is_err());
        }
        assert!(receive(&begin(r"C:\local").job, &b"\0"[..]).is_err());
    }

    #[test]
    fn timeout_keeps_only_complete_rows_and_does_not_cache_or_replace_them() {
        let mut tab = begin(NETWORK);
        tab.previous = Some(Arc::from([PathBuf::from(r"\\old"), PathBuf::from(r"\\pc")]));
        let job = Arc::get_mut(&mut tab.job).unwrap();
        assert!(receive(job, &b"\\\\PC\0\\\\new\0\\\\cut"[..]).is_err());
        job.start = Instant::now() - TIMEOUT;
        let (paths, error) = tab.poll().unwrap();
        assert_eq!(
            paths,
            [Path::new(r"\\new"), Path::new(r"\\old"), Path::new(r"\\PC")]
        );
        assert!(error.is_some());
        let first = paths.as_ptr();
        tab.job.finish(Ok(()));
        assert_eq!(tab.poll().unwrap().0.as_ptr(), first);
        assert!(!tab.job.reusable(Instant::now()));
    }

    #[test]
    fn failed_refresh_keeps_previous_rows_but_success_replaces_them() {
        for fail in [false, true] {
            let mut tab = begin(NETWORK);
            tab.previous = Some(Arc::from([PathBuf::from(r"\\old")]));
            complete(&tab.job, if fail { b"\\\\new\0!offline\0" } else { b"\0" });
            let (paths, err) = tab.poll().unwrap();
            assert_eq!(err.is_some(), fail);
            assert_eq!(paths.len(), usize::from(fail));
            if fail {
                assert_eq!(paths[0], Path::new(r"\\old"));
            }
        }
    }

    #[test]
    fn offline_is_an_empty_root_not_an_empty_server() {
        for code in [0x800704c6u32, 0x800704cf] {
            assert!(disconnected_root(Path::new(NETWORK), code as i32));
            assert!(!disconnected_root(Path::new(r"\\PC"), code as i32));
        }
        assert!(!disconnected_root(Path::new(NETWORK), 0x80070005u32 as i32));
    }
}
