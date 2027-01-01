//! 選択済みの名前の再クリック。ダブルクリックで開く時間を確保してから F2 と同じ処理に渡す。
use super::{Duration, Explorer, Instant, Key, Message, Workers, double_click_delay};
use eframe::egui::{Event, PointerButton, RawInput};

#[derive(Default)]
pub(crate) struct Delay {
    armed: bool,
    pending: Option<Pending>,
}

struct Pending {
    tab: u64,
    revision: u64,
    index: usize,
    due: Instant,
}

impl Delay {
    pub fn cancel(&mut self) {
        self.pending = None;
    }

    pub fn waiting(&self) -> bool {
        self.pending.is_some()
    }

    // 編集欄の外を押してキャンセルした操作は、離した時に新しい編集を始めない。
    // キーがショートカットとして消費される前に、次の操作があれば予約を取り消す。
    pub fn input(&mut self, input: &RawInput, frame_pressed: bool, editing: bool) {
        if frame_pressed || editing || !input.focused {
            *self = Self::default();
            return;
        }
        for event in &input.events {
            match event {
                Event::PointerButton {
                    pressed: true,
                    button,
                    modifiers,
                    ..
                } => {
                    self.cancel();
                    self.armed = *button == PointerButton::Primary && modifiers.is_none();
                }
                Event::WindowFocused(false)
                | Event::Key { pressed: true, .. }
                | Event::MouseWheel { .. }
                | Event::Text(_)
                | Event::Ime(_)
                | Event::PointerGone => *self = Self::default(),
                _ => {}
            }
        }
    }

    pub(super) fn schedule(
        &mut self,
        tab: u64,
        revision: u64,
        index: usize,
        when: Instant,
        context: &Workers,
    ) {
        if !std::mem::take(&mut self.armed) {
            return;
        }
        let delay =
            (double_click_delay() + Duration::from_millis(50)).max(Duration::from_millis(500));
        self.pending = Some(Pending {
            tab,
            revision,
            index,
            due: when + delay,
        });
        context.ctx().request_repaint_after(delay);
    }
}

impl Explorer {
    pub(crate) fn poll_rename(&mut self, now: Instant, context: &Workers) {
        let Some(request) = self.rename_delay.pending.as_ref() else {
            return;
        };
        let tab = &self.tabs[self.active];
        // 非同期更新で同じ行番号が別ファイルになった場合も、編集を始めない。
        if self.edit.is_some()
            || self.busy
            || self.modal_open()
            || tab.loading
            || tab.filtering()
            || tab.id != request.tab
            || tab.order_revision != request.revision
            || tab.single_index() != Some(request.index)
        {
            self.rename_delay.cancel();
        } else if now < request.due {
            context.ctx().request_repaint_after(request.due - now);
        } else {
            self.rename_delay.cancel();
            self.update(Message::Keyboard(Key::Rename), context);
        }
    }
}

#[test]
fn reclick_uses_the_windows_double_click_time_with_a_half_second_minimum() {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;

    let ctx = Workers::new(eframe::egui::Context::default());
    let mut delay = Delay {
        armed: true,
        ..Default::default()
    };
    let now = Instant::now();
    let interval = u64::from(unsafe { GetDoubleClickTime() });
    delay.schedule(1, 2, 3, now, &ctx);
    let due = delay.pending.as_ref().unwrap().due;
    assert_eq!(due - now, Duration::from_millis((interval + 50).max(500)));
    // 1 回の押下から予約できるのも 1 回。離す処理の重複で待ち時間を延ばさない。
    delay.schedule(1, 2, 3, due, &ctx);
    assert_eq!(delay.pending.as_ref().unwrap().due, due);
}
