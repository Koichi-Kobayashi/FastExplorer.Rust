//! OneDriveの状態はアイコン用の子プロセスでWindows Shellに問い合わせる。
//! ファイル本体の読み込みやダウンロード要求は行わない。
use std::path::Path;
use windows::{
    Win32::{
        Storage::EnhancedStorage::{PKEY_IsShared, PKEY_StorageProviderState},
        UI::Shell::{IShellItem2, SHCreateItemFromParsingName},
    },
    core::HSTRING,
};

// 下位7ビットはStorageProviderState、最上位ビットはWindowsが報告した共有フラグ。
#[derive(Clone, Copy, Default)]
pub struct Status(pub u8);

impl Status {
    pub fn read(path: &Path) -> Self {
        // アイコン用ReaderがこのスレッドのCOMを初期化済み。Shell項目は同じスレッドで解放する。
        let result: windows::core::Result<IShellItem2> =
            unsafe { SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None) };
        let Ok(item) = result else {
            return Self::default();
        };
        let state = unsafe { item.GetUInt32(&PKEY_StorageProviderState) }.ok();
        let shared = unsafe { item.GetBool(&PKEY_IsShared) }.is_ok_and(|b| b.as_bool());
        Self::from_shell(state, shared)
    }

    fn from_shell(state: Option<u32>, shared: bool) -> Self {
        let code = match state {
            None => 0,
            Some(v @ 0..=10) => v as u8,
            Some(_) => 127,
        };
        Self(code | if shared { 128 } else { 0 })
    }

    pub fn shared(self) -> bool {
        self.0 & 128 != 0
    }

    pub fn detail(self) -> Option<(char, &'static str)> {
        // 不明な状態から「同期済み」を推定しない。
        Some(match self.0 & 127 {
            0 => return None,
            1 => ('\u{e753}', "オンラインのみ"),
            2 => ('\u{e930}', "このデバイスで使用可能"),
            3 => ('\u{e73e}', "このデバイス上で常に保持する"),
            4 => ('\u{e898}', "アップロード待ち"),
            5 => ('\u{e896}', "ダウンロード待ち"),
            6 => ('\u{e895}', "同期中"),
            7 => ('\u{ea39}', "同期エラー"),
            8 => ('\u{e7ba}', "警告"),
            9 => ('\u{e711}', "同期対象外"),
            10 => ('\u{e823}', "同期待ち"),
            _ => ('\u{e9ce}', "同期状態は不明です"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sharing_does_not_imply_a_successful_sync() {
        assert!(Status::from_shell(None, true).detail().is_none());
        assert!(Status::from_shell(Some(7), true).shared());
        assert_eq!(
            Status::from_shell(Some(7), true).detail().unwrap().1,
            "同期エラー"
        );
        assert_eq!(
            Status::from_shell(Some(257), false).detail().unwrap().1,
            "同期状態は不明です"
        );
    }
}
