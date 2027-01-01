//! Alt+P の右側プレビュー。選択が落ち着くまでファイルを開かず、古い読み取り結果を破棄する。
use super::{
    Explorer,
    listing::render_image,
    model::Tab,
    view::{Palette, glyph},
};
use crate::{
    language::tr,
    preview_content::{self, Content},
};
use gpui::{
    Context, CursorStyle, Div, MouseButton, MouseDownEvent, MouseMoveEvent, RenderImage,
    SharedString, div, img, prelude::*, px, relative, rgb, uniform_list,
};
use std::{
    ffi::OsString,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Default)]
enum View {
    #[default]
    Empty,
    Loading,
    Note(String),
    Text {
        lines: Arc<Vec<SharedString>>,
        widest: usize,
    },
    Image {
        bitmap: Arc<RenderImage>,
        skipped_images: bool,
    },
}

impl View {
    fn text(input: String) -> Self {
        // 1 行だけの巨大なログも仮想化する。絵文字などは書記素の途中で分割しない。
        let mut rows = vec![];
        let mut widest = 0;
        let mut max = 0;
        for line in input.lines() {
            let mut text = String::new();
            let mut width = 0;
            for cluster in line.graphemes(true).chain(std::iter::once("")) {
                if width >= 256 || cluster.is_empty() {
                    if width > max {
                        widest = rows.len();
                        max = width;
                    }
                    rows.push(SharedString::from(std::mem::take(&mut text)));
                    width = 0;
                    if cluster.is_empty() {
                        break;
                    }
                }
                if cluster == "\t" {
                    text.push_str("    ");
                    width += 4;
                } else {
                    text.push_str(cluster);
                    width += if cluster.is_ascii() { 1 } else { 2 };
                }
            }
        }
        if rows.is_empty() {
            return Self::Empty;
        }
        Self::Text {
            lines: Arc::new(rows),
            widest,
        }
    }
}

struct Source {
    tab: u64,
    listing: usize,
    name: OsString,
}

#[derive(Default)]
pub struct Preview {
    pub visible: bool,
    source: Option<Source>,
    content: View,
    cancelled: Arc<AtomicBool>,
    revision: u64,
    width: Option<f32>,
    resize: Option<(f32, f32)>,
}

impl Drop for Preview {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

impl Preview {
    pub fn toggle(&mut self, cx: &mut Context<Explorer>) {
        self.visible = !self.visible;
        if !self.visible {
            self.clear(cx);
        }
        cx.notify();
    }

    pub(super) fn clear(&mut self, cx: &mut gpui::App) {
        self.cancelled.store(true, Ordering::Relaxed);
        self.source = None;
        self.resize = None;
        if let View::Image { bitmap: image, .. } = std::mem::take(&mut self.content) {
            cx.drop_image(image, None);
        }
    }

