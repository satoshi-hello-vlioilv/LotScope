// 評価関数（開発用。版 3.160.0。採点 2026-12-lotdetail の U）: ロットの流れで、押したロットの実績を時系列に並べた工程表（図の下の引き出し）・図の糸の長い待ちの ▲・右の欄の日量を、本物の画面で確かめる。
// 利用者の要望（2026-12-14）: 「ロットごとの流れについて、クリックしたときに実績を時系列に並べて滞留時間など 1 クリックで調べられるように」・
//   「設備ごとの平均待ち時間は右側に出ますが、対象期間の平均処理日量（…同時刻作業ロットはまとめて 1 ロットまたは 1 チャージとカウント）も表示したい」。
// 答えは画面の作りを使わずに、パネルの答え（Dashboard._state().answers）から独立に数える（待ち・▲・日量の字）。日量の数そのもの（処理・稼働直・換算稼働日）は
// 窓の試験（lotflow_cases.json の through）が見る。
//   0. 場面: ロットの流れのパネルだけのボードと、工程表のパネルもあるボード
//   1. 右の欄に「日量」の見出しと、どの工程にも日量の字（工程の設備の日量の和。無ければ –。100 以上は整数・ほかは小数 1 桁）。
//      工程の軸（設備グループ「工程別」で 1 つのレーンに何台もの設備）でも、レーンの日量が設備の日量の和
//   2. 1 回押すと、図の下に引き出しが出て、押したロットの全工程の行（工程の流れの順）。頭に長い待ちの工程の数。開始の字・待ち（独立に数えた分）・▲（工程の平均より長い待ち）が答えと同じ
//   3. 図の糸の ▲: 選んだロットで、糸を描いた工程のうち長い待ちの工程にだけ見え、ほかのロットの ▲ は見えない
//   4. 引き出しを出しても、図の最後のレーンと下の段の間が押す前より空かず（＋10px まで。レーンの高さは整数の px で、割り切れない余りが下に残る。直さないと 45px 以上空く）、引き出しはパネルの下の端を越えず、表に入らない行があるときだけ「▼ あと n 工程」（隠れた行に ▲ があれば「・▲ m」も。押すと最後の行まで送り、印が消える）、表の下の空きは工程のいちばん多いロットとの行の差の分だけ（上限で送るときを除く）
//   5. 押した直後に、指の下のほかのロットが浮かない（has-hot が無い）
//   6. Esc で引き出しが閉じ、図が元の高さに戻る
//   7. 工程表のパネルがあるボードでは、ロットの流れのパネルに引き出しを出さず（同じ表を 2 つ並べない）、工程表のパネルに同じロットの行が出る
//   8. 目盛りの下のキーの札が、同じ段で重ならず詰まらない（4px 以上空く。右へずらして同じ段に置くときも）
//   9. 頁の誤りが無い
//  11. 棒の右の外に置いた ×n の字は、ほかの棒と「いま」の線から 6px 以上離れる（工程表のパネルと並ぶ低いパネルで）
//  10. 引き出しを出したまま、ほかのロットを押すと: 図を作り直さず（同じ要素）、引き出しの高さは同じ（工程のいちばん多いロットの入る高さ）、行と図の ▲ がそのロットに替わる
//   node program/tools/ui-eval-lotdetail.mjs [1728x1152,1536x864,1280x720]
import { launch, sleep, waitDash } from "./ui-harness.mjs";

process.env.TPA_UI_FLOW = "1";
const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${String(JSON.stringify(got)).slice(0, 900)}`}`); if (!ok) fails.push(name); };
const VIEWS = (process.argv[2] || "1728x1152,1536x864,1280x720").split(",").map((v) => { const [w, h] = v.split("x").map(Number); return { width: w, height: h }; });
const KEYS = ["鋳造番号", "ロット番号"];
const panel = (id, ops, y, h) => ({ id, x: 0, y, w: 12, h, title: "", visual: "lotgantt", source: "work", period: { column: "@workday", kind: "days", n: 3 },
  ops: { keys: KEYS, ...ops }, body: { rows: [], cols: [], measures: [{ agg: "lots" }] } });
