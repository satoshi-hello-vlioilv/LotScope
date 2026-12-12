// 採点 2026-12-lotux（版 3.154.0。ロットの流れのレビューの残り 7 件のうち見た目の 3 件 2026-12-12）の案の定義:
//   9. 色: 8 色の繰り返しで遠い鋳造が同じ色になる → 色は隣の鋳造の区別だけにし、見分けは鋳造の帯と選んだときの字で
//   7. 拡大: 時刻の軸をなぞって範囲を拡大・ホイール・ダブルクリックで戻す。「ほか n ロット」を押すと描いていないロットの一覧
//  11. 工程の軸: 縦の軸を設備グループの組（工程別）にできる。工程にまとめたレーンは棒の中に設備名を小さく
// 撮る状態は dash-lotflow（色・帯）・dash-lotflow-zoom（拡大）・dash-lotflow-rest（一覧）・dash-lotflow-proc（工程の軸）。場面は TPA_UI_FLOW=1。
//
//   TPA_UI_FLOW=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-lotux.mjs \
//     --states dash-lotflow,dash-lotflow-zoom,dash-lotflow-rest,dash-lotflow-proc --from dash [--view 1536x864]
//
// 案は描き方の選び（dashboard-ops.js の lotgantt。window.__lgVariant。案を撮る間だけの口）を替える:
//   pal  … 鋳造の色: cats（今の 8 色の繰り返し）・two（青と茶の 2 色の互い違い）・four（P 型・D 型で隣が分かれる 4 色）・tone（1 つの色相の濃淡 2 段）
//   band … 鋳造の帯: label（今の字だけ）・span（鋳造のロットが流れに入った間〈最初〜最後のロットの作業開始〉の細い帯を、字の下に敷く）
//   zoom … 拡大中の見せ方: chip（図の左上に「拡大中 範囲 ⟲ 元の範囲」）・overview（図の上の端に元の範囲の帯と見ている窓）・foot（下の段に札）
//   proc … 工程のレーン: inner（棒の中に設備名）・label2（レーンの名前の下に設備名を小さく）・outer（中に入らない棒は右の外に設備名）
const V = (v) => [["script", `window.__lgVariant = ${JSON.stringify(v)};`]];

export const PROPOSALS = [
  { key: "現", name: "現 今の形（8 色の繰り返し・字だけの帯・左上の札・棒の中に設備名）", css: "", ops: V({ pal: "cats", band: "label", zoom: "chip", proc: "inner" }) },
  { key: "A", name: "A 2 色の互い違い＋字の帯＋左上の札＋レーンの下に設備名", css: "", ops: V({ pal: "two", band: "label", zoom: "chip", proc: "label2" }) },
  { key: "B", name: "B 4 色（色覚で隣が分かれる）＋字の帯＋上の端の窓＋棒の中に設備名", css: "", ops: V({ pal: "four", band: "label", zoom: "overview", proc: "inner" }) },
  { key: "C", name: "C 1 色相の濃淡 2 段＋帯を敷く＋左上の札＋入らない棒は外に設備名", css: "", ops: V({ pal: "tone", band: "span", zoom: "chip", proc: "outer" }) },
  { key: "D", name: "D 2 色の互い違い＋帯を敷く＋左上の札＋レーンの下と外に設備名", css: "", ops: V({ pal: "two", band: "span", zoom: "chip", proc: "label2 outer" }) },
  { key: "E", name: "E 4 色＋帯を敷く＋下の段の札＋入らない棒は外に設備名", css: "", ops: V({ pal: "four", band: "span", zoom: "foot", proc: "outer" }) },
  { key: "F", name: "F 2 色の互い違い＋字の帯＋下の段の札＋棒の中に設備名（最小の変え方）", css: "", ops: V({ pal: "two", band: "label", zoom: "foot", proc: "inner" }) },
];
