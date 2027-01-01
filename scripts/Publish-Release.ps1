#requires -Version 7.2
<#
.SYNOPSIS
    Fast Explorer の Windows x64 版を検証し、GitHub Releases に公開します。
.EXAMPLE
    ./scripts/Publish-Release.ps1 -Version 0.3.2 -WhatIf
.EXAMPLE
    ./scripts/Publish-Release.ps1 -Version 0.3.2
.EXAMPLE
    ./scripts/Publish-Release.ps1 -Version 0.4.0 -Prerelease -Sign
.NOTES
    先に CHANGELOG.md の「## 未リリース」と翻訳をコミットします。詳しくは docs/release.md を参照。
#>
[CmdletBinding(SupportsShouldProcess)]
param(
    [Parameter(Mandatory)]
    [ValidatePattern('^(0|[1-9][0-9]{0,4})\.(0|[1-9][0-9]{0,4})\.(0|[1-9][0-9]{0,4})$')]
    [string]$Version,
    [switch]$Prerelease,
    [switch]$Sign
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repository = 'Koichi-Kobayashi/FastExplorer.Rust'
$origin = "https://github.com/$repository.git"
$root = (Resolve-Path -LiteralPath "$PSScriptRoot/..").Path
$target = 'x86_64-pc-windows-msvc'
$releaseFiles = 'Cargo.toml', 'Cargo.lock', 'CHANGELOG.md'

# 外部コマンドは終了コードも確認する。失敗後に次の操作へ進めない。
function Invoke-ReleaseGit {
    $output = & git @args
    if ($LASTEXITCODE -ne 0) { throw "git $($args[0]) に失敗しました。" }
    $output
}

function Assert-ReleaseTree([string]$ExpectedHead) {
    $top = (Invoke-ReleaseGit rev-parse --show-toplevel) -replace '\\','/'
    if ($top -ne ($root -replace '\\','/') -or (Invoke-ReleaseGit branch --show-current) -cne 'main' -or
        (Invoke-ReleaseGit rev-parse HEAD) -cne $ExpectedHead) {
        throw 'リポジトリ、main ブランチ、または検証対象のコミットが変わっています。'
    }
    if (Invoke-ReleaseGit status --porcelain=v1 --untracked-files=all --ignore-submodules=none) {
        throw '未コミットまたは未追跡の変更があります。git status を確認してください。'
    }
    # pushurl や insteadOf で実際の公開先が変わっている場合も拒否する。
    $fetch = @(Invoke-ReleaseGit remote get-url --all origin)
    $push = @(Invoke-ReleaseGit remote get-url --push --all origin)
    if ($fetch.Count -ne 1 -or $push.Count -ne 1 -or
        $fetch[0] -cne $origin -or $push[0] -cne $origin) {
        throw "origin の取得先と Push 先はどちらも $origin のみ指定してください。"
    }
}

function New-ReleaseHeaders {
    # Git の既存ヘルパーから取得。認証情報を引数、ログ、ファイルに書かない。
    $auth = @("url=$origin", '') | git credential fill
    $password = $auth | Where-Object { $_.StartsWith('password=') } | Select-Object -First 1
    if ($LASTEXITCODE -ne 0 -or !$password -or $password.Length -le 9) {
        throw 'Git Credential Manager で GitHub にサインインしてから実行してください。'
    }
    @{
        Authorization = 'Bearer ' + $password.Substring(9)
        Accept = 'application/vnd.github+json'
        'User-Agent' = 'FastExplorer-release'
    }
}

function Invoke-ReleaseApi {
    param([string]$Path = '', [string]$Method = 'Get', [hashtable]$Body, [string]$Asset)
    # API 応答の URL に認証を転送しない。アップロード先もこのリポジトリに固定する。
    $server = if ($Asset) { 'uploads.github.com' } else { 'api.github.com' }
    $request = @{
        Uri = "https://$server/repos/$repository$Path"
        Method = $Method
        Headers = $headers
        MaximumRedirection = 0
        TimeoutSec = 180
        Verbose = $false
        Debug = $false
    }
    if ($Asset) {
        $request.ContentType = 'application/octet-stream'
        $request.InFile = $Asset
    } elseif ($Body) {
        $request.ContentType = 'application/json; charset=utf-8'
        $request.Body = [Text.Encoding]::UTF8.GetBytes(($Body | ConvertTo-Json -Compress))
    }
    try {
        $result = Invoke-RestMethod @request -SkipHttpErrorCheck -StatusCodeVariable status
    } catch {
        throw "GitHub API の $Method $Path に失敗しました。権限、通信、GitHub 側の状態を確認してください。"
    }
    if ($status -lt 200 -or $status -ge 300) {
        throw "GitHub API の $Method $Path が HTTP $status を返しました。"
    }
    $result
}

function Assert-ReleaseAccess {
    $repo = Invoke-ReleaseApi
    if ($repo.full_name -cne $repository -or $repo.archived -or $repo.permissions.push -ne $true) {
        throw "$repository に書き込む権限がありません。"
    }
}

function Test-ReleaseVersionUsed([string]$Name) {
    # 日付だけ変えて同じバージョンを二度公開することも防ぐ。
    $Name -match ('^v?' + [regex]::Escape($Version) + '(?:$|_)')
}

function Assert-ReleaseAvailable([string]$Head) {
    Assert-ReleaseAccess
    $refs = Invoke-ReleaseGit ls-remote --refs origin refs/heads/main 'refs/tags/*'
    $main = $refs | Where-Object { $_.EndsWith("`trefs/heads/main") }
    if (!$main) { throw 'origin/main が見つかりません。' }
    $base = $main.Split("`t")[0]
    git merge-base --is-ancestor $base $Head
    if ($LASTEXITCODE -ne 0) { throw '先に origin/main の変更をローカルに取り込んでください。' }
    $tags = @(Invoke-ReleaseGit tag --list) + @($refs | ForEach-Object { $_ -replace '^.*\trefs/tags/','' })
    foreach ($name in $tags) {
        if (Test-ReleaseVersionUsed $name) { throw "同じバージョンのタグが存在します。$name" }
    }
    # 下書きにはまだ Git タグがない場合がある。
    $page = 1
    do {
        $list = @(Invoke-ReleaseApi "/releases?per_page=100&page=$page" | ForEach-Object { $_ })
        foreach ($release in $list) {
            if (Test-ReleaseVersionUsed $release.tag_name) { throw "公開済みまたは下書きのリリースが存在します。$Version" }
        }
        $page++
    } while ($list.Count -eq 100)
    $base
}

function New-ReleasePlan {
    if (($Version.Split('.') | Where-Object { [int]$_ -gt 65535 })) { throw 'Windows のバージョン番号の上限は各桁 65535 です。' }
    $manifest = [IO.File]::ReadAllText("$root/Cargo.toml")
    $lock = [IO.File]::ReadAllText("$root/Cargo.lock")
    $history = [IO.File]::ReadAllText("$root/CHANGELOG.md")
    $package = [regex]'(?m)^name = "fast-explorer"\r?\nversion = "([0-9]+\.[0-9]+\.[0-9]+)"\r?$'
    $old = $package.Match($manifest).Groups[1].Value
    if ($package.Matches($manifest).Count -ne 1 -or $package.Matches($lock).Count -ne 1 -or
        $package.Match($lock).Groups[1].Value -cne $old -or [version]$Version -le [version]$old) {
        throw 'Cargo.toml と Cargo.lock のバージョンを確認し、現在より新しい番号を指定してください。'
    }
    $sections = [regex]::Matches($history, '(?m)^## ([^\r\n]+)')
    if ($sections.Count -lt 2 -or !$sections[1].Groups[1].Value.StartsWith("$old — ")) {
        throw "CHANGELOG.md の $old の上に次の更新履歴を追加してください。"
    }
    $date = Get-Date -Format 'yyyy-MM-dd'
    $heading = $sections[0].Groups[1].Value
    if ($heading -cne '未リリース' -and $heading -cne "$Version — $date") {
        throw "最新の見出しは「## 未リリース」または「## $Version — $date」にしてください。"
    }
    $offset = $sections[0].Index + $sections[0].Length
    $notes = $history.Substring($offset, $sections[1].Index - $offset).Trim()
    if ($notes -notmatch '(?m)^- \S') { throw '更新履歴には「- 」で始まる変更点が必要です。' }
    $replace = { param($m) $m.Value.Replace($old, $Version) }
    @{
        Tag = "v$($Version)_($date)"
        Notes = $notes
        Files = @{
            'Cargo.toml' = $package.Replace($manifest, $replace)
            'Cargo.lock' = $package.Replace($lock, $replace)
            'CHANGELOG.md' = $history.Substring(0, $sections[0].Index) + "## $Version — $date" + $history.Substring($offset)
        }
    }
}

function Invoke-ReleaseCargo {
    & cargo @args | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "cargo $($args[0]) に失敗しました。" }
}

