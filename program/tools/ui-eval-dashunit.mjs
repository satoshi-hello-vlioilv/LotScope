// 評価関数（開発用。版 3.92.0。利用者の要望 2026-11-10 の 1〜5）: 本物の画面で、ダッシュボードの次を 3 つの大きさ（1728・1536×864・1280×720）で確かめる。
//   node program/tools/ui-eval-dashunit.mjs
// 1. 表: 上位 6 の後に「その他（n 行）」・総計＝上位＋その他（足せる値）。値ごとの単位で、重量の列だけに t・ロット数の列に t も「.0」も無い。
//    見出しに式を出さない値（hideExpr）は見出しに「÷1000」が無い
// 2. 数字のパネルの 2 つの値（fmt.kpair=side）: 数が 2 つ・同じ大きさ・単位と仕切りの線の間が 8px 以上・パネルからはみ出さない。
//    添え書きを上（kmeta=top）にすると、添え書きが数より上
// 3. 組む所: 組んでいるパネルが確定後と同じ大きさ（空きに入らなければ同じ並びのまま縮める。札で言う）・④ 置き方の見本の札が 6 つ・左右に 2 つが選ばれている
// 4. サーバーが段を知らない待ち（問い合わせを画面の外で 3 秒止める。dashboard.js の段の知らせの無い枝）: 添え書きは「数え直し・経過の秒」か
//    「数えています・経過の秒」（版 3.147.0。待ちの円・道具の行・グリッドのずれ・済んだ後は ui-eval-dashwait.mjs が本物の段の道で見る）
// 全部合えば終了コード 0
import { launch, parseView, sleep, waitDash } from "./ui-harness.mjs";
// 撮る組み（版 3.92.0 の撮るだけの道具から版 3.131.0 に移した。撮るだけの道具は消した）
const LAYOUT = { rows: 8, panels: [
  { id: "t1", x: 0, y: 0, w: 6, h: 5, title: "不良ごとの重量の合計・ロット数", visual: "none", source: "lot", sort: "desc", top: 6,
    body: { rows: [{ column: "不良名", part: "" }], cols: [], measures: [{ agg: "sum", column: "重量", expr: "÷1000", dec: 1 }, { agg: "lots" }], grand: true },
    fmt: { num: '#,##0.0"t"', numUi: { cat: "num", dec: 1, sep: true, neg: "minus", pre: "", suf: "t" } } },
  { id: "k1", x: 6, y: 0, w: 3, h: 2, title: "仕掛ロット数", visual: "kpi", source: "lot", body: { rows: [], cols: [], measures: [{ agg: "lots" }], grand: true } },
  { id: "k2", x: 9, y: 0, w: 3, h: 2, title: "重量の合計", visual: "kpi", source: "lot", body: { rows: [], cols: [], measures: [{ agg: "sum", column: "重量", expr: "÷1000", dec: 1 }, { agg: "lots" }], grand: true }, fmt: { utext: "t" } },
  { id: "k3", x: 6, y: 2, w: 6, h: 1, title: "前日の実績本数", visual: "kpi", source: "work", period: { column: "@workday", kind: "yesterday" }, body: { rows: [], cols: [], measures: [{ agg: "lots" }], grand: true } }] };

process.env.TPA_UI_BYPASS_CSP = "1";
const layout = JSON.parse(JSON.stringify(LAYOUT));
{
  const [t1, , k2] = layout.panels;
  t1.body.measures = [{ ...t1.body.measures[0], utext: "t", hideExpr: true }, { agg: "lots", utext: "" }];
  k2.body.measures = [{ ...k2.body.measures[0], utext: "t", hideExpr: true }, { agg: "lots", utext: "ロット" }];
  k2.fmt = { kpair: "side" };
}
let bad = 0, n = 0;
const check = (name, ok, got) => { n++; console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${JSON.stringify(got)}`}`); if (!ok) bad++; };

