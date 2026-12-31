#requires -Version 7.0
# 実行先の設定、監査時点の辞書・集計ファイルは変更しない。
$ErrorActionPreference = 'Stop'
$path = Join-Path $PSScriptRoot '../../../src/labels.txt'
$lines = Get-Content -LiteralPath $path -Encoding utf8
$languages = $lines[0].Split('|')
$keys = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
$rows = [Collections.Generic.List[string[]]]::new()
foreach ($line in $lines[1..($lines.Count - 1)]) {
    $fields = $line.Split('|')
    if ($fields.Length -ne $languages.Length -or !$keys.Add($fields[0])) {
        throw "列数が不正か同一キーが複数存在します $($fields[0])"
    }
    $rows.Add($fields)
}
function Get-TranslationTokens([string] $value) {
    # 順序は言語ごとに異なり得る。同じ変数の複数回の使用も数える。
    ([regex]::Matches($value, '\{[^{}]*\}|[{}]|\t|\\[nr]').Value | Sort-Object) -join '|'
}
for ($i=0; $i -lt $languages.Length; $i++) {
    $missing = $broken = $review = 0
    foreach ($row in $rows) {
        $ja = $row[0]
        $translated = $row[$i]
        if ([string]::IsNullOrWhiteSpace($translated)) { $missing++ }
        elseif ((Get-TranslationTokens $ja) -cne (Get-TranslationTokens $translated)) { $broken++ }
        # 漢字圏の同文などは自動で欠落扱いせず、点検候補として併記する。
        elseif ($i -ne 0 -and $ja -ceq $translated) { $review++ }
    }
    [pscustomobject]@{
        言語 = $languages[$i]
        対象キー数 = $rows.Count
        対応済み = $rows.Count - $missing - $broken
        未対応 = $missing
        形式不整合 = $broken
        要レビュー = $review
    }
}
