//! Space 2回で開く仕分け。候補を表示しただけでは、移動先もファイルも変更しない。
use super::{
    Command, Explorer, Palette, Question, Result, check_identity, nested,
    transfer::{Origin, Paste},
};
use crate::language::tr;
use gpui::{
    Context, Div, KeyDownEvent, ScrollHandle, Stateful, Window, div, prelude::*, px, rgb, rgba,
};
use std::{
    io::ErrorKind,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

pub(super) struct Press {
    tab: u64,
    path: PathBuf,
    created: u64,
    at: Instant,
}

impl Press {
    fn follows(&self, first: &Self) -> bool {
        self.tab == first.tab
            && self.path == first.path
            && self.created == first.created
            && self.at.saturating_duration_since(first.at) <= Duration::from_millis(500)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Favorite,
    Documents,
    Today,
}

#[derive(Clone)]
struct Candidate {
    name: String,
    path: PathBuf,
    group: Group,
}

fn same(a: &Path, b: &Path) -> bool {
    a == b || a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

fn candidates(
    source: &Path,
    all: &[Candidate],
    available: impl Fn(&Path) -> bool,
) -> Vec<Candidate> {
    let mut choices = Vec::<Candidate>::new();
    let mut favorites = 0;
    for item in all {
        let path = &item.path;
        if (item.group == Group::Favorite && favorites >= 5)
            || !path.is_absolute()
            || source.parent().is_none_or(|parent| same(parent, path))
            || nested(source, path)
            || choices.iter().any(|choice| same(&choice.path, path))
            || (item.group != Group::Today && !available(path))
        {
            continue;
        }
        favorites += usize::from(item.group == Group::Favorite);
        choices.push(item.clone());
    }
    choices
}

pub(super) struct Dialog {
    pub(super) progress: Arc<fast_explorer::shell::TransferProgress>,
    source: Press,
    token: Arc<()>,
    pending: bool,
    choices: Vec<Candidate>,
    selected: Option<usize>,
    confirming: bool,
}

impl Dialog {
    fn selected(&self) -> Option<&Candidate> {
        self.choices.get(self.selected?)
    }

    fn update(&mut self, token: &Arc<()>, choices: Vec<Candidate>) {
        if !self.pending || self.confirming || !Arc::ptr_eq(token, &self.token) {
            return;
        }
        // オフラインの候補が外れても、選択を別の行へ付け替えない。
        self.selected = self
            .selected()
            .and_then(|old| choices.iter().position(|c| same(&old.path, &c.path)));
        self.choices = choices;
        self.pending = false;
    }

    pub(super) fn choosing(&self) -> bool {
        !self.confirming
    }

    pub(super) fn advance(&mut self) -> bool {
        if self.selected().is_none() {
            return false;
        }
        if self.confirming {
            return true;
        }
        self.confirming = true;
        false
    }

    pub(super) fn question(&self) -> (&'static str, String, &'static str) {
        let folder = self
            .selected()
            .map(|c| c.path.display().to_string())
            .unwrap_or_default();
        (
            "ファイルの仕分け",
            format!(
                "次の項目を移動しますか？\n元　{}\n先　{folder}",
                self.source.path.display()
            ),
            "移動",
        )
    }

    pub(super) fn execute(self) -> Result {
        super::transfer::check_cancel(&self.progress)?;
        let target = self
            .selected()
            .filter(|_| self.confirming)
            .ok_or("移動先を確認してください")?;
        let folder = target.path.clone();
        let today = target.group == Group::Today;
        let source = self.source.path;
        check_identity(&source, self.source.created)?;
        if today {
            // 既存の「今日だけ」がジャンクションなら、別の場所へ移動しない。
            let parent = folder.parent().ok_or("デスクトップを確認できません")?;
            let original = source.canonicalize().map_err(|e| e.to_string())?;
            let desktop = parent.canonicalize().map_err(|e| e.to_string())?;
            if nested(&original, &desktop) {
                return Err("元の項目の中に仕分けできません".into());
            }
            match std::fs::create_dir(&folder) {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    let info = folder.symlink_metadata().map_err(|e| e.to_string())?;
                    if !info.is_dir()
                        || info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
                    {
                        return Err("今日だけの移動先が通常のフォルダーではありません".into());
                    }
                }
                Err(e) => return Err(format!("仕分け先を準備できません（{e}）")),
                Ok(()) => {}
            }
        }
        Paste::prepare_with_progress(
            vec![source],
            folder,
            true,
            Origin::ConfirmedSort,
            self.progress,
        )
    }

    pub(super) fn overlay(&self, scroll: &ScrollHandle, p: Palette, cx: &Context<Explorer>) -> Div {
        let mut list = div()
            .id("sort-destinations")
            .min_h_0()
            .max_h(px(330.))
            .overflow_y_scroll()
            .track_scroll(scroll)
            .flex()
            .flex_col()
            .gap(px(4.));
        for (i, choice) in self.choices.iter().enumerate() {
            let group = match choice.group {
                Group::Favorite => "よく使うフォルダー",
                Group::Documents => "システムフォルダー",
                Group::Today => "今日だけ",
            };
            // 押下から解放の間に候補が更新されても、同じ行番号の別のパスを選択しない。
            let path: Arc<Path> = choice.path.as_path().into();
            list = list.child(
                div()
                    .id(path.clone())
                    .flex_none()
                    .flex()
                    .flex_col()
                    .rounded_md()
                    .px(px(9.))
                    .py(px(5.))
                    .cursor_pointer()
                    .when(self.selected == Some(i), |d| d.bg(rgb(p.select)))
                    .hover(|s| s.bg(rgb(p.hover)))
                    .child(
                        div()
                            .truncate()
                            .child(format!("{}　{}", tr(group), choice.name)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(rgb(p.sub))
                            .child(path.to_string_lossy().into_owned()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(Question::Sort(dialog)) = &mut this.ops.question
                            && dialog.choosing()
                        {
                            dialog.selected =
                                dialog.choices.iter().position(|c| same(&c.path, &path));
                            cx.notify();
                        }
                    })),
            );
        }
        let help = if self.pending {
            "候補を確認中…"
        } else if self.choices.is_empty() {
            "移動できる候補がありません"
        } else {
            "移動先を選択してください"
        };
        let button = |label: &'static str, accept: bool| -> Stateful<Div> {
            let enabled = !accept || self.selected().is_some();
            div()
                .id(label)
                .px(px(15.))
                .py(px(6.))
                .border_1()
                .rounded_md()
                .border_color(rgb(p.line))
                .bg(rgb(p.bar))
                .child(tr(label))
                .when(!enabled, |d| d.opacity(0.45))
                .when(enabled && accept, |d| {
                    d.bg(rgb(p.select)).border_color(rgb(p.accent))
                })
                .when(enabled, |d| {
                    d.hover(|s| s.bg(rgb(p.hover)))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.answer(accept, window, cx);
                        }))
                })
        };
        let body = div()
            .w(px(520.))
            .max_w_full()
            .max_h_full()
            .rounded_lg()
            .bg(rgb(p.surface))
            .p(px(18.))
            .border_1()
            .border_color(rgb(p.line))
            .text_color(rgb(p.text))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(div().text_size(px(17.)).child(tr("ファイルの仕分け")))
            .child(
                div()
                    .truncate()
                    .child(self.source.path.display().to_string()),
            )
            .child(div().text_color(rgb(p.sub)).child(tr(help)))
            .child(list)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(button("移動先を確認", true))
                    .child(button("キャンセル", false)),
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
    fn sort_source(&self) -> Option<Press> {
        if !self.can_operate(Command::SortFile) {
            return None;
        }
        let tab = self.tab();
        let row = tab.selected_row()?;
        let entry = tab.entry(row)?;
        Some(Press {
            tab: tab.id,
            path: tab.path().join(&entry.name),
            created: entry.created,
            at: Instant::now(),
        })
    }

    pub(super) fn sort_file_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = &event.keystroke;
        if let Some(Question::Sort(dialog)) = &mut self.ops.question
            && dialog.choosing()
        {
            match key.key.as_str() {
                "escape" => self.answer(false, window, cx),
                "enter" if !event.is_held => self.answer(true, window, cx),
                "up" | "down" if !dialog.choices.is_empty() => {
                    let last = dialog.choices.len() - 1;
                    let next = if key.key == "up" {
                        dialog.selected.map_or(last, |i| i.saturating_sub(1))
                    } else {
                        dialog.selected.map_or(0, |i| (i + 1).min(last))
                    };
                    dialog.selected = Some(next);
                    self.ops.sort_scroll.scroll_to_item(next);
                    cx.notify();
                }
                _ => {}
            }
            return true;
        }
        if self.ops.modal()
            || !self.focus.is_focused(window)
            || key.key != "space"
            || key.modifiers != Default::default()
        {
            self.ops.last_space = None;
            return false;
        }
        if !event.is_held {
            let first = self.ops.last_space.take();
            if let Some(press) = self.sort_source() {
                if first.is_some_and(|previous| press.follows(&previous)) {
                    self.operation(Command::SortFile, window, cx);
                } else {
                    self.ops.last_space = Some(press);
                }
            }
        }
        true
    }

    pub(super) fn open_sort_file(&mut self, cx: &mut Context<Self>) {
        let Some(source) = self.sort_source() else {
            return;
        };
        let mut all: Vec<_> = self
            .library
            .borrow()
            .favorites
            .iter()
            .map(|(path, name, _)| Candidate {
                name: name.clone(),
                path: path.clone(),
                group: Group::Favorite,
            })
            .collect();
        let known = |label: &str| self.places.iter().find(|p| !p.cloud && p.label == label);
        if let Some(place) = known("ドキュメント") {
            all.push(Candidate {
                name: place.label.clone(),
                path: place.path.clone(),
                group: Group::Documents,
            });
        }
        if let Some(place) = known("デスクトップ") {
            let name = format!("今日だけ ({})", crate::dates::today());
            all.push(Candidate {
                path: place.path.join(&name),
                name,
                group: Group::Today,
            });
        }
        let token = Arc::new(());
        let choices = candidates(&source.path, &all, |_| true);
        let path = source.path.clone();
        self.ops.last_space = None;
        self.ops.sort_scroll = ScrollHandle::new();
        self.ops.question = Some(Question::Sort(Box::new(Dialog {
            progress: Arc::default(),
            source,
            token: token.clone(),
            pending: true,
            choices,
            selected: None,
            confirming: false,
        })));
        cx.notify();
        // 共有ドライブの応答待ち中も、候補選択やキャンセルは可能。
        let task = cx.background_spawn(async move {
            let choices = candidates(&path, &all, |p| Arc::strong_count(&token) > 1 && p.is_dir());
            (token, choices)
        });
        cx.spawn(async move |this, cx| {
            let (token, choices) = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(Question::Sort(dialog)) = &mut this.ops.question {
                    dialog.update(&token, choices);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(at: Instant) -> Press {
        Press {
            tab: 3,
            path: r"C:\元\写真.jpg".into(),
            created: 9,
            at,
        }
    }

    fn destination(folder: &str, group: Group) -> Candidate {
        Candidate {
            name: folder.into(),
            path: folder.into(),
            group,
        }
    }

    #[test]
    fn both_presses_must_target_the_same_tab_and_item_within_half_a_second() {
        let now = Instant::now();
        let original = press(now);
        let mut second = press(now + Duration::from_millis(500));
        assert!(second.follows(&original));
        assert!(!press(now + Duration::from_millis(501)).follows(&original));
        second.tab += 1;
        assert!(!second.follows(&original));
        second.tab = original.tab;
        second.created += 1;
        assert!(!second.follows(&original));
    }

    #[test]
    fn never_proposes_parent_descendants_or_duplicate_favorites() {
        let source = Path::new(r"C:\元\写真");
        let options = [
            r"C:\元",
            r"C:\元\写真",
            r"C:\元\写真\中",
            r"C:\共有",
            r"c:\共有",
            "relative",
        ];
        let all = options.map(|p| destination(p, Group::Favorite));
        let available = candidates(source, &all, |_| true);
        assert_eq!(available.len(), 1);
        assert_eq!(available[0].path, Path::new(r"C:\共有"));
    }

    #[test]
    fn asynchronous_checks_keep_the_same_target_and_require_confirmation() {
        let source = press(Instant::now());
        let mut all = (0..6)
            .map(|n| destination(&format!(r"C:\候補{n}"), Group::Favorite))
            .collect::<Vec<_>>();
        all.push(destination(r"C:\デスクトップ\今日だけ", Group::Today));
        let token = Arc::new(());
        let choices = candidates(&source.path, &all, |_| true);
        let verified = candidates(&source.path, &all, |p| p != all[0].path);
        assert_eq!(verified.len(), 6);
        let mut dialog = Dialog {
            progress: Arc::default(),
            source,
            token: token.clone(),
            pending: true,
            choices,
            selected: None,
            confirming: false,
        };
        assert!(!dialog.advance());
        dialog.selected = Some(2);
        dialog.update(&Arc::new(()), Vec::new());
        assert!(dialog.pending);
        dialog.update(&token, verified);
        assert_eq!(dialog.selected, Some(1));
        assert_eq!(dialog.selected().unwrap().path, all[2].path);
        assert!(!dialog.advance());
        assert!(!dialog.choosing());
        assert!(dialog.advance());
    }
}
