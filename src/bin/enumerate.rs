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
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--reverse")) {
        return compare_reverse(&path, repeats);
    }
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

// 同じデータと同じ降順を使って「再ソート」と「区間反転」だけを比較する。
// 先に作った昇順の配列は、画面がすでに持っている一覧に相当する。
fn compare_reverse(path: &std::path::Path, repeats: usize) -> io::Result<()> {
    let entries = enumerate(path, Method::Basic, || false)?;
    let ascending = sort_indices(&entries, Sort::default());
    let descending = Sort {
        descending: true,
        ..Default::default()
    };
    println!("repeat,method,entries,elapsed_ms");
    for repeat in 0..=repeats {
        let mut previous = None;
        for offset in 0..2 {
            let reverse = (repeat + offset) % 2 == 0;
            let start = Instant::now();
            let result = if reverse {
                fast_explorer::entries::reverse_sections(&entries, &ascending)
            } else {
                sort_indices(&entries, descending)
            };
            let elapsed = start.elapsed();
            if let Some(reference) = previous {
                assert_eq!(result, reference, "降順の結果が異なります");
            }
            if repeat > 0 {
                let method = if reverse { "reverse" } else { "sort" };
                println!(
                    "{repeat},{method},{},{:.4}",
                    result.len(),
                    elapsed.as_secs_f64() * 1000.
                );
            }
            previous = Some(result);
        }
    }
    Ok(())
}
