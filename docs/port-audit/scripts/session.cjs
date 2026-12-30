// 起動中は実行しない。監査用の合成セッション以外を取り込まない。
const fs=require('node:fs'),path=require('node:path'),{DatabaseSync}=require('node:sqlite');
const [id,stage]=process.argv.slice(2);
if(!/^[a-f0-9]{10}$/.test(id)||!/^[123]$/.test(stage))throw Error('session.cjs <Id> <1|2|3>');
const folder=path.join(process.env.PUBLIC,'FE-Audit-'+id);
const report={};
for(const engine of ['Rust','WPF']){
 const root=path.resolve(__dirname,'../../../measurements/audit-'+id,engine);
 const read=f=>JSON.parse(fs.readFileSync(path.join(root,f+'.json'),'utf8').replace(/^\uFEFF/,''));
 const s=read('window_settings');
 const dbfile=path.join(root,'data.db');
 const a=report[engine]={writer:stage!=='2'?engine:engine==='Rust'?'WPF':'Rust',mode:s.TabDisplayMode,theme:s.Theme,split:s.IsSplitPaneEnabled,probe:s.FutureProbe?.keep,
 columns:s.DetailsColumns.map(c=>[c.Id,c.DisplayIndex,c.Width,c.IsVisible]),favorites:read('favorites').map(f=>[f.Path===folder+'\\Alpha',f.IsPinned]),db:null};
 for(const k of ['LeftPane','RightPane']){
  a[k]={paths:s[k+'TabPaths'].map(p=>[folder,folder+'\\Alpha',folder+'\\Beta','tag:品質',''].indexOf(p)),locks:s[k+'TabLocks'],group:s[k+'TabGroupIds'].map(g=>g==='A'),groups:s[k+'TabGroups'].map(g=>[g.Id==='A',g.Header==='監査',g.Color,g.IsExpanded]),selected:s['Selected'+k+'TabIndex']};
 }
 if(fs.existsSync(dbfile)){
  const db=new DatabaseSync(dbfile,{readOnly:true});
  a.db={integrity:db.prepare('pragma integrity_check').get().integrity_check,version:db.prepare('pragma user_version').get().user_version,tables:db.prepare("select name from sqlite_master where type='table' order by name").all().map(t=>t.name)};
  db.close();
 }
 console.log(engine,JSON.stringify(a.db),JSON.stringify(a.favorites),JSON.stringify(a.LeftPane));
}
fs.writeFileSync(path.resolve(__dirname,'../measurements/session-'+stage+'.json'),JSON.stringify(report,null,2)+'\n');
