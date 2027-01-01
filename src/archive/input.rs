//! 圧縮元の列挙と読み込み。ZIP と 7z は同じ検査を通したハンドルだけを読む。
use super::*;
use crate::journal::Version;
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use windows::Win32::{
    Foundation::{ERROR_INVALID_FUNCTION, ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED, HANDLE},
    Storage::FileSystem::{
        FILE_ATTRIBUTE_DIRECTORY, FILE_BASIC_INFO, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_FLAG_SEQUENTIAL_SCAN, FILE_READ_ATTRIBUTES,
        FILE_SHARE_READ, FileBasicInfo, GetFileInformationByHandleEx,
    },
};

pub(super) struct Input {
    path: PathBuf,
    pub(super) name: String,
    pub(super) version: Version,
    change_time: i64,
}

impl Input {
    pub(super) fn size(&self) -> Option<u64> {
        (self.version.attrs & FILE_ATTRIBUTE_DIRECTORY.0 == 0).then_some(self.version.size)
    }
}

// NTFS では、同じ長さに書き換えて更新日時を戻しても変更日時は進む。
// 読み取りで変わり得る最終アクセス日時は比較に含めない。
fn change_time(file: &File) -> io::Result<i64> {
    let mut info = FILE_BASIC_INFO::default();
    // この呼び出しの間は file が有効で、出力領域は FILE_BASIC_INFO ちょうどの大きさ。
    let result = unsafe {
        GetFileInformationByHandleEx(
            HANDLE(file.as_raw_handle()),
            FileBasicInfo,
            std::ptr::from_mut(&mut info).cast(),
            size_of::<FILE_BASIC_INFO>() as u32,
        )
    };
    match result {
        Ok(()) => Ok(info.ChangeTime),
        // 情報クラスに対応しないファイルシステムでは、従来の Version の照合を維持する。
        Err(e)
            if [
                ERROR_NOT_SUPPORTED,
                ERROR_INVALID_FUNCTION,
                ERROR_INVALID_PARAMETER,
            ]
            .iter()
            .any(|code| e.code() == code.to_hresult()) =>
        {
            Ok(0)
        }
        Err(e) => Err(e.into()),
    }
}

fn inspect(path: &Path) -> io::Result<(Version, i64)> {
    let file = File::options()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)?;
    let version = Version::inspect_entry(&file, true)?;
    let changed =
        if version.attrs & (FILE_ATTRIBUTE_DIRECTORY.0 | FILE_ATTRIBUTE_REPARSE_POINT.0) == 0 {
            change_time(&file)?
        } else {
            0
        };
    Ok((version, changed))
}

// 列挙と圧縮は同じ深さ優先順。選択したフォルダーから現在の親までを開いたままにし、
// 子を開く直前に途中のフォルダーがジャンクションに入れ替わるのを防ぐ。
// 兄弟の処理へ移るときに閉じるので、必要なハンドル数は階層の深さに比例する。
#[derive(Default)]
pub(super) struct Folders(Vec<(PathBuf, File)>);

impl Folders {
    fn leave_completed(&mut self, next: &Path) {
        while self
            .0
            .last()
            .is_some_and(|(dir, _)| Some(dir.as_path()) != next.parent())
        {
            self.0.pop();
        }
    }

    pub(super) fn open(&mut self, input: &Input) -> io::Result<Option<File>> {
        self.leave_completed(&input.path);
        let directory = input.size().is_none();
        let flags = if directory {
            FILE_FLAG_BACKUP_SEMANTICS
        } else {
            FILE_FLAG_SEQUENTIAL_SCAN
        };
        // WPF の OpenInput と同様、読み込み中の書き込み・移動は許可しない。
        let file = File::options()
            .read(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0 | flags.0)
            .share_mode(FILE_SHARE_READ.0)
            .open(&input.path)?;
        // 列挙時の通常項目と ID、種別・属性、作成日時、サイズ、最終更新日時を比較する。
        // 検査後にパスで開き直すと、確認したファイルとは別の内容を読んでしまう。
        if Version::inspect_entry(&file, true)? != input.version
            || (input.change_time != 0 && change_time(&file)? != input.change_time)
        {
            return Err(io::Error::other("圧縮する項目が変更されました"));
        }
        if directory {
            self.0.push((input.path.clone(), file));
            Ok(None)
        } else {
            Ok(Some(file))
        }
    }
}

