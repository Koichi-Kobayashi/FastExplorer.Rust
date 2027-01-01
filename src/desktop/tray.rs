//! ウィンドウを閉じるときだけ通知領域に登録し、同じウィンドウを復帰させる。
//! ネイティブのコールバックから Rust の画面状態を借りず、表示状態で復帰を伝える。
mod icon;
mod preview;
pub(super) mod request;
use super::Explorer;
use crate::language::tr;
use eframe::egui;
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, Owned, w},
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
        let Ok(request) = request::prepare(hwnd, path) else {
            continue;
        };
        unsafe {
            let _ = SendMessageTimeoutW(
                hwnd,
                RESTORE,
                WPARAM(std::process::id() as usize),
                LPARAM(request.id as isize),
                SMTO_ABORTIFHUNG | SMTO_BLOCK,
                350,
                None,
            );
        }
        // 受理直後に ShowWindow が遅れた場合でも二重起動しない。
        if request.finish() && unsafe { IsWindow(Some(hwnd)) }.as_bool() {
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
    registration: Rc<Registration>,
    capture_number: Option<usize>,
}

// 非表示中にも Explorer が再起動する。再登録には最初と同じ識別子と説明文を使う。
struct Registration {
    lease: crate::interop::resident::Lease,
    base: NOTIFYICONDATAW,
    icon: Cell<Option<Owned<HICON>>>,
    badge: Option<egui::Color32>,
    retries: Cell<u8>,
}

const CHECK_RETIRE: usize = 0x4658_7231;
thread_local! {
    // Shell 呼び出し中にコールバックが再入するため、RefCell を借りたままにしない。
    static OWNER: RefCell<Weak<Registration>> = const { RefCell::new(Weak::new()) };
    static EXITING: Cell<bool> = const { Cell::new(false) };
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

impl Registration {
    fn publish(&self, refresh: bool) -> bool {
        let Ok(icon) = icon::for_window(icon::tray_dpi(), self.badge) else {
            return false;
        };
        let data = NOTIFYICONDATAW {
            hIcon: *icon,
            ..self.base
        };
        // DPI 変更では既存の枠を更新。Explorer 再起動で枠が消えた場合だけ作り直す。
        // NIM_ADD のたびにバージョンを設定し、クリック時の座標・ID の形式を維持する。
        unsafe {
            let modified = refresh && Shell_NotifyIconW(NIM_MODIFY, &data).as_bool();
            if !modified {
                if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
                    return false;
                }
                if !Shell_NotifyIconW(NIM_SETVERSION, &data).as_bool() {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &data);
                    return false;
                }
            }
        }
        // 新しいアイコンが受理されるまでは古いハンドルを保持する。
        self.icon.set(Some(icon));
        true
    }
}

