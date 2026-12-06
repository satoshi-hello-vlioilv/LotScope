// 評価関数（開発用。版 3.146.0）: 委譲の表（shared.js の TPA.delegate）が、前の if の鎖と同じ受け手を選び、表に届かない行が無いか。
// 採点「画面の JS の長い関数」program/tools/ui-proposals/2026-12-jsfn.json の案 B・first_fixes 2・3。評価関数（ui-all）は札の分かれの 2 割ほどしか
// 通らないので、受け手を選ぶ所を画面なしで突き合わせる。node で流す（tests/test_screen_parts.py からも）。
//
// 1. 突き合わせ（表ごと）: 事例の表 tests/fixtures/delegate_cases.json の old（表にする前の if の鎖の条件の字。作るときに --extract で取った）から
//    作り物の要素を作り、前の鎖の最初に当たる条件と、今の表の最初に当たる行が同じか（expect: 前の i 番目の条件 → 今の行の鍵）を見る。
//    要素は、条件に出る札・選び方ごとに「値あり」「値が空」の 2 つ、2 つの札を持つ要素の全部の組（同じ要素に 2 つの札が付くときの並び）、
//    事例の表の extra（名前で決まる条件など）。
//    前と今の選び方は本物の表（delegate.table の pick と run）で取る。run が受け手に要素と知らせ（e）をそのまま渡すかも見る。
//    expect の 1 つが並び（[鍵, 鍵]）のときは、前の 1 つの条件を今の表で 2 行に分けた所（どちらかへ行けばよい。並びは extra の want で決める）。
//    受け手の体: 事例の表の body は、前の鎖の then の体（最後の return; を外す）のトークンの指紋（6e2f13e で凍らせた）。今の表の行の受け手の体
//    （引数の名を前の要素の名と e にそろえる）と行ごとに比べる。わざと体を替えた所は changed に理由を書いて外す
// 2. 表の門（今の表だけで）: 行の鍵が重ならない・札と選び方の行は、その札だけを持つ要素で自分が選ばれる（前の行に食われて届かない行が無い）・
//    val（札が空でない）の行は、値の空の要素では選ばれない
//   node program/tools/delegate-check.mjs                    突き合わせと門。終了コード 0 で「delegate の確かめ: OK」
//   node program/tools/delegate-check.mjs --extract 道 関数   その関数の addEventListener の click・change の if の鎖の条件の字（JSON）を出す
//   node program/tools/delegate-check.mjs --write            事例の表の expect を、今の表の行の鍵で書き直す（前の鎖と行が同じ数・同じ並びのときだけ）
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";
import { createHash } from "node:crypto";
import { parse } from "./js-scope.mjs";
import * as acorn from "./vendor/acorn/acorn.mjs";

const PROGRAM = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
// TPA_DELEGATE_JS: 画面の JS のフォルダの代わり（試験の変異が、表を壊した写しで流す）
const JS = process.env.TPA_DELEGATE_JS || path.join(PROGRAM, "app", "static", "js");
const FIXTURE = path.join(PROGRAM, "tests", "fixtures", "delegate_cases.json");

const walk = (n, f) => {
  if (!n || typeof n.type !== "string") return;
  f(n);
  for (const k of Object.keys(n)) {
    if (k === "loc") continue;
    const v = n[k];
    if (v && typeof v === "object") for (const c of Array.isArray(v) ? v : [v]) if (c && typeof c.type === "string") walk(c, f);
  }
};

/** shared.js の const delegate = (…)() の右辺を、画面なしで組む（部品は外の名を使わない） */
export function loadDelegate(code = fs.readFileSync(path.join(JS, "shared.js"), "utf8")) {
  let init = null;
  walk(parse(code), (n) => { if (n.type === "VariableDeclarator" && n.id.name === "delegate") init = n.init; });
  if (!init) throw new Error("shared.js に const delegate が見つかりません");
  return vm.runInNewContext(`(${code.slice(init.start, init.end)})`);
}

