//! 既存ウィンドウへの転送専用。ウィンドウメッセージには番号だけを載せる。
//! 一覧の状態は同じ実行ファイルと確認したプロセス同士で、一回限りのローカルパイプを通す。
use super::{MAX, Session, decode};
use crate::desktop::identity;
use std::{
    cell::Cell,
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{
        ffi::OsStringExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::{Pipes::*, Threading::*},
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::{HRESULT, HSTRING, PWSTR},
};

const REQUEST: u32 = WM_APP + 0x4fd;
const TIMEOUT: Duration = Duration::from_secs(30);
// 通常の転送はこれまで通り、選択タブ番号から始まるテキスト。ドロップ時だけ
// この識別子と符号付きの画面座標を先頭に付け、全体を従来の上限内に収める。
const DROP_PREFIX: &[u8] = b"drop\0";
type Received = (Session, Option<POINT>, File);

#[derive(Clone, Copy)]
pub struct Peer {
    pub number: usize,
    hwnd: isize,
    pid: u32,
}

fn process(hwnd: HWND) -> u32 {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut id)) };
    id
}

pub fn targets() -> Vec<Peer> {
    let mut peers = identity::windows()
        .into_iter()
        .filter_map(|(hwnd, number)| {
            let pid = process(hwnd);
            (pid != 0 && pid != std::process::id() && unsafe { IsWindowVisible(hwnd) }.as_bool())
                .then_some(Peer {
                    number,
                    hwnd: hwnd.0 as isize,
                    pid,
                })
        })
        .collect::<Vec<_>>();
    peers.sort_by_key(|peer| peer.number);
    peers
}

