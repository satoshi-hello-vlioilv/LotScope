// 採点 2026-12-lotcolor（利用者の要望 2026-12-14「設備ごとロットをまとめたイメージです。ロット番号以外で配色出来る仕組みが欲しいです」）の案の定義。
// ダッシュボードのロットの流れ（lotgantt）の色分けを、パネルの上で替えられ、色の意味が見え、条件で決める区分（ロットの状態・式の列）でも分けられるようにする。
// 撮る状態は dash-lotcolor（LOT_LAYOUT の 2 枚）・-open（色分けを開いた所）・-col（列の値〈合金〉にした所）・-lt（LT の長さにした所）・-edit（組む所の色分けの行）。
//
//   TPA_UI_FLOW=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-lotcolor.mjs \
//     --states dash-lotcolor,dash-lotcolor-open,dash-lotcolor-col,dash-lotcolor-lt,dash-lotcolor-edit --from dash-lotcolor [--view 1536x864]
//
// 案は dashboard-ops.js の window.__lgVariant.lc（案を撮る間だけの口。決めたら外す）を替える:
//   ctl … 替える所（foot ＝下の段の札「色 ▾」・title ＝題の行の札・seg ＝下の段の札の組〈キー・工程・LT・列 ▾〉・none ＝パネルで替えない）
//   lot … 面に「ロットの状態で分ける」（LT の長さ ＝ 期間のロットを 3 等分した短い・ふつう・長いと作業中）  hl … LT の閾値で目立たせる（赤とほかの灰）
//   ed  … 組む所の色分けの下に「条件で区分を作る」の行（列・比べ方・値 → 名前）
const V = (v) => [["script", `window.__lgVariant = ${JSON.stringify({ lc: v })};`]];
const CSS = `.lgc-leg{gap:12px}.lgc-leg .lgc-n{margin-left:3px;color:var(--muted);font-weight:400}
.lgc-wrap{position:relative;display:inline-flex;flex:none}
.lgc-btn{display:inline-flex;align-items:center;gap:5px;height:24px;padding:0 8px;border:1px solid var(--line);border-radius:4px;background:var(--surface);color:var(--ink);font:inherit;font-size:12px;cursor:pointer;white-space:nowrap}
.lgc-btn svg{width:14px;height:14px}.lgc-btn b{font-weight:700}.lgc-btn[aria-expanded=true]{border-color:var(--info-ink);box-shadow:0 0 0 2px var(--info-pale,#e6f0f8)}
.lgc-lab{color:var(--muted)}.lgc-lab b{color:var(--ink)}
.og-foot:has(.lgc-menu),.lg-wrap:has(.lgc-menu),.db-pb:has(.lgc-menu),.db-ph:has(.lgc-menu),.db-p:has(.lgc-menu){overflow:visible!important}.db-p:has(.lgc-menu){z-index:20}
.lgc-menu{position:absolute;left:0;bottom:30px;z-index:40;width:540px;display:grid;grid-template-columns:1fr 1fr;grid-template-areas:"top top" "k c" "s c" "foot foot";align-items:start;padding:8px 0;border:1px solid var(--line);border-radius:6px;background:var(--surface);box-shadow:0 6px 20px rgba(20,32,45,.18);color:var(--ink);font-size:12.5px;white-space:normal;text-align:left}
.lgc-title .lgc-menu{bottom:auto;top:30px;left:auto;right:0}.lgc-menu.is-cols{width:330px;grid-template-columns:1fr;grid-template-areas:"top" "c" "foot"}
.lgc-top{grid-area:top}.lgc-sk{grid-area:k}.lgc-sc{grid-area:c;border-left:1px solid var(--line);align-self:stretch}.lgc-ss{grid-area:s;border-bottom:0!important}.lgc-foot{grid-area:foot;border-top:1px solid var(--line)}
.lgc-menu.is-cols .lgc-sc{border-left:0}.lgc-menu:not(:has(.lgc-ss)) .lgc-sk{border-bottom:0}
.lgc-top{padding:2px 12px 8px;font-weight:700;font-size:13px;border-bottom:1px solid var(--line)}.lgc-top small{display:block;font-weight:400;color:var(--muted);font-size:12px;margin-top:2px}
.lgc-sec{padding:6px 0 4px;border-bottom:1px solid var(--line)}.lgc-h{padding:0 12px 3px;color:var(--muted);font-size:12px;font-weight:700}
.lgc-it{display:flex;align-items:center;gap:8px;width:100%;height:26px;padding:0 12px;border:0;background:none;color:inherit;font:inherit;text-align:left;cursor:pointer}
.lgc-it:hover{background:var(--hover,#eef3f8)}.lgc-it i{width:12px;height:12px;border:1.5px solid var(--muted);border-radius:50%;flex:none}.lgc-it.on i{border:4px solid var(--info-ink)}
.lgc-it span,.lgc-it small{white-space:nowrap}.lgc-it small{margin-left:auto;color:var(--muted);font-size:12px}
.lgc-hl{display:flex;align-items:center;gap:4px;padding-right:12px;font-size:12.5px}.lgc-hl .lgc-it{width:auto;padding-right:2px}.lgc-hl input{width:46px;height:22px;font:inherit;padding:0 4px;border:1px solid var(--line);border-radius:3px}
.lgc-foot{display:flex;flex-direction:column;align-items:flex-start;gap:2px;padding:8px 12px 2px}.lgc-link{white-space:nowrap;border:0;background:none;color:var(--info-ink);font:inherit;font-weight:700;padding:0;cursor:pointer}.lgc-foot small{display:block;color:var(--muted);font-size:12px;margin-top:2px}
.lgc-seg{display:inline-flex;align-items:center;gap:0}.lgc-segl{margin-right:6px;color:var(--muted)}
.lgc-sg{height:24px;padding:0 8px;border:1px solid var(--line);margin-left:-1px;background:var(--surface);color:var(--ink);font:inherit;font-size:12px;white-space:nowrap;cursor:pointer}
.lgc-seg>.lgc-sg:first-of-type{border-radius:4px 0 0 4px}.lgc-seg-col .lgc-sg{border-radius:0 4px 4px 0}.lgc-sg.on{background:var(--info-ink);border-color:var(--info-ink);color:#fff;font-weight:700}
.lgc-seg-col{margin-left:-1px}`;
// 案 B: 題の行の札（下の段は凡例だけ）
const CSS_TITLE = `.db-ph .lgc-wrap{margin-left:6px}`;
// 案 F: 組む所の色分けの下に「条件で区分を作る」の行（見た目だけの写し）
const ED_ROW = `<div class="de-row v-lcrule"><label class="de-l">区分</label><span class="v-lcr"><select><option>入側板厚</option></select><select><option>≧</option></select><input value="3"><span>→</span><input value="厚"><small>ほか→薄</small><button type="button">＋ 条件</button></span></div>`;
const CSS_ED = `.v-lcrule{flex-wrap:nowrap}.v-lcrule .de-l{flex:none}.v-lcr{flex-wrap:nowrap!important;display:flex;align-items:center;gap:6px;flex-wrap:wrap}.v-lcr select{width:auto;min-width:0}.v-lcr select{width:110px!important}.v-lcr select+select{width:56px!important}.v-lcr input{width:48px;height:30px;padding:0 6px;border:1px solid var(--line);border-radius:4px;font:inherit}
.v-lcr small{color:var(--muted);white-space:nowrap}.v-lcr button{white-space:nowrap;height:28px;padding:0 8px;border:1px dashed var(--line);border-radius:4px;background:none;color:var(--info-ink);font:inherit;font-weight:700}`;
const ED = [["script", `new MutationObserver(() => { const r = document.querySelector("#dbEditor [data-de-ocolor]")?.closest(".de-row");
  if (r && !r.nextElementSibling?.classList.contains("v-lcrule")) r.insertAdjacentHTML("afterend", ${JSON.stringify(ED_ROW)}); }).observe(document.documentElement, { childList: true, subtree: true });`]];
