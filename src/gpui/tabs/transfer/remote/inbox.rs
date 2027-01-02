//! ウィンドウごとに一つの受け口を登録する。Win32 のコールバックでは
//! 通知の番号、プレビュー座標、配色の変更だけを保管し、GPUI やパイプには直接触れない。
use super::super::{Explorer, guide};
use crate::tab_transport::REQUEST;
use std::{
    cell::RefCell,
    collections::HashMap,
    future::poll_fn,
    task::{Poll, Waker},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::IsWindowVisible,
    },
};

#[derive(Default)]
struct Queue {
    request: Option<(u32, u64)>,
    waiting: Option<Waker>,
    preview: Option<(usize, Option<POINT>)>,
    colors_changed: bool,
    redraw_waiting: Option<Waker>,
}

enum Redraw {
    Preview(usize, Option<POINT>),
    Colors,
}

impl Queue {
    fn redraw(&mut self) -> Option<Redraw> {
        if std::mem::take(&mut self.colors_changed) {
            Some(Redraw::Colors)
        } else {
            self.preview
                .take()
                .map(|(sender, at)| Redraw::Preview(sender, at))
        }
    }

    // 移動中は最新の座標だけを描画する。受け渡し要求とは独立に処理し、
    // ほかの窓から遅れて届いた解除通知では新しいプレビューを消さない。
    fn preview(&mut self, sender: usize, at: Option<POINT>) -> Option<Waker> {
        if sender == 0 || (at.is_none() && self.preview.is_some_and(|(owner, _)| owner != sender)) {
            return None;
        }
        self.preview = Some((sender, at));
        self.redraw_waiting.take()
    }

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
    // 明暗が変わらない配色変更も受け取る。システム通知は必ず GPUI にも渡す。
    if crate::gui::contrast::changed(msg) {
        let wake = QUEUES.with_borrow_mut(|map| {
            let queue = map.get_mut(&key)?;
            queue.colors_changed = true;
            queue.redraw_waiting.take()
        });
        if let Some(waker) = wake {
            waker.wake();
        }
    }
    if matches!(msg, REQUEST | guide::SHOW | guide::CLEAR)
        && (msg == guide::CLEAR || unsafe { IsWindowVisible(hwnd) }.as_bool())
    {
        let wake = QUEUES.with_borrow_mut(|map| {
            let queue = map.get_mut(&key)?;
            if msg == REQUEST {
                queue.offer(w.0 as u32, l.0 as u64)
            } else {
                queue.preview(w.0, (msg == guide::SHOW).then(|| guide::unpack(l)))
            }
        });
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
    _redraw: gpui::Task<()>,
}

impl Inbox {
    pub(super) fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub(super) fn install(
        hwnd: HWND,
        key: usize,
        task: gpui::Task<()>,
        cx: &mut gpui::Context<Explorer>,
    ) -> Option<Self> {
        if !unsafe { SetWindowSubclass(hwnd, Some(callback), key, 0) }.as_bool() {
            return None;
        }
        QUEUES.with_borrow_mut(|map| map.insert(key, Queue::default()));
        let redraw = cx.spawn(async move |this, cx| {
            while let Some(event) = next_redraw(key).await {
                if this
                    .update(cx, |root, cx| match event {
                        Redraw::Preview(sender, at) => root.show_tab_guide(sender, at, cx),
                        Redraw::Colors => root.workspace.update(cx, |_, cx| cx.notify()),
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Some(Self {
            hwnd,
            key,
            _task: task,
            _redraw: redraw,
        })
    }
}

async fn next_redraw(key: usize) -> Option<Redraw> {
    poll_fn(|cx| {
        QUEUES.with_borrow_mut(|map| {
            let Some(queue) = map.get_mut(&key) else {
                return Poll::Ready(None);
            };
            if let Some(event) = queue.redraw() {
                Poll::Ready(Some(event))
            } else {
                queue.redraw_waiting = Some(cx.waker().clone());
                Poll::Pending
            }
        })
    })
    .await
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
    fn system_colors_do_not_discard_pending_drag_coordinates() {
        let mut queue = Queue::default();
        queue.preview(7, Some(POINT { x: 12, y: 24 }));
        queue.colors_changed = true;
        assert!(matches!(queue.redraw(), Some(Redraw::Colors)));
        assert!(matches!(
            queue.redraw(),
            Some(Redraw::Preview(7, Some(POINT { x: 12, y: 24 })))
        ));
        assert!(queue.redraw().is_none());
    }

    #[test]
    fn latest_hover_is_independent_of_pending_tab_transfers() {
        let mut queue = Queue::default();
        let sender = std::process::id().wrapping_add(1);
        queue.offer(sender, 44);
        queue.preview(1, Some(POINT { x: 5, y: 12 }));
        let at = POINT { x: -10, y: 25 };
        queue.preview(2, Some(at));
        queue.preview(1, None);
        assert_eq!(queue.preview, Some((2, Some(at))));
        queue.preview(2, None);
        assert_eq!(queue.preview, Some((2, None)));
        assert_eq!(queue.request, Some((sender, 44)));
    }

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
