//! 作業場所の仮名と、実際に保存できた名前を区別する。
use crate::language::{fill, tr};
use fast_explorer::shell;
use std::{
    ffi::{OsStr, OsString},
    io,
    path::Path,
};

#[derive(Clone, Default)]
pub(crate) struct Renamed {
    examples: Vec<OsString>,
    more: bool,
}

impl Renamed {
    fn record(&mut self, actual: &OsStr) {
        if self.examples.len() < 3 {
            self.examples.push(actual.into());
        } else {
            self.more = true;
        }
    }

    pub(crate) fn append_to(&self, note: &mut String) {
        if self.examples.is_empty() {
            return;
        }
        let mut names = self
            .examples
            .iter()
            .map(|name| name.to_string_lossy())
            .collect::<Vec<_>>()
            .join(", ");
        if self.more {
            names.push_str(", …");
        }
        note.push_str("  ");
        note.push_str(&fill("別名で保存しました。{0}", names));
    }
}

// WPFと同じく、複製をさらに複製しても接尾辞を重ねない。
// 数字だけが付いた「報告 (2025)」などは元のファイル名の一部として残す。
fn duplicate_stem(stem: &OsStr) -> io::Result<OsString> {
    let stem = stem
        .to_str()
        .ok_or_else(|| io::Error::other("出力名を変換できません"))?;
    let suffix = tr("{0} - コピー")
        .strip_prefix("{0}")
        .unwrap_or(" - コピー");
    let without_number = stem
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once(" ("))
        .filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .map_or(stem, |(s, _)| s);
    let base = [suffix, " - コピー", " - Copy"]
        .into_iter()
        .find_map(|s| {
            let (base, ending) =
                without_number.split_at_checked(without_number.len().checked_sub(s.len())?)?;
            (!base.is_empty() && ending.eq_ignore_ascii_case(s)).then_some(base)
        })
        .unwrap_or(stem);
    Ok(OsString::from(format!("{base}{suffix}")))
}

pub(super) fn publish(
    source: &Path,
    staged: &Path,
    parent: &Path,
    requested: Option<&OsStr>,
    renamed: &mut Renamed,
) -> io::Result<OsString> {
    let original = requested
        .or_else(|| source.file_name())
        .ok_or_else(super::changed)?;
    let duplicate = requested.is_none()
        && source
            .parent()
            .is_some_and(|p| crate::file_drop::same_folder(p, parent));
    // 既存名を調べてから上書き可で移動すると、確認後に作られた項目を失う。
    // 候補の試行は常に上書き禁止。通常の名前はUTF-8に変換しない。
    let result = if duplicate {
        numbered(staged, parent, original, true)?
    } else {
        let name = requested
            .or_else(|| staged.file_name())
            .ok_or_else(super::changed)?;
        let target = parent.join(name);
        match shell::move_without_replace(staged, &target) {
            Ok(()) => name.to_owned(),
            Err(_) if target.try_exists()? => numbered(staged, parent, name, false)?,
            Err(error) => return Err(error.into()),
        }
    };
    if result != original {
        renamed.record(&result);
    }
    Ok(result)
}

fn numbered(staged: &Path, parent: &Path, name: &OsStr, duplicate: bool) -> io::Result<OsString> {
    let file = Path::new(name);
    let (stem, ext) = match (
        staged.is_file(),
        file.file_stem(),
        file.extension().and_then(|s| s.to_str()),
    ) {
        (true, Some(stem), Some(ext)) => (stem, format!(".{ext}")),
        _ => (name, String::new()),
    };
    if duplicate {
        shell::publish_numbered(staged, parent, duplicate_stem(stem)?, &ext, 2)
    } else {
        shell::publish_unique(staged, parent, stem.into(), &ext)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Language;
    use std::fs;

    #[test]
    fn duplicate_stem_reuses_the_localized_suffix_without_stripping_other_numbers() {
        for (lang, suffix) in Language::all().zip([
            "コピー",
            "Copy",
            "副本",
            "Copia",
            "Kopie",
            "Copie",
            "복사본",
            "कॉपी",
        ]) {
            lang.with_active(|| {
                let expected = format!("報告 (2025) - {suffix}");
                for input in [
                    "報告 (2025)".to_owned(),
                    "報告 (2025) - cOpy (4)".to_owned(),
                    "報告 (2025) - コピー (2)".to_owned(),
                    expected.clone(),
                    format!("{expected} (10)"),
                ] {
                    assert_eq!(
                        duplicate_stem(OsStr::new(&input)).unwrap(),
                        OsStr::new(&expected)
                    );
                }
            });
        }
    }

    #[test]
    fn duplicate_copy_preserves_sources_and_numbers_files_and_dotted_folders() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let parent = temp.path();
        let staged = parent.join("stage");
        for (source, stem, extension, folder) in [
            ("報告😀.tar.gz", "報告😀.tar", ".gz", false),
            ("LICENSE", "LICENSE", "", false),
            (".env", ".env", "", false),
            ("資料.v1", "資料.v1", "", true),
        ] {
            let original = parent.join(source);
            if folder {
                fs::create_dir(&original)?;
            } else {
                fs::write(&original, b"original")?;
            }
            let mut renamed = Renamed::default();
            let mut from = original.clone();
            for number in ["", " (2)", " (3)"] {
                if folder {
                    fs::create_dir(&staged)?;
                } else {
                    fs::write(&staged, b"copy")?;
                }
                let expected = format!("{stem} - コピー{number}{extension}");
                let actual = publish(&from, &staged, parent, None, &mut renamed)?;
                assert_eq!(actual, OsStr::new(&expected));
                from = parent.join(actual);
                if folder {
                    assert!(from.is_dir() && original.is_dir());
                } else {
                    assert_eq!(fs::read(&from)?, b"copy");
                    assert_eq!(fs::read(&original)?, b"original");
                }
            }
            let mut message = String::from("コピーしました");
            renamed.append_to(&mut message);
            assert!(message.contains(&format!("{stem} - コピー (3){extension}")));
        }
        Ok(())
    }

    #[test]
    fn late_collision_preserves_existing_names_and_reports_only_committed_copies() -> io::Result<()>
    {
        let temp = tempfile::tempdir()?;
        let parent = temp.path();
        let source = parent.join("source");
        let staged = parent.join("stage");
        let target = parent.join("指定.txt");
        fs::write(&source, b"original")?;
        fs::write(&staged, b"copy")?;
        fs::write(&target, b"other")?;
        fs::create_dir(parent.join("指定 (1).txt"))?;
        let mut renamed = Renamed::default();
        let actual = publish(&source, &staged, parent, target.file_name(), &mut renamed)?;
        assert_eq!(actual, "指定 (2).txt");
        assert_eq!(fs::read(&target)?, b"other");
        assert!(parent.join("指定 (1).txt").is_dir());
        assert_eq!(fs::read(parent.join(actual))?, b"copy");
        // 同じ一時項目では再度確定できない。失敗分の候補名は通知に加えない。
        assert!(publish(&source, &staged, parent, target.file_name(), &mut renamed).is_err());
        let mut message = String::from("一部失敗");
        renamed.append_to(&mut message);
        assert_eq!(message, "一部失敗  別名で保存しました。指定 (2).txt");
        Ok(())
    }
}
