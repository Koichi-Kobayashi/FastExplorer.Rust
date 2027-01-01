//! WPF版の背景画像設定。画像を1枚だけ読み込み、ウィンドウ全体を基準にして
//! 各ペインの背景部分だけを切り抜く。文字や選択色には不透明度を掛けない。
use crate::language::tr;
use eframe::egui::{self, Color32, Rect, TextureHandle, Ui, Vec2, vec2};
use std::{cell::RefCell, path::Path, rc::Rc, sync::mpsc};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stretch {
    #[default]
    FitToWindow,
    Fill,
    None,
    HalfSize,
    Tile,
}
const MODES: &[(Stretch, &str)] = &[
    (Stretch::FitToWindow, "全体を表示"),
    (Stretch::Fill, "画面を埋める"),
    (Stretch::None, "原寸"),
    (Stretch::HalfSize, "高さの半分"),
    (Stretch::Tile, "並べて表示"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Alignment {
    Start,
    #[default]
    Center,
    End,
}
impl Alignment {
    fn factor(self) -> f32 {
        match self {
            Self::Start => 0.,
            Self::Center => 0.5,
            Self::End => 1.,
        }
    }
    // WPF版は縦横とも同じ列挙値を保存する。以前のRust版が出力した方向名も読み込む。
    fn parse(text: &str) -> Self {
        match text {
            "Start" | "Left" | "Top" => Self::Start,
            "End" | "Right" | "Bottom" => Self::End,
            _ => Self::Center,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Start => "Start",
            Self::Center => "Center",
            Self::End => "End",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Design {
    pub(crate) border: bool,
    path: String,
    opacity: u8,
    // 旧設定は整数パーセント。WPFの小数がその範囲で表せないときだけ別に保持する。
    exact_opacity: Option<serde_json::Number>,
    mode: Stretch,
    x: Alignment,
    y: Alignment,
}

/// 結果を受け取るのは開いた設定画面だけ。キャンセルした画面への反映は行わない。
#[derive(Default)]
pub struct Picker {
    pending: Option<mpsc::Receiver<Result<Option<std::path::PathBuf>, String>>>,
    error: String,
}

impl Picker {
    fn target() -> fast_explorer::shell::picker::Target<'static> {
        fast_explorer::shell::picker::Target::Background(tr("背景画像を選択"), tr("画像ファイル"))
    }

    fn button(&mut self, ui: &mut Ui, path: &mut String) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(result) => {
                    self.pending = None;
                    match result {
                        Ok(Some(selected)) => *path = selected.to_string_lossy().into_owned(),
                        Ok(None) => {}
                        Err(e) => self.error = format!("{} {e}", tr("画像の選択画面を開けません")),
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = tr("画像の選択画面を開けません").into();
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if ui
            .add_enabled(self.pending.is_none(), egui::Button::new(tr("参照…")))
            .clicked()
        {
            self.error.clear();
            let owner = fast_explorer::shell::picker::Owner::current();
            // ダイアログは別のSTAで開くため、操作時の言語で見出しを用意する。
            let target = Self::target();
            let (tx, rx) = mpsc::channel();
            let ctx = ui.ctx().clone();
            self.pending = Some(rx);
            let _ = std::thread::Builder::new()
                .name("choose-image".into())
                .spawn(move || {
                    let _ = tx.send(owner.choose(target).map_err(|e| e.to_string()));
                    ctx.request_repaint();
                });
        }
    }
}
impl Default for Design {
    fn default() -> Self {
        Self {
            border: true,
            path: String::new(),
            opacity: 100,
            exact_opacity: None,
            mode: Default::default(),
            x: Default::default(),
            y: Default::default(),
        }
    }
}

impl Design {
    fn set_opacity(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }
        let value = value.clamp(0., 1.);
        self.opacity = (value * 100.).round() as u8;
        self.exact_opacity = if value == f64::from(self.opacity) / 100. {
            None
        } else {
            serde_json::Number::from_f64(value)
        };
    }

    fn opacity_ratio(&self) -> f64 {
        self.exact_opacity
            .as_ref()
            .and_then(serde_json::Number::as_f64)
            .unwrap_or_else(|| f64::from(self.opacity) / 100.)
    }

    pub(crate) fn read_shared(&mut self, data: &serde_json::Value) {
        if let Some(on) = data["ShowWindowBorder"].as_bool() {
            self.border = on
        }
        if let Some(path) = data.get("BackgroundImagePath") {
            self.path = path.as_str().unwrap_or_default().into()
        }
        if let Some(opacity) = data["BackgroundImageOpacity"].as_f64() {
            self.set_opacity(opacity);
        }
        if let Some((mode, _)) = MODES
            .iter()
            .find(|(m, _)| data["BackgroundImageStretch"] == format!("{m:?}"))
        {
            self.mode = *mode;
        }
        for (key, align) in [
            ("BackgroundImageHorizontalAlignment", &mut self.x),
            ("BackgroundImageVerticalAlignment", &mut self.y),
        ] {
            if let Some(s) = data[key].as_str() {
                *align = Alignment::parse(s);
            }
        }
    }

    pub(crate) fn write_shared(&self, data: &mut serde_json::Value) {
        use serde_json::json;
        data["ShowWindowBorder"] = json!(self.border);
        data["BackgroundImagePath"] = json!((!self.path.is_empty()).then_some(&self.path));
        data["BackgroundImageOpacity"] = json!(self.opacity_ratio());
        data["BackgroundImageStretch"] = json!(format!("{:?}", self.mode));
        data["BackgroundImageHorizontalAlignment"] = json!(self.x.as_str());
        data["BackgroundImageVerticalAlignment"] = json!(self.y.as_str());
    }

    pub fn parse(text: &str) -> Self {
        let mut design = Self::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            match key {
                "window_border" => design.border = value != "false",
                "background" => design.path = value.into(),
                "opacity" => {
                    design.set_opacity(f64::from(value.parse::<u8>().unwrap_or(100)) / 100.)
                }
                "opacity_fraction" => {
                    if let Ok(fraction) = value.parse::<f64>() {
                        design.set_opacity(fraction);
                    }
                }
                "stretch" => {
                    if let Some((mode, _)) = MODES.iter().find(|(m, _)| format!("{m:?}") == value) {
                        design.mode = *mode
                    }
                }
                "align_x" => design.x = Alignment::parse(value),
                "align_y" => design.y = Alignment::parse(value),
                _ => {}
            }
        }
        design
    }
    pub fn encode(&self) -> String {
        let mut text = format!(
            "window_border={}\nbackground={}\nopacity={}\nstretch={:?}\nalign_x={}\nalign_y={}\n",
            self.border,
            self.path.replace(['\r', '\n'], ""),
            self.opacity,
            self.mode,
            self.x.as_str(),
            self.y.as_str()
        );
        if let Some(fraction) = &self.exact_opacity {
            text.push_str(&format!("opacity_fraction={fraction}\n"));
        }
        text
    }

    pub fn edit(&mut self, ui: &mut Ui, picker: &mut Picker) {
        ui.separator();
        ui.strong(tr("背景画像"));
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 132.).max(120.);
            ui.add(
                egui::TextEdit::singleline(&mut self.path)
                    .hint_text(tr("画像のフルパスを入力または貼り付け"))
                    .desired_width(width),
            );
            picker.button(ui, &mut self.path);
            if ui.button(tr("解除")).clicked() {
                self.path.clear();
            }
        });
        if !picker.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &picker.error);
        }
        self.path.retain(|c| !matches!(c, '\r' | '\n' | '"'));
        let mut percent = self.opacity_ratio() * 100.;
        if ui
            .add(
                egui::Slider::new(&mut percent, 0.0..=100.0)
                    .clamping(egui::SliderClamping::Edits)
                    .max_decimals(2)
                    .suffix(" %")
                    .text(tr("不透明度")),
            )
            .changed()
        {
            self.set_opacity(percent / 100.);
        }
        ui.horizontal_wrapped(|ui| {
            for &(mode, label) in MODES {
                ui.selectable_value(&mut self.mode, mode, tr(label));
            }
        });
        for (axis, labels) in [
            (&mut self.x, [tr("左"), tr("中央"), tr("右")]),
            (&mut self.y, [tr("上"), tr("中央"), tr("下")]),
        ] {
            ui.horizontal(|ui| {
                for (value, label) in [Alignment::Start, Alignment::Center, Alignment::End]
                    .into_iter()
                    .zip(labels)
                {
                    ui.radio_value(axis, value, label);
                }
            });
        }
    }

    /// 戻り値は描画先の矩形と、画像のどの範囲を描くかを表すUV座標。
    fn placement(&self, area: Rect, source: Vec2) -> (Rect, Rect) {
        let scale = area.size() / source;
        let size = source
            * match self.mode {
                Stretch::FitToWindow => scale.min_elem(),
                Stretch::Fill => scale.max_elem(),
                Stretch::HalfSize => scale.y * 0.5,
                Stretch::None | Stretch::Tile => 1.,
            };
        let origin = area.min + (area.size() - size) * vec2(self.x.factor(), self.y.factor());
        if self.mode == Stretch::Tile {
            // テクスチャの繰り返しを使い、小さい画像でも描画命令は1領域につき1回。
            let uv =
                Rect::from_min_size(((area.min - origin) / size).to_pos2(), area.size() / size);
            (area, uv)
        } else {
            (
                Rect::from_min_size(origin, size),
                Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
            )
        }
    }
}

