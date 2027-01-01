//! ZIP・7zの入出力。作業用の一時フォルダーで全件を処理し、成功した結果だけを公開する。
mod extraction;
mod input;
mod options;
mod outcome;
mod overwrite;
mod seven;
mod volumes;
use crate::app::SelectedPaths;
use fast_explorer::shell::{publish_unique, validate_name};
use input::{Folders, Input};
pub use options::Options;
use std::{
    ffi::{OsStr, OsString},
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    time::Instant,
};
pub use volumes::archive_path;
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::FileOptions};

// WPF の ArchiveCreation.DefaultName と同じく、元の拡張子も名前に含める。
// ドライブ直下など、複数選択時に親フォルダー名がない場合だけ Archive を使う。
pub(crate) fn default_name(item_or_folder: &Path) -> &OsStr {
    item_or_folder.file_name().unwrap_or(OsStr::new("Archive"))
}

// Windows の名前の上限は、入力欄の文字列ではなく実際のファイル名にかかる。
// 圧縮前は .001、圧縮後は最後の分割番号で検査する（1000 以降は桁が増える）。
fn validate_output_name(stem: &OsStr, extension: &str, last_part: u64) -> io::Result<()> {
    let stem = stem
        .to_str()
        .ok_or_else(|| io::Error::other("出力名を変換できません"))?;
    validate_name(stem)?;
    let name = if last_part == 0 {
        format!("{stem}{extension}")
    } else {
        format!("{stem}{extension}.{last_part:03}")
    };
    validate_name(&name)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Zip(i64),
    Seven(u32),
    Extract,
    Here,
    Smart,
    Choose,
}

impl Mode {
    fn extension(self) -> Option<&'static str> {
        match self {
            Self::Zip(_) => Some(".zip"),
            Self::Seven(_) => Some(".7z"),
            _ => None,
        }
    }

    pub fn packing(self) -> bool {
        self.extension().is_some()
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Zip(_) => "ZIPに圧縮",
            Self::Seven(_) => "7zに圧縮",
            Self::Extract => "同名のフォルダーに展開",
            Self::Here => "ここに展開",
            Self::Smart => "ここに展開（スマート）",
            Self::Choose => "ファイルを展開",
        }
    }
}

// 大きなファイルでも、1回の読み書きごとにメッセージを送ったり画面を再描画したりしない。
pub struct Job {
    pub mode: Mode,
    language: crate::language::Language,
    password: zeroize::Zeroizing<String>,
    part_size: u64,
    seven: seven::Settings,
    extraction: extraction::Settings,
    output: outcome::Published,
    stem: Option<OsString>,
    pub split_total: AtomicU64,
    pub split_done: AtomicU64,
    pub start: Instant,
    pub cancelled: std::sync::Arc<AtomicBool>,
    pub total: AtomicU64,
    pub done: AtomicU64,
    pub bytes: AtomicU64,
    pub size: AtomicU64,
    pub ready: AtomicBool,
    pub finishing: AtomicBool,
    pub confirm: AtomicBool,
    pub approved: AtomicBool,
    // 項目が変わったときだけ更新し、画面側は既存の進捗タイマーで読む。
    current: std::sync::Mutex<String>,
}

