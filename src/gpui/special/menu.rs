//! 特殊一覧の操作は通常の右クリックメニューに渡さない。
//! ごみ箱は常に確認へ進み、タグ解除ではファイルやタグ定義を削除しない。
use super::*;
use gpui::{MouseDownEvent, Pixels, Point, anchored, deferred};

#[derive(Clone, Copy)]
enum Choice {
    Copy,
    Cut,
    CopyPaths,
    Unassign,
    DeleteFile(bool),
    Rename,
    Paste,
    Ask(Command),
    All,
    Refresh,
}

impl Choice {
    fn label(self) -> &'static str {
        match self {
            Self::Cut => "切り取り",
            Self::Copy => "コピー",
            Self::DeleteFile(false) => "ごみ箱に移動",
            Self::DeleteFile(true) => "完全に削除…",
            Self::Rename => "名前の変更",
            Self::Paste => "貼り付け",
            Self::Unassign => "タグを外す…",
            Self::CopyPaths => "パスをコピー",
            Self::Ask(Command::Restore) => "復元…",
            Self::Ask(Command::PermanentDelete) => "完全に削除…",
            Self::All => "すべて選択",
            Self::Refresh => "更新",
        }
    }
}

impl Special {
    fn open_menu(&mut self, row: Option<usize>, position: Point<Pixels>) {
        match row {
            Some(row) if row >= self.visible.len() => return,
            Some(row) if self.selection.rows.contains(&row) => self.selection.cursor = Some(row),
            Some(row) => self.selection.select(row, false, false),
            None => self.selection = Selection::default(),
        }
        self.menu = Some(position);
    }

    fn choices(&self) -> Vec<Choice> {
        let mut actions = Vec::new();
        if !self.selection.rows.is_empty() {
            match &self.source {
                Some(Source::Bin(_)) => actions.extend([
                    Choice::Ask(Command::Restore),
                    Choice::Ask(Command::PermanentDelete),
                ]),
                Some(Source::Tag(_)) => {
                    if self.selection.rows.len() == 1
                        && let Some(file) = self
                            .selection
                            .rows
                            .first()
                            .and_then(|&r| self.visible.get(r))
                            .and_then(|&i| self.files.get(i))
                    {
                        if file.can_rename() {
                            actions.push(Choice::Rename);
                        }
                        if file.plain_folder() {
                            actions.push(Choice::Paste);
                        }
                    }
                    actions.extend([
                        Choice::Copy,
                        Choice::Cut,
                        Choice::CopyPaths,
                        Choice::Unassign,
                        Choice::DeleteFile(false),
                        Choice::DeleteFile(true),
                    ]);
                }
                _ => {}
            }
        }
        if !self.visible.is_empty() {
            actions.push(Choice::All);
        }
        actions.push(Choice::Refresh);
        actions
    }
}

fn tag_paths(paths: &[PathBuf], targets: &[usize]) -> Option<Vec<PathBuf>> {
    if targets.is_empty() {
        return None;
    }
    targets
        .iter()
        .map(|&index| paths.get(index).filter(|path| path.is_absolute()).cloned())
        .collect()
}

#[derive(Clone, Copy)]
pub(super) enum TagClipboard {
    Copy,
    Cut,
    Paths,
}
enum Prepared {
    Files(fast_explorer::shell::Operation),
    Paths(Vec<PathBuf>),
}

fn file_operation(
    paths: Vec<PathBuf>,
    cut: bool,
) -> Result<fast_explorer::shell::Operation, String> {
    if paths.is_empty()
        || paths.iter().any(|p| {
            !crate::file_drop::file_path(p)
                || p.file_name().is_none()
                || p.symlink_metadata().is_err()
        })
    {
        return Err("選択内容を確認してください".into());
    }
    Ok(fast_explorer::shell::Operation::Clipboard(paths, cut))
}

