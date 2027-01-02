#requires -Version 7.0
<#
.SYNOPSIS
    egui 版と GPUI 検証版のウォーム起動を同じフォルダーで比較します。
.EXAMPLE
    ./scripts/Compare-Gpui.ps1 -Folder 'C:\Test\100000' -Repeats 5
.NOTES
    計測対応の Release ビルドが必要です。各版で予備起動を1回行い、測定順を交互に入れ替えます。
    毎回空のプロファイルで起動し、測定対象だけが自動終了します。測定中は操作しないでください。
    PublishedMs は起動要求から一覧の行生成ログ検出まで。画面への提示・入力応答は含みません。
    Rows は初回に生成した行の数です。WindowMs はウィンドウハンドル検出までの参考値です。
    メモリと累積 CPU 時間は一覧ログとハンドルの両方を検出した1秒後に採取します。
    本体とアイコン用子プロセスは別指標です。描画方式以外の機能差も結果に含まれます。
    measurements 以下に各回のログ、samples.csv と summary.csv を保存します。
#>
param(
    [Parameter(Mandatory)][string]$Folder,
    [ValidateRange(1,100)][int]$Repeats = 5,
    [ValidateSet('egui','GPUI')][string]$First = 'egui',
    [ValidateNotNullOrEmpty()][string]$EguiExe = "$PSScriptRoot\..\target\release\FastExplorer.exe",
    [ValidateNotNullOrEmpty()][string]$GpuiExe = "$PSScriptRoot\..\target\release\FastExplorerGpui.exe"
)

& "$PSScriptRoot\Measure-Rust.ps1" -Folder $Folder -Repeats $Repeats -First $First -EguiExe $EguiExe -GpuiExe $GpuiExe
