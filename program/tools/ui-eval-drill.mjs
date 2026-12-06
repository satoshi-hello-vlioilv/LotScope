// 評価関数（開発用）: 明細の分析（版 3.141.0。画面いっぱいの窓で、絞った明細を何回でも分け直す。前の形は版 3.126.0 のダッシュボードの数から明細へ）。
//   node program/tools/ui-eval-drill.mjs        （3 つの大きさ 1728・1536×864・1280×720 で流す。1 つだけなら引数に 1280x720 など）
// 利用者の改良依頼 2026-12-04「ドリルダウンを繰り返し、ドリルダウン後の再分析が何回でもできる形に。画面いっぱいのモーダルで、ドリルダウンした対象データで再分析。
// 項目はドラッグ＆ドロップで設定して、複数項目を階層構造で解析」。決め方は 採点「明細の分析」（program/docs/SCORING_RECORDS.md の行）。
// ① 数を押すと明細: 合わせた表のセル（L-1・CR1）・まとまりの計（総計）・前日の実績の直のセル（作業実績）・横棒（保留）・数字（仕掛ロット数・前日の実績本数）で、
//    明細の行の数・ロット数・確かめが、パネルの数と同じで、サーバーへ別に尋ねた答えとも同じ。独立の答え: 仕掛の全部の行を一覧の道（/api/src/wip）で読み、
//    パネルと同じ決まり（残仕掛設備ｺｰｽ の先頭の設備を NFKC で読みそろえ・仕掛区分）で数えた数とも同じ
// ② ダブルクリック・右クリックの「この数の明細を見る」でも開く
// ③ 繰り返しの分析: 左の列の ＋ と、列を「分ける」へ引いて置く（ドラッグ＆ドロップ）で 2 段の階層 → 階層の数（1 段目・2 段目）が独立の答え（仕掛の行を
//    同じ列の値で数えた数）と同じ・子の計が親 → 2 段目の節を選ぶと、明細の行がその節の行（行の数と全部の行の値）→「この中で分析 ›」で絞った段
//    （パンくずが伸びる・行の数が独立の答え・残りの段で分ける）を 4 回まで続ける → パンくずで途中の段・いちばん上へ戻る・Esc は 選んだ節を外す→1 つ前の段→閉じる。
//    数える を「合計」にすると、節の値が独立の答えの合計
// ④ 一時的: 開いて閉じた後、組みが変わっていない（保存していない変更の印が出ない・覚えた見え方に明細が無い）
// ⑤ 一覧で開く（同じ件数・帯「明細（一時の絞り）」）・コピー（全部の行）
// ⑥ 出せない形: ガント・差は理由の 1 行（空の表を出さない）
// ⑦ 画面いっぱいの窓: 窓が画面のほぼ全部（左右上下 24px 以内）を覆い、押した数の印（dd-src）と押したパネルの縁は窓の下に残る
// ⑧ 3 つの大きさで、頭の帯・パンくず・列の面・分ける／数える・階層の表・明細の行が窓に収まり、押す手（この中で分析・＋）が切れない・重ならない・
//    語の途中で折れない。明細の行の表の高さは行の高さの倍数
// ⑨ 右・左に続く列（版 3.127.0）: 表の上の札「あと n 列 ›」「‹ 前 n 列」の n・細い送り棒・押すと列の区切りで送る・描き直しても送り位置が戻らない
// ⑩ 色の意味（版 3.127.0）: 範囲の札と組みに使った列は、押したパネルの橙と別の色
// ⑪ 道具の行の知らせ（版 3.135.0。1 つ目の大きさだけ）: 読めなかった知らせも 6 秒で消え、後に回した知らせが続いて出る・編集中は出さない
// 全部合えば終了コード 0。
import { launch, sleep, parseView, waitDash } from "./ui-harness.mjs";

const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${JSON.stringify(got).slice(0, 700)}`}`); if (!ok) fails.push(name); };
const VIEWS = process.argv[2] ? [process.argv[2]] : ["1728x1152", "1536x864", "1280x720"];
const P = (id) => `#dashGrid .db-p[data-id="${id}"]`;
const errors = [];

/** 明細の窓の今（段・答え） */
const drillNow = (p) => p.evaluate(() => {
  const box = document.querySelector("#dashDrill"), st = window.DashDrill._state();
  if (!box) return { open: false, ...st };
  return { open: true, ...st, cur: st.tabs[st.cur] || {}, crumbs: [...box.querySelectorAll(".dd2-cr")].map((b) => b.textContent.trim()),
    rows: box.querySelectorAll(".dd-t tbody tr:not(.dd-pad)").length, msg: box.querySelector(".dd-msg")?.textContent || "" };
});
const waitDrill = (p) => p.waitForFunction(() => { const s = window.DashDrill && window.DashDrill._state(); const t = s && s.tabs[s.cur]; return t && !t.loading && (t.total != null || t.unsupported || t.err); }, null, { timeout: 15000 });
/** 画面の答えのセルの数（パネルの数） */
const cellOf = (p, id, r, c = [], m = 0, g = null) => p.evaluate(({ id, r, c, m, g }) => {
  const a = Dashboard._state().answers[id]; const d = g == null ? a : a.groups[g];
  const x = (d.cells || []).find((y) => JSON.stringify(y.r) === JSON.stringify(r) && JSON.stringify(y.c) === JSON.stringify(c));
  return x ? x.v[m] : null;
}, { id, r, c, m, g });
/** 別に尋ねた答え（同じ組み） */
const askDrill = (p, id, drill) => p.evaluate(async ({ id, drill }) => {
  const r = await fetch("/api/dashboard/drill", TPA.json("POST", { panel: Dashboard._asked(id), drill: { ...drill, limit: 1 } })); return r.json();
}, { id, drill });
const clickDr = async (p, sel, how = "click") => { const el = await p.$(sel); if (!el) return false; if (how === "dbl") await el.dblclick(); else await el.click(); await waitDrill(p).catch(() => {}); await sleep(250); return true; };

