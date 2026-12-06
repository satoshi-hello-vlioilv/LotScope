/* 画面の JS の名と読み込み順の門（版 3.145.0。採点「画面の JS の作り」program/tools/ui-proposals/2026-12-js.json の案 G）。

    node program/tools/js-names.mjs            表（公開名の登録）と、決まりに反した所を出す
    node program/tools/js-names.mjs --check    門: 決まりに反した所があるか、表が program/tests/fixtures/js_names.json の table と違えば終了コード 1
    node program/tools/js-names.mjs --write    表を今の形で書き直す（名を足した・消した・置き場を移したときに、同じ commit で）
    node program/tools/js-names.mjs --scope-cases       スコープを解く部品 js-scope.mjs を事例の表 program/tests/fixtures/js_scope_cases.json で確かめる
    node program/tools/js-names.mjs --browser-globals   本物の Chromium の window の名を集めて browser_globals.json を書き直す（Playwright が要る）

  画面の JS（program/app/static/js）はクラシックのスクリプトで、ファイルの間は名でつながる（window.X = で置き、ほかのファイルが X か
  window.X で使う。共有の名前空間 window.TPA の中の名も）。名の書き違い・読み込みの順の取り違え・名の衝突は、今まで画面を動かすまで
  分からなかった（版 3.144.0 まで、app.js の moveTo が無い名 opts を使っていた）。この門は、構文を読んで静的に止める。

  頁の模型（PAGES。どのファイルをどの順で読むか）:
    - index.html … 中のスクリプト（{{ … }} を null に替えて読む）と script src を書いた順。dashboard-drill.js は dashboard.js が遅れて読む
      （DYNAMIC。親のファイルにそのファイル名の字があることを確かめる）ので、頁の最後に足す。
    - lotdsp_link.html … 別の頁（index.html の名と混ぜない）
    - explain3d.js … app.js が import(window.EXPLAIN3D_URL) で読む ES モジュール。大域に名を置かない。export の名と、受け手（import の
      then の引数・それを入れた先・その関数を await した名）が使う名を突き合わせる
  決まり（どれかに反すると --check が落ちる）:
    1. 裸の名はブラウザの名（browser_globals.json と BROWSER_EXTRA）か、その頁のどこかが置く名（typeof の後ろでも。置く所の無い名を
       typeof で確かめる所は、いつも undefined の黙った枝になる）
    2. window.X を読む・呼ぶなら、X はブラウザの名か、その頁のどこかが置く名
    3. TPA.x（window.TPA.x も）を読むなら、x は shared.js の window.TPA = {…} の鍵か、TPA.x = で置く名。TPA.x が中身の決まった
       物の字（{…}）で置かれていれば、TPA.x.y の y はその鍵か TPA.x.y = で置く名
    4. 読み込み時（関数の外。すぐ呼ぶ関数の本体も）に使う名は、前に読むファイル（か同じファイル）が読み込み時に置く
    5. 2 つ以上のファイルが置く名は SHARED（理由つき）だけ。SHARED に書いたのに重なっていない名も落とす（古い例外を残さない）
    6. クラシックのスクリプトの頭の宣言（共有の大域に入る）は、ほかのファイルの頭の宣言・置く名とぶつからない。数は表に出す
    7. 評価関数（program/tools の .mjs）が page.evaluate・waitForFunction・$eval・$$eval・evaluateHandle・addInitScript に渡す関数の
       中の自由な名は、ブラウザの名か、頁が置く名（1・2・3 と同じ決まりで window.X・TPA.x も見る）。関数は頁へ字で送られるので、
       評価関数の側の名（閉包）は届かない
    8. どの頁にも入らないファイル（読み忘れ）は落とす
    9. app.js がほかへ渡す口 TPA.app の鍵は、どれも画面の JS か評価関数が使う（使われない口を残さない。口を増やすのは使う所と一緒に）
  取りこぼす種類（静的に見えない。門は止めない。目録 test_catalog.json の guards にも書く）: window[名]・TPA[名] の計算した名・字の中の名
  （innerHTML の onclick など。index.html に中の書き手は 0）・字で渡す page.evaluate（評価関数は app の名を字の evaluate で使わない決まり）・
  読み込み時に呼ぶ関数（init など）の中の使い方（関数の中＝遅い使い方と見る）・window.X = (M) => {…} の作り手を、置いたファイルより
  後で呼ぶ順（master.js が読み込み時に呼ぶ master-*.js の作り手）。
  スコープは js-scope.mjs が解く（構文は写した acorn 8.18.0）。 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { analyse, parse, isModule } from "./js-scope.mjs";

const TOOLS = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(TOOLS, "..", "..");
const JS = path.join(REPO, "program", "app", "static", "js");
const FIXTURE = path.join(REPO, "program", "tests", "fixtures", "js_names.json");
const BROWSER = path.join(REPO, "program", "tests", "fixtures", "browser_globals.json");

// 試験が中身を差し替えて見る（{repo からの道: 字}。tests/test_js_names.py の変異が使う）
const OVERRIDE = process.env.TPA_JS_NAMES_OVERRIDE ? JSON.parse(fs.readFileSync(process.env.TPA_JS_NAMES_OVERRIDE, "utf8")) : {};
const read = (abs) => {
  const rel = path.relative(REPO, abs).split(path.sep).join("/");
  return Object.hasOwn(OVERRIDE, rel) ? OVERRIDE[rel] : fs.readFileSync(abs, "utf8");
};

/** 頁の模型: 頁の型 → その頁が読むファイルの並び（中のスクリプトは "<頁>#n"） */
const PAGES = { index: "program/app/templates/index.html", lotdsp_link: "program/app/templates/lotdsp_link.html", splash: "desktop/splash/index.html" };
/** 遅れて読むファイル: 親のファイルが字で名を持つ。頁の最後に読む物と見る */
const DYNAMIC = { "dashboard-drill.js": { page: "index", parent: "dashboard.js", why: "明細の分析の窓を初めて開くときに dashboard.js が script を足して読む" } };
/** ES モジュール: 中のスクリプトが置く URL の名 → ファイル（受け手の名を突き合わせる） */
const MODULES = { "explain3d.js": { page: "index", url: "EXPLAIN3D_URL", consumer: "app.js" } };
/** ブラウザの名の表（about:blank で集める）に出ない名 */
const BROWSER_EXTRA = { ClipboardItem: "安全な文脈（https・localhost・窓）でだけ在る。about:blank で集める表には出ない" };
/** 2 つ以上の所が置く名（決まり 5 の例外） */
const SHARED = {
  __tpaQuitting: "終わるときの印。app.js（終了の窓・終了の取り消し）と lotlist-profile.js（表示の設定の読み込み直しで頁を開き直す前）が立てる",
  TPA_UI_PROFILE: "表示の設定の全員の既定。index.html の中のスクリプトが初めの値を置き、lotlist-profile.js・lotlist.js が保存・読み直しで置き直す",
  "TPA.me": "いまの人。app.js が起動で、master.js が人を直した後に置き直す",
};
/** 評価関数が頁に送る関数を受け取る呼び出し */
const EVAL_CALLS = new Set(["evaluate", "waitForFunction", "$eval", "$$eval", "evaluateHandle", "addInitScript"]);

