// 撮る・採点する道具（ui-harness.mjs を使う本）を全部流す台本（開発用。版 3.118.2）。
//
//   node program/tools/ui-all.mjs 出力フォルダ [--jobs 3] [--only 本,…] [--skip 本,…] [--base 基準の results.json] [--no-build]
//
// 本ごとに、作業のフォルダ（出力フォルダ/run/本）を今のフォルダにして node で流し、終了コード・秒・「OK／NG」の行の数を
// 出力フォルダの results.json と table.md に書く（出力は logs/本.log）。結果は終了コードで読む（最後の 1 行で判断しない）。
// 相手（開発用サーバー）は窓だけ（版 3.119.0 で前の Python の開発用サーバーを消した）。最初に窓の開発用サーバーを組む
// （cargo build --example ui_serve。--no-build で組まない）。
// TPA_UI_MASK=1（画素の比べ）でも並べて流せる（作業フォルダは本ごとに乱数の名前・画面に出る作業フォルダの字は shot が決めた字に差し替える）。
// --base に前の表（前に流した基準）を渡すと、基準でも落ちていた本を「前から」と分けて数える（この回だけで落ちる本が 0 かを見る）。
// 一時の置き場（版 3.135.0。採点「評価関数の一時フォルダ」の案 D）: 本ごとに一時の置き場に短い名のフォルダ（tpa-all-*）を作り、TMPDIR・TEMP・TMP として渡す
// （本・harness の作業フォルダ・Playwright と Chromium の物はみなここに入る。出力フォルダの下の長い道にすると、画面に出る場面の作業フォルダの道が長くなり、
// 道の字の幅を見る本〈ui-eval-sources・masterpin〉が落ちた）。本が終わり組を止めた後、決め方は desktop/src/test_work.rs の keep_reason と同じ順:
// 落ちた（終了コードが 0 でない・60 分の打ち切り）→ 残す／TPA_KEEP_WORK=1 → 残す／ほかは消す。残した道は table.md と標準出力に書く。
// 消し損ねたら 1 度待って消し直し、残れば道を言う。通った本が置き場に物を残していたら（node-compile-cache を除く）表の「残した物」に数を書く。

import { spawn, execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const TOOLS = path.dirname(fileURLToPath(import.meta.url));
const PROGRAM = path.resolve(TOOLS, "..");
const DESKTOP = path.resolve(PROGRAM, "../desktop");


/** 引数の要る本の引数（OUT は本ごとの出力のフォルダ）。ほかは引数なし（既定の大きさ・出力なし） */
const ARGS = {
  "ui-eval-capacity.mjs": (out) => [out],
  "ui-check.mjs": (out) => [out, "light"],
  "ui-variants.mjs": (out) => [out, path.join(TOOLS, "ui-proposals/2026-11-stage2b.mjs"), "--states", "list"],
};

function opts(argv) {
  const o = { out: "", server: "window", jobs: 3, only: null, skip: [], base: "", build: true };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--jobs") o.jobs = Number(argv[++i]);
    else if (a === "--only") o.only = argv[++i].split(",").map(norm);
    else if (a === "--skip") o.skip = argv[++i].split(",").map(norm);
    else if (a === "--base") o.base = argv[++i];
    else if (a === "--no-build") o.build = false;
    else if (!o.out) o.out = a;
    else throw new Error(`知らない引数: ${a}`);
  }
  if (!o.out) {
    console.error("使い方: node program/tools/ui-all.mjs 出力フォルダ [--jobs 3] [--only 本,…] [--skip 本,…] [--base 基準.json] [--no-build]");
    process.exit(2);
  }
  return o;
}
const norm = (n) => (n.endsWith(".mjs") ? n : `${n}.mjs`);

