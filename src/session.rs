//! 前回終了時のウィンドウとタブを復元する。ファイル一覧や選択中の項目は保存しない。
use crate::{app::Explorer, columns::COLUMNS, library, settings};
use fast_explorer::entries::Sort;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect},
    UI::WindowsAndMessaging::{
        GetWindowPlacement, SW_HIDE, SW_SHOWMAXIMIZED, SW_SHOWNORMAL, SetWindowPlacement,
        WINDOWPLACEMENT,
    },
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub(crate) bounds: [i32; 4],
    pub(crate) maximized: bool,
}

pub(crate) fn hwnd(frame: &impl HasWindowHandle) -> Option<HWND> {
    let RawWindowHandle::Win32(h) = frame.window_handle().ok()?.as_raw() else {
        return None;
    };
    Some(HWND(h.hwnd.get() as *mut _))
}

// モニターを取り外した場合でも、タイトルバーをつかめる位置で開く。
// 複数画面にまたがるウィンドウや左側モニターの負の座標は、そのまま維持する。
fn reachable(bounds: RECT, work: RECT) -> RECT {
    let horizontal = bounds
        .right
        .min(work.right)
        .saturating_sub(bounds.left.max(work.left));
    if horizontal >= 120 && bounds.top >= work.top && bounds.top.saturating_add(40) <= work.bottom {
        return bounds;
    }
    // 位置を復元できないときはWPFのCenterScreenと同じく中央に置く。
    // 取り外したモニターで最大化していた場合も、通常サイズに戻して操作できる。
    centered(bounds, work)
}

