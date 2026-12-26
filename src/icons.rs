//! Windowsからファイルの種類ごとのアイコンを取得し、画面で使えるPNGに変換する。

use crate::{
    entries::{Entry, wide},
    shell::ComApartment,
};
pub mod overlays;
use std::{ffi::OsStr, sync::Arc};
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_OUTOFMEMORY},
        Graphics::Imaging::*,
        Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL},
        System::Com::*,
        UI::{
            Shell::*,
            WindowsAndMessaging::{DestroyIcon, HICON},
        },
    },
    core::{Error, PCWSTR, Result},
};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum IconKey {
    Folder,
    Extension(String),
}

impl IconKey {
    pub fn for_entry(entry: &Entry) -> Self {
        if entry.directory {
            Self::Folder
        } else {
            Self::Extension(entry.extension().to_owned())
        }
    }
}

pub type IconBatch = Vec<(IconKey, Option<Arc<[u8]>>)>;

/// 同じ処理スレッドで複数のアイコンを取得する。中止の要求を受けたら残りの取得をやめる。
pub fn load_batch(keys: Vec<IconKey>, cancelled: impl Fn() -> bool) -> IconBatch {
    let apartment = ComApartment::initialize();
    let factory = apartment.as_ref().ok().and_then(|_| {
        // 画像変換用のWindows APIは、この処理スレッドで初期化したCOM環境で使う。
        unsafe {
            CoCreateInstance::<_, IWICImagingFactory>(
                &CLSID_WICImagingFactory,
                None,
                CLSCTX_INPROC_SERVER,
            )
            .ok()
        }
    });
    keys.into_iter()
        .take_while(|_| !cancelled())
        .map(|key| {
            let image = factory
                .as_ref()
                .and_then(|factory| load_icon(factory, &key).ok());
            (key, image)
        })
        .collect()
}

struct Icon(HICON);
impl Drop for Icon {
    fn drop(&mut self) {
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

fn load_icon(factory: &IWICImagingFactory, key: &IconKey) -> Result<Arc<[u8]>> {
    let (name, attributes) = match key {
        IconKey::Folder => ("folder".to_owned(), FILE_ATTRIBUTE_DIRECTORY),
        IconKey::Extension(suffix) if suffix.is_empty() => {
            ("file".to_owned(), FILE_ATTRIBUTE_NORMAL)
        }
        IconKey::Extension(suffix) => (format!("file.{suffix}"), FILE_ATTRIBUTE_NORMAL),
    };
    let name = wide(OsStr::new(&name));
    let mut info = SHFILEINFOW::default();
    // USEFILEATTRIBUTESを指定し、実ファイルを開かずに拡張子や属性からアイコンを取得する。
    unsafe {
        let result = SHGetFileInfoW(
            PCWSTR(name.as_ptr()),
            attributes,
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_SMALLICON | SHGFI_USEFILEATTRIBUTES,
        );
        if result == 0 || info.hIcon.is_invalid() {
            return Err(Error::from_hresult(E_FAIL));
        }
        encode_icon(factory, Icon(info.hIcon))
    }
}

fn encode_icon(factory: &IWICImagingFactory, icon: Icon) -> Result<Arc<[u8]>> {
    // WICが読み終えるまでIconを保持し、戻る際にDropで必ず解放する。
    unsafe {
        let source = factory.CreateBitmapFromHICON(icon.0)?;
        let stream = SHCreateMemStream(None).ok_or_else(|| Error::from_hresult(E_OUTOFMEMORY))?;
        let encoder = factory.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        let mut options = None;
        encoder.CreateNewFrame(&mut frame, &mut options)?;
        let frame = frame.ok_or_else(|| Error::from_hresult(E_FAIL))?;
        frame.Initialize(options.as_ref())?;
        frame.WriteSource(&source, std::ptr::null())?;
        frame.Commit()?;
        encoder.Commit()?;
        let mut length = 0;
        stream.Seek(0, STREAM_SEEK_END, Some(&mut length))?;
        if length == 0 || length > 65_536 {
            return Err(Error::from_hresult(E_FAIL));
        }
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut bytes = vec![0u8; length as usize];
        let mut read = 0;
        stream
            .Read(bytes.as_mut_ptr().cast(), length as u32, Some(&mut read))
            .ok()?;
        if u64::from(read) != length {
            return Err(Error::from_hresult(E_FAIL));
        }
        Ok(bytes.into())
    }
}
