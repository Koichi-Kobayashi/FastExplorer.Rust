//! 背景画像は左右のペインで 1 枚を共有する。設定が変わった時だけ WIC でデコードし、
//! GPUI のウィンドウ座標から各ペインに見える範囲だけを描く。
use super::{
    Explorer,
    input::{InputEvent, TextInput},
    listing::render_image,
    view::Palette,
};
use crate::{
    background_design::{Alignment, Design, MODES, Stretch},
    language::{fill, tr},
};
use fast_explorer::shell::picker::{Owner, Target};
use gpui::{
    Bounds, Context, Div, Entity, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, RenderImage,
    Stateful, Window, canvas, div, point, prelude::*, px, relative, rgb, size,
};
use serde_json::Value;
use std::{
    cell::{Cell, RefCell},
    os::windows::fs::MetadataExt,
    path::Path,
    rc::Rc,
    sync::Arc,
};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
};

struct Picture {
    image: Arc<RenderImage>,
    original: [f32; 2],
    repeat: [u32; 2],
}

// 1×1 などの小さなタイルも数百万回の描画命令にしない。繰り返し単位を画像側で広げる。
fn tile_block(bitmap: image::RgbaImage, original: [u32; 2]) -> (image::RgbaImage, [u32; 2]) {
    let repeat = original.map(|side| 256_u32.div_ceil(side.max(1)));
    if repeat == [1, 1] {
        return (bitmap, repeat);
    }
    let (w, h) = bitmap.dimensions();
    let block = image::RgbaImage::from_fn(w * repeat[0], h * repeat[1], |x, y| {
        *bitmap.get_pixel(x % w, y % h)
    });
    (block, repeat)
}

impl Picture {
    fn open(path: &Path, tile: bool) -> Result<Self, String> {
        if !path.is_absolute() {
            return Err(tr("背景画像はフルパスで指定してください").to_owned());
        }
        let failed = |e: String| fill("背景画像を読み込めません（{0}）", e);
        let info = std::fs::symlink_metadata(path).map_err(|e| failed(e.to_string()))?;
        if info.file_attributes()
            & (FILE_ATTRIBUTE_OFFLINE
                | FILE_ATTRIBUTE_RECALL_ON_OPEN
                | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
                .0
            != 0
        {
            return Err(tr("オンライン専用のファイルです").to_owned());
        }
        if !info.is_file() {
            return Err(tr("画像ファイルを選択してください").to_owned());
        }
        let (bitmap, original) =
            crate::preview_content::decode(path, 2048).map_err(|e| failed(e.to_string()))?;
        let (bitmap, repeat) = if tile {
            tile_block(bitmap, original)
        } else {
            (bitmap, [1, 1])
        };
        Ok(Self {
            image: render_image(bitmap),
            original: original.map(|v| v as f32),
            repeat,
        })
    }

    fn paint(&self, design: &Design, clip: Bounds<Pixels>, window: &mut Window) {
        let area = window.viewport_size();
        let [x, y, w, h] = design.bounds(
            [f32::from(area.width), f32::from(area.height)],
            self.original,
        );
        if w <= 0. || h <= 0. {
            return;
        }
        let mut draw = |x, y, w, h| {
            let destination = Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
            let _ = window.paint_image(
                clip,
                destination,
                Default::default(),
                self.image.clone(),
                0,
                false,
            );
        };
        if design.mode != Stretch::Tile {
            draw(x, y, w, h);
            return;
        }
        let (dx, dy) = (w * self.repeat[0] as f32, h * self.repeat[1] as f32);
        let left = first_tile(x, f32::from(clip.left()), dx);
        let mut top = first_tile(y, f32::from(clip.top()), dy);
        while top < f32::from(clip.bottom()) {
            let mut at = left;
            while at < f32::from(clip.right()) {
                draw(at, top, dx, dy);
                at += dx;
            }
            top += dy;
        }
    }
}

fn first_tile(origin: f32, clip: f32, step: f32) -> f32 {
    clip - (clip - origin).rem_euclid(step)
}

#[derive(Default)]
struct State {
    design: Design,
    image: Option<Picture>,
    requested: Option<(String, bool)>,
    revision: u64,
    error: Option<String>,
    picking: bool,
    editor: Option<Entity<TextInput>>,
    slider: Rc<Cell<Bounds<Pixels>>>,
    sliding: bool,
}

#[derive(Clone, Default)]
pub struct Background(Rc<RefCell<State>>);

impl Background {
    // 設定用の下書きには画像や読み込みジョブを複製しない。
    pub(super) fn draft(&self) -> Self {
        let shared = self.0.borrow();
        Self(Rc::new(RefCell::new(State {
            design: shared.design.clone(),
            error: shared.error.clone(),
            ..Default::default()
        })))
    }

