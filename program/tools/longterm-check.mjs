// 評価関数（開発用。版 3.136.0）: 長期推移・設備の実力の数と、積み上げを一時的に合計にする答え。
// 見る所: static/js/lotlist-pivot-charts.js の longModel・ltOpts・capPick と static/js/dashboard-panels.js の stackable・flatAnswer。node で流す（tests/test_screen_parts.py からも）。
//   node program/tools/longterm-check.mjs
// 1. 年で区切る: 過去の年は月平均（その年の合計 ÷ 期間の中で答えの最初の月から数えた月の数。4 月から始まった年は 9 か月）・
//    今年は 1〜12 月の 12 本（来ていない月は future・数は null）・行の鍵は年の月を全部
// 2. 平均線: 今年の月平均は途中の月（期間の終わりが月末でない）を入れない・過去の月平均は過去の合計 ÷ 過去の月の数の計
// 3. 年度で区切る（4 月始まり）: 1〜3 月は前の年度・今年度は 4 月〜翌 3 月・名前は「2025年度」
// 4. 設備の実力（率の形）: 年の棒・平均線は合計どうしの割り算（Σ出来高 ÷ Σ割る数。月の率の平均ではない）・割る数が 0 の月は null・
//    途中の月も平均に入れる（率は途中でも比べられる）
// 5. 書式の既定（年・両方・日量）・年度の始まりが 1 月なら年・設備の実力の値の選び（出来高と割る数・無ければ理由）
// 6. 合計で見る: 列の段を外した答え（列の頭が空のセルだけ・行の並びと名前は行の段の分）・積み上げの形で列に段があるときだけ
// 7. 過去の年は期間の年をすべて（版 3.138.0。利用者の不具合 2026-12-04: 直近 5 年にしても、データのある 2 年だけを描き、描く範囲が変わらなかった）:
//    直近 n 年なら過去の年は n−1 本・データの無い年は none（数は null・月の数 0）で、過去の月平均・平均の年の数に入れない
// 8. グラフの系列の名（版 3.138.0。dashboard-panels.js の seriesNamer・serFmt）: 見出しに式を出さない値は式を外した名・出す値は式つき・
//    外した名が別の値と同じなら式つきで見分ける・系列ごとの色は前の名（式つき）で決めた物も引く
// 全部合えば終了コード 0
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const JS = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../app/static/js");
const ctx = { console, TPA: { esc: (s) => String(s), pad2: (n) => String(n).padStart(2, "0") }, DashStyle: { PALETTES: {} } }; ctx.window = ctx; vm.createContext(ctx);
for (const f of ["num-format.js", "lotlist-pivot-charts.js", "dashboard-panels.js"]) vm.runInContext(fs.readFileSync(path.join(JS, f), "utf8"), ctx, { filename: f });
const C = ctx.LotListPivotCharts, P = ctx.DashPanels;
let bad = 0, n = 0;
const near = (a, b) => a != null && b != null && Math.abs(a - b) < 1e-9 * Math.max(1, Math.abs(b));
const check = (name, ok, got) => { n++; console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${JSON.stringify(got)}`}`); if (!ok) bad++; };
const S = { sub: false, grand: false, chart: "longterm", chartAt: 0, labels: true, split: false, month: "" };

/** 月ごとの答え（行＝年月・列＝設備 A・B・値 0＝出来高・値 1＝割る数）。vals: {"2024-04": [[A の出来高, A の割る数], [B …]]} */
function answer(vals, from, to) {
  const cells = [];
  const yms = Object.keys(vals).sort();
  yms.forEach((ym) => {
    const [a, b] = vals[ym];
    cells.push({ r: [ym], c: ["A"], v: a }, { r: [ym], c: ["B"], v: b }, { r: [ym], c: [], v: [a[0] + b[0], a[1] + b[1]] });
  });
  return { dims: { rows: [{ column: "発生日", part: "ym" }], cols: [{ column: "設備", part: "" }] }, measures: [{ agg: "sum", column: "重量" }, { agg: "base", base: "換算稼働日" }],
    orders: [yms, ["A", "B"]], labels: [{}, {}], cells, period: from ? { kind: "years", ranges: [{ from, to }] } : null };
}
const ser = (m, den) => m.cols.filter((c) => c.type === "data").map((c) => ({ name: c.path[0], get: (r) => m.value(r, c, 0), den: den ? (r) => m.value(r, c, 1) : null }));

