//! 実際の一時ZIPをワーカーから展開し、操作元の一覧を再取得するところまで確認する。
use super::*;
use crate::archive::{Job, Mode};
use std::{fs, io::Write};

fn wait(app: &mut Explorer, ctx: &Workers) {
    let until = Instant::now() + Duration::from_secs(12);
    while app.busy || app.current().loading || app.current().sort_task.is_some() {
        assert!(Instant::now() < until, "{}", app.note);
        if let Some(message) = ctx.next() {
            app.update(message, ctx);
        } else {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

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
        wait(&mut app, &ctx);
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
        wait(&mut app, &ctx);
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

#[test]
fn archive_merge_keeps_the_zip_selected_but_direct_files_are_revealed() -> io::Result<()> {
    for (mode, entries, expected) in [
        (Mode::Here, &["資料/新規.txt"][..], "書庫.zip"),
        (Mode::Smart, &["資料/新規.txt"][..], "書庫.zip"),
        (Mode::Here, &["単独.txt"][..], "単独.txt"),
        (Mode::Smart, &["単独.txt"][..], "単独.txt"),
        (Mode::Here, &["資料/新規.txt", "追加.txt"][..], "追加.txt"),
    ] {
        let root = tempfile::tempdir()?;
        let folder = root.path();
        fs::create_dir(folder.join("資料"))?;
        fs::write(folder.join("資料/既存.txt"), b"original")?;
        let mut zip = zip::ZipWriter::new(fs::File::create_new(folder.join("書庫.zip"))?);
        for &entry in entries {
            zip.start_file(entry, zip::write::SimpleFileOptions::default())?;
            zip.write_all(b"new")?;
        }
        zip.finish()?;
        let ctx = Workers::new(egui::Context::default());
        let mut app = Explorer::create(None);
        app.navigate(folder.into(), &ctx);
        wait(&mut app, &ctx);
        let tab = app.current();
        let pos = tab
            .entries
            .iter()
            .position(|entry| entry.name == "書庫.zip")
            .unwrap();
        tab.select(pos, false, false);
        app.start_archive(Job::new(mode), &ctx);
        wait(&mut app, &ctx);
        assert_eq!(fs::read(folder.join("資料/既存.txt"))?, b"original");
        for entry in entries {
            assert_eq!(fs::read(folder.join(entry))?, b"new");
        }
        let tab = app.current();
        let names = tab.selected_paths(folder.into()).collect();
        assert_eq!(names, [folder.join(expected)]);
        assert_eq!(tab.entries[tab.cursor.unwrap()].name, expected);
    }
    Ok(())
}
