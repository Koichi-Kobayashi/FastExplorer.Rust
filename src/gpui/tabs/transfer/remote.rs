//! 別プロセスの GPUI ウィンドウと、タブ一件だけをやり取りする。
//! 受け取り側で先に一覧を列挙するため、開けない場所で既存のタブ構成は変わらない。
mod inbox;

use super::{Explorer, Page, TabUi, acknowledged, index, packet, peer::Peer};
use crate::{
    gui::model::{Action, Job},
    language::{fill, tr},
    tab_transport,
};
use gpui::{App, Context, Window, prelude::*};
use std::{
    fs::File,
    io::{self, Write},
    path::PathBuf,
    time::{Duration, Instant},
};
use windows::Win32::Foundation::{HWND, POINT};

struct Receipt {
    tab: u64,
    path: PathBuf,
    pipe: File,
}

#[derive(Default)]
pub(in crate::gui) struct Remote {
    inbox: Option<inbox::Inbox>,
    sending: bool,
    notice: Option<String>,
    sequence: u64,
    receipt: Option<Receipt>,
}

impl Remote {
    pub(super) fn hwnd(&self) -> Option<HWND> {
        self.inbox.as_ref().map(inbox::Inbox::hwnd)
    }

    pub(in crate::gui) fn sending(&self) -> bool {
        self.sending
    }

    pub(in crate::gui) fn status(&self) -> Option<&str> {
        if self.sending {
            Some(tr("転送中…"))
        } else {
            self.notice.as_deref()
        }
    }
}

struct Incoming {
    target: Peer,
    page: Page,
    tabs: TabUi,
}

// 設定画面を開いているなどの理由で受信を断ると、Windows ではパイプの
// 切断として返る。受領済みで元のタブも残した場合とは案内を分ける。
fn delivery_notice(error: Option<io::Error>) -> String {
    match error {
        None => tr("別のウィンドウに複製しました。元のタブは保持します").into(),
        // パイプの切断は Win32 と HRESULT の両形式で届く。
        // どちらの OS エラーも画面に直接出さず、アプリ独自の説明だけを残す。
        Some(error) if error.get_ref().is_none() => {
            tr("別ウィンドウへの受け渡しに失敗しました").into()
        }
        Some(error) => fill(
            "別のウィンドウに渡せませんでした（{0}）",
            tr(&error.to_string()),
        ),
    }
}

impl Explorer {
    pub(in crate::gui) fn listen_for_tabs(&mut self, hwnd: HWND, cx: &mut Context<Self>) {
        let key = cx.entity_id().as_u64() as usize;
        let Some(owner) = self.window.downcast::<Self>() else {
            return;
        };
        let task = cx.spawn(async move |this, cx| {
            while let Some((sender, token)) = inbox::next(key).await {
                let start = Instant::now();
                let Ok((bytes, selection, pipe)) = cx
                    .background_executor()
                    .spawn(async move {
                        let (bytes, pipe) = tab_transport::receive(sender, token)?;
                        let (bytes, selection) = packet::split(bytes)?;
                        io::Result::Ok((bytes, selection, pipe))
                    })
                    .await
                else {
                    continue;
                };
                let Ok(Some((mut incoming, job))) =
                    this.update(cx, |root, cx| root.prepare_incoming(&bytes, cx))
                else {
                    continue;
                };
                if let Some(job) = job {
                    let Ok(result) = cx
                        .background_executor()
                        .spawn(async move { job.run_transferred(&selection) })
                        .await
                    else {
                        continue;
                    };
                    if !result.apply(&mut incoming.page.tab) {
                        continue;
                    }
                } else if !selection.is_empty() {
                    // ホーム等には通常のファイル一覧の選択を適用できない。
                    continue;
                }
                // 送信側の待機期限を越えた遅い応答で、後からタブを増やさない。
                if start.elapsed() >= Duration::from_secs(25) {
                    continue;
                }
                let _ = owner.update(cx, |root, window, cx| {
                    let target = incoming.target;
                    if root.receiver(target.at, cx) != Some(target) {
                        return;
                    }
                    let accepted = if target.right.is_some() {
                        root.layout.right.as_ref().is_some_and(|right| {
                            right.update(cx, |pane, cx| {
                                pane.insert_incoming(incoming, pipe, window, cx)
                            })
                        })
                    } else {
                        root.insert_incoming(incoming, pipe, window, cx)
                    };
                    if accepted {
                        root.layout.right_active = target.right.is_some();
                        window.activate_window();
                        cx.notify();
                    }
                });
            }
        });
        self.remote.inbox = inbox::Inbox::install(hwnd, key, task, cx);
    }

    fn prepare_incoming(&self, bytes: &[u8], cx: &App) -> Option<(Incoming, Option<Job>)> {
        let (mut page, tabs, at) = packet::decode(bytes).ok()?;
        let target = self.receiver(at, cx)?;
        let job = if page.tab.needs_load() {
            Some(
                page.tab
                    .request(Action::Refresh)?
                    .with_folder_order(self.general.explorer_order)
                    .with_tags(&self.library.borrow()),
            )
        } else {
            None
        };
        Some((Incoming { target, page, tabs }, job))
    }

