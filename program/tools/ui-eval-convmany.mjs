// 評価関数（開発用）: 変換表の当てる列が多い・名前が長いときに切れない・当てる列を取り込んでいるデータの列から選ぶ（版 3.124.0。利用者の依頼 2026-11-17 の 4「入力データの当てる列が複数の場合
// 表示しきれていません」。決め方: 採点「変換表の見切れ」（program/docs/SCORING_RECORDS.md の行） の B）。
//   node program/tools/ui-eval-convmany.mjs [1728x1152,1536x864,1280x720]
// 撮るだけの変換表 CONV_MANY（ui-harness.mjs。入力 4 つ・当てる列 1・2・3・5・全角 10〜17 字の名前）と同梱の「課名」（入力 1 つに 4 列）・「管理分類」（入力 6 つ）で、
// 3 つの大きさごとに:
// ① 入力の札: 当てる列の名前の字が全部要素の幅に入る（scrollWidth ≦ clientWidth）・データの印が字に重ならない・札が行からはみ出さない・
//    並びが保存した順と同じ・当てる順の番号（::before の counter）・当てる列が 1 つの札は中身の幅（▾ が名前のすぐ後ろ）
// ② 入力の名前・表の名前の欄の字が全部入る。頭の段の見出し（入力の名前・比べ方・当てる列）が行の欄と縦にそろい、字のコントラストが 4.5 以上
// ③ 判定表の見出しが切れない（字のある見出しの字が見出しの幅に入り、見出しが表の見えている幅の中）。見出しと条件の札が語の途中で折れない（見出しは空白・括弧・・ でだけ、
//    札は値・比べ方の言葉の塊の間でだけ）。入力 6 つの管理分類でも表を横に送らずに行の ↑↓× まで見える（版 3.124.0 の作った後の採点）。1280 でも判定表の行が全部（3 行）マスタの面を送らずに見える
// ④ 当てる列を選ぶ面（5 列の入力）: マスタ管理の窓の中に収まり面ごとは送らない・データ元の欄どうしが重ならない・選んだ列の名前が全部入り順が同じ・
//    「データに無い名前を足す」の欄と「足す」に届く（その点の一番上の要素が欄そのもの）・押した札が見えている
// ⑤ ↑ で順を替えて保存 → 保存した表の順と札の順が同じ（開き直しても）
// ⑥ 表示列の窓の変換表の帯（選ぶ ▾）: 表の名前・理由の字が切れない（版 3.125.0 から当てられない表は 1 行のまとめ）・列の一覧が 100px 以上残る
// ⑦ 6 つの状態（課名・CONV_MANY・セルを直す所・選ぶ面・管理分類・表示列の窓の帯）で、ボタン・札・見出し・小見出し・判定表のセルの字が枠からはみ出さない・
//    語の途中で段が替わらない・ボタンの字は 1 行・判定表に 40px 以上の空きがあればどのセルも 2 段にならない・左の一覧は 240px 以上
// ⑧ 当てる列を取り込んでいるデータの列から選ぶ（1280×720 で 1 回。版 3.147.0 に、当てる列を選ぶ前の評価関数〈版 3.44.0〉を寄せた。順を替える・面が収まるは
//    ①〜⑦ が見るので外した）: /api/data/columns がデータ元ごと（品質データ・作業実績・仕掛）の実際の列と値の見本を返す・面のデータ元ごとの段の列の数が
//    サーバーと合う・値で探せる（A5052 → 製造材質）・品質データの「合金」と仕掛の「製造材質」を選ぶと札に 2 つ（それぞれ有るデータの印）・
//    データに無い名前は手で足せて「!」・× で外すと札から消える・同じ名前の列にはほかのデータの印・Esc で閉じる・選んだ列は一覧で当たる（Conversions.matchColumn）・
//    保存すると選んだ列が選んだ順で表に残る（× で外した列は無い）
// 全部合えば終了コード 0。
import { launch, sleep, parseView, CONV_MANY, convMany, masterTab } from "./ui-harness.mjs";

