//! GPUI の論理座標はモニターごとの DPI でデスクトップ全体を割った値。
//! 異なる画面が同じ座標を含み得るので、GPUI 専用セッションには画面の情報も残す。
use super::{Explorer, Profile, num};
use crate::interop::values;
use gpui::{
    App, Bounds, Context, DisplayId, Pixels, PlatformDisplay, Point, Size, Window, WindowBounds,
    point, px, size,
};
use serde_json::{Value, json};

impl Explorer {
    pub(in crate::gui) fn track_window_bounds(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.layout.secondary || self.profile.path.is_none() || self.layout.bounds.is_some() {
            return;
        }
        // Window::display は全画面を列挙する。初回と画面の変更通知だけで呼び、
        // スクロール時は GetWindowPlacement や UUID の生成も行わない。
        self.layout.bounds = Some(window.window_bounds());
        self.profile.display = window.display(cx).map(|d| d.id());
        // OS が補正した初期位置と、利用者が後から移動した位置を区別する。
        if !self.profile.preferences_only
            && let Some(mut initial) = self.profile.starting_ui.take()
        {
            self.profile
                .save_placement(&mut initial, window.window_bounds(), cx);
            self.profile.starting_ui = Some(initial);
        }
        cx.observe_window_bounds(window, |this, window, _| {
            this.layout.bounds = Some(window.window_bounds());
        })
        .detach();
        cx.observe_window_display(window, |this, window, cx| {
            this.profile.display = window.display(cx).map(|d| d.id());
            this.layout.bounds = Some(window.window_bounds());
        })
        .detach();
    }
}

// GPUI 0.3.0 の Windows 版は Get/SetWindowPlacement の作業領域座標を使用する。
// 左・上にタスクバーがあっても作業領域の原点はモニターの原点。大きさだけ縮める。
fn workspace(display: &dyn PlatformDisplay) -> Bounds<Pixels> {
    Bounds::new(display.bounds().origin, display.visible_bounds().size)
}

fn coordinates(v: &Value) -> Option<Point<Pixels>> {
    let x = v["X"].as_f64()? as f32;
    let y = v["Y"].as_f64()? as f32;
    (x.is_finite() && y.is_finite()).then(|| point(px(x), px(y)))
}

impl Profile {
    pub(super) fn save_placement(&self, data: &mut Value, state: WindowBounds, cx: &App) {
        let rect = state.get_bounds();
        data["X"] = json!(f32::from(rect.origin.x));
        data["Y"] = json!(f32::from(rect.origin.y));
        data["Width"] = json!(f32::from(rect.size.width));
        data["Height"] = json!(f32::from(rect.size.height));
        data["State"] = json!(if matches!(state, WindowBounds::Maximized(_)) {
            "Maximized"
        } else {
            "Normal"
        });
        // DisplayId は再起動すると変わり得る HMONITOR。GPUI が Windows のデバイス名から
        // 生成した UUID と、当時の画面原点を使う。従来の X、Y はそのまま読み書きする。
        if let Some(display) = self.display.and_then(|id| cx.find_display(id))
            && let Ok(uuid) = display.uuid()
        {
            let origin = display.bounds().origin;
            data["GPUIDisplay"] = json!({
                "Id": uuid.to_string(), "X": f32::from(origin.x), "Y": f32::from(origin.y),
            });
        } else if let Some(fields) = data.as_object_mut() {
            fields.remove("GPUIDisplay");
        }
    }

    fn window_size(&self) -> Size<Pixels> {
        let w = num(&self.data["Width"], 1160., 770., 8192.);
        let h = num(&self.data["Height"], 760., 440., 8192.);
        size(px(w), px(h))
    }

