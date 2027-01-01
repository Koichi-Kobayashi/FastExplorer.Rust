//! ファイル操作コマンド。名前をシェルのコマンドとして実行しない。
use super::*;
use crate::file_drop::{Effect, Items};
use crate::journal::rename::{CommandMove, Pending as Rename};
use crate::journal::{DropLocation, ParentCache, Step, Version};

pub struct CommandPrompt {
    tab: u64,
    request: Generation,
    operation: Pending,
}

enum Pending {
    Copy(Step),
    Move(CommandMove),
    Rename(Rename),
    Create(PathBuf, NewItem, Creation),
}

#[derive(Clone)]
struct Creation {
    location: DropLocation,
    // /mkdir で不足していた親だけを、作成する順番で保持する。
    parents: Vec<PathBuf>,
}

// デバイス名・代替ストリーム・ワイルドカードを渡さない。
fn ordinary_path(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    path.is_absolute()
        && path.components().all(|part| match part {
            Component::Normal(name) => name
                .to_str()
                .is_some_and(|s| shell::validate_name(s).is_ok()),
            Component::Prefix(p) => matches!(p.kind(), Prefix::Disk(_) | Prefix::UNC(..)),
            Component::RootDir => true,
            _ => false,
        })
}

impl CommandPrompt {
    pub fn source(&self) -> Option<&Path> {
        match &self.operation {
            Pending::Copy(step) => Some(&step.from),
            Pending::Move(plan) => Some(plan.paths().0),
            Pending::Rename(plan) => Some(plan.paths().0),
            Pending::Create(..) => None,
        }
    }

    pub fn destination(&self) -> &Path {
        match &self.operation {
            Pending::Copy(step) => &step.to,
            Pending::Move(plan) => plan.paths().1,
            Pending::Rename(plan) => plan.paths().1,
            Pending::Create(path, ..) => path,
        }
    }

    pub fn creation(&self) -> Option<NewItem> {
        match &self.operation {
            Pending::Copy(_) | Pending::Rename(_) | Pending::Move(_) => None,
            Pending::Create(_, kind, _) => Some(*kind),
        }
    }

    pub fn renaming(&self) -> bool {
        matches!(self.operation, Pending::Rename(_))
    }

    pub fn moving(&self) -> bool {
        matches!(self.operation, Pending::Move(_))
    }

    pub fn missing_parents(&self) -> &[PathBuf] {
        match &self.operation {
            Pending::Create(_, _, plan) => &plan.parents,
            Pending::Copy(_) | Pending::Rename(_) | Pending::Move(_) => &[],
        }
    }
}

impl Pending {
    fn transfer_target(from: &Path, to: &Path) -> Option<PathBuf> {
        if !ordinary_path(from) || !ordinary_path(to) {
            return None;
        }
        Some(if to.is_dir() {
            to.join(from.file_name()?)
        } else {
            to.to_owned()
        })
    }

    fn prepare_copy(from: &Path, to: &Path) -> Option<Self> {
        let target = Self::transfer_target(from, to)?;
        let version = Version::read(from).ok()?;
        let step = ParentCache::default().prepare(from, &target, version)?;
        // この時点でコピー不可なら確認を出さない。実行時に同じ検査をやり直す。
        step.guard_command_copy().ok()?;
        Some(Self::Copy(step))
    }

    fn prepare_move(visible: &Path, from: &Path, to: &Path) -> Option<Self> {
        let target = Self::transfer_target(from, to)?;
        CommandMove::capture(visible, from, &target).map(Self::Move)
    }

    fn move_item(plan: CommandMove, mut outcome: Outcome) -> Message {
        match plan.execute() {
            Ok(step) => {
                // 通常の転送と同じ経路で一覧の更新、タグの移動、履歴への登録を行う。
                outcome
                    .sources
                    .extend(step.from.parent().map(Path::to_owned));
                outcome.created = Arc::new(
                    step.to
                        .file_name()
                        .map(OsStr::to_owned)
                        .into_iter()
                        .collect(),
                );
                outcome.history = Arc::new(vec![step]);
                outcome.result = Ok(());
            }
            Err(error) => outcome.result = Err(error.to_string()),
        }
        Message::DropDone(Arc::new(outcome))
    }

    fn prepare_creation(path: &Path, kind: NewItem) -> Option<Self> {
        if !path
            .symlink_metadata()
            .is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
        {
            return None;
        }
        // WPF の Directory.CreateDirectory と同じく /mkdir だけが不足親を作る。
        // アクセス拒否やリンクを「未作成」と解釈して上位にさかのぼらない。
        let mut existing = path.parent()?;
        let mut parents = Vec::new();
        if matches!(kind, NewItem::Folder) {
            while existing
                .symlink_metadata()
                .is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
            {
                // 作成中は全階層のハンドルを同時に保持する。極端に深い指定は着手前に断る。
                if parents.len() >= 127 {
                    return None;
                }
                parents.push(existing.to_owned());
                existing = existing.parent()?;
            }
            parents.reverse();
        }
        let location = DropLocation::for_creation(existing, kind).ok()?;
        Some(Self::Create(
            path.into(),
            kind,
            Creation { location, parents },
        ))
    }

    fn copy(step: &Step, progress: Arc<shell::TransferProgress>) -> Message {
        let Ok(_held) = step.guard_command_copy() else {
            let mut failed = Outcome::failed(step.to.parent().unwrap_or(&step.to).into());
            failed.result = Err("対象を確認できませんでした".into());
            return Message::DropDone(Arc::new(failed));
        };
        file_drop::transfer_as(step.from.clone(), step.to.clone(), false, false, progress)
    }
}

enum Intent {
    Create(PathBuf, NewItem),
    Select,
    Rename(String),
    RenameElsewhere {
        visible: PathBuf,
        source: PathBuf,
        name: String,
    },
    MoveElsewhere {
        visible: PathBuf,
        source: PathBuf,
        destination: PathBuf,
    },
    Recycle,
    Transfer(PathBuf, Effect),
}

pub struct Rows {
    tab: u64,
    revision: u64,
    prior: Arc<Selection>,
    selected: Arc<Selection>,
    first: Option<(usize, usize)>,
    intent: Intent,
    prompt: Option<Arc<CommandPrompt>>,
}

// Windowsのパス区切り「\」はそのまま残す。引用符が閉じていない入力を実行しない。
fn arguments(mut input: &str) -> Result<Vec<&str>, String> {
    let mut args = Vec::new();
    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix('"') {
            let (arg, tail) = rest.split_once('"').ok_or("二重引用符を閉じてください")?;
            if !tail.is_empty() && !tail.starts_with(char::is_whitespace) {
                return Err("引数の間に空白を入れてください".into());
            }
            args.push(arg);
            input = tail.trim_start();
        } else {
            let end = input.find(char::is_whitespace).unwrap_or(input.len());
            let arg = &input[..end];
            if arg.contains('"') {
                return Err("名前全体を二重引用符で囲んでください".into());
            }
            args.push(arg);
            input = input[end..].trim_start();
        }
        if args.len() > 2 || args.last() == Some(&"") {
            return Err("引数を確認してください".into());
        }
    }
    Ok(args)
}

