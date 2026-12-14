// 評価関数（開発用。版 3.161.0。採点 2026-12-ganttwin）: 稼働のガントの横の範囲（いまを置いた h 時間・日時で決めた範囲）と、範囲の中のいまの線を、本物の画面で確かめる。
// 利用者の要望（2026-12-14 #25）: 「現在時刻の線が位置設定できなかったり、任意の期間設定出来ない」→「期間指定ができない、任意の期間を日付・時間単位で調整したい。
//   そこに今が有れば線を引く」。範囲はこの PC の見え方（dashboard.js の gwin）。窓が範囲を読む決まり（operation::view_window）は窓の試験（ops_parity の window_answers）が見る。
// 答えは画面の作りを使わずに、答えのいま（d.now）と決めた範囲から独立に数える（線の x・範囲の字・目盛り）。
//   0. 場面: 稼働のガントと ABC のボード（OPS_LAYOUT と同じ組み）
//   1. 範囲を決めないと今までどおり期間の日で見る（答えに window が無い・題に「直近 4 日」・いまの線は期間の中なのである）
//   2. いまを右から 1/4 に置いた 24 時間: 答えの window が いま−18h〜いま＋6h（分にそろえる）・いまの線が図の横の 75% の所（±2px）・
//      添え書きに「24 時間」「いまに付いて動く」・題に期間の日を言わない
//   3. いまを右の端（at 1）・左の端（at 0）に置いても、いまの線を引く（前は範囲の端のいまを引かなかった）。字は図の外へ出ない
//   4. 日時で決めた範囲（いまを含まない）: window がその範囲・いまの線を引かない・棒は図の横の内に収まる
//   5. 目盛りの字が左の「時」・右の「稼働率」の見出しに重ならない（範囲の端が時ちょうどのとき）
//   6. 添え書きの行の右の札（採点 2026-12-ganttwin の E）: 期間の日の間は「期間の日」だけが押された形・「いまを 中央」で 24 時間の真ん中・12 時間・右の端・
//      「日時…」の面の欄（から 3:00）・日時の範囲の ▶（長さの 1/4 だけ送る）で範囲が替わる。入らない幅では長さと置き場を畳んだ札の面で同じ事ができる。
//      面を開いている間はその札が開いた形（aria-expanded）・Esc で面が閉じる。範囲を替えても区分の色が入れ替わらない（凡例の区分→色が同じ。作った後の採点の指摘）
//   7. 「期間の日」に戻すと、題と答えが 1 の形に戻る。覚えは頁を読み直しても残る（この PC の見え方）
//   8. 面と札が画面の内に収まり、札は 1 段（1280 でも切れない・折れない）
//   9. 頁の誤りが無い
//   node program/tools/ui-eval-ganttwin.mjs [1728x1152,1536x864,1280x720]
import { launch, sleep, waitDash } from "./ui-harness.mjs";

const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${String(JSON.stringify(got)).slice(0, 900)}`}`); if (!ok) fails.push(name); };
const VIEWS = (process.argv[2] || "1728x1152,1536x864,1280x720").split(",").map((v) => { const [w, h] = v.split("x").map(Number); return { width: w, height: h }; });
const LAYOUT = { rows: 8, panels: [
  { id: "gantt", x: 0, y: 0, w: 12, h: 5, title: "", visual: "gantt", source: "work", period: { column: "@workday", kind: "days", n: 4 }, ops: { color: "作業区分" }, body: { rows: [], cols: [], measures: [{ agg: "lots" }] } },
  { id: "abc", x: 0, y: 5, w: 12, h: 3, title: "", visual: "abc", source: "work", ops: { cls: ["合金", "調質"] }, body: { rows: [], cols: [], measures: [{ agg: "lots" }] } }] };
const G = '#dashGrid .db-p[data-id="gantt"]';
const HOUR = 3600000;
const settle = async (p) => { await sleep(300); await waitDash(p); await sleep(700); };
const setWin = async (p, w) => { await p.evaluate((x) => Dashboard._gwin("gantt", x), w); await settle(p); };
const ms = (s) => Date.parse(String(s).replace(" ", "T"));
const pad2 = (n) => String(n).padStart(2, "0");
const ymdhm = (t) => { const x = new Date(t); return `${x.getFullYear()}-${pad2(x.getMonth() + 1)}-${pad2(x.getDate())} ${pad2(x.getHours())}:${pad2(x.getMinutes())}`; };

