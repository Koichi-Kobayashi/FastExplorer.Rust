//! Shellが付けるZone.Identifierもコピーの一部として、名前と内容を照合する。
//! 通常のデータ以外を無視したり削除したりせず、列挙しきれない時は履歴を作らない。
use super::*;
use std::os::windows::ffi::OsStringExt;

pub(in crate::journal) type Streams = BTreeMap<OsString, [u8; 32]>;

pub(in crate::journal) fn names(file: &File) -> io::Result<Vec<OsString>> {
    let mut result = Vec::new();
    visit(file, |wide, _| result.push(OsString::from_wide(wide)))?;
    Ok(result)
}

// 転送前は名前付きストリームを開かず、履歴で検証するものと同じ一覧から集計する。
pub(super) fn totals(file: &File) -> io::Result<(usize, u64)> {
    let mut count = 0;
    let mut bytes = 0u64;
    visit(file, |_, size| {
        count += 1;
        bytes = bytes.saturating_add(size);
    })?;
    Ok((count, bytes))
}

fn visit(file: &File, mut named: impl FnMut(&[u16], u64)) -> io::Result<()> {
    let mut buffer = [0u64; 512];
    // 8バイト境界に揃えたバッファに、可変長のレコードをまとめて受け取る。
    unsafe {
        GetFileInformationByHandleEx(
            HANDLE(file.as_raw_handle()),
            FileStreamInfo,
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
        )?;
    }
    let mut offset = 0;
    let mut default_seen = false;
    loop {
        let available = size_of_val(&buffer)
            .checked_sub(offset)
            .ok_or_else(changed)?;
        if available < size_of::<FILE_STREAM_INFO>() || !offset.is_multiple_of(8) {
            return Err(changed());
        }
        let ptr = buffer[offset / 8..].as_ptr().cast::<FILE_STREAM_INFO>();
        let info = unsafe { &*ptr };
        let bytes = info.StreamNameLength as usize;
        let next = info.NextEntryOffset as usize;
        let end = std::mem::offset_of!(FILE_STREAM_INFO, StreamName) + bytes;
        if !bytes.is_multiple_of(2) || end > available || (next != 0 && next < end) {
            return Err(changed());
        }
        // 名前は終端のないUTF-16列。レコードの長さを検査した後で読む。
        let wide = unsafe {
            std::slice::from_raw_parts(
                std::ptr::addr_of!((*ptr).StreamName).cast::<u16>(),
                bytes / 2,
            )
        };
        if wide.iter().copied().eq("::$DATA".encode_utf16()) {
            default_seen = true;
        } else {
            if wide.first() != Some(&58) || wide.iter().any(|c| matches!(c, 0 | 47 | 92)) {
                return Err(changed());
            }
            named(wide, u64::try_from(info.StreamSize).map_err(|_| changed())?);
        }
        if next == 0 {
            break;
        }
        offset += next;
    }
    if !default_seen {
        return Err(changed());
    }
    Ok(())
}

pub(super) fn capture(
    path: &Path,
    file: &File,
    budget: &mut Budget,
    locks: &mut Vec<File>,
) -> io::Result<Streams> {
    capture_with(path, file, locks, |stream, version| {
        budget.charge(version)?;
        digest_checked(stream, version, &|| budget.check())
    })
}

// コピー履歴の容量上限と、書庫展開の中止判定はそれぞれ呼び出し元で扱う。
pub(in crate::journal) fn capture_with(
    path: &Path,
    file: &File,
    locks: &mut Vec<File>,
    mut hash: impl FnMut(&mut File, Version) -> io::Result<[u8; 32]>,
) -> io::Result<Streams> {
    let mut data = Streams::new();
    for name in names(file)? {
        let mut full = path.as_os_str().to_owned();
        full.push(&name);
        let mut stream = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_DELETE.0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
            .open(full)?;
        let version = Version::inspect(&stream)?;
        if data.insert(name, hash(&mut stream, version)?).is_some() {
            return Err(changed());
        }
        locks.push(stream);
    }
    Ok(data)
}
