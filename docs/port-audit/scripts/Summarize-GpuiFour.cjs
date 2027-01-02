// node Summarize-GpuiFour.cjs 出力先 計測ディレクトリ ... （起動・操作・ソート・待機）
const fs = require('node:fs');
const path = require('node:path');
const [out, ...inputs] = process.argv.slice(2);
if (!inputs.length) throw Error('計測ディレクトリが必要です');
const groups = new Map(), keys = new Set(), raw = [], callbacks = [];
const engines = ['A','B','C','D'];
const round = n => Number(n.toFixed(4));
function add(group, value) {
    if (!Number.isFinite(value)) throw Error(group);
    if (!groups.has(group)) groups.set(group, []);
    groups.get(group).push(value);
}
function stats(values) {
    const a = values.slice().sort((x,y) => x-y);
    const n = a.length;
    const mean = a.reduce((s,x) => s+x,0)/n;
    const q = p => a[Math.ceil(p*n)-1];
    const median = (a[Math.floor((n-1)/2)] + a[Math.floor(n/2)])/2;
    const sd = Math.sqrt(a.reduce((s,x) => s+(x-mean)**2,0)/n);
    return [n, median, mean, a[0], a[n-1], q(.95), q(.99), sd].map(round);
}
let header;
for (const arg of inputs) {
    const prefix = arg.startsWith('content=') ? 'content-' : arg.startsWith('repeat=') ? 'repeat-' : '';
    const dir = arg.slice(prefix.length);
    for (const file of ['samples','frames','idle','sort']) {
        const name = path.join(dir, file+'.csv');
        if (!fs.existsSync(name)) continue;
        // 入力は固定の英数字と数値だけ。パスやファイル名を集計に含めない。
        const [fields,...lines] = fs.readFileSync(name,'utf8').trim().replaceAll('"','').split(/\r?\n/);
        if (!/^[A-Za-z,]+$/.test(fields)) throw Error('ヘッダー不正');
        const cols = fields.split(',');
        const runs = new Map();
        if (file === 'samples') {
            if (header && header !== fields) throw Error('異なる列定義');
            header = fields;
        }
        for (const line of lines) {
            if (!/^[a-zA-Z0-9.,+-]+$/.test(line)) throw Error('入力不正');
            const values = line.split(',');
            const row = Object.fromEntries(cols.map((c,i) => [c,values[i]]));
            if (values.length !== cols.length || !engines.includes(row.Engine)) throw Error(line);
            if (file === 'idle' || file === 'sort') {
                const key = prefix + (file === 'idle' ? 'idle'+row.Seconds : 'sort'+row.Column);
                const id = [row.Engine,key,row.Run].join(',');
                if(keys.has(id)) throw Error('重複 '+id);
                keys.add(id);
                for(const c of file === 'idle' ? cols.slice(2) : ['Ms']) {
                    if(row[c] !== '') add([key,c,row.Engine].join(','),+row[c]);
                }
                continue;
            }
            if (!(+row.Run>0)) throw Error(line);
            const scenario = prefix + (row.Scenario ?? row.Phase+row.Items);
            const id = [row.Engine, scenario, row.Run].join(',');
            if (file === 'samples') {
                if(keys.has(id)) throw Error('重複 '+id);
                keys.add(id);
                raw.push(prefix ? line.replace(',',','+prefix) : line);
                // 通常版だけが記録する main からの累積時刻。外部計測の起点とは分ける。
                if (row.Engine.match(/^[AC]$/) && row.PublishedMs) {
                    const log = fs.readFileSync(path.join(dir,row.Scenario+'-'+row.Engine,row.Run+'.csv'),'utf8');
                    const stages = log.match(/^startup_stages,([0-9.,]+)/m);
                    if (stages) stages[1].split(',').forEach((v,i)=>{
                        const metric = ['PreUI','Renderer','Restore','Placement','Fonts'][i]+'AtMs';
                        add([scenario,metric,row.Engine].join(','),+v);
                    });
                    const reveal = log.match(/^reveal,([0-9.]+)/m);
                    if (reveal) add([scenario,'RevealAtMs',row.Engine].join(','),+reveal[1]);
                }
            } else {
                if (!runs.has(id)) runs.set(id, []);
                runs.get(id).push(+row.Interval);
                add([scenario,'Over50msPercent',row.Engine].join(','),+row.Interval>50?100:0);
                if(row.Phase==='scroll' && row.Start!=='' && +row.Start!==runs.get(id).length*3) throw Error('行位置 '+id);
            }
            for (const c of file === 'samples' ? cols.slice(3) : ['Interval','Render','Rows']) {
                if(row[c] !== '') add([scenario,c,row.Engine].join(','), +row[c]);
            }
        }
        for (const [id,values] of runs) {
            if (keys.has(id) || values.length !== (id.includes(',tab') ? 24 : 180)) throw Error(id);
            keys.add(id);
            callbacks.push(id+','+stats(values).join(','));
        }
    }
}
fs.mkdirSync(out,{recursive:true});
function write(name, lines) {fs.writeFileSync(path.join(out,name),lines.join('\n')+'\n');}
const titles = 'N,Median,Mean,Min,Max,P95,P99,SD';
if(header) write('startup.csv',[header,...raw]);
if(callbacks.length) write('callbacks.csv',['Engine,Scenario,Run,'+titles,...callbacks]);
write('stats.csv',['Scenario,Metric,Engine,'+titles,...Array.from(groups.keys()).sort().map(k => k+','+stats(groups.get(k)).join(','))]);
const table = ['| 指標 | A | B | C | D | A→D | B→D | C→D | A→C |','|---|---:|---:|---:|---:|---:|---:|---:|---:|'];
const charts = [];
for (const [scenario,metric,label] of [
    ['content-empty','WindowMs','空フォルダー・本体窓 ms'],
    ['content-home','WindowMs','ホーム・本体窓 ms'],
    ['content-20tabs','WindowMs','20タブ・本体窓 ms'],
    ['20tabs','RowViaUiaMs','20タブ・先頭行 UIA ms'],
    ['content-20tabs','RowViaUiaMs','20タブ・先頭行 UIA 再測定 ms'],
    ['100','PublishedMs','100件・行生成 ms'],
    ['1000','PublishedMs','千件・行生成 ms'],['10000','PublishedMs','1万件・行生成 ms'],
    ['100000','PublishedMs','10万件・行生成 ms'],['100000','EnumMs','10万件・列挙 ms'],
    ['repeat-100000','PublishedMs','10万件・行生成 再測定 ms'],
    ['100000','SortMs','10万件・ソート区間 ms'],['tab100000','Interval','10万件・タブ間隔 ms'],
    ['scroll100000','Interval','10万件・スクロール間隔 ms'],
    ['tab100000','Render','10万件・タブ UI 処理 ms'],
    ['scroll100000','Render','10万件・スクロール UI 処理 ms'],
    ['sortName','Ms','千件・名前列反転 UIA ms'],
    ['sortSize','Ms','千件・サイズ列反転 UIA ms'],
    ['sortModified','Ms','千件・更新日時列反転 UIA ms'],
    ...['100000','20tabs'].flatMap(s => [['WorkingMiB','WS MiB'],['PrivateMiB','Private MiB'],['CpuMs','CPU ms']].map(([m,l]) => [s,m,(s==='100000'?'10万件・':'20タブ・')+l])),
    ['idle30','DedicatedMiB','30秒・専用 GPU MiB（各1回）'],
    ['idle30','SharedMiB','30秒・共有 GPU MiB（各1回）'],
    ['100000','ExeBytes','実行ファイル MiB']
]) {
    const a = engines.map(e=>groups.get([scenario,metric,e].join(',')));
    if(a.some(v=>!v)) continue;
    if(new Set(a.map(v=>v.length)).size !== 1) throw Error('標本数不一致 '+label);
    const v = a.map(values=> stats(values)[1]/(metric==='ExeBytes'?1048576:1));
    const gain = (i,j) => v[i] ? ((1-v[j]/v[i])*100).toFixed(1)+'%' : '—';
    table.push('| '+[label,...v.map(x=>x.toFixed(2)),gain(0,3),gain(1,3),gain(2,3),gain(0,2)].join(' | ')+' |');
    charts.push({label,v});
}
write('comparison.md',['# 4構成の中央値','','時間・容量の削減率。正が減少、負が増加。ソート区間の処理範囲と入力間隔の解釈は[測定条件](../../gpui-performance-comparison.md)を参照。','',...table]);
const h = Math.ceil(charts.length/2)*166;
const svg = ['<svg xmlns="http://www.w3.org/2000/svg" width="940" height="'+h+'" viewBox="0 0 940 '+h+'">','<rect width="100%" height="100%" fill="#fff"/>','<g font-family="Segoe UI, Yu Gothic UI, sans-serif" font-size="14" fill="#11253c">'];
charts.forEach(({label,v},idx)=>{
    const x = idx%2*470+18, y = Math.floor(idx/2)*166+22;
    svg.push('<text x="'+x+'" y="'+y+'" font-weight="bold">'+label+'</text>');
    v.forEach((n,i)=>{
        const w = 322*n/Math.max(...v,0.001), top = y+i*27+12;
        svg.push('<text x="'+x+'" y="'+(top+14)+'">'+engines[i]+'</text><rect x="'+(x+22)+'" y="'+top+'" width="'+round(w)+'" height="17" rx="3" fill="'+['#53687f','#468caa','#865c9f','#077764'][i]+'"/><text x="'+(x+29+w)+'" y="'+(top+14)+'">'+n.toFixed(2)+'</text>');
    });
});
write('comparison.svg',[...svg,'</g></svg>']);
