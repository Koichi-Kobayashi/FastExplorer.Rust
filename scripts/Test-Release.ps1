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
$state = @{
    Push = $true; Releases = @(); Builds = 0; Writes = 0; Public = 0; Verified = 0; Answer = ''
    Preview = $false; WrongType = ''; SignatureSteps = @(); RejectSignature = ''
}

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
        if (!$Body.draft -or $Body.prerelease -isnot [bool] -or $Body.prerelease -ne $state.Preview -or
            ($state.Preview -and $Body.make_latest -cne 'false')) { throw '下書きの公開種別が不正です' }
        $state.Draft = $Body.Clone()
        $state.Draft.id = 123
        if ($state.WrongType -eq 'Post') { $state.Draft.prerelease = !$state.Preview }
        return $state.Draft
    }
    if ($Path -eq '/releases/123/assets?name=FastExplorer.exe' -and $Method -eq 'Post') {
        $data = @{ name='FastExplorer.exe'; state='uploaded'; size=(Get-Item $Asset).Length; digest="sha256:$(Get-ReleaseDigest $Asset)" }
        $state.Draft.assets = @($data)
        return $data
    }
    if ($Path -eq '/releases/123' -and $Method -eq 'Get') {
        if ($state.WrongType -eq 'Get') { $state.Draft.prerelease = !$state.Preview }
        return $state.Draft
    }
    if ($Path -eq '/releases/123' -and $Method -eq 'Patch') {
        $expected = if ($state.Preview) { 'false' } else { 'true' }
        if ($Body.draft -or $Body.prerelease -isnot [bool] -or $Body.prerelease -ne $state.Preview -or
            $Body.make_latest -isnot [string] -or $Body.make_latest -cne $expected) { throw '公開指定が不正です' }
        $state.Public++
        $state.Draft.draft = $false
        $state.Draft.html_url = 'test'
        if ($state.WrongType -eq 'Patch') { $state.Draft.prerelease = !$state.Preview }
        return $state.Draft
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
function Invoke-RestMethod([string]$Uri, [int]$TimeoutSec) {
    $path = if ($state.Preview) { 'tags/' + [uri]::EscapeDataString($state.Draft.tag_name) } else { 'latest' }
    if ($Uri -cne "https://api.github.com/repos/$repository/releases/$path") { throw '公開の確認先が不正です' }
    if ($state.WrongType -eq 'Public') { $state.Draft.prerelease = !$state.Preview }
    $state.Draft
}
function Get-ReleaseDownloadDigest([string]$Url) {
    $tagName = [uri]::EscapeDataString($state.Draft.tag_name)
    if ($Url -cne "https://github.com/$repository/releases/download/$tagName/FastExplorer.exe") { throw '配布先が不正です' }
    $state.Verified++
    Get-ReleaseDigest "$work/FastExplorer.exe"
}

# テストでは署名鍵を使わず、署名指定と検証の順序だけを記録する。
$localGit = ${function:Invoke-ReleaseGit}
function Invoke-ReleaseGit {
    if ($args[0] -ceq 'commit' -and $args -ccontains '-S') {
        $state.SignatureSteps += 'commit'
        $args = @($args | Where-Object { $_ -cne '-S' })
    } elseif ($args[0] -ceq 'tag' -and $args[1] -ceq '-s') {
        $state.SignatureSteps += 'tag'
        $args[1] = '-a'
    } elseif ($args[0] -in 'verify-commit','verify-tag') {
        $state.SignatureSteps += $args[0]
        if ($state.RejectSignature -eq $args[0]) { throw '署名検証失敗' }
        return
    } elseif ($args[0] -ceq 'push' -and $args -contains '--atomic') {
        $state.SignatureSteps += 'push'
    }
    & $localGit @args
}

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
    Assert-Test (($state.SignatureSteps -join ',') -ceq 'push') '既定では署名を強制しない'

    $Prerelease = $true
    $state.Preview = $true
    Publish-ReleaseDraft $plan $commit $exe (Get-ReleaseDigest $exe)
    Assert-Test ($state.Public -eq 1 -and $state.Verified -eq 1) '正式版の確認語でプレリリースを公開しない'
    $state.Answer = 'プレリリース公開'
    Publish-ReleaseDraft $plan $commit $exe (Get-ReleaseDigest $exe)
    Assert-Test ($state.Public -eq 2 -and $state.Verified -eq 2) 'プレリリースは最新版にせずタグ別に照合'
    $state.WrongType = 'Post'
    Assert-Blocked { Publish-ReleaseDraft $plan $commit $exe (Get-ReleaseDigest $exe) } '下書きの作成'
    $state.WrongType = 'Get'
    Assert-Blocked { Publish-ReleaseDraft $plan $commit $exe (Get-ReleaseDigest $exe) } '下書きが変更'
    $state.WrongType = 'Patch'
    Assert-Blocked { Publish-ReleaseDraft $plan $commit $exe (Get-ReleaseDigest $exe) } '公開結果'
    $state.WrongType = 'Public'
    Assert-Blocked { Publish-ReleaseDraft $plan $commit $exe (Get-ReleaseDigest $exe) } '公開種別または添付'
    $state.WrongType = ''
    Assert-Test ($state.Verified -eq 2) '公開種別が違う場合はダウンロードしない'

    foreach ($failure in 'verify-commit','verify-tag','') {
        $Version = "1.2.$(([version]$Version).Build + 1)"
        $history = [IO.File]::ReadAllText("$root/CHANGELOG.md")
        [IO.File]::WriteAllText("$root/CHANGELOG.md", "## 未リリース`n`n- テスト`n`n$history")
        Invoke-ReleaseGit commit -qm notes -- CHANGELOG.md
        $head = Invoke-ReleaseGit rev-parse HEAD
        $plan = New-ReleasePlan
        $state.SignatureSteps = @()
        $state.RejectSignature = $failure
        if ($failure) {
            Assert-Blocked { Send-ReleaseCommit $plan $head -Sign } '署名検証失敗'
            Assert-Test ('push' -notin $state.SignatureSteps) "$failure 失敗時に Push しない"
        } else {
            $Sign = $true
            $state.Answer = $plan.Tag
            Start-Release
            Assert-Test (($state.SignatureSteps -join ',') -ceq 'commit,verify-commit,tag,verify-tag,push') '署名と検証を経て一括 Push'
        }
    }
} finally {
    Pop-Location
    $env:GIT_ALLOW_PROTOCOL = $prior
}
