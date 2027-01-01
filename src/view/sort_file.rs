//! Spaceを続けて2回押したときの仕分け先。確定前はフォルダーを作らない。
use super::*;
use crate::file_drop::{self, Effect, Items, Transfer};

use crate::worker::{Task, Workers};
use std::sync::Arc;

#[derive(Clone)]
pub struct Candidate {
    name: String,
    path: PathBuf,
    group: &'static str,
    create: bool,
}

pub struct Dialog {
    source: PathBuf,
    choices: Vec<Candidate>,
    selected: Option<usize>,
    token: Arc<()>,
    pending: Option<Task>,
}

impl Drop for Dialog {
    fn drop(&mut self) {
        if let Some(task) = self.pending.take() {
            task.cancel();
        }
    }
}

impl Dialog {
    pub fn new(source: PathBuf, app: &Explorer) -> Self {
        let choices = Self::collect(&source, &app.library, &app.places.0, |_| true);
        Self {
            source,
            choices,
            selected: None,
            token: Arc::new(()),
            pending: None,
        }
    }

    // オフラインの共有を待つ間も「今日だけ」の選択やEscを受け付ける。
    // 確認前に選択した場合は、候補の順番が変わっても同じパスを選び直す。
    pub fn open(source: PathBuf, app: &Explorer, workers: &Workers) -> Self {
        let mut dialog = Self::new(source.clone(), app);
        let token = dialog.token.clone();
        let favorites = app.library.clone();
        let places = app.places.clone();
        // 確認処理が中断された場合も、未確認の保存先を確定候補として扱わない。
        let fallback = dialog
            .choices
            .iter()
            .filter(|c| c.create)
            .cloned()
            .collect();
        let language = crate::language::current();
        dialog.pending = Some(workers.submit(
            move |task| {
                let choices = language.with_active(|| {
                    Self::collect(&source, &favorites, &places.0, |p| {
                        !task.is_cancelled() && p.is_dir()
                    })
                });
                Message::SortFolders(token, Arc::new(choices))
            },
            Message::SortFolders(dialog.token.clone(), Arc::new(fallback)),
        ));
        dialog
    }

    pub fn accept(&mut self, token: &Arc<()>, choices: &[Candidate]) {
        if !Arc::ptr_eq(&self.token, token) || self.pending.take().is_none() {
            return;
        }
        let path = self
            .selected
            .and_then(|i| self.choices.get(i))
            .map(|c| &c.path);
        self.selected = path.and_then(|p| {
            choices
                .iter()
                .position(|c| file_drop::same_folder(&c.path, p))
        });
        self.choices = choices.to_vec();
    }

    fn collect(
        source: &std::path::Path,
        library: &crate::library::Library,
        places: &[fast_explorer::shell::Place],
        available: impl Fn(&std::path::Path) -> bool,
    ) -> Vec<Candidate> {
        let mut choices = Vec::<Candidate>::new();
        let mut add = |name: String, path: PathBuf, group, create| {
            if path.is_absolute()
                && !file_drop::blocked(source, &path)
                && !choices
                    .iter()
                    .any(|c| file_drop::same_folder(&c.path, &path))
                && (create || available(&path))
            {
                choices.push(Candidate {
                    name,
                    path,
                    group,
                    create,
                });
                return true;
            }
            false
        };
        let mut count = 0;
        for f in &library.favorites {
            if add(
                f.name.clone(),
                f.path.clone(),
                tr("よく使うフォルダー"),
                false,
            ) {
                count += 1;
                if count == 5 {
                    break;
                }
            }
        }
        let find = |name: &str| places.iter().find(|p| !p.cloud && p.label == name);
        if let Some(place) = find("ドキュメント") {
            add(
                tr(&place.label).to_owned(),
                place.path.clone(),
                tr("システムフォルダー"),
                false,
            );
        }
        if let Some(place) = find("デスクトップ") {
            let name = format!("{} ({})", tr("今日だけ"), crate::dates::today());
            let path = place.path.join(&name);
            add(name, path, tr("今日だけ"), true);
        }
        choices
    }

    fn confirmed(&self) -> Option<&Candidate> {
        let dest = self.choices.get(self.selected?)?;
        // 「今日だけ」は移動時に作る。既存フォルダーは存在を確認してから移動を許可する。
        (dest.create || self.pending.is_none()).then_some(dest)
    }

