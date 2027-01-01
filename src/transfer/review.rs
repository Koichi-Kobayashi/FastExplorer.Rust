//! 競合の確認中にファイルを開き直さない。比較ワーカーの結果を一覧と詳細で共有する。
use super::*;

pub(super) fn summary(count: usize, incomplete: bool) -> String {
    if incomplete {
        fill(
            "確認済みの競合 {0} 件。ほかにも競合が見つかる場合があります。",
            count,
        )
    } else {
        fill("同じ名前のファイルが {0} 件あります", count)
    }
}

pub(super) fn line(
    clock: &crate::dates::Clock,
    label: &str,
    item: &Version,
    other: &Version,
) -> String {
    let mut text = format!(
        "{label}　{} {}　{}",
        item.size,
        tr("バイト"),
        clock.text(item.modified)
    );
    if item.modified > other.modified {
        text.push('　');
        text.push_str(tr("新しい"));
    }
    text
}

impl Review {
    // 一覧の行高を変えず、長いパスを折り返して選択できる専用の面を開く。
    // キーボードからも「詳細」で開き、Esc で選択を保ったまま一覧に戻れる。
    pub(super) fn show_comparison(&self, ui: &Ui, index: usize) -> bool {
        let conflict = &self.plan.conflicts[index];
        let source = &self.plan.paths[conflict.index];
        let response =
            egui::Modal::new(egui::Id::unique("transfer-comparison")).show(ui.ctx(), |ui| {
                let size = ui.ctx().content_rect().size();
                ui.set_width((size.x - 74.).clamp(240., 700.));
                ui.heading(tr("詳細"));
                ui.separator();
                crate::view::ScrollArea::vertical()
                    .id_salt(("comparison", index))
                    .max_height((size.y - 160.).clamp(96., 480.))
                    .show(ui, |ui| {
                        let clock = crate::dates::Clock::new(crate::dates::Format::Universal);
                        let data = conflict.details.get();
                        for (from, label, path) in [
                            (true, tr("元"), source),
                            (false, tr("先"), &conflict.target),
                        ] {
                            if !from {
                                ui.separator();
                            }
                            if let Some(Ok(Details(a, b, _))) = data {
                                let (item, other) = if from { (a, b) } else { (b, a) };
                                ui.strong(line(&clock, label, item, other));
                            } else {
                                ui.strong(label);
                            }
                            ui.add(
                                egui::Label::new(path.to_string_lossy())
                                    .wrap()
                                    .selectable(true),
                            );
                        }
                        match data {
                            None => {
                                ui.label(tr("比較情報を取得中…"));
                            }
                            Some(Err(e)) | Some(Ok(Details(_, _, Err(e)))) => {
                                ui.add(egui::Label::new(e.as_str()).wrap().selectable(true));
                            }
                            Some(Ok(_)) => {}
                        }
                    });
                ui.separator();
                ui.button(tr("戻る")).clicked()
            });
        response.should_close() || response.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflict_count_is_provisional_only_for_delegated_trees() {
        for language in crate::language::Language::all() {
            language.with_active(|| {
                let known = summary(17, false);
                let partial = summary(17, true);
                assert_ne!(known, partial);
                assert!(partial.contains("17") && known.contains("17"));
            });
        }
    }

    #[test]
    fn keyboard_details_wrap_both_paths_and_escape_preserves_the_choice() {
        use egui::{Event, Key, Modifiers};
        let ctx = egui::Context::default();
        crate::view::install_fonts(&ctx);
        let name = format!("{}😀.txt", "長い名前".repeat(24));
        let source = Path::new(r"\\server\source").join(&name);
        let target = Path::new(r"\\server\destination").join(&name);
        // パスの表示だけを検査する。共有への問い合わせや比較ワーカーの起動は行わない。
        let mut plan = Plan::new(Vec::new(), target.parent().unwrap().into(), false, None);
        plan.conflict(target.clone());
        plan.paths.push(source.clone());
        plan.conflicts[0]
            .details
            .set(Err("比較失敗".into()))
            .unwrap();
        let mut review = Review {
            inspecting: None,
            extended: false,
            retry: false,
            plan: Arc::new(plan),
            acknowledged: false,
            choices: vec![Choice::Skip],
            pending: 0,
            cancel: Arc::default(),
        };
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(770., 440.));
        let mut draw = |events| {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut out = vec![];
            let mut frame = ctx.run_ui(input, |ui| review.show(ui, &mut out));
            assert!(out.is_empty(), "詳細操作で転送の確定・取消をしない");
            frame.textures_delta.clear();
            frame
        };
        let press = |key| {
            [true, false]
                .map(|pressed| Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                })
                .to_vec()
        };
        let _ = draw(vec![]);
        let list = draw(vec![]);
        let button = list
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(t) if t.galley.text() == tr("詳細") => {
                    Some(t.pos + t.galley.size() * 0.5)
                }
                _ => None,
            })
            .unwrap();
        for _ in 0..24 {
            let _ = draw(press(Key::Tab));
            let _ = draw(vec![]);
            if ctx
                .memory(|m| m.focused())
                .and_then(|id| ctx.read_response(id))
                .is_some_and(|r| r.rect.contains(button))
            {
                break;
            }
        }
        let _ = draw(press(Key::Enter));
        let _ = draw(vec![]);
        let frame = draw(vec![]);
        for expected in [
            source.display().to_string(),
            target.display().to_string(),
            "比較失敗".into(),
            tr("戻る").into(),
        ] {
            assert!(
                frame.shapes.iter().any(|shape| {
                    matches!(&shape.shape, egui::Shape::Text(t)
                    if t.galley.text() == expected && screen.contains(t.pos)
                    && screen.contains(t.pos + t.galley.size()))
                }),
                "{expected}"
            );
        }
        let _ = draw(press(Key::Escape));
        assert_eq!(review.inspecting, None);
        assert_eq!(review.choices, [Choice::Skip]);
        assert_eq!(review.pending, 0);
    }
}
