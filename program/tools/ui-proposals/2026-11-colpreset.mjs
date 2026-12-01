// 改良「表示列・変換表の当て方をプリセットとして保存・共有する」（利用者の改良依頼 9。2026-11-27「ダッシュボードのように、変換表の適用や表示列も
// 保存データの共有ができるようにしてほしいです。開発者側で作った標準プリセットを適用したら変換表や表示列のカスタムも適用した状態になるというものが理想です。」）
// の案（回 1 は A〜F。決まり 2026-10-17・合格点 80・最大 3 回）。
//
// 撮る場面（ui-harness.mjs の状態 cp-list 〜 cp-off。この比べのために drill-off の後ろへ足した）:
//   cp-list    … 品質の表「仕掛」に計算列 4 つ（CALC_LAYOUT）を作り、表示列の窓の「まとめて当てる」で変換表 課名（列 設備_課）を当てて保存した一覧
//                （自分でカスタムした形。案の window.__cpList があれば呼ぶ）
//   cp-open    … 案の入口を開いた所（window.__cpOpen。今は「書式 ▾」の面〈共有の書式〉）
//   cp-save    … いまの表示列を名前を付けて置く所（window.__cpSave。今は表示列の窓の「保存した設定・書き出し ▾」〈この PC だけ〉）
//   cp-diff    … 開発者の標準を当てる前の確かめ（window.__cpDiff。今は「表示の設定 ▾」〈初期設定に戻す。差は出ない〉）
//   cp-applied … 当てた直後（window.__cpApplied。今は当てた後の形が無いので一覧のまま）
//   cp-off     … 片付ける（window.__cpOff）
//
//   TPA_UI_EXE=/home/user/LotScope/desktop/target/debug/examples/ui_serve TPA_UI_PROGRAM=<作業場所>/program \
//     node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-11-colpreset.mjs \
//     --from cp-list --states cp-list,cp-open,cp-save,cp-diff,cp-applied,cp-off   （--view 1536x864・--view 1280x720 でも。1 つずつ流す）
//
// プリセットの並び（置き場ごとの行）は、案の頁の中の見本（CP.P）。当てた直後（cp-applied）だけは本物の道で当てる:
//   一覧の部品 window.LotList.formats.apply({columns}, [いまの所]) で、標準の列の並び（CP.STD。18 列）と今の式（計算列・変換表の列）を当てる
//   （共有の書式と同じ道。元に戻すの控えも同じ部品が返す）。
//
// どの案にも入れる直し（COMMON。採点のファイルの common_build）:
//   (1) 窓の側の置き場: 行の部品 src/preset_rows.rs（範囲 me・all・default／★標準／書ける人: 自分・マスタを書ける人・開発者）をそのまま使う。
//       ダッシュボード・セット・集計表の組み方のプリセット・カードの設計と同じ行の形（名前・元・範囲・ログインID・標準・中身・備考）
//   (2) 中身（body）: {columns: 表示列の設定（order・hidden・widths・names・formats・aligns・formulas〈計算列と変換表の conv(…) の式〉・rules・builds・ruleCols），
//       rules: 使っている読み替えルールの中身, conv: 使っている変換表の名前と当てた時の版（食い違いの知らせに使う）, 任意で sorts・arrange・filters・slicer・marks}
//   (3) 元（元の鍵）: 表示列の対象（lotlist:<表>・worklog:<設備>:<表>）。作業実績は設備ごとの表に当てる（設備をまたぐ形は 書式 の「設備を選ぶ」と同じ）
//   (4) 当て方: 自分で作った列（標準に無い計算列）は消さず隠すだけ。当てる前の形は 元に戻す で戻せる（formats.apply の undo と同じ）。
//       開発者の ★ は、まだその表を直していない人には開いたときに当たり、直した人には知らせだけ（勝手に上書きしない）
//   (5) 変換表の食い違い: 中身の conv の名前がマスタに無い・名前が変わった表は、行と当てる前の確かめに「⚠ 変換表『旧課名』がありません」。当てるとその列は空
//   (6) 前の版からの移し方: この PC の「保存した設定」（tpa.lotlist.colPresets.v1）は、初回に「自分だけ」のプリセットへ移す。
//       「表示の設定」の初期設定（ui_defaults）は残し、開発者の ★ が無い表だけに効く

