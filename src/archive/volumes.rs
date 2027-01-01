//! WPF版と同じバイト単位の分割書庫。番号は .001 から始まり、
//! 先頭のファイルを最後に公開する。展開時は全体を結合した一時ファイルを作らない。
use super::*;
use std::io::{Seek, SeekFrom};
use std::os::windows::fs::OpenOptionsExt;
use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;

const MAX_PARTS: u64 = 10_000;

fn numbered(base: &Path, index: u64) -> PathBuf {
    let mut path = base.as_os_str().to_owned();
    path.push(format!(".{index:03}"));
    path.into()
}

// 最後の次の番号を調べる際、.999 → .1000 など桁数が増える境界で
// ファイル名の上限を超えるなら、その番号のファイルは存在し得ない。
fn possible_next_part(base: &Path, index: u64) -> bool {
    if !matches!(index, 1000 | 10_000) {
        return true;
    }
    numbered(base, index)
        .file_name()
        .and_then(OsStr::to_str)
        .is_none_or(|name| name.encode_utf16().count() <= 255)
}

pub fn archive_path(path: &Path) -> PathBuf {
    if path.extension().is_some_and(|e| e == "001") {
        path.with_extension("")
    } else {
        path.to_owned()
    }
}

impl Job {
    pub(super) fn split(
        &self,
        output: &Path,
        destination: &Path,
        stem: &std::ffi::OsStr,
        extension: &str,
    ) -> io::Result<OsString> {
        let mut input = File::open(output)?;
        let mut remaining = input.metadata()?.len();
        let count = remaining.div_ceil(self.part_size);
        if !(1..=MAX_PARTS).contains(&count) {
            return Err(io::Error::other(
                "分割数が範囲外です。分割サイズを大きくしてください",
            ));
        }
        validate_output_name(stem, extension, count)?;
        self.split_total.store(remaining, Relaxed);
        let mut buf = vec![0; 128 * 1024];
        for index in 1..=count {
            self.check()?;
            let mut writer = File::create_new(numbered(output, index))?;
            let mut left = remaining.min(self.part_size);
            while left > 0 {
                self.check()?;
                let n = left.min(buf.len() as u64) as usize;
                input.read_exact(&mut buf[..n])?;
                writer.write_all(&buf[..n])?;
                left -= n as u64;
                remaining -= n as u64;
                self.split_done.fetch_add(n as u64, Relaxed);
            }
            writer.flush()?;
        }
        'candidate: for suffix in 0..10_000 {
            self.check()?;
            let mut name = stem.to_owned();
            if suffix != 0 {
                name.push(format!(" ({suffix})"));
                validate_output_name(&name, extension, count)?;
            }
            name.push(extension);
            let base = destination.join(&name);
            if base.try_exists()? {
                continue;
            }
            // 最後の次の番号が既にあれば、無関係なファイルを連結しないよう別名にする。
            for index in 1..=count + 1 {
                self.check()?;
                if index > count && !possible_next_part(&base, index) {
                    break;
                }
                if numbered(&base, index).try_exists()? {
                    continue 'candidate;
                }
            }
            self.publish_parts(output, &base, count, |_| Ok(()))?;
            name.push(".001");
            return Ok(name);
        }
        Err(io::Error::other("分割書庫の出力名を決められません"))
    }

    // .001 が現れるまでは読み手に未完成の書庫を渡さない。途中で競合したら、
    // 今回移動した実体だけを保持中のハンドルで巻き戻す。既存の同名片は触らない。
    fn publish_parts(
        &self,
        output: &Path,
        base: &Path,
        count: u64,
        mut before: impl FnMut(u64) -> io::Result<()>,
    ) -> io::Result<()> {
        crate::journal::publication::Batch::run(|batch| {
            for index in (1..=count).rev() {
                before(index)?;
                if index == 1 {
                    self.finishing.store(true, Relaxed);
                    if possible_next_part(base, count + 1)
                        && numbered(base, count + 1).try_exists()?
                    {
                        return Err(io::ErrorKind::AlreadyExists.into());
                    }
                }
                self.check()?;
                batch.file(&numbered(output, index), numbered(base, index), None)?;
            }
            Ok(())
        })
    }
}

// ZIPは末尾、7zは先頭も参照する。現在の分割片だけを開き、必要な位置へ移動する。
pub(super) struct Reader {
    base: PathBuf,
    part_size: u64,
    length: u64,
    cursor: u64,
    index: u64,
    current: File,
}

fn open_part(path: &Path) -> io::Result<(File, u64)> {
    let file = File::options()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(path)?;
    let m = file.metadata()?;
    if !m.is_file() || m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 || m.len() == 0 {
        return Err(io::Error::other("分割書庫に空のファイルやリンクがあります"));
    }
    Ok((file, m.len()))
}

