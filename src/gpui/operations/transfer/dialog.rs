//! 比較時のハンドルは保持しない。選択肢の可否はワーカーが取得した情報だけで判断する。
use super::{Access, Choice, Conflict, Mode, Paste, Question};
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
    ClickEvent, Context, Div, Pixels, Point, Size, Stateful, anchored, deferred, div, prelude::*,
    px, rgb, rgba, uniform_list,
};
use std::path::{Path, PathBuf};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;

// 通常版の比較カードと同じ高さ。メニューはファイル名の行を除き、カードの中央に揃える。
const ROW: f32 = 136.;
const CARD: f32 = 82.;
const GAP: f32 = 10.;

fn content_width(viewport: f32, single: bool) -> f32 {
    (viewport - 76.).clamp(430., if single { 660. } else { 880. })
}

// 左右の内側余白と枠を含む幅を比較・結合の最終確認で共用する。
fn outer_width(viewport: f32, single: bool) -> Pixels {
    px(content_width(viewport, single) + 2. * (20. + 1.))
}

fn menu_width(content: f32) -> f32 {
    (content * 0.3).clamp(160., 244.)
}

// 展開したパスも 1 行として扱う。行番号でなく元の競合番号を選択状態のキーにする。
fn row_at(pos: usize, expanded: Option<usize>) -> (usize, bool) {
    if let Some(i) = expanded
        && pos > i
    {
        (pos - 1, pos - 1 == i)
    } else {
        (pos, false)
    }
}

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
        .role(gpui::Role::Button)
        .aria_label(tr(label))
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.))
        .px(px(9.))
        .rounded(px(5.))
        .cursor_pointer()
        .border_1()
        .border_color(rgb(p.line))
        .bg(rgb(p.bar))
        .when(selected, |d| {
            d.bg(rgb(p.select)).border_color(rgb(p.accent))
        })
        .hover(|s| s.bg(rgb(p.hover)))
        .child(div().min_w_0().truncate().child(tr(label)))
}

fn rule(p: Palette) -> Div {
    div().flex_none().w_full().h(px(1.)).bg(rgb(p.line))
}

fn directory(v: Version) -> bool {
    v.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0
}

