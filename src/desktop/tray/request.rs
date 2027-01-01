//! 起動元のメモリ内だけで保持する一度限りの要求。WM_APP に生ポインターを渡さない。
use crate::{
    interop::{file::invalid, resident::scope},
    window_transfer::peer,
};
use std::{
    cell::RefCell,
    ffi::OsString,
    io,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::{
            ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
            WAIT_TIMEOUT,
        },
        System::{
            Memory::*,
            Threading::{
                CreateEventW, OpenEventW, SYNCHRONIZATION_SYNCHRONIZE, WaitForSingleObject,
            },
        },
        UI::WindowsAndMessaging::GetWindowThreadProcessId,
    },
    core::HSTRING,
};

const WORDS: usize = 32768;
const BYTES: usize = 2 * WORDS;
// フォルダー指定のない復帰も、次の描画で受け取るまでは一件の要求として保持する。
struct Pending {
    folder: Option<PathBuf>,
}
thread_local! { static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) }; }
pub fn take() -> Option<PathBuf> {
    PENDING.take()?.folder
}

fn name(sender: u32, target: u32, id: u64) -> io::Result<HSTRING> {
    Ok(HSTRING::from(format!(
        "{}.Wake.Rust.v2.{sender}.{target}.{id}",
        scope()?
    )))
}

pub struct Request {
    pub id: u64,
    _mapping: OwnedHandle,
    once: OwnedHandle,
}

impl Request {
    // 初期状態でシグナル済みの自動リセットイベントを、送信側か受信側の一方だけが取れる。
    // タイムアウト時にここで取れた場合は撤回成立。遅れた受信側は復帰を実行できない。
    pub fn finish(self) -> bool {
        unsafe { WaitForSingleObject(HANDLE(self.once.as_raw_handle()), 0) == WAIT_TIMEOUT }
    }
}

fn once(name: &HSTRING) -> HSTRING {
    HSTRING::from(format!("{name}.Once"))
}

pub fn prepare(hwnd: HWND, path: Option<&Path>) -> io::Result<Request> {
    let mut target = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut target));
    }
    peer::verify(target)?;
    let id = windows::core::GUID::new()?.to_u128() as u64;
    let name = name(std::process::id(), target, id)?;
    publish(&name, id, path)
}

fn publish(name: &HSTRING, id: u64, path: Option<&Path>) -> io::Result<Request> {
    let data: Vec<u16> = path
        .unwrap_or(Path::new(""))
        .as_os_str()
        .encode_wide()
        .collect();
    if data.len() >= WORDS {
        return Err(invalid());
    }
    unsafe {
        let handle = CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            None,
            PAGE_READWRITE,
            0,
            BYTES as u32,
            name,
        )?;
        let owner = OwnedHandle::from_raw_handle(handle.0);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Err(invalid());
        }
        let view = MapViewOfFile(handle, FILE_MAP_WRITE, 0, 0, BYTES);
        if view.Value.is_null() {
            return Err(io::Error::last_os_error());
        }
        // 新しい共有領域はゼロ初期化済み。長さと UTF-16 を通知の前に書き終える。
        let start = view.Value.cast::<u16>();
        start.write(data.len() as u16);
        std::ptr::copy_nonoverlapping(data.as_ptr(), start.add(1), data.len());
        UnmapViewOfFile(view)?;
        let event_name = once(name);
        let event = CreateEventW(None, false, true, &event_name)?;
        let once = OwnedHandle::from_raw_handle(event.0);
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Err(invalid());
        }
        Ok(Request {
            id,
            _mapping: owner,
            once,
        })
    }
}

pub fn accept(sender: u32, id: u64) -> io::Result<()> {
    // 同一セッション、ユーザー、設定ディレクトリ、実行ファイルの送信元に限定する。
    peer::verify(sender)?;
    let name = name(sender, std::process::id(), id)?;
    receive(&name)
}

