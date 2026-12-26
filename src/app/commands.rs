//! アドレスバーと「/」コマンドの補完。編集中の文字列はOSのシェルに渡さない。
use super::*;

const COMMANDS: &[(&str, &str)] = &[
    ("open ", "ファイルを既定のアプリで開く"),
    ("cd ", "フォルダーへ移動"),
    ("..", "親フォルダー"),
    ("~", "ユーザーフォルダー"),
    ("newtab ", "新しいタブ"),
    ("refresh", "一覧を更新"),
    ("filter ", "絞り込み"),
    ("find ", "絞り込み"),
    ("sort ", "並び替え"),
    (
        "view ",
        "表示形式（details / list / tiles / large / medium / small）",
    ),
    ("terminal", "ターミナルで開く"),
    ("split", "左右の分割を切り替え"),
    ("settings", "設定"),
    ("help", "コマンド一覧"),
];

#[derive(Clone)]
pub struct Choice {
    pub text: String,
    pub description: String,
}

#[derive(Default)]
pub struct Completion {
    generation: Generation,
    pending: Option<(Instant, String, bool)>,
    task: Option<Task>,
    pub choices: Arc<Vec<Choice>>,
    pub selected: Option<usize>,
}

fn unquote(text: &str) -> &str {
    text.trim().trim_matches('"')
}

fn resolve(base: Option<&Path>, value: &str) -> Option<PathBuf> {
    let value = unquote(value);
    if value.is_empty() {
        return None;
    }
    if fast_explorer::navigation::virtual_place(Path::new(value)).is_some() {
        return Some(value.into());
    }
    let mut expanded = OsString::new();
    let mut rest = value;
    while let Some((left, right)) = rest.split_once('%') {
        let Some((key, tail)) = right.split_once('%') else {
            break;
        };
        expanded.push(left);
        expanded.push(std::env::var_os(key).unwrap_or_else(|| format!("%{key}%").into()));
        rest = tail;
    }
    expanded.push(rest);
    let path = PathBuf::from(expanded);
    let path = if path.is_absolute() {
        path
    } else {
        let base = base?;
        if let Some(value) = path.to_str()
            && value.as_bytes().get(1) == Some(&b':')
        {
            if !base
                .to_str()?
                .get(..2)?
                .eq_ignore_ascii_case(value.get(..2)?)
            {
                return None;
            }
            base.join(value.get(2..)?)
        } else {
            base.join(path)
        }
    };
    std::path::absolute(path).ok()
}

fn paths(base: Option<&Path>, text: &str, prefix: &str, task: &Task) -> Vec<Choice> {
    let clean = unquote(text);
    let split = clean.rfind(['\\', '/']).map_or_else(
        || {
            if clean.as_bytes().get(1) == Some(&b':') {
                2
            } else {
                0
            }
        },
        |i| i + 1,
    );
    let (parent, part) = clean.split_at(split);
    let Some(folder) = (if parent.is_empty() {
        base.map(Path::to_owned)
    } else {
        resolve(base, parent)
    }) else {
        return Vec::new();
    };
    // サーバー名の入力途中に共有を探しに行かない。確定後に一覧側で取得する。
    if parent == r"\\" || fast_explorer::navigation::virtual_place(&folder).is_some() {
        return Vec::new();
    }
    let Ok(dir) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let part = part.to_lowercase();
    let mut found = Vec::<((bool, String), Choice)>::new();
    let directories_only = matches!(
        prefix
            .trim()
            .trim_start_matches('/')
            .to_ascii_lowercase()
            .as_str(),
        "cd" | "newtab"
    );
    // フォルダーを優先し、候補は最大10件だけ保持する。再帰検索はしない。
    for row in dir.flatten() {
        if task.is_cancelled() {
            return Vec::new();
        }
        let Some(name) = row.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let key = name.to_lowercase();
        if !key.starts_with(&part) {
            continue;
        }
        let Ok(info) = row.file_type() else { continue };
        let file = !info.is_dir();
        if file && directories_only {
            continue;
        }
        let key = (file, key);
        let i = found.partition_point(|(other, _)| other < &key);
        if i >= 10 {
            continue;
        }
        let path = row.path();
        let Some(path) = path.to_str() else { continue };
        let end = if file { "" } else { "\\" };
        let value = if path.contains(' ') || text.starts_with('"') {
            format!("\"{path}{end}\"")
        } else {
            format!("{path}{end}")
        };
        found.insert(
            i,
            (
                key,
                Choice {
                    text: format!("{prefix}{value}"),
                    description: if file {
                        format!("{name}    ファイル")
                    } else {
                        name
                    },
                },
            ),
        );
        found.truncate(10);
    }
    found.into_iter().map(|(_, c)| c).collect()
}

