// 評価関数（開発用。版 3.156.0。GPUI 移し 段 G1）: GPUI の画面の見せる値（view model）を、今の Web の画面の DOM の字と突き合わせる。
//   node program/tools/gpui-vm-check.mjs [1728x1152,1536x864,1280x720] [--bless] [--vm 書き出した.json]
// --vm: vm_dump を流さず、書き出し済みの見せる値を読む（変異の確かめ: 値を 1 か所替えて NG になるかを見る）
// 前に組んでおく物: cd desktop && cargo build --example ui_serve && cargo build -p lotscope-ui --example vm_dump（TPA_VM_DUMP で替えられる）
//
// GPUI の側は vm_dump（desktop/ui/examples/vm_dump.rs）が、撮影と同じ場面で窓を出さずに画面を起こし、読み込みが済んだ見せる値を書く。
// Web の側は ui-harness の同じ場面（同じ「今」）でダッシュボードを開き、DOM の字を取り出す。両方を同じ「字の形」（下の textOf・webText）に直して、
// 大きさごとに比べる（画素・幅では比べない。program/docs/GPUI_PLAN.md の「突き合わせの評価関数」）。比べる物:
// 1. 見出し帯: 名前・副題・版・タブの名前と並び（出さないタブは出さない）・データ元の札・自分の札・マスタ管理の有無
// 2. 道具の段: ボードの名前・範囲・★、時刻（「hh:mm の数」。数字は伏せる）
// 3. 絞りの段: 期間の札と選んだ札・月・日付・設備の札と選んだ札・設備…
// 4. パネルごと（並び順）: 題（スライサーで替えた期間の言葉も）・スライサーが効いている札・添え書き・注意の札の字・下の知らせ、中身の字（数字の札: 数・単位・添え書き／横棒・時の縦棒: グラフの字の並び／
//    合わせた表: 0 本の印・まとまりの題と計・列の札・行ごとの名前とセルの字／当たる行が無い知らせ）。元の時刻は伏せる
// 5. 焼いた答え: 比べて合った GPUI の字の形を program/tests/fixtures/gpui_vm_dash.json に残し（--bless で書く）、いつもそれとも比べる
//    （G8 で Web の画面を消しても、この表が答えとして残る）
// 6. 押す操作（段 G2）: 筋書きの表 program/tests/fixtures/gpui_dash_acts.json の筋書きごとに、Web は頁を開いて（覚えは空）手順の印
//    [data-名="値"] を順に押し、GPUI は vm_dump --acts が同じ名前の押せる物の置き場へ本物の押下を送る。押した後の字の形を 1〜4 と同じく比べる
//    （押した札が正しい操作につながっているか・覚えの書き方・引き直しの組みまで。焼いた答えにも acts として残す）
// 全部合えば終了コード 0。合わない所は、大きさ・場所・Web の字・GPUI の字を出す
import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { execFileSync } from "node:child_process";

const { launch, parseView, sleep, sweepStale, ownedWork, removeWork, waitDash, PROGRAM } = await import("./ui-harness.mjs");

const argv = process.argv.slice(2);
const BLESS = argv.includes("--bless");
const vi = argv.indexOf("--vm");
const GIVEN = vi >= 0 ? path.resolve(argv[vi + 1]) : null;
const SIZES = (argv.find((a) => /^\d+x\d+/.test(a)) || "1728x1152,1536x864,1280x720").split(",");
const DESKTOP = path.resolve(PROGRAM, "..", "desktop");
const EXE = process.env.TPA_VM_DUMP || path.join(DESKTOP, "target", "debug", "examples", os.platform() === "win32" ? "vm_dump.exe" : "vm_dump");
const BAKED = path.join(PROGRAM, "tests", "fixtures", "gpui_vm_dash.json");
const ACTS_FILE = path.join(PROGRAM, "tests", "fixtures", "gpui_dash_acts.json");
const ACTS = JSON.parse(fs.readFileSync(ACTS_FILE, "utf8"));
/** 手順の字（「名=値」・「名」）→ 今の画面の印の選び方 */
const stepSel = (s) => { const i = s.indexOf("="); return i < 0 ? `[data-${s}]` : `[data-${s.slice(0, i)}=${JSON.stringify(s.slice(i + 1))}]`; };

