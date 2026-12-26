//! WPF版の TerminalLauncher と同じく PowerShell 7 を優先する。
//! すべてワーカーで実行する。ネットワークパスの存在確認もUIを待たせない。
use super::*;
use std::{os::windows::process::CommandExt, process::Command};
use windows::Win32::System::Threading::CREATE_NEW_CONSOLE;

pub(super) fn open(path: &Path) -> io::Result<()> {
    launch(
        path,
        |id| known_path(id).ok(),
        |mut cmd| cmd.spawn().map(drop),
    )
}

fn launch(
    path: &Path,
    folder: impl Fn(&GUID) -> Option<PathBuf>,
    mut start: impl FnMut(Command) -> io::Result<()>,
) -> io::Result<()> {
    if !path.is_absolute() || !path.metadata()?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            "作業フォルダーを確認してください",
        ));
    }
    let mut error = None;
    // 対象のフォルダー内に同名の実行ファイルがあっても検索されないよう、既知の場所に限定する。
    for (id, relative, wt) in [
        (FOLDERID_ProgramFiles, r"PowerShell\7\pwsh.exe", false),
        (FOLDERID_ProgramFilesX86, r"PowerShell\7\pwsh.exe", false),
        (
            FOLDERID_LocalAppData,
            r"Microsoft\WindowsApps\pwsh.exe",
            false,
        ),
        (
            FOLDERID_System,
            r"WindowsPowerShell\v1.0\powershell.exe",
            false,
        ),
        (FOLDERID_LocalAppData, r"Microsoft\WindowsApps\wt.exe", true),
    ] {
        let Some(dir) = folder(&id).filter(|d| d.is_absolute()) else {
            continue;
        };
        // パスに空白・&・% などが含まれてもコマンドや引数として展開されない。
        let mut cmd = Command::new(dir.join(relative));
        cmd.current_dir(path);
        if wt {
            cmd.args(["-d", "."]);
        } else {
            cmd.arg("-NoProfile").creation_flags(CREATE_NEW_CONSOLE.0);
        }
        match start(cmd) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => error = Some(e),
        }
    }
    Err(error.unwrap_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "PowerShell または Windows Terminal が見つかりません",
        )
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefers_pwsh_and_never_interprets_the_directory_as_a_command() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path().join("資料 & (集計) %TEMP% 😀");
        fs::create_dir(&dir)?;
        let mut attempts = 0;
        let lookup = |id: &GUID| {
            if *id == FOLDERID_ProgramFiles {
                Some(root.path().join("programs"))
            } else if *id == FOLDERID_System {
                Some(root.path().join("system"))
            } else {
                None
            }
        };
        launch(&dir, lookup, |cmd| {
            attempts += 1;
            assert_eq!(cmd.get_current_dir(), Some(dir.as_path()));
            assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["-NoProfile"]);
            if attempts == 1 {
                assert_eq!(
                    cmd.get_program(),
                    root.path().join(r"programs\PowerShell\7\pwsh.exe")
                );
                return Err(io::ErrorKind::NotFound.into());
            }
            assert_eq!(
                cmd.get_program(),
                root.path()
                    .join(r"system\WindowsPowerShell\v1.0\powershell.exe")
            );
            Ok(())
        })?;
        assert_eq!(attempts, 2);
        assert!(
            launch(&dir.join("missing"), lookup, |_| panic!(
                "存在しない場所で起動"
            ))
            .is_err()
        );
        Ok(())
    }
}