impl Job {
    pub(super) fn inputs(&self, paths: &[PathBuf], parent: &Path) -> io::Result<Vec<Input>> {
        let mut queue = paths.to_vec();
        let mut files = Vec::new();
        let mut folders = Folders::default();
        while let Some(path) = queue.pop() {
            self.check()?;
            folders.leave_completed(&path);
            let (version, change_time) = inspect(&path)?;
            // WPF と同じく、初めから存在したリンクはたどらず、その項目だけ除外する。
            // 列挙後に通常項目がリンクへ変わった場合は上の open で操作全体を中止する。
            if version.attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                continue;
            }
            let name = path
                .strip_prefix(parent)
                .ok()
                .and_then(Path::to_str)
                .ok_or_else(|| io::Error::other("書庫に変換できない名前です"))?
                .replace('\\', "/");
            self.processing(&name);
            let input = Input {
                path,
                name,
                version,
                change_time,
            };
            if input.size().is_none() {
                folders.open(&input)?;
                for entry in fs::read_dir(&input.path)? {
                    self.check()?;
                    queue.push(entry?.path());
                }
            }
            self.account(input.size().unwrap_or_default())?;
            files.push(input);
        }
        if files.is_empty() {
            return Err(io::Error::other("リンクや再解析ポイントは圧縮できません"));
        }
        self.ready.store(true, Relaxed);
        Ok(files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{os::windows::process::CommandExt, time::Duration};

    // 実際の列挙と読み込みの間で 1 回だけ変更する。対象を先頭に読み、
    // 後続の通常ファイル 2 件で空の対象でも 7z のソリッド経路を通す。
    fn rejects_change(target: &Path, change: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        let parent = target.parent().unwrap();
        let paths = [parent.join("a"), parent.join("b"), target.to_owned()];
        fs::write(&paths[0], b"a")?;
        fs::write(&paths[1], b"b")?;
        let mut plans = Vec::new();
        for (mode, password) in [
            (Mode::Zip(1), ""),
            (Mode::Seven(1), ""),
            (Mode::Seven(1), "test"),
        ] {
            let mut job = Job::new(mode);
            job.password.push_str(password);
            let inputs = job.inputs(&paths, parent)?;
            assert_eq!(inputs.first().unwrap().path, target);
            plans.push((job, inputs));
        }
        change()?;
        for (job, files) in plans {
            let staging = tempfile::tempdir()?;
            let output = staging.path().join("result");
            let result = match job.mode {
                Mode::Zip(level) => job.compress(files, &output, level),
                Mode::Seven(level) => job.compress_seven(files, &output, level),
                _ => unreachable!(),
            };
            assert!(result.is_err(), "{}", job.mode.title());
            assert_eq!(job.bytes.load(Relaxed), 0);
            assert_eq!(job.done.load(Relaxed), 0);
        }
        Ok(())
    }

    #[test]
    fn zip_and_seven_reject_same_length_edits_and_replaced_files_before_reading() -> io::Result<()>
    {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("資料.txt");
        fs::write(&path, b"abc")?;
        let original = path.metadata()?.modified()?;
        rejects_change(&path, || {
            fs::write(&path, b"xyz")?;
            File::options()
                .write(true)
                .open(&path)?
                .set_modified(original + Duration::from_secs(4))
        })?;

        let modified = path.metadata()?.modified()?;
        rejects_change(&path, || {
            // 同じサイズ・更新日時の別ファイルは実体の識別子が違う。
            fs::rename(&path, temp.path().join("old"))?;
            fs::write(&path, b"new")?;
            File::options()
                .write(true)
                .open(&path)?
                .set_modified(modified)
        })?;
        fs::write(&path, b"")?;
        rejects_change(&path, || fs::write(&path, b"changed"))
    }

    #[test]
    fn zip_and_seven_reject_same_file_edits_even_with_restored_write_time() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("更新日時を維持.txt");
        fs::write(&path, b"abc")?;
        let modified = path.metadata()?.modified()?;
        let (before, changed) = inspect(&path)?;
        assert_ne!(changed, 0, "変更日時を記録する NTFS 上で検証してください");

        rejects_change(&path, || {
            // 短時間の連続書き込みが同じ時計の刻みに含まれないようにする。
            std::thread::sleep(Duration::from_millis(40));
            fs::write(&path, b"xyz")?;
            File::options()
                .write(true)
                .open(&path)?
                .set_modified(modified)?;
            let (after, next) = inspect(&path)?;
            assert_eq!(before, after, "実体・属性・長さ・作成日時・更新日時は同じ");
            assert_ne!(changed, next);
            Ok(())
        })
    }

