//! Cargoがビルド時に実行する処理。Windows用のマニフェストとアイコンを実行ファイルに埋め込む。
use std::{env, path::PathBuf, process::Command};

fn main() {
    // Windowsのエクスプローラーはexe内のリソースから表示倍率に合う絵を選ぶ。
    println!("cargo:rerun-if-changed=assets/FastExplorer.ico");
    println!("cargo:rerun-if-changed=assets/FastExplorer.rc");
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let sdk = find_msvc_tools::find_windows_sdk(&arch).expect("Windows SDK が必要です");
    let rc = sdk
        .path()
        .map(|dir| dir.join("rc.exe"))
        .find(|path| path.is_file())
        .expect("Windows SDK の rc.exe が見つかりません");
    let icon = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("FastExplorer.res");
    let status = Command::new(rc)
        .current_dir("assets")
        .args(["/nologo", "/fo"])
        .arg(&icon)
        .arg("FastExplorer.rc")
        .status()
        .expect("リソースコンパイラを起動できません");
    assert!(status.success(), "アイコンの埋め込みに失敗しました");
    println!("cargo:rustc-link-arg-bin=FastExplorer={}", icon.display());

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
