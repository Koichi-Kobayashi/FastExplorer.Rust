//! ごみ箱では元フォルダーのファイル名を検索せず、Shellの表示名を表示順で調べる。
use super::*;
use std::os::windows::ffi::OsStrExt;
use windows::Win32::Globalization::{FIND_FROMSTART, FindStringOrdinal};

pub(crate) struct SearchScope {
    request: Arc<()>,
    explorer_order: bool,
}

impl SearchScope {
    pub(crate) fn accepts(&self, bin: &Dialog) -> bool {
        Arc::ptr_eq(&self.request, &bin.request)
            && self.explorer_order == bin.explorer_order
            && bin.searchable()
    }
}

impl Dialog {
    fn searchable(&self) -> bool {
        !self.data.rows.is_empty()
            && !self.pending()
            && !self.blocked()
            && self.drag.is_none()
            && !self.marquee.pressed()
    }

    pub(crate) fn search(
        &self,
        prefix: Vec<u16>,
        start: usize,
        skip: usize,
    ) -> Option<(SearchScope, impl FnOnce(Task) -> Option<usize> + use<>)> {
        if !self.searchable() || prefix.is_empty() {
            return None;
        }
        let data = self.data.clone();
        let order = self.order.clone();
        let explorer_order = self.explorer_order;
        let scope = SearchScope {
            request: self.request.clone(),
            explorer_order,
        };
        Some((scope, move |task: Task| {
            let mut head = Vec::with_capacity(prefix.len());
            crate::type_ahead::find_position(
                data.rows.len(),
                start,
                skip,
                || task.is_cancelled(),
                |pos| {
                    let row = &data.rows[order.row(pos, explorer_order)];
                    // 入力文字数相当のUTF-16だけを同じバッファに取り、通常一覧と同じ比較にする。
                    head.clear();
                    head.extend(row.display_name().encode_wide().take(prefix.len()));
                    head.len() == prefix.len()
                        && unsafe { FindStringOrdinal(FIND_FROMSTART, &head, &prefix, true) == 0 }
                },
            )
        }))
    }

    pub(crate) fn select_match(&mut self, position: usize) {
        if self.searchable() && position < self.data.rows.len() {
            self.select(position, false, false);
            self.reveal = self.cursor;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::type_ahead::Input;
    use std::time::{Duration, Instant};

    #[test]
    fn bin_prefix_cycles_in_display_order_and_rejects_an_obsolete_result() {
        let mut app = Explorer::create(None);
        let ctx = Workers::new(egui::Context::default());
        let mut data = Snapshot::default();
        for (n, name) in ["資料📁.txt", r"D:\文書\資料ABC.txt", "メモ.txt"]
            .into_iter()
            .enumerate()
        {
            let mut row = recycle::Row::default();
            row.name = name.into();
            row.deleted = n as u64 + 1;
            data.rows.push(row);
        }
        let mut bin = Box::<Dialog>::default();
        bin.order = Arc::new(Order::new(&data, None));
        bin.data = Arc::new(data);
        app.tabs[0].bin = Some(bin);
        let now = Instant::now();
        let type_text = |app: &mut Explorer, text: &str| {
            app.update(Message::TypeAhead(Input::Text(text.into()), now), &ctx);
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if let Some(message) = ctx.next() {
                    return message;
                }
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(1));
            }
        };
        for (text, expected) in [("資料", 1), ("資料", 0), ("📁", 0)] {
            let message = type_text(&mut app, text);
            app.update(message, &ctx);
            assert_eq!(app.tabs[0].bin.as_ref().unwrap().cursor, Some(expected));
        }
        app.update(Message::TypeAhead(Input::Reset, now), &ctx);
        let old = type_text(&mut app, "メモ");
        app.tabs[0].bin.as_mut().unwrap().request = Arc::new(());
        app.update(old, &ctx);
        assert_eq!(app.tabs[0].bin.as_ref().unwrap().cursor, Some(0));
    }
}
