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
    # 通常の継承だけを持つ結合元の下に、個別権限の親を1つだけ置く。
    $source = New-Item -ItemType Directory -Path $path
    $dir = $null
    try {
        $source.Refresh()
        if ($source.Parent.FullName -ne $root.FullName -or ($source.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw '検証フォルダーを確認できません。'
        }
        $special = Join-Path $path 'protected'
        $dir = New-Item -ItemType Directory -Path $special
        $dir.Refresh()
        if ($dir.FullName -ne $special -or ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw '検証用の子フォルダーを確認できません。'
        }
        $sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
        $security = [Security.AccessControl.DirectorySecurity]::new()
        # 現在の利用者だけに許可し、子ファイルと子フォルダーへ継承。所有者と監査設定には触れない。
        $security.SetSecurityDescriptorSddlForm("D:PAI(A;OICI;FA;;;$sid)", [Security.AccessControl.AccessControlSections]::Access)
        [IO.FileSystemAclExtensions]::SetAccessControl($dir, $security)
        $env:FAST_EXPLORER_TEST_INHERITANCE = $special
        cargo test --locked --bin FastExplorer -j 3 -- --ignored --exact `
            journal::merged::tests::merged_parent_checks_two_real_inheritance_sources `
            journal::merged::tests::moved_inherited_acl_survives_merge_and_undo `
            transfer::merge::guard_tests::delegated_merge_keeps_protected_descendants_before_and_after_review `
            transfer::merge::guard_tests::first_delegated_move_rechecks_changed_child_permissions `
            --nocapture --test-threads=1
        if ($LASTEXITCODE) { throw '異なる継承元での復元テストが失敗しました。' }
    } finally {
        $source.Refresh()
        if ($source.Exists -and $source.FullName -eq $path -and -not ($source.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            # 自分で作った空のディレクトリだけを子から順に片付ける。
            if ($null -ne $dir) {
                $dir.Refresh()
                if ($dir.Exists -and $dir.FullName -eq $special -and -not ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                    $dir.Delete($false)
                }
            }
            $source.Delete($false)
        }
    }
} finally {
    $env:FAST_EXPLORER_TEST_INHERITANCE = $previous
    Pop-Location
}
