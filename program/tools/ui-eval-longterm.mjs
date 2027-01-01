// 評価関数（開発用）: 長期推移・設備の実力のグラフと、積み上げを一時的に合計にする切り替え（版 3.136.0。利用者の要望 2026-12-03）。
//   node program/tools/ui-eval-longterm.mjs        （3 つの大きさ 1728・1536×864・1280×720 で流す。1 つだけなら引数に 1280x720 など）
// 数の答えの決まり（月平均・途中の月・年度・率は Σ÷Σ）は tools/longterm-check.mjs が見る。ここは本物の画面で次を見る:
// ① 長期推移: 過去の年の棒が 2 本（2024 年・2025 年）・今年の月の目盛りが 12・平均線が 2 本（今年・過去）。
//    過去の年の棒の数（全体）＝パネルの答えのセルのその年の月の合計 ÷ 月の数（独立の答え: 答えのセルから数え直す）
// ② 年の棒を押すと明細: その年の月の行を全部（明細の確かめが「✓ パネルと同じ 月平均」）・明細のタブの名前に年
// ③ 積み上げ ⇄ 合計: 見出しの「合計」で、凡例が 1 系列・年の棒の数は積み上げの合計と同じ・保存していない変更にならない。
//    合計の月の棒を押すと明細の確かめが「パネルと同じ」。「積み上げ」で戻る。右クリックのメニューにも「積み上げを一時的に合計にする」
// ④ 設備の実力（日量）: 月の棒の数＝その月の生産ロット数 ÷ 換算稼働日（答えのセルから。1 本も無い直は稼働直に入らない＝サーバーの稼働直）
//    設備ごと（直あたり）: 設備ごとに並べ、「全体」で 1 系列・平均線が出る
// ⑤ 書式: 区切りを年度（4 月から）にすると、過去の棒の名前が「年度」・平均線「なし」で線が消える
// ⑥ 見た目: 3 つの大きさで、グラフの字・平均線の札がパネルの図から出ない・札どうしが重ならない
// ⑦ 決めた形（採点「長期推移」3 回目の H2）: 平均線はそれぞれの区画の中だけ（過去の線と札は区切りの左・今年の線は区切りの右）・
//    凡例は図の下で、どの大きさでも設備ごとのパネルの凡例に 4 台の名前・合計で見ている間はパネルの中に「合計で表示中（一時的）」
// ⑧ 決めた形（版 3.137.0。採点「長期推移・設備の実力の残りの指摘」〈program/docs/SCORING_RECORDS.md の行〉2 回目の J）: 合計・全体で見ている間の言葉は、高い図（長期推移）も
//    低い図（設備ごと）も添え書きの行（.db-psub）の中／積み上げの 8 色は見分けやすい（OKLab の色合いの距離がどの 2 色も 0.05 より大きい）・
//    同じ設備は上のパネルと右下のパネルで同じ色／棒の上の数の字に平均線が掛からない／設備の実力は 1〜5 月にも棒がある（場面 TPA_UI_HISTORY=1）
// ⑨ 版 3.138.0（利用者の不具合 2026-12-04）: 期間を直近 5 年にすると過去の年の目盛りが 4 つ（直近 3 年は 2 つ。データの無い年も「なし」で場所を取る・
//    「（0か月）」と出さない）／見出しに式を出さない値は、自動の題・凡例・図の字に「÷」が出ない（出す値には出る）／
//    組む所で新しく式（÷1000）を当てた値は、見出しの「出さない」が既定
// ⑩ 版 3.139.0（利用者の不具合と要望 2026-12-04）: 前の版の割る数（期間の日数）で組んだ長期推移を組む所で開くと「暦日あたり」の実力に移る／
//    長期推移の間は「÷ 基準」「＋ 基準の数を値に」「見本から組む」を出さない（設備の実力の入口は「見るもの」1 つ）／
//    見るものを 量・日量・直あたり・稼働日あたり・暦日あたり と替えると、値の割る数（換算稼働日・稼働直・稼働日・期間の日数）と形がそろい、
//    グラフの今年の月の棒＝答えのセルのその月の 出来高 ÷ 割る数（独立の答え）で、割る数を替えると棒の数が変わる（数は最初の大きさだけ）／
//    3 つの大きさで、棒の上の数が平均線の札に重ならない（⑥ の見た目にも足した）
// 「今年」は答えのセルのいちばん新しい年（グラフと同じ。期間はデータの最後の日から数える。PC の時計の年で数えると、年が明けた日に落ちる）
// 全部合えば終了コード 0。場面は過去の作業実績を足した形（TPA_UI_HISTORY=1。この道具が自分で付ける。tests/ui_window_scene.py の add_work_history）
process.env.TPA_UI_HISTORY = "1";
const { launch, sleep, parseView, waitDash, LONGTERM_LAYOUT, CAPKIND_LAYOUT } = await import("./ui-harness.mjs");

