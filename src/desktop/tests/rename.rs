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

// 実データと分離し、もし Enter が誤った対象に届いても外部アプリを開かないよう、
// 項目はすべて一時フォルダーにする。draw は明示的に process するまで結果を受け取らない。
fn edit_first_folder(name: &str) -> (tempfile::TempDir, Desktop) {
    let root = tempfile::tempdir().unwrap();
    for dir in ["A", "B", "C", "A/先頭"] {
        std::fs::create_dir(root.path().join(dir)).unwrap();
    }
    let mut d = split_desktop();
    d.left
        .explorer
        .update(Message::Navigate(root.path().to_owned()), &d.left.workers);
    wait_for_folder(&mut d.left);
    draw(&mut d, vec![press(Key::Home, Modifiers::NONE)]);
    draw(&mut d, vec![press(Key::F2, Modifiers::NONE)]);
    draw(&mut d, vec![]);
    assert_eq!(d.left.explorer.edit.as_ref().unwrap().text, "A");
    d.left
        .explorer
        .update(Message::EditText(name.into()), &d.left.workers);
    (root, d)
}

fn finish_change(pane: &mut Pane) {
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while pane.explorer.busy || pane.explorer.tabs[pane.explorer.active].loading {
        assert!(std::time::Instant::now() < limit);
        pane.process();
        std::thread::yield_now();
    }
}

#[test]
fn invalid_rename_keeps_text_and_selection_until_corrected() {
    for bad in ["CON.txt", "末尾.", "不正?名", &"📁".repeat(128)] {
        let (root, mut d) = edit_first_folder(bad);
        draw(&mut d, vec![press(Key::Enter, Modifiers::NONE)]);
        draw(&mut d, vec![]);
        let app = &mut d.left.explorer;
        assert!(!app.busy && !app.note.is_empty());
        assert_eq!(app.edit.as_ref().unwrap().text, bad);
        assert_eq!(app.tabs[0].single_path(), Some(root.path().join("A")));
        app.update(Message::EditText("修正済み".into()), &d.left.workers);
        draw(&mut d, vec![press(Key::Enter, Modifiers::NONE)]);
        finish_change(&mut d.left);
        assert!(root.path().join("修正済み").is_dir());
        assert!(!root.path().join("A").exists());
        assert!(d.left.explorer.edit.is_none());
    }
}

#[test]
fn locked_file_retries_only_the_original_item_even_when_the_name_is_corrected()
-> std::io::Result<()> {
    use std::{
        fs::{self, File, FileTimes},
        os::windows::fs::{FileTimesExt, OpenOptionsExt},
    };
    use windows::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};

    for replace in [false, true] {
        let root = tempfile::tempdir()?;
        let source = root.path().join("資料.txt");
        let saved = root.path().join("元の実体.txt");
        let target = root.path().join("修正後.txt");
        fs::write(&source, b"ORIGINAL")?;
        let mut d = split_desktop();
        d.left
            .explorer
            .update(Message::Navigate(root.path().to_owned()), &d.left.workers);
        wait_for_folder(&mut d.left);
        draw(&mut d, vec![press(Key::Home, Modifiers::NONE)]);
        draw(&mut d, vec![press(Key::F2, Modifiers::NONE)]);
        draw(&mut d, vec![]);
        d.left
            .explorer
            .update(Message::EditText("変更先.txt".into()), &d.left.workers);
        // Windows の共有違反を起こす。属性照合は許可し、削除・改名だけを拒否する。
        let lock = File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
            .open(&source)?;
        draw(&mut d, vec![press(Key::Enter, Modifiers::NONE)]);
        finish_change(&mut d.left);
        assert_eq!(d.left.explorer.edit.as_ref().unwrap().text, "変更先.txt");
        assert_eq!(
            d.left.explorer.tabs[0].single_path().as_ref(),
            Some(&source)
        );
        assert!(!d.left.explorer.note.is_empty());
        assert!(!root.path().join("変更先.txt").try_exists()?);
        drop(lock);
        draw(&mut d, vec![]);
        if replace {
            // 別プロセスによる置換を再現。名前・サイズ・作成/更新日時がすべて同じでも
            // 元ファイルを残しておけば実体の ID は必ず異なる。
            fs::rename(&source, &saved)?;
            let old = saved.metadata()?;
            fs::write(&source, b"REPLACED")?;
            File::options().write(true).open(&source)?.set_times(
                FileTimes::new()
                    .set_created(old.created()?)
                    .set_modified(old.modified()?),
            )?;
            assert_eq!(source.metadata()?.created()?, old.created()?);
            assert_eq!(source.metadata()?.modified()?, old.modified()?);
        }
        d.left
            .explorer
            .update(Message::EditText("修正後.txt".into()), &d.left.workers);
        draw(&mut d, vec![press(Key::Enter, Modifiers::NONE)]);
        finish_change(&mut d.left);
        assert!(d.left.explorer.edit.is_none());
        if replace {
            assert!(!target.try_exists()?);
            assert_eq!(fs::read(&source)?, b"REPLACED");
            assert_eq!(fs::read(&saved)?, b"ORIGINAL");
        } else {
            assert_eq!(fs::read(&target)?, b"ORIGINAL");
            assert!(!source.try_exists()?);
            assert_eq!(d.left.explorer.tabs[0].single_path(), Some(target));
        }
    }
    Ok(())
}

