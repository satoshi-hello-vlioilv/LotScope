// 評価関数（開発用。版 3.153.0。利用者の要望 2026-12-11）: ダッシュボードの「ロットの流れ」（lotgantt）。キーの列の組（鋳造番号 × ロット番号）で
// 1 ロットを見分け、縦は工程（設備のレーン）・横は時刻で、ロットを工程ごとの作業の棒と待ちの糸でつないだ数珠に描く。
//   node program/tools/ui-eval-lotflow.mjs [1728x1152,1536x864,1280x720]
// 場面は工程を流れるロットを足した形（この本が TPA_UI_FLOW=1 を付けて開発用サーバーを起こす。tests/ui_window_scene.py の add_work_flow）。
// 1. 見分け: 答えのロットのキーは「鋳造番号／ロット番号」の組で、同じロット番号（R1 など）が鋳造ごとに別のロットになる。描いたロットの数珠の数 ＝ 答えの
//    ロットの数（描き切れないときは、下の段の「出す順に n／全部 ロット」の n が描いた数・全部が答えの数）
// 2. 縦は工程: レーンの名前が答えの流れの順（route）で、最初の工程が上・最後の工程が下。どのロットも、棒は通った工程のレーンの中に入る
// 3. 数珠: ロットごとに、棒の数 ＝ 工程の数（終了の記録の無い工程は ◇）・糸の数 ＝ 作業終了が分かる前の工程から次の工程への数
// 4. 収まる: 3 つの大きさで、どちらのパネル（時刻の軸・経過時間の軸）も図がパネルの中に収まり、棒・糸・レーンの名前がはみ出さない。棒は重ねて描かない
//    （段に入り切らないときは出す順の前から入る数だけ描き、描いた数とほかの数を下に書く）
// 5. 選ぶ: ロットの棒を押すと選んだままになり、同じロットの棒がどの工程でも濃いまま（ほかは薄くなる。まとめた数 ×n も薄くしない）・下の段にそのロットの
//    キーの組・リードタイム。ほかのロットの流れのパネル（経過時間の軸）でも同じロットが浮く。× でも、図の空いた所を押しても外れる
// 6. 色分け: 既定（キーが 2 つ以上）は最初のキー（鋳造番号）ごとで、同じ鋳造のロットは同じ色・違う鋳造は違う色。「工程ごと」にすると棒はレーンの色、
//    「ロットごと」にすると出す順で隣のロットは違う色
// 7. 組む所: キーの札（鋳造番号・ロット番号）・対象・出す順・横の軸・色分け・見出しの行が 1 段に収まる（折り返さない）
// 8. 頁の誤りが無い
// 全部合えば終了コード 0
import { launch, sleep, waitDash } from "./ui-harness.mjs";

process.env.TPA_UI_FLOW = "1";
const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${String(JSON.stringify(got)).slice(0, 900)}`}`); if (!ok) fails.push(name); };
const VIEWS = (process.argv[2] || "1728x1152,1536x864,1280x720").split(",").map((v) => { const [w, h] = v.split("x").map(Number); return { width: w, height: h }; });
const KEYS = ["鋳造番号", "ロット番号"];
const LAYOUT = { rows: 8, panels: [
  { id: "lot", x: 0, y: 0, w: 12, h: 5, title: "", visual: "lotgantt", source: "work", period: { column: "@workday", kind: "days", n: 3 }, ops: { keys: KEYS }, body: { rows: [], cols: [], measures: [{ agg: "lots" }] } },
  { id: "lotel", x: 0, y: 5, w: 12, h: 3, title: "", visual: "lotgantt", source: "work", period: { column: "@workday", kind: "days", n: 3 }, ops: { keys: KEYS, axis: "elapsed", order: "lead" }, body: { rows: [], cols: [], measures: [{ agg: "lots" }] } }] };
const P = (id) => `#dashGrid .db-p[data-id="${id}"]`;
const answer = (p, id) => p.evaluate((k) => Dashboard._state().answers[k], id);
const settle = async (p) => { await sleep(300); await waitDash(p); await sleep(600); };

