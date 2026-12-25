// 評価関数（開発用）: 使用者の一覧の並べ替え・使用の許可/禁止・強制の版更新（版 3.195.0。利用者の要望）。
//   node program/tools/ui-eval-fleet.mjs [画像を置くフォルダ]
// 利用者の要望: 「使用者リストの並び替え機能と使用許可・禁止切り替え機能の実装、強制版更新機能を実装して下さい。」
// 確かめること（管理する側は作り物の 16 台〈ui-harness.mjs の fleetDemo〉、指示を受ける側は心拍の答えを差し替える。窓の決めは orders.rs・lot の試験）:
//   ① 8 つの見出しのどれでも並べ替わり、もう一度押すと逆になる（値の順を画面の字から読み直して比べる）。描き直しても保つ
//   ② 数の札で絞れ、同じ札をもう一度押すと戻る
//   ③ 許可のスイッチ → 確かめの欄 → 禁止。もう一度押すと、すぐ許可に戻る。自分・開発者のスイッチは無い
//   ④ 「N 台を更新させる…」は、出せる台数だけを送る（待ち・禁止中・前の版・最新・開発者は入らない）
//   ⑤ 受けた側の禁止: 覆いの後ろは押せない・許可に戻ると覆いが消え、保存していない変更が残る（無ければ読み直す）
//   ⑥ 受けた側の更新: 残り時間の帯・1 回だけ延ばせる・時間が来たら開き直す。保存していない変更があれば聞き、答えるまで開き直さない
//   ⑦ 3 つの大きさ（1728・1536・1280）で、表・札・欄が見切れない・1 段の行が折り返さない
import fs from "node:fs";
import path from "node:path";
import { fleetDemo, launch, masterTab, parseView, sleep } from "./ui-harness.mjs";

