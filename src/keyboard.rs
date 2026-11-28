//! ショートカットキーを検出し、画面の状態を管理する `app.rs` に操作を伝える。

use crate::app::Message;
use std::cell::RefCell;
use windows::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    System::Threading::GetCurrentThreadId,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use windows_reactor::LocalSender;

thread_local! {
    static SENDER: RefCell<Option<LocalSender<Message>>> = const { RefCell::new(None) };
}

pub struct Hook(HHOOK);

impl Hook {
    pub fn install(sender: LocalSender<Message>) -> windows::core::Result<Self> {
        // キー入力を監視する範囲は、このアプリの画面を担当するスレッド。
        let hook = unsafe {
            SetWindowsHookExW(WH_GETMESSAGE, Some(keyboard), None, GetCurrentThreadId())?
        };
        SENDER.set(Some(sender));
        Ok(Self(hook))
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // 画面の終了時に、登録したスレッドでキー入力の監視を解除する。
        let _ = unsafe { UnhookWindowsHookEx(self.0) };
        SENDER.set(None);
    }
}

#[derive(Clone, Copy)]
pub enum Key {
    NewTab,
    CloseTab,
    NextTab,
    PreviousTab,
    Address,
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

unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && wparam.0 == PM_REMOVE.0 as usize && lparam.0 != 0 {
        // Windowsがこの呼び出しに渡した、書き換え可能な入力メッセージを参照する。
        let msg = unsafe { &mut *(lparam.0 as *mut MSG) };
        if matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
            let (control, shift) = modifiers();
            let alt = unsafe { GetKeyState(i32::from(VK_MENU.0)) < 0 };
            let key = VIRTUAL_KEY(msg.wParam.0 as u16);
            let command = match (control, alt, shift, key) {
                (true, false, false, VK_T) => Some(Key::NewTab),
                (true, false, false, VK_W) => Some(Key::CloseTab),
                (true, false, false, VK_TAB) => Some(Key::NextTab),
                (true, false, true, VK_TAB) => Some(Key::PreviousTab),
                (true, false, false, VK_L) => Some(Key::Address),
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
