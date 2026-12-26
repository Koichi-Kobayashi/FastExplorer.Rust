//! 一覧の右クリックと閉じたタブの履歴で使うWindowsのポップアップメニュー。

use crate::app::Action;
use crate::columns::{Change, Layout, title};
use fast_explorer::entries::Column;
use fast_explorer::shell::{NewItem, menu::Command};
use std::path::Path;
use windows::{
    Win32::{
        Foundation::POINT,
        UI::{
            Input::KeyboardAndMouse::GetActiveWindow,
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HMENU, MF_CHECKED,
                MF_GRAYED, MF_SEPARATOR, MF_STRING, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
                TPM_RIGHTALIGN, TPM_RIGHTBUTTON, TRACK_POPUP_MENU_FLAGS, TrackPopupMenuEx,
            },
        },
    },
    core::{HSTRING, Result},
};

pub fn cursor_position() -> Option<POINT> {
    let mut point = POINT::default();
    // Windowsが初期化済みのPOINTへ現在位置を書き込む。
    unsafe { GetCursorPos(&mut point) }.ok().map(|()| point)
}

pub enum RowCommand {
    Classic,
    OpenInNewTab,
    NewWindow,
    Shell(Command),
    Action(Action),
}

pub fn choose(point: POINT, directory: bool, single: bool) -> Result<Option<RowCommand>> {
    let mut menu = PopupMenu::new()?;
    menu.add("開く", RowCommand::Action(Action::Open))?;
    if directory {
        menu.add("新しいタブで開く", RowCommand::OpenInNewTab)?;
        menu.add("新しいウィンドウで開く", RowCommand::NewWindow)?;
    } else if single {
        menu.add(
            "アプリを指定して開く…",
            RowCommand::Shell(Command::OpenWith),
        )?;
    }
    menu.separator()?;
    menu.add("切り取り", RowCommand::Action(Action::Cut))?;
    menu.add("コピー", RowCommand::Action(Action::Copy))?;
    menu.add("パスをコピー", RowCommand::Shell(Command::CopyPaths))?;
    if single {
        menu.add("名前の変更", RowCommand::Action(Action::Rename))?;
    }
    menu.separator()?;
    menu.add("削除", RowCommand::Action(Action::Recycle))?;
    menu.separator()?;
    menu.add("プロパティ", RowCommand::Shell(Command::Properties))?;
    menu.separator()?;
    menu.add("従来のWindowsメニューを表示", RowCommand::Classic)?;
    Ok(menu.show(point, TPM_LEFTALIGN))
}

pub enum HistoryCommand {
    Restore(u64),
    Clear,
}

#[derive(Clone, Copy)]
pub enum TabCommand {
    CreateGroup,
    Assign(Option<u64>),
    ToggleLock,
    Duplicate,
    NewWindow,
    MoveWindow,
    OtherPane,
    Vertical(bool),
    Close,
    CloseBefore,
    CloseAfter,
    CloseOthers,
    Restore,
}

pub fn group(point: POINT, id: u64) -> Result<Option<crate::app::groups::GroupAction>> {
    use crate::app::groups::GroupAction::*;
    let mut menu = PopupMenu::new()?;
    menu.add("グループ名と色を編集…", Edit(id))?;
    menu.add("グループに新しいタブを追加", AddTab(id))?;
    menu.add("グループを解除", Ungroup(id))?;
    Ok(menu.show(point, TPM_LEFTALIGN))
}

