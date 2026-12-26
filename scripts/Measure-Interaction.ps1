#requires -Version 7.0
# 一覧公開後のタブ切り替えとスクロールを、起動計測とは独立して実行する。
param(
    [Parameter(Mandatory)][string]$Folder,
    [ValidateRange(1,100)][int]$Repeats=5,
    [switch]$NoVsync
)
$ErrorActionPreference='Stop'
$path=(Resolve-Path -LiteralPath $Folder).Path
if (![IO.Directory]::Exists($path)) {throw 'フォルダーを指定してください'}
$exe=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\target\release\FastExplorer.exe')).Path
$root=Join-Path $PSScriptRoot ('..\measurements\interaction-'+[guid]::NewGuid().ToString('N'))
$root=[IO.Directory]::CreateDirectory($root).FullName
Write-Host "測定ログ $root"

function Measure-InteractionRun([int]$Index) {
    $log=Join-Path $root "$Index.csv"
    $start=[Diagnostics.ProcessStartInfo]::new($exe)
    $start.UseShellExecute=$false
    $start.ArgumentList.Add($path)
    $start.Environment['FAST_EXPLORER_SETTINGS_DIR']=Join-Path $root "profile-$Index"
    $start.Environment['FAST_EXPLORER_METRICS']=$log
    $start.Environment['FAST_EXPLORER_BENCHMARK']='interaction'
    $start.Environment['FAST_EXPLORER_UNSYNCED']=if ($NoVsync) {'1'} else {'0'}
    $app=[Diagnostics.Process]::Start($start)
    try {
        if (!$app.WaitForExit(55000) -or $app.ExitCode -ne 0) {throw "計測用アプリが正常終了しませんでした ($Index)"}
    } finally { $app.Dispose() }
    $data=@(Get-Content -LiteralPath $log | Where-Object { $_ -match '^(tab|scroll),' } |
        ConvertFrom-Csv -Header Phase,RenderMs,IntervalMs,Rows,Items)
    if (@($data | Where-Object Phase -eq tab).Count -ne 24 -or
        @($data | Where-Object Phase -eq scroll).Count -ne 180 -or
        @($data | Where-Object { [int]$_.Items -lt 1000 -or [int]$_.Rows -lt 1 -or [double]$_.IntervalMs -le 0 }).Count) {
        throw "1000件以上のフォルダーで全フレームを取得できませんでした ($Index)"
    }
    foreach ($sample in $data) {
        [pscustomobject]@{Run=$Index;Vsync=(!$NoVsync);Phase=$sample.Phase;Items=[int]$sample.Items;Rows=[int]$sample.Rows;
            RenderMs=[double]$sample.RenderMs;IntervalMs=[double]$sample.IntervalMs}
    }
}

$null=Measure-InteractionRun 0
$rows=@(foreach ($i in 1..$Repeats) {Measure-InteractionRun $i})
if (@($rows | Where-Object {$_.Items -ne $rows[0].Items}).Count) {throw '件数が変化しました'}
$rows | Export-Csv -LiteralPath (Join-Path $root 'samples.csv') -NoTypeInformation
foreach ($phase in 'tab','scroll') {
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
