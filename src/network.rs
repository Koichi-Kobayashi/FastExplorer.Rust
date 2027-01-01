//! Windows Shellのネットワーク一覧。ユーザーが開いたときだけ子プロセスで取得する。
use fast_explorer::{
    navigation::{Virtual, virtual_place},
    shell::{self, NetworkCategory, NetworkItem},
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

pub(crate) const TIMEOUT: Duration = Duration::from_secs(45);
const CACHE: Duration = Duration::from_secs(15);
pub const ARG: &str = "--network-worker";
const LIMIT: usize = 8 * 1024 * 1024;
const INVALID: &str = "ネットワークの検索結果を確認できませんでした。";
pub(crate) const OFFLINE_NOTE: &str =
    "ネットワークに接続されていません。接続後に再試行してください。";
const TIMEOUT_NOTE: &str = "検索がタイムアウトしました。接続を確認してF5で更新してください。";

// 同じ実行ファイルの子プロセスとやり取りする。表示名に改行や区切り文字が
// 含まれても、機器の識別子とは別の項目として扱えるよう1件ずつJSONにする。
const KINDS: &[NetworkCategory] = &[
    NetworkCategory::Computer,
    NetworkCategory::Scanner,
    NetworkCategory::Printer,
    NetworkCategory::Other,
    NetworkCategory::Multifunction,
    NetworkCategory::Share,
];

fn encode(item: &NetworkItem) -> io::Result<String> {
    let kind = KINDS
        .iter()
        .position(|k| *k == item.category)
        .ok_or(io::ErrorKind::InvalidData)?;
    Ok(serde_json::to_string(&(kind, &item.path, &item.name))?)
}

fn decode(folder: &Path, line: &str) -> Result<NetworkItem, Failure> {
    let (kind, path, name): (usize, PathBuf, String) =
        serde_json::from_str(line).map_err(|_| INVALID)?;
    let item = NetworkItem {
        path,
        name,
        category: *KINDS.get(kind).ok_or(INVALID)?,
    };
    if !item.is_valid_for(folder) {
        return Err(INVALID.into());
    }
    Ok(item)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    Heading(NetworkCategory),
    Entry(NetworkItem),
}

impl Row {
    pub fn category(&self) -> NetworkCategory {
        match self {
            Self::Heading(category) => *category,
            Self::Entry(item) => item.category,
        }
    }

    fn item(&self) -> Option<&NetworkItem> {
        match self {
            Self::Entry(item) => Some(item),
            Self::Heading(_) => None,
        }
    }
}

// 表示名が同じでもスキャナーとプリンターは別の機能。識別子で重複を除き、
// 一覧を受け取った時点でだけ見出しを含めた仮想スクロール用の行を作る。
fn grouped(items: BTreeMap<String, NetworkItem>) -> Arc<[Row]> {
    let mut items: Vec<_> = items.into_values().collect();
    items.sort_by_cached_key(|item| (item.category, item.name.to_lowercase()));
    let mut rows = Vec::with_capacity(items.len());
    let mut previous = None;
    for item in items {
        if previous != Some(item.category) && item.category != NetworkCategory::Share {
            rows.push(Row::Heading(item.category));
        }
        previous = Some(item.category);
        rows.push(Row::Entry(item));
    }
    rows.into()
}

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

// UNC の区切りを正規化する規則は Shell 固有の解析名には適用しない。
// 同じ機器名でも「/」と「\」や末尾の「/」だけ違う別の機能を失わないようにする。
fn item_key(item: &NetworkItem) -> String {
    if item.is_device() {
        item.path.to_string_lossy().to_lowercase()
    } else {
        key(&item.path)
    }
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
    let result = shell::visit_network_entries(
        folder,
        || false,
        |item| {
            send(&encode(&item)?)?;
            Ok(())
        },
    );
    match result {
        // WPF版と同様にルートは空のまま開ける。「未検出」と「切断」は別に伝える。
        Err(e) if disconnected_root(folder, e.code().0) => send("~"),
        Err(e) => send(&format!("!{e}")),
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

// 空の行は正常終了、! はShellからのエラー。完全な行と列挙対象の直下だけを採用する。
fn receive(job: &Request, input: impl Read) -> Result<(), Failure> {
    let mut reader = BufReader::new(input.take((LIMIT + 1) as u64));
    let mut line = Vec::new();
    let mut count = 0;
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
        if name == "~" {
            // 特定サーバーのエラーは「空の共有一覧」に置き換えない。
            if virtual_place(&job.folder) != Some(Virtual::Network)
                || !reader.fill_buf()?.is_empty()
            {
                return Err(INVALID.into());
            }
            return Err(OFFLINE_NOTE.into());
        }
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
        let item = decode(&job.folder, name)?;
        let mut rows = job.rows.lock().unwrap_or_else(|e| e.into_inner());
        if job.start.elapsed() >= TIMEOUT {
            return Err(TIMEOUT_NOTE.into());
        }
        rows.entry(item_key(&item)).or_insert(item);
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
    rows: Arc<[Row]>,
    error: Option<Failure>,
}

struct Request {
    folder: PathBuf,
    key: String,
    start: Instant,
    rows: Mutex<BTreeMap<String, NetworkItem>>,
    result: OnceLock<Listing>,
}

// 同じ場所を見ている別のタブからも実行中の要求を共用できる。
static REQUESTS: Mutex<Vec<Arc<Request>>> = Mutex::new(Vec::new());

// 同じ要求は REQUESTS で共有し、ワーカーは最大2本だけ作る。キュー内で
// タブと共有キャッシュの両方から外れた要求は、待ち行列だけでは延命しない。
#[derive(Default)]
struct Queue {
    workers: usize,
    waiting: std::collections::VecDeque<std::sync::Weak<Request>>,
}

static QUEUE: std::sync::LazyLock<Mutex<Queue>> = std::sync::LazyLock::new(Mutex::default);

impl Queue {
    fn next(&mut self) -> Option<Arc<Request>> {
        while let Some(weak) = self.waiting.pop_front() {
            if let Some(job) = weak.upgrade() {
                if job.start.elapsed() >= TIMEOUT {
                    job.finish(Err(TIMEOUT_NOTE.into()));
                } else if job.result.get().is_none() {
                    return Some(job);
                }
            }
        }
        self.workers -= 1;
        None
    }

    fn submit(&mut self, job: &Arc<Request>) -> bool {
        self.waiting.retain(|r| r.strong_count() > 0);
        if self.waiting.len() >= 16 {
            job.finish(Err(
                "他のネットワーク検索が進行中です。しばらく待って更新してください。".into(),
            ));
            return false;
        }
        self.waiting.push_back(Arc::downgrade(job));
        if self.workers >= 2 {
            return false;
        }
        self.workers += 1;
        true
    }
}

fn schedule(job: &Arc<Request>) {
    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    if !queue.submit(job) {
        return;
    }
    if let Err(error) = std::thread::Builder::new()
        .name("shell-network".into())
        .spawn(|| {
            loop {
                let next = QUEUE.lock().unwrap_or_else(|e| e.into_inner()).next();
                let Some(source) = next else { break };
                // 列挙中のI/Oはキューやキャッシュのロックを保持しない。
                source.finish(query(&source));
            }
        })
    {
        queue.workers -= 1;
        queue.waiting.pop_back();
        job.finish(Err(error.into()));
    }
}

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
            let rows = if error.as_ref().is_none_or(|e| e.0 == TIMEOUT_NOTE) {
                grouped(rows)
            } else {
                Arc::default()
            };
            Listing { at, rows, error }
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
    opening: Opening,
    // 過去の表示はこのタブだけに属する。部分結果を成功キャッシュへ混ぜない。
    previous: Option<Arc<[Row]>>,
    merged: bool,
}

#[derive(Default)]
enum Opening {
    #[default]
    Ready,
    Waiting(Instant, crate::worker::Task),
    Failed(Failure),
}

impl Drop for Opening {
    fn drop(&mut self) {
        // F5や別の場所への移動で古くなった機器を、遅れて起動しない。
        if let Self::Waiting(_, task) = self {
            task.cancel();
        }
    }
}

impl Browser {
    #[cfg(test)]
    pub(crate) fn simulated_server(folder: &Path, error: Option<&'static str>) -> Self {
        let job = Arc::new(Request::new(folder));
        job.finish(error.map_or(Ok(()), |e| Err(e.into())));
        Self {
            job,
            opening: Opening::Ready,
            previous: None,
            merged: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn simulated_shared(folder: &Path) -> ([Self; 2], impl FnOnce()) {
        let job = Arc::new(Request::new(folder));
        let tabs = std::array::from_fn(|_| Self {
            job: job.clone(),
            opening: Opening::Ready,
            previous: None,
            merged: false,
        });
        (tabs, move || {
            job.finish(Ok(()));
        })
    }

    pub fn open(folder: &Path, refresh: bool, previous: Option<&mut Self>) -> Self {
        let mut cache = REQUESTS.lock().unwrap_or_else(|err| err.into_inner());
        let name = key(folder);
        let previous = previous
            .filter(|browser| refresh && browser.job.key == name)
            .and_then(|browser| {
                // 更新待ちの間も元の一覧を表示し、取り消した場合はそのまま使う。
                browser.opening = Opening::Ready;
                browser
                    .previous
                    .clone()
                    .or_else(|| browser.job.result.get().map(|r| r.rows.clone()))
            });
        if let Some(job) = cached(&mut cache, Instant::now(), &name, refresh) {
            return Self {
                job,
                opening: Opening::Ready,
                previous,
                merged: false,
            };
        }
        let job = Arc::new(Request::new(folder));
        if cache.len() >= 16
            && let Some(i) = cache.iter().position(|r| r.result.get().is_some())
        {
            cache.remove(i);
        }
        cache.push(job.clone());
        schedule(&job);
        Self {
            job,
            opening: Opening::Ready,
            previous,
            merged: false,
        }
    }

    pub fn activate(&mut self, target: NetworkItem, tab: u64, workers: &crate::worker::Workers) {
        use crate::app::Message;
        if matches!(self.opening, Opening::Waiting(..))
            || !target.is_device()
            || !self.poll().is_some_and(|(rows, _)| {
                rows.iter()
                    .filter_map(Row::item)
                    .any(|item| item == &target)
            })
        {
            return;
        }
        let start = Instant::now();
        // 専用の低速処理キューを使う。応答待ちの間も通常のファイル操作を止めない。
        workers.ctx().request_repaint_after(TIMEOUT);
        self.opening = Opening::Waiting(
            start,
            workers.submit_home(
                move |task| {
                    let status = shell::open_network_device(&target, || {
                        task.is_cancelled() || start.elapsed() >= TIMEOUT
                    })
                    .map_err(|e| e.to_string());
                    Message::NetworkOpened(tab, start, status)
                },
                Message::NetworkOpened(tab, start, Err(String::new())),
            ),
        );
    }

    pub fn opened(&mut self, start: Instant, result: Result<(), String>) {
        if matches!(self.opening, Opening::Waiting(expected, _) if expected == start) {
            self.opening = match result {
                Ok(()) => Opening::Ready,
                Err(error) => {
                    Opening::Failed(Failure("ネットワーク機器を開けませんでした。", error))
                }
            };
        }
    }

    pub fn activation_status(&mut self) -> Option<String> {
        match &self.opening {
            Opening::Ready => None,
            Opening::Failed(failure) => Some(failure.text()),
            Opening::Waiting(when, _) if when.elapsed() >= TIMEOUT => {
                self.opening = Opening::Failed(TIMEOUT_NOTE.into());
                Some(crate::language::tr(TIMEOUT_NOTE).into())
            }
            Opening::Waiting(..) => {
                Some(crate::language::tr("ネットワーク機器を開いています…").into())
            }
        }
    }

    pub(crate) fn disconnected(&self) -> bool {
        self.job.result.get().is_some_and(|done| {
            done.error
                .as_ref()
                .is_some_and(|error| error.0 == OFFLINE_NOTE)
        })
    }

    pub fn poll(&mut self) -> Option<(&[Row], Option<String>)> {
        let job = &self.job;
        let done = job.result.get().or_else(|| {
            (job.start.elapsed() >= TIMEOUT).then(|| job.finish(Err(TIMEOUT_NOTE.into())))
        })?;
        let Some(error) = &done.error else {
            self.previous = None;
            return Some((&done.rows, None));
        };
        if error.0 == OFFLINE_NOTE {
            // 更新前の機器を接続中として操作できないようにする。再検索はキャッシュしない。
            self.previous = None;
            return Some((&[], Some(error.text())));
        }
        if !self.merged
            && let Some(old) = &self.previous
            && !done.rows.is_empty()
        {
            let mut all = BTreeMap::new();
            for item in old.iter().chain(done.rows.iter()).filter_map(Row::item) {
                all.insert(item_key(item), item.clone());
            }
            self.previous = Some(grouped(all));
            self.merged = true;
        }
        Some((
            self.previous.as_deref().unwrap_or(&done.rows),
            Some(error.text()),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_workers_service_waiting_requests_in_order_and_skip_expired_requests() {
        let mut queue = Queue::default();
        let new = || Request::new(Path::new(NETWORK));
        let a = Arc::new(new());
        let b = Arc::new(new());
        assert!(queue.submit(&a));
        assert!(queue.submit(&b));
        assert!(Arc::ptr_eq(&queue.next().unwrap(), &a));
        assert!(Arc::ptr_eq(&queue.next().unwrap(), &b));
        let mut expired = new();
        expired.start = Instant::now() - TIMEOUT;
        let expired = Arc::new(expired);
        let c = Arc::new(new());
        assert!(!queue.submit(&expired));
        assert!(!queue.submit(&c));
        assert!(Arc::ptr_eq(&queue.next().unwrap(), &c));
        assert!(expired.result.get().unwrap().error.is_some());
        assert!(queue.next().is_none());
        assert!(queue.next().is_none());
        assert_eq!(queue.workers, 0);
    }
    use fast_explorer::navigation::NETWORK;

    fn begin(path: &str) -> Browser {
        Browser {
            job: Arc::new(Request::new(Path::new(path))),
            opening: Opening::Ready,
            previous: None,
            merged: false,
        }
    }

    fn complete(job: &Request, bytes: &[u8]) {
        job.finish(receive(job, bytes));
    }

    #[test]
    fn waiting_device_expires_and_ignores_late_results_without_touching_other_tabs() {
        let mut tab = begin(NETWORK);
        let task = crate::worker::Task::default();
        let start = Instant::now() - TIMEOUT;
        tab.opening = Opening::Waiting(start, task.clone());
        assert_eq!(tab.activation_status().as_deref(), Some(TIMEOUT_NOTE));
        assert!(task.is_cancelled());
        tab.opened(start, Ok(()));
        assert_eq!(tab.activation_status().as_deref(), Some(TIMEOUT_NOTE));
        let fresh = Instant::now();
        tab.opening = Opening::Waiting(fresh, crate::worker::Task::default());
        tab.opened(start, Err("late".into()));
        assert!(matches!(tab.opening, Opening::Waiting(..)));
        tab.opened(fresh, Ok(()));
        assert!(tab.activation_status().is_none());
        let other = crate::worker::Task::default();
        tab.opening = Opening::Waiting(fresh, other.clone());
        drop(tab);
        assert!(other.is_cancelled());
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

    fn entry(path: &str, category: NetworkCategory) -> NetworkItem {
        NetworkItem {
            path: path.into(),
            name: path.into(),
            category,
        }
    }

    fn stream(items: &[NetworkItem]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for item in items {
            bytes.extend_from_slice(encode(item).unwrap().as_bytes());
            bytes.push(0);
        }
        bytes.push(0);
        bytes
    }

    fn paths(rows: &[Row]) -> Vec<&Path> {
        rows.iter()
            .filter_map(Row::item)
            .map(|i| i.path.as_path())
            .collect()
    }

    #[test]
    fn network_worker_accepts_only_direct_shares_on_the_expected_pc() {
        use NetworkCategory::{Computer, Share};
        let folder = r"\\Example";
        let mut root = begin(NETWORK);
        complete(
            &root.job,
            &stream(&[entry(folder, Computer), entry(r"\\example", Computer)]),
        );
        assert_eq!(paths(root.poll().unwrap().0), [Path::new(folder)]);
        let data = stream(&[entry(r"\\example\共有😀", Share)]);
        let mut browser = begin(folder);
        complete(&browser.job, &data);
        assert_eq!(
            paths(browser.poll().unwrap().0),
            [Path::new(r"\\example\共有😀")]
        );
        assert!(receive(&begin(NETWORK).job, data.as_slice()).is_err());
        for bad in [
            r"\\Example\..\file",
            r"\\Other\test",
            r"C:\local",
            "uuid:scanner",
        ] {
            assert!(receive(&begin(folder).job, stream(&[entry(bad, Share)]).as_slice()).is_err());
        }
        for bad in [
            &data[..data.len() - 1],
            &data[..data.len() - 2],
            b"!\0",
            b"\0extra",
            b"[\xff]\0\0",
            b"[99,\"x\",\"y\"]\0\0",
        ] {
            assert!(receive(&begin(folder).job, bad).is_err());
        }
        assert!(receive(&begin(r"C:\local").job, &b"\0"[..]).is_err());
    }

    #[test]
    fn same_display_name_keeps_each_shell_function_and_only_one_group_heading() {
        use NetworkCategory::{Printer, Scanner};
        let mut root = begin(NETWORK);
        let mut items = [
            entry("uuid:scanner", Scanner),
            entry("uuid:printer", Printer),
            entry("uuid:printer-2", Printer),
        ];
        for item in &mut items {
            item.name = "複合機 | \"テスト\"".into();
        }
        let data = stream(&items);
        complete(&root.job, &data);
        let (rows, error) = root.poll().unwrap();
        assert!(error.is_none());
        assert_eq!(
            rows,
            [
                Row::Heading(Scanner),
                Row::Entry(items[0].clone()),
                Row::Heading(Printer),
                Row::Entry(items[1].clone()),
                Row::Entry(items[2].clone())
            ]
        );
        assert!(receive(&begin(r"\\pc").job, &data[..]).is_err());
        for path in [
            r"C:\file.exe",
            "shell:RecycleBinFolder",
            r"\\server\share\file",
            "uuid:bad\0id",
        ] {
            assert!(
                receive(
                    &begin(NETWORK).job,
                    stream(&[entry(path, Printer)]).as_slice()
                )
                .is_err()
            );
        }
    }

    #[test]
    fn device_identifiers_preserve_separators_and_skip_unknown_providers() {
        use NetworkCategory::Printer;
        let mut root = begin(NETWORK);
        let ids = [
            "uuid:one",
            "UUID:one",
            "uuid:one/",
            "urn:test/print",
            r"urn:test\print",
            r"SWD\DAFUPnPProvider\device",
            r"\\?\SWD#PRINTENUM#device",
            r"shell:::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}\uuid:device",
        ];
        let items = ids.map(|id| entry(id, Printer));
        complete(&root.job, &stream(&items));
        let (rows, error) = root.poll().unwrap();
        assert!(error.is_none());
        let received: Vec<_> = rows
            .iter()
            .filter_map(Row::item)
            .map(|item| item.path.to_str().unwrap())
            .collect();
        assert_eq!(received.len(), ids.len() - 1);
        for id in ids.into_iter().filter(|v| *v != "UUID:one") {
            assert!(received.contains(&id));
        }
        for other in ["other:printer", "https://example.invalid/", r"C:\tool.exe"] {
            assert!(decode(Path::new(NETWORK), &encode(&entry(other, Printer)).unwrap()).is_err());
        }
    }

    #[test]
    fn timeout_keeps_only_complete_rows_and_does_not_cache_or_replace_them() {
        use NetworkCategory::Computer;
        let mut tab = begin(NETWORK);
        tab.previous = Some(Arc::from([
            Row::Heading(Computer),
            Row::Entry(entry(r"\\old", Computer)),
            Row::Entry(entry(r"\\pc", Computer)),
        ]));
        let job = Arc::get_mut(&mut tab.job).unwrap();
        let mut data = stream(&[entry(r"\\PC", Computer), entry(r"\\new", Computer)]);
        data.pop();
        data.extend_from_slice(b"partial");
        assert!(receive(job, &data[..]).is_err());
        job.start = Instant::now() - TIMEOUT;
        let (rows, error) = tab.poll().unwrap();
        assert_eq!(
            paths(rows),
            [Path::new(r"\\new"), Path::new(r"\\old"), Path::new(r"\\PC")]
        );
        assert_eq!(rows.len(), 4);
        assert!(error.is_some());
        let first = rows.as_ptr();
        tab.job.finish(Ok(()));
        assert_eq!(tab.poll().unwrap().0.as_ptr(), first);
        assert!(!tab.job.reusable(Instant::now()));
    }

    #[test]
    fn failed_refresh_keeps_previous_rows_but_success_replaces_them() {
        let mut tab = begin(NETWORK);
        let old = entry(r"\\old", NetworkCategory::Computer);
        tab.previous = Some(Arc::from([
            Row::Heading(old.category),
            Row::Entry(old.clone()),
        ]));
        let mut data = stream(&[entry(r"\\new", NetworkCategory::Computer)]);
        data.pop();
        data.extend_from_slice(b"!offline\0");
        complete(&tab.job, &data);
        let (rows, err) = tab.poll().unwrap();
        assert!(err.is_some());
        assert_eq!(paths(rows), [old.path.as_path()]);
        tab.job = Arc::new(Request::new(Path::new(NETWORK)));
        complete(&tab.job, b"\0");
        let (rows, err) = tab.poll().unwrap();
        assert!(err.is_none());
        assert!(rows.is_empty());
    }

    #[test]
    fn offline_root_discards_stale_devices_and_does_not_hide_server_failures() {
        let mut tab = begin(NETWORK);
        let old = entry(r"\\old", NetworkCategory::Computer);
        tab.previous = Some(Arc::from([Row::Entry(old)]));
        let mut data = stream(&[entry(r"\\new", NetworkCategory::Computer)]);
        data.pop();
        data.extend_from_slice(b"~\0");
        complete(&tab.job, &data);
        assert!(tab.disconnected());
        let (rows, note) = tab.poll().unwrap();
        assert!(rows.is_empty());
        assert_eq!(note.as_deref(), Some(crate::language::tr(OFFLINE_NOTE)));
        assert!(tab.previous.is_none() && !tab.job.reusable(Instant::now()));
        for (folder, marker) in [(r"\\PC", b"~\0".as_slice()), (NETWORK, b"~\0\0")] {
            let job = Request::new(Path::new(folder));
            assert_eq!(receive(&job, marker).unwrap_err().0, INVALID);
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
