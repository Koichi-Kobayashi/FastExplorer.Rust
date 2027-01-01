//! テスト用の子プロセスから、専用の匿名パイプを通して Shell の IDataObject を受け取る。
//! クリップボード、ファイル、外部から接続できる名前付きパイプには COM データを置かない。
use super::{Files, IDataObject, PathBuf, Result};
use fast_explorer::shell::menu::Prepared;
use std::{
    env, fs,
    io::{self, Read, Write},
    os::windows::{io::AsRawHandle, process::CommandExt},
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};
use windows::{
    Win32::{
        Foundation::{E_OUTOFMEMORY, HANDLE, WAIT_OBJECT_0},
        System::{
            Com::{
                COWAIT_DEFAULT, CoWaitForMultipleHandles, MSHCTX_LOCAL, MSHLFLAGS_NORMAL,
                Marshal::{CoMarshalInterface, CoUnmarshalInterface},
            },
            Ole::{OleInitialize, OleUninitialize},
            Threading::{CREATE_NO_WINDOW, WaitForSingleObject},
        },
        UI::Shell::{IStream_Read, IStream_Reset, IStream_Size, SHCreateMemStream},
    },
    core::Interface,
};

const SOURCE: &str = "FAST_EXPLORER_TEST_OLE_SOURCE";
const MAX_PACKET: u64 = 1024 * 1024;

pub(super) struct Apartment;

impl Apartment {
    pub(super) fn enter() -> Result<Self> {
        unsafe { OleInitialize(None)? };
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { OleUninitialize() }
    }
}

// 標準出力はテストランナーが使う。子の標準エラーだけを専用の応答路にする。
fn serve(paths: &[PathBuf]) -> Result<()> {
    let data = Prepared::new(paths)?.drag_data()?;
    let bytes = unsafe {
        let stream = SHCreateMemStream(None).ok_or(E_OUTOFMEMORY)?;
        CoMarshalInterface(
            &stream,
            &IDataObject::IID,
            &data,
            MSHCTX_LOCAL.0 as u32,
            None,
            MSHLFLAGS_NORMAL.0 as u32,
        )?;
        let len = IStream_Size(&stream)?;
        assert!((1..=MAX_PACKET).contains(&len));
        let mut bytes = vec![0u8; len as usize];
        IStream_Reset(&stream)?;
        IStream_Read(&stream, bytes.as_mut_ptr().cast(), len as u32)?;
        bytes
    };
    let mut output = io::stderr().lock();
    output.write_all(&std::process::id().to_le_bytes())?;
    output.write_all(&(bytes.len() as u32).to_le_bytes())?;
    output.write_all(&bytes)?;
    drop(output);

    // 親がプロキシを解放するまで STA で COM 呼び出しを処理し続ける。
    let stop = thread::spawn(|| io::stdin().read_exact(&mut [0]));
    unsafe {
        CoWaitForMultipleHandles(
            COWAIT_DEFAULT.0 as u32,
            30_000,
            &[HANDLE(stop.as_raw_handle())],
        )?;
    }
    stop.join().unwrap()?;
    Ok(())
}

struct Sender(Child);

impl Drop for Sender {
    fn drop(&mut self) {
        // 検査中に親がパニックになっても、この試験が起動した子だけは残さない。
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn packet(mut pipe: impl Read, pid: u32) -> io::Result<Vec<u8>> {
    let mut word = [0; 4];
    pipe.read_exact(&mut word)?;
    if u32::from_le_bytes(word) != pid {
        return Err(io::Error::other("送信元のプロセスが違います"));
    }
    pipe.read_exact(&mut word)?;
    let size = u32::from_le_bytes(word);
    if !(1..=MAX_PACKET).contains(&u64::from(size)) {
        return Err(io::Error::other("COM データの長さが不正です"));
    }
    let mut bytes = vec![0; size as usize];
    pipe.read_exact(&mut bytes)?;
    Ok(bytes)
}

pub(super) fn with_sender(paths: &[PathBuf], f: impl FnOnce(&IDataObject)) -> Result<()> {
    // 通常版と GPUI 版で同じテスト用送信プロセスを起動する。
    let (_, module) = module_path!().split_once("::").unwrap();
    let mut sender = Sender(
        Command::new(env::current_exe()?)
            .arg("--exact")
            .arg(format!("{module}::shell_data_in_separate_process"))
            .env(SOURCE, env::join_paths(paths).unwrap())
            .creation_flags(CREATE_NO_WINDOW.0)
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
    let bytes = rx
        .recv_timeout(Duration::from_secs(30))
        .expect("子の COM 応答")?;
    // 自分で起動した同じテスト実行ファイルから直接受け取ったデータだけを復元する。
    let data: IDataObject = unsafe {
        let stream = SHCreateMemStream(Some(&bytes)).ok_or(E_OUTOFMEMORY)?;
        CoUnmarshalInterface(&stream)?
    };
    f(&data);
    drop(data);
    child.stdin.take().unwrap().write_all(&[1])?;
    assert_eq!(
        unsafe { WaitForSingleObject(HANDLE(child.as_raw_handle()), 30_000) },
        WAIT_OBJECT_0
    );
    assert!(child.wait()?.success());
    Ok(())
}

#[test]
fn shell_data_in_separate_process() -> Result<()> {
    let _ole = Apartment::enter()?;
    if let Some(paths) = env::var_os(SOURCE) {
        return serve(&env::split_paths(&paths).collect::<Vec<_>>());
    }
    let temp = tempfile::tempdir()?;
    let file = temp.path().join("資料😀.txt");
    fs::write(&file, b"test")?;
    with_sender(std::slice::from_ref(&file), |data| {
        let paths = Files::read(data).unwrap().paths().collect::<Vec<_>>();
        assert_eq!(paths.len(), 1);
        assert_eq!(
            paths[0].canonicalize().unwrap(),
            file.canonicalize().unwrap()
        );
    })?;
    assert_eq!(fs::read(&file)?, b"test");
    Ok(())
}
