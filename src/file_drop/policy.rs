//! 通常版と GPUI 版で同じ修飾キー・ドライブ判定を使う。
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Copy,
    Move,
}

// 表示用の Effect と、複数のドライブが混在していても守る転送条件を分ける。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragPolicy {
    Copy,
    ByDrive,
    SameDriveOnly,
}

impl DragPolicy {
    pub fn from_keys(ctrl: bool, shift: bool, alt: bool, tab: bool) -> Option<Self> {
        // WPF 同様、タブではリンク操作や別ドライブへの移動指定を受け付けない。
        // 一覧での Ctrl+Shift は Ctrl を優先。Shift でも別ドライブの元は残す。
        // 一覧でもリンク指定を同じドライブへの移動に読み替えない。
        if (alt && !ctrl) || (tab && (alt || (ctrl && shift))) {
            None
        } else if ctrl {
            Some(Self::Copy)
        } else if tab && shift {
            Some(Self::SameDriveOnly)
        } else {
            Some(Self::ByDrive)
        }
    }

    pub fn effect(self, source: &Path, destination: &Path) -> Option<Effect> {
        if !source.is_absolute() || !destination.is_absolute() {
            None
        } else {
            self.for_root(crate::transfer::same_root(source, destination))
        }
    }

    pub fn for_root(self, same_root: bool) -> Option<Effect> {
        if self == Self::Copy {
            Some(Effect::Copy)
        } else if same_root {
            Some(Effect::Move)
        } else {
            (self == Self::ByDrive).then_some(Effect::Copy)
        }
    }
}
