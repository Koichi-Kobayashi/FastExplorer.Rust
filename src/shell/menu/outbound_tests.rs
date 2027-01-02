//! 実際の Shell IDataObject を、同じ STA または別プロセスの受信側へ渡す。
//! OSの入力やクリップボードは使わない。転送処理と通知を意図的に違える例も含む。
use super::*;
use std::os::windows::io::AsRawHandle;
use windows::{
    Win32::{
        Foundation::{E_FAIL, POINTL},
        Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle},
        System::{
            Ole::{DROPEFFECT_LINK, IDropTarget, IDropTarget_Impl},
            SystemServices::MODIFIERKEYS_FLAGS,
        },
    },
    core::{Ref, implement},
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { OleUninitialize() }
    }
}

// SetData成功時だけデータの所有権が移る。テスト用ファイルのパスは送らない。
fn notify(data: &IDataObject, name: PCWSTR, effect: DROPEFFECT) -> Result<()> {
    let id = unsafe { RegisterClipboardFormatW(name) };
    if id == 0 {
        return Err(E_FAIL.into());
    }
    let format = FORMATETC {
        cfFormat: id as u16,
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
        ..Default::default()
    };
    let mut block = Block::new(&effect.0.to_le_bytes())?;
    let medium = STGMEDIUM {
        tymed: format.tymed,
        u: STGMEDIUM_0 {
            hGlobal: block.0.ok_or(E_FAIL)?,
        },
        ..Default::default()
    };
    unsafe { data.SetData(&format, &medium, true)? };
    block.0 = None;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Copy,
    MoveRequest,
    Optimized,
    MovedWithoutNotice,
    Missing,
    Contradiction,
    InvalidLogical,
    Refuse,
    Cancel,
    Link,
    PartialFailure,
}

#[implement(IDropTarget)]
struct Target {
    action: Action,
    source: [PathBuf; 2],
    folder: PathBuf,
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        _: Ref<'_, IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        self.DragOver(keys, point, effect)
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let allowed = unsafe { effect.as_mut() }.ok_or(E_INVALIDARG)?;
        let wanted = match self.action {
            Action::Refuse => DROPEFFECT_NONE,
            Action::Link => DROPEFFECT_LINK,
            Action::Copy => DROPEFFECT_COPY,
            _ => DROPEFFECT_MOVE,
        };
        *allowed &= wanted;
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<'_, IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let effect = unsafe { effect.as_mut() }.ok_or(E_INVALIDARG)?;
        *effect = DROPEFFECT_NONE;
        let data = data.as_ref().ok_or(E_INVALIDARG)?;
        let files = drop_data::Files::read(data).ok_or(E_FAIL)?;
        // Shellが短いパス表記を展開することがある。試験領域の2件だけと照合してから操作する。
        if files.paths().count() != self.source.len() {
            return Err(E_FAIL.into());
        }
        for (path, expected) in files.paths().zip(&self.source) {
            if fs::canonicalize(path)? != fs::canonicalize(expected)? {
                return Err(E_FAIL.into());
            }
        }
        for path in &self.source {
            let to = self.folder.join(path.file_name().ok_or(E_INVALIDARG)?);
            if matches!(self.action, Action::Optimized | Action::MovedWithoutNotice) {
                fs::rename(path, to)?;
                // 受信側が移動した直後、元のパスを別のファイルが占めた状態。
                fs::write(path, b"replacement")?;
            } else {
                fs::copy(path, to)?;
                if self.action == Action::PartialFailure {
                    return Err(E_FAIL.into());
                }
            }
        }
        let (performed, logical, result) = match self.action {
            Action::Copy => (DROPEFFECT_COPY, DROPEFFECT_COPY, DROPEFFECT_COPY),
            Action::MoveRequest => (DROPEFFECT_MOVE, DROPEFFECT_MOVE, DROPEFFECT_MOVE),
            Action::Optimized => (DROPEFFECT_NONE, DROPEFFECT_MOVE, DROPEFFECT_NONE),
            Action::Contradiction => (DROPEFFECT_MOVE, DROPEFFECT_COPY, DROPEFFECT_NONE),
            Action::InvalidLogical => (
                DROPEFFECT_NONE,
                DROPEFFECT_MOVE | DROPEFFECT_COPY,
                DROPEFFECT_NONE,
            ),
            Action::MovedWithoutNotice => {
                *effect = DROPEFFECT_MOVE;
                return Ok(());
            }
            Action::Missing => return Ok(()),
            _ => return Err(E_FAIL.into()),
        };
        notify(data, CFSTR_PERFORMEDDROPEFFECT, performed)?;
        notify(data, CFSTR_LOGICALPERFORMEDDROPEFFECT, logical)?;
        *effect = result;
        Ok(())
    }
}

fn identity(path: &Path) -> Result<(u32, u32, u32)> {
    let file = fs::File::open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut info)? };
    Ok((
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
    ))
}