// 2 回目（1 回目の採点の指摘を全部の案に入れる: 札は凡例の入れ物の外〈下の段が詰まっても隠れない・切れない〉・灰の地なし・
// LT の色は白地で 4.5 以上〈短い 青・ふつう 灰・長い 赤〉・面の数〈n 種類〉と 2 層の説明を外し、替えた時だけ「↺ 組んだ色に戻す」・
// 組む所の色分けの行は、いまパネルで効いている色〈この PC で替えた色〉を出す。ロットの状態〈LT の長さ〉はどの案にも）
//   G … A の直し（下の段の探す欄の右に「色 ▾」、凡例）  L … C の直し（下の段に 1 つにつながった札の組［鋳造番号｜工程｜LT の長さ｜列 ▾］）
//   J … 添え書きの行の右に「色 ▾」と凡例（下の段は今のまま。新）  K … 題の行の「絞る」の左に「色 ▾」の道具・凡例は下の段（新）
//   M … J ＋ 面の候補ごとに色の見本（新）
const CSS2 = `.lgc-wrap{position:relative;display:inline-flex;flex:none;align-items:center}
.lgc-btn{display:inline-flex;align-items:center;gap:5px;height:22px;padding:0 8px;border:1px solid var(--line);border-radius:4px;background:var(--surface);color:var(--ink);font:inherit;font-size:12px;line-height:1;cursor:pointer;white-space:nowrap}
.lgc-btn svg,.lgc-tbtn svg{width:14px;height:14px;flex:none}.lgc-btn b{font-weight:700}.lgc-btn[aria-expanded=true],.lgc-tbtn[aria-expanded=true]{border-color:var(--info-ink)}
.lgc-btn.is-over,.lgc-tbtn.is-over{border-color:var(--info-ink);background:var(--info-pale,#e6f0f8)}
.lgc-tbtn{display:inline-flex;align-items:center;gap:4px}
.lgc-leg{gap:12px}.lgc-lab{color:var(--muted)}.lgc-lab b{color:var(--ink)}
.og-foot:has(.lgc-menu),.lg-wrap:has(.lgc-menu),.db-pb:has(.lgc-menu),.db-ph:has(.lgc-menu),.db-psub:has(.lgc-menu),.db-p:has(.lgc-menu){overflow:visible!important}.db-p:has(.lgc-menu){z-index:20}
.lgc-menu{position:absolute;left:0;bottom:28px;z-index:40;width:500px;display:grid;grid-template-columns:1fr 1fr;grid-template-areas:"top top" "k c" "s c" "foot foot";align-items:start;padding:6px 0 4px;border:1px solid var(--line);border-radius:6px;background:var(--surface);box-shadow:0 6px 20px rgba(20,32,45,.18);color:var(--ink);font-size:12.5px;font-weight:400;white-space:normal;text-align:left}
.lgc-sub .lgc-menu,.lgc-tool .lgc-menu{bottom:auto;top:28px}.lgc-tool .lgc-menu{left:auto;right:0}
.lgc-menu.is-cols{width:240px;grid-template-columns:1fr;grid-template-areas:"top" "c" "foot"}
.lgc-top{grid-area:top;display:flex;align-items:center;gap:8px;padding:2px 12px 6px;font-weight:700;font-size:13px;border-bottom:1px solid var(--line)}
.lgc-back{margin-left:auto;border:0;background:none;color:var(--info-ink);font:inherit;font-size:12px;font-weight:700;padding:0;cursor:pointer;white-space:nowrap}
.lgc-sec{padding:6px 0 4px}.lgc-h{padding:0 12px 3px;color:var(--muted);font-size:12px;font-weight:700}
.lgc-sk{grid-area:k;border-bottom:1px solid var(--line)}.lgc-sc{grid-area:c;border-left:1px solid var(--line);align-self:stretch}.lgc-ss{grid-area:s}.lgc-menu.is-cols .lgc-sc{border-left:0}
.lgc-it{display:flex;align-items:center;gap:8px;width:100%;height:26px;padding:0 12px;border:0;background:none;color:inherit;font:inherit;text-align:left;cursor:pointer}
.lgc-it:hover{background:var(--hover,#eef3f8)}.lgc-it .lgc-r{width:12px;height:12px;border:1.5px solid var(--muted);border-radius:50%;flex:none}.lgc-it.on .lgc-r{border:4px solid var(--info-ink)}.lgc-it.on span{font-weight:700}
.lgc-it span{white-space:nowrap}.lgc-pv{margin-left:auto;display:inline-flex;gap:2px}.lgc-pv i{width:10px;height:10px;border-radius:2px}
.lgc-foot{grid-area:foot;display:flex;flex-direction:column;align-items:flex-start;gap:2px;padding:7px 12px 3px;border-top:1px solid var(--line)}
.lgc-link{white-space:nowrap;border:0;background:none;color:var(--info-ink);font:inherit;font-weight:700;padding:0;cursor:pointer}.lgc-foot small{color:var(--muted);font-size:12px}
.lgc-seg{display:inline-flex;align-items:center;flex:none}.lgc-segl{margin-right:6px;color:var(--muted)}.lgc-segs{display:inline-flex;border:1px solid var(--line);border-radius:4px;overflow:visible;background:var(--surface)}
.lgc-sg{height:20px;padding:0 8px;border:0;border-left:1px solid var(--line);background:none;color:var(--ink);font:inherit;font-size:12px;line-height:1;white-space:nowrap;cursor:pointer}
.lgc-segs>.lgc-sg:first-child{border-left:0;border-radius:3px 0 0 3px}.lgc-seg-col .lgc-sg{border-radius:0 3px 3px 0}.lgc-sg.on{background:var(--info-ink);color:#fff;font-weight:700}
.db-psub.lgc-subrow{display:flex;align-items:center;gap:12px;overflow:visible}.lgc-meta{flex:0 1 auto;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.lgc-subrow .lgc-wrap{margin-left:auto}.lgc-subrow .lgc-leg{flex:0 1 auto;min-width:0;overflow:hidden;font-size:12px;color:var(--muted);white-space:nowrap}`;
const V2 = (v) => [["script", `window.__lgVariant = ${JSON.stringify({ lc: v })};`]];
export const ROUND2 = [
  { key: "現", name: "現 今の形（色分けは組む所の 1 行だけ・凡例は列の値のときだけ）", css: "", ops: [] },
  { key: "G", name: "G 下の段の探す欄の右に「色 ▾」と凡例（A の直し）", css: CSS2, ops: V2({ ctl: "foot" }) },
  { key: "J", name: "J 添え書きの行の右に「色 ▾」と凡例（下の段は今のまま）", css: CSS2, ops: V2({ ctl: "sub" }) },
  { key: "K", name: "K 題の行の「絞る」の左に「色 ▾」の道具・凡例は下の段", css: CSS2, ops: V2({ ctl: "tool" }) },
  { key: "L", name: "L 下の段につながった札の組［鋳造番号｜工程｜LT の長さ｜列 ▾］と凡例（C の直し）", css: CSS2, ops: V2({ ctl: "seg" }) },
  { key: "M", name: "M J ＋ 面の候補ごとに色の見本", css: CSS2, ops: V2({ ctl: "sub", prev: true }) },
];

