//! 一時展開した出力のうち、既存フォルダーと重なる部分だけを調べる。
//! 確認待ちの間は元ファイルをロックせず、反映前に本文と名前付きストリームも再検査する。
use super::*;
use crate::{
    interop::file::upper,
    journal::{
        self, Version,
        publication::{Batch, TargetVersion, VerifiedTarget},
    },
    language::{fill, tr},
};
use eframe::egui::{self, Button, Label, RichText, Ui, vec2};
use fast_explorer::shell::move_without_replace;
use std::{collections::HashSet, sync::mpsc};
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_READONLY};

#[derive(Clone, Copy)]
pub(super) enum Answer {
    Replace,
    Number,
    Cancel,
}

pub(super) struct Question {
    pub lines: Vec<String>,
    pub sender: mpsc::Sender<Answer>,
    pub first: bool,
}

const PATH_SEPARATOR: &str = "\n→ ";

fn comparison(archive: &Path, target: &Path) -> String {
    // 同じ名前の書庫やファイルも判別できるよう、両方の絶対パスを残す。
    format!("{}{PATH_SEPARATOR}{}", archive.display(), target.display())
}

fn file_heading(ui: &mut Ui, path: &str, icon: char, destination: bool) {
    let file = Path::new(path);
    ui.horizontal(|ui| {
        if destination {
            ui.label("→");
        }
        let (_, area) = ui.allocate_space(vec2(22., 22.));
        crate::view::glyph(ui, area, icon, ui.visuals().hyperlink_color, 18.);
        let name = file.file_name().and_then(OsStr::to_str).unwrap_or(path);
        ui.add(Label::new(RichText::new(name).strong()).truncate())
            .on_hover_text(path);
        // 長い共通パスの末尾にある同名ファイルも、横にスクロールせずに見分けられる。
        if ui.available_width() > 32.
            && let Some(parent) = file
                .parent()
                .and_then(Path::file_name)
                .and_then(OsStr::to_str)
        {
            ui.add(Label::new(RichText::new(parent).weak()).truncate())
                .on_hover_text(path);
        }
    });
}

fn conflicts(ui: &mut Ui, lines: &[String]) {
    ui.weak(tr("書庫名 → 上書き先"));
    // 見出しと選択可能な絶対パス2行を固定高で仮想化する。表示行だけを文字組みする。
    let row = ui.spacing().interact_size.y.max(22.)
        + ui.text_style_height(&egui::TextStyle::Body) * 2.
        + 12.;
    egui::ScrollArea::both()
        .id_salt("archive-overwrite-paths")
        .max_height((ui.ctx().content_rect().height() - 270.).clamp(row, 340.))
        .auto_shrink([false, true])
        .show_rows(ui, row, lines.len(), |ui, range| {
            let width = ui.available_width();
            for i in range {
                let text = &lines[i];
                ui.allocate_ui(vec2(width, row), |ui| {
                    ui.set_min_height(row);
                    ui.spacing_mut().item_spacing.y = 4.;
                    if i != 0 {
                        ui.painter().hline(
                            ui.max_rect().x_range(),
                            ui.cursor().top() - 6.,
                            ui.visuals().window_stroke,
                        );
                    }
                    if let Some((archive, target)) = text.split_once(PATH_SEPARATOR) {
                        ui.columns_const(|[left, right]| {
                            file_heading(left, archive, '\u{f012}', false);
                            file_heading(right, target, '\u{e7c3}', true);
                        });
                    }
                    ui.add(
                        Label::new(RichText::new(text).size(13.))
                            .extend()
                            .selectable(true),
                    )
                    .on_hover_text(text);
                });
            }
        });
}

