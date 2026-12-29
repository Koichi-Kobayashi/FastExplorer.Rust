//! 新規プロファイルでだけ使う。未挿入の媒体や切断中の割り当てを設定スレッドで待たない。
use fast_explorer::shell::Place;
use std::{
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::NO_ERROR,
        NetworkManagement::WNet::WNetGetConnectionW,
        Storage::FileSystem::{GetDriveTypeW, GetVolumeInformationW},
        System::Diagnostics::Debug::{
            GetThreadErrorMode, SEM_FAILCRITICALERRORS, SetThreadErrorMode, THREAD_ERROR_MODE,
        },
    },
    core::{PCWSTR, PWSTR},
};

type Places = Arc<(Vec<Place>, Vec<Place>)>;

pub(crate) struct Pending {
    pub(super) places: Places,
    // ドライブ文字順を維持するため、確認が完了した順ではなく元の添字で記録する。
    pub(super) labels: Vec<Option<String>>,
    results: mpsc::Receiver<(usize, String)>,
    deadline: Instant,
}

impl Pending {
    pub(crate) fn start(places: Places) -> Self {
        Self::probe(places, Duration::from_millis(150), ready_label)
    }

    fn probe(places: Places, budget: Duration, check: fn(u8, bool) -> Option<String>) -> Self {
        let deadline = Instant::now() + budget;
        let (sender, results) = mpsc::channel();
        let mut labels = vec![None; places.1.len()];
        let mut local = Vec::new();
        let mut mapped = Vec::new();
        for (index, drive) in places.1.iter().enumerate() {
            if !drive.network && drive.capacity.is_some() {
                // Shell が確認済みの固定ドライブには再度問い合わせない。
                labels[index] = Some(drive.label.clone());
            } else if !drive.cloud
                && let [letter, b':', b'\\'] = drive.path.as_os_str().as_encoded_bytes()
                && letter.is_ascii_alphabetic()
            {
                let lane = if drive.network {
                    &mut mapped
                } else {
                    &mut local
                };
                lane.push((index, *letter));
            }
        }
        for (network, roots) in [(false, local), (true, mapped)] {
            if roots.is_empty() {
                continue;
            }
            // 各スレッドが持つのは候補の文字と返信先だけ。遅れてもファイルを書けず、
            // 送信先の破棄やアプリの終了を妨げない。生成失敗時も確認済みの分は残す。
            let reply = sender.clone();
            let _ = thread::Builder::new()
                .name("initial-drives".into())
                .spawn(move || {
                    for (index, letter) in roots {
                        if Instant::now() >= deadline {
                            break;
                        }
                        if let Some(label) = check(letter, network)
                            && (Instant::now() >= deadline || reply.send((index, label)).is_err())
                        {
                            break;
                        }
                    }
                });
        }
        Self {
            places,
            labels,
            results,
            deadline,
        }
    }

