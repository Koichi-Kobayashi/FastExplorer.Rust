// Node.js。PSVは根拠の原稿、結果は実行ログと実画面台帳に限定。件数を手で転記しない。
const fs=require('node:fs'),path=require('node:path');
process.chdir(path.resolve(__dirname,'..'));
const read=f=>fs.readFileSync(f,'utf8').replace(/^\uFEFF/,'');
const lines=f=>read(f).split(/\r?\n/).filter(l=>l.trim());
const md=(f,s)=>fs.writeFileSync(f+'.md',s.trim()+'\n');
const csv=(f,rows)=>fs.writeFileSync(f+'.csv','\ufeff'+rows.map(r=>r.map(s=>'"'+String(s).replace(/^\s*[=+@-]/,"'$&").replaceAll('"','""')+'"').join(',')).join('\r\n')+'\r\n');
const cats='窓の操作/ファイル一覧/列とソート/選択とマウス/キーボード/インライン改名/ナビゲーション/タブとグループ/分割ペイン/ファイル操作/クリップボードとD&D/右クリック/圧縮・展開/ホームとナビペイン/ネットワーク/OneDrive/タグ/検索/設定画面/テーマ・表示/多言語/UI Automation・操作支援/設定・セッション・DB/起動・常駐・終了'.split('/');
const statuses='完全対応 部分対応 未対応 動作不良 仕様差異 意図的変更 Rust版独自 環境依存 未確認 対象外'.split(' ');
const tests=new Map();let suite;
for(const l of lines('measurements/test-list.txt')){
 const start=l.match(/Running (?:unittests )?(\S+)/);
 if(start)suite=start[1];
 else if(l.endsWith(': test')){
 const name=l.slice(0,-6);
 if(tests.has(name))throw Error(name);
 tests.set(name,{suite,name,state:'未実行'});
 }}
