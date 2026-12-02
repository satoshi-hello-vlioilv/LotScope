// 評価関数（開発用）: 「品質」のタブも汎用のグループに・2 段の見出し（版 3.128.0。利用者の改良依頼 8・2026-11-27。決め方: 採点「『品質』のタブも汎用のグループに」（program/docs/SCORING_RECORDS.md の行） の C）。
//   node program/tools/ui-eval-qualitytab.mjs
// 品質関係のデータ元 2 つ（クレーム台帳・検査成績。グループ「品質」。ui-harness の qualitySources）を足した場面で:
// ① 見出しに「品質」の字のタブは 1 つ（前の決まったタブ #tabList・2 番目）・2 段目の札が 品質データ・クレーム台帳・検査成績 で、初めて開くと品質データ・
//    一覧の件数がサーバーの /api/lotlist と同じ・グループのタブに「› 札の名前」を添えない・窓の答えの品質データは group 品質・name 品質データ・groupSet 空
// ② Alt＋1 でダッシュボードから「品質」のタブ（前に開いた札）・札のクレーム台帳へ移って Alt＋1 でもクレーム台帳のまま
// ③ 足す道: 2 段目の「＋ データ元を足す」→ マスタ管理のデータ元の足す欄（グループの札「品質」が選ばれている）→ 名前と場所を入れて足すと
//    窓の答えのグループが「品質」・2 段目に札が増える（後で消す）。データ元の表の「品質」の見出しにも「＋ ここに足す」
// ④ 外へ出す: 品質データをグループなしへ（右クリックの「グループなし」）→ 窓の groupSet が「-」・見出しに決まったタブ「品質データ」（#tabList）が戻り、
//    グループ「品質」は残りの 2 つの汎用のタブ・2 段目は品質データの札 1 枚・Alt＋1 は品質データ。「品質」へ戻すと #tabList が「品質」に戻る
// ⑤ 前の覚え: tpa.tabs.v1 の list の名前（異常ロット）と並び（仕掛の後ろ）が「品質」のタブに効く（頁を読み直す）
// ⑥ 跳ねない（版 3.131.0 から、グループの外の印〈点線の枠の空の四角〉があっても同じ）: 品質データ・クレーム台帳・仕掛・実績・スケジュールで、2 段目の高さ・一覧の面の上の位置が同じ（±1px。絞り込みの段もスケジュールのほかは同じ）。
//   グループに入っていない仕掛の 2 段目は札でなく、共有のファイルとグループに入っていない事と「グループに入れる ▾」（版 3.130.0）
// ⑦ コントラスト: 2 段目の選んでいない札の字・「データ元を管理…」「＋ データ元を足す」の字と枠・作業実績の「設備」の字が、地（見出しと同じ
//    グラデーションの両端 #1c3550・#2b5f79）と 4.5 以上。選んだ見出しのタブの字も 4.5 以上
// ⑧ 欄を開くと題（品質データ）が見える位置へ送る（表を下まで送ってから「変える…」）
// ⑨ タブの権限: 品質データを出さない人（hiddenTabs に lot）は #tabList が出ず、グループ「品質」は残りの 2 つで汎用のタブ
// ⑩ 3 つの大きさ（1728・1536・1280）: 見出しの帯が窓に収まり右端の「終了」が見える・「品質」のタブが「ほか」に入らない・2 段目が 1 段で札の字が切れない・最後のタブと状態の札の間が 8px 以上
// 全部合えば終了コード 0。
import { launch, sleep, parseView, qualitySources } from "./ui-harness.mjs";

