//! ZIPの入出力。作業用の一時フォルダーで全件を処理し、成功した結果だけを公開する。
use crate::app::SelectedPaths;
use fast_explorer::shell::validate_name;
use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    time::Instant,
};
use windows::{
    Win32::Storage::FileSystem::{FILE_ATTRIBUTE_REPARSE_POINT, MOVE_FILE_FLAGS, MoveFileExW},
    core::HSTRING,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Zip(i64),
    Extract,
}

impl Mode {
    pub fn title(self) -> &'static str {
        match self {
            Self::Zip(_) => "ZIPに圧縮",
            Self::Extract => "ZIPを同名のフォルダーに展開",
        }
    }
}

// 大きなファイルでも、1回の読み書きごとにメッセージを送ったり画面を再描画したりしない。
pub struct Job {
    pub mode: Mode,
    pub start: Instant,
    pub cancelled: AtomicBool,
    pub total: AtomicU64,
    pub done: AtomicU64,
    pub bytes: AtomicU64,
    pub size: AtomicU64,
    pub ready: AtomicBool,
    pub finishing: AtomicBool,
    pub confirm: AtomicBool,
    pub approved: AtomicBool,
}

impl Job {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            start: Instant::now(),
            cancelled: false.into(),
            total: 0.into(),
            done: 0.into(),
            bytes: 0.into(),
            size: 0.into(),
            ready: false.into(),
            finishing: false.into(),
            confirm: false.into(),
            approved: false.into(),
        }
    }
    fn check(&self) -> io::Result<()> {
        if self.cancelled.load(Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "処理を中止しました",
            ));
        }
        Ok(())
    }
    fn account(&self, size: u64) -> io::Result<()> {
        self.total.fetch_add(1, Relaxed);
        self.size
            .try_update(Relaxed, Relaxed, |v| v.checked_add(size))
            .map_err(|_| io::Error::other("合計サイズが大きすぎます"))?;
        Ok(())
    }

    pub fn run(&self, paths: SelectedPaths) -> Result<OsString, String> {
        self.process(paths.collect()).map_err(|e| e.to_string())
    }

    fn process(&self, paths: Vec<PathBuf>) -> io::Result<OsString> {
        self.check()?;
        let first = paths
            .first()
            .ok_or_else(|| io::Error::other("対象がありません"))?;
        let parent = first
            .parent()
            .ok_or_else(|| io::Error::other("親フォルダーがありません"))?;
        if !parent.is_absolute() || paths.iter().any(|p| p.parent() != Some(parent)) {
            return Err(io::Error::other("同じフォルダーの項目を選択してください"));
        }
        let stem = if paths.len() > 1 {
            "アーカイブ".into()
        } else if matches!(self.mode, Mode::Zip(_)) && first.is_dir() {
            first.file_name().unwrap_or_default().to_owned()
        } else {
            first.file_stem().unwrap_or_default().to_owned()
        };
        // 出力先と同じボリュームで一時データを作成する。既存のファイルは一切開いて書き換えない。
        let temp = tempfile::Builder::new()
            .prefix(".FastExplorer-")
            .tempdir_in(parent)?;
        let output = temp.path().join("result");
        let suffix = match self.mode {
            Mode::Zip(level) => {
                self.compress(&paths, parent, &output, level)?;
                ".zip"
            }
            Mode::Extract if paths.len() == 1 => {
                self.extract(first, &output)?;
                ""
            }
            Mode::Extract => return Err(io::Error::other("ZIPファイルを1件選択してください")),
        };
        self.check()?;
        self.finishing.store(true, Relaxed);
        publish(&output, parent, stem, suffix)
    }

    fn compress(
        &self,
        paths: &[PathBuf],
        parent: &Path,
        output: &Path,
        level: i64,
    ) -> io::Result<()> {
        let mut queue = paths.to_vec();
        let mut files = Vec::new();
        while let Some(path) = queue.pop() {
            self.check()?;
            let info = fs::symlink_metadata(&path)?;
            if info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                return Err(io::Error::other("リンクや再解析ポイントは圧縮できません"));
            }
            let size = if info.is_dir() {
                for entry in fs::read_dir(&path)? {
                    self.check()?;
                    queue.push(entry?.path());
                }
                None
            } else {
                Some(info.len())
            };
            self.account(size.unwrap_or_default())?;
            files.push((path, size, info.last_write_time()));
        }
        self.ready.store(true, Relaxed);
        let mut archive = ZipWriter::new(BufWriter::new(File::create_new(output)?));
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(level));
        let mut buf = vec![0; 128 * 1024];
        for (path, size, modified) in files {
            let options = options.last_modified_time(zip_time(modified).unwrap_or_default());
            self.check()?;
            let name = path
                .strip_prefix(parent)
                .ok()
                .and_then(Path::to_str)
                .ok_or_else(|| io::Error::other("ZIPに変換できない名前です"))?
                .replace('\\', "/");
            if let Some(len) = size {
                archive.start_file(name, options.large_file(len >= u64::from(u32::MAX)))?;
                self.copy(File::open(path)?, &mut archive, len, &mut buf)?;
            } else {
                archive.add_directory(name, options)?;
            }
            self.done.fetch_add(1, Relaxed);
        }
        let mut writer = archive.finish()?;
        writer.flush()?;
        drop(writer);
        // 書き込みが完了した中央ディレクトリを読み直し、途中で欠けたZIPを公開しない。
        let check = ZipArchive::new(BufReader::new(File::open(output)?))?;
        if check.len() as u64 != self.total.load(Relaxed) {
            return Err(io::Error::other("ZIPの項目数が一致しません"));
        }
        Ok(())
    }

    fn extract(&self, source: &Path, output: &Path) -> io::Result<()> {
        let file = File::open(source)?;
        let compressed = file.metadata()?.len();
        let mut archive = ZipArchive::new(BufReader::new(file))?;
        // 危険なパスやリンクが1件でもあれば、書き込み開始前に中止する。
        for i in 0..archive.len() {
            self.check()?;
            let entry = archive.by_index(i)?;
            if entry.is_symlink() || entry.encrypted() || entry.enclosed_name().is_none() {
                return Err(io::Error::other(
                    "リンク・暗号化・不正なパスを含むZIPには対応していません",
                ));
            }
            relative(&entry.name()?)?;
            self.account(entry.size())?;
        }
        let size = self.size.load(Relaxed);
        if size > 1024 * 1024 * 1024
            || size > compressed.saturating_mul(100)
            || archive.len() > 100_000
        {
            self.confirm.store(true, Relaxed);
            while !self.approved.load(Relaxed) {
                self.check()?;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            self.confirm.store(false, Relaxed);
        }
        self.ready.store(true, Relaxed);
        fs::create_dir(output)?;
        let mut buf = vec![0; 128 * 1024];
        for i in 0..archive.len() {
            self.check()?;
            let mut entry = archive.by_index(i)?;
            let path = output.join(relative(&entry.name()?)?);
            if entry.is_dir() {
                fs::create_dir_all(&path)?;
            } else {
                let size = entry.size();
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }
                let mut writer = BufWriter::new(File::create_new(path)?);
                self.copy(&mut entry, &mut writer, size, &mut buf)?;
                writer.flush()?;
                if let Some(time) = entry.last_modified().and_then(file_time) {
                    writer.get_ref().set_modified(time)?;
                }
            }
            self.done.fetch_add(1, Relaxed);
        }
        Ok(())
    }

    fn copy(
        &self,
        mut src: impl Read,
        mut dst: impl Write,
        mut remaining: u64,
        buf: &mut [u8],
    ) -> io::Result<()> {
        loop {
            self.check()?;
            let count = src.read(buf)?;
            if count == 0 {
                break;
            }
            remaining = remaining
                .checked_sub(count as u64)
                .ok_or_else(|| io::Error::other("予定サイズを超えました"))?;
            dst.write_all(&buf[..count])?;
            self.bytes.fetch_add(count as u64, Relaxed);
        }
        if remaining != 0 {
            return Err(io::Error::other("読み込み中にサイズが変わりました"));
        }
        Ok(())
    }
}

