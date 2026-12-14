// 評価関数（開発用。版 3.159.0。利用者の要望 2026-12-14「設備内の同時刻のロットをまとめて 1 設備 1 本にまとめて表示が出来るように」）:
// ダッシュボードの「ロットの流れ」（lotgantt）の「同じ時刻: 設備ごとに 1 本」（ops.merge = "eq"）。
//   node program/tools/ui-eval-lotmerge.mjs [1728x1152,1536x864,1280x720]
// 場面は工程を流れるロットを足した形（この本が TPA_UI_FLOW=1 を付けて開発用サーバーを起こす。tests/ui_window_scene.py の add_work_flow）。
// 答え（独立に数える）: 描いたロットの工程を設備ごとに作業開始の順に並べ、組の終わりより前に始まる工程（同じ作業開始なら終了の記録が無くても）を
// 同じ組に足す。作業終了は記録の時刻・作業中（r）は答えの now・記録が無ければ作業開始の点。
// 1. 1 設備 1 段: どの設備（工程の軸の帯も）でも、棒・◇ の縦の真ん中が 1 つ
// 2. まとめた棒 ＝ 答えの組: 2 ロット以上の組ごとに、印 m|設備|始め|終わり の棒がその組のロットの数だけあり、同じ設備の組は時間が重ならない。
//    1 ロットだけの工程は今までの棒（印なし）
// 3. 糸は各ロットの作業の所につなぐ: どの糸の両端の x も「段に分ける」の形と同じ（まとめた棒の端に寄せない。待ちの長さが変わって見えない）
// 4. ×n: 字が入る幅（24px 以上）のまとめた棒には ×n を出し、n は組のロットの数
// 5. 押す: まとめた棒を押すと、その設備でその時間帯に入った全ロット（答えの全ロットから）を選ぶ。選んだロットの作業の所の枠（.lg-own）が見える
// 6. 説明: まとめた棒に触れると「この設備で同じ時間帯に n ロット（時間帯）」
// 7. 経過時間の軸ではまとめない（ロットごとに 0 がずれるので、同じ時刻にならない）
// 8. 組む所: 「同じ時刻」の行（段に分ける・設備ごとに 1 本）が 1 段に収まり、押すと ops.merge が替わる。経過時間の軸では「時刻のときに効く」の一言
// 9. 下の段の札「設備ごとに 1 本」（あれば）: 押すと段に分ける形に替わり（aria-pressed）、もう一度押すと戻る。経過時間の軸には出さない
// 10. 収まる: 図・棒・下の段がパネルの中・頁の誤りが無い・500 ロットの描き直しが 300ms 以内
// 全部合えば終了コード 0
import { launch, sleep, waitDash } from "./ui-harness.mjs";

process.env.TPA_UI_FLOW = "1";
const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${String(JSON.stringify(got)).slice(0, 900)}`}`); if (!ok) fails.push(name); };
const VIEWS = (process.argv[2] || "1728x1152,1536x864,1280x720").split(",").map((v) => { const [w, h] = v.split("x").map(Number); return { width: w, height: h }; });
const KEYS = ["鋳造番号", "ロット番号"];
const panel = (id, ops, y, h) => ({ id, x: 0, y, w: 12, h, title: "", visual: "lotgantt", source: "work", period: { column: "@workday", kind: "days", n: 3 },
  ops: { keys: KEYS, ...ops }, body: { rows: [], cols: [], measures: [{ agg: "lots" }] } });
const LAYOUT = (ops = {}) => ({ rows: 8, panels: [panel("lot", { merge: "eq", ...ops }, 0, 5), panel("lotel", { merge: "eq", axis: "elapsed" }, 5, 3)] });
const P = (id) => `#dashGrid .db-p[data-id="${id}"]`;
const settle = async (p) => { await sleep(300); await waitDash(p); await sleep(600); };