impl Explorer {
    pub(super) fn ask_unassign(&mut self, cx: &mut Context<Self>) {
        if !self.current_special() || self.special.prompt.is_some() || self.special.applying {
            return;
        }
        let Some(target) = navigation::tag_key(self.tab().path())
            .and_then(|key| self.library.borrow().target(key))
        else {
            return;
        };
        let Some(targets) = self.special.selection.targets(&self.special.visible) else {
            return;
        };
        self.special.prompt = Some(Prompt {
            command: Request::Unassign(target),
            targets: targets.into(),
            accept: false,
        });
        cx.notify();
    }

    pub(super) fn unassign_tag(
        &mut self,
        target: crate::gui::profile::TagTarget,
        targets: &[usize],
        cx: &mut Context<Self>,
    ) {
        if !self.current_special()
            || navigation::tag_key(self.tab().path()) != Some(target.key.as_str())
        {
            return;
        }
        // 確認中に別窓で割り当て・色・名前が変わった場合、古い行番号を使わない。
        let result = target.unassign(&mut self.library.borrow_mut(), targets);
        match result {
            Ok(()) => {
                self.special.selection = Selection::default();
                self.workspace.update(cx, |_, cx| cx.notify());
            }
            Err(reason) => self.special.message = tr(reason).into(),
        }
        cx.notify();
    }

