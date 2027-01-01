//! Cargoがビルド時に実行する処理。Windows用のマニフェスト、アイコン、バージョンを埋め込む。
use std::{env, fs, path::PathBuf, process::Command};

#[path = "build/icon.rs"]
mod icon;

fn main() {
    // Cargo.toml のバージョンを「設定」と Windows のプロパティで共有する。
    // Windows の数値欄は 4 要素なので、末尾のリビジョンだけテンプレート側で 0 を補う。
    let version = env!("CARGO_PKG_VERSION");
    let numbers = [
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH"),
    ];
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let manifest = out.join("FastExplorer.manifest");
    let resource = out.join("FastExplorer.rc");
    let compiled = out.join("FastExplorer.res");
    println!("cargo:rerun-if-changed=src/FastExplorer.manifest.in");
    println!("cargo:rerun-if-changed=assets/FastExplorer.rc.in");
    fs::write(
        &manifest,
        include_str!("src/FastExplorer.manifest.in").replace("@VERSION@", &numbers.join(".")),
    )
    .expect("マニフェストを生成できません");
    fs::write(
        &resource,
        include_str!("assets/FastExplorer.rc.in")
            .replace("@NUMERIC_VERSION@", &numbers.join(","))
            .replace("@VERSION@", version),
    )
    .expect("バージョン情報を生成できません");

    // Windowsのエクスプローラーはexe内のリソースから表示倍率に合う絵を選ぶ。
    println!("cargo:rerun-if-changed=assets/FastExplorer.png");
    icon::generate(&out).expect("アイコンを生成できません");
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let sdk = find_msvc_tools::find_windows_sdk(&arch).expect("Windows SDK が必要です");
    let rc = sdk
        .path()
        .map(|dir| dir.join("rc.exe"))
        .find(|path| path.is_file())
        .expect("Windows SDK の rc.exe が見つかりません");
    let status = Command::new(rc)
        .current_dir(&out)
        .args(["/nologo", "/fo"])
        .arg(&compiled)
        .arg(&resource)
        .status()
        .expect("リソースコンパイラを起動できません");
    assert!(status.success(), "リソースのコンパイルに失敗しました");
    // 比較する両方の EXE でアイコン、DPI、長いパスの設定をそろえる。
    for bin in ["FastExplorer", "FastExplorerGpui"] {
        println!("cargo:rustc-link-arg-bin={bin}={}", compiled.display());
        println!("cargo:rustc-link-arg-bin={bin}=/MANIFEST:EMBED");
        println!(
            "cargo:rustc-link-arg-bin={bin}=/MANIFESTINPUT:{}",
            manifest.display()
        );
    }
    // GPUI は TaskDialogIndirect をインポートする。v6 がないと main の前に終了する。
    println!(
        "cargo:rustc-link-arg-bin=FastExplorerGpui=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"
    );
}