// ZIPの標準時刻はローカル時刻・2秒単位。Windowsのタイムゾーンを反映する。
fn zip_time(ticks: u64) -> Option<zip::DateTime> {
    let t = fast_explorer::entries::local_time(ticks)?;
    zip::DateTime::from_date_and_time(
        t.wYear,
        t.wMonth as u8,
        t.wDay as u8,
        t.wHour as u8,
        t.wMinute as u8,
        t.wSecond as u8,
    )
    .ok()
}

fn file_time(date: zip::DateTime) -> Option<std::time::SystemTime> {
    use windows::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{SystemTimeToFileTime, TzSpecificLocalTimeToSystemTimeEx},
    };
    let local = SYSTEMTIME {
        wYear: date.year(),
        wMonth: date.month().into(),
        wDay: date.day().into(),
        wHour: date.hour().into(),
        wMinute: date.minute().into(),
        wSecond: date.second().into(),
        ..Default::default()
    };
    let mut utc = SYSTEMTIME::default();
    let mut value = FILETIME::default();
    // 変換できない日時は未指定として扱い、範囲外の値でファイル時刻を変更しない。
    unsafe {
        TzSpecificLocalTimeToSystemTimeEx(None, &local, &mut utc).ok()?;
        SystemTimeToFileTime(&utc, &mut value).ok()?;
    }
    let ticks = (u64::from(value.dwHighDateTime) << 32) | u64::from(value.dwLowDateTime);
    let seconds = (ticks / 10_000_000).checked_sub(11_644_473_600)?;
    std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(seconds))
}

