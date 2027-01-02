//! 読み込み中の Ctrl+V は、押した時点のタブ・フォルダー・読み込み要求にだけ有効。
use super::{Generation, PathBuf, Tab};
use std::num::NonZeroU32;

pub(crate) struct PendingPaste {
    tab: u64,
    generation: Generation,
    destination: PathBuf,
    sequence: NonZeroU32,
}

impl PendingPaste {
    pub(crate) fn capture(tab: &Tab, sequence: u32) -> Option<Self> {
        let sequence = NonZeroU32::new(sequence)?;
        if !tab.loading || !tab.pending.as_ref()?.accepts_paste {
            return None;
        }
        // current() はホーム、ごみ箱、タグ、サーバー直下などの仮想的な場所を除外する。
        let destination = tab.history.current().filter(|path| path.is_absolute())?;
        Some(Self {
            tab: tab.id,
            generation: tab.generation,
            destination: destination.to_owned(),
            sequence,
        })
    }

    pub(crate) fn tab_id(&self) -> u64 {
        self.tab
    }

    // 空フォルダーでも列挙に成功すれば一覧は Some。失敗後の再試行は別の世代になる。
    pub(crate) fn ready(&self, tab: &Tab) -> Option<u32> {
        (tab.id == self.tab
            && tab.generation == self.generation
            && !tab.loading
            && tab.error.is_none()
            && tab.listing.is_some()
            && tab.history.current() == Some(self.destination.as_path()))
        .then_some(self.sequence.get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::model::{Action, By, Column, Scope};
    use std::io;

    #[test]
    fn only_the_requested_folder_can_receive_the_paste() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let mut tab = Tab::new(1, PathBuf::new());
        let job = tab.request(Action::Visit(root.path().into())).unwrap();
        assert!(PendingPaste::capture(&tab, 0).is_none());
        let paste = PendingPaste::capture(&tab, 19).unwrap();
        assert_eq!(paste.tab_id(), 1);
        assert_eq!(paste.ready(&tab), None);

        let mut other = Tab::new(2, root.path().into());
        let other_job = other.request(Action::Refresh).unwrap();
        assert!(other.apply(other_job.run()));
        assert_eq!(paste.ready(&other), None);
        assert!(tab.apply(job.run()));
        assert_eq!(tab.len(), 0);
        assert_eq!(paste.ready(&tab), Some(19));
        assert!(PendingPaste::capture(&tab, 20).is_none());
        tab.history.visit(root.path().join("別の場所"));
        assert_eq!(paste.ready(&tab), None);
        Ok(())
    }

    #[test]
    fn failed_superseded_and_suspended_loads_discard_paste() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let mut tab = Tab::new(1, root.path().into());
        let failed = tab.request(Action::Refresh).unwrap();
        let first = PendingPaste::capture(&tab, 21).unwrap();
        assert!(tab.apply(failed.failure()));
        assert_eq!(first.ready(&tab), None);

        let previous = tab.request(Action::Refresh).unwrap();
        let second = PendingPaste::capture(&tab, 22).unwrap();
        let current = tab.request(Action::Refresh).unwrap();
        let third = PendingPaste::capture(&tab, 23).unwrap();
        assert!(!tab.apply(previous.failure()));
        assert!(tab.apply(current.run()));
        assert_eq!(first.ready(&tab), None);
        assert_eq!(second.ready(&tab), None);
        assert_eq!(third.ready(&tab), Some(23));
        tab.suspend();
        assert_eq!(third.ready(&tab), None);
        Ok(())
    }

    #[test]
    fn view_changes_reveal_and_non_folder_paths_never_arm_paste() {
        let mut tab = Tab::new(1, r"C:\資料".into());
        for action in [
            Action::Sort(Column::Name),
            Action::UpdateOrder,
            Action::Filter("*.txt".into()),
            Action::Scope(Scope::Folders),
            Action::ClearFilter,
            Action::ToggleHidden,
            Action::Group(By::Name),
            Action::Fold("A".into()),
            Action::Reveal(r"C:\資料\指定.txt".into()),
            Action::Visit("relative".into()),
        ] {
            assert!(tab.request(action).is_some());
            assert!(PendingPaste::capture(&tab, 24).is_none());
        }
        for path in ["", "tag:品質", r"\\example"] {
            assert!(tab.request(Action::Visit(path.into())).is_none());
            assert!(PendingPaste::capture(&tab, 24).is_none());
        }
    }
}
