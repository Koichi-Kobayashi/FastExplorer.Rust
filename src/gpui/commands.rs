//! 「/」の候補と実行。候補は入力欄を補うだけで、Enter で確定するまで操作しない。
use super::{Action, Command, Explorer, Palette, Panel, line};
use crate::gui::columns::Mode;
use crate::{completion::resolve, language::tr};
use fast_explorer::{
    entries::{self, Column},
    shell::{
        self, Operation,
        terminal::{Program, open_with},
    },
};
use gpui::{
    Context, Div, Focusable, KeyDownEvent, ScrollStrategy, Window, div, prelude::*, px, rgb,
};
use std::{ffi::OsStr, path::PathBuf, sync::Arc};

#[derive(Default)]
pub(super) struct State {
    selected: Option<usize>,
    error: Option<String>,
    // 選択検索の実行中に別のコマンドを入力したら、古い結果を適用しない。
    request: Option<Arc<()>>,
}

const VIEWS: [(&str, Mode); 6] = [
    ("details", Mode::Details),
    ("list", Mode::List),
    ("tiles", Mode::Tiles),
    ("large", Mode::Large),
    ("medium", Mode::Medium),
    ("small", Mode::Small),
];

fn view_mode(value: &str) -> Option<Mode> {
    if value.is_empty() {
        return Some(Mode::Details);
    }
    if value.eq_ignore_ascii_case("icons") {
        return Some(Mode::Large);
    }
    VIEWS
        .into_iter()
        .find_map(|(key, mode)| value.eq_ignore_ascii_case(key).then_some(mode))
}

const COMMANDS: &[(&str, &str)] = &[
    ("open ", "ファイルを既定のアプリで開く"),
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

// 通常版と同じ別名を補完と実行の両方で使う。mv は同じ場所での改名。
// ごみ箱への移動は、従来どおり明示的な /del だけで受け付ける。
const ALIASES: &[(&str, &[&str])] = &[
    ("cd", &["chdir", "goto"]),
    ("..", &["up", "parent"]),
    ("~", &["home"]),
    ("mkdir", &["md", "newfolder"]),
    ("touch", &["new", "newfile"]),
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

fn alias_target(word: &str) -> Option<&'static str> {
    ALIASES.iter().find_map(|&(name, aliases)| {
        aliases
            .iter()
            .any(|alias| alias.eq_ignore_ascii_case(word))
            .then_some(name)
    })
}

fn aliases(name: &str) -> &'static [&'static str] {
    ALIASES
        .iter()
        .find_map(|&(cmd, list)| (cmd == name.trim_end()).then_some(list))
        .unwrap_or_default()
}

const HELP: [&str; 5] = [
    "↑ ↓ で選択、Tab で補完、Enter で実行",
    "/L または /R でペインを指定　例　/R sort date",
    "/select *.txt　　/filter 写真　　/view details",
    "/copy と /move の宛先は既存のフォルダーです",
    r#"/ren "old name.txt" "new name.txt"　確定は編集欄で Enter"#,
];

const SORT_HINT: &str = "sort に name / date / type / size / tags を指定してください";
const VIEW_HINT: &str =
    "view に details / list / tiles / large / medium / small を指定してください";

impl State {
    // 構文・ファイル名の検査結果は表示時に翻訳する。入力した名前や補完候補には触れない。
    fn error_label(&self) -> Option<String> {
        self.error.as_deref().map(|key| tr(key).to_owned())
    }
}

fn choices(input: &str) -> Vec<(String, &'static str)> {
    let text = input.trim_start().to_ascii_lowercase();
    let text = text.strip_prefix('/').unwrap_or(&text);
    // /r 単独は更新の別名。空白を続けて /R と入力したときだけ右ペインの候補にする。
    let (prefix, key) = match text.split_once(char::is_whitespace) {
        None if text == "l" => ("/L ", ""),
        Some((side @ ("l" | "r"), rest)) => {
            let rest = rest.trim_start();
            (
                if side == "l" { "/L " } else { "/R " },
                rest.strip_prefix('/').unwrap_or(rest),
            )
        }
        _ => ("/", text),
    };
    let key = if key.trim() == "help" { "" } else { key };
    let exact_alias = alias_target(key);
    let mut options = Vec::new();
    for &(name, description) in COMMANDS {
        if let Some(arg) = key.strip_prefix(name)
            && matches!(name, "sort " | "view ")
        {
            let modes = VIEWS.map(|(key, _)| key);
            let values: &[&str] = if name == "sort " {
                &["name", "date", "type", "size", "tags"]
            } else {
                &modes
            };
            for &v in values.iter().filter(|v| v.starts_with(arg.trim_start())) {
                options.push((format!("{prefix}{name}{v}"), description));
            }
        } else if exact_alias == Some(name.trim_end()) {
            // /new を Tab 補完したときは、前方一致の /newtab よりも /touch を優先する。
            options.insert(0, (format!("{prefix}{name}"), description));
        } else if name.starts_with(key) || aliases(name).iter().any(|alias| alias.starts_with(key))
        {
            options.push((format!("{prefix}{name}"), description));
        }
    }
    options
}

