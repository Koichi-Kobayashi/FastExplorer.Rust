//! 一覧と外観の設定。サイドメニューの幅はドラッグ終了時にも保存する。
pub mod colors;
pub mod menu;
pub mod toolbar;
use crate::background::Design;
use eframe::egui::ThemePreference;
use std::{fs, io, path::Path};

pub const SIDEBAR_MIN: u16 = 160;
pub const SIDEBAR_MAX: u16 = 480;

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

/// 非表示タブはタブ数が多いときだけ更新を休むのがWPF版の既定動作。
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BackgroundRefresh {
    AlwaysUpdate,
    #[default]
    WhenManyTabs,
    AlwaysPause,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RefreshPolicy {
    pub mode: BackgroundRefresh,
    pub threshold: usize,
}

impl Default for RefreshPolicy {
    fn default() -> Self {
        Self {
            mode: BackgroundRefresh::WhenManyTabs,
            threshold: 5,
        }
    }
}

impl RefreshPolicy {
    pub fn keep_updated(self, tabs: usize) -> bool {
        match self.mode {
            BackgroundRefresh::AlwaysUpdate => true,
            BackgroundRefresh::WhenManyTabs => tabs < self.threshold,
            BackgroundRefresh::AlwaysPause => false,
        }
    }
}

/// WPF と同じく、値が未設定なら最近のフォルダーを最大 10 件記憶する。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecentFolderLimit(usize);

impl RecentFolderLimit {
    pub const MAX: usize = 10;

    pub fn new(value: i64) -> Self {
        Self(value.clamp(1, Self::MAX as i64) as usize)
    }

    pub fn get(self) -> usize {
        self.0
    }
}

impl Default for RecentFolderLimit {
    fn default() -> Self {
        Self(Self::MAX)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Preferences {
    // WPF には開閉状態だけがある。幅が未設定なら WPF と同じ既定幅を使う。
    pub sidebar_width: Option<u16>,
    pub refresh: RefreshPolicy,
    pub swipe: bool,
    pub mouse_parent: bool,
    // WPF 版の IsCommandBarVisible と同じ向きで保持。初期状態では非表示。
    pub show_command: bool,
    pub toolbar: toolbar::Toolbar,
    pub dates: crate::dates::Format,
    pub full_row: bool,
    pub explorer_order: bool,
    pub toggle_blank: bool,
    pub menu: menu::Favorites,
    pub hide_legacy: bool,
    pub scheme: colors::Scheme,
    pub dialog_bounds: Option<[i32; 4]>,
    pub language: crate::language::Language,
    pub theme: ThemePreference,
    pub density: Density,
    pub horizontal_lines: bool,
    pub vertical_lines: bool,
    pub after_selected: bool,
    pub hide_quick: bool,
    pub recent_folders: RecentFolderLimit,
    pub hide_pc: bool,
    pub hide_network: bool,
    pub hide_recent: bool,
    pub hide_windows_history: bool,
}

fn parse_dialog_bounds(value: &str) -> Option<[i32; 4]> {
    let mut parts = value.split(',');
    let mut bounds = [0; 4];
    for coordinate in &mut bounds {
        *coordinate = parts.next()?.parse().ok()?;
    }
    parts.next().is_none().then_some(bounds)
}

impl Preferences {
    fn parse(text: &str) -> Self {
        let mut value = Self::default();
        if !text.lines().any(|l| {
            l.strip_prefix("language=")
                .is_some_and(|v| !v.trim().is_empty())
        }) {
            value.language = crate::language::Language::system();
        }
        for line in text.lines() {
            let Some((key, v)) = line.split_once('=') else {
                continue;
            };
            match key {
                "sidebar_width" => {
                    value.sidebar_width = v
                        .parse::<u16>()
                        .ok()
                        .map(|w| w.clamp(SIDEBAR_MIN, SIDEBAR_MAX));
                }
                "dialog_bounds" => {
                    if let Some([x, y, w, h]) = parse_dialog_bounds(v)
                        && w > 0
                        && h > 0
                    {
                        value.dialog_bounds = Some([x, y, w, h]);
                    }
                }
                "language" if !v.trim().is_empty() => {
                    value.language = crate::language::Language::parse(v)
                }
                "toolbar" => value.toolbar = toolbar::Toolbar::parse(v),
                "hide_command" => value.show_command = v == "false",
                // 旧 mouse_history=false は設定を触らなくても保存されていた。
                // 旧版からの更新時も履歴を既定にし、新たに親移動を選んだ場合だけ区別する。
                "mouse_parent" => value.mouse_parent = v == "true",
                "background_refresh" => {
                    value.refresh.mode = match v {
                        "AlwaysPause" => BackgroundRefresh::AlwaysPause,
                        "AlwaysUpdate" => BackgroundRefresh::AlwaysUpdate,
                        _ => BackgroundRefresh::WhenManyTabs,
                    }
                }
                "refresh_threshold" => {
                    value.refresh.threshold = v.parse::<usize>().unwrap_or(5).clamp(2, 100)
                }
                "swipe" => value.swipe = v == "true",
                "dates" => {
                    value.dates = match v {
                        "System" => crate::dates::Format::System,
                        "Universal" => crate::dates::Format::Universal,
                        _ => crate::dates::Format::App,
                    }
                }
                "full_row" => value.full_row = v == "true",
                "explorer_order" => value.explorer_order = v == "true",
                "toggle_blank" => value.toggle_blank = v == "true",
                "menu" => value.menu = menu::Favorites::parse(v),
                "hide_legacy" => value.hide_legacy = v == "true",
                "color" => {
                    if let Some(scheme) = colors::COLORS.iter().find(|c| c.key == v) {
                        value.scheme = *scheme;
                    }
                }
                "custom_colors" => {
                    let mut parts = v.split(',').map(colors::Scheme::rgb_code);
                    if let (Some(Some(main)), Some(Some(bar)), Some(Some(secondary)), None) =
                        (parts.next(), parts.next(), parts.next(), parts.next())
                    {
                        value.scheme = colors::Scheme::from_colors(main, bar, secondary);
                    }
                }
                "theme" => {
                    value.theme = match v {
                        "Light" => ThemePreference::Light,
                        "Dark" => ThemePreference::Dark,
                        _ => ThemePreference::System,
                    }
                }
                "density" => {
                    value.density = match v {
                        "Compact" => Density::Compact,
                        "Comfortable" => Density::Comfortable,
                        _ => Density::Standard,
                    }
                }
                "horizontal" => value.horizontal_lines = v == "true",
                "vertical" => value.vertical_lines = v == "true",
                "after_selected" => value.after_selected = v == "true",
                "hide_quick" => value.hide_quick = v == "true",
                "recent_folders" => {
                    if let Ok(limit) = v.parse() {
                        value.recent_folders = RecentFolderLimit::new(limit);
                    }
                }
                "hide_pc" => value.hide_pc = v == "true",
                "hide_network" => value.hide_network = v == "true",
                "hide_recent" => value.hide_recent = v == "true",
                "hide_windows_history" => value.hide_windows_history = v == "true",
                _ => {}
            }
        }
        value
    }

    pub fn read(file: &Path) -> io::Result<(Self, Design)> {
        match fs::read_to_string(file) {
            Ok(text) => Ok((Self::parse(&text), Design::parse(&text))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                Ok((Self::parse(""), Design::default()))
            }
            Err(e) => Err(e),
        }
    }

    fn encode(self) -> String {
        let mut text = format!(
            "language={}\ndialog_bounds={}\nbackground_refresh={:?}\nrefresh_threshold={}\ntoolbar={}\nhide_command={}\nswipe={}\nmouse_parent={}\ndates={:?}\nfull_row={}\nexplorer_order={}\ntoggle_blank={}\nmenu={}\nhide_legacy={}\ncolor={}\ntheme={:?}\ndensity={:?}\nhorizontal={}\nvertical={}\nafter_selected={}\nhide_quick={}\nhide_pc={}\nhide_network={}\nhide_recent={}\nhide_windows_history={}\n",
            self.language.code(),
            self.dialog_bounds
                .map(|[x, y, w, h]| format!("{x},{y},{w},{h}"))
                .unwrap_or_default(),
            self.refresh.mode,
            self.refresh.threshold,
            self.toolbar.encode(),
            !self.show_command,
            self.swipe,
            self.mouse_parent,
            self.dates,
            self.full_row,
            self.explorer_order,
            self.toggle_blank,
            self.menu.encode(),
            self.hide_legacy,
            self.scheme.key,
            self.theme,
            self.density,
            self.horizontal_lines,
            self.vertical_lines,
            self.after_selected,
            self.hide_quick,
            self.hide_pc,
            self.hide_network,
            self.hide_recent,
            self.hide_windows_history
        );
        text.push_str(&format!("recent_folders={}\n", self.recent_folders.get()));
        if self.scheme.custom() {
            let code =
                |c: eframe::egui::Color32| format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
            text.push_str(&format!(
                "custom_colors={},{},{}\n",
                code(self.scheme.main),
                code(self.scheme.bar),
                code(self.scheme.secondary)
            ));
        }
        if let Some(width) = self.sidebar_width {
            text.push_str(&format!("sidebar_width={width}\n"));
        }
        text
    }

    pub fn save(self, file: &Path, design: &Design) -> io::Result<()> {
        // 既定値へ戻すと出力されなくなるキーだけは古い行も消す。
        // 旧版の resident など、今の版が扱わない項目はそのまま残す。
        Self::save_fields(
            file,
            &(self.encode() + &design.encode()),
            &["custom_colors", "sidebar_width", "opacity_fraction"],
        )
    }

    // ドラッグ完了時は、別の窓で変更された設定や背景を古い値で上書きしない。
    pub fn save_sidebar_width(file: &Path, width: u16) -> io::Result<()> {
        Self::save_line(file, "sidebar_width", &width.to_string())
    }

    // 言語は選択時に保存する。他のページで編集中の項目は「保存」まで書き込まない。
    pub fn save_language(file: &Path, language: crate::language::Language) -> io::Result<()> {
        Self::save_line(file, "language", language.code())
    }

    fn save_line(file: &Path, key: &str, value: &str) -> io::Result<()> {
        Self::save_fields(file, &format!("{key}={value}\n"), &[])
    }

    fn save_fields(file: &Path, updates: &str, optional: &[&str]) -> io::Result<()> {
        let _lock = crate::settings::lock(file)?;
        let mut text = String::new();
        match fs::read_to_string(file) {
            Ok(current) => {
                let replaced: std::collections::HashSet<_> = updates
                    .lines()
                    .filter_map(|line| line.split_once('=').map(|(key, _)| key))
                    .chain(optional.iter().copied())
                    .collect();
                for line in current.lines() {
                    if line
                        .split_once('=')
                        .is_some_and(|(key, _)| replaced.contains(key))
                    {
                        continue;
                    }
                    text.push_str(line);
                    text.push('\n');
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        text.push_str(updates);
        Self::replace(file, &text)
    }

    fn replace(file: &Path, text: &str) -> io::Result<()> {
        let tmp = file.with_extension("tmp");
        fs::write(&tmp, text)?;
        fs::rename(tmp, file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_background_flag_is_inert_and_unknown_settings_survive_reset() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("preferences-v1.txt");
        let defaults = Preferences::default();
        defaults.save(&file, &Design::default())?;
        assert!(!fs::read_to_string(&file)?.contains("resident="));
        for old in ["true", "false", "future"] {
            let opaque = format!("resident={old}\nfuture=a=b\n");
            fs::write(
                &file,
                format!(
                    "{opaque}swipe=true\nsidebar_width=321\ncustom_colors=#123456,#abcdef,#654321\nopacity_fraction=0.125\n"
                ),
            )?;
            assert_eq!(Preferences::parse(&opaque), Preferences::parse(""));
            Preferences::save_sidebar_width(&file, 317)?;
            assert!(fs::read_to_string(&file)?.contains(&opaque));
            defaults.save(&file, &Design::default())?;
            let saved = fs::read_to_string(&file)?;
            assert!(saved.contains(&opaque));
            assert_eq!(saved.matches("resident=").count(), 1);
            assert_eq!(saved.matches("swipe=").count(), 1);
            assert_eq!(Preferences::read(&file)?, (defaults, Design::default()));
            for old_key in ["sidebar_width=", "custom_colors=", "opacity_fraction="] {
                assert!(!saved.contains(old_key));
            }
        }
        Ok(())
    }

    #[test]
    fn recent_folder_limit_uses_wpf_bounds_and_round_trips() {
        assert_eq!(Preferences::default().recent_folders.get(), 10);
        for (raw, expected) in [("-1", 1), ("4", 4), ("32", 10), ("invalid", 10)] {
            let prefs = Preferences::parse(&format!("recent_folders={raw}"));
            assert_eq!(prefs.recent_folders.get(), expected);
            assert_eq!(Preferences::parse(&prefs.encode()), prefs);
        }
    }

    #[test]
    fn sidebar_width_round_trips_without_replacing_other_settings() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let file = folder.path().join("preferences-v1.txt");
        assert_eq!(Preferences::read(&file)?.0.sidebar_width, None);
        Preferences::save_sidebar_width(&file, 300)?;
        assert_eq!(Preferences::read(&file)?.0.sidebar_width, Some(300));
        fs::write(&file, "language=en-US\nsidebar_width=300\nfuture=keep\n")?;
        Preferences::save_sidebar_width(&file, 314)?;
        let text = fs::read_to_string(&file)?;
        assert!(text.contains("future=keep"));
        assert_eq!(text.matches("sidebar_width=").count(), 1);
        let (prefs, design) = Preferences::read(&file)?;
        assert_eq!(prefs.language.code(), "en-US");
        assert_eq!(prefs.sidebar_width, Some(314));
        prefs.save(&file, &design)?;
        assert_eq!(Preferences::read(&file)?.0.sidebar_width, Some(314));
        assert_eq!(
            Preferences::parse("sidebar_width=0").sidebar_width,
            Some(SIDEBAR_MIN)
        );
        assert_eq!(
            Preferences::parse("sidebar_width=999").sidebar_width,
            Some(SIDEBAR_MAX)
        );
        Ok(())
    }

    #[test]
    fn language_uses_a_stable_code_and_falls_back_to_japanese() {
        for language in crate::language::Language::all() {
            let value = Preferences {
                language,
                ..Default::default()
            };
            assert_eq!(Preferences::parse(&value.encode()), value);
        }
        assert_eq!(
            Preferences::parse("language=other").language.code(),
            "ja-JP"
        );
    }

    #[test]
    fn settings_dialog_placement_round_trip() {
        let prefs = Preferences {
            dialog_bounds: Some([-301, 72, 915, 580]),
            ..Default::default()
        };
        assert_eq!(Preferences::parse(&prefs.encode()), prefs);
        for bad in ["", "bad", "0,0,15", "1,2,3,4,5", "0,0,0,9", "1,2,3,-1"] {
            assert_eq!(
                Preferences::parse(&format!("dialog_bounds={bad}")).dialog_bounds,
                None
            );
        }
    }

    #[test]
    fn custom_colors_round_trip_without_turning_into_a_preset() {
        let value = Preferences::parse("color=Custom\ncustom_colors=#012345,#abcdef,#FEDCBA");
        assert!(value.scheme.custom());
        assert_eq!(Preferences::parse(&value.encode()), value);
    }

    #[test]
    fn theme_colors_round_trip_by_name() {
        for &scheme in colors::COLORS {
            let pref = Preferences {
                scheme,
                ..Default::default()
            };
            assert_eq!(Preferences::parse(&pref.encode()), pref);
        }
        assert_eq!(Preferences::parse("color=unknown").scheme.key, "Blue");
    }
    #[test]
    fn hidden_tab_refresh_tracks_the_total_tab_count() {
        let mut prefs = Preferences::default();
        assert!(prefs.refresh.keep_updated(4));
        assert!(!prefs.refresh.keep_updated(5));
        for (mode, expected) in [
            (BackgroundRefresh::AlwaysPause, false),
            (BackgroundRefresh::AlwaysUpdate, true),
        ] {
            prefs.refresh = RefreshPolicy {
                mode,
                threshold: 10,
            };
            let saved = Preferences::parse(&prefs.encode());
            assert_eq!(saved, prefs);
            assert_eq!(saved.refresh.keep_updated(2), expected);
            assert_eq!(saved.refresh.keep_updated(100), expected);
        }
        assert_eq!(
            Preferences::parse("refresh_threshold=0").refresh.threshold,
            2
        );
        assert_eq!(
            Preferences::parse("refresh_threshold=101")
                .refresh
                .threshold,
            100
        );
    }

    #[test]
    fn mouse_history_is_the_default_even_after_an_upgrade() {
        for saved in ["", "mouse_history=false", "mouse_history=true"] {
            assert!(!Preferences::parse(saved).mouse_parent);
        }
        let opt_in = Preferences::parse("mouse_parent=true");
        assert!(Preferences::parse(&opt_in.encode()).mouse_parent);
    }

    #[test]
    fn invalid_density_does_not_reset_other_options() {
        let mut pref = Preferences::parse(
            "theme=Dark\ndensity=unknown\nvertical=true\nhorizontal=true\nafter_selected=true\nhide_windows_history=true",
        );
        assert_eq!(pref.density, Density::Standard);
        assert_eq!(pref.theme, ThemePreference::Dark);
        assert!(
            pref.vertical_lines
                && pref.horizontal_lines
                && pref.after_selected
                && pref.hide_windows_history
        );
        pref.density = Density::Compact;
        assert!(!pref.toggle_blank);
        pref.toggle_blank = true;
        assert!(!pref.swipe);
        pref.swipe = true;
        pref.mouse_parent = true;
        pref.hide_quick = true;
        pref.hide_pc = true;
        pref.hide_recent = true;
        pref.hide_network = true;
        assert!(!pref.show_command);
        assert!(Preferences::parse("hide_command=false").show_command);
        assert!(!Preferences::parse("hide_command=true").show_command);
        pref.show_command = true;
        pref.toolbar = toolbar::Toolbar::parse("Copy,Cut,-Paste");
        pref.full_row = true;
        assert!(!pref.explorer_order);
        pref.explorer_order = true;
        pref.dates = crate::dates::Format::Universal;
        assert_eq!(Preferences::parse(&pref.encode()), pref);
    }
}
