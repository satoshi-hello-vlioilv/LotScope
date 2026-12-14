// 採点 2026-12-lotmerge の 3 回目（最後の回）の案の定義（1 回目 2026-12-lotmerge.mjs・2 回目 2026-12-lotmerge-r2.mjs。どれも 80 点に届かなかった）。
// 2 回目の 1 位（H 1 回の作業ごとの棒を 1 段に）の主な減点は、後の作業の下に前の作業がまるごと隠れること（ANF）と、隠れた作業の ×n が見えないこと。
// 3 回目は利用者のお手本（生産ガントチャート: 設備ごとに 1 行・「▸ 名前 ×n」・名前を押して広げる・すべて展開）を軸にする:
//   R … お手本の形: 同時の作業のある設備は 1 本にまとめ（後に始まった作業を上に重ねる）、名前を「▸ 名前 ×n」（n ＝ 広げたときの段の数）。
//       名前を押すと、その設備を広げる・まとめる。下の欄に「すべて展開／すべてまとめる」
//   S … R ＋ まとめた帯の作業ごとの ×n（見えている所の始め）
//   T … S ＋ 隠れた作業の印（後の作業に隠れて 4px も見えない作業の始めに、棒の上の小さな ▾）
//   U … S ＋ 段が 2 つまでの設備は初めから広げる（まとめるのは込んだ設備だけ）
//   V … T ＋ U
// 撮り方: --states は 1・2 回目の 6 つに、設備名を押して広げた所（dash-lotflow-expand）・すべて展開（dash-lotflow-expall）を足した 8 つ（--from dash・TPA_UI_FLOW=1）
const V = (v) => [["script", `window.__lgVariant = ${JSON.stringify({ force: true, foot: false, mode: "exp", ...v })};`]];
const CSS = ".lg-bead.is-sep{stroke:#fff;stroke-width:1.2}";
export const PROPOSALS = [
  { key: "現", name: "現 今の形（同じ時間のロットはレーンの中で段に分ける）", css: "", ops: [] },
  { key: "R", name: "R お手本の形（1 本にまとめる・▸ 名前 ×n・名前で広げる・すべて展開）", css: CSS, ops: V({}) },
  { key: "S", name: "S R ＋ 作業ごとの ×n", css: CSS, ops: V({ nlab: true }) },
  { key: "T", name: "T S ＋ 隠れた作業の印", css: CSS, ops: V({ nlab: true, hid: true }) },
  { key: "U", name: "U S ＋ 段が 2 つまでの設備は初めから広げる", css: CSS, ops: V({ nlab: true, auto: 2 }) },
  { key: "V", name: "V T ＋ U", css: CSS, ops: V({ nlab: true, hid: true, auto: 2 }) },
];
