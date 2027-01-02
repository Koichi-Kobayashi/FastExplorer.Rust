// 比較の判定は CSV で管理する。表の分母・内訳・リンクを同じ行から生成する。
const fs = require('node:fs')
const path = require('node:path')
const assert = require('node:assert/strict')
const root = path.resolve(__dirname, '../../..')
const dir = 'docs/port-audit/'
const name = 'gpui-feature-comparison'
const read = file => fs.readFileSync(path.join(root, file), 'utf8')
  .replace(/^\uFEFF/, '').replaceAll('\r\n', '\n')
const lines = file => read(file).trimEnd().split('\n')
const [done, alt, part, missing, check, skip] =
  ['対応', '方式差', '部分対応', '未対応', '要検証', '対象外']
const statuses = [done, alt, part, missing, check, skip]
const gap = r => r.status === part || r.status === missing

// 既存台帳と同様に、全セルを二重引用符で囲み一行一項目とする。
function csv(file) {
  const [head, ...body] = lines(dir + file).map((line, i) => {
    const cells = Array.from(line.matchAll(/"((?:[^"]|"")*)"(?:,|$)/g),
      m => m[1].replaceAll('""', '"'))
    assert.equal(cells.map(s => '"' + s.replaceAll('"', '""') + '"').join(','), line, file + ':' + (i + 1))
    return cells
  })
  for (const row of body) assert.equal(row.length, head.length, row[0])
  return {head, body}
}

const audit = csv(name + '.csv')
assert.deepEqual(audit.head, ['比較ID','分類','操作','判定','通常版の動作・比較条件','GPUI版の動作・差分・確認点','通常版の参照先','GPUI版の参照先','機能一覧の行','関連テスト例'])
const original = csv('current-feature-comparison.csv').body
const old = new Map(original.map(([id, , cat, title]) => ['GP-' + id, [cat, title]]))
assert.equal(old.size, 417)
const features = lines('docs/feature-matrix.md')
const topics = new Map()
for (const [start, end] of [[72,84],[92,113],[121,140],[148,159],[167,174],[182,187]]) {
  for (let n = start; n <= end; n++) {
    const title = features[n-1].split('|')[1]?.trim()
    assert(title && !title.startsWith('-') && title !== '機能', '機能一覧の参照行を確認 ' + n)
    topics.set(n, {n, title, rows: []})
  }
}

