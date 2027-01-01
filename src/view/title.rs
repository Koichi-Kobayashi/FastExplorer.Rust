//! 1ウィンドウに1本のタイトルバー。履歴とコマンドは操作中のペインに送る。
use super::*;
use egui::ViewportCommand as Window;
use std::cell::Cell;
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    Graphics::Gdi::ScreenToClient,
    System::DataExchange::{AddClipboardFormatListener, RemoveClipboardFormatListener},
    UI::{
        Input::KeyboardAndMouse::{
            GetCapture, ReleaseCapture, SetCapture, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT,
            TrackMouseEvent,
        },
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

pub const HEIGHT: f32 = 48.;
pub(super) const RESIZE_EDGE: f32 = 5.;
const SUBCLASS: usize = 0x46455442;

#[derive(Clone, Copy)]
struct Layout {
    bar: Rect,
    field: Option<Rect>,
    dpi: f32,
    modal: bool,
}
impl Layout {
    // 描画とWindowsへの応答でボタンの範囲を共有する。幅はDIP。
    fn button(self, index: usize) -> Rect {
        rect(
            self.bar.right() - (3 - index) as f32 * 46.,
            self.bar.top(),
            46.,
            32.,
        )
    }

    fn new(bar: Rect, app: &Explorer, ui: &Ui) -> Self {
        let w = (bar.width() - 484.).clamp(100., 448.);
        let field = app
            .preferences
            .show_command
            .then(|| Rect::from_center_size(bar.center(), vec2(w, 31.)));
        Self {
            bar,
            field,
            dpi: ui.pixels_per_point(),
            modal: !ui.is_enabled(),
        }
    }
    fn hit_test(self, pos: egui::Pos2, height: f32, maximized: bool) -> u32 {
        let x = pos.x;
        let y = pos.y;
        let width = self.bar.width();
        if !maximized {
            let side = if x < RESIZE_EDGE {
                -1
            } else if x >= width - RESIZE_EDGE {
                1
            } else {
                0
            };
            let end = if y < RESIZE_EDGE {
                -1
            } else if y >= height - RESIZE_EDGE {
                1
            } else {
                0
            };
            match (side, end) {
                (-1, -1) => return HTTOPLEFT,
                (1, -1) => return HTTOPRIGHT,
                (-1, 1) => return HTBOTTOMLEFT,
                (1, 1) => return HTBOTTOMRIGHT,
                (-1, _) => return HTLEFT,
                (1, _) => return HTRIGHT,
                (_, -1) => return HTTOP,
                (_, 1) => return HTBOTTOM,
                _ => {}
            }
        }
        // Windows 11のSnap候補を表示するため、最大化だけを非クライアント領域とする。
        // 閉じるボタンとの境界は重複させない。
        let max = self.button(1);
        if !self.modal && max.contains(pos) && x < max.right() && y < max.bottom() {
            return HTMAXBUTTON;
        }
        if self.modal
            || !self.bar.contains(pos)
            || (118.0..217.).contains(&x)
            || self.field.is_some_and(|r| r.contains(pos))
            || x >= width - 183.
        {
            HTCLIENT
        } else {
            HTCAPTION
        }
    }
}

thread_local! {
    // WindowsにRustのポインターを渡さず、このUIスレッドの直近の座標だけを使う。
    static PLACES_CHANGED:Cell<bool>=const {Cell::new(false)};
    static FRAME_PRESSED:Cell<bool>=const {Cell::new(false)};
    static SESSION_END:Cell<SessionEnd>=const {Cell::new(SessionEnd::Running)};
    static OUTSIDE_RELEASE:Cell<Option<egui::Pos2>>=const {Cell::new(None)};
    static LAYOUT:Cell<Option<Layout>>=const {Cell::new(None)};
    static MAX_HOVER:Cell<bool>=const {Cell::new(false)};
    static MAX_PRESS:Cell<Option<HWND>>=const {Cell::new(None)};
}

// 終了の問い合わせは取り消されることもある。通常の閉じる操作や
// トレイの「終了」と混同せず、メッセージ処理中はファイルへの書き込みを待たない。
#[derive(Clone, Copy, PartialEq, Eq)]
enum SessionEnd {
    Running,
    SaveRequested,
    SavedOrHidden,
}

pub(crate) fn ending_session() -> bool {
    SESSION_END.get() != SessionEnd::Running
}

pub(crate) fn session_message(message: u32, confirmed: bool) {
    SESSION_END.set(match message {
        WM_QUERYENDSESSION => SessionEnd::SaveRequested,
        WM_ENDSESSION if confirmed => SessionEnd::SaveRequested,
        WM_ENDSESSION => SessionEnd::Running,
        _ => return,
    });
}

pub(crate) fn take_session_save(closing: bool, hidden: bool) -> bool {
    let state = SESSION_END.get();
    if state == SessionEnd::Running {
        return false;
    }
    // 待機中は格納前の保存を維持。復帰しても古い保存要求を持ち越さない。
    SESSION_END.set(SessionEnd::SavedOrHidden);
    !hidden && (state == SessionEnd::SaveRequested || closing)
}

#[derive(Default)]
pub struct Caption {
    window: Option<HWND>,
    update_busy: bool,
}

// ENDSESSION_CLOSEAPP は Restart Manager などが対象アプリを閉じる照会。
// 通常のシャットダウン、ログオフ、強制終了は従来の Windows 処理を通す。
fn defer_update(message: u32, flags: u32, busy: bool) -> bool {
    busy && message == WM_QUERYENDSESSION
        && flags & ENDSESSION_CLOSEAPP != 0
        && flags & (ENDSESSION_CRITICAL | ENDSESSION_LOGOFF) == 0
}

impl Drop for Caption {
    fn drop(&mut self) {
        if let Some(hwnd) = self.window {
            SESSION_END.set(SessionEnd::Running);
            MAX_HOVER.set(false);
            MAX_PRESS.set(None);
            LAYOUT.set(None);
            unsafe {
                let _ = RemoveClipboardFormatListener(hwnd);
                let _ = RemoveWindowSubclass(hwnd, Some(callback), SUBCLASS);
            }
        }
    }
}

// ドラッグ、ダブルクリック、画面端へのスナップ、四辺のリサイズはWindowsが処理する。
unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    update_busy: usize,
) -> LRESULT {
    unsafe {
        // 枠なし窓では標準枠の最大化クリックが働かない。押下した窓で解放を受け、
        // 同じボタンの上で離したときだけ実行する。egui側へ二重に通知しない。
        if MAX_PRESS.get() == Some(hwnd) {
            if matches!(msg, WM_CAPTURECHANGED | WM_CANCELMODE | WM_KILLFOCUS) {
                MAX_PRESS.set(None);
                if msg != WM_CAPTURECHANGED && GetCapture() == hwnd {
                    let _ = ReleaseCapture();
                }
            } else if msg == WM_LBUTTONUP {
                MAX_PRESS.set(None);
                let _ = ReleaseCapture();
                let zoomed = IsZoomed(hwnd).as_bool();
                let mut client = Default::default();
                if let Some(layout) = LAYOUT.get()
                    && GetClientRect(hwnd, &mut client).is_ok()
                {
                    let point = pos2(l.0 as i16 as f32, (l.0 >> 16) as i16 as f32) / layout.dpi;
                    if layout.hit_test(point, client.bottom as f32 / layout.dpi, zoomed)
                        == HTMAXBUTTON
                    {
                        let _ = ShowWindow(hwnd, if zoomed { SW_RESTORE } else { SW_MAXIMIZE });
                    }
                }
                return LRESULT(0);
            }
        }
        // WM_NCMOUSEMOVE は egui に届かない。標準の処理はそのまま通し、
        // 出入りの時だけ独自タイトルバーの背景を更新する。
        if matches!(
            msg,
            WM_NCMOUSEMOVE | WM_NCMOUSELEAVE | WM_MOUSEMOVE | WM_KILLFOCUS
        ) {
            let over = msg == WM_NCMOUSEMOVE && w.0 == HTMAXBUTTON as usize;
            if MAX_HOVER.replace(over) != over {
                if over {
                    let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_NONCLIENT | TME_LEAVE,
                        hwndTrack: hwnd,
                        ..Default::default()
                    });
                }
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
            }
        }
        // マウスキャプチャ中は領域外でも Windows からボタン解放が届く。
        // winit の CursorLeft で座標が失われる場合に備え、実際の解放位置だけ記録する。
        if msg == WM_LBUTTONDOWN || msg == WM_KILLFOCUS {
            OUTSIDE_RELEASE.set(None);
        } else if msg == WM_LBUTTONUP
            && let Some(layout) = LAYOUT.get()
        {
            let x = l.0 as i16 as i32;
            let y = (l.0 >> 16) as i16 as i32;
            let mut rect = Default::default();
            if GetClientRect(hwnd, &mut rect).is_ok()
                && (x < 0 || y < 0 || x >= rect.right || y >= rect.bottom)
            {
                OUTSIDE_RELEASE.set(Some(pos2(x as f32 / layout.dpi, y as f32 / layout.dpi)));
                let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
            }
        }
        // タイトルバーの余白やサイズ変更枠の押下は、egui に届かない。
        // Windows の移動・リサイズ処理はそのまま通す。
        if matches!(msg, WM_NCLBUTTONDOWN | WM_NCRBUTTONDOWN | WM_NCMBUTTONDOWN) {
            FRAME_PRESSED.set(true);
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
            if msg == WM_NCLBUTTONDOWN && w.0 == HTMAXBUTTON as usize {
                SetCapture(hwnd);
                if GetCapture() == hwnd {
                    MAX_PRESS.set(Some(hwnd));
                    return LRESULT(0);
                }
            }
        }
        if matches!(msg, WM_QUERYENDSESSION | WM_ENDSESSION) {
            // 終了に同意していない段階では格納・復帰を止めず、終了保存も発行しない。
            if defer_update(msg, l.0 as u32, update_busy != 0) {
                return LRESULT(0);
            }
            session_message(msg, w.0 != 0);
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
        }
        if msg == WM_CLIPBOARDUPDATE {
            // 切り取りの薄い表示を更新する。クリップボードの中身は読まず、
            // 通常描画時に保存済みのシーケンス番号との比較だけを行う。
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
        }
        if msg == WM_DEVICECHANGE || super::theme::settings_changed(msg) {
            if msg == WM_DEVICECHANGE {
                crate::app::network_load::invalidate_drives();
            } else if msg == WM_SETTINGCHANGE {
                crate::dates::invalidate_region();
            }
            if matches!(msg, WM_DEVICECHANGE | WM_SETTINGCHANGE) {
                PLACES_CHANGED.set(true);
            }
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
        }
        if msg == WM_NCHITTEST
            && let Some(layout) = LAYOUT.get()
        {
            let mut point = POINT {
                x: l.0 as i16 as i32,
                y: (l.0 >> 16) as i16 as i32,
            };
            let mut client = Default::default();
            if ScreenToClient(hwnd, &mut point).as_bool()
                && GetClientRect(hwnd, &mut client).is_ok()
            {
                let pos = pos2(point.x as f32 / layout.dpi, point.y as f32 / layout.dpi);
                let hit = layout.hit_test(
                    pos,
                    client.bottom as f32 / layout.dpi,
                    IsZoomed(hwnd).as_bool(),
                );
                return LRESULT(hit as isize);
            }
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

impl Caption {
    pub fn recover_tab_release(
        &self,
        input: &mut egui::RawInput,
        dragging: impl FnOnce(Option<egui::Pos2>) -> bool,
    ) {
        let Some(pos) = OUTSIDE_RELEASE.take() else {
            return;
        };
        // 押してから離すまでが1フレームに収まる場合も、直近の押下位置から判定する。
        let press = input.events.iter().rev().find_map(|e| match e {
            egui::Event::PointerButton {
                button: egui::PointerButton::Primary,
                pressed: true,
                pos,
                ..
            } => Some(*pos),
            _ => None,
        });
        if !input.focused || !dragging(press) {
            return;
        }
        // egui-winit は最後にマウスが動いた位置を解放位置に使う。すでに解放が
        // あれば実際の位置に直し、CursorLeft で失われた場合だけ1件補う。
        let last = input.events.iter_mut().rev().find(|e| {
            matches!(
                e,
                egui::Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    ..
                }
            )
        });
        if let Some(egui::Event::PointerButton {
            pressed: false,
            pos: old,
            ..
        }) = last
        {
            *old = pos;
        } else {
            input.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
    }

    pub fn take_frame_press(&self) -> bool {
        FRAME_PRESSED.replace(false)
    }

    pub fn places_changed(&self) -> bool {
        PLACES_CHANGED.replace(false)
    }
    pub fn attach(&mut self, frame: &eframe::Frame) {
        if self.window.is_none()
            && let Some(hwnd) = crate::session::hwnd(frame)
            && unsafe { SetWindowSubclass(hwnd, Some(callback), SUBCLASS, 0) }.as_bool()
        {
            self.window = Some(hwnd);
            // 登録に失敗した場合も従来のフォーカス復帰時の照合は有効。
            let _ = unsafe { AddClipboardFormatListener(hwnd) };
        }
    }

    // 同じ HWND・関数・識別子で登録済みの参照値だけを更新する。
    // コールバックには画面へのポインターを渡さず、他の窓の判定に影響させない。
    pub(crate) fn set_update_busy(&mut self, busy: bool) {
        if self.update_busy != busy
            && let Some(hwnd) = self.window
            && unsafe { SetWindowSubclass(hwnd, Some(callback), SUBCLASS, usize::from(busy)) }
                .as_bool()
        {
            self.update_busy = busy;
        }
    }
}

impl Screen {
    pub fn title(&mut self, ui: &mut Ui, app: &Explorer, number: Option<usize>) -> Vec<Message> {
        let p = Palette::themed(ui.visuals().dark_mode, app.preferences.scheme);
        let r = strip(ui.max_rect(), ui.max_rect().top(), HEIGHT);
        let layout = Layout::new(r, app, ui);
        LAYOUT.set(Some(layout));
        let mut out = Vec::new();
        ui.painter().rect_filled(r, 0, p.window);
        app.background.paint(ui, r);
        ui.painter()
            .hline(r.x_range(), r.bottom() - 1., (1., p.stroke));
        if let Some(n) = number {
            let color = crate::desktop::identity::color(n);
            let area = rect(7., r.top() + 11., 34., 26.);
            ui.painter()
                .rect_filled(area, 6, color.gamma_multiply(0.18));
            ui.painter()
                .rect_stroke(area, 6, (1., color), egui::StrokeKind::Inside);
            ui.painter().text(
                area.center(),
                egui::Align2::CENTER_CENTER,
                format!("#{n}"),
                egui::FontId::proportional(12.),
                p.text,
            );
        } else if let Some(icon) = crate::APP_ICON.as_ref() {
            // 複数ウィンドウの識別番号が出ていないときだけ、アプリのアイコンを描く。
            let texture = self.title_icon.get_or_insert_with(|| {
                let size = [icon.width as usize, icon.height as usize];
                let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
                ui.ctx()
                    .load_texture("app-icon", image, egui::TextureOptions::LINEAR)
            });
            ui.painter().image(
                texture.id(),
                Rect::from_center_size(pos2(24., r.center().y), vec2(22., 22.)),
                Rect::from_min_max(egui::Pos2::ZERO, pos2(1., 1.)),
                Color::WHITE,
            );
        } else {
            glyph(ui, rect(10., r.top(), 28., HEIGHT), '\u{e8b7}', p.text, 15.);
        }
        label(
            ui,
            rect(47., r.top(), 74., HEIGHT),
            "Fast Explorer",
            p.text,
            12.,
        );
        for (x, icon, name, direction) in [
            (119., '\u{e72b}', tr("前に選択したタブ"), Direction::Back),
            (150., '\u{e72a}', tr("次に選択したタブ"), Direction::Forward),
        ] {
            if tool(
                ui,
                p,
                rect(x, r.top() + 9., 30., 30.),
                icon,
                name,
                app.tab_history.peek(direction).is_some(),
            ) {
                out.push(Message::TabHistory(direction));
            }
        }
        if tool(
            ui,
            p,
            rect(181., r.top() + 9., 30., 30.),
            '\u{e823}',
            tr("閉じたタブの履歴（Ctrl+Shift+T）"),
            app.can_restore(),
        ) {
            out.push(Message::ClosedTabMenu);
        }
        if let Some(field) = layout.field {
            if let Some(edit) = app
                .edit
                .as_ref()
                .filter(|e| matches!(e.kind, EditKind::Command))
            {
                editor(
                    ui,
                    field,
                    edit,
                    self.focused_command != Some(edit.id),
                    edit.text.chars().count(),
                    14.,
                    &mut out,
                );
                self.focused_command = Some(edit.id);
                suggestions(ui, app, p, field, &mut out);
            } else {
                ui.painter().rect_filled(field, 5, p.bar);
                ui.painter()
                    .rect_stroke(field, 5, (1., p.stroke), egui::StrokeKind::Inside);
                glyph(
                    ui,
                    field.with_max_x(field.left() + 24.),
                    '\u{e76c}',
                    p.accent,
                    10.,
                );
                label(
                    ui,
                    field.with_min_x(field.left() + 24.),
                    tr("コマンドを入力"),
                    p.muted,
                    13.,
                );
                if hit(
                    ui,
                    field,
                    ui.scope_id().with("command"),
                    tr("コマンドを入力（/）"),
                )
                .on_hover_text(tr("コマンドを入力（/）"))
                .clicked()
                {
                    out.push(Message::Command);
                }
            }
        }
        if tool(
            ui,
            p,
            rect(r.right() - 178., r.top() + 8., 32., 32.),
            if app.vertical { '\u{e8a1}' } else { '\u{e89f}' },
            if app.vertical {
                tr("横タブに切り替え")
            } else {
                tr("縦タブに切り替え")
            },
            true,
        ) {
            out.push(Message::Vertical(!app.vertical));
        }
        let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        for (i, (icon, name, cmd)) in [
            ('\u{e921}', tr("最小化"), Window::Minimized(true)),
            (
                if max { '\u{e923}' } else { '\u{e922}' },
                if max {
                    tr("元のサイズに戻す")
                } else {
                    tr("最大化")
                },
                Window::Maximized(!max),
            ),
            ('\u{e8bb}', tr("閉じる"), Window::Close),
        ]
        .into_iter()
        .enumerate()
        {
            let b = layout.button(i);
            let resp = hit(ui, b, ui.scope_id().with(("title", i)), name);
            let mut fg = p.text;
            if resp.hovered() || (i == 1 && MAX_HOVER.get() && !layout.modal) {
                let fill = if i == 2 {
                    fg = Color::WHITE;
                    Color::from_rgb(196, 43, 28)
                } else {
                    p.hover
                };
                ui.painter().rect_filled(b, 0, fill);
            }
            glyph(ui, b, icon, fg, 11.);
            if resp.on_hover_text(name).clicked() {
                ui.ctx().send_viewport_cmd(cmd);
            }
        }
        if !ui.is_enabled() {
            out.clear();
        }
        out
    }
}

#[test]
fn store_update_query_is_scoped_to_the_busy_window_and_released_after_edit()
-> windows::core::Result<()> {
    use windows::{Win32::System::Threading::GetCurrentThreadId, core::w};

    // テストスレッドが作るメッセージ専用窓。列挙せず、既存 HWND は受け取らない。
    struct Probe(HWND);
    impl Probe {
        fn new() -> windows::core::Result<Self> {
            let hwnd = unsafe {
                CreateWindowExW(
                    Default::default(),
                    w!("STATIC"),
                    None,
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    None,
                    None,
                )?
            };
            assert!(!hwnd.0.is_null() && hwnd != HWND_BROADCAST && hwnd != HWND_MESSAGE);
            let probe = Self(hwnd);
            probe.check_owner();
            unsafe { SetWindowSubclass(hwnd, Some(callback), SUBCLASS, 0) }.ok()?;
            Ok(probe)
        }

        fn check_owner(&self) {
            let mut pid = 0;
            unsafe {
                assert_eq!(
                    GetWindowThreadProcessId(self.0, Some(&mut pid)),
                    GetCurrentThreadId()
                );
                assert_eq!(pid, std::process::id());
                assert!(!IsWindowVisible(self.0).as_bool());
            }
        }

        fn query(&self, flags: u32) -> bool {
            self.check_owner();
            let result = unsafe {
                SendMessageW(
                    self.0,
                    WM_QUERYENDSESSION,
                    None,
                    Some(LPARAM(flags as isize)),
                )
            };
            if result.0 == 0 {
                assert!(!ending_session());
            }
            // 照会の取り消しだけを送り、実際のシステム終了は要求しない。
            self.check_owner();
            unsafe { SendMessageW(self.0, WM_ENDSESSION, None, None) };
            assert!(!ending_session());
            result.0 != 0
        }
    }
    impl Drop for Probe {
        fn drop(&mut self) {
            unsafe {
                let _ = DestroyWindow(self.0);
            }
        }
    }

    let first = Probe::new()?;
    let second = Probe::new()?;
    let mut caption = Caption {
        window: Some(first.0),
        ..Default::default()
    };
    caption.set_update_busy(true);
    assert!(!first.query(ENDSESSION_CLOSEAPP));
    assert!(second.query(ENDSESSION_CLOSEAPP));
    assert!(first.query(ENDSESSION_LOGOFF));
    assert!(first.query(0));
    caption.set_update_busy(false);
    assert!(first.query(ENDSESSION_CLOSEAPP));
    Ok(())
}

#[test]
fn only_defer_closeapp_queries_for_busy_packaged_windows() {
    assert!(defer_update(WM_QUERYENDSESSION, ENDSESSION_CLOSEAPP, true));
    assert!(!defer_update(
        WM_QUERYENDSESSION,
        ENDSESSION_CLOSEAPP,
        false
    ));
    for flags in [
        0,
        ENDSESSION_LOGOFF,
        ENDSESSION_CRITICAL,
        ENDSESSION_CLOSEAPP | ENDSESSION_LOGOFF,
        ENDSESSION_CLOSEAPP | ENDSESSION_CRITICAL,
    ] {
        assert!(!defer_update(WM_QUERYENDSESSION, flags, true));
    }
    for message in [WM_CLOSE, WM_ENDSESSION] {
        assert!(!defer_update(message, ENDSESSION_CLOSEAPP, true));
    }
}

#[test]
fn windows_session_end_stops_tray_restore_until_cancellation() {
    session_message(WM_QUERYENDSESSION, false);
    assert!(ending_session());
    assert!(take_session_save(false, false));
    assert!(!take_session_save(false, false));
    session_message(WM_ENDSESSION, false);
    assert!(!ending_session());
    assert!(!take_session_save(true, false));
    session_message(WM_QUERYENDSESSION, false);
    session_message(WM_ENDSESSION, true);
    assert!(take_session_save(false, false));
    assert!(ending_session());
    session_message(WM_ENDSESSION, false);
}

#[test]
fn session_end_coalesces_before_paint_and_never_resaves_a_hidden_window() {
    // 照会と取消が同じ描画の前に届いた場合は保存しない。
    session_message(WM_QUERYENDSESSION, false);
    session_message(WM_ENDSESSION, false);
    assert!(!take_session_save(false, false));
    for closing in [false, true] {
        session_message(WM_QUERYENDSESSION, false);
        assert!(!take_session_save(closing, true));
        assert!(!take_session_save(false, false));
        session_message(WM_ENDSESSION, true);
        assert!(!take_session_save(closing, true));
        assert!(ending_session());
        session_message(WM_ENDSESSION, false);
    }
    session_message(WM_QUERYENDSESSION, false);
    assert!(take_session_save(false, false));
    // 照会後に状態が変化した場合、確定と WM_CLOSE では最新の状態を再取得する。
    session_message(WM_ENDSESSION, true);
    assert!(take_session_save(false, false));
    assert!(!take_session_save(false, false));
    assert!(take_session_save(true, false));
    session_message(WM_ENDSESSION, false);
}

#[test]
fn tab_drag_recovers_only_the_current_native_release() {
    let caption = Caption::default();
    let mut input = egui::RawInput::default();
    let start = pos2(160., 42.);
    let end = pos2(-34., 80.);
    let button = |pressed| egui::Event::PointerButton {
        pos: start,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    for events in [
        vec![button(true), egui::Event::PointerGone],
        vec![button(true), button(false)],
        vec![button(false), button(true)],
        vec![button(false)],
    ] {
        input.events = events;
        let pressed_here = input.events.len() > 1;
        OUTSIDE_RELEASE.set(Some(end));
        caption.recover_tab_release(&mut input, |press| {
            assert_eq!(press, pressed_here.then_some(start));
            true
        });
        assert!(
            matches!(input.events.last(), Some(egui::Event::PointerButton {
            pressed: false, pos, ..
        }) if *pos == end)
        );
        assert_eq!(
            input
                .events
                .iter()
                .filter(|e| matches!(e,
                    egui::Event::PointerButton { pressed: false, pos, .. } if *pos == end
                ))
                .count(),
            1
        );
        assert!(!matches!(
            input.events.as_slice(),
            [
                ..,
                egui::Event::PointerButton { pressed: false, .. },
                egui::Event::PointerButton { pressed: false, .. }
            ]
        ));
    }
    input.events = vec![button(true)];
    OUTSIDE_RELEASE.set(Some(end));
    caption.recover_tab_release(&mut input, |_| false);
    assert_eq!(input.events.len(), 1);
}

#[test]
fn snap_only_uses_the_maximize_button_outside_resize_edges_and_dialogs() {
    for dpi in [1., 1.25, 1.5, 2.] {
        let layout = Layout {
            bar: rect(0., 0., 1366. / dpi, HEIGHT),
            field: None,
            dpi,
            modal: false,
        };
        let max = layout.button(1);
        let at = |x: f32, y: f32| pos2((x * dpi).round() / dpi, (y * dpi).round() / dpi);
        let middle = at(max.center().x, 18.);
        for zoomed in [true, false] {
            assert_eq!(layout.hit_test(middle, 740., zoomed), HTMAXBUTTON);
            for other in [
                layout.button(0).center(),
                layout.button(2).center(),
                max.right_center(),
                max.center_bottom(),
            ] {
                assert_eq!(layout.hit_test(other, 740., zoomed), HTCLIENT);
            }
            assert_eq!(
                Layout {
                    modal: true,
                    ..layout
                }
                .hit_test(middle, 740., zoomed),
                HTCLIENT
            );
        }
        assert_eq!(layout.hit_test(at(middle.x, 1.), 740., false), HTTOP);
        assert_eq!(layout.hit_test(at(middle.x, 1.), 740., true), HTMAXBUTTON);
    }
}

#[test]
fn title_controls_do_not_drag_and_maximized_edges_are_not_resize_handles() {
    let layout = Layout {
        bar: rect(0., 0., 1024., HEIGHT),
        field: Some(rect(320., 8., 384., 32.)),
        dpi: 1.5,
        modal: false,
    };
    for x in [130., 160., 199., 450., 900., 998.] {
        assert_eq!(layout.hit_test(pos2(x, 21.), 740., false), HTCLIENT);
    }
    assert_eq!(layout.hit_test(pos2(265., 21.), 740., false), HTCAPTION);
    let blocked = Layout {
        modal: true,
        ..layout
    };
    assert_eq!(blocked.hit_test(pos2(265., 21.), 740., false), HTCLIENT);
    assert_eq!(
        layout.hit_test(pos2(1022., 739.), 740., false),
        HTBOTTOMRIGHT
    );
    assert_eq!(layout.hit_test(pos2(1022., 739.), 740., true), HTCLIENT);
}
