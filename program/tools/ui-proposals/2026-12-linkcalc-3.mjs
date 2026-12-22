// 案の定義（3 回目）: 違うデータどうしの計算（不良率など）を組む所。2 回目（2026-12-linkcalc-2.mjs）は 1 位でも 79.1 点で、案出しからやり直した。
//   node program/tools/ui-variants.mjs 出力フォルダ program/tools/ui-proposals/2026-12-linkcalc-3.mjs --states dash-linkcalc,dash-linkcalc4 --from dash-linkcalc
// どの案も データ → 計算 の順。数・そろう期間・そろわない訳は、パネルの本物の答えから書く。データ 4 つの場面には、書きかけの計算（間違いの見せ方）も 1 つ出す。

/** 頁の中で組む所の中身を描く（文字列にして渡す） */
function draw(key) {
  const N = "①②③④", LC = TPA.linkCalc, at = (s) => document.querySelector(s);
  const st = Dashboard._state(), a = st.answers.workDays, pan = DashEditor._panel(); if (!a || !a.link || !a.link.totals || !pan) return false;
  const L = pan.link, four = L.sides.length > 2, num = (v, d = 0) => (v == null ? "–" : v.toLocaleString("ja-JP", { minimumFractionDigits: d, maximumFractionDigits: d }));
  const grand = a.cells.find((c) => !c.r.length).v, tot = a.link.totals, unit = (g) => (g.source === "work" ? "実績本数" : "ロット数"), axis = (g) => (g.source === "work" ? "作業日" : "発生日");
  const calcs = L.calcs.map((c, i) => ({ ...c, v: grand[L.sides.length + i], u: a.link.calcs[i] }));
  if (four) calcs.push({ name: "計算3", expr: "①÷", pct: true, dec: 1, bad: "÷ の後のデータを選んでください" });
  const segs = (xs, on) => `<span class="de-segs">${xs.map((x, i) => `<span class="de-seg${i === on ? " on" : ""}">${x}</span>`).join("")}</span>`;
  const row = (l, b) => `<div class="de-row v-row"><span class="de-l">${l}</span>${b}</div>`;
  const inp = (v, w, c = "") => `<input class="v-in ${c}" style="width:${w}px" value="${v}">`, sel = (v, c = "") => `<span class="v-chip ${c}">${v} <i class="v-dn">▾</i></span>`;
  const range = (c, br = "<br>") => { const s = LC.spanText(c.u); return `${s.span}${s.why ? `${br}（${s.why}）` : ""}`; };
  const res = (c) => (c.bad ? `<div class="v-res bad"><span class="v-val">–</span><small>直すまで、パネルには出しません</small></div>` : `<div class="v-res"><span class="v-val">${num(c.v, c.dec)} %</span><small>${LC.sumText(c, c.u, num)}</small><span class="v-span">${range(c)}</span></div>`);
  const err = (c) => (c.bad ? `<div class="v-err">⚠ ${c.bad}</div>` : ""), x = calcs.length > 1 ? '<span class="v-x" title="この計算を外す">✕</span>' : "";
  const digits = (c) => sel(`小数 ${c.dec} 桁`), kind = sel("÷ 率（%）", "v-op");
  const opd = (c, k, cls = "") => { const m = c.expr.match(/[①②③④]/g) || [], g = m[k]; return g ? sel(`<b class="v-no">${g}</b> <span class="v-nm">${L.sides[N.indexOf(g)].title}</span>`, "v-opd " + cls) : sel("データを選ぶ", "v-opd bad"); };
  const cards = `<div class="v-cards">${L.sides.map((g, i) => `<div class="v-card"><div class="v-ch"><b class="v-no">${N[i]}</b><b class="v-snm">${g.title}</b><span class="v-link">組む ›</span></div><div class="v-smeta">${g.source === "work" ? "作業実績" : "品質データ"}・${unit(g)}　${axis(g)}（年月）</div><div class="v-tot"><span><b>${num(tot[i])}</b><small>全部の計</small></span>${segs(["そのまま", "積み上げ"], 0)}</div></div>`).join("")}</div>`;
  const foot = (add = '<span class="v-chip">＋ 計算を足す</span>') => `<div class="v-f">${add}<span class="v-gap"></span><span class="v-hint">グラフに出す</span>${segs(["計算だけ", "元の数も"], 1)}</div>`;
  const keys = (named) => `<div class="v-f v-ins"><span class="v-hint">式に入れる</span>${L.sides.map((g, i) => `<span class="v-key">${N[i]}${named ? `<small>${g.title}</small>` : ""}</span>`).join("")}${["＋", "−", "×", "÷", "(", ")"].map((k) => `<span class="v-key">${k}</span>`).join("")}</div>`;
  const last = calcs.length - 1, box = (c, body, more = "", cls = "") => `<div class="v-calc ${cls}${c.bad ? " is-bad" : ""}"><div class="v-cl">${body}</div>${res(c)}${x}${more}</div>`;
  const one = {
    L: (c) => box(c, `<div class="v-line">${inp(c.name, 118)}<b>＝</b>${inp(LC.show(c.expr), 150, c.bad ? "bad" : "")}</div>${err(c)}<div class="v-line v-l2">${sel("よく使う: 率")}${segs(["数", "%"], 1)}${digits(c)}</div>`, c.bad ? keys() : ""),
    M: (c) => box(c, `<div class="v-line">${opd(c, 0)}${kind}${opd(c, 1)}</div>${err(c)}<div class="v-line v-l2"><b class="v-eqs">＝</b>${inp(c.name, 150)}${digits(c)}</div>`),
    N: (c, i) => (i === last ? box(c, `<div class="v-line">${inp(c.name, 150)}${segs(["数", "%"], 1)}${digits(c)}</div><div class="v-tok${c.bad ? " bad" : ""}"><b>＝</b>${(c.expr.match(/[①②③④]|[^①②③④]/g) || []).map((t) => (N.includes(t) ? `<span class="v-t"><b class="v-no">${t}</b>${L.sides[N.indexOf(t)].title}</span>` : `<b>${t}</b>`)).join("")}<i class="v-caret"></i></div>${err(c)}`, keys(false))
      : `<div class="v-calc v-one"><b class="v-snm">${c.name}</b><span class="v-smeta">＝ ${LC.show(c.expr)}</span><span class="v-gap"></span><small>${LC.sumText(c, c.u, num)}</small><span class="v-val">${num(c.v, c.dec)} %</span><span class="v-link">直す</span>${x}</div>`),
    O: (c) => { const t = c.u ? c.u.terms : {}, m = c.expr.match(/[①②③④]/g) || [];
      const b = (k) => `<div class="v-ob">${opd(c, k)}<span class="v-ov">${m[k] ? num(c.bad ? tot[N.indexOf(m[k])] : t[m[k]]) : "–"}</span></div>`;
      return `<div class="v-calc v-eq${c.bad ? " is-bad" : ""}"><div class="v-eqline">${b(0)}<div class="v-ob">${kind}</div>${b(1)}<b class="v-eqs">＝</b><div class="v-ob v-ans">${inp(c.name, 132)}<span class="v-val">${num(c.bad ? null : c.v, c.dec)}${c.bad ? "" : " %"}</span></div>${x}</div>${err(c)}<div class="v-eqfoot"><span class="v-smeta">${c.bad ? "直すまで、パネルには出しません" : range(c, "")}</span><span class="v-gap"></span>${digits(c)}</div></div>`; },
    P: (c) => box(c, `<div class="v-sent">${inp(c.name, 120)}は、${opd(c, 0)}が<br>${opd(c, 1)}の${sel("何 %（率）", "v-op")}</div>${err(c)}<div class="v-line v-l2">${digits(c)}</div>`),
  }[key];
  const add = { O: `<span class="v-hint">＋ 計算</span>${["率", "1つあたり", "差", "合計", "式で書く"].map((n) => `<span class="v-chip v-add">${n}</span>`).join("")}` }[key];
  const steps = document.querySelectorAll("#dbEditor .de-step"); steps[0].innerHTML = "<i>1</i>データと計算<small>違うデータの数を同じ軸でそろえ、率などを出す</small>";
  at("#deData").innerHTML = row("数える物", segs(["1 つのデータ", "並べる・目標と比べる", "計算する（不良率など）"], 2)) + row("データ", cards) + row("計算", `<div class="v-stack">${calcs.map(one).join("")}${foot(add)}</div>`);
  const tab = at("#deTabs .de-tab small"); if (tab) tab.textContent = "計算・形";
  return true;
}

