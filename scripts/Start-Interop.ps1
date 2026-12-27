#requires -Version 7
# 開発用。利用者のプロファイル、スタートアップ登録、MSIX 構成には触れない。
param(
    [Parameter(Mandatory)][string]$ProfilePath,
    [ValidateSet('WPF','Rust')][string]$Implementation,
    [switch]$NewWindow,
    [string]$Folder
)
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath $ProfilePath).Path
if (!(Test-Path -LiteralPath (Join-Path $root '.interop-test') -PathType Leaf)) { throw '隔離した検証プロファイルを指定してください' }
if (!$Implementation) {
    $file=Join-Path $root 'launch.json'
    $Implementation=if (Test-Path -LiteralPath $file) {
        (Get-Content -Raw -Encoding utf8 -LiteralPath $file | ConvertFrom-Json).DefaultImplementation
    } else { 'WPF' }
}
if ($Implementation -cnotin @('Rust','WPF')) {throw '実装の名前が不正です'}
$dir=if ($Implementation -ceq 'Rust') {'release'}else{'wpf-interop'}
$exe=(Resolve-Path -LiteralPath "$PSScriptRoot/../target/$dir/FastExplorer.exe").Path
$info=[Diagnostics.ProcessStartInfo]::new($exe)
$info.UseShellExecute=$false
$info.Environment['FAST_EXPLORER_SETTINGS_DIR']=$root
$info.Environment.Remove('FAST_EXPLORER_METRICS') | Out-Null
$info.Environment.Remove('FAST_EXPLORER_BENCHMARK') | Out-Null
$kind=if ($NewWindow) {'NewWindow'} else {'Open'}
$id=[guid]::NewGuid().ToString('N')
foreach ($part in @('--fast-launch-v1',$Implementation,$id,$kind)) {$info.ArgumentList.Add($part)}
if ($Folder){$info.ArgumentList.Add((Resolve-Path -LiteralPath $Folder).Path)}
$app=[Diagnostics.Process]::Start($info)
[pscustomobject]@{RequestId=$id;Implementation=$Implementation;StartedProcessId=$app.Id}
