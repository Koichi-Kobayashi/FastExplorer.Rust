//! 圧縮レベル・辞書・スレッドの選択。キー操作とマウスは同じ選択肢をたどる。
use super::*;
use crate::archive::options::{DICTIONARIES, LEVELS, WORDS};
use gpui::FocusHandle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Field {
    Name,
    Format,
    Level,
    Split,
    Dictionary,
    Word,
    Threads,
    Password,
    Repeat,
    Unicode,
}
use Field::*;

#[derive(Clone, Copy)]
enum Select {
    Index(usize),
    Step(isize),
}

fn order(options: &Options, unicode: bool) -> Vec<Field> {
    let mut fields = vec![Name, Format, Level, Split];
    if options.level != 0 {
        if matches!(options.mode, Mode::Seven(_)) {
            fields.extend([Dictionary, Word]);
        }
        fields.push(Threads);
    }
    fields.extend([Password, Repeat]);
    if unicode {
        fields.push(Unicode);
    }
    fields
}

impl Field {
    fn values(self, options: &Options) -> (&[u32], u32) {
        match self {
            Dictionary => (DICTIONARIES, options.seven.dictionary),
            Word => (WORDS, options.seven.word),
            Threads => {
                let choices = options
                    .resources
                    .as_ref()
                    .map_or(&[0][..], |r| r.thread_values(options.mode));
                let thread = if matches!(options.mode, Mode::Zip(_)) {
                    options.zip_threads
                } else {
                    options.seven.threads
                };
                (choices, thread)
            }
            _ => (&[], 0),
        }
    }

    fn select(self, options: &mut Options, change: Select) {
        let index = |current: usize, count: usize| {
            let requested = match change {
                Select::Index(pos) => pos,
                Select::Step(delta) => current.saturating_add_signed(delta),
            };
            requested.min(count - 1)
        };
        match self {
            Format => {
                let old = usize::from(matches!(options.mode, Mode::Seven(_)));
                let next = index(old, 2);
                if next != old {
                    options.allow_unicode_zip = false;
                }
                options.mode = [Mode::Zip(3), Mode::Seven(5)][next];
            }
            Level => options.level = index(options.level, LEVELS.len()),
            Unicode => options.allow_unicode_zip = !options.allow_unicode_zip,
            Dictionary | Word | Threads => {
                let (values, value) = self.values(options);
                let current = values.iter().position(|v| *v == value).unwrap_or_default();
                let next = values[index(current, values.len())];
                match self {
                    Dictionary => options.seven.dictionary = next,
                    Word => options.seven.word = next,
                    _ if matches!(options.mode, Mode::Zip(_)) => options.zip_threads = next,
                    _ => options.seven.threads = next,
                }
            }
            _ => {}
        }
    }
}

impl Form {
    fn text_field(&self, field: Field) -> Option<&Entity<TextInput>> {
        match field {
            Name => Some(&self.name),
            Split => Some(&self.part),
            Password => Some(&self.password),
            Repeat => Some(&self.repeat),
            _ => None,
        }
    }
    fn unicode(&self, cx: &App) -> bool {
        matches!(self.options.mode, Mode::Zip(_)) && !self.password.read(cx).text().is_ascii()
    }
    fn update_control(&mut self, field: Field, change: Select) {
        self.field = field;
        self.error = None;
        field.select(&mut self.options, change);
    }
    pub(super) fn navigate(
        &mut self,
        event: &KeyDownEvent,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Explorer>,
    ) -> bool {
        let key = event.keystroke.key.as_str();
        if key == "tab" {
            if [Name, Split, Password, Repeat]
                .iter()
                .filter_map(|&slot| self.text_field(slot))
                .any(|f| f.read(cx).composing())
            {
                return false;
            }
            let fields = order(&self.options, self.unicode(cx));
            let current = fields
                .iter()
                .position(|&field| match self.text_field(field) {
                    Some(text) => text.focus_handle(cx).is_focused(window),
                    None => self.field == field && focus.is_focused(window),
                })
                .unwrap_or_default();
            let step = if event.keystroke.modifiers.shift {
                fields.len() - 1
            } else {
                1
            };
            let pos = (current + step) % fields.len();
            self.field = fields[pos];
            let target = self
                .text_field(self.field)
                .map(|text| text.focus_handle(cx));
            window.focus(target.as_ref().unwrap_or(focus), cx);
            // 先頭の見出しを除き、各設定がスクロール領域の一つの子要素。
            self.scroll.scroll_to_item(pos + 1);
        } else {
            if !focus.is_focused(window) || self.text_field(self.field).is_some() {
                return false;
            }
            let change = match key {
                "left" | "up" => Select::Step(-1),
                "right" | "down" => Select::Step(1),
                "pageup" => Select::Step(-8),
                "pagedown" => Select::Step(8),
                "home" => Select::Index(0),
                "end" => Select::Index(usize::MAX),
                "space" if self.field == Unicode && !event.is_held => Select::Step(1),
                _ => return false,
            };
            if self.field != Unicode || key == "space" {
                self.update_control(self.field, change);
            }
        }
        cx.notify();
        true
    }

