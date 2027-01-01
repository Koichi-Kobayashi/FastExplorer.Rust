//! 表示中の行だけ、実際のファイルに対応するアイコンとバッジを後から取得する。
//! 拡張機能を読み込むのは子プロセスだけ。応答不能時にも通常アイコンで操作を続けられる。
use crate::{
    app::{Message, Tab},
    cloud::Status,
    worker::{Task, Workers},
};
use eframe::egui;
use fast_explorer::navigation::Generation;
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
mod worker;
pub use worker::{ARG, ICON_SIZE, ICON_STEP, Strip, serve};
use worker::{ByState, Surface};
type Process = worker::Process<egui::ColorImage>;
type Decoded = worker::Decoded<egui::ColorImage>;

impl Surface for egui::ColorImage {
    fn convert(bitmap: image::RgbaImage) -> Self {
        Self::from_rgba_unmultiplied([bitmap.width() as usize, bitmap.height() as usize], &bitmap)
    }
    fn join_icons(
        sync: Option<&egui::ColorImage>,
        sync_last: bool,
        custom: &[egui::ColorImage],
    ) -> egui::ColorImage {
        let count = custom.len() + usize::from(sync.is_some());
        let width = (count - 1) * ICON_STEP + ICON_SIZE;
        let mut strip = egui::ColorImage::filled([width, ICON_SIZE], egui::Color32::TRANSPARENT);
        let mut place = |index: usize, icon: &egui::ColorImage| {
            let x = index * ICON_STEP;
            for (row, pixels) in strip
                .pixels_mut()
                .chunks_exact_mut(width)
                .zip(icon.pixels().as_chunks::<ICON_SIZE>().0)
            {
                row[x..x + ICON_SIZE].copy_from_slice(pixels);
            }
        };
        if let Some(sync) = sync {
            place(if sync_last { count - 1 } else { 0 }, sync);
        }
        let start = usize::from(sync.is_some() && !sync_last);
        for (i, icon) in custom.iter().enumerate() {
            place(start + i, icon);
        }
        strip
    }
}

type Cached = (
    Option<egui::TextureHandle>,
    Status,
    Option<Strip<egui::TextureHandle>>,
    Instant,
);
// Shell の共有・同期状態は、ファイルの属性が変わらずに更新される場合がある。
const CLOUD_REFRESH: Duration = Duration::from_secs(15);
const BATCH_SIZE: usize = 24;

fn cloud_refresh(status: Status) -> Duration {
    // 共有フラグを除いて WPF 版と同じく同期・待機中は短く、不明時も早めに再確認。
    // Shell 通知に依存しない通常の確認間隔は従来どおりにする。
    match status.0 & 127 {
        4..=6 | 10 => Duration::from_secs(2),
        0 | 124..=127 => Duration::from_secs(5),
        _ => CLOUD_REFRESH,
    }
}

pub type Pictures = Vec<(usize, Decoded)>;

// 拡張機能がある1件で落ちても、同じ行を繰り返し問い合わせない。
// 成功済みの画像を残し、その1件だけ通常アイコンに戻して次のバッチへ進む。
fn fetch_rows(
    paths: Vec<(usize, PathBuf)>,
    task: &Task,
    pictures: &mut Pictures,
    mut fetch: impl FnMut(&Path) -> io::Result<Decoded>,
) -> bool {
    for (idx, path) in paths {
        if task.is_cancelled() {
            break;
        }
        match fetch(&path) {
            Ok(row) => pictures.push((idx, row)),
            Err(_) => {
                pictures.push((idx, Default::default()));
                return false;
            }
        }
    }
    true
}

#[derive(Default)]
pub struct Cache {
    source: Option<(u64, Generation, bool, bool)>,
    items: HashMap<usize, Cached>,
    sync_icons: ByState<Option<egui::TextureHandle>>,
    process: Arc<Mutex<Option<Process>>>,
    task: Option<Task>,
    ticket: Generation,
    viewport: Option<(usize, usize, u64)>,
    changed: Option<Instant>,
    retry: Option<Instant>,
}

