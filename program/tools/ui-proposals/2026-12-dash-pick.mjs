// ダッシュボードの「セット／ダッシュボード」の選び面（道具の行の名前の札を押して開く）の改良の案（版 3.149.0。束 2 の B7）
//   問題（画像 dash-set-pop で見えたこと）: ① 見出しの説明が 2 行ずつ（右は「★＝…自分だけ → 全員（共有）→ 全員の既定 の順に…」と長い）
//   ② 置き場の見出しごとに「見える 全員　直せる 開発者だけ」が 3 回出て、名前の行より目立つ ③ 左右 2 列のどちらを選ぶと何が変わるかが、
//   選んでいる行（青）が 2 つ並ぶだけで分かりにくい（いまの位置が 1 か所で読めない） ④ 赤い「このセットを消す」「いまの物を消す」が、
//   ふつうの操作と同じ重さで並ぶ ⑤ 「「標準」のタブ ← 左へ 右へ → − セットから外す」が、何の操作かの枠も無く並ぶ
// 6 方向（言葉の短さ・見出し・いまの位置・危険の分け・操作の枠・組み合わせ）:
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-dash-pick.mjs --states dash-set-pop --from dash --view 1728x1152
const live = (fn) => `const apply = () => { ${fn} }; apply(); new MutationObserver(apply).observe(document.body, { childList: true, subtree: true });`;
const POP = `{ const pop = document.querySelector('.db-pickpop'); if (pop) {`;
const END = `} }`;
// 説明を短く（全文は title へ）
const shortHelp = `${POP} pop.querySelectorAll('.db-pophead small').forEach((s, i) => { if (s.dataset.v === '1') return; s.dataset.v = '1'; s.title = s.textContent; s.textContent = i === 0 ? '束にして、道具の行のタブで切り替えます' : '★ = 最初に開く物（先にある★が勝ちます）'; }); ${END}`;
// 見出しに番号・数え方
const numHead = `${POP} const hs = pop.querySelectorAll('.db-pophead > b'); if (hs[0] && hs[0].dataset.v !== '1') { hs[0].dataset.v = '1'; hs[0].textContent = '① セット（束）'; } if (hs[1] && hs[1].dataset.v !== '1') { hs[1].dataset.v = '1'; hs[1].textContent = '② ダッシュボード（1 枚）'; } ${END}`;
// いまの位置を 1 行に
const nowBar = `${POP} const cs = pop.querySelectorAll('.db-pcol'), sn = cs[0] && cs[0].querySelector('.db-li.on b'), dn = cs[1] && cs[1].querySelector('.db-li.on b'); let n = pop.querySelector('.v-now'); if (!n) { n = document.createElement('div'); n.className = 'v-now'; pop.prepend(n); } const h = '<span>いま開いている</span><b>' + (sn ? sn.textContent : '（セットを使わない）') + '</b><i>›</i><b>' + (dn ? dn.textContent : '') + '</b>'; if (n.dataset.h !== h) { n.dataset.h = h; n.innerHTML = h; } ${END}`;
const NOW_CSS = `.db-pickpop .v-now{grid-column:1/-1;display:flex;align-items:center;gap:8px;margin:-2px 0 10px;padding:6px 10px;border-radius:8px;background:var(--input-soft);font-size:12.5px;color:var(--muted)}.v-now b{color:var(--ink);font-size:14px}.v-now i{font-style:normal;color:var(--faint)}`;
// 置き場の見出しの「見える／直せる」は名前だけ残して薄く小さく（全文は乗せると）
const QUIET_SCOPE = `.db-pickpop .tpa-sch small{display:none}.db-pickpop .tpa-sch b{font-size:12px}`;
// 赤い消すを、文字の小さな終わりの操作へ（ふつうの操作と分ける）
const QUIET_DANGER = `.db-pickpop .pv-btn.is-danger{border-color:transparent;background:transparent;box-shadow:none;font-size:12px;color:#a3322a;text-decoration:underline;margin-left:auto}.db-pickpop .pv-btn.is-danger.is-armed{background:#fbe7e3;text-decoration:none}`;
// 「いまのタブの操作」を枠で囲む
const BOX_ACTS = `.db-pickpop .db-setacts{background:var(--surface-2);border:1px solid var(--line-soft);border-radius:8px;padding:6px 8px;gap:6px}.db-pickpop .db-setacts .db-setfor{font-weight:700;color:var(--ink);font-size:12.5px;flex-basis:100%}`;
export const PROPOSALS = [
  { key: "H1", name: "1 言葉を短く（見出しの説明は 1 行・置き場の「見える／直せる」は乗せると・全文は title）",
    css: QUIET_SCOPE,
    ops: [["script", live(shortHelp)]] },
  { key: "H2", name: "2 見出しに順（① セット（束）→ ② ダッシュボード（1 枚））。左右の関係を言葉で見せる",
    css: `.db-pickpop .db-pophead > b{font-size:14px}`,
    ops: [["script", live(`${numHead} ${shortHelp}`)]] },
  { key: "H3", name: "3 いまの位置を 1 行に（面の上に「いま開いている 現場の朝 › 標準」）。2 列の青い行はそのまま",
    css: NOW_CSS,
    ops: [["script", live(nowBar)]] },
  { key: "H4", name: "4 危険の分け（赤い「消す」は枠なしの小さな字・行の右端へ）",
    css: QUIET_DANGER,
    ops: [] },
  { key: "H5", name: "5 操作の枠（「「標準」のタブ ← 左へ 右へ → − セットから外す」を薄い枠で囲み、何の操作かを 1 行目に）",
    css: BOX_ACTS,
    ops: [] },
  { key: "H6", name: "6 組み合わせ（言葉を短く＋見出しの順＋いまの位置＋危険の分け＋操作の枠）",
    css: `${QUIET_SCOPE}${NOW_CSS}${QUIET_DANGER}${BOX_ACTS}`,
    ops: [["script", live(`${numHead} ${shortHelp} ${nowBar}`)]] },
];
