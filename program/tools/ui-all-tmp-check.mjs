// 評価関数（開発用。版 3.135.0）: ui-all.mjs の本ごとの一時の置き場（runInWork・settleWork）を、作り物の子（node -e）で確かめる。
//   node program/tools/ui-all-tmp-check.mjs
// 窓も Chromium も要らない（tests/test_screen_parts.py から流れる）。TPA_UI_ALL に別の ui-all.mjs の道を渡すと、それを確かめる（変異の試験）。
// ① 子が 0 で終わる → 置き場は消える・子の os.tmpdir() は置き場（TMPDIR・TEMP・TMP を渡す）・残した物の名を数える（node-compile-cache は数えない）
// ② 子が 1 で終わる → 置き場は残り、「試験の作業場所を残しました（試験が落ちた）: 道」
// ③ TPA_KEEP_WORK=1 で子が 0 で終わる → 置き場は残り、「試験の作業場所を残しました（TPA_KEEP_WORK=1）: 道」
// ④ 打ち切り（limit）で止めた子 → 落ちた回として残す
// ⑤ 残す理由の順は desktop/src/test_work.rs の keep_reason と同じ（落ちた → TPA_KEEP_WORK=1 → 残さない）
// ⑥ 残した知らせの言葉は、ui-all・ui-harness・desktop/src/test_work.rs で同じ（試験の作業場所を残しました（試験が落ちた）: 道）
// ⑦ harness がわざと残すファイルの置き場（tpa-ev-*）は「通った本が置き場に残した物」に数えない・残すファイルの名に拡張子（.xlsx・.json）
// ⑧ harness の sweepStale: 前の版の dashwait の形（印が中の owner）も、持ち主の PID が居ないときだけ消す（読めない・空・数でない印と生きている PID は消さない）。
//    今の形（横の .owner）も同じ。TPA_UI_HARNESS に別の ui-harness.mjs の道を渡すと、それを確かめる（変異の試験）
// 全部合えば最後の行が OK・終了コード 0。
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const { runInWork, keepWhy, leftovers } = await import(pathToFileURL(process.env.TPA_UI_ALL || path.join(here, "ui-all.mjs")).href);
const H = await import(pathToFileURL(process.env.TPA_UI_HARNESS || path.join(here, "ui-harness.mjs")).href);

