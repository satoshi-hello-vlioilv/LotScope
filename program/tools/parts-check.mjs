// 評価関数（開発用。版 3.146.0）: 割った部品（集計表のグラフ・3D の移りの場面・結合の欄）が、割る前（6e2f13e）と同じ物を出すか。
// 採点「画面の JS の長い関数」（program/docs/SCORING_RECORDS.md の行）の作った後の採点の割れ 6（first_fixes 5 の node の事例が条件の木だけで、
// trendChart・longChart・buildScene・itemHtml の事例が無かった）。作った入力で部品を動かし、出た物の指紋を、割る前の部品で凍らせた
// 事例の表 program/tests/fixtures/parts_cases.json と比べる。node で流す（tests/test_screen_parts.py からも。Chromium は要らない）。
//
// - グラフ: lotlist-pivot-charts.js を vm に読み、種をまいた作り物の集計の答え（日・月・稼働日・2 段・列の分け・書式）で draw の出す字
//   （trendChart の 5 つの形と longChart の 2 つの形。10 回に 1 回は全部の形）。形ごとの指紋
// - 3D: explain3d.js（ES モジュール）を、three.js の置き場を絶対の道にし、場面の始め（beginScene）を作り物の入れ物に替え、buildScene を呼ぶ口を
//   足した写しで読み、焼いた表 desktop/tests/baked/calc.json の答えの仮の発生設備（同じ入力をまとめて 5 つに 1 つ）で、組んだ物の木（位置・向き・大きさ・形の点の指紋・
//   材質・札の字）。25 場面ごとの指紋
// - 結合の欄: master-join.js を vm に読み、作り物の箱と相手の答えで mount し、描いた字（箱・当たった数の帯・相手への問い合わせ・変更の知らせ）。
//   50 場面ごとの指紋
//   node program/tools/parts-check.mjs           終了コード 0 で最後の行が「OK（parts の確かめ・…）」
//   node program/tools/parts-check.mjs --write   事例の表を今の部品で書き直す（割る前の部品で凍らせた。直すのは、わざと出す物を替えたときだけ）
// TPA_PARTS_JS: 画面の JS のフォルダの代わり（試験の変異が、部品を壊した写しで流す・割る前の部品で凍らせる）
// TPA_PARTS_FIRST=1: 最初に違った組で止める（版 3.147.0。試験の変異は「落ちること」だけを見るので、全部の場面を流さない）。終了コード 1 と、どの部品の何組目かを言う
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath, pathToFileURL } from "node:url";

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const JS = process.env.TPA_PARTS_JS || path.join(REPO, "program/app/static/js");
const CASES = path.join(REPO, "program/tests/fixtures/parts_cases.json");
const CALC = path.join(REPO, "desktop/tests/baked/calc.json");
const THREE = path.join(REPO, "program/app/static/vendor/three/three-bundle.min.js");
const fp = (s) => crypto.createHash("sha256").update(s).digest("hex").slice(0, 16);
const ESC = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
const esc = (s) => String(s == null ? "" : s).replace(/[&<>"']/g, (c) => ESC[c]);
const seeded = (s0) => { let s = s0; return () => { s = (s * 1103515245 + 12345) % 2147483648; return s / 2147483648; }; };
/** 指紋の並びを n 個ずつの指紋にまとめる（どの組が違うかを言えるように） */
const chunks = (xs, n) => Array.from({ length: Math.ceil(xs.length / n) }, (_, i) => fp(xs.slice(i * n, (i + 1) * n).join("\n")));
const FIRST = process.env.TPA_PARTS_FIRST === "1" && !process.argv.includes("--write");
const WANT = fs.existsSync(CASES) ? JSON.parse(fs.readFileSync(CASES, "utf8")) : {};
class Differs extends Error {}
/** TPA_PARTS_FIRST のとき、組（n 個）がそろうたびに凍らせた指紋と比べ、違えば止める */
const watch = (name, fps, n, frozen) => {
  if (!FIRST || fps.length % n) return;
  const i = fps.length / n - 1;
  if (fp(fps.slice(i * n).join("\n")) !== ((frozen || {}).fp || [])[i]) throw new Differs(`${name}: ${i + 1} 組目の指紋が違う（最初に違った組で止めた）`);
};

/* ---- グラフ（trendChart・longChart） ---- */
function loadCharts() {
  const store = {};
  const ctx = { console, TPA: { esc, pad2: (n) => String(n).padStart(2, "0"), local: { get: (k, d) => store[k] ?? d, set: (k, v) => { store[k] = v; } } }, DashStyle: { PALETTES: {} } };
  ctx.window = ctx;
  vm.createContext(ctx);
  // 部品の中の Math.random（色の揺らし）も種で決める
  vm.runInContext("var __z = 7; Math.random = () => { __z = (__z * 16807) % 2147483647; return __z / 2147483647; };", ctx);
  for (const f of ["num-format.js", "lotlist-pivot-charts.js"]) vm.runInContext(fs.readFileSync(path.join(JS, f), "utf8"), ctx, { filename: f });
  const C = ctx.LotListPivotCharts;
  C.__seed = () => { ctx.__z = 7; };
  return C;
}
function chartCase(rnd) {
  const pick = (a) => a[Math.floor(rnd() * a.length)], ri = (a, b) => a + Math.floor(rnd() * (b - a + 1)), pad = (n) => String(n).padStart(2, "0");
  const dates = (kind) => {
    const out = [];
    if (kind === "ym") { let y = ri(2022, 2025), m = ri(1, 12); for (let i = 0, n = ri(1, 40); i < n; i++) { out.push(`${y}-${pad(m)}`); m++; if (m > 12) { m = 1; y++; } } return out; }
    const start = Date.UTC(ri(2024, 2026), ri(0, 11), ri(1, 28)), step = pick([1, 1, 1, 2, 7]);
    for (let i = 0, n = ri(1, kind === "many" ? 400 : 70); i < n; i++) out.push(new Date(start + i * step * 864e5).toISOString().slice(0, 10));
    return out;
  };
  const MEAS = [{ agg: "sum", column: "重量" }, { agg: "lots" }, { agg: "count" }, { agg: "avg", column: "厚さ" }, { agg: "base", base: "換算稼働日" },
    { agg: "sum", column: "長さ", show: "pct" }, { agg: "max", column: "幅", dec: 2 }];
  const shape = pick(["date", "ym", "split", "workday", "cat", "many", "ymwork"]);
  let rows, keys;
  if (shape === "date" || shape === "many") { rows = [{ column: "発生日", part: "date" }]; keys = dates(shape).map((k) => [k]); }
  else if (shape === "ym") { rows = [{ column: "発生日", part: "ym" }]; keys = dates("ym").map((k) => [k]); }
  else if (shape === "ymwork") { rows = [{ column: "@workday", part: "ym" }]; keys = dates("ym").map((k) => [k]); }
  else if (shape === "workday") { rows = [{ column: "@workday", part: "" }]; keys = dates("date").map((k) => [k]); }
  else if (shape === "split") { rows = [{ column: "発生日", part: "ym" }, { column: "発生日", part: "date" }]; keys = dates("date").map((k) => [k.slice(0, 7), k]); }
  else { rows = [{ column: "設備", part: "" }]; keys = Array.from({ length: ri(1, 12) }, (_, i) => [`CR${i + 1}`]); }
  if (rnd() < 0.2 && shape !== "split") { rows = rows.concat([{ column: "品種", part: "" }]); keys = keys.flatMap((k) => (rnd() < 0.6 ? [[...k, "A"], [...k, "B"]] : [[...k, "A"]])); }
  const nc = rnd() < 0.5 ? 0 : 1, cvals = nc ? Array.from({ length: ri(1, 14) }, (_, i) => pick(["CR", "L", "ANF"]) + (i + 1)) : [];
  const ms = Array.from({ length: ri(1, 3) }, () => ({ ...pick(MEAS) }));
  if (rnd() < 0.3) ms.splice(1, 0, { agg: "base", base: "換算稼働日" });
  const val = () => (rnd() < 0.08 ? null : rnd() < 0.05 ? 0 : Math.round((rnd() < 0.1 ? -1 : 1) * rnd() * pick([1, 10, 1000, 1e6]) * 100) / 100);
  const rset = [...new Map(keys.flatMap((k) => k.map((_, l) => k.slice(0, l + 1))).map((k) => [k.join("|"), k])).values()].concat([[]]);
  const cells = [];
  for (const r of rset) {
    if (rnd() < 0.05 && r.length) continue;
    cells.push({ r, c: [], v: ms.map(val) });
    for (const c of cvals) if (rnd() < 0.85) cells.push({ r, c: [c], v: ms.map(val) });
  }
  const orders = [...rows.map((_, i) => [...new Set(keys.map((k) => k[i]))].sort()), ...(nc ? [cvals] : [])];
  const flat = keys.flat().filter((x) => /^\d{4}-/.test(x)).sort();
  const last = flat[flat.length - 1] || "";
  const period = rnd() < 0.7 && flat.length ? { kind: pick(["years", "range", "months"]),
    ranges: [{ from: flat[0].length === 7 ? `${flat[0]}-01` : flat[0], to: last.length === 7 ? `${last}-${pick(["15", "28", "30"])}` : last }] } : null;
  const d = { dims: { rows, cols: nc ? [{ column: "設備", part: "" }] : [] }, measures: ms, orders, labels: rows.map(() => ({})).concat(nc ? [{}] : []), cells, period };
  const s = { sub: rnd() < 0.3, grand: rnd() < 0.3, chart: "", chartAt: ri(0, ms.length - 1), labels: rnd() < 0.5, split: false, month: rnd() < 0.2 ? (flat[0] || "").slice(0, 7) : "" };
  const fmt = {};
  if (rnd() < 0.5) fmt.labels = pick(["top", "inside", "both", "none"]);
  if (rnd() < 0.2) fmt.xrot = pick(["45", "90", "0"]);
  if (rnd() < 0.3) fmt.lt = pick([{ span: "fy", fy: 4 }, { avg: "cur" }, { avg: "past" }, { avg: "none" }, { span: "fy", fy: 1 }, { per: pick(["day", "shift", "hour"]) }]);
  if (rnd() < 0.2) fmt.refs = [{ value: ri(0, 1000), label: "目標<1>", color: "#c00" }];
  if (rnd() < 0.3) fmt.series = { [pick(["重量の合計", "ロット数", "件数", "CR1"])]: pick([{ kind: "line" }, { axis: "right" }, { label: "below" }, { dash: true }, { kind: "bar", axis: "left" }, { label: "top" }]) };
  if (rnd() < 0.15) fmt.ymin = 0;
  if (rnd() < 0.15) fmt.digits = ri(0, 3);
  return { d, s, fmt, W: pick([300, 480, 660, 900, 1400]), H: pick([undefined, 200, 300, 420]), compact: rnd() < 0.5, drill: rnd() < 0.4, oneAxis: rnd() < 0.2,
    colors: rnd() < 0.2 ? ["#111", "#222", "#333"] : undefined };
}
const TREND = ["time", "line", "area", "combo", "stackarea"], LONG = ["longterm", "capacity"];
function charts(n = 300) {
  const C = loadCharts(), rnd = seeded(12345), out = {};
  const measName = (x) => (x.agg === "lots" ? "ロット数" : x.agg === "count" ? "件数" : x.agg === "base" ? "換算稼働日" : `${x.column}の${x.agg}`);
  const all = C.DEFS.map((x) => x.k);
  for (let i = 0; i < n; i++) {
    const c = chartCase(rnd);
    // 「none」（グラフを出さない）は描く物が無いので外す
    for (const kind of [...TREND, ...LONG, ...(i % 10 === 0 ? all.filter((k) => k !== "none" && !TREND.includes(k) && !LONG.includes(k)) : [])]) {
      let s;
      try {
        C.__seed();
        const m = C.buildModel(c.d, c.s);
        s = JSON.stringify(C.draw(kind, { m, d: c.d, s: { ...c.s, chart: kind }, W: c.W, H: c.H, measName, dimName: (x) => x.column, label: (k) => k, compact: c.compact,
          fmt: c.fmt, drill: c.drill, oneAxis: c.oneAxis, colors: c.colors, rowColor: null, catColor: null }));
      } catch (e) { s = `ERR ${e.message}`; }
      const k = out[kind] ||= { runs: 0, svg: 0, errs: 0, fps: [] };
      k.runs++; if (s.includes("<svg")) k.svg++; if (s.startsWith("ERR")) k.errs++; k.fps.push(fp(s));
      watch(`グラフ ${kind}`, k.fps, 50, (WANT.charts || {})[kind]);
    }
  }
  return Object.fromEntries(Object.entries(out).sort(([a], [b]) => (a < b ? -1 : 1)).map(([k, v]) => [k, { runs: v.runs, svg: v.svg, errs: v.errs, fp: chunks(v.fps, 50) }]));
}

/* ---- 3D の移りの場面（buildScene） ---- */
const STRIDE = 5;
/** 焼いた表の詰めた形を開く（program/tools/bless.py の unpack・desktop/tests/common/bake.rs の unpack と同じ: 参照 @same・繰り返しの字 @rep・
    印と同じ形の表 @lit） */
const MARKS = ["@same", "@rep", "@lit"];
function unpack(v, parts) {
  if (Array.isArray(v)) return v.map((x) => unpack(x, parts));
  if (!v || typeof v !== "object") return v;
  const ks = Object.keys(v);
  if (ks.length === 1 && MARKS.includes(ks[0])) {
    const x = v[ks[0]];
    if (ks[0] === "@same") {
      if (!Object.hasOwn(parts, x)) throw new Error(`詰めた表の参照 ${x} の中身が parts にありません`);
      return unpack(parts[x], parts);
    }
    if (ks[0] === "@rep") return x.map((y) => (typeof y === "string" ? y : y[0].repeat(y[1]))).join("");
    return Object.fromEntries(Object.entries(x).map(([k, y]) => [k, unpack(y, parts)]));
  }
  return Object.fromEntries(ks.map((k) => [k, unpack(v[k], parts)]));
}
const unpackTable = (t) => (t.parts ? { ...t, answers: unpack(t.answers, t.parts) } : t);

async function scene3d() {
  let code = fs.readFileSync(path.join(JS, "explain3d.js"), "utf8");
  const swap = (a, b) => { if (code.split(a).length !== 2) throw new Error(`explain3d.js に「${a.slice(0, 60)}」が 1 つでない（写しの手入れの場所が変わった）`); code = code.replace(a, b); };
  const vendor = pathToFileURL(THREE).href;
  swap('import * as THREE from "../vendor/three/three-bundle.min.js";', `import * as THREE from ${JSON.stringify(vendor)};`);
  swap('import { OrbitControls, CSS2DRenderer, CSS2DObject } from "../vendor/three/three-bundle.min.js";',
    `import { OrbitControls, CSS2DRenderer, CSS2DObject } from ${JSON.stringify(vendor)};`);
  // 場面の始めを作り物の入れ物にする（WebGL も画面の箱も無い）。組んだ物は v.group に積まれる
  swap("function beginScene(mode) {\n  let v;", "function beginScene(mode) {\n  if (globalThis.__E3D) return globalThis.__E3D();\n  let v;");
  code += "\nexport const __parts = { run(d) { data = d; buildScene(); } };\n";
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "tpa-parts-"));
  const file = path.join(tmp, "explain3d.mjs");
  fs.writeFileSync(file, code);
  globalThis.document ||= { createElement: () => ({ style: {}, setAttribute() {}, className: "", textContent: "" }) };
  globalThis.window ||= { TPA: { esc: (s) => String(s) } };
  let E;
  try { E = (await import(pathToFileURL(file).href)).__parts; } finally { fs.rmSync(tmp, { recursive: true, force: true }); }
  const { Group } = await import(vendor);
  const R = (x) => (typeof x === "number" ? Math.round(x * 1e9) / 1e9 : x);
  // 形の点の指紋: 型付きの配列を 64 ビットの小数の並びにして取る（版 3.147.0: 前の Array.from(arr, Number) と同じ値・同じ指紋で、3D の段の時間の 4 割を食っていた）
  const h = (arr) => fp(Buffer.from(Float64Array.from(arr).buffer));
  const ser = (o) => {
    const g = o.geometry, m = o.material, el = o.element;
    return { t: o.type, p: o.position.toArray().map(R), q: o.quaternion.toArray().map(R), s: o.scale.toArray().map(R),
      g: g ? [g.type, g.attributes.position ? h(g.attributes.position.array) : "", g.index ? h(g.index.array) : "", g.attributes.lineDistance ? h(g.attributes.lineDistance.array) : ""] : null,
      m: m ? [m.type, m.color && m.color.getHex(), R(m.opacity), m.transparent, m.emissive && m.emissive.getHex(), R(m.emissiveIntensity), m.dashSize, m.gapSize, m.depthWrite, m.side] : null,
      e: el ? [el.className, el.textContent] : null, c: o.children.map(ser) };
  };
  const answers = unpackTable(JSON.parse(fs.readFileSync(CALC, "utf8"))).answers;
  const fps = [], seen = new Set();
  let nodes = 0, errs = 0;
  const count = (x) => 1 + x.c.reduce((a, y) => a + count(y), 0);
  for (const name of Object.keys(answers).sort()) {
    const r = answers[name].json;
    if (!r || !r.soil_a_ready || !Array.isArray(r.processes)) continue;
    const stations = r.processes.filter((p) => p.trace).sort((a, b) => a.no - b.no);
    for (const key of Object.keys(r.origins || {}).sort()) {
      const origin = r.origins[key];
      if (!origin || !Array.isArray(origin.steps)) continue;
      const d = JSON.stringify({ res: r, stations, originNo: +key, origin, focusNo: +key, tolerance: 5 });
      if (seen.has(d)) continue;   // 焼いた表は同じ答えを名を替えて何度も持つ（同じ入力の場面は 1 つに）
      seen.add(d);
      if ((seen.size - 1) % STRIDE) continue;   // 名の並びで STRIDE 個に 1 つ（全部の約 1900 場面は 1 回 3 分。push の前の確かめに重い）
      const v = { group: new Group(), stations: new Map() };
      globalThis.__E3D = () => v;
      let s;
      try {
        E.run(JSON.parse(d));
        const t = ser(v.group);
        nodes += count(t);
        s = JSON.stringify([t, [...v.stations.keys()], v.coilZ, v.flat]);
      } catch (e) { s = `ERR ${e.message}`; errs++; if (process.env.TPA_PARTS_DEBUG) console.error(name, key, e.stack.split("\n").slice(0, 3).join(" / ")); }
      fps.push(fp(s));
      watch("3D", fps, 25, WANT.scene3d);
    }
  }
  delete globalThis.__E3D;
  return { scenes: fps.length, nodes, errs, fp: chunks(fps, 25) };
}

