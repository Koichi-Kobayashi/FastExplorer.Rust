//! 同期プロバイダーの表示値とCloud Files API。呼び出しはアイコン用の子プロセスに限定する。
use std::{
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::Path,
};
use windows::{
    Win32::{
        Foundation::{HANDLE, PROPERTYKEY},
        Storage::{CloudFilters::*, EnhancedStorage::*, FileSystem::*},
        System::{
            Com::StructuredStorage::PROPVARIANT,
            Variant::{VT_BLOB, VT_LPWSTR, VT_UI4},
        },
        UI::Shell::{IShellItem2, PropertiesSystem::*},
    },
    core::{BSTR, Interface, PCWSTR, w},
};

pub(super) fn number(value: &PROPVARIANT) -> Option<u32> {
    if value.vt() != VT_UI4 {
        return None;
    }
    u32::try_from(value).ok()
}

// UIStatus の中身はプロバイダーによって異なる。独自にバイナリを解釈せず、
// Windowsのプロパティストアで読み書きした結果が元と完全に一致する場合だけ使う。
fn store(value: &PROPVARIANT) -> Option<IPropertyStore> {
    if value.vt() != VT_BLOB {
        return None;
    }
    unsafe {
        // 型を確認済みのPROPVARIANTが呼び出し中ずっとデータを所有する。
        let blob = &value.Anonymous.Anonymous.Anonymous.blob;
        if blob.pBlobData.is_null() || !(1..=1_048_576).contains(&blob.cbSize) {
            return None;
        }
        let mut ptr = std::ptr::null_mut();
        PSCreateMemoryPropertyStore(&IPropertyStore::IID, &mut ptr).ok()?;
        if ptr.is_null() {
            return None;
        }
        let store = IPropertyStore::from_raw(ptr);
        let persist: IPersistSerializedPropStorage2 = store.cast().ok()?;
        persist
            .SetPropertyStorage(
                PCUSERIALIZEDPROPSTORAGE(blob.pBlobData as isize),
                blob.cbSize,
            )
            .ok()?;
        let mut copy = vec![0u8; blob.cbSize as usize];
        let mut n = 0;
        persist
            .GetPropertyStorageBuffer(copy.as_mut_ptr().cast(), blob.cbSize, &mut n)
            .ok()?;
        if n != blob.cbSize
            || store.GetCount().ok()? > 128
            || copy != std::slice::from_raw_parts(blob.pBlobData, copy.len())
        {
            return None;
        }
        Some(store)
    }
}

fn key(name: PCWSTR) -> Option<PROPERTYKEY> {
    let mut key = PROPERTYKEY::default();
    unsafe { PSGetPropertyKeyFromName(name, &mut key).ok()? };
    Some(key)
}

fn validate(order: &str, flags: u32, state: u32) -> Option<u32> {
    if flags == 3
        && (1..=10).contains(&state)
        && matches!(
            order,
            "prop:System.StorageProviderState;System.StorageProviderCustomStates"
                | "prop:System.StorageProviderCustomStates;System.StorageProviderState"
        )
    {
        Some(state)
    } else {
        None
    }
}

pub(super) fn presentation(item: &IShellItem2) -> Option<u32> {
    unsafe {
        let value = item.GetProperty(&PKEY_StorageProviderUIStatus).ok()?;
        let props = store(&value)?;
        let order = props
            .GetValue(&key(w!("System.PropList.StatusIcons"))?)
            .ok()?;
        if order.vt() != VT_LPWSTR {
            return None;
        }
        let order = BSTR::try_from(&order).ok()?.to_string();
        let flag = props
            .GetValue(&key(w!("System.PropList.StatusIconsDisplayFlag"))?)
            .ok()?;
        let state = props.GetValue(&PKEY_StorageProviderState).ok()?;
        validate(&order, number(&flag)?, number(&state)?)
    }
}

// ローカルにファイルがあるだけで「同期済み」とは判定しない。
// 同期済み表示と矛盾する情報があるか、内容を取得せず属性だけで確認する。
pub(super) fn facts(path: &Path) -> Option<(bool, bool)> {
    let file = std::fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .custom_flags(
            (FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_OPEN_NO_RECALL | FILE_FLAG_BACKUP_SEMANTICS)
                .0,
        )
        .open(path)
        .ok()?;
    // 後続に可変長のFileIdentityが格納される。先頭の固定長部分だけ利用する。
    #[repr(C)]
    struct Buffer {
        info: CF_PLACEHOLDER_STANDARD_INFO,
        tail: [u8; 4096],
    }
    let mut buf = Buffer {
        info: Default::default(),
        tail: [0; 4096],
    };
    let mut len = 0;
    unsafe {
        CfGetPlaceholderInfo(
            HANDLE(file.as_raw_handle()),
            CF_PLACEHOLDER_INFO_STANDARD,
            std::ptr::from_mut(&mut buf).cast(),
            size_of::<Buffer>() as u32,
            Some(&mut len),
        )
        .ok()?;
    }
    if (len as usize) < std::mem::offset_of!(CF_PLACEHOLDER_STANDARD_INFO, FileId) {
        return None;
    }
    Some((
        buf.info.PinState == CF_PIN_STATE_PINNED,
        buf.info.InSyncState == CF_IN_SYNC_STATE_IN_SYNC,
    ))
}

#[test]
fn accepts_only_known_property_order_and_typed_state() {
    let order = "prop:System.StorageProviderState;System.StorageProviderCustomStates";
    assert_eq!(validate(order, 3, 6), Some(6));
    assert_eq!(validate(order, 2, 6), None);
    assert_eq!(validate(order, 3, 11), None);
    assert_eq!(validate("prop:other", 3, 1), None);
    assert!(store(&PROPVARIANT::default()).is_none());
    assert_eq!(number(&PROPVARIANT::from(7u32)), Some(7));
    assert_eq!(number(&PROPVARIANT::from(7i32)), None);
}
