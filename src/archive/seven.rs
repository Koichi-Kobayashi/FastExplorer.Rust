//! 7zもZIPと同じ一時出力・パス検証・進捗管理を使う。展開先は自分で決める。
use super::*;
use sevenz_rust2::{
    ArchiveEntry, ArchiveReader, ArchiveWriter, Password,
    encoder_options::{AesEncoderOptions, Lzma2Options},
};

// 書庫ヘッダーと個々の辞書に設ける上限。プロセス全体のメモリ上限とは異なる。
const DECODER_KIB: usize = 128 * 1024;

struct Source<'a> {
    job: &'a Job,
    file: BufReader<File>,
    remaining: u64,
}

impl Read for Source<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.job.check()?;
        let n = self.file.read(buf)?;
        if n == 0 && self.remaining != 0 && !buf.is_empty() {
            return Err(io::Error::other("圧縮中にファイルが短くなりました"));
        }
        self.remaining = self
            .remaining
            .checked_sub(n as u64)
            .ok_or_else(|| io::Error::other("圧縮中にファイルが大きくなりました"))?;
        self.job.bytes.fetch_add(n as u64, Relaxed);
        Ok(n)
    }
}

fn failure(error: sevenz_rust2::Error) -> io::Error {
    match error {
        sevenz_rust2::Error::PasswordRequired => {
            io::Error::other("展開メニューの「パスワードを指定して展開」を選択してください")
        }
        sevenz_rust2::Error::MaybeBadPassword(_) => {
            io::Error::other("パスワードまたは7zファイルを確認してください")
        }
        sevenz_rust2::Error::Io(e, _) => e,
        other => io::Error::other(format!("7zを処理できませんでした。{other}")),
    }
}

#[derive(Default)]
pub(super) struct Settings {
    pub dictionary: u32,
    pub word: u32,
    pub threads: u32,
}

impl Job {
    fn seven_reader<R: Read + std::io::Seek>(
        &self,
        file: R,
    ) -> io::Result<ArchiveReader<BufReader<R>>> {
        ArchiveReader::new_with_memory_limit(
            BufReader::new(file),
            Password::new(&self.password),
            DECODER_KIB,
        )
        .map_err(failure)
    }

    pub(super) fn compress_seven(
        &self,
        files: Vec<Input>,
        output: &Path,
        level: u32,
    ) -> io::Result<()> {
        let mut writer =
            ArchiveWriter::new(BufWriter::new(File::create_new(output)?)).map_err(failure)?;
        let mut methods = Vec::new();
        if !self.password.is_empty() {
            methods.push(AesEncoderOptions::new(Password::new(&self.password)).into());
            writer.set_encrypt_header(true);
        }
        if level == 0 {
            methods.push(sevenz_rust2::EncoderMethod::COPY.into());
        } else {
            let dictionary = match self.seven.dictionary {
                0 if level < 3 => 1,
                0 => 8,
                value => value,
            } << 20;
            let mut lzma = if self.seven.threads > 1 {
                Lzma2Options::from_level_mt(level, self.seven.threads, u64::from(dictionary) * 2)
            } else {
                Lzma2Options::from_level(level)
            };
            lzma.set_dictionary_size(dictionary);
            lzma.set_cancellation(self.cancelled.clone());
            if self.seven.word > 0 {
                lzma.set_nice_len(self.seven.word);
            }
            methods.push(lzma.into());
        }
        writer.set_content_methods(methods);
        for input in files {
            self.check()?;
            let mut entry = if input.size.is_some() {
                ArchiveEntry::new_file(&input.name)
            } else {
                ArchiveEntry::new_directory(&input.name)
            };
            entry.has_last_modified_date = true;
            entry.last_modified_date = input.modified.into();
            let source = match input.size {
                Some(remaining) => Some(Source {
                    job: self,
                    file: BufReader::with_capacity(128 * 1024, File::open(input.path)?),
                    remaining,
                }),
                None => None,
            };
            writer.push_archive_entry(entry, source).map_err(failure)?;
            self.done.fetch_add(1, Relaxed);
        }
        self.check()?;
        writer.finish()?.flush()?;
        let check = self.seven_reader(File::open(output)?)?;
        if check.archive().files.len() as u64 != self.total.load(Relaxed) {
            return Err(io::Error::other("7zの項目数が一致しません"));
        }
        Ok(())
    }

    pub(super) fn extract_seven(&self, source: &Path, output: &Path) -> io::Result<()> {
        self.ready.store(false, Relaxed);
        let file = volumes::Reader::open(source, self)?;
        let compressed = file.len();
        let before = self.size.load(Relaxed);
        let mut archive = self.seven_reader(file)?;
        for entry in &archive.archive().files {
            self.check()?;
            relative(&entry.name)?;
            let attrs = entry.windows_attributes;
            // Unixのシンボリックリンク、Windowsの再解析ポイント、削除指示は展開しない。
            if entry.is_anti_item
                || attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
                || (attrs >> 16) & 0xf000 == 0xa000
                || (entry.is_directory && entry.size != 0)
            {
                return Err(io::Error::other("リンクまたは未対応の項目を含む7zです"));
            }
            self.account(entry.size)?;
        }
        self.prepare_output(output, compressed, before)?;
        let mut buf = vec![0; 128 * 1024];
        archive
            .for_each_entries(|entry, reader| {
                self.check()?;
                let path = output.join(relative(&entry.name)?);
                if entry.is_directory {
                    fs::create_dir_all(path)?;
                } else {
                    if let Some(parent) = path.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    let mut writer = BufWriter::new(File::create_new(path)?);
                    self.copy(reader, &mut writer, entry.size, &mut buf)?;
                    writer.flush()?;
                    // Windowsが表現できない日時は復元しない。
                    if entry.has_last_modified_date
                        && u64::from(entry.last_modified_date) <= i64::MAX as u64
                    {
                        writer
                            .get_ref()
                            .set_modified(entry.last_modified_date.into())?;
                    }
                }
                self.done.fetch_add(1, Relaxed);
                Ok(true)
            })
            .map_err(failure)
    }
}
