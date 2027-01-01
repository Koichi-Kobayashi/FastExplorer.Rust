//! 状態列。単独表示でも追加バッジ付きでも同じ同期画像と描画枠を使う。
use super::*;
use crate::{
    cloud::Status,
    overlay::{ICON_SIZE, ICON_STEP, Strip},
};

const SIZE: f32 = ICON_SIZE as f32 / 2.;
const STEP: f32 = ICON_STEP as f32 / 2.;

struct Slots {
    sync: Option<Rect>,
    custom: Option<Rect>,
    shared: Option<Rect>,
}

fn slots<T>(cell: Rect, scale: f32, zoom: f32, state: Status, strip: Option<&Strip<T>>) -> Slots {
    // 行高や列幅に端数があっても、画像の原点を物理ピクセルに合わせる。
    let snap = |v: f32| (v * scale).round() / scale;
    // WPF と同じく画像は一覧のズームに追随し、画像間の余白は 2 DIP のまま。
    // OS の DPI は物理ピクセルへの丸めだけに使う。狭い列でも先頭の画像は残す。
    let left = snap(cell.left() + 1.);
    let right = snap(cell.right());
    let size = snap(SIZE * zoom)
        .min(snap(cell.bottom()) - snap(cell.top()))
        .min(right - left);
    let step = size + snap(STEP - SIZE);
    let top = snap(cell.center().y - size / 2.);
    let area = |start: usize, count: usize| {
        rect(
            left + start as f32 * step,
            top,
            (count - 1) as f32 * step + size,
            size,
        )
    };
    let fits = |count| snap(area(0, count).right()) <= right;
    let has_sync = state.0 & 127 != 0;
    let shared = state.shared();
    // 狭い列では追加バッジを一括で省略する。同期画像は縮めずに残す。
    let strip =
        strip.filter(|s| has_sync && s.count > 0 && fits(1 + s.count + usize::from(shared)));
    let before = strip.is_some_and(|s| s.sync_last);
    let count = strip.map_or(0, |s| s.count);
    let next = usize::from(has_sync) + count;
    Slots {
        sync: has_sync.then(|| area(if before { count } else { 0 }, 1)),
        custom: strip.map(|s| area(usize::from(!before), s.count)),
        shared: (shared && fits(next + 1)).then(|| area(next, 1)),
    }
}

// 元の横長テクスチャには等倍の余白も入っている。拡縮時だけ画像ごとに参照する
// 領域 (UV) を分け、隣の画像と間隔がずれないようにする。描画命令は1回のまま。
fn strip_mesh(area: Rect, count: usize, id: egui::TextureId) -> egui::Mesh {
    let mut mesh = egui::Mesh::with_texture(id);
    mesh.reserve_vertices(count * 4);
    mesh.reserve_triangles(count * 2);
    let gaps = (count - 1) as f32;
    let width = gaps * STEP + SIZE;
    let size = area.height();
    let step = (area.width() - size) / gaps;
    for i in 0..count {
        let dest = rect(area.left() + i as f32 * step, area.top(), size, size);
        let uv = rect(i as f32 * STEP / width, 0., SIZE / width, 1.);
        mesh.add_rect_with_uv(dest, uv, Color::WHITE);
    }
    mesh
}

type Images<'a> = (
    Status,
    Option<egui::TextureId>,
    Option<&'a Strip<egui::TextureHandle>>,
);

// プロバイダーの追加バッジは共有以外の印にも使われる。翻訳されたラベル
// だけで種類を推測して消したり、Windows の共有フラグとまとめたりしない。
fn provider_tip(labels: &str) -> String {
    let source = tr("同期プロバイダーの追加情報");
    let mut tip = String::from(source);
    let mut seen = std::collections::HashSet::new();
    for label in labels.lines().map(str::trim).filter(|s| !s.is_empty()) {
        if seen.insert(label) {
            tip.push('\n');
            tip.push_str(label);
        }
    }
    tip
}

