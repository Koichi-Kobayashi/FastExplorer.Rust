//! 選択ファイルを親フォルダーからの相対 PIDL でまとめて Shell に渡す。
use super::*;

impl Prepared {
    fn properties_context(&self, owner: HWND) -> Result<IContextMenu> {
        let &first = self.0.first().ok_or(E_INVALIDARG)?;
        // ILRemoveLastID は引数を書き換えるので、所有中の元の PIDL は使わない。
        // 複製も Prepared に持たせ、途中で失敗した場合を含めて解放する。
        let copy = unsafe { ILClone(first) };
        if copy.is_null() {
            return Err(windows::Win32::Foundation::E_OUTOFMEMORY.into());
        }
        let _owner = Prepared(vec![copy], None);
        if !unsafe { ILRemoveLastID(Some(copy)) }.as_bool() {
            return Err(E_INVALIDARG.into());
        }
        let mut children = Vec::with_capacity(self.0.len());
        for &id in &self.0 {
            // 異なる親にある同名ファイルを、最初の親の子として扱ってはいけない。
            if !unsafe { ILIsParent(copy, id, true) }.as_bool() {
                return Err(E_INVALIDARG.into());
            }
            let child = unsafe { ILFindLastID(id) };
            if child.is_null() {
                return Err(E_INVALIDARG.into());
            }
            children.push(child.cast_const());
        }
        // 子 PIDL は self が保持する絶対 PIDL 内を指すので、呼び出し中は有効。
        let mut last = std::ptr::null_mut();
        let folder: IShellFolder = unsafe { SHBindToParent(first, Some(&mut last))? };
        unsafe { folder.GetUIObjectOf(owner, &children, None) }
    }

    /// シートは InvokeCommand の後も開いている。メインウィンドウの
    /// OLE とメッセージループが有効なスレッドで呼び出す。
    pub fn show_properties(&self) -> Result<()> {
        let owner = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow() };
        if owner.is_invalid() || owner != unsafe { GetForegroundWindow() } {
            return Ok(());
        }
        let _com = ComApartment::initialize()?;
        let context = self.properties_context(owner)?;
        let menu = Menu(unsafe { CreatePopupMenu()? });
        unsafe { context.QueryContextMenu(menu.0, 0, 1, 0x7fff, CMF_OPTIMIZEFORINVOKE) }.ok()?;
        let command = CMINVOKECOMMANDINFOEX {
            cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
            hwnd: owner,
            fMask: SEE_MASK_UNICODE,
            lpVerb: windows::core::s!("properties"),
            lpVerbW: w!("properties"),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        // EX 構造体は先頭が基本構造体と共通。cbSize で Unicode 拡張を知らせる。
        unsafe { context.InvokeCommand(std::ptr::from_ref(&command).cast()) }
    }
}

#[cfg(test)]
#[test]
fn properties_bind_children_of_one_parent_and_reject_mixed_parents() -> Result<()> {
    let _com = ComApartment::initialize()?;
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::create_dir(dir.join("別の親")).unwrap();
    let paths = [
        dir.join("テスト長文.txt"),
        dir.join("資料𐐀.txt"),
        dir.join("別の親").join("資料𐐀.txt"),
    ];
    for path in &paths {
        fs::write(path, b"test").unwrap();
    }
    // 所有者なしでコンテキストの取得まで。実際の画面は開かない。
    for same in [&paths[..1], &paths[..2]] {
        let prepared = Prepared::new(same).expect("同じ親のPIDL");
        let _context = prepared
            .properties_context(HWND::default())
            .expect("同じ親の選択");
    }
    assert!(
        matches!(Prepared::new(&paths[1..]).expect("異なる親のPIDL").properties_context(HWND::default()), Err(e) if e.code() == E_INVALIDARG)
    );
    Ok(())
}
