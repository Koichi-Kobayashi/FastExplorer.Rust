//! 右側のプレビュー。ファイル内容と画像のデコードは選択が落ち着いた後だけワーカーで行う。
mod svg;

use crate::{
    app::{Message, Selection, Tab},
    worker::{Task, Workers},
};
use eframe::egui::{self, TextureHandle};
use std::{
    fs::{self, File},
    io::Read,
    os::windows::fs::MetadataExt,
    path::Path,
    sync::{Arc, Weak},
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::GENERIC_READ,
    Graphics::Imaging::*,
    Storage::FileSystem::{
        FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    },
    System::Com::*,
};

#[derive(Default)]
pub enum Content {
    #[default]
    Empty,
    Loading,
    Note(String),
    Text(String),
    Image(TextureHandle),
}

#[derive(Default)]
pub struct Preview {
    pub grip_offset: Option<f32>,
    source: Option<(u64, u64, u64)>,
    selection: Weak<Selection>,
    pending: Option<Instant>,
    task: Option<Task>,
    pub generation: u64,
    pub content: Arc<Content>,
}

impl Preview {
    pub fn sync(&mut self, tab: &Tab, workers: &Workers) {
        let source = (tab.preview.is_some() && !tab.loading && tab.history.current().is_some())
            .then_some((tab.id, tab.dataset, tab.order_revision));
        if source != self.source
            || (source.is_some() && !self.selection.ptr_eq(&Arc::downgrade(&tab.selection)))
        {
            self.grip_offset = None;
            if let Some(task) = self.task.take() {
                task.cancel()
            }
            self.generation = self.generation.wrapping_add(1);
            self.source = source;
            self.selection = Arc::downgrade(&tab.selection);
            self.content = Arc::default();
            self.pending = source.map(|_| Instant::now() + Duration::from_millis(110));
        }
        let Some(at) = self.pending else { return };
        if let Some(delay) = at.checked_duration_since(Instant::now()) {
            workers.ctx().request_repaint_after(delay);
            return;
        }
        self.pending = None;
        let n = tab.selection.count(tab.order.visible.len());
        if n == 0 {
            return;
        }
        let Some(index) = tab.single_index().or_else(|| {
            tab.order
                .visible
                .iter()
                .copied()
                .find(|&i| tab.selection.contains(i))
        }) else {
            return;
        };
        if tab.entries.get(index).is_none_or(|entry| entry.directory) {
            return;
        }
        let Some(path) = tab.path(index) else { return };
        let generation = self.generation;
        let ctx = workers.ctx();
        self.content = Arc::new(Content::Loading);
        self.task = Some(workers.submit(
            move |task| {
                let content = load(&path, &task, &ctx)
                    .unwrap_or_else(|e| Content::Note(format!("プレビューできません。\n{e}")));
                Message::PreviewReady(generation, Arc::new(content))
            },
            Message::PreviewReady(
                generation,
                Arc::new(Content::Note("プレビューを読み込めませんでした".into())),
            ),
        ));
    }

    pub fn accept(&mut self, generation: u64, content: Arc<Content>) {
        if self.generation == generation {
            self.task = None;
            self.content = content;
        }
    }
}

fn load(
    path: &Path,
    task: &Task,
    ctx: &egui::Context,
) -> Result<Content, Box<dyn std::error::Error>> {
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
    if !info.is_file() || task.is_cancelled() {
        return Ok(Content::Empty);
    }
    if image {
        let pixels = if extension == "svg" {
            let Some(image) = svg::render(File::open(path)?, task)? else {
                return Ok(Content::Empty);
            };
            image
        } else {
            decode(path, 800)?.0
        };
        if task.is_cancelled() {
            return Ok(Content::Empty);
        }
        return Ok(Content::Image(ctx.load_texture(
            "preview",
            pixels,
            egui::TextureOptions::LINEAR,
        )));
    }
    if info.len() > 10 * 1024 * 1024 {
        return Ok(Content::Note("10 MB を超えるテキストです".into()));
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(128 * 1024 + 1)
        .read_to_end(&mut bytes)?;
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

// Windows標準の画像コーデックで先頭フレームを取得。UIに送る画像の長辺は最大800ピクセル。
/// プレビューと背景で同じデコーダーを使う。元の寸法は背景の等倍配置に必要。
pub fn decode(path: &Path, limit: u32) -> windows::core::Result<(egui::ColorImage, [u32; 2])> {
    use windows::core::PCWSTR;
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    let name = fast_explorer::entries::wide(path.as_os_str());
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _com = Apartment;
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let decoder = factory.CreateDecoderFromFilename(
            PCWSTR(name.as_ptr()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = decoder.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 100_000_000 {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_INVALIDARG,
                "画像サイズが範囲外です",
            ));
        }
        let original = [w, h];
        let limit = limit.clamp(1, 2048);
        let scale = f64::from(limit) / f64::from(w.max(h).max(limit));
        let shrink = |v: u32| ((f64::from(v) * scale).round() as u32).clamp(1, limit);
        let (w, h) = (shrink(w), shrink(h));
        let resized = factory.CreateBitmapScaler()?;
        resized.Initialize(&frame, w, h, WICBitmapInterpolationModeFant)?;
        let pixels = WICConvertBitmapSource(&GUID_WICPixelFormat32bppRGBA, &resized)?;
        let mut buf = vec![0; (4 * w * h) as usize];
        pixels.CopyPixels(std::ptr::null(), 4 * w, &mut buf)?;
        Ok((
            egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &buf),
            original,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    #[test]
    fn stale_result_is_ignored() {
        let mut preview = Preview {
            generation: 4,
            ..Default::default()
        };
        preview.accept(3, Arc::new(Content::Loading));
        assert!(matches!(*preview.content, Content::Empty));
    }

    #[test]
    fn wic_limits_image_dimensions() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("画像😀.png");
        image::RgbaImage::from_pixel(1600, 400, image::Rgba([80, 140, 210, 255]))
            .save(&file)
            .unwrap();
        let (image, original) = decode(&file, 800).unwrap();
        assert_eq!(original, [1600, 400]);
        assert_eq!(image.resolution(), [800, 200]);
        assert_eq!(image.pixels()[0], egui::Color32::from_rgb(80, 140, 210));
    }
}
