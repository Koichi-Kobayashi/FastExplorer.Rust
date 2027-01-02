//! ウィンドウごとに一つの受け口を登録する。Win32 のコールバックでは
//! 通知の番号だけを保管し、GPUI やパイプには直接触れない。
use crate::tab_transport::REQUEST;
use std::{
    cell::RefCell,
    collections::HashMap,
    future::poll_fn,
    task::{Poll, Waker},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::IsWindowVisible,
    },
};

#[derive(Default)]
struct Queue {
    request: Option<(u32, u64)>,
    waiting: Option<Waker>,
}

impl Queue {
    fn offer(&mut self, sender: u32, token: u64) -> Option<Waker> {
        // 並行要求で先着の通知を上書きしない。応答のない送り側は元タブを残す。
        if self.request.is_some() || sender == 0 || sender == std::process::id() {
            return None;
        }
        self.request = Some((sender, token));
        self.waiting.take()
    }
}

thread_local! {
    static QUEUES: RefCell<HashMap<usize, Queue>> = RefCell::new(HashMap::new());
}

unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    key: usize,
    _: usize,
) -> LRESULT {
    if msg == REQUEST && unsafe { IsWindowVisible(hwnd) }.as_bool() {
        let wake = QUEUES.with_borrow_mut(|map| map.get_mut(&key)?.offer(w.0 as u32, l.0 as u64));
        if let Some(waker) = wake {
            waker.wake();
        }
        return LRESULT(0);
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

pub(super) struct Inbox {
    hwnd: HWND,
    key: usize,
    _task: gpui::Task<()>,
}

impl Inbox {
    pub(super) fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub(super) fn install(hwnd: HWND, key: usize, task: gpui::Task<()>) -> Option<Self> {
        if !unsafe { SetWindowSubclass(hwnd, Some(callback), key, 0) }.as_bool() {
            return None;
        }
        QUEUES.with_borrow_mut(|map| map.insert(key, Queue::default()));
        Some(Self {
            hwnd,
            key,
            _task: task,
        })
    }
}

pub(super) async fn next(key: usize) -> Option<(u32, u64)> {
    poll_fn(|cx| {
        QUEUES.with_borrow_mut(|map| {
            let Some(queue) = map.get_mut(&key) else {
                return Poll::Ready(None);
            };
            if let Some(request) = queue.request.take() {
                Poll::Ready(Some(request))
            } else {
                queue.waiting = Some(cx.waker().clone());
                Poll::Pending
            }
        })
    })
    .await
}

impl Drop for Inbox {
    fn drop(&mut self) {
        unsafe {
            let _ = RemoveWindowSubclass(self.hwnd, Some(callback), self.key);
        }
        QUEUES.with_borrow_mut(|map| map.remove(&self.key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_requests_are_not_overwritten_or_shared_between_windows() {
        let mut first = Queue::default();
        let mut second = Queue::default();
        let pid = std::process::id();
        first.offer(pid, 10);
        first.offer(0, 11);
        assert!(first.request.is_none());
        let sender = if pid == 1 { 2 } else { 1 };
        first.offer(sender, 21);
        first.offer(sender, 22);
        second.offer(sender, 23);
        assert_eq!(first.request.take(), Some((sender, 21)));
        assert_eq!(second.request.take(), Some((sender, 23)));
    }
}
