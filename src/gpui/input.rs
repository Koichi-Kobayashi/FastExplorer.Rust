//! パス、絞り込み、名前変更、圧縮設定で共用する 1 行入力。GPUI 経由で IME と接続する。
use gpui::{
    App, Bounds, ClipboardItem, CursorStyle, ElementInputHandler, EntityInputHandler, EventEmitter,
    FocusHandle, Focusable, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point,
    ShapedLine, TextAlign, UTF16Selection, Window, canvas, div, fill, point, prelude::*, px, rgba,
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;
use zeroize::Zeroize;

#[path = "../view/rename/words.rs"]
mod words;

pub enum InputEvent {
    Submit,
    Cancel,
    Changed,
}

#[derive(Clone, Copy, PartialEq, gpui::Action)]
#[action(namespace = explorer_input, no_json)]
enum Edit {
    Submit,
    Cancel,
    SelectAll,
    Cut,
    Copy,
    Paste,
    Backspace,
    Delete,
    Move(Motion, bool),
}

#[derive(Clone, Copy, PartialEq)]
enum Motion {
    Left,
    Right,
    WordLeft,
    WordRight,
    Home,
    End,
}

impl Motion {
    fn destination(self, text: &str, anchor: usize, caret: usize, extend: bool) -> usize {
        match self {
            Self::Left if !extend && caret != anchor => caret.min(anchor),
            Self::Right if !extend && caret != anchor => caret.max(anchor),
            Self::Left => text[..caret]
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i),
            Self::Right => caret + text[caret..].graphemes(true).next().map_or(0, str::len),
            Self::WordLeft | Self::WordRight => {
                // GPUI のカーソルは UTF-8 のバイト位置。共通の単語移動は文字位置で受け渡す。
                let cursor = text[..caret].chars().count();
                let next = words::word_edge(text, cursor, self == Self::WordRight);
                text.char_indices().nth(next).map_or(text.len(), |(i, _)| i)
            }
            Self::Home => 0,
            Self::End => text.len(),
        }
    }
}

pub fn bind(cx: &mut App) {
    use Edit::*;
    use Motion::*;
    cx.bind_keys(
        [
            ("enter", Submit),
            ("escape", Cancel),
            ("ctrl-a", SelectAll),
            ("ctrl-x", Cut),
            ("ctrl-c", Copy),
            ("ctrl-v", Paste),
            ("backspace", Backspace),
            ("delete", Delete),
            ("left", Move(Left, false)),
            ("shift-left", Move(Left, true)),
            ("right", Move(Right, false)),
            ("shift-right", Move(Right, true)),
            ("ctrl-left", Move(WordLeft, false)),
            ("ctrl-shift-left", Move(WordLeft, true)),
            ("ctrl-right", Move(WordRight, false)),
            ("ctrl-shift-right", Move(WordRight, true)),
            ("home", Move(Home, false)),
            ("shift-home", Move(Home, true)),
            ("end", Move(End, false)),
            ("shift-end", Move(End, true)),
        ]
        .map(|(key, action)| KeyBinding::new(key, action, Some("ExplorerInput"))),
    );
}

pub struct TextInput {
    focus: FocusHandle,
    text: String,
    password: bool,
    label: &'static str,
    placeholder: &'static str,
    // 選択方向を保つために、始点と現在のカーソルを別々に記録する。
    anchor: usize,
    caret: usize,
    show_name_start: bool,
    composing: Option<Range<usize>>,
    dragging: bool,
    layout: Option<(ShapedLine, Pixels)>,
    scroll: Pixels,
}

impl Drop for TextInput {
    fn drop(&mut self) {
        if self.password {
            self.text.zeroize();
        }
    }
}

impl EventEmitter<InputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

// Windows の UTF-16 単位から Rust のバイト位置に変換する。絵文字の途中は末尾へ丸める。
fn bytes(text: &str, range: Range<usize>) -> Range<usize> {
    let offset = |units| {
        let mut count = 0;
        for (i, ch) in text.char_indices() {
            if count >= units {
                return i;
            }
            count += ch.len_utf16();
        }
        text.len()
    };
    offset(range.start)..offset(range.end.max(range.start))
}

const MASK: &str = "●";

