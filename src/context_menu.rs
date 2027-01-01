//! 一覧の右クリックと閉じたタブの履歴で使うWindowsのポップアップメニュー。

use crate::language::tr;
use eframe::egui::Color32;
mod symbol;
pub(crate) mod tagged;
pub(crate) mod theme;
use crate::app::Action;
use crate::columns::{Change, Layout, title};
use crate::preferences::{Preferences, menu::Item};
use fast_explorer::entries::{Column, Sort};
use fast_explorer::shell::{
    NewItem,
    menu::{Command, Prepared, associations, extensions},
};
use std::path::Path;
use windows::{
    Win32::{
        Foundation::POINT,
        System::{
            DataExchange::IsClipboardFormatAvailable,
            Ole::{CF_HDROP, CF_TEXT, CF_UNICODETEXT},
        },
        UI::{
            Input::KeyboardAndMouse::GetActiveWindow,
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HMENU, MF_CHECKED,
                MF_GRAYED, MF_SEPARATOR, MF_STRING, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTALIGN,
                TPM_RIGHTBUTTON, TRACK_POPUP_MENU_FLAGS, TrackPopupMenuEx,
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

#[derive(Clone)]
pub enum RowCommand {
    Application(associations::Selection),
    Archive(crate::archive::Mode),
    ArchiveOptions(crate::archive::Mode),
    Tag(TagCommand),
    Terminal,
    Pin,
    PinToStart,
    Classic,
    OpenInNewTab,
    NewWindow,
    // 右クリック前後で選択パスを取り直さず、表示前に取得した削除計画を使う。
    Recycle,
    Shell(Command),
    Properties,
    Action(Action),
}

#[derive(Clone, Copy)]
pub enum TagCommand {
    Add,
    Manage,
    Toggle(u64),
    Assign(u64, bool),
}

enum TagCounts<'a> {
    One(&'a Path),
    Many((usize, std::collections::BTreeMap<u64, usize>)),
}

impl TagCounts<'_> {
    fn label(&self, tags: &crate::tags::Tags, id: u64) -> (String, bool) {
        let label = tags.label(id).replace('&', "&&");
        match self {
            Self::One(path) => (label, tags.has(path, id)),
            Self::Many((total, counts)) => {
                let assigned = counts.get(&id).copied().unwrap_or_default();
                (
                    format!("{label} ({assigned}/{total})"),
                    *total > 0 && assigned == *total,
                )
            }
        }
    }
}

fn tag_checks<T>(
    menu: &mut PopupMenu<T>,
    tags: &crate::tags::Tags,
    selection: &TagCounts<'_>,
    toggle: impl Fn(u64) -> T,
) -> Result<()> {
    for (&id, _) in tags.ordered() {
        let (label, checked) = selection.label(tags, id);
        menu.option(&label, toggle(id), true, checked)?;
    }
    Ok(())
}

fn tag_menu<T>(
    menu: &mut PopupMenu<T>,
    tags: &crate::tags::Tags,
    selection: &TagCounts<'_>,
    wrap: fn(TagCommand) -> T,
) -> Result<()> {
    menu.submenu(tr("タグ"), |child| {
        if tags.definitions.is_empty() {
            child.option(tr("タグなし"), wrap(TagCommand::Manage), false, false)?;
        }
        tag_checks(child, tags, selection, |id| wrap(TagCommand::Toggle(id)))?;
        // 全件への反転と別に、混在状態から直接外せる従来の操作も残す。
        if matches!(selection, TagCounts::Many(_)) && !tags.definitions.is_empty() {
            child.separator()?;
            for (label, add) in [("選択項目に付ける", true), ("選択項目から外す", false)]
            {
                child.submenu(tr(label), |choice| {
                    for (&id, _) in tags.ordered() {
                        choice.add(
                            &tags.label(id).replace('&', "&&"),
                            wrap(TagCommand::Assign(id, add)),
                        )?;
                    }
                    Ok(())
                })?;
            }
        }
        child.separator()?;
        child.add(tr("新しいタグを作成…"), wrap(TagCommand::Add))?;
        child.add(tr("タグの管理…"), wrap(TagCommand::Manage))
    })?;
    menu.icon('\u{e8ec}');
    Ok(())
}

// 実行可能な操作を一度だけ組み立て、「よく使う操作」と通常の項目で共有する。
fn entries(directory: bool, single: bool) -> Vec<(Item, RowCommand)> {
    use RowCommand::{Action as Act, Shell};
    let mut items = Vec::new();
    // 複数選択で右クリックした1件だけが起動しないよう、頻用欄も同じ条件にする。
    if single {
        items.push((Item::Open, Act(Action::Open)));
    }
    if directory && single {
        items.push((Item::OpenInNewTab, RowCommand::OpenInNewTab));
        items.push((Item::OpenInNewWindow, RowCommand::NewWindow));
        items.push((Item::OpenTerminal, RowCommand::Terminal));
        items.push((Item::PinToSidebar, RowCommand::Pin));
    } else if !directory && single {
        items.push((Item::OpenWith, Shell(Command::OpenWith)));
    }
    items.extend([
        (Item::Cut, Act(Action::Cut)),
        (Item::Copy, Act(Action::Copy)),
        (Item::CopyPath, Shell(Command::CopyPaths)),
    ]);
    if single {
        items.push((Item::Rename, Act(Action::Rename)));
        items.push((Item::PinToStart, RowCommand::PinToStart));
    }
    items.push((Item::Delete, RowCommand::Recycle));
    items.push((Item::Properties, RowCommand::Properties));
    items
}

fn application_source(path: &Path) -> Option<associations::Source> {
    let extension = path.extension().filter(|ext| !ext.is_empty())?;
    Some((Vec::new(), extension.to_owned(), tr("その他のプログラム")))
}

fn open_with<T>(menu: &mut PopupMenu<T>, apps: &mut associations::Source, choose: T) -> Result<()> {
    menu.submenu(Item::OpenWith.title(), |child| {
        apps.0.push(child.handle);
        child.add(tr("別のアプリを選択…"), choose)
    })
}

fn frequent<T: Clone>(
    menu: &mut PopupMenu<T>,
    prefs: Preferences,
    items: &[(Item, T)],
    mut apps: Option<&mut associations::Source>,
    submenus: &[Item],
    submenu: impl Fn(&mut PopupMenu<T>, Item) -> Result<()>,
) -> Result<()> {
    let find = |item| items.iter().find(|(key, _)| *key == item);
    if prefs
        .menu
        .items()
        .any(|item| submenus.contains(&item) || find(item).is_some())
    {
        menu.submenu(tr("★ よく使う操作"), |child| {
            for item in prefs.menu.items() {
                if submenus.contains(&item) {
                    submenu(child, item)?;
                } else if let Some((_, cmd)) = find(item) {
                    if item == Item::OpenWith
                        && let Some(apps) = apps.as_deref_mut()
                    {
                        open_with(child, apps, cmd.clone())?;
                    } else {
                        child.add(item.title(), cmd.clone())?;
                    }
                    child.icon(symbol::glyph(item));
                }
            }
            Ok(())
        })?;
    }
    Ok(())
}

// 実際の出力名と同じ規則で候補を表記する。ファイル名中の & はアクセスキーにしない。
fn archive_label(base: &Path, extension: &str) -> String {
    let name = crate::archive::default_name(base)
        .to_string_lossy()
        .replace('&', "&&");
    crate::language::fill("{0} を作成", format_args!("{name}{extension}"))
}

// 通常欄と「よく使う操作」で同じ候補・同じ実行条件を使う。各階層は別のHMENUを所有する。
fn row_submenu(
    menu: &mut PopupMenu<RowCommand>,
    item: Item,
    tags: &crate::tags::Tags,
    archive_base: &Path,
    selection: &TagCounts<'_>,
) -> Result<()> {
    use crate::archive::Mode;
    match item {
        Item::Tag => return tag_menu(menu, tags, selection, RowCommand::Tag),
        Item::Compress => {
            menu.submenu(tr("圧縮"), |sub| {
                // WPF と同じく設定、標準のZIP、標準の7zの順。従来の即時圧縮も残す。
                sub.add(
                    tr("圧縮の設定・パスワード…"),
                    RowCommand::ArchiveOptions(Mode::Zip(3)),
                )?;
                sub.add(
                    &archive_label(archive_base, ".zip"),
                    RowCommand::Archive(Mode::Zip(3)),
                )?;
                sub.add(
                    &archive_label(archive_base, ".7z"),
                    RowCommand::Archive(Mode::Seven(5)),
                )?;
                sub.separator()?;
                sub.add(tr("ZIP（速度優先）"), RowCommand::Archive(Mode::Zip(1)))?;
                sub.add(tr("ZIP（サイズ優先）"), RowCommand::Archive(Mode::Zip(9)))
            })?;
        }
        Item::Extract => {
            menu.submenu(tr("展開"), |sub| {
                sub.option(
                    tr("ファイルを展開…\tCtrl+E"),
                    RowCommand::Archive(Mode::Choose),
                    matches!(selection, TagCounts::One(_)),
                    false,
                )?;
                sub.add(
                    tr("ここに展開（スマート）\tCtrl+Shift+E"),
                    RowCommand::Archive(Mode::Smart),
                )?;
                sub.add(tr("ここに展開"), RowCommand::Archive(Mode::Here))?;
                let stem = match selection {
                    TagCounts::One(path) => Some(*path),
                    TagCounts::Many(_) => None,
                }
                .map(crate::archive::archive_path)
                .as_deref()
                .and_then(Path::file_stem)
                .map(|s| s.to_string_lossy().replace('&', "&&"))
                .unwrap_or_else(|| "*".into());
                sub.add(
                    &crate::language::fill("{0} へ展開", stem),
                    RowCommand::Archive(Mode::Extract),
                )?;
                sub.add(
                    tr("パスワードを指定して展開…"),
                    RowCommand::ArchiveOptions(Mode::Extract),
                )
            })?;
        }
        _ => return Ok(()),
    }
    menu.icon(symbol::glyph(item));
    Ok(())
}

pub fn choose(
    point: POINT,
    directory: bool,
    can_extract: bool,
    prefs: Preferences,
    tags: &crate::tags::Tags,
    path: Option<&Path>,
    paths: crate::app::SelectedPaths,
) -> Result<Option<RowCommand>> {
    let mut menu = PopupMenu::new()?;
    let single = path.is_some();
    let items = entries(directory, single);
    let mut shell = None;
    let mut apps = path
        .filter(|_| single && !directory)
        .and_then(application_source);
    for (item, cmd) in items.iter().cloned() {
        if item == Item::OpenWith
            && let Some(apps) = &mut apps
        {
            open_with(&mut menu, apps, cmd)?;
            menu.icon(symbol::glyph(item));
            continue;
        }
        if matches!(item, Item::Cut | Item::Delete | Item::Properties) {
            menu.separator()?;
        }
        if matches!(item, Item::Delete) {
            let mut groups = vec![Item::Tag, Item::Compress];
            if !directory && can_extract {
                groups.push(Item::Extract);
            }
            let selection =
                path.map_or_else(|| TagCounts::Many(paths.tag_counts(tags)), TagCounts::One);
            let archive_base = path.unwrap_or_else(|| paths.archive_base());
            let build = |m: &mut PopupMenu<RowCommand>, item| {
                row_submenu(m, item, tags, archive_base, &selection)
            };
            for &item in &groups {
                build(&mut menu, item)?;
            }
            frequent(&mut menu, prefs, &items, apps.as_mut(), &groups, build)?;
            shell = Some(menu.extensions()?);
        }
        menu.add(item.title(), cmd)?;
        menu.icon(symbol::glyph(item));
    }
    if !prefs.hide_legacy {
        menu.separator()?;
        menu.add(tr("従来のWindowsメニューを表示"), RowCommand::Classic)?;
    }
    menu.show_extensions(
        point,
        shell,
        apps,
        Some(RowCommand::Application),
        move || Prepared::new(&paths.collect()),
        RowCommand::Action(Action::Refresh),
    )
}

pub enum HistoryCommand {
    Restore(u64),
    Clear,
}

#[derive(Clone, Copy)]
pub enum TabCommand {
    Tag(TagCommand),
    CreateGroup,
    Assign(Option<u64>),
    ToggleLock,
    Duplicate,
    NewWindow,
    MoveWindow,
    Existing(crate::window_transfer::peer::Peer, bool),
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
    menu.add(tr("グループ名と色を編集…"), Edit(id))?;
    menu.icon('\u{e70f}');
    menu.add(tr("グループに新しいタブを追加"), AddTab(id))?;
    menu.icon('\u{e710}');
    menu.add(tr("グループを反対側のペインへ移動"), OtherPane(id))?;
    menu.add(tr("グループを解除"), Ungroup(id))?;
    menu.icon('\u{e711}');
    Ok(menu.show(point, TPM_LEFTALIGN))
}

pub fn tab_strip(point: POINT, restore: bool) -> Result<Option<TabCommand>> {
    use TabCommand::*;
    let mut menu = PopupMenu::new()?;
    menu.option(
        tr("閉じたタブを開き直す\tCtrl+Shift+T"),
        Restore,
        restore,
        false,
    )?;
    menu.separator()?;
    menu.submenu(tr("タブ表示方式"), |child| {
        child.option(tr("横タブ"), Vertical(false), true, false)?;
        child.option(tr("縦タブ"), Vertical(true), true, true)
    })?;
    Ok(menu.show(point, TPM_LEFTALIGN))
}

pub fn tab(
    point: POINT,
    app: &crate::app::Explorer,
    index: usize,
    split: bool,
) -> Result<Option<TabCommand>> {
    let tab = &app.tabs[index];
    let (locked, count, vertical, restore) =
        (tab.locked, app.tabs.len(), app.vertical, app.can_restore());
    use TabCommand::*;
    let mut menu = PopupMenu::new()?;
    menu.option(
        tr("閉じたタブを開き直す\tCtrl+Shift+T"),
        Restore,
        restore,
        false,
    )?;
    menu.add(
        if locked {
            tr("タブのロックを解除")
        } else {
            tr("タブをロック")
        },
        ToggleLock,
    )?;
    menu.icon(if locked { '\u{e785}' } else { '\u{e72e}' });
    menu.separator()?;
    menu.add(tr("タブを複製"), Duplicate)?;
    menu.icon('\u{e8c8}');
    menu.option(
        tr("新しいウィンドウにタブを複製"),
        NewWindow,
        !tab.loading && !app.busy,
        false,
    )?;
    menu.icon('\u{e8a7}');
    menu.option(
        tr("反対側のペインへ移動"),
        OtherPane,
        app.can_send_to_pane(index, split),
        false,
    )?;
    menu.option(
        tr("新しいウィンドウへ移動"),
        MoveWindow,
        app.detachable(tab.id).is_some(),
        false,
    )?;
    let peers = crate::window_transfer::peer::targets();
    if !peers.is_empty() && !tab.loading && !tab.filtering() && !app.busy {
        menu.submenu(tr("開いているウィンドウへ"), |sub| {
            for peer in peers {
                sub.add(
                    &crate::language::fill("ウィンドウ #{0} に複製", peer.number),
                    Existing(peer, false),
                )?;
                sub.option(
                    &crate::language::fill("ウィンドウ #{0} に移動", peer.number),
                    Existing(peer, true),
                    app.detachable(tab.id).is_some(),
                    false,
                )?;
            }
            Ok(())
        })?;
    }
    menu.separator()?;
    menu.option(
        if vertical {
            tr("これより上のタブを閉じる")
        } else {
            tr("これより左のタブを閉じる")
        },
        CloseBefore,
        app.tabs[..index].iter().any(|t| !t.locked),
        false,
    )?;
    menu.option(
        if vertical {
            tr("これより下のタブを閉じる")
        } else {
            tr("これより右のタブを閉じる")
        },
        CloseAfter,
        app.tabs[index + 1..].iter().any(|t| !t.locked),
        false,
    )?;
    menu.option(
        tr("他のタブをすべて閉じる"),
        CloseOthers,
        app.tabs.iter().any(|t| t.id != tab.id && !t.locked),
        false,
    )?;
    menu.option(tr("タブを閉じる"), Close, count > 1 && !locked, false)?;
    menu.icon('\u{e711}');
    menu.separator()?;
    if let Some(path) = tab.history.current().filter(|_| !tab.loading) {
        tag_menu(&mut menu, &app.tags, &TagCounts::One(path), Tag)?;
    }
    menu.submenu(tr("タブ表示方式"), |child| {
        child.option(tr("横タブ"), Vertical(false), true, !vertical)?;
        child.option(tr("縦タブ"), Vertical(true), true, vertical)
    })?;
    menu.submenu(tr("タブグループ"), |child| {
        child.add(tr("新しいグループを作成…"), CreateGroup)?;
        for (&id, group) in &app.groups {
            if tab.group != Some(id) && app.group_visible(id) {
                child.add(
                    &crate::language::fill("「{0}」に追加", group.name.replace('&', "&&")),
                    Assign(Some(id)),
                )?;
            }
        }
        if tab.group.is_some() {
            child.add(tr("グループから外す"), Assign(None))?;
        }
        Ok(())
    })?;
    Ok(menu.show(point, TPM_LEFTALIGN))
}

fn grouping_menu<T>(
    menu: &mut PopupMenu<T>,
    by: crate::app::sections::By,
    wrap: impl Fn(Action) -> T,
) -> Result<()> {
    menu.submenu(tr("グループで表示"), |sub| {
        use crate::app::sections::By;
        for (key, name) in [
            (By::None, tr("なし")),
            (By::Name, tr("名前")),
            (By::Kind, tr("種類")),
            (By::Date, tr("更新日時")),
        ] {
            sub.option(name, wrap(Action::GroupBy(key)), true, by == key)?;
        }
        Ok(())
    })
}

fn layouts<T>(
    menu: &mut PopupMenu<T>,
    active: crate::view::grid::Mode,
    wrap: impl Fn(crate::view::grid::Mode) -> T,
) -> Result<()> {
    for (mode, label) in crate::view::grid::Mode::CHOICES {
        menu.option(tr(label), wrap(mode), true, mode == active)?;
    }
    Ok(())
}

fn order_menu<T>(menu: &mut PopupMenu<T>, sort: Sort, wrap: impl Fn(Action) -> T) -> Result<()> {
    menu.submenu(tr("並べ替え"), |sub| {
        for column in [
            Column::Name,
            Column::Modified,
            Column::Created,
            Column::Kind,
            Column::Size,
            Column::Tags,
        ] {
            sub.option(
                title(column),
                wrap(Action::Order(Sort { column, ..sort })),
                true,
                sort.column == column,
            )?;
        }
        sub.separator()?;
        for (descending, label) in [(false, tr("昇順")), (true, tr("降順"))] {
            sub.option(
                label,
                wrap(Action::Order(Sort { descending, ..sort })),
                true,
                descending == sort.descending,
            )?;
        }
        Ok(())
    })?;
    menu.icon('\u{e8cb}');
    Ok(())
}

pub fn view_mode(
    point: POINT,
    active: crate::view::grid::Mode,
    by: crate::app::sections::By,
    sort: Option<Sort>,
) -> Result<Option<crate::app::Message>> {
    let mut menu = PopupMenu::new()?;
    layouts(&mut menu, active, crate::app::Message::ViewMode)?;
    menu.separator()?;
    if let Some(sort) = sort {
        order_menu(&mut menu, sort, crate::app::Message::Action)?;
    }
    grouping_menu(&mut menu, by, crate::app::Message::Action)?;
    Ok(menu.show(point, TPM_LEFTALIGN))
}

pub fn columns(point: POINT, layout: Layout, key: u64, tagged: bool) -> Result<Option<Change>> {
    let mut menu = PopupMenu::new()?;
    let path = layout.tag_path;
    let after = tagged.then(|| path.anchor(layout));
    for column in layout.order {
        let visible = layout.visible(column);
        // 名前列は常に表示し、状態列は OneDrive 内でのみ切り替えられる。
        menu.option(
            title(column),
            Change::Show(column, !visible),
            column != Column::Name && layout.available(column),
            visible,
        )?;
        if after == Some(column) {
            menu.option(
                tr("フルパス"),
                Change::TagPath(crate::columns::PathChange::Visible(!path.visible)),
                true,
                path.visible,
            )?;
        }
    }
    unsafe {
        AppendMenuW(menu.handle, MF_SEPARATOR, 0, None)?;
    }
    menu.add(
        tr("このフォルダーの列幅を元に戻す"),
        Change::ResetWidths(key),
    )?;
    menu.add(tr("表示列と順序を元に戻す"), Change::ResetLayout)?;
    Ok(menu.show(point, TPM_LEFTALIGN))
}

pub fn status_path(point: POINT) -> Result<Option<()>> {
    let mut menu = PopupMenu::new()?;
    menu.add(tr("フルパスをコピー"), ())?;
    Ok(menu.show(point, TPM_LEFTALIGN))
}

#[derive(Clone, Copy)]
struct PasteOptions {
    files: bool,
    shortcut: bool,
}

impl PasteOptions {
    fn from_formats(has: impl Fn(u32) -> bool) -> Self {
        // 通常の貼り付けはファイル一覧が必要。ショートカットはコピーしたパスも使える。
        // 遅延提供されるデータの取得やパスの検証は、実行時のワーカーに任せる。
        let files = has(u32::from(CF_HDROP.0));
        Self {
            files,
            shortcut: files || has(u32::from(CF_UNICODETEXT.0)) || has(u32::from(CF_TEXT.0)),
        }
    }

    fn append(self, menu: &mut PopupMenu<Action>) -> Result<()> {
        menu.option(tr("貼り付け\tCtrl+V"), Action::Paste, self.files, false)?;
        menu.icon(symbol::glyph(Item::Paste));
        menu.option(
            Item::PasteShortcut.title(),
            Action::PasteShortcut,
            self.shortcut,
            false,
        )?;
        menu.icon(symbol::glyph(Item::PasteShortcut));
        Ok(())
    }
}

fn background_favorites(
    menu: &mut PopupMenu<Action>,
    prefs: Preferences,
    paste: PasteOptions,
) -> Result<()> {
    // WPF と同じく、通常欄では無効表示し、「よく使う操作」には使える項目だけを載せる。
    let items: Vec<_> = [
        (Item::Refresh, Action::Refresh),
        (Item::Paste, Action::Paste),
        (Item::PasteShortcut, Action::PasteShortcut),
        (Item::PinToStart, Action::PinToStart),
        (Item::CopyPath, Action::CopyPath),
        (Item::OpenTerminal, Action::Terminal),
        (Item::PinToSidebar, Action::Pin),
        (Item::Properties, Action::Properties),
    ]
    .into_iter()
    .filter(|(item, _)| match item {
        Item::Paste => paste.files,
        Item::PasteShortcut => paste.shortcut,
        _ => true,
    })
    .collect();
    frequent(menu, prefs, &items, None, &[], |_, _| Ok(()))
}

pub fn background(
    point: POINT,
    prefs: Preferences,
    folder: std::path::PathBuf,
    by: crate::app::sections::By,
    mode: crate::view::grid::Mode,
    sort: Sort,
) -> Result<Option<Action>> {
    let mut menu = PopupMenu::new()?;
    let paste =
        PasteOptions::from_formats(|format| unsafe { IsClipboardFormatAvailable(format) }.is_ok());
    menu.submenu(tr("表示"), |sub| layouts(sub, mode, Action::Layout))?;
    menu.icon('\u{e8a9}');
    order_menu(&mut menu, sort, |a| a)?;
    grouping_menu(&mut menu, by, |a| a)?;
    menu.icon('\u{e902}');
    menu.separator()?;
    menu.add(tr("最新の情報に更新\tF5"), Action::Refresh)?;
    menu.icon('\u{e72c}');
    menu.separator()?;
    menu.submenu(tr("新規作成"), |sub| {
        sub.add(tr("フォルダー\tCtrl+N"), Action::Create(NewItem::Folder))?;
        sub.icon('\u{e8f4}');
        sub.add(
            tr("テキスト ドキュメント\tCtrl+Shift+N"),
            Action::Create(NewItem::TextFile),
        )?;
        sub.icon('\u{e7c3}');
        sub.add(tr("ショートカット…"), Action::NewShortcut)?;
        sub.icon('\u{e71b}');
        Ok(())
    })?;
    menu.icon('\u{e710}');
    menu.separator()?;
    paste.append(&mut menu)?;
    menu.add(tr("現在のパスをコピー"), Action::CopyPath)?;
    menu.icon('\u{e71b}');
    menu.separator()?;
    menu.add(Item::OpenTerminal.title(), Action::Terminal)?;
    menu.icon('\u{e756}');
    menu.add(Item::PinToSidebar.title(), Action::Pin)?;
    menu.icon('\u{e718}');
    menu.add(Item::PinToStart.title(), Action::PinToStart)?;
    menu.icon(symbol::glyph(Item::PinToStart));
    menu.separator()?;
    background_favorites(&mut menu, prefs, paste)?;
    let shell = menu.extensions()?;
    menu.separator()?;
    menu.add(Item::Properties.title(), Action::Properties)?;
    menu.icon('\u{e946}');
    if !prefs.hide_legacy {
        menu.separator()?;
        menu.add(
            tr("従来のWindowsメニューを表示"),
            Action::ClassicBackground(point),
        )?;
    }
    menu.show_extensions(
        point,
        Some(shell),
        None,
        None,
        move || Prepared::background(folder),
        Action::Refresh,
    )
}

pub fn closed_tabs<'a>(
    entries: impl Iterator<Item = (u64, &'a Path)>,
) -> Result<Option<HistoryCommand>> {
    let Some(point) = cursor_position() else {
        return Ok(None);
    };
    let mut menu = PopupMenu::new()?;
    let mut entries = entries.peekable();
    let available = entries.peek().is_some();
    if !available {
        // 「＋」の右クリックでは履歴が空でもメニュー自体は表示する。
        menu.option(
            tr("閉じたタブを開き直す\tCtrl+Shift+T"),
            HistoryCommand::Restore(0),
            false,
            false,
        )?;
    }
    for (index, (id, path)) in entries.enumerate() {
        let mut label = history_label(path);
        if index == 0 {
            label.push_str("\tCtrl+Shift+T");
        }
        menu.add(&label, HistoryCommand::Restore(id))?;
    }
    unsafe { AppendMenuW(menu.handle, MF_SEPARATOR, 0, None)? };
    menu.option(
        tr("閉じたタブの履歴を消去"),
        HistoryCommand::Clear,
        available,
        false,
    )?;
    Ok(menu.show(point, TPM_RIGHTALIGN))
}

fn history_label(path: &Path) -> String {
    if path.as_os_str().is_empty() {
        return tr("ホーム").into();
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
    images: Vec<symbol::Bitmap>,
    handle: HMENU,
    commands: Vec<T>,
    offset: usize,
}

impl<T> PopupMenu<T> {
    fn new() -> Result<Self> {
        Ok(Self {
            handle: unsafe { CreatePopupMenu()? },
            images: Vec::new(),
            commands: Vec::new(),
            offset: 0,
        })
    }

    fn icon(&mut self, glyph: char) {
        if let Some(image) = symbol::Bitmap::attach(self.handle, glyph) {
            self.images.push(image);
        }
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
        self.images.append(&mut child.images);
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

    fn extensions(&mut self) -> Result<HMENU> {
        let mut child = HMENU::default();
        self.submenu("Shell extensions", |sub| {
            child = sub.handle;
            unsafe { AppendMenuW(child, MF_GRAYED, 0, &HSTRING::from(tr("準備中…"))) }
        })?;
        Ok(child)
    }

    fn show_extensions(
        mut self,
        point: POINT,
        child: Option<HMENU>,
        apps: Option<associations::Source>,
        application: Option<fn(associations::Selection) -> T>,
        prepare: impl FnOnce() -> Result<Prepared> + Send + 'static,
        refresh: T,
    ) -> Result<Option<T>> {
        let Some(child) = child.filter(|_| self.commands.len() < extensions::FIRST as usize) else {
            return Ok(self.show(point, TPM_LEFTALIGN));
        };
        // trackが親と子をまとめて解放する。Dropで二度解放しないようにハンドルを渡す。
        let root = std::mem::take(&mut self.handle);
        let associations = apps.as_ref().map(|a| a.0.clone());
        let decorate = |owner| theme::Skin::apply(owner, root, Some(child), associations);
        Ok(
            match unsafe {
                extensions::track(
                    root,
                    child,
                    apps,
                    point,
                    application.is_none(),
                    prepare,
                    decorate,
                )?
            } {
                extensions::Choice::Application(key) => application.map(|wrap| wrap(key)),
                extensions::Choice::Invoked => Some(refresh),
                extensions::Choice::BuiltIn(i) if i < self.commands.len() => {
                    Some(self.commands.swap_remove(i))
                }
                _ => None,
            },
        )
    }

    fn show(mut self, point: POINT, alignment: TRACK_POPUP_MENU_FLAGS) -> Option<T> {
        // 自分のUIスレッドのウィンドウをポップアップの所有者にする。
        let owner = unsafe { GetActiveWindow() };
        if owner.is_invalid() {
            return None;
        }
        let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON | alignment;
        let _skin = theme::Skin::apply(owner, self.handle, None, None);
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
    use windows::Win32::UI::WindowsAndMessaging::{GetMenuState, GetSubMenu, MF_BYPOSITION};

    #[test]
    fn archive_menu_preserves_default_names_shortcuts_and_single_selection_rules() -> Result<()> {
        use crate::archive::Mode;
        let file = Path::new(r"C:\和&文\会議📁.txt");
        let parent = file.parent().unwrap();
        let tags = crate::tags::Tags::default();
        for lang in crate::language::Language::all() {
            lang.with_active(|| {
                let named = archive_label(file, ".zip");
                assert!(named.contains("会議📁.txt.zip"));
                assert!(archive_label(parent, ".7z").contains("和&&文.7z"));
                assert!(archive_label(Path::new(r"C:\"), ".zip").contains("Archive.zip"));
                if lang != crate::language::Language::default() {
                    assert_ne!(tr("{0} を作成"), "{0} を作成");
                }
            });
        }
        for single in [true, false] {
            let mut menu = PopupMenu::new()?;
            let selection = if single {
                TagCounts::One(file)
            } else {
                TagCounts::Many((2, Default::default()))
            };
            for item in [Item::Compress, Item::Extract] {
                row_submenu(
                    &mut menu,
                    item,
                    &tags,
                    if single { file } else { parent },
                    &selection,
                )?;
            }
            assert!(matches!(
                menu.commands.as_slice(),
                [
                    RowCommand::ArchiveOptions(Mode::Zip(3)),
                    RowCommand::Archive(Mode::Zip(3)),
                    RowCommand::Archive(Mode::Seven(5)),
                    RowCommand::Archive(Mode::Zip(1)),
                    RowCommand::Archive(Mode::Zip(9)),
                    RowCommand::Archive(Mode::Choose),
                    RowCommand::Archive(Mode::Smart),
                    RowCommand::Archive(Mode::Here),
                    RowCommand::Archive(Mode::Extract),
                    RowCommand::ArchiveOptions(Mode::Extract),
                ]
            ));
            let extract = unsafe { GetSubMenu(menu.handle, 1) };
            let state = unsafe { GetMenuState(extract, 0, MF_BYPOSITION) };
            assert_ne!(state, u32::MAX);
            assert_eq!(state & MF_GRAYED.0 == 0, single);
        }
        Ok(())
    }

    #[test]
    fn background_paste_and_favorites_use_the_same_mock_clipboard_formats() -> Result<()> {
        // 形式だけを差し替える。メニューは生成して状態を調べるだけで、画面には出さない。
        for (formats, normal, shortcut) in [
            (vec![], false, false),
            (vec![CF_UNICODETEXT], false, true),
            (vec![CF_TEXT], false, true),
            (vec![CF_HDROP], true, true),
            (vec![CF_UNICODETEXT, CF_HDROP], true, true),
        ] {
            let paste = PasteOptions::from_formats(|format| {
                formats.iter().any(|f| u32::from(f.0) == format)
            });
            let mut menu = PopupMenu::new()?;
            paste.append(&mut menu)?;
            for (index, enabled) in [(0, normal), (1, shortcut)] {
                let flags = unsafe { GetMenuState(menu.handle, index, MF_BYPOSITION) };
                assert_ne!(flags, u32::MAX);
                assert_eq!(flags & MF_GRAYED.0 == 0, enabled);
            }
            let mut prefs = Preferences::default();
            prefs.menu.add(Item::PasteShortcut);
            prefs.menu.add(Item::Paste);
            background_favorites(&mut menu, prefs, paste)?;
            assert_eq!(
                !unsafe { GetSubMenu(menu.handle, 2) }.is_invalid(),
                shortcut
            );
            match (normal, shortcut) {
                (true, true) => assert!(matches!(
                    &menu.commands[2..],
                    [Action::PasteShortcut, Action::Paste]
                )),
                (false, true) => assert!(matches!(&menu.commands[2..], [Action::PasteShortcut])),
                _ => assert!(menu.commands[2..].is_empty()),
            }
        }
        Ok(())
    }

    #[test]
    fn clipboard_without_files_keeps_non_paste_favorites() -> Result<()> {
        let paste = PasteOptions::from_formats(|_| false);
        let mut prefs = Preferences::default();
        prefs.menu.add(Item::Paste);
        prefs.menu.add(Item::Refresh);
        prefs.menu.add(Item::PasteShortcut);
        let mut menu = PopupMenu::new()?;
        background_favorites(&mut menu, prefs, paste)?;
        assert!(matches!(menu.commands.as_slice(), [Action::Refresh]));
        Ok(())
    }

    #[test]
    fn delete_and_favorite_use_the_prepared_row_command() -> Result<()> {
        let mut prefs = Preferences::default();
        prefs.menu.add(Item::Delete);
        for directory in [true, false] {
            for single in [true, false] {
                let items = entries(directory, single);
                assert!(matches!(
                    items.iter().find(|(item, _)| *item == Item::Delete),
                    Some((_, RowCommand::Recycle))
                ));
                let mut menu = PopupMenu::new()?;
                frequent(&mut menu, prefs, &items, None, &[], |_, _| unreachable!())?;
                assert!(matches!(menu.commands.as_slice(), [RowCommand::Recycle]));
            }
        }
        Ok(())
    }

    #[test]
    fn tag_menu_reports_all_some_none_and_keeps_explicit_removal() -> std::io::Result<()> {
        use crate::tags::{Edit, Tag, sqlite};
        use windows::Win32::UI::WindowsAndMessaging::GetMenuItemID;
        let temp = tempfile::tempdir()?;
        let tags = sqlite::save(
            temp.path(),
            Edit::Add(
                Tag {
                    name: "A&B".into(),
                    ..Default::default()
                },
                None,
            ),
        )?;
        let id = tags.id_for_key("A&B").unwrap();
        // 新規DBには初期タグもある。対象の表示位置と実際のコマンド番号を照合する。
        let pos = tags.ordered().position(|(&key, _)| key == id).unwrap();
        for amount in 0..=2 {
            let coverage = TagCounts::Many((2, [(id, amount)].into()));
            let mut menu = PopupMenu::new().unwrap();
            tag_menu(&mut menu, &tags, &coverage, |value| value).unwrap();
            let child = unsafe { GetSubMenu(menu.handle, 0) };
            let state = unsafe { GetMenuState(child, pos as u32, MF_BYPOSITION) };
            assert_eq!(state & MF_CHECKED.0 != 0, amount == 2);
            assert_eq!(coverage.label(&tags, id).0, format!("A&&B ({amount}/2)"));
            let command = unsafe { GetMenuItemID(child, pos as i32) } as usize;
            assert!(matches!(menu.commands[command - 1], TagCommand::Toggle(key) if key == id));
            assert!(
                menu.commands
                    .iter()
                    .any(|entry| matches!(entry, TagCommand::Assign(key, false) if *key == id))
            );
        }
        let mut menu = PopupMenu::new().unwrap();
        tag_menu(
            &mut menu,
            &Default::default(),
            &TagCounts::One(temp.path()),
            |value| value,
        )
        .unwrap();
        let child = unsafe { GetSubMenu(menu.handle, 0) };
        assert_ne!(
            unsafe { GetMenuState(child, 0, MF_BYPOSITION) } & MF_GRAYED.0,
            0
        );
        Ok(())
    }

    #[test]
    fn toolbar_and_background_share_layout_and_order_including_checked_direction() -> Result<()> {
        use crate::{app::Message, view::grid::Mode};
        let mut toolbar = PopupMenu::new()?;
        let mut background = PopupMenu::new()?;
        let sort = Sort {
            column: Column::Created,
            descending: true,
        };
        layouts(&mut toolbar, Mode::Content, Message::ViewMode)?;
        layouts(&mut background, Mode::Content, Action::Layout)?;
        order_menu(&mut toolbar, sort, Message::Action)?;
        order_menu(&mut background, sort, |a| a)?;
        let count = Mode::CHOICES.len();
        assert_eq!(count, 7);
        assert_eq!(toolbar.commands.len(), count + 8);
        assert_eq!(toolbar.commands.len(), background.commands.len());
        for (a, b) in toolbar.commands.iter().zip(&background.commands) {
            match (a, b) {
                (Message::ViewMode(left), Action::Layout(right)) => assert_eq!(left, right),
                (Message::Action(Action::Order(left)), Action::Order(right)) => {
                    assert_eq!(left, right)
                }
                _ => panic!("表示と並べ替えの候補が異なります"),
            }
        }
        for parent in [toolbar.handle, background.handle] {
            let order = unsafe { GetSubMenu(parent, count as i32) };
            for pos in 0..9 {
                let flags = unsafe { GetMenuState(order, pos, MF_BYPOSITION) };
                assert_eq!(flags & MF_CHECKED.0 != 0, matches!(pos, 2 | 8));
            }
        }
        Ok(())
    }

    #[test]
    fn frequent_open_with_creates_two_independent_submenus_for_one_extension() -> Result<()> {
        let mut prefs = Preferences::default();
        prefs.menu.add(Item::OpenWith);
        let mut menu = PopupMenu::new()?;
        let mut source = application_source(Path::new("確認.txt")).unwrap();
        assert!(application_source(Path::new("README")).is_none());
        open_with(&mut menu, &mut source, RowCommand::Shell(Command::OpenWith))?;
        frequent(
            &mut menu,
            prefs,
            &entries(false, true),
            Some(&mut source),
            &[],
            |_, _| unreachable!(),
        )?;
        assert_eq!(source.1, "txt");
        assert_eq!(source.0.len(), 2);
        assert_ne!(source.0[0], source.0[1]);
        unsafe {
            assert_eq!(GetSubMenu(menu.handle, 0), source.0[0]);
            assert_eq!(GetSubMenu(GetSubMenu(menu.handle, 1), 0), source.0[1]);
        }
        assert!(matches!(
            menu.commands.as_slice(),
            [
                RowCommand::Shell(Command::OpenWith),
                RowCommand::Shell(Command::OpenWith)
            ]
        ));
        Ok(())
    }

    #[test]
    fn frequent_open_never_launches_a_single_item_in_a_multi_selection() -> Result<()> {
        let mut prefs = Preferences::default();
        prefs.menu.add(Item::Open);
        for directory in [true, false] {
            let mut menu = PopupMenu::new()?;
            frequent(
                &mut menu,
                prefs,
                &entries(directory, false),
                None,
                &[],
                |_, _| unreachable!(),
            )?;
            assert!(
                !menu
                    .commands
                    .iter()
                    .any(|c| matches!(c, RowCommand::Action(Action::Open)))
            );
        }
        Ok(())
    }

    #[test]
    fn menu_only_offers_valid_actions_for_the_selection() {
        for directory in [true, false] {
            for single in [true, false] {
                let items = entries(directory, single);
                let has = |item| items.iter().any(|(key, _)| *key == item);
                assert_eq!(has(Item::Open), single);
                assert_eq!(has(Item::Rename), single);
                assert_eq!(has(Item::PinToStart), single);
                assert_eq!(has(Item::OpenWith), single && !directory);
                assert_eq!(has(Item::OpenTerminal), single && directory);
                assert!(has(Item::CopyPath));
            }
        }
    }

    #[test]
    fn history_label_keeps_folder_name_and_literal_ampersand() {
        let path = Path::new("📂").join("階層".repeat(50)).join("資料&写真");
        let label = history_label(&path);
        assert!(label.starts_with("📂"));
        assert!(label.contains('…'));
        assert!(label.ends_with("資料&&写真"));
    }
}
