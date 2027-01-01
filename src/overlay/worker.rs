//! Shell 拡張を隔離する子プロセスと通信形式を両 UI で共有する。
use crate::cloud::{self, Badges, Status};
use fast_explorer::icons::overlays::Reader;
use std::{
    ffi::OsString,
    io::{self, Read, Write},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{Arc, mpsc},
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

pub(super) fn receive_blob(input: &mut impl Read, limit: usize) -> io::Result<Vec<u8>> {
    let n = read_number(input)?;
    if n > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; n];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

// 下位6ビットは追加バッジ数 (0～32)。同期画像は状態ごとに初回の応答だけに含める。
pub(super) const SYNC_IMAGE: u8 = 0x80;
pub(super) const SYNC_LAST: u8 = 0x40;

// 下位7ビットが既知の状態コード (1～10) の場合だけ添字に使う。
pub(crate) type ByState<T> = [T; 11];

#[derive(Default)]
pub(super) enum Delivery {
    #[default]
    New,
    Retry(Instant),
    Sent,
}

impl Delivery {
    pub(super) fn take(&mut self, load: impl FnOnce() -> Option<Arc<[u8]>>) -> Option<Arc<[u8]>> {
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

pub(super) fn send_status(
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

pub(super) fn send_strip(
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

pub struct Process<T> {
    pub child: Child,
    input: ChildStdin,
    output: ChildStdout,
    sync_images: ByState<Option<Arc<T>>>,
}

impl<T: Surface> Process<T> {
    pub fn start() -> io::Result<Self> {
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

    pub fn fetch(&mut self, path: &Path, cloud: bool, large: bool) -> io::Result<Decoded<T>> {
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
        Ok((
            composite(&base, &badge).map(T::convert),
            status,
            sync,
            strip,
        ))
    }
}

pub(super) fn composite(base: &[u8], badge: &[u8]) -> Option<image::RgbaImage> {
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
    Some(bitmap)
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

pub trait Surface: Sized {
    fn convert(bitmap: image::RgbaImage) -> Self;
    fn join_icons(sync: Option<&Self>, sync_last: bool, custom: &[Self]) -> Self;
}
pub type Decoded<T> = (Option<T>, Status, Option<Arc<T>>, Option<Strip<T>>);
fn read_icon<T: Surface>(input: &mut impl Read) -> io::Result<T> {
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
    Ok(T::convert(rgba))
}

pub(super) type CloudImages<T> = (Option<Arc<T>>, Option<Strip<T>>);

pub(super) fn receive_strip<T: Surface>(
    input: &mut impl Read,
    state: Status,
    images: &mut ByState<Option<Arc<T>>>,
) -> io::Result<CloudImages<T>> {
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
        T::join_icons(sync.as_deref(), sync_last, &custom)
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
