//! 初回だけ、復元前の空のウィンドウがデスクトップに映るのを防ぐ。
use crate::session;
use eframe::egui::{self, Context, Ui};
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::{HWND, LPARAM, RECT, WPARAM},
    Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{
        GetClientRect, ICON_BIG, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, LoadImageW, SendMessageW,
        WM_SETICON,
    },
};

// winit の with_icon は Windows では小アイコン用。タスクバー用の大アイコンには
// ピン留めと同じ EXE リソースを指定する。タイトルバーの画像や一覧のアイコンは別。
fn set_taskbar_icon(hwnd: HWND) -> windows::core::Result<()> {
    // 自分のウィンドウにだけ送信。リソース番号は FastExplorer.rc.in の 1 ICON。
    // LR_SHARED のハンドルは Windows が管理するため DestroyIcon は不要。
    unsafe {
        let icon = LoadImageW(
            Some(GetModuleHandleW(None)?.into()),
            windows::core::PCWSTR(std::ptr::without_provenance(1)),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        )?;
        SendMessageW(
            hwnd,
            WM_SETICON,
            Some(WPARAM(ICON_BIG as usize)),
            Some(LPARAM(icon.0 as isize)),
        );
    }
    Ok(())
}

pub(crate) struct Launch {
    hwnd: HWND,
    first_draw: Option<Instant>,
    ready_frame: Option<u64>,
}

// SetWindowPlacement は最大化などの際に、描画前でもウィンドウを表示する。
// DWM に合成だけを保留させると、実際のサイズでレイアウトと描画を進められる。
fn cloak(hwnd: HWND, hidden: bool) -> windows::core::Result<()> {
    let value = i32::from(hidden);
    // 自分のメインウィンドウに、呼び出し中有効な Win32 BOOL を渡す。
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_CLOAK,
            (&raw const value).cast(),
            size_of::<i32>() as u32,
        )
    }
}

impl Launch {
    pub fn begin(cc: &eframe::CreationContext<'_>) -> Option<Self> {
        let hwnd = session::hwnd(cc)?;
        let _ = set_taskbar_icon(hwnd);
        cloak(hwnd, true).ok()?;
        Some(Self {
            hwnd,
            first_draw: None,
            ready_frame: None,
        })
    }

    pub fn drawn(&mut self, ui: &Ui, waiting: bool) {
        let ctx = ui.ctx();
        let elapsed = self.first_draw.get_or_insert_with(Instant::now).elapsed();
        let mut area = RECT::default();
        // Win32 はピクセル、egui は論理座標。DPI をそろえてから比較する。
        let size = ctx.content_rect().size() * ctx.pixels_per_point();
        let resized = unsafe { GetClientRect(self.hwnd, &mut area) }.is_ok()
            && ((area.right as f32 - size.x).abs() > 1.0
                || (area.bottom as f32 - size.y).abs() > 1.0);
        let theme_changed = ui.visuals().dark_mode != (ctx.theme() == egui::Theme::Dark);
        // 設定の読み込みが遅い場合やサイズが一致しない環境でも、表示を止め続けない。
        let ready =
            (!waiting && !resized && !theme_changed) || elapsed >= Duration::from_millis(150);
        self.ready_frame = ready.then(|| ctx.cumulative_frame_nr());
        if ready || resized || theme_changed {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    pub fn reveal(&self, ctx: &Context) -> bool {
        // 同じフレーム内の再レイアウトでは、まだ描画結果が画面用バッファに渡っていない。
        // eframe がバッファを交換した次のフレームの冒頭で表示する。
        if self
            .ready_frame
            .is_some_and(|frame| frame < ctx.cumulative_frame_nr())
        {
            if cloak(self.hwnd, false).is_ok() {
                return true;
            }
            ctx.request_repaint();
        } else if ctx.input(|i| i.viewport().visible() == Some(false)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        }
        false
    }
}
