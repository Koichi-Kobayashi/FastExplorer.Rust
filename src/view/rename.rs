//! インラインの名前変更。選択の向きと、長い名前をどこから見せるかは別に扱う。
use super::*;
use egui::{Event, Key, text::CCursor, text_edit::TextEditState};
use unicode_segmentation::UnicodeSegmentation;
use windows::Win32::Globalization::{
    C1_PUNCT, C3_HALFWIDTH, C3_HIRAGANA, C3_IDEOGRAPH, C3_KATAKANA, CT_CTYPE1, CT_CTYPE3,
    GetStringTypeW,
};

impl Screen {
    // lost_focus() は Enter や IME 操作でも発生する。実際に押した位置を先に判定し、
    // クリック自体は取り除かず、同じ操作で別の行やタブを選択できるようにする。
    pub fn dismiss_inline_edit(
        &mut self,
        ctx: &egui::Context,
        edit: Option<&Edit>,
        input: &mut egui::RawInput,
        frame_pressed: bool,
    ) -> bool {
        let Some(edit) = edit else {
            return false;
        };
        let (field, popup) = match edit.kind {
            EditKind::Rename(_) => (self.rename_field.get(), None),
            EditKind::Address => (self.trail.editor, self.trail.choices),
            _ => return false,
        };
        let current = self.focused_edit == Some(edit.id);
        let field = field.filter(|_| current);
        let ime = self.composing || input.events.iter().any(|e| matches!(e, Event::Ime(_)));
        let outside = frame_pressed
            || (!input.focused && !ime)
            || input.events.iter().any(|event| match event {
                Event::PointerButton {
                    pos, pressed: true, ..
                } => {
                    field.is_none_or(|(_, rect)| !rect.contains(*pos))
                        && !(current && popup.is_some_and(|rect| rect.contains(*pos)))
                }
                // 候補ウィンドウへの一時的なフォーカス移動では取り消さない。
                Event::WindowFocused(false) => !ime,
                _ => false,
            });
        if !outside {
            return false;
        }
        if let Some((id, _)) = field {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        self.composing = false;
        // 同時に届いた編集用のキーや確定文字を、一覧の実行・検索に使い回さない。
        input.events.retain(|e| {
            !matches!(
                e,
                Event::Key { pressed: true, .. }
                    | Event::Ime(_)
                    | Event::Text(_)
                    | Event::Paste(_)
                    | Event::Cut
                    | Event::Copy
            )
        });
        true
    }
}

pub(super) fn prepare(ui: &Ui, id: Id, galley: &egui::Galley, focus: bool, width: f32) -> bool {
    let start = id.with("show-name-start");
    if focus {
        ui.data_mut(|d| d.insert_temp(start, galley.size().x > width));
    }
    if ui.is_enabled() && ui.memory(|m| m.has_focus(id)) {
        let (interacting, word_move) = ui.input(|i| {
            let interacting = i.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Key { pressed: true, .. }
                        | Event::PointerButton { pressed: true, .. }
                        | Event::Ime(_)
                        | Event::Text(_)
                        | Event::Cut
                        | Event::Paste(_)
                )
            });
            (interacting, i.events.iter().any(is_word_move))
        });
        if interacting {
            ui.data_mut(|d| d.remove::<bool>(start));
        }
        if word_move {
            move_by_word(ui, id, galley);
        }
    }
    // 初期選択中だけ外側の枠でクリップする。操作後は TextEdit がキャレットを追う。
    ui.data(|d| d.get_temp::<bool>(start).unwrap_or(false))
}

fn is_word_move(event: &Event) -> bool {
    matches!(event, Event::Key {
        key: Key::ArrowLeft | Key::ArrowRight, pressed: true, modifiers, ..
    } if modifiers.ctrl && !modifiers.alt)
}