fn centered(bounds: RECT, work: RECT) -> RECT {
    let w = work.right.saturating_sub(work.left);
    let h = work.bottom.saturating_sub(work.top);
    if w < 300 || h < 200 {
        return bounds;
    }
    let width = bounds.right.saturating_sub(bounds.left).clamp(300, w);
    let height = bounds.bottom.saturating_sub(bounds.top).clamp(200, h);
    let left = work.left + (w - width) / 2;
    let top = work.top + (h - height) / 2;
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn workspace(rect: &RECT) -> Option<RECT> {
    let monitor = unsafe { MonitorFromRect(rect, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe { GetMonitorInfoW(monitor, &mut info) }
        .as_bool()
        .then(|| {
            // WINDOWPLACEMENT は作業領域座標。左端・上端にタスクバーがある場合の差を取り除く。
            let mut work = info.rcWork;
            work.right -= work.left - info.rcMonitor.left;
            work.bottom -= work.top - info.rcMonitor.top;
            work.left = info.rcMonitor.left;
            work.top = info.rcMonitor.top;
            work
        })
}

fn drop_origin(point: [i32; 2], size: [i32; 2], work: RECT) -> [i32; 2] {
    // マウス位置を左上にする。端に落とした場合は最寄りの画面の作業領域内に収める。
    [
        point[0].clamp(work.left, work.right.saturating_sub(size[0]).max(work.left)),
        point[1].clamp(work.top, work.bottom.saturating_sub(size[1]).max(work.top)),
    ]
}

pub fn position_at_drop(frame: &impl HasWindowHandle, point: windows::Win32::Foundation::POINT) {
    use windows::Win32::{
        Graphics::Gdi::MonitorFromPoint,
        UI::WindowsAndMessaging::{
            GetWindowRect, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
        },
    };
    let Some(hwnd) = hwnd(frame) else { return };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let mut rect = RECT::default();
    // WINDOWPLACEMENT の作業領域座標とは分け、ドロップと同じ物理画面座標のまま配置する。
    unsafe {
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(monitor, &mut info).as_bool() && GetWindowRect(hwnd, &mut rect).is_ok() {
            let [x, y] = drop_origin(
                [point.x, point.y],
                [rect.right - rect.left, rect.bottom - rect.top],
                info.rcWork,
            );
            let _ = SetWindowPos(
                hwnd,
                None,
                x,
                y,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
            );
        }
    }
}

impl Window {
    // WPFは位置の未設定をNaNで表す。片方だけ無効な場合も2軸一緒に中央へ戻す。
    pub(crate) fn placement(
        origin: Option<(i32, i32)>,
        width: i32,
        height: i32,
        maximized: bool,
    ) -> Self {
        let (left, top) = origin.unwrap_or_default();
        let rect = RECT {
            left,
            top,
            right: left + width,
            bottom: top + height,
        };
        let r = if origin.is_none() {
            workspace(&RECT {
                right: 1,
                bottom: 1,
                ..Default::default()
            })
            .map_or(rect, |work| centered(rect, work))
        } else {
            rect
        };
        Self {
            bounds: [r.left, r.top, r.right, r.bottom],
            maximized,
        }
    }

    pub fn capture(frame: &eframe::Frame) -> Option<Self> {
        let mut w = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        // Windowsに通常時の位置を問い合わせ、最大化したまま終了した場合も元の大きさを残す。
        unsafe { GetWindowPlacement(hwnd(frame)?, &mut w) }.ok()?;
        let r = w.rcNormalPosition;
        Some(Self {
            bounds: [r.left, r.top, r.right, r.bottom],
            maximized: w.showCmd == SW_SHOWMAXIMIZED.0 as u32,
        })
    }

    pub fn restore(self, frame: &impl HasWindowHandle, before_first_frame: bool) {
        let Some(handle) = hwnd(frame) else { return };
        let [left, top, right, bottom] = self.bounds;
        if !(300..=32768).contains(&right.saturating_sub(left))
            || !(200..=32768).contains(&bottom.saturating_sub(top))
        {
            return;
        }
        let mut rect = RECT {
            left,
            top,
            right,
            bottom,
        };
        if let Some(work) = workspace(&rect) {
            rect = reachable(rect, work);
        }
        let w = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            showCmd: if self.maximized {
                SW_SHOWMAXIMIZED
            } else if before_first_frame {
                // まだ非表示の通常窓は位置とサイズだけを復元する。
                // 初回描画後の表示は eframe が行う。最大化と遅れて届いた設定は従来どおり。
                SW_HIDE
            } else {
                SW_SHOWNORMAL
            }
            .0 as u32,
            rcNormalPosition: rect,
            ..Default::default()
        };
        let _ = unsafe { SetWindowPlacement(handle, &w) };
    }
}

// 一覧を再取得する間だけ保持する表示情報。選択したファイルやプレビュー内容は保存しない。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewState {
    pub preview: Option<f32>,
    pub x: f32,
    pub y: f32,
    pub by: Option<crate::app::sections::By>,
}

impl ViewState {
    fn write(self, out: &mut impl Write) -> io::Result<()> {
        use crate::app::sections::By;
        if self != Self::default() {
            let by = match self.by {
                None => "auto",
                Some(By::None) => "none",
                Some(By::Name) => "name",
                Some(By::Kind) => "kind",
                Some(By::Date) => "date",
            };
            write!(
                out,
                "V{},{},{},{by};",
                self.preview.unwrap_or_default(),
                self.x,
                self.y
            )?;
        }
        Ok(())
    }

    fn read(field: &str) -> io::Result<(Self, &str)> {
        use crate::app::sections::By;
        // 旧形式ではVの接頭辞がない。ダウンロードの自動グループ化も従来どおり行う。
        let Some(data) = field.strip_prefix('V') else {
            return Ok((Self::default(), field));
        };
        let (values, suffix) = data.split_once(';').ok_or_else(invalid)?;
        let mut fields = values.split(',');
        let mut number = || parse::<f32>(fields.next().ok_or_else(invalid)?);
        let width = number()?;
        let x = number()?;
        let y = number()?;
        if (width != 0.0 && !(98.0..=32768.0).contains(&width))
            || ![x, y]
                .into_iter()
                .all(|v| (0.0..=1_000_000_000.0).contains(&v))
        {
            return Err(invalid());
        }
        let by = match fields.next() {
            Some("auto") => None,
            Some("none") => Some(By::None),
            Some("name") => Some(By::Name),
            Some("kind") => Some(By::Kind),
            Some("date") => Some(By::Date),
            _ => return Err(invalid()),
        };
        if fields.next().is_some() {
            return Err(invalid());
        }
        Ok((
            Self {
                preview: (width > 0.0).then_some(width),
                x,
                y,
                by,
            },
            suffix,
        ))
    }
}

#[derive(Debug, PartialEq)]
pub struct SavedTab {
    pub view: ViewState,
    pub mode: crate::view::grid::Mode,
    pub group: Option<u64>,
    pub locked: bool,
    pub path: PathBuf,
    pub sort: Sort,
    pub font: f32,
    pub filter: String,
}

#[derive(Debug, PartialEq)]
pub struct Split {
    pub visible: bool,
    pub right_active: bool,
    pub ratio: u16,
    pub right: Box<Session>,
}

#[derive(Debug, PartialEq)]
pub struct Session {
    pub split: Option<Split>,
    pub groups: crate::app::groups::Groups,
    pub tabs: Vec<SavedTab>,
    pub active: usize,
    pub pane: bool,
    pub vertical: bool,
    pub tab_width: u16,
    pub tab_scroll: f32,
    pub window: Option<Window>,
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "セッションの形式が不正です")
}