const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${JSON.stringify(got).slice(0, 700)}`}`); if (!ok) fails.push(name); };
const VIEWS = process.argv[2] ? [process.argv[2]] : ["1728x1152", "1536x864", "1280x720"];
const P = (id) => `#dashGrid .db-p[data-id="${id}"]`;
const errors = [];
const near = (a, b) => a != null && b != null && Math.abs(a - b) <= Math.max(0.011, Math.abs(b) * 0.002);

/** パネルの図の今: 棒の鍵・目盛り・平均線・凡例 */
const chartNow = (p, id) => p.evaluate((sel) => {
  const el = document.querySelector(sel); if (!el) return null;
  const keys = [...el.querySelectorAll(".lt-bar[data-dr]")].map((r) => JSON.parse(r.dataset.dr));
  return { keys, past: el.querySelectorAll(".lt-bar.is-past").length, ticks: [...el.querySelectorAll("svg text.pv-ax:not(.lt-none)")].map((t) => t.textContent), none: el.querySelectorAll("svg text.lt-none").length,
    grp: [...el.querySelectorAll("svg .lt-grp")].map((t) => t.textContent), avg: [...el.querySelectorAll("svg line.lt-avg")].map((l) => l.getAttribute("class")),
    legend: [...el.querySelectorAll(".pv-legend > *, .pv-lg > *")].map((x) => x.textContent.trim()).filter(Boolean) };
}, P(id));
/** パネルの答えの、列の前置きが空のセル（行の計）: 行の鍵 → 値 */
const rowTotals = (p, id) => p.evaluate((id) => {
  const a = Dashboard._state().answers[id]; const o = {};
  for (const c of a.cells || []) if (!c.c.length && c.r.length === 1) o[c.r[0]] = c.v;
  return o;
}, id);
const waitDrill = (p) => p.waitForFunction(() => { const s = window.DashDrill && window.DashDrill._state(); const t = s && s.tabs[s.cur]; return t && !t.loading && (t.total != null || t.unsupported || t.err); }, null, { timeout: 15000 });
const drillText = (p) => p.evaluate(() => ({ ok: document.querySelector("#dashDrill .dd-ok")?.textContent || "", tab: document.querySelector("#dashDrill .dd2-cr.is-on")?.textContent || "", st: window.DashDrill._state() }));
const closeDrill = (p) => p.evaluate(() => window.DashDrill && DashDrill.closeAll());
const setFmt = async (p, id, fmt) => {
  await p.evaluate(({ id, fmt }) => { const l = Dashboard._layout(); const x = l.panels.find((q) => q.id === id); x.fmt = { ...(x.fmt || {}), ...fmt }; Dashboard._setLayout(l); }, { id, fmt });
  await sleep(400); await waitDash(p); await sleep(500);
};

