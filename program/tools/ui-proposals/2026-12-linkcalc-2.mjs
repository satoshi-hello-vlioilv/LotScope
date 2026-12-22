// 案の定義（2 回目）: 違うデータどうしの計算（不良率など）を組む所。1 回目（2026-12-linkcalc-1.mjs）は 1 位でも 79.6 点で、案出しからやり直した。
//   node program/tools/ui-variants.mjs 出力フォルダ program/tools/ui-proposals/2026-12-linkcalc-2.mjs --states dash-linkcalc,dash-linkcalc4 --from dash-linkcalc
// 数は、パネルの本物の答え（計算に使った数・そろう期間）から書く。データ 4 つの場面には、書きかけの式（間違いの見せ方）も 1 つ出す。

/** 頁の中で組む所の中身を描く（文字列にして渡す） */
function draw(key) {
  const N = "①②③④", at = (s) => document.querySelector(s), esc = (s) => String(s);
  const st = Dashboard._state(), a = st.answers.workDays, pan = DashEditor._panel(); if (!a || !a.link || !pan) return false;
  const L = pan.link, four = L.sides.length > 2, num = (v, d = 0) => (v == null ? "–" : v.toLocaleString("ja-JP", { minimumFractionDigits: d, maximumFractionDigits: d }));
  const grand = a.cells.find((c) => !c.r.length).v, src = { work: "作業実績" }, unit = (g) => (g.source === "work" ? "実績本数" : "ロット数"), axis = (g) => (g.source === "work" ? "作業日" : "発生日");
  const calcs = L.calcs.map((c, i) => ({ ...c, v: grand[L.sides.length + i], u: a.link.calcs[i], txt: c.expr.replace(/[①②③④]/g, (m) => num(a.link.calcs[i].terms[m])).replace("÷", " ÷ "), show: c.expr.replace("÷", " ÷ ") }));
  if (four) calcs.push({ name: "計算3", show: "① ÷", bad: "÷ の後にデータか数がありません" });
  const out = [...new Set(a.cells.filter((c) => c.r.length && c.v[1] == null).map((c) => c.r[0].slice(2).replace("-", "/")))].join("・");
  const segs = (xs, on) => `<span class="de-segs">${xs.map((x, i) => `<span class="de-seg${i === on ? " on" : ""}">${x}</span>`).join("")}</span>`;
  const row = (l, b, c = "") => `<div class="de-row v-row ${c}"><span class="de-l">${l}</span>${b}</div>`;
  const inp = (v, w, c = "") => `<input class="v-in ${c}" style="width:${w}px" value="${v}">`, sel = (v) => `<span class="v-chip">${v} <i class="v-dn">▾</i></span>`;
  const span = (c) => (c.u && c.u.span ? `<span class="v-span">${c.u.span.replace(/20(\d\d)/g, "$1")} の計<br>（${out} は ② が無い）</span>` : `<span class="v-span">すべての月の計</span>`);
  const res = (c) => (c.bad ? `<div class="v-res bad"><span class="v-val">–</span><small>直すまで、パネルには出しません</small></div>` : `<div class="v-res"><span class="v-val">${num(c.v, c.dec)} %</span><small>${c.txt}</small>${span(c)}</div>`);
  const err = (c) => (c.bad ? `<div class="v-err">⚠ ${c.bad}</div>` : "");
  const pick = row("数える物", segs(["1 つのデータ", "並べる・目標と比べる", "計算する（不良率など）"], 2));
  const quick = (l = "よく使う") => row(l, `<div class="v-f">${[["率", "① ÷ ② %", 1], ["1 つあたり", "① ÷ ②"], ["差", "① − ②"], ["合計", "① ＋ ②"], ["掛け算", "① × ②"]].map(([n, e, on]) => `<span class="v-chip${on ? " on" : ""}">${n}<small>${e}</small></span>`).join("")}</div>`);
  const fmt = (c) => `${segs(["数", "%"], c.bad ? 0 : 1)}${sel(`小数 ${c.dec ?? 1} 桁`)}`;
  const what = segs(["計算だけ", "元の数も"], 1);
  const card = (g, i, foot = "") => `<div class="v-card"><div class="v-ch"><b class="v-no">${N[i]}</b><b class="v-snm">${esc(g.title)}</b><span class="v-link">組む ›</span></div><div class="v-smeta">${src[g.source] || "品質データ"}・${unit(g)}　${axis(g)}（年月）</div>${foot}</div>`;
  const line0 = (c, d = true) => `<div class="v-calc${c.bad ? " is-bad" : ""}"><div class="v-cl"><div class="v-line">${inp(c.name, 132)}<b>＝</b>${inp(c.show, 176, c.bad ? "bad" : "")}</div>${err(c)}<div class="v-line v-l2">${fmt(c)}</div></div>${res(c)}${d && calcs.length > 1 ? '<span class="v-x">✕</span>' : ""}${c.bad ? insert : ""}</div>`;
  const insert = `<div class="v-f v-ins"><span class="v-hint">式に入れる</span>${L.sides.map((g, i) => `<span class="v-key" title="${g.title}">${N[i]}</span>`).join("")}${["＋", "−", "×", "÷", "（", "）"].map((x) => `<span class="v-key">${x}</span>`).join("")}</div>`;
  const line = line0;
  const cards = `<div class="v-cards">${L.sides.map((g, i) => card(g, i, `<div class="v-tot"><b>${num(grand[i])}</b>${segs(["そのまま", "積み上げ"], 0)}</div>`)).join("")}</div>`;
  let html = "", title = ["データと計算", "違うデータの数を同じ軸でそろえ、率などを出す"];
  if (key === "G") {
    html = pick + row("データ", cards) + quick("よく使う") + row("計算", `<div class="v-stack">${calcs.map((c) => line(c)).join("")}<div class="v-f"><span class="v-chip">＋ 計算を足す</span><span class="v-gap"></span><span class="v-hint">グラフに出す</span>${what}</div></div>`);
  } else if (key === "H") {
    const op = (c) => { const m = /^([①②③④]) ?([÷−×＋])/.exec(c.show) || []; const b = (c.show.match(/[①②③④]/g) || [])[1]; const nm = (x) => (x ? `${x} ${L.sides[N.indexOf(x)].title}` : "選ぶ"); return `<span class="v-opd">${sel(nm(m[1]))}</span>${sel(m[2])}<span class="v-opd${b ? "" : " bad"}">${sel(nm(b))}</span>`; };
    html = pick + row("計算", `<div class="v-stack">${calcs.map((c) => `<div class="v-band${c.bad ? " is-bad" : ""}"><div class="v-line">${op(c)}</div>${err(c)}<div class="v-eqr"><b class="v-eqs">＝</b>${inp(c.name, 118)}${fmt(c)}<span class="v-gap"></span>${res(c)}</div></div>`).join("")}<div class="v-f"><span class="v-chip">＋ 計算を足す</span><span class="v-chip">式で書く（かっこ・3 つ以上）</span><span class="v-gap"></span><span class="v-hint">グラフ</span>${what}</div></div>`) + row("データ", cards);
  } else if (key === "I") {
    html = pick + `<div class="v-row v-tbl"><table><thead><tr><th></th><th>名前</th><th>数える物・式</th><th>そろえる軸</th><th class="r">計</th></tr></thead><tbody>`
      + L.sides.map((g, i) => `<tr><td><b class="v-no">${N[i]}</b></td><td><b class="v-link2">${g.title}</b></td><td>${src[g.source] || "品質データ"}・${unit(g)}<br>${segs(["そのまま", "積み上げ"], 0)}</td><td>${axis(g)}<br>（年月）</td><td class="r"><b class="v-n">${num(grand[i])}</b></td></tr>`).join("")
      + calcs.map((c) => `<tr class="v-cr${c.bad ? " is-bad" : ""}"><td><b class="v-eqs">＝</b></td><td>${inp(c.name, 112)}</td><td colspan="2"><div class="v-line">${inp(c.show, 128, c.bad ? "bad" : "")}${fmt(c)}</div>${err(c)}</td><td class="r">${res(c)}</td></tr>`).join("")
      + `</tbody></table></div>` + row("式の札", insert.replace('<span class="v-hint">式に入れる</span>', "")) + quick("＋ 計算") + row("グラフ", what);
  } else if (key === "J") {
    html = pick + row("結果", `<div class="v-tiles">${calcs.map((c, i) => `<div class="v-tile${i ? "" : " on"}${c.bad ? " is-bad" : ""}"><b>${c.name}</b>${res(c)}</div>`).join("")}<div class="v-tile add">＋ 計算を足す</div></div>`)
      + row("式", `<div class="v-stack v-pane"><div class="v-line">${inp(calcs[0].name, 104)}<b>＝</b>${inp(calcs[0].show, 170)}${fmt(calcs[0])}</div>${insert}</div>`) + quick("よく使う") + row("データ", cards) + row("グラフ", what);
  } else if (key === "K") {
    title = ["データ", "割る物・割られる物を決める（名前を押すと組む）"];
    html = pick + row("データ", cards) + `<div class="de-step v-step"><i>2</i>計算<small>データの数から、出したい数を作る</small></div>` + quick("よく使う") + row("式", `<div class="v-stack">${calcs.map((c) => line(c)).join("")}<div class="v-f"><span class="v-chip">＋ 計算を足す</span><span class="v-gap"></span><span class="v-hint">グラフに出す</span>${what}</div></div>`);
  }
  const steps = document.querySelectorAll("#dbEditor .de-step"); steps[0].innerHTML = `<i>1</i>${title[0]}<small>${title[1]}</small>`;
  at("#deData").innerHTML = html;
  if (key === "K") { const v = document.querySelectorAll("#dbEditor .de-step"); const f = [...v].filter((x) => !x.hidden); f[f.length - 1].querySelector("i").textContent = "3"; }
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
.v-step{margin-top:22px}`;
const late = (key) => [["script", `const f = ${draw}; setInterval(() => { const t = document.querySelector("#deTitle");
  if (t && t.value.startsWith("月ごとの不良率") && document.querySelector("#deData .de-lnkc") && !document.querySelector(".v-row")) f("${key}"); }, 60);`]];
const one = (key, name) => ({ key, name, css: CSS, ops: late(key) });

export const PROPOSALS = [
  one("G", "G 1 回目の F を直した形（データ → よく使う → 式 → 結果と、そろう期間）"),
  one("H", "H 1 回目の E を直した形（① を ÷ ② で、の札を選ぶ帯。計算ごとに 1 本）"),
  one("I", "I 表で組む（データの行の下に ＝ の行。表計算と同じ見方）"),
  one("J", "J 結果を先に見せる（結果の札 → その式 → 材料のデータ）"),
  one("K", "K 段を 3 つに分ける（① データ → ② 計算 → ③ 形）"),
];
