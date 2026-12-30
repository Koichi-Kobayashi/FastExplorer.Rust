# 製品・テストソースは編集しない。現行 WPF Release の DLL を独立した作業先に置く。
$ErrorActionPreference='Stop'
$base=(Get-Item "$PSScriptRoot/../../..").FullName
$wpf=(Get-Item "$base/../FastExplorer/FastExplorer/bin/Release/net10.0-windows10.0.22621.0").FullName
$ver=(Get-Item "$wpf/FastExplorer.dll").VersionInfo.ProductVersion
if(!$ver.EndsWith((git -C "$base/../FastExplorer" rev-parse HEAD))) {throw 'WPF の出力が HEAD と異なります'}
$work=(New-Item -ItemType Directory -Path "$base/measurements/audit-peer-$([guid]::NewGuid().ToString('N'))").FullName
$bin=(New-Item -ItemType Directory -Path "$work/bin").FullName
Get-ChildItem -LiteralPath $wpf -File | Where-Object { $_.Extension -in '.dll','.json' } | Copy-Item -Destination $bin
if(Test-Path "$wpf/runtimes"){ Copy-Item -LiteralPath "$wpf/runtimes" -Destination $bin -Recurse }
dotnet build "$base/tests/interop/Peer.csproj" --artifacts-path "$work/out" -c Release -o $bin "-p:WpfBin=$wpf" --nologo -v:q
if ($LASTEXITCODE){throw 'peer build'}
$rust=cargo test --locked --no-run --bin FastExplorer --message-format=json |ForEach-Object {ConvertFrom-Json -InputObject $_ -AsHashtable} | Where-Object {$_.target.name -eq 'FastExplorer' -and $_.profile.test -and $_.executable} |Select-Object -ExpandProperty executable -First 1
if(!$rust){throw 'test binary'}
function New-Probe([string]$case){
 $script:place=(New-Item -ItemType Directory -Path "$work/$case").FullName
 [IO.File]::WriteAllText("$place/.interop-test",$case)
 [IO.File]::WriteAllText("$place/window_settings.json",'{}')
}
function Start-Probe($engine,$verb) {
 $rustCase=$engine -eq 'Rust'
 $exe=if($rustCase){$rust}else{'dotnet'}
 $si=[Diagnostics.ProcessStartInfo]::new($exe)
 $si.UseShellExecute=$false
 $si.WorkingDirectory=$place
 $si.Environment['FAST_EXPLORER_SETTINGS_DIR']=$place
 $si.Environment['FAST_INTEROP_CASE']=$verb
 $argsList=if($rustCase){'--ignored','--exact','interop::tests::peer'}else{'exec','--runtimeconfig',"$bin/FastExplorer.runtimeconfig.json",'--depsfile',"$bin/FastExplorer.deps.json","$bin/Peer.dll",$verb}
 foreach($a in $argsList){$si.ArgumentList.Add($a)}
 return [Diagnostics.Process]::Start($si)
}
function Complete-Probe($proc,$verb,$expected=0){
 if(!$proc.WaitForExit(60000) -or $proc.ExitCode -ne $expected){throw "Failed $verb"}
 Write-Output "PASS $verb"
}
function Invoke-Probe($engine,$verb){Complete-Probe (Start-Probe $engine $verb) "$engine $verb"}
"Release $ver"
New-Probe forward
Invoke-Probe WPF create
Invoke-Probe Rust from-csharp
Invoke-Probe WPF verify
Invoke-Probe WPF schema
$ddl=[IO.File]::ReadAllText("$place/schema.txt")
New-Probe reverse
Invoke-Probe Rust create
Invoke-Probe WPF reverse
Invoke-Probe Rust check
Invoke-Probe WPF schema
if($ddl -cne [IO.File]::ReadAllText("$place/schema.txt")){throw 'DDL'}
'PASS DDL'
New-Probe queue
Invoke-Probe WPF queue
New-Probe race
$a=Start-Probe WPF race
$b=Start-Probe Rust race
Complete-Probe $a 'WPF race'
Complete-Probe $b 'Rust race'
Invoke-Probe WPF race-check
foreach($case in 'block','abandon','WPF','Rust'){
 New-Probe $case
 $owner=if($case -eq 'Rust'){'Rust'}else{'WPF'}
 $peer=if($owner -eq 'Rust'){'WPF'}else{'Rust'}
 $verb=if($case -in 'block','abandon'){$case}else{'claim'}
 $p=Start-Probe $owner $verb
 $sw=[Diagnostics.Stopwatch]::StartNew()
 while(!(Test-Path "$place/holding")){if($sw.Elapsed.TotalSeconds -gt 10){throw 'holding'};Start-Sleep -Milliseconds 15}
 if($case -eq 'block'){Invoke-Probe Rust blocked;Complete-Probe $p 'WPF block'}
 elseif($case -eq 'abandon'){Invoke-Probe Rust recover;Complete-Probe $p 'WPF abandon' 42;Invoke-Probe WPF recovered}
 else{Invoke-Probe $peer deny;Invoke-Probe $peer ready;Complete-Probe $p "$owner claim"}
}