pub fn tab(point: POINT, app: &crate::app::Explorer, index: usize) -> Result<Option<TabCommand>> {
    let tab = &app.tabs[index];
    let (locked, count, vertical, restore) =
        (tab.locked, app.tabs.len(), app.vertical, app.can_restore());
    use TabCommand::*;
    let mut menu = PopupMenu::new()?;
    menu.option(
        "閉じたタブを開き直す\tCtrl+Shift+T",
        Restore,
        restore,
        false,
    )?;
    menu.add(
        if locked {
            "タブのロックを解除"
        } else {
            "タブをロック"
        },
        ToggleLock,
    )?;
    menu.separator()?;
    menu.add("タブを複製", Duplicate)?;
    menu.option(
        "新しいウィンドウにタブを複製",
        NewWindow,
        !tab.loading && !app.busy,
        false,
    )?;
    menu.option(
        "反対側のペインへ移動",
        OtherPane,
        !locked && !tab.loading && !tab.filtering() && !app.busy,
        false,
    )?;
    menu.option(
        "新しいウィンドウへ移動",
        MoveWindow,
        count > 1 && !locked && !tab.loading && !app.busy,
        false,
    )?;
    menu.separator()?;
    menu.option(
        if vertical {
            "これより上のタブを閉じる"
        } else {
            "これより左のタブを閉じる"
        },
        CloseBefore,
        app.tabs[..index].iter().any(|t| !t.locked),
        false,
    )?;
    menu.option(
        if vertical {
            "これより下のタブを閉じる"
        } else {
            "これより右のタブを閉じる"
        },
        CloseAfter,
        app.tabs[index + 1..].iter().any(|t| !t.locked),
        false,
    )?;
    menu.option(
        "他のタブをすべて閉じる",
        CloseOthers,
        app.tabs.iter().any(|t| t.id != tab.id && !t.locked),
        false,
    )?;
    menu.option("タブを閉じる", Close, count > 1, false)?;
    menu.separator()?;
    menu.submenu("タブ表示方式", |child| {
        child.option("横タブ", Vertical(false), true, !vertical)?;
        child.option("縦タブ", Vertical(true), true, vertical)
    })?;
    menu.submenu("タブグループ", |child| {
        child.add("新しいグループを作成…", CreateGroup)?;
        for (&id, group) in &app.groups {
            if tab.group != Some(id) && app.group_visible(id) {
                child.add(
                    &format!("「{}」に追加", group.name.replace('&', "&&")),
                    Assign(Some(id)),
                )?;
            }
        }
        if tab.group.is_some() {
            child.add("グループから外す", Assign(None))?;
        }
        Ok(())
    })?;
    Ok(menu.show(point, TPM_LEFTALIGN))
}

pub fn columns(point: POINT, layout: Layout, key: u64) -> Result<Option<Change>> {
    let mut menu = PopupMenu::new()?;
    for column in layout.order {
        let visible = layout.visible(column);
        let mut flags = MF_STRING;
        if visible {
            flags |= MF_CHECKED;
        }
        if column == Column::Name {
            flags |= MF_GRAYED;
        }
        let label = HSTRING::from(title(column));
        // 名前列は編集と選択に必要なので、チェックを外せないようにする。
        unsafe {
            AppendMenuW(menu.handle, flags, menu.commands.len() + 1, &label)?;
        }
        menu.commands.push(Change::Show(column, !visible));
    }
    unsafe {
        AppendMenuW(menu.handle, MF_SEPARATOR, 0, None)?;
    }
    menu.add("このフォルダーの列幅を元に戻す", Change::ResetWidths(key))?;
    menu.add("表示列と順序を元に戻す", Change::ResetLayout)?;
    Ok(menu.show(point, TPM_LEFTALIGN))
}

pub fn status_path(point: POINT) -> Result<Option<()>> {
    let mut menu = PopupMenu::new()?;
    menu.add("フルパスをコピー", ())?;
    Ok(menu.show(point, TPM_LEFTALIGN))
}

pub fn background(point: POINT) -> Result<Option<Action>> {
    let mut menu = PopupMenu::new()?;
    menu.add("新しいフォルダー\tCtrl+N", Action::Create(NewItem::Folder))?;
    menu.add(
        "新しいテキスト ドキュメント\tCtrl+Shift+N",
        Action::Create(NewItem::TextFile),
    )?;
    unsafe { AppendMenuW(menu.handle, MF_SEPARATOR, 0, None)? };
    menu.add("貼り付け\tCtrl+V", Action::Paste)?;
    menu.add("現在のパスをコピー", Action::CopyPath)?;
    Ok(menu.show(point, TPM_LEFTALIGN))
}

pub fn closed_tabs<'a>(
    entries: impl Iterator<Item = (u64, &'a Path)>,
) -> Result<Option<HistoryCommand>> {
    let Some(point) = cursor_position() else {
        return Ok(None);
    };
    let mut menu = PopupMenu::new()?;
    for (index, (id, path)) in entries.enumerate() {
        let mut label = history_label(path);
        if index == 0 {
            label.push_str("\tCtrl+Shift+T");
        }
        menu.add(&label, HistoryCommand::Restore(id))?;
    }
    unsafe { AppendMenuW(menu.handle, MF_SEPARATOR, 0, None)? };
    menu.add("閉じたタブの履歴を消去", HistoryCommand::Clear)?;
    // 時計ボタンは右端にあるので、ウィンドウの内側に向かって開く。
    Ok(menu.show(point, TPM_RIGHTALIGN))
}

