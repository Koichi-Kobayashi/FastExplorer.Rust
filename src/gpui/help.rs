//! リポジトリの翻訳済み文書を埋め込む。通常版の仕様を GPUI の説明と混同しないよう
//! 案内を常時表示し、目次で選んだ章だけを画面に組み立てる。
use super::{Explorer, Language, Palette, button, glyph, line};
use gpui::{Context, Div, Stateful, div, prelude::*, px, rgb};

struct Book {
    guide: &'static str,
    changes: &'static str,
    notice: &'static str,
}

fn book(language: Language) -> Book {
    macro_rules! edition {
        ($suffix:literal, $notice:literal) => {
            Book {
                guide: include_str!(concat!("../../docs/guide", $suffix, ".md")),
                changes: include_str!(concat!("../../CHANGELOG", $suffix, ".md")),
                notice: $notice,
            }
        };
    }
    match language.code() {
        "en-US" => edition!(
            ".en",
            "Standard edition · Some features and settings locations differ in GPUI."
        ),
        "zh-Hans" => edition!(
            ".zh-CN",
            "标准版文档 · GPUI 版的部分功能和设置保存位置有所不同。"
        ),
        "es-ES" => edition!(
            ".es",
            "Edición estándar · En GPUI cambian algunas funciones y la ubicación de los ajustes."
        ),
        "de-DE" => edition!(
            ".de",
            "Standardversion · Einige Funktionen und der Speicherort der Einstellungen weichen in GPUI ab."
        ),
        "fr-FR" => edition!(
            ".fr",
            "Version standard · Certaines fonctions et l’emplacement des paramètres diffèrent dans GPUI."
        ),
        "ko-KR" => edition!(
            ".ko",
            "일반 버전 안내 · GPUI 버전은 일부 기능과 설정 저장 위치가 다릅니다."
        ),
        "hi-IN" => edition!(
            ".hi",
            "मानक संस्करण · GPUI में कुछ सुविधाएँ और सेटिंग्स सहेजने की जगह अलग हैं।"
        ),
        _ => edition!(
            "",
            "通常版の資料です。GPUI 版では一部の機能や設定の保存先が異なります。"
        ),
    }
}

impl Book {
    fn chapters(&self, guide: bool) -> impl Iterator<Item = (&'static str, &'static str)> {
        let doc = if guide { self.guide } else { self.changes };
        // 先頭の言語リンク、サイト用の目次は除外する。CRLF / LF の両方に対応。
        doc.split("\n## ").skip(1).filter_map(|s| {
            let (title, body) = s.split_once('\n')?;
            Some((title.trim(), body))
        })
    }
}

fn paragraph(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty()
        || s.starts_with('<')
        || s.starts_with("```")
        || s == "---"
        || (s.starts_with('[') && s.contains("README"))
        || (s.starts_with('|') && s.chars().all(|ch| "| :-".contains(ch)))
    {
        return None;
    }
    // リンクは表示名のみ。文書からファイルや外部 URL を自動で開かない。
    let mut text = String::new();
    let mut rest = s;
    while let Some((before, after)) = rest.split_once("](") {
        let (Some((prefix, label)), Some((_, tail))) =
            (before.rsplit_once('['), after.split_once(')'))
        else {
            break;
        };
        text.push_str(prefix);
        text.push_str(label);
        rest = tail;
    }
    text.push_str(rest);
    let text = text
        .trim_matches('|')
        .trim_start_matches('#')
        .trim()
        .replace("**", "")
        .replace('`', "")
        .replace("<br>", "\n");
    Some(if let Some(v) = text.strip_prefix("- ") {
        format!("•  {v}")
    } else {
        text
    })
}

impl Explorer {
    pub(super) fn help(
        &self,
        panel: Stateful<Div>,
        scroll: &crate::gui::scrollbar::Vertical,
        guide: bool,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let book = book(crate::language::current());
        let chapter = self.panels.chapter;
        let mut body = div()
            .id((
                if guide { "guide" } else { "changes" },
                chapter.unwrap_or(usize::MAX),
            ))
            .flex()
            .flex_col()
            .min_h_0();
        if let Some((heading, text)) = chapter.and_then(|i| book.chapters(guide).nth(i)) {
            body = body.child(
                div()
                    .flex_none()
                    .text_size(px(17.))
                    .mb(px(10.))
                    .text_color(rgb(p.accent))
                    .child(heading),
            );
            for raw in text.lines() {
                let Some(label) = paragraph(raw) else {
                    continue;
                };
                body = body.child(
                    div()
                        .flex_none()
                        .mb(px(6.))
                        .when(raw.starts_with("### "), |d| {
                            d.mt(px(6.)).text_size(px(15.)).text_color(rgb(p.accent))
                        })
                        .child(label),
                );
            }
        } else {
            for (i, (title, _)) in book.chapters(guide).enumerate() {
                body = body.child(
                    line(i, title, p)
                        .child(glyph("\u{e76c}").text_color(rgb(p.sub)).text_size(px(10.)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.panels.chapter = Some(i);
                            if let Some(dialog) = this.panels.settings.as_mut() {
                                dialog.reset_scroll();
                            }
                            cx.notify();
                        })),
                );
            }
        }
        panel
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(6.))
                    .items_center()
                    .child(button("help-back", "\u{e72b}", p).on_click(cx.listener(
                        |this, _, w, cx| {
                            if this.panels.chapter.take().is_none() {
                                this.settings_home(w, cx);
                            } else if let Some(dialog) = this.panels.settings.as_mut() {
                                dialog.reset_scroll();
                            }
                            cx.notify();
                        },
                    )))
                    .child(div().flex_1().text_color(rgb(p.sub)).child(book.notice)),
            )
            .child(scroll.wrap(body, p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_eight_editions_have_distinct_readable_guides_and_release_notes() {
        let mut notices = std::collections::HashSet::new();
        let mut titles = std::collections::HashSet::new();
        let mut changes = std::collections::HashSet::new();
        for language in Language::all() {
            let book = book(language);
            assert!(notices.insert(book.notice));
            assert!(titles.insert(book.chapters(true).next().unwrap().0));
            assert!(changes.insert(book.chapters(false).next().unwrap().1));
            assert!(
                book.chapters(false)
                    .next()
                    .unwrap()
                    .0
                    .contains(env!("CARGO_PKG_VERSION"))
            );
            for guide in [true, false] {
                for (head, body) in book.chapters(guide) {
                    assert!(!head.is_empty());
                    assert!(body.lines().any(|s| paragraph(s).is_some()), "{head}");
                }
            }
        }
        assert_eq!(titles.len(), 8);
    }

    #[test]
    fn pages_hide_web_navigation_and_keep_text_and_shortcuts() {
        assert!(paragraph("<a id=\"chapter\"></a>").is_none());
        assert!(paragraph("| --- | --- |").is_none());
        assert_eq!(
            paragraph("**[操作](guide.md)** · [戻る](#home)").as_deref(),
            Some("操作 · 戻る")
        );
        assert_eq!(
            paragraph("| 移動 | Ctrl+L |").as_deref(),
            Some("移動 | Ctrl+L")
        );
    }
}
