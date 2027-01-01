// 評価関数（開発用。版 3.226.0。GPUI 移し 段 G6）: GPUI の転写・ピッチ計算の見せる値を、今の Web の画面の DOM の字と突き合わせる。
//   node program/tools/gpui-calc-check.mjs [大きさ…] [--bless] [--only 字1|字2] [--web-shots フォルダ]
// 前に組んでおく物: cd desktop && cargo build --example ui_serve && cargo build -p lotscope-ui --example vm_dump（TPA_VM_DUMP で替えられる）
//
// 筋書きの表 program/tests/fixtures/gpui_calc_acts.json の筋書きごとに、両方の画面で同じ所を押し・打ち、押した後の字を大きさごとに比べる:
// 1. 検索の欄・取込の知らせ（札・明細・指を置いたときの言葉）・基本情報・解析条件・発見設備の選び・結果サマリ・見出し帯の動きとロットの札
// 2. 表の列の並び・名・単位・幅（差は 1px か 5% まで）・行（発見と一致の印・打った値か自動の値か・計算した値・候補ロール）・空き行の畳み
// 3. 「列表示」の面・書き出した CSV の名前と中身・押せる物の形の崩れ（vm_dump の layout）
// 4. 焼いた答え program/tests/fixtures/gpui_vm_calc.json（--bless で、Web と合ったときだけ書く。G8 で Web の画面を消しても残る）
// 筋書きに web（Web だけの手順）を書くときは理由 why が要る。全部合えば終了コード 0
import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { launch, answered, parseView, sleep, ownedWork, removeWork, PROGRAM } from "./ui-harness.mjs";
import { fontConf, fontsOk } from "./gpui-fonts.mjs";
import { exported } from "./xlsx-parts.mjs";

const argv = process.argv.slice(2), arg = (k) => { const i = argv.indexOf(k); return i >= 0 ? argv[i + 1] : null; };
const BLESS = argv.includes("--bless"), ONLY = arg("--only"), SHOTS = arg("--web-shots") && path.resolve(arg("--web-shots"));
const FIX = path.join(PROGRAM, "tests", "fixtures"), BAKED = path.join(FIX, "gpui_vm_calc.json"), DESKTOP = path.resolve(PROGRAM, "..", "desktop");
const EXE = process.env.TPA_VM_DUMP || path.join(DESKTOP, "target", "debug", "examples", os.platform() === "win32" ? "vm_dump.exe" : "vm_dump");
const DOC = JSON.parse(fs.readFileSync(path.join(FIX, "gpui_calc_acts.json"), "utf8")), ACTS = DOC.acts.filter((a) => !ONLY || ONLY.split("|").some((x) => a.name.includes(x)));
if (BLESS && ONLY) { console.log("NG  --only と --bless は一緒に使えません（焼いた答えは全部の筋書きで書く）"); process.exit(1); }
const ALL = DOC.sizes, SIZES = argv.filter((a) => /^\d+x\d+$/.test(a));
if (SIZES.some((s) => !ALL.includes(s)) || !ACTS.length) { console.log(`NG  筋書きか大きさがありません（大きさ: ${ALL.join("・")}）`); process.exit(1); }
if (SIZES.length) DOC.sizes = SIZES;

let n = 0, bad = 0;
const check = (name, ds) => { n++; if (ds.length) { bad++; console.log(`NG  ${name}\n    ${JSON.stringify(ds.slice(0, 8)).slice(0, 1600)}`); } else console.log(`OK  ${name}`); };
/** 違う所（道と両方の値）。見出しの幅は 1px か 5% までの差〈GPUI は少し足りないだけなら詰めて 1 画面に収める〉を同じとみなす */
function diff(web, gpui, at = "") {
  if (web && gpui && typeof web === "object" && typeof gpui === "object")
    return [...new Set([...Object.keys(web), ...Object.keys(gpui)])].flatMap((k) => diff(web[k], gpui[k], `${at}.${k}`));
  return web === gpui || (/^\.heads\.\d+\.2$/.test(at) && Math.abs(web - gpui) <= Math.max(1, web / 20)) ? [] : [{ at, web, gpui }];
}
check("web の手順には理由（why）がある", ACTS.filter((a) => a.web && !a.why).map((a) => a.name));
const clock = (v) => JSON.parse(JSON.stringify(v).replace(/\d\d:\d\d(?=）)/g, "hh:mm"));

