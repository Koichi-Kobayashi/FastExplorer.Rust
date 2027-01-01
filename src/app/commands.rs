//! アドレスバーと「/」コマンドの補完。編集中の文字列はOSのシェルに渡さない。
use super::*;
use crate::language::{current, tr};
mod files;
#[cfg(test)]
mod path_tests;
pub use files::{CommandPrompt, Rows};

const COMMANDS: &[(&str, &str)] = &[
    ("open ", "エクスプローラーでファイルやフォルダーを開く"),
    ("cd ", "フォルダーへ移動"),
    ("..", "上位フォルダー"),
    ("~", "ユーザーフォルダー"),
    ("newtab ", "新しいタブ"),
    ("mkdir ", "新しいフォルダー"),
    ("touch ", "空のファイルを新規作成"),
    ("ren ", "名前を変更（旧名 新名）"),
    ("copy ", "コピー（元の名前 転送先）"),
    ("move ", "移動（元の名前 転送先）"),
    ("del ", "ごみ箱へ移動する前に確認"),
    ("select ", "一覧から名前やパターンで選択"),
    ("hidden", "隠しファイルの表示を切り替え"),
    ("refresh", "更新"),
    ("filter ", "絞り込み"),
    ("find ", "絞り込み"),
    ("sort ", "並べ替え"),
    ("view ", "表示形式"),
    ("cmd", "コマンドプロンプトで開く"),
    ("powershell", "PowerShell で開く"),
    ("terminal", "Windows Terminal で開く"),
    ("code", "Visual Studio Code で開く"),
    ("explorer", "エクスプローラーで表示"),
    ("split", "左右の分割を切り替え"),
    ("settings", "設定"),
    ("help", "コマンド一覧"),
];

// WPFのCommandBarServiceと合わせる。mv は同じ親での改名で、move とは異なる。
// open は引数の有無で処理が変わるため command_parts で扱う。
const ALIASES: &[(&str, &[&str])] = &[
    ("cd", &["chdir", "goto"]),
    ("..", &["up", "parent"]),
    ("~", &["home"]),
    ("mkdir", &["md", "newfolder"]),
    ("touch", &["new", "newfile"]),
    ("del", &["rm", "delete", "remove"]),
    ("ren", &["rename", "mv"]),
    ("copy", &["cp"]),
    ("find", &["search"]),
    ("filter", &["f"]),
    ("hidden", &["showhidden"]),
    ("powershell", &["ps"]),
    ("terminal", &["wt"]),
    ("code", &["vscode"]),
    ("select", &["sel"]),
    ("newtab", &["nt"]),
    ("refresh", &["r", "reload"]),
    ("help", &["?"]),
    ("settings", &["config", "preferences"]),
];

fn canonical(name: &str) -> &str {
    ALIASES
        .iter()
        .find_map(|&(key, aliases)| {
            aliases
                .iter()
                .any(|a| a.eq_ignore_ascii_case(name))
                .then_some(key)
        })
        .unwrap_or(name)
}

fn aliases(name: &str) -> &'static [&'static str] {
    ALIASES
        .iter()
        .find_map(|&(key, list)| (key == name.trim()).then_some(list))
        .unwrap_or_default()
}

#[derive(Clone)]
pub struct Choice {
    pub text: String,
    description: String,
    kind: ChoiceKind,
}

#[derive(Clone, Copy)]
enum ChoiceKind {
    Command,
    Folder,
    File,
}

