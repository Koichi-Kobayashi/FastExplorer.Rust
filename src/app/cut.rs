//! 左右ペインとタブが同じ切り取り表示を共有する。読み取り完了時だけ再描画する。
mod monitor;
use eframe::egui;
pub use monitor::Snapshot;
use monitor::{COMPLETED, Poll, Reading};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
};
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;

pub(crate) fn mark_moved(sequence: u32, paths: Vec<PathBuf>) {
    COMPLETED.mark(sequence, paths, || unsafe { GetClipboardSequenceNumber() });
}

pub(crate) fn retain_pending(sequence: u32, paths: &mut Vec<PathBuf>) {
    COMPLETED.retain_pending(sequence, paths);
}

#[derive(Default)]
pub struct Monitor {
    state: monitor::Monitor,
    reading: Option<Receiver<Reading>>,
}

impl Monitor {
    pub fn poll(&mut self, ctx: &egui::Context) -> Snapshot {
        if let Some(rx) = &self.reading {
            match rx.try_recv() {
                Ok(value) => {
                    self.reading = None;
                    self.state.finish(value);
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.reading = None;
                    self.state.finish(None);
                }
            }
        }
        match self.state.check(self.reading.is_some()).0 {
            Poll::Idle => {}
            Poll::Retry(delay) => ctx.request_repaint_after(delay),
            Poll::Read => {
                let (tx, rx) = mpsc::channel();
                let wake = ctx.clone();
                if std::thread::Builder::new()
                    .name("cut-items".into())
                    .spawn(move || {
                        let _ = tx.send(monitor::read());
                        wake.request_repaint();
                    })
                    .is_ok()
                {
                    self.reading = Some(rx);
                } else {
                    self.state.finish(None);
                    ctx.request_repaint();
                }
            }
        }
        self.state.snapshot.clone()
    }
}