/** 押す所の名前（GPUI の probe の名）→ 今の画面の CSS */
const sel = (name) => {
  const [, k, v] = name.match(/^([^=]*)=?(.*)$/s), cell = v.match(/^(\d+):(.*)$/);
  return {
    tab: `.screen-tabs [data-screen="${v}"]`, view: `#viewTabs [data-view="${v}"]`, "fold-btn": "#wsBody .fold-btn", "calc-note": "#importNote summary",
    "cx-cell": cell && `#wsBody [data-idx="${cell[1] - 1}"][data-key="${cell[2]}"]`, "cx-head": `#wsHead th[data-col="${v}"]`,
    "cp-on": `#colPanel input[data-col="${v}"]`, "cp-up": `#colPanel [data-move="-1"][data-col="${v}"]`, "cp-down": `#colPanel [data-move="1"][data-col="${v}"]`,
    "cp-row": `#colPanel .cp-row[data-col="${v}"]`, "cp-grip": `#colPanel .cp-row[data-col="${v}"] .cp-grip`, "cp-reset": "#colPanel .cp-reset",
    lr: `#llBody tr[data-i="${v}"] td:nth-child(2)`, "ll-lot": `#llBody tr[data-i="${v}"] .ll-lot`, "ll-lens": `#llBody tr[data-i="${v}"] .ll-lens`, "cd-pick": ".lk-pick", "lotdsp-x": "#lotdspDialogClose",
  }[k] || `#${k}`;
};
const KEYS = { tab: "Tab", "shift+tab": "Shift+Tab", enter: "Enter", escape: "Escape", up: "ArrowUp", down: "ArrowDown" };
const held = (page) => [...(PAGES.get(page)?.answers.values() || [])].some((a) => a.text === "wait");
/** 待たせている答え（answer:…|wait）があるときは、返るのを待たない */
const calm = async (page) => { await sleep(350); if (!held(page)) await answered(page); await page.waitForFunction(() => !["計算中", "取込中"].includes(document.querySelector("#status").textContent)); };
const SAVED = new Map(), PAGES = new Map();
async function press(page, st) {
  const [, kind, rest] = st.match(/^(?:(type|pick|dnd|key|lotdsp|answer|rest|clip|file|dbl):)?(.*)$/s);
  const mine = PAGES.get(page) || PAGES.set(page, { answers: new Map() }).get(page), sample = (lot) => fs.readFileSync(path.join(FIX, `lotdsp_progress_${lot}.html`), "utf-8");
  if (kind === "answer") {
    const [, to, status, text] = rest.match(/^([^|]*)\|(\d+)\|(.*)$/s), fresh = !mine.answers.has(to);
    mine.answers.set(to, { status: +status, text });
    // GPUI の場面と同じ作り物の答え: wait は決め直すまで待たせ、lot:番号 は見本を取り込んだ答えに読んだ秒を足す
    if (fresh) await page.route((u) => u.pathname === to, async (r) => {
      while (mine.answers.get(to).text === "wait") { if (page.isClosed()) return; await sleep(50); }
      const a = mine.answers.get(to), lot = a.text.startsWith("lot:") && a.text.slice(4);
      const body = lot ? JSON.stringify({ ...(await (await page.request.post(new URL("/api/lots/import-lotdsp", page.url()).href, { data: { html: sample(lot), lot_no: lot } })).json()), seconds: 3.2 }) : a.text;
      await r.fulfill({ status: a.status, contentType: "application/json", body }).catch(() => { /* 中止した問い合わせ */ });
    });
    return;
  }
  if (kind === "rest") return sleep(+rest);
  if (kind === "clip") { mine.clip = rest.replace(/^text\|/, ""); return; }
  if (kind === "file") { const [name, text] = rest.split("|"); mine.file = { name, mimeType: "text/html", buffer: Buffer.from(text[0] === "@" ? sample(text.slice(1)) : text) }; return; }
  if (rest === "lotdsp-file") await page.setInputFiles("#lotdspFile", mine.file);
  else if (rest === "ctrl+v") await page.locator("#lotdspPaste").evaluate((e, t) => {
    const clipboardData = new DataTransfer();
    clipboardData.setData("text/plain", t);
    e.dispatchEvent(new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true }));
  }, mine.clip);
  else if (kind === "lotdsp") {
    const [lot, via] = rest.split("|");
    await page.evaluate(([h, l, v]) => TPA.app.importLotdspHtml(h, l, v), [sample(lot), lot, via]);
  } else if (kind === "key") await page.keyboard.press(KEYS[rest]);
  else if (kind === "dnd") {
    const [from, to0] = rest.split(">"), [to, at] = to0.split("|"), a = page.locator(sel(from)), b = page.locator(sel(to)), box = await b.boundingBox();
    const x = { left: 4, right: box.width * 0.75, end: box.width - 6 }[at] ?? box.width / 2;
    await a.dragTo(b, { targetPosition: { x, y: box.height * (at === "low" ? 0.75 : 0.5) } });
  } else if (kind === "type") { const i = rest.lastIndexOf("="); await page.fill(sel(rest.slice(0, i)), rest.slice(i + 1)); }
  else if (kind === "pick") { const i = rest.indexOf("|"); await page.selectOption(sel(rest.slice(0, i)), rest.slice(i + 1)); }
  else if (rest === "exportCsv") { const f = await exported(page, page.locator("#exportCsv"), SHOTS); SAVED.set(page, { name: f.name, text: f.bytes.toString() }); }
  else if (kind === "dbl") await page.dblclick(sel(rest));
  else await page.click(sel(rest));
  await calm(page);
}

