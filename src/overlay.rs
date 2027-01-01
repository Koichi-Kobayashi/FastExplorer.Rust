//! 表示中の行だけ、実際のファイルに対応するアイコンとバッジを後から取得する。
//! 拡張機能を読み込むのは子プロセスだけ。応答不能時にも通常アイコンで操作を続けられる。
use crate::{
    app::{Message, Tab},
    cloud::{self, Badges, Status},
    worker::{Task, Workers},
};
use eframe::egui;
use fast_explorer::{icons::overlays::Reader, navigation::Generation};
use std::{
    collections::HashMap,
    ffi::OsString,
    io::{self, Read, Write},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

pub const ARG: &str = "--shell-icon-worker";

fn read_number(input: &mut impl Read) -> io::Result<usize> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes) as usize)
}

fn send_blob(out: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
    out.write_all(&(bytes.len() as u32).to_le_bytes())?;
    out.write_all(bytes)
}

fn receive_blob(input: &mut impl Read, limit: usize) -> io::Result<Vec<u8>> {
    let n = read_number(input)?;
    if n > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; n];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

// 下位6ビットは追加バッジ数 (0～32)。同期画像は状態ごとに初回の応答だけに含める。
const SYNC_IMAGE: u8 = 0x80;
const SYNC_LAST: u8 = 0x40;

// 下位7ビットが既知の状態コード (1～10) の場合だけ添字に使う。
type ByState<T> = [T; 11];

#[derive(Default)]
enum Delivery {
    #[default]
    New,
    Retry(Instant),
    Sent,
}

impl Delivery {
    fn take(&mut self, load: impl FnOnce() -> Option<Arc<[u8]>>) -> Option<Arc<[u8]>> {
        match self {
            Self::Sent => return None,
            Self::Retry(at) if Instant::now() < *at => return None,
            _ => {}
        }
        let icon = load().filter(|png| (1..=65536).contains(&png.len()));
        *self = if icon.is_some() {
            Self::Sent
        } else {
            // 失敗した場合だけ、子プロセスのリソースキャッシュが切れてから再試行する。
            Self::Retry(Instant::now() + Duration::from_secs(60))
        };
        icon
    }
}

fn send_status(
    output: &mut impl Write,
    delivery: &mut ByState<Delivery>,
    status: Status,
    badges: &Badges,
    mut lookup: impl FnMut(&str) -> Option<Arc<[u8]>>,
) -> io::Result<()> {
    let mut sync = None;
    if let Some(code) = status.sync_code() {
        let slot = &mut delivery[code];
        sync = slot.take(|| lookup(&cloud::sync_reference(code as u32)?));
        if !matches!(slot, Delivery::Sent) {
            // 「同期対象外」など、標準画像がなく、追加バッジ自体が同期状態を示す場合がある。
            // 従来どおり代替記号だけにして、同じ状態を二重に表示しない。
            return output.write_all(&[0]);
        }
    }
    send_strip(output, sync.as_deref(), badges, lookup)
}

fn send_strip(
    output: &mut impl Write,
    sync: Option<&[u8]>,
    badges: &Badges,
    mut lookup: impl FnMut(&str) -> Option<Arc<[u8]>>,
) -> io::Result<()> {
    // 追加アイコン列は1つでも欠けたら送らない。同期画像は独立して利用できる。
    let icons = badges
        .items
        .iter()
        .map(|badge| lookup(&badge.reference).filter(|img| (1..=65536).contains(&img.len())))
        .collect::<Option<Vec<_>>>()
        .filter(|images| images.len() <= 32)
        .unwrap_or_default();
    let mut header = icons.len() as u8;
    if badges.sync_last && !icons.is_empty() {
        header |= SYNC_LAST;
    }
    if sync.is_some() {
        header |= SYNC_IMAGE;
    }
    output.write_all(&[header])?;
    if let Some(image) = sync {
        send_blob(output, image)?;
    }
    if icons.is_empty() {
        return Ok(());
    }
    let labels = badges
        .items
        .iter()
        .map(|b| b.label.as_str())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let text = labels.chars().take(4096).collect::<String>();
    send_blob(output, text.as_bytes())?;
    for image in icons {
        send_blob(output, &image)?;
    }
    Ok(())
}