/* ------------------------------------------------------------------ 共通の部品（頁の中で動く。window.CP） */
function lib() {
  if (window.CP) return;
  const CP = (window.CP = { st: "list" });
  CP.esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  CP.keep = (fn, ms = 250) => { const t = () => { try { fn(); } catch (e) { console.warn("案:", e.message); } }; t(); setInterval(t, ms); };
  CP.P = [
    { id: "std", scope: "default", star: true, name: "品質の標準", by: "開発者／PC-01", at: "11/26 17:40", cols: 18, calc: ["重量t", "材調質", "板厚区分"], conv: ["課名", "管理分類"], rules: ["管理区分"], sorts: 1, note: "仕掛の見方。課名・管理分類を当てる" },
    { id: "insp", scope: "all", name: "検査用", by: "品証／PC-07", at: "11/20 09:12", cols: 14, calc: ["板厚区分"], conv: ["課名"], rules: [], sorts: 0 },
    { id: "old", scope: "all", name: "薄板の確認", by: "製造／PC-03", at: "10/02 15:30", cols: 12, calc: ["重量t"], conv: ["旧課名"], missing: ["旧課名"], rules: [], sorts: 0 },
    { id: "mine", scope: "me", name: "自分の見方", by: "自分", at: "11/27 00:50", cols: 45, calc: ["重量t", "材調質", "板厚区分", "寸法"], conv: ["課名"], rules: [], sorts: 0 },
  ];
  CP.ORDER = ["default", "all", "me"];
  CP.STD = ["ロット番号", "発生日", "設備", "設備_課", "不良名", "合金", "調質", "材調質", "板厚", "板厚区分", "板幅", "重量", "重量t", "客先", "工程", "担当", "数量", "備考"];
  CP.sci = (k) => (window.TPA && TPA.scope ? TPA.scope.icon(k) : "");
  CP.sname = (k) => (window.TPA && TPA.scope ? TPA.scope.NAME[k] : k);
  CP.head = (k) => (window.TPA && TPA.scope ? TPA.scope.head(k) : CP.sname(k));
  /** 中身の札（表示列・計算列・変換表・ルール・並べ替え） */
  CP.chips = (p, { short = false } = {}) => `<span class="cp-chips">`
    + `<span class="cp-c" title="出す列の数"><i>列</i>${p.cols}</span>`
    + (p.calc.length ? `<span class="cp-c is-fx" title="計算列: ${CP.esc(p.calc.join("・"))}"><i>ƒx</i>${short ? p.calc.length : CP.esc(p.calc.join("・"))}</span>` : "")
    + (p.conv.length ? `<span class="cp-c is-cv${p.missing ? " is-ng" : ""}" title="変換表の当て方: ${CP.esc(p.conv.join("・"))}"><i>変換表</i>${CP.esc(p.conv.join("・"))}${p.missing ? " ⚠" : ""}</span>` : "")
    + (p.rules.length && !short ? `<span class="cp-c" title="読み替えルール"><i>ルール</i>${CP.esc(p.rules.join("・"))}</span>` : "")
    + (p.sorts && !short ? `<span class="cp-c"><i>並べ替え</i>${p.sorts}</span>` : "") + "</span>";
  CP.star = (p) => (p.star ? `<span class="cp-star" title="★標準: この表を開いたとき、まだ直していない人に当たります">★ 標準</span>` : "");
  CP.miss = (p) => (p.missing ? `<div class="cp-miss">⚠ 変換表「${CP.esc(p.missing.join("・"))}」がマスタにありません。当てるとその列は空になります</div>` : "");
  /** 置き場ごとの行の並び（opts.sel … 選んだ行の id・opts.apply … 当てるボタン・opts.cur … いま当たっている行） */
  CP.groups = ({ sel = "", apply = true, cur = "", meta = true, short = false } = {}) => CP.ORDER.map((k) => {
    const xs = CP.P.filter((p) => p.scope === k); if (!xs.length) return "";
    return `<div class="cp-g"><div class="cp-gh">${CP.head(k)}</div>${xs.map((p) => `<div class="cp-row${p.id === sel ? " is-sel" : ""}${p.id === cur ? " is-cur" : ""}" data-cp-id="${p.id}">`
      + `<div class="cp-rm"><div class="cp-rn"><b>${CP.esc(p.name)}</b>${CP.star(p)}${p.id === cur ? '<span class="cp-on">当てている</span>' : ""}</div>${CP.chips(p, { short })}`
      + (meta ? `<small class="cp-by">${CP.esc(p.by)}・${CP.esc(p.at)}</small>` : "") + CP.miss(p) + "</div>"
      + (apply ? `<button type="button" class="${p.star ? "btn-primary" : "pv-btn"} cp-apply">当てる</button>` : "") + "</div>").join("")}</div>`;
  }).join("");
  /** 置き場の選び（ダッシュボードの名前を付けて保存と同じ 3 枚） */
  CP.scopes = (cur = "all", { compact = false } = {}) => `<div class="cp-scopes${compact ? " is-compact" : ""}">${["me", "all", "default"].map((k) => `<label class="cp-sc${k === cur ? " is-on" : ""}"><input type="radio" name="cpScope"${k === cur ? " checked" : ""}><b>${CP.sci(k)}${CP.sname(k)}</b>`
    + `<small><i>見える</i>${{ me: "この ID にだけ", all: "全員", default: "全員" }[k]}<br><i>直せる</i>${{ me: "自分で", all: "マスタを書ける人", default: "開発者だけ" }[k]}</small></label>`).join("")}</div>`;
  /** 入れる物（いまの表示列から） */
  CP.parts = ({ cols = 2 } = {}) => `<div class="cp-parts" style="--n:${cols}">`
    + [["表示列", "45 列の並び・幅・表示名", true], ["計算列", "重量t・材調質・板厚区分・寸法", true], ["変換表の当て方", "課名 → 設備_課", true], ["読み替えルール", "使っていません", false],
      ["並べ替え・まとめ", "なし", false], ["条件・スライサー", "入れていません", false]]
      .map(([t, s, on]) => `<label class="cp-pt${on ? "" : " is-off"}"><input type="checkbox"${on ? " checked" : ""}><b>${t}</b><small>${s}</small></label>`).join("") + "</div>";
  /** 当てる前の差（いま → 品質の標準） */
  CP.DIFF = [
    ["表示列", [["hide", "隠す 27 列", "検査日・入力日時・長さ・比重 ほか 23（消えません。表示列の窓でいつでも出せます）"], ["same", "出す 18 列", "標準の並び・幅にそろえます"]]],
    ["計算列", [["same", "同じ 3", "重量t・材調質・板厚区分（式が同じ）"], ["add", "足す 1", "管理区分（ルール「管理区分」で作る列）"], ["keep", "残す 1", "寸法（標準に無い自分の列。隠すだけで消しません）"]]],
    ["変換表", [["same", "同じ", "課名 → 設備_課"], ["add", "足す", "管理分類 → 列「管理分類」（変換表 管理分類 11/25 の版）"]]],
    ["そのほか", [["same", "変わらない", "条件・スライサー・色付け（標準に入っていません）"]]],
  ];
  CP.TAG = { add: "＋ 足す", hide: "− 隠す", same: "＝ 同じ", keep: "◇ 残す" };
  CP.diff = ({ compact = false } = {}) => `<div class="cp-diff${compact ? " is-compact" : ""}">${CP.DIFF.map(([g, xs]) => `<div class="cp-dg"><h5>${g}</h5>${xs.map(([k, t, s]) => `<div class="cp-dl is-${k}"><span class="cp-dt">${CP.TAG[k].split(" ")[0]} ${CP.esc(t)}</span><span class="cp-ds">${CP.esc(s)}</span></div>`).join("")}</div>`).join("")}</div>`;
  CP.safe = '<p class="cp-safe">当てる前の見方は「自分の見方（11/27 の前）」として自分だけに残ります。元に戻すでいつでも戻せます</p>';
  /** 浮かぶ面（入口の下・画面の中に収める） */
  CP.pop = (anchor, html, { w = 560, cls = "", up = false, align = "left" } = {}) => {
    document.querySelector(".cp-pop")?.remove();
    const a = typeof anchor === "string" ? document.querySelector(anchor) : anchor; if (!a) return null;
    const b = a.getBoundingClientRect(), el = document.createElement("div");
    el.className = `cp-pop ${cls}`; el.innerHTML = html; el.setAttribute("role", "dialog");
    const W = Math.min(w, innerWidth - 24); el.style.width = W + "px";
    document.body.append(el);
    let left = align === "right" ? b.right - W : b.left; left = Math.max(12, Math.min(innerWidth - W - 12, left));
    el.style.left = left + "px";
    if (up) { el.style.bottom = (innerHeight - b.top + 6) + "px"; el.style.maxHeight = (b.top - 18) + "px"; }
    else { el.style.top = (b.bottom + 6) + "px"; el.style.maxHeight = (innerHeight - b.bottom - 18) + "px"; }
    return el;
  };
  CP.toast = (html, cls = "") => {
    document.querySelector(".cp-toast")?.remove();
    document.body.insertAdjacentHTML("beforeend", `<div class="cp-toast ${cls}" role="status">${html}</div>`);
  };
  /** 本物の道で標準を当てる（共有の書式と同じ一覧の部品） */
  CP.applyStd = () => {
    const F = window.LotList && LotList.formats; if (!F) return;
    const pl = F.places()[0], LC = window.LotListColumns, cur = LC.layoutOf(pl.target);
    const all = [...document.querySelectorAll("#llHead th[data-col]")].map((th) => th.dataset.col);
    const order = CP.STD.filter((c) => all.includes(c) || cur.formulas[c] != null);
    const hidden = all.filter((c) => !order.includes(c));
    CP.undo = F.apply({ columns: { ...cur, order: order.concat(hidden), hidden } }, [pl]).undo;
  };
  CP.off = () => { try { if (CP.undo) window.LotList.formats.undo(CP.undo); } catch (_) { /* 片付けだけ */ } CP.undo = null; };
  CP.css = `
.cp-pop{position:fixed;z-index:3000;display:flex;flex-direction:column;gap:10px;padding:14px 16px;background:var(--surface,#fff);border:1px solid var(--pop-line,#b9ccd4);border-radius:12px;box-shadow:0 12px 32px var(--pop-shadow,rgba(12,34,48,.22));overflow:auto;font-size:13px;color:var(--ink,#1b2733)}
.cp-ph{display:flex;align-items:baseline;gap:10px;flex-wrap:wrap}.cp-ph b{font-size:15px}.cp-ph small{color:var(--muted,#5d6b77);font-size:12px}
.cp-g{display:flex;flex-direction:column;gap:4px}.cp-g+.cp-g{margin-top:4px}
.cp-gh{font-size:12px;color:var(--muted,#5d6b77)}
.cp-gh .tpa-sch b{display:inline-flex;align-items:center;gap:4px;font-size:12.5px;color:var(--ink,#1b2733)}.cp-gh .tpa-sch small{margin-left:8px;font-size:11.5px}
.cp-gh .tpa-sch small i{font-style:normal;font-weight:700;margin-right:3px}
.tpa-sci{width:14px;height:14px;fill:none;stroke:currentColor;stroke-width:1.4}
.cp-row{display:flex;align-items:center;gap:10px;padding:7px 10px;border:1px solid var(--line,#dbe3e9);border-radius:9px;background:var(--surface,#fff)}
.cp-row.is-sel{border-color:#3f6591;box-shadow:inset 3px 0 0 #3f6591;background:#f3f7fc}
.cp-row.is-cur{background:var(--ok-soft,#e3f3ea);border-color:#9fd0b4}
.cp-rm{flex:1;min-width:0;display:flex;flex-direction:column;gap:3px}
.cp-rn{display:flex;align-items:center;gap:8px;min-width:0}.cp-rn b{font-size:13.5px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.cp-star{font-size:11.5px;font-weight:800;color:#7a4b00;background:#fdf0d4;border:1px solid #ecd29a;padding:0 7px;border-radius:999px;white-space:nowrap}
.cp-on{font-size:11.5px;font-weight:800;color:var(--ok-ink,#1c7c4a);background:#fff;border:1px solid #9fd0b4;padding:0 7px;border-radius:999px;white-space:nowrap}
.cp-chips{display:flex;flex-wrap:wrap;gap:4px}
.cp-c{display:inline-flex;align-items:center;gap:4px;padding:0 7px 0 2px;border-radius:999px;background:var(--surface-3,#f4f7f9);border:1px solid var(--line,#dbe3e9);font-size:12px;color:#2c3a46;white-space:nowrap;line-height:20px}
.cp-c i{font-style:normal;font-size:11px;font-weight:800;padding:0 6px;border-radius:999px;background:#e4e9ef;color:#3e4f60}
.cp-c.is-fx i{background:#ece4f7;color:#55358a}.cp-c.is-cv i{background:#dff0ee;color:#1f5f5a}
.cp-c.is-ng{border-color:#e6bcb6;background:#fdeeec;color:#8a2a1c}
.cp-by{font-size:11.5px;color:var(--muted,#5d6b77)}
.cp-miss{font-size:12px;color:#8a2a1c;background:#fdeeec;border-radius:6px;padding:2px 8px}
.cp-row .btn-primary,.cp-row .pv-btn{height:30px;padding:0 14px;white-space:nowrap;flex:none}
.cp-scopes{display:grid;grid-template-columns:repeat(3,1fr);gap:8px}
.cp-sc{display:flex;flex-direction:column;gap:3px;padding:8px 10px;border:1px solid var(--line,#dbe3e9);border-radius:9px;cursor:pointer}
.cp-sc.is-on{border-color:#2f7d78;box-shadow:inset 0 0 0 1px #2f7d78;background:#f1f8f7}
.cp-sc b{display:inline-flex;align-items:center;gap:5px;font-size:13px}.cp-sc input{margin:0 4px 0 0}
.cp-sc small{font-size:11.5px;color:var(--muted,#5d6b77);line-height:1.5;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.cp-sc small i{font-style:normal;font-weight:700;color:#2c3a46;margin-right:3px}
.cp-scopes.is-compact .cp-sc{padding:6px 9px}
.cp-parts{display:grid;grid-template-columns:repeat(var(--n),1fr);gap:4px 12px}
.cp-pt{display:grid;grid-template-columns:auto 1fr;column-gap:6px;align-items:center;font-size:13px}.cp-pt small{grid-column:2;font-size:11.5px;color:var(--muted,#5d6b77);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.cp-pt.is-off b{color:var(--muted,#5d6b77);font-weight:600}
.cp-field{display:flex;flex-direction:column;gap:4px}.cp-field>span{font-size:12px;font-weight:700;color:#3e4f60}
.cp-field input[type=text]{height:32px;padding:0 10px;border:1px solid var(--edit-line,#ecd29a);border-radius:7px;background:var(--edit-field,#fffdf8);font:inherit}
.cp-acts{display:flex;align-items:center;gap:8px;flex-wrap:wrap}.cp-acts .btn-primary,.cp-acts .pv-btn,.cp-acts .btn-ghost{height:32px;padding:0 16px;white-space:nowrap}
.cp-sp{flex:1}
.cp-diff{display:grid;grid-template-columns:1fr 1fr;gap:8px 16px}.cp-diff.is-compact{grid-template-columns:1fr}
.cp-dg h5{margin:0 0 3px;font-size:12.5px;color:#3e4f60}
.cp-dl{display:flex;gap:8px;align-items:baseline;padding:3px 0;border-bottom:1px dashed var(--line-soft,#edf1f4)}
.cp-dt{flex:none;font-size:12px;font-weight:800;padding:0 7px;border-radius:5px;white-space:nowrap}
.cp-ds{font-size:12.5px;color:#2c3a46;min-width:0}
.cp-dl.is-add .cp-dt{background:#e0f3e8;color:#1c6b42}.cp-dl.is-hide .cp-dt{background:#fdecdf;color:#8a4a12}
.cp-dl.is-same .cp-dt{background:#eef2f6;color:#4a5a68}.cp-dl.is-keep .cp-dt{background:#e6effa;color:#2b5a8a}
.cp-safe{margin:0;font-size:12px;color:var(--muted,#5d6b77)}
.cp-toast{position:fixed;right:24px;bottom:24px;z-index:3000;display:flex;align-items:center;gap:12px;max-width:min(720px,calc(100vw - 48px));padding:10px 14px;border-radius:10px;background:#1f2d3a;color:#fff;font-size:13px;box-shadow:0 10px 28px rgba(15,30,50,.3)}
.cp-modal{position:fixed;inset:0;z-index:2990;display:grid;place-items:center;background:rgba(20,34,46,.38)}
.cp-toast b{white-space:nowrap}.cp-toast small{color:#cfd9e3;font-size:12px}
.cp-toast button{height:30px;padding:0 12px;border-radius:7px;border:1px solid #8fa3b5;background:transparent;color:#fff;font:inherit;font-weight:700;white-space:nowrap;cursor:pointer}
.cp-toast button.is-main{background:#e6a52e;border-color:#e6a52e;color:#3a2a00}
`;
  CP.start = (css) => {
    if (window.__cpOn) return false; window.__cpOn = true;
    document.head.append(Object.assign(document.createElement("style"), { textContent: CP.css + (css || "") }));
    window.__cpOff = () => { CP.off(); document.querySelectorAll(".cp-pop,.cp-toast,.cp-band,.cp-modal").forEach((e) => e.remove()); };
    return true;
  };
  /** 入口のボタンを差し替える（一覧の描き直しで消えても戻す） */
  CP.entry = (id, html, title) => { const b = document.getElementById(id); if (b && b.dataset.cp !== html) { b.dataset.cp = html; b.innerHTML = html; if (title) b.title = title; } return b; };
}

