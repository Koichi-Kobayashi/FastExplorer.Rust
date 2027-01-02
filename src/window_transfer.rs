//! 別ウィンドウには選んだタブ1件、言語変更による再起動には現在のウィンドウ全体を渡す。
//! どちらも親子間のパイプを使い、他のウィンドウのセッションファイルを上書きしない。
pub mod peer;
mod single_tab;
use crate::{app::Explorer, interop::tabs::Baseline, session::Session};
pub use single_tab::{SINGLE_TAB, single_tab};
use std::{
    io::{self, Read, Write},
    process::{Command, Stdio},
    sync::mpsc,
    time::Duration,
};
use windows::Win32::Foundation::POINT;

pub const ARG: &str = "--receive-tab";
pub const RESTART: &str = "--restart-window";
const MAX: u64 = 1024 * 1024;
const MAX_SESSION: u64 = 16 * MAX;

pub enum Incoming {
    Tab(std::path::PathBuf),
    Restart,
}

fn read_restart<T>(
    input: impl Read,
    header: impl FnOnce(&str) -> io::Result<T>,
) -> io::Result<(Session, T)> {
    let mut text = String::new();
    input.take(MAX_SESSION + 1).read_to_string(&mut text)?;
    if text.len() as u64 > MAX_SESSION {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let (role, session) = text.split_once('\n').ok_or(io::ErrorKind::InvalidData)?;
    Ok((Session::parse(session)?, header(role)?))
}

// Store 更新券の保存形式は変えない。
pub fn decode_restart(input: impl Read) -> io::Result<(Session, bool)> {
    read_restart(input, |role| {
        role.parse().map_err(|_| io::ErrorKind::InvalidData.into())
    })
}

pub fn decode_language_restart(input: impl Read) -> io::Result<(Session, Option<Baseline>)> {
    read_restart(input, |header| match header {
        "false" => Ok(None),
        _ => Baseline::from_restart(header).map(Some),
    })
}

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

// 転送はワーカーで行う。エラーの区分と詳細を分け、画面に戻ってから翻訳する。
#[derive(Clone)]
pub enum TransferError {
    Peer(String),
    Launch(String),
    Interrupted,
}

impl TransferError {
    pub fn message(&self) -> String {
        use crate::language::{fill, tr};
        match self {
            Self::Peer(detail) => fill("別のウィンドウに渡せませんでした（{0}）", tr(detail)),
            Self::Launch(detail) => fill("新しいウィンドウで開けませんでした（{0}）", tr(detail)),
            Self::Interrupted => tr("別ウィンドウへの受け渡しに失敗しました").into(),
        }
    }
}

pub fn send(session: Session, position: Option<POINT>) -> Result<(), TransferError> {
    launch(session, None, position).map_err(|e| TransferError::Launch(e.to_string()))
}

pub fn restart(session: Session, baseline: Option<&Baseline>) -> io::Result<()> {
    let header = baseline.map(Baseline::restart_header).transpose()?;
    launch(session, Some(header.as_deref().unwrap_or("false")), None)
}

pub fn position(args: impl Iterator<Item = std::ffi::OsString>) -> Option<POINT> {
    let mut args = args;
    if args.next()? != "--position" {
        return None;
    }
    let value = args.next()?;
    let (x, y) = value.to_str()?.split_once(',')?;
    Some(POINT {
        x: x.parse().ok()?,
        y: y.parse().ok()?,
    })
}

fn launch(session: Session, restart: Option<&str>, position: Option<POINT>) -> io::Result<()> {
    // フィルターやパスをコマンドラインや一時ファイルに残さず、子プロセスに直接渡す。
    let mut command = Command::new(std::env::current_exe()?);
    command.arg(if restart.is_some() { RESTART } else { ARG });
    if let Some(point) = position {
        command
            .arg("--position")
            .arg(format!("{},{}", point.x, point.y));
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
    if let Some(header) = restart {
        writeln!(input, "{header}")?;
    }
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

// 再起動時はウィンドウと設定の復元を確認する。ネットワーク上の一覧の完了までは待たない。
pub fn acknowledge(app: &Explorer, incoming: &Incoming) -> bool {
    let ok = match incoming {
        Incoming::Tab(expected) => {
            let tab = &app.tabs[app.active];
            if tab.loading || tab.filtering() {
                return false;
            }
            tab.error.is_none() && tab.history.location() == Some(expected.as_path())
        }
        Incoming::Restart if app.waiting_for_appearance() => return false,
        Incoming::Restart => true,
    };
    let mut pipe = io::stdout().lock();
    let _ = pipe.write_all(&[u8::from(ok)]).and_then(|_| pipe.flush());
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_failure_uses_the_language_at_display_time() {
        let local = TransferError::Launch("一覧の表示を確認できません".into());
        let remote = TransferError::Peer("移動先で一覧を表示できませんでした".into());
        let detail = TransferError::Peer(r"C:\資料\文書{0}.txt".into());
        let previous = crate::language::current();
        for lang in crate::language::Language::all().skip(1) {
            lang.activate();
            assert!(!local.message().contains("確認できません"));
            assert!(!remote.message().contains("表示できません"));
            assert!(detail.message().contains(r"C:\資料\文書{0}.txt"));
        }
        previous.activate();
    }
    #[test]
    fn detached_tab_uses_signed_screen_coordinates() {
        let parse = |s: &str| position(["--position".into(), s.into()].into_iter());
        let p = parse("-1320,672").unwrap();
        assert_eq!([p.x, p.y], [-1320, 672]);
        assert!(parse("1,2,3").is_none());
        assert!(parse("1,2147483648").is_none());
        assert!(position(std::iter::empty()).is_none());
    }
    #[test]
    fn restart_preserves_both_panes_window_and_save_role() {
        let text = "0 false true\n12 34 990 620 true\n0\tfalse\t13\t\t資料📁\nS\ttrue\ttrue\t420\n0 true false\n-\n0\tfalse\t13\t\t画像\n";
        let session = Session::parse(text).unwrap();
        for primary in [false, true] {
            let mut data = format!("{primary}\n").into_bytes();
            session.write_to(&mut data).unwrap();
            let (new, role) = decode_restart(&data[..]).unwrap();
            assert_eq!(new, session);
            assert_eq!(primary, role);
        }
        assert!(decode(text.as_bytes()).is_err());
        assert!(decode_restart(text.as_bytes()).is_err());
    }

    #[test]
    fn language_restart_requires_a_baseline_for_the_saving_window() -> io::Result<()> {
        let text = "0 false true\n-\n0\tfalse\t13\t\t資料\n";
        let (_, source) = decode_language_restart(format!("false\n{text}").as_bytes())?;
        assert!(source.is_none());
        for bad in [
            "true",
            "[]",
            "[null,null]",
            r#"[{"LanguageCode":"en-US"},null]"#,
        ] {
            assert!(decode_language_restart(format!("{bad}\n{text}").as_bytes()).is_err());
        }
        let first = Baseline::new(&serde_json::json!({})).restart_header()?;
        let (_, source) = decode_language_restart(format!("{first}\n{text}").as_bytes())?;
        assert_eq!(source.unwrap().restart_header()?, first);
        Ok(())
    }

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