pub(super) fn draw(
    ui: &Ui,
    p: Palette,
    hovered_row: Option<Id>,
    cell: Rect,
    zoom: f32,
    (state, sync, strip): Images<'_>,
) {
    if state.0 == 0 {
        return;
    }
    if cell.width() <= 2. || cell.height() < 1. {
        return;
    }
    // 見出しは境界の両側に4 DIPずつ確保するが、行内にはつまみがない。
    // 境界まで1 DIPを残し、WPF既定の56 DIPでも3個を等倍で描画する。
    let cell = cell.expand2(vec2(3., 0.));
    let slots = slots(cell, ui.pixels_per_point(), zoom, state, strip);
    let image = |area: Rect, id, count: usize| {
        let painter = ui.painter_at(cell);
        if count == 1 || (area.height() == SIZE && area.width() == (count - 1) as f32 * STEP + SIZE)
        {
            painter.image(id, area, rect(0., 0., 1., 1.), Color::WHITE);
        } else {
            painter.add(strip_mesh(area, count, id));
        }
    };
    // ファイル行の判定を再利用し、ポインターのない行ではヒットテストも翻訳もしない。
    let tooltip = |area, name, tip: &str| {
        if let Some(id) = hovered_row
            && ui.rect_contains_pointer(area)
        {
            ui.interact(area, id.with(name), Sense::hover())
                .on_hover_text(tip);
        }
    };
    // 同期画像を含む場合は、合成した画像を一度だけ描く。単独の画像と同じ倍率にする。
    let combined = strip.filter(|s| s.includes_sync && slots.custom.is_some());
    if let (Some(strip), Some(main), Some(extra)) = (combined, slots.sync, slots.custom) {
        let area = main.union(extra);
        image(area, strip.image.id(), strip.count + 1);
        if hovered_row.is_some() {
            if let Some((_, tip)) = state.detail() {
                tooltip(main, "cloud-sync", tip);
            }
            if ui.rect_contains_pointer(extra) {
                tooltip(extra, "cloud-badges", &provider_tip(&strip.labels));
            }
        }
    } else if let Some(area) = slots.sync {
        if let Some(id) = sync {
            image(area, id, 1);
        }
        // 待機の種類を区別する記号と、Windows に画像がない場合の代替表示。
        if (sync.is_none() || hovered_row.is_some())
            && let Some((ch, tip)) = state.detail()
        {
            if sync.is_none() {
                let color = match state.0 & 127 {
                    2 | 3 => Color::from_rgb(32, 155, 79),
                    7 => Color::from_rgb(218, 64, 52),
                    8 => Color::from_rgb(208, 134, 14),
                    124..=127 => p.muted,
                    _ => p.accent,
                };
                glyph(ui, area, ch, color, 15. * area.height() / SIZE);
            }
            tooltip(area, "cloud-sync", tip);
        }
        if let (Some(area), Some(strip)) = (slots.custom, strip) {
            image(area, strip.image.id(), strip.count);
            if hovered_row.is_some() && ui.rect_contains_pointer(area) {
                tooltip(area, "cloud-badges", &provider_tip(&strip.labels));
            }
        }
    }
    if let Some(area) = slots.shared {
        glyph(ui, area, '\u{e716}', p.muted, 15. * area.height() / SIZE);
        if hovered_row.is_some() {
            tooltip(area, "cloud-shared", tr("Windowsで共有中"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_status_column_fits_three_badges_between_header_dividers() {
        let layout = Layout::default().for_cloud(true);
        for start in [0., 0.25, 0.5, 0.75] {
            let row = rect(start, 0., 960., 22.);
            let columns = Columns::new(row, 13., layout, Default::default(), false);
            assert_eq!(columns.width[Column::Cloud as usize], 56.);
            let cell = columns.cell(row, Column::Cloud).expand2(vec2(3., 0.));
            for scale in [1., 1.25, 1.5, 2.] {
                for sync_last in [false, true] {
                    let strip = Strip {
                        image: (),
                        count: 1,
                        labels: String::new(),
                        sync_last,
                        includes_sync: true,
                    };
                    let shown = slots(cell, scale, 1., Status(130), Some(&strip));
                    let main = shown.sync.unwrap();
                    let extra = shown.custom.unwrap();
                    let shared = shown.shared.unwrap();
                    assert_eq!(main.left() > extra.left(), sync_last);
                    assert!(main.union(extra).right() < shared.left());
                    for image in [main, extra, shared] {
                        assert!((image.width() - 16.).abs() < 0.001);
                        assert!(cell.expand(0.51).contains_rect(image));
                    }
                }
            }
        }
    }

    #[test]
    fn provider_badges_and_windows_sharing_have_independent_hovers() {
        let strip = Strip {
            image: (),
            count: 1,
            labels: "共有中\n共有中".into(),
            sync_last: false,
            includes_sync: true,
        };
        assert_eq!(
            provider_tip(&strip.labels),
            "同期プロバイダーの追加情報\n共有中"
        );
        for windows_share in [true, false] {
            for provider in [true, false] {
                let state = Status(if windows_share { 130 } else { 2 });
                let shown = slots(
                    rect(0., 0., 60., 22.),
                    1.,
                    1.,
                    state,
                    provider.then_some(&strip),
                );
                assert_eq!(shown.shared.is_some(), windows_share);
                assert_eq!(shown.custom.is_some(), provider);
                assert_eq!(shown.sync.unwrap().width(), 16.);
                if let (Some(custom), Some(shared)) = (shown.custom, shown.shared) {
                    assert!(custom.right() < shared.left());
                }
            }
        }
    }

    #[test]
    fn dpi_and_list_zoom_independently_place_and_hide_badges() {
        // 実際の OneDrive や画像取得を使わず、同じ同期画像を先頭・末尾の両方で確認。
        for scale in [1_f32, 1.25, 1.5, 2.] {
            for zoom in [0.75_f32, 1., 1.1, 1.5, 2.] {
                let side = (16. * zoom * scale).round() / scale;
                let gap = (2. * scale).round() / scale;
                let step = side + gap;
                let cell = rect(10.4, 31.7, 180., (20. * zoom).round());
                let plain = slots::<()>(cell, scale, zoom, Status(2), None)
                    .sync
                    .unwrap();
                let near = |a: f32, b: f32| assert!((a - b).abs() < 0.001, "{a} != {b}");
                near(plain.height(), side);
                near(plain.width(), side);
                assert!((plain.center().y - cell.center().y).abs() * scale <= 0.501);
                for sync_last in [false, true] {
                    let strip = Strip {
                        image: (),
                        count: 2,
                        labels: String::new(),
                        sync_last,
                        includes_sync: true,
                    };
                    let layout = |cell| slots(cell, scale, zoom, Status(130), Some(&strip));
                    let wide = layout(cell);
                    let sync = wide.sync.unwrap();
                    let custom = wide.custom.unwrap();
                    let shared = wide.shared.unwrap();
                    near(
                        sync.left(),
                        plain.left() + if sync_last { 2. * step } else { 0. },
                    );
                    near(
                        custom.left(),
                        plain.left() + if sync_last { 0. } else { step },
                    );
                    near(shared.left(), plain.left() + 3. * step);
                    for slot in [sync, custom, shared] {
                        near(slot.top(), plain.top());
                        near(slot.bottom(), plain.bottom());
                        near(slot.left() * scale, (slot.left() * scale).round());
                        assert!(cell.contains_rect(slot));
                    }
                    // 同じテクスチャの3枚が正方形で描画され、共有マークと重ならない。
                    let mesh = strip_mesh(sync.union(custom), 3, egui::TextureId::default());
                    assert_eq!(mesh.vertices.len(), 12);
                    for (i, quad) in mesh.vertices.as_chunks::<4>().0.iter().enumerate() {
                        near(quad[0].pos.x, plain.left() + i as f32 * step);
                        near(quad[3].pos.x - quad[0].pos.x, side);
                        near(quad[0].uv.x, i as f32 * 18. / 52.);
                        near(quad[3].uv.x - quad[0].uv.x, 16. / 52.);
                    }
                    near(shared.left() - mesh.vertices[11].pos.x, gap);
                    // 1物理ピクセル不足すると追加群だけを隠し、共有と同期を残す。
                    let pair = layout(cell.with_max_x(shared.right() - 1. / scale));
                    assert_eq!(pair.sync, Some(plain));
                    assert!(pair.custom.is_none());
                    near(pair.shared.unwrap().left(), plain.left() + step);
                    let single = layout(cell.with_max_x(plain.right() + 1.));
                    assert_eq!(single.sync, Some(plain));
                    assert!(single.custom.is_none() && single.shared.is_none());
                }
            }
        }
    }

    #[test]
    fn sharing_never_resizes_or_moves_the_sync_image() {
        let mut strip = Strip {
            image: (),
            count: 1,
            labels: String::new(),
            sync_last: false,
            includes_sync: true,
        };
        for scale in [1., 1.25, 1.5, 2.] {
            let cell = rect(10.4, 0., 56., 23.);
            for code in 1..=10 {
                let state = Status(code);
                let plain = slots::<()>(cell, scale, 1., state, None).sync.unwrap();
                let with_badges = slots(cell, scale, 1., Status(code | 128), Some(&strip));
                assert_eq!(with_badges.sync, Some(plain));
                for edge in [plain.left(), plain.top()] {
                    assert!(((edge * scale).round() - edge * scale).abs() < 0.001);
                }
                assert_eq!((plain.size() * scale).round(), vec2(SIZE, SIZE) * scale);
                let custom = with_badges.custom.unwrap();
                assert!(plain.right() < custom.left());
                assert!(custom.right() < with_badges.shared.unwrap().left());
                let narrow = slots(rect(10.4, 0., 30., 23.), scale, 1., state, Some(&strip));
                assert_eq!(narrow.sync, Some(plain));
                assert!(narrow.custom.is_none());
            }
            assert_eq!(
                slots::<()>(cell, scale, 1., Status(128), None).shared,
                slots::<()>(cell, scale, 1., Status(2), None).sync
            );
        }
        strip.sync_last = true;
        let reversed = slots(rect(0., 0., 56., 23.), 1., 1., Status(2), Some(&strip));
        assert!(reversed.custom.unwrap().right() < reversed.sync.unwrap().left());
        let compact = slots(rect(0., 0., 56., 15.), 1., 1., Status(130), Some(&strip));
        for slot in [compact.sync, compact.custom, compact.shared] {
            assert_eq!(slot.unwrap().height(), 15.);
        }
    }
}
