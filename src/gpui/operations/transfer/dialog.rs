//! 比較時のハンドルは保持しない。選択肢の可否はワーカーが取得した情報だけで判断する。
use super::{Access, Choice, Conflict, Paste, Question};
use crate::{
    dates::{Clock, Format},
    gui::{
        Explorer,
        view::{Palette, glyph},
    },
    journal::Version,
    language::{fill, status_size, tr},
};
use gpui::{
    ClickEvent, Context, Div, Pixels, Point, Stateful, anchored, deferred, div, prelude::*, px,
    rgb, rgba, uniform_list,
};

const ROW: f32 = 138.;
const MENU: f32 = 208.;
const ACTIONS: [(Choice, &str, &str); 4] = [
    (Choice::Replace, "置換", "元のファイルで上書き"),
    (Choice::Skip, "スキップ", "既存のファイルを残す"),
    (Choice::Both, "両方保持", "別名で追加"),
    (Choice::Pending, "選択を解除", ""),
];

#[derive(Clone, Copy)]
pub(super) struct Picker {
    pub index: Option<usize>,
    pub position: Point<Pixels>,
    pub focus: usize,
}

fn button(label: &'static str, selected: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(label)
        .px(px(10.))
        .py(px(6.))
        .rounded_md()
        .cursor_pointer()
        .border_1()
        .border_color(rgb(p.line))
        .bg(rgb(p.bar))
        .when(selected, |d| {
            d.bg(rgb(p.select)).border_color(rgb(p.accent))
        })
        .hover(|s| s.bg(rgb(p.hover)))
        .child(tr(label))
}

fn panel(
    label: &'static str,
    item: Option<Version>,
    other: Option<Version>,
    clock: &Clock,
    p: Palette,
) -> Div {
    let newer = item
        .zip(other)
        .is_some_and(|(a, b)| a.modified > b.modified);
    let heading = div()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(div().flex_1().truncate().child(tr(label)))
        .when(newer, |d| {
            d.child(
                div()
                    .flex_none()
                    .px(px(6.))
                    .rounded_sm()
                    .bg(rgb(p.select))
                    .text_color(rgb(p.accent))
                    .text_size(px(12.))
                    .child(tr("新しい")),
            )
        });
    let card = div()
        .flex_1()
        .min_w_0()
        .h(px(80.))
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(3.))
        .px(px(10.))
        .rounded_md()
        .border_1()
        .border_color(rgb(p.line))
        .bg(rgb(p.bar))
        .child(heading);
    match item {
        Some(v) => {
            let bytes = format!("{} {}", v.size, tr("バイト"));
            let size = if v.size >= 1024 {
                format!("{}  ({bytes})", status_size(v.size.into()))
            } else {
                bytes
            };
            card.child(div().truncate().child(size))
                .child(div().truncate().child(clock.text(v.modified)))
        }
        None => card.child(div().text_color(rgb(p.sub)).child("—")),
    }
}

impl Paste {
    fn enabled(&self, index: Option<usize>, action: Choice) -> bool {
        index.is_none_or(|i| {
            self.conflicts
                .get(i)
                .is_some_and(|row| row.access.allows(action))
        })
    }

    pub(in crate::gui::operations) fn picker_key(&mut self, key: &str) -> bool {
        let Some(mut picker) = self.picker else {
            return false;
        };
        match key {
            "escape" => self.picker = None,
            "enter" | "space" => {
                self.picker = None;
                self.choose(picker.index, ACTIONS[picker.focus].0);
            }
            "up" | "down" => {
                let len = ACTIONS.len();
                let step = if key == "up" { len - 1 } else { 1 };
                for _ in 0..len {
                    picker.focus = (picker.focus + step) % len;
                    if self.enabled(picker.index, ACTIONS[picker.focus].0) {
                        break;
                    }
                }
                self.picker = Some(picker);
            }
            _ => {}
        }
        true
    }

