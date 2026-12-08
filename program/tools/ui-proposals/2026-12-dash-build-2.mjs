// ダッシュボードの「パネルを組む」画面（右の窓）の階層化の案（版 3.149.0。束 2 の B4。2 回目: 1 回目は K6 が 75.1 点で合格点に届かなかった。K6 を土台に、新しい案を足す）
//   問題（画像 dash-panel で見えたこと）: ① 左の「カラム」の説明が 4 行で、検索欄より先に読ませる ② 「見本から組む」の 4 枚の札が、いつも開いて ② 数え方の頭を押し下げる
//   ③ 左の全部の行に「行 列 値」の札が並び、どれが使っている札かが埋もれる ④ ① データ・② 数え方・③ 形 の見出しが、中身と同じ重さで、下へ送ると見えなくなる
//   ⑤ ① データは 5 段の設定（数える物・データ・設備・並び・出し方）が同じ強さで並ぶ
// 6 方向（説明を短く・見本を畳む・見出しを固定・札を静かに・説明を欄の中へ・組み合わせ）:
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-dash-build-2.mjs --states dash-panel --from dash --view 1728x1152
const live = (fn) => `const apply = () => { ${fn} }; apply(); new MutationObserver(apply).observe(document.body, { childList: true, subtree: true });`;
// 左の説明を 1 行に（全文は title へ）
const shortCap = `{ const sm = document.querySelector('.pv-fields .pv-cap small'); if (sm && sm.dataset.v !== '1') { sm.dataset.v = '1'; sm.title = sm.textContent; sm.textContent = '札を押すか、右の文へ引きます'; } }`;
// 見本から組むを、はじめは畳む（「畳む ▴」を 1 回押す）
const foldSample = `{ const b = document.querySelector('#deSent .cp-ex .de-link'); if (b && document.body.dataset.vFold !== '1' && /畳む/.test(b.textContent)) { document.body.dataset.vFold = '1'; b.click(); } }`;
// 説明は検索欄の薄い字（placeholder）へ
const capToPh = `{ const sm = document.querySelector('.pv-fields .pv-cap small'); const inp = document.querySelector('#deSearch'); if (sm && inp && sm.dataset.v !== '1') { sm.dataset.v = '1'; inp.placeholder = 'カラムを検索（札を押すと右の文に入ります）'; inp.title = sm.textContent; sm.hidden = true; } }`;
// 見出し（① データ ② 数え方 ③ 形）を帯にして、下へ送っても上に残す
const STEP_CSS = `.de-pane .de-step{position:sticky;top:0;z-index:3;display:flex;align-items:center;gap:8px;margin:0 -6px;padding:6px 8px;border-radius:8px;background:var(--input-soft)}.de-pane .de-step b{font-size:15px}.de-pane .de-step small{color:var(--muted)}`;
// 行 列 値 の札は、使っていない物を静かに（乗せる・選ぶと戻る）
const GHOST_CSS = `.pv-fields .pv-f .pv-r:not(.on){background:transparent;border-color:transparent;color:var(--muted);box-shadow:none}.pv-fields .pv-f:hover .pv-r:not(.on),.pv-fields .pv-f:focus-within .pv-r:not(.on){background:var(--surface);border-color:var(--line)}`;

