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
            Com::{CoTaskMemFree, StructuredStorage::PROPVARIANT},
            Variant::{VT_BLOB, VT_EMPTY, VT_LPWSTR, VT_NULL, VT_UI1, VT_UI4, VT_VECTOR},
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
        decode_store(blob.pBlobData, blob.cbSize)
    }
}

// 引数のポインターは、呼び出し中に解放されないPROPVARIANT内の連続したバイト列。
unsafe fn decode_store(data: *const u8, len: u32) -> Option<IPropertyStore> {
    if data.is_null() || !(1..=1_048_576).contains(&len) {
        return None;
    }
    unsafe {
        let mut ptr = std::ptr::null_mut();
        PSCreateMemoryPropertyStore(&IPropertyStore::IID, &mut ptr).ok()?;
        if ptr.is_null() {
            return None;
        }
        let store = IPropertyStore::from_raw(ptr);
        let persist: IPersistSerializedPropStorage2 = store.cast().ok()?;
        persist
            .SetPropertyStorage(PCUSERIALIZEDPROPSTORAGE(data as isize), len)
            .ok()?;
        let mut copy = vec![0u8; len as usize];
        let mut n = 0;
        persist
            .GetPropertyStorageBuffer(copy.as_mut_ptr().cast(), len, &mut n)
            .ok()?;
        if n != len
            || store.GetCount().ok()? > 128
            || copy != std::slice::from_raw_parts(data, copy.len())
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

fn strings(value: &PROPVARIANT, limit: usize) -> Option<Vec<String>> {
    if value.vt().0 != (VT_VECTOR.0 | VT_LPWSTR.0) {
        return None;
    }
    unsafe {
        let array = &value.Anonymous.Anonymous.Anonymous.calpwstr;
        if array.cElems == 0 {
            return Some(Vec::new());
        }
        if array.cElems > 32 || array.pElems.is_null() {
            return None;
        }
        // PROPVARIANTが所有する文字列をコピーする。要素単位の解放は不要。
        std::slice::from_raw_parts(array.pElems, array.cElems as usize)
            .iter()
            .map(|raw| {
                if raw.is_null() {
                    return None;
                }
                let value = raw.as_wide();
                (value.len() <= limit)
                    .then(|| String::from_utf16(value).ok())
                    .flatten()
            })
            .collect()
    }
}

fn custom(props: &IPropertyStore) -> Option<Vec<super::Badge>> {
    unsafe {
        let data = props
            .GetValue(&key(w!("System.StorageProviderCustomStates"))?)
            .ok()?;
        if matches!(data.vt(), VT_EMPTY | VT_NULL) {
            return Some(Vec::new());
        }
        if data.vt().0 != (VT_VECTOR.0 | VT_UI1.0) {
            return None;
        }
        let bytes = &data.Anonymous.Anonymous.Anonymous.caub;
        let nested = decode_store(bytes.pElems, bytes.cElems)?;
        let get = |name| nested.GetValue(&key(name)?).ok();
        badge_vectors(
            &get(w!("System.ItemCustomState.StateList"))?,
            &get(w!("System.ItemCustomState.Values"))?,
            &get(w!("System.ItemCustomState.IconReferences"))?,
        )
    }
}

fn badge_vectors(
    ids: &PROPVARIANT,
    values: &PROPVARIANT,
    icons: &PROPVARIANT,
) -> Option<Vec<super::Badge>> {
    // 3項目とも未設定なら追加画像なし。一部だけ欠けた場合は表示情報全体を採用しない。
    if [ids, values, icons]
        .iter()
        .all(|value| matches!(value.vt(), VT_EMPTY | VT_NULL))
    {
        return Some(Vec::new());
    }
    combine(
        strings(ids, 256)?,
        strings(values, 4096)?,
        strings(icons, 32700)?,
    )
}

fn combine(ids: Vec<String>, values: Vec<String>, icons: Vec<String>) -> Option<Vec<super::Badge>> {
    if ids.len() != values.len()
        || ids.len() != icons.len()
        || ids.len() > 32
        || ids.iter().any(String::is_empty)
        || icons
            .iter()
            .any(|s| s.trim().is_empty() || s.contains(['\r', '\n', '\0']))
    {
        return None;
    }
    Some(
        icons
            .into_iter()
            .zip(values)
            .map(|(reference, label)| super::Badge { reference, label })
            .collect(),
    )
}

pub fn sync_reference(state: u32) -> Option<String> {
    unsafe {
        let value = PROPVARIANT::from(state);
        let raw = PSGetImageReferenceForValue(&PKEY_StorageProviderState, &value).ok()?;
        if raw.is_null() {
            return None;
        }
        let result = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0.cast()));
        result
    }
}