    fn action_button(
        &self,
        index: Option<usize>,
        action: Choice,
        label: &'static str,
        p: Palette,
        cx: &Context<Explorer>,
    ) -> Stateful<Div> {
        let selected =
            index.is_some_and(|i| self.conflicts[i].choice == action) && action != Choice::Pending;
        let button = button(label, selected, p);
        if !self.enabled(index, action) {
            return button.opacity(0.42);
        }
        button.on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            if let Some(Question::Transfer(plan)) = &mut this.ops.question {
                plan.picker = None;
                plan.choose(index, action);
                cx.notify();
            }
        }))
    }

    fn dropdown(&self, index: Option<usize>, p: Palette, cx: &Context<Explorer>) -> Stateful<Div> {
        let selected = index.map_or(Choice::Pending, |i| self.conflicts[i].choice);
        let label = ACTIONS
            .iter()
            .find(|(a, _, _)| *a == selected && *a != Choice::Pending)
            .map_or("操作を選択…", |(_, label, _)| *label);
        div()
            .id("choose-operation")
            .w(px(MENU))
            .h(px(32.))
            .flex_none()
            .flex()
            .items_center()
            .px(px(9.))
            .gap(px(6.))
            .border_1()
            .border_color(rgb(p.line))
            .rounded_md()
            .bg(rgb(p.bar))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(p.hover)))
            .child(div().flex_1().truncate().child(tr(label)))
            .child(glyph("\u{e70d}").text_size(px(11.)))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if let Some(Question::Transfer(plan)) = &mut this.ops.question {
                    // 打鍵直後の Enter が意図しない置換にならないよう、未選択時は解除に合わせる。
                    let focus = ACTIONS
                        .iter()
                        .position(|(a, _, _)| *a == selected)
                        .unwrap_or(ACTIONS.len() - 1);
                    plan.picker = Some(Picker {
                        index,
                        position: event.position(),
                        focus,
                    });
                    cx.notify();
                }
            }))
    }

    fn row(&self, i: usize, clock: &Clock, p: Palette, cx: &Context<Explorer>) -> Stateful<Div> {
        let Conflict {
            index,
            from,
            to,
            access,
            ..
        } = &self.conflicts[i];
        let source = &self.paths[*index];
        let name = source
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let title = div()
            .flex()
            .items_center()
            .gap(px(9.))
            .child(
                glyph(if self.can_merge() {
                    "\u{e8b7}"
                } else {
                    "\u{e7c3}"
                })
                .text_color(rgb(p.accent)),
            )
            .child(div().truncate().text_size(px(15.)).child(name))
            .child(
                div().flex_1().truncate().text_color(rgb(p.sub)).child(
                    source
                        .parent()
                        .unwrap_or(source)
                        .to_string_lossy()
                        .into_owned(),
                ),
            );
        // 見出しを除いた比較パネルの中央に操作欄を合わせる。
        let comparison = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(panel("元のファイル", *from, *to, clock, p))
            .child(glyph("\u{e72a}"))
            .child(panel("既存のファイル", *to, *from, clock, p))
            .when(self.conflicts.len() > 1, |d| {
                d.child(self.dropdown(Some(i), p, cx))
            });
        let message = match access {
            _ if self.can_merge() => tr("同名フォルダーの中身を確認して結合できます。"),
            Access::SkipOnly => tr("比較できません。スキップまたはキャンセルしてください。"),
            Access::Both(reason) => tr(reason),
            Access::Replace => "",
        };
        let destination = self
            .merge
            .as_ref()
            .filter(|plan| plan.active)
            .and_then(|plan| plan.destination(source).ok());
        div()
            .id(("conflict", i))
            .w_full()
            .h(px(ROW))
            .flex()
            .flex_col()
            .gap(px(4.))
            .pt(px(4.))
            .pr(px(8.))
            .border_b_1()
            .border_color(rgb(p.line))
            .child(title)
            .child(comparison)
            .when(!message.is_empty() || destination.is_some(), |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .truncate()
                        .text_color(rgb(p.sub))
                        .child(message)
                        .when_some(destination, |d, path| {
                            d.child(format!("  → {}", path.display()))
                        }),
                )
            })
    }

    pub(in crate::gui::operations) fn overlay(
        &self,
        p: Palette,
        cx: &mut Context<Explorer>,
    ) -> Div {
        let n = self.conflicts.len();
        let destination = tr(if self.cut {
            "移動先"
        } else {
            "コピー先"
        });
        let status = if self.pending == 0 {
            tr("すべて選択済み").into()
        } else {
            fill("未選択 {0} 件", self.pending)
        };
        let list = uniform_list(
            "transfer-review",
            n,
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                let Some(Question::Transfer(plan)) = &this.ops.question else {
                    return Vec::new();
                };
                let clock = Clock::new(Format::Universal);
                range
                    .map(|i| plan.row(i, &clock, p, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .w_full()
        .min_h_0()
        .h(px(n.min(4) as f32 * ROW));
        let body = div()
            .w(px(if n == 1 { 700. } else { 920. }))
            .max_w_full()
            .max_h_full()
            .p(px(18.))
            .gap(px(10.))
            .flex()
            .flex_col()
            .border_1()
            .border_color(rgb(p.line))
            .rounded_lg()
            .bg(rgb(p.surface))
            .text_color(rgb(p.text))
            .child(
                div()
                    .text_size(px(18.))
                    .child(if self.can_merge() {
                        tr("フォルダーの結合").to_owned()
                    } else {
                        fill("同じ名前のファイルが {0} 件あります", n)
                    }),
            )
            .child(
                div()
                    .truncate()
                    .text_color(rgb(p.sub))
                    .child(format!("{destination}　{}", self.folder.display())),
            )
            .when(n > 1, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(10.))
                        .pr(px(8.))
                        .child(tr("すべてに適用"))
                        .child(self.dropdown(None, p, cx)),
                )
            })
            .child(list)
            .when(self.can_merge(), |d| {
                d.child(button("フォルダーを結合…", false, p).on_click(cx.listener(
                    |this, _, _, cx| {
                        cx.stop_propagation();
                        if matches!(this.ops.question.as_ref(), Some(Question::Transfer(plan)) if plan.can_merge())
                            && let Some(Question::Transfer(plan)) = this.ops.question.take() {
                            this.run_operation(move || plan.review_merge(), cx);
                        }
                    },
                )))
            })
            .when(n == 1, |d| {
                d.child(div().flex().gap(px(8.)).children(ACTIONS[..3].iter().map(
                    |&(action, label, hint)| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .text_center()
                            .child(self.action_button(Some(0), action, label, p, cx))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(p.sub))
                                    .child(tr(hint)),
                            )
                    },
                )))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(glyph("\u{e7ba}"))
                    .child(tr("置換は元に戻せません。")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().truncate().child(status))
                    .when(n == 1 && self.pending == 0, |d| {
                        d.child(self.action_button(Some(0), Choice::Pending, "選択を解除", p, cx))
                    })
                    .child(div().flex_1())
                    .child(
                        button("続行", self.pending == 0, p)
                            .when(self.pending == 0, |d| {
                                d.on_click(cx.listener(|this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.answer(true, window, cx);
                                }))
                            })
                            .when(self.pending != 0, |d| d.opacity(0.45)),
                    )
                    .child(button("キャンセル", false, p).on_click(cx.listener(
                        |this, _, window, cx| {
                            cx.stop_propagation();
                            this.answer(false, window, cx);
                        },
                    ))),
            );
        let mut overlay = div()
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000055))
            .flex()
            .items_center()
            .justify_center()
            .child(body);
        if let Some(picker) = self.picker {
            let popup = div()
                .id("operation-menu")
                .occlude()
                .w(px(274.))
                .flex()
                .flex_col()
                .p(px(4.))
                .bg(rgb(p.surface))
                .border_1()
                .border_color(rgb(p.line))
                .rounded_md()
                .shadow_md()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    if let Some(Question::Transfer(plan)) = &mut this.ops.question {
                        plan.picker = None;
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .children(ACTIONS.iter().enumerate().map(|(i, &(action, label, _))| {
                    self.action_button(picker.index, action, label, p, cx)
                        .when(i == picker.focus, |d| d.border_color(rgb(p.accent)))
                }));
            overlay = overlay.child(
                deferred(
                    anchored()
                        .position(picker.position)
                        .snap_to_window_with_margin(px(6.))
                        .child(popup),
                )
                .priority(4),
            );
        }
        overlay
    }
}
