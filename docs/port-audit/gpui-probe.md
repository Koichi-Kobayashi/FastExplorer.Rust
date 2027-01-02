# GPUI 版の操作差を観測する追加試験

対象は `c8deaaa`。監査時は git archive で展開した検証用コピーにだけ以下の処理を追加した。元リポジトリのテストは変更していない。テストの正常終了は観測完了を意味し、通常版との一致を保証しない。Ctrl+W と Ctrl+T は実ウィンドウへ GPUI イベントを送った。ほかはモデルまたは UI 内部の関数を直接呼んだ。

## 取得した結果

```text
QA refresh selected_before=2 selected_after=0
QA ctrl-w (tabs,id,locked) before=(2, 1, true) after=(1, 2, false)
QA ctrl-t first=(2, 3, false) held=(3, 4, false)
QA language before_split=en-US after_split=ja-JP
QA tag tab="tag:old" old_resolves=false new_resolves=true
```

## 再現用の手順

1. 検証用コピーを作り、そのコピーだけで作業する。Cargo の出力先は元の作業ツリーと共有しない。
2. `src/gpui/tabs/transfer/drag/window_test.rs` の末尾に以下の関数を加える。同ファイルの `run(cx).await;` を `audit_single(cx).await;` に変更する。通常のウィンドウ間ドラッグテストは別途、元のソースで実行する。
3. 次のコマンドで新しい空の設定先を指定して実行する。マウスカーソル、実際のクリップボード、利用中の設定には入力しない。

```powershell
$env:FAST_EXPLORER_SETTINGS_DIR = (New-Item -ItemType Directory -Path ("test-" + [guid]::NewGuid())).FullName
$env:FAST_EXPLORER_GPUI_TEST_TAG_WRITES = '0'
$env:RUST_MIN_STACK = '12582912'
cargo test --locked --no-default-features --features gpui --bin FastExplorerGpui -- --ignored --exact gui::tabs::transfer::drag::window_test::drag_between_windows --test-threads=1 --nocapture
```

## 観測用コード

```rust
// c8deaaa の検証用スナップショットでのみ追加。テスト用 GPUI の入力キューを使う。
async fn audit_single(cx: &mut AsyncApp) {
    use crate::language::{Language, current};
    let temp = tempfile::tempdir().unwrap();
    for n in 1..=3 {
        std::fs::write(temp.path().join(format!("{n}.txt")), []).unwrap();
    }
    let mut tab = crate::gui::model::Tab::new(1, temp.path().to_owned());
    let job = tab.request(Action::Refresh).unwrap().run();
    assert!(tab.apply(job));
    tab.select(0, false, false);
    tab.select(2, true, false);
    let selected = tab.selection_count();
    let job = tab.request(Action::Refresh).unwrap().run();
    assert!(tab.apply(job));
    println!(
        "QA refresh selected_before={selected} selected_after={}",
        tab.selection_count()
    );
    let workspace = cx.new(|_| Workspace::default());
    let handle = open(cx, workspace, false).await;
    handle
        .update(cx, |root, window, cx| {
            root.profile.data = serde_json::json!({"LanguageCode":"ja-JP"});
            root.setup_appearance(&root.profile.data.clone());
            root.pages[0].tab.locked = true;
            root.add(Default::default(), window, cx);
            root.activate(0, window, cx);
        })
        .unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(180))
        .await;
    let key = |key: &'static str, is_held, cx: &mut AsyncApp| {
        AnyWindowHandle::from(handle)
            .update(cx, |_, win, cx| {
                win.dispatch_event(
                    PlatformInput::KeyDown(gpui::KeyDownEvent {
                        keystroke: gpui::Keystroke::parse(key).unwrap(),
                        is_held,
                        prefer_character_input: false,
                    }),
                    cx,
                );
            })
            .unwrap();
    };
    let state = |cx: &mut AsyncApp| {
        handle
            .read_with(cx, |r, _| (r.pages.len(), r.tab().id, r.tab().locked))
            .unwrap()
    };
    let before = state(cx);
    key("ctrl-w", false, cx);
    let after = state(cx);
    println!("QA ctrl-w (tabs,id,locked) before={before:?} after={after:?}");
    key("ctrl-t", false, cx);
    let first = state(cx);
    key("ctrl-t", true, cx);
    println!("QA ctrl-t first={first:?} held={:?}", state(cx));
    handle
        .update(cx, |root, window, cx| {
            Language::parse("en-US").activate();
            let lang = current().code();
            root.split(window, cx);
            println!(
                "QA language before_split={lang} after_split={}",
                current().code()
            );
            root.library.borrow_mut().tags.insert(
                "old".into(),
                std::sync::Arc::new(vec!["C:\\example.txt".into()]),
            );
            root.add("tag:old".into(), window, cx);
            let mut tags = root.library.borrow_mut();
            assert!(tags.rename_tag("old", "new"));
            println!(
                "QA tag tab={:?} old_resolves={} new_resolves={}",
                root.tab().path(),
                tags.tags.contains_key("old"),
                tags.tags.contains_key("new")
            );
            window.remove_window();
        })
        .unwrap();
}
```

追加で `src/gpui/operations/transfer.rs` の `Mode::for_cut(true).moves` に C ドライブから D ドライブ、同一サーバーの異なる UNC 共有のパスを与えると両方とも true だった。これはフォルダー結合用の補助判定で、通常の Ctrl+V の実行経路を通した結果ではない。通常貼り付けについては[別冊の静的調査](gpui-operations.md)を参照。
