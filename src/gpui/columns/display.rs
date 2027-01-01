//! 全体設定とタブ単位の設定を分離する。列幅や日時の形式を複製せず、
//! タブを閉じて開き直したときも、倍率・アイコン表示はそのタブと一緒に移動する。
use super::super::profile::{flag, num};
use super::{Columns, tr};
use crate::{dates::Format, interop::values::enumeration, preferences::Density};
use gpui::{ScrollHandle, point, px};
use serde_json::{Value, json};
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Mode {
    #[default]
    Details,
    List,
    Tiles,
    Large,
    Medium,
    Small,
}

impl Mode {
    pub const CHOICES: [Self; 6] = [
        Self::Details,
        Self::List,
        Self::Tiles,
        Self::Large,
        Self::Medium,
        Self::Small,
    ];
    pub fn title(self) -> &'static str {
        tr(match self {
            Self::Details => "詳細",
            Self::List => "一覧",
            Self::Tiles => "タイル",
            Self::Large => "大アイコン",
            Self::Medium => "中アイコン",
            Self::Small => "小アイコン",
        })
    }
    pub fn large(self) -> bool {
        !matches!(self, Self::Details | Self::List)
    }
    pub fn vertical(self) -> bool {
        matches!(self, Self::Large | Self::Medium | Self::Small)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    pub density: Density,
    pub dates: Format,
    pub horizontal: bool,
    pub vertical: bool,
}

impl Options {
    pub fn from_json(data: &Value) -> Self {
        // WPF の列挙値はバージョンによって文字列と数値のどちらもあり得る。
        let density = &data["DisplayDensity"];
        Self {
            density: match enumeration(density, &["Compact", "Standard", "Comfortable"]) {
                Some(0) => Density::Compact,
                Some(2) => Density::Comfortable,
                None if density.is_null() && flag(&data["Spacious"], false) => Density::Comfortable,
                _ => Density::Standard,
            },
            dates: match enumeration(&data["DateFormat"], &["App", "System", "Universal"]) {
                Some(1) => Format::System,
                Some(2) => Format::Universal,
                _ => Format::App,
            },
            horizontal: flag(&data["ShowHorizontalGridLines"], false),
            vertical: flag(&data["ShowVerticalGridLines"], false),
        }
    }
}

#[derive(Clone, Copy)]
struct Display {
    mode: Mode,
    scale: f32,
    previous: Option<(usize, f32)>,
}
impl Default for Display {
    fn default() -> Self {
        Self {
            mode: Mode::Details,
            scale: 1.,
            previous: None,
        }
    }
}

// Page が所有する。Columns はアクティブタブへの参照だけを持ち、表示中の操作を即時反映する。
#[derive(Clone, Default)]
pub struct TabStyle(Rc<Cell<Display>>);

impl TabStyle {
    pub(in crate::gui) fn duplicate(&self) -> Self {
        Self(Rc::new(Cell::new(Display {
            previous: None,
            ..self.0.get()
        })))
    }
    pub fn details(&self) -> bool {
        self.0.get().mode == Mode::Details
    }

    pub fn from_json(data: &Value, legacy: &Value) -> Self {
        let old = if flag(&legacy["Icons"], false) {
            Mode::Medium
        } else {
            Mode::Details
        };
        let mode = Mode::CHOICES
            .into_iter()
            .find(|m| data["Mode"] == format!("{m:?}"))
            .unwrap_or(old);
        let scale = num(
            &data["Zoom"],
            num(&legacy["Zoom"], 100., 80., 200.),
            50.,
            230.,
        ) / 100.;
        Self(Rc::new(Cell::new(Display {
            mode,
            scale,
            previous: None,
        })))
    }

    pub fn to_json(&self) -> Value {
        let view = self.0.get();
        json!({"Mode":format!("{:?}",view.mode), "Zoom":view.scale*100.})
    }
}

impl Columns {
    pub fn mode(&self) -> Mode {
        self.tab.0.get().mode
    }
    pub fn switch_mode(&mut self, mode: Mode) {
        let mut style = self.tab.0.get();
        style.mode = mode;
        self.tab.0.set(style);
        self.horizontal.set_offset(Default::default());
    }

    pub fn toggle_icons(&mut self) {
        self.switch_mode(if self.mode() == Mode::Details {
            Mode::Medium
        } else {
            Mode::Details
        });
    }

    pub fn zoom(&mut self, delta: i16) {
        let mut style = self.tab.0.get();
        let font = self.options.density.sizes().1;
        style.scale = if delta == 0 {
            1.
        } else {
            (self.font_size() * if delta > 0 { 1.1 } else { 0.9 }).clamp(8., 24.) / font
        };
        self.tab.0.set(style);
    }

    fn scale(&self, view: Display) -> f32 {
        let font = self.options.density.sizes().1;
        (font * view.scale).clamp(8., 24.) / font
    }

