//! 別ウィンドウには選んだタブ1件だけを渡す。セッションファイルは上書きしない。
pub mod peer;
use crate::{app::Explorer, session::Session};
use std::{
    io::{self, Read, Write},
    process::{Command, Stdio},
    sync::mpsc,
    time::Duration,
};

pub const ARG: &str = "--receive-tab";
const MAX: u64 = 1024 * 1024;

pub fn decode(input: impl Read) -> io::Result<Session> {
    let mut text = String::new();
    input.take(MAX + 1).read_to_string(&mut text)?;
    if text.len() as u64 > MAX {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let session = Session::parse(&text)?;
    if session.split.is_some()
        || session.tabs.len() != 1
        || session.active != 0
        || session.window.is_some()
        || !session.groups.is_empty()
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(session)
}

pub fn send(session: Session) -> Result<(), String> {
    launch(session).map_err(|e| format!("新しいウィンドウで開けませんでした（{e}）"))
}

fn launch(session: Session) -> io::Result<()> {
    // フィルターやパスをコマンドラインや一時ファイルに残さず、子プロセスに直接渡す。
    let mut child = Command::new(std::env::current_exe()?)
        .arg(ARG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
    session.write_to(&mut input)?;
    drop(input);
    let mut output = child.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?;
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::Builder::new().spawn(move || {
        let mut result = [0];
        let _ = tx.send(output.read_exact(&mut result).is_ok() && result == [1]);
    })?;
    match rx.recv_timeout(Duration::from_secs(30)) {
        Ok(true) => Ok(()),
        Ok(false) => Err(io::Error::other("一覧の表示を確認できません")),
        Err(_) => Err(io::ErrorKind::TimedOut.into()),
    }
}

// 子ウィンドウで最初の一覧を描画した後、一度だけ親に返信する。
pub fn acknowledge(app: &Explorer, expected: &std::path::Path) -> bool {
    let tab = &app.tabs[app.active];
    if tab.loading || tab.filtering() {
        return false;
    }
    let ok = tab.error.is_none() && tab.history.location() == Some(expected);
    let mut pipe = io::stdout().lock();
    let _ = pipe.write_all(&[u8::from(ok)]).and_then(|_| pipe.flush());
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_one_tab_without_window_state_is_accepted() {
        let text = "0 false true\n-\n0\tfalse\t13\t\t資料📁\n";
        let session = decode(text.as_bytes()).unwrap();
        assert_eq!(session.tabs[0].filter, "資料📁");
        let mut buffer = Vec::new();
        session.write_to(&mut buffer).unwrap();
        assert_eq!(decode(&buffer[..]).unwrap(), session);
        assert!(decode(format!("{text}0\tfalse\t13\t\t\n").as_bytes()).is_err());
        assert!(decode(&b""[..]).is_err());
    }
}