impl Reader {
    pub(super) fn open(path: &Path, job: &Job) -> io::Result<Self> {
        let base = archive_path(path);
        let split = base != path;
        let (current, mut length) = if split {
            open_part(path)?
        } else {
            let file = File::open(path)?;
            let length = file.metadata()?.len();
            (file, length)
        };
        let part_size = length.max(1);
        if split {
            for i in 2..=MAX_PARTS + 1 {
                job.check()?;
                if !possible_next_part(&base, i) {
                    break;
                }
                let (_, n) = match open_part(&numbered(&base, i)) {
                    Err(e) if e.kind() == io::ErrorKind::NotFound => break,
                    result => result?,
                };
                if i > MAX_PARTS || n > part_size || !length.is_multiple_of(part_size) {
                    return Err(io::Error::other("分割サイズまたはファイル数が不正です"));
                }
                length = length
                    .checked_add(n)
                    .ok_or_else(|| io::Error::other("書庫が大きすぎます"))?;
            }
        }
        Ok(Self {
            base,
            part_size,
            length,
            cursor: 0,
            index: 1,
            current,
        })
    }

    pub(super) fn len(&self) -> u64 {
        self.length
    }

    fn select(&mut self, index: u64) -> io::Result<()> {
        if self.index != index {
            let (file, size) = open_part(&numbered(&self.base, index))?;
            // 分割片を開き直した際も、当初の位置計算が有効か同じハンドルで検査する。
            // 末尾の一部だけを参照する場合でも、差し替わった長さを見逃さない。
            let expected = (self.length - self.part_size * (index - 1)).min(self.part_size);
            if size != expected {
                return Err(io::Error::other("分割サイズまたはファイル数が不正です"));
            }
            self.current = file;
            self.index = index;
        }
        Ok(())
    }
}

impl Read for Reader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.cursor >= self.length || buf.is_empty() {
            return Ok(0);
        }
        let index = self.cursor / self.part_size + 1;
        self.select(index)?;
        let left = (self.length - self.cursor).min(self.part_size - self.cursor % self.part_size);
        let n = left.min(buf.len() as u64) as usize;
        let got = self.current.read(&mut buf[..n])?;
        if got == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "書庫の途中でデータが途切れています",
            ));
        }
        self.cursor += got as u64;
        Ok(got)
    }
}

impl Seek for Reader {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let position = match pos {
            SeekFrom::Current(0) => return Ok(self.cursor),
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(n) => self.cursor.checked_add_signed(n),
            SeekFrom::End(n) => self.length.checked_add_signed(n),
        }
        .ok_or_else(|| io::Error::other("書庫内の位置が不正です"))?;
        if position < self.length {
            let index = position / self.part_size + 1;
            self.select(index)?;
            self.current
                .seek(SeekFrom::Start(position % self.part_size))?;
        }
        self.cursor = position;
        Ok(position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopened_part_must_keep_its_original_size_for_seek_and_read() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let base = temp.path().join("資料.zip");
        let first = numbered(&base, 1);
        let last = numbered(&base, 2);
        fs::write(&first, b"1234")?;
        fs::write(&last, b"56")?;
        let mut reader = Reader::open(&first, &Job::new(Mode::Here))?;
        fs::write(&last, b"567")?;
        assert!(reader.seek(SeekFrom::Start(4)).is_err());
        let mut bytes = [0; 4];
        reader.read_exact(&mut bytes)?;
        assert_eq!(&bytes, b"1234");
        assert!(reader.read_exact(&mut bytes[..1]).is_err());
        Ok(())
    }