fn deliver(
    receiver: &IDropTarget,
    action: Action,
    data: &IDataObject,
    allowed: DROPEFFECT,
) -> Result<DROPEFFECT> {
    let point = POINTL::default();
    let keys = MODIFIERKEYS_FLAGS::default();
    let mut effect = allowed;
    unsafe {
        receiver.DragEnter(data, keys, point, &mut effect)?;
        effect = allowed;
        receiver.DragOver(keys, point, &mut effect)?;
        if effect == DROPEFFECT_NONE || action == Action::Cancel {
            receiver.DragLeave()?;
            return Ok(DROPEFFECT_NONE);
        }
        effect = allowed;
        receiver.Drop(data, keys, point, &mut effect)?;
    }
    Ok(effect)
}

#[test]
fn outbound_shell_drag_never_deletes_original_or_reused_paths() -> Result<()> {
    unsafe { OleInitialize(None)? };
    let _ole = Apartment;
    // 移動の通知は再読込の判断にだけ使う。通知が不明確でも削除に変えてはならない。
    for (action, allow_move, copied, refresh) in [
        (Action::Copy, true, 2, false),
        (Action::MoveRequest, true, 2, true),
        (Action::Optimized, true, 2, true),
        (Action::MovedWithoutNotice, true, 2, true),
        (Action::Missing, true, 2, false),
        (Action::Contradiction, true, 2, false),
        (Action::InvalidLogical, true, 2, false),
        (Action::Refuse, true, 0, false),
        (Action::Cancel, true, 0, false),
        (Action::Link, true, 0, false),
        (Action::MoveRequest, false, 0, false),
        (Action::PartialFailure, true, 1, false),
    ] {
        let root = tempfile::tempdir()?;
        let from = root.path().join("元");
        let folder = root.path().join("受取先");
        fs::create_dir(&from)?;
        fs::create_dir(&folder)?;
        let paths = [from.join("資料 😀.bin"), from.join("データ.txt")];
        let bytes = [b"a\0b".as_slice(), b"two"];
        fs::write(&paths[0], bytes[0])?;
        fs::write(&paths[1], bytes[1])?;
        let ids = [identity(&paths[0])?, identity(&paths[1])?];
        let receiver: IDropTarget = Target {
            action,
            source: paths.clone(),
            folder: folder.clone(),
        }
        .into();
        let result = Prepared::new(&paths)?.drag_to(allow_move, |data, allowed| {
            assert!(allowed.contains(DROPEFFECT_COPY));
            assert_eq!(allowed.contains(DROPEFFECT_MOVE), allow_move);
            assert!(!allowed.contains(DROPEFFECT_LINK));
            deliver(&receiver, action, data, allowed)
        });
        if action == Action::PartialFailure {
            assert_eq!(result.unwrap_err().code(), E_FAIL);
        } else {
            assert_eq!(result?, refresh, "{action:?}");
        }
        drop(receiver);
        assert_eq!(fs::read_dir(&from)?.count(), 2, "{action:?}");
        assert_eq!(fs::read_dir(&folder)?.count(), copied, "{action:?}");
        for (i, path) in paths.iter().enumerate() {
            let to = folder.join(path.file_name().unwrap());
            if i < copied {
                assert_eq!(fs::read(&to)?, bytes[i], "{action:?}");
            }
            if matches!(action, Action::Optimized | Action::MovedWithoutNotice) {
                assert_eq!(identity(&to)?, ids[i]);
                assert_ne!(identity(path)?, ids[i]);
                assert_eq!(fs::read(path)?, b"replacement");
            } else {
                assert_eq!(identity(path)?, ids[i]);
                assert_eq!(fs::read(path)?, bytes[i], "{action:?}");
            }
        }
    }
    Ok(())
}

// 通常版 file_drop::ole::peer と同じく、自分が起動した子の匿名パイプだけで
// COM データを受け渡す。ここでは Prepared::drag_to の許可マスクと返答も往復させる。
mod remote {
    use super::*;
    use std::{
        env,
        io::{Read, Write},
        os::windows::process::CommandExt,
        process::{Child, Command, Stdio},
        thread,
        time::Duration,
    };
    use windows::Win32::{
        Foundation::WAIT_OBJECT_0,
        System::{
            Com::Marshal::{CoMarshalInterface, CoUnmarshalInterface},
            Threading::{CREATE_NO_WINDOW, WaitForSingleObject},
        },
    };

    const SENDER: &str = "FAST_EXPLORER_TEST_OUTBOUND_SENDER";
    const MAX_PACKET: u32 = 1024 * 1024;

    fn sources(root: &Path) -> [PathBuf; 2] {
        [root.join("資料 😀.bin"), root.join("データ.txt")]
    }