/** 今の画面の字（GPUI の view/calc.rs の shown と同じ形） */
const webOf = (page) => page.evaluate(() => {
  const $ = (s) => document.querySelector(s), t = (e) => (e ? e.textContent.trim() : ""), said = (e) => (e.title ? `〔${e.title}〕` : "");
  const shown = (e) => !!e && !e.classList.contains("hidden") && e.getClientRects().length > 0, all = (s, r = document) => [...r.querySelectorAll(s)];
  const wide = (e) => Math.round(e.getBoundingClientRect().width);
  const cell = (td) => {
    const e = td.querySelector("input,select");
    if (e) return (e.tagName === "SELECT" ? e.selectedOptions[0]?.textContent ?? "" : e.value) + (e.classList.contains("auto") ? "（自動）" : "") + said(e);
    const c = all(".chip,.cand", td);
    return c.length ? c.map((x) => t(x) + said(x)).join(" ") : t(td);
  };
  const row = (tr) => [(tr.classList.contains("row-found") ? "発見" : "") + (tr.classList.contains("row-match") ? "一致" : ""), ...[...tr.cells].map(cell)];
  const rows = all("#wsBody tr[data-no]").filter((r) => !r.classList.contains("hidden")), fold = $("#wsBody tr.fold-row");
  const kv = (e) => [t(e.querySelector("span")), t(e.querySelector("b")), t(e.querySelector("i"))];
  const s = $("#foundEquipment"), note = $("#importNote"), chips = all(".imp-chip", note), panel = $("#colPanel");
  const groups = [];
  for (const e of panel.children) {
    if (e.matches(".cp-group")) groups.push([t(e), []]);
    else if (e.matches(".cp-row")) groups.at(-1)[1].push(t(e.querySelector("label")) + (e.querySelector("input").checked ? "*" : "") + (e.querySelector('[data-move="-1"]').disabled ? "" : "▲") + (e.querySelector('[data-move="1"]').disabled ? "" : "▼"));
  }
  return {
    view: t($("#viewTabs .active")), heads: all("#wsHead th").map((h) => [t(h.querySelector(".th-name")), t(h.querySelector(".th-unit")), wide(h)]), rows: rows.map(row),
    fold: shown(fold) ? [rows.filter((r) => r.compareDocumentPosition(fold) & 4).length, t(fold)] : null,
    info: all(".kv-grid .kv").map((e) => [...kv(e), e.querySelector("b").title]), founds: [...s.options].map((o) => o.textContent + (o.disabled ? "x" : "")), found: s.selectedOptions[0]?.textContent ?? null,
    foundTip: s.title, thick: t($("#v_found_thickness")), conds: all("#leftPanel .kv.edit").filter((e) => shown(e) && e.querySelector("input")).map((e) => [t(e.querySelector("span")), e.querySelector("input").value, t(e.querySelector("i"))]),
    kpis: all(".kpi-item").filter(shown).map(kv),
    note: shown(note) ? { lot: t(note.querySelector("b")), text: t(note.querySelector(".imp-text")), chips: chips.map((c) => [t(c), c.title]), details: all("li", note).map(t), tip: (note.querySelector("summary") || note.querySelector(".imp"))?.title ?? "", open: !!note.querySelector("details[open]") } : null,
    panel: shown(panel) ? { title: t(panel.querySelector(".cp-head").firstChild), groups, moved: !panel.querySelector(".cp-reset").disabled } : null,
    over: {
      fetch: shown($("#fetchModal")) ? {
        lot: t($("#fetchLot")), route: t($("#fetchRoute")), steps: all("#fetchSteps li").map((li) => ({ done: "済", skip: "飛", now: "今" }[li.className] || "") + t(li)),
        hint: shown($("#fetchHint")) ? t($("#fetchHint")) : null, stopping: $("#fetchCancel").disabled,
      } : null,
      paste: shown($("#lotdspDialog")) ? { why: t($("#lotdspDialogWhy")), lot: t($("#lotdspDialogLot")) } : null,
    },
    error: shown($("#error")) ? t($("#error")) : null, status: t($("#status")), query: $("#query").value, lot: t($("#tabCalcLot")),
  };
});

