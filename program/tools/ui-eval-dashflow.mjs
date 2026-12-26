// 評価関数（開発用）: ダッシュボードの縦に並べる型（版 3.140.0。利用者の要望 2026-12-04。決め方 採点「ダッシュボードの縦に並べる型」（program/docs/SCORING_RECORDS.md の行） の 2 回目の A2）。
//   要望「画面 1 枚が基本。同じ型のパネルを初心者向けに軒並み貼っておく形も。その形は縦スクロールだけ許し、パネルをいくつでも足せるように」（layout.flow = "scroll"）
//   node program/tools/ui-eval-dashflow.mjs [1728x1152]
// ① 縦に並べる型（24 枚・約 2 画面）: グリッドだけが縦に送れる（横には送れない・頁は送れない・道具の行は動かない）。段の高さは画面 1 枚の型の 8 段と同じ
// ② 見えていないパネルの数は引かない（開いた時の問い合わせは見える近くの分だけ）・下へ送ると引いて描く
// ③ 下にまだあることが分かる（「↓ 下にあと n 枚」の n＝下の端より下にあるパネルの数）・押すと 1 画面分 下へ・下の端では全部見ている知らせ。知らせは中身に被らない
// ④ 編集: 並べ方の札「1 画面に収める｜縦に並べる」・下の「＋ パネル」で最後のパネルの右か下に足す（上の途中の空きには入れない）・
//    足した直後の「やめる」で足したのも消す・枚数・
//    25 枚目も足せる（画面 1 枚の型は 24 枚まで）・保存して読み直しても縦に並べる型のまま
// ⑤ 画面 1 枚の型へ戻す: 16 段・24 枚を超えていれば戻さず理由を言う・入るなら戻し、スクロールしない
// ⑥ 複製は元の右に並ぶ（同じ型を軒並み並べる）・キーで 16 段より下へ動かせる
// ⑦ 画面 1 枚の型は今までどおり（スクロールしない・24 枚まで）。日付の棒が幅に入らないときは新しい方を残す（版 3.140.0）
// 全部合えば終了コード 0。
import { launch, sleep, parseView, waitDash, SCROLL_LAYOUT } from "./ui-harness.mjs";

