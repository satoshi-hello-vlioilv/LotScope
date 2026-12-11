// 採点 2026-12-lotflow（版 3.153.0。利用者の要望 2026-12-11: キーの列〈ロット番号・鋳造番号 など〉の組で 1 ロットを見分け、
// 縦は工程・1 つ 1 つのロットを数珠つなぎに描く図。別のチャットからの補足: 縦軸は工程・横軸は作業した時刻・棒は各工程でそのロットを作業した時間帯・
// 押した棒と同じロットの棒が他の工程でも分かる。キーは 1 年で一周するロット番号を確実に 1 ロットに見分けるため）の案の定義。
// 撮る状態は dash-lotflow・dash-lotflow-edit（ui-harness.mjs の LOT_LAYOUT。場面は工程を流れるロットを足した形 TPA_UI_FLOW=1）。
//
//   TPA_UI_FLOW=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-lotflow.mjs --states dash-lotflow,dash-lotflow-edit --from dash
//
// 案は描き方の選び（dashboard-ops.js の lotgantt。window.__lgVariant。案を撮る間だけの口）を替える。
// 1 回目（A〜F。最高 B 53.9）の共通の割れ（目盛りのはみ出し・1280 の下の段の切れ・段を抑えた重なり）は描き方の本体で直した（どの案にも効く）。
// 2 回目（B2・G〜J。最高 H 68.1）の指摘 1〜7（小さな大きさで ×n が消える・1280 で帯と見出しが消える・上の段の空き・HOT の見出しが前の棒に触れる・
// 押したときに ×n が暗い・凡例の糸の色が図と合わない・編集の言葉「玉」）は描き方の本体と編集の言葉で直した（どの案にも効く）。
// 3 回目の向き: 指摘 8（経過時間の段の塊）を減らし方で解く案（L）・押したロットの時間を数で見せる案（M）・糸の色を見せ方で替える案（N）と、その組（O）
const V = (v) => [["script", `window.__lgVariant = ${JSON.stringify(v)};`]];
const K = { color: "group", merge: true, heads: true, string: "faint" };

export const PROPOSALS = [
  { key: "K", name: "K H に 2 回目の指摘 1〜7 の直しを入れた形（鋳造ごとの色・まとめた棒 ×n・鋳造番号の帯・糸は薄い灰）", css: "", ops: V(K) },
  { key: "L", name: "L K＋詰まる段はロットの数を減らして描く（新しい順に入る数だけ。何本を外したかを下に書く）", css: "", ops: V({ ...K, fewer: true }) },
  { key: "M", name: "M K＋押したロットの各工程の時間と待ちを棒と糸の上に数で出す", css: "", ops: V({ ...K, detail: true }) },
  { key: "N", name: "N K の糸を灰でなく鋳造の色の薄い線にする（どの糸がどの鋳造か色で追える）", css: "", ops: V({ ...K, string: "tint" }) },
  { key: "O", name: "O K＋L（詰まる段は数を減らす）＋M（押したロットの時間を数で）", css: "", ops: V({ ...K, fewer: true, detail: true }) },
];
