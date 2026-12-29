//! 7z の複数項目を同じ圧縮ブロックにまとめる。入力は一度に 1 ファイルだけ開く。
use super::*;
use std::os::windows::fs::OpenOptionsExt;
use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;

// 大量の項目を一度にライブラリに渡さず、個別の展開で読み直す範囲も制限する。
// 入力データをこのサイズ分メモリに確保するわけではない。
const MAX_ENTRIES: usize = 256;
const MAX_BYTES: u64 = 64 * 1024 * 1024;

fn block_length(inputs: &[Input]) -> usize {
    let mut size = 0;
    let mut count = 0;
    for input in inputs.iter().take(MAX_ENTRIES) {
        let bytes = input.size.unwrap_or_default();
        if bytes > MAX_BYTES - size {
            break;
        }
        size += bytes;
        count += 1;
    }
    // 制限より大きな 1 ファイルは従来の単独ブロックで処理する。
    count.max(1)
}

struct Source<'a> {
    job: &'a Job,
    path: Option<PathBuf>,
    file: Option<BufReader<File>>,
    remaining: u64,
}

impl Read for Source<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.job.check()?;
        if buf.is_empty() {
            return Ok(0);
        }
        if let Some(path) = self.path.take() {
            // 列挙から読み込みまでの間にリンクや別種の項目に変わっていないか確認する。
            let file = File::options()
                .read(true)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
                .open(path)?;
            let metadata = file.metadata()?;
            if !metadata.is_file()
                || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
                || metadata.len() != self.remaining
            {
                return Err(io::Error::other("圧縮する項目が変更されました"));
            }
            self.file = Some(BufReader::with_capacity(128 * 1024, file));
        }
        let Some(file) = &mut self.file else {
            return Ok(0);
        };
        let n = file.read(buf)?;
        if n == 0 {
            // ライブラリはすべてのリーダーをブロックの末尾まで保持する。
            // ここでハンドルとバッファを返し、次のファイルへ進む。
            self.file = None;
            if self.remaining != 0 {
                return Err(io::Error::other("圧縮中にファイルが短くなりました"));
            }
        }
        self.remaining = self
            .remaining
            .checked_sub(n as u64)
            .ok_or_else(|| io::Error::other("圧縮中にファイルが大きくなりました"))?;
        self.job.bytes.fetch_add(n as u64, Relaxed);
        Ok(n)
    }
}

fn entry(job: &Job, input: Input) -> (ArchiveEntry, Source<'_>) {
    let mut entry = if input.size.is_some() {
        ArchiveEntry::new_file(&input.name)
    } else {
        ArchiveEntry::new_directory(&input.name)
    };
    entry.has_last_modified_date = true;
    entry.last_modified_date = input.modified.into();
    let source = Source {
        job,
        path: input.size.map(|_| input.path),
        file: None,
        remaining: input.size.unwrap_or_default(),
    };
    (entry, source)
}

pub(super) fn write(
    job: &Job,
    writer: &mut ArchiveWriter<impl Write + std::io::Seek>,
    files: Vec<Input>,
) -> io::Result<()> {
    // WPF ArchiveCreation.WriteSevenZip と同じく、スレッドを明示した場合
    // （1 を含む）または暗号化した場合にソリッド圧縮を使う。
    let solid = job.seven.threads != 0 || !job.password.is_empty();
    let mut inputs = files.into_iter();
    while !inputs.as_slice().is_empty() {
        job.check()?;
        let count = if solid {
            block_length(inputs.as_slice())
        } else {
            1
        };
        let multiple = inputs.as_slice()[..count]
            .iter()
            .filter(|input| input.size.is_some_and(|size| size > 0))
            .nth(1)
            .is_some();
        let block = inputs.by_ref().take(count);
        if multiple {
            let (entries, readers) = block
                .map(|input| {
                    let (mut entry, source) = entry(job, input);
                    entry.has_stream = source.remaining > 0;
                    (entry, sevenz_rust2::SourceReader::new(source))
                })
                .unzip();
            // push_archive_entries は圧縮結果を出力先へ逐次書き込む。
            writer
                .push_archive_entries(entries, readers)
                .map_err(failure)?;
            job.done.fetch_add(count as u64, Relaxed);
        } else {
            for input in block {
                job.check()?;
                let (entry, source) = entry(job, input);
                let source = entry.has_stream.then_some(source);
                writer.push_archive_entry(entry, source).map_err(failure)?;
                job.done.fetch_add(1, Relaxed);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(size: u64) -> Input {
        Input {
            path: PathBuf::from("sample.txt"),
            name: "sample.txt".into(),
            size: Some(size),
            modified: 0,
        }
    }

    #[test]
    fn blocks_are_bounded_by_count_and_total_input_size() {
        let files: Vec<_> = (0..=MAX_ENTRIES).map(|_| input(1)).collect();
        assert_eq!(block_length(&files), MAX_ENTRIES);
        assert_eq!(
            block_length(&[input(10), input(MAX_BYTES - 10), input(1)]),
            2
        );
        assert_eq!(block_length(&[input(u64::MAX), input(1)]), 1);
    }

    #[test]
    fn solid_sources_open_on_demand_release_at_eof_and_reject_changed_sizes() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("sample.txt");
        let job = Job::new(Mode::Seven(1));
        let source = || {
            entry(
                &job,
                Input {
                    path: path.clone(),
                    ..input(3)
                },
            )
            .1
        };
        let mut reader = source();
        assert!(reader.file.is_none());
        fs::write(&path, b"abc")?;
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes)?;
        assert_eq!(bytes, b"abc");
        assert!(reader.file.is_none());
        assert_eq!(reader.read(&mut [0; 8])?, 0);
        fs::write(&path, b"different")?;
        assert!(source().read(&mut [0; 8]).is_err());
        job.cancelled.store(true, Relaxed);
        assert_eq!(
            source().read(&mut [0; 8]).unwrap_err().kind(),
            io::ErrorKind::Interrupted
        );
        Ok(())
    }

    #[test]
    fn explicit_threads_or_password_enable_solid_blocks_and_round_trip() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let source = root.path().join("資料");
        fs::create_dir_all(source.join("空のフォルダー"))?;
        fs::write(source.join("最初.txt"), b"first")?;
        fs::write(source.join("空.txt"), b"")?;
        fs::write(source.join("最後📁.txt"), b"last")?;
        for (threads, password, solid) in [
            (0, "", false),
            (1, "", true),
            (2, "", true),
            (0, "テスト用", true),
        ] {
            let mut job = Job::new(Mode::Seven(1));
            job.seven.threads = threads;
            job.password.push_str(password);
            let path = root.path().join(job.process(vec![source.clone()])?);
            let reader = job.seven_reader(File::open(&path)?)?;
            assert_eq!(reader.archive().is_solid, solid);
            assert_eq!(reader.archive().files.len(), 5);
            assert_eq!(job.done.load(Relaxed), 5);
            assert_eq!(job.bytes.load(Relaxed), 9);
            drop(reader);
            let dest = tempfile::tempdir()?;
            let mut extract = Job::new(Mode::Here);
            extract.password.push_str(password);
            extract.process_to(&[path], dest.path())?;
            let output = dest.path().join("資料");
            assert!(output.join("空のフォルダー").is_dir());
            assert_eq!(fs::metadata(output.join("空.txt"))?.len(), 0);
            assert_eq!(fs::read(output.join("最初.txt"))?, b"first");
            assert_eq!(fs::read(output.join("最後📁.txt"))?, b"last");
        }
        Ok(())
    }
}
