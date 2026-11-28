param(
    [ValidateSet(100, 1000, 10000, 100000, 1000000)]
    [int[]]$Count = @(100, 1000, 10000, 100000)
)

$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ('FastExplorer.Benchmark-' + [guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($root)
Write-Host "Benchmark data: $root"
foreach ($size in $Count | Sort-Object -Unique) {
    $folder = Join-Path $root ([string]$size)
    [void][IO.Directory]::CreateDirectory($folder)
    for ($i = 1; $i -le $size; $i++) {
        $name = 'file{0:D7}.{1}' -f $i, @('txt', 'log', 'bin')[$i % 3]
        $stream = [IO.File]::Open((Join-Path $folder $name), [IO.FileMode]::CreateNew, [IO.FileAccess]::Write)
        try { $stream.SetLength($i % 8192) } finally { $stream.Dispose() }
    }
}
$root
