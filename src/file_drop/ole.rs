//! 外部からのファイルを受け取るOLEドロップ先。ウィンドウと同じSTAで登録・解除する。
use super::{DragPolicy, Effect, Items, Transfer, blocked};
use eframe::egui::{Context, Pos2, pos2};
use fast_explorer::shell::drop_data::{self, Files};
use std::{
    cell::{OnceCell, RefCell},
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, OnceLock},
};
use windows::{
    Win32::{
        Foundation::{HWND, POINT, POINTL},
        Graphics::Gdi::ScreenToClient,
        System::{
            Com::IDataObject,
            Ole::{
                DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_NONE,
                IDropTarget, IDropTarget_Impl, MK_ALT, OleInitialize, OleUninitialize,
                RegisterDragDrop, RevokeDragDrop,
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
    fn policy(self, tab: bool) -> Option<DragPolicy> {
        if self.keys.contains(MK_RBUTTON) {
            return None;
        }
        let mut ctrl = self.keys.contains(MK_CONTROL);
        let mut shift = self.keys.contains(MK_SHIFT);
        let alt = self.keys.0 & MK_ALT != 0;
        // Ctrl/Shift の指定がない場合は送信元の希望を尊重する。
        // 一覧で Alt を押しても、コピー・リンク希望を移動に読み替えない。
        if !(ctrl || shift) {
            match self.preferred {
                DROPEFFECT_COPY => ctrl = true,
                value if value == (DROPEFFECT_COPY | DROPEFFECT_LINK) => ctrl = true,
                DROPEFFECT_MOVE => shift = true,
                DROPEFFECT_NONE => {}
                _ => return None,
            }
        }
        let policy = DragPolicy::from_keys(ctrl, shift, alt, tab)?;
        let copy = self.allowed.contains(DROPEFFECT_COPY);
        let moving = self.allowed.contains(DROPEFFECT_MOVE);
        if policy == DragPolicy::Copy || !moving {
            return (copy && (ctrl || !shift)).then_some(DragPolicy::Copy);
        }
        // コピーを許可しない送信元からの別ドライブ転送を、実移動にはしない。
        Some(if copy {
            policy
        } else {
            DragPolicy::SameDriveOnly
        })
    }

    fn choose(self, path: &Path, target: &Path, tab: bool) -> Option<Effect> {
        if blocked(path, target) {
            return None;
        }
        self.policy(tab)?.effect(path, target)
    }
}

fn native(effect: Effect) -> DROPEFFECT {
    match effect {
        Effect::Copy => DROPEFFECT_COPY,
        Effect::Move => DROPEFFECT_MOVE,
    }
}

// 外部に移動完了を返すと、送信側でも元ファイルを消す場合がある。
// 先頭がコピーでも、後続を移動する可能性がある場合は必ず受信側が処理を引き受ける。
fn owns_move(effect: Effect, policy: DragPolicy, multiple: bool) -> bool {
    effect == Effect::Move || (multiple && policy != DragPolicy::Copy)
}

struct Landing {
    folder: PathBuf,
    tab: bool,
    check: Option<super::TabProbe>,
}

pub(crate) type Origins = Arc<HashMap<PathBuf, Option<crate::journal::TransferSource>>>;

// CF_HDROP はパスだけを渡す。送信側へ制御を返す前の実体を別スレッドで
// 記録し、単独の移動でも同じパスに作り直されたファイルを巻き込まない。
fn capture_origins(files: Files, ctx: Context) -> Arc<OnceLock<Origins>> {
    let result = Arc::new(OnceLock::new());
    let pending = Arc::downgrade(&result);
    crate::worker::Workers::probe_drop(move || {
        let mut parents = crate::journal::ParentCache::default();
        let mut origins = HashMap::new();
        for path in files.paths() {
            if pending.strong_count() == 0 || !path.is_absolute() || path.file_name().is_none() {
                return;
            }
            let source = crate::journal::TransferSource::capture(&path, &mut parents);
            origins.insert(path, source);
        }
        if let Some(result) = pending.upgrade() {
            let _ = result.set(Arc::new(origins));
            ctx.request_repaint();
        }
    });
    result
}

#[derive(Clone)]
struct Drag {
    files: Files,
    ctx: Context,
    origins: Rc<OnceCell<Arc<OnceLock<Origins>>>>,
    first: PathBuf,
    intent: Intent,
    point: POINTL,
    // 画面が強調表示した場所だけを受け付ける。古いフレームの別フォルダーに渡さない。
    landing: Rc<RefCell<Option<Landing>>>,
}

#[derive(Clone)]
pub struct Hover {
    pub pos: Pos2,
    pub released: bool,
    drag: Drag,
}

impl Hover {
    pub fn confirm(&self, folder: &Path, tab: bool) -> Option<Effect> {
        let effect = self.drag.intent.choose(&self.drag.first, folder, tab)?;
        let mut landing = self.drag.landing.borrow_mut();
        if self.released {
            let previous = landing.as_ref()?;
            if previous.folder != folder || previous.tab != tab {
                return None;
            }
        } else {
            // ウィンドウを横切っただけでは転送元を開かない。解放直前に
            // Ctrl が外れる場合を含め、移動可能な送信元だけを検査する。
            if self.drag.intent.allowed.contains(DROPEFFECT_MOVE) {
                self.drag.origins.get_or_init(|| {
                    capture_origins(self.drag.files.clone(), self.drag.ctx.clone())
                });
            }
            *landing = Some(Landing {
                check: None,
                folder: folder.into(),
                tab,
            });
        }
        Some(effect)
    }

    pub fn set_probe(&self, probe: super::TabProbe) {
        if let Some(target) = self.drag.landing.borrow_mut().as_mut() {
            target.check = Some(probe);
        }
    }

    pub fn transfer(&self, destination: PathBuf, tab: bool, effect: Effect) -> Option<Transfer> {
        let policy = self.drag.intent.policy(tab)?;
        let origins = if self.released && self.drag.needs_origins(effect, policy) {
            Some(self.drag.origins.get()?.get()?.clone())
        } else {
            None
        };
        Some(Transfer {
            tab_probe: None,
            items: Items::External {
                files: self.drag.files.clone(),
                policy,
                origins,
                tab,
            },
            destination,
            effect,
        })
    }
}

impl Drag {
    fn needs_origins(&self, action: Effect, policy: DragPolicy) -> bool {
        owns_move(action, policy, self.files.paths().nth(1).is_some())
    }

    fn ready(&self) -> bool {
        self.origins.get().is_some_and(|v| v.get().is_some())
    }
}

#[derive(Default)]
struct State {
    current: Option<Drag>,
    dropped: Option<Drag>,
    refusal: Option<(POINTL, String)>,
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
            if let Some(target) = drag.landing.borrow().as_ref()
                && !target.check.as_ref().is_some_and(super::TabProbe::rejected)
                && let Some(action) = drag.intent.choose(&drag.first, &target.folder, target.tab)
                && let Some(policy) = drag.intent.policy(target.tab)
                && (!drag.needs_origins(action, policy) || drag.ready())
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
            // 自身のごみ箱の Shell データは通常のファイル転送に使わない。
            if keys.contains(MK_RBUTTON) || fast_explorer::shell::recycle::drag_active() {
                return None;
            }
            let files = Files::read(data)?;
            let first = files.paths().next()?;
            let preferred = drop_data::preferred(data)?;
            Some(Drag {
                files,
                ctx: self.ctx.clone(),
                origins: Default::default(),
                first,
                intent: Intent {
                    allowed: DROPEFFECT_NONE,
                    preferred,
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
        let action = drag.landing.borrow().as_ref().and_then(|target| {
            // タブだけでなく、タグ結果の実フォルダーも検証の対象。
            // 拒否済みなのにコピー成功や移動の引き受けを送信元へ通知しない。
            let policy = drag.intent.policy(target.tab)?;
            if target.check.as_ref().map_or(target.tab, |probe| {
                probe.rejected() || !probe.matches_external(&drag.files, policy, target.tab)
            }) {
                return None;
            }
            let action = drag
                .intent
                .choose(&drag.first, &target.folder, target.tab)?;
            Some((action, policy, target.tab))
        });
        let Some((action, policy, tab)) = action else {
            return Ok(());
        };
        // 途中で内容が入れ替わったデータを処理しない。借用を解いてから外部COMを呼ぶ。
        let take_move = drag.needs_origins(action, policy);
        if (take_move && !drag.ready())
            || self.state.borrow().dropped.is_some()
            || Files::read(data).as_ref() != Some(&drag.files)
            || drop_data::preferred(data) != Some(drag.intent.preferred)
        {
            return Ok(());
        }
        if take_move {
            // 移動時は戻り値とPerformed DropEffectの両方をNONEにする。
            // 送信側が通知を拒んだら転送を開始しない。
            if let Err(error) = drop_data::own_move(data) {
                // 移動の予告後に外部アプリが通知を拒否する場合がある。
                // 自動でコピーに変更せず、解放したペインに理由を一度だけ伝える。
                let label = if allowed.contains(DROPEFFECT_COPY) {
                    "移動を中止しました。Ctrlでコピーできます。移動通知エラー {0}"
                } else {
                    "移動を中止しました。移動通知エラー {0}"
                };
                let notice = crate::language::fill(label, format_args!("0x{:08X}", error.code().0));
                let mut state = self.state.borrow_mut();
                if state.current.is_none() && state.dropped.is_none() {
                    state.refusal = Some((*point, notice));
                }
                return Ok(());
            }
        } else if !tab {
            *effect = DROPEFFECT_COPY;
        }
        // GetData / SetData は他プロセスに制御を渡す。再入時に先行の受付を上書きしない。
        let mut state = self.state.borrow_mut();
        if state.dropped.is_some() || state.current.is_some() {
            *effect = DROPEFFECT_NONE;
            return Ok(());
        }
        state.dropped = Some(drag);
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
        Some(Hover {
            pos: self.position(drag.point, scale)?,
            released,
            drag,
        })
    }

    fn position(&self, screen: POINTL, scale: f32) -> Option<Pos2> {
        let mut point = POINT {
            x: screen.x,
            y: screen.y,
        };
        unsafe { ScreenToClient(self.hwnd, &mut point) }.ok().ok()?;
        Some(pos2(point.x as f32, point.y as f32) / scale)
    }

    pub fn take_refusal(&self, scale: f32) -> Option<(Pos2, String)> {
        let (screen, message) = self.state.borrow_mut().refusal.take()?;
        Some((self.position(screen, scale)?, message))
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
fn wait_origins(drag: &Drag) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !drag.ready() {
        assert!(
            std::time::Instant::now() < until,
            "転送元の事前確認が完了しません"
        );
        std::thread::yield_now();
    }
}

#[cfg(test)]
pub fn test_drop(pos: Pos2, file: &PathBuf, folder: &Path, moving: bool) -> Hover {
    simulate_drop(pos, file, folder, moving, None).unwrap()
}

#[cfg(test)]
fn simulate_drop(
    pos: Pos2,
    file: &PathBuf,
    folder: &Path,
    moving: bool,
    rejected: Option<super::TabProbe>,
) -> Option<Hover> {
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
        assert!(over.confirm(folder, false).is_some());
        wait_origins(&over.drag);
        if let Some(probe) = rejected {
            assert!(probe.rejected());
            over.set_probe(probe);
            effect = allowed;
            receiver.DragOver(keys, point, &mut effect).unwrap();
            assert_eq!(effect, DROPEFFECT_NONE);
            effect = allowed;
            receiver.Drop(&data, keys, point, &mut effect).unwrap();
            assert_eq!(effect, DROPEFFECT_NONE);
            assert!(state.borrow().dropped.is_none());
            return None;
        }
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
    Some(Hover {
        pos,
        released: true,
        drag,
    })
}

#[cfg(test)]
#[test]
fn rejected_tag_destination_reports_no_effect_to_the_ole_sender() -> std::io::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("元.txt");
    std::fs::write(&file, b"original")?;
    let folder = dir.path().join("消失した宛先");
    let probe = super::TabProbe::start(
        &Transfer {
            destination: folder.clone(),
            items: Items::Paths(vec![file.clone()]),
            effect: Effect::Copy,
            tab_probe: None,
        },
        &Context::default(),
    );
    // 転送前の検査で失敗を確定させてから OLE の DragOver と Drop に渡す。
    assert!(
        probe
            .plan(
                vec![file.clone()],
                folder.clone(),
                false,
                super::Source::Drop(0),
                Default::default()
            )
            .is_err()
    );
    for moving in [false, true] {
        assert!(simulate_drop(Pos2::ZERO, &file, &folder, moving, Some(probe.clone())).is_none());
    }
    assert_eq!(std::fs::read(file)?, b"original");
    assert!(!folder.exists());
    Ok(())
}

#[cfg(test)]
mod sender_tests;

#[cfg(test)]
mod peer;

#[cfg(test)]
mod inbound;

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
        assert_eq!(i.choose(file, local, false), Some(Effect::Move));
        assert_eq!(i.choose(file, remote, false), Some(Effect::Copy));
        assert_eq!(i.choose(file, file.parent().unwrap(), false), None);
        assert_eq!(i.choose(file, file, false), None);
        i.preferred = DROPEFFECT_COPY;
        assert_eq!(i.choose(file, local, true), Some(Effect::Copy));
        i.keys = MK_SHIFT;
        assert_eq!(i.choose(file, remote, false), Some(Effect::Copy));
        assert_eq!(i.choose(file, remote, true), None);
        i.allowed = DROPEFFECT_COPY;
        assert_eq!(i.choose(file, local, false), None);
        i.keys = MK_CONTROL;
        i.allowed = DROPEFFECT_MOVE;
        assert_eq!(i.choose(file, remote, false), None);
    }

    #[test]
    fn move_only_sender_never_authorizes_a_cross_drive_copy_or_move() {
        let file = Path::new(r"C:\元\資料.txt");
        let local = Path::new(r"C:\別の親");
        let remote = Path::new(r"D:\転送先");
        for keys in [
            MODIFIERKEYS_FLAGS(0),
            MK_SHIFT,
            MK_CONTROL,
            MK_CONTROL | MK_SHIFT,
        ] {
            let intent = Intent {
                allowed: DROPEFFECT_MOVE,
                preferred: DROPEFFECT_NONE,
                keys,
            };
            for tab in [true, false] {
                assert_eq!(intent.choose(file, remote, tab), None);
                assert_eq!(
                    intent.choose(file, local, tab),
                    (!keys.contains(MK_CONTROL)).then_some(Effect::Move)
                );
            }
        }
        let mut intent = Intent {
            allowed: DROPEFFECT_COPY | DROPEFFECT_MOVE,
            preferred: DROPEFFECT_COPY | DROPEFFECT_LINK,
            keys: MODIFIERKEYS_FLAGS(0),
        };
        assert_eq!(intent.choose(file, local, false), Some(Effect::Copy));
        intent.preferred = DROPEFFECT_COPY | DROPEFFECT_MOVE;
        assert_eq!(intent.choose(file, local, false), None);
        intent.keys = MK_SHIFT;
        assert_eq!(intent.choose(file, remote, false), Some(Effect::Copy));
    }

    #[test]
    fn tab_rechecks_keys_and_shell_preference_at_release() {
        let file = Path::new(r"C:\元\資料");
        let local = Path::new(r"C:\先");
        let remote = Path::new(r"D:\先");
        let mut intent = Intent {
            allowed: DROPEFFECT_COPY | DROPEFFECT_MOVE,
            preferred: DROPEFFECT_MOVE,
            keys: MODIFIERKEYS_FLAGS(0),
        };
        assert_eq!(intent.choose(file, local, true), Some(Effect::Move));
        assert_eq!(intent.choose(file, remote, true), None);
        assert_eq!(intent.choose(file, remote, false), Some(Effect::Copy));
        intent.preferred = DROPEFFECT_LINK;
        assert_eq!(intent.choose(file, local, true), None);
        intent.keys = MK_CONTROL;
        assert_eq!(intent.choose(file, local, true), Some(Effect::Copy));
        intent.keys = MK_CONTROL | MK_SHIFT;
        assert_eq!(intent.choose(file, local, true), None);
        assert_eq!(intent.choose(file, local, false), Some(Effect::Copy));
        intent.keys = MODIFIERKEYS_FLAGS(MK_ALT);
        assert_eq!(intent.choose(file, local, true), None);
        assert_eq!(intent.choose(file, local, false), None);
        intent.preferred = DROPEFFECT_COPY;
        assert_eq!(intent.choose(file, local, false), Some(Effect::Copy));
        intent.keys = MK_RBUTTON;
        assert_eq!(intent.choose(file, local, true), None);
        intent.keys = MK_SHIFT;
        intent.allowed = DROPEFFECT_MOVE;
        assert_eq!(intent.choose(file, remote, false), None);
    }

    #[test]
    fn external_sender_never_owns_moves_even_when_the_first_item_is_a_copy() {
        assert!(owns_move(Effect::Move, DragPolicy::ByDrive, false));
        assert!(owns_move(Effect::Move, DragPolicy::SameDriveOnly, true));
        assert!(owns_move(Effect::Copy, DragPolicy::ByDrive, true));
        assert!(!owns_move(Effect::Copy, DragPolicy::ByDrive, false));
        assert!(!owns_move(Effect::Copy, DragPolicy::Copy, true));
    }
}
