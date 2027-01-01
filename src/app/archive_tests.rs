//! 実際の一時ZIPをワーカーから展開し、操作元の一覧を再取得するところまで確認する。
use super::*;
use crate::archive::{Job, Mode};
use std::{fs, io::Write};

#[test]
fn archive_selection_uses_committed_folder_names_in_display_order() -> io::Result<()> {
    for mode in [Mode::Extract, Mode::Here, Mode::Smart] {
        let root = tempfile::tempdir()?;
        let folder = root.path();
        fs::create_dir(folder.join("先頭2"))?;
        for name in ["先頭10", "先頭2"] {
            let mut zip =
                zip::ZipWriter::new(fs::File::create_new(folder.join(format!("{name}.zip")))?);
            zip.start_file(
                format!("{name}/資料.txt"),
                zip::write::SimpleFileOptions::default(),
            )?;
            zip.write_all(b"ok")?;
            zip.finish()?;
        }
        let ctx = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.navigate(folder.into(), &ctx);
        let wait = |app: &mut Explorer| {
            let until = Instant::now() + Duration::from_secs(12);
            while app.busy || app.current().loading || app.current().sort_task.is_some() {
                assert!(Instant::now() < until, "{}", app.note);
                if let Some(message) = ctx.next() {
                    app.update(message, &ctx);
                } else {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        };
        wait(&mut app);
        let tab = app.current();
        for (i, name) in ["先頭10.zip", "先頭2.zip"].iter().enumerate() {
            let index = tab
                .entries
                .iter()
                .position(|entry| entry.name == *name)
                .unwrap();
            tab.select(index, i > 0, false);
        }
        app.start_archive(Job::new(mode), &ctx);
        wait(&mut app);
        let tab = app.current();
        let selected: Vec<_> = tab
            .order
            .visible
            .iter()
            .copied()
            .filter(|&i| tab.selection.contains(i))
            .collect();
        let names: Vec<_> = selected
            .iter()
            .map(|&i| tab.entries[i].name.to_string_lossy())
            .collect();
        if mode == Mode::Extract {
            assert_eq!(names, ["先頭2 (1)", "先頭10"]);
        } else {
            // 「ここに展開」では既存の先頭2へ結合され、新規作成の先頭10だけが選択される。
            assert_eq!(names, ["先頭10"]);
        }
        assert_eq!(tab.cursor, selected.first().copied());
        assert_eq!(tab.anchor, tab.cursor);
        assert_eq!(app.transfer_report.is_some(), mode == Mode::Extract);
    }
    Ok(())
}