    fn restored_on(
        &self,
        work: Bounds<Pixels>,
        id: Option<&str>,
        multiple: bool,
    ) -> Option<Bounds<Pixels>> {
        let mut origin = coordinates(&self.data)?;
        let saved = &self.data["GPUIDisplay"];
        let known = if let Some(key) = saved["Id"].as_str()
            && let Some(previous) = coordinates(saved)
        {
            if Some(key) != id {
                return None;
            }
            // 配置・拡大率の変更で画面自体の論理原点が変わっても、画面内の距離は保つ。
            origin = work.origin + (origin - previous);
            true
        } else {
            false
        };

        let size = self.window_size();
        let rect = Bounds::new(origin, if multiple { size } else { size.min(&work.size) });
        // 通常版と同様にタイトルバーが届く範囲なら、複数画面にまたがる配置も維持する。
        // Windows 版 GPUI は中心が指定画面の外だと既定サイズに差し替える。
        if work.contains(&rect.center())
            && rect.top() >= work.top()
            && rect.top() + px(40.) <= work.bottom()
            && rect.right().min(work.right()) - rect.left().max(work.left()) >= px(120.)
        {
            return Some(rect);
        }
        known.then(|| Bounds::centered_at(work.center(), size.min(&work.size)))
    }

    pub fn bounds(&self, cx: &App) -> (WindowBounds, Option<DisplayId>) {
        let restored = coordinates(&self.data).and_then(|_| {
            let displays = cx.displays();
            displays.iter().find_map(|display| {
                let id = display.uuid().ok().map(|key| key.to_string());
                self.restored_on(
                    workspace(display.as_ref()),
                    id.as_deref(),
                    displays.len() > 1,
                )
                .map(|bounds| (bounds, Some(display.id())))
            })
        });
        let (bounds, display_id) = restored.unwrap_or_else(|| {
            let size = self.window_size();
            let Some(primary) = cx.primary_display() else {
                return (Bounds::new(Point::default(), size), None);
            };
            let work = workspace(primary.as_ref());
            (
                Bounds::centered_at(work.center(), size.min(&work.size)),
                Some(primary.id()),
            )
        });
        if self.data["State"] == "Maximized" || values::unsigned(&self.data["State"]) == Some(2) {
            (WindowBounds::Maximized(bounds), display_id)
        } else {
            (WindowBounds::Windowed(bounds), display_id)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(x: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(0.)), size(px(1600.), px(1000.)))
    }

    #[test]
    fn saved_window_size_uses_the_matching_monitor_and_rejects_offscreen_coordinates() {
        let mut p = Profile::empty();
        assert_eq!(p.window_size(), size(px(1160.), px(760.)));
        p.data = json!({"Width":"1320","Height":800,"X":-1520,"Y":80});
        assert!(p.restored_on(display(0.), None, true).is_none());
        assert_eq!(
            p.restored_on(display(-1600.), None, true).unwrap().size,
            size(px(1320.), px(800.))
        );
        p.data["X"] = json!(1595);
        assert!(p.restored_on(display(0.), None, false).is_none());
        p.data["X"] = json!(1.0e150);
        assert!(p.restored_on(display(0.), None, false).is_none());
    }

    #[test]
    fn overlapping_logical_coordinates_prefer_the_saved_display_at_each_dpi() {
        let mut p = Profile::empty();
        // 1600 px の主画面の右側に 200% の画面があり、論理 X=800..1600 が重なる。
        p.data = json!({"Width":800,"Height":540,"X":864,"Y":52,
            "GPUIDisplay":{"Id":"second","X":800,"Y":0}});
        assert!(p.restored_on(display(0.), Some("primary"), true).is_none());
        for scale in [1., 1.25, 1.5, 2.] {
            let x = 1600. / scale;
            let rect = p.restored_on(display(x), Some("second"), true).unwrap();
            assert_eq!(rect.origin, point(px(x + 64.), px(52.)));
        }
        let left = p
            .restored_on(display(-1600.), Some("second"), true)
            .unwrap();
        assert_eq!(left.origin, point(px(-1536.), px(52.)));
    }

    #[test]
    fn inaccessible_window_recenters_on_its_display_but_a_spanning_window_stays_put() {
        let mut p = Profile::empty();
        p.data = json!({"Width":1720,"Height":600,"X":-250,"Y":40,
            "GPUIDisplay":{"Id":"primary","X":0,"Y":0}});
        let work = display(0.);
        let spanning = p.restored_on(work, Some("primary"), true).unwrap();
        assert_eq!(spanning.left(), px(-250.));
        assert_eq!(spanning.size.width, px(1720.));
        p.data["Y"] = json!(-200);
        let centered = p.restored_on(work, Some("primary"), false).unwrap();
        assert_eq!(
            centered,
            Bounds::new(point(px(0.), px(200.)), size(px(1600.), px(600.)))
        );
    }
}
