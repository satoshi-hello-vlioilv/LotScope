// 評価関数（開発用）: 置き場の読めない行の知らせ（版 3.107.0。Rust 化の段 ① の 4 歩目・案 E3＋E4 の画面の部分と、作った後の採点の直し）。
//   node program/tools/ui-eval-skiprows.mjs [撮る出力フォルダ]
// 開発用サーバーを、手元のマスタに読めない行（版が読めない・中身に NaN・id が字）と、型だけが違う行（名前が数）を足して起こし
// （開発用サーバーの場面〈tests/ui_window_scene.py〉が読む TPA_UI_BAD_ROWS）、1728×1152・1536×864・1280×720 で:
// ① ダッシュボードの道具の行に「⚠ 保存したダッシュボード・ダッシュボードのセットの読めない行 2」の札（.db-warnb の形・押せるボタン）。1 段・はみ出さない・重ならない
// ② 札を押す（Enter でも）と理由の面（TPA.menu の形）が開き、何行目・生の値の要約・理由を言う。マスタを直せる人には × の行（消す）、
//    一般ユーザーには「管理者（マスタを直せる人）に知らせてください」（権限で言葉を分ける）
// ③ 数は今の面の元に当たる行だけ: 共有の書式の面（品質）は品質の行だけを数え、作業実績の行は面の「ほかの画面の行」で言う。カードはカードの設計の行だけ
// ④ 組み方の面の見出しに札（pivot_presets.json）
// ⑤ マスタ管理の設備マスタの置き場の帯（押すと同じ面）・面から読めない行を消すと帯から消える（前に画面で消せた行は今も消せる）
// ⑥ 型だけが違う行（名前が数の書式・ダッシュボード）は隔てずに一覧に出て、直せる（PUT が 200。作った後の採点の割れ 1）。前は名前が数で一覧が 500
// ⑦ 版 3.108.0: マスタ管理の帯の札もほかの 4 か所と同じ「⚠ 設備マスタの読めない行 2」（TPA.skipWhat の 1 か所の言葉）。id が字の行も
//    何行目かで消す道（/api/masters/rows/…）で面から消せる（前は理由を言うだけ）。マスタ管理の中で開いた一般ユーザーの面は
//    「マスタ管理か…で直せます」と言わず「管理者がこの画面で消すか…」と言う
// ⑧ 版 3.109.0（採点 2026-11-delegates-3109-ui（記録は版 3.119.0 で片付けた） で決めた C）: 消す確かめは画面の真ん中の窓（role=dialog・aria-modal・題・ファイル／中身／理由の表・
//    焦点は「やめる」・Esc と後ろを押すとやめる・窓に収まる）。ダッシュボード・共有の書式・組み方・マスタ管理の面で同じ窓・同じ言葉。
//    面の × と「× の行は…」の × は確かめの「× 消す」と同じ赤。消した後は一言（中身・「残り n」が帯の札の数と同じ・role=status）を、
//    マスタ管理の中では表の枠の中の下に出す（右の直す欄にまたがらない）。数秒で消え、マウスが乗っている間は消さない。
//    データ元の面は見出しが 1 段の「この画面の行（一覧・読みでは使っています）」、止めている事は面の下の小さな字（太字でない）
// ⑨ 版 3.110.0（採点 2026-11-stage2-ui（記録は版 3.119.0 で片付けた） で決めた D）: やめると開いた順の逆に 1 段ずつ戻る（確かめの窓を Esc・「やめる」→ 面を開き直して押した行に
//    焦点 → もう一度 Esc で面を閉じて帯の札に焦点〈:focus-visible の輪〉→ 3 度目でマスタ管理を閉じる。窓の外を押したら全部やめて札へ）。帯を描き直しても
//    焦点は同じマスタの新しい札。ダッシュボード・共有の書式の面でも同じ。直すファイルの言葉はサーバーの置き場の状態から（手元のみ「この PC のアプリの
//    data/ の …json」〈帯と同じ言葉〉・共有「共有のフォルダの …json」・届かない「共有のフォルダ（いまは届きません）の …json」。開発用サーバーの
//    TPA_UI_SHARE で撮る）。消した後の一言は中身つきのまま、タブを替えたとき（押す・キー・goTab）とマスタ管理を閉じたときに消える
// ⑩ 版 3.113.0: 作業実績の登録（データ元の「実績」の欄の「設備」の段）の表の要約の段にも同じ札（表でない行・版の読めない行。押すと同じ面）
// 撮る出力フォルダを渡すと、各所の画像（skip-<所>-<大きさ>.png。面を開いた所は skip-<所>-open-<大きさ>.png）を置く。全部合えば終了コード 0。
import { launch, sleep, parseView, openOld } from "./ui-harness.mjs";
import fs from "node:fs";
import path from "node:path";

