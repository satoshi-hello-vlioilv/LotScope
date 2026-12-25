// 評価関数（開発用。版 3.174.0。採点 2026-12-lotcolor の U）: ロットの流れの色分けを、パネルの上（下の段の「色 ▾」）で替える仕組みを本物の画面で確かめる。
// 利用者の要望（2026-12-14 #26）: 「設備ごとロットをまとめたイメージです。ロット番号以外で配色出来る仕組みが欲しいです」。
// 替えた色はこの PC の見え方（dashboard.js の lcolor。tpa.dash.v1）で、組みの色が替わったら忘れる。答えは画面の作りを使わずに、答え（d.lots）から独立に数える。
//   0. 場面: ロットの流れのパネル（キーは 鋳造番号・ロット番号）と工程表のパネル（LOT_LAYOUT と同じ組み）
//   1. 色の凡例はいつも出す（決まった色分け〈最初のキーごと〉でも。前は列の値のときだけ）。下の段は 2 段（上: 探す欄・色 ▾・色の凡例／下: 記号の凡例）
//   2. LT の長さの区分（DashOps.ltBins）: 境は仕上がったロット（state done）だけの 3 等分。作業中は「作業中」・終わりの分からないロットは「LT 不明」
//      （作業中の LT は「いままで」なので、短いに紛れない）。作り物の答えで、境と区分を独立に数えて突き合わせる
//   3. 「色 ▾」を押すと色分けの面（キーと工程・ロットの状態・列の値〈値の種類が 60 まで・日時とキーの列を除く〉・式で区分の列を作る口）。
//      開いている間は札が開いた形（aria-expanded）・面は画面の内・Esc で閉じる・項目の名は 1 行・左の段は中身の高さ（作った後の自分の確かめで見た崩れ）・
//      札の上に開く（作った後の採点: 1728 では下に開いて下のパネルに被さり、1536・1280 では上に開いた）
//   4. 面で LT の長さを選ぶ: 棒の色が区分の色・凡例が区分（短い〜長い・作業中）・札に「LT の長さ」と替えた印（is-over の青い地と「この PC」の字。作った後の採点の減点 color_only）・窓に尋ね直さない（@ の色）
//   5. 列の値（合金）を選ぶ: 窓に尋ね直し、凡例が答えの合金の値・棒の色が値ごとに 1 色
//   6. 覚え: 頁を読み直しても残る。面の「⟲ 組んだ色に戻す」で覚えを消し、組みの色に戻る
//   7. 組みの色が替わると、覚えた色は忘れる（組む所で当てた色が勝つ）
//   8. 組む所を開くと、色分けの行はパネルで替えた色で、「組みは …」の一言がある
//   9. 下の段が 1 段ずつに収まり（上の段が折れない・はみ出さない）、「色 ▾」の 4 辺が下の段の内・色の凡例の最初の 1 つと記号の凡例が見える（1280 でも）
//  9c. 狭いパネルで何本も選ぶと、上の段は「色 ▾」の名・色の凡例の字を詰め、選んだロットの札の × を切らない・9d. 選びを外すと、選ぶ前と同じ形に戻る
//  10. 頁の誤りが無い
//   node program/tools/ui-eval-lotcolor.mjs [1728x1152,1536x864,1280x720]
import { launch, sleep, waitDash } from "./ui-harness.mjs";

process.env.TPA_UI_FLOW = "1";   // 場面は工程を流れるロットを足した形（tests/ui_window_scene.py の add_work_flow）