const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${JSON.stringify(got).slice(0, 1500)}`}`); if (!ok) fails.push(name); };
const items = (p) => p.evaluate(async () => (await (await fetch("/api/sources", { cache: "no-store" })).json()).items);
const lotOf = async (p) => (await items(p)).find((x) => x.key === "lot");
const chips = (p) => p.$$eval("#llEquipBar .eq-chip", (cs) => cs.filter((c) => !c.hidden).map((c) => ({ t: c.textContent.trim(), on: c.getAttribute("aria-selected") === "true", k: c.dataset.equip })));
// グループに入っていない元の 2 段目（版 3.130.0）: 札は無く、共有のファイルの名前とグループに入っていない事・「グループに入れる ▾」
const oneBar = (p) => p.evaluate(() => { const b = document.querySelector("#llEquipBar"), o = b && b.querySelector(".eq-one"); if (!o) return null;
  const f = o.querySelector(".eq-file"), w = o.querySelector(".eq-why"), r = o.getBoundingClientRect();
  return { kind: b.dataset.kind, chips: b.querySelectorAll(".eq-chip").length, file: f && f.textContent, place: f && f.title, why: w && w.textContent,
    cut: [f, w].filter(Boolean).some((x) => x.scrollWidth > x.clientWidth + 1), lines: ((el) => { const w = document.createTreeWalker(el, NodeFilter.SHOW_TEXT), cs = []; let t; while ((t = w.nextNode())) { if (!t.textContent.trim()) continue; const rg = document.createRange(); rg.selectNodeContents(t); for (const q of rg.getClientRects()) if (q.width > 0) cs.push((q.top + q.bottom) / 2); }
      cs.sort((a, b) => a - b); return cs.reduce((n, c, i) => n + (i && c - cs[i - 1] > 6 ? 1 : 0), cs.length ? 1 : 0); })(o),
    put: !!b.querySelector("[data-ll-ingroup]"), inBar: r.bottom <= b.getBoundingClientRect().bottom + 1,
    // 版 3.131.0: グループの外の印（点線の枠の小さな空の四角）が「グループに入っていません」の前にあり、2 段目の中に収まる（色だけで分けない）
    mark: ((m) => { if (!m || !w) return null; const q = m.getBoundingClientRect(), cs = getComputedStyle(m), rg = document.createRange(); rg.selectNodeContents(w); const tx = [...rg.getClientRects()].filter((x) => x.width > 0 && x.left > q.right - 1)[0];
      return { w: Math.round(q.width), h: Math.round(q.height), dashed: cs.borderTopStyle === "dashed", before: !!tx && q.right <= tx.left + 1 && Math.abs((q.top + q.bottom) / 2 - (tx.top + tx.bottom) / 2) <= 4,
        inBar: q.top >= b.getBoundingClientRect().top && q.bottom <= b.getBoundingClientRect().bottom }; })(o.querySelector(".eq-why .eq-out")) }; });
const tabs = (p) => p.$$eval(".screen-tabs [data-screen]", (bs) => bs.filter((b) => !b.hidden && getComputedStyle(b).display !== "none")
  .map((b) => ({ s: b.dataset.screen, id: b.id, t: (b.querySelector(".tab-name") || b).textContent.trim(), sel: b.getAttribute("aria-selected") === "true", cur: !!b.querySelector(".tab-cur") })));
const count = (p) => p.$eval("#llCount", (x) => x.textContent.replace(/[^\d]/g, "")).catch(() => "");
const serverCount = (p) => p.evaluate(async () => String((await (await fetch("/api/lotlist?page_size=1")).json()).count));
const geo = (p) => p.evaluate(() => {
  const r = (s) => { const e = document.querySelector(s); if (!e) return null; const b = e.getBoundingClientRect(); return { top: Math.round(b.top), h: Math.round(b.height), l: Math.round(b.left), r: Math.round(b.right) }; };
  return { bar: r("#llEquipBar"), filter: r("#llFilterBar"), panel: r("#lotListScreen .ll-panel"), W: innerWidth };
});
const openSources = async (p) => {
  if (!(await p.$("#masterOverlay:not(.hidden)"))) { await p.click("#masterBtn"); await p.waitForSelector("#masterOverlay:not(.hidden)"); }
  await p.evaluate(() => document.querySelector('#masterTabs [data-tab="sources"]').click()); await p.waitForSelector("#masterSettings tr.sr-row"); await sleep(700);
};
const closeMaster = async (p) => { await p.click("#masterCloseBtn").catch(() => {}); await sleep(500); };
const rightClick = async (p, key) => {
  await p.evaluate((k) => document.querySelector(`#masterSettings tr.sr-row[data-key="${k}"]`).scrollIntoView({ block: "center" }), key); await sleep(150);
  const b = await (await p.$(`#masterSettings tr.sr-row[data-key="${key}"] .sr-nm`)).boundingBox();
  await p.mouse.click(b.x + 30, b.y + b.height / 2, { button: "right" }); await sleep(350);
};
const pickMenu = (p, label) => p.evaluate((l) => { const b = [...document.querySelectorAll(".tpa-menu button[role=menuitem]")].find((x) => x.querySelector("span")?.textContent.trim() === l); if (b) b.click(); return !!b; }, label);
/** 相対輝度とコントラスト比（WCAG） */
const CONTRAST = `(() => {
  const lum = (c) => { const m = String(c).match(/[\\d.]+/g).map(Number); const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; };
    return 0.2126 * f(m[0]) + 0.7152 * f(m[1]) + 0.0722 * f(m[2]); };
  const ratio = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
  return { lum, ratio };
})()`;