const out = process.argv[2] || "";
if (out) fs.mkdirSync(out, { recursive: true });
const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${JSON.stringify(got).slice(0, 500)}`}`); if (!ok) fails.push(name); };
const shot = async (p, name, clip) => { if (out) await p.screenshot({ path: path.join(out, `${name}.png`), ...(clip ? { clip } : {}) }).catch(() => {}); };
/** 札の様子: 押せるボタンか・入れ物の中か・ほかの子と重ならないか・1 段か */
const chip = (p, box) => p.evaluate((sel) => {
  const host = document.querySelector(sel); if (!host) return null;
  const c = host.querySelector(".tpa-skip"); if (!c) return { host: true };
  const r = c.getBoundingClientRect(), h = host.getBoundingClientRect(), s = getComputedStyle(c);
  const kids = [...host.children].filter((k) => k !== c && k.offsetParent && !k.contains(c)).map((k) => k.getBoundingClientRect());
  const overlap = kids.some((k) => k.width && k.height && r.left < k.right - 1 && k.left < r.right - 1 && r.top < k.bottom - 1 && k.top < r.bottom - 1);
  return { text: c.textContent, button: c.tagName === "BUTTON", visible: r.width > 0 && r.height > 0, inside: r.left >= h.left - 1 && r.right <= h.right + 1 && r.top >= h.top - 1 && r.bottom <= h.bottom + 1,
           overlap, oneLine: r.height <= 24, font: parseFloat(s.fontSize), pageX: document.documentElement.scrollWidth <= innerWidth + 1,
           clip: { x: Math.max(0, h.left - 8), y: Math.max(0, h.top - 8), width: Math.min(innerWidth - Math.max(0, h.left - 8), h.width + 16), height: Math.min(innerHeight - Math.max(0, h.top - 8), h.height + 16 + 160) } };
}, box);
/** 札を押して開いた面の中身（頭・まとまり・項目と押せるか） */
const openMenu = async (p, sel, how = "click") => {
  if (how === "enter") { await p.focus(`${sel} .tpa-skip`); await p.keyboard.press("Enter"); } else await p.click(`${sel} .tpa-skip`);
  await sleep(300);
  return p.evaluate(() => {
    const m = document.querySelector(".tpa-menu"); if (!m) return null;
    const r = m.getBoundingClientRect();
    return { head: m.querySelector(".tm-head")?.textContent || "", groups: [...m.querySelectorAll(".tm-group")].map((g) => g.textContent),
             items: [...m.querySelectorAll("button[role=menuitem]")].map((b) => ({ text: b.textContent, title: b.title, disabled: b.disabled })),
             inView: r.left >= 0 && r.top >= 0 && r.right <= innerWidth + 1 && r.bottom <= innerHeight + 1, clip: { x: Math.max(0, r.left - 8), y: Math.max(0, r.top - 40), width: Math.min(innerWidth - Math.max(0, r.left - 8), r.width + 16), height: Math.min(innerHeight - Math.max(0, r.top - 40), r.height + 56) } };
  });
};
const closeMenu = async (p) => { await p.keyboard.press("Escape"); await sleep(200); };
/** 開いた面の字: 切れ（scrollWidth ＞ clientWidth）とコントラスト（項目の字・下の小さな字。押せない項目も） */
const menuText = (p) => p.evaluate(() => {
  const lum = (c) => { const m = c.match(/[\d.]+/g).map(Number); const f = (v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(m[0]) + 0.7152 * f(m[1]) + 0.0722 * f(m[2]); };
  const bgOf = (el) => { for (let e = el; e; e = e.parentElement) { const b = getComputedStyle(e).backgroundColor; if (b && !/rgba\(0, 0, 0, 0\)|transparent/.test(b)) return b; } return "rgb(255,255,255)"; };
  const cr = (el) => { const a = lum(getComputedStyle(el).color), b = lum(bgOf(el)); return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05); };
  const m = document.querySelector(".tpa-menu"); if (!m) return null;
  const parts = [...m.querySelectorAll(".tm-head, button[role=menuitem] > span, button[role=menuitem] small")];
  const cut = parts.filter((e) => e.scrollWidth > e.clientWidth + 1).map((e) => e.textContent.slice(0, 40));
  const low = parts.filter((e) => cr(e) < 4.5 || parseFloat(getComputedStyle(e.closest("button") || e).opacity) < 1).map((e) => `${e.textContent.slice(0, 30)} ${cr(e).toFixed(2)}`);
  return { cut, low };
});
/** 真ん中の確かめの窓の中身（版 3.109.0） */
const confirmInfo = (p) => p.evaluate(() => {
  const w = document.querySelector(".tpa-confirm"); if (!w) return null;
  const r = w.getBoundingClientRect(), ok = w.querySelector('[data-act="ok"]'), no = w.querySelector('[data-act="no"]');
  const lab = document.getElementById(w.getAttribute("aria-labelledby") || "");
  return { role: w.getAttribute("role"), modal: w.getAttribute("aria-modal"), title: lab ? lab.textContent : "",
           dt: [...w.querySelectorAll("dt")].map((x) => x.textContent), dd: [...w.querySelectorAll("dd")].map((x) => x.textContent),
           note: w.querySelector("p")?.textContent || "", focus: document.activeElement?.dataset?.act || "", okText: ok?.textContent, noText: no?.textContent,
           okBg: ok ? getComputedStyle(ok).backgroundColor : "", inView: r.left >= 0 && r.top >= 0 && r.right <= innerWidth + 1 && r.bottom <= innerHeight + 1,
           okVisible: !!ok && ok.getBoundingClientRect().bottom <= innerHeight, clip: { x: Math.max(0, r.left - 24), y: Math.max(0, r.top - 24), width: Math.min(innerWidth - Math.max(0, r.left - 24), r.width + 48), height: Math.min(innerHeight - Math.max(0, r.top - 24), r.height + 48) } };
});
/** 開いている面の、行の文字に当たる項目を押して確かめの窓を開く */
const openConfirm = async (p, re) => {
  await p.evaluate((src) => [...document.querySelectorAll(".tpa-menu button[role=menuitem]")].find((b) => new RegExp(src).test(b.textContent))?.click(), re.source);
  await sleep(300);
  return confirmInfo(p);
};
const RED = "rgb(180, 35, 24)";
/** やめた後の焦点の様子（版 3.110.0。⑨）: 面が開いているか・焦点の字・帯の札か・:focus-visible の輪が見えるか・マスタ管理が開いているか */
const backState = (p) => p.evaluate(() => {
  const a = document.activeElement, m = document.querySelector(".tpa-skipmenu"), k = a && a !== document.body ? getComputedStyle(a) : null;
  return { menu: !!m, focusText: (a?.textContent || "").slice(0, 80), onBadge: !!a?.matches?.(".tpa-skip"), body: a === document.body,
           visible: !!k && a.matches(":focus-visible") && ((parseFloat(k.outlineWidth) > 0 && k.outlineStyle !== "none") || k.backgroundColor !== "rgba(0, 0, 0, 0)"),
           ring: k ? `${k.outlineStyle} ${k.outlineWidth} ${k.outlineColor}` : "", master: !!document.querySelector("#masterOverlay:not(.hidden)") };
});
const WHERE_LOCAL = "この PC のアプリの data/ の";
/** 一言の置き場（マスタ管理の表の枠の中か・右の直す欄に重ならないか・1 段か） */
const toastPlace = (p) => p.evaluate(() => {
  const t = document.querySelector(".tpa-toast"); if (!t) return null;
  const r = t.getBoundingClientRect(), f = document.querySelector("#masterOverlay .master-table-wrap")?.getBoundingClientRect(), d = document.querySelector("#masterDetail")?.getBoundingClientRect();
  return { text: t.textContent, role: t.getAttribute("role"), inFrame: !!f && r.left >= f.left - 1 && r.right <= f.right + 1 && r.bottom <= f.bottom + 1 && r.top >= f.top,
           overDetail: !!d && d.width > 0 && r.right > d.left + 1 && r.left < d.right && r.bottom > d.top && r.top < d.bottom,
           // 本文は 2 段まで・「残り n」は途中で折れない（入らなければ丸ごと次の段へ）。#cfe3f5 の地 #1b2733 は 4.5 以上
           oneLine: r.height <= 64 && (!t.querySelector(".tpa-toast-rest") || t.querySelector(".tpa-toast-rest").getBoundingClientRect().height <= 22),
           inView: r.left >= 0 && r.right <= innerWidth + 1 && r.bottom <= innerHeight + 1 };
});
/** 札の形（色・角・字の大きさ・高さ） */
const chipShape = (p, sel) => p.evaluate((s) => { const c = document.querySelector(`${s} .tpa-skip`); if (!c) return null; const k = getComputedStyle(c);
  return [k.backgroundColor, k.borderTopColor, k.borderRadius, k.fontSize, k.fontWeight, Math.round(c.getBoundingClientRect().height)].join(" "); }, sel);
const SHAPES = new Set();

