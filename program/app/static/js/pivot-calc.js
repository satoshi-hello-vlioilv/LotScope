/* =========================================================================
   値の計算の段（版 3.50.0。利用者の要望 2026-10-22 の 2: 値の調整のための四則演算を、値ごとに）。
   集計表・グラフ（lotlist-pivot.js）とダッシュボードの組む所（dashboard-editor.js）が同じ部品・同じ言葉で使う。
   - 置き場は、文「［行］ごとに、［列］別の［値］を出す」のすぐ下の 1 段（2026-10-pvdrag の 1 回目で決めた C）:
       値の計算 ｜ 重量の合計 [÷1000] 1,186,104 → 1,186.1 [÷1000][×100][÷60] ｜ ロット数 [例: ÷1000] …
   - 式の読み方は num-format.js の expr（サーバーの 前の版の num_expr と同じ答え）。計算はサーバーが値ごとに、表し方（割合・累計）の前に当てる
   - 桁（版 3.50.1。2026-10-pvdec の 2 回目で決めた C2）: 値ごとの「小数」の札（自動・整数・1桁・2桁・3桁。選んだ札は濃い灰）。値は丸めず、見せる字だけ。
     段の幅が足りないとき（ダッシュボードの組む所など）は「小数」と札を次の行へ。札も入らないほど狭い所だけ、よく使う計算を「よく使う ▾」1 つに畳む
   - 変わり方（いまの数 → 計算した数）: 計算の無い答えの総計を値ごとに覚えておき（remember）、式を当てると、その数に式を当てて見せる。
     覚えが無ければ（開き直した直後など）、計算した後の総計だけを見せる
   ========================================================================= */
