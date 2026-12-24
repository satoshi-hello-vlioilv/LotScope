// 評価関数（開発用。版 3.159.0。利用者の要望 2026-12-14）: ダッシュボードの「ロットの流れ」（lotgantt）の、同じ時刻の作業を設備ごとに 1 本にまとめる・広げる。
// 要望「設備内の同時刻のロットをまとめて 1 設備 1 本にまとめて表示が出来るように」。形は採点 2026-12-lotmerge の 3 回目の案 S。
//   node program/tools/ui-eval-lotmerge.mjs [1728x1152,1536x864,1280x720]
// 場面は工程を流れるロットを足した形（この本が TPA_UI_FLOW=1 を付けて開発用サーバーを起こす。tests/ui_window_scene.py の add_work_flow）。
// 答え（独立に数える）: 描いた作業（1 回の作業 ＝ 設備・作業開始・作業終了・状態が同じ工程の組）を設備ごとに時刻の区間 [作業開始, 作業終了) に
// して、同じ時刻に動いていた作業の最大の数（同時 n）を数える。作業終了は記録の時刻・作業中（r）は答えの now・記録が無ければ作業開始から 1 分。
// 0. 場面に、同時の作業のある設備（同時 2 以上）と無い設備がある
// 1. 既定（ops.merge なし）は広げた形: どの設備も、段の数（棒の縦の真ん中の数）＝ 答えの同時 n
// 2. 設備名: 同時 2 以上の設備だけ押せる「▾ 名前 同時 n」（role=button・aria-expanded=true）。無い設備は押せない名前だけで、字の頭は押せる名前とそろう
// 3. まとめた形（ops.merge = "eq"）: どの設備も 1 段・名前は ▸（aria-expanded=false）・違う作業の見えている所が重ならない・
//    見えている所の無い作業の数 ≦ 隠れた作業の印（点の数の合計。1 つ以上）≦ それ ＋ 2px 未満しか見えない作業の数・×n の n ＝ その作業のロットの数・
//    終わりが隠れた作業の刻み（.lg-end）は、ほかの作業の見えている所の真下（棒を横切らない。1 つ以上）で、凡例に「隠れた終わり」
// 4. 設備名を押すと、その設備だけ広がり（段の数 ＝ 同時 n。ほかは 1 段のまま）、Enter でまたまとまる（入り所は名前に残る）
// 5. 名前の欄の上（目盛りの下・最初のレーンより上）の「すべて広げる」で全部広がり、札は「すべてまとめる」に替わる。押すと全部まとまる（Enter でも）
// 6. まとめた作業を押すと、その作業の全ロットを選ぶ。選んだ組に ×n があり、一部が隠れた作業は全体の枠（.lg-own）と全体の棒（.lg-full）が見える。
//    まとめた棒の上を、ほかのロットの待ちの糸が通る所（指の下が糸）を押しても、糸のロットでなく棒の作業の全ロットを選ぶ
// 7. 経過時間の軸ではまとめない（押せる名前・すべて展開・まとめた棒が無い）
// 8. 組む所の「同じ時刻」の行（広げる・まとめる）が 1 段に収まり、「広げる」を押すと ops.merge が外れて広げた形になる
// 9. 収まる: 図・下の段がパネルの中・頁の誤りが無い・500 ロットのまとめた形の描き直しが 300ms 以内
// 全部合えば終了コード 0
import { launch, sleep, waitDash } from "./ui-harness.mjs";

process.env.TPA_UI_FLOW = "1";
const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${String(JSON.stringify(got)).slice(0, 900)}`}`); if (!ok) fails.push(name); };
const VIEWS = (process.argv[2] || "1728x1152,1536x864,1280x720").split(",").map((v) => { const [w, h] = v.split("x").map(Number); return { width: w, height: h }; });
const KEYS = ["鋳造番号", "ロット番号"];
const panel = (id, ops, y, h) => ({ id, x: 0, y, w: 12, h, title: "", visual: "lotgantt", source: "work", period: { column: "@workday", kind: "days", n: 3 },
  ops: { keys: KEYS, ...ops }, body: { rows: [], cols: [], measures: [{ agg: "lots" }] } });
