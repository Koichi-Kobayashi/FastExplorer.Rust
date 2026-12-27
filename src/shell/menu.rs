//! 項目の右クリックから呼ぶWindows標準のダイアログと従来のメニュー。
//! パスの解決はワーカーで行い、メニュー表示時だけUIスレッドへ渡す。
use super::*;
pub mod associations;
pub mod extensions;
use windows::{
    Win32::{
        Foundation::{E_INVALIDARG, ERROR_CANCELLED, LPARAM, LRESULT, POINT, WPARAM},
        System::Ole::{OleInitialize, OleUninitialize},
    },
    core::{HRESULT, Interface, PCSTR},
};

#[derive(Clone, Copy)]
pub enum Command {
    OpenWith,
    CopyPaths,
    Properties,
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
    pub fn may_modify(self) -> bool {
        matches!(self, Self::Properties)
    }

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
            Self::Properties => unsafe {
                let items = Prepared::new(paths)?.items()?;
                let data: IDataObject = items.BindToHandler(None, &BHID_DataObject)?;
                SHMultiFileProperties(&data, 0)
            },
            Self::CopyPaths => unreachable!(),
        };
        match result {
            Err(e) if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) => Ok(()),
            other => other,
        }
    }
}

// PIDLはShell内で場所を指す識別子。途中で失敗した場合も取得済みの分を解放する。
pub struct Prepared(Vec<*const Common::ITEMIDLIST>, bool);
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
        let mut ids = Self(Vec::with_capacity(paths.len()), false);
        for path in paths {
            if cancelled() {
                return Err(HRESULT::from_win32(ERROR_CANCELLED.0).into());
            }
            let name = wide(path.as_os_str());
            let mut id = std::ptr::null_mut();
            unsafe { SHParseDisplayName(PCWSTR(name.as_ptr()), None, &mut id, 0, None)? };
            ids.0.push(id);
        }
        Ok(ids)
    }

    // 余白の右クリックはフォルダーの中で使える操作を取得する。
    pub fn background(path: PathBuf) -> Result<Self> {
        let mut ids = Self::new(&[path])?;
        ids.1 = true;
        Ok(ids)
    }

    fn context(&self, parent: HWND) -> Result<IContextMenu> {
        let items = self.items()?;
        unsafe {
            if self.1 {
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
        use windows::Win32::{
            System::Ole::{DROPEFFECT_COPY, DROPEFFECT_MOVE},
            UI::Input::KeyboardAndMouse::{
                GetActiveWindow, GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON,
            },
        };
        // アプリのドロップ受付がこのUIスレッドでOLEを初期化している。
        unsafe {
            let owner = GetActiveWindow();
            if self.1 || owner.is_invalid() || owner != GetForegroundWindow() {
                return Ok(false);
            }
            let data = self.drag_data()?;
            let button = if GetSystemMetrics(SM_SWAPBUTTON) == 0 {
                VK_LBUTTON
            } else {
                VK_RBUTTON
            };
            if GetAsyncKeyState(i32::from(button.0)) >= 0
                || GetAsyncKeyState(i32::from(VK_ESCAPE.0)) < 0
            {
                return Ok(false);
            }
            // 実際の転送はドロップ先に任せる。移動通知から独自に元ファイルを消さない。
            let effect = SHDoDragDrop(Some(owner), &data, None, DROPEFFECT_COPY | DROPEFFECT_MOVE)?;
            Ok(effect.contains(DROPEFFECT_MOVE))
        }
    }

    pub fn show(&self, point: POINT) -> Result<bool> {
        let _com = ComApartment::initialize()?;
        let owner = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow() };
        if owner.is_invalid() || owner != unsafe { GetForegroundWindow() } {
            return Ok(false);
        }
        classic(self.context(owner)?, point, owner)
    }
}

// 拡張機能がサブメニューを開く時や、独自のアイコンを描く時に必要な通知を転送する。
struct Handler(Option<IContextMenu3>, Option<IContextMenu2>);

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
        // このウィンドウを作ったスレッドだけが処理する。Handlerより先にウィンドウを破棄する。
        let handler = unsafe { &*(data as *const Handler) };
        let mut result = LRESULT::default();
        if let Some(menu) = &handler.0 {
            if unsafe { menu.HandleMenuMsg2(msg, w, l, Some(&mut result)) }.is_ok() {
                return result;
            }
        } else if let Some(menu) = &handler.1
            && unsafe { menu.HandleMenuMsg(msg, w, l) }.is_ok()
        {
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

fn classic(context: IContextMenu, point: POINT, parent: HWND) -> Result<bool> {
    let handler = Handler(context.cast().ok(), context.cast().ok());
    let owner = owner_window(point, parent)?;
    let menu = Menu(unsafe { CreatePopupMenu()? });
    unsafe {
        SetWindowSubclass(
            owner.0,
            Some(forward),
            1,
            std::ptr::from_ref(&handler) as usize,
        )
        .ok()?;
        context
            .QueryContextMenu(menu.0, 0, 1, 0x7fff, CMF_NORMAL)
            .ok()?;
        let chosen = TrackPopupMenuEx(
            menu.0,
            (TPM_RIGHTBUTTON | TPM_RETURNCMD).0,
            point.x,
            point.y,
            owner.0,
            None,
        );
        if chosen.0 > 0 {
            invoke(&context, chosen.0 as usize - 1, parent)?;
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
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