// 2024-04〜2026-10 の毎月。A は 10・B は 20（割る数は A 2・B 4）。2025-03 だけ A 40
const vals = {};
for (let y = 2024; y <= 2026; y++) for (let mo = 1; mo <= 12; mo++) {
  const ym = `${y}-${String(mo).padStart(2, "0")}`;
  if (ym < "2024-04" || ym > "2026-10") continue;
  vals[ym] = [[ym === "2025-03" ? 40 : 10, 2], [20, 4]];
}
vals["2026-10"] = [[3, 1], [6, 2]];      // 10 月は 3 日分（途中）
const d1 = answer(vals, "2024-01-01", "2026-10-03"), m1 = C.buildModel(d1, S);
const o1 = C.ltOpts({}), lm = C.longModel(m1, d1, o1, ser(m1, false));
const past = lm.bars.filter((b) => b.kind === "past"), months = lm.bars.filter((b) => b.kind === "month");
check("1 過去の年は 2024年・2025年の 2 本", past.map((b) => b.label).join() === "2024年,2025年", past.map((b) => b.label));
check("1 2024 年は答えの最初の月（4 月）から 9 か月で割る", past[0].months === 9 && near(past[0].vals[0], 10) && near(past[0].vals[1], 20), past[0]);
check("1 2025 年は 12 か月の月平均（A は 3 月の 40 を含めて 12.5）", past[1].months === 12 && near(past[1].vals[0], 150 / 12) && near(past[1].total, 150 / 12 + 20), past[1]);
check("1 今年は 1〜12 月の 12 本", months.length === 12 && months[0].label === "1月" && months[11].label === "12月", months.map((b) => b.label));
check("1 来ていない月（11・12 月）は future で数は null", months[10].future && months[11].future && months[10].total == null && !months[9].future, months.slice(9).map((b) => [b.future, b.total]));
check("1 10 月は途中（期間の終わり 10/3 が月末でない）", months[9].partial === true && !months[8].partial, months.slice(8, 10).map((b) => b.partial));
check("1 年の棒の行の鍵は、その年の月を全部（2024 年は 9 つ）", past[0].keys.length === 9 && past[0].keys[0][0] === "2024-04", past[0].keys);
check("2 今年の月平均は途中の 10 月を入れない（1〜9 月の 9 か月で 30）", lm.avg.curN === 9 && near(lm.avg.cur, 30), lm.avg);
check("2 過去の月平均は過去の合計 ÷ 21 か月", lm.avg.pastN === 21 && near(lm.avg.past, (9 * 30 + 12 * 30 + 30) / 21) && lm.avg.pastLabel === "2024年〜2025年", lm.avg);
// 期間の終わりが月末なら途中ではない
const d1b = answer(vals, "2024-01-01", "2026-10-31"), m1b = C.buildModel(d1b, S), lmb = C.longModel(m1b, d1b, o1, ser(m1b, false));
check("2 期間の終わりが月末（10/31）なら 10 月も平均に入れる（10 か月）", lmb.avg.curN === 10 && !lmb.bars.some((b) => b.partial), lmb.avg);

// 3. 年度（4 月始まり）
const o3 = C.ltOpts({ lt: { span: "fy", fy: 4 } }), lm3 = C.longModel(m1, d1, o3, ser(m1, false));
const past3 = lm3.bars.filter((b) => b.kind === "past" && !b.none), mon3 = lm3.bars.filter((b) => b.kind === "month");
check("3 今年度は 2026年度（4 月〜翌 3 月）", lm3.cur.label === "2026年度" && mon3[0].ym === "2026-04" && mon3[11].ym === "2027-03", [lm3.cur, mon3[0].ym, mon3[11].ym]);
check("3 過去の年度は 2024年度・2025年度（2026 年 1〜3 月は 2025 年度）", past3.map((b) => b.label).join() === "2024年度,2025年度" && past3[1].keys.some((k) => k[0] === "2026-03"), past3.map((b) => [b.label, b.keys.length]));
check("3 期間の始め（2024 年 1 月）の年度 2023年度は、データが無いので none の棒（版 3.138.0）", lm3.bars[0].label === "2023年度" && lm3.bars[0].none === true, lm3.bars[0]);
check("3 2024 年度は 4 月〜翌 3 月の 12 か月（2025 年 3 月の 40 を含む）", past3[0].months === 12 && near(past3[0].vals[0], 150 / 12), past3[0]);