/** 答え（独立に数える組）と描いた形。組の印 m|設備|始め|終わり → ロットの数 */
const look = (p, id) => p.evaluate(([id]) => {
  const box = document.querySelector(`#dashGrid .db-p[data-id="${id}"]`), svg = box && box.querySelector(".lg-svg"), d = Dashboard._state().answers[id];
  if (!svg || !d) return null;
  const ms = (s) => Date.parse(String(s).replace(" ", "T")), now = ms(d.now || "");
  const shown = new Set([...svg.querySelectorAll(".lg-lot")].map((g) => g.dataset.lgLot)), byEq = new Map();
  d.lots.filter((l) => shown.has(l.key)).forEach((l) => l.steps.forEach((s) => {
    const t0 = ms(s[0]), e = s[1] ? ms(s[1]) : s[5] === "r" ? now : null;
    if (!byEq.has(s[2])) byEq.set(s[2], []);
    byEq.get(s[2]).push([t0, e ?? t0]);
  }));
  const groups = [];
  byEq.forEach((q, eq) => {
    q.sort((x, y) => x[0] - y[0] || y[1] - x[1]);
    let c = null;
    for (const [t0, t1] of q) {
      if (c && (t0 < c[2] || t0 === c[1])) { c[2] = Math.max(c[2], t1); c[3]++; continue; }
      c = [eq, t0, t1, 1]; groups.push(c);
    }
  });
  const want = Object.fromEntries(groups.filter((c) => c[3] > 1).map((c) => [`m|${c[0]}|${c[1]}|${c[2]}`, c[3]]));
  const got = {}, ys = new Map(), pb = box.getBoundingClientRect();
  svg.querySelectorAll(".lg-lot").forEach((g) => g.querySelectorAll(".lg-bead, .lg-open").forEach((b) => {
    const at = b.dataset.lgAt;
    if (at && at.startsWith("m|")) got[at] = (got[at] || 0) + 1;
  }));
  // レーンごとの縦の真ん中（この本のパネルは設備ごとのレーン）
  const bands = [...svg.querySelectorAll(".lg-lane")].map((r) => r.getBoundingClientRect());
  svg.querySelectorAll(".lg-bead, .lg-open").forEach((b) => {
    const r = b.getBoundingClientRect(), cy = Math.round((r.top + r.height / 2) * 2) / 2, band = bands.findIndex((x) => cy >= x.top && cy <= x.bottom);
    if (!ys.has(band)) ys.set(band, new Set());
    ys.get(band).add(cy);
  });
  const multi = [...ys].filter(([, s]) => s.size > 1).map(([k, s]) => [k, [...s]]);
  const strs = [...svg.querySelectorAll(".lg-lot")].map((g) => [g.dataset.lgLot, [...g.querySelectorAll(".lg-str")].map((x) => x.getAttribute("d").match(/^M([\d.]+) [\d.]+L([\d.]+)/).slice(1, 3).map((v) => (+v).toFixed(1)).join("-")).join(",")]);
  const nLabs = [...svg.querySelectorAll(".lg-bead[data-lg-at^='m|']")].filter((b) => +b.getAttribute("width") >= 24).map((b) => {
    const x = +b.getAttribute("x"), w = +b.getAttribute("width"), y = +b.getAttribute("y"), h = +b.getAttribute("height");
    const t = [...b.parentNode.querySelectorAll(".lg-n")].find((n) => { const nx = +n.getAttribute("x"), ny = +n.getAttribute("y"); return ny > y && ny < y + h + 6 && nx >= x - 2 && nx <= x + w + 40; });
    return [b.dataset.lgAt, t ? t.textContent : null];
  });
  const out = (r) => r.right > pb.right + 1 || r.bottom > pb.bottom + 1 || r.left < pb.left - 1;
  const ft = box.querySelector(".og-foot");
  return { want, got, multi, strs, nLabs, out: out(svg.getBoundingClientRect()) || (ft && out(ft.getBoundingClientRect())),
    tog: box.querySelector("[data-lg-merge]")?.getAttribute("aria-pressed") ?? null, lots: shown.size };
}, [id]);