const rel = (abs) => path.relative(REPO, abs).split(path.sep).join("/");

function pageModel(page) {
  const html = read(path.join(REPO, PAGES[page]));
  const items = [];
  const re = /<script\b([^>]*)>([\s\S]*?)<\/script>/g;
  let m, n = 0;
  while ((m = re.exec(html))) {
    const src = m[1].match(/filename='js\/([^']+)'/);
    if (src) items.push({ file: src[1], code: read(path.join(JS, src[1])) });
    else if (m[2].trim()) {
      n += 1;
      const line = html.slice(0, m.index).split("\n").length;
      items.push({ file: `${path.basename(PAGES[page])}#${n}`, line, code: m[2].replace(/\{\{[\s\S]*?\}\}/g, "null").replace(/\{%[\s\S]*?%\}/g, "") });
    }
  }
  for (const [f, d] of Object.entries(DYNAMIC)) if (d.page === page) items.push({ file: f, code: read(path.join(JS, f)), dynamic: d });
  return items;
}

/** 1 つのファイルの置く名・使う名（決まり 1〜4 の材料） */
function facts(file, code) {
  const a = analyse(code, "script");
  const place = [], use = [], tpaPlace = [], tpaUse = [], tpaShapes = {};
  for (const r of a.free) use.push({ name: r.name, line: r.line, late: r.late, typeof: !!r.typeof, write: !!r.write, how: "bare" });
  for (const c of a.chains) {
    const win = c.base === "window" || c.alias === "window";
    const tpa = !win && c.base === "TPA" ? c.path : win && c.path[0] === "TPA" ? c.path.slice(1) : null;
    if (win && c.path.length && (c.path[0] !== "TPA" || c.path.length === 1)) {
      const name = c.path[0];
      if (c.write && c.path.length === 1) place.push({ name, line: c.line, late: c.late });
      else use.push({ name, line: c.line, late: c.late, write: false, typeof: false, how: "window" });
    }
    // window.TPA.x を読む・置くのは、window.TPA を読むこと（TPA が置かれる前なら TypeError）
    if (win && c.path[0] === "TPA" && c.path.length > 1) use.push({ name: "TPA", line: c.line, late: c.late, write: false, typeof: false, how: "window" });
    if (tpa && tpa.length) {
      if (c.write && tpa.length === 1) tpaPlace.push({ name: tpa[0], line: c.line });
      else if (c.write && tpa.length === 2) tpaPlace.push({ name: `${tpa[0]}.${tpa[1]}`, line: c.line });
      else tpaUse.push({ path: tpa, line: c.line });
    }
  }
  // window.TPA = {…}・TPA.x = {…}: 鍵の形（決まり 3）
  walk(a.ast, (n) => {
    if (n.type !== "AssignmentExpression" || n.right.type !== "ObjectExpression") return;
    const t = chainText(n.left);
    const keys = n.right.properties.filter((p) => p.type === "Property" && !p.computed).map((p) => p.key.name ?? String(p.key.value));
    if (t === "window.TPA") {
      keys.forEach((k) => tpaPlace.push({ name: k, line: n.loc.start.line }));
      n.right.properties.forEach((p) => { if (p.type === "Property" && !p.computed && p.value.type === "ObjectExpression") tpaShapes[p.key.name ?? p.key.value] = shapeKeys(p.value); });
    } else if (t && /^(?:window\.)?TPA\.\w+$/.test(t)) tpaShapes[t.replace(/^(?:window\.)?TPA\./, "")] = keys;
  });
  // 置く名のうち、頭の宣言（クラシックのスクリプトの共有の大域）
  const top = a.sourceType === "script" ? [...a.top.keys()] : [];
  return { file, ast: a.ast, top, place, use, tpaPlace, tpaUse, tpaShapes };
}
const shapeKeys = (obj) => obj.properties.filter((p) => p.type === "Property" && !p.computed).map((p) => p.key.name ?? String(p.key.value));
function chainText(n) {
  if (n.type === "Identifier") return n.name;
  if (n.type === "MemberExpression" && !n.computed && n.property.type === "Identifier") { const o = chainText(n.object); return o && `${o}.${n.property.name}`; }
  return null;
}
/** 構文の木をたどる。f が "skip" を返した節の下には入らない */
function walk(n, f) {
  if (!n || typeof n.type !== "string") return;
  if (f(n) === "skip") return;
  for (const k of Object.keys(n)) {
    if (k === "loc") continue;
    const v = n[k];
    if (v && typeof v === "object") for (const c of Array.isArray(v) ? v : [v]) if (c && typeof c.type === "string") walk(c, f);
  }
}

