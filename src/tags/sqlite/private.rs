//! WPF の UpdatePathAsync は所有者に関係なく同じ tag_id のままパスを移す。
//! 所有者名を取得せず、ファイル操作の履歴で裏付けられる移動だけを許可する。
use super::{Edit, Tags, key, ordinal, retry::Retried};
use crate::journal::{Guards, Step};
use std::{
    cell::OnceCell,
    collections::HashMap,
    fs::File,
    path::{Component, Path, PathBuf},
};

#[cfg(test)]
mod tests;

struct Candidate<'a> {
    step: Option<&'a Step>,
    // 同じ親の子孫や複数の割当に対する確認は一度だけ。コミットまで保持する。
    locked: OnceCell<Option<(Guards, File)>>,
}

pub(super) struct Moves<'a> {
    steps: &'a [Step],
    forward: bool,
    rechecked: Option<&'a Tags>,
    index: Option<HashMap<PathBuf, Candidate<'a>>>,
}

impl<'a> Moves<'a> {
    pub(super) fn new(edit: &'a Edit, before: &'a Tags, retry: Option<&Retried>) -> Option<Self> {
        let (steps, forward) = match edit {
            Edit::Moved(steps, forward) => (steps, *forward),
            Edit::Transferred(steps, _) => (steps, true),
            _ => return None,
        };
        let rechecked = match retry {
            None => None,
            Some(guard) if guard.database_unchanged => Some(before),
            Some(_) => return None,
        };
        (!steps.is_empty()).then_some(Self {
            steps,
            forward,
            rechecked,
            index: None,
        })
    }

    pub(super) fn permits(&mut self, raw: &str, old: &Path, destination: &Path) -> bool {
        // 再試行では、共有割当の検査で子孫も含め実体を照合した同じ表記だけを
        // 許可する。同じ親の別の子や、個人用しか付いていない項目へ広げない。
        if self
            .rechecked
            .is_some_and(|before| before.paths.get(old).and_then(|(p, _)| p.to_str()) != Some(raw))
        {
            return false;
        }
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
        let Some((root, entry)) = old.ancestors().find_map(|p| index.get_key_value(p)) else {
            return false;
        };
        let Some(step) = entry.step else { return false };
        let (from, to) = step.paths(forward);
        if old != root && !step.moves_directory() {
            return false;
        }
        // DB 内のパスを開かない。親の移動に対応する子だけを許し、引用符などの
        // 補正を要する旧表記、親への参照、別名を指す Shell 通知は推測で移さない。
        let mut source = from.to_path_buf();
        let mut target = to.to_path_buf();
        for component in Path::new(raw).components().skip(root.components().count()) {
            let Component::Normal(name) = component else {
                return false;
            };
            if name.as_encoded_bytes().contains(&b':') {
                return false;
            }
            source.push(name);
            target.push(name);
        }
        if target != destination || !source.to_str().is_some_and(|s| ordinal(s, raw).is_eq()) {
            return false;
        }
        entry
            .locked
            .get_or_init(|| {
                let mut parents = Guards::default();
                parents.check(step).ok()?;
                Some((parents, step.guard_tag_move(forward).ok()?))
            })
            .is_some()
    }
}
