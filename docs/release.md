# Windows x64 版のリリース

[Publish-Release.ps1](../scripts/Publish-Release.ps1) は `Koichi-Kobayashi/FastExplorer.Rust` の `main` 専用です。既定では正式版として GitHub Releases の最新版を更新します。**検証用に公開する場合は `-Prerelease` を指定します。** この場合は正式版の Latest を維持します。

## 準備

- [ビルド環境](../README.md#開発環境)に加えて、PowerShell 7.2 以上、Git for Windows、Git Credential Manager を用意します。GitHub CLI は不要です。
- `origin` の取得先と Push 先はどちらも `https://github.com/Koichi-Kobayashi/FastExplorer.Rust.git` のみとします。SSH、別のフォーク、複数の Push 先は受け付けません。
- [Git の認証ヘルパー](https://git-scm.com/docs/git-credential) で GitHub にサインインしておきます。認証情報は実行中だけ使います。トークンをファイルやコマンド引数に記入する必要はありません。公開には書き込み権限が必要です。事前検査に成功しても、ブランチ保護やトークンの権限によっては実際の操作が拒否されます。
- スクリプトは Cargo のビルドスクリプトやテストを実行します。公開権限を持つアカウントでは信頼できるコードだけを実行してください。
- `-Sign` でバージョン更新コミットとタグの両方に Git 署名を要求できます。事前に Git で署名・検証できるようにします。これは EXE のコード署名とは別です。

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

リポジトリのルートで実行します。以下の `0.4.0` は例です。公開する番号は正式版とプレリリースを通して未使用のものを指定します。

```powershell
./scripts/Publish-Release.ps1 -Version 0.4.0 -Prerelease -Sign -WhatIf
```

GitHub に読み取り接続し、公開先、権限、未コミット・未追跡の変更、バージョンの整合性、リモートとの関係、ローカルとリモートのタグ、公開済みリリース、下書きを確認します。日付だけ違う同じバージョンも拒否します。ビルド、コミット、タグ作成、Push、GitHub への書き込みは行いません。

**未 Push のコミットはすべて公開対象です。** 表示されるコミット一覧とリリース本文を確認してください。

## 3. ビルドと公開

署名付きプレリリースの例です。正式な最新版を公開する場合に限り `-Prerelease` を外してください。

```powershell
./scripts/Publish-Release.ps1 -Version 0.4.0 -Prerelease -Sign
```

コミット済みのソースを `target/release-check` 以下に展開し、バージョンと履歴の日付を反映します。設定と一時データも分けて、fmt、Clippy、テスト、Release ビルドを順に実行します。EXE のバージョン、x64、ビルド環境のパスが残っていないかを調べ、配布する EXE のパスと SHA256 を表示します。この検査であらゆる個人情報を検出できるわけではありません。

| 確認 | 入力 | その時点で中止した場合 |
|---|---|---|
| コミットと Push の前 | 表示されたタグ名をそのまま入力。例 `v0.4.0_(2027-01-01)` | ビルド用の作業ファイルだけが残ります |
| 公開の直前 | プレリリースは `プレリリース公開`、正式版は `公開` と入力 | Push 済みの main とタグ、EXE 付きの下書きが残ります |

それ以外の入力は中止です。確認をスキップするオプションはありません。

最初の確認後にバージョンと履歴だけを日本語でコミットし、注釈付きタグを作ります。`-Sign` を指定した場合は、`git verify-commit` と `git verify-tag` の両方に成功してから [git push --atomic](https://git-scm.com/docs/git-push) で main とタグを一緒に送ります。署名や検証の失敗時はローカルの変更を残して停止します。

[GitHub Releases](https://docs.github.com/en/rest/releases/releases) に指定の公開種別で下書きを作成し、`FastExplorer.exe` だけを添付します。アップロード後と公開直前にサイズと SHA256 を照合します。公開後は認証なしでプレリリースならタグ別、正式版なら Latest の公開種別と添付情報を確認し、ダウンロードした内容も照合します。

## 中断・失敗時

- **ビルド中**　元のソースにはまだ書き込んでいません。問題を直してから再実行します。
- **コミットや Push の途中**　`git status`、`git log -1`、`git tag --list`、`git ls-remote origin` で到達点を確認します。失敗時の自動リセットやタグ削除、強制 Push は行いません。
- **Push 後**　[リリース一覧](https://github.com/Koichi-Kobayashi/FastExplorer.Rust/releases) から既存のタグと下書きを確認します。再実行による上書きはできません。手動で続ける場合は、公開種別、対象コミット、本文、添付ファイル、SHA256 を再確認します。
- **公開後の照合で失敗**　公開済みの可能性があります。ダウンロードしたファイルは実行せず、`Get-FileHash -Algorithm SHA256 -LiteralPath .\FastExplorer.exe` で配布対象のハッシュと照合します。

## スクリプトの回帰テスト

```powershell
./scripts/Test-Release.ps1
```

Git 通信をローカルファイルに限定し、使い捨てのリポジトリでコミット・タグ・Push を検証します。署名と検証、認証、GitHub API、ビルド、確認入力、ダウンロードは模擬します。実際のリリースは作成しません。