process.env.TPA_UI_BAD_ROWS = "1";
const app = await launch();
try {
  // ⑥ サーバーの答え: 型だけが違う行は一覧に出て直せる・読めない行は skipped（今の面の元・道の id・要約つき）
  const ask = async (u, init) => { const r = await fetch(app.base + u, init); return { status: r.status, d: await r.json().catch(() => null) }; };
  const fm = await ask("/api/masters/formats?source=lot");
  check("⑥ 名前が数の書式は一覧に出る（名前は str() の字 \"5\"）", fm.status === 200 && fm.d.items.some((x) => x.name === "5" && x.id === 900), fm.d && fm.d.items.map((x) => x.name));
  check("⑥ 読めない行は skipped（何行目・理由・要約・元・id）", fm.d && fm.d.skipped.some((s) => s.id === 901 && s.source === "lot" && /版（rev）が読めません/.test(s.why) && /版の読めない書式/.test(s.summary)), fm.d && fm.d.skipped);
  const put = await ask("/api/masters/formats/900", { method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ name: "直した書式" }) });
  check("⑥ 名前が数の書式を直せる（PUT 200）", put.status === 200 && put.d.name === "直した書式", put);
  const dash = await ask("/api/dashboards");
  check("⑥ 名前が数のダッシュボードは一覧に出る", dash.status === 200 && dash.d.items.some((x) => x.id === 900 && x.name === "5"), dash.status);
  for (const view of [parseView("1728x1152"), parseView("1536x864"), parseView("1280x720")]) {
    const tag = `${view.width}x${view.height}`;
    const errors = [];
    // ① ② ダッシュボード
    const p = await app.newPage("light", view, { screen: "dash" }).catch(async () => app.newPage("light", view));
    p.on("pageerror", (e) => errors.push(e.message));
    await sleep(800);
    const bar = await chip(p, "#dashBar");
    check(`① ${tag} ダッシュボードの道具の行に押せる札（何の行かを言う・数は今の面の 2・1 段・はみ出さない・重ならない・11px 以上）`,
      bar && bar.button && bar.visible && bar.inside && !bar.overlap && bar.oneLine && bar.font >= 11 && bar.pageX && bar.text === "⚠ ダッシュボードの読めない行 2", bar);
    SHAPES.add(await chipShape(p, "#dashBar"));
    const barH = await p.evaluate(() => document.querySelector("#dashBar").getBoundingClientRect().height);
    check(`① ${tag} 道具の行の高さは 1 段（56px 以下）`, barH <= 56, barH);
    await shot(p, `skip-dash-${tag}`, bar && bar.clip);
    const m1 = await openMenu(p, "#dashBar", "enter");
    const t1 = await menuText(p);
    check(`② ${tag} 面の字が切れない・コントラスト 4.5 以上（直せる人）`, t1 && !t1.cut.length && !t1.low.length, t1);
    check(`② ${tag} 札を Enter で押すと理由の面（何の行か・何行目・要約・理由・消す・ほかの画面の行・画面に収まる）`, m1 && m1.inView && /保存したダッシュボード・ダッシュボードのセットの読めない行（dashboards\.json）/.test(m1.head)
      && m1.items.some((x) => /行目 id 903・名前 '版の読めないダッシュボード'/.test(x.text) && /保存したダッシュボード・版（rev）が読めません/.test(x.title) && !x.disabled)
      && m1.groups.includes("ほかの画面の行") && m1.items.some((x) => /壊れたカード/.test(x.text)), m1);
    await shot(p, `skip-dash-open-${tag}`, m1 && m1.clip);
    const c1 = await openConfirm(p, /id 903/);
    check(`⑧ ${tag} ダッシュボードの面から消す確かめも真ん中の窓（題・ファイル／中身／理由・焦点はやめる・窓に収まる）`, c1 && c1.role === "dialog" && c1.modal === "true"
      && c1.title === "保存したダッシュボードの読めない行を消しますか" && c1.dt.join("・") === "ファイル・中身・理由" && /dashboards\.json の \d+ 行目/.test(c1.dd[0])
      && /id 903・名前 '版の読めないダッシュボード'/.test(c1.dd[1]) && /版（rev）が読めません/.test(c1.dd[2]) && c1.focus === "no" && c1.inView && c1.okVisible, c1);
    await shot(p, `skip-dash-confirm-${tag}`, c1 && c1.clip);
    check(`⑨ ${tag} ダッシュボード（手元のみ）の確かめの言葉は「この PC のアプリの data/ の dashboards.json」`,
      c1 && c1.note === `消すと元に戻せません。消さずに直すときは、${WHERE_LOCAL} dashboards.json を直します。`, c1 && c1.note);
    await p.keyboard.press("Escape"); await sleep(300);
    check(`⑧ ${tag} Esc でやめる（窓が閉じる）`, !(await p.$(".tpa-confirm")), "");
    const db1 = await backState(p);
    check(`⑨ ${tag} ダッシュボード: やめると面へ 1 段戻り、押した行（id 903）に焦点（:focus-visible）`, db1.menu && /id 903/.test(db1.focusText) && db1.visible, db1);
    await shot(p, `skip-back-dash-esc-${tag}`);
    await p.keyboard.press("Escape"); await sleep(300);
    const db2 = await backState(p);
    check(`⑨ ${tag} ダッシュボード: もう一度 Esc で面を閉じて札へ（:focus-visible の輪）`, !db2.menu && db2.onBadge && db2.visible, db2);
    await shot(p, `skip-back-dash-esc2-${tag}`, bar && bar.clip);
    if (tag === "1280x720") {
      // 版 3.109.0 の作った後の採点の割れ 4: ほかの画面の行（カードの設計）を消しても、帯の札の数（今の面の行）は減らない。一言の「残り n」も同じ数
      await openMenu(p, "#dashBar");
      await openConfirm(p, /壊れたカード/);
      await p.click('.tpa-confirm [data-act="ok"]');
      await p.waitForLoadState("load").catch(() => {}); await sleep(2500);
      const after = await p.evaluate(() => ({ toast: document.querySelector(".tpa-toast")?.textContent || "", chip: document.querySelector("#dashBar .tpa-skip")?.textContent || "" }));
      check(`⑧ ${tag} ほかの画面の行を消した一言の「残り n」が帯の札の数と同じ（残り 2・札 2）`, /カードの設計の \d+ 行目（id 901・名前 '壊れたカード'）を消しました。 ?読めない行は残り 2/.test(after.toast)
        && after.chip === "⚠ ダッシュボードの読めない行 2", after);
      await shot(p, `skip-dash-toast-${tag}`);
    }
    // 一般ユーザーの言葉（権限で分ける: マスタを直せない人）
    await p.evaluate(() => { TPA.me = { ...(TPA.me || {}), canEditFieldMaster: false }; });
    const m2 = await openMenu(p, "#dashBar");
    const t2 = await menuText(p);
    check(`② ${tag} 面の字が切れない・コントラスト 4.5 以上（一般ユーザー・押せない項目も）`, t2 && !t2.cut.length && !t2.low.length, t2);
    check(`② ${tag} 一般ユーザーには「管理者に知らせてください」と消す行を出さない`, m2 && m2.items.some((x) => /管理者（マスタを直せる人）に知らせてください/.test(x.text)) && m2.items.filter((x) => /行目/.test(x.text)).every((x) => x.disabled), m2);
    await shot(p, `skip-dash-user-${tag}`, m2 && m2.clip);
    await closeMenu(p);
    await p.context().close();
    // ③ ④ ⑤ 一覧の画面
    const q = await app.newPage("light", view);
    q.on("pageerror", (e) => errors.push(e.message));
    for (const part of [formatsPart, cardPart, presetsPart, masterPart]) {
      try { await part(q, tag); } catch (e) { check(`${tag} ${part.name} を開けた`, false, e.message.split("\n")[0]); await shot(q, `skip-${part.name}-${tag}`); }
      for (let i = 0; i < 3; i++) await q.keyboard.press("Escape");
      await sleep(300);
    }
    check(`${tag} 頁の誤りが無い`, errors.length === 0, errors);
    check(`${tag} 札の形が 4 か所で同じ（ダッシュボード・書式・組み方・マスタ管理の帯。カードは今の表に当たる行が無い）`, SHAPES.size === 1 && !SHAPES.has(null), [...SHAPES]);
    SHAPES.clear();
    await q.context().close();
  }
} finally {
  await app.close();
}
await placeWords();
console.log(fails.length ? `NG ${fails.length} 件` : "OK すべて");
process.exit(fails.length ? 1 : 0);

