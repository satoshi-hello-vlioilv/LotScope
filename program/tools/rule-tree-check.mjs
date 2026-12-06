// 評価関数（開発用。版 3.146.0）: ルール・この列の作り方の窓の条件の木の字（lotlist-rules.js の rowHtml ほか）が、かっこ・つなぎ・届かない行を正しく描くか。
// 採点「画面の JS の長い関数」program/tools/ui-proposals/2026-12-jsfn.json の makeEditor（理由つきの例外）。条件の木を描く所だけを、
// 窓の状態を持たない部品（いまの見え方 v を引数で受ける）として LotListRules._tree へ出した。評価関数（ui-all）の撮る状態が通らない所
// （かっこの入れ子の上限・または で始まる かっこ・届かない行・元の値の無い列）を、ここで事例として先に固める。node で流す（tests/test_screen_parts.py からも）。
//   node program/tools/rule-tree-check.mjs     終了コード 0 で「rule-tree の確かめ: OK」
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const JS = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../app/static/js");
// lotlist-rules.js は窓（ブラウザ）の部品なので、使わない口（DOM・置き場・保存していない変更の見張り）は空の物で代える
const store = {};
const ctx = { console };
ctx.window = ctx; ctx.WL = {};
ctx.TPA = {
  $: () => null, $$: () => [], esc: (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;"),
  local: { get: (k, d) => (k in store ? JSON.parse(store[k]) : d), set: (k, v) => { store[k] = JSON.stringify(v); } },
  clone: (x) => JSON.parse(JSON.stringify(x)),
  unsaved: { watch() {}, leave: async () => true },
};
vm.createContext(ctx);
for (const f of ["list-formula.js", "lotlist-rules.js"]) vm.runInContext(fs.readFileSync(path.join(JS, f), "utf8"), ctx, { filename: f });
const T = ctx.LotListRules._tree;

const val = (value) => ({ kind: "value", value });
const cond = (value, join = "and", op = "eq") => ({ join, left: { kind: "self" }, op, right: val(value) });
const group = (items, join = "and") => ({ join, items });
const view = (over = {}) => ({ fx: false, hasSelf: true, columns: ["区分", "重量"], labelOf: (c) => (c === "重量" ? "重量(kg)" : c), selfColumn: "区分", draft: [], hits: [], ...over });
const count = (s, part) => s.split(part).length - 1;

const cases = [];
const check = (name, ok, got) => cases.push({ name, ok: !!ok, got });

// 1. 1 行の 2 つの条件（かつ）: 先頭は「もし」・2 つ目は「かつ」のつなぎ・読み方は 1 行・出す値の案内は「元の値のまま」
{
  const row = { conditions: [cond("A"), cond("B")], text: "x", color: "ok" };
  const v = view({ draft: [row] });
  const h = T.rowHtml(v, row, 0);
  check("先頭は もし", count(h, '<span class="lr-conj">もし</span>') === 1, h);
  check("2 つ目は かつ を選んだつなぎ", h.includes('<option value="and" selected>かつ</option>') && !h.includes("lr-join is-or"), h);
  check("読み方の行がある", h.includes('class="lr-read" data-row="0"'), h);
  check("元の値のある列の案内", h.includes('placeholder="元の値のまま（=で始めると式）"'), h);
  check("1 行だけなら ▲ も ▼ も押せない", h.includes('title="1つ上へ" disabled') && h.includes('title="1つ下へ" disabled'), h);
  check("色の選び肢（ルールの窓だけ）", h.includes('<option value="ok" selected>● 良い</option>'), h);
}
// 2. または で始まる かっこ（2 つ目の項）: かっこの枠に is-or・中の先頭は空きのつなぎ・かっこの中の または の条件にも is-or
{
  const row = { conditions: [cond("A"), group([cond("B"), cond("C", "or")], "or")], text: "" };
  const h = T.rowHtml(view({ draft: [row] }), row, 0);
  check("または の かっこの枠", h.includes('<div class="lr-group depth-0 is-or" data-path="0.1">'), h);
  check("かっこの中の先頭は空きのつなぎ", h.includes('lr-conj-first'), h);
  check("かっこの中の または の条件", h.includes('<div class="lr-cond is-or">'), h);
  check("かっこの開きと閉じ", count(h, 'class="lr-paren"') === 2, h);
  check("かっこの中の条件の場所", h.includes('data-path="0.1.1"'), h);
  // 先頭のかっこは、つなぎが または でも「もし」で始まり、または の印を付けない（前が無い）
  const first = { conditions: [group([cond("E")], "or")], text: "" };
  const hf = T.rowHtml(view({ draft: [first] }), first, 0);
  check("先頭のかっこは または の印なし", hf.includes('<div class="lr-group depth-0" data-path="0.0">') && hf.includes('<span class="lr-conj">もし</span>'), hf);
}
// 3. かっこの入れ子の上限（PAREN_MAX＝3 段）: 3 段目の中には「＋ かっこ」と「（ ）」が無い
{
  const deep = group([group([group([cond("D")])])]);
  const row = { conditions: [cond("A"), deep], text: "" };
  const h = T.rowHtml(view({ draft: [row] }), row, 0);
  check("3 段のかっこを描く", h.includes("depth-0") && h.includes("depth-1") && h.includes("depth-2") && !h.includes("depth-3"), h);
  // 「＋ かっこ」: 行の足し口（深さ 0）・1 段目の足し口（深さ 1）・2 段目の足し口（深さ 2）にあり、3 段目の足し口（深さ 3）には無い
  check("＋ かっこ は 3 段まで", count(h, "is-paren") === 3, count(h, "is-paren"));
  // 条件の（ ）: 行の直下の A（深さ 0）にはあり、3 段目の中の D（深さ 3）には無い
  check("（ ）は 3 段目の中の条件に無い", count(h, 'class="lr-wrap"') === 1, count(h, 'class="lr-wrap"'));
}
// 4. 届かない行（「どれにも当てはまらないとき」の下）と当たった数の知らせ
{
  const draft = [{ conditions: [cond("A")], text: "" }, { conditions: [], text: "" }, { conditions: [cond("B")], text: "" }];
  const v = view({ draft, hits: [3, 0, undefined] });
  const s0 = T.hitStat(v, 0), s1 = T.hitStat(v, 1), s2 = T.hitStat(v, 2);
  check("当たった数", !s0.dead && s0.note === "試したデータのうち 3件がこの行になりました", s0);
  check("当たらなかった行", !s1.dead && s1.note.startsWith("試したデータでは1件も"), s1);
  check("既定の行の下は届かない", s2.dead && s2.note.includes("決して来ません"), s2);
  const h1 = T.rowHtml(v, draft[1], 1), h2 = T.rowHtml(v, draft[2], 2);
  check("既定の行は「どれにも当てはまらないとき」で読み方が無い", h1.includes("lr-row-default") && h1.includes("lr-cond-any") && !h1.includes('class="lr-read"'), h1);
  check("届かない行の印と知らせ", h2.includes("lr-row-dead") && h2.includes('lr-row-stat is-dead'), h2);
  check("最後の行の ▼ は押せない", h2.includes('title="1つ下へ" disabled') && !h2.includes('title="1つ上へ" disabled'), h2);
}
// 5. 元の値の無い列（作った列の作り方）: 左の種類に「この列」が無く、他の列が既定・案内は空欄・色の選び肢が無い
{
  const row = { conditions: [{ join: "and", left: { kind: "column", column: "重量" }, op: "gt", right: val("10") }], text: "" };
  const v = view({ fx: true, hasSelf: false, draft: [row] });
  const h = T.rowHtml(v, row, 0);
  check("この列の選び肢が無い", !h.includes('value="self"'), h);
  check("他の列の表示名", h.includes('<option value="重量" selected>重量(kg)</option>'), h);
  check("出す値の案内は空欄", h.includes("→ 値") && h.includes('placeholder="空欄（=で始めると式。例: =[重量] / [板幅]）"'), h);
  check("色の選び肢が無い", !h.includes("lr-color"), h);
  const blank = T.operandParts(v, null, "left", "0.0");
  check("左の既定は他の列", blank.kind === "column", blank.kind);
}
// 6. 式の条件（左が式で op が formula）: 比べ方の選び肢と右の欄を出さない・式の確かめの字
{
  const ok = { join: "and", left: { kind: "calc", expr: "1 > 0" }, op: "formula" };
  const bad = { join: "and", left: { kind: "calc", expr: "" }, op: "formula" };
  const hOk = T.condHtml(view(), ok, "0.0", 0, true), hBad = T.condHtml(view(), bad, "0.1", 1, true);
  check("式の条件は比べ方を出さない", hOk.includes("lr-cond is-fx") && !hOk.includes("lr-op"), hOk);
  check("使える式の字", hOk.includes("使える式です（真なら当てはまる）") && !hOk.includes("lr-expr-why is-ng"), hOk);
  check("空の式は入れてくださいの字", hBad.includes("lr-expr-why is-ng") && hBad.includes("式を入れてください"), hBad);
  const between = T.condHtml(view(), { join: "and", left: { kind: "self" }, op: "between", right: val("1"), right2: val("9") }, "0.2", 2, true);
  check("範囲は右が 2 つ", count(between, 'class="lr-val"') === 2 && between.includes('data-side="right2"'), between);
  const empty = T.condHtml(view(), { join: "and", left: { kind: "self" }, op: "empty" }, "0.3", 3, true);
  check("空かどうかは右が無い", empty.includes('<span class="lr-right"></span>'), empty);
}
// 7. 字の中の < > " は逃がす（値・列の名）
{
  const row = { conditions: [cond('<b>"x"</b>')], text: "<i>" };
  const h = T.rowHtml(view({ draft: [row] }), row, 0);
  check("値の字を逃がす", h.includes('value="&lt;b&gt;&quot;x&quot;&lt;/b&gt;"') && !h.includes("<b>\"x\""), h);
}

const bad = cases.filter((c) => !c.ok);
for (const c of bad) console.error(`ちがう: ${c.name}\n  ${typeof c.got === "string" ? c.got.replace(/\s+/g, " ").slice(0, 400) : JSON.stringify(c.got)}`);
if (cases.length < 30) { console.log(`rule-tree の確かめ: 事例が少なすぎる（${cases.length}）`); process.exit(1); }
console.log(bad.length ? `rule-tree の確かめ: ${bad.length} 件ちがう` : `rule-tree の確かめ: OK（${cases.length} 件）`);
process.exit(bad.length ? 1 : 0);
