//! WPF版 ContextCommandCatalog と同じ識別子で、よく使う操作の順番を保存する。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Open,
    OpenWith,
    OpenInNewTab,
    OpenInNewWindow,
    Cut,
    Copy,
    CopyPath,
    Rename,
    Tag,
    Compress,
    Extract,
    Delete,
    Properties,
    Refresh,
    Paste,
    PasteShortcut,
    PinToStart,
    OpenTerminal,
    PinToSidebar,
}

impl Item {
    pub const ALL: &[Self] = &[
        Self::Open,
        Self::OpenWith,
        Self::OpenInNewTab,
        Self::OpenInNewWindow,
        Self::Cut,
        Self::Copy,
        Self::CopyPath,
        Self::Rename,
        Self::Tag,
        Self::Compress,
        Self::Extract,
        Self::Delete,
        Self::Properties,
        Self::Refresh,
        Self::Paste,
        Self::PasteShortcut,
        Self::PinToStart,
        Self::OpenTerminal,
        Self::PinToSidebar,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Open => "開く",
            Self::OpenWith => "アプリを指定して開く",
            Self::OpenInNewTab => "新しいタブで開く",
            Self::OpenInNewWindow => "新しいウィンドウで開く",
            Self::Cut => "切り取り",
            Self::Copy => "コピー",
            Self::CopyPath => "パスをコピー",
            Self::Rename => "名前の変更",
            Self::Tag => "タグ",
            Self::Compress => "圧縮",
            Self::Extract => "展開",
            Self::Delete => "削除",
            Self::Properties => "プロパティ",
            Self::Refresh => "最新の情報に更新",
            Self::Paste => "貼り付け",
            Self::PasteShortcut => "ショートカットを貼り付け",
            Self::PinToStart => "スタートメニューにショートカットを作る",
            Self::OpenTerminal => "ターミナルで開く",
            Self::PinToSidebar => "サイドバーにピン留め",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Favorites([Option<Item>; Item::ALL.len()]);

impl Favorites {
    pub fn items(&self) -> impl Iterator<Item = Item> + '_ {
        self.0.iter().flatten().copied()
    }

    pub fn add(&mut self, item: Item) {
        if !self.0.contains(&Some(item))
            && let Some(empty) = self.0.iter_mut().find(|x| x.is_none())
        {
            *empty = Some(item);
        }
    }

    pub fn remove(&mut self, index: usize) {
        if let Some(rest) = self.0.get_mut(index..)
            && let Some((first, _)) = rest.split_first_mut()
        {
            *first = None;
            rest.rotate_left(1);
        }
    }

    pub fn move_up(&mut self, index: usize) {
        if index > 0 && self.0.get(index).is_some_and(Option::is_some) {
            self.0.swap(index - 1, index);
        }
    }

    pub fn encode(&self) -> String {
        self.items()
            .map(|item| format!("BuiltIn.{item:?}"))
            .collect::<Vec<_>>()
            .join(",")
    }

    pub fn parse(text: &str) -> Self {
        let mut result = Self::default();
        for key in text.split(',') {
            if let Some(item) = Item::ALL.iter().find(|i| format!("BuiltIn.{i:?}") == key) {
                result.add(*item);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_command_fits_and_round_trips() {
        let mut favorites = Favorites::default();
        for &item in Item::ALL {
            favorites.add(item);
        }
        assert_eq!(
            Favorites::parse(&favorites.encode())
                .items()
                .collect::<Vec<_>>(),
            Item::ALL
        );
    }

    #[test]
    fn saved_order_skips_invalid_and_duplicate_commands() {
        let mut list = Favorites::parse(
            "BuiltIn.OpenTerminal,Unknown,BuiltIn.CopyPath,BuiltIn.Paste,BuiltIn.CopyPath",
        );
        list.move_up(1);
        list.remove(2);
        assert_eq!(list.encode(), "BuiltIn.CopyPath,BuiltIn.OpenTerminal");
        assert_eq!(list, Favorites::parse(&list.encode()));
    }
}
