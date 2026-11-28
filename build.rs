//! Cargoがビルド時に実行する処理。Windows用のマニフェストをFastExplorer.exeに埋め込む。

fn main() {
    // マニフェストには、高DPIの画面や長いファイルパスへの対応をWindowsに伝える設定がある。
    println!("cargo:rerun-if-changed=src/FastExplorer.manifest");
    let manifest =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/FastExplorer.manifest");
    println!("cargo:rustc-link-arg-bin=FastExplorer=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-bin=FastExplorer=/MANIFESTINPUT:{}",
        manifest.display()
    );
}