pub fn serve() -> io::Result<()> {
    // 拡張の初期化や問い合わせが停止した場合に備える。無通信時もプロセスを残し続けない。
    let (sender, watchdog) = mpsc::channel::<u64>();
    std::thread::spawn(move || {
        let mut seconds = 8;
        loop {
            match watchdog.recv_timeout(Duration::from_secs(seconds)) {
                Ok(timeout) => seconds = timeout,
                Err(mpsc::RecvTimeoutError::Timeout) => std::process::exit(2),
                Err(_) => break,
            }
        }
    });
    let mut reader = Reader::new().map_err(io::Error::other)?;
    let mut delivery: ByState<Delivery> = Default::default();
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    loop {
        let _ = sender.send(30);
        let mut flags = [0u8];
        input.read_exact(&mut flags)?;
        let bytes = receive_blob(&mut input, 65536)?;
        if !bytes.len().is_multiple_of(2) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let name = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|n| u16::from_le_bytes(*n))
            .collect::<Vec<_>>();
        if name.contains(&0) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let path = PathBuf::from(OsString::from_wide(&name));
        let _ = sender.send(4);
        let (status, badges) = if flags[0] & 1 != 0 && path.is_absolute() {
            Status::read(&path)
        } else {
            Default::default()
        };
        output.write_all(&[status.0])?;
        if let Some(picture) = reader.get(&path, flags[0] & 2 != 0) {
            output.write_all(&[u8::from(picture.shell_overlay)])?;
            send_blob(&mut output, &picture.base)?;
            send_blob(&mut output, picture.badge.as_deref().unwrap_or_default())?;
        } else {
            output.write_all(&[0; 9])?;
        }
        if flags[0] & 1 != 0 {
            send_status(&mut output, &mut delivery, status, &badges, |reference| {
                reader.resource(reference)
            })?;
        }
        output.flush()?;
    }
}

struct Process {
    child: Child,
    input: ChildStdin,
    output: ChildStdout,
    sync_images: ByState<Option<Arc<egui::ColorImage>>>,
}

impl Process {
    fn start() -> io::Result<Self> {
        let mut child = Command::new(std::env::current_exe()?)
            .arg(ARG)
            .creation_flags(0x08000000) // CREATE_NO_WINDOW
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        if let Some(log) = std::env::var_os("FAST_EXPLORER_METRICS")
            && let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log)
        {
            let _ = writeln!(file, "icon_worker,{}", child.id());
        }
        let input = child.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
        let output = child.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?;
        Ok(Self {
            child,
            input,
            output,
            sync_images: Default::default(),
        })
    }

    fn fetch(&mut self, path: &Path, cloud: bool, large: bool) -> io::Result<Decoded> {
        let bytes = path
            .as_os_str()
            .encode_wide()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>();
        self.input
            .write_all(&[u8::from(cloud) | (u8::from(large) << 1)])?;
        send_blob(&mut self.input, &bytes)?;
        self.input.flush()?;
        let mut flags = [0; 2];
        self.output.read_exact(&mut flags)?;
        let base = receive_blob(&mut self.output, 65536)?;
        let badge = receive_blob(&mut self.output, 65536)?;
        let status = Status(flags[0]);
        let (sync, strip) = if cloud {
            receive_strip(&mut self.output, status, &mut self.sync_images)?
        } else {
            (None, None)
        };
        Ok((composite(&base, &badge), status, sync, strip))
    }
}

fn composite(base: &[u8], badge: &[u8]) -> Option<egui::ColorImage> {
    let decode = |bytes: &[u8]| {
        image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
            .ok()
            .map(|i| i.to_rgba8())
    };
    let mut bitmap = decode(base)?;
    if let Some(badge) = decode(badge) {
        // オーバーレイは余白込みの透過画像。元のアイコンと同じキャンバスに重ねる。
        let badge = image::imageops::resize(
            &badge,
            bitmap.width(),
            bitmap.height(),
            image::imageops::FilterType::Triangle,
        );
        image::imageops::overlay(&mut bitmap, &badge, 0, 0);
    }
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [bitmap.width() as usize, bitmap.height() as usize],
        &bitmap,
    ))
}

