// B8 の 2 回目（デザイン・書式のタブの左のカラム）。1 回目（2026-12-dash-cols.json）の最高は D5 の 78.3 点（合格点 80 に届かず）。
//   採点者が挙げた弱さ: 左を畳むと、押したタブ自体が横へ約 250px 動く（1728 で x≈1625 → 1370）。続けて押す人は押す位置を探し直す →
//   「考えさせない」「直感的」「言葉と置き場」が 7〜7.5 止まり。
//   新しい方向: 上のタブを窓の全幅の 1 段に出して、どのタブでも同じ位置・同じ高さに置く（左のカラムはその下の本体に入り、デザイン・書式では畳む）。
//   E1 全幅タブ行＋畳む / E2 E1＋余白・字を一段大きく（D5 の持ち越し）/ E3 E1＋低い画面だけ見出しの札の列 / E4 E1＋いまの選びを上のタブ行の右端に読める形で出す
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-dash-cols2.mjs --states dash-panel-design,dash-panel-fmt --from dash --view 1728x1152
import { live, T, HIDE_CSS, ROOMY_CSS, NAV_CSS, NAV_OP } from "./2026-12-dash-cols.mjs";

// 上のタブ（#dePtabs）を .de-main の中から出し、頭の行（.de-head）と本体（.de-body）の間に置く。描き直されて戻ったら、また出す（置き場が同じなら何も書かない）
const MOVE_TABS = `{ const t = document.getElementById('dePtabs'), body = document.querySelector('#dbEditor .de-body'); if (t && body && t.parentNode !== body.parentNode) body.parentNode.insertBefore(t, body); }`;
const TABROW_CSS = `#dbEditor > #dePtabs{padding:0 12px;margin:0;gap:4px;background:var(--surface-1,var(--surface));border-bottom:1px solid var(--line-soft);position:static}
#dbEditor > #dePtabs .de-ptab{margin-bottom:-1px}
#dbEditor .de-main{--de-tabs-h:0px!important}`;
const E1_CSS = `${TABROW_CSS}${HIDE_CSS}`;

// E4: いまの選び（デザインのタブ: テーマ・見せ方・スタイル・色の組）を上のタブ行の右端に読む。下へ送っても、窓の上に残る（探さない・思い出さない）
const NOW_OP = `{ const t = document.getElementById('dePtabs'); const pane = document.querySelector('.de-pane[data-pane=design]');
  if (t && pane) { const show = !pane.hidden; const parts = show ? [...pane.querySelectorAll('.de-sec')].map((s) => { const on = s.querySelector('.on, input:checked'); const lab = on ? (on.closest('label,button,.on') || on) : null; return lab ? lab.textContent.trim().replace(/\\s+/g, '') : ''; }).filter(Boolean) : [];
    const txt = parts.join(' ・ '); let n = t.querySelector('.v-now');
    if (!txt) { n?.remove(); } else { if (!n) { n = document.createElement('span'); n.className = 'v-now'; t.append(n); } if (n.textContent !== txt) n.textContent = txt; } } }`;
const NOW_CSS = `.v-now{margin-left:auto;align-self:center;max-width:55%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:12px;font-weight:700;color:var(--muted);padding:2px 10px;border-radius:999px;background:var(--input-soft)}
.v-now::before{content:"いまの選び　";font-weight:600}`;
// E3: 低い画面（高さ 900px 以下。フル HD・125% と下限）だけ、見出しの札の列を出す。広い画面では 4 段が全部見えるので出さない
const E3_NAV = `.v-nav2{display:none}@media (max-height:900px){.v-nav2{display:flex}}`;

export const PROPOSALS = [
  { key: "now", name: "今", css: "", ops: [] },
  { key: "D5", name: "D5（1 回目の最高 78.3）左を畳み、余白・字を一段大きく", css: `${HIDE_CSS}${ROOMY_CSS}`, ops: [] },
  { key: "E1", name: "E1 上のタブを窓の全幅の 1 段に出して動かさず、左のカラムをデザイン・書式で畳む", css: E1_CSS, ops: [["script", live(MOVE_TABS)]] },
  { key: "E2", name: "E2 E1＋広くなった分を余白・字の大きさに回す", css: `${E1_CSS}${ROOMY_CSS}`, ops: [["script", live(MOVE_TABS)]] },
  { key: "E3", name: "E3 E1＋低い画面だけ見出しの札の列（押すとそこへ送る）", css: `${E1_CSS}${NAV_CSS}${E3_NAV}`, ops: [["script", live(MOVE_TABS)], ["script", live(NAV_OP)]] },
  { key: "E4", name: "E4 E1＋いまの選びを上のタブ行の右端に常に読める形で出す", css: `${E1_CSS}${NOW_CSS}`, ops: [["script", live(MOVE_TABS)], ["script", live(NOW_OP)]] },
];
