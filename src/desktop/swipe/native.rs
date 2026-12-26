//! Windows 11の高精度タッチパッド入力。通常のスクロールはWindows側に任せる。
//! https://learn.microsoft.com/windows/win32/input-precisiontouchpad/registertouchpadcapable
//! https://learn.microsoft.com/windows/win32/input-precisiontouchpad/getpointertouchpadinfo
use super::*;
use std::cell::RefCell;
use windows::{
    Wdk::System::SystemServices::RtlGetVersion,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::ScreenToClient,
        System::{
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            SystemInformation::OSVERSIONINFOW,
        },
        UI::{
            Input::Pointer::*,
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::*,
        },
    },
    core::{BOOL, PCSTR, w},
};

type Register = unsafe extern "system" fn(HWND, BOOL) -> BOOL;
type Read = unsafe extern "system" fn(u32, *mut u32, *mut POINTER_TOUCH_INFO) -> BOOL;
const HOOK: usize = 0x46455357;

#[cfg(test)]
#[test]
#[ignore = "Windows 11 24H2以降でテスト専用の非表示ウィンドウを使う"]
fn register_and_release_touchpad() {
    // 実行中のアプリやOS設定を変更せず、テスト自身が所有するウィンドウにだけ登録。
    unsafe {
        let hwnd = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("Touchpad test"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            320,
            240,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        for _ in 0..2 {
            let hook = Hook::install(hwnd, egui::Context::default()).expect("タッチパッドを登録");
            assert!(LISTENER.with_borrow(Option::is_some));
            drop(hook);
            assert!(LISTENER.with_borrow(Option::is_none));
            assert!(!RemoveWindowSubclass(hwnd, Some(callback), HOOK).as_bool());
        }
        DestroyWindow(hwnd).unwrap();
    }
}

fn api() -> Option<(Register, Read)> {
    let mut version = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // windows 0.61にはこの2関数の定義がない。対応ビルドだけで公式の序数と型を使う。
    unsafe {
        if RtlGetVersion(&mut version).is_err() || version.dwBuildNumber < 26100 {
            return None;
        }
        let module = GetModuleHandleW(w!("user32.dll")).ok()?;
        let register = GetProcAddress(module, PCSTR(2689usize as *const u8))?;
        let read = GetProcAddress(module, PCSTR(2693usize as *const u8))?;
        Some((
            std::mem::transmute::<unsafe extern "system" fn() -> isize, Register>(register),
            std::mem::transmute::<unsafe extern "system" fn() -> isize, Read>(read),
        ))
    }
}

fn panning() -> bool {
    // TOUCHPAD_PARAMETERS v1。設定は読み取るだけで、Windowsの2本指操作の無効化を尊重する。
    let mut params = [0u32; 11];
    params[0] = 1;
    unsafe {
        SystemParametersInfoW(
            SYSTEM_PARAMETERS_INFO_ACTION(0xae),
            size_of_val(&params) as u32,
            Some(params.as_mut_ptr().cast()),
            Default::default(),
        )
    }
    .is_ok()
        && params[4] & (1 << 7) != 0
}

struct Gesture {
    target: Target,
    ids: [u32; 2],
    start: [Pos2; 2],
    motion: Motion,
}

struct Listener {
    ctx: egui::Context,
    read: Read,
    areas: Surfaces,
    current: Option<Gesture>,
    released: Option<Feedback>,
}

thread_local! {
    // 1ウィンドウにつき1つのUIスレッド。ネイティブ側にRustの参照を預けない。
    static LISTENER:RefCell<Option<Listener>>=const {RefCell::new(None)};
}

pub(super) struct Hook(HWND, Register);

impl Hook {
    pub fn install(hwnd: HWND, ctx: egui::Context) -> Option<Self> {
        let (register, read) = api()?;
        unsafe {
            if !SetWindowSubclass(hwnd, Some(callback), HOOK, 0).as_bool() {
                return None;
            }
            if !register(hwnd, true.into()).as_bool() {
                let _ = RemoveWindowSubclass(hwnd, Some(callback), HOOK);
                return None;
            }
        }
        LISTENER.set(Some(Listener {
            ctx,
            read,
            areas: Surfaces::default(),
            current: None,
            released: None,
        }));
        Some(Self(hwnd, register))
    }
    pub fn poll(&self, areas: Surfaces) -> Option<Feedback> {
        LISTENER.with_borrow_mut(|state| {
            let s = state.as_mut()?;
            s.areas = areas;
            if let Some(g) = &s.current
                && !areas.panes.contains(&Some(g.target))
            {
                s.current = None;
            }
            s.released
                .take()
                .or_else(|| s.current.as_ref()?.feedback(false))
        })
    }
}
impl Drop for Hook {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.1)(self.0, false.into());
            let _ = RemoveWindowSubclass(self.0, Some(callback), HOOK);
        }
        LISTENER.set(None);
    }
}

