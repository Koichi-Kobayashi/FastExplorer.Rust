//! WPF版の TerminalLauncher と同じく PowerShell 7 を優先する。
//! すべてワーカーで実行する。ネットワークパスの存在確認もUIを待たせない。
use super::*;
use std::{
    os::windows::{fs::MetadataExt, process::CommandExt},
    path::Prefix,
    process::Command,
};
use windows::Win32::{
    Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT,
    System::{
        Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
        Threading::CREATE_NEW_CONSOLE,
    },
};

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
        registered_pwsh,
        |mut cmd| cmd.spawn().map(drop),
    )
}

// インストーラーがコンピューター全体に登録した実行ファイルだけを読む。
// PATH、ユーザー別の上書き、環境変数を含む REG_EXPAND_SZ は探索しない。
fn registered_pwsh() -> Option<PathBuf> {
    let mut data = vec![0u16; 32768];
    let mut bytes = size_of_val(data.as_slice()) as u32;
    unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\pwsh.exe"),
            PCWSTR::null(),
            RRF_RT_REG_SZ,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
        .ok()
        .ok()?;
    }
    let value = data.get(..bytes as usize / 2)?.strip_suffix(&[0])?;
    (!value.contains(&0)).then(|| PathBuf::from(OsString::from_wide(value)))
}

// 固定ドライブの絶対パスだけを許可する。親から順番に調べ、
// ジャンクションやシンボリックリンクの先を実行候補にしない。
fn local_pwsh(path: &Path) -> bool {
    if !path
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("pwsh.exe"))
    {
        return false;
    }
    let mut parts = path.components();
    let (Some(Component::Prefix(prefix)), Some(Component::RootDir)) = (parts.next(), parts.next())
    else {
        return false;
    };
    if !matches!(prefix.kind(), Prefix::Disk(_)) {
        return false;
    }
    let mut current = PathBuf::from(prefix.as_os_str());
    current.push(r"\");
    let root = wide(current.as_os_str());
    if unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) } != 3 {
        return false;
    }
    let mut parts = parts.peekable();
    while let Some(part) = parts.next() {
        let Component::Normal(name) = part else {
            return false;
        };
        if !name.to_str().is_some_and(|s| validate_name(s).is_ok()) {
            return false;
        }
        current.push(name);
        let Ok(info) = fs::symlink_metadata(&current) else {
            return false;
        };
        if info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
            || info.is_dir() != parts.peek().is_some()
        {
            return false;
        }
    }
    true
}

// Windows PowerShell 5.1 の起動時だけ角括弧がワイルドカードとして展開される。
// コマンドは固定し、ユーザーのパスをコマンド行に連結しない。
const LITERAL_LOCATION: &str = r"Microsoft.PowerShell.Management\Set-Location -LiteralPath $env:FASTEXPLORER_START_DIRECTORY; $env:FASTEXPLORER_START_DIRECTORY = $null";

