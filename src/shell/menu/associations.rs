//! 「アプリを指定して開く」の候補。同名でも異なるハンドラーがあるため、
//! 列挙した STA に選択番号だけを返し、同じオブジェクトで実行する。
use super::*;
use std::{cell::OnceCell, collections::HashSet, ffi::OsStr, sync::mpsc};
use windows::{
    Win32::Graphics::Gdi::*,
    core::{HSTRING, IUnknown, PWSTR},
};

pub(super) const FIRST_APP: u32 = 0x8000;
// メニューのコマンド番号は下位16ビット。上限までは候補名を省略しない。
const LIMIT: usize = 0x10000 - FIRST_APP as usize;
const ICON_LIMIT: usize = 64;
pub type Source = (HMENU, OsString, &'static str);

#[derive(Clone)]
pub struct Selection {
    index: usize,
    invoke: mpsc::Sender<Invocation>,
}

struct Invocation {
    index: usize,
    path: PathBuf,
    reply: mpsc::Sender<Result<()>>,
}

fn name(s: PWSTR) -> OsString {
    if s.is_null() {
        return OsString::new();
    }
    unsafe {
        let text = OsString::from_wide(s.as_wide());
        CoTaskMemFree(Some(s.0.cast()));
        text
    }
}

fn handlers(extension: &OsStr) -> Result<Vec<(IAssocHandler, String, bool)>> {
    let mut suffix = OsString::from(".");
    suffix.push(extension);
    let mut identities = HashSet::new();
    let mut apps = Vec::new();
    unsafe {
        let list = SHAssocEnumHandlers(PCWSTR(wide(&suffix).as_ptr()), ASSOC_FILTER_NONE)?;
        while apps.len() < LIMIT {
            let mut next = [None];
            let mut fetched = 0;
            list.Next(&mut next, Some(&mut fetched))?;
            let [Some(app)] = next else {
                break;
            };
            if fetched == 0 {
                break;
            }
            let mut title = app.GetUIName().map(name).unwrap_or_default();
            if title.to_string_lossy().trim().is_empty() {
                let path = app.GetName().map(name).unwrap_or_default();
                title = Path::new(&path).file_name().unwrap_or_default().to_owned();
            }
            if !title.is_empty()
                && let Ok(identity) = app.cast::<IUnknown>()
                && identities.insert(identity.as_raw())
            {
                // S_FALSE も HRESULT として成功扱い。推奨されるのは S_OK のみ。
                let recommended = app.IsRecommended() == HRESULT(0);
                apps.push((app, title.to_string_lossy().replace('&', "&&"), recommended));
            }
        }
    }
    apps.sort_by_key(|(_, _, recommended)| !recommended);
    Ok(apps)
}

pub fn open(path: PathBuf, key: Selection) -> Result<()> {
    let (reply, result) = mpsc::channel();
    key.invoke
        .send(Invocation {
            index: key.index,
            path,
            reply,
        })
        .map_err(|_| E_INVALIDARG)?;
    result.recv().map_err(|_| E_INVALIDARG)?
}

fn invoke_app(app: &IAssocHandler, path: PathBuf) -> Result<()> {
    let items = Prepared::new(&[path])?.items()?;
    unsafe {
        let data: IDataObject = items.BindToHandler(None, &BHID_DataObject)?;
        app.Invoke(&data)
    }
}

struct Bitmap(HBITMAP);
// ワーカーのDCから外して描画完了後、所有権ごとUIへ移す。共有・再描画はしない。
unsafe impl Send for Bitmap {}
impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}
struct Icon(HICON);
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}
fn icon(app: &IAssocHandler) -> Option<Bitmap> {
    unsafe {
        let mut path = PWSTR::null();
        let mut index = 0;
        app.GetIconLocation(&mut path, &mut index).ok()?;
        let path = name(path);
        if path.is_empty() {
            return None;
        }
        let side = GetSystemMetrics(SM_CXSMICON).clamp(16, 64);
        let mut large = HICON::default();
        SHDefExtractIconW(
            PCWSTR(wide(&path).as_ptr()),
            index,
            0,
            Some(&mut large),
            None,
            side as u32,
        )
        .ok()
        .ok()?;
        if large.is_invalid() {
            return None;
        }
        let large = Icon(large);
        let header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let image =
            Bitmap(CreateDIBSection(None, &header, DIB_RGB_COLORS, &mut bits, None, 0).ok()?);
        if bits.is_null() {
            return None;
        }
        bits.cast::<u8>().write_bytes(0, (side * side * 4) as usize);
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let selected = SelectObject(dc, image.0.into());
        let drawn = !selected.is_invalid()
            && DrawIconEx(dc, 0, 0, large.0, side, side, 0, None, DI_NORMAL).is_ok();
        let _ = GdiFlush();
        let _ = DeleteDC(dc);
        drawn.then_some(image)
    }
}