/** ui-harness.mjs を import する本（道具そのもの・この台本・画素の比べ ui-diff.mjs を除く） */
export function tools() {
  return fs.readdirSync(TOOLS).filter((f) => f.endsWith(".mjs") && f !== "ui-harness.mjs" && f !== "ui-all.mjs" && f !== "ui-diff.mjs")
    .filter((f) => /from\s+["']\.\/ui-harness\.mjs["']|import\(["']\.\/ui-harness\.mjs["']\)/.test(fs.readFileSync(path.join(TOOLS, f), "utf-8")))
    .sort();
}

/** 出力の「OK」「NG」の行の数（✓・✗ も）。結果の判断は終了コード（この数は表の添え書き） */
function marks(text) {
  const lines = text.split(/\r?\n/);
  const ok = lines.filter((l) => /(^|\s)(OK|✓)(\s|$|:)/.test(l)).length;
  const ng = lines.filter((l) => /(^|\s)(NG|✗|FAIL)(\s|$|:)/.test(l)).length;
  return { ok, ng };
}

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
/** 子に渡す環境: 一時の置き場を TMPDIR・TEMP・TMP に（node の os.tmpdir・Python の tempfile・Chromium は、Linux は TMPDIR、Windows は TEMP・TMP を読む） */
export const workEnv = (env, tmp) => ({ ...env, TMPDIR: tmp, TEMP: tmp, TMP: tmp });
/** 置き場を残す理由（desktop/src/test_work.rs の keep_reason と同じ順: 落ちた → TPA_KEEP_WORK=1 → 残さない〈null〉） */
export const keepWhy = (failed, env = process.env) => (failed ? "試験が落ちた" : env.TPA_KEEP_WORK === "1" ? "TPA_KEEP_WORK=1" : null);
/** 置き場に本が残した物の名（node-compile-cache は node が自分で作る物なので数えない。tpa-ev-* は harness が落ちた回・TPA_KEEP_WORK=1 の回に
    わざと残すファイルの置き場なので数えない〈版 3.135.0 の作った後の採点の割れ c〉） */
export const leftovers = (tmp) => { try { return fs.readdirSync(tmp).filter((f) => f !== "node-compile-cache" && !/^tpa-ev-/.test(f)).sort(); } catch { return []; } };
/** 本が終わった後の置き場を片づける → { kept, why, left, note }。残す理由があれば残して道を言う。無ければ消し、消し損ねたら wait だけ待って
    1 度消し直し（Windows の開いたままのファイル）、それでも残れば道を言う */
export async function settleWork(tmp, failed, env = process.env, wait = 500) {
  const left = leftovers(tmp);
  const why = keepWhy(failed, env);
  if (why) return { kept: fs.existsSync(tmp), why, left, note: fs.existsSync(tmp) ? `試験の作業場所を残しました（${why}）: ${tmp}` : "" };
  const rm = () => { try { fs.rmSync(tmp, { recursive: true, force: true }); } catch { /* 下で確かめる */ } };
  rm();
  if (fs.existsSync(tmp)) { await sleep(wait); rm(); }
  if (fs.existsSync(tmp)) return { kept: true, why: "消せなかった", left, note: `試験の作業場所を消せませんでした（開いたままのファイル）: ${tmp}` };
  return { kept: false, why: null, left, note: "" };
}
/** node で args を流す（cwd・本ごとの一時の置き場 tmp）→ { code, signal, text, work }。本ごとに自分のプロセスの組（detached）で起こし、本が終わったら
    grace の後に組ごと止める（本が残した子〈開発用サーバー〉が標準エラーをつかんだまま待ちを止めない）。置き場を片づけるのは組を止めた後
    （Chromium がまだファイルを握る）。limit を過ぎたら止め、落ちた回として置き場を残す */
export function runInWork(args, { cwd, tmp, env = process.env, limit = 60 * 60 * 1000, grace = 3000 }) {
  fs.mkdirSync(tmp, { recursive: true });
  return new Promise((done) => {
    const child = spawn(process.execPath, args, { cwd, env: workEnv(env, tmp), stdio: ["ignore", "pipe", "pipe"], detached: true });
    let groupGone;
    const gone = new Promise((g) => { groupGone = g; });
    child.on("exit", () => { setTimeout(() => { try { process.kill(-child.pid, "SIGKILL"); } catch { /* 済み */ } groupGone(); }, grace); });
    let text = "";
    child.stdout.on("data", (d) => { text += d; });
    child.stderr.on("data", (d) => { text += d; });
    const stop = setTimeout(() => { text += `\n[ui-all] ${Math.round(limit / 60000)} 分で止めました\n`; child.kill("SIGKILL"); }, limit);
    child.on("close", async (code, signal) => {
      clearTimeout(stop);
      await gone;
      const work = await settleWork(tmp, code !== 0, env);
      done({ code: code ?? -1, signal: signal || "", text, work });
    });
  });
}

async function runOne(name, o) {
  const run = path.join(o.out, "run", name.replace(/\.mjs$/, ""));
  fs.mkdirSync(run, { recursive: true });
  const shots = path.join(run, "shots");
  fs.mkdirSync(shots, { recursive: true });
  const args = [path.join(TOOLS, name), ...(ARGS[name] ? ARGS[name](shots) : [])];
  const server = "window";
  const log = path.join(o.out, "logs", name.replace(/\.mjs$/, ".log"));
  const t0 = Date.now();
  const { code, signal, text, work } = await runInWork(args, { cwd: run, tmp: fs.mkdtempSync(path.join(os.tmpdir(), "tpa-all-")), env: { ...process.env, TPA_UI_SERVER: server } });
  fs.writeFileSync(log, work.note ? `${text}\n[ui-all] ${work.note}\n` : text);
  const sec = Math.round((Date.now() - t0) / 100) / 10;
  const r = { name, code, signal, sec, server, ...marks(text), tmp: work.kept ? work.note : "", left: code === 0 ? work.left : [] };
  console.log(`${r.code === 0 ? "PASS" : "FAIL"} ${name} code=${r.code} ${sec}s server=${server} OK行=${r.ok} NG行=${r.ng}${r.left.length ? ` 置き場に残した物=${r.left.length}` : ""}`);
  if (work.note) console.log(`  ${work.note}`);
  return r;
}

async function main() {
  const o = opts(process.argv.slice(2));
  o.out = path.resolve(o.out);
  fs.mkdirSync(path.join(o.out, "logs"), { recursive: true });
  if (o.build) {
    console.log("窓の開発用サーバーを組みます（cargo build --example ui_serve）");
    execFileSync("cargo", ["build", "--example", "ui_serve"], { cwd: DESKTOP, stdio: "inherit" });
  }
  let list = tools();
  // 当たらない名（消した本・打ち間違い）は黙って外さず止める（版 3.131.0 の作った後の採点: 前は知らない名を黙って外し、流さない本を通ったことにしえた）
  const unknown = [...(o.only || []), ...o.skip].filter((n) => !list.includes(n));
  if (unknown.length) {
    console.error(`--only・--skip の名が流す本にありません: ${unknown.join(", ")}（ui-harness.mjs を import する program/tools の .mjs）`);
    process.exit(2);
  }
  if (o.only) list = list.filter((n) => o.only.includes(n));
  list = list.filter((n) => !o.skip.includes(n));
  const base = o.base ? JSON.parse(fs.readFileSync(o.base, "utf-8")) : null;
  const before = new Map((base?.results || []).map((r) => [r.name, r]));
  const results = [];
  const queue = [...list];
  const t0 = Date.now();
  await Promise.all(Array.from({ length: Math.max(1, o.jobs) }, async () => {
    while (queue.length) results.push(await runOne(queue.shift(), o));
  }));
  results.sort((a, b) => a.name.localeCompare(b.name));
  for (const r of results) {
    const b = before.get(r.name);
    r.before = b ? b.code : null;
    r.kind = r.code === 0 ? "pass" : b && b.code !== 0 ? "前から" : "this";
  }
  const sum = {
    server: o.server, at: new Date().toISOString(), total: results.length, pass: results.filter((r) => r.code === 0).length,
    fail: results.filter((r) => r.code !== 0).length, failOld: results.filter((r) => r.kind === "前から").length,
    failNew: results.filter((r) => r.kind === "this").length,
    minutes: Math.round((Date.now() - t0) / 6000) / 10, base: o.base || "",
  };
  fs.writeFileSync(path.join(o.out, "results.json"), JSON.stringify({ summary: sum, results }, null, 2));
  const rows = results.map((r) => `| ${r.name} | ${r.code} | ${r.sec} | ${r.server} | ${r.ok} | ${r.ng} | ${r.before ?? ""} | ${r.kind} | ${r.left.length ? r.left.join("・") : ""} | ${r.tmp} |`);
  fs.writeFileSync(path.join(o.out, "table.md"), [
    `# ui-all（相手 ${o.server}）`, "",
    `本 ${sum.total}・終了コード 0 が ${sum.pass}・0 でない ${sum.fail}（基準でも落ちていた「前から」${sum.failOld}・この相手だけ ${sum.failNew}）・${sum.minutes} 分`, "",
    "| 本 | 終了コード | 秒 | 相手 | OK 行 | NG 行 | 基準の終了コード | 分け | 通った本が置き場に残した物 | 残した作業場所 |", "|---|---|---|---|---|---|---|---|---|---|", ...rows, ""].join("\n"));
  // 落ちた本は、記録の頭の数行と NG・誤りの行をここにも出す（版 3.131.0。CI の ui-eval の仕事が落ちたとき、成果物を開かずに仕事の記録だけで読めるように。
  // 前は PR 137 の CI で drill・sources が落ちても、NG の行の中身がどこにも出なかった）
  for (const r of results.filter((x) => x.code !== 0)) {
    const lines = fs.readFileSync(path.join(o.out, "logs", r.name.replace(/\.mjs$/, ".log")), "utf-8").split(/\r?\n/);
    const bad = lines.filter((l) => /(^|\s)(NG|✗|FAIL)(\s|$|:)|Error|Timeout|進めませんでした/.test(l));
    console.log(`----- ${r.name}（終了コード ${r.code}）頭の 5 行と NG・誤りの行 ${bad.length}:`);
    for (const l of [...lines.slice(0, 5), "…", ...bad.slice(0, 40)]) console.log(`  ${l.slice(0, 1500)}`);
  }
  const kept = results.filter((r) => r.tmp);
  if (kept.length) { console.log(`作業場所を残した本 ${kept.length}:`); for (const r of kept) console.log(`  ${r.name}: ${r.tmp}`); }
  console.log(`SUMMARY server=${sum.server} total=${sum.total} pass=${sum.pass} fail=${sum.fail} failOld=${sum.failOld} failNew=${sum.failNew} minutes=${sum.minutes}`);
  process.exit(sum.fail ? 1 : 0);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
