// 評価関数（開発用）: 絞り込みの面（ポップオーバー）が、窓の大きさ・開く所・中身の量によらず見切れないか（版 3.194.0）。
//   node program/tools/ui-eval-popfit.mjs [画像を置くフォルダ]
// 利用者の指摘: フィルタの面が、窓の大きさに対して高さが足りない・見切れることがないか。
// 測る面: 一覧の「値で絞る」（左の列・右の端の列）と条件の面・ダッシュボードのパネルの「絞る」（上のパネル・下のパネル。設備・期間・値の段）・
//   組む所の条件の「値で絞る」・スライサーの設備 / 日付 / 帯の設定。値で絞る面は、条件 1 つ・3 つを開いた形と、検索して「足す」の行が出た形も
// 窓: 1728x1152・1536x864・1280x720（下限）・1280x600（下限の窓に、見出し・タスクバーが重なった高さ）。開いてから 1280x600 へ縮めた所も
// 確かめること:
//   ① 面が窓の中（8px の余白）
//   ② 面の中身が、面の縁から外へはみ出さない（隠れて届かない字・ボタンが無い）
//   ③ 決めるボタン（OK・閉じる など、いちばん下の行）が、面を送らずに見えて押せる
//   ④ 値の並びが 3 行ぶん以上見える（並びの高さが足りず、1 行ものぞかない形を作らない）
//   ⑤ 開いたまま窓を縮めても ①〜④
// 全部合えば終了コード 0。
import fs from "node:fs";
import path from "node:path";
import { launch, sleep, waitDash } from "./ui-harness.mjs";