struct Parsed<'a> {
    right: Option<bool>,
    name: String,
    args: Vec<&'a str>,
}

impl Parsed<'_> {
    fn writes_to_right_pane(&self) -> bool {
        self.right == Some(true)
            && matches!(
                self.name.as_str(),
                "del" | "ren" | "copy" | "move" | "mkdir" | "touch"
            )
    }
}

// 引用符の内側の /L や /R はそのまま検索文字列・パスとして扱う。
fn parse(mut text: &str) -> Result<Parsed<'_>, &'static str> {
    let mut right = None;
    let mut words = Vec::new();
    text = text.trim();
    let refresh = text.eq_ignore_ascii_case("/r");
    while !text.is_empty() {
        if let Some(quote) = text.chars().next().filter(|c| matches!(c, '"' | '\'')) {
            let (value, tail) = text[1..]
                .split_once(quote)
                .ok_or("引用符を閉じてください")?;
            if !tail.is_empty() && !tail.starts_with(char::is_whitespace) {
                return Err("引数の間に空白を入れてください");
            }
            if words.is_empty() {
                // /R "md" のような引用されたパスを操作名と解釈しない。
                return Err("コマンドと引数を確認してください（/help で一覧）");
            }
            words.push(value);
            text = tail.trim_start();
        } else {
            let end = text.find(char::is_whitespace).unwrap_or(text.len());
            let word = &text[..end];
            if word.contains('"') {
                return Err("名前全体を二重引用符で囲んでください");
            }
            if !refresh && (word.eq_ignore_ascii_case("/L") || word.eq_ignore_ascii_case("/R")) {
                if right.replace(word.eq_ignore_ascii_case("/R")).is_some() {
                    return Err("操作するペインは1つだけ指定してください");
                }
            } else {
                words.push(word);
            }
            text = text[end..].trim_start();
        }
    }
    let mut words = words.into_iter();
    let word = words.next().unwrap_or_default();
    // 先頭の / は一つだけ取り除く。//md などの共有パスを別名に変換しない。
    let word = word.strip_prefix('/').unwrap_or(word);
    let name = alias_target(word).unwrap_or(word).to_ascii_lowercase();
    Ok(Parsed {
        right,
        name,
        args: words.collect(),
    })
}

fn program(name: &str) -> Option<Program> {
    Some(match name {
        "cmd" => Program::Cmd,
        "powershell" => Program::PowerShell,
        "terminal" => Program::Terminal,
        "code" => Program::Code,
        "explorer" => Program::Explorer,
        _ => return None,
    })
}

impl Explorer {
    fn set_slash(&mut self, value: String, window: &mut Window, cx: &mut Context<Self>) {
        self.panels.slash = State::default();
        self.panels.search.update(cx, |field, cx| {
            field.set_text(value, cx);
            window.focus(&field.focus_handle(cx), cx);
        });
        cx.notify();
    }

