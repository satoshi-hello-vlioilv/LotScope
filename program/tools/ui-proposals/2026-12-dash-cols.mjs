// ダッシュボードの「パネルを組む」画面（右の窓）の「デザイン」「書式」のタブ（版 3.151.0。束 2 の B8）。
//   問題（画像 dash-panel-design・dash-panel-fmt で見えたこと）: 左の「カラム」（検索欄・札 20 個ほど・「札を押すか、右の文へ引きます」）は、
//   「データと数え方」のタブで文を組むための物なのに、デザイン・書式のタブでも窓の約 1/3 を占めたまま。使えない（押しても何も起きない）物が一番目立つ位置にあり、
//   設定の面（右）は狭く、長い（色の組・表示形式などが縦に伸びる）。「探させない・推測させない」に反する（いま使う物と使わない物が同じ強さ）。
// 6 方向（畳む・細いレール・淡く＋理由・目次に替える・畳む＋広くなった分を読みやすさに）:
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-dash-cols.mjs --states dash-panel-design,dash-panel-fmt --from dash --view 1728x1152
export const live = (fn) => `const apply = () => { ${fn} }; apply(); new MutationObserver(apply).observe(document.body, { childList: true, subtree: true });`;
// デザイン・書式のタブが開いているときだけ（データと数え方のタブでは今のまま）
export const T = `#dbEditor:has(.de-pane[data-pane="design"]:not([hidden]),.de-pane[data-pane="fmt"]:not([hidden]))`;

// D1 左のカラムを畳む（設定が窓の全幅）。データと数え方のタブへ戻れば出る
// 幅が広がると、スタイルの 7 つ目が 1 つだけ全幅に伸び、色の組（カラフル）の名前が 2 行に折れた（自作の画像で見えた崩れ）。列の数を決めて直す
const WIDE_FIX = `${T} .de-stys{display:grid;grid-template-columns:repeat(4,minmax(0,1fr))}${T} .de-palg:not(.is-mono) .de-pals{grid-template-columns:repeat(4,minmax(0,1fr))}`;
export const HIDE_CSS = `${T} .de-body{grid-template-columns:minmax(0,1fr)}${T} .de-fields,${T} .de-split{display:none}${WIDE_FIX}`;
// D2 細いレール（幅 44px）に畳む。縦書きの「カラム（データと数え方で使う）」だけ
const RAIL_CSS = `${T} .de-body{grid-template-columns:44px minmax(0,1fr)}${T} .de-split{display:none}
${T} .de-fields > *{display:none}${T} .de-fields{display:flex;align-items:flex-start;justify-content:center;padding:10px 0;border:1px dashed var(--line);border-radius:10px;background:var(--surface-3,#f3f6f9)}
${T} .de-fields::before{content:"カラム（データと数え方のタブで使います）";writing-mode:vertical-rl;font-size:12px;font-weight:700;color:var(--muted);letter-spacing:.06em}`;
// D3 淡く＋理由。幅はそのまま、押せない物に見せ、先頭に理由の 1 行
const DIM_CSS = `${T} .de-fields{position:relative}${T} .de-fields > *{opacity:.38;pointer-events:none;filter:grayscale(.6)}
${T} .de-fields::before{content:"このタブでは使いません（データと数え方のタブで札を使います）";display:block;margin:0 0 6px;padding:6px 8px;border-radius:8px;background:var(--input-soft);color:var(--ink);font-size:12px;font-weight:700;line-height:1.4}`;
// D4 左を「このタブの目次」に替える: 設定の見出し（テーマ・見せ方・スタイル・色の組…）を並べ、押すとその見出しへ送る
const TOC_OP = `{ const aside = document.querySelector('.de-fields'); const body = document.querySelector('#dbEditor'); const pane = [...document.querySelectorAll('.de-pane[data-pane=design],.de-pane[data-pane=fmt]')].find((p) => !p.hidden);
  if (aside && pane) { const secs = [...pane.querySelectorAll('.de-sec')]; const sig = pane.dataset.pane + ':' + secs.length; let toc = aside.querySelector('.v-toc');
    if (!toc || toc.dataset.sig !== sig) { toc?.remove(); toc = document.createElement('nav'); toc.className = 'v-toc'; toc.dataset.sig = sig; toc.setAttribute('aria-label', 'このタブの目次');
      toc.innerHTML = '<b>' + (pane.dataset.pane === 'design' ? 'デザイン' : '書式') + 'の目次</b>' + secs.map((s, i) => '<button type="button" data-i="' + i + '"><span>' + (s.querySelector('h4')?.childNodes[0]?.textContent || '').trim() + '</span><small>' + (s.querySelector('h4 small')?.textContent || '') + '</small></button>').join('');
      aside.append(toc); toc.addEventListener('click', (e) => { const b = e.target.closest('button'); if (!b) return; const s = [...document.querySelectorAll('.de-pane:not([hidden]) .de-sec')][+b.dataset.i]; s?.scrollIntoView({ behavior: 'smooth', block: 'start' }); }); } } }`;