const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${JSON.stringify(got).slice(0, 700)}`}`); if (!ok) fails.push(name); };
const VIEWS = (process.argv[2] || "1728x1152,1536x864,1280x720").split(",");

/** 頁の中: 入力の札ごとの測り（はみ出し・重なり・並び・番号・▾ の位置）と、名前の欄・見出しのそろい・コントラスト */
function inputsMeasure() {
  const R = (el) => el.getBoundingClientRect();
  const rgb = (c) => (c.match(/[\d.]+/g) || []).map(Number);
  const lum = ([r, g, b]) => { const f = (v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4); return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b); };
  const bg = (el) => { for (let n = el; n; n = n.parentElement) { const c = rgb(getComputedStyle(n).backgroundColor); if ((c[3] ?? 1) > 0.9) return c; } return [255, 255, 255]; };
  const contrast = (el) => { const a = lum(rgb(getComputedStyle(el).color)), b = lum(bg(el)); return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05); };
  const rows = [...document.querySelectorAll("#masterSettings .cv-ins .cv-in")].map((row) => {
    const btn = row.querySelector("[data-cv-cols]"), name = row.querySelector("[data-cv-iname]"), rr = R(row), br = R(btn);
    const aliases = [...btn.querySelectorAll(".cv-alias")].map((a) => {
      const b = a.querySelector("b"), ar = R(a), bR = R(b);
      return { name: b.textContent, fits: b.scrollWidth <= b.clientWidth + 1, inBtn: ar.left >= br.left - 1 && ar.right <= br.right + 1,
        marks: [...a.querySelectorAll(".cv-src")].every((s) => R(s).left >= bR.right - 1 && R(s).right <= ar.right + 1),
        num: /counter/.test(getComputedStyle(b, "::before").content) };
    });
    const caret = btn.querySelector(".cv-caret");
    return { input: name.value, nameFits: name.scrollWidth <= name.clientWidth + 1, aliases,
      btnInRow: br.left >= rr.left - 1 && br.right <= rr.right + 1 && br.bottom <= rr.bottom + 1,
      tail: Math.round(br.right - R(caret).right), single: aliases.length === 1,
      x: { name: Math.round(R(name).left), type: Math.round(R(row.querySelector("[data-cv-itype]")).left), cols: Math.round(br.left) } };
  });
  const h = (c) => document.querySelector(`#masterSettings .cv-inshead .${c}`);
  const head = { name: Math.round(R(h("cv-ih-n")).left), type: Math.round(R(h("cv-ih-t")).left), cols: Math.round(R(h("cv-ih-c")).left),
    contrast: Math.min(...[...document.querySelectorAll("#masterSettings .cv-ih")].map(contrast)) };
  const nm = document.querySelector("#cvName");
  return { rows, head, tableName: nm.scrollWidth <= nm.clientWidth + 1 };
}
/** 頁の中: 判定表の見出しが切れない・見えている行の数（マスタの面を送らずに） */
function gridMeasure() {
  const w = document.querySelector("#masterSettings .cv-gridwrap"), wr = w.getBoundingClientRect();
  const panel = document.querySelector("#masterOverlay .master-panel").getBoundingClientRect();
  // 見出しが語の途中で折れていない: 字ごとの位置で段が替わる所の前の字が 空白・）・・ か、替わった字が（ のときだけ
  const badBreaks = (el) => {
    const out = [];
    for (const node of [...el.childNodes].filter((n) => n.nodeType === 3)) {
      let prevTop = null;
      for (let i = 0; i < node.length; i++) {
        const rg = document.createRange(); rg.setStart(node, i); rg.setEnd(node, i + 1);
        const rc = rg.getClientRects()[0]; if (!rc || !rc.width) continue;
        if (prevTop != null && rc.top > prevTop + 4 && !/[\s）)・]/.test(node.data[i - 1]) && !/[（(]/.test(node.data[i])) out.push(node.data.slice(Math.max(0, i - 3), i) + "／" + node.data.slice(i, i + 3));
        prevTop = rc.top;
      }
    }
    return out;
  };
  const ths = [...w.querySelectorAll("thead th")].filter((th) => th.textContent.trim()).map((th) => { const r = th.getBoundingClientRect();
    return { t: th.textContent.trim(), fits: th.scrollWidth <= th.clientWidth + 1, inside: r.left >= wr.left - 1 && r.right <= wr.right + 1, breaks: badBreaks(th) }; });
  // 条件の札の塊（値・比べ方の言葉）が 1 段に収まる（塊の途中で折れない）
  const units = [...w.querySelectorAll(".cv-c .cv-cw")].filter((u) => u.getClientRects().length > 1).map((u) => u.textContent);
  const raBtns = [...w.querySelectorAll("td.cv-ra .icon-btn")].filter((b) => b.offsetParent !== null);   // 狭い表では ↑↓× の代わりに「⋯」
  const ra = raBtns.filter((b) => { const r = b.getBoundingClientRect(); return r.right > wr.right + 1 || r.left < wr.left - 1; }).length + (raBtns.length ? 0 : 1);
  const rows = [...w.querySelectorAll("tbody tr[data-r]")];
  return { ths, units, ra, hscroll: w.scrollWidth - w.clientWidth, rows: rows.length, seen: rows.filter((r) => r.getBoundingClientRect().bottom <= Math.min(panel.bottom, wr.bottom) + 1).length,
    scroll: document.querySelector("#masterSettings").scrollTop };
}
/** 頁の中: 変換表のタブ（と表示列の窓の変換表の帯・選ぶ面）の字の崩れを数える */
function auditPage() {
  const vis = (el) => { const r = el.getBoundingClientRect(); return el.offsetParent !== null && r.width > 0 && r.height > 0; };
  const texts = (el) => { const out = [], tw = document.createTreeWalker(el, NodeFilter.SHOW_TEXT); for (let n; (n = tw.nextNode());) if (n.data.trim()) out.push(n); return out; };
  const lines = (el) => { const tops = []; for (const n of texts(el)) { const rg = document.createRange(); rg.selectNodeContents(n);
    for (const r of rg.getClientRects()) if (r.width > 0.5 && !tops.some((t) => Math.abs(t - r.top) < 4)) tops.push(r.top); } return tops.length; };
  const badBreaks = (el) => {
    const out = [];
    for (const node of texts(el)) {
      let prevTop = null;
      for (let i = 0; i < node.length; i++) {
        const rg = document.createRange(); rg.setStart(node, i); rg.setEnd(node, i + 1);
        const rc = rg.getClientRects()[0]; if (!rc || !rc.width) continue;
        if (prevTop != null && rc.top > prevTop + 4 && !/[\s）)・･/_,、]/.test(node.data[i - 1]) && !/[（(\s]/.test(node.data[i])) out.push(node.data.slice(Math.max(0, i - 4), i) + "／" + node.data.slice(i, i + 4));
        prevTop = rc.top;
      }
    }
    return out;
  };
  const scope = ["#masterSettings", ".cv-colpop", "#lcConv"].map((s) => document.querySelector(s)).filter(Boolean);
  const all = (sel) => scope.flatMap((r) => [...r.querySelectorAll(sel)]).filter(vis);
  const name = (el) => (el.textContent || "").trim().slice(0, 24);
  const btns = all("button:not(.cv-cbtn):not(.cv-colsbtn):not(.sh-item)");
  const out = [], multi = [], breaks = [];
  for (const b of btns) {
    const br = b.getBoundingClientRect();
    for (const n of texts(b)) { const rg = document.createRange(); rg.selectNodeContents(n);
      for (const r of rg.getClientRects()) if (r.width > 0.5 && (r.left < br.left - 1 || r.right > br.right + 1 || r.top < br.top - 1 || r.bottom > br.bottom + 1)) { out.push(name(b)); break; } }
    if (lines(b) > 1) multi.push(name(b));
  }
  for (const el of [...btns, ...all(".cv-grid th, .cv-lgrp, .sh-list-head, .cv-ih, .cv-c, .cv-cpsrc h5, .cv-cphead b, .lc-cvi b, .cv-tag, .cv-lab, .sh-item b")]) {
    const bb = badBreaks(el); if (bb.length) breaks.push(`${name(el)}: ${bb.join(" ")}`);
  }
  const w = document.querySelector("#masterSettings .cv-gridwrap"), t = w && w.querySelector(".cv-grid");
  let gap = 0; const two = [];
  if (w && vis(w)) {
    // 空き＝判定表を置く欄の中の幅（版 3.124.0 から枠は表の幅に合う）と表の幅の差
    const par = w.parentElement, ps = getComputedStyle(par);
    gap = Math.round(par.clientWidth - parseFloat(ps.paddingLeft) - parseFloat(ps.paddingRight) - 2 - t.getBoundingClientRect().width);
    for (const el of [...w.querySelectorAll("thead th, .cv-c")].filter(vis)) if (lines(el) > 1) two.push(name(el));
    for (const ta of [...w.querySelectorAll("[data-cv-out]")].filter(vis)) {
      const lh = parseFloat(getComputedStyle(ta).lineHeight) || 18; if (ta.scrollHeight > lh * 1.6 + 8) two.push(ta.value.slice(0, 20));
    }
  }
  const list = document.querySelector("#masterSettings .sh-list");
  return { out, multi, breaks, gap, two, list: list && vis(list) ? Math.round(list.getBoundingClientRect().width) : 999 };
}
const pickTable = (p, name) => p.evaluate((n) => [...document.querySelectorAll("[data-cv-pick]")].find((b) => b.querySelector("b")?.textContent === n)?.click(), name);

