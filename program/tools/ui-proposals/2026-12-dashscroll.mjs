// 案の定義（版 3.140.0。利用者の要望 2026-12-04「ダッシュボードは画面 1 枚が基本。同じ型のダッシュボードを初心者向けに軒並み貼っておく形も
//   機能として用意したい。その形は縦スクロールだけ許し、パネルをいくつでも足せるように」）。
//   TPA_UI_HISTORY=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-dashscroll.mjs --states dash-scroll,dash-scroll-edit --from dash
// 全案で共通（作りの芯）: layout.flow = "scroll"。段の高さは窓の高さ ÷ 8 で固定（画面 1 枚の既定 8 段と同じ大きさのパネル）・段は中身に合わせて
//   下へ伸びる・グリッドだけが縦に送れる（横は送らない。道具の行は動かない）・見えていないパネルの数は見える近くに来てから引く・
//   パネルの上限は 300 枚（画面 1 枚の型は 24 枚のまま）・写し（複製）は元の右 → 下に並ぶ。
// 案が違うのは（window.__DSV）:
//   sw … 並べ方の切り替えの置き場と形: seg（編集の道具の行に札 2 つ「1 画面に収める｜縦に並べる」）／select（段の選ぶ欄の最後に「縦に並べる」）／
//        icon（絵だけの札 2 つ）
//   add … 下へ足す所: band（最後のパネルの下に 1 段の帯「＋ パネル」）／cells（下に 3 段の空きマス）
//   sizes … 帯に大きさの札 3 つ（1/3・半分・全部の幅）
//   more … 見ているとき、下にまだあることを（2 回目。どれも中身に被せない）: strip（グリッドの下の細い帯に「↓ 下にあと n 枚」）／
//          tool（道具の行の右に「↓ 下にあと n 枚」）／fade（下の端を薄くし、帯に「12 / 24 枚を表示」と ↓）／pages（帯に「画面 1 / 2」と ▲ ▼）
// 1 回目（A〜F。合格なし。1 位 A 76.0 点）の定義:
//   A {sw: seg, add: band, more: pill（下の真ん中に浮かぶ札）}・B {select, cells, none}・C {icon, band, pill, sizes}・D {seg, band, none, rail（右の地図）}・
//   E {seg, band, pill, rail, sizes}・F {seg, cells, pill}
// 2 回目: 全案共通で 1 回目の指摘を直した（下にまだあることの知らせを中身に被せない・編集の知らせの言葉を型に合わせる〈下の「＋ パネル」で足す〉・
//   道具の行の「＋ パネル」と下の帯の「＋ パネル」は同じ言葉・同じ動き〈最後のパネルの右か下〉・日付の並びの棒は幅に入らないとき新しい方を残す）。
//   地図（rail）は 2 案とも幅を削って棒が切れたので外した。A を直した A2 と、新しい 4 案（G・H・I・J）
const knob = (v) => [["script", `window.__DSV = ${JSON.stringify(v)}; Dashboard._paint();`]];
export const PROPOSALS = [
  { key: "A2", name: "札 2 つ＋下の帯「＋ パネル」＋グリッドの下の帯に「↓ 下にあと n 枚」", ops: knob({ sw: "seg", add: "band", more: "strip", sizes: false }) },
  { key: "G", name: "札 2 つ＋下の帯「＋ パネル」＋道具の行の右に「↓ 下にあと n 枚」", ops: knob({ sw: "seg", add: "band", more: "tool", sizes: false }) },
  { key: "H", name: "札 2 つ＋下の帯に大きさ 3 つ＋グリッドの下の帯に「↓ 下にあと n 枚」", ops: knob({ sw: "seg", add: "band", more: "strip", sizes: true }) },
  { key: "I", name: "札 2 つ＋下の帯に大きさ 3 つ＋下の端を薄く・「12 / 24 枚を表示」と ↓", ops: knob({ sw: "seg", add: "band", more: "fade", sizes: true }) },
  { key: "J", name: "札 2 つ＋下の帯に大きさ 3 つ＋「画面 1 / 2」と ▲ ▼", ops: knob({ sw: "seg", add: "band", more: "pages", sizes: true }) },
];
