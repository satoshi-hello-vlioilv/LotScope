/* 画面の JS のどこを評価関数が通ったかを測る道具（版 3.146.0。採点「画面の JS の長い関数」program/tools/ui-proposals/2026-12-jsfn.json の
   案 F・first_fixes 1・2・7）。割る前と後で「通りが下がらない」を数で見るため、と、評価関数が通らない枝を差分の試験で補うため。

   取り方（ui-harness.mjs の newPage が、TPA_JS_COVERAGE=フォルダ のとき covAttach を呼ぶ）:
   - 頁を読む前に V8 の Profiler を始める（startPreciseCoverage の callCount・detailed）。始める前に組んだ関数は枝の範囲を持たず、
     関数の単位の回数しか取れない（版 3.145.0 の作り手の測りの誤り。採点の係が見つけた）
   - static/js の字の末尾に、読むたびに違う注を足して出す（位置は替わらない）。同じ字を読み直すと V8 が前に組んだ写しを使い、
     Profiler を始めた後でも枝の範囲が消える（手元の Chromium で、読み直しの後の取り出しが isBlockCoverage: false になった）
   - 取り出し（takePreciseCoverage。取り出すと数は 0 に戻る）: 頁を移る前（Playwright の goto・reload などを包む。移った後では前の文書の数が消える。
     頁の中から移る所の前の分は取れず、その回数を lost に出す）・状態をたどる walk の状態ごと・page.close と launch の close の前。通ったか（1 回以上）を字の位置ごとに足し合わせ、閉じるときにフォルダへ書く
   - 枝の範囲を持たない関数（isBlockCoverage: false）が 1 回以上呼ばれたら、本体の字に足さず「分からない」に数える。数えるときに、
     中に枝の無い関数（1 行の関数など。V8 が枝の範囲を付けないことがある）は関数の回数がそのまま正しいので通ったと見て、中に枝のある物だけを
     noblock に出す。頁を離れるとき（pagehide など）に動く関数は、移る前に取り出した後に消えかけの前の文書で動くので、枝の範囲の無いまま
     返ってくる（ui-all の通しで shared.js の save とその中の呼び返しの 2 つ。数秒ごとの時計の app.js の beat〈心拍〉も、取り出した後に
     消えかけの文書で時計が動いた回だけ出る。分からないに数え、通ったとは数えない）。それより多く出たら
     取り方の崩れを疑う（js-coverage-check.mjs の変異「写しを使う読み直し」がこの形）。配った字とリポジトリの字が違うファイルは mismatch に書き、数えない

   出す物（node program/tools/js-coverage.mjs フォルダ [--fn 道#名]… [--lines 道:始め-終わり]… [--json 出力]）:
   - ファイルごと: 枝（下の BRANCHES）の数・通った数・分からない数、空白でない字の通った割合
   - 長い関数（js-fn-metrics.mjs の 150 行以上。例外も）ごと: 枝の数・通った数
   - --fn: その関数の通らない枝の行と種類。--lines: 行の範囲の枝と字の割合（割った後に名と位置が替わるので、元の行の範囲で比べる）
   枝は構文から数える（V8 の範囲は数が親と同じ所を省くので、取り出しごとに数が替わり分母にならない）。枝の頭の字が通ったら通った枝。
   確かめは js-coverage-check.mjs（作り物の頁で、if の鎖の 1 つだけ通す・読み直し・移る前の取り出しと、その 3 つの変異） */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { parse, isModule } from "./js-scope.mjs";