impl Tray {
    pub fn register(
        hwnd: HWND,
        number: usize,
        badge: Option<egui::Color32>,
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
            let tray = Self {
                registration: Rc::new(Registration {
                    lease,
                    base: data,
                    icon: Cell::new(None),
                    badge,
                    retries: Cell::new(0),
                }),
                capture_number: Some(number),
            };
            EXITING.set(false);
            OWNER.set(Rc::downgrade(&tray.registration));
            if SetTimer(Some(hwnd), CHECK_RETIRE, 500, None) == 0
                || !tray.registration.publish(false)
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
        !unsafe { IsWindowVisible(self.registration.base.hWnd) }.as_bool()
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        OWNER.set(Weak::new());
        preview::clear();
        unsafe {
            let _ = KillTimer(Some(self.base.hWnd), CHECK_RETIRE);
            let _ = RemoveWindowSubclass(self.base.hWnd, Some(callback), CALLBACK as usize);
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.base);
        }
        // この後に Owned<HICON> が DestroyIcon を呼ぶ。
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

#[derive(Debug, PartialEq, Eq)]
enum Route {
    Tray,
    Window,
    Ignore,
}

fn route(msg: u32, w: WPARAM, restart: usize) -> Route {
    if msg == WM_CLOSE {
        // eframe は非表示でも終了要求を処理する。復帰の割り込みだけを止める。
        EXITING.set(true);
    }
    // 終了確認中は別プロセスからの復帰も拒否する。Windows が終了を
    // 取り消せば、トレイを登録し直さずに復帰できる。
    if crate::view::title::ending_session()
        && (matches!(msg, RESTORE | CALLBACK) || (msg == WM_TIMER && w.0 == CHECK_RETIRE))
    {
        return Route::Ignore;
    }
    if EXITING.get() {
        if msg == RESTORE || msg == CALLBACK || msg == restart as u32 {
            return Route::Ignore;
        }
        return Route::Window;
    }
    Route::Tray
}

fn command(action: i32, open: impl FnOnce(), close: impl FnOnce()) {
    match action {
        OPEN if !EXITING.get() && !crate::view::title::ending_session() => open(),
        EXIT => close(),
        _ => {}
    }
}

// Windowsから呼ばれる間、引数の整数値以外にアプリへの参照を保持しない。
unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    restart: usize,
) -> LRESULT {
    match route(msg, w, restart) {
        Route::Ignore => return LRESULT(0),
        Route::Window => return unsafe { DefSubclassProc(hwnd, msg, w, l) },
        Route::Tray => {}
    }
    if unsafe { preview::render(msg, l) } {
        return LRESULT(1);
    }
    if msg == restart as u32 || matches!(msg, WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE) {
        // 非表示中も動く既存タイマーで連続通知をまとめ、Shell の起動直後も再試行する。
        if let Some(owner) = OWNER.with_borrow(Weak::upgrade) {
            owner.retries.set(6);
        }
    }
    if msg == WM_TIMER && w.0 == CHECK_RETIRE {
        // 非表示中の eframe は再描画要求だけでは動かない。待機中だけイベントを確認する。
        if !unsafe { IsWindowVisible(hwnd) }.as_bool()
            && let Some(owner) = OWNER.with_borrow(Weak::upgrade)
        {
            if owner.lease.requested() {
                unsafe {
                    let _ = SendMessageW(hwnd, WM_CLOSE, Some(WPARAM(0)), Some(LPARAM(0)));
                }
            } else {
                let remaining = owner.retries.take();
                if remaining > 0 && !owner.publish(true) && !EXITING.get() {
                    if remaining > 1 {
                        owner.retries.set(remaining - 1);
                    } else {
                        // Shell が復帰しない場合にもユーザーが操作できる状態を残す。
                        show(hwnd);
                    }
                }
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
        command(
            action,
            || show(hwnd),
            || unsafe {
                let _ = SendMessageW(hwnd, WM_CLOSE, Some(WPARAM(0)), Some(LPARAM(0)));
            },
        );
        return LRESULT(0);
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_exit_forwards_close_once_and_blocks_restore_and_reregistration() {
        const RESTART: usize = 0xc001;
        fn unexpected() {
            panic!("取り消した操作が実行されました")
        }
        command(0, unexpected, unexpected);
        let mut closed = 0;
        command(EXIT, unexpected, || {
            closed += 1;
            assert_eq!(route(WM_CLOSE, WPARAM(0), RESTART), Route::Window);
        });
        assert_eq!(closed, 1);
        for msg in [RESTORE, CALLBACK, RESTART as u32] {
            assert_eq!(route(msg, WPARAM(0), RESTART), Route::Ignore);
        }
        assert_eq!(
            route(WM_TIMER, WPARAM(CHECK_RETIRE), RESTART),
            Route::Window
        );
        command(OPEN, unexpected, unexpected);
        EXITING.set(false);
    }

    #[test]
    fn session_query_blocks_tray_and_retirement_until_cancel_without_permanent_exit() {
        use crate::view::title::session_message;
        let check = |expected| {
            for (msg, w) in [(CALLBACK, 0), (RESTORE, 0), (WM_TIMER, CHECK_RETIRE)] {
                assert_eq!(route(msg, WPARAM(w), 0xc001), expected);
            }
            assert_eq!(route(WM_ENDSESSION, WPARAM(0), 0xc001), Route::Tray);
            let mut opened = false;
            command(OPEN, || opened = true, || panic!("終了要求ではありません"));
            assert_eq!(opened, expected == Route::Tray);
        };
        check(Route::Tray);
        session_message(WM_QUERYENDSESSION, false);
        check(Route::Ignore);
        session_message(WM_ENDSESSION, false);
        check(Route::Tray);
        session_message(WM_QUERYENDSESSION, false);
        session_message(WM_ENDSESSION, true);
        check(Route::Ignore);
        session_message(WM_ENDSESSION, false);
    }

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