/* ---- 結合の欄（MasterJoin.mount） ---- */
function joinCase(rnd) {
  const pick = (a) => a[Math.floor(rnd() * a.length)], ri = (a, b) => a + Math.floor(rnd() * (b - a + 1));
  const COLS = ["ロット", "LOT", "設備", "品種", "日付", "<b>x</b>", "幅", "厚さ", "重量", "番号", "ｲﾁ", "a\"b"];
  const sub = () => COLS.filter(() => rnd() < 0.5);
  const srcs = Array.from({ length: ri(1, 5) }, (_, i) => ({ key: `s${i}`, name: pick(["品質", "作業<実績>", "マスタ", "S&P"]) + i, kind: pick(["file", "file", "db"]) }));
  const self = { key: pick(["s0", ""]), base: "s0", name: "この元&", joins: [] };
  for (let i = 0, n = ri(0, 3); i < n; i++) {
    self.joins.push({ with: pick(["", "s1", "s2", "s3", "zz"]), how: pick(["inner", "left", "right", "full"]),
      on: Array.from({ length: ri(0, 3) }, () => [pick(["", ...COLS]), pick(["", ...COLS])]), cols: rnd() < 0.5 ? [] : sub() });
  }
  const colsOf = {};
  for (const s of [...srcs.map((x) => x.key), "zz"]) colsOf[s] = rnd() < 0.15 ? pick([{ err: "読めない" }, { copying: true }]) : { list: sub() };
  const stats = self.joins.map(() => (rnd() < 0.3 ? null : { hit: ri(0, 1e5), rows: ri(0, 1e5), out: ri(0, 1e5), miss: ri(0, 50), rightOnly: rnd() < 0.3 ? null : ri(0, 50),
    rightDup: rnd() < 0.3 ? ri(1, 9) : 0, how: pick(["inner", "left", "right", "full"]), missSample: rnd() < 0.5 ? [["a", null], ["", "<x>"]] : [] }));
  const prev = rnd() < 0.15 ? { ok: false, data: { error: "鍵が<無い>" } }
    : { ok: true, data: { stats, byEquip: rnd() < 0.5, counted: ri(0, 12), total: 12,
      failed: rnd() < 0.5 ? Array.from({ length: ri(0, 7) }, (_, i) => ({ name: `CR${i}`, kind: pick(["join", "read"]), error: "e<" + i })) : [] } };
  return { srcs, self, colsOf, prev, can: rnd() < 0.7 };
}
function joinRun(code, sc, late) {
  const log = [], timers = [], els = new Map(), waiting = [];
  const box = {
    set innerHTML(v) { log.push(["box", v]); els.clear(); }, isConnected: true, contains: () => false, addEventListener() {},
    querySelector(sel) {
      if (!/\[data-jn-res\]$/.test(sel)) return null;
      if (!els.has(sel)) els.set(sel, { set className(v) { log.push([sel, "class", v]); }, set innerHTML(v) { log.push([sel, "html", v]); } });
      return els.get(sel);
    },
    querySelectorAll: () => [],
  };
  const ctx = { console, CSS: { escape: (s) => s }, document: { activeElement: null }, TPA: { esc: (s) => String(s == null ? "" : s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`), json: (m, b) => ({ m, b }) },
    setTimeout: (f, ms) => { timers.push([ms, f]); return timers.length; }, clearTimeout: () => {}, setInterval: () => 0, clearInterval: () => {} };
  ctx.window = ctx;
  vm.createContext(ctx);
  vm.runInContext(code, ctx, { filename: "master-join.js" });
  const request = (url) => {
    log.push(["req", url]);
    if (url.endsWith("/columns")) {
      const c = sc.colsOf[decodeURIComponent(url.split("/")[3])] || { list: [] };
      const ans = c.err ? { ok: false, data: { error: c.err } } : c.copying ? { ok: false, data: { kind: "copying" } } : { ok: true, data: { columns: c.list } };
      return late ? new Promise((done) => waiting.push(() => done(ans))) : Promise.resolve(ans);
    }
    return Promise.resolve(JSON.parse(JSON.stringify(sc.prev)));
  };
  ctx.MasterJoin.mount(box, { self: JSON.parse(JSON.stringify(sc.self)), sources: sc.srcs, can: sc.can, request, onChange: (v) => log.push(["chg", JSON.stringify(v)]) });
  return { log, timers, waiting };
}
async function join(n = 300) {
  const code = fs.readFileSync(path.join(JS, "master-join.js"), "utf8"), rnd = seeded(99), fps = [];
  const flush = async () => { for (let i = 0; i < 6; i++) await Promise.resolve(); };
  let lines = 0;
  for (let i = 0; i < n; i++) {
    // 2 つに 1 つは、相手の列の読みが「試す」の後に届く（相手のファイルの写しが遅い）。届いた列で描き直す欄に、試した数が入る
    const r = joinRun(code, joinCase(rnd), i % 2 === 1);
    await flush();
    const t = r.timers.find(([ms]) => ms === 50);   // 試すの時計（50ms）を 1 回だけ回す（列の写しの 2000ms は回さない）
    if (t) t[1]();
    await flush();
    for (const done of r.waiting.splice(0)) done();
    await flush();
    lines += r.log.length;
    fps.push(fp(JSON.stringify(r.log)));
    watch("結合の欄", fps, 50, WANT.join);
  }
  return { scenes: n, lines, fp: chunks(fps, 50) };
}

/* ---- 比べる ---- */
// TPA_PARTS_ONLY: 流す部品だけ（charts,scene3d,join。試験の変異が、壊した部品だけを流す）
const ONLY = (process.env.TPA_PARTS_ONLY || "charts,scene3d,join").split(",");
const RUN = { charts, scene3d, join };
const now = {};
for (const k of ONLY) {
  if (!RUN[k]) { console.error(`TPA_PARTS_ONLY の名が違う: ${k}`); process.exit(2); }
  try {
    now[k] = await RUN[k]();
  } catch (e) {
    if (!(e instanceof Differs)) throw e;
    console.error(e.message);
    console.log("parts の確かめ: 1 件ちがう（最初に違った組で止めた）");
    process.exit(1);
  }
}
if (process.argv.includes("--write")) {
  if (ONLY.length !== 3) { console.error("--write は全部の部品で（TPA_PARTS_ONLY を外す）"); process.exit(2); }
  const about = "割った部品（集計表のグラフ trendChart・longChart、3D の移りの場面 buildScene、結合の欄 MasterJoin.mount）が出す物の指紋"
    + "（program/tools/parts-check.mjs。tests/test_screen_parts.py の Parts が流す）。割る前（6e2f13e）の部品で --write して凍らせた。"
    + "3D の材料（焼いた表 calc.json）は版 3.226.0 で転写計算の側と焼鈍を直して替わったので、部品はそのままで書き直した（全部の場面で、止まる場面は前と同じ 21）。"
    + "グラフは形ごとに 50 場面ずつ・3D は 25 場面ずつ・結合の欄は 50 場面ずつの指紋。errs は部品が例外で止まった場面の数で、"
    + "割る前から同じく止まる（3D は焼いた表の厚さが NaN → null の答えなど。止まり方も指紋に入れて比べる）";
  fs.writeFileSync(CASES, JSON.stringify({ about, ...now }, null, 1) + "\n");
  console.log(`書き直した: ${path.relative(REPO, CASES)}`);
}
const want = JSON.parse(fs.readFileSync(CASES, "utf8"));
const bad = [];
const cmp = (name, a, b) => {
  if (!b) { bad.push(`${name}: 事例の表に無い`); return; }
  for (const k of Object.keys(a)) {
    if (k !== "fp" && a[k] !== b[k]) bad.push(`${name}: ${k} が ${b[k]} → ${a[k]}`);
  }
  (a.fp || []).forEach((x, i) => { if (x !== (b.fp || [])[i]) bad.push(`${name}: ${i + 1} 組目の指紋が違う`); });
  if ((a.fp || []).length !== (b.fp || []).length) bad.push(`${name}: 組の数が ${(b.fp || []).length} → ${(a.fp || []).length}`);
};
const said = [];
if (now.charts) {
  for (const [k, v] of Object.entries(now.charts)) cmp(`グラフ ${k}`, v, (want.charts || {})[k]);
  for (const k of Object.keys(want.charts || {})) if (!now.charts[k]) bad.push(`グラフ ${k}: 今は描かない`);
  const svg = Object.values(now.charts).reduce((a, v) => a + v.svg, 0), runs = Object.values(now.charts).reduce((a, v) => a + v.runs, 0);
  const errs = Object.values(now.charts).reduce((a, v) => a + v.errs, 0);
  // 事例が空回りしていない（グラフを描いた・止まらない）
  if (svg < runs / 2 || errs) bad.push(`グラフの事例が空回り（描いた ${svg} / ${runs}・例外 ${errs}）`);
  said.push(`グラフ ${runs} 回〈描いた ${svg}〉`);
}
if (now.scene3d) {
  const x = now.scene3d;
  cmp("3D", x, want.scene3d);
  if (x.scenes < 100 || x.nodes < x.scenes * 20 || x.errs > x.scenes / 10) bad.push(`3D の事例が空回り（${x.scenes} 場面・${x.nodes} 個・例外 ${x.errs}）`);
  said.push(`3D ${x.scenes} 場面〈${x.nodes} 個・前から止まる ${x.errs}〉`);
}
if (now.join) {
  cmp("結合の欄", now.join, want.join);
  if (now.join.lines < now.join.scenes * 5) bad.push(`結合の欄の事例が空回り（${now.join.lines} 行）`);
  said.push(`結合の欄 ${now.join.scenes} 場面〈${now.join.lines} 行〉`);
}
for (const x of bad) console.error(x);
console.log(bad.length ? `parts の確かめ: ${bad.length} 件ちがう` : `OK（parts の確かめ・${said.join("・")}）`);
process.exit(bad.length ? 1 : 0);
