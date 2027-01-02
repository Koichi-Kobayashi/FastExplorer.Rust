use fast_explorer::{
    entries::{Column, Method, Sort, enumerate, sort_indices},
    shell::{NewItem, Operation, validate_name},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

struct Folder(PathBuf);
impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "FastExplorer.Test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => panic!("test folder: {e}"),
            }
        }
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const METHODS: [Method; 4] = [Method::Std, Method::Find, Method::Basic, Method::Large];

#[test]
fn empty_and_missing_folders() {
    let folder = Folder::new();
    for method in METHODS {
        assert!(
            enumerate(folder.path(), method, || false)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            enumerate(&folder.path().join("missing"), method, || false)
                .unwrap_err()
                .kind(),
            io::ErrorKind::NotFound
        );
    }
}

#[test]
fn unicode_metadata_and_long_paths() {
    let folder = Folder::new();
    let mut path = folder.path().to_owned();
    for i in 0..8 {
        path.push(format!("{i}-{}", "長いフォルダー".repeat(7)));
    }
    fs::create_dir_all(&path).unwrap();
    let name = "日本語😀𠮷.txt";
    fs::write(path.join(name), b"bytes").unwrap();
    fs::create_dir(path.join("フォルダー")).unwrap();
    for method in METHODS {
        let rows = enumerate(&path, method, || false).unwrap();
        assert_eq!(rows.len(), 2);
        let entry = rows.iter().find(|entry| entry.name == name).unwrap();
        assert_eq!(entry.size, 5);
        assert!(entry.modified > 0);
        assert!(entry.created > 0);
        assert!(!entry.directory);
        assert!(
            rows.iter()
                .any(|row| row.directory && row.name == "フォルダー")
        );
    }
}

#[test]
fn natural_sort_keeps_folders_first_in_both_directions() {
    let folder = Folder::new();
    for name in ["file10.txt", "file2.txt", "file1.txt"] {
        fs::write(folder.path().join(name), []).unwrap();
    }
    fs::create_dir(folder.path().join("zFolder")).unwrap();
    let rows = enumerate(folder.path(), Method::Large, || false).unwrap();
    for (descending, expected) in [
        (false, ["zFolder", "file1.txt", "file2.txt", "file10.txt"]),
        (true, ["zFolder", "file10.txt", "file2.txt", "file1.txt"]),
    ] {
        let order = sort_indices(
            &rows,
            Sort {
                column: Column::Name,
                descending,
            },
        );
        let names: Vec<_> = order
            .iter()
            .map(|&i| rows[i].name.to_str().unwrap())
            .collect();
        assert_eq!(names, expected);
    }
}

#[test]
fn many_entries_and_cancellation() {
    let folder = Folder::new();
    for i in 0..2000 {
        fs::write(folder.path().join(format!("file{i}.txt")), []).unwrap();
    }
    for method in METHODS {
        assert_eq!(
            enumerate(folder.path(), method, || false).unwrap().len(),
            2000
        );
        let calls = std::cell::Cell::new(0);
        let result = enumerate(folder.path(), method, || {
            calls.set(calls.get() + 1);
            calls.get() > 24
        });
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
    }
}

#[test]
fn new_items_do_not_replace_files_or_directories() {
    let folder = Folder::new();
    let root = folder.path();
    let file = root.join("新しいテキスト ドキュメント.txt");
    fs::write(&file, b"original").unwrap();
    fs::create_dir(root.join("新しいテキスト ドキュメント (1).txt")).unwrap();
    let name = NewItem::TextFile.create(root).unwrap();
    assert_eq!(name, "新しいテキスト ドキュメント (2).txt");
    assert!(fs::read(root.join(name)).unwrap().is_empty());
    assert_eq!(fs::read(file).unwrap(), b"original");
    fs::write(root.join("新しいフォルダー"), b"keep").unwrap();
    let first = NewItem::Folder.create(root).unwrap();
    assert_eq!(first, "新しいフォルダー (1)");
    assert!(root.join(first).is_dir());
    assert_eq!(
        NewItem::Folder.create(root).unwrap(),
        "新しいフォルダー (2)"
    );
    assert_eq!(fs::read(root.join("新しいフォルダー")).unwrap(), b"keep");
    assert!(NewItem::TextFile.create(&root.join("missing")).is_err());
}

