//! 実行ファイルと設定ディレクトリごとに、同時に開いているウィンドウに番号を割り当てる。
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Foundation::{HANDLE, HWND, LPARAM},
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, PCWSTR},
};

// テスト用・通常用の保存先を混ぜない。パス自体はウィンドウプロパティに書かない。
fn mark() -> PCWSTR {
    use std::hash::{DefaultHasher, Hash, Hasher};
    static NAME: std::sync::OnceLock<windows::core::HSTRING> = std::sync::OnceLock::new();
    let name = NAME.get_or_init(|| {
        let mut hash = DefaultHasher::new();
        std::env::var_os("FAST_EXPLORER_SETTINGS_DIR").hash(&mut hash);
        std::env::current_exe().ok().hash(&mut hash);
        windows::core::HSTRING::from(format!("FastExplorer.Rust.Identity.v2.{:x}", hash.finish()))
    });
    PCWSTR(name.as_ptr())
}

// ポインターの移動中は、毎回全ウィンドウを列挙せずに直下の窓だけを調べる。
pub(crate) fn number(hwnd: HWND) -> Option<usize> {
    let id = unsafe { GetPropW(hwnd, mark()) }.0 as usize;
    (id != 0).then_some(id)
}

pub(crate) fn windows() -> Vec<(HWND, usize)> {
    let mut result = Vec::new();
    let data = LPARAM(std::ptr::from_mut(&mut result) as isize);
    if unsafe { EnumWindows(Some(collect), data) }.is_err() {
        result.clear();
    }
    result
}

#[derive(Default)]
pub(crate) struct Identity {
    own: Option<(HWND, usize)>,
    multiple: bool,
    pub(crate) next: Option<Instant>,
}

impl Drop for Identity {
    fn drop(&mut self) {
        if let Some((hwnd, id)) = self.own {
            unsafe {
                if GetPropW(hwnd, mark()).0 as usize == id {
                    let _ = RemovePropW(hwnd, mark());
                }
            }
        }
    }
}

unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
    unsafe {
        // EnumWindowsは呼び出し元スレッドで列挙し、戻るまでVecが存在する。
        if let Some(id) = number(hwnd) {
            let windows = &mut *(data.0 as *mut Vec<(HWND, usize)>);
            windows.push((hwnd, id));
        }
        BOOL(1)
    }
}

fn slot(windows: &[(HWND, usize)]) -> usize {
    // 他のウィンドウを閉じたときに残ったウィンドウの色が変わらないよう空き番号を使う。
    (1..=windows.len() + 1)
        .find(|n| !windows.iter().any(|(_, id)| id == n))
        .unwrap_or(1)
}

impl Identity {
    pub fn visible_number(&self) -> Option<usize> {
        self.number().filter(|_| self.multiple)
    }

    pub fn number(&self) -> Option<usize> {
        self.own.map(|(_, id)| id)
    }

    pub(crate) fn refresh(&mut self, hwnd: HWND, focus_changed: bool) {
        let now = Instant::now();
        if focus_changed || self.next.is_none_or(|next| now >= next) {
            self.next = Some(now + Duration::from_secs(3));
            let windows = windows();
            unsafe {
                self.multiple = windows.iter().any(|(other, _)| *other != hwnd);
                if self.own.is_none() {
                    let id = slot(&windows);
                    if SetPropW(hwnd, mark(), Some(HANDLE(id as *mut _))).is_ok() {
                        self.own = Some((hwnd, id));
                    }
                }
            }
        }
    }
}

#[test]
fn vacant_color_slot_keeps_other_windows_stable() {
    assert_eq!(slot(&[]), 1);
    assert_eq!(slot(&[(HWND::default(), 1), (HWND::default(), 3)]), 2);
    assert_eq!(slot(&[(HWND::default(), 2)]), 1);
}