/** ⑨ マスタ管理の帯から: 言葉（手元のみ）・Esc で 1 段ずつ戻る・帯の描き直し・マウスの「やめる」と窓の外・一言を消す所 */
async function backPart(p, tag) {
  await p.click(".master-place .tpa-skip"); await sleep(300);
  const words = await p.evaluate(() => document.querySelector(".tpa-skipmenu")?.textContent || "");
  check(`⑨ ${tag} マスタ管理（手元のみ）の面の言葉は帯と同じ「この PC のアプリの data/ の equipment_master.json」・「共有のフォルダ」と言わない`,
    words.includes(`消さずに直すときは、${WHERE_LOCAL} equipment_master.json を直します`) && !/共有のフォルダ/.test(words), words);
  await shot(p, `skip-back-menu-${tag}`);
  const c = await openConfirm(p, /id 'x'/);
  check(`⑨ ${tag} 確かめの窓の言葉も「この PC のアプリの data/ の equipment_master.json」`,
    c && c.note === `消すと元に戻せません。消さずに直すときは、${WHERE_LOCAL} equipment_master.json を直します。`, c && c.note);
  await shot(p, `skip-back-confirm-${tag}`, c && c.clip);
  await p.keyboard.press("Escape"); await sleep(300);
  const b1 = await backState(p);
  check(`⑨ ${tag} Esc でやめると面へ 1 段戻り、押した行（18 行目 id 'x'）に焦点（:focus-visible）`, b1.menu && /18 行目 id 'x'/.test(b1.focusText) && b1.visible && b1.master, b1);
  await shot(p, `skip-back-esc-${tag}`);
  await p.keyboard.press("Escape"); await sleep(300);
  const b2 = await backState(p);
  check(`⑨ ${tag} もう一度 Esc で面を閉じて帯の札へ（:focus-visible の輪・マスタ管理は開いたまま）`, !b2.menu && b2.onBadge && b2.visible && b2.master, b2);
  // 帯を描き直しても（置き場の見張りの読み直し。5 秒ごと）、焦点は同じマスタの新しい札（前は描き直しで body に落ち、1280 で輪が消えた）
  const before = await p.evaluate(() => { const b = document.querySelector(".master-place .tpa-skip"); b.dataset.old = "1"; return b.dataset.skip; });
  await sleep(5800);
  const repainted = await p.evaluate(() => !document.querySelector(".master-place .tpa-skip[data-old]"));
  check(`⑨ ${tag} 帯は見張りで描き直される（札の要素が替わる）`, repainted, before);
  const b3 = await backState(p);
  check(`⑨ ${tag} 帯を描き直しても焦点は新しい札（:focus-visible の輪）`, b3.onBadge && b3.visible && b3.master, b3);
  await shot(p, `skip-back-esc2-${tag}`);
  // マウスで「やめる」も面へ 1 段戻る。窓の外を押したら全部やめて札へ
  await p.click(".master-place .tpa-skip"); await sleep(300); await openConfirm(p, /id 902/);
  await p.click('.tpa-confirm [data-act="no"]'); await sleep(300);
  const b4 = await backState(p);
  check(`⑨ ${tag} マウスで「やめる」を押しても面へ 1 段戻る（押した行 id 902 に焦点）`, b4.menu && /id 902/.test(b4.focusText), b4);
  await openConfirm(p, /id 902/);
  await p.mouse.click(5, 5); await sleep(300);
  const b5 = await backState(p);
  check(`⑨ ${tag} 窓の外を押すと全部やめて札へ（面は開き直さない）`, !b5.menu && b5.onBadge && b5.master && !(await p.$(".tpa-confirm")), b5);
  // 札で Esc ＝ 3 度目: マスタ管理を閉じ、一言も消える
  await p.evaluate(() => TPA.toast("✓ 設備マスタの 18 行目（id 'x'・設備名 '壊れた設備'）を消しました。", { rest: "読めない行は残り 1" }));
  await p.focus(".master-place .tpa-skip"); await p.keyboard.press("Escape"); await sleep(400);
  const closed = await p.evaluate(() => ({ master: !!document.querySelector("#masterOverlay:not(.hidden)"), toast: !!document.querySelector(".tpa-toast") }));
  check(`⑨ ${tag} 札で Esc を押すとマスタ管理を閉じ、一言も消える`, !closed.master && !closed.toast, closed);
  await p.click("#masterBtn"); await p.waitForSelector("#masterOverlay:not(.hidden)"); await sleep(600);
  await p.evaluate(() => document.querySelector('#masterTabs [data-tab="equipment"]')?.click()); await sleep(900);
  // 一言は中身（id・設備名）つきのまま、タブをキーで替えると消える・goTab で移っても消える
  await p.evaluate(() => TPA.toast("✓ 設備マスタの 18 行目（id 'x'・設備名 '壊れた設備'）を消しました。", { rest: "読めない行は残り 1" }));
  const kept = await p.evaluate(() => document.querySelector(".tpa-toast")?.textContent || "");
  await p.focus('#masterTabs [data-tab="rolls"]'); await p.keyboard.press("Enter"); await sleep(700);
  const t1 = await p.evaluate(() => ({ toast: !!document.querySelector(".tpa-toast"), tab: document.querySelector("#masterTabs .tab.active")?.dataset.tab }));
  check(`⑨ ${tag} 一言は中身（id・設備名）つきのまま、タブをキーで替えると消える`, /id 'x'・設備名 '壊れた設備'/.test(kept) && !t1.toast && t1.tab === "rolls", { kept, t1 });
  await shot(p, `skip-back-tab-${tag}`);
  await p.evaluate(() => TPA.toast("✓ 設備マスタの 18 行目を消しました。", {})); await p.evaluate(() => window.openMasterAt("equipment")); await sleep(900);
  const t2 = await p.evaluate(() => ({ toast: !!document.querySelector(".tpa-toast"), tab: document.querySelector("#masterTabs .tab.active")?.dataset.tab }));
  check(`⑨ ${tag} ほかの画面から移った（openMasterAt）ときも一言を消す`, !t2.toast && t2.tab === "equipment", t2);
}

/** ⑨ 置き場が共有・共有に届かないときの言葉（開発用サーバーを TPA_UI_SHARE で起こし直す） */
async function placeWords() {
  for (const [mode, want] of [["shared", "共有のフォルダの equipment_master.json"], ["down", "共有のフォルダ（いまは届きません）の equipment_master.json"]]) {
    process.env.TPA_UI_SHARE = mode;
    const app2 = await launch();
    try {
      for (const view of [parseView("1728x1152"), parseView("1536x864"), parseView("1280x720")]) {
        const tag = `${view.width}x${view.height}`;
        const p = await app2.newPage("light", view);
        await p.click("#masterBtn"); await p.waitForSelector("#masterOverlay:not(.hidden)"); await sleep(600);
        await p.evaluate(() => document.querySelector('#masterTabs [data-tab="equipment"]')?.click()); await sleep(1200);
        const band = await p.evaluate(() => document.querySelector("#masterPlace")?.textContent || "");
        const has = !!(await p.$(".master-place .tpa-skip"));
        check(`⑨ ${tag} ${mode}: 帯に置き場（${mode === "shared" ? "共有" : "共有に届きません"}）と読めない行の札`, has && (mode === "shared" ? /共有/.test(band) : /共有に届きません/.test(band)), band);
        if (!has) { await p.context().close(); continue; }
        await p.click(".master-place .tpa-skip"); await sleep(400);
        const words = await p.evaluate(() => document.querySelector(".tpa-skipmenu")?.textContent || "");
        check(`⑨ ${tag} ${mode}: 面の言葉は「${want}」`, words.includes(`消さずに直すときは、${want} を直します`) && !/この PC のアプリの data/.test(words), words);
        await shot(p, `skip-place-${mode}-menu-${tag}`);
        const c = await openConfirm(p, /id 'x'/);
        check(`⑨ ${tag} ${mode}: 確かめの窓の言葉は「${want}」`, c && c.note === `消すと元に戻せません。消さずに直すときは、${want} を直します。` && c.inView, c && c.note);
        await shot(p, `skip-place-${mode}-confirm-${tag}`);
        await p.context().close();
      }
    } finally {
      await app2.close();
      delete process.env.TPA_UI_SHARE;
    }
  }
}