for(const src of ['results','shell','tray','native'])for(const l of lines('measurements/'+src+'.txt')){
 const m=l.match(/^test (\S+) \.\.\. (ok|ignored|FAILED)(.*)/);
 if(!m)continue;
 const t=tests.get(m[1]);if(!t)throw Error(l);
 if(t.state==='失敗'||(t.state==='成功'&&m[2]==='ignored'))continue;
 t.state=m[2]==='ok'?'成功':m[2]==='ignored'?'除外':'失敗';t.log=src;t.why=m[3].replace(/^, /,'');
}
const peer=fs.existsSync('measurements/peer.txt')&&['WPF verify','Rust check','DDL','WPF queue','WPF race-check','Rust blocked','WPF recovered','WPF deny','Rust deny','WPF claim','Rust claim'].every(k=>lines('measurements/peer.txt').includes('PASS '+k));('measurements/peer.txt')&&read('measurements/peer.txt').includes('PASS Rust claim');
if(peer&&tests.get('interop::tests::peer').state!=='失敗')Object.assign(tests.get('interop::tests::peer'),{state:'成功',log:'peer',why:'専用プロファイルと現行WPF DLL'});
const index={};
for(const t of tests.values())(index[t.name.split('::').at(-1)]??=[]).push(t);
csv('measurements/test-index',[['スイート','完全名','今回','ログ','備考'],...[...tests.values()].map(t=>[t.suite,t.name,t.state,t.log||'',t.why||''])]);
const ui={};
function observed(scene,ids){for(const id of ids.split(' '))(ui[id]??=[]).push(scene);}
observed('de / de-general','21-01 21-06 21-08');
observed('r-de-error','21-03');
observed('r-de-toggle / r-de-reverse / r-de-restart','09-12 08-01');
observed('back-before / back-after / parent','05-04 07-01 07-03 04-09 09-06');
observed('before-f5','02-57');
observed('main','01-01 02-01 02-06 02-09 02-10 02-11 03-05 03-09 04-01 07-05 08-01 08-07 20-01 20-08 20-10 20-14 20-15 21-04 22-01 22-02 24-03');
observed('終了と再起動','01-06 01-09 23-01 23-03 23-12');
observed('タイトル右押し・判定保留','01-08');
observed('split','09-06 09-12 09-13 20-02 20-15 20-16 22-06');
observed('return','17-11 17-12 23-12');
observed('UIA指定の開閉','14-13 22-04');
observed('before-f5 / after-f5','05-08 07-04 20-12 20-13 21-07 22-03');
observed('ctrl-t','05-11 08-02 21-02');
observed('r-ctrl-t後にCtrl＋W','08-04 08-05');
observed('rename / shift-end','06-01 06-03 06-04 06-17 22-05 22-08');
observed('file / background','06-09 12-01 12-02 12-03 12-09 12-15 12-16 12-17 20-17');
observed('archive / extract-menu','12-11 13-12');
observed('r-progress','13-11 13-18');
observed('conflict','13-15 20-19');
observed('home','14-01 14-02 14-07');
observed('tag / cross-tag','17-09 17-11 17-12');
observed('tags / r-shared-tags','17-01 17-08 17-10 22-09');
observed('general','19-01 19-02 19-05 19-18 20-18 21-08 22-07');
observed('appearance','19-06 19-09 20-04');
observed('list','19-10 19-11 19-12 19-13');
observed('widgets / menus','19-16 19-17 19-19');
observed('guide / changelog / about','24-16');
const verified={};
for(const id of ['01-06','01-09','09-13','17-12','23-01','23-03','23-12'])verified[id]='session-1～3.json';
for(const id of ['10-14','13-14'])verified[id]='Probe-FileVersion.ps1（前提条件）';
for(const id of ['17-06','17-15'])verified[id]='probe-tag-integrity.py（SQL）';
if(peer)for(const id of ['23-03','23-04','23-09','23-10','23-12','24-13'])verified[id]=[verified[id],'interop::tests::peer（別プロセス）'].filter(Boolean).join('、');
for (const [id,fn] of Object.entries({'04-15':'register_and_release_touchpad','10-10':'bulk_selection','10-19':'merged_parent_checks_two_real_inheritance_sources','24-07':'repeated_icon_loads_release_user_and_gdi_handles'}))if(index[fn]?.[0].state==='成功')verified[id]=fn+'（成功）';
if([...tests.values()].some(t=>!t.name||!t.suite||t.state==='未実行'))throw Error('一覧と実行台帳に不一致');
const header=['機能ID','カテゴリ','機能名','WPF版の仕様','Rust版の仕様','対応状況','検証レベル','差分内容','再現手順','重要度','WPF版の根拠','Rust版の根拠','テストの根拠','推奨対応','実装難易度','未検証事項'];
const rows=[];
for(const f of fs.readdirSync('catalog').filter(f=>f.endsWith('.psv')).sort())for(const l of lines('catalog/'+f)){
 const a=l.split('|').map(t=>t.trim());
 if(a.length!==14||a.some(t=>!t))throw Error(l);
 let [id,name,w,r,status,diff,p,wp,rp,test,plan,cost,wait,steps]=a;
 if(rows.some(row=>row.id===id)||!/^\d\d-\d\d$/.test(id)||!statuses.includes(status)||!/^P[0-3]$|^—$/.test(p))throw Error(l);
 const cat=Number(id.slice(0,2)),category=cats[cat-1];
 let pass=false,proof=[],level=['ソースコード確認'];
 if(test!=='—'){
 const ts=index[test]||[];
 if(ts.length!==1)throw Error(id+' '+test+' '+ts.length);
 const t=ts[0];pass=t.state==='成功';
 proof.push(t.name+'（'+t.state+'）');
 if(pass)level.push(t.suite.startsWith('tests')?'統合テスト確認':'単体テスト確認');
 }
 if(verified[id]){
 proof.push(verified[id]);
 if(verified[id].includes('peer')||verified[id].endsWith('（成功）'))pass=true;
 if(!level.includes('統合テスト確認'))level.push(verified[id].includes('session-')||verified[id].includes('peer')?'統合テスト確認':verified[id].endsWith('（成功）')?'ネイティブ試験':'独立プローブ');
 }
 if(ui[id]){level.push('実画面確認');proof.push(ui[id].join('、'))}
 if(['01-09','10-19','22-04','24-03'].includes(id))level.push('実機・実環境確認（ローカル）');
 if(status==='完全対応'&&!pass&&!ui[id])throw Error('確認不足 '+id);
 const vals=[id,category,name,w,r,status,level.join('＋'),diff,steps,p,wp,rp,proof.join(' ／ ')||'直接対応試験を特定せず',plan,cost,wait];
 rows.push({id,cat,status,name,diff,plan,p,vals,pass});
}
rows.sort((a,b)=>a.id.localeCompare(b.id));
for(const i of Object.keys(ui))if(!rows.some(r=>r.id===i))throw Error('画面ID '+i);
csv('feature-comparison',[header,...rows.map(r=>r.vals)]);
const table=(h,rs)=>[h,h.map(()=>'---'),...rs].map(row=>'| '+row.map(t=>String(t).replaceAll('|','\\|')).join(' | ')+' |').join('\n');
const main=rows.filter(r=>!['対象外','Rust版独自'].includes(r.status));
const major=main.filter(r=>[2,3,4,5,6,7,8,9,10,11,12,13,17,18,23,24].includes(r.cat));
const count=(rs,status)=>rs.filter(r=>r.status===status).length;
const rate=(a,b)=>(100*a/b).toFixed(1)+'%';
const overview=(label,rs)=>[label,rs.length,...[0,1,2,3,4,8,7,5].map(i=>count(rs,statuses[i])),rate(count(rs,statuses[0]),rs.length)];
const stats=table('カテゴリ 対象機能数 完全対応 部分対応 未対応 動作不良 仕様差異 未確認 環境依存 意図的変更 完全対応率'.split(' '),[...cats.map((c,i)=>overview((i+1)+' '+c,main.filter(r=>r.cat===i+1))),overview('**全体**',main),overview('主要',major)]);
const metric=f=>main.filter(f).length+' / '+main.length+'（'+rate(main.filter(f).length,main.length)+'）';
const summary='全'+rows.length+'行からRust版独自'+count(rows,'Rust版独自')+'件、対象外'+count(rows,'対象外')+'件を除き、WPF由来の監査単位は **'+main.length+'件**。完全対応率は '+metric(r=>r.status==='完全対応')+'。主要機能は '+count(major,'完全対応')+' / '+major.length+'（'+rate(count(major,'完全対応'),major.length)+'）。\n\n実画面で一部以上を観測した率は '+metric(r=>ui[r.id])+'。Rustの関連回帰テストが今回1件以上成功した率は '+metric(r=>r.pass)+'。このうち判定も完全対応となったIDは全体の '+metric(r=>r.pass&&r.status==='完全対応')+'。\n\n'+['P0','P1','P2','P3'].map(p=>p+' '+main.filter(r=>r.p===p).length+'件').join('、')+'。';
console.log(summary,overview('合計',main));
const section=rows=>rows.map(({id,name,vals})=>'### '+id+' '+name+'\n\n'+table(['項目','照合内容'],header.slice(2).map((h,i)=>[h,vals[i+2]]))).join('\n\n');
md('feature-comparison','# 機能差分一覧\n\n[要約と判定](final-feature-audit-ja.md) ・ [CSV](feature-comparison.csv) ・ [画面](screenshots/README.md) ・ [試験名とスイート](measurements/test-index.csv)\n\n'+summary+'\n\n'+stats+'\n\n'+cats.map((c,i)=>'## '+(i+1)+' '+c+'\n\n'+section(rows.filter(r=>r.cat===i+1))).join('\n\n'));
const short=(rs)=>table(['ID','項目','判定','優先','差分','次の確認・対策'],rs.map(({id,name,status,p,diff,plan})=>[id,name,status,p,diff,plan]));
const byRisk=rs=>rs.sort((a,b)=>a.p.localeCompare(b.p)||a.id.localeCompare(b.id));
md('missing-features','# 未対応と部分対応\n\n[根拠・手順をIDで参照](feature-comparison.md)\n\n'+['未対応','動作不良','部分対応'].map(s=>'## '+s+'（'+count(main,s)+'件）\n\n'+short(byRisk(main.filter(r=>r.status===s)))).join('\n\n'));
md('behavior-differences','# 仕様と確認範囲の差\n\n[全項目と検証根拠](feature-comparison.md)\n\n'+[4,5,6,7,8,9].filter(i=>count(rows,statuses[i])).map(i=>'## '+statuses[i]+'（'+count(rows,statuses[i])+'件）\n\n'+short(byRisk(rows.filter(r=>r.status===statuses[i])))).join('\n\n'));
const order='17-15 10-14 13-14 12-07 10-15 11-11 13-07 02-15 05-05 17-06 23-18 23-13 06-15 07-04 09-12 09-09 05-11 14-15 22-02 24-15'.split(' ');
const top=order.map((id,i)=>{const r=main.find(r=>r.id===id);if(!r||!(r.p==='P0'||r.p==='P1'))throw Error(id);return {...r,name:(i+1)+'. '+r.name}});
md('priorities','# 優先順位 上位20件\n\n同じ優先度では、他データへの書き込み、保存の整合性、操作の頻度、切替前の依存関係を考慮。実害の発生件数や確率を表す順位ではない。重複する原因は代表IDを掲載。個別の再現条件と両版のファイル名・行番号は [詳細](feature-comparison.md) でIDを検索。\n\n'+short(top));
md('statistics','# 監査の集計\n\n'+summary+'\n\n'+stats+'\n\n## 数え方\n\n- 同じ入力から同じ結果になる利用者の操作・保護条件を1件とした。各機能について入口、処理結果、永続化、表示は別の検査条件として識別する。複数の見出しに当たるときは主たるIDのみを集計し、関連条件は別表を参照。\n- 完全対応率は完全対応÷対象。未確認・環境依存・意図的変更も分母に残し、部分点は与えない。意図を裏付けられない相違は仕様差異。両版に専用機能がない項目は対象外。主要機能は一覧操作からファイル操作・書庫までの02～13、タグ・検索17～18、復元と起動23～24。各1点。\n- 対応状況は行に書いた主条件についての判定。完全対応には、実装照合と少なくとも対応テスト成功または実画面が必要。関連テストが通っても見つかった差を優先。実画面確認には一部の表示・遷移のみの観察も含み、全条件の合格を意味しない。\n- UI率の分子は scripts/report.cjs の observed で観察を紐づけたID数。回帰カバー率は同じ分母に対し一部の経路・条件を含め、実行成功した関連Rustテストを特定できたID数。例えば操作の確定だけを検査し、UIでの発火や別実装との一致を検査しない例を含む。同一試験が複数の条件を検査することがある。実行バイナリによる区分で、単体にはネイティブAPIを使う試験も含む。独立プローブだけの行は回帰率に含めない。行カバレッジではない。\n- Pは修正または追加確認の残件。環境待ちや未確認も含む。集計から製品の安全性・完成度を推定しない。');
console.log('試験',tests.size,[...tests.values()].filter(t=>t.state==='成功').length,'重複なし',rows.length);
