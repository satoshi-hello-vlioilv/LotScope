// 2026-12-dash-view-warn の 2 回目の案（1 回目は 1 位 B1 が 75.6 点で合格点 80 に届かなかった。採点者の指摘: 札は「ことば付き」が分かりやすいが 3 枚並ぶとうるさい・
// 上の帯は角の丸みに沿って曲がる・C1 の帯は背の低いカードで数が縮み 1280 幅で消える・札を消す案は注意の面への入口が無い）。
// 新しい案を 3 案以上入れる: P2（副題の行に 1 行）・P3（道具の行に注意を 1 つ）・P4（絵＋ことばを畳む）。P1 は B1 の直し・P5 は持ち越し（1 回目の A1 に帯の直しを入れた形）。
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-dash-view-warn-2.mjs --states dash --view 1728x1152
const TRI = '<svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true" style="display:block;flex:none"><path d="M8 1.8 14.8 13.6H1.2z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/><path d="M8 6.2v3.6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/><circle cx="8" cy="11.6" r=".8" fill="currentColor"/></svg>';
const each = (body) => `
const run = () => { document.querySelectorAll('#dashGrid .db-warnb:not([data-v])').forEach((b) => { b.dataset.v = "1"; let notes = []; try { notes = JSON.parse(b.dataset.notes || '[]'); } catch (e) {} const why = notes.join('\\n'); const n = notes.length || 1; const head = (notes[0] || '').split(/[:：]/)[0]; const p = b.closest('.db-p'); ${body} }); };
run(); new MutationObserver(run).observe(document.querySelector('#dashGrid'), { childList: true, subtree: true });`;
// 強調: 白地＋上の帯。帯は角の丸みに沿わせず、枠の中で切り抜く（overflow:hidden の中の 4px の棒）
const EMPH_TOP = ".db-p.is-emph{background:#fff;border:1px solid var(--line-soft);overflow:hidden}.db-p.is-emph::before{content:\"\";position:absolute;left:0;right:0;top:0;height:4px;background:var(--h-input);z-index:1}.db-p.is-emph .dp-num{color:var(--h-input)}";
const EMPH_NUM = ".db-p.is-emph{background:#fff;border:1px solid var(--line-soft)}.db-p.is-emph .dp-num{color:var(--h-input);font-size:1.12em;text-shadow:0 0 0 currentColor}.db-p.is-emph .db-ph h3{color:var(--h-input)}";
const SOFT = ".db-warnb{background:var(--amber-soft);border:0;color:var(--amber-ink);height:22px;padding:0 8px 0 6px;gap:5px;display:inline-flex;align-items:center;font-size:12px;font-weight:700;cursor:pointer;border-radius:999px}.db-warnb:hover{background:var(--amber-pale)}";

export const PROPOSALS = [
  { key: "P1", name: "1 ことば付き札を淡くする（枠なしの淡い琥珀・件数が 2 以上のときだけ「ほか n」。強調は白＋上の帯を枠の中で切り抜く）",
    css: `${SOFT}${EMPH_TOP}`,
    ops: [["script", each(`b.innerHTML = '${TRI}<span>' + head + '</span>' + (n > 1 ? '<b style="font-weight:700;opacity:.8">ほか ' + (n - 1) + '</b>' : ''); b.style.display='inline-flex';`)]] },
  { key: "P2", name: "2 副題の行に 1 行（札は無し。「⚠ 読めない設備: SL3」を副題の行の頭に琥珀の字で。押すと注意の面。強調は白＋上の帯）",
    css: `.db-warnb.v-line{background:transparent;border:0;padding:0;height:auto;display:inline-flex;align-items:center;gap:5px;color:var(--amber-ink);font-size:12.5px;font-weight:700;cursor:pointer;margin-right:10px;text-decoration:underline;text-decoration-color:var(--amber-line);text-underline-offset:3px}${EMPH_TOP}`,
    ops: [["script", each(`b.classList.add('v-line'); b.innerHTML = '${TRI}<span>' + why.replace(/\\n/g, '　') + '</span>'; const sub = p.querySelector('.db-psub'); if (sub && !sub.hidden && sub.offsetParent) { sub.insertAdjacentElement('afterbegin', b); } else { b.style.cssText = 'margin:0 0 0 10px;min-width:0;overflow:hidden;white-space:nowrap;flex:0 1 auto'; b.querySelector('span').style.cssText = 'overflow:hidden;text-overflow:ellipsis'; p.querySelector('.db-ph h3').insertAdjacentElement('afterend', b); }`)]] },
  { key: "P3", name: "3 道具の行に注意を 1 つ（「⚠ 注意 3 枚」。パネルの見出しは小さな三角だけ。強調は数だけ濃く大きく・帯なし）",
    css: `.db-warnb{background:transparent;border:0;color:var(--amber-ink);width:22px;height:22px;padding:0;justify-content:center;display:inline-flex;align-items:center}.db-warnb b{display:none}.v-sum{display:inline-flex;align-items:center;gap:6px;height:26px;padding:0 10px;border-radius:999px;background:var(--amber-soft);color:var(--amber-ink);font:700 12.5px/1 inherit;border:0;margin-left:8px}${EMPH_NUM}`,
    ops: [["script", `const run = () => { const bar = document.querySelector('#dashBar'); const n = document.querySelectorAll('#dashGrid .db-warnb').length; let s = bar.querySelector('.v-sum'); if (!n) { if (s) s.remove(); return; } if (!s) { s = document.createElement('button'); s.type = 'button'; s.className = 'v-sum'; bar.querySelector('.db-sp').insertAdjacentElement('beforebegin', s); } const t = '注意 ' + n + ' 枚'; if (s.dataset.t !== t) { s.dataset.t = t; s.innerHTML = '${TRI}' + t; } document.querySelectorAll('#dashGrid .db-warnb:not([data-v])').forEach((b) => { b.dataset.v = '1'; b.innerHTML = '${TRI}'; }); }; run(); new MutationObserver(run).observe(document.querySelector('#dashScreen'), { childList: true, subtree: true });`]] },
  { key: "P4", name: "4 絵と件数を畳む（見出しの幅が狭いとき・複数のとき: 三角＋件数。1 件で広いとき: 三角＋ことば。強調は白＋左の帯を枠の中で切り抜く）",
    css: `${SOFT}.db-p.is-emph{background:#fff;border:1px solid var(--line-soft);overflow:hidden}.db-p.is-emph::before{content:"";position:absolute;left:0;top:0;bottom:0;width:5px;background:var(--h-input);z-index:1}.db-p.is-emph .dp-num{color:var(--h-input)}`,
    ops: [["script", each(`const w = p.getBoundingClientRect().width; b.innerHTML = '${TRI}' + (n === 1 && w > 560 ? '<span>' + head + '</span>' : '<b>' + n + '</b>');`)]] },
  { key: "P5", name: "5 持ち越し（1 回目の A1: 三角＋件数の角印。強調は白＋上の帯の直し）",
    css: `.db-warnb{width:24px;height:24px;padding:0;justify-content:center;position:relative;border-radius:7px}.db-warnb sup{position:absolute;top:-5px;right:-4px;min-width:14px;height:14px;border-radius:7px;background:var(--amber-ink);color:#fff;font-size:11px;line-height:14px;text-align:center;font-weight:700}.db-warnb b{display:none}${EMPH_TOP}`,
    ops: [["script", each(`b.innerHTML = '${TRI}<sup>' + n + '</sup>';`)]] },
];
