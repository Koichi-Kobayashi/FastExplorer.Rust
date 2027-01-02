//! 圧縮と展開の入力・確認・進捗。書庫の検査や一時ファイルの管理は共通の Job に任せる。
mod advanced;
mod question;
use super::{
    Explorer,
    input::{InputEvent, TextInput},
    model::Action,
    operations::Command,
    view::Palette,
};
use crate::{
    archive::{Job, Mode, Options, archive_path, options::Resources},
    language::{fill, tr},
};
use advanced::Field;
use fast_explorer::{entries::Entry, shell::picker::Owner};
use gpui::{
    App, Context, Div, Entity, Focusable, KeyDownEvent, PathBuilder, Stateful, Window, canvas, div,
    linear_color_stop, linear_gradient, point, prelude::*, px, relative, rgb, rgba,
};
use question::Question;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering::Relaxed},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

#[derive(Default)]
pub(super) enum Packing {
    #[default]
    Hidden,
    Setup(Box<Form>),
    Running(Progress),
    Finished(String),
}

impl Packing {
    pub(super) fn modal(&self) -> bool {
        !matches!(self, Self::Hidden)
    }
}

pub(super) struct Form {
    options: Options,
    field: Field,
    scroll: gpui::ScrollHandle,
    folder: PathBuf,
    entries: Arc<Vec<Entry>>,
    selected: Vec<usize>,
    name: Entity<TextInput>,
    part: Entity<TextInput>,
    password: Entity<TextInput>,
    repeat: Entity<TextInput>,
    error: Option<String>,
}

impl Form {
    fn job(&self, cx: &App) -> Result<Job, String> {
        let mode = self.options.mode;
        let password = self.password.read(cx).text();
        if mode.packing() {
            if password != self.repeat.read(cx).text() {
                return Err(tr("パスワードが一致しません").into());
            }
            if password.chars().any(char::is_control) {
                return Err(tr("パスワードに制御文字は使用できません").into());
            }
            if matches!(mode, Mode::Zip(_))
                && !password.is_ascii()
                && !self.options.allow_unicode_zip
            {
                return Err(tr(UNICODE_ZIP).into());
            }
            // 画面側にはパスワードを複製して保持せず、確定時にだけ共通の検証へ渡す。
            let mut options = self.options.clone();
            options.name = self.name.read(cx).text().to_owned();
            options.split = split_size(self.part.read(cx).text())?;
            options
                .check_name()
                .map_err(|e| tr(&e.to_string()).to_owned())?;
            options.password.push_str(password);
            options.repeat.push_str(self.repeat.read(cx).text());
            return options
                .into_job()
                .ok_or_else(|| tr("パスワードが一致しません").to_owned());
        } else if self.selected.iter().any(|&i| {
            let entry = &self.entries[i];
            entry.directory || !is_archive(Path::new(&entry.name))
        }) {
            return Err("ZIP または 7z ファイルを選択してください".into());
        } else if mode == Mode::Choose && self.selected.len() != 1 {
            return Err("展開先を指定する場合は書庫を1件選択してください".into());
        }
        let mut job = Job::new(mode);
        job.configure(Zeroizing::new(password.to_owned()), 0, None);
        Ok(job)
    }
}

fn is_archive(name: &Path) -> bool {
    archive_path(name)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip") || e.eq_ignore_ascii_case("7z"))
}

fn split_size(text: &str) -> Result<u32, String> {
    if text.trim().is_empty() {
        Ok(0)
    } else {
        text.trim()
            .parse()
            .map_err(|_| "分割サイズは MiB 単位の整数で指定してください".into())
    }
}

pub(super) struct Progress {
    job: Arc<Job>,
    last: Instant,
    bytes: u64,
    speeds: VecDeque<f32>,
    question: Option<Box<Question>>,
}

impl Drop for Progress {
    fn drop(&mut self) {
        // 大容量の展開確認中にウィンドウが閉じても、ワーカーが永久に待機しないようにする。
        self.job.cancelled.store(true, Relaxed);
    }
}