const app = await launch();
const errors = [];
try {
  for (const view of VIEWS) {
    const tag = `${view.width}x${view.height}`;
    const p = await app.newPage("light", view, { screen: "dash" });
    p.on("pageerror", (e) => errors.push(`${tag}: ${e.message}`));
    await waitDash(p);
    // 3 の物差し: 段に分ける形の糸の両端
    await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT({ merge: "" })); await settle(p);
    const split = await look(p, "lot");
    await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT()); await settle(p);
    const m = await look(p, "lot");
    if (!m || !split) { check(`${tag} 図がある`, false, [!!m, !!split]); await p.close(); continue; }
    const nWant = Object.keys(m.want).length;
    check(`${tag} 0. 場面に、同じ設備で時間の重なるロットの組がある（${nWant} 組）`, nWant >= 3, m.want);
    check(`${tag} 1. 1 設備 1 段（どの帯も棒の縦の真ん中が 1 つ）`, !m.multi.length, m.multi.slice(0, 4));
    const diff = Object.keys({ ...m.want, ...m.got }).filter((k) => m.want[k] !== m.got[k]);
    check(`${tag} 2. まとめた棒 ＝ 答えの組（印と、組のロットの数）`, !diff.length && Object.keys(m.got).length === nWant, diff.slice(0, 5).map((k) => [k, m.want[k], m.got[k]]));
    const overlap = Object.keys(m.want).map((k) => k.split("|").slice(1).map(Number)).filter((a, i, all) => all.some((b, j) => j !== i && a[0] === b[0] && a[1] < b[2] && b[1] < a[2]));
    check(`${tag} 2. 同じ設備の組は時間が重ならない`, !overlap.length, overlap.slice(0, 3));
    const sMap = new Map(split.strs), sNg = m.strs.filter(([k, s]) => sMap.has(k) && sMap.get(k) !== s);
    check(`${tag} 3. 糸の両端の x は段に分ける形と同じ（各ロットの作業の所）`, m.lots === split.lots && !sNg.length, [m.lots, split.lots, sNg.slice(0, 3)]);
    const nNg = m.nLabs.filter(([at, t]) => t !== `×${m.want[at]}`);
    check(`${tag} 4. 字が入る幅のまとめた棒に ×n（n ＝ 組のロットの数）`, m.nLabs.length > 0 && !nNg.length, [m.nLabs.length, nNg.slice(0, 4)]);
    check(`${tag} 10. 図と下の段がパネルの中`, !m.out, m.out);
    // 5・6. 押す・説明（字が入る幅の、いちばん多くのロットの組）
    const best = Object.entries(m.want).sort((a, b) => b[1] - a[1])[0][0];
    const all = await p.evaluate(([at]) => {
      const d = Dashboard._state().answers.lot, ms = (s) => Date.parse(String(s).replace(" ", "T")), [, eq, a, b] = at.split("|");
      return d.lots.filter((l) => l.steps.some((s) => String(s[2]) === eq && ms(s[0]) >= +a && (ms(s[0]) < +b || ms(s[0]) === +a))).map((l) => l.key).sort();
    }, [best]);
    const bar = await p.$(`${P("lot")} .lg-bead[data-lg-at="${best}"]`);
    await bar.hover({ force: true }); await sleep(300);
    const tip = await p.evaluate(() => { const t = document.querySelector(".lg-tip"); return t && !t.hidden ? t.textContent : ""; });
    check(`${tag} 6. まとめた棒の説明に「この設備で同じ時間帯に n ロット」`, tip.includes(`この設備で同じ時間帯に ${m.want[best]} ロット`), tip);
    await bar.click({ force: true }); await sleep(500);
    const picked = await p.$$eval(`${P("lot")} .lg-lot.is-pick`, (gs) => gs.map((g) => g.dataset.lgLot).sort());
    const pickedInAnswer = await p.evaluate(() => (location.hash.match(/lot=([^&]*)/) || [])[1] || "");
    const keys = JSON.parse(decodeURIComponent(pickedInAnswer || "%5B%5B%5D%5D"))[0] || [];
    check(`${tag} 5. まとめた棒を押すと、その設備・時間帯の全ロットを選ぶ`, JSON.stringify([...keys].sort()) === JSON.stringify(all) && picked.length >= m.want[best], [keys.length, all.length, picked.length]);
    const own = await p.$$eval(`${P("lot")} .lg-lot.is-pick .lg-own`, (xs) => xs.filter((x) => getComputedStyle(x).display !== "none").length);
    check(`${tag} 5. 選んだロットの作業の所の枠（.lg-own）が見える`, own > 0, own);
    await p.keyboard.press("Escape"); await sleep(300);
    // 7. 経過時間の軸
    const el = await look(p, "lotel");
    check(`${tag} 7. 経過時間の軸ではまとめない（まとめた棒も、下の段の札も無い）`, el && !Object.keys(el.got).length && el.tog === null, el && [Object.keys(el.got).length, el.tog]);
    // 9. 下の段の札（あれば）
    if (m.tog !== null) {
      check(`${tag} 9. 札は押した形（aria-pressed=true）`, m.tog === "true", m.tog);
      await p.click(`${P("lot")} [data-lg-merge]`); await settle(p);
      const off = await look(p, "lot");
      check(`${tag} 9. 札を押すと段に分ける形（まとめた棒が無い・札は false）`, off && !Object.keys(off.got).length && off.tog === "false", off && [Object.keys(off.got).length, off.tog]);
      await p.click(`${P("lot")} [data-lg-merge]`); await settle(p);
      const on = await look(p, "lot");
      check(`${tag} 9. もう一度押すと戻る`, on && Object.keys(on.got).length === nWant && on.tog === "true", on && [Object.keys(on.got).length, on.tog]);
    }
    // 10. 描き直しの速さ（答えの上限 500 ロットに写して増やし〈ui-eval-lotflow-ux.mjs と同じ形〉、設備ごとに 1 本の形で 5 回の中央値。
    //     描き直しの合図から配置を測り終えるまで）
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
      return { ms: xs.sort((x, y) => x - y)[2], merged: pb.querySelectorAll(".lg-bead[data-lg-at^='m|']").length };
    });
    check(`${tag} 10. 500 ロットの描き直しが 300ms 以内（${t.ms.toFixed(0)}ms・まとめた棒 ${t.merged}）`, t.ms <= 300 && t.merged > 0, t);
    await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT()); await settle(p);     // 写して増やした答えを読み直す
    // 8. 組む所
    await p.click("[data-db-editmode]"); await sleep(500);
    await p.click(`${P("lot")} [data-db-edit]`); await p.waitForSelector("#deFields .pv-f"); await sleep(500);
    const row = await p.evaluate(() => {
      const r = [...document.querySelectorAll("#dbEditor .de-row")].find((x) => x.querySelector("[data-de-omerge]"));
      if (!r) return null;
      const segs = [...r.querySelectorAll(".de-seg")], tops = new Set(segs.map((x) => Math.round(x.getBoundingClientRect().top)));
      return { names: segs.map((x) => x.textContent.trim()), on: r.querySelector(".de-seg.on")?.textContent.trim(), lines: tops.size, label: r.querySelector(".de-l")?.textContent.trim() };
    });
    check(`${tag} 8. 組む所に「同じ時刻」の行（段に分ける・設備ごとに 1 本。1 段。いまは設備ごとに 1 本）`,
      row && row.label === "同じ時刻" && row.names.join("|") === "段に分ける|設備ごとに 1 本" && row.lines === 1 && row.on === "設備ごとに 1 本", row);
    await p.click('#dbEditor .de-seg:has([data-de-omerge][value=""])'); await settle(p);
    const ops = await p.evaluate(() => Dashboard._state().layout.panels.find((x) => x.id === "lot").ops);
    const off2 = await look(p, "lot");
    check(`${tag} 8. 「段に分ける」を押すと ops.merge が外れ、まとめた棒が無くなる`, ops && !("merge" in ops) && off2 && !Object.keys(off2.got).length, [ops, off2 && Object.keys(off2.got).length]);
    await p.close();
  }
  check("頁の誤りが無い", !errors.length, errors.slice(0, 5));
} finally {
  await app.close();
}
console.log(fails.length ? `\nNG ${fails.length} 件` : "\n全部 OK");
process.exit(fails.length ? 1 : 0);
