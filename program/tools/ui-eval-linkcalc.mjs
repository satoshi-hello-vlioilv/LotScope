// 評価関数（開発用）: 違うデータどうしの計算（版 3.183.0。不良率 ＝ ① 不良本数 ÷ ② 作業本数）を、本物の画面で組んで確かめる。
//   node program/tools/ui-eval-linkcalc.mjs
// 画面の数は、データごとにサーバーへ直接問い合わせた答えから、ここで計算し直した数と突き合わせる（窓の計算の答えを写さない）。
// ① 1 つのデータのパネルで「計算する」を押すだけで、2 つ目に違うデータが同じ日付の単位で入り、率の線と等式が出る
// ② 月ごとの率 ＝ データごとの月の数の割り算・計 ＝ どちらのデータもある月だけの計どうしの割り算（計に使った数も画面に出る）
// ③ 計算の種類（差・1つあたり）・小数の桁・名前・計算だけ／元の数も・式で書く（かっこ・3 つ）・読めない式は前の式のまま・札で入れる
// ④ 日付の単位が違うと知らせ、1 押しでそろう ⑤ データを左右に動かす・外すと、式の番号が付いていく（外したデータの計算は選び直し）
// ⑥ 当てて保存の形（組み）が窓の確かめを通り、開き直しても同じ・数字の形は率が大きい数・明細が開く
// ⑦ データ 4 つでも凡例が切れず、数が日付に重ならない ⑧ 負の答え（差）が 0 の線の下に出る・書きかけの計算を残して当てると知らせる
// 頁の誤りが無いこと。全部合えば終了コード 0。
import { launch, sleep, parseView, waitDash, STATES } from "./ui-harness.mjs";

const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${JSON.stringify(got ?? null).slice(0, 500)}`}`); if (!ok) fails.push(name); };
const near = (a, b) => typeof a === "number" && typeof b === "number" && Math.abs(a - b) < 1e-6 * Math.max(1, Math.abs(b));
const W = '#dashGrid .db-p[data-id="workDays"]';
const settle = async (p, ms = 500) => { await sleep(ms); await waitDash(p); await sleep(250); };
const click = (p, sel) => p.evaluate((s) => { const e = document.querySelector(s); e.focus(); e.click(); }, sel);
const pick = async (p, sel, v) => { await p.evaluate(([s, x]) => { const e = document.querySelector(s); e.focus(); e.value = x; e.dispatchEvent(new Event("change", { bubbles: true })); }, [sel, v]); await settle(p); };
const panel = (p) => p.evaluate(() => DashEditor._panel());
const answer = (p) => p.evaluate(() => Dashboard._state().answers.workDays);
const out = (p, id) => p.evaluate((x) => (document.querySelector(`[data-lc-out="${x}"]`) || {}).textContent, id);
const ask = (p, x) => p.evaluate(async (y) => (await fetch("/api/dashboard/query", TPA.json("POST", { panel: y }))).json(), x);
/** データ 1 つだけの数（軸の値 → 数） */
async function side(p, s) {
  const d = await ask(p, { id: "x", visual: "none", source: s.source, equip: s.equip || "", equips: s.equips || [], filters: s.filters || [], search: "", period: s.period, basis: s.basis || "work", body: { rows: [s.key], cols: [], measures: [s.measure], grand: true } });
  return new Map((d.cells || []).filter((c) => c.r.length).map((c) => [c.r[0].replace(/^\D*(?=\d{4}-)/, ""), c.v[0]]));
}
const rate = (a, b) => (a == null || !b ? null : (a / b) * 100);

