//! 最初のドライブ一覧を渡した後で、応答時間の読めない媒体だけを別途確認する。
use super::Place;
use std::{
    sync::{
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Storage::FileSystem::{
            GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
        },
        System::Diagnostics::Debug::{
            GetThreadErrorMode, SEM_FAILCRITICALERRORS, SetThreadErrorMode, THREAD_ERROR_MODE,
        },
    },
    core::PCWSTR,
};

const REMOVABLE: u32 = 2;
const FIXED: u32 = 3;
const REMOTE: u32 = 4;
const RAM_DISK: u32 = 6;

fn root(letter: u8) -> [u16; 4] {
    [u16::from(letter), b':' as u16, b'\\' as u16, 0]
}

fn entry(letter: u8, kind: u32) -> Place {
    let label = format!("{}:", char::from(letter));
    Place {
        path: format!("{label}\\").into(),
        label,
        cloud: false,
        capacity: None,
        network: kind == REMOTE,
    }
}

fn details(letter: u8, kind: u32) -> Place {
    let mut place = entry(letter, kind);
    let path = root(letter);
    let mut name = [0; 261];
    let (mut free, mut total) = (0, 0);
    // ルートは NUL 終端。出力バッファは呼び出し中有効。
    unsafe {
        let ptr = PCWSTR(path.as_ptr());
        if GetVolumeInformationW(ptr, Some(&mut name), None, None, None, None).is_ok() {
            if let Some(n) = name.iter().position(|&c| c == 0).filter(|&n| n > 0) {
                place.label = format!("{} ({})", String::from_utf16_lossy(&name[..n]), place.label);
            }
        } else if kind != FIXED {
            // 空のカードスロットなどに容量を続けて問い合わせない。
            return place;
        }
        if GetDiskFreeSpaceExW(ptr, Some(&mut free), Some(&mut total), None).is_ok()
            && total > 0
            && free <= total
        {
            place.capacity = Some((free, total));
        }
    }
    place
}

/// 従来の固定ドライブの一覧。追加のワーカーやメディアへの問い合わせは行わない。
pub fn drives() -> Vec<Place> {
    drive_overview().0
}

/// 第1段階。未挿入の媒体やネットワークの応答を待たず、割り当て済みの文字を返す。
pub fn drive_overview() -> (Vec<Place>, Media) {
    let mask = unsafe { GetLogicalDrives() };
    let mut media = Media::default();
    let mut rows = Vec::with_capacity(mask.count_ones() as usize);
    for index in 0..26 {
        if mask & (1 << index) == 0 {
            continue;
        }
        let letter = b'A' + index;
        let kind = unsafe { GetDriveTypeW(PCWSTR(root(letter).as_ptr())) };
        if kind == FIXED {
            rows.push(details(letter, kind));
        } else {
            rows.push(entry(letter, kind));
            if eligible(kind) {
                media.0 |= 1 << index;
            }
        }
    }
    (rows, media)
}

// 光学ドライブはスピンアップを、ネットワークは再接続や認証を避ける。
fn eligible(kind: u32) -> bool {
    matches!(kind, REMOVABLE | RAM_DISK)
}

fn read_medium(letter: u8) -> Option<Place> {
    // 媒体専用スレッドだけで挿入要求を抑止。抑止に失敗したら読み込まない。
    // 列挙後に文字が再割り当てされた場合に備えて種別を再確認する。
    let kind = unsafe {
        let mode = THREAD_ERROR_MODE(GetThreadErrorMode() | SEM_FAILCRITICALERRORS.0);
        SetThreadErrorMode(mode, None).ok()?;
        GetDriveTypeW(PCWSTR(root(letter).as_ptr()))
    };
    let drive = eligible(kind).then(|| details(letter, kind))?;
    drive.capacity.map(|_| drive)
}

// 同期 API は開始後に取り消せない。連続更新でも応答待ちはドライブ文字ごとに最大1本。
// OS がスレッドの生成を拒否したときも、クロージャの破棄と同時に枠を返す。
static BUSY: AtomicU32 = AtomicU32::new(0);
struct Probe(u32);
impl Probe {
    fn reserve(bit: u32) -> Option<Self> {
        if BUSY.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
            Some(Self(bit))
        } else {
            None
        }
    }
}
impl Drop for Probe {
    fn drop(&mut self) {
        BUSY.fetch_and(!self.0, Ordering::Relaxed);
    }
}

#[derive(Clone, Copy, Default)]
pub struct Media(u32);
impl Media {
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// 第2段階。ホーム用ワーカーで受信し、期限を超えた結果は次の一覧に混ぜない。
    pub fn query(self) -> Vec<Place> {
        self.collect(Duration::from_millis(250), read_medium)
    }

    fn collect(
        self,
        limit: Duration,
        read: impl Fn(u8) -> Option<Place> + Send + Clone + 'static,
    ) -> Vec<Place> {
        let deadline = Instant::now() + limit;
        let (tx, rx) = mpsc::channel();
        for index in 0..26 {
            let bit = 1 << index;
            if Instant::now() >= deadline {
                break;
            }
            if self.0 & bit == 0 {
                continue;
            }
            let Some(slot) = Probe::reserve(bit) else {
                continue;
            };
            let sender = tx.clone();
            let read = read.clone();
            let _ = thread::Builder::new()
                .name("drive-media".into())
                .spawn(move || {
                    let _slot = slot;
                    if Instant::now() < deadline
                        && let Some(drive) = read(b'A' + index)
                        && Instant::now() < deadline
                    {
                        let _ = sender.send(drive);
                    }
                });
        }
        drop(tx);
        let mut ready = Vec::new();
        while let Ok(drive) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            ready.push(drive);
        }
        ready
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_media_ignores_remote_optical_and_unavailable_slots() {
        for kind in [0, 1, FIXED, REMOTE, 5, 7] {
            assert!(!eligible(kind));
        }
        assert!(eligible(REMOVABLE) && eligible(RAM_DISK));
        // E: は未挿入、F: は他の照会で応答待ち、G: は読み取り可能。
        let _occupied = Probe::reserve(1 << 5).unwrap();
        let media = Media((1 << 4) | (1 << 5) | (1 << 6));
        let ready = media.collect(Duration::from_secs(5), |letter| {
            if letter == b'E' {
                return None;
            }
            let mut place = entry(letter, REMOVABLE);
            place.capacity = Some((5, 8));
            Some(place)
        });
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0].label, "G:");
        assert_eq!(ready[0].capacity, Some((5, 8)));
        assert!(Probe::reserve(1 << 5).is_none());
        assert!(
            media
                .collect(Duration::ZERO, |_| panic!("期限切れの再照会"))
                .is_empty()
        );
    }
}
