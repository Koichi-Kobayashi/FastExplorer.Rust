use std::path::Path;
use windows::Win32::{Foundation::GENERIC_READ, Graphics::Imaging::*, System::Com::*};
// Windows標準の画像コーデックで先頭フレームを取得。UIに送る画像の長辺は最大800ピクセル。
/// プレビューと背景で同じデコーダーを使う。元の寸法は背景の等倍配置に必要。
pub fn decode(path: &Path, limit: u32) -> windows::core::Result<(image::RgbaImage, [u32; 2])> {
    use windows::core::PCWSTR;
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    let name = fast_explorer::entries::wide(path.as_os_str());
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _com = Apartment;
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let decoder = factory.CreateDecoderFromFilename(
            PCWSTR(name.as_ptr()),
            None,
            GENERIC_READ,
            WICDecodeMetadataCacheOnDemand,
        )?;
        let frame = decoder.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 100_000_000 {
            return Err(windows::core::Error::new(
                windows::Win32::Foundation::E_INVALIDARG,
                "画像サイズが範囲外です",
            ));
        }
        let original = [w, h];
        let limit = limit.clamp(1, 2048);
        let scale = f64::from(limit) / f64::from(w.max(h).max(limit));
        let shrink = |v: u32| ((f64::from(v) * scale).round() as u32).clamp(1, limit);
        let (w, h) = (shrink(w), shrink(h));
        let resized = factory.CreateBitmapScaler()?;
        resized.Initialize(&frame, w, h, WICBitmapInterpolationModeFant)?;
        let pixels = WICConvertBitmapSource(&GUID_WICPixelFormat32bppRGBA, &resized)?;
        let mut image = image::RgbaImage::new(w, h);
        pixels.CopyPixels(std::ptr::null(), 4 * w, image.as_mut())?;
        Ok((image, original))
    }
}
