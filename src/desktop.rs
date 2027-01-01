//! ウィンドウが左右のペインにイベントを振り分ける。通常起動では右側を作らない。
mod command_keys;
pub(crate) mod identity;
mod interaction;
mod launch;
mod recycle;
mod session_gate;
pub(crate) use launch::Launch;
mod swipe;
mod tab_transfer;
pub(crate) mod tray;
use crate::{
    app::{Explorer, Message, PaneAction},
    file_drop, keyboard, session, view, window_transfer,
    worker::Workers,
};
use eframe::egui::{self, Rect, Ui};

struct Pane {
    explorer: Explorer,
    workers: Workers,
    view: view::Screen,
}

impl Pane {
    #[cfg(test)]
    fn process(&mut self) -> bool {
        self.process_with_peer(None)
    }

    fn process_with_peer(&mut self, mut peer: Option<&mut Pane>) -> bool {
        let mut bin_changed = false;
        // 右がアクティブな場合も含め、通常の受信箱と同じく初回描画の前に一覧を反映する。
        self.explorer.poll_startup(&self.workers);
        self.explorer.poll_servers(&self.workers);
        while let Some(message) = self.workers.next() {
            // 改名と移動元の一覧更新だけを伝え、履歴の記録は操作したペインで一度だけ行う。
            if let Some(other) = peer.as_deref_mut() {
                other
                    .explorer
                    .follow_folder_changes(&message, &other.workers);
                if let Message::DropDone(outcome) = &message {
                    other.explorer.refresh_drop_sources(outcome);
                }
            }
            // 完了を渡すと実行中フラグが消えるため、先に操作元を見分ける。
            bin_changed |= self.track_bin_change(&message);
            self.explorer.update(message, &self.workers);
        }
        bin_changed
    }

    fn render(&mut self, ui: &mut Ui) {
        let app = &mut self.explorer;
        app.activate_deferred(&self.workers);
        recycle::refresh_visible(app, ui, &self.workers);
        if self.view.inactive || !ui.is_enabled() {
            app.rename_delay.cancel();
        } else if app.rename_delay.waiting() {
            app.poll_rename(std::time::Instant::now(), &self.workers);
        }
        app.completion
            .poll(app.tabs[app.active].history.current(), &self.workers);
        app.sync_home(&self.workers);
        app.sync_tag_view(&self.workers);
        app.preview.sync(&app.tabs[app.active], &self.workers);
        let messages = self.view.draw(ui, app);
        let cloud = app
            .current_layout()
            .visible(fast_explorer::entries::Column::Cloud);
        app.icons.overlays.sync(
            &app.tabs[app.active],
            self.view.visible_rows.clone(),
            cloud,
            &self.workers,
        );
        if !messages.is_empty() {
            for message in messages {
                app.update(message, &self.workers);
            }
            ui.ctx().request_repaint();
        }
        app.load_icons(&self.workers);
    }

    fn draw_in(&mut self, ui: &mut Ui, bounds: Rect, name: &str, active: bool) {
        let mut sub = ui.new_child(egui::UiBuilder::new().id_salt(name).max_rect(bounds));
        sub.ctx().accesskit_node_builder(sub.unique_id(), |node| {
            // 両側に同じパスを開いた場合も、ペインの下で行を識別できる。
            node.set_role(egui::accesskit::Role::TabPanel);
            node.set_author_id(format!("FilePane/{name}"));
            node.set_label(crate::language::tr(if name == "right" {
                "右"
            } else {
                "左"
            }));
        });
        sub.set_clip_rect(bounds.intersect(ui.clip_rect()));
        self.view.split = true;
        self.view.inactive = !active;
        self.render(&mut sub);
    }

    fn input(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if let Some(settings) = &mut self.explorer.options {
            settings.prepare_input(ctx, input);
        }
        if input.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::WindowFocused(false)
                    | egui::Event::PointerButton { pressed: true, .. }
                    | egui::Event::Key {
                        key: egui::Key::Escape,
                        pressed: true,
                        ..
                    }
            )
        }) {
            self.explorer.stop_typing();
        }
        if self.explorer.edit.is_some() {
            self.view.edit_input(input);
        } else if self.explorer.modal_open() {
            self.view.modal_input(ctx, input);
        } else {
            self.view.shortcuts(input, ctx);
            return;
        }
        keyboard::text_shortcuts(input);
    }
}

pub struct Desktop {
    // Caption が Windows の終了通知を解除する前に、再開券の扱いを確定する。
    pub(crate) store_restart: Option<crate::store_restart::Restart>,
    session_gate: session_gate::Gate,
    launch: Option<Launch>,
    caption: view::title::Caption,
    identity: identity::Identity,
    cut: crate::app::cut::Monitor,
    swipe: swipe::Swipe,
    drop_listener: Option<file_drop::ole::Listener>,
    drop_failed: bool,
    tray: Option<tray::Tray>,
    interaction: Option<interaction::Run>,
    left: Pane,
    right: Option<Pane>,
    incoming: Option<window_transfer::Incoming>,
    tab_inbox: window_transfer::peer::Inbox,
    tab_receipt: Option<tab_transfer::Receipt>,
    split: bool,
    right_active: bool,
    delete_held: bool,
    space_held: bool,
    ratio: f32,
    resizing: bool,
    bounds: Option<[Rect; 2]>,
}

impl Desktop {
    pub fn new(
        explorer: Explorer,
        workers: Workers,
        incoming: Option<window_transfer::Incoming>,
        launch: Option<Launch>,
    ) -> Self {
        Self {
            store_restart: None,
            session_gate: Default::default(),
            launch,
            caption: Default::default(),
            identity: Default::default(),
            cut: Default::default(),
            interaction: interaction::Run::enabled(&explorer).then(interaction::Run::default),
            tray: None,
            swipe: Default::default(),
            drop_listener: None,
            drop_failed: false,
            left: Pane {
                explorer,
                workers,
                view: Default::default(),
            },
            right: None,
            incoming,
            tab_inbox: Default::default(),
            tab_receipt: None,
            split: false,
            right_active: false,
            delete_held: false,
            space_held: false,
            ratio: 0.5,
            resizing: false,
            bounds: None,
        }
    }