/* ------------------------------------------------------------------ A: 「書式 ▾」を広げる（共有の書式に置き場と★を足す。表示列・変換表の当て方は書式の中身の 1 つ） */
function scriptA() {
  const CP = window.CP; if (!CP.start(window.__cpCSS)) return;
  const name = () => (CP.st === "applied" ? '<b class="cpa-n">品質の標準 ★</b>' : '<b class="cpa-n is-none">なし</b>');
  CP.keep(() => CP.entry("llFormatBtn", `書式 ${name()} ▾`, "表示列（計算列・変換表の当て方）・並べ替えなどに名前を付けて置き、当てます。置き場は 自分だけ・全員（共有）・全員の既定"));
  const head = (t, s) => `<div class="cp-ph"><b>${t}</b><small>${s}</small></div>`;
  const list = () => head("書式", "表示列・計算列・変換表の当て方などのまとまり。当てる所: この表（品質・仕掛）") + CP.groups({ cur: CP.st === "applied" ? "std" : "" })
    + `<div class="cp-acts"><button type="button" class="pv-btn" data-cp-save>＋ いまの表示を書式として置く…</button><span class="cp-sp"></span><small class="cp-by">★＝まだ直していない人が開いたときに当たる標準</small></div>`;
  window.__cpOpen = () => { CP.st = "open"; CP.pop("#llFormatBtn", list(), { w: 600, align: "right" }); };
  window.__cpSave = () => {
    CP.pop("#llFormatBtn", head("いまの表示を書式として置く", "同じ置き場に同じ名前があれば上書きします")
      + `<label class="cp-field"><span>名前</span><input type="text" value="品質の標準"></label>`
      + `<div class="cp-field"><span>入れる物</span>${CP.parts()}</div>`
      + `<div class="cp-field"><span>置き場</span>${CP.scopes("default")}</div>`
      + `<label class="cp-pt"><input type="checkbox" checked><b>★ 標準にする</b><small>この表をまだ直していない人が開いたときに当たります</small></label>`
      + `<div class="cp-acts"><button type="button" class="btn-ghost">戻る</button><span class="cp-sp"></span><button type="button" class="btn-primary">「品質の標準」〔全員の既定〕に上書き保存</button></div>`, { w: 600, align: "right" });
  };
  window.__cpDiff = () => {
    CP.pop("#llFormatBtn", head("「品質の標準」を当てる前に", "全員の既定 ★・開発者／PC-01・11/26 17:40") + CP.diff({ compact: true }) + CP.safe
      + `<div class="cp-acts"><button type="button" class="btn-ghost">戻る</button><span class="cp-sp"></span><button type="button" class="btn-primary">この表に当てる</button></div>`, { w: 600, align: "right" });
  };
  window.__cpApplied = () => {
    CP.st = "applied"; CP.applyStd();
    CP.toast(`<b>「品質の標準」を当てました</b><small>出す列 18・隠した列 27。前の見方は「自分の見方（11/27 の前）」に残しました</small><button type="button" class="is-main">元に戻す</button>`);
  };
}
const CSS_A = `
.cpa-n{font-weight:800;margin:0 2px}.cpa-n.is-none{font-weight:600;color:var(--muted,#5d6b77)}
`;

/* ------------------------------------------------------------------ B: 表示列の窓の下の段（「保存した設定・書き出し ▾」をプリセットの選びに替える。当てると下書き） */
function scriptB() {
  const CP = window.CP; if (!CP.start(window.__cpCSS)) return;
  const openWin = async () => {
    if (document.querySelector("#llColumnPanel:not([hidden])")) return;
    document.querySelector("#llColBtn")?.click(); await new Promise((r) => setTimeout(r, 600));
  };
  const foot = (label) => {
    const more = document.querySelector("#lcMore"); if (!more) return null;
    more.innerHTML = `<span class="cpb-k">プリセット</span><b>${label}</b> ▾`;
    more.classList.add("cpb-entry");
    return more;
  };
  CP.keep(() => {
    const b = document.querySelector("#llColBtn"); if (!b) return;
    const tag = CP.st === "applied" ? "品質の標準 ★" : "自分で直した";
    if (!b.querySelector(".cpb-tag")) b.insertAdjacentHTML("beforeend", `<span class="cpb-tag"></span>`);
    b.querySelector(".cpb-tag").textContent = tag;
  });
  const head = (t, s) => `<div class="cp-ph"><b>${t}</b><small>${s}</small></div>`;
  window.__cpOpen = async () => {
    await openWin(); const m = foot("自分で直した");
    CP.pop(m, head("表示列のプリセット", "選ぶと下書きに当たります（保存で確定・閉じれば今のまま）") + CP.groups({ short: true })
      + `<div class="cp-acts"><button type="button" class="pv-btn">＋ 名前を付けて保存…</button><button type="button" class="pv-btn">書き出し…</button><button type="button" class="pv-btn">読み込み…</button></div>`, { w: 560, up: true });
  };
  window.__cpSave = async () => {
    await openWin(); const m = foot("自分で直した");
    CP.pop(m, head("名前を付けて保存", "表示列・計算列・ルール・変換表の当て方（この表 仕掛）")
      + `<label class="cp-field"><span>名前</span><input type="text" value="品質の標準"></label>`
      + `<div class="cp-field"><span>置き場</span>${CP.scopes("default", { compact: true })}</div>`
      + `<label class="cp-pt"><input type="checkbox" checked><b>★ 標準にする</b><small>まだ直していない人が開いたときに当たります</small></label>`
      + `<div class="cp-acts"><span class="cp-sp"></span><button type="button" class="btn-primary">保存</button></div>`, { w: 560, up: true });
  };
  window.__cpDiff = async () => {
    await openWin(); foot("品質の標準 ★（下書き）");
    const list = document.querySelector("#lcList");
    if (list && !document.querySelector(".cpb-band")) {
      list.insertAdjacentHTML("beforebegin", `<div class="cpb-band"><b>下書き: 「品質の標準」を当てた形</b><span class="cp-dt cpb-a">＋ 足す 2</span><span class="cp-dt cpb-h">− 隠す 27</span><span class="cp-dt cpb-k2">◇ 残す 1</span><span class="cp-sp"></span><small>保存で確定・閉じれば今のまま</small></div>`);
      const keep = new Set(CP.STD);
      list.querySelectorAll("li[data-col]").forEach((li) => {
        const c = li.dataset.col, t = c === "寸法" ? ["keep", "◇ 残す"] : keep.has(c) ? null : ["hide", "− 隠す"];
        if (t) { li.classList.add(`cpb-${t[0]}`); li.insertAdjacentHTML("beforeend", `<span class="cpb-mark is-${t[0]}">${t[1]}</span>`); const cb = li.querySelector('input[type="checkbox"]'); if (cb && t[0] === "hide") cb.checked = false; }
      });
      // 足す列は一覧の外（帯の下）に。一覧は隠す・残す列の所まで送る
      list.insertAdjacentHTML("beforebegin", `<div class="cpb-add"><span>＋</span><b>管理区分</b><small>ルール「管理区分」で作る列</small><span class="cpb-mark is-add">＋ 足す</span></div><div class="cpb-add"><span>＋</span><b>管理分類</b><small>変換表 管理分類</small><span class="cpb-mark is-add">＋ 足す</span></div>`);
      list.querySelector('li[data-col="寸法"]')?.scrollIntoView({ block: "start" });
    }
  };
  window.__cpApplied = () => {
    CP.st = "applied"; CP.applyStd();
    CP.toast(`<b>列の設定を保存しました（品質の標準 ★ 全員の既定）</b><small>前の形は「自分の見方」に残しました</small><button type="button" class="is-main">元に戻す</button>`);
  };
}
const CSS_B = `
.cpb-entry{font-weight:600}.cpb-entry b{margin:0 3px}.cpb-k{font-size:12px;color:var(--muted,#5d6b77)}
.cpb-tag{margin-left:6px;font-size:11.5px;font-weight:700;padding:0 7px;border-radius:999px;background:#e6effa;color:#2b5a8a;white-space:nowrap}
.cpb-band{display:flex;align-items:center;gap:8px;margin:0 16px 4px;padding:6px 10px;border:1px solid #ecd29a;border-radius:8px;background:#fff8ea;font-size:12.5px}
.cpb-band small{color:var(--muted,#5d6b77)}
.cpb-a{background:#e0f3e8;color:#1c6b42}.cpb-h{background:#fdecdf;color:#8a4a12}.cpb-k2{background:#e6effa;color:#2b5a8a}
.cpb-mark{margin-left:auto;font-size:11.5px;font-weight:800;padding:0 7px;border-radius:5px;white-space:nowrap}
.cpb-mark.is-hide{background:#fdecdf;color:#8a4a12}.cpb-mark.is-keep{background:#e6effa;color:#2b5a8a}.cpb-mark.is-add{background:#e0f3e8;color:#1c6b42}
#lcList li.cpb-hide{opacity:.62}
#lcList li.cpb-hide,#lcList li.cpb-keep{position:relative}
#lcList li .cpb-mark{position:absolute;left:39%;top:50%;transform:translateY(-50%)}
.cpb-add{display:flex;align-items:center;gap:8px;padding:6px 12px 6px 18px;background:#f1faf4;border-bottom:1px solid #d7eedf;font-size:13px}
.cpb-add>span:first-child{font-weight:800;color:#1c6b42}.cpb-add small{color:var(--muted,#5d6b77)}
`;

