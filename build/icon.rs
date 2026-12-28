//! アプリのアイコンだけをビルド時に生成する。ファイル一覧の Shell 画像とは独立。
use image::{
    ExtendedColorType, ImageEncoder, ImageResult, Rgba, RgbaImage,
    codecs::{
        ico::{IcoEncoder, IcoFrame},
        png::PngEncoder,
    },
};
use std::{fs, path::Path};

// 手前の面だけ、左上の淡い水色から鮮やかな青を通って右下の濃い青へ。
// 元絵の上端の光沢と陰影は残し、アルファ値は輪郭の処理にそのまま渡す。
fn shade_front(pixel: &mut Rgba<u8>, x: f32, y: f32) {
    let depth = ((y - 0.31) / 0.55).clamp(0., 1.);
    let t = (0.35 * x + 0.65 * depth - 0.04).clamp(0., 1.);
    let sky = [197., 239., 255.];
    let blue = [64., 165., 252.];
    let deep = [25., 62., 170.];
    let (start, end, mix) = if t < 0.5 {
        (sky, blue, t * 2.)
    } else {
        (blue, deep, t * 2. - 1.)
    };
    let strength = (depth * 9.).min(0.82);
    for (i, channel) in pixel.0[..3].iter_mut().enumerate() {
        let shade = start[i] + (end[i] - start[i]) * mix;
        let old = f32::from(*channel);
        *channel = (old + (shade - old) * strength).round() as u8;
    }
}

// 元絵のフォルダーは横幅が約93%、高さが約73%。タスクバーの24px枠では
// 本体を約20×20pxに収め、上のタブが3pxほど見えるよう背面に高さを割り当てる。
fn shape(source: &RgbaImage) -> RgbaImage {
    const SIDE: u32 = 768;
    RgbaImage::from_fn(SIDE, SIDE, |x, y| {
        let u = (x as f32 + 0.5) / SIDE as f32;
        let v = (y as f32 + 0.5) / SIDE as f32;
        let sx = (u - 0.5) / 0.88 + 0.5;
        if !(0.0..1.0).contains(&sx) {
            return Rgba([0; 4]);
        }
        // 手前の面の上端を基準に、上下を別々の倍率で変換する。
        let sy = 0.305 + (v - 0.34) * if v < 0.34 { 0.66 } else { 0.97 };
        let mut pixel = source[(
            (sx * source.width() as f32) as u32,
            (sy * source.height() as f32) as u32,
        )];
        let [r, g, b, a] = &mut pixel.0;
        if sy < 0.305 && *a != 0 && *b > *g && *g > *r {
            let depth = ((sy - 0.137) / 0.168).clamp(0., 1.);
            let blue = [100. - 64. * depth, 185. - 81. * depth, 250. - 57. * depth];
            for (channel, target) in [r, g, b].into_iter().zip(blue) {
                *channel = (*channel).max(target.round() as u8);
            }
        } else if sy > 0.31 && *a != 0 {
            shade_front(&mut pixel, sx, sy);
        }
        pixel
    })
}

fn premultiplied(source: &RgbaImage, strength: u32) -> RgbaImage {
    // 外周にだけ白に近い光を置く。24pxで約0.7px。下側は弱め、影を残す。
    let side = source.width();
    let radius = side / 34;
    RgbaImage::from_fn(side, side, |x, y| {
        let Rgba([r, g, b, a]) = source[(x, y)];
        let mut alpha = u32::from(a);
        let ink = if strength > 0 && a < 255 {
            let near = [(radius, 0), (0, radius), (radius * 7 / 10, radius * 7 / 10)];
            let edge = near.into_iter().any(|(dx, dy)| {
                [x.saturating_sub(dx), (x + dx).min(side - 1)]
                    .into_iter()
                    .any(|i| {
                        [y.saturating_sub(dy), (y + dy).min(side - 1)]
                            .into_iter()
                            .any(|j| source[(i, j)][3] >= 128)
                    })
            });
            if edge {
                (255 - alpha) * (230 - 136 * y / side) * strength / 25_500
            } else {
                0
            }
        } else {
            0
        };
        // 縮小中に透明画素の色が混ざらないよう、乗算済みの色で補間する。
        let color = |c| ((u32::from(c) * alpha + 250 * ink + 127) / 255) as u8;
        let rgb = [r, g, b].map(color);
        alpha += ink;
        Rgba([rgb[0], rgb[1], rgb[2], alpha as u8])
    })
}

pub fn generate(out: &Path) -> ImageResult<()> {
    let original = image::open("assets/FastExplorer.png")?.into_rgba8();
    let folder = shape(&original);
    let mut frames = Vec::new();
    // 大きい表示では青い面だけで形を判別できる。白い縁は小さい表示に限定し、
    // DPI によって選ばれる中間サイズでは段階的に薄くする。
    let mut master = premultiplied(&folder, 0);
    for size in [256, 128, 96, 64, 48, 40, 32, 24, 20, 16] {
        match size {
            40 => master = premultiplied(&folder, 30),
            32 => master = premultiplied(&folder, 70),
            24 => master = premultiplied(&folder, 100),
            _ => {}
        }
        let mut icon = image::imageops::thumbnail(&master, size, size);
        // PNG と egui の入力はいずれも非乗算 RGBA。
        for Rgba([r, g, b, a]) in icon.pixels_mut() {
            let alpha = u32::from(*a);
            for c in [r, g, b] {
                *c = (u32::from(*c) * 255 + alpha / 2)
                    .checked_div(alpha)
                    .unwrap_or(0)
                    .min(255) as u8;
            }
        }
        let mut png = Vec::new();
        let format = ExtendedColorType::Rgba8;
        PngEncoder::new(&mut png).write_image(&icon, size, size, format)?;
        if size == 32 {
            fs::write(out.join("window-icon.png"), &png)?;
        }
        frames.push(IcoFrame::with_encoded(png, size, size, format)?);
    }
    IcoEncoder::new(fs::File::create(out.join("FastExplorer.ico"))?).encode_images(&frames)
}
