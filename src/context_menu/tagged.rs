//! タグ結果の行メニュー。通常一覧と同じ描画・Shell 拡張を使い、操作対象は
//! 仮想フォルダーから組み立てず、選択時の実パスに固定する。
use super::*;
use crate::{
    app::tag_view::{Action as TagAction, Item as TaggedItem, TaggedSelection},
    tags::Tags,
};

#[derive(Clone)]
pub(crate) enum Choice {
    Action(TagAction),
    Application(associations::Selection),
    Classic,
    Refresh,
}

pub(crate) struct Menu {
    popup: PopupMenu<Choice>,
    extensions: Option<HMENU>,
    apps: Option<associations::Source>,
}

impl Menu {
    pub(crate) fn build(
        item: &TaggedItem,
        count: usize,
        common_parent: bool,
        prefs: Preferences,
        tags: &Tags,
        current: u64,
    ) -> Result<Self> {
        use Choice::Action as Act;
        use TagAction as A;
        let single = count == 1;
        // 選択数とファイル種別の判定は、実行時の再検査と共通にする。
        let commands: Vec<_> = [
            (Item::Open, A::Open),
            (Item::OpenWith, A::OpenWith),
            (Item::OpenInNewTab, A::NewTab),
            (Item::OpenInNewWindow, A::NewWindow),
            (Item::OpenTerminal, A::Terminal),
            (Item::PinToSidebar, A::Pin),
            (Item::Cut, A::Cut),
            (Item::Copy, A::Copy),
            (Item::Paste, A::Paste),
            (Item::CopyPath, A::CopyPath),
            (Item::Rename, A::Rename),
            (Item::Tag, A::Edit),
            (Item::Delete, A::Recycle),
            (Item::Properties, A::Properties),
            (Item::Properties, A::GroupProperties),
        ]
        .into_iter()
        .filter(|(_, action)| action.available(item, single))
        .map(|(kind, action)| (kind, Act(action)))
        .collect();
        let mut popup = PopupMenu::new()?;
        let mut apps = None;
        let mut extensions = None;
        frequent(&mut popup, prefs, &commands, &[], |_, _| Ok(()))?;
        for (kind, command) in commands {
            match kind {
                Item::OpenWith if item.path.extension().is_some_and(|s| !s.is_empty()) => {
                    popup.submenu(kind.title(), |sub| {
                        apps = item
                            .path
                            .extension()
                            .map(|ext| (sub.handle, ext.to_owned(), tr("その他のプログラム")));
                        sub.add(tr("別のアプリを選択…"), command)
                    })?;
                }
                Item::Cut => {
                    if A::Parent.available(item, single) {
                        popup.add(tr("上位フォルダー"), Act(A::Parent))?;
                    } else if !single {
                        popup.option(
                            &crate::language::selected_count(count),
                            Act(A::GroupProperties),
                            false,
                            false,
                        )?;
                    }
                    popup.separator()?;
                    popup.add(tr("切り取り（Ctrl+X）"), command)?;
                }
                Item::Copy => popup.add(tr("コピー（Ctrl+C）"), command)?,
                Item::Paste => popup.add(tr("貼り付け（Ctrl+V）"), command)?,
                Item::Tag => popup.add(tr("タグの割り当てを編集"), command)?,
                Item::Delete => {
                    popup.separator()?;
                    for (label, add) in [("選択項目に付ける", true), ("選択項目から外す", false)]
                    {
                        popup.submenu(tr(label), |sub| {
                            for (&id, _) in tags.ordered() {
                                sub.add(
                                    &tags.label(id).replace('&', "&&"),
                                    Act(A::Assign(id, add)),
                                )?;
                            }
                            Ok(())
                        })?;
                    }
                    popup.add(tr("新しいタグを作成…"), Act(A::Create))?;
                    popup.add(
                        &format!(
                            "{} ({})",
                            tr("選択項目から外す"),
                            tags.label(current).replace('&', "&&")
                        ),
                        Act(A::Unassign),
                    )?;
                    if common_parent {
                        extensions = Some(popup.extensions()?);
                    } else {
                        popup.option(
                            tr("Windowsのメニューは同じフォルダー内の項目で使えます"),
                            Choice::Refresh,
                            false,
                            false,
                        )?;
                    }
                    popup.separator()?;
                    popup.add(tr("ごみ箱へ（Delete）"), command)?;
                }
                _ => popup.add(kind.title(), command)?,
            }
            popup.icon(symbol::glyph(kind));
        }
        if common_parent && !prefs.hide_legacy {
            popup.separator()?;
            popup.add(tr("従来のWindowsメニューを表示"), Choice::Classic)?;
        }
        Ok(Self {
            popup,
            extensions,
            apps,
        })
    }

    pub(crate) fn show(self, point: POINT, selected: TaggedSelection) -> Result<Option<Choice>> {
        self.popup.show_extensions(
            point,
            self.extensions,
            self.apps,
            Some(Choice::Application),
            move || selected.prepare_menu(),
            Choice::Refresh,
        )
    }

    #[cfg(test)]
    pub(crate) fn commands(&self) -> &[Choice] {
        &self.popup.commands
    }

    #[cfg(test)]
    pub(crate) fn has_extensions(&self) -> bool {
        self.extensions.is_some_and(|menu| !menu.is_invalid())
    }
}
