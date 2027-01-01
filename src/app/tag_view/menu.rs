//! タグ結果から開くメニュー。表示を待つ間と、Shell に渡す前に実体を確認する。
use super::*;
use crate::context_menu::tagged::{Choice, Menu};
use fast_explorer::shell::menu::{Prepared, associations};
use windows::Win32::Foundation::{E_ABORT, POINT};

impl TaggedSelection {
    pub(crate) fn prepare_menu(&self) -> windows::core::Result<Prepared> {
        if !self.shared_menu_parent() {
            return Err(E_ABORT.into());
        }
        // Shell 拡張と従来メニューはどちらもワーカーで絶対 PIDL を生成する。
        // 遅い名前解決中に親や対象が入れ替わった場合、別の項目へ引き継がない。
        let check = || {
            if self.validate(&Task::default(), Action::GroupProperties) {
                Ok(())
            } else {
                Err(windows::core::Error::new(
                    E_ABORT,
                    crate::language::tr("選択内容を確認してください"),
                ))
            }
        };
        check()?;
        let prepared = Prepared::new(&self.paths())?;
        check()?;
        Ok(prepared)
    }
}

impl Explorer {
    pub(super) fn show_tag_menu(
        &mut self,
        row: usize,
        point: POINT,
        selected: TaggedSelection,
        ctx: &Workers,
    ) {
        let Some((view, item, id)) = self.tag_row(row) else {
            return;
        };
        let count = selected.selection.count(selected.rows.len());
        let common = count == 1 || selected.shared_menu_parent();
        let result = Menu::build(
            item,
            (count > 1).then_some(&selected),
            common,
            self.preferences,
            &self.tags,
            id,
        )
        .and_then(|menu| menu.show(point, selected.clone()));
        match result {
            Ok(Some(Choice::Action(action))) => self.update(view.action(row, action), ctx),
            Ok(Some(Choice::Classic)) => self.classic(point, move || selected.prepare_menu(), ctx),
            Ok(Some(Choice::Application(key))) if count == 1 && !item.directory => {
                let file = item.path.to_path_buf();
                let language = self.display_language;
                self.run_background(
                    move || {
                        if !selected.validate(&Task::default(), Action::OpenWith) {
                            return Err("選択内容を確認してください".into());
                        }
                        associations::open(file.clone(), key)
                            .map_err(|e| language.open_with_error(e))?;
                        Ok(Some(crate::app::ItemChange::Opened(file)))
                    },
                    false,
                    ctx,
                );
            }
            Ok(Some(Choice::Refresh)) => self.current().load(crate::app::Destination::Refresh, ctx),
            Ok(_) => {}
            Err(error) => self.note = error.message(),
        }
    }
}