fn launch(
    program: Program,
    path: &Path,
    folder: impl Fn(&GUID) -> Option<PathBuf>,
    registration: impl Fn() -> Option<PathBuf>,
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
    let mut attempted = Vec::<PathBuf>::new();
    enum Source {
        Known(GUID, &'static str),
        RegisteredPowerShell,
    }
    use Source::{Known, RegisteredPowerShell};
    // 対象のフォルダー内に同名の実行ファイルがあっても検索されないよう、既知の場所に限定する。
    let candidates = [
        (
            Program::PowerShell,
            Known(FOLDERID_ProgramFiles, r"PowerShell\7\pwsh.exe"),
        ),
        (
            Program::PowerShell,
            Known(FOLDERID_ProgramFilesX86, r"PowerShell\7\pwsh.exe"),
        ),
        (
            Program::PowerShell,
            Known(FOLDERID_LocalAppData, r"Microsoft\WindowsApps\pwsh.exe"),
        ),
        (Program::PowerShell, RegisteredPowerShell),
        (
            Program::PowerShell,
            Known(FOLDERID_System, r"WindowsPowerShell\v1.0\powershell.exe"),
        ),
        // WPFの既定動作と同じくPowerShellがない場合はcmdを優先する。
        // cmdも起動できなかった環境では従来のWindows Terminalも試す。
        (Program::Cmd, Known(FOLDERID_System, "cmd.exe")),
        (
            Program::Terminal,
            Known(FOLDERID_LocalAppData, r"Microsoft\WindowsApps\wt.exe"),
        ),
        (
            Program::Code,
            Known(
                FOLDERID_LocalAppData,
                r"Programs\Microsoft VS Code\Code.exe",
            ),
        ),
        (
            Program::Code,
            Known(FOLDERID_ProgramFiles, r"Microsoft VS Code\Code.exe"),
        ),
        (Program::Explorer, Known(FOLDERID_Windows, "explorer.exe")),
        (Program::Open, Known(FOLDERID_Windows, "explorer.exe")),
    ];
    for (kind, source) in candidates {
        let allowed = if program == Program::Default {
            matches!(kind, Program::PowerShell | Program::Cmd | Program::Terminal)
        } else {
            kind == program
        };
        if !allowed {
            continue;
        }
        let exe = match source {
            Known(id, relative) => folder(&id)
                .filter(|d| d.is_absolute())
                .map(|d| d.join(relative)),
            RegisteredPowerShell => registration().filter(|p| {
                !attempted
                    .iter()
                    .any(|prev| prev.as_os_str().eq_ignore_ascii_case(p.as_os_str()))
                    && local_pwsh(p)
            }),
        };
        let Some(exe) = exe else { continue };
        let Some(dir) = exe.parent() else { continue };
        let mut cmd = Command::new(&exe);
        match kind {
            Program::Default => continue,
            Program::Terminal => {
                cmd.args(["-d", "."]).current_dir(path);
            }
            Program::PowerShell => {
                cmd.arg("-NoProfile").creation_flags(CREATE_NEW_CONSOLE.0);
                if exe
                    .file_name()
                    .is_some_and(|name| name.eq_ignore_ascii_case("powershell.exe"))
                    && path.as_os_str().as_encoded_bytes().contains(&b'[')
                {
                    cmd.current_dir(dir)
                        .env("FASTEXPLORER_START_DIRECTORY", path)
                        .args(["-NoExit", "-Command", LITERAL_LOCATION]);
                } else {
                    cmd.current_dir(path);
                }
            }
            Program::Cmd => {
                cmd.args(["/D", "/V:OFF"])
                    .creation_flags(CREATE_NEW_CONSOLE.0);
                if path.as_os_str().to_string_lossy().starts_with(r"\\") {
                    // cmd の作業ディレクトリにはUNCを直接渡せない。固定のpushdに環境変数で渡す。
                    cmd.current_dir(dir)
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
        if kind == Program::PowerShell {
            attempted.push(exe);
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
    #[ignore = "標準配置の PowerShell 7 と Windows PowerShell を非表示で起動する"]
    fn installed_shells_keep_the_literal_working_directory() -> io::Result<()> {
        use windows::Win32::System::Threading::CREATE_NO_WINDOW;
        let temp = tempfile::tempdir()?;
        let work = temp.path().join("日本語📁 & %TEMP% [資料] 'テスト'");
        fs::create_dir(&work)?;
        let seven = known_path(&FOLDERID_ProgramFiles)?.join(r"PowerShell\7\pwsh.exe");
        let system = known_path(&FOLDERID_System)?.join(r"WindowsPowerShell\v1.0\powershell.exe");
        for expected in [&seven, &system] {
            // 2回目は Windows 標準の候補だけを有効にする。別の実行ファイルへは進まない。
            launch(
                Program::Default,
                &work,
                |id| {
                    (*id == FOLDERID_System || (expected == &seven && *id == FOLDERID_ProgramFiles))
                        .then(|| known_path(id).ok())
                        .flatten()
                },
                || None,
                |cmd| {
                    assert_eq!(Path::new(cmd.get_program()), expected);
                    // 対話用の -NoExit の代わりに、表示せず作業場所だけを返して終了する。
                    let mut probe = Command::new(cmd.get_program());
                    probe
                        .creation_flags(CREATE_NO_WINDOW.0)
                        .current_dir(cmd.get_current_dir().unwrap())
                        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"]);
                    const PRINT: &str = "[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); [Console]::Write($PWD.ProviderPath)";
                    if expected == &system {
                        assert_eq!(
                            cmd.get_args().collect::<Vec<_>>(),
                            ["-NoProfile", "-NoExit", "-Command", LITERAL_LOCATION]
                        );
                        for (key, value) in cmd.get_envs() {
                            probe.env(key, value.unwrap());
                        }
                        probe.arg(format!("{LITERAL_LOCATION}; {PRINT}"));
                    } else {
                        assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["-NoProfile"]);
                        probe.arg(PRINT);
                    }
                    let output = probe.output()?;
                    assert!(output.status.success());
                    let actual = String::from_utf8(output.stdout).map_err(io::Error::other)?;
                    assert_eq!(fs::canonicalize(actual)?, fs::canonicalize(&work)?);
                    Ok(())
                },
            )?;
        }
        Ok(())
    }

    #[test]
    fn windows_powershell_uses_literal_path_for_brackets() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("[資料] & $x '試験'");
        fs::create_dir(&path)?;
        launch(
            Program::PowerShell,
            &path,
            |id| (*id == FOLDERID_System).then(|| temp.path().into()),
            || None,
            |cmd| {
                assert_eq!(
                    cmd.get_args().collect::<Vec<_>>(),
                    ["-NoProfile", "-NoExit", "-Command", LITERAL_LOCATION]
                );
                assert_eq!(cmd.get_current_dir(), Path::new(cmd.get_program()).parent());
                assert!(cmd.get_envs().any(
                    |(k, v)| k == "FASTEXPLORER_START_DIRECTORY" && v == Some(path.as_os_str())
                ));
                Ok(())
            },
        )
    }

    #[test]
    fn registered_pwsh_precedes_windows_powershell_without_starting_a_process() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let install = temp.path().join("別のインストール先");
        let work = temp.path().join("作業 & %TEMP%");
        fs::create_dir(&install)?;
        fs::create_dir(&work)?;
        let custom = install.join("pwsh.exe");
        // 実行可能な内容は作らず、最後の起動もコマンド検査で置き換える。
        fs::write(&custom, b"example")?;
        fs::write(work.join("pwsh.exe"), b"unregistered")?;
        let system = temp.path().join("System32");
        let ps51 = system.join(r"WindowsPowerShell\v1.0\powershell.exe");
        for (registration, expected) in [
            (Some(custom.clone()), &custom),
            (Some(PathBuf::from("pwsh.exe")), &ps51),
            (Some(install.join(r"..\pwsh.exe")), &ps51),
            (Some(install.join("other.exe")), &ps51),
            (Some(work.join(r"missing\pwsh.exe")), &ps51),
            (None, &ps51),
        ] {
            launch(
                Program::Default,
                &work,
                |id| (*id == FOLDERID_System).then(|| system.clone()),
                || registration.clone(),
                |cmd| {
                    assert_eq!(cmd.get_program(), expected.as_os_str());
                    assert_eq!(cmd.get_current_dir(), Some(work.as_path()));
                    assert_eq!(cmd.get_args().collect::<Vec<_>>(), ["-NoProfile"]);
                    Ok(())
                },
            )?;
        }
        for rejected in [
            r"\\server\share\pwsh.exe",
            r"\\?\C:\PowerShell\pwsh.exe",
            r"C:pwsh.exe",
            r#"C:\Tools\pwsh.exe" -Command"#,
        ] {
            assert!(!local_pwsh(Path::new(rejected)));
        }
        Ok(())
    }

    #[test]
    fn registration_does_not_repeat_a_failed_standard_path() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let standard = temp.path().join(r"PowerShell\7\pwsh.exe");
        fs::create_dir_all(standard.parent().unwrap())?;
        fs::write(&standard, b"example")?;
        let mut attempts = 0;
        let result = launch(
            Program::PowerShell,
            temp.path(),
            |id| (*id == FOLDERID_ProgramFiles).then(|| temp.path().to_owned()),
            || Some(standard.clone()),
            |cmd| {
                assert_eq!(cmd.get_program(), standard);
                attempts += 1;
                Err(io::ErrorKind::PermissionDenied.into())
            },
        );
        assert_eq!(attempts, 1);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        Ok(())
    }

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
                || panic!("Explorer では PowerShell を探索しない"),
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
                || panic!("既知の配置で起動できれば登録を読まない"),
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
            let result = launch(
                program,
                &path,
                folder,
                || None,
                |cmd| {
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
                },
            );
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
        launch(
            Program::Default,
            &dir,
            lookup,
            || None,
            |cmd| {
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
            },
        )?;
        assert_eq!(attempts, 2);
        assert!(
            launch(
                Program::Default,
                &dir.join("missing"),
                lookup,
                || None,
                |_| panic!("存在しない場所で起動")
            )
            .is_err()
        );
        Ok(())
    }
}
