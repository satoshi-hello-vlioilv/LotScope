// 評価関数（開発用。版 3.226.0。GPUI 移し 段 G6）: GPUI の転写・ピッチ計算の見せる値を、今の Web の画面の DOM の字と突き合わせる。
//   node program/tools/gpui-calc-check.mjs [大きさ…] [--bless] [--only 字1|字2] [--web-shots フォルダ]
// 前に組んでおく物: cd desktop && cargo build --example ui_serve && cargo build -p lotscope-ui --example vm_dump（TPA_VM_DUMP で替えられる）
//
// 筋書きの表 program/tests/fixtures/gpui_calc_acts.json の筋書きごとに、両方の画面で同じ所を押し・打ち、押した後の字を大きさごとに比べる:
// 1. 検索の欄・取込の知らせ（札・明細・指を置いたときの言葉）・基本情報・解析条件・発見設備の選び・結果サマリ・見出し帯の動きとロットの札
// 2. 表の列の並び・名・単位・幅（差は 1px か 5% まで）・行（発見と一致の印・打った値か自動の値か・計算した値・候補ロール）・空き行の畳み
// 3. 下の「計算の考え方」（3D）: 開いているか・起点か工程のメニュー・視点・説明の字・全部の札とその点（3px まで。どれを隠すかは字の幅で変わるので、焼いた答えと model::solid の試験で見る）
// 4. 「列表示」の面・書き出した CSV の名前と中身・押せる物の形の崩れ（vm_dump の layout）
// 5. 焼いた答え program/tests/fixtures/gpui_vm_calc.json（--bless で、Web と合ったときだけ書く。G8 で Web の画面を消しても残る）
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
const check = (name, ds) => { n++; if (ds.length) { bad++; console.log(`NG  ${name}\n    ${JSON.stringify(ds.slice(0, 24)).slice(0, 3200)}`); } else console.log(`OK  ${name}`); };
/** 札に、枠の中（端から 12px より内側）にあるかの印を足す */
const framed = (x) => ({ ...x, tags: x.stage ? x.tags.map(([t, a, b]) => [t, a, b, a > 12 && b > 12 && a < x.stage[0] - 12 && b < x.stage[1] - 12]) : x.tags });
/** 説明と並べて 3D の幅が 600px 未満のときは、GPUI は凡例を 1 語に畳んで絵を高くする（Web は凡例が 6 段になり絵が 120px しか残らない）。
    絵の高さが違うので、札の置き場と高さは Web と比べない（焼いた答えとは比べる） */
const tight = (v, gpui) => (gpui.explain.stage?.[0] < 600 ? { ...v, explain: { ...v.explain, tags: undefined, stage: [v.explain.stage[0]] } } : v);
/** 3D の枠の高さの許す幅。Web の凡例は、隠した札の数が出るか・何桁かで 1 段（20px）伸び縮みする。GPUI は数の場所をいつも空けて動かさないので、その間の高さになる */
const TALL = 14;
/** 3D の枠の幅の許す幅。GPUI は説明の表の見出しを 1 段に収めるため、説明の欄が 16px 広い */
const WIDE = 16;
/** 3D の札: 枠の中（端から 12px より内側）にある札は、もう片方にも同じ字が 8px 以内にある。枠の高さが違うときは見る遠さが変わり、絵が真ん中から同じ割合で
    伸び縮みするので、真ん中から遠い札ほど、高さの違いの割合の 2.5 倍まで余分に許す（手前の札は遠近で余分に動く。枠の外は、目のすぐ横を通る札が遠近で何万 px にも伸びるので比べない） */
