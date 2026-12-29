//! 展開中の入力は書庫ごとに受け渡す。全書庫の検証が終わるまでは公開しない。
use super::*;
use eframe::egui;
use std::sync::{Arc, Mutex, OnceLock, Weak, mpsc};
use zeroize::Zeroizing;

#[derive(Default)]
pub(super) struct Settings {
    pub(super) choose_destination: bool,
    pub(super) stop_on_conflict: bool,
    owner: OnceLock<Weak<Job>>,
    prompt: Mutex<Option<Prompt>>,
}

struct Prompt {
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
    pub(super) fn enable_prompts(self: &Arc<Self>) {
        self.extraction.owner.get_or_init(|| Arc::downgrade(self));
    }

    pub(super) fn ask_password(&self, source: &Path) -> io::Result<Zeroizing<String>> {
        let owner = self.extraction.owner.get().ok_or_else(|| {
            io::Error::other("暗号化された書庫です。パスワードを指定してください")
        })?;
        self.check()?;
        let (sender, receiver) = mpsc::channel();
        *self
            .extraction
            .prompt
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(Prompt {
            archive: source
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            password: Default::default(),
            sender,
            focus: true,
        });
        // 受信待ちの間はロックを持たない。ウィンドウが閉じてワーカーしか
        // 所有していない場合にも、入力を待ち続けず一時出力を破棄する。
        while owner.strong_count() > 1 {
            self.check()?;
            match receiver.recv_timeout(std::time::Duration::from_millis(100)) {
                Ok(password) => return Ok(password),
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
        let Some(prompt) = pending.as_mut() else {
            return false;
        };
        ui.label(&prompt.archive);
        ui.label("この書庫のパスワードを入力してください。");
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
                .add_enabled(valid, egui::Button::new("展開を続ける"))
                .clicked();
            cancel = ui.button("キャンセル").clicked();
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
        outputs: Vec<(PathBuf, OsString, String)>,
        destination: &Path,
    ) -> io::Result<OsString> {
        if self.extraction.stop_on_conflict {
            // 書庫間の重複と展開先の既存項目を、先頭の項目を動かす前に調べる。
            let mut names = std::collections::HashSet::new();
            for (_, stem, ext) in &outputs {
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
                        format!("同じ名前があるため展開を中止しました。{name}"),
                    ));
                }
            }
        }
        self.check()?;
        self.finishing.store(true, Relaxed);
        let mut selected = None;
        for (n, (output, mut stem, ext)) in outputs.into_iter().enumerate() {
            let name = if self.extraction.stop_on_conflict {
                // 事前確認後に同名項目が作られた場合も、上書きも削除もしない。
                stem.push(ext);
                fast_explorer::shell::move_without_replace(&output, &destination.join(&stem))
                    .map(|()| stem)
                    .map_err(io::Error::other)
            } else {
                publish_unique(&output, destination, stem, &ext)
            }
            .map_err(|e| {
                io::Error::other(format!("最上位の{n}件を展開後、出力に失敗しました。{e}"))
            })?;
            selected.get_or_insert(name);
        }
        selected.ok_or_else(|| io::Error::other("展開する項目がありません"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 実際の画面の代わりに、テスト用の回答だけを一件ずつ返す。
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
                if let Some(prompt) = job.extraction.prompt.lock().unwrap().take() {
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
            job.extraction.stop_on_conflict = true;
            job
        };
        let duplicate = [paths[0].clone(), paths[0].clone()];
        let err = job().process_to(&duplicate, dest.path()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_dir(dest.path())?.count(), 0);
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