impl Question {
    pub fn show(&mut self, ui: &mut Ui) -> bool {
        ui.set_width((ui.ctx().content_rect().width() - 72.).clamp(420., 640.));
        ui.spacing_mut().item_spacing = vec2(8., 8.);
        ui.strong(tr("ファイルの上書き確認"));
        ui.label(fill(
            "同じ名前のファイルが {0} 件あります。上書きしますか？",
            self.lines.len(),
        ));
        egui::Frame::group(ui.style())
            .inner_margin(10)
            .corner_radius(6)
            .show(ui, |ui| conflicts(ui, &self.lines));
        ui.horizontal(|ui| {
            let (_, area) = ui.allocate_space(vec2(18., 18.));
            crate::view::glyph(ui, area, '\u{e7ba}', ui.visuals().text_color(), 16.);
            ui.label(tr("置換は元に戻せません。"));
        });
        // Enter の押しっぱなしや Esc と同じフレームのクリックでは上書きしない。
        let mut answer = ui.columns_const(|[replace, number, cancel]| {
            let button = |ui: &mut Ui, text: &str| {
                ui.add_sized(
                    vec2(ui.available_width(), 34.),
                    Button::new(tr(text)).wrap(),
                )
            };
            let cancel = button(cancel, "キャンセル");
            if std::mem::take(&mut self.first) {
                cancel.request_focus();
            }
            let number = button(number, "連番を付ける");
            let replace = button(replace, "上書きする");
            if cancel.clicked() {
                Some(Answer::Cancel)
            } else if number.clicked() {
                Some(Answer::Number)
            } else if replace.clicked() {
                Some(Answer::Replace)
            } else {
                None
            }
        });
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            answer = Some(Answer::Cancel);
        }
        if let Some(answer) = answer {
            let _ = self.sender.send(answer);
            return true;
        }
        false
    }
}

struct Item<T> {
    staged: PathBuf,
    target: PathBuf,
    // 上書き対象の版（確認後は照合済みハンドル）と一時出力の版。
    replacement: Option<(T, Version)>,
}

impl Item<TargetVersion> {
    fn lock(self, job: &Job) -> io::Result<Item<VerifiedTarget>> {
        let replacement = if let Some((previous, incoming)) = self.replacement {
            let locked = previous.lock(&self.target, || job.check()).map_err(|e| {
                if e.kind() == io::ErrorKind::Interrupted {
                    e
                } else if e.kind() == io::ErrorKind::Other {
                    io::Error::other(fill(
                        "確認中に展開先が変更されました。{0}",
                        self.target.display(),
                    ))
                } else {
                    io::Error::new(
                        e.kind(),
                        format!(
                            "{} {e}",
                            fill("{0} を確認できません。", self.target.display())
                        ),
                    )
                }
            })?;
            Some((locked, incoming))
        } else {
            None
        };
        Ok(Item {
            staged: self.staged,
            target: self.target,
            replacement,
        })
    }
}

impl Item<VerifiedTarget> {
    fn apply(self, batch: &mut Batch) -> io::Result<()> {
        if let Some(r) = self.replacement {
            return batch.file(&self.staged, self.target, Some(r));
        }
        // フォルダーを丸ごと反映してから再帰削除すると、別アプリが書き込んだ
        // データまで消してしまう。上書きがある場合だけ、作成した実体を個別に記録する。
        let mut stack = vec![(self.staged, self.target)];
        while let Some((from, to)) = stack.pop() {
            let meta = fs::symlink_metadata(&from)?;
            if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                return Err(io::Error::other("一時出力がリンクに変更されました"));
            }
            if meta.is_dir() {
                batch.directory(to.clone())?;
                for entry in fs::read_dir(&from)? {
                    let entry = entry?;
                    stack.push((entry.path(), to.join(entry.file_name())));
                }
            } else {
                batch.file(&from, to, None)?;
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct Plan {
    folders: Vec<(PathBuf, Version)>,
    items: Vec<Item<TargetVersion>>,
    conflicts: Vec<String>,
}

fn current(path: &Path) -> io::Result<Option<Version>> {
    match Version::read(path) {
        Ok(version) => Ok(Some(version)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) if e.kind() == io::ErrorKind::Other => Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!("{} {e}", fill("{0} は置換できません。", path.display())),
        )),
        Err(e) => Err(io::Error::new(
            e.kind(),
            format!("{} {e}", fill("{0} を確認できません。", path.display())),
        )),
    }
}

// 最初の衝突で一度だけ作成する。短いファイル名などの別名でも同じ書庫を保護する。
struct Inputs {
    paths: HashSet<String>,
    versions: HashSet<Version>,
}

impl Inputs {
    fn new(sources: &[PathBuf]) -> Self {
        Self {
            paths: sources
                .iter()
                .map(|p| upper(&p.to_string_lossy()))
                .collect(),
            versions: sources
                .iter()
                .filter_map(|p| Version::read(p).ok())
                .collect(),
        }
    }

