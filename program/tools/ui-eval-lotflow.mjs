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
// 7. 組む所: キーの札（鋳造番号・ロット番号）・対象・出す順・横の軸・色分け・棒の名の行が 1 段に収まる（折り返さない）
// 8. 頁の誤りが無い
// 9. 見分けの土台（レビューの指摘 2026-12-11。場面は現場の揺れを入れた形: 書き分け・1 年で一周するロット番号・キーの空いた作業）:
//    書き分け（全角・小文字）は同じロットにそろう（そろえたキーが重ならない・書き分けた工程も同じロットに入る）。キーの空いた作業の数を答えと札で知らせる。
//    同じキーの 40 日前の別の回は分け（リードタイムが延びない）、札とロットに知らせる
// 10. まとめた棒（1 回の作業に何ロット）を押すと、その作業の全ロットを選び、下の段の札で 1 本に絞れる
// 11. 探す: 下の段の欄にキーの値（小文字・空白区切りでも）を打って Enter でそのロットを選ぶ。描き切れないロットも選ぶと描く。鋳造番号だけなら、その鋳造の全ロット
// 12. Esc で選んだロットを外す
// 13. 選んだロットの工程表（下のパネル。ops.view = steps）: 選ぶ前は一言・選ぶと工程（ガントのレーンの順）・開始・終了・作業・待ちの表。待ちが工程の平均より長い
//     行だけ ▲。1 回の作業の行は ×n で、押すとガントでその作業の全ロットが浮く。表はパネルの中で、下が大きく空かない。表の頭にロットの名（大きく）と LT、
//     何本も選んだときはその札（押すと表のロットを替える）。組む所で表し方を替えても、押した所が同じ高さで見える
// （10 には、まとめた棒を押した直後に指が棒の上に残っても、選んだ全ロットが濃いことも入る。工程表の引き出しを出したままの選び替えで見る）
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
const LAYOUT2 = { rows: 8, panels: [LAYOUT.panels[0],
  { id: "steps", x: 0, y: 5, w: 12, h: 3, title: "", visual: "lotgantt", source: "work", period: { column: "@workday", kind: "days", n: 3 }, ops: { keys: KEYS, view: "steps" }, body: { rows: [], cols: [], measures: [{ agg: "lots" }] } }] };