impl Choice {
    // 候補の作成はワーカー側でも行うため、翻訳は表示直前のUIスレッドで行う。
    // 「名前」「コピー」などが実際の項目名だった場合、その文字列は変えない。
    pub fn label(&self) -> String {
        let description = match self.kind {
            ChoiceKind::Command => tr(&self.description).to_owned(),
            ChoiceKind::Folder => self.description.clone(),
            ChoiceKind::File => format!("{}    {}", self.description, tr("ファイル")),
        };
        if self.text.starts_with('/') {
            format!("{}    {description}", self.text)
        } else {
            description
        }
    }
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

// WPF の IsPathInput と同様に、単独のパスは空白もアポストロフィーも含めて1つの値。
// Rust では / から始まる組み込みコマンドがあるため、その名前だけを優先する。
fn direct_path(text: &str, completing: bool) -> Option<&str> {
    let explicit = |s: &str| {
        matches!(s.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z', b':', ..])
            || s.starts_with(['\\', '%'])
            || [r".\", r"..\", "./", "../"]
                .into_iter()
                .any(|p| s.starts_with(p))
            || fast_explorer::navigation::virtual_place(Path::new(s)).is_some()
    };
    let text = text.trim();
    // 「/」でコマンド欄を開き、続けてパスを貼り付けた場合も扱う。//server は UNC。
    let text = text
        .strip_prefix('/')
        .filter(|rest| !rest.starts_with('/') && (rest.starts_with(['"', '\'']) || explicit(rest)))
        .unwrap_or(text);
    let quoted = text.starts_with(['"', '\'']);
    let value = if quoted {
        let quote = text.chars().next()?;
        let rest = &text[1..];
        match rest.strip_suffix(quote) {
            Some(value) => value,
            None if completing => rest,
            None => return None,
        }
    } else {
        text
    };
    if value.contains('"') {
        return None;
    }
    if let Some(root) = value.strip_prefix('/') {
        let first = canonical(root.split(char::is_whitespace).next()?);
        if !quoted
            && (first.is_empty()
                || first.eq_ignore_ascii_case("L")
                || first.eq_ignore_ascii_case("R")
                || COMMANDS
                    .iter()
                    .any(|(name, _)| name.trim().eq_ignore_ascii_case(first)))
        {
            return None;
        }
        return Some(value);
    }
    explicit(value).then_some(value)
}

fn command_parts(text: &str) -> (&str, &str) {
    if let Some(path) = direct_path(text, false) {
        return ("cd", path);
    }
    let text = text.trim().trim_start_matches('/');
    let (name, args) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let args = args.trim_start();
    // 引数なしはどちらも現在地。ファイルを指定した場合だけ「開く」と「選択表示」が異なる。
    if name.eq_ignore_ascii_case("open") && args.is_empty() {
        ("explorer", "")
    } else {
        (canonical(name), args)
    }
}

fn expand_variables(value: &str) -> OsString {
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
    expanded
}

fn resolve(base: Option<&Path>, value: &str) -> Option<PathBuf> {
    use std::path::{Component, Prefix};
    let value = value.trim();
    // 補完中の開き引用符は paths で許す。確定時は閉じ忘れを別のパスとして扱わない。
    let value = match value.strip_prefix('"') {
        Some(rest) => rest.strip_suffix('"')?,
        None => value,
    };
    if fast_explorer::navigation::virtual_place(Path::new(value)).is_some() {
        return Some(value.into());
    }
    if value.is_empty() || value.contains('"') {
        return None;
    }
    let path = PathBuf::from(expand_variables(value));
    if fast_explorer::navigation::virtual_place(&path).is_some() {
        return Some(path);
    }
    let path = if path.is_absolute() {
        path
    } else {
        // プロセスの作業ディレクトリに依存させない。C:資料 は C ドライブの
        // タブに限って相対指定として扱う。パス全体をUTF-8に変換しない。
        let base = base.filter(|base| base.is_absolute())?;
        let mut parts = path.components();
        if let Some(Component::Prefix(from)) = parts.next() {
            let Component::Prefix(to) = base.components().next()? else {
                return None;
            };
            let Prefix::Disk(letter) = from.kind() else {
                return None;
            };
            let (Prefix::Disk(active) | Prefix::VerbatimDisk(active)) = to.kind() else {
                return None;
            };
            let relative = parts.as_path();
            if !active.eq_ignore_ascii_case(&letter)
                || matches!(relative.components().next(), Some(Component::Prefix(_)))
            {
                return None;
            }
            base.join(relative)
        } else {
            base.join(path)
        }
    };
    std::path::absolute(path).ok()
}

// 通常の移動や更新時のメッセージは保ち、入力からの移動だけ修正方法を先に表示する。
pub(super) fn load_error(target: Option<&Destination>, error: &io::Error) -> String {
    // 列挙側で付けた説明だけを表示言語へ変換し、Windows のエラー詳細は残す。
    let detail = || {
        let text = error.to_string();
        if error.raw_os_error().is_none()
            && matches!(
                text.as_str(),
                "フォルダーではありません" | "キャンセルされました"
            )
        {
            tr(&text).to_owned()
        } else {
            text
        }
    };
    let Some(Destination::Address(path)) = target else {
        return detail();
    };
    let hint = match error.kind() {
        io::ErrorKind::NotFound => "パスが見つかりません。入力を確認してください。{0}",
        io::ErrorKind::PermissionDenied => "アクセスが拒否されました。権限を確認してください。{0}",
        io::ErrorKind::NotADirectory => "指定したパスはフォルダーではありません。{0}",
        _ => return detail(),
    };
    crate::language::fill(hint, path.display())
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
        canonical(prefix.trim().trim_start_matches('/'))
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
                    description: name,
                    kind: if file {
                        ChoiceKind::File
                    } else {
                        ChoiceKind::Folder
                    },
                },
            ),
        );
        found.truncate(10);
    }
    found.into_iter().map(|(_, c)| c).collect()
}