async function formatsPart(p, tag) {
  await openOld(p); await p.click("#llFormatBtn"); await p.waitForSelector("#llFormatPanel .fm-head"); await sleep(400);
  const fm = await chip(p, "#llFormatPanel .fm-head");
  check(`③ ${tag} 共有の書式の面の札は品質の行だけを数える（1）・はみ出さない・重ならない`, fm && fm.button && fm.visible && fm.inside && !fm.overlap && fm.oneLine
    && fm.text === "⚠ 共有の書式の読めない行 1", fm);
  SHAPES.add(await chipShape(p, "#llFormatPanel .fm-head"));
  await shot(p, `skip-formats-${tag}`, await p.evaluate(() => { const r = document.querySelector("#llFormatPanel").getBoundingClientRect(); return { x: Math.max(0, r.left - 8), y: Math.max(0, r.top - 8), width: Math.min(innerWidth - Math.max(0, r.left - 8), r.width + 16), height: Math.min(innerHeight - Math.max(0, r.top - 8), r.height + 16) }; }));
  const m = await openMenu(p, "#llFormatPanel .fm-head");
  check(`③ ${tag} 面に作業実績の行は「ほかの画面の行」で出る`, m && m.groups.includes("ほかの画面の行") && m.items.some((x) => /作業実績の壊れた書式/.test(x.text)), m);
  const c = await openConfirm(p, /版の読めない書式/);
  check(`⑧ ${tag} 共有の書式の面から消す確かめも同じ窓・同じ言葉（共有の書式の読めない行を消しますか）`, c && c.title === "共有の書式の読めない行を消しますか"
    && c.dt.join("・") === "ファイル・中身・理由" && /display_formats\.json の \d+ 行目/.test(c.dd[0]) && c.focus === "no" && c.inView && c.okBg === RED, c);
  await shot(p, `skip-formats-confirm-${tag}`, c && c.clip);
  check(`⑨ ${tag} 共有の書式（手元のみ）の確かめの言葉は「この PC のアプリの data/ の display_formats.json」`,
    c && c.note === `消すと元に戻せません。消さずに直すときは、${WHERE_LOCAL} display_formats.json を直します。`, c && c.note);
  // Esc は面へ 1 段戻る（押した行に焦点）
  await p.keyboard.press("Escape"); await sleep(300);
  const f1 = await backState(p);
  check(`⑨ ${tag} 共有の書式: Esc でやめると面へ 1 段戻り、押した行（版の読めない書式）に焦点（:focus-visible）`, f1.menu && /版の読めない書式/.test(f1.focusText) && f1.visible, f1);
  // 後ろを押してもやめる（全部やめて札へ。面は開き直さない）
  await openConfirm(p, /版の読めない書式/);
  await p.mouse.click(5, 5); await sleep(300);
  check(`⑧ ${tag} 後ろを押すとやめる（窓が閉じる）`, !(await p.$(".tpa-confirm")), "");
  const f2 = await backState(p);
  check(`⑨ ${tag} 共有の書式: 窓の外を押すと全部やめて札へ（面は開き直さない）`, !f2.menu && f2.onBadge, f2);
  await closeMenu(p);
}

async function cardPart(p, tag) {
  await p.dblclick("#llBody tr[data-i] td:nth-child(3)"); await sleep(900);
  const sel = await p.evaluate(() => { const t = [...document.querySelectorAll(".tpa-skip")].find((x) => x.closest("[class*='lc-'], [class*='lk-'], [class*='cf-']")); return t ? "." + [...t.parentElement.classList].join(".") : ""; });
  const cf = sel ? await chip(p, sel) : null;
  // カードの面の元（card:lotlist:…）に当たる読めない行は無いので札は出ない（前は dashboards.json の全部の行を数えて「3」）
  check(`③ ${tag} カードの窓は今の表のカードの設計の行だけを数える（当たる行が無いので札を出さない）`, !cf, { sel, cf });
  await shot(p, `skip-card-${tag}`, await p.evaluate(() => { const t = document.querySelector("[data-cf=pick]"); if (!t) return undefined; const r = t.closest("div").getBoundingClientRect(); return { x: 0, y: Math.max(0, r.top - 8), width: innerWidth, height: Math.min(80, innerHeight - Math.max(0, r.top - 8)) }; }));
}

async function presetsPart(p, tag) {
  await p.click('#llViewSwitch [data-pv-view="pivot"]').catch(() => {}); await sleep(1200);
  await p.click("#llPivot [data-pv-qpick]").catch(() => {}); await sleep(900);
  const pv = await chip(p, ".pv-phead");
  check(`④ ${tag} 組み方の面の見出しに押せる札（pivot_presets.json・はみ出さない・重ならない）`, pv && pv.button && pv.visible && pv.inside && !pv.overlap && pv.oneLine
    && pv.text === "⚠ 組み方の読めない行 1", pv);
  SHAPES.add(await chipShape(p, ".pv-phead"));
  await shot(p, `skip-presets-${tag}`, pv && pv.clip);
  await openMenu(p, ".pv-phead");
  const c = await openConfirm(p, /壊れた組み方/);
  check(`⑧ ${tag} 組み方の面から消す確かめも同じ窓・同じ言葉（組み方の読めない行を消しますか）`, c && c.title === "組み方の読めない行を消しますか"
    && c.dt.join("・") === "ファイル・中身・理由" && c.focus === "no" && c.inView, c);
  await p.keyboard.press("Escape"); await sleep(200);
}

