//! 入力欄での文字編集と一覧のショートカットを分ける。OS全体の入力は監視しない。
use eframe::egui::{self, Event, Key as K, PointerButton};

#[derive(Clone, Copy)]
pub enum Movement {
    First,
    Last,
    By(isize),
}

#[derive(Clone, Copy)]
pub enum Key {
    Horizontal(i8),
    NewTab,
    EditTags,
    NewFolder,
    NewTextFile,
    ReopenTab,
    CloseTab,
    NextTab,
    PreviousTab,
    Address,
    Filter,
    Preview,
    Refresh,
    Rename,
    Enter,
    Properties,
    SelectAll,
    ClearSelection,
    Copy,
    Cut,
    Paste,
    Extract(bool),
    Undo,
    Redo,
    Back,
    MouseBack,
    Forward,
    Up,
    Recycle,
    PermanentDelete,
    Move(Movement, bool),
    FocusRow(Movement),
    ToggleRow,
    Group(GroupKey),
    Zoom(i8),
}

#[derive(Clone, Copy)]
pub enum GroupKey {
    Step(isize),
    Expand(bool),
    Select,
}

// ファイルの貼り付けではテキストがなくてもCtrl+Vを受け取る必要がある。
// 入力欄に限り、通常の文字列用のイベントに変換してTextEditに渡す。
pub fn text_shortcuts(input: &mut egui::RawInput) {
    for event in &mut input.events {
        if let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = event
            && modifiers.ctrl
            && !modifiers.alt
        {
            match key {
                K::C => *event = Event::Copy,
                K::X => *event = Event::Cut,
                K::V => {
                    if let Ok(text) = arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                        *event = Event::Paste(text);
                    }
                }
                _ => {}
            }
        }
    }
}

pub fn command(event: &Event, page: isize, stride: isize) -> Option<Key> {
    if let Event::PointerButton {
        button,
        pressed: true,
        ..
    } = event
    {
        return match button {
            PointerButton::Extra1 => Some(Key::MouseBack),
            PointerButton::Extra2 => Some(Key::Forward),
            _ => None,
        };
    }
    let Event::Key {
        key,
        modifiers: m,
        pressed: true,
        repeat,
        ..
    } = *event
    else {
        return None;
    };
    let command = match (m.ctrl, m.alt, m.shift, key) {
        (true, false, _, K::Plus | K::Equals) => Key::Zoom(1),
        (true, false, false, K::Minus) => Key::Zoom(-1),
        (true, false, false, K::Num0) => Key::Zoom(0),
        (true, false, false, K::T) => Key::NewTab,
        (true, false, false, K::K) => Key::EditTags,
        (true, false, true, K::T) => Key::ReopenTab,
        (true, false, false, K::N) => Key::NewFolder,
        (true, false, true, K::N) => Key::NewTextFile,
        (true, false, false, K::W) => Key::CloseTab,
        (true, false, false, K::Tab) => Key::NextTab,
        (true, false, true, K::Tab) => Key::PreviousTab,
        (true, false, false, K::L) | (false, true, false, K::D) => Key::Address,
        (true, false, false, K::F) => Key::Filter,
        (false, true, false, K::P) => Key::Preview,
        (true, false, false, K::A) => Key::SelectAll,
        (true, false, false, K::C) => Key::Copy,
        (true, false, false, K::X) => Key::Cut,
        (true, false, false, K::V) => Key::Paste,
        (true, false, smart, K::E) => Key::Extract(smart),
        (true, false, false, K::Z) => Key::Undo,
        (true, false, false, K::Y) => Key::Redo,
        (true, false, false, K::R) | (false, false, false, K::F5) => Key::Refresh,
        (false, true, false, K::ArrowLeft) => Key::Back,
        (false, true, false, K::ArrowRight) => Key::Forward,
        (false, true, false, K::ArrowUp) => Key::Up,
        (false, false, false, K::ArrowLeft) if stride == 0 => Key::Horizontal(-1),
        (false, false, false, K::ArrowRight) if stride == 0 => Key::Horizontal(1),
        (_, _, _, K::Delete) if m.is_none() => Key::Recycle,
        (_, _, _, K::Delete) if m == egui::Modifiers::SHIFT => Key::PermanentDelete,
        (false, false, false, K::F2) => Key::Rename,
        (false, false, false, K::Enter) => Key::Enter,
        (false, true, false, K::Enter) => Key::Properties,
        (false, false, false, K::Escape) => Key::ClearSelection,
        (true, false, true, key)
            if stride == 0
                && matches!(
                    key,
                    K::ArrowUp | K::ArrowDown | K::ArrowLeft | K::ArrowRight | K::Enter
                ) =>
        {
            Key::Group(match key {
                K::ArrowUp => GroupKey::Step(-1),
                K::ArrowDown => GroupKey::Step(1),
                K::ArrowLeft => GroupKey::Expand(false),
                K::ArrowRight => GroupKey::Expand(true),
                _ => GroupKey::Select,
            })
        }
        (true, false, false, K::Space) if stride == 0 => Key::ToggleRow,
        (true, false, false, key) if stride == 0 => Key::FocusRow(match key {
            K::Home => Movement::First,
            K::End => Movement::Last,
            K::ArrowUp => Movement::By(-1),
            K::ArrowDown => Movement::By(1),
            K::PageUp => Movement::By(-page),
            K::PageDown => Movement::By(page),
            _ => return None,
        }),
        (_, false, shift, K::Home) => Key::Move(Movement::First, shift),
        (_, false, shift, K::End) => Key::Move(Movement::Last, shift),
        (false, false, shift, key) => Key::Move(
            match key {
                K::ArrowDown => Movement::By(stride.max(1)),
                K::ArrowUp => Movement::By(-stride.max(1)),
                K::ArrowRight if stride > 0 => Movement::By(1),
                K::ArrowLeft if stride > 0 => Movement::By(-1),
                K::PageDown => Movement::By(page),
                K::PageUp => Movement::By(-page),
                _ => return None,
            },
            shift,
        ),
        _ => return None,
    };
    (!repeat
        || matches!(
            command,
            Key::Move(..) | Key::FocusRow(_) | Key::Horizontal(_) | Key::Group(GroupKey::Step(_))
        ))
    .then_some(command)
}