/* ------------------------------------------------------------------ C: 道具の行の「プリセット ▾」を 1 つの入口に（書式・表示の設定をまとめ、部品を選んで当てる） */
function scriptC() {
  const CP = window.CP; if (!CP.start(window.__cpCSS)) return;
  CP.keep(() => {
    const nm = document.querySelector("#llPresetName"); if (nm) nm.textContent = CP.st === "applied" ? "品質の標準 ★" : "自分で直した";
    const k = document.querySelector("#llPresetBtn .fb-preset-key"); if (k) k.textContent = "プリセット";
    document.querySelectorAll("#llFormatBtn,#llProfileBtn").forEach((b) => { b.style.display = "none"; });
  });
  const left = (sel) => `<div class="cpc-l"><div class="cp-ph"><b>プリセット</b><small>表示列・変換表の当て方・条件などのまとまり（この表 仕掛）</small></div>${CP.groups({ sel, apply: false, short: true, meta: false })}`
    + `<div class="cp-acts"><button type="button" class="pv-btn">＋ いまの形を保存…</button><button type="button" class="btn-ghost">書き出し・読み込み…</button></div></div>`;
  const detail = (body) => `<div class="cpc-r">${body}</div>`;
  const parts = `<div class="cp-field"><span>当てる物（選んだ部品だけ当てます）</span><div class="cp-parts" style="--n:1">${[["表示列", "18 列の並び・幅・表示名", true], ["計算列", "重量t・材調質・板厚区分", true], ["読み替えルール", "管理区分", true], ["変換表の当て方", "課名・管理分類", true], ["並べ替え", "発生日の新しい順", true], ["条件・スライサー", "入っていません", false]]
    .map(([t, s, on]) => `<label class="cp-pt${on ? "" : " is-off"}"><input type="checkbox"${on ? " checked" : ""}${on ? "" : " disabled"}><b>${t}</b><small>${s}</small></label>`).join("")}</div></div>`;
  const top = `<div class="cp-ph"><b>品質の標準</b><span class="cp-star">★ 標準</span><small>${CP.sci("default")} 全員の既定・開発者／PC-01・11/26 17:40</small></div>`;
  window.__cpOpen = () => CP.pop("#llPresetBtn", left("std") + detail(top + parts + `<div class="cp-acts"><button type="button" class="pv-btn">差を見る</button><span class="cp-sp"></span><button type="button" class="btn-primary">当てる</button></div>`), { w: 900, cls: "cpc" });
  window.__cpSave = () => CP.pop("#llPresetBtn", left("") + detail(`<div class="cp-ph"><b>いまの形を保存</b><small>同じ置き場に同じ名前があれば上書きします</small></div>`
    + `<label class="cp-field"><span>名前</span><input type="text" value="品質の標準"></label><div class="cp-field"><span>入れる物</span>${CP.parts({ cols: 2 })}</div>`
    + `<div class="cp-field"><span>置き場</span>${CP.scopes("default", { compact: true })}</div><label class="cp-pt"><input type="checkbox" checked><b>★ 標準にする</b><small>まだ直していない人が開いたときに当たります</small></label>`
    + `<div class="cp-acts"><span class="cp-sp"></span><button type="button" class="btn-primary">保存</button></div>`), { w: 900, cls: "cpc" });
  window.__cpDiff = () => CP.pop("#llPresetBtn", left("std") + detail(top + `<div class="cp-field"><span>当てると変わること（いま → 品質の標準）</span>${CP.diff({ compact: true })}</div>` + CP.safe
    + `<div class="cp-acts"><button type="button" class="btn-ghost">当てる物を選ぶ</button><span class="cp-sp"></span><button type="button" class="btn-primary">当てる</button></div>`), { w: 900, cls: "cpc" });
  window.__cpApplied = () => {
    CP.st = "applied"; CP.applyStd();
    CP.toast(`<b>「品質の標準」を当てました</b><small>表示列・計算列・ルール・変換表・並べ替え。前の形は「自分の見方（11/27 の前）」に</small><button type="button" class="is-main">元に戻す</button>`);
  };
}
const CSS_C = `
.cp-pop.cpc{flex-direction:row;gap:0;padding:0}
.cpc-l{flex:0 0 46%;display:flex;flex-direction:column;gap:8px;padding:14px 14px;border-right:1px solid var(--line,#dbe3e9);min-width:0}
.cpc-r{flex:1;display:flex;flex-direction:column;gap:10px;padding:14px 16px;min-width:0;background:var(--surface-1,#fbfcfd)}
.cpc .cp-row{padding:6px 9px}
`;

/* ------------------------------------------------------------------ D: 標準があることを一覧の頭の帯で知らせる（推奨アップデートと同じ形。差を見てから当てる） */
function scriptD() {
  const CP = window.CP; if (!CP.start(window.__cpCSS)) return;
  const band = (html, cls = "") => {
    const st = document.querySelector("#listScreen .ll-status") || document.querySelector(".ll-status"); if (!st) return;
    let b = document.querySelector(".cp-band"); if (!b) { st.insertAdjacentHTML("beforebegin", '<div class="cp-band"></div>'); b = document.querySelector(".cp-band"); }
    if (b.dataset.k !== html) { b.dataset.k = html; b.innerHTML = html; b.className = `cp-band ${cls}`; }
  };
  const NOTE = `<span class="cpd-ic" aria-hidden="true">★</span><div class="cpd-t"><b>開発者の標準「品質の標準」があります</b><small>${CP.sci("default")} 全員の既定・11/26 17:40 更新。いまの表示とは 列・計算列・変換表 が違います</small></div>`;
  CP.keep(() => {
    if (CP.st === "applied") band(`<span class="cpd-ic is-ok" aria-hidden="true">✓</span><div class="cpd-t"><b>「品質の標準」を当てました</b><small>当てる前の見方は「自分の見方（11/27 の前）」として自分だけに残しました</small></div><span class="cp-sp"></span><button type="button" class="pv-btn">元に戻す</button><button type="button" class="btn-ghost">閉じる</button>`, "is-ok");
    else if (CP.st === "open") band(NOTE + `<span class="cp-sp"></span><button type="button" class="btn-ghost">あとで</button><button type="button" class="btn-primary">当てる</button>`
      + `<div class="cpd-sum">${CP.diff()}</div>`, "is-open");
    else band(NOTE + `<span class="cp-sp"></span><button type="button" class="btn-ghost">あとで</button><button type="button" class="btn-primary">差を見て当てる…</button>`);
  });
  window.__cpOpen = () => { CP.st = "open"; };
  window.__cpSave = async () => {
    CP.st = "list";
    document.querySelector("#llColBtn")?.click(); await new Promise((r) => setTimeout(r, 600));
    const s = document.querySelector("#lcSave"); if (!s) return;
    s.textContent = "保存 ▾";
    CP.pop(s, `<div class="cp-ph"><b>保存の行き先</b><small>表示列・計算列・ルール・変換表の当て方</small></div>`
      + `<button type="button" class="cpd-mi is-on"><b>${CP.sci("me")} この PC の表示に保存</b><small>今までの「保存」と同じ（自分の見方）</small></button>`
      + `<button type="button" class="cpd-mi"><b>${CP.sci("all")} 全員（共有）に名前を付けて置く…</b><small>マスタを書ける人</small></button>`
      + `<button type="button" class="cpd-mi"><b>${CP.sci("default")} 全員の既定 ★ として配る…</b><small>開発者だけ。まだ直していない人に当たり、直した人には帯で知らせます</small></button>`, { w: 440, up: true, align: "right" });
  };
  window.__cpDiff = () => {
    CP.st = "list";
    document.body.insertAdjacentHTML("beforeend", `<div class="cp-modal"><div class="cpd-win" role="dialog"><div class="cp-ph"><b>「品質の標準」を当てる前に</b><small>${CP.sci("default")} 全員の既定・開発者／PC-01・11/26 17:40</small></div>`
      + `<div class="cpd-cols"><div><h5>いま（自分で直した）</h5>${CP.chips(CP.P[3])}</div><div class="cpd-arrow">→</div><div><h5>品質の標準 ★</h5>${CP.chips(CP.P[0])}</div></div>`
      + CP.diff() + CP.safe + `<div class="cp-acts"><button type="button" class="btn-ghost">やめる</button><span class="cp-sp"></span><button type="button" class="btn-primary">当てる</button></div></div></div>`);
  };
  window.__cpApplied = () => { document.querySelector(".cp-modal")?.remove(); CP.st = "applied"; CP.applyStd(); };
}
const CSS_D = `
.cp-band{display:flex;align-items:center;flex-wrap:wrap;gap:8px 12px;margin:0 0 8px;padding:8px 14px;border:1px solid #ecd29a;border-left:4px solid #e6a52e;border-radius:9px;background:#fff8ea;font-size:13px}
.cp-band.is-ok{border-color:#9fd0b4;border-left-color:#1f7a4d;background:#eef8f2}
.cp-band .btn-primary,.cp-band .pv-btn,.cp-band .btn-ghost{height:30px;padding:0 14px;white-space:nowrap}
.cpd-ic{display:inline-grid;place-items:center;width:24px;height:24px;border-radius:50%;background:#e6a52e;color:#3a2a00;font-weight:800;flex:none}.cpd-ic.is-ok{background:#1f7a4d;color:#fff}
.cpd-t{display:flex;flex-direction:column;min-width:0}.cpd-t small{display:inline-flex;align-items:center;gap:4px;color:var(--muted,#5d6b77);font-size:12px}
.cpd-sum{flex:1 1 100%;padding-top:6px;border-top:1px dashed #ecd29a}
.cpd-mi{display:flex;flex-direction:column;align-items:flex-start;gap:2px;padding:8px 10px;border:1px solid var(--line,#dbe3e9);border-radius:8px;background:#fff;font:inherit;text-align:left;cursor:pointer}
.cpd-mi b{display:inline-flex;align-items:center;gap:5px}.cpd-mi small{color:var(--muted,#5d6b77);font-size:12px}.cpd-mi.is-on{border-color:#3f6591;background:#f3f7fc}
.cpd-win{width:min(820px,calc(100vw - 32px));max-height:calc(100vh - 32px);overflow:auto;display:flex;flex-direction:column;gap:12px;padding:18px 20px;border-radius:12px;background:#fff;box-shadow:0 18px 48px rgba(12,34,48,.3);font-size:13px}
.cpd-cols{display:grid;grid-template-columns:1fr auto 1fr;gap:12px;align-items:center}.cpd-cols h5{margin:0 0 4px;font-size:12.5px}.cpd-arrow{font-size:20px;color:var(--muted,#5d6b77)}
`;

