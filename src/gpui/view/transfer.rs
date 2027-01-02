//! 転送中だけ、通常の件数表示を進捗とキャンセルボタンに置き換える。
use super::{Explorer, Palette, tr};
use fast_explorer::shell::{TransferProgress, TransferStage};
use gpui::{Context, Div, Window, div, prelude::*, px, relative, rgb};
use std::sync::Arc;

const WARNING: &str =
    "中止後も転送済みの項目は残ります。記録が終わっていないコピーは元に戻せません。";

struct CancelHint(Palette, &'static str);

impl Render for CancelHint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = self.0;
        div()
            .max_w(px(340.))
            .p(px(8.))
            .rounded_md()
            .shadow_md()
            .bg(rgb(p.surface))
            .border_1()
            .border_color(rgb(p.line))
            .text_color(rgb(p.text))
            .text_size(px(13.))
            .child(self.1)
    }
}

fn description(stage: TransferStage) -> (&'static str, Option<String>) {
    match stage {
        TransferStage::Preparing => (tr("転送を準備しています…"), None),
        TransferStage::Shell(percent) => (tr("転送中…"), percent.map(|n| format!("{n}%"))),
        TransferStage::Recording { done, total } => {
            (tr("コピー履歴を記録中…"), Some(format!("{done} / {total}")))
        }
    }
}

// ボタンを押してから離すまでに別の転送が始まっても、その転送には触れない。
fn cancel(active: Option<&Arc<TransferProgress>>, target: &Arc<TransferProgress>) -> bool {
    if !active.is_some_and(|current| Arc::ptr_eq(current, target)) || target.cancelled() {
        return false;
    }
    target.cancel();
    true
}

pub(super) fn status(
    bar: Div,
    progress: &Arc<TransferProgress>,
    p: Palette,
    cx: &mut Context<Explorer>,
) -> Div {
    if progress.cancelled() {
        return bar.child(div().truncate().child(tr("中止しています…")));
    }
    let (label, amount) = description(progress.stage());
    // 分割ペインでは説明を先に省略し、進捗の数値とボタンを残す。
    let info = div()
        .flex_1()
        .flex()
        .min_w_0()
        .overflow_hidden()
        .gap(px(5.))
        .child(div().min_w_0().truncate().child(label))
        .when_some(amount, |d, amount| {
            d.child(div().flex_none().text_color(rgb(p.accent)).child(amount))
        });
    let target = Arc::clone(progress);
    let warning = tr(WARNING);
    let button = div()
        .id(("transfer-cancel", Arc::as_ptr(progress) as usize))
        .role(gpui::Role::Button)
        .aria_label(tr("キャンセル"))
        .tooltip(move |_, cx| cx.new(|_| CancelHint(p, warning)).into())
        .flex_none()
        .max_w(relative(0.55))
        .flex()
        .items_center()
        .justify_center()
        .px(px(10.))
        .h(px(22.))
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(p.line))
        .bg(rgb(p.surface))
        .text_color(rgb(p.text))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(p.hover)))
        .child(div().truncate().child(tr("キャンセル")))
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            if cancel(this.ops.transfer_progress(), &target) {
                cx.notify();
            }
        }));
    bar.gap(px(6.)).child(info).child(button)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Language;

    #[test]
    fn transfers_use_localized_stages_and_only_report_known_amounts() {
        for language in Language::all() {
            language.with_active(|| {
                let (preparing, count) = description(TransferStage::Preparing);
                assert_eq!(count, None);
                let (shell, percent) = description(TransferStage::Shell(None));
                assert_eq!(percent, None);
                assert_eq!(
                    description(TransferStage::Shell(Some(37))),
                    (shell, Some("37%".into()))
                );
                let (recording, count) =
                    description(TransferStage::Recording { done: 2, total: 5 });
                assert_eq!(count.as_deref(), Some("2 / 5"));
                if language != Language::default() {
                    assert_ne!(preparing, "転送を準備しています…");
                    assert_ne!(shell, "転送中…");
                    assert_ne!(recording, "コピー履歴を記録中…");
                    assert_ne!(tr(WARNING), WARNING);
                }
            });
        }
    }

    #[test]
    fn cancel_only_once_for_the_transfer_shown_in_this_pane() {
        let target = Arc::new(TransferProgress::default());
        let other = Arc::new(TransferProgress::default());
        assert!(!cancel(None, &target));
        assert!(!cancel(Some(&other), &target));
        assert!(!target.cancelled());
        assert!(cancel(Some(&target), &Arc::clone(&target)));
        assert!(target.cancelled());
        assert!(!cancel(Some(&target), &target));
        assert!(!other.cancelled());
    }
}
