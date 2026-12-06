// 評価関数（開発用。版 3.146.0）: 画面の JS の通りを測る道具 js-coverage.mjs が、枝の通った・通らないを正しく取り、取り方の崩れを見つけるか。
// 採点「画面の JS の長い関数」の first_fixes 1。窓の開発用サーバーは要らない（作り物の頁を node の小さなサーバーで出す。道具は配った字を route.fetch で本物のサーバーから取るので、route で作った頁では取れない。Chromium は要る）。
//
// 作り物の JS は if の鎖（x が 1・2・それ以外）で、頁を 2 回読む（#1 で読み、#2 にして読み直す。読み直しの前には取り出さない）。
// 正しい取り方なら、x=1 の then と x=2 の then が通り、それ以外の else と「|| 1」の右だけが通らない（ファイルの枝 6 のうち 4）。
// 枝の範囲の無い関数・取りこぼした読み直し・配った字の違いは 0。
// 変異（どれも正しい答えから外れることを見る。外れなければ道具の確かめが効いていないので落ちる）:
// - 写しを使う読み直し（unique: false … 字を変えずに出す）: 読み直しの後に V8 が前に組んだ写しを使い、枝の範囲が消える → 枝の範囲の無い関数が 0 でない。
//   そのとき、通ったか分からない所（else）は「分からない」のまま残し、通ったに数えない（ファイルの通った枝は 4 を超えない。版 3.146.0 の作った後の採点の割れ 3）
// - 移る前に取り出さない（navTake: false）: #1 で通った then が消える
// - 読んだ後に Profiler を始める（late: true。始めてから読み直す）: 始める前の #1 の分が無い
// - 頁の中から読み直す（location.reload。Playwright の呼び出しの外）: #1 の分は取れず、取りこぼした回数 lost が 1
// - 配った字がリポジトリの字と違う: mismatch に出て数えない
// ほかに、枝の範囲を持たない関数の見分け（中に枝の無い 1 行の関数は通ったと見る・中に枝のある関数は noblock）を作り物の取り出しで見る
//   node program/tools/js-coverage-check.mjs     終了コード 0 で「js-coverage の確かめ: OK」
import http from "node:http";
import { chromium } from "./ui-harness.mjs";
import { covAttach, newAcc, report } from "./js-coverage.mjs";

const REL = "program/app/static/js/fake.js";
const JS = [
  "function pick(x) {",
  "  if (x === 1) { return \"a\"; }",
  "  else if (x === 2) { return \"b\"; }",
  "  else { return \"c\"; }",
  "}",
  "window.r = pick(Number(location.hash.slice(1) || 1));",
  "",
].join("\n");
/** 関数 pick の通らない枝（「|| 1」の右は pick の外なので、ファイルの数で見る: 枝 6 のうち通った 4） */
const WANT = [{ line: 4, kind: "if の else", unknown: false }];

/** 作り物の頁のサーバー（served を /static/js/fake.js に出す） */
async function serve(served) {
  const server = http.createServer((q, s) => {
    const js = q.url.startsWith("/static/js/fake.js");
    s.writeHead(200, { "Content-Type": js ? "text/javascript" : "text/html" });
    s.end(js ? served : "<!doctype html><script src='/static/js/fake.js'></script>");
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  return { base: `http://127.0.0.1:${server.address().port}`, close: () => new Promise((done) => server.close(done)) };
}

async function run(browser, opts = {}, served = JS) {
  const site = await serve(served);
  const context = await browser.newContext();
  const page = await context.newPage();
  const cov = await covAttach(page, (rel) => (rel === REL ? JS : null), opts);
  await page.goto(`${site.base}/#1`);
  if (opts.late) await cov.start();
  await page.evaluate(() => { location.hash = "#2"; });
  if (opts.inpage) {   // 頁の中から読み直す（Playwright の呼び出しを包んでも取れない形。lost に数える）
    await Promise.all([page.waitForEvent("load"), page.evaluate(() => setTimeout(() => location.reload(), 0))]);
  } else await page.reload();
  await page.close();   // 閉じる前に取り出す（covAttach が page.close を包む）
  await context.close();
  await site.close();
  const r = report(cov.acc, { fns: [`${REL}#pick`], read: () => JS });
  const pick = r.detail[`${REL}#pick`];
  return { lost: r.lost, mismatch: r.mismatch, noblock: r.noblock.length, missed: pick?.missed ?? null,
    file: r.files[REL] ?? null };
}

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** 枝の範囲を持たない関数の見分け（Chromium は要らない）: 中に枝の無い 1 行の関数は通ったと見て、中に枝のある関数は noblock に出す */
function blindRule() {
  const code = "const ls = () => window.localStorage;\nfunction g(x) {\n  if (x) { return 1; }\n  return 2;\n}\n";
  const acc = newAcc();
  acc.files[REL] = { hit: new Uint8Array(code.length), unknown: new Uint8Array(code.length) };
  acc.noblockAt.push({ rel: REL, at: code.indexOf("()"), name: "ls" }, { rel: REL, at: code.indexOf("function g"), name: "g" });
  const r = report(acc, { read: () => code });
  const out = [];
  if (!same(r.noblock, [{ rel: REL, line: 2, name: "g" }])) out.push(`中に枝のある関数だけを noblock に出さない: ${JSON.stringify(r.noblock)}`);
  if (r.files[REL].hit !== 1) out.push(`中に枝の無い関数を通ったと見ない: ${JSON.stringify(r.files[REL])}`);
  return out;
}
const right = (x) => x.lost === 0 && x.mismatch.length === 0 && x.noblock === 0 && same(x.missed, WANT);

if (!chromium) { console.error("Playwright がありません（npm install -g playwright）"); process.exit(2); }
const browser = await chromium.launch();
const bad = blindRule();
try {
  const ok = await run(browser);
  if (!right(ok)) bad.push(`正しい取り方の答えが違う: ${JSON.stringify(ok)}（望み ${JSON.stringify(WANT)}）`);
  if (ok.file?.branches !== 6 || ok.file?.hit !== 4 || ok.file?.unknown !== 0) bad.push(`ファイルの枝が 6 のうち 4 でない: ${JSON.stringify(ok.file)}`);
  const mutants = {
    "写しを使う読み直し": [{ unique: false }, (x) => x.noblock > 0 && x.file?.hit <= 4 && x.file?.unknown > 0
      && x.missed?.some((m) => m.line === 4 && m.unknown)],
    "移る前に取り出さない": [{ navTake: false }, (x) => x.noblock === 0 && x.missed?.some((m) => m.line === 2)],
    "読んだ後に Profiler を始める": [{ late: true }, (x) => x.noblock === 0 && x.missed?.some((m) => m.line === 2)],
    "頁の中から読み直す（取りこぼしを lost に数える）": [{ inpage: true }, (x) => x.lost === 1 && x.missed?.some((m) => m.line === 2)],
  };
  for (const [name, [opts, seen]] of Object.entries(mutants)) {
    const x = await run(browser, opts);
    if (right(x) || !seen(x)) bad.push(`変異「${name}」が思った形で外れない: ${JSON.stringify(x)}`);
  }
  const other = await run(browser, {}, JS.replace("\"c\"", "\"d\""));
  if (!same(other.mismatch, [REL]) || other.missed !== null) bad.push(`配った字の違いを見ない: ${JSON.stringify(other)}`);
} finally {
  await browser.close();
}
for (const x of bad) console.error(x);
console.log(bad.length ? `js-coverage の確かめ: ${bad.length} 件ちがう` : "js-coverage の確かめ: OK");
process.exit(bad.length ? 1 : 0);
