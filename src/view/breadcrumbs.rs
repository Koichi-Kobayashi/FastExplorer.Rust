//! WPF の BreadcrumbLayout と同様、現在地と親を優先し、可能な限りルートを残す。
//! 場所・DPI・表示幅のいずれも変わらないフレームではレイアウトを再利用する。
use super::*;

const SEPARATOR: f32 = 16.;
const MORE: f32 = 22.;
// WPFと同様に「…」も独立した階層として表示し、右隣にも区切りを1個確保する。
const OVERFLOW: f32 = MORE + SEPARATOR;

#[derive(Default)]
pub(super) struct Layout {
    width: Option<f32>,
    shown: Vec<(usize, f32)>,
    hidden: std::ops::Range<usize>,
    more: bool,
}

impl Trail {
    pub(super) fn visible(&mut self, width: f32) -> usize {
        let layout = &mut self.layout;
        if layout.width == Some(width) {
            return layout.hidden.end;
        }
        layout.width = Some(width);
        layout.shown.clear();
        layout.more = false;
        layout.hidden = 0..0;
        let Some(last) = self.parts.len().checked_sub(1) else {
            return 0;
        };
        let current = self.parts[last].1;
        let root = self.parts[0].1;
        let desired = |i: usize| self.parts[i].1;
        let parent = last.saturating_sub(1);
        let mut total = self.parts.iter().map(|p| p.1).sum::<f32>() + SEPARATOR * last as f32;
        let mut first = 1;
        while first < parent && total > width {
            total -= desired(first) + SEPARATOR;
            if first == 1 {
                total += OVERFLOW
            }
            first += 1;
        }
        if total <= width {
            layout.shown.push((0, root));
            if first > 1 {
                layout.hidden = 1..first;
                layout.more = true;
            }
            layout.shown.extend((first..=last).map(|i| (i, desired(i))));
            return layout.hidden.end;
        }
        // この時点で残っている候補はルート、親、現在地のみ。
        let parent_min = desired(parent).min(64.);
        let root_min = root.min(48.);
        let with_parent = current + SEPARATOR + parent_min;
        if last > 1
            && with_parent + SEPARATOR + root_min + if last > 2 { OVERFLOW } else { 0. } <= width
        {
            let budget = width - current - 2. * SEPARATOR - if last > 2 { OVERFLOW } else { 0. };
            let pw = desired(parent).min(budget - root_min);
            layout.shown.push((0, root.min(budget - pw)));
            if last > 2 {
                layout.hidden = 1..parent;
                layout.more = true;
            }
            layout.shown.push((parent, pw));
        } else if last > 0 && with_parent + if last > 1 { OVERFLOW } else { 0. } <= width {
            if last > 1 {
                layout.hidden = 0..parent;
                layout.more = true;
            }
            layout.shown.push((
                parent,
                desired(parent)
                    .min(width - SEPARATOR - current - if last > 1 { OVERFLOW } else { 0. }),
            ));
        } else {
            layout.hidden = 0..last;
            // 現在地の最小幅は80 DIP。単独なら全文を表示できる場合も右クリックへ退避。
            layout.more = last > 0
                && width >= OVERFLOW + current.min(80.)
                && (current > width || width >= current + OVERFLOW);
            layout.shown.push((
                last,
                current.min(if layout.more { width - OVERFLOW } else { width }),
            ));
            return layout.hidden.end;
        }
        layout.shown.push((last, current));
        layout.hidden.end
    }

