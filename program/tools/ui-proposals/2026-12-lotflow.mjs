// 採点 2026-12-lotflow（版 3.153.0。利用者の要望 2026-12-11: キーの列〈ロット番号・鋳造番号 など〉の組で 1 ロットを見分け、
// 縦は工程・1 つ 1 つのロットを数珠つなぎに描く図。別のチャットからの補足: 縦軸は工程・横軸は作業した時刻・棒は各工程でそのロットを作業した時間帯・
// 押した棒と同じロットの棒が他の工程でも分かる。キーは 1 年で一周するロット番号を確実に 1 ロットに見分けるため）の案の定義。
// 撮る状態は dash-lotflow・dash-lotflow-edit（ui-harness.mjs の LOT_LAYOUT。場面は工程を流れるロットを足した形 TPA_UI_FLOW=1）。
//
//   TPA_UI_FLOW=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-lotflow.mjs --states dash-lotflow,dash-lotflow-edit --from dash
//
// 案は描き方の選び（dashboard-ops.js の lotgantt。window.__lgVariant。案を撮る間だけの口）を替える。
// 1 回目（A〜F。最高 B 53.9）の共通の割れ（目盛りのはみ出し・1280 の下の段の切れ・段を抑えた重なり）は描き方の本体で直した（どの案にも効く）。
// 2 回目の向き: 減らし方（1 回の作業に入ったロットを 1 本の棒にまとめる＝炉のレーンを低く）・見せ方（鋳造番号の帯）・
// 糸の見せ方（いつも／薄く／押したロットだけ）・色（鋳造／工程）
const V = (v) => [["script", `window.__lgVariant = ${JSON.stringify(v)};`]];

export const PROPOSALS = [
  { key: "B2", name: "B2 鋳造ごとの色・斜めの糸・段に分ける（1 回目の B に共通の直しだけ）", css: "", ops: V({ color: "group" }) },
  { key: "G", name: "G B2＋1 回の作業に入ったロットを 1 本の棒にまとめる（×n）＋鋳造番号の帯", css: "", ops: V({ color: "group", merge: true, heads: true }) },
  { key: "H", name: "H G＋糸はふだん薄い灰（触れる・押したロットだけ色）", css: "", ops: V({ color: "group", merge: true, heads: true, string: "faint" }) },
  { key: "I", name: "I G＋糸はふだん出さない（棒だけ。触れる・押したロットだけ糸でつなぐ）", css: "", ops: V({ color: "group", merge: true, heads: true, string: "none" }) },
  { key: "J", name: "J 棒は工程の色・糸は出さない（押したロットだけ糸）・まとめる・鋳造番号の帯", css: "", ops: V({ color: "step", merge: true, heads: true, string: "none" }) },
];