fn size(item: Version, exact: bool) -> String {
    if directory(item) {
        tr("フォルダー").to_owned()
    } else if item.size >= 1024 && !exact {
        status_size(item.size.into())
    } else {
        format!("{} {}", item.size, tr("バイト"))
    }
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
        .h(px(CARD))
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(3.))
        .px(px(12.))
        .rounded_md()
        .border_1()
        .border_color(rgb(p.line))
        .bg(rgb(p.bar))
        .child(heading);
    match item {
        Some(v) => card
            .child(div().truncate().child(size(v, false)))
            .child(div().truncate().child(clock.text(v.modified))),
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
        // 詳細を閉じるキーを確認画面まで伝播させない。
        if self.inspecting.is_some() {
            if matches!(key, "escape" | "enter") {
                self.inspecting = None;
            }
            return true;
        }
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

    fn dropdown(
        &self,
        index: Option<usize>,
        width: f32,
        p: Palette,
        cx: &Context<Explorer>,
    ) -> Stateful<Div> {
        let selected = index.map_or(Choice::Pending, |i| self.conflicts[i].choice);
        let label = ACTIONS
            .iter()
            .find(|(a, _, _)| *a == selected && *a != Choice::Pending)
            .map_or("操作を選択…", |(_, label, _)| *label);
        div()
            .id("choose-operation")
            .role(gpui::Role::Button)
            .aria_label(tr(label))
            .aria_description(index.map_or_else(
                || tr("すべてに適用").to_owned(),
                |i| {
                    let target = self.target_path(&self.paths[self.conflicts[i].index]);
                    target
                        .strip_prefix(&self.folder)
                        .unwrap_or(&target)
                        .to_string_lossy()
                        .into_owned()
                },
            ))
            .w(px(width))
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
            .child(div().flex_1().min_w_0().truncate().child(tr(label)))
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

    // 結合後は同じ名前の項目が別の階層にも存在する。選択画面・詳細画面の両方で
    // 実行時と同じ宛先を使い、パスの表示だけのためにディスクを調べ直さない。
    fn target_path(&self, source: &Path) -> PathBuf {
        if let Some(plan) = self.merge.as_ref().filter(|plan| plan.active) {
            return plan.destination(source).unwrap_or_default();
        }
        self.folder.join(source.file_name().unwrap_or_default())
    }

    fn message(&self, row: &Conflict) -> &'static str {
        match row.access {
            _ if self.can_merge() => tr("同名フォルダーの中身を確認して結合できます。"),
            Access::SkipOnly => tr("比較できません。スキップまたはキャンセルしてください。"),
            Access::Both(reason) => tr(reason),
            Access::Replace => "",
        }
    }

    fn paths(&self, i: usize, full: bool, p: Palette) -> Div {
        let row = &self.conflicts[i];
        let source = &self.paths[row.index];
        let target = self.target_path(source);
        let clock = Clock::new(Format::Universal);
        let mut body = div().flex().flex_col().gap(px(if full { 10. } else { 3. }));
        for (title, path, info, other) in [
            ("元", source, row.from, row.to),
            ("先", &target, row.to, row.from),
        ] {
            let mut caption = tr(title).to_owned();
            if full && let Some(v) = info {
                use std::fmt::Write as _;
                let _ = write!(caption, "　{}　{}", size(v, true), clock.text(v.modified));
                if other.is_some_and(|o| v.modified > o.modified) {
                    caption.push('　');
                    caption.push_str(tr("新しい"));
                }
            }
            body = body
                .child(div().text_color(rgb(p.accent)).child(caption))
                .child(
                    div()
                        .when(!full, |d| d.truncate())
                        .child(path.to_string_lossy().into_owned()),
                );
        }
        let message = self.message(row);
        body.when(!message.is_empty(), |d| {
            d.child(
                div()
                    .text_color(rgb(p.sub))
                    .when(!full, |d| d.truncate())
                    .child(message),
            )
        })
    }

    fn details(&self, i: usize, p: Palette, cx: &Context<Explorer>) -> Div {
        div()
            .w(px(742.))
            .max_w_full()
            .max_h_full()
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .bg(rgb(p.surface))
            .border_1()
            .border_color(rgb(p.line))
            .rounded_lg()
            .shadow_lg()
            .child(
                div()
                    .flex_none()
                    .text_size(px(19.))
                    .line_height(px(26.))
                    .child(tr("詳細")),
            )
            .child(rule(p))
            .child(
                div()
                    .id(("comparison-details", i))
                    .min_h_0()
                    .max_h(px(480.))
                    .overflow_y_scroll()
                    .child(self.paths(i, true, p)),
            )
            .child(rule(p))
            .child(
                div().flex().flex_none().justify_end().child(
                    button("戻る", false, p)
                        .w(px(110.))
                        .h(px(34.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(Question::Transfer(plan)) = &mut this.ops.question {
                                plan.inspecting = None;
                                cx.notify();
                            }
                        })),
                ),
            )
    }

    fn row(
        &self,
        i: usize,
        clock: &Clock,
        menu: f32,
        p: Palette,
        cx: &Context<Explorer>,
    ) -> Stateful<Div> {
        let row = &self.conflicts[i];
        let source = &self.paths[row.index];
        let target = self.target_path(source);
        let name = target
            .strip_prefix(&self.folder)
            .unwrap_or(&target)
            .to_string_lossy()
            .into_owned();
        let name = if matches!(self.mode, Mode::Mixed { .. }) {
            let action = if self.mode.moves(source, &self.folder) {
                "移動"
            } else {
                "コピー"
            };
            format!("{}　{name}", tr(action))
        } else {
            name
        };
        let multiple = self.conflicts.len() > 1;
        let expanded = self.expanded == Some(i);
        let title = div()
            .flex()
            .items_center()
            .h(px(24.))
            .flex_none()
            .gap(px(9.))
            .when(multiple, |d| d.mr(px(menu + GAP)))
            .child(
                div()
                    .id("expand")
                    .w(px(28.))
                    .h(px(19.))
                    .flex()
                    .flex_none()
                    .justify_center()
                    .items_center()
                    .rounded(px(5.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .bg(rgb(p.bar))
                    .hover(|s| s.bg(rgb(p.hover)))
                    .cursor_pointer()
                    .child(glyph(if expanded { "\u{e70d}" } else { "\u{e76c}" }).text_size(px(9.)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(Question::Transfer(plan)) = &mut this.ops.question {
                            plan.expanded = (plan.expanded != Some(i)).then_some(i);
                            cx.notify();
                        }
                    })),
            )
            .child(
                glyph(if row.from.is_some_and(directory) {
                    "\u{e8b7}"
                } else {
                    "\u{e7c3}"
                })
                .size(px(22.))
                .text_size(px(19.))
                .text_color(rgb(p.accent)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(15.))
                    .child(name),
            )
            .child(
                button("詳細", false, p)
                    .h(px(23.))
                    .px(px(7.))
                    .flex_none()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(Question::Transfer(plan)) = &mut this.ops.question {
                            plan.inspecting = Some(i);
                            cx.notify();
                        }
                    })),
            );
        let comparison = div()
            .flex()
            .flex_none()
            .h(px(CARD))
            .mt(px(6.))
            .items_center()
            .gap(px(GAP))
            .child(panel("元のファイル", row.from, row.to, clock, p))
            .child(glyph("\u{e72a}").size(px(16.)))
            .child(panel("既存のファイル", row.to, row.from, clock, p))
            .when(multiple, |d| d.child(self.dropdown(Some(i), menu, p, cx)));
        let message = self.message(row);
        div()
            .id(("conflict", i))
            .w_full()
            .h(px(ROW))
            .flex()
            .flex_col()
            .pt(px(4.))
            .when(multiple && i + 1 < self.conflicts.len() && !expanded, |d| {
                d.border_b_1().border_color(rgb(p.line))
            })
            .child(title)
            .child(comparison)
            .when(!message.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .truncate()
                        .text_color(rgb(p.sub))
                        .child(message),
                )
            })
    }

    fn list(&self, menu: f32, p: Palette, cx: &Context<Explorer>) -> gpui::UniformList {
        let count = self.conflicts.len() + usize::from(self.expanded.is_some());
        uniform_list(
            "transfer-review",
            count,
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                let Some(Question::Transfer(plan)) = &this.ops.question else {
                    return Vec::new();
                };
                let clock = Clock::new(Format::Universal);
                range
                    .map(|pos| {
                        let (i, paths) = row_at(pos, plan.expanded);
                        if paths {
                            div()
                                .id(("paths", i))
                                .w_full()
                                .h(px(ROW))
                                .px(px(10.))
                                .border_b_1()
                                .border_color(rgb(p.line))
                                .child(plan.paths(i, false, p))
                        } else {
                            plan.row(i, &clock, menu, p, cx)
                        }
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .w_full()
        .min_h_0()
        .h(px((count.min(4) as f32 * ROW).min(520.)))
    }

    fn single_actions(&self, p: Palette, cx: &Context<Explorer>) -> Div {
        div()
            .flex()
            .flex_none()
            .gap(px(GAP))
            .children(ACTIONS[..3].iter().map(|&(action, label, hint)| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .text_center()
                    .child(self.action_button(Some(0), action, label, p, cx).h(px(38.)))
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(rgb(p.sub))
                            .child(tr(hint)),
                    )
            }))
    }

    fn footer(&self, p: Palette, cx: &Context<Explorer>) -> Div {
        let ready = self.pending == 0;
        let status = if ready {
            tr("すべて選択済み").into()
        } else {
            fill("未選択 {0} 件", self.pending)
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(8.))
            .child(rule(p))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(GAP))
                    .child(glyph("\u{e7ba}").text_size(px(16.)))
                    .child(tr("置換は元に戻せません。")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(GAP))
                    .child(div().min_w_0().truncate().child(status))
                    .when(self.conflicts.len() == 1 && ready, |d| {
                        d.child(self.action_button(Some(0), Choice::Pending, "選択を解除", p, cx))
                    })
                    .child(div().flex_1())
                    .child(
                        button("続行", false, p)
                            .w(px(110.))
                            .h(px(34.))
                            .flex_none()
                            .when(ready, |d| {
                                d.bg(rgb(p.accent))
                                    .border_color(rgb(p.accent))
                                    .text_color(rgb(p.ink()))
                                    .hover(|s| s.bg(rgb(p.accent)).opacity(0.9))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.answer(true, window, cx);
                                    }))
                            })
                            .when(!ready, |d| d.opacity(0.45)),
                    )
                    .child(
                        button("キャンセル", false, p)
                            .w(px(110.))
                            .h(px(34.))
                            .flex_none()
                            .on_click(cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.answer(false, window, cx);
                            })),
                    ),
            )
    }

    fn merge_button(p: Palette, cx: &Context<Explorer>) -> Stateful<Div> {
        button("フォルダーを結合…", false, p).flex_none().on_click(cx.listener(
            |this, _, _, cx| {
                cx.stop_propagation();
                if matches!(this.ops.question.as_ref(), Some(Question::Transfer(plan)) if plan.can_merge())
                    && let Some(Question::Transfer(plan)) = this.ops.question.take()
                {
                    this.run_transfer(plan.progress.clone(), move |_| plan.review_merge(), cx);
                }
            },
        ))
    }

    pub(in crate::gui::operations) fn confirmation(
        &self,
        viewport: Pixels,
        summary: String,
        p: Palette,
    ) -> (Pixels, Div) {
        let mut body = div().flex().flex_col().gap(px(GAP)).min_w_0();
        if let Some(plan) = self.merge.as_ref().filter(|plan| plan.active) {
            // パスは要約から切り離す。長い名前でも左右が入れ替わらず、末尾まで確認できる。
            for (source, target) in &plan.roots {
                for (label, path) in [
                    ("転送元", source),
                    (
                        if self.mode.moves(source, target) {
                            "移動先"
                        } else {
                            "コピー先"
                        },
                        target,
                    ),
                ] {
                    body = body.child(
                        div()
                            .flex_none()
                            .min_w_0()
                            .p(px(10.))
                            .bg(rgb(p.bar))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(rgb(p.line))
                            .child(div().text_color(rgb(p.accent)).child(tr(label)))
                            .child(div().child(path.to_string_lossy().into_owned())),
                    );
                }
            }
        }
        (
            outer_width(viewport.into(), self.conflicts.len() <= 1),
            body.child(div().flex_none().child(summary)),
        )
    }

    fn review_body(
        &self,
        viewport: Size<Pixels>,
        p: Palette,
        cx: &Context<Explorer>,
    ) -> Stateful<Div> {
        let n = self.conflicts.len();
        let single = n == 1;
        let width = content_width(viewport.width.into(), single);
        let menu = menu_width(width);
        let destination = tr(match self.mode {
            Mode::Move => "移動先",
            Mode::Copy => "コピー先",
            Mode::Mixed { .. } => "転送先",
        });
        div()
            .id("transfer-review")
            .role(gpui::Role::Dialog)
            .aria_label(if self.can_merge() {
                tr("フォルダーの結合").to_owned()
            } else {
                fill("同じ名前のファイルが {0} 件あります", n)
            })
            .w(outer_width(viewport.width.into(), single))
            .max_w_full()
            .max_h_full()
            .p(px(20.))
            .gap(px(8.))
            .flex()
            .flex_col()
            .border_1()
            .border_color(rgb(p.line))
            .rounded(px(10.))
            .shadow_lg()
            .bg(rgb(p.surface))
            .text_color(rgb(p.text))
            .child(
                div()
                    .flex_none()
                    .text_size(px(19.))
                    .line_height(px(26.))
                    .child(if self.can_merge() {
                        tr("フォルダーの結合").to_owned()
                    } else {
                        fill("同じ名前のファイルが {0} 件あります", n)
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(GAP))
                    .child(glyph("\u{e8b7}").text_color(rgb(p.accent)))
                    .child(div().flex_none().text_color(rgb(p.sub)).child(destination))
                    .child(
                        div().flex_1().min_w_0().truncate().child(
                            self.merge
                                .as_ref()
                                .filter(|plan| plan.active && plan.roots.len() == 1)
                                .map(|plan| plan.roots[0].1.as_path())
                                .unwrap_or(&self.folder)
                                .to_string_lossy()
                                .into_owned(),
                        ),
                    ),
            )
            .child(rule(p))
            .when(!single, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_end()
                        .gap(px(GAP))
                        .child(tr("すべてに適用"))
                        .child(self.dropdown(None, menu, p, cx)),
                )
            })
            .child(self.list(menu, p, cx))
            .when(self.can_merge(), |d| d.child(Self::merge_button(p, cx)))
            .when(single, |d| d.child(self.single_actions(p, cx)))
            .child(self.footer(p, cx))
    }

    pub(in crate::gui::operations) fn overlay(
        &self,
        p: Palette,
        viewport: Size<Pixels>,
        cx: &mut Context<Explorer>,
    ) -> Div {
        // 分割ペインの幅ではなくウィンドウ全体を基準に配置する。
        // 上に重ねて入力を受け止め、別ペインや背後の一覧にドラッグを伝えない。
        let mask = || {
            div()
                .flex_none()
                .w(viewport.width)
                .h(viewport.height)
                .occlude()
                .bg(rgba(0x00000055))
                .flex()
                .items_center()
                .justify_center()
                .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
                .on_mouse_move(|_, _, cx| cx.stop_propagation())
                .on_scroll(|_, _, cx| cx.stop_propagation())
        };
        let mut overlay = mask().child(self.review_body(viewport, p, cx));
        if let Some(i) = self.inspecting.filter(|&i| i < self.conflicts.len()) {
            // 裏の仮想リストを維持し、戻ったときに直前の位置で操作を続けられるようにする。
            overlay = overlay.child(
                div()
                    .absolute()
                    .inset_0()
                    .child(mask().p(px(16.)).child(self.details(i, p, cx))),
            );
        }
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
                .priority(6),
            );
        }

        div().absolute().inset_0().child(
            deferred(
                anchored()
                    .position(Point::default())
                    .snap_to_window()
                    .child(overlay),
            )
            .priority(5),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_reserves_room_for_both_versions_at_the_smallest_window_size() {
        for (width, content, menu) in [(770., 694., 208.2), (1100., 880., 244.)] {
            let w = content_width(width, false);
            assert_eq!(w, content);
            let choice = menu_width(w);
            assert!((choice - menu).abs() < 0.01);
            assert!((w - choice - 3. * GAP - 16.) / 2. >= 210.);
        }
        assert_eq!(content_width(1100., true), 660.);
        assert_eq!(outer_width(1100., true), px(702.));
        assert_eq!(outer_width(1100., false), px(922.));
        assert_eq!(outer_width(770., false), px(736.));
    }

    #[test]
    fn details_preserve_decisions_and_consume_the_dismissal_key() -> std::io::Result<()> {
        use super::super::{Effect, Origin};
        use std::fs;

        let root = tempfile::tempdir()?;
        let folder = root.path().join("比較先");
        fs::create_dir(&folder)?;
        let source = root.path().join("議事録.txt");
        let target = folder.join("議事録.txt");
        fs::write(&source, b"new")?;
        fs::write(&target, b"old")?;
        let Ok(Effect::Ask(Question::Transfer(mut plan))) =
            Paste::prepare(vec![source.clone()], folder, true, Origin::Drop)
        else {
            panic!("同名ファイルを検出できませんでした");
        };
        assert_eq!(plan.target_path(&source), target);
        plan.choose(Some(0), Choice::Skip);
        plan.expanded = Some(0);
        for key in ["enter", "escape"] {
            plan.inspecting = Some(0);
            assert!(plan.picker_key(key));
            assert!(plan.inspecting.is_none());
            assert_eq!(plan.expanded, Some(0));
            assert_eq!(plan.conflicts[0].choice, Choice::Skip);
            assert_eq!(plan.pending, 0);
            assert!(plan.choosing());
        }
        assert_eq!(fs::read(target)?, b"old");
        assert_eq!(fs::read(source)?, b"new");
        Ok(())
    }

    #[test]
    fn expanded_paths_do_not_change_the_index_of_subsequent_conflicts() {
        for expanded in [None, Some(0), Some(200), Some(99_999)] {
            let mut next = 0;
            for pos in 0..100_000 + usize::from(expanded.is_some()) {
                let (index, detail) = row_at(pos, expanded);
                if detail {
                    assert_eq!(Some(index), expanded);
                    assert_eq!(next, index + 1);
                } else {
                    assert_eq!(index, next);
                    next += 1;
                }
            }
            assert_eq!(next, 100_000);
        }
    }
}
