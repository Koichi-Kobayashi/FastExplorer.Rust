//! 「アプリを指定して開く」の候補。COMオブジェクトをスレッド間で共有せず、
//! 選択された識別名をもう一度Windowsに問い合わせてから起動する。
use super::*;
use std::{cell::OnceCell, ffi::OsStr, sync::mpsc};
use windows::{
    Win32::Graphics::Gdi::*,
    core::{HSTRING, PWSTR},
};

pub(super) const FIRST_APP: u32 = 0x8000;
const LIMIT: usize = 16;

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

fn handlers(
    extension: &OsStr,
    mut visit: impl FnMut(OsString, &IAssocHandler) -> bool,
) -> Result<()> {
    let mut suffix = OsString::from(".");
    suffix.push(extension);
    unsafe {
        let list = SHAssocEnumHandlers(PCWSTR(wide(&suffix).as_ptr()), ASSOC_FILTER_RECOMMENDED)?;
        loop {
            let mut next = [None];
            let mut fetched = 0;
            list.Next(&mut next, Some(&mut fetched))?;
            let [Some(app)] = next else {
                break;
            };
            if fetched == 0 {
                break;
            }
            if let Ok(key) = app.GetName() {
                let key = name(key);
                if !key.is_empty() && !visit(key, &app) {
                    break;
                }
            }
        }
    }
    Ok(())
}

pub fn open(path: PathBuf, key: OsString) -> Result<()> {
    let _com = ComApartment::initialize()?;
    let extension = path.extension().ok_or(E_INVALIDARG)?;
    let mut chosen = None;
    handlers(extension, |candidate, app| {
        if key != candidate {
            return true;
        }
        chosen = Some(app.clone());
        false
    })?;
    let app = chosen.ok_or(E_INVALIDARG)?;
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
    key: OsString,
    title: String,
    image: Option<Bitmap>,
}
fn candidates(extension: &OsStr) -> Result<Vec<Program>> {
    let _com = ComApartment::initialize()?;
    let mut apps = Vec::<Program>::new();
    handlers(extension, |key, app| {
        if let Ok(title) = unsafe { app.GetUIName() } {
            let title = name(title).to_string_lossy().replace('&', "&&");
            if !title.is_empty() && !apps.iter().any(|a| a.key == key) {
                apps.push(Program {
                    key,
                    title,
                    image: icon(app),
                });
            }
        }
        apps.len() < LIMIT
    })?;
    Ok(apps)
}

pub(super) struct List {
    pub menu: HMENU,
    pending: mpsc::Receiver<Vec<Program>>,
    loaded: OnceCell<Vec<Program>>,
}
impl List {
    pub fn prepare((menu, extension): (HMENU, OsString)) -> Self {
        let (tx, pending) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("open-with".into())
            .spawn(move || {
                let _ = tx.send(candidates(&extension).unwrap_or_default());
            });
        Self {
            menu,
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
        for (i, program) in programs.iter().enumerate() {
            let id = FIRST_APP + i as u32;
            unsafe {
                if InsertMenuW(
                    self.menu,
                    pos,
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
                    let _ = SetMenuItemInfoW(self.menu, pos, true, &info);
                }
            }
            pos += 1;
        }
        if pos > 0 {
            unsafe {
                let _ = InsertMenuW(self.menu, pos, MF_BYPOSITION | MF_SEPARATOR, 0, None);
            }
        }
    }
    pub fn key(&self, id: u32) -> Option<OsString> {
        Some(
            self.loaded
                .get()?
                .get(id.checked_sub(FIRST_APP)? as usize)?
                .key
                .clone(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enumerate_only_never_invokes_an_app() -> Result<()> {
        let programs = candidates(OsStr::new("txt"))?;
        assert!(programs.len() <= LIMIT);
        assert!(
            programs
                .iter()
                .all(|p| !p.title.is_empty() && !p.key.is_empty())
        );
        Ok(())
    }
}