impl Job {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            language: crate::language::current(),
            password: Default::default(),
            part_size: 0,
            seven: Default::default(),
            extraction: Default::default(),
            output: Default::default(),
            stem: None,
            split_total: 0.into(),
            split_done: 0.into(),
            start: Instant::now(),
            cancelled: Default::default(),
            total: 0.into(),
            done: 0.into(),
            bytes: 0.into(),
            size: 0.into(),
            ready: false.into(),
            finishing: false.into(),
            confirm: false.into(),
            approved: false.into(),
            current: Default::default(),
        }
    }
    pub(crate) fn current_item(&self) -> Option<String> {
        let name = self.current.try_lock().ok()?;
        (!name.is_empty()).then(|| name.clone())
    }
    fn processing(&self, name: &str) {
        let mut current = self.current.lock().unwrap_or_else(|e| e.into_inner());
        // 同じ領域を繰り返し使い、読み書きのバッファ単位ではロックしない。
        current.clear();
        if name.len() <= 1024 {
            current.push_str(name);
        } else {
            // UNC 等の長い名前も UTF-8 文字の途中で切らず、末尾のファイル名を優先する。
            current.push('…');
            current.push_str(&name[name.ceil_char_boundary(name.len() - 1024)..]);
        }
    }
    pub(crate) fn compression_threads(&self) -> Option<u32> {
        match self.mode {
            Mode::Zip(level) if level > 0 => Some(1),
            Mode::Seven(level) if level > 0 => Some(self.seven.threads.max(1)),
            _ => None,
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

    pub fn run(
        self: &std::sync::Arc<Self>,
        paths: SelectedPaths,
        owner: fast_explorer::shell::picker::Owner,
    ) -> Result<Option<OsString>, String> {
        // パスやOSの詳細を含むエラーは、値を埋め込む前に固定文言だけを翻訳する。
        self.language.with_active(|| self.execute(paths, owner))
    }

    fn execute(
        self: &std::sync::Arc<Self>,
        paths: SelectedPaths,
        owner: fast_explorer::shell::picker::Owner,
    ) -> Result<Option<OsString>, String> {
        let paths = paths.collect();
        if !self.mode.packing() {
            self.enable_prompts();
        }
        if self.mode == Mode::Choose && paths.len() != 1 {
            return Err("ZIPまたは7zファイルを1件選択してください".into());
        }
        if self.mode == Mode::Choose || self.extraction.choose_destination {
            let parent = paths
                .first()
                .and_then(|p| p.parent())
                .ok_or("親フォルダーがありません")?;
            let (destination, new_folder) = if self.mode == Mode::Choose {
                self.ask_destination(&paths[0], parent, owner)
                    .map_err(|e| e.to_string())?
            } else {
                (
                    extraction::browse(owner, parent)?.ok_or("展開をキャンセルしました")?,
                    None,
                )
            };
            let reveal = parent == destination;
            return self
                .process_at(&paths, &destination, new_folder)
                .map(|name| reveal.then_some(name))
                .map_err(|e| e.to_string());
        }
        self.process(paths).map(Some).map_err(|e| e.to_string())
    }

    fn process(&self, paths: Vec<PathBuf>) -> io::Result<OsString> {
        let parent = paths
            .first()
            .and_then(|p| p.parent())
            .ok_or_else(|| io::Error::other("対象がありません"))?;
        self.process_to(&paths, parent)
    }

    fn process_to(&self, paths: &[PathBuf], destination: &Path) -> io::Result<OsString> {
        self.process_at(paths, destination, None)
    }

    fn process_at(
        &self,
        paths: &[PathBuf],
        destination: &Path,
        new_folder: Option<OsString>,
    ) -> io::Result<OsString> {
        self.check()?;
        if new_folder.is_some() && (paths.len() != 1 || self.mode != Mode::Choose) {
            return Err(io::Error::other("ZIPまたは7zファイルを1件選択してください"));
        }
        let first = paths
            .first()
            .ok_or_else(|| io::Error::other("対象がありません"))?;
        if !destination.is_absolute()
            || !first.is_absolute()
            || paths.iter().any(|p| p.parent() != first.parent())
        {
            return Err(io::Error::other("同じフォルダーの項目を選択してください"));
        }
        // 右クリックから直接圧縮する場合も、列挙や一時ファイル作成より先に検査する。
        let packing = if let Some(extension) = self.mode.extension() {
            let stem = if let Some(name) = self.stem.as_deref() {
                name
            } else {
                let source = if paths.len() == 1 {
                    first.as_path()
                } else {
                    first
                        .parent()
                        .ok_or_else(|| io::Error::other("親フォルダーがありません"))?
                };
                default_name(source)
            };
            validate_output_name(stem, extension, u64::from(self.part_size > 0))?;
            Some((stem, extension))
        } else {
            None
        };
        // 先にすべての書庫を専用の一時フォルダーへ展開する。破損や中止で途中まで公開しない。
        let temp = tempfile::Builder::new()
            .prefix(".FastExplorer-")
            .tempdir_in(destination)?;
        if let Some((stem, extension)) = packing {
            let output = temp.path().join("result");
            let files = self.inputs(paths, destination)?;
            match self.mode {
                Mode::Zip(level) => self.compress(files, &output, level)?,
                Mode::Seven(level) => self.compress_seven(files, &output, level)?,
                _ => return Err(io::Error::other("未対応の圧縮形式です")),
            }
            self.check()?;
            if self.part_size > 0 {
                return self.split(&output, destination, stem, extension);
            }
            self.finishing.store(true, Relaxed);
            return publish_unique(&output, destination, stem.to_owned(), extension);
        }

        let mut outputs = Vec::new();
        for (index, source) in paths.iter().enumerate() {
            self.check()?;
            self.processing(&source.file_name().unwrap_or_default().to_string_lossy());
            let archive_path = volumes::archive_path(source);
            let ext = archive_path.extension().unwrap_or_default();
            let output = temp.path().join(index.to_string());
            let result = if ext.eq_ignore_ascii_case("zip") {
                self.extract(source, &output)
            } else if ext.eq_ignore_ascii_case("7z") {
                self.extract_seven(source, &output)
            } else {
                Err(io::Error::other("ZIPまたは7zファイルを選択してください"))
            };
            // ここでは全書庫がまだ一時領域にある。出力の確定後に起きた失敗と区別する。
            result.map_err(|e| outcome::unpack_error(source, index, paths.len(), e))?;
            // 手入力時は検証済みの書庫全体をフォルダー単位で公開する。
            // 同名があっても中身を混ぜず、書庫が壊れていれば空フォルダーも残さない。
            if let Some(name) = new_folder {
                return self.publish_new(
                    vec![(index, output, name, String::new())],
                    destination,
                    if self.extraction.collision == Some(extraction::Collision::Stop) {
                        extraction::Collision::Stop
                    } else {
                        extraction::Collision::Number
                    },
                );
            }
            let mut children = fs::read_dir(&output)?.peekable();
            let first_child = children.next().transpose()?;
            let multiple = children.peek().is_some();
            // 最上位に1項目だけなら二重のフォルダーを作らない。空フォルダーも1項目。
            if self.mode == Mode::Extract || (self.mode == Mode::Smart && multiple) {
                outputs.push((
                    index,
                    output,
                    archive_path.file_stem().unwrap_or_default().to_owned(),
                    String::new(),
                ));
            } else {
                for child in first_child.into_iter().map(Ok).chain(children) {
                    self.check()?;
                    let child = child?;
                    let path = child.path();
                    let (stem, ext) = if child.file_type()?.is_file()
                        && let Some(ext) = path.extension()
                    {
                        (
                            path.file_stem().unwrap_or_default().to_owned(),
                            format!(".{}", ext.to_string_lossy()),
                        )
                    } else {
                        (child.file_name(), String::new())
                    };
                    outputs.push((index, path, stem, ext));
                }
            }
        }
        self.publish_extracted(outputs, destination, paths)
    }

    fn compress(&self, files: Vec<Input>, output: &Path, level: i64) -> io::Result<()> {
        let mut archive = ZipWriter::new(BufWriter::new(File::create_new(output)?));
        let options = if level == 0 {
            FileOptions::<()>::default().compression_method(CompressionMethod::Stored)
        } else {
            FileOptions::<()>::default()
                .compression_method(CompressionMethod::Deflated)
                .compression_level(Some(level))
        };
        let mut buf = vec![0; 128 * 1024];
        let mut folders = Folders::default();
        for input in files {
            self.check()?;
            self.processing(&input.name);
            let options =
                options.last_modified_time(zip_time(input.version.modified).unwrap_or_default());
            if let Some(file) = folders.open(&input)? {
                let len = input.version.size;
                let mut options = options.large_file(len >= u64::from(u32::MAX));
                if !self.password.is_empty() {
                    options = options.with_aes_encryption(zip::AesMode::Aes256, &self.password);
                }
                archive.start_file(input.name, options)?;
                self.copy(file, &mut archive, len, &mut buf)?;
            } else {
                archive.add_directory(input.name, options)?;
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
        let file = volumes::Reader::open(source, self)?;
        let compressed = file.len();
        let before = self.size.load(Relaxed);
        self.ready.store(false, Relaxed);
        let mut archive = ZipArchive::new(BufReader::new(file))?;
        let mut encrypted = false;
        // 危険なパスやリンクが1件でもあれば、書き込み開始前に中止する。
        for i in 0..archive.len() {
            self.check()?;
            let entry = archive.by_index_data(i)?;
            encrypted |= entry.encrypted();
            if entry.is_symlink() || entry.enclosed_name().is_none() {
                return Err(io::Error::other(
                    "リンクや不正なパスを含むZIPには対応していません",
                ));
            }
            relative(&entry.name()?)?;
            self.account(entry.size())?;
        }
        let entered = if encrypted && self.password.is_empty() {
            Some(self.ask_password(source)?)
        } else {
            None
        };
        let password = entered.as_ref().unwrap_or(&self.password);
        self.prepare_output(output, compressed, before)?;
        let mut buf = vec![0; 128 * 1024];
        for i in 0..archive.len() {
            self.check()?;
            let mut entry = if archive.by_index_data(i)?.encrypted() {
                archive
                    .by_index_decrypt(i, password.as_bytes())
                    .map_err(|e| {
                        io::Error::other(crate::language::fill(
                            "パスワードまたはZIPを確認してください。{0}",
                            e,
                        ))
                    })?
            } else {
                archive.by_index(i)?
            };
            let name = entry.name()?;
            let path = output.join(relative(&name)?);
            self.processing(&name);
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

    fn prepare_output(&self, output: &Path, compressed: u64, before: u64) -> io::Result<()> {
        let size = self.size.load(Relaxed);
        if size > 1024 * 1024 * 1024
            || size.saturating_sub(before) > compressed.saturating_mul(100)
            || self.total.load(Relaxed) > 100_000
        {
            self.approved.store(false, Relaxed);
            self.confirm.store(true, Relaxed);
            while !self.approved.load(Relaxed) {
                self.check()?;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            self.confirm.store(false, Relaxed);
        }
        self.ready.store(true, Relaxed);
        fs::create_dir(output)?;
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
    fn protected_archives_publish_only_after_correct_password() -> io::Result<()> {
        for mode in [Mode::Zip(1), Mode::Seven(1)] {
            let root = tempfile::tempdir()?;
            let file = root.path().join("資料📕.txt");
            fs::write(&file, b"document")?;
            let job = |mode, password: &str| {
                let mut job = Job::new(mode);
                job.password.push_str(password);
                job
            };
            let pass = "テスト専用🔑";
            let packed = root
                .path()
                .join(job(mode, pass).process(vec![file.clone()])?);
            let dest = tempfile::tempdir()?;
            for wrong in ["", "別のテスト"] {
                assert!(
                    job(Mode::Extract, wrong)
                        .process_to(std::slice::from_ref(&packed), dest.path())
                        .is_err()
                );
                assert_eq!(fs::read_dir(dest.path())?.count(), 0);
            }
            let name = job(Mode::Here, pass).process_to(&[packed], dest.path())?;
            assert_eq!(fs::read(dest.path().join(name))?, fs::read(&file)?);
        }
        Ok(())
    }

    #[test]
    fn seven_preserves_times_empty_items_and_progress() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("資料📁");
        fs::create_dir_all(folder.join("空"))?;
        fs::write(folder.join("空.txt"), b"")?;
        let report = folder.join("報告.txt");
        fs::write(&report, b"abc")?;
        let original = report.metadata()?.modified()?;
        let job = Job::new(Mode::Seven(5));
        let output = root.path().join(job.process(vec![folder])?);
        assert_eq!(job.bytes.load(Relaxed), 3);
        assert_eq!(job.done.load(Relaxed), 4);
        assert_eq!(output.file_name().unwrap(), "資料📁.7z");
        let extract = Job::new(Mode::Smart);
        let name = extract.process(vec![output])?;
        let dir = root.path().join(name);
        assert!(dir.join("空").is_dir());
        assert_eq!(fs::read(dir.join("空.txt"))?, b"");
        assert_eq!(fs::read(dir.join("報告.txt"))?, b"abc");
        assert_eq!(fs::metadata(dir.join("報告.txt"))?.modified()?, original);
        assert_eq!(extract.bytes.load(Relaxed), 3);
        assert_eq!(extract.done.load(Relaxed), 4);
        Ok(())
    }

    #[test]
    fn seven_rejects_invalid_relative_names_before_publication() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let packed = root.path().join("test.7z");
        let mut writer = sevenz_rust2::ArchiveWriter::new(File::create_new(&packed)?)
            .map_err(io::Error::other)?;
        writer
            .push_archive_entry::<File>(sevenz_rust2::ArchiveEntry::new_directory("../外"), None)
            .map_err(io::Error::other)?;
        writer.finish()?;
        let dest = tempfile::tempdir()?;
        assert!(
            Job::new(Mode::Here)
                .process_to(&[packed], dest.path())
                .is_err()
        );
        assert_eq!(fs::read_dir(dest.path())?.count(), 0);
        Ok(())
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
    fn wpf_archive_default_names_preserve_extensions_and_use_the_parent() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let folder = temp.path().join("資料📁.2026");
        fs::create_dir(&folder)?;
        let first = folder.join("見積.最終.txt");
        let second = folder.join("付録");
        fs::write(&first, b"sample")?;
        fs::create_dir(&second)?;

        for (mode, extension) in [(Mode::Zip(0), "zip"), (Mode::Seven(0), "7z")] {
            let single = Job::new(mode).process(vec![first.clone()])?;
            assert_eq!(single, OsString::from(format!("見積.最終.txt.{extension}")));
            let many = Job::new(mode).process(vec![first.clone(), second.clone()])?;
            assert_eq!(many, OsString::from(format!("資料📁.2026.{extension}")));
            let repeated = Job::new(mode).process(vec![second.clone(), first.clone()])?;
            assert_eq!(
                repeated,
                OsString::from(format!("資料📁.2026 (1).{extension}"))
            );
            assert!(folder.join(many).is_file());
        }
        Ok(())
    }

    #[test]
    fn reject_long_automatic_and_custom_archive_names_before_accessing_inputs() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        // 入力も出力先も未作成。ファイル操作より先に、名前のエラーになることを確認する。
        let destination = temp.path().join("未作成");
        let long = "あ".repeat(252);
        let single = temp.path().join(&long);
        let many = [single.join("A"), single.join("B")];
        for paths in [std::slice::from_ref(&single), &many[..]] {
            let result = Job::new(Mode::Zip(6)).process_to(paths, &destination);
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidInput);
        }
        let mut custom = Job::new(Mode::Seven(5));
        custom.stem = Some("あ".repeat(249).into());
        custom.part_size = 1024;
        let result = custom.process_to(&[temp.path().join("A")], &destination);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(fs::read_dir(temp.path())?.count(), 0);
        Ok(())
    }

    #[test]
    fn wpf_archive_default_names_at_roots_do_not_include_the_drive_or_share() {
        assert_eq!(default_name(Path::new(r"C:\")), "Archive");
        assert_eq!(default_name(Path::new(r"\\server\share\")), "Archive");
        assert_eq!(default_name(Path::new(r"C:\資料.2026\")), "資料.2026");
    }

    #[test]
    fn smart_unwraps_single_item_and_here_preserves_extensions() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let file = root.join("資料.txt");
        fs::write(&file, "original")?;
        let zip = root.join(Job::new(Mode::Zip(6)).process(vec![file.clone()])?);
        fs::write(&file, "new")?;
        assert_eq!(
            Job::new(Mode::Smart).process(vec![zip.clone()])?,
            "資料 (1).txt"
        );
        assert_eq!(fs::read_to_string(&file)?, "new");
        assert_eq!(fs::read_to_string(root.join("資料 (1).txt"))?, "original");
        let dest = tempfile::tempdir()?;
        let receiver = Job::new(Mode::Choose);
        assert_eq!(receiver.process_to(&[zip], dest.path())?, "資料.txt");
        assert_eq!(
            fs::read_to_string(dest.path().join("資料.txt"))?,
            "original"
        );
        let empty = root.join("空");
        fs::create_dir(&empty)?;
        let many = root.join(Job::new(Mode::Zip(6)).process(vec![file, empty])?);
        let folder = Job::new(Mode::Smart).process(vec![many.clone()])?;
        assert_eq!(folder, root.file_name().unwrap());
        assert!(root.join(folder).join("空").is_dir());
        Job::new(Mode::Here).process(vec![many])?;
        assert!(root.join("空 (1)").is_dir());
        assert_eq!(fs::read_to_string(root.join("資料 (2).txt"))?, "new");
        Ok(())
    }

    #[test]
    fn archive_progress_keeps_the_last_item_and_valid_unicode() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("資料😀.txt");
        fs::write(&path, b"test")?;
        for mode in [Mode::Zip(1), Mode::Seven(1)] {
            let job = Job::new(mode);
            let archive = root.path().join(job.process(vec![path.clone()])?);
            assert_eq!(job.current_item().as_deref(), Some("資料😀.txt"));
            let unpack = Job::new(Mode::Extract);
            unpack.process(vec![archive])?;
            assert_eq!(unpack.current_item().as_deref(), Some("資料😀.txt"));
            unpack.processing(&format!("{}資料😀.txt", "長い😀/".repeat(300)));
            let tail = unpack.current_item().unwrap();
            assert!(tail.len() <= 1027 && tail.ends_with("資料😀.txt"));
        }
        Ok(())
    }

    #[test]
    fn bad_second_zip_prevents_publication_of_first() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let source = root.join("test.txt");
        fs::write(&source, "test")?;
        let good = root.join(Job::new(Mode::Zip(1)).process(vec![source])?);
        let bad = root.join("bad.zip");
        fs::write(&bad, "invalid")?;
        let dest = tempfile::tempdir()?;
        let error = Job::new(Mode::Here)
            .process_to(&[good, bad], dest.path())
            .unwrap_err();
        assert!(error.to_string().contains("bad.zip (2 / 2)"));
        assert!(dest.path().read_dir()?.next().is_none());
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