// 3 回目（2 回目は 1 位 M 74.4 点で届かず。採点の指摘をすべての案に入れた: LT の境は終わったロットだけで決め、作業中は別の区分〈紫〉・LT の色は 短い 青／ふつう 灰／長い 焦げ橙
// 〈「いま」の線の赤と分ける〉・記号の凡例の「工程の作業」は白抜きの形〈色の凡例の灰と分ける〉・色の凡例を主に〈濃い字〉・1280 でも何も消えない置き方）
//   N … 下の段: 探す｜色 ▾（今の値）｜色の凡例（主）｜右に「記号と使い方 ▾」（記号の凡例と使い方の一言を畳む。新）
//   P … 添え書きの行に 色 ▾・色の凡例・「記号と使い方 ▾」を 1 か所に（下の段は探す欄と使い方の一言。M の直し・新）
//   T … N ＋ 色の凡例を押すとその区分のロットだけ浮く・区分ごとのロット数（新）
//   U … 下の段を 2 段に: 上の段に 探す・色 ▾・色の凡例（主）・使い方の一言、下の段に記号の凡例（新）
//   K3 … 題の行の道具に今の値（色 LT の長さ ▾）・下の段は色の凡例（主）と「記号と使い方 ▾」（K の直し）
// 撮る状態に dash-lotcolor-more（LT の長さのまま「長い」を押して浮かせ、「記号と使い方」を開いた所）を足した
const CSS3 = CSS2 + `
.og-key .lg-k-bead,.lgc-keys .lg-k-bead{background:#fff!important;box-shadow:inset 0 0 0 1.5px #5f6d78}
.lgc-leg{color:var(--ink);font-weight:600}.lgc-leg i{width:12px;height:10px}
.lgc-chip{display:inline-flex;align-items:center;gap:4px;height:22px;padding:0 7px;border:1px solid var(--line);border-radius:11px;background:var(--surface);color:var(--ink);font:inherit;font-size:12px;font-weight:600;line-height:1;white-space:nowrap;cursor:pointer}
.lgc-chip:hover{border-color:var(--info-ink)}.lgc-chip.on{border-color:var(--info-ink);background:var(--info-pale,#e6f0f8)}.lgc-chip.off{opacity:.55}.lgc-chip small{color:var(--muted);font-weight:400;font-variant-numeric:tabular-nums}
.lg-lot.lgc-dim{opacity:.13}
.lgc-symw{margin-left:auto}.lgc-sym{color:var(--muted)}
.og-foot:has(.lgc-symp),.lg-wrap:has(.lgc-symp),.db-pb:has(.lgc-symp),.db-psub:has(.lgc-symp),.db-p:has(.lgc-symp){overflow:visible!important}.db-p:has(.lgc-symp){z-index:20}
.lgc-symp{--lg-gray:#5a6f77;position:absolute;right:0;bottom:28px;z-index:40;width:300px;padding:6px 0 8px;border:1px solid var(--line);border-radius:6px;background:var(--surface);box-shadow:0 6px 20px rgba(20,32,45,.18);color:var(--ink);font-size:12.5px;font-weight:400;white-space:normal;text-align:left}
.lgc-sub .lgc-symp{bottom:auto;top:28px}.lgc-symp .lgc-h{padding:4px 12px 4px}.lgc-symp p{margin:0;padding:0 12px;line-height:1.55}
.lgc-keys{display:flex;flex-direction:column;gap:5px;padding:0 12px 8px}.lgc-keys>span{display:flex;gap:6px;align-items:center;white-space:nowrap}.lgc-keys i{width:12px;height:9px;border-radius:2px;display:inline-block;flex:none}
.og-foot.lgc-two{flex-wrap:wrap;row-gap:1px;height:auto!important;flex:none;overflow:visible}.og-foot .lgc-row2{flex-basis:100%;order:9;font-size:11.5px}
.lgc-subrow .lgc-symw{margin-left:0}`;
const HINT_FOLD = `.og-foot .lg-hint{display:none}`;
export const PROPOSALS = [
  { key: "現", name: "現 今の形（色分けは組む所の 1 行だけ・凡例は列の値のときだけ）", css: "", ops: [] },
  { key: "N", name: "N 下の段: 探す｜色 ▾（今の値）｜色の凡例（主）｜右に「記号と使い方 ▾」", css: CSS3 + HINT_FOLD, ops: V2({ ctl: "foot", sym: "fold", r3: true, prev: true }) },
  { key: "P", name: "P 添え書きの行に 色 ▾・色の凡例・「記号と使い方 ▾」を 1 か所に（M の直し）", css: CSS3, ops: V2({ ctl: "sub", sym: "up", r3: true, prev: true }) },
  { key: "T", name: "T N ＋ 色の凡例を押すとその区分だけ浮く・区分ごとのロット数", css: CSS3 + HINT_FOLD, ops: V2({ ctl: "foot", sym: "fold", r3: true, prev: true, chips: true }) },
  { key: "U", name: "U 下の段を 2 段: 上に 探す・色 ▾・色の凡例（主）・使い方、下に記号の凡例（小）", css: CSS3, ops: V2({ ctl: "foot", sym: "row2", r3: true, prev: true }) },
  { key: "K3", name: "K3 題の行の道具に今の値（色 LT の長さ ▾）・下の段は色の凡例（主）と「記号と使い方 ▾」（K の直し）", css: CSS3 + HINT_FOLD, ops: V2({ ctl: "tool", sym: "fold", r3: true, prev: true }) },
];