function browserNames() {
  const names = new Set(JSON.parse(fs.readFileSync(BROWSER, "utf8")).names);
  Object.keys(BROWSER_EXTRA).forEach((n) => names.add(n));
  return names;
}

/** 頁ごとに決まり 1〜6 を見る → { table, errors } */
function placements(page) {
  const items = pageModel(page).map((it) => ({ ...it, f: facts(it.file, it.code) }));
  const placed = new Map();    // 名 → [{ file, order, late }]
  const tpa = new Map();       // TPA の名 → [file]
  const shapes = {};
  items.forEach((it, order) => {
    const add = (name, late) => { if (!placed.has(name)) placed.set(name, []); placed.get(name).push({ file: it.file, order, late }); };
    it.f.top.forEach((n) => add(n, false));
    it.f.place.forEach((p) => add(p.name, p.late));
    it.f.tpaPlace.forEach((p) => { if (!tpa.has(p.name)) tpa.set(p.name, new Set()); tpa.get(p.name).add(it.file); });
    Object.assign(shapes, it.f.tpaShapes);
  });
  return { page, items, placed, tpa, shapes };
}
/** 2 つ以上の頁で読むファイル（shared.js）は、どれかの頁で置く名を使ってよい（ほかの頁では無い時の枝を持つ部品） */
function checkPage(P, all, browser, errors) {
  const { page, items, shapes } = P;
  let { placed, tpa } = P;
  const err = (it, line, msg) => errors.push(`${page}: ${it.file}${line ? `:${line}` : ""} ${msg}`);
  items.forEach((it, order) => {
    const many = Object.values(all).filter((Q) => Q.items.some((x) => x.file === it.file)).length > 1;
    ({ placed, tpa } = many ? union(Object.values(all).filter((Q) => Q.items.some((x) => x.file === it.file)), P) : P);
    for (const u of it.f.use) {
      if (u.write && u.how === "bare") {
        if (!browser.has(u.name) && !placed.has(u.name)) err(it, u.line, `宣言の無い名 ${u.name} に代入している（暗黙の大域）`);
        continue;
      }
      if (browser.has(u.name)) continue;
      const by = placed.get(u.name);
      if (!by) { err(it, u.line, `${u.how === "window" ? `window.${u.name}` : u.name} を置く所が頁に無い${u.typeof ? "（typeof で確かめても、いつも undefined の黙った枝）" : ""}`); continue; }
      // ほかの頁だけが置く名を window.X で読むのは、この頁では無い時の枝（undefined を受ける）。裸の名は落ちるので見る
      if (u.how === "window" && by.every((p) => p.other)) continue;
      if (!u.late && !it.dynamic && !by.some((p) => !p.late && (p.order < order || p.file === it.file))) {
        err(it, u.line, `${u.name} を読み込み時に使うが、前に読むファイルが読み込み時に置いていない（置く所: ${[...new Set(by.map((p) => p.file))].join("・")}）`);
      }
    }
    for (const u of it.f.tpaUse) checkTpa(u.path, tpa, shapes, (msg) => err(it, u.line, msg));
  });
  ({ placed, tpa } = P);
  // 決まり 5・6: 置く名の重なり
  const shared = new Set();
  for (const [name, by] of placed) {
    const files = [...new Set(by.map((p) => p.file))];
    if (files.length > 1) {
      if (Object.hasOwn(SHARED, name)) shared.add(name);
      else errors.push(`${page}: ${name} を ${files.join("・")} が置く（決まり 5。重なりは SHARED に理由つきで書く）`);
    }
  }
  for (const [name, files] of tpa) if (files.size > 1) { if (Object.hasOwn(SHARED, `TPA.${name}`)) shared.add(`TPA.${name}`); else errors.push(`${page}: TPA.${name} を ${[...files].join("・")} が置く（決まり 5）`); }
  const table = {
    order: items.map((it) => it.file),
    globals: Object.fromEntries(items.filter((it) => it.f.top.length).map((it) => [it.file, it.f.top.length])),
    names: Object.fromEntries([...placed]
      .filter(([name, by]) => !by.every((p) => items[p.order].f.top.includes(name)) || isUsedElsewhere(name, items))
      .map(([name, by]) => [name, [...new Set(by.map((p) => p.file))]]).sort(([a], [b]) => (a < b ? -1 : 1))),
    tpa: Object.fromEntries([...tpa].map(([k, v]) => [k, [...v].sort()]).sort(([a], [b]) => (a < b ? -1 : 1))),
  };
  return { table, placed, tpa, shapes, shared, items };
}
/** 頁の置く名を合わせる（自分の頁の順を先に。ほかの頁の名は遅い置き方と見る） */
function union(Ps, own) {
  const placed = new Map([...own.placed].map(([k, v]) => [k, [...v]]));
  const tpa = new Map([...own.tpa].map(([k, v]) => [k, new Set(v)]));
  for (const Q of Ps) if (Q !== own) {
    for (const [k, v] of Q.placed) if (!placed.has(k)) placed.set(k, v.map((p) => ({ ...p, order: Infinity, late: true, other: Q.page })));
    for (const [k, v] of Q.tpa) if (!tpa.has(k)) tpa.set(k, new Set(v));
  }
  return { placed, tpa };
}
/** 頭の宣言の名は、ほかのファイルが使うときだけ表に出す（app.js の 195 を全部は並べない） */
function isUsedElsewhere(name, items) {
  const owner = items.find((it) => it.f.top.includes(name));
  return items.some((it) => it !== owner && it.f.use.some((u) => u.name === name));
}
function checkTpa(p, tpa, shapes, bad) {
  const [m, k] = p;
  if (!tpa.has(m)) return bad(`TPA.${m} は TPA に無い（shared.js の window.TPA = {…} の鍵か TPA.${m} = で置く）`);
  if (k && shapes[m] && !shapes[m].includes(k) && !tpa.has(`${m}.${k}`)) bad(`TPA.${m}.${k} は TPA.${m} に無い（鍵: ${shapes[m].join("・")}）`);
}

