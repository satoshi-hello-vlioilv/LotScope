// 評価関数（開発用。版 3.43.0）: 数の表示形式（static/js/num-format.js）が、Excel の「セルの書式設定 → 表示形式」と同じ字を出すかを
// 形ごとに突き合わせる（期待の字は Excel の書式コードの決まり〈Microsoft のヘルプ「数値の表示形式のコード」〉から決めた字）。画面の選び → コード（build）も確かめる。
//   node program/tools/num-format-check.mjs     … 全部合えば OK（終了コード 0）
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const JS = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../app/static/js");
const ctx = { console };
ctx.window = ctx;
vm.createContext(ctx);
vm.runInContext(fs.readFileSync(path.join(JS, "num-format.js"), "utf8"), ctx, { filename: "num-format.js" });
const N = ctx.NumFormat;

// 事例は窓（desktop/ui/src/model/numfmt.rs）と同じ表（tests/fixtures/num_format_cases.json）。cases … [コード, 値, 期待の字, 期待の色]
const NF = JSON.parse(fs.readFileSync(path.resolve(JS, "../../../tests/fixtures/num_format_cases.json"), "utf8"));
const cases = NF.cases.slice();
let bad = 0;
for (const [code, v, want, color] of [...cases, ...NF.grid]) {
  const got = N.format(v, code);
  if (got.text !== want || (got.color || "") !== color) { bad++; console.log(`NG ${JSON.stringify(code)} ${v} → ${JSON.stringify(got.text)} ${got.color || ""}（期待 ${JSON.stringify(want)} ${color}）`); }
}
// 画面の選び → コード → 字
const built = NF.built;
for (const [ui, v, want] of built) {
  const code = N.build(ui), got = code ? N.text(v, code) : "";
  if (got !== want) { bad++; console.log(`NG build ${JSON.stringify(ui)} → ${code} → ${JSON.stringify(got)}（期待 ${JSON.stringify(want)}）`); }
}
// 知らせ: 日付のコード・囲んでいない英字・使えない [ ]
const warns = NF.warns;
for (const [code, want] of warns) if ((N.check(code).length > 0) !== want) { bad++; console.log(`NG check ${code}: ${N.check(code)}`); }
for (const [code, want] of NF.literal) if (N.hasLiteral(code) !== want) { bad++; console.log(`NG hasLiteral ${code}`); }
for (const [code, want] of NF.bare) if (N.bare(code) !== want) { bad++; console.log(`NG bare ${code} → ${N.bare(code)}`); }
cases.push(...NF.grid, ...NF.literal, ...NF.bare);
// 値の計算（版 3.45.0）: 演算子から書くと前に値・全角・かっこ・累乗・0 で割る（null）・読めない式は知らせ
// 事例は窓（desktop/src/num_expr.rs）と同じ表（tests/fixtures/num_expr_cases.json）
const exprs = JSON.parse(fs.readFileSync(path.resolve(JS, "../../../tests/fixtures/num_expr_cases.json"), "utf8")).cases;
for (const [src, x, want] of exprs) {
  const r = N.expr(src), got = want === "err" ? (r.error ? "err" : r.fn(x)) : want === "none" ? (r.fn ? "fn" : "none") : r.fn ? r.fn(x) : r.error;
  if (got !== want) { bad++; console.log(`NG expr ${JSON.stringify(src)}(${x}) → ${JSON.stringify(got)}（期待 ${JSON.stringify(want)}）`); }
}
cases.push(...exprs);
// 基準の数（版 3.103.0）: ［名前］をセルの数に読む式と、基準の数を作る式（値 x を使わない）
const table = JSON.parse(fs.readFileSync(path.resolve(JS, "../../../tests/fixtures/num_expr_cases.json"), "utf8"));
const near = (a, b) => (typeof a === "number" && typeof b === "number" ? Math.abs(a - b) <= 1e-9 * Math.max(1, Math.abs(b)) : a === b);
const vcases = table.varCases.map(([src, x, env, want]) => [src, x, env, want, false]).concat(table.baseCases.map(([src, env, want]) => [src, null, env, want, true]));
for (const [src, x, env, want, base] of vcases) {
  const r = N.expr(src, { names: Object.keys(env), base });
  const got = want === "err" ? (r.error ? "err" : r.fn(x, env)) : want === "none" ? (r.fn ? "fn" : "none") : r.fn ? r.fn(x, env) : r.error;
  if (!near(got, want)) { bad++; console.log(`NG expr ${JSON.stringify(src)}(${x}, ${base ? "基準" : "値"}) → ${JSON.stringify(got)}（期待 ${JSON.stringify(want)}）`); }
}
for (const [src, names, text] of table.texts) { const t = N.expr(src, { names }).text; if (t !== text) { bad++; console.log(`NG 見せ方 ${src} → ${t}（期待 ${text}）`); } }
if (!N.expr("÷[稼働直]").error) { bad++; console.log("NG 名前を渡さない式の角かっこが読めた"); }
cases.push(...vcases, ...table.texts);
console.log(bad ? `NG ${cases.length + built.length + warns.length + 1} 件中 ${bad} 件が違う` : `OK（${cases.length + built.length + warns.length + 1} 件が Excel の決まりと同じ）`);
process.exit(bad ? 1 : 0);