/** ⑥ 見た目: 図の字・札が図（svg）の中・札どうしが重ならない */
const looks = (p) => p.evaluate(() => {
  const bad = [];
  for (const svg of document.querySelectorAll("#dashGrid .db-p svg")) {
    if (!svg.querySelector(".lt-bar, .lt-avg")) continue;
    const S = svg.getBoundingClientRect(), name = svg.closest(".db-p").dataset.id;
    for (const t of svg.querySelectorAll("text")) {
      const r = t.getBoundingClientRect(); if (!r.width) continue;
      if (r.left < S.left - 1 || r.right > S.right + 1 || r.top < S.top - 1 || r.bottom > S.bottom + 1) bad.push(`${name}: 字が図の外「${t.textContent.slice(0, 16)}」`);
    }
    const boxes = [...svg.querySelectorAll(".lt-avgbox")].map((b) => b.getBoundingClientRect());
    for (let i = 0; i < boxes.length; i++) for (let j = i + 1; j < boxes.length; j++) {
      const a = boxes[i], b = boxes[j];
      if (Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1) bad.push(`${name}: 平均線の札が重なる`);
    }
    // 棒の上の数が平均線の札に重ならない（版 3.139.0。採点「設備の実力の入口を 1 つに」（program/docs/SCORING_RECORDS.md の行） の 2 回目: 1536 で 9 月の「8,328.9」が札に重なった）
    for (const t of svg.querySelectorAll("text.lt-vl")) {
      const a = t.getBoundingClientRect();
      if (boxes.some((b) => Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1)) bad.push(`${name}: 棒の上の数「${t.textContent}」が平均線の札に重なる`);
    }
  }
  return bad;
});