// ---- 2 回目で足す物 ----
// 見本の入口を、押せる形（枠つきの小さなボタン「見本 4 つ ▾」）に。畳む前に数を覚える
const foldSample2 = `{ const ex = document.querySelector('#deSent .cp-ex'); const b = ex && ex.querySelector('.de-link'); if (b && document.body.dataset.vFold !== '1' && /畳む/.test(b.textContent)) { document.body.dataset.vFold = '1'; document.body.dataset.vN = String(ex.querySelectorAll('.cp-exb').length); b.click(); } const b2 = document.querySelector('#deSent .cp-ex .de-link'); if (b2 && /開く/.test(b2.textContent) && b2.dataset.v !== '1') { b2.dataset.v = '1'; b2.classList.add('v-sbtn'); b2.textContent = '見本を開く ▾'; } }`;
const SBTN_CSS = `#dbEditor .cp-ex .v-sbtn{border:1px solid var(--line);border-radius:6px;padding:3px 10px;background:var(--surface);color:var(--ink);text-decoration:none;font-weight:700}#dbEditor .cp-ex .v-sbtn:hover{background:var(--surface-3)}`;
// 使っていない 行 列 値 は点線の枠（静かだが押せる形のまま）
const DASH_CSS = `.pv-fields .pv-f .pv-r:not(.on){background:transparent;border:1px dashed var(--line);color:var(--muted);box-shadow:none}.pv-fields .pv-f:hover .pv-r:not(.on),.pv-fields .pv-f:focus-within .pv-r:not(.on){background:var(--surface);border-style:solid}`;
// ① データの主従: 「数える物・データ」が主。設備・並び・出し方は左に罫を引いた従のまとまりに
const GROUP_CSS = `#deData > .de-row:nth-child(n+3){margin-left:0;padding-left:9px;border-left:3px solid var(--line-soft)}#deData > .de-row:nth-child(n+3) .de-l{color:var(--muted);font-weight:400}#deData > .de-row:nth-child(2) .de-l,#deData > .de-row:nth-child(1) .de-l{font-weight:700;color:var(--ink)}#deData .de-splits{flex-wrap:wrap;gap:4px}`;
// 見出しは細い罫（帯を塗らない）。固定のとき背景は面の色
const RULE_CSS = `.de-pane .de-step{position:sticky;top:0;z-index:3;display:flex;align-items:center;gap:8px;margin:0;padding:6px 2px 4px;background:var(--surface);border-bottom:2px solid var(--line)}.de-pane .de-step b{font-size:15px}.de-pane .de-step small{color:var(--muted)}`;
// 説明は 1 行＋「?」（押さなくても乗せると全文）
const qCap = `{ const sm = document.querySelector('.pv-fields .pv-cap small'); if (sm && sm.dataset.v !== '1') { sm.dataset.v = '1'; const full = sm.textContent; sm.textContent = '札を押すか、右の文へ引きます '; const q = document.createElement('span'); q.className = 'v-q'; q.title = full; q.textContent = '?'; sm.append(q); } }`;
const Q_CSS = `.v-q{display:inline-flex;align-items:center;justify-content:center;width:16px;height:16px;border:1px solid var(--line);border-radius:50%;font-size:11px;color:var(--muted);cursor:help;vertical-align:1px}`;
export const PROPOSALS = [
  { key: "L1", name: "1 K6 に、見本の入口を枠つきボタン「見本を開く ▾」にする（見つけやすく）",
    css: `${STEP_CSS}${GHOST_CSS}${SBTN_CSS}`,
    ops: [["script", live(`${foldSample2} ${shortCap}`)]] },
  { key: "L2", name: "2 K6 に、使っていない 行 列 値 を点線の枠にする（押せる形を残す）",
    css: `${STEP_CSS}${DASH_CSS}`,
    ops: [["script", live(`${foldSample} ${shortCap}`)]] },
  { key: "L3", name: "3 K6 に、① データの主従（数える物・データが主、設備・並び・出し方は左に罫の従）",
    css: `${STEP_CSS}${GHOST_CSS}${GROUP_CSS}`,
    ops: [["script", live(`${foldSample} ${shortCap}`)]] },
  { key: "L4", name: "4 K6 に、見出しを細い罫にして青い帯を減らす（色数を減らす）",
    css: `${RULE_CSS}${GHOST_CSS}`,
    ops: [["script", live(`${foldSample} ${shortCap}`)]] },
  { key: "L5", name: "5 K6 に、左の説明を 1 行＋「?」（乗せると全文）にして説明を探させない",
    css: `${STEP_CSS}${GHOST_CSS}${Q_CSS}`,
    ops: [["script", live(`${foldSample} ${qCap}`)]] },
  { key: "L6", name: "6 組み合わせ（見本の入口ボタン＋点線の札＋① の主従＋細い罫の見出し＋「?」）",
    css: `${RULE_CSS}${DASH_CSS}${SBTN_CSS}${GROUP_CSS}${Q_CSS}`,
    ops: [["script", live(`${foldSample2} ${qCap}`)]] },
];
