//! 画面の固定文言だけを翻訳する。パスやタグ、設定の保存キーは表示言語に依存しない。
use std::{cell::Cell, collections::HashMap, sync::OnceLock};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Language(usize);

// インデックスは翻訳ファイルの列に対応する。設定には将来も変わらない言語コードを保存する。
const LANGUAGES: [(&str, &str); 8] = [
    ("ja-JP", "日本語"),
    ("en-US", "English"),
    ("zh-Hans", "简体中文 (Chinese)"),
    ("es-ES", "Español"),
    ("de-DE", "Deutsch"),
    ("fr-FR", "Français"),
    ("ko-KR", "Korean"),
    ("hi-IN", "Hindi"),
];

thread_local! {
    // egui と右クリックメニューは同じUIスレッドで描画する。
    static CURRENT: Cell<Language> = const { Cell::new(Language(0)) };
}

impl Language {
    pub fn all() -> impl Iterator<Item = Self> {
        (0..LANGUAGES.len()).map(Self)
    }

    pub fn parse(code: &str) -> Self {
        Self::all()
            .find(|lang| lang.code().eq_ignore_ascii_case(code))
            .unwrap_or_default()
    }

    pub fn code(self) -> &'static str {
        LANGUAGES[self.0].0
    }
    pub fn name(self) -> &'static str {
        LANGUAGES[self.0].1
    }

    pub fn font(self) -> Option<(&'static str, u32)> {
        match self.code() {
            "zh-Hans" => Some(("msyh.ttc", 1)),
            "ko-KR" => Some(("malgun.ttf", 0)),
            "hi-IN" => Some(("Nirmala.ttc", 0)),
            _ => None,
        }
    }

    pub fn activate(self) -> Self {
        CURRENT.replace(self)
    }
}

const LABELS: &str = include_str!("labels.txt");
type Row = [&'static str; LANGUAGES.len()];

// 日本語のままなら辞書は作らない。各文字列は実行ファイルに含まれる同じ領域を参照する。
fn table() -> &'static HashMap<&'static str, Row> {
    static TABLE: OnceLock<HashMap<&str, Row>> = OnceLock::new();
    TABLE.get_or_init(|| {
        LABELS
            .lines()
            .skip(1)
            .filter_map(|line| {
                let mut cells = line.split('|');
                let row: Row = std::array::from_fn(|_| cells.next().unwrap_or_default());
                if row.contains(&"") || cells.next().is_some() {
                    return None;
                }
                Some((row[0], row))
            })
            .collect()
    })
}

// 既知のフォルダーが別の言語で保存されていても、既定の表示名だけを翻訳する。
pub fn is_translation(label: &str, name: &str) -> bool {
    table().get(label).is_some_and(|row| row.contains(&name))
}

pub fn current() -> Language {
    CURRENT.get()
}

pub fn item_count(n: usize) -> String {
    if n == 1 {
        tr("1 項目").to_owned()
    } else {
        format!("{n} {}", tr("項目"))
    }
}

pub fn selected_count(n: usize) -> String {
    if n == 1 {
        tr("1 個の項目を選択").to_owned()
    } else {
        fill("{0} 個の項目を選択", n)
    }
}

pub fn tr(label: &str) -> &str {
    let language = CURRENT.get();
    if language.0 == 0 {
        return label;
    }
    table().get(label).map_or(label, |row| row[language.0])
}

// 値の中に {0} が含まれても、置き換えは1回だけ。
pub fn fill(label: &str, value: impl std::fmt::Display) -> String {
    tr(label).replace("{0}", &value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resources_are_unique_and_keep_format_parameters() {
        assert_eq!(
            LABELS.lines().next().unwrap(),
            Language::all()
                .map(Language::code)
                .collect::<Vec<_>>()
                .join("|")
        );
        assert_eq!(table().len(), LABELS.lines().count() - 1);
        for (key, row) in table() {
            for cell in row {
                for token in ["{0}", "\t"] {
                    assert_eq!(
                        key.matches(token).count(),
                        cell.matches(token).count(),
                        "{key} -> {cell}"
                    );
                }
            }
        }
    }

    #[test]
    fn theme_and_confirmation_labels_cover_all_languages() {
        let previous = current();
        for lang in Language::all() {
            lang.activate();
            for &color in crate::preferences::colors::COLORS {
                assert!(table().contains_key(color.name));
                if lang.code() == "en-US" {
                    assert_eq!(color.display_name(), color.key);
                } else if lang != Language::default() {
                    assert_ne!(color.display_name(), color.name);
                }
            }
            for key in [
                "選択した項目を元の場所に復元しますか？",
                "選択した項目を完全に削除しますか？ この操作は取り消せません。",
                "操作が完了しました",
                "復元された項目を確認できません",
            ] {
                assert!(table().contains_key(key));
            }
        }
        previous.activate();
    }

    #[test]
    fn file_and_tab_messages_translate_without_changing_details() {
        let previous = current();
        let long_name = "文".repeat(256);
        let detail = r"C:\検証\名前{0}😀.txt";
        for lang in Language::all().skip(1) {
            lang.activate();
            // 実際の検証処理が返すエラーを使い、文言の変更による翻訳漏れも検出する。
            for name in ["", "末尾.", "NUL.txt", "a?b", long_name.as_str()] {
                let error = fast_explorer::shell::validate_name(name)
                    .unwrap_err()
                    .to_string();
                assert_ne!(tr(&error), error, "{} {name}", lang.code());
            }
            for key in [
                "同期状態とローカルの情報が一致しません",
                "別のウィンドウに複製しました。元のタブは保持します",
                "同じ名前のファイルまたはフォルダーが既に存在します。",
                "比較できません。スキップまたはキャンセルしてください。",
                "結合元フォルダーのアクセス権が異なります",
                "移動元のフォルダーが入れ替わりました",
            ] {
                assert_ne!(tr(key), key, "{} {key}", lang.code());
            }
            for key in [
                "別のウィンドウに渡せませんでした（{0}）",
                "新しいウィンドウで開けませんでした（{0}）",
                "タブを復元できませんでした（{0}）",
            ] {
                assert_ne!(tr(key), key, "{} {key}", lang.code());
                assert!(fill(key, detail).contains(detail));
            }
            for key in ["同じ名前のファイルが {0} 件あります", "未選択 {0} 件"] {
                assert_ne!(tr(key), key, "{} {key}", lang.code());
                assert!(fill(key, 27).contains("27"));
            }
        }
        previous.activate();
    }

    #[test]
    fn localized_controls_leave_substitutions_untouched() {
        let previous = Language::parse("en-US").activate();
        assert_eq!(tr("設定"), "Settings");
        assert_eq!(
            crate::columns::title(fast_explorer::entries::Column::Name),
            "Name"
        );
        assert!(fill("「{0}」に追加", "ホーム{0}").contains("ホーム{0}"));
        assert_eq!(tr("未登録"), "未登録");
        previous.activate();
    }
}
