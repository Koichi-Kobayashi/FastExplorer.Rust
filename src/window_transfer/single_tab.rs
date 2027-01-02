//! WPF 互換の単一タブ起動。通常版と GPUI 版で同じ場所と座標だけを受け付ける。
use std::io;
use windows::Win32::Foundation::POINT;

pub const SINGLE_TAB: &str = "--single-tab";

// WPF の切り離しはタブの内容をパイプで受け取らず、場所と論理座標だけを渡す。
// Rust の --receive-tab は物理座標なので、両方を同じ単位として読まない。
pub fn single_tab(
    mut args: impl Iterator<Item = std::ffi::OsString>,
    dpi: u32,
) -> io::Result<(std::path::PathBuf, Option<POINT>)> {
    use std::path::{Component, PathBuf, Prefix};
    let invalid = || io::Error::from(io::ErrorKind::InvalidInput);
    let mut path = None;
    let mut point = None;
    while let Some(arg) = args.next() {
        if arg == "--position" {
            if point.is_some() {
                return Err(invalid());
            }
            let value = args.next().ok_or_else(invalid)?;
            let (x, y) = value
                .to_str()
                .and_then(|s| s.split_once(','))
                .ok_or_else(invalid)?;
            let pixel = |s: &str| -> io::Result<i32> {
                let scale = if dpi == 0 { 1.0 } else { f64::from(dpi) / 96.0 };
                let n = (s.trim().parse::<f64>().map_err(|_| invalid())? * scale).round();
                if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&n) {
                    return Err(invalid());
                }
                Ok(n as i32)
            };
            point = Some(POINT {
                x: pixel(x)?,
                y: pixel(y)?,
            });
        } else if !arg.is_empty() {
            let folder = PathBuf::from(arg);
            // 既知の仮想フォルダーと絶対パスだけを受ける。デバイスや補助引数は拒否。
            let absolute = folder.is_absolute()
                && matches!(folder.components().next(), Some(Component::Prefix(p))
                    if matches!(p.kind(), Prefix::Disk(_) | Prefix::UNC(..) | Prefix::VerbatimDisk(_) | Prefix::VerbatimUNC(..)));
            if path.is_some()
                || (!absolute && fast_explorer::navigation::virtual_place(&folder).is_none())
            {
                return Err(invalid());
            }
            path = Some(folder);
        }
    }
    // 空のパスはホーム。None を起動元に返すと保存セッション全体を復元してしまう。
    Ok((path.unwrap_or_default(), point))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wpf_single_tab_opens_one_location_and_converts_logical_position() {
        let parse = |args: &[&str]| single_tab(args.iter().map(Into::into), 144);
        let (path, point) = parse(&[r"C:\資料 📂", "--position", "-100.5,52"]).unwrap();
        assert_eq!(path, std::path::Path::new(r"C:\資料 📂"));
        let point = point.unwrap();
        assert_eq!([point.x, point.y], [-151, 78]);
        let (path, point) = parse(&["--position", "0,0", "tag:品質"]).unwrap();
        assert_eq!(path, std::path::Path::new("tag:品質"));
        assert!(point.is_some());
        assert!(parse(&[]).unwrap().0.as_os_str().is_empty());
        assert!(parse(&[r"\\server\share"]).unwrap().1.is_none());
        assert!(parse(&["shell:RecycleBinFolder"]).is_ok());
    }

    #[test]
    fn wpf_single_tab_rejects_invalid_flags_paths_and_positions() {
        for args in [
            &["--position"][..],
            &["--position", "NaN,1"],
            &["--position", "1,inf"],
            &["--position", "0,1,2"],
            &["--position", "1,2147483648"],
            &["--position", "1,2", "--position", "3,4"],
            &["--startup-task"],
            &["--shell-overlay-worker"],
            &["shell:unknown"],
            &[r"\\.\PhysicalDrive0"],
            &[r"C:\one", r"C:\two"],
            &["relative"],
        ] {
            assert!(
                single_tab(args.iter().map(Into::into), 96).is_err(),
                "{args:?}"
            );
        }
    }
}