const SOLO = { rows: 8, panels: [panel("lot", {}, 0, 8)] };
const PROC = { rows: 8, panels: [panel("lot", { lane: "egroup", laneSet: "工程別" }, 0, 8)] };
const WITH = { rows: 8, panels: [panel("lot", {}, 0, 5), panel("steps", { view: "steps" }, 5, 3)] };
const P = (id) => `#dashGrid .db-p[data-id="${id}"]`;
const settle = async (p) => { await sleep(300); await waitDash(p); await sleep(600); };
const setLayout = async (p, l) => { await p.evaluate((x) => Dashboard._setLayout(x), l); await settle(p); };

/** 答え: 押したロットの工程（流れの順）・待ち（分）・長い待ち・開始の字と、設備の日量（パネルの答えから独立に数える） */
const truth = (p, id, key) => p.evaluate(([id, key]) => {
  const d = Dashboard._state().answers[id], ms = (s) => Date.parse(String(s).replace(" ", "T"));
  const l = key && d.lots.find((x) => x.key === key), eq = (i) => d.equips[i] || {};
  const pd = (x) => (x == null ? "–" : x >= 100 ? String(Math.round(x)) : x.toFixed(1));
  // 工程のレーン: 設備の答えの順（工程の名があればその名でまとめる）。日量はレーンの設備の和
  const lanePd = new Map();
  d.equips.forEach((e) => { const k = e.proc || e.name; const v = e.perDay; const o = lanePd.get(k) || { v: null, n: 0 }; if (v != null) { o.v = (o.v || 0) + v; o.n++; } lanePd.set(k, o); });
  const pdOf = Object.fromEntries([...lanePd].map(([k, o]) => [k, pd(o.v)])), multi = [...lanePd].filter(([, o]) => o.n > 1).map(([k]) => k);
  if (!l) return { pdOf, multi };
  const order = l.steps.map((s, k) => k).sort((i, j) => ms(l.steps[i][0]) - ms(l.steps[j][0]));
  const wait = {}; let reach = null;
  order.forEach((k) => { const s = l.steps[k]; if (reach != null) wait[k] = Math.max(0, (ms(s[0]) - reach) / 60000); if (s[1]) reach = Math.max(reach ?? -Infinity, ms(s[1])); });
  const long = Object.keys(wait).filter((k) => { const a = eq(l.steps[k][2]).wait; return a != null && wait[k] > a + 0.5; }).map(Number);
  const hm = (t) => { const x = new Date(t); return `${x.getHours()}:${String(x.getMinutes()).padStart(2, "0")}`; };
  return { pdOf, maxN: Math.max(...d.lots.map((x) => x.steps.length)), n: l.steps.length, long, names: l.steps.map((s) => eq(s[2]).name), starts: l.steps.map((s) => hm(ms(s[0]))), waits: wait };
}, [id, key]);

