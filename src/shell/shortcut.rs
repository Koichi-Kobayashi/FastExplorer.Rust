//! 右クリックからのWindowsショートカット作成。リンク先は実行しない。
use super::*;
use std::{collections::HashSet, path::Prefix};
use windows::core::{HSTRING, Interface};

fn save_link(output: &Path, target: &Path) -> Result<()> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(target.as_os_str()))?;
        if let Some(folder) = target.parent() {
            link.SetWorkingDirectory(&HSTRING::from(folder.as_os_str()))?;
        }
        let file: IPersistFile = link.cast()?;
        file.Save(&HSTRING::from(output.as_os_str()), true)
    }
}

fn create(parent: &Path, target: &Path, omit_extension: bool) -> io::Result<OsString> {
    let meta = target.metadata()?;
    let link = meta.is_file()
        && target
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
    let stem = if link || (omit_extension && meta.is_file()) {
        target.file_stem()
    } else {
        target.file_name()
    }
    .unwrap_or_else(|| std::ffi::OsStr::new("Shortcut"));
    // .lnkを上書き保存するCOM APIには、この操作専用の作業パスだけを渡す。
    let stage = tempfile::Builder::new()
        .prefix(".fastexplorer-")
        .tempdir_in(parent)?;
    let output = stage.path().join("shortcut.lnk");
    if link {
        // 引数・アイコン・作業フォルダーを含む既存のリンクをそのまま複製する。
        fs::copy(target, &output)?;
    } else {
        save_link(&output, target).map_err(io::Error::other)?;
    }
    publish_unique(&output, parent, stem.to_owned(), ".lnk")
}

/// 「新規作成」ではファイルを実行せず、選んだ名前の拡張子だけを .lnk に替える。
pub fn choose_target(owner: picker::Owner, parent: &Path) -> std::result::Result<OsString, String> {
    let target = owner
        .choose(picker::Target::Shortcut(parent))
        .map_err(|e| format!("リンク先を選択できませんでした（{e}）"))?
        .ok_or("ショートカットの作成を中止しました")?;
    let _com = ComApartment::initialize().map_err(|e| e.to_string())?;
    create(parent, &target, true)
        .map_err(|e| format!("ショートカットを作成できませんでした（{e}）"))
}

pub fn start_menu(target: &Path) -> io::Result<()> {
    let _com = ComApartment::initialize().map_err(io::Error::other)?;
    let folder = known_path(&FOLDERID_Programs).map_err(io::Error::other)?;
    create(&folder, target, true).map(drop)
}

fn read_text() -> Result<String> {
    let _guard = Clipboard::open(None)?;
    unsafe {
        let data = HGLOBAL(GetClipboardData(u32::from(CF_UNICODETEXT.0))?.0);
        let count = GlobalSize(data) / 2;
        if count == 0 || count > 4 * 1024 * 1024 {
            return Err(windows::Win32::Foundation::E_INVALIDARG.into());
        }
        let text = GlobalLock(data).cast::<u16>();
        if text.is_null() {
            return Err(windows::core::Error::from_win32());
        }
        // 壊れたクリップボードデータでも確保サイズを超えて終端を探さない。
        let chars = std::slice::from_raw_parts(text, count);
        let result = chars
            .iter()
            .position(|&c| c == 0)
            .and_then(|n| String::from_utf16(&chars[..n]).ok());
        let _ = GlobalUnlock(data);
        result.ok_or_else(|| windows::Win32::Foundation::E_INVALIDARG.into())
    }
}

fn valid(path: &Path) -> bool {
    // 引数やコマンドとして解釈しない。通常の絶対パスと長いパスだけを許可する。
    path.is_absolute()
        && matches!(path.components().next(),Some(Component::Prefix(p)) if matches!(p.kind(),
        Prefix::Disk(_) | Prefix::UNC(..) | Prefix::VerbatimDisk(_) | Prefix::VerbatimUNC(..)))
}

fn text_paths(text: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for line in text.lines() {
        let whole = PathBuf::from(line.trim().trim_matches(['"', '\'']));
        if valid(&whole) && whole.exists() {
            paths.push(whole);
            continue;
        }
        // Explorerで複数の「パスのコピー」をした場合の引用符と空白。
        let mut rest = line.trim();
        while !rest.is_empty() {
            if let Some(quote @ ('"' | '\'')) = rest.chars().next() {
                let Some((token, tail)) = rest[1..].split_once(quote) else {
                    break;
                };
                paths.push(PathBuf::from(token));
                rest = tail.trim_start();
            } else {
                let n = rest.find(char::is_whitespace).unwrap_or(rest.len());
                paths.push(PathBuf::from(&rest[..n]));
                rest = rest[n..].trim_start();
            }
        }
    }
    paths.retain(|p| valid(p));
    paths
}