    fn enable_right(&mut self) {
        if self.right.is_none() {
            let workers = self.left.workers.for_pane();
            let explorer = self.left.explorer.other_pane(&workers);
            self.right = Some(Pane {
                explorer,
                workers,
                view: Default::default(),
            });
        }
        self.split = true;
    }

    fn active(&mut self) -> &mut Pane {
        self.pane(self.right_active)
    }

    fn pane(&mut self, right: bool) -> &mut Pane {
        if right
            && self.split
            && let Some(right) = self.right.as_mut()
        {
            return right;
        }
        &mut self.left
    }

    // 転送の確認などは、別のペインに移った後で届くことがある。
    // 操作中のペインは変えず、表示中のダイアログの所有側（右なら true）を返す。
    fn modal_owner(&self) -> Option<bool> {
        let left = self.left.explorer.modal_open();
        let right = self.split && self.right.as_ref().is_some_and(|p| p.explorer.modal_open());
        match (left, right) {
            (false, false) => None,
            (true, true) => Some(self.right_active),
            _ => Some(right),
        }
    }

    fn working(&self) -> bool {
        let working = |pane: &Pane| {
            pane.explorer.busy
                || pane.explorer.archive.is_some()
                || pane
                    .explorer
                    .tabs
                    .iter()
                    .any(|t| t.bin.as_ref().is_some_and(|b| b.running()))
        };
        working(&self.left) || self.right.as_ref().is_some_and(working)
    }

    fn session(&self, frame: &eframe::Frame) -> session::Session {
        self.capture_session(session::Window::capture(frame))
    }

    fn capture_session(&self, window: Option<session::Window>) -> session::Session {
        let mut state = session::Session::capture(&self.left.explorer, window);
        state.split = self.right.as_ref().map(|pane| session::Split {
            visible: self.split,
            right_active: self.right_active,
            ratio: (self.ratio * 1000.0).round() as u16,
            right: Box::new(session::Session::capture(&pane.explorer, None)),
        });
        state
    }

    fn restore_split(&mut self) {
        if let Some((state, prefetch)) = self.left.explorer.restored_split.take() {
            // 単一表示で保存された右タブは、再分割して Pane::render が走るまで列挙しない。
            self.enable_right();
            if let Some(right) = &mut self.right {
                right
                    .explorer
                    .restore_with_prefetch(*state.right, prefetch, None);
            }
            self.split = state.visible;
            self.right_active = state.visible && state.right_active;
            self.ratio = state.ratio as f32 / 1000.0;
        }
    }

    fn store_update_busy(&self) -> bool {
        // WPF の CanEndForStoreUpdate と同様に、変更中の項目とダイアログを守る。
        // アドレス欄や絞り込みへのフォーカスだけで更新や定期保存を妨げない。
        let renaming = |pane: &Pane| {
            pane.explorer
                .edit
                .as_ref()
                .is_some_and(|edit| matches!(edit.kind, crate::app::EditKind::Rename(_)))
        };
        self.working()
            || self.session_gate.blocked()
            || self.modal_owner().is_some()
            || (self.tray.is_none()
                && (renaming(&self.left) || self.right.as_ref().is_some_and(renaming)))
    }

    fn checkpoint(&mut self, frame: &eframe::Frame, force: bool) {
        if !self
            .store_restart
            .as_ref()
            .is_some_and(|r| force || r.due())
            || self.left.explorer.waiting_for_appearance()
            || self.left.explorer.restored_split.is_some()
            || self.store_update_busy()
        {
            return;
        }
        let session = self.session(frame);
        if let Some(restart) = &mut self.store_restart {
            restart.checkpoint(
                session,
                self.tray.is_some(),
                self.left.explorer.saves_session(),
            );
        }
    }

    fn action(&mut self, from_right: bool, action: PaneAction) {
        match action {
            PaneAction::Toggle if self.split => {
                // 右側は非表示の間も状態を保持。隠れた入力欄にキーが入らないようにする。
                if let Some(right) = &mut self.right {
                    right.explorer.update(Message::Cancel, &right.workers);
                    right.explorer.watch_folder(0, &right.workers);
                }
                self.split = false;
                self.right_active = false;
                self.bounds = None;
            }
            PaneAction::Toggle => {
                // 初回分割だけ現在地を右にも開く。隠した右ペインやセッション復元には触れない。
                let folder = self
                    .right
                    .is_none()
                    .then(|| {
                        let tab = &self.left.explorer.tabs[self.left.explorer.active];
                        tab.copy_location().map(std::path::Path::to_owned)
                    })
                    .flatten();
                self.enable_right();
                if let (Some(folder), Some(right)) = (folder, self.right.as_mut())
                    && !folder.as_os_str().is_empty()
                {
                    // 仮想パスもそのまま開く。左のロック・グループ・選択や移動履歴は複製しない。
                    right.explorer.start_split_at(folder, &right.workers);
                }
            }
            PaneAction::Command { right, input } => {
                // 1画面では左右の指定があっても、隠れているペインに操作を送らない。
                let target_right = right && self.split && self.right.is_some();
                let pane = self.pane(target_right);
                pane.explorer.execute_here(&input, &pane.workers);
                pane.workers.ctx().request_repaint();
                if pane.explorer.modal_open() || pane.explorer.edit.is_some() {
                    self.right_active = target_right;
                }
            }
            PaneAction::Move(id) => {
                if let crate::app::TabUnit::Single(tab) = id {
                    let split = self.split;
                    let source = &self.pane(from_right).explorer;
                    if !source
                        .tabs
                        .iter()
                        .position(|t| t.id == tab)
                        .is_some_and(|index| source.can_send_to_pane(index, split))
                    {
                        return;
                    }
                }
                self.enable_right();
                if let Some(right) = &mut self.right {
                    let (from, to) = if from_right {
                        (right, &mut self.left)
                    } else {
                        (&mut self.left, right)
                    };
                    if from.explorer.move_to(id, &mut to.explorer, None) {
                        self.right_active = !from_right;
                    }
                }
            }
        }
    }

