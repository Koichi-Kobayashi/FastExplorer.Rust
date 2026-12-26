//! ホームは取得済みの情報だけを表示する。描画のたびに共有フォルダーなどへ接続しない。
use super::*;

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
                ui.weak("項目はありません");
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
                        let response =
                            hit(ui, r, ui.scope_id().with((title, item.path)), item.name)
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
                                    "空き {} / {}",
                                    status_size(free.into()),
                                    status_size(total.into())
                                )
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
                ui.label("「設定」の「ホーム」で表示する項目を選べます。");
            }
            if !prefs.hide_quick {
                let mut quick = Vec::new();
                for f in app.library.favorites.iter().filter(|f| f.pinned) {
                    quick.push(Tile {
                        name: &f.name,
                        path: &f.path,
                        icon: '\u{e718}',
                        file: false,
                        capacity: None,
                    });
                }
                for place in &app.places.0 {
                    if !quick.iter().any(|t| t.path == place.path) {
                        quick.push(Tile {
                            name: &place.label,
                            path: &place.path,
                            icon: place_glyph(place),
                            file: false,
                            capacity: None,
                        });
                    }
                }
                for path in &app.library.folders {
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
                section(ui, p, "クイック アクセス", quick, true, out);
            }
            for (network, title, icon) in [
                (false, "PC", '\u{eda2}'),
                (true, "ネットワークの場所", '\u{e968}'),
            ] {
                if (network && prefs.hide_network) || (!network && prefs.hide_pc) {
                    continue;
                }
                let drives = app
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
                section(ui, p, title, drives, false, out);
            }
            if prefs.hide_recent {
                return;
            }
            let files = app
                .recent_files
                .iter()
                .map(|path| Tile {
                    name: "",
                    path,
                    icon: '\u{e7c3}',
                    file: true,
                    capacity: None,
                })
                .collect();
            section(ui, p, "最近使用したファイル", files, false, out);
        });
    let text = if tab.loading {
        "読み込み中…"
    } else if app.busy {
        "処理中…"
    } else if !app.note.is_empty() {
        &app.note
    } else {
        tab.error.as_deref().unwrap_or("ホーム")
    };
    label(ui, status.shrink2(vec2(12.0, 0.0)), text, p.text, 13.0);
}
