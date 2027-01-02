//! 「アプリを指定して開く」の候補。同名でも異なるハンドラーがあるため、
//! 列挙した STA に選択番号だけを返し、同じオブジェクトで実行する。
use super::*;
use std::{
    cell::OnceCell,
    collections::{HashMap, HashSet},
    ffi::OsStr,
    sync::mpsc,
};
use windows::{
    Win32::Graphics::Gdi::*,
    core::{HSTRING, IUnknown, PWSTR},
};

pub(super) const FIRST_APP: u32 = 0x8000;
// メニューのコマンド番号は下位16ビット。上限までは候補名を省略しない。
const LIMIT: usize = 0x10000 - FIRST_APP as usize;
const ICON_LIMIT: usize = 64;
// 通常欄と「よく使う操作」はそれぞれ独立したメニューを所有する。
// 関連付けの列挙と実行先の管理は同じ STA で1回だけ行う。
pub type Source = (Vec<HMENU>, OsString, &'static str);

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

// 同じ階層で表示名が重複したときだけ追加の Shell 情報を問い合わせる。
// 実行ファイル名でも識別できなければ列挙順に番号を付ける。表示名だけを
// 変更し、実行先のハンドラーとコマンド番号はそのまま保持する。
fn distinguish(apps: &mut [Program], executable: impl Fn(usize) -> OsString) {
    let mut grouped = HashMap::<_, Vec<usize>>::new();
    for (i, app) in apps.iter().enumerate() {
        grouped
            .entry((app.recommended, app.title.to_lowercase()))
            .or_default()
            .push(i);
    }
    for group in grouped.into_values().filter(|group| group.len() > 1) {
        let mut by_file = HashMap::<_, Vec<usize>>::new();
        for i in group {
            let path = executable(i);
            let path = Path::new(&path);
            // パッケージの内部IDや個人のフォルダー名は表示しない。
            let file = path
                .file_name()
                .filter(|_| {
                    path.extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
                })
                .map(|n| n.to_string_lossy().replace('&', "&&"));
            by_file.entry(file).or_default().push(i);
        }
        let different = by_file.len() > 1;
        for (file, indices) in by_file {
            for (n, &i) in indices.iter().enumerate() {
                let title = &mut apps[i].title;
                if different && let Some(file) = &file {
                    title.push_str(&format!(" ({file})"));
                }
                if indices.len() > 1 {
                    title.push_str(&format!(" #{}", n + 1));
                }
            }
        }
    }
}

fn serve(
    extension: &OsStr,
    send: mpsc::Sender<Vec<Program>>,
    requests: mpsc::Receiver<Invocation>,
    icons: bool,
) -> Result<()> {
    let _com = ComApartment::initialize()?;
    let apps = handlers(extension)?;
    let mut candidates: Vec<_> = apps
        .iter()
        .enumerate()
        .map(|(i, (app, title, recommended))| Program {
            recommended: *recommended,
            title: title.clone(),
            image: (icons && i < ICON_LIMIT).then(|| icon(app)).flatten(),
        })
        .collect();
    distinguish(&mut candidates, |i| {
        unsafe { apps[i].0.GetName() }.map(name).unwrap_or_default()
    });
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

/// 独自メニューの表示データ。COM オブジェクトは列挙した STA から移動しない。
pub struct Choice {
    pub title: String,
    pub recommended: bool,
    pub selection: Selection,
}

/// バックグラウンドでのみ呼ぶ。関連付けの取得が遅いときも OS の選択画面を利用できる。
pub fn choices(extension: OsString) -> Vec<Choice> {
    let list = List::start((Vec::new(), extension, ""), false);
    list.pending
        .recv_timeout(std::time::Duration::from_secs(3))
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(index, app)| Choice {
            title: app.title.replace("&&", "&"),
            recommended: app.recommended,
            selection: Selection {
                index,
                invoke: list.invoke.clone(),
            },
        })
        .collect()
}

pub(super) struct List {
    pub menus: Vec<HMENU>,
    others: &'static str,
    invoke: mpsc::Sender<Invocation>,
    pending: mpsc::Receiver<Vec<Program>>,
    loaded: OnceCell<Vec<Program>>,
}
impl List {
    pub fn prepare(source: Source) -> Self {
        Self::start(source, true)
    }

    fn start((menus, extension, others): Source, icons: bool) -> Self {
        let (tx, pending) = mpsc::channel();
        let (invoke, requests) = mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("open-with".into())
            .spawn(move || {
                let _ = serve(&extension, tx, requests, icons);
            });
        Self {
            menus,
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
        for &menu in &self.menus {
            self.insert_into(menu, programs);
        }
    }

    fn insert_into(&self, parent: HMENU, programs: &[Program]) {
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
                (parent, &mut pos)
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
                        parent,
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
                let _ = InsertMenuW(parent, pos, MF_BYPOSITION | MF_SEPARATOR, 0, None);
            }
        }
    }
    pub fn key(&self, id: u32) -> Option<Selection> {
        let index = id.checked_sub(FIRST_APP)? as usize;
        self.loaded.get()?.get(index)?;
        // 挿入に失敗した候補や、別の拡張が流用しただけの番号は選択しない。
        if !self.menus.iter().any(|&menu| has_command(menu, id)) {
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
    fn distinguish_only_same_level_names_without_disclosing_paths() {
        let mut programs =
            ["Editor", "Editor", "Editor", "A", "A", "Reader", "Reader"].map(|title| Program {
                title: title.into(),
                recommended: true,
                image: None,
            });
        programs[2].recommended = false;
        distinguish(&mut programs, |i| match i {
            0 => r"C:\文書\r&w.exe".into(),
            1 => r"C:\フォルダー\editor.exe".into(),
            2 => panic!("別の階層の単独候補は照会しない"),
            3 | 4 => r"C:\製品\same.exe".into(),
            _ => "Package!Application".into(),
        });
        assert_eq!(
            programs.map(|p| p.title),
            [
                "Editor (r&&w.exe)",
                "Editor (editor.exe)",
                "Editor",
                "A #1",
                "A #2",
                "Reader #1",
                "Reader #2",
            ]
        );
    }

    #[test]
    #[ignore = "Windowsに登録されたアプリ候補を実際に列挙する。アプリは起動しない"]
    fn windows_candidates_keep_their_groups_and_release_the_sta_on_cancel() -> Result<()> {
        use std::time::{Duration, Instant};

        for extension in ["txt", "jpg"] {
            let menu = Menu(unsafe { CreatePopupMenu()? });
            unsafe { AppendMenuW(menu.0, MF_STRING, 1, w!("別のアプリを選択…"))? };
            let (tx, pending) = mpsc::channel();
            let (invoke, requests) = mpsc::channel();
            let worker =
                std::thread::spawn(move || serve(OsStr::new(extension), tx, requests, true));
            let list = List {
                menus: vec![menu.0],
                others: "その他のプログラム",
                invoke,
                pending,
                loaded: OnceCell::new(),
            };
            let start = Instant::now();
            while list.loaded.get().is_none() {
                list.populate();
                assert!(start.elapsed() < Duration::from_secs(20) && !worker.is_finished());
                std::thread::sleep(Duration::from_millis(10));
            }
            let apps = list.loaded.get().unwrap();
            let top = apps.iter().take_while(|a| a.recommended).count();
            let nested = apps.len() - top;
            eprintln!(".{extension} 推奨 {top}、その他 {nested}");
            assert!(!apps.is_empty());
            let mut labels = HashSet::new();
            assert!(
                apps.iter()
                    .all(|a| labels.insert((a.recommended, &a.title)))
            );
            // 再度開いても「別のアプリを選択」と各アプリは1回だけ。階層が
            // 違ってもコマンド番号は列挙した元のハンドラーと一致する。
            list.populate();
            let count = unsafe { GetMenuItemCount(Some(menu.0)) };
            assert_eq!(count, top as i32 + i32::from(nested != 0) + 2);
            assert_eq!(unsafe { GetMenuItemID(menu.0, count - 1) }, 1);
            for (i, program) in apps.iter().enumerate() {
                let id = unsafe {
                    if program.recommended {
                        GetMenuItemID(menu.0, i as i32)
                    } else {
                        let child = GetSubMenu(menu.0, top as i32);
                        assert_eq!(GetMenuItemCount(Some(child)), nested as i32);
                        GetMenuItemID(child, (i - top) as i32)
                    }
                };
                assert_eq!(list.key(id).unwrap().index, i);
            }
            // メニュー破棄後も候補を保持している間はワーカーが生きている。
            // 呼び出し要求を送らず最後の参照を解放すると、待機中のSTAが終了する。
            let selection = list.key(FIRST_APP).unwrap();
            drop(menu);
            drop(list);
            assert!(!worker.is_finished());
            drop(selection);
            worker.join().unwrap()?;
        }
        Ok(())
    }

    #[test]
    fn same_named_handlers_keep_their_own_ids_inside_other_programs() -> Result<()> {
        let menu = Menu(unsafe { CreatePopupMenu()? });
        let favorite = Menu(unsafe { CreatePopupMenu()? });
        unsafe { AppendMenuW(menu.0, MF_STRING, 1, w!("別のアプリを選択…"))? };
        unsafe { AppendMenuW(favorite.0, MF_STRING, 2, w!("別のアプリを選択…"))? };
        let (tx, pending) = mpsc::channel();
        let (invoke, _requests) = mpsc::channel();
        let list = List {
            menus: vec![menu.0, favorite.0],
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
            assert_eq!(GetMenuItemCount(Some(favorite.0)), 4);
            assert_eq!(GetMenuItemID(favorite.0, 3), 2);
            assert_eq!(GetMenuItemID(favorite.0, 0), GetMenuItemID(menu.0, 0));
            let nested = GetSubMenu(favorite.0, 1);
            assert!(nested != others && !nested.is_invalid());
            assert_eq!(GetMenuItemCount(Some(nested)), 19);
            for i in 0..19 {
                assert_eq!(GetMenuItemID(nested, i), GetMenuItemID(others, i));
            }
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
            menus: vec![menu.0],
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