// UTF-16 の長さを維持するので、Windows の選択範囲を伏字のまま往復できる。
fn masked(text: &str) -> String {
    MASK.repeat(text.encode_utf16().count())
}

impl TextInput {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            text: String::new(),
            password: false,
            label: "パスを入力",
            placeholder: "",
            anchor: 0,
            caret: 0,
            show_name_start: false,
            composing: None,
            dragging: false,
            layout: None,
            scroll: px(0.),
        }
    }
    pub fn with_placeholder(placeholder: &'static str, cx: &mut Context<Self>) -> Self {
        let mut input = Self::named(placeholder, cx);
        input.placeholder = placeholder;
        input
    }
    pub fn named(label: &'static str, cx: &mut Context<Self>) -> Self {
        let mut input = Self::new(cx);
        input.label = label;
        input
    }
    pub fn password(cx: &mut Context<Self>) -> Self {
        let mut input = Self::new(cx);
        input.password = true;
        input.label = "パスワード";
        input
    }
    // IME に渡す UTF-16 単位数を保ったまま、描画とキャッシュには伏字だけを渡す。
    fn display_index(&self, index: usize) -> usize {
        if self.password {
            self.text[..index].encode_utf16().count() * MASK.len()
        } else {
            index
        }
    }
    fn display_text(&self, range: Range<usize>) -> String {
        if self.password {
            masked(&self.text[range])
        } else {
            self.text[range].to_owned()
        }
    }
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn composing(&self) -> bool {
        self.composing.is_some()
    }

    // タブを切り替えた際の設定値はユーザー入力として通知しない。
    pub fn set_text(&mut self, mut value: String, cx: &mut Context<Self>) {
        value.retain(|ch| !ch.is_control());
        if self.password {
            self.text.zeroize();
        }
        self.text = value;
        self.composing = None;
        self.show_name_start = false;
        self.dragging = false;
        self.anchor = self.text.len();
        self.caret = self.anchor;
        self.layout = None;
        self.scroll = px(0.);
        cx.notify();
    }
    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        self.show_name_start = false;
        self.anchor = 0;
        self.caret = self.text.len();
        cx.notify();
    }
    /// F2 で拡張子を残して名前だけを選択する。フォルダーの「.」は名前の一部。
    pub fn select_name(&mut self, directory: bool, cx: &mut Context<Self>) {
        self.anchor = 0;
        self.caret = name_end(&self.text, directory);
        self.show_name_start = true;
        self.scroll = px(0.);
        cx.notify();
    }
    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    fn utf16(&self, range: Range<usize>) -> Range<usize> {
        let start = self.text[..range.start].encode_utf16().count();
        start..start + self.text[range].encode_utf16().count()
    }
    fn move_to(&mut self, offset: usize, extend: bool, window: &Window, cx: &mut Context<Self>) {
        self.show_name_start = false;
        self.caret = offset;
        if !extend {
            self.anchor = offset;
        }
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }
    fn index(&self, x: Pixels) -> Option<usize> {
        if self.text.is_empty() {
            return Some(0);
        }
        let (line, left) = self.layout.as_ref()?;
        let index = line.closest_index_for_x(x - *left);
        if self.password {
            let units = index / MASK.len();
            Some(bytes(&self.text, units..units).start)
        } else {
            Some(index)
        }
    }

    fn edit(&mut self, action: &Edit, window: &mut Window, cx: &mut Context<Self>) {
        // 変換の確定や取り消しでフォルダーを開いたり、入力欄を閉じたりしない。
        if self.composing.is_some() {
            return;
        }
        let selected = self.selection();
        use Edit::*;
        match *action {
            Submit => cx.emit(InputEvent::Submit),
            Cancel => cx.emit(InputEvent::Cancel),
            SelectAll => {
                self.select_all(cx);
                window.notify_text_selection_changed(&self.focus);
            }
            Copy | Cut if !self.password && !selected.is_empty() => {
                cx.write_to_clipboard(ClipboardItem::new_string(self.text[selected].to_owned()));
                if *action == Cut {
                    self.replace_text_in_range(None, "", window, cx);
                }
            }
            Copy | Cut => {}
            Paste => {
                if let Some(item) = cx.read_from_clipboard() {
                    self.paste(item, window, cx);
                }
            }
            Backspace | Delete => {
                if selected.is_empty() {
                    let motion = if *action == Backspace {
                        Motion::Left
                    } else {
                        Motion::Right
                    };
                    self.anchor = motion.destination(&self.text, self.anchor, self.caret, true);
                    if self.anchor == self.caret {
                        return;
                    }
                }
                self.replace_text_in_range(None, "", window, cx);
            }
            Move(motion, extend) => {
                let at = motion.destination(&self.text, self.anchor, self.caret, extend);
                self.move_to(at, extend, window, cx);
            }
        }
    }

    fn replace(&mut self, range: Option<Range<usize>>, value: &str) -> Range<usize> {
        self.show_name_start = false;
        let target = range
            .map(|r| bytes(&self.text, r))
            .or(self.composing.take())
            .unwrap_or_else(|| self.selection());
        let start = target.start;
        if self.password {
            // 再確保した時にも、古い領域に入力済みパスワードが残らないようにする。
            let mut next = String::with_capacity(self.text.len() + value.len());
            next.push_str(&self.text[..start]);
            next.extend(value.chars().filter(|c| !c.is_control()));
            let end = next.len();
            next.push_str(&self.text[target.end..]);
            self.text.zeroize();
            self.text = next;
            self.layout = None;
            return start..end;
        }
        let value = value.replace(char::is_control, "");
        self.text.replace_range(target, &value);
        self.layout = None;
        start..start + value.len()
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = bytes(&self.text, range);
        *actual = Some(self.utf16(range.clone()));
        Some(self.display_text(range))
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.utf16(self.selection()),
            reversed: self.caret < self.anchor,
        })
    }
    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = bytes(&self.text, range);
        self.anchor = range.start;
        self.move_to(range.end, true, window, cx);
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text.encode_utf16().count())
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.composing.clone().map(|range| self.utf16(range))
    }
    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.composing.take().is_some() {
            window.notify_text_input_changed(&self.focus);
            cx.emit(InputEvent::Changed);
            cx.notify();
        }
    }
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.caret = self.replace(range, value).end;
        self.anchor = self.caret;
        window.notify_text_input_changed(&self.focus);
        cx.emit(InputEvent::Changed);
        cx.notify();
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        value: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let inserted = self.replace(range, value);
        let local = selected
            .map(|r| bytes(&self.text[inserted.clone()], r))
            .unwrap_or(inserted.len()..inserted.len());
        self.anchor = inserted.start + local.start;
        self.caret = inserted.start + local.end;
        self.composing = (!inserted.is_empty()).then_some(inserted);
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (line, left) = self.layout.as_ref()?;
        let range = bytes(&self.text, range);
        let x = |i| {
            (*left + line.x_for_index(self.display_index(i))).clamp(bounds.left(), bounds.right())
        };
        Some(Bounds::from_corners(
            point(x(range.start), bounds.top()),
            point(x(range.end), bounds.bottom()),
        ))
    }
    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.text[..self.index(position.x)?].encode_utf16().count())
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = cx.entity();
        div()
            .id("text-input")
            .role(if self.password {
                gpui::Role::PasswordInput
            } else {
                gpui::Role::TextInput
            })
            .aria_label(crate::language::tr(self.label))
            // パスワードは長さも公開しない。支援機能が無効なときは全文を複製しない。
            .when(!self.password && window.is_a11y_active(), |d| {
                d.aria_value(self.text.clone())
            })
            .w_full()
            .min_w_0()
            .h(px(22.))
            .overflow_hidden()
            .track_focus(&self.focus)
            .key_context("ExplorerInput")
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::edit))
            .on_key_down(cx.listener(|this, _: &gpui::KeyDownEvent, _, cx| {
                // 変換中の Ctrl+L、Ctrl+F 等が親へ届いて別の欄にフォーカスを移さないようにする。
                // IME 自身の文字入力は EntityInputHandler が引き続き受け取る。
                if this.composing() {
                    cx.stop_propagation();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, w, cx| {
                    this.focus.focus(w, cx);
                    this.dragging = ev.click_count == 1;
                    if !this.dragging {
                        this.select_all(cx);
                        w.notify_text_selection_changed(&this.focus);
                    } else if let Some(i) = this.index(ev.position.x) {
                        this.move_to(i, ev.modifiers.shift, w, cx);
                    }
                    cx.stop_propagation();
                }),
            )
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, w, cx| {
                if this.dragging
                    && let Some(i) = this.index(ev.position.x)
                    && i != this.caret
                {
                    this.move_to(i, true, w, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.dragging = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.dragging = false),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), w, cx| {
                        let input = field.read(cx);
                        w.handle_input(
                            &input.focus,
                            ElementInputHandler::new(bounds, field.clone()),
                            cx,
                        );
                        let style = w.text_style();
                        let hint = input.text.is_empty();
                        let display: gpui::SharedString = if hint {
                            // ヒントだけを表示時の言語に合わせ、入力した文字列やパスは翻訳しない。
                            crate::language::tr(input.placeholder).into()
                        } else {
                            input.display_text(0..input.text.len()).into()
                        };
                        let mut run = style.to_run(display.len());
                        if hint {
                            run.color = run.color.opacity(0.6);
                        }
                        let width = (bounds.size.width - px(2.)).max(px(0.));
                        // 分割時など、幅に収まらないヒントだけを省略する。
                        // 入力文字列には省略を適用せず、選択・IME と横スクロールの位置を保つ。
                        let line = if hint && !display.is_empty() {
                            let runs = [run];
                            let mut wrapper = cx.text_system().line_wrapper(style.font(), px(13.));
                            let (label, runs) = wrapper.truncate_line(
                                display,
                                width,
                                "…",
                                &runs,
                                gpui::TruncateFrom::End,
                            );
                            w.text_system().shape_line(label, px(13.), &runs, None)
                        } else {
                            w.text_system().shape_line(display, px(13.), &[run], None)
                        };
                        // 長い名前は F2 直後だけ先頭を見せ、選択の向きは変えない。
                        let caret = if input.show_name_start {
                            px(0.)
                        } else {
                            line.x_for_index(input.display_index(input.caret))
                        };
                        let scroll = input
                            .scroll
                            .min(caret)
                            .max(caret - width)
                            .min((line.width() - width).max(px(0.)));
                        let left = bounds.left() - scroll;
                        let x = |i| left + line.x_for_index(input.display_index(i));
                        if input.focus.is_focused(w) {
                            let range = input.selection();
                            let start = x(range.start);
                            let end = x(range.end).max(start + px(1.));
                            let color = if range.is_empty() {
                                style.color
                            } else {
                                rgba(0x288cf25a).into()
                            };
                            w.paint_quad(fill(
                                Bounds::from_corners(
                                    point(start, bounds.top() + px(2.)),
                                    point(end, bounds.bottom() - px(2.)),
                                ),
                                color,
                            ));
                            if let Some(mark) = &input.composing {
                                w.paint_quad(fill(
                                    Bounds::from_corners(
                                        point(x(mark.start), bounds.bottom() - px(2.)),
                                        point(x(mark.end), bounds.bottom() - px(1.)),
                                    ),
                                    style.color,
                                ));
                            }
                        }
                        let _ = line.paint(
                            point(left, bounds.top()),
                            bounds.size.height,
                            TextAlign::Left,
                            None,
                            w,
                            cx,
                        );
                        field.update(cx, |input, _| {
                            input.layout = Some((line, left));
                            input.scroll = scroll;
                        });
                    },
                )
                .size_full(),
            )
    }
}

