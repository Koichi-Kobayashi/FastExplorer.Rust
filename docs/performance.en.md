# Performance measurements

<p align="center">
  <a href="performance.md">日本語</a> &nbsp;·&nbsp;
  <strong>English</strong> &nbsp;·&nbsp;
  <a href="performance.zh-CN.md">简体中文</a> &nbsp;·&nbsp;
  <a href="performance.es.md">Español</a> &nbsp;·&nbsp;
  <a href="performance.de.md">Deutsch</a> &nbsp;·&nbsp;
  <a href="performance.fr.md">Français</a> &nbsp;·&nbsp;
  <a href="performance.ko.md">한국어</a> &nbsp;·&nbsp;
  <a href="performance.hi.md">हिन्दी</a>
</p>

[README](../README.en.md) · [User guide](guide.en.md) · [Changelog](../CHANGELOG.en.md) · [WPF porting progress](feature-matrix.en.md)

[Tab restoration](#restore-tabs) · [Copy history](#copy-history) · [100,000 items](#100k) · [Legacy Windows Reactor](#reactor) · [Post-audit tests](#after-audit)

[Measurements before and after enabling shared settings](#shared-settings)

## 2026-12-31 — Restoring sort order, filters and window placement

We put the previous build `21457bc` and the current Release build in separate folders containing only the executable. Each run had its own settings on the same PC with the same 23 tabs as in the full-exit test below. We discarded one warm-up per build and condition, alternated the order and waited for each process to exit. OS caches stayed intact. For the six instrumented runs, P95 equals the maximum.

### Normal startup and first layout

With instrumentation off, an external timer ran from the launch request until the saved-size window was visible and DWM stopped hiding it. For the first 10 pairs the medians were 757.73 ms before and 786.90 ms after. Starting the other build first for 12 further pairs gave 759.57 ms before and 731.54 ms after.

| Normal startup (22 runs each) | Median (ms) | P95 (ms) | Max (ms) | Working Set (MiB) | Private Bytes (MiB) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Before | 759.57 | 901.21 | 910.16 | 143.50 | 141.63 |
| After | 754.22 | 870.57 | 890.29 | 142.81 | 141.65 |

The new build was faster in 13 of 22 pairs. The overall median difference of about 5 ms is too small relative to run-to-run variation to infer a perceptible improvement. P95 is the 21st sorted value. Memory figures are medians about 650 ms after detection. Input response and first launch after an OS reboot remain unmeasured.

For normal windows, placement and size are applied while hidden and eframe shows the window after the first draw. Maximized windows and settings arriving later follow the previous behavior. Both states retained bounds and selected tabs across a restart.

Separate instrumented launches ran six times per condition. We tested ordinary Details and a split with `Sample1*` sorted by modification time descending on the left and `Sample2*` by size descending on the right. Starting with `Sample1.txt`, we created 1,000 files on the left and 100 on the right. First layout counted as complete when both lists had all entries and rows to draw. Times run until an external observer saw both publication logs and the uncloak log.

| Condition | Before, median / max (ms) | After, median / max (ms) | Both lists ready at first layout |
| --- | ---: | ---: | ---: |
| Name ascending | 559.64 / 751.04 | 536.65 / 726.34 | 6/6 → 6/6 |
| Filtered, descending | 572.73 / 648.51 | 537.22 / 576.18 | 0/6 → 6/6 |

Restoring filters and descending order changed the first draw from 0 rows on either side to 34 left and 11 right. The selected tab's settings now apply before preloading in other views too. Sorting by tag, virtual paths, UNC and hidden tabs remain excluded.

With names ascending, applying position and language fell from a median of 60.64 ms to 2.16 ms. Showing the window still takes time after drawing, so that saving doesn't carry over directly to total startup. Graphics setup took a median 349.08 ms before and 331.29 ms after, even though its implementation didn't change.

### Many saved per-folder column widths

We measured just the UI-thread merge of 10,000 legacy records and shared widths for 10,000 other folders. Arrays represented data already read from SQLite. No user database was involved. Both implementations retain at most 10,000 entries.

| Merge strategy | Median (ms) | Max (ms) |
| --- | ---: | ---: |
| Scan all entries for the oldest on each insertion | 242.160 | 246.031 |
| Sort once by last update only when over the limit | 2.663 | 2.826 |

We ran `cargo test --release --bin FastExplorer columns::tests::measure_width_import -- --exact --ignored --nocapture --test-threads=1` six times per method. Retained locations, widths and update order matched every time. A separate regression test covers overlapping local and shared settings. The new sort is skipped below or at the limit. These timings don't predict the saving on a normal launch.

<a name="restore-tabs"></a>

## 2026-12-31 — Restoring tabs after fully exiting

Windows 11 x64, AMD Radeon(TM) Graphics, Release, VSync on. After each process exited we started a new one with no arguments and fresh isolated settings. The 1,814 × 980 window used light mode, Japanese, vertical tabs, a background image, 13 tabs on the left, 10 on the right, 2 groups and 1 lock. Selected folders (8th left, 4th right) held 1,000 and 100 empty files respectively. The others were empty. No user files or personal background were used.

We dropped one warm-up per build, rotated launch order and measured nine times each without clearing OS caches. Rounding the P95 rank up makes it the maximum. The local v0.3.1 distribution build and development build traded places across runs, with no consistent regression since release.

### Normal startup without instrumentation

Polling externally about every 4 ms, we timed from launch request until the process window was visible at its saved size and DWM cloaking (`DWMWA_CLOAKED`) cleared. Each run verified the transition and the saved tab count, groups, split and active positions on exit. Memory is the median about 650 ms after detection.

| Release build | Median time to visibility (ms) | P95 and max (ms) | Working Set (MiB) | Private Bytes (MiB) |
| --- | ---: | ---: | ---: | ---: |
| Local v0.3.1 distribution build | 743.01 | 991.50 | 141.44 | 140.49 |
| Before `c3e37d5` | 656.91 | 792.64 | 142.77 | 141.91 |
| After | 609.69 | 748.80 | 146.79 | 145.69 |

Only the new build ran from the standard build directory in this test. Memory rose by about 4 MiB. We repeated with just the executables in dedicated folders, alternating order over 10 runs per build after one warm-up.

| Retest with matching deployment | Median time to visibility (ms) | P95 and max (ms) | Working Set (MiB) | Private Bytes (MiB) |
| --- | ---: | ---: | ---: | ---: |
| Before | 739.85 | 943.25 | 149.18 | 141.93 |
| After | 733.61 | 1,045.59 | 149.03 | 141.67 |

The memory gap was under 1 MiB on retest. The new build won 7 of 10 pairs by about 6 ms across medians. Variation prevents attributing the memory difference to location or claiming a noticeable startup gain.

### Separate instrumented runs

We set `FAST_EXPLORER_BENCHMARK=startup` and `FAST_EXPLORER_METRICS`. This mode bypasses the background-window lookup and post-display notification. The external timer stops after both `list_published` entries and the main `reveal`. Internal columns report medians. Graphics setup spans main to the eframe creation callback. Initial settings include applying settings, restoring position, configuring fonts and logging graphics details afterward.

| Release build | Median until both lists and uncloak (ms) | P95 and max (ms) | Graphics setup (ms) | Initial settings (ms) | Both lists ready at first layout |
| --- | ---: | ---: | ---: | ---: | ---: |
| Local v0.3.1 distribution build | 592.34 | 789.22 | 367.81 | 85.24 | 0/9 |
| Before `c3e37d5` | 653.58 | 971.04 | 402.32 | 95.40 | 0/9 |
| After | 590.30 | 1,032.90 | 392.40 | 69.08 | 9/9 |

- Before, the first layout contained 1,000 entries on the left and 0 on the right. Preloading the active right tab and collecting results before the first draw gave 1,000 left and 100 right every time. Those are totals, with only 34 rows per pane drawn. This revision excluded hidden tabs and panes, UNC, virtual paths, filters and nondefault sorting from preloading.
- An existing worker loads common fonts alongside graphics setup. The new `startup_stages` reports cumulative milliseconds from main to just before calling eframe, callback entry, receipt of settings, application of position and language, and completion of font setup. The last two intervals had medians of 63.99 ms and 0.05 ms, including the wait for fonts.
- Graphics setup took 757.13 ms in the longest run. Results vary too much to guarantee faster starts. Physical presentation, first visible response to input, first launch after reboot and real sync or network locations weren't timed.

## 2026-12-30 — Rust-only startup and tab actions with 10,000 files

Release equivalent to Rust `5724f63` (20,626,432 bytes, production code `a8c061c`), Windows 11 x64, AMD Radeon(TM) Graphics, initial size 1,100 × 650. We passed a dedicated folder with 10,000 files generated like `New-BenchmarkData.ps1` and used new isolated settings each time. We dropped one warm-up per condition and kept OS caches. These runs don't compare with WPF or the previous build.

### Startup and first list

With `scripts/Measure-Rust.ps1 -Folder $folder -Repeats 5`, all five first layouts drew 19 of 10,000 rows. At five runs, rounding up the P95 rank gives the maximum.

| Metric | Median | P95 and max |
| --- | ---: | ---: |
| App start to graphics setup (ms) | 482.41 | 726.28 |
| App start to font setup (ms) | 509.62 | 781.98 |
| Launch request to list publication log detected (ms) | 608.11 | 990.62 |
| Time to main window uncloak, internal (ms) | 687.82 | 1,022.85 |
| File enumeration (ms) | 30.00 | 43.14 |
| Sort (ms) | 4.77 | 6.18 |
| Main process working set (MiB) | 135.41 | 136.74 |
| Main process private bytes (MiB) | 131.75 | 131.90 |
| Cumulative main process CPU time (ms) | 1,093.75 | 1,359.38 |
| Icon process working set (MiB) | 38.89 | 38.97 |
| Icon process private bytes (MiB) | 8.62 | 8.73 |

We sampled memory and CPU about one second after detecting both list publication and a window. Auxiliary handles can appear early, and list publication precedes uncloaking. Neither establishes when the app appeared on screen or responded to the first input.

This exceeded the targets of 300 ms warm startup and 100 MB main working set. Enumeration and sorting overlap graphics setup. Reaching the initialization callback took a median 482 ms. The next step is to isolate early costs such as window creation and OpenGL setup.

### Cached tab switching and scrolling

We ran `scripts/Measure-Interaction.ps1 -Folder $folder -Repeats 3` with defaults and then the benchmark-only `-NoVsync`. Each run loaded the same list in two tabs, waited one second, switched 24 times and scrolled for 180 frames at three rows per frame. All 72 switch and 540 scroll samples per condition drew 19 rows.

| VSync | Action | Median UI processing (ms) | Median until next frame starts (ms) | Same interval, P95 (ms) | Same interval, max (ms) |
| --- | --- | ---: | ---: | ---: | ---: |
| On | Switch tabs | 0.57 | 31.56 | 43.39 | 48.35 |
| On | Scroll | 0.74 | 32.19 | 41.78 | 49.77 |
| Off | Switch tabs | 0.59 | 2.22 | 20.27 | 31.85 |
| Off | Scroll | 0.73 | 2.60 | 21.35 | 30.41 |

With defaults, scroll intervals exceeded the 16.7 ms budget for 60 FPS. Median UI work was similar, but time to the next frame differed. P95 exceeded 16.7 ms even without sync. We retained the defaults since power and visual quality haven't been assessed. These are app and frame intervals, excluding device and display latency.

<a name="copy-history"></a>

## 2026-12-27 — Cost of recording copy history

We instrumented Rust `7469294` on Windows 11 x64, Release, using isolated local temporary folders. Both cases use the same Windows Shell batch copy without Windows undo history. App history adds staging, hashing after the copy, parent checks, final placement and cleanup. The difference includes more than hashing and can't establish WPF performance or UI responsiveness.

| Input | Condition | Median (ms) | P95 and max (ms) |
| --- | --- | ---: | ---: |
| 4 KiB × 100 | Shell only | 2,617.556 | 3,062.709 |
| 4 KiB × 100 | With history | 3,018.008 | 3,246.377 |
| 16 MiB × 1 | Shell only | 346.794 | 383.472 |
| 16 MiB × 1 | With history | 427.611 | 714.532 |

After one warm-up per condition, six runs reused the same input and alternated which condition ran first. Each output folder was new and empty. Data generation, count checks and byte comparisons of all files were outside timing. The median averages ranks 3 and 4. Nearest-rank P95 is rank 6, the maximum.

The median gap was about 400 ms (15.3%) for 100 files and 81 ms (23.3%) for 16 MiB. The Shell alone took over two seconds for 100 files, making batching important. History runs at 16 MiB took up to nearly 715 ms. Antivirus and OS cache effects weren't isolated.

Redo now batches Shell calls for items sharing source and destination folders as well. The table measures the original copy.

Repeated tests found a previous creation time could reappear on final placement despite matching IDs, modification times, sizes and attributes. Following [Microsoft's account of filesystem tunneling](https://devblogs.microsoft.com/oldnewthing/20050715-14/?p=34923), we recheck identity and attributes immediately after publication and record the final creation time. The content hash captured before publication stays unchanged.

```powershell
cargo test --release --bin FastExplorer measure_copy_history -- --ignored --nocapture --test-threads=1
```

<a name="100k"></a>

## 2026-12-27 — Retest with 100,000 items after porting

Rust `2ff73ad`, Windows 11 x64, Release, AMD Radeon(TM) Graphics, VSync and Shell icons enabled. WPF stayed open. After building and testing, we ran `scripts/Measure-Rust.ps1 -Folder $folder -RestoreSession -Repeats 5` with the same dedicated 100,000-item folder as the preload comparison below. Each isolated profile had one Details tab sorted by name ascending. After one warm-up, we recorded five warm runs. P95 is the fifth sorted value, the maximum.

| Observation | Median | P95 and max |
| --- | ---: | ---: |
| Launch request to window handle detected (ms) | 63.590 | 69.653 |
| Launch request to list draw log detected (ms) | 500.925 | 556.547 |
| Start of main to graphics attachment (ms) | 391.735 | 456.458 |
| Start of main to font setup (ms) | 413.172 | 476.216 |
| List publication, internal (ms) | 441.662 | 501.865 |
| Enumeration (ms) | 269.252 | 332.449 |
| Sort (ms) | 41.053 | 42.033 |
| Launch request to memory and CPU sample (ms) | 1,505.214 | 1,566.902 |
| Main process working set (MiB) | 151.422 | 155.391 |
| Main process private bytes (MiB) | 154.988 | 155.293 |
| Cumulative main process CPU time (ms) | 1,171.875 | 1,250.000 |
| Icon process working set (MiB) | 35.234 | 35.277 |
| Icon process private bytes (MiB) | 7.992 | 8.031 |
| Cumulative icon process CPU time (ms) | 875.000 | 937.500 |

Request-to-draw-log times were 556.547, 500.925, 479.946, 509.406 and 491.898 ms in run order. The executable was 15,234,560 bytes. All five first layouts had 8 navigation entries, 3 drives and 100,000 items, with 24 rows to draw. A window handle doesn't establish visibility. The draw log marks assembly of drawing commands, excluding screen presentation and response to input.

Both targets, 300 ms and 100 MB working set, were exceeded. Enumeration plus sorting took less than graphics attachment every time and ran concurrently with it. Future tests should separate graphics setup from the first draw and break down font and rendering memory. The earlier 473.000 ms result came from a different test date. The effect of each new feature is unknown.

The difference from current WPF under identical conditions is unknown. The [WPF report](https://github.com/Koichi-Kobayashi/FastExplorer/blob/6dd0b8c/docs/performance-product-20261220-ja.md) measures startup with 100 files and post-start navigation with 100,000. To protect existing WPF settings, use the isolated build in the [WPF test instructions](https://github.com/Koichi-Kobayashi/FastExplorer/blob/6dd0b8c/scripts/PerfProduct/README.md) and match the timing boundaries for both apps.

## Session restore and first layout with 100,000 items

We measured `dab9b22` then the Release build with preloading on the same Windows 11 x64 PC, folder and window size. With no arguments, each isolated profile restored one Details tab sorted by name ascending. Shell icons and default VSync were on. WPF stayed open. Each build ran five times warm after one practice launch. Values are medians with P95 and maximum in parentheses.

| Observation | Before | After |
| --- | ---: | ---: |
| Launch request to window handle detected (ms) | 59.340 (70.424) | 63.946 (67.711) |
| Launch request to list draw log detected (ms) | 870.249 (997.563) | 473.000 (581.093) |
| Start of main to graphics attachment (ms) | 341.771 (399.834) | 376.932 (492.078) |
| Enumeration (ms) | 373.013 (467.882) | 272.615 (347.509) |
| Sort (ms) | 50.145 (63.424) | 38.921 (50.145) |
| Main process working set (MiB) | 154.867 (155.461) | 155.160 (156.645) |
| Main process private bytes (MiB) | 155.336 (156.047) | 155.102 (155.285) |
| Icon worker working set (MiB) | 35.340 (36.105) | 35.133 (35.930) |
| Main process CPU time (ms) | 1328.125 (1515.625) | 1109.375 (1406.250) |
| Memory and CPU sample after launch request (ms) | 1877.546 (2012.149) | 1483.607 (1591.038) |
| Executable (bytes) | 13,626,368 | 13,597,184 |

With preloading, all five first layouts had 8 navigation entries, 3 drives, 100,000 items and 24 rows to draw. Late results are collected from the same request without blocking the UI. The first record marks drawing command construction. Actual monitor presentation wasn't timed.

Overlapping enumeration with window setup made the list available sooner. Enumeration itself also varied with run order and OS caching. We missed the 300 ms and 100 MB main-process targets. Graphics setup alone took over 300 ms at the median. We sampled CPU and memory about one second after each build published its list. Direct WPF comparison and cold startup were outside this test.

```powershell
pwsh -File scripts/Measure-Rust.ps1 -Folder $Folder -RestoreSession -Repeats 5
```

<a name="sort-100k"></a>

## Reversing the Name sort from ascending to descending

On Windows 11 x64, Release, we enumerated the same 100,000 real files below once, then reversed the in-memory name ordering. We alternated execution order over 15 measured runs after one warm-up. All indices matched every time.

| Method | Median | p95 | Max |
| --- | ---: | ---: | ---: |
| Repeat natural comparison for all entries | 41.1011 ms | 52.4644 ms | 52.4644 ms |
| Reverse indices separately for folders and files | 0.5998 ms | 0.8736 ms | 0.8736 ms |

We adopted range reversal when only direction changes on the same column. P95 is rank 15 of 15. Timing ends with the order array, excluding background waits, aggregation, filtering and drawing. This doesn't measure initial sorting or compare with WPF.

```powershell
cargo run --release --bin enumerate -- $Folder 15 --reverse
```

## After the custom title bar and themes (b7cdc5b)

Windows 11 x64, Release, default VSync, Shell icons enabled. WPF stayed open. Each script used the 100,000-item folder below and isolated settings for one warm-up and five runs. Executable size was 10,484,736 bytes.

| Observation | Median | P95 = max |
| --- | ---: | ---: |
| Launch request to MainWindowHandle detected (ms) | 79.584 | 86.475 |
| Start of main to graphics attachment (ms) | 455.738 | 536.632 |
| Start of main to font setup complete (ms) | 477.349 | 561.606 |
| Launch request to list draw log detected (ms) | 561.413 | 646.510 |
| Startup enumeration (ms) | 297.755 | 392.247 |
| Startup sort (ms) | 44.229 | 52.127 |
| Memory sample after launch request (ms) | 1,573.436 | 1,660.969 |
| Main process working set (MiB) | 153.840 | 154.105 |
| Main process private bytes (MiB) | 155.191 | 155.477 |
| Cumulative main process CPU time (ms) | 1,171.875 | 1,468.750 |
| Icon worker working set (MiB) | 34.898 | 35.750 |
| Icon worker private bytes (MiB) | 7.996 | 8.543 |
| Cumulative icon worker CPU time (ms) | 796.875 | 906.250 |

| Action | Samples | List processing in ms (median / P95 / max) | Until next pass starts in ms (median / P95 / max) |
| --- | ---: | ---: | ---: |
| Cached tab switch | 120 | 0.699 / 0.973 / 1.481 | 28.322 / 43.830 / 52.566 |
| Scroll | 900 | 0.818 / 1.206 / 1.974 | 29.180 / 44.716 / 53.376 |

With the custom title bar, the first draw and all 1,020 actions drew 24 rows each. Graphics attachment alone took over 300 ms. Main working set and scroll intervals also exceeded targets. Enumeration and sorting overlap graphics setup, so don't sum them. Handles can precede visibility. Presentation, real input latency, cold starts and equivalent current WPF launches weren't measured.

## After adding Open with suggestions (ab5ed4d)

Windows 11 x64, Release, default VSync, Shell icons enabled. With WPF open we ran `Measure-Rust.ps1` and `Measure-Interaction.ps1` on the real folder used for 8557e72 below. Each condition used an isolated profile, one warm-up and five measured runs. Executable size was 10,188,800 bytes. Dimming cut items was added later.

| Observation (median / P95 = max) | 1,000 items | 100,000 items |
| --- | ---: | ---: |
| Launch request to MainWindowHandle detected (ms) | 70.992 / 79.275 | 79.039 / 93.040 |
| Start of main to graphics attachment (ms) | 497.002 / 597.359 | 516.787 / 718.981 |
| Start of main to font setup complete (ms) | 537.909 / 627.447 | 543.745 / 751.250 |
| Launch request to list draw log detected (ms) | 643.992 / 722.978 | 646.393 / 849.930 |
| Startup enumeration (ms) | 3.915 / 4.352 | 318.001 / 436.502 |
| Startup sort (ms) | 1.121 / 1.676 | 53.594 / 81.123 |
| Memory sample after launch request (ms) | 1,657.386 / 1,733.798 | 1,648.198 / 1,858.464 |
| Main process working set (MiB) | 132.508 / 133.863 | 155.629 / 156.703 |
| Main process private bytes (MiB) | 131.020 / 131.223 | 157.039 / 157.305 |
| Cumulative main process CPU time (ms) | 1,062.500 / 1,078.125 | 1,421.875 / 1,656.250 |
| Icon worker working set (MiB) | 35.477 / 35.594 | 35.484 / 35.602 |
| Icon worker private bytes (MiB) | 8.543 / 8.672 | 8.527 / 8.605 |
| Cumulative icon worker CPU time (ms) | 656.250 / 734.375 | 609.375 / 734.375 |

| Action with 100,000 items | Samples | List processing in ms (median / P95 / max) | Until next pass starts in ms (median / P95 / max) |
| --- | ---: | ---: | ---: |
| Cached tab switch | 120 | 0.773 / 1.061 / 1.939 | 32.325 / 38.157 / 45.522 |
| Scroll | 900 | 0.908 / 1.281 / 15.360 | 30.540 / 40.551 / 49.991 |

The first draw and every interaction drew 26 rows. Median scroll intervals exceeded 16.7 ms. Graphics attachment exceeded 300 ms and main working set exceeded 100 MB even at 1,000 files. Both list log detection and graphics attachment were slower than in 8557e72, but the different test dates prevent attributing this to specific features. Presentation, actual input response, cold startup and equivalent current WPF results weren't measured.

## Cached tabs and scrolling (instrumented 8557e72)

Windows 11 x64, Release, AMD Radeon(TM) Graphics OpenGL renderer. We opened the same 100,000-file folder in two tabs, waited one second after both lists loaded, then invoked the Ctrl+Tab action 24 times and scrolled 180 times at three rows per frame. We tested normal VSync first, then disabled it for diagnostics. Each condition had one warm-up and five runs, separate settings per process and WPF open.

| Action | Sync | Samples | List processing in ms (median / P95 / max) | Until next pass starts in ms (median / P95 / max) |
| --- | --- | ---: | ---: | ---: |
| Switch tabs | On | 120 | 0.731 / 1.033 / 1.344 | 32.814 / 37.261 / 45.021 |
| Scroll | On | 900 | 0.843 / 1.238 / 2.179 | 32.111 / 40.167 / 49.897 |
| Switch tabs | Off | 120 | 0.723 / 1.051 / 1.225 | 2.685 / 20.063 / 32.694 |
| Scroll | Off | 900 | 0.821 / 1.227 / 1.774 | 2.852 / 21.440 / 32.295 |

Every sample drew 26 rows. List processing starts just before applying the action and ends after pane work, including list and icon requests. The start-to-start interval runs to the same point in the next frame and includes rendering backend, event loop, waits and receipt of worker results. Physical keys, wheel inertia and display presentation weren't timed.

With defaults, median intervals exceeded the 16.7 ms budget for 60 FPS. VSync strongly affected waiting time, limiting gains from list optimization alone. Even without sync, P95 exceeded 16.7 ms and visual quality and power use weren't tested. We kept normal sync. Testing the 50 ms input-to-display tab target or 60 FPS requires presentation traces.

To reproduce with PowerShell 7, point `$folder` at the generated folder of 100,000 files. Find all frame samples in `measurements/interaction-*/samples.csv`.

```powershell
cargo build --release
.\scripts\Measure-Interaction.ps1 -Folder $folder -Repeats 5
.\scripts\Measure-Interaction.ps1 -Folder $folder -Repeats 5 -NoVsync
```

## After porting view modes and grouping (8557e72)

Windows 11 x64, Release, one Details pane, 1160 × 760 points, Shell icons enabled and WPF open. Same folders and scripts as the startup tests below, using isolated default profiles. One warm-up then five measurements per condition. Median / P95 (maximum). Executable size was 9,895,424 bytes.

| Observation | 1,000 items | 100,000 items |
| --- | ---: | ---: |
| Launch request to MainWindowHandle detected (ms) | 70.946 / 78.273 | 74.458 / 77.865 |
| Start of main to graphics attachment (ms) | 438.908 / 495.350 | 456.620 / 468.493 |
| Start of main to font setup complete (ms) | 463.990 / 520.036 | 476.115 / 490.009 |
| Launch request to list draw log detected (ms) | 546.107 / 603.676 | 554.868 / 575.595 |
| Rows drawn initially (all runs) | 26 | 26 |
| Startup enumeration (ms) | 4.127 / 5.078 | 278.463 / 302.453 |
| Startup sort (ms) | 1.439 / 1.849 | 43.718 / 48.954 |
| Memory sample after launch request (ms) | 1,547.704 / 1,609.934 | 1,574.838 / 1,592.838 |
| Main process working set (MiB) | 132.652 / 134.094 | 155.305 / 155.848 |
| Main process private bytes (MiB) | 130.980 / 131.145 | 156.914 / 157.320 |
| Cumulative main process CPU time (ms) | 968.750 / 1,093.750 | 1,328.125 / 1,375.000 |
| Icon worker working set (MiB) | 35.422 / 35.477 | 35.367 / 35.430 |
| Icon worker private bytes (MiB) | 8.477 / 8.523 | 8.488 / 8.492 |
| Cumulative icon worker CPU time (ms) | 593.750 / 640.625 | 562.500 / 562.500 |

Even for 100,000 entries the first draw covered 26 rows. Separately we opened Medium icons, jumped to item 100,000 with End, navigated in four directions and switched to Tiles. Grouping by type let us select just the 33,334 LOG items. After collapsing that group Ctrl+A selected 66,666 items.

Enumeration and sorting overlap graphics setup, so the times aren't additive. Even at 1,000 files, graphics attachment exceeded 300 ms and main working set 100 MB. Handle detection and draw logs are different milestones. Neither guarantees display completion or responsiveness. No matching WPF runs were made.

## Earlier real-file egui tests after porting row selection, tags and folder watching

Windows x64, Release, egui/eframe 0.38.1. Each launch used a specified folder, isolated defaults, 1160 × 760 points, one pane and Shell icons. The existing WPF window stayed open without further launches or settings changes. This cannot rank the two apps.

### Enumeration in isolation

In the same local folder we rotated four methods over nine runs each after one warm-up per method. Tables show milliseconds, median / P95 (maximum). P95 uses sorted rank `ceil(0.95 × runs)`, the maximum here. An incomplete first attempt was discarded because temporary cleanup had started removing files. Counts must now match or the test fails.

| Method | Enumerate 1,000 items | Enumerate 100,000 items | Sort 100,000 items by name |
| --- | ---: | ---: | ---: |
| read_dir | 4.295 / 4.832 | 253.267 / 376.242 | 38.135 / 49.691 |
| FindFirstFileW | 5.391 / 7.775 | 383.464 / 512.060 | 39.062 / 58.281 |
| FindFirstFileExW Basic | 4.242 / 5.159 | 244.088 / 310.077 | 42.125 / 61.148 |
| Basic + Large Fetch | 4.265 / 5.556 | 253.779 / 414.831 | 38.728 / 60.371 |

We chose Basic based on median and maximum enumeration times at 100,000 items. Other disks and networks remain untested.

### Warm startup

Separately, we opened a folder containing 100,000 real files and pressed End to reach `file0100000.log`. Ctrl+T followed by Ctrl+Tab returned to the original tab with position and selection intact.

One warm-up and five runs per size. The main executable was 9,222,656 bytes. Values are medians / P95 (maximum).

| Observation | 1,000 items | 100,000 items |
| --- | ---: | ---: |
| Launch request to MainWindowHandle detected (ms) | 66.991 / 86.873 | 66.822 / 87.585 |
| Start of main to graphics attachment in eframe creation callback (ms) | 450.637 / 460.222 | 478.210 / 493.764 |
| Start of main to font setup complete (ms) | 471.927 / 483.645 | 497.943 / 520.558 |
| Launch request to list draw log detected (ms) | 551.266 / 588.021 | 587.347 / 611.146 |
| Rows drawn initially (all runs) | 26 | 26 |
| Startup enumeration (ms) | 4.093 / 7.129 | 287.668 / 320.235 |
| Startup sort (ms) | 1.161 / 2.005 | 43.084 / 50.703 |
| Memory sample after launch request (ms) | 1,558.337 / 1,591.175 | 1,602.730 / 1,614.451 |
| Main process working set (MiB) | 133.031 / 134.055 | 154.793 / 155.785 |
| Main process private bytes (MiB) | 131.016 / 131.031 | 156.977 / 157.051 |
| Cumulative main process CPU time (ms) | 1,046.875 / 1,156.250 | 1,359.375 / 1,484.375 |
| Icon worker working set (MiB) | 35.414 / 35.598 | 35.332 / 35.422 |
| Icon worker private bytes (MiB) | 8.551 / 8.848 | 8.508 / 8.590 |
| Cumulative icon worker CPU time (ms) | 593.750 / 671.875 | 578.125 / 671.875 |

- The clock starts immediately before PowerShell calls Process.Start. We check handles and logs with 2 ms waits. GPU work and other steps add time before display or keyboard response. A handle doesn't establish that presentation is complete.
- We sampled parent and child processes one second after detecting the list log. CPU time is cumulative per process. Shared pages make working sets non-additive. Shared file access allowed appends during reads. Runs missing log data were stopped and repeated before aggregation.
- Before moving initialization earlier, request-to-list-log times were 585.960 / 710.056 ms for 1,000 and 768.764 / 805.677 ms for 100,000. Same PC, folders, dimensions and five runs each. Enumeration, date formatting and logging also changed, so individual effects can't be isolated.
- Even with enumeration and settings loading in parallel with window initialization, graphics attachment exceeded 300 ms and working set exceeded 100 MB. Next investigate graphics initialization, driver waits and font memory. Cold starts, frame times, tab switching, physical input latency and equivalent WPF launches weren't measured.

### Reproducing the tests (PowerShell 7)

```powershell
cargo build --release
$data = & .\scripts\New-BenchmarkData.ps1 -Count 1000,100000
& .\scripts\Measure-Enumeration.ps1 -DataRoot $data -Repeats 9
& .\scripts\Measure-Rust.ps1 -Folder (Join-Path $data '1000') -Repeats 5
& .\scripts\Measure-Rust.ps1 -Folder (Join-Path $data '100000') -Repeats 5
```

The test window exits two seconds after drawing the list. Profiles, logs and raw CSV files are under `measurements`. `startup` gives milliseconds from main to graphics attachment and font setup. `icon_worker` is the child PID. Internal `list_published` timing now also starts before window initialization.

### Startup flicker and first display

Previously, [SetWindowPlacement](https://learn.microsoft.com/ja-jp/windows/win32/api/winuser/nf-winuser-setwindowplacement) restored position and maximization during drawing. With test settings the first render area stayed at 1160 × 760 even when the window changed to 909 × 601 or maximized to 3840 × 2112. The first frame sometimes used light colors in dark mode.

Available settings now apply first. [DWMWA_CLOAK](https://learn.microsoft.com/ja-jp/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute) defers desktop visibility until submission of the first draw. Sizes are compared after DPI conversion. For late settings and similar delays the wait ends about 150 ms after assembling the first view. It never waits for enumeration or icons to finish.

- `WindowMs` still measures request to handle detection. Here it also detected the earlier 16 × 16 event window (`Winit Thread Event Target`).
- `RevealInternalMs` measures from the same internal start as `list_published` to successful uncloak, logged as `reveal`. It's blank when cloaking wasn't available. Physical display time is unknown.
- In that revision, `cargo test --release --test resident -- --ignored --test-threads=1` checked normal and maximized first display and tray restoration with isolated temporary settings.

After the fix, both modes drew at the restored size and dark mode used dark colors immediately. To check the Release metrics, we passed a dedicated one-file folder and ran three times after one warm-up. `RevealInternalMs` was 715.370, 522.001 and 544.032 ms (median 544.032 ms, P95 and maximum 715.370 ms). No before/after speed comparison was made for this fix.

## At the transition to egui (egui 0.38.1, eframe 0.38.1)

Windows 11 x64, Release, 7,733,760-byte executable. No Windows App Runtime dependency.

| Check | Result |
| --- | --- |
| Real Windows folder, initially 151 items | 26 rows in the first draw. Checked jumping to the end, inline rename and scroll restoration after switching tabs. |
| 100,000 in memory, 1160 × 760 points | `0..26` at the top, `99974..100000` at the bottom. Returning to the tab showed the same last 26 rows. End indices are exclusive. |

One real-folder log from the final build recorded 0.727 ms enumeration, 0.335 ms sorting and 33.866 ms from measurement inside `Explorer::create` to list drawing. This excludes process launch through eframe initialization and GPU upload through display. It can't indicate startup or interactive readiness.

### Reproduction

```powershell
cargo test --release --bin FastExplorer egui_virtualizes -- --nocapture
```

The test uses the app's drawing logic to verify `show_rows` ranges and expanding or shrinking a Shift selection. It doesn't enumerate 100,000 disk entries or render on the GPU. Approval limits prevented generating that many files in this earlier environment.

For a real folder, set `FAST_EXPLORER_METRICS` to a writable CSV path before launch. The `list_published` columns are event, tab ID, display order revision, total count, internal elapsed, enumeration and sort times in ms, cumulative rows drawn, first row and exclusive end.

Cold and warm startup, memory, CPU, frame times, tab switches and comparable WPF runs weren't measured at this stage. Legacy `Test-ExplorerUi.ps1` depends on WinUI element IDs. Whether `Measure-Startup.ps1` with `-ReadyName` detects the same row in current builds needs checking.

---

<a name="reactor"></a>

## Historical Windows Reactor results

These measurements and UI steps predate the GUI change. They can't be compared with current builds. The data generation and standalone enumeration scripts remain usable.

### Test environment

- AMD Ryzen 7 5700U, 16 logical processors
- Windows 11 26H1, build 28000.3620, x64
- Rust 1.100.1, `x86_64-pc-windows-msvc`, Release build
- Windows Reactor 0.100.0 with the installed Windows App Runtime 2.x framework
- Generated files of fixed names and sizes in a local temporary benchmark folder

### File enumeration results

2026-11-29. We rotated all four methods per folder, dropped the first cycle and measured nine runs per method and size. Times are **median / P95 (maximum here)** in ms. Enumeration includes populating names, attributes, sizes and modification times in the list model. Sorting builds the display order from that model.

| Count | `read_dir` | `FindFirstFileW` | `FindFirstFileExW Basic` | `Basic + Large Fetch` | Sort with selected method |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 0.541 / 0.636 | 3.632 / 4.129 | 0.506 / 0.777 | 0.550 / 0.797 | 0.036 / 0.038 |
| 1,000 | 2.821 / 3.273 | 3.615 / 4.696 | 2.674 / 4.237 | 2.655 / 3.196 | 0.316 / 0.377 |
| 10,000 | 27.484 / 29.653 | 34.996 / 42.506 | 26.336 / 32.967 | 25.035 / 28.545 | 3.263 / 3.659 |
| 100,000 | 249.273 / 265.826 | 342.841 / 368.661 | 231.075 / 283.083 | 252.191 / 265.523 | 32.195 / 38.496 |

The prototype used `FindFirstFileExW` with `FindExInfoBasic` and `FIND_FIRST_EX_LARGE_FETCH`. This gave the lowest median and P95 at 10,000. At 100,000, unflagged Basic had the lowest median. Large Fetch had a P95 about 18 ms shorter, about 0.3 ms apart from `read_dir`. Other storage and network shares weren't tested.

### Measuring UI and startup

`Measure-Startup.ps1` passes the same folder and alternates app order after warm-up. Timing begins just before launch. It reads working set and private bytes when the main window is first detected. List visibility uses the first file appearing in the on-screen UI Automation tree, left blank if undetected. CPU use divides main-process CPU time by elapsed time and logical CPU count. UI Automation polling and provider costs are included.

`Test-ExplorerUi.ps1` counts realized rows, scrolls through Windows UI Automation and checks the offset after switching away and back. Scroll timing ends when the new state can be observed. Measuring frames needs a separate rendering trace.

### Warm comparison with the WPF app of the time

2026-11-29. Seven runs each on the same PC and 1,000-file folder. We copied the WPF Release built 2026-11-26 from `win-x64/msixpublish` in its repository. Both ran in the same isolated session with their initial runs discarded. Both showed icons by default. WPF also fetched per-file Shell overlays for visible rows while Rust used extension icons. These are whole-app results and don't isolate UI framework costs.

| Metric | Rust median / max | WPF median / max |
| --- | ---: | ---: |
| First window | 474.6 / 698.3 ms | 1,554.6 / 2,155.6 ms |
| First file row detected on screen | 1,170.4 / 1,639.2 ms | 3,668.2 / 5,783.3 ms |
| Working set at first window | 71.0 / 71.3 MiB | 201.8 / 202.4 MiB |
| Private bytes at first window | 28.1 / 29.1 MiB | 149.3 / 149.9 MiB |
| App CPU time during observation | 1,671.9 / 1,937.5 ms | 6,687.5 / 9,437.5 ms |
| App CPU as a share of total machine capacity | 3.47 / 4.03% | 11.29 / 11.64% |
| Executable | 3,507,200 B | 306,176 B |
| Distribution total excluding PDB | 3,507,200 B | 284,649,737 B |

Nearest-rank P95 equals the maximum for seven runs. CPU sampling covered at least three seconds after launch, extending to first-row detection if UIA took longer. Rust distribution size excludes the separately installed Windows App Runtime. WPF includes its bundled runtime.

In this configuration Rust's median first-window time was about 69% shorter and working set about 65% smaller. Warm start exceeded the 300 ms target by about 175 ms. In eight Rust logs including warm-up, enumerating and sorting 1,000 items took around 4 ms total. Median time from Component creation to handing the list model to the UI was about 392 ms. Window creation, initial control setup and first layout weren't isolated.

We repeated the procedure five times per app starting in a 100,000-item folder.

| Metric | Rust median / max | WPF median / max |
| --- | ---: | ---: |
| First window | 586.8 / 697.0 ms | 2,164.6 / 3,063.8 ms |
| First file row detected on screen | 1,714.8 / 2,247.1 ms | 5,344.6 / 7,341.9 ms |
| Working set at first window | 71.2 / 71.8 MiB | 265.1 / 269.0 MiB |
| Private bytes at first window | 28.1 / 28.5 MiB | 215.1 / 216.8 MiB |
| App CPU time during observation | 2,750.0 / 3,156.3 ms | 11,296.9 / 14,531.3 ms |
| App CPU as a share of total machine capacity | 5.70 / 6.56% | 13.26 / 13.66% |

Cold startup, the million-item UI and runtime installation on a separate clean PC weren't measured. WPR `XAMLActivity` recording for WinUI frame times failed to start with Windows access denied `0x80070005`. Frame times and the 60 FPS target remain unverified.

### Rust UI with 100,000 items

After warm-up we started the Release build five times, checked the virtualized list, scrolled a long distance, opened another tab and came back.

| Metric | Observation |
| --- | ---: |
| Realized rows initially visible to UI Automation | 28–32 rows |
| Realized rows just after a large scroll | 57 rows |
| Scroll input to observed movement, median / max | 697.8 / 712.0 ms |
| Return to cached tab until offset observed, median / max | 220.5 / 243.1 ms |
| Position before leaving / after returning, all 5 runs | 87.999% / 88.000% |

Scroll and tab timings include UI Automation actions, polling and recreating viewport rows. Tab switching exceeded the 50 ms target by this measure. A large scroll's elapsed time doesn't establish per-frame timing.

### Reproduction

```powershell
cargo build --release
$data = & .\scripts\New-BenchmarkData.ps1
& .\scripts\Measure-Enumeration.ps1 -DataRoot $data
& .\scripts\Test-ExplorerUi.ps1 -Folder (Join-Path $data '100000')
& .\scripts\Measure-Startup.ps1 `
    -RustExe .\target\release\FastExplorer.exe `
    -WpfExe 'C:\比較用\WPF\FastExplorer.exe' `
    -Folder (Join-Path $data '1000') -ReadyName 'file0000001.log' -Repeats 9
```

Use `New-BenchmarkData.ps1 -Count 1000000` for one million items. Each run gets a separate directory. Copy the WPF Release distribution and use a dedicated user profile or isolated session. Before warm runs, record icon settings, window size, DPI, runtime and background load for both apps.

For keyboard regression tests run `Test-ExplorerUi.ps1 -Folder (Join-Path $data '1000') -Keyboard`. It checks prototype window focus before sending keys.

For cold tests, reboot under identical conditions, wait the same time after login and run `-Cache Cold -Repeats 1 -First Rust` or `-First WPF`. Alternate the first app across reboots. Calculate median and P95 across the cold-run CSV files.

To attribute frame time and CPU, capture GPU, DWM and CPU ETW events with [Windows Performance Recorder](https://learn.microsoft.com/windows-hardware/test/wpt/windows-performance-recorder). Compare identical scroll intervals on the Windows Performance Analyzer timeline.

---

<a name="after-audit"></a>

## Impact of the post-audit changes (2026-12-31)

Rust only. We saved the Release executable found on main c20f0c5 without establishing equivalence by rebuilding, then compared the new x64 Release build. Both used the same 10,000 local items and VSync, with fresh profiles and no personal data. Run order and other processes may affect results. These numbers can't predict cold startup after reboot, real OneDrive or network performance, or differences from WPF.

[Measure-Rust](../scripts/Measure-Rust.ps1) ran three times per case after dropping the first run. Normal startup took a folder argument. Restore used that path in session-v1.txt. PublishedMs marks list publication and RevealInternalMs the main window uncloak. Neither measures externally timed interactivity. Startup memory and cumulative CPU cover only the main process at sample time. [Measure-Interaction](../scripts/Measure-Interaction.ps1) ran twice after warm-up with 48 tab frames, 360 scroll frames and 19 visible rows. RenderMs is draw processing and IntervalMs the frame interval. Median / P95 / maximum, times in ms.

|Metric|Baseline|This revision|
|---|---:|---:|
| startup ContextMs | 376.92 / 604.55 / 604.55 | 361.507 / 376.679 / 376.679 |
| startup RevealInternalMs | 550.875 / 815.959 / 815.959 | 558.703 / 571.228 / 571.228 |
| startup PublishedMs | 497.816 / 758.704 / 758.704 | 462.667 / 478.511 / 478.511 |
| startup EnumMs | 36.864 / 39.991 / 39.991 | 35.703 / 38.988 / 38.988 |
| startup SortMs | 59.459 / 88.889 / 88.889 | 61.548 / 64.139 / 64.139 |
| startup WorkingSetMiB | 127.527 / 129.082 / 129.082 | 129.629 / 130.184 / 130.184 |
| startup PrivateMiB | 128.566 / 128.734 / 128.734 | 128.77 / 128.777 / 128.777 |
| startup CpuMs | 937.5 / 1000 / 1000 | 1015.625 / 1078.125 / 1078.125 |
| startup ExeBytes | 21719040 / 21719040 / 21719040 | 22022656 / 22022656 / 22022656 |
| restore RevealInternalMs | 512.822 / 579.218 / 579.218 | 542.396 / 579.827 / 579.827 |
| restore PublishedMs | 454.46 / 458.11 / 458.11 | 485.256 / 496.151 / 496.151 |
| restore WorkingSetMiB | 127.422 / 130.238 / 130.238 | 127.777 / 128.891 / 128.891 |
| restore PrivateMiB | 128.379 / 129.504 / 129.504 | 128.305 / 128.34 / 128.34 |
| tab RenderMs | 1.092 / 1.473 / 1.605 | 1.063 / 1.288 / 1.358 |
| tab IntervalMs | 16.41 / 18.764 / 20.052 | 16.587 / 19.418 / 19.507 |
| scroll RenderMs | 0.994 / 1.415 / 1.644 | 1.094 / 1.457 / 1.987 |
| scroll IntervalMs | 16.661 / 17.716 / 20.834 | 16.669 / 17.396 / 22.664 |

### Cost of the Tags column and accessibility

This change made Tags visible by default. Preliminary pre-optimization scroll medians rose from 0.994 to 1.275 ms for drawing and changed from 16.661 to 16.659 ms for intervals. A run overlapping another workflow gave 1.342 ms median drawing and 10.671 ms maximum. We repeated in isolation with the order reversed, skipped path conversion for untagged entries, removed a temporary array for joining tag names and reused translations in UIA column descriptions and help.

[Test-DesktopAutomation](port-audit/scripts/Test-DesktopAutomation.ps1) with -Observe opened a folder containing 1,000 items in Details view and walked the first list. TreeMs includes PowerShell UIA calls, per-element ID lookup and row extraction. Idle CPU usage is the main process’s CPU time during a two-second sample divided by elapsed time (one logical core = 100%). The UIA client connected just after startup, so background work could remain. Each condition ran once. Don't generalize the ratios.

| Condition | Baseline TreeMs | TreeMs before optimization | Baseline CPU | CPU before optimization |
|---|---:|---:|---:|---:|
| Light, single, default | 84.2 | 91.8 | 1.55% | 1.55% |
| Dark, split, default | 94.3 | 205.2 | 3.11% | 6.94% |
| Dark, split, Tags explicitly hidden | 94.6 | 88.6 | 3.87% | 0.78% |
| Dark, split, Tags explicitly shown | 124.8 | 204.8 | 3.10% | 0.77% |

### Reference timings by operation

Before optimization on the same changes, we ran Release interop::tests::peer in bench mode with an isolated profile. Ten runs excluding the first gave median / P95 (maximum) in ms of 1.025 / 1.131 for settings read, 0.086 / 0.176 for session read, 11.598 / 16.677 for settings save, 0.450 / 0.610 for SQLite lookup and 4.205 / 7.203 for assignment changes. The UIA optimization leaves this path untouched.

[Measure-WorkflowTests](port-audit/scripts/Measure-WorkflowTests.ps1) timed five Release runs per scenario after one warm-up. Median / P95 (maximum) includes test process launch, data generation, waiting, checks and shutdown. These timings don't isolate individual interactions. Some tests have no equivalent baseline.

| Scenario | Median ms | P95 ms |
|---|---:|---:|
| Navigate to a folder from completion | 66.50 | 72.02 |
| Create a tab, isolate filters and switch tabs | 53.27 | 57.44 |
| First split | 54.48 | 60.84 |
| Hide, save, reopen and reload the right pane | 462.35 | 487.30 |
| Filter during loading and reevaluate after renaming | 70.29 | 78.98 |

### Interpretation and open questions

- The final sequence tested startup baseline first and restore new build first. Uncloak times changed by +7.828 ms for startup and +29.574 ms for restore. Startup working set changed by +2.102 MiB and private bytes by +0.204 MiB. Normal list publication came 35.149 ms earlier. Three runs can't establish a winner. Both exceeded the provisional 300 ms uncloak and 100 MiB working set targets. No new settings search locations or full-list UIA creation were added at startup.
- Other baseline / pre-UIA-optimization runs gave 430.072 / 432.288 ms for normal display and 462.450 / 423.573 ms for restore. An isolated optimized run gave 642.130 ms and 662.793 ms. Context creation, enumeration and sorting also slowed, so both builds were retested close together. High variability leaves possible regressions in startup, restore and CPU. Next alternate builds with identical profiles and columns and separate initialization from default tag creation in fresh databases.
- Final median scrolling intervals increased by 0.008 ms and drawing time by 0.100 ms. Tag visibility and CPU load also differed. Optimization alone doesn't explain the change. The longest interval of 22.664 ms rules out guaranteeing 60 FPS throughout.
- After optimization, the same -Observe gave 94.4 ms / 2.33% in default split view and 131.6 ms / 3.85% in single view. Split latency fell but single-pane growth needs retesting. During the full suite, UIA action tests gave 297.5 ms split and 182.7 ms single. Measure UIA events separately from frame work next time to isolate UIA call cost.

---

<a name="shared-settings"></a>

## Measurements before and after enabling shared settings

[日本語](interoperability/report.md#性能測定)

Release builds ran on the same Windows 11 x64 PC. Figures are **median / P95 (also the maximum)**. At these sample sizes nearest-rank P95 equals the maximum. Each run used a fresh settings file. We neither flushed caches nor rebooted. We used the same folder with 1,000 items for each implementation before and after the change, with one warm-up and five measured starts per condition. The methods and observation points differ between WPF and Rust, so compare each implementation only with its own baseline.

### Normal startup

|Metric|WPF before|WPF after|Rust before|Rust after|
|---|---:|---:|---:|---:|
|Main window handle detected (ms)|3048.09 / 3186.48|3082.93 / 3161.73|56.89 / 65.96|54.32 / 55.15|
|List published (ms)|Not measured|Not measured|417.44 / 449.51|416.73 / 451.22|
|Internal display hold released (ms)|Not measured|Not measured|468.22 / 493.33|469.49 / 491.40|
|Sample taken (ms)|4562.84 / 4690.49|4584.88 / 4668.02|1418.04 / 1464.51|1427.92 / 1460.69|
|Working set (MiB)|235.93 / 236.81|239.12 / 239.91|126.31 / 130.61|126.80 / 127.09|
|Private bytes (MiB)|157.76 / 158.52|159.44 / 160.93|127.54 / 128.51|129.66 / 129.72|
|Process CPU time (ms)|5250 / 5328.12|5546.88 / 5718.75|750 / 781.25|640.62 / 671.88|
|Mean across logical CPUs (%)|7.18 / 7.30|7.52 / 7.66|3.26 / 3.41|2.82 / 2.87|

- [WPF measurements](../scripts/Measure-InteropStartup.ps1) used a test-only change to the storage location lookup even in the baseline. We alternated the order within each pair and sampled 1.5 seconds after detecting `MainWindowHandle`. This differs from the Store build.
- [Rust measurements](../scripts/Measure-Rust.ps1) kept the earlier Release executable in `target/interop-before/FastExplorer.exe`. Both ran with the same `-Folder` and `-RestoreSession -Repeats 5`, adding `-BeforeInterop` only for the baseline. Both read the legacy `session-v1.txt`. Because a helper window appears early, use the internal release of the display hold to compare visibility. Both first lists generated 24 rows. Memory covers only the main process one second after both list publication and handle detection. The icon worker’s median working set went from 35.99 to 36.19 MiB.
- WPF handle detection took 34.84 ms longer and its working set grew by 3.19 MiB. In Rust, list publication was 0.71 ms earlier, the display hold ended 1.27 ms later and working set grew by 0.49 MiB. This small sample cannot establish an improvement or rule out a regression. Rust exceeded the earlier targets of 300 ms and 100 MB.

### Settings and database

[Test-Interop](../scripts/Test-Interop.ps1) ran with `-Release -Measure` for one warm-up and ten measured runs. Times are in microseconds. Settings saves alternated swipe navigation on and off. In a database with five system tags we alternately assigned and removed a tag on one path. WPF queried that path and Rust loaded all shared tags, so read scope differs. Rust did not use this SQLite database before the change.

|Metric|WPF before|WPF after|Rust after|
|---|---:|---:|---:|
|Read settings|1467.5 / 63722|1308.5 / 9826|943.5 / 1426|
|Finish saving settings|4174 / 5627|9055 / 11419|8444.5 / 10474|
|Read SQLite|303.5 / 2314|248.5 / 3421|401.5 / 785|
|Update SQLite|312.5 / 1929|272.5 / 2470|1629.5 / 2290|

WPF save completion includes rereading, applying differences and flushing to disk. The median increased by about 4.88 ms. The app retains the flush for safety and serializes writes in the background. The table times a synchronous save called from outside the app. With another thread holding the settings mutex, two submissions from the WPF STA returned in 4 ms total. Both changes were present after release. This single observation gives no upper bound on UI input latency.

The first shared-data Rust prototype opened a connection per operation, with median database read and update times of 6549.5 and 13652.5 µs respectively. The settings thread now reuses the connection at the same synchronization level. Rust restoration without tabs took 71 µs at the median and 140 µs at most. WPF reads include deserialization. Individual count queries are excluded from its restoration time.

### Fast restart and background mode before removal

The earlier `Test-InteropWindows` ran three trials per implementation. It polled about every 10 ms from the start of client process creation until the original window reappeared with the same handle, then checked client exit. Idle memory was sampled before each request, about 600 ms after observing the hidden window. The [current script](../scripts/Test-InteropWindows.ps1) measures redisplay only for WPF. These historical Rust values cannot be used to compare current process startup or memory.

|After the change only|WPF|Rust|
|---|---:|---:|
|Window visible again (ms)|301.88 / 302.22|51.82 / 52.08|
|Client exit observed (ms)|323.18 / 333.67|122.39 / 122.78|
|Idle working set (MiB)|242.74 / 246.75|125.79 / 126.34|
|Idle private bytes (MiB)|152.43 / 157.79|125.14 / 125.28|

A separate WPF background regression test recorded 322 ms to redisplay and 131 ms on the client side in one run. The table includes startup and exit, so it does not isolate IPC latency.
