//! 圧縮・展開の進捗。進捗率はバー、直近の処理速度はグラフで別々に表す。
use super::{Palette, scaled_size, status_size, tr};
use crate::{archive::Job, language::fill, preferences::colors::Scheme};
use eframe::egui::{self, Align2, Color32 as Color, FontId, Id, Pos2, Rect, Sense, Ui, pos2, vec2};
use std::{sync::atomic::Ordering::Relaxed, time::Instant};

const HISTORY: usize = 64;

/// 圧縮や展開の進み方を直近の転送量で表示する。ワーカーへの問い合わせは不要。
#[derive(Clone, Default)]
struct TransferRate {
    start: Option<Instant>,
    previous: (f64, u64),
    samples: std::collections::VecDeque<f32>,
}

impl TransferRate {
    fn update(&mut self, start: Instant, elapsed: f64, bytes: u64) {
        if self.start != Some(start) {
            *self = Self {
                start: Some(start),
                ..Default::default()
            };
        }
        let dt = elapsed - self.previous.0;
        if dt < 0.2 {
            return;
        }
        let rate = bytes.saturating_sub(self.previous.1) as f64 / dt;
        self.previous = (elapsed, bytes);
        if self.samples.len() == HISTORY {
            self.samples.pop_front();
        }
        self.samples.push_back(rate as f32);
    }

    // 速度の単位は左上の目盛りにまとめる。最大値を切り上げて、微小な変動で
    // 目盛りが毎回動くのを抑える。履歴が少ない間も最新の点は常に右端に置く。
    fn plot(&self, rect: Rect) -> (Vec<Pos2>, f64, &'static str) {
        let peak = self.samples.iter().copied().fold(0.0, f32::max);
        let (value, unit) = scaled_size(f64::from(peak.max(1.)));
        let step = 10_f64.powf(value.log10().floor());
        let top = (value / step).ceil() * step;
        let scale = rect.height() * (value / top) as f32 / peak.max(1.);
        let dx = rect.width() / (HISTORY - 1) as f32;
        let points = self
            .samples
            .iter()
            .enumerate()
            .map(|(i, rate)| {
                let age = self.samples.len() - 1 - i;
                pos2(rect.right() - age as f32 * dx, rect.bottom() - rate * scale)
            })
            .collect();
        // 最初のデータを待つ間は、仮の「1 B/秒」を目盛りに表示しない。
        (points, if peak == 0. { 0. } else { top }, unit)
    }
}

// テーマ色はウィンドウ背景用の淡い色。色相を残して彩度を上げ、ライトでは
// WPF版と同様に背景とのコントラストを確保する。無彩色では標準の強調色を使う。
fn indicator(scheme: Scheme, p: Palette, dark: bool) -> Color {
    let mut tint = egui::ecolor::Hsva::from(scheme.main);
    if tint.s == 0. {
        return p.accent;
    }
    tint.s = (tint.s * 4.).min(if dark { 0.90 } else { 0.99 });
    if !dark {
        // 8ビットの色への丸めを考慮し、3.5:1 より少しだけ余裕を持たせる。
        let limit = (luminance(p.list) + 0.05) / 3.55 - 0.05;
        tint.v *= (limit / luminance(tint.into())).min(1.);
    }
    tint.into()
}

fn luminance(color: Color) -> f32 {
    let [r, g, b, _] = egui::Rgba::from(color).to_array();
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

// 折れ線・中間・基線の3点を隣の列とつなぐ。透明度の補間はGPUに任せるので、
// 画像の生成や行ごとの描画は不要。まだ記録のない左側には色を付けない。
fn gradient(points: &[Pos2], bottom: f32, color: Color) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    mesh.reserve_vertices(points.len() * 3);
    mesh.reserve_triangles(points.len().saturating_sub(1) * 4);
    let top = color.gamma_multiply(0.30);
    let middle = color.gamma_multiply(0.12);
    for (i, &point) in points.iter().enumerate() {
        mesh.colored_vertex(point, top);
        mesh.colored_vertex(pos2(point.x, point.y.midpoint(bottom)), middle);
        mesh.colored_vertex(pos2(point.x, bottom), Color::TRANSPARENT);
        if i > 0 {
            let left = (i as u32 - 1) * 3;
            for a in [left, left + 1] {
                mesh.add_triangle(a, a + 3, a + 1);
                mesh.add_triangle(a + 1, a + 3, a + 4);
            }
        }
    }
    mesh
}

