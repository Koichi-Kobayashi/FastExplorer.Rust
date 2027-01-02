//! 計測用の起動引数と隔離された出力先を指定した場合だけ有効にする。
use super::{Explorer, model::Tab};
use gpui::{Context, Window};
use std::{
    io::Write,
    ops::Range,
    path::PathBuf,
    time::{Duration, Instant},
};

// 計測専用のプロセスだけ、既存の Measure-Rust.ps1 と同じ観測点を記録して自動終了する。
pub struct Probe {
    start: Instant,
    log: PathBuf,
    rows: usize,
    interaction: Option<Interaction>,
}
impl Probe {
    // Shell アイコンのワーカーが先に同じログに PID を記録する場合がある。
    // 起動と操作のどちらでも既存の行を残して追記する。
    fn append_log(log: &std::path::Path) -> std::io::Result<std::fs::File> {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
    }

    pub fn new(start: Instant, window: &mut Window, cx: &mut Context<Explorer>) -> Option<Self> {
        let mode = std::env::var("FAST_EXPLORER_BENCHMARK").ok()?;
        let root = PathBuf::from(std::env::var_os("FAST_EXPLORER_SETTINGS_DIR")?);
        let log = PathBuf::from(std::env::var_os("FAST_EXPLORER_METRICS")?);
        if !root.is_absolute() || !log.is_absolute() {
            return None;
        }
        let interaction = match mode.as_str() {
            "startup" => None,
            "interaction" => {
                cx.on_next_frame(window, Explorer::step_benchmark);
                Some(Interaction::default())
            }
            _ => return None,
        };
        Self::quit_after(if interaction.is_some() { 45 } else { 30 }, cx);
        Some(Self {
            start,
            log,
            rows: 0,
            interaction,
        })
    }
    fn quit_after(seconds: u64, cx: &mut Context<Explorer>) {
        let timer = cx.background_executor().timer(Duration::from_secs(seconds));
        cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |_, cx| cx.quit());
        })
        .detach();
    }
    pub fn record(&mut self, tab: &Tab, range: &Range<usize>, cx: &mut Context<Explorer>) -> bool {
        self.rows += range.len();
        // uniform_list は実際の表示前にも高さ取得用に 0..1 を要求する。
        if tab.loading || tab.error.is_some() || (range.len() == 1 && tab.len() > 1) {
            return false;
        }
        if let Some(run) = &mut self.interaction {
            // 行生成を終えた時刻は次回フレームのコールバックとは分けて記録する。
            if let Some(pending) = run.pending.as_mut()
                && pending.finished.is_none()
                && !range.is_empty()
            {
                pending.finished = Some((pending.start.elapsed(), range.clone()));
            }
            return false;
        }
        let ms = self.start.elapsed().as_secs_f64() * 1000.;
        if let Ok(mut file) = Self::append_log(&self.log) {
            let _ = writeln!(
                file,
                "list_published,{},1,{},{ms:.3},{:.3},{:.3},{},{},{}",
                tab.id,
                tab.raw_count,
                tab.enumerate_ms,
                tab.sort_ms,
                self.rows,
                range.start,
                range.end
            );
        }
        Self::quit_after(2, cx);
        true
    }
}

// egui の desktop/interaction.rs と同じ順序、回数、移動量で操作する。
const SWITCHES: usize = 24;
const FRAMES: usize = 180;
struct Frame {
    start: Instant,
    finished: Option<(Duration, Range<usize>)>,
}

#[derive(Default)]
struct Interaction {
    ready: Option<Instant>,
    pending: Option<Frame>,
    samples: Vec<(Duration, Duration, Range<usize>)>,
}

impl Explorer {
    fn step_benchmark(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(probe) = &mut self.probe else { return };
        let Some(run) = &mut probe.interaction else {
            return;
        };
        let now = Instant::now();
        if let Some(frame) = &mut run.pending
            && let Some((render, range)) = frame.finished.take()
        {
            run.samples
                .push((render, now.duration_since(frame.start), range));
            run.pending = None;
        }
        let step = run.samples.len();
        let count = self.pages[0].tab.raw_count;
        if step == SWITCHES + FRAMES {
            // 計測中のファイル I/O を避け、最後に実際の表示範囲と合わせて出力する。
            if let Ok(file) = Probe::append_log(&probe.log) {
                let mut out = std::io::BufWriter::new(file);
                for (i, (render, interval, range)) in run.samples.iter().enumerate() {
                    let phase = if i < SWITCHES { "tab" } else { "scroll" };
                    let _ = writeln!(
                        out,
                        "{phase},{:.6},{:.6},{},{count},{}",
                        render.as_secs_f64() * 1000.,
                        interval.as_secs_f64() * 1000.,
                        range.len(),
                        range.start
                    );
                }
            }
            cx.quit();
            return;
        }
        cx.on_next_frame(window, Self::step_benchmark);
        if run.pending.is_some() || self.pages.iter().any(|page| page.tab.loading) {
            return;
        }
        if count < 1000
            || self
                .pages
                .iter()
                .any(|page| page.tab.error.is_some() || page.tab.raw_count != count)
        {
            cx.quit();
            return;
        }
        if self.pages.len() == 1 {
            self.add(self.tab().path().to_owned(), window, cx);
            return;
        }
        if run.ready.get_or_insert(now).elapsed() < Duration::from_secs(1) {
            return;
        }
        run.pending = Some(Frame {
            start: Instant::now(),
            finished: None,
        });
        if step < SWITCHES {
            self.activate((self.active + 1) % 2, window, cx);
        } else {
            self.scroll_to(
                ((step - SWITCHES + 1) * 3) as f32 * self.columns.row_height(),
                cx,
            );
        }
    }
}

#[cfg(test)]
#[test]
fn interaction_log_preserves_worker_pid() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let log = dir.path().join("sample.csv");
    std::fs::write(&log, "icon_worker,12\n")?;
    let probe = Probe {
        start: Instant::now(),
        log,
        rows: 0,
        interaction: Some(Interaction::default()),
    };
    writeln!(Probe::append_log(&probe.log)?, "tab,1,2,20,1000,0")?;
    assert_eq!(
        std::fs::read_to_string(probe.log)?,
        "icon_worker,12\ntab,1,2,20,1000,0\n"
    );
    Ok(())
}
