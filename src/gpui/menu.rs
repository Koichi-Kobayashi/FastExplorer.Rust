//! よく使う項目はWPF版と同じ識別子で保持し、実行可能な操作だけを先頭に移す。
use super::{Command, Explorer, Palette, Run, button, line};
use crate::archive::Mode;
use crate::preferences::menu::Item;
use fast_explorer::shell::menu::Prepared;
use gpui::{Context, Div, Window, div, prelude::*, px, rgb};
use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};

impl Run {
    pub(super) fn item(self) -> Option<Item> {
        use Command::*;
        Some(match self {
            Self::Open => Item::Open,
            Self::OpenTab => Item::OpenInNewTab,
            Self::OpenWith => Item::OpenWith,
            Self::Window => Item::OpenInNewWindow,
            Self::Tags => Item::Tag,
            Self::Terminal => Item::OpenTerminal,
            Self::File(Copy) => Item::Copy,
            Self::File(CopyPath) => Item::CopyPath,
            Self::File(Cut) => Item::Cut,
            Self::File(Paste) => Item::Paste,
            Self::File(Recycle) => Item::Delete,
            Self::File(Rename) => Item::Rename,
            Self::File(Properties) => Item::Properties,
            Self::PasteShortcut => Item::PasteShortcut,
            Self::Pin => Item::PinToSidebar,
            Self::Refresh => Item::Refresh,
            Self::Archive(Mode::Zip(_) | Mode::Seven(_)) => Item::Compress,
            Self::Archive(_) => Item::Extract,
            _ => return None,
        })
    }
}
impl Explorer {
    pub(super) fn menu_options(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let mut body = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(4.))
            .child("よく使う操作を右クリックメニューの先頭に表示");
        let favorite = self.general.menu.items().collect::<Vec<_>>();
        for (i, item) in favorite
            .iter()
            .copied()
            .chain(
                Item::ALL
                    .iter()
                    .copied()
                    .filter(|v| !favorite.contains(v) && *v != Item::PinToStart),
            )
            .enumerate()
        {
            let enabled = i < favorite.len();
            body = body.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .child(
                        line(i + 1800, item.title(), p)
                            .flex_1()
                            .when(enabled, |d| d.bg(rgb(p.select)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if enabled {
                                    this.general.menu.remove(i)
                                } else {
                                    this.general.menu.add(item)
                                }
                                this.sync_appearance(cx);
                            })),
                    )
                    .when(enabled && i > 0, |d| {
                        d.child(button(("menu-up", i), "\u{e74a}", p).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.general.menu.move_up(i);
                                this.sync_appearance(cx);
                            },
                        )))
                    }),
            );
        }
        body
    }

    pub(super) fn classic_menu(
        &mut self,
        background: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut point = POINT::default();
        // Windows の拡張メニューはスクリーン座標を使う。項目のID解決はUIスレッドで待たない。
        if unsafe { GetCursorPos(&mut point) }.is_err() {
            return;
        }
        let path = self.tab().path().to_owned();
        let id = self.tab().id;
        let targets = if background {
            Vec::new()
        } else {
            self.selected_paths()
        };
        let task = cx.background_spawn(async move {
            if background {
                Prepared::background(path.clone())
            } else {
                Prepared::new(&targets)
            }
            .map(|prepared| (prepared, path, targets))
        });
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let result = match task.await {
                Ok((prepared, base, items)) => {
                    // 他のウィンドウへ切り替えた時や選択が変わった時に古い項目のメニューを出さない。
                    let active = handle
                        .update(cx, |_, window, _| window.is_window_active())
                        .unwrap_or(false);
                    if !active
                        || !this
                            .update(cx, |app, _| {
                                app.tab().id == id
                                    && app.tab().path() == base
                                    && (background || items == app.selected_paths())
                                    && !app.ops.blocks_refresh()
                                    && !app.panels.blocks_refresh()
                                    && !app.packing.modal()
                            })
                            .unwrap_or(false)
                    {
                        return;
                    }
                    prepared.show(point)
                }
                Err(e) => Err(e),
            };
            let _ = this.update(cx, |app, cx| {
                if app.tab().id != id {
                    return;
                }
                match result {
                    Ok(true) => app.go(super::Action::Refresh, cx),
                    Ok(false) => {}
                    Err(e) => {
                        app.pages[app.active].tab.error = Some(e.to_string());
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }
}
