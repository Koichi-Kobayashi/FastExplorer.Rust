#requires -Version 7
# ベンチマーク用コピーだけを起動し、テスト自身が所有するウィンドウだけを通常終了する。
param([ValidateRange(1,50)][int]$Repeats=5)
$ErrorActionPreference='Stop'
$base=(Resolve-Path "$PSScriptRoot/..").Path
$before="$base/target/interop-before/wpf-isolated"
$after="$base/target/wpf-interop"
if ([IO.File]::ReadAllText("$before/.isolated-build") -cne (Get-FileHash -LiteralPath "$before/FastExplorer.dll").Hash) {
    throw 'Run Prepare-Interop.ps1 -PrepareStartup first'
}
if (![Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes("$after/FastExplorer.dll")).Contains('SharedPersistence')) {
    throw 'missing patched WPF build'
}
$work=Join-Path $base ('measurements/startup-'+[guid]::NewGuid().ToString('N'))
$data= & "$PSScriptRoot/New-BenchmarkData.ps1" -Count 1000
$folder=Join-Path $data '1000'
Write-Host "測定ログ $work"
function New-TestSettings([string]$name) {
    $profile=Join-Path $work "$name/FastExplorer"
    $null=[IO.Directory]::CreateDirectory($profile)
    [IO.File]::WriteAllText("$profile/.interop-test",'startup')
    $settings=@{TabPaths=@($folder);TabLocks=@($true);SelectedTabIndex=0;KeepRunningInBackground=$false;
        Theme='Light';Width=1100;Height=650;IsRecentFilesWidgetEnabled=$false;IsNetworkPlacesWidgetEnabled=$false;
        IsQuickAccessWidgetEnabled=$false}
    [IO.File]::WriteAllText("$profile/window_settings.json",($settings | ConvertTo-Json -Depth 6))
    [IO.File]::WriteAllText("$profile/favorites.json",'[]')
    return $profile
}
function Measure-TestWindow([string]$engine,[string]$profile,[int]$run) {
    $directory=switch($engine) { Before {$before} WPF {$after} Rust {"$base/target/release"} default {throw 'unknown implementation'} }
    $info=[Diagnostics.ProcessStartInfo]::new("$directory/FastExplorer.exe")
    $info.UseShellExecute=$false
    $info.Environment['FAST_EXPLORER_SETTINGS_DIR']=$profile
    $info.Environment['FAST_EXPLORER_BENCH_ROOT']=[IO.Path]::GetDirectoryName($profile)
    $null=$info.Environment.Remove('FAST_EXPLORER_METRICS')
    $null=$info.Environment.Remove('FAST_EXPLORER_BENCHMARK')
    $watch=[Diagnostics.Stopwatch]::StartNew()
    $app=[Diagnostics.Process]::Start($info)
    try {
        do {
            $app.Refresh()
            if ($app.HasExited -or $watch.Elapsed.TotalSeconds -gt 25) {throw "window timeout $engine"}
            if ($app.MainWindowHandle -ne [IntPtr]::Zero) {break}
            [Threading.Thread]::Sleep(5)
        } while ($true)
        $window=$watch.Elapsed.TotalMilliseconds
        [Threading.Thread]::Sleep(1500)
        $app.Refresh()
        $sample=$watch.Elapsed.TotalMilliseconds
        $cpu=$app.TotalProcessorTime.TotalMilliseconds
        $row=[pscustomobject]@{Engine=$engine;Run=$run;WindowMs=$window;SampleMs=$sample;
            WorkingSetMiB=$app.WorkingSet64/1MB;PrivateMiB=$app.PrivateMemorySize64/1MB;
            CpuMs=$cpu;CpuPercent=100*$cpu/$sample/[Environment]::ProcessorCount}
        if (!$app.CloseMainWindow() -or !$app.WaitForExit(20000) -or $app.ExitCode -ne 0) {throw "normal close failed $engine"}
        $saved=[IO.File]::ReadAllText("$profile/window_settings.json") | ConvertFrom-Json
        if ($saved.TabPaths[0] -ne $folder -or !$saved.TabLocks[0]) {throw "session $engine"}
        return $row
    } finally { $app.Dispose() }
}
$rows=@(foreach ($i in 0..$Repeats) {
    $order=if($i%2) {@('WPF','Before')} else {@('Before','WPF')}
    foreach($engine in $order) {
        $row=Measure-TestWindow $engine (New-TestSettings "$engine-$i") $i
        if ($i) {$row}
    }
})
$rows | Export-Csv -NoTypeInformation -LiteralPath "$work/samples.csv"
foreach ($engine in @('Before','WPF')) {
    foreach ($metric in @('WindowMs','SampleMs','WorkingSetMiB','PrivateMiB','CpuMs','CpuPercent')) {
        $v=@($rows | Where-Object Engine -eq $engine | ForEach-Object {$_.$metric} | Sort-Object)
        [pscustomobject]@{Engine=$engine;Metric=$metric;N=$v.Count;
            Median=[math]::Round(($v[[math]::Floor(($v.Count-1)/2)]+$v[[math]::Floor($v.Count/2)])/2,3);
            P95=[math]::Round($v[[math]::Ceiling($v.Count*0.95)-1],3);Max=[math]::Round($v[-1],3)}
    }
}
# 本物のアプリケーションを交互に起動。設定の整合性と通常終了を確認する。
$shared=New-TestSettings 'roundtrip'
foreach ($engine in @('WPF','Rust','WPF')) {
    $null=Measure-TestWindow $engine $shared 0
    Write-Host "PASS window $engine"
}
