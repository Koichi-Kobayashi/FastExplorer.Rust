//! ショートカットキーとマウスの戻るボタンを検出し、`app.rs` に操作を伝える。

use crate::app::Message;
use std::cell::{Cell, RefCell};
use windows::Win32::{
    Foundation::{LPARAM, LRESULT, POINT, WPARAM},
    System::Threading::{GetCurrentProcessId, GetCurrentThreadId},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use windows_reactor::LocalSender;

thread_local! {
    static SENDER: RefCell<Option<LocalSender<Message>>> = const { RefCell::new(None) };
    static BACK_PRESSED: Cell<bool> = const { Cell::new(false) };
}

pub struct Hook {
    keyboard: HHOOK,
    mouse: windows::core::Result<HHOOK>,
}

impl Hook {
    pub fn install(sender: LocalSender<Message>) -> windows::core::Result<Self> {
        // 入力を監視する範囲は、このアプリの画面を担当するスレッド。
        let keyboard = unsafe {
            SetWindowsHookExW(
                WH_GETMESSAGE,
                Some(keyboard_input),
                None,
                GetCurrentThreadId(),
            )?
        };
        SENDER.set(Some(sender));
        // WinUIの補助ボタン入力は、画面スレッドのメッセージキューより手前で受け取る。
        let mouse = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_input), None, 0) };
        Ok(Self { keyboard, mouse })
    }

    pub fn mouse_error(&self) -> Option<&windows::core::Error> {
        self.mouse.as_ref().err()
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // 画面の終了時に、登録したスレッドで入力の監視を解除する。
        if let Ok(mouse) = self.mouse {
            let _ = unsafe { UnhookWindowsHookEx(mouse) };
        }
        let _ = unsafe { UnhookWindowsHookEx(self.keyboard) };
        SENDER.set(None);
        BACK_PRESSED.set(false);
    }
}

#[derive(Clone, Copy)]
pub enum Key {
    NewTab,
    NewFolder,
    NewTextFile,
    ReopenTab,
    CloseTab,
    NextTab,
    PreviousTab,
    Address,
    Filter,
    Refresh,
    Rename,
    Escape,
    Enter,
    SelectAll,
    Copy,
    Cut,
    Paste,
    Back,
    Forward,
    Up,
    Recycle,
}

pub fn modifiers() -> (bool, bool) {
    // CtrlとShiftが押されているか、画面が現在処理中の入力に合わせて確認する。
    unsafe {
        (
            GetKeyState(i32::from(VK_CONTROL.0)) < 0,
            GetKeyState(i32::from(VK_SHIFT.0)) < 0,
        )
    }
}

unsafe extern "system" fn mouse_input(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = wparam.0 as u32;
    if code == HC_ACTION as i32 && matches!(message, WM_XBUTTONDOWN | WM_XBUTTONUP) && lparam.0 != 0
    {
        // Windowsが渡したマウスの位置と、どの補助ボタンが押されたかを読む。
        let event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        if (event.mouseData >> 16) as u16 == XBUTTON1 {
            if message == WM_XBUTTONUP {
                if BACK_PRESSED.replace(false) {
                    return LRESULT(1);
                }
            } else if mouse_over_active_window(event.pt) {
                let handled = SENDER.with_borrow(|sender| {
                    sender.as_ref().is_some_and(|sender| {
                        !crate::app::handles_key(Key::Up) || sender.send(Message::Up)
                    })
                });
                BACK_PRESSED.set(handled);
                if handled {
                    return LRESULT(1);
                }
            }
        }
    }
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

fn mouse_over_active_window(point: POINT) -> bool {
    // 別のアプリが前面にあるときや、そのウィンドウにポインターがあるときは入力を渡す。
    unsafe {
        let active = GetForegroundWindow();
        if active.0.is_null() || GetAncestor(WindowFromPoint(point), GA_ROOT) != active {
            return false;
        }
        let mut process = 0;
        GetWindowThreadProcessId(active, Some(&mut process));
        process == GetCurrentProcessId()
    }
}

unsafe extern "system" fn keyboard_input(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && wparam.0 == PM_REMOVE.0 as usize && lparam.0 != 0 {
        // Windowsがこの呼び出しに渡した、書き換え可能な入力メッセージを参照する。
        let msg = unsafe { &mut *(lparam.0 as *mut MSG) };
        if matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
            let (control, shift) = modifiers();
            let alt = unsafe { GetKeyState(i32::from(VK_MENU.0)) < 0 };
            let key = VIRTUAL_KEY(msg.wParam.0 as u16);
            let command = match (control, alt, shift, key) {
                (true, false, false, VK_T) => Some(Key::NewTab),
                (true, false, false, VK_N) => Some(Key::NewFolder),
                (true, false, true, VK_N) => Some(Key::NewTextFile),
                (true, false, true, VK_T) => Some(Key::ReopenTab),
                (true, false, false, VK_W) => Some(Key::CloseTab),
                (true, false, false, VK_TAB) => Some(Key::NextTab),
                (true, false, true, VK_TAB) => Some(Key::PreviousTab),
                (true, false, false, VK_L) => Some(Key::Address),
                (false, true, false, VK_D) => Some(Key::Address),
                (true, false, false, VK_F) => Some(Key::Filter),
                (true, false, false, VK_A) => Some(Key::SelectAll),
                (true, false, false, VK_C) => Some(Key::Copy),
                (true, false, false, VK_X) => Some(Key::Cut),
                (true, false, false, VK_V) => Some(Key::Paste),
                (false, true, false, VK_LEFT) => Some(Key::Back),
                (false, true, false, VK_RIGHT) => Some(Key::Forward),
                (false, true, false, VK_UP) => Some(Key::Up),
                (false, false, false, VK_F5) => Some(Key::Refresh),
                (false, false, false, VK_F2) => Some(Key::Rename),
                (false, false, false, VK_ESCAPE) => Some(Key::Escape),
                (false, false, false, VK_RETURN) => Some(Key::Enter),
                (false, false, false, VK_DELETE) => Some(Key::Recycle),
                _ => None,
            };
            let handled = command.is_some_and(|key| {
                SENDER.with_borrow(|sender| {
                    sender.as_ref().is_some_and(|sender| {
                        if !crate::app::handles_key(key) {
                            return false;
                        }
                        // 30ビット目は、キーがすでに押されていたことを示す。
                        // 押しっぱなしでタブ作成などが繰り返されるのを防ぐ。
                        if msg.lParam.0 & (1 << 30) == 0 {
                            sender.send(Message::Keyboard(key))
                        } else {
                            true
                        }
                    })
                })
            });
            if handled {
                // アプリで処理した入力は、同じ操作が画面部品にも届かないよう空のメッセージにする。
                msg.message = WM_NULL;
            }
        }
    }
    // このスレッドに別の監視処理が登録されていれば、そちらにも通知を渡す。
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}
