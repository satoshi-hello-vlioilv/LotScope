// 2026-12-dash-view-warn の 3 回目の案（2 回目は 1 位 P1 が 78.2 点で合格点 80 に届かなかった。採点者の指摘: 琥珀の札が 3 か所で繰り返してうるさい・1 件のとき件数が出ない・
// 強調の帯が選択中と同じ青・絵だけに畳む案と題を省略させる置き場は避ける・幅で形が変わる案は画面内で一貫させる）。
// 土台は P1（ことば付きの淡い札＋強調は白・上の帯を枠の中で切り抜く）。新しい案を 3 案以上入れる: Q2（札を字だけに・強調は藍以外）・Q3（道具の行に言葉つきの 1 つ＋見出しは「注意」）・
// Q4（札を題の直後に置く）・Q5（強調に「要点」の言葉を添える）。Q1 は P1 に件数を足した持ち越し。
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-dash-view-warn-3.mjs --states dash --view 1728x1152
const TRI = '<svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true" style="display:block;flex:none"><path d="M8 1.8 14.8 13.6H1.2z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/><path d="M8 6.2v3.6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/><circle cx="8" cy="11.6" r=".8" fill="currentColor"/></svg>';
const each = (body) => `
const run = () => { document.querySelectorAll('#dashGrid .db-warnb:not([data-v])').forEach((b) => { b.dataset.v = "1"; let notes = []; try { notes = JSON.parse(b.dataset.notes || '[]'); } catch (e) {} const why = notes.join('\\n'); const n = notes.length || 1; const head = (notes[0] || '').split(/[:：]/)[0]; const p = b.closest('.db-p'); ${body} }); };
run(); new MutationObserver(run).observe(document.querySelector('#dashGrid'), { childList: true, subtree: true });`;
const SOFT = ".db-warnb{background:var(--amber-soft);border:0;color:var(--amber-ink);height:22px;padding:0 8px 0 6px;gap:5px;display:inline-flex;align-items:center;font-size:12px;font-weight:700;cursor:pointer;border-radius:999px}.db-warnb:hover{background:var(--amber-pale)}.db-warnb em{font-style:normal;font-weight:700;opacity:.85;margin-left:2px}";
const EMPH = (bar) => `.db-p.is-emph{background:#fff;border:1px solid var(--line-soft);overflow:hidden}.db-p.is-emph::before{content:"";position:absolute;left:0;right:0;top:0;height:4px;background:${bar};z-index:1}.db-p.is-emph .dp-num{color:${bar}}`;

export const PROPOSALS = [
  { key: "Q1", name: "1 持ち越し（P1 に件数を足す: 「⚠ 読めない設備 1」・2 件以上は「ほか n」。強調は白＋上の帯）",
    css: `${SOFT}${EMPH("var(--h-input)")}`,
    ops: [["script", each(`b.innerHTML = '${TRI}<span>' + head + '</span><em>' + n + '</em>' + (n > 1 ? '<em>ほか ' + (n - 1) + '</em>' : '');`)]] },
  { key: "Q2", name: "2 札を字だけに（塗り・枠なし。三角＋ことば＋件数を琥珀の字で静かに。強調の帯は濃い墨色で、選択中の青と分ける）",
    css: `.db-warnb{background:transparent;border:0;color:var(--amber-ink);height:22px;padding:0 4px;gap:5px;display:inline-flex;align-items:center;font-size:12.5px;font-weight:700;cursor:pointer;border-radius:6px}.db-warnb:hover{background:var(--amber-soft)}.db-warnb em{font-style:normal;opacity:.85}${EMPH("#33414e")}`,
    ops: [["script", each(`b.innerHTML = '${TRI}<span>' + head + '</span><em>' + n + '</em>';`)]] },
  { key: "Q3", name: "3 道具の行に言葉つきの 1 つ（「⚠ 読めない設備: SL3・3 枚」）＋見出しは「⚠ 注意」の短い札。強調は白＋上の帯",
    css: `${SOFT}.v-sum{display:inline-flex;align-items:center;gap:6px;height:26px;padding:0 10px;border-radius:999px;background:var(--amber-soft);color:var(--amber-ink);font:700 12.5px/1 inherit;border:0;margin-left:8px;white-space:nowrap}${EMPH("var(--h-input)")}`,
    ops: [["script", `const run = () => { const bar = document.querySelector('#dashBar'); const bs = [...document.querySelectorAll('#dashGrid .db-warnb')]; let s = bar.querySelector('.v-sum'); if (!bs.length) { if (s) s.remove(); return; } let first = ''; try { first = (JSON.parse(bs[0].dataset.notes || '[]')[0] || ''); } catch (e) {} const t = first + '・' + bs.length + ' 枚'; if (!s) { s = document.createElement('button'); s.type = 'button'; s.className = 'v-sum'; bar.querySelector('.db-sp').insertAdjacentElement('beforebegin', s); } if (s.dataset.t !== t) { s.dataset.t = t; s.innerHTML = '${TRI}' + t; } bs.forEach((b) => { if (b.dataset.v) return; b.dataset.v = '1'; b.innerHTML = '${TRI}<span>注意</span>'; }); }; run(); new MutationObserver(run).observe(document.querySelector('#dashScreen'), { childList: true, subtree: true });`]] },
  { key: "Q4", name: "4 札を題の直後に（題に属する注意と読める。右端の道具は絞る・組むだけ。強調は白＋上の帯）",
    css: `${SOFT}.db-ph .db-warnb.v-after{margin-left:10px;flex:0 1 auto;min-width:0;overflow:hidden}${EMPH("var(--h-input)")}`,
    ops: [["script", each(`b.classList.add('v-after'); b.innerHTML = '${TRI}<span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">' + head + '</span><em>' + n + '</em>'; const h3 = p.querySelector('.db-ph h3'); if (h3) h3.insertAdjacentElement('afterend', b);`)]] },
  { key: "Q5", name: "5 強調に「要点」の言葉を添える（強調の題の後ろに「要点」の小さな札。帯は藍。注意は P1 の札）",
    css: `${SOFT}${EMPH("var(--h-input)")}.v-key{display:inline-flex;align-items:center;height:20px;padding:0 7px;border-radius:999px;border:1px solid var(--h-input);color:var(--h-input);font-size:11.5px;font-weight:700;margin-left:8px;flex:none}`,
    ops: [["script", `const run = () => { document.querySelectorAll('#dashGrid .db-p.is-emph .db-ph h3:not([data-k])').forEach((h) => { h.dataset.k = '1'; const k = document.createElement('span'); k.className = 'v-key'; k.textContent = '要点'; h.insertAdjacentElement('afterend', k); }); }; run(); new MutationObserver(run).observe(document.querySelector('#dashGrid'), { childList: true, subtree: true });`],
      ["script", each(`b.innerHTML = '${TRI}<span>' + head + '</span><em>' + n + '</em>';`)]] },
];