impl Cache {
    pub fn texture(&self, tab: &Tab, index: usize) -> Option<egui::TextureId> {
        if !matches!(self.source,Some((id,request,_,_)) if id==tab.id && request==tab.request) {
            return None;
        }
        self.items.get(&index)?.0.as_ref().map(|image| image.id())
    }

    pub fn status(
        &self,
        tab: &Tab,
        index: usize,
    ) -> (
        Status,
        Option<egui::TextureId>,
        Option<&Strip<egui::TextureHandle>>,
    ) {
        if self.source == Some((tab.id, tab.request, true, tab.mode.large_shell_icon()))
            && let Some((_, state, strip, _)) = self.items.get(&index)
        {
            let sync = state
                .sync_code()
                .and_then(|code| self.sync_icons[code].as_ref())
                .map(|image| image.id());
            return (*state, sync, strip.as_ref());
        }
        Default::default()
    }

    pub fn sync(
        &mut self,
        tab: &Tab,
        rows: std::ops::Range<usize>,
        cloud: bool,
        workers: &Workers,
    ) {
        let large = tab.mode.large_shell_icon();
        let source = Some((tab.id, tab.request, cloud, large));
        if self.source != source {
            self.source = source;
            self.items.clear();
            self.viewport = None;
        }
        let viewport = Some((rows.start, rows.end, tab.order_revision));
        if self.viewport != viewport {
            self.viewport = viewport;
            self.changed = Some(Instant::now());
            if let Some(task) = self.task.take() {
                task.cancel();
            }
            self.ticket.advance();
        }
        if tab.loading || rows.is_empty() || self.task.is_some() {
            return;
        }
        let Some(parent) = tab.history.current() else {
            return;
        };
        if let Some(delay) = self
            .retry
            .and_then(|until| until.checked_duration_since(Instant::now()))
        {
            workers.ctx().request_repaint_after(delay);
            return;
        }
        // 高速スクロール中に通過しただけの行には問い合わせない。
        if let Some(delay) = self
            .changed
            .and_then(|when| Duration::from_millis(110).checked_sub(when.elapsed()))
        {
            workers.ctx().request_repaint_after(delay);
            return;
        }
        let Some(visible) = tab.order.visible.get(rows) else {
            return;
        };
        let mut next = None;
        let file = |idx: usize| (idx, parent.join(&tab.entries[idx].name));
        let paths: Vec<_> = if cloud {
            self.cloud_rows(visible, Instant::now(), &mut next)
                .into_iter()
                .map(file)
                .collect()
        } else {
            self.uncached_rows(visible).map(file).collect()
        };
        if paths.is_empty() {
            if let Some(delay) = next {
                workers.ctx().request_repaint_after(delay);
            }
            return;
        }
        if self.items.len() + paths.len() > 512 {
            self.items.retain(|key, _| visible.contains(key));
        }
        let process = self.process.clone();
        let ticket = self.ticket.advance();
        self.task = Some(workers.submit(
            move |token| {
                let mut pictures = Vec::new();
                let mut ok = false;
                if let Ok(mut pipe) = process.lock() {
                    if token.is_cancelled() {
                        return Message::Overlay(ticket, Arc::default(), false);
                    }
                    if pipe
                        .as_mut()
                        .is_none_or(|p| !matches!(p.child.try_wait(), Ok(None)))
                    {
                        *pipe = Process::start().ok();
                    }
                    if let Some(client) = pipe.as_mut() {
                        ok = fetch_rows(paths, &token, &mut pictures, |path| {
                            client.fetch(path, cloud, large)
                        });
                    }
                    if !ok {
                        *pipe = None;
                    }
                }
                Message::Overlay(ticket, Arc::new(pictures), ok)
            },
            Message::Overlay(ticket, Arc::default(), false),
        ));
    }