const UNICODE_ZIP: &str =
    "半角英数字・記号以外を含むZIPパスワードを使う（一部のアプリでは展開できません）";
const SAMPLES: usize = 60;
const MIB: f32 = 1024. * 1024.;

// 単位はバイト/秒。サイズ不明・計測開始直後・処理済みの場合は残り時間を出さない。
fn estimate(bytes: u64, total: u64, elapsed: Duration) -> (f64, Option<f64>) {
    if elapsed.is_zero() || bytes == 0 {
        return (0., None);
    }
    let average = bytes as f64 / elapsed.as_secs_f64();
    (
        average,
        (total > bytes).then(|| (total - bytes) as f64 / average),
    )
}

impl Progress {
    fn sample(&mut self) {
        let now = Instant::now();
        let n = self
            .job
            .bytes
            .load(Relaxed)
            .saturating_add(self.job.split_done.load(Relaxed));
        let elapsed = now.duration_since(self.last).as_secs_f32().max(0.001);
        let speed = n.saturating_sub(self.bytes) as f32 / MIB / elapsed;
        if self.speeds.len() >= SAMPLES {
            self.speeds.pop_front();
        }
        self.speeds.push_back(speed);
        self.bytes = n;
        self.last = now;
    }

    fn render(&self, p: Palette) -> Div {
        let job = &self.job;
        let count = job.done.load(Relaxed);
        let total = job.total.load(Relaxed);
        let split = job.split_total.load(Relaxed);
        let (done, size) = if split > 0 {
            (job.split_done.load(Relaxed), split)
        } else {
            (job.bytes.load(Relaxed), job.size.load(Relaxed))
        };
        let fraction = if size > 0 {
            done as f32 / size as f32
        } else {
            count as f32 / total.max(1) as f32
        }
        .min(1.);
        let state = if job.cancelled.load(Relaxed) {
            "キャンセル中…"
        } else if job.finishing.load(Relaxed) {
            "出力を確定しています…"
        } else if split > 0 {
            "書庫を分割中…"
        } else if !job.ready.load(Relaxed) {
            "準備中…"
        } else {
            job.mode.title()
        };
        let speeds = self.speeds.clone();
        let elapsed = job.start.elapsed();
        let (average, remaining) = estimate(done, size, elapsed);
        let size_info = format!(
            "{count} / {}     {:.2} / {:.2} MiB",
            crate::language::item_count(total as usize),
            done as f32 / MIB,
            size as f32 / MIB
        );
        let mut details = div().flex().flex_col().gap(px(6.)).text_color(rgb(p.sub));
        let mut times = div().flex().justify_between().child(fill(
            "経過 {0} 秒",
            format_args!("{:.0}", elapsed.as_secs_f64()),
        ));
        // 分割は別の処理。圧縮開始からの経過時間と分割済みバイトを混ぜて予測しない。
        if (job.ready.load(Relaxed) || split > 0)
            && !job.cancelled.load(Relaxed)
            && !job.finishing.load(Relaxed)
            && !job.confirm.load(Relaxed)
        {
            let second = tr("秒");
            let current = if speeds.len() > 1 {
                format!(
                    "{:.2} MiB/{second}",
                    speeds.back().copied().unwrap_or_default()
                )
            } else {
                "—".to_string()
            };
            details = details.child(
                div()
                    .flex()
                    .justify_between()
                    .child(format!("{} {current}", tr("現在")))
                    .when(split == 0, |d| {
                        d.child(format!(
                            "{} {:.2} MiB/{second}",
                            tr("平均"),
                            average / f64::from(MIB)
                        ))
                    }),
            );
            if split == 0
                && let Some(seconds) = remaining
            {
                times = times.child(fill("残り約 {0} 秒", format_args!("{seconds:.0}")));
            }
        }
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(heading(state))
                    .child(format!("{:.0}%", fraction * 100.)),
            )
            .child(
                div()
                    .h(px(5.))
                    .bg(rgb(p.line))
                    .rounded_full()
                    .overflow_hidden()
                    .child(div().h_full().w(relative(fraction)).bg(rgb(p.accent))),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        if speeds.len() < 2 {
                            return;
                        }
                        let max = speeds.iter().copied().fold(0.01_f32, f32::max);
                        let mut line = PathBuilder::stroke(px(2.));
                        let mut area = PathBuilder::fill();
                        area.move_to(bounds.bottom_left());
                        // 最新の値が右端、速度が大きいほど上。保持するのは直近の 60 点だけ。
                        for (i, speed) in speeds.iter().enumerate() {
                            let x = bounds.left()
                                + bounds.size.width * (i as f32 / (speeds.len() - 1) as f32);
                            let y = bounds.bottom() - bounds.size.height * (0.93 * speed / max);
                            let pt = point(x, y);
                            if i == 0 {
                                line.move_to(pt);
                            } else {
                                line.line_to(pt);
                            }
                            area.line_to(pt);
                        }
                        area.line_to(bounds.bottom_right());
                        area.line_to(bounds.bottom_left());
                        if let Ok(path) = area.build() {
                            window.paint_path(
                                path,
                                linear_gradient(
                                    180.,
                                    linear_color_stop(rgba((p.accent << 8) | 0x4d), 0.),
                                    linear_color_stop(rgba(p.accent << 8), 1.),
                                ),
                            );
                        }
                        if let Ok(path) = line.build() {
                            window.paint_path(path, rgb(p.accent));
                        }
                    },
                )
                .w_full()
                .h(px(74.)),
            )
            .child(size_info)
            .child(details.child(times))
    }
}

