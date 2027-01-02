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
    Tag,
}

/// WPF の tag: の後ろは SQLite の固定キー。区切り文字や % もキーの一部で、
/// ディスク上のパスとして正規化しない。保存用の表記は PathBuf 側に残す。
pub fn tag_key(path: &Path) -> Option<&str> {
    let (prefix, key) = path.to_str()?.split_at_checked(4)?;
    if !prefix.eq_ignore_ascii_case("tag:") || key.contains(char::is_control) {
        return None;
    }
    let key = key.trim();
    (!key.is_empty()).then_some(key)
}

pub fn virtual_place(path: &Path) -> Option<Virtual> {
    let text = path.to_str()?;
    if text.eq_ignore_ascii_case(BIN) {
        return Some(Virtual::RecycleBin);
    }
    if text.eq_ignore_ascii_case(NETWORK) {
        return Some(Virtual::Network);
    }
    if tag_key(path).is_some() {
        return Some(Virtual::Tag);
    }
    server_name(text).map(|_| Virtual::Server)
}

/// WPF は //server もサーバー直下の一覧として扱う。
pub(crate) fn server_name(text: &str) -> Option<&str> {
    let text = text.strip_prefix(['\\', '/'])?.strip_prefix(['\\', '/'])?;
    let host = text.trim_end_matches(['\\', '/']);
    if host.is_empty()
        || matches!(host, "." | "..")
        || host.contains(['\\', '/', ':', '?', '*', '"', '|', '<', '>'])
        || host.chars().any(char::is_control)
    {
        return None;
    }
    Some(host)
}

pub fn location_name(path: &Path) -> std::borrow::Cow<'_, str> {
    match virtual_place(path) {
        Some(Virtual::RecycleBin) => "ごみ箱".into(),
        Some(Virtual::Network) => "ネットワーク".into(),
        Some(Virtual::Server) => path.to_string_lossy(),
        Some(Virtual::Tag) => tag_key(path).unwrap_or_default().into(),
        None if path.as_os_str().is_empty() => "ホーム".into(),
        None => path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy(),
    }
}

/// Path の等価比較は「/」と「\」や末尾の区切りを同一視する。タグは別のキー。
pub fn same_location(a: &Path, b: &Path) -> bool {
    if tag_key(a).is_some() {
        a.as_os_str() == b.as_os_str()
    } else {
        a == b
    }
}

/// Windows の OrdinalIgnoreCase と同様に、表示用文字列に変換せず名前を比較する。
fn same_name(a: &std::ffi::OsStr, b: &std::ffi::OsStr) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};
    if a.eq_ignore_ascii_case(b) {
        return true;
    }
    if a.is_ascii() && b.is_ascii() {
        return false;
    }
    let left: Vec<_> = a.encode_wide().collect();
    let right: Vec<_> = b.encode_wide().collect();
    // SAFETY: 終端文字ではなく、それぞれのスライス長を渡す。
    unsafe { CompareStringOrdinal(&left, &right, true) == CSTR_EQUAL }
}

/// 改名されたフォルダーとその配下だけを移す。「資料」と「資料2」は区別する。
/// 履歴に保存された通常形式と、長いパス用の拡張形式の混在にも対応する。
pub fn renamed_folder(path: &Path, old: &Path, new: &Path) -> Option<PathBuf> {
    if !new.is_absolute() {
        return None;
    }
    let tail = folder_suffix(path, old)?;
    let mut updated = new.to_owned();
    if !tail.as_os_str().is_empty() {
        updated.push(tail);
    }
    (updated != path).then_some(updated)
}

/// 指定フォルダー自身は空の相対パス、対象外のパスは None を返す。
pub fn folder_suffix<'a>(path: &'a Path, old: &Path) -> Option<&'a Path> {
    use std::path::{Component, Prefix::*};
    if !path.is_absolute() || !old.is_absolute() {
        return None;
    }
    let mut parts = path.components();
    for expected in old.components() {
        let actual = parts.next()?;
        if actual == expected {
            continue;
        }
        let matches = match (actual, expected) {
            (Component::Normal(a), Component::Normal(b)) => same_name(a, b),
            (Component::Prefix(a), Component::Prefix(b)) => match (a.kind(), b.kind()) {
                (Disk(a) | VerbatimDisk(a), Disk(b) | VerbatimDisk(b)) => a == b,
                (UNC(a, x) | VerbatimUNC(a, x), UNC(b, y) | VerbatimUNC(b, y)) => {
                    same_name(a, b) && same_name(x, y)
                }
                _ => false,
            },
            _ => false,
        };
        if !matches {
            return None;
        }
    }
    Some(parts.as_path())
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct History {
    entries: Vec<PathBuf>,
    cursor: usize,
}

