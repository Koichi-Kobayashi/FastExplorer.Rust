//! GPUI 0.3 の Windows 版は許可フラグと修飾キーを捨て、常にコピーを返す。
//! 登録先の HWND はそのままにし、OLE の交渉だけをここで行う。描画・タブ・
//! ペインのヒットテストは GPUI の FileDropEvent を通して共用する。
use super::{Intent, SENDING};
use crate::journal::{ParentCache, TransferSource};
use fast_explorer::shell::drop_data::{self, Files};
use gpui::{App, ExternalPaths, FileDropEvent, PlatformInput, Window, point, px};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    cell::{OnceCell, RefCell},
    path::{Path, PathBuf},
    sync::{Arc, OnceLock, Weak},
};
use windows::{
    Win32::{
        Foundation::{HWND, POINT, POINTL},
        Graphics::Gdi::ScreenToClient,
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IDataObject},
            Ole::{
                DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_NONE,
                IDropTarget, IDropTarget_Impl, MK_ALT, RegisterDragDrop, RevokeDragDrop,
            },
            SystemServices::{MK_CONTROL, MK_RBUTTON, MK_SHIFT, MODIFIERKEYS_FLAGS},
        },
        UI::Shell::{CLSID_DragDropHelper, IDropTargetHelper},
    },
    core::{Ref, Result, implement},
};

type Sources = Arc<Vec<TransferSource>>;
type Probe = OnceLock<Sources>;

#[cfg(test)]
mod tests;

fn action(allowed: DROPEFFECT, keys: MODIFIERKEYS_FLAGS, preferred: DROPEFFECT) -> Option<Intent> {
    if keys.contains(MK_RBUTTON) || keys.0 & MK_ALT != 0 {
        return None;
    }
    let ctrl = keys.contains(MK_CONTROL);
    let shift = keys.contains(MK_SHIFT);
    if shift {
        return (!ctrl && allowed.contains(DROPEFFECT_MOVE)).then_some(Intent::Move);
    }
    if !ctrl
        && !matches!(
            preferred,
            DROPEFFECT_NONE | DROPEFFECT_COPY | DROPEFFECT_MOVE
        )
        && preferred != (DROPEFFECT_COPY | DROPEFFECT_LINK)
    {
        return None;
    }
    allowed.contains(DROPEFFECT_COPY).then_some(Intent::Copy)
}

// 移動を要求した時だけワーカーで記録する。OLE の同期コールバックで
// ネットワークドライブを開かず、移動の準備が済むまではドロップ不可とする。
fn capture(files: Files, pending: Weak<Probe>) {
    let mut parents = ParentCache::default();
    let mut sources = Vec::new();
    for path in files.paths() {
        if pending.strong_count() == 0 {
            return;
        }
        if !super::file_path(&path) || path.file_name().is_none() {
            return;
        }
        let Some(source) = TransferSource::capture(&path, &mut parents) else {
            return;
        };
        sources.push(source);
    }
    if let Some(probe) = pending.upgrade() {
        let _ = probe.set(Arc::new(sources));
    }
}

struct Offer {
    files: Files,
    preferred: DROPEFFECT,
    probe: Option<Arc<Probe>>,
}

impl Offer {
    fn inspect(data: &IDataObject) -> Option<Self> {
        let files = Files::read(data)?;
        let preferred = drop_data::preferred(data)?;
        Some(Self {
            files,
            preferred,
            probe: None,
        })
    }

    fn ready(&self) -> Option<Sources> {
        self.probe.as_ref()?.get().cloned()
    }

    fn effect(&self, allowed: DROPEFFECT, keys: MODIFIERKEYS_FLAGS) -> DROPEFFECT {
        match action(allowed, keys, self.preferred) {
            Some(Intent::Copy) => DROPEFFECT_COPY,
            Some(Intent::Move) if self.ready().is_some() => DROPEFFECT_MOVE,
            _ => DROPEFFECT_NONE,
        }
    }

    fn finish(
        self,
        data: &IDataObject,
        allowed: DROPEFFECT,
        keys: MODIFIERKEYS_FLAGS,
    ) -> Option<Submission> {
        let effect = self.effect(allowed, keys);
        if effect == DROPEFFECT_NONE
            || Files::read(data).as_ref() != Some(&self.files)
            || drop_data::preferred(data) != Some(self.preferred)
        {
            return None;
        }
        let sources = if effect == DROPEFFECT_MOVE {
            // 移動するのは受信側だけ。送信側での削除防止の通知を拒否されたら中止。
            let sources = self.ready()?;
            drop_data::own_move(data).ok()?;
            Some(sources)
        } else {
            None
        };
        Some(Submission {
            files: self.files,
            sources,
            can_copy: allowed.contains(DROPEFFECT_COPY),
            accepted: false,
        })
    }
}