fn options(text: &str) -> Vec<Choice> {
    let key = text.trim_start_matches('/').to_ascii_lowercase();
    if let Some(part) = key.strip_prefix("sort ") {
        return ["name", "date", "type", "size"]
            .into_iter()
            .filter(|s| s.starts_with(part))
            .map(|s| Choice {
                text: format!("/sort {s}"),
                description: "並び替え".into(),
            })
            .collect();
    }
    COMMANDS
        .iter()
        .filter(|(name, _)| name.starts_with(&key))
        .map(|(name, desc)| Choice {
            text: format!("/{name}"),
            description: (*desc).into(),
        })
        .collect()
}

impl Completion {
    pub fn clear(&mut self) {
        self.generation.advance();
        if let Some(job) = self.task.take() {
            job.cancel();
        }
        self.pending = None;
        self.selected = None;
        self.choices = Arc::default();
    }

    pub fn change(&mut self, text: &str, command: bool) {
        self.clear();
        if command {
            self.choices = Arc::new(options(text));
            let command = text
                .trim_start_matches('/')
                .split_once(' ')
                .map(|(c, _)| c.to_ascii_lowercase());
            if !matches!(command.as_deref(), Some("cd" | "newtab" | "open")) {
                return;
            }
        }
        if !text.is_empty() {
            self.pending = Some((
                Instant::now() + Duration::from_millis(140),
                text.into(),
                command,
            ));
        }
    }

    pub fn poll(&mut self, base: Option<&Path>, ctx: &Workers) {
        let Some((due, _, _)) = self.pending.as_ref() else {
            return;
        };
        if let Some(wait) = due.checked_duration_since(Instant::now()) {
            ctx.ctx().request_repaint_after(wait);
            return;
        }
        let Some((_, text, command)) = self.pending.take() else {
            return;
        };
        let base = base.map(Path::to_owned);
        let ticket = self.generation.advance();
        self.task = Some(ctx.submit(
            move |token| {
                let offset = if command {
                    text.find(' ').map_or(0, |i| i + 1)
                } else {
                    0
                };
                let (prefix, part) = text.split_at(offset);
                Message::Suggestions(
                    ticket,
                    Arc::new(paths(base.as_deref(), part, prefix, &token)),
                )
            },
            Message::Suggestions(ticket, Arc::default()),
        ));
    }

    pub fn receive(&mut self, ticket: u64, rows: Arc<Vec<Choice>>) {
        if self.generation.accepts(ticket) {
            self.task = None;
            self.choices = rows;
            self.selected = None;
        }
    }

    pub fn step(&mut self, down: bool) {
        let n = self.choices.len();
        if n == 0 {
            return;
        }
        self.selected = Some(match (self.selected, down) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        });
    }
}

impl Explorer {
    pub(super) fn complete(&mut self, index: usize, submit: bool, ctx: &Workers) {
        let Some(choice) = self.completion.choices.get(index) else {
            return;
        };
        let text = choice.text.clone();
        let Some(edit) = self.edit.as_mut() else {
            return;
        };
        if !matches!(edit.kind, EditKind::Command | EditKind::Address) {
            return;
        }
        let command = matches!(edit.kind, EditKind::Command);
        self.edit_id = self.edit_id.wrapping_add(1);
        edit.id = self.edit_id;
        edit.text = text;
        self.completion.change(&edit.text, command);
        if submit && !edit.text.ends_with(' ') {
            self.submit(ctx);
        }
    }

    pub(super) fn address(&mut self, text: &str, ctx: &Workers) {
        if text.trim().is_empty() {
            self.navigate(PathBuf::new(), ctx);
        } else if let Some(path) = resolve(self.current().history.current(), text) {
            self.navigate_to(path, true, ctx);
        } else {
            self.note = "有効なパスを入力してください".into();
        }
    }

    pub(super) fn go(&mut self, text: &str, new_tab: bool, ctx: &Workers) {
        let Some(path) = resolve(self.current().history.current(), text) else {
            self.note = "有効なパスを入力してください".into();
            return;
        };
        if new_tab {
            self.add_tab(Some(path), ctx);
        } else {
            self.navigate(path, ctx);
        }
    }