    fn uncached_rows<'a>(&'a self, visible: &'a [usize]) -> impl Iterator<Item = usize> + 'a {
        visible
            .iter()
            .copied()
            .filter(|idx| !self.items.contains_key(idx))
            .take(BATCH_SIZE)
    }

    fn cloud_rows(
        &self,
        visible: &[usize],
        now: Instant,
        next: &mut Option<Duration>,
    ) -> Vec<usize> {
        let mut rows = Vec::new();
        let mut has_expired = false;
        for &idx in visible {
            if let Some(item) = self.items.get(&idx) {
                let delay =
                    cloud_refresh(item.1).saturating_sub(now.saturating_duration_since(item.3));
                if !delay.is_zero() {
                    *next = Some(next.map_or(delay, |old| old.min(delay)));
                    continue;
                }
                has_expired = true;
            }
            rows.push(idx);
        }
        if has_expired && rows.len() > 1 {
            // 先頭の同期中の行が次の取得中に再び期限切れになっても、一覧の下側を
            // 待たせ続けない。未取得、次に取得時刻の古い順。同時刻なら表示順を保つ。
            rows.sort_by_key(|idx| self.items.get(idx).map(|item| item.3));
        }
        rows.truncate(BATCH_SIZE);
        rows
    }

    pub fn receive(&mut self, ticket: u64, pictures: &Pictures, ok: bool, ctx: &egui::Context) {
        if !self.ticket.accepts(ticket) {
            return;
        }
        self.task = None;
        self.retry = (!ok).then(|| Instant::now() + Duration::from_secs(30));
        let now = Instant::now();
        for (idx, (image, status, sync, strip)) in pictures {
            if let (Some(code), Some(icon)) = (status.sync_code(), sync) {
                self.sync_icons[code].get_or_insert_with(|| {
                    ctx.load_texture("cloud-sync", Arc::clone(icon), egui::TextureOptions::LINEAR)
                });
            }
            let texture = image.as_ref().map(|img| {
                ctx.load_texture("shell-item", img.clone(), egui::TextureOptions::LINEAR)
            });
            let badges = strip.as_ref().map(|s| Strip {
                image: ctx.load_texture(
                    "cloud-badges",
                    s.image.clone(),
                    egui::TextureOptions::LINEAR,
                ),
                count: s.count,
                labels: s.labels.clone(),
                sync_last: s.sync_last,
                includes_sync: s.includes_sync,
            });
            // ワーカーとの通信が失敗した最後の行だけ取得失敗。成功した行と
            // まだ問い合わせていない行には、失敗や同期エラーを表示しない。
            let state = if !ok
                && self.source.is_some_and(|(_, _, cloud, _)| cloud)
                && pictures.last().is_some_and(|(failed, _)| failed == idx)
            {
                Status::UNAVAILABLE
            } else {
                *status
            };
            self.items.insert(*idx, (texture, state, badges, now));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cloud::{self, Badges};
    use worker::{
        Delivery, SYNC_IMAGE, SYNC_LAST, composite, receive_blob, receive_strip, send_status,
        send_strip,
    };

    #[test]
    fn transparent_overlay_preserves_shell_colors_and_applies_alpha_once() {
        let png = |pixels| {
            let image = image::RgbaImage::from_raw(2, 1, pixels).unwrap();
            let mut bytes = io::Cursor::new(Vec::new());
            image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
            bytes.into_inner()
        };
        // 透明画素に残った RGB は描画しない。半透明の色は egui への変換時にだけ乗算する。
        let base = png(vec![40, 90, 200, 128, 255, 255, 255, 0]);
        let badge = png(vec![255, 0, 0, 0, 48, 160, 230, 128]);
        let result = egui::ColorImage::convert(composite(&base, &badge).unwrap());
        assert_eq!(
            result.pixels(),
            &[
                egui::Color32::from_rgba_unmultiplied(40, 90, 200, 128),
                egui::Color32::from_rgba_unmultiplied(48, 160, 230, 128),
            ]
        );
    }

    #[test]
    fn sync_image_is_sent_once_and_failed_lookups_are_throttled() {
        let mut delivery = Delivery::default();
        assert!(delivery.take(|| None).is_none());
        assert!(delivery.take(|| panic!("再試行が早すぎます")).is_none());
        delivery = Delivery::Retry(Instant::now());
        assert!(delivery.take(|| Some(Arc::from([1]))).is_some());
        assert!(delivery.take(|| panic!("送信済みです")).is_none());
    }

    #[test]
    fn missing_shell_image_does_not_duplicate_the_excluded_status() -> io::Result<()> {
        let mut delivery = Default::default();
        let mut data = Vec::new();
        let mut badges = Badges::default();
        badges.items.push(cloud::Badge {
            reference: "excluded".into(),
            label: "同期対象外".into(),
        });
        for _ in 0..2 {
            send_status(&mut data, &mut delivery, Status(9), &badges, |id| {
                (id == "excluded").then(|| Arc::from([1]))
            })?;
        }
        assert_eq!(data, [0, 0]);
        Ok(())
    }

    #[test]
    fn single_and_shared_rows_use_the_same_sync_pixels_and_texture() -> io::Result<()> {
        let mut png = io::Cursor::new(Vec::new());
        image::RgbaImage::from_fn(32, 32, |x, y| image::Rgba([x as u8, 160, y as u8, 128]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let png = png.into_inner();
        let mut data = Vec::new();
        send_strip(
            &mut data,
            Some(&png),
            &Badges::default(),
            |_| unreachable!(),
        )?;
        let mut badges = Badges::default();
        badges.items.push(cloud::Badge {
            reference: "shared".into(),
            label: "共有中".into(),
        });
        send_strip(&mut data, None, &badges, |_| Some(Arc::from(png.clone())))?;
        let mut input = data.as_slice();
        let mut images = Default::default();
        let (first, alone) = receive_strip::<egui::ColorImage>(&mut input, Status(2), &mut images)?;
        let (again, shared) =
            receive_strip::<egui::ColorImage>(&mut input, Status(130), &mut images)?;
        assert!(input.is_empty() && alone.is_none());
        let strip = shared.as_ref().unwrap();
        assert_eq!(strip.image.resolution(), [68, 32]);
        for (row, expected) in strip
            .image
            .pixels()
            .as_chunks::<68>()
            .0
            .iter()
            .zip(first.as_ref().unwrap().pixels().as_chunks::<32>().0)
        {
            assert_eq!(&row[..32], expected);
        }

        let ctx = egui::Context::default();
        let mut cache = Cache::default();
        cache.receive(0, &vec![(1, (None, Status(2), first, alone))], true, &ctx);
        let id = cache.sync_icons[2].as_ref().unwrap().id();
        cache.receive(
            0,
            &vec![(2, (None, Status(130), again, shared))],
            true,
            &ctx,
        );
        assert_eq!(cache.sync_icons[2].as_ref().unwrap().id(), id);
        Ok(())
    }

    #[test]
    fn cloud_strip_preserves_order_and_rejects_incomplete_images() -> io::Result<()> {
        use crate::cloud::Badge;
        let badges = Badges {
            sync_last: true,
            items: vec![
                Badge {
                    reference: "first".into(),
                    label: "共有中".into(),
                },
                Badge {
                    reference: "second".into(),
                    label: String::new(),
                },
            ],
        };
        let png = |red| {
            let mut bytes = io::Cursor::new(Vec::new());
            let image = image::RgbaImage::from_pixel(32, 32, image::Rgba([red, 0, 0, 255]));
            image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
            Arc::<[u8]>::from(bytes.into_inner())
        };
        let mut data = Vec::new();
        let mut images = Default::default();
        send_strip(&mut data, Some(&png(100)), &badges, |id| {
            Some(png(if id == "first" { 255 } else { 0 }))
        })?;
        let (sync, strip) =
            receive_strip::<egui::ColorImage>(&mut data.as_slice(), Status(2), &mut images)?;
        let strip = strip.unwrap();
        assert!(strip.sync_last);
        assert_eq!(strip.labels, "共有中");
        assert!(strip.includes_sync);
        assert_eq!(strip.image.resolution(), [104, 32]);
        assert_eq!(strip.image.pixels()[0], egui::Color32::RED);
        assert_eq!(strip.image.pixels()[32], egui::Color32::TRANSPARENT);
        assert_eq!(strip.image.pixels()[36], egui::Color32::BLACK);
        assert_eq!(strip.image.pixels()[72], egui::Color32::from_rgb(100, 0, 0));
        data.clear();
        send_strip(&mut data, None, &badges, |id| {
            (id == "first").then(|| png(255))
        })?;
        assert_eq!(data, [0]);
        let (again, partial) =
            receive_strip::<egui::ColorImage>(&mut data.as_slice(), Status(130), &mut images)?;
        assert!(partial.is_none());
        assert!(Arc::ptr_eq(&sync.unwrap(), &again.unwrap()));
        assert!(
            receive_strip::<egui::ColorImage>(&mut [0].as_slice(), Status(3), &mut images)?
                .0
                .is_none()
        );
        for byte in [33, SYNC_LAST, SYNC_IMAGE] {
            assert!(
                receive_strip::<egui::ColorImage>(&mut [byte].as_slice(), Status(0), &mut images)
                    .is_err()
            );
        }
        Ok(())
    }

    #[test]
    fn visible_cloud_status_expires_without_clearing_the_displayed_badge() {
        let mut cache = Cache::default();
        let ctx = egui::Context::default();
        cache.receive(0, &vec![(7, (None, Status(3), None, None))], true, &ctx);
        let at = cache.items[&7].3;
        let mut next = None;
        assert_eq!(cache.uncached_rows(&[7]).next(), None);
        assert_eq!(next, None);
        assert!(cache.cloud_rows(&[7], at, &mut next).is_empty());
        assert_eq!(next, Some(CLOUD_REFRESH));
        assert_eq!(cache.cloud_rows(&[7], at + CLOUD_REFRESH, &mut next), [7]);
        assert_eq!(cache.items[&7].1.0, 3);
        cache.receive(0, &vec![(7, (None, Status(1), None, None))], true, &ctx);
        assert_eq!(cache.items[&7].1.0, 1);
    }

    #[test]
    fn cloud_refresh_follows_pending_and_shared_status_without_a_file_change() {
        let mut cache = Cache::default();
        let ctx = egui::Context::default();
        let codes = [1u8, 2, 3, 4, 5, 6, 10, 7, 8, 9, 0, 124, 125, 126, 127];
        let visible: Vec<_> = (0..codes.len()).collect();
        for shared in [0u8, 128] {
            let batch = codes
                .iter()
                .enumerate()
                .map(|(idx, &state)| (idx, (None, Status(state | shared), None, None)))
                .collect();
            cache.receive(0, &batch, true, &ctx);
            let at = cache.items[&0].3;
            let mut next = None;
            assert!(cache.cloud_rows(&visible, at, &mut next).is_empty());
            assert_eq!(next, Some(Duration::from_secs(2)));
            let mut next = None;
            assert_eq!(
                cache.cloud_rows(&visible, at + Duration::from_secs(2), &mut next),
                [3, 4, 5, 6]
            );
            assert_eq!(next, Some(Duration::from_secs(3)));
            assert_eq!(
                cache.cloud_rows(&visible, at + Duration::from_secs(5), &mut None),
                [3, 4, 5, 6, 10, 11, 12, 13, 14]
            );
            // 同じ一覧・同じ行で同期が完了した場合には、再び通常の間隔に戻る。
            cache.receive(
                0,
                &vec![(5, (None, Status(2 | shared), None, None))],
                true,
                &ctx,
            );
            let mut next = None;
            assert!(
                cache
                    .cloud_rows(&[5], cache.items[&5].3, &mut next)
                    .is_empty()
            );
            assert_eq!(next, Some(CLOUD_REFRESH));
        }
    }

    #[test]
    fn slow_cloud_refresh_prioritizes_unseen_then_oldest_visible_rows() {
        let mut cache = Cache::default();
        let ctx = egui::Context::default();
        let visible: Vec<_> = (0..BATCH_SIZE * 2 + 1).collect();
        let batch = (0..BATCH_SIZE * 2)
            .map(|idx| (idx, (None, Status(6), None, None)))
            .collect();
        cache.receive(0, &batch, true, &ctx);
        let at = cache.items[&0].3;
        // 先頭の24件を更新した間に2秒以上経過し、後続も期限切れになった状態。
        for idx in 0..BATCH_SIZE {
            cache.items.get_mut(&idx).unwrap().3 = at + Duration::from_secs(3);
        }
        let rows = cache.cloud_rows(&visible, at + Duration::from_secs(6), &mut None);
        assert_eq!(rows.len(), BATCH_SIZE);
        assert_eq!(rows[0], BATCH_SIZE * 2);
        assert_eq!(&rows[1..], &visible[BATCH_SIZE..BATCH_SIZE * 2 - 1]);
        assert_eq!(
            cache.uncached_rows(&visible).collect::<Vec<_>>(),
            [BATCH_SIZE * 2]
        );
    }

    #[test]
    fn worker_exit_does_not_block_the_following_rows() {
        let mut cache = Cache::default();
        let paths = |start| {
            (start..3)
                .map(|i| (i, PathBuf::from(i.to_string())))
                .collect()
        };
        let mut batch = Pictures::new();
        let ok = fetch_rows(paths(0), &Task::default(), &mut batch, |path| {
            if path == Path::new("1") {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            Ok((None, Status(3), None, None))
        });
        assert!(!ok);
        let ctx = egui::Context::default();
        cache.receive(0, &batch, ok, &ctx);
        assert!(cache.retry.is_some());
        assert_eq!(cache.items[&0].1.0, 3);
        assert_eq!(cache.items[&1].1.0, 0);
        assert!(!cache.items.contains_key(&2));
        cache.source = Some((0, Generation::default(), true, false));
        cache.receive(0, &batch, ok, &ctx);
        assert_eq!(cache.items[&0].1.0, 3);
        assert_eq!(cache.items[&1].1.0, Status::UNAVAILABLE.0);
        assert!(!cache.items.contains_key(&2));
        batch.clear();
        assert!(fetch_rows(paths(2), &Task::default(), &mut batch, |_| Ok(
            (None, Status(1), None, None)
        )));
        cache.receive(0, &batch, true, &ctx);
        assert_eq!(cache.items[&2].1.0, 1);
        assert!(cache.retry.is_none());
    }

    #[test]
    fn malformed_and_stale_icon_results_are_ignored() {
        assert!(receive_blob(&mut [255u8; 4].as_slice(), 65536).is_err());
        let mut cache = Cache::default();
        cache.ticket.advance();
        cache.receive(
            0,
            &vec![(7, (None, Status(7), None, None))],
            true,
            &egui::Context::default(),
        );
        assert!(cache.items.is_empty());
        cache.receive(
            1,
            &vec![(7, (None, Status(1), None, None))],
            true,
            &egui::Context::default(),
        );
        assert_eq!(cache.items[&7].1.0, 1);
        assert!(cache.items.contains_key(&7));
    }
}
