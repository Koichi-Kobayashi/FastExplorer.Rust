//! 単一項目のプロパティ。表示と変更予定の属性は分け、確認後にだけ書き込む。
use super::{Effect, Explorer, Palette, Question, Result, check_identity};
use crate::{
    dates,
    language::tr,
    property_info::{EDITABLE, Info},
};
use fast_explorer::shell;
use gpui::{Context, Div, KeyDownEvent, Stateful, Window, div, prelude::*, px, rgb, rgba};
use std::{collections::HashSet, path::PathBuf, sync::Arc};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_ARCHIVE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN,
    FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_SYSTEM,
};

const FLAGS: [(&str, u32); 4] = [
    ("読み取り専用", FILE_ATTRIBUTE_READONLY.0),
    ("隠しファイル", FILE_ATTRIBUTE_HIDDEN.0),
    ("システム", FILE_ATTRIBUTE_SYSTEM.0),
    ("アーカイブ", FILE_ATTRIBUTE_ARCHIVE.0),
];

pub(super) struct Dialog {
    path: PathBuf,
    created: u64,
    request: Arc<()>,
    data: Option<Info>,
    flags: u32,
    error: Option<String>,
    details: bool,
    confirming: bool,
}

impl Dialog {
    fn new(path: PathBuf, created: u64) -> Self {
        Self {
            path,
            created,
            request: Arc::new(()),
            data: None,
            flags: 0,
            error: None,
            details: false,
            confirming: false,
        }
    }

    fn receive(&mut self, request: &Arc<()>, result: std::io::Result<Info>) {
        if !Arc::ptr_eq(request, &self.request) {
            return;
        }
        match result {
            Ok(info) if self.created == 0 || self.created == info.times[0] => {
                self.created = info.times[0];
                self.flags = info.attributes;
                self.data = Some(info);
            }
            Ok(_) => self.error = Some("対象が変更されています。一覧を更新してください".into()),
            Err(e) => self.error = Some(format!("情報を取得できませんでした。{e}")),
        }
    }

    fn editable(&self) -> bool {
        self.data
            .is_some_and(|info| info.version.is_some() && info.parent.is_some())
    }

    fn changed(&self) -> bool {
        self.editable()
            && self
                .data
                .is_some_and(|info| (self.flags ^ info.attributes) & EDITABLE != 0)
    }

    pub(super) fn confirming(&self) -> bool {
        self.confirming
    }

    // 保存要求の1回目は差分表示に進むだけ。確認画面での Esc は編集画面に戻す。
    pub(super) fn review(&mut self, accept: bool) -> bool {
        if self.confirming == accept {
            return false;
        }
        self.confirming = accept && self.changed();
        true
    }

    pub(super) fn question(&self) -> (&'static str, String, &'static str) {
        let mut summary = self.path.display().to_string();
        if let Some(info) = self.data {
            for (label, flag) in FLAGS {
                if (info.attributes ^ self.flags) & flag != 0 {
                    let change = if self.flags & flag != 0 {
                        "オフ → オン"
                    } else {
                        "オン → オフ"
                    };
                    summary.push_str(&format!("\n{}　{change}", tr(label)));
                }
            }
        }
        summary.push_str("\n\nこの変更は元に戻す操作の対象外です。属性を保存しますか？");
        ("属性の変更", summary, "属性を保存")
    }

    pub(super) fn execute(self) -> Result {
        let info = self
            .data
            .filter(|_| self.confirming && self.changed())
            .ok_or("変更内容を確認してください")?;
        // egui 版と同じく、識別子の再照合と属性変更には同じハンドルを使う。
        info.apply(&self.path, self.flags)
            .map_err(|e| format!("属性を保存できませんでした。{e}"))?;
        Ok(self.refresh("属性を保存しました"))
    }

    fn refresh(self, note: &str) -> Effect {
        let mut folders = HashSet::new();
        if let Some(parent) = self.path.parent() {
            folders.insert(parent.to_owned());
        }
        folders.insert(self.path.clone());
        Effect::Changed {
            folders,
            record: Default::default(),
            replaced_moves: Vec::new(),
            note: note.into(),
            select: Some((self.path, false)),
        }
    }