const app = await launch(), errors = [];
try {
  const p = await app.newPage("light", parseView("1728x1152"), { screen: "dash" });
  p.on("pageerror", (e) => errors.push(e.message));
  await click(p, "[data-db-editmode]"); await sleep(400);
  await p.evaluate(async () => {                                  // 出発点: 品質データの月ごとの本数（1 つのデータ）
    const src = (await (await fetch("/api/dashboard/sources")).json()).items, q = src.find((x) => x.key !== "work" && /品質|異常/.test(x.name));
    const f = (await (await fetch("/api/dashboard/fields", TPA.json("POST", { source: q.key }))).json()).fields, day = f.find((x) => x.date).column;
    const l = Dashboard._layout(), x = l.panels.find((y) => y.id === "workDays");
    Object.assign(x, { title: "", visual: "time", source: q.key, equip: "", equips: [], filters: [], period: { column: day, kind: "months", n: 6 }, body: { rows: [{ column: day, part: "ym" }], cols: [], measures: [{ agg: "lots" }] } });
    ["esplit", "egroup", "fmt", "calc"].forEach((k) => delete x[k]); Dashboard._setLayout(l);
  });
  await settle(p); await p.focus(W); await p.keyboard.press("Enter"); await p.waitForSelector("[data-de-linkmode]"); await settle(p);

  // ①
  await click(p, '[data-de-linkmode][value="calc"]'); await settle(p, 1500);
  let x = await panel(p);
  check("① 1 押しで、違うデータ 2 つが同じ日付の単位・同じ長さの期間で合う", x.link && x.link.sides.length === 2 && x.link.sides[1].source === "work" && x.link.sides.every((s) => s.key.part === "ym" && s.period && s.period.kind === "months"), x.link);
  check("① 率の計算が 1 つ入る", x.link.calcs && x.link.calcs.length === 1 && x.link.calcs[0].expr === "①÷②" && x.link.calcs[0].pct === true, x.link.calcs);
  // ②
  const A = await side(p, x.link.sides[0]), B = await side(p, x.link.sides[1]);
  const verify = async (name, f, k = 0) => {
    const d = await answer(p), j = d.measures.findIndex((m) => m.role === "calc" && m.calc === k), rows = d.cells.filter((c) => c.r.length);
    const bad = rows.map((c) => [c.r[0], c.v[j], f(A.get(c.r[0]) ?? null, B.get(c.r[0]) ?? null)]).filter(([, g, w]) => !(g == null && w == null) && !near(g, w));
    check(name, rows.length > 3 && !bad.length, bad); return d;
  };
  let d = await verify("② 月ごとの率が、データごとの月の数の割り算と同じ", rate);
  const both = [...A.keys()].filter((k) => B.has(k)), sum = (m) => both.reduce((s, k) => s + (m.get(k) || 0), 0), a = sum(A), b = sum(B);
  check("② 期間のずれを含む試しのデータである（片方だけの月がある）", [...A.keys()].some((k) => !B.has(k)), [...A.keys()]);
  const grand = (y) => y.cells.find((c) => !c.r.length).v;
  check("② 計は、両方ある月だけの計どうしの割り算", near(grand(d)[2], rate(a, b)), [grand(d), a, b]);
  check("② 計に使った数と答えが等式に出る", (await out(p, "v0-0")) === a.toLocaleString("ja-JP") && (await out(p, "v1-0")) === b.toLocaleString("ja-JP") && (await out(p, "ans-0")) === `${rate(a, b).toFixed(1)}%`, [await out(p, "v0-0"), await out(p, "ans-0")]);
  check("② そろわない月の訳が出る", /の計（.*②が無い）/.test(await out(p, "why-0")), await out(p, "why-0"));
  // ③
  await pick(p, '[data-lc-kind="0"]', "diff"); await verify("③ 差にすると、月ごとに ①−②", (m, n) => (m == null || n == null ? null : m - n));
  check("③ 名前も差に替わる", (await panel(p)).link.calcs[0].name === "差", (await panel(p)).link.calcs);
  await pick(p, '[data-lc-kind="0"]', "per"); await verify("③ 1つあたりは % にしない", (m, n) => (m == null || !n ? null : m / n));
  await pick(p, '[data-lc-kind="0"]', "rate"); await pick(p, '[data-lc-dec="0"]', "2");
  check("③ 小数の桁が等式に効く", (await out(p, "ans-0")) === `${rate(a, b).toFixed(2)}%`, await out(p, "ans-0"));
  await p.click('[data-lc-name="0"]'); await p.keyboard.press("Control+A"); await p.keyboard.type("不良率"); await settle(p, 700);
  check("③ 名前を打つ間、欄の焦点が残り、グラフの凡例に出る", (await p.evaluate(() => document.activeElement.dataset.lcName)) === "0" && /不良率/.test(await p.$eval(`${W} .dp-legend`, (e) => e.textContent)), await p.$eval(`${W} .dp-legend`, (e) => e.textContent));
  await click(p, '[name="de-lconly"][value="only"]'); await settle(p);
  check("③ 計算だけを出す", (await answer(p)).measures.length === 1, (await answer(p)).measures);
  await click(p, '[name="de-lconly"][value=""]'); await settle(p);
  await pick(p, '[data-lc-kind="0"]', "raw"); await p.click('[data-lc-text="0"]'); await p.keyboard.press("Control+A"); await p.keyboard.type("①÷(①+②)"); await settle(p, 800);
  await verify("③ 式で書く（かっこ）", (m, n) => (m == null || n == null ? null : rate(m, m + n)));
  check("③ 打つ間、式の欄の焦点と字が残る", (await p.$eval('[data-lc-text="0"]', (e) => [document.activeElement === e, e.value].join())) === "true,①÷(①+②)", await p.$eval('[data-lc-text="0"]', (e) => e.value));
  await p.keyboard.press("Backspace"); await settle(p, 800);
  check("③ 読めない式は知らせ、前の式のまま出す", /かっこ/.test(await out(p, "why-0")) && (await panel(p)).link.calcs[0].expr === "①÷(①＋②)" && !!(await p.$("[data-lc-band].is-bad")), [await out(p, "why-0"), (await panel(p)).link.calcs]);
  await p.keyboard.press("Control+A"); await p.click('[data-lc-key="②"]'); await p.click('[data-lc-key="÷"]'); await p.click('[data-lc-key="①"]'); await settle(p, 800);
  await verify("③ 札で式を入れる（②÷①）", (m, n) => (n == null || !m ? null : rate(n, m)));
  await pick(p, '[data-lc-kind="0"]', "rate");
  check("③ 式から率の札へ戻す", (await panel(p)).link.calcs[0].expr === "②÷①" && !!(await p.$('[data-lc-side="0"]')), (await panel(p)).link.calcs);
  await pick(p, '[data-lc-side="0"][data-k="0"]', "①"); await pick(p, '[data-lc-side="0"][data-k="1"]', "②");
  await verify("③ データを選び直す", rate);
  // ④
  await click(p, '[data-de-tab="1"]'); await settle(p, 900);
  await p.evaluate(() => { const l = DashEditor._panel(); return l; });
  const part = await p.$('#deSent select[data-de-part]'); if (part) { await part.selectOption(""); await settle(p); }
  await click(p, '[data-de-tab="-1"]'); await settle(p);
  check("④ 日付の単位が違うと知らせる", !!part && !!(await p.$("[data-lc-cut]")) && /そろう日付がありません/.test(await out(p, "why-0")), [!!part, await out(p, "why-0")]);
  if (await p.$("[data-lc-cut]")) { await click(p, "[data-lc-cut]"); await settle(p); }
  await verify("④ 1 押しで年月にそろう", rate); check("④ 知らせが消える", !(await p.$("[data-lc-cut]")));
  // ⑤
  await click(p, "[data-de-gadd]"); await settle(p, 1200); await click(p, '[data-de-tab="0"]'); await settle(p); await click(p, '[data-de-gmove="1"]'); await settle(p); await click(p, '[data-de-tab="-1"]'); await settle(p);
  check("⑤ データを動かすと、式の番号が付いていく", (await panel(p)).link.calcs[0].expr === "②÷①", (await panel(p)).link.calcs);
  await verify("⑤ 動かしても答えは同じ", rate);
  await click(p, '[data-de-tab="0"]'); await settle(p); await click(p, "[data-de-gdel]"); await settle(p); await click(p, '[data-de-tab="-1"]'); await settle(p);
  check("⑤ 外したデータの計算は、選び直すまで出さない", !((await panel(p)).link.calcs || []).length && !!(await p.$('[data-lc-side="0"].is-bad')) && !!(await p.$(".de-tabbad")), (await panel(p)).link);
  await pick(p, '[data-lc-side="0"][data-k="1"]', "②");
  check("⑤ 選び直すと戻る", ((await panel(p)).link.calcs || [])[0]?.expr === "①÷②", (await panel(p)).link.calcs);
  // ⑥
  const last = await answer(p); await click(p, '[data-de-vis="kpi"]').catch(() => {}); if (!(await p.$(`${W} .dp-kpi`))) { await click(p, "[data-de-formmore]"); await sleep(300); await click(p, '[data-de-vis="kpi"]'); } await settle(p);
  const big = await p.$eval(`${W} .dp-num`, (e) => e.textContent.trim()).catch((e) => e.message), jc = last.measures.findIndex((m) => m.role === "calc");
  const gv = grand(last)[jc];
  check("⑥ 数字の形は、率を大きい数で出す", gv == null ? big === "–" : big.startsWith(gv.toFixed(2)) && big.includes("%"), [big, gv]);
  await click(p, "[data-de-apply]"); await settle(p);
  x = await p.evaluate(() => Dashboard._layout().panels.find((y) => y.id === "workDays"));
  const saved = await p.evaluate(async (l) => { const r = await fetch("/api/dashboard/query", TPA.json("POST", { panel: l })); return r.status; }, x);
  await p.focus(W); await p.keyboard.press("Enter"); await p.waitForSelector("[data-lc-band]", { timeout: 8000 }).catch(() => {}); await settle(p);
  check("⑥ 当てて開き直しても、同じ計算が出る", saved === 200 && JSON.stringify((await panel(p)).link.calcs) === JSON.stringify(x.link.calcs) && !!(await p.$("[data-lc-band]")), [saved, x.link.calcs]);
  await click(p, '[data-de-linkmode][value="one"]'); await settle(p);
  check("⑥ 1 つのデータへ戻せる", !(await panel(p)).link, await panel(p));
  // ⑧ 負の答え（差）も描ける: 0 の線から下へ、描く所の中に入り、左右の 0 が同じ高さ。書きかけの計算を残して当てると知らせる
  const q = await app.newPage("light", parseView("1728x1152"), { screen: "dash" }); q.on("pageerror", (e) => errors.push(e.message));
  await STATES.find((s) => s[0] === "dash-linkcalc")[1](q); await settle(q); await pick(q, '[data-lc-kind="0"]', "diff");
  const plot = () => q.evaluate((w) => {
    const svg = document.querySelector(`${w} svg[role=img]`), ax = svg.querySelector(".pv-axis"), tick = [...svg.querySelectorAll("text.pv-ax")];
    const zero = tick.filter((e) => e.textContent === "0").map((e) => +e.getAttribute("y") - 4), y0 = +ax.getAttribute("y1");
    const pts = [...svg.querySelectorAll("circle")].map((e) => [+e.getAttribute("cy"), e.textContent]), rects = [...svg.querySelectorAll("rect")].map((e) => [+e.getAttribute("y"), +e.getAttribute("height"), e.textContent]);
    return { h: +svg.getAttribute("height"), y0, zero, neg: [...pts, ...rects.map((r) => [r[0] + r[1], r[2]])].filter((x) => /: (差 )?-/.test(x[1])).map((x) => x[0]), pos: pts.filter((x) => !/ -/.test(x[1])).map((x) => x[0]) };
  }, W);
  for (const only of ["", "only"]) {
    await click(q, `[name="de-lconly"][value="${only}"]`); await settle(q); const g = await plot();
    check(`⑧ 差（負）が 0 の線より下・描く所の中に出る（${only ? "計算だけ" : "元の数も"}）`, g.neg.length > 3 && g.neg.every((y) => y > g.y0 + 0.5 && y < g.h - 14) && g.pos.every((y) => y <= g.y0 + 0.5) && g.zero.length === (only ? 1 : 2) && g.zero.every((y) => Math.abs(y - g.y0) < 1), g);
  }
  await click(q, "[data-de-formmore]"); await sleep(300); await click(q, '[data-de-vis="column"]'); await settle(q);
  const col = await plot(); check("⑧ 縦棒でも、負の棒が 0 の線から下に出る", col.neg.length > 3 && col.neg.every((y) => y > col.y0 + 0.5), col);
  // ⑨ 値を 1 つしか描けない形は計算を描き、そう書く（元の数だけを描いて、見たい率が黙って消えない）。数字の形で並べる元の数は、引いて合う数
  for (const k of ["column", "bar", "lollipop", "waterfall"]) {
    await click(q, `[data-de-vis="${k}"]`); await settle(q);
    const g = await q.evaluate((w) => ({ tips: [...document.querySelectorAll(`${w} svg[role=img] title`)].map((e) => e.textContent).join(" "), note: document.querySelector('[data-lc-out="graph"]').textContent }), W);
    const a = await answer(q), ms = ((a.d || a).measures || []).map((m) => m.role);
    check(`⑨ ${k} は計算を描き、そう書く`, ms.join() === "calc" && /計算だけを描きます/.test(g.note), [ms, g]);
  }
  await click(q, '[data-de-vis="control"]'); await settle(q);
  const ink = await q.evaluate((w) => [...document.querySelectorAll(`${w} svg[role=img] path, ${w} svg[role=img] polyline, ${w} svg[role=img] circle`)].map((e) => [e.tagName, getComputedStyle(e).stroke, getComputedStyle(e).fill]), W);
  check("⑨ 管理図の線と点に色がある", ink.length > 3 && ink.every((x) => x[1] !== "none" || x[2] !== "none"), ink);
  await click(q, '[data-de-vis="donut"]'); await settle(q);
  check("⑨ ドーナツは計算を描けないと言う", /計算（率・差など）を描けません/.test(await out(q, "graph")) && /計算（率・差など）の「差」を描けません/.test(await q.evaluate((w) => document.querySelector(w).textContent, W)) && !(await q.$('.de-vfit [data-de-vis="longterm"]')), await out(q, "graph"));
  await click(q, '[data-de-vis="kpi"]'); await click(q, '[name="de-lconly"][value=""]'); await settle(q);
  const nums = await q.evaluate((w) => [...document.querySelectorAll(`${w} .dp-kpi b`)].map((e) => +e.textContent.replace(/[^\d.-]/g, "")), W);
  check("⑨ 数字の形: 差 ＝ 並べた元の数どうしの引き算", nums.length === 3 && nums[0] === nums[1] - nums[2], nums);
  await click(q, '[data-de-vis="time"]'); await settle(q);
  await pick(q, '[data-lc-kind="0"]', "raw"); await q.click('[data-lc-text="0"]'); await q.keyboard.press("End"); await q.keyboard.type("÷"); await settle(q, 700);
  await click(q, "[data-de-apply]"); await sleep(400);
  check("⑧ 書きかけの計算を残して当てると、知らせる", /書きかけの計算「差」/.test(await q.evaluate(() => document.body.innerText)), await q.evaluate(() => document.body.innerText.slice(-300))); await q.close();
  // ⑦ データ 4 つ・表示の下限: 凡例は 1 段に収まり（入らない名前は「ほか N」）、数が軸の日付に重ならない
  for (const v of ["1728x1152", "1280x720"]) {
    const q = await app.newPage("light", parseView(v), { screen: "dash" }); q.on("pageerror", (e) => errors.push(e.message));
    await STATES.find((s) => s[0] === "dash-linkcalc4")[1](q); await settle(q);
    const got = await q.evaluate((w) => {
      const leg = document.querySelector(`${w} .dp-legend`), r = leg.getBoundingClientRect(), box = (e) => e.getBoundingClientRect();
      const labs = [...document.querySelectorAll(`${w} svg .pv-vl`)], days = [...document.querySelectorAll(`${w} svg text`)].filter((e) => /^\d\d\/\d\d$/.test(e.textContent));
      const hit = labs.filter((a) => days.some((b) => { const m = box(a), n = box(b); return m.left < n.right && n.left < m.right && m.bottom - 3 > n.top + 3 && n.bottom > m.top; }));
      return { cut: [...leg.querySelectorAll(".pv-legend > *")].filter((e) => box(e).right > r.right + 0.5).map((e) => e.textContent), hit: hit.map((e) => e.textContent), days: days.length, leg: leg.textContent };
    }, W);
    check(`⑦ ${v}: 凡例が切れず、数が日付に重ならない`, got.days > 2 && !got.cut.length && !got.hit.length, got); await q.close();
  }
  check("頁の誤りが無い", !errors.length, errors);
} finally { await app.close(); }
console.log(fails.length ? `NG ${fails.length} 件` : "全部 OK");
process.exit(fails.length ? 1 : 0);