const fails = [];
const settleSrc = () => fs.readFileSync(process.env.TPA_UI_ALL || path.join(here, "ui-all.mjs"), "utf-8");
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
  check("② 1 で終わる → 置き場は残り、道を言う", b.code === 1 && b.there && fs.existsSync(path.join(b.tmp, "x")) && b.work.note === `試験の作業場所を残しました（試験が落ちた）: ${b.tmp}`, { code: b.code, there: b.there, work: b.work });
  const c = await run("keep", 0, { TPA_KEEP_WORK: "1" });
  check("③ TPA_KEEP_WORK=1 → 0 で終わっても残し、道を言う", c.code === 0 && c.there && c.work.note === `試験の作業場所を残しました（TPA_KEEP_WORK=1）: ${c.tmp}`, { there: c.there, work: c.work });
  const d = await run("limit", 0, {}, ["x"], { wait: 5000, limit: 300 });
  check("④ 打ち切りで止めた子 → 落ちた回として残す", d.code !== 0 && d.there && /打ち切り|止めました/.test(d.text) && d.work.why === "試験が落ちた", { code: d.code, signal: d.signal, there: d.there, work: d.work });
  check("⑤ 残す理由の順（落ちた → TPA_KEEP_WORK=1 → 残さない）",
    keepWhy(true, {}) === "試験が落ちた" && keepWhy(true, { TPA_KEEP_WORK: "1" }) === "試験が落ちた" && keepWhy(false, { TPA_KEEP_WORK: "1" }) === "TPA_KEEP_WORK=1"
      && keepWhy(false, { TPA_KEEP_WORK: "0" }) === null && keepWhy(false, {}) === null, null);
  // ⑥ 言葉の揃い
  const rs = fs.readFileSync(path.join(here, "../../desktop/src/test_work.rs"), "utf-8");
  const hs = fs.readFileSync(process.env.TPA_UI_HARNESS || path.join(here, "ui-harness.mjs"), "utf-8");
  check("⑥ 残した・消せなかった知らせの言葉と理由が test_work.rs と同じ",
    rs.includes("試験の作業場所を残しました（{why}）: ") && rs.includes("試験の作業場所を消せませんでした（開いたままのファイル）: ") && rs.includes('Some("試験が落ちた")')
      && hs.includes("試験の作業場所を残しました（${why}）: ") && H.keepReason(1, 0, {}) === "試験が落ちた" && H.keepReason(0, 0, { TPA_KEEP_WORK: "1" }) === "TPA_KEEP_WORK=1"
      && /試験の作業場所を消せませんでした（開いたままのファイル）/.test(String(settleSrc())), null);
  // ⑦ わざと残すファイルの置き場と名
  const lt = path.join(base, "left"); fs.mkdirSync(path.join(lt, "tpa-ev-abc"), { recursive: true }); fs.mkdirSync(path.join(lt, "playwright-x"));
  check("⑦ tpa-ev-* は「通った本が置き場に残した物」に数えない", JSON.stringify(leftovers(lt)) === '["playwright-x"]', leftovers(lt));
  const names = [H.keptName("download", Buffer.from("PK\x03\x04")), H.keptName("imp", Buffer.from(' {"a":1}')), H.keptName("一覧.xlsx", Buffer.from("x")), H.keptName("x", Buffer.from("abc")), H.keptName("a/b", Buffer.from("[1]"))];
  check("⑦ 残すファイルの名に拡張子（ZIP → .xlsx・JSON → .json・ほか .bin・元の拡張子はそのまま）", JSON.stringify(names) === JSON.stringify(["download.xlsx", "imp.json", "一覧.xlsx", "x.bin", "a_b.json"]), names);
  // ⑧ sweepStale
  const sw = path.join(base, "sweep"); fs.mkdirSync(sw);
  const dead = 2 ** 22 + 12345;                     // 居ない PID（pid_max の外）
  const old = (name, owner) => { const d = path.join(sw, name); fs.mkdirSync(d); if (owner != null) fs.writeFileSync(path.join(d, "owner"), owner); fs.writeFileSync(path.join(d, "slow.json"), "{}"); return d; };
  const neu = (name, owner) => { const d = path.join(sw, name); fs.mkdirSync(d); fs.writeFileSync(`${d}.owner`, owner); return d; };
  const W = {
    oldDead: old("tpa-dashwait-aaaa1", String(dead)), oldLive: old("tpa-dashwait-aaaa2", String(process.pid)), oldEmpty: old("tpa-dashwait-aaaa3", ""),
    oldText: old("tpa-dashwait-aaaa4", "abc"), oldNone: old("tpa-dashwait-aaaa5", null), newDead: neu("tpa-dashwait-bbbb1", String(dead)),
    newLive: neu("tpa-dashwait-bbbb2", String(process.pid)), uiDead: neu("tpa-ui-cccc1", String(dead)), other: old("tpa-other-dddd1", String(dead)),
  };
  const gone = H.sweepStale(sw).map((g) => path.basename(g)).sort();
  const left = Object.fromEntries(Object.entries(W).map(([k, d]) => [k, fs.existsSync(d)]));
  check("⑧ sweepStale: 前の形（中の owner）と今の形（横の .owner）の、持ち主の居ない物だけを消す",
    JSON.stringify(gone) === JSON.stringify(["tpa-dashwait-aaaa1", "tpa-dashwait-bbbb1", "tpa-ui-cccc1"])
      && !left.oldDead && !left.newDead && !left.uiDead && left.oldLive && left.oldEmpty && left.oldText && left.oldNone && left.newLive && left.other
      && !fs.existsSync(`${W.newDead}.owner`) && fs.existsSync(`${W.newLive}.owner`), { gone, left });
} catch (e) {
  check("投げずに終わる", false, String(e && e.stack || e));
} finally {
  fs.rmSync(base, { recursive: true, force: true });
}
console.log(fails.length ? `NG: ${fails.join("・")}` : "OK");
process.exit(fails.length ? 1 : 0);
