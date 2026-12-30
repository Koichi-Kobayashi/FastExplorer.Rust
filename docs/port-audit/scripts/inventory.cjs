// Node.js 22, git。ソースとリソースの候補抽出。画面への露出や意味の一致は別途判定。
const fs=require('node:fs'),path=require('node:path'),cp=require('node:child_process');
const repo=path.resolve(__dirname,'../../..'),out=path.resolve(__dirname,'../measurements');
const git=(dir,...args)=>cp.execFileSync('git',['-C',dir,...args],{encoding:'utf8',maxBuffer:16777216}).trim().split(/\r?\n/);
const csv=(name,rows)=>fs.writeFileSync(path.join(out,name+'.csv'),'\ufeff'+rows.map(row=>row.map(v=>'"'+String(v).replace(/^\s*[=\-+@]/,"'$&").replaceAll('"','""')+'"').join(',')).join('\r\n')+'\r\n');
const labels=new Set(fs.readFileSync(path.join(repo,'src/labels.txt'),'utf8').split(/\r?\n/).map(l=>l.split('|')[0]));
let review=[['画面候補','ファイル','行','文字列','最初の確認点']],files=[['版','ファイル','行数','TODO等','条件コンパイル行','省略候補行']];
for (const [dir,kind] of [[repo,'Rust'],[path.resolve(repo,'../FastExplorer'),'WPF']]){
 for (const file of git(dir,'-c','core.quotepath=false','ls-files',...(kind==='Rust'?['src/*.rs','src/**/*.rs']:['FastExplorer/*.cs','FastExplorer/*.xaml','FastExplorer/**/*.cs','FastExplorer/**/*.xaml']))){
 const lines=fs.readFileSync(path.join(dir,file),'utf8').split(/\r?\n/);
 const hits=re=>lines.flatMap((l,i)=>re.test(l)?[i+1]:[]).join(' ');
 files.push([kind,file,lines.length,hits(/\b(?:TODO|FIXME|HACK|todo!|unimplemented!|NotImplementedException|stub|mock)\b|(?:todo|unimplemented)!\s*\(/i),hits(/#\[cfg|#if /),hits(/\.ok\(\)|\.unwrap_or_default\(|let _ = |catch\s*(?:\([^)]*\))?\s*\{\s*\}/)]);
 if(kind==='WPF'||/\/tests?\/|\/tests?\.rs$/.test(file))continue;
 for(let i=0;i<lines.length;i++){
 const l=lines[i];if(/^\s*#\[cfg\(test\)\]\s*$/.test(l)&&/mod tests/.test(lines[i+1]))break;
 if(/^\s*\/\//.test(l))continue;
 for (const [,s] of l.matchAll(/"([^"\r\n]*[\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Han}][^"\r\n]*)"/gu)){
 if(labels.has(s)||s.includes('assert')||s.includes('::')||s.length<2)continue;
 const screen=file.split('/').slice(1,3).join('/').replace(/\.rs$/,'');
 review.push([screen,file,i+1,s,/Error|Err\(|other\(|invalid\(/.test(l)?'エラー経路':/label|hover|hint|button|tr\(/.test(l)?'画面・ヒント':'組立・内部値・テスト混在']);
 }
 }
 }
}
csv('source-index',files);csv('literal-review',review);
const w=path.resolve(repo,'../FastExplorer'),tags=[['競合・データ保護',/上書|消失|整合|競合|衝突|破損|保護/],['操作・焦点',/二重|フォーカス|入力|キー|選択|マウス|IME|ドラッグ|クリック|操作性/],['セッション',/設定|セッション|タブ|復元|保存|常駐/],['ファイル',/削除|移動|コピー|展開|圧縮|切り取|名前変更|ごみ箱|貼り付/],['応答性',/固ま|停止|待ち|遅延|フリーズ|高速|軽減|応答/],['修正',/fix|修正|不具合|防止|失敗|例外|改善/i]];
const changes=git(w,'log','--no-merges','--format=%h%x09%s','HEAD').map(l=>l.split('\t')).map(([hash,s])=>[hash,tags.filter(([,r])=>r.test(s)).map(([k])=>k).join(' ')]);
csv('wpf-history',[['WPFコミット','抽出分類（空欄は語句一致なし）'],...changes]);
console.log(files.length-1,files.filter(l=>l[0]==='Rust').length,review.length-1,changes.length,changes.filter(([,tag])=>tag).length);
