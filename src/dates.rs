//! WPF版 DateFormatHelper と同じ境界で相対時刻を表示する。
//! 時刻の比較はUTC、日付が今日かどうかはWindowsのローカル時刻で判定する。
use fast_explorer::entries::local_time;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::{
    Win32::{
        Foundation::SYSTEMTIME,
        Globalization::{GetTimeFormatEx, TIME_NOSECONDS},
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

pub fn today() -> String {
    let d = Clock::new(Format::App).today;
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
            Format::System => format!("{y:04}/{m:02}/{d:02} {h:02}:{min:02}"),
            Format::Universal => format!("{y:04}-{m:02}-{d:02} {h:02}:{min:02}:{s:02}"),
            Format::App => {
                let clock = short_time(&dt);
                if (y, m, d) == (self.today.wYear, self.today.wMonth, self.today.wDay) {
                    clock
                } else {
                    let date = match crate::language::current().code() {
                        "en-US" => format!("{m:02}/{d:02}/{y:04}"),
                        "ko-KR" => format!("{y:04}. {m:02}. {d:02}."),
                        "de-DE" => format!("{d:02}.{m:02}.{y:04}"),
                        "es-ES" | "fr-FR" | "hi-IN" => format!("{d:02}/{m:02}/{y:04}"),
                        _ => format!("{y:04}年{m:02}月{d:02}日"),
                    };
                    format!("{date} {clock}")
                }
            }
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
    let mut buffer = [0u16; 64];
    // ロケールと書式にNULLを指定すると、ユーザーが選んだ12/24時間制と区切り文字が使われる。
    let n = unsafe {
        GetTimeFormatEx(
            PCWSTR::null(),
            TIME_NOSECONDS,
            Some(dt),
            PCWSTR::null(),
            Some(&mut buffer),
        )
    };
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
    fn numeric_formats_are_fixed_and_do_not_schedule_animation() {
        let mut c = Clock::new(Format::System);
        assert_eq!(c.text(c.now).len(), 16);
        assert!(c.text(c.now).contains('/'));
        assert_eq!(c.refresh_after(c.now), None);
        c.format = Format::Universal;
        assert_eq!(c.text(c.now).len(), 19);
        assert!(c.text(c.now).contains('-'));
    }
}
