#requires -Version 7.0
# 一覧公開後のタブ切り替えとスクロールを、起動計測とは独立して実行する。
param(
    [Parameter(Mandatory)][string]$Folder,
    [ValidateRange(1,100)][int]$Repeats=5,
    [switch]$NoVsync,
    [switch]$Gpui,
    [string]$ExePath
)
$ErrorActionPreference='Stop'
$path=(Resolve-Path -LiteralPath $Folder).Path
if (![IO.Directory]::Exists($path)) {throw 'フォルダーを指定してください'}
if ($Gpui -and $NoVsync) { throw 'GPUI の計測では垂直同期を変更できません。' }
$binary=if ($Gpui) { 'FastExplorerGpui.exe' } else { 'FastExplorer.exe' }
if (!$ExePath) { $ExePath=Join-Path $PSScriptRoot "..\target\release\$binary" }
$exe=(Resolve-Path -LiteralPath $ExePath).Path
if (![IO.File]::Exists($exe) -or [IO.Path]::GetExtension($exe) -ne '.exe') { throw '計測対象の EXE が見つかりません。' }
$root=Join-Path $PSScriptRoot ('..\measurements\interaction-'+[guid]::NewGuid().ToString('N'))
$root=[IO.Directory]::CreateDirectory($root).FullName
Write-Host "測定ログ $root"

function Measure-InteractionRun([int]$Index) {
    $log=Join-Path $root "$Index.csv"
    $start=[Diagnostics.ProcessStartInfo]::new($exe)
    $start.UseShellExecute=$false
    $start.ArgumentList.Add($path)
    $profileDir=Join-Path $root "profile-$Index"
    $null=[IO.Directory]::CreateDirectory($profileDir)
    $start.Environment['FAST_EXPLORER_SETTINGS_DIR']=$profileDir
    $start.Environment['FAST_EXPLORER_METRICS']=$log
    $start.Environment['FAST_EXPLORER_ERROR_LOG']=Join-Path $root "$Index.error"
    $start.Environment['FAST_EXPLORER_BENCHMARK']='interaction'
    $start.Environment['FAST_EXPLORER_UNSYNCED']=if ($NoVsync) {'1'} else {'0'}
    $app=[Diagnostics.Process]::Start($start)
    try {
        if (!$app.WaitForExit(55000)) {
            $null=$app.CloseMainWindow()
            if (!$app.WaitForExit(3000)) {throw "計測対象が終了しませんでした ($Index, PID $($app.Id))"}
            throw "計測がタイムアウトしました ($Index)"
        }
        if ($app.ExitCode -ne 0) {throw "計測用アプリが正常終了しませんでした ($Index, code $($app.ExitCode))"}
    } finally { $app.Dispose() }
    $data=@(Get-Content -LiteralPath $log | Where-Object { $_ -match '^(tab|scroll),' } |
        ConvertFrom-Csv -Header Phase,RenderMs,IntervalMs,Rows,Items,FirstRow)
    if (@($data | Where-Object Phase -eq tab).Count -ne 24 -or
        @($data | Where-Object Phase -eq scroll).Count -ne 180 -or
        @($data | Where-Object { [int]$_.Items -lt 1000 -or [int]$_.Rows -lt 1 -or [double]$_.IntervalMs -le 0 }).Count) {
        throw "1000件以上のフォルダーで全フレームを取得できませんでした ($Index)"
    }
    if ($Gpui) {
        $expected = 0
        foreach ($frame in $data | Where-Object Phase -eq scroll) {
            $expected += 3
            if ([int]$frame.FirstRow -ne $expected) { throw "GPUI の表示範囲が想定と異なります ($Index, $expected, $($frame.FirstRow))" }
        }
    }
    foreach ($sample in $data) {
        $row=[pscustomobject]@{Run=$Index;Vsync=(!$NoVsync);Phase=$sample.Phase;Items=[int]$sample.Items;Rows=[int]$sample.Rows;
            RenderMs=[double]$sample.RenderMs;IntervalMs=[double]$sample.IntervalMs}
        if ($Gpui) { $row | Add-Member -NotePropertyName FirstRow -NotePropertyValue ([int]$sample.FirstRow) }
        $row
    }
}

$null=Measure-InteractionRun 0
$rows=@(foreach ($i in 1..$Repeats) {Measure-InteractionRun $i})
if (@($rows | Where-Object {$_.Items -ne $rows[0].Items}).Count) {throw '件数が変化しました'}
$rows | Export-Csv -LiteralPath (Join-Path $root 'samples.csv') -NoTypeInformation
$summary=foreach ($phase in 'tab','scroll') {
    $group=@($rows | Where-Object Phase -eq $phase)
    foreach ($metric in 'RenderMs','IntervalMs','Rows') {
        $values=@($group.$metric | Sort-Object)
        $n=$values.Count
        [pscustomobject]@{
            Phase=$phase;Metric=$metric;Vsync=(!$NoVsync);Items=$rows[0].Items;N=$n
            Median=[math]::Round(($values[$n/2-1]+$values[$n/2])/2,3)
            P95=[math]::Round($values[[math]::Ceiling($n*0.95)-1],3)
            Max=[math]::Round($values[-1],3)
        }
    }
}
$summary | Export-Csv -LiteralPath (Join-Path $root 'summary.csv') -NoTypeInformation
$summary