impl Explorer {
    pub(super) fn start_archive(
        &mut self,
        mode: Mode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.packing.modal() || !self.can_operate(Command::Copy) {
            return;
        }
        self.focus_list(window, cx);
        let (entries, selected) = self.tab().selection_snapshot();
        let folder = self.tab().path().to_owned();
        let mut options = Options::new(mode, selected.len() == 1);
        if mode.packing() {
            let source = if let [i] = selected.as_slice() {
                Path::new(&entries[*i].name)
            } else {
                folder.as_path()
            };
            options = options.with_default_name(source);
            options.resources = Some(Resources::new());
        }
        let name = cx.new(|cx| {
            let mut input = TextInput::with_placeholder("空欄なら自動で決定", cx);
            input.set_text(std::mem::take(&mut options.name), cx);
            input.select_all(cx);
            input
        });
        let form = Form {
            options,
            field: Field::Name,
            scroll: Default::default(),
            folder,
            entries,
            selected,
            name,
            part: cx.new(|cx| TextInput::with_placeholder("空欄は分割なし", cx)),
            password: cx.new(TextInput::password),
            repeat: cx.new(TextInput::password),
            error: None,
        };
        for field in [&form.name, &form.part, &form.password, &form.repeat] {
            let password_input = field.entity_id() == form.password.entity_id()
                || field.entity_id() == form.repeat.entity_id();
            cx.subscribe_in(
                field,
                window,
                move |this, _, event, window, cx| match event {
                    InputEvent::Cancel => this.cancel_archive(window, cx),
                    InputEvent::Submit => this.run_archive(window, cx),
                    InputEvent::Changed => {
                        if let Packing::Setup(form) = &mut this.packing {
                            form.error.take();
                            if password_input {
                                form.options.allow_unicode_zip = false;
                            }
                            cx.notify();
                        }
                    }
                },
            )
            .detach();
        }
        let first = if mode.packing() {
            &form.name
        } else {
            &form.password
        };
        window.focus(&first.focus_handle(cx), cx);
        if mode.packing() {
            // ダイアログを開いている間だけ、空きメモリと推定並列数の表示を更新する。
            let dialog = form.name.entity_id();
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    if !matches!(
                        this.update(cx, |this, cx| {
                            let Packing::Setup(form) = &mut this.packing else {
                                return false;
                            };
                            if form.name.entity_id() != dialog {
                                return false;
                            }
                            if matches!(form.options.mode, Mode::Seven(_))
                                && let Some(resources) = &mut form.options.resources
                            {
                                resources.refresh();
                                cx.notify();
                            }
                            true
                        }),
                        Ok(true)
                    ) {
                        break;
                    }
                }
            })
            .detach();
        }
        self.packing = Packing::Setup(Box::new(form));
        cx.notify();
    }

    fn run_archive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Packing::Setup(form) = &mut self.packing else {
            return;
        };
        let job = match form.job(cx) {
            Ok(job) => Arc::new(job),
            Err(error) => {
                form.error = Some(error);
                cx.notify();
                return;
            }
        };
        let folder = form.folder.clone();
        let entries = form.entries.clone();
        let selected = std::mem::take(&mut form.selected);
        let owner = Owner::current();
        self.packing = Packing::Running(Progress {
            job: job.clone(),
            last: job.start,
            bytes: 0,
            speeds: VecDeque::from([0.]),
            question: None,
        });
        self.focus_list(window, cx);
        let source = folder.clone();
        let worker = job.clone();
        let language = crate::language::current();
        let task = cx.background_spawn(async move {
            let paths = selected
                .into_iter()
                .map(|i| source.join(&entries[i].name))
                .collect();
            drop(entries);
            let result = worker.run_paths(paths, owner);
            language.with_active(|| {
                let mut note = match result {
                    Ok(Some(name)) => match worker.published_selection() {
                        Some(crate::archive::outcome::Selection::NewFolders(names)) => {
                            format!("{}　{}", tr("展開済み"), names.len())
                        }
                        Some(crate::archive::outcome::Selection::MergedOnly) => {
                            tr("展開済み").to_owned()
                        }
                        None => format!("{}　{}", tr("操作が完了しました"), name.to_string_lossy()),
                    },
                    Ok(None) => tr("展開済み").to_owned(),
                    Err(error) => tr(&error).to_owned(),
                };
                if let Some(report) = worker.take_report() {
                    for (path, reason) in report.rows {
                        note.push_str(&format!("\n{path}\n{reason}"));
                    }
                    if report.omitted > 0 {
                        note.push('\n');
                        note.push_str(&fill("詳細を省略した通知 {0} 件", report.omitted));
                    }
                }
                note
            })
        });
        // ファイル単位の通知は避け、実行中だけ約 5 回/秒で進捗を更新する。
        let weak = Arc::downgrade(&job);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                let Ok(true) = this.update_in(cx, |this, window, cx| {
                    if let Packing::Running(state) = &mut this.packing
                        && weak.ptr_eq(&Arc::downgrade(&state.job))
                    {
                        if state.question.is_none() && !state.job.cancelled.load(Relaxed) {
                            state.question =
                                Question::poll(&state.job, &this.focus, window, cx).map(Box::new);
                        }
                        state.sample();
                        cx.notify();
                        return true;
                    }
                    false
                }) else {
                    if let Some(job) = weak.upgrade()
                        && !job.finishing.load(Relaxed)
                    {
                        job.cancelled.store(true, Relaxed);
                    }
                    break;
                };
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.packing = Packing::Finished(result);
                if this.tab().path() == folder {
                    this.go(Action::Refresh, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn cancel_archive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Packing::Running(state) = &mut self.packing {
            if !state.job.finishing.load(Relaxed) {
                state.job.cancelled.store(true, Relaxed);
                if let Some(question) = state.question.take() {
                    question.cancel();
                }
                self.focus_list(window, cx);
                cx.notify();
            }
        } else {
            self.packing = Packing::Hidden;
            self.focus_list(window, cx);
        }
    }

    pub(super) fn archive_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.packing.modal() {
            return false;
        }
        if (matches!(self.packing, Packing::Setup(_))
            || matches!(&self.packing, Packing::Running(state) if state.question.as_ref().is_some_and(|q| q.editing())))
            && event.keystroke.key != "tab"
            && !self.focus.is_focused(window)
        {
            // 変換中の Enter や Esc も含め、入力欄のキーは TextInput に任せる。
            return true;
        }
        if let Packing::Setup(form) = &mut self.packing
            && form.options.mode.packing()
            && form.navigate(event, &self.focus, window, cx)
        {
            cx.stop_propagation();
            return true;
        }
        if !event.is_held {
            match event.keystroke.key.as_str() {
                "escape" => self.cancel_archive(window, cx),
                "enter" if matches!(self.packing, Packing::Finished(_)) => {
                    self.cancel_archive(window, cx)
                }
                "enter" if matches!(self.packing, Packing::Setup(_)) => {
                    self.run_archive(window, cx)
                }
                // 文字入力の伝播はここで止めない。GPUI が IME へキーを渡す必要がある。
                _ if matches!(self.packing, Packing::Setup(_)) => return true,
                _ => {}
            }
        }
        cx.stop_propagation();
        true
    }

    pub(super) fn archive_overlay(&self, p: Palette, cx: &mut Context<Self>) -> Option<Div> {
        if !self.packing.modal() {
            return None;
        }
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(20.))
            .w(px(464.))
            .max_w_full()
            .max_h_full()
            .rounded_lg()
            .bg(rgb(p.surface))
            .border_1()
            .border_color(rgb(p.line))
            .text_color(rgb(p.text));
        let mut buttons = div().flex().justify_end().gap(px(9.));
        let mut back = "キャンセル";
        match &self.packing {
            Packing::Hidden => return None,
            Packing::Setup(form) => {
                body = body.w(px(646.)).child(form.controls(p, cx));
                if let Some(error) = &form.error {
                    body = body.child(div().text_color(rgb(p.accent)).child(error.clone()));
                }
                buttons = buttons.child(
                    button(
                        if form.options.mode.packing() {
                            "圧縮"
                        } else {
                            "展開"
                        },
                        true,
                        p,
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.run_archive(window, cx))),
                );
            }
            Packing::Running(progress) => {
                let job = &progress.job;
                if let Some(q) = progress.question.as_ref() {
                    let (content, actions) = q.render(p, cx);
                    body = body.w(px(640.)).child(content);
                    buttons = actions;
                } else {
                    body = body.child(progress.render(p));
                }
                if progress.question.is_none()
                    && job.confirm.load(Relaxed)
                    && !job.approved.load(Relaxed)
                    && !job.cancelled.load(Relaxed)
                {
                    body = body.child(fill(
                        "展開後の容量は {0} です。続けますか？",
                        format!("{:.2} MiB", job.size.load(Relaxed) as f64 / f64::from(MIB)),
                    ));
                    buttons = buttons.child(button("展開を続ける", true, p).on_click(cx.listener(
                        |this, _, _, cx| {
                            if let Packing::Running(progress) = &this.packing {
                                progress.job.approved.store(true, Relaxed);
                                cx.notify();
                            }
                        },
                    )));
                }
                if job.finishing.load(Relaxed) || job.cancelled.load(Relaxed) {
                    back = "";
                }
            }
            Packing::Finished(note) => {
                back = "閉じる";
                body = body.child(heading("アーカイブ")).child(
                    div()
                        .id("archive-result")
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(note.clone()),
                );
            }
        }
        if !back.is_empty() {
            buttons = buttons.child(button(back, false, p).on_click(cx.listener(
                |this, _, window, cx| {
                    this.cancel_archive(window, cx);
                },
            )));
        }
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .bg(rgba(0x00000055))
                .flex()
                .items_center()
                .justify_center()
                .child(body.child(buttons)),
        )
    }
}

