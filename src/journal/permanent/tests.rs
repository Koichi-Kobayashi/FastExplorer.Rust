use super::*;
use std::os::windows::process::CommandExt;

fn row(name: &str, directory: bool) -> Entry {
    Entry::new(
        name.into(),
        if directory {
            FILE_ATTRIBUTE_DIRECTORY.0
        } else {
            0
        },
        0,
        0,
    )
}

#[test]
fn only_confirmed_entries_are_removed_and_readonly_attributes_are_preserved() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    for name in ["差し替え", "ロック中", "読み取り専用", "通常"] {
        fs::write(root.join(name), b"original")?;
    }
    let locked = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(root.join("ロック中"))?;
    let read_only = root.join("読み取り専用");
    let mut permissions = fs::metadata(&read_only)?.permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&read_only, permissions)?;
    let other = root.join("別名");
    fs::hard_link(&read_only, &other)?;
    let rows = [
        "差し替え",
        "ロック中",
        "読み取り専用",
        "通常",
        "確認時にない項目",
    ]
    .map(|name| row(name, false));
    let plan = Plan::capture(root, rows.iter()).unwrap();
    fs::rename(root.join("差し替え"), root.join("移動先"))?;
    fs::write(root.join("差し替え"), b"replacement")?;
    fs::write(root.join("確認時にない項目"), b"new")?;
    let report = plan.execute();
    assert_eq!(
        (report.done, report.failed),
        (2, 3),
        "{:?}",
        report.first_error
    );
    assert!(fs::metadata(&other)?.permissions().readonly());
    assert_eq!(fs::read(&other)?, b"original");
    assert!(!read_only.try_exists()? && !root.join("通常").try_exists()?);
    assert_eq!(fs::read(root.join("差し替え"))?, b"replacement");
    assert_eq!(fs::read(root.join("移動先"))?, b"original");
    assert_eq!(fs::read(root.join("確認時にない項目"))?, b"new");
    drop(locked);
    assert!(root.join("ロック中").try_exists()?);
    Ok(())
}

#[test]
fn parent_replacement_blocks_deletion_even_if_the_file_id_matches() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let parent = temp.path().join("親");
    let old = temp.path().join("旧");
    fs::create_dir(&parent)?;
    fs::write(parent.join("対象"), b"original")?;
    let plan = Plan::capture(&parent, [row("対象", false)].iter()).unwrap();
    fs::rename(&parent, &old)?;
    fs::create_dir(&parent)?;
    fs::rename(old.join("対象"), parent.join("対象"))?;
    assert_eq!(plan.execute().failed, 1);
    assert_eq!(fs::read(parent.join("対象"))?, b"original");
    for invalid in ["", "..", r"..\別の場所", r"C:\", "a:stream"] {
        assert!(Plan::capture(&parent, [row(invalid, false)].iter()).is_none());
    }
    Ok(())
}

#[test]
fn long_tree_keeps_link_targets_and_locked_children() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let outside = root.join("外部");
    let folder = root.join("フォルダー");
    let nested = folder.join("あ".repeat(160)).join("い".repeat(100));
    fs::create_dir_all(&nested)?;
    fs::create_dir(&outside)?;
    fs::write(nested.join("資料😀"), b"fixture")?;
    let retained = outside.join("残す");
    fs::write(&retained, b"keep")?;
    // ジャンクション作成だけに Windows PowerShell を使用。パスはスクリプトに埋め込まない。
    let output = std::process::Command::new("powershell.exe")
        .creation_flags(0x08000000)
        .env("FE_ROOT", root)
        .env("FE_FOLDER", &folder)
        .env("FE_TARGET", &outside)
        .args(["-NoProfile", "-NonInteractive", "-Command",
            "$ErrorActionPreference='Stop'; foreach ($p in @($env:FE_ROOT,$env:FE_FOLDER)) {New-Item -Path (Join-Path $p junction) -ItemType Junction -Target $env:FE_TARGET | Out-Null}"])
        .output()?;
    assert!(output.status.success(), "{output:?}");
    if let Err(e) = std::os::windows::fs::symlink_file(&retained, folder.join("リンク")) {
        assert_eq!(e.raw_os_error(), Some(1314), "{e}");
        eprintln!("シンボリックリンク作成権限なし。ジャンクションで検証します。");
    }
    let blocked = folder.join("ロック中");
    fs::write(&blocked, b"locked")?;
    let lock = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ.0)
        .open(&blocked)?;
    let plan = Plan::capture(
        root,
        [row("フォルダー", true), row("junction", true)].iter(),
    )
    .unwrap();
    let result = plan.execute();
    assert_eq!(
        (result.done, result.failed),
        (1, 1),
        "{:?}",
        result.first_error
    );
    assert!(blocked.try_exists()? && !nested.try_exists()?);
    assert!(!folder.join("junction").try_exists()? && !root.join("junction").try_exists()?);
    drop(lock);
    let plan = Plan::capture(root, [row("フォルダー", true)].iter()).unwrap();
    assert_eq!(plan.execute().failed, 0);
    assert!(!folder.try_exists()?);
    assert_eq!(fs::read(retained)?, b"keep");
    Ok(())
}

#[test]
#[ignore = "専用の一時フォルダーに10,001件作成して一括削除を検証する"]
fn bulk_selection() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let rows: Vec<_> = (0..10_001).map(|n| row(&n.to_string(), false)).collect();
    for entry in &rows {
        File::create_new(temp.path().join(&entry.name))?;
    }
    let report = Plan::capture(temp.path(), rows.iter()).unwrap().execute();
    assert_eq!(report.done, rows.len(), "{:?}", report.first_error);
    assert_eq!(fs::read_dir(temp.path())?.count(), 0);
    Ok(())
}