/** ⑧ 当てる列を取り込んでいるデータの列から選ぶ（新しい表の下書きで。最後に保存して、選んだ列が表に残るかを見る。⑧ は最後に流すので、ほかの確かめの表は変わらない） */
async function pickFromData(app) {
  const p = await app.newPage("light", parseView("1280x720")), tag = "［1280x720］⑧ ";
  const errors = [];
  p.on("pageerror", (e) => errors.push(e.message));
  p.on("dialog", (d) => d.accept());
  const api = await p.evaluate(async () => (await (await fetch("/api/data/columns")).json()).sources);
  const by = Object.fromEntries(api.map((s) => [s.key, s]));
  check(`${tag}データ元ごとの列（品質データ・作業実績・仕掛）と値の見本`, ["lot", "work", "src:wip"].every((k) => by[k] && by[k].columns.length > 5)
    && by.lot.columns.some((c) => c.column === "合金") && by["src:wip"].columns.some((c) => c.column === "製造材質" && c.samples.length), api.map((s) => [s.key, s.columns.length, s.error]));
  await p.click("#masterBtn"); await p.waitForSelector("#masterOverlay:not(.hidden)");
  await masterTab(p, "conv"); await p.waitForSelector("[data-cv-save]"); await sleep(500);
  await p.click("[data-cv-new]"); await sleep(300);
  await p.fill("#cvName", "試しの材質"); await p.press("#cvName", "Tab");
  await p.click('[data-cv-cols="0"]'); await p.waitForSelector(".cv-cpi"); await sleep(300);
  const secs = await p.$$eval(".cv-cpsrc", (xs) => xs.map((s) => ({ name: s.querySelector("h5").textContent, n: s.querySelectorAll(".cv-cpi").length })));
  check(`${tag}データ元ごとの段に列が並ぶ（数がサーバーと合う）`, secs.length === api.length && secs.every((s, i) => s.n === api[i].columns.length), { secs, api: api.map((s) => s.columns.length) });
  await p.fill("[data-cp-q]", "A5052"); await sleep(200);
  const found = await p.$$eval(".cv-cpi b", (xs) => xs.map((b) => b.firstChild.textContent));
  check(`${tag}値で探せる（A5052 → 製造材質）`, found.includes("製造材質") && !found.includes("ロット番号"), found);
  await p.fill("[data-cp-q]", ""); await sleep(200);
  const pick = async (sec, col) => p.evaluate(({ sec, col }) => { const s = [...document.querySelectorAll(".cv-cpsrc")][sec]; [...s.querySelectorAll(".cv-cpi")].find((l) => l.querySelector("b").firstChild.textContent === col).querySelector("input").click(); }, { sec, col });
  const iLot = api.findIndex((s) => s.key === "lot"), iWip = api.findIndex((s) => s.key === "src:wip");
  await pick(iLot, "合金"); await sleep(150); await pick(iWip, "製造材質"); await sleep(200);
  const btn = await p.$$eval('[data-cv-cols="0"] .cv-alias', (xs) => xs.map((x) => ({ name: x.querySelector("b").textContent, tags: [...x.querySelectorAll(".cv-src")].map((i) => i.title) })));
  check(`${tag}札に 2 つ（それぞれ有るデータの印。合金は仕掛に無い）`, btn.length === 2 && btn[0].name === "合金" && btn[0].tags.some((x) => x.startsWith(by.lot.name)) && !btn[0].tags.some((x) => x.startsWith(by["src:wip"].name))
    && btn[1].name === "製造材質" && btn[1].tags[0].startsWith(by["src:wip"].name), btn);
  await p.fill("[data-cp-own]", "計算した材質"); await p.click("[data-cp-add]"); await sleep(150);
  const own = await p.$$eval('[data-cv-cols="0"] .cv-alias', (xs) => xs.map((x) => [x.querySelector("b").textContent, x.querySelector(".cv-src.is-none") ? "!" : ""]));
  check(`${tag}データに無い名前を手で足すと「!」`, own.length === 3 && own[2][0] === "計算した材質" && own[2][1] === "!", own);
  await p.click('[data-cp-drop="2"]'); await sleep(150);
  const dropped = await p.$$eval('[data-cv-cols="0"] .cv-alias b', (xs) => xs.map((b) => b.textContent));
  check(`${tag}× で外すと札から消える`, dropped.join() === "合金,製造材質", dropped);
  const also = await p.evaluate(() => [...document.querySelectorAll(".cv-cpsrc")].map((s) => [...s.querySelectorAll(".cv-cpi")].find((l) => l.querySelector("b").firstChild.textContent === "ロット番号")?.querySelectorAll(".cv-also .cv-src").length));
  const has = also.filter((x) => x != null);   // ロット番号の無いデータ（試験用のマスタ。版 3.53.0）は数えない
  check(`${tag}同じ名前の列には、ほかのデータの印（ロット番号は 3 つのデータに有る → ほか 2 つ）`, has.length === 3 && has.every((x) => x === 2), also);
  await p.keyboard.press("Escape"); await sleep(150);
  check(`${tag}Esc で閉じる`, !(await p.$(".cv-colpop")), "");
  const match = await p.evaluate(({ lot, wip }) => { const cs = ["製造材質", "合金"]; return [Conversions.matchColumn(cs, lot), Conversions.matchColumn(cs, wip)]; },
    { lot: by.lot.columns.map((c) => c.column), wip: by["src:wip"].columns.map((c) => c.column) });
  check(`${tag}品質データでは「合金」、仕掛では「製造材質」に当たる`, match[0] === "合金" && match[1] === "製造材質", match);
  await p.click("[data-cv-save]"); await sleep(800);
  const saved = await p.evaluate(async () => (await (await fetch("/api/masters/conversions")).json()).items.find((x) => x.name === "試しの材質"));
  check(`${tag}保存すると選んだ列が選んだ順で表に残り、× で外した列は無い`, saved?.inputs[0].columns.join() === "合金,製造材質", saved && saved.inputs);
  check(`${tag}頁の誤りが無い`, !errors.length, errors);
  await p.context().close();
}

