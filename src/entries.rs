//! フォルダー内のファイル情報を集め、並び順と画面表示用の文字列を作る。

use std::{
    cmp::Ordering,
    ffi::{OsStr, OsString},
    fs, io,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::MetadataExt,
    },
    path::{Path, PathBuf},
    sync::OnceLock,
};
use windows::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES, FILETIME, HANDLE, SYSTEMTIME},
        Globalization::{
            FIND_FROMSTART, FindStringOrdinal, GetLocaleInfoEx, LOCALE_SGROUPING, LOCALE_STHOUSAND,
        },
        Storage::FileSystem::*,
        System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTimeEx},
        UI::Shell::StrCmpLogicalW,
    },
    core::PCWSTR,
};

/// 一覧の1行分。ファイル名はWindowsの名前を保持できる `OsString` で持つ。
#[derive(Debug)]
pub struct Entry {
    pub name: OsString,
    pub directory: bool,
    pub hidden: bool,
    pub size: u64,
    pub modified: u64,
    pub created: u64,
    wide_name: Vec<u16>,
    kind_extension: String,
}

impl Entry {
    /// 一覧の先頭一致検索。末尾の0を除き、比較する分だけUTF-16の先頭を借りる。
    /// ファイルごとの文字列変換や大文字化は行わない。
    pub fn starts_with_name(&self, prefix: &[u16]) -> bool {
        prefix.len() < self.wide_name.len()
            && (prefix.is_empty()
                || unsafe {
                    FindStringOrdinal(
                        FIND_FROMSTART,
                        &self.wide_name[..prefix.len()],
                        prefix,
                        true,
                    ) == 0
                })
    }

    pub fn extension(&self) -> &str {
        // ファイル操作・アイコンの判定では .zip のような名前を従来どおり拡張子なしと扱う。
        let bytes = self.name.as_encoded_bytes();
        if bytes.starts_with(b".") && !bytes[1..].contains(&b'.') {
            ""
        } else {
            &self.kind_extension
        }
    }

    /// WPFの Path.GetExtension と同様、先頭が唯一のドットでも種類がある。
    /// 表示は大小を保ち、ソートとグループ化には列挙時に作った大文字のキーを使う。
    pub fn kind_suffix(&self) -> Option<&OsStr> {
        (!self.directory).then(|| kind_suffix(&self.name)).flatten()
    }

    pub fn kind_extension(&self) -> &str {
        &self.kind_extension
    }

    /// 列挙済みのWindows属性、サイズ、更新日時から行を作る。ディスクへのアクセスは行わない。
    pub fn new(name: OsString, attributes: u32, size: u64, modified: u64) -> Self {
        Self::with_times(name, attributes, size, modified, 0)
    }

    fn with_times(name: OsString, attributes: u32, size: u64, modified: u64, created: u64) -> Self {
        let directory = attributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
        let extension = if directory {
            String::new()
        } else {
            kind_suffix(&name)
                .unwrap_or_default()
                .to_string_lossy()
                .trim_start_matches('.')
                .to_uppercase()
        };
        let wide_name = wide(&name);
        Self {
            name,
            directory,
            hidden: attributes & FILE_ATTRIBUTE_HIDDEN.0 != 0,
            size,
            modified,
            created,
            wide_name,
            kind_extension: extension,
        }
    }

    pub fn kind(&self) -> &str {
        if self.directory {
            "フォルダー"
        } else if self.kind_extension.is_empty() {
            "ファイル"
        } else {
            &self.kind_extension
        }
    }
}

fn kind_suffix(name: &OsStr) -> Option<&OsStr> {
    match Path::new(name).extension() {
        Some(ext) => (!ext.is_empty()).then_some(ext),
        None => {
            let bytes = name.as_encoded_bytes();
            (bytes.starts_with(b".") && bytes.len() > 1 && bytes.last() != Some(&b'.'))
                .then_some(name)
        }
    }
}