    /// 通常の設定変更はすぐに返す。確認完了・期限・アプリ終了のいずれかで初期登録に進む。
    pub(crate) fn next_edit<T>(&mut self, edits: &mpsc::Receiver<T>) -> Option<T> {
        while !self.collect_ready() {
            let remaining = self.deadline.saturating_duration_since(Instant::now());
            match edits.recv_timeout(remaining.min(Duration::from_millis(10))) {
                Ok(edit) => return Some(edit),
                Err(mpsc::RecvTimeoutError::Disconnected) => return None,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
        None
    }

    pub(super) fn collect_ready(&mut self) -> bool {
        loop {
            match self.results.try_recv() {
                Ok((index, label)) => self.labels[index] = Some(label),
                Err(mpsc::TryRecvError::Disconnected) => return true,
                Err(mpsc::TryRecvError::Empty) => return Instant::now() >= self.deadline,
            }
        }
    }
}

fn ready_label(letter: u8, network: bool) -> Option<String> {
    let drive = format!("{}:", char::from(letter));
    if network {
        // 共有先を開くと再接続や認証が発生し得る。現在の割り当てだけを問い合わせ、
        // 切断・判定不能なら除外する。接続先名は設定にもログにも残さない。
        let device = [u16::from(letter), b':' as u16, 0];
        let mut name = [0u16; 1024];
        let mut len = name.len() as u32;
        // device は NUL 終端済み。len は書き込み先の UTF-16 単位数。
        let status = unsafe {
            WNetGetConnectionW(
                PCWSTR(device.as_ptr()),
                Some(PWSTR(name.as_mut_ptr())),
                &mut len,
            )
        };
        return (status == NO_ERROR && name[0] != 0).then_some(drive);
    }

    let root = [u16::from(letter), b':' as u16, b'\\' as u16, 0];
    let mut name = [0u16; 261];
    // この専用スレッドだけ媒体挿入のダイアログを抑止する。NUL 終端のルートと
    // して再確認し、リムーバブル・光学・RAM ディスクに限ってボリュームを調べる。
    unsafe {
        let mode = THREAD_ERROR_MODE(GetThreadErrorMode() | SEM_FAILCRITICALERRORS.0);
        SetThreadErrorMode(mode, None).ok()?;
        let root = PCWSTR(root.as_ptr());
        if !matches!(GetDriveTypeW(root), 2 | 5 | 6) {
            return None;
        }
        GetVolumeInformationW(root, Some(&mut name), None, None, None, None).ok()?;
    }
    let len = name.iter().position(|&ch| ch == 0)?;
    if len == 0 {
        Some(drive)
    } else {
        Some(format!(
            "{} ({drive})",
            String::from_utf16_lossy(&name[..len])
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip_unready_media_disconnected_shares_and_untrusted_roots() {
        let mut drives = Vec::new();
        for (path, network) in [
            (r"C:\", false),
            (r"D:\", false),
            (r"E:\", false),
            (r"Y:\", true),
            (r"Z:\", true),
            (r"\\server\share", true),
            (r"G:\folder", false),
        ] {
            drives.push(Place {
                path: path.into(),
                cloud: false,
                network,
                capacity: (path == r"C:\").then_some((20, 30)),
                label: "OS (C:)".into(),
            });
        }
        let mut pending = Pending::probe(
            Arc::new((vec![], drives)),
            Duration::from_secs(5),
            |letter, network| match (letter, network) {
                (b'D', false) | (b'Y', true) => None,
                (b'E', false) => Some("USB (E:)".into()),
                (b'Z', true) => Some("Z:".into()),
                _ => Some("unexpected".into()),
            },
        );
        let (_sender, edits) = mpsc::channel::<()>();
        assert_eq!(pending.next_edit(&edits), None);
        assert_eq!(
            pending.labels,
            [
                Some("OS (C:)".into()),
                None,
                Some("USB (E:)".into()),
                None,
                Some("Z:".into()),
                None,
                None
            ]
        );
    }

    #[test]
    fn pending_drives_do_not_block_saves_shutdown_or_a_deadline() {
        // 返信元を開いたままにして、応答のないドライブを実際の接続なしで再現する。
        let (reply, results) = mpsc::channel();
        let mut pending = Pending {
            places: Arc::default(),
            labels: vec![None; 2],
            results,
            deadline: Instant::now() + Duration::from_secs(5),
        };
        let (sender, edits) = mpsc::channel();
        reply.send((1, "Media (E:)".into())).unwrap();
        sender.send(42).unwrap();
        assert_eq!(pending.next_edit(&edits), Some(42));
        assert_eq!(pending.labels, [None, Some("Media (E:)".into())]);
        drop(sender);
        assert_eq!(pending.next_edit(&edits), None);
        assert!(!pending.collect_ready());
        pending.deadline = Instant::now();
        assert!(pending.collect_ready());
        drop(pending);
        assert!(reply.send((0, "Late (D:)".into())).is_err());
    }
}