    fn junction(path: &Path, target: &Path) -> io::Result<()> {
        let output = std::process::Command::new("powershell.exe")
            .creation_flags(0x08000000)
            .env("FE_LINK", path)
            .env("FE_TARGET", target)
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "$ErrorActionPreference='Stop'; New-Item -Path $env:FE_LINK -ItemType Junction -Target $env:FE_TARGET | Out-Null"])
            .output()?;
        assert!(output.status.success(), "{output:?}");
        Ok(())
    }

    #[test]
    fn archive_skips_existing_junctions_but_rejects_late_redirects() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let folder = root.join("資料");
        let external = root.join("外部");
        fs::create_dir(&folder)?;
        fs::create_dir(&external)?;
        fs::write(folder.join("data"), b"content")?;
        fs::write(external.join("data"), b"private")?;
        let link = folder.join("リンク");
        junction(&link, &external)?;
        for mode in [Mode::Zip(1), Mode::Seven(1)] {
            assert!(Job::new(mode).process(vec![link.clone()]).is_err());
            assert_eq!(fs::read_dir(&folder)?.count(), 2);

            let mut job = Job::new(mode);
            job.password.push_str("test");
            job.part_size = 96;
            let output = root.join(job.process(vec![folder.clone()])?);
            assert!(output.with_extension("002").is_file());
            assert_eq!(job.done.load(Relaxed), 2);
            assert_eq!(job.total.load(Relaxed), 2);
            assert_eq!(job.bytes.load(Relaxed), 7);
            let destination = tempfile::tempdir()?;
            let mut extract = Job::new(Mode::Here);
            extract.password.push_str("test");
            extract.process_to(&[output], destination.path())?;
            let restored = destination.path().join("資料");
            assert_eq!(fs::read(restored.join("data"))?, b"content");
            assert_eq!(fs::read_dir(restored)?.count(), 1);
        }
        rejects_change(&folder, || {
            fs::rename(&folder, root.join("before"))?;
            junction(&folder, &external)
        })?;
        assert_eq!(fs::read(external.join("data"))?, b"private");
        Ok(())
    }

    #[test]
    fn archive_does_not_follow_a_late_file_symlink() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let outside = temp.path().join("外部");
        let path = temp.path().join("対象");
        let link = temp.path().join("リンク");
        fs::write(&outside, b"private")?;
        fs::write(&path, b"content")?;
        if let Err(error) = std::os::windows::fs::symlink_file(&outside, &link) {
            if error.raw_os_error() == Some(1314) {
                eprintln!("シンボリックリンク作成権限なし。ジャンクションの差し替えは別途検証。");
                return Ok(());
            }
            return Err(error);
        }
        rejects_change(&path, || {
            fs::rename(&path, temp.path().join("old"))?;
            fs::rename(&link, &path)
        })
    }

    #[test]
    fn archive_read_locks_end_at_close_and_write_conflicts_publish_nothing() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("file");
        fs::write(&path, b"abc")?;
        let inputs = Job::new(Mode::Zip(1)).inputs(std::slice::from_ref(&path), temp.path())?;
        let reader = Folders::default().open(&inputs[0])?.unwrap();
        assert!(File::options().write(true).open(&path).is_err());
        drop(reader);
        let _writer = File::options().write(true).open(&path)?;
        for mode in [Mode::Zip(1), Mode::Seven(1)] {
            let mut job = Job::new(mode);
            job.part_size = 96;
            assert!(job.process(vec![path.clone()]).is_err());
            assert_eq!(fs::read_dir(temp.path())?.count(), 1);
            assert_eq!(fs::read(&path)?, b"abc");
        }
        Ok(())
    }
}
