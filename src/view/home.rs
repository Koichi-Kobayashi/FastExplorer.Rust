//! ホームは取得済みの情報だけを表示する。描画のたびに共有フォルダーなどへ接続しない。
use super::*;
use crate::network::Row as NetworkRow;
use fast_explorer::navigation::{Virtual, virtual_place};
use fast_explorer::shell::{NetworkCategory, NetworkItem};

struct Tile<'a> {
    name: &'a str,
    path: &'a Path,
    icon: char,
    file: bool,
    capacity: Option<(u64, u64)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Quick,
    Pc,
    Network,
    Recent,
}

fn section(
    ui: &mut Ui,
    app: &Explorer,
    p: Palette,
    kind: Section,
    items: Vec<Tile<'_>>,
    out: &mut Vec<Message>,
) {
    let title = match kind {
        Section::Quick => tr("クイック アクセス"),
        Section::Pc => "PC",
        Section::Network => tr("ネットワークの場所"),
        Section::Recent => tr("最近使用したファイル"),
    };
    let quick = kind == Section::Quick;
    egui::CollapsingHeader::new(egui::RichText::new(title).size(15.0).strong())
        .default_open(true)
        .show(ui, |ui| {
            if kind == Section::Network {
                // ネットワーク入口はドライブの割り当てがなくても常に1件ある。
                ui.horizontal_wrapped(|ui| {
                    if items.len() == 1 {
                        ui.weak(tr("割り当て済みのネットワークドライブはありません"));
                    }
                    if ui
                        .small_button(tr("ホームに表示しない"))
                        .on_hover_text(tr("「設定」の「ホーム」で表示する項目を選べます。"))
                        .clicked()
                    {
                        let mut prefs = app.preferences;
                        prefs.hide_network = true;
                        out.push(Message::Preferences(prefs, app.background.design()));
                    }
                });
            }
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
                        let mut response = hit(
                            ui,
                            r,
                            ui.scope_id().with((title, item.path.as_os_str())),
                            item.name,
                        );
                        if kind == Section::Pc && item.capacity.is_none() {
                            response = response.on_hover_text(format!(
                                "{}\n{}",
                                item.path.display(),
                                tr("このドライブの空き領域を取得できません。")
                            ));
                        } else {
                            response = response.on_hover_text(item.path.display().to_string());
                        }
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
                                tr("コンピューター、機器、共有フォルダー").into()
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
    if let Some(note) = browser.activation_status() {
        ui.label(note);
    }
    let Some((rows, error)) = browser.poll() else {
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
    } else if rows.is_empty() {
        ui.label(tr("利用できるネットワーク項目がありません。"));
    }
    network_rows(ui, rows, out);
}

fn network_open(item: &NetworkItem) -> Message {
    if item.is_device() {
        Message::OpenNetworkDevice(Box::new(item.clone()))
    } else {
        Message::Navigate(item.path.clone())
    }
}

fn network_info(kind: NetworkCategory) -> (&'static str, char) {
    match kind {
        NetworkCategory::Computer => ("コンピューター", '\u{e7f4}'),
        NetworkCategory::Scanner => ("スキャナー", '\u{e8fe}'),
        NetworkCategory::Printer => ("プリンター", '\u{e749}'),
        NetworkCategory::Other => ("その他のデバイス", '\u{e772}'),
        NetworkCategory::Multifunction => ("多機能デバイス", '\u{e749}'),
        NetworkCategory::Share => ("共有フォルダー", '\u{e8b7}'),
    }
}

fn network_rows(ui: &mut Ui, rows: &[NetworkRow], out: &mut Vec<Message>) {
    // 先に背景を登録し、行の上では行のメニューだけを開く。
    let space = ui.interact(
        ui.available_rect_before_wrap(),
        ui.scope_id().with("network-space"),
        Sense::click(),
    );
    // 見出しの範囲だけを二分探索する。スクロール時に全機器を複製・走査しない。
    let groups = ui.scope_id().with("network-groups");
    let mut hidden = Vec::new();
    let mut visible = rows.len();
    let mut first = 0;
    while let Some(NetworkRow::Heading(kind)) = rows.get(first) {
        let end = rows.partition_point(|row| row.category() <= *kind);
        if ui.data(|d| d.get_temp::<bool>(groups.with(kind)).unwrap_or_default()) {
            let count = end - first - 1;
            hidden.push((first, count));
            visible -= count;
        }
        first = end;
    }
    ScrollArea::vertical().show_rows(ui, 32., visible, |ui, range| {
        for mut index in range {
            for &(heading, count) in &hidden {
                if index > heading {
                    index += count;
                }
            }
            let (_, r) = ui.allocate_space(vec2(ui.available_width(), 32.));
            let item = match &rows[index] {
                NetworkRow::Heading(kind) => {
                    let id = groups.with(kind);
                    let folded = hidden.iter().any(|&(heading, _)| heading == index);
                    let title = tr(network_info(*kind).0);
                    let header = hit(ui, r, id, title);
                    if header.clicked() {
                        ui.data_mut(|d| d.insert_temp(id, !folded));
                        ui.ctx().request_repaint();
                    }
                    if header.hovered() {
                        ui.painter()
                            .rect_filled(r, 5, ui.visuals().widgets.hovered.weak_bg_fill);
                    }
                    glyph(
                        ui,
                        r.with_max_x(r.left() + 24.),
                        if folded { '\u{e76c}' } else { '\u{e70d}' },
                        ui.visuals().text_color(),
                        11.,
                    );
                    label(
                        ui,
                        r.with_min_x(r.left() + 26.),
                        title,
                        ui.visuals().hyperlink_color,
                        15.,
                    );
                    continue;
                }
                NetworkRow::Entry(item) => item,
            };
            let path = &item.path;
            let b = hit(
                ui,
                r,
                ui.scope_id().with(("entry", path.as_os_str())),
                &item.name,
            )
            .on_hover_text(path.to_string_lossy().as_ref());
            let style = ui.style().interact(&b);
            ui.painter().rect_filled(r, 5, style.weak_bg_fill);
            glyph(
                ui,
                r.with_max_x(r.left() + 36.),
                network_info(item.category).1,
                ui.visuals().hyperlink_color,
                17.,
            );
            label(
                ui,
                r.with_min_x(r.left() + 38.),
                &item.name,
                style.text_color(),
                14.,
            );
            if b.clicked() {
                out.push(network_open(item));
            }
            if b.middle_clicked() && !item.is_device() {
                out.push(Message::OpenInTab(path.clone()));
            }
            b.context_menu(|ui| {
                if ui.button(tr("開く")).clicked() {
                    out.push(network_open(item));
                    ui.close();
                }
                if ui.button(tr("パスをコピー")).clicked() {
                    ui.ctx().copy_text(path.to_string_lossy().into_owned());
                    ui.close();
                }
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
    let share = NetworkItem {
        name: "資料".into(),
        path: r"\\pc\資料".into(),
        category: NetworkCategory::Share,
    };
    let device = NetworkItem {
        name: "印刷機".into(),
        path: "uuid:printer".into(),
        category: NetworkCategory::Printer,
    };
    for command in [
        "開く",
        "パスをコピー",
        "最新の情報に更新",
        "機器を開く",
        "機器をコピー",
        "中クリック",
        "機器の中クリック",
        "機器のクリック",
        "機器の折りたたみ",
    ] {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let is_device = command.starts_with("機器");
        let rows = if is_device {
            vec![
                NetworkRow::Heading(device.category),
                NetworkRow::Entry(device.clone()),
            ]
        } else {
            vec![NetworkRow::Entry(share.clone())]
        };
        let draw = |events| {
            let mut out = vec![];
            let input = egui::RawInput {
                screen_rect: Some(rect(0., 0., 540., 380.)),
                events,
                ..Default::default()
            };
            let mut frame = ctx.run_ui(input, |ui| network_rows(ui, &rows, &mut out));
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
        } else if is_device {
            assert!(locate(&frame, "プリンター").is_some());
            locate(&frame, "印刷機").unwrap()
        } else {
            locate(&frame, "資料").unwrap()
        };
        if command == "機器の折りたたみ" {
            let toggle = locate(&frame, "プリンター").unwrap();
            assert!(click(toggle, PointerButton::Primary).1.is_empty());
            let (folded, _) = draw(vec![]);
            assert!(locate(&folded, "印刷機").is_none());
            assert!(click(toggle, PointerButton::Primary).1.is_empty());
            let (expanded, _) = draw(vec![]);
            assert!(locate(&expanded, "印刷機").is_some());
            continue;
        }
        if command.ends_with("中クリック") {
            let out = click(pos, PointerButton::Middle).1;
            if is_device {
                assert!(out.is_empty());
            } else {
                assert!(matches!(out.as_slice(), [Message::OpenInTab(p)] if *p == share.path));
            }
            continue;
        }
        if command == "機器のクリック" {
            assert!(
                matches!(click(pos, PointerButton::Primary).1.as_slice(), [Message::OpenNetworkDevice(i)] if **i == device)
            );
            continue;
        }
        assert!(click(pos, PointerButton::Secondary).1.is_empty());
        draw(vec![]);
        let (menu, _) = draw(vec![]);
        assert_eq!(locate(&menu, "最新の情報に更新").is_some(), blank);
        let item = locate(
            &menu,
            match command {
                "機器を開く" => "開く",
                "機器をコピー" => "パスをコピー",
                _ => command,
            },
        )
        .unwrap();
        let (frame, out) = click(item, PointerButton::Primary);
        match command {
            "開く" => assert!(matches!(out.as_slice(), [Message::Navigate(p)] if *p==share.path)),
            "機器を開く" => {
                assert!(matches!(out.as_slice(), [Message::OpenNetworkDevice(i)] if **i == device))
            }
            "パスをコピー" | "機器をコピー" => {
                assert!(out.is_empty());
                assert!(
                    frame
                        .platform_output
                        .commands
                        .iter()
                        .any(|cmd| matches!(cmd,
                    egui::OutputCommand::CopyText(s) if s == if is_device { "uuid:printer" } else { r"\\pc\資料" }))
                );
            }
            _ => assert!(matches!(out.as_slice(), [Message::Refresh])),
        }
    }
}

fn quick(app: &Explorer) -> Vec<Tile<'_>> {
    quick_tiles(app, app.recent_folders())
}

fn same_location(left: &Path, right: &Path) -> bool {
    match virtual_place(left) {
        Some(Virtual::Tag) => {
            fast_explorer::navigation::tag_key(left) == fast_explorer::navigation::tag_key(right)
        }
        Some(kind @ (Virtual::Network | Virtual::RecycleBin)) => virtual_place(right) == Some(kind),
        _ => sidebar::same_folder(left, right),
    }
}

fn quick_tiles<'a>(app: &'a Explorer, recent: &'a [PathBuf]) -> Vec<Tile<'a>> {
    let mut tiles = Vec::<Tile<'_>>::new();
    let mut pins = Vec::<Tile<'_>>::new();
    // WPF の ReadPinnedFolders と同じ6種類＋ごみ箱は登録順に表示。
    // お気に入りから削除された標準フォルダーを勝手に戻さない。
    for f in &app.library.favorites {
        let bin = virtual_place(&f.path) == Some(Virtual::RecycleBin);
        let place = app
            .places
            .0
            .iter()
            .find(|p| sidebar::same_folder(&p.path, &f.path));
        let standard = bin
            || place.is_some_and(|p| {
                !p.cloud
                    && matches!(
                        p.label.as_str(),
                        "デスクトップ"
                            | "ダウンロード"
                            | "ドキュメント"
                            | "ピクチャ"
                            | "ミュージック"
                            | "ビデオ"
                    )
            });
        if !standard && !f.pinned {
            continue;
        }
        // 従来の Rust 版で明示的にピン留めした場所も、標準項目の後ろに残す。
        let target = if standard { &mut tiles } else { &mut pins };
        if target.iter().any(|t| same_location(t.path, &f.path)) {
            continue;
        }
        target.push(Tile {
            name: sidebar::favorite_name(f, &app.places.0),
            path: &f.path,
            icon: if bin {
                '\u{e74d}'
            } else {
                place.map_or('\u{e718}', place_glyph)
            },
            file: false,
            capacity: None,
        });
    }
    tiles.extend(pins);
    for path in recent {
        if !tiles.iter().any(|t| same_location(t.path, path)) {
            let name = match virtual_place(path) {
                Some(Virtual::RecycleBin) => tr("ごみ箱"),
                Some(Virtual::Network) => tr("ネットワーク"),
                _ => app
                    .places
                    .0
                    .iter()
                    .find(|p| sidebar::same_folder(&p.path, path))
                    .map_or("", place_name),
            };
            tiles.push(Tile {
                name,
                path,
                icon: '\u{e823}',
                file: false,
                capacity: None,
            });
        }
    }
    tiles
}

fn drives(app: &Explorer, network: bool) -> Vec<Tile<'_>> {
    let mut tiles = Vec::new();
    let icon = if network { '\u{e968}' } else { '\u{eda2}' };
    if network {
        tiles.push(Tile {
            name: tr("ネットワーク"),
            path: Path::new(fast_explorer::navigation::NETWORK),
            icon,
            file: false,
            capacity: None,
        });
    }
    for drive in app.places.1.iter().filter(|drive| drive.network == network) {
        tiles.push(Tile {
            name: &drive.label,
            path: &drive.path,
            icon,
            file: false,
            // 取得できなかった容量を「0バイト」として表示したり0で割ったりしない。
            capacity: drive
                .capacity
                .filter(|&(free, total)| !network && total != 0 && free <= total),
        });
    }
    tiles
}

#[test]
fn quick_access_uses_registered_names_without_duplicate_standard_paths() {
    use crate::library::{Favorite, Library};
    use fast_explorer::shell::Place;
    let mut app = Explorer::create(None);
    let place = |label: &str, path: &str| Place {
        label: label.into(),
        path: path.into(),
        cloud: false,
        capacity: None,
        network: false,
    };
    app.places = std::sync::Arc::new((
        vec![
            place("ダウンロード", r"C:\User\Downloads"),
            place("デスクトップ", r"C:\User\Desktop"),
            place("ユーザーフォルダー", r"C:\User"),
        ],
        vec![],
    ));
    let mut standard = Favorite::new(Path::new(r"c:/user/downloads/"));
    standard.name = "受信箱".into();
    let mut pin = Favorite::new(Path::new(r"D:\資料"));
    pin.pinned = true;
    let mut duplicate = Favorite::new(Path::new(r"d:/資料/"));
    duplicate.pinned = true;
    app.library = std::sync::Arc::new(Library {
        favorites: vec![
            pin,
            standard,
            Favorite::new(Path::new("SHELL:RecycleBinFolder")),
            duplicate,
            Favorite::new(Path::new(r"D:\未固定")),
            Favorite::new(Path::new(r"C:\User")),
        ],
        ..Default::default()
    });
    let recent = [
        PathBuf::from(r"C:\User\Downloads"),
        PathBuf::from("shell:RecycleBinFolder"),
        PathBuf::from(r"D:\資料"),
        PathBuf::from(r"D:\最近"),
    ];
    let tiles = quick_tiles(&app, &recent);
    assert_eq!(tiles.len(), 4);
    assert_eq!(tiles[0].name, "受信箱");
    assert_eq!(virtual_place(tiles[1].path), Some(Virtual::RecycleBin));
    assert_eq!(tiles[2].path, Path::new(r"D:\資料"));
    assert_eq!(tiles[3].path, Path::new(r"D:\最近"));
    app.library = Default::default();
    assert!(quick(&app).is_empty());
    assert!(!same_location(
        Path::new("tag:仕事/資料"),
        Path::new(r"tag:仕事\資料")
    ));
}

#[test]
fn home_drives_separate_network_and_unknown_capacity_and_hide_only_that_section() {
    use fast_explorer::shell::Place;
    let mut app = Explorer::create(None);
    let drive = |name: &str, network, capacity| Place {
        label: name.into(),
        path: PathBuf::from(format!(r"{name}\")),
        cloud: false,
        network,
        capacity,
    };
    app.places = std::sync::Arc::new((
        vec![],
        vec![
            drive("C:", false, Some((20, 100))),
            drive("D:", false, None),
            drive("E:", false, Some((0, 0))),
            drive("F:", false, Some((99, 1))),
            drive("Z:", true, None),
        ],
    ));
    assert_eq!(
        drives(&app, false)
            .iter()
            .map(|d| d.capacity)
            .collect::<Vec<_>>(),
        [Some((20, 100)), None, None, None]
    );
    assert_eq!(drives(&app, true).len(), 2);
    std::sync::Arc::get_mut(&mut app.places).unwrap().1.pop();
    let ctx = egui::Context::default();
    crate::view::install_fonts(&ctx);
    let draw = |events| {
        let mut out = Vec::new();
        let mut frame = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(rect(0., 0., 800., 520.)),
                events,
                ..Default::default()
            },
            |ui| {
                section(
                    ui,
                    &app,
                    Palette::new(false),
                    Section::Network,
                    drives(&app, true),
                    &mut out,
                );
            },
        );
        frame.textures_delta.clear();
        (frame, out)
    };
    draw(vec![]);
    let (frame, _) = draw(vec![]);
    let locate = |label: &str| {
        frame.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text() == label => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
    };
    assert!(locate("割り当て済みのネットワークドライブはありません").is_some());
    let pos = locate("ホームに表示しない").unwrap();
    let press = |pressed| egui::Event::PointerButton {
        pos,
        pressed,
        button: egui::PointerButton::Primary,
        modifiers: Default::default(),
    };
    draw(vec![egui::Event::PointerMoved(pos)]);
    draw(vec![press(true)]);
    let (_, messages) = draw(vec![press(false)]);
    let mut expected = app.preferences;
    expected.hide_network = true;
    assert!(
        matches!(messages.as_slice(), [Message::Preferences(p, d)]
        if *p == expected && *d == app.background.design()),
        "click={pos:?}, commands={}",
        messages.len()
    );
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
                section(ui, app, p, Section::Quick, quick(app), out);
            }
            if !prefs.hide_pc {
                section(ui, app, p, Section::Pc, drives(app, false), out);
            }
            if !prefs.hide_network {
                section(ui, app, p, Section::Network, drives(app, true), out);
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
            section(ui, app, p, Section::Recent, files, out);
        });
    if super::transfer_status(ui, app, p, status) {
        return;
    }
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
