// 初回のCSVは不変。判定を変えたIDだけを差分として保持する。Node.js標準機能だけで再集計する。
const fs=require('node:fs'), path=require('node:path')
const dir=path.join(__dirname,'..')
const read=name=>fs.readFileSync(path.join(dir,name),'utf8').replace(/^\uFEFF/,'').trimEnd()
const save=(name,body)=>fs.writeFileSync(path.join(dir,name),body+'\n')
const records=read('feature-comparison.csv').split(/\r?\n/).map(line=>line.slice(1,-1).split('","').map(s=>s.replaceAll('""','"')))
const header=records.shift()
const [done,unproven,partial,absent,broken,different,external,out,review]=['完全対応済み','実装済み・検証不足','部分対応','未対応','動作不良','意図的な仕様変更','実環境でのみ検証可能','Rust版では不要','判断保留']
const convert={'完全対応':done,'部分対応':partial,'仕様差異':partial,'未対応':absent,'動作不良':broken,'意図的変更':different,'環境依存':external,'未確認':unproven,'Rust版独自':out,'対象外':out}
const rows=records.map(c=>{
 if(c.length!==header.length||!convert[c[5]]) throw Error(c[0])
 const [id,cat,name,wpf,rust,initial,level,gap,steps,p,ws,rs,evidence,action,,missing]=c
 return {id,cat,name,wpf,rust,initial,gap,p,rs,status:convert[initial],steps,action,missing,proof:evidence,commits:[],ui:level.includes('実画面確認'),auto:evidence.includes('（成功）')}
})
const byId=new Map(rows.map(r=>[r.id,r]))
if(rows.length!==417||byId.size!==417) throw Error('監査原本の変更を確認してください')
const main=rows.filter(r=>r.status!==out)
const major=main.filter(r=>[2,3,4,5,6,7,8,9,10,11,12,13,17,18,23,24].includes(+r.id.slice(0,2)))
const count=(a,f)=>a.filter(f).length
const rate=(k,n)=>n?k+' / '+n+'（'+(k*100/n).toFixed(1)+'%）':'対象なし'
if(main.length!==403||major.length!==295||count(main,r=>r.ui)!==102||count(main,r=>r.auto)!==296)throw Error('初回と集計基準が異なります')
function update(ids,status,hash,proof,method='',action=''){
 for(const id of ids.split(' ')){
   const r=byId.get(id)
   if(!r)throw Error(id)
   r.status=status
   if(hash)r.commits.push(hash)
   r.proof=proof
   r.action=status===done?'完了':action||r.action
   if(method.includes('T'))r.auto=true
   if(method.includes('U'))r.ui=true
 }
}
const prior=[
['17-15','4199e25','別接続でIDが再利用された場合の更新拒否'],
['10-14','34398f6 5bd650b','混在選択とShell送出直前の差替え拒否'],
['13-14','12862a1','上書きの本文と代替ストリーム照合・巻き戻し'],
['10-15','c959df7','競合ファイルのハンドル保持と最終照合'],
['12-07','d1c1c76','メニュー表示前に削除対象を固定し変更時は拒否'],
['11-11','4ccf100','タブ転送先の実体、祖先、追加権限を確認'],
['13-07','bc0035a','入力のリンクと差替えを検査。日時を戻した同一長編集は対象外',partial],
['02-15','bf37662','実属性を使った全列挙方式の比較'],
['05-05','0149d0d','フォーカスと対象世代・リピートの保護'],
['17-06','2b23def','表記混在とロールバックのSQLite試験'],
['23-13 23-18','f4e9832','バックアップ付き所属修復、窓配置とタブ別の競合試験'],
['06-15 07-04 09-09 09-12','fa6b92e','監視中の実改名、F5と左右の表示・D&D入力の試験'],
['05-11','3039a62','Ctrl+Tは新規タブを維持。タグ編集はCtrl+K',different],
['14-15','3039a62','現在タブ・別タブ・管理の入力を区別'],
['22-01 22-02 22-03 22-05 22-06','a7dbf45','AccessKitで可視行を公開。Windowsの各パターンは個別検証が必要',partial],
['22-08 22-09','','実IME、読み上げ、イベント観測を要する',external,''],
['24-15','bf854e2','再開情報の世代・排他は実装。パッケージ更新は未確認',partial],
['02-05','9326a2c','コンテンツ専用の仮想化表示を追加'],
['05-07 05-09','78b850a','現在行移動、見出し開閉と一括選択を試験'],
['05-13 08-02','273d0c5','見出しのキーボード移動と追加位置・所属を試験'],
['06-10','b8b8fa9','変換イベントは合成のみ',external],
['06-16','b8b8fa9','監視通知と改名完了の順序を検査'],
['07-14','33961c4','検索完了前の戻るは待機を取り消す'],
['07-15 15-11 15-14','33961c4','期限切れと拒否を模擬。許可済みの共有が必要',external],
['07-52','ce2a79b','コマンド欄の絶対パスを直接処理'],
['07-54 10-55','ce2a79b','引数なしの現在地を追加。引数と操作元に制限あり',partial],
['09-02 09-08','02f9d61','非表示の右タブの再開と左右の転送を検査'],
['09-15','02f9d61','反対側のフォーカスと更新先を検査',unproven],
['10-04','f303503','改名先の衝突・元と親の置換を検査'],
['10-19 10-20 10-21 10-24','ab68f14 5211a9b','結合の親を再照合し、履歴制限を表示。Shell内部の部分結果に制約',partial],
['11-06','c1f3e17','タブ・クリップボードが変わると貼り付けを中止'],
['11-08','0890d92','名前列とグループ見出しのヒット試験'],
['11-01 11-12 11-13','0890d92','OLE形式の合成試験。別プロセスとの実操作は未確認',external],
['12-10','5490bc5','タグ結果の対象を固定。操作は一部のみ',partial],
['12-03 12-13 12-14','a8ee773','候補とShellへの引き渡しを検査。拡張の起動未確認',unproven],
['13-05','a8f9a3f','ZIPの互換モードとUnicode明示指定を試験'],
['15-08','1ae9984','初回と割当変更時の期限判定を検査'],
['16-14','fd37b94','表示中の状態を定期更新。実アカウントは未検証',external],
['17-09','96d7dc8','列・選択と並べ替えを実装。一括操作等が不足',partial],
['17-13 23-10','2e09a1e','DB使用中の対象再照合と再試行。継続的な競合に制約',partial],
['17-14','2e09a1e','同名で新規作成した場合の関連付け継承を試験'],
['18-08 18-11 18-13','85fd068','絞り込み後の選択対象と監視通知を検査'],
['23-15','b0097a2','未知の原本を保ち別のフォルダーに救出・再読込'],
['24-02','5210287','パス指定時は通常設定のタブを変更しない',different],
['24-09 24-13 24-01 24-05','5210287 793a867','実デスクトップの初回表示、格納、待機交代、完全終了',done,'TU'],
['24-14','5210287','終了照会の模擬試験のみ',external],
['12-15','9326a2c','7表示を列挙。独自ソートとグループ表示に差',partial,''],
['24-17','3d2bbf8','言語切替の再起動時にも比較基準を引き継ぐ',different]
]
for(const [ids,h,n,s=done,m='T'] of prior)update(ids,s,h,n,m)
byId.get('23-18').commits.push('3d2bbf8 793a867')
for(const r of rows)r.before=r.status
// f8f327f までの追加判定。初回の実画面・関連試験の証跡は取り消さない。
// 変更は判定と同じIDで追跡する。再検証のみの行には無関係なコミットを割り当てない。
const links = [
  ['13-08 13-21','0ad6126'],
  ['07-02','e48e1ae'],
  ['15-10','ff1ab90'],
  ['11-16','8f89af4'],
  ['02-13 03-01 03-05 03-06 23-06 23-07 23-08','99403f6'],
  ['18-01 18-07 18-12','9d1b5d9'],
  ['05-12 08-05','ea63fa1'],
  ['08-18 11-07','5b87107'],
  ['09-01','c896d30'],
  ['05-08','a28f895 d6f5544'],
  ['02-03 02-09 02-17 03-13','6c127fe'],
  ['07-06 12-25','695ab61'],
  ['12-05 12-18','256505d'],
  ['11-03','b40fe67'],
  ['10-05 10-06 10-52 21-06 21-07 21-08','2a1d352'],
  ['07-53','7a3d244'],
  ['21-03 21-04','2a1d352 7a3d244'],
  ['05-14','1639b91'],
  ['19-02 21-02','2a1d352 5738934'],
  ['19-06 19-08 20-04 20-06 22-10','5738934'],
  ['19-14','2a1d352 adc5bfd'],
  ['19-15 19-17','adc5bfd'],
  ['17-01 17-02 17-04 17-05 17-16','ba01f82'],
  ['17-07','ba01f82 d6f5544'],
  ['03-12 12-10 17-09','d6f5544'],
  ['20-13 22-01 22-02 22-03 22-05 22-06 22-07 22-08 22-09','6bcde3d'],
  ['08-09 08-15 09-11 12-24','a9784aa'],
  ['04-16','']
]
const fixes = new Map()
for(const [ids,hashes] of links) for(const id of ids.split(' ')){
  if(!byId.has(id)||fixes.has(id)) throw Error('変更IDの重複または不一致 '+id)
  fixes.set(id,hashes)
}
function now(ids,state,proof,method='T',action=''){
  for(const id of ids.split(' ')){
    if(!fixes.has(id)) throw Error('変更履歴の指定が必要 '+id)
    update(id,state,fixes.get(id),proof,method,action)
    byId.get(id).current=true
  }
}
now('13-08 13-21',done,'分割公開中の後発同名・中断で自分の公開済み片だけ巻き戻す。archive::volumes')
now('02-13',done,'共有指定なしでもタグ列を表示。状態列はクラウドのみ。columns')
now('03-05',done,'共通のWidthを読み込み、フォルダー固有値を優先。columns::shared')
now('23-06',partial,'Widthの単独指定に対応。特殊列は通常の詳細と異なる','T','特殊列も含む往復検証と永続化範囲の確定')
now('03-01 03-06 23-07',partial,'24 DIPまで縮小可能。名前列は編集のため最小120、DBの端数は丸める','T','小数の保存と履歴の保持順、名前列の編集下限を検討')
now('23-08',partial,'復元時の読み込み失敗を通知。settings','T','書込失敗時も上書き競合を防ぎ再投入できるか検討')
now('07-02',done,'親ボタンでドライブ直下からホームに移動。navigation')
now('05-12 08-05',done,'畳んだグループを飛ばす巡回と、閉じたグループ内の隣接タブを確認。app')
now('08-18',done,'切替を700msとし、699ms以前の静止と切替後の転送元を確認。file_drop')
now('11-07',done,'GetSystemMetricsForDpiの水平・垂直距離を使う。view::file_drag')
now('11-03',unproven,'WM_CLIPBOARDUPDATE購読で再描画。通知ハンドラで内容を取得しない','','別プロセスで差し替えた直後の表示と解除を確認')
now('12-05',done,'複数選択で開くを省く。通常・よく使う操作の候補を検査。context_menu')
now('12-18',unproven,'ごみ箱の余白に更新を追加。削除操作とは別経路','','専用環境で余白メニューから更新し選択を確認')
now('18-01 18-12',done,'通常列挙中の保留・仮想場所への遷移・改名後の絞り込み維持。app')
now('18-07',unproven,'内部空白・全角空白の文字列を使った試験。実IMEは別','T','実IMEの確定から再検索まで確認')
now('09-01',partial,'初回分割で通常の場所を右に複製。既存の右ペインを優先','T','仮想場所やロックをどこまで初期状態として複製するか検証')
now('15-10',done,'同じ探索を共有し最大2本。待ち行列16件、待機込み45秒。network::tests')
now('05-08',done,'左右40 DIP、ページ単位移動。タグ一覧でも選択保持を確認')
now('11-16',done,'不在の項目を飛ばして次のリンクを作成。shell::shortcut')
now('04-16',unproven,'通常3、ホバー6 DIPのつまみ、操作領域とレイアウトの合成試験','T','実機で拡大率と明暗、ドラッグ時の見え方を比較')
now('17-01 17-02 17-04 17-05 17-16',done,'新しいDBだけ標準タグを作成。同名のキー区別、アルファ・負の順序、単件の反転と引用符のある旧パスを検査。tags::sqlite')
now('17-07',partial,'全件への付与と解除を明示。選択・親・定義を照合','T','混在時にWPFと同じ単一の反転操作を併設するか判断')
now('12-10 17-09',partial,'複数選択、矩形、ドラッグでのコピー、タグ一括操作、プロパティ、ごみ箱の対象保護。app::tag_view','T','Shell全項目・外部ドロップや切取済みの同一親への貼付けは通常一覧を使用。実体保護を維持して共通化を検討')
now('03-12',partial,'名前の直後に420 DIPのフルパス列。並べ替え、幅変更と再読込時の保持','T','タブの再生成・再起動後の専用列保存が未対応')
now('02-03 02-09 02-17',done,'タイルの更新日とサイズ、ドットファイルの種類、実測幅による省略ヒント。entries・view::grid')
now('03-13',done,'Unicodeの十進数字分類をグループ見出しに使用。app::groups')
now('07-06',partial,'ルートと現在地・親を優先。極端に狭い場合は独自の幅判定','T','異なるDPIでの省略位置を確認')
now('08-09 08-15 12-25',done,'縦末尾の挿入と端送り、タグのヒント、パンくずの省略先を検査。view::tabs・breadcrumbs')
now('09-11 12-24',unproven,'分割線のドロップと余白操作を追加。縦横の追加ボタン右クリックを検査','T','実ドラッグとネイティブメニューの最終操作を確認')
now('20-13',done,'複数選択時に主行の枠を表示。詳細一覧の描画試験')
now('07-53 10-05 10-06 10-52',done,'組み込み別名、表示言語での作成名と連番・安全な短い日付。commands・language')
now('19-02 19-08 19-14 19-15 19-17 20-06',done,'言語判定、背景の小数精度、日時見本、タブ配置と複数チェック。preferences・background')
now('19-06 20-04',partial,'任意の3色とOSのコントラスト配色に対応。暗色は固定色も使用','T','明暗切替・OSへの追従・複数窓の実機確認')
now('21-02 21-03 21-04 21-06 21-07',partial,'別名、引数エラー、入力例、日時と単位などを8言語で補強。Measure-LanguageCoverage','T','辞書外と動的な文、地域設定と表示言語が異なる場合を確認')
now('21-08',unproven,'翻訳を追加。欠落検査は画面上の切れを保証しない','T','各言語で最小幅の設定・ダイアログを確認')
now('22-01',done,'詳細のID・名前と行キーを実際のUIAで取得。Test-DesktopAutomation','TU')
now('22-02 22-03 22-06',partial,'DataGrid・Selection、行のSelectionItem・ScrollItemと見出しのInvokeを確認。Select、並べ替え、RangeValueでの末尾移動に成功','TU','アダプターにGrid・Table・Scroll・VirtualizedItem等の制約。複数選択と非表示行の提供方法を検討')
now('22-05 22-07',partial,'タブ・ナビゲーションの役割と操作を追加。実UIAからタブ選択成功。全フォーカス順・開閉は未確認','T','Tab巡回と展開パターンを実機確認')
now('22-08 22-09',external,'編集欄等のIDを公開。実IME・読み上げ・通知の評価が残る','T','専用環境でValueと日英入力、ナレーターで選択変更を確認')
now('22-10',unproven,'システム色を使用し設定変更時に再取得。実コントラストテーマ未確認','T','設定の異なる専用環境で文字・選択・入力欄を確認')

