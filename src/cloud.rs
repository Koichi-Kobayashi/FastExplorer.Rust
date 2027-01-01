//! OneDriveの状態はアイコン用の子プロセスでWindows Shellに問い合わせる。
//! ファイル本体の読み込みやダウンロード要求は行わない。
use crate::language::tr;
mod native;
pub use native::sync_reference;
use std::path::Path;
use windows::{
    Win32::{
        Storage::EnhancedStorage::{PKEY_IsShared, PKEY_StorageProviderState},
        System::{
            Com::StructuredStorage::PROPVARIANT,
            Variant::{VT_EMPTY, VT_NULL},
        },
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

#[derive(Default)]
pub struct Badges {
    pub items: Vec<Badge>,
    pub sync_last: bool,
}

impl Status {
    // 下位7ビットのうちShellの状態値と重ならない領域で、問い合わせ結果を分ける。
    // 0 は状態なし。7 は同期そのもののエラーで、情報の取得失敗とは別。
    const NOT_PROVIDED: u8 = 124;
    pub(crate) const UNAVAILABLE: Self = Self(125);

    // 共有フラグは同期画像の種類に影響しない。Windows が「同期中」と同じ画像を
    // 返すアップロード待ち・ダウンロード待ち・同期待ちは、従来の矢印と時計で区別する。
    pub fn sync_code(self) -> Option<usize> {
        let code = self.0 & 127;
        matches!(code, 1..=3 | 6..=9).then_some(usize::from(code))
    }

    pub fn read(path: &Path) -> (Self, Badges) {
        // アイコン用ReaderがこのスレッドのCOMを初期化済み。Shell項目は同じスレッドで解放する。
        let result: windows::core::Result<IShellItem2> =
            unsafe { SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None) };
        let Ok(item) = result else {
            return (Self::UNAVAILABLE, Badges::default());
        };
        let state = unsafe { item.GetProperty(&PKEY_StorageProviderState) };
        let shared = unsafe { item.GetBool(&PKEY_IsShared) }.is_ok_and(|b| b.as_bool());
        let presentation = native::presentation(&item);
        let display = Self::resolve(state, presentation.as_ref().map(|p| p.0), shared);
        let facts = if matches!(display.0 & 127, 2 | 3) {
            native::facts(path)
        } else {
            None
        };
        display.with_badges(facts, presentation)
    }

    fn with_badges(
        self,
        facts: Option<(bool, bool)>,
        presentation: Option<(u32, Badges)>,
    ) -> (Self, Badges) {
        let status = self.checked(facts);
        // CFAPIと不整合な場合や、2種類の値が違う場合に独自バッジで状態を断定しない。
        let badges = presentation
            .filter(|(value, _)| *value == u32::from(status.0 & 127))
            .map(|p| p.1)
            .unwrap_or_default();
        (status, badges)
    }

    fn resolve(
        state: windows::core::Result<PROPVARIANT>,
        presentation: Option<u32>,
        shared: bool,
    ) -> Self {
        // 有効なUIStatusがあれば従来どおり補完する。Shellの明示した0を
        // ほかの値で置き換えたり、未知の数値を小さな整数に丸めたりしない。
        let number = state
            .as_ref()
            .ok()
            .and_then(native::number)
            .or(presentation);
        if number.is_some() {
            return Self::from_shell(number, shared);
        }
        let code = match state {
            Err(_) => Self::UNAVAILABLE.0,
            Ok(raw) if matches!(raw.vt(), VT_EMPTY | VT_NULL) => Self::NOT_PROVIDED,
            Ok(_) => 127,
        };
        Self(code | if shared { 128 } else { 0 })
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
            Self::NOT_PROVIDED => ('\u{e946}', tr("同期状態が提供されていません")),
            125 => ('\u{e9ce}', tr("同期状態を取得できませんでした")),
            126 => ('\u{e7ba}', tr("同期状態とローカルの情報が一致しません")),
            _ => ('\u{e9ce}', tr("同期状態は不明です")),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_numbers_never_impersonate_worker_diagnostics_or_sharing() {
        // 124 は値が提供されなかったときの内部コード。Shell が数値 124 を
        // 実際に返した場合や共有ビット相当の値を返した場合は、未知として扱う。
        for shared in [false, true] {
            let flag = if shared { 128 } else { 0 };
            let absent = Status::resolve(Ok(PROPVARIANT::default()), None, shared);
            assert_eq!(absent.0, 124 | flag);
            for number in (11..=255u32).chain([256, 257, u32::MAX]) {
                let status = Status::resolve(Ok(number.into()), Some(2), shared);
                assert_eq!(status.0, 127 | flag, "{number}");
                assert_ne!(status.detail(), absent.detail());
                assert!(status.sync_code().is_none());
            }
            for number in 0..=10u32 {
                let status = Status::resolve(Ok(number.into()), None, shared);
                assert_eq!(status.0, number as u8 | flag);
                assert_eq!(
                    status.sync_code(),
                    matches!(number, 1..=3 | 6..=9).then_some(number as usize)
                );
            }
        }
    }

    #[test]
    fn property_outcomes_keep_failure_absence_and_sync_error_separate() {
        use windows::Win32::Foundation::E_FAIL;
        for shared in [true, false] {
            for (property, fallback, expected) in [
                (Err(E_FAIL.into()), None, 125),
                (Ok(PROPVARIANT::default()), None, 124),
                (Ok(PROPVARIANT::from("2")), None, 127),
                (Ok(PROPVARIANT::from(257u32)), Some(3), 127),
                (Ok(PROPVARIANT::from(7u32)), Some(3), 7),
                (Ok(PROPVARIANT::from(0u32)), Some(1), 0),
                (Err(E_FAIL.into()), Some(1), 1),
                (Ok(PROPVARIANT::default()), Some(2), 2),
            ] {
                let status = Status::resolve(property, fallback, shared);
                assert_eq!(status.0 & 127, expected);
                assert_eq!(status.shared(), shared);
                assert_eq!(status.detail().is_some(), expected != 0);
                if expected > 10 {
                    assert_eq!(status.sync_code(), None);
                }
            }
        }
        for language in crate::language::Language::all() {
            language.with_active(|| {
                let tips = [7, 124, 125, 126, 127].map(|v| Status(v).detail().unwrap().1);
                assert_eq!(
                    tips.into_iter()
                        .collect::<std::collections::HashSet<_>>()
                        .len(),
                    tips.len()
                );
                for tip in &tips[1..3] {
                    assert_eq!(tip.starts_with("同期状態"), language.code() == "ja-JP");
                }
            });
        }
    }

    #[test]
    fn transient_pin_and_sync_facts_reject_only_contradictory_checks() {
        for (code, pinned_synced, pinned_pending, unpinned_synced, unpinned_pending) in [
            (1, 1, 1, 1, 1),
            (2, 2, 126, 2, 126),
            (3, 3, 126, 126, 126),
            (6, 6, 6, 6, 6),
            (7, 7, 7, 7, 7),
        ] {
            for shared in [0, 128] {
                let s = Status(code | shared);
                for (facts, expected) in [
                    (None, code),
                    (Some((true, true)), pinned_synced),
                    (Some((true, false)), pinned_pending),
                    (Some((false, true)), unpinned_synced),
                    (Some((false, false)), unpinned_pending),
                ] {
                    assert_eq!(s.checked(facts).0, expected | shared);
                }
            }
        }
    }

    #[test]
    fn sync_transitions_hide_stale_provider_badges_but_keep_windows_sharing() {
        // オンラインのみ → ダウンロード済み → 常に保持 → オンラインのみ。
        // Shellの状態・追加情報・ローカルの属性が別々に届く場合を再現する。
        for (shell, provider, facts, expected, show) in [
            (1_u32, 1, None, 1, true),
            (2, 1, Some((false, true)), 2, false),
            (2, 2, Some((false, false)), 126, false),
            (2, 2, Some((false, true)), 2, true),
            (3, 3, Some((false, true)), 126, false),
            (3, 3, Some((true, true)), 3, true),
            (1, 3, None, 1, false),
            (1, 1, None, 1, true),
        ] {
            for shared in [false, true] {
                let display = Status::resolve(Ok(shell.into()), Some(provider), shared);
                let badges = Badges {
                    items: vec![Badge {
                        reference: "share.ico".into(),
                        label: "共有中".into(),
                    }],
                    sync_last: true,
                };
                let (status, badges) = display.with_badges(facts, Some((provider, badges)));
                assert_eq!(status.0 & 127, expected);
                assert_eq!(status.shared(), shared);
                assert_eq!(badges.items.len(), usize::from(show));
                assert_eq!(badges.sync_last, show);
            }
        }
    }

    #[test]
    fn sharing_does_not_change_the_icon_and_pending_states_remain_distinct() {
        for code in 0..=127 {
            assert_eq!(Status(code).sync_code(), Status(code | 128).sync_code());
        }
        for code in [4, 5, 10, 126, 127] {
            assert!(Status(code).sync_code().is_none());
            assert!(Status(code).detail().is_some());
        }
        assert_ne!(Status(2).sync_code(), Status(3).sync_code());
    }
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
    fn conflicting_status_keeps_sharing_and_uses_the_current_language() {
        use crate::language::Language;

        let status = Status(3 | 128).checked(Some((false, true)));
        assert!(status.shared());
        for language in Language::all() {
            let previous = language.activate();
            let (icon, message) = status.detail().unwrap();
            previous.activate();
            assert_eq!(icon, '\u{e7ba}');
            assert!(!message.is_empty());
            assert_eq!(
                message == "同期状態とローカルの情報が一致しません",
                language.code() == "ja-JP"
            );
        }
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