fn chart(
    ui: &mut Ui,
    job: &Job,
    elapsed: f64,
    bytes: u64,
    p: Palette,
    color: Color,
) -> Option<f32> {
    let id = ui.scope_id().with("archive-rate");
    let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 114.), Sense::hover());
    let plot = area.shrink2(vec2(3., 9.)).with_min_x(area.left() + 72.);
    let (current, (points, top, unit)) = ui.data_mut(|memory| {
        let series = memory.get_temp_mut_or_default::<TransferRate>(id);
        series.update(job.start, elapsed, bytes);
        (series.samples.back().copied(), series.plot(plot))
    });

    let painter = ui.painter_at(area);
    let grid = (1., p.muted.gamma_multiply(0.14));
    for i in 0..=4 {
        let fraction = i as f32 / 4.;
        let y = plot.bottom() - plot.height() * fraction;
        painter.hline(plot.x_range(), y, grid);
        if top == 0. && i > 0 {
            continue;
        }
        let value = top * f64::from(fraction);
        let label = if i == 4 {
            format!("{value} {unit}/{}", tr("秒"))
        } else {
            value.to_string()
        };
        painter.text(
            pos2(plot.left() - 9., y),
            Align2::RIGHT_CENTER,
            label,
            FontId::proportional(12.),
            p.muted,
        );
    }
    for i in 0..=6 {
        painter.vline(
            plot.left() + plot.width() * i as f32 / 6.,
            plot.y_range(),
            grid,
        );
    }
    if points.len() >= 2 {
        painter.add(egui::Shape::mesh(gradient(&points, plot.bottom(), color)));
        painter.add(egui::Shape::line(points, (2., color)));
    } else if let Some(&point) = points.first() {
        painter.circle_filled(point, 2., color);
    }
    current
}

fn progress(ui: &mut Ui, fraction: f32, color: Color) {
    ui.horizontal(|ui| {
        // 進捗バーの未完了部分だけ、背景と区別できる色にする。
        let track = ui.visuals().window_fill.lerp_to_gamma(color, 0.16);
        ui.visuals_mut().extreme_bg_color = track;
        ui.add(
            egui::ProgressBar::new(fraction)
                .desired_width(ui.available_width() - 52.)
                .desired_height(6.)
                .fill(if fraction > 0. { color } else { track }),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(format!("{}%", (fraction.clamp(0., 1.) * 100.) as u32));
        });
    });
}

fn details(ui: &mut Ui, left: impl Into<egui::WidgetText>, right: String) {
    ui.horizontal(|ui| {
        ui.label(left);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(right);
        });
    });
}

pub(super) fn show(ui: &Ui, job: &Job, scheme: Scheme) {
    let response = egui::Modal::new(Id::unique("archive-progress"))
        .frame(
            egui::Frame::popup(ui.style())
                .inner_margin(18)
                .corner_radius(8),
        )
        .show(ui.ctx(), |ui| {
            content(ui, job, scheme, job.start.elapsed().as_secs_f64());
        });
    if response.should_close() && !job.finishing.load(Relaxed) {
        job.cancelled.store(true, Relaxed);
        job.close_extract_prompt(ui);
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(120));
}

