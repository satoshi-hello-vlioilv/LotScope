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
//   pal  … 鋳造の色: cats（今の 8 色の繰り返し）・two（青と茶の 2 色の互い違い）・three（青・茶・墨の 3 色。1 つ離れの鋳造も P 型・D 型で分かれる）・
//          four（P 型・D 型で隣が分かれる 4 色）・tone（1 つの色相の濃淡 2 段）
//   band … 鋳造の帯: label（今の字だけ）・span（鋳造のロットが流れに入った間〈最初〜最後のロットの作業開始〉の細い帯を、字の下に敷く）
//   zoom … 拡大中の見せ方: chip（図の左上に「拡大中 範囲 ⟲ 元の範囲」）・overview（拡大中だけ、図の上の端に元の範囲の帯と見ている窓。chip と組める）・
//          foot（下の段に「拡大中 範囲 ⟲ 元の範囲」）
//   proc … 工程のレーン: inner（棒の中に設備名）・label2（レーンの名前の下に設備名を小さく）・outer（中に入らない棒は右の外に設備名）
const V = (v) => [["script", `window.__lgVariant = ${JSON.stringify(v)};`]];

// 1 回目（全案 80 点に届かず。1 位 A 57.1）の後に全案の土台で直した所: 拡大の右の端の鋳造の字を右へそろえて全部の字に（「-120」）・半分の幅の見出しは
// 注意の小札を「⚠ 1」に畳み、知らせだけの小札を隠す（題「直…」・注意の札の潰れ）・押した後は指が動くまで説明の札を出さない（「元の範囲」を押した後の
// 目盛りの説明）・上の端の窓は拡大中だけ・右の端で切った棒の ×n は段が詰まれば出さない・下の段の札にも「元の範囲」の字・鋳造の字に触れると
// その鋳造のロットを全部浮かせる・一覧の状態はどの大きさでも一覧が出る幅に。2 回目は A を持ち越し、新しい 4 案（G・H・I・J）
export const PROPOSALS = [
  { key: "現", name: "現 今の形（8 色の繰り返し・字だけの帯・左上の札・棒の中に設備名）", css: "", ops: V({ pal: "cats", band: "label", zoom: "chip", proc: "inner" }) },
  { key: "A", name: "A 2 色の互い違い＋字の帯＋左上の札＋レーンの下に設備名", css: "", ops: V({ pal: "two", band: "label", zoom: "chip", proc: "label2" }) },
  { key: "G", name: "G 2 色の互い違い＋左上の札と上の端の窓＋レーンの下と棒の中・外に設備名", css: "", ops: V({ pal: "two", band: "label", zoom: "chip overview", proc: "label2 outer" }) },
  { key: "H", name: "H 3 色（青・茶・墨）＋左上の札＋レーンの下と棒の中・外に設備名", css: "", ops: V({ pal: "three", band: "label", zoom: "chip", proc: "label2 outer" }) },
  { key: "I", name: "I 2 色の互い違い＋下の段の札（元の範囲の字）＋レーンの下と棒の中・外に設備名", css: "", ops: V({ pal: "two", band: "label", zoom: "foot", proc: "label2 outer" }) },
  { key: "J", name: "J 3 色（青・茶・墨）＋左上の札と上の端の窓＋レーンの下と棒の中・外に設備名", css: "", ops: V({ pal: "three", band: "label", zoom: "chip overview", proc: "label2 outer" }) },
];