    pub(super) fn slash_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if self.panels.current.is_none()
            && self.focus.is_focused(window)
            && key == "/"
            && !modifiers.control
            && !modifiers.alt
            && !event.is_held
            && !self.ops.blocks_refresh()
        {
            self.commands_panel(window, cx);
            self.set_slash("/".into(), window, cx);
        } else if self.panels.current == Some(Panel::Commands)
            && matches!(key, "up" | "down" | "tab")
        {
            let input = self.panels.search.read(cx).text();
            if !input.trim_start().starts_with('/') {
                return false;
            }
            let options = choices(input);
            let n = options.len();
            if n > 0 {
                let selected = self.panels.slash.selected;
                if key == "tab" {
                    if let Some((text, _)) = options.into_iter().nth(selected.unwrap_or_default()) {
                        self.set_slash(text, window, cx);
                    }
                } else {
                    self.panels.slash.selected = Some(if key == "up" {
                        (selected.unwrap_or(0) + n - 1) % n
                    } else {
                        selected.map_or(0, |i| (i + 1) % n)
                    });
                    cx.notify();
                }
            }
        } else {
            return false;
        }
        cx.stop_propagation();
        true
    }

    pub(super) fn slash_options(&self, p: Palette, cx: &mut Context<Self>) -> Div {
        let input = self.panels.search.read(cx).text();
        let selected = self.panels.slash.selected;
        let mut panel = div().flex().flex_col().gap(px(3.)).flex_none();
        if let Some(error) = self.panels.slash.error_label() {
            panel = panel.child(div().text_color(rgb(p.accent)).child(error));
        }
        let rows = choices(input);
        if input.trim() == "/" || input.trim().eq_ignore_ascii_case("/help") || rows.is_empty() {
            for hint in HELP.map(tr) {
                panel = panel.child(div().text_color(rgb(p.sub)).child(hint));
            }
        }
        let offset = selected.unwrap_or_default().saturating_sub(5);
        for (i, (text, description)) in rows.into_iter().enumerate().skip(offset) {
            let label = format!("{text}　　{}", tr(description));
            panel = panel.child(
                line(i, label, p)
                    .when(selected == Some(i), |d| d.bg(rgb(p.select)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.set_slash(text.clone(), window, cx)
                    })),
            );
        }
        panel
    }

    pub(super) fn submit_slash(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !text.starts_with('/') {
            return false;
        }
        if let Some(i) = self.panels.slash.selected
            && let Some((value, _)) = choices(self.panels.search.read(cx).text())
                .into_iter()
                .nth(i)
        {
            self.set_slash(value, window, cx);
            return true;
        }
        match parse(text) {
            Err(error) => {
                self.panels.slash.error = Some(error.into());
                cx.notify();
            }
            Ok(cmd) if cmd.name.is_empty() || cmd.name == "help" => {
                self.set_slash("/help".into(), window, cx)
            }
            Ok(cmd)
                if cmd.writes_to_right_pane()
                    && !self.layout.secondary
                    && (!self.layout.shown || self.layout.right.is_none()) =>
            {
                // 隠れた右ペインの代わりに左側の同名ファイルを書き換えない。
                self.panels.slash.error = Some("右ペインを開いてください（/split）".into());
                cx.notify();
            }
            Ok(cmd) => {
                self.close_panel(window, cx);
                match cmd.right {
                    Some(false) if self.layout.secondary => {
                        cx.emit(crate::gui::split::Event::Command(text.to_owned()))
                    }
                    Some(true) if self.layout.shown && !self.layout.secondary => {
                        if let Some(right) = &self.layout.right {
                            right.update(cx, |pane, cx| pane.slash_left(text, window, cx));
                        }
                    }
                    _ => self.slash_left(text, window, cx),
                }
            }
        }
        true
    }

    /// ペインを決めた後にのみ相対パスや選択中の一覧を解釈する。
    pub(in crate::gui) fn slash_left(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.ops.blocks_refresh()
            || self.packing.modal()
            || self.panels.current.is_some()
            || self.editing
        {
            return;
        }
        let Ok(command) = parse(text) else { return };
        self.focus_list(window, cx);
        if let Err(message) = self.execute_slash(command, window, cx) {
            self.commands_panel(window, cx);
            self.set_slash(text.into(), window, cx);
            self.panels.slash.error = Some(message);
            cx.notify();
        }
    }

    fn execute_slash(
        &mut self,
        cmd: Parsed<'_>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let base = self.tab().history.current();
        let name = cmd.name.as_str();
        let args = cmd.args.as_slice();
        let value = args.join(" ");
        let path = || resolve(base, &value).ok_or("有効なパスを入力してください");
        match (name, args) {
            ("cd", [_, ..]) => self.go(Action::Visit(path()?), cx),
            ("newtab", []) => self.add(PathBuf::new(), window, cx),
            ("newtab", _) => self.add(path()?, window, cx),
            ("open", [_, ..]) => {
                let file = path()?;
                if !file.is_absolute() {
                    return Err("開くファイルを指定してください".into());
                }
                self.run_shell(Operation::Open(file), cx);
            }
            ("..", []) => self.go(Action::Up, cx),
            ("~", []) => {
                let user = self
                    .places
                    .iter()
                    .find(|p| p.label == "ユーザーフォルダー")
                    .ok_or("ユーザーフォルダーを取得できません")?;
                self.go(Action::Visit(user.path.clone()), cx);
            }
            ("refresh", []) => self.go(Action::Refresh, cx),
            ("hidden", []) => self.go(Action::ToggleHidden, cx),
            ("split", []) => self.split(window, cx),
            ("settings", []) => self.settings(window, cx),
            ("filter" | "find", _) if base.is_some() => {
                self.filter
                    .update(cx, |field, cx| field.set_text(value.clone(), cx));
                self.go(Action::Filter(value), cx);
            }
            ("sort", _) => {
                let column = match value.to_ascii_lowercase().as_str() {
                    "" | "name" => Column::Name,
                    "date" => Column::Modified,
                    "type" => Column::Kind,
                    "size" => Column::Size,
                    "tags" => Column::Tags,
                    _ => return Err(SORT_HINT.into()),
                };
                self.go(Action::Sort(column), cx);
            }
            ("view", _) => {
                let mode = view_mode(&value).ok_or(VIEW_HINT)?;
                self.display_mode(mode, cx);
            }
            ("select", [] | ["*"]) if base.is_some() => self.pages[self.active].tab.select_all(),
            ("select", [pattern]) if base.is_some() => self.select_pattern(pattern, cx),
            ("mkdir" | "touch", [leaf]) if self.can_operate(Command::NewFile) => {
                shell::validate_name(leaf).map_err(|e| e.to_string())?;
                self.create_named((*leaf).into(), name == "mkdir", cx);
            }
            ("del", [leaf]) | ("ren" | "copy" | "move", [leaf, _])
                if self.can_operate(Command::NewFile) =>
            {
                self.file_slash(name, leaf, args.get(1).copied(), window, cx)?;
            }
            _ if let Some(program) = program(name) => {
                // ターミナルには引数を渡さない。既知のアプリに作業フォルダーだけを指定する。
                let target = if args.is_empty() {
                    base.ok_or("フォルダーを開いてください")?.to_owned()
                } else if matches!(program, Program::Code | Program::Explorer) {
                    path()?
                } else {
                    return Err("ターミナルへの引数は指定できません".into());
                };
                self.open_program(program, target, cx);
            }
            _ => return Err("コマンドと引数を確認してください（/help で一覧）".into()),
        }
        cx.notify();
        Ok(())
    }

    fn file_slash(
        &mut self,
        name: &str,
        leaf: &str,
        other: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        shell::validate_name(leaf).map_err(|e| e.to_string())?;
        let tab = self.tab();
        // 書き換えを伴う操作では、部分一致や一覧にないファイルを対象にしない。
        let row = (0..tab.len())
            .find(|&i| tab.entry(i).is_some_and(|e| e.name == OsStr::new(leaf)))
            .ok_or("表示中の項目名と一致しません")?;
        let path = tab.path().join(leaf);
        let destination = match (name, other) {
            ("ren", Some(new)) => {
                shell::validate_name(new).map_err(|e| e.to_string())?;
                None
            }
            ("copy" | "move", Some(to)) => Some(
                resolve(Some(tab.path()), to)
                    .filter(|p| p.is_absolute())
                    .ok_or("転送先を確認してください")?,
            ),
            _ => None,
        };
        let page = &mut self.pages[self.active];
        page.tab.select(row, false, false);
        page.scroll.scroll_to_item(
            page.tab.line(row) / self.columns.items_per_row(),
            ScrollStrategy::Nearest,
        );
        match (name, other, destination) {
            ("del", None, _) => self.operation(Command::Recycle, window, cx),
            ("ren", Some(new), _) => self.suggest_rename(new.into(), window, cx),
            ("copy" | "move", _, Some(to)) => {
                self.confirm_drop(vec![path], to, name == "move", window, cx)
            }
            _ => return Err("引数を確認してください".into()),
        }
        Ok(())
    }

    fn select_pattern(&mut self, pattern: &str, cx: &mut Context<Self>) {
        let (entries, visible) = self.tab().visible_snapshot();
        let id = self.tab().id;
        let prior = self.tab().selection_snapshot().1;
        let token = Arc::new(());
        self.panels.slash.request = Some(token.clone());
        let query = pattern.to_owned();
        let task = cx.background_spawn(async move {
            let matches = entries::filter_indices(&entries, &visible, &query, || {
                Arc::strong_count(&token) == 1
            });
            let mut matched = matches.iter().peekable();
            let indices = visible
                .iter()
                .enumerate()
                .filter_map(|(row, index)| matched.next_if(|i| *i == index).map(|_| row))
                .collect::<Vec<_>>();
            (token, visible, indices)
        });
        cx.spawn(async move |this, cx| {
            let (token, visible, rows) = task.await;
            let _ = this.update(cx, |this, cx| {
                if !this
                    .panels
                    .slash
                    .request
                    .as_ref()
                    .is_some_and(|current| Arc::ptr_eq(&token, current))
                    || this.tab().id != id
                    || this.tab().loading
                    || !Arc::ptr_eq(&visible, &this.tab().visible_snapshot().1)
                    || this.ops.blocks_refresh()
                    || this.tab().selection_snapshot().1 != prior
                {
                    return;
                }
                let page = &mut this.pages[this.active];
                page.tab.clear_selection();
                if rows.len() == visible.len() && !rows.is_empty() {
                    page.tab.select_all();
                } else {
                    for &row in rows.iter().rev() {
                        page.tab.select(row, true, false);
                    }
                }
                if let Some(&first) = rows.first() {
                    page.scroll.scroll_to_item(
                        page.tab.line(first) / this.columns.items_per_row(),
                        ScrollStrategy::Nearest,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn open_program(&self, program: Program, path: PathBuf, cx: &mut Context<Self>) {
        let id = self.tab().id;
        let language = crate::language::current();
        let task = cx.background_spawn(async move { open_with(program, &path) });
        cx.spawn(async move |this, cx| {
            if let Err(error) = task.await {
                let _ = this.update(cx, |this, cx| {
                    if let Some(page) = this.pages.iter_mut().find(|p| p.tab.id == id) {
                        page.tab.error = Some(
                            language.setting_error("アプリを起動できませんでした（{0}）", &error),
                        );
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::{Language, is_translation};

    #[test]
    fn translated_help_keeps_commands_and_quoted_examples_in_all_languages() {
        for language in Language::all() {
            language.with_active(|| {
                for &(name, description) in COMMANDS {
                    assert!(is_translation(description, tr(description)), "{name}");
                }
                let hints = HELP.map(tr);
                assert!(hints[0].contains("Tab") && hints[0].contains("Enter"));
                assert!(hints[1].contains("/L") && hints[1].contains("/R sort date"));
                assert!(hints[2].contains("/select *.txt") && hints[2].contains("/view details"));
                assert!(hints[3].contains("/copy") && hints[3].contains("/move"));
                assert!(hints[4].starts_with(r#"/ren "old name.txt" "new name.txt""#));
                for (key, hint) in HELP.into_iter().zip(hints) {
                    assert_eq!(key == hint, language == Language::default(), "{hint}");
                }
                for (keyword, _) in VIEWS {
                    assert!(tr(VIEW_HINT).contains(keyword));
                }
                assert!(tr(SORT_HINT).contains("tags"));
                assert_eq!(choices("/R sort ta")[0].0, "/R sort tags");
                assert_eq!(parse("/filter 写真").unwrap().args, ["写真"]);
            });
        }
    }

    #[test]
    fn syntax_and_name_errors_use_the_current_display_language() {
        for error in [
            parse(r#"/del "missing quote"#).err().unwrap().to_owned(),
            parse("/R sort date /L").err().unwrap().to_owned(),
            shell::validate_name("CON").unwrap_err().to_string(),
            SORT_HINT.to_owned(),
            VIEW_HINT.to_owned(),
            "右ペインを開いてください（/split）".to_owned(),
        ] {
            let state = State {
                error: Some(error.clone()),
                ..State::default()
            };
            for language in Language::all() {
                let message = language.with_active(|| state.error_label().unwrap());
                assert!(is_translation(&error, &message));
                assert_eq!(
                    error == message,
                    language == Language::default(),
                    "{message}"
                );
            }
        }
    }

    #[test]
    fn pane_flags_are_not_part_of_quoted_names() {
        let cmd = parse(r#"/R ren "old name.txt" "新しい 名前.txt""#).unwrap();
        assert_eq!(cmd.right, Some(true));
        assert_eq!(cmd.name, "ren");
        assert_eq!(cmd.args, ["old name.txt", "新しい 名前.txt"]);
        let cmd = parse(r#"/filter "/R" /l"#).unwrap();
        assert_eq!(cmd.right, Some(false));
        assert_eq!(cmd.args, ["/R"]);
        assert!(parse("/R sort date /L").is_err());
        assert!(parse(r#"/del "missing quote"#).is_err());
        assert!(parse(r#"/del "a.txt"b"#).is_err());
    }

    #[test]
    fn aliases_complete_to_existing_commands_without_duplicating_help_rows() {
        for &(name, aliases) in ALIASES {
            for alias in aliases {
                let input = format!("/{}", alias.to_ascii_uppercase());
                assert_eq!(parse(&input).unwrap().name, name);
                let (completion, description) = &choices(&input)[0];
                assert_eq!(completion.trim(), format!("/{name}"));
                assert!(COMMANDS.contains(&(completion.trim_start_matches('/'), *description)));
            }
        }
        assert_eq!(choices("/help").len(), COMMANDS.len());
        assert_eq!(choices("/R /GO")[0].0, "/R cd ");
        assert_eq!(choices("/l pReF")[0].0, "/L settings");
        assert_eq!(choices("/new")[0].0, "/touch ");
        assert_eq!(choices("/r")[0].0, "/refresh");
        assert_eq!(choices("/r ").len(), COMMANDS.len());
        assert!(
            choices("/R ")
                .iter()
                .all(|(text, _)| text.starts_with("/R "))
        );
    }

    #[test]
    fn aliases_preserve_quoted_values_and_reach_the_same_pane_guards() {
        let refresh = parse("/R").unwrap();
        assert_eq!(refresh.name, "refresh");
        assert_eq!(refresh.right, None);
        let right = parse("/R reload").unwrap();
        assert_eq!(right.name, "refresh");
        assert_eq!(right.right, Some(true));
        let left = parse(r#"/F "/R" /L"#).unwrap();
        assert_eq!(left.name, "filter");
        assert_eq!(left.args, ["/R"]);
        assert_eq!(left.right, Some(false));
        let rename = parse(r#"/R MV "New Name.txt" "home.md""#).unwrap();
        assert_eq!(rename.name, "ren");
        assert_eq!(rename.args, ["New Name.txt", "home.md"]);
        assert!(rename.writes_to_right_pane());
        let copy = parse(r#"/cp /R "md" "C:\資料 /L 絵😀""#).unwrap();
        assert_eq!(copy.name, "copy");
        assert_eq!(copy.args, ["md", r"C:\資料 /L 絵😀"]);
        assert!(copy.writes_to_right_pane());
        for text in ["/md dir /r", "/R /new sample", "/R newfolder dir"] {
            assert!(parse(text).unwrap().writes_to_right_pane());
        }
        assert!(parse("/R cp file /L").is_err());
        assert!(parse(r#"/R "md" dir"#).is_err());
        assert!(parse(r#"/cp "unfinished"#).is_err());
    }

    #[test]
    fn partial_matches_unc_paths_and_delete_aliases_cannot_trigger_an_operation() {
        for text in [
            "/rm file",
            "/delete file",
            "/remove file",
            "/newf file",
            "//md dir",
            "//del file",
            "/R //new item",
        ] {
            let cmd = parse(text).unwrap();
            assert!(
                !COMMANDS.iter().any(|(name, _)| name.trim() == cmd.name),
                "{text}"
            );
        }
        assert!(choices("//md").is_empty());
        assert!(choices("/rm").is_empty());
        assert_eq!(parse("/del file").unwrap().name, "del");
    }

    #[test]
    fn completion_preserves_the_pane_and_the_available_display_modes() {
        assert_eq!(choices("/r sort da")[0].0, "/R sort date");
        assert_eq!(choices("/view ").len(), Mode::CHOICES.len());
        for (key, mode) in VIEWS {
            assert_eq!(view_mode(key), Some(mode));
        }
        assert_eq!(view_mode("ICONS"), Some(Mode::Large));
        assert_eq!(view_mode("unknown"), None);
        assert_eq!(choices("/help").len(), COMMANDS.len());
    }

    #[test]
    fn external_programs_are_whitelisted() {
        assert!(matches!(program("cmd"), Some(Program::Cmd)));
        assert!(matches!(program("explorer"), Some(Program::Explorer)));
        assert!(program("cmd /c del").is_none());
        assert!(program("other.exe").is_none());
    }
}