const LAYOUT = (ops = {}) => ({ rows: 8, panels: [panel("lot", ops, 0, 6), panel("lotel", { merge: "eq", axis: "elapsed" }, 6, 2)] });
const P = (id) => `#dashGrid .db-p[data-id="${id}"]`;
const settle = async (p) => { await sleep(300); await waitDash(p); await sleep(600); };
const setLayout = async (p, l) => { await p.evaluate((x) => Dashboard._setLayout(x), l); await settle(p); };

/** 答え（独立に数える同時 n）と描いた形（設備ごとの段・名前・まとめた所・印） */
const look = (p, id) => p.evaluate(([id]) => {
  const box = document.querySelector(`#dashGrid .db-p[data-id="${id}"]`), svg = box && box.querySelector(".lg-svg"), d = Dashboard._state().answers[id];
  if (!svg || !d) return null;
  const ms = (s) => Date.parse(String(s).replace(" ", "T")), now = ms(d.now || ""), eqName = (i) => (d.equips[i] || {}).name || "";
  const key = (s) => `${s[2]}|${s[0]}|${s[1] || ""}|${s[5]}`, lotOf = new Map(d.lots.map((l) => [l.key, l]));
  const groups = [...svg.querySelectorAll(".lg-lot")], shown = groups.map((g) => lotOf.get(g.dataset.lgLot)).filter(Boolean);
  // 作業（描いたロットの工程の組）: 作業の印 → { eq, ta, tb, n }
  const works = new Map();
  shown.forEach((l) => l.steps.forEach((s) => {
    const k = key(s), e = s[1] ? ms(s[1]) : s[5] === "r" ? now : null, w = works.get(k) || { eq: s[2], ta: ms(s[0]), tb: e ?? ms(s[0]) + 60000, n: 0, done: !!(s[1] || s[5] === "r") };
    w.n++; works.set(k, w);
  }));
  // 描いた作業（棒か ◇ のある作業）
  const drawnKey = new Set(), pieces = new Map();
  groups.forEach((g) => {
    const l = lotOf.get(g.dataset.lgLot);
    g.querySelectorAll(".lg-bead, .lg-open").forEach((b) => {
      const s = l && l.steps[+b.dataset.lgK];
      if (!s) return;
      drawnKey.add(key(s));
      if (b.classList.contains("is-fold")) {
        const q = pieces.get(key(s)) || new Map(), x = +b.getAttribute("x"), w = +b.getAttribute("width");
        q.set(`${x.toFixed(2)}|${w.toFixed(2)}`, [x, x + w, +b.getAttribute("y"), +b.getAttribute("height")]); pieces.set(key(s), q);
      }
    });
  });
  // 答えの同時 n（設備ごと。区間は [始め, 終わり)。同じ時刻の終わりと始めは重ならない）
  const conc = new Map();
  const byEq = new Map();
  works.forEach((w, k) => { if (!drawnKey.has(k)) return; if (!byEq.has(w.eq)) byEq.set(w.eq, []); byEq.get(w.eq).push(w); });
  byEq.forEach((ws, eq) => {
    const ev = ws.flatMap((w) => [[w.ta, 1], [w.tb, -1]]).sort((x, y) => x[0] - y[0] || x[1] - y[1]);
    let c = 0, m = 0;
    ev.forEach(([, v]) => { c += v; m = Math.max(m, c); });
    conc.set(eqName(eq), m);
  });
  // 描いた形: レーン（地の矩形）ごとの名前・段（棒・◇ の縦の真ん中の数）
  const lanes = [...svg.querySelectorAll(".lg-lane")].map((r) => ({ top: +r.getAttribute("y"), bottom: +r.getAttribute("y") + +r.getAttribute("height") }));
  const cyOf = (b) => (b.tagName === "path" ? +b.getAttribute("d").match(/^M[\d.]+ ([\d.]+)/)[1] + (b.getBBox().height / 2) : +b.getAttribute("y") + +b.getAttribute("height") / 2);
  const rows = lanes.map((ln) => {
    const inLane = (y) => y >= ln.top && y <= ln.bottom;
    const ex = [...svg.querySelectorAll(".lg-exp")].find((g) => inLane(+g.querySelector(".lg-expa").getAttribute("y") - 4));
    const plain = [...svg.querySelectorAll(".og-name")].find((t) => !t.closest(".lg-exp") && inLane(+t.getAttribute("y") - 4));
    const name = ex ? ex.querySelector(".og-name").firstChild.textContent : plain ? plain.textContent : "";
    const nx = +(ex ? ex.querySelector(".og-name") : plain)?.getAttribute("x");
    const ys = new Set([...svg.querySelectorAll(".lg-bead, .lg-open")].map(cyOf).filter(inLane).map((y) => Math.round(y * 2) / 2));
    return { name, nx, tracks: ys.size, exp: ex ? { lane: +ex.dataset.lgExp, arrow: ex.querySelector(".lg-expa").textContent, word: ex.querySelector(".lg-expx")?.textContent || "",
      aria: ex.getAttribute("aria-expanded"), role: ex.getAttribute("role") } : null };
  });
  // まとめた所: 違う作業の見えている所の重なり・見えている所の無い作業・2px 未満しか見えない作業・×n
  const overlap = [], vis = [...pieces].flatMap(([k, q]) => [...q.values()].map((r) => [k, ...r]));
  vis.forEach((a, i) => vis.slice(i + 1).forEach((b) => { if (a[0] !== b[0] && a[3] === b[3] && a[1] < b[2] - 0.5 && b[1] < a[2] - 0.5) overlap.push([a, b]); }));
  const foldEq = new Set([...pieces.keys()].map((k) => works.get(k).eq));
  const inFold = [...works].filter(([, w]) => foldEq.has(w.eq) && w.done);
  const noPiece = inFold.filter(([k]) => !pieces.has(k)).map(([k]) => k);
  const sliver = inFold.filter(([k]) => pieces.has(k) && [...pieces.get(k).values()].reduce((a, r) => a + r[1] - r[0], 0) < 2).length;
  const cov = [...svg.querySelectorAll(".lg-cov")].reduce((a, g) => a + +g.dataset.lgN, 0);
  const nLabs = [...svg.querySelectorAll(".lg-lot .lg-n")].filter((t) => getComputedStyle(t).display !== "none").map((t) => {
    const g = t.closest(".lg-lot"), l = lotOf.get(g.dataset.lgLot), tx = +t.getAttribute("x");
    const b = [...g.querySelectorAll(".lg-bead[data-lg-at]")].find((x) => Math.abs(+x.getAttribute("x") + +x.getAttribute("width") - 4 - tx) < 0.6
      || (+x.getAttribute("x") <= tx && tx <= +x.getAttribute("x") + +x.getAttribute("width") + 60));
    const s = b && l.steps[+b.dataset.lgK];
    return [t.textContent, s ? works.get(key(s)).n : null, b ? b.classList.contains("is-fold") : null, b ? +b.getAttribute("width") : null];
  });
  const pb = box.getBoundingClientRect(), out = (r) => r.right > pb.right + 1 || r.bottom > pb.bottom + 1 || r.left < pb.left - 1;
  // 下の段は 2 段（版 3.174.0。記号の凡例の段 .lg-keyrow が下の端）
  const ft = box.querySelector(".lg-keyrow") || box.querySelector(".og-foot"), ea = box.querySelector("[data-lg-expall]");
  // 終わりの刻み: x がほかの作業の見えている所の中
  const ends = [...svg.querySelectorAll(".lg-end")].map((e) => e.getAttribute("d").match(/^M([\d.]+) ([\d.]+)V([\d.]+)/).slice(1).map(Number));
  // 刻みの上の端が、その x の見えている所の棒の下の端より下（棒を横切らない）
  const endNg = ends.filter(([x, y0]) => !vis.some((v) => v[1] <= x + 0.6 && x - 0.6 <= v[2] && y0 >= v[3] + v[4] && y0 - v[3] - v[4] < 6));
  const lane0 = lanes.length ? lanes[0].top : 0, eab = ea && ea.getBBox ? ea.getBBox() : null, lw = +(svg.querySelector(".lg-lots")?.getAttribute("clip-path") ? svg.querySelector("clipPath rect").getAttribute("x") : 0);
  const keyWord = [...box.querySelectorAll(".lg-keyrow .og-key > span")].map((x) => x.textContent).find((t) => t.includes("同じ作業のロット")) || "";
  return { conc: Object.fromEntries(conc), rows, keyWord, overlap: overlap.slice(0, 3), noPiece: noPiece.length, sliver, cov, nLabs,
    fold: svg.querySelectorAll(".lg-bead.is-fold").length, dense: svg.classList.contains("is-dense"), lots: shown.length,
    expall: ea ? ea.getAttribute("aria-label") : null, exps: svg.querySelectorAll(".lg-exp").length, ends: ends.length, endNg: endNg.slice(0, 3), legEnd: !!box.querySelector(".lg-keyrow .lg-k-end"),
    eaBox: eab ? { right: eab.x + eab.width, bottom: eab.y + eab.height, lw, lane0, inSvg: ea.closest("svg") === svg } : null,
    out: out(svg.getBoundingClientRect()) || !!(ft && out(ft.getBoundingClientRect())) };
}, [id]);