    pub(super) fn copy_tag_selection(&mut self, mode: TagClipboard, cx: &mut Context<Self>) {
        if !self.current_special() || self.special.prompt.is_some() {
            return;
        }
        let Some(Source::Tag(paths)) = &self.special.source else {
            return;
        };
        let Some(targets) = self.special.selection.targets(&self.special.visible) else {
            return;
        };
        let paths = paths.clone();
        let view = self.special.visible.clone();
        // ネットワーク上の実在確認を待つ間にタブ・選択が変わったら、書き込みを取り止める。
        let selection = self.special.selection.rows.clone();
        let job = cx.background_spawn(async move {
            let selected = tag_paths(&paths, &targets)
                .ok_or_else(|| "選択内容を確認してください".to_string())?;
            match mode {
                TagClipboard::Paths => Ok(Prepared::Paths(selected)),
                _ => {
                    file_operation(selected, matches!(mode, TagClipboard::Cut)).map(Prepared::Files)
                }
            }
        });
        cx.spawn(async move |weak, cx| {
            let operation = job.await;
            if !weak
                .update(cx, |this, _| {
                    this.special.matches_view(&view)
                        && this.special.selection.rows == selection
                        && this.current_special()
                })
                .unwrap_or(false)
            {
                return;
            }
            let result = cx
                .background_spawn(async move {
                    match operation? {
                        Prepared::Files(files) => files.run(),
                        Prepared::Paths(paths) => fast_explorer::shell::menu::Command::CopyPaths
                            .run(&paths)
                            .map_err(|err| err.to_string()),
                    }
                })
                .await;
            let _ = weak.update(cx, |this, cx| {
                if this.special.matches_view(&view) && this.current_special() {
                    this.special.message =
                        result.err().map_or_else(String::new, |e| tr(&e).to_owned());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn with_special_menu(
        &self,
        body: Stateful<Div>,
        row: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let visible = self.special.visible.clone();
        body.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, w, cx| {
                cx.stop_propagation();
                if this.special.matches_view(&visible) && this.current_special() {
                    this.focus_list(w, cx);
                    this.special.open_menu(row, event.position);
                    cx.notify();
                }
            }),
        )
    }

    pub(super) fn special_menu(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let position = self.special.menu?;
        let mut menu = div()
            .id("special-menu")
            .flex()
            .flex_col()
            .w(px(196.))
            .bg(rgb(p.bar))
            .rounded(px(6.))
            .p(px(4.))
            .gap(px(2.))
            .border_1()
            .border_color(rgb(p.line))
            .shadow_md()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.special.menu = None;
                cx.stop_propagation();
                cx.notify();
            }));
        for action in self.special.choices() {
            let visible = self.special.visible.clone();
            menu = menu.child(button(action.label(), p).on_click(cx.listener(
                move |this, _, w, cx| {
                    cx.stop_propagation();
                    if !this.special.matches_view(&visible)
                        || !this.current_special()
                        || this.special.menu != Some(position)
                    {
                        return;
                    }
                    this.special.menu = None;
                    this.focus_list(w, cx);
                    match action {
                        Choice::Copy => this.copy_tag_selection(TagClipboard::Copy, cx),
                        Choice::Cut => this.copy_tag_selection(TagClipboard::Cut, cx),
                        Choice::CopyPaths => this.copy_tag_selection(TagClipboard::Paths, cx),
                        Choice::DeleteFile(permanent) => this.delete_tag_files(permanent, w, cx),
                        Choice::Rename => this.rename_tag_file(w, cx),
                        Choice::Paste => this.paste_tag_folder(cx),
                        Choice::Unassign => this.ask_unassign(cx),
                        Choice::All => this.special.selection.all(this.special.visible.len()),
                        Choice::Refresh => this.go(Action::Refresh, cx),
                        Choice::Ask(command) => this.special.ask(command),
                    }
                    cx.notify();
                },
            )));
        }
        Some(
            deferred(anchored().position(position).snap_to_window().child(menu))
                .with_priority(2)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_clipboard_validates_every_member_and_only_cuts_on_request() -> std::io::Result<()> {
        let root = tempfile::tempdir()?;
        let a = root.path().join("a.txt");
        let b = root.path().join("図😀");
        std::fs::write(&a, b"a")?;
        assert!(file_operation(vec![a.clone(), b.clone()], true).is_err());
        std::fs::create_dir(&b)?;
        let selected = vec![b, a];
        let Ok(fast_explorer::shell::Operation::Clipboard(paths, false)) =
            file_operation(selected.clone(), false)
        else {
            panic!()
        };
        assert_eq!(paths, selected);
        assert!(matches!(
            file_operation(selected, true),
            Ok(fast_explorer::shell::Operation::Clipboard(_, true))
        ));
        Ok(())
    }

    #[test]
    fn tag_context_keeps_selected_rows_and_never_offers_bin_commands() {
        let paths = Arc::new(vec![
            PathBuf::from(r"C:\資料\図😀.txt"),
            PathBuf::from(r"D:\作業\図😀.txt"),
            PathBuf::from(r"C:\資料\他.txt"),
        ]);
        let mut view = Special {
            source: Some(Source::Tag(paths.clone())),
            visible: Arc::new(vec![1, 0, 2]),
            ..Default::default()
        };
        view.selection.select(0, false, false);
        view.selection.select(1, false, true);
        view.open_menu(Some(0), Point::default());
        assert!(matches!(
            view.choices().as_slice(),
            [
                Choice::Copy,
                Choice::Cut,
                Choice::CopyPaths,
                Choice::Unassign,
                Choice::DeleteFile(false),
                Choice::DeleteFile(true),
                Choice::All,
                Choice::Refresh
            ]
        ));
        let ids = view.selection.targets(&view.visible).unwrap();
        assert_eq!(
            tag_paths(&paths, &ids),
            Some(vec![paths[1].clone(), paths[0].clone()])
        );
        assert!(tag_paths(&paths, &[0, 4]).is_none());
        assert!(tag_paths(&[PathBuf::from("tag:品質")], &[0]).is_none());
        view.open_menu(Some(2), Point::default());
        assert_eq!(view.selection.targets(&view.visible), Some(vec![2]));
        view.open_menu(None, Point::default());
        assert!(matches!(
            view.choices().as_slice(),
            [Choice::All, Choice::Refresh]
        ));
        let _ = view.begin();
        assert!(view.menu.is_none());
    }
}
