//! WPF と共用する背景設定。インターフェイスによらず、ウィンドウ全体を基準に画像を配置する。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Stretch {
    #[default]
    FitToWindow,
    Fill,
    None,
    HalfSize,
    Tile,
}
pub(crate) const MODES: &[(Stretch, &str)] = &[
    (Stretch::FitToWindow, "全体を表示"),
    (Stretch::Fill, "画面を埋める"),
    (Stretch::None, "原寸"),
    (Stretch::HalfSize, "高さの半分"),
    (Stretch::Tile, "並べて表示"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Alignment {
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
    pub(crate) fn parse(text: &str) -> Self {
        match text {
            "Start" | "Left" | "Top" => Self::Start,
            "End" | "Right" | "Bottom" => Self::End,
            _ => Self::Center,
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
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
    pub(crate) path: String,
    pub(crate) opacity: u8,
    pub(crate) mode: Stretch,
    pub(crate) x: Alignment,
    pub(crate) y: Alignment,
}

impl Default for Design {
    fn default() -> Self {
        Self {
            border: true,
            path: String::new(),
            opacity: 100,
            mode: Default::default(),
            x: Default::default(),
            y: Default::default(),
        }
    }
}

impl Design {
    pub(crate) fn read_shared(&mut self, data: &serde_json::Value) {
        if let Some(on) = data["ShowWindowBorder"].as_bool() {
            self.border = on
        }
        if let Some(path) = data.get("BackgroundImagePath") {
            self.path = path.as_str().unwrap_or_default().into()
        }
        if let Some(opacity) = data["BackgroundImageOpacity"].as_f64() {
            self.opacity = (opacity.clamp(0., 1.) * 100.).round() as u8;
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
        data["BackgroundImageOpacity"] = json!(self.opacity as f64 / 100.);
        data["BackgroundImageStretch"] = json!(format!("{:?}", self.mode));
        data["BackgroundImageHorizontalAlignment"] = json!(self.x.as_str());
        data["BackgroundImageVerticalAlignment"] = json!(self.y.as_str());
    }

    // area は論理ピクセルのウィンドウサイズ、source は縮小前の画像寸法。
    // 左上が負になる Fill でも、クリッピング前の座標を各ペインで共有する。
    pub(crate) fn bounds(&self, [w, h]: [f32; 2], [sw, sh]: [f32; 2]) -> [f32; 4] {
        let scale = match self.mode {
            Stretch::FitToWindow => (w / sw).min(h / sh),
            Stretch::Fill => (w / sw).max(h / sh),
            Stretch::HalfSize => h / sh * 0.5,
            Stretch::None | Stretch::Tile => 1.,
        };
        let (width, height) = (sw * scale, sh * scale);
        [
            (w - width) * self.x.factor(),
            (h - height) * self.y.factor(),
            width,
            height,
        ]
    }
}
