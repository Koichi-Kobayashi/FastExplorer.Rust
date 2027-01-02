//! タグの定義と割り当てを区別し、同じライブラリを編集する別窓の操作も検出する。
use super::*;
use std::{collections::BTreeSet, sync::Weak};

const STALE: &str = "タグが変更または削除されました。最新の一覧を確認してください";
const SYSTEM: &str = "システムタグは編集・削除できません";
const USED: &str = "使用中のタグは削除できません";
const ASSIGN_ONLY: &str = "この検証ではタグの割り当てだけを変更できます";

#[derive(Clone, Debug, Default)]
pub(super) struct TagRules {
    pub(super) system: BTreeSet<String>,
    // 個人用のパスやファイル名は持ち込まない。非表示の割り当ての有無だけを保存する。
    pub(super) hidden_usage: BTreeSet<String>,
    pub(super) order: BTreeMap<String, i64>,
    sorted: Vec<String>,
}

impl TagRules {
    pub(super) fn validate(d: &Value) -> io::Result<()> {
        let known = |key: &str| d["Tags"].get(key).is_some();
        for name in ["SystemTags", "ProtectedTags"] {
            if let Some(keys) = d.get(name)
                && !keys
                    .as_array()
                    .is_some_and(|keys| keys.iter().all(|k| k.as_str().is_some_and(known)))
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{name} の形式を確認してください"),
                ));
            }
        }
        if let Some(order) = d.get("TagSortOrder")
            && !order
                .as_object()
                .is_some_and(|o| o.iter().all(|(k, v)| known(k) && v.as_i64().is_some()))
        {
            return Err(json_file::invalid());
        }
        Ok(())
    }

    pub(super) fn load(d: &Value) -> Self {
        let mut rules = Self {
            system: serde_json::from_value(d["SystemTags"].clone()).unwrap_or_default(),
            hidden_usage: serde_json::from_value(d["ProtectedTags"].clone()).unwrap_or_default(),
            order: serde_json::from_value(d["TagSortOrder"].clone()).unwrap_or_default(),
            ..Self::default()
        };
        // 旧版は DB から取り込んだ定義だけにラベルがあった。既知の標準キーを保護する。
        if d.get("SystemTags").is_none() {
            for key in ["home", "hobby", "work", "photos", "important"] {
                if d["TagLabels"].get(key).is_some() {
                    rules.system.insert(key.into());
                }
            }
        }
        rules
    }
    pub(super) fn save(&self, v: &mut Value) -> io::Result<()> {
        v["SystemTags"] = serde_json::to_value(&self.system)?;
        v["ProtectedTags"] = serde_json::to_value(&self.hidden_usage)?;
        v["TagSortOrder"] = serde_json::to_value(&self.order)?;
        Ok(())
    }
}