#[test]
fn concurrent_creates_get_distinct_names() {
    let folder = Folder::new();
    let mut names = std::thread::scope(|scope| {
        let jobs: Vec<_> = (0..6)
            .map(|_| scope.spawn(|| NewItem::TextFile.create(folder.path()).unwrap()))
            .collect();
        jobs.into_iter()
            .map(|job| job.join().unwrap())
            .collect::<Vec<_>>()
    });
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 6);
}

#[test]
fn rename_rejects_reserved_names_and_invalid_characters() {
    for name in [
        "",
        " ",
        "CON",
        "nul.txt",
        "AUX .rs",
        "COM1",
        "lpt².txt",
        "a:b",
        "x.",
        "../a",
        "a*",
    ] {
        assert!(validate_name(name).is_err(), "{name}");
    }
    assert!(validate_name(&format!("{}😀", "あ".repeat(253))).is_ok());
    assert!(validate_name(&format!("{}😀", "あ".repeat(254))).is_err());
    for name in ["資料😀.txt", "COM10.txt", ".gitignore", "CON用"] {
        assert!(validate_name(name).is_ok(), "{name}");
    }
}

#[test]
fn rename_reports_lock_and_conflict_without_overwriting() -> std::io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = Folder::new();
    let source = folder.path().join("renaming.txt");
    let target = folder.path().join("existing.txt");
    fs::write(&source, b"first")?;
    fs::write(&target, b"second")?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&source)?;
    let attempt = |name: &str| Operation::Rename(source.clone(), name.into()).run();
    let error = attempt("new.txt").unwrap_err();
    assert!(error.contains("使用中"), "{error}");
    drop(lock);
    let error = attempt("existing.txt").unwrap_err();
    assert!(error.contains("同じ名前"), "{error}");
    assert_eq!(fs::read(&source)?, b"first");
    assert_eq!(fs::read(&target)?, b"second");
    attempt("RENAMING.txt").unwrap();
    assert!(
        fs::read_dir(folder.path())?
            .flatten()
            .any(|e| e.file_name() == "RENAMING.txt")
    );
    Ok(())
}

#[test]
fn invalid_file_operations_report_errors() {
    let folder = Folder::new();
    assert!(
        Operation::NewFolder(folder.path().to_owned(), "../outside".into())
            .run()
            .is_err()
    );
    assert!(
        Operation::NewFolder(folder.path().to_owned(), "valid".into())
            .run()
            .is_ok()
    );
    assert!(
        Operation::NewFolder(folder.path().to_owned(), "valid".into())
            .run()
            .is_err()
    );
    assert!(
        Operation::Rename(folder.path().join("missing"), "new".into())
            .run()
            .is_err()
    );
}

#[test]
fn shell_copies_and_renames_unicode_files() {
    let folder = Folder::new();
    let source = folder.path().join("元😀.txt");
    let destination = folder.path().join("コピー先");
    fs::write(&source, b"fixture").unwrap();
    fs::create_dir(&destination).unwrap();
    Operation::CopyTo(vec![source.clone()], destination.clone(), false)
        .run()
        .unwrap();
    let copy = destination.join("元😀.txt");
    assert_eq!(fs::read(&copy).unwrap(), b"fixture");
    Operation::Rename(copy.clone(), "変更後.txt".into())
        .run()
        .unwrap();
    assert!(!copy.exists());
    assert_eq!(
        fs::read(destination.join("変更後.txt")).unwrap(),
        b"fixture"
    );
    assert_eq!(fs::read(source).unwrap(), b"fixture");
}