// 2 回目の案（1 位 M 74.4 点で届かず。記録のために残す）は ROUND2、
// 1 回目の案（1 位 A 68.7 点で届かず。記録のために残す。2 回目の口では B・D・E・F は撮れない）
export const ROUND1 = [
  { key: "現", name: "現 今の形（色分けは組む所の 1 行だけ・凡例は列の値のときだけ）", css: "", ops: [] },
  { key: "A", name: "A 下の段に「色 ▾」の札と凡例（面: キーと工程・列の値）", css: CSS, ops: V({ ctl: "foot" }) },
  { key: "B", name: "B 題の行に「色 ▾」の札（下の段は凡例だけ）", css: CSS + CSS_TITLE, ops: V({ ctl: "title" }) },
  { key: "C", name: "C 下の段に札の組［キー｜工程｜LT の長さ｜列 ▾］と凡例", css: CSS, ops: V({ ctl: "seg", lot: true }) },
  { key: "D", name: "D A ＋ 面に「ロットの状態で分ける」（LT の長さ 3 段・作業中）", css: CSS, ops: V({ ctl: "foot", lot: true }) },
  { key: "E", name: "E D ＋ LT が n h 以上を目立たせる（赤とほかの灰）", css: CSS, ops: V({ ctl: "foot", lot: true, hl: true, hlH: 48 }) },
  { key: "F", name: "F パネルでは替えない（凡例だけ）＋ 組む所の色分けの下に「条件で区分を作る」行", css: CSS + CSS_ED, ops: [...V({ ctl: "none", lot: true }), ...ED] },
];