fn history_label(path: &Path) -> String {
    if path.as_os_str().is_empty() {
        return "ホーム".into();
    }
    // 長いパスは先頭と末尾を残す。日本語や絵文字の途中で切らないよう文字単位で数える。
    let path = path.to_string_lossy();
    let count = path.chars().count();
    let label = if count > 80 {
        let start: String = path.chars().take(24).collect();
        let end: String = path.chars().skip(count - 55).collect();
        format!("{start}…{end}")
    } else {
        path.into_owned()
    };
    // Win32のメニューでは & がアクセスキーを表すので、表示用にだけ二重にする。
    label.replace('&', "&&")
}

// メニューの番号と、選択したときに実行する操作を対応付ける。
struct PopupMenu<T> {
    handle: HMENU,
    commands: Vec<T>,
    offset: usize,
}

impl<T> PopupMenu<T> {
    fn new() -> Result<Self> {
        Ok(Self {
            handle: unsafe { CreatePopupMenu()? },
            commands: Vec::new(),
            offset: 0,
        })
    }

    fn separator(&self) -> Result<()> {
        unsafe { AppendMenuW(self.handle, MF_SEPARATOR, 0, None) }
    }

    fn add(&mut self, label: &str, command: T) -> Result<()> {
        self.option(label, command, true, false)
    }

    fn submenu(&mut self, label: &str, build: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        // 子メニューの番号も親から連番にして、どの階層の選択も同じ表で引けるようにする。
        let mut child = Self::new()?;
        child.offset = self.offset + self.commands.len();
        build(&mut child)?;
        unsafe {
            AppendMenuW(
                self.handle,
                windows::Win32::UI::WindowsAndMessaging::MF_POPUP,
                child.handle.0 as usize,
                &HSTRING::from(label),
            )?
        };
        // 追加後は親のDestroyMenuが子もまとめて解放する。
        child.handle = HMENU::default();
        self.commands.append(&mut child.commands);
        Ok(())
    }

    fn option(&mut self, label: &str, command: T, enabled: bool, checked: bool) -> Result<()> {
        let mut flags = MF_STRING;
        if !enabled {
            flags |= MF_GRAYED;
        }
        if checked {
            flags |= MF_CHECKED;
        }
        // AppendMenuWが文字列をコピーするまで、UTF-16のラベルを保持する。
        let label = HSTRING::from(label);
        unsafe {
            AppendMenuW(
                self.handle,
                flags,
                self.offset + self.commands.len() + 1,
                &label,
            )?
        };
        self.commands.push(command);
        Ok(())
    }

    fn show(mut self, point: POINT, alignment: TRACK_POPUP_MENU_FLAGS) -> Option<T> {
        // 自分のUIスレッドのウィンドウをポップアップの所有者にする。
        let owner = unsafe { GetActiveWindow() };
        if owner.is_invalid() {
            return None;
        }
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | alignment;
        // RETURNCMDを指定すると、結果は選んだ項目の番号（キャンセル時は0）になる。
        let selected =
            unsafe { TrackPopupMenuEx(self.handle, flags.0, point.x, point.y, owner, None) };
        let index = (selected.0 as usize).checked_sub(1)?;
        (index < self.commands.len()).then(|| self.commands.swap_remove(index))
    }
}

impl<T> Drop for PopupMenu<T> {
    fn drop(&mut self) {
        // 作成したメニューを、選択やキャンセルの結果にかかわらず解放する。
        if !self.handle.is_invalid() {
            let _ = unsafe { DestroyMenu(self.handle) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_label_keeps_folder_name_and_literal_ampersand() {
        let path = Path::new("📂").join("階層".repeat(50)).join("資料&写真");
        let label = history_label(&path);
        assert!(label.starts_with("📂"));
        assert!(label.contains('…'));
        assert!(label.ends_with("資料&&写真"));
    }
}