const app = await launch();
try {
  const errors = [];
  for (const view of ["1728x1152", "1536x864", "1280x720"].map(parseView)) {
    const tag = `${view.width}×${view.height}`, full = view.width === 1728;
    const p = await app.newPage("light", view);
    p.on("pageerror", (e) => errors.push(`${tag} ${e.message}`));
    await qualitySources(p, true); await sleep(1200);
    await p.click("#tabList"); await sleep(2500);
    // ①
    const t1 = await tabs(p), c1 = await chips(p), lot = await lotOf(p);
    const q = t1.filter((t) => t.t === "品質");
    check(`① ${tag} 見出しに「品質」のタブは 1 つ（#tabList・2 番目・選ばれている・「›」なし）`, q.length === 1 && q[0].id === "tabList" && t1[1].id === "tabList" && q[0].sel && !t1.some((t) => t.cur), t1);
    check(`① ${tag} 2 段目の札が 品質データ・クレーム台帳・検査成績 で、初めは品質データ`, c1.map((c) => c.t).join() === "品質データ,クレーム台帳,検査成績" && c1[0].on, c1);
    const [n1, w1] = [await count(p), await serverCount(p)];
    check(`① ${tag} 一覧の件数（${n1}）がサーバーと同じ（${w1}）`, n1 && n1 === w1, { n1, w1 });
    check(`① ${tag} 窓の答え: 品質データは group 品質・name 品質データ・groupSet 空・groupDefault 品質`,
      lot.group === "品質" && lot.name === "品質データ" && !lot.groupSet && lot.groupDefault === "品質", { group: lot.group, name: lot.name, set: lot.groupSet, def: lot.groupDefault });
    // ⑩
    const hd = await p.evaluate(() => { const h = document.querySelector("header"), q = [...h.querySelectorAll("button")].pop(), bar = document.querySelector("#llEquipBar");
      return { over: h.scrollWidth > h.clientWidth + 1, right: Math.round(q.getBoundingClientRect().right), W: innerWidth, more: document.querySelector("#tabList").hidden,
        barH: Math.round(bar.getBoundingClientRect().height), cut: [...bar.querySelectorAll(".eq-chip, .eq-manage")].filter((x) => !x.hidden).some((x) => x.scrollWidth > x.clientWidth + 1),
        barOver: bar.scrollWidth > bar.clientWidth + 1,
        gap: (() => { const t = [...document.querySelectorAll(".screen-tabs > *")].filter((x) => !x.hidden && getComputedStyle(x).display !== "none").pop();
          return Math.round(document.querySelector(".header-right").getBoundingClientRect().left - t.getBoundingClientRect().right); })() }; });
    check(`⑩ ${tag} 見出しの帯が窓に収まり右端が見える・「品質」のタブが「ほか」に入らない`, !hd.over && hd.right <= hd.W && !hd.more, hd);
    check(`⑩ ${tag} 2 段目が 1 段（高さ 46px 以下）で札とボタンの字が切れない・横にはみ出さない`, hd.barH <= 46 && !hd.cut && !hd.barOver, hd);
    check(`⑩ ${tag} 見出しの最後のタブと状態の札（データ元: …）の間が 8px 以上（${hd.gap}px）`, hd.gap >= 8, hd);
    // ⑦
    const ct = await p.evaluate(`(() => { const C = ${CONTRAST}; const ends = ["rgb(28, 53, 80)", "rgb(43, 95, 121)"];
      const bar = document.querySelector("#llEquipBar"), out = [];
      const add = (what, color) => out.push([what, Math.min(...ends.map((e) => C.ratio(color, e))).toFixed(2)]);
      bar.querySelectorAll(".eq-chip:not([aria-selected=true])").forEach((c) => add("札 " + c.textContent.trim(), getComputedStyle(c).color));
      bar.querySelectorAll(".eq-manage").forEach((b) => { add("字 " + b.textContent.trim(), getComputedStyle(b).color); add("枠 " + b.textContent.trim(), getComputedStyle(b).borderTopColor); });
      const sel = document.querySelector(".screen-tabs .screen-tab[aria-selected=true]"); add("見出しの選んだタブ", getComputedStyle(sel).color);
      return out; })()`);
    check(`⑦ ${tag} 2 段目の字と枠・選んだ見出しのタブの字が地と 4.5 以上`, ct.length >= 5 && ct.every((x) => +x[1] >= 4.5), ct);
    // ⑥（品質データ・クレーム台帳・仕掛・実績・スケジュール）
    const g = [["品質データ", await geo(p)]];
    await p.evaluate(() => [...document.querySelectorAll("#llEquipBar .eq-chip")].find((c) => c.textContent.trim() === "クレーム台帳").click()); await sleep(1500);
    g.push(["クレーム台帳", await geo(p)]);
    await p.click('.screen-tabs [data-screen="src:wip"]'); await sleep(1800); g.push(["仕掛", await geo(p)]);
    const cw = await chips(p), ow = await oneBar(p);
    await p.click("#llEquipBar [data-ll-ingroup]").catch(() => {}); await sleep(300);
    const gm = await p.$$eval(".tpa-menu button[role=menuitem]", (bs) => bs.map((b) => (b.querySelector("span") || b).childNodes[0]?.textContent.trim())).catch(() => null);
    await p.keyboard.press("Escape"); await sleep(200);
    await p.click("#tabWork"); await sleep(2500); g.push(["実績", await geo(p)]);
    const ct2 = await p.evaluate(`(() => { const C = ${CONTRAST}; const l = document.querySelector("#llEquipBar .eq-lab"); return l ? Math.min(C.ratio(getComputedStyle(l).color, "rgb(28, 53, 80)"), C.ratio(getComputedStyle(l).color, "rgb(43, 95, 121)")) : 0; })()`);
    check(`⑦ ${tag} 作業実績の 2 段目の「設備」の字も 4.5 以上（${ct2.toFixed(2)}）`, ct2 >= 4.5, ct2);
    await p.evaluate(() => showScreen("src:sch")); await sleep(2500); g.push(["スケジュール", await geo(p)]);
    const base = g[0][1];
    // スケジュールは一覧の面の頭に数の札の段（llSched）があるので、絞り込みの段は比べず、2 段目と一覧の面の位置だけを比べる
    check(`⑥ ${tag} 画面を替えても 2 段目の高さ・一覧の面・絞り込みの段の位置が同じ（跳ねない）`,
      g.every(([n, x]) => x.bar && x.filter && x.panel && Math.abs(x.bar.top - base.bar.top) <= 1 && Math.abs(x.bar.h - base.bar.h) <= 1 && Math.abs(x.panel.top - base.panel.top) <= 1
        && (n === "スケジュール" || Math.abs(x.filter.top - base.filter.top) <= 1)), g);
    check(`⑥ ${tag} 2 段目は見出しと同じ全幅（左右の端が窓の端）`, g.every(([, x]) => x.bar.l <= 0 && x.bar.r >= x.W), g.map(([n, x]) => [n, x.bar.l, x.bar.r, x.W]));
    check(`⑥ ${tag} グループに入っていない仕掛の 2 段目は札が無く、共有のファイル（${ow && ow.file}）とグループに入っていない事を 1 行で・字が切れない・「グループに入れる ▾」`,
      cw.length === 0 && !!ow && ow.kind === "one" && /\.sqlite3$|\.csv$|\.xlsx?$/i.test(ow.file || "") && (ow.place || "").endsWith(ow.file) && /グループに入っていません/.test(ow.why || "") && !ow.cut && ow.lines === 1 && ow.put && ow.inBar, { cw, ow });
    check(`⑥ ${tag} 仕掛の 2 段目に、グループの外の印（点線の枠の空の四角 ${ow && ow.mark && ow.mark.w}px）が「グループに入っていません」の前にあり、2 段目の中に収まる`,
      !!ow && !!ow.mark && ow.mark.dashed && ow.mark.w >= 10 && ow.mark.w <= 20 && ow.mark.h >= 10 && ow.mark.before && ow.mark.inBar, ow && ow.mark);
    check(`⑥ ${tag} 「グループに入れる ▾」の面に今あるグループ（品質・…）と「新しいグループ…」`, gm && gm.includes("品質") && gm[gm.length - 1] === "新しいグループ…", gm);
    if (full) {
      // ②
      await p.click('.screen-tabs [data-screen="dash"]'); await sleep(1500);
      await p.keyboard.press("Alt+1"); await sleep(2200);
      let t2 = await tabs(p), c2 = await chips(p);
      check("② Alt＋1 で「品質」のタブ（前に開いた札クレーム台帳）", t2.find((t) => t.id === "tabList").sel && c2.some((c) => c.t === "クレーム台帳" && c.on), { t2, c2 });
      await p.evaluate(() => [...document.querySelectorAll("#llEquipBar .eq-chip")].find((c) => c.textContent.trim() === "品質データ").click()); await sleep(1800);
      await p.click('.screen-tabs [data-screen="dash"]'); await sleep(1200); await p.keyboard.press("Alt+1"); await sleep(2000);
      c2 = await chips(p);
      check("② 品質データに戻して Alt＋1 も品質データ", c2.some((c) => c.t === "品質データ" && c.on), c2);
      // ③ 足す道
      const add = await p.$("#llEquipBar [data-ll-addsrc]");
      check("③ 2 段目に「＋ データ元を足す」", !!add, null);
      if (add) {
        await add.click(); await sleep(2000);
        const form = await p.evaluate(() => { const c = document.querySelector("#masterSettings .sr-card.is-open"); if (!c) return null;
          return { title: c.querySelector(".sr-name b")?.textContent, grp: c.querySelector('[data-sr-gpick][aria-checked="true"]')?.dataset.srGpick, hid: c.querySelector('[data-sr="group"]')?.value,
            vis: (() => { const r = c.getBoundingClientRect(); return r.top >= 0 && r.top < innerHeight - 100; })() }; });
        check("③ 足す欄が開き、グループの札「品質」が選ばれている・欄の頭が見える", !!form && form.title === "データ元を足す" && form.grp === "品質" && form.hid === "品質" && form.vis, form);
        // 名前（「名前とタブ」の段）と場所（「接続」の段）: 畳んだ段の欄にも値を置く（押す手は欄の保存と同じ）
        await p.evaluate(() => { const c = document.querySelector("#masterSettings .sr-card.is-open"), put = (sel, v) => { const i = c.querySelector(sel); if (i) { i.value = v; i.dispatchEvent(new Event("input", { bubbles: true })); i.dispatchEvent(new Event("change", { bubbles: true })); } };
          put('[data-sr="name"]', "工程能力"); put('[data-sr-conn="place"]', "\\\\Nlmsrvngy03\\Read\\【New】品質\\QCPK.sqlite3"); });
        await p.click("#masterSettings .sr-card.is-open [data-sr-save]"); await sleep(2500);
        const added = (await items(p)).find((x) => x.name === "工程能力");
        check("③ 足すと窓の答えのグループが「品質」", !!added && added.group === "品質", added && added.group);
        const gadd = await p.$('#masterSettings tr.sr-gh[data-group="品質"] [data-sr-gadd]');
        check("③ データ元の表の「品質」の見出しにも「＋ ここに足す」（グループなしには無い）", !!gadd && !(await p.$('#masterSettings tr.sr-gh[data-group=""] [data-sr-gadd]')), null);
        await closeMaster(p); await sleep(800);
        await p.click("#tabList"); await sleep(1500);
        const c3 = await chips(p);
        check("③ 2 段目に足した札「工程能力」", c3.some((c) => c.t === "工程能力"), c3);
        if (added) await p.evaluate(async (a) => { await fetch(`/api/sources/${a.key}?rev=${a.rev || ""}`, { method: "DELETE" }); document.dispatchEvent(new CustomEvent("tpa:sources-changed")); }, added);
        await sleep(1200);
      }
      // ⑧ 欄の題
      await openSources(p);
      await p.evaluate(() => { const b = document.querySelector("#masterSettings").closest(".master-body, .master-main, .master-panel") || document.querySelector("#masterSettings"); let e = document.querySelector("#masterSettings"); while (e && !/(auto|scroll)/.test(getComputedStyle(e).overflowY)) e = e.parentElement; if (e) e.scrollTop = e.scrollHeight; }); await sleep(300);
      await p.evaluate(() => document.querySelector('#masterSettings [data-sr-edit="lot"]').click()); await sleep(900);
      const head = await p.evaluate(() => { const n = document.querySelector("#masterSettings .sr-card.is-open .sr-name"); let e = n; while (e && !/(auto|scroll)/.test(getComputedStyle(e).overflowY)) e = e.parentElement;
        const r = n.getBoundingClientRect(), s = e ? e.getBoundingClientRect() : { top: 0, bottom: innerHeight }; return { text: n.textContent.trim(), top: Math.round(r.top), st: Math.round(s.top), sb: Math.round(s.bottom) }; });
      check("⑧ 欄を開くと題（品質データ）が見える位置", /品質データ/.test(head.text) && head.top >= head.st && head.top <= head.sb - 40, head);
      await p.click("#masterSettings .sr-card.is-open [data-sr-close]").catch(() => {}); await sleep(400);
      // ④ 外へ出す
      await rightClick(p, "lot"); await pickMenu(p, "グループなし"); await sleep(1800);
      const out = await lotOf(p);
      check("④ グループなしへ出すと窓の groupSet が「-」・group 空", out.groupSet === "-" && out.group === "", { set: out.groupSet, group: out.group });
      await closeMaster(p); await sleep(900);
      const t4 = await tabs(p);
      await p.click("#tabList"); await sleep(2000);
      const c4 = await chips(p), t4b = await tabs(p);
      check("④ 見出しに決まったタブ「品質データ」（#tabList・2 番目）とグループ「品質」のタブ（残りの 2 つ）",
        t4[1].id === "tabList" && t4[1].t === "品質データ" && t4.some((t) => t.s === "grp:品質" && t.t === "品質"), t4);
      const o4 = await oneBar(p);
      check("④ 品質データの 2 段目は札が無く共有のファイルとグループに入っていない事（版 3.130.0）・グループの外の印（版 3.131.0）・タブが選ばれている", c4.length === 0 && !!o4 && !!o4.file && /グループに入っていません/.test(o4.why || "") && !!o4.mark && o4.mark.dashed && o4.mark.before && o4.mark.inBar && t4b.find((t) => t.id === "tabList").sel, { c4, o4, t4b });
      await p.click('.screen-tabs [data-screen="grp:品質"]'); await sleep(1800);
      const c4b = await chips(p);
      check("④ グループ「品質」のタブは クレーム台帳・検査成績", c4b.map((c) => c.t).join() === "クレーム台帳,検査成績", c4b);
      await p.click('.screen-tabs [data-screen="dash"]'); await sleep(1000); await p.keyboard.press("Alt+1"); await sleep(2000);
      check("④ Alt＋1 は品質データ", (await tabs(p)).find((t) => t.id === "tabList").sel && (await p.$eval("#lotListScreen", (r) => r.dataset.source)) === "lot", await tabs(p));
      await openSources(p); await rightClick(p, "lot"); await pickMenu(p, "品質"); await sleep(1800);
      await closeMaster(p); await sleep(900);
      const t5 = await tabs(p);
      check("④ 「品質」へ戻すと #tabList が「品質」・グループの別のタブは無い", t5.find((t) => t.id === "tabList").t === "品質" && !t5.some((t) => t.s === "grp:品質"), t5);
      // ⑨ タブの権限（品質データを出さない人）
      await p.evaluate(() => { state.me = { ...(state.me || {}), hiddenTabs: ["lot"] }; document.dispatchEvent(new CustomEvent("tpa:sources-changed")); }); await sleep(1500);
      const t9 = await tabs(p);
      await p.click('.screen-tabs [data-screen="grp:品質"]').catch(() => {}); await sleep(1800);
      const c9 = await chips(p);
      check("⑨ 品質データを出さない人: #tabList が出ず、グループ「品質」はクレーム台帳・検査成績の汎用のタブ",
        !t9.some((t) => t.id === "tabList") && t9.some((t) => t.s === "grp:品質") && c9.map((c) => c.t).join() === "クレーム台帳,検査成績", { t9, c9 });
      // ⑤ 前の覚え（頁を読み直す）
      await p.evaluate(() => { TPA.local.set("tpa.tabs.v1", { order: ["dash", "src:wip", "list", "calc", "work"], names: { list: "異常ロット" } }); });
      await p.reload(); await sleep(3500);
      const t6 = await tabs(p);
      const at = t6.findIndex((t) => t.id === "tabList");
      check("⑤ 前の覚え（tpa.tabs.v1 の list）の名前と並びが「品質」のタブに効く（異常ロット・仕掛の後ろ）", at > 0 && t6[at].t === "異常ロット" && t6[at - 1].s === "src:wip", t6);
      await p.evaluate(() => { TPA.local.set("tpa.tabs.v1", {}); });
    }
    await qualitySources(p, false); await sleep(600);
    await p.context().close();
  }
  check("画面のエラーが無い", !errors.length, errors);
} catch (e) {
  console.error(e); fails.push(String(e).slice(0, 200));
} finally {
  await app.close();
}
console.log(fails.length ? `\nNG ${fails.length} 件` : "\nすべて OK");
process.exit(fails.length ? 1 : 0);
