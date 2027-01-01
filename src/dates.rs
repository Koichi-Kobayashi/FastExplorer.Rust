//! WPF版 DateFormatHelper と同じ境界で相対時刻を表示する。
//! 時刻の比較はUTC、日付が今日かどうかはWindowsのローカル時刻で判定する。
use fast_explorer::entries::local_time;
use std::{
    cell::RefCell,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use windows::{
    Win32::{
        Foundation::SYSTEMTIME,
        Globalization::{
            DATE_SHORTDATE, GetDateFormatEx, GetLocaleInfoEx, GetTimeFormatEx, LOCALE_SDATE,
            LOCALE_STIME, TIME_FORMAT_FLAGS, TIME_NOSECONDS,
        },
    },
    core::PCWSTR,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    App,
    System,
    Universal,
}

const SECOND: u64 = 10_000_000;
const UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;

pub struct Clock {
    format: Format,
    now: u64,
    pub(crate) today: SYSTEMTIME,
}

// WPF の yyyy/MM/dd HH:mm で「/」「:」は地域設定の区切り文字。
// 一覧の行ごとに Windows に問い合わせず、システム形式を使うときだけ取得する。
struct Separators {
    date: String,
    time: String,
}

thread_local! {
    static REGIONAL: RefCell<Option<Separators>> = const { RefCell::new(None) };
}

// Windows の設定変更通知を受けた UI スレッドで、次の表示時にだけ再取得する。
pub(crate) fn invalidate_region() {
    REGIONAL.with_borrow_mut(|current| *current = None);
}

fn regional_time(dt: &SYSTEMTIME, seconds: bool) -> String {
    REGIONAL.with_borrow_mut(|current| {
        current
            .get_or_insert_with(|| Separators::read(PCWSTR::null(), 0))
            .format(dt, seconds)
    })
}

impl Separators {
    fn read(locale: PCWSTR, flags: u32) -> Self {
        let read = |kind: u32, fallback: &str| {
            let mut buffer = [0u16; 16];
            let n = unsafe { GetLocaleInfoEx(locale, kind | flags, Some(&mut buffer)) };
            if n > 1 {
                String::from_utf16_lossy(&buffer[..n as usize - 1])
            } else {
                fallback.to_owned()
            }
        };
        Self {
            date: read(LOCALE_SDATE, "/"),
            time: read(LOCALE_STIME, ":"),
        }
    }

    fn format(&self, dt: &SYSTEMTIME, seconds: bool) -> String {
        let (y, m, d) = (dt.wYear, dt.wMonth, dt.wDay);
        let (h, min, s) = (dt.wHour, dt.wMinute, dt.wSecond);
        let Self { date, time } = self;
        if seconds {
            format!("{y:04}{date}{m:02}{date}{d:02} {h:02}{time}{min:02}{time}{s:02}")
        } else {
            format!("{y:04}{date}{m:02}{date}{d:02} {h:02}{time}{min:02}")
        }
    }
}

// プロパティは一覧の相対時刻や秒の省略を適用しない。
pub(crate) fn property_time(time: u64) -> String {
    local_time(time)
        .map(|dt| regional_time(&dt, true))
        .unwrap_or_default()
}

pub fn today() -> String {
    let d = Clock::new(Format::App).today;
    // 仕分け先を作る前に、カスタム日付書式にパス文字が紛れていないか確認する。
    let mut buffer = [0u16; 100];
    let n = unsafe {
        GetDateFormatEx(
            PCWSTR::null(),
            DATE_SHORTDATE,
            Some(&d),
            PCWSTR::null(),
            Some(&mut buffer),
            PCWSTR::null(),
        )
    };
    if n > 1 {
        let date = String::from_utf16_lossy(&buffer[..n as usize - 1]).replace('/', "-");
        if fast_explorer::shell::validate_name(&date).is_ok() && !date.contains(['\\', ':']) {
            return date;
        }
    }
    format!("{:04}-{:02}-{:02}", d.wYear, d.wMonth, d.wDay)
}

impl Clock {
    pub fn new(format: Format) -> Self {
        // FILETIMEは1601年から100ナノ秒単位。全行で同じ「現在」を使う。
        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let now = UNIX_EPOCH_TICKS + (elapsed.as_nanos() / 100) as u64;
        Self {
            format,
            now,
            today: local_time(now).unwrap_or_default(),
        }
    }

    pub fn example(&self) -> String {
        // 「今日」なら時刻しか出ないため、昨日以前の時刻で日付も見せる。
        let date = self.text(self.now - 48 * 3600 * SECOND);
        if self.format == Format::App {
            format!("{}  /  {date}", self.text(self.now - 4 * SECOND))
        } else {
            date
        }
    }

    pub fn text(&self, time: u64) -> String {
        if self.format == Format::App
            && let Some(age) = self.now.checked_sub(time)
        {
            if age < 60 * SECOND {
                let seconds = age / SECOND;
                return if seconds == 1 {
                    crate::language::tr("1秒前").to_owned()
                } else {
                    crate::language::fill("{0}秒前", seconds)
                };
            }
            if age < 3600 * SECOND {
                let minutes = age / (60 * SECOND);
                return if minutes == 1 {
                    crate::language::tr("1分前").to_owned()
                } else {
                    crate::language::fill("{0}分前", minutes)
                };
            }
        }
        let Some(dt) = local_time(time) else {
            return String::new();
        };
        let (y, m, d) = (dt.wYear, dt.wMonth, dt.wDay);
        let (h, min, s) = (dt.wHour, dt.wMinute, dt.wSecond);
        match self.format {
            Format::System => regional_time(&dt, false),
            Format::Universal => format!("{y:04}-{m:02}-{d:02} {h:02}:{min:02}:{s:02}"),
            Format::App => self.app_date(&dt, short_time(&dt)),
        }
    }

    // 日付は表示言語、短い時刻は Windows の地域設定。異なる言語でも時刻はそのまま使う。
    fn app_date(&self, dt: &SYSTEMTIME, clock: String) -> String {
        let (y, m, d) = (dt.wYear, dt.wMonth, dt.wDay);
        if (y, m, d) == (self.today.wYear, self.today.wMonth, self.today.wDay) {
            return clock;
        }
        match crate::language::current().code() {
            "en-US" => format!("{m:02}/{d:02}/{y:04} {clock}"),
            "ko-KR" => format!("{y:04}년{m:02}월{d:02}일 {clock}"),
            "de-DE" => format!("{d:02}.{m:02}.{y:04} {clock}"),
            "es-ES" | "fr-FR" | "hi-IN" => format!("{d:02}/{m:02}/{y:04} {clock}"),
            _ => format!("{y:04}年{m:02}月{d:02}日 {clock}"),
        }
    }

    // 直近の項目が見えている間だけ秒ごとに再描画する。その他は日付境界の変化も拾う。
    pub fn refresh_after(&self, time: u64) -> Option<Duration> {
        if self.format != Format::App {
            return None;
        }
        let seconds = match self.now.checked_sub(time) {
            Some(age) if age < 60 * SECOND => 1,
            Some(age) if age < 3600 * SECOND => 60 - (age / SECOND) % 60,
            None => ((time - self.now) / SECOND).clamp(1, 60),
            _ => 60,
        };
        Some(Duration::from_secs(
            seconds.min(60 - u64::from(self.today.wSecond.min(59))),
        ))
    }
}

fn short_time(dt: &SYSTEMTIME) -> String {
    short_time_for(dt, PCWSTR::null(), TIME_NOSECONDS)
}

fn short_time_for(dt: &SYSTEMTIME, locale: PCWSTR, flags: TIME_FORMAT_FLAGS) -> String {
    let mut buffer = [0u16; 64];
    // ロケールと書式にNULLを指定すると、ユーザーが選んだ12/24時間制と区切り文字が使われる。
    let n = unsafe { GetTimeFormatEx(locale, flags, Some(dt), PCWSTR::null(), Some(&mut buffer)) };
    if n > 1 {
        String::from_utf16_lossy(&buffer[..n as usize - 1])
    } else {
        format!("{:02}:{:02}", dt.wHour, dt.wMinute)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_locales_use_their_own_short_clock_and_numeric_separators() {
        use windows::{Win32::Globalization::LOCALE_NOUSEROVERRIDE, core::w};

        let mut previous = SYSTEMTIME {
            wYear: 2024,
            wMonth: 12,
            wDay: 31,
            wHour: 23,
            wMinute: 5,
            wSecond: 6,
            ..Default::default()
        };
        // Windows のユーザー設定を変更せず、実際の地域書式を指定して比較する。
        let us = Separators::read(w!("en-US"), LOCALE_NOUSEROVERRIDE);
        let de = Separators::read(w!("de-DE"), LOCALE_NOUSEROVERRIDE);
        assert_eq!(us.format(&previous, false), "2024/12/31 23:05");
        assert_eq!(de.format(&previous, true), "2024.12.31 23:05:06");
        let flags = TIME_FORMAT_FLAGS(TIME_NOSECONDS.0 | LOCALE_NOUSEROVERRIDE);
        for (hour, am_pm, time) in [
            (23, "11:05PM", "23:05"),
            (0, "12:05AM", "00:05"),
            (12, "12:05PM", "12:05"),
        ] {
            previous.wHour = hour;
            let english = short_time_for(&previous, w!("en-US"), flags);
            assert_eq!(english.split_whitespace().collect::<String>(), am_pm);
            assert_eq!(short_time_for(&previous, w!("de-DE"), flags), time);
        }
    }

    #[test]
    fn regional_clocks_are_independent_of_display_language_at_midnight() {
        use crate::language::Language;
        let previous = SYSTEMTIME {
            wYear: 2024,
            wMonth: 12,
            wDay: 31,
            wHour: 23,
            wMinute: 5,
            ..Default::default()
        };
        let clock = Clock {
            format: Format::App,
            now: 0,
            today: SYSTEMTIME {
                wYear: 2025,
                wMonth: 1,
                wDay: 1,
                ..Default::default()
            },
        };
        // OS の設定を変更せずに、地域ごとの時刻の例を同じ日付に組み合わせる。
        for language in Language::all() {
            language.with_active(|| {
                let date = match language.code() {
                    "en-US" => "12/31/2024",
                    "ko-KR" => "2024년12월31일",
                    "de-DE" => "31.12.2024",
                    "es-ES" | "fr-FR" | "hi-IN" => "31/12/2024",
                    _ => "2024年12月31日",
                };
                for time in [
                    "11:05 PM".into(),
                    "23:05".into(),
                    "午後 11:05".into(),
                    short_time(&previous),
                ] {
                    assert_eq!(
                        clock.app_date(&previous, time.clone()),
                        format!("{date} {time}")
                    );
                }
                for time in ["12:00 AM", "0:00", "午前 12:00"] {
                    assert_eq!(clock.app_date(&clock.today, time.into()), time);
                }
            });
        }
    }
    #[test]
    fn setting_examples_use_the_actual_formatter_in_every_language() {
        use crate::language::Language;
        for lang in Language::all() {
            lang.with_active(|| {
                let clock = Clock::new(Format::App);
                assert!(
                    clock
                        .example()
                        .contains(&crate::language::fill("{0}秒前", 4))
                );
                if lang.code() == "ko-KR" {
                    assert!(clock.example().contains("년"));
                }
                assert_eq!(Clock::new(Format::Universal).example().len(), 19);
                let clock = Clock::new(Format::System);
                assert_eq!(clock.example(), clock.text(clock.now - 48 * 3600 * SECOND));
            });
        }
        assert!(fast_explorer::shell::validate_name(&today()).is_ok());
    }
    #[test]
    fn english_uses_singular_counts_and_translates_relative_times() {
        use crate::language::{Language, item_count, selected_count};
        let old = Language::parse("en-US").activate();
        let clock = Clock::new(Format::App);
        for (seconds, text) in [
            (1, "1 second ago"),
            (12, "12 seconds ago"),
            (60, "1 minute ago"),
            (120, "2 minutes ago"),
        ] {
            assert_eq!(clock.text(clock.now - SECOND * seconds), text);
        }
        assert_eq!(item_count(1), "1 item");
        assert_eq!(item_count(21), "21 items");
        assert_eq!(selected_count(1), "1 item selected");
        old.activate();
    }

    #[test]
    fn recent_times_stop_at_one_hour_and_exclude_future() {
        let c = Clock::new(Format::App);
        for (age, text) in [
            (0, "0秒前"),
            (59, "59秒前"),
            (60, "1分前"),
            (3599, "59分前"),
        ] {
            assert_eq!(c.text(c.now - age * SECOND), text);
        }
        assert!(!c.text(c.now - 3600 * SECOND).ends_with('前'));
        assert!(!c.text(c.now + SECOND).ends_with('前'));
        assert!(c.text(c.now - 86400 * SECOND).contains('年'));
    }
    #[test]
    fn refresh_region_updates_list_and_properties_without_restarting() {
        let c = Clock::new(Format::System);
        let old = Separators {
            date: "~".into(),
            time: "!".into(),
        };
        let (short, long) = (old.format(&c.today, false), old.format(&c.today, true));
        REGIONAL.set(Some(old));
        let cached = (c.text(c.now), property_time(c.now));
        invalidate_region();
        assert_eq!(cached, (short, long));
        let current = Separators::read(PCWSTR::null(), 0);
        assert_eq!(c.text(c.now), current.format(&c.today, false));
        assert_eq!(property_time(c.now), current.format(&c.today, true));
    }

    #[test]
    fn numeric_formats_keep_field_order_and_do_not_schedule_animation() {
        let expected = Separators::read(PCWSTR::null(), 0);
        let mut c = Clock::new(Format::System);
        let system = c.text(c.now);
        assert_eq!(
            system.len(),
            13 + 2 * expected.date.len() + expected.time.len()
        );
        assert!(system.contains(&expected.date));
        assert_eq!(
            property_time(c.now),
            format!("{system}{}{:02}", expected.time, c.today.wSecond)
        );
        assert_eq!(c.refresh_after(c.now), None);
        c.format = Format::Universal;
        assert_eq!(c.text(c.now).len(), 19);
        assert!(c.text(c.now).contains('-'));
    }
}
