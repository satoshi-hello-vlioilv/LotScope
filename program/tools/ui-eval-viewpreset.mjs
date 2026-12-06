// 見方（版 3.129.0。利用者の改良依頼 9 2026-11-27「変換表の適用や表示列も保存データの共有…開発者側で作った標準プリセットを適用したら変換表や表示列のカスタムも
// 適用した状態になる」。決め方: 採点「見方」（program/docs/SCORING_RECORDS.md の行） の H）を本物の窓の画面で確かめる評価関数。
//
//   TPA_UI_EXE=… TPA_UI_PROGRAM=<作業場所>/program node program/tools/ui-eval-viewpreset.mjs
//
// ① 道具の行の入口は「プリセット ▾」と「見方 ▾」の 2 つ（書式 ▾・表示の設定 ▾ は道具の行に無い）。面の頭の 1 行
// ② 自分だけ・全員（共有）・全員の既定 ★ に画面から保存し、置き場ごとに並ぶ。別のログイン ID の「自分だけ」は見えず、全員・全員の既定は見える
// ③ 差の数（隠す・出す・同じ・計算列 同じ・足す・残す・変換表 同じ・足す）が、node で別に数えた答えと同じ。確かめの窓の数の字も同じ
// ④ ★を当てると、列・計算列・ルールで作る列・変換表の当て方・並べ替えが一度に当たる: 見出しの列が当てた後の形と同じ・重量t＝重量/1000・
//    管理区分がルールを node で読んだ答えと同じ・設備_課 が変換表で読める・並べ替え。自分の列（寸法）は消えず隠れる・「自分の見方（当てる前）」が残る
// ⑤ 右下の知らせは 1 段で、［元に戻す］で表示列の設定が当てる前と同じに戻る
// ⑥ マスタに無い変換表の ⚠（行・札・確かめの窓）
// ⑦ 前の版から: 共有の書式の行が「全員（共有）」の見方に並んで当てられ、その条件はプリセット側（保存した見方）へ 1 度だけ移る。
//    この PC の colPresets が「自分だけ」へ 1 度だけ移る（2 度目に増えない）。まだ直していない表には★が開いたときに当たる
// ⑧ 外した物の働き: 面の下の段から 表示の設定 ▾（書き出し・読み込み・初期設定に戻す）・書式（共有の書式の面）・当てる所 が届く
// ⑨ 3 つの大きさで、面・確かめの窓・保存の面が画面に収まり、字の切れ・ボタンの字の折れ・行の重なりが無い
// ⑪ ★標準の［消す］（版 3.130.0）: 赤い字と枠の「★ 標準を消す…」・押すと赤い確かめの段に何が起きるか・焦点は「やめる」・やめると戻り消えない。3 つの大きさで
// ⑬ 道具の行の見方の名前（版 3.130.0）: 3 つの大きさで品質の一覧は名前が 1 字以上見え、見方の対象外の仕掛は「対象外」と理由・表示の設定 ▾ が届く
// ⑭ 見方の対象外の面（版 3.131.0）: 頭の説明を出さず、理由は 2 文で文ごとに 1 行（語の途中で折れない）・面に収まる
// ⑫ 前の名前（版 3.130.0）: 見方の面の下の段のボタンが前の名前「表示の設定 ▾」で、下の段が 1 段（3 つの大きさで）
// ⑩ 権限: 書けない人（一般ユーザー・閲覧のみ）は全員（共有）・全員の既定に置けず 403、自分だけは置ける（最後に。権限を下げると戻せない）
import fs from "node:fs";
import path from "node:path";
import { launch, sleep, parseView, STATES, workDir } from "./ui-harness.mjs";

const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${JSON.stringify(got).slice(0, 900)}`}`); if (!ok) fails.push(name); };
const errors = [];
const T = "lotlist:仕掛", Q = `target=${encodeURIComponent(T)}&source=lot&table=${encodeURIComponent("仕掛")}`;
const J = (m, b) => ({ method: m, headers: { "Content-Type": "application/json" }, body: JSON.stringify(b) });

