#requires -Version 7.0
# 1,000 件の列見出しの Invoke から、反対端の項目を UIA が取得するまで。
# 先頭と末尾が列ごとに違うようにして、前の並びで判定を通さない。
param([Parameter(Mandatory)][string]$Binaries, [Parameter(Mandatory)][string]$OutDir,
      [switch]$ReverseOrder)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
$root=(New-Item -ItemType Directory -Path $OutDir).FullName
$data=(New-Item -ItemType Directory -Path "$root/files").FullName
function Get-TestName($index) { 'sort{0:D4}.txt' -f $index }
for ($i=0;$i -lt 1000;$i++) {
    $path=Join-Path $data (Get-TestName $i)
    [IO.File]::WriteAllBytes($path,[byte[]]::new((($i+333)%1000)+1))
    [IO.File]::SetLastWriteTimeUtc($path,[datetime]::UnixEpoch.AddYears(50).AddMinutes(($i+667)%1000))
}
function Find-One($prop,$value) {
    $window.FindFirst([Windows.Automation.TreeScope]::Descendants,
        [Windows.Automation.PropertyCondition]::new($prop,$value))
}
function Get-Edge($col,$last) {
    $sw=[Diagnostics.Stopwatch]::StartNew()
    do {
        if($app.HasExited){throw "異常終了 $key"}
        foreach ($index in $edges[$col]) {
            if ($index -ne $last -and (Find-One ([Windows.Automation.AutomationElement]::NameProperty) (Get-TestName $index))) {
                return $index
            }
        }
        [Threading.Thread]::Sleep(4)
    } while ($sw.ElapsedMilliseconds -lt 5000)
    throw "先頭の切り替わりを確認できません $key $col $last"
}
$edges=@{Name=@(0,999); Size=@(667,666); Modified=@(333,332)}
$order=@('B','A','C','D')
if($ReverseOrder){[array]::Reverse($order)}
foreach($key in $order) {
    $gp=$key -in 'B','D'
    $exe=if($gp){'FastExplorerGpui.exe'}else{'FastExplorer.exe'}
    $info=[Diagnostics.ProcessStartInfo]::new((Resolve-Path "$Binaries/$key/$exe").Path)
    $info.UseShellExecute=$false
    $info.Environment['FAST_EXPLORER_SETTINGS_DIR']=(New-Item -ItemType Directory -Path "$root/$key").FullName
    $info.Environment['FAST_EXPLORER_GPUI_TEST_TAG_WRITES']='0'
    foreach($k in 'FAST_EXPLORER_BENCHMARK','FAST_EXPLORER_METRICS','FAST_EXPLORER_UNSYNCED'){$null=$info.Environment.Remove($k)}
    $info.ArgumentList.Add($data)
    $app=[Diagnostics.Process]::Start($info)
    try {
        $timer=[Diagnostics.Stopwatch]::StartNew()
        do {
            Start-Sleep -Milliseconds 50
            $app.Refresh()
            if($app.HasExited -or $timer.ElapsedMilliseconds -gt 12000){throw "起動失敗 $key"}
        } while($app.MainWindowTitle -notlike '*Fast Explorer*')
        $window=[Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
        $last=Get-Edge Name -1
        foreach($col in 'Name','Size','Modified') {
            $id=if($gp){"Column.$col"}else{"column-key/"+$col.ToLowerInvariant()}
            for ($i=0;$i -le 10;$i++) {
                $header=Find-One ([Windows.Automation.AutomationElement]::AutomationIdProperty) $id
                if(!$header){throw "列なし $id"}
                $invoke=$header.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
                $sw=[Diagnostics.Stopwatch]::StartNew()
                $invoke.Invoke()
                $last=Get-Edge $col $last
                $ms=$sw.Elapsed.TotalMilliseconds
                if($i -gt 0){
                    [pscustomobject]@{Engine=$key;Column=$col;Run=$i;Direction=$(if($last -eq $edges[$col][0]){'Asc'}else{'Desc'});Ms=$ms} |
                        Export-Csv "$root/sort.csv" -NoTypeInformation -Append
                }
                Start-Sleep -Milliseconds 100
            }
        }
    } finally {
        try {
            if(!$app.HasExited){$null=$app.CloseMainWindow()}
            if(!$app.WaitForExit(15000) -or $app.ExitCode){throw "終了失敗 $key"}
        } finally {$app.Dispose()}
    }
}
