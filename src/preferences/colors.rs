//! WPF版 Models/ThemeColor.cs と同じ名前と色。保存には配列の順番に依存しない英名を使う。
use super::SchemeColor as Color32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scheme {
    pub name: &'static str,
    pub key: &'static str,
    pub main: Color32,
    pub bar: Color32,
    pub secondary: Color32,
}

const fn rgb(value: u32) -> Color32 {
    let [_, r, g, b] = value.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

const fn scheme(
    name: &'static str,
    key: &'static str,
    main: u32,
    bar: u32,
    secondary: u32,
) -> Scheme {
    Scheme {
        name,
        key,
        main: rgb(main),
        bar: rgb(bar),
        secondary: rgb(secondary),
    }
}

#[rustfmt::skip]
pub const COLORS:&[Scheme]=&[
    scheme("既定", "Default", 0xF5F5F5, 0xFCFCFC, 0xF5F5F5),
    scheme("イエロー ゴールド", "Yellow Gold", 0xFCEECA, 0xFEFAEF, 0xFEF9E8),
    scheme("オレンジ ブライト", "Orange Bright", 0xFADDCC, 0xFEF5F0, 0xFEF0E5),
    scheme("ブリック レッド", "Brick Red", 0xF3D4D5, 0xFBF2F2, 0xFEEBEB),
    scheme("モダン レッド", "Modern Red", 0xFCD7D7, 0xFEF3F3, 0xFEEBEB),
    scheme("レッド", "Red", 0xF8CADC, 0xFDEFF5, 0xFEEBEB),
    scheme("ローズ ブライト", "Rose Bright", 0xFFCFDF, 0xFBECF2, 0xFEEBEB),
    scheme("ブルー", "Blue", 0xCAE2F4, 0xEFF6FC, 0xE8F2FA),
    scheme("アイリス パステル", "Iris Pastel", 0xE4DEEE, 0xF7F5FA, 0xF2EEF7),
    scheme("バイオレット レッド ライト", "Violet Red Light", 0xEDD8F0, 0xFAF3FB, 0xF5EBF7),
    scheme("クール ブルー ブライト", "Cool Blue Bright", 0xCAE8EF, 0xEFF8FA, 0xE8F4F8),
    scheme("シーフォーム", "Seafoam", 0xCAEEF0, 0xEFFAFB, 0xE8F7F8),
    scheme("ミント ライト", "Mint Light", 0xCAEDE7, 0xEFFAF8, 0xE8F6F3),
    scheme("グレー", "Gray", 0xE2E1E1, 0xF6F6F6, 0xF0F0F0),
    scheme("グリーン", "Green", 0xCDE2CD, 0xF0F6F0, 0xE8F2E8),
    scheme("オーバーキャスト", "Overcast", 0xE1E1E1, 0xF6F6F6, 0xF0F0F0),
    scheme("ストーム", "Storm", 0xD9D9D8, 0xF4F4F3, 0xEDEDEC),
    scheme("ブルー グレー", "Blue Gray", 0xDFE2E3, 0xF5F6F7, 0xF0F1F2),
    scheme("グレー ダーク", "Gray Dark", 0xD9DADB, 0xF4F4F4, 0xEDEDED),
    scheme("カモフラージュ", "Camouflage", 0xE3E1DD, 0xF7F6F5, 0xF2F1EF),
];

impl Scheme {
    /// WPF の明示色を優先し、色が未指定なら既存のテーマを引き継ぐ。
    pub fn read_shared(d: &serde_json::Value, fallback: Self) -> Self {
        let color = |key: &str| d[key].as_str().and_then(Scheme::rgb_code);
        let main = color("ThemeColorCode");
        let named = COLORS
            .iter()
            .find(|s| d["ThemeColorName"] == s.name || d["ThemeColorName"] == s.key);
        let preset = COLORS
            .iter()
            .find(|s| Some(s.main) == main)
            .or(named)
            .copied()
            .unwrap_or(fallback);
        let primary = main.unwrap_or(preset.main);
        let secondary = color("ThemeSecondaryColorCode").unwrap_or(preset.bar);
        let third = color("ThemeThirdColorCode").unwrap_or_else(|| {
            if primary == preset.main {
                preset.secondary
            } else {
                // WPF の ThemeColor.CalculateLightColor と同じ白70%の補完。
                let light = |channel: u8| ((u16::from(channel) * 3 + 255 * 7) / 10) as u8;
                Color32::from_rgb(light(primary.r()), light(primary.g()), light(primary.b()))
            }
        });
        if named.is_some()
            || main.is_some()
            || d.get("ThemeSecondaryColorCode").is_some()
            || d.get("ThemeThirdColorCode").is_some()
        {
            Scheme::from_colors(primary, secondary, third)
        } else {
            fallback
        }
    }

    /// WPFで保存した個別色も3色そろってプリセットと一致するときだけ同一扱いにする。
    pub fn from_colors(main: Color32, bar: Color32, secondary: Color32) -> Self {
        COLORS
            .iter()
            .find(|c| (c.main, c.bar, c.secondary) == (main, bar, secondary))
            .copied()
            .unwrap_or(Self {
                name: "カスタム",
                key: "Custom",
                main,
                bar,
                secondary,
            })
    }

    pub fn rgb_code(text: &str) -> Option<Color32> {
        let raw = text.strip_prefix('#')?;
        // WPFの不透明な #AARRGGBB と #RRGGBB のみ扱う。透過設定は原本に残す。
        let rgb_text = if raw.len() == 8 && raw.get(..2)?.eq_ignore_ascii_case("ff") {
            raw.get(2..)?
        } else {
            raw
        };
        if rgb_text.len() != 6 || !rgb_text.bytes().all(|ch| ch.is_ascii_hexdigit()) {
            return None;
        }
        Some(rgb(u32::from_str_radix(rgb_text, 16).ok()?))
    }

    pub fn custom(self) -> bool {
        self.key == "Custom"
    }

    /// 表示だけを翻訳する。保存キーはWPF版と同じ英名のままにする。
    pub fn display_name(self) -> &'static str {
        crate::language::tr(self.name)
    }
}

impl Default for Scheme {
    fn default() -> Self {
        COLORS
            .iter()
            .find(|c| c.key == "Blue")
            .copied()
            .unwrap_or(COLORS[0])
    }
}
