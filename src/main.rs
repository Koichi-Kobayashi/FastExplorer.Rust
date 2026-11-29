//! Fast Explorerの起動処理。画面と状態管理はWindows Reactorに引き渡す。

// Windowsでアプリを起動したとき、背後にコンソールウィンドウを開かない。
#![windows_subsystem = "windows"]

mod app;
mod context_menu;
mod keyboard;
mod view;

fn main() {
    // 実行ファイルの後ろにフォルダーを指定できる。省略時の行き先は app.rs で決める。
    // args_os() を使い、Windowsのパスを受け取る時点でUTF-8の文字列に変換しない。
    let initial = std::env::args_os()
        .nth(1)
        .map(|path| std::path::absolute(&path).unwrap_or_else(|_| path.into()));
    // Explorerを最上位の部品として起動し、ウィンドウが閉じるまで画面のイベントを処理する。
    if let Err(error) = windows_reactor::App::run_component::<app::Explorer>(initial) {
        if let Some(path) = std::env::var_os("FAST_EXPLORER_ERROR_LOG") {
            let _ = std::fs::write(path, error.to_string());
        }
        std::process::exit(1);
    }
}
