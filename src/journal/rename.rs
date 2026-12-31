//! 編集開始時は一覧の値だけを保存する。実体の取得と親の保護はワーカーで行う。
use super::*;
use fast_explorer::{entries::Entry, shell};

pub(crate) struct Hint {
    // タグ結果では列挙時に取得した親の経路と項目の ID も照合できる。
    source: Option<TransferSource>,
    directory: bool,
    hidden: bool,
    created: u64,
    modified: u64,
    size: u64,
}

impl From<&Entry> for Hint {
    fn from(entry: &Entry) -> Self {
        Self {
            source: None,
            directory: entry.directory,
            hidden: entry.hidden,
            created: entry.created,
            modified: entry.modified,
            size: entry.size,
        }
    }
}

impl Hint {
    pub(crate) fn tagged(entry: &Entry, source: &TransferSource) -> Self {
        Self {
            source: Some(source.clone()),
            ..entry.into()
        }
    }

    fn matches(&self, version: Version) -> bool {
        self.directory == (version.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0)
            && self.hidden == (version.attrs & FILE_ATTRIBUTE_HIDDEN.0 != 0)
            && (self.created == 0 || self.created == version.created)
            // フォルダーの更新日時は子の作成・削除だけでも変わる。
            && (self.directory || (self.size == version.size
                && (self.modified == 0 || self.modified == version.modified)))
    }
}

fn entry(path: &Path) -> io::Result<Version> {
    Version::inspect_entry(
        &handle(&fast_explorer::entries::extended(path), false)?,
        true,
    )
}

#[cfg(test)]
mod tests;

fn replaced() -> io::Error {
    io::Error::other("名前変更の対象が変更されたため中止しました。一覧を確認してください。")
}

pub(crate) struct Pending(Step);

impl Pending {
    pub(crate) fn capture(path: &Path, name: &str, hint: Hint) -> io::Result<Self> {
        shell::validate_name(name)?;
        let version = entry(path)?;
        if !hint.matches(version) {
            return Err(replaced());
        }
        let step = ParentCache::default()
            .prepare(path, &path.with_file_name(name), version)
            .ok_or_else(|| io::Error::other("親フォルダーの実体を確認できません"))?;
        if hint
            .source
            .is_some_and(|source| !source.matches_step(&step))
        {
            return Err(replaced());
        }
        Ok(Self(step))
    }

    pub(crate) fn directory(&self) -> bool {
        self.0.moves_directory()
    }

    // 同名衝突や使用中なら入力内容を維持する。対象の入れ替わり後は再編集させない。
    pub(crate) fn still_current(&self) -> bool {
        let mut guards = Guards::default();
        guards.check(&self.0).is_ok() && entry(&self.0.from).ok() == Some(self.0.version)
    }

    pub(crate) fn execute(&self) -> io::Result<Group> {
        let step = &self.0;
        let mut guards = Guards::default();
        guards.check(step)?;
        let file = shell::rename::open(&step.from)?;
        if Version::inspect_entry(&file, true)? != step.version {
            return Err(replaced());
        }
        rename_handle(&file, &step.to)?;
        // 親を保護したまま移動先を照合する。元々履歴対象外のリンク類は記録しない。
        Ok(if step.confirmed() {
            Arc::new(vec![step.clone()])
        } else {
            Group::default()
        })
    }
}
