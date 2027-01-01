//! 競合の確認中にファイルを開き直さない。比較ワーカーの結果を一覧と詳細で共有する。
use super::*;
mod dialog;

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

pub(super) struct Header {
    pub expanded: bool,
    pub image: Option<egui::TextureId>,
}

impl Header {
    pub fn show(&mut self, ui: &mut Ui) {
        let arrow = if self.expanded { "▾" } else { "▸" };
        if ui.small_button(arrow).on_hover_text(tr("詳細")).clicked() {
            self.expanded = !self.expanded;
        }
        let (icon, _) = ui.allocate_exact_size(egui::vec2(24., 24.), egui::Sense::hover());
        if let Some(id) = self.image {
            let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.));
            ui.painter()
                .image(id, icon.shrink(1.), uv, egui::Color32::WHITE);
        } else {
            crate::view::glyph(ui, icon, '\u{e7c3}', ui.visuals().hyperlink_color, 20.);
        }
    }
}

/// 描画用の行番号から、実際の競合番号と展開欄かどうかを返す。
pub(super) fn row_at(pos: usize, expanded: Option<usize>) -> (usize, bool) {
    if let Some(i) = expanded
        && pos > i
    {
        (pos - 1, pos - 1 == i)
    } else {
        (pos, false)
    }
}

