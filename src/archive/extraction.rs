//! 展開中の入力は書庫ごとに受け渡す。全書庫の検証が終わるまでは公開しない。
use super::*;
use crate::language::tr;
use eframe::egui;
use fast_explorer::shell::picker::{Owner, Target};
use std::sync::{Arc, Mutex, OnceLock, Weak, mpsc};
use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Collision {
    Number,
    Stop,
    Ask,
}

pub(super) type Output = (usize, PathBuf, OsString, String);

#[derive(Default)]
pub(super) struct Settings {
    pub(super) choose_destination: bool,
    pub(super) collision: Option<Collision>,
    owner: OnceLock<Weak<Job>>,
    prompt: Mutex<Option<Prompt>>,
}

enum Prompt {
    Destination(Destination, mpsc::Sender<Choice>),
    Password(Password),
    Overwrite(overwrite::Question),
}

pub(super) fn browse(owner: Owner, parent: &Path) -> Result<Option<PathBuf>, String> {
    owner
        .choose(Target::Extract(parent, tr("展開先を選択"), tr("開く")))
        .map_err(|e| e.to_string())
}

// WPF の useExisting と同様、参照で選択したパスを編集したら「新規作成」に戻す。
// 参照したままなら、画面表示用の文字列を経由せず OS のパスをそのまま使う。
#[derive(Default)]
struct Destination {
    text: String,
    picked: Option<PathBuf>,
    error: String,
    focus: bool,
}

enum Choice {
    Browse(Destination),
    Submit(Destination),
}

impl Destination {
    fn new(archive: &Path) -> Self {
        Self {
            text: archive_path(archive)
                .with_extension("")
                .to_str()
                .unwrap_or_default()
                .to_owned(),
            focus: true,
            ..Default::default()
        }
    }

    fn pick(&mut self, path: PathBuf) {
        self.text = path.to_string_lossy().into_owned();
        self.picked = Some(path);
        self.error.clear();
    }

    fn edited(&mut self) {
        self.picked = None;
        self.error.clear();
    }

    // 親の存在確認はネットワークアクセスになり得るため、展開ワーカーからだけ呼ぶ。
    fn resolve(&self) -> io::Result<(PathBuf, Option<OsString>)> {
        use std::path::{Component, Prefix};
        if let Some(path) = &self.picked {
            return Ok((path.clone(), None));
        }
        let invalid = || io::Error::other("有効なパスを入力してください");
        let path = Path::new(&self.text);
        let mut components = path.components();
        if !path.is_absolute()
            || !matches!(components.next(), Some(Component::Prefix(p))
                if matches!(p.kind(), Prefix::Disk(_) | Prefix::UNC(_, _)))
            || self
                .text
                .split(['\\', '/'])
                .any(|part| part == "." || part == "..")
        {
            return Err(invalid());
        }
        for component in components {
            if let Component::Normal(name) = component {
                validate_name(name.to_str().ok_or_else(invalid)?)?;
            }
        }
        let name = path.file_name().ok_or_else(invalid)?;
        let parent = path.parent().ok_or_else(invalid)?;
        if !fs::metadata(parent)?.is_dir() {
            return Err(invalid());
        }
        Ok((parent.to_owned(), Some(name.to_owned())))
    }

    fn show(&mut self, ui: &mut egui::Ui, sender: &mpsc::Sender<Choice>, stop: bool) -> bool {
        ui.label(tr("展開先を選択"));
        let edit = ui.add(egui::TextEdit::singleline(&mut self.text).desired_width(f32::INFINITY));
        if std::mem::take(&mut self.focus) {
            edit.request_focus();
        }
        if edit.changed() {
            self.edited();
        }
        ui.weak(tr(if self.picked.is_some() {
            "選択したフォルダー内に展開します。"
        } else if stop {
            "手入力すると新しいフォルダーを作成します。同名の場合は中止します。"
        } else {
            "手入力すると新しいフォルダーを作成します。同名の場合は連番を付けます。"
        }));
        if !self.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &self.error);
        }
        let valid = !self.text.trim().is_empty();
        let enter = valid && edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.horizontal(|ui| {
            if ui.button(tr("参照…")).clicked() {
                let _ = sender.send(Choice::Browse(std::mem::take(self)));
            } else if ui
                .add_enabled(valid, egui::Button::new(tr("展開")))
                .clicked()
                || enter
            {
                let _ = sender.send(Choice::Submit(std::mem::take(self)));
            } else if !ui.button(tr("キャンセル")).clicked() {
                return false;
            }
            true
        })
        .inner
    }
}