// /R cd 資料、/cd /R 資料、/cd 資料 /R の3形式。引用符の中はパスの一部。
// 複数の指定は実行先を決められないので、先勝ちにせずエラーにする。
fn pane_option(input: &str) -> Result<Option<(bool, String)>, &'static str> {
    // /r 単独は更新。別のコマンドを伴う /R は従来どおり右ペイン指定。
    if input.eq_ignore_ascii_case("/r") || input.eq_ignore_ascii_case("r") {
        return Ok(None);
    }
    let mut quote = None;
    let mut start = 0;
    let mut option = None;
    for (index, ch) in input.char_indices().chain([(input.len(), ' ')]) {
        if let Some(mark) = quote {
            if ch == mark {
                quote = None;
            }
        } else if ch == '"' || (ch == '\'' && index == start) {
            quote = Some(ch);
        } else if ch.is_whitespace() {
            let word = &input[start..index];
            let flag = if start == 0 {
                word.strip_prefix('/').unwrap_or(word)
            } else {
                word.strip_prefix('/').unwrap_or_default()
            };
            if flag.eq_ignore_ascii_case("L") || flag.eq_ignore_ascii_case("R") {
                if option.is_some() {
                    return Err("操作するペインは1つだけ指定してください");
                }
                option = Some((flag.eq_ignore_ascii_case("R"), start, index));
            }
            start = index + ch.len_utf8();
        }
    }
    let routed = option.map(|(right, start, end)| {
        let mut value = input.to_owned();
        value.replace_range(start..end, "");
        (right, value.trim().to_owned())
    });
    let text = routed.as_ref().map_or(input, |(_, text)| text.as_str());
    if quote.is_some() && direct_path(text, false).is_none() {
        return Err("引用符を閉じてください");
    }
    Ok(routed)
}

fn options(text: &str) -> Vec<Choice> {
    if let Some((prefix, rest)) = text.split_once(char::is_whitespace)
        && matches!(prefix.to_ascii_lowercase().as_str(), "/l" | "/r")
    {
        let mut rows = command_options(rest.trim_start());
        for choice in &mut rows {
            choice.text = format!("{prefix} {}", choice.text.trim_start_matches('/'));
        }
        return rows;
    }
    command_options(text)
}