/* ------------------------------------------------------------------ E: 見方のプリセットの窓（左に置き場ごとの並び・右に中身と差。入口は道具の行の「表示の設定 ▾」を「見方 ▾」に） */
function scriptE() {
  const CP = window.CP; if (!CP.start(window.__cpCSS)) return;
  CP.keep(() => CP.entry("llProfileBtn", `見方 ${CP.st === "applied" ? "<b>品質の標準 ★</b>" : ""} ▾`, "表示列・変換表の当て方のプリセットを選ぶ・置く・書き出す"));
  const tbl = `<div class="cpe-tabs"><button type="button" class="is-on">中身</button><button type="button">当てると変わること</button></div>`;
  const content = `<div class="cpe-sec"><h5>表示列 18 列</h5><div class="cpe-cols">${CP.STD.map((c) => `<span>${CP.esc(c)}</span>`).join("")}</div></div>`
    + `<div class="cpe-sec"><h5>計算列・ルール</h5><table class="cpe-t"><tr><th>列</th><th>作り方</th></tr><tr><td>重量t</td><td>[重量]/1000</td></tr><tr><td>材調質</td><td>concat([合金], "-", [調質])</td></tr><tr><td>板厚区分</td><td>if([板厚]&gt;=1, "厚", "薄")</td></tr><tr><td>管理区分</td><td>ルール「管理区分」</td></tr></table></div>`
    + `<div class="cpe-sec"><h5>変換表の当て方</h5><table class="cpe-t"><tr><th>変換表</th><th>当てる列</th><th>マスタ</th></tr><tr><td>課名</td><td>設備 → 設備_課</td><td class="is-ok">✓ あります</td></tr><tr><td>管理分類</td><td>列を足す: 管理分類</td><td class="is-ok">✓ 11/25 の版</td></tr></table></div>`;
  const win = (sel, right) => {
    document.querySelector(".cp-modal")?.remove();
    document.body.insertAdjacentHTML("beforeend", `<div class="cp-modal"><div class="cpe-win" role="dialog"><div class="cpe-h"><b>見方のプリセット</b><small>品質・仕掛の表</small><span class="cp-sp"></span><button type="button" class="cpe-x" aria-label="閉じる">×</button></div>`
      + `<div class="cpe-body"><div class="cpe-l">${CP.groups({ sel, apply: false, short: true, meta: false })}<div class="cp-acts"><button type="button" class="pv-btn">＋ いまの見方を置く…</button></div><div class="cp-acts"><button type="button" class="btn-ghost">書き出し…</button><button type="button" class="btn-ghost">読み込み…</button></div></div>`
      + `<div class="cpe-r">${right}</div></div></div></div>`);
  };
  const top = `<div class="cp-ph"><b>品質の標準</b><span class="cp-star">★ 標準</span><small>${CP.sci("default")} 全員の既定・開発者／PC-01・11/26 17:40</small></div>`;
  const acts = `<div class="cp-acts cpe-foot"><button type="button" class="pv-btn">複製して直す</button><span class="cp-sp"></span><button type="button" class="btn-primary">この表に当てる</button></div>`;
  window.__cpOpen = () => win("std", top + tbl + `<div class="cpe-scroll">${content}</div>` + acts);
  window.__cpSave = () => win("", `<div class="cp-ph"><b>いまの見方を置く</b><small>同じ置き場に同じ名前があれば上書きします</small></div><label class="cp-field"><span>名前</span><input type="text" value="品質の標準"></label>`
    + `<div class="cp-field"><span>入れる物</span>${CP.parts()}</div><div class="cp-field"><span>置き場</span>${CP.scopes("default")}</div>`
    + `<label class="cp-pt"><input type="checkbox" checked><b>★ 標準にする</b><small>まだ直していない人が開いたときに当たります</small></label><div class="cp-acts cpe-foot"><span class="cp-sp"></span><button type="button" class="btn-primary">置く</button></div>`);
  window.__cpDiff = () => win("std", top + tbl.replace('class="is-on">中身', '>中身').replace('<button type="button">当てると変わること', '<button type="button" class="is-on">当てると変わること') + `<div class="cpe-scroll">${CP.diff({ compact: true })}${CP.safe}</div>` + acts);
  window.__cpApplied = () => {
    document.querySelector(".cp-modal")?.remove(); CP.st = "applied"; CP.applyStd();
    CP.toast(`<b>「品質の標準」を当てました</b><small>前の見方は「自分の見方（11/27 の前）」に残しました</small><button type="button" class="is-main">元に戻す</button><button type="button">見方の窓</button>`);
  };
}
const CSS_E = `
.cpe-win{width:min(1080px,calc(100vw - 32px));height:min(680px,calc(100vh - 32px));display:flex;flex-direction:column;border-radius:12px;background:#fff;box-shadow:0 18px 48px rgba(12,34,48,.3);font-size:13px;overflow:hidden}
.cpe-h{display:flex;align-items:baseline;gap:10px;padding:12px 18px;background:#1f3a52;color:#fff}.cpe-h b{font-size:16px}.cpe-h small{color:#cfd9e3}
.cpe-x{width:30px;height:30px;border-radius:50%;border:1px solid rgba(255,255,255,.45);background:transparent;color:#fff;font-size:16px;align-self:center}
.cpe-body{flex:1;display:flex;min-height:0}
.cpe-l{flex:0 0 380px;display:flex;flex-direction:column;gap:8px;padding:12px 14px;border-right:1px solid var(--line,#dbe3e9);overflow:auto}
.cpe-r{flex:1;display:flex;flex-direction:column;gap:10px;padding:14px 18px;min-width:0;min-height:0}
.cpe-scroll{flex:1;min-height:0;overflow:auto;display:flex;flex-direction:column;gap:12px}
.cpe-tabs{display:flex;gap:4px;border-bottom:1px solid var(--line,#dbe3e9)}.cpe-tabs button{height:30px;padding:0 14px;border:0;border-bottom:2px solid transparent;background:none;font:inherit;font-weight:700;color:var(--muted,#5d6b77)}
.cpe-tabs button.is-on{color:#1f3a52;border-bottom-color:#e6a52e}
.cpe-sec h5{margin:0 0 6px;font-size:12.5px}
.cpe-cols{display:flex;flex-wrap:wrap;gap:4px}.cpe-cols span{padding:1px 8px;border-radius:6px;background:var(--surface-3,#f4f7f9);border:1px solid var(--line,#dbe3e9);font-size:12px}
.cpe-t{border-collapse:collapse;width:100%;font-size:12.5px}.cpe-t th,.cpe-t td{padding:4px 8px;border-bottom:1px solid var(--line-soft,#edf1f4);text-align:left}.cpe-t th{background:var(--surface-3,#f4f7f9);font-size:12px}
.cpe-t td.is-ok{color:var(--ok-ink,#1c7c4a);font-weight:700}
.cpe-foot{border-top:1px solid var(--line,#dbe3e9);padding-top:10px}
`;

/* ------------------------------------------------------------------ F: 表の選びの横の札（見方は表ごと。札に今の見方と「変更あり」、押すと小さな面） */
function scriptF() {
  const CP = window.CP; if (!CP.start(window.__cpCSS)) return;
  CP.keep(() => {
    const tp = document.querySelector(".ll-tablepick"); if (!tp) return;
    let b = document.querySelector(".cpf-chip");
    if (!b) { tp.insertAdjacentHTML("afterend", '<button type="button" class="cpf-chip"></button>'); b = document.querySelector(".cpf-chip"); }
    const html = CP.st === "applied" ? `<span class="cpf-k">見方</span><b>品質の標準</b><span class="cpf-s">★ 全員の既定</span> ▾`
      : `<span class="cpf-k">見方</span><b>自分で直した</b><span class="cpf-d" title="★標準「品質の標準」と違います">標準と違う</span> ▾`;
    if (b.dataset.k !== html) { b.dataset.k = html; b.innerHTML = html; }
    let u = document.querySelector(".cpf-undo");
    if (CP.st === "applied" && !u) b.insertAdjacentHTML("afterend", '<button type="button" class="cpf-undo" title="当てる前の見方へ戻します">↶ 元に戻す</button>');
  });
  const head = (t, s) => `<div class="cp-ph"><b>${t}</b><small>${s}</small></div>`;
  window.__cpOpen = () => CP.pop(".cpf-chip", head("この表（仕掛）の見方", "表示列・計算列・変換表の当て方のまとまり") + CP.groups({ short: true, meta: false })
    + `<div class="cp-acts"><button type="button" class="pv-btn">＋ いまの見方を名前を付けて置く…</button><span class="cp-sp"></span><button type="button" class="btn-ghost">書き出し・読み込み</button></div>`, { w: 520 });
  window.__cpSave = () => CP.pop(".cpf-chip", head("いまの見方を置く", "同じ置き場に同じ名前があれば上書き") + `<label class="cp-field"><span>名前</span><input type="text" value="品質の標準"></label>`
    + `<div class="cp-field"><span>置き場</span>${CP.scopes("default", { compact: true })}</div><label class="cp-pt"><input type="checkbox" checked><b>★ 標準にする</b><small>まだ直していない人が開いたときに当たります</small></label>`
    + `<div class="cp-acts"><button type="button" class="btn-ghost">戻る</button><span class="cp-sp"></span><button type="button" class="btn-primary">置く</button></div>`, { w: 520 });
  window.__cpDiff = () => CP.pop(".cpf-chip", head("「品質の標準」★ を当てる", "全員の既定・開発者／PC-01・11/26") + CP.diff({ compact: true }) + CP.safe
    + `<div class="cp-acts"><button type="button" class="btn-ghost">戻る</button><span class="cp-sp"></span><button type="button" class="btn-primary">当てる</button></div>`, { w: 520 });
  window.__cpApplied = () => { CP.st = "applied"; CP.applyStd(); };
}
const CSS_F = `
.cpf-chip{display:inline-flex;align-items:center;gap:6px;height:30px;padding:0 10px;border:1px solid var(--line,#dbe3e9);border-radius:8px;background:#fff;font:inherit;font-size:13px;white-space:nowrap;cursor:pointer}
.cpf-k{font-size:12px;color:var(--muted,#5d6b77)}
.cpf-d{font-size:11.5px;font-weight:800;padding:0 7px;border-radius:999px;background:#fff1d6;color:#7a4b00;border:1px solid #ecd29a}
.cpf-s{font-size:11.5px;font-weight:800;padding:0 7px;border-radius:999px;background:#fdf0d4;color:#7a4b00}
.cpf-undo{height:30px;padding:0 10px;border:1px solid var(--line,#dbe3e9);border-radius:8px;background:#fff;font:inherit;font-size:12.5px;font-weight:700;white-space:nowrap;cursor:pointer}
`;

