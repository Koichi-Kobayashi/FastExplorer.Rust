//! ホームは取得済みの情報だけを表示する。描画のたびに共有フォルダーなどへ接続しない。
use super::*;
use fast_explorer::navigation::{Virtual, virtual_place};

struct Tile<'a> {
    name: &'a str,
    path: &'a Path,
    icon: char,
    file: bool,
    capacity: Option<(u64, u64)>,
}

fn section(
    ui: &mut Ui,
    p: Palette,
    title: &str,
    items: Vec<Tile<'_>>,
    quick: bool,
    out: &mut Vec<Message>,
) {
    egui::CollapsingHeader::new(egui::RichText::new(title).size(15.0).strong())
        .default_open(true)
        .show(ui, |ui| {
            if items.is_empty() {
                ui.weak(tr("項目はありません"));
                return;
            }
            let pitch = if quick { 110.0 } else { 242.0 };
            let columns = ((ui.available_width() + 8.0) / pitch).floor().max(1.0) as usize;
            let width = if quick {
                ui.available_width().min(102.0)
            } else {
                ((ui.available_width() + 8.0) / columns as f32 - 8.0).min(325.0)
            };
            let height = if quick { 102.0 } else { 60.0 };
            for row in items.chunks(columns) {
                ui.horizontal(|ui| {
                    for item in row {
                        let (_, r) = ui.allocate_space(vec2(width, height));
                        if !ui.is_rect_visible(r) {
                            continue;
                        }
                        let response = hit(
                            ui,
                            r,
                            ui.scope_id().with((title, item.path.as_os_str())),
                            item.name,
                        )
                        .on_hover_text(item.path.display().to_string());
                        ui.painter().rect_filled(
                            r,
                            7,
                            if response.hovered() {
                                p.selection
                            } else {
                                p.bar
                            },
                        );
                        ui.painter()
                            .rect_stroke(r, 7, (1.0, p.stroke), egui::StrokeKind::Inside);
                        let name = if item.name.is_empty() {
                            item.path
                                .file_name()
                                .unwrap_or(item.path.as_os_str())
                                .to_string_lossy()
                        } else {
                            item.name.into()
                        };
                        if quick {
                            let tint = match item.icon {
                                '\u{e8b7}' | '\u{e823}' => Color::from_rgb(225, 158, 28),
                                '\u{e896}' => Color::from_rgb(24, 162, 117),
                                _ => p.accent,
                            };
                            glyph(ui, strip(r, r.top() + 6.0, 58.0), item.icon, tint, 34.0);
                            let text = strip(r, r.top() + 65.0, 27.0).shrink2(vec2(4.0, 0.0));
                            let mut job = egui::text::LayoutJob::simple_singleline(
                                name.into_owned(),
                                FontId::proportional(13.0),
                                p.text,
                            );
                            job.wrap = egui::text::TextWrapping::truncate_at_width(text.width());
                            let galley = ui.painter().layout_job(job);
                            let pos = Align2::CENTER_CENTER
                                .anchor_size(text.center(), galley.size())
                                .min;
                            ui.painter_at(text).galley(pos, galley, p.text);
                        } else {
                            glyph(
                                ui,
                                rect(r.left() + 2.0, r.top(), 42.0, height),
                                item.icon,
                                p.accent,
                                23.0,
                            );
                            let line = rect(r.left() + 46.0, r.top() + 4.0, width - 56.0, 20.0);
                            label(ui, line, &name, p.text, 14.0);
                            let subtitle = if let Some((free, total)) = item.capacity {
                                let bar = strip(line, r.top() + 27.0, 5.0);
                                let used = total.saturating_sub(free) as f32 / total as f32;
                                ui.painter().rect_filled(bar, 2, p.stroke);
                                ui.painter().rect_filled(
                                    bar.with_max_x(bar.left() + bar.width() * used),
                                    2,
                                    if used > 0.9 {
                                        Color::from_rgb(210, 65, 45)
                                    } else {
                                        p.accent
                                    },
                                );
                                format!(
                                    "{} {} / {}",
                                    tr("空き領域"),
                                    status_size(free.into()),
                                    status_size(total.into())
                                )
                            } else if virtual_place(item.path) == Some(Virtual::Network) {
                                tr("コンピューターと共有フォルダー").into()
                            } else {
                                item.path
                                    .parent()
                                    .unwrap_or(item.path)
                                    .display()
                                    .to_string()
                            };
                            label(
                                ui,
                                strip(line, r.top() + 34.0, 20.0),
                                &subtitle,
                                p.muted,
                                12.0,
                            );
                        }
                        if response.clicked() {
                            out.push(if item.file {
                                Message::OpenRecent(item.path.into())
                            } else if virtual_place(item.path) == Some(Virtual::RecycleBin) {
                                Message::ShowBin
                            } else {
                                Message::Navigate(item.path.into())
                            });
                        } else if response.middle_clicked() && !item.file {
                            out.push(Message::OpenInTab(item.path.into()));
                        }
                    }
                });
            }
        });
    ui.add_space(10.0);
}

