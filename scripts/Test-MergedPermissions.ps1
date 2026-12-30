#requires -Version 7.0
# 元のアクセス許可を変えずに、フォルダー結合の取り消しを2種類の継承元で検証する。
$ErrorActionPreference = 'Stop'
$previous = $env:FAST_EXPLORER_TEST_INHERITANCE
Push-Location (Join-Path $PSScriptRoot '..')
try {
    if (-not (Test-Path -LiteralPath 'target')) {
        New-Item -ItemType Directory -Path 'target' | Out-Null
    }
    $root = Get-Item -LiteralPath 'target'
    if (-not $root.PSIsContainer -or ($root.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw '通常のtargetフォルダーが必要です。'
    }
    $name = 'fe-acl-' + [guid]::NewGuid().ToString('N')
    $path = Join-Path $root.FullName $name
    # 既存ディレクトリの再利用を防ぐ。権限を設定するのは今作った空の検証用親だけ。
    $dir = New-Item -ItemType Directory -Path $path
    try {
        $dir.Refresh()
        if ($dir.Parent.FullName -ne $root.FullName -or ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw '検証フォルダーを確認できません。'
        }
        $sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
        $security = [Security.AccessControl.DirectorySecurity]::new()
        # 現在の利用者だけに許可し、子ファイルと子フォルダーへ継承。所有者と監査設定には触れない。
        $security.SetSecurityDescriptorSddlForm("D:PAI(A;OICI;FA;;;$sid)", [Security.AccessControl.AccessControlSections]::Access)
        [IO.FileSystemAclExtensions]::SetAccessControl($dir, $security)
        $env:FAST_EXPLORER_TEST_INHERITANCE = $path
        cargo test --locked --bin FastExplorer -j 3 -- --ignored --exact journal::merged::tests::merged_parent_checks_two_real_inheritance_sources --nocapture --test-threads=1
        if ($LASTEXITCODE) { throw '異なる継承元での復元テストが失敗しました。' }
    } finally {
        $dir.Refresh()
        if ($dir.Exists -and $dir.FullName -eq $path -and -not ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            # 空でない場合は削除しない。
            $dir.Delete($false)
        }
    }
} finally {
    $env:FAST_EXPLORER_TEST_INHERITANCE = $previous
    Pop-Location
}