// キーの削除後に同じ名前で再作成されても、古い確認ボタンでは操作しない。
// Weak はメンバーの巨大な一覧を保持せず、Arc::make_mut による編集も検出できる。
#[derive(Clone)]
pub(in crate::gui) struct TagTarget {
    pub(in crate::gui) key: String,
    label: String,
    color: u32,
    members: Weak<Vec<PathBuf>>,
}
impl TagTarget {
    pub(in crate::gui) fn check(&self, lib: &Library) -> Result<(), &'static str> {
        if lib
            .tags
            .get(&self.key)
            .is_none_or(|paths| Arc::as_ptr(paths) != self.members.as_ptr())
            || lib.tag_label(&self.key) != self.label
            || lib.tag_color(&self.key) != self.color
        {
            return Err(STALE);
        }
        Ok(())
    }
    pub(in crate::gui) fn rename(&self, lib: &mut Library, next: &str) -> Result<(), &'static str> {
        self.check(lib)?;
        lib.can_edit(&self.key)?;
        if !lib.rename_tag(&self.key, next) {
            return Err("同じ名前のタグがあります");
        }
        Ok(())
    }
    pub(in crate::gui) fn cycle_color(&self, lib: &mut Library) -> Result<(), &'static str> {
        self.check(lib)?;
        lib.can_edit(&self.key)?;
        let colors = Library::COLORS;
        let next = (colors.iter().position(|&v| v == self.color).unwrap_or(0) + 1) % colors.len();
        lib.tag_colors.insert(self.key.clone(), colors[next]);
        Ok(())
    }
    pub(in crate::gui) fn remove(&self, lib: &mut Library) -> Result<(), &'static str> {
        self.check(lib)?;
        lib.can_remove(&self.key)?;
        lib.tags.remove(&self.key);
        lib.tag_colors.remove(&self.key);
        lib.tag_labels.remove(&self.key);
        lib.rules.order.remove(&self.key);
        lib.sort_tags();
        Ok(())
    }
    // 表示順ではなく、確認した一覧の元の添字で一度だけ絞り込む。
    pub(in crate::gui) fn unassign(
        &self,
        lib: &mut Library,
        indices: &[usize],
    ) -> Result<(), &'static str> {
        self.check(lib)?;
        let paths = lib.tags.get_mut(&self.key).ok_or(STALE)?;
        let selected: std::collections::HashSet<_> = indices.iter().copied().collect();
        if selected.is_empty()
            || selected.len() != indices.len()
            || selected.iter().any(|&index| index >= paths.len())
        {
            return Err(STALE);
        }
        *paths = Arc::new(
            paths
                .iter()
                .enumerate()
                .filter(|(i, _)| !selected.contains(i))
                .map(|(_, p)| p.clone())
                .collect(),
        );
        Ok(())
    }
    pub(in crate::gui) fn toggle(
        &self,
        lib: &mut Library,
        paths: Vec<PathBuf>,
    ) -> Result<(), &'static str> {
        self.check(lib)?;
        if paths.is_empty() {
            return Ok(());
        }
        let members = Arc::make_mut(lib.tags.get_mut(&self.key).ok_or(STALE)?);
        let remove = paths.iter().all(|p| members.contains(p));
        for path in paths {
            if remove {
                members.retain(|v| v != &path);
            } else if !members.contains(&path) {
                members.push(path);
            }
        }
        Ok(())
    }
}