const CSS = `.v-row{align-items:flex-start;margin-top:10px}.v-row>.de-l{line-height:18px;padding-top:6px}.v-row:first-child{align-items:center;margin-top:0}
.v-in{height:30px;border:1px solid var(--edit-line);border-radius:7px;background:var(--edit-field);font:inherit;font-size:13px;font-weight:700;padding:0 9px;color:var(--ink)}.v-in.bad{border:2px solid #b3372f}
.v-no{font-size:17px;line-height:1;color:var(--h-input)}.v-smeta{font-size:12px;color:var(--muted)}.v-hint{font-size:12px;color:var(--muted);white-space:nowrap}
.v-cards{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:8px;flex:1;min-width:0}.v-card{display:flex;flex-direction:column;gap:5px;padding:8px 11px;border:1px solid var(--line);border-radius:10px;background:#fff;min-width:0}
.v-ch{display:flex;align-items:center;gap:7px}.v-snm{font-size:13.5px}.v-link{margin-left:auto;font-size:12px;font-weight:700;color:var(--h-input)}.v-tot{display:flex;align-items:center;justify-content:space-between}.v-tot>b{font-size:16px;font-variant-numeric:tabular-nums}.v-tot .de-seg{height:24px;font-size:12px;padding:0 8px}
.v-f{display:flex;align-items:center;gap:7px;flex-wrap:wrap;flex:1;min-width:0}.v-gap{flex:1}.v-line{display:flex;align-items:center;gap:7px;flex-wrap:wrap}.v-stack{display:flex;flex-direction:column;gap:8px;flex:1;min-width:0}
.v-chip{display:inline-flex;align-items:center;gap:6px;height:30px;padding:0 10px;border:1px solid var(--line);border-radius:7px;background:#fff;font-size:12.5px;font-weight:700;white-space:nowrap}.v-chip small{font-size:12px;font-weight:600;color:var(--muted)}.v-chip.on{background:var(--input-soft);border-color:var(--h-input);color:var(--h-input)}.v-dn{font-style:normal;color:var(--muted);font-size:11px}
.v-key{display:inline-flex;align-items:center;justify-content:center;min-width:30px;height:28px;border:1px solid var(--line);border-radius:7px;background:#fff;font-size:14px;font-weight:700}
.v-calc,.v-band,.v-pane{border:1px solid #d9bd86;border-left:4px solid #b5822a;border-radius:10px;background:color-mix(in srgb,#b5822a 5%,#fff);padding:9px 12px}.v-calc{display:flex;gap:12px;align-items:center;position:relative}.v-cl{min-width:0;flex:1}.v-calc{flex-wrap:wrap}.v-calc>.v-ins{flex:0 0 100%}.v-in.bad{border:2px solid #b3372f!important}.v-calc>.v-x{align-self:flex-start;padding:0}.v-l2,.v-cl>.v-ins{margin-top:7px}
.is-bad{border-color:#d9a5a1!important;border-left-color:#b3372f!important;background:#fdf6f5!important}.v-err{margin-top:5px;font-size:12.5px;font-weight:700;color:#a2322b}
.v-res{text-align:right;white-space:nowrap}.v-val{font-size:21px;font-weight:800;color:#80570f;line-height:1.15;font-variant-numeric:tabular-nums}.v-res small{display:block;font-size:12.5px;font-weight:700;color:var(--ink);font-variant-numeric:tabular-nums}.v-res.bad small{font-weight:600;color:var(--muted)}.v-span{display:block;font-size:12px;color:var(--muted);line-height:1.35}
.v-x{color:var(--muted);font-weight:700;padding:0 4px}.v-eqs{font-size:18px;color:#80570f}.v-eqr{display:flex;align-items:center;gap:7px;margin-top:8px}.v-opd .v-chip{height:34px;font-size:13px;background:var(--input-soft);border-color:#b9cbe0}.v-opd.bad .v-chip{border:2px solid #b3372f;background:#fff;color:#a2322b}
.v-tbl{display:block}.v-tbl table{width:100%;border-collapse:collapse;font-size:12.5px}.v-tbl th{font-size:12px;color:var(--muted);text-align:left;padding:4px 8px;border-bottom:1px solid var(--line)}.v-tbl td{padding:7px 8px;border-bottom:1px solid var(--line-soft);vertical-align:middle}.v-tbl .r{text-align:right}.v-tbl .de-seg{height:24px;font-size:12px;padding:0 8px;margin-top:0}.v-tbl td .de-segs{margin-top:3px}.v-tbl .v-n{font-size:15px;font-variant-numeric:tabular-nums}.v-cr td{background:color-mix(in srgb,#b5822a 6%,#fff)}.v-cr.is-bad td{background:#fdf6f5}.v-link2{color:var(--h-input);font-size:13px;text-decoration:underline;text-underline-offset:3px}
.v-tiles{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:8px;flex:1}.v-tile{padding:9px 12px;border:1px solid var(--line);border-radius:10px;background:#fff;display:flex;flex-direction:column;gap:2px}.v-tile .v-res{text-align:left;white-space:normal}.v-tile.on{border:2px solid #b5822a;background:color-mix(in srgb,#b5822a 6%,#fff)}.v-tile.add{align-items:center;justify-content:center;border-style:dashed;color:var(--h-input);font-weight:700;font-size:12.5px;min-height:70px}
.v-step{margin-top:22px}
.v-in{line-height:28px;padding-top:0;padding-bottom:0}.v-tot small{font-size:12px;color:var(--muted);margin-left:6px;font-weight:600}.v-tot>span>b{font-size:16px;font-variant-numeric:tabular-nums}
.v-chip.v-opd{background:var(--input-soft);border-color:#b9cbe0}.v-chip.v-opd.bad{border:2px solid #b3372f;background:#fff;color:#a2322b}.v-chip .v-no{font-size:15px}.v-nm{max-width:118px;overflow:hidden;text-overflow:ellipsis}.v-chip.v-op{border-color:var(--edit-line);background:var(--edit-field)}
.v-one{align-items:center;padding:7px 12px;gap:9px;flex-wrap:nowrap!important}.v-one .v-val{font-size:16px;min-width:62px;text-align:right}.v-one small{font-size:12.5px;font-variant-numeric:tabular-nums}.v-one .v-x{align-self:center!important}.v-one .v-link{margin:0}
.v-tok{display:flex;align-items:center;gap:7px;flex-wrap:wrap;min-height:36px;margin-top:7px;padding:4px 9px;border:1px solid var(--edit-line);border-radius:7px;background:var(--edit-field);font-size:13.5px}.v-tok.bad{border:2px solid #b3372f}.v-t{display:inline-flex;align-items:center;gap:4px;padding:2px 8px;border-radius:6px;background:var(--input-soft);font-weight:700;font-size:13px}.v-t .v-no{font-size:15px}.v-caret{width:1.5px;height:17px;background:var(--ink)}
.v-eq{flex-direction:column;align-items:stretch!important;gap:6px!important;flex-wrap:nowrap!important}.v-eqline{display:flex;align-items:flex-start;gap:8px}.v-ob{display:flex;flex-direction:column;align-items:center;gap:3px;min-width:0}.v-ov{font-size:15px;font-weight:700;font-variant-numeric:tabular-nums}.v-eqline .v-eqs{line-height:30px}.v-ans{margin-left:0}.v-eqfoot{display:flex;align-items:center;gap:8px}.v-eq .v-x{margin-left:auto}.v-eq .v-nm{max-width:92px}.v-eqfoot .v-chip{height:26px}
.v-add{border-style:dashed;color:var(--h-input);height:28px;padding:0 9px}.v-sent{font-size:13px;font-weight:700;line-height:36px}.v-sent .v-chip{margin:0 5px;vertical-align:middle}.v-sent br+.v-chip{margin-left:0}.v-sent .v-in{margin-right:5px;vertical-align:middle}`;
const late = (key) => [["script", `const f = ${draw}; setInterval(() => { const t = document.querySelector("#deTitle");
  if (t && t.value.startsWith("月ごとの不良率") && document.querySelector("#deData .de-lnkc") && !document.querySelector(".v-row")) f("${key}"); }, 60);`]];
const one = (key, name) => ({ key, name, css: CSS, ops: late(key) });

export const PROPOSALS = [
  one("L", "L 2 回目の G を直した形（よく使うを計算の枠の中へ・式の欄）"),
  one("M", "M 2 回目の H を直した形（名前の札を選ぶ帯。÷ 率（%）を 1 手で・データを上に）"),
  one("N", "N 開いた計算だけを広げる（ほかは 1 行。式は名前の札が並ぶ欄）"),
  one("O", "O 数の入った等式（① 199 ÷ ② 2,964 ＝ 不良率 6.7 % を、選ぶ札と数で縦にそろえる）"),
  one("P", "P 文で組む（不良率 は ① が ② の 何 %）"),
];