async function masterPart(p, tag) {
  await p.click("#masterBtn"); await p.waitForSelector("#masterOverlay:not(.hidden)"); await sleep(600);
  await p.evaluate(() => document.querySelector('#masterTabs [data-tab="equipment"]')?.click()); await sleep(900);
  const band = await p.evaluate(() => {
    const c = document.querySelector(".master-place .tpa-skip"), go = document.querySelector("#masterPlaceGo"); if (!c) return null;
    const a = c.getBoundingClientRect(), b = go.getBoundingClientRect();
    return { text: c.textContent, title: c.title, button: c.tagName === "BUTTON", oneLine: Math.abs((a.top + a.bottom) / 2 - (b.top + b.bottom) / 2) < 8 };
  });
  check(`⑤⑦ ${tag} マスタ管理の設備マスタの帯に押せる札（何の行かを言う・1 段・「マスタの置き場 ›」と同じ段・理由は title と面）`, band && band.button && band.oneLine
    && band.text === "⚠ 設備マスタの読めない行 2"
    && /equipment_master\.json の \d+ 行目（id が数ではありません（'x'））・\d+ 行目（数でない値（NaN・Infinity）があります）が読めません/.test(band.title), band);
  const bandLine = await p.evaluate(() => { const c = document.querySelector(".master-place .tpa-skip"), h = document.querySelector(".master-place"); if (!c || !h) return null;
    const r = c.getBoundingClientRect(), b = h.getBoundingClientRect(); return { chipH: Math.round(r.height), bandH: Math.round(b.height), inside: r.right <= b.right + 1, pageX: document.documentElement.scrollWidth <= innerWidth + 1 }; });
  check(`⑦ ${tag} 帯の札が 1 段（高さ 24px 以下・帯からはみ出さない・横に送らない）`, bandLine && bandLine.chipH <= 24 && bandLine.inside && bandLine.pageX, bandLine);
  SHAPES.add(await chipShape(p, ".master-place"));
  await backPart(p, tag);
  await shot(p, `skip-master-${tag}`, await p.evaluate(() => { const r = (document.querySelector(".master-place") || document.body).getBoundingClientRect(); return { x: 0, y: Math.max(0, r.top - 60), width: innerWidth, height: Math.min(innerHeight - Math.max(0, r.top - 60), r.height + 260) }; }));
  await p.click(".master-place .tpa-skip"); await sleep(300);
  const t3 = await menuText(p);
  check(`⑤ ${tag} マスタ管理の面の字が切れない・コントラスト 4.5 以上`, t3 && !t3.cut.length && !t3.low.length, t3);
  const m = await p.evaluate(() => { const m = document.querySelector(".tpa-menu"); return m ? [...m.querySelectorAll("button[role=menuitem]")].map((b) => ({ text: b.textContent, disabled: b.disabled })) : null; });
  check(`⑤⑦ ${tag} 帯を押すと面: id で引ける行（902）も id が字の行も消せる（何行目かで消す道）`, m && m.some((x) => /id 902/.test(x.text) && !x.disabled) && m.some((x) => /id 'x'/.test(x.text) && !x.disabled)
    && m.some((x) => /× の行は押すと消せます/.test(x.text)), m);
  const reds = await p.evaluate(() => ({ x: [...document.querySelectorAll(".tpa-menu .tm-ico.is-del")].map((e) => getComputedStyle(e).color),
    lead: [...document.querySelectorAll(".tpa-menu .tm-lead")].map((e) => [e.textContent, getComputedStyle(e).color]) }));
  check(`⑧ ${tag} 面の消せる行の × と「× の行は…」の × が確かめの「× 消す」と同じ赤`, reds.x.length === 2 && reds.x.every((c) => c === RED)
    && reds.lead.length === 1 && reds.lead[0][0] === "×" && reds.lead[0][1] === RED, reds);
  await shot(p, `skip-master-open-${tag}`);
  const cm = await openConfirm(p, /id 902/);
  check(`⑧ ${tag} マスタ管理の面から消す確かめ（設備マスタの読めない行を消しますか・ファイル／中身／理由・焦点はやめる・「× 消す」は赤の塗り）`, cm && cm.role === "dialog"
    && cm.title === "設備マスタの読めない行を消しますか" && /equipment_master\.json の \d+ 行目/.test(cm.dd[0]) && /id 902・設備名 '数でない値の設備'/.test(cm.dd[1])
    && /数でない値/.test(cm.dd[2]) && /元に戻せません/.test(cm.note) && cm.focus === "no" && cm.okText === "× 消す" && cm.okBg === RED && cm.inView, cm);
  await shot(p, `skip-master-confirm-${tag}`);
  // Tab は窓の 2 つの釦だけを回る
  await p.keyboard.press("Tab"); const f1 = await p.evaluate(() => document.activeElement?.dataset?.act || "");
  await p.keyboard.press("Tab"); const f2 = await p.evaluate(() => document.activeElement?.dataset?.act || "");
  check(`⑧ ${tag} Tab は窓の中の釦だけを回る`, f1 === "ok" && f2 === "no", [f1, f2]);
  await p.keyboard.press("Escape"); await sleep(200);
  const still = await p.evaluate(async () => ((await (await fetch("/api/masters/status")).json()).masters.equipment_master.skipped || []).length);
  check(`⑧ ${tag} やめたら消さない（読めない行は 2 のまま）`, !(await p.$(".tpa-confirm")) && still === 2, still);
  // 一言の置き場（消さずに同じ言葉で出して確かめる。本当に消すのは 1280 の一回だけ）
  if (tag !== "1280x720") {
    await p.evaluate(() => TPA.toast("✓ 設備マスタの 19 行目（id 902・設備名 '数でない値の設備'）を消しました。", { rest: "読めない行は残り 1" }));
    await sleep(200);
    const tp = await toastPlace(p);
    check(`⑧ ${tag} 一言は表の枠の中の下（右の直す欄にまたがらない・2 段まで・「残り n」は折れない・画面に収まる）`, tp && tp.inFrame && !tp.overDetail && tp.oneLine && tp.inView, tp);
    await shot(p, `skip-master-toast-${tag}`);
    await p.evaluate(() => document.querySelector(".tpa-toast")?.remove());
  }
  // やめると面へ 1 段戻る（版 3.110.0。⑨）。次の段のために面を閉じる
  if (await p.$(".tpa-menu")) await closeMenu(p);
  // ⑦ マスタ管理の中で開いた一般ユーザーの面（もうマスタ管理の中にいるので「マスタ管理か…」と言わない）
  await p.evaluate(() => { window.__me = TPA.me; TPA.me = { ...(TPA.me || {}), canEditFieldMaster: false }; });
  await p.click(".master-place .tpa-skip"); await sleep(300);
  const mu = await p.evaluate(() => { const m = document.querySelector(".tpa-menu"); return m ? [...m.querySelectorAll("button[role=menuitem]")].map((b) => ({ text: b.textContent, title: b.title, disabled: b.disabled })) : null; });
  const tu = await menuText(p);
  check(`⑦ ${tag} マスタ管理の中の一般ユーザーの面は「この画面で消すか」と言い「マスタ管理か」と言わない・消す行を出さない`, mu
    && mu.some((x) => /管理者（マスタを直せる人）に知らせてください/.test(x.text) && /管理者がこの画面で消すか/.test(x.text + x.title) && !/マスタ管理か/.test(x.text + x.title))
    && mu.filter((x) => /行目/.test(x.text)).every((x) => x.disabled), mu);
  check(`⑦ ${tag} 一般ユーザーの面の字が切れない・コントラスト 4.5 以上`, tu && !tu.cut.length && !tu.low.length, tu);
  await shot(p, `skip-master-user-${tag}`);
  await closeMenu(p);
  await p.evaluate(() => { TPA.me = window.__me; });
  await p.click(".master-place .tpa-skip"); await sleep(300);
  if (tag === "1280x720") {
    // 面から消す（確かめの面で「消す」）→ 帯からその行が消える（前に画面で消せた行は今も消せる。割れ 1）
    await p.evaluate(() => [...document.querySelectorAll(".tpa-menu button[role=menuitem]")].find((b) => /id 902/.test(b.textContent))?.click()); await sleep(300);
    await p.click('.tpa-confirm [data-act="ok"]'); await sleep(1500);
    const after = await p.evaluate(async () => (await (await fetch("/api/masters/status")).json()).masters.equipment_master.skipped || []);
    // ⑧ 消した後の一言: 中身と残りの数（帯の札と同じ 1）・表の枠の中の下・右の直す欄にまたがらない
    const tp = await toastPlace(p);
    const chipNow = await p.evaluate(() => document.querySelector(".master-place .tpa-skip")?.textContent || "");
    check(`⑧ ${tag} 消した後の一言（何のマスタの何行目・中身・残り 1 が帯の札の数と同じ・role=status）`, tp && tp.role === "status"
      && /✓ 設備マスタの 19 行目（id 902・設備名 '数でない値の設備'）を消しました。 ?読めない行は残り 1/.test(tp.text) && /読めない行 1$/.test(chipNow), { tp, chipNow });
    check(`⑧ ${tag} 一言は表の枠の中の下（右の直す欄にまたがらない・2 段まで・「残り n」は折れない・画面に収まる）`, tp && tp.inFrame && !tp.overDetail && tp.oneLine && tp.inView, tp);
    await shot(p, `skip-master-toast-${tag}`);
    // マウスが乗っている間は消さない・離すと数秒で消える
    const tb = await p.evaluate(() => { const r = document.querySelector(".tpa-toast").getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; });
    await p.mouse.move(tb.x, tb.y); await sleep(6800);
    const kept = !!(await p.$(".tpa-toast"));
    await p.mouse.move(5, 5); await sleep(6800);
    const gone2 = !(await p.$(".tpa-toast"));
    check(`⑧ ${tag} 一言はマウスが乗っている間は消えず、離すと数秒で消える`, kept && gone2, { kept, gone2 });
    check(`⑤ ${tag} 面から消すと読めない行が 1 つ減る（id が字の行だけが残る）`, after.length === 1 && /id 'x'/.test(after[0].summary), after);
    // ⑦ id が字の行も面から消せる（何行目かで消す道）→ 帯から札が消える
    const bandNow = await p.evaluate(() => document.querySelector(".master-place .tpa-skip")?.textContent || "");
    check(`⑦ ${tag} 消した後の帯の札は「⚠ 設備マスタの読めない行 1」`, bandNow === "⚠ 設備マスタの読めない行 1", bandNow);
    await p.click(".master-place .tpa-skip"); await sleep(300);
    await p.evaluate(() => [...document.querySelectorAll(".tpa-menu button[role=menuitem]")].find((b) => /id 'x'/.test(b.textContent))?.click()); await sleep(300);
    await p.click('.tpa-confirm [data-act="ok"]'); await sleep(1500);
    const last = await p.evaluate(() => document.querySelector(".tpa-toast")?.textContent || "");
    check(`⑧ ${tag} 最後の 1 行を消した一言は「読めない行はもうありません」`, /✓ 設備マスタの 18 行目（id 'x'・設備名 '壊れた設備'）を消しました。 ?読めない行はもうありません/.test(last), last);
    const after2 = await p.evaluate(async () => (await (await fetch("/api/masters/status")).json()).masters.equipment_master.skipped || []);
    const gone = await p.evaluate(() => !document.querySelector(".master-place .tpa-skip"));
    check(`⑦ ${tag} id が字の行も面から消せる（読めない行が 0・帯の札が消える）`, after2.length === 0 && gone, { after2, gone });
    await shot(p, `skip-master-after-${tag}`, await p.evaluate(() => { const r = (document.querySelector(".master-place") || document.body).getBoundingClientRect(); return { x: 0, y: Math.max(0, r.top - 60), width: innerWidth, height: Math.min(innerHeight - Math.max(0, r.top - 60), r.height + 260) }; }));
  }
  // ⑧ データ元の面: 見出しは 1 段の「この画面の行（一覧・読みでは使っています）」、止めている事は面の下の小さな字（太字でない）
  if (await p.$(".tpa-menu")) await closeMenu(p);
  await p.evaluate(() => document.querySelector('#masterTabs [data-tab="sources"]')?.click());
  // 帯の札が移った先（データ元）の札に替わるまで待ってから押す（版 3.110.0 の作った後の採点の割れ 4。前は 1.2 秒で押し、帯が 5 秒ごとの
  // 見直しまで設備マスタの札のままだと設備マスタの面が開いた）
  const bandSrc = await p.waitForFunction(() => /^⚠ データ元の読めない行/.test(document.querySelector(".master-place .tpa-skip")?.textContent || ""), null, { timeout: 2000 })
    .then(() => true, () => false);
  check(`⑧ ${tag} データ元のタブへ移ると、帯の札はすぐ（2 秒以内）データ元の札に替わる`, bandSrc,
    await p.evaluate(() => document.querySelector(".master-place .tpa-skip")?.textContent || ""));
  await sleep(300);
  await p.click(".master-place .tpa-skip"); await sleep(300);
  const ds = await p.evaluate(() => {
    const m = document.querySelector(".tpa-menu"); if (!m) return null;
    const g = [...m.querySelectorAll(".tm-group")].find((x) => x.textContent.startsWith("この画面の行")), f = m.querySelector(".tm-foot");
    return { head: m.querySelector(".tm-head")?.textContent || "", group: g?.textContent || "", groupH: g ? Math.round(g.getBoundingClientRect().height) : 0,
             foot: f?.textContent || "", footSize: f ? parseFloat(getComputedStyle(f).fontSize) : 0, footWeight: f ? getComputedStyle(f).fontWeight : "",
             footLast: !!f && !f.nextElementSibling, rows: [...m.querySelectorAll("button[role=menuitem]")].map((b) => b.textContent) };
  });
  const td = await menuText(p);
  check(`⑧ ${tag} データ元の面: 見出しは 1 段の「この画面の行（一覧・読みでは使っています）」・止めている事は面の下の小さな字（11px 以上・太字でない）`, ds
    && /データ元の読めない行（data_sources\.json）/.test(ds.head) && ds.group === "この画面の行（一覧・読みでは使っています）" && ds.groupH <= 20
    && ds.foot === "この行に当たる直す・並べ替え・探し直しは、消すか直すまで止めています" && ds.footSize >= 11 && ds.footSize <= 12 && ds.footWeight === "400" && ds.footLast
    && ds.rows.some((x) => /id 990・キー 'bad1'/.test(x)), ds);
  check(`⑧ ${tag} データ元の面の字が切れない・コントラスト 4.5 以上`, td && !td.cut.length && !td.low.length, td);
  await shot(p, `skip-sources-open-${tag}`);
  await closeMenu(p);
  await worklogPart(p, tag);
}