pub(super) fn presentation(item: &IShellItem2) -> Option<(u32, super::Badges)> {
    let value = unsafe { item.GetProperty(&PKEY_StorageProviderUIStatus).ok()? };
    read_presentation(&store(&value)?)
}

fn read_presentation(props: &IPropertyStore) -> Option<(u32, super::Badges)> {
    unsafe {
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
        let state = validate(&order, number(&flag)?, number(&state)?)?;
        // 同期画像は同じ状態の全行で共有する。ここでは追加バッジと表示順だけを返す。
        let badges = super::Badges {
            // 壊れたUIStatus内の同期値は補完に使わず、独立したStorageProviderStateを優先する。
            items: custom(props)?,
            sync_last: order.starts_with("prop:System.StorageProviderCustomStates;"),
        };
        Some((state, badges))
    }
}

#[cfg(test)]
mod probe;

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
fn absent_badges_are_valid_but_incomplete_provider_data_is_not() {
    use windows::Win32::System::Com::StructuredStorage::InitPropVariantFromStringVector;
    let none = PROPVARIANT::default();
    let ids = unsafe { InitPropVariantFromStringVector(Some(&[w!("a")])).unwrap() };
    let labels = unsafe { InitPropVariantFromStringVector(Some(&[w!("共有中")])).unwrap() };
    let images = unsafe { InitPropVariantFromStringVector(Some(&[w!("a.ico")])).unwrap() };
    assert!(badge_vectors(&none, &none, &none).unwrap().is_empty());
    assert_eq!(
        badge_vectors(&ids, &labels, &images).unwrap()[0].label,
        "共有中"
    );
    assert!(badge_vectors(&ids, &none, &images).is_none());
    assert!(badge_vectors(&ids, &labels, &none).is_none());
    assert!(badge_vectors(&PROPVARIANT::from(1u32), &labels, &images).is_none());
}

#[test]
fn custom_badges_require_aligned_bounded_string_vectors() {
    use windows::Win32::System::Com::StructuredStorage::InitPropVariantFromStringVector;
    let values =
        unsafe { InitPropVariantFromStringVector(Some(&[w!("共有中"), w!("組織")])).unwrap() };
    assert_eq!(strings(&values, 4).unwrap(), ["共有中", "組織"]);
    assert!(strings(&values, 2).is_none());
    assert!(strings(&PROPVARIANT::from(7u32), 4096).is_none());
    let ids = vec!["a".into(), "b".into()];
    let labels = strings(&values, 4096).unwrap();
    let badges = combine(
        ids.clone(),
        labels.clone(),
        vec!["a.ico".into(), "b.ico".into()],
    )
    .unwrap();
    assert_eq!(badges[1].reference, "b.ico");
    assert_eq!(badges[1].label, "組織");
    assert!(combine(ids.clone(), labels.clone(), vec!["one".into()]).is_none());
    assert!(combine(ids, labels, vec!["one".into(), "bad\n".into()]).is_none());
    assert!(
        combine(
            vec!["a".into(); 33],
            vec!["v".into(); 33],
            vec!["ico".into(); 33]
        )
        .is_none()
    );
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
