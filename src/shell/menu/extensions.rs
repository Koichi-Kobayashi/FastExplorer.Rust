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

    fn prepared(&self, wait: Duration) -> std::result::Result<Prepared, PCWSTR> {
        let failed = w!("拡張機能を読み込めませんでした");
        let rx = self.ready.take().ok_or(failed)?;
        match rx.recv_timeout(wait) {
            Ok(Ok(items)) => Ok(items),
            Err(RecvTimeoutError::Timeout) => {
                self.ready.set(Some(rx));
                Err(w!("準備中です。もう一度開いてください"))
            }
            _ => Err(failed),
        }
    }

    fn populate(&self) -> std::result::Result<(), PCWSTR> {
        let failed = w!("拡張機能を読み込めませんでした");
        let prepared = self.prepared(Duration::from_millis(100))?;
        unsafe {
            DeleteMenu(self.child, 0, MF_BYPOSITION).map_err(|_| failed)?;
            let commands =
                Commands::load(&prepared, self.parent, self.child, FIRST).map_err(|_| failed)?;
            self.context.set(commands).map_err(|_| failed)?;
            let commands = self.context.get().ok_or(failed)?;
            if !filter(self.child, commands).map_err(|_| failed)? {
                return Err(w!("利用できる拡張機能はありません"));
            }
        }
        Ok(())
    }
}

// 通常版のサブメニューと GPUI が直接開くポップアップで同じ除外条件を使う。
pub(super) fn filter(menu: HMENU, commands: &Commands) -> Result<bool> {
    retain(menu, &commands.ids, |offset| {
        verb(&commands.context, offset).is_some_and(|v| built_in(&v))
    })
}

fn retain(
    menu: HMENU,
    ids: &std::ops::Range<u32>,
    duplicate: impl Fn(u32) -> bool,
) -> Result<bool> {
    // 位置の大きい順に取り除くと、残りの項目の位置は変わらない。
    unsafe {
        for pos in (0..GetMenuItemCount(Some(menu))).rev() {
            if !keep_extension(menu, pos as u32, ids, &duplicate) {
                DeleteMenu(menu, pos as u32, MF_BYPOSITION)?;
            }
        }
        Ok(GetMenuItemCount(Some(menu)) > 0)
    }
}

