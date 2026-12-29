//! 本体と同じ実行ファイルをアイコン専用モードで起動する。実ファイルへの書き込みはない。
use std::{
    io::{self, Read, Write},
    os::windows::ffi::OsStrExt,
    path::Path,
    process::{Command, Stdio},
};

fn read_blob(input: &mut impl Read, max: usize) -> io::Result<Vec<u8>> {
    let mut size = [0; 4];
    input.read_exact(&mut size)?;
    let size = u32::from_le_bytes(size) as usize;
    assert!(size <= max);
    let mut bytes = vec![0; size];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[test]
fn shell_worker_returns_images_and_survives_invalid_requests() -> io::Result<()> {
    let mut worker = Command::new(env!("CARGO_BIN_EXE_FastExplorer"))
        .arg("--shell-icon-worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = worker.stdin.take().unwrap();
    let mut output = worker.stdout.take().unwrap();
    for (name, valid) in [
        ("relative", false),
        ("Cargo.toml", true),
        ("src", true),
        ("src/app.rs", true),
    ] {
        let path = if valid {
            Path::new(env!("CARGO_MANIFEST_DIR")).join(name)
        } else {
            name.into()
        };
        let bytes: Vec<_> = path
            .as_os_str()
            .encode_wide()
            .flat_map(u16::to_le_bytes)
            .collect();
        // 状態列が有効な行と通常のアイコン要求を同じプロセスで交互に扱う。
        let cloud = matches!(name, "relative" | "src");
        input.write_all(&[u8::from(cloud)])?;
        input.write_all(&(bytes.len() as u32).to_le_bytes())?;
        input.write_all(&bytes)?;
        input.flush()?;
        let mut state = [0];
        output.read_exact(&mut state)?;
        if !cloud || !valid {
            assert_eq!(state, [0]);
        }
        assert!(matches!(state[0] & 127, 0..=10 | 127));
        let mut flag = [0];
        output.read_exact(&mut flag)?;
        let mut badge = false;
        for part in 0..2 {
            let png = read_blob(&mut output, 65536)?;
            if part == 0 {
                assert_eq!(!png.is_empty(), valid);
            } else {
                badge = !png.is_empty();
            }
            if !png.is_empty() {
                assert!(image::load_from_memory_with_format(&png, image::ImageFormat::Png).is_ok());
            }
        }
        // 状態を要求した応答では、同期画像の有無・表示順・追加アイコン数を1バイトで受け取る。
        // 0件を読み飛ばすと、次の画像の長さを誤って解釈してしまう。
        if cloud {
            let mut count = [0];
            output.read_exact(&mut count)?;
            if !valid {
                assert_eq!(count, [0]);
            }
            if count[0] & 0x80 != 0 {
                assert!((1..=10).contains(&(state[0] & 127)));
                let png = read_blob(&mut output, 65536)?;
                assert!(image::load_from_memory_with_format(&png, image::ImageFormat::Png).is_ok());
            }
            let custom = count[0] & 0x3f;
            if custom != 0 {
                assert!(custom <= 32);
                let labels = read_blob(&mut output, 4096 * 4)?;
                assert!(std::str::from_utf8(&labels).is_ok());
                for _ in 0..custom {
                    let png = read_blob(&mut output, 65536)?;
                    assert!(
                        image::load_from_memory_with_format(&png, image::ImageFormat::Png).is_ok()
                    );
                }
            }
        }
        // 拡張機能の有無はPCごとに違うため、検出数を合格条件にはしない。
        eprintln!("{name}: Shell={}, handler={badge}", flag[0]);
    }
    drop(input);
    assert!(worker.wait()?.success());
    Ok(())
}
