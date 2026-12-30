# pwsh 7。RESW の XML は外部参照なしで読み、ラベル辞書と照合する。
$ErrorActionPreference='Stop'
$root=(Get-Item "$PSScriptRoot/../../..").FullName
$out="$PSScriptRoot/../measurements"
$labels=Get-Content "$root/src/labels.txt" -Encoding utf8
$lang=$labels[0].Split('|')
$dict=[Collections.Generic.Dictionary[string,object]]::new([StringComparer]::Ordinal)
$lines=for($i=1;$i -lt $labels.Length;$i++){
 if(!$labels[$i].Trim()){continue}
 $row=$labels[$i].Split('|')
 if($row.Length -ne 8){throw "labels.txt $i"}
 $dict.Add($row[0],$row)
 [pscustomobject]@{Line=$i+1;Key=$row[0];Empty=(($lang|Where-Object {!$row[$lang.IndexOf($_)]}) -join ',');SameAsJA=(($lang[1..7]|Where-Object {$row[$lang.IndexOf($_)] -ceq $row[0]}) -join ',');SameAsEN=(($lang[2..7]|Where-Object {$row[$lang.IndexOf($_)] -ceq $row[1]}) -join ',')}
}
$lines | Export-Csv "$out/rust-resources.csv" -Encoding utf8BOM -NoTypeInformation
$files=@{}
$keys=[Collections.Generic.SortedSet[string]]::new([StringComparer]::Ordinal)
foreach($l in $lang) {
 $m=[Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
 $x=[xml]::new()
 $x.XmlResolver=$null
 $x.Load("$root/../FastExplorer/FastExplorer/Strings/$l/Resources.resw")
 foreach($node in $x.root.data) {$m.Add($node.name,[string]$node.value);[void]$keys.Add($node.name)}
 $files[$l]=$m
}
function Get-ResourceScreen($k){
 switch -Regex ($k) {
 'Archive|Zip|Compress|Extract|Password' {return '書庫'}
 'Setting|Language|Theme|Color|Widget|Update|Startup|Background|Density|About|Version|GridLine|Preference|Feature|ReleaseNote' {return '設定・更新'}
 'Network|Drive|Computer|Share|Cloud|Sync|Offline|Server' {return 'ネットワーク・クラウド'}
 'Tab|Pane|Window|TitleBar|Tray' {return 'タブ・窓'}
 'Tag' {return 'タグ'}
 'Favorite|Home|History|QuickAccess|Recent|Pin|Navigation|Breadcrumb' {return 'ホーム・移動'}
 'Search|Filter|Find' {return '検索'}
 'Dialog|Error|Fail|Confirm|Warning|Message|Cancel|Exception|Invalid|Denied' {return 'ダイアログ・エラー'}
 'Tooltip|ToolTip|Menu|Command|Shortcut|Action|Key' {return 'メニュー・操作'}
 'Copy|Paste|Delete|Rename|Folder|Recycle|File|Operation|Move|Drag|Drop|Undo|Redo|Conflict' {return 'ファイル操作'}
 'View|Name|Size|Date|Sort|Item|Column|List|Time|Status|Type|Select|Group' {return '一覧'}
 default {return '共通・他'}
 }
}
$result=foreach($k in $keys){
 $ja=$files['ja-JP'][$k];$screen=Get-ResourceScreen $k
 $match=$ja -and $dict.ContainsKey($ja)
 foreach($l in $lang){
  $w=$files[$l][$k]
  $v=if($match){$dict[$ja][$lang.IndexOf($l)]}
  $state=if(!$w){'WPF空・欠落'}elseif(!$match){'同文キーなし'}elseif(!$v){'Rust空'}elseif($v -ceq $w){'一致'}else{'異文'}
  [pscustomobject]@{Screen=$screen;Language=$l;Key=$k;WpfJA=$ja;Wpf=$w;Rust=$v;Result=$state}
 }
}
# 比較は原文のままで行い、CSVに出すときだけ表計算ソフトの式解釈を避ける。
$result | ForEach-Object {
 $export=$_.PSObject.Copy()
 foreach ($property in $export.PSObject.Properties) {
  if ([string]$property.Value -match '^\s*[=+@-]') { $property.Value="'"+$property.Value }
 }
 $export
} | Export-Csv "$out/languages.csv" -NoTypeInformation -Encoding utf8BOM
$result | Where-Object Result -NE '一致' | Sort-Object Language,Screen,Key |Select-Object Language,Screen,Key,Result | Export-Csv "$out/key-review.csv" -NoTypeInformation -Encoding utf8BOM
"Rust=$($dict.Count) WPF=$($keys.Count) WPF×lang=$($result.Count)"
foreach ($l in $lang) {
 $r=$result|Where-Object Language -EQ $l
 $g=$r|Group-Object Result -AsHashTable -AsString
 "|$l|$($files[$l].Count)|$($g['一致'].Count)|$($g['異文'].Count)|$($g['同文キーなし'].Count)|$($g['WPF空・欠落'].Count)|$(@($lines|Where-Object {$_.SameAsJA.Contains($l)}).Count)|"
}
