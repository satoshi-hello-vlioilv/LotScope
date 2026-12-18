// 評価関数（開発用。版 3.50.0）: 行・列・値の札を引いて組み替える決まり（static/js/pivot-dnd.js の move・remove）。node で流す（tests/test_screen_parts.py からも）。
//   node program/tools/pivot-dnd-check.mjs
// 事例は人が仕様から書いた表 tests/fixtures/pivot_dnd_cases.json（版 3.175.0 から。GPUI の desktop/ui/src/model/dnd.rs の試験も同じ表を流す）:
// 1. 同じ枠の中の並べ替え（前へ・後へ・同じ所は動かない）  2. 行 ⇔ 列へ移す（差し込む所・満ちていれば置いた札と入れ替える）
// 3. カラムの札から足す（別の枠にあれば移す・同じ枠なら並べ替え・満ちていれば断る）  4. 値 ⇔ 行・列は動かさない  5. 外す
// 6. 札の数は増えも減りもしない（同じ札が 2 つにならない。総当たり）。全部合えば終了コード 0
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const JS = path.resolve(HERE, "../app/static/js");
const T = JSON.parse(fs.readFileSync(path.resolve(HERE, "../tests/fixtures/pivot_dnd_cases.json"), "utf8"));
const ctx = { console }; ctx.window = ctx; vm.createContext(ctx);
vm.runInContext(fs.readFileSync(path.join(JS, "pivot-dnd.js"), "utf8"), ctx, { filename: "pivot-dnd.js" });
const D = ctx.PivotDnd;
let bad = 0, n = 0;
const names = (L) => L && ({ rows: L.rows.map((x) => x.column), cols: L.cols.map((x) => x.column), vals: L.vals.map((x) => x.column || x.agg) });
const eq = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const check = (name, ok, got) => { n++; console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${JSON.stringify(got)}`}`); if (!ok) bad++; };
const base = () => JSON.parse(JSON.stringify(T.base));
const listsOf = (c) => (c.lists ? JSON.parse(JSON.stringify(c.lists)) : base());

for (const c of T.move) {
  const r = D.move(listsOf(c), c.from, c.to, c.max || T.max_default);
  const ok = eq(names(r.lists), c.want) && (c.msg ? r.msg.includes(c.msg) : !r.msg);
  check(c.name, ok, [names(r.lists), r.msg]);
}
for (const c of T.remove) check(c.name, eq(names(D.remove(listsOf(c), c.from)), c.want));

// 6. どの動かし方でも、札の数は保たれる（総当たり）
const MAX = T.max_default;
let kept = true;
for (const fr of ["rows", "cols", "vals"]) for (let i = 0; i < base()[fr].length; i++) for (const tr of ["rows", "cols", "vals"]) for (let k = 0; k <= base()[tr].length; k++) {
  const x = D.move(base(), { role: fr, i }, { role: tr, index: k }, MAX);
  if (!x.lists) continue;
  const all = [...x.lists.rows, ...x.lists.cols, ...x.lists.vals].map((y) => y.column || y.agg);
  if (all.length !== 6 || new Set(all).size !== 6 || x.lists.rows.length > 3 || x.lists.cols.length > 3) { kept = false; console.log("  崩れた:", fr, i, tr, k, JSON.stringify(names(x.lists))); }
}
check("6 総当たりで札が増えも減りもせず、上限を超えない", kept);
console.log(bad ? `NG ${n} 件中 ${bad} 件が違う` : `OK（${n} 件）`);
process.exit(bad ? 1 : 0);
