param(
    [Parameter(Mandatory)][string]$DataRoot,
    [ValidateRange(1, 1000)][int]$Repeats = 9,
    [string]$Binary = (Join-Path $PSScriptRoot '..\target\release\enumerate.exe')
)

$ErrorActionPreference = 'Stop'
$binaryPath = (Resolve-Path -LiteralPath $Binary).Path
foreach ($folder in Get-ChildItem -LiteralPath $DataRoot -Directory | Sort-Object { [int]$_.Name }) {
    $samples = & $binaryPath $folder.FullName $Repeats | ConvertFrom-Csv
    if ($LASTEXITCODE) { throw "enumerate.exe returned $LASTEXITCODE for $($folder.FullName)" }
    # 一時ディレクトリが途中で片付けられた場合など、異なる件数の測定を混ぜない。
    if (@($samples).Count -ne (4 * $Repeats) -or
        @($samples | Where-Object { [int]$_.entries -ne [int]$folder.Name }).Count) {
        throw "予定件数と一致しない測定結果があります ($($folder.Name))"
    }
    foreach ($group in $samples | Group-Object method) {
        $enumerate = @($group.Group.enumerate_ms | ForEach-Object { [double]::Parse($_, [cultureinfo]::InvariantCulture) } | Sort-Object)
        $sort = @($group.Group.sort_ms | ForEach-Object { [double]::Parse($_, [cultureinfo]::InvariantCulture) } | Sort-Object)
        $lower = [int][math]::Floor(($enumerate.Count - 1) / 2)
        $upper = [int][math]::Ceiling(($enumerate.Count - 1) / 2)
        [pscustomobject]@{
            Count = [int]$group.Group[0].entries
            Method = $group.Name
            Samples = $enumerate.Count
            EnumerationMedianMs = ($enumerate[$lower] + $enumerate[$upper]) / 2
            EnumerationP95Ms = $enumerate[[int][math]::Ceiling($enumerate.Count * .95) - 1]
            EnumerationMaxMs = $enumerate[-1]
            SortMedianMs = ($sort[$lower] + $sort[$upper]) / 2
            SortP95Ms = $sort[[int][math]::Ceiling($sort.Count * .95) - 1]
            SortMaxMs = $sort[-1]
        }
    }
}