const P = (id) => `#dashGrid .db-p[data-id="${id}"]`;
/** キーの値をそろえる（窓の lot_part と別に書いた答え: NFKC・大文字・前後の空白・整数の「.0」） */
const norm = (x) => { const k = String(x).normalize("NFKC").toUpperCase().trim(), m = k.match(/^(-?\d+)\.0+$/); return m ? m[1] : k; };
const lotBy = (a, cast, lot) => a.lots.find((l) => (l.parts || [])[0] === cast && (l.parts || [])[1] === lot);
const picks = (p, id) => p.$$eval(`${P(id)} .lg-lot.is-pick`, (gs) => gs.map((g) => g.dataset.lgLot));
const find = async (p, q) => { await p.fill(`${P("lot")} .lg-find`, q); await p.press(`${P("lot")} .lg-find`, "Enter"); await sleep(500); };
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
      if (id === "lot") {
        // 字（×n の幅 約 16px）が入る幅（24px 以上）の棒だけを見る。それより短い棒は、字を置くと隣の棒に重なるので、触れた説明（同じ作業に n ロット）に任せる
        const nNg = await p.$$eval(`${P(id)} .lg-lot`, (gs) => gs.filter((g) => [...g.querySelectorAll(".lg-bead[data-lg-at]")].filter((b) => +b.getAttribute("width") >= 24).length > g.querySelectorAll(".lg-n").length).map((g) => g.dataset.lgLot));
        check(`${tag} ${id} 4. まとめた棒（字が入る幅）には、どの大きさでも ×n を出す`, !nNg.length, nNg.slice(0, 5));
      }
      check(`${tag} ${id} 4. 図・棒・レーンの名前がパネルの中`, !d.svgOut && !d.nameOut && !beadOut.length, [d.svgOut, d.nameOut, beadOut.slice(0, 3)]);
    }
    // 5. 選ぶ
    // 1 回の作業にまとめた棒（×n）を持つロットを押す（押したロットの ×n が薄くならないかも見る）
    const first = await p.$eval(P("lot"), (x) => (x.querySelector(".lg-lot:has(.lg-n)") || x.querySelector(".lg-lot")).dataset.lgLot);
    await p.click(`${P("lot")} .lg-lot[data-lg-lot="${first}"] .lg-bead`); await sleep(400);
    const picked = await p.$eval(P("lot"), (x) => ({ has: !!x.querySelector(".lg-svg.has-pick"), pick: x.querySelector(".lg-lot.is-pick")?.dataset.lgLot, foot: x.querySelector(".lg-pick")?.textContent || "",
      lt: (x.querySelector(".lg-det .lg-tname small") || x.querySelector(".lg-pick"))?.textContent || "" }));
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
    check(`${tag} 5. 押したロットが選んだままになり、下の段にキーの組と、引き出しの頭（引き出しが無ければ下の段）に LT`, picked.has && picked.pick === first && fl && fl.parts.every((x) => picked.foot.includes(x)) && /LT/.test(picked.lt), [picked, first]);
    await p.click(`${P("lot")} [data-lg-unpick]`); await sleep(400);
    check(`${tag} 5. × で選んだロットが外れる（どのパネルでも）`, await p.$$eval(`${P("lot")}, ${P("lotel")}`, (xs) => xs.every((x) => !x.querySelector(".lg-svg.has-pick") && !x.querySelector(".lg-pick"))), "");
    await p.click(`${P("lot")} .lg-lot[data-lg-lot="${first}"] .lg-bead`); await sleep(400);
    const lane = await p.$(`${P("lot")} .lg-lane`), lb = await lane.boundingBox();
    await p.mouse.click(lb.x + lb.width - 20, lb.y + 2); await sleep(400);
    check(`${tag} 5. 図の空いた所を押しても選んだロットが外れる`, await p.$$eval(`${P("lot")}, ${P("lotel")}`, (xs) => xs.every((x) => !x.querySelector(".lg-svg.has-pick"))), "");
    // 9. 見分けの土台
    const nk = new Set(a.lots.map((l) => l.parts.map(norm).join("\u0000")));
    check(`${tag} 9. 書き分け（全角・小文字・前後の空白）はそろえて同じロット（そろえたキーが重ならない）`, nk.size === a.lots.length, [nk.size, a.lots.length]);
    const sp = lotBy(a, "K26-118", "R2"), lw = lotBy(a, "K26-119", "R1"), eqn = (l) => (l ? l.steps.map((s) => a.equips[s[2]].name) : []);
    check(`${tag} 9. 全角で書いた工程（CR1）・小文字で書いた工程（HOT）も同じロットに入る`, eqn(sp).includes("CR1") && eqn(sp).includes("HOT") && eqn(lw).includes("HOT") && eqn(lw).includes("CR1"), [eqn(sp), eqn(lw)]);
    const badges = await p.$eval(P("lot"), (x) => ({ nokey: x.querySelector("[data-lg-nokey]")?.dataset.lgNokey, split: x.querySelector("[data-lg-split]")?.dataset.lgSplit }));
    check(`${tag} 9. キーの空いた作業の数を答えと札で知らせる`, a.noKey > 0 && +badges.nokey === a.noKey, [a.noKey, badges]);
    const lp = lotBy(a, "K26-120", "R1");
    const marks = await p.$eval(`${P("lot")} [data-lg-split]`, (x) => x.textContent).catch(() => "");
    check(`${tag} 9. 同じキーの別ロットの札は ⚠（▲ は「待ちが平均より長い」だけに使う）`, marks.startsWith("⚠") && !marks.includes("▲"), marks);
    check(`${tag} 9. 同じキーの 40 日前の別の回は分ける（リードタイムが延びない）・札とロットで知らせる`,
      lp && lp.split && (Date.parse(lp.end || lp.start) - Date.parse(lp.start)) < 10 * 86400000 && a.split >= 1 && +badges.split === a.split && a.splitDays === 30, [lp && [lp.split, lp.start, lp.end], a.split, badges]);
    // 10. まとめた棒
    // 先にほかのロットを 1 本選んでおく（初めに選ぶと図の下に工程表の引き出しが出て、図を組み直して棒が指の下から動く。版 3.160.0。
    // 出したままの選び替えは図を組み直さないので、指は押した棒の上に残る）
    await p.$eval(P("lot"), (x) => [...x.querySelectorAll(".lg-lot")].find((g) => !g.querySelector(".lg-bead[data-lg-at]"))?.querySelector(".lg-bead")
      ?.dispatchEvent(new MouseEvent("click", { bubbles: true })));
    await sleep(500);
    const at = await p.$eval(P("lot"), (x) => x.querySelector(".lg-bead[data-lg-at]")?.dataset.lgAt);
    const mates = a.lots.filter((l) => l.steps.some((s) => `${s[2]}|${s[0]}|${s[1] || ""}|${s[5]}` === at)).map((l) => l.key);
    if (at) await p.click(`${P("lot")} .lg-bead[data-lg-at="${at}"] >> nth=-1`, { force: true });
    await sleep(500);
    const got10 = await picks(p, "lot"), mem = await p.$$eval(`${P("lot")} [data-lg-one]`, (xs) => xs.map((x) => x.dataset.lgOne));
    check(`${tag} 10. まとめた棒を押すと、その作業の全ロット（${mates.length}）を選ぶ・下の段に 1 本ずつの札`,
      at && mates.length > 1 && got10.length === mates.length && mates.every((k) => got10.includes(k)) && mem.length === mates.length, [at, mates, got10, mem]);
    // 押した直後（指が棒の上に残る）も、選んだロットはどれも濃い（触れた 1 本だけを濃くしない）
    const op10 = await p.$$eval(`${P("lot")} .lg-lot.is-pick`, (gs) => gs.map((g) => [g.matches(":hover"), +getComputedStyle(g).opacity]));
    check(`${tag} 10. まとめた棒を押した直後（指が上に残る）も、選んだ全ロットが濃い`, op10.length === mates.length && op10.some((x) => x[0]) && op10.every((x) => x[1] > 0.9), op10);
    if (mem.length > 1) await p.click(`${P("lot")} [data-lg-one="${mem[1]}"]`);
    await sleep(400);
    const got10b = await picks(p, "lot");
    check(`${tag} 10. 札を押すと、その 1 本に絞る`, got10b.length === 1 && got10b[0] === mem[1], [got10b, mem[1]]);
    // 11. 探す
    await find(p, "k26-118　r2");
    const got11 = await picks(p, "lot");
    check(`${tag} 11. キーで探す（小文字・全角の空白で区切っても）と、そのロットを選ぶ`, sp && got11.length === 1 && got11[0] === sp.key, [got11, sp && sp.key]);
    const many = Object.entries(Object.groupBy(a.lots, (l) => l.parts[0])).sort((x, y) => y[1].length - x[1].length)[0];
    await find(p, many[0]);
    const castLots = many[1].map((l) => l.key), got11c = await picks(p, "lot");
    check(`${tag} 11. 鋳造番号だけで探すと、その鋳造の全ロットを選ぶ`, castLots.length > 1 && got11c.length === castLots.length && castLots.every((k) => got11c.includes(k)), [castLots, got11c]);
    await find(p, "zzz-無いロット");
    const miss = await p.$eval(`${P("lot")} .og-foot`, (x) => x.querySelector(".lg-miss")?.textContent || "");
    check(`${tag} 11. 当たらないときは、色だけでなく字で「当たるロットはありません」`, miss.includes("zzz-無いロット") && miss.includes("当たるロットはありません"), miss);
    // 12. Esc
    await p.click(`${P("lot")} .lg-lot[data-lg-lot="${first}"] .lg-bead`); await sleep(300);
    check(`${tag} 11. 探した後にほかの選び方（棒を押す）で選ぶと、探す欄の古い字を空ける`, (await p.$eval(`${P("lot")} .lg-find`, (x) => x.value)) === "", await p.$eval(`${P("lot")} .lg-find`, (x) => x.value));
    await find(p, "k26-118 r2");
    await p.keyboard.press("Escape"); await sleep(400);
    check(`${tag} 12. Esc で選んだロットを外す（探す欄の字も空ける）`, !(await picks(p, "lot")).length && !(await picks(p, "lotel")).length
      && (await p.$eval(`${P("lot")} .lg-find`, (x) => x.value)) === "", await picks(p, "lot"));
    // 6・7. 組む所
    await p.click("[data-db-editmode]"); await sleep(300);
    await p.click(`${P("lot")} [data-db-edit]`); await p.waitForSelector("#deFields .pv-f"); await settle(p);
    const chips = await p.$$eval("#dbEditor .de-clss .pv-chip b", (xs) => xs.map((x) => x.textContent));
    check(`${tag} 7. キーの札が鋳造番号・ロット番号の順`, JSON.stringify(chips) === JSON.stringify(KEYS), chips);
    const rows = await p.$$eval("#dbEditor .de-ops > .de-row", (rs) => rs.map((r) => {
      const kids = [...r.children].filter((c) => c.getBoundingClientRect().height > 0), tops = kids.map((c) => Math.round(c.getBoundingClientRect().top));
      const l = r.querySelector(".de-l"); return { label: l ? l.textContent : "", lines: new Set(tops.filter((t) => Math.abs(t - tops[0]) > 12)).size, labelH: l ? l.getBoundingClientRect().height : 0 };
    }));
    // キーは札が折り返す行・作業終了は「読めた例: 開始 → 終了」を選びの下に置く行（版 3.162.0。この 2 つは 1 段と決めていない）
    const wrapped = rows.filter((r) => !["キー", "作業終了"].includes(r.label) && (r.lines > 0 || r.labelH > 24));
    check(`${tag} 7. 組む所の行（対象・出す順・横の軸・色分け・棒の名）が 1 段に収まる`, rows.length >= 6 && !wrapped.length, rows);
    const colorOf = async () => (await drawn(p, "lot")).lots;
    const castOf = (k) => (a.lots.find((l) => l.key === k) || { parts: [k] }).parts[0];
    await p.selectOption("[data-de-ocolor]", "@step"); await settle(p);
    const st = await colorOf(), lanesColor = new Map();
    let stepNg = 0;
    const ans2 = await answer(p, "lot");
    st.forEach((g) => { const l = ans2.lots.find((x) => x.key === g.key); l.steps.forEach((s, k) => { const c = g.beads[k].fill || g.beads[k].stroke, n = ans2.equips[s[2]].name; if (lanesColor.has(n) && lanesColor.get(n) !== c) stepNg++; lanesColor.set(n, c); }); });
    check(`${tag} 6. 工程ごと: 同じレーンの棒は同じ色・レーンごとに違う色`, !stepNg && new Set(lanesColor.values()).size === lanesColor.size, [stepNg, [...lanesColor]]);
    await p.selectOption("[data-de-ocolor]", ""); await settle(p);
    const gr = await colorOf(), castColor = new Map();
    let castNg = 0;
    gr.forEach((g) => { const cast = castOf(g.key), c = g.beads.find((b) => b.fill)?.fill; if (!c) return; if (castColor.has(cast) && castColor.get(cast) !== c) castNg++; castColor.set(cast, c); });
    const casts = [...castColor.keys()], neighbours = casts.slice(1).filter((c, i) => castColor.get(c) === castColor.get(casts[i])).length;
    check(`${tag} 6. 既定（キーが 2 つ）は鋳造番号ごと: 同じ鋳造は同じ色・隣の鋳造は違う色`, !castNg && casts.length > 1 && !neighbours, [castNg, neighbours, casts.length]);
    await p.selectOption("[data-de-ocolor]", "@lot"); await settle(p);
    // 色は 8 色を回して使うので、鋳造ごとと色の数では比べられない。同じ鋳造のロットに違う色があることと、出す順で隣のロットが違う色であることを見る
    const byLot = (await colorOf()).map((g) => [castOf(g.key), g.beads.find((b) => b.fill)?.fill]).filter((x) => x[1]);
    const lotNg = byLot.slice(1).filter((x, i) => x[1] === byLot[i][1]).length, castKinds = new Map();
    byLot.forEach(([cast, c]) => castKinds.set(cast, (castKinds.get(cast) || new Set()).add(c)));
    const split = [...castKinds.values()].filter((v) => v.size > 1).length;
    check(`${tag} 6. ロットごと: 同じ鋳造のロットも色が分かれ、出す順で隣のロットは違う色`, split > 0 && !lotNg, [split, lotNg]);
    // 7. 表し方を替えても、押した行が組む所の見える所に残る（上の ② の行が増え・減っても押し出さない）
    for (const v of ["steps", ""]) {
      const sel = `#dbEditor input[name="de-oview"][value="${v}"]`;
      await p.$eval(sel, (x) => x.closest(".de-row").scrollIntoView({ block: "end" })); await sleep(200);
      const y0 = await p.$eval(sel, (x) => x.closest("label").getBoundingClientRect().top);
      await p.click(`${sel} >> xpath=..`); await settle(p);
      const at = await p.$eval(sel, (x) => { const mn = x.closest(".de-main"), m = mn.getBoundingClientRect(), b = x.closest("label").getBoundingClientRect();
        return { top: b.top, inView: b.top >= m.top && b.bottom <= m.bottom, on: x.checked, edge: mn.scrollTop <= 0 || mn.scrollTop >= mn.scrollHeight - mn.clientHeight - 1 }; });
      // 同じ高さ（送りの端で寄せ切れないときは、見えていれば良い）
      check(`${tag} 7. 表し方を「${v ? "選んだロットの工程表" : "流れの図"}」に替えても、押した所が見える（送れる限り同じ高さ）`, at.on && at.inView && (Math.abs(at.top - y0) <= 2 || at.edge), [y0, at]);
    }
    await p.click("[data-de-cancel]"); await sleep(300);
    // 11. 描き切れないロット: 狭いパネル（4 列・4 段。幅で描くロットの数が答えより少ない）で、描いていないロットを探す
    // （低いパネルでは下の段が入らないので、探す欄も出さない。版 3.191.0。前は探す欄がパネルの下に切れていた）
    await p.evaluate((l) => Dashboard._setLayout(l), { rows: 8, panels: [{ ...LAYOUT.panels[0], w: 3, h: 4 }] }); await settle(p);
    const shownKeys = new Set((await drawn(p, "lot")).lots.map((g) => g.key)), hidden = [...a.lots].reverse().find((l) => !shownKeys.has(l.key));
    if (hidden) await find(p, hidden.parts.join(" "));
    const got11b = hidden ? await picks(p, "lot") : [], d11 = await drawn(p, "lot");
    check(`${tag} 11. 描き切れないロットも、探すと描いて選ぶ（狭いパネルで ${shownKeys.size}／${a.lots.length} ロット）`,
      hidden && got11b.length === 1 && got11b[0] === hidden.key && !d11.svgOut, [shownKeys.size, a.lots.length, got11b, hidden && hidden.key]);
    await p.keyboard.press("Escape"); await sleep(300);
    // 13. 選んだロットの工程表
    await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT2); await settle(p);
    const tabText = () => p.$eval(P("steps"), (x) => `${[...x.querySelectorAll("thead th")].map((h) => h.firstChild.textContent).join("・")}｜${(x.querySelector(".lg-tab-empty")?.textContent || "").trim()}`), empty = await tabText();
    check(`${tag} 13. 選ぶ前は表の見出しと「上のガントでロットを押すと、ここに工程表が出ます」（と、何が出るかの一言）`,
      empty.startsWith("工程・開始・終了・作業・待ち・時間の内訳｜上のガントでロットを押すと、ここに工程表が出ます") && empty.includes("待ちの長い所に ▲"), empty);
    const a2 = await answer(p, "lot"), batchOf = (s) => a2.lots.filter((l) => l.steps.some((t) => t[2] === s[2] && t[0] === s[0] && (t[1] || "") === (s[1] || "") && t[5] === s[5])).length;
    // 工程の多い・まとめた作業のあるロットを、探す欄で選ぶ
    const tl = a2.lots.filter((l) => l.steps.some((s) => batchOf(s) > 1)).sort((x, y) => y.steps.length - x.steps.length)[0];
    await find(p, tl.parts.join(" "));
    const lanes = (await drawn(p, "lot")).names;
    const tab = await p.$eval(P("steps"), (x) => {
      const pb = x.getBoundingClientRect(), t = x.querySelector(".lg-tab"), tb = t ? t.getBoundingClientRect() : null;
      return { head: [...x.querySelectorAll("thead th")].map((h) => h.firstChild.textContent), scale: x.querySelector(".lg-tbh small")?.textContent || "",
        firstWait: x.querySelector("tbody tr .lg-twait")?.textContent || "", rows: [...x.querySelectorAll("tbody tr")].map((r) => ({ eq: r.dataset.lgEq, long: r.classList.contains("is-long"),
        up: r.textContent.includes("▲"), n: r.querySelector("[data-lg-batch]")?.textContent || "" })), inside: !!tb && tb.bottom <= pb.bottom + 1 && tb.right <= pb.right + 1,
        scroll: t ? t.scrollHeight > t.clientHeight + 1 : false, name: x.querySelector(".lg-tname b")?.textContent || "",
        lead: x.querySelector(".lg-thead")?.textContent || "", nameSize: parseFloat(getComputedStyle(x.querySelector(".lg-tname b") || x).fontSize),
        spare: t ? (pb.bottom - t.querySelector("table").getBoundingClientRect().bottom) / pb.height : 1 };
    });
    check(`${tag} 13. 表の列は 工程・開始・終了・作業・待ち・時間の内訳（帯の尺を見出しに書く）`, JSON.stringify(tab.head) === JSON.stringify(["工程", "開始", "終了", "作業", "待ち", "時間の内訳"]) && tab.scale.includes("最も長い行"), [tab.head, tab.scale]);
    check(`${tag} 13. 最初の工程の待ちは空けず「–」`, tab.firstWait === "–", tab.firstWait);
    check(`${tag} 13. 表の頭に、どのロットの表か（キーの組を本文より大きく・LT）`, tab.lead.includes(tl.parts.join(" ")) && /LT/.test(tab.lead) && tab.nameSize >= 15, [tab.lead, tab.nameSize]);
    check(`${tag} 13. 表の下が大きく空かない（行の余白をパネルの空きに合わせる。空き ${Math.round(tab.spare * 100)}%）`, tab.spare < 0.3, tab.spare);
    const want = tl.steps.map((s) => a2.equips[s[2]].name).sort((x, y) => lanes.indexOf(x) - lanes.indexOf(y));
    check(`${tag} 13. 行は選んだロットの工程で、ガントのレーンと同じ順`, JSON.stringify(tab.rows.map((r) => r.eq)) === JSON.stringify(want) && tab.name.includes(tl.parts[0]), [tab.rows.map((r) => r.eq), want, tab.name]);
    // 待ち: 作業開始の順に、それまでの最も遅い作業終了から（答えの工程ごとの平均の待ちと比べる）
    let reach = null; const longEq = new Set();
    [...tl.steps].sort((x, y) => Date.parse(x[0]) - Date.parse(y[0])).forEach((s) => {
      const w = reach == null ? null : Math.max(0, (Date.parse(s[0]) - reach) / 60000), avg = a2.equips[s[2]].wait;
      if (w != null && avg != null && w > avg + 0.5) longEq.add(a2.equips[s[2]].name);
      if (s[1]) reach = Math.max(reach ?? -Infinity, Date.parse(s[1]));
    });
    check(`${tag} 13. 待ちが工程の平均より長い行だけ ▲ と注意の色（色だけにしない）`, tab.rows.every((r) => r.long === longEq.has(r.eq) && r.up === longEq.has(r.eq)), [tab.rows, [...longEq]]);
    const bs = tl.steps.filter((s) => batchOf(s) > 1), brow = tab.rows.find((r) => r.n);
    check(`${tag} 13. 1 回の作業に何ロット入った行は ×n`, bs.length > 0 && tab.rows.filter((r) => r.n).length === bs.length && brow && brow.n === `×${batchOf(bs[0])}`, [tab.rows, bs.length]);
    check(`${tag} 13. 表がパネルの中で、${tab.rows.length} 行を送らずに見せる（表の中のスクロールが無い）`, tab.inside && !tab.scroll, tab);
    const bars = await p.$$eval(`${P("steps")} tbody tr`, (rs) => rs.map((r) => [r.querySelector(".lg-tw")?.getBoundingClientRect().width || 0, r.querySelector(".lg-tk")?.getBoundingClientRect().width || 0]));
    const ratioNg = tab.rows.filter((r, i) => { const s = tl.steps.find((x) => a2.equips[x[2]].name === r.eq); return s && s[1] && bars[i][1] < 1; });
    check(`${tag} 13. 行ごとに待ちと作業の長さの帯（時間の内訳）がある`, bars.length === tab.rows.length && !ratioNg.length && bars.some((b) => b[0] > 4), [bars, ratioNg]);
    await p.click(`${P("steps")} [data-lg-batch]`); await sleep(500);
    const got13 = await picks(p, "lot"), still = await p.$eval(P("steps"), (x) => x.querySelector(".lg-tname b")?.textContent || "");
    check(`${tag} 13. ×n を押すと、ガントでその作業の全ロットが浮く（表は同じロットのまま）`, got13.length === batchOf(bs[0]) && got13.includes(tl.key) && still === tab.name, [got13.length, batchOf(bs[0]), still]);
    // 何本も選んだとき: 表の頭に選んだロットの札（表のロットに印）。押すと表のロットを替え、選んだ組はそのまま
    const fo = await p.$$eval(`${P("steps")} .lg-thead [data-lg-focus]`, (xs) => xs.map((x) => [x.dataset.lgFocus, x.classList.contains("is-on")]));
    check(`${tag} 13. 何本も選んだとき、表の頭にその札（表のロットに印）`, fo.length === got13.length && fo.filter((x) => x[1]).length === 1 && fo.find((x) => x[1])[0] === tl.key, fo);
    // 表の頭の札（表のロットを替える）は、下の段の札（選びを 1 本に絞る）と働きが違うので形も違う
    const look = await p.evaluate((ps) => [ps.map((s) => document.querySelector(s)).map((b) => b && [b.className.split(" ")[0], getComputedStyle(b).borderTopStyle, getComputedStyle(b).backgroundColor])], [`${P("steps")} .lg-thead [data-lg-focus]`, `${P("lot")} [data-lg-one]`]);
    const [ta, ft] = look[0];
    check(`${tag} 13. 表の頭の札は、下の段の札と形が違う（働きが違う）`, ta && ft && ta[0] !== ft[0] && (ta[1] !== ft[1] || ta[2] !== ft[2]), look);
    const other13 = (fo.find((x) => !x[1]) || [])[0];
    if (other13) await p.click(`${P("steps")} [data-lg-focus="${other13}"]`); await sleep(500);
    const after13 = await p.$eval(P("steps"), (x) => x.querySelector(".lg-tname b")?.textContent || ""), got13b = await picks(p, "lot");
    const ol = a2.lots.find((l) => l.key === other13);
    check(`${tag} 13. 札を押すと表のロットが替わり、選んだ組はそのまま`, ol && after13 === ol.parts.join(" ") && got13b.length === got13.length, [after13, ol && ol.parts, got13b.length]);
    await p.keyboard.press("Escape"); await sleep(400);
    check(`${tag} 13. 外すと表も一言に戻る`, (await tabText()) === empty, await tabText());
    await p.close();
  }
  check("8. 頁の誤りが無い", !errors.length, errors.slice(0, 5));
} finally {
  await app.close();
}
console.log(fails.length ? `\nNG ${fails.length} 件` : "\n全部合いました");
process.exit(fails.length ? 1 : 0);
