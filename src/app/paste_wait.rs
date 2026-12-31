//! フォルダーを開いた直後の Ctrl+V を、移動先が確定するまで1回だけ保留する。
use super::*;
use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;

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
