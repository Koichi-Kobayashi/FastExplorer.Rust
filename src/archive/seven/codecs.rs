//! 展開の互換性テスト。製品の圧縮設定を変えず、各方式の入力書庫を一時フォルダーに作る。
use super::*;
use sevenz_rust2::EncoderMethod;

// 生成した一時データのみを相互に渡す。製品から外部プログラムを起動する経路は設けない。
#[test]
#[ignore = "Program Files にインストール済みの 7-Zip を使う相互運用試験"]
fn external_7zip_roundtrips_zip_and_seven_with_unicode_directories() -> io::Result<()> {
    use std::process::{Command, Stdio};
    let seven = PathBuf::from(
        std::env::var_os("ProgramFiles")
            .ok_or_else(|| io::Error::other("Program Files がありません"))?,
    )
    .join(r"7-Zip\7z.exe");
    assert!(seven.is_absolute() && seven.is_file(), "7z.exe が必要です");
    // 同じバイトの反復だと展開率100倍を超え、無人試験で安全確認の入力待ちになる。
    // 連番を使ってファイルごとに異なる内容を生成する。
    let sample = |i: u32| {
        (0..20 * 1024u32)
            .flat_map(|n| (n * 5 + i).to_le_bytes())
            .collect::<Vec<_>>()
    };
    let original = "日本語の資料\r\n".repeat(100);
    for (mode, format) in [(Mode::Zip(3), "zip"), (Mode::Seven(5), "7z")] {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        let data = dir.join("書庫テスト");
        fs::create_dir_all(data.join("空の場所"))?;
        fs::write(data.join("照合📁.txt"), &original)?;
        fs::write(data.join("空.txt"), [])?;
        // 列挙順に依存せず、ZIP の並列対象が連続するケースも 7-Zip で照合する。
        for i in 0..5 {
            fs::write(data.join(format!("並列{i}.dat")), sample(i))?;
        }
        let verify = |path: &Path| -> io::Result<()> {
            let folder = path.join("書庫テスト");
            assert!(folder.join("空の場所").is_dir());
            assert!(fs::read(folder.join("空.txt"))?.is_empty());
            assert_eq!(fs::read_to_string(folder.join("照合📁.txt"))?, original);
            for i in 0..5 {
                assert_eq!(fs::read(folder.join(format!("並列{i}.dat")))?, sample(i));
            }
            Ok(())
        };
        let run = |command: &mut Command| -> io::Result<()> {
            let output = command.current_dir(dir).stdin(Stdio::null()).output()?;
            assert!(
                output.status.success(),
                "7-Zip {format}: {:?} {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            );
            Ok(())
        };
        let from_rust = Job::new(mode).process(vec![data])?;
        run(Command::new(&seven)
            .args(["x", "-o読み出し", "-y"])
            .arg(from_rust))?;
        verify(&dir.join("読み出し"))?;
        let from_seven = format!("別の書庫.{format}");
        let mut write = Command::new(&seven);
        write.args(["a", "-mx=3", "-mmt=1"]);
        if format == "zip" {
            // ZIP の古い OEM コードページ依存を避け、書庫内の名前を UTF-8 に固定する。
            write.arg("-mcu=on");
        }
        run(write.arg(&from_seven).arg("書庫テスト"))?;
        let size = original.len() + 5 * 80 * 1024;
        assert!(fs::metadata(dir.join(&from_seven))?.len() * 100 >= size as u64);
        let dest = tempfile::tempdir_in(dir)?;
        Job::new(Mode::Here).process_to(&[dir.join(from_seven)], dest.path())?;
        verify(dest.path())?;
    }
    Ok(())
}

fn fixture(path: &Path, method: EncoderMethod, data: &[u8]) -> io::Result<()> {
    let mut writer = ArchiveWriter::new(File::create_new(path)?).map_err(failure)?;
    writer.set_content_methods(vec![method.into()]);
    writer
        .push_archive_entry(ArchiveEntry::new_file("資料/確認📂.bin"), Some(data))
        .map_err(failure)?;
    writer.finish()?;

    // エンコーダーの既定値でテストが通ってしまわないよう、実際の圧縮方式も調べる。
    let reader = Job::new(Mode::Here).seven_reader(File::open(path)?)?;
    assert_eq!(
        reader.archive().blocks[0].coders[0].encoder_method_id(),
        method.id()
    );
    Ok(())
}

#[test]
fn seven_extracts_additional_methods() -> io::Result<()> {
    let source = tempfile::tempdir()?;
    let data = "日本語\0テスト".repeat(256);
    for method in [
        EncoderMethod::DEFLATE,
        EncoderMethod::BZIP2,
        EncoderMethod::PPMD,
        EncoderMethod::ZSTD,
        EncoderMethod::LZ4,
        EncoderMethod::BROTLI,
    ] {
        let path = source.path().join(format!("{}.7z", method.name()));
        fixture(&path, method, data.as_bytes())?;
        let dest = tempfile::tempdir()?;
        Job::new(Mode::Here).process_to(&[path], dest.path())?;
        assert_eq!(
            fs::read(dest.path().join("資料/確認📂.bin"))?,
            data.as_bytes()
        );
    }
    Ok(())
}

#[test]
fn zip_extracts_bzip2_ppmd_and_zstd() -> io::Result<()> {
    let source = tempfile::tempdir()?;
    for method in [
        CompressionMethod::Bzip2,
        CompressionMethod::Ppmd,
        CompressionMethod::Zstd,
    ] {
        let path = source.path().join(format!("確認{method:?}.zip"));
        let mut writer = ZipWriter::new(File::create_new(&path)?);
        let options = FileOptions::<()>::default().compression_method(method);
        writer.start_file("文書.txt", options)?;
        writer.write_all(b"zip data")?;
        writer.finish()?;
        let check = ZipArchive::new(File::open(&path)?)?;
        assert_eq!(check.by_index_data(0)?.compression(), method);
        let dest = tempfile::tempdir()?;
        Job::new(Mode::Here).process_to(&[path], dest.path())?;
        assert_eq!(fs::read(dest.path().join("文書.txt"))?, b"zip data");
    }
    Ok(())
}

#[test]
fn corrupt_7z_payload_cancels_the_batch_before_the_first_output() -> io::Result<()> {
    let source = tempfile::tempdir()?;
    let valid = source.path().join("先頭.7z");
    fixture(&valid, EncoderMethod::ZSTD, b"first")?;
    for method in [
        EncoderMethod::BZIP2,
        EncoderMethod::ZSTD,
        EncoderMethod::LZ4,
        EncoderMethod::BROTLI,
    ] {
        let path = source.path().join(format!("{}.7z", method.name()));
        fixture(&path, method, b"second")?;
        // この書庫は先頭の固定ヘッダー直後にデータが続く。目次を残して本文だけを壊す。
        let mut bytes = fs::read(&path)?;
        bytes[sevenz_rust2::SIGNATURE_HEADER_SIZE as usize] ^= 0xff;
        fs::write(&path, bytes)?;

        let dest = tempfile::tempdir()?;
        let result = Job::new(Mode::Extract).process_to(&[valid.clone(), path], dest.path());
        assert!(result.is_err(), "{}", method.name());
        assert!(dest.path().read_dir()?.next().is_none());
    }
    Ok(())
}
