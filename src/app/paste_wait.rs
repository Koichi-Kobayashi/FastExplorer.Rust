//! フォルダーを開いた直後の Ctrl+V と、貼り付け完了時の選択を新しい入力より優先しない。
use super::*;
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;

pub(super) struct Target {
    tab: u64,
    request: Generation,
    before_paste: Option<RowState>,
}

impl Target {
    pub(super) fn new(tab: &Tab, paste: bool) -> Self {
        Self {
            tab: tab.id,
            request: tab.request,
            before_paste: paste.then(|| RowState::capture(tab)),
        }
    }

    pub(super) fn destination(
        &self,
        tab: &Tab,
        created: &Arc<HashSet<OsString>>,
        active_list: bool,
    ) -> Destination {
        if created.is_empty() || !tab.accepts_operation(self.tab, self.request) {
            return Destination::Refresh;
        }
        match &self.before_paste {
            None => Destination::Reveal(ItemChange::Transferred(created.clone())),
            Some(rows) if active_list && rows.matches(tab) => {
                Destination::Paste(created.clone(), Some(rows.clone()))
            }
            Some(_) => Destination::Refresh,
        }
    }
}

pub(super) struct Pending {
    tab: u64,
    request: Generation,
    destination: PathBuf,
    sequence: u32,
}

impl Tab {
    fn defer_paste(&mut self, sequence: u32) {
        if sequence == 0
            || !self.loading
            || !matches!(
                self.pending,
                Some(
                    Destination::Visit(_)
                        | Destination::Address(_)
                        | Destination::Step(_)
                        | Destination::BackToParent(_)
                        | Destination::Refresh
                )
            )
        {
            return;
        }
        if let Some(path) = &self.pending_path
            && path.is_absolute()
            && fast_explorer::navigation::virtual_place(path).is_none()
        {
            self.pending_paste = Some(Pending {
                tab: self.id,
                request: self.request,
                destination: path.clone(),
                sequence,
            });
        }
    }

    pub(super) fn take_pending_paste(
        &mut self,
        ticket: u64,
        result: &io::Result<Loaded>,
    ) -> Option<Pending> {
        if !self.request.accepts(ticket) {
            return None;
        }
        self.pending_paste
            .take()
            .filter(|_| result.as_ref().is_ok_and(|data| !data.address_file))
    }
}

impl Explorer {
    // ワーカーの応答を処理する前に両ペインで確認する。入力後も開始済みの転送自体は続行する。
    pub(crate) fn paste_input(&mut self, input: &egui::RawInput, frame_pressed: bool) {
        use egui::Event;
        if self.transfer_target.is_none()
            && !self.tabs.get(self.active).is_some_and(|tab| {
                tab.pending_paste.is_some()
                    || matches!(tab.pending, Some(Destination::Paste(_, Some(_))))
            })
        {
            return;
        }
        if frame_pressed
            || !input.focused
            || self.edit.is_some()
            || input.events.iter().any(|e| {
                matches!(
                    e,
                    Event::WindowFocused(false)
                        | Event::PointerButton { pressed: true, .. }
                        | Event::Key { pressed: true, .. }
                        | Event::Text(_)
                        | Event::Ime(_)
                        | Event::MouseWheel { .. }
                        | Event::Paste(_)
                )
            })
        {
            self.cancel_paste_selection();
        }
    }