    fn publish_closed_tab(&mut self) {
        // 読み込み中に開いたダイアログや名前の編集を奪わない。
        if self.modal_owner().is_some() || self.active().explorer.edit.is_some() {
            return;
        }
        let (restored, prune) = self.left.explorer.take_restored();
        let finished = restored.is_some();
        if let Some(tab) = restored {
            // 閉じたときのペインを優先し、分割を解除済みなら表示中の左に復元する。
            let right = tab.right && self.split && self.right.is_some();
            let pane = self.pane(right);
            pane.explorer.insert_restored(tab, &pane.workers);
            pane.workers.ctx().request_repaint();
            self.right_active = right;
        }
        if prune || finished {
            self.left.explorer.prune_groups();
            if let Some(right) = &mut self.right {
                right.explorer.prune_groups();
            }
        }
    }

    fn draw_content(&mut self, ui: &mut Ui) {
        // ダイアログは左右共通のタイトルバーやサイドメニューも覆う。
        // 描画中に閉じても、そのフレームの入力を背後へ渡さない。
        if self.modal_owner().is_some() {
            view::disable_background(ui);
        }
        let number = self.identity.visible_number();
        let active = self.active();
        for message in active.view.title(ui, &active.explorer, number) {
            active.explorer.update(message, &active.workers);
            ui.ctx().request_repaint();
        }
        let area = ui.max_rect();
        let content = area.with_min_y(area.top() + view::title::HEIGHT);
        let mut workspace = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(content)
                .id_salt("workspace"),
        );
        workspace.set_clip_rect(content);
        if self.split {
            self.panes(&mut workspace);
        } else {
            self.left.view.split = false;
            self.left.view.inactive = false;
            if let Some(run) = &mut self.interaction {
                run.before(&mut self.left, ui);
            }
            self.left.render(&mut workspace);
            if let Some(run) = &mut self.interaction {
                run.after(&self.left, ui);
            }
        }
    }

    fn panes(&mut self, ui: &mut Ui) {
        let area = ui.max_rect();
        let active = self.active();
        let (nav, events) = active.view.navigation(ui, &active.explorer, true);
        for message in events {
            active.explorer.update(message, &active.workers);
            ui.ctx().request_repaint();
        }
        // このフレームのサイドメニュー操作で開いた場合も両側を止める。
        if ui.is_enabled() && active.explorer.modal_open() {
            view::disable_background(ui);
        }
        let Some(right) = &mut self.right else {
            return;
        };
        let workspace = area.with_min_x(nav.right());
        let (panes, bar) = layout(workspace, self.ratio);
        self.bounds = Some(panes);
        let drag = ui
            .interact(
                bar,
                ui.scope_id().with("splitter"),
                egui::Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        let old = self.ratio;
        // 高速なドラッグでは、押す・移動・離すが同じフレームに到着する場合がある。
        if ui.is_enabled() {
            ui.input(|input| {
                resize(
                    &mut self.resizing,
                    &mut self.ratio,
                    workspace,
                    bar,
                    &input.events,
                )
            });
            if drag.double_clicked() {
                self.ratio = 0.5;
            }
        } else {
            self.resizing = false;
        }
        if self.ratio != old {
            ui.ctx().request_repaint();
        }
        let color = if drag.hovered() || drag.dragged() {
            ui.visuals().selection.bg_fill
        } else {
            ui.visuals().widgets.noninteractive.bg_stroke.color
        };
        ui.painter().rect_filled(bar, 0, ui.visuals().panel_fill);
        ui.painter()
            .vline(bar.center().x, bar.y_range(), (1.0, color));
        let left_vertical = self.left.explorer.vertical;
        let right_vertical = right.explorer.vertical;
        self.left.draw_in(ui, panes[0], "left", !self.right_active);
        right.draw_in(ui, panes[1], "right", self.right_active);
        // 縦タブの右クリックでは操作側を変えない。反対側のメニューで向きを変更した場合も
        // この後の共有設定の同期で変更を元に戻さない。
        if left_vertical != self.left.explorer.vertical {
            right.explorer.vertical = self.left.explorer.vertical;
        } else if right_vertical != right.explorer.vertical {
            self.left.explorer.vertical = right.explorer.vertical;
        }
        // 両方の描画が終わった時点で、今のフレームの見出し位置を使って判定する。
        let (from, to) = if self.right_active {
            (&mut *right, &mut self.left)
        } else {
            (&mut self.left, &mut *right)
        };
        if let Some(message) =
            from.view
                .transfer_files(ui, &from.explorer, &to.view, &mut to.explorer)
        {
            to.explorer.update(message, &to.workers);
            ui.ctx().request_repaint();
        }
        if from
            .view
            .transfer_tabs(ui, &mut from.explorer, &to.view, &mut to.explorer, bar)
        {
            self.right_active = !self.right_active;
            ui.ctx().request_repaint();
        }
        if self.right_active {
            self.left
                .explorer
                .sync_settings(&right.explorer, &self.left.workers);
        } else {
            right
                .explorer
                .sync_settings(&self.left.explorer, &right.workers);
        }
        // Tab は描画中、Shift+Tab は次フレームに egui が移動先を確定する。
        // フォーカスを新しく得た部品にだけ追従し、直前のクリック先を古い ID で戻さない。
        if ui.is_enabled()
            && self.left.explorer.edit.is_none()
            && right.explorer.edit.is_none()
            && let Some(id) = ui.memory(|m| m.focused())
            && let Some(response) = ui.ctx().read_response(id)
            && response.gained_focus()
            && response.layer_id == ui.layer_id()
            && response.interact_rect.is_positive()
            && panes[usize::from(!self.right_active)].contains_rect(response.interact_rect)
            && !egui::Popup::is_any_open(ui.ctx())
            && !ui.input(|i| i.pointer.any_down() || i.pointer.secondary_released())
        {
            self.right_active = !self.right_active;
            ui.ctx().request_repaint();
        }
    }
}

