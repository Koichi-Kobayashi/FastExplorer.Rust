#requires -Version 7
# 検証コピーの FastExplorer.dll と Rust のテストバイナリを別プロセスで実行する。
param(
    [switch]$Release, [switch]$Measure, [switch]$NoBuild,
    # Prepare-Interop.ps1 -FavoritesOnly で準備した現行版を使う場合、旧版のDLLは上書きしない。
    [switch]$CurrentWpf,
    [string]$WorkRoot = "$PSScriptRoot/../measurements"
)
$ErrorActionPreference = 'Stop'
$base = (Resolve-Path "$PSScriptRoot/..").Path
if ($CurrentWpf -and $Measure) { throw '旧版との計測には -CurrentWpf を外してください。' }
$bin = if ($CurrentWpf) { "$base/target/wpf-favorites" } else { "$base/target/wpf-interop" }
$work = Join-Path ([IO.Path]::GetFullPath($WorkRoot, $PWD.Path)) ('interop-' + [guid]::NewGuid().ToString('N'))
$null = [IO.Directory]::CreateDirectory($work)
Write-Host "検証データ $work"
if (!$NoBuild) {
    dotnet build "$base/tests/interop/Peer.csproj" --artifacts-path "$base/target/interop-peer" "-p:WpfBin=$bin" -c Release -o $bin --nologo -v:q
    if ($LASTEXITCODE) {throw 'C# build'}
}
$options = @('test','--manifest-path',"$base/Cargo.toml",'--locked','--no-run','--bin','FastExplorer','--message-format=json')
if ($Release) { $options += '--release' }
elseif ($CurrentWpf) { $options += @('--config','profile.test.package.fast-explorer.debug=1') }
$rust = cargo @options | ForEach-Object { ConvertFrom-Json -InputObject $_ -AsHashtable } |
    Where-Object { $_.target.name -eq 'FastExplorer' -and $_.profile.test -and $_.executable } |
    Select-Object -ExpandProperty executable -First 1
if (!$rust) {throw 'Rust build'}
function New-InteropProfile([string]$name) {
    $script:profilePath = Join-Path $work $name
    $null = [IO.Directory]::CreateDirectory($profilePath)
    [IO.File]::WriteAllText((Join-Path $profilePath '.interop-test'),$name)
    [IO.File]::WriteAllText((Join-Path $profilePath 'window_settings.json'),'{}')
}
function Start-InteropPeer([string]$engine,[string]$action) {
    if ($engine -eq 'Rust') {
        $info = [Diagnostics.ProcessStartInfo]::new($rust)
        $argv = @('--ignored','--exact','interop::tests::peer','--nocapture')
    } else {
        $dir = if ($engine -eq 'Before') { "$base/target/interop-before/wpf" } else { $bin }
        if ($engine -eq 'Before' -and $action -notin @('baseline-read','bench')) { throw 'unsupported baseline operation' }
        $info = [Diagnostics.ProcessStartInfo]::new('dotnet')
        $argv = @('exec','--runtimeconfig',"$dir/FastExplorer.runtimeconfig.json",'--depsfile',"$dir/FastExplorer.deps.json","$dir/Peer.dll",$action)
    }
    foreach ($item in $argv) { $info.ArgumentList.Add($item) }
    $info.UseShellExecute = $false
    $info.Environment['FAST_EXPLORER_SETTINGS_DIR']=$profilePath
    $info.Environment['FAST_INTEROP_CASE']=$action
    $info.RedirectStandardOutput = $true
    $info.StandardOutputEncoding = [Text.Encoding]::UTF8
    $app = [Diagnostics.Process]::Start($info)
    [pscustomobject]@{App=$app;Log=$app.StandardOutput.ReadToEndAsync();Name="$engine-$action"}
}
function Complete-InteropPeer($job, [int]$code=0) {
    if (!$job.App.WaitForExit(30000)) {throw "$($job.Name) timeout"}
    $log=$job.Log.GetAwaiter().GetResult()
    [IO.File]::WriteAllText((Join-Path $profilePath ($job.Name+'.txt')), $log)
    if ($job.App.ExitCode -ne $code) {throw "$($job.Name) failed $log"}
    $job.App.Dispose()
    Write-Host "PASS $($job.Name)"
}
function Invoke-InteropPeer($engine,$action) { Complete-InteropPeer (Start-InteropPeer $engine $action) }

