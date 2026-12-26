// 評価関数（開発用。版 3.199.0。GPUI 移し 段 G3）: GPUI の一覧の見せる値を、今の Web の画面の DOM の字と突き合わせる。
//   node program/tools/gpui-list-check.mjs [--bless] [--only 字] [--web-shots フォルダ]
// 前に組んでおく物: cd desktop && cargo build --example ui_serve && cargo build -p lotscope-ui --example vm_dump（TPA_VM_DUMP で替えられる）
//
// 筋書きの表 program/tests/fixtures/gpui_list_acts.json の筋書きごとに、両方の画面で同じ印を押し、押した後の字を大きさごとに比べる:
// 1. 件数・元データの札・選んでいる表・当たる行が無い知らせ
// 2. 列の並び・見出しの名前・並べ替えの向き・幅（字体をそろえて測る。差は 1px まで: ちょうど 0.5px の丸めが、測る側の小さな誤差で分かれる）
// 3. GPUI の窓に見えている行（番号と、列ごとの字）。Web は同じ番号の行まで送って読む
// 4. 押せる物の形の崩れ（vm_dump の layout）
// 5. 焼いた答え program/tests/fixtures/gpui_vm_list.json（--bless で、Web と合ったときだけ書く。行は数と指紋。G8 で Web の画面を消しても残る）
// 筋書きに web（Web だけの手順）を書くときは理由 why が要る。全部合えば終了コード 0
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { launch, parseView, sleep, ownedWork, removeWork, PROGRAM } from "./ui-harness.mjs";
import { fontConf, fontsOk } from "./gpui-fonts.mjs";

const argv = process.argv.slice(2), arg = (k) => { const i = argv.indexOf(k); return i >= 0 ? argv[i + 1] : null; };
const BLESS = argv.includes("--bless"), ONLY = arg("--only"), SHOTS = arg("--web-shots") && path.resolve(arg("--web-shots"));
const FIX = path.join(PROGRAM, "tests", "fixtures"), BAKED = path.join(FIX, "gpui_vm_list.json"), ACTS_FILE = path.join(FIX, "gpui_list_acts.json");
const DESKTOP = path.resolve(PROGRAM, "..", "desktop");
const EXE = process.env.TPA_VM_DUMP || path.join(DESKTOP, "target", "debug", "examples", os.platform() === "win32" ? "vm_dump.exe" : "vm_dump");
const DOC = JSON.parse(fs.readFileSync(ACTS_FILE, "utf8")), ACTS = DOC.acts.filter((a) => !ONLY || a.name.includes(ONLY));
if (BLESS && ONLY) { console.log("NG  --only と --bless は一緒に使えません（焼いた答えは全部の筋書きで書く）"); process.exit(1); }

let n = 0, bad = 0;
const check = (name, ds) => { n++; if (ds.length) { bad++; console.log(`NG  ${name}\n    ${JSON.stringify(ds.slice(0, 8)).slice(0, 1600)}`); } else console.log(`OK  ${name}`); };
const clock = (t) => t.replace(/\d+\/\d+ \d+:\d+/, "M/D hh:mm");
/** 違う所（道と両方の値） */
function diff(web, gpui, at = "") {
  if (web && gpui && typeof web === "object" && typeof gpui === "object")
    return [...new Set([...Object.keys(web), ...Object.keys(gpui)])].flatMap((k) => diff(web[k], gpui[k], `${at}.${k}`));
  return web === gpui ? [] : [{ at, web, gpui }];
}
/** 列の幅の 1px までの差は、同じとみなす */
const eased = (w, g) => ({ ...w, cols: w.cols.map((c, i) => { const x = g.cols[i]?.[3]; return [...c.slice(0, 3), Math.abs(c[3] - x) <= 1 ? x : c[3]]; }) });
/** GPUI の見せる値を、比べる形に */
const gOf = (v) => ({ count: v.count, fresh: clock(v.fresh[0]), table: v.table, note: v.note,
  cols: v.cols.map((c) => [c.label, c.sort ? (c.sort[1] ? "desc" : "asc") : "", c.lot, Math.round(c.width)]), rows: Object.fromEntries(v.rows) });

/** Web の印（GPUI の押せる物の名前 → 今の画面の要素） */
const sel = (name) => {
  const i = name.indexOf("="), k = i < 0 ? name : name.slice(0, i), v = JSON.stringify(name.slice(i + 1));
  return { tab: `.screen-tabs [data-screen=${v}]`, lh: `#llHead th[data-col=${v}] .th-in`, llSearch: "#llSearch", llTable: "#llTable", "ll-clear-all": "[data-ll-clear-all]" }[k] || null;
};
const calm = async (page) => { await sleep(400); await page.waitForFunction(() => !document.querySelector("#lotListScreen.is-loading"), null, { timeout: 30000 }); await sleep(150); };
async function press(page, st) {
  const [, kind, rest] = st.match(/^(?:(type|pick|shift|wheel|dnd):)?(.*)$/);
  // 送るのは、比べるときに GPUI と同じ行まで送って読むので、ここではしない（送る量の決まりは画面ごとに違う）
  if (kind === "wheel" || kind === "dnd") return;
  const at = kind === "type" ? rest.lastIndexOf("=") : kind === "pick" ? rest.indexOf("|") : rest.length, name = rest.slice(0, at), text = rest.slice(at + 1);
  const css = sel(name);
  if (!css || !(await page.locator(css).count())) throw new Error(`押す所「${st}」がありません`);
  const el = page.locator(css).first();
  if (kind === "type") await el.fill(text);
  else if (kind === "pick") await el.selectOption(text);
  else await el.click(kind === "shift" ? { modifiers: ["Shift"] } : {});
  await calm(page);
}
/** 今の画面の字。want は GPUI に見えている行の番号 */
async function webOf(page, want) {
  const top = await page.evaluate(() => {
    const t = (e) => (e && !e.hidden ? e.textContent.replace(/\s+/g, " ").trim() : ""), $ = (s) => document.querySelector(s);
    const w = [...document.querySelectorAll("#llCols col")].map((c) => Math.round(parseFloat(c.style.width)));
    const note = $("#llNote");
    return { count: t($("#llCount")), fresh: t($("#llFresh")), table: $("#llTable").value,
      note: note.hidden ? "" : [...note.childNodes].filter((x) => !(x.className || "").includes("ll-note-acts")).map((x) => x.textContent).join("").trim(),
      cols: [...document.querySelectorAll("#llHead tr:first-child th")].map((th, i) => [t(th.querySelector(".th-in")), th.dataset.sort || "", th.classList.contains("ll-lotcol"), w[i]]) };
  });
  const rows = {};
  for (const i of want) {
    const read = () => page.evaluate((k) => { const tr = document.querySelector(`#llBody tr[data-i="${k}"]`); return tr && [...tr.cells].map((c) => (c.querySelector(".ll-lot") || c).textContent.trim()); }, i);
    let got = await read();
    for (let k = 0; !got && k < 20; k++) {
      await page.evaluate((r) => { const w = document.querySelector(".ll-grid-wrap"); w.scrollTop = r * w.scrollHeight; }, i / Math.max(1, +top.count.replace(/\D/g, "")));
      await sleep(150);
      got = await read();
    }
    rows[i] = got;
  }
  return { ...top, fresh: clock(top.fresh), rows };
}