now('05-14',done,'コマンド欄のF1と分割中のCtrl+L/R。候補・IMEと衝突せずペインを選ぶ。desktop::tests::command_keys')
// 監査で優先度を付けなかった項目は後から母数に足さない。
if(count(rows,r=>r.current)!==fixes.size)throw Error('判定と変更履歴の件数が不一致')
// f8f327f 時点の判定を前回値として固定。過去の試験やコミットの根拠は残す。
for(const r of rows) {
  r.before=r.status
  r.current=false
}
function p1(ids,status,hash,proof,action='',method='T'){
  for(const id of ids.split(' ')){
    const r=byId.get(id)
    if(!r || r.current || r.p!=='P1' || r.before===done)throw Error('P1の残件ではありません '+id)
    update(id,status,hash,proof,method,action)
    r.current=true
  }
}
p1('07-54',done,'8cfe0b0 0109bde','openは現在地または指定先をexplorer.exeに1引数で渡す。従来のexplorer選択表示も維持。shell::terminal')
p1('09-15',done,'910f25a','両一覧でTab・逆順移動、更新先、削除確認に表示する名前、閉じた後の入力先、同時押しを検査。desktop::tests::split')
p1('22-05',partial,'910f25a','左右のTab順と逆順を確認。非アクティブ側から開く9種類のダイアログで巡回、背面キー遮断、Esc後の復帰を両方向で合成試験','設定の入れ子、実IME、読み上げ時のフォーカスを確認する')
p1('10-19',partial,'5442dad 236ec66','空の木だけの結合でも両方の祖先を固定。元だけの復元・再実行、親差し替え拒否、2種類の継承元での権限復元を検査','権限を復元できない親は残す。異なる所有者とShellに委譲した木を別途検証する')
p1('10-20',partial,'5442dad','固定ドライブ間の探索を最大4,096件・1.2秒に延長。512件以降の競合、空の木、送出直前のリンクと種類の差し替えを検査','上限を超えてWindowsに委譲した結合では子別の確認と履歴は使えない')
p1('10-21',partial,'5442dad','見積もり超過時に今回だけ16,384項目・1 GiBまで拡張可能。予算境界と実コピーのUndo・Redoを検査','1本の木は4,096項目まで。未展開の木やストリームによる超過は事前に分からない')
p1('10-24',partial,'5442dad 77dc351','転送準備、Shellの概算、コピー履歴の記録を表示。中止通知、履歴計算中、置換前、空の親を整理する前の中止を検査','Windowsの通知がない間は即時停止できない。Shell内の部分結果や長時間の実転送中の中止は追加確認する')
p1('10-55',partial,'6294a5d','別の親からのコピーに加え、現在地配下の既存フォルダーにmkdir・touchで作成可能。確認、親差し替え拒否、Undo・Redoを検査','中間フォルダーの自動作成、現在地の範囲外への新規作成、一覧外の移動・削除は制限する')
p1('12-03 12-13 12-14',unproven,'0c98d22','同名候補・遅いサブメニュー・独自描画・共有のコマンド範囲を検査。shell::menu','第三者の拡張、実アプリの起動と背景メニューの動作を専用環境で確認する')
p1('12-10',unproven,'901acf4','通常一覧と同じテーマ付きShell拡張、アプリ候補、従来メニューを接続。タグ解除、複数親、消失・差し替えの検査を維持','タグ結果から第三者のShell拡張を実際に呼び出したときの表示と実行を検証する')
p1('17-09',partial,'901acf4','複数選択とメニューに加え、外部ドロップを実フォルダーの名前セルで受け付ける。差し替え時の転送拒否とOLE応答を検査','外部アプリとの実ドラッグ、タグ結果からのF2・完全削除は未対応または未確認')
p1('13-07',done,'72024e1','ZIPと通常・ソリッド7zでリンク差し替えと同じ長さの編集を検査。NTFSの変更日時も同じハンドルで確認。archive::input')
p1('17-13',partial,'99f16ad','実ファイルの移動・Undo・Redoで割当日時を維持。SQLite競合が4秒を超えた場合、子孫・割当が待機中に変わった場合を検査','個人用タグとShellの完了通知だけで移動した項目の再試行は対象外')
p1('23-10',partial,'99f16ad','履歴から対象を確認できた移動は保存待ちがなければ合計約30秒まで再試行。別接続によるロックと終了時の連続保存の順序を検査','通常のタグ編集や別の保存依頼がある場合は待機を延長しない')
p1('22-02',partial,'af6428d','行とセルの表示順の番号を公開。実画面のControlTypeはDataGridで一覧のパターンはSelectionのみ','標準のGrid・Table・GridItem・TableItemはWindowsアダプターの対応が必要','TU')
p1('22-03',done,'af6428d','実UIAでSelectionItemのSelect、AddToSelection、RemoveFromSelectionを実行しSelectionで2行と解除後の1行を照合。反対ペインへの影響なし。アダプターは既選択時のSelectと追加を区別しない','','TU')
p1('22-06',partial,'af6428d','1万件でセルの横送りを合成試験。実画面はライト分割とダーク単一の各1,000件でRangeValueから末尾へ移動','非表示行のVirtualizedItemとScrollの対応は依存側に制約あり','TU')
p1('05-11',different,'','Ctrl+Tは新規タブ、Ctrl+Kは選択中の1件のタグを編集。キーの競合がないことを確認','WPFとの違いは操作ガイドに明記。割り当ての変更は仕様判断を要する')
p1('24-02',different,'','明示したフォルダーと追加タブでは、復元の応答が遅れても通常セッションを上書きしないことを確認','フォルダー指定時の保存方針は操作ガイドに明記。変更は仕様判断を要する')
p1('11-01 11-12 11-13',external,'','ShellのIDataObjectと受取処理を同一プロセスで接続。日本語と絵文字2件の順序、拒否・コピー・移動時の応答と送信元の保護を検査','別プロセスのExplorer・送信アプリとの実ドラッグ、長いパスと複数ドライブの混在を隔離環境で検証する')
p1('22-08',external,'','ライト分割・ダーク単一の実画面で絞り込み欄のValueとTextを取得。日本語・英字・絵文字を設定して元の値に復帰','実IMEの変換候補、F2やアドレス欄の編集を確認する','TU')
p1('22-09',external,'','ライト分割・ダーク単一の実画面で選択と追加のイベント、解除時のIsSelected変更を受信。反対側の選択は維持','ナレーターで読み上げ順、重複通知、フォーカス位置を確認する','TU')
// 5c5736c で部分対応だった P1 の12項目。判定を移した行も履歴を残す。
const previousPartial = rows.filter(r=>r.p==='P1' && r.status===partial)
for(const r of rows) {
  r.before=r.status
  r.current=false
}
p1('10-19',partial,'0c00002','元の所有者・グループと作成時の既定値を照合。異なるSID、継承元2種類、個別の権限付き親のShell結合拒否を検査','復元不能な親は残す。別アカウント所有の実フォルダーと大規模なShell結合の動作を確認する')
p1('10-20',partial,'0626ba6','上限に達した木を確認画面から1回だけ追加比較。子の競合と順序、元の差し替え、中止、再確認前の転送禁止を検査','追加の16,384訪問・30秒でも比較できない木はWindowsで結合し、子別の選択とUndoは使えない')
p1('10-21',partial,'71b15ad','固定ドライブの未展開部分も約150msを目安に事前集計。単独と結合の両方で256 MiB境界・中断を検査。操作全体の拡張は16,384項目・1 GiBまで','1本の木は4,096項目まで。ストリーム、時間切れ、ネットワークなどの超過は事前に判別できない場合がある')
p1('10-24',partial,'07fce20','実Shellで一時ファイル3件中2件目の照合中に中止。確定した1件だけを公開し、未検証のコピーをUndoから除外。元3件を保持','単一の長時間転送でWindowsの通知が来ない間は即時停止できない。複数ドライブ混在時の中断を実測する')
p1('10-55',partial,'0241565','mkdir・touchで相対パス先頭の親参照、絶対パス、親の環境変数を受け付ける。別の既存フォルダーへの作成、確認取消、同名保護、Undo・Redoを検査','中間フォルダーの自動作成、リンク経由の作成、一覧外の移動・改名・削除は制限する')
p1('17-09',unproven,'18c8567 551b050','複数選択・列操作・フォルダーへの外部ドロップに加え、行内F2とShift+Deleteに対応。異なる親の同名ファイル、表示世代、選択変更、親差し替えを検査','外部アプリからの実ドラッグと、実画面での名前変更・完全削除の組合せを確認する')
p1('17-13',partial,'b80e6d9','履歴で確認済みの親と同じ移動先を指す子の完了通知も再試行。別の移動先・履歴のない単独通知を拒否','個人用タグと移動先の同一性を検証できない通知は遅延反映しない')
p1('22-02',partial,'a9e4213','実画面で行・セル・列見出しの位置と総数を確認。タグ表示5列、非表示4列のどちらでも一致','Grid・Table・GridItem・TableItemはWindowsアダプターで未提供','TU')
p1('22-05',unproven,'0769133','両ペインと9種類のダイアログに続き、言語候補・再起動確認・保存エラーからのフォーカス復帰とTab移動を合成試験','実IMEとナレーター使用時のフォーカス位置・順序を確認する')
p1('22-06',partial,'a9e4213','1万行で途中への移動と1行送りを合成試験。1,000行の実画面4条件でRangeValueから1行と末尾へ移動','画面外の項目を直接取得するVirtualizedItemと標準のScrollは依存側に制約あり','TU')
p1('23-10',partial,'b80e6d9','通常のタグ定義・割当でも競合時は合計約30秒まで再試行。別接続での変更や同名差し替えを検出し、同じパスの別タグと個人用割当は保護','別の保存依頼や終了時は待機延長を打ち切る。移動元を照合できない操作と個人用タグは拡張対象外')
p1('24-15',partial,'0ee4dc3','独立プロセスでWindowsの再起動登録、引数・フラグの読戻しと解除を確認。専用領域で未使用かつ7日を超えた有効な再開情報だけを回収','Store実更新時の終了照会、操作中の窓、複数窓とトレイの復元はパッケージ環境で検証する')
if(previousPartial.length!==12 || previousPartial.some(r=>!r.current)) throw Error('部分対応の再検査に漏れあり')
// bc67aee で実装済み・検証不足だった P1 の6件。実行した操作と残る条件を分ける。
const previousUnproven=rows.filter(r=>r.p==='P1' && r.status===unproven)
for(const r of rows) {
  r.before=r.status
  r.current=false
}
p1('12-03',done,'6eb21a7','テキストを推奨のメモ帳と推奨外のVisual Studio Codeで開いた。同じ階層のLibreOffice 2件は連番で区別し、ハンドラーとの対応を試験','','TU')
p1('12-10',done,'173d7e9','タグから7-Zipを実行して展開・圧縮内容を照合。親の異なる5件では一括操作を残し、共通のWindowsメニューが使えない理由を表示。消失と差し替えも試験','','TU')
p1('12-13',done,'3b91afe','余白の共有子項目とタグの7-Zipを実画面で展開。無効項目・標準コマンドとの重複を除外。実Shellで遅延後の再展開を確認し、所有者描画とコマンド範囲を試験','','TU')
p1('12-14',done,'','起動時の作業ディレクトリと異なる一覧の余白から従来メニューでテキストを新規作成。再度の作成では既存を保ち (2) が付き一覧に反映','','TU')
p1('17-09',done,'3df6ca1 726bab6 03e9e78','実画面でF2後の選択維持、完全削除、一覧内の実フォルダーへのコピーを確認。別プロセスの通常一覧からのコピーも確認。転送直前のCtrl切替・実体の差し替えを試験','','TU')
p1('22-05',external,'6eb0f4a','完全削除確認で「いいえ」からTabで「はい」、逆順で復帰。タグ管理で実IMEの未確定入力・変換中のTab・逆順・Escと確定後の移動を確認','ナレーターを使用する環境で移動順と読み上げを照合する','TU')
if(previousUnproven.length!==6 || previousUnproven.some(r=>!r.current)) throw Error('検証不足の再検査に漏れあり')