    pub(super) fn controls(&self, p: Palette, cx: &Context<Explorer>) -> Stateful<Div> {
        let options = &self.options;
        let zip = matches!(options.mode, Mode::Zip(_));
        let encrypted = !self.password.read(cx).text().is_empty();
        let action = |label, active, field: Field, change: Select| {
            button(label, active, p).on_click(cx.listener(move |this, _, window, cx| {
                if let Packing::Setup(form) = &mut this.packing {
                    form.update_control(field, change);
                    window.focus(&this.focus, cx);
                    cx.notify();
                }
            }))
        };
        let row = |label: &'static str, field| {
            div().flex().items_center().gap(px(6.)).flex_none().child(
                div()
                    .w(px(124.))
                    .when(self.field == field, |d| d.text_color(rgb(p.accent)))
                    .child(tr(label)),
            )
        };
        let input = |field: &Entity<TextInput>| {
            div()
                .flex_1()
                .min_w_0()
                .rounded_md()
                .border_1()
                .border_color(rgb(p.line))
                .bg(rgb(p.bar))
                .px(px(7.))
                .py(px(3.))
                .child(field.clone())
        };
        let spinner = |label, field: Field| {
            let (choices, value) = field.values(options);
            let text = match (field, value) {
                (Threads, 0) if !zip && !encrypted => tr("自動 (1)").to_owned(),
                (_, 0) => tr("自動").to_owned(),
                (Dictionary, n) => format!("{n} MiB"),
                (_, n) => n.to_string(),
            };
            row(label, field)
                .id(("archive-setting", field as usize))
                .child(
                    action("−", false, field, Select::Step(-1))
                        .when(value == 0, |d| d.opacity(0.5)),
                )
                .child(div().w(px(128.)).text_center().child(text))
                .child(
                    action("+", false, field, Select::Step(1))
                        .when(choices.last() == Some(&value), |d| d.opacity(0.5)),
                )
        };
        let selection = if let [i] = self.selected.as_slice() {
            self.entries[*i].name.to_string_lossy().into_owned()
        } else {
            fill("{0} 件の項目", self.selected.len())
        };
        let mut content = div()
            .id("archive-options")
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex_none()
                    .child(heading(options.mode.title()))
                    .child(div().text_color(rgb(p.sub)).truncate().child(selection)),
            );
        if options.mode.packing() {
            content = content
                .child(row("名前", Name).child(input(&self.name)).child(if zip {
                    ".zip"
                } else {
                    ".7z"
                }))
                .child(
                    row("形式", Format)
                        .child(action("ZIP", zip, Format, Select::Index(0)))
                        .child(action("7z", !zip, Format, Select::Index(1))),
                )
                .child(row("圧縮レベル", Level).child(
                    div().flex().flex_1().flex_wrap().gap(px(4.)).children(
                        LEVELS.iter().enumerate().map(|(i, &label)| {
                            action(label, options.level == i, Level, Select::Index(i)).px(px(8.))
                        }),
                    ),
                ))
                .child(
                    row("分割サイズ", Split)
                        .child(input(&self.part))
                        .child("MiB"),
                );
            if options.level > 0 {
                if !zip {
                    content = content
                        .child(spinner("辞書", Dictionary))
                        .child(spinner("単語", Word));
                }
                content = content.child(spinner("スレッド", Threads));
            }
        } else {
            content = content.child(
                div().flex().flex_wrap().gap(px(5.)).children(
                    [
                        ("同名フォルダー", Mode::Extract),
                        ("ここに展開", Mode::Here),
                        ("スマート", Mode::Smart),
                        ("展開先を指定", Mode::Choose),
                    ]
                    .into_iter()
                    .map(|(label, mode)| {
                        button(label, mode == options.mode, p).on_click(cx.listener(
                            move |this, _, _, cx| {
                                if let Packing::Setup(form) = &mut this.packing {
                                    form.options.mode = mode;
                                    form.error = None;
                                    cx.notify();
                                }
                            },
                        ))
                    }),
                ),
            );
        }
        content = content.child(row("パスワード", Password).child(input(&self.password)));
        if options.mode.packing() {
            content = content
                .child(row("もう一度入力", Repeat).child(input(&self.repeat)))
                .when(self.unicode(cx), |d| {
                    d.child(
                        action(
                            UNICODE_ZIP,
                            options.allow_unicode_zip,
                            Unicode,
                            Select::Step(1),
                        )
                        .flex_none(),
                    )
                })
                .child(div().flex_none().text_color(rgb(p.sub)).child(tr(if zip {
                    "空欄なら暗号化しません。ZIPではファイル名は表示されます。"
                } else {
                    "空欄なら暗号化しません。7zではファイル名も暗号化します。"
                })))
                .children(options.notes(encrypted).into_iter().map(|(text, warning)| {
                    div()
                        .flex_none()
                        .text_color(rgb(if warning {
                            if p.dark { 0xffbd6b } else { 0x9c4700 }
                        } else {
                            p.sub
                        }))
                        .child(text)
                }));
        }
        content
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dialog(mode: Mode) -> Options {
        let mut options = Options::new(mode, true);
        options.resources = Some(Resources::new());
        options
    }
    #[test]
    fn format_switch_keeps_level_and_independent_thread_choices() {
        let mut options = dialog(Mode::Zip(6));
        assert!(options.clone().into_job().unwrap().mode == Mode::Zip(3));
        Threads.select(&mut options, Select::Step(1));
        Format.select(&mut options, Select::Index(1));
        assert!(options.clone().into_job().unwrap().mode == Mode::Seven(5));
        Dictionary.select(&mut options, Select::Index(3));
        Word.select(&mut options, Select::Index(usize::MAX));
        Level.select(&mut options, Select::Index(4));
        assert_eq!(options.seven.dictionary, 4);
        assert_eq!(options.seven.word, 256);
        assert_eq!(options.seven.threads, 0);
        assert!(options.clone().into_job().unwrap().mode == Mode::Seven(7));
        Format.select(&mut options, Select::Step(-1));
        assert_eq!(options.zip_threads, 1);
        assert!(options.into_job().unwrap().mode == Mode::Zip(7));
    }
    #[test]
    fn keyboard_skips_inapplicable_fields_and_clamps_on_available_threads() {
        let mut options = dialog(Mode::Seven(5));
        assert!(order(&options, false).contains(&Dictionary));
        Threads.select(&mut options, Select::Index(usize::MAX));
        let (values, selected) = Threads.values(&options);
        assert_eq!(values.last(), Some(&selected));
        assert!((1..=256).contains(&selected));
        Level.select(&mut options, Select::Step(-8));
        assert_eq!(
            order(&options, false),
            [Name, Format, Level, Split, Password, Repeat]
        );
        assert_eq!(
            options.clone().into_job().unwrap().compression_threads(),
            None
        );
        Level.select(&mut options, Select::Step(8));
        Format.select(&mut options, Select::Index(0));
        assert!(!order(&options, true).contains(&Word));
        assert_eq!(order(&options, true).last(), Some(&Unicode));
        Threads.select(&mut options, Select::Index(usize::MAX));
        assert!((1..=8).contains(&options.zip_threads));
        assert!(options.into_job().unwrap().mode == Mode::Zip(9));
    }
}
