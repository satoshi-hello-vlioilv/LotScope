// ダッシュボードの「パネルを組む」画面（右の窓）の階層化の案（版 3.149.0。束 2 の B4）
//   問題（画像 dash-panel で見えたこと）: ① 左の「カラム」の説明が 4 行で、検索欄より先に読ませる ② 「見本から組む」の 4 枚の札が、いつも開いて ② 数え方の頭を押し下げる
//   ③ 左の全部の行に「行 列 値」の札が並び、どれが使っている札かが埋もれる ④ ① データ・② 数え方・③ 形 の見出しが、中身と同じ重さで、下へ送ると見えなくなる
//   ⑤ ① データは 5 段の設定（数える物・データ・設備・並び・出し方）が同じ強さで並ぶ
// 6 方向（説明を短く・見本を畳む・見出しを固定・札を静かに・説明を欄の中へ・組み合わせ）:
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-dash-build.mjs --states dash-panel --from dash --view 1728x1152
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
export const PROPOSALS = [
  { key: "K1", name: "1 見本から組むを、はじめは畳む（4 枚の札の分だけ ② の頭が上がる）",
    css: ``,
    ops: [["script", live(foldSample)]] },
  { key: "K2", name: "2 左の説明を 1 行に（全文は乗せると）。検索欄が上に来る",
    css: ``,
    ops: [["script", live(shortCap)]] },
  { key: "K3", name: "3 見出し（① データ ② 数え方 ③ 形）を帯にして、下へ送っても上に残す",
    css: STEP_CSS,
    ops: [] },
  { key: "K4", name: "4 左の「行 列 値」の札を、使っていない物は静かに（乗せる・選ぶと戻る）。使っている札だけが浮かぶ",
    css: GHOST_CSS,
    ops: [] },
  { key: "K5", name: "5 左の説明を検索欄の薄い字へ移し、見本から組むは畳む",
    css: ``,
    ops: [["script", live(`${capToPh} ${foldSample}`)]] },
  { key: "K6", name: "6 組み合わせ（見本を畳む＋説明 1 行＋見出しの帯＋札を静かに）",
    css: `${STEP_CSS}${GHOST_CSS}`,
    ops: [["script", live(`${foldSample} ${shortCap}`)]] },
];
