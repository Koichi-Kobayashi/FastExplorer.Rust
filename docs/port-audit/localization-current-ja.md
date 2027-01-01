# 表示言語と翻訳の再確認

初回の [言語別・画面別の監査](localization-audit.md) に対する追跡記録。WPF版 `a6c7cf7` とRust版 `c20f0c5` 以降が対象。初回集計の生成物はそのまま保存した。

## Rust版の辞書

リポジトリ直下で `pwsh -NoProfile -File docs/port-audit/scripts/Measure-LanguageCoverage.ps1` を実行。起動時に読み込む辞書と同じ [labels.txt](../../src/labels.txt) を使い、列数、キー重複、空白だけの値、置換変数の出現回数、タブと改行記号を照合した。数値は言語ごとのキー数。日本語は原文列。

| 言語 | 対象キー数 | 対応済み | 未対応 | 形式不整合 | 要レビュー |
| --- | ---: | ---: | ---: | ---: | ---: |
| ja-JP | 882 | 882 | 0 | 0 | 0 |
| en-US | 882 | 882 | 0 | 0 | 0 |
| zh-Hans | 882 | 882 | 0 | 0 | 12 |
| es-ES | 882 | 882 | 0 | 0 | 0 |
| de-DE | 882 | 882 | 0 | 0 | 0 |
| fr-FR | 882 | 882 | 0 | 0 | 0 |
| ko-KR | 882 | 882 | 0 | 0 | 0 |
| hi-IN | 882 | 882 | 0 | 0 | 0 |

辞書の充足率は、日本語を除く7言語で、空欄と形式不整合を除いたセル数を分子とし **6,174 / 6,174 = 100%**。原文を含めて7,056セル。前回の875キーに、展開を取り消した後の残存項目と退避先、アプリの起動とプロパティなどのエラーに関する7キーを追加した。ZIPの並列圧縮とドライブの空き領域に関する既存の説明も更新した。要レビューは日本語と文字列が完全一致した他言語の内数で、「保存」「警告」「最高」「平均」「秒」「1秒前」など日中共通の表記を含む。訳文の意味や使い分けの妥当性、辞書を経由しない文の有無、実画面での切れはこの指標からは判断できない。WPFの590キーにはRustとは異なる文章や画面、空の日時接尾辞もあるため分母には含めていない。

## 操作ごとの変更

| ID | 実装・比較 | 試験と残る差 |
| --- | --- | --- |
| 19-02・21-02 | WPFの `App.LoadLanguageOnStartup` と `LocalizationHelper.NormalizeLanguageCode` を照合。初回はWindows表示言語を使用。共有設定は短縮コードと正式コードを受理し、未知の共有コードは英語とする。 | `short_wpf_codes_and_display_languages_match` で地域違いの言語IDも照合。従来のRust専用設定で無効な値が明記されたときだけ旧仕様の日本語を維持。 |
| 07-53・21-03 | コマンド解析、ファイル名検査、引数・引用符・ペインのエラー、起動と作成の失敗を表示言語で組み立てる。別名はWPFの `CommandBarService.RegisterCommands` を参照。 | `translated_command_errors_reach_the_status_for_each_language`、`aliases_reuse_command_parsing_without_changing_quoted_paths_or_pane_flags`。単独の `/r` は更新、コマンドを伴う `/R` は従来の右ペイン指定。WPF自身が未実装を返す `grep` と `findstr` は提供しない。 |
| 10-05・10-06・10-52 | WPFのNewFolder・NewTextDocument・TodayOnlyと各言語の訳文を照合。UI側の言語で既定名を決め、仕分けのバックグラウンド再検査も同じ言語で行う。短い日付中のスラッシュはハイフンに変換し、不正なファイル名になる日付は数値形式に戻す。 | `localized_new_items_are_numbered_without_overwriting_any_files`。各言語のファイルとフォルダーを専用の一時領域に作成し衝突時の連番とパス文字の拒否を確認。実デスクトップへの仕分け操作は行わない。 |
| 19-14・21-06・21-07 | 設定に一覧と同じ描画用書式で日時見本を表示。韓国語の年月日をWPFの接尾辞に合わせた。選択サイズの小数点には独仏西語のコンマを使用。 | `setting_examples_use_the_actual_formatter_in_every_language`、`status_size_uses_the_display_language_without_changing_units`。一覧のKBの桁区切りと短い時刻はWindowsの地域設定を継続。アプリ表示の英語などの日付順は各言語の可読性を優先。 |
| 21-04・21-08 | 表示専用の列、お気に入りの表示名、プロパティの種類・サイズ・失敗と説明、ドラッグ・貼り付け・転送の診断を補完。日時設定は横幅に応じ折り返す。 | `all_languages_render_settings_guide_and_history_without_saving` と各画面の表示は区別。全メニュー、OS側エラー、Shell拡張、極端に狭い画面、読み上げの全言語での検証は残る。 |

## 再確認の方法

1. 使い捨ての設定フォルダーとファイルを用意し、対象アプリだけに `FAST_EXPLORER_SETTINGS_DIR` を指定する。既存の共有設定は編集しない。
2. テスト用の `window_settings.json` に `{"LanguageCode":"de"}` を設定して起動。コマンド欄で `/open "nonexistent_probe` を確定し、ステータスに「Schließen Sie die Anführungszeichen.」と出て実行されないことを確認する。
3. 設定の一覧ページで日時形式を切り替え、見本と一覧の表記を比較する。プロパティの全般と詳細、列ヘッダーのヒント、圧縮中の単数と複数、セッション復旧画面のパス、翻訳に含まれる記号を確認する。
4. 8言語について狭い窓と通常の窓で同じ操作を行い、特に長い文の折り返し、操作ボタンの見切れ、パスに含まれる文字列 `{0}` が変化しないことを確認する。
