//! 一覧のグループ分け。タブ自体のグループとは独立した機能。
//! 並び順が決まった後、ワーカーで同じ見出しの項目をまとめる。
use super::*;
use crate::keyboard::{GroupKey, Movement};
use windows::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::Time::SystemTimeToFileTime,
};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    #[default]
    None,
    Name,
    Kind,
    Date,
}

// 名前の条件と組み合わせられる、タブごとの表示対象。二つの種別を同時に指定しない。
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    #[default]
    All,
    Files,
    Folders,
}

impl Scope {
    pub fn label(self) -> &'static str {
        crate::language::tr(match self {
            Self::All => "ファイルとフォルダー",
            Self::Files => "ファイルのみ",
            Self::Folders => "フォルダーのみ",
        })
    }

    pub(super) fn accepts(self, entry: &Entry) -> bool {
        match self {
            Self::All => true,
            Self::Files => !entry.directory,
            Self::Folders => entry.directory,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub scope: Scope,
    pub by: By,
    pub downloads: bool,
    pub hide_hidden: bool,
    pub folded: std::collections::BTreeSet<String>,
}

impl Settings {
    pub(super) fn includes(&self, entry: &Entry) -> bool {
        (!self.hide_hidden || !entry.hidden) && self.scope.accepts(entry)
    }
}

// WPF 版と同様、ダウンロードに入るときだけ更新日時の新しい順にする。
pub(super) fn opening_sort(current: Sort, downloads: bool, keep_order: bool) -> Sort {
    if downloads && !keep_order {
        Sort {
            column: Column::Modified,
            descending: true,
        }
    } else {
        current
    }
}

// 折りたたみの反映は非同期。表示順が変わっても別の見出しを選ばないよう名前も持つ。
pub struct Focus {
    pub index: usize,
    label: String,
    pub reveal: bool,
    select_on_open: bool,
}

fn name_group(first: Option<char>) -> String {
    use unicode_general_category::{GeneralCategory::*, get_general_category};
    let Some(c) = first else { return "?".into() };
    // WPF の Rune.IsLetter / Rune.IsDigit に合わせる。上付き数字やローマ数字は記号側。
    match get_general_category(c) {
        UppercaseLetter | LowercaseLetter | TitlecaseLetter | ModifierLetter | OtherLetter => {
            let mut upper = c.to_uppercase();
            let first = upper.next().unwrap_or(c);
            // Rune 1文字の変換では ß のような複数文字への展開は行わない。
            if upper.next().is_some() { c } else { first }.to_string()
        }
        DecimalNumber => "0-9".into(),
        _ => "#".into(),
    }
}

impl Tab {
    pub(super) fn clear_list_focus(&mut self) {
        self.section_focus = None;
        self.row_focus = false;
    }

    fn accepts_list_keys(&self) -> bool {
        !self.loading
            && !self.filtering()
            && self.bin.is_none()
            && self.mode == view::grid::Mode::Details
    }

    pub(super) fn focus_row(&mut self, motion: Movement) {
        if self.bin.is_some() || self.mode != view::grid::Mode::Details {
            if matches!(motion, Movement::First | Movement::Last) {
                self.move_cursor(motion, false);
            }
            return;
        }
        if !self.accepts_list_keys() {
            return;
        }
        let Some((position, index)) = self.cursor_target(motion) else {
            return;
        };
        // Ctrlで動かすのは現在行だけ。複数選択と次のShift選択の始点は変えない。
        self.cursor = Some(index);
        self.reveal_position = Some(position);
        self.last_click = None;
        self.row_focus = true;
    }

    pub(super) fn toggle_cursor(&mut self) {
        if self.accepts_list_keys()
            && let Some(index) = self.cursor
            && self.order.visible.contains(&index)
        {
            self.select(index, true, false);
            self.row_focus = true;
        }
    }

    pub(super) fn group_key(&mut self, action: GroupKey, ctx: &Workers) {
        let groups = &self.order.sections;
        if !self.accepts_list_keys() || groups.is_empty() {
            return;
        }
        if self.section_focus.is_none() && matches!(action, GroupKey::Select) {
            return;
        }
        let mut index = self
            .section_focus
            .as_ref()
            .map(|f| f.index)
            .or_else(|| {
                let cursor = self.cursor?;
                let pos = self.order.visible.iter().position(|&i| i == cursor)?;
                groups.partition_point(|s| s.start <= pos).checked_sub(1)
            })
            .unwrap_or(0);
        if let GroupKey::Step(delta) = action {
            index = index.saturating_add_signed(delta).min(groups.len() - 1);
        }
        let Some(section) = groups.get(index) else {
            return;
        };
        self.row_focus = false;
        self.reveal_position = None;
        self.section_focus = Some(Focus {
            index,
            label: section.label.clone(),
            reveal: true,
            select_on_open: matches!(action, GroupKey::Select),
        });
        let expand = match action {
            GroupKey::Step(_) => return,
            GroupKey::Expand(expand) => expand,
            GroupKey::Select => true,
        };
        if expand == section.folded {
            if expand {
                self.grouping.folded.remove(&section.label);
            } else {
                self.grouping.folded.insert(section.label.clone());
            }
            self.request_order(ctx);
        } else {
            self.restore_section_focus();
        }
    }

    pub(super) fn restore_section_focus(&mut self) {
        let Some(mut focus) = self.section_focus.take() else {
            return;
        };
        let Some(index) = self
            .order
            .sections
            .iter()
            .position(|s| s.label == focus.label)
        else {
            return;
        };
        focus.index = index;
        let section = &self.order.sections[index];
        if std::mem::take(&mut focus.select_on_open) && !section.folded {
            self.select_marquee(section.start..section.start + section.count, false, false);
        }
        self.section_focus = Some(focus);
    }
}

pub struct Section {
    pub row: usize,
    pub label: String,
    pub count: usize,
    pub start: usize,
    pub folded: bool,
}

impl Section {
    // ワーカーが作る見出しは並び順や開閉状態のキーでもある。描画時だけ翻訳する。
    pub fn title(&self) -> String {
        let key = self.label.as_str();
        let label = if DAYS.contains(&key) || matches!(key, "ファイル" | "フォルダー") {
            crate::language::tr(key)
        } else {
            key
        };
        format!("{label} ({})", self.count)
    }
}

// Windowsの暦変換にローカルの日付だけを渡す。夏時間の切り替わりでも1日は1として扱う。
fn day(mut d: SYSTEMTIME) -> u64 {
    d.wHour = 0;
    d.wMinute = 0;
    d.wSecond = 0;
    d.wMilliseconds = 0;
    let mut t = FILETIME::default();
    if unsafe { SystemTimeToFileTime(&d, &mut t) }.is_err() {
        return 0;
    }
    ((u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)) / 864_000_000_000
}

const DAYS: [&str; 9] = [
    "未来",
    "今日",
    "昨日",
    "今週",
    "先週",
    "今月",
    "先月",
    "今年",
    "それ以前",
];

struct Calendar {
    today: u64,
    week: u64,
    month: u32,
}

impl Calendar {
    fn new(today: SYSTEMTIME) -> Self {
        let now = day(today);
        Self {
            today: now,
            week: now.saturating_sub(today.wDayOfWeek.into()),
            month: month(today),
        }
    }
    fn bucket(&self, date: SYSTEMTIME, downloads: bool) -> usize {
        let value = day(date);
        if value > self.today {
            0
        } else if value == self.today {
            1
        } else if value + 1 == self.today {
            2
        } else if value >= self.week {
            3
        } else if downloads && value + 7 >= self.week {
            4
        } else if month(date) == self.month {
            5
        } else if downloads && month(date) + 1 == self.month {
            6
        } else if u32::from(date.wYear) == self.month / 12 {
            7
        } else {
            8
        }
    }
}

fn month(d: SYSTEMTIME) -> u32 {
    u32::from(d.wYear) * 12 + u32::from(d.wMonth.saturating_sub(1))
}

impl ListOrder {
    pub fn lines(&self) -> usize {
        self.visible.len() + self.sections.len()
    }
    // 画面上の行番号には見出しも含まれる。ファイル操作に渡すのは項目の番号だけ。
    pub fn before(&self, line: usize) -> usize {
        line.saturating_sub(self.sections.partition_point(|g| g.row < line))
            .min(self.visible.len())
    }
    pub fn section(&self, line: usize) -> Option<usize> {
        self.sections.binary_search_by_key(&line, |s| s.row).ok()
    }
    pub fn line(&self, pos: usize) -> usize {
        pos + self.sections.partition_point(|g| g.start <= pos)
    }
    pub(super) fn group(
        &mut self,
        entries: &[Entry],
        mut settings: Settings,
        reveal: Option<usize>,
        cancel: impl Fn() -> bool,
    ) {
        // /hidden では元の整列済み配列を保持する。絞り込みやグループ化と併用できる。
        if settings.hide_hidden || settings.scope != Scope::All {
            let mut visible = Vec::with_capacity(self.visible.len());
            for &index in self.visible.iter() {
                if cancel() {
                    return;
                }
                if settings.includes(&entries[index]) {
                    visible.push(index);
                }
            }
            self.totals = SelectionTotals::from_rows(entries, &visible, &cancel);
            self.visible = Arc::new(visible);
        }
        if settings.by == By::None {
            self.grouping = settings;
            return;
        }
        let calendar = Calendar::new(crate::dates::Clock::new(Default::default()).today);
        let mut positions = HashMap::new();
        let mut groups = Vec::<(String, Vec<usize>)>::new();
        let mut last_time = None;
        for &idx in self.visible.iter() {
            if cancel() {
                return;
            }
            let item = &entries[idx];
            let name = match settings.by {
                By::None => return,
                By::Name => name_group(item.name.to_string_lossy().chars().next()),
                By::Kind => {
                    if item.kind_extension().is_empty() {
                        item.kind().to_owned()
                    } else {
                        format!(".{}", item.kind_extension())
                    }
                }
                By::Date => {
                    let k = match last_time {
                        Some((time, k)) if item.modified == time => k,
                        _ => calendar.bucket(
                            entries::local_time(item.modified).unwrap_or_default(),
                            settings.downloads,
                        ),
                    };
                    last_time = Some((item.modified, k));
                    DAYS[k].to_owned()
                }
            };
            if Some(idx) == reveal {
                settings.folded.remove(&name);
            }
            let slot = *positions.entry(name).or_insert_with_key(|label| {
                groups.push((label.clone(), Vec::new()));
                groups.len() - 1
            });
            groups[slot].1.push(idx);
        }
        if settings.downloads && settings.by == By::Date {
            groups.sort_by_key(|(name, _)| DAYS.iter().position(|d| *d == name));
        }
        let mut visible = Vec::with_capacity(self.visible.len());
        for (label, mut members) in groups {
            let folded = settings.folded.contains(&label);
            self.sections.push(Section {
                row: visible.len() + self.sections.len(),
                label,
                count: members.len(),
                start: visible.len(),
                folded,
            });
            if !folded {
                visible.append(&mut members)
            }
        }
        if !settings.folded.is_empty() {
            self.totals = SelectionTotals::from_rows(entries, &visible, cancel);
        }
        self.visible = Arc::new(visible);
        self.grouping = settings;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_titles_follow_the_ui_language_without_changing_fold_keys() {
        for key in DAYS
            .into_iter()
            .chain(["フォルダー", "ファイル", ".今日", "A"])
        {
            let section = Section {
                row: 0,
                label: key.to_owned(),
                count: 3,
                start: 0,
                folded: true,
            };
            for language in crate::language::Language::all() {
                language.with_active(|| {
                    let title = section.title();
                    let label = title.strip_suffix(" (3)").unwrap();
                    if matches!(key, ".今日" | "A") || language.code() == "ja-JP" {
                        assert_eq!(label, key);
                    } else {
                        assert_eq!(label, crate::language::tr(key));
                        // 中国語の「未来」は日本語と同じ表記。
                        if (language.code(), key) != ("zh-Hans", "未来") {
                            assert_ne!(label, key);
                        }
                    }
                    assert_eq!(section.label, key);
                });
            }
        }
    }

    #[test]
    fn downloads_initial_order_does_not_override_refresh_or_saved_sort() {
        let current = Sort {
            column: Column::Size,
            descending: false,
        };
        let initial = opening_sort(current, true, false);
        assert_eq!(initial.column, Column::Modified);
        assert!(initial.descending);
        let files = [
            Entry::new("A".into(), 0, 1, 10),
            Entry::new("B".into(), 0, 2, 20),
        ];
        assert_eq!(entries::sort_indices(&files, initial), [1, 0]);
        assert_eq!(opening_sort(current, true, true), current);
        assert_eq!(opening_sort(current, false, false), current);
        assert_eq!(opening_sort(current, false, true), current);
    }

    #[test]
    fn names_group_only_decimal_digits_including_non_bmp_scalars() {
        for digit in ['1', '９', '٠', '𝟠'] {
            assert_eq!(name_group(Some(digit)), "0-9");
        }
        for symbol in ['²', 'Ⅲ', '½', '😀'] {
            assert_eq!(name_group(Some(symbol)), "#");
        }
        for (letter, group) in [('ß', "ß"), ('a', "A"), ('日', "日")] {
            assert_eq!(name_group(Some(letter)), group);
        }
    }

    #[test]
    fn headers_and_collapsed_items_are_not_files() {
        let files = ["apple.txt", "1.txt", "Apple.pdf", "😀.png", "資料.txt"]
            .map(|s| Entry::new(s.into(), 0, 0, 0));
        let mut order = ListOrder::new(
            &files,
            Arc::new((0..5).collect()),
            Default::default(),
            String::new(),
            || false,
        );
        order.group(
            &files,
            Settings {
                by: By::Name,
                folded: ["0-9".into()].into(),
                downloads: false,
                ..Default::default()
            },
            None,
            || false,
        );
        assert_eq!(order.sections.len(), 4);
        assert_eq!(order.sections[0].count, 2);
        assert_eq!(order.sections[3].label, "資");
        assert_eq!(*order.visible, [0, 2, 3, 4]);
        assert_eq!(order.lines(), 8);
        for pos in 0..4 {
            let line = order.line(pos);
            assert!(order.section(line).is_none());
            assert_eq!(order.before(line), pos);
        }
        assert_eq!(order.before(order.lines()), 4);
        assert!(order.section(3).is_some());
        assert!(order.section(4).is_some());
    }
    #[test]
    fn downloads_week_month_and_year_boundaries() {
        let date = |y, m, d| SYSTEMTIME {
            wYear: y,
            wMonth: m,
            wDay: d,
            ..Default::default()
        };
        let calendar = Calendar::new(SYSTEMTIME {
            wDayOfWeek: 1,
            ..date(2026, 1, 5)
        });
        assert_eq!(calendar.bucket(date(2026, 1, 4), true), 2);
        assert_eq!(calendar.bucket(date(2025, 12, 31), true), 4);
        assert_eq!(calendar.bucket(date(2025, 12, 17), true), 6);
        assert_eq!(calendar.bucket(date(2025, 12, 17), false), 8);
    }
}