function tagsDiff(web, gpui, a0, b0) {
  const [w, h] = b0 || [0, 1], grow = a0 && b0 ? (2.5 * Math.abs(a0[1] - h)) / h : 0;
  const near = (a) => (b) => a[0] === b[0] && Math.hypot(a[1] - b[1], a[2] - b[2]) <= 8 + grow * Math.hypot(a[1] - w / 2, a[2] - h / 2);
  const lone = (from, to) => (from || []).filter((a) => a[3] && !(to || []).some(near(a)));
  return [...lone(web, gpui).map((a) => ({ at: ".explain.tags", web: a })), ...lone(gpui, web).map((a) => ({ at: ".explain.tags", gpui: a }))];
}
/** 違う所（道と両方の値）。見出しの幅は 1px か 5% までの差〈GPUI は少し足りないだけなら詰めて 1 画面に収める〉を同じとみなす */
function diff(web, gpui, at = "") {
  if (web && gpui && typeof web === "object" && typeof gpui === "object")
    return [...new Set([...Object.keys(web), ...Object.keys(gpui)])].flatMap((k) => (`${at}.${k}` === ".explain.tags" ? tagsDiff(web[k], gpui[k], web.stage, gpui.stage) : diff(web[k], gpui[k], `${at}.${k}`)));
  const loose = /^\.heads\.\d+\.2$/.test(at) ? Math.max(1, web / 20) : /^\.explain\.stage\.\d$/.test(at) ? (at.endsWith('0') ? WIDE : TALL) : 0;
  return web === gpui || (loose && Math.abs(web - gpui) <= loose) ? [] : [{ at, web, gpui }];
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
    "x-item": `#explainMenu [data-origin="${v}"],#explainMenu [data-focus="${v}"]`, "x-move": `#explainSteps [data-move="${v}"]`, "x-play": "#explainSteps .v-play", "x-view": "#explainSteps .v-select",
    "x-stage": "#explainStage", "cx-row": `#wsBody tr[data-no="${v}"] td:first-child`,
  }[k] || `#${k}`;
};
const KEYS = { tab: "Tab", "shift+tab": "Shift+Tab", enter: "Enter", escape: "Escape", up: "ArrowUp", down: "ArrowDown" };
const held = (page) => [...(PAGES.get(page)?.answers.values() || [])].some((a) => a.text === "wait");
/** 待たせている答え（answer:…|wait）があるときは、返るのを待たない */
const calm = async (page) => { await sleep(350); if (!held(page)) await answered(page); await page.waitForFunction(() => !["計算中", "取込中"].includes(document.querySelector("#status").textContent)); };
const SAVED = new Map(), PAGES = new Map();
async function press(page, st) {
  const [, kind, rest] = st.match(/^(?:(type|pick|dnd|key|lotdsp|answer|rest|clip|file|dbl|wheel):)?(.*)$/s);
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
  else if (kind === "wheel") {
    const [to, n] = rest.split("|");
    // 1 目盛りは頁で 100px（拡大した窓では、送った量が倍率で割られて届く）
    const notch = await page.evaluate(() => devicePixelRatio);
    await page.hover(sel(to));
    for (let i = 0; i < Math.abs(n); i++) await page.mouse.wheel(0, 100 * notch * Math.sign(n));
  } else if (kind === "dnd" && /^-?\+?\d+$/.test(rest.split(">")[1])) {
    // 下げた所から横へその px だけ
    const [from, dx] = rest.split(">"), b = await page.locator(sel(from)).boundingBox(), [x, y] = [b.x + b.width / 2, b.y + b.height / 3];
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + +dx, y, { steps: 5 });
    await page.mouse.up();
  }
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
  // 頭の無い Chromium は送り棒を隠す。利用者の Edge には出るので、横へ送る表にはその分の段を空ける（GPUI は自分の送り棒の段を持つ）
  await page.evaluate(() => { const w = document.querySelector(".table-wrap"); if (w) w.style.paddingBottom = w.scrollWidth > w.clientWidth ? "14px" : ""; });
  await still(page);
}
/** 3D のカメラの動き（0.55 秒）と滑りが止まるまで待つ（札の位置が 0.7 秒変わらない。描くのが遅い所でも、こまの間で止まったとみなさない） */
const still = (page) => page.evaluate(async () => {
  const at = () => [...document.querySelectorAll("#explainStage .x-label")].map((e) => e.style.transform).join();
  for (let i = 0, same = 0, was = at(); i < 300 && same < 14; i++) {
    await new Promise((ok) => setTimeout(ok, 50));
    const now = at();
    [same, was] = [now === was ? same + 1 : 0, now];
  }
});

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
  const tight = (e) => t(e).replace(/\s+/g, "");
  const explainOf = () => {
    const stage = $("#explainStage"), labels = all(".x-label", stage).filter((e) => e.style.display !== "none");
    if (!shown($("#explainBody"))) return { open: false };
    const empty = stage.querySelector(".x-empty"), steps = $("#explainSteps .v-select"), menu = $("#explainMenu");
    const canvas = stage.querySelector("canvas"), box = canvas?.getBoundingClientRect();
    return {
      open: true, sub: t($("#explainSub")), says: empty ? tight(empty) : "", text: shown($("#explainText")) ? tight($("#explainText")) : null,
      views: steps ? [...steps.options].map((o) => o.textContent) : null, now: steps ? +steps.value : null,
      menu: steps ? [t(menu.querySelector(".m-head").firstChild), t(menu.querySelector(".m-head small")), all(".m-item", menu).map((b) => `${t(b.querySelector(".m-rank"))}|${t(b.querySelector(".m-name").firstChild)}|${t(b.querySelector(".m-name small"))}|${t(b.querySelector(".m-val"))}${b.classList.contains("active") ? "*" : ""}`), t(menu.querySelector(".m-note"))] : null,
      tags: empty ? [] : labels.map((e) => { const [x, y] = [...e.style.transform.matchAll(/(-?[\d.e-]+)px/g)].map((m) => +m[1]); return [t(e), Math.round(x), Math.round(y)]; }).sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : a[1] - b[1])),
      stage: empty || !box ? null : [Math.round(box.width), Math.round(box.height)],
    };
  };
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
    explain: explainOf(),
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
        const { cell, ...c } = v.calc, { cards, hidden } = c.explain, files = (v.files || []).filter((f) => f.text), g = clock({ ...c, explain: framed({ ...c.explain, cards: undefined, hidden: undefined }), ...(files.length ? { file: files } : {}) }), web = await webOf(page), w = clock({ ...web, explain: framed(web.explain), ...(SAVED.has(page) ? { file: [SAVED.get(page)] } : {}) });
        check(`${s}: 「${a.name}」（${a.steps.join(" → ")}）の後の字が Web の画面と同じ（列 ${g.heads.length}・行 ${g.rows.length}）`, diff(tight(w, g), tight(g, g)));
        (keep[s] ||= {})[a.name] = { ...g, cell, cards, hidden };
        if (!BLESS) check(`${s}: 「${a.name}」が焼いた答えと同じ`, baked[s]?.[a.name] ? diff(baked[s][a.name], { ...g, cell, cards, hidden }) : [{ at: "", web: "焼いた答えがありません（--bless）" }]);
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
