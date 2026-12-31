#requires -Version 7.0
# 純粋な応答時間ではない。専用データの準備と検証、テストプロセス起動・終了も含む。
param([ValidateRange(3,30)][int]$Repeats=5)
$ErrorActionPreference='Stop'
$repo = (Resolve-Path -LiteralPath "$PSScriptRoot/../../..").Path
Push-Location -LiteralPath $repo
try {
    $build = cargo test --release --locked --no-run --bin FastExplorer --message-format=json
    if ($LASTEXITCODE) { throw 'Releaseのテストビルドに失敗' }
    $exe = @($build | ForEach-Object { ConvertFrom-Json -InputObject $_ -AsHashtable } |
        Where-Object { $_.target.name -eq 'FastExplorer' -and $_.profile.test -and $_.executable } |
        Select-Object -ExpandProperty executable)
    if ($exe.Count -ne 1) { throw 'テスト用exeを特定できません' }
    $cases = @(
        'app::commands::path_tests::direct_path_completion_preserves_one_folder_and_navigates_without_a_command'
        'app::tests::folder_filter_stays_out_of_new_tabs_and_virtual_views'
        'desktop::tests::first_split_opens_the_active_folder_only_once'
        'desktop::tests::split::hidden_right_pane_survives_shared_session_and_loads_only_when_split_again'
        'app::refresh_tests::filter_entered_during_load_and_rename_out_of_results_keep_last_query'
    )
    foreach ($case in $cases) {
        $times = for ($i=0; $i -le $Repeats; ++$i) {
            $profile=New-Item -ItemType Directory -Path (Join-Path $repo ('target/workflow-'+[guid]::NewGuid().ToString('N')))
            try {
                $info=[Diagnostics.ProcessStartInfo]::new($exe[0])
                $info.UseShellExecute=$false
                $info.RedirectStandardOutput=$true
                foreach ($arg in '--exact',$case) { $info.ArgumentList.Add($arg) }
                foreach ($k in 'FAST_EXPLORER_SETTINGS_DIR','TMP','TEMP') { $info.Environment[$k]=$profile.FullName }
                $timer=[Diagnostics.Stopwatch]::StartNew()
                $proc=[Diagnostics.Process]::Start($info)
                try {
                    $output=$proc.StandardOutput.ReadToEnd()
                    $proc.WaitForExit()
                    $timer.Stop()
                    if ($proc.ExitCode -or $output -notmatch 'test result: ok\. 1 passed;') { throw $case }
                    if ($i) { $timer.Elapsed.TotalMilliseconds }
                } finally { $proc.Dispose() }
            } finally {
                $profile.Refresh()
                if ($profile.Name -notmatch '^workflow-[0-9a-f]{32}$' -or
                    $profile.Parent.FullName -ne (Join-Path $repo 'target') -or
                    ($profile.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
                    (Get-ChildItem -LiteralPath $profile.FullName -Force -Recurse -Attributes ReparsePoint)) {
                    throw '試験先の状態を確認してください'
                }
                Remove-Item -LiteralPath $profile.FullName -Force -Recurse
            }
        }
        $v = @($times | Sort-Object)
        $mid=[Math]::Floor($Repeats/2)
        [pscustomobject]@{ Test=$case; N=$Repeats
            MedianMs=[Math]::Round(($v[$mid]+$v[$Repeats-1-$mid])/2,2)
            P95Ms=[Math]::Round($v[[Math]::Ceiling(0.95*$Repeats)-1],2)
            MaxMs=[Math]::Round($v[-1],2) }
    }
} finally { Pop-Location }
