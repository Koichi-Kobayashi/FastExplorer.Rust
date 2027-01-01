//! 編集開始時は一覧の値だけを保存する。実体の取得と親の保護はワーカーで行う。
use super::*;
use fast_explorer::{entries::Entry, shell};

pub(crate) struct Hint {
    // 失敗した改名の再入力では、最初に確認したファイルと親の ID を引き継ぐ。
    pub(crate) retry: Option<Box<Pending>>,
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
            retry: None,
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

fn external_step(visible: &Path, path: &Path, to: &Path) -> Option<Step> {
    let mut parents = ParentCache::default();
    let version = Version::read(path).ok()?;
    let step = parents.prepare(path, to, version)?;
    let current = parents.capture(visible)?;
    if !current.allows_external_change(&step.source, version)
        || step.destination.includes_link()
        || !step.destination.on_same_volume(version)
    {
        return None;
    }
    Some(step)
}

fn absent(path: &Path) -> bool {
    path.symlink_metadata()
        .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
}

// 一覧外の /move はハンドルで移動できる1件だけを扱う。
// フォルダーを再帰的にたどらず、コピー後の元削除や既存の木への結合は行わない。
#[derive(Clone)]
pub(crate) struct CommandMove(Step);

impl CommandMove {
    pub(crate) fn capture(visible: &Path, path: &Path, to: &Path) -> Option<Self> {
        let mut step = external_step(visible, path, to)?;
        let blocked = FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM;
        if step.version.attrs & blocked.0 != 0 || !absent(to) {
            return None;
        }
        if step.moves_directory() {
            if step.destination.contains(step.version) {
                return None;
            }
            step.kind = Kind::CommandFolderMove;
        }
        Some(Self(step))
    }

    pub(crate) fn paths(&self) -> (&Path, &Path) {
        self.0.paths(true)
    }

    pub(crate) fn execute(&self) -> io::Result<Step> {
        // やり直しと同じく、両方の親を保護して照合したハンドルでのみ移動する。
        self.0.execute(true, &mut Guards::default())
    }
}

#[derive(Clone)]
pub(crate) struct Pending {
    step: Step,
    allow_links: bool,
}

impl Pending {
    // 一覧外には編集開始時の行がない。両方のパスを提示する前に、リンクを
    // 含まない実体と親を記録する。承認後は通常の改名と同じ execute で再照合する。
    pub(crate) fn capture_command(visible: &Path, path: &Path, name: &str) -> Option<Self> {
        shell::validate_name(name).ok()?;
        let mut step = external_step(visible, path, &path.with_file_name(name))?;
        if step.from == step.to {
            return None;
        }
        // 大小文字を区別しないフォルダーでは、変更先を開くと変更元が見える。
        // 同じ実体である場合だけ許可し、確認画面と Undo には実際の綴りを残す。
        if crate::tags::key(&step.from) == crate::tags::key(&step.to) {
            if !absent(&step.to) && Version::read(&step.to).ok()? != step.version {
                return None;
            }
            let actual = std::fs::canonicalize(&step.from).ok()?;
            let from = step.from.with_file_name(actual.file_name()?);
            if from == step.to || crate::tags::key(&from) != crate::tags::key(&step.from) {
                return None;
            }
            step.from = from;
        } else if !absent(&step.to) {
            return None;
        }
        Some(Self {
            step,
            allow_links: false,
        })
    }

    pub(crate) fn paths(&self) -> (&Path, &Path) {
        self.step.paths(true)
    }

    pub(crate) fn capture(path: &Path, name: &str, hint: Hint) -> io::Result<Self> {
        shell::validate_name(name)?;
        if let Some(mut pending) = hint.retry {
            // 再試行時に同名の別ファイルを再取得しない。変更できるのは名前だけで、
            // 実体と親の再照合は初回と同じく execute 内でハンドルを保持して行う。
            if pending.step.from != path {
                return Err(replaced());
            }
            pending.step.to.set_file_name(name);
            return Ok(*pending);
        }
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
        Ok(Self {
            step,
            allow_links: true,
        })
    }

    pub(crate) fn directory(&self) -> bool {
        self.step.moves_directory()
    }

    // 同名衝突や使用中なら入力内容を維持する。対象の入れ替わり後は再編集させない。
    pub(crate) fn still_current(&self) -> bool {
        let mut guards = Guards::default();
        guards.check(&self.step).is_ok() && entry(&self.step.from).ok() == Some(self.step.version)
    }

    pub(crate) fn execute(&self) -> io::Result<Group> {
        let step = &self.step;
        let mut guards = Guards::default();
        guards.check(step)?;
        let file = shell::rename::open(&step.from)?;
        // 確認待ちにハードリンクが増えても、通常は ID や更新日時が変わらない。
        // 一覧外から指定した場合は、同じハンドルでリンク数も改めて検査する。
        if Version::inspect_entry(&file, self.allow_links)? != step.version {
            return Err(replaced());
        }
        // 確認中に別の操作が綴りだけ変えた場合、実体と日時の照合だけでは分からない。
        if !self.allow_links
            && crate::tags::key(&step.from) == crate::tags::key(&step.to)
            && std::fs::canonicalize(&step.from)?.file_name() != step.from.file_name()
        {
            return Err(replaced());
        }
        rename_handle(&file, &step.to)?;
        // 親を保護したまま移動先を照合する。元々履歴対象外のリンク類は記録しない。
        let next = step.after_rename(&file);
        Ok(if next.confirmed() {
            Arc::new(vec![next])
        } else {
            Group::default()
        })
    }
}
