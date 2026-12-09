// ダッシュボードの「パネルを組む」画面（右の窓）の続き（版 3.150.0。B4 の積み残し。前の比較 2026-12-dash-build は M1 土台で 78.0 点・
//   合格点に 2.0 点届かなかった。M1 は今の画面に入っている）。残る弱さ（前の採点の "残る弱さ"）:
//   ⑤ ① データの 5 段（数える物・データ・設備・並び・出し方）が同じ強さで並び、主と従の差が無い
//   ⑥ 見出し ①②③ が下へ送ると消える（1280 では ② の途中から見出しが見えない）。固定すると上のタブと重なった（前の回の失敗）
//   ⑦ 左のカラムの全行に「行 列 値」の字が並び、名前の幅を食う・字で読まされる（アイコン化の要望）
//   ⑧ ① の今の選びが、下へ送ると見えない
// 6 方向（固定・主従をまとまりに・アイコン札・見出しに今の選び・組み合わせ 2 つ）:
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-dash-build-b.mjs --states dash-panel --from dash --view 1728x1152
const live = (fn) => `const apply = () => { ${fn} }; apply(); new MutationObserver(apply).observe(document.body, { childList: true, subtree: true });`;

// N1 固定: 上のタブ（もう固定）の下に、見出しを固定する。高さはタブの実測（--de-tabs-h）
const FIX_OP = `{ const t = document.querySelector('#dePtabs'); const m = document.querySelector('.de-main'); if (t && m) m.style.setProperty('--de-tabs-h', t.offsetHeight + 'px'); }`;
const FIX_CSS = `.de-pane .de-step{position:sticky;top:var(--de-tabs-h,36px);z-index:2;background:var(--surface);margin-top:0;padding-top:8px}`;

// N2 主従: 「数える物・データ」が主（濃い字・太字）。設備・並び・出し方は 1 つの薄い面にまとめて従に（字下げは使わず、面は負の余白で幅を保つ）
const SUB_CSS = `#deData > .de-row:nth-child(-n+2) .de-l{font-weight:800;color:var(--ink)}
#deData > .de-row:nth-child(n+3){margin-inline:-6px;padding-inline:6px;background:var(--surface-3,#f3f6f9)}
#deData > .de-row:nth-child(3){margin-top:2px;padding-top:6px;border-radius:8px 8px 0 0}
#deData > .de-row:last-child{padding-bottom:6px;border-radius:0 0 8px 8px}
#deData > .de-row:nth-child(n+3) .de-l{color:var(--muted);font-weight:600}`;

// N3 アイコン札: 行・列・値 の字を絵（3 本の横線・3 本の縦線・Σ）にする。字は読み上げ用に残し（font-size:0）、title に全文
const ICON = (d) => `url("data:image/svg+xml,${encodeURIComponent(`<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16' fill='none' stroke='black' stroke-width='1.8' stroke-linecap='round' stroke-linejoin='round'>${d}</svg>`)}")`;
const IC_ROW = ICON(`<path d='M2 4h12M2 8h12M2 12h12'/>`), IC_COL = ICON(`<path d='M4 2v12M8 2v12M12 2v12'/>`), IC_VAL = ICON(`<path d='M12 3H4l5 5-5 5h8'/>`);
const ICON_CSS = `.pv-fields .pv-f .pv-r{font-size:0;min-width:26px;width:26px;height:26px;padding:0;position:relative;color:inherit}
.pv-fields .pv-f .pv-r::before{content:"";position:absolute;inset:0;margin:auto;width:14px;height:14px;background:currentColor;-webkit-mask:var(--ic) center/contain no-repeat;mask:var(--ic) center/contain no-repeat}
.pv-fields .pv-f .pv-r.r-rows{--ic:${IC_ROW}}.pv-fields .pv-f .pv-r.r-cols{--ic:${IC_COL}}.pv-fields .pv-f .pv-r.r-vals{--ic:${IC_VAL}}`;
const ICON_OP = `document.querySelectorAll('.pv-fields .pv-f .pv-r').forEach((b) => { if (b.title) return; const k = b.classList.contains('r-rows') ? '行に置く' : b.classList.contains('r-cols') ? '列に置く' : '値にする'; b.title = k; });`;

