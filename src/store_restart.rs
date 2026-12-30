//! Store 更新時に Windows が各プロセスに返す、一度だけ使える再開用の引数。
//! WPF の restart/*.json、通常の設定、言語変更用のパイプとは別に管理する。
use crate::{session::Session, window_transfer};
use std::{
    ffi::{OsStr, OsString},
    fs::{self, File},
    io::{self, Read, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::ERROR_SUCCESS,
        Storage::{
            FileSystem::{
                FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_DELETE_ON_CLOSE,
                FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
            },
            Packaging::Appx::GetCurrentPackageFamilyName,
        },
        System::{
            Com::CoCreateGuid,
            Recovery::{
                RESTART_NO_CRASH, RESTART_NO_HANG, RESTART_NO_REBOOT, RegisterApplicationRestart,
                UnregisterApplicationRestart,
            },
        },
    },
    core::{HSTRING, PWSTR},
};

const ARG: &str = "--rust-store-restart-v1";
const FAMILY: &str = "FastExplorerStudio.FastExplorer_gzfcetpznq84y";
const LIFETIME: Duration = Duration::from_secs(7 * 24 * 3600);
pub const INTERVAL: Duration = Duration::from_secs(15);

fn packaged() -> bool {
    let mut name = [0u16; 128];
    let mut length = name.len() as u32;
    // 成功した場合だけ、末尾の NUL を含めて実プロセスのパッケージ ID を比較する。
    let result =
        unsafe { GetCurrentPackageFamilyName(&mut length, Some(PWSTR(name.as_mut_ptr()))) };
    result == ERROR_SUCCESS
        && name
            .get(..length as usize)
            .is_some_and(|id| id.iter().copied().eq(FAMILY.encode_utf16().chain([0])))
        && [
            "FAST_EXPLORER_SETTINGS_DIR",
            "FAST_EXPLORER_METRICS",
            "FAST_EXPLORER_BENCHMARK",
        ]
        .iter()
        .all(|key| std::env::var_os(key).is_none())
}

fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn activation<'a>(
    arg: Option<&OsStr>,
    args: &'a [OsString],
    enabled: bool,
) -> io::Result<Option<&'a str>> {
    match arg.and_then(OsStr::to_str) {
        Some("--store-restart") => Err(io::ErrorKind::InvalidInput.into()),
        Some(ARG) => {
            let [id] = args else {
                return Err(io::ErrorKind::InvalidInput.into());
            };
            id.to_str()
                .filter(|id| enabled && valid_id(id))
                .map(Some)
                .ok_or_else(|| io::ErrorKind::InvalidInput.into())
        }
        _ => Ok(None),
    }
}

#[derive(PartialEq)]
struct Snapshot {
    session: Session,
    resident: bool,
    primary: bool,
}

struct Ticket {
    id: String,
    path: PathBuf,
    _lock: File,
}

impl Ticket {
    fn lock(dir: &Path, id: &str) -> io::Result<Self> {
        if !valid_id(id) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // 新規作成と排他を一度に行う。プロセス終了時は OS がこのロックだけを消す。
        let lock = File::options()
            .create_new(true)
            .write(true)
            .share_mode(0)
            .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
            .open(dir.join(format!("{id}.lock")))?;
        Ok(Self {
            id: id.into(),
            path: dir.join(format!("{id}.session")),
            _lock: lock,
        })
    }

