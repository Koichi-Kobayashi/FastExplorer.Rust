# PowerShell 7。初回は -Case Light / Dark。再起動は出力された -Id を必ず指定。
param(
 [ValidateSet('Light','Dark')][string]$Case='Light',
 [ValidatePattern('^[a-f0-9]{10}$')][string]$Id,
 [ValidateSet('ja-JP','de-DE')][string]$Language='ja-JP',
 [switch]$Cross,[switch]$Inspect
)
$ErrorActionPreference='Stop'
$repo=(Get-Item "$PSScriptRoot\..\..\..").FullName
$new=[string]::IsNullOrEmpty($Id)
if ($new) {$Id=[guid]::NewGuid().ToString('N').Substring(0,10)}
$root=Join-Path $repo "measurements\audit-$Id"
$folder=Join-Path $env:PUBLIC "FE-Audit-$Id"
if ($new) {
 if ($Inspect -or $Cross -or (Test-Path $folder) -or (Test-Path $root)) {throw '新規作成時の引数またはパスを確認してください'}
 New-Item -ItemType Directory $root,$folder | Out-Null
 New-Item -ItemType Directory "$folder\Alpha","$folder\Beta" | Out-Null
 foreach ($n in @('Sample2.txt','Sample10.txt','品質.txt','Sample.tar.gz.txt','📄.txt','.example','Alpha\Sample2.txt','Beta\Sample2.txt')) {
  [IO.File]::WriteAllText("$folder\$n","Synthetic $n")
 }
 Compress-Archive -LiteralPath "$folder\品質.txt" -DestinationPath "$folder\Archive.zip"
 $s=[ordered]@{Width=1024;Height=640;Top=32;Left=20;State=0;LanguageCode=$Language;Theme=$Case
 IsNavigationPaneOpen=$false;KeepRunningInBackground=$false;IsNetworkPlacesWidgetEnabled=$false;IsRecentFilesWidgetEnabled=$false
 IsQuickAccessWidgetEnabled=$false;IsCommandBarVisible=$true;IsSplitPaneEnabled=($Case -eq 'Dark')
 TabDisplayMode=[int]($Case -eq 'Dark');FutureProbe=@{keep=42}
 DetailsColumns=@(@{Id='Name';Width=290;DisplayIndex=0;IsVisible=$true},@{Id='Size';Width=100;DisplayIndex=1;IsVisible=$true},@{Id='Extension';Width=96;DisplayIndex=2;IsVisible=$true},@{Id='LastModified';Width=165;DisplayIndex=3;IsVisible=$true},@{Id='TagsText';Width=110;DisplayIndex=4;IsVisible=$true})}
 foreach($k in @('','LeftPane','RightPane')){
  $dir=if($k -eq 'RightPane'){'Beta'}else{'Alpha'}
  $s["${k}TabPaths"]=@($folder,"$folder\$dir",'tag:品質','')
  $s["${k}TabLocks"]=@($false,$true,$false,$false)
  $s["${k}TabGroupIds"]=@('A','A',$null,$null)
  $s["${k}TabGroups"]=@(@{Id='A';Header='監査';Color='#FF1E90FF';IsExpanded=$true})
  $s["Selected${k}TabIndex"]=[int]($k -eq 'RightPane')
 }
 foreach ($name in @('Rust','WPF')) {
  $p=(New-Item -ItemType Directory "$root\$name").FullName
  ConvertTo-Json -InputObject $s -Depth 9 | Set-Content -Encoding utf8 "$p\window_settings.json"
  ConvertTo-Json -InputObject @(@{Path="$folder\Alpha";Name='Alpha';IsPinned=$true}) | Set-Content -Encoding utf8 "$p\favorites.json"
 }
}
"Id=$Id"
foreach ($name in @('Rust','WPF')){
 $p=Join-Path $root $name
 $file=Join-Path $p 'window_settings.json'
 if(!(Test-Path -LiteralPath $file) -or !(Test-Path -LiteralPath "$folder\品質.txt")){throw '監査プロファイルがありません'}
 $v=Get-Content -LiteralPath $file -Raw -Encoding utf8 | ConvertFrom-Json
 if (($v.TabPaths -notcontains $folder -and $v.LeftPaneTabPaths -notcontains $folder) -or
     (@($v.TabPaths)+@($v.LeftPaneTabPaths)+@($v.RightPaneTabPaths) | Where-Object {$_ -and $_ -notin @($folder,"$folder\Alpha","$folder\Beta",'tag:品質')})){throw '監査セッションを確認してください'}
 if ($Inspect) {
  "$name theme=$($v.Theme) tabs=$($v.TabDisplayMode) split=$($v.IsSplitPaneEnabled) unknown=$($v.FutureProbe.keep) favorites=$(@(Get-Content -LiteralPath "$p\favorites.json" -Raw |ConvertFrom-Json).Count)"
  foreach($k in @('','LeftPane','RightPane')){
   $paths=$v."${k}TabPaths"
   "$k count=$($paths.Count) group=$($v."${k}TabGroups".Count) tag=$($paths -contains 'tag:品質') lock=$($v."${k}TabLocks" -join ',') selected=$($v."Selected${k}TabIndex")"
  }
  continue
 }
 $engine=if($Cross){if($name -eq 'Rust'){'WPF'}else{'Rust'}}else{$name}
 $exe=if($engine -eq 'Rust'){"$repo\target\release\FastExplorer.exe"}else{"$repo\..\FastExplorer\FastExplorer\bin\Release\net10.0-windows10.0.22621.0\FastExplorer.exe"}
 $si=[Diagnostics.ProcessStartInfo]::new((Get-Item $exe).FullName)
 $si.UseShellExecute=$false
 $si.WorkingDirectory=$folder
 $si.Environment['FAST_EXPLORER_SETTINGS_DIR']=$p
 foreach ($v in @('--fast-launch-v1',$engine,[guid]::NewGuid().ToString('N'),'NewWindow')){$si.ArgumentList.Add($v)}
 $proc=[Diagnostics.Process]::Start($si)
 "$engine profile=$name pid=$($proc.Id)"
}
