//! 通常版のタブ受け渡し。ウィンドウメッセージとパイプの処理は GPUI 版と共通。
#[path = "transport.rs"]
mod transport;
use super::{Session, decode};
use crate::desktop::identity as window_identity;
use std::{
    cell::Cell,
    fs::File,
    io::{self, Read},
    sync::mpsc,
};
use transport::REQUEST;
pub(crate) use transport::{Peer, targets};
use windows::Win32::{
    Foundation::*,
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

// 通常の転送はこれまで通り、選択タブ番号から始まるテキスト。ドロップ時だけ
// この識別子と符号付きの画面座標を先頭に付け、全体を従来の上限内に収める。
const DROP_PREFIX: &[u8] = b"drop\0";
type Received = (Session, Option<POINT>, File);

fn encode_request(session: &Session, point: Option<POINT>) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    if let Some(point) = point {
        bytes.extend_from_slice(DROP_PREFIX);
        bytes.extend_from_slice(&point.x.to_le_bytes());
        bytes.extend_from_slice(&point.y.to_le_bytes());
    }
    session.write_to(&mut bytes)?;
    Ok(bytes)
}

pub fn send(peer: Peer, session: Session) -> io::Result<()> {
    transport::send(peer, &encode_request(&session, None)?)
}

/// 新規ウィンドウを開いてよいのは、相手がいないか、タブ欄の外だと確認できたときだけ。
/// 応答が途切れた場合は既に取り込まれた可能性があるので、別の宛先へ再送しない。
pub fn drop_at(point: POINT, session: &Session) -> io::Result<bool> {
    // 子コントロール上に離した場合も、同じ設定先で登録された最上位ウィンドウを探す。
    let hit = unsafe { WindowFromPoint(point) };
    if hit.is_invalid() {
        return Ok(false);
    }
    let root = unsafe { GetAncestor(hit, GA_ROOT) };
    let Some(peer) = targets()
        .into_iter()
        .find(|peer| peer.hwnd == root.0 as isize)
    else {
        return Ok(false);
    };
    transport::transfer(peer, &encode_request(session, Some(point))?, true)
}

fn decode_request(data: &[u8]) -> io::Result<(Session, Option<POINT>)> {
    let Some(mut rest) = data.strip_prefix(DROP_PREFIX) else {
        return Ok((decode(data)?, None));
    };
    let mut coordinate = [0; 4];
    rest.read_exact(&mut coordinate)?;
    let x = i32::from_le_bytes(coordinate);
    rest.read_exact(&mut coordinate)?;
    let y = i32::from_le_bytes(coordinate);
    Ok((decode(rest)?, Some(POINT { x, y })))
}

fn receive(sender: u32, token: u64) -> io::Result<Received> {
    let (bytes, pipe) = transport::receive(sender, token)?;
    let (session, point) = decode_request(&bytes)?;
    Ok((session, point, pipe))
}

// Win32 のコールバックから直接タブを変更しない。次の描画で一件だけ受け取る。
thread_local! { static PENDING: Cell<Option<(u32,u64)>> = const {Cell::new(None)}; }
unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if msg == REQUEST && unsafe { IsWindowVisible(hwnd) }.as_bool() {
        PENDING.set(Some((w.0 as u32, l.0 as u64)));
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
        }
        return LRESULT(0);
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

#[derive(Default)]
pub struct Inbox {
    owner: Option<HWND>,
    reading: Option<mpsc::Receiver<Received>>,
}

impl Inbox {
    pub fn poll(&mut self, hwnd: HWND, ctx: &eframe::egui::Context) -> Option<Received> {
        if self.owner.is_none()
            && unsafe { SetWindowSubclass(hwnd, Some(callback), REQUEST as usize, 0) }.as_bool()
        {
            self.owner = Some(hwnd);
        }
        if let Some(rx) = &self.reading {
            let result = rx.try_recv();
            if !matches!(result, Err(mpsc::TryRecvError::Empty)) {
                self.reading = None;
            }
            return result.ok();
        }
        let (sender, token) = PENDING.take()?;
        let (tx, rx) = mpsc::sync_channel(1);
        let ctx = ctx.clone();
        std::thread::Builder::new()
            .spawn(move || {
                if let Ok(tab) = receive(sender, token) {
                    let _ = tx.send(tab);
                }
                drop(tx);
                ctx.request_repaint();
            })
            .ok()?;
        self.reading = Some(rx);
        None
    }
}
impl Drop for Inbox {
    fn drop(&mut self) {
        if let Some(hwnd) = self.owner {
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(callback), REQUEST as usize);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn only_acknowledged_transfers_succeed() -> io::Result<()> {
        let drop = Some(POINT { x: -2345, y: -67 });
        for (point, reply, expected) in [
            (None, 1, Some(true)),
            (None, 0, None),
            (None, 2, None),
            (drop, 1, Some(true)),
            (drop, 2, Some(false)),
            (drop, 0, None),
            (drop, 3, None),
        ] {
            let session = decode("0 false true\n-\n0\tfalse\t13\t\t資料😀\n".as_bytes())?;
            let bytes = encode_request(&session, point)?;
            let result = transport::round_trip(&bytes, point.is_some(), move |bytes, mut pipe| {
                let (session, received) = decode_request(&bytes).unwrap();
                assert_eq!(session.tabs[0].filter, "資料😀");
                assert_eq!(received, point);
                pipe.write_all(&[reply]).unwrap();
            });
            assert_eq!(result.ok(), expected);
        }
        Ok(())
    }

    #[test]
    fn drop_needs_two_complete_coordinates_and_one_valid_tab() {
        let mut bytes = DROP_PREFIX.to_vec();
        bytes.extend_from_slice(&i32::MIN.to_le_bytes());
        assert!(decode_request(&bytes).is_err());
        bytes.extend_from_slice(&i32::MAX.to_le_bytes());
        assert!(decode_request(&bytes).is_err());
        bytes.extend_from_slice(b"0 false true\n-\n0\tfalse\t13\t\t\n");
        let (_, point) = decode_request(&bytes).unwrap();
        assert_eq!(point.map(|p| (p.x, p.y)), Some((i32::MIN, i32::MAX)));
        bytes.extend_from_slice(b"0\tfalse\t13\t\t\n");
        assert!(decode_request(&bytes).is_err());
    }
}