/** 描いた形: 右の欄の日量・引き出し・糸の ▲・箱の中の置き場 */
const look = (p, id) => p.evaluate(([id]) => {
  const box = document.querySelector(`#dashGrid .db-p[data-id="${id}"] .db-pb`), svg = box && box.querySelector(".lg-svg");
  if (!svg) return null;
  const r = (e) => e && e.getBoundingClientRect(), det = box.querySelector(".lg-det"), foot = box.querySelector(".og-foot"), lanes = [...svg.querySelectorAll(".lg-lane")];
  const names = [...svg.querySelectorAll(".og-name")].map((x) => x.firstChild.textContent.trim());
  const pdHead = [...svg.querySelectorAll(".og-head")].some((x) => x.textContent.trim().startsWith("日量"));
  const pds = [...svg.querySelectorAll(".lg-pd")].map((x) => x.textContent.trim());
  const rows = det ? [...det.querySelectorAll("tbody tr")].map((tr) => ({ name: tr.querySelector("th").textContent.replace(/×\d+$/, "").trim(),
    start: tr.children[1].textContent.trim(), wait: tr.querySelector(".lg-twait").textContent.replace("▲", "").trim(), up: !!tr.querySelector(".lg-up") })) : null;
  const vis = (e) => getComputedStyle(e).display !== "none";
  const wm = [...svg.querySelectorAll(".lg-wm")].filter(vis).map((x) => ({ k: +x.dataset.lgK, pick: !!x.closest(".lg-lot.is-pick") }));
  const strK = [...svg.querySelectorAll(".lg-lot.is-pick .lg-str")].map((x) => +x.dataset.lgK);
  // キーの札（段ごとに x の順で、重なりが無いか）
  const heads = [...svg.querySelectorAll(".lg-head")].map((x) => { const b = x.getBBox(); return { y: Math.round(+x.getAttribute("y")), x: b.x, r: b.x + b.width, t: x.textContent }; });
  const rowsOf = new Map(); heads.forEach((h) => { if (!rowsOf.has(h.y)) rowsOf.set(h.y, []); rowsOf.get(h.y).push(h); });
  const headOverlap = [...rowsOf.values()].flatMap((hs) => hs.sort((a, b) => a.x - b.x).slice(1).map((h, i) => (h.x < hs[i].r + 4 ? `${hs[i].t}/${h.t}` : null))).filter(Boolean);
  const tab = det && det.querySelector(".lg-tab"), table = det && det.querySelector("table");
  const mo = det && det.querySelector(".lg-tmore"), tb = tab && r(tab).bottom;
  const hidRows = det ? [...det.querySelectorAll("tbody tr")].filter((tr) => r(tr).bottom > tb + 2) : [], below = det ? hidRows.length : null;
  const upBelow = hidRows.filter((tr) => tr.querySelector(".lg-up")).length;
  const more = det ? { below, upBelow, shown: !!mo && !mo.hidden && r(mo).height > 0, text: mo ? mo.textContent.trim() : "" } : null;
  const tsum = det ? (det.querySelector(".lg-tsum") || {}).textContent || "" : null;
  return { names, pdHead, pds, rows, tsum, more, detH: det ? r(det).height : null, wm, strK, headOverlap, headRows: rowsOf.size, hot: svg.classList.contains("has-hot") && !!svg.querySelector(".lg-lot.is-hot:not(.is-pick)"),
    svgH: r(svg).height, gap: r(foot).top - r(svg).bottom, detBottom: det ? r(det).bottom - r(box).bottom : null,
    tabSlack: det ? r(tab).bottom - r(table).bottom : null, tabScroll: tab ? tab.scrollHeight > tab.clientHeight + 1 : false };
}, [id]);