struct Password {
    archive: String,
    password: Zeroizing<String>,
    sender: mpsc::Sender<Zeroizing<String>>,
    focus: bool,
}

fn password_id() -> egui::Id {
    egui::Id::unique("archive-extract-password")
}

fn clear_input(ui: &egui::Ui) {
    ui.ctx().data_mut(|data| {
        data.remove::<egui::text_edit::TextEditState>(password_id());
    });
}

impl Job {
    pub(super) fn ask_destination(
        &self,
        archive: &Path,
        parent: &Path,
        owner: Owner,
    ) -> io::Result<(PathBuf, Option<OsString>)> {
        let mut draft = Destination::new(archive);
        loop {
            let (sender, receiver) = mpsc::channel();
            draft = match self.wait_for_answer(Prompt::Destination(draft, sender), receiver)? {
                Choice::Browse(mut draft) => {
                    match browse(owner, draft.picked.as_deref().unwrap_or(parent)) {
                        Ok(Some(path)) => draft.pick(path),
                        Ok(None) => {}
                        Err(message) => draft.error = message,
                    }
                    draft
                }
                Choice::Submit(mut draft) => {
                    match draft.resolve() {
                        Ok(result) => return Ok(result),
                        Err(error) => draft.error = tr(&error.to_string()).to_owned(),
                    }
                    draft
                }
            };
            draft.focus = true;
        }
    }

    pub(super) fn enable_prompts(self: &Arc<Self>) {
        self.extraction.owner.get_or_init(|| Arc::downgrade(self));
    }

    pub(super) fn ask_password(&self, source: &Path) -> io::Result<Zeroizing<String>> {
        let (sender, receiver) = mpsc::channel();
        self.wait_for_answer(
            Prompt::Password(Password {
                archive: source
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                password: Default::default(),
                sender,
                focus: true,
            }),
            receiver,
        )
    }

    pub(super) fn ask_overwrite(&self, lines: Vec<String>) -> io::Result<overwrite::Answer> {
        let (sender, receiver) = mpsc::channel();
        self.wait_for_answer(
            Prompt::Overwrite(overwrite::Question {
                lines,
                sender,
                first: true,
            }),
            receiver,
        )
    }

    fn wait_for_answer<T>(&self, prompt: Prompt, receiver: mpsc::Receiver<T>) -> io::Result<T> {
        let owner = self.extraction.owner.get().ok_or_else(|| {
            io::Error::other(match prompt {
                Prompt::Destination(..) => "展開をキャンセルしました",
                Prompt::Password(_) => "暗号化された書庫です。パスワードを指定してください",
                Prompt::Overwrite(_) => "上書きを確認できないため中止しました",
            })
        })?;
        self.check()?;
        *self
            .extraction
            .prompt
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(prompt);
        // 受信待ちの間はロックを持たない。ウィンドウが閉じてワーカーしか
        // 所有していない場合にも、入力を待ち続けず一時出力を破棄する。
        while owner.strong_count() > 1 {
            self.check()?;
            match receiver.recv_timeout(std::time::Duration::from_millis(100)) {
                Ok(answer) => return Ok(answer),
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "展開を中止しました",
        ))
    }

    pub fn close_extract_prompt(&self, ui: &egui::Ui) {
        if self
            .extraction
            .prompt
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .is_some()
        {
            clear_input(ui);
        }
    }