// 4. 設備の実力（率の形）: 出来高 ÷ 換算稼働日。2025 年の A は (11×10＋40) ÷ (12×2) ＝ 6.25（月の率の平均 (11×5＋20)/12 ＝ 6.25 と同じにならない値にする）
const v4 = JSON.parse(JSON.stringify(vals)); v4["2025-03"] = [[40, 1], [20, 4]];
const d4 = answer(v4, "2024-01-01", "2026-10-03"), m4 = C.buildModel(d4, S), lm4 = C.longModel(m4, d4, o1, ser(m4, true));
const y25 = lm4.bars.find((b) => b.label === "2025年");
check("4 率の形と分かる", lm4.ratio === true, lm4.ratio);
check("4 年の棒は合計どうしの割り算（A: 150 ÷ 23。月の率の平均 (11×5＋40)/12 ではない）", near(y25.vals[0], 150 / 23) && !near(y25.vals[0], (11 * 5 + 40) / 12), y25.vals);
check("4 年の棒の全体は全系列の Σ出来高 ÷ Σ割る数", near(y25.total, (150 + 240) / (23 + 48)), y25.total);
const mon4 = lm4.bars.filter((b) => b.kind === "month");
check("4 途中の 10 月も率の平均に入れる（10 か月）", lm4.avg.curN === 10, lm4.avg.curN);
const cN = mon4.slice(0, 10).reduce((a, b) => a + b.nums[0] + b.nums[1], 0), cD = mon4.slice(0, 10).reduce((a, b) => a + b.dens[0] + b.dens[1], 0);
check("4 今年の平均線は Σ出来高 ÷ Σ割る数", near(lm4.avg.cur, cN / cD), [lm4.avg.cur, cN / cD]);
const v4z = JSON.parse(JSON.stringify(v4)); v4z["2026-02"] = [[0, 0], [0, 0]];
const d4z = answer(v4z, "2024-01-01", "2026-10-03"), m4z = C.buildModel(d4z, S), lm4z = C.longModel(m4z, d4z, o1, ser(m4z, true));
check("4 割る数が 0 の月は null（0 で割らない）", lm4z.bars.find((b) => b.ym === "2026-02").total === null, lm4z.bars.find((b) => b.ym === "2026-02"));

// 5. 書式と値の選び
const o0 = C.ltOpts(null);
check("5 書式の既定は 年・両方・日量", o0.span === "year" && o0.fy === 1 && o0.avg === "both" && o0.per === "day", o0);
check("5 年度の始まりが 1 月なら年", C.ltOpts({ lt: { span: "fy", fy: 1 } }).span === "year", C.ltOpts({ lt: { span: "fy", fy: 1 } }));
check("5 読めない平均線・割る数は既定", C.ltOpts({ lt: { avg: "x", per: "y" } }).avg === "both" && C.ltOpts({ lt: { per: "y" } }).per === "day");
const pk = C.capPick({ measures: [{ agg: "lots" }, { agg: "base", base: "稼働直" }, { agg: "base", base: "換算稼働日" }] }, "day");
check("5 設備の実力の日量は 出来高 ÷ 換算稼働日", pk.num === 0 && pk.den === 2, pk);
check("5 直あたりは 出来高 ÷ 稼働直", C.capPick({ measures: [{ agg: "lots" }, { agg: "base", base: "稼働直" }] }, "shift").den === 1);
check("5 割る数が無ければ理由の字", typeof C.capPick({ measures: [{ agg: "lots" }] }, "day") === "string");

