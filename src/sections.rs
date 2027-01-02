//! 一覧のグループ分け。タブ自体のグループとは独立した機能。
//! 並び順が決まった後、ワーカーで同じ見出しの項目をまとめる。
use fast_explorer::entries::{self, Entry};
use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
};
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

pub struct Section {
    pub row: usize,
    pub label: String,
    pub count: usize,
    pub start: usize,
    pub folded: bool,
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

// 表示行番号は見出しを含む。操作対象を数えるときだけ見出しを除外する。
pub fn before(sections: &[Section], line: usize, len: usize) -> usize {
    line.saturating_sub(sections.partition_point(|g| g.row < line))
        .min(len)
}
pub fn section(sections: &[Section], line: usize) -> Option<usize> {
    sections.binary_search_by_key(&line, |s| s.row).ok()
}
pub fn line(sections: &[Section], pos: usize) -> usize {
    pos + sections.partition_point(|g| g.start <= pos)
}

/// 並び替え済みの表示順だけを組み替える。元の一覧や項目は複製しない。
pub fn arrange(
    entries: &[Entry],
    visible: &mut Arc<Vec<usize>>,
    by: By,
    downloads: bool,
    collapsed: &mut BTreeSet<String>,
    reveal: Option<usize>,
    cancel: impl Fn() -> bool,
) -> Vec<Section> {
    if by == By::None {
        return Vec::new();
    }
    let calendar = Calendar::new(crate::dates::Clock::new(Default::default()).today);
    let mut positions = HashMap::new();
    let mut groups = Vec::<(String, Vec<usize>)>::new();
    let mut last_time = None;
    for &idx in visible.iter() {
        if cancel() {
            return Vec::new();
        }
        let item = &entries[idx];
        let name = match by {
            By::None => return Vec::new(),
            By::Name => match item.name.to_string_lossy().chars().next() {
                Some(c) if c.is_alphabetic() => c.to_uppercase().collect(),
                Some(c) if c.is_numeric() => "0-9".into(),
                Some(_) => "#".into(),
                None => "?".into(),
            },
            By::Kind => {
                if item.extension().is_empty() {
                    item.kind().to_owned()
                } else {
                    format!(".{}", item.extension())
                }
            }
            By::Date => {
                let k = match last_time {
                    Some((time, k)) if item.modified == time => k,
                    _ => calendar.bucket(
                        entries::local_time(item.modified).unwrap_or_default(),
                        downloads,
                    ),
                };
                last_time = Some((item.modified, k));
                DAYS[k].to_owned()
            }
        };
        if Some(idx) == reveal {
            collapsed.remove(&name);
        }
        let slot = *positions.entry(name).or_insert_with_key(|label| {
            groups.push((label.clone(), Vec::new()));
            groups.len() - 1
        });
        groups[slot].1.push(idx);
    }
    if downloads && by == By::Date {
        groups.sort_by_key(|(name, _)| DAYS.iter().position(|d| *d == name));
    }
    let mut sections = Vec::with_capacity(groups.len());
    let mut rows = Vec::with_capacity(visible.len());
    for (label, mut members) in groups {
        if cancel() {
            return Vec::new();
        }
        let folded = collapsed.contains(&label);
        sections.push(Section {
            row: rows.len() + sections.len(),
            label,
            count: members.len(),
            start: rows.len(),
            folded,
        });
        if !folded {
            rows.append(&mut members)
        }
    }

    *visible = Arc::new(rows);
    sections
}

#[cfg(test)]
mod tests {
    use super::*;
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