    fn sync(&mut self, tab: &Tab, cx: &mut Context<Explorer>) {
        let entry = (!tab.loading && tab.selection_count() > 0)
            .then(|| {
                tab.cursor
                    .filter(|&i| tab.selected(i))
                    .or_else(|| (0..tab.len()).find(|&i| tab.selected(i)))
            })
            .flatten()
            .and_then(|i| tab.entry(i))
            .filter(|entry| !entry.directory);
        let Some(entry) = entry else {
            if self.source.is_some() {
                self.clear(cx);
            }
            return;
        };
        if self.source.as_ref().is_some_and(|old| {
            old.tab == tab.id && old.listing == tab.listing_id() && old.name == entry.name
        }) {
            return;
        }
        self.clear(cx);
        self.source = Some(Source {
            tab: tab.id,
            listing: tab.listing_id(),
            name: entry.name.clone(),
        });
        self.content = View::Loading;
        self.revision = self.revision.wrapping_add(1);
        self.cancelled = Arc::new(AtomicBool::new(false));
        let token = self.cancelled.clone();
        let path = tab.path().join(&entry.name);
        let timer = cx.background_executor().timer(Duration::from_millis(110));
        let task = cx.background_spawn(async move {
            timer.await;
            let cancelled = || token.load(Ordering::Relaxed);
            if cancelled() {
                return (token, View::Empty);
            }
            let view = match preview_content::load(&path, cancelled) {
                Ok(Content::Image {
                    pixels,
                    skipped_images,
                }) => View::Image {
                    bitmap: render_image(pixels),
                    skipped_images,
                },
                Ok(Content::Text(text)) => View::text(text),
                Ok(Content::Note(note)) => View::Note(note),
                Ok(Content::Empty) => View::Empty,
                Err(e) => View::Note(format!("プレビューできません。\n{e}")),
            };
            (token, view)
        });
        cx.spawn(async move |this, cx| {
            let (token, view) = task.await;
            if token.load(Ordering::Relaxed) {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                if Arc::ptr_eq(&this.preview.cancelled, &token) {
                    this.preview.content = view;
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

impl Explorer {
    pub(super) fn with_preview(&mut self, list: Div, p: Palette, cx: &mut Context<Self>) -> Div {
        if !self.preview.visible {
            return list;
        }
        self.preview.sync(&self.pages[self.active].tab, cx);
        let name = self
            .preview
            .source
            .as_ref()
            .map(|s| s.name.to_string_lossy().into_owned())
            .unwrap_or_else(|| tr("プレビュー").to_owned());
        let width = self.preview.width.unwrap_or(296.);
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .h(px(29.))
            .bg(rgb(p.bar))
            .border_b_1()
            .border_color(rgb(p.line))
            .pl(px(8.))
            .child(div().flex_1().min_w_0().truncate().child(name))
            .child(
                div()
                    .id("close-preview")
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(26.))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgb(p.hover)))
                    .child(glyph("\u{e711}").text_size(px(11.)))
                    .on_click(cx.listener(|this, _, _, cx| this.preview.toggle(cx))),
            );
        let body = div().flex_1().min_h_0().overflow_hidden().p(px(8.));
        let body = match &self.preview.content {
            View::Image {
                bitmap,
                skipped_images,
            } => body
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .child(img(bitmap.clone()).size_full()),
                )
                .when(*skipped_images, |view| {
                    view.child(
                        div()
                            .text_color(rgb(p.sub))
                            .child(tr("リンク画像または埋め込み画像を省略しました")),
                    )
                }),
            View::Text { lines, widest } => {
                let rows = lines.clone();
                body.child(
                    uniform_list(
                        ("preview-rows", self.preview.revision),
                        rows.len(),
                        move |range, _, _| {
                            range
                                .map(|i| {
                                    div()
                                        .h(px(20.))
                                        .line_height(px(20.))
                                        .whitespace_nowrap()
                                        .font_family("Consolas")
                                        .text_size(px(13.))
                                        .child(rows[i].clone())
                                })
                                .collect::<Vec<_>>()
                        },
                    )
                    .with_width_from_item(Some(*widest))
                    .with_horizontal_sizing_behavior(
                        gpui::ListHorizontalSizingBehavior::Unconstrained,
                    )
                    .size_full(),
                )
            }
            state => {
                let label = match state {
                    View::Loading => tr("読み込み中…"),
                    View::Note(note) => tr(note),
                    _ => tr("プレビューできるファイルを選択してください"),
                };
                body.text_color(rgb(p.sub)).child(label.to_owned())
            }
        };
        let pane = div()
            .relative()
            .w(px(width))
            .max_w(relative(0.55))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(rgb(p.surface))
            .border_l_1()
            .border_color(rgb(p.line))
            .child(header)
            .child(body)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(5.))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.preview.resize = Some((f32::from(e.position.x), width));
                        }),
                    ),
            );
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .child(list)
            .child(pane)
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if e.dragging()
                    && let Some((x, width)) = this.preview.resize
                {
                    this.preview.width =
                        Some((width + x - f32::from(e.position.x)).clamp(156., 900.));
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.preview.resize = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.preview.resize = None),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_lines_are_bounded_without_splitting_combining_characters() {
        let input = format!("{}\n{}\t資料", "x".repeat(255), "e\u{301}".repeat(258));
        let View::Text { lines, widest } = View::text(input) else {
            panic!()
        };
        assert_eq!(lines.len(), 4);
        assert_eq!(widest, 1);
        assert!(lines[1].ends_with("e\u{301}"));
        assert!(lines.last().unwrap().ends_with("    資料"));
    }
}
