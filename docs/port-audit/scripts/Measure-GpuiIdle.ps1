#requires -Version 7.0
# Compare-GpuiFour の 20tabs を終了後に実行。保存したセッションのコピーだけを使う。
param([Parameter(Mandatory)][string]$Binaries,
      [Parameter(Mandatory)][string]$RunDir,
      [Parameter(Mandatory)][string]$OutDir)
$ErrorActionPreference='Stop'
$root=(New-Item -ItemType Directory -Path $OutDir).FullName
foreach ($key in 'D','C','B','A') {
    $name=if($key -in 'A','C'){'FastExplorer.exe'}else{'FastExplorerGpui.exe'}
    $profile=(New-Item -ItemType Directory -Path "$root/$key").FullName
    foreach($file in 'window_settings.json','favorites.json','gpui-session-v1.json') {
        $src="$RunDir/20tabs-$key/profile/$file"
        if(Test-Path -LiteralPath $src){Copy-Item -LiteralPath $src -Destination $profile}
    }
    $info=[Diagnostics.ProcessStartInfo]::new((Resolve-Path "$Binaries/$key/$name").Path)
    $info.UseShellExecute=$false
    $info.Environment['FAST_EXPLORER_SETTINGS_DIR']=$profile
    $info.Environment['FAST_EXPLORER_GPUI_TEST_TAG_WRITES']='0'
    foreach($k in 'FAST_EXPLORER_BENCHMARK','FAST_EXPLORER_METRICS','FAST_EXPLORER_UNSYNCED'){$null=$info.Environment.Remove($k)}
    $timer=[Diagnostics.Stopwatch]::StartNew()
    $app=[Diagnostics.Process]::Start($info)
    try {
        foreach($s in 5,30) {
            [Threading.Thread]::Sleep([int][Math]::Max(0.,1000*$s-$timer.Elapsed.TotalMilliseconds))
            $app.Refresh()
            if($app.HasExited -or $app.MainWindowTitle -notlike '*Fast Explorer*'){throw "表示失敗 $key"}
            $sample=[ordered]@{Engine=$key;Seconds=$s;AtMs=$timer.Elapsed.TotalMilliseconds
                WorkingMiB=$app.WorkingSet64/1MB;PrivateMiB=$app.PrivateMemorySize64/1MB
                PeakMiB=$app.PeakWorkingSet64/1MB;CPUms=$app.TotalProcessorTime.TotalMilliseconds
                Threads=$app.Threads.Count;Handles=$app.HandleCount
                PrivateWorkingMiB=$null;DedicatedMiB=$null;SharedMiB=$null;CounterEndMs=$null}
            try {
                $c=Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($app.Id)"
                if($null -ne $c.WorkingSetPrivate){$sample.PrivateWorkingMiB=$c.WorkingSetPrivate/1MB}
                $g=@(Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory -Filter "Name LIKE 'pid_$($app.Id)_%'" |
                    Where-Object { $_.Name.StartsWith("pid_$($app.Id)_") })
                if($g.Count) {
                    $sample.DedicatedMiB=($g|Measure-Object DedicatedUsage -Sum).Sum/1MB
                    $sample.SharedMiB=($g|Measure-Object SharedUsage -Sum).Sum/1MB
                }
                $sample.CounterEndMs=$timer.Elapsed.TotalMilliseconds
            } catch {Write-Warning "カウンター欠測 $key $s $_"}
            [pscustomobject]$sample|Export-Csv "$root/idle.csv" -NoTypeInformation -Append
        }
    } finally {
        try {
            if(!$app.HasExited){$null=$app.CloseMainWindow()}
            if(!$app.WaitForExit(15000) -or $app.ExitCode){throw "終了失敗 $key"}
        } finally {$app.Dispose()}
    }
}