struct Image {
    texture: TextureHandle,
    original: Vec2,
}
#[derive(Default)]
struct State {
    design: Design,
    image: Option<Image>,
    loading: Option<mpsc::Receiver<Result<Image, String>>>,
}
#[derive(Clone, Default)]
pub struct Background(Rc<RefCell<State>>);

impl Background {
    pub fn border(&self) -> bool {
        self.0.borrow().design.border
    }

    pub fn design(&self) -> Design {
        self.0.borrow().design.clone()
    }

    pub fn configure(&self, design: Design, ctx: egui::Context) {
        let mut state = self.0.borrow_mut();
        let same = state.design.path == design.path;
        state.design = design;
        if state.design.path.is_empty() || state.design.opacity_ratio() == 0. {
            state.image = None;
            state.loading = None;
            return;
        }
        if same && (state.image.is_some() || state.loading.is_some()) {
            return;
        }
        state.image = None;
        let path = state.design.path.clone();
        // 設定変更時は受信側を取り替える。前の画像が遅れて届いても反映されない。
        let (tx, rx) = mpsc::channel();
        state.loading = Some(rx);
        // 新しいスレッドの初期言語は日本語なので、依頼時の言語も一緒に渡す。
        let language = crate::language::current();
        let _ = std::thread::Builder::new()
            .name("background-image".into())
            .spawn(move || {
                language.activate();
                let load = || {
                    let path = Path::new(&path);
                    if !path.is_absolute() {
                        return Err(tr("背景画像はフルパスで指定してください").into());
                    }
                    let (pixels, [w, h]) = crate::preview::decode(path, 2048)
                        .map_err(|e| crate::language::fill("背景画像を読み込めません（{0}）", e))?;
                    Ok(Image {
                        texture: ctx.load_texture(
                            "background",
                            pixels,
                            egui::TextureOptions::LINEAR_REPEAT,
                        ),
                        original: vec2(w as f32, h as f32),
                    })
                };
                if tx.send(load()).is_ok() {
                    ctx.request_repaint();
                }
            });
    }
    pub fn receive(&self) -> Option<String> {
        let mut state = self.0.borrow_mut();
        let result = match state.loading.as_ref()?.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(_) => Err(tr("背景画像の読み込み処理を開始できません").into()),
        };
        state.loading = None;
        match result {
            Ok(image) => {
                state.image = Some(image);
                None
            }
            Err(e) => Some(e),
        }
    }

    pub fn paint(&self, ui: &Ui, clip: Rect) {
        let state = self.0.borrow();
        let Some(image) = &state.image else { return };
        let (rect, uv) = state
            .design
            .placement(ui.ctx().content_rect(), image.original);
        if clip.intersects(rect) {
            let color = Color32::WHITE.gamma_multiply(state.design.opacity_ratio() as f32);
            ui.painter_at(clip)
                .image(image.texture.id(), rect, uv, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn image_picker_keeps_the_ui_language_on_its_own_thread() {
        use fast_explorer::shell::picker::Target;
        for language in crate::language::Language::all() {
            let request = language.with_active(Picker::target);
            let (title, filter) = std::thread::spawn(move || {
                let Target::Background(title, filter) = request else {
                    panic!("背景画像ダイアログではありません");
                };
                (title, filter)
            })
            .join()
            .unwrap();
            assert_eq!(title == "背景画像を選択", language.code() == "ja-JP");
            assert_eq!(filter == "画像ファイル", language.code() == "ja-JP");
            language.with_active(|| {
                assert_eq!(title, tr("背景画像を選択"));
                assert_eq!(filter, tr("画像ファイル"));
            });
        }
    }

    #[test]
    fn wpf_and_legacy_alignments_have_the_same_nine_positions() {
        let horizontal = [
            ("Start", "Left", 0.),
            ("Center", "Center", 0.5),
            ("End", "Right", 1.),
        ];
        let vertical = [
            ("Start", "Top", 0.),
            ("Center", "Center", 0.5),
            ("End", "Bottom", 1.),
        ];
        let area = Rect::from_min_size(egui::pos2(12., 20.), vec2(1000., 600.));
        for (x, old_x, fx) in horizontal {
            for (y, old_y, fy) in vertical {
                for (read_x, read_y) in [(x, y), (old_x, old_y)] {
                    let mut d = Design::default();
                    d.read_shared(&json!({
                        "BackgroundImageStretch": "HalfSize",
                        "BackgroundImageHorizontalAlignment": read_x,
                        "BackgroundImageVerticalAlignment": read_y,
                    }));
                    // 縦横比2:1の画像を高さの半分で表示すると、余白は横400・縦300になる。
                    let (rect, _) = d.placement(area, vec2(400., 200.));
                    assert_eq!(rect.min, area.min + vec2(400. * fx, 300. * fy));
                    let mut out = json!({});
                    d.write_shared(&mut out);
                    assert_eq!(out["BackgroundImageHorizontalAlignment"], x);
                    assert_eq!(out["BackgroundImageVerticalAlignment"], y);
                }
            }
        }
    }

    #[test]
    fn fit_fill_half_and_tile_use_window_coordinates() {
        let area = Rect::from_min_size(egui::pos2(1., 2.), vec2(1000., 600.));
        let source = vec2(400., 200.);
        let mut design = Design::default();
        let layout = |d: &Design| d.placement(area, source);
        assert_eq!(layout(&design).0.size(), vec2(1000., 500.));
        design.mode = Stretch::Fill;
        assert_eq!(layout(&design).0.left(), -99.);
        design.mode = Stretch::HalfSize;
        design.x = Alignment::End;
        design.y = Alignment::End;
        assert_eq!(layout(&design).0.min, egui::pos2(401., 302.));
        design.mode = Stretch::None;
        assert_eq!(layout(&design).0.size(), source);
        design.mode = Stretch::Tile;
        assert_eq!(layout(&design).1.size(), vec2(2.5, 3.));
    }
    #[test]
    fn fractional_background_opacity_survives_shared_and_legacy_round_trips() {
        use serde_json::json;
        for value in [0., 0.001, 0.125, 0.1234567890123, 0.99, 1.] {
            let mut d = Design::default();
            d.read_shared(&json!({"BackgroundImageOpacity":value}));
            assert_eq!(d.opacity_ratio(), value);
            let ctx = egui::Context::default();
            ctx.run_ui(Default::default(), |ui| d.edit(ui, &mut Picker::default()))
                .textures_delta
                .clear();
            assert_eq!(d.opacity_ratio(), value, "表示しただけで精度を落とさない");
            assert_eq!(Design::parse(&d.encode()), d);
            d.border = !d.border;
            let mut saved = json!({});
            d.write_shared(&mut saved);
            assert_eq!(saved["BackgroundImageOpacity"], value);
            d.set_opacity(0.4);
            assert_eq!(d.opacity, 40);
            assert_eq!(d.exact_opacity, None);
        }
    }

    #[test]
    fn appearance_is_optional_and_survives_save() {
        assert_eq!(Design::parse("theme=Dark"), Design::default());
        let d =
            Design::parse("background=C:\\背景=海.jpg\nstretch=HalfSize\nalign_y=End\nopacity=12");
        assert_eq!(d.opacity, 12);
        assert_eq!(Design::parse(&d.encode()), d);
        assert_eq!(Design::parse("opacity=200").opacity, 100);
    }
}