fn relative(name: &str) -> io::Result<PathBuf> {
    let mut path = PathBuf::new();
    if name.starts_with(['/', '\\']) {
        return Err(io::Error::other("絶対パスは展開できません"));
    }
    for part in name.split(['/', '\\']) {
        if part.is_empty() || part == "." {
            continue;
        }
        validate_name(part)?;
        path.push(part);
    }
    if path.as_os_str().is_empty() {
        return Err(io::Error::other("空のファイル名です"));
    }
    Ok(path)
}

fn publish(source: &Path, parent: &Path, stem: OsString, suffix: &str) -> io::Result<OsString> {
    for n in 0..10_000 {
        let mut name = stem.clone();
        if n > 0 {
            name.push(format!(" ({n})"));
        }
        name.push(suffix);
        validate_name(
            name.to_str()
                .ok_or_else(|| io::Error::other("出力名を変換できません"))?,
        )?;
        let target = parent.join(&name);
        // 置換フラグを付けない。別プロセスが同時に同名の項目を作成しても上書きしない。
        match unsafe {
            MoveFileExW(
                &HSTRING::from(source.as_os_str()),
                &HSTRING::from(target.as_os_str()),
                MOVE_FILE_FLAGS(0),
            )
        } {
            Ok(()) => return Ok(name),
            Err(_) if target.try_exists()? => continue,
            Err(e) => return Err(io::Error::other(e)),
        }
    }
    Err(io::Error::other("空いている出力名が見つかりません"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_traversal_drives_devices_and_streams() {
        for name in [
            "../x",
            "a/../../x",
            r"c:\x",
            r"\\server\x",
            "x:n",
            "CON.txt",
            "a/..",
            "a/ /b",
            "/x",
        ] {
            assert!(relative(name).is_err(), "{name}");
        }
        assert_eq!(
            relative("./日本語/😀.txt").unwrap(),
            PathBuf::from(r"日本語\😀.txt")
        );
    }

    #[test]
    fn unicode_zip_preserves_existing_output_and_round_trips() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("資料📁");
        fs::create_dir(&folder)?;
        fs::create_dir(folder.join("空"))?;
        fs::write(folder.join("報告.txt"), b"abc")?;
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        File::options()
            .write(true)
            .open(folder.join("報告.txt"))?
            .set_modified(time)?;
        fs::write(root.path().join("資料📁.zip"), b"existing")?;
        let name = Job::new(Mode::Zip(6)).process(vec![folder])?;
        assert_eq!(name, "資料📁 (1).zip");
        assert_eq!(fs::read(root.path().join("資料📁.zip"))?, b"existing");
        let result = Job::new(Mode::Extract).process(vec![root.path().join(name)])?;
        let dir = root.path().join(result).join("資料📁");
        assert!(dir.join("空").is_dir());
        assert_eq!(fs::read(dir.join("報告.txt"))?, b"abc");
        assert_eq!(fs::metadata(dir.join("報告.txt"))?.modified()?, time);
        Ok(())
    }

    #[test]
    fn cancelled_transfer_writes_nothing() {
        let job = Job::new(Mode::Zip(6));
        job.cancelled.store(true, Relaxed);
        let mut target = Vec::new();
        assert!(job.copy(&b"abc"[..], &mut target, 3, &mut [0; 16]).is_err());
        assert!(target.is_empty());
    }
}
