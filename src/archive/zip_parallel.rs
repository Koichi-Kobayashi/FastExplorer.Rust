//! 圧縮をファイル単位で分担し、ZIP への書き出しは列挙順に 1 本だけで行う。
//! 連続する小さな入力がない場合は並列用のスレッドもメモリも確保しない。
use super::*;
use std::{
    io::{Cursor, Seek},
    sync::mpsc,
    thread,
};

const MAX_BYTES: u64 = 4 << 20;
pub(super) const MAX_THREADS: u32 = 8;

pub(super) fn threads(requested: u32, cpus: u32) -> u32 {
    let limit = cpus.clamp(1, MAX_THREADS);
    if requested == 0 {
        // WPF の ArchiveCreation.ZipDefaultThreads と同じ上限。
        limit.min(4)
    } else {
        requested.min(limit)
    }
}

// ディレクトリ、巨大なファイル、無圧縮は直接出力。自動時は極小の入力で
// ファイルごとのキューと書庫ヘッダー作成がかえって遅くなるのを避ける。
fn eligible(input: &Input, automatic: bool) -> bool {
    let min = if automatic { 64 * 1024 } else { 1 };
    input
        .size()
        .is_some_and(|len| (min..=MAX_BYTES).contains(&len))
}

type Piece = ZipArchive<Cursor<Vec<u8>>>;
struct Lane {
    send: mpsc::SyncSender<(Input, File)>,
    result: mpsc::Receiver<io::Result<Piece>>,
}

impl Job {
    fn zip_entry<W: Write + Seek>(
        &self,
        archive: &mut ZipWriter<W>,
        input: Input,
        file: Option<File>,
        level: i64,
        buf: &mut [u8],
    ) -> io::Result<()> {
        let options = if level == 0 {
            FileOptions::<()>::default().compression_method(CompressionMethod::Stored)
        } else {
            FileOptions::<()>::default()
                .compression_method(CompressionMethod::Deflated)
                .compression_level(Some(level))
        };
        let options =
            options.last_modified_time(zip_time(input.version.modified).unwrap_or_default());
        if let Some(file) = file {
            let len = input.version.size;
            let mut options = options.large_file(len >= u64::from(u32::MAX));
            if !self.password.is_empty() {
                options = options.with_aes_encryption(zip::AesMode::Aes256, &self.password);
            }
            archive.start_file(input.name, options)?;
            self.copy(file, archive, len, buf)?;
        } else {
            archive.add_directory(input.name, options)?;
        }
        Ok(())
    }

    fn piece(&self, input: Input, file: File, level: i64, buf: &mut [u8]) -> io::Result<Piece> {
        self.check()?;
        // 同時に保持するのは各スレッド 1 件だけ。Deflate の非圧縮ブロック、
        // AES、ローカル名と中央ディレクトリに必要な余裕を先に設ける。
        let bytes = input.version.size as usize;
        let capacity = bytes + bytes / 8 + input.name.len() * 2 + 4096;
        let mut archive = ZipWriter::new(Cursor::new(Vec::with_capacity(capacity)));
        self.zip_entry(&mut archive, input, Some(file), level, buf)?;
        Ok(archive.finish_into_readable()?)
    }
}

fn start<'scope>(
    scope: &'scope thread::Scope<'scope, '_>,
    job: &'scope Job,
    level: i64,
) -> io::Result<Lane> {
    let (send, input) = mpsc::sync_channel(1);
    let (output, result) = mpsc::sync_channel(1);
    thread::Builder::new()
        .name("zip".into())
        .spawn_scoped(scope, move || {
            let mut buf = vec![0; 128 * 1024];
            while let Ok((item, file)) = input.recv() {
                if output.send(job.piece(item, file, level, &mut buf)).is_err() {
                    break;
                }
            }
        })?;
    Ok(Lane { send, result })
}