const sources = new Map()
function source(ref) {
  const [,file,line] = /^(src\/[\w./-]+\.rs)(?::([1-9]\d*))?$/.exec(ref) || []
  assert(file && !file.includes('..'), ref)
  if (!sources.has(file)) sources.set(file, lines(file).length)
  if (line) assert(+line <= sources.get(file), ref)
  return file + (line ? '#L' + line : '')
}
const testFns = new Set()
// GPUI の試験には src/transfer など両版で共有するファイルも含まれる。
for (const f of fs.readdirSync(path.join(root, 'src'), {recursive: true})) {
  if (!f.endsWith('.rs')) continue
  for (const match of read('src/' + f).matchAll(/\bfn\s+(\w+)\s*\(/g)) testFns.add(match[1])
}
const ids = new Set()
const groups = new Map()
const rows = audit.body.map(([id,cat,title,status,base,note,normal,gpui,refs,test]) => {
  assert(/^GP-\d\d-(?:A)?\d\d$/.test(id) && !ids.has(id), id)
  ids.add(id)
  if (!id.includes('-A')) {
    // 旧台帳の05-11はWPFのキー名。比較表では通常版の割り当てを見出しに使う。
    const oldTitle = id === 'GP-05-11' ? 'Ctrl＋Tのタグ編集' : title
    assert.deepEqual(old.get(id), [cat, oldTitle], id)
    old.delete(id)
  }
  assert(statuses.includes(status) && [base,note,title,cat].every(s => s.trim()), id)
  for (const ref of [normal, gpui]) ref.split(' ').forEach(source)
  if (test) assert(testFns.has(test.split('::').at(-1)), test)
  const row = {id,cat,title,status,base,note,normal,gpui,test}
  const code = id.slice(3,5)
  if (!groups.has(code)) groups.set(code, {code,cat,rows:[]})
  assert.equal(groups.get(code).cat, cat, id)
  groups.get(code).rows.push(row)
  const nums = refs.split(' ').map(Number)
  assert.equal(nums.length, new Set(nums).size, id)
  for (const n of nums) {
    assert(topics.has(n), id + ' ' + n)
    topics.get(n).rows.push(row)
  }
  return row
})
assert.equal(old.size, 0, [...old.keys()].join(', '))
for (const t of topics.values()) assert(t.rows.length, t.title)
const count = (a, status) => a.filter(r => r.status === status).length
function stats(a) {
  const [e,d,p,n,v,x] = statuses.map(s => count(a,s))
  return {e,d,p,n,v,x, total:a.length-x, accepted:e+d, gaps:p+n, left:p+n+v}
}
const rate = (k,n) => n ? (100*k/n).toFixed(1) + '%' : '—'
const frac = (k,n) => k + ' / ' + n + '（' + rate(k,n) + '）'
const all = stats(rows)
const topicList = Array.from(topics.values())
const primary = topicList.filter(t => t.n < 182)
const extra = topicList.filter(t => t.n >= 182)
function topicStatus(t) {
  const a = stats(t.rows)
  if (!a.total) return skip
  if (a.gaps) return '差あり'
  return a.v ? check : done
}
const results = primary.map(t => ({status:topicStatus(t)}))
const major = stats(results)
const table = (head, data) => ['| ' + head.join(' | ') + ' |', '| ' + head.map(()=>'---').join(' | ') + ' |',
  ...data.map(row => {
    assert.equal(row.length, head.length)
    return '| ' + row.map(x=>String(x).replaceAll('|','\\|')).join(' | ') + ' |'
  })].join('\n')
const refs = (text,kind) => text.split(' ').map((r,i,a) =>
  '[' + kind + (a.length>1 ? i+1 : '') + '](../../' + source(r) + ')').join(' ')
const link = r => '[' + r.id.slice(3) + '](gpui-feature-details.md#' + r.id.toLowerCase() + ')'
const topicTable = items => table(['機能一覧','判定','対応＋方式差 / 対象','実装差','要検証','該当する比較ID'], items.map(t => {
  const a = stats(t.rows)
  return ['[' + t.title + '](../feature-matrix.md#L' + t.n + ')',topicStatus(t),
    a.total ? a.accepted + ' / ' + a.total : '—', a.gaps,a.v,t.rows.map(link).join(' ')]
}))
const groupList = Array.from(groups.values())
const categories = table(['分類','対象','対応','方式差','部分対応','未対応','要検証','対象外','完了率','残件'], [
  ...groupList.map(g => {
    const a = stats(g.rows)
    return ['[' + g.code + ' ' + g.cat + '](gpui-feature-details.md#group-' + g.code + ')',
      a.total,a.e,a.d,a.p,a.n,a.v,a.x,rate(a.accepted,a.total),a.left]
  }),
  ['**全体**',all.total,all.e,all.d,all.p,all.n,all.v,all.x,rate(all.accepted,all.total),all.left]
])
const compact = items => table(['ID','操作','判定','通常版の動作・比較条件','GPUI版の動作・差分・確認点'],
  items.map(r => [link(r),r.title,r.status,r.base,r.note]))
const summary = `# 通常版とGPUI版の機能比較

2027-01-03　main \`b450b46\`　通常版 FastExplorer.exe（egui）から FastExplorerGpui.exe への移植

[操作別の全${rows.length}行](gpui-feature-details.md) ・ [絞り込み用CSV](gpui-feature-comparison.csv) ・ [実装差](#gaps) ・ [検証待ち](#checks) ・ [大項目](#topics)

**操作単位の移植完了率は ${frac(all.accepted,all.total)}。残り${all.left}件のうち、実装に差があるのは${all.gaps}件、検証待ちは${all.v}件。**
これは操作を同じ重みで数えたソース比較。残工数や実機試験の合格率は示さない。例えば、分割線のダブルクリックと複数フォルダーの結合は各1件になる。

| 判定 | 件数 | 判定基準 |
| --- | ---: | --- |
| 対応 | ${all.e} | 同じ操作目的と主要な処理経路を確認。すべての境界条件を実機で保証するものではない |
| 方式差 | ${all.d} | 入口や実装が異なっても同じ目的を果たすと今回判断したもの。下の一覧で個別に確認可能 |
| 部分対応 | ${all.p} | 操作できるが対象・条件・手順の一部に差がある |
| 未対応 | ${all.n} | 通常版の当該操作に相当する経路をGPUI版で特定できなかった |
| 要検証 | ${all.v} | 経路の有無だけでは判断できず、環境・組合せ・結果の比較を要する。未実装とは断定しない |
| 対象外 | ${all.x} | 常駐など通常版で廃止済み、通常版に対応する基準がない、配布形態の対象外など。分母から除外 |

- 分母は [既存の操作台帳](current-feature-comparison.csv) の${original.length}行に追加${rows.length-original.length}行（IDに A）を足し、対象外を引いた${all.total}件。分子は対応と方式差の合計。方式差を含めない場合は ${frac(all.e,all.total)}。部分対応に半点は与えていない。
- 残件は部分対応＋未対応＋要検証。複数の操作差が同じ修正で解消する場合がある。実装差と検証待ちを重複計上せず、差が判明した行は実装差に分類した。
- 通常版の現行機能を基準とする。旧台帳のWPFとの差分判定、P0・P1の課題数、テスト数は完了率に転用していない。GPUI独自の追加機能による加点もない。
- 各分類名から両版の参照先と操作条件へ移動できる。CSVの比較IDは GP- 付き。本文の短いIDはこの接頭辞を省略した。

## 優先して確認したい違い

1. **保存先と引き継ぎ**　共有JSONの初回取り込みと専用設定での再起動はできる。お気に入りや設定の共有先への書き戻し、既存の列幅DBや個人タグの引き継ぎに差がある。通常版と交互に編集する前に、どこまで共有するかを決める必要がある。[保存の調査](gpui-reaudit-storage.md)
2. **転送と仮想一覧**　複数の同名フォルダーの結合には対応範囲がある。新規項目との混在、ネットワーク、外部アプリとの移動時の元データの扱いを優先して確認する。通常の一覧で使える矩形選択は、タグ結果とごみ箱では使えない。[既存の転送・タグ試験](gpui-reaudit.md)
3. **日常の入力とタブ**　通常版で最後のタブを残す[Ctrl+W](gpui-feature-details.md#gp-08-a38)は、GPUI版ではペインや窓を閉じる。[Ctrl+Tab](gpui-feature-details.md#gp-05-12)は折りたたんだグループを展開する。[タグ結果でのAlt+Enter](gpui-feature-details.md#gp-17-a46)がプロパティを出さず開く処理へ進む点や、[ごみ箱での修飾キー付きDelete](gpui-feature-details.md#gp-10-a44)も優先して実窓で確認したい。
4. **実環境**　物理マウス、IME、OneDrive、外部ドロップ、支援技術での読み上げは関連する自動試験があっても実際の組合せを確認する。性能値は[別の同一PC比較](gpui-performance-comparison.md)を参照。

## 分類別の進捗

${categories}

<a id="topics"></a>

## 機能一覧から見た進捗

[既存の機能一覧](../feature-matrix.md)の主要${primary.length}項目では対象外${major.x}項目を除き、関連する全操作が対応または方式差なのは **${frac(major.e,major.total)}**。差あり${count(results,'差あり')}項目、検証待ちのみ${major.v}項目。

関連操作に1件でも部分対応・未対応があれば「差あり」とした。次に要検証を優先し、すべて対象外の項目は除外した。たとえば通常の行選択が使えても、ごみ箱の矩形選択まで揃うとは限らない。一つの操作が複数の大項目に関係するため、この表の行ごとの件数は合算しない。

${topicTable(primary)}

### 機能一覧の追加確認項目

次の${extra.length}項目は主要項目の分母に加えていない。対応する操作IDは操作単位の集計に一度だけ含む。

${topicTable(extra)}

<a id="gaps"></a>

## 実装差のある${all.gaps}件

### 未対応 ${all.n}件

${compact(rows.filter(r=>r.status===missing))}

### 部分対応 ${all.p}件

${compact(rows.filter(r=>r.status===part))}

<a id="checks"></a>

## 検証待ち ${all.v}件

${compact(rows.filter(r=>r.status===check))}

## 完了に含めた方式差 ${all.d}件

${compact(rows.filter(r=>r.status===alt))}

## 対象外 ${all.x}件

${compact(rows.filter(r=>r.status===skip))}

## 調査範囲と更新方法

### 今回再実行した自動試験

比較基準のコミットで通常版4件、GPUI版5件が成功。いずれも個別機能の試験で、両画面の操作を直接突き合わせる試験ではない。以下のコマンドで同じ試験を選べる。

\`\`\`powershell
cargo test --offline --locked --bin FastExplorer -- cycling_skips_closed_groups_and_closing_last_member_prefers_its_neighbor tab_header_double_click_locks_and_protects_the_selected_tab closed_tabs_keep_twenty_locations_without_file_lists sorted_marquee_rejects_name_and_scrollbar_and_commits_only_on_release
cargo test --offline --locked --no-default-features --features gpui --bin FastExplorerGpui -- moving_active_tab_and_changing_group_preserve_its_identity closed_group_metadata_survives_until_last_member_leaves_history tag_context_keeps_selected_rows_and_never_offers_bin_commands recycle_headers_preserve_exact_targets_and_anchor_after_filtering creation_keys_match_the_existing_file_manager
\`\`\`

### 判定と再集計

- 比較対象は台帳の操作と今回分解した補足操作。ソースと[既存の試験記録](gpui-reaudit.md)を照合した。今回すべての操作を実画面で再試験したわけではない。実機で未確認の成功を前提とせず、判定に影響する未確定条件を検証待ちに残した。
- 通常版の参照先は既存台帳の経路を基に現行ツリーと照合し、古い行番号を除いた。比較条件には旧台帳の再現手順も利用した。参照リンクは実装・分岐を調べる入口で、未対応行は近い操作の経路を示す。CSVには${rows.filter(r=>r.test).length}行に関連テスト名の例を付けた。テストが対象とする範囲は行全体と一致しない場合がある。
- 再検証では両版の設定を隔離し、同じ初期条件で比較する。削除・置換・移動には専用の合成データだけを使う。元と先の内容、選択、再起動後の状態も確認する。
- 判定は [CSV](gpui-feature-comparison.csv) で編集する。機能一覧の行番号は比較時点の見出しに対応するので、一覧を変更したら対応関係も見直す。リポジトリ直下で \`node docs/port-audit/scripts/gpui-comparison.cjs\` を実行して2つの表を更新する。末尾に \`--check\` を付けると、再生成せず整合性を検査する。比較対象を更新するときは生成スクリプトの基準日・コミットと要約も見直す。
`
const details = `# 通常版とGPUI版の操作別比較

[集計・判定基準・実装差の一覧](gpui-feature-comparison.md) ・ [全行のCSVと関連テスト例](gpui-feature-comparison.csv)

通常版はegui。条件欄には通常版の動作または比較時に試す操作を記載した。要検証行の確認点は今後の試験条件。各行の「通常」「GPUI」は、共通処理を含むソースへのリンク。参照先は比較時点の行番号で示す。

${groupList.map(g => '[' + g.code + ' ' + g.cat + '](#group-' + g.code + ')').join(' ・ ')}

${groupList.map(g => `<a id="group-${g.code}"></a>

## ${g.code} ${g.cat}

${table(['ID','操作','判定','通常版の動作・比較条件','GPUI版の動作・差分・確認点','参照先'], g.rows.map(r => [
  '<a id="' + r.id.toLowerCase() + '"></a>' + r.id.slice(3),r.title,r.status,r.base,r.note,
  refs(r.normal,'通常') + ' ' + refs(r.gpui,'GPUI')
]))}`).join('\n\n')}
`
for (const [file, body] of [[name + '.md', summary], ['gpui-feature-details.md', details]]) {
  if (process.argv.includes('--check')) assert(read(dir + file) === body, file + ' を再生成してください')
  else fs.writeFileSync(path.join(root, dir, file), body)
}
console.log({rows:rows.length, groups:groups.size, topics:topics.size, ...all, rate:rate(all.accepted,all.total)})
