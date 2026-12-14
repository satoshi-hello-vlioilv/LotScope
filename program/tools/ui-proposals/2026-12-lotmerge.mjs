// 採点 2026-12-lotmerge（版 3.159.0。利用者の要望 2026-12-14「設備内の同時刻のロットをまとめて 1 設備 1 本にまとめて表示が出来るように」）の案の定義:
// ロットの流れ（lotgantt）で、同じ設備で時間の重なるロットを 1 本にまとめる形。案は描き方の選び（dashboard-ops.js の window.__lgVariant。案を撮る間だけの口）を替える:
//   force … 撮る間、組みの既定（ops.merge）を「設備ごとに 1 本」にする
//   mode  … union（時間の重なる工程を 1 本の棒に。組の始め〜終わり）・near（作業開始と作業終了がどちらも 30 分以内の工程だけを 1 本に。ほかは同じ段に重ねる）・
//            lay（まとめず、どの帯も 1 段にしてロットの棒を薄く重ねる。重なった所が濃くなる）
//   draw  … solid（組の色 1 色）・shade（同時に入っていたロットの数の濃淡）・ticks（ロットごとの作業開始に白い刻み）
//   foot  … 下の段の左に「設備ごとに 1 本」の札（押して、この画面のあいだだけ替える）。無ければ組む所の「同じ時刻」だけ
// 撮る状態は dash-lotflow（全体）・dash-lotflow-pick（1 本を選ぶ）・dash-lotflow-batch（まとめた棒を押す）・dash-lotflow-zoom（拡大）・
// dash-lotflow-proc（工程の軸）・dash-lotflow-edit（組む所）。場面は TPA_UI_FLOW=1。
//
//   TPA_UI_FLOW=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-lotmerge.mjs \
//     --states dash-lotflow,dash-lotflow-pick,dash-lotflow-batch,dash-lotflow-zoom,dash-lotflow-proc,dash-lotflow-edit --from dash [--view 1536x864]
const V = (v) => [["script", `window.__lgVariant = ${JSON.stringify(v)};`]];
export const PROPOSALS = [
  { key: "現", name: "現 今の形（同じ時間のロットはレーンの中で段に分ける）", css: "", ops: [] },
  { key: "A", name: "A 時間の重なるロットを 1 本の棒（1 色）＋組む所の「同じ時刻」だけ", css: "", ops: V({ force: true, mode: "union", draw: "solid" }) },
  { key: "B", name: "B A ＋ 下の段の左に「設備ごとに 1 本」の札", css: "", ops: V({ force: true, mode: "union", draw: "solid", foot: true }) },
  { key: "C", name: "C 1 本の棒の濃さ ＝ 同時に入っていたロットの数 ＋ 下の段の札", css: "", ops: V({ force: true, mode: "union", draw: "shade", foot: true }) },
  { key: "D", name: "D 1 本の棒にロットごとの作業開始の白い刻み ＋ 下の段の札", css: "", ops: V({ force: true, mode: "union", draw: "ticks", foot: true }) },
  { key: "E", name: "E ほぼ同じ時刻（30 分以内）だけ 1 本に、ほかは 1 段に重ねる ＋ 下の段の札", css: ".lg-bead:not([data-lg-at]){fill-opacity:.7}", ops: V({ force: true, mode: "near", draw: "solid", foot: true }) },
  { key: "F", name: "F まとめず 1 段に薄く重ねる（重なりが濃い）＋ 下の段の札", css: ".lg-bead:not([data-lg-at]){fill-opacity:.45}", ops: V({ force: true, mode: "lay", draw: "solid", foot: true }) },
];