/* ================================================================== 2 回目（G〜K）
   どの案も（1 回目の採点の advice の (a)〜(f)）:
   - 入口は 2 つ: 今の「プリセット ▾」（登録した条件・保存した見方。中身は今のまま）と、新しい「見方 ▾」（「書式 ▾」と「表示の設定 ▾」を寄せる）。
     面の頭に何が入るかを 1 行（見方: 表示列・計算列・ルール・変換表の当て方・並べ替え。条件は「プリセット」）
   - 外した物の行き先を面の下の段に見せる: 「当てる所」（共有の書式の この設備／設備を選ぶ）・「書き出し・読み込み ▾」（表示の設定の 書き出し・読み込み・初期設定に戻す）。
     「今の表示を初期設定にする」は 保存の「全員の既定 ★」（新しく入れた PC の初期設定にもなる）
   - 持ち越し: E の「中身」・D の「いま → 標準」の左右・A の保存（置き場の 3 枚・★・〔全員の既定〕に上書き保存）・差の書き方・赤の ⚠・F の「標準と違う」（道具の行へ）
   - 右下の知らせは 1 段（短い字・折り返さない）。全員（共有）の物も★も 2 手以内（見方 ▾ → 行の 当てる）
   ================================================================== */
function lib2() {
  const CP = window.CP; if (!CP || CP.v2) return; CP.v2 = true;
  // 差の言葉を短く（1 回目の採点: 説明の折り返し）。1 回目の案（A〜F）は lib2 を読まないので変わらない
  CP.DIFF[0][1][0][2] = "検査日・入力日時・長さ・比重 ほか 23（消えません）";
  CP.DIFF[1][1][2][2] = "寸法（標準に無い自分の列。消しません）";
  CP.DIFF[2][1][1][2] = "管理分類 → 列「管理分類」（11/25 の版）";
  CP.DIFF[3][1][0][2] = "条件・スライサー・色付け";
  CP.safe = '<p class="cp-safe">当てる前の見方は自分だけに残ります（元に戻すで戻せます）</p>';
  CP.HEAD = (t = "見方") => `<div class="cv-head"><b>${t}</b><small>表示列・計算列・ルール・変換表の当て方・並べ替えのまとまり。条件は「プリセット」へ</small></div>`;
  /** 道具の行の入口「見方 ▾」（「書式 ▾」「表示の設定 ▾」を外し、表示列の後ろに置く） */
  CP.entry2 = ({ badge = true } = {}) => {
    document.querySelectorAll("#llFormatBtn,#llProfileBtn").forEach((b) => { b.style.display = "none"; });
    const col = document.querySelector("#llColBtn"); if (!col) return null;
    let b = document.querySelector("#cpViewBtn");
    if (!b) { col.insertAdjacentHTML("afterend", '<button type="button" id="cpViewBtn" class="cv-entry" aria-haspopup="dialog"></button>'); b = document.querySelector("#cpViewBtn"); }
    const html = CP.st === "applied" ? `<span class="cv-k">見方</span><b>品質の標準</b><span class="cv-s">★</span><i aria-hidden="true">▾</i>`
      : `<span class="cv-k">見方</span><b>自分で直した</b>${badge ? '<span class="cv-d" title="開発者の標準「品質の標準」★ と違います">標準と違う</span>' : ""}<i aria-hidden="true">▾</i>`;
    if (b.dataset.k !== html) { b.dataset.k = html; b.innerHTML = html; b.title = "表示列・計算列・ルール・変換表の当て方・並べ替えのまとまり（見方）を選ぶ・当てる・置く。前の「書式」と「表示の設定」"; }
    return b;
  };
  /** 面の下の段（外した物の行き先） */
  CP.foot2 = (save = true) => `<div class="cv-foot"><label class="cv-to" title="作業実績では、ほかの設備にもまとめて当てられます（前の「書式」の 設備を選ぶ）">当てる所<select><option>この表（品質・仕掛）</option><option>表・設備を選ぶ…</option></select></label>`
    + `<span class="cp-sp"></span><button type="button" class="btn-ghost" title="書き出し…・読み込み…・初期設定に戻す（前の「表示の設定」）">書き出し・読み込み ▾</button>`
    + (save ? '<button type="button" class="pv-btn">＋ いまの見方を置く…</button>' : "") + "</div>";
  /** いま → 標準 の左右 */
  CP.compare = () => `<div class="cv-cmp"><div><h5>いま（自分で直した）</h5>${CP.chips(CP.P[3])}</div><span class="cv-arrow" aria-hidden="true">→</span><div><h5>品質の標準 ★</h5>${CP.chips(CP.P[0])}</div></div>`;
  /** 中身（表示列の札・計算列とルールの式・変換表の当て方とマスタ） */
  CP.content = () => `<div class="cpe-sec"><h5>表示列 18 列</h5><div class="cpe-cols">${CP.STD.map((c) => `<span>${CP.esc(c)}</span>`).join("")}</div></div>`
    + `<div class="cpe-sec"><h5>計算列・ルール</h5><table class="cpe-t"><tr><th>列</th><th>作り方</th></tr><tr><td>重量t</td><td>[重量]/1000</td></tr><tr><td>材調質</td><td>concat([合金], "-", [調質])</td></tr><tr><td>板厚区分</td><td>if([板厚]&gt;=1, "厚", "薄")</td></tr><tr><td>管理区分</td><td>ルール「管理区分」</td></tr></table></div>`
    + `<div class="cpe-sec"><h5>変換表の当て方</h5><table class="cpe-t"><tr><th>変換表</th><th>当てる列</th><th>マスタ</th></tr><tr><td>課名</td><td>設備 → 設備_課</td><td class="is-ok">✓ あります</td></tr><tr><td>管理分類</td><td>列を足す: 管理分類</td><td class="is-ok">✓ 11/25 の版</td></tr></table></div>`;
  CP.tabs2 = (on) => `<div class="cpe-tabs">${[["c", "中身"], ["d", "当てると変わること"]].map(([k, t]) => `<button type="button"${k === on ? ' class="is-on"' : ""}>${t}</button>`).join("")}</div>`;
  CP.top2 = () => `<div class="cp-ph"><b>品質の標準</b><span class="cp-star">★ 標準</span><small>${CP.sci("default")} 全員の既定・開発者／PC-01・11/26 17:40</small></div>`;
  /** 保存（A の形。ダッシュボードの名前を付けて保存と同じ言葉） */
  CP.saveForm = ({ cols = 2 } = {}) => `<div class="cp-ph"><b>いまの見方を置く</b><small>同じ置き場に同じ名前があれば上書きします</small></div>`
    + `<label class="cp-field"><span>名前</span><input type="text" value="品質の標準"></label><div class="cp-field"><span>入れる物</span>${CP.parts({ cols })}</div>`
    + `<div class="cp-field"><span>置き場</span>${CP.scopes("default")}</div>`
    + `<label class="cp-pt"><input type="checkbox" checked><b>★ 標準にする</b><small>まだ直していない人と、新しく入れた PC に当たります</small></label>`
    + `<div class="cp-acts"><span class="cp-sp"></span><button type="button" class="btn-primary">「品質の標準」〔全員の既定〕に上書き保存</button></div>`;
  /** 右下の知らせ（1 段） */
  CP.toast2 = () => CP.toast(`<b>「品質の標準」を当てました</b><small>前の見方は自分だけに残しました</small><button type="button" class="is-main">元に戻す</button>`, "is-one");
  CP.css2 = `
.cv-entry{display:inline-flex!important;align-items:center;gap:6px;white-space:nowrap}
.cv-entry .cv-k{font-size:12px;color:var(--muted,#5d6b77)}.cv-entry b{font-weight:800}.cv-entry i{font-style:normal;font-size:11px}
.cv-d{font-size:11.5px;font-weight:800;padding:0 7px;border-radius:999px;background:#fff1d6;color:#7a4b00;border:1px solid #ecd29a;line-height:18px}
.cv-s{font-size:12px;font-weight:800;color:#7a4b00}
.cv-head{display:flex;flex-direction:column;gap:2px}.cv-head b{font-size:15px}.cv-head small{font-size:12px;color:var(--muted,#5d6b77)}
.cv-foot{display:flex;align-items:center;gap:8px;flex-wrap:wrap;padding-top:10px;border-top:1px solid var(--line,#dbe3e9)}
.cv-foot .btn-ghost,.cv-foot .pv-btn{height:30px;padding:0 12px;white-space:nowrap}
.cv-to{display:inline-flex;align-items:center;gap:6px;font-size:12px;font-weight:700;color:#3e4f60;white-space:nowrap}.cv-to select{height:30px;font:inherit;font-weight:600}
.cv-cmp{display:grid;grid-template-columns:1fr auto 1fr;gap:10px;align-items:center;padding:8px 10px;border-radius:9px;background:var(--surface-3,#f4f7f9)}
.cv-cmp h5{margin:0 0 4px;font-size:12.5px}.cv-arrow{font-size:20px;color:var(--muted,#5d6b77)}
.cp-toast.is-one{white-space:nowrap;max-width:none}.cp-toast.is-one small{white-space:nowrap}
.cpe-tabs{display:flex;gap:4px;border-bottom:1px solid var(--line,#dbe3e9)}.cpe-tabs button{height:30px;padding:0 14px;border:0;border-bottom:2px solid transparent;background:none;font:inherit;font-weight:700;color:var(--muted,#5d6b77)}
.cpe-tabs button.is-on{color:#1f3a52;border-bottom-color:#e6a52e}
.cpe-sec h5{margin:0 0 6px;font-size:12.5px}
.cpe-cols{display:flex;flex-wrap:wrap;gap:4px}.cpe-cols span{padding:1px 8px;border-radius:6px;background:var(--surface-3,#f4f7f9);border:1px solid var(--line,#dbe3e9);font-size:12px;white-space:nowrap}
.cpe-t{border-collapse:collapse;width:100%;font-size:12.5px}.cpe-t th,.cpe-t td{padding:4px 8px;border-bottom:1px solid var(--line-soft,#edf1f4);text-align:left}.cpe-t th{background:var(--surface-3,#f4f7f9);font-size:12px}
.cpe-t td.is-ok{color:var(--ok-ink,#1c7c4a);font-weight:700}
`;
}