const app = await launch();
try {
  for (const view of VIEWS) {
    console.log(`--- ${view}`);
    const p = await app.newPage("light", parseView(view), { screen: "dash" });
    p.on("pageerror", (e) => errors.push(`${view}: ${e.message}`));
    await waitDash(p); await sleep(300);
    await p.evaluate((l) => Dashboard._setLayout(l), LONGTERM_LAYOUT); await sleep(500); await waitDash(p); await sleep(800);

    // ① 長期推移の形と数
    let c = await chartNow(p, "lt");
    const pastLabels = [...new Set(c.keys.filter((k) => k.rs).map((k) => k.span))];
    check(`① 過去の年の棒が 2 本（${pastLabels.join("・")}）・月の目盛り 12・平均線 2 本`, pastLabels.length === 2 && /2024/.test(pastLabels[0]) && /2025/.test(pastLabels[1])
      && c.ticks.filter((t) => /^\d+月/.test(t)).length === 12 && c.avg.length === 2, { pastLabels, ticks: c.ticks, avg: c.avg });
    const tot = await rowTotals(p, "lt");
    const yearKeys = c.keys.find((k) => k.span === pastLabels[1]).rs.map((r) => r[0]);
    const want = yearKeys.reduce((a, k) => a + ((tot[k] || [])[0] || 0), 0) / yearKeys.length;
    const shown = c.keys.filter((k) => k.span === pastLabels[1]).reduce((a, k) => a + k.v, 0);
    check(`① ${pastLabels[1]}の棒（積み上げの計 ${shown.toFixed(2)}）＝答えのセルの ${yearKeys.length} か月の計 ÷ ${yearKeys.length}（${want.toFixed(2)}）`, near(shown, want), { shown, want, yearKeys });

    // ② 年の棒を押すと明細（その年の月の行を全部）
    const seg = `${P("lt")} .lt-bar.is-past[data-dr]`;
    const segs = await p.$$(seg); await segs[segs.length - 1].click(); await waitDrill(p).catch(() => {}); await sleep(300);
    let d = await drillText(p);
    check(`② 年の棒を押すと明細: 確かめ「${d.ok.slice(0, 40)}」・パンくず「${d.tab.slice(0, 30)}」`, /パネルと同じ/.test(d.ok) && /月平均/.test(d.ok) && /2025/.test(d.tab), d);
    await closeDrill(p); await sleep(200);

    // ③ 積み上げ ⇄ 合計
    await p.click(`${P("lt")} [data-db-flat="1"]`); await sleep(700);
    const f = await chartNow(p, "lt");
    const flatPast = f.keys.filter((k) => k.span === pastLabels[1]);
    check(`③ 「合計」: 年の棒は 1 本（${flatPast.length}）で、数は積み上げの計と同じ（${flatPast[0] && flatPast[0].v.toFixed(2)}）`, flatPast.length === 1 && near(flatPast[0].v, shown), flatPast);
    const dirty = await p.evaluate(() => Dashboard._dirty());
    check("③ 合計にしても、保存していない変更にならない（一時的）", !dirty, dirty);
    const mon = `${P("lt")} .lt-bar:not(.is-past)[data-dr]`;
    await (await p.$(mon)).click(); await waitDrill(p).catch(() => {}); await sleep(300);
    d = await drillText(p);
    check(`③ 合計の月の棒を押すと明細: 「${d.ok.slice(0, 40)}」`, d.st.tabs[d.st.cur] && d.st.tabs[d.st.cur].check && d.st.tabs[d.st.cur].check.same === true, d);
    await closeDrill(p); await sleep(200);
    await p.click(`${P("lt")} [data-db-flat="0"]`); await sleep(700);
    c = await chartNow(p, "lt");
    check("③ 「積み上げ」で戻る（年の棒が設備ごとに積まれる）", c.keys.filter((k) => k.span === pastLabels[1]).length > 1, c.keys.length);
    const bb = await (await p.$(`${P("lt")} .dp-chart`)).boundingBox();
    await p.mouse.click(bb.x + bb.width / 2, bb.y + 20, { button: "right" });
    await p.waitForSelector(".tpa-menu button", { timeout: 10000 }).catch(() => {}); await sleep(150);
    const item = await p.evaluate(() => [...document.querySelectorAll(".tpa-menu button")].map((b) => b.textContent).find((t) => t.includes("積み上げを一時的に合計にする")) || "");
    check("③ 右クリックのメニューに「積み上げを一時的に合計にする」", !!item, item);
    await p.keyboard.press("Escape"); await sleep(150);

    // ④ 設備の実力
    const cap = await chartNow(p, "cap"), ct = await p.evaluate(() => { const a = Dashboard._state().answers.cap; const o = {}; for (const x of a.cells || []) if (!x.c.length && x.r.length === 1) o[x.r[0]] = x.v; return { o, ms: a.measures.map((m) => m.agg + ":" + (m.base || "")) }; });
    const iL = ct.ms.indexOf("lots:"), iD = ct.ms.indexOf("base:換算稼働日");
    const monthKeys = cap.keys.filter((k) => k.rs.length === 1);      // 月の棒（過去の年の棒は月の集まり）
    const bad4 = monthKeys.filter((k) => { const ym = k.rs[0][0], v = ct.o[ym]; return !v || !near(k.v, v[iL] / v[iD]); });
    check(`④ 日量の月の棒（${monthKeys.length} 本）＝その月のロット数 ÷ 換算稼働日`, monthKeys.length >= 3 && iL >= 0 && iD >= 0 && !bad4.length, { bad4, ms: ct.ms });
    const capMonths = monthKeys.map((k) => k.span);
    check(`⑧ 設備の実力は 1〜5 月にも棒がある（${capMonths.join("・")}）`, ["1月", "2月", "3月", "4月", "5月"].every((x) => capMonths.includes(x)) && cap.past >= 1, { capMonths, past: cap.past });
    let ce = await chartNow(p, "capEq");
    const eqs = new Set(ce.keys.map((k) => JSON.stringify(k.c)));
    check(`④ 設備ごと: 設備ごとに並べる（${eqs.size} 台）・平均線は引かない`, eqs.size >= 2 && !ce.avg.length, { eqs: [...eqs], avg: ce.avg });
    await p.click(`${P("capEq")} [data-db-flat="1"]`); await sleep(700);
    ce = await chartNow(p, "capEq");
    check("④ 「全体」で 1 系列・平均線が出る", new Set(ce.keys.map((k) => JSON.stringify(k.c))).size === 1 && ce.avg.length >= 1, ce);
    await p.click(`${P("capEq")} [data-db-flat="0"]`); await sleep(500);

    // ⑦ 区画の中だけの平均線と札
    const zone = await p.evaluate((sel) => {
      const svg = document.querySelector(`${sel} .dp-chart svg`), sep = svg.querySelector(".lt-sep"), sx = +sep.getAttribute("x1");
      const past = svg.querySelector(".lt-avg-past"), cur = svg.querySelector(".lt-avg-cur");
      const pb = [...svg.querySelectorAll(".lt-avgbox")].find((b) => b.getAttribute("stroke") === past.getAttribute("stroke"));
      return { sx, pastX2: +past.getAttribute("x2"), curX1: +cur.getAttribute("x1"), box: pb && [+pb.getAttribute("x"), +pb.getAttribute("x") + +pb.getAttribute("width")] };
    }, P("lt"));
    check(`⑦ 過去の平均線と札は区切り（x=${Math.round(zone.sx)}）の左・今年の線は右`, Math.abs(zone.pastX2 - zone.sx) < 1 && Math.abs(zone.curX1 - zone.sx) < 1 && zone.box && zone.box[1] <= zone.sx, zone);
    const leg = await p.evaluate((sel) => { const el = document.querySelector(sel); const L = el.querySelector(".dp-legend"), C = el.querySelector(".dp-chart");
      return { names: L ? L.textContent : "", below: !!(L && C && L.getBoundingClientRect().top >= C.getBoundingClientRect().bottom - 1) }; }, P("capEq"));
    check("⑦ 設備ごとのパネルの凡例は図の下に、4 台の名前（低いパネルでも消えない）", leg.below && ["CR1", "CR2", "L-1", "L-2"].every((x) => leg.names.includes(x)), leg);
    await p.click(`${P("lt")} [data-db-flat="1"]`); await p.click(`${P("capEq")} [data-db-flat="1"]`); await sleep(800);
    const fnote = await p.evaluate(() => ["lt", "capEq"].map((id) => { const n = document.querySelector(`#dashGrid .db-p[data-id="${id}"] .db-flatnote`);
      return { t: n?.textContent || "", inSub: !!n?.closest(".db-psub"), cut: n ? n.getBoundingClientRect().right > n.closest(".db-p").getBoundingClientRect().right : true }; }));
    check(`⑧ 合計・全体で見ている間の言葉は、高い図も低い図も添え書きの行に全文（${fnote.map((x) => x.t).join("・")}）`,
      /合計で表示中（一時的）/.test(fnote[0].t) && /全体で表示中（一時的）/.test(fnote[1].t) && fnote.every((x) => x.inSub && !x.cut), fnote);
    const lk2 = await looks(p); check("⑥ 合計で見ている間も、図の字・札が図の中・札が重ならない", !lk2.length, lk2);
    await p.click(`${P("lt")} [data-db-flat="0"]`); await p.click(`${P("capEq")} [data-db-flat="0"]`); await sleep(600);
    // ⑥ 見た目
    const lk = await looks(p); check("⑥ 図の字・平均線の札が図の中・札が重ならない", !lk.length, lk);
    // ⑧ 色: 凡例の印の色（設備 → 色）。8 色は見分けやすく、同じ設備は上と右下で同じ色
    const legC = (id) => p.evaluate((sel) => Object.fromEntries([...document.querySelectorAll(`${sel} .pv-legend > span`)].filter((x) => !x.querySelector("i.is-line"))
      .map((x) => [x.textContent.trim().normalize("NFKC").toUpperCase(), getComputedStyle(x.querySelector("i")).backgroundColor])), P(id));
    const cLt = await legC("lt"), cEq = await legC("capEq");
    const rgb = (t) => (t.match(/\d+(\.\d+)?/g) || []).slice(0, 3).map(Number);
    const lab = ([r, g, b]) => { const f = (c) => { c /= 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; }; const [R, G, B] = [f(r), f(g), f(b)];
      const l = Math.cbrt(0.4122214708 * R + 0.5363325363 * G + 0.0514459929 * B), m = Math.cbrt(0.2119034982 * R + 0.6806995451 * G + 0.1073969566 * B), q = Math.cbrt(0.0883024619 * R + 0.2817188376 * G + 0.6299787005 * B);
      return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * q, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * q, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * q]; };
    const ltCols = Object.values(cLt).map((c) => lab(rgb(c)));
    let minD = 9;
    for (let i = 0; i < ltCols.length; i++) for (let k = i + 1; k < ltCols.length; k++) { const a = ltCols[i], b = ltCols[k]; minD = Math.min(minD, Math.hypot(0.3 * (a[0] - b[0]), a[1] - b[1], a[2] - b[2])); }
    check(`⑧ 積み上げの ${ltCols.length} 色は見分けやすい（いちばん近い 2 色の距離 ${minD.toFixed(3)} > 0.05）`, ltCols.length >= 6 && minD > 0.05, cLt);
    const same = Object.keys(cEq).filter((k) => cLt[k]).map((k) => [k, cLt[k] === cEq[k]]);
    check(`⑧ 同じ設備は上と右下で同じ色（${same.map(([k, ok]) => `${k}${ok ? "" : "✗"}`).join("・")}）`, same.length >= 3 && same.every(([, ok]) => ok), { cLt, cEq });
    // ⑧ 棒の上の数の字に平均線が掛からない（どのパネルも）
    const cross = await p.evaluate(() => { const bad = [];
      for (const svg of document.querySelectorAll("#dashGrid .db-p svg")) for (const t of svg.querySelectorAll("text.lt-vl")) {
        const r = t.getBoundingClientRect();
        for (const l of svg.querySelectorAll("line.lt-avg")) { const q = l.getBoundingClientRect(), y = (q.top + q.bottom) / 2;
          if (q.left < r.right - 2 && r.left + 2 < q.right && y > r.top + 2 && y < r.bottom - 2) bad.push(`${svg.closest(".db-p").dataset.id}: ${t.textContent}`); }
      } return bad; });
    check("⑧ 棒の上の数の字に平均線が掛からない", !cross.length, cross);

    // ⑤ 書式: 年度・平均線なし
    if (view === VIEWS[0]) {
      await setFmt(p, "lt", { lt: { span: "fy", fy: 4 } });
      c = await chartNow(p, "lt");
      const fy = [...new Set(c.keys.filter((k) => k.rs).map((k) => k.span))];
      check(`⑤ 年度（4 月から）: 過去の棒「${fy.join("・")}」・今年度の見出し「${c.grp.join("・")}」`, fy.length >= 1 && fy.every((t) => /年度/.test(t)) && c.grp.some((t) => /年度/.test(t)), { fy, grp: c.grp });
      await setFmt(p, "lt", { lt: { avg: "none" } });
      c = await chartNow(p, "lt");
      check("⑤ 平均線「なし」で線が消える", !c.avg.length, c.avg);
    }
    // ⑨ 期間の年の数・見出しの式（最初の大きさだけ）
    if (view === VIEWS[0]) {
      const layOf = (f) => { const l = JSON.parse(JSON.stringify(LONGTERM_LAYOUT)); f(l.panels.find((x) => x.id === "lt")); return l; };
      const setLay = async (l) => { await p.evaluate((x) => Dashboard._setLayout(x), l); await sleep(500); await waitDash(p); await sleep(700); };
      const pastTicks = async () => (await chartNow(p, "lt")).ticks.filter((t) => /^\d{2,4}年/.test(t));
      for (const n of [3, 5]) {
        await setLay(layOf((x) => { x.period.n = n; }));
        const t = await pastTicks();
        const lm = await p.evaluate(() => { const a = Dashboard._state().answers.lt; return new Set((a.cells || []).filter((c) => c.r.length === 1).map((c) => c.r[0].slice(0, 4))).size - 1; });
        const none = (await chartNow(p, "lt")).none;
        check(`⑨ 直近 ${n} 年: 過去の年の目盛りが ${n - 1} つ（${t.join("・")}）・データの無い ${none} 年は「なし」・「0か月」と出さない`, t.length === n - 1 && none === n - 1 - lm && !t.some((x) => /0か月/.test(x)), { t, none, dataYears: lm });
      }
      const texts = () => p.evaluate((sel) => { const el = document.querySelector(sel);
        return { title: el.querySelector(".db-ph h3")?.textContent || "", legend: [...el.querySelectorAll(".pv-legend > *")].map((x) => x.textContent).join("｜"), svg: [...el.querySelectorAll("svg text, svg title")].map((x) => x.textContent).join("｜") }; }, P("lt"));
      await setLay(layOf((x) => { x.title = ""; x.body.cols = []; }));
      const hid = await texts();
      check(`⑨ 式を出さない値: 題「${hid.title}」・凡例「${hid.legend.slice(0, 60)}」・図の字に「÷」が無い`, /重量の合計/.test(hid.title) && /重量の合計/.test(hid.legend) && ![hid.title, hid.legend, hid.svg].some((x) => /÷/.test(x)), hid);
      await setLay(layOf((x) => { x.title = ""; x.body.cols = []; delete x.body.measures[0].hideExpr; }));
      const shownX = await texts();
      check(`⑨ 式を出す値: 題「${shownX.title}」・凡例に「÷1000」が出る`, /÷1000/.test(shownX.title) && /÷1000/.test(shownX.legend), shownX);
      // 組む所で新しく式を当てる → 見出しは「出さない」が既定
      await setLay(layOf((x) => { x.title = ""; x.body.cols = []; delete x.body.measures[0].expr; delete x.body.measures[0].hideExpr; }));
      if (!(await p.$("#dashScreen.is-edit"))) { await p.click("[data-db-editmode]"); await sleep(300); }
      await p.focus(P("lt")); await p.keyboard.press("Enter");
      await p.waitForSelector("#deFields .pv-f"); await waitDash(p); await sleep(300);
      const CIN = "#dbEditor [data-pc-in=\"0\"]";
      await p.evaluate((s) => { const pn = document.querySelector(s)?.closest(".de-pane"); if (pn && pn.hidden) document.querySelector(`[data-de-pane="${pn.dataset.pane}"]`)?.click(); }, CIN);
      await p.fill(CIN, ""); await p.type(CIN, "÷1000"); await sleep(1300); await waitDash(p); await sleep(500);
      const def = await p.evaluate(() => ({ on: document.querySelector('#dbEditor [data-pc-head="1"][data-pc-hi="0"]')?.getAttribute("aria-checked"),
        title: document.querySelector('#dashGrid .db-p[data-id="lt"] .db-ph h3')?.textContent || "" }));
      check(`⑨ 新しく式を当てた値は、見出しの「出さない」が既定（題「${def.title}」）`, def.on === "true" && !/÷/.test(def.title), def);
      await p.click("[data-de-cancel]").catch(() => {}); await sleep(300);
    }
    // ⑩ 見るもの（数の確かめは最初の大きさだけ。見た目は 3 つの大きさで）
    {
      await p.evaluate((x) => Dashboard._setLayout(x), CAPKIND_LAYOUT); await sleep(500); await waitDash(p); await sleep(700);
      if (!(await p.$("#dashScreen.is-edit"))) { await p.click("[data-db-editmode]"); await sleep(300); }
      await p.focus(P("ck")); await p.keyboard.press("Enter"); await p.waitForSelector("#deFields .pv-f"); await waitDash(p); await sleep(900);
      const now = () => p.evaluate(() => { const x = DashEditor._panel(); return { visual: x.visual, meas: x.body.measures.map((m) => m.agg === "base" ? `÷${m.base}` : m.agg), per: ((x.fmt || {}).lt || {}).per || "",
        per0: !!document.querySelector("#dbEditor [data-de-per]"), addb: !!document.querySelector("#dbEditor [data-de-addbase]"), ex: !!document.querySelector("#dbEditor .cp-ex") }; });
      let s0 = await now();
      check(`⑩ 前の版の割る数（期間の日数）の長期推移は「暦日あたり」に移る（${s0.visual}・${s0.meas.join(" ")}）`, s0.visual === "capacity" && s0.meas.join(" ") === "sum ÷期間の日数" && s0.per === "cal", s0);
      check("⑩ 長期推移の間は「÷ 基準」「＋ 基準の数を値に」「見本から組む」を出さない", !s0.per0 && !s0.addb && !s0.ex, s0);
      const lk0 = await looks(p); check("⑩ 暦日あたり: 図の字・札が図の中・棒の上の数が札に重ならない", !lk0.length, lk0);
      const pick = async (k) => {
        await p.click(`#dbEditor [data-de-ltkind="${k}"]`);
        await sleep(500); await waitDash(p); await sleep(900);
      };
      /** 今年の月の棒の数と、答えのセル（行の計）の 出来高 ÷ 割る数 */
      const bars = () => p.evaluate((sel) => {
        const a = Dashboard._state().answers.ck, y = a.cells.map((c) => c.r[0] || "").sort().pop().slice(0, 4), el = document.querySelector(sel);
        const shown = Object.fromEntries([...el.querySelectorAll(".lt-bar[data-dr]")].map((r) => JSON.parse(r.dataset.dr))
          .map((k) => (k.rs && k.rs.length === 1 ? [String(k.rs[0][0]), k.v] : k.rs ? null : [String(k.r[0]), null])).filter((x) => x && x[0].startsWith(y)));
        const want = {}; for (const c of a.cells) if (c.r.length === 1 && !c.c.length && c.r[0].startsWith(y)) want[c.r[0]] = c.v.length > 1 ? (c.v[1] ? c.v[0] / c.v[1] : null) : c.v[0];
        return { shown, want };
      }, P("ck"));
      const BASE = { day: "換算稼働日", shift: "稼働直", wday: "稼働日", cal: "期間の日数" }, seen = {};
      for (const k of view === VIEWS[0] ? ["wday", "day", "shift", "cal", "sum"] : []) {
        await pick(k);
        const st = await now(), b = await bars(), months = Object.keys(b.want);
        // 量（月平均）の月の棒の鍵は数を持たない（その月のセルの鍵）ので、棒がある事だけ見る
        const bad = months.filter((m) => !(m in b.shown) || (k !== "sum" && !near(b.shown[m], b.want[m])));
        seen[k] = months.map((m) => b.shown[m]);
        const meas = k === "sum" ? "sum" : `sum ÷${BASE[k]}`;
        check(`⑩ 見るもの ${k}: 値は「${st.meas.join(" ")}」・形 ${st.visual}・今年の月の棒 ${months.length} 本＝出来高 ÷ 割る数`,
          st.meas.join(" ") === meas && st.visual === (k === "sum" ? "longterm" : "capacity") && months.length >= 3 && !bad.length, { st, bad: bad.map((m) => [m, b.shown[m], b.want[m]]) });
      }
      if (view === VIEWS[0]) check("⑩ 割る数を替えると棒の数が変わる（稼働日あたり ≠ 暦日あたり）", JSON.stringify(seen.wday) !== JSON.stringify(seen.cal), { wday: seen.wday, cal: seen.cal });
      await p.click("[data-de-cancel]").catch(() => {}); await sleep(300);
    }
    await p.context().close();
  }
  check("頁のエラーが無い", !errors.length, errors);
} finally {
  await app.close();
}
console.log(fails.length ? `NG ${fails.length} 件` : "OK すべて");
process.exit(fails.length ? 1 : 0);
