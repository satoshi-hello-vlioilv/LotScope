/* 画面の JS の長い関数を構文で数える道具（版 3.146.0。採点「画面の JS の長い関数」（program/docs/SCORING_RECORDS.md の行）の
   案 E・first_fixes 6）。作りの評価関数 code-metrics.py の long_fn_js が呼ぶ。構文は js-scope.mjs の parse（写した acorn）。

   数える物: 関数（宣言・式・矢印・メソッド・class の欄・呼び返しの無名の関数）の始まりの行から終わりの行までが long 行以上の物。
   入れ子も 1 本ずつ数える（長い関数の中の長い呼び返しは 2 本）。
   外す物（ファイルを包む関数。中の関数は数える）: どの関数の中でもない所で
   - すぐ呼ぶ関数   (function () {…})()・(() => {…})()
   - .call・.apply で呼ぶ関数   (function () {…}).call(this)
   - window に置く関数   window.X = (M) => {…}・window.X = function () {…}（globalThis・self も。
     共通の部品の置き場 TPA.X = (M) => {…} も同じ〈版 3.183.0〉。window.X = (() => {…})() は上の形）
   のどれかの形で、ファイルの行の 8 割以上を占める物（WRAP_SHARE）。8 割に届かない包みの形は、包みの表 WRAP_FILES に理由つきで載せた
   ファイルの物だけを外す（版 3.146.0 の作った後の採点の小さな割れ: 前は形だけで見たので、ほかの文と並ぶ 150 行のすぐ呼ぶ関数・
   window に置く関数を数えなかった）
   前の数え方（行の頭の字と中括弧の数え）は、行をまたぐテンプレートの字の中の中括弧で数え違え、無名の呼び返しとメソッドを見なかった。

   名: 宣言の名・変数の名・鍵の名・代入の左の字。無名の呼び返しは「呼ぶ物("最初の字の引数")」（例 root.addEventListener("change")）。
   例外の表（理由つき）は code-metrics.py の JS_LONG_EXCEPT が「道#名」で持つ。

   使い方:
     node program/tools/js-fn-metrics.mjs ファイル…            長い関数の一覧（人が読む形）
     node program/tools/js-fn-metrics.mjs --stdin             標準入力の {"long": 行, "files": {道: 字}} → {道: [{name, line, lines}]}（JSON）
   事例の表は program/tests/fixtures/js_fn_cases.json（tests/test_code_metrics.py が流す） */
import fs from "node:fs";
import { parse, isModule } from "./js-scope.mjs";

export const LONG = 150;
const FN = new Set(["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"]);
const GLOBAL = new Set(["window", "globalThis", "self", "TPA"]);

/** 包みと見る、ファイルの行の割合 */
const WRAP_SHARE = 0.8;
/** 8 割に届かない包みの形を外すファイル（道 → 理由） */
export const WRAP_FILES = {
  "program/app/static/js/lotlist-formats.js": "共有の書式（LotListFormats）と保存した見方（LotListViews）の 2 つの部品を、1 つのファイルに 2 つの包み（186・361 行）で"
    + "並べて置く。どちらもその部品の全部を包む物で、中の関数は 1 本ずつ数える",
};

const onGlobal = (m) => m?.type === "MemberExpression" && m.object.type === "Identifier" && GLOBAL.has(m.object.name);

/** ファイルを包む関数か（どの関数の中でもない所で、すぐ呼ぶ・.call/.apply で呼ぶ・window に置く） */
function isWrapper(n, parent, grand) {
  if (parent?.type === "CallExpression" && parent.callee === n) return true;
  if (parent?.type === "MemberExpression" && parent.object === n && !parent.computed && ["call", "apply"].includes(parent.property.name)
    && grand?.type === "CallExpression" && grand.callee === parent) return true;
  return parent?.type === "AssignmentExpression" && parent.right === n && onGlobal(parent.left);
}