// N4 見出しに今の選び: 「① データ 何を数えるか」の右に、いまの選び（データ・設備・出し方）を 1 行で。下へ送っても、固定した見出しで読める
const SUM_OP = `{ const st = document.querySelector('.de-pane [data-pane], .de-pane')?.querySelector('.de-step'); const src = document.querySelector('#deData select[data-de-src]'); if (st && src) { let s = st.querySelector('.v-sum'); if (!s) { s = document.createElement('span'); s.className = 'v-sum'; st.appendChild(s); }
  const eq = document.querySelector('#deData > .de-row:nth-child(3) select, #deData > .de-row:nth-child(3) button[aria-pressed=true]'); const sel = document.querySelector('#deData [aria-pressed=true]:not(.pv-r)');
  const e = document.querySelector('#deData > .de-row:nth-child(3)'); const eqt = e ? (e.querySelector('button, select')?.textContent || '').replace(/[▾▴]/g, '').replace(/\\s+/g, ' ').trim() : '';
  const txt = [src.selectedOptions[0]?.textContent, eqt].filter(Boolean).join(' ・ '); if (s.textContent !== txt) s.textContent = txt; } }`;   // 同じ字なら書かない（書くと観察が回り続ける）
const SUM_CSS = `.de-pane .de-step .v-sum{margin-left:auto;font-size:12px;font-weight:700;color:var(--h-input,#0e6a6e);background:var(--input-soft);border-radius:999px;padding:2px 10px;max-width:60%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}`;

// 下へ送った所（固定の効きを見る）: 画面の高さの低い 1280 で、数え方の途中まで送る
const SCROLL_OP = `if (!window.__vScr) { window.__vScr = 1; setTimeout(() => { const m = document.querySelector('.de-main'); if (m) m.scrollTop = 330; }, 1500); }`;
const opScroll = ["script", SCROLL_OP];
const opFix = ["script", live(FIX_OP)], opIcon = ["script", live(ICON_OP)], opSum = ["script", live(SUM_OP)];
export const PROPOSALS = [
  { key: "now", name: "今（M1 を入れた画面）", css: "", ops: [] },
  { key: "N1", name: "1 見出しを固定（タブの下。高さは実測）", css: FIX_CSS, ops: [opFix] },
  { key: "N2", name: "2 ① の主従（数える物・データが主。設備・並び・出し方は薄い面の従）", css: SUB_CSS, ops: [] },
  { key: "N3", name: "3 左の 行・列・値 を絵の札に（title に全文）", css: ICON_CSS, ops: [opIcon] },
  { key: "N4", name: "4 見出しに今の選び（データ ・ 設備）の札", css: SUM_CSS, ops: [opSum] },
  { key: "N5", name: "5 固定＋主従＋絵の札", css: `${FIX_CSS}${SUB_CSS}${ICON_CSS}`, ops: [opFix, opIcon] },
  { key: "N6", name: "6 全部（固定＋主従＋絵の札＋見出しの今の選び）", css: `${FIX_CSS}${SUB_CSS}${ICON_CSS}${SUM_CSS}`, ops: [opFix, opIcon, opSum] },
  { key: "nowS", name: "今（下へ送った所）", css: "", ops: [opScroll] },
  { key: "N1S", name: "1 見出しを固定（下へ送った所）", css: FIX_CSS, ops: [opFix, opScroll] },
  { key: "N6S", name: "6 全部（下へ送った所）", css: `${FIX_CSS}${SUB_CSS}${ICON_CSS}${SUM_CSS}`, ops: [opFix, opIcon, opSum, opScroll] },
];