/** パネルの描いた形: レーン（名前・上下）・ロットごとの棒・糸・はみ出し */
const drawn = (p, id) => p.$eval(P(id), (panel) => {
  const svg = panel.querySelector(".lg-svg");
  if (!svg) return null;
  const pb = panel.getBoundingClientRect(), sb = svg.getBoundingClientRect();
  const lanes = [...svg.querySelectorAll(".lg-lane")].map((r) => { const b = r.getBoundingClientRect(); return { top: b.top, bottom: b.bottom }; });
  const names = [...svg.querySelectorAll(".og-name")].map((t) => t.firstChild.textContent);
  const out = (b) => b.right > pb.right + 1 || b.bottom > pb.bottom + 1 || b.left < pb.left - 1;
  const lots = [...svg.querySelectorAll(".lg-lot")].map((g) => ({
    key: g.dataset.lgLot,
    beads: [...g.querySelectorAll(".lg-bead, .lg-open")].map((x) => { const b = x.getBoundingClientRect(); return { cy: b.top + b.height / 2, fill: x.getAttribute("fill"), stroke: x.getAttribute("stroke"), out: out(b) }; }),
    strings: g.querySelectorAll(".lg-str").length }));
  const nameOut = [...svg.querySelectorAll(".og-name")].some((t) => out(t.getBoundingClientRect()));
  return { lanes, names, lots, svgOut: sb.bottom > pb.bottom + 1 || sb.right > pb.right + 1, nameOut,
    dense: svg.classList.contains("is-dense"), shown: (panel.querySelector("[data-lg-shown]")?.dataset.lgShown || "").split("/").map(Number) };
});

