# Legacy Windows Reactor build only. The egui build does not expose the WinUI row IDs.
param(
    [Parameter(Mandatory)][string]$Folder,
    [string]$Binary = (Join-Path $PSScriptRoot '..\target\release\FastExplorer.exe'),
    [switch]$Keyboard
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$binaryPath = (Resolve-Path -LiteralPath $Binary).Path
$folderPath = (Resolve-Path -LiteralPath $Folder).Path
$info = [Diagnostics.ProcessStartInfo]::new($binaryPath)
$info.ArgumentList.Add($folderPath)
$info.UseShellExecute = $false
$app = [Diagnostics.Process]::Start($info)
$deadline = [DateTime]::UtcNow.AddSeconds(15)
$descendants = [Windows.Automation.TreeScope]::Descendants
$ae = [Windows.Automation.AutomationElement]
$id = $ae::AutomationIdProperty
$name = $ae::NameProperty
$visible = [Windows.Automation.PropertyCondition]::new($ae::IsOffscreenProperty, $false)

function Match($Property, $Value) {
    [Windows.Automation.PropertyCondition]::new($Property, $Value)
}
function Find($Root, $Property, $Value) {
    $Root.FindFirst($descendants, (Match $Property $Value))
}
function Wait-For([string]$Step, [scriptblock]$Condition) {
    $until = [DateTime]::UtcNow.AddSeconds(10)
    do {
        if ($app.HasExited) { throw "FastExplorer exited with $($app.ExitCode)" }
        try {
            $result = & $Condition
            if ($null -ne $result -and $false -ne $result) { return $result }
        } catch [Windows.Automation.ElementNotAvailableException] {}
        Start-Sleep -Milliseconds 25
    } while ([DateTime]::UtcNow -lt $until)
    throw "UI condition timed out: $Step"
}
function Visible-Viewport {
    $root.FindFirst($descendants, [Windows.Automation.AndCondition]::new((Match $id 'files-viewport'), $visible))
}
function Get-Rows($Viewport) {
    $Viewport.FindAll($descendants, (Match $id 'file-row'))
}
function Invoke-Control($Element) {
    $Element.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}
function Select-Tab($ViewportList, [int]$Index) {
    $tabs = $ViewportList.FindAll($descendants,
        (Match $ae::ClassNameProperty 'ListViewItem'))
    $tabs[$Index].GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select()
}

try {
    do {
        if ($app.HasExited -or [DateTime]::UtcNow -ge $deadline) { throw "Fast Explorer did not start." }
        $app.Refresh()
        if ($app.MainWindowHandle -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 20
    } while ($true)
    $root = $ae::FromHandle($app.MainWindowHandle)
    $null = Wait-For 'initial rows' { $view = Visible-Viewport; if ($view -and @(Get-Rows $view).Count) { $view } }

    $view = Visible-Viewport
    $before = @(Get-Rows $view)
    $scroll = $view.GetCurrentPattern([Windows.Automation.ScrollPattern]::Pattern)
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $scrollStart = [DateTimeOffset]::UtcNow
    $scroll.SetScrollPercent(-1, 66)
    $null = Wait-For 'scroll to 66 percent' {
        $scroll.Current.VerticalScrollPercent -gt 60 -and
            @(Get-Rows (Visible-Viewport) | Where-Object { -not $_.Current.IsOffscreen -and $_.Current.Name -ne $before[0].Current.Name }).Count -gt 0
    }
    $scrollMs = $watch.Elapsed.TotalMilliseconds
    $scrollStop = [DateTimeOffset]::UtcNow
    $afterScroll = @(Get-Rows (Visible-Viewport))
    $offset = $scroll.Current.VerticalScrollPercent

    $tabList = Find $root $id 'TabListView'
    Invoke-Control (Find $root $id 'AddButton')
    $null = Wait-For 'second tab selected' {
        $tabs = $tabList.FindAll($descendants,
            (Match $ae::ClassNameProperty 'ListViewItem'))
        $tabs.Count -eq 2 -and $tabs[1].GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected
    }
    $null = Wait-For 'second tab rows' { $view = Visible-Viewport; if ($view -and @(Get-Rows $view).Count) { $view } }
    $watch.Restart()
    Select-Tab $tabList 0
    $null = Wait-For 'restored scroll position' {
        $current = Visible-Viewport
        $current -and $current.GetCurrentPattern([Windows.Automation.ScrollPattern]::Pattern).Current.VerticalScrollPercent -gt 60
    }
    $tabMs = $watch.Elapsed.TotalMilliseconds
    $view = Visible-Viewport
    $restored = $view.GetCurrentPattern([Windows.Automation.ScrollPattern]::Pattern).Current.VerticalScrollPercent
    [pscustomobject]@{
        ProcessId = $app.Id
        ScrollStartUtc = $scrollStart.ToString('o')
        ScrollStopUtc = $scrollStop.ToString('o')
        InitialRealizedRows = $before.Count
        ScrolledRealizedRows = $afterScroll.Count
        ScrollChangeObservedMs = [math]::Round($scrollMs, 3)
        OffsetBeforeSwitchPercent = [math]::Round($offset, 3)
        OffsetAfterSwitchPercent = [math]::Round($restored, 3)
        CachedTabObservedMs = [math]::Round($tabMs, 3)
    }

    if ($Keyboard) {
        Add-Type -AssemblyName System.Windows.Forms
        $activator = New-Object -ComObject WScript.Shell
        if (-not $activator.AppActivate($app.Id)) { throw 'Could not activate Fast Explorer for keyboard testing.' }
        function Send-Shortcut([string]$Keys) {
            if ($ae::FocusedElement.Current.ProcessId -ne $app.Id) { throw 'Fast Explorer no longer has keyboard focus.' }
            [Windows.Forms.SendKeys]::SendWait($Keys)
        }

        $row = Get-Rows (Visible-Viewport) | Where-Object { -not $_.Current.IsOffscreen } | Select-Object -First 1
        $row.SetFocus()
        Invoke-Control $row
        $count = [IO.Directory]::GetFileSystemEntries($folderPath).Length
        $null = Wait-For 'one selected row' { Find $root $name "$count 項目    1 項目を選択" }
        Send-Shortcut '{F2}'
        $null = Wait-For 'rename editor opened' { Find $root $name '新しい名前' }
        Send-Shortcut '{ESC}'
        $null = Wait-For 'rename editor dismissed and navigation pane still visible' {
            -not (Find $root $name '新しい名前') -and (Find $root $id 'PaneRoot')
        }
        Send-Shortcut '^a'
        $null = Wait-For 'select all' {
            Find $root $name "$count 項目    $count 項目を選択"
        }
        Send-Shortcut '^w'
        $null = Wait-For 'Ctrl+W closes current tab' {
            $tabList.FindAll($descendants, (Match $ae::ClassNameProperty 'ListViewItem')).Count -eq 1
        }
        Send-Shortcut '^t'
        $null = Wait-For 'Ctrl+T creates new tab' {
            $tabList.FindAll($descendants, (Match $ae::ClassNameProperty 'ListViewItem')).Count -eq 2
        }
        $null = Wait-For 'new tab selected and ready' {
            $tabs = $tabList.FindAll($descendants, (Match $ae::ClassNameProperty 'ListViewItem'))
            $current = Visible-Viewport
            $tabs[1].GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected -and
                $current -and @(Get-Rows $current).Count -gt 0
        }
        Send-Shortcut '^{TAB}'
        $null = Wait-For 'Ctrl+Tab switches tab' {
            $tabs = $tabList.FindAll($descendants, (Match $ae::ClassNameProperty 'ListViewItem'))
            $tabs[0].GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected
        }
        $view = Wait-For 'tab rows after Ctrl+Tab' {
            $current = Visible-Viewport
            if ($current -and @(Get-Rows $current | Where-Object { -not $_.Current.IsOffscreen }).Count -gt 0) { $current }
        }
        $scroll = $view.GetCurrentPattern([Windows.Automation.ScrollPattern]::Pattern)
        $row = Get-Rows $view | Where-Object { -not $_.Current.IsOffscreen } | Select-Object -First 1
        $row.SetFocus()
        Send-Shortcut '{END}'
        $null = Wait-For 'End scrolls to the last row' { $scroll.Current.VerticalScrollPercent -gt 99 }
        $row = Wait-For 'last row realized' {
            Get-Rows $view | Where-Object { -not $_.Current.IsOffscreen } | Select-Object -Last 1
        }
        $row.SetFocus()
        Send-Shortcut '{HOME}'
        $null = Wait-For 'Home scrolls to the first row' { $scroll.Current.VerticalScrollPercent -lt 1 }
        [pscustomobject]@{ RenameEscape = 'Passed'; SelectAll = 'Passed'; CtrlW = 'Passed'; CtrlT = 'Passed'; CtrlTab = 'Passed'; HomeEnd = 'Passed' }
    }
} finally {
    if (-not $app.HasExited) {
        [void]$app.CloseMainWindow()
        if (-not $app.WaitForExit(2000)) {
            $app.Kill()
            [void]$app.WaitForExit(2000)
        }
    }
    $app.Dispose()
}