#[test]
fn shell_transfer_preserves_contents_identity_and_access_under_the_same_parent_acl() {
    use sha2::{Digest, Sha256};
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::{
        Foundation::HANDLE,
        Security::{DACL_SECURITY_INFORMATION, GetKernelObjectSecurity, PSECURITY_DESCRIPTOR},
        Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle},
    };

    #[derive(Debug, PartialEq)]
    struct Snapshot {
        id: (u32, u32, u32),
        digest: [u8; 32],
        modified: std::time::SystemTime,
        len: u64,
        security: Vec<u32>,
    }
    fn snapshot(path: &Path) -> Snapshot {
        let file = fs::File::open(path).unwrap();
        let meta = file.metadata().unwrap();
        let handle = HANDLE(file.as_raw_handle());
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        let mut size = 0;
        let flags = DACL_SECURITY_INFORMATION.0;
        // SAFETY: file は照合中有効。要求されたバイト数を DWORD 境界で確保する。
        let security = unsafe {
            GetFileInformationByHandle(handle, &mut info).unwrap();
            let _ = GetKernelObjectSecurity(handle, flags, None, 0, &mut size);
            assert!((1..=128 * 1024).contains(&size));
            let mut bytes = vec![0u32; (size as usize).div_ceil(4)];
            let descriptor = PSECURITY_DESCRIPTOR(bytes.as_mut_ptr().cast());
            GetKernelObjectSecurity(handle, flags, Some(descriptor), size, &mut size).unwrap();
            bytes
        };
        Snapshot {
            id: (
                info.dwVolumeSerialNumber,
                info.nFileIndexHigh,
                info.nFileIndexLow,
            ),
            digest: Sha256::digest(fs::read(path).unwrap()).into(),
            len: meta.len(),
            modified: meta.modified().unwrap(),
            security,
        }
    }
    let root = tempfile::tempdir().unwrap();
    let dest = root.path().join("受取");
    fs::create_dir(&dest).unwrap();
    let sentinel = dest.join("変更禁止.txt");
    fs::write(&sentinel, b"keep").unwrap();
    let original = snapshot(&sentinel);
    for (name, cut) in [("コピー😀.bin", false), ("移動.bin", true)] {
        let src = root.path().join(name);
        fs::write(&src, [0, 255, 3, 17].repeat(4097)).unwrap();
        let before = snapshot(&src);
        Operation::CopyTo(vec![src.clone()], dest.clone(), cut)
            .run()
            .unwrap();
        let mut after = snapshot(&dest.join(name));
        if cut {
            assert!(!src.try_exists().unwrap());
        } else {
            assert_eq!(before, snapshot(&src));
            assert_ne!(before.id, after.id);
            // コピーには新しい識別子が割り当てられる。残りの属性は一致する。
            after.id = before.id;
        }
        assert_eq!(before, after);
        assert_eq!(original, snapshot(&sentinel));
    }
    assert_eq!(fs::read_dir(&dest).unwrap().count(), 3);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
}

#[test]
fn shell_type_icon_is_encoded_as_png() {
    use fast_explorer::icons::{IconKey, load_batch};
    let icons = load_batch(
        vec![IconKey::Folder, IconKey::Extension("TXT".into())],
        || false,
    );
    for (key, bytes) in icons {
        let bytes = bytes.unwrap_or_else(|| panic!("Shell icon unavailable for {key:?}"));
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    }
}

#[test]
fn acl_denied_directory_returns_permission_denied() {
    use std::process::Command;
    let root = Folder::new();
    let path = root.path().join("restricted");
    fs::create_dir(&path).unwrap();
    fs::write(path.join("hidden.txt"), []).unwrap();
    // The Everyone SID is locale-independent and applies to restricted process tokens.
    let principal = "*S-1-1-0";
    let deny = format!("{principal}:(RD)");
    let result = Command::new("icacls.exe")
        .arg(&path)
        .args(["/deny", &deny])
        .output()
        .unwrap();
    assert!(result.status.success());
    let failures: Vec<_> = METHODS
        .into_iter()
        .map(|method| (method, enumerate(&path, method, || false)))
        .collect();
    let restore = Command::new("icacls.exe")
        .arg(&path)
        .args(["/remove:d", principal])
        .output()
        .unwrap();
    assert!(restore.status.success());
    for (method, result) in failures {
        assert!(
            matches!(result, Err(ref error) if error.kind() == io::ErrorKind::PermissionDenied),
            "{method:?}: {result:?}"
        );
    }
}
