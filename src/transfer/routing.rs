//! 転送元ごとの実行計画。通常版と GPUI 版のワーカーが同じ規則を使う。
use crate::{file_drop::same_folder, transfer::same_root};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Request {
    Copy,
    // 仕分けやコマンドで移動先が明示された場合だけ。D&D の Shift は含めない。
    ExplicitMove,
    // 切り取り・ドロップ。先頭の項目だけで全件の移動を決めない。
    ByRoot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Copy,
    Move,
    Mixed { moves: usize, copies: usize },
}

impl Mode {
    // 入力の順序は保持する。親の更新や完了追跡が必要な呼び出し元は、
    // 実際に移動する最上位項目だけを記録できる。
    pub(super) fn plan(
        paths: &mut Vec<PathBuf>,
        destination: &Path,
        request: Request,
        mut register: impl FnMut(&Path, &Path),
    ) -> Self {
        if request == Request::Copy {
            return Self::Copy;
        }
        let mut moves = 0;
        paths.retain(|path| {
            let Some(parent) = path.parent() else {
                return false;
            };
            if request == Request::ByRoot {
                if same_folder(parent, destination) {
                    return false;
                }
                if !same_root(path, destination) {
                    return true;
                }
            }
            moves += 1;
            register(path, parent);
            true
        });
        match moves {
            0 => Self::Copy,
            n if n == paths.len() => Self::Move,
            _ => Self::Mixed {
                moves,
                copies: paths.len() - moves,
            },
        }
    }

    pub(super) fn moves(self, source: &Path, target: &Path) -> bool {
        match self {
            Self::Move => true,
            Self::Copy => false,
            Self::Mixed { .. } => same_root(source, target),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routing_compares_each_share_and_disk_in_both_orders() {
        for (destination, here, local, remote) in [
            (r"C:\out", r"c:\OUT\keep", r"c:\src\a", r"D:\src\b"),
            (r"C:\out", r"C:\out\keep", r"C:\src\a", r"\\host\data\b"),
            (
                r"\\srv\資料\out",
                r"\\srv\資料\OUT\keep",
                r"\\SRV\資料\src\a",
                r"\\srv\別\b",
            ),
            (
                r"\\srv\data\out",
                r"\\srv\data\out\keep",
                r"\\SRV\DATA\src\a",
                r"\\other\data\b",
            ),
            (
                r"\\srv\data\out",
                r"\\srv\data\out\keep",
                r"\\srv\data\src\a",
                r"C:\src\b",
            ),
        ] {
            for order in [[here, local, remote], [remote, local, here]] {
                let to = Path::new(destination);
                let mut paths = order.map(PathBuf::from).to_vec();
                let mut moved = Vec::new();
                let mode = Mode::plan(&mut paths, to, Request::ByRoot, |path, _| {
                    moved.push(path.to_owned())
                });
                assert_eq!(
                    mode,
                    Mode::Mixed {
                        moves: 1,
                        copies: 1
                    }
                );
                assert_eq!(moved, [PathBuf::from(local)]);
                assert_eq!(
                    paths,
                    order
                        .into_iter()
                        .filter(|&p| p != here)
                        .map(PathBuf::from)
                        .collect::<Vec<_>>()
                );
                for path in paths {
                    assert_eq!(mode.moves(&path, to), path == Path::new(local));
                }
                let mut paths = order.map(PathBuf::from).to_vec();
                assert_eq!(
                    Mode::plan(&mut paths, to, Request::Copy, |_, _| panic!()),
                    Mode::Copy
                );
                assert_eq!(paths, order.map(PathBuf::from));
                let mut explicit = vec![PathBuf::from(remote)];
                assert_eq!(
                    Mode::plan(&mut explicit, to, Request::ExplicitMove, |_, _| {}),
                    Mode::Move
                );
            }
        }
    }
}