    pub(super) fn apply(&self, draft: &Self) {
        self.0.borrow_mut().design = draft.0.borrow().design.clone();
    }

    pub(super) fn toggle_border(&self) {
        self.0.borrow_mut().design.border ^= true;
    }

    pub fn read_shared(&self, data: &Value) {
        self.0.borrow_mut().design.read_shared(data);
    }
    pub fn write_shared(&self, data: &mut Value) {
        self.0.borrow().design.write_shared(data);
    }
    pub fn show_border(&self) -> bool {
        self.0.borrow().design.border
    }
    pub fn layer(&self) -> Div {
        let layer = div().absolute().inset_0().overflow_hidden();
        let state = self.0.borrow();
        if state.image.is_none() {
            return layer;
        }
        let shared = self.clone();
        layer.opacity(f32::from(state.design.opacity) / 100.).child(
            canvas(
                |_, _, _| (),
                move |clip, (), window, _| {
                    let current = shared.0.borrow();
                    if let Some(picture) = &current.image {
                        picture.paint(&current.design, clip, window);
                    }
                },
            )
            .size_full(),
        )
    }

    fn slide(&self, at: Pixels) {
        let mut state = self.0.borrow_mut();
        let bounds = state.slider.get();
        let width = f32::from(bounds.size.width);
        if width > 0. {
            state.design.opacity =
                ((f32::from(at - bounds.left()) / width).clamp(0., 1.) * 100.).round() as u8;
        }
    }

    fn set_path(&self, text: String, cx: &mut Context<Explorer>) {
        let mut state = self.0.borrow_mut();
        state.design.path = text.trim().trim_matches('"').to_owned();
        if let Some(field) = &state.editor {
            field.update(cx, |field, cx| {
                field.set_text(state.design.path.clone(), cx)
            });
        }
        state.error = None;
        state.requested = None;
        state.revision = state.revision.wrapping_add(1);
        drop(state);
        cx.refresh_windows();
    }
}

fn choice(id: usize, label: &'static str, active: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(("bg-option", id))
        .flex()
        .items_center()
        .h(px(28.))
        .px(px(8.))
        .rounded_md()
        .cursor_pointer()
        .when(active, |d| d.bg(rgb(p.select)))
        .when(!active, |d| d.bg(rgb(p.bar)).hover(|s| s.bg(rgb(p.hover))))
        .child(tr(label))
}

impl Explorer {
    pub fn sync_background(&mut self, cx: &mut Context<Self>) {
        let mut state = self.background.0.borrow_mut();
        let enabled = !state.design.path.is_empty() && state.design.opacity > 0;
        let tile = state.design.mode == Stretch::Tile;
        if enabled
            && state
                .requested
                .as_ref()
                .is_some_and(|(path, t)| path == &state.design.path && *t == tile)
        {
            return;
        }
        if !enabled && state.requested.is_none() && state.image.is_none() {
            return;
        }
        if let Some(old) = state.image.take() {
            cx.drop_image(old.image, None);
        }
        state.revision = state.revision.wrapping_add(1);
        state.error = None;
        if !enabled {
            state.requested = None;
            return;
        }
        let revision = state.revision;
        let path = state.design.path.clone();
        state.requested = Some((path.clone(), tile));
        drop(state);
        let language = crate::language::current();
        let weak = Rc::downgrade(&self.background.0);
        let task = cx.background_spawn(async move {
            language.activate();
            Picture::open(Path::new(&path), tile)
        });
        cx.spawn(async move |_, cx| {
            let result = task.await;
            if let Some(shared) = weak.upgrade() {
                let mut state = shared.borrow_mut();
                if state.revision != revision {
                    return;
                }
                match result {
                    Ok(image) => state.image = Some(image),
                    Err(error) => state.error = Some(error),
                }
                drop(state);
                cx.update(|cx| cx.refresh_windows());
            }
        })
        .detach();
    }

