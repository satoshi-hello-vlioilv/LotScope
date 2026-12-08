// ダッシュボードの「編集」の改良の案 2 回目（1 回目は D2 が 75.1 点で不合格。D2 の 2 段を土台に、保存の主従・流れの印・パネルのボタンの字と絵・分割ボタンの新案）。元: （版 3.149.0。利用者の依頼 2026-12-08「ダッシュボードの改良点を全部直す」の束 2。B1・B2・B3・B5）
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


// 変更のある状態（未保存）でも撮る: V_DIRTY=1 で、段の選びを替えてから撮る
const DIRTY = process.env.V_DIRTY === "1" ? [["script", "const t = [...document.querySelectorAll('#dashBar button')].find((b) => /縦に並べる/.test(b.textContent)); if (t) t.click();"]] : [];
const D2CSS = `${BASE}${STATE_CSS}#dashBar{flex-wrap:wrap;row-gap:6px}#dashBar::after{content:"";order:50;flex-basis:100%;height:0}.is-edit #dashBar > *{order:10}#dashBar [data-db-add],#dashBar .db-flow,#dashBar label.pv-ck,#dashBar [data-ds-cfg],#dashBar [data-db-undo],#dashBar .ds-mini{order:60!important}#dashBar .db-msg{order:20}#dashBar .db-sp{order:30;flex:1}#dashBar .btn-ghost,#dashBar [data-db-save],#dashBar [data-db-saveas],#dashBar .v-state{order:40}`;
// 保存の主従: 保存＝主（塗り。変更が無いときは押せない灰色）・名前を付けて保存＝従（枠なしの字）
const SAVE_CSS = `#dashBar [data-db-save]{min-width:64px;font-weight:800}#dashBar [data-db-saveas]{background:transparent;border-color:transparent;box-shadow:none;color:var(--h-input);font-weight:600;text-decoration:underline;text-underline-offset:3px;text-decoration-color:transparent}#dashBar [data-db-saveas]:hover{background:var(--surface-3);text-decoration-color:currentColor}`;
// 流れの印（① 組んで「当てる」→ ② 保存）。変更があるときは ② を強める
const FLOW_CSS = `.v-flow{display:inline-flex;align-items:center;gap:6px;font-size:12.5px;color:var(--muted);order:62!important;white-space:nowrap}.v-flow b{display:inline-flex;align-items:center;gap:4px;font-weight:600}.v-flow b i{display:inline-grid;place-items:center;width:16px;height:16px;border-radius:50%;background:var(--surface-4);color:var(--muted);font-size:11px;font-weight:700;line-height:1;font-style:normal}.v-flow .v-ar{opacity:.6}.v-flow.is-dirty b:last-child{color:var(--amber-ink);font-weight:800}.v-flow.is-dirty b:last-child i{background:var(--h-input);color:#fff}`;
const flowOp = `const und = document.querySelector('#dashBar [data-db-undo]'); if (und && !document.querySelector('#dashBar .v-flow')) { const sv2 = document.querySelector('#dashBar [data-db-save]'); const f = document.createElement('span'); f.className = 'v-flow' + (sv2 && !sv2.disabled ? ' is-dirty' : ''); f.innerHTML = '<b><i>1</i>パネルを組んで「当てる」</b><span class="v-ar">→</span><b><i>2</i>保存</b>'; und.insertAdjacentElement('afterend', f); }`;

export const PROPOSALS = [
  { key: "F3", name: "1 D2 の 2 段＋保存の主従（保存は塗りの主・名前を付けては枠なしの字の従）。パネルは絵だけ",
    css: `${D2CSS}${SAVE_CSS}`,
    ops: [["script", live(`${panelIcons("false")} ${saveState}`)], ...DIRTY] },
  { key: "G3", name: "2 F3＋流れの印（2 段目に「① パネルを組んで「当てる」→ ② 保存」。変更があると ② が強まる）",
    css: `${D2CSS}${SAVE_CSS}${FLOW_CSS}`,
    ops: [["script", live(`${panelIcons("false")} ${saveState} ${flowOp}`)], ...DIRTY] },
  { key: "H3", name: "3 F3＋パネルのボタンは「絞る」「組む」が絵＋字・「複製」「消す」だけ絵（字を残して探させない）",
    css: `${D2CSS}${SAVE_CSS}`,
    ops: [["script", live(`${panelIcons("true")} ${saveState}`)], ...DIRTY] },
  { key: "I3", name: "4 1 段のまま・保存を分割ボタンに（［保存｜▾］。▾が名前を付けて保存）。パネルは絞る・組むが絵＋字",
    css: `${BASE}${STATE_CSS}#dashBar [data-db-save]{min-width:60px;font-weight:800;border-top-right-radius:0;border-bottom-right-radius:0;margin-right:-8px}#dashBar [data-db-saveas]{font-size:0;width:26px;padding:0;border-top-left-radius:0;border-bottom-left-radius:0;border-left:1px solid var(--line)}#dashBar [data-db-saveas]::after{content:"▾";font-size:12px}#dashBar .db-msg{display:none}`,
    ops: [["script", live(`${panelIcons("true")} ${saveState}`)], ...DIRTY] },
  { key: "J3", name: "5 保存の群を 2 段目の右へ（1 段目=名前・編集中・ヒント・編集を終える／2 段目=道具の右に状態・保存・名前を付けて保存）＋流れの印",
    css: `${BASE}${STATE_CSS}${SAVE_CSS}${FLOW_CSS}#dashBar{flex-wrap:wrap;row-gap:6px}#dashBar::after{content:"";order:50;flex-basis:100%;height:0}.is-edit #dashBar > *{order:10}#dashBar [data-db-add],#dashBar .db-flow,#dashBar label.pv-ck,#dashBar [data-ds-cfg],#dashBar [data-db-undo],#dashBar .ds-mini{order:60!important}#dashBar .db-msg{order:20}#dashBar .db-sp{order:30;flex:1}#dashBar .btn-ghost{order:40}#dashBar .v-sp2{order:64;flex:1}#dashBar [data-db-save],#dashBar [data-db-saveas],#dashBar .v-state{order:70}`,
    ops: [["script", live(`${panelIcons("false")} ${saveState} ${flowOp} const f2 = document.querySelector('#dashBar .v-flow'); if (f2 && !document.querySelector('#dashBar .v-sp2')) { const sp = document.createElement('span'); sp.className = 'v-sp2'; f2.insertAdjacentElement('afterend', sp); }`)], ...DIRTY] },
];
