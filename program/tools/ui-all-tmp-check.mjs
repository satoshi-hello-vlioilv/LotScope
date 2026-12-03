// 評価関数（開発用。版 3.135.0）: ui-all.mjs の本ごとの一時の置き場（runInWork・settleWork）を、作り物の子（node -e）で確かめる。
//   node program/tools/ui-all-tmp-check.mjs
// 窓も Chromium も要らない（tests/test_screen_parts.py から流れる）。TPA_UI_ALL に別の ui-all.mjs の道を渡すと、それを確かめる（変異の試験）。
// ① 子が 0 で終わる → 置き場は消える・子の os.tmpdir() は置き場（TMPDIR・TEMP・TMP を渡す）・残した物の名を数える（node-compile-cache は数えない）
// ② 子が 1 で終わる → 置き場は残り、「一時フォルダを残しました（落ちた）: 道」
// ③ TPA_KEEP_WORK=1 で子が 0 で終わる → 置き場は残り、「一時フォルダを残しました（TPA_KEEP_WORK=1）: 道」
// ④ 打ち切り（limit）で止めた子 → 落ちた回として残す
// ⑤ 残す理由の順は desktop/src/test_work.rs の keep_reason と同じ（落ちた → TPA_KEEP_WORK=1 → 残さない）
// 全部合えば最後の行が OK・終了コード 0。
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const { runInWork, keepWhy } = await import(pathToFileURL(process.env.TPA_UI_ALL || path.join(here, "ui-all.mjs")).href);

const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${JSON.stringify(got)}`}`); if (!ok) fails.push(name); };
// 作り物の子: 置き場（os.tmpdir()）に物を作り、道を書いて、決めた終了コードで終わる
const child = (code, made = ["x"], wait = 0) => ["-e", `
const fs = require("fs"), os = require("os"), path = require("path");
for (const n of ${JSON.stringify(made)}) fs.mkdirSync(path.join(os.tmpdir(), n), { recursive: true });
console.log("TMP=" + os.tmpdir());
setTimeout(() => process.exit(${code}), ${wait});`];

const base = fs.mkdtempSync(path.join(os.tmpdir(), "tpa-alltmp-"));
try {
  const run = async (name, code, env = {}, made, opt = {}) => {
    const tmp = path.join(base, name, "tmp");
    fs.mkdirSync(path.dirname(tmp), { recursive: true });
    const r = await runInWork(child(code, made, opt.wait || 0), { cwd: path.dirname(tmp), tmp, env: { ...process.env, TPA_KEEP_WORK: "", ...env }, grace: 50, ...opt });
    return { ...r, tmp, there: fs.existsSync(tmp) };
  };
  const a = await run("pass", 0, {}, ["x", "node-compile-cache"]);
  check("① 0 で終わる → 置き場は消える", a.code === 0 && !a.there && !a.work.kept && a.work.note === "", { code: a.code, there: a.there, work: a.work });
  check("① 子の os.tmpdir() は本ごとの置き場", a.text.includes(`TMP=${a.tmp}`), a.text);
  check("① 残した物の名（node-compile-cache は数えない）", JSON.stringify(a.work.left) === '["x"]', a.work.left);
  const b = await run("fail", 1);
  check("② 1 で終わる → 置き場は残り、道を言う", b.code === 1 && b.there && fs.existsSync(path.join(b.tmp, "x")) && b.work.note === `一時フォルダを残しました（落ちた）: ${b.tmp}`, { code: b.code, there: b.there, work: b.work });
  const c = await run("keep", 0, { TPA_KEEP_WORK: "1" });
  check("③ TPA_KEEP_WORK=1 → 0 で終わっても残し、道を言う", c.code === 0 && c.there && c.work.note === `一時フォルダを残しました（TPA_KEEP_WORK=1）: ${c.tmp}`, { there: c.there, work: c.work });
  const d = await run("limit", 0, {}, ["x"], { wait: 5000, limit: 300 });
  check("④ 打ち切りで止めた子 → 落ちた回として残す", d.code !== 0 && d.there && /打ち切り|止めました/.test(d.text) && d.work.why === "落ちた", { code: d.code, signal: d.signal, there: d.there, work: d.work });
  check("⑤ 残す理由の順（落ちた → TPA_KEEP_WORK=1 → 残さない）",
    keepWhy(true, {}) === "落ちた" && keepWhy(true, { TPA_KEEP_WORK: "1" }) === "落ちた" && keepWhy(false, { TPA_KEEP_WORK: "1" }) === "TPA_KEEP_WORK=1"
      && keepWhy(false, { TPA_KEEP_WORK: "0" }) === null && keepWhy(false, {}) === null, null);
} catch (e) {
  check("投げずに終わる", false, String(e && e.stack || e));
} finally {
  fs.rmSync(base, { recursive: true, force: true });
}
console.log(fails.length ? `NG: ${fails.join("・")}` : "OK");
process.exit(fails.length ? 1 : 0);
