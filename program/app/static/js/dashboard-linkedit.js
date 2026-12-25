/* ============================================================
 * パネルを組む所の「計算する」（版 3.183.0。利用者の要望 2026-12-22）: 違うデータの数（①〜④）どうしの計算を、数の入った等式で組む。
 *   ① 不良本数 ÷ 率（%） ② 作業本数 ＝ 不良率
 *        199              2,964       6.7 %
 * 式の決まりは dashboard-linkcalc.js・計算は窓（desktop/src/link_calc.rs）。ここは札と欄と、打つ間の見せ方だけを持つ。
 * 組み方は program/tools/ui-proposals/2026-12-linkcalc.json で決めた。
 *   const E = TPA.linkEdit({ panel, answer, name, meta, segs, changed, toast })
 * ============================================================ */
TPA.linkEdit = (ctx) => {
  "use strict";
  const { esc } = TPA, L = TPA.linkCalc, CH = window.LotListPivotCharts, M = [...L.MARKS];
  const fix = (n) => ({ minimumFractionDigits: n, maximumFractionDigits: n });
  const TREND = new Set(["time", "line", "area", "combo"]);
  const SUMS = new Set(["longterm", "donut", "treemap", "sankey"]);     // 足し上げる値だけを描く形
  const KINDS = [["rate", "÷ 率（%）"], ["per", "÷ 1つあたり"], ["diff", "− 差"], ["sum", "＋ 合計"], ["mul", "× 掛け算"], ["raw", "式で書く"]];
  const OP = { rate: "÷", per: "÷", diff: "−", sum: "＋", mul: "×" }, PAIR = /^([①②③④]?)([÷−＋×])([①②③④]?)$/;
  /** 組んでいる計算（text … いまの字・expr … 最後に読めた式〈パネルに出ている物〉・error・raw … 式の欄で書く）。書きかけは p に入れない */
  let list = [], kept = null, timer = 0;

  const link = () => (ctx.panel() || {}).link || null, sides = () => (link() || {}).sides || [];
  const tight = (s) => L.show(s).replace(/\s+/g, "");
  const kindOf = (c) => { const m = PAIR.exec(c.text); return c.raw || !m || (c.pct && m[2] !== "÷") ? "raw" : c.pct ? "rate" : { "÷": "per", "−": "diff", "＋": "sum", "×": "mul" }[m[2]]; };
  const read = (c) => ({ name: c.name || "", text: tight(c.expr), expr: tight(c.expr), pct: !!c.pct, unit: c.unit || "", dec: c.dec == null ? 2 : c.dec, error: "", raw: false });
  const put1 = (c) => ({ name: c.name || "計算", expr: c.expr, ...(c.pct ? { pct: true } : c.unit ? { unit: c.unit } : {}), dec: c.dec });
  const saved = () => list.filter((c) => c.expr).map(put1);
  /** パネルの組みが外で替わっていれば読み直す（書きかけの計算は、パネルの組みと合う限り残す） */
  function sync() {
    const now = ((link() || {}).calcs || []).map(read);
    if (JSON.stringify(saved()) !== JSON.stringify(now.map(put1))) list = now;
  }
  const on = () => { if (!link()) { list = []; return false; } sync(); return list.length > 0; };
  function commit() {
    const l = link(), cs = saved();
    if (cs.length) l.calcs = cs; else { delete l.calcs; delete l.only; }
    ctx.changed();
  }
  /** 字を確かめて、読めれば式に当てる（読めないうちは前の式のまま） */
  function put(c, text) {
    c.text = text;
    const m = PAIR.exec(text), r = L.check(text, sides().length);
    c.error = !r.expr && !c.raw && m && (!m[1] || !m[3]) ? "データを選んでください" : r.error;
    if (r.expr) { c.expr = r.expr; if (!c.raw) c.text = r.expr; }
  }

  /* ---- 答えから ---- */
  const num = (v) => (v == null ? "–" : v.toLocaleString("ja-JP", { maximumFractionDigits: 2 }));
  /** 計算 c の答え {v, u}。いまの式とまだ合わない答え（数え直している間）は null */
  function answerOf(c) {
    const d = ctx.answer(), k = list.filter((x) => x.expr).indexOf(c);
    if (!d || !d.link || !d.link.calcs || k < 0) return null;
    const j = (d.measures || []).findIndex((x) => x.role === "calc" && x.calc === k), m = d.measures[j], g = (d.cells || []).find((x) => !x.r.length && !x.c.length);
    if (!m || !g || tight(m.expr) !== c.expr || (m.utext === "%") !== c.pct) return null;
    return { v: g.v[j], u: d.link.calcs[k] };
  }
  const total = (i) => { const d = ctx.answer(), t = d && d.link && d.link.totals; return t && t.length === sides().length ? num(t[i]) : "…"; };

  /** データの札の計の名。ロット数・種類の数は、全部を通して重なりを除いた数（月ごとの数を足した計とは違う） */
  const whole = (x) => (["lots", "distinct"].includes((x.measure || {}).agg) ? '<small title="いくつもの月（日）にある同じ物を、1 つに数えた数です">重なりを除く計</small>' : "<small>全部の計</small>");
  /** グラフの行の添え書き: 値を 1 つしか描けない形・右の目盛りで小さすぎる計算（黙って見えなくしない） */
  function graphNote() {
    const p = ctx.panel(), d = ctx.answer(), live = list.filter((c) => c.expr), form = CH.get(p.visual) || {};
    if (SUMS.has(p.visual)) return `⚠ ${form.n}は計算（率・差など）を描けません。時系列・縦棒などへ`;
    if (form.one) return live.length > 1 ? `${form.n}は「${live[0].name}」だけを描きます` : `${form.n}は計算だけを描きます`;
    if (!d || !d.measures || !TREND.has(p.visual)) return "";
    const tops = d.measures.map((m, j) => ({ m, top: Math.max(0, ...(d.cells || []).filter((x) => x.r.length).map((x) => Math.abs(x.v[j] || 0))) })).filter((x) => x.m.role === "calc" && x.top);
    const max = Math.max(...tops.map((x) => x.top)), low = tops.filter((x) => x.top < max * 0.05).map((x) => `「${x.m.name}」`);
    return low.length ? `⚠ ${low.join("")}は小さすぎて 0 に見えます。別のパネルへ` : "";
  }

  /** グラフに出す物の選び。値を 1 つしか描けない形・計算を描けない形では効かないので、いまの描き方だけを淡く見せる（版 3.194.0） */
  function onlyPick() {
    const v = (ctx.panel() || {}).visual, one = (CH.get(v) || {}).one, off = one || SUMS.has(v), cur = off ? (one ? "only" : "") : (link() || {}).only ? "only" : "";
    const h = ctx.segs("lconly", [["only", "計算だけ"], ["", "元の数も"]], cur, "グラフに出す物");
    return off ? h.replace('class="de-segs"', 'class="de-segs is-off"').replace(/<input /g, "<input disabled ") : h;
  }

  /* ---- 描く ---- */
  const opts = (xs, cur) => xs.map(([k, n]) => `<option value="${esc(k)}"${k === cur ? " selected" : ""}>${esc(n)}</option>`).join("");
  const out = (id, html, tag = "span", cls = "") => `<${tag} class="${cls}" data-lc-out="${id}">${html}</${tag}>`;
  function band(c, i) {
    const kind = kindOf(c), a = c.error ? null : answerOf(c), sp = a ? L.spanText(a.u) : null, live = c.expr && !c.error;
    const val = !live ? "–" : !a ? "…" : a.v == null ? "–" : `${a.v.toLocaleString("ja-JP", fix(c.dec))}<small>${esc(c.pct ? "%" : c.unit)}</small>`;
    const kindSel = `<select class="de-lcsel" data-lc-kind="${i}" aria-label="計算の種類">${opts(KINDS, kind)}</select>`;
    const m = PAIR.exec(c.text) || [], part = (k) => { const g = m[k === 0 ? 1 : 3] || "", n = a && a.u && a.u.terms ? num(a.u.terms[g]) : !live || !g ? "–" : "…";
      return `<div class="de-lco"><select class="de-lcsel is-data${g ? "" : " is-bad"}" data-lc-side="${i}" data-k="${k}"`
        + ` title="${g ? esc(`${g} ${ctx.name(M.indexOf(g))}`) : "データを選ぶ"}" aria-label="${k ? "後ろ" : "前"}のデータ">`
        + `${g ? "" : '<option value="" selected>データを選ぶ</option>'}`
        + `${opts(sides().map((_, j) => [M[j], `${M[j]} ${ctx.name(j)}`]), g)}</select>${out(`v${k}-${i}`, n, "span", "de-lcn")}</div>`; };
    const left = kind !== "raw" ? `${part(0)}<div class="de-lco">${kindSel}</div>${part(1)}`
      : `<div class="de-lco">${kindSel}</div><div class="de-lco is-wide">`
        + `<input class="de-lcin${c.error ? " is-bad" : ""}" data-lc-text="${i}" value="${esc(L.show(c.text))}" maxlength="120" spellcheck="false" aria-label="式" placeholder="① ÷ ②">`
        + `${out(`v0-${i}`, live && a ? esc(L.sumText(c, a.u, num)) : "", "span", "de-lcn")}</div>`;
    const cum = L.uses(c.expr).filter((j) => (sides()[j] || {}).build === "cum").map((j) => M[j]).join("");
    const why = c.error ? `<b class="de-lcwarn">⚠ ${esc(c.error)}</b> ${c.expr ? "前の式で表示中" : "直すまで出しません"}`
      : !sp ? "" : sp.none ? `<b class="de-lcwarn">⚠ そろう日付がありません（データの日付の単位と期間を確かめてください）</b>`
        : a.v == null ? "計を出せません（0 で割る・足せない数）" : `使った数は${esc(sp.span)}${sp.why ? `（${esc(sp.why)}）` : ""}${cum ? `・${cum}は積み上げ（累計）` : ""}`;
    const keys = kind !== "raw" ? "" : `<div class="de-lckeys"><span class="de-lch">式に入れる</span>`
      + `${sides().map((_, j) => `<button type="button" data-lc-key="${M[j]}" data-i="${i}" title="${esc(ctx.name(j))}">${M[j]}</button>`).join("")}`
      + `${L.OPS.map((k) => `<button type="button" data-lc-key="${k}" data-i="${i}">${k}</button>`).join("")}</div>`;
    return `<div class="de-lcb${c.error || (sp && sp.none) ? " is-bad" : ""}" data-lc-band="${i}"><div class="de-lcl">${left}<b class="de-lceq">＝</b>`
      + `<div class="de-lco is-ans"><input class="de-lcin" data-lc-name="${i}" value="${esc(c.name)}" title="${esc(c.name)}" maxlength="40" placeholder="計算の名前" aria-label="計算の名前">`
      + `${out(`ans-${i}`, val, "span", "de-lcans")}</div><button type="button" class="icon-btn de-lcx" data-lc-del="${i}"`
      + `${list.length < 2 ? " disabled" : ""} title="${list.length < 2 ? "計算は 1 つ要ります。やめるときは「1 つのデータ」を選びます" : "この計算を外す"}" aria-label="「${esc(c.name)}」を外す">×</button></div>${keys}`
      + `<div class="de-lcf">${out(`why-${i}`, why, "span", "de-lcwhy")}<span class="de-lcset">`
      + `${kind === "raw" ? ctx.segs(`lcpct-${i}`, [["", "数", "計算の答えをそのまま出します"], ["pct", "%", "100 倍して % を付けます"]], c.pct ? "pct" : "", "数か % か") : ""}`
      + `${c.pct ? "" : `<label class="de-lch">単位<input class="de-lcin is-unit" data-lc-unit="${i}" value="${esc(c.unit)}" maxlength="8" placeholder="なし"></label>`}`
      + `<select class="de-lcsel is-dec" data-lc-dec="${i}" aria-label="小数の桁">${opts([0, 1, 2, 3, 4].map((n) => [String(n), n ? `小数 ${n} 桁` : "整数"]), String(c.dec))}</select></span></div></div>`;
  }
  /** 日付の軸の単位（日・年月・年）がデータどうしで違うとき、いちばん粗い単位にそろえる手を出す */
  const CUTS = ["date", "ym", "year"], CUT_NAME = { date: "日", ym: "年月", year: "年" }, cutOf = (k) => (k.column === "@workday" ? k.part || "date" : k.part);
  function axisNote() {
    const ks = sides().map((x) => x.key), none = ks.findIndex((k) => !k), time = ks.map((k) => !!k && CH.isTimeDim(k));
    if (none >= 0) return `<div class="de-lcaxis">⚠ ${M[none]} の軸が決まっていません。「組む ›」で行の段を 1 つ決めてください</div>`;
    if (time.some((x) => x !== time[0])) return `<div class="de-lcaxis">⚠ 日付の軸と日付でない軸が交ざっています。「組む ›」で同じ種類の軸にそろえてください</div>`;
    const cs = ks.map(cutOf); if (!time[0] || cs.every((c) => c === cs[0]) || !cs.every((c) => CUTS.includes(c))) return "";
    const to = CUTS[Math.max(...cs.map((c) => CUTS.indexOf(c)))];
    return `<div class="de-lcaxis">⚠ 日付の単位が違います（${cs.map((c, i) => `${M[i]}${CUT_NAME[c]}`).join("・")}）<button type="button" class="pv-btn" data-lc-cut="${to}">${CUT_NAME[to]}にそろえる</button></div>`;
  }
  function html() {
    const cards = sides().map((x, i) => `<div class="de-lccard" style="--rc:var(--lc-side-${i + 1})"><div class="de-lcch">`
      + `<b class="de-lcno" style="color:var(--lc-side-${i + 1})">${M[i]}</b><b class="de-lcnm" title="${esc(ctx.name(i))}">${esc(ctx.name(i))}</b>`
      + `<button type="button" class="de-lcgo" data-de-tab="${i}" aria-label="${M[i]} ${esc(ctx.name(i))}を組む">組む ›</button></div>`
      + `<div class="de-lcmeta" title="${esc(ctx.meta(i))}">${esc(ctx.meta(i))}</div><div class="de-lct"><span>${out(`t-${i}`, total(i), "b")}${whole(x)}</span>`
      + `${ctx.segs(`build-${i}`, ctx.builds, x.build || "as", "作り方")}</div></div>`).join("");
    const adds = KINDS.map(([k, n]) => `<button type="button" class="de-lcadd" data-lc-add="${k}"${list.length >= L.MAX ? " disabled" : ""}>${n}</button>`).join("");
    return `<div class="de-row de-top"><span class="de-l">データ</span><div class="de-lcstack"><div class="de-lccards">${cards}</div>${axisNote()}</div></div>`
      + `<div class="de-row de-top"><span class="de-l">計算</span><div class="de-lcstack">${list.map(band).join("")}`
      + `<div class="de-lcfoot"><b class="de-lcaddl">＋ 足す</b>${adds}</div></div></div>`
      + `<div class="de-row"><span class="de-l">グラフ</span>${onlyPick()}`
      + `${out("graph", esc(graphNote()), "span", "de-lcwhy")}</div>`;
  }
  /** 欄は作り直さず、数・知らせだけを今の答えで書き直す（打っている間・選ぶ札を開いている間も、欄を閉じない） */
  function live(root) {
    if (!root || !root.querySelector("[data-lc-band]")) return;
    const box = document.createElement("div"); box.innerHTML = html();
    root.querySelectorAll("[data-lc-out]").forEach((x) => { const y = box.querySelector(`[data-lc-out="${x.dataset.lcOut}"]`); if (y && y.innerHTML !== x.innerHTML) x.innerHTML = y.innerHTML; });
    root.querySelectorAll("[data-lc-band],[data-lc-text]").forEach((x) => {
      const a = x.dataset.lcBand != null ? "lc-band" : "lc-text", y = box.querySelector(`[data-${a}="${x.getAttribute(`data-${a}`)}"]`); if (y) x.className = y.className;
    });
  }
  /** 描き直しの前後で、選んだ札・押した札の焦点を保つ（キーで続けて直せる） */
  function keep(root, fn) {
    const a = document.activeElement, at = a && root.contains(a) ? [...a.attributes].filter((x) => /^data-(lc-|k$|i$)/.test(x.name)).map((x) => `[${x.name}="${x.value}"]`).join("") : "";
    fn(); const b = at && root.querySelector(at); if (b) b.focus({ preventScroll: true });
  }

  /* ---- 手 ---- */
  /** 計算 1 つを足す。まだ組んでいないデータの組（①②・③④・①③・①④）から */
  function add(kind) {
    if (list.length >= L.MAX) { ctx.toast(`計算は ${L.MAX} つまでです`); return; }
    const n = sides().length, k = kind === "raw" ? "rate" : kind, used = new Set(list.map((c) => c.text.replace(/[^①②③④]/g, "")));
    const pair = [[0, 1], [2, 3], [0, 2], [0, 3]].filter((x) => x[1] < n).find((x) => !used.has(M[x[0]] + M[x[1]])) || [0, 1];
    const x = L.preset(k, ctx.name(pair[0])), names = new Set(list.map((c) => c.name));
    if (names.has(x.name)) { let j = 2; while (names.has(`${x.name}${j}`)) j++; x.name = `${x.name}${j}`; }
    const c = read({ ...x, expr: `${M[pair[0]]}${OP[k]}${M[pair[1]]}` }); c.raw = kind === "raw"; list.push(c); commit();
  }
  function start() {
    const l = link(); if (kept && kept.calcs.length && kept.calcs.every((c) => L.uses(c.text).every((i) => i < sides().length))) list = kept.calcs; else list = [];
    kept = { calcs: [], roles: sides().map((x) => x.role || ""), extra: l.extra };
    sides().forEach((x) => { x.role = ""; }); delete l.extra;
    if (list.length) commit(); else add("rate");
  }
  /** 「並べる・目標と比べる」へ戻す（計算と役割は、組む所を閉じるまで覚えておく） */
  function stop() {
    const l = link(), k = kept || { roles: [] };
    sides().forEach((x, i) => { x.role = k.roles[i] || ""; }); if (k.extra) l.extra = k.extra;
    kept = { calcs: list, roles: [] }; list = []; delete l.calcs; delete l.only; ctx.changed();
  }
  /** データを動かした・外した後の番号の付け直し。to(前) → 新しい番号（外した物は -1。そのデータを使う計算は、選び直すまでパネルに出さない） */
  function moved(to) {
    if (!list.length) return;
    list.forEach((c) => {
      const lost = L.uses(c.text).some((i) => to(i) < 0), text = c.text.replace(/[①②③④]/g, (g) => { const i = to(M.indexOf(g)); return i < 0 ? "" : M[i]; });
      c.expr = L.renumber(c.expr, to) || ""; put(c, text);
      if (lost) { if (!PAIR.test(text)) c.raw = true; ctx.toast(`「${c.name}」は外したデータを使っていました。データを選び直してください`); }
    });
    const l = link(), cs = saved(); if (cs.length) l.calcs = cs; else { delete l.calcs; delete l.only; }
  }
  function onClick(b) {
    const x = b.dataset;
    if (x.lcAdd) { add(x.lcAdd); return true; }
    if (x.lcDel != null) {
      list.splice(+x.lcDel, 1); commit(); return true;
    }
    if (x.lcCut) { sides().forEach((s) => { s.key = { ...s.key, part: s.key.column === "@workday" && x.lcCut === "date" ? "" : x.lcCut }; }); ctx.changed(); return true; }
    if (x.lcKey) {
      const el = b.closest("[data-lc-band]").querySelector("[data-lc-text]"), at = el === document.activeElement ? [el.selectionStart, el.selectionEnd] : [el.value.length, el.value.length];
      el.focus(); el.setRangeText(x.lcKey, at[0], at[1], "end"); el.dispatchEvent(new Event("input", { bubbles: true })); return true;
    }
    return false;
  }
  function onChange(el) {
    const x = el.dataset;
    if (x.lcSide != null) {
      const c = list[+x.lcSide], m = PAIR.exec(c.text), was = L.preset("rate", ctx.name(M.indexOf(m[1]))).name;
      put(c, x.k === "0" ? el.value + m[2] + m[3] : m[1] + m[2] + el.value);
      if (x.k === "0" && c.pct && c.name === was) c.name = L.preset("rate", ctx.name(M.indexOf(el.value))).name;    // 名前を自分で付けていなければ、データに合わせる
      commit(); return true;
    }
    if (x.lcKind != null) {
      const c = list[+x.lcKind], k = el.value, m = PAIR.exec(c.text) || [], first = ctx.name(Math.max(0, M.indexOf(m[1])));
      if (k === "raw") { c.raw = true; put(c, c.text); commit(); return true; }
      const u = L.uses(c.text), auto = !c.name || L.PRESETS.some((q) => L.preset(q[0], first).name === c.name), n = L.preset(k, first);
      c.raw = false; c.pct = k === "rate"; if (auto) { c.name = n.name; c.dec = n.dec; }
      put(c, m.length ? m[1] + OP[k] + m[3] : (M[u[0]] || "") + OP[k] + (M[u[1]] || "")); commit(); return true;
    }
    if (x.lcDec != null) { list[+x.lcDec].dec = +el.value; commit(); return true; }
    const pct = /^de-lcpct-(\d)$/.exec(el.name || ""); if (pct) { list[+pct[1]].pct = el.value === "pct"; commit(); return true; }
    if (el.name === "de-lconly") { if (el.value) link().only = true; else delete link().only; commit(); return true; }
    if (x.lcText != null) { clearTimeout(timer); const c = list[+x.lcText]; put(c, el.value); if (!c.error) el.value = L.show(c.expr); commit(); return true; }
    if (x.lcName != null || x.lcUnit != null) { clearTimeout(timer); type(el); return true; }
    return false;
  }
  function type(el) {
    const x = el.dataset, c = list[+(x.lcText ?? x.lcName ?? x.lcUnit)]; if (!c) return;
    if (x.lcText != null) put(c, el.value); else if (x.lcName != null) c.name = el.value.trim(); else c.unit = el.value.trim();
    commit();
  }
  function onInput(el) {
    if (!el.matches("[data-lc-text],[data-lc-name],[data-lc-unit]")) return false;
    clearTimeout(timer); timer = setTimeout(() => type(el), 250); return true;
  }
  const reset = () => { list = []; kept = null; clearTimeout(timer); };
  /** 書きかけでパネルに出ていない計算の名前 */
  const bad = () => list.filter((c) => c.error).map((c) => c.name || "計算");
  /** 書きかけのまま当てたときの知らせ（読めた式が前にある物は前の形で、まだ無い物は出さずに当てた）。無ければ空 */
  const badNote = () => {
    const of = (has) => list.filter((c) => c.error && !!c.expr === has).map((c) => `「${c.name || "計算"}」`).join(""), old = of(true), none = of(false);
    return [old && `書きかけの計算${old}は、直す前の式で当てました`, none && `書きかけの計算${none}は、式がまだ読めないので出していません`].filter(Boolean).join("。");
  };
  return { on, bad, badNote, html, live, keep, start, stop, moved, onClick, onChange, onInput, reset };
};