/** 描いた形: 答えの範囲といま・図の横の内（LW〜LW+TW）・いまの線と字・目盛り・題・添え書き */
const look = (p) => p.evaluate((G) => {
  const el = document.querySelector(G), svg = el && el.querySelector(".og-svg"), d = Dashboard._state().answers.gantt;
  if (!svg || !d) return null;
  const on = svg.querySelector(".og-off"), x0 = +on.getAttribute("x"), x1 = x0 + +on.getAttribute("width");
  const line = svg.querySelector(".og-now"), lab = svg.querySelector(".og-nowl");
  const box = (e) => { const b = e.getBBox(); return { l: b.x, r: b.x + b.width }; };
  const unit = svg.querySelector(".og-unit"), head = svg.querySelector(".og-head");
  const ticks = [...svg.querySelectorAll(".og-tick:not(.og-unit)")].map(box);
  const bars = [...svg.querySelectorAll(".og-bar")].map((b) => [+b.getAttribute("x"), +b.getAttribute("x") + +b.getAttribute("width")]);
  const sub = el.querySelector(".db-psub"), meta = sub && sub.querySelector(".ow-meta");
  const rect = (e) => { const r = e.getBoundingClientRect(); return { l: r.left, r: r.right, t: r.top, b: r.bottom }; };
  const chips = sub ? [...sub.querySelectorAll(".ow-chips button")].map((b) => ({ ...rect(b), t2: b.textContent.trim(), on: b.classList.contains("on"), open: b.getAttribute("aria-expanded") === "true" })) : [];
  const legend = Object.fromEntries([...el.querySelectorAll(".og-leg > span")].filter((x) => x.querySelector("i")).map((x) => [x.textContent.trim(), x.querySelector("i").style.background]));
  return { window: d.window || null, now: d.now, x0, x1, line: line ? +line.getAttribute("x1") : null, lab: lab ? box(lab) : null, svgW: svg.viewBox.baseVal.width,
    unit: unit ? box(unit) : null, head: head ? box(head) : null, ticks, bars, title: el.querySelector(".db-ph h3").textContent.trim(),
    sub: meta ? meta.textContent.trim() : "", chips, legend, compact: !!(sub && sub.querySelector('[data-ow-open="now"]')), panel: rect(el), vw: innerWidth, vh: innerHeight };
}, G);

