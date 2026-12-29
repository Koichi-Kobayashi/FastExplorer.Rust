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

// lzma-rust2 0.27 の WorkPool::new が受け付ける並列数に合わせる。
pub(super) fn thread_limit(available: usize) -> u32 {
    available.clamp(1, 256) as u32
}

impl Settings {
    // 見積もりと実際の圧縮で辞書・単語サイズと入力の分割単位を揃える。
    fn encoder(&self, level: u32) -> (lzma_rust2::LzmaOptions, u64) {
        let mut options = lzma_rust2::LzmaOptions::with_preset(level);
        let preset_dictionary = options.dict_size;
        options.dict_size = match self.dictionary {
            0 if level < 3 => 1,
            0 => 8,
            value => value,
        } << 20;
        if self.word > 0 {
            options.nice_len = self.word;
        }
        // sevenz-rust2 0.30 の from_level_mt は set_dictionary_size より先に
        // プリセットの辞書サイズを下限にしてチャンクサイズを決定する。
        let chunk = (u64::from(options.dict_size) * 2).max(u64::from(preset_dictionary));
        (options, chunk)
    }

    pub(super) fn estimated_bytes(&self, level: u32) -> u64 {
        let (options, chunk) = self.encoder(level);
        // 自動 (0) は従来どおり単一エンコーダー。暗号化の有無で方式は変わらない。
        let workers = u64::from(thread_limit(self.threads as usize));
        let encoders = u64::from(options.get_memory_usage()) * 1024 * workers;
        // lzma-rust2 0.27 の WorkPool::is_full は未回収数が並列数を超えると
        // 受け付けを停止する。最大 workers + 1 件に、読み込み中の 1 件を加える。
        // 出力キュー・暗号化等は含まず、アプリ全体の最大使用量ではない。
        let inputs = if workers > 1 {
            chunk * (workers + 2)
        } else {
            0
        };
        encoders + inputs
    }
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
            let (options, chunk) = self.seven.encoder(level);
            let mut lzma = if self.seven.threads > 1 {
                Lzma2Options::from_level_mt(level, self.seven.threads, chunk)
            } else {
                Lzma2Options::from_level(level)
            };
            lzma.set_dictionary_size(options.dict_size);
            lzma.set_nice_len(options.nice_len);
            lzma.set_cancellation(self.cancelled.clone());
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
        // ヘッダーだけが暗号化された場合も、データだけの場合も検出する。
        // ヘッダーを読み直す際に同名の別ファイルを開かないよう、同じハンドルを使う。
        let mut file = BufReader::new(file);
        let mut password = Password::new(&self.password);
        let mut may_ask = self.password.is_empty();
        let metadata = loop {
            self.check()?;
            match sevenz_rust2::Archive::read_with_memory_limit(&mut file, &password, DECODER_KIB) {
                Ok(info) if may_ask && (0..info.files.len()).any(|i| info.is_file_encrypted(i)) => {
                }
                Ok(info) => break info,
                Err(sevenz_rust2::Error::PasswordRequired) if may_ask => {}
                Err(error) => return Err(failure(error)),
            }
            password = Password::new(&self.ask_password(source)?);
            may_ask = false;
        };
        let mut archive = ArchiveReader::from_archive(metadata, file, password);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_limit_tracks_available_cpus_and_the_worker_pool_cap() {
        assert_eq!(thread_limit(0), 1);
        assert_eq!(thread_limit(1), 1);
        assert_eq!(thread_limit(3), 3);
        assert_eq!(thread_limit(24), 24);
        assert_eq!(thread_limit(512), 256);
    }

    #[test]
    fn automatic_and_single_thread_use_the_encoder_estimate_without_extra_chunks() {
        let mut settings = Settings::default();
        for (level, dictionary) in [(1, 1), (3, 8), (5, 8), (7, 8), (9, 8)] {
            let mut expected = lzma_rust2::LzmaOptions::with_preset(level);
            expected.dict_size = dictionary << 20;
            let bytes = u64::from(expected.get_memory_usage()) * 1024;
            for threads in [0, 1] {
                settings.threads = threads;
                assert_eq!(settings.estimated_bytes(level), bytes);
            }
        }
    }

    #[test]
    fn parallel_estimate_includes_pending_chunks_and_the_preset_minimum() {
        let settings = Settings {
            threads: 3,
            dictionary: 2,
            word: 48,
        };
        for level in [1, 9] {
            let mut expected = lzma_rust2::LzmaOptions::with_preset(level);
            let chunk = u64::from(expected.dict_size).max(4 << 20);
            expected.dict_size = 2 << 20;
            expected.nice_len = 48;
            let (actual, size) = settings.encoder(level);
            assert_eq!(actual.dict_size, expected.dict_size);
            assert_eq!(actual.nice_len, expected.nice_len);
            assert_eq!(size, chunk);
            let bytes = u64::from(expected.get_memory_usage()) * 1024;
            assert_eq!(settings.estimated_bytes(level), bytes * 3 + chunk * 5);
        }
    }
}