    fn button(label: &'static str, enabled: bool, active: bool, p: Palette) -> Stateful<Div> {
        div()
            .id(label)
            .px(px(10.))
            .py(px(5.))
            .rounded_md()
            .border_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.bar))
            .when(active, |d| d.bg(rgb(p.select)).border_color(rgb(p.accent)))
            .when(enabled, |d| {
                d.cursor_pointer().hover(|s| s.bg(rgb(p.hover)))
            })
            .when(!enabled, |d| d.opacity(0.5))
            .child(tr(label))
    }

    pub(super) fn overlay(&self, p: Palette, cx: &Context<Explorer>) -> Div {
        let section = |label, details| {
            Self::button(label, true, self.details == details, p).on_click(cx.listener(
                move |this, _, _, cx| {
                    if let Some(Question::Properties(dialog)) = &mut this.ops.question {
                        dialog.details = details;
                        cx.notify();
                    }
                },
            ))
        };
        let line = |label: &'static str, value: String| {
            div()
                .flex()
                .gap(px(10.))
                .child(
                    div()
                        .w(px(102.))
                        .flex_none()
                        .text_color(rgb(p.sub))
                        .child(tr(label)),
                )
                .child(div().min_w_0().flex_1().child(value))
        };
        let mut content = div()
            .id("properties-values")
            .h(px(204.))
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(11.));
        if let Some(info) = self.data {
            if self.details {
                let clock = dates::Clock::new(dates::Format::Universal);
                for (label, time) in ["作成日時", "更新日時", "アクセス日時"]
                    .into_iter()
                    .zip(info.times)
                {
                    content = content.child(line(label, clock.text(time).replace('-', "/")));
                }
                content =
                    content.child(div().text_color(rgb(p.sub)).child(
                        "アクセス許可などの詳細は「Windows のプロパティ…」で確認できます。",
                    ));
            } else {
                let directory = info.attributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
                let kind = if directory {
                    "ファイル フォルダー".into()
                } else if let Some(ext) = self.path.extension() {
                    format!(
                        "{} {}",
                        ext.to_string_lossy().to_uppercase(),
                        tr("ファイル")
                    )
                } else {
                    tr("ファイル").to_owned()
                };
                content = content.child(line("種類", kind)).child(line(
                    "場所",
                    self.path
                        .parent()
                        .unwrap_or(&self.path)
                        .display()
                        .to_string(),
                ));
                if !directory {
                    content = content.child(line("サイズ", format!("{} バイト", info.size)));
                }
                let editable = self.editable();
                let mut flags = div().flex().flex_wrap().gap(px(6.));
                for (label, flag) in FLAGS {
                    let checked = self.flags & flag != 0;
                    flags = flags.child(
                        Self::button(label, editable, checked, p)
                            .child(if checked { " ✓" } else { "　" })
                            .when(editable, |d| {
                                d.on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(Question::Properties(dialog)) =
                                        &mut this.ops.question
                                        && dialog.editable()
                                        && !dialog.confirming
                                    {
                                        dialog.flags ^= flag;
                                        cx.notify();
                                    }
                                }))
                            }),
                    );
                }
                content = content.child(flags);
                if !editable {
                    content =
                        content.child("対象または親フォルダーを識別できないため、表示のみです。");
                }
            }
        } else {
            content = content.child(
                self.error
                    .clone()
                    .unwrap_or_else(|| tr("情報を読み込んでいます…").into()),
            );
        }
        let changed = self.changed();
        let windows =
            Self::button("Windows のプロパティ…", !changed, false, p).when(!changed, |d| {
                d.on_click(cx.listener(|this, _, window, cx| {
                    if let Some(Question::Properties(dialog)) = this.ops.question.take() {
                        this.focus_list(window, cx);
                        this.windows_properties(Some((dialog.path, dialog.created)), window, cx);
                    }
                }))
            });
        let save = Self::button("属性を保存", changed, changed, p).when(changed, |d| {
            d.on_click(cx.listener(|this, _, w, cx| this.answer(true, w, cx)))
        });
        let close = Self::button("閉じる", true, false, p)
            .on_click(cx.listener(|this, _, w, cx| this.answer(false, w, cx)));
        let body = div()
            .w(px(524.))
            .max_w_full()
            .max_h_full()
            .p(px(18.))
            .gap(px(11.))
            .flex()
            .flex_col()
            .rounded_lg()
            .border_1()
            .border_color(rgb(p.line))
            .bg(rgb(p.surface))
            .text_color(rgb(p.text))
            .child(div().text_color(rgb(p.sub)).child(tr("プロパティ")))
            .child(
                div().text_size(px(17.)).truncate().child(
                    self.path
                        .file_name()
                        .unwrap_or(self.path.as_os_str())
                        .to_string_lossy()
                        .into_owned(),
                ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(section("全般", false))
                    .child(section("詳細", true)),
            )
            .child(content)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(9.))
                    .child(windows)
                    .child(div().flex_1())
                    .child(save)
                    .child(close),
            );
        div()
            .absolute()
            .inset_0()
            .occlude()
            .bg(rgba(0x00000055))
            .flex()
            .items_center()
            .justify_center()
            .child(body)
    }
}

