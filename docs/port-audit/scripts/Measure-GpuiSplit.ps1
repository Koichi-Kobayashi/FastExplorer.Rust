#requires -Version 7.0
# 実行例は gpui-final.md 参照。実ユーザーの設定を読み込まず、各版で初回取込・終了後に同じ設定から再起動する。
param(
    [Parameter(Mandatory)][string]$EguiExe,
    [Parameter(Mandatory)][string]$GpuiExe,
    [Parameter(Mandatory)][string]$Folder,
    [ValidateRange(1,20)][int]$Repeats=5
)
$ErrorActionPreference='Stop'
$apps=@{ egui=(Resolve-Path -LiteralPath $EguiExe).Path; GPUI=(Resolve-Path -LiteralPath $GpuiExe).Path }
$active=(Resolve-Path -LiteralPath $Folder).Path
if ([IO.Directory]::GetFiles($active).Length -ne 1000) { throw '空のテストファイル 1,000 件を用意してください。' }
$root=(New-Item -ItemType Directory -Path (Join-Path $PSScriptRoot "../../../measurements/split-$([guid]::NewGuid().ToString('N'))")).FullName
Write-Host "測定ログ $root"
$initial=@{Width=1100;Height=650;IsSplitPaneEnabled=$true;TabDisplayMode=1;Theme='Light';LanguageCode='ja-JP';IsNavigationPaneOpen=$false}
foreach ($side in 'Left','Right') {
    $initial["${side}PaneTabPaths"]=@($active)+@(1..9 | ForEach-Object { (New-Item -ItemType Directory -Path "$root/$side$_").FullName })
    $initial["${side}PaneTabLocks"]=@(($side -eq 'Left'))+@($false)*9
    $initial["${side}PaneTabGroupIds"]=@($null,'1','1')+@($null)*7
    $initial["${side}PaneTabGroups"]=@(@{Id='1';Header=$side;IsExpanded=$true;Color='#FF336699'})
    $initial["Selected${side}PaneTabIndex"]=0
}
foreach ($engine in $apps.Keys) {
    $null=New-Item -ItemType Directory -Path "$root/$engine"
    [IO.File]::WriteAllText("$root/$engine/window_settings.json",($initial | ConvertTo-Json -Depth 6))
    [IO.File]::WriteAllText("$root/$engine/favorites.json",'[]')
}
function Measure-SplitWindow([string]$Engine,[int]$Run) {
    $folderPath="$root/$Engine"
    $info=[Diagnostics.ProcessStartInfo]::new($apps[$Engine])
    $info.UseShellExecute=$false
    $info.Environment['FAST_EXPLORER_SETTINGS_DIR']=[IO.Path]::GetFullPath($folderPath)
    $info.Environment['FAST_EXPLORER_GPUI_TEST_TAG_WRITES']='0'
    foreach ($key in 'FAST_EXPLORER_BENCHMARK','FAST_EXPLORER_METRICS','FAST_EXPLORER_UNSYNCED') {
        $null=$info.Environment.Remove($key)
    }
    $timer=[Diagnostics.Stopwatch]::StartNew()
    $app=[Diagnostics.Process]::Start($info)
    try {
        do {
            $app.Refresh()
            if ($app.HasExited -or $timer.Elapsed.TotalSeconds -gt 25) {throw "起動失敗 $Engine $Run"}
            if ($app.MainWindowHandle -ne [IntPtr]::Zero) {break}
            [Threading.Thread]::Sleep(3)
        } while ($true)
        $window=$timer.Elapsed.TotalMilliseconds
        [Threading.Thread]::Sleep(2000)
        $app.Refresh()
        $sample=$timer.Elapsed.TotalMilliseconds
        $row=[pscustomobject]@{Engine=$Engine;Run=$Run;HandleMs=$window;SampleMs=$sample;
            WorkingSetMiB=$app.WorkingSet64/1MB;PrivateMiB=$app.PrivateMemorySize64/1MB;
            CpuMs=$app.TotalProcessorTime.TotalMilliseconds}
        if (!$app.CloseMainWindow() -or !$app.WaitForExit(15000) -or $app.ExitCode -ne 0) {throw "正常終了失敗 $Engine $Run"}
        $row | Add-Member -NotePropertyName CloseMs -NotePropertyValue ($timer.Elapsed.TotalMilliseconds-$sample)
    } finally { $app.Dispose() }
    $file=if ($Engine -eq 'egui') {'window_settings.json'} else {'gpui-session-v1.json'}
    $saved=Get-Content -LiteralPath "$folderPath/$file" -Raw | ConvertFrom-Json -AsHashtable
    if (!$saved.IsSplitPaneEnabled) {throw "分割設定なし $Engine $Run"}
    foreach ($side in 'Left','Right') {
        $k="${side}PaneTab"
        $ids=$saved["${k}GroupIds"]
        $groups=$saved["${k}Groups"]
        if ($saved["${k}Paths"].Count -ne 10 -or
            ($saved["${k}Paths"] -join '|') -ne ($initial["${k}Paths"] -join '|') -or
            $saved["Selected${side}PaneTabIndex"] -ne 0 -or
            ($saved["${k}Locks"] -join '|') -ne ($initial["${k}Locks"] -join '|') -or
            $groups.Count -ne 1 -or !$groups[0].IsExpanded -or $groups[0].Header -ne $side -or
            $ids[1] -ne $groups[0].Id -or $ids[2] -ne $ids[1]) {throw "保存結果が不一致 $Engine $Run $side"}
    }
    $row
}
$rows=foreach ($i in 0..$Repeats) {
    $order=if ($i%2) { 'GPUI','egui' } else { 'egui','GPUI' }
    foreach ($engine in $order) {
        $row=Measure-SplitWindow $engine $i
        if ($i -gt 0) { $row }
    }
}
$rows | Export-Csv -LiteralPath "$root/samples.csv" -NoTypeInformation
$rows
