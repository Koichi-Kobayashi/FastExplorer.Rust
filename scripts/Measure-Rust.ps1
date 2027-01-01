#requires -Version 7.0
# egui 版の起動計測。Compare-Gpui.ps1 からは GPUI 版も同じ観測点で計測する。
param(
    [Parameter(Mandatory)][string]$Folder,
    [ValidateRange(1,100)][int]$Repeats = 5,
    [switch]$RestoreSession,
    [switch]$BeforeInterop,
    [string]$EguiExe,
    [string]$GpuiExe,
    [ValidateSet('egui','GPUI')][string]$First = 'egui'
)

$ErrorActionPreference = 'Stop'
if ($GpuiExe -and ($RestoreSession -or $BeforeInterop)) {
    throw 'GPUI 比較には両方の EXE に同じフォルダーを引数で渡します。'
}
$build = if ($BeforeInterop) { 'interop-before' } else { 'release' }
if (!$EguiExe) { $EguiExe = Join-Path $PSScriptRoot "..\target\$build\FastExplorer.exe" }
$targets = @{ egui = (Resolve-Path -LiteralPath $EguiExe).Path }
if ($GpuiExe) {
    $targets.GPUI = (Resolve-Path -LiteralPath $GpuiExe).Path
    if ($targets.GPUI -eq $targets.egui) { throw '比較する EXE が同一です。' }
}
foreach ($binary in $targets.Values) {
    if (![IO.File]::Exists($binary) -or [IO.Path]::GetExtension($binary) -ne '.exe') {
        throw '計測対象の EXE が見つかりません。'
    }
}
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
            # writeln! の完了前に最後の列を途中まで読み取らない。
            $text = $reader.ReadToEnd()
            $text.Substring(0, $text.LastIndexOf([char]10) + 1) -split "\n" | Where-Object { $_ }
        } finally { $reader.Dispose() }
    } finally { $stream.Dispose() }
}

function Measure-RustLaunch([int]$Index, [string]$Engine = 'egui') {
    $exe = $targets[$Engine]
    $id = if ($GpuiExe) { "$Engine-$Index" } else { "$Index" }
    $log = Join-Path $root "$id.csv"
    $start = [Diagnostics.ProcessStartInfo]::new($exe)
    $start.UseShellExecute = $false
    $profileDir = Join-Path $root "profile-$id"
    $null = [IO.Directory]::CreateDirectory($profileDir)
    if ($RestoreSession) {
        # 起動要求の前に測定用の設定を準備する。通常の設定フォルダーは使用しない。
        $session = "0 true false`n-`n0`tfalse`t13`t$path`t`n"
        [IO.File]::WriteAllText((Join-Path $profileDir 'session-v1.txt'), $session)
    } else {
        $start.ArgumentList.Add($path)
    }
    $start.Environment['FAST_EXPLORER_SETTINGS_DIR'] = $profileDir
    $start.Environment['FAST_EXPLORER_ERROR_LOG'] = Join-Path $root "$id.error"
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
        if ($app.HasExited -or $null -eq $published -or $null -eq $window) { throw "一覧を観測できませんでした ($id)" }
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
        if ($GpuiExe -and ([int]$cols[3] -lt 1 -or [int]$cols[9] -le [int]$cols[8])) {
            throw "比較には少なくとも1件の項目を表示できるフォルダーが必要です ($id)"
        }
        $result = [pscustomobject]@{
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
        if ($GpuiExe) { $result | Add-Member -NotePropertyName Engine -NotePropertyValue $Engine }
        $result
    } finally {
        if ($child) { $child.Dispose() }
        # 自動終了するのは起動引数と環境変数を渡した測定用インスタンスだけ。
        try {
            if (!$app.WaitForExit(10000)) {
                $null = $app.CloseMainWindow()
                if (!$app.WaitForExit(3000)) { throw "測定対象が終了しませんでした ($id, PID $($app.Id))" }
            }
            if ($app.ExitCode -ne 0) { throw "測定対象が異常終了しました ($id, code $($app.ExitCode))" }
        } finally { $app.Dispose() }
    }
}

$engines = @('egui')
if ($GpuiExe) {
    $engines = @('egui','GPUI')
    if ($First -eq 'GPUI') { [Array]::Reverse($engines) }
}
# 各版の初回を除外し、以後は一組ごとに先に起動する版を入れ替える。
foreach ($engine in $engines) { $null = Measure-RustLaunch 0 $engine }
$rows = @(foreach ($i in 1..$Repeats) {
    foreach ($engine in $engines) { Measure-RustLaunch $i $engine }
    [Array]::Reverse($engines)
})
$rows | Export-Csv -NoTypeInformation -LiteralPath (Join-Path $root 'samples.csv')
if (@($rows | Where-Object { $_.Count -ne $rows[0].Count }).Count) {
    throw '一覧件数が一致しません。フォルダー内の変更や非表示ファイルの設定を確認してください。'
}
$summary = foreach ($field in $rows[0].PSObject.Properties.Name) {
    if ($field -in 'Run','Engine') { continue }
    foreach ($engine in $engines) {
        $values = @($rows | Where-Object { !$GpuiExe -or $_.Engine -eq $engine } |
            ForEach-Object { $_.$field } | Where-Object { $null -ne $_ } | Sort-Object)
        $n = $values.Count
        if (!$n) { continue }
        $stats = [ordered]@{}
        if ($GpuiExe) { $stats.Engine = $engine }
        $stats.Metric = $field
        $stats.N = $n
        $stats.Median = [math]::Round(($values[[math]::Floor(($n-1)/2)] + $values[[math]::Floor($n/2)]) / 2, 3)
        $stats.P95 = [math]::Round([double]$values[[math]::Ceiling($n*0.95)-1], 3)
        $stats.Max = [math]::Round([double]$values[-1], 3)
        [pscustomobject]$stats
    }
}
$summary | Export-Csv -NoTypeInformation -LiteralPath (Join-Path $root 'summary.csv')
$summary
