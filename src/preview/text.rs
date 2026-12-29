//! WPF版のFile.ReadLinesと同じく、BOMを見て先頭1,000行まで読み込む。
//! 表示は文字境界で区切り、巨大な1行全体をeguiにレイアウトさせない。
use super::{Content, Task, egui};
use crate::{language::tr, view::ScrollArea};
use std::io::{self, Read};
use unicode_segmentation::UnicodeSegmentation;

pub(super) const MAX_BYTES: usize = 10 * 1024 * 1024;
const MAX_LINES: usize = 1_000;
const BLOCK: usize = 16 * 1024;
const PAGE: usize = 128 * 1024;

pub struct Document {
    body: String,
    // 隣り合う2つの位置が1ページの範囲。ページごとに本文を複製しない。
    offsets: Vec<usize>,
}

impl Document {
    fn new(body: String) -> Self {
        let mut offsets = vec![0];
        let mut start = 0;
        while start + PAGE < body.len() {
            let end = body.floor_char_boundary(start + PAGE);
            // できれば行末、改行がなければ絵文字や結合文字の途中を避ける。
            let part = &body[start..end];
            let cut = part
                .rfind('\n')
                .filter(|i| *i >= PAGE / 2)
                .map(|i| i + 1)
                .or_else(|| {
                    part.grapheme_indices(true)
                        .next_back()
                        .map(|(i, _)| i)
                        .filter(|i| *i > 0)
                })
                .unwrap_or(part.len());
            start += cut;
            offsets.push(start);
        }
        offsets.push(body.len());
        Self { body, offsets }
    }

    fn page(&self, index: usize) -> &str {
        &self.body[self.offsets[index]..self.offsets[index + 1]]
    }

    pub fn show(&self, ui: &mut egui::Ui, color: egui::Color32, generation: u64, page: &mut usize) {
        let count = self.offsets.len() - 1;
        *page = (*page).min(count - 1);
        if count > 1 {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(*page > 0, egui::Button::new("‹"))
                    .on_hover_text(tr("戻る"))
                    .clicked()
                {
                    *page -= 1;
                }
                ui.label(format!("{} / {count}", *page + 1));
                if ui
                    .add_enabled(*page + 1 < count, egui::Button::new("›"))
                    .on_hover_text(tr("進む"))
                    .clicked()
                {
                    *page += 1;
                }
            });
        }
        ScrollArea::vertical()
            .id_salt(("text", generation, *page))
            .show(ui, |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(self.page(*page))
                            .color(color)
                            .size(14.0),
                    )
                    .wrap()
                    .selectable(false),
                );
            });
    }
}

#[derive(Clone, Copy)]
enum Encoding {
    Utf8,
    Utf16(fn([u8; 2]) -> u16),
    Utf32(fn([u8; 4]) -> u32),
}

impl Encoding {
    fn detect(bytes: &[u8]) -> (Self, usize) {
        // UTF-32LEの先頭2バイトはUTF-16LEと同じため、4バイトのBOMを先に調べる。
        match bytes {
            [0xff, 0xfe, 0, 0, ..] => (Self::Utf32(u32::from_le_bytes), 4),
            [0, 0, 0xfe, 0xff, ..] => (Self::Utf32(u32::from_be_bytes), 4),
            [0xff, 0xfe, ..] => (Self::Utf16(u16::from_le_bytes), 2),
            [0xfe, 0xff, ..] => (Self::Utf16(u16::from_be_bytes), 2),
            [0xef, 0xbb, 0xbf, ..] => (Self::Utf8, 3),
            _ => (Self::Utf8, 0),
        }
    }

    fn decode(self, bytes: Vec<u8>, bom: usize) -> String {
        let input = &bytes[bom..];
        match self {
            // BOMなしUTF-8なら読み込んだバッファをそのまま本文に使う。
            Self::Utf8 if bom == 0 => String::from_utf8(bytes)
                .unwrap_or_else(|err| String::from_utf8_lossy(err.as_bytes()).into_owned()),
            Self::Utf8 => String::from_utf8_lossy(input).into_owned(),
            Self::Utf16(unit) => {
                let (words, tail) = input.as_chunks::<2>();
                char::decode_utf16(words.iter().copied().map(unit))
                    .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
                    .chain((!tail.is_empty()).then_some(char::REPLACEMENT_CHARACTER))
                    .collect()
            }
            Self::Utf32(unit) => {
                let (words, tail) = input.as_chunks::<4>();
                words
                    .iter()
                    .copied()
                    .map(unit)
                    .map(|c| char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER))
                    .chain((!tail.is_empty()).then_some(char::REPLACEMENT_CHARACTER))
                    .collect()
            }
        }
    }
}

#[derive(Default)]
struct Lines {
    count: usize,
    cr: bool,
}

impl Lines {
    // ブロックをまたぐCRLFも1回。末尾がちょうど1,000行目の改行なら省略記号は不要。
    fn extra(&mut self, unit: u32) -> bool {
        if self.cr && unit == 10 {
            self.cr = false;
            return false;
        }
        if self.count == MAX_LINES {
            return true;
        }
        self.cr = unit == 13;
        if self.cr || unit == 10 {
            self.count += 1;
        }
        false
    }