pub struct Strip<T> {
    pub image: T,
    /// 同期画像を除いた追加バッジの数。
    pub count: usize,
    pub labels: String,
    pub sync_last: bool,
    pub includes_sync: bool,
}

// 32pxの元画像を16ポイントで表示し、隣の画像との間には2ポイントを空ける。
pub const ICON_SIZE: usize = 32;
pub const ICON_STEP: usize = ICON_SIZE + 4;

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

type Decoded = (
    Option<egui::ColorImage>,
    Status,
    Option<Arc<egui::ColorImage>>,
    Option<Strip<egui::ColorImage>>,
);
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

fn read_icon(input: &mut impl Read) -> io::Result<egui::ColorImage> {
    let bytes = receive_blob(input, 65536)?;
    let mut reader =
        image::ImageReader::with_format(io::Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(64);
    limits.max_image_height = Some(64);
    reader.limits(limits);
    let icon = reader.decode().map_err(|_| io::ErrorKind::InvalidData)?;
    let side = ICON_SIZE as u32;
    let rgba = if icon.width() == side && icon.height() == side {
        icon.into_rgba8()
    } else {
        icon.resize_exact(side, side, image::imageops::FilterType::Triangle)
            .into_rgba8()
    };
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [ICON_SIZE; 2],
        &rgba,
    ))
}

type CloudImages = (
    Option<Arc<egui::ColorImage>>,
    Option<Strip<egui::ColorImage>>,
);

fn receive_strip(
    input: &mut impl Read,
    state: Status,
    images: &mut ByState<Option<Arc<egui::ColorImage>>>,
) -> io::Result<CloudImages> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let mut byte = [0u8; 1];
    input.read_exact(&mut byte)?;
    let count = usize::from(byte[0] & !(SYNC_IMAGE | SYNC_LAST));
    let sync_last = byte[0] & SYNC_LAST != 0;
    if count > 32 || (count == 0 && sync_last) {
        return Err(invalid());
    }
    if byte[0] & SYNC_IMAGE != 0 {
        let code = state.sync_code().ok_or_else(invalid)?;
        images[code] = Some(Arc::new(read_icon(input)?));
    }
    // 最初の行がスクロールで破棄されても、次の行から同じ画像を登録できるようにする。
    let sync = state.sync_code().and_then(|code| images[code].clone());
    if count == 0 {
        return Ok((sync, None));
    }
    let labels = String::from_utf8(receive_blob(input, 16384)?).map_err(|_| invalid())?;
    // 共有行でも描画命令は1回。幅の狭い列用には単独の同期画像も残す。
    let includes_sync = sync.is_some();
    let image = if count == 1 && !includes_sync {
        read_icon(input)?
    } else {
        let custom = (0..count)
            .map(|_| read_icon(input))
            .collect::<io::Result<Vec<_>>>()?;
        join_icons(sync.as_deref(), sync_last, &custom)
    };
    Ok((
        sync,
        Some(Strip {
            image,
            includes_sync,
            count,
            labels,
            sync_last,
        }),
    ))
}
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
        let result = composite(&base, &badge).unwrap();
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
        let (first, alone) = receive_strip(&mut input, Status(2), &mut images)?;
        let (again, shared) = receive_strip(&mut input, Status(130), &mut images)?;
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
        let (sync, strip) = receive_strip(&mut data.as_slice(), Status(2), &mut images)?;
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
        let (again, partial) = receive_strip(&mut data.as_slice(), Status(130), &mut images)?;
        assert!(partial.is_none());
        assert!(Arc::ptr_eq(&sync.unwrap(), &again.unwrap()));
        assert!(
            receive_strip(&mut [0].as_slice(), Status(3), &mut images)?
                .0
                .is_none()
        );
        for byte in [33, SYNC_LAST, SYNC_IMAGE] {
            assert!(receive_strip(&mut [byte].as_slice(), Status(0), &mut images).is_err());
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