fn create(path: &Path, kind: NewItem, plan: Option<Creation>) -> io::Result<crate::journal::Group> {
    let _parents;
    if let Some(plan) = plan {
        let parent = plan
            .parents
            .first()
            .map_or(path, PathBuf::as_path)
            .parent()
            .ok_or_else(|| io::Error::other("親フォルダーがありません"))?;
        _parents = plan.location.guard(parent)?;
        // 親を照合したまま新規作成し、同名の既存項目は上書きしない。
        // ディレクトリも作成と同時に開き、履歴の採取前に入れ替わるのを防ぐ。
        if matches!(kind, NewItem::Folder) {
            if !plan.parents.is_empty() {
                return Step::create_folders(&plan.parents, path);
            }
            let _folder = crate::journal::create_directory(path)?;
            return Ok(Step::created(path, None));
        }
    }
    let file = kind.create_exact(path)?;
    Ok(Step::created(path, file))
}

// 新規作成と一覧外の改名・移動では、末尾の名前は入力のまま使い、
// 環境変数を展開するのはフォルダーの指定だけに限る。
fn explicit_path(parent: &Path, input: &str) -> Result<PathBuf, String> {
    use std::path::Component;
    let leaf = input.rsplit(['\\', '/']).next().unwrap_or_default();
    shell::validate_name(leaf).map_err(|e| e.to_string())?;
    if input == leaf {
        return Ok(parent.join(leaf));
    }
    let mut expanded = expand_variables(&input[..input.len() - leaf.len()]);
    expanded.push(leaf);
    let raw = PathBuf::from(expanded);
    let invalid = "有効なパスを入力してください";
    let path = if raw.is_absolute() {
        raw
    } else {
        let mut path = parent.to_owned();
        let mut leading = true;
        for part in raw.components() {
            match part {
                Component::CurDir => {}
                // 先頭の .. だけをたどる。途中の link\.. を消してしまうと
                // リンクを経由していないか確認できず、表示する作成先も変わる。
                Component::ParentDir if leading && path.pop() => {}
                Component::Normal(name) => {
                    leading = false;
                    path.push(name);
                }
                _ => return Err(invalid.into()),
            }
        }
        path
    };
    if !ordinary_path(&path) || path.file_name() != Some(OsStr::new(leaf)) {
        return Err(invalid.into());
    }
    Ok(path)
}

// 「.\名前」や絶対パスも受け付けるが、別の親を指定したパスの末尾だけを
// 取り出して現在のフォルダーの同名項目を操作しない。可視行との照合は従来どおり。
fn current_name<'a>(parent: &Path, input: &'a str) -> Result<&'a str, String> {
    let leaf = input.rsplit(['\\', '/']).next().unwrap_or_default();
    shell::validate_name(leaf).map_err(|e| e.to_string())?;
    if leaf != input {
        let path = resolve(Some(parent), input).ok_or("有効なパスを入力してください")?;
        if path.parent() != Some(parent) || path.file_name() != Some(OsStr::new(leaf)) {
            return Err("現在のフォルダー内の項目を指定してください".into());
        }
    }
    Ok(leaf)
}

impl Explorer {
    fn create_command(
        &mut self,
        path: PathBuf,
        kind: NewItem,
        plan: Option<Creation>,
        ctx: &Workers,
    ) {
        // 一覧の直下に親も作るときは、末尾と同名の別項目へ移動しないよう
        // 新たに見える最上位のフォルダーを選ぶ。別の場所では選択を変えない。
        let top = plan
            .as_ref()
            .and_then(|p| p.parents.first())
            .unwrap_or(&path);
        let Some(name) = top.file_name().map(OsStr::to_owned) else {
            return;
        };
        let language = current();
        let refresh = top.parent() == self.current().history.current();
        self.run_background(
            move || {
                create(&path, kind, plan)
                    .map(|record| {
                        Some(ItemChange::Created {
                            name,
                            rename: false,
                            record,
                        })
                    })
                    .map_err(|e| language.setting_error("新規作成できませんでした（{0}）", &e))
            },
            refresh,
            ctx,
        );
    }