fn keep_extension(
    menu: HMENU,
    pos: u32,
    ids: &std::ops::Range<u32>,
    duplicate: impl FnOnce(u32) -> bool,
) -> bool {
    let mut info = MENUITEMINFOW {
        cbSize: size_of::<MENUITEMINFOW>() as u32,
        fMask: MIIM_ID | MIIM_FTYPE | MIIM_SUBMENU | MIIM_BITMAP,
        ..Default::default()
    };
    if unsafe { GetMenuItemInfoW(menu, pos, true, &mut info) }.is_err()
        || info.fType.contains(MFT_SEPARATOR)
    {
        return false;
    }
    // 子メニューは開いた時点で初めて項目を用意する場合がある。独自描画や
    // ビットマップだけの項目も GetMenuStringW が空になるため、文字数だけで消さない。
    // 「プログラムから開く」などは見出しにも動詞が付く。同じ操作を二重に
    // 出さない一方、番号を持たない遅延サブメニューにも照会をかけてはいけない。
    if ids.contains(&info.wID) {
        if duplicate(info.wID - ids.start) {
            return false;
        }
    } else if info.hSubMenu.is_invalid() {
        return false;
    }
    info.fType.contains(MFT_OWNERDRAW)
        || info.fType.contains(MFT_BITMAP)
        || !info.hbmpItem.is_invalid()
        || unsafe { GetMenuStringW(menu, pos, Some(&mut [0u16; 2]), MF_BYPOSITION) } > 0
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
        && apps.menus.contains(&HMENU(w.0 as _))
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
        // 遅延作成された子項目の番号が本体や関連付け候補と衝突した場合も、
        // 本体の「削除」などを誤って呼び出さない。
        n if !(FIRST..=LAST).contains(&n) && has_command(session.child, n) => Ok(Choice::Cancelled),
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
    #[ignore = "端末のShell拡張を列挙する。メニューの表示・コマンドの実行は行わない"]
    fn windows_item_selection_and_background_populate_after_timeout() -> Result<()> {
        let _com = ComApartment::initialize()?;
        let temp = tempfile::tempdir().unwrap();
        let a = temp.path().join("選択 📂.txt");
        let dir = temp.path().join("背景 📂");
        let b = temp.path().join("選択 2.txt");
        fs::create_dir(&dir).unwrap();
        for path in [&a, &b] {
            fs::write(path, b"test").unwrap();
        }
        for (kind, prepared) in [
            ("ファイル", Prepared::new(std::slice::from_ref(&a))?),
            ("同じ親の複数選択", Prepared::new(&[a.clone(), b.clone()])?),
            ("余白", Prepared::background(dir.clone())?),
        ] {
            let menu = Menu(unsafe { CreatePopupMenu()? });
            unsafe { AppendMenuW(menu.0, MF_GRAYED, 0, w!("読み込み中"))? };
            let (sender, ready) = mpsc::channel();
            let session = Session {
                apps: None,
                child: menu.0,
                parent: HWND::default(),
                prepare: Cell::new(None),
                ready: Cell::new(Some(ready)),
                context: OnceCell::new(),
                loading: Cell::new(false),
            };
            // 初回の待機を確実にタイムアウトさせる。次の表示でだけ本物の
            // QueryContextMenu を呼び、再度開いても既存のコマンドを使用する。
            session.open();
            assert!(session.context.get().is_none());
            assert_eq!(unsafe { GetMenuItemCount(Some(menu.0)) }, 1);
            assert!(!has_command(menu.0, 0));
            sender.send(Ok(prepared)).unwrap();
            session.open();
            let commands = session.context.get().expect(kind);
            let count = unsafe { GetMenuItemCount(Some(menu.0)) };
            assert!(count > 0);
            session.open();
            assert_eq!(unsafe { GetMenuItemCount(Some(menu.0)) }, count);
            let mut submenus = 0;
            for pos in 0..count {
                let mut info = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_ID | MIIM_STATE | MIIM_SUBMENU,
                    ..Default::default()
                };
                unsafe { GetMenuItemInfoW(menu.0, pos as u32, true, &mut info)? };
                if !info.hSubMenu.is_invalid() {
                    submenus += 1;
                } else if info.fState.0 & MFS_DISABLED.0 == 0 {
                    assert!(commands.ids.contains(&info.wID));
                }
                if commands.ids.contains(&info.wID)
                    && let Some(name) = verb(&commands.context, info.wID - FIRST)
                {
                    assert!(!built_in(&name), "{kind}: {name}");
                }
            }
            eprintln!("{kind} 項目 {count}、サブメニュー {submenus}");
            drop(menu);
        }
        assert_eq!(fs::read(&a).unwrap(), b"test");
        assert_eq!(fs::read(&b).unwrap(), b"test");
        Ok(())
    }

    #[test]
    fn slow_prepare_can_be_collected_once_after_the_submenu_reopens() {
        let (sender, ready) = mpsc::channel();
        let session = Session {
            apps: None,
            child: HMENU::default(),
            parent: HWND::default(),
            prepare: Cell::new(None),
            ready: Cell::new(Some(ready)),
            context: OnceCell::new(),
            loading: Cell::new(false),
        };
        assert!(session.prepared(Duration::ZERO).is_err());
        let path = PathBuf::from(r"C:\隔離\余白");
        sender
            .send(Ok(Prepared(vec![], Some(path.clone()))))
            .unwrap();
        let prepared = session.prepared(Duration::ZERO).unwrap();
        assert_eq!(prepared.1.as_ref(), Some(&path));
        assert!(session.prepared(Duration::ZERO).is_err());
    }

    #[test]
    fn standalone_popup_keeps_only_provider_entries_and_preserves_ids() -> Result<()> {
        let popup = Menu(unsafe { CreatePopupMenu()? });
        unsafe {
            AppendMenuW(popup.0, MF_STRING, FIRST as usize, w!("既定の操作"))?;
            AppendMenuW(popup.0, MF_SEPARATOR, 0, None)?;
            AppendMenuW(
                popup.0,
                MF_STRING,
                (FIRST + 1) as usize,
                w!("検証専用の拡張"),
            )?;
            AppendMenuW(popup.0, MF_STRING, 1, w!("範囲外"))?;
        }
        let ids = FIRST..FIRST + 2;
        assert!(retain(popup.0, &ids, |offset| offset == 0)?);
        assert_eq!(unsafe { GetMenuItemCount(Some(popup.0)) }, 1);
        assert!(has_command(popup.0, FIRST + 1));
        assert!(!retain(popup.0, &ids, |_| true)?);
        Ok(())
    }

    #[test]
    fn keeps_owner_draw_and_lazy_submenus_and_rejects_command_collisions() -> Result<()> {
        let menu = Menu(unsafe { CreatePopupMenu()? });
        let child = unsafe { CreatePopupMenu()? };
        unsafe {
            AppendMenuW(menu.0, MF_OWNERDRAW, FIRST as usize, None)?;
            AppendMenuW(menu.0, MF_POPUP, child.0 as usize, w!("遅延読み込み"))?;
            AppendMenuW(menu.0, MF_STRING, (FIRST + 1) as usize, w!("組み込み"))?;
            AppendMenuW(menu.0, MF_STRING, (FIRST + 2) as usize, w!("予約範囲外"))?;
            AppendMenuW(menu.0, MF_SEPARATOR, 0, None)?;
        }
        let ids = FIRST..FIRST + 2;
        for (i, keep) in [true, true, false, false, false].into_iter().enumerate() {
            assert_eq!(keep_extension(menu.0, i as u32, &ids, |id| id == 1), keep);
        }
        assert!(!has_command(menu.0, 1));
        unsafe {
            AppendMenuW(child, MF_STRING, 1, w!("本体と重複"))?;
            AppendMenuW(
                child,
                MF_STRING,
                associations::FIRST_APP as usize,
                w!("候補と重複"),
            )?;
        }
        assert!(has_command(menu.0, 1));
        assert!(has_command(menu.0, associations::FIRST_APP));
        // Shellの「プログラムから開く」は通常の操作と異なり、親見出しの
        // コマンド番号を GetMenuItemID では取得できない。MIIM_ID で照合する。
        let header = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_ID,
            wID: FIRST + 1,
            ..Default::default()
        };
        unsafe { SetMenuItemInfoW(menu.0, 1, true, &header)? };
        assert!(!keep_extension(menu.0, 1, &ids, |id| id == 1));
        assert!(keep_extension(menu.0, 1, &ids, |_| false));
        Ok(())
    }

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
