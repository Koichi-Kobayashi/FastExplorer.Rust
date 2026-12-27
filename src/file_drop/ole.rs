//! 外部からのファイルを受け取るOLEドロップ先。ウィンドウと同じSTAで登録・解除する。
use super::{Effect, Items, Transfer, blocked};
use eframe::egui::{Context, Pos2, pos2};
use fast_explorer::shell::drop_data::{self, Files};
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};
use windows::{
    Win32::{
        Foundation::{HWND, POINT, POINTL},
        Graphics::Gdi::ScreenToClient,
        System::{
            Com::IDataObject,
            Ole::{
                DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_MOVE, DROPEFFECT_NONE, IDropTarget,
                IDropTarget_Impl, OleInitialize, OleUninitialize, RegisterDragDrop, RevokeDragDrop,
            },
            SystemServices::{MK_CONTROL, MK_RBUTTON, MK_SHIFT, MODIFIERKEYS_FLAGS},
        },
    },
    core::{Ref, Result, implement},
};

#[derive(Clone, Copy)]
struct Intent {
    allowed: DROPEFFECT,
    preferred: DROPEFFECT,
    keys: MODIFIERKEYS_FLAGS,
}

impl Intent {
    fn choose(self, path: &Path, target: &Path) -> Option<Effect> {
        if !path.is_absolute() || !target.is_absolute() || blocked(path, target) {
            return None;
        }
        let ctrl = self.keys.contains(MK_CONTROL);
        let shift = self.keys.contains(MK_SHIFT);
        let effect = if ctrl {
            Effect::Copy
        } else if shift {
            Effect::Move
        } else if self.preferred == DROPEFFECT_COPY || !self.allowed.contains(DROPEFFECT_MOVE) {
            Effect::Copy
        } else if self.preferred == DROPEFFECT_MOVE {
            Effect::Move
        } else if self.preferred != DROPEFFECT_NONE {
            return None; // リンク作成を移動に読み替えない。
        } else {
            Effect::for_drag(path.parent()?, target, false, false)
        };
        self.allowed.contains(native(effect)).then_some(effect)
    }
}

fn native(effect: Effect) -> DROPEFFECT {
    match effect {
        Effect::Copy => DROPEFFECT_COPY,
        Effect::Move => DROPEFFECT_MOVE,
    }
}

#[derive(Clone)]
struct Drag {
    files: Files,
    first: PathBuf,
    intent: Intent,
    point: POINTL,
    // 画面が強調表示した場所だけを受け付ける。古いフレームの別フォルダーに渡さない。
    landing: Rc<RefCell<Option<PathBuf>>>,
}

#[derive(Clone)]
pub struct Hover {
    pub pos: Pos2,
    pub released: bool,
    drag: Drag,
}

impl Hover {
    pub fn confirm(&self, folder: &Path) -> Option<Effect> {
        let effect = self.drag.intent.choose(&self.drag.first, folder)?;
        let mut landing = self.drag.landing.borrow_mut();
        if self.released {
            if landing.as_deref() != Some(folder) {
                return None;
            }
        } else {
            *landing = Some(folder.into());
        }
        Some(effect)
    }

    pub fn transfer(&self, destination: PathBuf) -> Option<Transfer> {
        if !self.released {
            return None;
        }
        let effect = self.confirm(&destination)?;
        Some(Transfer {
            items: Items::External(self.drag.files.clone()),
            destination,
            effect,
        })
    }
}

#[derive(Default)]
struct State {
    current: Option<Drag>,
    dropped: Option<Drag>,
}

#[implement(IDropTarget)]
struct Receiver {
    state: Rc<RefCell<State>>,
    ctx: Context,
}

impl Receiver_Impl {
    fn over(&self, keys: MODIFIERKEYS_FLAGS, point: &POINTL, effect: *mut DROPEFFECT) {
        // OLEはコールバック中だけ書き込み可能な効果フラグを渡す。
        let Some(effect) = (unsafe { effect.as_mut() }) else {
            return;
        };
        let allowed = *effect;
        *effect = DROPEFFECT_NONE;
        if let Some(drag) = self.state.borrow_mut().current.as_mut() {
            drag.intent.keys = keys;
            drag.intent.allowed = allowed;
            drag.point = *point;
            if let Some(folder) = drag.landing.borrow().as_ref()
                && let Some(action) = drag.intent.choose(&drag.first, folder)
            {
                *effect = native(action);
            }
        }
        self.ctx.request_repaint();
    }
}

impl IDropTarget_Impl for Receiver_Impl {
    fn DragEnter(
        &self,
        source: Ref<'_, IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let current = source.as_ref().and_then(|data| {
            if keys.contains(MK_RBUTTON) {
                return None;
            }
            let files = Files::read(data)?;
            let first = files.paths().next()?;
            Some(Drag {
                files,
                first,
                intent: Intent {
                    allowed: DROPEFFECT_NONE,
                    preferred: drop_data::preferred(data),
                    keys,
                },
                point: *point,
                landing: Default::default(),
            })
        });
        self.state.borrow_mut().current = current;
        self.over(keys, point, effect);
        Ok(())
    }
    fn DragOver(
        &self,
        keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        self.over(keys, point, effect);
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.state.borrow_mut().current = None;
        self.ctx.request_repaint();
        Ok(())
    }
    fn Drop(
        &self,
        source: Ref<'_, IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let current = self.state.borrow_mut().current.take();
        self.ctx.request_repaint();
        let Some(effect) = (unsafe { effect.as_mut() }) else {
            return Ok(());
        };
        let allowed = *effect;
        *effect = DROPEFFECT_NONE;
        let (Some(data), Some(mut drag)) = (source.as_ref(), current) else {
            return Ok(());
        };
        drag.intent.allowed = allowed;
        drag.intent.keys = keys;
        drag.point = *point;
        let action = drag
            .landing
            .borrow()
            .as_ref()
            .and_then(|folder| drag.intent.choose(&drag.first, folder));
        let Some(action) = action else { return Ok(()) };
        // 途中で内容が入れ替わったデータを処理しない。借用を解いてから外部COMを呼ぶ。
        if self.state.borrow().dropped.is_some() || Files::read(data).as_ref() != Some(&drag.files)
        {
            return Ok(());
        }
        match action {
            Effect::Copy => *effect = DROPEFFECT_COPY,
            // 移動時は戻り値とPerformed DropEffectの両方をNONEにする。
            // 送信側が通知を拒んだら転送を開始しない。
            Effect::Move if drop_data::own_move(data).is_err() => return Ok(()),
            Effect::Move => {}
        }
        self.state.borrow_mut().dropped = Some(drag);
        self.ctx.request_repaint();
        Ok(())
    }
}

