//! ホームは取得済みの情報だけを表示する。描画のたびに共有フォルダーなどへ接続しない。
use super::*;

struct Tile<'a> {
    name: &'a str,
    path: &'a Path,
    icon: char,
    file: bool,
}

fn section(ui: &mut Ui, p: Palette, title: &str, items: Vec<Tile<'_>>, out: &mut Vec<Message>) {
    egui::CollapsingHeader::new(egui::RichText::new(title).size(15.0).strong())
        .default_open(true)
        .show(ui, |ui| {
            if items.is_empty() {
                ui.weak("項目はありません");
                return;
            }
            let columns = (ui.available_width() / 242.0).floor().max(1.0) as usize;
            let width = ((ui.available_width() + 8.0) / columns as f32) - 8.0;
            for row in items.chunks(columns) {
                ui.horizontal(|ui| {
                    for item in row {
                        let (_, r) = ui.allocate_space(vec2(width, 54.0));
                        if !ui.is_rect_visible(r) {
                            continue;
                        }
                        let response =
                            hit(ui, r, ui.scope_id().with((title, item.path)), item.name)
                                .on_hover_text(item.path.display().to_string());
                        ui.painter().rect_filled(
                            r,
                            6,
                            if response.hovered() {
                                p.hover
                            } else {
                                p.window
                            },
                        );
                        glyph(
                            ui,
                            rect(r.left() + 3.0, r.top(), 42.0, 54.0),
                            item.icon,
                            p.accent,
                            21.0,
                        );
                        let name = if item.name.is_empty() {
                            item.path
                                .file_name()
                                .unwrap_or(item.path.as_os_str())
                                .to_string_lossy()
                        } else {
                            item.name.into()
                        };
                        label(
                            ui,
                            rect(r.left() + 48.0, r.top() + 5.0, width - 56.0, 23.0),
                            &name,
                            p.text,
                            14.0,
                        );
                        let parent = item.path.parent().unwrap_or(item.path);
                        label(
                            ui,
                            rect(r.left() + 48.0, r.top() + 27.0, width - 56.0, 21.0),
                            &parent.to_string_lossy(),
                            p.muted,
                            12.0,
                        );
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
    let tab = &app.tabs[app.active];
    let mut sub = child(ui, r.shrink2(vec2(16.0, 14.0)), "home");
    sub.spacing_mut().item_spacing = vec2(8.0, 7.0);
    ScrollArea::vertical()
        .id_salt(("home", tab.id))
        .auto_shrink([false, false])
        .show(&mut sub, |ui| {
            let mut quick = Vec::new();
            for f in app.library.favorites.iter().filter(|f| f.pinned) {
                quick.push(Tile {
                    name: &f.name,
                    path: &f.path,
                    icon: '\u{e718}',
                    file: false,
                });
            }
            for place in &app.places.0 {
                if !quick.iter().any(|t| t.path == place.path) {
                    quick.push(Tile {
                        name: &place.label,
                        path: &place.path,
                        icon: '\u{e8b7}',
                        file: false,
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
                    });
                }
            }
            section(ui, p, "クイック アクセス", quick, out);
            for (network, title, icon) in [
                (false, "PC", '\u{eda2}'),
                (true, "ネットワークの場所", '\u{e968}'),
            ] {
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
                    })
                    .collect();
                section(ui, p, title, drives, out);
            }
            let files = app
                .recent_files
                .iter()
                .map(|path| Tile {
                    name: "",
                    path,
                    icon: '\u{e7c3}',
                    file: true,
                })
                .collect();
            section(ui, p, "最近使用したファイル", files, out);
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