    fn insert_incoming(
        &mut self,
        incoming: Incoming,
        pipe: File,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.remote.receipt.is_some()
            || !self.accept_peer(
                &incoming.page,
                &incoming.tabs,
                false,
                incoming.target.slot,
                window,
                cx,
            )
        {
            return false;
        }
        self.remote.receipt = Some(Receipt {
            tab: self.tab().id,
            path: self.tab().path().to_owned(),
            pipe,
        });
        cx.notify();
        true
    }

    // このペインが実際に描画された次のフレームで、一度だけ応答する。
    pub(in crate::gui) fn confirm_tab_frame(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(mut receipt) = self.remote.receipt.take() {
            cx.on_next_frame(window, move |this, _, cx| {
                let tab = this.tab();
                let success = tab.id == receipt.tab
                    && !tab.loading
                    && tab.error.is_none()
                    && tab.path().as_os_str() == receipt.path.as_os_str();
                cx.background_spawn(async move {
                    let _ = receipt.pipe.write_all(&[u8::from(success)]);
                })
                .detach();
            });
        }
    }

    fn show_tab_notice(&mut self, error: Option<io::Error>, cx: &mut Context<Self>) {
        self.remote.notice = Some(delivery_notice(error));
        let sequence = self.remote.sequence;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_secs(6)).await;
            let _ = this.update(cx, |this, cx| {
                if this.remote.sequence == sequence {
                    this.remote.notice = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(in crate::gui::tabs) fn send_remote(
        &mut self,
        i: usize,
        peer: tab_transport::Peer,
        moving: bool,
        at: Option<POINT>,
        cx: &mut Context<Self>,
    ) {
        if self.any_pane_blocked(cx)
            || self.editing
            || self.dialog_open()
            || self.special.applying()
        {
            return;
        }
        let Some(source) = self.pages.get(i) else {
            return;
        };
        if source.tab.loading || (moving && !source.can_move()) {
            return;
        }
        self.remote.sequence = self.remote.sequence.wrapping_add(1);
        let bytes = match packet::encode(source, &self.tab_ui, at) {
            Ok(bytes) => bytes,
            Err(error) => return self.show_tab_notice(Some(error), cx),
        };
        let selected = self.tab().id;
        let selection = source.tab.outgoing_selection();
        let id = source.tab.id;
        let offset = source.offset_y();
        let snapshot = moving.then(|| source.isolated_pane(&self.tab_ui));
        let owner = self.window;
        self.remote.sending = true;
        self.remote.notice = None;
        cx.notify();
        let task = cx.background_spawn(async move {
            let bytes = packet::with_selection(bytes, selection)?;
            tab_transport::send(peer, &bytes)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = owner.update(cx, |_, window, cx| {
                let _ = this.update(cx, |app, cx| {
                    app.remote.sending = false;
                    cx.notify();
                    if let Err(error) = result {
                        return app.show_tab_notice(Some(error), cx);
                    }
                    let Some(saved) = snapshot else { return };
                    let Some(i) = index(&app.pages, id) else {
                        return;
                    };
                    let mut old = TabUi::new(1);
                    old.groups = saved.groups;
                    // 応答待ち中にタブの場所・表示条件・選択が変わったら、元を閉じない。
                    if !app.any_pane_blocked(cx)
                        && !app.editing
                        && !app.dialog_open()
                        && app.tab_ui.popup.is_none()
                        && app.tab().id == selected
                        && acknowledged(&app.pages[i], &app.tab_ui, &saved.pages[0], &old, offset)
                    {
                        app.finish_tab_move(i, window, cx);
                    } else {
                        app.show_tab_notice(None, cx);
                    }
                });
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Language;
    use windows::Win32::Foundation::ERROR_BROKEN_PIPE;

    #[test]
    fn receiver_closing_the_real_pipe_does_not_show_system_details() {
        let error = tab_transport::round_trip(b"tab", false, |_, _| {}).unwrap_err();
        assert_eq!(
            delivery_notice(Some(error)),
            tr("別ウィンドウへの受け渡しに失敗しました")
        );
    }

    #[test]
    fn rejected_transfer_and_changed_source_have_distinct_localized_messages() {
        for language in Language::all() {
            language.with_active(|| {
                let failure = delivery_notice(Some(io::Error::from_raw_os_error(
                    ERROR_BROKEN_PIPE.0 as i32,
                )));
                assert_eq!(failure, tr("別ウィンドウへの受け渡しに失敗しました"));
                let kept = delivery_notice(None);
                assert_eq!(
                    kept,
                    tr("別のウィンドウに複製しました。元のタブは保持します")
                );
                assert_ne!(failure, kept);
            });
        }
    }
}