impl Gesture {
    fn feedback(&self, released: bool) -> Option<Feedback> {
        (self.motion.progress > 0.).then_some(Feedback {
            target: self.target,
            back: self.motion.sign > 0.,
            progress: self.motion.progress,
            released,
        })
    }
}

impl Listener {
    fn pointer(&mut self, hwnd: HWND, msg: u32, p: POINTER_INFO) {
        let id = p.pointerId;
        let mut current = self.current.take();
        if (p.pointerFlags & POINTER_FLAG_CANCELED).0 != 0
            || current.as_ref().is_some_and(|g| !g.ids.contains(&id))
        {
            return;
        }
        if current.is_none() && msg != WM_POINTERDOWN {
            return;
        }
        // 3本以上を2本に丸めない。指が離れる最後のフレームだけは直前の位置で確定可能。
        let mut frame = [POINTER_TOUCH_INFO::default(); 2];
        let mut count = 2;
        if unsafe { (self.read)(id, &mut count, frame.as_mut_ptr()) }.as_bool() && count == 2 {
            let mut pair = frame.map(|f| f.pointerInfo);
            pair.sort_unstable_by_key(|p| p.pointerId);
            if pair
                .iter()
                .any(|i| (i.pointerFlags & POINTER_FLAG_CANCELED).0 != 0)
            {
                return;
            }
            let ids = pair.map(|p| p.pointerId);
            let points = pair
                .map(|p| egui::pos2(p.ptHimetricLocation.x as f32, p.ptHimetricLocation.y as f32));
            if let Some(g) = &mut current {
                if ids != g.ids {
                    return;
                }
                g.motion
                    .update(points[0] - g.start[0], points[1] - g.start[1]);
            } else {
                let mut point = p.ptPixelLocation;
                if !unsafe { ScreenToClient(hwnd, &mut point) }.as_bool()
                    || !panning()
                    || pair
                        .iter()
                        .any(|i| (i.pointerFlags & POINTER_FLAG_INCONTACT).0 == 0)
                {
                    return;
                }
                let Some(target) = self.areas.hit(egui::pos2(point.x as f32, point.y as f32))
                else {
                    return;
                };
                current = Some(Gesture {
                    target,
                    ids,
                    start: points,
                    motion: Motion::default(),
                });
            }
        } else if msg != WM_POINTERUP || count > 2 {
            return;
        }
        if msg == WM_POINTERUP {
            self.released = current.and_then(|g| g.feedback(true));
        } else {
            self.current = current;
        }
    }
}

unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    let id = (w.0 & 0xffff) as u32;
    let mut pad = false;
    if matches!(
        msg,
        WM_POINTERUPDATE
            | WM_POINTERDOWN
            | WM_POINTERUP
            | WM_POINTERLEAVE
            | WM_POINTERCAPTURECHANGED
            | WM_KILLFOCUS
    ) {
        let mut p = POINTER_INFO::default();
        let pointer = matches!(msg, WM_POINTERUPDATE | WM_POINTERDOWN | WM_POINTERUP);
        let valid = pointer && unsafe { GetPointerInfo(id, &mut p) }.is_ok();
        pad = valid && p.pointerType == PT_TOUCHPAD;
        let ctx = LISTENER.try_with(|slot| {
            let mut state = slot.try_borrow_mut().ok()?;
            let s = state.as_mut()?;
            if msg == WM_KILLFOCUS {
                s.current = None;
                s.released = None;
            } else if pad {
                s.pointer(hwnd, msg, p);
            } else if !valid && s.current.as_ref().is_some_and(|g| g.ids.contains(&id)) {
                s.current = None;
            } else {
                return None;
            }
            Some(s.ctx.clone())
        });
        if let Ok(Some(ctx)) = ctx {
            ctx.request_repaint();
        }
    }
    // winitのタッチスクリーン処理にタッチパッドを混ぜず、OSにホイール変換を依頼。
    if pad {
        unsafe { DefWindowProcW(hwnd, msg, w, l) }
    } else {
        unsafe { DefSubclassProc(hwnd, msg, w, l) }
    }
}
