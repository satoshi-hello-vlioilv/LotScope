// 案の定義（版 3.137.0。利用者の要望 2026-12-03「残りの 3 つの指摘も直して」。前の比較 2026-12-longterm の作った後の指摘 ①③④）。
//   TPA_UI_HISTORY=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-longterm2.mjs --states dash-longterm,dash-longterm-flat
// 場面は TPA_UI_HISTORY=1（作業実績に過去の写しを足す。指摘 ④: 設備の実力の 1〜5 月が空いた）。案が違うのは 2 つ:
//   note … 合計（全体）で見ている間の知らせの置き場（split: 今の形〈高い図は図の左上・低い図は凡例の行の頭〉・legend: どれも凡例の行の頭・
//           above: どれも図の左上・sub: どれも添え書きの行の右・head: どれも見出しの切り替えの左・seg: 知らせを出さず切り替えの札を「合計（一時的）」に）
//   col  … 設備の色（hash: 今の形〈12 色から名前で〉・distinct: 12 色から見分けやすい順に 8 色を選び、名前で・seq: 見分けやすい順の色を名前の順に）
//   gap  … 積み上げの段の間に白い線
const knob = (v) => [["script", `window.__LTV2 = ${JSON.stringify(v)};`]];
export const PROPOSALS = [
  { key: "A", name: "知らせは凡例の行の頭にそろえる・見分けやすい 8 色", ops: knob({ note: "legend", col: "distinct" }) },
  { key: "B", name: "知らせは図の左上にそろえる・見分けやすい 8 色", ops: knob({ note: "above", col: "distinct" }) },
  { key: "C", name: "知らせは添え書きの行の右にそろえる・見分けやすい 8 色", ops: knob({ note: "sub", col: "distinct" }) },
  { key: "D", name: "知らせは見出しの切り替えの左にそろえる・見分けやすい 8 色", ops: knob({ note: "head", col: "distinct" }) },
  { key: "E", name: "切り替えの札を「合計（一時的）」に・名前の順に見分けやすい色・段の間に白い線", ops: knob({ note: "seg", col: "seq", gap: true }) },
  { key: "F", name: "知らせは添え書きの行の右・名前の順に見分けやすい色・段の間に白い線", ops: knob({ note: "sub", col: "seq", gap: true }) },
];
