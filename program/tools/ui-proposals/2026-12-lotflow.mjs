// 採点 2026-12-lotflow（版 3.153.0。利用者の要望 2026-12-11: キーの列〈ロット番号・鋳造番号 など〉の組で 1 ロットを見分け、
// 縦は工程・1 つ 1 つのロットを数珠つなぎに描く図）の案の定義。
// 撮る状態は dash-lotflow・dash-lotflow-edit（ui-harness.mjs の LOT_LAYOUT。場面は工程を流れるロットを足した形 TPA_UI_FLOW=1）。
//
//   TPA_UI_FLOW=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-lotflow.mjs --states dash-lotflow,dash-lotflow-edit --from dash
//
// 案は数珠の描き方（dashboard-ops.js の lotgantt）の選び（window.__lgVariant。案を撮る間だけの口）を替える。
// 向き: 見せ方（玉の色をロット／鋳造／工程で分ける）・つなぎ方（糸を斜めの線／階段）・置き場（同じ時の玉を段に分ける／重ねる）・
// 流れの変え方（経過時間の軸でロットをそろえる）
const V = (v) => [["script", `window.__lgVariant = ${JSON.stringify(v)};`]];

export const PROPOSALS = [
  { key: "A", name: "A ロットごとの色・斜めの糸・段に分ける（基本）", css: "", ops: V({ color: "lot", string: "line", pack: true }) },
  { key: "B", name: "B 鋳造（最初のキー）ごとの色・斜めの糸・段に分ける", css: "", ops: V({ color: "group", string: "line", pack: true }) },
  { key: "C", name: "C 玉は工程の色・糸は墨・段に分ける（工程を色で読む）", css: "", ops: V({ color: "step", string: "line", pack: true }) },
  { key: "D", name: "D ロットごとの色・階段の糸（待ちを横線で見せる）・段に分ける", css: "", ops: V({ color: "lot", string: "step", pack: true }) },
  { key: "E", name: "E ロットごとの色・斜めの糸・段に分けず 1 本に重ねる（レーンを細く）", css: "", ops: V({ color: "lot", string: "line", pack: false }) },
  { key: "F", name: "F 鋳造ごとの色・どちらのパネルも経過時間の軸（最初の作業開始を 0 にそろえる）", css: "", ops: V({ color: "group", string: "line", pack: true, axis: "elapsed" }) },
];