const TOC_CSS = `${T} .de-fields > *:not(.v-toc){display:none}${T} .de-fields{display:block}
${T} .v-toc{display:flex;flex-direction:column;gap:4px}${T} .v-toc b{font-size:13px;margin:2px 4px 6px;color:var(--ink)}
${T} .v-toc button{display:flex;flex-direction:column;align-items:flex-start;gap:1px;border:1px solid var(--line-soft);border-radius:8px;background:var(--surface);padding:6px 10px;font:inherit;text-align:left;cursor:pointer;color:var(--ink)}
${T} .v-toc button span{font-size:13px;font-weight:800}${T} .v-toc button small{font-size:12px;color:var(--muted);font-weight:600}${T} .v-toc button:hover{background:var(--input-soft);border-color:var(--line)}`;
// D5 D1（畳む）＋広くなった分を読みやすさに（面の余白・字・押す所を一段大きく）
export const ROOMY_CSS = `${T} .de-sec{padding:12px 16px 14px}${T} .de-pane{gap:14px}${T} .de-sec h4{font-size:14px;margin-bottom:10px}
${T} .de-pane .de-seg button,${T} .de-pane .de-seg label{font-size:13.5px}`;
// D6 畳む＋目次を上に細い札の列（見出しへ送る）
export const NAV_OP = `{ const pane = [...document.querySelectorAll('.de-pane[data-pane=design],.de-pane[data-pane=fmt]')].find((p) => !p.hidden);
  if (pane) { const secs = [...pane.querySelectorAll('.de-sec')]; const sig = pane.dataset.pane + ':' + secs.length; let nav = pane.querySelector('.v-nav2');
    if (!nav || nav.dataset.sig !== sig) { nav?.remove(); nav = document.createElement('nav'); nav.className = 'v-nav2'; nav.dataset.sig = sig;
      nav.innerHTML = secs.map((s, i) => '<button type="button" data-i="' + i + '">' + (s.querySelector('h4')?.childNodes[0]?.textContent || '').trim() + '</button>').join('');
      pane.prepend(nav); nav.addEventListener('click', (e) => { const b = e.target.closest('button'); if (!b) return; [...pane.querySelectorAll('.de-sec')][+b.dataset.i]?.scrollIntoView({ behavior: 'smooth', block: 'start' }); }); } } }`;
export const NAV_CSS = `.v-nav2{display:flex;gap:6px;flex-wrap:wrap}.v-nav2 button{border:1px solid var(--line);border-radius:999px;background:var(--surface);padding:3px 12px;font:inherit;font-size:13px;font-weight:700;color:var(--ink);cursor:pointer}.v-nav2 button:hover{background:var(--input-soft)}`;

export const PROPOSALS = [
  { key: "now", name: "今", css: "", ops: [] },
  { key: "D1", name: "1 左のカラムを畳む（設定が全幅。データと数え方のタブで戻る）", css: HIDE_CSS, ops: [] },
  { key: "D2", name: "2 左を細いレール（縦書きの一言）に畳む", css: RAIL_CSS, ops: [] },
  { key: "D3", name: "3 左を淡く・押せなくし、理由の 1 行を足す（幅は今のまま）", css: DIM_CSS, ops: [] },
  { key: "D4", name: "4 左を「このタブの目次」に替える（設定の見出しを並べ、押すとそこへ送る）", css: TOC_CSS, ops: [["script", live(TOC_OP)]] },
  { key: "D5", name: "5 左を畳み、広くなった分を余白・字の大きさに回す", css: `${HIDE_CSS}${ROOMY_CSS}`, ops: [] },
  { key: "D6", name: "6 左を畳み、上に設定の見出しの札の列（押すとそこへ）を足す", css: `${HIDE_CSS}${NAV_CSS}`, ops: [["script", live(NAV_OP)]] },
];
