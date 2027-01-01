//! WPF版の TerminalLauncher と同じく PowerShell 7 を優先する。
//! すべてワーカーで実行する。ネットワークパスの存在確認もUIを待たせない。
use super::*;
use std::{os::windows::process::CommandExt, process::Command};
use windows::Win32::System::Threading::CREATE_NEW_CONSOLE;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Program {
    Default,
    PowerShell,
    Terminal,
    Cmd,
    Code,
    Explorer,
    // WPF の open はファイルを開く。従来の /explorer は選択表示に使う。
    Open,
}

pub(super) fn open(path: &Path) -> io::Result<()> {
    open_with(Program::Default, path)
}

pub fn open_with(program: Program, path: &Path) -> io::Result<()> {
    launch(
        program,
        path,
        |id| known_path(id).ok(),
        |mut cmd| cmd.spawn().map(drop),
    )
}

fn launch(
    program: Program,
    path: &Path,
    folder: impl Fn(&GUID) -> Option<PathBuf>,
    mut start: impl FnMut(Command) -> io::Result<()>,
) -> io::Result<()> {
    if !path.is_absolute()
        || path
            .as_os_str()
            .to_string_lossy()
            .contains(['"', '\r', '\n'])
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let directory = path.metadata()?.is_dir();
    if !directory && !matches!(program, Program::Code | Program::Explorer | Program::Open) {
        return Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            "作業フォルダーを確認してください",
        ));
    }
    let mut error = None;
    // 対象のフォルダー内に同名の実行ファイルがあっても検索されないよう、既知の場所に限定する。
    let candidates = [
        (
            Program::PowerShell,
            FOLDERID_ProgramFiles,
            r"PowerShell\7\pwsh.exe",
        ),
        (
            Program::PowerShell,
            FOLDERID_ProgramFilesX86,
            r"PowerShell\7\pwsh.exe",
        ),
        (
            Program::PowerShell,
            FOLDERID_LocalAppData,
            r"Microsoft\WindowsApps\pwsh.exe",
        ),
        (
            Program::PowerShell,
            FOLDERID_System,
            r"WindowsPowerShell\v1.0\powershell.exe",
        ),
        // WPFの既定動作と同じくPowerShellがない場合はcmdを優先する。
        // cmdも起動できなかった環境では従来のWindows Terminalも試す。
        (Program::Cmd, FOLDERID_System, "cmd.exe"),
        (
            Program::Terminal,
            FOLDERID_LocalAppData,
            r"Microsoft\WindowsApps\wt.exe",
        ),
        (
            Program::Code,
            FOLDERID_LocalAppData,
            r"Programs\Microsoft VS Code\Code.exe",
        ),
        (
            Program::Code,
            FOLDERID_ProgramFiles,
            r"Microsoft VS Code\Code.exe",
        ),
        (Program::Explorer, FOLDERID_Windows, "explorer.exe"),
        (Program::Open, FOLDERID_Windows, "explorer.exe"),
    ];
    for (kind, id, relative) in candidates {
        let allowed = if program == Program::Default {
            matches!(kind, Program::PowerShell | Program::Cmd | Program::Terminal)
        } else {
            kind == program
        };
        if !allowed {
            continue;
        }
        let Some(dir) = folder(&id).filter(|d| d.is_absolute()) else {
            continue;
        };
        let mut cmd = Command::new(dir.join(relative));
        match kind {
            Program::Default => continue,
            Program::Terminal => {
                cmd.args(["-d", "."]).current_dir(path);
            }
            Program::PowerShell => {
                cmd.arg("-NoProfile")
                    .current_dir(path)
                    .creation_flags(CREATE_NEW_CONSOLE.0);
            }
            Program::Cmd => {
                cmd.args(["/D", "/V:OFF"])
                    .creation_flags(CREATE_NEW_CONSOLE.0);
                if path.as_os_str().to_string_lossy().starts_with(r"\\") {
                    // cmd の作業ディレクトリにはUNCを直接渡せない。固定のpushdに環境変数で渡す。
                    cmd.current_dir(&dir)
                        .env("FASTEXPLORER_START_DIRECTORY", path)
                        .raw_arg(r#"/E:ON /K pushd "%FASTEXPLORER_START_DIRECTORY%""#);
                } else {
                    cmd.current_dir(path);
                }
            }
            Program::Code | Program::Open => {
                cmd.arg(path);
            }
            Program::Explorer => {
                if !directory {
                    cmd.arg("/select,");
                }
                cmd.arg(path);
            }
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
            "指定したアプリを既知のインストール先で見つけられません",
        )
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn open_passes_one_path_to_windows_explorer_while_explorer_selects_files() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let file = root.path().join("見積 1, & 😀.txt");
        fs::write(&file, b"example")?;
        for (program, path, select) in [
            (Program::Open, file.as_path(), false),
            (Program::Explorer, file.as_path(), true),
            (Program::Open, root.path(), false),
            (Program::Explorer, root.path(), false),
        ] {
            launch(
                program,
                path,
                |id| {
                    assert_eq!(*id, FOLDERID_Windows);
                    Some(root.path().to_owned())
                },
                |command| {
                    assert_eq!(command.get_program(), root.path().join("explorer.exe"));
                    let mut args = command.get_args();
                    if select {
                        assert_eq!(args.next(), Some(std::ffi::OsStr::new("/select,")));
                    }
                    assert_eq!(args.next(), Some(path.as_os_str()));
                    assert_eq!(args.next(), None);
                    Ok(())
                },
            )?;
        }
        Ok(())
    }

    #[test]
    fn explicit_program_never_falls_back_to_another_program() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        for (kind, exe) in [
            (Program::Cmd, "cmd.exe"),
            (Program::PowerShell, "pwsh.exe"),
            (Program::Terminal, "wt.exe"),
            (Program::Code, "Code.exe"),
            (Program::Explorer, "explorer.exe"),
        ] {
            launch(
                kind,
                temp.path(),
                |_| Some(temp.path().into()),
                |cmd| {
                    assert!(Path::new(cmd.get_program()).ends_with(exe));
                    if matches!(kind, Program::Code | Program::Explorer) {
                        assert_eq!(cmd.get_args().last(), Some(temp.path().as_os_str()));
                    } else {
                        assert_eq!(cmd.get_current_dir(), Some(temp.path()));
                    }
                    Ok(())
                },
            )?;
        }
        Ok(())
    }

    #[test]
    fn default_tries_system_cmd_then_terminal_after_powershell_fails() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("集計 & %TEMP% (A)");
        fs::create_dir(&path)?;
        let system = root.path().join("system");
        let local = root.path().join("local");
        let folder = |id: &GUID| {
            if *id == FOLDERID_System {
                Some(system.clone())
            } else if *id == FOLDERID_LocalAppData {
                Some(local.clone())
            } else {
                None
            }
        };
        let order = [
            local.join(r"Microsoft\WindowsApps\pwsh.exe"),
            system.join(r"WindowsPowerShell\v1.0\powershell.exe"),
            system.join("cmd.exe"),
            local.join(r"Microsoft\WindowsApps\wt.exe"),
        ];
        for (program, succeeds, count) in [
            (Program::Default, Some(2), 3),
            (Program::Default, Some(3), 4),
            (Program::Default, None, 4),
            (Program::PowerShell, None, 2),
        ] {
            let mut calls = 0;
            let result = launch(program, &path, folder, |cmd| {
                let i = calls;
                calls += 1;
                assert_eq!(cmd.get_program(), order[i]);
                assert_eq!(cmd.get_current_dir(), Some(path.as_path()));
                let args = cmd.get_args().collect::<Vec<_>>();
                match i {
                    2 => assert_eq!(args, ["/D", "/V:OFF"]),
                    3 => assert_eq!(args, ["-d", "."]),
                    _ => assert_eq!(args, ["-NoProfile"]),
                }
                if Some(i) == succeeds {
                    Ok(())
                } else if i == 0 {
                    Err(io::ErrorKind::PermissionDenied.into())
                } else {
                    Err(io::ErrorKind::NotFound.into())
                }
            });
            assert_eq!(calls, count);
            if succeeds.is_some() {
                result?;
            } else {
                assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
            }
        }
        Ok(())
    }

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
        launch(Program::Default, &dir, lookup, |cmd| {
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
            launch(Program::Default, &dir.join("missing"), lookup, |_| panic!(
                "存在しない場所で起動"
            ))
            .is_err()
        );
        Ok(())
    }
}