/** 見た目: 窓の中の部品が窓に収まり、字が切れず、語の途中で折れない・押す手が届く */
const layout = (p) => p.evaluate(() => {
  const box = document.querySelector("#dashDrill .dd2-box"); if (!box) return { bad: ["窓が無い"] };
  const B = box.getBoundingClientRect(), bad = [];
  const inside = (el, name, R = B) => { const r = el.getBoundingClientRect(); if (r.width && (r.left < R.left - 1 || r.right > R.right + 1 || r.top < R.top - 1 || r.bottom > R.bottom + 1)) bad.push(`${name} が外`); };
  for (const [sel, name] of [[".dd2-hd", "頭の帯"], [".dd2-fields", "列の面"], [".dd2-setup", "分ける・数える"], [".dd2-tree", "階層の表"], [".dd-ttl", "題の行"], [".dd-chips", "範囲の札"], [".dd-ft", "押す手"], [".dd-sum", "計の行"], [".dd-tw", "表"]]) { const el = box.querySelector(sel); if (el && el.getClientRects().length) inside(el, name); }
  for (const el of box.querySelectorAll(".dd2-hd > *:not(.dd-sp):not(.dd2-crumbs), .dd2-cr, .dd-ft > *, .dd-c, .dd-ttl > *, .dd-sum, .dd2-close, .dd2-sb, .dd2-go, .dd2-slot .pv-chip, .dd2-vb, .dd-side:not([hidden])")) {
    if (el.hidden || !el.getClientRects().length) continue;
    if (el.scrollWidth > el.clientWidth + 1 && getComputedStyle(el).overflow !== "visible") bad.push(`切れる: ${el.textContent.trim().slice(0, 20)}`);
    const lh = parseFloat(getComputedStyle(el).lineHeight) || 18;
    if (!el.matches(".dd-ttl, .dd2-cr") && el.getBoundingClientRect().height > lh * 1.8 + 8) bad.push(`折れる: ${el.textContent.trim().slice(0, 20)}`);
  }
  // 頭の帯の部品が重ならない
  const parts = [...box.querySelectorAll(".dd2-hd > *:not(.dd-sp):not(.dd2-crumbs), .dd2-cr")].map((x) => [x.textContent.trim().slice(0, 12), x.getBoundingClientRect()]);
  for (let i = 0; i < parts.length; i++) for (let j = i + 1; j < parts.length; j++) { const a = parts[i][1], b = parts[j][1]; if (a.width && b.width && Math.min(a.right, b.right) - Math.max(a.left, b.left) > 1 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 1) bad.push(`重なる: ${parts[i][0]} と ${parts[j][0]}`); }
  // 階層の表の押す手（この中で分析）が表の中に見えている（右で切れて届かない形を落とす）
  const tree = box.querySelector(".dd2-tree");
  if (tree && tree.getClientRects().length) { const T = tree.getBoundingClientRect(); for (const g of tree.querySelectorAll(".dd2-go")) { const r = g.getBoundingClientRect(); if (r.width && (r.right > T.right + 1 || r.left < T.left - 1)) { bad.push(`届かない: 「${g.textContent.trim()}」が階層の表の外`); break; } } }
  // 明細の行の表の高さ＝見出し＋行の高さの倍数（行の途中で切らない）
  const tw = box.querySelector(".dd-tw"), th = box.querySelector(".dd-t thead")?.getBoundingClientRect().height || 0;
  if (tw && tw.getClientRects().length) { const k = (tw.clientHeight - th) / 27; if (Math.abs(k - Math.round(k)) > 0.15 && tw.scrollHeight > tw.clientHeight + 2) bad.push(`表の高さが行の倍数でない（${tw.clientHeight}）`); }
  // ⑦ 画面いっぱい（左右上下 24px 以内）・押した数の印と押したパネルの縁は窓の下に残る
  if (B.left > 24 || B.top > 24 || innerWidth - B.right > 24 || innerHeight - B.bottom > 24) bad.push(`窓が画面いっぱいでない（${[B.left, B.top, B.right, B.bottom].map(Math.round)}）`);
  if (B.right > innerWidth + 1 || B.bottom > innerHeight + 1) bad.push("窓が画面の外");
  if (!document.querySelector("#dashGrid .dd-src") || !document.querySelector("#dashGrid .db-p.dd-keep")) bad.push("押した数の印・押したパネルの縁が無い");
  return { bad };
});

/** 独立の答え: 仕掛の全部の行を一覧の道で読み、パネルと同じ決まりで数える */
const truth = (p) => p.evaluate(async () => {
  const d = await (await fetch("/api/src/wip?page_size=5000", { cache: "no-store" })).json();
  const eq = (r) => String(r["残仕掛設備ｺｰｽ"] || "").trim().split(/\s+/)[0].normalize("NFKC").toUpperCase();
  const by = (f) => (d.rows || []).filter(f).length;
  window.__wipRows = (d.rows || []).filter((r) => eq(r) === "L-1");   // ③ の独立の答え（L-1 の行）
  return { all: (d.rows || []).length, L1: by((r) => eq(r) === "L-1"), CR1: by((r) => eq(r) === "CR1"), hold: by((r) => r["仕掛区分"] === "保留") };
});
/** ③ の独立の答え: L-1 の行を、絞り（列＝値）で選び、列の値ごとに数える（値の無い行は「」） */
const truthBy = (p, conds, col, sumCol = "") => p.evaluate(({ conds, col, sumCol }) => {
  const v = (r, c) => (r[c] == null ? "" : String(r[c]).trim());
  const rows = window.__wipRows.filter((r) => conds.every(([c, x]) => v(r, c) === x)), out = {};
  for (const r of rows) { const k = v(r, col); out[k] = out[k] || { n: 0, sum: 0 }; out[k].n += 1; out[k].sum += Number(String(r[sumCol] ?? "").replace(/,/g, "")) || 0; }
  return { n: rows.length, by: out };
}, { conds, col, sumCol });
const treeMap = (nodes) => Object.fromEntries((nodes || []).filter((x) => x.k != null).map((x) => [x.k, x]));
const sameCounts = (nodes, tb) => { const m = treeMap(nodes); return Object.keys(tb.by).length === Object.keys(m).length && Object.entries(tb.by).every(([k, x]) => m[k] && m[k].n === x.n); };
const waitIdle = (p) => p.waitForFunction(() => { const s = window.DashDrill?._state(); return s && s.open && !s.tabs[0].loading; }, null, { timeout: 15000 }).catch(() => {});