#[test]
fn second_enter_after_commit_opens_only_the_renamed_folder_and_selects_its_first_row() {
    for same_frame in [false, true] {
        let (root, mut d) = edit_first_folder("  Z  ");
        let enter = press(Key::Enter, Modifiers::NONE);
        if same_frame {
            draw(&mut d, vec![enter.clone(), enter]);
        } else {
            draw(&mut d, vec![enter.clone()]);
            assert!(d.left.explorer.busy && d.left.explorer.edit.is_none());
            draw(&mut d, vec![enter.clone(), enter]);
        }
        finish_change(&mut d.left);
        let tab = &d.left.explorer.tabs[0];
        let renamed = root.path().join("Z");
        assert_eq!(tab.history.current(), Some(renamed.as_path()));
        assert_eq!(tab.single_path(), Some(renamed.join("先頭")));
    }
}

#[test]
fn f2_reopens_the_new_name_and_enter_respects_a_locked_source_tab() {
    let (root, mut d) = edit_first_folder("Z");
    draw(&mut d, vec![press(Key::Enter, Modifiers::NONE)]);
    draw(&mut d, vec![press(Key::F2, Modifiers::NONE)]);
    finish_change(&mut d.left);
    draw(&mut d, vec![]);
    assert_eq!(d.left.explorer.edit.as_ref().unwrap().text, "Z");
    draw(&mut d, vec![press(Key::Escape, Modifiers::NONE)]);
    d.left.explorer.tabs[0].locked = true;
    draw(&mut d, vec![press(Key::Enter, Modifiers::NONE)]);
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while d.left.explorer.tabs.len() == 1 {
        assert!(std::time::Instant::now() < limit);
        d.left.process();
        std::thread::yield_now();
    }
    let app = &d.left.explorer;
    assert_eq!(app.tabs[0].history.current(), Some(root.path()));
    assert_eq!(
        app.tabs[app.active].single_path(),
        Some(root.path().join("Z").join("先頭"))
    );
}

#[test]
fn arrows_keep_their_original_neighbor_then_f2_follows_it_across_resort() {
    let (root, mut d) = edit_first_folder("Z");
    draw(
        &mut d,
        vec![
            press(Key::Enter, Modifiers::NONE),
            press(Key::ArrowDown, Modifiers::NONE),
        ],
    );
    assert_eq!(
        d.left.explorer.tabs[0].single_path(),
        Some(root.path().join("B"))
    );
    // 変更が成功し、再列挙だけが残っている時点でも方向キーを失わない。
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while d.left.explorer.busy {
        assert!(std::time::Instant::now() < limit);
        if let Some(message) = d.left.workers.next() {
            d.left.explorer.update(message, &d.left.workers);
        } else {
            std::thread::yield_now();
        }
    }
    assert!(d.left.explorer.tabs[0].loading);
    draw(&mut d, vec![press(Key::ArrowDown, Modifiers::NONE)]);
    assert_eq!(
        d.left.explorer.tabs[0].single_path(),
        Some(root.path().join("C"))
    );
    draw(
        &mut d,
        vec![
            press(Key::ArrowUp, Modifiers::NONE),
            press(Key::F2, Modifiers::NONE),
        ],
    );
    finish_change(&mut d.left);
    draw(&mut d, vec![]);
    let tab = &d.left.explorer.tabs[0];
    assert_eq!(tab.single_path(), Some(root.path().join("B")));
    assert_eq!(tab.cursor, tab.order.visible.first().copied());
    assert_eq!(d.left.explorer.edit.as_ref().unwrap().text, "B");
    assert!(d.left.workers.ctx().memory(|m| m.focused().is_some()));
}