const WORK = ownedWork("tpa-calccheck-");
try {
  const out = path.join(WORK, "vm.json"), acts = path.join(WORK, "acts.json");
  fs.writeFileSync(acts, JSON.stringify({ ...DOC, acts: ACTS }));
  if (!SHOTS) process.env.FONTCONFIG_FILE = fontConf(WORK);
  const env = { ...process.env };
  delete env.FONTCONFIG_FILE;
  await promisify(execFile)(EXE, [out, "--sizes", "none", "--acts", acts], { env, maxBuffer: 1 << 26, cwd: path.join(DESKTOP, "ui") });
  const dump = JSON.parse(fs.readFileSync(out, "utf8")), baked = fs.existsSync(BAKED) ? JSON.parse(fs.readFileSync(BAKED, "utf8")).acts : {}, keep = {};
  await Promise.all(DOC.sizes.map(async (s) => {
    const h = await launch(), errs = [];
    try {
      for (const [i, a] of ACTS.entries()) {
        const v = dump.acts[s]?.[a.name];
        if (!v?.calc) { check(`${s}: 「${a.name}」の計算の画面を GPUI が書いている`, [{ at: "", gpui: null }]); continue; }
        const page = await h.newPage("light", parseView(s), { screen: "dash" });
        page.on("pageerror", (e) => errs.push(`${a.name}: ${e.message}`));
        if (!i && !SHOTS) await fontsOk(page, s);
        for (const st of a.web || a.steps) await press(page, st);
        if (SHOTS) { fs.mkdirSync(SHOTS, { recursive: true }); await page.screenshot({ path: path.join(SHOTS, `web-calc${DOC.acts.indexOf(a) + 1}-${s}.png`) }); }
        const { cell, ...c } = v.calc, files = (v.files || []).filter((f) => f.text), g = clock({ ...c, ...(files.length ? { file: files } : {}) }), w = clock({ ...(await webOf(page)), ...(SAVED.has(page) ? { file: [SAVED.get(page)] } : {}) });
        check(`${s}: 「${a.name}」（${a.steps.join(" → ")}）の後の字が Web の画面と同じ（列 ${g.heads.length}・行 ${g.rows.length}）`, diff(w, g));
        (keep[s] ||= {})[a.name] = { ...g, cell };
        if (!BLESS) check(`${s}: 「${a.name}」が焼いた答えと同じ`, baked[s]?.[a.name] ? diff(baked[s][a.name], { ...g, cell }) : [{ at: "", web: "焼いた答えがありません（--bless）" }]);
        await page.context().close();
      }
    } finally {
      check(`${s}: Web の画面の誤りが無い`, errs);
      await h.close();
    }
    check(`${s}: 押せる物が潰れず、横に切れない`, Object.entries(dump.layout?.[s] || {}).flatMap(([a, l]) => [...l.narrow, ...l.cut].map((x) => `${a}: ${x}`)));
  }));
  if (BLESS && !bad) {
    const size = (s) => ` "${s}": {\n${ACTS.filter((a) => keep[s][a.name]).map((a) => `  ${JSON.stringify(a.name)}: ${JSON.stringify(keep[s][a.name])}`).join(",\n")}\n }`;
    ALL.filter((s) => !keep[s]).forEach((s) => { keep[s] = baked[s] || {}; });
    fs.writeFileSync(BAKED, `{\n"//": "gpui-calc-check.mjs --bless が書く（GPUI の計算の画面の見せる値。Web の画面と合った物）。手で直さない",\n"acts": {\n${ALL.map(size).join(",\n")}\n}}\n`);
    console.log("焼きました: program/tests/fixtures/gpui_vm_calc.json");
  } else if (BLESS) console.log("NG  Web と合わないので焼きません");
} finally { removeWork(WORK); }
console.log(`${n - bad} / ${n} OK`);
process.exit(bad ? 1 : 0);