    fn new(dir: &Path) -> io::Result<Self> {
        let guid = unsafe { CoCreateGuid() }.map_err(io::Error::other)?;
        let ticket = Self::lock(dir, &format!("{:032x}", guid.to_u128()))?;
        if ticket.path.try_exists()? {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        Ok(ticket)
    }

    fn read(&self) -> io::Result<Snapshot> {
        let mut file = File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ.0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(&self.path)?;
        let meta = file.metadata()?;
        if !meta.is_file()
            || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
            || !meta.modified()?.elapsed().is_ok_and(|age| age <= LIFETIME)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // 短く切れたセッションも拒否する。後続のサイズ制限・タブ検証は言語再起動と共通。
        let mut header = [0u8; 9];
        file.read_exact(&mut header)?;
        if header[0] > 1 || header[1..] != meta.len().to_le_bytes() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let (session, primary) = window_transfer::decode_restart(file)?;
        Ok(Snapshot {
            session,
            primary,
            resident: header[0] != 0,
        })
    }

    fn write(&self, state: &Snapshot) -> io::Result<()> {
        let mut body = format!("{}\n", state.primary).into_bytes();
        state.session.write_to(&mut body)?;
        window_transfer::decode_restart(&body[..])?;
        let mut file = tempfile::NamedTempFile::new_in(
            self.path.parent().ok_or(io::ErrorKind::InvalidInput)?,
        )?;
        file.write_all(&[u8::from(state.resident)])?;
        file.write_all(&(body.len() as u64 + 9).to_le_bytes())?;
        file.write_all(&body)?;
        file.as_file().sync_all()?;
        file.persist(&self.path).map_err(|e| e.error)?;
        Ok(())
    }

    fn register(&self) -> io::Result<()> {
        let command = HSTRING::from(format!("{ARG} {}", self.id));
        // WPF と同じく、更新時だけを対象にする (0x0b)。
        unsafe {
            RegisterApplicationRestart(
                &command,
                RESTART_NO_CRASH | RESTART_NO_HANG | RESTART_NO_REBOOT,
            )
        }
        .map_err(io::Error::other)
    }

    fn publish(
        &self,
        state: &Snapshot,
        old: &mut Option<Self>,
        register: impl FnOnce(&Self) -> io::Result<()>,
    ) -> io::Result<()> {
        self.write(state)?;
        register(self)?;
        // 新しい券の保存・登録が済むまでは再開元を手放さない。
        if let Some(previous) = old.as_ref() {
            fs::remove_file(&previous.path)?;
            *old = None;
        }
        Ok(())
    }
}

pub struct Restart {
    sender: Option<mpsc::Sender<Snapshot>>,
    worker: Option<thread::JoinHandle<Ticket>>,
    next: Instant,
    resume_tray: bool,
    was_primary: bool,
}

impl Restart {
    pub fn begin(arg: Option<&OsStr>) -> io::Result<(Option<Self>, Option<Session>)> {
        let enabled = packaged();
        let mut args = Vec::new();
        if arg == Some(OsStr::new(ARG)) {
            args.extend(std::env::args_os().skip(2).take(2));
        }
        let id = activation(arg, &args, enabled)?;
        if !enabled {
            return Ok((None, None));
        }
        match Self::start(id) {
            Ok((restart, session)) => Ok((Some(restart), session)),
            // 通常起動は阻害しない。再開に失敗したときだけ重複した既定窓を開かない。
            Err(_) if id.is_none() => Ok((None, None)),
            Err(e) => Err(e),
        }
    }

    fn start(id: Option<&str>) -> io::Result<(Self, Option<Session>)> {
        let dir = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or(io::ErrorKind::NotFound)?
            .join("FastExplorer.Rust")
            .join("store-restart-v1");
        fs::create_dir_all(&dir)?;
        if fs::symlink_metadata(&dir)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut old = id.map(|id| Ticket::lock(&dir, id)).transpose()?;
        let state = old.as_ref().map(Ticket::read).transpose()?;
        let ticket = Ticket::new(&dir)?;
        let (sender, receiver) = mpsc::channel::<Snapshot>();
        let worker = thread::Builder::new()
            .name("store-restart".into())
            .spawn(move || {
                let mut last = None;
                // トレイに入ったままでも、稼働中の窓の券は期限切れにしない。
                let renew = LIFETIME / 2;
                let mut written = Instant::now();
                loop {
                    let state = match receiver.recv_timeout(renew) {
                        Ok(state) => state,
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            let Some(state) = last.take() else { continue };
                            state
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    };
                    if last.as_ref() == Some(&state)
                        && written.elapsed() < renew
                        && ticket.path.is_file()
                    {
                        continue;
                    }
                    if ticket.publish(&state, &mut old, Ticket::register).is_ok() {
                        last = Some(state);
                        written = Instant::now();
                    }
                }
                ticket
            })?;
        let restart = Self {
            sender: Some(sender),
            worker: Some(worker),
            next: Instant::now(),
            resume_tray: state.as_ref().is_some_and(|s| s.resident),
            was_primary: state.as_ref().is_some_and(|s| s.primary),
        };
        Ok((restart, state.map(|s| s.session)))
    }

    pub fn take_resident(&mut self) -> bool {
        std::mem::take(&mut self.resume_tray)
    }

    pub fn due(&self) -> bool {
        Instant::now() >= self.next
    }

    pub fn checkpoint(&mut self, session: Session, resident: bool, primary: bool) {
        self.next = Instant::now() + INTERVAL;
        if let Some(sender) = &self.sender {
            let _ = sender.send(Snapshot {
                session,
                resident,
                primary: self.was_primary || primary,
            });
        }
    }
}

impl Drop for Restart {
    fn drop(&mut self) {
        self.sender.take();
        if let Some(worker) = self.worker.take()
            && let Ok(ticket) = worker.join()
            && !crate::view::title::ending_session()
        {
            // 明示的に閉じた窓は復旧させない。更新による終了は Windows に再開を任せる。
            let _ = unsafe { UnregisterApplicationRestart() };
            let _ = fs::remove_file(ticket.path);
        }
    }
}

#[cfg(test)]
mod tests;