impl Explorer {
    // PIDL の解決だけをワーカーで行い、シートは OLE のメッセージループが続く UI で開く。
    pub(super) fn windows_properties(
        &mut self,
        one: Option<(PathBuf, u64)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let selected = super::Selection::capture(self.tab());
        let handle = window.window_handle();
        let task = cx.background_spawn(async move {
            let paths = if let Some((path, created)) = one {
                check_identity(&path, created)?;
                vec![path]
            } else {
                selected
                    .indices
                    .iter()
                    .map(|&i| selected.folder.join(&selected.entries[i].name))
                    .collect()
            };
            shell::menu::Prepared::new(&paths)
                .map(|prepared| (prepared, selected))
                .map_err(|error| error.to_string())
        });
        cx.spawn(async move |this, cx| {
            let result = match task.await {
                Ok((prepared, selection)) => {
                    let active = handle
                        .update(cx, |_, window, _| window.is_window_active())
                        .unwrap_or(false);
                    let current = this
                        .update(cx, |app, _| {
                            let tab = app.tab();
                            let same = if selection.indices.is_empty() {
                                tab.id == selection.tab
                                    && tab.path() == selection.folder
                                    && tab.selection_count() == 0
                            } else {
                                selection.unchanged(&super::Selection::capture(tab))
                            };
                            same && !tab.loading
                                && !app.ops.blocks_refresh()
                                && !app.panels.blocks_refresh()
                                && !app.packing.modal()
                        })
                        .unwrap_or(false);
                    if !active || !current {
                        return;
                    }
                    prepared
                        .show_properties()
                        .map_err(|error| error.to_string())
                }
                Err(error) => Err(error),
            };
            if let Err(error) = result {
                let _ = this.update(cx, |app, cx| {
                    app.ops.status = Some(error);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub(super) fn open_properties(&mut self, cx: &mut Context<Self>) {
        let tab = self.tab();
        let (path, created) = if tab.selection_count() == 0 {
            (tab.path().to_owned(), 0)
        } else {
            let Some(row) = tab
                .cursor
                .filter(|&i| tab.selected(i))
                .or_else(|| (0..tab.len()).find(|&i| tab.selected(i)))
            else {
                return;
            };
            let Some(entry) = tab.entry(row) else { return };
            (tab.path().join(&entry.name), entry.created)
        };
        let dialog = Dialog::new(path.clone(), created);
        let token = dialog.request.clone();
        self.ops.question = Some(Question::Properties(Box::new(dialog)));
        self.ops.confirm = false;
        cx.notify();
        let task = cx.background_spawn(async move { Info::read(&path) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(Question::Properties(dialog)) = &mut this.ops.question {
                    dialog.receive(&token, result);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn property_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(Question::Properties(dialog)) = &mut self.ops.question else {
            return false;
        };
        if dialog.confirming {
            return false;
        }
        if !event.is_held {
            match event.keystroke.key.as_str() {
                "escape" => self.answer(false, window, cx),
                "tab" | "left" | "right" => {
                    dialog.details = !dialog.details;
                    cx.notify();
                }
                "s" if event.keystroke.modifiers.control && dialog.changed() => {
                    self.answer(true, window, cx)
                }
                _ => {}
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_only() -> Info {
        Info {
            size: 4096,
            attributes: FILE_ATTRIBUTE_READONLY.0,
            times: [100, 200, 300],
            version: None,
            parent: None,
        }
    }

    #[test]
    fn stale_property_results_cannot_replace_the_current_item() {
        let mut dialog = Dialog::new("写真.jpg".into(), 100);
        dialog.receive(&Arc::new(()), Ok(read_only()));
        assert!(dialog.data.is_none());
        let token = dialog.request.clone();
        let mut replacement = read_only();
        replacement.times[0] = 101;
        dialog.receive(&token, Ok(replacement));
        assert!(dialog.data.is_none());
        assert!(dialog.error.is_some());
    }

    #[test]
    fn links_and_unverified_parents_are_display_only() {
        let mut dialog = Dialog::new("資料.txt".into(), 100);
        let token = dialog.request.clone();
        dialog.receive(&token, Ok(read_only()));
        assert_eq!(dialog.flags, FILE_ATTRIBUTE_READONLY.0);
        assert!(!dialog.editable());
        dialog.flags ^= FILE_ATTRIBUTE_SYSTEM.0;
        assert!(!dialog.changed());
        assert!(dialog.review(true));
        assert!(!dialog.confirming());
        assert!(dialog.execute().is_err());
    }

    #[test]
    fn cancelling_review_returns_to_the_form_and_preserves_edits() {
        let mut dialog = Dialog::new("メモ.txt".into(), 100);
        dialog.data = Some(read_only());
        dialog.flags = FILE_ATTRIBUTE_HIDDEN.0;
        dialog.confirming = true;
        let (_, text, _) = dialog.question();
        assert!(text.contains("メモ.txt"));
        assert!(text.contains("オン → オフ"));
        assert!(text.contains("オフ → オン"));
        assert!(dialog.review(false));
        assert!(!dialog.confirming());
        assert_eq!(dialog.flags, FILE_ATTRIBUTE_HIDDEN.0);
    }
}
