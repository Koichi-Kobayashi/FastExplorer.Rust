//! ウィンドウを閉じるときだけ通知領域に登録し、同じウィンドウを復帰させる。
//! ネイティブのコールバックから Rust の画面状態を借りず、表示状態で復帰を伝える。
mod preview;
pub(super) mod request;
use super::Explorer;
use crate::language::tr;
use eframe::egui;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, w},
};

const CALLBACK: u32 = WM_APP + 0x4fe;
const RESTORE: u32 = WM_APP + 0x4fc;
const ID: u32 = 1;

// 通常起動で常駐中の同じ設定のウィンドウが見つかったときだけ再利用する。
pub(crate) fn restore_existing(path: Option<&std::path::Path>) -> bool {
    for (hwnd, _) in super::identity::windows() {
        if unsafe { IsWindowVisible(hwnd) }.as_bool() {
            continue;
        }
        let Ok((_mapping, id)) = request::prepare(hwnd, path) else {
            continue;
        };
        let mut shown = 0;
        unsafe {
            let _ = SendMessageTimeoutW(
                hwnd,
                RESTORE,
                WPARAM(std::process::id() as usize),
                LPARAM(id as isize),
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                350,
                Some(&mut shown),
            );
        }
        if shown == 1 && unsafe { IsWindowVisible(hwnd) }.as_bool() {
            return true;
        }
    }
    false
}
const OPEN: i32 = 1;
const EXIT: i32 = 2;
// shellapi.h の NIN_KEYSELECT は NIN_SELECT と NINF_KEY のビット和。
const KEY_SELECT: u32 = NIN_SELECT | 1;

pub(super) struct Tray {
    data: NOTIFYICONDATAW,
    capture_number: Option<usize>,
}

const CHECK_RETIRE: usize = 0x4658_7231;
thread_local! {
    // 1 UI スレッドにつきメインウィンドウは 1 個。生ポインターをサブクラスに渡さない。
    static OWNER: std::cell::RefCell<Option<crate::interop::resident::Lease>> = const { std::cell::RefCell::new(None) };
    static EXITING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn tip(text: &str) -> [u16; 128] {
    // 終端の0を残し、絵文字のサロゲートペアを途中で切らない。
    let mut buf = [0; 128];
    let mut pos = 0;
    for ch in text.chars() {
        if pos + ch.len_utf16() >= buf.len() {
            break;
        }
        pos += ch.encode_utf16(&mut buf[pos..]).len();
    }
    buf
}

fn icon(id: usize) -> Option<HICON> {
    // ウィンドウごとに色の異なるフォルダーを32ビットBGRAで用意する。
    let [r, g, b, _] = super::identity::color(id).to_array();
    let mut image = [0u8; 32 * 32 * 4];
    let mut mask = [0xffu8; 32 * 4];
    for y in 4..28 {
        for x in 1..31 {
            if y < 8 && x > 13 {
                continue;
            }
            let n = (31 - y) * 32 + x;
            let color = if y < 12 {
                [b / 2, g / 2, r / 2, 255]
            } else {
                [b, g, r, 255]
            };
            image[n * 4..n * 4 + 4].copy_from_slice(&color);
            mask[n / 8] &= !(0x80 >> (n % 8));
        }
    }
    // 1ビットのANDマスクと32ビットの画像はそれぞれ32行を保持する。
    unsafe { CreateIcon(None, 32, 32, 1, 32, mask.as_ptr(), image.as_ptr()) }.ok()
}

impl Tray {
    pub fn register(
        hwnd: HWND,
        number: usize,
        count: usize,
        split: bool,
        app: &Explorer,
    ) -> Option<Self> {
        let lease = crate::interop::resident::Lease::claim().ok()?;
        let summary = preview::Summary::new(&app.tabs[app.active], count, split);
        // HWND と ID の組で登録するので、別プロセスのアイコンとは独立する。
        unsafe {
            let restart = RegisterWindowMessageW(w!("TaskbarCreated"));
            let mut data = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: ID,
                uCallbackMessage: CALLBACK,
                uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE | NIF_SHOWTIP,
                szTip: tip(&summary.tooltip(number)),
                ..Default::default()
            };
            if restart == 0
                || !SetWindowSubclass(hwnd, Some(callback), CALLBACK as usize, restart as usize)
                    .as_bool()
            {
                return None;
            }
            // 途中で失敗したときも Drop がコールバックとアイコンを解除する。
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let mut tray = Self {
                data,
                capture_number: Some(number),
            };
            EXITING.set(false);
            OWNER.set(Some(lease));
            if SetTimer(Some(hwnd), CHECK_RETIRE, 500, None) == 0 {
                return None;
            }
            tray.data.hIcon = icon(number)?;
            if !Shell_NotifyIconW(NIM_ADD, &tray.data).as_bool()
                || !Shell_NotifyIconW(NIM_SETVERSION, &tray.data).as_bool()
            {
                return None;
            }
            preview::prepare(summary);
            Some(tray)
        }
    }

    pub fn pending(&self) -> bool {
        self.capture_number.is_some()
    }

    pub fn capture_and_hide(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        if let Some(number) = self.capture_number.take() {
            preview::capture(ctx, output, number);
            // eframe の Glow バックエンドは描画とバッファ交換の後で表示命令を処理する。
            if let Some(root) = output.viewport_output.get_mut(&egui::ViewportId::ROOT) {
                root.commands.push(egui::ViewportCommand::Visible(false));
            }
        }
    }

    pub fn hidden(&self) -> bool {
        !unsafe { IsWindowVisible(self.data.hWnd) }.as_bool()
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        preview::clear();
        unsafe {
            let _ = KillTimer(Some(self.data.hWnd), CHECK_RETIRE);
            OWNER.set(None);
            let _ = RemoveWindowSubclass(self.data.hWnd, Some(callback), CALLBACK as usize);
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data);
            if !self.data.hIcon.is_invalid() {
                let _ = DestroyIcon(self.data.hIcon);
            }
        }
    }
}

