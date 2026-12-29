//! 実際のペインの描画位置を使い、リネーム中の押下と確定キーの競合を調べる。
use super::*;
use egui::{ImeEvent, Key, Modifiers};

fn start(d: &mut Desktop) -> Rect {
    draw(d, vec![press(Key::Home, Modifiers::NONE)]);
    draw(d, vec![press(Key::F2, Modifiers::NONE)]);
    draw(d, vec![]);
    let ctx = d.left.workers.ctx();
    let id = ctx.memory(|m| m.focused()).unwrap();
    let field = ctx.read_response(id).unwrap().rect;
    draw(d, vec![Event::Text("別名".into())]);
    assert_eq!(d.left.explorer.edit.as_ref().unwrap().text, "別名.txt");
    field
}

fn button(pos: egui::Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        pressed,
        button: PointerButton::Primary,
        modifiers: Modifiers::NONE,
    }
}

fn click(d: &mut Desktop, pos: egui::Pos2) {
    draw(d, vec![Event::PointerMoved(pos), button(pos, true)]);
    draw(d, vec![button(pos, false)]);
}

// OS のダブルクリック間隔を変更せず、待機時間を過ぎたフレームだけを進める。
fn expire(pane: &mut Pane) {
    let now = std::time::Instant::now()
        + crate::app::double_click_delay()
        + std::time::Duration::from_secs(1);
    pane.explorer.poll_rename(now, &pane.workers);
}

#[test]
fn selected_name_reclick_waits_then_edits_only_the_same_item() {
    let mut d = split_desktop();
    let field = start(&mut d);
    draw(&mut d, vec![press(Key::Escape, Modifiers::NONE)]);
    draw(&mut d, vec![]);
    let pos = field.left_center() + egui::vec2(8., 0.);
    click(&mut d, pos);
    assert!(d.left.explorer.rename_delay.waiting());
    assert!(d.left.explorer.edit.is_none());
    expire(&mut d.left);
    draw(&mut d, vec![]);
    assert_eq!(d.left.explorer.edit.as_ref().unwrap().text, "0.txt");
    assert!(!d.left.explorer.rename_delay.waiting());
    // 同じ行で編集欄の外をクリックしても、キャンセル後に再度編集に入らない。
    click(&mut d, pos - egui::vec2(19., 0.));
    expire(&mut d.left);
    assert!(d.left.explorer.edit.is_none());
    // 別の行を初めて選択しただけの場合も同じ。
    let next = pos + egui::vec2(0., d.left.explorer.tabs[0].row_height());
    click(&mut d, next);
    assert_eq!(d.left.explorer.tabs[0].single_index(), Some(1));
    assert!(!d.left.explorer.rename_delay.waiting());
}

#[test]
fn delayed_rename_is_cancelled_by_input_pane_switch_or_new_listing() {
    for case in 0..5 {
        let mut d = split_desktop();
        let field = start(&mut d);
        draw(&mut d, vec![press(Key::Escape, Modifiers::NONE)]);
        draw(&mut d, vec![]);
        let pos = field.left_center() + egui::vec2(8., 0.);
        click(&mut d, pos);
        assert!(d.left.explorer.rename_delay.waiting());
        match case {
            0 => draw(&mut d, vec![press(Key::Escape, Modifiers::NONE)]),
            1 => draw(&mut d, vec![Event::WindowFocused(false)]),
            2 => {
                let right = d.bounds.unwrap()[1].center();
                click(&mut d, right);
                assert!(d.right_active);
            }
            3 => d.left.explorer.tabs[0].order_revision += 1,
            // ダブルクリックの2回目を押した時点で、開く前に編集予約を取り消す。
            _ => draw(&mut d, vec![button(pos, true)]),
        }
        expire(&mut d.left);
        assert!(d.left.explorer.edit.is_none(), "{case}");
    }
}

#[test]
fn rename_click_selects_the_other_row_and_preserves_the_original_name() {
    let mut d = split_desktop();
    let field = start(&mut d);
    let pos = field.left_center() + egui::vec2(8., 0.);
    click(&mut d, pos);
    assert!(d.left.explorer.edit.is_some());
    // テキスト選択で枠の外までドラッグして離しても、押し始めた位置は欄内。
    let next = pos + egui::vec2(0., d.left.explorer.tabs[0].row_height());
    drag(&mut d, pos, next);
    assert!(d.left.explorer.edit.is_some());
    click(&mut d, next);
    let app = &d.left.explorer;
    assert!(!app.busy && app.edit.is_none());
    assert_eq!(app.tabs[0].single_index(), Some(1));
    assert_eq!(app.tabs[0].entries[0].name, "0.txt");
    start(&mut d);
    let right = d.bounds.unwrap()[1].center();
    click(&mut d, right);
    assert!(d.right_active && d.left.explorer.edit.is_none() && !d.left.explorer.busy);
}

#[test]
fn rename_dismissal_keeps_ime_and_ignores_simultaneous_confirmation() {
    let mut d = split_desktop();
    start(&mut d);
    draw(
        &mut d,
        vec![Event::Ime(ImeEvent::Preedit {
            text: "かな".into(),
            active_range_chars: None,
        })],
    );
    draw(&mut d, vec![Event::WindowFocused(false)]);
    draw(
        &mut d,
        vec![
            Event::WindowFocused(true),
            Event::Ime(ImeEvent::Commit("仮名".into())),
        ],
    );
    assert!(d.left.explorer.edit.is_some());
    draw(
        &mut d,
        vec![
            Event::WindowFocused(false),
            press(Key::Enter, Modifiers::NONE),
        ],
    );
    assert!(d.left.explorer.edit.is_none() && !d.left.explorer.busy);
    assert!(d.left.explorer.tabs[0].single_index().is_some());
    draw(&mut d, vec![Event::WindowFocused(true)]);
    start(&mut d);
    draw(
        &mut d,
        vec![
            press(Key::Escape, Modifiers::NONE),
            Event::WindowFocused(false),
        ],
    );
    assert!(d.left.explorer.edit.is_none() && !d.left.explorer.busy);
}

#[test]
fn rename_inside_and_outside_clicks_in_each_view_mode() {
    for (mode, _) in view::grid::Mode::CHOICES {
        let mut d = split_desktop();
        d.left.explorer.tabs[0].mode = mode;
        let field = start(&mut d);
        click(&mut d, field.center());
        assert!(d.left.explorer.edit.is_some(), "{mode:?}");
        let blank = d.bounds.unwrap()[0].left_bottom() + egui::vec2(20., -42.);
        click(&mut d, blank);
        assert!(
            d.left.explorer.edit.is_none() && !d.left.explorer.busy,
            "{mode:?}"
        );
    }
}