// 6. 合計で見る
check("6 積み上げの形で列に段があれば合計にできる", P.stackable({ visual: "longterm" }, d1) && P.stackable({ visual: "capacity" }, d1) && P.stackable({ visual: "stack" }, d1));
check("6 列に段が無い・積み上げでない形は合計にできない", !P.stackable({ visual: "column" }, d1) && !P.stackable({ visual: "stack" }, { ...d1, dims: { ...d1.dims, cols: [] } }));
const fa = P.flatAnswer(d1);
check("6 合計の答えは列の頭が空のセルだけ・列の段は無い", fa.dims.cols.length === 0 && fa.cells.every((x) => x.c.length === 0) && fa.cells.length === Object.keys(vals).length && fa.orders.length === 1 && fa.labels.length === 1, fa.dims);
const mf = C.buildModel(fa, S), lmf = C.longModel(mf, fa, o1, [{ name: "計", get: (r) => mf.value(r, { type: "all", path: [] }, 0) }]);
check("6 合計で見た年の棒は、積み上げの合計と同じ", near(lmf.bars[1].total, past[1].total), [lmf.bars[1].total, past[1].total]);

// 7. 過去の年は期間の年をすべて
const d7 = answer(vals, "2022-01-01", "2026-10-03"), m7 = C.buildModel(d7, S), lm7 = C.longModel(m7, d7, o1, ser(m7, false));
const past7 = lm7.bars.filter((b) => b.kind === "past");
check("7 直近 5 年の過去の年は 2022〜2025 年の 4 本", past7.map((b) => b.label).join() === "2022年,2023年,2024年,2025年", past7.map((b) => b.label));
check("7 データの無い年（2022・2023）は none で数は null・月の数 0", past7.slice(0, 2).every((b) => b.none && b.total == null && b.months === 0 && !b.keys.length), past7.slice(0, 2));
check("7 データのある年は前と同じ（2024 年は 9 か月）", !past7[2].none && past7[2].months === 9 && near(past7[2].total, 30), past7[2]);
check("7 過去の月平均はデータのある年だけ（21 か月・2 年・2024年〜2025年）", lm7.avg.pastN === 21 && lm7.avg.years === 2 && lm7.avg.pastLabel === "2024年〜2025年" && near(lm7.avg.past, lm.avg.past), lm7.avg);
const d7b = answer(vals, "2025-01-01", "2026-10-03"), m7b = C.buildModel(d7b, S), lm7b = C.longModel(m7b, d7b, o1, ser(m7b, false));
check("7 直近 2 年の過去の年は 2025 年の 1 本（期間の前の行は数えない）", lm7b.bars.filter((b) => b.kind === "past").map((b) => b.label).join() === "2025年", lm7b.bars.filter((b) => b.kind === "past").map((b) => b.label));
const d7c = answer(vals, null), m7c = C.buildModel(d7c, S), lm7c = C.longModel(m7c, d7c, o1, ser(m7c, false));
check("7 期間が無ければ答えの最初の年から", lm7c.bars.filter((b) => b.kind === "past").map((b) => b.label).join() === "2024年,2025年");

// 8. グラフの系列の名
const mh = { agg: "sum", column: "重量", expr: "÷1000", hideExpr: true }, ms0 = { agg: "sum", column: "重量", expr: "÷1000" }, mr = { agg: "sum", column: "重量" };
check("8 式を出さない値の系列の名は式を外す", P.seriesNamer([mh])(mh) === "重量の合計", P.seriesNamer([mh])(mh));
check("8 式を出す値の系列の名は式つき", /÷1000/.test(P.seriesNamer([ms0])(ms0)), P.seriesNamer([ms0])(ms0));
const both = [mr, mh], nb = P.seriesNamer(both);
check("8 外した名が別の値と同じなら式つきで見分ける", nb(mr) !== nb(mh) && /÷1000/.test(nb(mh)), [nb(mr), nb(mh)]);
const sf = P.serFmt({ colors: { [P.measName(mh)]: "#123456" }, series: { [P.measName(mh)]: { dash: true } } }, [mh]);
check("8 前の名（式つき）で決めた色・書式も、いまの名で引ける", sf.colors["重量の合計"] === "#123456" && sf.series["重量の合計"].dash === true, sf);
const keep = { colors: { "重量の合計": "#abcdef", [P.measName(mh)]: "#123456" } };
check("8 いまの名で決めた色が先", P.serFmt(keep, [mh]).colors["重量の合計"] === "#abcdef");

console.log(bad ? `NG ${n} 件中 ${bad} 件が違う` : `OK（${n} 件）`);
process.exit(bad ? 1 : 0);