// 通常の既定操作や利用者の領域を変えず、このPCで試せる残件を再検査する。
const previousP1=rows.filter(r=>r.p==='P1' && r.status!==done)
if(previousP1.length!==26)throw Error('前回のP1残件数を確認してください')
for(const r of rows){
  r.before=r.status
  r.current=false
}
p1('06-10',done,'','実機のMicrosoft IMEでF2後に会いへ変換。最初のEnterで改名は継続。追加入力の変換をEscで取り消し、次のEnterで拡張子を保って改名。合成試験も再実行','','TU')
p1('10-09',done,'','Windowsの実ごみ箱で専用2件の後者を直前に変更。成功1件だけのUndo・Redo・再復元に成功し、既存の項目一覧は前後一致')
p1('10-19',partial,'cbaa5d3','個別権限を持つ子を含む実フォルダーで、木全体の委譲と追加比較後の子だけの委譲の双方を検査。移動は事前と送出直前で拒否しコピーの事前検査は成功','権限を復元できない親は残す。別アカウント所有の木と大規模な実転送は未確認')
p1('10-20',partial,'7e12867','追加比較の件数上限でも比較済みの階層は個別の選択と履歴を維持。未完の枝だけをWindowsへ委ね、リンクと差し替えの検査を継続','16,384訪問・30秒の制限を維持。時間切れや最上位の未完では木単位の委譲が残る')
p1('10-21',partial,'5415795','単一ファイルと結合を含むコピーで、通常の集計後に最大512ファイルの名前付きストリームを事前の取り消し上限判定に含める。256 MiBの境界を検査','150msの目安を維持。未検査分やネットワークでは超過を予告できない場合がある。木ごとの上限は4,096項目')
p1('10-24',partial,'3075160 dfa0b63','2つの固定ドライブを使い別ドライブのコピーと同一ドライブの移動を完了、次の移動で中止。結果2件、選択対象、タグ追従、実体、Undo・Redoを照合。直前の同名再利用で移動履歴が欠ける問題も修正','Windowsから通知がない間は即時停止できず、Shell内部の全エラーの個別表示には制限がある')
p1('10-55',partial,'caa59f2 cb394d7 dfa0b63','mkdirは不足する親を含め128階層まで確認して一括作成・取り消し・やり直し。renは別フォルダー内でも元と同じ親で改名。確認待ちの同名出現、差し替え、リンクを拒否','一覧外の移動・削除、リンク経由、一覧外での大小文字だけの変更は制限する')
p1('11-01 11-12 11-13',external,'dfa0b63','C・Dに分けた日本語・絵文字の実ファイルをShellのIDataObjectから受信。同一プロセスでCtrlの2件コピーとShiftの混在転送、削除を要求しない応答、履歴を照合。長いパスはCF_HDROPの合成試験','別プロセスのExplorer・外部アプリとの双方向の実ドラッグと長い実パスを検証する')
p1('16-14',external,'4b02749','表示中の同期・保留中を2秒、不明を5秒、通常を15秒で再確認。24件超で未取得行と古い行を優先し、ファイル変更がない場合の期限と共有フラグを合成試験','実OneDriveで状態のみ変わるときの遅延と負荷、Shell通知による即時反映を確認する')
p1('17-13',partial,'9ad6ca6 5a159a9','大小文字だけの改名も競合時の再試行対象に含め、移動先の実体と実際の表記を照合。子孫の共有タグと割当日時の維持、元の表記への戻りと差し替えを検査','個人用タグと移動先の同一性を検証できない通知は遅延反映しない')
p1('22-08',done,'','実画面でF2の編集欄、アドレス欄、絞り込み欄の入力値とフォーカスを確認。Microsoft IMEの候補変更、Enter・Esc後の値と一覧の反映を照合。音声の確認は22-09で追跡','','TU')
p1('23-10',partial,'5a159a9','SQLiteのロック待ち中の終了要求を125msごとに確認。自動更新・履歴でタグ保存を打ち切らず、競合と順序を検査。照合できる操作の上限は約30秒','終了や後続の保存要求では延長を中止。履歴で照合できない通知や個人用タグの遅延反映は対象外')
p1('24-15',partial,'','別プロセスでのWindows再起動登録・引数の読戻し・解除と、分割や常駐状態を含む窓ごとの再開情報の保存・単回消費・期限切れ回収を再検査','実際のStore更新での終了照会、操作中の窓、複数窓とトレイの復元はパッケージ環境で検証する')
if(previousP1.filter(r=>r.current).length!==15)throw Error('今回の再検査件数を確認してください')
const partialP1=rows.filter(r=>r.p==='P1' && r.status===partial)
for(const r of rows){
  r.before=r.status
  r.current=false
}
p1('10-19',partial,'ee95529','別の親から移動した際に以前の継承権限が残る例を再現。現在の親から権限を再現できない結合元を残し、取り消しと再実行でも保護','別アカウント所有の木と大規模なWindows委譲転送は未確認')
p1('10-20',partial,'10d455f','追加比較の時間切れを制御した試験で、件数上限と同様に完了した階層の選択と履歴を維持。未完の枝だけを一度委譲','16,384訪問・30秒の目安を維持。最上位の比較が終わらない場合は木単位の委譲が残る')
p1('10-21',partial,'f4cc5d6','時間切れ、未検査ストリーム、ネットワークなどの確認不足と確定した超過を区別。単独の木が拡張上限を超える場合の案内も検査','個別の木は4,096項目、拡張後も操作単位で16,384項目・1 GiBが上限')
p1('10-24',partial,'f7616ae','送出直前の照合失敗と利用者の中止を対象パス付きで区別。子のエラーを選択項目から二重に減算しない。2ドライブの中断と履歴も再検査','Windowsの通知がない間の即時中断は不可。個別のエラー例は先頭3件まで')
p1('10-55',partial,'49c115e','一覧外の通常ファイルの同一ボリューム内移動と大小文字だけの改名に対応。確認中の親の交代、同名衝突、キャンセル、取り消しと再実行を検査','一覧外の削除、フォルダーや別ボリュームへの一覧外移動、リンク経由や絞り込みによる非表示の項目は制限')
p1('17-13',done,'13fdb57 c4b727c','履歴と実体を照合した改名・移動で共有と個人用の子孫の割当を更新。所有者別のIDと割当日時、非公開、取り消し・再実行を検査。履歴のない通知では個人用を動かさない。保存競合は23-10で管理')
p1('22-02',partial,'eec3848','タグ検索結果も表と選択行、列見出し・セルを公開。同名の2件をフルパスで区別して選択し、列の巡回順、座標、並び順を合成試験','Grid・Table・GridItem・TableItemはWindowsアダプターで未提供。実際の読み上げは未確認')
p1('22-06',partial,'eec3848','通常一覧に加えタグ検索でも支援技術から縦横の位置指定に対応。1万行の合成試験で中間・末尾・先頭へ移動し、各回の公開ノードは1,000未満','画面外の項目を直接取得するVirtualizedItemと標準のScrollは依存側に制約あり')
p1('23-10',partial,'c4b727c','移動の保存待ち前後で同じ接続のdata_versionを確認。変更がなく共有割当も再照合した同じパスだけ個人用の更新を再試行。別接続の変更は保護','終了・後続の保存で延長は中止。履歴なし、個人用だけのパス、他接続が変更を確定した場合は個人用の遅延反映をしない')
p1('24-15',partial,'7e2b846','常駐直後に失敗した最新の再開情報を次の描画がなくても再試行。2つの子プロセスで分割・常駐状態の復元と二重起動防止、別試験でWindowsの登録と解除を検査','実際のStore更新時の終了照会と複数窓・常駐の復帰はパッケージ環境で確認する')
if(partialP1.length!==10||partialP1.some(r=>!r.current))throw Error('P1の部分対応10件を確認してください')
const checkedPartial=rows.filter(r=>r.p==='P1' && r.status===partial)
for(const r of rows){
  r.before=r.status
  r.current=false
}
p1('10-19',partial,'931936c','事前検査後に別の親の継承権限を持つ子を追加。最初のWindows委譲でも送出前に該当パスを示して拒否し元のデータを維持。4件の実権限試験で確認','別アカウント所有の木と大規模なWindows委譲転送は未確認')
p1('10-20',partial,'931936c','事前と送出前の検査では深さ優先で現在の枝の親を保持。先頭・後続で子の種類の変更を拒否し、正常時とエラー時の親の解放を確認','追加比較は16,384訪問・30秒が目安。最上位が未完の場合は木全体を委譲。扱える深さはパス長や利用可能なハンドルにも依存')
p1('10-21',partial,'edbba7c','明示的な拡張時は単独の木も合計枠を利用。フォルダー1個・空ファイル16,383個の実体で、末尾をロック中は全件保持、解除後は全件の取り消しに成功。小さな木でやり直しも確認','通常は4,096項目・256 MiB、拡張後も16,384項目・1 GiBまで。Windowsに結合を委ねた分は記録しない')
p1('10-24',partial,'475437c','ステータスの要約は3件のまま、詳細で通知128件と超過数、送出前の中止対象を表示。子のエラー・複数グループの集計と4件目の表示、別の通知への切替を試験','通知のない間は中断を待つ。Windowsから届かない結果は未確認のまま。上限を超えた個別パスは保存しない')
p1('10-55',partial,'5179b71','一覧外の同一ボリュームのフォルダー移動で、分割ペイン・ロックタブ・監視・セッションの追従と取り消し・やり直し、同名・自分の配下・入れ替わりの拒否を検査','一覧外の削除や別ボリュームへの移動は制限。既存の木への結合、リンク経由、非表示項目への迂回は許可しない')
p1('22-02',partial,'51bbd56','ごみ箱も6列の表として公開。元の場所・名前・削除日時が同じ行を個別に選択・解除し、列見出し、値、位置と並び順を合成試験','WindowsアダプターにGrid・Table・GridItem・TableItemパターンがない。実際の音声出力は未確認')
p1('22-06',partial,'51bbd56','ごみ箱にも縦横のRangeValueを公開。合成1万行で両軸の末尾まで移動し、最後の行番号と総数を確認。各移動の公開ノードは1,000未満','画面外の項目を直接取得するVirtualizedItemと標準のScrollは依存側に制約あり。実際の音声出力は未確認')
p1('23-10',done,'b7c59be 2691be0','共有・個人用とも確認済みの移動は最大約30秒待機。個人用だけの項目も4秒超の実ロック後に反映。列幅の2秒設定・競合と古い書き込みの拒否を検査。終了・後続保存で延長を中断し、未確認の履歴や変更済みの個人用割当は上書きしない')
p1('24-15',partial,'89418be','Store更新時に処理中のウィンドウだけ終了照会を拒否。両ペインの改名・操作・確認中の保護と解除、非表示テスト窓2つの分離、ログオフ・強制終了の除外を検証','直近の描画状態で判定。実際のStore更新、保存障害時の終了やWM_CLOSEだけが届く場合は未確認')
if(checkedPartial.length!==9||checkedPartial.some(r=>!r.current))throw Error('P1の部分対応9件を確認してください')
const quote=v=>'"'+String(v).replaceAll('"','""')+'"'
const lines=[['監査ID','優先度','カテゴリ','機能','初回判定','前回までの判定','現在の状態','必要な対応','検証方法','結果','コミットID','今回の対応','実画面の根拠あり','関連試験成功あり','初回の差分','初回の未検証事項','初回のRust参照先']]
for(const r of rows){
  const changes=r.commits.length>0 || r.before!==convert[r.initial]
  const how=(r.auto?'関連回帰試験、':'')+(r.ui?'実画面の一部、':'')+'初回の再現条件 → '+r.steps
  if(!changes && r.status!==done) r.proof='初回判定を維持。'+r.gap
  if(r.status===out) r.action='初回から比較母数外。'+r.initial
  if(r.status===done) r.action='主条件を維持'
  r.check=how
  lines.push([r.id,r.p,r.cat,r.name,r.initial,r.before===out?r.initial:r.before,r.status===out?r.initial:r.status,r.action,how,r.proof,r.commits.join(' / ')||'—',r.current?'有':'—',r.ui?'有':'—',r.auto?'有':'—',r.gap,r.missing,r.rs])
}
if(lines.some(row=>row.length!==lines[0].length||row.some(cell=>cell===undefined)))throw Error('CSV列')
fs.writeFileSync(path.join(dir,'current-feature-comparison.csv'),'\uFEFF'+lines.map(a=>a.map(quote).join(',')).join('\r\n')+'\r\n')
const pending=main.filter(r=>r.status!==done)
const md=s=>s.replaceAll('|','／').replace(/[\r\n]/g,' ')
const t=a=>'| '+a.map(v=>md(String(v))).join(' | ')+' |'
const open=['# 残件と次に確認する操作','','[全件と履歴](current-feature-comparison.csv) ・ [集計](final-remediation-ja.md) ・ [実機手順](manual-verification-ja.md)','','完全対応以外の '+pending.length+' 件。表の「初回判定を維持」は今回新しい証拠を得ていない。再現条件はCSVの検証方法を参照。初回の仕様差異は、解消を確認できたものを除き部分対応に含めた。']
for(const [title,states] of [['実装・不具合',[partial,absent,broken]],['実装済みで検証が不足',[unproven]],['環境依存',[external]],['仕様判断・意図的な差',[different,review]]]){
  const group=pending.filter(r=>states.includes(r.status)).sort((a,b)=>a.p.localeCompare(b.p)||a.id.localeCompare(b.id))
  open.push('','## '+title+'（'+group.length+'件）','','| 優先度 | ID | 機能 | 状態 | 結果と制約 | 次の対応 |','|---|---|---|---|---|---|')
  for(const r of group)open.push(t([r.p,r.id,r.name,r.status,r.proof,r.action]))
}
save('remaining-items-ja.md',open.join('\n'))
const totals=['# 監査後の対応状況　2027-01-01','','[監査原本](final-feature-audit-ja.md) ・ [全417件のCSV](current-feature-comparison.csv) ・ [残件](remaining-items-ja.md) ・ [試験記録](remediation.md) ・ [公開判断](release-readiness-ja.md)','','初回はWPF a6c7cf7とRust 8a91342（監査資料fbfaa80）の比較で、前回はRust db52917。今回はWPF 0918f28を参照し、Rust 2691be0 まででP1の部分対応9件を再検査した。SQLiteの同時書き込みと待機時間（23-10）は、共有・個人用タグの延長待機と列幅の2秒設定を確認し、完全対応とした。ほかの8件には制限や未検証の環境が残る。CSVのコミットID欄には確定済みの履歴だけを記載する。その他の項目は前回の判定を維持。初回のファイルは変更していない。','','## 機能単位の推移','','|対象|初回|前回|今回|','|---|---:|---:|---:|']
const isDone=r=>r.status===done
for(const [k,list] of [['全体',main],['主要',major]]){
 totals.push(t([k,...[r=>r.initial==='完全対応',r=>r.before===done,isDone].map(f=>rate(count(list,f),list.length))]))
}
totals.push('','初回と同じく独自13件と対象外1件を除く。主要はカテゴリ02～13、17～18、23～24。完全対応は当該行の主条件を満たしたもの。部分対応・検証待ち・仕様変更を分子に含めない。優先度がない意図的変更20-18も全体に残す。','','- 一部以上の実画面観測は '+rate(count(main,r=>r.ui),main.length)+'（初回102）。','- 少なくとも一つの関連回帰試験に成功した機能は '+rate(count(main,r=>r.auto),main.length)+'（初回296）。','- [言語別の辞書充足率](localization-current-ja.md) は日本語以外の7言語で5,705 / 5,705。実画面での全訳確認は残る。','','実画面と試験の率は初回に対応が判明しているIDと追加で関連付けたIDの和集合。同じIDは1件。前回の実画面結果も含み、機能全体の成功率やコードの網羅率を表さない。初回の参照行番号と試験名は原本に残した。','','## 優先度ごとの監査指摘','','|優先度|初回件数|前回まで完了|今回新規完了|今回対応・再検証（内数）|部分・不良|未対応|検証不足|実機待ち|見送り・保留|未完合計|累計解消率|','|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|')
function cells(list){
  return [[partial,broken],[absent],[unproven],[external],[different,review]].map(s=>count(list,r=>s.includes(r.status)))
}
for(const p of ['P0','P1','P2','P3']){
 const list=main.filter(r=>r.p===p), n=list.length, d=count(list,isDone), b=count(list,r=>r.before===done)
 if(cells(list).reduce((a,b)=>a+b,0)+d!==n) throw Error(p)
 totals.push(t([p,n,b,d-b,count(list,r=>r.current),...cells(list),n-d,rate(d,n)]))
}
totals.push('','今回対応・再検証は試験のみの項目を含む。単独の修正が複数IDに影響する場合もあり、コミット数とは異なる。','','## カテゴリ別','','|カテゴリ|対象|完全対応|部分・不良|未対応|未検証（実機含む）|見送り・保留|対応率|','|---|---:|---:|---:|---:|---:|---:|---:|')
for(const cat of new Set(main.map(r=>r.cat))){
 const list=main.filter(r=>r.cat===cat), d=count(list,isDone)
 const [a,b,c,e,f]=cells(list)
 totals.push(t([cat,list.length,d,a,b,c+e,f,rate(d,list.length)]))
}
totals.push('','再集計はリポジトリ直下で node docs/port-audit/scripts/current.cjs を実行する。判定と追加の証跡はスクリプトのID別の記録で管理。CSVはUTF-8 BOM付き。実行だけで製品や監査原本は変更しない。')
save('final-remediation-ja.md',totals.join('\n'))
