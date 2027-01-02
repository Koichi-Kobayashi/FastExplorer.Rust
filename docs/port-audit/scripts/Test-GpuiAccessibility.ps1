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

function Find-Control($Parent, [string]$Id) {
    $Parent.FindFirst([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::AutomationIdProperty, $Id))
}

function Get-Tabs($Strip) {
    $Strip.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::TabItem))
}

function Invoke-Control($Control) {
    $Control.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}

function Find-Named($Parent, [string]$Name) {
    $Parent.FindFirst([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::NameProperty, $Name))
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
        LeftPaneTabPaths = @($left, $right)
        LeftPaneTabGroups = @(@{Id='set';Header='検証グループ';IsExpanded=$true})
        LeftPaneTabGroupIds = @($null,'set')
        SelectedLeftPaneTabIndex = 0
        RightPaneTabPaths = @($location)
        Tags = @{ '品質' = @($target) }
        Width = 1280
        Height = 720
    } | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath "$cfg/gpui-session-v1.json" -Encoding utf8NoBOM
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
    $strip = Find-Control $window 'Tabs.Left'
    $filter = Find-Named $window 'この一覧を絞り込む'
    if (!$filter -or $filter.Current.ControlType -ne [Windows.Automation.ControlType]::Edit) {
        throw '一覧の絞り込みを入力欄として識別できません'
    }
    $rightStrip = Find-Control $window 'Tabs.Right'
    if (!$strip -or !$rightStrip -or @(Get-Tabs $rightStrip).Count -ne 1) { throw 'タブ列の識別に失敗' }
    $tabs = @(Get-Tabs $strip)
    if ($tabs.Count -ne 2 -or $tabs[0].Current.Name -ne 'left' -or $tabs[1].Current.Name -ne 'right') {
        throw "タブの名前が不正です $($tabs.Current.Name)"
    }
    $group = $strip.FindFirst([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::NameProperty, '検証グループ'))
    if (!$group) { throw 'グループを取得できません' }
    $expander = $group.GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern)
    $expander.Collapse()
    Wait-ForResult { @(Get-Tabs $strip).Count -eq 1 } 'グループを折りたためません'
    $expander.Expand()
    Wait-ForResult { @(Get-Tabs $strip).Count -eq 2 } 'グループを展開できません'
    $tabs = @(Get-Tabs $strip)
    (Get-RowPattern $tabs[1]).Select()
    Wait-ForResult { (Get-RowPattern $tabs[1]).Current.IsSelected -and @(Get-ListItems (& $findList Left)).Count -eq 1 } '左のタブを切り替えられません'
    if (!(Get-RowPattern $other).Current.IsSelected) { throw 'タブ切り替えで別ペインの選択が消えました' }
    Invoke-Control (Find-Control $window 'OpenSettings')
    Wait-ForResult { Find-Control $window 'Settings' } '設定を開けません'
    $dialog = Find-Control $window 'Settings'
    # 実際に操作するのはこのプロセス専用の設定。元の状態に戻してから閉じる。
    $switch = Find-Named $dialog '余白をクリックしてサイドバーを開閉する'
    $pattern = $switch.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern)
    $before = $pattern.Current.ToggleState
    $pattern.Toggle()
    Wait-ForResult { $pattern.Current.ToggleState -ne $before } '設定スイッチの切り替えに失敗'
    $pattern.Toggle()
    Wait-ForResult { $pattern.Current.ToggleState -eq $before } '設定スイッチを戻せません'
    $page = Find-Control $dialog 'Settings.Page.1'
    if ($dialog.Current.Name -ne '設定' -or $page.Current.Name -ne '外観') { throw '設定画面の名前が不正です' }
    (Get-RowPattern $page).Select()
    Wait-ForResult { (Get-RowPattern $page).Current.IsSelected } '外観に切り替えられません'
    $options = @('システムに合わせる','ライト','ダーク') | ForEach-Object { Find-Named $dialog $_ }
    if (@($options).Count -ne 3) { throw 'テーマの選択肢が不足しています' }
    $original = @($options | Where-Object { (Get-RowPattern $_).Current.IsSelected })
    if ($original.Count -ne 1) { throw '選択中のテーマが一つに定まりません' }
    $alternative = $options | Where-Object { !(Get-RowPattern $_).Current.IsSelected } | Select-Object -First 1
    (Get-RowPattern $alternative).Select()
    Wait-ForResult { (Get-RowPattern $alternative).Current.IsSelected -and !(Get-RowPattern $original[0]).Current.IsSelected } 'テーマ切り替え失敗'
    (Get-RowPattern $original[0]).Select()
    Wait-ForResult { (Get-RowPattern $original[0]).Current.IsSelected } 'テーマを戻せません'
    '合格  絞り込み欄・設定スイッチ・テーマの選択と復帰'
    # 設定を開いたまま背面のタブへの選択要求を送っても、閉じた後に選択が変わらない。
    (Get-RowPattern $tabs[0]).Select()
    Invoke-Control (Find-Control $dialog 'settings-close')
    Wait-ForResult { !(Find-Control $window 'Settings') } '設定を閉じられません'
    if (!(Get-RowPattern $tabs[1]).Current.IsSelected) { throw '設定の背面でタブが切り替わりました' }
    '合格  タブ・グループ開閉・設定のページ選択・背面の操作抑止'
} finally {
    if ($app) {
        try {
            if (!$app.HasExited -and (!$app.CloseMainWindow() -or !$app.WaitForExit(15000))) { throw '検証窓の終了失敗' }
            if ($app.ExitCode -ne 0) { throw "検証窓の異常終了 ($($app.ExitCode))" }
        } finally { $app.Dispose() }
    }
    # この実行で新規作成した一時ディレクトリに限る。
    if ((Split-Path $root -Parent) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and
        (Split-Path $root -Leaf) -match '^FastExplorer-UIA-[a-f0-9-]{36}$') {
        Remove-Item -LiteralPath $root -Recurse -Force
    }
}
