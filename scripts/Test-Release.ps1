#requires -Version 7.2
# Git はローカルの使い捨てリポジトリだけを使用。GitHub、認証、ビルド、入力は模擬する。
$ErrorActionPreference = 'Stop'
if ($env:GIT_DIR -or $env:GIT_WORK_TREE -or $env:GIT_INDEX_FILE) {
    throw 'テスト用リポジトリを分離できません。Git の作業先を指定していないシェルで実行してください。'
}
. "$PSScriptRoot/Publish-Release.ps1" -Version 1.2.4
Write-Host '模擬テストを開始します。GitHub への接続や公開は行いません。'
$work = Join-Path $root ('target/release-tests/' + [guid]::NewGuid().ToString('N'))
$root = Join-Path $work 'test'
$origin = (Join-Path $work 'remote.git').Replace('\','/')
$state = @{ Push = $true; Releases = @(); Builds = 0; Writes = 0; Public = 0; Verified = 0; Answer = '' }

function Assert-Test([bool]$Ok, [string]$Name) {
    if (!$Ok) { throw "FAIL $Name" }
    Write-Host "PASS $Name"
}

function Assert-Blocked([scriptblock]$Action, [string]$Reason) {
    try { & $Action } catch {
        if (!$_.Exception.Message.Contains($Reason)) { throw }
        Write-Host "PASS 拒否 $Reason"
        return
    }
    throw "停止しませんでした。$Reason"
}

function New-ReleaseHeaders { @{} }
function Invoke-ReleaseApi {
    param([string]$Path = '', [string]$Method = 'Get', [hashtable]$Body, [string]$Asset)
    if ($Method -ne 'Get') { $state.Writes++ }
    if (!$Path) { return @{ full_name=$repository; archived=$false; permissions=@{ push=$state.Push } } }
    if ($Path -like '/releases?per_page=*') { return ,$state.Releases }
    if ($Path -eq '/releases' -and $Method -eq 'Post') {
        $state.Draft = $Body.Clone()
        $state.Draft.id = 123
        return $state.Draft
    }
    if ($Path -eq '/releases/123/assets?name=FastExplorer.exe' -and $Method -eq 'Post') {
        $data = @{ name='FastExplorer.exe'; state='uploaded'; size=(Get-Item $Asset).Length; digest="sha256:$(Get-ReleaseDigest $Asset)" }
        $state.Draft.assets = @($data)
        return $data
    }
    if ($Path -eq '/releases/123' -and $Method -eq 'Get') { return $state.Draft }
    if ($Path -eq '/releases/123' -and $Method -eq 'Patch') {
        if ($Body.draft -or $Body.prerelease -or $Body.make_latest -ne 'true') { throw '公開指定が不正です' }
        $state.Public++
        return @{ draft=$false; prerelease=$false; tag_name=$state.Draft.tag_name; html_url='test' }
    }
    throw "想定外の API 呼び出し $Method $Path"
}
function Build-ReleaseBinary {
    $state.Builds++
    [IO.File]::WriteAllText("$work/FastExplorer.exe", 'test only')
    "$work/FastExplorer.exe"
}
function Get-ReleaseDigest([string]$Exe) { (Get-FileHash $Exe).Hash.ToLowerInvariant() }
function Read-Host([string]$Prompt) {
    if ($Prompt.Contains('タグ名')) { return $state.Answer }
    if ($state.Answer -eq '変更') { $state.Draft.body += 'changed'; return '公開' }
    $state.Answer
}
function Confirm-ReleaseDownload { $state.Verified++ }

# Git のユーザー設定に URL 置換等があっても、テストからネットワークへ Push させない。
$prior = $env:GIT_ALLOW_PROTOCOL
$env:GIT_ALLOW_PROTOCOL = 'file'
$null = [IO.Directory]::CreateDirectory($root)
Push-Location $root
try {
    Invoke-ReleaseGit init --quiet --bare --initial-branch=main $origin
    Invoke-ReleaseGit init --quiet --initial-branch=main
    Invoke-ReleaseGit config user.name ReleaseTest
    Invoke-ReleaseGit config user.email release@example.invalid
    Invoke-ReleaseGit config commit.gpgsign false
    Invoke-ReleaseGit config tag.gpgsign false
    Invoke-ReleaseGit remote add origin $origin
    $package = 'name = "fast-explorer"' + "`n" + 'version = "1.2.3"' + "`n"
    [IO.File]::WriteAllText("$root/Cargo.toml", "[package]`n$package")
    [IO.File]::WriteAllText("$root/Cargo.lock", "[[package]]`n$package`n[[package]]`nname = `"other`"`nversion = `"1.2.3`"`n")
    [IO.File]::WriteAllText("$root/CHANGELOG.md", "# 履歴`n`n## 未リリース`n`n- 一覧の表示を修正。`n`n## 1.2.3 — 2026-01-01`n`n- 前回の変更。")
    Invoke-ReleaseGit add '--' @releaseFiles
    Invoke-ReleaseGit commit -qm initial
    Invoke-ReleaseGit push -q origin main
    $head = Invoke-ReleaseGit rev-parse HEAD
    $plan = New-ReleasePlan
    Assert-Test ($plan.Notes -ceq '- 一覧の表示を修正。' -and $plan.Files['Cargo.lock'].Contains('version = "1.2.3"')) '履歴の抽出と依存バージョンの保持'
    Assert-Blocked { $Version='1.2.3'; New-ReleasePlan } '新しい番号'
    Assert-Blocked { $Version='65536.0.0'; New-ReleasePlan } '65535'
    Assert-Blocked { Assert-ReleaseTree 'old' } '検証対象'
    Invoke-ReleaseGit remote set-url --push origin "$origin-other"
    Assert-Blocked { Start-Release } 'Push 先'
    Invoke-ReleaseGit remote set-url --push origin $origin
    [IO.File]::WriteAllText("$root/change.txt", 'untracked')
    Assert-Blocked { Start-Release } '未コミット'
    Invoke-ReleaseGit add change.txt
    Assert-Blocked { Start-Release } '未コミット'
    Invoke-ReleaseGit commit -qm 'local change'
    $head = Invoke-ReleaseGit rev-parse HEAD
    $state.Push = $false
    Assert-Blocked { Start-Release } '書き込む権限'
    $state.Push = $true
    $state.Releases = @(@{tag_name='v1.2.4_(2026-01-01)'})
    Assert-Blocked { Start-Release } '下書き'
    $state.Releases = @()
    Start-Release -WhatIf
    Assert-Test ($state.Builds -eq 0 -and $state.Writes -eq 0) '事前検査だけで停止'
    Start-Release
    Assert-ReleaseTree $head
    Assert-Test ($state.Builds -eq 1 -and $state.Writes -eq 0) 'タグ名不一致で中止'
    $state.Answer = $plan.Tag
    Start-Release
    $commit = Invoke-ReleaseGit rev-parse HEAD
    Assert-ReleaseRefs $plan.Tag $commit
    Assert-Test ($state.Writes -eq 2 -and $state.Public -eq 0 -and $commit -ne $head) 'ローカルの main と注釈付きタグを更新し、公開前に停止'
    Assert-Blocked { Assert-ReleaseAvailable $commit } '同じバージョン'
    Assert-Blocked { Assert-ReleaseAsset $state.Draft.assets[0] 'wrong' 9 } 'SHA256'
    $exe = "$work/FastExplorer.exe"
    $state.Answer = '変更'
    Assert-Blocked { Publish-ReleaseDraft $plan $commit $exe (Get-ReleaseDigest $exe) } '下書きが変更'
    $state.Answer = '公開'
    Publish-ReleaseDraft $plan $commit $exe (Get-ReleaseDigest $exe)
    Assert-Test ($state.Public -eq 1 -and $state.Verified -eq 1) '確認後だけ正式公開と照合を実行'
} finally {
    Pop-Location
    $env:GIT_ALLOW_PROTOCOL = $prior
}
