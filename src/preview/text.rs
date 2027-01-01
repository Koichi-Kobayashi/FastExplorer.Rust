//! WPF版のFile.ReadLinesと同じく、BOMを見て先頭1,000行まで読み込む。
//! 表示は文字境界で区切り、巨大な1行全体をeguiにレイアウトさせない。
use super::{Content, Task, egui};
use crate::{
    language::{fill, tr},
    view::ScrollArea,
};
use std::io::{self, Read};
use unicode_segmentation::GraphemeCursor;

pub(super) const MAX_BYTES: usize = 10 * 1024 * 1024;
pub(super) const TOO_LARGE: &str = "10 MiB を超えるテキストです";
const MAX_LINES: usize = 1_000;
const BLOCK: usize = 16 * 1024;
const PAGE: usize = 128 * 1024;

pub struct Document {
    body: String,
    // 省略案内はファイル本文に混ぜない。案内だけで次のページができるのを防ぐ。
    truncated: bool,
    // 隣り合う2つの位置が1ページの範囲。ページごとに本文を複製しない。
    offsets: Vec<usize>,
}

impl Document {
    fn new(body: String, truncated: bool) -> Self {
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
                    // 境界の後ろも参照して判定する。ちょうど収まる最後の1文字は残す。
                    let mut cursor = GraphemeCursor::new(end, body.len(), true);
                    if cursor.is_boundary(&body, 0).ok()? {
                        return Some(part.len());
                    }
                    cursor
                        .prev_boundary(&body, 0)
                        .ok()??
                        .checked_sub(start)
                        .filter(|i| *i > 0)
                })
                .unwrap_or(part.len());
            start += cut;
            offsets.push(start);
        }
        offsets.push(body.len());
        Self {
            body,
            truncated,
            offsets,
        }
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
                    .on_hover_text(tr("前のページ"))
                    .clicked()
                {
                    *page -= 1;
                }
                ui.label(fill("ページ {0}", format_args!("{} / {count}", *page + 1)));
                if ui
                    .add_enabled(*page + 1 < count, egui::Button::new("›"))
                    .on_hover_text(tr("次のページ"))
                    .clicked()
                {
                    *page += 1;
                }
            });
        }
        if self.truncated {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(tr(
                        "先頭1,000行まで表示しています。以降の行は省略しました。",
                    ))
                    .small()
                    .weak(),
                )
                .wrap(),
            );
        }
        let mut scroll = ScrollArea::vertical().id_salt(("text", generation, *page));
        let mut body = egui::WidgetText::from(
            egui::RichText::new(self.page(*page))
                .color(color)
                .size(14.0),
        );
        let crossing = ui.make_persistent_id(("text-wheel", generation));
        if count > 1 {
            // 最後のページが短くても、本文領域全体で前のページへ戻れるようにする。
            scroll = scroll.auto_shrink([false, false]);
            if let Some((target, from_below)) =
                ui.data_mut(|d| d.remove_temp::<(usize, bool)>(crossing))
                && target == *page
            {
                // 前のページに戻るときは現在の幅で折り返した末尾から読む。
                // 測った結果をそのまま描画し、長文の二重レイアウトを避ける。
                let mut offset = 0.0;
                if from_below {
                    let galley = body.into_galley(
                        ui,
                        Some(egui::TextWrapMode::Wrap),
                        ui.available_width(),
                        egui::FontSelection::Default,
                    );
                    offset = (galley.size().y - ui.available_height()).max(0.0);
                    body = galley.into();
                }
                scroll = scroll.vertical_scroll_offset(offset);
            }
        }
        let area = scroll.show(ui, |ui| {
            ui.add(egui::Label::new(body).wrap().selectable(false));
        });
        if count <= 1 || !ui.is_enabled() || !ui.rect_contains_pointer(area.inner_rect) {
            return;
        }
        // 本文のスクロールで使い切れなかった入力だけをページ送りに使う。
        // 端に着いた後の慣性や Ctrl＋ホイールで意図せず切り替えない。
        let delta = ui.input(|input| {
            let dy = input.smooth_scroll_delta().y;
            input
                .events
                .iter()
                .any(|event| {
                    matches!(event,
                        egui::Event::MouseWheel { delta, modifiers, source, .. }
                        if modifiers.is_none() && *source != egui::MouseWheelSource::Momentum
                            && delta.y * dy > 0.0
                    )
                })
                .then_some(dy)
        });
        let Some(delta) = delta else {
            return;
        };
        let bottom = (area.content_size.y - area.inner_rect.height()).max(0.0);
        if delta < 0.0 && area.state.clamped_offset().y >= bottom && *page + 1 < count {
            *page += 1;
        } else if delta > 0.0 && area.state.clamped_offset().y <= 0.0 && *page > 0 {
            *page -= 1;
        } else {
            return;
        }
        ui.input_mut(|input| input.smooth_scroll_delta.y = 0.0);
        ui.data_mut(|d| d.insert_temp(crossing, (*page, delta > 0.0)));
        ui.ctx().request_repaint();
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
            return Ok(Content::Note(TOO_LARGE.into()));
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
    Ok(Content::Text(Document::new(body, truncated)))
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
        assert!(!complete.truncated);
        let long = exactly + "\n追加\n" + &"あ".repeat(BLOCK * 2);
        let mut reader = io::Cursor::new(long.as_bytes());
        let preview = document(&mut reader);
        assert!(preview.truncated);
        assert_eq!(preview.body, complete.body);
        assert_eq!(reader.position(), (BLOCK * 2) as u64);
    }

    #[test]
    fn pages_preserve_emoji_across_the_previous_byte_limit() {
        // ちょうど境界で改行がない場合や、UTF-8の文字境界が絵文字の途中にある場合。
        let full = document("x".repeat(PAGE * 2).as_bytes());
        assert_eq!(full.offsets, [0, PAGE, PAGE * 2]);
        let source = "x".repeat(PAGE - "👩".len()) + "👩‍💻" + &"a".repeat(72 * 1024);
        let preview = document(source.as_bytes());
        assert!(!preview.truncated);
        assert_eq!(preview.offsets.len(), 3);
        assert!(preview.page(1).starts_with("👩‍💻"));
        assert_eq!(preview.page(0).to_owned() + preview.page(1), source);

        let utf16: Vec<_> = ("\u{feff}".to_owned() + &"a".repeat(BLOCK / 2 - 2) + "😀")
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert!(document(&utf16[..]).body.ends_with('😀'));
    }

    #[test]
    fn omitted_lines_do_not_create_an_extra_page() {
        let source =
            "x".repeat(PAGE - (MAX_LINES - 1) * 2) + &"\ny".repeat(MAX_LINES - 1) + "\n省略対象";
        let doc = document(source.as_bytes());
        assert!(doc.truncated);
        assert_eq!(doc.offsets, [0, PAGE]);
        assert_eq!(doc.page(0), &source[..PAGE]);
    }

    #[test]
    fn wheel_crosses_only_at_the_body_edges_and_returns_to_the_previous_end() {
        use egui::{Event, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase};
        let first = "first\n".repeat(20);
        let doc = Document {
            offsets: vec![0, first.len(), first.len() + 4],
            body: first + "last",
            truncated: false,
        };
        let ctx = egui::Context::default();
        let mut page = 0;
        let mut draw = |y, dy, enabled: bool| {
            let mut events = vec![Event::PointerMoved(egui::pos2(60., y))];
            if dy != 0.0 {
                for phase in [TouchPhase::Start, TouchPhase::Move] {
                    events.push(Event::MouseWheel {
                        unit: MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, dy),
                        modifiers: Modifiers::NONE,
                        phase,
                        source: MouseWheelSource::Unknown,
                    });
                }
            }
            let mut frame = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(300., 160.),
                    )),
                    events,
                    ..Default::default()
                },
                |ui| {
                    if !enabled {
                        ui.disable();
                    }
                    doc.show(ui, egui::Color32::BLACK, 3, &mut page);
                },
            );
            frame.textures_delta.clear();
            page
        };
        assert_eq!(draw(80., 0., true), 0);
        assert_eq!(draw(80., 5., true), 0);
        assert_eq!(draw(80., -1_000., true), 0); // まず本文の末尾へ。
        assert_eq!(draw(12., -5., true), 0); // ページボタン上の操作。
        assert_eq!(draw(80., -5., false), 0); // モーダルの背後。
        assert_eq!(draw(80., -5., true), 1);
        assert_eq!(draw(80., 0., true), 1);
        assert_eq!(draw(80., -5., true), 1);
        assert_eq!(draw(80., 5., true), 0); // 短い最終ページの余白から戻る。
        assert_eq!(draw(80., 0., true), 0);
        assert_eq!(draw(80., -5., true), 1); // 戻った先が末尾なのでそのまま進める。
    }

    #[test]
    fn page_buttons_change_the_body_and_keep_the_localized_limit_notice() {
        use egui::{Event, PointerButton, Shape};
        // 表示テスト用に小さな2ページを作り、実ファイルの内容が翻訳されないことも確認する。
        let doc = Document {
            body: "firstsecond".into(),
            offsets: vec![0, 5, 11],
            truncated: true,
        };
        let ctx = egui::Context::default();
        let mut page = 0;
        let mut draw = |events| {
            let mut frame = crate::language::Language::parse("en").with_active(|| {
                ctx.run_ui(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        doc.show(ui, egui::Color32::BLACK, 0, &mut page);
                    },
                )
            });
            frame.textures_delta.clear();
            frame
                .shapes
                .iter()
                .filter_map(|s| {
                    if let Shape::Text(t) = &s.shape {
                        Some((t.galley.text().to_string(), t.pos + t.galley.size() * 0.5))
                    } else {
                        None
                    }
                })
                .collect::<std::collections::HashMap<_, _>>()
        };
        let mut labels = draw(vec![]);
        for (next, caption, body) in [("›", "Page 2 / 2", "second"), ("‹", "Page 1 / 2", "first")]
        {
            let pos = labels[next];
            for pressed in [true, false] {
                draw(vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        pressed,
                        button: PointerButton::Primary,
                        modifiers: Default::default(),
                    },
                ]);
            }
            labels = draw(vec![]);
            assert!(labels.contains_key(caption));
            assert!(labels.contains_key(body));
            assert!(labels.keys().any(|s| s.contains("1,000 lines")));
        }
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
