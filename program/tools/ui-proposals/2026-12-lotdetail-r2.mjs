// 採点 2026-12-lotdetail の 2 回目の案（1 回目は 2026-12-lotdetail.mjs。1 回目の 1 位 L〈71.5 点〉に届かない所を直し、新しい案を 4 つ足す）。
// どの案も日量は右の欄の列（1 回目に全部の大きさ・組みで 7 工程とも出た形）。工程表のパネルのあるボードでは、パネルの中に工程表を出さない
// （1 回目: 同じ表が 2 つ並んだ）。押した後は指が動くまで触れたロットを浮かせない（1 回目: 指の下のロットが選んだロットと同じ濃さで浮いた）。
//   detail … drawer（図の下に工程表の引き出し。高さは行の数に合わせる）・split（パネルの右に工程表の列。図はその分細い）・
//            strip（図の下に、工程を時刻の順に横へ並べた帯〈工程・開始–終了・作業、工程の間に待ち〉）・
//            drawer+marks・strip+marks（図の糸の真ん中に、工程の平均より長い待ちだけ小さな ▲。字は出さない）
//   TPA_UI_FLOW=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-lotdetail-r2.mjs \
//     --states dash-lotflow,dash-lotflow-pick,dash-lotflow-solo,dash-lotflow-solo-pick --from dash [--view 1536x864]
const V = (v) => [["script", `window.__lgVariant = ${JSON.stringify(v)};`]];
export const PROPOSALS = [
  { key: "現", name: "現 今の形（工程表は別のパネル・右の欄は平均の作業と待ち）", css: "", ops: [] },
  { key: "L", name: "L 図の下に工程表の引き出し ＋ 右の欄に日量の列（1 回目の 1 位を直した形）", css: "", ops: V({ detail: "drawer", perday: "col" }) },
  { key: "Q", name: "Q パネルの右に工程表の列（図は細くなる）＋ 日量の列", css: "", ops: V({ detail: "split", perday: "col" }) },
  { key: "S", name: "S 図の下に工程を時刻の順に横へ並べた帯（工程の間に待ち）＋ 日量の列", css: "", ops: V({ detail: "strip", perday: "col" }) },
  { key: "U", name: "U 図の下に工程表の引き出し ＋ 図の糸に長い待ちの ▲ ＋ 日量の列", css: "", ops: V({ detail: "drawer+marks", perday: "col" }) },
  { key: "W", name: "W 図の下に時刻の順の帯 ＋ 図の糸に長い待ちの ▲ ＋ 日量の列", css: "", ops: V({ detail: "strip+marks", perday: "col" }) },
];