const app = await launch();
const errors = [];
try {
  for (const view of VIEWS) {
    const tag = `${view.width}x${view.height}`;
    const p = await app.newPage("light", view, { screen: "dash" });
    p.on("pageerror", (e) => errors.push(`${tag}: ${e.message}`));
    await waitDash(p);
    // 1・2. 既定は広げた形
    await setLayout(p, LAYOUT());
    const e = await look(p, "lot");
    if (!e) { check(`${tag} 図がある`, false, e); await p.close(); continue; }
    const multi = e.rows.filter((r) => (e.conc[r.name] || 0) >= 2), single = e.rows.filter((r) => (e.conc[r.name] || 0) === 1);
    check(`${tag} 0. 同時の作業のある設備（${multi.length}）と無い設備（${single.length}）がある・重ねて描いていない`, multi.length >= 2 && single.length >= 1 && !e.dense, [e.conc, e.dense]);
    const tNg = e.rows.filter((r) => r.tracks !== e.conc[r.name]).map((r) => [r.name, r.tracks, e.conc[r.name]]);
    check(`${tag} 1. 広げた形の段の数 ＝ 答えの同時 n（設備ごと）`, !tNg.length, tNg);
    const nNg = e.rows.filter((r) => ((e.conc[r.name] || 0) >= 2
      ? !(r.exp && r.exp.arrow === "▾" && r.exp.word === `同時 ${e.conc[r.name]}` && r.exp.aria === "true" && r.exp.role === "button")
      : !!r.exp)).map((r) => [r.name, e.conc[r.name], r.exp]);
    check(`${tag} 2. 同時 2 以上の設備だけ「▾ 名前 同時 n」（押せる・aria-expanded=true）`, !nNg.length, nNg);
    const xs = [...new Set(e.rows.map((r) => r.nx))];
    check(`${tag} 2. 押せない名前の字の頭も押せる名前とそろう（x ${xs.join("・")}）`, xs.length === 1, e.rows.map((r) => [r.name, r.nx]));
    check(`${tag} 5. 広げた形の札は「すべてまとめる」`, e.expall === "すべてまとめる", e.expall);
    const eb = e.eaBox;
    check(`${tag} 5. 札は名前の欄の上（図の中・名前の欄の幅の内・最初のレーンより上）`, eb && eb.inSvg && eb.right <= eb.lw && eb.bottom <= eb.lane0, eb);
    check(`${tag} 9. 広げた形の図と下の段がパネルの中`, !e.out, e.out);

    // 3. まとめた形
    await setLayout(p, LAYOUT({ merge: "eq" }));
    const f = await look(p, "lot");
    const fNg = f.rows.filter((r) => r.tracks > 1 || ((e.conc[r.name] || 0) >= 2 && !(r.exp && r.exp.arrow === "▸" && r.exp.aria === "false"))).map((r) => [r.name, r.tracks, r.exp]);
    check(`${tag} 3. まとめた形は 1 設備 1 段・同時の設備の名前は ▸（aria-expanded=false）`, f.fold > 0 && !fNg.length, [f.fold, fNg]);
    check(`${tag} 3. 違う作業の見えている所が重ならない`, !f.overlap.length, f.overlap);
    check(`${tag} 3. 隠れた作業の印の数（${f.cov}）＝ 見えない作業（${f.noPiece}）〜 ＋ 2px 未満の作業（${f.sliver}）`, f.cov >= f.noPiece && f.cov <= f.noPiece + f.sliver && f.cov > 0, [f.cov, f.noPiece, f.sliver]);
    const dots = f.nLabs.filter(([t]) => t === "·"), labNg = f.nLabs.filter(([t, n, fold]) => fold && t !== "·" && t !== `${n}`);   // 数字だけで書く（版 3.191.0）
    check(`${tag} 3. まとめた所の ×n の n ＝ その作業のロットの数`, f.nLabs.some(([, , fold]) => fold) && !labNg.length, [f.nLabs.length, labNg.slice(0, 4)]);
    // 数の入らない棒の「·」（版 3.191.0）: 何本も入った棒だけ・数字（太字 11px で約 6.5px）と左右の余白 4px の入らない幅だけ。あれば凡例が省略と言う
    const dotNg = dots.filter(([, n, fold, w]) => !fold || n < 2 || w > 11 || w < 5);
    check(`${tag} 3. 数を省いた棒の「·」（${dots.length}）は、数の入らない細い棒だけ・凡例も言う（${f.keyWord}）`, !dotNg.length && f.keyWord.includes("省略") === dots.length > 0, [dotNg.slice(0, 4), f.keyWord]);
    check(`${tag} 5. まとめた形の札は「すべて広げる」`, f.expall === "すべて広げる", f.expall);
    check(`${tag} 3. 終わりが隠れた作業の刻み（${f.ends}）は、ほかの作業の見えている所の上`, f.ends > 0 && !f.endNg.length && f.legEnd, [f.endNg, f.legEnd]);
    check(`${tag} 9. まとめた形の図と下の段がパネルの中`, !f.out, f.out);

    // 4. 設備名で 1 つだけ広げる・Enter でまとめる
    const top = multi.sort((a, b) => e.conc[b.name] - e.conc[a.name])[0], lane = f.rows.find((r) => r.name === top.name).exp.lane;
    await p.click(`${P("lot")} .lg-exp[data-lg-exp="${lane}"]`, { force: true }); await sleep(400);
    const one = await look(p, "lot");
    const oneNg = one.rows.filter((r) => (r.name === top.name ? r.tracks !== e.conc[r.name] || r.exp.aria !== "true" : r.tracks > 1)).map((r) => [r.name, r.tracks]);
    check(`${tag} 4. 「${top.name}」を押すと、その設備だけ広がる（段 ${e.conc[top.name]}）`, !oneNg.length, oneNg);
    await p.focus(`${P("lot")} .lg-exp[data-lg-exp="${lane}"]`); await p.keyboard.press("Enter"); await sleep(400);
    const back = await look(p, "lot");
    const focus = await p.evaluate(() => { const a = document.activeElement; return a && a.classList.contains("lg-exp") ? a.dataset.lgExp : null; });
    check(`${tag} 4. Enter でまたまとまり、入り所は名前に残る`, back.rows.every((r) => r.tracks <= 1) && focus === String(lane), [back.rows.filter((r) => r.tracks > 1).map((r) => r.name), focus]);

    // 5. すべて展開・すべてまとめる
    await p.click(`${P("lot")} [data-lg-expall]`); await sleep(400);
    const all = await look(p, "lot");
    const allNg = all.rows.filter((r) => r.tracks !== e.conc[r.name]).map((r) => [r.name, r.tracks, e.conc[r.name]]);
    check(`${tag} 5. 「すべて広げる」で全部広がり、札は「すべてまとめる」`, !allNg.length && all.fold === 0 && all.expall === "すべてまとめる", [allNg, all.fold, all.expall]);
    await p.focus(`${P("lot")} [data-lg-expall]`); await p.keyboard.press("Enter"); await sleep(400);
    const all2 = await look(p, "lot");
    const f2 = await p.evaluate(() => document.activeElement?.matches?.(".lg-expall") || false);
    check(`${tag} 5. 札に Enter で全部 1 段に戻り、入り所は札に残る`, all2.rows.every((r) => r.tracks <= 1) && all2.fold > 0 && all2.expall === "すべて広げる" && f2,
      [all2.rows.filter((r) => r.tracks > 1).map((r) => r.name), all2.expall, f2]);

    // 6. まとめた作業を押す（一部が隠れた作業のうち、ロットのいちばん多い作業）
    const target = await p.evaluate(([sel]) => {
      const bs = [...document.querySelectorAll(`${sel} .lg-bead.is-fold[data-lg-at]`)];
      const n = (b) => document.querySelectorAll(`${sel} .lg-bead.is-fold[data-lg-at="${CSS.escape(b.dataset.lgAt)}"]`).length;
      const own = (b) => [...b.parentNode.querySelectorAll(".lg-own")].some((o) => Math.abs(+o.getAttribute("y") + 1.5 - +b.getAttribute("y")) < 0.6
        && +o.getAttribute("x") <= +b.getAttribute("x") + 1 && +o.getAttribute("x") + +o.getAttribute("width") >= +b.getAttribute("x") + +b.getAttribute("width") - 1);
      const best = bs.filter(own).sort((a, b) => n(b) - n(a) || +b.getAttribute("width") - +a.getAttribute("width"))[0] || bs[0];
      return best ? best.dataset.lgAt : null;
    }, [P("lot")]);
    const want = await p.evaluate(([at]) => {
      const d = Dashboard._state().answers.lot, key = (s) => `${s[2]}|${s[0]}|${s[1] || ""}|${s[5]}`;
      return d.lots.filter((l) => l.steps.some((s) => key(s) === at)).map((l) => l.key).sort();
    }, [target]);
    await p.click(`${P("lot")} .lg-bead.is-fold[data-lg-at="${target.replace(/"/g, '\\"')}"]`, { force: true }); await sleep(500);
    const hash = await p.evaluate(() => (location.hash.match(/lot=([^&]*)/) || [])[1] || "");
    const keys = JSON.parse(decodeURIComponent(hash || "%5B%5B%5D%5D"))[0] || [];
    check(`${tag} 6. まとめた作業を押すと、その作業の全ロット（${want.length}）を選ぶ`, want.length >= 2 && JSON.stringify([...keys].sort()) === JSON.stringify(want), [keys.length, want.length]);
    const picked = await p.evaluate(([sel, n]) => ({
      n: [...document.querySelectorAll(`${sel} .lg-lot.is-pick .lg-n`)].some((t) => t.textContent === `${n}`),
      own: [...document.querySelectorAll(`${sel} .lg-lot.is-pick .lg-own`)].filter((x) => getComputedStyle(x).display !== "none").length,
      full: [...document.querySelectorAll(`${sel} .lg-lot.is-pick .lg-full`)].filter((x) => getComputedStyle(x).display !== "none").length }), [P("lot"), want.length]);
    check(`${tag} 6. 選んだ組に ×${want.length} があり、隠れた所を含む全体の枠（.lg-own）と全体の棒（.lg-full）が見える`, picked.n && picked.own > 0 && picked.full > 0, picked);
    await p.keyboard.press("Escape"); await sleep(300);
    // 6. まとめた棒の上を、ほかのロットの待ちの糸が通る所を押す（棒の縦の真ん中で、指の下が糸の所）
    await p.mouse.move(2, 2); await sleep(200);     // 触れて前に出したロットを戻す
    const onStr = await p.evaluate(([sel]) => {
      // 糸が棒の上に重なるかは描く順で決まる（後に描いたロットが上）。ロットの組を 1 つずつ最後に回し、その糸がほかの作業のまとめた棒の上を
      // 通る所を探す（自然にも起きる重なり。押すと描き直すので、回した順は残らない）
      const svg = document.querySelector(`${sel} .lg-svg`), m = svg.getScreenCTM(), beads = [...svg.querySelectorAll(".lg-bead.is-fold[data-lg-at]")];
      for (const g of svg.querySelectorAll(".lg-lot")) {
        if (!g.querySelector(".lg-str")) continue;
        g.parentNode.appendChild(g);
        for (const r of beads) {
          if (r.closest(".lg-lot") === g) continue;
          const x0 = +r.getAttribute("x"), w = +r.getAttribute("width"), y = +r.getAttribute("y") + +r.getAttribute("height") / 2;
          for (let x = x0 + 2; x < x0 + w - 2; x += 1) {
            const pt = new DOMPoint(x, y).matrixTransform(m), hit = document.elementFromPoint(pt.x, pt.y);
            if (hit && hit.classList.contains("lg-str") && hit.closest(".lg-lot") === g) return { at: r.dataset.lgAt, x: pt.x, y: pt.y, hit: "lg-str" };
          }
        }
      }
      return null;
    }, [P("lot")]);
    if (onStr) {
      const want2 = await p.evaluate(([at]) => {
        const d = Dashboard._state().answers.lot, key = (s) => `${s[2]}|${s[0]}|${s[1] || ""}|${s[5]}`;
        return d.lots.filter((l) => l.steps.some((s) => key(s) === at)).map((l) => l.key).sort();
      }, [onStr.at]);
      await p.mouse.click(onStr.x, onStr.y); await sleep(500);
      const h2 = await p.evaluate(() => (location.hash.match(/lot=([^&]*)/) || [])[1] || "");
      const k2 = JSON.parse(decodeURIComponent(h2 || "%5B%5B%5D%5D"))[0] || [];
      check(`${tag} 6. まとめた棒の上を糸が通る所（指の下は ${onStr.hit}）を押しても、棒の作業の全ロット（${want2.length}）を選ぶ`, JSON.stringify([...k2].sort()) === JSON.stringify(want2), [k2.length, want2.length]);
      await p.keyboard.press("Escape"); await sleep(300);
    } else check(`${tag} 6. 場面に、まとめた棒の上を通る糸がある`, false, onStr);

    // 7. 経過時間の軸
    const el = await look(p, "lotel");
    check(`${tag} 7. 経過時間の軸ではまとめない（押せる名前・すべて展開・まとめた棒が無い）`, el && el.exps === 0 && el.expall === null && el.fold === 0, el && [el.exps, el.expall, el.fold]);

    // 9. 描き直しの速さ（答えの上限 500 ロットに写して増やし〈ui-eval-lotflow-ux.mjs と同じ形〉、まとめた形で 5 回の中央値。描き直しの合図から配置を測り終えるまで）
    const t = await p.evaluate(async () => {
      const a = Dashboard._state().answers.lot, base = a.lots.slice(), z = (n) => String(n).padStart(2, "0");
      const sh = (s, d) => { if (!s) return s; const t = new Date(Date.parse(s.replace(" ", "T")) + d); return `${t.getFullYear()}-${z(t.getMonth() + 1)}-${z(t.getDate())} ${z(t.getHours())}:${z(t.getMinutes())}:${z(t.getSeconds())}`; };
      for (let i = 0; a.lots.length < 500; i++) {
        const l = base[i % base.length], d = (Math.floor(i / base.length) + 1) * 7 * 60000, parts = [`${l.parts[0]}x${Math.floor(i / base.length) + 1}`, l.parts[1]];
        a.lots.push({ ...l, key: parts.join("\u001f"), parts, start: sh(l.start, d), end: sh(l.end, d), steps: l.steps.map((s) => [sh(s[0], d), sh(s[1], d), ...s.slice(2)]) });
      }
      a.count = a.lots.length;
      const pb = document.querySelector('#dashGrid .db-p[data-id="lot"] .db-pb'), xs = [];
      for (let i = 0; i < 5; i++) {
        const t0 = performance.now();
        pb.dispatchEvent(new CustomEvent("dash:repaint", { bubbles: true })); void pb.getBoundingClientRect(); void document.body.offsetHeight;
        xs.push(performance.now() - t0); await new Promise((r) => setTimeout(r, 50));
      }
      return { ms: xs.sort((x, y) => x - y)[2], fold: pb.querySelectorAll(".lg-bead.is-fold").length };
    });
    check(`${tag} 9. 500 ロットのまとめた形の描き直しが 300ms 以内（${t.ms.toFixed(0)}ms・まとめた所 ${t.fold}）`, t.ms <= 300 && t.fold > 0, t);
    await setLayout(p, LAYOUT({ merge: "eq" }));     // 写して増やした答えを読み直す

    // 8. 組む所
    await p.click("[data-db-editmode]"); await sleep(500);
    await p.click(`${P("lot")} [data-db-edit]`); await p.waitForSelector("#deFields .pv-f"); await sleep(500);
    const row = await p.evaluate(() => {
      const r = [...document.querySelectorAll("#dbEditor .de-row")].find((x) => x.querySelector("[data-de-omerge]"));
      if (!r) return null;
      const segs = [...r.querySelectorAll(".de-seg")], tops = new Set(segs.map((x) => Math.round(x.getBoundingClientRect().top)));
      return { names: segs.map((x) => x.textContent.trim()), on: r.querySelector(".de-seg.on")?.textContent.trim(), lines: tops.size, label: r.querySelector(".de-l")?.textContent.trim() };
    });
    check(`${tag} 8. 組む所に「同じ時刻」の行（広げる・まとめる。1 段。いまはまとめる）`,
      row && row.label === "同じ時刻" && row.names.join("|") === "広げる|まとめる" && row.lines === 1 && row.on === "まとめる", row);
    await p.click('#dbEditor .de-seg:has([data-de-omerge][value=""])'); await settle(p);
    const ops = await p.evaluate(() => Dashboard._state().layout.panels.find((x) => x.id === "lot").ops);
    const off = await look(p, "lot");
    const offNg = off ? off.rows.filter((r) => r.tracks !== e.conc[r.name]).map((r) => r.name) : null;
    check(`${tag} 8. 「広げる」を押すと ops.merge が外れ、広げた形になる`, ops && !("merge" in ops) && off && off.fold === 0 && !offNg.length, [ops, off && off.fold, offNg]);
    await p.close();
  }
  check("頁の誤りが無い", !errors.length, errors.slice(0, 5));
} finally {
  await app.close();
}
console.log(fails.length ? `\nNG ${fails.length} 件` : "\n全部 OK");
process.exit(fails.length ? 1 : 0);