pub(super) fn network(ui: &mut Ui, browser: &mut crate::network::Browser, out: &mut Vec<Message>) {
    ui.spacing_mut().item_spacing = vec2(6., 6.);
    let Some((paths, error)) = browser.poll() else {
        ui.spinner();
        ui.label(tr("Windowsのネットワークの場所を取得しています…"));
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(120));
        return;
    };
    if let Some(message) = error {
        ui.label(message);
        if ui.button(tr("再試行")).clicked() {
            out.push(Message::Refresh);
        }
    } else if paths.is_empty() {
        ui.label(tr(
            "利用できるコンピューターまたは共有フォルダーがありません。",
        ));
    }
    network_rows(ui, paths, out);
}

fn network_rows(ui: &mut Ui, paths: &[std::path::PathBuf], out: &mut Vec<Message>) {
    // 先に背景を登録し、行の上では行のメニューだけを開く。
    let space = ui.interact(
        ui.available_rect_before_wrap(),
        ui.scope_id().with("network-space"),
        Sense::click(),
    );
    ScrollArea::vertical().show_rows(ui, 32., paths.len(), |ui, range| {
        for path in &paths[range] {
            ui.push_id(path, |ui| {
                let b = ui.add_sized(
                    [ui.available_width(), 32.],
                    egui::Button::new(path.to_string_lossy().as_ref()).truncate(),
                );
                if b.clicked() {
                    out.push(Message::Navigate(path.clone()));
                }
                if b.middle_clicked() {
                    out.push(Message::OpenInTab(path.clone()));
                }
                b.context_menu(|ui| {
                    if ui.button(tr("開く")).clicked() {
                        out.push(Message::Navigate(path.clone()));
                        ui.close();
                    }
                    if ui.button(tr("パスをコピー")).clicked() {
                        ui.ctx().copy_text(path.to_string_lossy().into_owned());
                        ui.close();
                    }
                });
            });
        }
    });
    space.context_menu(|ui| {
        if ui.button(tr("最新の情報に更新")).clicked() {
            out.push(Message::Refresh);
            ui.close();
        }
    });
}

#[test]
fn network_context_menus_act_only_on_the_clicked_row_or_empty_space() {
    use egui::{Event, PointerButton};
    let paths = [r"\\pc\other".into(), r"\\pc\資料".into()];
    for command in ["開く", "パスをコピー", "最新の情報に更新"] {
        let ctx = egui::Context::default();
        let draw = |events| {
            let mut out = vec![];
            let input = egui::RawInput {
                screen_rect: Some(rect(0., 0., 540., 380.)),
                events,
                ..Default::default()
            };
            let mut frame = ctx.run_ui(input, |ui| network_rows(ui, &paths, &mut out));
            frame.textures_delta.clear();
            (frame, out)
        };
        let locate = |frame: &egui::FullOutput, label: &str| {
            frame.shapes.iter().find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == label => {
                    Some(text.galley.rows[0].rect().center() + text.pos.to_vec2())
                }
                _ => None,
            })
        };
        let click = |pos, button| {
            let press = |pressed| Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Default::default(),
            };
            draw(vec![Event::PointerMoved(pos), press(true), press(false)])
        };
        draw(vec![]);
        let (frame, _) = draw(vec![]);
        let blank = command == "最新の情報に更新";
        let pos = if blank {
            pos2(220., 175.)
        } else {
            locate(&frame, r"\\pc\資料").unwrap()
        };
        assert!(click(pos, PointerButton::Secondary).1.is_empty());
        draw(vec![]);
        let (menu, _) = draw(vec![]);
        assert_eq!(locate(&menu, "最新の情報に更新").is_some(), blank);
        let item = locate(&menu, command).unwrap();
        let (frame, out) = click(item, PointerButton::Primary);
        match command {
            "開く" => assert!(matches!(out.as_slice(), [Message::Navigate(p)] if *p==paths[1])),
            "パスをコピー" => {
                assert!(out.is_empty());
                assert!(
                    frame
                        .platform_output
                        .commands
                        .iter()
                        .any(|cmd| matches!(cmd,
                    egui::OutputCommand::CopyText(s) if s == r"\\pc\資料"))
                );
            }
            _ => assert!(matches!(out.as_slice(), [Message::Refresh])),
        }
    }
}