const app = await launch();
try {
  for (const v of ["1728x1152", "1536x864", "1280x720"]) {
    const page = await app.newPage("light", parseView(v), { screen: "dash" });
    await page.evaluate((l) => Dashboard._setLayout(l), layout); await sleep(600); await waitDash(page); await sleep(700);
    // 1. 表
    const tbl = await page.evaluate(() => {
      const p = document.querySelector('#dashGrid .db-p[data-id="t1"]');
      const heads = [...p.querySelectorAll("thead th")].map((x) => x.textContent);
      const rows = [...p.querySelectorAll("tbody tr")].map((tr) => ({ cls: tr.className, cells: [...tr.cells].map((c) => c.textContent.trim()) }));
      return { heads, rows };
    });
    const num = (s) => Number(String(s).replace(/[^\d.-]/g, ""));
    const data = tbl.rows.filter((r) => !/is-other|is-grand/.test(r.cls)), other = tbl.rows.find((r) => /is-other/.test(r.cls)), grand = tbl.rows.find((r) => /is-grand/.test(r.cls));
    const w = (r) => num(r.cells[r.cells.length - 2]), l = (r) => num(r.cells[r.cells.length - 1]);
    check(`${v} 1 表に「その他（n 行）」と総計`, !!other && !!grand && /その他（\d+ 行）/.test(other.cells[0]), tbl.rows.map((r) => r.cells[0]));
    if (other && grand) {
      check(`${v} 1 総計＝上位＋その他（重量・ロット数）`, Math.abs(data.reduce((a, r) => a + w(r), 0) + w(other) - w(grand)) < 0.2 && data.reduce((a, r) => a + l(r), 0) + l(other) === l(grand), [w(grand), l(grand)]);
      check(`${v} 1 重量の列だけに t・ロット数に t も .0 も無い`, tbl.rows.every((r) => /t$/.test(r.cells[r.cells.length - 2]) && !/t$|\.0$/.test(r.cells[r.cells.length - 1])), tbl.rows.slice(0, 2));
    }
    check(`${v} 1 見出しに式（÷1000）を出さない`, !tbl.heads.some((h) => /÷|値÷/.test(h)) && tbl.heads.some((h) => /重量の合計/.test(h)), tbl.heads);
    // 2. 数字のパネルの 2 つの値
    const kp = await page.evaluate(() => {
      const p = document.querySelector('#dashGrid .db-p[data-id="k2"]'), pair = p.querySelector(".dp-kpair.is-side");
      if (!pair) return null;
      const kv = [...pair.querySelectorAll(".dp-kv")], nums = kv.map((x) => x.querySelector(".dp-num"));
      const unit0 = nums[0].querySelector("small").getBoundingClientRect(), line = kv[1].getBoundingClientRect().left;
      const pr = p.getBoundingClientRect();
      return { n: kv.length, sizes: nums.map((x) => parseFloat(getComputedStyle(x).fontSize)), gap: line - unit0.right,
        inside: kv.every((x) => { const r = x.getBoundingClientRect(); return r.right <= pr.right + 1 && r.bottom <= pr.bottom + 1; }), texts: nums.map((x) => x.textContent) };
    });
    check(`${v} 2 数字のパネルに 2 つの値が同じ大きさで並ぶ`, !!kp && kp.n === 2 && kp.sizes[0] === kp.sizes[1], kp);
    check(`${v} 2 単位と仕切りの線の間が 8px 以上・はみ出さない`, !!kp && kp.gap >= 8 && kp.inside, kp);
    // 3. 組む所
    await page.click("[data-db-editmode]"); await sleep(500);
    await page.focus('#dashGrid .db-p[data-id="k2"]');
    const before = await page.evaluate(() => { const r = document.querySelector('#dashGrid .db-p[data-id="k2"]').getBoundingClientRect(); return { w: r.width, h: r.height }; });
    await page.keyboard.press("Enter");
    await page.waitForSelector("#deFields .pv-f"); await waitDash(page); await sleep(600);
    const ed = await page.evaluate(() => {
      const el = document.querySelector('#dashGrid .db-p[data-id="k2"]'), r = el.getBoundingClientRect(), edr = document.querySelector("#dbEditor").getBoundingClientRect();
      const tag = document.querySelector("#dbFocusTag");
      return { w: el.offsetWidth, h: el.offsetHeight, vw: r.width, vh: r.height, right: r.right, edLeft: edr.left, tag: tag ? tag.textContent : "",
        thumbs: document.querySelectorAll("#deKLay .de-kth").length, on: [...document.querySelectorAll("#deKLay .de-kth.on")].map((x) => x.textContent) };
    });
    check(`${v} 3 組む所のパネルは確定後と同じ大きさで描く（縮めるのは見え方だけ）`, Math.abs(ed.w - before.w) <= 1 && Math.abs(ed.h - before.h) <= 1 && ed.vw <= ed.w + 1, [before, ed]);
    check(`${v} 3 組む所の下に隠れない・札で言う`, ed.right <= ed.edLeft && /確定後/.test(ed.tag), ed);
    check(`${v} 3 ④ 置き方の見本が 6 つ・左右に 2 つと期間を下が選ばれている`, ed.thumbs === 6 && ed.on.some((t) => /左右に 2 つ/.test(t)) && ed.on.some((t) => /期間を下/.test(t)), ed);
    // 期間を上にする
    await page.click('#deKLay [data-de-klay="kmeta"][data-v="top"]'); await sleep(700);
    const top = await page.evaluate(() => { const p = document.querySelector('#dashGrid .db-p[data-id="k2"]'), m = p.querySelector(".dp-kmeta"), pr = p.querySelector(".dp-kpair");
      return m && pr ? m.getBoundingClientRect().bottom <= pr.getBoundingClientRect().top + 1 : null; });
    check(`${v} 2 添え書きを上にすると数より上`, top === true, top);
    await page.click("[data-de-cancel]").catch(() => {}); await sleep(400);
    await page.keyboard.press("Escape"); await sleep(300);
    await page.click("[data-db-leave]").catch(() => {}); await sleep(600);
    // 4. サーバーが段を知らない待ち
    await page.route("**/api/dashboard/query**", async (r) => { await sleep(3000); await r.continue().catch(() => {}); });
    await page.click("[data-db-refresh]"); await sleep(1800);
    const why = await page.$$eval("#dashGrid .db-p", (ps) => ps.map((p) => (p.querySelector(".db-wst") || {}).textContent || ""));
    check(`${v} 4 段を知らない待ちの添え書きは「数え直し・経過の秒」（言い方は 1 つ）`, why.length > 0 && why.every((w) => /^(数え直し|数えています)・\d+\.\d 秒$/.test(w)), why);
    await page.unroute("**/api/dashboard/query**");
    await sleep(3500);
    await page.close();
  }
} finally {
  await app.close();
}
console.log(bad ? `NG ${n} 件中 ${bad} 件が違う` : `OK（${n} 件）`);
process.exit(bad ? 1 : 0);
