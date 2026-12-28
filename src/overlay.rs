//! 表示中の行だけ、実際のファイルに対応するアイコンとバッジを後から取得する。
//! 拡張機能を読み込むのは子プロセスだけ。応答不能時にも通常アイコンで操作を続けられる。
use crate::{
    app::{Message, Tab},
    cloud::Status,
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

// 追加アイコン列は1つでも欠けたら送らない。同期状態の表示がないまま
// 独自アイコンだけが並ぶと、誤って「同期済み」と判断されるおそれがある。
fn send_strip(
    output: &mut impl Write,
    badges: &[crate::cloud::Badge],
    mut lookup: impl FnMut(&str) -> Option<Arc<[u8]>>,
) -> io::Result<()> {
    let icons = badges
        .iter()
        .map(|badge| lookup(&badge.reference))
        .collect::<Option<Vec<_>>>();
    let Some(icons) = icons.filter(|images| {
        (2..=33).contains(&images.len())
            && images.iter().all(|img| (1..=65536).contains(&img.len()))
    }) else {
        return output.write_all(&[0]);
    };
    output.write_all(&[icons.len() as u8])?;
    let labels = badges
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
            send_strip(&mut output, &badges, |reference| reader.resource(reference))?;
        }
        output.flush()?;
    }
}

struct Process {
    child: Child,
    input: ChildStdin,
    output: ChildStdout,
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
        let strip = if cloud {
            receive_strip(&mut self.output)?
        } else {
            None
        };
        Ok((composite(&base, &badge), Status(flags[0]), strip))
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
    pub count: usize,
    pub labels: String,
}

impl<T> Strip<T> {
    pub fn fits(&self, width: f32, shared: bool) -> bool {
        self.count as f32 * 16. + if shared { 22. } else { 2. } <= width
    }
}

type Decoded = (
    Option<egui::ColorImage>,
    Status,
    Option<Strip<egui::ColorImage>>,
);
type Cached = (
    Option<egui::TextureHandle>,
    Status,
    Option<Strip<egui::TextureHandle>>,
);
pub type Pictures = Vec<(usize, Decoded)>;

fn receive_strip(input: &mut impl Read) -> io::Result<Option<Strip<egui::ColorImage>>> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidData);
    let mut byte = [0u8; 1];
    input.read_exact(&mut byte)?;
    let count = usize::from(byte[0]);
    if count == 0 {
        return Ok(None);
    }
    if !(2..=33).contains(&count) {
        return Err(invalid());
    }
    let labels = String::from_utf8(receive_blob(input, 16384)?).map_err(|_| invalid())?;
    // 1行につき1枚のテクスチャを作り、GPUへの登録はUI側でまとめて行う。
    let mut strip = image::RgbaImage::new(32 * count as u32, 32);
    for i in 0..count {
        use image::ImageReader;
        let bytes = receive_blob(input, 65536)?;
        let mut reader = ImageReader::with_format(io::Cursor::new(bytes), image::ImageFormat::Png);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(64);
        limits.max_image_height = Some(64);
        reader.limits(limits);
        let icon = reader.decode().map_err(|_| invalid())?.resize_exact(
            32,
            32,
            image::imageops::FilterType::Triangle,
        );
        image::imageops::replace(&mut strip, &icon, 32 * i as i64, 0);
    }
    Ok(Some(Strip {
        image: egui::ColorImage::from_rgba_unmultiplied([32 * count, 32], &strip),
        count,
        labels,
    }))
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

    pub fn status(&self, tab: &Tab, index: usize) -> (Status, Option<&Strip<egui::TextureHandle>>) {
        if self.source == Some((tab.id, tab.request, true, tab.mode.large_shell_icon()))
            && let Some((_, state, strip)) = self.items.get(&index)
        {
            return (*state, strip.as_ref());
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
        let paths = visible
            .iter()
            .filter(|idx| !self.items.contains_key(*idx))
            .take(24)
            .map(|&idx| (idx, parent.join(&tab.entries[idx].name)))
            .collect::<Vec<_>>();
        if paths.is_empty() {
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

    pub fn receive(&mut self, ticket: u64, pictures: &Pictures, ok: bool, ctx: &egui::Context) {
        if !self.ticket.accepts(ticket) {
            return;
        }
        self.task = None;
        self.retry = (!ok).then(|| Instant::now() + Duration::from_secs(30));
        for (idx, (image, status, strip)) in pictures {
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
            });
            self.items.insert(*idx, (texture, *status, badges));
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
    fn cloud_strip_preserves_order_and_rejects_incomplete_images() -> io::Result<()> {
        use crate::cloud::Badge;
        let badges = [
            Badge {
                reference: "first".into(),
                label: "共有中".into(),
            },
            Badge {
                reference: "sync".into(),
                label: String::new(),
            },
        ];
        let png = |red| {
            let mut bytes = io::Cursor::new(Vec::new());
            let image = image::RgbaImage::from_pixel(32, 32, image::Rgba([red, 0, 0, 255]));
            image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
            Arc::<[u8]>::from(bytes.into_inner())
        };
        let mut data = Vec::new();
        send_strip(&mut data, &badges, |id| {
            Some(png(if id == "first" { 255 } else { 0 }))
        })?;
        let strip = receive_strip(&mut data.as_slice())?.unwrap();
        assert_eq!(strip.labels, "共有中");
        assert_eq!(strip.image.resolution(), [64, 32]);
        assert_eq!(strip.image.pixels()[0], egui::Color32::RED);
        assert_eq!(strip.image.pixels()[32], egui::Color32::BLACK);
        assert!(strip.fits(34., false));
        assert!(!strip.fits(34., true));
        assert!(strip.fits(54., true));
        data.clear();
        send_strip(&mut data, &badges, |id| (id == "first").then(|| png(255)))?;
        assert!(receive_strip(&mut data.as_slice())?.is_none());
        assert!(receive_strip(&mut [34u8].as_slice()).is_err());
        Ok(())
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
            Ok((None, Status(3), None))
        });
        assert!(!ok);
        let ctx = egui::Context::default();
        cache.receive(0, &batch, ok, &ctx);
        assert!(cache.retry.is_some());
        assert_eq!(cache.items[&0].1.0, 3);
        assert_eq!(cache.items[&1].1.0, 0);
        assert!(!cache.items.contains_key(&2));
        batch.clear();
        assert!(fetch_rows(paths(2), &Task::default(), &mut batch, |_| Ok(
            (None, Status(1), None)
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
            &vec![(7, (None, Status(7), None))],
            true,
            &egui::Context::default(),
        );
        assert!(cache.items.is_empty());
        cache.receive(
            1,
            &vec![(7, (None, Status(1), None))],
            true,
            &egui::Context::default(),
        );
        assert_eq!(cache.items[&7].1.0, 1);
        assert!(cache.items.contains_key(&7));
    }
}
