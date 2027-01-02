//! 項目の右クリックから呼ぶWindows標準のダイアログと従来のメニュー。
//! パスの解決はワーカーで行い、メニュー表示時だけUIスレッドへ渡す。
use super::*;
pub mod associations;
pub mod extensions;
#[cfg(test)]
mod outbound_tests;
mod properties;
mod sharing;
use windows::{
    Win32::{
        Foundation::{E_INVALIDARG, ERROR_CANCELLED, LPARAM, LRESULT, POINT, WPARAM},
        System::Ole::{
            DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_MOVE, DROPEFFECT_NONE, OleInitialize,
            OleUninitialize,
        },
    },
    core::{HRESULT, Interface, PCSTR},
};

#[derive(Clone, Copy)]
pub enum Command {
    OpenWith,
    CopyPaths,
}

fn lines(paths: &[PathBuf]) -> OsString {
    // UTF-8に変換せず、ファイル名のコード単位を保ったままWindowsの改行でつなぐ。
    let mut text = OsString::new();
    for (index, path) in paths.iter().enumerate() {
        if index != 0 {
            text.push("\r\n");
        }
        text.push(path);
    }
    text
}

impl Command {
    pub fn run(self, paths: &[PathBuf]) -> Result<()> {
        let Some(first) = paths.first() else {
            return Err(E_INVALIDARG.into());
        };
        if matches!(self, Self::CopyPaths) {
            return clipboard_path(Path::new(&lines(paths)));
        }
        // Shellのドラッグ操作などで必要になるOLEも、このスレッドで初期化する。
        struct Ole;
        impl Drop for Ole {
            fn drop(&mut self) {
                unsafe { OleUninitialize() }
            }
        }
        unsafe { OleInitialize(None)? };
        let _ole = Ole;
        let result = match self {
            Self::OpenWith => {
                let path = wide(first.as_os_str());
                let info = OPENASINFO {
                    pcszFile: PCWSTR(path.as_ptr()),
                    oaifInFlags: OAIF_EXEC,
                    ..Default::default()
                };
                unsafe { SHOpenWithDialog(None, &info) }
            }
            Self::CopyPaths => unreachable!(),
        };
        match result {
            Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => Ok(()),
            other => other,
        }
    }
}

// PIDLはShell内で場所を指す識別子。途中で失敗した場合も取得済みの分を解放する。
pub struct Prepared(Vec<*const Common::ITEMIDLIST>, Option<PathBuf>);
// COMオブジェクトは渡さない。タスクアロケーターが確保した識別子は不変で、
// どのスレッドでも解放できる。ポインターは外部に公開せず、最後の所有者が解放する。
unsafe impl Send for Prepared {}
unsafe impl Sync for Prepared {}
impl Drop for Prepared {
    fn drop(&mut self) {
        for &id in &self.0 {
            unsafe { CoTaskMemFree(Some(id.cast())) }
        }
    }
}
impl Prepared {
    pub fn new(paths: &[PathBuf]) -> Result<Self> {
        Self::prepare(paths, || false)
    }

    pub fn prepare(paths: &[PathBuf], cancelled: impl Fn() -> bool) -> Result<Self> {
        if paths.is_empty() {
            return Err(E_INVALIDARG.into());
        }
        let _com = ComApartment::initialize()?;
        let mut ids = Self(Vec::with_capacity(paths.len()), None);
        for path in paths {
            if cancelled() {
                return Err(HRESULT::from_win32(ERROR_CANCELLED.0).into());
            }
            let name = shell_parsing_name(path);
            let mut id = std::ptr::null_mut();
            unsafe { SHParseDisplayName(PCWSTR(name.as_ptr()), None, &mut id, 0, None)? };
            ids.0.push(id);
        }
        Ok(ids)
    }

    // 余白の右クリックはフォルダーの中で使える操作を取得する。
    pub fn background(path: PathBuf) -> Result<Self> {
        let mut ids = Self::new(std::slice::from_ref(&path))?;
        ids.1 = Some(path);
        Ok(ids)
    }