if (!$CurrentWpf) {
    Copy-Item -LiteralPath "$bin/Peer.dll" -Destination "$base/target/interop-before/wpf/Peer.dll"
}
New-InteropProfile 'WPFからRust😀'
Invoke-InteropPeer WPF create
Invoke-InteropPeer Rust from-csharp
Invoke-InteropPeer WPF verify
Invoke-InteropPeer WPF schema
$firstSchema = [IO.File]::ReadAllText("$profilePath/schema.txt")
New-InteropProfile 'RustからWPF'
Invoke-InteropPeer Rust create
if (!$CurrentWpf) { Invoke-InteropPeer Before baseline-read }
Invoke-InteropPeer WPF reverse
Invoke-InteropPeer Rust check
Invoke-InteropPeer WPF schema
if ($firstSchema -cne [IO.File]::ReadAllText("$profilePath/schema.txt")) {throw 'SQLite schema mismatch'}
Write-Host 'PASS data.db DDL'
New-InteropProfile 'queue'
Invoke-InteropPeer WPF queue
New-InteropProfile '競合'
$a=Start-InteropPeer WPF race
$b=Start-InteropPeer Rust race
Complete-InteropPeer $a
Complete-InteropPeer $b
Invoke-InteropPeer WPF race-check
function Invoke-LockConflict($writer, $action, $reader, $operation, $verify, [int]$exitCode=0) {
    New-InteropProfile "$action-$operation"
    $a=Start-InteropPeer $writer $action
    $watch=[Diagnostics.Stopwatch]::StartNew()
    while (!(Test-Path -LiteralPath "$profilePath/holding")){
        if ($a.App.HasExited -or $watch.Elapsed.TotalSeconds -gt 10) {throw "lock acquisition failed: $action"}
        [Threading.Thread]::Sleep(10)
    }
    Invoke-InteropPeer $reader $operation
    Complete-InteropPeer $a $exitCode
    Invoke-InteropPeer WPF $verify
}
Invoke-LockConflict WPF block Rust blocked released
Invoke-LockConflict WPF abandon Rust recover recovered 42
Invoke-LockConflict Rust rust-writer WPF wpf-blocked after-wpf
Invoke-LockConflict Rust rust-writer Rust stale-writer after-rust
foreach ($owner in @('WPF','Rust')) {
    $peer = if ($owner -eq 'WPF') { 'Rust' } else { 'WPF' }
    New-InteropProfile "standby-$owner"
    $a=Start-InteropPeer $owner claim
    $watch=[Diagnostics.Stopwatch]::StartNew()
    while (!(Test-Path -LiteralPath "$profilePath/holding")) {
        if ($watch.Elapsed.TotalSeconds -gt 8) {throw 'standby timeout'}
        [Threading.Thread]::Sleep(10)
    }
    Invoke-InteropPeer $peer deny
    Invoke-InteropPeer $peer ready
    Complete-InteropPeer $a
}
if ($Measure) {
    if (!$Release) {throw 'Use -Release for measurements'}
    foreach ($engine in @('Before','WPF','Rust')) {
        New-InteropProfile "bench-$engine"
        Invoke-InteropPeer $engine bench
        $rows = Get-Content "$profilePath/$engine-bench.txt" | Where-Object { $_ -like 'sample,*' } |
            ConvertFrom-Csv -Header kind,engine,load,session,save,read,write
        foreach ($field in @('load','session','save','read','write')) {
            $times=@($rows | ForEach-Object {[long]$_.$field} | Sort-Object)
            if ($times.Count -ne 10) { throw "sample count $engine" }
            [pscustomobject]@{Engine=$engine;Metric=$field;MedianUs=($times[4]+$times[5])/2;P95Us=$times[9];MaxUs=$times[9]}
        }
    }
}