    pub(super) fn file_command(
        &mut self,
        name: &str,
        args: &str,
        ctx: &Workers,
    ) -> Result<(), String> {
        if self.busy || self.modal_open() || self.edit.is_some() {
            return Err("操作が終わってから実行してください".into());
        }
        let tab = self.current();
        if tab.loading || tab.filtering() {
            return Err("一覧の準備が終わってから実行してください".into());
        }
        let parent = tab.history.current().ok_or("フォルダーを開いてください")?;
        let args = arguments(args)?;
        let (query, intent) = match (name, args.as_slice()) {
            ("mkdir" | "touch", [input]) => {
                let kind = if name == "mkdir" {
                    NewItem::Folder
                } else {
                    NewItem::TextFile
                };
                let path = explicit_path(parent, input)?;
                if path.parent() == Some(parent) {
                    self.create_command(path, kind, None, ctx);
                    return Ok(());
                }
                (*input, Intent::Create(path, kind))
            }
            ("hidden", []) => {
                tab.grouping.hide_hidden = !tab.grouping.hide_hidden;
                tab.request_order(ctx);
                self.note = tr(if tab.grouping.hide_hidden {
                    "隠しファイルを非表示にしました"
                } else {
                    "隠しファイルを表示します"
                })
                .into();
                return Ok(());
            }
            ("select", [] | ["*"]) => {
                tab.select_all();
                return Ok(());
            }
            ("select", [pattern]) => (*pattern, Intent::Select),
            ("del", [leaf]) => (*leaf, Intent::Recycle),
            ("ren", [old, new]) if current_name(parent, old).is_err() => {
                let source = explicit_path(parent, old)?;
                let folder = source.parent().ok_or("有効なパスを入力してください")?;
                // WPF と同様に新名だけなら元の親に残す。パスでの指定は一覧から
                // 解決し、別フォルダーへの移動には流用しない。
                let base = if new.contains(['\\', '/']) {
                    parent
                } else {
                    folder
                };
                let destination = explicit_path(base, new)?;
                if destination.parent() != Some(folder) {
                    return Err(
                        "名前を変更するときは、元と同じフォルダーを指定してください。".into(),
                    );
                }
                let name = destination
                    .file_name()
                    .and_then(OsStr::to_str)
                    .ok_or("有効なパスを入力してください")?;
                (
                    *old,
                    Intent::RenameElsewhere {
                        visible: parent.to_owned(),
                        source,
                        name: name.to_owned(),
                    },
                )
            }
            ("ren", [old, new]) => (*old, Intent::Rename(current_name(parent, new)?.into())),
            ("move", [old, new]) if current_name(parent, old).is_err() => (
                *old,
                Intent::MoveElsewhere {
                    visible: parent.to_owned(),
                    source: explicit_path(parent, old)?,
                    destination: explicit_path(parent, new)?,
                },
            ),
            ("move" | "copy", [source, destination]) => {
                let to = resolve(Some(parent), destination)
                    .filter(|p| p.is_absolute())
                    .ok_or("転送先を確認してください")?;
                let effect = if name == "move" {
                    Effect::Move
                } else {
                    Effect::Copy
                };
                (*source, Intent::Transfer(to, effect))
            }
            _ => {
                return Err(
                    "引数を確認してください。空白入りの名前は二重引用符で囲みます（/help）".into(),
                );
            }
        };
        // 表示中の同名項目に置き換えない。一覧外の操作は
        // ワーカーで実体を確認し、実行前にフルパスを提示する。
        let other =
            if matches!(intent, Intent::Transfer(_, Effect::Copy)) && query.contains(['\\', '/']) {
                resolve(Some(parent), query).filter(|p| p.parent() != Some(parent))
            } else {
                None
            };
        let query = if matches!(
            intent,
            Intent::Select
                | Intent::Create(..)
                | Intent::RenameElsewhere { .. }
                | Intent::MoveElsewhere { .. }
        ) || other.is_some()
        {
            query
        } else {
            current_name(parent, query)?
        };
        let query = query.to_owned();
        let prior = tab.selection.clone();
        let (id, revision, request) = (tab.id, tab.order_revision, tab.request);
        let visible = tab.order.visible.clone();
        let entries = tab.entries.clone();
        self.busy = true;
        self.note.clear();
        _ = ctx.submit(
            move |task| {
                let mut selected = Selection::default();
                let mut first = None;
                let mut prompt = None;
                let pending = match (other, &intent) {
                    (_, Intent::Create(path, kind)) => Some(Pending::prepare_creation(path, *kind)),
                    (
                        _,
                        Intent::RenameElsewhere {
                            visible,
                            source,
                            name,
                        },
                    ) => Some(Rename::capture_command(visible, source, name).map(Pending::Rename)),
                    (
                        _,
                        Intent::MoveElsewhere {
                            visible,
                            source,
                            destination,
                        },
                    ) => Some(Pending::prepare_move(visible, source, destination)),
                    (Some(source), Intent::Transfer(to, Effect::Copy)) => {
                        Some(Pending::prepare_copy(&source, to))
                    }
                    _ => None,
                };
                if let Some(result) = pending {
                    let Some(operation) = result else {
                        return Message::CommandRows(None);
                    };
                    prompt = Some(Arc::new(CommandPrompt {
                        tab: id,
                        request,
                        operation,
                    }));
                } else if matches!(intent, Intent::Select) {
                    let matches =
                        entries::filter_indices(&entries, &visible, &query, || task.is_cancelled());
                    for &i in matches.iter() {
                        selected.toggle(i, &entries[i]);
                    }
                    if let Some(&i) = matches.first()
                        && let Some(pos) = visible.iter().position(|&v| v == i)
                    {
                        first = Some((pos, i));
                    }
                } else {
                    // 書き換える操作に部分一致を使わない。表示中の1件と正確に一致したときだけ受け付ける。
                    if let Some((pos, &i)) = visible
                        .iter()
                        .enumerate()
                        .find(|&(_, &i)| entries[i].name == OsStr::new(&query))
                    {
                        first = Some((pos, i));
                        selected.toggle(i, &entries[i]);
                    }
                }
                Message::CommandRows(Some(Arc::new(Rows {
                    tab: id,
                    revision,
                    prior,
                    selected: Arc::new(selected),
                    first,
                    intent,
                    prompt,
                })))
            },
            Message::CommandRows(None),
        );
        Ok(())
    }

    pub(in crate::app) fn command_rows(&mut self, rows: Option<Arc<Rows>>, ctx: &Workers) {
        self.busy = false;
        let Some(rows) = rows else {
            self.note = tr("対象を確認できませんでした").into();
            return;
        };
        if self.modal_open() || self.edit.is_some() {
            return;
        }
        let tab = self.current();
        if tab.id != rows.tab
            || tab.order_revision != rows.revision
            || !Arc::ptr_eq(&rows.prior, &tab.selection)
            || tab.loading
            || tab.filtering()
        {
            return;
        }
        if let Some(prompt) = &rows.prompt {
            if tab.request == prompt.request {
                self.command_prompt = Some(prompt.clone());
            }
            return;
        }
        if matches!(rows.intent, Intent::Select) {
            tab.selection = rows.selected.clone();
            tab.cursor = rows.first.map(|(_, i)| i);
            tab.anchor = tab.cursor;
            tab.reveal_position = rows.first.map(|(pos, _)| pos);
            tab.last_click = None;
            if rows.first.is_none() {
                self.note = tr("一致する項目はありません").into();
            }
            return;
        }
        let Some((pos, i)) = rows.first else {
            self.note = tr("表示中の項目名と一致しません").into();
            return;
        };
        let Some(path) = tab.path(i) else {
            return;
        };
        tab.select(i, false, false);
        tab.reveal_position = Some(pos);
        match &rows.intent {
            Intent::Recycle => self.action(Action::Recycle, ctx),
            Intent::Rename(new) => {
                if path.file_name() != Some(OsStr::new(new)) {
                    self.rename(path, new.clone(), ctx);
                }
            }
            Intent::Transfer(destination, effect) => self.update(
                Message::DropFiles(Transfer {
                    tab_probe: None,
                    items: Items::Command(path),
                    destination: destination.clone(),
                    effect: *effect,
                }),
                ctx,
            ),
            Intent::Select
            | Intent::Create(..)
            | Intent::RenameElsewhere { .. }
            | Intent::MoveElsewhere { .. } => {}
        }
    }