    fn context(&self, parent: HWND) -> Result<IContextMenu> {
        let items = self.items()?;
        unsafe {
            if self.1.is_some() {
                let folder: IShellFolder =
                    items.GetItemAt(0)?.BindToHandler(None, &BHID_SFObject)?;
                folder.CreateViewObject(parent)
            } else {
                items.BindToHandler(None, &BHID_SFUIObject)
            }
        }
    }

    fn items(&self) -> Result<IShellItemArray> {
        unsafe { SHCreateShellItemArrayFromIDLists(&self.0) }
    }

    /// OLEを初期化したスレッドで、ファイル一覧を表すShellのデータを取得する。
    pub fn drag_data(&self) -> Result<IDataObject> {
        unsafe { self.items()?.BindToHandler(None, &BHID_DataObject) }
    }

    // パスの解決は既にワーカー側で完了している。Windowsに渡すデータと
    // マウスの追跡は、ドラッグを開始したウィンドウのスレッドで構築する。
    pub fn drag(&self) -> Result<bool> {
        self.drag_with(true)
    }

    /// タグ結果のように親が複数になり得る一覧では、移動をドロップ先に許可しない。
    pub fn drag_copy(&self) -> Result<()> {
        self.drag_with(false).map(drop)
    }

    fn drag_with(&self, allow_move: bool) -> Result<bool> {
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            GetActiveWindow, GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON,
        };
        // アプリのドロップ受付がこのUIスレッドでOLEを初期化している。
        unsafe {
            let owner = GetActiveWindow();
            if self.1.is_some() || owner.is_invalid() || owner != GetForegroundWindow() {
                return Ok(false);
            }
            self.drag_to(allow_move, |data, allowed| {
                let button = if GetSystemMetrics(SM_SWAPBUTTON) == 0 {
                    VK_LBUTTON
                } else {
                    VK_RBUTTON
                };
                if GetAsyncKeyState(i32::from(button.0)) >= 0
                    || GetAsyncKeyState(i32::from(VK_ESCAPE.0)) < 0
                {
                    return Ok(DROPEFFECT_NONE);
                }
                SHDoDragDrop(Some(owner), data, None, allowed)
            })
        }
    }

    fn drag_to(
        &self,
        allow_move: bool,
        transfer: impl FnOnce(&IDataObject, DROPEFFECT) -> Result<DROPEFFECT>,
    ) -> Result<bool> {
        let data = self.drag_data()?;
        let allowed = if allow_move {
            DROPEFFECT_COPY | DROPEFFECT_MOVE
        } else {
            DROPEFFECT_COPY
        };
        let effect = transfer(&data, allowed)?;
        // 戻り値は一覧を再読込する目安だけに使う。移動が通知されても、
        // 同じパスが既に別のファイルを指す可能性があるため、送信側で削除しない。
        Ok(allow_move && (effect.contains(DROPEFFECT_MOVE) || drop_data::logical_move(&data)))
    }

    pub fn show(&self, point: POINT) -> Result<bool> {
        self.popup(point, None::<fn(HWND, HMENU) -> Result<()>>)
    }

    /// アプリ側から直接開く拡張機能の一覧。描画用のガードはメニューを閉じた時点で破棄する。
    pub fn show_extensions<S>(
        &self,
        point: POINT,
        decorate: impl FnOnce(HWND, HMENU) -> Result<S>,
    ) -> Result<bool> {
        self.popup(point, Some(decorate))
    }

    fn popup<S>(
        &self,
        point: POINT,
        decorate: Option<impl FnOnce(HWND, HMENU) -> Result<S>>,
    ) -> Result<bool> {
        let _com = ComApartment::initialize()?;
        let owner = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow() };
        if owner.is_invalid() || owner != unsafe { GetForegroundWindow() } {
            return Ok(false);
        }
        popup(self, point, owner, decorate)
    }
}

// 拡張機能がサブメニューを開く時や、独自のアイコンを描く時に必要な通知を転送する。
struct Handler(Option<IContextMenu3>, Option<IContextMenu2>);

impl Handler {
    fn new(context: &IContextMenu) -> Self {
        Self(context.cast().ok(), context.cast().ok())
    }

