//! ファイル操作コマンド。名前をシェルのコマンドとして実行しない。
use super::*;
use crate::file_drop::{Effect, Items};

enum Intent {
    Select,
    Rename(String),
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

fn create(path: &Path, folder: bool) -> io::Result<crate::journal::Group> {
    let kind = if folder {
        NewItem::Folder
    } else {
        NewItem::TextFile
    };
    let file = kind.create_exact(path)?;
    Ok(crate::journal::Step::created(path, file))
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
            ("mkdir" | "touch", [leaf]) => {
                let leaf = current_name(parent, leaf)?;
                let path = parent.join(leaf);
                let file_name = OsString::from(leaf);
                let folder = name == "mkdir";
                let language = current();
                self.run_background(
                    move || {
                        create(&path, folder)
                            .map(|record| {
                                Some(ItemChange::Created {
                                    name: file_name,
                                    rename: false,
                                    record,
                                })
                            })
                            .map_err(|e| {
                                language.setting_error("新規作成できませんでした（{0}）", &e)
                            })
                    },
                    true,
                    ctx,
                );
                return Ok(());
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
            ("ren", [old, new]) => (*old, Intent::Rename(current_name(parent, new)?.into())),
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
        let query = if matches!(intent, Intent::Select) {
            query
        } else {
            current_name(parent, query)?
        };
        let query = query.to_owned();
        let prior = tab.selection.clone();
        let (id, revision) = (tab.id, tab.order_revision);
        let visible = tab.order.visible.clone();
        let entries = tab.entries.clone();
        self.busy = true;
        self.note.clear();
        _ = ctx.submit(
            move |task| {
                let mut selected = Selection::default();
                let mut first = None;
                if matches!(intent, Intent::Select) {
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
            Intent::Select => {}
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
        assert!(create(&path, false).is_err());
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
}