pub fn draw(
    ui: &mut Ui,
    app: &Explorer,
    p: Palette,
    r: Rect,
    status: Rect,
    out: &mut Vec<Message>,
) {
    ui.painter().rect_filled(r, 0, p.list);
    app.background.paint(ui, r);
    let tab = &app.tabs[app.active];
    let mut sub = child(ui, r.shrink2(vec2(16.0, 14.0)), "home");
    sub.spacing_mut().item_spacing = vec2(8.0, 7.0);
    ScrollArea::vertical()
        .id_salt(("home", tab.id))
        .auto_shrink([false, false])
        .show(&mut sub, |ui| {
            let prefs = &app.preferences;
            if prefs.hide_quick && prefs.hide_pc && prefs.hide_network && prefs.hide_recent {
                ui.label(tr("「設定」の「ホーム」で表示する項目を選べます。"));
            }
            if !prefs.hide_quick {
                let mut quick = Vec::new();
                for f in app.library.favorites.iter().filter(|f| f.pinned) {
                    quick.push(Tile {
                        name: sidebar::favorite_name(f, &app.places.0),
                        path: &f.path,
                        icon: '\u{e718}',
                        file: false,
                        capacity: None,
                    });
                }
                // サイドバーに固定の「ごみ箱」は置かず、ピン留めしていない場合もホームから開けるようにする。
                let bin = Path::new(fast_explorer::navigation::BIN);
                if !quick
                    .iter()
                    .any(|t| virtual_place(t.path) == Some(Virtual::RecycleBin))
                {
                    quick.push(Tile {
                        name: tr("ごみ箱"),
                        path: bin,
                        icon: '\u{e74d}',
                        file: false,
                        capacity: None,
                    });
                }
                for place in &app.places.0 {
                    if !quick.iter().any(|t| t.path == place.path) {
                        quick.push(Tile {
                            name: place_name(place),
                            path: &place.path,
                            icon: place_glyph(place),
                            file: false,
                            capacity: None,
                        });
                    }
                }
                // ピン留め・既知のフォルダーは履歴の件数に含めない。
                for path in app.recent_folders() {
                    if !quick.iter().any(|t| t.path == path) {
                        quick.push(Tile {
                            name: "",
                            path,
                            icon: '\u{e823}',
                            file: false,
                            capacity: None,
                        });
                    }
                }
                section(ui, p, tr("クイック アクセス"), quick, true, out);
            }
            for (network, title, icon) in [
                (false, "PC", '\u{eda2}'),
                (true, tr("ネットワークの場所"), '\u{e968}'),
            ] {
                if (network && prefs.hide_network) || (!network && prefs.hide_pc) {
                    continue;
                }
                let mut drives: Vec<_> = app
                    .places
                    .1
                    .iter()
                    .filter(|drive| drive.network == network)
                    .map(|place| Tile {
                        name: &place.label,
                        path: &place.path,
                        icon,
                        file: false,
                        capacity: place.capacity,
                    })
                    .collect();
                if network {
                    drives.insert(
                        0,
                        Tile {
                            name: tr("ネットワーク"),
                            path: Path::new(fast_explorer::navigation::NETWORK),
                            icon,
                            file: false,
                            capacity: None,
                        },
                    );
                }
                section(ui, p, title, drives, false, out);
            }
            if prefs.hide_recent {
                return;
            }
            let files = app
                .recent_files()
                .iter()
                .map(|path| Tile {
                    name: "",
                    path,
                    icon: '\u{e7c3}',
                    file: true,
                    capacity: None,
                })
                .collect();
            section(ui, p, tr("最近使用したファイル"), files, false, out);
        });
    let text = if tab.loading {
        tr("読み込み中…")
    } else if app.busy {
        tr("処理中…")
    } else if !app.note.is_empty() {
        &app.note
    } else {
        tab.error.as_deref().unwrap_or(tr("ホーム"))
    };
    label(ui, status.shrink2(vec2(12.0, 0.0)), text, p.text, 13.0);
}