(function () {
  "use strict";
  const { esc } = TPA;
  const N = () => window.NumFormat;
  const QUICK = ["÷1000", "×100", "÷60"];
  const DECS = [[null, "自動", "数に合わせて書きます"], [0, "整数", "小数を書きません"], [1, "1桁", "小数 1 桁（例 972.4）"], [2, "2桁", "小数 2 桁（例 972.37）"], [3, "3桁", "小数 3 桁（例 972.365）"]];
  const raws = new Map();          // 値の鍵（計算を除いた形）→ 計算の無い総計
  // 値の鍵は中身（集計・列・決める数）だけ。サーバーの答えの値は名前など余分な物を持つので、形をそろえる
  const keyOf = (m) => [m.agg || "", m.column || "", m.p ?? "", m.lsl ?? "", m.usl ?? "", m.base || ""].join("\u001f");
  const grandOf = (d, j) => { const c = d && d.cells && d.cells.find((x) => !x.r.length && !x.c.length); return c && typeof c.v[j] === "number" ? c.v[j] : null; };
  /** 答えを見て、計算の無い値の総計を覚える（表し方〈割合など〉の付いた値は覚えない） */
  function remember(d, measures) {
    (measures || []).forEach((m, j) => { if (!m.expr && !m.show && !m.per) { const v = grandOf(d, j); if (v != null) raws.set(keyOf(m), v); } });
  }
  /** 変わり方の字（HTML）。num(v, m) → 数の字（値の桁〈dec〉で書く） */
  function prevHtml(m, j, d, num, names) {
    if (!m.expr && !m.per) return "";
    const ex = m.expr && N() ? N().expr(m.expr, { names }) : { fn: (x) => x };
    if (m.per) {
      // 割る数（版 3.103.0）: 計算の前 → 割った後（表の総計と同じ数と単位。例 1,620.2t → 7.4t/直）。前の単位は「/直」を外した字
      // 計算の前の総計はサーバーの答えの pre（割る前・計算の前の総計。無ければ覚えた総計）
      const pre = d && Array.isArray(d.pre) && typeof d.pre[j] === "number" ? d.pre[j] : null;
      const raw0 = m.show ? null : pre ?? raws.get(keyOf(m)), before = raw0 != null && ex.fn ? ex.fn(raw0, {}) : null, after = grandOf(d, j);
      // 前の数は前の数の自然な桁（後の桁〈本/直の 2 桁〉を当てない。作った後の採点: 322.00本）・単位は「/直」を外した字
      const bare = { ...m, dec: undefined, utext: m.utext == null ? undefined : String(m.utext).replace(/\/.*$/, "") };
      if (after == null) return "";
      return before != null ? `<span class="pc-prev" title="総計: 計算の前 → 割った後">${esc(num(before, bare))}<i aria-hidden="true">→</i>${esc(num(after, m, j))}</span>`
        : `<span class="pc-prev" title="割った後の総計">計 ${esc(num(after, m, j))}</span>`;
    }
    const raw = m.show || /[[［]/.test(m.expr) ? null : raws.get(keyOf(m));     // 基準の数を読む式（［稼働直］）はセルごとに違うので、後の総計だけ
    if (raw != null && ex.fn) { const to = ex.fn(raw); return `<span class="pc-prev" title="総計: 計算の前 → 後">${esc(num(raw, { ...m, dec: undefined }))}<i aria-hidden="true">→</i>${to == null ? "–" : esc(num(to, m, j))}</span>`; }
    const after = grandOf(d, j);
    return after != null ? `<span class="pc-prev" title="計算した後の総計">計 ${esc(num(after, m, j))}</span>` : "";
  }
  /** 段の HTML。opt: name(m) 値の名前・answer 答え・num(v, m) 数の字 */
  function html(measures, opt) {
    const ms = measures || [];
    if (!ms.length) return "";
    const one = (m, j) => {
      if (opt.skip && opt.skip(m)) return "";      // 段に出さない値（長期推移の実力の基準。版 3.139.0）
      const ex = m.expr && N() ? N().expr(m.expr, { names: opt.names }) : { error: "" };
      return `<span class="pc-item" data-pc-i="${j}"><span class="pc-name">${esc(opt.name(m))}</span>`
        + `<input class="pc-in${ex.error ? " is-bad" : ""}" data-pc-in="${j}" value="${esc(m.expr || "")}" maxlength="60" spellcheck="false" autocomplete="off" placeholder="例: ÷1000" aria-label="「${esc(opt.name(m))}」の計算（四則演算）">`
        + `<span class="pc-out" data-pc-out="${j}">${ex.error ? `<em class="pc-bad">${esc(ex.error)}</em>` : prevHtml(m, j, opt.answer, opt.num, opt.names)}</span>`
        + `<span class="pc-qs">${QUICK.map((q) => `<button type="button" class="pc-q${cur(m) === q ? " on" : ""}" data-pc-q="${esc(q)}" data-pc-qi="${j}" title="「${esc(opt.name(m))}」を ${q} にする（もう一度押すと外す）">${q}</button>`).join("")}</span>`
        // 狭い所の畳んだ形（CSS の @container で、札の代わりに出す）。当てている計算は選んだ字で見える
        + `<select class="pc-more" data-pc-qsel="${j}" aria-label="「${esc(opt.name(m))}」のよく使う計算" title="よく使う計算">`
        + `<option value="">${QUICK.includes(cur(m)) ? "計算なしにする" : "よく使う"}</option>${QUICK.map((q) => `<option value="${esc(q)}"${cur(m) === q ? " selected" : ""}>${q}</option>`).join("")}</select>`
        + `<span class="pc-dg"><span class="pc-div" aria-hidden="true"></span><span class="pc-l">小数</span>`
        + `<span class="pc-dec" role="radiogroup" aria-label="「${esc(opt.name(m))}」の小数の桁">${DECS.map(([k, t, tip]) => { const on = (m.dec ?? null) === k;
          return `<button type="button" role="radio" aria-checked="${on}" class="${on ? "on" : ""}" data-pc-dec="${k ?? ""}" data-pc-di="${j}" title="${tip}">${t}</button>`; }).join("")}</span></span>`
        // 割る数の札（版 3.103.0。ダッシュボードの組む所）: 小数の札の後ろ・単位の前（割る数 → 単位の順。作った後の採点: 前→後の後ろに置くと値の行が 1 段増えた）
        + (opt.per ? opt.per(m, j) : "")
        + (opt.units ? unitHtml(m, j, opt) : "") + "</span>";
    };
    const exprs = ms.filter((m) => m.expr).length;
    // 式のある値が 2 つ以上のときだけ、まとめて切り替える 1 手（1 つなら値の段の 2 択と同じなので出さない。3 回目の採点の指摘）
    const all = opt.units && exprs >= 2
      ? `<label class="pc-all"><input type="checkbox" data-pc-allhead${ms.every((m) => !m.expr || !m.hideExpr) ? " checked" : ""}>すべての値で見出しに式を出す</label>` : "";
    return `<div class="pc-band" role="group" aria-label="値の計算"><b class="pc-cap" title="値ごとに四則演算を当てます（÷1000・×100・(値−10)×2 など。演算子から書くと前に値が入ります）。表・グラフ・Excel の数が変わります">値の計算</b>`
      + ms.map(one).join("") + all + "</div>";
  }
  /** 値ごとの単位と、見出しの式を出す・出さない（版 3.92.0。ダッシュボードの組む所: opt.units。3 回目の採点で決めた F3）。
      単位は数の後ろに付く字（t・本 など）。空は単位なし。どれかの値に単位を決めると、ほかの値も値ごとの単位になる（パネルの書式の単位は重ねない） */
  function unitHtml(m, j, opt) {
    const nm = esc(opt.name(m));
    const head = m.expr
      ? `<span class="pc-l">見出し</span><span class="pc-dec pc-head" role="radiogroup" aria-label="「${nm}」の見出しに計算の式を出すか">`
        + [[0, "式を出す", "列の見出しに［値÷1000］のように式を出します"], [1, "出さない", "列の見出しは値の名前だけにします（単位を変えた後など）"]].map(([k, t, tip]) => {
          const on = !!m.hideExpr === !!k; return `<button type="button" role="radio" aria-checked="${on}" class="${on ? "on" : ""}" data-pc-head="${k}" data-pc-hi="${j}" title="${tip}">${t}</button>`; }).join("") + "</span>"
      : "";
    return `<span class="pc-ug"><span class="pc-l">単位</span><input class="pc-in pc-uin" data-pc-unit="${j}" value="${esc(m.utext ?? "")}" maxlength="12" spellcheck="false" autocomplete="off"`
      + ` placeholder="${m.utext == null ? esc(opt.unitHint ? opt.unitHint(m) : "") || "書式のまま" : "なし"}" aria-label="「${nm}」の単位（数の後ろに付ける字）">${head}</span>`;
  }
  const cur = (m) => (m.expr || "").replace(/\s/g, "");
  /** 見張り（root は描き直しても同じ要素）。set(i, 式) → 読めなければ理由の字（入れない）。打つ間は 0.6 秒待って当てる（変換中は待つ）。
      setDec(i, 桁 か null) … 小数の札 */
  function bind(root, set, setDec, more) {
    root._pcDec = setDec; root._pcMore = more || null;      // more: {unit(i, 字), head(i, 隠すか), allHead(出すか)}（版 3.92.0）
    if (root._pcSet) { root._pcSet = set; return; }
    root._pcSet = set;
    const timers = new Map();
    // いつも 0 で割る式は当てずに、わけを言う（図も表も、理由なしに空になった）。基準の数を読む式は、数が決まるまで分からない
    const byZero = (v) => { const f = !/[[［]/.test(v) && N() ? N().expr(v).fn : null; return f && f(1) == null && f(2.5) == null ? "0 で割るので計算できません" : ""; };
    const apply = (el) => {
      const i = +el.dataset.pcIn, err = byZero(el.value) || root._pcSet(i, el.value);
      el.classList.toggle("is-bad", !!err);
      const out = root.querySelector(`[data-pc-out="${i}"]`);
      if (err && out) out.innerHTML = `<em class="pc-bad">${esc(err)}</em>`;
    };
    TPA.onTextIn(root, "[data-pc-in]", (el) => {
      const i = el.dataset.pcIn; clearTimeout(timers.get(i));
      // 打っている途中の読めない式（「÷」だけ・「(値」など）は、すぐには責めない（待ってから知らせる）
      timers.set(i, setTimeout(() => apply(el), 600));
    });
    root.addEventListener("change", (e) => {
      const mo = root._pcMore, un = e.target.closest && e.target.closest("[data-pc-unit]"), ah = e.target.closest && e.target.closest("[data-pc-allhead]");
      if (un && mo) { mo.unit(+un.dataset.pcUnit, un.value.trim()); return; }
      if (ah && mo) { mo.allHead(ah.checked); return; }
      const sel = e.target.closest && e.target.closest("[data-pc-qsel]");
      if (sel) { const i = +sel.dataset.pcQsel, inp = root.querySelector(`[data-pc-in="${i}"]`); if (inp) inp.value = sel.value; root._pcSet(i, sel.value); return; }
      const el = e.target.closest && e.target.closest("[data-pc-in]"); if (el) { clearTimeout(timers.get(el.dataset.pcIn)); apply(el); }
    });
    root.addEventListener("keydown", (e) => {
      const un = e.target.closest && e.target.closest("[data-pc-unit]");
      if (un && e.key === "Enter" && !TPA.composing(e) && root._pcMore) { root._pcMore.unit(+un.dataset.pcUnit, un.value.trim()); return; }
      const el = e.target.closest && e.target.closest("[data-pc-in]"); if (el && e.key === "Enter" && !TPA.composing(e)) { clearTimeout(timers.get(el.dataset.pcIn)); apply(el); } });
    root.addEventListener("click", (e) => {
      const hd = e.target.closest && e.target.closest("[data-pc-head]");
      if (hd && root.contains(hd) && root._pcMore) { root._pcMore.head(+hd.dataset.pcHi, hd.dataset.pcHead === "1"); return; }
      const dz = e.target.closest && e.target.closest("[data-pc-dec]");
      if (dz && root.contains(dz)) { if (root._pcDec) root._pcDec(+dz.dataset.pcDi, dz.dataset.pcDec === "" ? null : +dz.dataset.pcDec); return; }
      const b = e.target.closest && e.target.closest("[data-pc-q]"); if (!b || !root.contains(b)) return;
      const i = +b.dataset.pcQi, inp = root.querySelector(`[data-pc-in="${i}"]`);
      const v = b.classList.contains("on") ? "" : b.dataset.pcQ;
      if (inp) inp.value = v;
      root._pcSet(i, v);
    });
  }
  /** 描き直しても、打っている欄の焦点と字の位置を保つ（render を呼ぶ前後で） */
  function keepFocus(root, render) {
    const a = document.activeElement, i = a && a.matches && a.matches("[data-pc-in]") && root.contains(a) ? a.dataset.pcIn : null;
    if (i == null && a && a.matches && a.matches("[data-pc-unit]") && root.contains(a)) {        // 単位の欄も、打っている字と焦点を残す
      const u = a.dataset.pcUnit, v = a.value; render(); const b = root.querySelector(`[data-pc-unit="${u}"]`); if (b) { b.value = v; b.focus(); } return;
    }
    const sel = i != null ? [a.selectionStart, a.selectionEnd, a.value] : null;
    render();
    if (i == null) return;
    const b = root.querySelector(`[data-pc-in="${i}"]`);
    if (!b) return;
    if (b.value !== sel[2]) b.value = sel[2];   // 打った字（まだ当てていない字）を残す
    b.focus(); try { b.setSelectionRange(sel[0], sel[1]); } catch (_) { /* 選べない欄 */ }
  }
  /** 覚えた総計を捨てる（絞り込みが替わった: 絞る前の総計を「計算の前」に出さない） */
  const forget = () => raws.clear();
  window.PivotCalc = { html, bind, remember, forget, keepFocus, QUICK, DECS };
})();