/** 独立の答え: 見えている列（並びの列 → 並びに無い列は元の順・隠した列を除く） */
function visible(cols, l) {
  const made = [...new Set(Object.keys(l.formulas || {}).concat(Object.keys(l.ruleCols || {})))];
  const all = cols.concat(made.filter((c) => !cols.includes(c)));
  const order = (l.order || []).filter((c) => all.includes(c));
  return order.concat(all.filter((c) => !order.includes(c))).filter((c) => !(l.hidden || []).includes(c));
}
function diffTruth(cols, cur, std, conv) {
  const made = (l) => [...new Set(Object.keys(l.formulas || {}).concat(Object.keys(l.ruleCols || {})))];
  const keep = made(cur).filter((c) => !made(std).includes(c)), vc = visible(cols, cur), vs = visible(cols, std);
  const same = (c) => made(cur).includes(c) && (cur.formulas || {})[c] === (std.formulas || {})[c] && (cur.ruleCols || {})[c] === (std.ruleCols || {})[c];
  const refs = (l) => [...new Set(Object.values(l.formulas || {}).flatMap((e) => [...String(e).matchAll(/conv\(\s*(['"])(.*?)\1/g)].map((m) => m[2])))];
  const cc = refs(cur), cs = [...new Set(refs(std).concat(conv || []))];
  return { hide: vc.filter((c) => !vs.includes(c) && !keep.includes(c)).length, show: vs.filter((c) => !vc.includes(c)).length, same: vs.filter((c) => vc.includes(c)).length,
    calcSame: made(std).filter(same).length, calcAdd: made(std).filter((c) => !same(c)).length, calcKeep: keep.length,
    convSame: cs.filter((n) => cc.includes(n)).length, convAdd: cs.filter((n) => !cc.includes(n)).length };
}
/** 独立の答え: ルール「管理区分」（RC_RULE: 合金 A5052 かつ 板厚 ≥ 1 → 5052厚板・A3 で始まる → 3000系・ほか その他） */
// （画面のルールの読み〈LotListRules.match・textOf〉で、行の 合金・板厚 から別に読む。ui-eval-readcol.mjs の独立の答えと同じ）

/** 置き場（共有のフォルダ）の dashboards の行のファイル */
function rowsFile() {
  const hits = [];
  const walk = (d, depth) => { if (depth > 6) return; for (const f of fs.readdirSync(d, { withFileTypes: true })) { const p = path.join(d, f.name); if (f.isDirectory()) walk(p, depth + 1); else if (/^dashboards(\.json)?$/.test(f.name)) hits.push(p); } };
  walk(workDir(), 0);
  return hits;
}

const app = await launch();
try {
  const p = await app.newPage("light", parseView("1728x1152"));
  p.on("pageerror", (e) => errors.push(e.message));
  p.on("dialog", (d) => d.accept().catch(() => {}));
  const api = (url, init) => p.evaluate(async ({ url, init }) => { const r = await fetch(url, init); return { status: r.status, body: await r.json().catch(() => null) }; }, { url, init });
  const list = async () => (await api(`/api/views?${Q}`)).body;
  const go = async (name) => STATES.find(([n]) => n === name)[1](p);

  // ⑦ の前半: まだ直していない表に★が開いたときに当たる（cp-list の前に、表示列の設定が空のまま★を置いて開き直す）
  await go("list");
  await p.evaluate(async () => { ["tpa.lotlist.layout.v1", "tpa.lotlist.viewApplied.v1", "tpa.lotlist.viewsMoved.v1"].forEach((k) => TPA.local.set(k, {})); await TPA.saveUiState(); });
  const autoStd = await api("/api/views", J("POST", { name: "自動の標準", scope: "default", target: T, standard: true, body: { columns: { order: ["ロット番号", "設備", "不良名"], hidden: ["発生日"] } } }));
  await p.goto(p.url().replace(/#.*$/, "") + "#screen=list"); await p.reload(); await p.waitForSelector("#llBody tr[data-i]"); await p.waitForSelector(".vw-toast", { timeout: 10000 }).catch(() => {}); await sleep(800);
  const auto = await p.evaluate(() => ({ heads: [...document.querySelectorAll("#llHead th[data-col]")].slice(0, 3).map((t) => t.dataset.col), hidden: window.LotListColumns.layoutOf("lotlist:仕掛").hidden, toast: document.querySelector(".vw-toast")?.textContent || "" }));
  check("⑦ まだ直していない表には、開いたときに★標準が当たる（見出しの頭がロット番号・設備・不良名・発生日を隠す・知らせ）", auto.heads.join() === "ロット番号,設備,不良名" && auto.hidden.includes("発生日") && /自動の標準/.test(auto.toast), auto);
  await api(`/api/views/${autoStd.body.id}?rev=${autoStd.body.rev}`, { method: "DELETE" });

  // 場面: cp-list（計算列 4 つ＋変換表 課名を当てて保存した表・見方 4 つ）
  await go("cp-list"); await sleep(600);
  // ① 入口
  const bar = await p.evaluate(() => {
    const row = document.querySelector("#llColBtn").parentElement.parentElement, vis = (s) => { const e = document.querySelector(s); return !!(e && e.offsetParent && row.contains(e)); };
    return { preset: !!document.querySelector("#llPresetBtn")?.offsetParent, views: vis("#llViewsBtn"), fmt: vis("#llFormatBtn"), prof: vis("#llProfileBtn"), label: document.querySelector("#llViewsBtn")?.textContent || "" };
  });
  check("① 道具の行の入口は「プリセット ▾」と「見方 ▾」（書式 ▾・表示の設定 ▾ は道具の行に無い）・直した表は「標準と違う」", bar.preset && bar.views && !bar.fmt && !bar.prof && /標準と違う/.test(bar.label), bar);
  await p.click("#llViewsBtn"); await p.waitForSelector("#llViewsPanel .vw-row");
  const head = await p.$eval("#llViewsPanel .vw-head small", (e) => e.textContent);
  check("① 面の頭の 1 行（何が入るか・条件はプリセットへ）", /表示列・計算列・ルール・変換表の当て方・並べ替え/.test(head) && /条件は「プリセット」/.test(head), head);

  // ⑧ 外した物の働き
  const old = await p.evaluate(() => ({ prof: !!document.querySelector("#llViewsPanel #llProfileBtn"), fmt: !!document.querySelector("#llViewsPanel #llFormatBtn"), to: !!document.querySelector("#llViewsPanel [data-vw-to]") }));
  await p.click("#llViewsPanel #llProfileBtn"); await sleep(600);
  const prof = await p.evaluate(() => { const m = document.querySelector("#llProfileMenu"); return { open: !!(m && !m.hidden), items: [...(m ? m.querySelectorAll("[data-act]") : [])].map((b) => b.dataset.act) }; });
  await p.keyboard.press("Escape"); await sleep(200);
  if (!(await p.$("#llViewsPanel"))) await p.click("#llViewsBtn"), await p.waitForSelector("#llViewsPanel .vw-row");
  await p.click("#llViewsPanel #llFormatBtn"); await sleep(900);
  const fmt = await p.evaluate(() => { const m = document.querySelector("#llFormatPanel"); return { open: !!(m && !m.hidden && m.getClientRects().length) }; });
  check("⑧ 面の下の段から 表示の設定 ▾（書き出し・読み込み・初期設定に戻す）と書式（共有の書式の面）と当てる所が届く",
    old.prof && old.fmt && old.to && prof.open && ["export", "import", "reset"].every((a) => prof.items.includes(a)) && fmt.open, { old, prof, fmt });
  await p.keyboard.press("Escape"); await p.keyboard.press("Escape"); await p.evaluate(() => window.LotListViews.close()); await sleep(300);

  // ② 3 つの置き場に画面から保存
  for (const [name, scope] of [["見方A 自分", "me"], ["見方A 全員", "all"], ["見方A 既定", "default"]]) {
    await p.click("#llViewsBtn"); await p.waitForSelector("#llViewsPanel .vw-row"); await p.click('#llViewsPanel [data-vw-act="save"]');
    await p.fill("#vwName", name); await p.check(`input[name="vwScope"][value="${scope}"]`); await sleep(150);
    const label = await p.$eval("#vwDoSave", (b) => b.textContent);
    await p.click("#vwDoSave"); await p.waitForSelector(".vw-toast"); await sleep(500);
    const l = await list(), it = l.items.find((x) => x.name === name);
    check(`② 「${name}」を ${scope} に保存（ボタンの字「${label}」）・置き場が ${scope}`, !!it && it.scope === scope && /〔.+〕に保存/.test(label), it && { scope: it.scope, label });
  }
  // 別のログイン ID: 自分だけの行の持ち主を書き換えると見えない・全員と全員の既定は見える
  const files = rowsFile();
  let otherOk = false, otherGot = files;
  if (files.length) {
    const f = files[0], data = JSON.parse(fs.readFileSync(f, "utf-8")), rows = Array.isArray(data) ? data : data.rows || data.items || [];
    const mine = rows.find((r) => r["名前"] === "見方A 自分");
    if (mine) { mine["ログインID"] = "ほかの人"; fs.writeFileSync(f, JSON.stringify(data)); await sleep(1200);
      const l = await list(), names = l.items.map((x) => x.name);
      otherOk = !names.includes("見方A 自分") && names.includes("見方A 全員") && names.includes("見方A 既定"); otherGot = names; }
  }
  check("② ほかのログイン ID の「自分だけ」は見えず、全員（共有）・全員の既定は見える", otherOk, otherGot);

  // ③ 差の数
  const L0 = await list(), std = L0.items.find((x) => String(x.id) === String(L0.standardId));
  const before = await p.evaluate(() => ({ layout: window.LotListColumns.layoutOf("lotlist:仕掛"), cols: window.LotList.formats.here().columns.filter((c) => !window.LotListColumns.isComputed("lotlist:仕掛", c)) }));
  const truth = diffTruth(before.cols, before.layout, std.body.columns, (std.body.conv || []).map((c) => c.name));
  const plan = await p.evaluate((x) => window.LotListViews.plan(x), std);
  const pc = plan.counts, same = Object.keys(truth).every((k) => truth[k] === pc[k]);
  check("③ 差の数（隠す・出す・同じ・計算列・変換表）が node で別に数えた答えと同じ", same && truth.hide > 0 && truth.calcKeep === 1, { truth, server: pc });
  await p.click("#llViewsBtn"); await p.waitForSelector("#llViewsPanel .vw-row.is-std"); await p.click("#llViewsPanel .vw-row.is-std .vw-diffbtn"); await p.waitForSelector(".vw-win .vw-dl");
  const winNums = await p.evaluate(() => Object.fromEntries([...document.querySelectorAll(".vw-win .vw-dg")].flatMap((g) => [...g.querySelectorAll(".vw-dt")].map((t) => [`${g.querySelector("h5").textContent}|${t.textContent.replace(/[\d列]+/g, "").trim()}`, Number((t.textContent.match(/\d+/) || [0])[0])]))));
  check("③ 確かめの窓の数の字が同じ（表示列 隠す・出す・同じ／計算列 同じ・足す・残す）",
    winNums["表示列|− 隠す"] === truth.hide && (winNums["表示列|＋ 出す"] || 0) === truth.show && winNums["表示列|＝ 同じ"] === truth.same
    && winNums["計算列|＝ 同じ"] === truth.calcSame && (winNums["計算列|＋ 足す"] || 0) === truth.calcAdd && winNums["計算列|◇ 残す"] === truth.calcKeep, winNums);

  // ④ 当てる
  await p.click('.vw-win [data-vw-w="apply"]'); await p.waitForSelector(".vw-toast"); await sleep(1500);
  const after = await p.evaluate(() => {
    const heads = [...document.querySelectorAll("#llHead th[data-col]")].map((t) => t.dataset.col);
    const idx = (c) => heads.indexOf(c);
    const rows = [...document.querySelectorAll("#llBody tr[data-i]")].slice(0, 30).map((tr) => { const td = tr.querySelectorAll("td"); const v = (c) => (idx(c) >= 0 ? (td[idx(c)]?.textContent || "").trim() : null); return { 重量: v("重量"), 重量t: v("重量t"), 合金: v("合金"), 板厚: v("板厚"), 管理区分: v("管理区分"), 設備_課: v("設備_課"), 発生日: v("発生日") }; });
    rows.forEach((r) => { const hit = window.LotListRules.match("管理区分", r, "管理区分"); r.want = hit ? String(window.LotListRules.textOf(hit, r) ?? "") : ""; });
    return { heads, rows, layout: window.LotListColumns.layoutOf("lotlist:仕掛"), sorts: window.LotList.formats.capture().sorts || [], toast: document.querySelector(".vw-toast"), };
  });
  const wantHeads = visible(before.cols, plan.merged);
  check("④ 見出しの列が、当てた後の形（見方の 18 列）と同じ", JSON.stringify(after.heads) === JSON.stringify(wantHeads), { got: after.heads, want: wantHeads });
  const num = (s) => Number(String(s).replace(/,/g, ""));
  const badT = after.rows.filter((r) => r.重量 && Math.abs(num(r.重量t) - num(r.重量) / 1000) > 1e-6);
  const badK = after.rows.filter((r) => r.管理区分 !== r.want);
  check("④ 計算列 重量t＝重量/1000・ルールで作る列 管理区分 がルールを行の値から別に読んだ答えと同じ（30 行）", after.rows.length >= 20 && !badT.length && !badK.length, { badT: badT.slice(0, 3), badK: badK.slice(0, 3) });
  check("④ 変換表の当て方（設備_課）が当たり値が読める", after.rows.filter((r) => r.設備_課).length >= 10, after.rows.slice(0, 3));
  check("④ 並べ替え（発生日の新しい順）も当たる", after.sorts.length === 1 && after.sorts[0].column === "発生日" && after.sorts[0].dir === "desc", after.sorts);
  check("④ 見方に無い自分の列（寸法）は消えず隠れる", "寸法" in after.layout.formulas && after.layout.hidden.includes("寸法") && !after.heads.includes("寸法"), { f: Object.keys(after.layout.formulas), hidden: after.layout.hidden.includes("寸法") });
  const L1 = await list();
  check("④ 当てる前の形が「自分の見方（当てる前）」として自分だけに残る", L1.items.some((x) => x.name === "自分の見方（当てる前）" && x.scope === "me" && JSON.stringify(x.body.columns.order) === JSON.stringify(before.layout.order)), L1.items.map((x) => [x.name, x.scope]));
  // ⑤ 知らせと元に戻す
  const tb = await p.evaluate(() => { const t = document.querySelector(".vw-toast"), r = t.getBoundingClientRect(), b = t.querySelector("[data-vw-undo]"); return { h: r.height, one: [...t.children].every((c) => c.getClientRects().length <= 1 && c.scrollWidth <= c.clientWidth + 1), undo: !!b, right: r.right <= innerWidth }; });
  check("⑤ 右下の知らせは 1 段で、字が切れず［元に戻す］がある", tb.h <= 56 && tb.one && tb.undo && tb.right, tb);
  await p.click(".vw-toast [data-vw-undo]"); await sleep(1200);
  const undone = await p.evaluate(() => window.LotListColumns.layoutOf("lotlist:仕掛"));
  check("⑤ 元に戻すで表示列の設定が当てる前と同じ", JSON.stringify(undone) === JSON.stringify(before.layout), { order: undone.order.slice(0, 5) });

  // ⑥ 無い変換表
  await p.click("#llViewsBtn"); await p.waitForSelector("#llViewsPanel .vw-row");
  const miss = await p.evaluate(() => { const r = [...document.querySelectorAll("#llViewsPanel .vw-row")].find((x) => x.querySelector(".vw-rn b").textContent === "薄板の確認"); return r ? { line: r.querySelector(".vw-miss")?.textContent || "", chip: !!r.querySelector(".vw-c.is-ng") } : null; });
  check("⑥ マスタに無い変換表（旧課名）は行に ⚠ と赤の札", !!miss && /⚠ 変換表「旧課名」がマスタにありません/.test(miss.line) && miss.chip, miss);
  await p.evaluate(() => { const r = [...document.querySelectorAll("#llViewsPanel .vw-row")].find((x) => x.querySelector(".vw-rn b").textContent === "薄板の確認"); r.querySelector(".vw-more").click(); });
  await p.waitForSelector(".vw-win"); await p.click('.vw-win [data-vw-tab="diff"]'); await sleep(300);
  const missWin = await p.$eval(".vw-win", (w) => w.querySelector(".vw-dl.is-ng")?.textContent || "");
  check("⑥ 確かめの窓の差にも ⚠ 無い（旧課名）", /無い/.test(missWin) && /旧課名/.test(missWin), missWin);
  await p.click(".vw-win [data-vw-close]"); await sleep(300);

  // ⑦ 前の版から: 共有の書式 → 全員（共有）の見方・条件はプリセット側へ 1 度だけ。colPresets → 自分だけへ 1 度だけ
  const fmt7 = await api("/api/masters/formats", J("POST", { name: "前の書式", source: "lot", table: "仕掛", origin: "", note: "",
    body: { columns: { order: ["ロット番号", "不良名", "設備"], hidden: ["発生日"] }, filters: [{ column: "設備", op: "equals", value: "L-1" }] } }));
  await p.evaluate(async () => { TPA.local.set("tpa.lotlist.colPresets.v1", [{ table: "仕掛", name: "この PC の設定", body: { order: ["設備", "ロット番号"], hidden: [] }, savedAt: "" }]); await TPA.saveUiState(); });
  await p.evaluate(() => window.LotListViews.refresh()); await sleep(1500);
  await p.evaluate(() => window.LotListViews.refresh()); await sleep(1500);   // 2 度目に増えない
  const L2 = await list(), fm = L2.items.find((x) => x.name === "前の書式");
  const pre = await p.evaluate(() => TPA.local.get("tpa.lotlist.views.v1", []).filter((v) => v.name === "前の書式"));
  check("⑦ 共有の書式の行が「全員（共有）」の見方として並ぶ（書式から）", fmt7.status < 300 && !!fm && fm.scope === "all" && fm.migrated && fm.migrated.from === "display_formats", { st: fmt7.status, fm });
  check("⑦ 書式の条件はプリセット側の保存した見方へ 1 度だけ移る", pre.length === 1 && pre[0].filters.length === 1 && pre[0].filters[0].value === "L-1", pre);
  check("⑦ この PC の表示列の保存した設定（colPresets）が「自分だけ」へ 1 度だけ移る", L2.items.filter((x) => x.name === "この PC の設定" && x.scope === "me").length === 1, L2.items.map((x) => x.name));
  const fmtList = (await api("/api/masters/formats?source=lot")).body.items || [];
  check("⑦ 前の共有の書式の行は消えない", fmtList.some((x) => x.name === "前の書式"), fmtList.map((x) => x.name));
  await p.evaluate((id) => window.LotListViews.apply(id), fm.id); await sleep(1200);
  const fh = await p.evaluate(() => [...document.querySelectorAll("#llHead th[data-col]")].slice(0, 3).map((t) => t.dataset.col));
  check("⑦ 書式から移した見方を当てられる（見出しの頭が ロット番号・不良名・設備）", fh.join() === "ロット番号,不良名,設備", fh);
  await p.evaluate(() => window.LotListViews.undo()); await sleep(800);

  // ⑨ 3 つの大きさ
  for (const v of ["1728x1152", "1536x864", "1280x720"]) {
    const [w, h] = v.split("x").map(Number); await p.setViewportSize({ width: w, height: h }); await sleep(500);
    const fit = async (what) => p.evaluate((what) => {
      const box = document.querySelector(what === "win" ? ".vw-win" : "#llViewsPanel"); if (!box) return { none: true };
      const r = box.getBoundingClientRect();
      const cut = [...box.querySelectorAll(".vw-rn b, .vw-ds, .vw-dt, .vw-c, .vw-sc b, .vw-sc small, .vw-pt b, .vw-miss, h5, .vw-badge, .vw-wh small")].filter((e) => e.offsetParent && e.scrollWidth > e.clientWidth + 1).map((e) => e.textContent.slice(0, 30));
      const wrap = [...box.querySelectorAll("button")].filter((b) => b.offsetParent && b.getBoundingClientRect().height > 40).map((b) => b.textContent);
      const rows = [...box.querySelectorAll(".vw-row")].map((x) => x.getBoundingClientRect());
      const overlap = rows.some((a, i) => rows.slice(i + 1).some((b) => a.bottom > b.top + 1 && b.bottom > a.top + 1));
      const scrollY = box.querySelector(".vw-body") ? box.querySelector(".vw-body").scrollHeight > box.querySelector(".vw-body").clientHeight + 1 : box.scrollHeight > box.clientHeight + 1;
      return { inView: r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight, cut, wrap, overlap, scrollY };
    }, what);
    await p.click("#llViewsBtn"); await p.waitForSelector("#llViewsPanel .vw-row"); const a = await fit("pop");
    check(`⑨ ${v}: 見方の面が画面に収まり、字の切れ・ボタンの字の折れ・行の重なりが無い`, a.inView && !a.cut.length && !a.wrap.length && !a.overlap, a);
    await p.click("#llViewsPanel .vw-row.is-std .vw-diffbtn"); await p.waitForSelector(".vw-win .vw-dl"); const b = await fit("win");
    check(`⑨ ${v}: 確かめの窓が収まり、差の字が切れず・折れず、送らずに全部見える`, b.inView && !b.cut.length && !b.wrap.length && !b.scrollY, b);
    await p.click('.vw-win [data-vw-tab="content"]'); await sleep(200); const b2 = await fit("win");
    check(`⑨ ${v}: 確かめの窓の「中身」も収まる`, b2.inView && !b2.cut.length && !b2.wrap.length, b2);
    // ⑪ ★標準の消す（版 3.130.0）: 危ない操作の形（赤い字と枠）・押すと赤い確かめの段に何が起きるか・焦点は「やめる」・やめると元の段・消さない
    const del = await p.$eval('.vw-win [data-vw-w="del"]', (b) => { const c = getComputedStyle(b), red = (x) => { const m = x.match(/\d+/g).map(Number); return m[0] > 140 && m[0] > m[1] * 1.6 && m[0] > m[2] * 1.6; };
      return { text: b.textContent, color: c.color, border: c.borderTopColor, red: red(c.color) && red(c.borderTopColor) }; });
    await p.click('.vw-win [data-vw-w="del"]'); await sleep(250);
    const ask = await p.evaluate(() => { const a = document.querySelector(".vw-win .vw-delask"), w = document.querySelector(".vw-win"); if (!a) return null; const r = a.getBoundingClientRect(), q = w.getBoundingClientRect();
      const lines = (el) => { const rg = document.createRange(); rg.selectNodeContents(el); return new Set([...rg.getClientRects()].filter((x) => x.width > 0).map((x) => Math.round(x.top))).size; };
      return { text: a.textContent, focus: document.activeElement?.dataset?.vwW, yes: a.querySelector("[data-vw-w=delyes]")?.className, acts: document.querySelector(".vw-win .vw-wacts").hidden,
        inside: r.left >= q.left - 1 && r.right <= q.right + 1 && r.bottom <= q.bottom + 1 && q.bottom <= innerHeight, headLines: lines(a.querySelector("b")),
        wrap: [...a.querySelectorAll("button")].some((b) => b.getBoundingClientRect().height > 40),
        // 版 3.130.0（作った後の採点 b）: 説明は文ごとに 1 行で、短い語だけが次の行に回らない
        sents: [...a.querySelectorAll(".vw-dl2")].map((x) => ({ t: x.textContent, rows: ((el) => { const w = document.createTreeWalker(el, NodeFilter.SHOW_TEXT), cs = []; let t; while ((t = w.nextNode())) { if (!t.textContent.trim()) continue; const rg = document.createRange(); rg.selectNodeContents(t); for (const q of rg.getClientRects()) if (q.width > 0) cs.push((q.top + q.bottom) / 2); }
        cs.sort((a, b) => a - b); return cs.reduce((n, c, i) => n + (i && c - cs[i - 1] > 6 ? 1 : 0), cs.length ? 1 : 0); })(x) })) }; });
    check(`⑪ ${v}: ★標準の［消す］は危ない操作の形（赤い字と枠「★ 標準を消す…」）`, /★ 標準を消す/.test(del.text) && del.red, del);
    check(`⑪ ${v}: 押すと赤い確かめの段に「★標準が無くなります」と何が起きるか・焦点は「やめる」・消すは赤・窓に収まり見出しは 1 行・ボタンが折れない`,
      !!ask && /★標準が無くなります/.test(ask.text) && /直していない人/.test(ask.text) && /そのまま/.test(ask.text) && ask.focus === "delno" && /btn-danger/.test(ask.yes || "") && ask.acts && ask.inside && ask.headLines === 1 && !ask.wrap, ask);
    check(`⑪ ${v}: 確かめの段の説明は文ごとに 1 行（${ask && ask.sents.length} 文）で、語の途中で折れず短い語だけの行が無い`, !!ask && ask.sents.length === 2 && ask.sents.every((x) => x.rows === 1), ask && ask.sents);
    await p.click('.vw-win [data-vw-w="delno"]'); await sleep(200);
    const back = await p.evaluate(() => ({ ask: !!document.querySelector(".vw-win .vw-delask"), acts: !document.querySelector(".vw-win .vw-wacts").hidden }));
    const still = (await api(`/api/views?${Q}`)).body;
    check(`⑪ ${v}: やめると元の段に戻り、★標準は消えていない`, !back.ask && back.acts && !!still.standardId, { back, std: still.standardId });
    await p.click(".vw-win [data-vw-close]"); await sleep(200);
    // ⑫ 前の名前「表示の設定」（版 3.130.0）: 見方の面の下の段のボタンに「表示の設定」の字が見える
    await p.click("#llViewsBtn"); await p.waitForSelector("#llViewsPanel .vw-row");
    const old = await p.$eval("#llViewsPanel #llProfileBtn", (b) => { const f = b.closest(".vw-foot"), mids = [...f.children].filter((x) => x.getClientRects().length && x.getBoundingClientRect().width > 0).map((x) => { const r = x.getBoundingClientRect(); return Math.round((r.top + r.bottom) / 2); });
      return { text: b.textContent, title: b.title, h: Math.round(b.getBoundingClientRect().height), footRows: Math.max(...mids) - Math.min(...mids) <= 6 ? 1 : 2 }; });
    check(`⑫ ${v}: 見方の面の下の段に前の名前「表示の設定 ▾」（説明に 書き出す・読み込む）・ボタンが折れず、下の段が 1 段`, /^表示の設定/.test(old.text) && /書き出す・読み込む/.test(old.title) && old.h <= 34 && old.footRows === 1, old);
    await p.evaluate(() => window.LotListViews.close()); await sleep(200);
    await p.click("#llViewsBtn"); await p.waitForSelector("#llViewsPanel .vw-row"); await p.click('#llViewsPanel [data-vw-act="save"]'); await p.fill("#vwName", "品質の標準"); await sleep(200); const c = await fit("pop");
    check(`⑨ ${v}: 保存の面（置き場の 3 枚・★標準にする・〔全員の既定〕に上書き保存）が収まり、切れ・折れが無い`, c.inView && !c.cut.length && !c.wrap.length && !c.scrollY, c);
    await p.evaluate(() => window.LotListViews.close()); await sleep(200);
    // ⑬（版 3.130.0。作った後の採点 c）: 道具の行の「見方 … ▾」の名前が 1 字以上読める。見方の対象外の表（仕掛）では「対象外」と言い、
    // 面に理由と「表示の設定 ▾」「書式 ▾」（置くボタンは出さない）。道具の行は 1 段のまま
    const nameOf = () => p.evaluate(() => { const n = document.querySelector("#llViewsBtn .vw-now"), bar = document.querySelector("#llViewsBtn").parentElement;
      const kids = [...bar.children].filter((x) => x.offsetParent && x.getBoundingClientRect().width > 0).map((x) => { const r = x.getBoundingClientRect(); return Math.round((r.top + r.bottom) / 2); });
      return { text: n.textContent, w: Math.round(n.clientWidth), cut: n.scrollWidth > n.clientWidth + 1, rows: Math.max(...kids) - Math.min(...kids) <= 8 ? 1 : 2,
        tall: [...bar.querySelectorAll("button")].filter((b) => b.offsetParent && b.getBoundingClientRect().height > 40).map((b) => b.textContent) }; });
    const nq = await nameOf();
    check(`⑬ ${v}: 品質の一覧で見方の名前（${nq.text}）が「…」でなく 1 字以上見える・道具の行が 1 段・ボタンが折れない`, nq.text !== "…" && nq.w >= 24 && nq.rows === 1 && !nq.tall.length, nq);
    await p.evaluate(() => TPA.app.showScreen("src:wip")); await sleep(2500);
    const nw = await nameOf();
    check(`⑬ ${v}: 仕掛（見方の対象外）では名前が「対象外」で切れず、道具の行が 1 段・ボタンが折れない`, nw.text === "対象外" && !nw.cut && nw.rows === 1 && !nw.tall.length, nw);
    await p.click("#llViewsBtn"); await sleep(600);
    const wp = await p.evaluate(() => { const el = document.querySelector("#llViewsPanel"); return el && { msg: el.querySelector(".vw-empty")?.textContent || "", prof: !!el.querySelector("#llProfileBtn"), fmt: !!el.querySelector("#llFormatBtn"), save: !!el.querySelector('[data-vw-act="save"]') }; });
    check(`⑬ ${v}: 仕掛で開いた面に「対象外」の理由・表示の設定 ▾・書式 ▾ があり、置くボタンは無い`, !!wp && /対象外/.test(wp.msg) && wp.prof && wp.fmt && !wp.save, wp);
    // ⑭（版 3.131.0。採点「版 3.130.0 の仕上げ」（program/docs/SCORING_RECORDS.md の行） の built_2 の勧め 1）: 対象外の面は頭の説明（small）を出さず、理由は 2 文で文ごとに 1 行（語の途中で折れない）・面に収まる
    const wo = await p.evaluate(() => { const el = document.querySelector("#llViewsPanel"); if (!el) return null; const q = el.getBoundingClientRect();
      const rows = (x) => { const w = document.createTreeWalker(x, NodeFilter.SHOW_TEXT), cs = []; let t; while ((t = w.nextNode())) { if (!t.textContent.trim()) continue; const rg = document.createRange(); rg.selectNodeContents(t); for (const r of rg.getClientRects()) if (r.width > 0) cs.push((r.top + r.bottom) / 2); }
        cs.sort((a, b) => a - b); return cs.reduce((n, c, i) => n + (i && c - cs[i - 1] > 6 ? 1 : 0), cs.length ? 1 : 0); };
      const sm = el.querySelector(".vw-head small");
      return { head: !!(sm && sm.getClientRects().length && sm.textContent.trim()), sents: [...el.querySelectorAll(".vw-offwhy .vw-dl2")].map((x) => { const r = x.getBoundingClientRect();
        return { t: x.textContent, rows: rows(x), inside: r.left >= q.left - 1 && r.right <= q.right + 1, cut: x.scrollWidth > x.clientWidth + 1 }; }), inView: q.left >= 0 && q.right <= innerWidth && q.bottom <= innerHeight }; });
    check(`⑭ ${v}: 仕掛の対象外の面に頭の説明が無く、理由は 2 文（対象外・使える物）で文ごとに 1 行・面に収まる`,
      !!wo && !wo.head && wo.sents.length === 2 && /対象外/.test(wo.sents[0].t) && /表示の設定/.test(wo.sents[1].t) && wo.sents.every((x) => /。$/.test(x.t) && x.rows === 1 && x.inside && !x.cut) && wo.inView, wo);
    await p.evaluate(() => window.LotListViews.close()); await p.evaluate(() => TPA.app.showScreen("list")); await sleep(2000);
  }
  await p.setViewportSize({ width: 1728, height: 1152 });

  // ⑩ 権限（最後に。自分の権限区分は自分では変えられないので、マスタ編集を「閲覧のみ」に下げる。開発者でない人の全員の既定は cargo test の
  //    view_presets::tests::only_writers_place_shared_views が見る）
  const acc = (await api("/api/masters/access")).body, me = acc.items.find((x) => x.id === acc.matchedId);
  const down = await api(`/api/masters/access/${me.id}`, J("PUT", { ...me, "マスタ編集": "閲覧のみ", base_rev: me.rev }));
  await sleep(2500);
  const body = { columns: { order: ["ロット番号"] } };
  const st = { all: (await api("/api/views", J("POST", { name: "書けない人 全員", scope: "all", target: T, body }))).status,
    me: (await api("/api/views", J("POST", { name: "書けない人 自分", scope: "me", target: T, body }))).status };
  const L9 = await list();
  check("⑩ マスタを書けない人は全員（共有）に置けず 403、自分だけは置ける（一覧の canEditCommon も偽）", down.status < 300 && st.all === 403 && st.me === 201 && L9.canEditCommon === false, { down: down.status, st, can: L9.canEditCommon });
  await p.evaluate(() => window.LotListViews.refresh()); await sleep(1200);
  await p.click("#llViewsBtn"); await p.waitForSelector("#llViewsPanel .vw-row"); await p.click('#llViewsPanel [data-vw-act="save"]'); await sleep(300);
  const sc = await p.evaluate(() => Object.fromEntries([...document.querySelectorAll('input[name="vwScope"]')].map((i) => [i.value, !i.disabled])));
  check("⑩ 画面でも全員（共有）は選べない（理由は札の題）", sc.me === true && sc.all === false, sc);
  check("頁の誤りが無い", !errors.length, errors);
} finally {
  await app.close();
}
console.log(fails.length ? `NG ${fails.length} 件` : "OK");
process.exit(fails.length ? 1 : 0);
