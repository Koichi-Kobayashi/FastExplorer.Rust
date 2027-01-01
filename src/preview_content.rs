//! UI 共通のプレビュー用読み取り。ダウンロード防止と入力・出力サイズの制限を一元管理する。
#[path = "preview/svg.rs"]
mod svg;
#[path = "preview/wic.rs"]
mod wic;
use std::{
    fs::{self, File},
    io::Read,
    os::windows::fs::MetadataExt,
    path::Path,
};
pub use wic::decode;
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
};

pub enum Content {
    Empty,
    Note(String),
    Text(String),
    Image {
        pixels: image::RgbaImage,
        skipped_images: bool,
    },
}

pub fn load(
    path: &Path,
    cancelled: impl Fn() -> bool,
) -> Result<Content, Box<dyn std::error::Error>> {
    if cancelled() {
        return Ok(Content::Empty);
    }
    let extension = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let image = match extension.as_str() {
        "svg" | "jpg" | "jpeg" | "png" | "gif" | "bmp" | "ico" | "webp" | "tiff" | "tif" => true,
        "txt" | "log" | "json" | "xml" | "csv" | "md" | "cs" | "cpp" | "h" | "hpp" | "js"
        | "ts" | "html" | "css" | "py" | "java" | "rb" | "php" | "sh" | "bat" | "ps1" | "yml"
        | "yaml" | "ini" | "cfg" | "conf" | "rs" | "toml" => false,
        _ => return Ok(Content::Empty),
    };
    // オンライン専用の項目を、一覧の選択だけでダウンロードしない。
    let info = fs::symlink_metadata(path)?;
    if info.file_attributes()
        & (FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
            .0
        != 0
    {
        return Ok(Content::Note("オンライン専用のファイルです".into()));
    }
    if !info.is_file() || cancelled() {
        return Ok(Content::Empty);
    }
    if image {
        let (pixels, skipped_images) = if extension == "svg" {
            let Some(image) = svg::render(File::open(path)?, &cancelled)? else {
                return Ok(Content::Empty);
            };
            let pixels = image::RgbaImage::from_raw(
                image.pixels.width(),
                image.pixels.height(),
                image.pixels.take_demultiplied(),
            )
            .ok_or("SVGの画像を作成できません")?;
            (pixels, image.skipped_images)
        } else {
            (decode(path, 800)?.0, false)
        };
        if cancelled() {
            return Ok(Content::Empty);
        }
        return Ok(Content::Image {
            pixels,
            skipped_images,
        });
    }
    if info.len() > 10 * 1024 * 1024 {
        return Ok(Content::Note("10 MB を超えるテキストです".into()));
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(128 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    if cancelled() {
        return Ok(Content::Empty);
    }
    Ok(Content::Text(text(&bytes)))
}

fn text(bytes: &[u8]) -> String {
    // 1行だけが極端に長いログでも、描画対象を一定量に制限する。
    const LIMIT: usize = 128 * 1024;
    let input = &bytes[..LIMIT.min(bytes.len())];
    let decoded = if input.starts_with(&[255, 254]) || input.starts_with(&[254, 255]) {
        let unit = if input[0] == 255 {
            u16::from_le_bytes
        } else {
            u16::from_be_bytes
        };
        let words = input[2..]
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(unit)
            .collect::<Vec<_>>();
        String::from_utf16_lossy(&words)
    } else {
        let input = input.strip_prefix(&[239, 187, 191]).unwrap_or(input);
        match std::str::from_utf8(input) {
            Ok(s) => s.to_owned(),
            Err(e) if e.error_len().is_none() && bytes.len() > LIMIT => {
                String::from_utf8_lossy(&input[..e.valid_up_to()]).into_owned()
            }
            Err(_) => String::from_utf8_lossy(input).into_owned(),
        }
    };
    let mut lines = decoded.lines();
    let mut out = lines.by_ref().take(1000).collect::<Vec<_>>().join("\n");
    if bytes.len() > LIMIT || lines.next().is_some() {
        out.push_str("\n…（以降を省略）")
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_or_unknown_types_do_not_open_the_file() {
        assert!(matches!(
            load(Path::new("missing.png"), || true),
            Ok(Content::Empty)
        ));
        assert!(matches!(
            load(Path::new("missing.exe"), || false),
            Ok(Content::Empty)
        ));
    }

    #[test]
    fn large_documents_and_images_are_bounded() -> Result<(), Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        let text = root.path().join("large.log");
        File::create(&text)?.set_len(10 * 1024 * 1024 + 1)?;
        assert!(matches!(load(&text, || false)?, Content::Note(_)));
        let path = root.path().join("資料.png");
        image::RgbaImage::from_pixel(1200, 300, image::Rgba([10, 20, 40, 128])).save(&path)?;
        let Content::Image {
            pixels: image,
            skipped_images: false,
        } = load(&path, || false)?
        else {
            panic!()
        };
        assert_eq!(image.dimensions(), (800, 200));
        Ok(())
    }

    #[test]
    fn japanese_text_is_bounded_and_bom_is_removed() {
        let s = "資料😀";
        for prefix in [0xfeffu16.to_le_bytes(), 0xfeffu16.to_be_bytes()] {
            let mut bytes = prefix.to_vec();
            for unit in s.encode_utf16() {
                bytes.extend(if prefix[0] == 255 {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                });
            }
            assert_eq!(text(&bytes), s);
        }
        assert_eq!(text("\u{feff}資料😀".as_bytes()), s);
        assert_eq!(text("a\n".repeat(1010).as_bytes()).lines().count(), 1001);
        assert!(text(&vec![b'x'; 150000]).ends_with("省略）"));
    }
}
