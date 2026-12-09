// ダッシュボードの「パネルを組む」画面（右の窓）の続き（B4 の積み残し）2 回目。1 回目（2026-12-dash-build-b.mjs）は 1 位が N2（① の主従）・N1（見出しの固定）の
//   79.7 点で、合格点 80 に届かなかった。絵の札（N3）・見出しの今の選び（N4）は色と調子・直感が下がったので外す。持ち越し: N1（固定）と N2（主従）。
//   1 回目の採点が指した弱さ: 面（#f4f7f9）は白との差が約 1.07:1 でほぼ見えない／出し方は結果を決める重い選びなのに「従」になる／1280 で ① が縦に 16〜20px 伸びる／
//   固定は 1728 では効かない（表が収まる）／見出しの固定は罫の 4px 下に鎖が詰まる
// 新しい案（R2〜R6）: 出し方を主に戻す・面を濃くして縦を詰める・左の罫で まとまりを見せる・見出しの固定をやめて「段の札の列（目次）」を固定する・組み合わせ
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-dash-build-b2.mjs --states dash-panel --from dash --view 1728x1152
const live = (fn) => `const apply = () => { ${fn} }; apply(); new MutationObserver(apply).observe(document.body, { childList: true, subtree: true });`;

// 持ち越し N1: 見出しを固定（タブの下。高さは実測）
const FIX_OP = `{ const t = document.querySelector('#dePtabs'); const m = document.querySelector('.de-main'); if (t && m) m.style.setProperty('--de-tabs-h', t.offsetHeight + 'px'); }`;
const FIX_CSS = `.de-pane .de-step{position:sticky;top:var(--de-tabs-h,36px);z-index:2;background:var(--surface);margin-top:0;padding-top:8px}`;
// 持ち越し N2: ① の主従（数える物・データが主。設備・並び・出し方は薄い面の従）
const SUB_CSS = `#deData > .de-row:nth-child(-n+2) .de-l{font-weight:800;color:var(--ink)}
#deData > .de-row:nth-child(n+3){margin-inline:-6px;padding-inline:6px;background:var(--surface-3,#f3f6f9)}
#deData > .de-row:nth-child(3){margin-top:2px;padding-top:6px;border-radius:8px 8px 0 0}
#deData > .de-row:last-child{padding-bottom:6px;border-radius:0 0 8px 8px}
#deData > .de-row:nth-child(n+3) .de-l{color:var(--muted);font-weight:600}`;

// R2 出し方は主に戻す: 従の面は 設備・並び だけ。出し方（合算・系列に分ける…）は結果を決める重い選びなので、数える物・データと同じ濃い字
const MAINOUT_CSS = `#deData > .de-row:nth-child(-n+2) .de-l,#deData > .de-row:nth-child(5) .de-l{font-weight:800;color:var(--ink)}
#deData > .de-row:nth-child(3),#deData > .de-row:nth-child(4){margin-inline:-6px;padding-inline:6px;background:var(--surface-3,#f3f6f9)}
#deData > .de-row:nth-child(3){margin-top:2px;padding-top:6px;border-radius:8px 8px 0 0}
#deData > .de-row:nth-child(4){padding-bottom:6px;border-radius:0 0 8px 8px}
#deData > .de-row:nth-child(3) .de-l,#deData > .de-row:nth-child(4) .de-l{color:var(--muted);font-weight:600}`;
// R3 縦を詰める: 面の上下の余白を減らし、行の間も詰める（1280 で ① が伸びない）
const TIGHT_CSS = `#deData > .de-row:nth-child(3){padding-top:3px !important}#deData > .de-row:last-child{padding-bottom:3px !important}
#deData{row-gap:4px}`;
// R4 まとまりを濃く: 面を一段濃くし、左に 3px の罫（面の色の差が弱い、の指摘）。字は #4f5d69（面の上で 5.5 以上）
const FACE_CSS = `#deData > .de-row:nth-child(n+3){background:#eaf1f5;box-shadow:inset 3px 0 0 var(--line)}#deData > .de-row:nth-child(n+3) .de-l{color:#4f5d69}`;
const FACE34_CSS = `#deData > .de-row:nth-child(3),#deData > .de-row:nth-child(4){background:#eaf1f5;box-shadow:inset 3px 0 0 var(--line)}#deData > .de-row:nth-child(3) .de-l,#deData > .de-row:nth-child(4) .de-l{color:#4f5d69}`;
// R5 見出しの固定をやめ、段の札の列（① データ ② 数え方 ③ 形。押すとその段へ。いまの段が濃い）を上のタブの下に固定。はみ出すときだけ出す
const NAV_OP = `{ const m = document.querySelector('.de-main'); const t = document.querySelector('#dePtabs'); const pane = document.querySelector('.de-pane[data-pane=data]');
  if (m && t && pane && !pane.hidden) {
    const vis = () => [...pane.querySelectorAll('.de-step')].filter((s) => s.offsetParent);   // 見えている段だけ（④ 置き方は数字のパネルのときだけ）
    let steps = vis(); let nav = m.querySelector('.v-nav');
    if (nav && nav.dataset.n !== String(steps.length)) { nav.remove(); nav = null; }
    if (!nav) { nav = document.createElement('div'); nav.className = 'v-nav'; nav.dataset.n = steps.length; nav.setAttribute('role', 'navigation'); nav.setAttribute('aria-label', '段');
      nav.innerHTML = steps.map((s, i) => '<button type="button" class="v-navb" data-i="' + i + '"><i>' + (i + 1) + '</i>' + s.childNodes[1].textContent.trim() + '</button>').join('');
      t.after(nav);
      nav.addEventListener('click', (e) => { const b = e.target.closest('.v-navb'); if (!b) return; const st = vis()[+b.dataset.i];
        m.scrollTo({ top: st.getBoundingClientRect().top - m.getBoundingClientRect().top + m.scrollTop - t.offsetHeight - nav.offsetHeight - 6, behavior: 'smooth' }); });
    }
    if (!m.dataset.vNav) { m.dataset.vNav = '1'; m.addEventListener('scroll', () => { const nv = m.querySelector('.v-nav'); if (!nv) return; const base = m.getBoundingClientRect().top + t.offsetHeight + nv.offsetHeight + 12; let cur = 0;
      vis().forEach((s, i) => { if (s.getBoundingClientRect().top <= base) cur = i; });
      nv.querySelectorAll('.v-navb').forEach((b, i) => b.classList.toggle('on', i === cur)); }); }
    m.style.setProperty('--de-tabs-h', t.offsetHeight + 'px');
    const over = m.scrollHeight > m.clientHeight + 4; if (nav.hidden === over) nav.hidden = !over;
    if (!nav.querySelector('.on')) nav.querySelector('.v-navb')?.classList.add('on');
  } }`;
