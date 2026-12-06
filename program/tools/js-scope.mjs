/* 1 つのスクリプト（か ES モジュール）のスコープを解く部品（版 3.145.0。採点「画面の JS の作り」program/tools/ui-proposals/2026-12-js.json の
   案 G・first_fixes 2）。名と読み込み順の門 js-names.mjs が使う。構文は写した acorn（program/tools/vendor/acorn。8.18.0）で読む。

   出す物:
   - top     … 頭の宣言（名 → var・let・const・function・class・import）。クラシックのスクリプトでは、これが共有の大域に入る
   - free    … ファイルの中に宣言の無い名の参照 { name, line, start, end, late, typeof, write }（start・end は字の位置）
                late: 関数の中（すぐ呼ぶ関数〈IIFE〉の本体は読み込み時と見る）。typeof: typeof の後ろ（無くても落ちない）。write: 代入の左
   - chains  … 名から始まる静的なメンバーの鎖（window.TPA.app.showScreen → base window・path [TPA, app, showScreen]）
                { base, path, line, late, write, call, alias }。base が window の別名（UMD の root など）なら alias "window"。
                base が宣言された名で別名でもないときは出さない（局所の物の属性）
   決まり（巻き上げ・TDZ・分割代入・class・catch・名前付き関数式・既定の引数・for の let・switch の let・ラベル・private・static ブロック）の
   事例は program/tests/fixtures/js_scope_cases.json（tests/test_js_names.py が流す）。答えは eslint の no-undef と、画面の JS 46・道具の .mjs 96 で同じだった
   （作るときに一度だけ手元の eslint 10.1.0 と突き合わせた。eslint はリポジトリに置かない）。

   取りこぼす種類（静的に見えない。門は止めない）: window[名] の計算した名・字の中の名（innerHTML・字で渡す page.evaluate）・with・eval。 */
import * as acorn from "./vendor/acorn/acorn.mjs";

const isFn = (n) => n.type === "FunctionDeclaration" || n.type === "FunctionExpression" || n.type === "ArrowFunctionExpression";
const isClass = (n) => n.type === "ClassDeclaration" || n.type === "ClassExpression";

function patNames(p, out) {
  if (!p) return out;
  switch (p.type) {
    case "Identifier": out.push(p.name); break;
    case "ObjectPattern": p.properties.forEach((q) => patNames(q.type === "RestElement" ? q.argument : q.value, out)); break;
    case "ArrayPattern": p.elements.forEach((q) => patNames(q, out)); break;
    case "RestElement": patNames(p.argument, out); break;
    case "AssignmentPattern": patNames(p.left, out); break;
  }
  return out;
}

/** 関数の本体の var（入れ子の関数・クラスには入らない） */
function hoistVars(node, out) {
  if (!node || typeof node.type !== "string") return out;
  if (node.type === "VariableDeclaration" && node.kind === "var") node.declarations.forEach((d) => patNames(d.id, out));
  for (const k of Object.keys(node)) {
    const v = node[k];
    if (k === "loc" || !v || typeof v !== "object") continue;
    for (const c of Array.isArray(v) ? v : [v]) if (c && typeof c.type === "string" && !isFn(c) && !isClass(c)) hoistVars(c, out);
  }
  return out;
}

/** 文の並びの直下の let・const・class・function（ブロックの段に入る名） */
function lexical(stmts, out) {
  for (const s of stmts) {
    const d = s.type === "ExportNamedDeclaration" || s.type === "ExportDefaultDeclaration" ? s.declaration : s;
    if (!d) continue;
    if (d.type === "VariableDeclaration" && d.kind !== "var") d.declarations.forEach((x) => patNames(x.id, out));
    if ((d.type === "ClassDeclaration" || d.type === "FunctionDeclaration") && d.id) out.push(d.id.name);
  }
  return out;
}

export function parse(code, sourceType = "script") {
  return acorn.parse(code, { ecmaVersion: "latest", sourceType, locations: true, allowHashBang: true });
}

/** ファイルの字が ES モジュールか（頭に import・export の文） */
export const isModule = (code) => /^(?:import|export)\s/m.test(code);