const app = await launch();
const errs = [];
try {
for (const view of VIEWS) {
  const tag = `${view.width}`;
  const p = await app.newPage("light", view, { screen: "dash" });
  p.on("pageerror", (e) => errs.push(`${tag}: ${e.message}`));
  try {
    await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT); await settle(p);
    await setWin(p, null);
    // 1. 範囲を決めない形
    let g = await look(p);
    check(`${tag} 1 範囲を決めないと期間の日（window なし・題に直近 4 日・いまの線あり）`, !!g && !g.window && /直近 4 日/.test(g.title) && g.line != null, g);
    const now = ms(g.now);
    // 2. いまを右から 1/4 に置いた 24 時間
    await setWin(p, { mode: "now", h: 24, at: 0.75 });
    g = await look(p);
    const n0 = Math.floor(now / 60000) * 60000, want = [ymdhm(n0 - 18 * HOUR), ymdhm(n0 + 6 * HOUR)];
    const lineAt = g && g.line != null ? (g.line - g.x0) / (g.x1 - g.x0) : null;
    check(`${tag} 2 いまを右から 1/4 の 24 時間（window・線の位置・添え書き・題）`, !!g && g.window && g.window[0].slice(0, 16) === want[0] && g.window[1].slice(0, 16) === want[1]
      && lineAt != null && Math.abs(g.line - (g.x0 + 0.75 * (g.x1 - g.x0))) <= 2 && /24 時間/.test(g.sub) && /いまに付いて動く/.test(g.sub) && !/直近/.test(g.title), { g, want, lineAt });
    // 3. 端のいま
    for (const at of [1, 0]) {
      await setWin(p, { mode: "now", h: 12, at });
      g = await look(p);
      const x = g && g.x0 + at * (g.x1 - g.x0);
      check(`${tag} 3 いまを${at ? "右" : "左"}の端に置いても線を引き、字は図の外へ出ない`, !!g && g.line != null && Math.abs(g.line - x) <= 2 && g.lab && g.lab.l >= 0 && g.lab.r <= g.svgW, g);
    }
    // 4. いまを含まない日時の範囲（前の日の 6:00〜18:00）
    const day = new Date(now - 24 * HOUR); day.setHours(6, 0, 0, 0);
    const from = ymdhm(day.getTime()), to = ymdhm(day.getTime() + 12 * HOUR);
    await setWin(p, { mode: "fix", from, to });
    g = await look(p);
    check(`${tag} 4 日時で決めた範囲（window がその範囲・いまの線なし・棒は図の内）`, !!g && g.window && g.window[0].slice(0, 16) === from && g.window[1].slice(0, 16) === to
      && g.line == null && g.bars.every(([a, b]) => a >= g.x0 - 0.5 && b <= g.x1 + 0.5) && /12 時間/.test(g.sub) && !/いまに付いて/.test(g.sub), g);
    // 5. 目盛りの字が「時」・「稼働率」に重ならない
    const hit = g && g.ticks.filter((t) => (g.unit && t.l < g.unit.r + 1) || (g.head && t.r > g.head.l - 1));
    check(`${tag} 5 端の目盛りの字が「時」・「稼働率」に重ならない`, !!g && hit.length === 0, hit);
    // 6. 添え書きの行の右の札（入らない幅では長さと置き場を 1 つの札に畳み、押すと面）
    const pop = async () => p.evaluate(() => { const e = document.querySelector(".ow-pop"); if (!e) return null; const r = e.getBoundingClientRect(); return { l: r.left, r: r.right, t: r.top, b: r.bottom, on: [...e.querySelectorAll(".ds-chip.on")].map((x) => x.textContent.trim()) }; });
    /** 長さ・置き場の札を押す（畳んだ形では面を開いて押し、閉じる） */
    const press = async (attr) => {
      if (await p.$(`${G} .db-psub [${attr}]`)) { await p.click(`${G} .db-psub [${attr}]`); await settle(p); return; }
      await p.click(`${G} .db-psub [data-ow-open="now"]`); await sleep(300); await p.click(`.ow-pop [${attr}]`); await settle(p); await p.keyboard.press("Escape"); await sleep(200);
    };
    await setWin(p, null);
    g = await look(p);
    const leg0 = g && g.legend;
    const on0 = g ? g.chips.filter((c) => c.on).map((c) => c.t2) : [];
    check(`${tag} 6a 期間の日の間は「期間の日」だけが押された形・札は 1 段でパネルの内`, !!g && on0.length === 1 && on0[0] === "期間の日"
      && g.chips.every((c) => Math.abs(c.t - g.chips[0].t) < 2 && c.r <= g.panel.r - 4 && c.l >= g.panel.l), g && { on0, chips: g.chips, panel: g.panel });
    await press('data-ow-setat="0.5"');
    g = await look(p);
    check(`${tag} 6b 期間の日の間に「いまを 中央」を押すと、24 時間でいまを真ん中に（長さの札も押された形）`, !!g && g.window && ms(g.window[1]) - ms(g.window[0]) === 24 * HOUR
      && Math.abs(g.line - (g.x0 + g.x1) / 2) <= 2 && (g.compact ? g.chips.some((c) => c.on && /24 時間・中央/.test(c.t2)) : g.chips.some((c) => c.on && c.t2 === "24 時間") && g.chips.some((c) => c.on && c.t2 === "中央")), g);
    await press('data-ow-seth="12"'); await press('data-ow-setat="1"');
    g = await look(p);
    check(`${tag} 6h 範囲を替えても区分の色と凡例の並びは同じ（凡例の区分→色・順が期間の日と同じ）`, !!g && Object.keys(leg0 || {}).length > 1
      && Object.entries(g.legend).every(([k, v]) => !(k in leg0) || leg0[k] === v)
      && JSON.stringify(Object.keys(g.legend)) === JSON.stringify(Object.keys(leg0).filter((k) => k in g.legend)), { before: leg0, after: g && g.legend });
    check(`${tag} 6c 12 時間・右の端を押すと、範囲が 12 時間でいまの線が右の端`, !!g && g.window && ms(g.window[1]) - ms(g.window[0]) === 12 * HOUR && Math.abs(g.line - g.x1) <= 2, g);
    // 日時で決める面
    await p.click(`${G} .db-psub [data-ow-open="fix"]`); await sleep(300);
    let o = await pop();
    g = await look(p);
    check(`${tag} 6d 「日時…」を押すと日時の面が開き、開いている間その札は開いた形（aria-expanded）`, !!o && (await p.$(".ow-pop [data-ow-hh=from]")) != null
      && !!g && g.chips.some((c) => c.open && c.t2 === "日時…"), { o, chips: g && g.chips });
    await p.selectOption('.ow-pop [data-ow-hh="from"]', "3"); await settle(p);
    g = await look(p);
    check(`${tag} 6e から の時を 3:00 にすると、範囲のはじめが 3:00 で、「日時…」の札が押された形`, !!g && g.window && / 03:00/.test(g.window[0]) && g.chips.some((c) => c.on && c.t2 === "日時…"), g && { w: g.window, chips: g.chips });
    o = await pop();
    check(`${tag} 8a 面が画面の内に収まる（描き直した後も開いたまま）`, !!o && o.l >= 0 && o.r <= view.width && o.t >= 0 && o.b <= view.height, o);
    await p.keyboard.press("Escape"); await sleep(300);
    g = await look(p);
    check(`${tag} 6f Esc で面が閉じ、札の開いた形も外れる`, !(await pop()) && !!g && !g.chips.some((c) => c.open), g && g.chips);
    const w0 = g.window, len = ms(w0[1]) - ms(w0[0]), step = Math.max(1, Math.round(len / HOUR / 4)) * HOUR;
    await p.click(`${G} .db-psub [data-ow-nudge="1"]`); await settle(p);
    g = await look(p);
    check(`${tag} 6g 日時の範囲は ▶ で長さの 1/4（時の単位）だけ後ろへ送る（長さは同じ）`, !!g && g.window && ms(g.window[0]) - ms(w0[0]) === step && ms(g.window[1]) - ms(g.window[0]) === len, { before: w0, after: g && g.window, step });
    // 7. 期間の日に戻す・読み直しても残る
    await setWin(p, { mode: "now", h: 48, at: 0.5 });
    await p.reload(); await waitDash(p); await settle(p);
    await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT); await settle(p);
    g = await look(p);
    check(`${tag} 7a 読み直しても範囲（48 時間）が残る`, !!g && g.window && ms(g.window[1]) - ms(g.window[0]) === 48 * HOUR, g && g.window);
    check(`${tag} 8b 札が 1 段・パネルの内・画面の内`, !!g && g.chips.length > 0 && g.chips.every((c) => Math.abs(c.t - g.chips[0].t) < 2 && c.r <= Math.min(g.panel.r - 4, view.width) && c.l >= 0), g && { chips: g.chips, panel: g.panel });
    await p.click(`${G} .db-psub [data-ow-set="period"]`); await settle(p);
    g = await look(p);
    check(`${tag} 7b 期間の日に戻すと 1 の形（window なし・題に直近 4 日）`, !!g && !g.window && /直近 4 日/.test(g.title), g);
    await p.keyboard.press("Escape");
  } catch (e) {
    check(`${tag} 途中で止まった`, false, String((e && e.stack) || e));
  }
  await p.close();
}
} finally {
  await app.close();
}
check("9 頁の誤りが無い", !errs.length, errs);
console.log(fails.length ? `\n${fails.length} 件が合いません` : "\n全部合いました");
process.exit(fails.length ? 1 : 0);