/* ------------------------------------------------------------------ G: 「見方 ▾」→ 窓（E の窓を中身に合わせた高さに。左の行に 当てる・右に 中身｜当てると変わること） */
function scriptG() {
  const CP = window.CP; if (!CP.start(window.__cpCSS + CP.css2)) return;
  CP.keep(() => CP.entry2());
  const win = (sel, right) => {
    document.querySelector(".cp-modal")?.remove();
    document.body.insertAdjacentHTML("beforeend", `<div class="cp-modal"><div class="cpg-win" role="dialog"><div class="cpg-h">${CP.HEAD("見方（品質・仕掛の表）")}<span class="cp-sp"></span><button type="button" class="cpe-x" aria-label="閉じる">×</button></div>`
      + `<div class="cpg-body"><div class="cpg-l">${CP.groups({ sel, short: true, meta: false })}</div><div class="cpg-r">${right}</div></div>${CP.foot2()}</div></div>`);
  };
  const acts = `<div class="cp-acts"><button type="button" class="pv-btn">複製して直す</button><span class="cp-sp"></span><button type="button" class="btn-primary">この表に当てる</button></div>`;
  window.__cpOpen = () => win("std", CP.top2() + CP.tabs2("c") + `<div class="cpg-sc">${CP.content()}</div>` + acts);
  window.__cpSave = () => win("", CP.saveForm());
  window.__cpDiff = () => win("std", CP.top2() + CP.tabs2("d") + `<div class="cpg-sc">${CP.compare()}${CP.diff()}${CP.safe}</div>` + acts);
  window.__cpApplied = () => { document.querySelector(".cp-modal")?.remove(); CP.st = "applied"; CP.applyStd(); CP.toast2(); };
}
const CSS_G = `
.cpg-win{width:min(1100px,calc(100vw - 32px));max-height:calc(100vh - 32px);display:flex;flex-direction:column;gap:0;border-radius:12px;background:#fff;box-shadow:0 18px 48px rgba(12,34,48,.3);font-size:13px;overflow:hidden}
.cpg-h{display:flex;align-items:center;gap:10px;padding:12px 18px;background:#1f3a52;color:#fff}.cpg-h .cv-head small{color:#cfd9e3}
.cpe-x{width:30px;height:30px;border-radius:50%;border:1px solid rgba(255,255,255,.45);background:transparent;color:#fff;font-size:16px}
.cpg-body{display:flex;min-height:0;flex:1 1 auto}
.cpg-l{flex:0 0 400px;display:flex;flex-direction:column;gap:8px;padding:12px 14px;border-right:1px solid var(--line,#dbe3e9);overflow:auto}
.cpg-l .cp-row{padding:6px 9px}.cpg-l .cp-row .btn-primary,.cpg-l .cp-row .pv-btn{height:28px;padding:0 12px}
.cpg-r{flex:1;display:flex;flex-direction:column;gap:10px;padding:14px 18px;min-width:0;min-height:0}
.cpg-sc{flex:0 1 auto;min-height:0;overflow:auto;display:flex;flex-direction:column;gap:12px}
.cpg-r>.cp-acts{flex:none}
.cpg-win>.cv-foot{padding:10px 18px;background:var(--surface-1,#fbfcfd)}
`;

/* ------------------------------------------------------------------ H: 「見方 ▾」→ 下に開く面（行に 当てる・中身 ›）。差と中身は「いま → 標準」の確かめの窓 */
function scriptH() {
  const CP = window.CP; if (!CP.start(window.__cpCSS + CP.css2)) return;
  CP.keep(() => CP.entry2());
  const list = () => CP.HEAD() + CP.groups({ meta: false }).replace(/<\/b>(<span class="cp-star")?/, (m) => m) + CP.foot2();
  window.__cpOpen = () => { const p = CP.pop("#cpViewBtn", list(), { w: 600, align: "right" }); p?.querySelectorAll(".cp-row").forEach((r) => r.querySelector(".cp-rn")?.insertAdjacentHTML("beforeend", '<button type="button" class="cph-more" title="中身と、当てると変わることを見ます">中身 ›</button>')); };
  window.__cpSave = () => CP.pop("#cpViewBtn", CP.saveForm() , { w: 600, align: "right" });
  window.__cpDiff = () => {
    document.body.insertAdjacentHTML("beforeend", `<div class="cp-modal"><div class="cph-win" role="dialog">${CP.top2()}${CP.compare()}${CP.tabs2("d")}${CP.diff()}${CP.safe}`
      + `<div class="cp-acts"><button type="button" class="btn-ghost">やめる</button><span class="cp-sp"></span><button type="button" class="btn-primary">当てる</button></div></div></div>`);
  };
  window.__cpApplied = () => { document.querySelector(".cp-modal")?.remove(); CP.st = "applied"; CP.applyStd(); CP.toast2(); };
}
const CSS_H = `
.cph-more{margin-left:auto;height:22px;padding:0 8px;border:0;background:none;font:inherit;font-size:12px;font-weight:700;color:#2b5a8a;cursor:pointer;white-space:nowrap}
.cph-win{width:min(860px,calc(100vw - 32px));max-height:calc(100vh - 32px);overflow:auto;display:flex;flex-direction:column;gap:12px;padding:18px 20px;border-radius:12px;background:#fff;box-shadow:0 18px 48px rgba(12,34,48,.3);font-size:13px}
`;

/* ------------------------------------------------------------------ I: 1 段の帯（開かない・高さ 40px）で標準があることを知らせる。差は確かめの窓、並びは「見方 ▾」の面 */
function scriptI() {
  const CP = window.CP; if (!CP.start(window.__cpCSS + CP.css2)) return;
  const band = (html, cls) => {
    const st = document.querySelector("#lotListScreen .ll-status"); if (!st) return;
    let b = document.querySelector(".cp-band"); if (!b) { st.insertAdjacentHTML("beforebegin", '<div class="cp-band"></div>'); b = document.querySelector(".cp-band"); }
    if (b.dataset.k !== html) { b.dataset.k = html; b.innerHTML = html; b.className = `cp-band cpi-band ${cls}`; }
  };
  CP.keep(() => {
    CP.entry2({ badge: false });
    if (CP.st === "applied") band(`<span class="cpi-ic is-ok" aria-hidden="true">✓</span><b>「品質の標準」を当てました</b><small>前の見方は自分だけに残しました</small><span class="cp-sp"></span><button type="button" class="pv-btn">元に戻す</button><button type="button" class="btn-ghost" aria-label="閉じる">×</button>`, "is-ok");
    else band(`<span class="cpi-ic" aria-hidden="true">★</span><b>開発者の標準「品質の標準」と、いまの見方が違います</b><small>列・計算列・変換表（全員の既定・11/26）</small><span class="cp-sp"></span><button type="button" class="btn-ghost">あとで</button><button type="button" class="pv-btn">差を見る</button><button type="button" class="btn-primary">当てる</button>`, "");
  });
  window.__cpOpen = () => CP.pop("#cpViewBtn", CP.HEAD() + CP.groups({ meta: false }) + CP.foot2(), { w: 600, align: "right" });
  window.__cpSave = () => CP.pop("#cpViewBtn", CP.saveForm(), { w: 600, align: "right" });
  window.__cpDiff = () => document.body.insertAdjacentHTML("beforeend", `<div class="cp-modal"><div class="cph-win" role="dialog">${CP.top2()}${CP.compare()}${CP.tabs2("d")}${CP.diff()}${CP.safe}`
    + `<div class="cp-acts"><button type="button" class="btn-ghost">やめる</button><span class="cp-sp"></span><button type="button" class="btn-primary">当てる</button></div></div></div>`);
  window.__cpApplied = () => { document.querySelector(".cp-modal")?.remove(); CP.st = "applied"; CP.applyStd(); };
}
const CSS_I = `
.cp-band.cpi-band{display:flex;align-items:center;flex-wrap:nowrap;gap:10px;height:42px;box-sizing:border-box;margin:0 0 8px;padding:0 10px 0 12px;border:1px solid #ecd29a;border-left:4px solid #e6a52e;border-radius:9px;background:#fff8ea;font-size:13px;white-space:nowrap;overflow:hidden}
.cp-band.cpi-band.is-ok{border-color:#9fd0b4;border-left-color:#1f7a4d;background:#eef8f2}
.cpi-band small{color:var(--muted,#5d6b77);font-size:12px;overflow:hidden;text-overflow:ellipsis;min-width:0}
.cpi-band .btn-primary,.cpi-band .pv-btn,.cpi-band .btn-ghost{height:28px;padding:0 12px;white-space:nowrap}
.cpi-ic{display:inline-grid;place-items:center;width:22px;height:22px;border-radius:50%;background:#e6a52e;color:#3a2a00;font-weight:800;flex:none;font-size:12px}.cpi-ic.is-ok{background:#1f7a4d;color:#fff}
.cph-win{width:min(860px,calc(100vw - 32px));max-height:calc(100vh - 32px);overflow:auto;display:flex;flex-direction:column;gap:12px;padding:18px 20px;border-radius:12px;background:#fff;box-shadow:0 18px 48px rgba(12,34,48,.3);font-size:13px}
`;

