//! GPUI 版の入口。既存のファイル操作・アーカイブ・表示言語を同じ実装から使う。
#![windows_subsystem = "windows"]

pub mod archive;
mod background_design;
pub mod cloud;
mod completion;
#[path = "app/cut/monitor.rs"]
mod cut;
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "地域変更通知とプロパティの日付は通常版だけが使用")
)]
pub mod dates;
#[path = "file_drop/paths.rs"]
pub mod file_drop;
#[path = "gpui/mod.rs"]
mod gui;
#[path = "transfer/roots.rs"]
mod transfer;
#[path = "worker/task.rs"]
pub mod worker;
pub mod tags {
    mod paths;
    pub(crate) mod sqlite {
        pub(crate) mod reading;
    }
    pub(crate) use paths::key;
}
mod app {
    pub(crate) use crate::gui::watch;
}
mod icon_worker;
// 片方の UI だけで使う操作も同じ履歴形式で扱う。通常版では全項目を検査する。
#[expect(dead_code, reason = "タグ付き移動やコマンドの一部は通常版で使用")]
pub mod journal;
pub mod interop {
    pub mod file;
    pub mod quick_access;
    pub mod values;
}
pub use interop::file as json_file;
pub mod language;
pub mod network;
mod preview_content;
mod property_info;
mod recycle_order;
mod sections;
#[path = "window_transfer/single_tab.rs"]
mod single_tab;
#[path = "window_transfer/transport.rs"]
mod tab_transport;
mod window_identity;

pub mod preferences {
    pub mod colors;
    pub mod density;
    pub mod menu;
    mod recent;
    pub use recent::RecentFolderLimit;
    pub mod toolbar;
    pub use density::Density;
    // 共通パレットを GPUI の rgb に直接渡せるよう、色を 0xRRGGBB で保持する。
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct SchemeColor(pub u32);
    impl SchemeColor {
        pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
            Self(u32::from_be_bytes([0, r, g, b]))
        }
        pub const fn r(self) -> u8 {
            self.0.to_be_bytes()[1]
        }
        pub const fn g(self) -> u8 {
            self.0.to_be_bytes()[2]
        }
        pub const fn b(self) -> u8 {
            self.0.to_be_bytes()[3]
        }
    }
}

fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new(network::ARG)) {
        if network::serve().is_err() {
            std::process::exit(1)
        }
        return;
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new(icon_worker::ARG)) {
        let _ = icon_worker::serve();
        return;
    }
    gui::run();
}