/** 決まり 6: 頭の宣言がほかのファイルの頭の宣言・置く名とぶつからない */
function checkTopClash(page, items, errors) {
  const seen = new Map();
  for (const it of items) for (const n of it.f.top) {
    if (seen.has(n) && seen.get(n) !== it.file) errors.push(`${page}: 頭の宣言 ${n} が ${seen.get(n)} と ${it.file} でぶつかる（クラシックのスクリプトは大域を共有する）`);
    seen.set(n, it.file);
  }
  for (const it of items) for (const p of it.f.place) if (seen.has(p.name) && seen.get(p.name) !== it.file) errors.push(`${page}: ${it.file}:${p.line} が window.${p.name} を置くが、${seen.get(p.name)} の頭の宣言と同じ名`);
}

/** ES モジュール: export と受け手の名 */
function checkModules(pages, errors) {
  const out = {};
  for (const [file, d] of Object.entries(MODULES)) {
    const code = read(path.join(JS, file));
    if (!isModule(code)) { errors.push(`${file} は ES モジュールでない（MODULES）`); continue; }
    const a = analyse(code, "module");
    const leaks = a.free.filter((r) => r.write).map((r) => r.name);
    if (leaks.length) errors.push(`${file} が大域に書く: ${leaks.join("・")}`);
    const consumer = read(path.join(JS, d.consumer));
    const uses = moduleUses(parse(consumer, "script"), d.url, consumer);
    if (!uses.size) errors.push(`${d.consumer} に import(window.${d.url}) の受け手が見つからない（MODULES）`);
    const missing = [...uses].filter((u) => !a.exports.includes(u));
    if (missing.length) errors.push(`${d.consumer} が ${file} の ${missing.join("・")} を使うが export に無い（export: ${a.exports.join("・")}）`);
    if (!pages[d.page].placed.has(d.url)) errors.push(`${d.page}: ${d.url} を置く所が無い（${file} を読めない）`);
    out[file] = { exports: [...a.exports].sort(), used: [...uses].sort() };
  }
  return out;
}
/** import(window.URL).then((m) => …) の m・それを入れた先（explain.mod = m）・それを返す関数を await した名 が使う属性の名 */
function moduleUses(ast, url, code) {
  const holders = new Set(), fns = new Set(), uses = new Set();
  walk(ast, (n) => {
    if (n.type !== "CallExpression" || n.callee.type !== "MemberExpression" || n.callee.property.name !== "then") return;
    const imp = n.callee.object;
    if (imp.type !== "ImportExpression" || chainText(imp.source) !== `window.${url}`) return;
    const cb = n.arguments[0];
    if (!cb || !cb.params[0] || cb.params[0].type !== "Identifier") return;
    const pn = cb.params[0].name;
    walk(cb.body, (x) => {
      if (x.type === "AssignmentExpression" && x.right.type === "Identifier" && x.right.name === pn) holders.add(chainText(x.left));
      if (x.type === "MemberExpression" && !x.computed && chainText(x.object) === pn) uses.add(x.property.name);
    });
  });
  walk(ast, (n) => {   // その import を含む関数の名
    if (n.type === "FunctionDeclaration" && code.slice(n.start, n.end).includes(`import(window.${url})`)) fns.add(n.id.name);
  });
  // その関数を await した名: 宣言にいちばん近い関数の中だけを見る（同じ名の別の変数を拾わない）
  const awaited = (n) => n.type === "VariableDeclarator" && n.init && n.init.type === "AwaitExpression" && n.init.argument.type === "CallExpression"
    && n.init.argument.callee.type === "Identifier" && fns.has(n.init.argument.callee.name) && n.id.type === "Identifier";
  const inner = (fnode, f) => walk(fnode.body, (n) => { if (n !== fnode.body && /Function/.test(n.type)) return "skip"; return f(n); });
  walk(ast, (fnode) => {
    if (!/Function/.test(fnode.type)) return;
    const names = new Set();
    inner(fnode, (n) => { if (awaited(n)) names.add(n.id.name); });
    if (names.size) walk(fnode.body, (n) => { if (n.type === "MemberExpression" && !n.computed && names.has(chainText(n.object))) uses.add(n.property.name); });
  });
  walk(ast, (n) => {
    if (n.type === "MemberExpression" && !n.computed && holders.has(chainText(n.object))) uses.add(n.property.name);
  });
  return uses;
}