/* ------------------------------------------------------------------ J: 「見方 ▾」の横に、違うときだけ「★ 標準を当てる」（1 手で当て、知らせで戻す）。差はそのボタンの下の小さな面 */
function scriptJ() {
  const CP = window.CP; if (!CP.start(window.__cpCSS + CP.css2)) return;
  CP.keep(() => {
    const b = CP.entry2({ badge: false }); if (!b) return;
    let q = document.querySelector("#cpStdBtn");
    if (CP.st === "applied") { q?.remove(); return; }
    if (!q) b.insertAdjacentHTML("afterend", '<button type="button" id="cpStdBtn" class="cpj-std" title="開発者の標準「品質の標準」（全員の既定・11/26）を当てます。いまの見方とは 列・計算列・変換表 が違います。当てた後も元に戻せます">★ 標準を当てる</button>');
  });
  window.__cpOpen = () => CP.pop("#cpViewBtn", CP.HEAD() + CP.groups({ meta: false }) + CP.foot2(), { w: 600, align: "right" });
  window.__cpSave = () => CP.pop("#cpViewBtn", CP.saveForm(), { w: 600, align: "right" });
  window.__cpDiff = () => CP.pop("#cpStdBtn", CP.top2() + CP.compare() + CP.diff({ compact: true }) + CP.safe
    + `<div class="cp-acts"><button type="button" class="btn-ghost">閉じる</button><span class="cp-sp"></span><button type="button" class="btn-primary">当てる</button></div>`, { w: 560, align: "right" });
  window.__cpApplied = () => { CP.st = "applied"; CP.applyStd(); CP.toast2(); };
}
const CSS_J = `
.cpj-std{display:inline-flex!important;align-items:center;white-space:nowrap;background:#fff4dc!important;border-color:#e6a52e!important;color:#6b4300!important;font-weight:800!important}
`;

/* ------------------------------------------------------------------ K: 一覧の右に寄せる「見方」の欄（表は左に縮む。並び・中身・差・置くを 1 つの欄で、表を見ながら） */
function scriptK() {
  const CP = window.CP; if (!CP.start(window.__cpCSS + CP.css2)) return;
  CP.keep(() => CP.entry2());
  const pane = (sel, detail) => {
    document.querySelector(".cpk-pane")?.remove();
    const row = document.querySelector("#llBodyRow"); if (!row) return;
    row.insertAdjacentHTML("beforeend", `<aside class="cpk-pane cp-pop-k" aria-label="見方"><div class="cpk-h">${CP.HEAD()}<button type="button" class="cpk-x" aria-label="閉じる">×</button></div>`
      // 1 つを選んで中身・差を見ている間は、並びを畳んで「‹ 見方の並び（4）」の 1 行に（欄の中で送らずに中身が見える）
      + `<div class="cpk-sc">${detail ? `<button type="button" class="cpk-back">‹ 見方の並び（${CP.P.length}）</button>` : CP.groups({ sel, short: true, meta: false })}${detail ? `<div class="cpk-d">${detail}</div>` : ""}</div>${CP.foot2()}</aside>`);
    document.querySelector("#cpViewBtn")?.setAttribute("aria-expanded", "true");
  };
  const act = '<div class="cp-acts"><span class="cp-sp"></span><button type="button" class="btn-primary">この表に当てる</button></div>';
  window.__cpOpen = () => pane("", "");
  // 狭い欄の保存: 置き場は 1 行ずつ（印・名前・見える／直せる）、入れる物は 2 列、保存は題の横（1280 でも送らずに届く）
  const scopeRows = `<div class="cpk-sl">${["me", "all", "default"].map((k) => `<label${k === "default" ? ' class="is-on"' : ""}><input type="radio" name="cpkScope"${k === "default" ? " checked" : ""}><b>${CP.sci(k)}${CP.sname(k)}</b><small>見える ${{ me: "この ID", all: "全員", default: "全員" }[k]}・直せる ${{ me: "自分", all: "マスタを書ける人", default: "開発者だけ" }[k]}</small></label>`).join("")}</div>`;
  const saveK = `<div class="cp-ph"><b>いまの見方を置く</b><span class="cp-sp"></span><button type="button" class="btn-primary cpk-apply">〔全員の既定〕に上書き保存</button><small>同じ置き場に同じ名前があれば上書きします</small></div>`
    + `<div class="cp-field"><span>置き場</span>${scopeRows}</div><label class="cp-pt"><input type="checkbox" checked><b>★ 標準にする</b><small>まだ直していない人と新しく入れた PC に</small></label>`
    + `<label class="cp-field"><span>名前</span><input type="text" value="品質の標準"></label><div class="cp-field"><span>入れる物</span>${CP.parts({ cols: 2 })}</div>`;
  window.__cpSave = () => pane("", saveK);
  // 狭い欄なので「いま → 標準」の左右は出さず（差が同じことを言う）、当てるを題の横に（送らずに届く）
  const top = CP.top2().replace("</div>", '<span class="cp-sp"></span><button type="button" class="btn-primary cpk-apply">この表に当てる</button></div>');
  window.__cpDiff = () => pane("std", top + CP.tabs2("d") + CP.diff({ compact: true }).replace("検査日・入力日時・長さ・比重 ほか 23（消えません）", "検査日・入力日時 ほか 25（消えません）") + CP.safe);
  void act;
  window.__cpApplied = () => { document.querySelector(".cpk-pane")?.remove(); CP.st = "applied"; CP.applyStd(); CP.toast2(); };
  const off = window.__cpOff; window.__cpOff = () => { document.querySelector(".cpk-pane")?.remove(); off?.(); };
}
const CSS_K = `
.cpk-pane{flex:0 0 440px;min-width:0;align-self:stretch;max-height:100%;display:flex;flex-direction:column;gap:8px;margin-left:10px;padding:12px 14px;background:#fff;border:1px solid var(--line,#dbe3e9);border-radius:10px;box-shadow:0 6px 18px rgba(15,30,50,.08);font-size:13px;overflow:hidden}
.cpk-h{display:flex;align-items:flex-start;gap:8px}.cpk-h .cv-head{flex:1;min-width:0}
.cpk-x{width:28px;height:28px;border:1px solid var(--line,#dbe3e9);border-radius:7px;background:#fff;font-size:15px;flex:none}
.cpk-sc{flex:1;min-height:0;overflow:auto;display:flex;flex-direction:column;gap:8px;padding-right:2px}
.cpk-pane .cp-row{padding:6px 9px}.cpk-pane .cp-row .btn-primary,.cpk-pane .cp-row .pv-btn{height:28px;padding:0 12px}
.cpk-d{display:flex;flex-direction:column;gap:10px;padding:10px 12px;border:1px solid #c9d7e6;border-radius:9px;background:var(--surface-1,#fbfcfd)}
.cpk-pane .cp-diff.is-compact .cp-ds{font-size:12px}
.cpk-pane .cv-foot .pv-btn{display:none}
.cpk-back{align-self:flex-start;height:28px;padding:0 10px;border:1px solid var(--line,#dbe3e9);border-radius:7px;background:#fff;font:inherit;font-size:12.5px;font-weight:700;color:#2b5a8a;cursor:pointer}
.cpk-d .cp-ph{flex-wrap:wrap;align-items:center;row-gap:2px}.cpk-d .cp-ph small{order:3;flex-basis:100%;display:inline-flex;align-items:center;gap:4px}
.cpk-apply{height:30px;padding:0 14px;white-space:nowrap;flex:none}
.cpk-sl{display:flex;flex-direction:column;gap:2px}.cpk-sl label{display:flex;align-items:center;gap:8px;padding:4px 8px;border:1px solid transparent;border-radius:7px;white-space:nowrap}
.cpk-sl label.is-on{border-color:#2f7d78;background:#f1f8f7}.cpk-sl b{display:inline-flex;align-items:center;gap:4px;font-size:13px}.cpk-sl small{font-size:11.5px;color:var(--muted,#5d6b77)}
.cpk-pane .cp-parts .cp-pt small{white-space:normal;overflow:visible}.cpk-d .cp-field input[type=text]{height:30px}
`;

const LIB = `(${lib})()`;
const LIB2 = `(${lib2})()`;
// 状態ごとに、前の状態で開いた案の面・窓・知らせ・下書きの印を片付けてから呼ぶ（Esc では消えない）
function wrap() {
  ["__cpOpen", "__cpSave", "__cpDiff", "__cpApplied"].forEach((k) => {
    const f = window[k]; if (!f || f.__w) return;
    const g = (...a) => { document.querySelectorAll(".cp-pop,.cp-toast,.cp-modal,.cpb-band,.cpb-add,.cpb-mark").forEach((e) => e.remove()); return f(...a); };
    g.__w = true; window[k] = g;
  });
}
const R = (fn, css) => [["script", LIB], ["script", `window.__cpCSS = ${JSON.stringify(css)};`], ["script", `(${fn})()`], ["script", `(${wrap})()`]];
const R2 = (fn, css) => [["script", LIB], ["script", LIB2], ["script", `window.__cpCSS = ${JSON.stringify(css)};`], ["script", `(${fn})()`], ["script", `(${wrap})()`]];
export const PROPOSALS = [
  { key: "now", name: "今（版 3.126.0）", css: "", ops: [] },
  { key: "A", name: "「書式 ▾」を広げる（共有の書式に 自分だけ・全員・全員の既定 と★を足す）", css: "", ops: R(scriptA, CSS_A) },
  { key: "B", name: "表示列の窓の下の段でプリセットを選ぶ（当てると下書き・保存で確定）", css: "", ops: R(scriptB, CSS_B) },
  { key: "C", name: "道具の行の「プリセット ▾」を 1 つの入口に（書式・表示の設定をまとめ、部品を選んで当てる）", css: "", ops: R(scriptC, CSS_C) },
  { key: "D", name: "標準があることを一覧の頭の帯で知らせ、差を見てから当てる", css: "", ops: R(scriptD, CSS_D) },
  { key: "E", name: "見方のプリセットの窓（左に置き場ごとの並び・右に中身と差）", css: "", ops: R(scriptE, CSS_E) },
  { key: "F", name: "表の選びの横の「見方」の札（表ごと・標準と違う印）", css: "", ops: R(scriptF, CSS_F) },
  // 2 回目（rounds[1]）。どの案も 入口は「プリセット ▾」（条件のまま）と「見方 ▾」（書式・表示の設定を寄せる）の 2 つ
  { key: "G", name: "「見方 ▾」→ 窓（左の行に 当てる・右に 中身｜当てると変わること・下に当てる所と書き出し）", css: "", ops: R2(scriptG, CSS_G) },
  { key: "H", name: "「見方 ▾」→ 下に開く面（行に 当てる・中身 ›）・差は「いま → 標準」の確かめの窓", css: "", ops: R2(scriptH, CSS_H) },
  { key: "I", name: "1 段の帯（開かない）で標準があることを知らせる・「見方 ▾」の面", css: "", ops: R2(scriptI, CSS_I) },
  { key: "J", name: "「見方 ▾」の横に、違うときだけ「★ 標準を当てる」（1 手・知らせで戻す）", css: "", ops: R2(scriptJ, CSS_J) },
  { key: "K", name: "一覧の右に寄せる「見方」の欄（表を見ながら 並び・中身・差・置く）", css: "", ops: R2(scriptK, CSS_K) },
];
