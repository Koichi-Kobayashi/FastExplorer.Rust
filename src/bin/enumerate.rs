//! 画面を起動せず、フォルダーの読み込み方式と並べ替えにかかる時間を比較する。

use fast_explorer::entries::{Method, Sort, enumerate, sort_indices};
use std::{io, path::PathBuf, time::Instant};

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let path = PathBuf::from(
        args.next()
            .ok_or_else(|| io::Error::other("usage: enumerate <folder> [repeats]"))?,
    );
    let repeats = args
        .next()
        .map_or(Ok(9), |n| n.to_string_lossy().parse::<usize>())
        .map_err(io::Error::other)?;
    let methods = [
        (Method::Std, "std"),
        (Method::Find, "find"),
        (Method::Basic, "basic"),
        (Method::Large, "large"),
    ];
    println!("repeat,method,entries,enumerate_ms,sort_ms");
    // 最初の一巡はウォームアップ。毎回、方式を試す順番をずらして順序の影響を抑える。
    for repeat in 0..=repeats {
        for offset in 0..methods.len() {
            let (method, label) = methods[(repeat + offset) % methods.len()];
            let start = Instant::now();
            let entries = enumerate(&path, method, || false)?;
            let listed = start.elapsed();
            let start = Instant::now();
            let order = std::hint::black_box(sort_indices(&entries, Sort::default()));
            let sorted = start.elapsed();
            if repeat > 0 {
                println!(
                    "{repeat},{label},{},{:.3},{:.3}",
                    order.len(),
                    listed.as_secs_f64() * 1000.0,
                    sorted.as_secs_f64() * 1000.0
                );
            }
        }
    }
    Ok(())
}
