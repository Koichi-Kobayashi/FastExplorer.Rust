//! 通常版と同様に、処理中のウィンドウを閉じず、最後のウィンドウを閉じたら終了する。
use super::{
    Explorer,
    profile::{self, Profile, Saved},
};
use crate::single_tab::{SINGLE_TAB, single_tab};
use gpui::{App, Bounds, Context, DisplayId, Pixels, Point, Size, Window, WindowBounds, point, px};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{ffi::OsString, io, path::PathBuf};
use windows::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint},
    UI::HiDpi::{GetDpiForMonitor, GetDpiForSystem, MDT_EFFECTIVE_DPI},
};

// パス省略時も、引数なし起動（前回を復元）と単一タブ（ホーム）は別の要求。
pub(super) enum Launch {
    Restore,
    Single(PathBuf, Option<POINT>),
}

impl Launch {
    pub(super) fn parse(mut args: impl Iterator<Item = OsString>) -> io::Result<Self> {
        let Some(first) = args.next() else {
            return Ok(Self::Restore);
        };
        if first == SINGLE_TAB {
            let (path, position) = single_tab(args, unsafe { GetDpiForSystem() })?;
            return Ok(Self::Single(path, position));
        }
        if first == "--position" {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let path = if first == "--new-window" {
            args.next()
        } else {
            Some(first)
        };
        // 仮想パスを作業フォルダー配下の実パスに変換しない。
        let mut path = PathBuf::from(path.unwrap_or_default());
        if !path.as_os_str().is_empty() && fast_explorer::navigation::virtual_place(&path).is_none()
        {
            path = std::path::absolute(path)?;
        }
        Ok(Self::Single(path, None))
    }

    pub(super) fn open(self, profile: &mut Profile) -> (Saved, bool, Option<POINT>) {
        if let Self::Single(path, position) = self {
            // 新しい窓にも外観設定を使うが、元のセッションは上書きさせない。
            profile.preferences_only = true;
            return (Saved::new(path), false, position);
        }
        let split = profile::flag(&profile.data["IsSplitPaneEnabled"], false);
        let saved = Saved::load(&profile.data, if split { "LeftPane" } else { "" })
            .or_else(|| Saved::load(&profile.data, ""))
            .unwrap_or_else(|| Saved::new(PathBuf::new()));
        (saved, split, None)
    }
}

// 通常版と同じ物理座標でモニターを決めてから、GPUI が使う画面別の DIP に戻す。
// 異なる DPI の画面では論理座標の範囲が重なるので、原点だけで画面を選ばない。
pub(super) fn drop_bounds(
    at: POINT,
    size: Size<Pixels>,
    cx: &App,
) -> Option<(WindowBounds, Option<DisplayId>)> {
    let monitor = unsafe { MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST) };
    let display = cx.find_display(DisplayId::new(monitor.0 as u64))?;
    let (mut x, mut y) = (0, 0);
    unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) }.ok()?;
    if x == 0 || x != y {
        return None;
    }
    let bounds = fit_drop(
        at,
        x,
        size,
        display.bounds().origin,
        display.visible_bounds(),
    );
    Some((WindowBounds::Windowed(bounds), Some(display.id())))
}

fn fit_drop(
    at: POINT,
    dpi: u32,
    size: Size<Pixels>,
    monitor: Point<Pixels>,
    work: Bounds<Pixels>,
) -> Bounds<Pixels> {
    let scale = dpi as f32 / 96.;
    let origin = point(px(at.x as f32 / scale), px(at.y as f32 / scale));
    let size = size.min(&work.size);
    let last = point(work.right() - size.width, work.bottom() - size.height);
    // GPUI の SetWindowPlacement は左・上のタスクバーの分だけ原点がずれる。
    let offset = origin.clamp(&work.origin, &last) - work.origin;
    Bounds::new(monitor + offset, size)
}

impl Explorer {
    fn close_blocked(&self) -> bool {
        self.save_failure.is_some()
            || self.remote.sending()
            || self.ops.blocks_refresh()
            || self.packing.modal()
            || self.panels.blocks_refresh()
            || self.special.applying()
    }

    pub(super) fn any_pane_blocked(&self, cx: &App) -> bool {
        self.close_blocked()
            || self
                .layout
                .right
                .as_ref()
                .is_some_and(|pane| pane.read(cx).close_blocked())
    }