/** ③ 繰り返しの分析 */
async function reanalysis(p) {
  const cols = await p.evaluate(() => [...document.querySelectorAll("#dashDrill .dd2-f")].map((x) => x.dataset.dndCol));
  const want = ["納入先", "製造材質", "製造調質", "用途名"].filter((c) => cols.includes(c));
  check(`③ 左の列に明細の列が並ぶ（${cols.length} 列・${want.join("・")}）`, cols.length >= 8 && want.length === 4, cols);
  // ＋ で 1 段目
  await p.click(`#dashDrill .dd2-f[data-dnd-col="${want[0]}"] .dd2-fadd`);
  await p.waitForFunction(() => (window.DashDrill._state().group || []).length === 1, null, { timeout: 8000 }).catch(() => {}); await waitIdle(p);
  let s = await drillNow(p), tb = await truthBy(p, [], want[0]);
  check(`③ ＋で「${want[0]}」の段: 階層の数が独立の答えと同じ（${Object.keys(tb.by).length} 種・計 ${s.tree && s.tree.n}）`, s.tree && s.tree.n === tb.n && sameCounts(s.tree.nodes, tb), { tree: s.tree, tb });
  // 引いて置く（ドラッグ＆ドロップ）で 2 段目
  const src = await (await p.$(`#dashDrill .dd2-f[data-dnd-col="${want[1]}"]`)).boundingBox(), dst = await (await p.$('#dashDrill .dd2-slot[data-role="rows"]')).boundingBox();
  await p.mouse.move(src.x + 30, src.y + src.height / 2); await p.mouse.down();
  for (let i = 1; i <= 8; i++) await p.mouse.move(src.x + 30 + (dst.x + dst.width - 20 - src.x - 30) * i / 8, src.y + src.height / 2 + (dst.y + dst.height / 2 - src.y - src.height / 2) * i / 8);
  await p.mouse.up();
  await p.waitForFunction(() => (window.DashDrill._state().group || []).length === 2, null, { timeout: 8000 }).catch(() => {}); await waitIdle(p);
  s = await drillNow(p);
  const top = (s.tree && s.tree.nodes || [])[0] || {}, kidsT = await truthBy(p, [[want[0], top.k]], want[1]);
  check(`③ 引いて置くと「${want[1]}」が 2 段目（段 ${s.group.map((g) => g.column).join("›")}）・「${top.k}」の子が独立の答えと同じ・子の計が親`,
    s.group.length === 2 && s.group[1].column === want[1] && sameCounts(top.kids, kidsT) && (top.kids || []).reduce((a, x) => a + x.n, 0) === top.n, { group: s.group, top, kidsT });
  const lay = await layout(p); check("⑧ 2 段の階層: 窓と見た目", !lay.bad.length, lay.bad);
  // 2 段目の節を選ぶ → 明細の行がその節の行
  await p.click("#dashDrill .dd2-node .dd2-car"); await sleep(200);
  const kid = (top.kids || [])[0] || {};
  await p.click('#dashDrill .dd2-node[aria-level="2"] .dd2-kt');
  await p.waitForFunction(() => window.DashDrill._state().sel && !window.DashDrill._state().tabs[0].loading, null, { timeout: 8000 }).catch(() => {}); await sleep(300);
  s = await drillNow(p);
  const vis = await p.evaluate(() => { const tv = document.querySelector("#dashDrill [data-dd-view=rows]"); if (tv) tv.click(); });
  void vis; await sleep(200);
  check(`③ 2 段目の節「${top.k} › ${kid.k}」を選ぶと、明細の行がその ${kid.n} 行`, JSON.stringify(s.sel) === JSON.stringify([top.k, kid.k]) && s.cur.rowsTotal === kid.n && s.cur.total === top.n + (s.cur.total - top.n), { sel: s.sel, rows: s.cur.rowsTotal, kid });
  await p.keyboard.press("Escape"); await sleep(300); s = await drillNow(p);
  check("③ Esc で選んだ節を外す（窓は開いたまま）", s.open && !s.sel && s.depth === 0, { sel: s.sel, depth: s.depth });
  await p.evaluate(() => document.querySelector("#dashDrill [data-dd-view=tree]")?.click());
  // 段を 4 つにして、「この中で分析 ›」を 4 回続ける
  for (const c of want.slice(2)) { await p.click(`#dashDrill .dd2-f[data-dnd-col="${c}"] .dd2-fadd`); await waitIdle(p); }
  s = await drillNow(p);
  check(`③ 4 段の階層（${s.group.map((g) => g.column).join("›")}）`, s.group.length === 4, s.group);
  const conds = [];
  for (let d = 0; d < 4; d++) {
    s = await drillNow(p);
    const node = (s.tree && s.tree.nodes || [])[0];
    if (!node) { check(`③ ${d + 1} 回目の「この中で分析」: 節が無い`, false, s.tree); break; }
    conds.push([want[d], node.k]);
    await p.click("#dashDrill .dd2-node .dd2-go");
    await p.waitForFunction((k) => window.DashDrill._state().depth === k && !window.DashDrill._state().tabs[0].loading, d + 1, { timeout: 8000 }).catch(() => {}); await sleep(200);
    s = await drillNow(p);
    const tn = await truthBy(p, conds, want[d + 1] || want[0]);
    const groupOk = d < 3 ? s.group.length === 3 - d && s.group[0].column === want[d + 1] && sameCounts(s.tree && s.tree.nodes, tn) : !s.group.length;
    check(`③ ${d + 1} 回目の「この中で分析 ›」（${conds.map((x) => x.join("＝")).join(" › ")}）: ${s.cur.total} 行＝独立の答え ${tn.n}・パンくず ${s.crumbs.length} 段・残りの段で分ける`,
      s.depth === d + 1 && s.cur.total === tn.n && s.cur.total === node.n && s.crumbs.length === d + 2 && s.path.length === d + 1 && groupOk, { depth: s.depth, total: s.cur.total, tn: tn.n, crumbs: s.crumbs, group: s.group });
    if (d === 1) { const l2 = await layout(p); check("⑧ 2 回絞った所: 窓と見た目（パンくずが伸びても切れない）", !l2.bad.length, l2.bad); }
  }
  // 最後の段の明細の行と、範囲の札（分析で絞った所）
  const chips = await p.$$eval("#dashDrill .dd-c.is-path", (xs) => xs.length);
  check(`③ 明細の行の範囲の札に、分析で絞った ${chips} つが出る`, chips === 4, chips);
  // パンくずで途中の段へ（2 段目）・Esc で 1 つ前・パンくずでいちばん上へ
  await p.click('#dashDrill .dd2-cr[data-dd-crumb="2"]'); await waitIdle(p); s = await drillNow(p);
  check(`③ パンくずの 2 回目の段へ戻る（${s.cur.total} 行・段 ${s.group.map((g) => g.column).join("›")}）`, s.depth === 2 && s.group.length === 2 && s.group[0].column === want[2] && s.cur.total === (await truthBy(p, conds.slice(0, 2), want[2])).n, { depth: s.depth, group: s.group, total: s.cur.total });
  await p.keyboard.press("Escape"); await waitIdle(p); s = await drillNow(p);
  check("③ Esc で 1 つ前の段へ（閉じない）", s.open && s.depth === 1, s.depth);
  await p.click('#dashDrill .dd2-cr[data-dd-crumb="0"]'); await waitIdle(p); s = await drillNow(p);
  const T0 = await truthBy(p, [], want[0]);
  check(`③ パンくずのいちばん上へ戻る（${s.cur.total} 行・4 段の階層のまま）`, s.depth === 0 && s.cur.total === T0.n && s.group.length === 4 && !s.path.length, { depth: s.depth, total: s.cur.total, group: s.group });
  // 数える を「合計」にすると、節の値が独立の答えの合計
  const num = await p.evaluate(() => [...document.querySelectorAll('#dashDrill .dd2-f[data-dnd-roles*="vals"]')].map((x) => x.dataset.dndCol)[0] || "");
  if (num) {
    await p.selectOption("#dashDrill [data-dd-agg]", "sum"); await waitIdle(p);
    await p.selectOption("#dashDrill [data-dd-vcol]", num).catch(() => {}); await waitIdle(p);
    s = await drillNow(p); const ts = await truthBy(p, [], want[0], num), m = treeMap(s.tree && s.tree.nodes);
    check(`③ 数える を「合計: ${num}」にすると、節の値が独立の答えの合計`, s.val.agg === "sum" && s.val.column === num && Object.entries(ts.by).every(([k, x]) => m[k] && Math.abs(m[k].v - x.sum) < 1e-6), { val: s.val, ts: ts.by, tree: s.tree && s.tree.nodes.map((x) => [x.k, x.v]) });
  } else check("③ 数の列がある（合計を試す）", false, num);
  await p.evaluate(() => DashDrill.closeAll()); await sleep(200);
}