#[test]
fn queued_enter_cannot_open_a_conflict_or_outlive_focus_and_selection_changes() {
    for case in 0..5 {
        let (root, mut d) = edit_first_folder(if case == 0 { "B" } else { "Z" });
        draw(&mut d, vec![press(Key::Enter, Modifiers::NONE)]);
        let mut enter = press(Key::Enter, Modifiers::NONE);
        if case == 1
            && let Event::Key { repeat, .. } = &mut enter
        {
            *repeat = true;
        }
        draw(&mut d, vec![enter]);
        match case {
            2 => draw(&mut d, vec![Event::WindowFocused(false)]),
            3 => draw(&mut d, vec![press(Key::ArrowDown, Modifiers::NONE)]),
            4 => {
                let right = d.bounds.unwrap()[1].center();
                click(&mut d, right);
            }
            _ => {}
        }
        finish_change(&mut d.left);
        let tab = &d.left.explorer.tabs[0];
        assert_eq!(tab.history.current(), Some(root.path()), "{case}");
        if case == 0 {
            assert_eq!(d.left.explorer.edit.as_ref().unwrap().text, "B");
            assert_eq!(tab.single_path(), Some(root.path().join("A")));
        } else {
            assert!(d.left.explorer.edit.is_none());
            assert_eq!(
                tab.single_path(),
                Some(root.path().join(if case == 3 { "B" } else { "Z" }))
            );
        }
    }
}

#[test]
fn multi_selection_f2_edits_only_the_cursor_and_blank_name_leaves_it_unchanged() {
    let mut d = split_desktop();
    draw(&mut d, vec![press(Key::Home, Modifiers::NONE)]);
    draw(&mut d, vec![press(Key::ArrowDown, Modifiers::SHIFT)]);
    assert_eq!(d.left.explorer.tabs[0].selection.count(20), 2);
    draw(&mut d, vec![press(Key::F2, Modifiers::NONE)]);
    draw(&mut d, vec![]);
    assert_eq!(d.left.explorer.edit.as_ref().unwrap().text, "1.txt");
    d.left
        .explorer
        .update(Message::EditText("　 ".into()), &d.left.workers);
    draw(&mut d, vec![press(Key::Enter, Modifiers::NONE)]);
    let app = &d.left.explorer;
    assert!(app.edit.is_none() && !app.busy && app.note.is_empty());
    assert_eq!(app.tabs[0].single_index(), Some(1));
    assert_eq!(app.tabs[0].entries[1].name, "1.txt");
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
fn ime_commit_and_cancel_do_not_finish_rename_at_different_scales() {
    // 日本語IMEの確定キーと変換結果が同じフレームで届く場合を再現する。
    // 名前変更の対象は専用の一時フォルダーだけにする。
    for scale in [1., 1.25, 1.5, 2.] {
        for commit in [true, false] {
            let (root, mut d) = edit_first_folder("A");
            let ctx = d.left.workers.ctx();
            let mut frame = |events: Vec<Event>| {
                let mut input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1340., 760.),
                    )),
                    events,
                    ..Default::default()
                };
                input
                    .viewports
                    .get_mut(&input.viewport_id)
                    .unwrap()
                    .native_pixels_per_point = Some(scale);
                d.raw_input_hook(&ctx, &mut input);
                ctx.run_ui(input, |ui| d.draw_content(ui))
                    .textures_delta
                    .clear();
                assert_eq!(ctx.pixels_per_point(), scale);
                assert!(!d.left.explorer.busy);
                d.left.explorer.edit.as_ref().map(|e| e.text.clone())
            };
            frame(vec![]);
            frame(vec![Event::Ime(ImeEvent::Preedit {
                text: "かな".into(),
                active_range_chars: None,
            })]);
            let (key, value) = if commit {
                (Key::Enter, "仮名📁")
            } else {
                (Key::Escape, "")
            };
            let text = frame(vec![
                press(key, Modifiers::NONE),
                Event::Ime(ImeEvent::Commit(value.into())),
            ])
            .expect("変換操作だけで名前変更が終了しました");
            if commit {
                assert_eq!(text, value);
            } else {
                assert!(!text.contains("かな"));
            }
            assert!(frame(vec![press(Key::Escape, Modifiers::NONE)]).is_none());
            assert!(root.path().join("A").is_dir());
        }
    }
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