fn menu(hwnd: HWND, position: WPARAM) -> i32 {
    // バージョン4ではクリック座標を画面座標（符号付き16ビット）で受け取る。
    let x = position.0 as i16 as i32;
    let y = (position.0 >> 16) as i16 as i32;
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return 0;
        };
        let _ = SetForegroundWindow(hwnd);
        if preview::append(menu) {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        }
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            OPEN as usize,
            &HSTRING::from(tr("ウィンドウを開く")),
        );
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            EXIT as usize,
            &HSTRING::from(tr("このウィンドウを完全に終了")),
        );
        let _skin = crate::context_menu::theme::Skin::apply(hwnd, menu, None, None);
        let result = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            x,
            y,
            Some(0),
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        result.0
    }
}

fn show(hwnd: HWND) {
    unsafe {
        let mode = if IsIconic(hwnd).as_bool() {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        let _ = ShowWindow(hwnd, mode);
        let _ = SetForegroundWindow(hwnd);
    }
}

// Windowsから呼ばれる間、引数の整数値以外にアプリへの参照を保持しない。
// タスクバーの再起動でトレイが消えたら、操作不能にならないよう自動で戻す。
unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    restart: usize,
) -> LRESULT {
    if msg == WM_CLOSE {
        // eframe は非表示でも終了要求を処理する。復帰の割り込みだけを止める。
        EXITING.set(true);
    }
    if EXITING.get() {
        if msg == RESTORE || msg == CALLBACK || msg == restart as u32 {
            return LRESULT(0);
        }
        return unsafe { DefSubclassProc(hwnd, msg, w, l) };
    }
    if unsafe { preview::render(msg, l) } {
        return LRESULT(1);
    }
    if msg == WM_TIMER && w.0 == CHECK_RETIRE {
        // 非表示中の eframe は再描画要求だけでは動かない。待機中だけイベントを確認する。
        if !unsafe { IsWindowVisible(hwnd) }.as_bool()
            && OWNER.with_borrow(|owner| owner.as_ref().is_some_and(|v| v.requested()))
        {
            // 復帰要求が割り込まないよう同じUIスレッドから通常の終了要求を同期的に渡す。
            unsafe {
                let _ = SendMessageW(hwnd, WM_CLOSE, Some(WPARAM(0)), Some(LPARAM(0)));
            }
        }
        return LRESULT(0);
    }
    if msg == RESTORE {
        if unsafe { IsWindowVisible(hwnd) }.as_bool()
            || request::accept(w.0 as u32, l.0 as u64).is_err()
        {
            return LRESULT(0);
        }
        show(hwnd);
        return LRESULT(1);
    }
    if msg == CALLBACK && (l.0 as u32 >> 16) == ID {
        let action = match l.0 as u32 & 0xffff {
            NIN_SELECT | KEY_SELECT => OPEN,
            WM_CONTEXTMENU => menu(hwnd, w),
            _ => 0,
        };
        match action {
            OPEN if !EXITING.get() => show(hwnd),
            EXIT => unsafe {
                let _ = SendMessageW(hwnd, WM_CLOSE, Some(WPARAM(0)), Some(LPARAM(0)));
            },
            _ => {}
        }
        return LRESULT(0);
    }
    if msg == restart as u32 {
        show(hwnd);
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hint_preserves_surrogate_pairs_and_terminator() {
        let name = "例".repeat(126);
        let data = tip(&format!("{name}📁"));
        assert_eq!(&data[126..], &[0, 0]);
        let data = tip(&format!("{}📁続", "例".repeat(125)));
        assert_eq!(data[127], 0);
        assert!(String::from_utf16(&data[..127]).unwrap().ends_with('📁'));
    }
}
