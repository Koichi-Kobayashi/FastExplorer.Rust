//! タスクバーの実寸で、フォルダーのタブと細い縁が残ることを確認する。
#[test]
fn window_and_executable_use_the_same_outlined_folder() {
    let ico = include_bytes!(concat!(env!("OUT_DIR"), "/FastExplorer.ico"));
    let small = include_bytes!(concat!(env!("OUT_DIR"), "/window-icon.png"));
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut checked = Vec::new();
    for entry in ico[6..6 + count * 16].as_chunks::<16>().0 {
        let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
        let length = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
        let png = &ico[offset..offset + length];
        let icon = image::load_from_memory_with_format(png, image::ImageFormat::Png)
            .unwrap()
            .into_rgba8();
        let n = icon.width();
        assert_eq!(icon.height(), n);
        assert_eq!(entry[0], n as u8);
        if n == 32 {
            assert_eq!(png, small);
        }
        // 角は透明なまま。上端の左右の段差と、横長に見えない縦横比を検査する。
        assert_eq!(icon[(0, 0)][3], 0);
        let top = |x| (0..n).find(|&y| icon[(x, y)][3] >= 128).unwrap();
        let x = n / 4;
        let y = top(x);
        assert!(top(3 * x) >= y + n / 10, "tab at {n}px");
        let height = (0..n).filter(|&j| icon[(x, j)][3] >= 128).count();
        let width = (0..n).filter(|&i| icon[(i, n / 2)][3] >= 128).count();
        assert!(
            width.abs_diff(height) <= 2.max(width / 20),
            "shape at {n}px"
        );
        // 元の青いタブの外に白い縁を載せるのは、縮小で輪郭が消えるときだけ。
        let rim = (0..n / 4).any(|j| {
            let [r, g, b, a] = icon[(x, j)].0;
            // 16px では同じ画素に青と縁の白が混ざる。青い面の赤成分は最大でも約128。
            a > 32 && r > 135 && g > 170 && b > 180
        });
        if n <= 24 || n >= 48 {
            assert_eq!(rim, n <= 24, "outline at {n}px");
        }
        // 実際の暗いタスクバー (#1C1C1C) に合成した上端の明るさで判定する。
        let bright = (0..=y + 1).any(|j| {
            let [r, g, b, a] = icon[(x, j)].0.map(u32::from);
            let luma = (r * 21 + g * 72 + b * 7) / 100;
            (luma * a + 28 * (255 - a)) / 255 >= 140
        });
        assert!(bright, "edge at {n}px");
        // 縮小しても手前の面の左上に光が残り、右下に向かって青が深くなる。
        let front = |x, y| {
            let [r, g, b, _] = icon[(x, y)].0.map(u32::from);
            assert!(r < g && g < b, "blue front at {n}px");
            (r * 21 + g * 72 + b * 7) / 100
        };
        let upper = n * 46 / 100;
        let lower = n * 78 / 100;
        let light = front(x, upper);
        assert!(
            light >= front(3 * x, upper) + 20,
            "horizontal shading at {n}px"
        );
        assert!(
            light >= front(3 * x, lower) + 70,
            "diagonal shading at {n}px"
        );
        checked.push(n);
    }
    assert_eq!(checked, [256, 128, 96, 64, 48, 40, 32, 24, 20, 16]);
}
