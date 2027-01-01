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
    custom_count: usize,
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
    // 同期と Windows の共有を優先し、追加分は元の順で収まる枚数だけ描く。
    // DIP の端数で最後の1枚が消えないよう、残り幅と間隔は物理ピクセルで割る。
    let strip = strip.filter(|_| has_sync);
    let count = strip.map_or(0, |s| {
        let remaining = ((right - left - size) * scale).round();
        let capacity = (remaining / (step * scale).round()) as usize;
        s.count.min(capacity.saturating_sub(usize::from(shared)))
    });
    let before = strip.is_some_and(|s| s.sync_last);
    let next = usize::from(has_sync) + count;
    Slots {
        sync: has_sync.then(|| area(if before { count } else { 0 }, 1)),
        custom: (count > 0).then(|| area(usize::from(!before), count)),
        custom_count: count,
        shared: (shared && fits(next + 1)).then(|| area(next, 1)),
    }
}

// 横長の元画像は列幅が変わっても作り直さず、参照する領域 (UV) だけを変える。
// 同期が末尾にある場合は省略するバッジを飛び越えて、必ず元画像の最後を使う。
fn strip_mesh<T>(
    area: Rect,
    custom_count: usize,
    strip: &Strip<T>,
    id: egui::TextureId,
) -> egui::Mesh {
    let mut mesh = egui::Mesh::with_texture(id);
    let count = custom_count + usize::from(strip.includes_sync);
    let total = strip.count + usize::from(strip.includes_sync);
    let sync_last = strip.includes_sync && strip.sync_last && count < total;
    let width = (total - 1) as f32 * STEP + SIZE;
    let visible_width = (count - 1) as f32 * STEP + SIZE;
    // 等倍かつ画像が連続している場合は余白ごと1枚のまま描画できる。
    if count == 1 || (!sync_last && area.height() == SIZE && area.width() == visible_width) {
        mesh.add_rect_with_uv(area, rect(0., 0., visible_width / width, 1.), Color::WHITE);
        return mesh;
    }
    mesh.reserve_vertices(count * 4);
    mesh.reserve_triangles(count * 2);
    let gaps = (count - 1) as f32;
    let size = area.height();
    let step = (area.width() - size) / gaps;
    for i in 0..count {
        let dest = rect(area.left() + i as f32 * step, area.top(), size, size);
        let src = if sync_last && i + 1 == count {
            total - 1
        } else {
            i
        };
        let uv = rect(src as f32 * STEP / width, 0., SIZE / width, 1.);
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

// 列を狭めて追加の印や共有が見えなくても、同期画像にマウスを置けば確認できる。
// 追加の印が1つでも見えるときは従来どおりその印に全件分の説明を付ける。
fn sync_tip<T>(tip: &str, state: Status, strip: Option<&Strip<T>>, slots: &Slots) -> String {
    let mut text = tip.to_owned();
    if slots.custom.is_none()
        && let Some(strip) = strip
        && !strip.labels.trim().is_empty()
    {
        text.push('\n');
        text.push_str(&provider_tip(&strip.labels));
    }
    if state.shared() && slots.shared.is_none() {
        text.push('\n');
        text.push_str(tr("Windowsで共有中"));
    }
    text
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
    let image = |area: Rect, strip: &Strip<egui::TextureHandle>| {
        ui.painter_at(cell).add(strip_mesh(
            area,
            slots.custom_count,
            strip,
            strip.image.id(),
        ));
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
        image(area, strip);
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
            ui.painter_at(cell)
                .image(id, area, rect(0., 0., 1., 1.), Color::WHITE);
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
            if hovered_row.is_some() && ui.rect_contains_pointer(area) {
                tooltip(area, "cloud-sync", &sync_tip(tip, state, strip, &slots));
            }
        }
        if let (Some(area), Some(strip)) = (slots.custom, strip) {
            image(area, strip);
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
    fn hidden_badges_keep_their_source_in_the_sync_tooltip() {
        let strip = Strip {
            image: (),
            count: 2,
            labels: "共有中\n組織".into(),
            sync_last: true,
            includes_sync: false,
        };
        let state = Status(6 | 128);
        let tip = |width| {
            let slots = slots(rect(0., 0., width, 22.), 1., 1., state, Some(&strip));
            sync_tip(state.detail().unwrap().1, state, Some(&strip), &slots)
        };
        assert_eq!(
            tip(18.),
            "同期中\n同期プロバイダーの追加情報\n共有中\n組織\nWindowsで共有中"
        );
        assert_eq!(tip(36.), "同期中\n同期プロバイダーの追加情報\n共有中\n組織");
        assert_eq!(tip(54.), "同期中");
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
                    let mesh = strip_mesh(
                        sync.union(custom),
                        wide.custom_count,
                        &strip,
                        egui::TextureId::default(),
                    );
                    if mesh.vertices.len() == 4 {
                        near(side, 16.);
                        near(gap, 2.);
                        near(mesh.vertices[3].uv.x, 1.);
                    } else {
                        assert_eq!(mesh.vertices.len(), 12);
                        for (i, quad) in mesh.vertices.as_chunks::<4>().0.iter().enumerate() {
                            near(quad[0].pos.x, plain.left() + i as f32 * step);
                            near(quad[3].pos.x - quad[0].pos.x, side);
                            near(quad[0].uv.x, i as f32 * 18. / 52.);
                            near(quad[3].uv.x - quad[0].uv.x, 16. / 52.);
                        }
                    }
                    near(shared.left() - mesh.vertices.last().unwrap().pos.x, gap);
                    // 1物理ピクセル不足するごとに入り切らない追加分だけが消える。
                    let triple = layout(cell.with_max_x(shared.right() - 1. / scale));
                    assert_eq!(triple.custom_count, 1);
                    near(
                        triple.sync.unwrap().left(),
                        plain.left() + if sync_last { step } else { 0. },
                    );
                    near(triple.custom.unwrap().left(), custom.left());
                    near(triple.shared.unwrap().left(), plain.left() + 2. * step);
                    let pair = layout(cell.with_max_x(shared.right() - step - 1. / scale));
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
    fn narrow_column_draws_provider_prefix_and_preserves_trailing_sync_uv() {
        // 各画像の中央で元テクスチャの何枚目を参照しているかを調べる。
        // 追加画像をまとめて縮小したり、末尾の同期画像を別の印に置き換えない。
        for includes_sync in [false, true] {
            for sync_last in [false, true] {
                let strip = Strip {
                    image: (),
                    count: 32,
                    labels: String::new(),
                    sync_last,
                    includes_sync,
                };
                let texture_width = (31 + usize::from(includes_sync)) as f32 * STEP + SIZE;
                for shared in [false, true] {
                    for zoom in [1., 1.5] {
                        for visible in [1, 2, 31, 32] {
                            let side = SIZE * zoom;
                            let width =
                                1. + side + (side + 2.) * (visible + usize::from(shared)) as f32;
                            let state = Status(if shared { 130 } else { 2 });
                            let cell = rect(0., 0., width, 35.);
                            let slots = slots(cell, 1., zoom, state, Some(&strip));
                            assert_eq!(slots.custom_count, visible);
                            assert_eq!(slots.shared.is_some(), shared);
                            let mut area = slots.custom.unwrap();
                            if includes_sync {
                                area = area.union(slots.sync.unwrap());
                            }
                            let mesh =
                                strip_mesh(area, visible, &strip, egui::TextureId::default());
                            let count = visible + usize::from(includes_sync);
                            for i in 0..count {
                                let x = area.left() + i as f32 * (side + 2.) + side / 2.;
                                let quad = mesh
                                    .vertices
                                    .as_chunks::<4>()
                                    .0
                                    .iter()
                                    .find(|q| q[0].pos.x <= x && x <= q[3].pos.x)
                                    .unwrap();
                                let t = (x - quad[0].pos.x) / (quad[3].pos.x - quad[0].pos.x);
                                let u = quad[0].uv.x + t * (quad[3].uv.x - quad[0].uv.x);
                                let expected = if includes_sync && sync_last && i + 1 == count {
                                    strip.count
                                } else {
                                    i
                                };
                                assert!(
                                    (u * texture_width - (expected as f32 * STEP + SIZE / 2.))
                                        .abs()
                                        < 0.001
                                );
                            }
                        }
                    }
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
