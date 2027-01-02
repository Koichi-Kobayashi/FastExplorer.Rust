#requires -Version 7.0
# 監査用の二つのウィンドウだけで、支援技術から見える項目を数える。操作は行わない。
param([Parameter(Mandatory)][string]$EguiExe, [Parameter(Mandatory)][string]$GpuiExe, [Parameter(Mandatory)][string]$Folder)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$root=(New-Item -ItemType Directory -Path (Join-Path $PSScriptRoot "../../../measurements/uia-$([guid]::NewGuid().ToString('N'))")).FullName
Write-Host "測定ログ $root"
$folderPath=(Resolve-Path -LiteralPath $Folder).Path
if (![IO.File]::Exists((Join-Path $folderPath 'sample000001.txt'))) {throw '検証専用の sample000001.txt が必要です'}
$rows=foreach($exe in $EguiExe,$GpuiExe){
    $name=[IO.Path]::GetFileNameWithoutExtension($exe)
    $cfg=New-Item -ItemType Directory -Path (Join-Path $root $name)
    $info=[Diagnostics.ProcessStartInfo]::new((Resolve-Path -LiteralPath $exe).Path)
    $info.UseShellExecute=$false
    $info.ArgumentList.Add($folderPath)
    $info.Environment['FAST_EXPLORER_SETTINGS_DIR']=$cfg.FullName
    $info.Environment['FAST_EXPLORER_GPUI_TEST_TAG_WRITES']='0'
    $null=$info.Environment.Remove('FAST_EXPLORER_BENCHMARK')
    $null=$info.Environment.Remove('FAST_EXPLORER_METRICS')
    $app=[Diagnostics.Process]::Start($info)
    try {
        $sw=[Diagnostics.Stopwatch]::StartNew()
        do {
            $app.Refresh()
            if ($app.HasExited -or $sw.Elapsed.TotalSeconds -gt 20) {throw "起動失敗 $name"}
            [Threading.Thread]::Sleep(50)
        } while (!$app.MainWindowHandle)
        [Threading.Thread]::Sleep(2200)
        $app.Refresh()
        $window=[Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
        if ($window.Current.ProcessId -ne $app.Id -or !$window.Current.Name) {throw '対象のウィンドウを特定できません'}
        foreach($i in 1,2) {
            $items=$window.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.Condition]::TrueCondition)
            $types=@($items | ForEach-Object {$_.Current.ControlType.ProgrammaticName})
            $matchesName=@($items | Where-Object {$_.Current.Name -match 'sample\d{6}'})
            [pscustomobject]@{App=$name;Read=$i;Nodes=$items.Count;FileNodes=$matchesName.Count
                ListOrGrid=@($types | Where-Object { $_ -match '\.(List|Table|DataGrid|Tree)$' }).Count
                Rows=@($types | Where-Object { $_ -match '\.(DataItem|ListItem|TreeItem)$' }).Count}
            [Threading.Thread]::Sleep(800)
        }
    } finally {
        try {
            if (!$app.HasExited -and (!$app.CloseMainWindow() -or !$app.WaitForExit(15000))) {throw "終了失敗 $name"}
        } finally { $app.Dispose() }
    }
}
$rows | Export-Csv -LiteralPath "$root/samples.csv" -NoTypeInformation
$rows