function Build-ReleaseBinary($Plan, [string]$Head) {
    # テストと確認が済むまでは、元の作業ツリーにバージョン変更を書き込まない。
    $work = Join-Path $root ('target/release-check/' + [guid]::NewGuid().ToString('N'))
    $source = "$work/source"
    $null = [IO.Directory]::CreateDirectory($work)
    Invoke-ReleaseGit archive --format=zip --output="$work/source.zip" $Head
    [IO.Compression.ZipFile]::ExtractToDirectory("$work/source.zip", $source)
    # Cargo の出力先を分けても、試験が一時データを置く作業先直下の target は必要。
    $null = [IO.Directory]::CreateDirectory("$source/target")
    foreach ($name in $releaseFiles) {
        [IO.File]::WriteAllText("$source/$name", $Plan.Files[$name])
    }

    $env:FAST_EXPLORER_SETTINGS_DIR = [IO.Directory]::CreateDirectory("$work/settings").FullName
    $env:FAST_EXPLORER_ERROR_LOG = "$work/error.log"
    $env:TEMP = [IO.Directory]::CreateDirectory("$work/tmp").FullName
    $env:TMP = $env:TEMP
    $env:CARGO_TARGET_DIR = "$root/target/release-check/cache"
    Push-Location -LiteralPath $source
    try {
        Invoke-ReleaseCargo fmt --check
        Invoke-ReleaseCargo clippy --locked --all-targets '--' -D warnings
        Invoke-ReleaseCargo test --locked '--' --test-threads=3
        # Rust のエラー位置やリンカーの PDB 参照にビルド PC の絶対パスを残さない。
        $flags = @('-C', 'link-arg=/PDBALTPATH:%_PDB%')
        foreach ($prefix in @($env:USERPROFILE, $root)) {
            $flags += "--remap-path-prefix=$prefix=/build"
            $flags += "--remap-path-prefix=$($prefix.Replace('\','/'))=/build"
        }
        $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
        Invoke-ReleaseCargo build --release --locked --bin FastExplorer --target $target --target-dir "$root/target/publish"
        foreach ($name in $releaseFiles) {
            if ([IO.File]::ReadAllText("$source/$name") -cne $Plan.Files[$name]) { throw "ビルド中に $name が変わりました。" }
        }
        # キャッシュ内の EXE が次のビルドで置き換わっても、配布対象は変えない。
        $exe = "$work/FastExplorer.exe"
        [IO.File]::Copy("$root/target/publish/$target/release/FastExplorer.exe", $exe)
        $exe
    } finally {
        Pop-Location
    }
}

