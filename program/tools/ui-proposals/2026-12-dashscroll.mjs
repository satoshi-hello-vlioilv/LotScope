// 案の定義（版 3.140.0。利用者の要望 2026-12-04「ダッシュボードは画面 1 枚が基本。同じ型のダッシュボードを初心者向けに軒並み貼っておく形も
//   機能として用意したい。その形は縦スクロールだけ許し、パネルをいくつでも足せるように」）。
//   TPA_UI_HISTORY=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-dashscroll.mjs --states dash-scroll,dash-scroll-edit --from dash
// 全案で共通（作りの芯）: layout.flow = "scroll"。段の高さは窓の高さ ÷ 8 で固定（画面 1 枚の既定 8 段と同じ大きさのパネル）・段は中身に合わせて
//   下へ伸びる・グリッドだけが縦に送れる（横は送らない。道具の行は動かない）・見えていないパネルの数は見える近くに来てから引く・
//   パネルの上限は 300 枚（画面 1 枚の型は 24 枚のまま）・写し（複製）は元の右 → 下に並ぶ。
// 案が違うのは（window.__DSV）:
//   sw … 並べ方の切り替えの置き場と形: seg（編集の道具の行に札 2 つ「1 画面に収める｜縦に並べる」）／select（段の選ぶ欄の最後に「縦に並べる」）／
//        icon（絵だけの札 2 つ）
//   add … 下へ足す所: band（最後のパネルの下に 1 段の帯「＋ パネルを下に足す」）／cells（下に 3 段の空きマス）
//   sizes … 帯に大きさの札 3 つ（1/3・半分・全部の幅）
//   more … 見ているとき、下にまだあることを: pill（下の真ん中に「↓ 下にあと n 枚」）／none（送りの棒だけ）
//   rail … 右に小さな地図（パネルの置き場と見えている枠。押すとそこへ）
const knob = (v) => [["script", `window.__DSV = ${JSON.stringify(v)}; Dashboard._paint();`]];
export const PROPOSALS = [
  { key: "A", name: "札 2 つ（1 画面｜縦に並べる）＋下の帯＋「下にあと n 枚」", ops: knob({ sw: "seg", add: "band", more: "pill", rail: false, sizes: false }) },
  { key: "B", name: "段の選ぶ欄に「縦に並べる」＋下の空きマス（いちばん少ない足し方）", ops: knob({ sw: "select", add: "cells", more: "none", rail: false, sizes: false }) },
  { key: "C", name: "絵の札 2 つ＋下の帯に大きさ 3 つ＋「下にあと n 枚」", ops: knob({ sw: "icon", add: "band", more: "pill", rail: false, sizes: true }) },
  { key: "D", name: "札 2 つ＋下の帯＋右の地図（どこにいるか・押して飛ぶ）", ops: knob({ sw: "seg", add: "band", more: "none", rail: true, sizes: false }) },
  { key: "E", name: "札 2 つ＋下の帯に大きさ 3 つ＋「下にあと n 枚」＋右の地図", ops: knob({ sw: "seg", add: "band", more: "pill", rail: true, sizes: true }) },
  { key: "F", name: "札 2 つ＋下の空きマス＋「下にあと n 枚」", ops: knob({ sw: "seg", add: "cells", more: "pill", rail: false, sizes: false }) },
];