fn heading(label: &'static str) -> Div {
    div().text_size(px(17.)).child(tr(label))
}

fn button(label: &'static str, active: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(label)
        .px(px(12.))
        .py(px(6.))
        .rounded_md()
        .cursor_pointer()
        .border_1()
        .border_color(rgb(p.line))
        .bg(rgb(p.bar))
        .when(active, |d| d.bg(rgb(p.select)).border_color(rgb(p.accent)))
        .hover(|s| s.bg(rgb(p.hover)))
        .child(tr(label))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_archives_and_the_first_split_part_only() {
        assert!(is_archive(Path::new("書庫.ZIP")));
        assert!(is_archive(Path::new("写真.7z.001")));
        assert!(!is_archive(Path::new("写真.7z.002")));
        assert!(!is_archive(Path::new("写真.jpg")));
    }

    #[test]
    fn protected_archive_prompts_before_numbering_existing_files() -> Result<(), String> {
        use crate::archive::{extraction::Prompt, overwrite::Answer};
        let root = tempfile::tempdir().map_err(|e| e.to_string())?;
        let file = root.path().join("資料.txt");
        std::fs::write(&file, b"packed").map_err(|e| e.to_string())?;
        let mut pack = Job::new(Mode::Zip(6));
        pack.configure(Zeroizing::new("secret".into()), 0, Some("書庫".into()));
        let archive = Arc::new(pack)
            .run_paths(vec![file.clone()], Owner::current())?
            .expect("新規書庫");
        std::fs::write(&file, b"existing").map_err(|e| e.to_string())?;

        // GPUI と同じ窓口で比較結果を受け取り、回答が来るまで元ファイルの保持を確認する。
        let unpack = Arc::new(Job::new(Mode::Here));
        let worker = unpack.clone();
        let archive = root.path().join(archive);
        let task = std::thread::spawn(move || worker.run_paths(vec![archive], Owner::current()));
        let mut step = 0;
        while !task.is_finished() {
            if unpack.start.elapsed().as_secs() > 20 {
                unpack.cancelled.store(true, Relaxed);
                break;
            }
            let prompt = unpack.extraction.prompt.lock().unwrap().take();
            match prompt {
                Some(Prompt::Password(q)) => {
                    assert_eq!(step, 0);
                    assert_eq!(q.archive, "書庫.zip");
                    q.sender.send(Zeroizing::new("secret".into())).unwrap();
                    step = 1;
                }
                Some(Prompt::Overwrite(q)) => {
                    assert_eq!(step, 1);
                    assert!(q.lines[0].contains("資料.txt"));
                    assert_eq!(std::fs::read(&file).unwrap(), b"existing");
                    q.sender.send(Answer::Number).unwrap();
                    step = 2;
                }
                Some(Prompt::Destination(..)) => panic!("直接展開では参照しない"),
                None => std::thread::sleep(Duration::from_millis(3)),
            }
        }
        let saved = task.join().unwrap()?.expect("連番の出力");
        assert_eq!(step, 2);
        assert_ne!(file, root.path().join(&saved));
        assert_eq!(std::fs::read(file).unwrap(), b"existing");
        assert_eq!(std::fs::read(root.path().join(saved)).unwrap(), b"packed");
        assert_eq!(unpack.take_report().unwrap().rows.len(), 1);
        assert!(unpack.take_report().is_none());
        Ok(())
    }

    #[test]
    fn split_is_optional_and_must_fit_in_u32() {
        assert_eq!(split_size(""), Ok(0));
        assert_eq!(split_size(" 700 "), Ok(700));
        assert!(split_size("-1").is_err());
        assert!(split_size("4294967296").is_err());
        assert!(split_size("1.5").is_err());
    }

    #[test]
    fn progress_average_and_eta_handle_unknown_size_and_completion() {
        let elapsed = Duration::from_secs(2);
        assert_eq!(estimate(100, 350, elapsed), (50., Some(5.)));
        assert_eq!(estimate(0, 350, elapsed), (0., None));
        assert_eq!(estimate(100, 350, Duration::ZERO), (0., None));
        for total in [0, 99, 100] {
            assert_eq!(estimate(100, total, elapsed), (50., None));
        }
    }

    #[test]
    fn progress_is_bounded_and_closing_signals_cancellation() {
        let job = Arc::new(Job::new(Mode::Extract));
        let mut progress = Progress {
            job: job.clone(),
            last: job.start,
            bytes: 0,
            speeds: VecDeque::new(),
            question: None,
        };
        for i in 0..SAMPLES + 8 {
            job.bytes.store(i as u64 * 256, Relaxed);
            progress.sample();
        }
        assert_eq!(progress.speeds.len(), SAMPLES);
        assert!(progress.speeds.iter().all(|v| v.is_finite()));
        drop(progress);
        assert!(job.cancelled.load(Relaxed));
    }
}
