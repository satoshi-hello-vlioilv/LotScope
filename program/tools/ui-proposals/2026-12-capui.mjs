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
const knob = (v) => [["script", `window.__LTV3 = ${JSON.stringify(v)}; DashEditor._repaint && DashEditor._repaint(); const e = document.querySelector("#dbEditor .lt-block, #dbEditor .lt-purpose, #dbEditor .lt-ctl, #dbEditor .lt-sentsel, #dbEditor [data-de-ltkind]"); if (e) e.scrollIntoView({ block: "center" });`]];
// 1 回目（A〜E。合格なし。1 位 C 74.3 点）の定義:
//   A {place: "form", optsInCtl: true}（seg）・B {place: "sent", optsInCtl: false}・C {place: "purpose", optsInCtl: true}（cards）・
//   D {place: "block", optsInCtl: true, nums: true}（rows）・E {place: "split", optsInCtl: true}
// 2 回目: 全案共通で 1 回目の指摘を直した（実力の棒の上の数・平均線の札を値の書式に〈前は 1.1万 と 9,592.4 が混ざった〉・札と行の説明を短く
//   〈1 字だけ次の段に落ちない。全文は title〉・「量（月平均）」を普通の字に・行の数は今年の平均〈グラフの今年の平均線と同じ数・値の書式〉）。
//   C・D を直して持ち越し、新しい 4 案（F・G・H・I。どれも ② 数え方の頭に置き、区切り・平均線をすぐ下に）
// 2 回目の I（80.9 点）に決めて作った（版 3.139.0）。作った後のコードに knob（window.__LTV3）は無いので、この定義は採点の記録として残す（いま撮ると全案が I の形になる）
export const PROPOSALS = [
  { key: "C2", name: "C を直した形（② の頭にカード 5 枚・短い説明）", ops: knob({ place: "top", style: "cards", optsInCtl: true }) },
  { key: "D2", name: "D を直した形（③ 形の下に縦の行・今年の数）", ops: knob({ place: "form", style: "rows", optsInCtl: true, nums: true }) },
  { key: "F", name: "② の頭に背の低い 5 行（名前・式・説明・今年の数）＋区切りと平均線", ops: knob({ place: "top", style: "rows", optsInCtl: true, nums: true }) },
  { key: "G", name: "② の頭に横並びの札 5 つ＋式の一言＋区切りと平均線", ops: knob({ place: "top", style: "seg", optsInCtl: true }) },
  { key: "H", name: "② の頭に 2 段（量か実力か → 実力ならあたり 4 つ）＋区切りと平均線", ops: knob({ place: "top", style: "two", optsInCtl: true }) },
  { key: "I", name: "② の頭に小さなカード 5 枚（名前と式）＋式の一言＋区切りと平均線", ops: knob({ place: "top", style: "mini", optsInCtl: true }) },
];
