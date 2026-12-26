//! タブの移動履歴と、古い読み込み結果を見分ける番号を管理する。

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

/// パンくずの表示名と、その項目を押したときに開くフォルダー。
pub struct Breadcrumb {
    pub label: String,
    pub path: PathBuf,
}

pub fn breadcrumbs(path: &Path) -> Vec<Breadcrumb> {
    let mut items: Vec<_> = path
        .ancestors()
        .take_while(|parent| parent.has_root())
        .map(|parent| Breadcrumb {
            label: parent
                .file_name()
                .unwrap_or(parent.as_os_str())
                .to_string_lossy()
                .into_owned(),
            path: parent.to_owned(),
        })
        .collect();
    items.reverse();

    // 同名の階層だけを区別し、実際のパスは元のPathBufから取得する。
    let mut used: HashSet<_> = items.iter().map(|item| item.label.clone()).collect();
    let mut seen = HashSet::new();
    for (index, item) in items.iter_mut().enumerate() {
        if seen.insert(item.label.clone()) {
            continue;
        }
        let mut suffix = format!("（階層{}）", index + 1);
        while !used.insert(format!("{}{suffix}", item.label)) {
            suffix.push('·');
        }
        item.label.push_str(&suffix);
    }
    items
}

// 仮想的な場所はタブの履歴には残すが、ファイル操作の宛先には使わせない。
pub const BIN: &str = "shell:RecycleBinFolder";
pub const NETWORK: &str = "shell:NetworkPlacesFolder";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Virtual {
    RecycleBin,
    Network,
    Server,
}

pub fn virtual_place(path: &Path) -> Option<Virtual> {
    let text = path.to_str()?;
    if text.eq_ignore_ascii_case(BIN) {
        return Some(Virtual::RecycleBin);
    }
    if text.eq_ignore_ascii_case(NETWORK) {
        return Some(Virtual::Network);
    }
    let host = text.strip_prefix(r"\\")?.trim_end_matches('\\');
    if host.is_empty()
        || matches!(host, "." | "..")
        || host.contains(['\\', '/', ':', '?', '*', '"', '|', '<', '>'])
        || host.chars().any(char::is_control)
    {
        return None;
    }
    Some(Virtual::Server)
}

pub fn location_name(path: &Path) -> std::borrow::Cow<'_, str> {
    match virtual_place(path) {
        Some(Virtual::RecycleBin) => "ごみ箱".into(),
        Some(Virtual::Network) => "ネットワーク".into(),
        Some(Virtual::Server) => path.to_string_lossy(),
        None if path.as_os_str().is_empty() => "ホーム".into(),
        None => path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy(),
    }
}

#[derive(Default)]
pub struct History {
    entries: Vec<PathBuf>,
    cursor: usize,
}

impl History {
    // 履歴の空パスは仮想的なホームを表す。ファイル操作に渡す current() では
    // ホームを必ず None にし、誤ってプロセスの作業フォルダーを操作しないようにする。
    pub fn current(&self) -> Option<&Path> {
        self.location()
            .filter(|p| !p.as_os_str().is_empty() && virtual_place(p).is_none())
    }

    pub fn special(&self) -> Option<Virtual> {
        self.location().and_then(virtual_place)
    }

    pub fn parent(&self) -> Option<PathBuf> {
        match self.special() {
            Some(Virtual::RecycleBin | Virtual::Network) => Some(PathBuf::new()),
            Some(Virtual::Server) => Some(NETWORK.into()),
            None => {
                let path = self.current()?;
                if let Some(p) = path.parent() {
                    return Some(p.to_owned());
                }
                // 共有のルートはPath::parentではサーバー名を取得できない。
                let std::path::Component::Prefix(prefix) = path.components().next()? else {
                    return None;
                };
                match prefix.kind() {
                    std::path::Prefix::UNC(server, _)
                    | std::path::Prefix::VerbatimUNC(server, _) => {
                        let mut name = std::ffi::OsString::from(r"\\");
                        name.push(server);
                        Some(name.into())
                    }
                    _ => None,
                }
            }
        }
    }

    pub fn is_home(&self) -> bool {
        self.location().is_some_and(|p| p.as_os_str().is_empty())
    }

    pub fn location(&self) -> Option<&Path> {
        self.entries.get(self.cursor).map(PathBuf::as_path)
    }

    pub fn visit(&mut self, path: PathBuf) {
        if self.location() == Some(&path) {
            return;
        }
        // 「戻る」の後で別のフォルダーを開いたら、元の「進む」の履歴を消す。
        self.entries.truncate(self.cursor + 1);
        self.entries.push(path);
        self.cursor = self.entries.len() - 1;
    }

    pub fn back(&self) -> Option<&Path> {
        self.cursor
            .checked_sub(1)
            .and_then(|i| self.entries.get(i))
            .map(PathBuf::as_path)
    }

    pub fn forward(&self) -> Option<&Path> {
        self.entries.get(self.cursor + 1).map(PathBuf::as_path)
    }

    pub fn step(&mut self, direction: Direction) {
        match direction {
            Direction::Back if self.back().is_some() => self.cursor -= 1,
            Direction::Forward if self.forward().is_some() => self.cursor += 1,
            _ => {}
        }
    }
}

#[test]
fn virtual_history_never_supplies_a_filesystem_target() {
    let mut h = History::default();
    h.visit(BIN.into());
    assert_eq!(h.current(), None);
    assert_eq!(h.parent(), Some(PathBuf::new()));
    h.visit(NETWORK.into());
    h.visit(r"\\example".into());
    assert_eq!(h.current(), None);
    assert_eq!(h.parent(), Some(NETWORK.into()));
    h.visit(r"\\example\share".into());
    assert!(h.current().is_some());
    assert_eq!(h.parent(), Some(r"\\example".into()));
    h.step(Direction::Back);
    assert_eq!(h.special(), Some(Virtual::Server));
    for path in [
        r"\\.",
        r"\\?",
        r"\\?\C:\",
        r"\\.\device",
        r"\\example\share\folder",
    ] {
        assert!(virtual_place(Path::new(path)).is_none());
    }
}

#[derive(Clone, Copy)]
pub enum Direction {
    Back,
    Forward,
}

/// 新しい処理を始めるたびに番号を進める。最新の番号と一致する結果だけを受け取る。
#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub struct Generation(u64);

impl Generation {
    pub fn advance(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(1);
        self.0
    }

    pub fn accepts(self, ticket: u64) -> bool {
        self.0 == ticket
    }
}