fn parse<T: std::str::FromStr>(s: &str) -> io::Result<T> {
    s.parse().map_err(|_| invalid())
}

impl Session {
    pub fn capture(app: &Explorer, window: Option<Window>) -> Self {
        let tabs = app
            .tabs
            .iter()
            .map(|t| {
                let path = t
                    .history
                    .location()
                    .or(t.pending_path.as_deref())
                    .unwrap_or(Path::new(""))
                    .to_owned();
                SavedTab {
                    view: t.view_state(),
                    locked: t.locked,
                    group: t.group,
                    mode: t.mode,
                    path,
                    sort: t.sort,
                    font: t.font_size,
                    filter: t.filter.clone(),
                }
            })
            .collect();
        Self {
            tabs,
            split: None,
            groups: app
                .groups
                .iter()
                .filter(|(id, _)| app.group_visible(**id))
                .map(|(&id, g)| (id, g.clone()))
                .collect(),
            active: app.active,
            pane: app.pane,
            vertical: app.vertical,
            tab_width: app.tab_width,
            tab_scroll: app.tab_scroll,
            window,
        }
    }

    pub fn save(&self, file: &Path) -> io::Result<()> {
        let _lock = settings::lock(file)?;
        let tmp = file.with_extension("tmp");
        let mut out = io::BufWriter::new(fs::File::create(&tmp)?);
        self.write_to(&mut out)?;
        out.flush()?;
        drop(out);
        fs::rename(tmp, file)
    }

    pub fn write_to(&self, mut out: impl Write) -> io::Result<()> {
        writeln!(
            out,
            "{} {} {} {} {}",
            self.active, self.pane, self.vertical, self.tab_width, self.tab_scroll
        )?;
        if let Some(Window {
            bounds: [a, b, c, d],
            maximized,
        }) = self.window
        {
            writeln!(out, "{a} {b} {c} {d} {maximized}")?;
        } else {
            writeln!(out, "-")?;
        }
        for (id, group) in &self.groups {
            let [r, g, b] = group.color;
            writeln!(
                out,
                "G\t{id}\t{r}\t{g}\t{b}\t{}\t{}",
                group.expanded, group.name
            )?;
        }
        for t in &self.tabs {
            t.view.write(&mut out)?;
            if let Some(id) = t.group {
                write!(out, "{id}:")?;
            }
            if t.mode != crate::view::grid::Mode::Details {
                write!(out, "{:?}/", t.mode)?;
            }
            // 最後のフィールドだけはタブを含む入力を許す。改行は単一行の検索欄では使わない。
            writeln!(
                out,
                "{}{}\t{}\t{}\t{}\t{}",
                if t.locked { "L" } else { "" },
                t.sort.column as u8,
                t.sort.descending,
                t.font,
                library::encode(&t.path),
                t.filter.replace(['\r', '\n'], "")
            )?;
        }
        if let Some(split) = &self.split {
            writeln!(
                out,
                "S\t{}\t{}\t{}",
                split.visible, split.right_active, split.ratio
            )?;
            split.right.write_to(out)?;
        }
        Ok(())
    }

    pub fn read(file: &Path) -> io::Result<Option<Self>> {
        let text = match fs::read_to_string(file) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        Self::parse(&text).map(Some)
    }

    pub fn parse(text: &str) -> io::Result<Self> {
        // 旧形式は左だけ。右の状態を別ブロックにして、入れ子の読み込みを防ぐ。
        let Some((left, tail)) = text.split_once("\nS\t") else {
            return Self::parse_pane(text);
        };
        let (header, right) = tail.split_once('\n').ok_or_else(invalid)?;
        let fields = header.split_whitespace().collect::<Vec<_>>();
        let [visible, active, ratio] = fields.as_slice() else {
            return Err(invalid());
        };
        let mut state = Self::parse_pane(left)?;
        state.split = Some(Split {
            visible: parse(visible)?,
            right_active: parse(active)?,
            ratio: parse::<u16>(ratio)?.clamp(100, 900),
            right: Box::new(Self::parse_pane(right)?),
        });
        Ok(state)
    }