fn command_options(text: &str) -> Vec<Choice> {
    let key = text.trim_start_matches('/').to_ascii_lowercase();
    if let Some(part) = key.strip_prefix("sort ") {
        return ["name", "date", "type", "size"]
            .into_iter()
            .filter(|s| s.starts_with(part))
            .map(|s| Choice {
                text: format!("/sort {s}"),
                kind: ChoiceKind::Command,
                description: "並べ替え".into(),
            })
            .collect();
    }
    COMMANDS
        .iter()
        .filter(|(name, _)| {
            name.starts_with(&key) || aliases(name).iter().any(|s| s.starts_with(&key))
        })
        .map(|(name, desc)| Choice {
            text: format!("/{name}"),
            description: (*desc).into(),
            kind: ChoiceKind::Command,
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
                .map(|(c, _)| canonical(c).to_ascii_lowercase());
            if !matches!(
                command.as_deref(),
                Some("cd" | "newtab" | "open" | "code" | "explorer")
            ) && (!self.choices.is_empty() || direct_path(text, true).is_none())
            {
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
                if command && let Some(path) = direct_path(&text, true) {
                    let mut rows = paths(base.as_deref(), path, "", &token);
                    rows.retain(|c| matches!(c.kind, ChoiceKind::Folder));
                    return Message::Suggestions(ticket, Arc::new(rows));
                }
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
            // ロック中は別タブで移動先を読み込む。元の入力（相対パスや引用符を含む）を
            // 保持し、読み込み完了前に別の操作があればフォーカスを奪い返さない。
            let source = &self.tabs[self.active];
            let target = self.redirects.get(&source.id).unwrap_or(source);
            if matches!(target.pending, Some(Destination::Address(_))) {
                self.address_retry = Some((target.id, target.request, text.to_owned()));
            }
        } else {
            // ステータスでは前回の読み込みエラーより新しい入力の問題を優先する。
            self.current().error = None;
            self.note = tr("有効なパスを入力してください").into();
            self.begin_edit(EditKind::Address, text.to_owned());
        }
    }

    pub(super) fn finish_address(&mut self, id: u64, ticket: u64, failed: bool) {
        let Some((_, request, text)) = self
            .address_retry
            .take_if(|(target, request, _)| *target == id && request.accepts(ticket))
        else {
            return;
        };
        let source = &self.tabs[self.active];
        let target = self.redirects.get(&source.id).unwrap_or(source);
        if failed
            && self.edit.is_none()
            && !self.modal_open()
            && target.id == id
            && target.request == request
            && matches!(target.pending, Some(Destination::Address(_)))
        {
            self.begin_edit(EditKind::Address, text);
        }
    }

    pub(super) fn go(&mut self, text: &str, new_tab: bool, ctx: &Workers) {
        let Some(path) = resolve(self.current().history.current(), text) else {
            self.note = tr("有効なパスを入力してください").into();
            return;
        };
        if new_tab {
            self.add_tab(Some(path), ctx);
        } else {
            self.navigate(path, ctx);
        }
    }

    pub(super) fn execute(&mut self, text: &str, ctx: &Workers) {
        match pane_option(text.trim()) {
            Ok(Some((right, input))) => {
                self.pane_action = Some(PaneAction::Command { right, input })
            }
            Ok(None) => self.execute_here(text, ctx),
            Err(message) => self.note = tr(message).into(),
        }
    }

    pub(crate) fn execute_here(&mut self, text: &str, ctx: &Workers) {
        if self.busy || self.modal_open() || self.edit.is_some() {
            self.note = tr("操作が終わってから実行してください").into();
            return;
        }
        let (name, args) = command_parts(text);
        let name = name.to_ascii_lowercase();
        if matches!(
            name.as_str(),
            "mkdir" | "touch" | "del" | "ren" | "copy" | "move" | "hidden" | "select"
        ) {
            if let Err(error) = self.file_command(&name, args.trim(), ctx) {
                self.note = tr(&error).to_owned();
            }
            return;
        }
        let args = unquote(args);
        let message = match name.as_str() {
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
            "cmd" | "powershell" | "terminal" | "code" | "explorer" | "open" => {
                use shell::terminal::{Program, open_with};
                let program = match name.as_str() {
                    "cmd" => Program::Cmd,
                    "powershell" => Program::PowerShell,
                    "code" => Program::Code,
                    "open" => Program::Open,
                    "explorer" => Program::Explorer,
                    _ => Program::Terminal,
                };
                let base = self.current().history.current();
                let path = if program == Program::Open {
                    // 引用符だけの引数を現在地に読み替えない。
                    let Some(path) = resolve(base, args) else {
                        self.note = tr("開くファイルを指定してください").into();
                        return;
                    };
                    Some(path)
                } else if args.is_empty() {
                    base.map(Path::to_owned)
                } else if matches!(program, Program::Code | Program::Explorer) {
                    resolve(base, args)
                } else {
                    None
                };
                let Some(path) = path else {
                    self.note = tr("作業フォルダーと引数を確認してください").into();
                    return;
                };
                let language = current();
                self.run_background(
                    move || {
                        open_with(program, &path).map(|_| None).map_err(|e| {
                            language.setting_error("アプリを起動できませんでした（{0}）", &e)
                        })
                    },
                    false,
                    ctx,
                );
                return;
            }
            "settings" => Message::Settings,
            "split" => Message::ToggleSplit,
            "filter" | "find" => {
                let tab = self.current();
                if tab.history.current().is_some() && !tab.loading {
                    if args.is_empty() {
                        tab.grouping.scope = sections::Scope::All;
                    }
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
                    "content" => Mode::Content,
                    "details" | "" => Mode::Details,
                    _ => {
                        self.note = tr("表示形式を確認してください（/help）").into();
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
                        self.note =
                            tr("sort に name / date / size / type を指定してください").into();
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
                self.note = tr("コマンドを確認してください（/help で一覧）").into();
                return;
            }
        };
        self.update(message, ctx);
    }
}

pub fn guide(ui: &mut egui::Ui) {
    ui.strong(tr("コマンド（/ で入力）"));
    for (name, description) in COMMANDS {
        ui.horizontal_top(|ui| {
            // コマンドの長さにかかわらず説明の左端を揃える。
            ui.allocate_ui_with_layout(
                egui::vec2(108., 18.),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_width(108.);
                    ui.label(format!("/{}", name.trim_end()));
                    if !aliases(name).is_empty() {
                        ui.small(aliases(name).join(", "));
                    }
                },
            );
            ui.add(egui::Label::new(tr(description)).wrap());
        });
    }
    ui.add_space(6.);
    ui.label(format!(
        "{}    /L   /R     /R sort date",
        tr("ペインを指定")
    ));
    ui.label("/sort    name / date / type / size");
    ui.label("/view    details / list / tiles / large / medium / small / content");
    ui.label(r".\folder    ..\folder    C:\folder    %TEMP%");
    ui.label(format!(
        "/open    /explorer    {}",
        tr("エクスプローラーで表示")
    ));
    ui.label(r#"/open "file name.txt""#);
    ui.label("/select    *.txt    /select    file?.txt");
    ui.label(tr("空白入りの名前は二重引用符で囲みます。"));
    ui.label(tr(
        "削除する項目は一覧に表示されているとおりの名前で指定してください。",
    ));
    ui.label(tr("別のフォルダーからは、同一ボリューム内でファイルかフォルダーを1件ずつ移動できます。上書きや結合はできません。"));
    ui.label(r#"/move "sub\file name.txt" "new name.txt""#);
    ui.label(tr(
        "名前を変更するときは、元と同じフォルダーを指定してください。",
    ));
    ui.label(r#"/ren "old name.txt" "new name.txt"    /ren sub\old.txt new.txt"#);
    ui.label(tr(
        "別のフォルダーのファイルをコピーするときは、実行前に両方のパスを確認します。",
    ));
    ui.label(r#"/copy "sub\file name.txt" "new name.txt""#);
    ui.label(tr(
        "/mkdir は不足している親フォルダーも作成します。/touch は既存のフォルダーを指定してください。",
    ));
    ui.label(r#"/mkdir sub\new\folder    /touch ..\file.txt    /touch "%TEMP%\file.txt""#);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aliases_reuse_command_parsing_without_changing_quoted_paths_or_pane_flags() {
        for &(canonical, aliases) in ALIASES {
            for alias in aliases {
                let line = format!(r#"/{} "資料 1""#, alias.to_ascii_uppercase());
                assert_eq!(command_parts(&line), (canonical, r#""資料 1""#));
                assert!(
                    command_options(alias)
                        .iter()
                        .any(|c| c.text.trim() == format!("/{canonical}"))
                );
            }
        }
        assert_eq!(command_parts("/r"), ("refresh", ""));
        assert_eq!(pane_option("/r"), Ok(None));
        assert_eq!(pane_option("/R reload"), Ok(Some((true, "reload".into()))));
        assert_eq!(command_parts(r#""/rm""#), ("cd", "/rm"));
    }

    #[test]
    fn translated_command_errors_reach_the_status_for_each_language() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.tabs[0].history.visit(r"C:\資料".into());
        for language in crate::language::Language::all() {
            language.with_active(|| {
                for (command, key) in [
                    (r#"/open "nonexistent_probe"#, "引用符を閉じてください"),
                    ("/L cd /R", "操作するペインは1つだけ指定してください"),
                    (r#"/select "資料"abc"#, "引数の間に空白を入れてください"),
                    (r#"/select 資"料""#, "名前全体を二重引用符で囲んでください"),
                    (r#"/select """#, "引数を確認してください"),
                    (
                        "/sort unknown",
                        "sort に name / date / size / type を指定してください",
                    ),
                    ("/view unknown", "表示形式を確認してください（/help）"),
                ] {
                    app.execute(command, &workers);
                    assert_eq!(app.note, tr(key));
                    if language.code() != "ja-JP" {
                        assert_ne!(app.note, key);
                    }
                }
            });
        }
    }

    #[test]
    fn translates_command_descriptions_but_preserves_names_and_arguments() {
        use crate::language::Language;
        let previous = Language::parse("en-US").activate();
        let command = &options("/L sort da")[0];
        assert_eq!(command.label(), "/L sort date    Sort");
        let mut file = Choice {
            text: "コピー".into(),
            description: "コピー".into(),
            kind: ChoiceKind::File,
        };
        assert_eq!(file.label(), "コピー    File");
        file.kind = ChoiceKind::Folder;
        assert_eq!(file.label(), "コピー");
        for lang in Language::all().skip(1) {
            lang.activate();
            for &(_, description) in COMMANDS {
                assert_ne!(tr(description), description, "{}", lang.code());
            }
        }
        previous.activate();
    }
    #[test]
    fn command_options_route_only_unquoted_flags() {
        for text in ["/R cd 資料", "/cd /r 資料", "/cd 資料 /R"] {
            let (right, rest) = pane_option(text).unwrap().unwrap();
            assert!(right);
            assert_eq!(rest.trim_start_matches('/').replace("  ", " "), "cd 資料");
        }
        assert_eq!(pane_option(r#"/cd "C:\foo /R bar""#), Ok(None));
        assert!(pane_option("/L del a /r").is_err());
        assert!(pane_option(r#"/del "資料 /R"#).is_err());
        assert_eq!(options("/L sort da")[0].text, "/L sort date");
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.execute("/R refresh", &workers);
        assert!(
            matches!(app.pane_action,Some(PaneAction::Command{right:true,ref input}) if input=="refresh")
        );
    }

    #[test]
    fn quoted_paths_are_resolved_in_the_active_pane() {
        let base = Path::new(r"C:\親\フォルダー");
        assert_eq!(
            resolve(Some(base), r#""..\資料 1""#).unwrap(),
            Path::new(r"C:\親\資料 1")
        );
        assert_eq!(resolve(Some(base), "c:資料").unwrap(), base.join("資料"));
        assert_eq!(resolve(Some(base), "C:").as_deref(), Some(base));
        assert_eq!(
            resolve(Some(base), r"D:\資料").unwrap(),
            Path::new(r"D:\資料")
        );
        let tag = r#"tag:資料"1""#;
        assert_eq!(resolve(Some(base), tag).unwrap(), Path::new(tag));
        for invalid in [r"D:資料", r"C:D:資料", r#""資料"#, r#"資料""#, r#"資"料"#] {
            assert_eq!(resolve(Some(base), invalid), None, "{invalid}");
        }
        assert_eq!(resolve(Some(Path::new(r"\\server\share")), "C:資料"), None);
        assert_eq!(resolve(Some(Path::new("相対")), "資料"), None);
        assert_eq!(resolve(None, "relative"), None);
    }

    #[test]
    fn non_folder_and_cancelled_enumeration_follow_the_display_language() {
        let path = r"C:\資料\{0}😀.txt";
        let address = Destination::Address(path.into());
        let file = io::Error::new(io::ErrorKind::NotADirectory, "フォルダーではありません");
        let cancelled = io::Error::new(io::ErrorKind::Interrupted, "キャンセルされました");
        for language in crate::language::Language::all() {
            language.with_active(|| {
                let message = load_error(Some(&address), &file);
                assert!(message.ends_with(path));
                assert_eq!(message.matches(path).count(), 1);
                assert_eq!(
                    message.starts_with("指定したパス"),
                    language.code() == "ja-JP"
                );
                for error in [&file, &cancelled] {
                    let detail = load_error(Some(&Destination::Refresh), error);
                    assert_eq!(detail == error.to_string(), language.code() == "ja-JP");
                }
                // OS 由来の説明やパスは固定ラベルとして翻訳しない。
                assert_eq!(load_error(None, &io::Error::other("今日")), "今日");
            });
        }
    }

    #[test]
    fn address_errors_distinguish_denied_and_missing_only_for_address_input() {
        let path = Path::new(r"C:\確認 {0}\資料");
        let target = Destination::Address(path.into());
        let missing = io::Error::from_raw_os_error(3);
        let denied = io::Error::from_raw_os_error(5);
        for language in crate::language::Language::all() {
            language.with_active(|| {
                let not_found = load_error(Some(&target), &missing);
                let access = load_error(Some(&target), &denied);
                assert_ne!(not_found, access);
                assert!(not_found.ends_with(path.to_str().unwrap()));
                assert!(access.ends_with(path.to_str().unwrap()));
                if language.code() != "ja-JP" {
                    assert!(!not_found.contains("見つかりません"));
                    assert!(!access.contains("拒否"));
                }
            });
        }
        assert_eq!(
            load_error(Some(&Destination::Refresh), &denied),
            denied.to_string()
        );
        let other = io::Error::other("test");
        assert_eq!(load_error(Some(&target), &other), "test");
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
    fn address_failure_keeps_the_input_unless_focus_has_moved() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let workers = Workers::new(egui::Context::default());
        for locked in [false, true] {
            for lost_focus in [false, true] {
                let mut app = Explorer::create(None);
                app.current().history.visit(root.path().to_owned());
                app.current().locked = locked;
                let typed = r#""存在しない 資料""#;
                app.update(Message::EditAddress, &workers);
                app.update(Message::EditText(typed.into()), &workers);
                app.update(Message::Submit, &workers);
                assert!(app.address_retry.is_some());
                if lost_focus {
                    app.stop_typing();
                }
                let end = Instant::now() + Duration::from_secs(10);
                while app.current().loading || !app.redirects.is_empty() {
                    assert!(Instant::now() < end);
                    if let Some(msg) = workers.next() {
                        app.update(msg, &workers);
                    } else {
                        std::thread::sleep(Duration::from_millis(2));
                    }
                }
                assert_eq!(app.tabs.len(), 1);
                assert_eq!(app.current().history.current(), Some(root.path()));
                let note = app.current().error.as_deref().unwrap();
                assert!(
                    note.contains("見つかりません") && note.ends_with("存在しない 資料"),
                    "{note}"
                );
                assert_eq!(
                    app.edit.as_ref().map(|e| e.text.as_str()),
                    (!lost_focus).then_some(typed)
                );
                assert!(app.address_retry.is_none());
            }
        }
        Ok(())
    }

    #[test]
    fn address_invalid_without_a_base_can_be_corrected_in_place() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.current().error = Some("古い失敗".into());
        app.address("相対パス", &workers);
        assert!(app.current().error.is_none());
        assert!(
            matches!(app.edit, Some(Edit { kind: EditKind::Address, ref text, .. }) if text == "相対パス")
        );
        assert!(!app.note.is_empty());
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