impl Library {
    pub(in crate::gui) fn target(&self, key: &str) -> Option<TagTarget> {
        Some(TagTarget {
            key: key.into(),
            label: self.tag_label(key).into(),
            color: self.tag_color(key),
            members: Arc::downgrade(self.tags.get(key)?),
        })
    }
    pub(in crate::gui) fn can_create(&self) -> Result<(), &'static str> {
        if self.tag_copy.is_some() {
            Err(ASSIGN_ONLY)
        } else if self.tag_import_pending {
            Err("読み込み中…")
        } else {
            Ok(())
        }
    }
    pub(in crate::gui) fn can_edit(&self, key: &str) -> Result<(), &'static str> {
        if !self.tags.contains_key(key) {
            return Err(STALE);
        }
        if self.rules.system.contains(key) {
            return Err(SYSTEM);
        }
        self.can_create()
    }
    pub(in crate::gui) fn can_remove(&self, key: &str) -> Result<(), &'static str> {
        self.can_edit(key)?;
        if self.rules.hidden_usage.contains(key) || !self.tags[key].is_empty() {
            return Err(USED);
        }
        Ok(())
    }
    pub(super) fn sort_tags(&mut self) {
        let mut keys: Vec<_> = self.tags.keys().cloned().collect();
        let rank = |key: &String| self.rules.order.get(key).copied().unwrap_or(i64::MAX);
        keys.sort_by(|a, b| {
            rank(a)
                .cmp(&rank(b))
                .then_with(|| self.tag_label(a).cmp(self.tag_label(b)))
        });
        self.rules.sorted = keys;
    }
    pub(in crate::gui) fn ordered_tags(
        &self,
    ) -> impl Iterator<Item = (&String, &Arc<Vec<PathBuf>>)> {
        let sorted = self.rules.sorted.len() == self.tags.len();
        self.rules
            .sorted
            .iter()
            .take(if sorted { self.tags.len() } else { 0 })
            .filter_map(|k| self.tags.get_key_value(k))
            .chain(
                self.tags
                    .iter()
                    .take(if sorted { 0 } else { self.tags.len() }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unassign_only_confirmed_indices_and_reject_stale_or_invalid_batches() {
        let mut lib = Library::load(&json!({"Tags":{"資料":[r"C:\a",r"C:\b",r"D:\a"]}}));
        let t = lib.target("資料").unwrap();
        for bad in [&[1, 1][..], &[0, 3], &[]] {
            assert_eq!(t.unassign(&mut lib, bad), Err(STALE));
        }
        t.unassign(&mut lib, &[2, 0]).unwrap();
        assert_eq!(lib.tags["資料"].as_slice(), &[PathBuf::from(r"C:\b")]);
        assert_eq!(t.unassign(&mut lib, &[0]), Err(STALE));
        lib.target("資料")
            .unwrap()
            .unassign(&mut lib, &[0])
            .unwrap();
        assert!(lib.tags["資料"].is_empty());
    }

    #[test]
    fn pending_edit_does_not_follow_reused_keys_or_changed_members() {
        let mut lib = Library::load(&json!({"Tags":{"資料":[]}}));
        let stale = lib.target("資料").unwrap();
        stale.remove(&mut lib).unwrap();
        assert_eq!(lib.find_or_create_tag("資料").as_deref(), Some("資料"));
        assert_eq!(stale.rename(&mut lib, "別"), Err(STALE));
        assert_eq!(stale.remove(&mut lib), Err(STALE));
        assert_eq!(stale.cycle_color(&mut lib), Err(STALE));
        assert_eq!(stale.toggle(&mut lib, vec![r"C:\a".into()]), Err(STALE));
        let t = lib.target("資料").unwrap();
        t.toggle(&mut lib, vec![r"C:\a".into()]).unwrap();
        assert_eq!(t.remove(&mut lib), Err(STALE));
        let used = lib.target("資料").unwrap();
        assert_eq!(used.remove(&mut lib), Err(USED));
        used.toggle(&mut lib, vec![r"C:\a".into()]).unwrap();
        assert_eq!(t.remove(&mut lib), Err(STALE));
        lib.target("資料").unwrap().remove(&mut lib).unwrap();
        assert!(lib.tags.is_empty());
    }

    #[test]
    fn duplicate_labels_and_changed_definitions_never_retarget_an_edit() {
        let mut lib =
            Library::load(&json!({"Tags":{"A":[],"B":[]},"TagLabels":{"A":"共有","B":"共有"}}));
        let b = lib.target("B").unwrap();
        assert!(lib.find_or_create_tag("共有").is_none());
        b.rename(&mut lib, "改名").unwrap();
        assert_eq!(b.remove(&mut lib), Err(STALE));
        assert_eq!(lib.tag_label("A"), "共有");
        let renamed = lib.target("B").unwrap();
        renamed.cycle_color(&mut lib).unwrap();
        assert_eq!(renamed.rename(&mut lib, "古い入力"), Err(STALE));
        assert_eq!(lib.tag_label("B"), "改名");
    }

    #[test]
    fn malformed_protection_is_not_silently_treated_as_unprotected() {
        for bad in [
            json!({"SystemTags":false}),
            json!({"ProtectedTags":["missing"]}),
            json!({"TagSortOrder":{"k":"3"}}),
        ] {
            assert!(Library::validate(&bad).is_err());
        }
        let mut doc =
            json!({"Tags":{"home":[],"custom":[]},"TagLabels":{"home":"Home","custom":"Home"}});
        let old = Library::load(&doc);
        assert_eq!(old.can_edit("home"), Err(SYSTEM));
        assert!(old.can_edit("custom").is_ok());
        doc["SystemTags"] = json!([]);
        assert!(Library::load(&doc).can_edit("home").is_ok());
    }
}