/** ⑪ 道具の行の知らせ（版 3.135.0 の作った後の採点の割れ b）: 後に回した知らせ（明細の知らせ・sayLater）が出ないままにならない・編集中は出さない */
async function sayChecks(p) {
  const B = "試しの後に回した知らせ";
  const now = () => p.evaluate(() => Dashboard._msg());
  // ダッシュボードを読めなかった知らせ（start の失敗）も 6 秒で消え、その後に回した知らせが続いて出る（前は S.msg を直に書き、次の知らせまで出なかった）
  await p.evaluate(() => Dashboard._sayReset());
  await p.evaluate(() => {
    window.__realFetch = window.fetch;
    window.fetch = (u, o) => (String(u).split("?")[0] === "/api/dashboards" ? Promise.resolve(new Response(JSON.stringify({ error: "試しの読めない" }), { status: 500 })) : window.__realFetch(u, o));
    Dashboard.deactivate(); Dashboard.activate();
  });
  await p.waitForFunction(() => /試しの読めない/.test(Dashboard._msg().msg), null, { timeout: 5000 }).catch(() => {});
  const failed = await now();
  await p.evaluate((t) => { window.fetch = window.__realFetch; Dashboard._sayLater(t); }, B);
  const queued = await now();
  await p.waitForFunction((t) => Dashboard._msg().msg === t, B, { timeout: 9000 }).catch(() => {});
  const after = await now();
  check("⑪ 読めなかった知らせも 6 秒で消え、後に回した知らせが続いて出る", /試しの読めない/.test(failed.msg) && queued.later.includes(B) && after.msg === B && !after.later.length, { failed, queued, after });
  // 編集中は後に回した知らせを出さず、編集を終えて描き直したときに出す
  await p.evaluate(() => Dashboard._sayReset());
  await p.click("#dashBar [data-db-editmode]");
  await p.evaluate((t) => Dashboard._sayLater(t), B);
  await sleep(6600);                                   // 編集に入った知らせ（6 秒）が消えた後
  const inEdit = await now();
  check("⑪ 編集中は後に回した知らせを出さない（知らせが消えても）", inEdit.edit && inEdit.msg !== B && inEdit.later.includes(B), inEdit);
  await p.click("#dashBar [data-db-leave]");
  await p.waitForFunction((t) => Dashboard._msg().msg === t, B, { timeout: 3000 }).catch(() => {});
  const left = await now();
  check("⑪ 編集を終えると、後に回した知らせが出る", !left.edit && left.msg === B && !left.later.length, left);
  await p.evaluate(() => Dashboard._sayReset());
}