// 最小幅は狭いウィンドウでも左右の移動ボタンとパス欄を確保できる範囲に制限する。
fn layout(r: Rect, ratio: f32) -> ([Rect; 2], Rect) {
    // WPF の仕切り線は 1 DIP、操作範囲は 4 DIP。狭い場合も両側に
    // 絞り込みと「…」を残し、表示の補正で保存済みの比率を変更しない。
    let min = (r.width() * 0.5).min(340.0);
    let x = r.left() + (r.width() * ratio).clamp(min, (r.width() - min).max(min));
    let bar = r.with_min_x(x - 2.0).with_max_x(x + 2.0);
    ([r.with_max_x(bar.left()), r.with_min_x(bar.right())], bar)
}

fn resize(started: &mut bool, ratio: &mut f32, area: Rect, bar: Rect, events: &[egui::Event]) {
    for event in events {
        match event {
            egui::Event::PointerButton {
                button: egui::PointerButton::Primary,
                pressed: true,
                pos,
                ..
            } => *started = bar.contains(*pos),
            egui::Event::PointerButton {
                button: egui::PointerButton::Primary,
                pressed: false,
                pos,
                ..
            }
            | egui::Event::PointerMoved(pos)
                if *started =>
            {
                *ratio = ((pos.x - area.left()) / area.width().max(1.0)).clamp(0.1, 0.9);
                if matches!(event, egui::Event::PointerButton { .. }) {
                    *started = false;
                }
            }
            egui::Event::WindowFocused(false) | egui::Event::PointerGone => *started = false,
            _ => {}
        }
    }
}