const SHOT = process.argv[2] ? path.resolve(process.argv[2]) : "";
if (SHOT) fs.mkdirSync(SHOT, { recursive: true });
const fails = [], errors = [];
const SIZES = [[1728, 1152], [1536, 864], [1280, 720], [1280, 600]], LOW = { width: 1280, height: 600 };
const audit = (p, sel) => p.evaluate((s) => {
  const el = document.querySelector(s); if (!el) return ["面が開いていない"];
  const bad = [], r = el.getBoundingClientRect(), say = (x) => `${x.tagName.toLowerCase()}.${String(x.className).split(" ")[0]}「${x.textContent.trim().slice(0, 16)}」`;
  if (r.left < 7 || r.top < 7 || r.right > innerWidth - 7 || r.bottom > innerHeight - 7) bad.push(`① 窓の外 ${[r.left, r.top, r.right, r.bottom].map(Math.round)} / ${innerWidth}x${innerHeight}`);
  const scrolls = (x) => /auto|scroll/.test(getComputedStyle(x).overflowY);
  // 面か、面の中の送れる並び・切る枠のどこに切られるか
  const spill = [...el.querySelectorAll("button,input,select,label,b,small,p")].filter((x) => x.getClientRects().length).filter((x) => {
    const q = x.getBoundingClientRect(); if (!q.width || !q.height) return false;
    for (let a = x.parentElement; a && el.contains(a); a = a.parentElement) {
      if (scrolls(a)) return false;
      const c = a.getBoundingClientRect();
      if ((a === el || getComputedStyle(a).overflowY !== "visible") && (q.bottom > c.bottom + 1 || q.top < c.top - 1)) return true;
    }
    return false;
  });
  if (spill.length) bad.push(`② はみ出し ${spill.length} 個: ${spill.slice(0, 3).map(say).join("・")}`);
  const foot = el.querySelector(".vf-foot") || [...el.querySelectorAll(".db-popacts")].pop();
  for (const b of foot ? foot.querySelectorAll("button") : []) {
    if (!b.getClientRects().length || getComputedStyle(b).visibility === "hidden") continue;
    const q = b.getBoundingClientRect(), hit = document.elementFromPoint(q.left + q.width / 2, q.top + q.height / 2);
    if (!hit || !b.contains(hit) || q.bottom > innerHeight - 4) bad.push(`③ 押せない ${say(b)}`);
  }
  for (const list of el.querySelectorAll(".vf-items")) {
    if (!list.getClientRects().length) continue;
    const items = [...list.querySelectorAll(".vf-it")]; if (!items.length) continue;
    const c = list.getBoundingClientRect(), top = Math.max(c.top, r.top), bottom = Math.min(c.bottom, r.bottom, innerHeight);
    const seen = items.filter((x) => { const q = x.getBoundingClientRect(); return q.top >= top - 1 && q.bottom <= bottom + 1; }).length;
    if (seen < Math.min(3, items.length)) bad.push(`④ 値が ${seen} 行しか見えない（${items.length} 個のうち）`);
  }
  return bad;
}, sel);
const judge = async (p, name, sel) => {
  const { width, height } = p.viewportSize(), bad = await audit(p, sel);
  console.log(`${bad.length ? "NG " : "OK "} ${width}x${height} ${name}${bad.length ? `: ${bad.join(" / ")}` : ""}`);
  if (bad.length) fails.push(`${width}x${height} ${name}`);
  if (SHOT) await p.screenshot({ path: path.join(SHOT, `${width}x${height}-${name.replace(/[ /]/g, "_")}.png`) });
};
/** 開いたまま窓を縮めて測り、大きさを戻す */
const shrink = async (p, name, sel) => {
  const v = p.viewportSize(); if (v.height <= LOW.height) return;
  await p.setViewportSize(LOW); await sleep(350); await judge(p, `${name}（${v.width}x${v.height} から縮める）`, sel);
  await p.setViewportSize(v); await sleep(350);
};
/** 値で絞る面: そのまま → 条件 1 つ → 3 つ → 検索 */
const valueFace = async (p, name) => {
  const sel = ".vf-pop";
  await judge(p, name, sel);
  await p.click(`${sel} [data-vf-ctog]`); await sleep(250); await judge(p, `${name}・条件 1 つ`, sel);
  await p.fill(`${sel} [data-vf-val]`, "a*"); await sleep(250);
  for (let i = 0; i < 2; i++) { await p.evaluate(() => document.querySelector(".vf-pop [data-vf-cadd]")?.click()); await sleep(200); }
  await judge(p, `${name}・条件 3 つ`, sel);
  await p.evaluate(() => { const x = document.querySelector(".vf-pop [data-vf-search]"); x.value = "1"; x.dispatchEvent(new Event("input", { bubbles: true })); }); await sleep(700);
  await judge(p, `${name}・条件 3 つと検索`, sel);
  await shrink(p, `${name}・条件 3 つと検索`, sel);
  await p.keyboard.press("Escape"); await sleep(200);
};
const app = await launch();
try {
  // 大きさごとに頁を分けて、2 つずつ並べて流す
  const one = async ([width, height]) => {
    const p = await app.newPage("light", { width, height });
    p.on("pageerror", (e) => errors.push(e.message));
    await p.waitForSelector("#llBody tr[data-i]"); await sleep(600);
    // 一覧: 左の列・右の端の列
    const cols = await p.$$eval("#llHead th[data-fcol]", (xs) => xs.map((x) => x.dataset.fcol));
    for (const [name, col] of [["一覧の左の列", "設備"], ["一覧の右の端の列", cols[cols.length - 1]]]) {
      await p.$eval(`#llHead th[data-fcol="${col}"]`, (x) => x.scrollIntoView({ inline: "end", block: "nearest" }));
      await p.click(`#llHead th[data-fcol="${col}"] [data-th-filter]`); await p.waitForSelector(".vf-pop [data-vf-v]"); await sleep(250);
      await valueFace(p, name);
    }
    // 一覧の条件の面（条件を 8 つ）
    await p.click("#llCondBtn"); await sleep(400);
    await judge(p, "一覧の条件の面", "#llCondMenu"); await shrink(p, "一覧の条件の面", "#llCondMenu");
    await p.keyboard.press("Escape"); await sleep(150);
    // ダッシュボード
    await p.evaluate(() => document.querySelector("#tabDash").click()); await p.waitForSelector("#dashGrid .db-p"); await waitDash(p); await sleep(500);
    for (const [name, id] of [["上のパネルを絞る", "wipClass"], ["下のパネルを絞る", "workDays"]]) {
      const sel = ".df-pop";
      await p.evaluate((k) => document.querySelector(`#dashGrid .db-p[data-id="${k}"] [data-db-filter]`).click(), id);
      await p.waitForSelector("[data-df-col]"); await sleep(1300); await judge(p, name, sel);
      for (const [k, t] of [["eq", "設備の段"], ["per", "期間の段"], ["val", "値の段"]]) {
        const shown = await p.evaluate((s) => { const b = document.querySelector(`.df-pop [data-df-sec="${s}"]`); if (!b || !b.getClientRects().length) return false;
          if (!/▾/.test(b.textContent)) b.click(); return true; }, k);
        if (!shown) continue;
        await sleep(700);
        if (k === "val") {
          await p.evaluate(() => { const s = document.querySelector("[data-df-col]"); s.value = [...s.options].find((o) => /製造材質|設備|ロット番号/.test(o.value)).value; s.dispatchEvent(new Event("change", { bubbles: true })); });
          await p.waitForSelector(".df-vf [data-vf-v]"); await sleep(400);
          await judge(p, `${name}・${t}`, sel);
          await p.evaluate(() => document.querySelector(".df-vf [data-vf-ctog]").click()); await sleep(400);
          await p.evaluate(() => document.querySelector(".df-vf [data-vf-cadd]")?.click()); await sleep(400);
          await judge(p, `${name}・${t}・条件 2 つ`, sel); await shrink(p, `${name}・${t}・条件 2 つ`, sel);
        } else await judge(p, `${name}・${t}`, sel);
      }
      await p.keyboard.press("Escape"); await sleep(300);
    }
    // スライサー
    for (const [name, sel] of [["スライサーの設備", "[data-ds-pick]"], ["スライサーの日付", "[data-ds-date]"], ["スライサーの設定", "[data-ds-cfg]"]]) {
      const on = await p.evaluate((s) => { const b = [...document.querySelectorAll(s)].find((x) => x.getClientRects().length); if (b) b.click(); return !!b; }, sel);
      if (!on) { console.log(`--  ${width}x${height} ${name}: この幅では入口が無い`); continue; }
      await p.waitForSelector(".db-pop"); await sleep(500); await judge(p, name, ".db-pop"); await shrink(p, name, ".db-pop");
      await p.keyboard.press("Escape"); await sleep(200);
    }
    // 組む所の条件
    await p.click("[data-db-editmode]"); await sleep(500);
    await p.evaluate(() => document.querySelector('#dashGrid .db-p[data-id="wipClass"] [data-db-edit]').click());
    await p.waitForSelector("#deFields .pv-f"); await waitDash(p); await sleep(400);
    await p.selectOption("#deCond [data-de-fpick]", "製造材質"); await p.waitForSelector(".vf-pop [data-vf-v]"); await sleep(300);
    await valueFace(p, "組む所の条件");
    await p.context().close();
  };
  for (let i = 0; i < SIZES.length; i += 2) {
    const got = await Promise.allSettled(SIZES.slice(i, i + 2).map(one));
    got.forEach((x, k) => { if (x.status === "rejected") { fails.push(`${SIZES[i + k]} 途中で止まった`); console.log(`NG  ${SIZES[i + k].join("x")} 途中で止まった: ${String(x.reason).slice(0, 400)}`); } });
  }
  console.log(`${errors.length ? "NG " : "OK "} 頁の誤りが無い${errors.length ? `: ${errors.slice(0, 3)}` : ""}`); if (errors.length) fails.push("頁の誤り");
} finally {
  await app.close();
}
console.log(fails.length ? `NG ${fails.length} 件` : "OK");
process.exit(fails.length ? 1 : 0);
