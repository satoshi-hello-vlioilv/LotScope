// ダッシュボードの「編集」の改良の案（版 3.149.0。利用者の依頼 2026-12-08「ダッシュボードの改良点を全部直す」の束 2。B1・B2・B3・B5）
//   B1 編集中は全パネルに「絞る・組む・複製・消す」が常に並び、うるさい（赤の「消す」が常時出る）  B2 「保存」と「名前を付けて保存…」の主従が見えない
//   B3 編集のヒント文が 1280 幅で切れる  B5 「当てる」と「保存」の順序が書いていない（組む所の頭は別の案ファイルでなく、この比較の dash-panel で見る）
// 5 方向（置き場・見せ方・減らし方・並べ方・畳み方）:
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-dash-edit-bar.mjs --states dash-edit,dash-panel --from dash --view 1728x1152
const I = (d, extra = "") => `<svg class="v-i" viewBox="0 0 16 16" width="15" height="15" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" ${extra}>${d}</svg>`;
const ICON = {
  edit: I('<path d="M3 13l.7-3.2L11.2 2.3l2.5 2.5-7.5 7.5z"/><path d="M9.8 3.7l2.5 2.5"/>'),
  copy: I('<rect x="5.5" y="5.5" width="8" height="8" rx="1.5"/><path d="M3 10.5V4.5A1.5 1.5 0 014.5 3h6"/>'),
  trash: I('<path d="M3 4.5h10M6.2 4.5V3h3.6v1.5M4.4 4.5l.6 8.5h6l.6-8.5M7 7v4M9 7v4"/>'),
  undo: I('<path d="M5.5 6.5H10a3 3 0 010 6H6.5"/><path d="M7.5 4.5l-2 2 2 2"/>'),
  save: I('<path d="M3.5 8.5l3 3 6-7"/>'),
  more: I('<circle cx="3.5" cy="8" r=".6"/><circle cx="8" cy="8" r=".6"/><circle cx="12.5" cy="8" r=".6"/>'),
  filt: I('<path d="M2 3h12l-4.5 5.2V13l-3 1.2V8.2z"/>'),
};
// 頁の中で: 描き直しのたびに当てる（#dashBar と #dashGrid の中身が替わる）
const live = (fn) => `const apply = () => { ${fn} }; apply(); new MutationObserver(apply).observe(document.querySelector('#dashScreen') || document.body, { childList: true, subtree: true });`;
const ICONS = JSON.stringify(ICON);
const PB = `const IC = ${ICONS};`;
// パネルの見出しのボタンを絵にする（title は残す＝乗せると言葉）
const panelIcons = (keepText) => `${PB} document.querySelectorAll('#dashGrid .db-ph .db-pbtn:not([data-v])').forEach((b) => { b.dataset.v = '1'; const k = b.hasAttribute('data-db-dup') ? 'copy' : b.hasAttribute('data-db-del') ? 'trash' : b.hasAttribute('data-db-edit') ? 'edit' : b.hasAttribute('data-db-filter') ? 'filt' : ''; if (!k) return; const t = b.textContent.trim(); b.setAttribute('aria-label', b.title || t); b.innerHTML = IC[k] + (${keepText} && (k === 'edit' || k === 'filt') && t ? '<span class="v-t">' + t + '</span>' : ''); b.classList.add('v-ib'); });`;
const BASE = ".v-ib{display:inline-flex;align-items:center;gap:5px;padding:0 7px}.v-ib .v-i{flex:none}.db-pbtn.v-ib.is-danger:not(:hover){color:var(--muted)}.db-pbtn.v-ib.is-danger:hover{background:#fbe7e3;border-color:#c0392b;color:#8a2a1c}";
// 保存の状態（変更なし／未保存）を 1 つの札で見せる
const saveState = `{ const sv = document.querySelector('#dashBar [data-db-save]'); if (sv && !document.querySelector('#dashBar .v-state')) { const dirty = !sv.disabled; const s = document.createElement('span'); s.className = 'v-state' + (dirty ? ' is-dirty' : ''); s.innerHTML = '<i></i>' + (dirty ? '未保存の変更' : '変更なし'); sv.insertAdjacentElement('beforebegin', s); } }`;
const STATE_CSS = ".v-state{display:inline-flex;align-items:center;gap:6px;font-size:12.5px;color:var(--muted);margin-right:2px}.v-state i{width:8px;height:8px;border-radius:50%;background:var(--ok)}.v-state.is-dirty{color:var(--amber-ink);font-weight:700}.v-state.is-dirty i{background:var(--accent)}";