/// 並べ替え済みの行番号から、名前が一致した行だけを抜き出す。
/// 未入力なら同じ配列を共有し、ファイル情報の複製も再列挙もしない。
pub fn filter_indices(
    entries: &[Entry],
    order: &std::sync::Arc<Vec<usize>>,
    query: &str,
    cancelled: impl Fn() -> bool,
) -> std::sync::Arc<Vec<usize>> {
    let query = query.trim();
    let mut pattern: Vec<u16> = query.encode_utf16().collect();
    if pattern.is_empty() {
        return order.clone();
    }
    let wildcard = pattern.iter().any(|&unit| matches!(unit, 42 | 63));
    // WPF の部分一致と「*固定文字列」の後方一致は OrdinalIgnoreCase。
    // その他のワイルドカードでは MatchesSimpleExpression が UTF-16 単位で比較する。
    let ordinal = !wildcard
        || query
            .strip_prefix('*')
            .is_some_and(|s| !s.contains(['*', '?']));
    let pair_case = ordinal
        && query
            .chars()
            .any(|c| c.len_utf16() == 2 && (c.is_uppercase() || c.is_lowercase()));
    if pair_case {
        uppercase_pairs(&mut pattern);
    }
    let mut scratch = Vec::new();
    let mut result = Vec::new();
    for &index in order.iter() {
        if cancelled() {
            break;
        }
        let wide = &entries[index].wide_name;
        let name = &wide[..wide.len() - 1];
        // FindStringOrdinal は補助平面の大小文字を同一視しない。
        // 該当する検索時だけバッファを使い回し、通常の一覧では元の名前を直接参照する。
        let name = if pair_case && name.iter().any(|u| (0xd800..=0xdbff).contains(u)) {
            scratch.clear();
            scratch.extend_from_slice(name);
            uppercase_pairs(&mut scratch);
            scratch.as_slice()
        } else {
            name
        };
        let matches = if wildcard {
            wildcard_match(name, &pattern)
        } else {
            // UTF-16の長さを明示し、Windowsの大文字・小文字を区別しない部分一致を使う。
            unsafe { FindStringOrdinal(FIND_FROMSTART, name, &pattern, true) >= 0 }
        };
        if matches {
            result.push(index);
        }
    }
    result.into()
}

// 合成済み文字への正規化や不正なサロゲートの置換は行わない。
fn uppercase_pairs(units: &mut [u16]) {
    let mut i = 0;
    while i + 1 < units.len() {
        if (0xd800..=0xdbff).contains(&units[i])
            && let Some(Ok(c)) = char::decode_utf16([units[i], units[i + 1]]).next()
        {
            let mut upper = c.to_uppercase();
            if let Some(ch) = upper.next()
                && ch.len_utf16() == 2
                && upper.next().is_none()
            {
                ch.encode_utf16(&mut units[i..i + 2]);
            }
            i += 2;
        } else {
            i += 1;
        }
    }
}

