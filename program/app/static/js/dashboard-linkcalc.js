/* ============================================================
 * 合わせたデータどうしの計算（版 3.183.0）の、画面を持たない決まり: 式を読む・見せる・番号を付け直す・答えの添え書き。
 *   例: 不良率 ＝ ① 品質の不良本数 ÷ ② 作業実績の作業本数（% で出す）
 * 計算そのものは窓（desktop/src/link_calc.rs）が行う。式の読み手は NumFormat.expr（窓の num_expr と同じ決まり）。
 * 確かめ: program/tools/linkcalc-check.mjs（人の事例の表 tests/fixtures/link_expr_cases.json）
 * ============================================================ */
TPA.linkCalc = (() => {
  "use strict";
  const MARKS = "①②③④", MAX = 4;
  /** よく使う計算: 名（既定の名前にもなる）・式・% で出すか・小数の桁・説明 */
  const PRESETS = [["rate", "率", "①÷②", true, 1, "①が②の何 % か（不良率・達成率など）"], ["per", "1つあたり", "①÷②", false, 2, "②の 1 つあたり、①がいくつか"],
    ["diff", "差", "①−②", false, 0, "①から②を引いた数"], ["sum", "合計", "①＋②", false, 0, "①と②を足した数"], ["mul", "掛け算", "①×②", false, 2, "①に②を掛けた数"]];
  const OPS = ["＋", "−", "×", "÷", "(", ")"];

  /** 書いた字 → 番号に角かっこを付けた形（① → [①]。もう付いている物はそのまま）。数・番号・かっこの間の x は掛け算と読む */
  const wrap = (s) => String(s == null ? "" : s).replace(/[[［]\s*([①②③④])\s*[\]］]/g, "$1").replace(/([①②③④\d)）])\s*[xXｘＸ]\s*(?=[①②③④\d(（])/g, "$1×")
    .replace(/[①②③④]/g, "[$&]");
  const HALF = { "＋": "+", "－": "-", "−": "-", "–": "-", "＊": "*", "×": "*", "✕": "*", "／": "/", "÷": "/", "（": "(", "）": ")", "．": ".", "＾": "^" }, FULL = { "+": "＋", "-": "−", "*": "×", "/": "÷" };
  /** 式の見せ方: 字をそろえ（× ÷ ＋ −）、2 つをつなぐ演算子の前後を空ける */
  const show = (s) => wrap(s).replace(/[[\]\s]/g, "").replace(/[＋－−–＊×✕／÷（）．＾]/g, (c) => HALF[c]).replace(/[０-９]/g, (c) => String.fromCharCode(c.charCodeAt(0) - 0xFEE0))
    .replace(/[+\-*/]/g, (c) => FULL[c]).replace(/([①②③④\d)])([＋−×÷^])/g, "$1 $2 ").trim();
  /** 式を確かめる（n … データの数）→ {expr: 覚える形, error: 直し方の言葉} */
  function check(text, n) {
    const s = wrap(text), over = [...MARKS.slice(n)].filter((m) => s.includes(m));
    if (!s.trim()) return { expr: "", error: "式が空です。①②と ＋−×÷ で書きます" };
    if (over.length) return { expr: "", error: `${over.join("・")} のデータはありません` };
    const r = NumFormat.expr(s, { names: [...MARKS.slice(0, n)], base: true });
    if (r.fn) return { expr: show(s).replace(/\s+/g, ""), error: "" };
    const e = r.error, known = /使っていません/.test(e) ? "データの番号（①②…）がありません" : /途中で終わって/.test(e) ? "式が途中です（後ろにデータか数が要ります）" : "";
    return { expr: "", error: known || e.replace(/\[([①②③④])\]/g, "$1").replace(/数か値/, "データか数").replace(/「\*」/, "「×」").replace(/「\/」/, "「÷」") };
  }
  /** 式が使うデータの番号（0 から） */
  const uses = (s) => [...MARKS].map((m, i) => (String(s).includes(m) ? i : -1)).filter((i) => i >= 0);
  /** データを動かした・外したときの番号の付け直し。to(前の番号) → 新しい番号。外したデータ（-1）を使う式は null */
  const renumber = (s, to) => (uses(s).some((i) => to(i) < 0) ? null : String(s).replace(/[①②③④]/g, (m) => MARKS[to(MARKS.indexOf(m))]));
  /** よく使う計算 → 計算 1 つ（title … ①の名前。「不良本数」なら率の名は「不良率」） */
  function preset(key, title = "") {
    const [, n, expr, pct, dec] = PRESETS.find((x) => x[0] === key) || PRESETS[0];
    const stem = key === "rate" ? (/^(.{1,20}?)の?(?:本数|件数|個数|枚数|ロット数|重量|数)$/.exec(title) || [])[1] : "";
    return { name: stem ? `${stem}率` : key === "mul" ? "積" : n, expr, ...(pct ? { pct } : {}), dec };
  }
  /** 計算と同じよく使う形の鍵（式と % が同じ） */
  const presetOf = (c) => (PRESETS.find((x) => x[2] === show(c.expr).replace(/\s+/g, "") && x[3] === !!c.pct) || [""])[0];
  const short = (d) => String(d).replace(/20(\d\d)(?=\/)/g, "$1");
  /** 計に使った数を式に入れた字（199 ÷ 2,964）。used … 窓の答えの link.calcs の 1 つ・num … 数 → 字 */
  const sumText = (c, used, num) => show(c.expr).replace(/[①②③④]/g, (m) => { const v = used && used.terms ? used.terms[m] : null; return v == null ? "–" : num(v); });
  /** 計の範囲の添え書き: {span: 「26/06〜26/10 の計」, why: 「26/05 は ② が無い」, none: そろう所が無い} */
  function spanText(used) {
    if (!used) return { span: "", why: "", none: false };
    const by = new Map();             // 同じ所が無いデータは 1 つにまとめる（26/05は②④が無い）
    (used.miss || []).forEach(([m, k, n]) => { const at = `${short(k)}${n > 1 ? ` など ${n} つ` : ""}`; by.set(at, (by.get(at) || "") + m); });
    const why = [...by].map(([at, m]) => `${at}は${m}が無い`).join("・");
    const per = { 4: "年", 7: "月", 10: "日" }[(used.span || "").split("〜")[0].length];     // 軸の値ごとの数を足した計（重なりを除いた全部の計とは違う）
    return { span: used.span ? `${short(used.span)} の${per ? `${per}ごとの数の` : ""}計` : used.none ? "" : "全部の計", why, none: !!used.none };
  }
  /** 答え d のデータどうしの計算のうち、使った数が全部の計と違う物 [{name, sum: 「199 ÷ 2,964」, span: 「26/06〜26/10 の月ごとの数の計」, terms}] */
  const spans = (d, num) => ((d && d.measures) || []).filter((m) => m.role === "calc").flatMap((m) => {
    const u = ((d.link || {}).calcs || [])[m.calc];
    return u && u.span ? [{ name: m.name, sum: sumText(m, u, num), span: spanText(u).span, short: short(u.span), terms: u.terms }] : [];
  });
  return { spans, MARKS, MAX, PRESETS, OPS, show, check, uses, renumber, preset, presetOf, sumText, spanText };
})();