    pub fn show_extract_prompt(&self, ui: &mut egui::Ui) -> bool {
        let mut pending = self
            .extraction
            .prompt
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let prompt = match pending.as_mut() {
            None => return false,
            Some(Prompt::Destination(draft, sender)) => {
                if draft.show(
                    ui,
                    sender,
                    self.extraction.collision == Some(Collision::Stop),
                ) {
                    pending.take();
                }
                return true;
            }
            Some(Prompt::Password(prompt)) => prompt,
            Some(Prompt::Overwrite(question)) => {
                if question.show(ui) {
                    pending.take();
                }
                return true;
            }
        };
        ui.label(&prompt.archive);
        ui.label(tr("この書庫のパスワードを入力してください。"));
        let edit = ui.add(
            egui::TextEdit::singleline(&mut *prompt.password)
                .id(password_id())
                .password(true)
                .desired_width(f32::INFINITY),
        );
        if std::mem::take(&mut prompt.focus) {
            edit.request_focus();
        }
        let enter = edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let valid = !prompt.password.is_empty();
        let mut submit = valid && enter;
        let mut cancel = false;
        ui.horizontal(|ui| {
            submit |= ui
                .add_enabled(valid, egui::Button::new(tr("展開を続ける")))
                .clicked();
            cancel = ui.button(tr("キャンセル")).clicked();
        });
        if cancel || submit {
            if cancel {
                self.cancelled.store(true, Relaxed);
            } else {
                let _ = prompt.sender.send(std::mem::take(&mut prompt.password));
            }
            pending.take();
            clear_input(ui);
        }
        true
    }

    pub(super) fn publish_extracted(
        &self,
        outputs: Vec<Output>,
        destination: &Path,
        archives: &[PathBuf],
    ) -> io::Result<OsString> {
        // 直接「ここに展開」等を選んだ場合も、対象があれば上書き可否を尋ねる。
        // 同名フォルダーの作成と対話なしの利用では従来どおり連番を優先する。
        let collision = self.extraction.collision.unwrap_or_else(|| {
            if self.extraction.owner.get().is_some() && self.mode != Mode::Extract {
                Collision::Ask
            } else {
                Collision::Number
            }
        });
        if collision == Collision::Ask {
            return self.publish_confirmed(outputs, destination, archives);
        }
        self.publish_new(outputs, destination, collision)
    }