    fn contains(&self, path: &Path, key: &str, version: Version) -> bool {
        if self.paths.contains(key) || self.versions.contains(&version) {
            return true;
        }
        // 分割書庫の .002 以降も展開先として使わない。
        if path
            .extension()
            .and_then(OsStr::to_str)
            .is_some_and(|s| s.len() >= 3 && s.bytes().all(|b| b.is_ascii_digit()))
        {
            let first = path.with_extension("001");
            return self.paths.contains(&upper(&first.to_string_lossy()))
                || Version::read(&first).is_ok_and(|v| self.versions.contains(&v));
        }
        false
    }
}

impl Plan {
    fn prepare(
        job: &Job,
        outputs: &[extraction::Output],
        dest: &Path,
        sources: &[PathBuf],
    ) -> io::Result<Self> {
        let mut plan = Self::default();
        for ancestor in dest.ancestors().collect::<Vec<_>>().into_iter().rev() {
            let version = Version::read(ancestor).map_err(|e| {
                io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!(
                        "{} {e}",
                        fill("{0} の上書き保護ができません。", ancestor.display())
                    ),
                )
            })?;
            plan.folders.push((ancestor.to_owned(), version));
        }
        let mut inputs = None;
        let mut seen = HashSet::new();
        let mut stack = Vec::new();
        for (origin, from, stem, ext) in outputs.iter().rev() {
            let mut name = stem.clone();
            name.push(ext);
            validate_name(
                name.to_str()
                    .ok_or_else(|| io::Error::other("出力名を変換できません"))?,
            )?;
            stack.push((*origin, from.clone(), dest.join(name)));
        }
        while let Some((origin, staged, target)) = stack.pop() {
            job.check()?;
            let previous = current(&target)?;
            let key = upper(&target.to_string_lossy());
            let replacement = if let Some(v) = previous {
                let folder = v.attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
                let source = fs::symlink_metadata(&staged)?;
                if source.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                    return Err(io::Error::other("一時出力がリンクに変更されました"));
                }
                if folder != source.is_dir() {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        fill(
                            "ファイルとフォルダーの名前が重なります。{0}",
                            target.display(),
                        ),
                    ));
                }
                if folder {
                    plan.folders.push((target.clone(), v));
                    for entry in fs::read_dir(staged)? {
                        job.check()?;
                        let entry = entry?;
                        stack.push((origin, entry.path(), target.join(entry.file_name())));
                    }
                    continue;
                }
                if v.attrs & FILE_ATTRIBUTE_READONLY.0 != 0
                    || inputs
                        .get_or_insert_with(|| Inputs::new(sources))
                        .contains(&target, &key, v)
                {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        fill(
                            "読み取り専用ファイルと展開元の書庫は上書きできません。{0}",
                            target.display(),
                        ),
                    ));
                }
                plan.conflicts.push(comparison(&sources[origin], &target));
                // 既存の内容を読めない場合は上書き候補にしない。直接展開は
                // 従来の連番保存に戻せるが、中止要求はそのまま呼び出し元へ返す。
                let saved = TargetVersion::capture(&target, v, || job.check()).map_err(|e| {
                    if e.kind() == io::ErrorKind::Interrupted {
                        e
                    } else {
                        io::Error::new(
                            io::ErrorKind::Unsupported,
                            format!(
                                "{} {e}",
                                fill("{0} の上書き保護ができません。", target.display())
                            ),
                        )
                    }
                })?;
                Some((saved, Version::read(&staged)?))
            } else {
                None
            };
            // 書庫同士の同名出力を順番に上書きすると、最初の書庫の内容が失われる。
            if !seen.insert(key) {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    fill(
                        "書庫間で展開先が重複しています。「連番を付ける」を選んでください。{0}",
                        target.display(),
                    ),
                ));
            }
            plan.items.push(Item {
                staged,
                target,
                replacement,
            });
        }
        Ok(plan)
    }

    fn verify(&self, job: &Job) -> io::Result<Vec<File>> {
        // 最初のファイルを動かす前に、全親フォルダーを上から順に保護する。
        let mut guards = Vec::new();
        for (path, expected) in &self.folders {
            job.check()?;
            guards.push(journal::guard_directory(path, *expected)?);
        }
        for item in &self.items {
            job.check()?;
            if current(&item.target)? != item.replacement.as_ref().map(|(r, _)| r.entry) {
                return Err(io::Error::other(fill(
                    "確認中に展開先が変更されました。{0}",
                    item.target.display(),
                )));
            }
            if let Some((_, incoming)) = &item.replacement
                && Version::read(&item.staged)? != *incoming
            {
                return Err(io::Error::other("確認中に一時ファイルが変更されました"));
            }
        }
        Ok(guards)
    }

    fn publish(self, job: &Job) -> io::Result<()> {
        job.check()?;
        if self.items.iter().any(|item| item.replacement.is_some()) {
            // すべての展開先が確認時と同じと分かるまで、1件目も書き換えない。
            // 読取り中は中止可能。照合したハンドルはそのまま退避にも使う。
            let ready = self
                .items
                .into_iter()
                .map(|item| item.lock(job))
                .collect::<io::Result<Vec<_>>>()?;
            job.check()?;
            job.finishing.store(true, Relaxed);
            return Batch::run_reporting(
                |batch| {
                    for item in ready {
                        let target = item.target.clone();
                        item.apply(batch).map_err(|e| {
                            io::Error::other(format!(
                                "{}  {e}",
                                fill("展開を中止しました。{0}", target.display())
                            ))
                        })?;
                    }
                    Ok(())
                },
                |remaining| job.report_remaining(remaining),
            );
        }
        // 上書き対象がなければ、従来どおり最上位をまとめて移動する。
        job.finishing.store(true, Relaxed);
        let mut published = outcome::Batch::default();
        for (n, item) in self.items.into_iter().enumerate() {
            if let Err(e) = move_without_replace(&item.staged, &item.target) {
                published.finish(job, true);
                let message = fill("{0}件反映後に展開を中止しました。", n);
                return Err(io::Error::other(format!(
                    "{message} {}  {e}",
                    item.target.display()
                )));
            }
            if let (Some(folder), Some(name)) = (item.target.parent(), item.target.file_name()) {
                published.record(folder, name.to_owned(), false, false);
            }
        }
        Ok(())
    }
}

