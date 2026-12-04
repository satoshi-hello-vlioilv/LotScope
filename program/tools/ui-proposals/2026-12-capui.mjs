// 案の定義（版 3.139.0。利用者の要望 2026-12-04「ダッシュボードで組むときの設備の実力関係はごちゃごちゃしていて、どれを選ぶべきか分かりにくい。
//   精査して統合し、迷わない形に UI/UX を作り直して」）。
//   TPA_UI_HISTORY=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-capui.mjs --states dash-capkind,dash-capkind-wday --from dash
// 前の形（版 3.138.0）: 設備の実力にたどり着く道が 5 つに分かれていた（形の「設備の実力」・値の札の「÷ 基準」・「＋ 基準の数を値に」・見本から組む・
//   デザインのタブの「実力」の行）。どれでも組めるが、組み合わせ次第で同じ見た目の違う数（割る数を変えても描き直らない不具合もここから）。
// 全案で共通: 形は「長期推移」1 つにまとめ、「見るもの」1 つ（量〈月平均〉・日量 ÷ 換算稼働日・直あたり ÷ 稼働直・稼働日あたり ÷ 稼働日・
//   暦日あたり ÷ 期間の日数）を選ぶと、値・割る数・形・期間がそろう。長期推移の間は「÷ 基準」「＋ 基準の数を値に」と基準の値の札を出さない。
// 案が違うのは「見るもの」の置き場と見せ方（window.__LTV3）:
//   place … form: 形の「長期推移」の下に横並びの札＋式の一言／sent: 文の「を出す」を「を [見るもの] で出す」の選ぶ欄に／
//           purpose: 数え方の頭（見本から組むの所）に目的のカード 5 枚／block: 形の下に縦のラジオの行（式・一言・いまの数）／
//           split: 形の札を「量の長期推移」「実力の長期推移」の 2 つに分け、実力の下に札
//   optsInCtl … 区切り・平均線を「見るもの」の下に置く（false ならデザインのタブ）
//   nums … 縦の行に、いまの期間の全体の数を出す
const knob = (v) => [["script", `window.__LTV3 = ${JSON.stringify(v)}; DashEditor._repaint(); const e = document.querySelector("#dbEditor .lt-block, #dbEditor .lt-purpose, #dbEditor .lt-ctl, #dbEditor .lt-sentsel, #dbEditor [data-de-ltkind]"); if (e) e.scrollIntoView({ block: "center" });`]];
export const PROPOSALS = [
  { key: "A", name: "形の下に横並びの札（見るもの）＋式の一言・区切りと平均線も同じ所", ops: knob({ place: "form", optsInCtl: true }) },
  { key: "B", name: "文の「を出す」を「を［見るもの］で出す」の選ぶ欄に・区切りと平均線はデザイン", ops: knob({ place: "sent", optsInCtl: false }) },
  { key: "C", name: "数え方の頭に目的のカード 5 枚（見本から組むの所）", ops: knob({ place: "purpose", optsInCtl: true }) },
  { key: "D", name: "形の下に縦のラジオの行（式・一言・いまの数）", ops: knob({ place: "block", optsInCtl: true, nums: true }) },
  { key: "E", name: "形の札を「量の長期推移」「実力の長期推移」に分け、実力の下に札", ops: knob({ place: "split", optsInCtl: true }) },
];