    #[test]
    fn mixed_split_zip_and_7z_publish_only_after_both_validate() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let source = root.join("中身.txt");
        fs::write(&source, b"contents")?;
        let mut archives = Vec::new();
        for (mode, name) in [(Mode::Zip(0), "先頭"), (Mode::Seven(0), "次")] {
            let mut pack = Job::new(mode);
            pack.stem = Some(name.into());
            pack.part_size = 16;
            archives.push(root.join(pack.process(vec![source.clone()])?));
        }
        let dest = tempfile::tempdir()?;
        Job::new(Mode::Extract).process_to(&archives, dest.path())?;
        for name in ["先頭", "次"] {
            assert_eq!(
                fs::read(dest.path().join(name).join("中身.txt"))?,
                b"contents"
            );
        }
        for _ in 0..2 {
            let mut selection = archives.clone();
            let second = &archives[1];
            let bad = root.join(if archive_path(second).extension().unwrap() == "zip" {
                "破損.zip.001"
            } else {
                "破損.7z.001"
            });
            selection[1] = bad.clone();
            // 先頭片だけの破損と、空の後続片は異なる箇所で失敗する。
            for with_empty_part in [false, true] {
                fs::write(&bad, fs::read(second)?)?;
                if with_empty_part {
                    fs::write(numbered(&archive_path(&bad), 2), [])?;
                }
                let dest = tempfile::tempdir()?;
                let job = Job::new(Mode::Extract);
                let error = job
                    .process_to(&selection, dest.path())
                    .unwrap_err()
                    .to_string();
                assert!(
                    error.contains(&format!(
                        "{} (2 / 2)",
                        bad.file_name().unwrap().to_string_lossy()
                    )),
                    "{error}"
                );
                assert!(error.contains(&crate::language::fill(
                    "出力前に中止しました。未出力 {0} 件",
                    2
                )));
                assert!(job.output_report().is_none());
                assert_eq!(fs::read_dir(dest.path())?.count(), 0);
            }
            archives.reverse();
        }
        Ok(())
    }

    #[test]
    fn late_part_collision_and_cancel_roll_back_only_our_volumes() -> io::Result<()> {
        for conflict in [0, 1, 2, 4] {
            let temp = tempfile::tempdir()?;
            let staged = temp.path().join("result");
            let dest = temp.path().join("資料.7z");
            let job = Job::new(Mode::Seven(5));
            for i in 1..=3 {
                fs::write(numbered(&staged, i), [i as u8])?;
            }
            let result = job.publish_parts(&staged, &dest, 3, |i| {
                if i == 2 {
                    assert!(numbered(&dest, 3).try_exists()?);
                    assert!(!numbered(&dest, 1).try_exists()?);
                    if conflict == 0 {
                        job.cancelled.store(true, Relaxed);
                    } else {
                        fs::write(numbered(&dest, conflict), b"other")?;
                    }
                }
                Ok(())
            });
            assert!(result.is_err());
            for i in 1..=4 {
                if i == conflict {
                    assert_eq!(fs::read(numbered(&dest, i))?, b"other");
                } else {
                    assert!(!numbered(&dest, i).try_exists()?);
                }
            }
        }
        Ok(())
    }

    #[test]
    fn validate_last_part_before_writing_and_skip_impossible_next_number() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("result");
        let mut job = Job::new(Mode::Zip(0));
        job.part_size = 1;
        // 1 バイト分割の仮データで桁が増えるケースを作る。分割片は作成しない。
        for (count, length) in [(1000, 247), (10_000, 246)] {
            let stem = OsString::from("あ".repeat(length));
            validate_output_name(&stem, ".zip", count - 1)?;
            let base = PathBuf::from(&stem).with_extension("zip");
            assert!(!possible_next_part(&base, count));
            assert!(possible_next_part(Path::new("短い.zip"), count));
            fs::write(&source, vec![0; count as usize])?;
            let error = job.split(&source, temp.path(), &stem, ".zip").unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
            assert_eq!(fs::read_dir(temp.path())?.count(), 1);
        }
        Ok(())
    }

    #[test]
    fn both_formats_split_and_seek_across_parts_without_overwriting() -> io::Result<()> {
        for (mode, ext) in [(Mode::Zip(0), "zip"), (Mode::Seven(0), "7z")] {
            let temp = tempfile::tempdir()?;
            let root = temp.path();
            let source = root.join("資料.txt");
            let content: Vec<u8> = (0..6500).map(|i| (i % 251) as u8).collect();
            fs::write(&source, &content)?;
            let occupied = root.join(format!("分割.{ext}.002"));
            fs::write(&occupied, b"existing")?;
            let mut job = Job::new(mode);
            job.stem = Some("分割".into());
            job.part_size = 1024;
            let entry = root.join(job.process(vec![source])?);
            assert_eq!(entry, root.join(format!("分割 (1).{ext}.001")));
            assert_eq!(fs::read(occupied)?, b"existing");
            assert_eq!(entry.metadata()?.len(), 1024);
            assert_eq!(job.split_total.load(Relaxed), job.split_done.load(Relaxed));
            let output = Job::new(Mode::Extract).process(vec![entry.clone()])?;
            assert_eq!(output, "分割 (1)");
            assert_eq!(fs::read(root.join(output).join("資料.txt"))?, content);
            // このテスト専用の一部だけを別名にして、欠落時に出力が公開されないことも確認。
            let second = numbered(&archive_path(&entry), 2);
            fs::rename(&second, root.join("別の場所"))?;
            let dest = tempfile::tempdir()?;
            assert!(
                Job::new(Mode::Here)
                    .process_to(&[entry], dest.path())
                    .is_err()
            );
            assert_eq!(fs::read_dir(dest.path())?.count(), 0);
        }
        Ok(())
    }

    #[test]
    fn custom_lzma_settings_and_cancelled_split() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("文書.txt");
        fs::write(&source, b"abc")?;
        let mut job = Job::new(Mode::Seven(3));
        job.seven.dictionary = 1;
        job.seven.word = 64;
        job.seven.threads = 2;
        let name = job.process(vec![source.clone()])?;
        let archive = temp.path().join(name);
        let output = Job::new(Mode::Here).process(vec![archive.clone()])?;
        assert_eq!(fs::read(temp.path().join(output))?, b"abc");
        job.cancelled.store(true, Relaxed);
        job.part_size = 1024;
        assert_eq!(
            job.split(&archive, temp.path(), "test".as_ref(), ".7z")
                .unwrap_err()
                .kind(),
            io::ErrorKind::Interrupted
        );
        assert!(!temp.path().join("test.7z.001").exists());
        Ok(())
    }
}
