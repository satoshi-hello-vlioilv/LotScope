// 合わせたデータどうしの計算（版 3.183.0）の式の決まりの評価関数: 画面の dashboard-linkcalc.js を、人の事例の表 tests/fixtures/link_expr_cases.json で確かめる
//   node program/tools/linkcalc-check.mjs          終了コード 0 で OK
// 窓の側（layout_clean が受ける式・断る式）は desktop/src/link_calc.rs の試験が同じ表を読む。
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import vm from "node:vm";

const app = join(dirname(fileURLToPath(import.meta.url)), "..");
const page = { console, TPA: {} }; page.window = page; vm.createContext(page);
for (const f of ["num-format", "dashboard-linkcalc"]) vm.runInContext(readFileSync(join(app, "app/static/js", `${f}.js`), "utf8"), page, { filename: f });
const L = page.TPA.linkCalc, table = JSON.parse(readFileSync(join(app, "tests/fixtures/link_expr_cases.json"), "utf8")), bad = [];
let n = 0;
const same = (what, got, want) => { n++; if (got !== want) bad.push(`${what}: ${JSON.stringify(got)}（表 ${JSON.stringify(want)}）`); };
for (const c of table.cases) {
  const r = L.check(c.text, c.n);
  same(`${c.text}（${c.n}）を覚える形`, r.expr || null, c.expr);
  if (c.show != null) same(`${c.text} の見せ方`, L.show(c.text), c.show);
  same(`${c.text} の直し方の言葉`, c.error ? r.error.includes(c.error) : r.error === "", true);
  if (r.expr) same(`${c.text} を覚えて読み直す`, L.check(L.show(r.expr), c.n).expr, c.expr);
}
for (const c of table.renumber) same(`${c.expr} の番号を ${c.to} へ`, L.renumber(c.expr, (i) => c.to[i]), c.want);
for (const [k, title, want] of table.names) same(`${k}・${title} の名前`, L.preset(k, title).name, want);
for (const [k] of L.PRESETS) same(`${k} を鍵に戻す`, L.presetOf(L.preset(k)), k);
const used = { terms: { "①": 199, "②": 2964 }, span: "2026/06〜2026/10", miss: [["②", "2026/05", 1]] }, num = (v) => v.toLocaleString("ja-JP");
same("計に使った数", L.sumText({ expr: "①÷②" }, used, num), "199 ÷ 2,964");
same("計の範囲", JSON.stringify(L.spanText(used)), JSON.stringify({ span: "26/06〜26/10 の月ごとの数の計", why: "26/05は②が無い", none: false }));
same("そろう日付が無い", L.spanText({ none: true, miss: [] }).none, true);
same("同じ所が無いデータは 1 つにまとめる", L.spanText({ span: "2026/06〜2026/10", miss: [["②", "2026/05", 1], ["④", "2026/05", 1], ["③", "2026/04", 2]] }).why, "26/05は②④が無い・26/04 など 2 つは③が無い");
bad.forEach((x) => console.log("NG", x));
console.log(bad.length ? `NG ${bad.length} / ${n}` : `OK（合わせたデータの計算の式 ${n} 通り）`);
process.exit(bad.length ? 1 : 0);