impl eframe::App for Desktop {
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.window_fill().to_normalized_gamma_f32()
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self
            .launch
            .as_ref()
            .is_some_and(|launch| launch.reveal(ctx))
        {
            self.launch = None;
            if self.left.explorer.probe.path.is_none() {
                let _ = crate::interop::resident::ready();
            }
            let probe = &self.left.explorer.probe;
            if probe.path.is_some() {
                probe.write(&format!(
                    "reveal,{:.3}",
                    probe.start.elapsed().as_secs_f64() * 1000.0
                ));
            }
        }
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if self.session_gate.blocked() {
            return;
        }
        // egui が repeat を判定する前に一覧のショートカットを取り出す。
        // Delete で次の削除を始めたり、Space の長押しを仕分けの2打に数えたりしない。
        for event in &mut input.events {
            match event {
                egui::Event::Key {
                    key,
                    pressed,
                    repeat,
                    ..
                } => {
                    let held = match key {
                        egui::Key::Delete => &mut self.delete_held,
                        egui::Key::Space => &mut self.space_held,
                        _ => continue,
                    };
                    *repeat |= *pressed && *held;
                    *held = *pressed;
                }
                egui::Event::WindowFocused(false) => {
                    self.delete_held = false;
                    self.space_held = false;
                }
                egui::Event::WindowFocused(true) => self.invalidate_bins(),
                _ => {}
            }
        }
        let frame_pressed = self.caption.take_frame_press();
        self.caption.recover_tab_release(input, |press| {
            self.left.view.dragging_tab(press)
                || self.split
                    && self
                        .right
                        .as_ref()
                        .is_some_and(|p| p.view.dragging_tab(press))
        });
        // 別ペインへのクリックでも、準備中のメニューや貼り付け後の自動選択を取り消す。
        self.left.explorer.row_menu_input(input, frame_pressed);
        self.left.explorer.paste_input(input, frame_pressed);
        if let Some(right) = &mut self.right {
            right.explorer.row_menu_input(input, frame_pressed);
            right.explorer.paste_input(input, frame_pressed);
        }
        let app = &mut self.active().explorer;
        app.rename_input(input, frame_pressed);
        app.rename_delay
            .input(input, frame_pressed, app.edit.is_some() || app.modal_open());
        if let Some(right) = self.modal_owner() {
            self.pane(right).input(ctx, input);
            return;
        }
        let active = self.active();
        let dismissed = active.view.dismiss_inline_edit(
            ctx,
            active.explorer.edit.as_ref(),
            input,
            frame_pressed,
        );
        if dismissed {
            active.explorer.update(Message::Cancel, &active.workers);
        }
        if let Some(bounds) = self.bounds {
            for event in &input.events {
                if let egui::Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    ..
                } = event
                    && let Some(index) = bounds.iter().position(|r| r.contains(*pos))
                    && self.right_active != (index == 1)
                {
                    // 反対側の縦タブを右クリックした場合、メニューだけをそのペインで開く。
                    // 閉じた後の F5 や Delete の宛先は、それまで操作していた一覧のまま。
                    if *button == egui::PointerButton::Secondary
                        && self.pane(index == 1).view.vertical_tabs_at(*pos)
                    {
                        continue;
                    }
                    if !dismissed {
                        let active = self.active();
                        active.explorer.update(Message::Cancel, &active.workers);
                    }
                    self.right_active = index == 1;
                }
            }
        }
        self.command_keys(ctx, input);
        self.active().input(ctx, input);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let closing = ui.ctx().input(|i| i.viewport().close_requested());
        if view::title::ending_session() {
            // Windows の終了時はトレイに格納しない。非表示なら格納時の保存を維持する。
            if view::title::take_session_save(closing, self.tray.is_some()) {
                self.checkpoint(frame, true);
                if self.left.explorer.saves_session() {
                    self.left.explorer.save_session(self.session(frame));
                }
            }
            if closing {
                if self.working() {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
                return;
            }
        }
        if self.session_gate.blocked() {
            if closing {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            ui.scope(|ui| {
                view::disable_background(ui);
                self.draw_content(ui);
            });
            self.session_gate
                .show(ui.ctx(), &mut self.left.explorer, closing);
            return;
        }
        // 独自の確認画面での Alt+F4 は「いいえ」と同じ。背後の本体を閉じない。
        if closing && let Some(right) = self.modal_owner() {
            let pane = self.pane(right);
            if pane.explorer.cancel_permanent() {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ui.ctx().request_repaint();
                return;
            }
        }
        // 設定は本体と同じネイティブウィンドウ内にある。Alt+F4 は手前の画面だけに渡す。
        let closing_settings = closing && self.active().explorer.options.is_some();
        if let Some(tray) = &self.tray
            && !tray.pending()
        {
            // 待機中の終了は eframe にそのまま任せ、退避済みのセッションを上書きしない。
            if closing || tray.hidden() {
                return;
            }
            self.tray = None;
            // Win32 から復帰したことを winit にも伝え、次回も同じ手順で隠せるようにする。
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Visible(true));
            if let Some(path) = tray::request::take() {
                let active = self.active();
                active
                    .explorer
                    .update(Message::Navigate(path), &active.workers);
            }
            self.checkpoint(frame, true);
            // 休止中に外した監視は、次にペインを描くときに再開して差分を取り込む。
        }
        if ui.input(|i| {
            i.events
                .iter()
                .any(|e| matches!(e, egui::Event::WindowFocused(true)))
        }) {
            self.left.explorer.refresh_tags();
        }
        if let Some(window) = self.left.explorer.poll_settings(&self.left.workers) {
            window.restore(frame, false);
        }
        self.restore_split();
        if !closing
            && self.tab_receipt.is_none()
            && let Some(hwnd) = session::hwnd(frame)
            && let Some((session, point, pipe)) = self.tab_inbox.poll(hwnd, ui.ctx())
        {
            self.receive_tab(hwnd, ui.ctx().pixels_per_point(), session, point, pipe);
        }
        view::apply_theme(ui, &self.left.explorer);
        if !self.drop_failed
            && self.drop_listener.is_none()
            && let Some(hwnd) = session::hwnd(frame)
        {
            match file_drop::ole::Listener::attach(hwnd, ui.ctx().clone()) {
                Ok(listener) => self.drop_listener = Some(listener),
                Err(e) => {
                    self.drop_failed = true;
                    self.left.explorer.note =
                        crate::language::fill("外部ファイルのドロップを開始できません。{0}", e);
                }
            }
        }
        let external = self
            .drop_listener
            .as_ref()
            .and_then(|listener| listener.frame(ui.ctx().pixels_per_point()));
        if let Some(error) = self.left.explorer.background.receive() {
            self.left.explorer.note = error;
        }
        self.left.view.external = external.clone();
        // 左右で同じ既知フォルダーとドライブを使うため、更新要求を左側に集める。
        self.left.explorer.places_dirty |= self.caption.places_changed()
            || self
                .right
                .as_mut()
                .is_some_and(|r| std::mem::take(&mut r.explorer.places_dirty));
        let bin_changed = self.left.process_with_peer(self.right.as_mut());
        if self.left.explorer.places_dirty {
            self.left.explorer.refresh_places(&self.left.workers);
        }
        let cut = self.cut.poll(ui.ctx());
        self.left.explorer.icons.cut = cut.clone();
        if let Some(right) = &mut self.right {
            right.explorer.icons.cut = cut;
            right.explorer.sync_library(&self.left.explorer);
            right
                .explorer
                .sync_settings(&self.left.explorer, &right.workers);
            right.view.external = external;
            if bin_changed {
                right.invalidate_bins();
            }
            if right.process_with_peer(Some(&mut self.left)) {
                self.left.invalidate_bins();
            }
        }
        let count = self.left.explorer.tabs.len()
            + self.right.as_ref().map_or(0, |p| p.explorer.tabs.len());
        self.left.explorer.watch_folder(count, &self.left.workers);
        if self.split
            && let Some(right) = &mut self.right
        {
            right.explorer.watch_folder(count, &right.workers);
        }
        self.caption.attach(frame);
        self.draw_content(ui);
        if std::mem::take(&mut self.left.explorer.export_requested)
            && self.left.explorer.session_protected
        {
            self.session_gate
                .export(&self.left.explorer, self.session(frame));
            ui.ctx().request_repaint();
            if closing {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            return;
        }
        if std::mem::take(&mut self.left.explorer.repair_requested)
            && self.left.explorer.can_repair_session
        {
            self.session_gate = session_gate::Gate::RepairPrompt;
            ui.ctx().request_repaint();
            if closing {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            return;
        }
        if self.launch.is_none()
            && self
                .incoming
                .as_ref()
                .is_some_and(|incoming| window_transfer::acknowledge(&self.left.explorer, incoming))
        {
            self.incoming = None;
        }
        self.finish_tab_receipt(ui.ctx());
        if let Some(action) = self.left.explorer.pane_action.take() {
            self.action(false, action);
        }
        if let Some(action) = self
            .right
            .as_mut()
            .and_then(|p| p.explorer.pane_action.take())
        {
            self.action(true, action);
        }
        self.publish_closed_tab();
        self.touchpad(ui, frame);
        self.identity
            .draw(ui, frame, self.left.explorer.background.border());
        if let Some(launch) = &mut self.launch {
            launch.drawn(ui, self.left.explorer.waiting_for_appearance());
        }
        // 測定専用起動では一覧の公開から2秒後に自分だけを閉じる。起動失敗時にも時間制限を設ける。
        let probe = &self.left.explorer.probe;
        if probe.benchmark && probe.path.is_some() {
            use std::time::Duration;
            let remaining = probe.published.map_or_else(
                || Duration::from_secs(30).saturating_sub(probe.start.elapsed()),
                |when| Duration::from_secs(2).saturating_sub(when.elapsed()),
            );
            if remaining.is_zero() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ui.ctx().request_repaint_after(remaining);
            }
        }
        use view::preferences::RestartAction;
        let restart = self
            .active()
            .explorer
            .options
            .as_ref()
            .map_or(RestartAction::None, |dialog| dialog.restart_action());
        if restart == RestartAction::Start {
            let session = (!self.working()).then(|| self.session(frame));
            let primary = self.left.explorer.saves_session();
            let app = &mut self.active().explorer;
            if let Some(mut dialog) = app.options.take() {
                dialog.restart(app, session, primary);
                app.options = Some(dialog);
            }
            ui.ctx().request_repaint();
        }
        if restart == RestartAction::Exit {
            // 新しいウィンドウが引き継いだ。旧画面をトレイに残したり再保存したりしない。
            if !closing {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        if closing {
            // ファイル操作と一時出力の片付けが完了するまで終了させない。
            if closing_settings
                || self.working()
                || matches!(restart, RestartAction::Start | RestartAction::Wait)
            {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                return;
            }
            // 保存競合の通知を読めるように、応答を受けてから終了・トレイ格納する。
            if self.left.explorer.saves_session() && !self.session_gate.take_approval() {
                let state = self.session(frame);
                self.session_gate.begin(&self.left.explorer, state);
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ui.ctx().request_repaint();
                return;
            }
        }
        let resume_tray = !closing
            && !self.left.explorer.waiting_for_appearance()
            && self
                .store_restart
                .as_mut()
                .is_some_and(|r| r.take_resident());
        if closing || resume_tray {
            let number = self.identity.number().unwrap_or(1);
            let tab_count = if self.split {
                count
            } else {
                self.left.explorer.tabs.len()
            };
            if (resume_tray || self.left.explorer.preferences.resident)
                && self.left.explorer.probe.path.is_none()
                && let Some(hwnd) = session::hwnd(frame)
                && let Some(tray) = tray::Tray::register(
                    hwnd,
                    number,
                    self.identity
                        .visible_number()
                        .filter(|_| self.left.explorer.background.border())
                        .map(identity::color),
                    tab_count,
                    self.split,
                    &self.active().explorer,
                )
            {
                self.tray = Some(tray);
                if closing {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
            }
        }
        if self.store_restart.is_some() {
            self.checkpoint(frame, closing || resume_tray);
            if self.tray.is_none() {
                ui.ctx()
                    .request_repaint_after(crate::store_restart::INTERVAL);
            }
        }
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        // 通常起動では Store の終了照会に介入しない。早期 return したフレームも
        // 含め、確定した画面での操作状態だけをウィンドウ側へ伝える。
        if self.store_restart.is_some() {
            self.caption.set_update_busy(self.store_update_busy());
        }
        // 再レイアウトで最初の描画内容が破棄されても、最終結果にだけ撮影を追加する。
        if let Some(tray) = &mut self.tray
            && tray.pending()
        {
            tray.capture_and_hide(ctx, output);
            self.left.explorer.watch_folder(0, &self.left.workers);
            if let Some(right) = &mut self.right {
                right.explorer.watch_folder(0, &right.workers);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    mod closed_tabs;
    mod command_keys;
    mod navigation;
    mod permanent;
    mod rename;
    mod split;
    mod tab_drop;
    use super::*;
    use eframe::App;
    use egui::{Event, PointerButton, pos2};
    use std::{path::PathBuf, sync::Arc};

    #[test]
    fn first_split_opens_the_active_folder_only_once() -> std::io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let ctx = egui::Context::default();
        let mut desktop = Desktop::new(Explorer::create(None), Workers::new(ctx), None, None);
        desktop.left.explorer.tabs[0]
            .history
            .visit(tmp.path().into());
        desktop.action(false, PaneAction::Toggle);
        let right = &desktop.right.as_ref().unwrap().explorer.tabs[0];
        assert_eq!(right.pending_path.as_deref(), Some(tmp.path()));
        desktop.action(false, PaneAction::Toggle);
        desktop.left.explorer.tabs[0].history.visit(PathBuf::new());
        desktop.action(false, PaneAction::Toggle);
        let right = &desktop.right.as_ref().unwrap().explorer.tabs[0];
        assert_eq!(right.pending_path.as_deref(), Some(tmp.path()));
        Ok(())
    }

    fn split_desktop() -> Desktop {
        use fast_explorer::entries::Entry;

        let ctx = egui::Context::default();
        view::install_fonts(&ctx);
        let mut desktop = Desktop::new(Explorer::create(None), Workers::new(ctx), None, None);
        desktop.enable_right();
        let right = desktop.right.as_mut().unwrap();
        for pane in [&mut desktop.left, right] {
            pane.explorer.pane = false;
            let tab = &mut pane.explorer.tabs[0];
            tab.history.visit("テスト".into());
            tab.entries = Arc::new(
                (0..20)
                    .map(|i| Entry::new(format!("{i}.txt").into(), 0, 1, 0))
                    .collect(),
            );
            Arc::get_mut(&mut tab.order).unwrap().visible = Arc::new((0..20).collect());
        }
        desktop
    }

    #[test]
    fn store_update_protects_work_and_rename_in_either_pane_only_while_pending() {
        use crate::app::{Edit, EditKind};

        let mut desktop = split_desktop();
        assert!(!desktop.store_update_busy());
        for right in [false, true] {
            desktop.pane(right).explorer.busy = true;
            assert!(desktop.store_update_busy());
            desktop.pane(right).explorer.busy = false;
            for kind in [EditKind::Address, EditKind::Filter, EditKind::Command] {
                desktop.pane(right).explorer.edit = Some(Edit {
                    id: 1,
                    kind,
                    text: "未送信".into(),
                });
                assert!(!desktop.store_update_busy());
            }
            desktop.pane(right).explorer.edit.as_mut().unwrap().kind =
                EditKind::Rename("資料.txt".into());
            assert!(desktop.store_update_busy());
            desktop.pane(right).explorer.edit = None;
            assert!(!desktop.store_update_busy());
        }
        desktop.session_gate = session_gate::Gate::RepairPrompt;
        assert!(desktop.store_update_busy());
        desktop.session_gate = session_gate::Gate::Idle;
        desktop.left.explorer.edit = Some(Edit {
            id: 2,
            kind: EditKind::DeleteFailure,
            text: String::new(),
        });
        assert!(desktop.store_update_busy());
        desktop.left.explorer.edit = None;
        assert!(!desktop.store_update_busy());
    }

    fn draw(desktop: &mut Desktop, events: Vec<Event>) {
        let ctx = desktop.left.workers.ctx();
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1340., 760.),
            )),
            events,
            ..Default::default()
        };
        desktop.raw_input_hook(&ctx, &mut input);
        ctx.run_ui(input, |ui| desktop.draw_content(ui))
            .textures_delta
            .clear();
    }

    fn drag(desktop: &mut Desktop, start: egui::Pos2, end: egui::Pos2) {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        draw(
            desktop,
            vec![Event::PointerMoved(start), button(start, true)],
        );
        draw(desktop, vec![Event::PointerMoved(end)]);
        draw(desktop, vec![button(end, false)]);
    }

    fn wait_for_folder(pane: &mut Pane) {
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while pane.explorer.tabs[pane.explorer.active].loading {
            assert!(std::time::Instant::now() < limit);
            pane.process();
            std::thread::yield_now();
        }
    }

    fn press(key: egui::Key, modifiers: egui::Modifiers) -> Event {
        Event::Key {
            key,
            modifiers,
            pressed: true,
            repeat: false,
            physical_key: None,
        }
    }

    #[test]
    fn accessibility_selects_same_name_in_requested_pane_and_moves_keyboard_focus() {
        use egui::accesskit::{Action, ActionRequest, TreeId};
        let mut desktop = split_desktop();
        let ctx = desktop.left.workers.ctx();
        ctx.enable_accesskit();
        for name in ["right", "left"] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1340., 760.),
                )),
                ..Default::default()
            };
            let mut frame = ctx.run_ui(input, |ui| desktop.draw_content(ui));
            frame.textures_delta.clear();
            let tree = frame.platform_output.accesskit_update.unwrap();
            let pane_id = format!("FilePane/{name}");
            let (_, pane) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.author_id() == Some(pane_id.as_str()))
                .unwrap();
            let mut children = pane.children().to_vec();
            let mut target = None;
            while let Some(id) = children.pop() {
                let (_, node) = tree.nodes.iter().find(|(key, _)| *key == id).unwrap();
                if node.label() == Some("1.txt") && node.is_selected().is_some() {
                    target = Some(id);
                    break;
                }
                children.extend(node.children());
            }
            draw(
                &mut desktop,
                vec![Event::AccessKitActionRequest(ActionRequest {
                    action: Action::Click,
                    target_tree: TreeId::ROOT,
                    target_node: target.unwrap(),
                    data: None,
                })],
            );
            assert_eq!(desktop.right_active, name == "right");
            assert!(desktop.active().explorer.tabs[0].selection.contains(1));
            if name == "right" {
                assert!(!desktop.left.explorer.tabs[0].selection.contains(1));
            }
        }
    }

    #[test]
    fn side_buttons_follow_the_history_of_the_pane_and_tab_under_the_pointer() {
        use PointerButton::{Extra1, Extra2};
        let dir = tempfile::tempdir().unwrap();
        let paths = ["A", "B", "C", "D"].map(|name| dir.path().join(name));
        for path in &paths {
            std::fs::create_dir(path).unwrap();
        }
        let mut desktop = split_desktop();
        for pane in [&mut desktop.left, desktop.right.as_mut().unwrap()] {
            pane.explorer.vertical = true;
            let history = &mut pane.explorer.tabs[0].history;
            *history = Default::default();
            for path in &paths[..3] {
                history.visit(path.clone());
            }
        }
        draw(&mut desktop, vec![]);
        let [left, right] = desktop.bounds.unwrap();
        let click = |d: &mut Desktop, pos, button, expected: usize| {
            let side = |pressed| Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Default::default(),
            };
            for pressed in [true, false] {
                draw(d, vec![side(pressed)]);
                let pane = d.active();
                wait_for_folder(pane);
                let tab = &pane.explorer.tabs[pane.explorer.active];
                assert_eq!(tab.history.current(), Some(paths[expected].as_path()));
            }
        };
        let tab_strip = pos2(right.left() + 50., right.center().y);
        let sidebar = pos2(18., left.center().y);
        click(&mut desktop, tab_strip, Extra1, 1);
        assert!(desktop.right_active);
        click(&mut desktop, left.center(), Extra1, 1);
        assert!(!desktop.right_active);
        click(&mut desktop, sidebar, Extra1, 0);
        click(&mut desktop, sidebar, Extra1, 0);
        click(&mut desktop, sidebar, Extra2, 1);
        click(&mut desktop, left.center(), Extra2, 2);
        click(&mut desktop, left.center(), Extra2, 2);
        click(&mut desktop, left.center(), Extra1, 1);
        let pane = desktop.active();
        pane.explorer
            .update(Message::Navigate(paths[3].clone()), &pane.workers);
        wait_for_folder(pane);
        click(&mut desktop, left.center(), Extra2, 3);
        let pane = desktop.active();
        pane.explorer.update(Message::AddTab, &pane.workers);
        wait_for_folder(pane);
        click(&mut desktop, left.center(), Extra1, 3);
        let pane = desktop.active();
        pane.explorer
            .update(Message::Switch(Some(0)), &pane.workers);
        click(&mut desktop, left.center(), Extra1, 1);
        click(&mut desktop, right.center(), Extra2, 2);
        assert!(desktop.right_active);
    }

    fn open_review(app: &mut Explorer, workers: &Workers) {
        // 確認画面だけを開き、実際のファイルの転送は行わない。
        let plan = crate::transfer::Plan::new(vec![], "転送先".into(), false, None);
        app.update(Message::ReviewTransfer(Arc::new(plan)), workers);
    }

    #[test]
    fn inactive_pane_dialog_blocks_sidebar_drag_and_pane_switch() {
        let mut desktop = split_desktop();
        desktop.right_active = true;
        for pane in [&mut desktop.left, desktop.right.as_mut().unwrap()] {
            pane.explorer.pane = true;
            pane.explorer.preferences.sidebar_width = Some(320);
        }
        // 左の転送計画が、右に移った後に届く。
        open_review(&mut desktop.left.explorer, &desktop.left.workers);
        draw(&mut desktop, vec![]);
        draw(&mut desktop, vec![]);
        drag(&mut desktop, pos2(314., 360.), pos2(380., 360.));
        let width = desktop.active().explorer.preferences.sidebar_width;
        drag(&mut desktop, pos2(650., 360.), pos2(650., 430.));
        assert_eq!((width, desktop.right_active), (Some(320), true));
        assert!(desktop.left.explorer.review.is_some());
        desktop.left.explorer.review = None;
        draw(&mut desktop, vec![]);
        drag(&mut desktop, pos2(314., 360.), pos2(380., 360.));
        assert_eq!(
            desktop.active().explorer.preferences.sidebar_width,
            Some(386)
        );
    }

    #[test]
    fn dialogs_block_marquee_and_splitter_drag() {
        use crate::archive::{Job, Mode, Options};

        // 右のダイアログ上で、背後の左一覧の詳細列と左右の境界線をそれぞれドラッグ。
        // 架空の一覧を使用し、転送・削除・圧縮などの処理は起動しない。
        fn check(name: &str, open: impl FnOnce(&mut Explorer, &Workers)) {
            let mut desktop = split_desktop();
            desktop.right_active = true;
            let pane = desktop.active();
            open(&mut pane.explorer, &pane.workers);
            assert!(pane.explorer.modal_open(), "{name}");
            draw(&mut desktop, vec![]);
            draw(&mut desktop, vec![]);
            drag(&mut desktop, pos2(520., 360.), pos2(520., 445.));
            let [left, right] = desktop.bounds.unwrap();
            let bar = left.right().midpoint(right.left());
            drag(&mut desktop, pos2(bar, 380.), pos2(bar + 60., 380.));
            assert!(desktop.right_active, "{name}");
            assert!(desktop.active().explorer.modal_open(), "{name}");
            assert_eq!(
                desktop.left.explorer.tabs[0].selection.count(20),
                0,
                "{name}"
            );
            assert_eq!(desktop.ratio, 0.5, "{name}");
        }

        check("同名ファイルの確認", open_review);
        check("お気に入り", |app, ctx| {
            app.update(Message::Favorites(None), ctx)
        });
        check("お気に入りに追加", |app, ctx| {
            app.update(Message::Favorites(Some("テスト".into())), ctx);
        });
        check("タグ", |app, ctx| {
            app.update(Message::ShowTags(None), ctx)
        });
        check("タブグループ", |app, _| {
            app.group_editor = Some(view::groups::Editor::create(0));
        });
        check("仕分け", |app, _| {
            app.sort_dialog = Some(view::sort_file::Dialog::new(
                app.tabs[0].path(0).unwrap(),
                app,
            ));
        });
        check("プロパティ", |app, ctx| {
            app.properties = Some(crate::properties::Dialog::load(
                app.tabs[0].path(0).unwrap(),
                ctx,
            ));
        });
        check("ごみ箱に移動", |app, ctx| {
            app.update(Message::Keyboard(keyboard::Key::SelectAll), ctx);
            app.update(Message::Action(crate::app::Action::Recycle), ctx);
        });
        check("ごみ箱から復元", |app, _| {
            app.tabs[0].bin = Some(Box::new(view::recycle::Dialog::restore_prompt_for_test()));
        });
        for mode in [Mode::Zip(6), Mode::Seven(5), Mode::Extract] {
            check(mode.title(), |app, _| {
                app.archive_options = Some(Options::new(mode, true));
            });
        }
        check("圧縮の進捗", |app, _| {
            app.archive = Some(Arc::new(Job::new(Mode::Seven(5))));
        });
    }

    #[test]
    fn settings_drag_does_not_select_files_in_either_pane() {
        let mut desktop = split_desktop();
        // どちらから設定を開いても、反対側の一覧の詳細列を覆う位置でドラッグする。
        for (right_active, x) in [(true, 520.), (false, 1140.)] {
            desktop.right_active = right_active;
            let pane = desktop.active();
            pane.explorer.update(Message::Settings, &pane.workers);
            draw(&mut desktop, vec![]);
            draw(&mut desktop, vec![]);
            drag(&mut desktop, pos2(x, 215.), pos2(x, 305.));
            assert!(desktop.active().explorer.options.take().is_some());
            for pane in [&desktop.left, desktop.right.as_ref().unwrap()] {
                assert_eq!(pane.explorer.tabs[0].selection.count(20), 0);
            }
        }
        // 設定を閉じた後なら、同じ位置から通常の矩形選択ができる。
        draw(&mut desktop, vec![]);
        drag(&mut desktop, pos2(520., 215.), pos2(520., 305.));
        assert!(desktop.left.explorer.tabs[0].selection.count(20) > 1);
    }

    #[test]
    fn splitter_tracks_press_and_release_in_one_frame() {
        let area = Rect::from_min_size(egui::pos2(50.0, 0.0), egui::vec2(1000.0, 600.0));
        let mut ratio = 0.5;
        let (_, bar) = layout(area, ratio);
        let mut pressed = false;
        let event = |x, pressed| egui::Event::PointerButton {
            pos: egui::pos2(x, 250.0),
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: Default::default(),
        };
        resize(
            &mut pressed,
            &mut ratio,
            area,
            bar,
            &[event(550.0, true), event(650.0, false)],
        );
        assert!(!pressed);
        assert_eq!(ratio, 0.6);
    }

    #[test]
    fn resizing_never_overlaps_panes_or_divider() {
        for width in [570.0, 920.0, 1800.0] {
            for ratio in [0.1, 0.5, 0.9] {
                let area = Rect::from_min_size(egui::pos2(200.0, 0.0), egui::vec2(width, 600.0));
                let ([left, right], bar) = layout(area, ratio);
                assert!(left.width() >= 282.0 && right.width() >= 282.0);
                assert_eq!(bar.width(), 4.0);
                assert_eq!(left.right(), bar.left());
                assert_eq!(right.left(), bar.right());
                assert_eq!(right.right(), area.right());
            }
        }
    }
}