    fn handle(&self, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let mut result = LRESULT::default();
        if let Some(menu) = &self.0 {
            unsafe { menu.HandleMenuMsg2(msg, w, l, Some(&mut result)) }.ok()?;
        } else {
            unsafe { self.1.as_ref()?.HandleMenuMsg(msg, w, l) }.ok()?;
        }
        Some(result)
    }
}

unsafe extern "system" fn forward(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    if matches!(
        msg,
        WM_INITMENUPOPUP | WM_MEASUREITEM | WM_DRAWITEM | WM_MENUCHAR
    ) {
        // このウィンドウを作ったスレッドだけが処理する。Commandsより先にウィンドウを破棄する。
        let commands = unsafe { &*(data as *const Commands) };
        let handler = commands
            .sharing
            .as_ref()
            .filter(|s| unsafe { s.owns_message(msg, w, l) })
            .map_or(&commands.handler, |s| &s.handler);
        if let Some(result) = handler.handle(msg, w, l) {
            return result;
        }
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

fn owner_window(point: POINT, parent: HWND) -> Result<ClipboardOwner> {
    // メイン画面と入力キューを共有する子ウィンドウに、Shell拡張の通知だけを渡す。
    Ok(ClipboardOwner(unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("STATIC"),
            None,
            WS_CHILD,
            point.x,
            point.y,
            0,
            0,
            Some(parent),
            None,
            None,
            None,
        )?
    }))
}
struct Menu(HMENU);
impl Drop for Menu {
    fn drop(&mut self) {
        let _ = unsafe { DestroyMenu(self.0) };
    }
}

