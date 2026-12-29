//! 展開の互換性テスト。製品の圧縮設定を変えず、各方式の入力書庫を一時フォルダーに作る。
use super::*;
use sevenz_rust2::EncoderMethod;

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
