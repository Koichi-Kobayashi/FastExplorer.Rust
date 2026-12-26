//! Windowsの通常のウィンドウをeframeで開き、eguiで中身を描画する。
#![windows_subsystem = "windows"]

mod app;
mod columns;
mod context_menu;
mod file_drop;
mod keyboard;
mod library;
mod overlay;
mod preferences;
mod session;
mod settings;
mod tab_history;
mod type_ahead;
mod view;
mod window_transfer;
mod worker;

use app::{Explorer, Message};
use eframe::egui;
use worker::Workers;

struct Desktop {
    incoming: Option<std::path::PathBuf>,
    explorer: Explorer,
    workers: Workers,
    view: view::Screen,
}

impl eframe::App for Desktop {
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        // 結果の受け取りより先に、別の操作に移ったことを検索側へ知らせる。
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
        if self.explorer.edit.is_some() || self.explorer.modal_open() {
            keyboard::text_shortcuts(input);
        } else {
            self.view.shortcuts(input, ctx.input(|i| i.modifiers));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.view.external_pointer = file_drop::external_pointer(ui, frame);
        if let Some(window) = self.explorer.poll_settings(&self.workers) {
            window.restore(frame);
        }
        // 画面の状態を変えるのはこのスレッドだけ。ワーカーからは結果が届く。
        while let Some(message) = self.workers.next() {
            self.explorer.update(message, &self.workers);
        }
        self.explorer.activate_deferred(&self.workers);
        self.explorer.sync_home(&self.workers);
        let messages = self.view.draw(ui, &mut self.explorer);
        if self
            .incoming
            .as_ref()
            .is_some_and(|path| window_transfer::acknowledge(&self.explorer, path))
        {
            self.incoming = None;
        }
        self.explorer.icons.overlays.sync(
            &self.explorer.tabs[self.explorer.active],
            self.view.visible_rows.clone(),
            &self.workers,
        );
        if !messages.is_empty() {
            for message in messages {
                self.explorer.update(message, &self.workers);
            }
            ui.ctx().request_repaint();
        }
        self.explorer.load_icons(&self.workers);
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            self.explorer.save_session(session::Window::capture(frame));
        }
    }
}

fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new(overlay::ARG)) {
        let _ = overlay::serve();
        return;
    }
    let received = if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new(window_transfer::ARG))
    {
        let Ok(session) = window_transfer::decode(std::io::stdin().lock()) else {
            return;
        };
        Some(session)
    } else {
        None
    };
    let initial = std::env::args_os()
        .nth(1)
        .map(|path| std::path::absolute(&path).unwrap_or_else(|_| path.into()));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1160.0, 760.0])
            .with_min_inner_size([770.0, 440.0])
            .with_drag_and_drop(true),
        clipboard_shortcuts: false,
        ..Default::default()
    };
    let result = eframe::run_native(
        "Fast Explorer",
        options,
        Box::new(move |cc| {
            let workers = Workers::new(cc.egui_ctx.clone());
            let (explorer, incoming) = if let Some(session) = received {
                let path = session.tabs[0].path.clone();
                (Explorer::receive_tab(session, &workers), Some(path))
            } else {
                let mut explorer = Explorer::create(initial);
                explorer.update(Message::Start, &workers);
                (explorer, None)
            };
            view::install_fonts(&cc.egui_ctx);
            Ok(Box::new(Desktop {
                incoming,
                explorer,
                workers,
                view: view::Screen::default(),
            }))
        }),
    );
    if let Err(error) = result {
        if let Some(path) = std::env::var_os("FAST_EXPLORER_ERROR_LOG") {
            let _ = std::fs::write(path, error.to_string());
        }
        std::process::exit(1);
    }
}
