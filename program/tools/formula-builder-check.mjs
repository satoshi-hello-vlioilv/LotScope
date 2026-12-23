// 評価関数（開発用）: 式ビルダー（static/js/formula-builder.js）で組み立てた物が、式の決まり（list-formula.js。WaveLog と同じ）で
// 読めて、思ったとおりの値になるかを、形ごとに突き合わせる。
//   node program/tools/formula-builder-check.mjs     … 全部合えば OK（終了コード 0）
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const JS = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../app/static/js");
const ctx = { console };
ctx.window = ctx; ctx.WL = {};
vm.createContext(ctx);
for (const f of ["list-formula.js", "formula-builder.js"]) vm.runInContext(fs.readFileSync(path.join(JS, f), "utf8"), ctx, { filename: f });
const { build } = ctx.FormulaBuilder, F = ctx.WL.formula;

// 事例は GPUI の式ビルダー（desktop/ui/src/model/fcalc.rs の試験）と同じ表（版 3.186.0 にここから移した）
const { row, cases, blanks } = JSON.parse(fs.readFileSync(path.resolve(JS, "../../../tests/fixtures/formula_builder_cases.json"), "utf8"));
let ng = 0;
for (const { name, spec, formula, value } of cases) {
  const f = build(spec), chk = F.check(f), got = chk.ok ? F.compile(f).run(row) : null;
  const okText = f === formula, okVal = String(got) === String(value);
  if (!okText || !okVal) ng++;
  console.log(`${okText && okVal ? "OK" : "NG"} ${name}: ${f} → ${JSON.stringify(got)}${okText ? "" : `（式の期待: ${formula}）`}${okVal ? "" : `（値の期待: ${JSON.stringify(value)}）`}`);
}
for (const { kind, cols, formula } of blanks) {
  const f = build(ctx.FormulaBuilder.blank(kind, cols));
  if (f !== formula) { ng++; console.log(`NG 最初の形 ${kind}（列 ${cols.length}）: ${f}（期待: ${formula}）`); }
}
const n = cases.length + blanks.length;
console.log(ng ? `FAILED ${ng}/${n}` : `OK ${n}/${n}`);
process.exit(ng ? 1 : 0);
