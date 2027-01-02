//! 通常版の結合処理を再利用する。GPUI では確認した子だけをコピー・移動する。
#[path = "../../../transfer/merge/safety.rs"]
mod safety;

impl Layout {
    pub(super) fn child_target(&self, source: &Path) -> Option<PathBuf> {
        Some(self.targets.get(source)?.join(source.file_name()?))
    }

    // 比較画面の準備中にも、両方の親が列挙時と同じ実体であることを保証する。
    pub(super) fn hold_parents(
        &self,
        source: &Path,
        target: &Path,
    ) -> Result<Vec<fs::File>, String> {
        self.guard_batch(
            target.parent().ok_or("結合先を確認できませんでした")?,
            &[source.to_owned()],
        )
    }
}

include!("../../../transfer/merge.rs");