export const PROPOSALS = [
  { key: "A2", name: "1 絵にする（複製・消す・絞るは絵だけ。組むは絵＋字。元に戻すも絵。保存の状態の札を足す）",
    css: `${BASE}${STATE_CSS}.v-undo{display:inline-flex;align-items:center;gap:5px}`,
    ops: [["script", live(`${panelIcons("true")} const u = document.querySelector('#dashBar [data-db-undo]'); if (u && !u.dataset.v) { u.dataset.v = '1'; u.innerHTML = ${JSON.stringify(ICON.undo)} + '<span>元に戻す</span>'; u.classList.add('v-undo'); } ${saveState}`)]] },
  { key: "B2", name: "2 出すのは選んだ・乗せたパネルだけ（ふだんは題だけ。ボタンは絵。保存の状態の札）",
    css: `${BASE}${STATE_CSS}.is-edit #dashGrid .db-p:not(:hover):not(:focus-within) .db-ph .db-pbtn{visibility:hidden}.is-edit #dashGrid .db-p:hover .db-ph .db-pbtn,.is-edit #dashGrid .db-p:focus-within .db-ph .db-pbtn{visibility:visible}`,
    ops: [["script", live(`${panelIcons("true")} ${saveState}`)]] },
  { key: "C2", name: "3 保存を 1 つの枠にまとめる（状態＋保存＋名前を付けて保存を右に 1 つの枠。やめる/終えるは左へ）",
    css: `${BASE}${STATE_CSS}.v-save{display:inline-flex;align-items:center;gap:8px;padding:3px 3px 3px 12px;border:1px solid var(--line);border-radius:10px;background:var(--surface);margin-left:6px}.v-save .btn-primary{height:28px}.v-save .pv-btn{height:28px;border-color:transparent;background:transparent}`,
    ops: [["script", live(`${panelIcons("true")} const bar = document.querySelector('#dashBar'); if (bar && !bar.querySelector('.v-save')) { ${saveState} const st = bar.querySelector('.v-state'), sv = bar.querySelector('[data-db-save]'), sa = bar.querySelector('[data-db-saveas]'); if (st && sv && sa) { const w = document.createElement('span'); w.className = 'v-save'; sv.insertAdjacentElement('beforebegin', w); w.append(st, sv, sa); } }`)]] },
  { key: "D2", name: "4 道具を 2 段に（1 段目=ダッシュボード名・状態・保存群／2 段目=足す・並べ方・段・スライサー・元に戻す）",
    css: `${BASE}${STATE_CSS}#dashBar{flex-wrap:wrap;row-gap:6px}#dashBar::after{content:"";order:50;flex-basis:100%;height:0}.is-edit #dashBar > *{order:10}#dashBar [data-db-add],#dashBar .db-flow,#dashBar label.pv-ck,#dashBar [data-ds-cfg],#dashBar [data-db-undo],#dashBar .ds-mini{order:60!important}#dashBar .db-msg{order:20}#dashBar .db-sp{order:30;flex:1}#dashBar .btn-ghost,#dashBar [data-db-save],#dashBar [data-db-saveas],#dashBar .v-state{order:40}`,
    ops: [["script", live(`${panelIcons("false")} ${saveState}`)]] },
  { key: "E2", name: "5 最小（パネルは「組む」と「⋯」だけ。⋯に絞る・複製・消す。バーの字は絵に）",
    css: `${BASE}${STATE_CSS}.is-edit #dashGrid .db-ph .db-pbtn[data-db-filter],.is-edit #dashGrid .db-ph .db-pbtn[data-db-dup],.is-edit #dashGrid .db-ph .db-pbtn[data-db-del]{display:none}`,
    ops: [["script", live(`${panelIcons("true")} document.querySelectorAll('#dashGrid .db-ph:not([data-more])').forEach((h) => { if (!h.querySelector('[data-db-edit]') || h.querySelector('[data-db-more]')) return; h.dataset.more = '1'; const m = document.createElement('button'); m.type = 'button'; m.className = 'db-pbtn v-ib'; m.title = '絞る・複製・消す'; m.innerHTML = ${JSON.stringify(ICON.more)}; h.append(m); }); ${saveState}`)]] },
];