fn wildcard_match(name: &[u16], pattern: &[u16]) -> bool {
    const STAR: u16 = b'*' as u16;
    const QUESTION: u16 = b'?' as u16;
    let (mut i, mut p) = (0, 0);
    let mut retry = None;
    while i < name.len() {
        if pattern.get(p) == Some(&STAR) {
            p += 1;
            retry = Some((i, p));
        } else if p < pattern.len()
            && (pattern[p] == QUESTION
                || name[i] == pattern[p]
                || unsafe {
                    FindStringOrdinal(FIND_FROMSTART, &name[i..=i], &pattern[p..=p], true) == 0
                })
        {
            i += 1;
            p += 1;
        } else if let Some((start, after_star)) = retry {
            // 直前の「*」にもう1文字含めて、続きが一致するか試す。
            i = start + 1;
            p = after_star;
            retry = Some((i, p));
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|&unit| unit == STAR)
}

/// Windows APIに渡すため、UTF-16の末尾に文字列の終わりを表す0を付ける。
pub fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain([0]).collect()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Method {
    Std,
    Find,
    Basic,
    Large,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum Column {
    // 列設定の保存にも使う固定番号。画面上の並び順は別に管理する。
    #[default]
    Name = 0,
    Modified = 1,
    Kind = 2,
    Size = 3,
    Created = 4,
    Cloud = 5,
    Tags = 6,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Sort {
    pub column: Column,
    pub descending: bool,
}

/// ファイル情報をコピーせず、画面に出す順番を配列内の位置で返す。
pub fn sort_indices(entries: &[Entry], sort: Sort) -> Vec<usize> {
    sort_indices_with_tags(entries, sort, &[])
}

/// タグはファイル列挙とは別に読み込む。キーは各行のタグ表示名を比較用に正規化したもの。
/// タグがまだ届いていない場合や、タグのない項目は同じ空文字列として扱う。
pub fn sort_indices_with_tags(entries: &[Entry], sort: Sort, tags: &[Vec<u16>]) -> Vec<usize> {
    let mut order: Vec<_> = (0..entries.len()).collect();
    order.sort_unstable_by(|&left, &right| {
        let a = &entries[left];
        let b = &entries[right];
        b.directory.cmp(&a.directory).then_with(|| {
            let order = match sort.column {
                Column::Name | Column::Cloud => Ordering::Equal,
                Column::Tags => tags.get(left).cmp(&tags.get(right)),
                Column::Modified => a.modified.cmp(&b.modified),
                Column::Created => a.created.cmp(&b.created),
                Column::Kind => a.kind_extension.cmp(&b.kind_extension),
                Column::Size => a.size.cmp(&b.size),
            }
            .then_with(|| {
                // Windowsの自然順ソートで「file2」を「file10」より先に並べる。
                // APIに渡す名前は末尾に0があり、比較中はメモリ上に残っている。
                unsafe {
                    StrCmpLogicalW(PCWSTR(a.wide_name.as_ptr()), PCWSTR(b.wide_name.as_ptr()))
                }
                .cmp(&0)
                .then_with(|| a.wide_name.cmp(&b.wide_name))
            });
            if sort.descending {
                order.reverse()
            } else {
                order
            }
        })
    });
    order
}

/// 同じ列の昇順と降順を切り替えるときだけ使う。フォルダー優先の設定は
/// ListOrder側が扱うので、フォルダーとファイルそれぞれの中だけを反転する。
pub fn reverse_sections(entries: &[Entry], sorted: &[usize]) -> Vec<usize> {
    let Some(&first) = sorted.first() else {
        return Vec::new();
    };
    let dirs_first = entries[first].directory;
    let mid = sorted.partition_point(|&i| entries[i].directory == dirs_first);
    let mut order = sorted.to_vec();
    order[..mid].reverse();
    order[mid..].reverse();
    order
}

// WPF の AttributesToSkip = FileAttributes.System と同じく、隠し属性だけの行は残す。
fn listed(attributes: u32) -> bool {
    attributes & FILE_ATTRIBUTE_SYSTEM.0 == 0
}

/// 指定フォルダーの直下だけを読み込む。列挙中は行ごとに中止要求を確認する。
pub fn enumerate(
    path: &Path,
    method: Method,
    cancelled: impl Fn() -> bool,
) -> io::Result<Vec<Entry>> {
    check_cancelled(&cancelled)?;
    let mut entries = Vec::new();
    if method == Method::Std {
        for result in fs::read_dir(path)? {
            check_cancelled(&cancelled)?;
            let item = result?;
            let metadata = item.metadata()?;
            let attributes = metadata.file_attributes();
            if listed(attributes) {
                entries.push(Entry::with_times(
                    item.file_name(),
                    attributes,
                    metadata.file_size(),
                    metadata.last_write_time(),
                    metadata.creation_time(),
                ));
            }
        }
        return Ok(entries);
    }

    let absolute = std::path::absolute(path)?;
    let search = wide(extended(&absolute).join("*").as_os_str());
    let mut data = WIN32_FIND_DATAW::default();
    // 検索文字列と結果の受け取り先は、Windows APIを呼び出している間メモリ上に残る。
    let result = unsafe {
        if method == Method::Find {
            FindFirstFileW(PCWSTR(search.as_ptr()), &mut data)
        } else {
            let flags = if method == Method::Large {
                FIND_FIRST_EX_LARGE_FETCH
            } else {
                FIND_FIRST_EX_FLAGS(0)
            };
            FindFirstFileExW(
                PCWSTR(search.as_ptr()),
                FindExInfoBasic,
                std::ptr::from_mut(&mut data).cast(),
                FindExSearchNameMatch,
                None,
                flags,
            )
        }
    };
    let handle = match result {
        Ok(handle) => FindHandle(handle),
        Err(error) => {
            let error = win32_error(error);
            if error.raw_os_error() == Some(ERROR_FILE_NOT_FOUND.0 as i32) {
                let metadata = fs::metadata(&absolute)?;
                if metadata.is_dir() {
                    return Ok(Vec::new());
                }
                return Err(io::Error::new(
                    io::ErrorKind::NotADirectory,
                    "フォルダーではありません",
                ));
            }
            return Err(error);
        }
    };

    loop {
        check_cancelled(&cancelled)?;
        let len = data
            .cFileName
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(data.cFileName.len());
        let name = &data.cFileName[..len];
        if name != [46] && name != [46, 46] && listed(data.dwFileAttributes) {
            entries.push(Entry::with_times(
                OsString::from_wide(name),
                data.dwFileAttributes,
                join_words(data.nFileSizeHigh, data.nFileSizeLow),
                join_words(
                    data.ftLastWriteTime.dwHighDateTime,
                    data.ftLastWriteTime.dwLowDateTime,
                ),
                join_words(
                    data.ftCreationTime.dwHighDateTime,
                    data.ftCreationTime.dwLowDateTime,
                ),
            ));
        }
        // 検索はまだ開いており、結果の受け取り先はこの呼び出しだけが書き換える。
        if let Err(error) = unsafe { FindNextFileW(handle.0, &mut data) } {
            let error = win32_error(error);
            if error.raw_os_error() == Some(ERROR_NO_MORE_FILES.0 as i32) {
                return Ok(entries);
            }
            return Err(error);
        }
    }
}

struct FindHandle(HANDLE);

impl Drop for FindHandle {
    fn drop(&mut self) {
        // 検索に成功して得たハンドルを、途中でエラーになった場合も自動で閉じる。
        let _ = unsafe { FindClose(self.0) };
    }
}

fn join_words(high: u32, low: u32) -> u64 {
    (u64::from(high) << 32) | u64::from(low)
}

fn check_cancelled(cancelled: impl FnOnce() -> bool) -> io::Result<()> {
    if cancelled() {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "キャンセルされました",
        ))
    } else {
        Ok(())
    }
}

fn win32_error(error: windows::core::Error) -> io::Error {
    let code = error.code().0 as u32;
    if code >> 16 == 0x8007 {
        io::Error::from_raw_os_error((code & 0xffff) as i32)
    } else {
        io::Error::other(error)
    }
}

// ローカルドライブとネットワーク共有それぞれに、Windowsの長いパス用の接頭辞を付ける。
pub fn extended(path: &Path) -> PathBuf {
    match path.components().next() {
        Some(std::path::Component::Prefix(prefix)) => match prefix.kind() {
            std::path::Prefix::Disk(_) => {
                let mut result = OsString::from(r"\\?\");
                result.push(path);
                PathBuf::from(result)
            }
            std::path::Prefix::UNC(_, _) => {
                let mut result = OsString::from(r"\\?\UNC\");
                let remote: Vec<_> = path.as_os_str().encode_wide().skip(2).collect();
                result.push(OsString::from_wide(&remote));
                PathBuf::from(result)
            }
            _ => path.to_owned(),
        },
        _ => path.to_owned(),
    }
}

pub fn local_time(modified: u64) -> Option<SYSTEMTIME> {
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    let time = FILETIME {
        dwLowDateTime: modified as u32,
        dwHighDateTime: (modified >> 32) as u32,
    };
    // Windowsのファイル時刻を、ユーザーのタイムゾーンで表示できる時刻にする。
    // APIに渡す入力と出力の領域は、初期化済みのローカル変数で確保している。
    if unsafe {
        FileTimeToSystemTime(&time, &mut utc)
            .and_then(|()| SystemTimeToTzSpecificLocalTimeEx(None, &utc, &mut local))
    }
    .is_err()
    {
        return None;
    }
    Some(local)
}

pub fn display_time(modified: u64) -> String {
    let Some(local) = local_time(modified) else {
        return String::new();
    };
    format!(
        "{:04}/{:02}/{:02} {:02}:{:02}",
        local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute
    )
}

pub fn display_size(entry: &Entry) -> String {
    if entry.directory {
        return "<DIR>".to_owned();
    }

    // WPF版と同じく、空ファイルは0 KB、1024バイトに満たない端数は切り上げる。
    let mut digits = entry.size.div_ceil(1024).to_string();
    if digits.len() > 1 {
        static GROUPING: OnceLock<NumberGrouping> = OnceLock::new();
        GROUPING
            .get_or_init(NumberGrouping::from_user_locale)
            .apply(&mut digits);
    }
    digits.push_str(" KB");
    digits
}

struct NumberGrouping {
    separator: String,
    sizes: Vec<usize>,
}

impl NumberGrouping {
    fn from_user_locale() -> Self {
        Self {
            separator: user_locale_value(LOCALE_STHOUSAND),
            sizes: user_locale_value(LOCALE_SGROUPING)
                .split(';')
                .map(str::parse)
                .collect::<Result<_, _>>()
                .unwrap_or_default(),
        }
    }

    fn apply(&self, digits: &mut String) {
        if self.separator.is_empty() {
            return;
        }
        // Windowsの「3;2;0」は、右から3桁、以降は2桁ずつ繰り返す指定。
        let (sizes, repeat) = match self.sizes.as_slice() {
            [sizes @ .., 0] => (sizes, sizes.last().copied().unwrap_or(0)),
            sizes => (sizes, 0),
        };
        let mut boundary = digits.len();
        for size in sizes.iter().copied().chain(std::iter::repeat(repeat)) {
            if size == 0 || size >= boundary {
                break;
            }
            boundary -= size;
            digits.insert_str(boundary, &self.separator);
        }
    }
}

fn user_locale_value(kind: u32) -> String {
    let mut value = [0; 10];
    // NULLは現在のユーザーの地域設定を指定する。取得した文字列には末尾のNULが含まれる。
    let length = unsafe { GetLocaleInfoEx(PCWSTR::null(), kind, Some(&mut value)) };
    if length > 1 {
        String::from_utf16_lossy(&value[..length as usize - 1])
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dotfiles_sort_with_their_displayed_extension_without_changing_shell_operations() {
        let entries = [
            ".env.local",
            "notes.TXT",
            ".env",
            "plain",
            "x.bin",
            "trailing.",
        ]
        .map(|name| Entry::new(name.into(), 0, 0, 0));
        assert_eq!(entries[2].kind_extension(), "ENV");
        assert_eq!(entries[2].extension(), "");
        assert_eq!(entries[0].extension(), "LOCAL");
        assert_eq!(entries[5].kind_extension(), "");
        let sorted = sort_indices(
            &entries,
            Sort {
                column: Column::Kind,
                descending: false,
            },
        );
        assert_eq!(&sorted[2..], &[4, 2, 0, 1]);
    }
    use super::*;

    #[test]
    fn enumeration_skips_system_files_and_folders_but_keeps_hidden_items() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        for (name, flags) in [
            ("normal", FILE_ATTRIBUTE_NORMAL),
            ("hidden", FILE_ATTRIBUTE_HIDDEN),
            ("system", FILE_ATTRIBUTE_SYSTEM),
            ("both", FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM),
        ] {
            let folder = temp.path().join(name);
            let file = folder.with_extension("txt");
            fs::create_dir(&folder)?;
            fs::write(&file, b"x")?;
            for item in [folder, file] {
                let path = wide(item.as_os_str());
                // テスト専用の項目にだけ属性を付ける。終端を含むパスは呼び出し中有効。
                unsafe { SetFileAttributesW(PCWSTR(path.as_ptr()), flags) }?;
            }
        }
        for method in [Method::Std, Method::Find, Method::Basic, Method::Large] {
            let rows = enumerate(temp.path(), method, || false)?;
            assert_eq!(rows.len(), 4, "{method:?}");
            for name in ["normal", "normal.txt", "hidden", "hidden.txt"] {
                let row = rows.iter().find(|row| row.name == name).unwrap();
                assert_eq!(row.hidden, name.starts_with("hidden"));
                assert_eq!(row.directory, !name.ends_with(".txt"));
            }
        }
        Ok(())
    }

    #[test]
    fn reversing_each_section_matches_sorting_again() {
        let dir = FILE_ATTRIBUTE_DIRECTORY.0;
        let data = [
            Entry::with_times("写真10".into(), dir, 0, 4, 1),
            Entry::with_times("写真2".into(), dir, 0, 3, 1),
            Entry::with_times("資料2.txt".into(), 0, 55, 2, 0),
            Entry::with_times("資料11.txt".into(), 0, 55, 2, 0),
            Entry::with_times("文書.md".into(), 0, 1, 5, 1),
        ];
        for rows in [&data[..], &data[2..], &data[..2], &data[..0]] {
            for column in [
                Column::Name,
                Column::Kind,
                Column::Size,
                Column::Created,
                Column::Modified,
            ] {
                let ascending = sort_indices(
                    rows,
                    Sort {
                        column,
                        descending: false,
                    },
                );
                let descending = sort_indices(
                    rows,
                    Sort {
                        column,
                        descending: true,
                    },
                );
                assert_eq!(reverse_sections(rows, &ascending), descending);
                assert_eq!(reverse_sections(rows, &descending), ascending);
            }
        }
        assert_eq!(reverse_sections(&data, &[2, 3, 4, 0, 1]), [4, 3, 2, 1, 0]);
    }

    #[test]
    fn created_sort_uses_creation_time_and_keeps_folders_first() {
        let entries = [
            Entry::with_times("file10".into(), 0, 0, 10, 20),
            Entry::with_times("file2".into(), 0, 0, 30, 20),
            Entry::with_times("folder".into(), FILE_ATTRIBUTE_DIRECTORY.0, 0, 0, 50),
            Entry::with_times("file3".into(), 0, 0, 40, 10),
        ];
        let order = |descending| {
            sort_indices(
                &entries,
                Sort {
                    column: Column::Created,
                    descending,
                },
            )
        };
        assert_eq!(order(false), [2, 3, 1, 0]);
        assert_eq!(order(true), [2, 0, 1, 3]);
    }

    #[test]
    fn size_column_rounds_to_kilobytes_and_marks_directories() {
        for (bytes, expected) in [(0, "0 KB"), (1, "1 KB"), (1024, "1 KB"), (1025, "2 KB")] {
            let file = Entry::new("file".into(), 0, bytes, 0);
            assert_eq!(display_size(&file), expected);
        }
        let directory = Entry::new("folder".into(), FILE_ATTRIBUTE_DIRECTORY.0, 0, 0);
        assert_eq!(display_size(&directory), "<DIR>");
    }

    #[test]
    fn filtering_keeps_order_and_supports_windows_names() {
        let entries = ["写真😀.JPG", "report10.txt", "Report2.TXT", "写真.jpg.bak"]
            .map(|name| Entry::new(name.into(), 0, 0, 0));
        let order = std::sync::Arc::new(vec![3, 0, 2, 1]);
        let filter = |q| filter_indices(&entries, &order, q, || false);
        assert_eq!(*filter("  report "), [2, 1]);
        assert_eq!(*filter("写真😀"), [0]);
        assert_eq!(*filter("*.jpg"), [0]);
        assert_eq!(*filter("R*ort?.txt"), [2]);
        assert!(filter("*.zip").is_empty());
        assert!(std::sync::Arc::ptr_eq(&filter(" "), &order));
        assert!(filter_indices(&entries, &order, "*", || true).is_empty());
    }

    #[test]
    fn filtering_matches_wpf_ordinal_names_and_utf16_wildcards() {
        // WPF の SearchChecks と同じ文字を含む実ファイル名の例。
        // 結合文字は分解したまま、? は UTF-16 の1単位だけを消費する。
        let entries = [
            "日本語1.Csv",
            "名前",
            "A\u{030a}😀",
            "Å.txt",
            "１２.Csv",
            "12.Csv",
            "😀12.Csv",
            "A\u{030a}12.Csv",
            "日本語02.Csv",
            "2.Csv",
            "12😀.Csv",
            "資料",
            "資料.Xyz",
            "資料.v1",
            "𐐀.TXT",
            "𐐨.TXT",
        ]
        .map(|name| {
            let attributes = if matches!(name, "A\u{030a}😀" | "資料" | "資料.v1") {
                FILE_ATTRIBUTE_DIRECTORY.0
            } else {
                0
            };
            Entry::new(name.into(), attributes, 0, 0)
        });
        let order = std::sync::Arc::new((0..entries.len()).collect());
        let cases: &[(&str, &[usize])] = &[
            ("　日本語　", &[0, 8]),
            ("*.csv", &[0, 4, 5, 6, 7, 8, 9, 10]),
            ("日本語?.CsV", &[0]),
            ("a\u{030a}", &[2, 7]),
            ("å", &[3]),
            ("😀", &[2, 6, 10]),
            ("????", &[2]),
            ("??.Csv", &[4, 5]),
            ("?.Csv", &[9]),
            ("??12.CSV", &[6, 7]),
            ("?12.CSV", &[]),
            ("12??.Csv", &[10]),
            ("12?.Csv", &[]),
            ("*１２*", &[4]),
            ("𐐨", &[14, 15]),
            ("𐐀", &[14, 15]),
            ("*𐐨.txt", &[14, 15]),
            ("𐐨.*", &[15]),
            ("𐐀.*", &[14]),
            ("資料", &[11, 12, 13]),
            ("v1", &[13]),
            ("xyz", &[12]),
            (".xyz", &[12]),
            ("*.XyZ", &[12]),
        ];
        for &(query, expected) in cases {
            assert_eq!(
                filter_indices(&entries, &order, query, || false).as_slice(),
                expected,
                "{query}"
            );
        }
    }

    #[test]
    fn filtering_includes_named_folders_and_uses_the_actual_extension_in_each_enumerator()
    -> io::Result<()> {
        let root = tempfile::tempdir()?;
        fs::create_dir(root.path().join("明細.一覧"))?;
        fs::write(root.path().join("明細.Xyz"), [])?;
        fs::write(root.path().join("名前"), [])?;
        for method in [Method::Std, Method::Find, Method::Basic, Method::Large] {
            let rows = enumerate(root.path(), method, || false)?;
            let order = std::sync::Arc::new(sort_indices(&rows, Sort::default()));
            let filter = |q| filter_indices(&rows, &order, q, || false);
            let both = filter("明細");
            assert_eq!(both.len(), 2);
            assert!(rows[both[0]].directory && !rows[both[1]].directory);
            assert_eq!(filter("一覧").as_slice(), &both[..1]);
            for q in ["xyz", ".xyz", "*.XYZ"] {
                assert_eq!(filter(q).as_slice(), &both[1..]);
            }
            assert_eq!(rows[both[1]].kind_extension(), "XYZ");
        }
        Ok(())
    }

    #[test]
    fn digit_groups_follow_locale_pattern() {
        for (sizes, separator, expected) in [
            (vec![3, 0], ",", "12,345,678"),
            (vec![3, 2, 0], ",", "1,23,45,678"),
            (vec![3], " ", "12345 678"),
            (vec![0], ",", "12345678"),
        ] {
            let mut digits = "12345678".to_owned();
            NumberGrouping {
                separator: separator.into(),
                sizes,
            }
            .apply(&mut digits);
            assert_eq!(digits, expected);
        }
    }
}
