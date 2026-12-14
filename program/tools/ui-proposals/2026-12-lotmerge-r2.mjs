// 採点 2026-12-lotmerge の 2 回目の案の定義（1 回目は 2026-12-lotmerge.mjs。どれも 80 点に届かなかった）。1 回目の採点の指摘:
//   ① 時間の重なりを鎖のようにつなぐと、重なりが続く焼鈍炉（ANF）が 1 本 ×39 になり、炉の作業ごとの区切りとロットの数が消える
//   ② まとめた棒には必ず ×n を出す ③ 押したときは、その棒に入っていたロットだけを選ぶ ④ 薄めた棒を使わない ⑤ 下の段の札は持ち越す
// 2 回目は、どれもどの帯も 1 段（1 設備 1 本）で、鎖のつなぎをやめた形（J の外枠だけは重なりの組を枠で示し、中は作業ごとの筋で残す）:
//   mode seg     … 時間帯で区切った 1 本（工程の始め・終わりで区切り、掛かっていたロットが同じ所をつなぐ。×n ＝ その時間帯のロットの数。押すとその時間帯の全部に掛かっていたロット）
//   mode segh    … seg の棒の高さ ＝ 同時のロットの数（帯の中で、その設備のいちばん込んだ時を満ちた高さに）
//   mode charge  … 1 回の作業（同じ作業開始と作業終了）ごとの棒を 1 段に並べ、後の作業を上に・白い縁で区切る（×n ＝ その作業のロット）
//   mode cascade … charge の重なる作業を少し下へずらして重ねる（カードの束。どの作業の始め・終わりも縁が見える）
//   mode stripe  … 時間の重なる組を 1 本の枠（×n ＝ 組のロット）にし、中に作業ごとの細い筋（4 段まで）
// 撮り方は 1 回目と同じ（--states は 6 つ・--from dash・TPA_UI_FLOW=1）
const V = (v) => [["script", `window.__lgVariant = ${JSON.stringify({ force: true, foot: true, ...v })};`]];
const CSS = ".lg-seg{stroke:#fff;stroke-width:.8}.lg-bead.is-sep{stroke:#fff;stroke-width:1.4}"
  + ".lg-frame{fill:#eef1f4;stroke:#5b6670;stroke-width:1.2}";
export const PROPOSALS = [
  { key: "現", name: "現 今の形（同じ時間のロットはレーンの中で段に分ける）", css: "", ops: [] },
  { key: "G", name: "G 時間帯で区切った 1 本（×n ＝ その時間帯のロット）＋ 下の段の札", css: CSS, ops: V({ mode: "seg" }) },
  { key: "H", name: "H 1 回の作業ごとの棒を 1 段に並べる（白い縁で区切る）＋ 下の段の札", css: CSS, ops: V({ mode: "charge" }) },
  { key: "I", name: "I G の棒の高さ ＝ 同時のロットの数 ＋ 下の段の札", css: CSS, ops: V({ mode: "segh" }) },
  { key: "J", name: "J 時間の重なる組の枠 ＋ 中に作業ごとの細い筋 ＋ 下の段の札", css: CSS, ops: V({ mode: "stripe" }) },
  { key: "K", name: "K 1 回の作業ごとの棒を 1 段に、重なる作業は少し下へずらして重ねる ＋ 下の段の札", css: CSS, ops: V({ mode: "cascade" }) },
];