fn name_end(name: &str, directory: bool) -> usize {
    if directory {
        return name.len();
    }
    std::path::Path::new(name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map_or(name.len(), str::len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_mask_matches_windows_offsets_even_with_emoji() {
        let text = "密かに😀";
        let display = masked(text);
        assert_eq!(display, "●●●●●");
        assert_eq!(display.encode_utf16().count(), text.encode_utf16().count());
        let units = display.len() / MASK.len();
        assert_eq!(bytes(text, units..units).start, text.len());
    }

    #[test]
    fn rename_keeps_the_initial_anchor_and_uses_windows_word_boundaries() {
        for (name, folder, stem, prev, next) in [
            ("Sample.txt", false, "Sample", "", "Sample."),
            (
                "Sample.tar.gz",
                false,
                "Sample.tar",
                "Sample.",
                "Sample.tar.",
            ),
            ("README", false, "README", "", "README"),
            (".env", false, ".env", ".", ".env"),
            (
                "日本語の資料.txt",
                false,
                "日本語の資料",
                "日本語の資",
                "日本語の資料.",
            ),
            ("資料😀.txt", false, "資料😀", "資料", "資料😀."),
            (
                "Sample.Folder",
                true,
                "Sample.Folder",
                "Sample.",
                "Sample.Folder",
            ),
        ] {
            let caret = name_end(name, folder);
            assert_eq!(&name[..caret], stem);
            for (motion, expected) in [
                (Motion::Home, ""),
                (Motion::End, name),
                (Motion::WordLeft, prev),
                (Motion::WordRight, next),
            ] {
                let moved = motion.destination(name, 0, caret, true);
                assert_eq!(&name[..moved], expected);
            }
        }
        let name = "資料😀.txt";
        let anchor = "資料😀".len();
        let caret = "資".len();
        assert_eq!(
            Motion::Right.destination(name, anchor, caret, false),
            anchor
        );
        assert_eq!(
            Motion::Right.destination(name, anchor, caret, true),
            "資料".len()
        );
        assert_eq!(
            Motion::Left.destination(name, 0, anchor, true),
            "資料".len()
        );
    }

    #[test]
    fn rename_selects_a_complete_stem_at_a_utf8_boundary() {
        let name = "写真🌸.2026.jpg";
        assert_eq!(&name[..name_end(name, false)], "写真🌸.2026");
        assert_eq!(name_end(name, true), name.len());
        assert_eq!(name_end(".gitignore", false), ".gitignore".len());
    }

    #[test]
    #[ignore = "GPUIの専用検証窓で入力イベントを送る"]
    fn composing_rename_keeps_focus_selection_and_original_file() {
        use crate::gui::window_test::{desktop, folder, key};
        use std::time::Duration;
        desktop(async |cx| {
            let temp = tempfile::tempdir().unwrap();
            let source = temp.path().join("資料😀.txt");
            std::fs::write(&source, b"original").unwrap();
            let win = folder(temp.path().to_owned(), cx).await;
            win.update(cx, |root, w, cx| {
                root.pages[0].tab.select(0, false, false);
                root.focus_list(w, cx);
            })
            .unwrap();
            key(win, "f2", false, cx);
            cx.background_executor()
                .timer(Duration::from_millis(150))
                .await;
            let field = win
                .read_with(cx, |root, _| root.rename_input(0).unwrap())
                .unwrap();
            assert_eq!(field.read_with(cx, |v, _| v.utf16(v.selection())), 0..4);
            key(win, "shift-end", false, cx);
            assert_eq!(field.read_with(cx, |v, _| v.utf16(v.selection())), 0..8);
            win.update(cx, |_, w, cx| {
                field.update(cx, |v, cx| {
                    v.select_name(false, cx);
                    v.replace_and_mark_text_in_range(None, "変更😀", Some(2..4), w, cx);
                    assert_eq!(&v.text[v.selection()], "😀");
                });
            })
            .unwrap();
            for chord in ["enter", "escape", "ctrl-w", "ctrl-l", "ctrl-f", "backspace"] {
                key(win, chord, false, cx);
                win.update(cx, |root, w, cx| {
                    assert_eq!(root.pages.len(), 1);
                    assert!(root.rename_input(0).is_some(), "{chord}");
                    let input = field.read(cx);
                    assert!(input.focus.is_focused(w), "{chord}");
                    assert_eq!(input.text(), "変更😀.txt");
                    assert!(input.composing());
                })
                .unwrap();
            }
            win.update(cx, |_, w, cx| {
                field.update(cx, |v, cx| v.unmark_text(w, cx))
            })
            .unwrap();
            key(win, "escape", false, cx);
            win.update(cx, |root, w, _| {
                assert!(root.rename_input(0).is_none());
                w.remove_window();
            })
            .unwrap();
            assert_eq!(std::fs::read(source).unwrap(), b"original");
        });
    }

    #[test]
    fn ime_ranges_never_split_surrogate_pairs() {
        let path = r"C:\日本😀語";
        assert_eq!(&path[bytes(path, 3..5)], "日本");
        assert_eq!(&path[bytes(path, 5..7)], "😀");
        assert_eq!(&path[bytes(path, 6..usize::MAX)], "語");
        assert!(bytes(path, usize::MAX..usize::MAX).is_empty());
    }
}