struct Program {
    recommended: bool,
    title: String,
    image: Option<Bitmap>,
}
fn serve(
    extension: &OsStr,
    send: mpsc::Sender<Vec<Program>>,
    requests: mpsc::Receiver<Invocation>,
) -> Result<()> {
    let _com = ComApartment::initialize()?;
    let apps = handlers(extension)?;
    let candidates = apps
        .iter()
        .enumerate()
        .map(|(i, (app, title, recommended))| Program {
            recommended: *recommended,
            title: title.clone(),
            image: (i < ICON_LIMIT).then(|| icon(app)).flatten(),
        })
        .collect();
    // メニューを閉じると送信側が破棄され、選択しなかった場合も同じ STA で解放される。
    if send.send(candidates).is_ok()
        && let Ok(request) = requests.recv()
    {
        let result = apps
            .get(request.index)
            .ok_or_else(|| windows::core::Error::from(E_INVALIDARG))
            .and_then(|(app, ..)| invoke_app(app, request.path));
        let _ = request.reply.send(result);
    }
    Ok(())
}

pub(super) struct List {
    pub menu: HMENU,
    others: &'static str,
    invoke: mpsc::Sender<Invocation>,
    pending: mpsc::Receiver<Vec<Program>>,
    loaded: OnceCell<Vec<Program>>,
}
impl List {
    pub fn prepare((menu, extension, others): Source) -> Self {
        let (tx, pending) = mpsc::channel();
        let (invoke, requests) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("open-with".into())
            .spawn(move || {
                let _ = serve(&extension, tx, requests);
            });
        Self {
            menu,
            others,
            invoke,
            pending,
            loaded: OnceCell::new(),
        }
    }

