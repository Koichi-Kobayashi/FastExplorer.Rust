param(
    [Parameter(Mandatory)][string]$RustExe,
    [Parameter(Mandatory)][string]$WpfExe,
    [Parameter(Mandatory)][string]$Folder,
    [ValidateRange(1, 100)][int]$Repeats = 9,
    [ValidateSet('Warm', 'Cold')][string]$Cache = 'Warm',
    [ValidateSet('Rust', 'WPF')][string]$First = 'Rust',
    [string]$MetricsDirectory,
    [string]$ReadyName
)

$ErrorActionPreference = 'Stop'
$targets = [ordered]@{
    Rust = (Resolve-Path -LiteralPath $RustExe).Path
    WPF = (Resolve-Path -LiteralPath $WpfExe).Path
}
$folderPath = (Resolve-Path -LiteralPath $Folder).Path
if ($ReadyName) {
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
    $readyCondition = [Windows.Automation.AndCondition]::new(
        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::NameProperty, $ReadyName),
        [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::IsOffscreenProperty, $false)
    )
}
if ($Cache -eq 'Cold' -and $Repeats -ne 1) {
    throw 'Set Repeats to 1 for a cold startup. Reboot before collecting each sample and alternate First.'
}
if ($MetricsDirectory) {
    [void][IO.Directory]::CreateDirectory($MetricsDirectory)
    $MetricsDirectory = (Resolve-Path -LiteralPath $MetricsDirectory).Path
}

function Measure-Launch([string]$App, [int]$Repeat) {
    $binary = $targets[$App]
    $info = [Diagnostics.ProcessStartInfo]::new($binary)
    $info.WorkingDirectory = Split-Path -Parent $binary
    $info.ArgumentList.Add($folderPath)
    $info.UseShellExecute = $false
    if ($App -eq 'Rust' -and $MetricsDirectory) {
        $id = [guid]::NewGuid().ToString('N')
        $info.Environment['FAST_EXPLORER_METRICS'] = Join-Path $MetricsDirectory "rust-$id.csv"
        $info.Environment['FAST_EXPLORER_ERROR_LOG'] = Join-Path $MetricsDirectory "rust-$id.error"
    }
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $process = [Diagnostics.Process]::Start($info)
    try {
        do {
            if ($watch.Elapsed.TotalSeconds -gt 20) { throw "$App did not display a window within 20 seconds." }
            if ($process.HasExited) { throw "$App exited early with code $($process.ExitCode)." }
            $process.Refresh()
            if ($process.MainWindowHandle -ne [IntPtr]::Zero) { break }
            [Threading.Thread]::Sleep(1)
        } while ($true)
        $firstWindow = $watch.Elapsed.TotalMilliseconds
        $measure = [pscustomobject]@{
            App = $App
            Cache = $Cache
            Repeat = $Repeat
            WindowTitle = $process.MainWindowTitle
            FirstWindowMs = [math]::Round($firstWindow, 3)
            WorkingSetBytes = $process.WorkingSet64
            PrivateBytes = $process.PrivateMemorySize64
            ExeBytes = (Get-Item -LiteralPath $binary).Length
            FirstVisibleRowMs = $null
            CpuProcessMsAtSample = $null
            CpuPercentOfMachine = $null
        }
        if ($ReadyName) {
            $readyDeadline = $watch.Elapsed.TotalMilliseconds + 5000
            do {
                if ($process.HasExited) { break }
                try {
                    $root = [Windows.Automation.AutomationElement]::FromHandle($process.MainWindowHandle)
                    if ($root.FindFirst([Windows.Automation.TreeScope]::Descendants, $readyCondition)) {
                        $measure.FirstVisibleRowMs = [math]::Round($watch.Elapsed.TotalMilliseconds, 3)
                        break
                    }
                } catch [Windows.Automation.ElementNotAvailableException] {}
                [Threading.Thread]::Sleep(12)
            } while ($watch.Elapsed.TotalMilliseconds -lt $readyDeadline)
        }
        $remaining = 3000 - [int]$watch.Elapsed.TotalMilliseconds
        if ($remaining -gt 0) { [Threading.Thread]::Sleep($remaining) }
        $process.Refresh()
        if (-not $process.HasExited) {
            $measure.CpuProcessMsAtSample = $process.TotalProcessorTime.TotalMilliseconds
            $measure.CpuPercentOfMachine = [math]::Round(
                $measure.CpuProcessMsAtSample * 100 / ($watch.Elapsed.TotalMilliseconds * [Environment]::ProcessorCount), 3)
        }
        $measure
    } finally {
        if (-not $process.HasExited) {
            [void]$process.CloseMainWindow()
            if (-not $process.WaitForExit(2000)) {
                $process.Kill()
                [void]$process.WaitForExit(2000)
            }
        }
        $process.Dispose()
    }
}

$second = if ($First -eq 'Rust') { 'WPF' } else { 'Rust' }
if ($Cache -eq 'Cold') {
    Measure-Launch $First 1
} else {
    foreach ($app in @($First, $second)) { $null = Measure-Launch $app 0 }
    for ($repeat = 1; $repeat -le $Repeats; $repeat++) {
        $order = if ($repeat % 2) { @($First, $second) } else { @($second, $First) }
        foreach ($app in $order) { Measure-Launch $app $repeat }
    }
}