/** 字のトークンの並び（空白・注を除く。ren: 名の読み替え） */
const toks = (code, ren = {}) => {
  const out = [];
  for (const t of acorn.tokenizer(code, { ecmaVersion: "latest" })) {
    let v = t.value !== undefined ? String(t.value) : t.type.label;
    if (t.type.label === "name" && ren[v]) v = ren[v];
    out.push(t.type.label === "template" ? "`" + v : v);
  }
  return out.join(" ");
};
const fp = (s) => createHash("sha256").update(s).digest("hex").slice(0, 16);

/** 条件の鍵（表の行の名。同じ条件は同じ字） */
export const keyOf = (c) => (c.any ? `any(${c.any.map(keyOf).join(" | ")})` : c.has != null ? `has:${c.has}` : c.val != null ? `val:${c.val}`
  : c.is != null ? `is:${c.is}` : `when:${String(c.when).replace(/\s+/g, " ")}`);

/** ファイルの const 名 = X.table([[条件, 受け手], …]) を読む → {名: [{cond, key, line, body(el)}]}（条件は delegate の部品で組む。
    body(el): 受け手の体のトークンの指紋。1 つ目の引数を el・2 つ目を e と読み替える） */
export function readTables(code, D) {
  const out = {};
  walk(parse(code), (n) => {
    if (n.type !== "VariableDeclarator" || n.init?.type !== "CallExpression") return;
    const c = n.init.callee;
    if (c.type !== "MemberExpression" || c.property.name !== "table" || c.object.type !== "Identifier" || n.init.arguments[0]?.type !== "ArrayExpression") return;
    const ns = c.object.name;
    out[n.id.name] = n.init.arguments[0].elements.map((row) => {
      const src = code.slice(row.elements[0].start, row.elements[0].end);
      const cond = vm.runInNewContext(src, { [ns]: D });
      const h = row.elements[1], ps = (h.params || []).map((x) => x.name);
      const stmts = h.body?.type === "BlockStatement" ? h.body.body.map((x) => code.slice(x.start, x.end)) : h.body ? [`${code.slice(h.body.start, h.body.end)};`] : [];
      const body = (el) => fp(stmts.map((x) => toks(x, { ...(ps[0] ? { [ps[0]]: el } : {}), ...(ps[1] ? { [ps[1]]: "e" } : {}) })).join(" "));
      return { cond, key: keyOf(cond), line: row.loc.start.line, body };
    });
  });
  return out;
}

const kebab = (k) => k.replace(/[A-Z]/g, (ch) => `-${ch.toLowerCase()}`);
const ALT = /^\s*\[([\w-]+)\]\s*$/;
/** 選び方（[data-a],[data-b] の形だけ）→ 札の名の並び */
const attrsOfSel = (sel) => sel.split(",").map((s) => { const m = ALT.exec(s); if (!m) throw new Error(`読めない選び方: ${sel}`); return m[1]; });

/** 作り物の要素（札の名 → 値・name） */
export function fake(attrs, name = "") {
  const m = new Map(Object.entries(attrs));
  const dataset = new Proxy({}, { get: (_, k) => (typeof k === "string" ? m.get(`data-${kebab(k)}`) : undefined) });
  return { dataset, name, hasAttribute: (a) => m.has(a), matches: (sel) => attrsOfSel(sel).some((a) => m.has(a)), toString: () => JSON.stringify({ ...attrs, ...(name ? { name } : {}) }) };
}