impl Job {
    pub(super) fn publish_confirmed(
        &self,
        outputs: Vec<extraction::Output>,
        dest: &Path,
        sources: &[PathBuf],
    ) -> io::Result<OsString> {
        use extraction::Collision;
        let Some((_, _, stem, ext)) = outputs.first() else {
            return Err(io::Error::other("展開する項目がありません"));
        };
        let mut first = stem.clone();
        first.push(ext);
        let mut plan = match Plan::prepare(self, &outputs, dest, sources) {
            // 直接展開で置換できない場合のみ、従来の上書きしない保存へ戻す。
            // 明示した設定、確認後の変更、反映開始後の失敗では再試行しない。
            Err(e)
                if self.extraction.collision.is_none()
                    && matches!(
                        e.kind(),
                        io::ErrorKind::AlreadyExists | io::ErrorKind::Unsupported
                    ) =>
            {
                return self.publish_new(outputs, dest, Collision::Number);
            }
            result => result?,
        };
        let answer = if plan.conflicts.is_empty() {
            Answer::Replace
        } else {
            self.ask_overwrite(std::mem::take(&mut plan.conflicts))?
        };
        if matches!(answer, Answer::Cancel) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "上書きをキャンセルしました",
            ));
        }
        let _guards = plan.verify(self)?;
        if matches!(answer, Answer::Number) {
            return self.publish_new(outputs, dest, Collision::Number);
        }
        // 既存の木に結合した子や置き換えた項目を選ばない。全体が成功した時だけ選択を渡す。
        let mut created = outcome::Batch::default();
        let mut direct = None;
        for item in &plan.items {
            if item.target.parent() == Some(dest)
                && let Some(name) = item.target.file_name()
            {
                // 先頭の書庫が既存フォルダーに結合されても、次の直下ファイルは選択できる。
                direct.get_or_insert_with(|| name.to_owned());
                if item.replacement.is_none() && item.staged.is_dir() {
                    created.record(dest, name.to_owned(), false, true);
                }
            }
        }
        plan.publish(self)?;
        if let Some(name) = direct {
            created.finish(self, false);
            Ok(name)
        } else {
            self.merged_only();
            Ok(first)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_overwrite_paths_keep_both_parents_and_default_to_cancellation() {
        let common = r"C:\一時\繰り返しの長いフォルダー名".to_owned() + &r"\共通".repeat(40);
        let source = PathBuf::from(r"D:\元の場所\データ.zip");
        let names = ["親その一", "親その二"];
        let lines: Vec<_> = names
            .iter()
            .map(|name| {
                let target = PathBuf::from(&common).join(name).join("同じ📁.txt");
                let line = comparison(&source, &target);
                assert_eq!(
                    line,
                    format!("{}\n→ {}", source.display(), target.display())
                );
                line
            })
            .collect();
        for key in [egui::Key::Enter, egui::Key::Escape] {
            let ctx = egui::Context::default();
            crate::view::install_fonts(&ctx);
            let (sender, response) = mpsc::channel();
            let mut q = Question {
                lines: lines.clone(),
                sender,
                first: true,
            };
            let mut draw = |events| {
                let mut frame = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(480., 460.),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        ui.set_width(420.);
                        q.show(ui);
                    },
                );
                frame.textures_delta.clear();
                frame
            };
            draw(vec![]);
            let frame = draw(vec![]);
            for line in &lines {
                assert!(frame.shapes.iter().any(|s| matches!(&s.shape,
                    egui::Shape::Text(t) if t.galley.text() == line && !t.galley.elided)));
            }
            for label in ["データ.zip", "同じ📁.txt", "親その一", "親その二"] {
                assert!(
                    frame.shapes.iter().any(|s| matches!(&s.shape,
                    egui::Shape::Text(t) if t.galley.text() == label && !t.galley.elided)),
                    "{label}"
                );
            }
            assert!(response.try_recv().is_err());
            draw(vec![egui::Event::Key {
                key,
                physical_key: None,
                modifiers: egui::Modifiers::NONE,
                pressed: true,
                repeat: false,
            }]);
            assert!(matches!(response.try_recv(), Ok(Answer::Cancel)), "{key:?}");
        }
    }

    #[test]
    fn overwrite_buttons_stay_visible_for_large_batches_and_escape_wins() {
        use egui::{Event, Key, Modifiers};
        let ctx = egui::Context::default();
        crate::view::install_fonts(&ctx);
        let (sender, response) = mpsc::channel();
        let line = comparison(Path::new(r"C:\data.zip"), Path::new(r"D:\old.txt"));
        let mut question = Question {
            lines: vec![line.clone(); 10_000],
            sender,
            first: true,
        };
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(480., 440.));
        let mut draw = |events| {
            let mut frame = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| {
                    question.show(ui);
                },
            );
            frame.textures_delta.clear();
            frame
        };
        let _ = draw(vec![]);
        let frame = draw(vec![]);
        let visible = frame
            .shapes
            .iter()
            .filter(|s| {
                matches!(&s.shape,
            egui::Shape::Text(t) if t.galley.text() == line)
            })
            .count();
        assert!((1..10).contains(&visible));
        let position = |label: &str| {
            frame
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == tr(label) => {
                        assert!(screen.contains(t.pos + t.galley.size()));
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap()
        };
        let pos = position("上書きする");
        assert!(
            pos.x < position("連番を付ける").x
                && position("連番を付ける").x < position("キャンセル").x
        );
        let press = |pressed| Event::PointerButton {
            pos,
            pressed,
            button: egui::PointerButton::Primary,
            modifiers: Modifiers::NONE,
        };
        let _ = draw(vec![Event::PointerMoved(pos), press(true)]);
        assert!(response.try_recv().is_err());
        let _ = draw(vec![
            press(false),
            Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            },
        ]);
        assert!(matches!(response.try_recv(), Ok(Answer::Cancel)));
        assert!(response.try_recv().is_err());
    }

    fn confirmed(path: &Path) -> io::Result<VerifiedTarget> {
        TargetVersion::capture(path, Version::read(path)?, || Ok(()))?.lock(path, || Ok(()))
    }

    #[test]
    fn unavailable_content_allows_only_non_overwriting_direct_extraction() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let dest = dir.path().join("出力");
        fs::create_dir(&dest)?;
        let target = dest.join("資料.txt");
        fs::write(&target, "old")?;
        let _writer = File::options().write(true).open(&target)?;
        let staged = dir.path().join("staged");
        fs::write(&staged, "new")?;
        let outputs = vec![(0, staged, "資料".into(), ".txt".to_owned())];
        let sources = [dir.path().join("test.zip")];
        let mut explicit = Job::new(Mode::Here);
        explicit.extraction.collision = Some(extraction::Collision::Ask);
        let error = explicit
            .publish_confirmed(outputs.clone(), &dest, &sources)
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        let name = Job::new(Mode::Here).publish_confirmed(outputs, &dest, &sources)?;
        assert_ne!(name, "資料.txt");
        assert_eq!(fs::read(dest.join(name))?, b"new");
        assert_eq!(fs::read(target)?, b"old");
        Ok(())
    }

    #[test]
    fn content_changed_after_metadata_check_blocks_the_entire_batch() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let dest = dir.path().join("出力");
        fs::create_dir(&dest)?;
        let mut outputs = Vec::new();
        for name in ["first", "last"] {
            let staged = dir.path().join(name);
            fs::write(&staged, "new")?;
            fs::write(dest.join(name), "old")?;
            outputs.push((0, staged, name.into(), String::new()));
        }
        let job = Job::new(Mode::Here);
        let plan = Plan::prepare(&job, &outputs, &dest, &[dir.path().join("test.zip")])?;
        let _guards = plan.verify(&job)?;
        let last = dest.join("last");
        let time = fs::metadata(&last)?.modified()?;
        fs::write(&last, "own")?;
        File::options()
            .write(true)
            .open(&last)?
            .set_modified(time)?;
        assert!(plan.publish(&job).is_err());
        assert!(!job.finishing.load(Relaxed));
        assert_eq!(fs::read(dest.join("first"))?, b"old");
        assert_eq!(fs::read(last)?, b"own");
        assert!(outputs.iter().all(|(_, path, _, _)| path.is_file()));
        assert_eq!(fs::read_dir(dest)?.count(), 2);
        Ok(())
    }

    #[test]
    fn cancelling_content_check_releases_the_original() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let target = dir.path().join("既存");
        fs::write(&target, vec![1; 192 * 1024])?;
        let version = TargetVersion::capture(&target, Version::read(&target)?, || Ok(()))?;
        let job = Job::new(Mode::Here);
        let error = version
            .lock(&target, || {
                let status = job.check();
                job.cancelled.store(true, Relaxed);
                status
            })
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
        fs::rename(target, dir.path().join("元"))?;
        Ok(())
    }

    #[test]
    fn a_late_collision_rolls_back_replacements_and_new_tree_but_not_the_new_save() -> io::Result<()>
    {
        let temp = tempfile::tempdir()?;
        let dest = temp.path().join("out");
        fs::create_dir(&dest)?;
        let mut old = Vec::new();
        let mut outputs = Vec::new();
        for name in ["first", "second", "tree", "late"] {
            let staged = temp.path().join(name);
            if name == "tree" {
                fs::create_dir_all(staged.join("nested"))?;
                fs::create_dir(staged.join("empty"))?;
                fs::write(staged.join("nested/追加.txt"), "added")?;
            } else {
                fs::write(&staged, "incoming")?;
                if name != "late" {
                    let target = dest.join(name);
                    fs::write(&target, name)?;
                    old.push((target.clone(), Version::read(&target)?));
                }
            }
            outputs.push((0, staged, OsString::from(name), String::new()));
        }
        let job = Job::new(Mode::Here);
        let plan = Plan::prepare(&job, &outputs, &dest, &[temp.path().join("test.zip")])?;
        let _guards = plan.verify(&job)?;
        fs::write(dest.join("late"), "another application")?;
        let error = plan.publish(&job).unwrap_err().to_string();
        assert!(error.contains("late"), "{error}");
        for (path, version) in old {
            assert_eq!(Version::read(&path)?, version);
            assert_eq!(
                fs::read_to_string(&path)?,
                path.file_name().unwrap().to_string_lossy()
            );
        }
        assert_eq!(
            fs::read_to_string(dest.join("late"))?,
            "another application"
        );
        assert!(!dest.join("tree").exists());
        assert_eq!(fs::read_dir(dest)?.count(), 3);
        Ok(())
    }

    #[test]
    fn rollback_keeps_another_apps_child_and_continues_with_the_other_items() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let dest = temp.path();
        let target = dest.join("original");
        let staged = dest.join("incoming");
        let tree = dest.join("tree");
        fs::write(&target, "old data")?;
        fs::write(&staged, "new data")?;
        let old = Version::read(&target)?;
        let job = Job::new(Mode::Here);
        let error = Batch::run_reporting(
            |batch| {
                batch.file(
                    &staged,
                    target.clone(),
                    Some((confirmed(&target)?, Version::read(&staged)?)),
                )?;
                batch.directory(tree.clone())?;
                fs::write(tree.join("external"), "created outside")?;
                Err(io::Error::other("テスト用の中断"))
            },
            |remaining| {
                assert_eq!(remaining.examples, [(tree.clone(), None)]);
                assert_eq!(remaining.omitted, 0);
                job.report_remaining(remaining);
            },
        )
        .unwrap_err()
        .to_string();
        assert!(job.output_report().is_some());
        assert!(
            error.contains("テスト用の中断") && error.contains("tree"),
            "{error}"
        );
        assert_eq!(
            fs::read_to_string(tree.join("external"))?,
            "created outside"
        );
        assert_eq!(Version::read(&target)?, old);
        assert_eq!(fs::read_to_string(&target)?, "old data");
        assert_eq!(fs::read_dir(dest)?.count(), 2);
        Ok(())
    }

    #[test]
    fn successful_batch_keeps_the_new_tree_and_removes_backups() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let dest = temp.path().join("out");
        let tree = temp.path().join("tree");
        let input = temp.path().join("incoming");
        fs::create_dir(&dest)?;
        fs::create_dir_all(tree.join("nested"))?;
        fs::write(tree.join("nested/file"), "nested")?;
        fs::write(&input, "new")?;
        fs::write(dest.join("file"), "old")?;
        let outputs = [
            (0, input, "file".into(), String::new()),
            (0, tree, "tree".into(), String::new()),
        ];
        let job = Job::new(Mode::Here);
        let plan = Plan::prepare(&job, &outputs, &dest, &[temp.path().join("test.7z")])?;
        let _guards = plan.verify(&job)?;
        plan.publish(&job)?;
        assert_eq!(fs::read_to_string(dest.join("tree/nested/file"))?, "nested");
        assert_eq!(fs::read_to_string(dest.join("file"))?, "new");
        assert_eq!(fs::read_dir(dest)?.count(), 2);
        Ok(())
    }

    #[test]
    fn changed_staged_file_is_rejected_before_any_publication() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let target = dir.path().join("既存");
        let staged = dir.path().join("一時");
        fs::write(&target, "original")?;
        fs::write(&staged, "extracted")?;
        let job = Job::new(Mode::Here);
        let outputs = [(0, staged.clone(), "既存".into(), String::new())];
        let sources = [dir.path().join("test.zip")];
        let plan = Plan::prepare(&job, &outputs, dir.path(), &sources)?;
        fs::write(&staged, "modified by another app")?;
        assert!(plan.verify(&job).is_err());
        assert!(plan.publish(&job).is_err());
        assert_eq!(fs::read_to_string(target)?, "original");
        Ok(())
    }

    #[test]
    fn a_failed_publication_restores_the_original_without_leaving_a_backup() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("資料.txt");
        fs::write(&path, "original").unwrap();
        journal::publication::replace_confirmed(&path, confirmed(&path).unwrap(), || {
            assert!(!path.exists());
            Err(io::Error::other("反映失敗"))
        })
        .unwrap_err();
        assert_eq!(fs::read_to_string(path).unwrap(), "original");
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_racing_save_blocks_restoration_and_the_error_names_the_preserved_backup() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("資料.txt");
        fs::write(&path, "original").unwrap();
        let err = journal::publication::replace_confirmed(&path, confirmed(&path).unwrap(), || {
            fs::write(&path, "concurrent save")?;
            Err(io::Error::other("反映失敗"))
        })
        .unwrap_err();
        assert_eq!(fs::read_to_string(&path).unwrap(), "concurrent save");
        let backup = fs::read_dir(temp.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p != &path)
            .unwrap();
        assert!(err.to_string().contains(backup.to_str().unwrap()));
        assert_eq!(fs::read_to_string(backup).unwrap(), "original");
    }

    #[test]
    fn source_archive_and_later_volumes_are_never_overwrite_targets() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("資料.7z.001");
        fs::write(&path, "one").unwrap();
        let inputs = Inputs::new(std::slice::from_ref(&path));
        for (name, protected) in [("資料.7Z.002", true), ("別.7z.002", false)] {
            let other = temp.path().join(name);
            fs::write(&other, "another file").unwrap();
            let key = upper(&other.to_string_lossy());
            assert_eq!(
                inputs.contains(&other, &key, Version::read(&other).unwrap()),
                protected
            );
            assert!(inputs.contains(&other, &key, Version::read(&path).unwrap()));
        }
    }
}
