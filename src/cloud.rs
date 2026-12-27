//! OneDriveの状態はアイコン用の子プロセスでWindows Shellに問い合わせる。
//! ファイル本体の読み込みやダウンロード要求は行わない。
use crate::language::tr;
mod native;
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

pub struct Badge {
    pub reference: String,
    pub label: String,
}

impl Status {
    pub fn read(path: &Path) -> (Self, Vec<Badge>) {
        // アイコン用ReaderがこのスレッドのCOMを初期化済み。Shell項目は同じスレッドで解放する。
        let result: windows::core::Result<IShellItem2> =
            unsafe { SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None) };
        let Ok(item) = result else {
            return Default::default();
        };
        let state = unsafe { item.GetProperty(&PKEY_StorageProviderState) }
            .ok()
            .and_then(|raw| native::number(&raw));
        let shared = unsafe { item.GetBool(&PKEY_IsShared) }.is_ok_and(|b| b.as_bool());
        let presentation = native::presentation(&item);
        let display = state.or_else(|| presentation.as_ref().map(|p| p.0));
        let facts = if matches!(display, Some(2 | 3)) {
            native::facts(path)
        } else {
            None
        };
        let status = Self::from_shell(display, shared).checked(facts);
        // CFAPIと不整合な場合や、2種類の値が違う場合に独自バッジで状態を断定しない。
        let badges = presentation
            .filter(|(value, _)| *value == u32::from(status.0 & 127))
            .map(|p| p.1)
            .unwrap_or_default();
        (status, badges)
    }

    fn checked(self, facts: Option<(bool, bool)>) -> Self {
        let Some((pinned, synced)) = facts else {
            return self;
        };
        let state = self.0 & 127;
        if (state == 3 && !pinned) || (matches!(state, 2 | 3) && !synced) {
            // 矛盾する状態を緑色のチェックにしない。共有の情報は独立に残す。
            return Self((self.0 & 128) | 126);
        }
        self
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
            1 => ('\u{e753}', tr("オンラインのみ")),
            2 => ('\u{e930}', tr("このデバイスで使用可能")),
            3 => ('\u{e73e}', tr("このデバイス上で常に保持する")),
            4 => ('\u{e898}', tr("アップロード待ち")),
            5 => ('\u{e896}', tr("ダウンロード待ち")),
            6 => ('\u{e895}', tr("同期中")),
            7 => ('\u{ea39}', tr("同期エラー")),
            8 => ('\u{e7ba}', tr("警告")),
            9 => ('\u{e711}', tr("同期対象外")),
            10 => ('\u{e823}', tr("同期待ち")),
            126 => ('\u{e7ba}', "同期状態とローカルの情報が一致しません"),
            _ => ('\u{e9ce}', tr("同期状態は不明です")),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn placeholder_facts_can_refute_but_never_invent_a_sync_status() {
        assert_eq!(Status(3).checked(Some((true, true))).0, 3);
        assert_eq!(Status(3).checked(Some((false, true))).0, 126);
        assert_eq!(Status(2).checked(Some((false, false))).0, 126);
        assert!(Status(130).checked(Some((true, false))).shared());
        assert!(Status(0).checked(Some((true, true))).detail().is_none());
        assert_eq!(Status(7).checked(None).0, 7);
    }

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
