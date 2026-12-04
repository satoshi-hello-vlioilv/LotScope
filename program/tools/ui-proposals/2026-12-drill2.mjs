// 採点「明細の分析（画面いっぱいの窓で繰り返し分析）」の案（版 3.141.0。利用者の改良依頼 2026-12-04）。
// 部品は dashboard-drill.js（画面いっぱいの窓・左の列を引いて階層に分ける・節で「この中で分析」・パンくず）。案は置き方だけを替える（window.__DDV.lay）。
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-drill2.mjs --states drill,drill-tree,drill-more --from drill-entry
const lay = (k) => [["script", `window.__DDV = { lay: "${k}" }; window.DashDrill?._paint?.();`]];
export const PROPOSALS = [
  { key: "A", name: "上下（上に階層・下に明細の行）", ops: lay("split") },
  { key: "B", name: "左右（階層の右に明細の行）", ops: lay("master") },
  { key: "C", name: "札で替える（分析と明細の行）", ops: lay("tabs") },
  { key: "D", name: "段ごとの列（列ブラウザ）", ops: lay("miller") },
  { key: "E", name: "左に置き場を縦に（項目と組みを左に）", ops: lay("rail") },
];
