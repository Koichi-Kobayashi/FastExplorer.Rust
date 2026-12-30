//! Windowsの拡張メニューを、項目・余白メニューの一段下に組み込む。
use super::*;
use std::{
    cell::{Cell, OnceCell},
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    time::Duration,
};
use windows::core::PSTR;

// アプリの操作と拡張機能の操作で別の番号を使い、取り違えを防ぐ。
pub const FIRST: u32 = 0x4000;
const LAST: u32 = sharing::LAST;

pub enum Choice {
    BuiltIn(usize),
    Application(associations::Selection),
    Invoked,
    Cancelled,
}

type Prepare = Box<dyn FnOnce() -> Result<Prepared> + Send>;

struct Session {
    apps: Option<associations::List>,
    child: HMENU,
    parent: HWND,
    prepare: Cell<Option<Prepare>>,
    ready: Cell<Option<Receiver<Result<Prepared>>>>,
    context: OnceCell<Commands>,
    loading: Cell<bool>,
}

impl Session {
    fn start(&self) {
        let Some(prepare) = self.prepare.take() else {
            return;
        };
        // サブメニューが開くまでの待ち時間にパスを解決する。COMオブジェクトは渡さない。
        let (send, receive) = mpsc::channel();
        if std::thread::Builder::new()
            .name("shell-paths".into())
            .spawn(move || {
                let _ = send.send(prepare());
            })
            .is_ok()
        {
            self.ready.set(Some(receive));
        }
    }

    fn open(&self) {
        if self.context.get().is_some() || self.loading.replace(true) {
            return;
        }
        self.start();
        let result = self.populate();
        if let Err(label) = result {
            unsafe {
                while GetMenuItemCount(Some(self.child)) > 0 {
                    if DeleteMenu(self.child, 0, MF_BYPOSITION).is_err() {
                        break;
                    }
                }
                let _ = AppendMenuW(self.child, MF_GRAYED, 0, label);
            }
        }
        self.loading.set(false);
    }

    fn populate(&self) -> std::result::Result<(), PCWSTR> {
        let failed = w!("拡張機能を読み込めませんでした");
        let rx = self.ready.take().ok_or(failed)?;
        let prepared = match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Ok(items)) => items,
            Err(RecvTimeoutError::Timeout) => {
                self.ready.set(Some(rx));
                return Err(w!("準備中です。もう一度開いてください"));
            }
            _ => return Err(failed),
        };
        unsafe {
            DeleteMenu(self.child, 0, MF_BYPOSITION).map_err(|_| failed)?;
            let commands =
                Commands::load(&prepared, self.parent, self.child, FIRST).map_err(|_| failed)?;
            self.context.set(commands).map_err(|_| failed)?;
            let context = &self.context.get().ok_or(failed)?.context;
            // 位置の大きい順に取り除くと、残りの項目の位置は変わらない。
            for pos in (0..GetMenuItemCount(Some(self.child))).rev() {
                let id = GetMenuItemID(self.child, pos);
                let mut label = [0u16; 2];
                if GetMenuStringW(self.child, pos as u32, Some(&mut label), MF_BYPOSITION) == 0
                    || ((FIRST..=LAST).contains(&id)
                        && verb(context, id - FIRST).is_some_and(|v| built_in(&v)))
                {
                    let _ = DeleteMenu(self.child, pos as u32, MF_BYPOSITION);
                }
            }
            if GetMenuItemCount(Some(self.child)) == 0 {
                return Err(w!("利用できる拡張機能はありません"));
            }
        }
        Ok(())
    }
}

pub(super) fn verb(menu: &IContextMenu, offset: u32) -> Option<String> {
    let mut buf = [0u16; 256];
    // GCS_VERBWの場合、出力はUTF-16。APIの引数の型はANSI版と共通。
    let ok = unsafe {
        menu.GetCommandString(
            offset as usize,
            GCS_VERBW,
            None,
            PSTR(buf.as_mut_ptr().cast()),
            buf.len() as u32,
        )
    };
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    ok.ok().map(|_| String::from_utf16_lossy(&buf[..end]))
}

fn built_in(verb: &str) -> bool {
    [
        "open",
        "openas",
        "cut",
        "copy",
        "paste",
        "delete",
        "rename",
        "properties",
        "new",
        "refresh",
        "view",
        "arrange",
        "groupby",
    ]
    .iter()
    .any(|name| verb.eq_ignore_ascii_case(name))
}

