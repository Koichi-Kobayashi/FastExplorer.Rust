//! Spaceを続けて2回押したときの仕分け先。確定前はフォルダーを作らない。
use super::*;
use crate::file_drop::{self, Effect, Items, Transfer};

struct Candidate {
    name: String,
    path: PathBuf,
    group: &'static str,
    create: bool,
}

pub struct Dialog {
    source: PathBuf,
    choices: Vec<Candidate>,
    selected: Option<usize>,
}

impl Dialog {
    pub fn new(source: PathBuf, app: &Explorer) -> Self {
        let mut choices = Vec::<Candidate>::new();
        let mut add = |name: String, path: PathBuf, group, create| {
            if path.is_absolute()
                && !file_drop::blocked(&source, &path)
                && !choices
                    .iter()
                    .any(|c| file_drop::same_folder(&c.path, &path))
            {
                choices.push(Candidate {
                    name,
                    path,
                    group,
                    create,
                });
            }
        };
        // 保存済みの候補だけを使う。ネットワーク先の存在確認で画面を止めない。
        for f in app.library.favorites.iter().take(5) {
            add(f.name.clone(), f.path.clone(), "よく使うフォルダー", false);
        }
        let find = |name: &str| app.places.0.iter().find(|p| !p.cloud && p.label == name);
        if let Some(place) = find("ドキュメント") {
            add(
                place.label.clone(),
                place.path.clone(),
                "システムフォルダー",
                false,
            );
        }
        if let Some(place) = find("デスクトップ") {
            let name = format!("今日だけ ({})", crate::dates::today());
            let path = place.path.join(&name);
            add(name, path, "今日だけ", true);
        }
        Self {
            source,
            choices,
            selected: None,
        }
    }

    fn transfer(&self) -> Option<Transfer> {
        let dest = self.choices.get(self.selected?)?;
        Some(Transfer {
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
            ui.heading("ファイルの仕分け");
            ui.add(egui::Label::new(self.source.to_string_lossy().as_ref()).truncate())
                .on_hover_text(self.source.display().to_string());
            ui.separator();
            if self.choices.is_empty() {
                ui.label("移動できる候補がありません");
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
                        let b = ui
                            .add_sized([ui.available_width() - 16.0, 32.0], button)
                            .on_hover_text(choice.path.display().to_string());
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
            }
            ui.horizontal(|ui| {
                submit = ui
                    .add_enabled(self.selected.is_some(), egui::Button::new("移動"))
                    .clicked()
                    || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                close = ui.button("キャンセル").clicked();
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
        dialog.selected = Some(0);
        let action = dialog.transfer().unwrap();
        assert!(action.destination.starts_with(r"C:\机"));
        assert!(matches!(action.items, Items::Sort(_, true)));
        assert_eq!(action.effect, Effect::Move);
    }
}