impl History {
    /// タブの受け渡し用。現在地の前後を含む順序をそのまま参照する。
    pub fn snapshot(&self) -> (&[PathBuf], usize) {
        (&self.entries, self.cursor)
    }

    /// visit で作り直すと、連続する同じ場所や「進む」側の情報を失う。
    /// すべての場所を検証した呼び出し元から、現在位置を含む履歴だけ受け取る。
    pub fn from_snapshot(entries: Vec<PathBuf>, cursor: usize) -> Option<Self> {
        (cursor < entries.len()).then_some(Self { entries, cursor })
    }

    /// 戻る・進むの順序と現在位置を変えず、現在地も変わったときだけ true を返す。
    pub fn rename_folder(&mut self, old: &Path, new: &Path) -> bool {
        let mut current_changed = false;
        for (index, path) in self.entries.iter_mut().enumerate() {
            if let Some(updated) = renamed_folder(path, old, new) {
                *path = updated;
                current_changed |= index == self.cursor;
            }
        }
        current_changed
    }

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
            Some(Virtual::RecycleBin | Virtual::Network | Virtual::Tag) => Some(PathBuf::new()),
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
                    // ドライブの上には実フォルダーがない。共有ルートは従来どおり
                    // サーバーへ、それ以外のドライブの直下はホームのドライブ一覧へ戻す。
                    std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
                        if path.has_root() =>
                    {
                        Some(PathBuf::new())
                    }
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
        if self.location().is_some_and(|old| same_location(old, &path)) {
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

    /// 履歴の先頭で Backspace により親を開いた場合も、元の場所へ「進む」で戻れる。
    /// 親の読み込みに成功してから呼ぶ。既存の「進む」の順序も変えない。
    pub fn back_to_parent(&mut self, parent: PathBuf) {
        self.entries.insert(self.cursor, parent);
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
fn folder_rename_rewrites_both_sides_of_the_cursor_and_only_whole_components() {
    let mut history = History::default();
    for path in [
        r"tag:C:\École",
        r"C:\École\前",
        r"c:\école2",
        r"\\?\C:\école\後📁",
    ] {
        history.visit(path.into());
    }
    history.step(Direction::Back);
    let old = Path::new(r"C:\école\");
    let new = Path::new(r"C:\学園");
    assert!(!history.rename_folder(old, new));
    assert_eq!(history.current(), Some(Path::new(r"c:\école2")));
    assert_eq!(history.back(), Some(Path::new(r"C:\学園\前")));
    assert_eq!(history.forward(), Some(Path::new(r"C:\学園\後📁")));
    history.step(Direction::Back);
    assert_eq!(history.back(), Some(Path::new(r"tag:C:\École")));
    assert!(history.rename_folder(new, old));
    assert_eq!(history.current(), Some(Path::new(r"C:\école\前")));
    assert_eq!(
        renamed_folder(
            Path::new(r"\\SERVER\Share\old\File"),
            Path::new(r"\\?\UNC\server\share\OLD"),
            Path::new(r"\\server\share\Old")
        ),
        Some(PathBuf::from(r"\\server\share\Old\File"))
    );
}

#[test]
fn tag_history_preserves_literal_keys_and_never_becomes_a_disk_target() {
    let mut h = History::default();
    for s in [
        "tag:品質",
        "TAG: Work/Plans ",
        r"tag:Work\Plans",
        "tag:Work/Plans",
        "tag:Work/Plans/",
        "tag:%TEMP%:📁",
    ] {
        h.visit(s.into());
        assert_eq!(h.special(), Some(Virtual::Tag));
        assert_eq!(h.current(), None);
        assert_eq!(h.parent(), Some(PathBuf::new()));
        assert_eq!(h.location().unwrap().as_os_str(), s);
        assert_eq!(location_name(Path::new(s)), s[4..].trim());
    }
    h.step(Direction::Back);
    assert_eq!(h.location().and_then(tag_key), Some("Work/Plans/"));
    h.step(Direction::Back);
    assert_eq!(h.location().and_then(tag_key), Some("Work/Plans"));
    for s in [
        "tag:",
        "tag:  ",
        "tag:\0bad",
        "tag:\r\n",
        "tags:品質",
        "shell:Other",
        "C:\\tag:品質",
    ] {
        assert_eq!(virtual_place(Path::new(s)), None);
    }
}

#[test]
fn drive_root_opens_home_and_can_be_revisited_without_a_disk_probe() {
    for root in [r"C:\", r"\\?\D:\"] {
        let mut h = History::default();
        h.visit(root.into());
        h.visit(h.parent().unwrap());
        assert!(h.current().is_none());
        assert_eq!(h.parent(), None);
        h.step(Direction::Back);
        assert_eq!(h.current(), Some(Path::new(root)));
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
    assert_eq!(
        virtual_place(Path::new("//example/")),
        Some(Virtual::Server)
    );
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