    pub(super) fn cancel_paste_selection(&mut self) {
        self.transfer_target
            .take_if(|target| target.before_paste.is_some());
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.pending_paste = None;
            if let Some(Destination::Paste(_, before)) = &mut tab.pending {
                *before = None;
            }
        }
    }

    pub(super) fn wait_for_paste(&mut self) {
        if !self.busy && self.edit.is_none() && !self.modal_open() {
            // 読み込み中のUIでは、クリップボードを開かず更新番号だけを取得する。
            self.current()
                .defer_paste(unsafe { GetClipboardSequenceNumber() });
        }
    }

    pub(super) fn finish_paste(&mut self, pending: Pending, ctx: &Workers) {
        if let Some(transfer) = self.prepare_paste(pending, unsafe { GetClipboardSequenceNumber() })
        {
            self.update(Message::DropFiles(transfer), ctx);
        }
    }

    fn prepare_paste(&mut self, pending: Pending, current: u32) -> Option<Transfer> {
        let tab = &self.tabs[self.active];
        if self.busy
            || self.edit.is_some()
            || self.modal_open()
            || tab.loading
            || tab.id != pending.tab
            || tab.request != pending.request
            || tab.history.current() != Some(pending.destination.as_path())
        {
            return None;
        }
        // ワーカーでも、実際にクリップボードを開いて取得した番号を照合する。
        if current != pending.sequence {
            self.note =
                crate::language::tr("クリップボードが変更されたため、貼り付けを中止しました")
                    .into();
            return None;
        }
        Some(Transfer {
            tab_probe: None,
            items: file_drop::Items::Clipboard(Some(pending.sequence)),
            destination: pending.destination,
            effect: file_drop::Effect::Copy,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_paste_ignores_key_release_but_stops_on_new_input() {
        use egui::{Event, Key, RawInput};
        let mut app = Explorer::create(None);
        let tab = app.current();
        let path = PathBuf::from(r"C:\移動先");
        tab.loading = true;
        tab.pending_path = Some(path.clone());
        tab.pending = Some(Destination::Visit(path));
        tab.defer_paste(18);
        let key = |pressed| RawInput {
            focused: true,
            events: vec![Event::Key {
                key: Key::V,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::CTRL,
            }],
            ..Default::default()
        };
        app.paste_input(&key(false), false);
        assert!(app.current().pending_paste.is_some());
        app.paste_input(&key(true), false);
        assert!(app.current().pending_paste.is_none());
    }

    #[test]
    fn pending_paste_requires_a_committed_destination_and_matching_clipboard() {
        for (version, file) in [(17, false), (18, false), (17, true)] {
            let mut app = Explorer::create(None);
            let dest = PathBuf::from(r"C:\移動先");
            let tab = app.current();
            tab.loading = true;
            tab.pending_path = Some(dest.clone());
            tab.pending = Some(Destination::Address(dest.clone()));
            let ticket = tab.request.advance();
            tab.defer_paste(17);
            let result = Ok(Loaded {
                address_file: file,
                ..Default::default()
            });
            let paste = tab.take_pending_paste(ticket, &result);
            assert!(tab.take_pending_paste(ticket, &result).is_none());
            tab.receive(ticket, &result);
            let transfer = paste.and_then(|p| app.prepare_paste(p, version));
            if version == 17 && !file {
                let t = transfer.unwrap();
                assert_eq!(t.destination, dest);
                assert!(matches!(t.items, file_drop::Items::Clipboard(Some(17))));
            } else {
                assert!(transfer.is_none());
            }
        }
    }

    #[test]
    fn pending_paste_stays_with_one_request_and_is_dropped_on_error_or_cancel() {
        let mut app = Explorer::create(None);
        let ctx = Workers::new(egui::Context::default());
        let tab = app.current();
        let dest = PathBuf::from(r"C:\移動先");
        tab.loading = true;
        tab.pending_path = Some(dest.clone());
        tab.pending = Some(Destination::Visit(dest.clone()));
        let ticket = tab.request.advance();
        tab.defer_paste(0);
        assert!(tab.pending_paste.is_none());
        tab.defer_paste(21);
        tab.defer_paste(22);
        let failed = Err(io::Error::from(io::ErrorKind::NotFound));
        assert!(tab.take_pending_paste(ticket - 1, &failed).is_none());
        assert_eq!(tab.pending_paste.as_ref().unwrap().sequence, 22);
        assert!(tab.take_pending_paste(ticket, &failed).is_none());
        assert!(tab.pending_paste.is_none());
        tab.defer_paste(23);
        app.update(Message::Cancel, &ctx);
        assert!(app.current().pending_paste.is_none());
        app.current().defer_paste(24);
        app.tabs.push(Tab::new(1));
        app.update(Message::Switch(Some(1)), &ctx);
        assert!(app.tabs[0].pending_paste.is_none());
    }
}