// Submit の同期配信中にだけ存在する。複数のドロップ先からの二重受付を防ぐ。
struct Submission {
    files: Files,
    sources: Option<Sources>,
    can_copy: bool,
    accepted: bool,
}
impl gpui::Global for Submission {}

// 通常版と同様、別ドライブの元ファイルは削除しない。GPUI 版の確認画面は
// 一括で一種類の操作を確認するため、混在時は全件をコピーとして提示する。
fn move_intent(paths: &[PathBuf], folder: &Path, tab: bool, can_copy: bool) -> Option<Intent> {
    if paths
        .iter()
        .all(|path| super::roots::same_root(path, folder))
    {
        Some(Intent::Move)
    } else {
        (!tab && can_copy).then_some(Intent::Copy)
    }
}

impl Submission {
    fn claim(&mut self, paths: &[PathBuf], folder: &Path, tab: bool) -> Option<Option<Sources>> {
        if self.accepted || !self.files.paths().eq(paths.iter().map(PathBuf::as_path)) {
            return None;
        }
        if self.sources.is_some() && move_intent(paths, folder, tab, self.can_copy)? == Intent::Copy
        {
            self.sources = None;
        }
        self.accepted = true;
        Some(self.sources.take())
    }
}

// 標準の受信処理だけが動く場合は従来どおりコピーに限定。
pub(super) fn claim(
    cx: &mut App,
    paths: &[PathBuf],
    folder: &Path,
    tab: bool,
) -> Option<Option<Sources>> {
    if cx.try_global::<Submission>().is_some() {
        cx.global_mut::<Submission>().claim(paths, folder, tab)
    } else {
        Some(None)
    }
}

enum Input {
    Enter(Files),
    Over,
    Leave,
    Submit(Submission),
}

#[implement(IDropTarget)]
struct Receiver {
    hwnd: HWND,
    offer: RefCell<Option<Offer>>,
    dispatch: Box<dyn Fn(Input, POINTL) -> bool>,
    probe: Box<dyn Fn(Files, Weak<Probe>)>,
    helper: OnceCell<Option<IDropTargetHelper>>,
}

impl Receiver_Impl {
    fn helper(&self) -> Option<&IDropTargetHelper> {
        self.helper
            .get_or_init(|| unsafe {
                CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok()
            })
            .as_ref()
    }

    fn over(&self, allowed: DROPEFFECT, keys: MODIFIERKEYS_FLAGS) -> DROPEFFECT {
        let mut current = self.offer.borrow_mut();
        let Some(offer) = current.as_mut() else {
            return DROPEFFECT_NONE;
        };
        if action(allowed, keys, offer.preferred) == Some(Intent::Move) && offer.probe.is_none() {
            let probe = Arc::new(OnceLock::new());
            (self.probe)(offer.files.clone(), Arc::downgrade(&probe));
            offer.probe = Some(probe);
        }
        offer.effect(allowed, keys)
    }

    fn leave(&self) {
        (self.dispatch)(Input::Leave, POINTL::default());
    }
}

fn screen(p: &POINTL) -> POINT {
    POINT { x: p.x, y: p.y }
}

impl IDropTarget_Impl for Receiver_Impl {
    fn DragEnter(
        &self,
        object: Ref<'_, IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        // OLE が渡す効果フラグのポインターはこの呼び出し中だけ有効。
        let Some(out) = (unsafe { effect.as_mut() }) else {
            return Ok(());
        };
        let allowed = std::mem::replace(out, DROPEFFECT_NONE);
        if self.offer.take().is_some() {
            self.leave()
        }
        if SENDING.get() || keys.contains(MK_RBUTTON) {
            return Ok(());
        }
        let Some(data) = object.as_ref() else {
            return Ok(());
        };
        let Some(offer) = Offer::inspect(data) else {
            return Ok(());
        };
        if !(self.dispatch)(Input::Enter(offer.files.clone()), *pt) {
            return Ok(());
        }
        self.offer.replace(Some(offer));
        *out = self.over(allowed, keys);
        if let Some(helper) = self.helper() {
            let _ = unsafe { helper.DragEnter(self.hwnd, data, &screen(pt), *out) };
        }
        Ok(())
    }