    fn menu(&mut self, response: &Response, p: Palette, tab: u64, out: &mut Vec<Message>) {
        if !response.enabled() {
            return;
        }
        let ctx = &response.ctx;
        let width = ctx.content_rect().width().clamp(1., 300.);
        let height = ctx.content_rect().height() * 0.6;
        let id = response.id;
        let popup = if self.layout.more {
            egui::Popup::menu(response)
        } else {
            egui::Popup::context_menu(response)
        };
        let popup_id = egui::Popup::default_response_id(response);
        let hidden = self.layout.hidden.clone();
        popup
            .width(width)
            .frame(
                egui::Frame::popup(&ctx.global_style())
                    .fill(p.list)
                    .stroke((1., p.stroke)),
            )
            .show(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                ScrollArea::vertical().max_height(height).show_rows(
                    ui,
                    30.,
                    hidden.len(),
                    |ui, rows| {
                        for row in rows {
                            let i = hidden.start + row;
                            let crumb = &self.parts[i].0;
                            let (_, line) = ui.allocate_space(vec2(ui.available_width(), 30.));
                            let item = hit(ui, line, id.with(i), &crumb.label);
                            if item.hovered() || item.has_focus() {
                                ui.painter().rect_filled(line.shrink(1.), 4, p.active_tab);
                            }
                            label(ui, line.shrink2(vec2(10., 0.)), &crumb.label, p.text, 14.);
                            if item.on_hover_text(crumb.path.to_string_lossy()).clicked() {
                                out.push(Message::AddressAncestor(tab, crumb.path.clone()));
                                ui.close();
                            }
                        }
                    },
                );
            });
        self.menu_open = egui::Popup::is_id_open(ctx, popup_id);
    }

    pub(super) fn draw_crumbs(
        &mut self,
        ui: &Ui,
        p: Palette,
        field: Rect,
        tab: u64,
        out: &mut Vec<Message>,
    ) -> f32 {
        let start = self.visible(field.width());
        let mut x = field.left();
        let y = field.top();
        for n in 0..self.layout.shown.len() {
            let (i, w) = self.layout.shown[n];
            if n > 0 {
                glyph(ui, rect(x, y, SEPARATOR, 32.), '\u{e76c}', p.muted, 10.);
                x += SEPARATOR;
            }
            if self.layout.more && i == start {
                let b = rect(x, y, MORE, 32.);
                let response = hit(
                    ui,
                    b,
                    ui.scope_id().with(("ancestor", tab, start)),
                    tr("上位フォルダー"),
                );
                if response.hovered() || response.has_focus() {
                    ui.painter().rect_filled(b, 4, p.hover);
                }
                label(ui, address_text(b), "…", p.muted, 14.);
                self.menu(&response, p, tab, out);
                x += MORE;
                glyph(ui, rect(x, y, SEPARATOR, 32.), '\u{e76c}', p.muted, 10.);
                x += SEPARATOR;
            }
            let current = i + 1 == self.parts.len();
            let b = rect(x, y, w, 32.);
            let resp = hit(
                ui,
                b,
                ui.scope_id().with(("crumb", i)),
                &self.parts[i].0.label,
            );
            if current && !self.layout.more && !self.layout.hidden.is_empty() {
                self.menu(&resp, p, tab, out);
            }
            let (crumb, width) = &self.parts[i];
            if resp.hovered() {
                ui.painter().rect_filled(b, 4, p.hover);
            }
            if resp.clicked() {
                if current {
                    out.push(Message::EditAddress);
                } else {
                    out.push(Message::AddressAncestor(tab, crumb.path.clone()));
                }
            }
            let text = address_text(b);
            if w < *width {
                resp.on_hover_text(crumb.path.to_string_lossy());
                let mut job = egui::text::LayoutJob::simple(
                    crumb.label.clone(),
                    FontId::proportional(14.),
                    p.text,
                    text.width().max(1.),
                );
                job.wrap.max_rows = 1;
                job.wrap.break_anywhere = true;
                job.wrap.overflow_character = Some('…');
                let galley = ui.painter().layout_job(job);
                ui.painter_at(text).galley(
                    text.left_center() - vec2(0., galley.size().y / 2.),
                    galley,
                    p.text,
                );
            } else {
                label(ui, text, &crumb.label, p.text, 14.);
            }
            x += w;
        }
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deep_path_keeps_root_parent_and_leaf_and_restores_full_trail_on_resize() {
        let mut trail = Trail::default();
        trail.update(Path::new(r"C:\a\b\c\d\leaf"), 1., |_| 34.);
        trail.visible(220.);
        assert_eq!(trail.layout.hidden, 1..4);
        assert_eq!(trail.layout.shown, [(0, 50.), (4, 50.), (5, 50.)]);
        assert!(trail.layout.more);
        trail.visible(55.);
        assert_eq!(trail.layout.hidden, 0..5);
        assert_eq!(trail.layout.shown, [(5, 50.)]);
        assert!(!trail.layout.more);
        trail.visible(500.);
        assert_eq!(trail.layout.shown.len(), 6);
        assert!(trail.layout.hidden.is_empty());
        trail.update(Path::new(r"D:\other"), 1., |_| 34.);
        trail.visible(500.);
        assert_eq!(trail.layout.shown, [(0, 50.), (1, 50.)]);
    }

    #[test]
    fn overflow_reserves_a_separator_and_the_wpf_minimum_at_each_scale() {
        let mut trail = Trail::default();
        let path = Path::new(r"C:\親\途中\資料\末尾");
        for scale in [1., 1.25, 1.5, 2.] {
            // 幅はDIP。測り直し時に、前回の表示幅に対する省略結果を再利用しない。
            trail.update(path, scale, |_| 144.);
            trail.visible(117.);
            assert_eq!(trail.layout.shown, [(4, 117.)]);
            assert!(!trail.layout.more);
            trail.visible(118.);
            assert_eq!(trail.layout.shown, [(4, 80.)]);
            assert!(trail.layout.more);
            trail.visible(160.);
            assert!(!trail.layout.more);
            assert_eq!(trail.layout.shown, [(4, 160.)]);
            trail.visible(278.);
            assert_eq!(trail.layout.shown, [(3, 64.), (4, 160.)]);
            trail.visible(342.);
            assert_eq!(trail.layout.shown, [(0, 48.), (3, 64.), (4, 160.)]);
            assert_eq!(trail.layout.hidden, 1..3);
        }
    }

    #[test]
    fn every_breadcrumb_width_preserves_current_and_accounts_for_each_ancestor_once() {
        let mut trail = Trail::default();
        trail.update(Path::new(r"C:\a\bbbbbbbbbbb\cc\dddddddd\末尾"), 1., |s| {
            20. * s.chars().count() as f32
        });
        for width in 0..750 {
            trail.visible(width as f32);
            let layout = &trail.layout;
            let mut all = layout
                .shown
                .iter()
                .map(|v| v.0)
                .chain(layout.hidden.clone())
                .collect::<Vec<_>>();
            all.sort_unstable();
            assert_eq!(all, [0, 1, 2, 3, 4, 5]);
            assert_eq!(layout.shown.last().unwrap().0, 5);
            let total = layout.shown.iter().map(|v| v.1).sum::<f32>()
                + SEPARATOR * (layout.shown.len() - 1) as f32
                + if layout.more { OVERFLOW } else { 0. };
            assert!(total <= width as f32);
        }
    }
}
