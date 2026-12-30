//! 片側の描画中には反対側の今の行位置がまだ分からない。
//! 両側を描いた後で押下元と受け側の判定を突き合わせる。
use super::*;
use crate::view::{Screen, scroll_at_edge};

pub(super) struct Outgoing {
    pub press: Press,
    pub pos: Pos2,
    pub modifiers: egui::Modifiers,
    pub released: bool,
}

pub(super) struct Landing {
    pos: Pos2,
    tab: u64,
    revision: u64,
    body: Rect,
    target: Target,
}

impl Landing {
    pub(super) fn capture(ui: &Ui, app: &Explorer, areas: &Areas<'_>) -> Option<Self> {
        let pos = ui.input(|i| {
            if i.pointer.primary_down() {
                i.pointer.latest_pos()
            } else if i.pointer.primary_released() {
                i.events.iter().rev().find_map(|event| match event {
                    Event::PointerButton {
                        button: PointerButton::Primary,
                        pressed: false,
                        pos,
                        ..
                    } => Some(*pos),
                    _ => None,
                })
            } else {
                None
            }
        })?;
        let tab = &app.tabs[app.active];
        let body = areas.body(tab);
        if !body.contains(pos) {
            return None;
        }
        Some(Self {
            pos,
            tab: tab.id,
            revision: tab.order_revision,
            body,
            target: areas.target(app, pos)?,
        })
    }
}

impl Screen {
    // 返す操作は受け側に一度だけ送る。ドラッグ元の選択・操作履歴を書き換えない。
    pub(crate) fn transfer_files(
        &mut self,
        ui: &Ui,
        from: &Explorer,
        target: &Screen,
        to: &mut Explorer,
    ) -> Option<Message> {
        let Outgoing {
            press,
            pos,
            modifiers,
            released,
        } = self.file_drag.outgoing.take()?;
        let mut feedback = std::mem::take(&mut self.file_drag.feedback);
        if !ui.is_enabled()
            || from.busy
            || to.busy
            || from.edit.is_some()
            || to.edit.is_some()
            || from.modal_open()
            || to.modal_open()
            || self.external.is_some()
            || target.external.is_some()
        {
            return None;
        }
        let source = from.tabs.iter().find(|t| {
            t.id == press.tab && t.order_revision == press.revision && !t.loading && !t.filtering()
        })?;
        let tab = Areas::tab_target(to, &target.tabs.areas, pos);
        let destination = if let Some(tab) = &tab {
            tab
        } else {
            let landing = target.file_drag.landing.as_ref()?;
            let active = &mut to.tabs[to.active];
            if landing.pos != pos
                || landing.tab != active.id
                || landing.revision != active.order_revision
                || active.loading
                || active.filtering()
            {
                return None;
            }
            if !released {
                scroll_at_edge(ui, active, landing.body, pos.y);
            }
            &landing.target
        };
        let mut out = Vec::new();
        feedback.offer(
            ui,
            to,
            destination,
            Drag {
                source: Some((source, press.index)),
                external: None,
                pos,
                modifiers,
                released,
                colors: Palette::themed(ui.visuals().dark_mode, to.preferences.scheme),
                across: true,
            },
            &mut out,
        );
        if !released {
            self.file_drag.feedback = feedback;
        }
        out.pop()
    }
}
