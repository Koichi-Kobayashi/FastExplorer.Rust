//! 通常版と共通の展開ワーカーから一度に一つだけ確認を受け取る。
//! 返事を送るまでロックを保持せず、キャンセルとウィンドウの破棄も可能にする。
use super::*;
use crate::archive::{
    extraction::{Choice, Prompt},
    overwrite::Answer,
};
use gpui::uniform_list;

pub(super) struct Question {
    prompt: Prompt,
    input: Option<Entity<TextInput>>,
}

impl Question {
    pub(super) fn poll(
        job: &Job,
        focus: &gpui::FocusHandle,
        window: &mut Window,
        cx: &mut Context<Explorer>,
    ) -> Option<Self> {
        let mut prompt = job.extraction.prompt.try_lock().ok()?.take()?;
        let (input, request_focus) = match &mut prompt {
            Prompt::Overwrite(q) => (None, std::mem::take(&mut q.first)),
            Prompt::Password(q) => (
                Some(cx.new(TextInput::password)),
                std::mem::take(&mut q.focus),
            ),
            Prompt::Destination(draft, _) => (
                Some(cx.new(|cx| {
                    let mut field = TextInput::new(cx);
                    field.set_text(draft.text.clone(), cx);
                    field
                })),
                std::mem::take(&mut draft.focus),
            ),
        };
        if let Some(field) = &input {
            cx.subscribe_in(field, window, |this, _, event, window, cx| match event {
                InputEvent::Cancel => this.cancel_archive(window, cx),
                InputEvent::Submit => this.answer_archive(Reply::Submit, window, cx),
                InputEvent::Changed => {
                    if let Packing::Running(state) = &mut this.packing
                        && let Some(q) = state.question.as_mut()
                        && let Prompt::Destination(draft, _) = &mut q.prompt
                    {
                        draft.edited();
                    }
                    cx.notify();
                }
            })
            .detach();
        }
        if request_focus {
            let target = input.as_ref().map(|field| field.focus_handle(cx));
            window.focus(target.as_ref().unwrap_or(focus), cx);
        }
        Some(Self { prompt, input })
    }

    pub(super) fn cancel(self) {
        if let Prompt::Overwrite(q) = self.prompt {
            let _ = q.sender.send(Answer::Cancel);
        }
    }

    pub(super) fn editing(&self) -> bool {
        self.input.is_some()
    }

    pub(super) fn render(&self, p: Palette, cx: &Context<Explorer>) -> (Div, Div) {
        let mut body = div().flex().flex_col().min_h_0().gap(px(10.));
        let mut buttons = div().flex().justify_end().gap(px(9.));
        let action = |label, reply| {
            button(label, false, p).on_click(cx.listener(move |this, _, window, cx| {
                this.answer_archive(reply, window, cx);
            }))
        };
        match &self.prompt {
            Prompt::Overwrite(q) => {
                let n = q.lines.len();
                let list = uniform_list(
                    "archive-collisions",
                    n,
                    cx.processor(move |this, range: std::ops::Range<usize>, _, _| {
                        let Packing::Running(state) = &this.packing else {
                            return Vec::new();
                        };
                        let Some(Question {
                            prompt: Prompt::Overwrite(q),
                            ..
                        }) = state.question.as_deref()
                        else {
                            return Vec::new();
                        };
                        range
                            .filter_map(|i| {
                                q.lines.get(i).map(|text| {
                                    div()
                                        .id(("collision", i))
                                        .h(px(68.))
                                        .w_full()
                                        .overflow_x_scroll()
                                        .border_b_1()
                                        .border_color(rgb(p.line))
                                        .child(div().whitespace_nowrap().child(text.clone()))
                                })
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .w_full()
                .min_h_0()
                .h(px(n.min(4) as f32 * 68.));
                body = body
                    .child(heading("ファイルの上書き確認"))
                    .child(fill(
                        "同じ名前のファイルが {0} 件あります。上書きしますか？",
                        n,
                    ))
                    .child(div().text_color(rgb(p.sub)).child(tr("書庫名 → 上書き先")))
                    .child(list)
                    .child(tr("置換は元に戻せません。"));
                buttons = buttons
                    .child(action("上書きする", Reply::Replace))
                    .child(action("連番を付ける", Reply::Number));
            }
            Prompt::Destination(draft, _) => {
                body = body
                    .child(heading("展開先を選択"))
                    .child(tr(if draft.picked.is_some() {
                        "選択したフォルダー内に展開します。"
                    } else {
                        "手入力すると新しいフォルダーを作成します。同名の場合は連番を付けます。"
                    }));
                if !draft.error.is_empty() {
                    body = body.child(div().text_color(rgb(p.accent)).child(draft.error.clone()));
                }
                buttons = buttons
                    .child(action("参照…", Reply::Browse))
                    .child(action("展開", Reply::Submit));
            }
            Prompt::Password(request) => {
                body = body
                    .child(heading("パスワード"))
                    .child(request.archive.clone())
                    .child(tr("この書庫のパスワードを入力してください。"));
                buttons = buttons.child(action("展開を続ける", Reply::Submit));
            }
        }
        if let Some(field) = &self.input {
            body = body.child(
                div()
                    .p(px(6.))
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(p.line))
                    .bg(rgb(p.bar))
                    .child(field.clone()),
            );
        }
        (body, buttons)
    }
}

#[derive(Clone, Copy)]
enum Reply {
    Submit,
    Browse,
    Number,
    Replace,
}

impl Explorer {
    fn answer_archive(&mut self, reply: Reply, window: &mut Window, cx: &mut Context<Self>) {
        let Packing::Running(state) = &mut self.packing else {
            return;
        };
        let Some(q) = state.question.as_mut() else {
            return;
        };
        if state.job.cancelled.load(Relaxed) {
            return;
        }
        let text = q
            .input
            .as_ref()
            .map(|field| field.read(cx).text())
            .unwrap_or_default();
        match (&mut q.prompt, reply) {
            (Prompt::Destination(draft, sender), Reply::Browse | Reply::Submit) => {
                if draft.picked.is_none() {
                    draft.text = text.to_owned();
                }
                let answer = if matches!(reply, Reply::Browse) {
                    Choice::Browse(std::mem::take(draft))
                } else if !text.trim().is_empty() {
                    Choice::Submit(std::mem::take(draft))
                } else {
                    return;
                };
                let _ = sender.send(answer);
            }
            (Prompt::Password(prompt), Reply::Submit) if !text.is_empty() => {
                prompt.password.push_str(text);
                let _ = prompt.sender.send(std::mem::take(&mut prompt.password));
            }
            (Prompt::Overwrite(prompt), Reply::Replace) => {
                let _ = prompt.sender.send(Answer::Replace);
            }
            (Prompt::Overwrite(prompt), Reply::Number) => {
                let _ = prompt.sender.send(Answer::Number);
            }
            _ => return,
        }
        state.question.take();
        self.focus_list(window, cx);
        cx.notify();
    }
}