/** 決まり 7: 評価関数が頁へ送る関数の中の名 */
function checkTools(pages, browser, errors) {
  const Ps = Object.values(pages);
  const known = new Set(Ps.flatMap((P) => [...P.placed.keys()]));
  const tpa = new Map(Ps.flatMap((P) => [...P.tpa]));
  const shapes = Object.assign({}, ...Ps.map((P) => P.shapes).reverse());
  const used = new Map();
  for (const f of fs.readdirSync(TOOLS).filter((x) => x.endsWith(".mjs")).sort()) {
    const code = read(path.join(TOOLS, f));
    let ast;
    try { ast = parse(code, "module"); } catch (e) { errors.push(`program/tools/${f}: 読めない（${e.message}）`); continue; }
    // 頁へ送る関数（evaluate などの引数の関数）。その本が頁に置く名（window.__x =）は、その本の中では使ってよい
    const sent = [];
    walk(ast, (n) => {
      if (n.type !== "CallExpression" || n.callee.type !== "MemberExpression" || !EVAL_CALLS.has(n.callee.property.name)) return;
      for (const arg of n.arguments) {
        if (arg.type !== "FunctionExpression" && arg.type !== "ArrowFunctionExpression") continue;
        sent.push({ fx: facts(`program/tools/${f}`, `(${code.slice(arg.start, arg.end)});`), line0: arg.loc.start.line - 1 });
      }
    });
    const own = new Set(sent.flatMap(({ fx }) => fx.place.map((p) => p.name)));
    for (const { fx, line0 } of sent) {
      {
        const bad = (line, msg) => errors.push(`program/tools/${f}:${line + line0} ${msg}`);
        for (const u of fx.use) {
          if (browser.has(u.name) || own.has(u.name) || (u.how === "window" && u.name.startsWith("__"))) continue;   // window.__x は評価関数・案の名
          if (!known.has(u.name)) { if (!u.write) bad(u.line, `頁へ送る関数が ${u.how === "window" ? `window.${u.name}` : u.name} を使うが、頁に置く所が無い（決まり 7）`); continue; }
          if (!used.has(u.name)) used.set(u.name, new Set());
          used.get(u.name).add(f);
        }
        for (const u of fx.tpaUse) {
          checkTpa(u.path, tpa, shapes, (msg) => bad(u.line, msg));
          if (u.path[0] === "app" && u.path[1]) { const k = `TPA.app.${u.path[1]}`; if (!used.has(k)) used.set(k, new Set()); used.get(k).add(f); }
        }
      }
    }
  }
  return Object.fromEntries([...used].map(([k, v]) => [k, [...v].sort()]).sort(([a], [b]) => (a < b ? -1 : 1)));
}