const app = await launch();
const errors = [];
try {
  for (const view of VIEWS) {
    const tag = `${view.width}x${view.height}`;
    const p = await app.newPage("light", view, { screen: "dash" });
    p.on("pageerror", (e) => errors.push(`${tag}: ${e.message}`));
    await waitDash(p);
    await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT); await settle(p);
    const a = await answer(p, "lot");
    check(`${tag} 答えがロットの流れ（エラーなし・ロットあり）`, a && a.kind === "lotgantt" && !a.error && (a.lots || []).length > 0, a && [a.kind, a.error, (a.lots || []).length]);
    if (!a || !a.lots) { await p.close(); continue; }
    // 1. 見分け
    const parts = a.lots.map((l) => l.parts || []);
    check(`${tag} 1. キーは 2 つの列の組（鋳造番号／ロット番号）`, JSON.stringify(a.keys) === JSON.stringify(KEYS) && parts.every((x) => x.length === 2 && x[0] && x[1]), [a.keys, parts.slice(0, 3)]);
    const lastParts = new Set(parts.map((x) => x[1]));
    check(`${tag} 1. 同じロット番号が鋳造ごとに別のロット（ロットの数 > ロット番号の種類）`, a.lots.length > lastParts.size && new Set(a.lots.map((l) => l.key)).size === a.lots.length, [a.lots.length, lastParts.size]);
    for (const id of ["lot", "lotel"]) {
      const ans = await answer(p, id), d = await drawn(p, id);
      if (!d) { check(`${tag} ${id}: 数珠の図がある`, false, null); continue; }
      const all = ans.count || ans.lots.length, [sn, sa] = d.shown;
      check(`${tag} ${id} 1. 描いた数珠の数 ＝ 答えのロットの数（描き切れないときは下の段の「n／全部 ロット」の n と全部が合う）`,
        d.lots.length > 0 && (d.shown.length === 1 ? d.lots.length === all : sn === d.lots.length && sa === all && sn < all), [d.lots.length, d.shown, all]);
      // 2. 縦は工程
      const route = (ans.route || []).map((i) => ans.equips[i].name).filter((n) => d.names.includes(n));
      check(`${tag} ${id} 2. レーンは流れの順（上から ${route.join("→")}）`, JSON.stringify(d.names) === JSON.stringify(route) && d.names[0] === "HOT" && d.names[d.names.length - 1] === "SL1", [d.names, route]);
      const byKey = new Map(ans.lots.map((l) => [l.key, l]));
      let laneNg = [], countNg = [];
      d.lots.forEach((g) => {
        const l = byKey.get(g.key);
        if (!l) { countNg.push([g.key, "答えに無い"]); return; }
        l.steps.forEach((s, k) => {
          const lane = d.lanes[d.names.indexOf(ans.equips[s[2]].name)], b = g.beads[k];
          if (!lane || !b || b.cy < lane.top || b.cy > lane.bottom) laneNg.push([g.key, ans.equips[s[2]].name]);
        });
        // 3. 糸の数: 作業終了が分かる（または作業中の）前の工程があるときにつなぐ
        const known = l.steps.reduce((acc, s, k) => acc + (k > 0 && l.steps.slice(0, k).some((x) => x[1] || x[5] === "r") ? 1 : 0), 0);
        if (g.beads.length !== l.steps.length || g.strings !== known) countNg.push([g.key, g.beads.length, l.steps.length, g.strings, known]);
      });
      check(`${tag} ${id} 2. 棒は通った工程のレーンの中`, !laneNg.length, laneNg.slice(0, 5));
      check(`${tag} ${id} 3. 棒の数 ＝ 工程の数・糸の数 ＝ つなげる工程の数`, !countNg.length, countNg.slice(0, 5));
      // 4. 収まる
      const beadOut = d.lots.flatMap((g) => g.beads.filter((b) => b.out).map(() => g.key));
      check(`${tag} ${id} 4. 棒を重ねて描かない（入らないロットは出す順の前から減らし、描いた数を下に書く）`,
        !d.dense, [d.dense, d.shown, d.lots.length]);
      check(`${tag} ${id} 4. 図・棒・レーンの名前がパネルの中`, !d.svgOut && !d.nameOut && !beadOut.length, [d.svgOut, d.nameOut, beadOut.slice(0, 3)]);
    }
    // 5. 選ぶ
    // 1 回の作業にまとめた棒（×n）を持つロットを押す（押したロットの ×n が薄くならないかも見る）
    const first = await p.$eval(P("lot"), (x) => (x.querySelector(".lg-lot:has(.lg-n)") || x.querySelector(".lg-lot")).dataset.lgLot);
    await p.click(`${P("lot")} .lg-lot[data-lg-lot="${first}"] .lg-bead`); await sleep(400);
    const picked = await p.$eval(P("lot"), (x) => ({ has: !!x.querySelector(".lg-svg.has-pick"), pick: x.querySelector(".lg-lot.is-pick")?.dataset.lgLot, foot: x.querySelector(".lg-pick")?.textContent || "" }));
    const fl = a.lots.find((l) => l.key === first);
    // 押した棒と同じロットの棒は、どの工程でも濃いまま（ほかのロットは薄い）。通った工程の数だけある
    const lit = await p.$eval(P("lot"), (x, k) => {
      const op = (el) => +getComputedStyle(el.closest(".lg-lot")).opacity;
      const mine = [...x.querySelectorAll(".lg-lot")].filter((g) => g.dataset.lgLot === k).flatMap((g) => [...g.querySelectorAll(".lg-bead, .lg-open")]);
      const other = [...x.querySelectorAll(".lg-lot")].filter((g) => g.dataset.lgLot !== k).flatMap((g) => [...g.querySelectorAll(".lg-bead")]);
      return { mine: mine.length, mineOp: Math.min(...mine.map(op)), otherOp: Math.max(...other.map(op)) };
    }, first);
    const lanesOf = new Set((fl ? fl.steps : []).map((s) => s[2])).size;
    check(`${tag} 5. 押したロットの棒は、通った工程（${lanesOf}）のどれでも濃く、ほかのロットは薄い`,
      lit.mine === (fl ? fl.steps.length : -1) && lanesOf > 1 && lit.mineOp > 0.9 && lit.otherOp < 0.5, [lit, lanesOf]);
    const nOp = await p.$eval(P("lot"), (x) => [...x.querySelectorAll(".lg-lot.is-pick .lg-n")].map((t) => +getComputedStyle(t).opacity));
    check(`${tag} 5. 押したロットのまとめた数（×n）は薄くしない`, nOp.length > 0 && Math.min(...nOp) > 0.99, nOp);
    const other = await p.$eval(P("lotel"), (x) => ({ has: !!x.querySelector(".lg-svg.has-pick"), pick: x.querySelector(".lg-lot.is-pick")?.dataset.lgLot || "" }));
    check(`${tag} 5. 押したロットは、ほかのロットの流れのパネル（経過時間の軸）でも浮く`, other.has && other.pick === first, [other, first]);
    // 同じロットは、並びの違うパネル（始まった順・LT の長い順）でも同じ色
    const fills = await p.$$eval(`${P("lot")} .lg-lot.is-pick .lg-bead, ${P("lotel")} .lg-lot.is-pick .lg-bead`, (xs) => [...new Set(xs.map((x) => x.getAttribute("fill")))]);
    check(`${tag} 5. 押したロットの色は、どちらのパネルでも同じ`, fills.length === 1, fills);
    check(`${tag} 5. 押したロットが選んだままになり、下の段にキーの組と LT`, picked.has && picked.pick === first && fl && fl.parts.every((x) => picked.foot.includes(x)) && /LT/.test(picked.foot), [picked, first]);
    await p.click(`${P("lot")} [data-lg-unpick]`); await sleep(400);
    check(`${tag} 5. × で選んだロットが外れる（どのパネルでも）`, await p.$$eval(`${P("lot")}, ${P("lotel")}`, (xs) => xs.every((x) => !x.querySelector(".lg-svg.has-pick") && !x.querySelector(".lg-pick"))), "");
    await p.click(`${P("lot")} .lg-lot[data-lg-lot="${first}"] .lg-bead`); await sleep(400);
    const lane = await p.$(`${P("lot")} .lg-lane`), lb = await lane.boundingBox();
    await p.mouse.click(lb.x + lb.width - 20, lb.y + 2); await sleep(400);
    check(`${tag} 5. 図の空いた所を押しても選んだロットが外れる`, await p.$$eval(`${P("lot")}, ${P("lotel")}`, (xs) => xs.every((x) => !x.querySelector(".lg-svg.has-pick"))), "");
    // 6・7. 組む所
    await p.click("[data-db-editmode]"); await sleep(300);
    await p.click(`${P("lot")} [data-db-edit]`); await p.waitForSelector("#deFields .pv-f"); await settle(p);
    const chips = await p.$$eval("#dbEditor .de-clss .pv-chip b", (xs) => xs.map((x) => x.textContent));
    check(`${tag} 7. キーの札が鋳造番号・ロット番号の順`, JSON.stringify(chips) === JSON.stringify(KEYS), chips);
    const rows = await p.$$eval("#dbEditor .de-ops > .de-row", (rs) => rs.map((r) => {
      const kids = [...r.children].filter((c) => c.getBoundingClientRect().height > 0), tops = kids.map((c) => Math.round(c.getBoundingClientRect().top));
      const l = r.querySelector(".de-l"); return { label: l ? l.textContent : "", lines: new Set(tops.filter((t) => Math.abs(t - tops[0]) > 12)).size, labelH: l ? l.getBoundingClientRect().height : 0 };
    }));
    const wrapped = rows.filter((r) => r.label !== "キー" && (r.lines > 0 || r.labelH > 24));
    check(`${tag} 7. 組む所の行（対象・出す順・横の軸・色分け・見出し）が 1 段に収まる`, rows.length >= 6 && !wrapped.length, rows);
    const colorOf = async () => (await drawn(p, "lot")).lots;
    await p.selectOption("[data-de-ocolor]", "@step"); await settle(p);
    const st = await colorOf(), lanesColor = new Map();
    let stepNg = 0;
    const ans2 = await answer(p, "lot");
    st.forEach((g) => { const l = ans2.lots.find((x) => x.key === g.key); l.steps.forEach((s, k) => { const c = g.beads[k].fill || g.beads[k].stroke, n = ans2.equips[s[2]].name; if (lanesColor.has(n) && lanesColor.get(n) !== c) stepNg++; lanesColor.set(n, c); }); });
    check(`${tag} 6. 工程ごと: 同じレーンの棒は同じ色・レーンごとに違う色`, !stepNg && new Set(lanesColor.values()).size === lanesColor.size, [stepNg, [...lanesColor]]);
    await p.selectOption("[data-de-ocolor]", ""); await settle(p);
    const gr = await colorOf(), castColor = new Map();
    let castNg = 0;
    gr.forEach((g) => { const cast = g.key.split("／")[0], c = g.beads.find((b) => b.fill)?.fill; if (!c) return; if (castColor.has(cast) && castColor.get(cast) !== c) castNg++; castColor.set(cast, c); });
    const casts = [...castColor.keys()], neighbours = casts.slice(1).filter((c, i) => castColor.get(c) === castColor.get(casts[i])).length;
    check(`${tag} 6. 既定（キーが 2 つ）は鋳造番号ごと: 同じ鋳造は同じ色・隣の鋳造は違う色`, !castNg && casts.length > 1 && !neighbours, [castNg, neighbours, casts.length]);
    await p.selectOption("[data-de-ocolor]", "@lot"); await settle(p);
    // 色は 8 色を回して使うので、鋳造ごとと色の数では比べられない。同じ鋳造のロットに違う色があることと、出す順で隣のロットが違う色であることを見る
    const byLot = (await colorOf()).map((g) => [g.key.split("／")[0], g.beads.find((b) => b.fill)?.fill]).filter((x) => x[1]);
    const lotNg = byLot.slice(1).filter((x, i) => x[1] === byLot[i][1]).length, castKinds = new Map();
    byLot.forEach(([cast, c]) => castKinds.set(cast, (castKinds.get(cast) || new Set()).add(c)));
    const split = [...castKinds.values()].filter((v) => v.size > 1).length;
    check(`${tag} 6. ロットごと: 同じ鋳造のロットも色が分かれ、出す順で隣のロットは違う色`, split > 0 && !lotNg, [split, lotNg]);
    await p.click("[data-de-cancel]"); await sleep(300);
    await p.close();
  }
  check("8. 頁の誤りが無い", !errors.length, errors.slice(0, 5));
} finally {
  await app.close();
}
console.log(fails.length ? `\nNG ${fails.length} 件` : "\n全部合いました");
process.exit(fails.length ? 1 : 0);
