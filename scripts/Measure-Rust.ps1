#requires -Version 7.0
# egui版専用。通常のプロファイルを読み書きせず、同じサイズのウィンドウで比較する。
param(
    [Parameter(Mandatory)][string]$Folder,
    [ValidateRange(1,100)][int]$Repeats = 5,
    [switch]$RestoreSession,
    [switch]$BeforeInterop
)

$ErrorActionPreference = 'Stop'
$build = if ($BeforeInterop) { 'interop-before' } else { 'release' }
$exe = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot "..\target\$build\FastExplorer.exe")).Path
$path = (Resolve-Path -LiteralPath $Folder).Path
if (-not [IO.Directory]::Exists($path)) { throw 'フォルダーを指定してください' }
$root = Join-Path $PSScriptRoot ('..\measurements\rust-' + [guid]::NewGuid().ToString('N'))
$root = [IO.Directory]::CreateDirectory($root).FullName
Write-Host "測定ログ $root"

function Read-RustMetrics([string]$Path) {
    # 最初の記録から監視する。読み取りの間も本体とアイコンプロセス側の追記を妨げない。
    $stream = [IO.File]::Open($Path, 'Open', 'Read', [IO.FileShare]::ReadWrite)
    try {
        $reader = [IO.StreamReader]::new($stream)
        try {
            $reader.ReadToEnd() -split "\n" | Where-Object { $_ }
        } finally { $reader.Dispose() }
    } finally { $stream.Dispose() }
}

function Measure-RustLaunch([int]$Index) {
    $log = Join-Path $root "$Index.csv"
    $start = [Diagnostics.ProcessStartInfo]::new($exe)
    $start.UseShellExecute = $false
    $profileDir = Join-Path $root "profile-$Index"
    if ($RestoreSession) {
        # 起動要求の前に測定用の設定を準備する。通常の設定フォルダーは使用しない。
        $null = [IO.Directory]::CreateDirectory($profileDir)
        $session = "0 true false`n-`n0`tfalse`t13`t$path`t`n"
        [IO.File]::WriteAllText((Join-Path $profileDir 'session-v1.txt'), $session)
    } else {
        $start.ArgumentList.Add($path)
    }
    $start.Environment['FAST_EXPLORER_SETTINGS_DIR'] = $profileDir
    $start.Environment['FAST_EXPLORER_METRICS'] = $log
    $start.Environment['FAST_EXPLORER_BENCHMARK'] = 'startup'
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $app = [Diagnostics.Process]::Start($start)
    $child = $null
    try {
        $window = $null
        $published = $null
        while ($timer.Elapsed.TotalSeconds -lt 30 -and -not $app.HasExited) {
            $app.Refresh()
            if ($null -eq $window -and $app.MainWindowHandle -ne [IntPtr]::Zero) {
                $window = $timer.Elapsed.TotalMilliseconds
            }
            if ($null -eq $published -and [IO.File]::Exists($log)) {
                try {
                    $event = Read-RustMetrics $log | Where-Object { $_ -like 'list_published,*' } | Select-Object -First 1
                    if ($event -and $event.Split(',').Count -eq 10) { $published = $timer.Elapsed.TotalMilliseconds }
                } catch [IO.IOException] { }
            }
            if ($null -ne $window -and $null -ne $published) { break }
            [Threading.Thread]::Sleep(2)
        }
        if ($app.HasExited -or $null -eq $published -or $null -eq $window) { throw "一覧を観測できませんでした ($Index)" }
        [Threading.Thread]::Sleep(1000)
        $app.Refresh()
        $sample = $timer.Elapsed.TotalMilliseconds
        $working = $app.WorkingSet64
        $privateBytes = $app.PrivateMemorySize64
        $cpu = $app.TotalProcessorTime.TotalMilliseconds
        $events = Read-RustMetrics $log
        $worker = $events | Where-Object { $_ -like 'icon_worker,*' } | Select-Object -Last 1
        $startup = $events | Where-Object { $_ -like 'startup,*' } | Select-Object -First 1
        $reveal = $events | Where-Object { $_ -like 'reveal,*' } | Select-Object -First 1
        $layout = $events | Where-Object { $_ -like 'first_layout,*' } | Select-Object -First 1
        if ($worker) {
            try {
                $child = [Diagnostics.Process]::GetProcessById([int]$worker.Split(',')[1])
                if ($child.Path -ne $exe -or $child.StartTime -lt $app.StartTime) { throw 'アイコンプロセスが一致しません' }
            } catch [ArgumentException] { $child = $null }
        }
        $cols = $event.Split(',')
        [pscustomobject]@{
            Run = $Index
            Count = [int]$cols[3]
            Rows = [int]$cols[9] - [int]$cols[8]
            InitialPlaces = if ($layout) { [int]$layout.Split(',')[1] }
            InitialDrives = if ($layout) { [int]$layout.Split(',')[2] }
            InitialEntries = if ($layout) { [int]$layout.Split(',')[3] }
            InitialRows = if ($layout) { [int]$layout.Split(',')[4] }
            WindowMs = $window
            ContextMs = if ($startup) { [double]$startup.Split(',')[1] }
            FontsReadyMs = if ($startup) { [double]$startup.Split(',')[2] }
            # WindowMs は補助ウィンドウも検出する。本体の表示保留を解除した時刻を別に記録する。
            RevealInternalMs = if ($reveal) { [double]$reveal.Split(',')[1] }
            PublishedMs = $published
            InternalMs = [double]$cols[4]
            EnumMs = [double]$cols[5]
            SortMs = [double]$cols[6]
            SampleMs = $sample
            WorkingSetMiB = $working / 1MB
            PrivateMiB = $privateBytes / 1MB
            CpuMs = $cpu
            WorkerWSMiB = if ($child) { $child.WorkingSet64 / 1MB }
            WorkerPrivateMiB = if ($child) { $child.PrivateMemorySize64 / 1MB }
            WorkerCpuMs = if ($child) { $child.TotalProcessorTime.TotalMilliseconds }
            ExeBytes = [IO.FileInfo]::new($exe).Length
        }
    } finally {
        if ($child) { $child.Dispose() }
        # 自動終了するのは起動引数と環境変数を渡した測定用インスタンスだけ。
        $exited = $app.WaitForExit(10000)
        $app.Dispose()
        if (-not $exited) { throw '測定対象が終了しませんでした' }
    }
}

$null = Measure-RustLaunch 0
$rows = @(foreach ($i in 1..$Repeats) { Measure-RustLaunch $i })
if (@($rows | Where-Object { $_.Count -ne $rows[0].Count }).Count) {
    throw 'フォルダー内の件数が測定中に変化しました'
}
$rows | Export-Csv -NoTypeInformation -LiteralPath (Join-Path $root 'samples.csv')
foreach ($field in $rows[0].PSObject.Properties.Name) {
    if ($field -eq 'Run') { continue }
    $values = @($rows | ForEach-Object { $_.$field } | Where-Object { $null -ne $_ } | Sort-Object)
    $n = $values.Count
    if (!$n) { continue }
    [pscustomobject]@{
        Metric = $field
        N = $n
        Median = [math]::Round(($values[[math]::Floor(($n-1)/2)] + $values[[math]::Floor($n/2)]) / 2, 3)
        P95 = [math]::Round([double]$values[[math]::Ceiling($n*0.95)-1], 3)
        Max = [math]::Round([double]$values[-1], 3)
    }
}
