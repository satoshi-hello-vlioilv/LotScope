// 評価関数（開発用）: ダッシュボードの条件に、計算列を選べる（版 3.148.0。利用者の知らせ 2026-12-08。計算列を条件に選ぶと「列がありません」と言われ、条件が組めなかった）。
//   node program/tools/ui-eval-dashcondcalc.mjs [1280x720]
// 一覧の表示列で作った計算列（まだ行・列・値には使っていない）を、組む所の「条件」で選ぶ。
// ① 列を選ぶと、値の面に値と件数が並ぶ（誤り「列がありません」が出ない）
// ② 値を 1 つ選んで当てると、条件の札ができ、パネルに式が写り、サーバーが式の値で数える（総数より少なく、選んだ値の件数と同じ）
// ③ 条件の札を押して開き直しても値が並ぶ・条件を外すと式も外れる（使わない式をパネルに残さない）
// ④ このパネルで作った計算列（own）も条件に選べる
// 全部合えば終了コード 0。
import { launch, sleep, parseView, waitDash } from "./ui-harness.mjs";

const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${JSON.stringify(got).slice(0, 600)}`}`); if (!ok) fails.push(name); };
const P = (id) => `#dashGrid .db-p[data-id="${id}"]`;
const errors = [];
const ask = (p, panel) => p.evaluate(async (x) => (await fetch("/api/dashboard/query", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ panel: x }) })).json(), panel);
const layout = (p) => p.evaluate(() => Dashboard._state().layout);
const total = (d) => (d.cells.find((c) => !c.r.length && !c.c.length) || { v: [null] }).v[0];
const VIEW = parseView(process.argv[2] || "1728x1152");
const app = await launch();
try {
  const p = await app.newPage("light", VIEW, { screen: "dash" });
  p.on("pageerror", (e) => errors.push(e.message));
  await waitDash(p);
  const lay0 = await layout(p), byId0 = Object.fromEntries(lay0.panels.map((x) => [x.id, x]));
  const wipTotal = total(await ask(p, byId0.wipTotal));
  await p.evaluate(() => {
    const k = "tpa.lotlist.layout.v1", all = JSON.parse(localStorage.getItem(k) || "{}");
    all["src:wip:仕掛"] = { ...(all["src:wip:仕掛"] || {}), formulas: { "設備の頭": "left([残仕掛設備ｺｰｽ], 3)" } };
    localStorage.setItem(k, JSON.stringify(all));
  });
  await p.reload(); await waitDash(p);
  await p.click("[data-db-editmode]"); await sleep(300);
  await p.click(`${P("wipClass")} [data-db-edit]`); await p.waitForSelector("#deFields .pv-f.is-calc");
  const usedBefore = (await layout(p)).panels.find((x) => x.id === "wipClass");
  check("前提: 計算列はまだパネルの行・列・値・条件に使っていない", !JSON.stringify(usedBefore.body || {}).includes("設備の頭") && !(usedBefore.filters || []).some((f) => f.column === "設備の頭"), usedBefore.calc);

  // ① 列を選ぶ → 値の面
  await p.selectOption("[data-de-fpick]", "設備の頭"); await sleep(1500);
  const err = await p.$eval(".vf-err", (x) => x.textContent).catch(() => "");
  const items = await p.$$eval(".vf-it .vf-lab", (x) => x.map((e) => e.textContent));
  check("① 計算列を条件に選ぶと、誤りが出ない", !err, err);
  check("① 値の面に、計算列の値が並ぶ", items.length > 0, { items, err });
  const first = items.find((v) => v && v !== "（空欄）");
  const pickOne = async () => { await p.evaluate((v) => document.querySelector(`.vf-pop [data-vf-v="${CSS.escape(v)}"]`)?.click(), first); await sleep(300); await p.click(".vf-pop [data-vf-ok]"); await sleep(1500); };
  // ② 値を 1 つ選んで当てる
  await p.evaluate(() => document.querySelector(".vf-pop [data-vf-all]")?.click()); await sleep(200);
  await pickOne();
  const st = (await layout(p)).panels.find((x) => x.id === "wipClass");
  const f = (st.filters || []).filter((x) => x.column === "設備の頭");
  check("② 条件の札ができる", f.length > 0, st.filters);
  check("② パネルに式が写る", Object.keys((st.calc || {}).formulas || {}).includes("設備の頭"), st.calc);
  const got = f.length ? total(await ask(p, { ...byId0.wipTotal, filters: st.filters, calc: st.calc })) : null;
  check("② サーバーが式の値で絞って数える（総数より少なく、0 でない）", got > 0 && got < wipTotal, { got, wipTotal });
  // ③ 札を押して開き直しても値が並ぶ・条件を外すと式も外れる
  await p.click('[data-de-fedit="設備の頭"]'); await sleep(1500);
  const err3 = await p.$eval(".vf-err", (x) => x.textContent).catch(() => ""), n3 = await p.$$eval(".vf-it", (x) => x.length);
  check("③ 条件の札を押して開き直すと、誤りが出ず値が並ぶ", !err3 && n3 > 0, { err3, n3 });
  await p.keyboard.press("Escape"); await sleep(300);
  await p.click('[data-de-fdel="設備の頭"]'); await sleep(1500);
  const st3 = (await layout(p)).panels.find((x) => x.id === "wipClass");
  check("③ 条件を外すと、使わない式はパネルに残らない", !(st3.filters || []).some((x) => x.column === "設備の頭") && !Object.keys((st3.calc || {}).formulas || {}).includes("設備の頭"), { filters: st3.filters, calc: st3.calc });
  // ④ このパネルで作った計算列（own）も条件に選べる
  await p.click("[data-de-calcnew]"); await sleep(300);
  await p.fill("#deCalcName", "設備の頭2"); await p.fill("#deCalcExpr", "left([残仕掛設備ｺｰｽ], 2)"); await p.dispatchEvent("#deCalcExpr", "input"); await sleep(400);
  await p.click("[data-de-calcok]"); await sleep(800);
  await p.selectOption("[data-de-fpick]", "設備の頭2"); await sleep(1500);
  const err4 = await p.$eval(".vf-err", (x) => x.textContent).catch(() => ""), n4 = await p.$$eval(".vf-it", (x) => x.length);
  check("④ このパネルで作った計算列も条件に選べる（誤りが出ず値が並ぶ）", !err4 && n4 > 0, { err4, n4 });
  check("頁の誤りが無い", !errors.length, errors);
} catch (e) {
  console.error(e); fails.push(String(e).slice(0, 200));
} finally {
  await app.close();
}
console.log(fails.length ? `\nNG ${fails.length} 件` : "\nすべて OK");
process.exit(fails.length ? 1 : 0);
