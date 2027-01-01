#requires -Version 7
# 指定したコミットの追跡対象から検証コピーを作る。作業中の WPF リポジトリには書き込まない。
param(
    [string]$WpfRepository = "$PSScriptRoot/../../FastExplorer",
    [string]$WpfUi = "$PSScriptRoot/../../wpfui",
    [switch]$Offline,
    [switch]$PrepareStartup,
    [switch]$FavoritesOnly,
    [string]$Revision = '6dd0b8c2b7ad0cd7ae19fb999ecd5caee72205d7'
)
$ErrorActionPreference='Stop'
$base=(Resolve-Path "$PSScriptRoot/..").Path
$wpf=(Resolve-Path -LiteralPath $WpfRepository).Path
$ui=(Resolve-Path -LiteralPath $WpfUi).Path
$copy=Join-Path $base ('target/wpf-copy-'+[guid]::NewGuid().ToString('N'))
$null=[IO.Directory]::CreateDirectory($copy)
if ($Revision -notmatch '^[0-9a-f]{40}$') {throw 'WPF commit required'}
git -C $wpf archive --format=zip --output="$copy/source.zip" $Revision FastExplorer ContextMenuLibrary Tests/PersistenceRegression Tests/ResidentRegression Directory.Build.props .editorconfig
if ($LASTEXITCODE) {throw 'git archive'}
[IO.Compression.ZipFile]::ExtractToDirectory("$copy/source.zip",$copy)
$project=Join-Path $copy 'FastExplorer/FastExplorer.csproj'
$content=[IO.File]::ReadAllText($project).Replace('..\..\wpfui\',($ui+'\'))
[IO.File]::WriteAllText($project,$content)
$source = if ($Offline) { @('--source',"$HOME/.nuget/packages",'-p:NuGetAudit=false') } else { @() }
if ($FavoritesOnly) {
    # 互換化済みの WPF には旧版向けのパッチを当てない。既存の比較用 DLL も残す。
    if (!(Test-Path -LiteralPath "$copy/FastExplorer/Services/SharedPersistence.cs")) {throw 'WPF with SharedPersistence required'}
    $bin = "$base/target/wpf-favorites"
    dotnet build $project -c Release -o $bin -v:q @source
    if ($LASTEXITCODE) {throw 'WPF build'}
    dotnet build "$base/tests/interop/Peer.csproj" --artifacts-path "$base/target/favorites-peer" "-p:WpfBin=$bin" -c Release -o $bin -v:q @source
    if ($LASTEXITCODE) {throw 'Favorites peer build'}
    Write-Host "WPF $Revision 検証コピー $copy"
    return
}
function Build-PersistenceProbe([string]$target){
    dotnet build "$copy/Tests/PersistenceRegression" -c Release -o $target -v:q @source
    if ($LASTEXITCODE) {throw 'WPF build'}
}
Build-PersistenceProbe "$base/target/interop-before/wpf"
if ($PrepareStartup) {
    # 旧版は保存先を指定できない。検証コピーだけで製品データのルートを環境変数に差し替える。
    # 未設定なら例外にし、通常のプロファイルへフォールバックさせない。
    $originals=@{}
    $before="$base/target/interop-before/wpf-isolated"
    try {
        foreach ($name in @('App.xaml','App.StoreRestart','Program','Data/DbInitializer','Services/FavoriteService',
            'Services/WindowSettingsService','Services/HistoryDiagnostics','ShellContextMenu/FilesContextMenuWrapper')) {
            $file="$copy/FastExplorer/$name.cs"
            $originals[$file]=[IO.File]::ReadAllBytes($file)
            $src=[IO.File]::ReadAllText($file)
            $changed=$src.Replace('Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData)',
                '(Environment.GetEnvironmentVariable("FAST_EXPLORER_BENCH_ROOT") ?? throw new InvalidOperationException("isolated profile required"))')
            if ($src -ceq $changed) { throw "Missing profile guard in $name" }
            [IO.File]::WriteAllText($file,$changed)
        }
        Build-PersistenceProbe $before
        [IO.File]::WriteAllText("$before/.isolated-build",(Get-FileHash -LiteralPath "$before/FastExplorer.dll").Hash)
    } finally {
        foreach($file in $originals.Keys) { [IO.File]::WriteAllBytes($file,$originals[$file]) }
    }
}
$patch=Join-Path $base 'docs/interoperability/wpf.patch'
# git apply は検証コピーだけで実行する。親リポジトリのインデックスは使わない。
$relative=[IO.Path]::GetRelativePath($base,$copy).Replace('\','/')
if ($relative -notmatch '^target/wpf-copy-[a-f0-9]{32}$') {throw 'unexpected directory'}
git -C $base apply --no-index --ignore-space-change --directory=$relative --check $patch
if ($LASTEXITCODE) {throw 'patch check'}
git -C $base apply --no-index --ignore-space-change --directory=$relative $patch
if ($LASTEXITCODE -or !(Test-Path -LiteralPath "$copy/FastExplorer/Services/StandbyLease.cs")) {throw 'patch'}
Build-PersistenceProbe "$base/target/wpf-interop"
dotnet build "$copy/Tests/ResidentRegression" -c Release -o "$base/target/wpf-resident" -v:q @source
if ($LASTEXITCODE) {throw 'WPF resident build'}
Write-Host "WPF 検証コピー $copy"