const SHOT = process.argv[2] ? path.resolve(process.argv[2]) : "";
if (SHOT) fs.mkdirSync(SHOT, { recursive: true });
const fails = [], errors = [];
const ok = (cond, text, more = "") => { console.log(`${cond ? "OK " : "NG "} ${text}${cond ? "" : `: ${more}`}`); if (!cond) fails.push(text); };
const app = await launch();
const shot = (p, name) => (SHOT ? p.screenshot({ path: path.join(SHOT, `${name}.png`) }) : null);
const open = async (size = "1728x1152") => { const p = await app.newPage("light", parseView(size)); p.on("pageerror", (e) => errors.push(e.message)); return p; };
const col = (p, n) => p.$$eval(`.pz-users tbody tr td:nth-child(${n})`, (c) => c.map((x) => x.innerText.trim().replace(/\s+/g, " ")));
const settle = async (p, act) => { const n = p.waitForResponse((r) => r.url().endsWith("/api/presence")); await act(); await n; await sleep(120); };
const fleetPage = async (size) => {
  const p = await open(size), demo = await fleetDemo(p);
  await p.click("#masterBtn"); await p.waitForSelector("#masterOverlay:not(.hidden)"); await sleep(600);
  await masterTab(p, "presence"); await p.waitForSelector(".pz-users tr.is-banned");
  return { p, demo };
};
const num = (t) => parseFloat(t.replace(/,/g, "")) * (/分/.test(t) ? 1 / 60 : 1), ver = (t) => t.match(/[\d.]+/)[0].split(".").reduce((a, x) => a * 1000 + +x, 0);
const ROLES = ["開発者", "メンテナンス者", "一般ユーザー", "設備作業者"], AGO = (t) => (/使用中/.test(t) ? 0 : /時間前/.test(t) ? parseFloat(t) : 1e9 - Date.parse(t) / 36e5);
try {
  const { p, demo } = await fleetPage();
  // ① 並べ替え
  const KEYS = [["pc", 1, null], ["login", 2, null], ["role", 3, (t) => ROLES.indexOf(t)], ["allow", 4, (t) => (/^禁止/.test(t) ? 0 : 2)], ["last", 5, AGO], ["ver", 6, ver], ["count", 7, num], ["time", 8, num]];
  const sorted = (xs, val, d) => xs.every((x, i) => !i || d * (val ? val(x) - val(xs[i - 1]) : x.replace(" あなた", "").localeCompare(xs[i - 1].replace(" あなた", ""), "ja", { numeric: true })) >= 0);
  const FIRST = { last: 1, count: -1, time: -1 };                    // 初めの向き（last は「何時間前」の小さい方から＝新しい方から）
  for (const [k, n, val] of KEYS) {
    if (k === "ver") await settle(p, () => p.click('[data-sort="pc"]'));          // 版は初めの並び。ほかの列から押し直す
    for (const turn of [1, -1]) {
      await settle(p, () => p.click(`[data-sort="${k}"]`));
      const xs = await col(p, n), d = (FIRST[k] || 1) * turn;
      ok(sorted(xs, val, d), `① ${k} の${turn > 0 ? "1 回目" : "2 回目（逆）"}`, xs.join(" / "));
    }
    ok(await p.$eval(`[data-sort="${k}"]`, (b) => b === document.activeElement && b.closest("th").getAttribute("aria-sort") !== "none"), `① ${k} の印と焦点が残る`);
  }
  const kept = await col(p, 1);
  await settle(p, () => p.click('[data-view="status"]'));
  ok(JSON.stringify(await col(p, 1)) === JSON.stringify(kept), "① 開き直しても並びを保つ");
  // ② 絞り込み
  for (const [f, n] of [["online", 8], ["banned", 1], ["outdated", 6]]) {
    await settle(p, () => p.click(`[data-f="${f}"]`)); ok((await col(p, 1)).length === n, `② ${f} は ${n} 台`, String((await col(p, 1)).length));
    await settle(p, () => p.click(`[data-f="${f}"]`)); ok((await col(p, 1)).length === 16, `② ${f} をもう一度で 16 台`);
  }
  // ③ 禁止・許可
  ok(!(await p.$('.pz-sw[data-key="PC-DEV-01@root"]')), "③ 自分・開発者のスイッチは無い");
  const sw = '.pz-sw[data-key="PC-HOT-01@tanaka"]';
  await p.click(sw); await p.waitForSelector(".pz-pop"); await shot(p, "ban");
  await p.keyboard.press("Escape"); ok(!(await p.$(".pz-pop")) && !demo.sent.length, "③ Esc で何も送らずに閉じる");
  await p.click(sw); await p.click(".pz-opt:has([value=cut])");
  ok((await p.innerText(".pz-pop [data-go]")) === "5 分だけ切断する", "③ 選びに合わせてボタンの字が替わる");
  await p.click(".pz-opt:has([value=ban])"); await p.fill("#pzReason", "機械の点検"); await settle(p, () => p.click(".pz-pop [data-go]"));
  ok((await p.getAttribute(sw, "aria-checked")) === "false" && demo.sent.at(-1).reason === "機械の点検", "③ 禁止にする", JSON.stringify(demo.sent));
  await settle(p, () => p.click(sw)); ok((await p.getAttribute(sw, "aria-checked")) === "true" && demo.sent.at(-1).act === "unban", "③ 押すとすぐ許可に戻る");
  await p.click('.pz-sw[data-key="PC-ANF-01@kato"]'); await sleep(200); ok(/次に開いて/.test(await p.innerText(".pz-pop")) && !(await p.$(".pz-pop [value=cut]")), "③ 前の版・使っていない PC の断り書き");
  await p.keyboard.press("Escape");
  // ④ 更新
  ok(/3 台/.test(await p.innerText(".pz-go")), "④ 更新させられるのは 3 台", await p.innerText(".pz-go"));
  await p.click(".pz-go"); await p.waitForSelector(".pz-pop dl"); await shot(p, "update"); await settle(p, () => p.click(".pz-pop [data-go]"));
  ok(demo.sent.at(-1).keys.sort().join() === "PC-COLD-02@yamada,PC-HOT-01@tanaka,PC-QA-01@ito", "④ 出せる 3 台だけを送る", demo.sent.at(-1).keys.join());
  ok(!(await p.$(".pz-go")) && (await p.$$('[data-pz="cancel"]')).length === 4, "④ 4 台が更新待ちになり、まとめのボタンは消える");
  await settle(p, () => p.click('[data-pz="cancel"][data-key="PC-QA-01@ito"]')); ok(!!(await p.$('[data-pz="update"][data-key="PC-QA-01@ito"]')), "④ 取り消すと、また更新させられる");
  await p.context().close();
  // ⑦ 大きさ
  for (const size of ["1728x1152", "1536x864", "1280x720"]) {
    const { p: q, demo } = await fleetPage(size);
    await shot(q, `fleet-${size}`);
    const bad = await q.evaluate(() => {
      const out = [], w = document.querySelector(".pz-wrap"), box = document.querySelector("#masterSettings").getBoundingClientRect();
      if (w.scrollWidth > w.clientWidth + 1) out.push(`表が横に ${w.scrollWidth - w.clientWidth}px はみ出す`);
      for (const c of document.querySelectorAll(".pz-card,.pz-place")) { const r = c.getBoundingClientRect(); if (r.right > box.right + 1) out.push(`${c.className} が右へ出る`); }
      for (const t of document.querySelectorAll(".pz-users tbody tr")) if (t.offsetHeight > 44) out.push(`行が折り返す ${t.innerText.slice(0, 20)}`);
      return out;
    });
    ok(!bad.length, `⑦ ${size} 見切れ・折り返し`, bad.join(" / "));
    // 幅の要る形（切断中・前の版の禁止・ほかの開発者・待ち）が重なっても、横に送らずに読める。下へ送っても見出しが残る
    const it = (k) => demo.items.find((x) => x.key === k), was = JSON.stringify(demo.items);
    it("PC-HOT-01@tanaka").revoked = { by: "sato", remainingSec: 280 }; it("PC-ANF-01@kato").order = { ban: { by: "sato", at: "", reason: "" } };
    Object.assign(it("PC-LAB-01@imai"), { role: "開発者", counted: false, outdated: false, online: true });
    await settle(q, () => q.click('[data-view="status"]')); await shot(q, `wide-${size}`);
    const w = await q.evaluate(() => { const e = document.querySelector(".pz-wrap"); e.scrollTop = 1e4; const h = document.querySelector(".pz-users th").getBoundingClientRect(), r = e.getBoundingClientRect();
      return { over: e.scrollWidth - e.clientWidth, head: Math.abs(h.top - r.top) < 3, last: [...document.querySelectorAll(".pz-users tbody tr")].pop().getBoundingClientRect().bottom <= innerHeight }; });
    ok(w.over <= 1 && w.head && w.last, `⑦ ${size} 切断中・次に開くと禁止・ほかの開発者が重なった形`, JSON.stringify(w));
    ok(/次に開くと禁止/.test(await q.innerText(".pz-users")) && (await q.innerText('.pz-sw[data-key="PC-HOT-01@tanaka"]')) === "切断中", `⑦ ${size} 切断中・次に開くと禁止の字`);
    JSON.parse(was).forEach((x, i) => { delete demo.items[i].order; Object.assign(demo.items[i], x); }); await settle(q, () => q.click('[data-view="status"]'));
    for (const [name, sel] of [["ban", '.pz-sw[data-key="PC-HOT-01@tanaka"]'], ["update", ".pz-go"]]) {
      await q.click(sel); await q.waitForSelector(".pz-pop"); await shot(q, `${name}-${size}`);
      const hit = await q.evaluate((s) => { const a = document.querySelector(".pz-pop").getBoundingClientRect(), b = document.querySelector(s).getBoundingClientRect();
        return { out: a.left < 7 || a.top < 7 || a.right > innerWidth - 7 || a.bottom > innerHeight - 7, over: a.top < b.bottom - 1 && a.bottom > b.top + 1 && a.left < b.right && a.right > b.left }; }, sel);
      ok(!hit.out && !hit.over, `⑦ ${size} ${name} の欄が窓の中・押した物を隠さない`, JSON.stringify(hit)); await q.keyboard.press("Escape");
    }
    await q.context().close();
  }
  // ⑤ ⑥ 受けた側
  const client = async (size) => {
    const q = await open(size), st = { order: null, applied: 0, update: { state: "ready", ready: "3.196.0", current: "3.195.0" } };
    await q.route("**/api/heartbeat", (r) => r.fulfill({ json: { version: null, revoked: null, ...(st.order ? { order: st.order } : {}) } }));
    await q.route("**/__desktop/update", (r) => r.fulfill({ json: st.update }));
    await q.route("**/__desktop/update/check", (r) => r.fulfill({ json: { ok: true } }));
    await q.route("**/__desktop/update/apply", (r) => { st.applied++; return r.fulfill({ json: { ok: true } }); });
    const dirty = (on) => q.evaluate((v) => { window.__dirty = v; TPA.unsaved.watch("eval", { label: "ダッシュボード「日勤の朝会」", dirty: () => window.__dirty, save: () => { window.__dirty = false; return true; } }); }, on);
    await dirty(false); await q.evaluate(() => TPA.app.pollUpdate());
    return { q, st, dirty };
  };
  const by = { by: "sato", byPc: "PC-COLD-01", at: "2026-12-25T16:10:00", reason: "工程の移動のため。新しい PC を使ってください" };
  {
    const { q, st, dirty } = await client("1536x864");
    await dirty(true); st.order = { ban: by }; await q.waitForSelector("#banCover"); await shot(q, "client-ban");
    ok(/保存していない変更/.test(await q.innerText("#banCover")) && /捨てて閉じる/.test(await q.innerText("[data-ban=quit]")), "⑤ 保存していない変更を知らせる");
    await q.evaluate(() => window.dispatchEvent(new Event("tpa:close-requested"))); await sleep(200);
    ok(!(await q.$(".us-overlay")) && await q.evaluate(() => document.activeElement.dataset.ban === "quit"), "⑤ 窓の × でも、保存できない間は「保存して進む」を出さない");
    ok(await q.evaluate(() => [...document.body.children].every((c) => c.id === "banCover" || c.inert)), "⑤ 後ろは押せない");
    st.order = null; await q.click('[data-ban="again"]'); await q.waitForSelector("#banCover", { state: "detached" });
    ok(await q.evaluate(() => window.__dirty && ![...document.body.children].some((c) => c.inert)), "⑤ 許可に戻ると、変更を残したまま使える");
    await dirty(false); st.order = { ban: by }; await q.waitForSelector("#banCover"); st.order = null;
    await Promise.all([q.waitForEvent("load"), q.click('[data-ban="again"]')]); ok(!(await q.$("#banCover")), "⑤ 変更が無ければ読み直す");
    await q.context().close();
  }
  {
    const { q, st, dirty } = await client("1280x720"), o = { ...by, version: "3.196.0", graceSec: 300 };
    st.update.state = "staging"; await q.evaluate(() => TPA.app.pollUpdate());
    st.order = { update: { ...o, graceSec: 1 } }; await q.waitForSelector("#updBand"); await sleep(2500);
    ok(!st.applied && /取り込んで/.test(await q.innerText("#updBand")), "⑥ 取り込めるまでは開き直さない", await q.innerText("#updBand"));
    st.order = null; await q.waitForSelector("#updBand", { state: "detached" });
    st.update.state = "ready"; await q.evaluate(() => TPA.app.pollUpdate());
    st.order = { update: { ...o, at: "2026-12-25T16:11:00" } }; await q.waitForSelector("#updBand time"); await sleep(300); await shot(q, "client-up");
    ok(/^(5:00|4:5\d)$/.test(await q.innerText("#updBand time")), "⑥ 残り 5 分から数える", await q.innerText("#updBand time"));
    ok(await q.evaluate(() => document.querySelector("#updBand").scrollWidth <= innerWidth && document.documentElement.scrollHeight <= innerHeight), "⑥ 帯が収まる");
    await q.click('[data-upd="more"]'); ok(/^(10:00|9:5\d)$/.test(await q.innerText("#updBand time")) && !(await q.$('[data-upd="more"]')), "⑥ 1 回だけ 5 分延ばせる");
    const hurry = () => q.evaluate(() => { const s = TPA.session.get("tpa.order.update"); TPA.session.set("tpa.order.update", { ...s, until: Date.now() }); });
    await dirty(true); await hurry(); await q.waitForSelector(".us-overlay"); await shot(q, "client-ask"); await sleep(2500);
    ok(!st.applied, "⑥ 保存していない変更があれば、答えるまで開き直さない");
    await q.click('[data-us="back"]'); await sleep(1500); ok(!st.applied && !(await q.$(".us-overlay")), "⑥ 「戻る」なら続けられる");
    ok(/答えを待って/.test(await q.innerText("#updBand")), "⑥ 帯は残る");
    await q.click('#updBand [data-upd="go"]'); await q.click('[data-us="save"]'); await sleep(500); ok(st.applied === 1, "⑥ 保存してから開き直す", String(st.applied));
    await q.context().close();
    const c = await client("1536x864"); c.st.order = { update: { ...o, graceSec: 1 } }; await c.q.waitForSelector("#updBand");
    await c.q.evaluate(() => { const s = TPA.session.get("tpa.order.update"); TPA.session.set("tpa.order.update", { ...s, until: Date.now() }); }); await sleep(2500);
    ok(c.st.applied === 1, "⑥ 変更が無ければ、時間が来たら 1 回だけ開き直す", String(c.st.applied)); await c.q.context().close();
  }
} catch (e) { fails.push(`途中で止まった: ${e.message}`); console.log(`NG  途中で止まった: ${e.stack}`); } finally { await app.close(); }
if (errors.length) { console.log("画面の誤り:", errors.join(" / ")); fails.push("画面の誤り"); }
console.log(fails.length ? `\nNG ${fails.length} 件` : "\n全部 OK");
process.exit(fails.length ? 1 : 0);