    pub fn populate(&self) {
        // 読み込みが遅くても「別のアプリを選択」は常に使える。次に開いた際に再確認。
        if self.loaded.get().is_some() {
            return;
        }
        let Ok(programs) = self.pending.try_recv() else {
            return;
        };
        if self.loaded.set(programs).is_err() {
            return;
        }
        let Some(programs) = self.loaded.get() else {
            return;
        };
        let mut pos = 0;
        let mut nested = 0;
        let submenu = if programs.iter().any(|a| !a.recommended) {
            unsafe { CreatePopupMenu().ok() }
        } else {
            None
        };
        for (i, program) in programs.iter().enumerate() {
            let id = FIRST_APP + i as u32;
            let (menu, position) = if program.recommended {
                (self.menu, &mut pos)
            } else {
                let Some(other) = submenu else {
                    continue;
                };
                (other, &mut nested)
            };
            unsafe {
                if InsertMenuW(
                    menu,
                    *position,
                    MF_BYPOSITION | MF_STRING,
                    id as usize,
                    &HSTRING::from(&program.title),
                )
                .is_err()
                {
                    continue;
                }
                if let Some(image) = &program.image {
                    let info = MENUITEMINFOW {
                        cbSize: size_of::<MENUITEMINFOW>() as u32,
                        fMask: MIIM_BITMAP,
                        hbmpItem: image.0,
                        ..Default::default()
                    };
                    let _ = SetMenuItemInfoW(menu, *position, true, &info);
                }
            }
            *position += 1;
        }
        if let Some(other) = submenu {
            if nested > 0
                && unsafe {
                    InsertMenuW(
                        self.menu,
                        pos,
                        MF_BYPOSITION | MF_POPUP,
                        other.0 as usize,
                        &HSTRING::from(self.others),
                    )
                }
                .is_ok()
            {
                pos += 1;
            } else {
                drop(Menu(other));
            }
        }
        if pos > 0 {
            unsafe {
                let _ = InsertMenuW(self.menu, pos, MF_BYPOSITION | MF_SEPARATOR, 0, None);
            }
        }
    }
    pub fn key(&self, id: u32) -> Option<Selection> {
        let index = id.checked_sub(FIRST_APP)? as usize;
        self.loaded.get()?.get(index)?;
        // 挿入に失敗した候補や、別の拡張が流用しただけの番号は選択しない。
        if !has_command(self.menu, id) {
            return None;
        }
        Some(Selection {
            index,
            invoke: self.invoke.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_named_handlers_keep_their_own_ids_inside_other_programs() -> Result<()> {
        let menu = Menu(unsafe { CreatePopupMenu()? });
        unsafe { AppendMenuW(menu.0, MF_STRING, 1, w!("別のアプリを選択…"))? };
        let (tx, pending) = mpsc::channel();
        let (invoke, _requests) = mpsc::channel();
        let list = List {
            menu: menu.0,
            others: "その他のプログラム",
            invoke,
            pending,
            loaded: OnceCell::new(),
        };
        let _ = tx.send(
            (0..20)
                .map(|i| Program {
                    title: "同名のアプリ".into(),
                    recommended: i == 0,
                    image: None,
                })
                .collect(),
        );
        list.populate();
        list.populate();
        unsafe {
            assert_eq!(GetMenuItemCount(Some(menu.0)), 4);
            assert_eq!(GetMenuItemID(menu.0, 3), 1);
            let others = GetSubMenu(menu.0, 1);
            assert_eq!(GetMenuItemCount(Some(others)), 19);
            assert_eq!(list.key(GetMenuItemID(menu.0, 0)).unwrap().index, 0);
            assert_eq!(list.key(GetMenuItemID(others, 18)).unwrap().index, 19);
        }
        assert!(list.key(FIRST_APP - 1).is_none() && list.key(FIRST_APP + 20).is_none());
        Ok(())
    }

    #[test]
    fn delayed_candidates_dispatch_only_the_attached_same_named_handler() -> Result<()> {
        let menu = Menu(unsafe { CreatePopupMenu()? });
        unsafe { AppendMenuW(menu.0, MF_STRING, 1, w!("別のアプリを選択…"))? };
        let (tx, pending) = mpsc::channel();
        let (invoke, requests) = mpsc::channel();
        let list = List {
            menu: menu.0,
            others: "その他のプログラム",
            invoke,
            pending,
            loaded: OnceCell::new(),
        };
        list.populate();
        assert_eq!(unsafe { GetMenuItemID(menu.0, 0) }, 1);
        assert!(list.key(FIRST_APP).is_none());
        tx.send(
            [true, false, false]
                .into_iter()
                .map(|recommended| Program {
                    title: "同名".into(),
                    recommended,
                    image: None,
                })
                .collect(),
        )
        .unwrap();
        list.populate();
        let others = unsafe { GetSubMenu(menu.0, 1) };
        unsafe { DeleteMenu(others, 0, MF_BYPOSITION)? };
        assert!(list.key(FIRST_APP + 1).is_none());
        let picked = list.key(unsafe { GetMenuItemID(others, 0) }).unwrap();
        drop(list);
        // 実アプリは起動せず、STAへ渡す要求の番号と対象だけを調べる。
        let worker = std::thread::spawn(move || {
            let request = requests
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap();
            let _ = request.reply.send(Ok(()));
            (request.index, request.path)
        });
        let path = PathBuf::from(r"C:\隔離\資料📂.txt");
        open(path.clone(), picked)?;
        assert_eq!(worker.join().unwrap(), (2, path));
        Ok(())
    }

    #[test]
    fn enumerate_only_never_invokes_an_app() -> Result<()> {
        let _com = ComApartment::initialize()?;
        let programs = handlers(OsStr::new("txt"))?;
        assert!(programs.iter().all(|(_, title, _)| !title.is_empty()));
        assert!(programs.is_sorted_by_key(|(_, _, recommended)| !recommended));
        Ok(())
    }
}
