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
        let status = if flags[0] & 1 != 0 && path.is_absolute() {
            Status::read(&path)
        } else {
            Status::default()
        };
        output.write_all(&[status.0])?;
        if let Some(picture) = reader.get(&path, flags[0] & 2 != 0) {
            output.write_all(&[u8::from(picture.shell_overlay)])?;
            send_blob(&mut output, &picture.base)?;
            send_blob(&mut output, picture.badge.as_deref().unwrap_or_default())?;
        } else {
            output.write_all(&[0; 9])?;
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

    fn fetch(
        &mut self,
        path: &Path,
        cloud: bool,
        large: bool,
    ) -> io::Result<(Option<egui::ColorImage>, Status)> {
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
        Ok((composite(&base, &badge), Status(flags[0])))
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

pub type Pictures = Vec<(usize, Option<egui::ColorImage>, Status)>;
// 拡張機能がある1件で落ちても、同じ行を繰り返し問い合わせない。
// 成功済みの画像を残し、その1件だけ通常アイコンに戻して次のバッチへ進む。
fn fetch_rows(
    paths: Vec<(usize, PathBuf)>,
    task: &Task,
    pictures: &mut Pictures,
    mut fetch: impl FnMut(&Path) -> io::Result<(Option<egui::ColorImage>, Status)>,
) -> bool {
    for (idx, path) in paths {
        if task.is_cancelled() {
            break;
        }
        match fetch(&path) {
            Ok((bitmap, status)) => pictures.push((idx, bitmap, status)),
            Err(_) => {
                pictures.push((idx, None, Status::default()));
                return false;
            }
        }
    }
    true
}

#[derive(Default)]
pub struct Cache {
    source: Option<(u64, Generation, bool, bool)>,
    items: HashMap<usize, (Option<egui::TextureHandle>, Status)>,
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

    pub fn status(&self, tab: &Tab, index: usize) -> Status {
        if self.source == Some((tab.id, tab.request, true, tab.mode.large_shell_icon())) {
            return self
                .items
                .get(&index)
                .map(|item| item.1)
                .unwrap_or_default();
        }
        Status::default()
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
        for (idx, image, status) in pictures {
            let texture = image.as_ref().map(|img| {
                ctx.load_texture("shell-item", img.clone(), egui::TextureOptions::LINEAR)
            });
            self.items.insert(*idx, (texture, *status));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
            Ok((None, Status(3)))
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
            (None, Status(1))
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
            &vec![(7, None, Status(7))],
            true,
            &egui::Context::default(),
        );
        assert!(cache.items.is_empty());
        cache.receive(
            1,
            &vec![(7, None, Status(1))],
            true,
            &egui::Context::default(),
        );
        assert_eq!(cache.items[&7].1.0, 1);
        assert!(cache.items.contains_key(&7));
    }
}