let n = 0, bad = 0;
const check = (name, ok, got) => { n++; if (!ok) { bad++; console.log(`NG  ${name}\n    ${JSON.stringify(got).slice(0, 1200)}`); } else console.log(`OK  ${name}`); };

/** 字の正規化: 空白（全角も）を 1 つに・前後を落とす・時刻の数字を伏せる */
const CLOCK = /\d{1,2}\/\d{1,2} \d{1,2}:\d{2}|\d{1,2}:\d{2}/g;
const norm = (t) => String(t ?? "").replace(/[\s　]+/g, " ").trim().replace(CLOCK, "hh:mm");

/** GPUI の見せる値 → 字の形 */
function textOf(vm) {
  const h = vm.head, d = vm.dash;
  const head = { name: h.name, subtitle: h.subtitle, version: h.version, tabs: h.tabs.map((t) => t.name), route: h.route, role: h.role_name, master: h.master, appDot: h.app_dot };
  const chips = (cs) => cs.map((c) => `${c.label}${c.on ? "*" : ""}`);
  const sl = d.slicer;
  const slicer = sl && { periods: chips(sl.periods), month: sl.month, date: sl.date.label, equips: chips(sl.equips), pick: sl.equip_pick.label, hits: sl.hits || "" };
  const body = (b) => {
    if (typeof b === "string") return { kind: b };
    const [kind, v] = Object.entries(b)[0];
    if (kind === "Kpi") return { kind, num: v.text, unit: v.unit, meta: v.meta };
    if (kind === "Bars" && v[0].empty) return { kind: "Empty" };
    if (kind === "Trend" && v.empty) return { kind: "Empty" };
    if (kind === "Bars") { const [bars] = v; return { kind, texts: bars.rows.flatMap((r) => [r.name, r.text]) }; }
    if (kind === "Trend") return { kind, texts: [...v.ticks.map((t) => t[1]), ...v.days.map((x) => x.tick).filter(Boolean), ...v.days.map((x) => x.label).filter(Boolean)] };
    if (kind === "Board") {
      const [b, f] = v;
      const cell = (c) => {
        if (typeof c === "string") return { Zero: "0", Na: "–" }[c];
        const [k, x] = Object.entries(c)[0];
        return k === "Sum" ? `${x.text}${x.flag || ""}` : x.text;
      };
      const part = (p) => { const [k, x] = Object.entries(p)[0]; return k === "Cells" ? x.map(cell) : [x]; };
      return { kind, flags: b.flags.map(([a, c]) => `${a}${c}`), meta: b.meta, heads: b.heads.map((g) => `${g.title}${g.total}`), cols: b.heads.flatMap((g) => (g.cols.length ? [...g.cols, ...(g.sum ? ["計"] : [])] : [])),
        rows: b.rows.slice(0, f.per * f.k).map((r) => [r.name, ...r.parts.flatMap(part)]) };
    }
    return { kind, value: v };
  };
  const warn = (w) => (w ? `${w.head || w.count}${w.more}` : "");
  return { head, bar: { picker: [d.picker.name, d.picker.scope, d.picker.star], when: d.when }, slicer,
    panels: d.panels.map((p) => ({ title: p.title, badge: p.badge, sub: p.sub, warn: warn(p.warn), foot: p.foot, body: body(p.body) })) };
}