    pub(super) fn scaled(&self, value: f32) -> f32 {
        (value * self.scale(self.tab.0.get())).round()
    }
    pub fn font_size(&self) -> f32 {
        self.options.density.sizes().1 * self.scale(self.tab.0.get())
    }
    pub fn row_height(&self) -> f32 {
        self.height_for(&self.tab)
    }

    fn picture(&self, style: Display) -> f32 {
        let scale = self.scale(style);
        let side = match style.mode {
            Mode::Details | Mode::List => {
                return (self.options.density.sizes().2 * scale)
                    .round()
                    .clamp(12., 40.);
            }
            Mode::Tiles => 48.,
            Mode::Large => 128.,
            Mode::Medium => 64.,
            Mode::Small => 32.,
        };
        (side * scale).round()
    }

    pub fn icon_size(&self) -> f32 {
        self.picture(self.tab.0.get())
    }

    pub fn height_for(&self, tab: &TabStyle) -> f32 {
        let style = tab.0.get();
        let height = (self.options.density.sizes().0 * self.scale(style)).round();
        match style.mode {
            Mode::Details | Mode::List => height,
            Mode::Tiles => (height * 2. + 8.).max(self.picture(style) + 16.),
            _ => self.picture(style) + height * 2. + 12.,
        }
    }

    fn min_tile(&self) -> f32 {
        self.scaled(match self.mode() {
            Mode::Large => 160.,
            Mode::Medium => 120.,
            Mode::Small => 96.,
            Mode::Tiles => 240.,
            Mode::List | Mode::Details => 0.,
        })
    }
    pub fn items_per_row(&self) -> usize {
        if self.mode().large() {
            ((self.viewport / self.min_tile()).floor() as usize).max(1)
        } else {
            1
        }
    }
    pub fn tile_width(&self) -> f32 {
        if self.viewport <= 0. {
            self.min_tile()
        } else {
            self.viewport / self.items_per_row() as f32
        }
    }

    pub fn use_tab(&mut self, style: &TabStyle) {
        if !Rc::ptr_eq(&self.tab.0, &style.0) {
            self.dismiss();
            self.timer = None;
            self.tab = style.clone();
        }
    }

    pub fn bind(&mut self, style: &TabStyle, handle: &ScrollHandle) {
        self.use_tab(style);
        let mut view = style.0.get();
        let layout = (self.items_per_row(), self.row_height());
        if let Some(previous) = view.previous
            && previous != layout
        {
            // 拡大・縮小や表示方法の切り替え後も、先頭に見えていた項目を画面内に残す。
            let offset = handle.offset();
            let top = f32::from(-offset.y).max(0.) / previous.1;
            let index = top.floor() as usize * previous.0;
            let line = (index / layout.0) as f32 + top.fract();
            handle.set_offset(point(offset.x, px(-line * layout.1)));
        }
        view.previous = Some(layout);
        style.0.set(view);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_enums_accept_mixed_case_and_legacy_density() {
        let options =
            Options::from_json(&json!({"DisplayDensity":"CoMpAcT","DateFormat":"UNIVERSAL"}));
        assert_eq!(options.density, Density::Compact);
        assert_eq!(options.dates, Format::Universal);
        assert_eq!(
            Options::from_json(&json!({"Spacious":true})).density,
            Density::Comfortable
        );
    }

    #[test]
    fn tabs_own_their_modes_zoom_and_scroll_anchor() {
        let a = TabStyle::default();
        let b = TabStyle::default();
        let mut c = Columns::default();
        let scroll = ScrollHandle::new();
        c.bind(&a, &scroll);
        scroll.set_offset(point(px(0.), px(-240.)));
        c.zoom(10);
        c.bind(&a, &scroll);
        assert_eq!(scroll.offset().y, px(-10. * c.row_height()));
        c.toggle_icons();
        c.bind(&b, &ScrollHandle::new());
        assert_eq!(c.mode(), Mode::Details);
        assert_eq!(c.font_size(), 13.);
        c.bind(
            &TabStyle::from_json(&a.to_json(), &Value::Null),
            &ScrollHandle::new(),
        );
        assert_eq!(c.mode(), Mode::Medium);
        assert!((c.font_size() - 14.3).abs() < 0.001);
    }

    #[test]
    fn wpf_density_and_grid_lines_accept_numeric_and_named_values() {
        let mut c = Columns::from_json(
            &json!({"DisplayDensity":"Compact","DateFormat":2,"ShowHorizontalGridLines":true,"ShowVerticalGridLines":"1"}),
        );
        assert_eq!(c.options.dates, Format::Universal);
        assert_eq!(c.row_height(), 20.);
        assert!(c.options.horizontal && c.options.vertical);
        c.options.density = Density::Comfortable;
        let restored = Columns::from_json(&c.to_json());
        assert_eq!(restored.row_height(), 30.);
        assert_eq!(restored.options.dates, Format::Universal);
        assert!(restored.options.horizontal && restored.options.vertical);
    }
}
