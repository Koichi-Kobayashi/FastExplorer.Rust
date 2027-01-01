//! 本体と同じ実行ファイルをアイコン専用モードで起動し、専用の一時データを問い合わせる。
use std::{
    fs,
    io::{self, Read, Write},
    os::windows::ffi::OsStrExt,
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

// 製品のデコーダーと独立に、子プロセスから届く状態と画像ヘッダーの組を検査する。
// 上位ビットは共有の有無。状態提供なし・取得失敗・情報の矛盾・未知は、
// Windowsの同期画像や、以前の状態に対する追加バッジを付けてはいけない。
fn valid_status_header(state: u8, header: u8) -> bool {
    let custom = header & 0x3f;
    if custom > 32 || (custom == 0 && header & 0x40 != 0) {
        return false;
    }
    match state & 127 {
        0 | 124..=127 => header == 0,
        1..=3 | 6..=9 => true,
        4 | 5 | 10 => header & 0x80 == 0, // 待機は専用記号。同期中の画像を流用しない。
        _ => false,
    }
}

#[test]
fn rejects_reserved_status_bytes_and_contradictory_images() {
    for shared in [0, 128] {
        for code in 11..=123 {
            assert!(!valid_status_header(code | shared, 0));
        }
        for code in [0, 124, 125, 126, 127] {
            assert!(valid_status_header(code | shared, 0));
            for corrupt in [1, 0x40, 0x41, 0x80, 0xc1] {
                assert!(!valid_status_header(code | shared, corrupt));
            }
        }
        for pending in [4, 5, 10] {
            assert!(valid_status_header(pending | shared, 0x41));
            assert!(!valid_status_header(pending | shared, 0x80));
        }
        for state in [1, 2, 3, 6, 7, 8, 9] {
            assert!(valid_status_header(state | shared, 0xc1));
            assert!(!valid_status_header(state | shared, 0x40));
            assert!(!valid_status_header(state | shared, 33));
        }
    }
}

#[test]
fn shell_worker_returns_images_and_survives_invalid_requests() -> io::Result<()> {
    let fixture = tempfile::tempdir()?;
    fs::create_dir(fixture.path().join("src"))?;
    fs::write(fixture.path().join("Cargo.toml"), [])?;
    fs::write(fixture.path().join("src/app.rs"), [])?;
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
            fixture.path().join(name)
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
        // Shellの数値とは別に、子プロセスが付ける診断値もある。
        assert!(matches!(state[0] & 127, 0..=10 | 124..=127), "{state:?}");
        let mut flag = [0];
        output.read_exact(&mut flag)?;
        assert!(flag[0] <= 1);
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
            assert!(
                valid_status_header(state[0], count[0]),
                "{state:?} {count:?}"
            );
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
        eprintln!(
            "{name}: state={}, Shell={}, handler={badge}",
            state[0], flag[0]
        );
    }
    drop(input);
    assert!(worker.wait()?.success());
    Ok(())
}
