//! GPUI の編集欄は入力と選択を担当し、フォルダー探索はワーカーに任せる。
use super::{
    Explorer,
    model::Action,
    view::{Palette, glyph},
};
use crate::completion::{self, Suggestion};
use gpui::{
    Context, Div, Focusable, KeyDownEvent, MouseButton, Window, deferred, div, prelude::*, px, rgb,
};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

#[derive(Default)]
pub(super) struct Completion {
    cancelled: Arc<AtomicBool>,
    pub(super) status: Option<String>,
    rows: Vec<Suggestion>,
    index: Option<usize>,
}
impl Drop for Completion {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}
impl Completion {
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    fn cycle(&mut self, down: bool) {
        let n = self.rows.len();
        if n == 0 {
            return;
        }
        self.index = Some(match (down, self.index) {
            (true, None) => 0,
            (false, None) => n - 1,
            (true, Some(i)) => (i + 1) % n,
            (false, Some(i)) => (i + n - 1) % n,
        });
    }
}

impl Explorer {
    pub(super) fn suggest(&mut self, value: String, cx: &mut Context<Self>) {
        self.completion.clear();
        cx.notify();
        if value.trim().is_empty() {
            return;
        }
        let base = self.tab().history.current().map(PathBuf::from);
        let timer = cx.background_executor().timer(Duration::from_millis(105));
        let cancel = self.completion.cancelled.clone();
        let job = cx.background_spawn(async move {
            timer.await;
            let stopped = || cancel.load(Ordering::Relaxed);
            let rows = if stopped() {
                vec![]
            } else {
                completion::suggestions(base.as_deref(), &value, "", stopped)
            };
            (cancel, rows)
        });
        cx.spawn(async move |this, cx| {
            let (token, rows) = job.await;
            let _ = this.update(cx, |this, cx| {
                if this.editing
                    && Arc::ptr_eq(&this.completion.cancelled, &token)
                    && !this.address.read(cx).composing()
                {
                    this.completion.rows = rows;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn submit_path(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let value = self
            .completion
            .index
            .and_then(|i| self.completion.rows.get(i))
            .map_or(value, |s| s.text.as_str());
        let value = completion::unquote(value);
        let path = if value.is_empty() {
            Some(PathBuf::new())
        } else {
            completion::resolve(self.tab().history.current(), value)
        };
        let directory = value.ends_with(['\\', '/']);
        self.completion.clear();
        let Some(path) = path else {
            self.completion.status =
                Some(crate::language::tr("有効なパスを入力してください").into());
            cx.notify();
            return;
        };
        if path.as_os_str().is_empty() || fast_explorer::navigation::virtual_place(&path).is_some()
        {
            self.go(Action::Visit(path), cx);
            self.focus_list(window, cx);
            return;
        }
        // 入力し直すかフォーカスを移した場合は、列挙中でも古い応答を破棄する。
        self.completion.status = Some(crate::language::tr("読み込み中…").into());
        cx.notify();
        let id = self.tab().id;
        let token = self.completion.cancelled.clone();
        let task = cx.background_spawn(async move {
            if !directory && path.is_file() {
                Action::Reveal(path)
            } else {
                Action::Visit(path)
            }
        });
        cx.spawn(async move |this, cx| {
            let action = task.await;
            let Ok(Some((mut draft, work))) = this.update(cx, |app, cx| {
                if token.load(Ordering::Relaxed) || !app.editing || id != app.tab().id {
                    return None;
                }
                let (draft, job) = app
                    .tab()
                    .prepare_address(action, app.next_id, token.clone())?;
                if draft.id != id {
                    app.next_id += 1;
                }
                let job = job
                    .with_folder_order(app.general.explorer_order)
                    .with_tags(&app.library.borrow());
                Some((draft, cx.background_spawn(async move { job.run() })))
            }) else {
                return;
            };
            let outcome = work.await;
            let reveal = outcome.reveal;
            if !draft.apply(outcome) {
                return;
            }
            let _ = this.update_in(cx, |app, window, cx| {
                if token.load(Ordering::Relaxed)
                    || !app.editing
                    || id != app.tab().id
                    || !app.address.read(cx).focus_handle(cx).is_focused(window)
                    || app.dialog_open()
                {
                    return;
                }
                if let Some(error) = draft.error.take() {
                    app.completion.status = Some(error);
                    cx.notify();
                    return;
                }
                app.panels.clear_transient();
                draft.group = app.tab().group;
                if draft.id != id {
                    let mut page = super::Page::new(draft.id, PathBuf::new());
                    page.tab = draft;
                    app.insert_page(app.active + 1, page, cx);
                    app.focus_list(window, cx);
                } else {
                    let page = &mut app.pages[app.active];
                    page.tab = draft;
                    page.scroll = gpui::UniformListScrollHandle::new();
                    page.restore_y = 0.;
                    app.activate(app.active, window, cx);
                }
                if let Some(row) = reveal {
                    app.pages[app.active].scroll.scroll_to_item(
                        app.tab().line(row) / app.columns.items_per_row(),
                        gpui::ScrollStrategy::Nearest,
                    );
                }
                super::profile::Library::remember(
                    &mut app.library.borrow_mut().recent,
                    app.tab().path().to_owned(),
                );
            });
        })
        .detach();
    }

    fn complete_address(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.completion.rows.get(i) else {
            return;
        };
        let value = s.text.clone();
        self.address.update(cx, |field, cx| {
            field.set_text(value.clone(), cx);
            window.focus(&field.focus_handle(cx), cx);
        });
        self.completion.clear();
        cx.notify();
    }
    pub(super) fn address_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.editing
            || self.completion.rows.is_empty()
            || self.address.read(cx).composing()
            || event.keystroke.modifiers.control
            || event.keystroke.modifiers.alt
        {
            return false;
        }
        match event.keystroke.key.as_str() {
            "up" => self.completion.cycle(false),
            "down" => self.completion.cycle(true),
            "tab" => self.complete_address(self.completion.index.unwrap_or(0), window, cx),
            _ => return false,
        }
        cx.stop_propagation();
        cx.notify();
        true
    }
    pub(super) fn suggestions(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let mut menu = div()
            .flex()
            .flex_col()
            .absolute()
            .top(px(34.))
            .left_0()
            .right_0()
            .p(px(4.))
            .rounded_md()
            .bg(rgb(p.surface))
            .border_1()
            .border_color(rgb(p.line))
            .shadow_md()
            .occlude();
        for (i, choice) in self.completion.rows.iter().enumerate() {
            menu = menu.child(
                div()
                    .id(("path-suggestion", i))
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(8.))
                    .rounded_md()
                    .cursor_pointer()
                    .when(self.completion.index == Some(i), |d| d.bg(rgb(p.select)))
                    .hover(|s| s.bg(rgb(p.hover)))
                    .child(glyph(if choice.file { "\u{e7c3}" } else { "\u{e8b7}" }))
                    .child(div().truncate().child(choice.name.clone()))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, w, cx| {
                            cx.stop_propagation();
                            w.prevent_default();
                            this.complete_address(i, w, cx);
                        }),
                    ),
            );
        }
        div()
            .absolute()
            .inset_0()
            .when(!self.completion.rows.is_empty(), |d| {
                d.child(deferred(menu).priority(3))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suggestions_keep_files_distinct_and_discard_superseded_searches() -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        std::fs::create_dir(dir.path().join("資料 2"))?;
        std::fs::write(dir.path().join("資料 1.txt"), "test")?;
        let mut state = Completion::default();
        state.rows.extend(completion::suggestions(
            Some(dir.path()),
            "資料",
            "",
            || false,
        ));
        assert_eq!(state.rows.len(), 2);
        assert!(!state.rows[0].file && state.rows[1].file);
        state.cycle(false);
        assert_eq!(state.index, Some(1));
        state.cycle(true);
        assert_eq!(state.index, Some(0));
        let old = state.cancelled.clone();
        state.clear();
        assert!(old.load(Ordering::Relaxed));
        assert!(state.rows.is_empty());
        Ok(())
    }
}