// ⑩ 版 3.113.0（採点の指摘 6）: 作業実績の登録の一覧（データ元の「実績」の欄の「設備」の段）も、表でない行と触れる書きを断る行を
// skipped で知らせ、表の要約の段に同じ札（.db-warnb・「⚠ 実績の設備の読めない行 2」・押すと同じ面）。前は表でない行を黙って飛ばした。
// 作った後の採点の直し（B1〜B4・A8）: 欄を開く前の一覧の「実績」の状態と「設備」の段の見出しの要約にも同じ形の札・面の見出しは表でない行
// 「一覧では飛ばしています」と使っている行「一覧・読みでは使っています」に分ける・止める範囲の言葉・「直すこと」の囲みに 1 行・
// 消した後に段の見出しの要約を描き直す・1280 で一言が表の枠と下の段の境にまたがらない
async function worklogPart(p, tag) {
  await sleep(600);
  const listChip = await p.evaluate(() => { const row = document.querySelector('[data-sr-open="work"]')?.closest("tr"); const c = row?.querySelector(".sr-skip");
    if (!c) return null; const r = c.getBoundingClientRect(), k = getComputedStyle(c), td = c.closest("td"), tr = td.getBoundingClientRect();
    return { text: c.textContent, h: Math.round(r.height), bg: k.backgroundColor, inRow: r.bottom <= row.getBoundingClientRect().bottom + 1,
             inCell: r.left >= tr.left - 1 && r.right <= tr.right + 1, cut: td.scrollWidth > td.clientWidth + 1, pageX: document.documentElement.scrollWidth <= innerWidth + 1 }; });
  await shot(p, `skip-worklog-list-${tag}`, await p.evaluate(() => { const r = (document.querySelector('[data-sr-open="work"]')?.closest("table") || document.body).getBoundingClientRect();
    return { x: 0, y: Math.max(0, r.top - 60), width: innerWidth, height: Math.min(innerHeight - Math.max(0, r.top - 60), r.height + 120) }; }));
  check(`⑩ ${tag} 欄を開く前のデータ元の一覧の「実績」の名前の横に同じ形の札（「⚠ 実績の設備の読めない行 2」・欄に収まり切れない・行に収まる・横に送らない）`,
    listChip && listChip.text === "⚠ 実績の設備の読めない行 2" && listChip.h <= 22 && listChip.inRow && listChip.inCell && !listChip.cut && listChip.pageX, listChip);
  await p.evaluate(() => document.querySelector('[data-sr-open="work"]')?.click()); await sleep(1500);
  const head = await p.evaluate(() => { const h = document.querySelector('.sr-card.is-open .sr-sec[data-sec="equip"] .sr-sh'); const c = h?.querySelector(".sr-skip");
    if (!c) return null; const r = c.getBoundingClientRect(), hr = h.getBoundingClientRect();
    return { text: c.textContent, open: h.getAttribute("aria-expanded"), inHead: r.right <= hr.right + 1 && r.bottom <= hr.bottom + 1, visible: r.width > 0, tags: [...h.querySelectorAll(".sr-tag")].map((t) => t.textContent) }; });
  check(`⑩ ${tag} 閉じたままの「設備」の段の見出しの要約に同じ札が「HOT 古い」などと並ぶ（開く前に分かる）`,
    head && head.text === "⚠ 実績の設備の読めない行 2" && head.visible && head.inHead && head.tags.length >= 1, head);
  await shot(p, `skip-worklog-head-${tag}`, await p.evaluate(() => { const r = (document.querySelector(".sr-card.is-open") || document.body).getBoundingClientRect();
    return { x: 0, y: Math.max(0, r.top - 20), width: innerWidth, height: Math.min(innerHeight - Math.max(0, r.top - 20), 360) }; }));
  await p.evaluate(() => document.querySelector('.sr-card.is-open [data-sr-sec="equip"]')?.click());
  await p.waitForSelector(".sr-card.is-open [data-sr-wl] .wl-sum", { timeout: 8000 }).catch(() => {});
  await sleep(600);
  const c = await chip(p, ".sr-card.is-open [data-sr-wl] .wl-sum");
  const clip = await p.evaluate(() => { const r = (document.querySelector(".sr-card.is-open [data-sr-wl]") || document.body).getBoundingClientRect();
    return { x: 0, y: Math.max(0, r.top - 80), width: innerWidth, height: Math.max(40, Math.min(innerHeight - Math.max(0, r.top - 80), r.height + 120)) }; });
  await shot(p, `skip-worklog-${tag}`, clip);
  check(`⑩ ${tag} 実績の設備の表の要約の段に札（押せるボタン・「⚠ 実績の設備の読めない行 2」・1 段・段からはみ出さない・重ならない・横に送らない）`,
    c && c.button && c.visible && c.text === "⚠ 実績の設備の読めない行 2" && c.oneLine && c.inside && !c.overlap && c.pageX
    && SHAPES.has(await chipShape(p, ".sr-card.is-open [data-sr-wl] .wl-sum")), c);
  const todo = await p.evaluate(() => [...document.querySelectorAll(".sr-card.is-open .wl-todo > div")].map((d) => d.textContent));
  check(`⑩ ${tag} 「直すこと」の囲みに読めない行の 1 行（何行目・理由・表でない行がある間は保存できない・理由と消し方）`,
    todo.length >= 1 && /^読めない行work_log_files\.json の \d+ 行目（表でない行）・\d+ 行目（版（rev）が読めません/.test(todo[0]) && /表でない行がある間は、どの行の直す・並べ替え・探し直し・登録を消すも止めています/.test(todo[0]) && /理由と消し方/.test(todo[0]), todo);
  if (!c || !c.button) return;
  const m = await openMenu(p, ".sr-card.is-open [data-sr-wl] .wl-sum");
  const tm = await menuText(p);
  const groups = await p.evaluate(() => [...document.querySelectorAll(".tpa-menu .tm-group")].map((g) => {
    const rows = []; for (let n = g.nextElementSibling; n && !n.classList.contains("tm-group") && !n.classList.contains("tm-sep"); n = n.nextElementSibling) rows.push(n.textContent);
    return { g: g.textContent, rows }; }));
  const foot = await p.evaluate(() => document.querySelector(".tpa-menu .tm-foot")?.textContent || "");
  check(`⑩ ${tag} 札を押すと同じ面（実績の設備の読めない行・× で消せる）。見出しは表でない行「一覧では飛ばしています」・版の読めない行「一覧・読みでは使っています」に分ける`, m
    && /実績の設備の読めない行（work_log_files\.json）/.test(m.head) && m.items.some((x) => /表でない行/.test(x.title) && !x.disabled) && m.items.some((x) => /id 991/.test(x.text) && !x.disabled) && m.inView
    && groups.some((x) => x.g === "この画面の行（一覧では飛ばしています）" && x.rows.length === 1 && /表でない行/.test(x.rows[0]))
    && groups.some((x) => x.g === "この画面の行（一覧・読みでは使っています）" && x.rows.length === 1 && /id 991/.test(x.rows[0])), { m, groups });
  check(`⑩ ${tag} 面の下の言葉は止める範囲どおり（表でない行がある間は、どの行の直す・並べ替え・探し直し・登録を消すも止める）`,
    /表でない行がある間は、どの行の直す・並べ替え・探し直し・登録を消すも止めています/.test(foot), foot);
  check(`⑩ ${tag} 実績の設備の面の字が切れない・コントラスト 4.5 以上`, tm && !tm.cut.length && !tm.low.length, tm);
  await shot(p, `skip-worklog-open-${tag}`);
  if (tag === "1280x720") {
    // 表でない行を消す → 一言は表の枠の中・下の段（保存・閉じる）の境にまたがらない・段の見出しの要約と表の要約の札が「1」に替わる
    const cm = await openConfirm(p, /表でない行|13 行目/);
    check(`⑩ ${tag} 表でない行の消す確かめは同じ窓（実績の設備の読めない行を消しますか）`, cm && cm.title === "実績の設備の読めない行を消しますか" && cm.inView, cm);
    await p.click('.tpa-confirm [data-act="ok"]'); await sleep(2000);
    const after = await p.evaluate(() => {
      const t = document.querySelector(".tpa-toast"), foot = document.querySelector(".sr-card.is-open .sr-acts");
      const tr = t?.getBoundingClientRect(), fr = foot?.getBoundingClientRect();
      const wrap = document.querySelector(".sr-card.is-open [data-sr-wl] .master-table-wrap"), sc = document.querySelector("#masterSettings");
      const wb = Math.min(wrap?.getBoundingClientRect().bottom ?? 1e9, sc?.getBoundingClientRect().bottom ?? 1e9);
      return { toast: t?.textContent || "", aboveFoot: !!tr && (!fr || tr.bottom <= fr.top + 1), inVisible: !!tr && tr.bottom <= wb + 1,
               head: document.querySelector('.sr-card.is-open .sr-sec[data-sec="equip"] .sr-sum')?.textContent || "",
               wl: document.querySelector(".sr-card.is-open .wl-sum .tpa-skip")?.textContent || "" };
    });
    await shot(p, `skip-worklog-deleted-${tag}`);
    check(`⑩ ${tag} 消した後: 一言は「残り 1」・見える表の下の縁より上で下の段にまたがらない・段の見出しの要約と表の要約の札が「1」に替わる`,
      /読めない行は残り 1/.test(after.toast) && after.aboveFoot && after.inVisible && /⚠ 実績の設備の読めない行 1/.test(after.head) && after.wl === "⚠ 実績の設備の読めない行 1", after);
    // 2 つ目も消す → 段の見出しの札・表の要約の札・「直すこと」の 1 行・一覧の名前の横の札がどれも無い（版 3.113.0 の採点し直しの減点）
    await p.click(".sr-card.is-open .wl-sum .tpa-skip"); await sleep(400);
    await openConfirm(p, /id 991/);
    await p.click('.tpa-confirm [data-act="ok"]'); await sleep(2500);
    const gone = await p.evaluate(() => ({
      toast: document.querySelector(".tpa-toast")?.textContent || "",
      head: !!document.querySelector('.sr-card.is-open .sr-sec[data-sec="equip"] .sr-skip'),
      wl: !!document.querySelector(".sr-card.is-open .wl-sum .tpa-skip"),
      todo: [...document.querySelectorAll(".sr-card.is-open .wl-todo > div")].some((d) => /読めない行/.test(d.textContent)) }));
    await shot(p, `skip-worklog-deleted2-${tag}`);
    await p.evaluate(() => document.querySelector(".sr-card.is-open [data-sr-close]")?.click()); await sleep(1200);
    gone.list = await p.evaluate(() => !!document.querySelector('[data-sr-open="work"]')?.closest("tr")?.querySelector(".sr-skip"));
    await shot(p, `skip-worklog-list-after-${tag}`);
    check(`⑩ ${tag} 2 つ目も消した後: 段の見出しの札・表の要約の札・「直すこと」の読めない行・一覧の名前の横の札がどれも無い（一言は「もうありません」）`,
      /読めない行はもうありません/.test(gone.toast) && !gone.head && !gone.wl && !gone.todo && !gone.list, gone);
  } else await closeMenu(p);
}