    fn pick_background(&mut self, cx: &mut Context<Self>) {
        let draft = self.settings_image();
        let mut state = draft.0.borrow_mut();
        if state.picking {
            return;
        }
        state.picking = true;
        state.error = None;
        drop(state);
        let weak = Rc::downgrade(&draft.0);
        let owner = Owner::current();
        let task = cx.background_spawn(async move {
            owner
                .choose(Target::Background(tr("背景画像を選択"), tr("画像ファイル")))
                .map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let selected = task.await;
            // 参照中に下書きが破棄されたら、別の設定画面へ結果を持ち越さない。
            let Some(draft) = weak.upgrade().map(Background) else {
                return;
            };
            let _ = this.update(cx, |_, cx| {
                draft.0.borrow_mut().picking = false;
                match selected {
                    Ok(Some(path)) => match path.into_os_string().into_string() {
                        Ok(value) => draft.set_path(value, cx),
                        Err(_) => {
                            draft.0.borrow_mut().error = Some(tr("画像パスを保存できません").into())
                        }
                    },
                    Err(error) => draft.0.borrow_mut().error = Some(error),
                    Ok(None) => {}
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn background_options(
        &self,
        draft: &Background,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut state = draft.0.borrow_mut();
        let design = state.design.clone();
        let field = state
            .editor
            .get_or_insert_with(|| {
                let input = cx.new(|cx| {
                    let mut field =
                        TextInput::with_placeholder(tr("画像のフルパスを入力または貼り付け"), cx);
                    field.set_text(design.path.clone(), cx);
                    field
                });
                cx.subscribe(&input, |this, field, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Submit) {
                        let path = field.read(cx).text().to_owned();
                        this.settings_image().set_path(path, cx);
                    }
                })
                .detach();
                input
            })
            .clone();
        let slider = state.slider.clone();
        let mut list =
            div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(6.))
                .child(tr("背景画像"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .rounded_md()
                                .border_1()
                                .border_color(rgb(p.line))
                                .px(px(6.))
                                .h(px(28.))
                                .child(field.clone()),
                        )
                        .child(choice(0, "適用", false, p).on_click(cx.listener(
                            move |this, _, _, cx| {
                                let path = field.read(cx).text().to_owned();
                                this.settings_image().set_path(path, cx);
                            },
                        )))
                        .child(
                            choice(1, "参照…", false, p)
                                .when(state.picking, |d| d.opacity(0.5))
                                .on_click(cx.listener(|this, _, _, cx| this.pick_background(cx))),
                        )
                        .child(choice(2, "解除", false, p).on_click(cx.listener(
                            |this, _, _, cx| this.settings_image().set_path(String::new(), cx),
                        ))),
                );
        if let Some(error) = &state.error {
            list = list.child(
                div()
                    .text_color(rgb(if p.dark { 0xff9b92 } else { 0xb02d22 }))
                    .child(error.clone()),
            );
        }
        drop(state);
        let track = div()
            .on_children_prepainted(move |rects, _, _| {
                if let Some(track) = rects.first() {
                    slider.set(*track);
                }
            })
            .h(px(28.))
            .flex_1()
            .flex()
            .items_center()
            .cursor_pointer()
            .child(
                div().w_full().h(px(5.)).bg(rgb(p.line)).rounded_md().child(
                    div()
                        .h_full()
                        .w(relative(f32::from(design.opacity) / 100.))
                        .bg(rgb(p.accent))
                        .rounded_md(),
                ),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, _, cx| {
                    this.settings_image().0.borrow_mut().sliding = true;
                    this.settings_image().slide(e.position.x);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if e.dragging() && this.settings_image().0.borrow().sliding {
                    this.settings_image().slide(e.position.x);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.settings_image().0.borrow_mut().sliding = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.settings_image().0.borrow_mut().sliding = false),
            );
        let step = |id, label, delta: i8| {
            choice(id, label, false, p).on_click(cx.listener(move |this, _, _, cx| {
                let bg = this.settings_image();
                let mut state = bg.0.borrow_mut();
                state.design.opacity = state.design.opacity.saturating_add_signed(delta).min(100);
                drop(state);
                cx.notify();
            }))
        };
        list = list.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(tr("不透明度"))
                .child(step(3, "−", -1))
                .child(track)
                .child(step(4, "＋", 1))
                .child(div().w(px(45.)).child(format!("{} %", design.opacity))),
        );
        let mut modes = div().flex().flex_wrap().gap(px(5.));
        for (i, &(mode, label)) in MODES.iter().enumerate() {
            modes = modes.child(choice(i + 5, label, design.mode == mode, p).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.settings_image().0.borrow_mut().design.mode = mode;
                    cx.notify();
                }),
            ));
        }
        let mut axes = div().flex().flex_wrap().gap(px(5.));
        for (i, label) in ["左", "中央", "右", "上", "中央", "下"]
            .into_iter()
            .enumerate()
        {
            let value = [Alignment::Start, Alignment::Center, Alignment::End][i % 3];
            let active = if i < 3 { design.x } else { design.y };
            axes = axes.child(
                choice(i + 10, label, active == value, p)
                    .when(i == 3, |d| d.ml(px(12.)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let bg = this.settings_image();
                        let mut state = bg.0.borrow_mut();
                        if i < 3 {
                            state.design.x = value;
                        } else {
                            state.design.y = value;
                        }
                        drop(state);
                        cx.notify();
                    })),
            );
        }
        list.child(modes).child(axes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn half_size_uses_window_coordinates_across_both_panes() {
        let left = Background::default();
        let right = left.clone();
        left.read_shared(&json!({
            "BackgroundImagePath":r"C:\sample.png","BackgroundImageStretch":"HalfSize",
            "BackgroundImageHorizontalAlignment":"Right","BackgroundImageVerticalAlignment":"End",
            "BackgroundImageOpacity":0.09
        }));
        assert_eq!(
            right.0.borrow().design.bounds([1000., 600.], [400., 200.]),
            [400., 300., 600., 300.]
        );
        let mut data = json!({});
        right.write_shared(&mut data);
        assert_eq!(data["BackgroundImageHorizontalAlignment"], "End");
        assert_eq!(data["BackgroundImageOpacity"], 0.09);
    }

    #[test]
    fn tiny_tiles_are_batched_and_preserve_the_same_origin_across_panes() {
        let bitmap = image::RgbaImage::from_fn(3, 1, |x, _| image::Rgba([x as u8, 0, 0, 255]));
        let (block, repeat) = tile_block(bitmap, [3, 1]);
        assert_eq!(repeat, [86, 256]);
        assert_eq!(block.dimensions(), (258, 256));
        assert_eq!(block.get_pixel(257, 222).0, [2, 0, 0, 255]);
        let left = first_tile(201., 50., 258.);
        let right = first_tile(201., 534., 258.);
        assert_eq!((right - left).rem_euclid(258.), 0.);
    }
}
