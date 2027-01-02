#requires -Version 7.0
# Compare-GpuiFour が作成した 20tabs の複製だけを使用する。2つの保存領域を混ぜない。
param([Parameter(Mandatory)][string]$Binaries,[Parameter(Mandatory)][string]$RunDir,
      [Parameter(Mandatory)][string]$OutDir)
$ErrorActionPreference='Stop'
$root=(New-Item -ItemType Directory -Path $OutDir).FullName
function Test-Saved($file,$initial) {
    $saved=Get-Content -LiteralPath $file -Raw -Encoding utf8|ConvertFrom-Json -AsHashtable
    if(!$saved.IsSplitPaneEnabled){throw '分割の消失'}
    foreach($pane in 'LeftPane','RightPane') {
        foreach($k in @( ($pane+'TabPaths'), ($pane+'TabLocks'), ('Selected'+$pane+'TabIndex') )) {
            if(($saved[$k] -join '|') -ne ($initial[$k] -join '|')){throw "復元失敗 $k"}
        }
        $ids=$saved[$pane+'TabGroupIds']
        $groups=$saved[$pane+'TabGroups']
        if($groups.Count -ne 1 -or !$groups[0].IsExpanded -or $ids[1] -ne $groups[0].Id -or $ids[1] -ne $ids[2]){throw 'グループ不一致'}
    }
}
foreach($order in 'CDC','DCD') {
    $profile=(New-Item -ItemType Directory -Path "$root/$order").FullName
    $shared="$profile/window_settings.json"
    $separate="$profile/gpui-session-v1.json"
    $initial=Get-Content -LiteralPath "$RunDir/20tabs-D/profile/window_settings.json" -Raw|ConvertFrom-Json -AsHashtable
    $initial.KeepRunningInBackground=$true
    $initial | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath $shared -Encoding utf8NoBOM
    [IO.File]::WriteAllText("$profile/favorites.json",'[]')
    foreach($key in $order.ToCharArray()) {
        $gp=[string]$key -eq 'D'
        $exe=if($gp){'FastExplorerGpui.exe'}else{'FastExplorer.exe'}
        $other=if($gp){$shared}else{$separate}
        $prior=if(Test-Path -LiteralPath $other){(Get-FileHash -LiteralPath $other).Hash}
        if($gp){$favorites=(Get-FileHash "$profile/favorites.json").Hash}
        $info=[Diagnostics.ProcessStartInfo]::new((Resolve-Path "$Binaries/$key/$exe").Path)
        $info.UseShellExecute=$false
        $info.Environment['FAST_EXPLORER_SETTINGS_DIR']=$profile
        $info.Environment['FAST_EXPLORER_GPUI_TEST_TAG_WRITES']='0'
        foreach($k in 'FAST_EXPLORER_BENCHMARK','FAST_EXPLORER_METRICS','FAST_EXPLORER_UNSYNCED'){$null=$info.Environment.Remove($k)}
        $app=[Diagnostics.Process]::Start($info)
        try {
            Start-Sleep -Seconds 3
            $app.Refresh()
            if($app.HasExited -or $app.MainWindowTitle -notlike '*Fast Explorer*'){throw "表示失敗 $order $key"}
        } finally {
            try {
                if(!$app.HasExited){$null=$app.CloseMainWindow()}
                if(!$app.WaitForExit(15000) -or $app.ExitCode){throw "終了失敗 $order $key"}
            } finally {$app.Dispose()}
        }
        $after=if(Test-Path -LiteralPath $other){(Get-FileHash -LiteralPath $other).Hash}
        if ($after -ne $prior){throw "別UIの設定を変更しました $order $key"}
        if ($gp -and $favorites -ne (Get-FileHash "$profile/favorites.json").Hash){throw '共有のお気に入りを変更しました'}
        # 常駐の設定は共有原本で検証する。GPUI は独自ファイルに常駐設定を作らない。
        if ((Get-Content -Raw -LiteralPath $shared|ConvertFrom-Json).KeepRunningInBackground -ne $true){throw '旧設定の消失'}
        Test-Saved $(if($gp){$separate}else{$shared}) $initial
        Write-Host "PASS $order $key"
    }
}