/** 頁の中: Web の DOM → 字の形（textOf と同じ形） */
function webText() {
  const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const tx = (el) => (el ? el.textContent : "");
  const shown = (el) => !!el && !el.hidden && getComputedStyle(el).display !== "none";
  const tabs = $$(".screen-tabs .screen-tab").filter((b) => shown(b) && !b.classList.contains("tab-more")).map((b) => tx($(".tab-name", b)));
  const mb = $("#modeBadge");
  const head = { name: tx($(".brand h1")), subtitle: tx($(".brand-sub")), version: tx($("#verBadge")).replace(/^VER/, ""), tabs,
    route: tx(mb).replace(tx($(".mb-key", mb)), ""), role: tx($("#meChip")), master: shown($("#masterBtn")), appDot: shown($("#appDot")) };
  const pick = $("#dashBar .db-pick");
  const bar = { picker: [tx($("b", pick)), tx($("small", pick)), !!$(".db-std", pick)], when: tx($("#dashBar .db-when")) };
  const groups = $$("#dashSlicer .ds-chips");
  const chips = (g) => $$(".ds-chip:not(.ds-pick)", g).map((c) => `${c.textContent}${c.classList.contains("on") ? "*" : ""}`);
  const pk = $("#dashSlicer .ds-pick");
  const slicer = $("#dashSlicer") && { periods: chips(groups[0]), month: tx($("#dashSlicer .ds-month b")), date: tx($("#dashSlicer .ds-date")), equips: chips(groups[1]),
    pick: pk ? [...pk.childNodes].filter((x) => x.nodeType === 3).map((x) => x.textContent).join("") : "", hits: tx($("#dashSlicer .ds-hits")) };
  const body = (p) => {
    const kpi = $(".dp-kpi", p);
    if (kpi) { const num = $(".dp-num", kpi); return { kind: "Kpi", num: [...num.childNodes].filter((x) => x.nodeType === 3).map((x) => x.textContent).join(""), unit: tx($("small", num)), meta: tx($(".dp-kmeta", kpi)) }; }
    const tb = $$(".db-table", p);
    if (tb.length) {
      const bh = $(".db-boardhead", p);
      const head1 = $$("thead tr:first-child th", tb[0]).slice(1).map((th) => tx(th));
      const cols = $$("thead tr:nth-child(2) th", tb[0]).map((th) => tx(th));
      const rows = tb.flatMap((t) => $$("tbody tr", t).filter((tr) => !tr.classList.contains("db-gtr")).map((tr) => [tx($("th", tr)), ...$$("td", tr).map((td) => tx(td.classList.contains("db-lots") ? $("b", td) : td))]));
      return { kind: "Board", flags: $$(".db-warn", bh).map(tx), meta: tx($(".db-meta", bh)), heads: head1, cols, rows };
    }
    if ($(".dp-empty", p)) return { kind: "Empty" };
    const svg = $(".dp-chart svg", p);
    if (svg) {
      const texts = $$("text", svg).map(tx);
      return { kind: svg.querySelector("rect[width]") && $$("text.pv-ax", svg).some((t) => /^\d+\/\d+$/.test(t.textContent)) ? "Trend" : "Bars", texts };
    }
    return { kind: "?" };
  };
  const panels = $$("#dashGrid .db-p").map((p) => {
    const sub = $(".db-psub", p), foot = $(".db-pf", p);
    return { title: tx($(".db-ph h3", p)), badge: tx($(".db-ph .db-sbadge", p)), sub: shown(sub) ? tx(sub) : "", warn: tx($(".db-ph .db-warnb", p)), foot: shown(foot) ? tx(foot) : "", body: body(p) };
  });
  return { head, bar, slicer, panels };
}

/** 字の形を正規化（空白・時刻）。Web の「…」で切った字は、GPUI の字の頭と合えば同じに */
const deep = (v) => (Array.isArray(v) ? v.map(deep) : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, deep(x)])) : typeof v === "string" ? norm(v) : v);
const same = (web, gp) => (typeof web === "string" && typeof gp === "string" && web.endsWith("…") ? gp.startsWith(web.slice(0, -1)) : JSON.stringify(web) === JSON.stringify(gp));

/** 2 つの字の形を葉まで比べ、合わない所を返す */
function diff(a, b, at = "", out = []) {
  if (a && b && typeof a === "object" && typeof b === "object") {
    const keys = Array.isArray(a) || Array.isArray(b) ? [...Array(Math.max(a.length || 0, b.length || 0)).keys()] : [...new Set([...Object.keys(a), ...Object.keys(b)])];
    if (Array.isArray(a) !== Array.isArray(b)) out.push({ at, web: a, gpui: b });
    else for (const k of keys) diff(a[k], b[k], `${at}${Array.isArray(a) ? `[${k}]` : `.${k}`}`, out);
  } else if (!same(a, b)) out.push({ at, web: a, gpui: b });
  return out;
}