fn content(ui: &mut Ui, job: &Job, scheme: Scheme, elapsed: f64) {
    let dark = ui.visuals().dark_mode;
    let p = Palette::themed(dark, scheme);
    // Windowsのコントラストテーマではテーマ色よりシステムの強調色を優先する。
    let color = if super::theme::high_contrast() {
        p.accent
    } else {
        let suggested = indicator(scheme, p, dark);
        if super::theme::contrast(suggested, p.list) >= 3.5 {
            suggested
        } else {
            p.accent
        }
    };
    ui.set_width(420.);
    ui.spacing_mut().item_spacing = vec2(8., 10.);
    ui.heading(
        egui::RichText::new(crate::language::tr(job.mode.title()))
            .size(17.)
            .strong(),
    );
    if job.show_extract_prompt(ui) {
        return;
    }
    if !job.finishing.load(Relaxed) && job.split_total.load(Relaxed) == 0 {
        ui.horizontal(|ui| {
            if let Some(count) = job.compression_threads() {
                ui.weak(format!("{} {count}", tr("スレッド")));
            }
            if let Some(name) = job.current_item() {
                ui.add(egui::Label::new(&name).truncate())
                    .on_hover_text(name);
            }
        });
    }
    let size = job.size.load(Relaxed);
    let bytes = job.bytes.load(Relaxed);
    let total = job.total.load(Relaxed);
    let done = job.done.load(Relaxed);
    let speed = bytes as f64 / elapsed.max(0.01);
    let pending = job.cancelled.load(Relaxed);
    if pending {
        ui.label(tr("中止しています…"));
    } else if job.finishing.load(Relaxed) {
        ui.label(tr("出力を確定しています…"));
    } else if job.split_total.load(Relaxed) != 0 {
        let total = job.split_total.load(Relaxed);
        let copied = job.split_done.load(Relaxed);
        ui.label(format!(
            "{}　{} / {}",
            tr("書庫を分割中…"),
            status_size(copied.into()),
            status_size(total.into())
        ));
        progress(ui, copied as f32 / total as f32, color);
    } else if job.confirm.load(Relaxed) {
        ui.label(fill(
            "展開後の容量は {0} です。続けますか？",
            format_args!(
                "{} ({})",
                status_size(size.into()),
                crate::language::item_count(total as usize)
            ),
        ));
        if ui.button(tr("展開を続ける")).clicked() {
            job.approved.store(true, Relaxed);
        }
    } else if job.ready.load(Relaxed) {
        let fraction = if size == 0 {
            done as f32 / total.max(1) as f32
        } else {
            bytes as f32 / size as f32
        };
        progress(ui, fraction, color);
        details(
            ui,
            format!("{done} / {}", crate::language::item_count(total as usize)),
            format!(
                "{} / {}",
                status_size(bytes.into()),
                status_size(size.into())
            ),
        );
        let current = chart(ui, job, elapsed, bytes, p, color).map_or_else(
            || "—".into(),
            |rate| format!("{}/{}", status_size(rate as u128), tr("秒")),
        );
        details(
            ui,
            egui::RichText::new(format!("{} {current}", tr("現在")))
                .color(color.lerp_to_gamma(p.text, 0.18)),
            format!("{} {}/{}", tr("平均"), status_size(speed as u128), tr("秒")),
        );
        let eta = if speed > 0.0 {
            fill(
                "残り約 {0} 秒",
                format_args!("{:.0}", size.saturating_sub(bytes) as f64 / speed),
            )
        } else {
            String::new()
        };
        details(ui, fill("経過 {0} 秒", format_args!("{elapsed:.0}")), eta);
    } else {
        ui.label(fill("項目を確認しています…　{0} 件", total));
    }
    ui.separator();
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 30.),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            if ui
                .add_enabled(
                    !pending && !job.finishing.load(Relaxed),
                    egui::Button::new(tr("キャンセル")).min_size(vec2(96., 30.)),
                )
                .clicked()
            {
                job.cancelled.store(true, Relaxed);
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_progress_only_shows_threads_for_compression() {
        use crate::archive::Mode;
        for (mode, threads) in [
            (Mode::Zip(1), Some(1)),
            (Mode::Seven(5), Some(1)),
            (Mode::Here, None),
            (Mode::Seven(0), None),
        ] {
            let job = Job::new(mode);
            assert_eq!(job.compression_threads(), threads);
            assert!(job.current_item().is_none());
        }
    }

    #[test]
    fn extraction_progress_translates_counts_and_times() {
        let ctx = egui::Context::default();
        for language in crate::language::Language::all() {
            language.with_active(|| {
                let job = Job::new(crate::archive::Mode::Here);
                job.total.store(1, Relaxed);
                job.size.store(4096, Relaxed);
                job.bytes.store(1024, Relaxed);
                job.ready.store(true, Relaxed);
                let mut frame = ctx.run_ui(egui::RawInput::default(), |ui| {
                    content(ui, &job, crate::preferences::colors::COLORS[0], 2.);
                });
                frame.textures_delta.clear();
                for label in [
                    format!("0 / {}", tr("1 項目")),
                    format!("{} 512 B/{}", tr("平均"), tr("秒")),
                    fill("残り約 {0} 秒", 6),
                    fill("経過 {0} 秒", 2),
                ] {
                    assert!(
                        frame.shapes.iter().any(|shape| {
                            matches!(&shape.shape, egui::Shape::Text(t) if t.galley.text() == label)
                        }),
                        "{} {label}",
                        language.code()
                    );
                }
            });
        }
    }

    #[test]
    fn transfer_rate_is_bounded_and_resets_for_the_next_job() {
        let mut rate = TransferRate::default();
        let start = Instant::now();
        for i in 1..=100 {
            rate.update(start, i as f64 * 0.25, i * 256);
        }
        assert_eq!(rate.samples.len(), HISTORY);
        assert_eq!(rate.samples.back(), Some(&1024.));
        rate.update(start + std::time::Duration::from_secs(30), 0.01, 0);
        assert!(rate.samples.is_empty());
    }

    #[test]
    fn newest_sample_stays_on_right_and_older_samples_move_left() {
        let rect = Rect::from_min_size(pos2(30., 20.), vec2(315., 100.));
        let mut rate = TransferRate::default();
        let start = Instant::now();
        assert!(rate.plot(rect).0.is_empty());
        rate.update(start, 1., 0);
        let (points, top, _) = rate.plot(rect);
        assert_eq!(points, [rect.right_bottom()]);
        assert_eq!(top, 0.);
        rate.update(start, 2., 2 * 1024 * 1024);
        let (points, top, unit) = rate.plot(rect);
        assert_eq!((top, unit), (2., "MB"));
        assert_eq!(points, [pos2(340., 120.), rect.right_top()]);
        rate.update(start, 3., 3 * 1024 * 1024);
        let (points, _, _) = rate.plot(rect);
        assert_eq!(
            points,
            [pos2(335., 120.), pos2(340., 20.), rect.right_center()]
        );
    }

    #[test]
    fn area_fades_from_the_line_to_the_baseline_without_extending_past_samples() {
        let points = [pos2(20., 7.), pos2(28., 20.), pos2(36., 40.)];
        let color = Color::from_rgb(35, 125, 210);
        let mesh = gradient(&points, 40., color);
        assert!(mesh.is_valid());
        assert_eq!(mesh.indices.len(), 24);
        assert_eq!(mesh.vertices.len(), 9);
        for (col, point) in mesh.vertices.as_chunks::<3>().0.iter().zip(points) {
            assert_eq!(col[0].pos, point);
            assert_eq!(col[1].pos, pos2(point.x, point.y.midpoint(40.)));
            assert_eq!(col[2].pos, pos2(point.x, 40.));
            assert_eq!(col[0].color, color.gamma_multiply(0.30));
            assert_eq!(col[1].color, color.gamma_multiply(0.12));
            assert_eq!(col[2].color, Color::TRANSPARENT);
        }
    }

    #[test]
    fn chart_respects_the_theme_in_both_modes() {
        for dark in [false, true] {
            for &scheme in crate::preferences::colors::COLORS {
                let p = Palette::themed(dark, scheme);
                let color = indicator(scheme, p, dark);
                let a = luminance(color);
                let b = luminance(p.list);
                let contrast = (a.max(b) + 0.05) / (a.min(b) + 0.05);
                assert!(contrast >= 3.5, "{} {dark} {contrast}", scheme.key);
                let theme = egui::ecolor::Hsva::from(scheme.main);
                if theme.s == 0. {
                    assert_eq!(color, p.accent);
                } else {
                    let hue = egui::ecolor::Hsva::from(color).h;
                    let delta = (theme.h - hue).abs();
                    assert!(delta.min(1. - delta) < 0.04, "{} {dark}", scheme.key);
                }
            }
        }
    }
}