/// Rcを含むため、別スレッドへ登録を持ち出せない。
pub struct Listener {
    hwnd: HWND,
    state: Rc<RefCell<State>>,
}
impl Listener {
    pub fn attach(hwnd: HWND, ctx: Context) -> Result<Self> {
        let state = Rc::new(RefCell::new(State::default()));
        let target: IDropTarget = Receiver {
            state: state.clone(),
            ctx,
        }
        .into();
        unsafe {
            OleInitialize(None)?;
            if let Err(e) = RegisterDragDrop(hwnd, &target) {
                OleUninitialize();
                return Err(e);
            }
        }
        Ok(Self { hwnd, state })
    }

    pub fn frame(&self, scale: f32) -> Option<Hover> {
        let mut state = self.state.borrow_mut();
        let released = state.dropped.is_some();
        let drag = state.dropped.take().or_else(|| state.current.clone())?;
        drop(state);
        if !released {
            drag.landing.borrow_mut().take();
        }
        let mut point = POINT {
            x: drag.point.x,
            y: drag.point.y,
        };
        unsafe { ScreenToClient(self.hwnd, &mut point) }.ok().ok()?;
        Some(Hover {
            pos: pos2(point.x as f32, point.y as f32) / scale,
            released,
            drag,
        })
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        unsafe {
            let _ = RevokeDragDrop(self.hwnd);
            OleUninitialize();
        }
    }
}

#[cfg(test)]
pub fn test_drop(pos: Pos2, file: &PathBuf, folder: &Path, moving: bool) -> Hover {
    use fast_explorer::shell::menu::Prepared;
    unsafe { OleInitialize(None).unwrap() };
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { OleUninitialize() }
        }
    }
    let _ole = Apartment;
    let data = Prepared::new(std::slice::from_ref(file))
        .unwrap()
        .drag_data()
        .unwrap();
    let state = Rc::new(RefCell::new(State::default()));
    let receiver: IDropTarget = Receiver {
        state: state.clone(),
        ctx: Context::default(),
    }
    .into();
    let point = POINTL::default();
    let allowed = DROPEFFECT_COPY | DROPEFFECT_MOVE;
    let keys = if moving { MK_SHIFT } else { MK_CONTROL };
    let mut effect = allowed;
    unsafe {
        receiver.DragEnter(&data, keys, point, &mut effect).unwrap();
        receiver.DragLeave().unwrap();
        assert!(state.borrow().current.is_none());
        effect = allowed;
        receiver.DragEnter(&data, keys, point, &mut effect).unwrap();
        let over = Hover {
            pos,
            released: false,
            drag: state.borrow().current.clone().unwrap(),
        };
        assert!(over.confirm(folder).is_some());
        effect = allowed;
        receiver.DragOver(keys, point, &mut effect).unwrap();
        assert_eq!(
            effect,
            if moving {
                DROPEFFECT_MOVE
            } else {
                DROPEFFECT_COPY
            }
        );
        effect = allowed;
        receiver.Drop(&data, keys, point, &mut effect).unwrap();
    }
    assert_eq!(
        effect,
        if moving {
            DROPEFFECT_NONE
        } else {
            DROPEFFECT_COPY
        }
    );
    assert_eq!(std::fs::read(file).unwrap(), b"original");
    let drag = state.borrow_mut().dropped.take().unwrap();
    Hover {
        pos,
        released: true,
        drag,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_operations_override_preferences_and_reject_invalid_targets() {
        let file = Path::new(r"C:\元\名前.txt");
        let local = Path::new(r"C:\先");
        let remote = Path::new(r"D:\先");
        let mut i = Intent {
            allowed: DROPEFFECT_COPY | DROPEFFECT_MOVE,
            preferred: DROPEFFECT_NONE,
            keys: MODIFIERKEYS_FLAGS(0),
        };
        assert_eq!(i.choose(file, local), Some(Effect::Move));
        assert_eq!(i.choose(file, remote), Some(Effect::Copy));
        assert_eq!(i.choose(file, file.parent().unwrap()), None);
        assert_eq!(i.choose(file, file), None);
        i.preferred = DROPEFFECT_COPY;
        assert_eq!(i.choose(file, local), Some(Effect::Copy));
        i.keys = MK_SHIFT;
        assert_eq!(i.choose(file, remote), Some(Effect::Move));
        i.allowed = DROPEFFECT_COPY;
        assert_eq!(i.choose(file, local), None);
        i.keys = MK_CONTROL;
        i.allowed = DROPEFFECT_MOVE;
        assert_eq!(i.choose(file, remote), None);
    }
}
