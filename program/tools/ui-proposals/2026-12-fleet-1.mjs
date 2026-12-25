// 利用状況（使用者の一覧）の並べ替え・使用の許可/禁止・強制の版更新の案（1 回目）。
// 見本は 16 台（要更新 5・使用禁止 1・更新待ち 1・強制更新に対応していない古い版 1）。どの案も同じ見本を使う。
const COMMON = `
const V="3.195.0", ROWS=[
 ["PC-HOT-01","tanaka","一般ユーザー","3.194.0",1,0,"いま",212,"486.2 時間",""],
 ["PC-HOT-02","suzuki","一般ユーザー","3.194.0",1,0,"いま",180,"402.0 時間","wait"],
 ["PC-COLD-01","sato","メンテナンス者","3.195.0",1,0,"いま",301,"655.8 時間",""],
 ["PC-COLD-02","yamada","一般ユーザー","3.192.0",0,0,"3 時間前",96,"140.5 時間",""],
 ["PC-ANF-01","kato","オペレーター","3.190.0",0,0,"2026/12/20",40,"61.0 時間","old"],
 ["PC-QA-01","ito","一般ユーザー","3.194.0",1,0,"いま",155,"290.4 時間",""],
 ["PC-QA-02","mori","一般ユーザー","3.195.0",1,0,"いま",88,"97.7 時間",""],
 ["PC-SHIP-01","abe","一般ユーザー","3.193.0",0,1,"2026/12/18",12,"8.3 時間","ban"],
 ["PC-PLAN-01","ono","一般ユーザー","3.195.0",1,0,"いま",240,"510.1 時間",""],
 ["PC-PLAN-02","hara","一般ユーザー","3.195.0",0,0,"5 時間前",133,"201.9 時間",""],
 ["PC-MNT-01","kudo","メンテナンス者","3.195.0",0,0,"昨日",77,"80.2 時間",""],
 ["PC-LAB-01","imai","一般ユーザー","3.195.0",0,0,"2026/12/22",64,"73.6 時間",""],
 ["PC-LAB-02","ueda","一般ユーザー","3.195.0",0,0,"2026/12/21",22,"19.4 時間",""],
 ["PC-OFF-01","endo","オペレーター","3.195.0",1,0,"いま",190,"333.3 時間",""],
 ["PC-OFF-02","okada","オペレーター","3.195.0",0,0,"2026/12/23",51,"47.0 時間",""],
 ["PC-DEV-01","root","開発者","3.195.0",1,0,"いま",420,"980.0 時間","me"]];
const out=(r)=>r[3]!==V&&r[2]!=="開発者";
const chip=(t,c,x="")=>'<span class="m-chip '+c+'" title="'+x+'">'+t+'</span>';
const role=(r)=>chip(r[2],{ "一般ユーザー":"c-user","メンテナンス者":"c-maint","オペレーター":"c-op","開発者":"c-dev"}[r[2]]);
const st=(r)=>r[5]?chip("⊘ 使用禁止","c-off"):r[4]?chip("● 使用中","c-on"):'<span class="m-none">使っていない</span>';
const nm=(r)=>'<b class="m-name">'+r[0]+'</b>'+(r[9]==="me"?'<span class="m-chip c-me">あなた</span>':"");
const idc=(r)=>'<span class="m-ident">'+r[1]+'</span>';
const sw=(r,txt=true)=>r[9]==="me"?'<span class="m-none" title="自分と開発者は禁止できません">—</span>':'<button type="button" class="sr-sw'+(r[5]?"":" on")+'" role="switch" aria-checked="'+!r[5]+'" title="'+(r[5]?"押すと使用を許可に戻します":"押すと理由を書いて使用を禁止します")+'"><i></i></button>'+(txt?'<span class="pq-sw">'+(r[5]?"禁止":"許可")+'</span>':"");
const ver=(r)=>'<span class="pz-ver">'+r[3]+'</span> '+(r[2]==="開発者"?chip("対象外","c-plain"):!out(r)?chip("最新","c-meter"):r[9]==="wait"?chip("更新待ち "+V,"c-rec","sato が 5 分前に指示。相手が開き直すと終わります"):chip("要更新","c-warn"));
const verAct=(r)=>'<span class="pz-ver">'+r[3]+'</span> '+(r[2]==="開発者"?chip("対象外","c-plain"):!out(r)?chip("最新","c-meter"):r[9]==="wait"?'<span class="m-chip c-rec" title="sato が 5 分前に指示。相手が開き直すと終わります">↻ 更新待ち<button class="pq-x" title="指示を取り消す">✕</button></span>':r[9]==="old"?chip("次に開くと更新","c-warn","この版は強制の更新に対応していません。次に開き直したとき、配る版になります"):'<button class="pq-up" title="要更新（配る版は '+V+'）。押すと相手に知らせて更新させます">↻ 更新させる</button>');
const vol=(r)=>[r[7]+" 回・"+r[8],"pq-num"];
const acts=(r)=>[hist+(r[4]?'<span class="pq-gap"></span>':'<button class="pz-btn pq-del" title="記録を消す" aria-label="記録を消す">✕</button>'),"pz-acts"];
const push=(r,t="更新させる")=>!out(r)||r[9]==="wait"?(r[9]==="wait"?'<button class="pz-btn">指示を取り消す</button>':""):r[9]==="old"?'<span class="pq-note" title="この版は強制の更新に対応していません。次に開き直したとき、配る版になります">次に開いたとき</span>':'<button class="pz-btn pq-go">'+t+'</button>';
const hist='<button class="pz-btn">履歴</button>';
const del=(r)=>r[4]?"":'<button class="pz-btn">記録を消す</button>';
const th=(t,on,cls="")=>'<th class="pq-th '+(on?"on ":"")+cls+'" aria-sort="'+(on===1?"ascending":on===2?"descending":"none")+'"><button>'+t+'<i>'+(on===1?"▲":on===2?"▼":"↕")+'</i></button></th>';
const tr=(r,cells)=>'<tr class="'+(r[9]==="me"?"is-me ":"")+(r[5]?"is-ban":"")+'">'+cells.map((c)=>Array.isArray(c)?'<td class="'+c[1]+'">'+c[0]+'</td>':'<td>'+c+'</td>').join("")+'</tr>';
const table=(head,rows,cls="")=>'<div class="master-table-wrap pz-wrap '+cls+'"><table class="master-table pz-table"><thead><tr>'+head+'</tr></thead><tbody>'+rows+'</tbody></table></div>';
const views='<div class="pz-views"><button class="pz-view on">PC ごとの状況</button><button class="pz-view">使用の履歴</button></div>';
const kpi=(l,v,u="",w="",x="")=>'<div class="pz-kpi '+w+'"><span>'+l+'</span><b>'+v+'</b>'+(u?'<i>'+u+'</i>':"")+x+'</div>';
const pills=(on,items)=>'<div class="pz-filter">'+items.map((t,i)=>'<button class="pz-f'+(i===on?" on":"")+'">'+t+'</button>').join("")+'</div>';
const where='<p class="pz-where">共有フォルダ: <code>\\\\\\\\nas\\\\master\\\\presence_tpa</code>・配る版はアプリの配布で決めた '+V+'</p>';
const byVer=[...ROWS].sort((a,b)=>a[3].localeCompare(b[3],"en",{numeric:true})||a[0].localeCompare(b[0]));
const box=document.querySelector("#masterSettings");
document.querySelectorAll(".master-tab, [data-tab]").forEach(()=>{});
`;
const CSS = `
.pq-th{padding:0!important}.pq-th button{all:unset;box-sizing:border-box;display:flex;align-items:center;gap:4px;width:100%;height:100%;padding:8px 14px;cursor:pointer;white-space:nowrap}
.pq-th i{font-style:normal;font-size:11px;color:#8494a3}.pq-th.on{color:var(--h-input)}.pq-th.on i{color:var(--h-input)}
.pq-sw{margin-left:7px;font-size:12.5px;font-weight:700;color:var(--muted)}tr.is-ban .pq-sw{color:var(--danger)}tr.is-ban td{background:#fdf5f3}
.pq-go{color:var(--h-input);border-color:var(--h-input);font-weight:700}.pq-note{font-size:12.5px;color:var(--muted)}
td.pq-num{text-align:right;font-variant-numeric:tabular-nums;white-space:nowrap}.pz-table td,.pz-table th{white-space:nowrap}
.pq-bar{display:flex;align-items:center;gap:10px;margin-bottom:8px}.pq-bar .pz-filter{margin:0}.pq-bar .sp{flex:1}
.pq-main{height:32px;padding:0 14px;border:0;border-radius:7px;background:var(--h-input);color:#fff;font:inherit;font-weight:700;font-size:13px;cursor:pointer}
.pq-acts{display:inline-flex;gap:0}
.sr-sw,.pq-sw{vertical-align:middle}.pq-main{display:inline-flex;align-items:center}
.pq-up{height:24px;padding:0 10px;border-radius:12px;border:1px solid #e3b866;background:var(--warn-soft);color:var(--warn-ink);font:inherit;font-weight:700;font-size:12.5px;cursor:pointer}
.pq-x{all:unset;cursor:pointer;margin-left:7px;font-size:12px}.pq-del{padding:0;width:26px;color:var(--muted)}.pq-gap{display:inline-block;width:30px}
.pz-table .pz-acts{padding-right:10px}
@media(max-width:1600px){.pq-sw{display:none}.pz-table td{padding-left:9px!important;padding-right:9px!important;font-size:12.5px}.pq-th button{padding:8px 9px;font-size:12.5px}.pq-th i{font-size:10px}}
@media(max-width:1400px){.pz-table td{padding-left:6px!important;padding-right:6px!important}.pq-th button{padding:8px 6px;gap:2px}.pz-table .m-chip{padding:0 7px}.pz-table .pq-up{padding:0 7px}}`;
const p = (key, name, css, body) => ({ key, name, css: CSS + css, ops: [["script", COMMON + body]] });
export const PROPOSALS = [
  { key: "now", name: "今（同じ見本 16 台）", css: CSS, ops: [["script", COMMON + `box.innerHTML=views+'<div class="pz-summary">'+kpi("最新版",V)+kpi("いま使っている",9,"台")+kpi("要更新",6,"台","warn")+kpi("記録",16,"台")+where+'</div>'+pills(0,["すべて","いま使っている","要更新だけ"])+table('<th>状態</th><th>PC名</th><th>ログインID</th><th>権限区分</th><th>版</th><th>最後</th><th>回数・時間</th><th class="grow"></th>',byVer.map((r)=>tr(r,[st(r),nm(r),idc(r),role(r),ver(r).replace("更新待ち "+V,"要更新"),r[6],r[7]+" 回・"+r[8],[hist+(r[4]&&r[9]!=="me"?'<button class="pz-btn danger">切断</button>':"")+del(r),"pz-acts"]])).join(""))`]] },
  p("A", "A 表の中で済ませる（見出しで並べ替え・許可の列・版の列に更新させる）", `.pz-kpi.warn{display:block;position:relative}.pz-summary{grid-template-columns:repeat(3,minmax(0,160px)) minmax(0,300px)}.pz-kpi .pq-main{position:absolute;right:10px;bottom:10px}`,
    `box.innerHTML=views+'<div class="pz-summary">'+kpi("配る版",V)+kpi("いま使っている",9,"台")+kpi("使用禁止",1,"台")+kpi("要更新",6,"台","warn",'<button class="pq-main">4 台を更新させる</button>')+where+'</div>'+pills(0,["すべて 16","いま使っている 9","要更新 6","使用禁止 1"])
+table(th("状態")+th("PC名")+th("ログインID")+th("権限区分")+th("使用の許可")+th("版",1)+th("最後")+th("回数・時間")+'<th class="grow"></th>',byVer.map((r)=>tr(r,[st(r),nm(r),idc(r),role(r),sw(r),verAct(r),r[6],vol(r),acts(r)])).join(""))`),
  p("B", "B 選んでからまとめて（行のチェックと、選ぶと出る操作の帯）", `.pq-act{display:flex;align-items:center;gap:8px;padding:8px 12px;margin-bottom:8px;border:1px solid var(--h-input);border-radius:9px;background:var(--input-soft)}.pq-act b{margin-right:8px}`,
    `const sel=new Set(["PC-HOT-01","PC-QA-01","PC-COLD-02"]);box.innerHTML=views+'<div class="pz-summary">'+kpi("配る版",V)+kpi("いま使っている",9,"台")+kpi("要更新",6,"台","warn")+kpi("使用禁止",1,"台")+where+'</div>'+pills(0,["すべて 16","いま使っている 9","要更新 6","使用禁止 1"])
+'<div class="pq-act"><b>3 台を選んでいます</b><button class="pq-main">'+V+' へ更新させる</button><button class="pz-btn danger">使用を禁止…</button><button class="pz-btn">許可に戻す</button><button class="pz-btn">記録を消す</button><button class="pz-btn">選びを外す</button></div>'
+table('<th><input type="checkbox"></th>'+th("状態")+th("PC名")+th("ログインID")+th("権限区分")+th("版",1)+th("最後")+th("回数・時間")+'<th class="grow"></th>',byVer.map((r)=>tr(r,['<input type="checkbox"'+(sel.has(r[0])?" checked":"")+(r[9]==="me"?" disabled":"")+'>',st(r),nm(r),idc(r),role(r),ver(r),r[6],vol(r),[hist,"pz-acts"]])).join(""))`),
  p("C", "C 状態ごとの節に分ける（すること のある PC を上に）", `.pq-sec{margin-bottom:14px}.pq-sec>h4{display:flex;align-items:center;gap:10px;margin:0 0 6px;font-size:14px}.pq-sec>h4 small{font-weight:400;color:var(--muted);font-size:12.5px}.pq-sec>h4 .sp{flex:1}`,
    `const H=th("PC名",1)+th("ログインID")+th("権限区分")+th("使用の許可")+th("版")+th("最後")+th("回数・時間")+'<th class="grow"></th>';
const row=(r)=>tr(r,[nm(r),idc(r),role(r),sw(r),verAct(r),r[6],vol(r),acts(r)]);
const R=[...ROWS].sort((a,b)=>a[0].localeCompare(b[0]));const sec=(t,s,b,f)=>'<div class="pq-sec"><h4>'+t+'<small>'+s+'</small><span class="sp"></span>'+b+'</h4>'+table(H,R.filter(f).map(row).join(""))+'</div>';
box.innerHTML=views+where+sec("要更新 5 台","配る版は "+V,'<button class="pq-main">3 台を更新させる</button>',(r)=>out(r)&&!r[5])+sec("使用禁止 1 台","",'',(r)=>r[5])+sec("最新 10 台","",'',(r)=>!out(r)&&!r[5])`),
  p("D", "D 一覧と、選んだ PC の右の欄（操作は欄に集める）", `.pq-2>*{min-width:0}#masterSettings .pq-2>.pz-wrap{grid-area:1/1}#masterSettings .pq-2>.pq-d{grid-area:1/2}.pq-2{display:grid;grid-template-columns:minmax(0,1fr) 270px;gap:14px;align-items:start}.pq-d{border:1px solid var(--line);border-radius:10px;padding:14px;background:var(--surface);display:grid;gap:12px}.pq-d h4{margin:0;font-size:16px}.pq-d dl{display:grid;grid-template-columns:auto 1fr;gap:5px 12px;margin:0;font-size:13px}.pq-d dt{color:var(--muted)}.pq-d dd{margin:0}.pq-d section{border-top:1px solid var(--line);padding-top:10px;display:grid;gap:6px;font-size:13px}.pq-d section p{margin:0;color:var(--muted);font-size:12.5px;line-height:1.5}tr.is-sel td{background:var(--input-soft)!important}`,
    `box.innerHTML=views+'<div class="pz-summary">'+kpi("配る版",V)+kpi("いま使っている",9,"台")+kpi("要更新",6,"台","warn")+kpi("使用禁止",1,"台")+where+'</div>'+'<div class="pq-bar">'+pills(0,["すべて 16","いま使っている 9","要更新 6","使用禁止 1"])+'<span class="sp"></span><button class="pq-main">要更新 4 台を更新させる</button></div><div class="pq-2">'
+table(th("状態")+th("PC名")+th("ログインID")+th("版",1)+th("最後")+th("時間")+'<th class="grow"></th>',byVer.map((r)=>tr(r,[st(r),nm(r),idc(r),ver(r),r[6],[r[8],"pq-num"],""])).join(""))
+'<div class="pq-d"><h4>PC-HOT-01 ／ tanaka</h4><dl><dt>権限区分</dt><dd>一般ユーザー</dd><dt>版</dt><dd>3.194.0（要更新）</dd><dt>最後</dt><dd>いま使っている</dd><dt>使った回数</dt><dd>212 回・486.2 時間</dd></dl><section><b>使用の許可</b><div>'+sw(ROWS[0])+'</div><p>禁止すると、この PC とログインID ではアプリの画面を使えなくなります。</p></section><section><b>版の更新</b><button class="pq-main">'+V+' へ更新させる</button><p>相手の画面に 5 分前の知らせを出し、保存を聞いてから開き直します。</p></section><section><b>記録</b><div>'+hist+'</div></section></div></div>';
box.querySelectorAll("tbody tr").forEach((t)=>{if(t.textContent.includes("PC-HOT-01"))t.classList.add("is-sel")})`),
  p("E", "E 行の操作はメニュー 1 つ（並べ替えは選ぶ欄）", `.pq-menu{position:absolute;right:26px;top:360px;background:#fff;border:1px solid var(--line);border-radius:9px;box-shadow:0 10px 30px rgba(20,40,60,.2);padding:6px;width:230px;z-index:5}.pq-menu button{all:unset;display:block;box-sizing:border-box;width:100%;padding:8px 12px;font-size:13px;border-radius:6px;cursor:pointer}.pq-menu .d{color:var(--danger)}.pq-menu hr{border:0;border-top:1px solid var(--line);margin:4px 0}#masterSettings{position:relative}.pq-sort{height:30px;border:1px solid var(--line);border-radius:7px;font:inherit;font-size:13px;padding:0 8px;background:#fff}`,
    `box.innerHTML=views+'<div class="pz-summary">'+kpi("配る版",V)+kpi("いま使っている",9,"台")+kpi("要更新",6,"台","warn")+kpi("使用禁止",1,"台")+where+'</div>'+'<div class="pq-bar">'+pills(0,["すべて 16","いま使っている 9","要更新 6","使用禁止 1"])+'<span class="sp"></span><label>並び <select class="pq-sort"><option>版の古い順</option></select></label><button class="pq-main">要更新 4 台を更新させる</button></div>'
+table('<th>状態</th><th>PC名</th><th>ログインID</th><th>権限区分</th><th>版</th><th>最後</th><th>回数・時間</th><th class="grow"></th>',byVer.map((r)=>tr(r,[st(r),nm(r),idc(r),role(r),ver(r),r[6],r[7]+" 回・"+r[8],['<button class="pz-btn">操作 ▾</button>',"pz-acts"]])).join(""))
+'<div class="pq-menu"><button>↻ '+V+' へ更新させる</button><button class="d">⊘ 使用を禁止…</button><hr><button>使用の履歴</button><button>記録を消す</button></div>'`),
  p("F", "F 版の散らばりの帯で絞る＋表の中で済ませる", `.pq-dist{display:grid;gap:8px;border:1px solid var(--line);border-radius:10px;background:var(--surface);padding:12px 14px;margin-bottom:10px}.pq-dist .pq-hd{display:flex;align-items:center;gap:12px;font-size:13px}.pq-dist .pq-hd b{font-size:15px}.pq-dist .pq-hd .sp{flex:1}.pq-seg{display:flex;gap:3px;height:34px}.pq-seg button{all:unset;box-sizing:border-box;display:flex;align-items:center;justify-content:center;gap:6px;border-radius:6px;font-size:12.5px;font-weight:700;cursor:pointer;white-space:nowrap;background:var(--warn-soft);color:var(--warn-ink);border:1px solid #f0d49a;min-width:88px}.pq-seg .ok{background:var(--ok-soft);color:var(--ok-ink);border-color:#bfe3cf}`,
    `box.innerHTML=views+'<div class="pq-dist"><div class="pq-hd"><b>配る版 '+V+'</b><span>10 台が最新・<b style="color:var(--warn-ink)">6 台が要更新</b>・1 台が更新待ち</span><span class="sp"></span><button class="pq-main">要更新 4 台を更新させる</button></div><div class="pq-seg"><button style="flex:1">3.190.0 <span>1</span></button><button style="flex:1">3.192.0 <span>1</span></button><button style="flex:1">3.193.0 <span>1</span></button><button style="flex:3">3.194.0 <span>3 台</span></button><button class="ok" style="flex:10">3.195.0（配る版） <span>10 台</span></button></div></div>'+'<div class="pq-bar">'+pills(0,["すべて 16","いま使っている 9","要更新 6","使用禁止 1"])+'</div>'
+table(th("使用の許可")+th("状態")+th("PC名")+th("ログインID")+th("権限区分")+th("版",1)+th("最後")+th("回数・時間")+'<th class="grow"></th>',byVer.map((r)=>tr(r,[sw(r),st(r),nm(r),idc(r),role(r),verAct(r),r[6],vol(r),acts(r)])).join(""))`),
  { key: "ask-ban", name: "共通 使用を禁止する前の確かめ", css: "", ops: [] },
];
const FACE = `.pq-over{position:fixed;z-index:9999}.pq-pop{width:390px;background:#fff;border:1px solid var(--line);border-radius:10px;box-shadow:0 14px 40px rgba(20,40,60,.28);padding:14px 16px;font-size:13px;line-height:1.6}.pq-pop h5{margin:0 0 4px;font-size:15px}.pq-pop p{margin:0 0 10px;color:var(--muted)}.pq-pop input{width:100%;box-sizing:border-box;height:32px;border:1px solid var(--line);border-radius:7px;padding:0 9px;font:inherit}.pq-pop .pq-ft{display:flex;gap:8px;justify-content:flex-end;margin-top:12px}.pq-dg{height:32px;padding:0 14px;border:0;border-radius:7px;background:var(--danger);color:#fff;font:inherit;font-weight:700}
.pq-cover{inset:0;background:#eef2f5;display:grid;place-items:center}.pq-card{width:520px;background:#fff;border:1px solid var(--line);border-top:5px solid var(--danger);border-radius:12px;padding:28px 32px;font-size:14px;line-height:1.8;box-shadow:0 10px 40px rgba(20,40,60,.12)}.pq-card h3{margin:0 0 8px;font-size:21px}.pq-card dl{display:grid;grid-template-columns:auto 1fr;gap:4px 16px;margin:14px 0;padding:12px 14px;background:#f5f7f9;border-radius:8px}.pq-card dt{color:var(--muted)}.pq-card dd{margin:0;font-weight:700}
.pq-band{left:0;right:0;top:0;display:flex;align-items:center;gap:14px;height:46px;padding:0 20px;background:#fff4de;border-bottom:2px solid #e3a93c;font-size:14px;color:#5a3c00}.pq-band b{font-size:15px}.pq-band .sp{flex:1}.pq-band time{font-size:20px;font-weight:800;font-variant-numeric:tabular-nums}`;
const A = PROPOSALS.find((x) => x.key === "A"), over = (html) => ["script", `document.querySelectorAll('.pq-over').forEach(e=>e.remove());document.body.insertAdjacentHTML('beforeend',${JSON.stringify(html)})`];
const at = (sel, n) => ["script", `{const b=[...document.querySelectorAll(${JSON.stringify(sel)})][${n}].getBoundingClientRect(),o=document.querySelector('.pq-over');o.style.left=Math.min(b.left,innerWidth-440)+'px';o.style.top=(b.bottom+6)+'px';}`];
PROPOSALS.pop();
PROPOSALS.push(
  { key: "ask-ban", name: "共通: 許可のスイッチを切ったとき", css: A.css + FACE, ops: [...A.ops, over('<div class="pq-over pq-pop"><h5>PC-HOT-01 ／ tanaka の使用を禁止しますか</h5><p>数秒で相手の画面が止まり、許可に戻すまで使えません。保存していない変更は、その PC の画面に残ります。</p><input placeholder="理由（相手の画面に出ます）"><div class="pq-ft"><button class="pz-btn">やめる</button><button class="pq-dg">使用を禁止する</button></div></div>'), at(".sr-sw.on", 2)] },
  { key: "ask-up", name: "共通: 「更新させる」を押したとき", css: A.css + FACE, ops: [...A.ops, over('<div class="pq-over pq-pop"><h5>4 台を 3.195.0 へ更新させますか</h5><p>使用中の 2 台: 知らせを出し、5 分後に開き直します（保存していない変更は先に聞きます）。使っていない 2 台: 次に開いたときに更新します。</p><input placeholder="理由（任意。相手の画面に出ます）"><div class="pq-ft"><button class="pz-btn">やめる</button><button class="pq-main">更新させる</button></div></div>'), at(".pz-kpi .pq-main", 0)] },
  { key: "client-ban", name: "共通: 禁止された PC の画面", css: FACE, ops: [over('<div class="pq-over pq-cover"><div class="pq-card"><h3>⊘ この PC では使用を止められています</h3>もう一度使うには、止めた人に連絡してください。許可に戻ると、この画面は自動で消えます。<dl><dt>止めた人</dt><dd>sato（PC-COLD-01）</dd><dt>日時</dt><dd>2026/12/25 16:10</dd><dt>理由</dt><dd>工程の移動のため。新しい PC を使ってください</dd><dt>この PC</dt><dd>PC-HOT-01 ／ tanaka</dd></dl><button class="pz-btn">いま確かめ直す</button> <button class="pz-btn">アプリを閉じる</button></div></div>')] },
  { key: "client-up", name: "共通: 更新を指示された PC の画面", css: FACE, ops: [["script", `document.querySelector('#masterOverlay').classList.add('hidden');document.body.style.paddingTop='46px';document.body.style.boxSizing='border-box';document.body.style.height='100vh'`], over('<div class="pq-over pq-band"><span>↻</span><b>3.195.0 へ更新します</b><span>sato の指示。作業の保存をお願いします</span><span class="sp"></span><span>自動で開き直すまで</span><time>4:32</time><button class="pq-main" style="height:32px;border:0;border-radius:7px;background:#3f6590;color:#fff;font-weight:700;padding:0 14px">今すぐ更新する</button></div>')] },
);