pub(super) fn write(
    job: &Job,
    archive: &mut ZipWriter<BufWriter<File>>,
    files: Vec<Input>,
    level: i64,
) -> io::Result<()> {
    let limit = if level == 0 || files.len() < 2 || job.zip_threads == 1 {
        1
    } else {
        threads(
            job.zip_threads,
            thread::available_parallelism().map_or(1, |n| n.get() as u32),
        )
    } as usize;
    let mut buf = vec![0; 128 * 1024];
    let mut folders = Folders::default();
    let mut files = files.into_iter();
    thread::scope(|scope| {
        let mut lanes = Vec::new();
        while !files.as_slice().is_empty() {
            job.check()?;
            let count = files
                .as_slice()
                .iter()
                .take(limit)
                .take_while(|item| eligible(item, job.zip_threads == 0))
                .count();
            job.active_threads.store(count.max(1) as u32, Relaxed);
            if count < 2 {
                let Some(input) = files.next() else { break };
                job.processing(&input.name);
                let file = folders.open(&input)?;
                job.zip_entry(archive, input, file, level, &mut buf)?;
                job.done.fetch_add(1, Relaxed);
                continue;
            }
            while lanes.len() < count {
                lanes.push(start(scope, job, level)?);
            }
            // フォルダーの保護と版の再確認は元の順序のまま。ワーカーへは
            // 確認が済んだハンドルだけを渡し、パスを再度開かない。
            for (lane, input) in lanes[..count].iter().zip(files.by_ref()) {
                job.check()?;
                job.processing(&input.name);
                let file = folders.open(&input)?.ok_or(io::ErrorKind::InvalidData)?;
                lane.send
                    .send((input, file))
                    .map_err(|_| io::ErrorKind::BrokenPipe)?;
            }
            for lane in &lanes[..count] {
                let piece = lane
                    .result
                    .recv()
                    .map_err(|_| io::ErrorKind::BrokenPipe)??;
                job.check()?;
                archive.merge_archive(piece)?;
                job.done.fetch_add(1, Relaxed);
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_workers_obey_cpu_and_memory_limits() {
        assert_eq!(threads(0, 0), 1);
        assert_eq!(threads(0, 3), 3);
        assert_eq!(threads(0, 64), 4);
        assert_eq!(threads(2, 16), 2);
        assert_eq!(threads(8, 2), 2);
        assert_eq!(threads(64, 64), MAX_THREADS);
    }

    #[test]
    fn parallel_zip_keeps_order_and_aes_across_volumes_and_streamed_entries() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let mut job = Job::new(Mode::Zip(3));
        job.zip_threads = 2;
        job.password.push_str("test");
        job.part_size = 256;
        let mut paths = Vec::new();
        for (i, len) in [0, 96 * 1024, 80 * 1024, 0, 4096, 3]
            .into_iter()
            .enumerate()
        {
            let path = root.join(format!("資料{i}📁.dat"));
            fs::write(&path, vec![i as u8; len])?;
            paths.push(path);
        }
        // 列挙用のスタックから取り出す順に、直接 → 並列 → 直接 → 並列。
        let name = job.process(paths.iter().rev().cloned().collect())?;
        assert_eq!(job.done.load(Relaxed) as usize, paths.len());
        assert_eq!(
            job.active_threads.load(Relaxed),
            threads(
                2,
                thread::available_parallelism().map_or(1, |n| n.get() as u32)
            )
        );
        let reader = volumes::Reader::open(&root.join(name), &job)?;
        assert!(reader.len() > job.part_size);
        let mut archive = ZipArchive::new(BufReader::new(reader))?;
        assert_eq!(archive.len(), paths.len());
        for (i, path) in paths.into_iter().enumerate() {
            let mut member = archive.by_index_decrypt(i, b"test")?;
            assert_eq!(member.name()?, path.file_name().unwrap().to_string_lossy());
            let mut actual = Vec::new();
            member.read_to_end(&mut actual)?;
            assert_eq!(actual, fs::read(path)?);
        }
        Ok(())
    }

    #[test]
    fn worker_failure_does_not_publish_a_partial_zip() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let paths = [root.join("a"), root.join("b")];
        for path in &paths {
            fs::write(path, [1; 512])?;
        }
        let mut job = Job::new(Mode::Zip(1));
        job.zip_threads = 2;
        let inputs = job.inputs(&paths, root)?;
        // 2件目の再照合で失敗。先行ワーカーが実行中でも待機を解除する。
        fs::write(&paths[0], "changed")?;
        assert!(job.compress(inputs, &root.join("staged"), 1).is_err());
        let cancelled = Job::new(Mode::Zip(1));
        let inputs = cancelled.inputs(&paths, root)?;
        cancelled.cancelled.store(true, Relaxed);
        assert_eq!(
            cancelled
                .compress(inputs, &root.join("cancelled"), 1)
                .unwrap_err()
                .kind(),
            io::ErrorKind::Interrupted
        );
        Ok(())
    }
}