    pub(super) fn refresh_identity(&mut self, window: &Window, force: bool) {
        if !self.layout.secondary
            && self.probe.is_none()
            && let Ok(handle) = HasWindowHandle::window_handle(window)
            && let RawWindowHandle::Win32(handle) = handle.as_raw()
        {
            self.identity
                .refresh(HWND(handle.hwnd.get() as *mut _), force);
        }
    }

    pub(super) fn install_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.register_profile(cx);
        self.refresh_identity(window, true);
        if let Ok(handle) = HasWindowHandle::window_handle(window)
            && let RawWindowHandle::Win32(handle) = handle.as_raw()
        {
            let hwnd = HWND(handle.hwnd.get() as *mut _);
            super::accessibility::track_window(hwnd);
            // GPUI の UIA 初期化より前にアクティブになると、再アクティブ化まで
            // Windows から現在行を取得できない。前面化の可否は OS に任せる。
            // SAFETY: 作成中のこのウィンドウから得た HWND を UI スレッドでのみ使用する。
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd);
            }
            if self.probe.is_none() {
                self.listen_for_tabs(hwnd, cx);
            }
        }
        if let Err(e) = super::dnd::inbound::install(window, cx) {
            self.pages[self.active].tab.error = Some(format!(
                "{} ({e})",
                crate::language::tr("ドラッグを準備できませんでした")
            ));
        }
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            weak.update(cx, |this, cx| {
                // 設定中の Alt+F4 はダイアログだけに届ける。
                if this.accept_settings(window, cx) {
                    return false;
                }
                this.prepare_close(window, cx)
            })
            .unwrap_or(true)
        });
        cx.observe_window_activation(window, |this, window, cx| {
            let old = this.identity.visible_number();
            this.refresh_identity(window, true);
            // 他アプリでのコピー・切り取りも復帰時に一覧へ反映する。
            if window.is_window_active() || this.identity.visible_number() != old {
                cx.notify();
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    fn parse(args: &[&str]) -> io::Result<Launch> {
        Launch::parse(args.iter().map(Into::into))
    }

    #[test]
    fn single_tab_bypasses_previous_split_even_when_path_is_omitted() {
        let mut profile = Profile::empty();
        let data = serde_json::json!({
            "IsSplitPaneEnabled":true, "LeftPaneTabPaths":[r"C:\資料", "tag:仕事"],
            "RightPaneTabPaths":[r"D:\仕事"], "SelectedLeftPaneTabIndex":1
        });
        profile.data = data.clone();
        let (saved, split, _) = parse(&[]).unwrap().open(&mut profile);
        assert!(split);
        assert_eq!(saved.pages.len(), 2);
        assert_eq!(saved.active, 1);
        for (args, expected) in [
            (&["--single-tab"][..], ""),
            (&["--new-window"], ""),
            (&["--single-tab", "tag:品質"], "tag:品質"),
            (
                &["--single-tab", "--position", "-25,22", r"C:\資料"],
                r"C:\資料",
            ),
            (&["--new-window", "tag:仕事"], "tag:仕事"),
        ] {
            let (saved, split, at) = parse(args).unwrap().open(&mut profile);
            assert!(!split);
            assert_eq!(saved.pages.len(), 1);
            assert_eq!(saved.pages[0].tab.path().to_str(), Some(expected));
            assert_eq!(at.is_some(), args.contains(&"--position"));
            assert_eq!(profile.data, data);
        }
        assert!(parse(&["--position", "-20,0"]).is_err());
        assert!(parse(&["--single-tab", "relative"]).is_err());
        assert!(parse(&["--single-tab", "--position", "NaN,5"]).is_err());
    }

    #[test]
    fn dropped_window_uses_target_dpi_and_stays_inside_work_area() {
        let monitor = point(px(-1600.), px(0.));
        let work = Bounds::new(point(px(-1600.), px(40.)), size(px(1600.), px(1000.)));
        let requested = size(px(800.), px(600.));
        for dpi in [96, 120, 144, 192] {
            let at = POINT {
                x: -1200 * dpi / 96,
                y: 140 * dpi / 96,
            };
            let bounds = fit_drop(at, dpi as u32, requested, monitor, work);
            assert_eq!(bounds, Bounds::new(point(px(-1200.), px(100.)), requested));
        }
        let edge = POINT { x: -1, y: 1030 };
        let bounds = fit_drop(edge, 96, requested, monitor, work);
        assert_eq!(bounds.origin, point(px(-800.), px(400.)));
        let oversized = size(px(2500.), px(1500.));
        assert_eq!(
            fit_drop(edge, 96, oversized, monitor, work),
            Bounds::new(monitor, work.size)
        );
    }
}