pub(super) fn inline_paths(ui: &mut Ui, source: &Path, conflict: &Conflict) {
    ui.allocate_ui(egui::vec2(ui.available_width(), 110.), |ui| {
        ui.spacing_mut().item_spacing.y = 2.;
        for (title, path) in [(tr("元"), source), (tr("先"), conflict.target.as_path())] {
            ui.strong(title);
            let text = path.to_string_lossy();
            ui.add(egui::Label::new(text.as_ref()).truncate().selectable(true))
                .on_hover_text(text.as_ref());
        }
        if let Some(Err(e)) | Some(Ok(Details(_, _, Err(e)))) = conflict.details.get() {
            ui.add(egui::Label::new(e.as_str()).truncate())
                .on_hover_text(e);
        }
    });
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
    fn expanding_a_conflict_does_not_shift_choices_or_index_past_the_last_file() {
        for expanded in [None, Some(0), Some(57_000), Some(99_999)] {
            let mut next = 0;
            for pos in 0..100_000 + usize::from(expanded.is_some()) {
                let (index, extra) = row_at(pos, expanded);
                if extra {
                    assert_eq!(Some(index), expanded);
                    assert_eq!(index + 1, next);
                } else {
                    assert_eq!(index, next);
                    next += 1;
                }
            }
            assert_eq!(next, 100_000);
        }
    }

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
        check_comparison(false);
    }

    #[test]
    fn inline_comparison_displays_both_paths_and_folds_without_changing_the_choice() {
        check_comparison(true);
    }

    #[test]
    fn conflict_actions_allow_individual_changes_after_bulk_selection() -> std::io::Result<()> {
        check_actions(2)
    }

    #[test]
    fn single_conflict_choices_can_be_changed_or_cleared_without_submitting() -> std::io::Result<()>
    {
        check_actions(1)
    }

    // 文字のベースラインではなく、各ラベルを囲むパネルと選択欄の中央を比べる。
    fn control_centers(frame: &egui::FullOutput, key: &str) -> Vec<f32> {
        frame
            .shapes
            .iter()
            .filter_map(|s| {
                let egui::Shape::Text(text) = &s.shape else {
                    return None;
                };
                if text.galley.text() != tr(key) {
                    return None;
                }
                let point = text.pos + text.galley.size() * 0.5;
                frame
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::Rect(r) if r.rect.contains(point) => Some(r.rect),
                        _ => None,
                    })
                    .min_by(|a, b| a.area().total_cmp(&b.area()))
                    .map(|r| r.center().y)
            })
            .collect::<Vec<_>>()
    }

    #[test]
    fn row_menus_align_with_comparison_panels_at_each_dpi() -> std::io::Result<()> {
        let (_root, mut review) = sample_conflicts(2)?;
        for scale in [1., 1.25, 1.5, 2.] {
            let ctx = egui::Context::default();
            crate::view::install_fonts(&ctx);
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(770., 600.),
                )),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&input.viewport_id)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            let mut draw = |ui: &mut Ui| review.show(ui, &mut Vec::new(), &mut Default::default());
            ctx.run_ui(input.clone(), &mut draw).textures_delta.clear();
            let mut frame = ctx.run_ui(input, draw);
            frame.textures_delta.clear();
            let panels = control_centers(&frame, "既存のファイル");
            let menus = control_centers(&frame, "操作を選択…");
            assert_eq!(panels.len(), 2);
            assert_eq!(menus.len(), 3); // 先頭は一括操作
            for (panel, menu) in panels.iter().zip(&menus[1..]) {
                assert!((panel - menu).abs() * scale <= 1., "{scale} {panel} {menu}");
            }
        }
        Ok(())
    }

    fn sample_conflicts(count: usize) -> std::io::Result<(tempfile::TempDir, Review)> {
        let root = tempfile::tempdir()?;
        let dest = root.path().join("受け取り");
        std::fs::create_dir(&dest)?;
        let paths = ["資料.pdf", "写真.jpg"].map(|name| root.path().join(name));
        for path in &paths {
            std::fs::write(path, b"source")?;
            std::fs::write(dest.join(path.file_name().unwrap()), b"destination")?;
        }
        let plan = Plan::new(paths[..count].to_vec(), dest, false, None);
        for conflict in &plan.conflicts {
            conflict
                .details
                .set(conflict.read(&plan.paths[conflict.index]))
                .unwrap();
        }
        let review = Review {
            inspecting: None,
            expanded: None,
            extended: false,
            retry: false,
            plan: Arc::new(plan),
            acknowledged: true,
            choices: vec![Choice::Pending; count],
            pending: count,
            cancel: Arc::default(),
        };
        Ok((root, review))
    }

    fn check_actions(count: usize) -> std::io::Result<()> {
        use egui::{Event, Pos2};
        let (_root, mut review) = sample_conflicts(count)?;
        let ctx = egui::Context::default();
        crate::view::install_fonts(&ctx);
        let draw = |review: &mut Review, events| {
            let input = egui::RawInput {
                events,
                predicted_dt: 0.1,
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(770., 600.),
                )),
                ..Default::default()
            };
            let mut out = Vec::new();
            let mut frame = ctx.run_ui(input, |ui| {
                review.show(ui, &mut out, &mut Default::default())
            });
            frame.textures_delta.clear();
            assert!(out.is_empty(), "選択だけでは転送しない");
            frame
        };
        let click = |review: &mut Review, key: &str, index: usize| {
            // 再び開いたメニューの配置が確定してから、移動・押下・解放を別フレームで送る。
            let _ = draw(review, vec![]);
            let frame = draw(review, vec![]);
            let pos = frame
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(t) if t.galley.text() == tr(key) => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .nth(index)
                .unwrap_or_else(|| panic!("操作 {key} [{index}]"));
            let _ = draw(review, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let _ = draw(
                    review,
                    vec![Event::PointerButton {
                        pos,
                        pressed,
                        button: egui::PointerButton::Primary,
                        modifiers: egui::Modifiers::NONE,
                    }],
                );
            }
        };
        click(&mut review, "続行", 0);
        if count == 1 {
            for (label, choice) in [
                ("置換", Choice::Replace),
                ("スキップ", Choice::Skip),
                ("両方保持", Choice::Both),
            ] {
                click(&mut review, label, 0);
                assert_eq!(review.choices, [choice]);
                assert_eq!(review.pending, 0);
            }
            click(&mut review, "選択を解除", 0);
            assert_eq!(review.choices, [Choice::Pending]);
            assert_eq!(review.pending, 1);
            click(&mut review, "続行", 0);
            return Ok(());
        }
        click(&mut review, "操作を選択…", 0);
        click(&mut review, "スキップ", 0);
        assert_eq!(review.choices, [Choice::Skip, Choice::Skip]);
        assert_eq!(review.pending, 0);
        click(&mut review, "スキップ", 1);
        click(&mut review, "選択を解除", 0);
        assert_eq!(review.choices, [Choice::Skip, Choice::Pending]);
        assert_eq!(review.pending, 1);
        click(&mut review, "操作を選択…", 1);
        click(&mut review, "両方保持", 0);
        assert_eq!(review.choices, [Choice::Skip, Choice::Both]);
        assert_eq!(review.pending, 0);
        // サイズ・日時は表示できても置換できない行は一括選択後も特定できる。
        let plan = Arc::get_mut(&mut review.plan).unwrap();
        let data = plan.conflicts[1]
            .details
            .get_mut()
            .unwrap()
            .as_mut()
            .unwrap();
        data.2 = Err("確認できません".into());
        click(&mut review, "操作を選択…", 0);
        click(&mut review, "置換", 0);
        assert_eq!(review.choices, [Choice::Replace, Choice::Replace]);
        assert!(!review.plan.ready(&review.choices));
        click(&mut review, "続行", 0);
        click(&mut review, "置換できません", 0);
        click(&mut review, "スキップ", 0);
        assert_eq!(review.choices, [Choice::Replace, Choice::Skip]);
        assert!(review.plan.ready(&review.choices));
        Ok(())
    }

    fn check_comparison(inline: bool) {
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
            expanded: None,
            extended: false,
            retry: false,
            plan: Arc::new(plan),
            acknowledged: false,
            choices: vec![Choice::Skip],
            pending: 0,
            cancel: Arc::default(),
        };
        let screen = egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(770., if inline { 650. } else { 440. }),
        );
        let mut draw = |events| {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut out = vec![];
            let mut frame = ctx.run_ui(input, |ui| {
                review.show(ui, &mut out, &mut Default::default())
            });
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
        if inline {
            let toggle = |frame: &egui::FullOutput, arrow: &str| {
                let pos = frame
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(t) if t.galley.text() == arrow => {
                            Some(t.pos + t.galley.size() * 0.5)
                        }
                        _ => None,
                    })
                    .expect("行内展開のボタン");
                let mut events = vec![Event::PointerMoved(pos)];
                events.extend([true, false].map(|pressed| Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: Modifiers::NONE,
                }));
                events
            };
            let _ = draw(toggle(&list, "▸"));
            let expanded = draw(vec![]);
            for path in [&source, &target] {
                assert!(expanded.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Text(t) if t.galley.text() == path.to_string_lossy())
            }));
            }
            let _ = draw(toggle(&expanded, "▾"));
            let _ = draw(vec![Event::PointerGone]);
        } else {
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
        }
        assert_eq!(review.inspecting, None);
        assert_eq!(review.expanded, None);
        assert_eq!(review.choices, [Choice::Skip]);
        assert_eq!(review.pending, 0);
    }
}
