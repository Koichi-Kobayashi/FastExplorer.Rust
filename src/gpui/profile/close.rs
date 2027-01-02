//! 最後の窓を破棄する前に保存する。失敗した場合は編集状態と退避手段を残す。
use super::*;
use gpui::{Context, Window};

pub(in crate::gui) enum SaveFailure {
    Pending(String),
    Recovered(PathBuf),
}

impl Explorer {
    pub(in crate::gui) fn register_profile(&mut self, cx: &mut Context<Self>) {
        self.workspace
            .update(cx, |shared, _| shared.windows.push(self.window));
        if self.profile.path.is_none()
            || self.profile.warning.is_some()
            || self.profile.testing_tags()
        {
            return;
        }
        // 初回取り込み時だけは、まだディスクにない WPF の値も比較の基準に含める。
        let mut initial = json!({});
        if self
            .profile
            .original
            .as_object()
            .is_some_and(|doc| doc.is_empty())
        {
            initial = self.profile.data.clone();
            if self.library.borrow().save(&mut initial).is_err() {
                return;
            }
        }
        // 取得できなかった場合は上書きせず、従来の厳格な比較に戻る。
        self.profile.starting_ui = self.save_ui(initial, cx).ok().map(|mut data| {
            // 既存のタブ配列・列幅などを二重に保持しない。補完・正規化された値だけ残す。
            if let Some(fields) = data.as_object_mut() {
                fields.retain(|key, value| self.profile.original.get(key) != Some(value));
            }
            data
        });
    }

    fn try_close(&mut self, cx: &mut Context<Self>) -> io::Result<()> {
        let owns_profile = self.profile.path.is_some() || self.profile.warning.is_some();
        let snapshot = if owns_profile {
            let mut profile = self.profile.clone();
            profile.data = self.save_ui(profile.data, cx)?;
            Some(profile)
        } else {
            None
        };
        self.workspace.update(cx, |shared, cx| {
            if let Some(snapshot) = snapshot {
                shared.capture(snapshot)?;
            }
            // 子窓が残る間は親のタブを保持し、共有ライブラリは最後に読み取る。
            let open = cx.windows();
            let last = shared
                .windows
                .iter()
                .all(|w| *w == self.window || !open.contains(w));
            if last && let Err(error) = shared.flush() {
                // 親がまだ開いている場合、再試行では現在の編集状態から作り直す。
                if owns_profile {
                    shared.session = None;
                }
                return Err(error);
            }
            shared.windows.retain(|w| *w != self.window);
            Ok(())
        })
    }

    pub(in crate::gui) fn prepare_close(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.any_pane_blocked(cx) {
            return false;
        }
        match self.try_close(cx) {
            Ok(()) => true,
            Err(error) => {
                self.save_failure = Some(SaveFailure::Pending(error.to_string()));
                self.focus_list(window, cx);
                false
            }
        }
    }

    pub(in crate::gui) fn retry_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save_failure = None;
        if self.prepare_close(window, cx) {
            window.remove_window();
        }
    }

    pub(in crate::gui) fn recover_settings(&mut self, cx: &mut Context<Self>) {
        self.save_failure = Some(match self.save_copy(cx) {
            Ok(path) => SaveFailure::Recovered(path),
            Err(error) => SaveFailure::Pending(error.to_string()),
        });
        cx.notify();
    }

    fn save_copy(&self, cx: &App) -> io::Result<PathBuf> {
        let shared = self.workspace.read(cx);
        let profile = shared.session.as_ref().unwrap_or(&self.profile);
        let dir = profile
            .session_path()
            .and_then(Path::parent)
            .ok_or_else(json_file::invalid)?;
        let mut data = profile.data.clone();
        if shared.session.is_none() {
            data = self.save_ui(data, cx)?;
        }
        shared
            .library
            .try_borrow()
            .map_err(io::Error::other)?
            .save(&mut data)?;
        // 検証用 SQLite には一切書かない。JSON は既存ファイルを置換しない一意名で退避。
        let mut file = tempfile::Builder::new()
            .prefix("gpui-recovery-")
            .suffix(".json")
            .tempfile_in(dir)?;
        serde_json::to_writer_pretty(&mut file, &data)?;
        file.as_file().sync_all()?;
        Ok(file.keep()?.1)
    }
}
