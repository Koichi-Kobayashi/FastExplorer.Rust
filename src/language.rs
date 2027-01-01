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
        // WPF版は短縮コードも保存する。旧Rust専用設定の未知値は従来どおり日本語に戻す。
        Self::supported(code).unwrap_or_default()
    }

    fn supported(code: &str) -> Option<Self> {
        // WPF の NormalizeLanguageCode と同じく、地域や文字体系が違っても主言語を使う。
        let primary = code.trim().split('-').next()?;
        Self::all().find(|lang| lang.code()[..2].eq_ignore_ascii_case(primary))
    }

    pub fn shared(code: &str) -> Self {
        Self::supported(code).unwrap_or(Self(1))
    }

    pub fn system() -> Self {
        // Windows の表示言語の主言語を使う。日付・数値の地域設定とは別の値。
        let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
        Self::from_ui_language(id)
    }

    fn from_ui_language(id: u16) -> Self {
        // MAKELANGID の下位10ビットが PRIMARYLANGID。未対応言語はWPFと同じ英語。
        Self::shared(match id & 0x03ff {
            0x11 => "ja",
            0x04 => "zh",
            0x0a => "es",
            0x07 => "de",
            0x0c => "fr",
            0x12 => "ko",
            0x39 => "hi",
            _ => "en",
        })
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

    // 同じワーカーが別の処理にも使われるので、依頼された言語はこの操作だけに適用する。
    pub fn with_active<T>(self, work: impl FnOnce() -> T) -> T {
        struct Restore(Language);
        impl Drop for Restore {
            fn drop(&mut self) {
                self.0.activate();
            }
        }
        let _restore = Restore(self.activate());
        work()
    }

    // 起動直後は、表示言語の読み込みと他の設定のエラーが同じフレームで届く。
    // その場合も読み込んだ言語で表示し、OSが返すエラーやパスはそのまま残す。
    pub fn setting_error(self, label: &str, error: &std::io::Error) -> String {
        self.with_active(|| {
            if error.raw_os_error().is_some() {
                fill(label, error)
            } else {
                fill(label, tr(&error.to_string()))
            }
        })
    }

    // Shell が返した詳細やパスは翻訳せず、操作を開始した画面の言語で説明だけを付ける。
    pub fn open_with_error(self, error: impl std::fmt::Display) -> String {
        self.with_active(|| fill("指定したアプリで開けませんでした。{0}", error))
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

pub fn column_title(column: fast_explorer::entries::Column) -> &'static str {
    use fast_explorer::entries::Column;
    match column {
        Column::Name => tr("名前"),
        Column::Size => tr("サイズ"),
        Column::Kind => tr("種類"),
        Column::Modified => tr("更新日時"),
        Column::Created => tr("作成日時"),
        Column::Cloud => tr("状態"),
        Column::Tags => tr("タグ"),
    }
}

// 一覧のKB列は切り上げ表示だが、ステータスバーは元のバイト数を合計してから変換する。
pub fn status_size(bytes: u128) -> String {
    let (size, unit) = scaled_size(bytes as f64);
    let digits = if size >= 100.0 {
        0
    } else if size >= 10.0 {
        1
    } else {
        2
    };
    let mut text = format!("{size:.digits$} {unit}");
    if digits != 0
        && matches!(
            crate::language::current().code(),
            "de-DE" | "fr-FR" | "es-ES"
        )
        && let Some(pos) = text.find('.')
    {
        text.replace_range(pos..pos + 1, ",");
    }
    text
}

pub fn scaled_size(mut size: f64) -> (f64, &'static str) {
    let mut unit = "B";
    for next in ["KB", "MB", "GB", "TB"] {
        if size < 1024.0 {
            break;
        }
        size /= 1024.0;
        unit = next;
    }
    (size, unit)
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
    fn short_wpf_codes_and_display_languages_match() {
        for (lang, id) in
            Language::all().zip([0x411, 0x809, 0x404, 0x80a, 0x807, 0xc0c, 0x412, 0x439])
        {
            assert_eq!(Language::from_ui_language(id), lang);
            assert_eq!(
                Language::shared(&lang.code()[..2].to_ascii_uppercase()),
                lang
            );
            assert_eq!(Language::parse(lang.code()), lang);
        }
        assert_eq!(Language::from_ui_language(0x410).code(), "en-US");
        assert_eq!(Language::shared("other").code(), "en-US");
        assert_eq!(Language::parse("other").code(), "ja-JP");
    }

    #[test]
    fn regional_wpf_codes_use_the_primary_language_only() {
        for (code, expected) in [
            ("JA-jp", "ja-JP"),
            ("en-GB", "en-US"),
            ("zh-Hant-TW", "zh-Hans"),
            ("es-419", "es-ES"),
            ("de-AT", "de-DE"),
            (" fr-CA ", "fr-FR"),
            ("ko-KP", "ko-KR"),
            ("hi-Deva-IN", "hi-IN"),
        ] {
            assert_eq!(Language::shared(code).code(), expected);
            assert_eq!(Language::parse(code).code(), expected);
        }
        for code in ["", "-fr", "deu", "fr_CA", "it-IT"] {
            assert_eq!(Language::shared(code).code(), "en-US");
            assert_eq!(Language::parse(code).code(), "ja-JP");
        }
    }

    #[test]
    fn open_with_uses_the_request_language_and_keeps_shell_details() {
        let detail = r"C:\資料\{0} & 😀.txt (0x80070002)";
        let previous = current();
        for language in Language::all() {
            let message = language.open_with_error(detail);
            assert!(message.ends_with(detail));
            assert_eq!(message.matches(detail).count(), 1);
            assert_eq!(
                message.starts_with("指定したアプリ"),
                language.code() == "ja-JP"
            );
            assert_eq!(current(), previous);
        }
    }

    #[test]
    fn menus_toolbar_and_filter_hints_resolve_in_every_language() {
        use crate::preferences::{menu::Item, toolbar::Toolbar};
        let toolbar = Toolbar::default();
        let titles = || {
            Item::ALL
                .iter()
                .map(|item| item.title())
                .chain(toolbar.0.iter().map(|(button, _)| button.label()))
                .chain([
                    tr("絞り込み（Ctrl+F）"),
                    tr("この一覧を絞り込む"),
                    tr("検索"),
                    tr("絞り込みを解除"),
                    tr("閉じたタブを開き直す\tCtrl+Shift+T"),
                    tr("ファイルを展開…\tCtrl+E"),
                    tr("ここに展開（スマート）\tCtrl+Shift+E"),
                    tr("{0} へ展開"),
                    tr("別のアプリを選択…"),
                ])
                .collect::<Vec<_>>()
        };
        let keys = Language::default().with_active(titles);
        for language in Language::all() {
            for (key, label) in keys.iter().copied().zip(language.with_active(titles)) {
                assert_eq!(table()[key][language.0], label, "{key} {}", language.code());
                if let Some((_, shortcut)) = key.split_once('\t') {
                    assert!(label.ends_with(shortcut), "{label}");
                }
            }
        }
        Language::shared("hi").with_active(|| {
            assert_eq!(tr("ファイルを展開…\tCtrl+E"), "फ़ाइलें निकालें…\tCtrl+E");
            assert_eq!(
                tr("ここに展開（スマート）\tCtrl+Shift+E"),
                "यहाँ निकालें (स्मार्ट)\tCtrl+Shift+E"
            );
            assert_eq!(fill("{0} へ展開", "資料{0}"), "資料{0} में निकालें");
        });
    }

    #[test]
    fn status_size_uses_the_display_language_without_changing_units() {
        for lang in Language::all() {
            let expected = match lang.code() {
                "de-DE" | "fr-FR" | "es-ES" => "6,03 KB",
                _ => "6.03 KB",
            };
            lang.with_active(|| assert_eq!(status_size(6170), expected));
        }
    }

    #[test]
    fn localized_new_items_are_numbered_without_overwriting_any_files() -> std::io::Result<()> {
        use fast_explorer::shell::NewItem;
        for language in Language::all() {
            let root = tempfile::tempdir()?;
            for (kind, extension) in [(NewItem::Folder, ""), (NewItem::TextFile, ".txt")] {
                let stem = language.with_active(|| tr(kind.default_stem()));
                if language.code() != "ja-JP" {
                    assert_ne!(stem, kind.default_stem());
                }
                let (first, _) = kind.create_localized(root.path(), stem)?;
                let (next, _) = kind.create_localized(root.path(), stem)?;
                assert_eq!(
                    first,
                    std::ffi::OsString::from(format!("{stem}{extension}"))
                );
                assert_eq!(
                    next,
                    std::ffi::OsString::from(format!("{stem} (1){extension}"))
                );
                assert!(root.path().join(&first).try_exists()?);
                assert!(root.path().join(&next).try_exists()?);
                assert!(kind.create_localized(root.path(), r"..\unsafe").is_err());
            }
        }
        Ok(())
    }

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
                "置換は元に戻せません。",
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
    fn worker_language_is_scoped_and_keeps_archive_error_details() {
        let request = Language::parse("en-US");
        std::thread::spawn(move || {
            let before = current();
            let detail = r"C:\検証\{0}😀.txt";
            let message =
                request.with_active(|| fill("確認中に展開先が変更されました。{0}", detail));
            assert_eq!(
                message,
                format!("The destination changed during confirmation. {detail}")
            );
            assert_eq!(current(), before);
        })
        .join()
        .unwrap();
    }

    #[test]
    fn terminal_errors_translate_the_reason_and_leave_windows_details_intact() {
        use fast_explorer::shell::terminal::{Program, open_with};
        // フォルダーでないことを検出したら、実行先を探す前に返る。
        let file = tempfile::NamedTempFile::new().unwrap();
        let error = open_with(Program::Default, file.path()).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotADirectory);
        let os = std::io::Error::from_raw_os_error(3);
        let template = "ターミナルを開けませんでした（{0}）";
        for language in Language::all() {
            let text = language.setting_error(template, &error);
            let reason = language.with_active(|| tr("作業フォルダーを確認してください"));
            assert!(text.contains(reason));
            assert!(
                language
                    .setting_error(template, &os)
                    .contains(&os.to_string())
            );
            if language.code() != "ja-JP" {
                assert_ne!(reason, error.to_string());
                for key in [
                    "メニューを準備できませんでした",
                    "プロパティを表示できませんでした",
                    "指定したアプリを既知のインストール先で見つけられません",
                ] {
                    assert_ne!(language.with_active(|| tr(key)), key);
                }
            }
        }
    }

    #[test]
    fn setting_errors_use_display_language_without_changing_the_cause() {
        let before = current();
        let os = std::io::Error::from_raw_os_error(5);
        let path = r"C:\検証\{0}😀.db";
        for language in Language::all().skip(1) {
            for key in [
                "表示設定を読み書きできません（{0}）",
                "前回の状態を復元できません（{0}）",
                "列設定を読み書きできません（{0}）",
                "タグを読み書きできません（{0}）",
                "お気に入り・履歴を読み書きできません（{0}）",
                "設定を保存できません（{0}）",
            ] {
                let message = language.setting_error(key, &std::io::Error::other(path));
                assert!(message.contains(path));
                assert_ne!(message, key.replace("{0}", path));
                assert!(language.setting_error(key, &os).contains(&os.to_string()));
            }
            let key = "同じ名前のタグがあります";
            let message = language.setting_error(
                "タグを読み書きできません（{0}）",
                &std::io::Error::other(key),
            );
            assert!(message.contains(language.with_active(|| tr(key))));
            assert_eq!(current(), before);
        }
    }

    #[test]
    fn localized_controls_leave_substitutions_untouched() {
        let previous = Language::parse("en-US").activate();
        assert_eq!(tr("設定"), "Settings");
        assert_eq!(column_title(fast_explorer::entries::Column::Name), "Name");
        assert!(fill("「{0}」に追加", "ホーム{0}").contains("ホーム{0}"));
        assert_eq!(tr("未登録"), "未登録");
        previous.activate();
    }
}
