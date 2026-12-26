//! 実際のウィンドウで2つのタブを往復し、その後に一覧をスクロールする計測。
//! 読み取り以外の操作はせず、専用のプロファイルと出力先がある場合だけ実行する。
use super::*;
use std::time::{Duration, Instant};

const SWITCHES: usize = 24;
const FRAMES: usize = 180;

#[derive(Default)]
pub(super) struct Run {
    extra: bool,
    ready: Option<Instant>,
    pending: Option<Instant>,
    samples: Vec<(f64, f64, usize)>,
    count: usize,
    done: bool,
}

impl Run {
    pub fn enabled(app: &Explorer) -> bool {
        app.probe.path.is_some()
            && std::env::var_os("FAST_EXPLORER_SETTINGS_DIR").is_some()
            && std::env::var("FAST_EXPLORER_BENCHMARK").as_deref() == Ok("interaction")
    }

    pub fn before(&mut self, pane: &mut Pane, ui: &Ui) {
        if self.done || ui.ctx().current_pass_index() != 0 {
            return;
        }
        let app = &mut pane.explorer;
        let now = Instant::now();
        if let Some(start) = self.pending.take()
            && let Some(sample) = self.samples.last_mut()
        {
            sample.1 = now.duration_since(start).as_secs_f64() * 1000.0;
        }
        if app.probe.start.elapsed() > Duration::from_secs(45)
            || self.samples.len() == SWITCHES + FRAMES
        {
            // 計測中のファイル書き込みを避け、サンプルは最後にまとめて出力。
            use std::fmt::Write;
            let mut data = String::new();
            for (i, (render, interval, rows)) in self.samples.iter().enumerate() {
                let label = if i < SWITCHES { "tab" } else { "scroll" };
                let _ = writeln!(
                    data,
                    "{label},{render:.6},{interval:.6},{rows},{}",
                    self.count
                );
            }
            app.probe.write(data.trim_end());
            self.done = true;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        ui.ctx().request_repaint_after(Duration::from_millis(100));
        if !self.extra {
            let tab = &app.tabs[app.active];
            if app.probe.published.is_some()
                && !tab.loading
                && let Some(path) = tab.history.current()
            {
                self.count = tab.entries.len();
                self.extra = true;
                app.update(Message::OpenInTab(path.into()), &pane.workers);
            }
            return;
        }
        if app.tabs.len() != 2
            || app.tabs.iter().any(|t| {
                t.loading || t.filtering() || t.entries.len() != self.count || t.error.is_some()
            })
        {
            return;
        }
        if self.ready.get_or_insert(now).elapsed() < Duration::from_secs(1) {
            return;
        }
        let index = self.samples.len();
        app.probe.measure_frames = true;
        self.pending = Some(Instant::now());
        if index < SWITCHES {
            app.update(Message::Keyboard(keyboard::Key::NextTab), &pane.workers);
        } else {
            let tab = &mut app.tabs[app.active];
            // 1フレーム3行ずつ進める。OSのホイール設定や慣性に依存させない。
            tab.offset = ((index - SWITCHES + 1) * 3) as f32 * tab.row_height();
        }
        ui.ctx().request_repaint();
    }

    pub fn after(&mut self, pane: &Pane, ui: &Ui) {
        if let Some(start) = self.pending
            && ui.ctx().current_pass_index() == 0
        {
            self.samples.push((
                start.elapsed().as_secs_f64() * 1000.0,
                0.0,
                pane.view.visible_rows.len(),
            ));
        }
    }
}