const app = await launch();
try {
  for (const view of VIEWS) {
    console.log(`--- ${view}`);
    const p = await app.newPage("light", parseView(view), { screen: "dash" });
    p.on("pageerror", (e) => errors.push(`${view}: ${e.message}`));
    await p.evaluate(() => { window.__clip = {}; navigator.clipboard.writeText = async (t) => { window.__clip.text = t; }; });
    await waitDash(p); await sleep(500);
    await p.waitForFunction(() => window.DashDrill && window.DashDrill.mount, null, { timeout: 10000 });   // 明細の部品は dashboard.js が後から読む
    const T = await truth(p);
    const keyOf = (p2, sel) => p2.$eval(sel, (el) => JSON.parse(el.dataset.dr));
    const reopen = async (sel) => { await p.evaluate(() => DashDrill.closeAll()); await sleep(150); await clickDr(p, sel); return drillNow(p); };

    // ① 合わせた表のセル（L-1）
    const l1 = `${P("board")} tbody tr:first-child td.db-lots`, k1 = await keyOf(p, l1);
    await clickDr(p, l1);
    let s = await drillNow(p);
    const c1 = await cellOf(p, "board", k1.r, k1.c, 0, 0), a1 = await askDrill(p, "board", { g: 0, r: k1.r, c: k1.c });
    check(`① 合わせた表の ${k1.r[0]}: 明細 ${s.cur.total} 行・${s.cur.lots} ロット＝パネル ${c1}＝別に尋ねた ${a1.lots}`, s.open && s.cur.lots === c1 && s.cur.total === a1.total && a1.check.same === true && (k1.r[0] !== "L-1" || c1 === T.L1), { s: s.cur, c1, a1: a1.check, T });
    const lay1 = await layout(p); check("⑦⑧ 合わせた表のセル: 画面いっぱいの窓と見た目", !lay1.bad.length, lay1.bad);
    if (k1.r[0] === "L-1") await reanalysis(p);
    // 全角の ＣＲ１ も CR1 の明細に入る（独立の答えと同じ）
    const cr = await p.$$eval(`${P("board")} tbody tr`, (trs) => trs.findIndex((tr) => tr.querySelector("th")?.textContent.trim() === "CR1") + 1);
    if (cr > 0) { s = await reopen(`${P("board")} tbody tr:nth-child(${cr}) td.db-lots`); check(`① CR1（全角の ＣＲ１ も同じ設備）: 明細 ${s.cur.lots}＝独立の答え ${T.CR1}`, s.cur.lots === T.CR1 && s.cur.check.same === true, s.cur); }
    // まとまりの計（総計）
    const tot = `${P("board")} thead th small[data-dr]`;
    if (await p.$(tot)) { s = await reopen(tot); check(`① 合わせた表の計（総計）: ${s.cur.lots}＝独立の答え ${T.all}`, s.cur.lots === T.all && s.cur.check.same === true, s.cur); }
    // 前日の実績の直のセル（作業実績・設備ごとのファイル）
    await p.evaluate(() => DashDrill.closeAll()); await sleep(150);
    const shift = await p.$(`${P("board")} tbody tr:first-child td.db-s[data-dr]`);
    if (shift) {
      const ks = JSON.parse(await shift.getAttribute("data-dr")), cs = await cellOf(p, "board", ks.r, ks.c, 0, ks.g);
      await shift.click(); await waitDrill(p); await sleep(200); s = await drillNow(p);
      const as = await askDrill(p, "board", { g: ks.g, r: ks.r, c: ks.c });
      check(`① 前日の実績の ${ks.r[0]}・${ks.c.join("")}（作業実績）: 明細 ${s.cur.lots}＝パネル ${cs}＝別に尋ねた ${as.lots}`, s.cur.lots === cs && as.lots === cs && as.check.same === true, { s: s.cur, cs, as: as.check });
    }
    s = await reopen(l1);
    // ⑨ 右・左に続く列（版 3.127.0）: 表の外の列の数を見出しの位置で別に数え、端の札「あと n 列 ›」の n と同じ・細い送り棒が見える・
    //    札を押すと列の区切りで送られ（左の端が列の頭）「‹ 前 n 列」が出る・右の端まで送ると「あと」が消える
    const edge = () => p.evaluate(() => {
      const tr0x = (tw) => { const q = tw.getBoundingClientRect(); return q.left + tw.clientLeft - tw.scrollLeft; };
      const tw = document.querySelector("#dashDrill .dd-tw"), ths = [...tw.querySelectorAll("thead th")].slice(1), a = tw.scrollLeft, b = a + tw.clientWidth;
      const vis = (el) => !!el && !el.hidden && el.getBoundingClientRect().width > 0 && getComputedStyle(el).visibility !== "hidden";
      const r = document.querySelector("#dashDrill .dd-side.is-r"), l = document.querySelector("#dashDrill .dd-side.is-l"), bar = document.querySelector("#dashDrill .dd-hbar");
      const tr = tw.getBoundingClientRect();
      // 札の箱と見出しの字の箱が重ならない（版 3.127.0 の採点の減点: 札が見出しの行に重なり、列の名前を隠した）
      const textBox = (th) => { const rg = document.createRange(); rg.selectNodeContents(th); return rg.getBoundingClientRect(); };
      const hit = (p, q) => Math.min(p.right, q.right) - Math.max(p.left, q.left) > 0.5 && Math.min(p.bottom, q.bottom) - Math.max(p.top, q.top) > 0.5;
      const pills = [r, l].filter(vis).map((x) => x.getBoundingClientRect());
      const over = [...tw.querySelectorAll("thead th")].filter((th) => pills.some((pb) => hit(pb, textBox(th)) || hit(pb, th.getBoundingClientRect()))).map((th) => th.textContent.trim());
      // 見えている列（全部が見える所の中）の見出しの字は切れず、ほかの物に覆われない（字の真ん中と両端がその見出し）
      // 列の位置は見た目の位置で測る（見出しは sticky で、offsetLeft は表の外の箱から測られる。版 3.131.0）
      const o = tr0x(tw), gl = (th) => th.getBoundingClientRect().left - o, gr = (th) => th.getBoundingClientRect().right - o;
      const shown = ths.filter((th) => gl(th) >= a - 1 && gr(th) <= b + 1);
      const covered = shown.filter((th) => { const tb = textBox(th), y = (tb.top + tb.bottom) / 2;
        return [tb.left + 2, (tb.left + tb.right) / 2, tb.right - 2].some((x) => !th.contains(document.elementFromPoint(x, y))); }).map((th) => th.textContent.trim());
      const cutHead = shown.filter((th) => th.scrollWidth > th.clientWidth + 1 || textBox(th).right > Math.min(th.getBoundingClientRect().right, tr.right) + 0.5).map((th) => th.textContent.trim());
      return { right: ths.filter((th) => gr(th) > b + 1).length, left: ths.filter((th) => gl(th) < a - 1).length,
        rText: vis(r) ? r.textContent : "", lText: vis(l) ? l.textContent : "", bar: vis(bar) && bar.getBoundingClientRect().height >= 6,
        snap: a === 0 || ths.some((th) => Math.abs(gl(th) - a) <= 1), wide: tw.scrollWidth > tw.clientWidth + 2, end: b >= tw.scrollWidth - 1,
        over, covered, cutHead, shown: shown.length, rAbove: !vis(r) || r.getBoundingClientRect().bottom <= tr.top + 0.5, rFont: parseFloat(getComputedStyle(r).fontSize) };
    });
    let e0 = await edge();
    check(`⑨ 右に続く列: 札「${e0.rText}」＝見出しの位置で数えた ${e0.right} 列・細い送り棒が見える・札は表の上（見出しの行より上）`,
      e0.wide && e0.right > 0 && e0.rText === `あと ${e0.right} 列 ›` && !e0.lText && e0.bar && e0.rAbove && e0.rFont >= 11, e0);
    const headOk = (e) => !e.over.length && !e.covered.length && !e.cutHead.length && e.shown >= 3;
    check(`⑨ 札の箱とどの見出しのセル・字の箱も重ならず、見えている ${e0.shown} 列の見出しの字が切れず覆われない`, headOk(e0), { over: e0.over, covered: e0.covered, cut: e0.cutHead });
    // 版 3.131.0: 押した後は表が送られるのを待つ（前は 250ms 決め打ち）。描き直しで送り位置が左上へ戻った（PR 137 の CI で落ちた根）のも、下の確かめで見る
    // 落ちたときに根を読むための記録（PR 137 の CI でだけ、押しても送られなかった）: 押す所の一番上の物・押した物・表の作り直し・送りの出来事・状態
    await p.evaluate(() => {
      const tw = document.querySelector("#dashDrill .dd-tw"), pill = document.querySelector("#dashDrill .dd-side.is-r"), r = pill.getBoundingClientRect(), t0 = performance.now();
      const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
      const tr0 = tw.getBoundingClientRect(), geo = [...tw.querySelectorAll("thead th")].slice(1, 9).map((th) => { const q = th.getBoundingClientRect(); return [Math.round((q.left - tr0.left - tw.clientLeft + tw.scrollLeft) * 10) / 10, Math.round(q.width * 10) / 10]; });
      const plan = { a0: tw.scrollLeft, cw: tw.clientWidth, sw: tw.scrollWidth, geo };   // 押す前の列の位置（見た目の位置）
      const g = (window.__ddDiag = { tw, log: [], plan, top: top ? `${top.tagName}.${top.className}` : "", pill: [r.left, r.top, r.width, r.height].map(Math.round) });
      const at = () => Math.round(performance.now() - t0);
      tw.addEventListener("scroll", () => g.log.length < 30 && g.log.push(`scroll ${at()}ms x=${tw.scrollLeft}`));
      g.mo = new MutationObserver((ms) => { if (ms.some((m) => [...m.removedNodes].some((n) => n.nodeType === 1 && (n === tw || n.contains(tw))))) g.log.length < 30 && g.log.push(`表を作り直した ${at()}ms`); });
      g.mo.observe(document.body, { childList: true, subtree: true });
      g.onclick = (e) => g.log.length < 30 && g.log.push(`click ${at()}ms ${e.target.tagName}.${e.target.className}`);
      document.addEventListener("click", g.onclick, true);
    });
    await p.click("#dashDrill .dd-side.is-r");
    await p.waitForFunction(() => (document.querySelector("#dashDrill .dd-tw") || {}).scrollLeft > 0, null, { timeout: 5000 }).catch(() => {}); await sleep(150);
    const e1 = await edge();
    e1.diag = await p.evaluate(() => { const g = window.__ddDiag, tw = document.querySelector("#dashDrill .dd-tw"), st = window.DashDrill._state(); g.mo.disconnect(); document.removeEventListener("click", g.onclick, true);
      const t = st.tabs[st.cur] || {}; const out = { plan: g.plan, top: g.top, pill: g.pill, log: g.log, same: tw === g.tw, x: tw.scrollLeft, max: tw.scrollWidth - tw.clientWidth, loading: !!t.loading, rows: t.loaded };
      delete window.__ddDiag; return out; });
    if (process.env.TPA_DRILL_DIAG) console.log("⑨ 記録", JSON.stringify(e1.diag));
    check(`⑨ 札を押すと列の区切りで送る（左の端が列の頭か、表の右の端）・「${e1.lText}」＝${e1.left} 列・あと ${e1.right} 列`,
      (e1.snap || e1.end) && e1.left > 0 && e1.lText === `‹ 前 ${e1.left} 列` && e1.right < e0.right && (e1.right ? e1.rText === `あと ${e1.right} 列 ›` : !e1.rText), e1);
    check("⑨ 送った後も、札が見出しに重ならず、見えている見出しの字が切れず覆われない", headOk(e1), { over: e1.over, covered: e1.covered, cut: e1.cutHead });
    // 描き直し（窓の大きさが変わる・ほかのタブの読み終わり・続きの行の読み始め）でも送り位置が戻らない（版 3.131.0。前は表を作り直すたびに左上へ戻った）
    await p.evaluate(() => { const tw = document.querySelector("#dashDrill .dd-tw"); tw.scrollTop = Math.min(tw.scrollHeight - tw.clientHeight, 27 * 7); }); await sleep(200);
    const pos0 = await p.evaluate(() => { const tw = document.querySelector("#dashDrill .dd-tw"); window.__ddOld = tw; return { x: tw.scrollLeft, y: tw.scrollTop }; });
    await sleep(200); await p.evaluate(() => window.dispatchEvent(new Event("resize")));
    await p.waitForFunction(() => { const tw = document.querySelector("#dashDrill .dd-tw"); return tw && tw !== window.__ddOld; }, null, { timeout: 5000 }).catch(() => {}); await sleep(200);
    const pos1 = await p.evaluate(() => { const tw = document.querySelector("#dashDrill .dd-tw"); return { made: tw !== window.__ddOld, x: tw.scrollLeft, y: tw.scrollTop }; });
    check(`⑨ 描き直しても送り位置が戻らない（横 ${pos0.x}→${pos1.x}・縦 ${pos0.y}→${pos1.y}）`, pos1.made && pos0.x > 0 && pos0.y > 0 && pos1.x === pos0.x && pos1.y === pos0.y, { pos0, pos1 });
    await p.evaluate(() => { delete window.__ddOld; document.querySelector("#dashDrill .dd-tw").scrollTop = 0; }); await sleep(150);
    for (let i = 0; i < 20 && (await edge()).rText; i++) { await p.click("#dashDrill .dd-side.is-r"); await sleep(120); }
    const e2 = await edge();
    check("⑨ 右の端まで送ると「あと n 列」が消える", e2.end && !e2.rText && e2.right === 0 && !!e2.lText, e2);
    for (let i = 0; i < 20 && (await edge()).lText; i++) { await p.click("#dashDrill .dd-side.is-l"); await sleep(120); }
    const e3 = await edge();
    check("⑨ 「‹ 前 n 列」で左の端まで戻る", e3.left === 0 && !e3.lText && !!e3.rText, e3);
    // 右で切れている最初の列が少しだけ（4px）切れているときも、札を押すと左の端の列が 1 つは送られ、その列が入り切る
    // （版 3.131.0。CI の字の幅で 5 列目が 4px 切れ、前は「#」の列だけを隠して止まった＝押しても列が送られなかった）
    const nudge = await p.evaluate(() => {
      const tw = document.querySelector("#dashDrill .dd-tw"); tw.scrollLeft = 0;
      const o = tw.getBoundingClientRect().left + tw.clientLeft, ths = [...tw.querySelectorAll("thead th")].slice(1);
      const k = ths[3].getBoundingClientRect().right - o - 4;   // 4 列目が 4px 切れる幅
      tw.style.width = `${tw.offsetWidth + (k - tw.clientWidth)}px`; tw.dispatchEvent(new Event("scroll"));
      return { cw: tw.clientWidth, k: Math.round(k) };
    });
    await sleep(150);
    await p.click("#dashDrill .dd-side.is-r");
    await p.waitForFunction(() => document.querySelector("#dashDrill .dd-tw").scrollLeft > 0, null, { timeout: 5000 }).catch(() => {}); await sleep(150);
    const e4 = await edge();
    const nudged = await p.evaluate(() => { const tw = document.querySelector("#dashDrill .dd-tw"), o = tw.getBoundingClientRect().left + tw.clientLeft - tw.scrollLeft, th = [...tw.querySelectorAll("thead th")][4];
      return { x: tw.scrollLeft, fit: th.getBoundingClientRect().right - o <= tw.scrollLeft + tw.clientWidth + 1 }; });
    check(`⑨ 4px だけ切れた列でも、札を押すと左の端の列が送られ（‹ 前 ${e4.left} 列）、切れていた列が入り切る（送り ${nudged.x}px）`, e4.left >= 1 && e4.snap && nudged.fit && e4.lText === `‹ 前 ${e4.left} 列`, { nudge, e4, nudged });
    await p.evaluate(() => { const tw = document.querySelector("#dashDrill .dd-tw"); tw.style.width = ""; tw.scrollLeft = 0; window.dispatchEvent(new Event("resize")); }); await sleep(400);
    // ⑩ 色の意味（版 3.127.0）: 橙は押した所（押したパネルの縁・押したセル）だけ。範囲の札「設備」と組みに使った列は橙でない（色相が 40 度より離れる）
    const hue = await p.evaluate(() => {
      const h = (c) => { const m = c.match(/[\d.]+/g).map(Number), [r, g, b] = m.map((x) => x / 255), mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
        if (!d) return null; const v = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4; return (v * 60 + 360) % 360; };
      const chip = document.querySelector("#dashDrill .dd-c.is-cell"), th = document.querySelector("#dashDrill .dd-t th.is-used");
      const sh = getComputedStyle(document.querySelector("#dashGrid .db-p.dd-keep")).boxShadow.match(/rgba?\([^)]+\)/)[0];
      return { chip: chip && h(getComputedStyle(chip).backgroundColor), chipEdge: chip && h(getComputedStyle(chip).borderTopColor), used: th && h(getComputedStyle(th).backgroundColor), keep: h(sh) };
    });
    const far = (a) => a != null && Math.min(Math.abs(a - hue.keep), 360 - Math.abs(a - hue.keep)) > 40;
    check(`⑩ 範囲の札（地 ${Math.round(hue.chip)}°・縁 ${Math.round(hue.chipEdge)}°）と組みに使った列（${Math.round(hue.used)}°）は、押したパネルの橙（${Math.round(hue.keep)}°）と別の色`,
      far(hue.chip) && far(hue.chipEdge) && far(hue.used), hue);
    // ① 横棒（保留）・独立の答え
    await p.evaluate(() => DashDrill.closeAll()); await sleep(200);
    const bar = `${P("wipClass")} svg [data-dr*="保留"]`, kb = await keyOf(p, bar);
    await clickDr(p, bar); s = await drillNow(p);
    const cb = await cellOf(p, "wipClass", kb.r, kb.c, kb.m);
    check(`① 横棒「保留」: 明細 ${s.cur.lots}＝パネル ${cb}＝独立の答え ${T.hold}`, s.cur.lots === cb && cb === T.hold && s.cur.check.same === true, { s: s.cur, cb, T });
    const lay3 = await layout(p); check("⑦⑧ 横棒: 画面いっぱいの窓と見た目", !lay3.bad.length, lay3.bad);
    await p.keyboard.press("Escape"); await p.waitForFunction(() => !document.querySelector("#dashDrill"), null, { timeout: 5000 }).catch(() => {});
    check("③ いちばん上の段では Esc で閉じる", !(await drillNow(p)).open, await drillNow(p));
    // ② ダブルクリック
    await clickDr(p, `${P("wipTotal")} .dp-num`, "dbl"); s = await drillNow(p);
    const ck = await cellOf(p, "wipTotal", [], [], 0);
    check(`② ダブルクリックで数字「仕掛ロット数」: 明細 ${s.cur.lots}＝パネル ${ck}＝独立の答え ${T.all}・タブは 1 つ`, s.open && s.cur.lots === ck && ck === T.all && s.depth === 0, { s, ck });
    const lay4 = await layout(p); check("⑦⑧ 数字のパネル: 画面いっぱいの窓と見た目", !lay4.bad.length, lay4.bad);
    // 作業実績の数字（前日の実績本数。設備をまたぐ）
    await p.evaluate(() => DashDrill.closeAll()); await sleep(200);
    await clickDr(p, `${P("workTotal")} .dp-num`); s = await drillNow(p);
    const cw = await cellOf(p, "workTotal", [], [], 0);
    check(`① 数字「前日の実績本数」（設備をまたぐ作業実績）: 明細の作業数 ${s.cur.lots}＝パネル ${cw}`, s.cur.lots === cw && s.cur.check.same === true, s.cur);
    const listOff = await p.$eval("#dashDrill [data-dd-list]", (b) => ({ off: b.disabled, why: b.title }));
    check("⑤ 設備をまたぐ明細は「一覧で開く」を押せず、理由が出る", listOff.off && /設備をまたぐ/.test(listOff.why), listOff);
    await p.click("#dashDrill [data-dd-close]"); await p.waitForFunction(() => !document.querySelector("#dashDrill"), null, { timeout: 5000 }).catch(() => {});
    // ② 右クリックの「この数の明細を見る」
    const bb = await (await p.$(bar)).boundingBox();
    await p.mouse.click(bb.x + bb.width / 2, bb.y + bb.height / 2, { button: "right" });
    await p.waitForSelector(".tpa-menu button", { timeout: 10000 }).catch(() => {}); await sleep(150);   // 版 3.131.0: メニューが描かれるのを待つ（前は 300ms 決め打ち）
    const item = await p.evaluate(() => [...document.querySelectorAll(".tpa-menu button")].map((b) => b.textContent).find((t) => t.includes("この数の明細を見る")) || "");
    check("② 右クリックのメニューに「この数の明細を見る」（押した数の名前）", /保留/.test(item), item);
    await p.evaluate(() => [...document.querySelectorAll(".tpa-menu button")].find((b) => b.textContent.includes("この数の明細を見る"))?.click());
    await waitDrill(p); await sleep(200); s = await drillNow(p);
    check("② メニューから開く", s.open && s.cur.lots === T.hold, s.cur);
    // コピー（全部の行・見出しつき）
    await p.click("#dashDrill [data-dd-copy]"); await p.waitForFunction(() => window.__clip.text, null, { timeout: 15000 });
    const lines = (await p.evaluate(() => window.__clip.text)).split("\n");
    check(`⑤ コピー: 見出し＋${T.hold} 行のタブ区切り`, lines.length === T.hold + 1 && lines[0].includes("\t") && lines[0].includes("仕掛区分"), lines.slice(0, 2));
    // ④ 一時的: 組みが変わっていない
    const dirty = await p.evaluate(() => Dashboard._dirty());
    check("④ 明細を開いても、ダッシュボードの組みは変わらない（保存していない変更なし）", !dirty && !(await p.$('.us-card')), dirty);
    // ⑤ 一覧で開く
    await p.click("#dashDrill [data-dd-list]");
    await p.waitForFunction(() => document.querySelector("#llDrillBand") && !document.querySelector("#lotListScreen.hidden"), null, { timeout: 15000 }).catch(() => {});
    await p.waitForFunction(() => window.LotList && document.querySelector("#llBody tr[data-i]"), null, { timeout: 15000 }).catch(() => {});
    await sleep(800);
    const listed = await p.evaluate(async () => { const u = LotList.pageUrl(1, 1); const d = await (await fetch(u)).json(); return { count: d.count, band: document.querySelector("#llDrillBand")?.textContent || "", src: LotList.source() }; });
    check(`⑤ 一覧で開く: 仕掛の一覧の件数 ${listed.count}＝明細 ${T.hold}・帯「明細（一時の絞り）」`, listed.count === T.hold && /一時の絞り/.test(listed.band), listed);
    const bandOk = await p.evaluate(() => { const b = document.querySelector("#llDrillBand"); const r = b.getBoundingClientRect(); return [...b.children].every((x) => { const q = x.getBoundingClientRect(); return q.right <= r.right + 1 && q.left >= r.left - 1; }) && r.right <= innerWidth; });
    check("⑧ 一覧の帯が画面に収まる", bandOk, bandOk);
    // 版 3.145.0（採点「画面の JS の作り」（program/docs/SCORING_RECORDS.md の行）の first_fixes 7）: 帯の「ダッシュボードへ戻る」は app.js の口 TPA.app.showScreen で移る。
    // 前は window.showScreen を確かめてから呼んだので、app.js を包んで口を付け忘れると、押しても黙って移らなかった
    const back = await p.evaluate(() => TPA.app.state.screen);
    await p.click("[data-ll-drback]"); await waitDash(p).catch(() => {}); await sleep(300);   // 移らないときは下の NG で言う
    const went = await p.evaluate(() => TPA.app.state.screen);
    check(`⑤ 帯の「ダッシュボードへ戻る」でダッシュボードへ移る（${back} → ${went}）`, went === "dash" && back !== "dash", { back, went });
    await p.evaluate((s) => TPA.app.showScreen(s), back);
    await p.waitForSelector("#llDrillBand", { timeout: 15000 }).catch(() => {}); await sleep(400);
    await p.click("[data-ll-droff]");
    await p.waitForFunction(() => !document.querySelector("#llDrillBand"), null, { timeout: 15000 }).catch(() => {}); await sleep(400);   // 版 3.131.0: 帯が消えるのを待つ
    const off = await p.evaluate(async () => { const d = await (await fetch(LotList.pageUrl(1, 1))).json(); return { count: d.count, band: !!document.querySelector("#llDrillBand") }; });
    check(`⑤ 明細の絞りを外すと元の件数（${off.count}）`, off.count === T.all && !off.band, off);
    await p.evaluate(() => TPA.app.showScreen("dash")); await waitDash(p); await sleep(500);
    check("④ 画面を移ると明細は消える（一時的）", !(await drillNow(p)).open, await drillNow(p));
    // ⑥ 出せない形: ガント
    const ok6 = await p.evaluate(async () => {
      const L = Dashboard._layout(); const q = { ...Dashboard._asked("workDays"), visual: "gantt" };
      const a = await (await fetch("/api/dashboard/drill", TPA.json("POST", { panel: q, drill: { r: [], c: [] } }))).json();
      const sides = { ...Dashboard._asked("workDays"), visual: "column", link: { sides: [{ source: "work", key: { column: "@workday", part: "" }, measure: { agg: "lots" }, role: "target" }, { source: "work", key: { column: "@workday", part: "" }, measure: { agg: "lots" }, role: "actual" }], extra: ["diff"] } };
      const b = await (await fetch("/api/dashboard/drill", TPA.json("POST", { panel: sides, drill: { r: [], c: [], side: 2 } }))).json();
      return { a: a.unsupported || "", b: b.unsupported || b.error || "", L: !!L };
    });
    check("⑥ 出せない形は理由の 1 行（ガント・差）", /ガント/.test(ok6.a) && /差/.test(ok6.b), ok6);
    // ⑥ 画面: ガントのパネルの数を押すと理由が出る（ガントの棒は数の印を持たない形なので、ここでは窓の理由を画面の面で出せることを見る）
    await p.evaluate(() => { const el = document.querySelector('#dashGrid .db-p[data-id="workDays"]'); DashDrill.open({ panelId: "workDays", title: "試し", panel: { ...Dashboard._asked("workDays"), visual: "gantt" }, drill: { r: [], c: [] }, dr: "x" }); });
    await waitDrill(p); await sleep(200);
    const msg = await p.evaluate(() => document.querySelector("#dashDrill .dd-msg.is-no")?.textContent || "");
    check("⑥ 出せない形は面に理由が出る（空の表を出さない）", /明細を出せません/.test(msg) && !(await p.$("#dashDrill .dd-t")), msg);
    await p.evaluate(() => DashDrill.closeAll());
    // ④ 覚えた見え方に明細が無い（一時的）
    const saved = await p.evaluate(async () => { await TPA.saveUiState?.(); const s = await (await fetch("/api/ui-state")).json(); const keys = JSON.stringify(s); return keys.includes("rowid") || keys.includes("DashDrill") || /"dr":/.test(keys); });   // 覚えてよいのは初めの知らせを出したかの印（tpa.drill.hint）だけ
    check("④ 明細は覚えない（画面の覚えに明細が無い）", !saved, saved);
    if (view === VIEWS[0]) await sayChecks(p);
    await p.context().close();
  }
  check("頁のエラーが無い", !errors.length, errors);
} finally {
  await app.close();
}
console.log(fails.length ? `NG ${fails.length} 件` : "OK すべて");
process.exit(fails.length ? 1 : 0);
