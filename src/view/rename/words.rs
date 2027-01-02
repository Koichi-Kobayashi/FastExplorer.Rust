//! WPF と同じ単語移動。入出力は文字数で、UTF-16 や UTF-8 の位置は呼び出し側で変換する。
use unicode_segmentation::UnicodeSegmentation;
use windows::Win32::Globalization::{
    C1_PUNCT, C3_HALFWIDTH, C3_HIRAGANA, C3_IDEOGRAPH, C3_KATAKANA, CT_CTYPE1, CT_CTYPE3,
    GetStringTypeW,
};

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
pub(super) fn word_edge(name: &str, cursor: usize, right: bool) -> usize {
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
        // Windows の添字と文字位置を別々に進め、絵文字の途中で止めない。
        utf16 += symbol.encode_utf16().count();
        index += symbol.chars().count();
    }
    if right { index } else { left }
}
