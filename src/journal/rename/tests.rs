use super::*;
use fast_explorer::entries::{Method, enumerate};
use std::fs;

fn prepare(source: &Path, name: &str) -> io::Result<Pending> {
    let rows = enumerate(source.parent().unwrap(), Method::Basic, || false)?;
    let row = rows
        .iter()
        .find(|row| Some(row.name.as_os_str()) == source.file_name())
        .unwrap();
    Pending::capture(source, name, Hint::from(row))
}

#[test]
fn rename_refuses_a_replaced_source_and_a_replaced_parent_with_the_same_file() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let parent = root.path().join("parent");
    fs::create_dir(&parent)?;
    let source = parent.join("source.txt");
    let target = parent.join("new.txt");
    fs::write(&source, b"old")?;
    let pending = prepare(&source, "new.txt")?;
    fs::rename(&source, root.path().join("original"))?;
    fs::write(&source, b"new")?;
    assert!(pending.execute().is_err());
    assert!(!pending.still_current());
    assert!(!target.try_exists()?);
    assert_eq!(fs::read(root.path().join("original"))?, b"old");
    assert_eq!(fs::read(&source)?, b"new");

    let pending = prepare(&source, "new.txt")?;
    let old = root.path().join("old");
    fs::rename(&parent, &old)?;
    fs::create_dir(&parent)?;
    fs::rename(old.join("source.txt"), &source)?;
    assert_eq!(entry(&source)?, pending.step.version);
    assert!(pending.execute().is_err());
    assert!(!pending.still_current());
    assert!(!target.try_exists()?);
    assert_eq!(fs::read(&source)?, b"new");
    Ok(())
}

#[test]
fn rename_handle_pins_source_and_never_overwrites_a_late_destination() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let source = root.path().join("from");
    let target = root.path().join("to");
    fs::write(&source, b"source")?;
    let pending = prepare(&source, "to")?;
    let held = shell::rename::open(&source)?;
    assert!(fs::rename(&source, root.path().join("unexpected")).is_err());
    fs::write(&target, b"keep")?;
    assert!(rename_handle(&held, &target).is_err());
    drop(held);
    assert!(pending.execute().is_err());
    assert!(pending.still_current());
    assert_eq!(fs::read(&source)?, b"source");
    assert_eq!(fs::read(&target)?, b"keep");
    Ok(())
}

#[test]
fn rename_keeps_case_only_unicode_names_and_undo_on_long_paths() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let parent = root.path().join("長".repeat(128)).join("深".repeat(128));
    fs::create_dir_all(&parent)?;
    let source = parent.join("資料😀.txt");
    fs::write(&source, b"KEEP")?;
    let record = prepare(&source, "資料😀.TXT")?.execute()?;
    assert_eq!(record.len(), 1);
    let name = || {
        fs::read_dir(&parent)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .file_name()
    };
    assert_eq!(name(), "資料😀.TXT");
    record[0].execute(false, &mut Guards::default())?;
    assert_eq!(name(), "資料😀.txt");
    assert_eq!(fs::read(source)?, b"KEEP");
    Ok(())
}

#[test]
fn rename_moves_only_the_named_link_without_recording_it() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let target = root.path().join("target.txt");
    let link = root.path().join("link.txt");
    fs::write(&target, b"KEEP")?;
    fs::hard_link(&target, &link)?;
    assert!(prepare(&link, "hard.txt")?.execute()?.is_empty());
    assert!(root.path().join("hard.txt").is_file());
    assert_eq!(fs::read(&target)?, b"KEEP");
    if let Err(error) = std::os::windows::fs::symlink_file(&target, &link) {
        if error.raw_os_error() == Some(1314) {
            return Ok(());
        }
        return Err(error);
    }
    assert!(prepare(&link, "soft.txt")?.execute()?.is_empty());
    assert_eq!(fs::read_link(root.path().join("soft.txt"))?, target);
    assert_eq!(fs::read(&target)?, b"KEEP");
    Ok(())
}