    pub(in crate::app) fn decide_command(
        &mut self,
        prompt: Arc<CommandPrompt>,
        approved: bool,
        ctx: &Workers,
    ) {
        if !self
            .command_prompt
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(active, &prompt))
        {
            return;
        }
        self.command_prompt = None;
        if !approved || self.busy || self.modal_open() || self.edit.is_some() {
            return;
        }
        let tab = self.current();
        if tab.id != prompt.tab || tab.request != prompt.request {
            return;
        }
        match &prompt.operation {
            Pending::Create(path, kind, plan) => {
                self.create_command(path.clone(), *kind, Some(plan.clone()), ctx);
                return;
            }
            Pending::Rename(plan) => {
                let plan = plan.clone();
                self.run_background(
                    move || {
                        let (path, target) = plan.paths();
                        let directory = plan.directory();
                        let record = watch::during_rename(path, directory, || plan.execute())
                            .map_err(|e| shell::rename_error(path, e))?;
                        Ok(Some(ItemChange::Renamed(
                            path.to_owned(),
                            target.file_name().unwrap_or_default().to_owned(),
                            rename_paths::Completion { record, directory },
                        )))
                    },
                    // 一覧外の改名なので、表示中の同名の行を選択しない。
                    false,
                    ctx,
                );
                return;
            }
            Pending::Copy(_) | Pending::Move(_) => {}
        }
        let Some(folder) = prompt.destination().parent() else {
            return;
        };
        self.transfer_target = tab
            .history
            .current()
            .filter(|p| file_drop::same_folder(p, folder))
            .map(|_| paste_wait::Target::new(tab, false));
        self.busy = true;
        let failed = Outcome::failed(folder.into());
        let language = current();
        if let Pending::Move(plan) = &prompt.operation {
            let plan = plan.clone();
            let outcome = Outcome::failed(folder.into());
            _ = ctx.submit(
                move |_| language.with_active(|| Pending::move_item(plan, outcome)),
                Message::DropDone(Arc::new(failed)),
            );
        } else if let Pending::Copy(step) = &prompt.operation {
            let step = step.clone();
            let progress = Arc::default();
            self.transfer_progress = Some(Arc::clone(&progress));
            _ = ctx.submit(
                move |_| language.with_active(|| Pending::copy(&step, progress)),
                Message::DropDone(Arc::new(failed)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quotes_names_and_non_overwriting_create() -> io::Result<()> {
        assert_eq!(
            arguments(r#""A 1" "D:\資料 1""#).unwrap(),
            ["A 1", r"D:\資料 1"]
        );
        for bad in [r#""A"#, r#""" "#, r#""A"B"#, "one two three"] {
            assert!(arguments(bad).is_err());
        }
        let root = tempfile::tempdir()?;
        let path = root.path().join("A 1");
        std::fs::write(&path, "KEEP")?;
        assert!(create(&path, NewItem::TextFile, None).is_err());
        assert_eq!(std::fs::read_to_string(path)?, "KEEP");
        Ok(())
    }

    fn run(app: &mut Explorer, workers: &Workers, input: &str) {
        if input.is_empty() {
            app.update(Message::Refresh, workers);
        } else {
            app.execute(input, workers);
        }
        wait_idle(app, workers, input);
    }

    fn wait_idle(app: &mut Explorer, workers: &Workers, input: &str) {
        let end = Instant::now() + Duration::from_secs(10);
        while app.busy || app.current().loading || app.current().filtering() {
            assert!(Instant::now() < end, "{input}");
            if let Some(msg) = workers.next() {
                app.update(msg, workers)
            } else {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    #[test]
    fn command_creation_and_keyboard_share_history() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(root.path().into());
        for (input, name) in [
            ("/mkdir 資料", "資料"),
            ("/touch 表.txt", "表.txt"),
            ("/copy 表.txt 別名.txt", "別名.txt"),
        ] {
            let path = root.path().join(name);
            run(&mut app, &workers, input);
            assert!(path.exists());
            app.update(Message::Keyboard(Key::Undo), &workers);
            wait_idle(&mut app, &workers, "Undo");
            assert!(!path.try_exists()?);
            app.update(Message::Keyboard(Key::Redo), &workers);
            wait_idle(&mut app, &workers, "Redo");
            assert!(path.exists());
            assert_eq!(app.current().single_path(), Some(path));
        }
        Ok(())
    }

    #[test]
    fn nested_creation_confirms_path_and_preserves_selection_and_history() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(root.path().into());
        let sub = root.path().join("sub");
        let folder = sub.join("作業 1");
        let file = folder.join("表.txt");
        std::fs::create_dir(&sub)?;
        std::fs::write(root.path().join("表.txt"), b"KEEP")?;
        run(&mut app, &workers, "");
        run(&mut app, &workers, "/select sub");
        for (input, path) in [
            (r#"/mkdir "sub\作業 1""#.to_owned(), &folder),
            (format!(r#"/touch "{}""#, file.display()), &file),
        ] {
            run(&mut app, &workers, &input);
            let prompt = app.command_prompt.clone().expect("下位への作成を確認");
            assert_eq!(prompt.destination(), path.as_path());
            assert!(prompt.source().is_none() && !path.try_exists()?);
            app.update(Message::DecideCommand(prompt, true), &workers);
            wait_idle(&mut app, &workers, &input);
            assert!(path.try_exists()?, "{}", app.note);
            assert_eq!(app.current().single_path().as_ref(), Some(&sub));
            for (key, present) in [(Key::Undo, false), (Key::Redo, true)] {
                app.update(Message::Keyboard(key), &workers);
                wait_idle(&mut app, &workers, &input);
                assert_eq!(path.try_exists()?, present, "{}", app.note);
            }
        }
        assert_eq!(std::fs::read(file)?, b"");
        assert_eq!(std::fs::read(root.path().join("表.txt"))?, b"KEEP");
        Ok(())
    }

    #[test]
    fn mkdir_creates_missing_parents_and_replays_as_one_group() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(root.path().into());
        let first = root.path().join("資料 1");
        let second = first.join("画像😀");
        let leaf = second.join("提出");
        let keep = root.path().join("提出");
        std::fs::write(&keep, b"keep")?;
        let input = r#"/mkdir "資料 1\画像😀\提出""#;
        for approved in [false, true] {
            run(&mut app, &workers, input);
            let prompt = app.command_prompt.clone().expect("作成する親もすべて確認");
            assert_eq!(prompt.missing_parents(), &[first.clone(), second.clone()]);
            assert_eq!(prompt.destination(), leaf);
            assert!(!first.try_exists()?);
            app.update(Message::DecideCommand(prompt, approved), &workers);
            wait_idle(&mut app, &workers, input);
            assert_eq!(first.try_exists()?, approved, "{}", app.note);
        }
        assert_eq!(app.current().single_path().as_ref(), Some(&first));
        for redo in [false, true, false, true] {
            assert_eq!(app.journal.next(redo).unwrap().len(), 3);
            let key = if redo { Key::Redo } else { Key::Undo };
            app.update(Message::Keyboard(key), &workers);
            wait_idle(&mut app, &workers, "入れ子の再作成");
            assert_eq!(first.try_exists()?, redo, "{}", app.note);
            assert_eq!(leaf.is_dir(), redo, "{}", app.note);
        }
        assert_eq!(std::fs::read(keep)?, b"keep");
        Ok(())
    }

    #[test]
    fn mkdir_refuses_parent_replacement_or_collision_and_preserves_others_on_undo() -> io::Result<()>
    {
        let root = tempfile::tempdir()?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(root.path().into());
        let parent = root.path().join("existing");
        let first = parent.join("sub");
        let leaf = first.join("new");
        let other = first.join("keep.txt");
        std::fs::create_dir(&parent)?;
        let input = r"/mkdir existing\sub\new";
        run(&mut app, &workers, input);
        let prompt = app.command_prompt.clone().unwrap();
        std::fs::rename(&parent, root.path().join("original"))?;
        std::fs::create_dir(&parent)?;
        app.update(Message::DecideCommand(prompt, true), &workers);
        wait_idle(&mut app, &workers, "確認後に既存親が交代");
        assert!(!first.try_exists()?);
        run(&mut app, &workers, input);
        let prompt = app.command_prompt.clone().unwrap();
        std::fs::create_dir(&first)?;
        std::fs::write(&other, b"keep")?;
        app.update(Message::DecideCommand(prompt, true), &workers);
        wait_idle(&mut app, &workers, "確認後に不足親が出現");
        assert!(!leaf.try_exists()? && app.journal.next(false).is_none());
        assert_eq!(std::fs::read(&other)?, b"keep");
        std::fs::rename(&first, parent.join("other"))?;
        run(&mut app, &workers, input);
        let prompt = app.command_prompt.clone().unwrap();
        app.update(Message::DecideCommand(prompt, true), &workers);
        wait_idle(&mut app, &workers, "作成");
        assert!(leaf.is_dir());
        std::fs::write(&other, b"later")?;
        app.update(Message::Keyboard(Key::Undo), &workers);
        wait_idle(&mut app, &workers, "追加済みの子は残す");
        assert!(!leaf.try_exists()?);
        assert_eq!(std::fs::read(other)?, b"later");
        Ok(())
    }

    #[test]
    fn mkdir_rolls_back_only_its_new_directories_on_failure() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let existing = root.path().join("keep");
        std::fs::create_dir(&existing)?;
        let first = existing.join("sub");
        let second = first.join("nested");
        // 通常のコマンドでは事前検証で弾かれる名前を渡し、末尾だけ失敗させる。
        let leaf = second.join("invalid:leaf");
        assert!(Step::create_folders(&[first.clone(), second], &leaf).is_err());
        assert!(existing.is_dir() && !first.try_exists()?);
        Ok(())
    }

    #[test]
    fn nested_creation_rechecks_parent_absence_and_confirmation() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(root.path().into());
        let folder = root.path().join("sub");
        let path = folder.join("new.txt");
        let input = r"/touch sub\new.txt";
        run(&mut app, &workers, input);
        assert!(!app.modal_open() && !folder.try_exists()?);
        std::fs::create_dir(&folder)?;
        run(&mut app, &workers, input);
        let cancelled = app.command_prompt.clone().unwrap();
        app.update(Message::DecideCommand(cancelled.clone(), false), &workers);
        assert!(!app.modal_open() && !path.try_exists()?);
        run(&mut app, &workers, input);
        let first = app.command_prompt.clone().unwrap();
        app.update(Message::DecideCommand(cancelled, true), &workers);
        assert!(app.modal_open() && !app.busy);
        let moved = root.path().join("original");
        std::fs::rename(&folder, &moved)?;
        std::fs::create_dir(&folder)?;
        app.update(Message::DecideCommand(first, true), &workers);
        wait_idle(&mut app, &workers, input);
        assert!(!path.try_exists()? && !moved.join("new.txt").try_exists()?);
        run(&mut app, &workers, input);
        let second = app.command_prompt.clone().unwrap();
        std::fs::write(&path, b"KEEP")?;
        app.update(Message::DecideCommand(second, true), &workers);
        wait_idle(&mut app, &workers, input);
        assert_eq!(std::fs::read(&path)?, b"KEEP");
        run(&mut app, &workers, input);
        assert!(!app.modal_open() && app.journal.next(false).is_none());
        Ok(())
    }

    #[test]
    fn external_creation_confirms_parent_and_sibling_and_records_history() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let here = root.path().join("現在地");
        let sibling = root.path().join("別の場所");
        let file = sibling.join("表 1.txt");
        std::fs::create_dir(&here)?;
        let original = here.join("表 1.txt");
        std::fs::write(&original, b"KEEP")?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(here.clone());
        run(&mut app, &workers, "");
        run(&mut app, &workers, r#"/select "表 1.txt""#);
        for (input, path) in [
            (r#"/mkdir "..\別の場所""#.to_owned(), &sibling),
            (format!(r#"/touch "{}""#, file.display()), &file),
        ] {
            for approved in [false, true] {
                run(&mut app, &workers, &input);
                let prompt = app.command_prompt.clone().expect("一覧外への作成を確認");
                assert_eq!(prompt.destination(), path.as_path());
                assert!(!path.try_exists()?);
                app.update(Message::DecideCommand(prompt, approved), &workers);
                wait_idle(&mut app, &workers, &input);
                assert_eq!(path.try_exists()?, approved, "{}", app.note);
                assert_eq!(app.current().single_path().as_ref(), Some(&original));
            }
            for (key, present) in [(Key::Undo, false), (Key::Redo, true)] {
                app.update(Message::Keyboard(key), &workers);
                wait_idle(&mut app, &workers, &input);
                assert_eq!(path.try_exists()?, present, "{}", app.note);
            }
        }
        assert_eq!(std::fs::read(file)?, b"");
        assert_eq!(std::fs::read(original)?, b"KEEP");
        Ok(())
    }

    #[test]
    fn creation_resolves_only_leading_parents_and_keeps_the_literal_leaf() {
        let base = Path::new(r"C:\work\sub");
        for (input, expected) in [
            (r"..\表.txt", r"C:\work\表.txt"),
            (r"../../work2/名前", r"C:\work2\名前"),
            (r"D:\別の場所\名前", r"D:\別の場所\名前"),
            (r"\\server\share\名前", r"\\server\share\名前"),
            (r"..\%TEMP%.txt", r"C:\work\%TEMP%.txt"),
        ] {
            assert_eq!(explicit_path(base, input).unwrap(), Path::new(expected));
        }
        let windows = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
        assert_eq!(
            explicit_path(base, r"%SystemRoot%\表.txt").unwrap(),
            windows.join("表.txt")
        );
    }

    #[test]
    fn creation_rejects_ambiguous_paths_devices_and_streams() {
        let base = Path::new(r"C:\work");
        for input in [
            r"..\..\escape",
            r"sub\..\other\escape",
            r"sub\..\escape",
            r"D:\sub\..\escape",
            r"..\NUL\name",
            r"..\name:stream",
            r"sub\NUL.txt",
            r"sub\name:stream",
            r"sub\.",
            r"\\server\share",
            r"C:sub\name",
            r"\sub\name",
            r"\\?\C:\work\sub\name",
        ] {
            assert!(explicit_path(base, input).is_err(), "{input}");
        }
    }

    #[test]
    fn hidden_and_select_respect_the_visible_filter() {
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        let tab = app.current();
        tab.history.visit(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
        tab.entries = Arc::new(vec![
            Entry::new("資料1.txt".into(), 0, 1, 0),
            Entry::new("資料2.txt".into(), 2, 1, 0),
            Entry::new("資料3.jpg".into(), 0, 1, 0),
        ]);
        run(&mut app, &workers, "/filter *.txt");
        run(&mut app, &workers, "/hidden");
        assert_eq!(app.current().order.visible.len(), 1);
        run(&mut app, &workers, "/select 資料*");
        assert_eq!(app.current().single_index(), Some(0));
        run(&mut app, &workers, "/hidden");
        assert_eq!(app.current().order.visible.len(), 2);
        assert_eq!(app.current().filter, "*.txt");
    }

    #[test]
    fn commands_share_the_selection_transfer_and_recycle_confirmation() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let workers = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(root.path().into());
        let mut command = |s: &str| run(&mut app, &workers, s);
        command("/mkdir 資料");
        command(r#"/touch "日本語 1.txt""#);
        command(r#"/ren "日本語 1.txt" "変更 1.txt""#);
        command(r#"/copy "変更 1.txt" "資料\複製.txt""#);
        command(r#"/move "変更 1.txt" 資料"#);
        assert!(root.path().join("資料/複製.txt").is_file());
        assert!(root.path().join("資料/変更 1.txt").is_file());
        assert!(!root.path().join("変更 1.txt").exists());
        run(&mut app, &workers, "/select 資*");
        assert_eq!(app.current().single_path(), Some(root.path().join("資料")));
        run(&mut app, &workers, "/del 資");
        assert!(app.edit.is_none());
        run(&mut app, &workers, "/del 資料");
        assert!(matches!(
            app.edit.as_ref().map(|e| &e.kind),
            Some(EditKind::Recycle(_))
        ));
        app.update(Message::Cancel, &workers);
        assert!(root.path().join("資料/複製.txt").is_file());
        Ok(())
    }

    #[test]
    fn absolute_and_relative_paths_still_require_the_exact_visible_source() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(root.path().into());
        let source = root.path().join("資料 1.txt");
        let other = root.path().join("other");
        run(&mut app, &workers, r"/mkdir .\other");
        run(
            &mut app,
            &workers,
            &format!(r#"/touch "{}""#, source.display()),
        );
        assert!(source.is_file());
        let hidden = other.join("資料 1.txt");
        std::fs::write(&hidden, b"KEEP")?;
        for command in [
            r#"/del "other\資料 1.txt""#,
            r#"/del ".\資料 1.TXT""#,
            r#"/ren ".\資料 1.txt" other\new.txt"#,
            r#"/move "other\資料 1.txt" new.txt"#,
            r#"/copy "other\資料 1.txt" new.txt"#,
        ] {
            run(&mut app, &workers, command);
            assert!(app.edit.is_none(), "{command}");
            assert!(source.is_file() && !root.path().join("new.txt").exists());
            assert_eq!(std::fs::read(&hidden)?, b"KEEP");
            if command.starts_with("/copy ") || command.starts_with("/move ") {
                let pending = app
                    .command_prompt
                    .clone()
                    .expect("一覧外のパスは実行前に確認");
                assert_eq!(pending.source(), Some(hidden.as_path()));
                app.update(Message::DecideCommand(pending, false), &workers);
                assert!(!app.modal_open() && !root.path().join("new.txt").exists());
            }
        }
        run(&mut app, &workers, "/filter *.png");
        run(
            &mut app,
            &workers,
            &format!(r#"/del "{}""#, source.display()),
        );
        assert!(app.edit.is_none());
        run(&mut app, &workers, "/filter");
        run(
            &mut app,
            &workers,
            &format!(r#"/copy "{}" other\copy.txt"#, source.display()),
        );
        assert!(other.join("copy.txt").is_file());
        run(&mut app, &workers, r#"/ren ".\資料 1.txt" .\new.txt"#);
        let renamed = root.path().join("new.txt");
        assert!(renamed.is_file());
        run(
            &mut app,
            &workers,
            &format!(r#"/del "{}""#, renamed.display()),
        );
        assert!(matches!(
            app.edit.as_ref().map(|e| &e.kind),
            Some(EditKind::Recycle(_))
        ));
        app.update(Message::Cancel, &workers);
        assert!(renamed.is_file());
        Ok(())
    }

    #[test]
    fn external_rename_confirms_paths_and_keeps_selection_and_history() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let sub = root.path().join("sub");
        std::fs::create_dir(&sub)?;
        let original = sub.join("報告 1.txt");
        let target = sub.join("資料😀.txt");
        let visible = root.path().join("報告 1.txt");
        std::fs::write(&visible, b"KEEP")?;
        std::fs::write(&original, b"real")?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(root.path().into());
        run(&mut app, &workers, "");
        run(&mut app, &workers, "/select sub");
        let command = r#"/ren "sub\報告 1.txt" 資料😀.txt"#;
        run(&mut app, &workers, command);
        let cancelled = app.command_prompt.clone().expect("別の場所の改名を確認");
        assert!(cancelled.renaming());
        assert_eq!(cancelled.source(), Some(original.as_path()));
        assert_eq!(cancelled.destination(), target);
        app.update(Message::DecideCommand(cancelled.clone(), false), &workers);
        assert!(!target.try_exists()? && original.is_file());
        run(
            &mut app,
            &workers,
            &format!(r#"/ren "{}" "{}""#, original.display(), target.display()),
        );
        let prompt = app.command_prompt.clone().unwrap();
        app.update(Message::DecideCommand(cancelled, true), &workers);
        assert!(app.modal_open() && !app.busy);
        app.update(Message::DecideCommand(prompt.clone(), true), &workers);
        app.update(Message::DecideCommand(prompt, true), &workers);
        wait_idle(&mut app, &workers, command);
        assert_eq!(std::fs::read(&target)?, b"real");
        assert_eq!(app.current().single_path().as_ref(), Some(&sub));
        for (key, renamed) in [(Key::Undo, false), (Key::Redo, true)] {
            app.update(Message::Keyboard(key), &workers);
            wait_idle(&mut app, &workers, command);
            assert_eq!(target.is_file(), renamed, "{}", app.note);
            assert_eq!(original.is_file(), !renamed);
        }
        assert_eq!(std::fs::read(visible)?, b"KEEP");
        assert!(!root.path().join("資料😀.txt").try_exists()?);
        Ok(())
    }

    #[test]
    fn external_rename_tracks_folder_tabs_and_rejects_non_sibling_destinations() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let current = root.path().join("current");
        let old = root.path().join("old");
        let new = root.path().join("new");
        std::fs::create_dir(&current)?;
        std::fs::create_dir_all(old.join("nested"))?;
        std::fs::write(current.join("same"), b"KEEP")?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(current.clone());
        app.tabs.push(Tab::new(9));
        app.tabs[1].history.visit(old.join("nested"));
        for denied in [
            r"/ren ..\old .\new",
            r"/ren ..\old ..\new:stream",
            r"/ren ..\current new",
            r"/ren ..\CURRENT\same new",
        ] {
            run(&mut app, &workers, denied);
            assert!(!app.modal_open(), "{denied}");
        }
        assert_eq!(std::fs::read(current.join("same"))?, b"KEEP");
        let command = r"/ren ..\old ..\new";
        run(&mut app, &workers, command);
        let prompt = app.command_prompt.clone().unwrap();
        app.update(Message::DecideCommand(prompt, true), &workers);
        wait_idle(&mut app, &workers, command);
        assert!(new.join("nested").is_dir(), "{}", app.note);
        assert_eq!(
            app.tabs[1].history.current(),
            Some(new.join("nested").as_path())
        );
        app.update(Message::Keyboard(Key::Undo), &workers);
        wait_idle(&mut app, &workers, "Undo");
        assert!(old.join("nested").is_dir());
        assert_eq!(
            app.tabs[1].history.current(),
            Some(old.join("nested").as_path())
        );
        Ok(())
    }

    #[test]
    fn external_rename_stops_if_source_parent_or_destination_changes() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let sub = root.path().join("sub");
        let old_parent = root.path().join("backup");
        let original = sub.join("old");
        let target = sub.join("new");
        std::fs::create_dir(&sub)?;
        std::fs::write(&original, b"first")?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(root.path().into());
        let command = r"/ren sub\old new";
        run(&mut app, &workers, command);
        let first = app.command_prompt.clone().unwrap();
        std::fs::rename(&original, sub.join("first"))?;
        std::fs::write(&original, b"second")?;
        app.update(Message::DecideCommand(first, true), &workers);
        wait_idle(&mut app, &workers, "対象の差し替え");
        assert!(!target.try_exists()?);
        run(&mut app, &workers, command);
        let second = app.command_prompt.clone().unwrap();
        std::fs::rename(&sub, &old_parent)?;
        std::fs::create_dir(&sub)?;
        std::fs::rename(old_parent.join("old"), &original)?;
        app.update(Message::DecideCommand(second, true), &workers);
        wait_idle(&mut app, &workers, "同じファイルのまま親だけ差し替え");
        assert!(!target.try_exists()?);
        run(&mut app, &workers, command);
        let third = app.command_prompt.clone().unwrap();
        std::fs::write(&target, b"KEEP")?;
        app.update(Message::DecideCommand(third, true), &workers);
        wait_idle(&mut app, &workers, "同名衝突");
        assert_eq!(std::fs::read(&target)?, b"KEEP");
        assert_eq!(std::fs::read(&original)?, b"second");
        run(&mut app, &workers, r"/ren sub\old other");
        let fourth = app.command_prompt.clone().unwrap();
        std::fs::hard_link(&original, sub.join("link"))?;
        app.update(Message::DecideCommand(fourth, true), &workers);
        wait_idle(&mut app, &workers, "確認後のハードリンク追加");
        assert!(original.is_file() && !sub.join("other").try_exists()?);
        run(&mut app, &workers, r"/ren sub\link other");
        assert!(!app.modal_open() && !sub.join("other").try_exists()?);
        assert!(app.journal.next(false).is_none());
        Ok(())
    }

    #[test]
    fn external_rename_keeps_case_only_spelling_through_undo_and_redo() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("sub");
        std::fs::create_dir(&folder)?;
        let source = folder.join("資料😀.Txt");
        let target = folder.join("資料😀.TXT");
        std::fs::write(&source, b"KEEP")?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(root.path().into());
        let input = r"/ren sub\資料😀.Txt 資料😀.TXT";
        run(&mut app, &workers, input);
        let prompt = app.command_prompt.clone().expect("拡張子の大小文字を変更");
        assert_eq!(prompt.source(), Some(source.as_path()));
        assert_eq!(prompt.destination(), target);
        app.update(Message::DecideCommand(prompt, true), &workers);
        wait_idle(&mut app, &workers, input);
        let actual = || {
            std::fs::read_dir(&folder)
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path()
        };
        assert_eq!(actual(), target, "{}", app.note);
        for (key, expected) in [(Key::Undo, &source), (Key::Redo, &target)] {
            app.update(Message::Keyboard(key), &workers);
            wait_idle(&mut app, &workers, input);
            assert_eq!(&actual(), expected, "{}", app.note);
        }
        run(&mut app, &workers, r"/ren sub\資料😀.TXT 資料😀.TXT");
        assert!(!app.modal_open());
        assert_eq!(std::fs::read(&target)?, b"KEEP");
        Ok(())
    }

    #[test]
    fn external_rename_rejects_changed_spelling_while_awaiting_confirmation() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("sub");
        std::fs::create_dir(&folder)?;
        let source = folder.join("Sample.txt");
        let other = folder.join("sample.txt");
        std::fs::write(&source, b"KEEP")?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(root.path().into());
        run(&mut app, &workers, r"/ren sub\Sample.txt SAMPLE.TXT");
        let prompt = app.command_prompt.clone().unwrap();
        std::fs::rename(&source, &other)?;
        app.update(Message::DecideCommand(prompt, true), &workers);
        wait_idle(&mut app, &workers, "確認中に別の操作で大小文字を変更");
        assert_eq!(std::fs::read_dir(&folder)?.next().unwrap()?.path(), other);
        assert!(app.journal.next(false).is_none());
        assert_eq!(std::fs::read(other)?, b"KEEP");
        Ok(())
    }

    #[test]
    fn external_move_uses_confirmed_names_preserves_twins_and_replays() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("sub");
        std::fs::create_dir(&folder)?;
        let original = folder.join("資料 1.txt");
        let visible = root.path().join("資料 1.txt");
        let target = root.path().join("移動😀.txt");
        std::fs::write(&original, b"source")?;
        std::fs::write(&visible, b"KEEP")?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(root.path().into());
        run(&mut app, &workers, "");
        let input = r#"/move "sub\資料 1.txt" 移動😀.txt"#;
        run(&mut app, &workers, input);
        let cancelled = app.command_prompt.clone().expect("一覧外の移動を確認");
        assert!(cancelled.moving());
        assert_eq!(cancelled.source(), Some(original.as_path()));
        assert_eq!(cancelled.destination(), target);
        app.update(Message::DecideCommand(cancelled.clone(), false), &workers);
        assert!(original.is_file() && !target.try_exists()?);
        run(
            &mut app,
            &workers,
            &format!(r#"/move "{}" "{}""#, original.display(), target.display()),
        );
        let prompt = app.command_prompt.clone().unwrap();
        app.update(Message::DecideCommand(cancelled, true), &workers);
        assert!(app.modal_open() && !app.busy);
        app.update(Message::DecideCommand(prompt.clone(), true), &workers);
        app.update(Message::DecideCommand(prompt, true), &workers);
        wait_idle(&mut app, &workers, input);
        assert_eq!(std::fs::read(&target)?, b"source");
        assert!(!original.try_exists()?);
        assert_eq!(app.current().single_path().as_ref(), Some(&target));
        for (key, moved) in [(Key::Undo, false), (Key::Redo, true)] {
            assert_eq!(app.journal.next(moved).unwrap().len(), 1);
            app.update(Message::Keyboard(key), &workers);
            wait_idle(&mut app, &workers, input);
            assert_eq!(target.is_file(), moved, "{}", app.note);
            assert_eq!(original.is_file(), !moved);
        }
        assert_eq!(std::fs::read(visible)?, b"KEEP");
        Ok(())
    }

    #[test]
    fn external_move_rechecks_both_parents_and_never_overwrites() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let from = root.path().join("from");
        let to = root.path().join("to");
        std::fs::create_dir(&from)?;
        std::fs::create_dir(&to)?;
        let source = from.join("a");
        let target = to.join("a");
        std::fs::write(&source, b"old")?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(root.path().into());
        for scenario in ["source", "from", "to", "occupied"] {
            run(&mut app, &workers, r"/move from\a to");
            let plan = app
                .command_prompt
                .clone()
                .expect("既存フォルダー内の新規名");
            assert_eq!(plan.destination(), target);
            match scenario {
                "source" => {
                    std::fs::rename(&source, root.path().join("old"))?;
                    std::fs::write(&source, b"new")?;
                }
                "from" => {
                    let backup = root.path().join("backup");
                    std::fs::rename(&from, &backup)?;
                    std::fs::create_dir(&from)?;
                    std::fs::rename(backup.join("a"), &source)?;
                }
                "to" => {
                    std::fs::rename(&to, root.path().join("previous"))?;
                    std::fs::create_dir(&to)?;
                }
                _ => std::fs::write(&target, b"KEEP")?,
            }
            app.update(Message::DecideCommand(plan, true), &workers);
            wait_idle(&mut app, &workers, scenario);
            assert_eq!(std::fs::read(&source)?, b"new");
            assert_eq!(target.is_file(), scenario == "occupied");
            assert!(app.journal.next(false).is_none());
        }
        assert_eq!(std::fs::read(target)?, b"KEEP");
        assert_eq!(std::fs::read(root.path().join("old"))?, b"old");
        Ok(())
    }

    #[test]
    fn external_move_folder_rejects_descendants_replacements_and_merges() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let visible = root.path().join("visible");
        let source = visible.join(r"sub\parent");
        let target = visible.join("to");
        std::fs::create_dir_all(source.join("child"))?;
        std::fs::create_dir(&target)?;
        std::fs::write(source.join(r"child\source.txt"), b"old")?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(visible.clone());
        for denied in [
            r"/move sub\parent sub\parent",
            r"/move sub\parent sub\PARENT\child",
            r"/move sub\parent sub\parent\child\new",
            r"/move ..\visible to",
        ] {
            run(&mut app, &workers, denied);
            assert!(!app.modal_open(), "{denied}");
        }
        let input = r"/move sub\parent to";
        for scenario in ["replaced", "occupied"] {
            run(&mut app, &workers, input);
            let prompt = app.command_prompt.clone().expect("フォルダーの移動を確認");
            assert_eq!(prompt.destination(), target.join("parent"));
            if scenario == "replaced" {
                std::fs::rename(&source, visible.join("backup"))?;
                std::fs::create_dir(&source)?;
                std::fs::write(source.join("new.txt"), b"new")?;
            } else {
                std::fs::create_dir(target.join("parent"))?;
                std::fs::write(target.join(r"parent\keep.txt"), b"KEEP")?;
            }
            app.update(Message::DecideCommand(prompt, true), &workers);
            wait_idle(&mut app, &workers, scenario);
            assert!(app.journal.next(false).is_none());
            assert_eq!(std::fs::read(source.join("new.txt"))?, b"new");
        }
        run(&mut app, &workers, input);
        assert!(!app.modal_open());
        assert_eq!(
            std::fs::read(visible.join(r"backup\child\source.txt"))?,
            b"old"
        );
        assert_eq!(std::fs::read(target.join(r"parent\keep.txt"))?, b"KEEP");
        assert!(!target.join(r"parent\new.txt").try_exists()?);
        Ok(())
    }

    #[test]
    fn external_move_rejects_links_ancestors_and_filtered_aliases() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let visible = root.path().join("visible");
        let folder = visible.join("sub");
        let source = folder.join("source");
        std::fs::create_dir_all(&folder)?;
        std::fs::write(&source, b"original")?;
        std::fs::write(visible.join("hidden.txt"), b"KEEP")?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(visible.clone());
        run(&mut app, &workers, "");
        run(&mut app, &workers, "/filter *.png");
        run(&mut app, &workers, r"/move sub\source result");
        let plan = app.command_prompt.clone().unwrap();
        std::fs::hard_link(&source, folder.join("second"))?;
        app.update(Message::DecideCommand(plan, true), &workers);
        wait_idle(&mut app, &workers, "確認後にハードリンク追加");
        for input in [
            r"/move sub\source result",
            r"/move sub\source result:other",
            r"/move ..\visible result",
            r"/move hidden.txt result",
            r"/move ..\VISIBLE\hidden.txt result",
            r"/move ..\visible\hidden.txt result",
        ] {
            run(&mut app, &workers, input);
            assert!(!app.modal_open(), "{input}");
            assert!(!visible.join("result").try_exists()?);
        }
        assert_eq!(std::fs::read(source)?, b"original");
        assert_eq!(std::fs::read(visible.join("hidden.txt"))?, b"KEEP");
        assert!(app.journal.next(false).is_none());
        Ok(())
    }

    #[test]
    fn nested_copy_confirms_both_paths_once_and_rechecks_identity_before_dispatch() -> io::Result<()>
    {
        let root = tempfile::tempdir()?;
        let folder = root.path().join("sub");
        std::fs::create_dir(&folder)?;
        let original = folder.join("資料 1.txt");
        let output = root.path().join("複製.txt");
        std::fs::write(&original, b"first")?;
        let workers = Workers::new(Default::default());
        let mut app = Explorer::create(None);
        app.current().history.visit(root.path().into());
        let input = r#"/copy "sub\資料 1.txt" 複製.txt"#;
        run(&mut app, &workers, input);
        let first = app.command_prompt.clone().unwrap();
        assert_eq!(first.destination(), output);
        assert!(app.modal_open() && !output.try_exists()?);
        std::fs::rename(&original, folder.join("退避"))?;
        std::fs::write(&original, b"second")?;
        app.update(Message::DecideCommand(first.clone(), true), &workers);
        wait_idle(&mut app, &workers, "差し替え");
        assert!(!output.try_exists()?);
        run(
            &mut app,
            &workers,
            &format!(r#"/copy "{}" 複製.txt"#, original.display()),
        );
        let second = app.command_prompt.clone().unwrap();
        app.update(Message::DecideCommand(first, true), &workers);
        assert!(app.modal_open() && !app.busy);
        app.update(Message::DecideCommand(second, true), &workers);
        wait_idle(&mut app, &workers, "コピー");
        assert_eq!(std::fs::read(&output)?, b"second");
        app.update(Message::Keyboard(Key::Undo), &workers);
        wait_idle(&mut app, &workers, "Undo");
        assert!(!output.try_exists()?);
        assert_eq!(std::fs::read(&original)?, b"second");
        run(&mut app, &workers, input);
        let third = app.command_prompt.clone().unwrap();
        std::fs::write(&output, b"keep")?;
        app.update(Message::DecideCommand(third, true), &workers);
        wait_idle(&mut app, &workers, "既存の出力");
        assert_eq!(std::fs::read(output)?, b"keep");
        Ok(())
    }
}
