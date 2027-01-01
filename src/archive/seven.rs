//! 7zもZIPと同じ一時出力・パス検証・進捗管理を使う。展開先は自分で決める。
use super::*;
use sevenz_rust2::{
    ArchiveEntry, ArchiveReader, ArchiveWriter, Password,
    encoder_options::{AesEncoderOptions, Lzma2Options},
};

// 書庫ヘッダーと個々の辞書に設ける上限。プロセス全体のメモリ上限とは異なる。
const DECODER_KIB: usize = 128 * 1024;

#[cfg(test)]
mod codecs;
mod solid;

pub(super) fn available_memory() -> Option<u64> {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: dwLength を設定した書き込み可能な構造体を呼び出し中保持する。
    unsafe { GlobalMemoryStatusEx(&mut status) }.ok()?;
    Some(status.ullAvailPhys)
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
        other => io::Error::other(crate::language::fill(
            "7zを処理できませんでした。{0}",
            other,
        )),
    }
}

#[derive(Clone, Copy, Default)]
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
    // WPF と同様、自動で並列化するのは暗号化時だけ。1スレッドごとの
    // 辞書が大きいため、最大4スレッド、推定値は空き物理メモリの1/4まで。
    // 出力キューや暗号化の作業領域は推定に含まれない。取得失敗時は従来の1本。
    pub(super) fn resolved(
        self,
        level: u32,
        encrypted: bool,
        maximum: u32,
        available: Option<u64>,
        input: u64,
    ) -> Self {
        if level == 0 || !encrypted || self.threads != 0 {
            return self;
        }
        let budget = available.unwrap_or(0) / 4;
        let (_, chunk) = self.encoder(level, true);
        let chunks = input.div_ceil(chunk);
        let threads = (2..=maximum.min(4))
            .rev()
            .find(|&count| {
                let candidate = Self {
                    threads: count,
                    ..self
                };
                u64::from(count) <= chunks && candidate.estimated_bytes(level, true) <= budget
            })
            .unwrap_or(1);
        Self { threads, ..self }
    }

    // 見積もりと実際の圧縮で辞書・単語サイズと入力の分割単位を揃える。
    pub(super) fn encoder(&self, level: u32, encrypted: bool) -> (lzma_rust2::LzmaOptions, u64) {
        let mut options = lzma_rust2::LzmaOptions::with_preset(level);
        let preset_dictionary = options.dict_size;
        // WPF の ArchiveCreation.WriteSevenZip と同様に、通常の自動モードだけ
        // レベルに対応する既定値を使う。暗号化・並列時の辞書を意図せず増やさない。
        let (dictionary, word) = if self.threads == 0 && !encrypted {
            match level {
                0..=1 => (1, 16),
                2..=3 => (2, 24),
                4..=5 => (8, 32),
                6..=7 => (16, 48),
                _ => (32, 64),
            }
        } else {
            (if level < 3 { 1 } else { 8 }, options.nice_len)
        };
        options.dict_size = (if self.dictionary == 0 {
            dictionary
        } else {
            self.dictionary
        }) << 20;
        options.nice_len = if self.word == 0 { word } else { self.word };
        // sevenz-rust2 0.30 の from_level_mt は set_dictionary_size より先に
        // プリセットの辞書サイズを下限にしてチャンクサイズを決定する。
        let chunk = (u64::from(options.dict_size) * 2).max(u64::from(preset_dictionary));
        (options, chunk)
    }

    pub(super) fn estimated_bytes(&self, level: u32, encrypted: bool) -> u64 {
        if level == 0 {
            // WPF の EstimateSevenZipMemory と同じ無圧縮時の目安。
            return 1 << 20;
        }
        let (options, chunk) = self.encoder(level, encrypted);
        // 暗号化の自動設定は resolved で並列数を決めてから見積もる。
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
            // 列挙後に入力サイズと空き容量を再確認する。設定画面の表示値を
            // 上限とし、入力が小さい場合やメモリが減った場合は並列度を下げる。
            let encrypted = !self.password.is_empty();
            let settings = if encrypted && self.seven.threads == 0 {
                self.seven.resolved(
                    level,
                    true,
                    self.active_threads.load(Relaxed),
                    available_memory(),
                    self.size.load(Relaxed),
                )
            } else {
                self.seven
            };
            self.active_threads.store(settings.threads.max(1), Relaxed);
            let (options, chunk) = settings.encoder(level, encrypted);
            let mut lzma = if settings.threads > 1 {
                Lzma2Options::from_level_mt(level, settings.threads, chunk)
            } else {
                Lzma2Options::from_level(level)
            };
            lzma.set_dictionary_size(options.dict_size);
            lzma.set_nice_len(options.nice_len);
            lzma.set_cancellation(self.cancelled.clone());
            methods.push(lzma.into());
        }
        writer.set_content_methods(methods);
        solid::write(self, &mut writer, files)?;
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
                self.processing(&entry.name);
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
    fn encrypted_auto_respects_cpu_memory_input_and_the_dialog_limit() {
        let settings = Settings::default();
        let (_, chunk) = settings.encoder(5, true);
        let two = Settings {
            threads: 2,
            ..settings
        }
        .estimated_bytes(5, true);
        let all = Some(u64::MAX);
        let large = chunk * 10;
        for (limit, available, input, expected) in [
            (16, all, large, 4),
            (3, all, large, 3),
            (3, None, large, 1),
            (4, Some(two * 4), large, 2),
            (4, Some(two * 4 - 1), large, 1),
            (4, all, chunk, 1),
            (4, all, chunk + 1, 2),
        ] {
            assert_eq!(
                settings.resolved(5, true, limit, available, input).threads,
                expected
            );
        }
        assert_eq!(settings.resolved(5, false, 8, all, large).threads, 0);
        assert_eq!(settings.resolved(0, true, 8, all, large).threads, 0);
        assert_eq!(settings.estimated_bytes(0, true), 1 << 20);
        let manual = Settings {
            threads: 3,
            ..settings
        };
        assert_eq!(manual.resolved(5, true, 1, None, 1).threads, 3);
    }

    #[test]
    fn automatic_7z_matches_wpf_dictionary_and_word_without_increasing_encrypted_jobs() {
        let mut settings = Settings::default();
        for (level, dictionary, word) in
            [(1, 1, 16), (3, 2, 24), (5, 8, 32), (7, 16, 48), (9, 32, 64)]
        {
            for (threads, encrypted) in [(0, false), (0, true), (1, false)] {
                settings.threads = threads;
                let (encoder, _) = settings.encoder(level, encrypted);
                if threads == 0 && !encrypted {
                    assert_eq!(encoder.dict_size, dictionary << 20);
                    assert_eq!(encoder.nice_len, word);
                } else {
                    assert_eq!(encoder.dict_size, (if level < 3 { 1 } else { 8 }) << 20);
                    assert_eq!(
                        encoder.nice_len,
                        lzma_rust2::LzmaOptions::with_preset(level).nice_len
                    );
                }
                let bytes = u64::from(encoder.get_memory_usage()) * 1024;
                assert_eq!(settings.estimated_bytes(level, encrypted), bytes);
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
            let (actual, size) = settings.encoder(level, false);
            assert_eq!(actual.dict_size, expected.dict_size);
            assert_eq!(actual.nice_len, expected.nice_len);
            assert_eq!(size, chunk);
            let bytes = u64::from(expected.get_memory_usage()) * 1024;
            assert_eq!(
                settings.estimated_bytes(level, false),
                bytes * 3 + chunk * 5
            );
        }
    }
}
