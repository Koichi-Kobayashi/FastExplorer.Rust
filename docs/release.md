# Windows x64 版のリリース

[Publish-Release.ps1](../scripts/Publish-Release.ps1) は `Koichi-Kobayashi/FastExplorer.Rust` の `main` 専用です。正式版として GitHub Releases の最新版を更新します。

## 準備

- [ビルド環境](../README.md#開発環境)に加えて、PowerShell 7.2 以上、Git for Windows、Git Credential Manager を用意します。GitHub CLI は不要です。
- `origin` の取得先と Push 先はどちらも `https://github.com/Koichi-Kobayashi/FastExplorer.Rust.git` のみとします。SSH、別のフォーク、複数の Push 先は受け付けません。
- [Git の認証ヘルパー](https://git-scm.com/docs/git-credential) で GitHub にサインインしておきます。認証情報は実行中だけ使います。トークンをファイルやコマンド引数に記入する必要はありません。公開には書き込み権限が必要です。事前検査に成功しても、ブランチ保護やトークンの権限によっては実際の操作が拒否されます。
- スクリプトは Cargo のビルドスクリプトやテストを実行します。公開権限を持つアカウントでは信頼できるコードだけを実行してください。

## 1. 更新履歴の準備

[CHANGELOG.md](../CHANGELOG.md) の最新バージョンの上に、今回の見出しと変更点を追加します。例えば以下の形式です。

```markdown
## 未リリース

### 改善と修正

- フォルダーを開くときの表示を改善しました。
```

- 見出しと箇条書きは設定画面にも表示されます。新しい文言は [src/labels.txt](../src/labels.txt) に既存の順序で8言語分追加します。
- 更新履歴と翻訳を含む変更をローカルの `main` にコミットします。まだ Push する必要はありません。`Cargo.toml` と `Cargo.lock` は前のバージョンのままにします。
- 直前の版の見出しが現在の Cargo バージョンと一致することを確認します。次の版の見出しには `## 未リリース` の代わりに `## 0.3.2 — YYYY-MM-DD` のように指定版と実行日の組み合わせも使えます。

## 2. 公開前の確認

リポジトリのルートで実行します。以下の `0.3.2` は例です。

```powershell
./scripts/Publish-Release.ps1 -Version 0.3.2 -WhatIf
```

GitHub に読み取り接続し、公開先、権限、未コミット・未追跡の変更、バージョンの整合性、リモートとの関係、ローカルとリモートのタグ、公開済みリリース、下書きを確認します。日付だけ違う同じバージョンも拒否します。ビルド、コミット、タグ作成、Push、GitHub への書き込みは行いません。

**未 Push のコミットはすべて公開対象です。** 表示されるコミット一覧とリリース本文を確認してください。

## 3. ビルドと公開

```powershell
./scripts/Publish-Release.ps1 -Version 0.3.2
```

コミット済みのソースを `target/release-check` 以下に展開し、バージョンと履歴の日付を反映します。設定と一時データも分けて、fmt、Clippy、テスト、Release ビルドを順に実行します。EXE のバージョン、x64、ビルド環境のパスが残っていないかを調べ、配布する EXE のパスと SHA256 を表示します。この検査であらゆる個人情報を検出できるわけではありません。

| 確認 | 入力 | その時点で中止した場合 |
|---|---|---|
| コミットと Push の前 | 表示されたタグ名をそのまま入力。例 `v0.3.2_(2026-12-29)` | ビルド用の作業ファイルだけが残ります |
| 正式公開の直前 | `公開` と入力 | Push 済みの main とタグ、EXE 付きの下書きが残ります |

それ以外の入力は中止です。確認をスキップするオプションはありません。

最初の確認後にバージョンと履歴だけを日本語でコミットし、注釈付きタグを作ります。[git push --atomic](https://git-scm.com/docs/git-push) で main とタグを一緒に送り、[GitHub Releases](https://docs.github.com/en/rest/releases/releases) に下書きを作成します。添付するのは `FastExplorer.exe` だけです。アップロード後と正式公開の直前にサイズと SHA256 を照合し、公開後は認証なしでダウンロードした内容も照合します。

## 中断・失敗時

- **ビルド中**　元のソースにはまだ書き込んでいません。問題を直してから再実行します。
- **コミットや Push の途中**　`git status`、`git log -1`、`git tag --list`、`git ls-remote origin` で到達点を確認します。失敗時の自動リセットやタグ削除、強制 Push は行いません。
- **Push 後**　[リリース一覧](https://github.com/Koichi-Kobayashi/FastExplorer.Rust/releases) から既存のタグと下書きを確認します。再実行による上書きはできません。手動で続ける場合は、対象コミット、本文、添付ファイル、SHA256 を再確認します。
- **公開後の照合で失敗**　公開済みの可能性があります。ダウンロードしたファイルは実行せず、`Get-FileHash -Algorithm SHA256 -LiteralPath .\FastExplorer.exe` で配布対象のハッシュと照合します。

## スクリプトの回帰テスト

```powershell
./scripts/Test-Release.ps1
```

Git 通信をローカルファイルに限定し、使い捨てのリポジトリでコミット・タグ・Push を検証します。認証、GitHub API、ビルド、確認入力は模擬します。実際のリリースは作成しません。
