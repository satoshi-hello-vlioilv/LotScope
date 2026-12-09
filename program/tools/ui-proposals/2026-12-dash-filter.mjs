// ダッシュボードの「このパネルを絞る」面の改良の案（版 3.149.0。利用者の依頼 2026-12-08 の「続けて」。束 2 の B6）
//   問題（画像 dash-filter で見えたこと）: ① 変えるとすぐ効く面なのに、下の「閉じる」が琥珀の主のボタンで「確定」に読める
//   ② 説明が 2 行で長い ③ 「いま何が効いているか」が段の中（値・条件）に隠れ、閉じた段の右の薄い字でしか分からない ④ 効いている段と効いていない段が同じ見た目
// 6 方向（状態・言葉・置き場・札を上へ・段の印・組み合わせ）:
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-dash-filter.mjs --states dash-filter --from dash --view 1728x1152
const live = (fn) => `const apply = () => { ${fn} }; apply(); new MutationObserver(apply).observe(document.body, { childList: true, subtree: true });`;
// 効いている段の数と文（段の右の「.df-sum.on」を数える）
const COUNT = `const n = document.querySelectorAll('.df-pop .df-sum.on').length;`;
const status = `${COUNT} const hd = document.querySelector('.df-pop .db-pophead'); if (hd) { let s = hd.querySelector('.v-st'); if (!s) { s = document.createElement('span'); s.className = 'v-st'; hd.querySelector('b').insertAdjacentElement('afterend', s); } const t = n ? n + ' 項目が効いています' : '絞っていません'; if (s.dataset.t !== t) { s.dataset.t = t; s.className = 'v-st' + (n ? ' is-on' : ''); s.innerHTML = '<i></i>' + t; } }`;
const shortCap = `const sm = document.querySelector('.df-pop .db-pophead small'); if (sm && sm.dataset.v !== '1') { sm.dataset.v = '1'; sm.title = sm.textContent; sm.textContent = 'この PC だけの絞り込みです。変えるとすぐ効きます'; }`;
const STATUS_CSS = `.v-st{display:flex;align-items:center;gap:6px;margin:3px 0 2px;font-size:12.5px;color:var(--muted)}.v-st i{width:8px;height:8px;border-radius:50%;background:var(--faint)}.v-st.is-on{color:var(--amber-ink);font-weight:700}.v-st.is-on i{background:var(--accent)}`;
const demoteClose = `const c = document.querySelector('.df-pop [data-df-close]'); if (c && c.dataset.v !== '1') { c.dataset.v = '1'; c.className = 'pv-btn'; }`;
const renameClose = (w) => `const c = document.querySelector('.df-pop [data-df-close]'); if (c && c.dataset.v !== '1') { c.dataset.v = '1'; c.textContent = '${w}'; }`;

// V_FILT=1: 値を 1 つ外した（効いている）状態でも撮る
const FILT = process.env.V_FILT === "1" ? [["script", live("if (document.body.dataset.vFilt !== '1') { const it = document.querySelector('.df-vf [data-vf-v=\\\"A5052\\\"]'); if (it && it.checked) { document.body.dataset.vFilt = '1'; it.click(); } }")]] : [];
export const PROPOSALS = [
  { key: "G1", name: "1 状態を見出しに（「n 項目が効いています／絞っていません」）。閉じるは従のボタンに（主を無くす）",
    css: STATUS_CSS,
    ops: [["script", live(`${status} ${demoteClose}`)], ...FILT] },
  { key: "G2", name: "2 言葉を短く（説明は 1 行・全文は乗せると）。「閉じる」→「完了」（主のまま）",
    css: ``,
    ops: [["script", live(`${shortCap} ${renameClose("完了")}`)], ...FILT] },
  { key: "G3", name: "3 置き場: 閉じるを右上の ×（見出しの右）に。下の帯は「すべて外す」「パネルの条件にする」だけ",
    css: `.df-pop .db-pophead{position:relative;padding-right:30px}.v-x{position:absolute;top:-2px;right:-2px;width:28px;height:28px;border:0;border-radius:6px;background:transparent;color:var(--muted);font-size:18px;line-height:1;cursor:pointer}.v-x:hover{background:var(--surface-3);color:var(--ink)}.df-pop [data-df-close]{display:none}`,
    ops: [["script", live(`const hd = document.querySelector('.df-pop .db-pophead'); if (hd && !hd.querySelector('.v-x')) { const x = document.createElement('button'); x.type = 'button'; x.className = 'v-x'; x.title = '閉じる'; x.setAttribute('aria-label', '閉じる'); x.textContent = '×'; x.addEventListener('click', () => document.querySelector('.df-pop [data-df-close]').click()); hd.append(x); } ${shortCap}`)], ...FILT] },
  { key: "G4", name: "4 札を上へ（効いている絞りを見出しの下に札で出す。段の中を開かなくても見える）",
    css: `${STATUS_CSS}.v-up{display:flex;flex-wrap:wrap;gap:6px;padding:2px 0 6px}.v-up:empty{display:none}.df-pop.v-lift .df-valtop .df-chips{display:none}`,
    ops: [["script", live(`${status} const top = document.querySelector('.df-pop .df-top'); const src = document.querySelector('.df-pop .df-valtop .df-chips'); let up = top && top.querySelector('.v-up'); if (top && !up) { up = document.createElement('div'); up.className = 'v-up'; top.append(up); top.closest('.df-pop').classList.add('v-lift'); } if (up) { const h = src ? src.innerHTML : ''; if (up.dataset.h !== h) { up.dataset.h = h; up.innerHTML = h; } }`)], ...FILT] },
  { key: "G5", name: "5 段の印（効いている段は左に琥珀の帯＋「効いています」の札。効いていない段は薄く）",
    css: `.df-pop .df-sec{border-left:3px solid transparent;transition:none}.df-pop .df-sec:has(.df-sum.on){border-left-color:var(--accent);background:var(--amber-soft)}.df-pop .df-sec:not(:has(.df-sum.on)) .df-sech{opacity:.75}.df-pop .df-sec:has(.df-sum.on) .df-sech b::after{content:"効いています";margin-left:8px;padding:1px 7px;border-radius:999px;background:var(--amber-pale);color:var(--amber-ink);font-size:11px;font-weight:700}`,
    ops: [["script", live(`${shortCap} ${demoteClose}`)], ...FILT] },
  { key: "G6", name: "6 組み合わせ（状態の見出し＋短い説明＋札を上へ＋「完了」は従）",
    css: `${STATUS_CSS}.v-up{display:flex;flex-wrap:wrap;gap:6px;padding:2px 0 6px}.v-up:empty{display:none}.df-pop.v-lift .df-valtop .df-chips{display:none}`,
    ops: [["script", live(`${status} ${shortCap} ${demoteClose} const c2 = document.querySelector('.df-pop [data-df-close]'); if (c2 && c2.dataset.w !== '1') { c2.dataset.w = '1'; c2.textContent = '完了'; } const top = document.querySelector('.df-pop .df-top'); const src = document.querySelector('.df-pop .df-valtop .df-chips'); let up = top && top.querySelector('.v-up'); if (top && !up) { up = document.createElement('div'); up.className = 'v-up'; top.append(up); top.closest('.df-pop').classList.add('v-lift'); } if (up) { const h = src ? src.innerHTML : ''; if (up.dataset.h !== h) { up.dataset.h = h; up.innerHTML = h; } }`)], ...FILT] },
];