    pub(super) fn execute(&mut self, text: &str, ctx: &Workers) {
        let text = text.trim().trim_start_matches('/');
        let (name, args) = text.split_once(' ').unwrap_or((text, ""));
        let args = unquote(args);
        let message = match name.to_ascii_lowercase().as_str() {
            "open" => {
                let Some(path) = resolve(self.current().history.current(), args) else {
                    self.note = "開くファイルを指定してください".into();
                    return;
                };
                Message::OpenRecent(path)
            }
            "cd" => return self.go(args, false, ctx),
            "newtab" if !args.is_empty() => return self.go(args, true, ctx),
            "newtab" => Message::AddTab,
            ".." => Message::Up,
            "~" => {
                if let Some(home) = self
                    .places
                    .0
                    .iter()
                    .find(|p| p.label == "ユーザーフォルダー")
                {
                    Message::Navigate(home.path.clone())
                } else {
                    return;
                }
            }
            "refresh" => Message::Refresh,
            "terminal" => Message::Action(Action::Terminal),
            "settings" => Message::Settings,
            "split" => Message::ToggleSplit,
            "filter" | "find" => {
                let tab = self.current();
                if tab.history.current().is_some() && !tab.loading {
                    tab.filter = args.into();
                    tab.request_order(ctx);
                }
                return;
            }
            "view" => {
                use view::grid::Mode;
                Message::ViewMode(match args.to_ascii_lowercase().as_str() {
                    "list" => Mode::List,
                    "tiles" => Mode::Tiles,
                    "icons" | "large" => Mode::Large,
                    "medium" => Mode::Medium,
                    "small" => Mode::Small,
                    "details" | "" => Mode::Details,
                    _ => {
                        self.note = "表示形式を確認してください（/help）".into();
                        return;
                    }
                })
            }
            "sort" => {
                let column = match args.to_ascii_lowercase().as_str() {
                    "name" | "" => Column::Name,
                    "date" => Column::Modified,
                    "size" => Column::Size,
                    "type" => Column::Kind,
                    _ => {
                        self.note = "sort に name / date / size / type を指定してください".into();
                        return;
                    }
                };
                Message::Sort(column)
            }
            "" | "help" => {
                self.options = Some(view::preferences::Dialog::help(
                    self.preferences,
                    self.background.design(),
                ));
                return;
            }
            _ => {
                self.note = "コマンドを確認してください（/help で一覧）".into();
                return;
            }
        };
        self.update(message, ctx);
    }
}

pub fn guide(ui: &mut egui::Ui) {
    ui.strong("コマンド（/ で入力）");
    for (name, description) in COMMANDS {
        ui.label(format!("/{name}    {description}"));
    }
    ui.label("sort は name / date / type / size を指定します。");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoted_paths_are_resolved_in_the_active_pane() {
        let base = Path::new(r"C:\親\フォルダー");
        assert_eq!(
            resolve(Some(base), r#""..\資料 1""#).unwrap(),
            Path::new(r"C:\親\資料 1")
        );
        assert_eq!(resolve(Some(base), "c:資料").unwrap(), base.join("資料"));
        assert_eq!(resolve(None, "relative"), None);
    }
    #[test]
    fn tab_completion_rejects_stale_results_and_wraps() {
        let mut state = Completion::default();
        let ticket = state.generation.advance();
        state.change("/sort ", true);
        state.receive(ticket, Arc::default());
        assert_eq!(state.choices.len(), 4);
        state.step(false);
        assert_eq!(state.selected, Some(3));
        state.step(true);
        assert_eq!(state.selected, Some(0));
    }
    #[test]
    fn address_can_reveal_a_file_without_opening_it() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR"));
        let task = Task::default();
        assert!(paths(Some(base), "Cargo.t", "/cd ", &task).is_empty());
        assert!(paths(Some(base), "Cargo.t", "/newtab ", &task).is_empty());
        let rows = paths(Some(base), "\"Cargo.t", "", &task);
        let text = &rows.first().unwrap().text;
        assert!(text.ends_with("Cargo.toml\""));
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.address(text, &workers);
        let end = Instant::now() + Duration::from_secs(10);
        while app.current().loading {
            assert!(Instant::now() < end);
            if let Some(msg) = workers.next() {
                app.update(msg, &workers)
            } else {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        assert_eq!(app.current().history.current(), Some(base));
        assert_eq!(app.current().single_path(), Some(base.join("Cargo.toml")));
        assert!(!app.busy);
    }
    #[test]
    fn path_suggestions_are_directories_and_can_be_cancelled() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR"));
        let task = Task::default();
        let choices = paths(Some(base), "sr", "/cd ", &task);
        assert!(
            choices
                .iter()
                .any(|c| c.text.starts_with("/cd ") && c.description == "src")
        );
        task.cancel();
        assert!(paths(Some(base), "sr", "", &task).is_empty());
    }
}
