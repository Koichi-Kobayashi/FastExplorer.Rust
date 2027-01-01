//! 保存先や背景画像を選ぶためのWindows標準ダイアログ。専用STAから開く。
use super::*;
use windows::{
    Win32::{Foundation::ERROR_CANCELLED, UI::Input::KeyboardAndMouse::GetActiveWindow},
    core::{HRESULT, HSTRING},
};

// HWNDを使うのはShowの親ウィンドウ指定だけ。UIスレッドで取得し、寿命中に呼び出す。
#[derive(Clone, Copy)]
pub struct Owner(isize);

pub enum Target<'a> {
    Extract(&'a Path, &'a str, &'a str),
    Shortcut(&'a Path),
    Background(&'a str, &'a str),
}

impl Owner {
    pub fn current() -> Self {
        Self(unsafe { GetActiveWindow() }.0 as isize)
    }

    pub fn choose(self, target: Target<'_>) -> Result<Option<PathBuf>> {
        let _com = ComApartment::initialize()?;
        unsafe {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let mut options =
                dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_DONTADDTORECENT | FOS_NOCHANGEDIR;
            // フィルター名へのポインターはダイアログを閉じるまで有効にしておく。
            let image_filter;
            if let Target::Extract(parent, ..) | Target::Shortcut(parent) = target {
                if let Target::Extract(_, title, accept) = target {
                    options |= FOS_PICKFOLDERS;
                    dialog.SetTitle(&HSTRING::from(title))?;
                    dialog.SetOkButtonLabel(&HSTRING::from(accept))?;
                } else {
                    options |= FOS_FILEMUSTEXIST | FOS_NODEREFERENCELINKS;
                    dialog.SetTitle(w!("ショートカットのリンク先を選択"))?;
                    dialog.SetOkButtonLabel(w!("作成"))?;
                }
                if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(
                    &HSTRING::from(parent.as_os_str()),
                    None,
                ) {
                    dialog.SetFolder(&item)?;
                }
            } else if let Target::Background(title, filter) = target {
                dialog.SetTitle(&HSTRING::from(title))?;
                image_filter = HSTRING::from(filter);
                dialog.SetFileTypes(&[Common::COMDLG_FILTERSPEC {
                    pszName: PCWSTR(image_filter.as_ptr()),
                    pszSpec: w!("*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.tif;*.tiff;*.webp;*.heic"),
                }])?;
            }
            dialog.SetOptions(options)?;
            let owner = HWND(self.0 as *mut _);
            if let Err(e) = dialog.Show((!owner.is_invalid()).then_some(owner)) {
                if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                    return Ok(None);
                }
                return Err(e);
            }
            let value = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = PathBuf::from(OsString::from_wide(value.as_wide()));
            CoTaskMemFree(Some(value.0.cast()));
            Ok(Some(path))
        }
    }
}