const NAV_CSS = `.v-nav{position:sticky;top:var(--de-tabs-h,36px);z-index:2;display:flex;gap:6px;padding:6px 2px 4px;margin-top:-10px;background:var(--surface);border-bottom:1px solid var(--line-soft)}.v-nav[hidden]{display:none}
.v-navb{display:inline-flex;align-items:center;gap:6px;border:1px solid transparent;border-radius:999px;padding:2px 12px 2px 4px;background:transparent;color:var(--muted);font:inherit;font-size:13px;font-weight:700;cursor:pointer}
.v-navb i{font-style:normal;display:inline-flex;align-items:center;justify-content:center;width:20px;height:20px;border-radius:50%;background:var(--line-soft);color:var(--ink);font-size:12px}
.v-navb:hover{background:var(--input-soft);color:var(--ink)}
.v-navb.on{background:var(--input-soft);color:var(--ink);border-color:var(--line)}.v-navb.on i{background:var(--h-input);color:var(--on-fill)}`;

const opFix = ["script", live(FIX_OP)], opNav = ["script", live(NAV_OP)];
export const PROPOSALS = [
  { key: "now", name: "今（M1 を入れた画面）", css: "", ops: [] },
  { key: "R1", name: "1 持ち越し（見出しの固定＋① の主従）", css: `${FIX_CSS}${SUB_CSS}`, ops: [opFix] },
  { key: "R2", name: "2 固定＋主従だが、出し方は主（従の面は設備・並びだけ）", css: `${FIX_CSS}${MAINOUT_CSS}`, ops: [opFix] },
  { key: "R3", name: "3 R1＋縦を詰める（面の余白・行の間）", css: `${FIX_CSS}${SUB_CSS}${TIGHT_CSS}`, ops: [opFix] },
  { key: "R4", name: "4 R1＋面を濃く＋左の罫（まとまりをはっきり）", css: `${FIX_CSS}${SUB_CSS}${FACE_CSS}`, ops: [opFix] },
  { key: "R5", name: "5 見出しの固定の代わりに、段の札の列（目次。押すとその段へ）を固定＋① の主従", css: `${SUB_CSS}${NAV_CSS}`, ops: [opNav] },
  { key: "R6", name: "6 R2（出し方は主）＋縦を詰める＋面を濃く＋見出しの固定", css: `${FIX_CSS}${MAINOUT_CSS}${TIGHT_CSS}${FACE34_CSS}`, ops: [opFix] },
];
