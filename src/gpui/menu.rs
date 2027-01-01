//! よく使う項目はWPF版と同じ識別子で保持し、実行可能な操作だけを先頭に移す。
use super::{Command, Explorer, Palette, Run, button, line};
use crate::archive::Mode;
use crate::preferences::SchemeColor as Color32;
use crate::preferences::menu::Item;
use fast_explorer::shell::menu::Prepared;
use gpui::{Context, Div, Window, div, prelude::*, px, rgb};
use std::path::{Path, PathBuf};
use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};

#[path = "../context_menu/theme.rs"]
#[expect(
    dead_code,
    reason = "GPUI は通常版のビットマップ用 theme::ink を使わない"
)]
mod theme;

// Shell が同じフォルダーに属する項目として処理できる組み合わせだけを渡す。
fn valid_target(base: &Path, items: &[PathBuf], background: bool) -> bool {
    base.is_absolute()
        && fast_explorer::navigation::virtual_place(base).is_none()
        && if background {
            items.is_empty()
        } else {
            !items.is_empty() && items.iter().all(|path| path.parent() == Some(base))
        }
}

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
    pub(super) fn menu_options(
        &self,
        menu: crate::preferences::menu::Favorites,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut body = div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(4.))
            .child(super::tr("よく使う操作"))
            .child(div().text_color(rgb(p.sub)).child(super::tr(
                "右クリックした場所で使える操作だけを表示します。",
            )));
        let favorite = menu.items().collect::<Vec<_>>();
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
                                this.edit_general(cx, |g| {
                                    if enabled {
                                        g.menu.remove(i)
                                    } else {
                                        g.menu.add(item)
                                    }
                                });
                            })),
                    )
                    .when(enabled, |d| {
                        let mut row = d;
                        for (name, icon, pos) in [
                            ("menu-up", "\u{e74a}", (i > 0).then_some(i)),
                            (
                                "menu-down",
                                "\u{e74b}",
                                (i + 1 < favorite.len()).then_some(i + 1),
                            ),
                        ] {
                            let arrow = button((name, i), icon, p);
                            row = row.child(if let Some(index) = pos {
                                arrow.on_click(cx.listener(move |this, _, _, cx| {
                                    this.edit_general(cx, |g| g.menu.move_up(index));
                                }))
                            } else {
                                arrow.opacity(0.35)
                            });
                        }
                        row
                    }),
            );
        }
        body
    }

    pub(super) fn shell_menu(
        &mut self,
        background: bool,
        palette: Option<Palette>,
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
        let listing = self.tab().listing_id();
        let focus = self.focus.clone();
        let targets = if background {
            Vec::new()
        } else {
            self.selected_paths()
        };
        if !valid_target(&path, &targets, background) {
            return;
        }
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
                    let Some(scale) = handle
                        .update(cx, |_, window, _| {
                            (window.is_window_active() && focus.is_focused(window))
                                .then(|| window.scale_factor())
                        })
                        .ok()
                        .flatten()
                    else {
                        return;
                    };
                    if !this
                        .update(cx, |app, _| {
                            app.tab().id == id
                                && app.tab().path() == base
                                && app.tab().listing_id() == listing
                                && (background || items == app.selected_paths())
                                && !app.ops.blocks_refresh()
                                && !app.panels.blocks_refresh()
                                && !app.packing.modal()
                        })
                        .unwrap_or(false)
                    {
                        return;
                    }
                    if let Some(p) = palette {
                        prepared.show_extensions(point, |owner, menu| {
                            theme::update(
                                scale,
                                [p.bar, p.select, p.line, p.text, p.sub, p.accent].map(Color32),
                            );
                            // ルート自体が Shell 所有。通常の項目だけを一時的に描画し、独自描画は拡張側に任せる。
                            theme::Skin::apply(owner, menu, Some(menu), None).ok_or_else(|| {
                                windows::core::Error::from(windows::Win32::Foundation::E_FAIL)
                            })
                        })
                    } else {
                        prepared.show(point)
                    }
                }
                Err(e) => Err(e),
            };
            let _ = this.update(cx, |app, cx| {
                if app.tab().id != id || app.tab().listing_id() != listing {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_commands_require_real_items_from_the_active_directory_or_its_background() {
        let dir = Path::new(r"C:\テスト");
        let items = [dir.join("資料😀.txt"), dir.join("ファイル")];
        assert!(valid_target(dir, &items, false));
        assert!(valid_target(dir, &[], true));
        assert!(!valid_target(dir, &[], false));
        assert!(!valid_target(dir, &items, true));
        assert!(!valid_target(
            dir,
            &[items[0].clone(), PathBuf::from(r"D:\別.txt")],
            false
        ));
        for path in [
            "",
            "tag:品質",
            fast_explorer::navigation::NETWORK,
            fast_explorer::navigation::BIN,
        ] {
            assert!(!valid_target(Path::new(path), &[], true));
        }
    }
}