// ユーザーが選んだウィンドウが既に閉じられ、別のアプリが同じ番号を使っていないか調べる。
pub(crate) fn verify(pid: u32) -> io::Result<()> {
    let mut path = vec![0u16; 32768];
    let mut len = path.len() as u32;
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)?;
        let _owner = OwnedHandle::from_raw_handle(handle.0);
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(path.as_mut_ptr()),
            &mut len,
        )?;
    }
    let image = PathBuf::from(std::ffi::OsString::from_wide(&path[..len as usize]));
    if image != std::env::current_exe()? {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

fn name(sender: u32, receiver: u32, token: u64) -> String {
    format!(r"\\.\pipe\FastExplorer.Rust.tab.{sender}.{receiver}.{token}")
}

pub fn send(peer: Peer, session: Session) -> io::Result<()> {
    transfer(peer, &session, None).map(|_| ())
}

/// 新規ウィンドウを開いてよいのは、相手がいないか、タブ欄の外だと確認できたときだけ。
/// 応答が途切れた場合は既に取り込まれた可能性があるので、別の宛先へ再送しない。
pub fn drop_at(point: POINT, session: &Session) -> io::Result<bool> {
    // 子コントロール上に離した場合も、同じ設定先で登録された最上位ウィンドウを探す。
    let hit = unsafe { WindowFromPoint(point) };
    if hit.is_invalid() {
        return Ok(false);
    }
    let root = unsafe { GetAncestor(hit, GA_ROOT) };
    let Some(peer) = targets()
        .into_iter()
        .find(|peer| peer.hwnd == root.0 as isize)
    else {
        return Ok(false);
    };
    transfer(peer, session, Some(point))
}

fn transfer(peer: Peer, session: &Session, point: Option<POINT>) -> io::Result<bool> {
    let hwnd = HWND(peer.hwnd as *mut _);
    if process(hwnd) != peer.pid {
        return Err(io::ErrorKind::NotFound.into());
    }
    verify(peer.pid)?;
    let token = windows::core::GUID::new()?.to_u128() as u64;
    let pid = std::process::id();
    let path = name(pid, peer.pid, token);
    serve(&path, peer.pid, session, point, || {
        unsafe {
            PostMessageW(
                Some(hwnd),
                REQUEST,
                WPARAM(pid as usize),
                LPARAM(token as isize),
            )?
        };
        Ok(())
    })
}

fn serve(
    path: &str,
    pid: u32,
    session: &Session,
    point: Option<POINT>,
    notify: impl FnOnce() -> io::Result<()>,
) -> io::Result<bool> {
    let mut bytes = Vec::new();
    if let Some(point) = point {
        bytes.extend_from_slice(DROP_PREFIX);
        bytes.extend_from_slice(&point.x.to_le_bytes());
        bytes.extend_from_slice(&point.y.to_le_bytes());
    }
    session.write_to(&mut bytes)?;
    if bytes.len() as u64 > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let handle = unsafe {
        CreateNamedPipeW(
            &HSTRING::from(path),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            bytes.len() as u32 + 4,
            1,
            0,
            None,
        )
    };
    if handle.is_invalid() {
        return Err(io::Error::last_os_error());
    }
    // File が唯一の所有者。エラーやタイムアウトでもハンドルを解放する。
    let mut pipe = unsafe { File::from_raw_handle(handle.0) };
    let start = Instant::now();
    notify()?;
    loop {
        match unsafe { ConnectNamedPipe(handle, None) } {
            Err(e) if e.code() == HRESULT::from_win32(ERROR_PIPE_CONNECTED.0) => break,
            Err(e) if e.code() != HRESULT::from_win32(ERROR_PIPE_LISTENING.0) => {
                return Err(e.into());
            }
            _ => {}
        }
        if start.elapsed() > Duration::from_secs(4) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut client = 0;
    unsafe { GetNamedPipeClientProcessId(handle, &mut client)? };
    if client != pid {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    pipe.write_all(&(bytes.len() as u32).to_le_bytes())?;
    pipe.write_all(&bytes)?;
    // 相手が初回の描画を終えてからだけ成功を返す。応答がなければ元タブを残す。
    loop {
        let mut ready = 0;
        unsafe { PeekNamedPipe(handle, None, 0, None, Some(&mut ready), None)? };
        if ready != 0 {
            let mut reply = [0];
            pipe.read_exact(&mut reply)?;
            return match reply {
                [1] => Ok(true),
                [2] if point.is_some() => Ok(false),
                _ => Err(io::Error::other("移動先で一覧を表示できませんでした")),
            };
        }
        if start.elapsed() > TIMEOUT {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

fn decode_request(data: &[u8]) -> io::Result<(Session, Option<POINT>)> {
    let Some(mut rest) = data.strip_prefix(DROP_PREFIX) else {
        return Ok((decode(data)?, None));
    };
    let mut coordinate = [0; 4];
    rest.read_exact(&mut coordinate)?;
    let x = i32::from_le_bytes(coordinate);
    rest.read_exact(&mut coordinate)?;
    let y = i32::from_le_bytes(coordinate);
    Ok((decode(rest)?, Some(POINT { x, y })))
}

fn receive(path: &str, pid: u32) -> io::Result<Received> {
    let mut pipe = OpenOptions::new()
        .read(true)
        .write(true)
        .security_qos_flags(SECURITY_IDENTIFICATION.0)
        .open(path)?;
    let mut server = 0;
    unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &mut server)? };
    if server != pid {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    verify(server)?;
    let mut size = [0; 4];
    pipe.read_exact(&mut size)?;
    let size = u32::from_le_bytes(size) as usize;
    if size as u64 > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut buf = vec![0; size];
    pipe.read_exact(&mut buf)?;
    let (session, point) = decode_request(&buf)?;
    Ok((session, point, pipe))
}

// Win32 のコールバックから直接タブを変更しない。次の描画で一件だけ受け取る。
thread_local! { static PENDING: Cell<Option<(u32,u64)>> = const {Cell::new(None)}; }
unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if msg == REQUEST && unsafe { IsWindowVisible(hwnd) }.as_bool() {
        PENDING.set(Some((w.0 as u32, l.0 as u64)));
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
        }
        return LRESULT(0);
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

#[derive(Default)]
pub struct Inbox {
    owner: Option<HWND>,
    reading: Option<mpsc::Receiver<Received>>,
}

impl Inbox {
    pub fn poll(&mut self, hwnd: HWND, ctx: &eframe::egui::Context) -> Option<Received> {
        if self.owner.is_none()
            && unsafe { SetWindowSubclass(hwnd, Some(callback), REQUEST as usize, 0) }.as_bool()
        {
            self.owner = Some(hwnd);
        }
        if let Some(rx) = &self.reading {
            let result = rx.try_recv();
            if !matches!(result, Err(mpsc::TryRecvError::Empty)) {
                self.reading = None;
            }
            return result.ok();
        }
        let (sender, token) = PENDING.take()?;
        if !targets().iter().any(|p| p.pid == sender) {
            return None;
        }
        let (tx, rx) = mpsc::sync_channel(1);
        let ctx = ctx.clone();
        std::thread::Builder::new()
            .spawn(move || {
                let path = name(sender, std::process::id(), token);
                if let Ok(tab) = receive(&path, sender) {
                    let _ = tx.send(tab);
                }
                drop(tx);
                ctx.request_repaint();
            })
            .ok()?;
        self.reading = Some(rx);
        None
    }
}
impl Drop for Inbox {
    fn drop(&mut self) {
        if let Some(hwnd) = self.owner {
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(callback), REQUEST as usize);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_acknowledged_transfers_succeed() -> io::Result<()> {
        let drop = Some(POINT { x: -2345, y: -67 });
        for (point, reply, expected) in [
            (None, 1, Some(true)),
            (None, 0, None),
            (None, 2, None),
            (drop, 1, Some(true)),
            (drop, 2, Some(false)),
            (drop, 0, None),
            (drop, 3, None),
        ] {
            let pid = std::process::id();
            let path = name(pid, pid, windows::core::GUID::new()?.to_u128() as u64);
            let session = decode("0 false true\n-\n0\tfalse\t13\t\t資料😀\n".as_bytes())?;
            let (tx, rx) = mpsc::channel();
            let other = path.clone();
            let reader = std::thread::spawn(move || {
                rx.recv_timeout(Duration::from_secs(3)).unwrap();
                let (session, received, mut pipe) = receive(&other, pid).unwrap();
                assert_eq!(session.tabs[0].filter, "資料😀");
                assert_eq!(received, point);
                pipe.write_all(&[reply]).unwrap();
            });
            let result = serve(&path, pid, &session, point, || {
                tx.send(()).unwrap();
                Ok(())
            });
            reader.join().unwrap();
            assert_eq!(result.ok(), expected);
        }
        Ok(())
    }

    #[test]
    fn drop_needs_two_complete_coordinates_and_one_valid_tab() {
        let mut bytes = DROP_PREFIX.to_vec();
        bytes.extend_from_slice(&i32::MIN.to_le_bytes());
        assert!(decode_request(&bytes).is_err());
        bytes.extend_from_slice(&i32::MAX.to_le_bytes());
        assert!(decode_request(&bytes).is_err());
        bytes.extend_from_slice(b"0 false true\n-\n0\tfalse\t13\t\t\n");
        let (_, point) = decode_request(&bytes).unwrap();
        assert_eq!(point.map(|p| (p.x, p.y)), Some((i32::MIN, i32::MAX)));
        bytes.extend_from_slice(b"0\tfalse\t13\t\t\n");
        assert!(decode_request(&bytes).is_err());
    }
}
