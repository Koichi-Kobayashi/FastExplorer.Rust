#requires -Version 7.0
# 実際の UI Automation からテスト用の分割窓だけを操作する。キー送信は行わない。
param([Parameter(Mandatory)][string]$GpuiExe, [switch]$TagPane)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

function Wait-ForResult([scriptblock]$Check, [string]$Message) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        if ($app.HasExited) { throw "検証窓が終了しました ($($app.ExitCode))" }
        if (& $Check) { return }
        [Threading.Thread]::Sleep(75)
    } while ($timer.Elapsed.TotalSeconds -lt 12)
    throw $Message
}

function Get-ListItems($List) {
    $List.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::ListItem))
}

function Get-Selection($List) {
    $List.GetCurrentPattern([Windows.Automation.SelectionPattern]::Pattern)
}

function Get-RowPattern($Row) {
    $Row.GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern)
}

$exe = (Resolve-Path -LiteralPath $GpuiExe).Path
$root = (New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) "FastExplorer-UIA-$([guid]::NewGuid())")).FullName
$app = $null
try {
    $left = (New-Item -ItemType Directory -Path "$root/left").FullName
    $right = (New-Item -ItemType Directory -Path "$root/right").FullName
    $cfg = (New-Item -ItemType Directory -Path "$root/settings").FullName
    foreach ($i in 1..160) {
        [IO.File]::WriteAllText((Join-Path $left ('sample{0:D6}.txt' -f $i)), '')
    }
    $null = New-Item -ItemType Directory -Path "$right/資料😀"
    $target = Join-Path $right '資料😀'
    $location = if ($TagPane) { 'tag:品質' } else { $right }
    $expected = if ($TagPane) { $target } else { '資料😀' }
    @{
        LanguageCode = 'ja-JP'
        IsSplitPaneEnabled = $true
        LeftPaneTabPaths = @($left)
        RightPaneTabPaths = @($location)
        Tags = @{ '品質' = @($target) }
        Width = 1280
        Height = 720
    } | ConvertTo-Json | Set-Content -LiteralPath "$cfg/gpui-session-v1.json" -Encoding utf8NoBOM
    $info = [Diagnostics.ProcessStartInfo]::new($exe)
    $info.UseShellExecute = $false
    $info.Environment['FAST_EXPLORER_SETTINGS_DIR'] = $cfg
    $info.Environment['FAST_EXPLORER_GPUI_TEST_TAG_WRITES'] = '0'
    $null = $info.Environment.Remove('FAST_EXPLORER_BENCHMARK')
    $null = $info.Environment.Remove('FAST_EXPLORER_METRICS')
    $app = [Diagnostics.Process]::Start($info)
    Wait-ForResult { $app.Refresh(); $app.MainWindowHandle -ne [IntPtr]::Zero } '起動失敗'
    $window = [Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
    if ($window.Current.ProcessId -ne $app.Id) { throw '検証対象が異なります' }
    $findList = {
        param($Id)
        $window.FindFirst([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.PropertyCondition]::new(
            [Windows.Automation.AutomationElement]::AutomationIdProperty, "FileList.$Id"))
    }
    Wait-ForResult { (& $findList Left) -and (& $findList Right) } '左右の一覧が公開されていません'
    $a = & $findList Left
    $b = & $findList Right
    Wait-ForResult { @(Get-ListItems $a).Count -ge 3 -and @(Get-ListItems $b).Count -eq 1 } '行を取得できません'
    $rows = @(Get-ListItems $a)
    $other = @(Get-ListItems $b)[0]
    if ($rows.Count -ge 160 -or $rows[0].Current.Name -ne 'sample000001.txt' -or $other.Current.Name -ne $expected) {
        throw "仮想化または名前が不正です $($rows.Count) $($rows[0].Current.Name) $($other.Current.Name)"
    }
    if ($a.Current.ControlType -ne [Windows.Automation.ControlType]::List -or !(Get-Selection $a).Current.CanSelectMultiple) {
        throw '複数選択の一覧として取得できません'
    }
    if ($rows[2].GetCurrentPropertyValue([Windows.Automation.AutomationElement]::PositionInSetProperty) -ne 3 -or
        $rows[2].GetCurrentPropertyValue([Windows.Automation.AutomationElement]::SizeOfSetProperty) -ne 160) {
        throw '表示中の行と全体件数の対応が不正です'
    }
    $cells = $rows[0].FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    if (!($cells | Where-Object { $_.Current.Name -match '^サイズ\s+0 KB' })) { throw 'サイズ列を読み取れません' }
    $one = Get-RowPattern $rows[0]
    $two = Get-RowPattern $rows[1]
    $one.Select()
    Wait-ForResult { $one.Current.IsSelected } '選択できません'
    $two.AddToSelection()
    Wait-ForResult { (Get-Selection $a).Current.GetSelection().Count -eq 2 } '複数選択できません'
    $one.RemoveFromSelection()
    Wait-ForResult { !$one.Current.IsSelected -and $two.Current.IsSelected } '一部の選択を解除できません'
    $rows[2].SetFocus()
    Wait-ForResult { $rows[2].Current.HasKeyboardFocus -and $two.Current.IsSelected } 'フォーカスと選択を区別できません'
    (Get-RowPattern $other).Select()
    Wait-ForResult { $other.Current.HasKeyboardFocus -and (Get-RowPattern $other).Current.IsSelected -and $two.Current.IsSelected } '左右の選択が独立していません'
    $header = $a.FindFirst([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::AutomationIdProperty, 'Column.Name'))
    if (!$header -or $header.Current.Name -notmatch '昇順') { throw '名前列の昇順を取得できません' }
    foreach ($order in @('降順','昇順')) {
        $first = if ($order -eq '降順') { 'sample000160.txt' } else { 'sample000001.txt' }
        $header.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
        Wait-ForResult {
            $items = @(Get-ListItems $a)
            $header.Current.Name -match $order -and $items.Count -gt 0 -and $items[0].Current.Name -eq $first
        } "名前列での並べ替え失敗 ($order)"
        if (!(Get-RowPattern $other).Current.IsSelected) { throw '別ペインの選択が消えました' }
    }
    "合格  左 $($rows.Count)/160 行  右 1/1 行  セル・複数選択・解除・フォーカス・ペイン切替・降順と昇順"
} finally {
    if ($app) {
        try {
            if (!$app.HasExited -and (!$app.CloseMainWindow() -or !$app.WaitForExit(15000))) { throw '検証窓の終了失敗' }
        } finally { $app.Dispose() }
    }
    # この実行で新規作成した一時ディレクトリに限る。
    if ((Split-Path $root -Parent) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and
        (Split-Path $root -Leaf) -match '^FastExplorer-UIA-[a-f0-9-]{36}$') {
        Remove-Item -LiteralPath $root -Recurse -Force
    }
}
