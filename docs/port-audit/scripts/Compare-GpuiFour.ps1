#requires -Version 7.0
# 4つのReleaseビルドを順番に単独起動する。利用者の設定と測定データを分離する。
param(
    [Parameter(Mandatory)][string]$Binaries,
    [Parameter(Mandatory)][string]$Data,
    [Parameter(Mandatory)][string]$OutDir,
    [string]$Scenarios='100000,20tabs,10000,scroll100000,1000,100,empty,home,1tabs,10tabs,23tabs,50tabs,scroll1000,scroll10000',
    [ValidateRange(1,50)][int]$Repeats=10,
    # 補足試験用。サイズのない初期化窓を除き、タイトルのある本体窓を待つ。
    [switch]$ContentWindow
)
$ErrorActionPreference='Stop'
$root=(New-Item -ItemType Directory -Path $OutDir).FullName
$data=(Resolve-Path $Data).Path
$bins=@{}
foreach($key in 'A','B','C','D') {
    $name=if ($key -in 'A','C') {'FastExplorer.exe'} else {'FastExplorerGpui.exe'}
    $bins[$key]=(Resolve-Path "$Binaries/$key/$name").Path
}
if (($bins.Values | Sort-Object -Unique).Count -ne 4) { throw '4つのビルドを別ディレクトリに配置してください' }
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class AuditGui {
    [DllImport("user32.dll")] public static extern uint GetGuiResources(IntPtr process, uint kind);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out RECT r);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hwnd, out RECT r);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int left,top,right,bottom; }
}
'@
function Read-Probe($path) {
    if (![IO.File]::Exists($path)) {return ''}
    $f=[IO.File]::Open($path,'Open','Read',[IO.FileShare]::ReadWrite)
    try { $sr=[IO.StreamReader]::new($f);try {$sr.ReadToEnd()}finally{$sr.Dispose()} }finally{$f.Dispose()}
}
function Get-Restored($count) {
    $split=$count -in 20,23
    $v=@{Width=1100;Height=650;IsSplitPaneEnabled=$split;TabDisplayMode=1;Theme='Light';LanguageCode='ja-JP';IsNavigationPaneOpen=$false;KeepRunningInBackground=$false}
    foreach($prefix in $(if($split){'LeftPane','RightPane'}else{''})) {
        $n=if(!$split){$count}elseif($prefix -eq 'RightPane'){10}else{$count-10}
        $v[$prefix+'TabPaths']=@("$data\1000")
        $v[$prefix+'TabLocks']=@($prefix -ne 'RightPane')
        $v[$prefix+'TabGroupIds']=@($null)
        for ($i=1;$i -lt $n;$i++) {
            $v[$prefix+'TabPaths']+=@([IO.Directory]::CreateDirectory("$root/tabs/$prefix$i").FullName)
            $v[$prefix+'TabLocks']+=@($false)
            $v[$prefix+'TabGroupIds']+=@($(if($i -lt 3){'1'}else{$null}))
        }
        if($n -gt 2){$v[$prefix+'TabGroups']=@(@{Id='1';Header='Test';IsExpanded=$true;Color='#FF336699'})}
        $v["Selected$($prefix)TabIndex"]=0
    }
    $v
}
function Measure-One($engine,$scenario,$run) {
    $scroll=$scenario.StartsWith('scroll')
    $tabs=$scenario.EndsWith('tabs')
    $bench=$scroll -or $scenario -match '^\d+$'
    $id="$scenario-$engine"
    $profile=[IO.Directory]::CreateDirectory("$root/$id/profile").FullName
    $log="$root/$id/$run.csv"
    $info=[Diagnostics.ProcessStartInfo]::new($bins[$engine])
    $info.UseShellExecute=$false
    foreach($k in 'FAST_EXPLORER_BENCHMARK','FAST_EXPLORER_METRICS','FAST_EXPLORER_UNSYNCED'){$null=$info.Environment.Remove($k)}
    $info.Environment['FAST_EXPLORER_SETTINGS_DIR']=$profile
    $info.Environment['FAST_EXPLORER_GPUI_TEST_TAG_WRITES']='0'
    $info.Environment['FAST_EXPLORER_ERROR_LOG']="$root/$id/errors.txt"
    if($ContentWindow -and !$tabs -and !$bench -and $run -eq 0){
        $size=@{Width=1100;Height=650;Theme='Light';LanguageCode='ja-JP';KeepRunningInBackground=$false}
        [IO.File]::WriteAllText("$profile/window_settings.json",($size|ConvertTo-Json))
        [IO.File]::WriteAllText("$profile/favorites.json",'[]')
    }
    if($tabs){
        $seed=Get-Restored ([int]($scenario -replace 'tabs',''))
        if($run -eq 0) {
            [IO.File]::WriteAllText("$profile/window_settings.json",($seed|ConvertTo-Json -Depth 7))
            [IO.File]::WriteAllText("$profile/favorites.json",'[]')
        }
    }elseif($bench){
        $count=[int]($scenario -replace 'scroll','')
        $info.ArgumentList.Add("$data\$count")
        $info.Environment['FAST_EXPLORER_BENCHMARK']=if($scroll){'interaction'}else{'startup'}
        $info.Environment['FAST_EXPLORER_METRICS']=$log
    }elseif($scenario -eq 'empty'){$info.ArgumentList.Add("$data\0")}
    elseif($scenario -ne 'home'){throw "unknown scenario $scenario"}
    $sw=[Diagnostics.Stopwatch]::StartNew()
    $app=[Diagnostics.Process]::Start($info)
    try {
        $window=$published=$firstRow=$null
        do {
            $app.Refresh()
            if($app.HasExited -or $sw.Elapsed.TotalSeconds -gt 20){throw "起動失敗 $id $run"}
            if(!$window -and $app.MainWindowHandle -ne [IntPtr]::Zero){
                $area=[AuditGui+RECT]::new()
                if(!$ContentWindow -or ($app.MainWindowTitle -like '*Fast Explorer*' -and
                    [AuditGui]::GetClientRect($app.MainWindowHandle,[ref]$area) -and
                    $area.right -gt 0 -and $area.bottom -gt 0)){
                    $window=$sw.Elapsed.TotalMilliseconds
                }
            }
            if($bench -and !$scroll -and !$published) {
                $line=[regex]::Match((Read-Probe $log),'(?m)^list_published,[^\r\n]+\r?\n')
                if($line.Success){
                    $published=$sw.Elapsed.TotalMilliseconds
                    $cols=$line.Value.Trim().Split(',')
                    if($cols.Length -ne 10 -or [int]$cols[3] -ne $count -or [int]$cols[9] -le [int]$cols[8]){throw "一覧件数 $id"}
                }
            }
            if($window -and (!$bench -or $scroll -or $published)){break}
            [Threading.Thread]::Sleep(3)
        }while($true)
        if($scroll) {
            if(!$app.WaitForExit(52000) -or $app.ExitCode){throw "操作失敗 $id"}
            $rows=@(Get-Content -LiteralPath $log | Where-Object {$_ -match '^(tab|scroll),'}|ConvertFrom-Csv -Header Phase,Render,Interval,Rows,Items,Start)
            if(@($rows|Where-Object Phase -eq tab).Count -ne 24 -or @($rows|Where-Object Phase -eq scroll).Count -ne 180 -or
                @($rows|Where-Object {[int]$_.Items -ne $count -or [int]$_.Rows -lt 1 -or [double]$_.Interval -le 0}).Count){throw "操作結果不一致 $id"}
            if($run -gt 0) {
                $rows | Select-Object @{n='Engine';e={$engine}},@{n='Run';e={$run}},Phase,Render,Interval,Rows,Items,Start |
                    Export-Csv "$root/frames.csv" -NoTypeInformation -Append
            }
            return
        }
        $delay=if($scenario -eq '20tabs'){2000}elseif($scenario -eq '100000'){1000}else{300}
        $deadline=$sw.Elapsed.TotalMilliseconds+$delay
        if($tabs){
            do {
                $app.Refresh()
                if ($app.HasExited) {throw "終了 $id"}
                if ($app.MainWindowTitle -like '*Fast Explorer*') {
                    try {
                        $element=[Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
                        $items=$element.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.Condition]::TrueCondition)
                        foreach($item in $items){
                            if($item.Current.Name -like '*sample000001.txt*'){$firstRow=$sw.Elapsed.TotalMilliseconds;break}
                        }
                    }catch [Windows.Automation.ElementNotAvailableException]{}
                }
                if(!$firstRow){[Threading.Thread]::Sleep(15)}
            }while(!$firstRow -and $sw.Elapsed.TotalSeconds -lt 6)
            if(!$firstRow){throw "UIAで行を確認できません $id"}
        }
        [Threading.Thread]::Sleep([int][Math]::Max(0.0,($deadline-$sw.Elapsed.TotalMilliseconds)))
        $app.Refresh()
        $rect=[AuditGui+RECT]::new()
        $null=[AuditGui]::GetWindowRect($app.MainWindowHandle,[ref]$rect)
        $client=[AuditGui+RECT]::new()
        $null=[AuditGui]::GetClientRect($app.MainWindowHandle,[ref]$client)
        $result=[ordered]@{
            Engine=$engine;Scenario=$scenario;Run=$run;WindowMs=$window;PublishedMs=$published;RowViaUiaMs=$firstRow
            SampleMs=$sw.Elapsed.TotalMilliseconds;WorkingMiB=$app.WorkingSet64/1MB;PrivateMiB=$app.PrivateMemorySize64/1MB
            PeakMiB=$app.PeakWorkingSet64/1MB;CpuMs=$app.TotalProcessorTime.TotalMilliseconds
            Handles=$app.HandleCount;Threads=$app.Threads.Count;Dpi=[AuditGui]::GetDpiForWindow($app.MainWindowHandle)
            Width=$rect.right-$rect.left;Height=$rect.bottom-$rect.top
            ClientWidth=$client.right;ClientHeight=$client.bottom
            GDI=[AuditGui]::GetGuiResources($app.Handle,0);USER=[AuditGui]::GetGuiResources($app.Handle,1)
            ExeBytes=[IO.FileInfo]::new($bins[$engine]).Length;InternalMs=$null;EnumMs=$null;SortMs=$null;Rows=$null;ChildWSMiB=$null;ChildCpuMs=$null
        }
        if($bench) {
            $result.InternalMs=[double]$cols[4];$result.EnumMs=[double]$cols[5];$result.SortMs=[double]$cols[6]
            $result.Rows=[int]$cols[9]-[int]$cols[8]
            if((Read-Probe $log) -match '(?m)^icon_worker,(\d+)'){
                try {
                    $child=[Diagnostics.Process]::GetProcessById([int]$Matches[1])
                    try {
                        if($child.Path -eq $bins[$engine] -and $child.StartTime -ge $app.StartTime){
                            $result.ChildWSMiB=$child.WorkingSet64/1MB;$result.ChildCpuMs=$child.TotalProcessorTime.TotalMilliseconds
                        }
                    }finally{$child.Dispose()}
                }catch [ArgumentException]{}
            }
        }
    }catch{
        Write-Host "計測失敗 $id $_"
        throw
    }finally{
        try {
            for($attempt=0;$attempt -lt 3 -and !$app.HasExited;$attempt++) {
                $app.Refresh()
                if($app.MainWindowTitle -like '*Fast Explorer*'){$null=$app.CloseMainWindow()}
                if($app.WaitForExit(1000)){break}
            }
            if(!$app.WaitForExit(15000) -or $app.ExitCode){throw "正常終了失敗 $id $run"}
        }finally{$app.Dispose()}
    }
    if($tabs){
        $json=if($engine -in 'A','C'){'window_settings.json'}else{'gpui-session-v1.json'}
        $saved=Get-Content "$profile/$json" -Raw|ConvertFrom-Json -AsHashtable
        if($saved.IsSplitPaneEnabled -ne $seed.IsSplitPaneEnabled){throw "分割不一致 $id"}
        foreach($k in $seed.Keys|Where-Object {$_ -match 'TabPaths$'}) {
            $prefix=$k -replace 'TabPaths$',''
            $ids=$saved[$prefix+'TabGroupIds']
            $groups=$saved[$prefix+'TabGroups']
            if(($saved[$k] -join '|') -ne ($seed[$k] -join '|') -or
              ($saved[$prefix+'TabLocks'] -join '|') -ne ($seed[$prefix+'TabLocks'] -join '|') -or
              $saved["Selected$($prefix)TabIndex"] -ne 0 -or
              ($seed[$k].Count -gt 2 -and ($groups.Count -ne 1 -or !$groups[0].IsExpanded -or $ids[1] -ne $groups[0].Id -or $ids[1] -ne $ids[2]))){throw "保存結果不一致 $id $k"}
        }
    }
    if($run -gt 0){[pscustomobject]$result|Export-Csv "$root/samples.csv" -NoTypeInformation -Append}
}
foreach($scenario in $Scenarios.Split(',')) {
    foreach($i in 0..$Repeats) {
        foreach($engine in @('ABCD','BADC','CDAB','DCBA')[$i%4].ToCharArray()){
            Measure-One ([string]$engine) $scenario $i
        }
    }
    Write-Host "$scenario 完了"
}
