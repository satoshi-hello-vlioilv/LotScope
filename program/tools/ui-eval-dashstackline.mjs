// 評価関数（開発用）: ダッシュボードで、積み上げ棒に折れ線を重ねる（版 3.148.0。利用者の要望 2026-12-08: 品種別の重量の積み上げと、件数の折れ線）。
//   node program/tools/ui-eval-dashstackline.mjs [1280x720]
// 行＝年月（か設備）・列＝合金（品種）・値＝重量の合計と件数。形は「組み合わせ」と「時系列」。
// ① 1 つ目の値（重量）は列ごとに積んだ棒、2 つ目の値（件数）は列を合わせた全体の折れ線（右の目盛り）で、1 つのグラフに出る
// ② 積んだ棒の高さの合計は、サーバーの月ごとの重量（列なし）と合い、折れ線の点は月ごとの件数と合う（描いた数が正しい）
// ③ 左右の目盛りと凡例（左・右）が出て、描く物が絵の外へはみ出さない（1728×1152・1280×720）
// ④ 値が 1 つだけなら、今までどおり折れ線を足さない（前の描き方を変えない）
// ⑤ 行が種類の段（設備）でも、積み上げ棒と折れ線が 1 つのグラフに出る
// ⑥ 系列の書式で件数を「左の目盛り」にも替えられる（既定の右を、利用者が替えられる）
// 全部合えば終了コード 0。
import { launch, sleep, parseView, waitDash } from "./ui-harness.mjs";

const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${JSON.stringify(got).slice(0, 700)}`}`); if (!ok) fails.push(name); };
const errors = [];
const VIEW = parseView(process.argv[2] || "1728x1152");
const ask = (p, panel) => p.evaluate(async (x) => (await fetch("/api/dashboard/query", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ panel: x }) })).json(), panel);
const SUM = { agg: "sum", column: "重量" }, CNT = { agg: "count" };
const panel = (over) => ({ id: "sl", title: "品種別の重量と件数", visual: "combo", source: "lot", equip: "", basis: "work", filters: [], search: "", sort: "", top: 0, x: 0, y: 0, w: 12, h: 5, emph: false,
  body: { rows: [{ column: "発生日", part: "ym" }], cols: [{ column: "合金", part: "" }], measures: [SUM, CNT], grand: true, labels: false, chartAt: 0, sub: false }, ...over });
