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
