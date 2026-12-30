//! 通常の回帰試験はWPF版のPresentationChecksと同様、Windowsのメモリ上の
//! プロパティストアで行う。実アカウントの確認は指定された1件だけに限定する。
use super::*;
use crate::cloud::Status;
use windows::{
    Win32::System::{
        Com::{
            COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize,
            StructuredStorage::{
                InitPropVariantFromBuffer, InitPropVariantFromStringVector, PVCHF_DEFAULT,
                PropVariantChangeType,
            },
        },
        SystemServices::{IO_REPARSE_TAG_CLOUD, IO_REPARSE_TAG_CLOUD_MASK},
    },
    core::{HSTRING, Result},
};

struct Apartment;
impl Apartment {
    fn new() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

// Windows自身に入れ子のストアを書き出させる。画像や実ファイルは読み込まない。
fn serialize(entries: &[(PCWSTR, PROPVARIANT)]) -> Result<Vec<u8>> {
    unsafe {
        let mut ptr = std::ptr::null_mut();
        PSCreateMemoryPropertyStore(&IPropertyStore::IID, &mut ptr)?;
        assert!(!ptr.is_null());
        let props = IPropertyStore::from_raw(ptr);
        for (name, data) in entries {
            props.SetValue(&key(*name).unwrap(), data)?;
        }
        let persist: IPersistSerializedPropStorage2 = props.cast()?;
        let len = persist.GetPropertyStorageSize()?;
        let mut bytes = vec![0; len as usize];
        let mut written = 0;
        persist.GetPropertyStorageBuffer(bytes.as_mut_ptr().cast(), len, &mut written)?;
        bytes.truncate(written as usize);
        Ok(bytes)
    }
}

#[test]
fn windows_nested_store_preserves_badges_order_and_labels() -> Result<()> {
    let _com = Apartment::new()?;
    let strings = |a, b| unsafe { InitPropVariantFromStringVector(Some(&[a, b])) };
    let nested = serialize(&[
        (
            w!("System.ItemCustomState.StateList"),
            strings(w!("a"), w!("b"))?,
        ),
        (
            w!("System.ItemCustomState.Values"),
            strings(w!("共有中"), w!("組織"))?,
        ),
        (
            w!("System.ItemCustomState.IconReferences"),
            strings(w!("a.ico"), w!("b.ico"))?,
        ),
    ])?;
    for (order, last) in [
        (
            "prop:System.StorageProviderState;System.StorageProviderCustomStates",
            false,
        ),
        (
            "prop:System.StorageProviderCustomStates;System.StorageProviderState",
            true,
        ),
    ] {
        let mut text = PROPVARIANT::default();
        unsafe {
            PropVariantChangeType(
                &mut text,
                &PROPVARIANT::from(order),
                PVCHF_DEFAULT,
                VT_LPWSTR,
            )?
        };
        let outer = serialize(&[
            (w!("System.PropList.StatusIcons"), text),
            (w!("System.PropList.StatusIconsDisplayFlag"), 3u32.into()),
            (w!("System.StorageProviderState"), 2u32.into()),
            (w!("System.StorageProviderCustomStates"), unsafe {
                InitPropVariantFromBuffer(nested.as_ptr().cast(), nested.len() as u32)?
            }),
        ])?;
        let props = unsafe { decode_store(outer.as_ptr(), outer.len() as u32) }.unwrap();
        let (state, badges) = read_presentation(&props).unwrap();
        assert_eq!((state, badges.sync_last, badges.items.len()), (2, last, 2));
        assert_eq!(badges.items[0].label, "共有中");
        assert_eq!(badges.items[1].reference, "b.ico");
    }
    Ok(())
}

fn local_name(name: &str) -> bool {
    name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && name[1..].starts_with(":\\")
        && name[3..]
            .split('\\')
            .all(|part| fast_explorer::shell::validate_name(part).is_ok())
}

#[test]
fn live_probe_rejects_shell_names_and_paths_outside_local_syntax() {
    assert!(local_name(r"C:\OneDrive\資料.txt"));
    for name in [
        r"\\host\share",
        r"\\?\C:\a",
        r"C:\folder\..\file",
        r"C:\file:stream",
        r"C:\dir\*.txt",
        r"C:\dir\nul",
        r"shell:Downloads",
        r"C:\",
        "資料",
    ] {
        assert!(!local_name(name));
    }
}

// フォルダー一覧の探索はしない。親に接続先を変えるリンクがある場合も中止する。
fn local_placeholder(path: &Path) -> Option<Vec<std::fs::File>> {
    let mut parts: Vec<_> = path.ancestors().collect();
    let root = HSTRING::from(parts.pop()?.as_os_str());
    if unsafe { GetDriveTypeW(&root) } != 3 {
        return None;
    }
    let mut handles = Vec::new();
    for part in parts.into_iter().rev() {
        let file = std::fs::OpenOptions::new()
            .access_mode(FILE_READ_ATTRIBUTES.0)
            .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
            .custom_flags(
                (FILE_FLAG_OPEN_REPARSE_POINT
                    | FILE_FLAG_OPEN_NO_RECALL
                    | FILE_FLAG_BACKUP_SEMANTICS)
                    .0,
            )
            .open(part)
            .ok()?;
        let mut tag = FILE_ATTRIBUTE_TAG_INFO::default();
        unsafe {
            GetFileInformationByHandleEx(
                HANDLE(file.as_raw_handle()),
                FileAttributeTagInfo,
                std::ptr::from_mut(&mut tag).cast(),
                size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32,
            )
            .ok()?;
        }
        if (part == path || tag.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0)
            && (tag.ReparseTag & !IO_REPARSE_TAG_CLOUD_MASK) != IO_REPARSE_TAG_CLOUD
        {
            return None;
        }
        handles.push(file);
    }
    Some(handles)
}

#[test]
#[ignore = "指定したOneDrive検証項目のキャッシュ済み状態と追加バッジ数のみ照合する"]
fn windows_cached_status_and_badges() -> Result<()> {
    let name = std::env::var("FAST_EXPLORER_CLOUD_PROBE").expect("検証項目を1件指定してください");
    let expected = std::env::var("FAST_EXPLORER_CLOUD_EXPECTED")
        .expect("状態番号,追加バッジ数を指定してください");
    let (state, count) = expected.split_once(',').expect("例 2,1");
    let state: u32 = state.parse().unwrap();
    let count: usize = count.parse().unwrap();
    assert!((1..=10).contains(&state) && count <= 32 && local_name(&name));
    let path = Path::new(&name);
    let _handles = local_placeholder(path).expect("ローカルのクラウド項目を確認できません");
    let _com = Apartment::new()?;
    // キャッシュ以外への再問い合わせ、アイコン参照先の読み込み、ファイル内容の取得は行わない。
    let props: IPropertyStore = unsafe {
        SHGetPropertyStoreFromParsingName(
            &HSTRING::from(path.as_os_str()),
            None,
            GPS_FASTPROPERTIESONLY,
        )?
    };
    let raw = unsafe { props.GetValue(&PKEY_StorageProviderState)? };
    let ui = unsafe { props.GetValue(&PKEY_StorageProviderUIStatus)? };
    let (display, badges) = store(&ui)
        .and_then(|p| read_presentation(&p))
        .expect("キャッシュに検証可能な表示情報がありません");
    let status = Status::from_shell(number(&raw), false).checked(facts(path));
    assert_eq!(u32::from(status.0), state);
    assert_eq!((display, badges.items.len()), (state, count));
    eprintln!(
        "PASS 状態 {state}、追加バッジ {count} 件、同期画像が末尾 {}",
        badges.sync_last
    );
    Ok(())
}