/** 決まり 8: どの頁にも入らないファイル */
function checkOrphans(pages, errors) {
  const inPage = new Set(Object.values(pages).flatMap((P) => P.items.map((it) => it.file)));
  Object.keys(MODULES).forEach((f) => inPage.add(f));
  for (const f of fs.readdirSync(JS).filter((x) => x.endsWith(".js"))) if (!inPage.has(f)) errors.push(`${f} はどの頁にも入らない（PAGES・DYNAMIC・MODULES に書く）`);
  for (const [f, d] of Object.entries(DYNAMIC)) {
    let has = false;   // 字（"…"・`…`）の中に名があるか（注の中だけでは読まない）
    walk(parse(read(path.join(JS, d.parent))), (n) => { if ((n.type === "Literal" && typeof n.value === "string" && n.value.includes(f)) || (n.type === "TemplateElement" && n.value.cooked.includes(f))) has = true; });
    if (!has) errors.push(`DYNAMIC の ${f} を ${d.parent} が読まない（親のファイルの字に名が無い）`);
  }
}

export function run() {
  const browser = browserNames();
  const errors = [];
  const all = Object.fromEntries(Object.keys(PAGES).map((p) => [p, placements(p)]));
  const pages = {};
  for (const p of Object.keys(PAGES)) {
    pages[p] = checkPage(all[p], all, browser, errors);
    checkTopClash(p, pages[p].items, errors);
  }
  const usedShared = new Set(Object.values(pages).flatMap((P) => [...P.shared]));
  for (const k of Object.keys(SHARED)) if (!usedShared.has(k)) errors.push(`SHARED の ${k} は、もう 2 つ以上の所が置いていない（古い例外を消す）`);
  const modules = checkModules(pages, errors);
  const tools = checkTools(pages, browser, errors);
  checkOrphans(pages, errors);
  // 決まり 9: TPA.app の口は、どれも使われる
  const appKeys = pages.index.shapes.app || [];
  const usedApp = new Set([...Object.keys(tools).filter((k) => k.startsWith("TPA.app.")).map((k) => k.slice(8)),
    ...Object.values(pages).flatMap((P) => P.items.flatMap((it) => it.f.tpaUse.filter((u) => u.path[0] === "app" && u.path[1]).map((u) => u.path[1])))]);
  for (const k of appKeys) if (!usedApp.has(k)) errors.push(`TPA.app.${k} はどこも使わない（決まり 9。使わない口は消す）`);
  const table = { pages: Object.fromEntries(Object.entries(pages).map(([k, v]) => [k, v.table])), modules, tools };
  return { table, errors };
}

