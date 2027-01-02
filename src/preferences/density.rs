//! 両 UI で共用する詳細一覧の基本寸法。
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Density {
    Compact,
    #[default]
    Standard,
    Comfortable,
}

impl Density {
    // WPF版の行高、フォント、アイコンの基準値。倍率はタブごとに掛ける。
    pub fn sizes(self) -> (f32, f32, f32) {
        match self {
            Self::Compact => (20.0, 10.5, 16.0),
            Self::Standard => (24.0, 13.0, 18.0),
            Self::Comfortable => (30.0, 14.0, 20.0),
        }
    }
}
