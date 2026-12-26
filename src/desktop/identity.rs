//! WPF版と同じく、複数のウィンドウが開いているときだけ識別枠を描く。
//! ほかのアプリや同じタイトルのWPF版は数えない。自分のウィンドウにだけ番号を付ける。
use eframe::egui::{self, Color32, Ui};
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Foundation::{HANDLE, HWND, LPARAM},
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, PCWSTR, w},
};

const MARK: PCWSTR = w!("FastExplorer.Rust.Identity.v1");

#[derive(Default)]
pub(super) struct Identity {
    own: Option<(HWND, usize)>,
    multiple: bool,
    next: Option<Instant>,
}

impl Drop for Identity {
    fn drop(&mut self) {
        if let Some((hwnd, id)) = self.own {
            unsafe {
                if GetPropW(hwnd, MARK).0 as usize == id {
                    let _ = RemovePropW(hwnd, MARK);
                }
            }
        }
    }
}

unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
    unsafe {
        // EnumWindowsは呼び出し元スレッドで列挙し、戻るまでVecが存在する。
        let id = GetPropW(hwnd, MARK).0 as usize;
        if id != 0 {
            let windows = &mut *(data.0 as *mut Vec<(HWND, usize)>);
            windows.push((hwnd, id));
        }
        BOOL(1)
    }
}

fn slot(windows: &[(HWND, usize)]) -> usize {
    // 他のウィンドウを閉じたときに残ったウィンドウの色が変わらないよう空き番号を使う。
    (1..=windows.len() + 1)
        .find(|n| !windows.iter().any(|(_, id)| id == n))
        .unwrap_or(1)
}

impl Identity {
    pub fn draw(&mut self, ui: &Ui, frame: &eframe::Frame, enabled: bool) {
        let Some(hwnd) = crate::session::hwnd(frame) else {
            return;
        };
        let now = Instant::now();
        let focus_changed = ui.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::WindowFocused(_)))
        });
        if focus_changed || self.next.is_none_or(|next| now >= next) {
            self.next = Some(now + Duration::from_secs(3));
            let mut windows = Vec::<(HWND, usize)>::new();
            unsafe {
                let data = LPARAM(std::ptr::from_mut(&mut windows) as isize);
                if EnumWindows(Some(collect), data).is_ok() {
                    self.multiple = windows.iter().any(|(other, _)| *other != hwnd);
                    if self.own.is_none() {
                        let id = slot(&windows);
                        if SetPropW(hwnd, MARK, Some(HANDLE(id as *mut _))).is_ok() {
                            self.own = Some((hwnd, id));
                        }
                    }
                }
            }
        }
        if !enabled {
            return;
        }
        if let Some(next) = self.next {
            ui.ctx()
                .request_repaint_after(next.saturating_duration_since(now));
        }
        if self.multiple
            && let Some((_, id)) = self.own
        {
            // WPF版WindowIdentityと同じ色相の間隔、彩度と明度。
            let hue = (((id - 1) as f64 * 137.507764) % 360.) as f32 / 360.;
            let color = Color32::from(egui::ecolor::Hsva::new(hue, 0.7, 0.85, 1.0));
            let radius = if ui.input(|i| i.viewport().maximized.unwrap_or(false)) {
                0
            } else {
                8
            };
            ui.painter().rect_stroke(
                ui.ctx().content_rect(),
                radius,
                (2., color),
                egui::StrokeKind::Inside,
            );
        }
    }
}

#[test]
fn vacant_color_slot_keeps_other_windows_stable() {
    assert_eq!(slot(&[]), 1);
    assert_eq!(slot(&[(HWND::default(), 1), (HWND::default(), 3)]), 2);
    assert_eq!(slot(&[(HWND::default(), 2)]), 1);
}
