#requires -Version 7.0
# 自分で起動した専用設定の窓にだけUIA要求を送る。フォーカス、キー、クリップボードは奪わない。
param([string]$Exe = "$PSScriptRoot\..\..\..\target\release\FastExplorer.exe",
      [ValidateSet('Light','Dark')][string]$Theme='Light',
      [ValidateRange(100,100000)][int]$Count=1000,[switch]$Split,[switch]$Observe,
      [ValidateSet("Default","Shown","Hidden")][string]$Tags="Default")
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$ae=[Windows.Automation.AutomationElement]
$desc=[Windows.Automation.TreeScope]::Descendants
# UIA の通知は PowerShell の実行スレッド以外にも届く。コールバック内では UI を再照会しない。
if(!$Observe -and !('FastExplorerSelectionProbe' -as [type])) {
    Add-Type -ReferencedAssemblies $ae.Assembly.Location,([Windows.Automation.AutomationElementIdentifiers].Assembly.Location) -TypeDefinition @'
using System.Windows.Automation;
public sealed class FastExplorerSelectionProbe {
    public volatile bool Selected, Added, Deselected;
    public readonly AutomationEventHandler Selection;
    public readonly AutomationPropertyChangedEventHandler Changed;
    public FastExplorerSelectionProbe() {
        Selection = (sender, e) => {
            if (e.EventId == SelectionItemPattern.ElementSelectedEvent) Selected = true;
            if (e.EventId == SelectionItemPattern.ElementAddedToSelectionEvent) Added = true;
        };
        // 2行から1行に戻る時は、解除した行の IsSelected が false になる。
        Changed = (sender, e) => { if (false.Equals(e.NewValue)) Deselected = true; };
    }
}
'@
}
$exePath=(Resolve-Path -LiteralPath $Exe).Path
$root=(Resolve-Path -LiteralPath "$PSScriptRoot\..\..\..\target").Path
$dir=New-Item -ItemType Directory -Path (Join-Path $root ("ui-probe-"+[guid]::NewGuid().ToString('N')))
try {
    $data=New-Item -ItemType Directory -Path (Join-Path $dir 'Sample')
    $profile=New-Item -ItemType Directory -Path (Join-Path $dir 'Profile')
    for ($i=1;$i -le $Count;$i++) {
        [IO.File]::Open((Join-Path $data ("Sample{0}.txt" -f $i)),[IO.FileMode]::CreateNew).Dispose()
    }
    $s=@{Width=1280;Height=760;Top=20;Left=20;State=0;Theme=$Theme;LanguageCode='ja-JP'
         IsSplitPaneEnabled=$Split.IsPresent;TabDisplayMode=[int]$Split.IsPresent
         IsNavigationPaneOpen=$false;KeepRunningInBackground=$false;IsNetworkPlacesWidgetEnabled=$false
         IsRecentFilesWidgetEnabled=$false;IsQuickAccessWidgetEnabled=$false}
    foreach($prefix in '','LeftPane','RightPane') {
        $s["$($prefix)TabPaths"]=@($data.FullName,$dir.FullName)
        $s["Selected$($prefix)TabIndex"]=0
    }
    if($Tags -ne 'Default') {
        $s.DetailsColumns=@(@{Id='TagsText';DisplayIndex=5;IsVisible=($Tags -eq 'Shown')})
    }
    $settings=Join-Path $profile 'window_settings.json'
    [IO.File]::WriteAllText($settings,($s | ConvertTo-Json -Depth 5))
    $info=[Diagnostics.ProcessStartInfo]::new($exePath)
    $info.UseShellExecute=$false
    $info.Environment['FAST_EXPLORER_SETTINGS_DIR']=$profile.FullName
    foreach($v in 'FAST_EXPLORER_METRICS','FAST_EXPLORER_BENCHMARK'){[void]$info.Environment.Remove($v)}
    $clock=[Diagnostics.Stopwatch]::StartNew()
    $app=[Diagnostics.Process]::Start($info)
    function Find-CurrentNodes([string]$id) {
        $condition=[Windows.Automation.PropertyCondition]::new($ae::AutomationIdProperty,$id)
        $window.FindAll($desc,$condition)
    }
    function Get-VisibleRows($table) {
        $table.FindAll($desc,[Windows.Automation.Condition]::TrueCondition) |
            Where-Object { $_.Current.AutomationId -match '^row-key/[^/]+$' }
    }
    do {
        Start-Sleep -Milliseconds 160
        $app.Refresh()
        if($app.HasExited -or $clock.Elapsed.TotalSeconds -gt 25){throw '一覧を確認できません'}
        if(!$app.MainWindowHandle){ continue }
        $window=$ae::FromHandle($app.MainWindowHandle)
        if($window.Current.ProcessId -ne $app.Id){throw '別プロセス'}
        $tables=@(Find-CurrentNodes 'FastDataGridTrial')
    } until($tables.Count -eq (1+[int]$Split.IsPresent))
    Start-Sleep -Milliseconds 500
    $table=$tables[0]
    $watch=[Diagnostics.Stopwatch]::StartNew()
    $rows=@(Get-VisibleRows $table)
    $treeMs=$watch.Elapsed.TotalMilliseconds
    $headers=@(Find-CurrentNodes 'column-key/name')
    if($rows.Count -lt 2 -or $rows.Count -ge $Count){throw "表示範囲の行数 $($rows.Count)"}
    $patternNames={param($e) ($e.GetSupportedPatterns()|ForEach-Object {$_.ProgrammaticName.Split('.')[0]}) -join ','}
    $row=$rows[1]
    $targetId=$row.Current.AutomationId
    $first=$rows[0].Current.AutomationId
    $metrics=[ordered]@{Theme=$Theme;Tags=$Tags;Split=$Split.IsPresent;Grids=$tables.Count;Headers=$headers.Count
        Rows=$rows.Count;TreeMs=[math]::Round($treeMs,1);GridType=$table.Current.ControlType.ProgrammaticName
        Table=(&$patternNames $table);Row=(&$patternNames $row);Header=(&$patternNames $headers[0])
        Filter=@(Find-CurrentNodes 'FileListFilter').Count;Tabs=@(Find-CurrentNodes 'FileTabs').Count
        GridNamed=![string]::IsNullOrWhiteSpace($table.Current.Name)
        RowNamed=![string]::IsNullOrWhiteSpace($row.Current.Name)
        Selection=$false;Sort=$false}
    $app.Refresh()
    $cpu=$app.TotalProcessorTime
    $idle=[Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds 2
    $app.Refresh()
    $metrics.IdleCpuOneCorePercent=[math]::Round(($app.TotalProcessorTime-$cpu).TotalSeconds/$idle.Elapsed.TotalSeconds*100,2)
    if(!$Observe) {
        # 表の子の総数は全行数、見出し群と各行の子の総数は表示列数。
        # 分割時は同じ AutomationId があるので同じ表の子だけで照合する。
        $position=$ae::PositionInSetProperty
        $total=$ae::SizeOfSetProperty
        $metrics.RowPosition=$row.GetCurrentPropertyValue($position)
        $metrics.RowTotal=$row.GetCurrentPropertyValue($total)
        $columns=@($table.FindAll($desc,[Windows.Automation.Condition]::TrueCondition) |
            Where-Object { $_.Current.AutomationId -match '^column-key/[^/]+$' })
        $cells=@($row.FindAll($desc,[Windows.Automation.Condition]::TrueCondition) |
            Where-Object { $_.Current.AutomationId.StartsWith("$targetId/column-key/") })
        $metrics.Columns=$columns.Count
        $metrics.ColumnPositions=$columns.Count -gt 0 -and $columns.Count -eq $cells.Count
        for($i=0; $metrics.ColumnPositions -and $i -lt $columns.Count; $i++) {
            $metrics.ColumnPositions=$cells[$i].Current.AutomationId -eq ($targetId+'/'+$columns[$i].Current.AutomationId) -and
                $cells[$i].GetCurrentPropertyValue($position) -eq ($i+1) -and
                $columns[$i].GetCurrentPropertyValue($position) -eq ($i+1) -and
                $cells[$i].GetCurrentPropertyValue($total) -eq $columns.Count -and
                $columns[$i].GetCurrentPropertyValue($total) -eq $columns.Count
        }
        $sel=[Windows.Automation.SelectionItemPattern]::Pattern
        $uia=[Windows.Automation.Automation]
        $probe=[FastExplorerSelectionProbe]::new()
        $listening=@()
        $propertyListening=$false
        try {
            foreach($eventId in [Windows.Automation.SelectionItemPattern]::ElementSelectedEvent,
                                [Windows.Automation.SelectionItemPattern]::ElementAddedToSelectionEvent) {
                $uia::AddAutomationEventHandler($eventId,$table,$desc,$probe.Selection)
                $listening+=$eventId
            }
            $uia::AddAutomationPropertyChangedEventHandler($table,$desc,$probe.Changed,[Windows.Automation.SelectionItemPattern]::IsSelectedProperty)
            $propertyListening=$true
        } catch { $metrics.SubscriptionError=$_.Exception.GetBaseException().GetType().Name }
        try {
            $row.GetCurrentPattern($sel).Select()
            Start-Sleep -Milliseconds 450
            $metrics.SelectedEvent=$probe.Selected
            $again=@(Get-VisibleRows $table | Where-Object {$_.Current.AutomationId -eq $targetId})
            $metrics.Selection=$again.Count -eq 1 -and $again[0].GetCurrentPattern($sel).Current.IsSelected
            # 分割した両ペインに同じパスがあっても操作した表の選択だけが変わること。
            $selectionPattern=[Windows.Automation.SelectionPattern]::Pattern
            $selection=$table.GetCurrentPattern($selectionPattern)
            $other=@(Get-VisibleRows $table | Where-Object {$_.Current.AutomationId -eq $first})[0]
            $other.GetCurrentPattern($sel).AddToSelection()
            Start-Sleep -Milliseconds 400
            $metrics.AddedEvent=$probe.Added
            $selected=@($selection.Current.GetSelection() | ForEach-Object { $_.Current.AutomationId })
            $metrics.MultiSelect=$selected.Count -eq 2 -and $selected -contains $first -and $selected -contains $targetId
            if($Split) {
                $metrics.OtherUnchanged=$tables[1].GetCurrentPattern($selectionPattern).Current.GetSelection().Length -eq 0
            }
            $other.GetCurrentPattern($sel).RemoveFromSelection()
            Start-Sleep -Milliseconds 400
            $metrics.DeselectedPropertyEvent=$probe.Deselected
            $selected=@($selection.Current.GetSelection() | ForEach-Object { $_.Current.AutomationId })
            $metrics.RemoveSelection=$selected.Count -eq 1 -and $selected[0] -eq $targetId
        } finally {
            foreach($eventId in $listening) {
                $uia::RemoveAutomationEventHandler($eventId,$table,$probe.Selection)
            }
            if($propertyListening){$uia::RemoveAutomationPropertyChangedEventHandler($table,$probe.Changed)}
        }
        $headers[0].GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
        Start-Sleep -Milliseconds 800
        $newRows=@(Get-VisibleRows $table)
        $metrics.Sort=$newRows.Count -gt 0 -and $newRows[0].Current.AutomationId -ne $first
    }
    if(!$Observe) {
        $metrics.PathId=$targetId -eq ('row-key/'+[uri]::EscapeDataString((Join-Path $data 'Sample2.txt')))
        $bars=@(Find-CurrentNodes 'vertical-scroll')
        $metrics.Bars=$bars.Count
        $metrics.Range=$false
        $metrics.TabSelect=$false
        if($bars.Count) {
            $metrics.ScrollPatterns=(&$patternNames $bars[0])
            $range=$bars[0].GetCurrentPattern([Windows.Automation.RangeValuePattern]::Pattern)
            $sortedFirst=$newRows[0].Current.AutomationId
            $metrics.SmallChange=$range.Current.SmallChange
            $range.SetValue($range.Current.Minimum+$metrics.SmallChange)
            Start-Sleep -Milliseconds 550
            $stepped=@(Get-VisibleRows $table)
            $metrics.OneRow=$stepped.Count -gt 0 -and $stepped[0].GetCurrentPropertyValue($position) -eq 2
            $range.SetValue($range.Current.Maximum)
            Start-Sleep -Milliseconds 550
            $endRows=@(Get-VisibleRows $table)
            $metrics.Range=$endRows.Count -gt 0 -and $sortedFirst -ne $endRows[0].Current.AutomationId -and
                $endRows[-1].GetCurrentPropertyValue($position) -eq $Count -and
                $endRows[-1].GetCurrentPropertyValue($total) -eq $Count -and
                $endRows[-1].Current.AutomationId -eq ('row-key/'+[uri]::EscapeDataString((Join-Path $data 'Sample1.txt')))
        }
        $tabs=@(Find-CurrentNodes 'FileTabs')
        if($tabs.Count) {
            $tabItems=@($tabs[0].FindAll($desc,[Windows.Automation.Condition]::TrueCondition) |
                Where-Object {$_.Current.AutomationId -match '^tab/[^/]+$'})
            $metrics.Items=$tabItems.Count
            if($tabItems.Count -gt 1) {
                $metrics.TabPatterns=(&$patternNames $tabItems[1])
                $tabItems[1].GetCurrentPattern($sel).Select()
                Start-Sleep -Milliseconds 550
                $metrics.TabSelect=$tabItems[1].GetCurrentPattern($sel).Current.IsSelected
            }
        }
        # 非編集中はボタン。Invoke 後に同じ ID の入力欄を取り直す。実 IME・読み上げは別途確認する。
        $metrics.ImeAndNarrator='NotTested'
        try {
            $filter=@(Find-CurrentNodes 'FileListFilter')[0]
            $filter.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
            Start-Sleep -Milliseconds 500
            $editor=@(Find-CurrentNodes 'FileListFilter')[0]
            $metrics.EditorPatterns=(&$patternNames $editor)
            $value=$null
            if($editor.TryGetCurrentPattern([Windows.Automation.ValuePattern]::Pattern,[ref]$value)) {
                $original=$value.Current.Value
                $metrics.FilterValue='ReadOnly'
                if(!$value.Current.IsReadOnly) {
                    $sample='Sample資料😀'
                    $value.SetValue($sample)
                    Start-Sleep -Milliseconds 500
                    $metrics.FilterValue=if($value.Current.Value -ceq $sample){'RoundTrip'}else{'Mismatch'}
                    $value.SetValue($original)
                    Start-Sleep -Milliseconds 400
                    $metrics.FilterRestored=$value.Current.Value -ceq $original
                }
            } else { $metrics.FilterValue='NoValuePattern' }
        } catch { $metrics.FilterValue=$_.Exception.GetBaseException().GetType().Name }
    }
    $close=[Diagnostics.Stopwatch]::StartNew()
    if(!$app.CloseMainWindow() -or !$app.WaitForExit(8000)){throw 'テスト窓の終了がタイムアウトしました'}
    $metrics.CloseMs=[math]::Round($close.Elapsed.TotalMilliseconds,1)
    [pscustomobject]$metrics | ConvertTo-Json -Compress
    if(!$Observe -and (!$metrics.GridNamed -or !$metrics.RowNamed -or $metrics.Filter -ne $tables.Count -or $metrics.Tabs -ne $tables.Count)){throw '名前またはペイン単位のIDを確認できません'}
    if(!$Observe -and ($metrics.RowPosition -ne 2 -or $metrics.RowTotal -ne $Count -or !$metrics.ColumnPositions -or !$metrics.OneRow)){throw '行・列の位置と総数または1行分のスクロールを確認できません'}
    if(!$Observe -and (!$metrics.Selection -or !$metrics.Sort -or !$metrics.PathId -or !$metrics.Range -or !$metrics.TabSelect)){throw 'UIA操作の反映を確認できません'}
    if(!$Observe -and (!$metrics.MultiSelect -or !$metrics.RemoveSelection -or ($Split -and !$metrics.OtherUnchanged))){throw 'UIAによる複数選択・解除またはペイン間の分離を確認できません'}
    if(!$Observe -and (!$metrics.SelectedEvent -or !$metrics.AddedEvent -or !$metrics.DeselectedPropertyEvent)){throw '選択・追加・解除の通知を確認できません'}
    if(!$Observe -and ($metrics.FilterValue -ne 'RoundTrip' -or !$metrics.FilterRestored)){throw '絞り込み欄の日本語・絵文字の読み書きと復帰を確認できません'}
} finally {
    if ($app) {
        if (!$app.HasExited) {
            [void]$app.CloseMainWindow()
            if(!$app.WaitForExit(8000)){$app.Kill();$app.WaitForExit()}
        }
        $app.Dispose()
    }
    $dir.Refresh()
    if($dir.Parent.FullName -ne $root -or $dir.Name -notmatch '^ui-probe-[0-9a-f]{32}$' -or
       ($dir.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
       (Get-ChildItem -LiteralPath $dir.FullName -Recurse -Force -Attributes ReparsePoint)){throw '後片付け前のパス確認に失敗しました'}
    Remove-Item -LiteralPath $dir.FullName -Recurse -Force
}
