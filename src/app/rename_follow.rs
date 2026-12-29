//! Enter で名前を確定してから一覧が更新されるまでのキー入力を、元のタブにだけ引き継ぐ。
use super::*;
use crate::keyboard::{self, Movement};

#[derive(Default)]
pub(super) struct Follow {
    pending: Option<Pending>,
    pub after_submit: Vec<Key>,
}

struct Pending {
    tab: u64,
    request: Generation,
    revision: u64,
    original: usize,
    cursor: usize,
    action: Option<Key>,
}

pub(super) struct Resume {
    tab: u64,
    name: OsString,
    directory: bool,
    moved: bool,
    action: Option<Key>,
}

impl Pending {
    fn matches(&self, tab: &Tab) -> bool {
        tab.id == self.tab
            && tab.request == self.request
            && tab.order_revision == self.revision
            && tab.single_index() == Some(self.cursor)
            && !tab.filtering()
    }
}

impl Follow {
    pub fn begin(&mut self, tab: &Tab, path: &Path) {
        self.pending = tab
            .single_index()
            .filter(|&i| tab.path(i).as_deref() == Some(path))
            .map(|index| Pending {
                tab: tab.id,
                request: tab.request,
                revision: tab.order_revision,
                original: index,
                cursor: index,
                action: None,
            });
    }

    pub fn cancel(&mut self) {
        self.pending = None;
    }

    // 名前変更成功に伴う再読み込みだけを追跡する。F5・別フォルダー移動には持ち越さない。
    pub fn reloading(&mut self, tab: &Tab, previous: Generation) {
        if let Some(pending) = &mut self.pending
            && pending.tab == tab.id
            && pending.request == previous
            && matches!(
                tab.pending,
                Some(Destination::Reveal(ItemChange::Renamed(..)))
            )
        {
            pending.request = tab.request;
        } else {
            self.cancel();
        }
    }

    pub fn before_load(&mut self, tab: &Tab, ticket: u64) -> Option<Resume> {
        let pending = self.pending.as_ref()?;
        if pending.tab != tab.id || !pending.request.accepts(ticket) {
            return None;
        }
        let pending = self.pending.take()?;
        let Some(Destination::Reveal(ItemChange::Renamed(_, name, _))) = &tab.pending else {
            return None;
        };
        let moved = pending.cursor != pending.original;
        if !pending.matches(tab) || (!moved && pending.action.is_none()) {
            return None;
        }
        let entry = tab.entries.get(pending.cursor)?;
        Some(Resume {
            tab: tab.id,
            name: if moved { &entry.name } else { name }.clone(),
            directory: entry.directory,
            moved,
            action: pending.action,
        })
    }
}

impl Explorer {
    // 描画より前にワーカーの完了通知が届くため、新しい入力をここで先に確認する。
    // IME の確定・編集欄の外クリックは、既存の編集処理にそのまま任せる。
    pub(crate) fn rename_input(&mut self, input: &mut egui::RawInput, frame_pressed: bool) {
        use egui::{Event, Key as K};
        self.rename_follow.after_submit.clear();
        let editing = self
            .edit
            .as_ref()
            .is_some_and(|edit| matches!(edit.kind, EditKind::Rename(_)));
        if !editing && self.rename_follow.pending.is_none() {
            return;
        }
        if frame_pressed
            || !input.focused
            || self.modal_open()
            || input.events.iter().any(|event| {
                matches!(
                    event,
                    Event::PointerButton { pressed: true, .. }
                        | Event::WindowFocused(false)
                        | Event::Ime(_)
                )
            })
        {
            self.rename_follow.cancel();
            return;
        }

        let mut submitted = !editing;
        input.events.retain(|event| {
            if !submitted {
                submitted = matches!(
                    event,
                    Event::Key {
                        key: K::Enter,
                        pressed: true,
                        repeat: false,
                        ..
                    }
                );
                return true;
            }
            match event {
                Event::Key {
                    key: K::Enter | K::F2 | K::ArrowUp | K::ArrowDown,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.is_none() => {
                    let Some(key) = keyboard::command(event, 1, 0) else {
                        return false; // Enter の押しっぱなしで開かない。
                    };
                    if editing {
                        self.rename_follow.after_submit.push(key);
                        false
                    } else {
                        !self.follow_rename_key(key)
                    }
                }
                Event::Key { pressed: true, .. }
                | Event::Text(_)
                | Event::MouseWheel { .. }
                | Event::Paste(_)
                | Event::Cut
                | Event::Copy => {
                    self.rename_follow.cancel();
                    self.rename_follow.after_submit.clear();
                    true
                }
                _ => true,
            }
        });
    }

    pub(super) fn follow_rename_key(&mut self, key: Key) -> bool {
        if self.rename_follow.pending.is_none() {
            return false;
        }
        let blocked = self.modal_open() || self.edit.is_some();
        let Some(pending) = &mut self.rename_follow.pending else {
            return false;
        };
        let tab = &mut self.tabs[self.active];
        if blocked || !pending.matches(tab) {
            self.rename_follow.cancel();
            return matches!(key, Key::Rename | Key::Enter);
        }
        match key {
            Key::Enter | Key::Rename => pending.action = Some(key),
            Key::Move(movement @ Movement::By(_), false) => {
                // 確定前の表示順で即座に動かし、一覧取得後は行番号ではなく名前で追いかける。
                tab.move_in_order(movement, false);
                pending.cursor = tab.cursor.unwrap_or(pending.cursor);
                pending.action = None;
            }
            _ => {
                self.rename_follow.cancel();
                return false;
            }
        }
        true
    }

    pub(super) fn resume_rename(&mut self, follow: Resume, context: &Workers) {
        if self.busy || self.modal_open() || self.edit.is_some() {
            return;
        }
        let tab = self.current();
        if tab.id != follow.tab || tab.loading || tab.error.is_some() || tab.filtering() {
            return;
        }
        let matches = |index: usize| {
            tab.entries.get(index).is_some_and(|entry| {
                entry.name == follow.name && entry.directory == follow.directory
            })
        };
        if follow.moved {
            let Some(position) = tab.order.visible.iter().position(|&i| matches(i)) else {
                return;
            };
            tab.select(tab.order.visible[position], false, false);
            tab.reveal_position = Some(position);
        } else if !tab.single_index().is_some_and(matches) {
            return;
        }
        if let Some(key) = follow.action {
            self.keyboard(key, context);
        }
    }

    // フォルダーを Enter で開いた場合だけ、読み込み完了後に先頭の行へ移す。
    pub(super) fn enter_selected(&mut self, context: &Workers) {
        let tab = &self.tabs[self.active];
        let (source, request) = (tab.id, tab.request);
        let redirect = self.redirects.get(&source).map(|tab| tab.id);
        self.action(Action::Open, context);
        let tab = &mut self.tabs[self.active];
        if tab.id == source
            && tab.request != request
            && matches!(tab.pending, Some(Destination::Visit(_)))
        {
            tab.select_first = true;
        } else if let Some(next) = self.redirects.get_mut(&source)
            && Some(next.id) != redirect
        {
            next.select_first = true;
        }
    }
}