unsafe extern "system" fn notify(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    // owner_windowが破棄されるまではtrackのスタック上にSessionが生存する。
    let session = unsafe { &*(data as *const Session) };
    if msg == WM_INITMENUPOPUP
        && let Some(apps) = &session.apps
        && w.0 == apps.menu.0 as usize
    {
        apps.populate();
        return LRESULT(0);
    }
    if msg == WM_MENUSELECT
        && ((w.0 >> 16) as u32 & MF_POPUP.0) != 0
        && l.0 != 0
        && unsafe { GetSubMenu(HMENU(l.0 as _), (w.0 & 0xffff) as i32) } == session.child
    {
        session.start();
    }
    if msg == WM_INITMENUPOPUP && w.0 == session.child.0 as usize {
        session.open();
        return LRESULT(0);
    }
    if let Some(commands) = session.context.get() {
        return unsafe { forward(hwnd, msg, w, l, id, std::ptr::from_ref(commands) as usize) };
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

/// # Safety
/// 呼び出し側は有効なrootの所有権を渡し、childとappsのメニューはその子でなければならない。
/// 成功・失敗ともにメニューはこの関数で破棄する。
pub unsafe fn track<S>(
    root: HMENU,
    child: HMENU,
    apps: Option<associations::Source>,
    point: POINT,
    preload: bool,
    prepare: impl FnOnce() -> Result<Prepared> + Send + 'static,
    decorate: impl FnOnce(HWND) -> S,
) -> Result<Choice> {
    let parent = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow() };
    let com = ComApartment::initialize();
    let session = Session {
        apps: apps.map(associations::List::prepare),
        parent,
        child,
        prepare: Cell::new(Some(Box::new(prepare))),
        ready: Cell::new(None),
        context: OnceCell::new(),
        loading: Cell::new(false),
    };
    let menu = Menu(root);
    if parent.is_invalid() {
        return Ok(Choice::Cancelled);
    }
    // COM初期化に失敗した場合もアプリの操作は選べる。
    if com.is_err() {
        session.prepare.set(None);
    } else if preload {
        // 余白はフォルダー 1 件だけなので、メニューが開いている間に PIDL を用意する。
        // 複数選択の全パスを毎回解決しないように、項目メニューは従来どおり選択時に始める。
        session.start();
    }
    let owner = owner_window(point, parent)?;
    unsafe {
        SetWindowSubclass(
            owner.0,
            Some(notify),
            1,
            std::ptr::from_ref(&session) as usize,
        )
        .ok()?;
    }
    // 後から登録した描画処理が、関連付け候補の追加後にも配色を適用する。
    let skin = decorate(owner.0);
    let selected = unsafe {
        TrackPopupMenuEx(
            menu.0,
            (TPM_RIGHTBUTTON | TPM_RETURNCMD).0,
            point.x,
            point.y,
            owner.0,
            None,
        )
        .0 as u32
    };
    drop(skin);
    match selected {
        0 => Ok(Choice::Cancelled),
        n if n < FIRST => Ok(Choice::BuiltIn(n as usize - 1)),
        n if let Some(key) = session.apps.as_ref().and_then(|a| a.key(n)) => {
            Ok(Choice::Application(key))
        }
        FIRST..=LAST if let Some(commands) = session.context.get() => {
            commands.execute(selected, parent, point)?;
            Ok(Choice::Invoked)
        }
        _ => Ok(Choice::Cancelled),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_preparation_runs_once_without_waiting_for_shell() {
        let (started, ready) = mpsc::channel();
        let (continue_tx, continue_rx) = mpsc::channel();
        let session = Session {
            apps: None,
            child: HMENU::default(),
            parent: HWND::default(),
            prepare: Cell::new(Some(Box::new(move || {
                let _ = started.send(());
                let _ = continue_rx.recv_timeout(Duration::from_secs(5));
                Err(E_INVALIDARG.into())
            }))),
            ready: Cell::new(None),
            context: OnceCell::new(),
            loading: Cell::new(false),
        };
        session.start();
        ready.recv_timeout(Duration::from_secs(5)).unwrap();
        session.start();
        continue_tx.send(()).unwrap();
        assert!(matches!(
            session
                .ready
                .take()
                .unwrap()
                .recv_timeout(Duration::from_secs(5)),
            Ok(Err(_))
        ));
    }
    #[test]
    fn filters_standard_verbs_without_matching_extensions() {
        assert!(built_in("Open"));
        assert!(built_in("groupby"));
        assert!(!built_in("OpenInTerminal"));
        assert!(!built_in("TortoiseGit"));
    }
}