async function browserGlobals() {
  // Playwright の探し方は評価関数（ui-harness.mjs）と同じ npm root -g。ui-harness.mjs を import すると ui-all.mjs が評価関数の本と見て流すので、写す
  const { createRequire } = await import("node:module");
  const { execSync } = await import("node:child_process");
  const { chromium } = createRequire(import.meta.url)(path.join(execSync("npm root -g").toString().trim(), "playwright"));
  const b = await chromium.launch();
  const p = await b.newPage();
  const names = await p.evaluate(() => { const s = new Set(); for (let o = window; o; o = Object.getPrototypeOf(o)) Object.getOwnPropertyNames(o).forEach((n) => s.add(n)); return [...s].sort(); });
  await b.close();
  fs.writeFileSync(BROWSER, JSON.stringify({ about: "本物の Chromium（Playwright）の about:blank の window と、その原型の鎖の名。js-names.mjs --browser-globals が書く", names }, null, 0) + "\n");
  console.log(`browser_globals.json: ${names.length}`);
}

/** 事例の表 → 合わなかった事例の字の並び */
export function scopeCases(file = path.join(REPO, "program", "tests", "fixtures", "js_scope_cases.json")) {
  const bad = [];
  const uniq = (xs) => [...new Set(xs)].sort();
  for (const c of JSON.parse(read(file)).cases) {
    let a;
    try { a = analyse(c.code, c.module ? "module" : "script"); } catch (e) { bad.push(`${c.why}: 読めない（${e.message}）`); continue; }
    const free = uniq(a.free.filter((r) => !r.typeof).map((r) => r.name));
    const tof = uniq(a.free.filter((r) => r.typeof).map((r) => r.name)).filter((n) => !free.includes(n));
    const same = (x, y) => JSON.stringify(x) === JSON.stringify(y);
    if (!same(free, c.free)) bad.push(`${c.why}: free ${JSON.stringify(free)}（答え ${JSON.stringify(c.free)}）`);
    if (c.typeof && !same(tof, c.typeof)) bad.push(`${c.why}: typeof ${JSON.stringify(tof)}（答え ${JSON.stringify(c.typeof)}）`);
    for (const [n, late] of Object.entries(c.late || {})) {
      const got = uniq(a.free.filter((r) => r.name === n).map((r) => String(r.late)));
      if (!same(got, [String(late)])) bad.push(`${c.why}: ${n} の late ${got.join("・")}（答え ${late}）`);
    }
    if (c.chains) {
      const got = a.chains.map((x) => ({ base: x.base, path: x.path, write: x.write, alias: x.alias, late: x.late }));
      if (!same(got, c.chains)) bad.push(`${c.why}: chains ${JSON.stringify(got)}（答え ${JSON.stringify(c.chains)}）`);
    }
  }
  return bad;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const mode = process.argv[2] || "";
  if (mode === "--browser-globals") await browserGlobals();
  else if (mode === "--scope-cases") {
    const bad = scopeCases();
    bad.forEach((b) => console.log(`✗ ${b}`));
    console.log(bad.length ? `js-scope の事例: FAILED（${bad.length} 件）` : "js-scope の事例: OK");
    if (bad.length) process.exitCode = 1;
  }
  else {
    const { table, errors } = run();
    const fixture = fs.existsSync(FIXTURE) ? JSON.parse(fs.readFileSync(FIXTURE, "utf8")) : {};
    if (mode === "--write") {
      fs.writeFileSync(FIXTURE, JSON.stringify({ about: fixture.about || "", table }, null, 1) + "\n");
      console.log(`書き直した: ${rel(FIXTURE)}`);
    }
    errors.forEach((e) => console.log(`✗ ${e}`));
    const same = JSON.stringify(fixture.table) === JSON.stringify(table);
    if (mode !== "--write" && !same) console.log(`✗ 表が ${rel(FIXTURE)} と違う（名を足した・消した・置き場を移したら --write で書き直し、差分を読む）`);
    if (!mode) console.log(JSON.stringify(table, null, 1));
    console.log(errors.length || (!same && mode !== "--write") ? `js-names: FAILED（${errors.length} 件${same ? "" : "・表が違う"}）` : "js-names: OK");
    if (mode === "--check" && (errors.length || !same)) process.exitCode = 1;
  }
}