    fn read_word(pipe: &mut impl Read) -> io::Result<u32> {
        let mut bytes = [0; 4];
        pipe.read_exact(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn packet(mut pipe: impl Read, pid: u32) -> io::Result<(DROPEFFECT, Vec<u8>)> {
        let from = read_word(&mut pipe)?;
        let mask = read_word(&mut pipe)?;
        let len = read_word(&mut pipe)?;
        if from != pid || !(1..=MAX_PACKET).contains(&len) {
            return Err(io::Error::other("子プロセスの応答が不正です"));
        }
        let mut bytes = vec![0; len as usize];
        pipe.read_exact(&mut bytes)?;
        Ok((DROPEFFECT(mask), bytes))
    }

    fn send(data: &IDataObject, allowed: DROPEFFECT) -> Result<DROPEFFECT> {
        let bytes = unsafe {
            let stream = SHCreateMemStream(None).ok_or(E_FAIL)?;
            CoMarshalInterface(
                &stream,
                &IDataObject::IID,
                data,
                MSHCTX_LOCAL.0 as u32,
                None,
                MSHLFLAGS_NORMAL.0 as u32,
            )?;
            let len = IStream_Size(&stream)?;
            assert!((1..=u64::from(MAX_PACKET)).contains(&len));
            let mut bytes = vec![0; len as usize];
            IStream_Reset(&stream)?;
            IStream_Read(&stream, bytes.as_mut_ptr().cast(), len as u32)?;
            bytes
        };
        let mut out = io::stderr().lock();
        for word in [std::process::id(), allowed.0, bytes.len() as u32] {
            out.write_all(&word.to_le_bytes())?;
        }
        out.write_all(&bytes)?;
        drop(out);
        // STA を止めると、受信側の GetData / SetData が完了しない。
        let reply = thread::spawn(|| read_word(&mut io::stdin()));
        unsafe {
            CoWaitForMultipleHandles(
                COWAIT_DEFAULT.0 as u32,
                30_000,
                &[HANDLE(reply.as_raw_handle())],
            )?;
        }
        Ok(DROPEFFECT(reply.join().unwrap()?))
    }

    struct Sender(Child);
    impl Drop for Sender {
        fn drop(&mut self) {
            if matches!(self.0.try_wait(), Ok(None)) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }
    }

    #[test]
    fn outbound_shell_drop_across_processes() -> Result<()> {
        unsafe { OleInitialize(None)? };
        let _ole = Apartment;
        if let Ok(mode) = env::var(SENDER) {
            let moved =
                Prepared::new(&sources(&env::current_dir()?))?.drag_to(mode == "move", send)?;
            assert_eq!(moved, mode == "move");
            return Ok(());
        }
        for (mode, action, expected) in [
            ("copy", Action::Copy, DROPEFFECT_COPY),
            ("refuse", Action::MoveRequest, DROPEFFECT_NONE),
            ("move", Action::MovedWithoutNotice, DROPEFFECT_MOVE),
        ] {
            let root = tempfile::tempdir()?;
            let paths = sources(root.path());
            let folder = root.path().join("受取先");
            fs::create_dir(&folder)?;
            let bytes = [b"one".as_slice(), b"two"];
            for (path, content) in paths.iter().zip(bytes) {
                fs::write(path, content)?;
            }
            let original = [identity(&paths[0])?, identity(&paths[1])?];
            let mut sender = Sender(
                Command::new(env::current_exe()?)
                    .args([
                        "--exact",
                        "shell::menu::outbound_tests::remote::outbound_shell_drop_across_processes",
                    ])
                    .creation_flags(CREATE_NO_WINDOW.0)
                    .current_dir(root.path())
                    .env(SENDER, mode)
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::piped())
                    .spawn()?,
            );
            let child = &mut sender.0;
            let pipe = child.stderr.take().unwrap();
            let pid = child.id();
            let (tx, rx) = std::sync::mpsc::channel();
            thread::spawn(move || {
                let _ = tx.send(packet(pipe, pid));
            });
            let (allowed, packet) = rx.recv_timeout(Duration::from_secs(30)).unwrap()?;
            assert_eq!(
                allowed,
                if mode == "move" {
                    DROPEFFECT_COPY | DROPEFFECT_MOVE
                } else {
                    DROPEFFECT_COPY
                }
            );
            let data: IDataObject = unsafe {
                let stream = SHCreateMemStream(Some(&packet)).ok_or(E_FAIL)?;
                CoUnmarshalInterface(&stream)?
            };
            let receiver: IDropTarget = Target {
                action,
                source: paths.clone(),
                folder: folder.clone(),
            }
            .into();
            let effect = deliver(&receiver, action, &data, allowed)?;
            assert_eq!(effect, expected);
            drop(data);
            child
                .stdin
                .take()
                .unwrap()
                .write_all(&effect.0.to_le_bytes())?;
            assert_eq!(
                unsafe { WaitForSingleObject(HANDLE(child.as_raw_handle()), 30_000) },
                WAIT_OBJECT_0
            );
            assert!(child.wait()?.success());
            for (i, path) in paths.iter().enumerate() {
                let to = folder.join(path.file_name().unwrap());
                if expected == DROPEFFECT_NONE {
                    assert!(!to.exists());
                } else {
                    assert_eq!(fs::read(&to)?, bytes[i]);
                }
                if expected == DROPEFFECT_MOVE {
                    assert_eq!(identity(&to)?, original[i]);
                    assert_eq!(fs::read(path)?, b"replacement");
                } else {
                    assert_eq!(identity(path)?, original[i]);
                    assert_eq!(fs::read(path)?, bytes[i]);
                }
            }
        }
        Ok(())
    }
}