    fn DragOver(
        &self,
        keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let Some(out) = (unsafe { effect.as_mut() }) else {
            return Ok(());
        };
        let allowed = std::mem::replace(out, DROPEFFECT_NONE);
        if self.offer.borrow().is_none() {
            return Ok(());
        }
        if (self.dispatch)(Input::Over, *pt) {
            *out = self.over(allowed, keys);
        }
        if let Some(helper) = self.helper() {
            let _ = unsafe { helper.DragOver(&screen(pt), *out) };
        }
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        if self.offer.take().is_some() {
            self.leave();
            if let Some(helper) = self.helper() {
                let _ = unsafe { helper.DragLeave() };
            }
        }
        Ok(())
    }

    fn Drop(
        &self,
        object: Ref<'_, IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let Some(out) = (unsafe { effect.as_mut() }) else {
            return Ok(());
        };
        let allowed = std::mem::replace(out, DROPEFFECT_NONE);
        let Some(offer) = self.offer.take() else {
            return Ok(());
        };
        // GetData / SetData は外部プロセスに制御を渡す。RefCell の借用を残さない。
        let submission = object
            .as_ref()
            .and_then(|data| offer.finish(data, allowed, keys));
        if self.offer.borrow().is_some() {
            return Ok(());
        }
        if let Some(request) = submission {
            let copy = request.sources.is_none();
            if !(self.dispatch)(Input::Submit(request), *pt) {
                // 座標変換やウィンドウへの配信が失敗しても次のドラッグを妨げない。
                self.leave();
            } else if copy {
                *out = DROPEFFECT_COPY;
            }
        } else {
            self.leave()
        }
        if let Some(helper) = self.helper() {
            if let Some(data) = object.as_ref() {
                let _ = unsafe { helper.Drop(data, &screen(pt), *out) };
            } else {
                let _ = unsafe { helper.DragLeave() };
            }
        }
        Ok(())
    }
}

pub(in crate::gui) fn install(window: &Window, cx: &App) -> Result<()> {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return Ok(());
    };
    let RawWindowHandle::Win32(raw) = handle.as_raw() else {
        return Ok(());
    };
    let hwnd = HWND(raw.hwnd.get() as *mut _);
    let app = cx.to_async();
    let target = window.window_handle();
    let executor = cx.background_executor().clone();
    let receiver: IDropTarget = Receiver {
        hwnd,
        offer: Default::default(),
        helper: Default::default(),
        probe: Box::new(move |files, weak| {
            executor.spawn(async move { capture(files, weak) }).detach();
        }),
        dispatch: Box::new(move |input, pt| {
            target
                .update(&mut app.clone(), |_, window, cx| {
                    let mut pos = screen(&pt);
                    if !matches!(input, Input::Leave)
                        && !unsafe { ScreenToClient(hwnd, &mut pos) }.as_bool()
                    {
                        return false;
                    }
                    let scale = window.scale_factor();
                    let position = point(px(pos.x as f32 / scale), px(pos.y as f32 / scale));
                    // GPUI 0.3 は FileDrop を MouseMove に変換する前に入力種別を決める。
                    // キー操作の直後もタブや行のホバー判定を有効にする。
                    if !matches!(input, Input::Leave) && window.last_input_was_keyboard() {
                        window.dispatch_event(
                            PlatformInput::MouseMove(gpui::MouseMoveEvent {
                                position,
                                pressed_button: None,
                                modifiers: window.modifiers(),
                            }),
                            cx,
                        );
                    }
                    let event = match input {
                        Input::Enter(files) if !cx.has_active_drag() => FileDropEvent::Entered {
                            position,
                            paths: ExternalPaths(files.paths().collect()),
                        },
                        Input::Enter(_) => return false,
                        Input::Over => FileDropEvent::Pending { position },
                        Input::Leave => FileDropEvent::Exited,
                        Input::Submit(receipt) => {
                            if !cx.has_active_drag() {
                                return false;
                            }
                            cx.set_global(receipt);
                            window.dispatch_event(
                                PlatformInput::FileDrop(FileDropEvent::Submit { position }),
                                cx,
                            );
                            return cx.remove_global::<Submission>().accepted;
                        }
                    };
                    window.dispatch_event(PlatformInput::FileDrop(event), cx);
                    true
                })
                .unwrap_or(false)
        }),
    }
    .into();
    // GPUI 0.3 は作成時に登録、WindowsWindow の破棄時に解除する。ウィンドウと同じ
    // STA で一度だけ置き換え、破棄時の RevokeDragDrop は GPUI に任せる。
    unsafe {
        RevokeDragDrop(hwnd)?;
        RegisterDragDrop(hwnd, &receiver)
    }
}