/** 条件の字（前の鎖）に出る札の名 */
function attrsOfSrc(src) {
  const out = new Set();
  for (const m of src.matchAll(/\.dataset\.(\w+)/g)) out.add(`data-${kebab(m[1])}`);
  for (const m of src.matchAll(/hasAttribute\("([^"]+)"\)/g)) out.add(m[1]);
  for (const m of src.matchAll(/matches\("([^"]+)"\)/g)) attrsOfSel(m[1]).forEach((a) => out.add(a));
  return [...out];
}
/** 表の条件に出る札の名 */
const attrsOfCond = (c) => (c.any ? c.any.flatMap(attrsOfCond) : c.has != null ? [`data-${kebab(c.has)}`] : c.val != null ? [`data-${kebab(c.val)}`]
  : c.is != null ? attrsOfSel(c.is) : []);

/** 関数の addEventListener("click" | "change", (e) => {…}) の if の鎖の条件の字（要素の名で始まらない門番の if は外す。途中の if が return で終わるかも見る） */
export function extract(code, fnName) {
  let fn = null;
  walk(parse(code), (n) => { if (n.type === "FunctionDeclaration" && n.id?.name === fnName) fn = n; });
  if (!fn) throw new Error(`関数 ${fnName} が見つかりません`);
  const out = {};
  walk(fn, (n) => {
    if (n.type !== "CallExpression" || n.callee.property?.name !== "addEventListener") return;
    const kind = n.arguments[0]?.value, body = n.arguments[1]?.body?.body;
    if (!["click", "change"].includes(kind) || !body) return;
    const el = body[0].declarations[0].id.name;   // const b = … ・const x = …
    const ifs = body.filter((s) => s.type === "IfStatement" && new RegExp(`\\b${el}\\.`).test(code.slice(s.test.start, s.test.end)));
    ifs.forEach((s, i) => {
      const c = s.consequent, last = c.type === "BlockStatement" ? c.body[c.body.length - 1] : c;
      if (i < ifs.length - 1 && last?.type !== "ReturnStatement") throw new Error(`${kind} の ${s.loc.start.line} 行目の if が return で終わらない（鎖の途中で次へ落ちる）`);
    });
    const bodyOf = (s) => {
      let st = s.consequent.type === "BlockStatement" ? s.consequent.body : [s.consequent];
      if (st.length && st[st.length - 1].type === "ReturnStatement" && !st[st.length - 1].argument) st = st.slice(0, -1);
      return fp(st.map((x) => toks(code.slice(x.start, x.end))).join(" "));
    };
    out[kind] = { el, old: ifs.map((s) => code.slice(s.test.start, s.test.end)), body: ifs.map(bodyOf) };
  });
  return out;
}

/** 前の鎖の条件の字 → 要素を受ける関数 */
const compile = (el, src) => new Function(el, `return !!(${src});`);

/** 1 つの表の突き合わせ → 食い違いの言葉の並び（選ぶ受け手・run の渡し方・受け手の体） */
export function parity(rows, spec) {
  const old = spec.old.map((src) => compile(spec.el, src));
  const atoms = [...new Set(spec.old.flatMap(attrsOfSrc))];
  const els = [];
  for (const a of atoms) els.push(fake({ [a]: "1" }), fake({ [a]: "" }));
  for (let i = 0; i < atoms.length; i++) for (let j = i + 1; j < atoms.length; j++) els.push(fake({ [atoms[i]]: "1", [atoms[j]]: "1" }));
  const pinned = new Map();
  for (const x of spec.extra || []) { const el = fake(x.attrs || {}, x.name || ""); els.push(el); if (x.want) pinned.set(el, x.want); }
  const D = loadDelegate();
  // 本物の表で選ぶ（受け手は、呼ばれた行と渡された物を覚えるだけの作り物）
  const calls = [];
  const T = D.table(rows.map((r) => [r.cond, (el, ...a) => { calls.push({ key: r.key, el, a }); }]));
  const keyAt = (picked) => (picked ? rows[T.rows.indexOf(picked)].key : null);
  const bad = [];
  for (const el of els) {
    const i = old.findIndex((f) => f(el));
    const want = pinned.get(el) ?? (i < 0 ? null : spec.expect[i]);
    const got = keyAt(T.pick(el));
    const ok = Array.isArray(want) ? want.includes(got) : want === got;
    if (!ok) bad.push(`${el}: 前は ${i < 0 ? "どれにも当たらない" : `${i} 番目（${spec.old[i]}）→ ${want}`}・今は ${got}`);
    calls.length = 0;
    const ran = T.run(el, "知らせ");
    const c = calls[0];
    if (ran !== (got != null) || (got != null && (calls.length !== 1 || c.key !== got || c.el !== el || c.a.length !== 1 || c.a[0] !== "知らせ")))
      bad.push(`${el}: run が選んだ受け手に要素と知らせをそのまま渡さない（run → ${ran}・呼ばれた ${JSON.stringify(calls.map((x) => [x.key, x.a]))}）`);
  }
  // 受け手の体（前の鎖の then の体と、同じ受け手を選ぶ今の行の体）
  (spec.body || []).forEach((want, i) => {
    if (spec.changed && spec.changed[i] != null) return;
    const keys = Array.isArray(spec.expect[i]) ? spec.expect[i] : [spec.expect[i]];
    for (const k of keys) {
      const r = rows.find((x) => x.key === k);
      if (r && r.body(spec.el) !== want) bad.push(`${i} 番目（${spec.old[i]}）の受け手の体が前の鎖の体と違う（${r.line} 行目の ${k}）`);
    }
  });
  if (!(spec.body || []).length) bad.push("事例の表に受け手の体（body）がありません");
  return { bad, elements: els.length };
}

/** 表の門 → 食い違いの言葉の並び */
export function gate(name, rows, D = loadDelegate()) {
  const bad = [];
  const seen = new Map();
  rows.forEach((r, i) => {
    if (seen.has(r.key)) bad.push(`${name}: ${r.line} 行目の行は ${seen.get(r.key)} 行目と同じ条件（${r.key}。届かない）`);
    seen.set(r.key, r.line);
    for (const a of attrsOfCond(r.cond)) {
      const el = fake({ [a]: "1" });
      const got = rows.findIndex((x) => D.hit(x.cond, el));
      if (got !== i) bad.push(`${name}: ${r.line} 行目の行（${r.key}）は、札 ${a} だけの要素で ${got < 0 ? "選ばれない" : `${rows[got].line} 行目に食われる`}`);
    }
    if (r.cond.val != null && D.hit(r.cond, fake({ [`data-${kebab(r.cond.val)}`]: "" }))) bad.push(`${name}: ${r.line} 行目の val の行が、値の空の要素で選ばれる`);
  });
  return bad;
}

function main(argv) {
  if (argv[0] === "--extract") {
    process.stdout.write(`${JSON.stringify(extract(fs.readFileSync(argv[1], "utf8"), argv[2]), null, 1)}\n`);
    return 0;
  }
  const fx = JSON.parse(fs.readFileSync(FIXTURE, "utf8"));
  const D = loadDelegate();
  const bad = [];
  let n = 0;
  for (const [file, tables] of Object.entries(fx.files)) {
    const now = readTables(fs.readFileSync(path.join(JS, file), "utf8"), D);
    for (const [name, spec] of Object.entries(tables)) {
      const rows = now[name];
      if (!rows) { bad.push(`${file}: 表 ${name} が見つかりません`); continue; }
      if (argv[0] === "--write") {
        if (rows.length !== spec.old.length) { bad.push(`${file} ${name}: 前の鎖 ${spec.old.length}・今の表 ${rows.length}（同じ数のときだけ書く）`); continue; }
        spec.expect = rows.map((r) => r.key);
      }
      const p = parity(rows, spec);
      n += p.elements;
      bad.push(...p.bad.map((x) => `${file} ${name}: ${x}`), ...gate(`${file} ${name}`, rows, D));
    }
    for (const [name, rows] of Object.entries(now)) if (!tables[name]) bad.push(...gate(`${file} ${name}`, rows, D));
  }
  if (argv[0] === "--write" && !bad.length) fs.writeFileSync(FIXTURE, `${JSON.stringify(fx, null, 1)}\n`);
  for (const x of bad.slice(0, 40)) console.error(x);
  console.log(bad.length ? `delegate の確かめ: ${bad.length} 件ちがう` : `delegate の確かめ: OK（要素 ${n}）`);
  return bad.length ? 1 : 0;
}

if (process.argv[1]?.endsWith("delegate-check.mjs")) process.exitCode = main(process.argv.slice(2));
