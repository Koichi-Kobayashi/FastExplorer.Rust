//! 通常版と GPUI 版のウィンドウ間で共用するローカル通信。
//! ウィンドウメッセージには PID と一回限りの番号だけを渡し、データはパイプで渡す。
use super::window_identity;
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{
        ffi::OsStringExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::PathBuf,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::{Pipes::*, Threading::*},
        UI::WindowsAndMessaging::*,
    },
    core::{HRESULT, HSTRING, PWSTR},
};

pub(crate) const REQUEST: u32 = WM_APP + 0x4fd;
const MAX: usize = 1024 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Peer {
    pub number: usize,
    pub(super) hwnd: isize,
    pid: u32,
}

fn process(hwnd: HWND) -> u32 {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut id)) };
    id
}

pub(crate) fn targets() -> Vec<Peer> {
    let mut peers = window_identity::windows()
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
fn verify(pid: u32) -> io::Result<()> {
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

fn check_size(size: usize) -> io::Result<()> {
    if (1..=MAX).contains(&size) {
        Ok(())
    } else {
        Err(io::ErrorKind::InvalidData.into())
    }
}

pub(crate) fn send(peer: Peer, data: &[u8]) -> io::Result<()> {
    transfer(peer, data, false).map(|_| ())
}

// 通常版でドロップ先がタブ領域外と明示された場合だけ Ok(false) を返す。
pub(super) fn transfer(peer: Peer, data: &[u8], drop_at_point: bool) -> io::Result<bool> {
    check_size(data.len())?;
    // メニュー表示後にウィンドウや設定先が変わっていないことを再確認する。
    if !targets().contains(&peer) {
        return Err(io::ErrorKind::NotFound.into());
    }
    let hwnd = HWND(peer.hwnd as *mut _);
    verify(peer.pid)?;
    let token = windows::core::GUID::new()?.to_u128() as u64;
    let pid = std::process::id();
    let path = name(pid, peer.pid, token);
    serve(&path, peer.pid, data, drop_at_point, || {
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
    bytes: &[u8],
    drop_at_point: bool,
    notify: impl FnOnce() -> io::Result<()>,
) -> io::Result<bool> {
    check_size(bytes.len())?;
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
        if start.elapsed() > CONNECT_TIMEOUT {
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
    pipe.write_all(bytes)?;
    // 相手が初回の描画を終えてからだけ成功を返す。応答がなければ元タブを残す。
    loop {
        let mut ready = 0;
        unsafe { PeekNamedPipe(handle, None, 0, None, Some(&mut ready), None)? };
        if ready != 0 {
            let mut reply = [0];
            pipe.read_exact(&mut reply)?;
            return match reply {
                [1] => Ok(true),
                [2] if drop_at_point => Ok(false),
                _ => Err(io::Error::other("移動先で一覧を表示できませんでした")),
            };
        }
        if start.elapsed() > TIMEOUT {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

pub(crate) fn receive(sender: u32, token: u64) -> io::Result<(Vec<u8>, File)> {
    // 登録先は実行ファイルと設定ディレクトリごとに分けている。
    if !targets().iter().any(|peer| peer.pid == sender) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let path = name(sender, std::process::id(), token);
    read_packet(&path, sender)
}

// 長さだけ届いた状態で相手が停止しても受信ワーカーを残さない。
// サーバーは長さと本文の合計を格納できるバッファーを確保している。
fn read_ready(pipe: &mut File, dst: &mut [u8], start: Instant) -> io::Result<()> {
    let handle = HANDLE(pipe.as_raw_handle());
    loop {
        let mut ready = 0;
        unsafe { PeekNamedPipe(handle, None, 0, None, Some(&mut ready), None)? };
        if ready as usize >= dst.len() {
            return pipe.read_exact(dst);
        }
        if start.elapsed() > CONNECT_TIMEOUT {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn read_packet(path: &str, pid: u32) -> io::Result<(Vec<u8>, File)> {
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
    let start = Instant::now();
    let mut size = [0; 4];
    read_ready(&mut pipe, &mut size, start)?;
    let size = u32::from_le_bytes(size) as usize;
    check_size(size)?;
    let mut buf = vec![0; size];
    read_ready(&mut pipe, &mut buf, start)?;
    Ok((buf, pipe))
}

// 実際のプロセスやセッションを変更せず、同じテストプロセスの別スレッドで
// パイプの両端を接続する。実運用では必ず targets() で別プロセスに限定する。
#[cfg(test)]
pub(super) fn round_trip(
    bytes: &[u8],
    drop_at_point: bool,
    on_receive: impl FnOnce(Vec<u8>, File) + Send + 'static,
) -> io::Result<bool> {
    let pid = std::process::id();
    let path = name(pid, pid, windows::core::GUID::new()?.to_u128() as u64);
    let (tx, rx) = std::sync::mpsc::channel();
    let other = path.clone();
    let reader = std::thread::spawn(move || {
        rx.recv_timeout(CONNECT_TIMEOUT).unwrap();
        let (bytes, pipe) = read_packet(&other, pid).unwrap();
        on_receive(bytes, pipe);
    });
    let result = serve(&path, pid, bytes, drop_at_point, || {
        tx.send(()).unwrap();
        Ok(())
    });
    reader.join().unwrap();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_size_message_requires_an_explicit_reply() {
        let data = vec![0x5a; MAX];
        let accepted = round_trip(&data, false, |received, mut pipe| {
            assert_eq!(received.len(), MAX);
            assert!(received.iter().all(|b| *b == 0x5a));
            pipe.write_all(&[1]).unwrap();
        });
        assert!(matches!(accepted, Ok(true)), "{accepted:?}");
        // データを受け取っても、応答前に相手のウィンドウが閉じたら送信は失敗。
        let closed = round_trip(b"one tab", false, |received, _pipe| {
            assert_eq!(received, b"one tab");
        });
        assert!(closed.is_err());
    }

    #[test]
    fn empty_and_oversized_payloads_are_rejected_before_connecting() {
        assert!(check_size(0).is_err());
        assert!(check_size(1).is_ok());
        assert!(check_size(MAX).is_ok());
        assert!(check_size(MAX + 1).is_err());
        for size in [0, MAX + 1] {
            let result = serve("", 0, &vec![0; size], false, || panic!("通知不要"));
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
        }
    }

    #[test]
    fn refuses_self_as_a_remote_peer() {
        let pid = std::process::id();
        let peer = Peer {
            number: 1,
            hwnd: 0,
            pid,
        };
        assert!(send(peer, b"test").is_err());
        assert!(receive(pid, 1).is_err());
    }
}
