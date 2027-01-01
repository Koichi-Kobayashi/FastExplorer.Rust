//! SVGを一覧の右側で表示するための静止画に変換する。ブラウザーは使わない。
use super::*;
use resvg::{tiny_skia, usvg};
use std::sync::atomic::{AtomicBool, Ordering};

const MAX_BYTES: u64 = 2 * 1024 * 1024;
const SIDE: f32 = 800.;

pub(super) struct Rendered {
    pub pixels: egui::ColorImage,
    pub skipped_images: bool,
}

pub(super) fn render(
    input: impl Read,
    task: &Task,
) -> Result<Option<Rendered>, Box<dyn std::error::Error>> {
    let mut bytes = Vec::new();
    input.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("2 MB を超えるSVGです".into());
    }
    if task.is_cancelled() {
        return Ok(None);
    }

    // プレビューだけで別のファイルや共有先を開かない。埋め込み画像の再帰展開も避ける。
    // 実際に解決を求められた場合だけ警告する。コメント中の文字列などで誤判定しない。
    let skipped = AtomicBool::new(false);
    let omit_image = || {
        skipped.store(true, Ordering::Relaxed);
        None
    };
    let mut options = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_string: Box::new(|_, _| omit_image()),
            resolve_data: Box::new(|_, _, _| omit_image()),
        },
        font_family: "Segoe UI".into(),
        ..Default::default()
    };
    // 図形だけのアイコンにはフォントが不要。文字を含むときだけ標準書体を読み込む。
    if bytes.windows(5).any(|s| s == b"<text" || s == b":text")
        && let Some(win) = std::env::var_os("WINDIR")
    {
        let dir = Path::new(&win).join("Fonts");
        let fonts = options.fontdb_mut();
        fonts.set_sans_serif_family("Segoe UI");
        for file in ["segoeui.ttf", "YuGothM.ttc"] {
            if let Ok(data) = fs::read(dir.join(file)) {
                fonts.load_font_data(data);
            }
        }
    }
    let tree = usvg::Tree::from_data(&bytes, &options)
        .map_err(|_| "SVGの形式または画像サイズを確認してください。")?;
    if task.is_cancelled() {
        return Ok(None);
    }
    let size = tree.size();
    let scale = SIDE / size.width().max(size.height());
    if !scale.is_finite() || scale <= 0. {
        return Err("SVGの寸法が不正です".into());
    }
    // 原寸が非常に大きくても、描画用メモリはプレビューの寸法に限定する。
    let pixels = |n: f32| (n * scale).round().clamp(1., SIDE) as u32;
    let (width, height) = (pixels(size.width()), pixels(size.height()));
    let mut canvas = tiny_skia::Pixmap::new(width, height).ok_or("SVGの画像を作成できません")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut canvas.as_mut(),
    );
    Ok(Some(Rendered {
        pixels: egui::ColorImage::from_rgba_premultiplied(
            [width as usize, height as usize],
            canvas.data(),
        ),
        skipped_images: skipped.load(Ordering::Relaxed),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_with_transparency_and_ignores_linked_images() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="40000" height="20000">
            <rect width="20000" height="20000" fill="#00ff00"/>
            <image x="20000" width="20000" height="20000" href="data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%3E%3Crect%20width='100'%20height='100'/%3E%3C/svg%3E"/>
        </svg>"##;
        let result = render(&svg[..], &Task::default()).unwrap().unwrap();
        assert!(result.skipped_images);
        let image = result.pixels;
        assert_eq!(image.resolution(), [800, 400]);
        assert_eq!(image.pixels()[50], egui::Color32::GREEN);
        assert_eq!(image.pixels()[750], egui::Color32::TRANSPARENT);
    }

    #[test]
    fn warns_only_for_resolved_image_elements_and_keeps_local_gradients() {
        for (element, omitted) in [
            (r#"<!-- <image href="off.svg"/> -->"#, false),
            (
                r#"<image width="5" height="10" xlink:href="off.svg"/>"#,
                true,
            ),
        ] {
            let source = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="10" height="10">
                    <defs><linearGradient id="shade"><stop stop-color="red"/><stop offset="1" stop-color="blue"/></linearGradient></defs>
                    <path d="M0 0H10V10H0Z" fill="url(#shade)"/>{element}
                </svg>"##
            );
            let image = render(source.as_bytes(), &Task::default())
                .unwrap()
                .unwrap();
            assert_eq!(image.skipped_images, omitted);
            let pixels = image.pixels.pixels();
            assert!(pixels[50].r() > pixels[50].b());
            assert!(pixels[750].b() > pixels[750].r());
        }
    }

    #[test]
    fn invalid_oversized_and_cancelled_inputs_never_create_a_texture() {
        let task = Task::default();
        assert!(render("壊れたSVG".as_bytes(), &task).is_err());
        assert!(render(std::io::repeat(b' '), &task).is_err());
        task.cancel();
        assert!(render("".as_bytes(), &task).unwrap().is_none());
    }
}
