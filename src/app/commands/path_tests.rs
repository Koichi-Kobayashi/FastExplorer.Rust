use super::*;

#[test]
fn direct_paths_preserve_spaces_quotes_pane_and_literal_apostrophes() {
    let base = Path::new(r"C:\資料\親");
    for (text, expected) in [
        (r"C:\別の場所\資料 1", r"C:\別の場所\資料 1"),
        (r".\literal 'folder", r"C:\資料\親\literal 'folder"),
        (r"..\資料 1", r"C:\資料\資料 1"),
        ("../folder", r"C:\資料\folder"),
        (r"\folder", r"C:\folder"),
        ("/folder", r"C:\folder"),
        (r"\\server\share\folder", r"\\server\share\folder"),
        ("//server", "//server"),
        ("shell:RecycleBinFolder", "shell:RecycleBinFolder"),
        ("shell:NetworkPlacesFolder", "shell:NetworkPlacesFolder"),
        ("tag:確認/%TEMP%", "tag:確認/%TEMP%"),
    ] {
        for input in [text.to_owned(), format!(r#""{text}""#), format!("'{text}'")] {
            assert_eq!(pane_option(&input).unwrap(), None);
            assert_eq!(command_parts(&input), ("cd", text));
            assert_eq!(resolve(Some(base), text).unwrap(), Path::new(expected));
            for prefix in ["r ", "/R "] {
                let (right, value) = pane_option(&format!("{prefix}{input}")).unwrap().unwrap();
                assert!(right);
                assert_eq!(command_parts(&value), ("cd", text));
            }
        }
    }
    assert_eq!(command_parts(r"/C:\Folder"), ("cd", r"C:\Folder"));
    assert_eq!(command_parts(r"/.\Folder"), ("cd", r".\Folder"));
    let (command, path) = command_parts("%TEMP%");
    assert_eq!(command, "cd");
    assert_eq!(
        resolve(None, path),
        std::env::var_os("TEMP").map(PathBuf::from)
    );
    for input in [r#""C:\Folder"#, r"'C:\Folder", r#"/cd "C:\Folder"#] {
        assert!(pane_option(input).is_err());
    }
    assert_eq!(pane_option("//R"), Ok(None));
}

#[test]
fn slash_commands_win_and_open_without_arguments_only_uses_explorer() {
    for &(name, _) in COMMANDS {
        let command = name.trim();
        let input = format!("/{command} abc");
        assert_eq!(command_parts(&input), (command, "abc"));
    }
    for input in ["open", "  /OpEn  ", "/explorer"] {
        assert_eq!(command_parts(input), ("explorer", ""));
    }
    assert_eq!(
        command_parts(r#"/open "資料 1.txt""#),
        ("open", r#""資料 1.txt""#)
    );
    assert_eq!(command_parts(r#"/open """#), ("open", r#""""#));
    assert_eq!(command_parts("/"), ("", ""));
}

#[test]
fn direct_path_completion_preserves_one_folder_and_navigates_without_a_command() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let directory = root.path().join("direct path");
    let folder = directory.join("target folder");
    std::fs::create_dir_all(&folder)?;
    std::fs::write(directory.join("target file"), b"")?;
    let workers = Workers::new(Default::default());
    let mut app = Explorer::create(None);
    app.current().history.visit(root.path().into());
    let input = r#"".\direct path\tar"#;
    app.completion.change(input, true);
    app.completion.pending.as_mut().unwrap().0 = Instant::now();
    app.completion.poll(Some(root.path()), &workers);
    let deadline = Instant::now() + Duration::from_secs(10);
    let wait = |app: &mut Explorer| {
        while app.completion.task.is_some() || app.current().loading || app.current().filtering() {
            assert!(Instant::now() < deadline);
            if let Some(message) = workers.next() {
                app.update(message, &workers);
            } else {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    };
    wait(&mut app);
    assert_eq!(app.completion.choices.len(), 1);
    let choice = app.completion.choices[0].text.clone();
    app.execute(&choice, &workers);
    wait(&mut app);
    assert_eq!(app.current().history.current(), Some(folder.as_path()));
    app.execute(r"..\..\direct path", &workers);
    wait(&mut app);
    assert_eq!(app.current().history.current(), Some(directory.as_path()));
    Ok(())
}
