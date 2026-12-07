// ui-variants.mjs の案の定義の見本（版 3.147.0。採点「リファクタリング計画の見直し」（program/docs/SCORING_RECORDS.md の行）の段 3・D5）。
// 前は判定の済んだ比較の案の定義（版 3.111.0 の 458 行）を ui-all の通しの入力に借りていたが、その案は app.js を包む前の名を使い、
// 今の画面では一部が動かなかった。ここは今の画面の部品だけを使い、ops の種類（insert・attr・clone・class・move・script）を 1 つずつ通す。
// 新しい比較の案の定義はこれを写して program/tools/ui-proposals/ に置く（CLAUDE.md「改良するときは …」）。
//
//   node program/tools/ui-variants.mjs 出力フォルダ program/tools/ui-variants-sample.mjs --states list
//
// 見本なので見た目の良し悪しは問わない。案 A は見出しに札を 1 つ足し、案 B はその札を別の置き場へ移して形を替える。

const NOTE = '<span class="pill v-sample">見本の札</span>';

export const PROPOSALS = [
  { key: "now", name: "今", css: "", ops: [] },
  {
    key: "A",
    name: "A 足す（見出しの名乗りの札の後ろに札を 1 つ）",
    css: ".v-sample{margin-left:6px;background:var(--ll-pale)}",
    ops: [
      ["insert", NOTE, "afterend", "#meChip"],
      ["attr", ".v-sample", "title", "ui-variants の見本"],
      ["clone", "#meChip", "after", ".v-sample"],
    ],
  },
  {
    key: "B",
    name: "B 置き場を替える（札を名乗りの札の前へ・形を替える）",
    css: ".v-sample-b{margin-right:6px;border:1px solid currentColor;background:transparent}",
    ops: [
      ["insert", NOTE, "afterend", "#meChip"],
      ["move", ".v-sample", "before", "#meChip"],
      ["class", ".v-sample", "pill v-sample v-sample-b"],
      ["script", "document.querySelector('.v-sample').textContent = '見本の札（B）';"],
    ],
  },
];