const app = await launch();
try {
  for (const v of VIEWS) {
    const VIEW = parseView(v), tag = `［${v}］`;
    const p = await app.newPage("light", VIEW);
    const errors = [];
    p.on("pageerror", (e) => errors.push(e.message));
    p.on("dialog", (d) => d.accept());
    await p.click("#masterBtn"); await p.waitForSelector("#masterOverlay:not(.hidden)"); await sleep(600);
    await convMany(p, true); await sleep(700);

    // ①②: CONV_MANY
    const m = await p.evaluate(inputsMeasure);
    const all = m.rows.flatMap((r) => r.aliases);
    check(`${tag}① 当てる列の名前が全部入り、札の中・印が字に重ならない（1・2・3・5 列）`, m.rows.map((r) => r.aliases.length).join() === "1,2,3,5"
      && all.every((a) => a.fits && a.inBtn && a.marks) && m.rows.every((r) => r.btnInRow), m.rows);
    check(`${tag}① 並びが保存した順と同じで、当てる順の番号がある`, m.rows.every((r, i) => r.aliases.map((a) => a.name).join("|") === CONV_MANY.inputs[i].columns.join("|")) && all.every((a) => a.num),
      m.rows.map((r) => r.aliases.map((a) => a.name)));
    const one = m.rows.find((r) => r.single);
    check(`${tag}① 当てる列が 1 つの札は中身の幅（▾ が名前のすぐ後ろ）`, one && one.tail <= 12, one);
    check(`${tag}② 入力の名前・表の名前の字が全部入る`, m.tableName && m.rows.every((r) => r.nameFits), { table: m.tableName, rows: m.rows.map((r) => [r.input, r.nameFits]) });
    check(`${tag}② 見出し（入力の名前・比べ方・当てる列）が行の欄と縦にそろう（±10px）`, m.rows.every((r) => Math.abs(r.x.name - m.head.name) <= 10 && Math.abs(r.x.type - m.head.type) <= 10 && Math.abs(r.x.cols - m.head.cols) <= 10),
      { head: m.head, rows: m.rows.map((r) => r.x) });
    check(`${tag}② 見出しの字のコントラストが 4.5 以上`, m.head.contrast >= 4.5, m.head.contrast);
    // ③
    const g = await p.evaluate(gridMeasure);
    check(`${tag}③ 判定表の見出しが切れない（CONV_MANY）`, g.ths.every((t) => t.fits && t.inside), g.ths);
    check(`${tag}③ 見出し・条件の札が語の途中で折れない・横に送らずに ↑↓× まで入る（CONV_MANY）`, g.ths.every((t) => !t.breaks.length) && !g.units.length && g.ra === 0 && g.hscroll <= 1, { ths: g.ths.filter((t) => t.breaks.length), units: g.units, ra: g.ra, h: g.hscroll });
    check(`${tag}③ 判定表の行が全部、マスタの面を送らずに見える`, g.scroll === 0 && g.seen === g.rows && g.rows === CONV_MANY.rows.length, g);

    // ④ 選ぶ面（5 列の入力）
    await p.click('[data-cv-cols="3"]'); await p.waitForSelector(".cv-cpi"); await sleep(500);
    const pop = await p.evaluate(() => {
      const R = (el) => el.getBoundingClientRect(), el = document.querySelector(".cv-colpop"), r = R(el), m = R(document.querySelector("#masterOverlay .master-panel"));
      const secs = [...el.querySelectorAll(".cv-cpsrc")].map(R);
      let overlap = 0;
      for (let i = 0; i < secs.length; i++) for (let j = i + 1; j < secs.length; j++) {
        const a = secs[i], b = secs[j], w = Math.min(a.right, b.right) - Math.max(a.left, b.left), h = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
        if (w > 1 && h > 1) overlap++;
      }
      const hit = (q) => { const n = el.querySelector(q), rr = R(n), at = document.elementFromPoint(rr.left + rr.width / 2, rr.top + rr.height / 2); return !!at && (at === n || n.contains(at)); };
      const chosen = [...el.querySelectorAll(".cv-cpchosen .cv-alias b")].map((b) => ({ name: b.textContent, fits: b.scrollWidth <= b.clientWidth + 1, num: /counter/.test(getComputedStyle(b, "::before").content) }));
      const anchor = R(document.querySelector('#masterSettings [data-cv-cols="3"]'));
      return { box: { l: r.left - m.left, r: m.right - r.right, b: m.bottom - r.bottom, t: r.top - m.top }, scroll: el.scrollHeight - el.clientHeight, overlap, secs: secs.length,
        chosen, own: hit("[data-cp-own]"), add: hit("[data-cp-add]"), anchor: anchor.bottom > m.top + 40 && anchor.top < r.top };
    });
    check(`${tag}④ 面がマスタ管理の窓の中に収まり、面ごとは送らない`, pop.box.l >= 0 && pop.box.r >= 0 && pop.box.b >= 0 && pop.box.t >= 0 && pop.scroll <= 1, pop);
    check(`${tag}④ データ元の欄どうしが重ならない`, pop.secs >= 3 && pop.overlap === 0, pop);
    check(`${tag}④ 選んだ列の名前が全部入り、順と番号が同じ`, pop.chosen.map((c) => c.name).join("|") === CONV_MANY.inputs[3].columns.join("|") && pop.chosen.every((c) => c.fits && c.num), pop.chosen);
    check(`${tag}④ 「データに無い名前を足す」の欄と「足す」に届く・押した札が見えている`, pop.own && pop.add && pop.anchor, pop);
    // ⑤ ↑ で順を替えて保存
    await p.click('.cv-colpop [data-cp-up="1"]'); await sleep(300);
    const want = [CONV_MANY.inputs[3].columns[1], CONV_MANY.inputs[3].columns[0], ...CONV_MANY.inputs[3].columns.slice(2)];
    await p.click(".cv-colpop [data-cp-close]"); await sleep(200);
    await p.click("[data-cv-save]"); await sleep(1200);
    const saved = await p.evaluate(async (n) => (await (await fetch("/api/masters/conversions")).json()).items.find((x) => x.name === n).inputs[3].columns, CONV_MANY.name);
    await pickTable(p, "課名"); await sleep(500); await pickTable(p, CONV_MANY.name); await sleep(600);
    const shown = await p.$$eval('#masterSettings [data-cv-cols="3"] .cv-alias b', (xs) => xs.map((b) => b.textContent));
    check(`${tag}⑤ ↑ で替えた順が保存され、開き直しても札の順が同じ`, saved.join("|") === want.join("|") && shown.join("|") === want.join("|"), { saved, shown, want });

    // ①③ 同梱の課名（入力 1 つに 4 列）と管理分類（入力 6 つ）
    for (const name of ["課名", "管理分類"]) {
      await pickTable(p, name); await sleep(600);
      const k = await p.evaluate(inputsMeasure), kg = await p.evaluate(gridMeasure);
      const ka = k.rows.flatMap((r) => r.aliases);
      check(`${tag}① ${name}: 当てる列の名前が全部入り、印が重ならない`, ka.length >= 4 && ka.every((a) => a.fits && a.inBtn && a.marks) && k.rows.every((r) => r.btnInRow && r.nameFits), k.rows);
      check(`${tag}③ ${name}: 判定表の見出しが切れない`, kg.ths.every((t) => t.fits && t.inside), kg.ths);
      check(`${tag}③ ${name}: 見出し・条件の札が語の途中で折れない・横に送らずに ↑↓× まで入る`, kg.ths.every((t) => !t.breaks.length) && !kg.units.length && kg.ra === 0 && kg.hscroll <= 1,
        { ths: kg.ths.filter((t) => t.breaks.length), units: kg.units.slice(0, 5), ra: kg.ra, h: kg.hscroll });
    }

    // ⑥ 表示列の窓の変換表の帯
    await p.click("#masterCloseBtn"); await sleep(500);
    await p.click("#tabList").catch(() => {}); await sleep(300);
    await p.click("#llColBtn"); await sleep(700);
    await p.click("[data-cv-more]"); await sleep(500);
    const band = await p.evaluate(() => {
      const items = [...document.querySelectorAll("#lcConv .lc-cvi")].map((l) => { const r = l.getBoundingClientRect();
        return { t: l.textContent.trim().slice(0, 30), ok: [...l.querySelectorAll("b, small")].every((x) => x.scrollWidth <= x.clientWidth + 1 && x.getBoundingClientRect().right <= r.right + 1) }; });
      const list = document.querySelector("#lcList").getBoundingClientRect(), foot = document.querySelector("#llColumnPanel").getBoundingClientRect();
      // 版 3.125.0 から当てられない表は 1 行のまとめ（details の summary）に畳む: まとめの字も枠の中で、名前の途中で折れない
      const sum = document.querySelector("#lcConv .lc-cvnone summary");
      if (sum) { const r = sum.getBoundingClientRect(); items.push({ t: sum.textContent.trim(), ok: sum.scrollWidth <= sum.clientWidth + 1 && [...sum.querySelectorAll(".lc-nb")].every((x) => x.getClientRects().length === 1 && x.getBoundingClientRect().right <= r.right + 1) }); }
      return { items, mine: items.some((x) => x.t.includes("当てる列が多い")), list: Math.round(Math.min(list.bottom, foot.bottom) - list.top) };
    });
    check(`${tag}⑥ 表示列の窓の変換表の帯: 表の名前・理由が切れない`, band.mine && band.items.every((x) => x.ok), band.items.filter((x) => !x.ok));
    check(`${tag}⑥ 帯を開いても列の一覧が 100px 以上残る`, band.list >= 100, band.list);
    check(`${tag}頁の誤りが無い`, !errors.length, errors);
    await p.click("#lcClose").catch(() => {}); await sleep(300);
    await convMany(p, false);
    await p.context().close();

    // ⑦ 変換表のタブ全体の汎用の確かめ（版 3.124.0 の採点し直しで出た崩れを止める）: 6 つの状態で、ボタン・札・見出し・小見出し・判定表のセルの
    //    字が枠からはみ出さない・語の途中で段が替わらない・ボタンの字は 1 行・判定表に 40px 以上の空きがあればどのセルも 2 段にならない・左の一覧は 240px で小見出しが 1 行
    const q = await app.newPage("light", VIEW);
    const qerr = []; q.on("pageerror", (e) => qerr.push(e.message)); q.on("dialog", (d) => d.accept());
    await q.click("#masterBtn"); await q.waitForSelector("#masterOverlay:not(.hidden)"); await sleep(600);
    await masterTab(q, "conv"); await q.waitForSelector("[data-cv-pick]"); await sleep(500);
    const audit = async (state) => {
      const a = await q.evaluate(auditPage);
      check(`${tag}⑦ ${state}: 字が枠からはみ出さない・語の途中で折れない・ボタンは 1 行`, !a.out.length && !a.breaks.length && !a.multi.length, a);
      check(`${tag}⑦ ${state}: 判定表に 40px 以上の空きがあれば 2 段のセルが無い・左の一覧は 240px 以上`, (a.gap < 40 || !a.two.length) && a.list >= 239, { gap: a.gap, two: a.two, list: a.list });
    };
    await pickTable(q, "課名"); await sleep(600); await audit("convx-ka");
    await convMany(q, true); await sleep(700); await audit("convx");
    await q.click(`[data-cv-cell="0|${CONV_MANY.inputs[3].name}"]`); await sleep(500); await audit("convx-cell");
    await q.click("[data-cv-close]"); await sleep(300);
    await q.click('[data-cv-cols="3"]'); await q.waitForSelector(".cv-cpi"); await sleep(500); await audit("convx-cols");
    await q.click(".cv-colpop [data-cp-close]"); await sleep(200);
    await pickTable(q, "管理分類"); await sleep(700); await audit("convx-kanri");
    await q.click("#masterCloseBtn"); await sleep(500);
    await q.click("#tabList").catch(() => {}); await sleep(300);
    await q.click("#llColBtn"); await sleep(700); await q.click("[data-cv-more]"); await sleep(500); await audit("convx-plan");
    check(`${tag}⑦ 頁の誤りが無い`, !qerr.length, qerr);
    await q.click("#lcClose").catch(() => {}); await sleep(300);
    await convMany(q, false);
    await q.context().close();
  }
  await pickFromData(app);
} finally {
  await app.close();
}
console.log(fails.length ? `NG ${fails.length} 件` : "OK");
process.exit(fails.length ? 1 : 0);