    pub(super) fn publish_new(
        &self,
        outputs: Vec<Output>,
        destination: &Path,
        collision: Collision,
    ) -> io::Result<OsString> {
        if collision == Collision::Stop {
            // 書庫間の重複と展開先の既存項目を、先頭の項目を動かす前に調べる。
            let mut names = std::collections::HashSet::new();
            for (_, _, stem, ext) in &outputs {
                self.check()?;
                let mut name = stem.clone();
                name.push(ext);
                let name = name
                    .to_str()
                    .ok_or_else(|| io::Error::other("出力名を変換できません"))?;
                validate_name(name)?;
                if !names.insert(name.to_uppercase()) || destination.join(name).try_exists()? {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        crate::language::fill("同じ名前があるため展開を中止しました。{0}", name),
                    ));
                }
            }
        }
        self.check()?;
        self.finishing.store(true, Relaxed);
        let mut selected = None;
        let mut batch = outcome::Batch::default();
        for (n, (_, output, stem, ext)) in outputs.into_iter().enumerate() {
            // 「ここに展開」でできた直下のフォルダーも対象。拡張子を分離した出力はファイル。
            let grouped = ext.is_empty() && output.is_dir();
            let mut requested = stem.clone();
            requested.push(&ext);
            let name = if collision == Collision::Stop {
                // 事前確認後に同名項目が作られた場合も、上書きも削除もしない。
                fast_explorer::shell::move_without_replace(&output, &destination.join(&requested))
                    .map(|()| requested.clone())
                    .map_err(io::Error::other)
            } else {
                publish_unique(&output, destination, stem, &ext)
            };
            let name = match name {
                Ok(name) => name,
                Err(e) => {
                    batch.finish(self, true);
                    let message =
                        crate::language::fill("最上位の{0}件を展開後、出力に失敗しました。", n);
                    return Err(io::Error::other(format!(
                        "{message} {}  {e}",
                        destination.join(&requested).display()
                    )));
                }
            };
            if selected.is_none() {
                selected = Some(name.clone());
            }
            let numbered = name != requested;
            batch.record(destination, name, numbered, grouped);
        }
        batch.finish(self, false);
        selected.ok_or_else(|| io::Error::other("展開する項目がありません"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destination_switches_between_fresh_and_picked_and_rejects_invalid_names() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let parent = root.path();
        let mut draft = Destination::new(&parent.join("資料😀.v1.zip.001"));
        let leaf = OsString::from("資料😀.v1");
        let child = parent.join(&leaf);
        assert_eq!(draft.resolve()?, (parent.to_owned(), Some(leaf.clone())));
        assert!(!child.exists());
        fs::create_dir(&child)?;
        draft.pick(child.clone());
        assert_eq!(draft.resolve()?, (child.clone(), None));
        draft.edited();
        assert_eq!(draft.resolve()?, (parent.to_owned(), Some(leaf)));
        for invalid in [
            "CON.txt",
            "末尾.",
            "末尾 ",
            "不正:名前",
            r"未作成\子",
            r"資料😀.v1\..\別",
            r"資料😀.v1\.",
        ] {
            draft.text = parent.join(invalid).display().to_string();
            assert!(draft.resolve().is_err(), "{invalid}");
        }
        for invalid in [
            "",
            "relative",
            r"C:relative",
            r"C:\",
            r"\\.\C:\folder",
            r"\\?\GLOBALROOT\Device",
        ] {
            draft.text = invalid.into();
            assert!(draft.resolve().is_err(), "{invalid}");
        }
        assert_eq!(fs::read_dir(parent)?.count(), 1);
        Ok(())
    }

    #[test]
    fn typed_destination_publishes_only_valid_archives_and_never_reuses_a_folder() -> io::Result<()>
    {
        let root = tempfile::tempdir()?;
        let parent = root.path();
        let source = parent.join("資料.txt");
        fs::write(&source, b"original")?;
        let archive = parent.join(Job::new(Mode::Zip(1)).process(vec![source])?);
        let target = parent.join("新規😀");
        let unpack = |archive: &Path, collision| {
            let mut job = Job::new(Mode::Choose);
            job.extraction.collision = collision;
            job.process_at(&[archive.to_owned()], parent, Some("新規😀".into()))
        };
        let corrupt = parent.join("bad.zip");
        fs::write(&corrupt, b"bad archive")?;
        assert!(unpack(&corrupt, None).is_err());
        assert!(!target.exists());
        assert_eq!(unpack(&archive, None)?, "新規😀");
        fs::write(target.join("資料.txt"), b"existing")?;
        assert_eq!(
            unpack(&archive, Some(Collision::Stop)).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(unpack(&archive, None)?, "新規😀 (1)");
        assert_eq!(fs::read(target.join("資料.txt"))?, b"existing");
        assert_eq!(
            fs::read(parent.join("新規😀 (1)").join("資料.txt"))?,
            b"original"
        );
        Ok(())
    }

    // 実際の画面の代わりに、テスト用の回答だけを一件ずつ返す。
    fn answered(
        files: &[PathBuf],
        destination: &Path,
        on_prompt: impl FnOnce(&[String]) -> overwrite::Answer,
    ) -> io::Result<OsString> {
        let job = Arc::new(Job::new(Mode::Here));
        job.enable_prompts();
        std::thread::scope(|scope| {
            let background = job.clone();
            let worker = scope.spawn(move || background.process_to(files, destination));
            while !worker.is_finished() {
                if let Some(Prompt::Overwrite(q)) = job.extraction.prompt.lock().unwrap().take() {
                    let answer = on_prompt(&q.lines);
                    q.sender.send(answer).unwrap();
                    return worker.join().unwrap();
                }
                if job.start.elapsed().as_secs() > 20 {
                    job.cancelled.store(true, Relaxed);
                }
                std::thread::sleep(std::time::Duration::from_millis(3));
            }
            let result = worker.join().unwrap();
            panic!("上書き確認が表示されませんでした {result:?}")
        })
    }

    #[test]
    fn existing_tree_and_multiple_archives_ask_once_before_any_output() -> io::Result<()> {
        let input = tempfile::tempdir()?;
        let dest = tempfile::tempdir()?;
        let child = input.path().join("親");
        fs::create_dir(&child)?;
        fs::write(child.join("文書📚.txt"), "新版")?;
        fs::write(child.join("追加"), "新規")?;
        let other = input.path().join("別");
        fs::write(&other, "後半")?;
        let archives = [
            input
                .path()
                .join(Job::new(Mode::Zip(1)).process(vec![child])?),
            input
                .path()
                .join(Job::new(Mode::Seven(1)).process(vec![other])?),
        ];
        let root = dest.path();
        fs::create_dir(root.join("親"))?;
        let a = root.join(r"親\文書📚.txt");
        let b = root.join("別");
        fs::write(&a, "旧版")?;
        fs::write(&b, "既存")?;
        fs::write(root.join("親/保持"), "そのまま")?;
        let err = answered(&archives, root, |rows| {
            assert_eq!(rows.len(), 2);
            assert!(
                rows.iter()
                    .any(|s| s.contains("親.zip") && s.contains("文書📚.txt"))
            );
            assert!(rows.iter().any(|s| s.contains("別.7z")));
            overwrite::Answer::Cancel
        })
        .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        assert_eq!(fs::read_to_string(&a)?, "旧版");
        assert!(!root.join("親/追加").exists());

        let err = answered(&archives, root, |_| {
            fs::write(&b, "他のアプリが編集中").unwrap();
            overwrite::Answer::Replace
        })
        .unwrap_err();
        assert!(err.to_string().contains("変更"));
        assert!(!root.join("親/追加").exists());
        assert_eq!(fs::read_to_string(&a)?, "旧版");
        assert_eq!(fs::read_to_string(&b)?, "他のアプリが編集中");

        answered(&archives, root, |_| overwrite::Answer::Replace)?;
        assert_eq!(fs::read_to_string(&a)?, "新版");
        assert_eq!(fs::read_to_string(&b)?, "後半");
        assert_eq!(fs::read_to_string(root.join("親/追加"))?, "新規");
        assert_eq!(fs::read_to_string(root.join("親/保持"))?, "そのまま");
        assert_eq!(root.read_dir()?.count(), 2);
        assert_eq!(root.join("親").read_dir()?.count(), 3);
        answered(&archives, root, |_| overwrite::Answer::Number)?;
        assert!(root.join("親 (1)/追加").is_file());
        assert!(root.join("別 (1)").is_file());
        Ok(())
    }

    #[test]
    fn overwrite_rejects_same_version_edits_to_contents_and_named_streams() -> io::Result<()> {
        use crate::journal::Version;

        let input = tempfile::tempdir()?;
        let source = input.path().join("資料.txt");
        fs::write(&source, "new")?;
        for mode in [Mode::Zip(1), Mode::Seven(1)] {
            let archive = input
                .path()
                .join(Job::new(mode).process(vec![source.clone()])?);
            // 本体だけの編集、名前付きストリームの編集・追加・削除を独立に試す。
            for (before, after) in [
                (None, None),
                (Some("abc"), Some("xyz")),
                (None, Some("xyz")),
                (Some("abc"), None),
            ] {
                let dest = tempfile::tempdir()?;
                let target = dest.path().join("資料.txt");
                let stream = dest.path().join("資料.txt:extra");
                fs::write(&target, "old")?;
                if let Some(data) = before {
                    fs::write(&stream, data)?;
                }
                let version = Version::read(&target)?;
                let modified = fs::metadata(&target)?.modified()?;
                let result = answered(std::slice::from_ref(&archive), dest.path(), |_| {
                    match (before, after) {
                        (None, None) => fs::write(&target, "own").unwrap(),
                        (_, Some(data)) => fs::write(&stream, data).unwrap(),
                        (Some(_), None) => fs::remove_file(&stream).unwrap(),
                    }
                    // 更新日時を戻し、従来のファイルID・サイズ等の比較では見分けられない
                    // 変更を、確認ダイアログを開いている間に発生させる。
                    File::options()
                        .write(true)
                        .open(&target)
                        .unwrap()
                        .set_modified(modified)
                        .unwrap();
                    assert_eq!(Version::read(&target).unwrap(), version);
                    overwrite::Answer::Replace
                });
                result.unwrap_err();
                let changed_body = before.is_none() && after.is_none();
                let expected = if changed_body { "own" } else { "old" };
                assert_eq!(fs::read_to_string(&target)?, expected);
                if let Some(data) = after {
                    assert_eq!(fs::read_to_string(&stream)?, data);
                } else {
                    assert!(!stream.try_exists()?);
                }
                assert_eq!(dest.path().read_dir()?.count(), 1);
            }
        }
        Ok(())
    }

    #[test]
    fn overwrite_accepts_unchanged_destination_with_a_named_stream() -> io::Result<()> {
        let input = tempfile::tempdir()?;
        let source = input.path().join("資料.txt");
        fs::write(&source, "new")?;
        for mode in [Mode::Zip(1), Mode::Seven(1)] {
            let archive = input
                .path()
                .join(Job::new(mode).process(vec![source.clone()])?);
            let dest = tempfile::tempdir()?;
            let target = dest.path().join("資料.txt");
            fs::write(&target, "old")?;
            fs::write(dest.path().join("資料.txt:extra"), "abc")?;
            answered(&[archive], dest.path(), |_| overwrite::Answer::Replace)?;
            assert_eq!(fs::read_to_string(target)?, "new");
            assert_eq!(dest.path().read_dir()?.count(), 1);
        }
        Ok(())
    }

    #[test]
    fn overwrite_detects_an_exchanged_parent_and_a_late_new_file() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let folder = root.join("child");
        fs::create_dir(&folder)?;
        fs::write(folder.join("a"), "in")?;
        fs::write(folder.join("b"), "new")?;
        let zip = [root.join(Job::new(Mode::Zip(1)).process(vec![folder.clone()])?)];
        fs::write(folder.join("a"), "keep")?;
        fs::remove_file(folder.join("b"))?;
        assert!(
            answered(&zip, root, |_| {
                fs::write(folder.join("b"), "keep too").unwrap();
                overwrite::Answer::Replace
            })
            .is_err()
        );
        assert_eq!(fs::read_to_string(folder.join("a"))?, "keep");
        assert_eq!(fs::read_to_string(folder.join("b"))?, "keep too");
        assert!(
            answered(&zip, root, |_| {
                fs::rename(&folder, root.join("original")).unwrap();
                fs::create_dir(&folder).unwrap();
                overwrite::Answer::Replace
            })
            .is_err()
        );
        assert_eq!(folder.read_dir()?.count(), 0);
        assert_eq!(fs::read_to_string(root.join("original/a"))?, "keep");
        fs::write(folder.join("a"), "another")?;
        assert!(
            answered(&zip, root, |_| {
                fs::rename(&folder, root.join("second")).unwrap();
                fs::create_dir(&folder).unwrap();
                overwrite::Answer::Number
            })
            .is_err()
        );
        assert!(!root.join("child (1)").exists());
        assert_eq!(folder.read_dir()?.count(), 0);
        Ok(())
    }

    fn scripted(
        paths: &[PathBuf],
        dest: &Path,
        answers: &[&str],
    ) -> (io::Result<OsString>, Vec<String>) {
        let job = Arc::new(Job::new(Mode::Here));
        job.enable_prompts();
        let mut names = Vec::new();
        let result = std::thread::scope(|scope| {
            let background = job.clone();
            let worker = scope.spawn(move || background.process_to(paths, dest));
            while !worker.is_finished() {
                if let Some(Prompt::Password(prompt)) = job.extraction.prompt.lock().unwrap().take()
                {
                    let answer = answers.get(names.len());
                    names.push(prompt.archive);
                    if let Some(text) = answer {
                        prompt
                            .sender
                            .send(Zeroizing::new(text.to_string()))
                            .unwrap();
                    } else {
                        job.cancelled.store(true, Relaxed);
                    }
                }
                if job.start.elapsed().as_secs() > 30 {
                    job.cancelled.store(true, Relaxed);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            worker.join().unwrap()
        });
        (result, names)
    }

    #[test]
    fn different_passwords_and_cancellation_are_scoped_to_each_encrypted_archive() -> io::Result<()>
    {
        let input = tempfile::tempdir()?;
        let dest = tempfile::tempdir()?;
        let mut paths = Vec::new();
        for (name, password, mode) in [
            ("最初", "鍵1", Mode::Zip(1)),
            ("平文", "", Mode::Zip(0)),
            ("最後", "鍵2", Mode::Seven(1)),
        ] {
            let mut job = Job::new(mode);
            job.password.push_str(password);
            let file = input.path().join(name);
            fs::write(&file, name)?;
            paths.push(input.path().join(job.process(vec![file])?));
        }
        let (cancelled, names) = scripted(&paths, dest.path(), &["鍵1"]);
        assert_eq!(cancelled.unwrap_err().kind(), io::ErrorKind::Interrupted);
        assert_eq!(names, ["最初.zip", "最後.7z"]);
        assert_eq!(fs::read_dir(dest.path())?.count(), 0);

        let (result, names) = scripted(&paths, dest.path(), &["鍵1", "鍵2"]);
        result?;
        assert_eq!(names, ["最初.zip", "最後.7z"]);
        for name in ["最初", "平文", "最後"] {
            assert_eq!(fs::read_to_string(dest.path().join(name))?, name);
        }
        Ok(())
    }

    #[test]
    fn stop_on_conflict_checks_every_archive_before_publishing_any_item() -> io::Result<()> {
        let input = tempfile::tempdir()?;
        let dest = tempfile::tempdir()?;
        let mut paths = Vec::new();
        for name in ["最初", "二つ目"] {
            let file = input.path().join(name);
            fs::write(&file, name)?;
            paths.push(
                input
                    .path()
                    .join(Job::new(Mode::Zip(1)).process(vec![file])?),
            );
        }
        let job = || {
            let mut job = Job::new(Mode::Here);
            job.extraction.collision = Some(Collision::Stop);
            job
        };
        let duplicate = [paths[0].clone(), paths[0].clone()];
        let err = job().process_to(&duplicate, dest.path()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_dir(dest.path())?.count(), 0);
        let numbered = tempfile::tempdir()?;
        let automatic = Arc::new(Job::new(Mode::Here));
        automatic.enable_prompts();
        automatic.process_to(&duplicate, numbered.path())?;
        assert_eq!(
            fs::read_to_string(numbered.path().join("最初 (1)"))?,
            "最初"
        );
        let existing = dest.path().join("二つ目");
        fs::write(&existing, "元の内容")?;
        let err = job().process_to(&paths, dest.path()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&existing)?, "元の内容");
        assert!(!dest.path().join("最初").exists());
        let clear = tempfile::tempdir()?;
        job().process_to(&paths, clear.path())?;
        assert!(clear.path().join("二つ目").exists());
        Job::new(Mode::Here).process_to(&paths, dest.path())?;
        assert_eq!(fs::read_to_string(&existing)?, "元の内容");
        assert_eq!(
            fs::read_to_string(dest.path().join("二つ目 (1)"))?,
            "二つ目"
        );
        Ok(())
    }
}