const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${String(JSON.stringify(got)).slice(0, 900)}`}`); if (!ok) fails.push(name); };
const VIEWS = (process.argv[2] || "1728x1152,1536x864,1280x720").split(",").map((v) => { const [w, h] = v.split("x").map(Number); return { width: w, height: h }; });
const PANEL = { id: "lot", x: 0, y: 0, w: 12, h: 5, title: "", visual: "lotgantt", source: "work", period: { column: "@workday", kind: "days", n: 3 }, ops: { keys: ["鋳造番号", "ロット番号"] }, body: { rows: [], cols: [], measures: [{ agg: "lots" }] } };
const LAYOUT = { rows: 8, panels: [PANEL, { ...PANEL, id: "steps", y: 5, h: 3, ops: { ...PANEL.ops, view: "steps" } }] };
const P = '#dashGrid .db-p[data-id="lot"]';
const settle = async (p) => { await sleep(300); await waitDash(p); await sleep(600); };
// 色の字を #rrggbb にそろえる（#… はそのまま小文字に。rgb(…) は 3 つの数から）
const hex = (c) => { if (/^#[0-9a-f]{6}$/i.test(String(c).trim())) return String(c).trim().toLowerCase(); const m = String(c).match(/\d+/g); return m ? `#${m.slice(0, 3).map((x) => (+x).toString(16).padStart(2, "0")).join("")}` : String(c).toLowerCase(); };

/** 下の段と図の形: 札・凡例・記号・段の箱・ロットごとの棒の色 */
const look = (p) => p.evaluate((P) => {
  const el = document.querySelector(P), foot = el && el.querySelector(".og-foot"), keys = el && el.querySelector(".lg-keyrow");
  if (!foot) return null;
  const rect = (e) => { const r = e.getBoundingClientRect(); return { l: r.left, r: r.right, t: r.top, b: r.bottom }; };
  const btn = foot.querySelector("[data-lc-open]"), leg = foot.querySelector(".lg-cleg");
  const legs = leg ? [...leg.children].filter((x) => !x.hidden && x.querySelector("i")).map((x) => ({ t: x.textContent.trim(), c: x.querySelector("i").style.background })) : [];
  const keyItems = keys ? [...keys.querySelectorAll(".og-key > span")].filter((x) => !x.hidden).map((x) => x.textContent.trim()) : [];
  const bars = {};
  // ロットの色は待ちの糸の色（工程ごとの色分けのほかは、糸がロットの色そのもの。まとめた棒は何本ものロットの色なので使わない）
  el.querySelectorAll(".lg-lot[data-lg-lot]").forEach((g) => { const b = g.querySelector(".lg-str"); if (b) bars[g.dataset.lgLot] = b.getAttribute("stroke"); });
  const spill = (x) => x.scrollWidth > x.clientWidth + 1;
  return { btn: btn ? { ...rect(btn), text: btn.textContent.trim(), over: btn.classList.contains("is-over"), open: btn.getAttribute("aria-expanded") === "true" } : null,
    legs, legMore: leg && leg.querySelector(".lgc-more:not([hidden])") ? leg.querySelector(".lgc-more").textContent.trim() : "",
    keyItems, foot: rect(foot), footSpill: spill(foot), keys: keys ? rect(keys) : null, keySpill: keys ? spill(keys) : null, panel: rect(el), bars,
    hint: (el.querySelector(".lg-hint") || {}).hidden };
}, P);
const pop = (p) => p.evaluate(() => { const o = document.querySelector(".lgc-pop"); if (!o) return null; const r = o.getBoundingClientRect();
  return { l: r.left, r: r.right, t: r.top, b: r.bottom, picks: [...o.querySelectorAll("[data-lc-pick]")].map((b) => b.dataset.lcPick), text: o.textContent,
    back: !!o.querySelector(".lgc-back"), calc: !!o.querySelector("[data-lc-calc]"),
    // 名が折れた項目（添え字を除く名の字が 2 行以上の高さに出る）・左の列の段の間の空き（右の列が長くても引き伸ばされない）
    broken: [...o.querySelectorAll(".lgc-it > span")].filter((s) => { const r = document.createRange(); r.selectNodeContents(s.firstChild);
      return new Set([...r.getClientRects()].map((x) => Math.round(x.top))).size > 1; }).map((s) => s.textContent),
    // 「キーと工程」の最後の項目の下の端から「ロットの状態」の見出しの上の端まで（px）
    gap: (() => { const k = o.querySelector(".lgc-sk"), h = o.querySelector(".lgc-ss .lgc-h"), it = k && [...k.querySelectorAll(".lgc-it")].pop();
      return h && it ? Math.round(h.getBoundingClientRect().top - it.getBoundingClientRect().bottom) : -1; })() }; });
const openPop = async (p) => {
  if (!(await pop(p))) await p.click(`${P} [data-lc-open]`);
  await p.waitForSelector(".lgc-pop");
  await p.waitForFunction(() => !/読んでいます/.test(document.querySelector(".lgc-pop")?.textContent || ""), null, { timeout: 15000 });
};
const pick = async (p, v) => { await openPop(p); await p.click(`.lgc-pop [data-lc-pick="${v}"]`); await settle(p); };
const ans = (p) => p.evaluate(() => Dashboard._state().answers.lot);
const stored = (p) => p.evaluate(() => { const m = TPA.local.get("tpa.dash.v1", {}); return Object.values(m.lcolor || {}).map((x) => x.lot || null).find(Boolean) || null; });

const app = await launch();
const errs = [];
try {
  // 2. LT の長さの区分（作り物の答え。頁 1 つで足りる）
  {
    const p = await app.newPage("light", VIEWS[0], { screen: "dash" });
    p.on("pageerror", (e) => errs.push(`bins: ${e.message}`));
    const done = [60, 120, 180, 240, 300, 360, 420, 480, 540].map((m, i) => ({ key: `d${i}`, state: "done", lead: m }));
    const lots = [...done, { key: "r0", state: "run", lead: 30 }, { key: "r1", state: "run", lead: 9000 }, { key: "o0", state: "open", lead: null }, { key: "o1", state: "open", lead: 200 }];
    const got = await p.evaluate((lots) => { const b = window.DashOps.ltBins({ lots }); return { names: b.names, cuts: b.cuts, of: Object.fromEntries(lots.map((l) => [l.key, b.of(l)])) }; }, lots);
    // 独立の答え: 仕上がった 9 本の LT を並べ、1/3・2/3 の所（床の添え字）が境
    const xs = done.map((l) => l.lead).sort((a, b) => a - b), t1 = xs[Math.floor(xs.length / 3)], t2 = xs[Math.floor(xs.length * 2 / 3)];
    const want = (l) => (l.state === "run" ? 3 : l.state !== "done" || l.lead == null ? 4 : l.lead < t1 ? 0 : l.lead < t2 ? 1 : 2);
    check("2a 境は仕上がったロットだけの 3 等分（作業中の長い LT・終わりの分からないロットで動かない）", got.cuts[0] === t1 && got.cuts[1] === t2, { got: got.cuts, want: [t1, t2] });
    check("2b 区分: 作業中は LT の長さによらず「作業中」・終わりの分からないロットは「LT 不明」・ほかは境で 短い／ふつう／長い",
      lots.every((l) => got.of[l.key] === got.names[want(l)]), got.of);
    check("2c 区分の名に境の時間を書く（短い 〜x・ふつう x〜y・長い y〜）", /^短い 〜/.test(got.names[0]) && /^ふつう .+〜.+/.test(got.names[1]) && /^長い .+〜$/.test(got.names[2]), got.names);
    await p.close();
  }
  for (const view of VIEWS) {
    const tag = `${view.width}`;
    const p = await app.newPage("light", view, { screen: "dash" });
    p.on("pageerror", (e) => errs.push(`${tag}: ${e.message}`));
    try {
      await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT); await settle(p);
      // 1. 決まった色分け（最初のキーごと）でも色の凡例がある・2 段
      let g = await look(p);
      check(`${tag} 1a 決まった色分けでも色の凡例を出す（鋳造番号を 2 色で交互）・札は「色 鋳造番号ごと」`, !!g && g.legs.length >= 1 && /鋳造番号/.test(g.legs[0].t) && /鋳造番号ごと/.test(g.btn.text) && !g.btn.over && !/この PC/.test(g.btn.text), g);
      check(`${tag} 1b 下の段は 2 段（記号の凡例は上の段の下）`, !!g && !!g.keys && g.keys.t >= g.foot.b - 1 && g.keyItems.some((t) => /工程の作業/.test(t)), g && { foot: g.foot, keys: g.keys, k: g.keyItems });
      // 3. 色分けの面
      await openPop(p);
      let o = await pop(p);
      g = await look(p);
      const cols = (o && o.picks.filter((v) => v && !v.startsWith("@"))) || [];
      check(`${tag} 3a 面に キーと工程（鋳造番号ごと・ロットごと・工程ごと）・ロットの状態（LT の長さ）・列の値・式で作る口`, !!o && ["", "@lot", "@step", "@lt"].every((v) => o.picks.includes(v))
        && cols.includes("合金") && o.calc && /LT の長さ\s*短い・ふつう・長い・途中/.test(o.text), o && { picks: o.picks });
      check(`${tag} 3e 面の項目の名は 1 行（区分は添え字）・左の「キーと工程」の段は中身の高さ（右の列が長くても空きが出ない）`, !!o && !o.broken.length && o.gap >= 0 && o.gap <= 24, o && { broken: o.broken, gap: o.gap });
      check(`${tag} 3b 列の値にキーの列と日時の列を出さない`, !cols.some((c) => /鋳造番号|ロット番号|年月日|日時|時刻/.test(c)), cols);
      check(`${tag} 3c 開いている間は札が開いた形・面は画面の内で、札の上に開く（大きさによらず同じ向き・下のパネルに被さらない）`, !!g && g.btn.open && o.l >= 0 && o.r <= view.width && o.t >= 0 && o.b <= view.height && o.b <= g.btn.t, { btn: g && g.btn, o });
      await p.keyboard.press("Escape"); await sleep(250);
      g = await look(p);
      check(`${tag} 3d Esc で面が閉じ、札の開いた形も外れる`, !(await pop(p)) && !!g && !g.btn.open, g && g.btn);
      // 4. LT の長さ
      const n0 = await p.evaluate(() => Dashboard._state().answers.lot && Dashboard._state().answers.lot.lots.length);
      await pick(p, "@lt");
      g = await look(p);
      const d = await ans(p);
      const bins = await p.evaluate((d) => { const b = window.DashOps.ltBins(d); return { of: Object.fromEntries(d.lots.map((l) => [l.key, b.of(l)])), color: Object.fromEntries([...b.color]) }; }, d);
      const wrong = Object.entries(g.bars).filter(([k, c]) => hex(c) !== bins.color[bins.of[k]]);
      check(`${tag} 4a LT の長さ: 棒の色が区分の色（描いたロット全部）`, Object.keys(g.bars).length > 0 && !wrong.length, wrong.slice(0, 5));
      const wantLegs = [...new Set(d.lots.map((l) => bins.of[l.key]))];
      check(`${tag} 4b 凡例が答えにある区分（短い・ふつう・長い・途中…）で、色が区分の色`, g.legs.length + (g.legMore ? +g.legMore.replace(/\D/g, "") : 0) === wantLegs.length
        && g.legs.every((x) => wantLegs.includes(x.t) && hex(x.c) === bins.color[x.t]), { legs: g.legs, wantLegs });
      check(`${tag} 4c 札に「LT の長さ」と替えた印（青い地と「この PC」の字。色だけにしない）・窓に尋ね直さない（ロットの数が同じ）・この PC に覚える`, /LT の長さ/.test(g.btn.text) && g.btn.over && /この PC/.test(g.btn.text) && d.lots.length === n0
        && (await stored(p)) && (await stored(p)).color === "@lt", { btn: g.btn, n: [n0, d.lots.length], st: await stored(p) });
      // 5. 列の値（合金）
      await pick(p, "合金");
      g = await look(p);
      const d2 = await ans(p);
      const alloy = (l) => (l.steps.find((s) => s[4]) || [])[4] || "";
      const vals = [...new Set(d2.lots.map(alloy))];
      const byVal = {};
      d2.lots.forEach((l) => { if (g.bars[l.key]) (byVal[alloy(l)] = byVal[alloy(l)] || new Set()).add(hex(g.bars[l.key])); });
      check(`${tag} 5a 合金: 窓が色の列の値を返し、凡例が答えの合金の値`, vals.length > 1 && vals.some((v) => v) && g.legs.every((x) => vals.includes(x.t === "（空欄）" ? "" : x.t)) && /合金/.test(g.btn.text), { vals, legs: g.legs });
      check(`${tag} 5b 棒の色は合金の値ごとに 1 色・値が違えば色も違う（8 つまで）`, Object.values(byVal).every((s) => s.size === 1)
        && new Set(Object.values(byVal).map((s) => [...s][0])).size === Math.min(8, Object.keys(byVal).length), Object.fromEntries(Object.entries(byVal).map(([k, s]) => [k, [...s]])));
      // 9. 1 段ずつに収まる（列の値の形。凡例がいちばん長い）
      const fit = (g) => !!g && !g.footSpill && !g.keySpill && g.foot.b - g.foot.t <= 26 && g.btn.l >= g.foot.l && g.btn.r <= g.foot.r && g.btn.t >= g.foot.t - 1 && g.btn.b <= g.foot.b + 1
        && g.legs.length >= 1 && g.keyItems.length >= 2 && g.keys.b <= g.panel.b;
      check(`${tag} 9a 列の値の形: 上の段が 1 段で収まり、札の 4 辺が段の内・色の凡例と記号の凡例が見える`, fit(g), g);
      // 6. 読み直しても残る・戻す
      await p.reload(); await waitDash(p); await settle(p);
      await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT); await settle(p);
      g = await look(p);
      check(`${tag} 6a 読み直しても替えた色（合金）が残る`, !!g && /合金/.test(g.btn.text) && g.btn.over, g && g.btn);
      await openPop(p);
      o = await pop(p);
      check(`${tag} 6b 替えている間は面に「⟲ 組んだ色（鋳造番号ごと）に戻す」`, !!o && o.back && /組んだ色（鋳造番号ごと）に戻す/.test(o.text), o && o.text.slice(0, 80));
      await p.click(".lgc-pop .lgc-back"); await settle(p);
      g = await look(p);
      check(`${tag} 6c 戻すと覚えを消し、組みの色（鋳造番号ごと）に戻る`, !!g && /鋳造番号ごと/.test(g.btn.text) && !g.btn.over && !(await stored(p)), { btn: g && g.btn, st: await stored(p) });
      // 7. 組みの色が替わると忘れる
      await pick(p, "@lt");
      await p.evaluate((l) => Dashboard._setLayout(l), { ...LAYOUT, panels: [{ ...PANEL, ops: { ...PANEL.ops, color: "@step" } }, LAYOUT.panels[1]] }); await settle(p);
      g = await look(p);
      check(`${tag} 7 組みの色（工程ごと）が替わると、覚えた色（LT の長さ）を使わない`, !!g && /工程ごと/.test(g.btn.text) && !g.btn.over, g && g.btn);
      // 9b. LT の長さの形でも収まる
      await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT); await settle(p);
      await pick(p, "@lt");
      g = await look(p);
      check(`${tag} 9b LT の長さの形: 上の段が 1 段で収まり、札の 4 辺が段の内・色の凡例と記号の凡例が見える`, fit(g), g);
      // 9c. 狭いパネル（右に工程表）でまとめた棒を押して何本も選ぶ: 上の段は「色 ▾」の名・色の凡例の字を詰めて、選んだロットの札の × を切らない。
      //     選びを外すと、詰めた名と字が戻る（詰めた印が残らない。作った後の確かめで ui-eval-lotflow-ux の 10 が落ちた形）
      const nw = view.width >= 1600 ? 4 : 6;
      await p.evaluate((a) => Dashboard._setLayout({ rows: 8, panels: [{ ...a.P, w: a.nw }, { ...a.P, id: "steps", x: a.nw, w: 12 - a.nw, ops: { ...a.P.ops, view: "steps" } }] }), { P: PANEL, nw }); await settle(p);
      // 選ぶ前の段の形（幅に合わせて初めから短い字のこともある）。外した後は、これと同じに戻る
      const seen = () => p.evaluate((P) => { const f = document.querySelector(P).querySelector(".og-foot"), w = (q) => { const e = f.querySelector(q); return e ? Math.round(e.getBoundingClientRect().width) : 0; };
        return [w(".lgc-btn"), w(".lg-cleg"), w(".lg-find"), w(".lg-shown")].join(); }, P);
      const was = await seen();
      const bat = (await p.$$(`${P} .lg-bead[data-lg-at]`)).pop();
      if (bat) { await bat.click(); await sleep(600); }
      const n1 = await p.evaluate((P) => {
        const foot = document.querySelector(P).querySelector(".og-foot"), pill = foot.querySelector(".lg-pick.is-set"), x = pill && pill.querySelector("[data-lg-unpick]");
        const inside = (e, o) => { const r = e.getBoundingClientRect(), q = o.getBoundingClientRect(); return r.width > 0 && r.left >= q.left - 0.5 && r.right <= q.right + 0.5; };
        return { set: !!pill, x: !!x && inside(x, pill) && pill.scrollWidth <= pill.clientWidth + 1, row: foot.scrollWidth <= foot.clientWidth + 1,
          short: !!foot.querySelector(".lgc-btn.is-short, .lg-cleg.is-short") };
      }, P);
      check(`${tag} 9c 狭いパネルで何本も選ぶと、「色 ▾」の名か色の凡例の字を詰め、選んだロットの札の × が切れない`, !!bat && n1.set && n1.x && n1.row && n1.short, n1);
      await p.keyboard.press("Escape"); await sleep(500);
      const n2 = await p.evaluate((P) => { const foot = document.querySelector(P).querySelector(".og-foot"), b = foot.querySelector(".lgc-btn b");
        const leg = foot.querySelector(".lg-cleg");
        return { set: !!foot.querySelector(".lg-pick.is-set"), name: !!b && b.getBoundingClientRect().width > 0,
          leg: !!leg && !leg.hidden && leg.getBoundingClientRect().width > 0 }; }, P);
      Object.assign(n2, { was, now: await seen() });
      check(`${tag} 9d 選びを外すと、詰めた「色 ▾」の名と色の凡例の字が戻る（隠した凡例も戻る）`, !n2.set && n2.now === n2.was && n2.name && n2.leg, n2);
      await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT); await settle(p);   // 8 は元の組み（全幅）で見る
      // 8. 組む所の色分けの行
      await p.evaluate(() => { const b = document.querySelector("[data-db-editmode]"); if (b) b.click(); }); await sleep(400);
      await p.click(`${P} [data-db-edit]`); await p.waitForSelector("#deFields .pv-f"); await sleep(500);
      const ed = await p.evaluate(() => { const s = document.querySelector("#dbEditor [data-de-ocolor]"), row = s && s.closest(".de-row, label, div");
        return s ? { v: s.value, text: row ? row.parentElement.textContent : "" } : null; });
      check(`${tag} 8 組む所の色分けはパネルで替えた色（@lt）で、「組みは「鋳造番号ごと」」の一言`, !!ed && ed.v === "@lt" && /組みは「鋳造番号ごと」/.test(ed.text), ed);
      await p.keyboard.press("Escape");
    } catch (e) {
      check(`${tag} 途中で止まった`, false, String((e && e.stack) || e));
    }
    await p.close();
  }
} finally {
  await app.close();
}
check("10 頁の誤りが無い", !errs.length, errs);
console.log(fails.length ? `\n${fails.length} 件が合いません` : "\n全部合いました");
process.exit(fails.length ? 1 : 0);