    fn transfer(&self) -> Option<Transfer> {
        let dest = self.confirmed()?;
        Some(Transfer {
            tab_probe: None,
            items: Items::Sort(self.source.clone(), dest.create),
            destination: dest.path.clone(),
            effect: Effect::Move,
        })
    }

    pub fn show(&mut self, ui: &Ui, out: &mut Vec<Message>) -> bool {
        let mut close = false;
        let mut submit = false;
        let response = egui::Modal::new(Id::unique("sort-file")).show(ui.ctx(), |ui| {
            let size = ui.ctx().content_rect().size();
            ui.set_width((size.x - 60.0).clamp(350.0, 540.0));
            ui.spacing_mut().item_spacing = vec2(8.0, 9.0);
            ui.horizontal(|ui| {
                ui.heading(tr("ファイルの仕分け"));
                if self.pending.is_some() {
                    ui.weak(tr("候補を確認中…"));
                }
            });
            ui.add(egui::Label::new(self.source.to_string_lossy().as_ref()).truncate())
                .on_hover_text(self.source.display().to_string());
            ui.separator();
            if self.pending.is_none() && self.choices.is_empty() {
                ui.label(tr("移動できる候補がありません"));
            }
            let direction = ui.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                    1
                } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                    -1
                } else {
                    0
                }
            });
            if direction != 0 && !self.choices.is_empty() {
                let last = self.choices.len() - 1;
                self.selected = Some(match self.selected {
                    None if direction < 0 => last,
                    None => 0,
                    Some(i) => i.saturating_add_signed(direction).min(last),
                });
            }
            ScrollArea::vertical()
                .max_height((size.y - 212.0).clamp(110.0, 335.0))
                .show(ui, |ui| {
                    let mut group = "";
                    for (i, choice) in self.choices.iter().enumerate() {
                        if group != choice.group {
                            group = choice.group;
                            ui.strong(group);
                        }
                        let selected = self.selected == Some(i);
                        let button = egui::Button::selectable(selected, &choice.name).truncate();
                        // 押してから離すまでに候補が入れ替わっても別の行を選ばない。
                        let b = ui
                            .push_id(&choice.path, |ui| {
                                ui.add_sized([ui.available_width() - 16.0, 32.0], button)
                                    .on_hover_text(choice.path.display().to_string())
                            })
                            .inner;
                        if b.clicked() {
                            self.selected = Some(i);
                        }
                        if direction != 0 && selected {
                            b.scroll_to_me(None);
                        }
                    }
                });
            ui.separator();
            if let Some(choice) = self.selected.and_then(|i| self.choices.get(i)) {
                ui.add(egui::Label::new(choice.path.to_string_lossy().as_ref()).truncate())
                    .on_hover_text(choice.path.display().to_string());
            } else if !self.choices.is_empty() {
                ui.weak(tr("移動先を選択してください"));
            }
            ui.horizontal(|ui| {
                submit = ui
                    .add_enabled(self.confirmed().is_some(), egui::Button::new(tr("移動")))
                    .clicked()
                    || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                close = ui.button(tr("キャンセル")).clicked();
            });
        });
        // should_close はEscを消費する。2回目の判定ではキーが残っていない。
        close |= response.should_close();
        if !close
            && submit
            && let Some(t) = self.transfer()
        {
            out.push(Message::DropFiles(t));
            return true;
        }
        close
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_drops_invalid_candidates_without_moving_to_the_next_row() -> std::io::Result<()> {
        let root = tempfile::tempdir()?;
        let parent = root.path().join("元");
        let source = parent.join("仕分け対象");
        let child = source.join("子");
        let missing = root.path().join("存在しない場所");
        let valid = root.path().join("有効");
        std::fs::create_dir_all(&child)?;
        std::fs::create_dir(&valid)?;
        let mut app = Explorer::create(None);
        let favorites = &mut Arc::get_mut(&mut app.library).unwrap().favorites;
        for path in [&parent, &source, &child, &missing, &valid, &valid] {
            favorites.push(crate::library::Favorite::new(path));
        }
        let mut dialog = Dialog::new(source.clone(), &app);
        dialog.pending = Some(Task::default());
        dialog.selected = Some(0);
        assert_eq!(dialog.choices.len(), 2);
        assert_eq!(dialog.choices[0].path, missing);
        assert!(dialog.transfer().is_none());
        let verified = Dialog::collect(&source, &app.library, &[], |p| p.is_dir());
        let token = dialog.token.clone();
        dialog.accept(&token, &verified);
        assert_eq!(dialog.choices.len(), 1);
        assert_eq!(dialog.choices[0].path, valid);
        assert_eq!(dialog.selected, None);
        assert!(dialog.transfer().is_none());
        // 残りの候補も消えた場合には、選択や移動操作を残さない。
        let mut empty = Dialog::new(source, &app);
        empty.pending = Some(Task::default());
        empty.selected = Some(0);
        let token = empty.token.clone();
        empty.accept(&token, &[]);
        assert!(empty.choices.is_empty() && empty.selected.is_none());
        assert!(empty.transfer().is_none());
        Ok(())
    }

    #[test]
    fn missing_favorites_are_replaced_without_changing_the_keyboard_target() -> std::io::Result<()>
    {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let mut app = Explorer::create(None);
        let favorites = &mut Arc::get_mut(&mut app.library).unwrap().favorites;
        for i in 0..6 {
            let path = root.join(format!("候補{i}"));
            if i != 0 {
                std::fs::create_dir(&path)?;
            }
            favorites.push(crate::library::Favorite::new(&path));
        }
        let workers = Workers::new(egui::Context::default());
        let mut dialog = Dialog::open(root.join("項目"), &app, &workers);
        dialog.selected = Some(2);
        let expected = dialog.choices[2].path.clone();
        assert!(dialog.transfer().is_none());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            if let Some(Message::SortFolders(token, result)) = workers.next() {
                dialog.accept(&Arc::new(()), &result);
                assert!(dialog.pending.is_some());
                dialog.accept(&token, &result);
                break;
            }
            assert!(std::time::Instant::now() < until);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(dialog.choices.len(), 5);
        assert_eq!(dialog.choices[4].name, "候補5");
        assert_eq!(dialog.selected, Some(1));
        assert_eq!(dialog.transfer().unwrap().destination, expected);
        Ok(())
    }

    #[test]
    fn confirmed_today_move_and_undo_use_only_a_private_desktop() -> std::io::Result<()> {
        let temp = tempfile::tempdir()?;
        let desktop = temp.path().join("仮のデスクトップ");
        std::fs::create_dir(&desktop)?;
        let source = temp.path().join("メモ.txt");
        std::fs::write(&source, b"example")?;
        let mut app = Explorer::create(None);
        app.places = Arc::new((
            vec![fast_explorer::shell::Place {
                label: "デスクトップ".into(),
                path: desktop.clone(),
                capacity: None,
                cloud: false,
                network: false,
            }],
            vec![],
        ));
        let mut dialog = Dialog::new(source.clone(), &app);
        dialog.selected = Some(0);
        let transfer = dialog.transfer().unwrap();
        assert_eq!(transfer.destination.parent(), Some(desktop.as_path()));
        assert!(!transfer.destination.exists());
        let dest = transfer.destination.join("メモ.txt");
        let Message::DropDone(outcome) = transfer.run(false) else {
            panic!("競合なし")
        };
        assert!(outcome.result.is_ok(), "{:?}", outcome.result);
        assert_eq!(std::fs::read(dest)?, b"example");
        let undo = crate::journal::replay(&outcome.history, false);
        assert_eq!(undo.done.len(), 1, "{}", undo.note());
        assert_eq!(std::fs::read(source)?, b"example");
        Ok(())
    }

    #[test]
    fn sort_choices_skip_self_and_do_not_create_today_folder() {
        let mut app = Explorer::create(None);
        let place = |label: &str, path: &str| fast_explorer::shell::Place {
            label: label.into(),
            path: path.into(),
            capacity: None,
            cloud: false,
            network: false,
        };
        app.places = std::sync::Arc::new((
            vec![
                place("ドキュメント", r"C:\資料"),
                place("デスクトップ", r"C:\机"),
            ],
            vec![],
        ));
        let mut dialog = Dialog::new(r"C:\資料\原稿.txt".into(), &app);
        assert_eq!(dialog.choices.len(), 1);
        assert!(dialog.transfer().is_none());
        dialog.pending = Some(Task::default());
        dialog.selected = Some(0);
        let action = dialog.transfer().unwrap();
        assert!(action.destination.starts_with(r"C:\机"));
        assert!(matches!(action.items, Items::Sort(_, true)));
        assert_eq!(action.effect, Effect::Move);
    }
}