function nameOf(n, parent, code) {
  const src = (x) => code.slice(x.start, x.end);
  const key = (k) => (k.type === "Identifier" || k.type === "PrivateIdentifier" ? k.name : k.type === "Literal" ? String(k.value) : `[${src(k)}]`);
  if (n.id) return n.id.name;
  if (parent?.type === "MemberExpression" && parent.object === n) return "(すぐ呼ぶ関数)";   // (function () {…}).call(this)
  switch (parent?.type) {
    case "VariableDeclarator": return parent.id.type === "Identifier" ? parent.id.name : src(parent.id);
    case "Property": case "MethodDefinition": case "PropertyDefinition": return key(parent.key);
    case "AssignmentExpression": return src(parent.left);
    case "CallExpression": case "NewExpression": {
      if (parent.callee === n) return "(すぐ呼ぶ関数)";
      const first = parent.arguments[0];
      const arg = first?.type === "Literal" && typeof first.value === "string" ? JSON.stringify(first.value) : "…";
      return `${src(parent.callee)}(${arg})`;
    }
    default: return "(無名)";
  }
}

/** 1 つのファイルの全部の関数 [{name, line, lines, start, end, wrapper, block, bodyStart, bodyFirst}]（出る順。wrapper: ファイルを包む関数。
    block・bodyStart・bodyFirst: 本体が { } か・本体の始め・本体の最初の文の始め。js-coverage.mjs が使う） */
export function allFunctions(code, rel = "") {
  const ast = parse(code, isModule(code) ? "module" : "script");
  const out = [];
  const total = code.split("\n").length;
  const wraps = (n) => Object.hasOwn(WRAP_FILES, rel) || n.loc.end.line - n.loc.start.line + 1 >= WRAP_SHARE * total;
  const walk = (n, parent, grand, depth) => {
    let d = depth;
    if (FN.has(n.type)) {
      const block = n.body.type === "BlockStatement";
      out.push({ name: nameOf(n, parent, code), line: n.loc.start.line, lines: n.loc.end.line - n.loc.start.line + 1, start: n.start, end: n.end,
        wrapper: depth === 0 && isWrapper(n, parent, grand) && wraps(n), block, bodyStart: n.body.start, bodyFirst: block ? n.body.body[0]?.start ?? null : null });
      d = depth + 1;
    }
    for (const k of Object.keys(n)) {
      if (k === "loc") continue;
      const v = n[k];
      if (!v || typeof v !== "object") continue;
      for (const c of Array.isArray(v) ? v : [v]) if (c && typeof c.type === "string") walk(c, n, parent, d);
    }
  };
  walk(ast, null, null, 0);
  return out;
}

/** 1 つのファイルの long 行以上の関数 [{name, line, lines}]（包む関数は外す） */
export const longFunctions = (code, long = LONG, rel = "") =>
  allFunctions(code, rel).filter((f) => !f.wrapper && f.lines >= long).map(({ name, line, lines }) => ({ name, line, lines }));

function main(argv) {
  if (argv[0] === "--stdin") {
    const { long = LONG, files } = JSON.parse(fs.readFileSync(0, "utf8"));
    const res = {};
    for (const [p, code] of Object.entries(files)) {
      try { res[p] = longFunctions(code, long, p); } catch (e) { res[p] = { error: String(e.message || e) }; }
    }
    process.stdout.write(JSON.stringify(res));
    return 0;
  }
  if (!argv.length) { console.error("使い方: node program/tools/js-fn-metrics.mjs ファイル… | --stdin"); return 2; }
  for (const f of argv) for (const x of longFunctions(fs.readFileSync(f, "utf8"), LONG, f.split("\\").join("/").replace(/^.*?(?=program\/app\/)/, ""))) console.log(`${f}:${x.line} ${x.name} ${x.lines} 行`);
  return 0;
}

if (process.argv[1]?.endsWith("js-fn-metrics.mjs")) process.exitCode = main(process.argv.slice(2));
