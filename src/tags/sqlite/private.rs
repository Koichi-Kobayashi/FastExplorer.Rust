//! WPF の UpdatePathAsync は所有者に関係なく同じ tag_id のままパスを移す。
//! 所有者名を取得せず、ファイル操作の履歴で裏付けられる移動だけを許可する。
use super::{Connection, Edit, Relocations, db, key, ordinal, retry::Retried, stored_path};
use crate::journal::{Guards, Step, Version};
use std::{
    cell::OnceCell,
    collections::{HashMap, hash_map::Entry},
    fs::File,
    io,
    path::{Component, Path, PathBuf},
};

#[cfg(test)]
mod tests;

struct Candidate<'a> {
    step: Option<&'a Step>,
    // 同じ親の子孫や複数の割当に対する確認は一度だけ。コミットまで保持する。
    locked: OnceCell<Option<(Guards, File)>>,
}

// 競合中だけ保持し、画面用の Tags には入れない。親の移動履歴に加え、
// 子孫では移動先の各階層のファイル ID 等も待機前後で比較する。
pub(super) type Pending = HashMap<String, Vec<Version>>;

pub(super) fn snapshot(
    c: &Connection,
    edit: &Edit,
    moves: &Relocations<'_>,
) -> io::Result<Pending> {
    let mut pending = Pending::new();
    let Some(mut check) = Moves::new(edit, None) else {
        return Ok(pending);
    };
    let mut stmt = c.prepare(
        "SELECT a.path FROM tag_assignments a JOIN tags t USING(tag_id) WHERE t.owner IS NOT NULL",
    ).map_err(db)?;
    let mut rows = stmt.query([]).map_err(db)?;
    while let Some(row) = rows.next().map_err(db)? {
        let raw: String = row.get(0).map_err(db)?;
        let path = Path::new(&raw);
        if !path.is_absolute() || stored_path(&raw) != raw || pending.contains_key(&raw) {
            continue;
        }
        let old = key(path);
        if let Some(to) = moves.destination(&old, path)
            && let Some(root) = check.guarded_root(&raw, &old, &to)
            && let Some(versions) = check.descendants(root, &to)
        {
            pending.insert(raw, versions);
        }
    }
    // check のハンドルはここで解放し、最大30秒の待機中は他の操作を妨げない。
    Ok(pending)
}

pub(super) struct Moves<'a> {
    steps: &'a [Step],
    forward: bool,
    pending: Option<&'a Pending>,
    index: Option<HashMap<PathBuf, Candidate<'a>>>,
    children: HashMap<PathBuf, (Version, File)>,
}

impl<'a> Moves<'a> {
    pub(super) fn new(edit: &'a Edit, retry: Option<&'a Retried>) -> Option<Self> {
        let (steps, forward) = match edit {
            Edit::Moved(steps, forward) => (steps, *forward),
            Edit::Transferred(steps, _) => (steps, true),
            _ => return None,
        };
        let pending = match retry {
            None => None,
            Some(guard) => Some(guard.private.as_ref()?),
        };
        (!steps.is_empty()).then(|| Self {
            steps,
            forward,
            pending,
            index: None,
            children: HashMap::new(),
        })
    }

    pub(super) fn permits(&mut self, raw: &str, old: &Path, destination: &Path) -> bool {
        let Some(pending) = self.pending else {
            return self.guarded_root(raw, old, destination).is_some();
        };
        let Some(before) = pending.get(raw) else {
            return false;
        };
        self.guarded_root(raw, old, destination)
            .and_then(|root| self.descendants(root, destination))
            .as_ref()
            == Some(before)
    }

    fn descendants(&mut self, root: &Path, destination: &Path) -> Option<Vec<Version>> {
        // DB の生パスは開かず、確認済みの移動先から一段ずつ辿る。
        // 途中のリンク・予約名・別ストリームや、親を含む差し替えは認めない。
        let mut path = root.to_owned();
        let mut versions = Vec::new();
        for part in destination.strip_prefix(root).ok()?.components() {
            let Component::Normal(name) = part else {
                return None;
            };
            fast_explorer::shell::validate_name(name.to_str()?).ok()?;
            path.push(name);
            let version = match self.children.entry(path.clone()) {
                Entry::Occupied(item) => item.get().0,
                Entry::Vacant(slot) => slot.insert(super::retry::protect_child(&path).ok()?).0,
            };
            versions.push(version);
        }
        Some(versions)
    }

    fn guarded_root(&mut self, raw: &str, old: &Path, destination: &Path) -> Option<&'a Path> {
        // 該当する個人用の割当がなければ、履歴の索引もファイル照合も不要。
        let forward = self.forward;
        let index = self.index.get_or_insert_with(|| {
            let mut index = HashMap::<_, Candidate<'_>>::new();
            for step in self.steps.iter().filter(|s| s.moves_tags()) {
                index
                    .entry(key(step.paths(forward).0))
                    .and_modify(|entry| entry.step = None)
                    .or_insert(Candidate {
                        step: Some(step),
                        locked: OnceCell::new(),
                    });
            }
            index
        });
        let (root, entry) = old.ancestors().find_map(|p| index.get_key_value(p))?;
        let step = entry.step?;
        let (from, to) = step.paths(forward);
        if old != root && !step.moves_directory() {
            return None;
        }
        // DB 内のパスを開かない。親の移動に対応する子だけを許し、引用符などの
        // 補正を要する旧表記、親への参照、別名を指す Shell 通知は推測で移さない。
        let mut source = from.to_path_buf();
        let mut target = to.to_path_buf();
        for component in Path::new(raw).components().skip(root.components().count()) {
            let Component::Normal(name) = component else {
                return None;
            };
            if name.as_encoded_bytes().contains(&b':') {
                return None;
            }
            source.push(name);
            target.push(name);
        }
        if target != destination || !source.to_str().is_some_and(|s| ordinal(s, raw).is_eq()) {
            return None;
        }
        entry
            .locked
            .get_or_init(|| {
                let mut parents = Guards::default();
                parents.check(step).ok()?;
                Some((parents, step.guard_tag_move(forward).ok()?))
            })
            .as_ref()?;
        Some(to)
    }
}
