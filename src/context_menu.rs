//! ファイル行の右クリックで開くWindowsのポップアップメニュー。

use crate::app::Action;
use windows::{
    Win32::{
        Foundation::POINT,
        UI::{
            Input::KeyboardAndMouse::GetActiveWindow,
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HMENU, MF_STRING,
                TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenuEx,
            },
        },
    },
    core::w,
};

pub fn cursor_position() -> Option<POINT> {
    let mut point = POINT::default();
    // Windowsが初期化済みのPOINTへ現在位置を書き込む。
    unsafe { GetCursorPos(&mut point) }.ok().map(|()| point)
}

pub fn choose(point: POINT) -> windows::core::Result<Option<Action>> {
    // 自分のUIスレッドのウィンドウをポップアップの所有者にする。
    let owner = unsafe { GetActiveWindow() };
    if owner.is_invalid() {
        return Ok(None);
    }
    let menu = PopupMenu(unsafe { CreatePopupMenu()? });
    let commands = [
        (Action::Open, w!("開く")),
        (Action::Copy, w!("コピー")),
        (Action::Cut, w!("切り取り")),
        (Action::Rename, w!("名前変更")),
        (Action::Recycle, w!("ごみ箱へ")),
    ];
    for (index, (_, label)) in commands.iter().enumerate() {
        // メニューが開いている間、ラベルとメニューハンドルは有効。
        unsafe { AppendMenuW(menu.0, MF_STRING, index + 1, *label)? };
    }
    let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
    // RETURNCMDを指定すると、結果は選んだ項目の番号（キャンセル時は0）になる。
    let selected = unsafe { TrackPopupMenuEx(menu.0, flags.0, point.x, point.y, owner, None) };
    Ok(commands
        .get((selected.0 as usize).wrapping_sub(1))
        .map(|(action, _)| *action))
}

struct PopupMenu(HMENU);

impl Drop for PopupMenu {
    fn drop(&mut self) {
        // 作成したメニューを、選択やキャンセルの結果にかかわらず解放する。
        let _ = unsafe { DestroyMenu(self.0) };
    }
}