fn move_by_word(ui: &Ui, id: Id, galley: &egui::Galley) {
    let Some(mut state) = TextEditState::load(ui.ctx(), id) else {
        return;
    };
    let Some(mut range) = state.cursor.range(galley) else {
        return;
    };
    let os = ui.ctx().os();
    // 同じフレーム内の移動は入力順に処理する。IMEや文字の編集と混在する場合は
    // TextEdit に一括して任せ、編集中のテキストに古い位置を適用しない。
    let moved = ui.input_mut(|input| {
        if input.events.iter().any(|e| matches!(e, Event::Ime(_))) {
            return false;
        }
        let Some(last) = input.events.iter().rposition(is_word_move) else {
            return false;
        };
        for event in &input.events[..=last] {
            match event {
                Event::Key { key, modifiers, .. } if is_word_move(event) => {
                    let index = word_edge(
                        galley.text(),
                        range.primary.index.0,
                        *key == Key::ArrowRight,
                    );
                    range.primary = CCursor::new(index);
                    range.h_pos = None;
                    if !modifiers.shift {
                        range.secondary = range.primary;
                    }
                }
                // Ctrl・Shift と矢印の押下が同じフレームに届いても、選択を二重に動かさない。
                Event::Key { pressed: false, .. }
                | Event::ModifiersChanged(_)
                | Event::PointerMoved(_)
                | Event::MouseMoved(_) => {}
                Event::Key { .. } if range.on_event(os, event, galley, id) => {}
                _ => return false,
            }
        }
        let mut position = 0;
        input.events.retain(|e| {
            let consumed = position <= last && matches!(e, Event::Key { pressed: true, .. });
            position += 1;
            !consumed
        });
        true
    });
    if moved {
        state.cursor.set_char_range(Some(range));
        state.store(ui.ctx(), id);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Class {
    Space,
    Punctuation,
    Ideograph,
    Hiragana,
    Katakana { half_width: bool },
    Text,
}

// WPF の TextBox は拡張子のドットを区切りとして扱う。漢字は1字ずつ、
// ひらがな・カタカナは同種の連続を単位にする。空白は直前の単語に含める。
fn word_edge(name: &str, cursor: usize, right: bool) -> usize {
    let wide: Vec<u16> = name.encode_utf16().collect();
    let mut types = vec![0u16; wide.len()];
    let mut scripts = vec![0u16; wide.len()];
    // GetStringTypeW は入力のUTF-16コード単位ごとに1要素を書き込む。
    // 両方の出力領域は入力と同じ長さで、呼び出し中に移動しない。
    if wide.is_empty()
        || unsafe {
            GetStringTypeW(CT_CTYPE1, &wide, types.as_mut_ptr()).is_err()
                || GetStringTypeW(CT_CTYPE3, &wide, scripts.as_mut_ptr()).is_err()
        }
    {
        return cursor;
    }
    let mut previous = Class::Space;
    let mut left = 0;
    let mut utf16 = 0;
    let mut index = 0;
    let mut symbols = name.graphemes(true).peekable();
    while let Some(symbol) = symbols.next() {
        let script = u32::from(scripts[utf16]);
        let class = if symbol.trim().is_empty() {
            Class::Space
        } else if script & C3_KATAKANA != 0 {
            // 長音符「ー」は両方のフラグが立つ。WPF と同じくカタカナ側につなぐ。
            Class::Katakana {
                half_width: script & C3_HALFWIDTH != 0,
            }
        } else if script & C3_HIRAGANA != 0 {
            Class::Hiragana
        } else if script & C3_IDEOGRAPH != 0 {
            Class::Ideograph
        } else if matches!(symbol, "'" | "’" | "\u{ad}")
            && previous == Class::Text
            && symbols
                .peek()
                .and_then(|s| s.chars().next())
                .is_some_and(char::is_alphanumeric)
        {
            Class::Text
        } else if u32::from(types[utf16]) & C1_PUNCT != 0 {
            Class::Punctuation
        } else {
            Class::Text
        };
        if class != Class::Space && (class != previous || class == Class::Ideograph) {
            if right && index > cursor {
                return index;
            }
            if !right && index >= cursor {
                return left;
            }
            left = index;
        }
        previous = class;
        // Windows の添字と egui の文字位置を別々に進め、絵文字の途中で止めない。
        utf16 += symbol.encode_utf16().count();
        index += symbol.chars().count();
    }
    if right { index } else { left }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Modifiers, text::CCursorRange};

    #[test]
    fn address_dismissal_keeps_suggestions_go_button_and_ime_active() {
        let mut screen = Screen::default();
        let ctx = egui::Context::default();
        let edit = Edit {
            id: 10,
            kind: EditKind::Address,
            text: "資料".into(),
        };
        screen.focused_edit = Some(edit.id);
        screen.trail.editor = Some((Id::NULL, rect(0., 0., 300., 32.)));
        screen.trail.choices = Some(rect(0., 36., 160., 95.));
        let mut input = egui::RawInput::default();
        for (x, y, cancel) in [
            (40., 12., false),
            (290., 12., false),
            (40., 60., false),
            (190., 60., true),
        ] {
            input.events = vec![Event::PointerButton {
                pos: pos2(x, y),
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }];
            assert_eq!(
                screen.dismiss_inline_edit(&ctx, Some(&edit), &mut input, false),
                cancel
            );
            assert_eq!(input.events.len(), 1);
        }
        input.events = vec![Event::WindowFocused(false)];
        screen.composing = true;
        assert!(!screen.dismiss_inline_edit(&ctx, Some(&edit), &mut input, false));
        screen.composing = false;
        assert!(screen.dismiss_inline_edit(&ctx, Some(&edit), &mut input, false));
    }

    fn key(key: Key, ctrl: bool, shift: bool) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers {
                ctrl,
                command: ctrl,
                shift,
                ..Default::default()
            },
        }
    }

    fn frame(
        ctx: &egui::Context,
        name: &str,
        folder: bool,
        focus: bool,
        events: Vec<Event>,
    ) -> (usize, usize) {
        let edit = Edit {
            id: 1,
            kind: EditKind::Rename(name.into()),
            text: name.into(),
        };
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            editor(
                ui,
                rect(24., 20., 360., 24.),
                &edit,
                focus,
                rename_length(name, folder),
                13.,
                &mut Vec::new(),
            );
        })
        .textures_delta
        .clear();
        let id = ctx.memory(|m| m.focused().unwrap());
        let range = TextEditState::load(ctx, id)
            .unwrap()
            .cursor
            .char_range()
            .unwrap();
        (range.secondary.index.0, range.primary.index.0)
    }

    #[test]
    fn selection_matches_wpf_from_f2_and_both_selection_directions() {
        use Key::*;
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        // .NET 10 の TextBox.Select と EditingCommands で確認した単語移動先。
        // 各組は F2 直後、1→3、3→1 の選択から Ctrl+Shift+左右を押したときの文字位置。
        for (name, folder, end, words) in [
            ("Sample.txt", false, 6, [(0, 7), (0, 6), (0, 6)]),
            ("Sample.tar.gz", false, 10, [(7, 11), (0, 6), (0, 6)]),
            ("README", false, 6, [(0, 6), (0, 6), (0, 6)]),
            (".env", false, 4, [(1, 4), (1, 4), (0, 4)]),
            (".env.local", false, 4, [(1, 5), (1, 4), (0, 4)]),
            ("日本語の資料.txt", false, 6, [(5, 7), (2, 4), (0, 2)]),
            ("資料😀.txt", false, 3, [(2, 4), (2, 4), (0, 2)]),
            ("📝テスト😀.txt", false, 5, [(4, 6), (1, 4), (0, 4)]),
            ("Sample.Folder", true, 13, [(7, 13), (0, 6), (0, 6)]),
        ] {
            let len = name.chars().count();
            assert_eq!(frame(&ctx, name, folder, true, vec![]), (0, end));
            let id = ctx.memory(|m| m.focused().unwrap());
            for ((a, c), (left, right)) in [(0, end), (1, 3), (3, 1)].into_iter().zip(words) {
                for (k, ctrl, shift, expected) in [
                    (End, false, true, (a, len)),
                    (Home, false, true, (a, 0)),
                    (ArrowLeft, false, true, (a, c - 1)),
                    (ArrowRight, false, true, (a, (c + 1).min(len))),
                    (ArrowLeft, true, true, (a, left)),
                    (ArrowRight, true, true, (a, right)),
                    (A, true, false, (0, len)),
                    (Home, false, false, (0, 0)),
                    (End, false, false, (len, len)),
                    (ArrowLeft, false, false, (a.min(c), a.min(c))),
                    (ArrowRight, false, false, (a.max(c), a.max(c))),
                ] {
                    let mut state = TextEditState::load(&ctx, id).unwrap();
                    state
                        .cursor
                        .set_char_range(Some(CCursorRange::two(CCursor::new(a), CCursor::new(c))));
                    state.store(&ctx, id);
                    assert_eq!(
                        frame(&ctx, name, folder, false, vec![key(k, ctrl, shift)]),
                        expected,
                        "{name} {a}→{c} {k:?} ctrl={ctrl} shift={shift}"
                    );
                }
            }
        }
    }

    #[test]
    fn extend_shrink_and_cross_anchor_across_frames() {
        use Key::*;
        let ctx = egui::Context::default();
        let run = |focus, events| frame(&ctx, "Sample.txt", false, focus, events);
        assert_eq!(run(true, vec![]), (0, 6));
        assert_eq!(run(false, vec![]), (0, 6));
        assert_eq!(run(false, vec![key(End, false, true)]), (0, 10));
        assert_eq!(run(false, vec![key(ArrowLeft, true, true)]), (0, 7));
        assert_eq!(run(false, vec![key(ArrowLeft, false, false)]), (0, 0));
        assert_eq!(
            run(
                false,
                vec![key(ArrowRight, true, false), key(Home, false, true)]
            ),
            (6, 0)
        );
        assert_eq!(run(false, vec![key(End, false, true)]), (6, 10));
    }

    #[test]
    fn modifier_change_and_word_selection_can_arrive_in_one_frame() {
        let ctx = egui::Context::default();
        frame(&ctx, "Sample.txt", false, true, vec![]);
        let keys = vec![
            Event::ModifiersChanged(Modifiers {
                ctrl: true,
                command: true,
                shift: true,
                ..Default::default()
            }),
            key(Key::ArrowRight, true, true),
        ];
        assert_eq!(frame(&ctx, "Sample.txt", false, false, keys), (0, 7));
    }

    #[test]
    fn word_navigation_respects_spaces_punctuation_kana_and_graphemes() {
        for (name, expected) in [
            ("test  abc.txt", &[0, 6, 9, 10, 13][..]),
            ("a_b-c.txt", &[0, 1, 2, 3, 4, 5, 6, 9]),
            ("Don't.txt", &[0, 5, 6, 9]),
            ("メモです.txt", &[0, 2, 4, 5, 8]),
            ("サーバー.txt", &[0, 4, 5, 8]),
            ("あーアa.txt", &[0, 1, 3, 4, 5, 8]),
            ("cafe\u{301}.txt", &[0, 5, 6, 9]),
            ("👨‍👦.txt", &[0, 3, 4, 7]),
        ] {
            for pair in expected.windows(2) {
                assert_eq!(word_edge(name, pair[0], true), pair[1], "{name}");
                assert_eq!(word_edge(name, pair[1], false), pair[0], "{name}");
            }
        }
    }

    #[test]
    fn drag_from_right_to_left_then_extend_from_the_drag_start() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let run = |events| frame(&ctx, "Sample.txt", false, false, events);
        frame(&ctx, "Sample.txt", false, true, vec![]);
        let galley = ctx.fonts_mut(|fonts| {
            fonts.layout_no_wrap("Sample.txt".into(), FontId::proportional(13.), Color::BLACK)
        });
        let at = |index: usize| {
            pos2(
                24. + galley.pos_from_cursor(CCursor::new(index)).left(),
                32.,
            )
        };
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        run(vec![Event::PointerMoved(at(5)), button(at(5), true)]);
        run(vec![Event::PointerMoved(at(2))]);
        assert_eq!(run(vec![button(at(2), false)]), (5, 2));
        assert_eq!(run(vec![key(Key::End, false, true)]), (5, 10));
    }
}
