// 案の定義（版 3.136.0。利用者の要望 2026-12-03「長期推移の積み上げグラフ・設備の実力のグラフ・積み上げを一時的に合計に」）。
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-longterm.mjs --states dash-longterm,dash-longterm-flat --from dash
// 数と計算はどの案も同じ（lotlist-pivot-charts.js の longModel。評価関数 tools/longterm-check.mjs）。案が違うのは見せ方の 3 つ:
//   past     … 過去の年と今年の区切り（fade: 過去は薄い色＋縦の破線・band: 過去の区画を灰の地で塗る・thin: 過去の棒を細く＋薄い色・split: 区画の間を広く空ける）
//   avgLabel … 平均線の札（box: 線の右の端に枠つき・inline: 線の左の上に字だけ・range: 線を区画の中だけに引き、札は右の端）
//   toggle   … 積み上げ ⇄ 合計の切り替えの置き場（seg: 見出しの 2 つの札・legend: 凡例の頭の札・menu: 右クリックのメニューだけ・switch: 見出しのスイッチ・corner: 図の左上の角）
// 右クリックのメニューの「積み上げを一時的に合計にする」は、どの案にもある
// 3 回目の H2 に決めて作った（版 3.136.0）。作った後のコードに knob（window.__LTV）は無いので、この定義は採点の記録として残す（いま撮ると全案が H2 の形になる）
const knob = (v) => [["script", `window.__LTV = ${JSON.stringify(v)};`]];
// 3 回目（採点 2 回目も合格なし。1 位 H 79.8 点）: H を土台に、区画に入らない札は短い名・2 段にする・下の知らせを凡例の行に入れて図を高く。
//   新しい knob: curAt（今年の札を区画の左の端に）・labelBox（false で枠なしの字）・flatNote（"above": 図の左上・"head": 見出しの切り替えの左）
export const PROPOSALS = [
  { key: "H2", name: "H を直した形（札は区画に収める・合計の言葉は図の左上）", ops: knob({ past: "fade", avgLabel: "range", toggle: "seg", legendPos: "bottom", flatNote: "above" }) },
  { key: "J", name: "H2＋合計の言葉は見出しの切り替えの左", ops: knob({ past: "fade", avgLabel: "range", toggle: "seg", legendPos: "bottom", flatNote: "head" }) },
  { key: "K", name: "H2＋今年の札は区画の左の端（線の始まり）", ops: knob({ past: "fade", avgLabel: "range", toggle: "seg", legendPos: "bottom", flatNote: "above", curAt: "start" }) },
  { key: "L", name: "H2＋札は枠なしの字（白い縁取り）", ops: knob({ past: "fade", avgLabel: "range", toggle: "seg", legendPos: "bottom", flatNote: "above", labelBox: false }) },
  { key: "M", name: "H2＋過去の区画を地の帯で囲む", ops: knob({ past: "band", avgLabel: "range", toggle: "seg", legendPos: "bottom", flatNote: "above" }) },
];