import { allFunctions, LONG } from "./js-fn-metrics.mjs";

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
export const JS_DIR = "program/app/static/js";
/** 配った static/js の URL → リポジトリの道 */
export const relOf = (url) => {
  const m = String(url).match(/\/static\/js\/([^?#]+\.js)(?:[?#]|$)/);
  return m ? `${JS_DIR}/${m[1]}` : null;
};

// ---- 取り出しを足し合わせる ----

/** 足し合わせの入れ物。files: {道: {hit: Uint8Array(字の数), unknown: Uint8Array}}・noblock: {道: 呼ばれたのに枝の範囲を持たない関数の数} */
export const newAcc = () => ({ files: {}, noblock: {}, noblockAt: [], takes: 0, lost: 0, mismatch: [] });

function fileOf(acc, rel, length) {
  return (acc.files[rel] ||= { hit: new Uint8Array(length), unknown: new Uint8Array(length) });
}

/** 1 回の取り出し（takePreciseCoverage の result）を足す。lengthOf(道) はリポジトリの字の数 */
export function addTake(acc, result, lengthOf) {
  acc.takes++;
  for (const script of result) {
    const rel = relOf(script.url);
    if (!rel || acc.mismatch.includes(rel)) continue;
    const length = lengthOf(rel);
    if (length == null) continue;
    const f = fileOf(acc, rel, length);
    // 全部の関数の範囲を 1 つに並べ、入れ子の親を決める（内の範囲の数が外の数より先に立つ。関数の範囲も、外の関数の範囲の中の子）
    const ranges = [];
    for (const fn of script.functions) {
      fn.ranges.forEach((r, i) => {
        const blind = !fn.isBlockCoverage && i === 0;
        if (blind && r.count > 0) {
          acc.noblock[rel] = (acc.noblock[rel] || 0) + 1;
          if (!acc.noblockAt.some((x) => x.rel === rel && x.at === r.startOffset)) acc.noblockAt.push({ rel, at: r.startOffset, name: fn.functionName });
        }
        ranges.push({ s: Math.min(r.startOffset, length), e: Math.min(r.endOffset, length), count: r.count, blind, kids: [] });
      });
    }
    ranges.sort((a, b) => a.s - b.s || b.e - a.e);
    const stack = [], tops = [];
    for (const r of ranges) {
      while (stack.length && stack[stack.length - 1].e <= r.s) stack.pop();
      (stack.length ? stack[stack.length - 1].kids : tops).push(r);
      stack.push(r);
    }
    const paint = (r) => {
      if (r.blind) { if (r.count > 0) f.unknown.fill(1, r.s, r.e); return; }   // 本体の字に足さない（分からない）
      if (r.count > 0) {
        let at = r.s;
        for (const k of r.kids) { f.hit.fill(1, at, k.s); at = Math.max(at, k.e); }
        f.hit.fill(1, at, r.e);
      }
      r.kids.forEach(paint);
    };
    tops.forEach(paint);
  }
}

const toRuns = (a) => {
  const out = [];
  for (let i = 0; i < a.length; i++) if (a[i]) { const s = i; while (i < a.length && a[i]) i++; out.push([s, i]); }
  return out;
};

/** フォルダへ書く形（通った字の範囲の並び） */
export const serialize = (acc) => ({
  takes: acc.takes, lost: acc.lost, mismatch: acc.mismatch, noblock: acc.noblock, noblockAt: acc.noblockAt,
  files: Object.fromEntries(Object.entries(acc.files).map(([rel, f]) => [rel, { length: f.hit.length, hit: toRuns(f.hit), unknown: toRuns(f.unknown) }])),
});

/** フォルダの書いた物を全部足す → acc */
export function loadDir(dir) {
  const acc = newAcc();
  const files = fs.readdirSync(dir, { recursive: true }).filter((x) => /(^|[\\/])cov-[^\\/]*\.json$/.test(x));
  for (const x of files) {
    const d = JSON.parse(fs.readFileSync(path.join(dir, x), "utf8"));
    acc.takes += d.takes;
    acc.lost += d.lost || 0;
    for (const x of d.noblockAt || []) if (!acc.noblockAt.some((y) => y.rel === x.rel && y.at === x.at)) acc.noblockAt.push(x);
    for (const m of d.mismatch) if (!acc.mismatch.includes(m)) acc.mismatch.push(m);
    for (const [rel, n] of Object.entries(d.noblock)) acc.noblock[rel] = (acc.noblock[rel] || 0) + n;
    for (const [rel, v] of Object.entries(d.files)) {
      const f = fileOf(acc, rel, v.length);
      for (const [s, e] of v.hit) f.hit.fill(1, s, e);
      for (const [s, e] of v.unknown) f.unknown.fill(1, s, e);
    }
  }
  return { acc, parts: files.length };
}

// ---- 頁につなぐ（ui-harness.mjs の newPage と js-coverage-check.mjs が使う） ----

/** 頁を読む前に呼ぶ。source(道) はリポジトリの字（配った字と比べる）。opts は確かめの変異だけが使う
    （unique: false … 字を変えずに出す・navTake: false … 移る前に取り出さない・late: true … 読んだ後に Profiler を始める）。
    移る前の取り出しは、Playwright の goto・reload・goBack・goForward を包んで行う（頁を移る要求を route で止めている間は Chromium が
    takePreciseCoverage に答えず、要求を止めずに取り出すと手元の窓の速さでは前の文書がもう消えている。どちらも手元で試した）。
    頁の中から移る所（location.reload など。画面では lotlist-profile.js と shared.js の 2 か所）の前の分は取れないので、その回数を lost に数える
    （少なく数える向き。多くは数えない） */
export async function covAttach(page, source, opts = {}) {
  const { unique = true, navTake = true } = opts;
  const context = page.context();
  const acc = newAcc();
  const lengths = {};
  let seq = 0, started = false, navigating = 0, chain = Promise.resolve();
  const cdp = await context.newCDPSession(page);
  const take = () => (chain = chain.then(async () => {
    if (!started) return;
    try { addTake(acc, (await cdp.send("Profiler.takePreciseCoverage")).result, (rel) => lengths[rel] ?? null); } catch { /* 閉じた頁 */ }
  }));
  await context.route(/\/static\/js\/[^?#]+\.js/, async (route) => {
    const r = await route.fetch();
    const body = await r.text();
    const rel = relOf(route.request().url());
    const want = rel ? source(rel) : null;
    if (want != null) {
      lengths[rel] = want.length;
      if (body !== want && !acc.mismatch.includes(rel)) acc.mismatch.push(rel);
    }
    await route.fulfill({ response: r, body: unique ? `${body}\n// js-coverage ${++seq}\n` : body, headers: { ...r.headers(), "cache-control": "no-store" } });
  });
  if (navTake) {
    for (const k of ["goto", "reload", "goBack", "goForward"]) {
      const go = page[k].bind(page);
      page[k] = async (...a) => { await take(); navigating++; try { return await go(...a); } finally { navigating--; } };
    }
  }
  // 包んだ呼び出しの外で文書が替わった（前の文書の分を取りこぼした）回数。最初の読み込みは数えない。文書を読み終えた知らせで数える
  // （Runtime.executionContextsCleared は 1 回の移動で 2 度来た。# だけの移動では文書は替わらない）
  let documents = 0;
  page.on("domcontentloaded", () => { if (documents++ && !navigating) acc.lost++; });
  const start = async () => {
    await cdp.send("Profiler.enable");
    await cdp.send("Profiler.startPreciseCoverage", { callCount: true, detailed: true });
    started = true;
  };
  if (!opts.late) await start();
  const close = page.close.bind(page);
  page.close = async (o) => { await take(); return close(o); };
  return { acc, take, start, serialize: () => serialize(acc) };
}

// ---- 数える ----

/** 枝の種類と、その枝の頭の字の位置（通ったかを見る所） */
const head = (n) => (n.type === "BlockStatement" ? n.body[0]?.start ?? null : n.start);
export function branches(code) {
  const ast = parse(code, isModule(code) ? "module" : "script");
  const out = [];
  const add = (kind, n) => { const at = n && head(n); if (at != null) out.push({ kind, at }); };
  const visit = (n) => {
    switch (n.type) {
      case "IfStatement": add("if の then", n.consequent); add("if の else", n.alternate); break;
      case "ConditionalExpression": add("? の then", n.consequent); add("? の else", n.alternate); break;
      case "LogicalExpression": add(`${n.operator} の右`, n.right); break;
      case "SwitchCase": add(n.test ? "case" : "default", n.consequent[0]); break;
      case "CatchClause": add("catch", n.body); break;
      case "ForStatement": case "ForInStatement": case "ForOfStatement": case "WhileStatement": case "DoWhileStatement": add("繰り返しの中", n.body); break;
      case "FunctionDeclaration": case "FunctionExpression": case "ArrowFunctionExpression": add("関数の中", n.body); break;
      default: break;
    }
    for (const k of Object.keys(n)) {
      if (k === "loc") continue;
      const v = n[k];
      if (v && typeof v === "object") for (const c of Array.isArray(v) ? v : [v]) if (c && typeof c.type === "string") visit(c);
    }
  };
  visit(ast);
  return out.sort((a, b) => a.at - b.at);
}

const lineAt = (code) => {
  const starts = [0];
  for (let i = 0; i < code.length; i++) if (code[i] === "\n") starts.push(i + 1);
  return (at) => { let lo = 0, hi = starts.length - 1; while (lo < hi) { const m = (lo + hi + 1) >> 1; if (starts[m] <= at) lo = m; else hi = m - 1; } return lo + 1; };
};

/** 範囲 [s, e) の枝と字の通り */
function within(code, f, bs, s, e) {
  const b = bs.filter((x) => x.at >= s && x.at < e);
  const hit = b.filter((x) => f.hit[x.at]).length;
  const unknown = b.filter((x) => !f.hit[x.at] && f.unknown[x.at]).length;
  let chars = 0, done = 0;
  for (let i = s; i < e; i++) if (!/\s/.test(code[i])) { chars++; done += f.hit[i]; }
  return { branches: b.length, hit, unknown, chars: chars ? Math.round((done / chars) * 1000) / 10 : 0 };
}

/** acc → 表（ファイルごと・長い関数ごと・--fn・--lines） */
export function report(acc, { fns = [], lines = [], read = (rel) => fs.readFileSync(path.join(REPO, rel), "utf8") } = {}) {
  const files = {}, long = [], detail = {}, ranges = {};
  const noblock = [];
  for (const rel of Object.keys(acc.files).sort()) {
    const code = read(rel), f = acc.files[rel];
    if (code.length !== f.hit.length) { files[rel] = { error: `字の数が違う（測った ${f.hit.length}・今 ${code.length}）` }; continue; }
    const bs = branches(code), line = lineAt(code), all = allFunctions(code, rel);
    // 枝の範囲を持たない関数: 中に枝が無い（自分の本体の頭のほかに枝の頭が無い。入れ子の関数も無い）なら関数の回数がそのまま正しいので通ったと見る
    // （const ls = () => window.localStorage のような 1 行の関数に V8 が枝の範囲を付けないことがあった）。中に枝がある物は取り方の崩れとして出す
    for (const x of acc.noblockAt.filter((y) => y.rel === rel)) {
      const fn = all.find((g) => g.start === x.at);
      const inner = fn ? bs.filter((b) => b.at > fn.start && b.at < fn.end && b.at !== (fn.block ? fn.bodyFirst : fn.bodyStart)) : null;
      if (fn && inner.length === 0) f.hit.fill(1, fn.start, fn.end);
      else noblock.push({ rel, line: line(x.at), name: x.name || "(無名)" });
    }
    files[rel] = within(code, f, bs, 0, code.length);
    for (const fn of all) {
      const key = `${rel}#${fn.name}`;
      if (!fn.wrapper && fn.lines >= LONG) long.push({ fn: key, line: fn.line, lines: fn.lines, ...within(code, f, bs, fn.start, fn.end) });
      if (fns.includes(key)) {
        detail[key] = { ...within(code, f, bs, fn.start, fn.end),
          missed: bs.filter((x) => x.at >= fn.start && x.at < fn.end && !f.hit[x.at]).map((x) => ({ line: line(x.at), kind: x.kind, unknown: !!f.unknown[x.at] })) };
      }
    }
    for (const spec of lines.filter((x) => x.startsWith(`${rel}:`))) {
      const [a, b] = spec.slice(rel.length + 1).split("-").map(Number);
      const starts = code.split("\n").reduce((o, l) => (o.push(o[o.length - 1] + l.length + 1), o), [0]);
      ranges[spec] = within(code, f, bs, starts[a - 1] ?? 0, starts[b] ?? code.length);
    }
  }
  return { takes: acc.takes, lost: acc.lost, mismatch: acc.mismatch, noblock, files, long, detail, ranges };
}

function main(argv) {
  const dir = argv[0];
  if (!dir) { console.error("使い方: node program/tools/js-coverage.mjs フォルダ [--fn 道#名]… [--lines 道:始め-終わり]… [--json 出力]"); return 2; }
  const pick = (flag) => argv.flatMap((x, i) => (argv[i - 1] === flag ? [x] : []));
  const { acc, parts } = loadDir(dir);
  const r = report(acc, { fns: pick("--fn"), lines: pick("--lines") });
  const out = pick("--json")[0];
  if (out) fs.writeFileSync(out, JSON.stringify(r, null, 1));
  console.log(`取り出し ${r.takes} 回（書いた物 ${parts}）・頁の中から移って取りこぼした ${r.lost} 回・配った字が違う ${r.mismatch.length}・中に枝があるのに枝の範囲の無い関数 ${r.noblock.length}`);
  for (const x of r.noblock) console.log(`  枝の範囲の無い関数: ${x.rel}:${x.line} ${x.name}`);
  for (const [rel, x] of Object.entries(r.files)) console.log(x.error ? `${rel}: ${x.error}` : `${rel}: 枝 ${x.hit}/${x.branches}（分からない ${x.unknown}）・字 ${x.chars}%`);
  for (const x of r.long) console.log(`長い関数 ${x.fn}（${x.line} 行目・${x.lines} 行）: 枝 ${x.hit}/${x.branches}・字 ${x.chars}%`);
  for (const [k, x] of Object.entries(r.ranges)) console.log(`行の範囲 ${k}: 枝 ${x.hit}/${x.branches}・字 ${x.chars}%`);
  for (const [k, x] of Object.entries(r.detail)) {
    console.log(`${k}: 枝 ${x.hit}/${x.branches}。通らない枝:`);
    for (const m of x.missed) console.log(`  ${m.line} 行目 ${m.kind}${m.unknown ? "（分からない）" : ""}`);
  }
  // 終了コード: 配った字の違い・字の数の違い（数えた物が今の字に合わない）。noblock は出すだけ（頁を離れるときの関数は上の理由で出る）
  const bad = r.mismatch.length || Object.values(r.files).some((x) => x.error);
  return bad ? 1 : 0;
}

if (process.argv[1]?.endsWith("js-coverage.mjs")) process.exitCode = main(process.argv.slice(2));
