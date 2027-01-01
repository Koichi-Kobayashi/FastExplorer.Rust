//! Windowsの通常のウィンドウをeframeで開き、eguiで中身を描画する。
#![windows_subsystem = "windows"]

mod app;
mod archive;
mod background;
mod cloud;
mod columns;
mod context_menu;
mod dates;
mod desktop;
mod file_drop;
mod interop;
mod journal;
mod keyboard;
mod language;
mod library;
mod network;
mod overlay;
mod preferences;
mod preview;
mod properties;
mod session;
mod settings;
mod store_restart;
mod tab_history;
mod tags;
mod transfer;
mod type_ahead;
mod view;
mod window_transfer;
mod worker;

use app::{Explorer, Message};
use eframe::egui;
use std::sync::{Arc, LazyLock};
use worker::Workers;

// ウィンドウと独自タイトルバーで同じ小さな画像を共有する。補助プロセスでは読み込まない。
static APP_ICON: LazyLock<Option<Arc<egui::IconData>>> = LazyLock::new(|| {
    // Windows が大・小のどちらを選んでも、EXE と同じ形のフォルダーを使う。
    eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/window-icon.png")))
        .ok()
        .map(Arc::new)
});

fn main() {
    let start = std::time::Instant::now();
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new(network::ARG)) {
        if network::serve().is_err() {
            std::process::exit(1);
        }
        return;
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new(overlay::ARG)) {
        let _ = overlay::serve();
        return;
    }
    let arg = std::env::args_os().nth(1);
    // WPF の予約引数や無効な再開券をパスに変換して常駐窓に渡さない。
    let Ok((store_restart, resumed)) = store_restart::Restart::begin(arg.as_deref()) else {
        return;
    };
    let mut drop_position = None;
    let received = if let Some(session) = resumed {
        // 更新中に別窓が保存した通常設定を、以前の再開券で上書きしない。
        Some((session, None, None))
    } else if arg.as_deref() == Some(std::ffi::OsStr::new(window_transfer::ARG)) {
        drop_position = window_transfer::position(std::env::args_os().skip(2));
        let Ok(session) = window_transfer::decode(std::io::stdin().lock()) else {
            return;
        };
        let source = window_transfer::Incoming::Tab(session.tabs[0].path.clone());
        Some((session, Some(source), None))
    } else if arg.as_deref() == Some(std::ffi::OsStr::new(window_transfer::RESTART)) {
        let Ok((session, baseline)) =
            window_transfer::decode_language_restart(std::io::stdin().lock())
        else {
            return;
        };
        Some((session, Some(window_transfer::Incoming::Restart), baseline))
    } else {
        None
    };
    let (initial, new_window) = if received.is_some() {
        (None, true)
    } else if arg.as_deref() == Some(std::ffi::OsStr::new("--fast-launch-v1")) {
        let Ok(req) = interop::resident::parse(std::env::args_os().skip(2).collect()) else {
            std::process::exit(2)
        };
        (req.path, req.new_window)
    } else if arg.as_deref() == Some(std::ffi::OsStr::new(window_transfer::SINGLE_TAB)) {
        let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() };
        let Ok((path, position)) = window_transfer::single_tab(std::env::args_os().skip(2), dpi)
        else {
            std::process::exit(2);
        };
        drop_position = position;
        // 既存の常駐窓を復帰させず、指定の場所だけを別窓で開く。
        (Some(path), true)
    } else if matches!(
        arg.as_deref().and_then(std::ffi::OsStr::to_str),
        Some("--position" | "--startup-task" | "--shell-overlay-worker")
    ) {
        // WPF 専用の起動要求を、作業ディレクトリ配下のフォルダー名として渡さない。
        std::process::exit(2);
    } else {
        (
            arg.map(|path| std::path::absolute(&path).unwrap_or_else(|_| path.into())),
            false,
        )
    };
    // 通常の起動要求だけが同じ実装の非表示ウィンドウを取得できる。
    // タブを別窓へ移す操作・明示的な新規起動・計測は常に独立させる。
    if !new_window
        && received.is_none()
        && std::env::var_os("FAST_EXPLORER_METRICS").is_none()
        && std::env::var_os("FAST_EXPLORER_BENCHMARK").is_none()
        && desktop::tray::restore_existing(initial.as_deref())
    {
        return;
    }
    // 垂直同期を切るのは専用の操作計測で明示した場合だけ。通常起動の既定値は変えない。
    let compare_vsync = std::env::var("FAST_EXPLORER_BENCHMARK").as_deref() == Ok("interaction")
        && std::env::var_os("FAST_EXPLORER_METRICS").is_some()
        && std::env::var_os("FAST_EXPLORER_SETTINGS_DIR").is_some()
        && std::env::var("FAST_EXPLORER_UNSYNCED").as_deref() == Ok("1");
    let mut options = eframe::NativeOptions {
        glow_options: eframe::egui_glow::GlowConfiguration {
            vsync: !compare_vsync,
            ..Default::default()
        },
        viewport: egui::ViewportBuilder::default()
            .with_decorations(false)
            // WPF 版の初期サイズ。保存済みのウィンドウ位置・大きさがあればそちらを優先する。
            .with_inner_size([1100.0, 650.0])
            .with_min_inner_size([770.0, 440.0])
            // winitの固定コピーと重複登録しないよう、外部ドロップはDesktopで受け取る。
            .with_drag_and_drop(false),
        clipboard_shortcuts: false,
        ..Default::default()
    };
    if let Some(icon) = APP_ICON.as_ref() {
        options.viewport = options.viewport.with_icon(icon.clone());
    }
    // GPU・ウィンドウの初期化と並行して、フォルダー列挙、設定読み込み、ドライブ取得を進める。
    let workers = Workers::prepare();
    let fonts = workers.preload(view::common_fonts);
    let restored_window = received.as_ref().and_then(|(session, _, _)| session.window);
    let (mut explorer, incoming) = if let Some((session, source, baseline)) = received {
        let Some(explorer) = Explorer::receive_session(session, baseline, &workers) else {
            // 比較基準の引き継ぎに失敗したら受領通知を返さず、元の窓を維持する。
            return;
        };
        (explorer, source)
    } else {
        let mut explorer = Explorer::create(initial);
        explorer.update(Message::Start, &workers);
        (explorer, None)
    };
    let before_ui = start.elapsed();
    let result = eframe::run_native(
        "Fast Explorer",
        options,
        Box::new(move |cc| {
            workers.attach(cc.egui_ctx.clone());
            let ready = start.elapsed();
            let launch = desktop::Launch::begin(cc);
            // 先に届いた設定は、eguiが最初の描画領域とテーマを決める前に反映する。
            let placement = explorer.poll_settings(&workers).or(restored_window);
            let restored = start.elapsed();
            if let Some(point) = drop_position {
                session::position_at_drop(cc, point);
            } else if let Some(window) = placement {
                window.restore(cc, true);
            }
            explorer.display_language.activate();
            let placed = start.elapsed();
            // ワーカーの起動失敗時にも、従来の方法でフォントを読み込み日本語表示を保つ。
            view::install_prepared_fonts(
                &cc.egui_ctx,
                fonts.recv().unwrap_or_else(|_| view::common_fonts()),
            );
            view::enable_symbol_fallback(&cc.egui_ctx);
            if explorer.probe.path.is_some() {
                let installed = start.elapsed();
                if let Some(gl) = cc.gl.as_ref() {
                    use eframe::glow::{HasContext, RENDERER};
                    // 描画環境に接続済みの作成コールバック内でだけ問い合わせる。
                    let renderer = unsafe { gl.get_parameter_string(RENDERER) };
                    explorer
                        .probe
                        .write(&format!("renderer,{renderer},vsync={}", !compare_vsync));
                }
                explorer.probe.write(&format!(
                    "startup,{:.3},{:.3}",
                    ready.as_secs_f64() * 1000.0,
                    start.elapsed().as_secs_f64() * 1000.0
                ));
                // main開始からの累積値。描画環境、設定反映、窓配置と書体の待ち時間を分ける。
                explorer.probe.write(&format!(
                    "startup_stages,{:.3},{:.3},{:.3},{:.3},{:.3}",
                    before_ui.as_secs_f64() * 1000.0,
                    ready.as_secs_f64() * 1000.0,
                    restored.as_secs_f64() * 1000.0,
                    placed.as_secs_f64() * 1000.0,
                    installed.as_secs_f64() * 1000.0
                ));
            }
            let mut desktop = desktop::Desktop::new(explorer, workers, incoming, launch);
            desktop.store_restart = store_restart;
            Ok(Box::new(desktop))
        }),
    );
    if let Err(error) = result {
        if let Some(path) = std::env::var_os("FAST_EXPLORER_ERROR_LOG") {
            let _ = std::fs::write(path, error.to_string());
        }
        std::process::exit(1);
    }
}
