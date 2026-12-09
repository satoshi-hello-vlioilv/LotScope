// ダッシュボードの「見る画面」の 2 つの改良の案（版 3.149.0。利用者の依頼 2026-12-08「ダッシュボードの改良点を全部直す」の束 1）
//   A1 ⚠ の札（中身は乗せるまで分からない）  A2 強調の枠（「選択中」の青と同じ色で誤読しやすい）
// 5 案 + 今。案は注意の見せ方（A1）と強調の見せ方（A2）を組にして、置き場・形を変えた 5 方向。
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-dash-view-warn.mjs --states dash --view 1728x1152
const TRI = '<svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true" style="display:block"><path d="M8 1.6 15 14H1z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/><path d="M8 6v4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/><circle cx="8" cy="11.9" r=".9" fill="currentColor"/></svg>';
const each = (body) => `
const run = () => { document.querySelectorAll('#dashGrid .db-warnb:not([data-v])').forEach((b) => { b.dataset.v = "1"; let notes = []; try { notes = JSON.parse(b.dataset.notes || '[]'); } catch (e) {} const why = notes.join('\\n'); const n = String(notes.length || 1); const p = b.closest('.db-p'); ${body} }); };
run(); new MutationObserver(run).observe(document.querySelector('#dashGrid'), { childList: true, subtree: true });`;
const EMPH_BAR = ".db-p.is-emph{background:#fff;border:1px solid var(--line-soft);box-shadow:inset 5px 0 0 var(--h-input)}.db-p.is-emph .dp-num{color:var(--h-input)}";

export const PROPOSALS = [
    { key: "A1", name: "1 アイコンだけ（⚠ を小さな三角の印に・強調は左の太い帯）",
    css: `.db-warnb{width:24px;height:24px;padding:0;justify-content:center;position:relative;border-radius:7px}.db-warnb sup{position:absolute;top:-5px;right:-5px;min-width:14px;height:14px;border-radius:7px;background:var(--amber-ink);color:#fff;font-size:11px;line-height:14px;text-align:center;font-weight:700}${EMPH_BAR}`,
    ops: [["script", each(`b.innerHTML = '${TRI}<sup>' + n + '</sup>';`)]] },
  { key: "B1", name: "2 ことば付きの札（「⚠ 読めない設備」。強調は上の帯）",
    css: `.db-warnb{height:22px;padding:0 9px 0 6px;gap:5px}.db-p.is-emph{background:#fff;border:1px solid var(--line-soft);box-shadow:inset 0 4px 0 var(--h-input)}.db-p.is-emph .dp-num{color:var(--h-input)}`,
    ops: [["script", each(`const head = why.split('\\n')[0].split(/[:：]/)[0]; b.innerHTML = '${TRI}' + head + (why.split('\\n').length > 1 ? ' 他' : ''); b.style.display = 'inline-flex'; b.style.alignItems = 'center';`)]] },
  { key: "C1", name: "3 注意の帯（見出しの下に 1 行。強調は大きな数だけ濃く）",
    css: `.db-warnb{display:none}.v-band{display:flex;align-items:center;gap:6px;margin:2px 0 4px;padding:4px 10px;border-radius:7px;background:var(--amber-soft);color:var(--amber-ink);font-size:12.5px;font-weight:700}.db-p.is-emph{background:#fff;border:1px solid var(--line-soft)}.db-p.is-emph .dp-num{color:var(--h-input);font-size:1.15em}`,
    ops: [["script", each(`p.querySelectorAll('.v-band').forEach((x) => x.remove()); const d = document.createElement('div'); d.className = 'v-band'; d.innerHTML = '${TRI}<span>' + why.replace(/\\n/g, '　') + '</span>'; const sub = p.querySelector('.db-psub'); (sub || p.firstElementChild).insertAdjacentElement('afterend', d);`)]] },
  { key: "D1", name: "4 数の横の小さな印（見出しの札は消す。強調は枠だけ藍）",
    css: `.db-warnb{display:none}.v-tri{display:inline-flex;align-items:center;margin-left:8px;color:var(--amber-ink);vertical-align:middle}.db-p.is-emph{background:#fff;border:2px solid var(--h-input)}.db-p.is-emph .dp-num{color:var(--h-input)}`,
    ops: [["script", each(`const num = p.querySelector('.dp-num, h3'); if (num) { const s = document.createElement('span'); s.className = 'v-tri'; s.title = why; s.innerHTML = '${TRI}'; num.insertAdjacentElement('afterend', s); }`)]] },
  { key: "E1", name: "5 題の点を琥珀に（札は消す。強調は左の帯＋薄い影）",
    css: `.db-warnb{display:none}.db-p.v-warn .db-dot{background:#fff!important;box-shadow:0 0 0 2px var(--amber-line);width:11px;height:11px;position:relative}.db-p.v-warn .db-dot::after{content:"!";position:absolute;inset:0;font:800 9px/11px sans-serif;color:var(--amber-ink);text-align:center}.db-p.is-emph{background:#fff;border:1px solid var(--line-soft);box-shadow:inset 5px 0 0 var(--h-input),var(--shadow-sm)}.db-p.is-emph .dp-num{color:var(--h-input)}`,
    ops: [["script", each(`p.classList.add('v-warn'); const h = p.querySelector('h3'); if (h) h.title = why;`)]] },
];