    fn parse_pane(text: &str) -> io::Result<Self> {
        let mut lines = text.lines();
        let (index, pane) = lines
            .next()
            .and_then(|s| s.split_once(' '))
            .ok_or_else(invalid)?;
        let active = parse(index)?;
        let (pane, vertical) = pane.split_once(' ').unwrap_or((pane, "false"));
        let pane = parse(pane)?;
        // 旧セッションは表示方式の後に幅・位置を持たない。
        let mut fields = vertical.split_whitespace();
        let vertical = parse(fields.next().ok_or_else(invalid)?)?;
        let tab_width = parse::<u16>(fields.next().unwrap_or("180"))?.clamp(96, 320);
        let tab_scroll = parse::<f32>(fields.next().unwrap_or("0"))?;
        if !tab_scroll.is_finite() || tab_scroll < 0.0 || fields.next().is_some() {
            return Err(invalid());
        }
        let window = match lines
            .next()
            .ok_or_else(invalid)?
            .split_whitespace()
            .collect::<Vec<_>>()
            .as_slice()
        {
            ["-"] => None,
            [a, b, c, d, m] => Some(Window {
                bounds: [parse(a)?, parse(b)?, parse(c)?, parse(d)?],
                maximized: parse(m)?,
            }),
            _ => return Err(invalid()),
        };
        let mut tabs = Vec::new();
        let mut groups = crate::app::groups::Groups::new();
        for line in lines {
            if let Some(spec) = line.strip_prefix("G\t") {
                let fields = spec.split('\t').collect::<Vec<_>>();
                let [id, r, g, b, expanded, name] = fields.as_slice() else {
                    return Err(invalid());
                };
                if name.trim().is_empty() || name.contains(char::is_control) {
                    return Err(invalid());
                }
                let group = crate::app::groups::Group {
                    name: (*name).into(),
                    color: [parse(r)?, parse(g)?, parse(b)?],
                    expanded: parse(expanded)?,
                };
                if groups.insert(parse(id)?, group).is_some() {
                    return Err(invalid());
                }
                continue;
            }
            let fields = line.splitn(5, '\t').collect::<Vec<_>>();
            let [id, desc, font, path, filter] = fields.as_slice() else {
                return Err(invalid());
            };
            let (view, id) = ViewState::read(id)?;
            let (group, id) = if let Some((key, id)) = id.split_once(':') {
                let key = parse(key)?;
                if !groups.contains_key(&key) {
                    return Err(invalid());
                }
                (Some(key), id)
            } else {
                (None, id)
            };
            // 旧形式には表示形式がないため、詳細表示として読み込む。
            let (mode, id) = if let Some((name, suffix)) = id.split_once('/') {
                let mode = crate::view::grid::Mode::CHOICES
                    .into_iter()
                    .find(|(mode, _)| format!("{mode:?}") == name)
                    .ok_or_else(invalid)?
                    .0;
                (mode, suffix)
            } else {
                (crate::view::grid::Mode::Details, id)
            };
            let locked = id.starts_with('L');
            let id: u8 = parse(id.strip_prefix('L').unwrap_or(id))?;
            let column = COLUMNS
                .into_iter()
                .find(|c| *c as u8 == id)
                .ok_or_else(invalid)?;
            let font = parse(font)?;
            if !(8.0..=24.0).contains(&font) {
                return Err(invalid());
            }
            tabs.push(SavedTab {
                view,
                mode,
                group,
                locked,
                path: if path.is_empty()
                    || fast_explorer::navigation::virtual_place(Path::new(path)).is_some()
                {
                    (*path).into()
                } else {
                    library::decode(path)?
                },
                font,
                filter: (*filter).into(),
                sort: Sort {
                    column,
                    descending: parse(desc)?,
                },
            });
        }
        if active >= tabs.len() {
            return Err(invalid());
        }
        Ok(Self {
            split: None,
            groups,
            tabs,
            active,
            pane,
            vertical,
            tab_width,
            tab_scroll,
            window,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detached_window_stays_on_the_drop_monitor() {
        let work = RECT {
            left: -1920,
            top: 48,
            right: 0,
            bottom: 1080,
        };
        assert_eq!(drop_origin([-1650, 100], [1160, 760], work), [-1650, 100]);
        assert_eq!(drop_origin([-40, 1040], [1160, 760], work), [-1160, 320]);
        assert_eq!(drop_origin([-130, 0], [2230, 1760], work), [-1920, 48]);
    }
    #[test]
    fn roundtrip_window_home_unicode_and_display_settings() -> io::Result<()> {
        let folder = std::env::temp_dir().join(format!(
            "FastExplorer-session-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&folder)?;
        let file = folder.join("test.txt");
        let state = Session {
            split: Some(Split {
                visible: true,
                right_active: true,
                ratio: 530,
                right: Box::new(Session::parse("0 false true\n-\n0\tfalse\t13\t\t\n")?),
            }),
            groups: [(
                7,
                crate::app::groups::Group {
                    name: "資料😀".into(),
                    expanded: false,
                    ..Default::default()
                },
            )]
            .into(),
            tabs: vec![
                SavedTab {
                    view: ViewState {
                        preview: Some(232.5),
                        x: 15.25,
                        y: 10800.0,
                        by: Some(crate::app::sections::By::Kind),
                    },
                    mode: Default::default(),
                    locked: true,
                    group: Some(7),
                    path: PathBuf::new(),
                    sort: Sort::default(),
                    font: 13.0,
                    filter: String::new(),
                },
                SavedTab {
                    view: ViewState::default(),
                    mode: crate::view::grid::Mode::Tiles,
                    locked: false,
                    group: None,
                    path: r"C:\写真😀\旅行".into(),
                    sort: Sort {
                        column: fast_explorer::entries::Column::Size,
                        descending: true,
                    },
                    font: 17.0,
                    filter: "資料\t*.jpg".into(),
                },
            ],
            active: 1,
            pane: false,
            vertical: true,
            tab_width: 234,
            tab_scroll: 90.5,
            window: Some(Window {
                bounds: [-1000, 50, 0, 850],
                maximized: true,
            }),
        };
        assert!(Session::read(&file)?.is_none());
        state.save(&file)?;
        assert_eq!(Session::read(&file)?, Some(state));
        fs::remove_dir_all(folder)
    }
    #[test]
    fn virtual_tabs_roundtrip_without_opening_the_network() -> io::Result<()> {
        use fast_explorer::navigation::{BIN, NETWORK};
        for place in [BIN, NETWORK, r"\\test-server"] {
            let state = Session::parse(&format!("0 false true\n-\n0\tfalse\t13\t{place}\t\n"))?;
            assert_eq!(state.tabs[0].path, Path::new(place));
            let mut saved = Vec::new();
            state.write_to(&mut saved)?;
            assert_eq!(Session::parse(std::str::from_utf8(&saved).unwrap())?, state);
        }
        Ok(())
    }

    #[test]
    fn view_rejects_non_finite_or_invalid_fields() {
        for invalid in [
            "VNaN,0,0,auto;0",
            "V0,-1,2,date;0",
            "V0,1,inf,none;0",
            "V0,0,0,unknown;0",
        ] {
            assert!(ViewState::read(invalid).is_err());
        }
        assert_eq!(ViewState::read("L0").unwrap(), (ViewState::default(), "L0"));
    }

    #[test]
    fn detached_monitors_restore_the_caption_and_preserve_valid_negative_coordinates() {
        let left = RECT {
            left: -1920,
            top: -200,
            right: 0,
            bottom: 840,
        };
        let window = RECT {
            left: -1500,
            top: -100,
            right: -500,
            bottom: 550,
        };
        assert_eq!(reachable(window, left), window);
        let primary = RECT {
            left: 0,
            top: 0,
            right: 1366,
            bottom: 728,
        };
        assert_eq!(
            reachable(window, primary),
            RECT {
                left: 183,
                top: 39,
                right: 1183,
                bottom: 689
            }
        );
        let detached = RECT {
            left: 4000,
            top: 325,
            right: 5000,
            bottom: 975,
        };
        assert_eq!(
            reachable(detached, left),
            RECT {
                left: -1460,
                top: -5,
                right: -460,
                bottom: 645
            }
        );
        let spanning = RECT {
            left: -150,
            top: 50,
            right: 1010,
            bottom: 810,
        };
        assert_eq!(reachable(spanning, primary), spanning);
        let large = RECT {
            left: 2300,
            top: 960,
            right: 5200,
            bottom: 3000,
        };
        assert_eq!(reachable(large, primary), primary);
    }

    #[test]
    fn invalid_session_is_rejected() {
        for data in [
            "0 false true 180 NaN\n-\n0\tfalse\t13\t\t\n",
            "",
            "0 true\n-\n",
            "1 false\n-\n0\ttrue\t13\t\t",
            "0 true\n-\n0\ttrue\tNaN\t\t",
            "0 true\n-\n0\ttrue\t13\trelative\t",
        ] {
            assert!(Session::parse(data).is_err());
        }
    }
}