function Get-ReleaseDigest([string]$Exe) {
    $info = (Get-Item -LiteralPath $Exe).VersionInfo
    $bytes = [IO.File]::ReadAllBytes($Exe)
    $machine = [BitConverter]::ToUInt16($bytes, [BitConverter]::ToInt32($bytes, 60) + 4)
    if ($info.FileVersion -cne $Version -or $info.ProductVersion -cne $Version -or
        $info.OriginalFilename -cne 'FastExplorer.exe' -or $machine -ne 0x8664) {
        throw '配布ファイルのバージョン、名前、またはアーキテクチャが一致しません。'
    }
    $raw = [Text.Encoding]::Latin1.GetString($bytes)
    foreach ($prefix in @($env:USERPROFILE, 'C:\Users\', $root)) {
        foreach ($path in @($prefix, $prefix.Replace('\','/'))) {
            foreach ($encoding in @([Text.Encoding]::UTF8, [Text.Encoding]::Unicode)) {
                $pattern = [Text.Encoding]::Latin1.GetString($encoding.GetBytes($path))
                if ($raw.Contains($pattern, [StringComparison]::OrdinalIgnoreCase)) {
                    throw '配布ファイルにローカルパスが含まれています。'
                }
            }
        }
    }
    [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
}

function Send-ReleaseCommit($Plan, [string]$Head, [switch]$Sign = $script:Sign) {
    foreach ($name in $releaseFiles) {
        [IO.File]::WriteAllText("$root/$name", $Plan.Files[$name])
    }
    # 別の作業でステージされたファイルは含めない。
    Invoke-ReleaseGit diff --check '--' @releaseFiles
    $signCommit = @()
    if ($Sign) { $signCommit = @('-S') }
    Invoke-ReleaseGit commit @signCommit --only -m "v$Version に更新し、アプリと設定画面の更新履歴に反映" '--' @releaseFiles | Out-Host
    $commit = Invoke-ReleaseGit rev-parse HEAD
    Assert-ReleaseTree $commit
    if ((Invoke-ReleaseGit rev-parse 'HEAD^') -cne $Head) { throw 'コミットの親が変わりました。' }
    $changed = Invoke-ReleaseGit diff --name-only $Head $commit
    if ($changed | Where-Object { $_ -notin $releaseFiles }) { throw '対象外のファイルが含まれています。' }
    foreach ($name in $releaseFiles) {
        if ([IO.File]::ReadAllText("$root/$name") -cne $Plan.Files[$name]) { throw "検証後に $name が変わりました。" }
    }
    $tag = $Plan.Tag
    if ($Sign) {
        Invoke-ReleaseGit verify-commit $commit | Out-Host
        Invoke-ReleaseGit tag -s $tag -m "Fast Explorer $tag" $commit
        Invoke-ReleaseGit verify-tag $tag | Out-Host
    } else {
        Invoke-ReleaseGit tag -a $tag -m "Fast Explorer $tag" $commit
    }
    if ((Invoke-ReleaseGit rev-parse "refs/tags/$tag^{}") -cne $commit) {
        throw 'タグが検証したコミットを指していません。'
    }
    # タグだけ、または main だけが更新されることを防ぐ。強制 Push はしない。
    Invoke-ReleaseGit push --atomic --no-follow-tags origin "$($commit):refs/heads/main" "refs/tags/$($tag):refs/tags/$tag" | Out-Host
    $commit
}

function Assert-ReleaseRefs([string]$Tag, [string]$Commit) {
    $refs = @(Invoke-ReleaseGit ls-remote origin refs/heads/main "refs/tags/$Tag" "refs/tags/$Tag^{}")
    if ("$Commit`trefs/heads/main" -cnotin $refs -or "$Commit`trefs/tags/$Tag^{}" -cnotin $refs) {
        throw 'リモートの main と注釈付きタグが検証したコミットを指していません。'
    }
}

function Assert-ReleaseAsset($Asset, [string]$Digest, [long]$Size) {
    if ($Asset.name -cne 'FastExplorer.exe' -or $Asset.state -ne 'uploaded' -or
        $Asset.size -ne $Size -or $Asset.digest -cne "sha256:$Digest") {
        throw 'GitHub 上の EXE の名前、サイズ、または SHA256 が一致しません。'
    }
}

function Publish-ReleaseDraft($Plan, [string]$Commit, [string]$Exe, [string]$Digest) {
    $tag = $Plan.Tag
    $size = (Get-Item -LiteralPath $Exe).Length
    $title = "FastExplorer.Rust $Version"
    $preview = [bool]$Prerelease
    if ($preview) { $title += '（プレリリース）' }
    $notes = @"
Windows 11 x64 向けです。下の Assets から **FastExplorer.exe** をダウンロードしてください。

$($Plan.Notes)

**FastExplorer.exe SHA-256** ``$Digest``
"@
    $request = @{
        tag_name = $tag
        target_commitish = $Commit
        name = $title
        body = $notes
        draft = $true
        prerelease = $preview
    }
    if ($preview) { $request.make_latest = 'false' }
    $draft = Invoke-ReleaseApi '/releases' Post $request
    $id = [long]$draft.id
    if ($id -le 0 -or !$draft.draft -or $draft.tag_name -cne $tag -or $draft.prerelease -ne $preview) {
        throw '下書きの作成を確認できません。'
    }
    Write-Host "下書き ID $id を作成しました。https://github.com/$repository/releases"
    $asset = Invoke-ReleaseApi "/releases/$id/assets?name=FastExplorer.exe" Post -Asset $Exe
    Assert-ReleaseAsset $asset $Digest $size

    Write-Host "$repository  $tag  $Commit"
    Write-Host $notes
    $mode = if ($preview) { 'プレリリース' } else { '正式な最新版' }
    $answer = if ($preview) { 'プレリリース公開' } else { '公開' }
    if ((Read-Host "$mode として公開する場合は「$answer」と入力") -cne $answer) {
        Write-Host '公開を中止しました。Push 済みの main、タグ、下書きは残ります。'
        return
    }
    # 確認中に GitHub 上で本文や添付ファイルが変更されていないか再検査する。
    Assert-ReleaseTree $Commit
    Assert-ReleaseRefs $tag $Commit
    Assert-ReleaseAccess
    $check = Invoke-ReleaseApi "/releases/$id"
    if (!$check.draft -or $check.prerelease -ne $preview -or $check.tag_name -cne $tag -or $check.name -cne $title -or
        $check.body.Replace("`r",'') -cne $notes.Replace("`r",'') -or $check.assets.Count -ne 1) {
        throw '下書きが変更されています。公開を停止しました。'
    }
    Assert-ReleaseAsset $check.assets[0] $Digest $size
    $latest = if ($preview) { 'false' } else { 'true' }
    $published = Invoke-ReleaseApi "/releases/$id" Patch @{ draft = $false; prerelease = $preview; make_latest = $latest }
    if ($published.draft -or $published.prerelease -ne $preview -or $published.tag_name -cne $tag) {
        throw '公開結果を確認できません。GitHub Releases を確認してください。'
    }
    Write-Host "公開済み $($published.html_url)"
    Confirm-ReleaseDownload $tag $Digest $size
}

function Confirm-ReleaseDownload([string]$Tag, [string]$Digest, [long]$Size) {
    # 公開後は認証なしで実際のダウンロードを確認する。EXE を実行しない。
    $escaped = [uri]::EscapeDataString($Tag)
    # プレリリースは正式版専用の latest には含まれない。
    $path = if ($Prerelease) { "tags/$escaped" } else { 'latest' }
    $release = Invoke-RestMethod "https://api.github.com/repos/$repository/releases/$path" -TimeoutSec 30
    if ($release.tag_name -cne $Tag -or $release.draft -or $release.prerelease -ne [bool]$Prerelease -or $release.assets.Count -ne 1) {
        throw '公開種別または添付ファイルを確認できません。再公開せず GitHub Releases を確認してください。'
    }
    Assert-ReleaseAsset $release.assets[0] $Digest $Size
    $url = "https://github.com/$repository/releases/download/$escaped/FastExplorer.exe"
    if ((Get-ReleaseDownloadDigest $url) -cne $Digest) { throw '公開済み EXE の SHA256 が一致しません。配布状態を確認してください。' }
    Write-Host "公開ファイルの SHA256 を確認しました。$url"
}

function Get-ReleaseDownloadDigest([string]$Url) {
    $client = [Net.Http.HttpClient]::new()
    try {
        $stream = $client.GetStreamAsync($url).GetAwaiter().GetResult()
        try {
            [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream)).ToLowerInvariant()
        } finally { $stream.Dispose() }
    } finally { $client.Dispose() }
}

function Start-Release {
    [CmdletBinding(SupportsShouldProcess)]
    param()
    $head = Invoke-ReleaseGit rev-parse HEAD
    Assert-ReleaseTree $head
    $plan = New-ReleasePlan
    $headers = New-ReleaseHeaders
    $base = Assert-ReleaseAvailable $head
    $headers.Clear()
    Write-Host "公開先 $repository  main  $($plan.Tag)"
    Write-Host "プレリリース $([bool]$Prerelease)  コミットとタグの署名を要求 $([bool]$Sign)"
    Invoke-ReleaseGit log --oneline "$base..$head" | Out-Host
    Write-Host $plan.Notes
    if (!$PSCmdlet.ShouldProcess("$repository $($plan.Tag)", '品質検査とビルドの後、確認を経て Push・公開')) { return }

    $exe = Build-ReleaseBinary $plan $head
    $digest = Get-ReleaseDigest $exe
    Write-Host "検証済み $exe"
    Write-Host "SHA256 $digest"
    Write-Host "Push 先 $origin  main  $($plan.Tag)"
    if ((Read-Host 'コミット、タグ作成、Push、下書き作成に進む場合は上記のタグ名を入力') -cne $plan.Tag) {
        Write-Host '中止しました。元の作業ツリーと GitHub は変更していません。'
        return
    }
    Assert-ReleaseTree $head
    $headers = New-ReleaseHeaders
    if ((Assert-ReleaseAvailable $head) -cne $base -or (Get-ReleaseDigest $exe) -cne $digest) {
        throw '確認中にリモートまたは EXE が変わりました。'
    }
    Assert-ReleaseTree $head
    $commit = Send-ReleaseCommit $plan $head -Sign:$Sign
    Assert-ReleaseRefs $plan.Tag $commit
    Publish-ReleaseDraft $plan $commit $exe $digest
}

# テストでは関数だけを読み込み、外部への書き込みを模擬する。
if ($MyInvocation.InvocationName -eq '.') { return }
$previous = @{}
foreach ($key in 'GIT_TERMINAL_PROMPT','GCM_INTERACTIVE','FAST_EXPLORER_SETTINGS_DIR','FAST_EXPLORER_ERROR_LOG',
                  'TEMP','TMP','CARGO_TARGET_DIR','CARGO_ENCODED_RUSTFLAGS') {
    $previous[$key] = [Environment]::GetEnvironmentVariable($key)
}
Push-Location -LiteralPath $root
try {
    $env:GIT_TERMINAL_PROMPT = '0'
    $env:GCM_INTERACTIVE = 'never'
    Start-Release
} finally {
    Pop-Location
    foreach ($key in $previous.Keys) { [Environment]::SetEnvironmentVariable($key, $previous[$key]) }
}