fn receive(name: &HSTRING) -> io::Result<()> {
    // ShowWindow 中の再入で次の通知が届いても、受理済みのパスを上書きしない。
    // 後続のイベントを消費せず返すと、その起動元は自分の窓で要求を処理できる。
    if PENDING.with_borrow(Option::is_some) {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    let mut data = vec![0u16; WORDS];
    unsafe {
        let h = OpenFileMappingW(FILE_MAP_READ.0, false, name)?;
        let _file = OwnedHandle::from_raw_handle(h.0);
        let view = MapViewOfFile(h, FILE_MAP_READ, 0, 0, BYTES);
        if view.Value.is_null() {
            return Err(io::Error::last_os_error());
        }
        // 検証はローカルコピー上で行う。送信側が指定した長さで共有メモリを読み取らない。
        std::ptr::copy_nonoverlapping(view.Value.cast::<u16>(), data.as_mut_ptr(), WORDS);
        UnmapViewOfFile(view)?;
    }
    let words = data.get(1..1 + data[0] as usize).ok_or_else(invalid)?;
    let path = (!words.is_empty()).then(|| PathBuf::from(OsString::from_wide(words)));
    if path.as_ref().is_some_and(|p| !p.is_absolute()) || words.contains(&0) {
        return Err(invalid());
    }
    // パスと送信元を検証してから受理する。共有メモリを既に読めていても、
    // 送信側が独立起動を決めた後ならここで止まる。
    unsafe {
        let h = OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, &once(name))?;
        let _event = OwnedHandle::from_raw_handle(h.0);
        if WaitForSingleObject(h, 0) != WAIT_OBJECT_0 {
            return Err(invalid());
        }
    }
    PENDING.set(Some(Pending { folder: path }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique() -> HSTRING {
        HSTRING::from(format!(
            r"Local\FastExplorer.Tests.Wake.{}",
            windows::core::GUID::new().unwrap().to_u128()
        ))
    }

    fn hold(name: &HSTRING) -> io::Result<(OwnedHandle, OwnedHandle)> {
        // 送信元でハンドルが閉じても受信元のハンドルが残っている状況を再現。
        unsafe {
            let file = OpenFileMappingW(FILE_MAP_READ.0, false, name)?;
            let file = OwnedHandle::from_raw_handle(file.0);
            let event = OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, &once(name))?;
            Ok((file, OwnedHandle::from_raw_handle(event.0)))
        }
    }

    #[test]
    fn only_one_receiver_can_open_the_requested_folder() {
        let name = unique();
        let path = Path::new(r"C:\資料\試験📂");
        let request = publish(&name, 1, Some(path)).unwrap();
        receive(&name).unwrap();
        assert_eq!(take().as_deref(), Some(path));
        assert!(receive(&name).is_err());
        assert!(take().is_none());
        assert!(request.finish());
        assert!(receive(&name).is_err());
    }

    #[test]
    fn burst_before_next_frame_preserves_the_first_wake_and_releases_other_senders() {
        // 送信元ごとに実際の共有領域とイベントを用意し、UI がまだ復帰を
        // 取り出していない同一スレッドに、別の要求が続けて届く状況を作る。
        for first in [Some(Path::new(r"C:\先頭📁")), None] {
            let name = unique();
            let request = publish(&name, 1, first).unwrap();
            receive(&name).unwrap();
            std::thread::scope(|scope| {
                let workers: Vec<_> = (2..=17)
                    .map(|id| {
                        scope.spawn(move || {
                            let name = unique();
                            let path = PathBuf::from(format!(r"C:\後続{id}"));
                            let request = publish(&name, id, Some(&path)).unwrap();
                            (name, request)
                        })
                    })
                    .collect();
                for worker in workers {
                    let (other, sender) = worker.join().unwrap();
                    assert_eq!(
                        receive(&other).unwrap_err().kind(),
                        io::ErrorKind::WouldBlock
                    );
                    assert!(!sender.finish());
                }
            });
            assert!(request.finish());
            assert_eq!(take().as_deref(), first);
            assert!(take().is_none());
        }
    }

    #[test]
    fn invalid_path_or_timeout_does_not_consume_the_launch() {
        let name = unique();
        let request = publish(&name, 1, Some(Path::new("relative"))).unwrap();
        assert!(receive(&name).is_err());
        assert!(!request.finish());
        let request = publish(&name, 2, None).unwrap();
        // 遅い受信側が両方のハンドルを開き終えていても、撤回済みなら受理不可。
        let _held = hold(&name).unwrap();
        assert!(!request.finish());
        assert!(receive(&name).is_err());
        assert!(take().is_none());
    }

    #[test]
    fn timeout_racing_a_busy_receiver_has_exactly_one_winner() {
        // 常駐窓や実プロファイルを使わず、送受信の終了順を変えて競合させる。
        for i in 0..32 {
            let name = unique();
            let request = publish(&name, i, None).unwrap();
            let barrier = std::sync::Barrier::new(2);
            std::thread::scope(|s| {
                let job = s.spawn(|| {
                    barrier.wait();
                    receive(&name).is_ok()
                });
                barrier.wait();
                let accepted = request.finish();
                assert_eq!(accepted, job.join().unwrap());
            });
        }
    }

    #[test]
    fn delayed_message_only_window_accepts_or_withdraws_even_if_reply_times_out() -> io::Result<()>
    {
        use super::super::RESTORE;
        use std::{cell::Cell, sync::mpsc, thread, time::Duration};
        use windows::{
            Win32::{
                Foundation::{LPARAM, LRESULT, WPARAM},
                UI::{
                    Shell::{DefSubclassProc, SetWindowSubclass},
                    WindowsAndMessaging::*,
                },
            },
            core::w,
        };

        // このスレッドのテスト専用窓で、指定した1回の通知だけを処理する。
        // 本体のウィンドウ列挙・常駐スコープ・通知領域には一切アクセスしない。
        thread_local! {
            static ON_RESTORE: Cell<Option<Box<dyn FnOnce()>>> = const { Cell::new(None) };
        }
        unsafe extern "system" fn delayed(
            hwnd: HWND,
            msg: u32,
            w: WPARAM,
            l: LPARAM,
            id: usize,
            _: usize,
        ) -> LRESULT {
            if msg == RESTORE && w.0 == std::process::id() as usize && l.0 as usize == id {
                if let Some(run) = ON_RESTORE.take() {
                    run();
                    return LRESULT(1);
                }
                return LRESULT(0);
            }
            unsafe { DefSubclassProc(hwnd, msg, w, l) }
        }
        struct Probe(HWND);
        impl Drop for Probe {
            fn drop(&mut self) {
                unsafe {
                    let _ = DestroyWindow(self.0);
                }
            }
        }
        const LIMIT: Duration = Duration::from_secs(5);
        for accept_first in [false, true] {
            let name = unique();
            let path = Path::new(r"C:\試験用\遅延📁");
            let id = windows::core::GUID::new()?.to_u128() as u64;
            let request = publish(&name, id, Some(path))?;
            let _held = hold(&name)?;
            thread::scope(|scope| -> io::Result<()> {
                let (created, ready) = mpsc::channel();
                let (resume, wait) = mpsc::channel();
                let (report, result) = mpsc::channel();
                let (keep_alive, stop) = mpsc::channel::<()>();
                let worker = scope.spawn(move || -> io::Result<()> {
                    let window = Probe(unsafe {
                        CreateWindowExW(
                            Default::default(),
                            w!("STATIC"),
                            None,
                            WS_POPUP,
                            0,
                            0,
                            0,
                            0,
                            Some(HWND_MESSAGE),
                            None,
                            None,
                            None,
                        )?
                    });
                    unsafe { SetWindowSubclass(window.0, Some(delayed), id as usize, 0) }.ok()?;
                    ON_RESTORE.set(Some(Box::new(move || {
                        // 一方は受理直後、もう一方は受理直前で送信元の判断まで待つ。
                        let early = accept_first && receive(&name).is_ok();
                        if wait.recv_timeout(LIMIT).is_ok() {
                            let accepted = early || (!accept_first && receive(&name).is_ok());
                            let _ = report.send((accepted, take()));
                        }
                    })));
                    let _ = created.send(window.0.0 as usize);
                    // 受信中に送信側が失敗してもチャネルの切断で終了する。
                    while matches!(stop.try_recv(), Err(mpsc::TryRecvError::Empty)) {
                        unsafe {
                            let _ =
                                PeekMessageW(&mut MSG::default(), Some(window.0), 0, 0, PM_REMOVE);
                        }
                        thread::sleep(Duration::from_millis(1));
                    }
                    Ok(())
                });
                let hwnd = HWND(ready.recv_timeout(LIMIT).unwrap() as *mut _);
                assert!(!hwnd.0.is_null() && hwnd != HWND_MESSAGE && hwnd != HWND_BROADCAST);
                let mut pid = 0;
                unsafe {
                    GetWindowThreadProcessId(hwnd, Some(&mut pid));
                }
                assert_eq!(pid, std::process::id());
                // restore_existing と同じフラグと制限時間。遅い返信の成否と
                // 実際に受理したかどうかを混同すると二重に起動してしまう。
                let sent = unsafe {
                    SendMessageTimeoutW(
                        hwnd,
                        RESTORE,
                        WPARAM(pid as usize),
                        LPARAM(request.id as isize),
                        SMTO_ABORTIFHUNG | SMTO_BLOCK,
                        350,
                        None,
                    )
                };
                assert_eq!(sent.0, 0);
                let restored = request.finish() && unsafe { IsWindow(Some(hwnd)) }.as_bool();
                resume.send(()).unwrap();
                let (accepted, folder) = result.recv_timeout(LIMIT).unwrap();
                drop(keep_alive);
                worker.join().unwrap()?;
                assert_eq!(restored, accept_first);
                assert_eq!(accepted, restored);
                assert_eq!(folder.as_deref(), accept_first.then_some(path));
                Ok(())
            })?;
        }
        Ok(())
    }

    #[test]
    fn concurrent_processes_accept_the_same_launch_only_once() -> io::Result<()> {
        use std::{
            os::windows::process::CommandExt,
            process::{Command, Stdio},
        };
        use windows::Win32::System::Threading::CREATE_NO_WINDOW;
        const CHILD: &str = "FAST_EXPLORER_TEST_WAKE_KEY";
        let path = Path::new(r"C:\試験用\資料📁");
        if let Ok(key) = std::env::var(CHILD) {
            // GUID の数値だけを受け付け、通常の待機名を絶対に参照しない。
            let id = key.parse::<u128>().map_err(|_| invalid())?;
            let name = HSTRING::from(format!(r"Local\FastExplorer.Tests.Wake.{id}"));
            if receive(&name).is_ok() {
                assert_eq!(take().as_deref(), Some(path));
                println!("wake-accepted");
            } else {
                assert!(take().is_none());
                println!("wake-rejected");
            }
            return Ok(());
        }
        let name = unique();
        let key = name.to_string();
        let request = publish(&name, 1, Some(path))?;
        let mut children = Vec::new();
        for _ in 0..3 {
            children.push(Command::new(std::env::current_exe()?)
                .args(["--exact", "desktop::tray::request::tests::concurrent_processes_accept_the_same_launch_only_once", "--nocapture"])
                .env(CHILD, key.rsplit('.').next().unwrap())
                .creation_flags(CREATE_NO_WINDOW.0)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?);
        }
        let mut accepted = 0;
        for child in children {
            let out = child.wait_with_output()?;
            let log = String::from_utf8_lossy(&out.stdout);
            assert!(
                out.status.success()
                    && (log.contains("wake-accepted") || log.contains("wake-rejected")),
                "{out:?}"
            );
            accepted += usize::from(log.contains("wake-accepted"));
        }
        assert_eq!(accepted, 1);
        assert!(request.finish());
        Ok(())
    }
}