const WORK = ownedWork("tpa-listcheck-");
try {
  const out = path.join(WORK, "vm.json"), acts = path.join(WORK, "acts.json");
  fs.writeFileSync(acts, JSON.stringify({ ...DOC, acts: ACTS }));
  if (!SHOTS) process.env.FONTCONFIG_FILE = fontConf(WORK);
  const env = { ...process.env };
  delete env.FONTCONFIG_FILE;
  // GPUI の側は起こすのが速いので先に流す（見えている行の番号を Web の側が使う）
  await promisify(execFile)(EXE, [out, "--sizes", "none", "--acts", acts], { env, maxBuffer: 1 << 26, cwd: path.join(DESKTOP, "ui") });
  const dump = JSON.parse(fs.readFileSync(out, "utf8")), baked = fs.existsSync(BAKED) ? JSON.parse(fs.readFileSync(BAKED, "utf8")) : { acts: {} }, keep = {};
  await Promise.all(DOC.sizes.map(async (s) => {
    const h = await launch(), errs = [];
    try {
      let first = true;
      for (const a of ACTS) {
        const v = dump.acts[s]?.[a.name]?.list;
        if (!v) { check(`${s}: 「${a.name}」の一覧を GPUI が書いている`, [{ at: "", gpui: null }]); continue; }
        const page = await h.newPage("light", parseView(s), { screen: "dash" });
        page.on("pageerror", (e) => errs.push(`${a.name}: ${e.message}`));
        if (first && !SHOTS) await fontsOk(page, s);
        first = false;
        for (const st of a.web || a.steps) await press(page, st);
        if (SHOTS) { fs.mkdirSync(SHOTS, { recursive: true }); await page.screenshot({ path: path.join(SHOTS, `web-list${DOC.acts.indexOf(a) + 1}-${s}.png`) }); }
        const g = gOf(v), w = await webOf(page, Object.keys(g.rows));
        check(`${s}: 「${a.name}」（${a.steps.join(" → ")}）の後の字が Web の画面と同じ（列 ${g.cols.length}・行 ${Object.keys(g.rows).length}）`, diff(eased(w, g), g));
        const sum = crypto.createHash("sha256").update(JSON.stringify(g.rows)).digest("hex").slice(0, 12), rows = Object.keys(g.rows);
        const b = ((keep[s] ||= {})[a.name] = { ...g, rows: rows.length ? `${rows[0]}〜${rows.at(-1)}:${sum}` : "" });
        if (!BLESS) check(`${s}: 「${a.name}」が焼いた答えと同じ`, baked.acts[s]?.[a.name] ? diff(baked.acts[s][a.name], b) : [{ at: "", web: "焼いた答えがありません（--bless）" }]);
        await page.context().close();
      }
    } finally {
      check(`${s}: Web の画面の誤りが無い`, errs);
      await h.close();
    }
    check(`${s}: 押せる物が潰れず、横に切れない`, Object.entries(dump.layout?.[s] || {}).flatMap(([a, l]) => [...l.narrow, ...l.cut].map((x) => `${a}: ${x}`)));
  }));
  check("web の手順には理由（why）がある", ACTS.filter((a) => a.web && !a.why).map((a) => a.name));
  if (BLESS && !bad) {
    // 1 本の筋書きを 1 行に（列が 40 本あり、項ごとに行を分けると表が長くなる）
    const size = (s) => ` "${s}": {\n${ACTS.map((a) => `  ${JSON.stringify(a.name)}: ${JSON.stringify(keep[s][a.name])}`).join(",\n")}\n }`;
    const about = "gpui-list-check.mjs --bless が書く（GPUI の一覧の見せる値。Web の画面と合った物）。手で直さない";
    fs.writeFileSync(BAKED, `{\n"//": ${JSON.stringify(about)},\n"acts": {\n${DOC.sizes.map(size).join(",\n")}\n}}\n`);
    console.log("焼きました: program/tests/fixtures/gpui_vm_list.json");
  } else if (BLESS) console.log("NG  Web と合わないので焼きません");
} finally { removeWork(WORK); }
console.log(`${n - bad} / ${n} OK`);
process.exit(bad ? 1 : 0);