const app = await launch();
const errs = [];
try {
  for (const view of VIEWS) {
    const tag = `${view.width}`;
    const p = await app.newPage("light", view, { screen: "dash" });
    p.on("pageerror", (e) => errs.push(`${tag}: ${e.message}`));
    await setLayout(p, SOLO);
    // 0〜1. 押す前: 引き出しは無い・右の欄の日量
    const a0 = await look(p, "lot"), t0 = await truth(p, "lot", null);
    check(`${tag} 0. パネルだけのボードで、押す前は引き出しが無い`, a0 && a0.rows == null, a0 && a0.rows);
    check(`${tag} 1. 右の欄に「日量」の見出しと、どの工程にも日量の字`, a0 && a0.pdHead && a0.pds.length === a0.names.length && a0.pds.length > 0, a0 && { head: a0.pdHead, pds: a0.pds, names: a0.names });
    const want = a0 ? a0.names.map((n) => t0.pdOf[n]) : [];
    check(`${tag} 1. 日量の字が答え（工程の設備の日量の和）と同じ`, a0 && JSON.stringify(a0.pds) === JSON.stringify(want), a0 && { got: a0.pds, want });
    check(`${tag} 1. 日量の数がある工程がある（場面の設備は勤務体系があり、稼働直を数えられる）`, a0 && a0.pds.some((x) => x !== "–"), a0 && a0.pds);
    check(`${tag} 8. キーの札が同じ段で重ならない（4px 以上空く）`, a0 && !a0.headOverlap.length, a0 && a0.headOverlap);
    // 1. 工程の軸（1 つのレーンに何台もの設備）
    await setLayout(p, PROC);
    const ap = await look(p, "lot"), tp = await truth(p, "lot", null), wantP = ap ? ap.names.map((n) => tp.pdOf[n]) : [];
    check(`${tag} 1. 工程の軸に、何台もの設備の日量を足すレーンがある（場面の確かめ）`, ap && ap.names.some((n) => tp.multi.includes(n)), ap && { names: ap.names, multi: tp.multi });
    check(`${tag} 1. 工程の軸でも、日量の字が答え（レーンの設備の日量の和）と同じ`, ap && JSON.stringify(ap.pds) === JSON.stringify(wantP), ap && { got: ap.pds, want: wantP });
    await setLayout(p, SOLO);
    // 2. 1 回押す（作業の多いロット: 工程の数がいちばん多いロットの最初の棒）
    const key = await p.evaluate(([sel]) => {
      const svg = document.querySelector(`${sel} .lg-svg`), d = Dashboard._state().answers.lot, n = new Map(d.lots.map((l) => [l.key, l.steps.length]));
      const gs = [...svg.querySelectorAll(".lg-lot")].sort((a, b) => n.get(b.dataset.lgLot) - n.get(a.dataset.lgLot));
      return gs[0] && gs[0].dataset.lgLot;
    }, [P("lot")]);
    const bead = await p.$(`${P("lot")} .lg-lot[data-lg-lot="${key.replace(/["\\]/g, "\\$&")}"] .lg-bead`);
    const bb = await bead.boundingBox(), cx = bb.x + bb.width / 2, cy = bb.y + bb.height / 2;
    await p.mouse.click(cx, cy); await settle(p);
    // 描き直した図で、押した所（指は動いていない）にほかのロットが来たとき: そのロットに pointerover が届いても浮かせない
    await p.evaluate(([sel, cx, cy]) => {
      const b = document.querySelector(`${sel} .lg-lot:not(.is-pick) .lg-bead`);
      if (b) b.dispatchEvent(new PointerEvent("pointerover", { bubbles: true, clientX: cx, clientY: cy, pointerType: "mouse" }));
    }, [P("lot"), cx, cy]);
    await sleep(100);
    const a1 = await look(p, "lot"), t1 = await truth(p, "lot", key);
    check(`${tag} 2. 1 回押すと、図の下に引き出しが出て、全工程の行がある`, a1 && a1.rows && a1.rows.length === t1.n, a1 && { rows: a1.rows && a1.rows.length, n: t1.n });
    if (a1 && a1.rows) {
      const names = [...a1.rows.map((x) => x.name)].sort(), wantN = [...t1.names].sort();
      check(`${tag} 2. 行の工程が押したロットの工程と同じ`, JSON.stringify(names) === JSON.stringify(wantN), { names, wantN });
      const starts = new Set(t1.starts), badStart = a1.rows.filter((x) => ![...starts].some((s) => x.start.endsWith(s)));
      check(`${tag} 2. 開始の字が実績の作業開始（時:分）`, !badStart.length, badStart);
      const nUp = a1.rows.filter((x) => x.up).length;
      check(`${tag} 2. 表の ▲ の数が、独立に数えた長い待ちの数と同じ`, nUp === t1.long.length, { nUp, long: t1.long, waits: t1.waits });
      const nWait = a1.rows.filter((x) => x.wait !== "–" && x.wait !== "").length;
      check(`${tag} 2. 待ちの字は最初の工程のほか全部の行にある`, nWait === Object.keys(t1.waits).length, { nWait, waits: t1.waits });
    }
    // 3. 図の糸の ▲
    const wantWm = t1.long.filter((k) => a1.strK.includes(k)).sort((x, y) => x - y), gotWm = a1.wm.filter((x) => x.pick).map((x) => x.k).sort((x, y) => x - y);
    check(`${tag} 3. 図の ▲ は、選んだロットの糸を描いた長い待ちの工程にだけ見える`, JSON.stringify(gotWm) === JSON.stringify(wantWm) && wantWm.length > 0, { gotWm, wantWm });
    check(`${tag} 3. ほかのロットの ▲ は見えない`, a1.wm.every((x) => x.pick), a1.wm.filter((x) => !x.pick));
    // 4. 置き場
    check(`${tag} 4. 引き出しを出しても、図の最後のレーンと下の段の間が押す前より空かない`, a1.gap <= Math.max(a0.gap, 8) + 10, { gap: a1.gap, before: a0.gap });
    check(`${tag} 4. 引き出しがパネルの下の端を越えない`, a1.detBottom <= 1, { detBottom: a1.detBottom });
    check(`${tag} 4. 引き出しの表の下の空きは、工程のいちばん多いロットとの行の差の分だけ`, a1.tabScroll || a1.tabSlack <= (t1.maxN - t1.n) * 19 + 6, { tabSlack: a1.tabSlack, scroll: a1.tabScroll, n: t1.n, maxN: t1.maxN });
    const sumWant = t1.long.length ? `長い待ち ${t1.long.length} 工程` : "長い待ちなし";
    check(`${tag} 2. 引き出しの頭に、長い待ちの工程の数（下の段の札に無い事）`, a1.tsum && a1.tsum.startsWith(sumWant), { tsum: a1.tsum, want: sumWant });
    check(`${tag} 4. 表に入らない行があるときだけ「▼ あと n 工程」（n は隠れた行の数。隠れた行に ▲ があればその数も）`, a1.more && (a1.more.below ? a1.more.shown && a1.more.text === `▼ あと ${a1.more.below} 工程${a1.more.upBelow ? `・▲ ${a1.more.upBelow}` : ""}` : !a1.more.shown), a1.more);
    if (a1.more && a1.more.shown) {
      await p.click(`${P("lot")} .lg-tmore`); await sleep(400);
      const am = await look(p, "lot");
      check(`${tag} 4. 「▼ あと n 工程」を押すと表の最後の行まで見え、印が消える`, am && am.more.below === 0 && !am.more.shown, am && am.more);
    }
    check(`${tag} 5. 押した直後に、指の下のほかのロットが浮かない`, !a1.hot, a1.hot);
    check(`${tag} 8. 引き出しを出しても、キーの札が同じ段で重ならない（4px 以上空く）`, !a1.headOverlap.length, a1.headOverlap);
    // 10. 引き出しを出したまま、ほかのロットを押す: 図は作り直さず（同じ要素）、引き出しの高さは同じで、中身と ▲ がそのロットに替わる
    const key2 = await p.evaluate(([sel, key]) => {
      const svg = document.querySelector(`${sel} .lg-svg`), d = Dashboard._state().answers.lot, n = new Map(d.lots.map((l) => [l.key, l.steps.length]));
      window.__ldSvg = svg;
      const gs = [...svg.querySelectorAll(".lg-lot")].filter((g) => g.dataset.lgLot !== key && g.querySelector(".lg-bead")).sort((a, b) => n.get(a.dataset.lgLot) - n.get(b.dataset.lgLot));
      return gs[0] && gs[0].dataset.lgLot;
    }, [P("lot"), key]);
    await p.$eval(`${P("lot")} .lg-lot[data-lg-lot="${key2.replace(/["\\]/g, "\\$&")}"] .lg-bead`, (b) => b.dispatchEvent(new MouseEvent("click", { bubbles: true })));
    await sleep(400);
    const a4 = await look(p, "lot"), t4 = await truth(p, "lot", key2), same = await p.evaluate(() => !!window.__ldSvg && window.__ldSvg.isConnected);
    check(`${tag} 10. 引き出しを出したまま選び替えると、図を作り直さない`, same, same);
    check(`${tag} 10. 引き出しの高さはロットによらず同じ`, a4 && Math.abs(a4.detH - a1.detH) <= 1, a4 && { h: a4.detH, h0: a1.detH });
    check(`${tag} 10. 引き出しの行が選び替えたロットの全工程になる`, a4 && a4.rows && a4.rows.length === t4.n, a4 && { rows: a4.rows && a4.rows.length, n: t4.n });
    const wm4 = a4 ? a4.wm.filter((x) => x.pick).map((x) => x.k).sort((x, y) => x - y) : [], want4 = t4.long.filter((k) => a4.strK.includes(k)).sort((x, y) => x - y);
    check(`${tag} 10. 図の ▲ も選び替えたロットの長い待ちに替わる`, JSON.stringify(wm4) === JSON.stringify(want4) && a4.wm.every((x) => x.pick), { wm4, want4 });
    // 6. Esc で閉じる
    await p.keyboard.press("Escape"); await settle(p);
    const a2 = await look(p, "lot");
    check(`${tag} 6. Esc で引き出しが閉じ、図が元の高さに戻る`, a2 && a2.rows == null && Math.abs(a2.svgH - a0.svgH) <= 2, a2 && { rows: a2.rows, h: a2.svgH, h0: a0.svgH });
    // 7. 工程表のパネルのあるボード
    await setLayout(p, WITH);
    const bead2 = await p.$(`${P("lot")} .lg-lot[data-lg-lot="${key.replace(/["\\]/g, "\\$&")}"] .lg-bead`);
    await bead2.click(); await settle(p);
    const a3 = await look(p, "lot"), steps = await p.evaluate((sel) => document.querySelectorAll(`${sel} .lg-table tbody tr`).length, P("steps"));
    const tsum3 = await p.evaluate((sel) => (document.querySelector(`${sel} .lg-tsum`) || {}).textContent || "", P("steps"));
    check(`${tag} 7. 工程表のパネルの頭にも、引き出しと同じ長い待ちの要約`, tsum3.startsWith(sumWant), { tsum3, want: sumWant });
    check(`${tag} 7. 工程表のパネルがあると、ロットの流れのパネルに引き出しを出さない`, a3 && a3.rows == null, a3 && a3.rows);
    check(`${tag} 7. 工程表のパネルに同じロットの行が出る`, steps === t1.n, { steps, n: t1.n });
    // 11. 棒の右の外に置いた ×n の字は、ほかの棒と「いま」の線から 6px 以上離れる（どの大きさでも。押す前・押した後の両方の組みで見る）
    const nTouch = await p.evaluate((sel) => {
      const svg = document.querySelector(`${sel} .lg-svg`), R = (e) => e.getBoundingClientRect();
      const beads = [...svg.querySelectorAll(".lg-bead")].filter((b) => getComputedStyle(b).display !== "none").map(R), now = svg.querySelector(".og-now");
      const nx = now ? R(now).left : null;
      return [...svg.querySelectorAll(".lg-n.is-out:not(.is-halo)")].filter((t) => getComputedStyle(t).display !== "none").flatMap((t) => {
        const q = R(t), y0 = q.top + 3, y1 = q.bottom - 3;
        const hit = beads.some((b) => b.left < q.right + 6 && b.right > q.left && b.top < y1 && b.bottom > y0) || (nx != null && nx > q.left - 1 && nx < q.right + 6);
        return hit ? [t.textContent] : [];
      });
    }, P("lot"));
    check(`${tag} 11. 棒の右の外の ×n の字が、ほかの棒と「いま」の線から 6px 以上離れる`, !nTouch.length, nTouch);
    const wmWith = a3 ? a3.wm.filter((x) => x.pick).length : 0;
    check(`${tag} 7. 工程表のパネルがあっても、図の ▲ は出る（描き直さずに選びを替えたときも）`, wmWith === wantWm.length, { wmWith, want: wantWm.length });
    await p.close();
  }
} finally {
  await app.close();
}
check("9. 頁の誤りが無い", !errs.length, errs);
console.log(fails.length ? `\n${fails.length} 件が合いません` : "\n全部合いました");
process.exit(fails.length ? 1 : 0);
