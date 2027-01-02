/// WPF と同じく、値が未設定なら最近のフォルダーを最大 10 件記憶する。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecentFolderLimit(usize);

impl RecentFolderLimit {
    pub const MAX: usize = 10;

    pub fn new(value: i64) -> Self {
        Self(value.clamp(1, Self::MAX as i64) as usize)
    }

    pub fn get(self) -> usize {
        self.0
    }
}

impl Default for RecentFolderLimit {
    fn default() -> Self {
        Self(Self::MAX)
    }
}
