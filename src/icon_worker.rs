//! GPUI 用の受信処理。UI スレッドに届くまでは非乗算の RGBA を保つ。
#[path = "overlay/worker.rs"]
mod worker;
pub(crate) use worker::{ARG, ByState, Strip, serve};
use worker::{ICON_SIZE, ICON_STEP};
pub type Process = worker::Process<image::RgbaImage>;
pub const SIZE: f32 = ICON_SIZE as f32 / 2.;
pub const STEP: f32 = ICON_STEP as f32 / 2.;

impl worker::Surface for image::RgbaImage {
    fn convert(bitmap: Self) -> Self {
        bitmap
    }
    fn join_icons(sync: Option<&Self>, sync_last: bool, custom: &[Self]) -> Self {
        let count = custom.len() + usize::from(sync.is_some());
        let mut strip = Self::new(
            ((count - 1) * ICON_STEP + ICON_SIZE) as u32,
            ICON_SIZE as u32,
        );
        let mut place = |index: usize, image: &Self| {
            image::imageops::replace(&mut strip, image, (index * ICON_STEP) as i64, 0);
        };
        if let Some(sync) = sync {
            place(if sync_last { count - 1 } else { 0 }, sync);
        }
        let start = usize::from(sync.is_some() && !sync_last);
        for (index, icon) in custom.iter().enumerate() {
            place(index + start, icon);
        }
        strip
    }
}

impl<T> Strip<T> {
    pub fn map<U>(self, convert: impl FnOnce(T) -> U) -> Strip<U> {
        Strip {
            image: convert(self.image),
            count: self.count,
            labels: self.labels,
            sync_last: self.sync_last,
            includes_sync: self.includes_sync,
        }
    }
    pub fn width(&self) -> f32 {
        (self.count + usize::from(self.includes_sync) - 1) as f32 * STEP + SIZE
    }
    pub fn fits(&self, width: f32, shared: bool) -> bool {
        self.width() + if shared { STEP } else { 0. } + 2. <= width
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::{Badge, Badges, Status};
    use std::{io, sync::Arc};

    #[test]
    fn shared_strip_uses_cached_icon_and_preserves_order_and_gap() -> io::Result<()> {
        let png = |red| {
            let mut bytes = io::Cursor::new(Vec::new());
            image::RgbaImage::from_pixel(16, 16, image::Rgba([red, 0, 0, 255]))
                .write_to(&mut bytes, image::ImageFormat::Png)
                .unwrap();
            Arc::<[u8]>::from(bytes.into_inner())
        };
        let mut data = Vec::new();
        // OS や OneDrive の登録状態に依存せず、初回だけ同期 PNG を送る通信を再現する。
        worker::send_strip(
            &mut data,
            Some(&png(128)),
            &Badges::default(),
            |_| unreachable!(),
        )?;
        let badges = Badges {
            sync_last: true,
            items: vec![Badge {
                reference: "shared".into(),
                label: "共有".into(),
            }],
        };
        worker::send_strip(&mut data, None, &badges, |id| {
            assert_eq!(id, "shared");
            Some(png(255))
        })?;
        let mut images = Default::default();
        let mut input = data.as_slice();
        let (sync, alone) =
            worker::receive_strip::<image::RgbaImage>(&mut input, Status(2), &mut images)?;
        let (again, shared) = worker::receive_strip(&mut input, Status(130), &mut images)?;
        assert!(input.is_empty() && alone.is_none());
        assert!(Arc::ptr_eq(&sync.unwrap(), &again.unwrap()));
        let strip = shared.unwrap();
        assert_eq!(strip.width(), 34.);
        assert!(strip.fits(54., true));
        assert!(!strip.fits(53., true));
        assert_eq!(strip.image.dimensions(), (68, 32));
        assert_eq!(strip.image.get_pixel(0, 0)[0], 255);
        assert_eq!(strip.image.get_pixel(32, 0)[3], 0);
        assert_eq!(strip.image.get_pixel(36, 0)[0], 128);
        Ok(())
    }
}
