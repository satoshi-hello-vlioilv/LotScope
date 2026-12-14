// 採点 2026-12-lotdetail（版 3.159.0。利用者の要望 2026-12-14）の案の定義:
//   ① 「ロットごとの流れについて、クリックしたときに実績を時系列に並べて滞留時間など 1 クリックで調べられるように」
//   ② 「設備ごとの平均待ち時間は右側に出ますが、対象期間の平均処理日量（稼働直があるところのみ稼働とカウントし係数化して日当たりの稼働係数を作成、
//       対象期間の合計稼働日を計算して作業ロット数を割る。同時刻作業ロットはまとめて 1 ロットまたは 1 チャージとカウント）も表示したい」
// 今は、押したロットの工程表は別のパネル（工程表の見せ方の lotgantt）にしか出ない（その組みが無いボードでは、押しても時系列の表が出ない）。
// 日量の数はサーバー（desktop/src/lotflow.rs の through: 設備ごとの charges・shiftsOn・spd・opDays・perDay）が出す。
// 案は描き方の選び（dashboard-ops.js の window.__lgVariant。案を撮る間だけの口）を替える:
//   detail … drawer（図の下に工程表の引き出し）・side（図の右に重ねる工程表のカード）・pop（押した棒の近くに工程表のカード）・
//            chart（表を出さず、図の糸の真ん中に待ちの時間。平均より長い待ちは ▲ と琥珀）・chart+drawer（両方）
//   perday … col（右の欄に 3 つ目の列「日量」）・line（右の欄の 2 行目に「日量 n」）・bar（2 行目に数と細い棒〈いちばん多い工程を満ちた長さ〉）
// 撮る状態: dash-lotflow（工程表のパネルのある組み）・dash-lotflow-pick・dash-lotflow-solo（ロットの流れのパネルだけの組み）・dash-lotflow-solo-pick。場面は TPA_UI_FLOW=1。
//
//   TPA_UI_FLOW=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-lotdetail.mjs \
//     --states dash-lotflow,dash-lotflow-pick,dash-lotflow-solo,dash-lotflow-solo-pick --from dash [--view 1536x864]
const V = (v) => [["script", `window.__lgVariant = ${JSON.stringify(v)};`]];
export const PROPOSALS = [
  { key: "現", name: "現 今の形（工程表は別のパネル・右の欄は平均の作業と待ち）", css: "", ops: [] },
  { key: "L", name: "L 図の下に工程表の引き出し ＋ 右の欄に日量の列", css: "", ops: V({ detail: "drawer", perday: "col" }) },
  { key: "M", name: "M 図の右に重ねる工程表のカード ＋ 右の欄の 2 行目に日量", css: "", ops: V({ detail: "side", perday: "line" }) },
  { key: "N", name: "N 押した棒の近くに工程表のカード ＋ 右の欄に日量の列", css: "", ops: V({ detail: "pop", perday: "col" }) },
  { key: "O", name: "O 図の糸に待ちの時間（長い待ちは ▲）＋ 右の欄の 2 行目に日量と細い棒", css: "", ops: V({ detail: "chart", perday: "bar" }) },
  { key: "P", name: "P 図の糸に待ちの時間 ＋ 図の下に工程表の引き出し ＋ 右の欄の 2 行目に日量", css: "", ops: V({ detail: "chart+drawer", perday: "line" }) },
];