const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${String(JSON.stringify(got)).slice(0, 600)}`}`); if (!ok) fails.push(name); };
const errors = [];
const VIEW = parseView(process.argv[2] || "1728x1152");
const app = await launch();
try {
  const p = await app.newPage("light", VIEW, { screen: "dash" });
  p.on("pageerror", (e) => errors.push(e.message));
  const asked = [];
  p.on("request", (r) => { if (r.url().includes("/api/dashboard/query")) { try { asked.push(JSON.parse(r.postData() || "{}").panel.id); } catch { /* 形の違う問い合わせ */ } } });
  await waitDash(p);
  const fitRows = await p.evaluate(() => { const g = document.querySelector("#dashGrid"); return { h: g.clientHeight, sh: g.scrollHeight }; });
  check("⑦ 画面 1 枚の型（標準）はスクロールしない", fitRows.sh <= fitRows.h + 1, fitRows);
  // 画面 1 枚の型の 1 段の高さ（8 段）
  const fitRow = await p.evaluate(() => { const g = document.querySelector("#dashGrid"); return (g.clientHeight - 10 * 7) / 8; });

  // ① ② 縦に並べる型を開く
  asked.length = 0;
  await p.evaluate((l) => Dashboard._setLayout(l), SCROLL_LAYOUT); await sleep(1500); await waitDash(p); await sleep(500);
  const first = [...new Set(asked)];
  const s1 = await p.evaluate(() => {
    const g = document.querySelector("#dashGrid"), k = document.querySelector('#dashGrid .db-p[data-id="k0"]');
    const before = document.querySelector("#dashBar").getBoundingClientRect().top;
    g.scrollLeft = 300; const left = g.scrollLeft;
    window.scrollTo(0, 500); const page = document.scrollingElement.scrollTop;
    return { h: g.clientHeight, sh: g.scrollHeight, sw: g.scrollWidth, w: g.clientWidth, left, page, row: k.getBoundingClientRect().height, bar: before };
  });
  check("① 縦に送れる（中身が見える高さより高い）", s1.sh > s1.h + 100, s1);
  check("① 横には送れない（scrollLeft を 300 にしても 0・中身の幅は見える幅）", s1.left === 0 && s1.sw <= s1.w + 1, s1);
  check("① 頁は送れない（送れるのはグリッドだけ）", s1.page === 0, s1);
  check(`① 段の高さは画面 1 枚の型の 8 段と同じ（${Math.round(s1.row)} ≒ ${Math.round(fitRow)}）`, Math.abs(s1.row - fitRow) <= 3, { row: s1.row, fitRow });
  check(`② 開いた時に引いたのは見える近くのパネルだけ（${first.length} / 24 枚）`, first.length >= 4 && first.length < 24, first);
  const all = SCROLL_LAYOUT.panels.map((x) => x.id), last = all[all.length - 1];
  check("② いちばん下のパネルはまだ引いていない", !first.includes(last), first);

  // ③ 下にまだある
  const more = () => p.evaluate(() => {
    const g = document.querySelector("#dashGrid"), b = document.querySelector("[data-db-scrolldown]"), gb = g.getBoundingClientRect();
    const below = [...g.querySelectorAll(".db-p")].filter((el) => el.getBoundingClientRect().top > gb.bottom - 24).length;
    const shown = b && !b.hidden && !b.disabled && b.offsetParent ? b.textContent.replace(/\s+/g, "") : "";
    // 知らせ（押す所）が、パネルに被っていないか
    const r = b && b.getBoundingClientRect();
    const over = r && r.width ? [...g.querySelectorAll(".db-p")].some((el) => { const q0 = el.getBoundingClientRect(), q = { left: q0.left, right: q0.right, top: Math.max(q0.top, gb.top), bottom: Math.min(q0.bottom, gb.bottom) }; return q.top < q.bottom && r.left < q.right && q.left < r.right && r.top < q.bottom && q.top < r.bottom; }) : false;
    return { below, shown, over, top: g.scrollTop, all: document.querySelector("#dashScreen").textContent.includes("全部見ています") };
  });
  const m1 = await more();
  check(`③ 「↓ 下にあと ${m1.below} 枚」と出る（下の端より下のパネルの数）`, m1.below > 0 && m1.shown.includes(`下にあと${m1.below}枚`), m1);
  check("③ 知らせはパネルに被らない", !m1.over, m1);
  await p.click("[data-db-scrolldown]"); await sleep(900);
  const m2 = await more();
  check("③ 押すと下へ送れる", m2.top > m1.top + 100, { m1, m2 });
  await p.evaluate(() => { const g = document.querySelector("#dashGrid"); g.scrollTop = g.scrollHeight; }); await sleep(1500); await waitDash(p); await sleep(500);
  const m3 = await more();
  check("③ 下の端では、全部見ていると分かる（下にあと n 枚が出ない）", !m3.shown.includes("下にあと") && m3.all, m3);
  const lastBody = await p.$eval(`#dashGrid .db-p[data-id="${last}"] .db-pb`, (x) => ({ svg: !!x.querySelector("svg"), wait: !!x.querySelector(".db-wait"), text: x.textContent.trim().slice(0, 80) }));
  check(`② 下へ送ると、いちばん下のパネル（${last}）も引いて描く`, asked.includes(last) && !lastBody.wait && (lastBody.svg || lastBody.text), { asked: asked.includes(last), lastBody });
  const barTop = await p.evaluate(() => document.querySelector("#dashBar").getBoundingClientRect().top);
  check("① 道具の行は送っても動かない", Math.abs(barTop - s1.bar) <= 1, { barTop, was: s1.bar });

  // ④ 編集
  await p.click("[data-db-editmode]"); await sleep(400);
  const e1 = await p.evaluate(() => ({ flow: [...document.querySelectorAll("[data-db-flow]")].map((b) => `${b.dataset.dbFlow}:${b.getAttribute("aria-pressed")}:${b.textContent.trim()}`),
    count: document.querySelector("#dashBar .db-count")?.textContent.trim(), rows: !!document.querySelector("[data-db-rows]"), msg: document.querySelector("#dashBar .db-msg")?.textContent }));
  check("④ 並べ方の札「1 画面に収める｜縦に並べる」で、縦に並べるが押されている", e1.flow.join("|") === "fit:false:1 画面に収める|scroll:true:縦に並べる", e1);
  check("④ 縦に並べる型では段の欄の代わりに枚数（24 枚）", e1.count === "24 枚" && !e1.rows, e1);
  check("④ 編集の知らせは下の「＋ パネル」で足すと言う", /下の「＋ パネル」で足す/.test(e1.msg || ""), e1.msg);
  await p.evaluate(() => { const g = document.querySelector("#dashGrid"); g.scrollTop = g.scrollHeight; }); await sleep(400);
  const lay0 = await p.evaluate(() => JSON.parse(JSON.stringify(Dashboard._layout ? Dashboard._layout() : null)));
  await p.click("#dashGrid .db-addband [data-db-addat]"); await sleep(700);
  const add1 = await p.evaluate(() => Dashboard._layout());
  const np = add1.panels[add1.panels.length - 1], bottom0 = Math.max(...lay0.panels.map((x) => x.y + x.h));
  check(`④ 下の「＋ パネル」で 25 枚目を足せる（${np.w}×${np.h} を ${np.x},${np.y}）`, add1.panels.length === 25, add1.panels.length);
  check("④ 足す所は最後のパネルの下（上の途中の空きには入れない）", np.y >= bottom0 - np.h && np.y + np.h > bottom0 - 1, { np, bottom0 });
  const vis = await p.evaluate((id) => { const g = document.querySelector("#dashGrid").getBoundingClientRect(), r = document.querySelector(`#dashGrid .db-p[data-id="${id}"]`).getBoundingClientRect(); return r.top >= g.top - 1 && r.top < g.bottom; }, np.id);
  check("④ 足したパネルが見えている", vis, np.id);
  // 足した直後に組む所で「やめる」と、足したのも取り消す（空のパネルが残らない。2 回目の採点の指摘）
  await p.click("[data-de-cancel]"); await sleep(500);
  const n24 = await p.evaluate(() => ({ n: Dashboard._layout().panels.length, msg: document.querySelector("#dashBar .db-msg")?.textContent }));
  check("④ 足した直後の「やめる」で、足したパネルも消える", n24.n === 24 && /取り消しました/.test(n24.msg || ""), n24);
  // 足して当てるのを続けて 30 枚に（画面 1 枚の型の 24 枚を超える）
  for (let i = 0; i < 6; i++) { await p.evaluate(() => document.querySelector("#dashGrid .db-addband [data-db-addat]").click()); await sleep(300); await p.click("[data-de-apply]"); await sleep(250); }
  const n30 = await p.evaluate(() => Dashboard._layout().panels.length);
  check("④ 30 枚まで足せる", n30 === 30, n30);
  // 保存して読み直しても、縦に並べる型のまま
  const saved = await p.evaluate(async () => { const r = await fetch("/api/dashboards", TPA.json("POST", { name: "縦の試し", scope: "me", standard: false, body: Dashboard._layout() })); return { ok: r.ok, d: await r.json() }; });
  check("④ 30 枚の縦に並べる型を保存できる", saved.ok, saved);
  const back = await p.evaluate(async () => { const d = await (await fetch("/api/dashboards", { cache: "no-store" })).json(); const it = d.items.find((x) => x.name === "縦の試し"); return it && { flow: it.body.flow, n: it.body.panels.length, rows: it.body.rows }; });
  check("④ 読み直しても縦に並べる型・30 枚", back && back.flow === "scroll" && back.n === 30, back);
  const fit30 = await p.evaluate(async () => { const b = { ...Dashboard._layout() }; delete b.flow; const r = await fetch("/api/dashboards", TPA.json("POST", { name: "1 画面の試し", scope: "me", standard: false, body: b })); return r.status; });
  check("⑦ 画面 1 枚の型の 30 枚は保存で断る（24 枚まで）", fit30 === 400, fit30);

  // ⑤ 画面 1 枚の型へ戻す: 入らないと戻さず理由を言う
  await p.click('[data-db-flow="fit"]'); await sleep(400);
  const f1 = await p.evaluate(() => ({ flow: Dashboard._layout().flow, msg: document.querySelector("#dashBar .db-msg")?.textContent }));
  check("⑤ 入らないときは戻さず、理由（段と枚数）を言う", f1.flow === "scroll" && /1 画面に収まりません/.test(f1.msg || "") && /30 枚/.test(f1.msg || ""), f1);
  // ⑥ 複製は元の右に・キーで 16 段より下へ
  const SMALL = { rows: 8, flow: "scroll", panels: [{ id: "a", x: 0, y: 0, w: 4, h: 2, title: "A", visual: "kpi", source: "work", body: { rows: [], cols: [], measures: [{ agg: "lots" }] } }] };
  await p.evaluate((l) => { Dashboard._setLayout(l); }, SMALL); await sleep(600);
  await p.click('#dashGrid .db-p[data-id="a"] [data-db-dup]'); await sleep(400);
  await p.click('#dashGrid .db-p[data-id="a"] [data-db-dup]'); await sleep(400);
  await p.click('#dashGrid .db-p[data-id="a"] [data-db-dup]'); await sleep(400);
  const dup = await p.evaluate(() => Dashboard._layout().panels.map((x) => [x.x, x.y]));
  check("⑥ 複製は元の右へ、入らなければ下の段の左から（読む順に並ぶ）", JSON.stringify(dup) === JSON.stringify([[0, 0], [4, 0], [8, 0], [0, 2]]), dup);
  await p.evaluate((l) => { Dashboard._setLayout(l); }, SMALL); await sleep(600);
  await p.focus('#dashGrid .db-p[data-id="a"]');
  for (let i = 0; i < 20; i++) { await p.keyboard.press("ArrowDown"); await sleep(60); }
  const ay = await p.evaluate(() => Dashboard._layout().panels.find((x) => x.id === "a").y);
  check(`⑥ キーで 16 段より下へ動かせる（y = ${ay}）`, ay >= 16, ay);
  // ⑤ 入るなら戻す・スクロールしない
  await p.evaluate((l) => { Dashboard._setLayout(l); }, SMALL); await sleep(600);
  await p.click('[data-db-flow="fit"]'); await sleep(500);
  const f2 = await p.evaluate(() => { const g = document.querySelector("#dashGrid"); return { flow: Dashboard._layout().flow || "", rows: Dashboard._layout().rows, sel: !!document.querySelector("[data-db-rows]"), sh: g.scrollHeight, h: g.clientHeight }; });
  check("⑤ 入るなら 1 画面に収める型に戻し、段の欄が出て、スクロールしない", f2.flow === "" && f2.rows === 8 && f2.sel && f2.sh <= f2.h + 1, f2);
  // ⑦ 日付の棒が幅に入らないとき、新しい方を残す
  const NARROW = { rows: 8, panels: [{ id: "d", x: 0, y: 0, w: 2, h: 4, title: "", visual: "column", source: "work", period: { column: "@workday", kind: "days", n: 14 },
    body: { rows: [{ column: "@workday", part: "" }], cols: [], measures: [{ agg: "lots" }] } }] };
  await p.click("[data-db-leave]").catch(() => {}); await p.click("[data-db-discard]").catch(() => {}); await sleep(300);
  await p.evaluate((l) => Dashboard._setLayout(l), NARROW); await sleep(1200); await waitDash(p); await sleep(500);
  const nd = await p.evaluate(() => { const el = document.querySelector('#dashGrid .db-p[data-id="d"]'); return { foot: el.querySelector(".db-pf")?.textContent || "", ticks: [...el.querySelectorAll("svg text")].map((t) => t.textContent) }; });
  check(`⑦ 幅に入らない日付の棒は新しい方を残す（添え書き「${nd.foot.trim()}」）`, /新しい方の \d+ \/ \d+ 日を描いています/.test(nd.foot) && nd.ticks.includes("10/2"), nd);
  check("画面のエラーが無い", errors.length === 0, errors);
} finally {
  await app.close();
}
console.log(fails.length ? `\n${fails.length} 件 NG` : "\nすべて OK");
process.exit(fails.length ? 1 : 0);