// GPUI の見せる値を書き出す
sweepStale();
const WORK = ownedWork("tpa-vmcheck-");
process.once("exit", () => removeWork(WORK));
const VM = GIVEN || path.join(WORK, "vm.json");
if (!GIVEN) {
  if (!fs.existsSync(EXE)) { console.log(`NG  vm_dump がありません（cd desktop && cargo build -p lotscope-ui --example vm_dump）: ${EXE}`); process.exit(1); }
  execFileSync(EXE, [VM, "--sizes", SIZES.join(","), "--acts", ACTS_FILE], { stdio: ["ignore", "inherit", "inherit"] });
}
const dump = JSON.parse(fs.readFileSync(VM, "utf8"));
const gpui = Object.fromEntries(SIZES.map((s) => [s, deep(textOf(dump.sizes[s]))]));
const gpuiActs = Object.fromEntries(ACTS.sizes.map((s) => [s, Object.fromEntries(ACTS.acts.map((a) => [a.name, dump.acts?.[s]?.[a.name] ? deep(textOf(dump.acts[s][a.name])) : null]))]));

// Web の DOM と比べる
const h = await launch();
try {
  for (const s of SIZES) {
    const page = await h.newPage("light", parseView(s), { screen: "dash" });
    await sleep(300);
    const web = deep(await page.evaluate(webText));
    const ds = diff(web, gpui[s]);
    check(`${s}: 見出し帯・道具の段・絞りの段・パネル ${web.panels.length} 枚の字が Web の画面と同じ`, ds.length === 0 && web.panels.length > 0, ds.slice(0, 12));
    await page.context().close();
  }
  for (const s of ACTS.sizes) {
    for (const a of ACTS.acts) {
      const page = await h.newPage("light", parseView(s), { screen: "dash" });
      let missing = "";
      for (const st of a.steps) {
        const el = page.locator(`#dashScreen ${stepSel(st)}`).locator("visible=true").first();
        if (!(await el.count())) { missing = st; break; }
        await el.click();
        await sleep(150);
        await waitDash(page);
      }
      await sleep(300);
      const web = deep(await page.evaluate(webText));
      const g = gpuiActs[s][a.name];
      const ds = missing ? [{ at: "", web: `押す所「${missing}」がありません` }] : g ? diff(web, g) : [{ at: "", gpui: "vm_dump が書いていません" }];
      check(`${s}: 押す操作「${a.name}」（${a.steps.join(" → ")}）の後の字が Web の画面と同じ`, ds.length === 0, ds.slice(0, 12));
      await page.context().close();
    }
  }
} finally {
  await h.close();
}

// 焼いた答えと比べる（--bless は、Web と合ったときだけ書く）。版の番号は版を上げるたびに替わるので伏せる
const baked0 = (g) => ({ ...g, head: { ...g.head, version: "*" } });
for (const s of SIZES) gpui[s] = baked0(gpui[s]);
for (const s of ACTS.sizes) for (const a of ACTS.acts) if (gpuiActs[s][a.name]) gpuiActs[s][a.name] = baked0(gpuiActs[s][a.name]);
if (BLESS) {
  if (bad) { console.log("NG  Web と合わないので焼きません"); process.exit(1); }
  fs.writeFileSync(BAKED, JSON.stringify({ "//": "gpui-vm-check.mjs --bless が書く（GPUI の見せる値の字の形。Web の画面と合った物）。手で直さない", sizes: gpui, acts: gpuiActs }, null, 1) + "\n");
  console.log(`焼きました: ${path.relative(path.resolve(PROGRAM, ".."), BAKED)}`);
} else {
  const doc = fs.existsSync(BAKED) ? JSON.parse(fs.readFileSync(BAKED, "utf8")) : {};
  const baked = doc.sizes || {}, bakedActs = doc.acts || {};
  for (const s of SIZES) {
    const ds = baked[s] ? diff(baked[s], gpui[s]) : [{ at: "", web: "焼いた答えがありません（--bless）" }];
    check(`${s}: 焼いた答え（tests/fixtures/gpui_vm_dash.json）と同じ`, ds.length === 0, ds.slice(0, 12));
  }
  for (const s of ACTS.sizes) {
    const ds = ACTS.acts.flatMap((a) => { const b = bakedActs[s]?.[a.name]; return b ? diff(b, gpuiActs[s][a.name]).map((x) => ({ ...x, at: `${a.name}${x.at}` })) : [{ at: a.name, web: "焼いた答えがありません（--bless）" }]; });
    check(`${s}: 押す操作 ${ACTS.acts.length} 本の焼いた答えと同じ`, ds.length === 0, ds.slice(0, 12));
  }
}
console.log(`${n - bad} / ${n} OK`);
process.exit(bad ? 1 : 0);
