#requires -Version 7
# 隔離プロファイルで WPF の待機と、Rust の独立起動・通常終了を確認する。
param([ValidateRange(1,20)][int]$Repeats=3)
$ErrorActionPreference='Stop'
$base=(Resolve-Path "$PSScriptRoot/..").Path
$root=Join-Path $base ('measurements/windows-'+[guid]::NewGuid().ToString('N'))
$folder=Join-Path $root 'タブ😀'
$null=[IO.Directory]::CreateDirectory($folder)
[IO.File]::WriteAllText("$root/.interop-test",'windows')
$settings=@{KeepRunningInBackground=$true;TabPaths=@($folder);TabLocks=@($true);Theme='Light';IsNetworkPlacesWidgetEnabled=$false}
[IO.File]::WriteAllText("$root/window_settings.json",($settings | ConvertTo-Json))
[IO.File]::WriteAllText("$root/favorites.json",'[]')
Write-Host "検証ログ $root"
$log=[Collections.Generic.List[object]]::new()
function Start-TestExplorer([string]$engine,[string]$kind) {
    $dir=if($engine -eq 'WPF') {'wpf-interop'} else {'release'}
    $info=[Diagnostics.ProcessStartInfo]::new("$base/target/$dir/FastExplorer.exe")
    $info.UseShellExecute=$false
    $info.Environment['FAST_EXPLORER_SETTINGS_DIR']=$root
    $null=$info.Environment.Remove('FAST_EXPLORER_METRICS')
    $null=$info.Environment.Remove('FAST_EXPLORER_BENCHMARK')
    foreach($part in @('--fast-launch-v1',$engine,[guid]::NewGuid().ToString('N'),$kind)) {$info.ArgumentList.Add($part)}
    return [Diagnostics.Process]::Start($info)
}
function Wait-TestWindow($app,[bool]$visible) {
    $clock=[Diagnostics.Stopwatch]::StartNew()
    do {
        $app.Refresh()
        if ($app.HasExited -or $clock.Elapsed.TotalSeconds -gt 15){throw "Unexpected state for $($app.Id), expected visible=$visible"}
        # Rust の無題の補助ウィンドウが MainWindowHandle として列挙される場合がある。
        $shown=$app.MainWindowHandle -ne [IntPtr]::Zero -and ![string]::IsNullOrEmpty($app.MainWindowTitle)
        if ($shown -eq $visible) {return}
        [Threading.Thread]::Sleep(10)
    } while ($true)
}
function Hide-WpfWindow($app) {
    [Threading.Thread]::Sleep(1000)
    if (!$app.CloseMainWindow()) {throw "close failed $($app.Id)"}
    Wait-TestWindow $app $false
    [Threading.Thread]::Sleep(600)
    if ($app.HasExited) {throw "no standby $($app.Id)"}
}
function Confirm-TestExit($app,[int]$expected=0) {
    if (!$app.WaitForExit(12000)) {throw "exit timeout $($app.Id)"}
    if ($app.ExitCode -ne $expected) {throw "unexpected exit code $($app.ExitCode) for $($app.Id), expected $expected"}
    $app.Dispose()
}
function Close-TestWindow($app) {
    [Threading.Thread]::Sleep(1000)
    if (!$app.CloseMainWindow()) {throw "close failed $($app.Id)"}
    Confirm-TestExit $app
}
function Test-WpfWake($owner) {
    for($i=1;$i -le $Repeats;$i++){
        Wait-TestWindow $owner $true
        $window=$owner.MainWindowHandle
        Hide-WpfWindow $owner
        $owner.Refresh()
        $ws=$owner.WorkingSet64
        $privateBytes=$owner.PrivateMemorySize64
        $clock=[Diagnostics.Stopwatch]::StartNew()
        $caller=Start-TestExplorer WPF Open
        Wait-TestWindow $owner $true
        $shown=$clock.Elapsed.TotalMilliseconds
        if ($window -ne $owner.MainWindowHandle) {throw 'unexpected new window'}
        Confirm-TestExit $caller
        # プロセス終了の観測には、表示状態を確認するポーリングも含む。
        $log.Add([pscustomobject]@{Engine='WPF';Run=$i;ShownMs=$shown;CallerExitObservedMs=$clock.Elapsed.TotalMilliseconds;
            StandbyMiB=$ws/1MB;PrivateMiB=$privateBytes/1MB})
    }
    $log | Export-Csv -NoTypeInformation -LiteralPath "$root/samples.csv"
    Write-Host 'PASS WPF wake'
}
$wpf=Start-TestExplorer WPF Open
Test-WpfWake $wpf
# 表示中の WPF を終了させない。WPF の待機設定が有効でも Rust は閉じると終了する。
$visible=Start-TestExplorer Rust NewWindow
Wait-TestWindow $visible $true
Close-TestWindow $visible
Wait-TestWindow $wpf $true
Hide-WpfWindow $wpf
# Rust の起動要求が拒否された場合は、WPF の待機を解除しない。
$rejected=Start-TestExplorer Rust Invalid
Confirm-TestExit $rejected 2
if ($wpf.WaitForExit(1000)) {throw 'WPF exited on invalid Rust launch'}
Wait-TestWindow $wpf $false
$rust=Start-TestExplorer Rust Open
Wait-TestWindow $rust $true
Confirm-TestExit $wpf
Write-Host 'PASS WPF -> Rust'
$window=$rust.MainWindowHandle
foreach ($kind in 'Open','NewWindow') {
    $other=Start-TestExplorer Rust $kind
    Wait-TestWindow $other $true
    if ($other.Id -eq $rust.Id -or $other.MainWindowHandle -eq $window) {throw "Rust $kind reused the first window"}
    Close-TestWindow $other
    Wait-TestWindow $rust $true
    if ($rust.MainWindowHandle -ne $window) {throw "Rust $kind replaced the first window"}
}
Close-TestWindow $rust
$settings=[IO.File]::ReadAllText("$root/window_settings.json") | ConvertFrom-Json -AsHashtable
if ($settings.KeepRunningInBackground -isnot [bool] -or !$settings.KeepRunningInBackground) {
    throw 'Rust changed the WPF standby preference'
}
Write-Host 'PASS Rust Open/NewWindow and normal exit'
# 全プロセスの終了後、最後の WPF 起動用に検証データだけを変更する。
$settings.KeepRunningInBackground=$false
[IO.File]::WriteAllText("$root/window_settings.json",($settings | ConvertTo-Json -Depth 30))
$last=Start-TestExplorer WPF Open
Wait-TestWindow $last $true
Close-TestWindow $last
Write-Host 'PASS Rust -> WPF'
$log