    fn end(&mut self, encoding: Encoding, input: &[u8]) -> Option<usize> {
        // UTF-8の継続バイトはCR・LFと一致しない。UTF-16/32はコード単位で判定する。
        match encoding {
            Encoding::Utf8 => input.iter().position(|b| self.extra(u32::from(*b))),
            Encoding::Utf16(unit) => input
                .as_chunks::<2>()
                .0
                .iter()
                .position(|word| self.extra(u32::from(unit(*word))))
                .map(|i| i * 2),
            Encoding::Utf32(unit) => input
                .as_chunks::<4>()
                .0
                .iter()
                .position(|word| self.extra(unit(*word)))
                .map(|i| i * 4),
        }
    }
}

pub(super) fn read(mut input: impl Read, task: &Task) -> io::Result<Content> {
    let mut lines = Lines::default();
    let mut bytes = Vec::new();
    let mut encoding = Encoding::Utf8;
    let mut bom = 0;
    let truncated = loop {
        if task.is_cancelled() {
            return Ok(Content::Empty);
        }
        let start = bytes.len();
        // 短いreadがあってもブロック境界を2/4バイトの倍数にそろえる。
        let chunk = BLOCK.min(MAX_BYTES + 1 - start);
        let n = input.by_ref().take(chunk as u64).read_to_end(&mut bytes)?;
        if start == 0 {
            (encoding, bom) = Encoding::detect(&bytes);
        }
        let offset = start.max(bom);
        if bytes.len() > MAX_BYTES {
            return Ok(Content::Note("10 MB を超えるテキストです".into()));
        }
        if let Some(end) = lines.end(encoding, &bytes[offset..]) {
            bytes.truncate(offset + end);
            break true;
        }
        if n < BLOCK {
            break false;
        }
    };
    if task.is_cancelled() {
        return Ok(Content::Empty);
    }
    // UTF-8の複数バイト文字やUTF-16のサロゲートペアをブロック間で切らずに復号する。
    let mut body = encoding.decode(bytes, bom);
    if task.is_cancelled() {
        return Ok(Content::Empty);
    }
    if body.contains('\r') {
        body = body.replace("\r\n", "\n").replace('\r', "\n");
    }
    if body.ends_with('\n') {
        body.pop();
    }
    if truncated {
        body.push_str("\n…（以降を省略）");
    }
    Ok(Content::Text(Document::new(body)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(reader: impl Read) -> Document {
        let Content::Text(doc) = read(reader, &Task::default()).unwrap() else {
            panic!("テキストが読み込まれませんでした");
        };
        doc
    }

    #[test]
    fn bom_and_line_breaks_match_stream_reader() {
        let s = "\u{feff}資料😀\r\n品質\rऊ\n続き\n";
        let expected = "資料😀\n品質\nऊ\n続き";
        assert_eq!(document(s.as_bytes()).body, expected);
        for little in [false, true] {
            let utf16: Vec<_> = s
                .encode_utf16()
                .flat_map(|c| {
                    if little {
                        c.to_le_bytes()
                    } else {
                        c.to_be_bytes()
                    }
                })
                .collect();
            let utf32: Vec<_> = s
                .chars()
                .map(u32::from)
                .flat_map(|c| {
                    if little {
                        c.to_le_bytes()
                    } else {
                        c.to_be_bytes()
                    }
                })
                .collect();
            assert_eq!(document(&utf16[..]).body, expected);
            assert_eq!(document(&utf32[..]).body, expected);
        }
        assert_eq!(document(&b""[..]).body, "");
        assert_eq!(document(&b"\xff\xfeq"[..]).body, "�");
        assert_eq!(document(&b"\0\0\xfe\xff\0\0\xd8\0"[..]).body, "�");
    }

    #[test]
    fn stops_after_the_first_thousand_lines_even_when_crlf_spans_blocks() {
        let exactly = "x".repeat(BLOCK - 1) + "\r\n" + &"a\r".repeat(MAX_LINES - 1);
        let complete = document(exactly.as_bytes());
        assert_eq!(complete.body.lines().count(), MAX_LINES);
        assert!(!complete.body.contains("省略"));
        let long = exactly + "\n追加\n" + &"あ".repeat(BLOCK * 2);
        let mut reader = io::Cursor::new(long.as_bytes());
        let preview = document(&mut reader);
        assert_eq!(preview.body, complete.body + "\n…（以降を省略）");
        assert_eq!(reader.position(), (BLOCK * 2) as u64);
    }

    #[test]
    fn pages_preserve_emoji_across_the_previous_byte_limit() {
        let source = "x".repeat(PAGE - 2) + "👩‍💻\n最終行";
        let preview = document(source.as_bytes());
        assert_eq!(preview.offsets.len(), 3);
        assert!(preview.page(1).contains("👩‍💻"));
        assert_eq!(preview.page(0).to_owned() + preview.page(1), source);

        let utf16: Vec<_> = ("\u{feff}".to_owned() + &"a".repeat(BLOCK / 2 - 2) + "😀")
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert!(document(&utf16[..]).body.ends_with('😀'));
    }

    #[test]
    fn size_limit_and_cancellation_also_apply_while_reading() {
        struct CancelOnRead(Task);
        impl Read for CancelOnRead {
            fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
                self.0.cancel();
                dst.fill(b'x');
                Ok(dst.len())
            }
        }
        let task = Task::default();
        assert!(matches!(
            read(CancelOnRead(task.clone()), &task).unwrap(),
            Content::Empty
        ));
        let mut late = io::repeat(b'x').take(MAX_BYTES as u64 + 2);
        assert!(matches!(
            read(&mut late, &Task::default()).unwrap(),
            Content::Note(_)
        ));
        assert_eq!(late.limit(), 1);
    }
}