fn paste_paths(parent: &Path, paths: Vec<PathBuf>) -> io::Result<OsString> {
    let mut seen = HashSet::new();
    let mut last = None;
    for target in paths {
        if !valid(&target) || !seen.insert(target.clone()) {
            continue;
        }
        // クリップボードの元項目が消えていても、後続の有効な項目は処理する。
        // 作成先の消失や権限エラーはこれまで通り中断する。
        if !target.try_exists()? {
            continue;
        }
        last = Some(create(parent, &target, false).map_err(|e| {
            io::Error::other(format!(
                "{} 件作成後に中断しました。{}  {}",
                seen.len() - 1,
                target.display(),
                e
            ))
        })?);
    }
    last.ok_or_else(|| io::Error::other("コピーされたファイルまたは有効なフルパスがありません"))
}

pub fn paste(parent: &Path) -> io::Result<OsString> {
    let _com = ComApartment::initialize().map_err(io::Error::other)?;
    let paths = if unsafe { IsClipboardFormatAvailable(u32::from(CF_HDROP.0)) }.is_ok() {
        // 「ショートカットとして貼り付け」は明示的なリンク作成。
        // 通常の貼り付けで拒否する LINK 指定でもパスの一覧だけを利用できる。
        let _clipboard = Clipboard::open(None).map_err(io::Error::other)?;
        unsafe {
            let files = GetClipboardData(u32::from(CF_HDROP.0)).map_err(io::Error::other)?;
            read_hdrop(HDROP(files.0))
        }
    } else {
        let text = read_text()
            .map_err(|_| io::Error::other("ファイルまたはフルパスをコピーしてください"))?;
        text_paths(&text)
    };
    // 元ファイルの移動も、切り取り状態の解除もしない。
    paste_paths(parent, paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_input_does_not_hide_a_later_shortcut() -> io::Result<()> {
        let _com = ComApartment::initialize().unwrap();
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let valid = root.join("実在.txt");
        fs::write(&valid, b"test")?;
        let missing = root.join("消失.txt");
        assert_eq!(
            paste_paths(root, vec![missing.clone(), valid])?,
            "実在.txt.lnk"
        );
        assert!(paste_paths(root, vec![missing]).is_err());
        assert!(!root.join("消失.txt.lnk").exists());
        Ok(())
    }

    #[test]
    fn link_round_trip_never_overwrites_or_launches() -> io::Result<()> {
        let _com = ComApartment::initialize().unwrap();
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let file = root.join("日本語 文書😀.txt");
        fs::write(&file, "test")?;
        let folder = root.join("資料");
        fs::create_dir(&folder)?;
        let paths = text_paths(&format!(
            "\"{}\" \"{}\"\r\n{}",
            file.display(),
            folder.display(),
            file.display()
        ));
        let last = paste_paths(root, paths)?;
        assert_eq!(last, "資料.lnk");
        let original = root.join("日本語 文書😀.txt.lnk");
        let before = fs::read(&original)?;
        let copied = create(root, &original, false)?;
        assert_eq!(copied, "日本語 文書😀.txt (1).lnk");
        assert_eq!(fs::read(root.join(copied))?, before);
        assert_eq!(create(root, &file, true)?, "日本語 文書😀.lnk");
        assert_eq!(create(root, &file, true)?, "日本語 文書😀 (1).lnk");
        assert!(create(root, &root.join("消失.txt"), true).is_err());
        assert!(!root.join("消失.lnk").exists());
        assert_eq!(fs::read(&original)?, before);
        unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            let storage: IPersistFile = link.cast().unwrap();
            storage
                .Load(&HSTRING::from(original.as_os_str()), STGM_READ)
                .unwrap();
            let mut buf = [0u16; 1024];
            link.GetPath(&mut buf, std::ptr::null_mut(), 0).unwrap();
            let end = buf.iter().position(|&c| c == 0).unwrap();
            // TEMPの親が8.3形式でも、Shellは長い名前で返す場合がある。
            let resolved = PathBuf::from(OsString::from_wide(&buf[..end]));
            assert_eq!(resolved.canonicalize()?, file.canonicalize()?);
        }
        Ok(())
    }

    #[test]
    fn rejects_relative_paths_and_devices() {
        assert!(
            text_paths("sample.txt\n..\\test\nhttps://example.org\n\\\\.\\PhysicalDrive0")
                .is_empty()
        );
    }
}
