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

fn slots<T>(cell: Rect, scale: f32, state: Status, strip: Option<&Strip<T>>) -> Slots {
    // 行高や列幅に端数があっても、画像の原点を物理ピクセルに合わせる。
    let snap = |v: f32| (v * scale).round() / scale;
    // 最小ズームでは行高が16ポイントを下回る。隣の行に描画・ホバーをはみ出させない。
    let size = snap(SIZE).min(snap(cell.bottom()) - snap(cell.top()));
    let top = snap(cell.center().y - size / 2.);
    let area = |start: usize, count: usize| {
        let left = snap(cell.left() + 1. + start as f32 * STEP);
        rect(
            left,
            top,
            ((count - 1) as f32 * STEP + SIZE) * size / SIZE,
            size,
        )
    };
    let has_sync = state.0 & 127 != 0;
    let shared = state.shared();
    // 狭い列では追加バッジを一括で省略する。同期画像は縮めずに残す。
    let strip = strip
        .filter(|s| has_sync && (1 + s.count + usize::from(shared)) as f32 * STEP <= cell.width());
    let before = strip.is_some_and(|s| s.sync_last);
    let count = strip.map_or(0, |s| s.count);
    let next = usize::from(has_sync) + count;
    Slots {
        sync: has_sync.then(|| area(if before { count } else { 0 }, 1)),
        custom: strip.map(|s| area(usize::from(!before), s.count)),
        shared: (shared && (next + 1) as f32 * STEP <= cell.width()).then(|| area(next, 1)),
    }
}

pub(super) fn draw(
    ui: &Ui,
    p: Palette,
    hovered_row: Option<Id>,
    cell: Rect,
    state: Status,
    sync: Option<egui::TextureId>,
    strip: Option<&Strip<egui::TextureHandle>>,
) {
    if state.0 == 0 {
        return;
    }
    let slots = slots(cell, ui.pixels_per_point(), state, strip);
    let image = |area, id| {
        ui.painter_at(cell)
            .image(id, area, rect(0., 0., 1., 1.), Color::WHITE);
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
        let area = rect(
            main.left().min(extra.left()),
            main.top(),
            (strip.count as f32 * STEP + SIZE) * main.height() / SIZE,
            main.height(),
        );
        image(area, strip.image.id());
        if hovered_row.is_some() {
            let sync = state.detail().map_or("", |s| s.1);
            let tip = format!("{sync}\n{}", strip.labels);
            tooltip(area, "cloud-badges", tip.trim());
        }
    } else if let Some(area) = slots.sync {
        if let Some(id) = sync {
            image(area, id);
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
                    _ => p.accent,
                };
                glyph(ui, area, ch, color, 15. * area.height() / SIZE);
            }
            tooltip(area, "cloud-sync", tip);
        }
        if let (Some(area), Some(strip)) = (slots.custom, strip) {
            image(area, strip.image.id());
            if !strip.labels.is_empty() {
                tooltip(area, "cloud-badges", &strip.labels);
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
                let plain = slots::<()>(cell, scale, state, None).sync.unwrap();
                let with_badges = slots(cell, scale, Status(code | 128), Some(&strip));
                assert_eq!(with_badges.sync, Some(plain));
                for edge in [plain.left(), plain.top()] {
                    assert!(((edge * scale).round() - edge * scale).abs() < 0.001);
                }
                assert_eq!((plain.size() * scale).round(), vec2(SIZE, SIZE) * scale);
                let custom = with_badges.custom.unwrap();
                assert!(plain.right() < custom.left());
                assert!(custom.right() < with_badges.shared.unwrap().left());
                let narrow = slots(rect(10.4, 0., 30., 23.), scale, state, Some(&strip));
                assert_eq!(narrow.sync, Some(plain));
                assert!(narrow.custom.is_none());
            }
            assert_eq!(
                slots::<()>(cell, scale, Status(128), None).shared,
                slots::<()>(cell, scale, Status(2), None).sync
            );
        }
        strip.sync_last = true;
        let reversed = slots(rect(0., 0., 56., 23.), 1., Status(2), Some(&strip));
        assert!(reversed.custom.unwrap().right() < reversed.sync.unwrap().left());
        let compact = slots(rect(0., 0., 56., 15.), 1., Status(130), Some(&strip));
        for slot in [compact.sync, compact.custom, compact.shared] {
            assert_eq!(slot.unwrap().height(), 15.);
        }
    }
}
