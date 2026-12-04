// 案の定義（版 3.137.0。利用者の要望 2026-12-03「残りの 3 つの指摘も直して」。前の比較 2026-12-longterm の作った後の指摘 ①③④）。
//   TPA_UI_HISTORY=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-longterm2.mjs --states dash-longterm,dash-longterm-flat --from dash
// 場面は TPA_UI_HISTORY=1（作業実績に過去の写しを足す。指摘 ④: 設備の実力の 1〜5 月が空いた）。案が違うのは:
//   note … 合計（全体）で見ている間の知らせの置き場（split: 前の形〈高い図は図の左上・低い図は凡例の行の頭〉・legend: どれも凡例の行の頭・
//           above: どれも図の左上・sub: どれも添え書きの行の右・head: どれも見出しの切り替えの左・seg: 知らせを出さず切り替えの札を「合計（一時的）」に・
//           lead: どれも添え書きの行の頭・segframe: 切り替えの札を「合計（一時的）」に＋パネルの縁を青く）
//   col  … 設備の色（hash: 前の形〈12 色から名前で〉・distinct: 12 色から見分けやすい順に 8 色を選び、名前で・seq: 見分けやすい順の色を名前の順に）
//   gap  … 積み上げの段の間に白い線
// 2 回目の J（82.4 点）に決めて作った（版 3.137.0）。作った後のコードに knob（window.__LTV2）は無いので、この定義は採点の記録として残す（いま撮ると全案が J の形になる）
const knob = (v) => [["script", `window.__LTV2 = ${JSON.stringify(v)};`]];
// 1 回目（A〜F。合格なし。1 位 C 79.5 点）の定義:
//   A legend+distinct・B above+distinct・C sub+distinct・D head+distinct・E seg+seq+gap・F sub+seq+gap
// 2 回目: 全案共通で 1 回目の減点を直した（低い図の注記は入らなければ下の行へ・平均線の札は 1 段で入らなければ数を凡例へ・過去の薄さ 0.5 → 0.6）。
//   C を持ち越し、新しい 4 案（G・H・I・J）
export const PROPOSALS = [
  { key: "C2", name: "C を直した形（知らせは添え書きの行の右・見分けやすい 8 色）", ops: knob({ note: "sub", col: "distinct" }) },
  { key: "G", name: "切り替えの札を「合計（一時的）」に・見分けやすい 8 色", ops: knob({ note: "seg", col: "distinct" }) },
  { key: "H", name: "知らせは添え書きの行の頭・見分けやすい 8 色", ops: knob({ note: "lead", col: "distinct" }) },
  { key: "I", name: "切り替えの札を「合計（一時的）」に＋パネルの縁を青く・見分けやすい 8 色", ops: knob({ note: "segframe", col: "distinct" }) },
  { key: "J", name: "知らせは添え書きの行の右・見分けやすい 8 色・段の間に白い線", ops: knob({ note: "sub", col: "distinct", gap: true }) },
];