fn invoke(context: &IContextMenu, offset: usize, parent: HWND) -> Result<()> {
    // lpVerbの下位16ビットにメニュー先頭からの相対番号を渡すのがWin32の規約。
    let info = CMINVOKECOMMANDINFO {
        cbSize: size_of::<CMINVOKECOMMANDINFO>() as u32,
        fMask: SEE_MASK_NOASYNC,
        hwnd: parent,
        lpVerb: PCSTR(offset as *const u8),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { context.InvokeCommand(&info) }
}

// ANSI しか読まない拡張にも、同じ場所を正確に表せるときだけ互換用のパスを渡す。
fn ansi_directory(directory: &[u16]) -> Option<Vec<u8>> {
    use windows::Win32::Globalization::{CP_ACP, MultiByteToWideChar, WideCharToMultiByte};
    unsafe {
        let len = WideCharToMultiByte(CP_ACP, 0, directory, None, None, None);
        if len <= 0 {
            return None;
        }
        let mut bytes = vec![0u8; len as usize];
        let mut check = vec![0u16; directory.len()];
        if WideCharToMultiByte(CP_ACP, 0, directory, Some(&mut bytes), None, None) != len
            || MultiByteToWideChar(CP_ACP, Default::default(), &bytes, Some(&mut check))
                != check.len() as i32
            || check != directory
        {
            return None;
        }
        Some(bytes)
    }
}

// QueryContextMenu の成功値の下位16ビットは、割り当てた最大の相対番号 + 1。
// 予約した上限までをすべて実行してよいわけではない。遅延生成される子項目にも適用する。
fn command_ids(result: HRESULT, first: u32, last: u32) -> Result<std::ops::Range<u32>> {
    result.ok()?;
    let count = result.0 as u32 & 0xffff;
    if first > last || count > last - first + 1 {
        return Err(E_INVALIDARG.into());
    }
    Ok(first..first + count)
}

// コマンド番号で照会すると、指定したメニューの子孫も検索される。
// 別の提供元が同じ番号を返した場合に、アプリ本体の操作と混同しないために使う。
fn has_command(menu: HMENU, id: u32) -> bool {
    let mut info = MENUITEMINFOW {
        cbSize: size_of::<MENUITEMINFOW>() as u32,
        fMask: MIIM_FTYPE | MIIM_SUBMENU | MIIM_STATE,
        ..Default::default()
    };
    unsafe { GetMenuItemInfoW(menu, id, false, &mut info) }.is_ok()
        && info.hSubMenu.is_invalid()
        && !info.fType.contains(MFT_SEPARATOR)
        // MF_GRAYED と MF_DISABLED は片方だけ立つ場合もある。どちらも選択不可。
        && info.fState.0 & MFS_DISABLED.0 == 0
}

struct Commands {
    context: IContextMenu,
    handler: Handler,
    ids: std::ops::Range<u32>,
    background: Option<PathBuf>,
    sharing: Option<sharing::Sharing>,
}

impl Commands {
    fn load(prepared: &Prepared, parent: HWND, menu: HMENU, first: u32) -> Result<Self> {
        let context = prepared.context(parent)?;
        let handler = Handler::new(&context);
        let background = prepared.1.clone();
        let (flags, last) = if background.is_some() {
            (CMF_NORMAL | CMF_EXPLORE, sharing::FIRST - 1)
        } else {
            (CMF_NORMAL, sharing::LAST)
        };
        let ids = command_ids(
            unsafe { context.QueryContextMenu(menu, 0, first, last, flags) },
            first,
            last,
        )?;
        let sharing = if background.is_some() {
            sharing::Sharing::supplement(prepared, menu, &context, &handler, &ids)
        } else {
            None
        };
        Ok(Self {
            context,
            handler,
            ids,
            background,
            sharing,
        })
    }

    fn execute(&self, selected: u32, parent: HWND, point: POINT) -> Result<()> {
        if self.background.is_some() && selected >= sharing::FIRST {
            return self
                .sharing
                .as_ref()
                .ok_or(E_INVALIDARG)?
                .execute(selected, parent);
        }
        if !self.ids.contains(&selected) {
            return Err(E_INVALIDARG.into());
        }
        let offset = (selected - self.ids.start) as usize;
        let Some(folder) = &self.background else {
            return invoke(&self.context, offset, parent);
        };
        // 「新規作成」などが表示名やプロセスの作業場所を保存先と取り違えないようにする。
        let directory = wide(folder.as_os_str());
        let ansi = ansi_directory(&directory);
        let info = background_command(&directory, ansi.as_deref(), offset, parent, point);
        // EX は先頭に基本構造体と同じフィールドを持つ。拡張部分は cbSize で判別される。
        unsafe { self.context.InvokeCommand(std::ptr::from_ref(&info).cast()) }
    }
}

fn background_command(
    directory: &[u16],
    ansi: Option<&[u8]>,
    offset: usize,
    parent: HWND,
    point: POINT,
) -> CMINVOKECOMMANDINFOEX {
    CMINVOKECOMMANDINFOEX {
        cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_UNICODE | CMIC_MASK_PTINVOKE,
        hwnd: parent,
        lpVerb: PCSTR(offset as *const u8),
        lpVerbW: PCWSTR(offset as *const u16),
        lpDirectory: ansi.map_or(PCSTR::null(), |a| PCSTR(a.as_ptr())),
        lpDirectoryW: PCWSTR(directory.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ptInvoke: point,
        ..Default::default()
    }
}

fn popup<S>(
    prepared: &Prepared,
    point: POINT,
    parent: HWND,
    decorate: Option<impl FnOnce(HWND, HMENU) -> Result<S>>,
) -> Result<bool> {
    let commands;
    let owner = owner_window(point, parent)?;
    let menu = Menu(unsafe { CreatePopupMenu()? });
    let extensions_only = decorate.is_some();
    commands = Commands::load(
        prepared,
        parent,
        menu.0,
        if extensions_only {
            extensions::FIRST
        } else {
            1
        },
    )?;
    if extensions_only && !extensions::filter(menu.0, &commands)? {
        unsafe {
            AppendMenuW(menu.0, MF_GRAYED, 0, w!("利用できる拡張機能はありません"))?
        };
    }
    unsafe {
        SetWindowSubclass(
            owner.0,
            Some(forward),
            1,
            std::ptr::from_ref(&commands) as usize,
        )
        .ok()?;
    }
    // Shell に遅延項目を追加させた後でテーマを適用するため、転送処理より後に登録する。
    let skin = decorate.map(|apply| apply(owner.0, menu.0)).transpose()?;
    if parent != unsafe { GetForegroundWindow() } {
        return Ok(false);
    }
    let chosen = unsafe {
        TrackPopupMenuEx(
            menu.0,
            (TPM_RIGHTBUTTON | TPM_RETURNCMD).0,
            point.x,
            point.y,
            owner.0,
            None,
        )
    };
    drop(skin);
    if chosen.0 > 0 {
        commands.execute(chosen.0 as u32, parent, point)?;
        return Ok(true);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grayed_and_disabled_commands_are_never_selectable() -> Result<()> {
        let menu = Menu(unsafe { CreatePopupMenu()? });
        for (id, flag) in [(1, MF_GRAYED), (2, MF_DISABLED), (3, MF_ENABLED)] {
            unsafe { AppendMenuW(menu.0, flag, id as usize, w!("項目"))? };
            assert_eq!(has_command(menu.0, id), id == 3);
        }
        Ok(())
    }

    #[test]
    fn provider_ids_are_relative_and_do_not_overlap_adjacent_menus() -> Result<()> {
        for (first, last) in [
            (1, sharing::FIRST - 1),
            (extensions::FIRST, sharing::LAST),
            (sharing::FIRST, sharing::LAST),
        ] {
            assert!(command_ids(HRESULT(0), first, last)?.is_empty());
            assert_eq!(command_ids(HRESULT(3), first, last)?, first..first + 3);
            let size = (last - first + 1) as i32;
            assert_eq!(command_ids(HRESULT(size), first, last)?, first..last + 1);
            assert!(command_ids(HRESULT(size + 1), first, last).is_err());
            assert!(command_ids(E_INVALIDARG, first, last).is_err());
        }
        Ok(())
    }

    #[test]
    fn background_command_passes_unicode_directory_offset_and_click_without_changing_process_cwd()
    -> Result<()> {
        let original = std::env::current_dir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("画像 📁");
        fs::create_dir(&folder).unwrap();
        let prepared = Prepared::background(folder.clone())?;
        assert_eq!(prepared.1.as_ref(), Some(&folder));
        let dir = wide(folder.as_os_str());
        let ansi = ansi_directory(&dir);
        let point = POINT { x: -20, y: 440 };
        let flags = SEE_MASK_UNICODE | CMIC_MASK_PTINVOKE;
        for offset in [0, 37] {
            let info = background_command(&dir, ansi.as_deref(), offset, HWND::default(), point);
            assert_eq!(info.fMask & flags, flags);
            assert_eq!(info.ptInvoke, point);
            assert_eq!(info.lpVerb.0 as usize, offset);
            assert_eq!(info.lpVerbW.0 as usize, offset);
            assert_eq!(
                unsafe { info.lpDirectoryW.as_wide() },
                &dir[..dir.len() - 1]
            );
        }
        assert_eq!(
            ansi_directory(&wide(Path::new("C:\\Data").as_os_str())).unwrap(),
            b"C:\\Data\0"
        );
        assert_eq!(std::env::current_dir().unwrap(), original);
        Ok(())
    }

    #[test]
    fn selected_paths_keep_order_and_unicode() {
        assert_eq!(
            lines(&[r"C:\あ\📁".into(), r"C:\あ\file 2.txt".into()]),
            "C:\\あ\\📁\r\nC:\\あ\\file 2.txt"
        );
    }
    #[test]
    fn cancelled_drag_does_not_resolve_another_path() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let result = Prepared::prepare(&[source], || true);
        assert_eq!(
            result.err().unwrap().code(),
            HRESULT::from_win32(ERROR_CANCELLED.0)
        );
    }

    #[test]
    fn windows_accepts_multiple_items_for_context_commands() -> Result<()> {
        let _com = ComApartment::initialize()?;
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let paths = [dir.join("Cargo.toml"), dir.join("README.md")];
        let prepared = std::thread::spawn(move || Prepared::new(&paths))
            .join()
            .unwrap()?;
        let items = prepared.items()?;
        unsafe {
            assert_eq!(items.GetCount()?, 2);
            let _: IContextMenu = items.BindToHandler(None, &BHID_SFUIObject)?;
            let _: IDataObject = items.BindToHandler(None, &BHID_DataObject)?;
        }
        Ok(())
    }
}
