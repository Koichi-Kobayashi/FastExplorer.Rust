//! 操作バーの並び。無効化した項目も順番は覚えておき、再度チェックした場所で復活させる。
use crate::language::tr;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Back,
    Up,
    Forward,
    Refresh,
    Favorite,
    Split,
    CopyPath,
    Preview,
    View,
    Folder,
    Text,
    Copy,
    Cut,
    Paste,
    Rename,
    Recycle,
}

use Button::*;
const ALL: [Button; 16] = [
    Back, Up, Forward, Refresh, Favorite, Split, CopyPath, Preview, View, Folder, Text, Copy, Cut,
    Paste, Rename, Recycle,
];

impl Button {
    pub fn label(self) -> &'static str {
        match self {
            Back => tr("戻る"),
            Up => tr("上へ"),
            Forward => tr("進む"),
            Refresh => tr("更新（F5）"),
            Favorite => tr("お気に入り"),
            Split => tr("左右に分割"),
            CopyPath => tr("現在のパスをコピー"),
            Preview => tr("プレビュー（Alt+P）"),
            View => tr("表示形式"),
            Folder => tr("新しいフォルダー（Ctrl+N）"),
            Text => tr("新しいテキスト ドキュメント（Ctrl+Shift+N）"),
            Copy => tr("コピー（Ctrl+C）"),
            Cut => tr("切り取り（Ctrl+X）"),
            Paste => tr("貼り付け（Ctrl+V）"),
            Rename => tr("名前変更（F2）"),
            Recycle => tr("ごみ箱へ（Delete）"),
        }
    }
    pub fn icon(self) -> char {
        match self {
            Back => '\u{e72b}',
            Up => '\u{e74a}',
            Forward => '\u{e72a}',
            Refresh => '\u{e72c}',
            Favorite => '\u{e734}',
            Split => '\u{e89f}',
            CopyPath => '\u{e8c8}',
            Preview => '\u{e8a1}',
            View => '\u{eca5}',
            Folder => '\u{e8f4}',
            Text => '\u{e7c3}',
            Copy => '\u{e8c8}',
            Cut => '\u{e8c6}',
            Paste => '\u{e77f}',
            Rename => '\u{e8ac}',
            Recycle => '\u{e74d}',
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Toolbar(pub [(Button, bool); ALL.len()]);
impl Default for Toolbar {
    fn default() -> Self {
        // WPF版の標準9項目を先頭にする。ファイル操作は「…」からも使える。
        Self(ALL.map(|b| {
            (
                b,
                matches!(
                    b,
                    Back | Up | Forward | Refresh | Favorite | Split | CopyPath | Preview | View
                ),
            )
        }))
    }
}
impl Toolbar {
    pub fn encode(&self) -> String {
        self.0
            .iter()
            .map(|(b, on)| format!("{}{:?}", if *on { "" } else { "-" }, b))
            .collect::<Vec<_>>()
            .join(",")
    }
    pub fn parse(text: &str) -> Self {
        let mut result = Self::default();
        let mut next = 0;
        // 不明な名前と重複は無視。保存時点に存在しなかったボタンは末尾に残す。
        for name in text.split(',') {
            let key = name.strip_prefix('-').unwrap_or(name);
            if let Some(i) = result.0[next..]
                .iter()
                .position(|(b, _)| format!("{b:?}") == key)
            {
                result.0[next..=next + i].rotate_right(1);
                result.0[next].1 = !name.starts_with('-');
                next += 1;
            }
        }
        result
    }
    pub fn ordered(&self) -> impl Iterator<Item = Button> + '_ {
        [true, false].into_iter().flat_map(|on| {
            self.0
                .iter()
                .filter_map(move |&(b, show)| (on == show).then_some(b))
        })
    }
    pub fn count(&self) -> usize {
        self.0.iter().filter(|(_, on)| *on).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_keep_order_and_ignore_duplicate_and_future_buttons() {
        let bar = Toolbar::parse("Rename,Other,-Back,Back,Up");
        assert_eq!(bar.0[0], (Rename, true));
        assert_eq!(bar.0[1], (Back, false));
        assert_eq!(bar.ordered().next(), Some(Rename));
        assert_eq!(bar.count(), 9);
        assert_eq!(Toolbar::parse(&bar.encode()), bar);
        assert_eq!(Toolbar::parse(""), Toolbar::default());
    }
}
