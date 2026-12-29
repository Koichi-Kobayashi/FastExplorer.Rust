//! WPF と同様、切り取り貼り付けだけは転送元ごとにドライブを比較する。
//! 明示的なコピー、ドラッグ、仕分け、コマンドの指定は変えない。
use super::*;
use std::collections::BTreeSet;
use std::os::windows::ffi::OsStrExt;
use std::path::Component;
use windows::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};

fn same_root(source: &Path, destination: &Path) -> bool {
    // ドライブ文字、または UNC のサーバーと共有名までが比較対象。
    // 判定できないときは元の項目を消さない。実際に共有へ接続する必要はない。
    let (Some(Component::Prefix(a)), Some(Component::Prefix(b))) =
        (source.components().next(), destination.components().next())
    else {
        return false;
    };
    if a == b || a.as_os_str().eq_ignore_ascii_case(b.as_os_str()) {
        return true;
    }
    if a.as_os_str().is_ascii() && b.as_os_str().is_ascii() {
        return false;
    }
    // Unicode の共有名にも Windows の序数比較を使用する。判定失敗はコピー側に倒す。
    let a: Vec<_> = a.as_os_str().encode_wide().collect();
    let b: Vec<_> = b.as_os_str().encode_wide().collect();
    unsafe { CompareStringOrdinal(&a, &b, true) == CSTR_EQUAL }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Copy,
    Move,
    Mixed,
}

impl Mode {
    pub(super) fn moves(self, source: &Path, target: &Path) -> bool {
        match self {
            Self::Move => true,
            Self::Copy => false,
            Self::Mixed => same_root(source, target),
        }
    }

    // 同じ種類だけのときは元の Vec をそのまま渡す。混在時も各パスの所有権を移すだけ。
    pub(super) fn split(self, paths: Vec<PathBuf>, target: &Path) -> [(bool, Vec<PathBuf>); 2] {
        let (copies, moves) = match self {
            Self::Copy => (paths, vec![]),
            Self::Move => (vec![], paths),
            Self::Mixed => paths.into_iter().partition(|p| !same_root(p, target)),
        };
        [(false, copies), (true, moves)]
    }
}

pub(super) struct Routing {
    pub mode: Mode,
    pub skipped: usize,
    pub sources: Vec<PathBuf>,
    // 結合で展開した子ではなく、クリップボードに載っていた最上位の移動項目。
    cut: Option<(u32, Vec<PathBuf>)>,
}

impl Routing {
    pub fn new(
        paths: &mut Vec<PathBuf>,
        destination: &Path,
        moving: bool,
        cut: Option<u32>,
    ) -> Self {
        let mut sources = BTreeSet::new();
        let mut copies = false;
        let mut originals = Vec::new();
        let count = paths.len();
        if moving {
            paths.retain(|path| {
                if let Some(parent) = path.parent() {
                    if cut.is_some() {
                        if crate::file_drop::same_folder(parent, destination) {
                            return false;
                        }
                        if !same_root(path, destination) {
                            copies = true;
                            return true;
                        }
                        originals.push(path.clone());
                    }
                    if !sources.contains(parent) {
                        sources.insert(parent.to_owned());
                    }
                }
                true
            });
        }
        let mode = if sources.is_empty() {
            Mode::Copy
        } else if copies {
            Mode::Mixed
        } else {
            Mode::Move
        };
        Self {
            mode,
            skipped: count - paths.len(),
            sources: sources.into_iter().collect(),
            cut: cut
                .filter(|_| !originals.is_empty())
                .map(|seq| (seq, originals)),
        }
    }

    pub fn needs_receipts(&self) -> bool {
        self.cut.is_some()
    }

    pub fn finish(&self, receipts: &[(PathBuf, PathBuf)]) {
        if let Some((seq, originals)) = &self.cut {
            let moved = confirmed(originals, receipts);
            if !moved.is_empty() {
                crate::app::cut::mark_moved(*seq, moved);
            }
        }
    }
}

// Shell が移動完了を通知したものと、結合後に整理できたフォルダーだけを除く。
// 中断・一部成功でも残った親フォルダーは次回の貼り付け対象に残す。
fn confirmed(originals: &[PathBuf], receipts: &[(PathBuf, PathBuf)]) -> Vec<PathBuf> {
    let moved: std::collections::HashSet<_> = receipts.iter().map(|(from, _)| from).collect();
    originals
        .iter()
        .filter(|p| moved.contains(*p))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_separates_drives_skips_same_parent_and_keeps_unconfirmed_items() {
        let target = Path::new(r"C:\出力");
        let mut paths: Vec<PathBuf> = [r"C:\出力\既存", r"c:\作業\A", r"D:\B", r"C:\別\C"]
            .into_iter()
            .map(PathBuf::from)
            .collect();
        let route = Routing::new(&mut paths, target, true, Some(7));
        assert_eq!(route.skipped, 1);
        assert_eq!(route.sources.len(), 2);
        assert_eq!(route.mode, Mode::Mixed);
        let [(false, copies), (true, moves)] = route.mode.split(paths, target) else {
            panic!()
        };
        assert_eq!(copies, [PathBuf::from(r"D:\B")]);
        assert_eq!(
            moves,
            [PathBuf::from(r"c:\作業\A"), PathBuf::from(r"C:\別\C")]
        );
        let (_, originals) = route.cut.unwrap();
        let receipts = [
            (moves[0].clone(), target.join("A")),
            (moves[1].join("子"), target.join(r"C\子")),
        ];
        assert_eq!(confirmed(&originals, &receipts), moves[..1]);
        assert!(confirmed(&originals, &[]).is_empty());
        assert!(!route.mode.moves(Path::new(r"D:\B\子"), target));
    }

    #[test]
    fn cut_compares_unc_share_names_and_preserves_explicit_transfer_modes() {
        let target = Path::new(r"\\Server\Share\out");
        assert!(same_root(Path::new(r"\\SERVER\share\in\a"), target));
        assert!(!same_root(Path::new(r"\\server\other\in\a"), target));
        assert!(!same_root(Path::new(r"\\other\share\in\a"), target));
        let mut entries = vec![PathBuf::from(r"C:\input\a")];
        let copy = Routing::new(&mut entries, target, true, Some(4));
        assert_eq!(copy.mode, Mode::Copy);
        assert!(copy.sources.is_empty() && !copy.needs_receipts());
        assert_eq!(
            Routing::new(&mut entries, target, true, None).mode,
            Mode::Move
        );
        assert_eq!(
            Routing::new(&mut entries, Path::new(r"C:\input"), false, None).mode,
            Mode::Copy
        );
        assert_eq!(entries.len(), 1);
    }
}
