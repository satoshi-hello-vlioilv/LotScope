// 評価関数（開発用。版 3.186.0）: ダッシュボードの組む所の数・字の欄で、値を打って Enter を押しても画面の誤りが出ず、打った値が効き、続けて打てる。
//   node program/tools/ui-eval-dashenter.mjs [1280x720]
// 前は、焦点の残る欄（「上位」など）の Enter で組む所を描き直すと、欄が外れるときに 2 度目の change が割り込んで描き直しが入れ子になり、
// 「Failed to set the 'innerHTML' … moved in a 'blur' event handler?」の誤りで描き直しが途中で止まった（続きの欄が古いままになり、焦点も失う）。
// ① 欄ごとに、打って Enter → 画面の誤りが 0 ② 打った値がパネルの組みに入る ③ 同じ欄に焦点が残る ④ 組む所の描き直しは終わりまで届く（見せ方の節が作り直される）
// ⑤ 打って次の欄を押しても誤りが 0・値が入る
// 全部合えば終了コード 0。
import { launch, sleep, parseView, waitDash } from "./ui-harness.mjs";

const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${String(JSON.stringify(got)).slice(0, 600)}`}`); if (!ok) fails.push(name); };
const errors = [];
const ID = "workDays";      // 既定のダッシュボードの、作業実績の日ごとの棒（重量の列がある）
const app = await launch();
try {
  const p = await app.newPage("light", parseView(process.argv[2] || "1728x1152"), { screen: "dash" });
  p.on("pageerror", (e) => errors.push(e.message));
  await waitDash(p);
  await p.click("[data-db-editmode]"); await sleep(300);
  await p.click(`#dashGrid .db-p[data-id="${ID}"] [data-db-edit]`); await p.waitForSelector("#deFields .pv-f"); await sleep(500);
  const panel = () => p.evaluate((id) => Dashboard._state().layout.panels.find((x) => x.id === id), ID);
  await p.selectOption("[data-de-pkind]", "days"); await sleep(500); await waitDash(p);
  // p%点の欄（文の札の中。欄ごと作り直される）
  await p.locator('[data-de-add="vals"][data-col*="重量"]').first().click(); await sleep(500); await waitDash(p);
  await p.selectOption('[data-de-agg="1"]', "pct"); await sleep(500); await waitDash(p);
  const FIELDS = [["上位", "[data-de-top]", ["15", "3"], (x) => x.top], ["直近 n 日", "[data-de-pn]", ["20", "9"], (x) => x.period.n],
    ["p%点", '[data-de-mp="1"]', ["50", "75"], (x) => x.body.measures[1].p]];
  for (const [name, sel, [v1, v2], read] of FIELDS) {
    if (!await p.$(sel)) { check(`${name}: 欄がある`, false, sel); continue; }
    errors.length = 0;
    await p.evaluate(() => { document.querySelector("#deLook").firstElementChild?.setAttribute("data-old", ""); });
    await p.click(sel, { clickCount: 3 }); await p.keyboard.type(v1); await p.keyboard.press("Enter"); await sleep(700); await waitDash(p);
    check(`① ${name}: 打って Enter で画面の誤りが無い`, !errors.length, errors);
    check(`② ${name}: 打った値が組みに入る`, String(read(await panel())) === v1, read(await panel()));
    check(`③ ${name}: 同じ欄に焦点が残る`, await p.evaluate((s) => document.activeElement === document.querySelector(s), sel), await p.evaluate(() => document.activeElement?.outerHTML.slice(0, 120)));
    check(`④ ${name}: 描き直しが終わりまで届く`, await p.evaluate(() => !document.querySelector("#deLook [data-old]")), "古いまま");
    // ⑥ ↑ を続けて 2 回（数の欄の増減）: 2 回とも効く
    await p.focus(sel); await p.keyboard.press("ArrowUp"); await sleep(500); await p.keyboard.press("ArrowUp"); await sleep(600);
    check(`⑥ ${name}: ↑ を続けて 2 回押すと 2 増える`, +read(await panel()) === +v1 + 2, read(await panel()));
    // ⑦ 打っている途中に、読み終えた知らせなどで組む所が描き直される（ここでは「連動」の札を焦点を動かさずに押して起こす）
    errors.length = 0;
    await p.click(sel, { clickCount: 3 }); await p.keyboard.type(v1[0]);
    await p.evaluate(() => document.querySelector("[data-de-slice]").click()); await sleep(600);
    if (v1[1]) await p.keyboard.type(v1[1]);
    check(`⑦ ${name}: 打っている途中に描き直しても誤りが無く、打った字と焦点が残り、続けて打てる`,
      !errors.length && await p.evaluate(([s, v]) => { const x = document.querySelector(s); return x === document.activeElement && x.value === v; }, [sel, v1]), [errors, await p.$eval(sel, (x) => x.value)]);
    errors.length = 0;
    await p.click(sel, { clickCount: 3 }); await p.keyboard.type(v2); await p.click("#deTitle"); await sleep(700); await waitDash(p);
    check(`⑤ ${name}: 打って次の欄を押しても誤りが無く、値が入り、押した欄に焦点が移る`,
      !errors.length && String(read(await panel())) === v2 && await p.evaluate(() => document.activeElement?.id === "deTitle"), [errors, read(await panel()), await p.evaluate(() => document.activeElement?.outerHTML.slice(0, 120))]);
  }
} finally { await app.close(); }
console.log(fails.length ? `NG ${fails.length} 件` : "すべて OK");
process.exit(fails.length ? 1 : 0);
