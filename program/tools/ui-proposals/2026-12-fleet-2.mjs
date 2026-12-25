// 利用状況（使用者の一覧）の並べ替え・使用の許可/禁止・強制の版更新の案（2 回目）。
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

const need=(r)=>out(r)&&!r[5]&&!["wait","old"].includes(r[9]);
const sw2=(r)=>r[9]==="me"?'<span class="m-none" title="自分と開発者は禁止できません">いつも許可</span>':sw(r,false)+'<span class="pq-sw">'+(r[5]?"禁止":"許可")+'</span>';
const last=(r)=>r[4]?chip("● 使用中","c-on"):'<span class="pq-last">'+r[6]+'</span>';
const ver2=(r)=>'<span class="pz-ver">'+r[3]+'</span>'+(r[2]==="開発者"?'<span class="pq-t" title="開発者の PC は試しの版を使うので数えません">対象外</span>':!out(r)?'<span class="pq-t ok">✓ 最新</span>':r[5]?'<span class="pq-t" title="使用を許可に戻してから更新させられます">禁止中</span>':r[9]==="wait"?'<span class="pq-t wait" title="sato が 5 分前に指示。相手が開き直すと終わります">更新待ち</span><button class="pq-lk">取り消す</button>':r[9]==="old"?'<span class="pq-t warn" title="この版は強制の更新に対応していません。次に開き直したとき、配る版になります">次に開くと更新</span>':'<button class="pq-up">↻ 更新させる</button>');
const act2=(r)=>['<button class="pq-lk">履歴</button>'+(r[4]?'<span class="pq-lk is-gap">記録を消す</span>':'<button class="pq-lk del">記録を消す</button>'),"pz-acts"];
const num=(v)=>[v,"pq-num"];
const HEAD=th("PC名")+th("ログインID")+th("権限区分")+th("使用の許可")+th("最後に使った")+th("版",1)+th("回数",0,"r")+th("時間",0,"r")+'<th></th>';
const rowOf=(r)=>[nm(r),idc(r),role(r),sw2(r),last(r),ver2(r),num(r[7]+" 回"),num(r[8]),act2(r)];
const why='<small>更新待ち 1・次に開くと更新 1・禁止中 1</small>';
const kf=(l,v,u,on,w="",x="",sub="")=>'<div class="pq-k '+(on?"on ":"")+w+'"><button><span>'+l+'</span><b>'+v+'<i>'+u+'</i></b>'+sub+'</button>'+x+'</div>';
const main='<button class="pq-main">3 台を更新させる…</button>';
const cards='<div class="pq-ks">'+kf("すべて",16,"台",1)+kf("いま使っている",9,"台",0)+kf("使用禁止",1,"台",0)+kf("要更新",6,"台",0,"warn",main,why)+'<div class="pq-k is-ver"><span>配る版</span><b>'+V+'</b><small>アプリの配布で決めた版</small></div></div>';
const place='<p class="pz-where" style="margin:8px 0 0">記録の置き場: 共有フォルダ <code>\\\\\\\\nas\\\\master\\\\presence_tpa</code></p>';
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
.pz-table td{height:38px}.pq-t{font-size:12.5px;font-weight:700;color:#5a6b7b;margin-left:4px}.pq-t.ok{color:var(--ok-ink)}.pq-t.wait{color:var(--h-input)}.pq-t.warn{color:var(--warn-ink)}
.pq-last{color:var(--ink)}.pq-lk{all:unset;cursor:pointer;color:var(--h-input);font-size:12.5px;padding:4px 7px;border-radius:5px}.pq-lk:hover{background:var(--input-soft)}.pq-lk.del{color:var(--danger)}.pq-lk.is-gap{visibility:hidden}
.pq-th.r button{justify-content:flex-end}.pz-table td.pq-num{text-align:right!important;font-variant-numeric:tabular-nums}
.pq-ks{display:flex;gap:10px;align-items:stretch;margin-bottom:10px}.pq-k{position:relative;display:flex;align-items:center;border:1px solid var(--line);border-radius:10px;background:var(--surface);min-width:118px}.pq-k>button:first-child{all:unset;cursor:pointer;display:grid;gap:1px;padding:8px 14px;flex:1;white-space:nowrap}.pq-k span{font-size:12.5px;color:var(--muted)}.pq-k b{font-size:21px;font-variant-numeric:tabular-nums}.pq-k b i{font-style:normal;font-size:12.5px;font-weight:400;color:var(--muted);margin-left:3px}.pq-k small{font-size:12px;color:var(--muted)}
.pq-k.on{border-color:var(--h-input);box-shadow:inset 0 0 0 1px var(--h-input);background:var(--input-soft)}.pq-k.on span{color:var(--h-input);font-weight:700}.pq-k.warn{background:var(--edit-bg);border-color:#f0d49a}.pq-k.warn b,.pq-k.warn small{color:var(--warn-ink)}.pq-k.warn .pq-main{margin:0 12px 0 6px}
.pq-k.is-ver{display:grid;margin-left:auto;padding:8px 14px;border-style:dashed;background:transparent;align-content:center}
.sr-sw,.pq-sw{vertical-align:middle}.pq-main{display:inline-flex;align-items:center}
.pq-up{height:24px;padding:0 10px;border-radius:12px;border:1px solid #e3b866;background:var(--warn-soft);color:var(--warn-ink);font:inherit;font-weight:700;font-size:12.5px;cursor:pointer}
.pq-x{all:unset;cursor:pointer;margin-left:7px;font-size:12px}.pq-del{padding:0;width:26px;color:var(--muted)}.pq-gap{display:inline-block;width:30px}
.pz-table .pz-acts{padding-right:10px}
@media(max-width:1600px){.pz-table td{padding-left:9px!important;padding-right:9px!important;font-size:12.5px}.pq-th button{padding:8px 9px;font-size:12.5px}.pq-th i{font-size:10px}}
@media(max-width:1400px){.pz-table td{padding-left:6px!important;padding-right:6px!important}.pq-th button{padding:8px 6px;gap:2px}.pz-table .m-chip{padding:0 7px}.pz-table .pq-up{padding:0 7px}}`;
const p = (key, name, css, body) => ({ key, name, css: CSS + css, ops: [["script", COMMON + body]] });
export const PROPOSALS = [
  p("G", "G 1 回目の A の直し（数の札・絞る札・表。列を 9 つに）", ``, `box.innerHTML=views+'<div class="pz-summary" style="grid-template-columns:repeat(3,minmax(0,130px)) max-content">'+kpi("配る版",V)+kpi("いま使っている",9,"台")+kpi("使用禁止",1,"台")+'<div class="pq-k warn"><button><span>要更新</span><b>6<i>台</i></b>'+why+'</button>'+main+'</div></div>'+pills(0,["すべて 16","いま使っている 9","要更新 6","使用禁止 1"])+table(HEAD,byVer.map((r)=>tr(r,rowOf(r))).join(""))+place`),
  p("H", "H 数の札がそのまま絞り込み（札の段を 1 つに）", ``, `box.innerHTML=views+cards+table(HEAD,byVer.map((r)=>tr(r,rowOf(r))).join(""))+place`),
  p("I", "I H ＋ PC と使う人を 1 つの欄の 2 段に（列を 6 つに）", `.pq-who{display:grid;grid-template-columns:max-content max-content;align-items:center;line-height:1.3}.pq-who small{grid-row:2;color:var(--muted);font-size:12px;font-family:Consolas,monospace}.pz-table td{height:48px;line-height:1.35}`,
    `const H=th("PC名 ・ログインID")+th("権限区分")+th("使用の許可")+th("最後に使った")+th("版",1)+th("時間（回数）",0,"r")+'<th></th>';
box.innerHTML=views+cards+table(H,byVer.map((r)=>tr(r,['<div class="pq-who">'+nm(r)+'<br><small>'+r[1]+'</small></div>'.replace("<br>",""),role(r),sw2(r),last(r),ver2(r),num(r[8]+'<br><small style="color:var(--muted)">'+r[7]+' 回</small>'),act2(r)])).join(""))+place`),
  p("J", "J H ＋ 版ごとの台数の帯（押すとその版だけ）", `.pq-seg{display:flex;gap:3px;height:30px;margin-bottom:10px;align-items:stretch}.pq-seg em{font-style:normal;align-self:center;font-size:12.5px;color:var(--muted);margin-right:8px;white-space:nowrap}.pq-seg button{all:unset;box-sizing:border-box;display:flex;align-items:center;justify-content:center;border-radius:5px;font-size:12.5px;font-weight:700;cursor:pointer;white-space:nowrap;background:var(--warn-soft);color:var(--warn-ink);min-width:92px}.pq-seg .ok{background:var(--ok-soft);color:var(--ok-ink)}`,
    `box.innerHTML=views+cards+'<div class="pq-seg"><em>版の散らばり</em><button style="flex:1">3.190.0・1 台</button><button style="flex:1">3.192.0・1 台</button><button style="flex:1">3.193.0・1 台</button><button style="flex:3">3.194.0・3 台</button><button class="ok" style="flex:10">3.195.0（配る版）・10 台</button></div>'+table(HEAD,byVer.map((r)=>tr(r,rowOf(r))).join(""))+place`),
  p("K", "K H ＋ 行を選んでまとめて（許可・禁止・更新・記録）", `.pq-act{display:flex;align-items:center;gap:8px;padding:7px 12px;margin-bottom:8px;border:1px solid var(--h-input);border-radius:9px;background:var(--input-soft);font-size:13px}.pq-act b{margin-right:6px}@media(max-width:1400px){.pz-table td{padding-left:4px!important;padding-right:4px!important}.pq-th button{padding:8px 4px}.pq-lk{padding:4px 4px}}`,
    `const sel=new Set(["PC-HOT-01","PC-QA-01"]);box.innerHTML=views+cards+'<div class="pq-act"><b>2 台を選んでいます</b><button class="pz-btn">↻ 更新させる…</button><button class="pz-btn danger">使用を禁止…</button><button class="pz-btn">許可に戻す</button><button class="pz-btn">選びを外す</button></div>'+table('<th style="width:30px"><input type="checkbox"></th>'+HEAD,byVer.map((r)=>tr(r,['<input type="checkbox"'+(sel.has(r[0])?" checked":"")+(r[9]==="me"?" disabled":"")+'>',...rowOf(r)])).join(""))+place`),
];
const FACE = CSS + `.pq-over{position:fixed;z-index:9999}.pq-pop{width:410px;background:#fff;border:1px solid var(--line);border-radius:10px;box-shadow:0 14px 40px rgba(20,40,60,.28);padding:14px 16px;font-size:13px;line-height:1.6}.pq-pop h5{margin:0 0 6px;font-size:15px}.pq-pop p{margin:0 0 8px;color:var(--ink)}.pq-pop input[type=text]{width:100%;box-sizing:border-box;height:32px;border:1px solid var(--line);border-radius:7px;padding:0 9px;font:inherit}.pq-ft{display:flex;gap:8px;justify-content:flex-end;align-items:center;margin-top:12px}.pq-ft .pz-btn{height:32px;padding:0 14px}.pq-dg{height:32px;padding:0 14px;border:0;border-radius:7px;background:var(--danger);color:#fff;font:inherit;font-weight:700;font-size:13px}
.pq-pop dl{display:grid;grid-template-columns:auto 1fr;gap:3px 12px;margin:0 0 10px}.pq-pop dt{font-weight:700;white-space:nowrap}.pq-pop dd{margin:0}.pq-pop dd small{display:block;color:var(--muted);font-size:12px}.pq-pop label.o{display:grid;grid-template-columns:auto 1fr;gap:0 8px;padding:7px 9px;border:1px solid var(--line);border-radius:8px;margin-bottom:6px}.pq-pop label.o.on{border-color:var(--danger);background:var(--danger-bg)}.pq-pop label.o small{grid-column:2;color:var(--muted);font-size:12px}
.pq-cover{inset:0;background:#eef2f5;display:grid;place-items:center}.pq-card{width:540px;background:#fff;border:1px solid var(--line);border-top:5px solid var(--danger);border-radius:12px;padding:28px 32px;font-size:14px;line-height:1.8;box-shadow:0 10px 40px rgba(20,40,60,.12)}.pq-card h3{margin:0 0 8px;font-size:21px}.pq-card dl{display:grid;grid-template-columns:auto 1fr;gap:4px 16px;margin:14px 0;padding:12px 14px;background:#f5f7f9;border-radius:8px}.pq-card dt{color:var(--muted)}.pq-card dd{margin:0;font-weight:700}.pq-card .pz-btn{height:32px;padding:0 14px;margin:0 8px 0 0}
.pq-band{left:0;right:0;top:0;display:flex;align-items:center;gap:12px;height:46px;padding:0 20px;background:#fff4de;border-bottom:2px solid #e3a93c;font-size:14px;color:#5a3c00;white-space:nowrap}.pq-band b{font-size:15px}.pq-band .sp{flex:1;min-width:0}.pq-band .why{overflow:hidden;text-overflow:ellipsis;min-width:0}.pq-band time{font-size:20px;font-weight:800;font-variant-numeric:tabular-nums}.pq-band .pz-btn{height:32px;padding:0 12px;margin:0}
.pq-dim{inset:0;background:rgba(15,30,45,.45);display:grid;place-items:center}.pq-dim .pq-pop{width:460px;padding:20px 22px;font-size:14px}.pq-dim h5{font-size:17px}`;
const A = PROPOSALS.find((x) => x.key === "H"), over = (html) => ["script", `document.querySelectorAll('.pq-over').forEach(e=>e.remove());document.body.insertAdjacentHTML('beforeend',${JSON.stringify(html)})`];
const at = (sel, n) => ["script", `{const b=[...document.querySelectorAll(${JSON.stringify(sel)})][${n}].getBoundingClientRect(),o=document.querySelector('.pq-over');o.style.left=Math.min(b.left,innerWidth-460)+'px';o.style.top=Math.min(b.bottom+6,innerHeight-o.offsetHeight-12)+'px';}`];
const hide = ["script", `document.querySelector('#masterOverlay').classList.add('hidden');document.body.style.cssText='padding-top:46px;box-sizing:border-box;height:100vh'`];
const band = (t) => '<div class="pq-over pq-band"><span>↻</span><b>3.195.0 へ更新します</b><span class="why">sato（PC-COLD-01）の指示・理由: 集計の直しを入れたため</span><span class="sp"></span><span>自動で開き直すまで</span><time>' + t + '</time><button class="pz-btn">5 分延ばす（1 回だけ）</button><button class="pq-main">保存を確かめて今すぐ更新</button></div>';
PROPOSALS.push(
  { key: "ask-ban", name: "共通: 許可のスイッチを切ったとき", css: A.css + FACE, ops: [...A.ops, over('<div class="pq-over pq-pop"><h5>PC-HOT-01 ／ tanaka の使用を止めますか</h5><label class="o on"><input type="radio" checked name="q"><b>使用を禁止する</b><small>許可に戻すまで、この PC とログインID の組ではアプリを使えません。保存していない変更は、許可に戻すまで保存できません。</small></label><label class="o"><input type="radio" name="q"><b>5 分だけマスタに書けなくする（切断）</b><small>画面は見られます。5 分で自動で戻ります。</small></label><input type="text" placeholder="理由（任意・相手の画面に出ます）"><div class="pq-ft"><button class="pz-btn">やめる</button><button class="pq-dg">使用を禁止する</button></div></div>'), at(".sr-sw.on", 2)] },
  { key: "ask-up", name: "共通: 「3 台を更新させる…」を押したとき", css: A.css + FACE, ops: [...A.ops, over('<div class="pq-over pq-pop"><h5>3 台を 3.195.0 へ更新させますか</h5><dl><dt>使用中 2 台</dt><dd>PC-HOT-01・PC-QA-01<small>5 分前に知らせて開き直します。保存していない変更があれば、答えを待ちます</small></dd><dt>使っていない 1 台</dt><dd>PC-COLD-02<small>次に開いたとき、すぐに更新します</small></dd><dt style="font-weight:400;color:var(--muted)">外れる 3 台</dt><dd style="color:var(--muted)">更新待ち PC-HOT-02・禁止中 PC-SHIP-01・次に開くと更新 PC-ANF-01</dd></dl><input type="text" placeholder="理由（任意・相手の画面に出ます）"><div class="pq-ft"><button class="pz-btn">やめる</button><button class="pq-main">3 台を更新させる</button></div></div>'), at(".pq-k .pq-main", 0)] },
  { key: "client-ban", name: "共通: 禁止された PC の画面", css: FACE, ops: [over('<div class="pq-over pq-cover"><div class="pq-card"><h3>⊘ この PC では使用を止められています</h3>使うには、止めた人に連絡してください。許可に戻ると、この画面は自動で消えます。<dl><dt>止めた人</dt><dd>sato（PC-COLD-01）</dd><dt>日時</dt><dd>2026/12/25 16:10</dd><dt>理由</dt><dd>工程の移動のため。新しい PC を使ってください</dd><dt>対象</dt><dd>PC-HOT-01 ／ tanaka</dd></dl><p style="margin:0 0 12px;color:var(--warn-ink)">⚠ 保存していない変更があります。閉じると失われます。許可に戻れば続きから保存できます。</p><button class="pz-btn">いま確かめ直す</button><button class="pz-btn">アプリを閉じる</button></div></div>')] },
  { key: "client-up", name: "共通: 更新を指示された PC の画面（残り 4:32）", css: FACE, ops: [hide, over(band("4:32"))] },
  { key: "client-up0", name: "共通: 時間が来て、保存していない変更があるとき（答えるまで待つ）", css: FACE, ops: [hide, over(band("0:00") + '<div class="pq-over pq-dim"><div class="pq-pop"><h5>保存していない変更があります</h5><p>ダッシュボード「日勤の朝会」の並びを直している途中です。どちらかを選ぶと、3.195.0 で開き直します。<b>選ぶまでは開き直しません。</b></p><div class="pq-ft"><button class="pz-btn danger">捨てて更新</button><button class="pq-main">保存して更新</button></div></div></div>')] },
);