async function show(p, pn) {
  await p.evaluate((x) => Dashboard._setLayout({ panels: [x] }), pn); await waitDash(p); await sleep(900);
  return read(p);
}
const show2 = (p) => read(p);
function read(p) {
  return p.evaluate(() => {
    const box = document.querySelector('#dashGrid .db-p[data-id="sl"]'), svg = box && box.querySelector('svg[role="img"][width]');
    if (!svg) return { none: true, text: box ? box.textContent.slice(0, 200) : "" };
    const W = +svg.getAttribute("width"), H = +svg.getAttribute("height");
    const rects = [...svg.querySelectorAll("rect[fill]")].filter((r) => r.querySelector("title")).map((r) => ({ t: r.querySelector("title").textContent, h: +r.getAttribute("height"), fill: r.getAttribute("fill") }));
    const dots = [...svg.querySelectorAll("circle")].filter((c) => c.querySelector("title")).map((c) => ({ t: c.querySelector("title").textContent, stroke: c.getAttribute("stroke") }));
    const paths = [...svg.querySelectorAll("path[stroke]")].filter((x) => x.getAttribute("fill") === "none").map((x) => x.getAttribute("stroke"));
    const texts = [...svg.querySelectorAll("text")].map((x) => { const b = x.getBBox(); return { s: x.textContent, x0: b.x, x1: b.x + b.width, y0: b.y, y1: b.y + b.height, anchor: x.getAttribute("text-anchor") }; });
    const legend = box.querySelector(".pv-leg, .dp-leg, .pv-legend") ? box.querySelector(".pv-leg, .dp-leg, .pv-legend").textContent : (box.textContent || "");
    const halo = [...svg.querySelectorAll("path.pv-halo")].length, legcap = [...box.querySelectorAll(".pv-legcap")].map((x) => x.textContent), legitems = [...box.querySelectorAll(".pv-legend > span")].map((x) => x.textContent);
    return { W, H, rects, dots, paths, texts, legend, halo, legcap, legitems, label: svg.getAttribute("aria-label") };
  });
}
const num = (t) => Number(String(t).split(/\s+/).pop().replace(/[,，]/g, ""));
const app = await launch();
try {
  const p = await app.newPage("light", VIEW, { screen: "dash" });
  p.on("pageerror", (e) => errors.push(e.message));
  await waitDash(p);
  // サーバーの答え（列なし）: 月ごとの重量・件数
  const flat = await ask(p, { visual: "none", source: "lot", equip: "", basis: "work", body: { rows: [{ column: "発生日", part: "ym" }], cols: [], measures: [SUM, CNT], grand: false } });
  const byMonth = {}; flat.cells.filter((c) => c.r.length === 1 && !c.c.length).forEach((c) => { byMonth[c.r[0]] = c.v; });
  const months = Object.keys(byMonth).filter((k) => k).sort();

  for (const [vis, nm] of [["combo", "組み合わせ"], ["time", "時系列"]]) {
    const g = await show(p, panel({ visual: vis }));
    check(`①〔${nm}〕積んだ棒と折れ線が 1 つのグラフに出る`, !g.none && g.rects.length > 0 && g.dots.length > 0 && g.paths.length > 0, { none: g.none, rects: (g.rects || []).length, dots: (g.dots || []).length, text: g.text });
    if (g.none) continue;
    // ② 描いた数 = サーバーの数
    const sumBy = {}; g.rects.forEach((r) => { const m = r.t.split(":")[0]; const lab = r.t.match(/^([^:]+):/)[1]; sumBy[lab] = (sumBy[lab] || 0) + num(r.t.replace(/（計.*$/, "")); });
    const cntBy = {}; g.dots.forEach((d) => { const lab = d.t.match(/^([^:]+):/)[1]; cntBy[lab] = num(d.t); });
    const labs = Object.keys(cntBy);
    check(`②〔${nm}〕折れ線の点は、月ごとの件数と合う（${labs.length} か月）`, labs.length === months.length && months.every((m, i) => cntBy[labs[i]] === byMonth[m][1]), { labs: labs.slice(0, 3), cnt: Object.values(cntBy).slice(0, 4), want: months.slice(0, 4).map((m) => byMonth[m][1]) });
    const near = (a, b) => Math.abs(a - b) <= Math.max(1, Math.abs(b) * 0.001);
    const okSum = labs.every((l, i) => !sumBy[l] || near(sumBy[l], byMonth[months[i]][0]));
    check(`②〔${nm}〕積んだ棒の合計は、月ごとの重量と合う`, labs.length > 0 && okSum, { sample: labs.slice(0, 2).map((l, i) => [sumBy[l], byMonth[months[i]][0]]) });
    // ③ 目盛り・凡例・はみ出し
    const right = g.texts.filter((t) => t.x0 > g.W - 60), left = g.texts.filter((t) => t.x1 < 60);
    check(`③〔${nm}〕左右の目盛りが出る`, right.length >= 2 && left.length >= 2, { right: right.map((t) => t.s), left: left.map((t) => t.s) });
    check(`③〔${nm}〕凡例に「（左）」「（右）」が出る`, /（左）/.test(g.legend) && /（右）/.test(g.legend), g.legend.slice(0, 200));
    const out = g.texts.filter((t) => t.x0 < -0.5 || t.x1 > g.W + 0.5 || t.y0 < -0.5 || t.y1 > g.H + 0.5);
    check(`③〔${nm}〕字が絵の外へはみ出さない`, out.length === 0, out.map((t) => [t.s, Math.round(t.x0), Math.round(t.x1), g.W]));
    const stackFills = new Set(g.rects.map((r) => r.fill)), lineInk = g.paths.filter((c) => !stackFills.has(c));
    check(`③〔${nm}〕折れ線の色は棒の色と混ざらない`, lineInk.length > 0 && g.dots.every((d) => !stackFills.has(d.stroke)), { stackFills: [...stackFills], paths: g.paths });
  }
  // ⑦ 凡例は「重量の合計（左）」の見出しの後ろに品種、続けて「件数（右）」（品種ごとに（左）を付けない）・線は白縁つき
  const lg = await show(p, panel({ visual: "combo" }));
  check("⑦ 凡例に、左の目盛りの見出し「…（左）」と、右の「件数（右）」が分かれて出る", lg.legcap.length === 1 && /（左）$/.test(lg.legcap[0]) && lg.legitems.some((t) => t === "件数（右）") && !lg.legitems.some((t) => /^A\d+（左）/.test(t)), { legcap: lg.legcap, legitems: lg.legitems });
  check("⑦ 積み上げ棒に重ねる線は白縁つき（棒の色から離れる）", lg.halo >= 1, lg.halo);
  // 「合計」に切り替えた（積み上げを一時的に合計にする）ときも、折れ線は件数の線のまま描ける
  await p.evaluate(() => Dashboard._flat("sl", true)); await waitDash(p); await sleep(800);
  const fl = await show2(p);
  check("⑦ 合計に切り替えても、件数の線が出る（棒は 1 本ずつ）", !fl.none && fl.dots.length > 0, { none: fl.none, dots: (fl.dots || []).length });
  await p.evaluate(() => Dashboard._flat("sl", false));
  // ④ 値が 1 つなら折れ線を足さない（時系列は積み上げ棒だけ）・組み合わせの 1 値の絵は、前の描き方のまま
  const one = await show(p, panel({ visual: "time", body: { ...panel().body, measures: [SUM] } }));
  const sum1 = {}; (one.rects || []).forEach((r) => { const l = r.t.match(/^([^:]+):/)[1]; sum1[l] = (sum1[l] || 0) + num(r.t.replace(/（計.*$/, "")); });
  const l1 = Object.keys(sum1);
  check("④ 値が 1 つなら（時系列）、積み上げ棒だけで折れ線を足さない", !one.none && one.rects.length > 0 && one.dots.length === 0 && !/（右）/.test(one.legend), { dots: (one.dots || []).length, rects: (one.rects || []).length });
  check("④ 値が 1 つなら（時系列）、積み上げの合計は月ごとの重量のまま（値の系列を二重に積まない）", l1.length === months.length && l1.every((l, i) => Math.abs(sum1[l] - byMonth[months[i]][0]) <= Math.max(1, byMonth[months[i]][0] * 0.001)), { sample: l1.slice(0, 2).map((l, i) => [sum1[l], byMonth[months[i]][0]]) });
  check("④ 値が 1 つなら、凡例に値の名前の系列を足さない", !/重量の合計/.test(one.legend), one.legend);
  const oneCombo = await show(p, panel({ visual: "combo", body: { ...panel().body, measures: [SUM] } }));
  if (process.env.SAVE_SVG) (await import("node:fs")).writeFileSync(process.env.SAVE_SVG, JSON.stringify({ oneCombo }, null, 1));
  check("④ 値が 1 つの組み合わせは、前の描き方のまま（列ごとの棒と線だけ。値の名前の系列を足さない）", !oneCombo.none && oneCombo.rects.length + oneCombo.dots.length > 0 && !/重量の合計/.test(oneCombo.legend), { legend: oneCombo.legend });
  // ⑤ 行が種類の段（設備）
  const cat = await show(p, panel({ visual: "combo", body: { ...panel().body, rows: [{ column: "設備", part: "" }] } }));
  check("⑤ 行が種類の段（設備）でも、積み上げ棒と折れ線が出る", !cat.none && cat.rects.length > 0 && cat.dots.length > 0, { none: cat.none, rects: (cat.rects || []).length, dots: (cat.dots || []).length, text: cat.text });
  // ⑥ 件数を左の目盛りに（系列の書式）
  const left = await show(p, panel({ visual: "combo", fmt: { series: { "件数": { axis: "left" } } } }));
  // 右の目盛りの数だけを見る（横軸の右端の日付「26/10」は目盛りではない）
  const rightT = (left.texts || []).filter((t) => t.x0 > left.W - 60 && /^[\d,.]+(万|億|%)?$/.test(t.s));
  check("⑥ 系列の書式で件数を左の目盛りにすると、右の目盛りは出ない", !left.none && rightT.length === 0 && left.dots.length > 0, { rightT: rightT.map((t) => t.s), none: left.none });
  check("頁の誤りが無い", !errors.length, errors);
} catch (e) {
  console.error(e); fails.push(String(e).slice(0, 200));
} finally {
  await app.close();
}
console.log(fails.length ? `\nNG ${fails.length} 件` : "\nすべて OK");
process.exit(fails.length ? 1 : 0);
