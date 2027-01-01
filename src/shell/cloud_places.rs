//! サイドメニューのクラウド候補。状態列を有効にする OneDrive の判定とは分ける。
use super::*;
use std::path::Prefix;

const PHOTOS: &str = "iCloud Photos";

impl Place {
    pub fn is_photos_shortcut(&self) -> bool {
        !self.cloud && self.label == PHOTOS
    }

    /// ドライブ列挙ワーカーで得たボリューム名を使う。G: に固定したり、
    /// ネットワークや空き容量すら確認できないドライブを再照会したりしない。
    pub fn google_drive_candidate(&self) -> bool {
        let Some((name, suffix)) = self.label.rsplit_once(" (") else {
            return false;
        };
        !self.network
            && self.capacity.is_some()
            && name.eq_ignore_ascii_case("Google Drive")
            && self.path.parent().is_none()
            && self.path.is_absolute()
            && matches!(self.path.components().next(), Some(Component::Prefix(p))
                if matches!(p.kind(), Prefix::Disk(letter)
                    if suffix.as_bytes().eq_ignore_ascii_case(&[letter,b':',b')'])))
    }
}

// places() のワーカーでのみ呼ぶ。写真ライブラリを移動している場合は
// 現在の場所を優先する。WPF の既定候補はその下に存在しない場合だけ調べる。
pub(super) fn add_photos(places: &mut Vec<Place>) {
    add_if_present(places, |root, path| {
        // DRIVE_FIXED。割り当てたネットワークドライブは調査しない。
        let root = wide(root.as_os_str());
        (unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) } == 3) && path.is_dir()
    });
}

fn add_if_present(places: &mut Vec<Place>, exists: impl Fn(&Path, &Path) -> bool) {
    let find = |key| places.iter().find(|p| !p.cloud && p.label == key);
    let known = find("ピクチャ").map(|p| p.path.join(PHOTOS));
    let fallback = find("ユーザーフォルダー").map(|p| p.path.join("Pictures").join(PHOTOS));
    let mut checked = None;
    for path in [known, fallback].into_iter().flatten() {
        if !path.is_absolute()
            || !matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
            || checked
                .as_ref()
                .is_some_and(|old: &PathBuf| old.as_os_str().eq_ignore_ascii_case(path.as_os_str()))
        {
            continue;
        }
        if places
            .iter()
            .any(|p| p.path.as_os_str().eq_ignore_ascii_case(path.as_os_str()))
        {
            return;
        }
        if let Some(root) = path.ancestors().last()
            && exists(root, &path)
        {
            places.push(Place {
                path,
                label: PHOTOS.into(),
                cloud: false,
                network: false,
                capacity: None,
            });
            return;
        }
        checked = Some(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(label: &str, path: &str) -> Place {
        Place {
            label: label.into(),
            path: path.into(),
            cloud: false,
            network: false,
            capacity: None,
        }
    }

    #[test]
    fn photos_prefers_relocated_pictures_and_never_enables_onedrive_status() {
        for redirected in [true, false] {
            let mut places = vec![
                place("ピクチャ", r"D:\写真"),
                place("ユーザーフォルダー", r"C:\ユーザー"),
            ];
            let expected = Path::new(if redirected {
                r"D:\写真\iCloud Photos"
            } else {
                r"C:\ユーザー\Pictures\iCloud Photos"
            });
            add_if_present(&mut places, |root, path| {
                assert!(root.is_absolute() && root.parent().is_none());
                redirected || path == expected
            });
            assert_eq!(places.len(), 3);
            assert_eq!(places[2].path, expected);
            assert!(places[2].is_photos_shortcut());
            assert!(!places[2].contains_cloud_path(expected));
        }
        let mut remote = vec![place("ピクチャ", r"\\server\pictures")];
        add_if_present(&mut remote, |_, _| panic!("UNCを調べない"));
        assert_eq!(remote.len(), 1);
    }

    #[test]
    fn google_drive_requires_matching_volume_name_and_available_local_root() {
        let mut drive = place("Google Drive (T:)", r"T:\");
        assert!(!drive.google_drive_candidate());
        drive.capacity = Some((50, 100));
        assert!(drive.google_drive_candidate());
        assert!(!drive.contains_cloud_path(&drive.path));
        drive.network = true;
        assert!(!drive.google_drive_candidate());
        drive.network = false;
        drive.path = r"G:\".into();
        assert!(!drive.google_drive_candidate());
        drive.label = "バックアップ (G:)".into();
        assert!(!drive.google_drive_candidate());
    }
}