export function analyse(code, sourceType = isModule(code) ? "module" : "script") {
  const ast = parse(code, sourceType);
  const top = new Map();
  const free = [];
  const chains = [];
  const scopes = [];               // 段ごとの Map: 名 → { alias }
  let depth = 0;
  const lookup = (name) => { for (let i = scopes.length - 1; i >= 0; i--) if (scopes[i].has(name)) return scopes[i].get(name); return null; };
  const push = (names, info = () => ({})) => scopes.push(new Map(names.map((n) => [n, info(n)])));
  const ref = (id, extra = {}) => { if (!lookup(id.name)) free.push({ name: id.name, line: id.loc.start.line, start: id.start, end: id.end, late: depth > 0, ...extra }); };

  /** 静的なメンバーの鎖（a.b.c。計算した鍵で切れる）→ { base 名の Identifier, path } か null */
  const chainOf = (n) => {
    const path = [];
    let x = n;
    while (x.type === "MemberExpression" && !x.computed && x.property.type === "Identifier") { path.unshift(x.property.name); x = x.object; }
    if (x.type === "ChainExpression") return null;
    return x.type === "Identifier" && path.length ? { id: x, path } : null;
  };
  const noteChain = (n0, { write = false, call = false } = {}) => {
    // a.b[k].c のように計算した鍵で終わる・挟まる形は、計算した鍵の前までの静的な鎖（a.b）を読む物と見る
    let n = n0, c = null;
    while (n.type === "MemberExpression" && !(c = chainOf(n))) n = n.object;
    if (n !== n0) { write = false; call = false; }
    if (!c) return;
    const info = lookup(c.id.name);
    if (info && !info.alias) return;
    chains.push({ base: c.id.name, path: c.path, line: n.loc.start.line, late: depth > 0, write, call, alias: info ? info.alias : null });
  };

  const visitPattern = (p) => {     // 宣言の形の中: 既定値・計算した鍵だけが参照
    if (!p) return;
    switch (p.type) {
      case "ObjectPattern": p.properties.forEach((q) => { if (q.type === "RestElement") visitPattern(q.argument); else { if (q.computed) visit(q.key); visitPattern(q.value); } }); break;
      case "ArrayPattern": p.elements.forEach(visitPattern); break;
      case "RestElement": visitPattern(p.argument); break;
      case "AssignmentPattern": visitPattern(p.left); visit(p.right); break;
    }
  };
  const assignTarget = (p) => {      // 代入の左: 名は書く参照
    if (p.type === "Identifier") return ref(p, { write: true });
    if (p.type === "MemberExpression") { noteChain(p, { write: true }); return member(p, true); }
    if (p.type === "ObjectPattern") return p.properties.forEach((q) => { if (q.type === "RestElement") assignTarget(q.argument); else { if (q.computed) visit(q.key); assignTarget(q.value); } });
    if (p.type === "ArrayPattern") return p.elements.forEach((q) => q && assignTarget(q));
    if (p.type === "AssignmentPattern") { assignTarget(p.left); return visit(p.right); }
    if (p.type === "RestElement") return assignTarget(p.argument);
  };
  /** メンバー: 外の鎖の分は noteChain が書いたので、中の a.b は鎖に重ねて書かない */
  function member(n) {
    let x = n;
    while (x.type === "MemberExpression") { if (x.computed) visit(x.property); x = x.object; }
    if (x.type === "Identifier") ref(x); else visit(x);
  }
  /** 関数。iife: すぐ呼ぶ関数の本体は読み込み時（depth を上げない）。aliasOf: 引数の名 → 別名（UMD の root） */
  const fn = (n, { iife = false, aliasOf = {} } = {}) => {
    const own = n.type === "FunctionExpression" && n.id ? [n.id.name] : [];
    if (own.length) push(own);
    const params = [];
    n.params.forEach((p) => patNames(p, params));
    const inner = [...params, ...(n.type === "ArrowFunctionExpression" ? [] : ["arguments"])];
    if (n.body.type === "BlockStatement") { hoistVars(n.body, inner); lexical(n.body.body, inner); }
    push(inner, (name) => ({ alias: Object.hasOwn(aliasOf, name) && params.includes(name) ? aliasOf[name] : null }));
    if (!iife) depth++;
    n.params.forEach(visitPattern);
    if (n.body.type === "BlockStatement") n.body.body.forEach(visit); else visit(n.body);
    if (!iife) depth--;
    scopes.pop();
    if (own.length) scopes.pop();
  };
  const cls = (n) => {
    if (n.superClass) visit(n.superClass);
    push(n.id && n.type === "ClassExpression" ? [n.id.name] : []);
    for (const m of n.body.body) {
      if (m.computed) visit(m.key);
      if (m.type === "StaticBlock") { depth++; push(lexical(m.body, [])); m.body.forEach(visit); scopes.pop(); depth--; continue; }
      if (m.value) { depth++; visit(m.value); depth--; }
    }
    scopes.pop();
  };
  const block = (stmts) => { push(lexical(stmts, [])); stmts.forEach(visit); scopes.pop(); };
  /** 引数の式が window（か window と globalThis の選び）を指すか */
  const isWindowish = (a) => {
    if (!a) return false;
    if (a.type === "Identifier") return (a.name === "window" || a.name === "globalThis" || a.name === "self") && !lookup(a.name);
    if (a.type === "ConditionalExpression") return isWindowish(a.consequent) || isWindowish(a.alternate);
    if (a.type === "LogicalExpression") return isWindowish(a.left) || isWindowish(a.right);
    return false;
  };

  function visit(n) {
    if (!n || typeof n.type !== "string") return;
    switch (n.type) {
      case "Identifier": return ref(n);
      case "FunctionDeclaration": case "FunctionExpression": case "ArrowFunctionExpression": return fn(n);
      case "ClassDeclaration": case "ClassExpression": return cls(n);
      case "BlockStatement": case "StaticBlock": return block(n.body);
      case "SwitchStatement":
        visit(n.discriminant);
        push(lexical(n.cases.flatMap((c) => c.consequent), []));
        n.cases.forEach((c) => { visit(c.test); c.consequent.forEach(visit); });
        scopes.pop();
        return;
      case "ForStatement": case "ForInStatement": case "ForOfStatement": {
        const init = n.type === "ForStatement" ? n.init : n.left;
        push(init && init.type === "VariableDeclaration" && init.kind !== "var" ? init.declarations.flatMap((d) => patNames(d.id, [])) : []);
        if (init && init.type === "VariableDeclaration") init.declarations.forEach((d) => { visitPattern(d.id); visit(d.init); });
        else if (init) { if (n.type === "ForStatement") visit(init); else assignTarget(init); }
        if (n.type === "ForStatement") { visit(n.test); visit(n.update); } else visit(n.right);
        visit(n.body);
        scopes.pop();
        return;
      }
      case "CatchClause": push(n.param ? patNames(n.param, []) : []); if (n.param) visitPattern(n.param); visit(n.body); scopes.pop(); return;
      case "VariableDeclaration": return n.declarations.forEach((d) => { visitPattern(d.id); visit(d.init); });
      case "MemberExpression": noteChain(n); return member(n);
      case "CallExpression": case "NewExpression": {
        const c = n.callee;
        if (n.type === "CallExpression" && (c.type === "FunctionExpression" || c.type === "ArrowFunctionExpression") && depth === 0) {
          n.arguments.forEach(visit);
          const aliasOf = {};
          c.params.forEach((p, i) => { if (p.type === "Identifier" && isWindowish(n.arguments[i])) aliasOf[p.name] = "window"; });
          return fn(c, { iife: true, aliasOf });
        }
        if (c.type === "MemberExpression") { noteChain(c, { call: true }); member(c); } else visit(c);
        return n.arguments.forEach(visit);
      }
      case "Property": if (n.computed) visit(n.key); return visit(n.value);
      case "PropertyDefinition": case "MethodDefinition": if (n.computed) visit(n.key); return visit(n.value);
      case "LabeledStatement": return visit(n.body);
      case "ImportDeclaration": return;
      case "ExportNamedDeclaration": if (n.declaration) return visit(n.declaration); if (!n.source) n.specifiers.forEach((x) => visit(x.local)); return;
      case "ExportDefaultDeclaration": return visit(n.declaration);
      case "BreakStatement": case "ContinueStatement": case "MetaProperty": case "PrivateIdentifier": case "Literal": case "TemplateElement": return;
      case "AssignmentExpression": assignTarget(n.left); return visit(n.right);
      case "UpdateExpression": return n.argument.type === "Identifier" ? ref(n.argument, { write: true }) : assignTarget(n.argument);
      case "UnaryExpression":
        if (n.operator === "typeof" && n.argument.type === "Identifier") return ref(n.argument, { typeof: true });
        return visit(n.argument);
    }
    for (const k of Object.keys(n)) {
      if (k === "loc" || k === "type") continue;
      const v = n[k];
      if (v && typeof v === "object") for (const c of Array.isArray(v) ? v : [v]) if (c && typeof c.type === "string") visit(c);
    }
  }

  // 頭の段: クラシックのスクリプトでは var・function・let・const・class が全部この 1 枚（共有の大域）。モジュールは import も
  const topNames = hoistVars(ast, []);
  ast.body.forEach((s) => { if (s.type === "FunctionDeclaration") topNames.push(s.id.name); });
  lexical(ast.body, topNames);
  ast.body.forEach((s) => { if (s.type === "ImportDeclaration") s.specifiers.forEach((x) => topNames.push(x.local.name)); });
  for (const s of ast.body) {
    const d = s.type === "ExportNamedDeclaration" ? s.declaration : s;
    if (!d) continue;
    if (d.type === "VariableDeclaration") d.declarations.forEach((x) => patNames(x.id, []).forEach((nm) => top.set(nm, d.kind)));
    if (d.type === "FunctionDeclaration") top.set(d.id.name, "function");
    if (d.type === "ClassDeclaration") top.set(d.id.name, "class");
    if (d.type === "ImportDeclaration") d.specifiers.forEach((x) => top.set(x.local.name, "import"));
  }
  hoistVars(ast, []).forEach((nm) => { if (!top.has(nm)) top.set(nm, "var"); });
  push(topNames);
  ast.body.forEach(visit);
  const exports = [];
  for (const s of ast.body) {
    if (s.type === "ExportNamedDeclaration") {
      if (s.declaration) exports.push(...(s.declaration.declarations ? s.declaration.declarations.flatMap((d) => patNames(d.id, [])) : [s.declaration.id.name]));
      s.specifiers.forEach((x) => exports.push(x.exported.name));
    }
    if (s.type === "ExportDefaultDeclaration") exports.push("default");
  }
  return { ast, top, free, chains, exports, sourceType };
}
