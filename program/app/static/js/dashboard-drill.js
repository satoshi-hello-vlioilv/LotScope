/* =========================================================================
   明細の分析（版 3.141.0。利用者の改良依頼 2026-12-04「ドリルダウンを繰り返し、ドリルダウン後の再分析が何回でもできる形にしたい。
   エリアの一部に被せる方式ではなく、画面いっぱいを大きく使ってモーダルで、ドリルダウンした対象データで再分析できるように。
   項目はドラッグ＆ドロップで設定して、複数項目を階層構造で解析できるように」）。
   前の形（版 3.126.0〜3.140.0）は、押したパネルを覆わないグリッドの一部に明細の面を重ね、明細の行と「内訳」（読んだ行の 1 列だけ）を見せた。
   - 入口は前と同じ: 数の印（[data-dr]）を押す・ダブルクリック・右クリックの「この数の明細を見る」（dashboard.js）
   - 画面いっぱいの窓（モーダル）。頭の帯にパンくず「パネルの数 › 列＝値 › 列＝値 …」（押すとその段へ戻る）。Esc で 1 つ前の段へ（いちばん上なら閉じる）
   - 左: 明細の列（項目）。引いて「分ける（階層）」へ置くと、上から順に階層に分けて数える（4 段まで）。数の列は「数える」へ置くと合計・平均。
     札は集計表・グラフ・ダッシュボードの組む所と同じ部品（pivot-dnd.js。同じ形・同じ引き方・Alt＋矢印・Delete）
   - 真ん中: 階層の表（行の数・ロット数・値と棒）。節を押すと、その節の明細の行を右に見せる（採点「明細の分析」（program/docs/SCORING_RECORDS.md の行） の B「左右」84.7 点）。「この中で分析 ›」で、その節で絞った
     明細を新しい段にし（パンくずが 1 つ伸びる）、残りの段で続けて分ける。何回でも繰り返せる
   - 明細の行: 前と同じ表（組みに使った列を先に・見出しで並べ替え・行の高さの倍数・右と左に続く列の札）と、一覧で開く・Excel に出力・コピー
   - 一時的: 画面の中だけ（覚えない・保存しない・ダッシュボードの組みを変えない）。閉じれば消える
   数と行は窓（POST /api/dashboard/drill の path・group・val。desktop/src/dashboard.rs の drill・pivot.rs の Drill の TreeCx）が、
   パネルの数を出したときと同じ鍵の決まりで選び、押して絞った所（path）と階層（group）で数える。
   この部品は dashboard.js が読み込む（画面の型 index.html の部品の並びは変えない: 焼いた画面の表を作り直さずに済む）
   ========================================================================= */
(function () {
  "use strict";
  const { esc } = TPA;
  const PAGE = 1000, ROW_H = 27, HINT_KEY = "tpa.drill.hint.v1", MAX_GROUP = 4, PART_COL = "@part";
  const PARTS = [["", "値のまま"], ["y", "年"], ["ym", "年月"], ["ymd", "年月日"]];
  const AGG = { count: "行の数", lots: "ロット数", sum: "合計", avg: "平均" };
  const D = { s: null, host: null, seq: 0 };
  const C = () => window.LotListPivotCharts;
  const DND = () => window.PivotDnd;
  const num = (v) => (v == null ? "–" : typeof v === "number" ? C().numText(v, null) : String(v));
  const grid = () => document.querySelector("#dashGrid");

  /* ---------------- 段（パンくず）と問い合わせ ---------------- */
  const colName = (c) => (c === PART_COL ? "ファイル（設備）" : c);
  const partName = (p) => (PARTS.find((x) => x[0] === (p || "")) || PARTS[0])[1];
  const levelName = (g) => `${colName(g.column)}${g.part ? `（${partName(g.part)}）` : ""}`;
  const keyText = (k) => (k == null ? "ほか" : k === "" ? "（空）" : String(k));
  const valName = (v) => (v.agg === "sum" || v.agg === "avg") && v.column ? `${AGG[v.agg]}: ${colName(v.column)}` : AGG[v.agg] || AGG.count;
  /** いまの段の絞り（パンくずの全部）と、選んだ節の絞り */
  const pathConds = (s) => s.path.map((p) => ({ column: p.column, part: p.part || "", value: p.value }));
  const nodeConds = (s, keys) => keys.map((k, i) => ({ column: s.group[i].column, part: s.group[i].part || "", value: k }));

  /** 開く（spec: {panelId, title, panel〈asked〉, drill, dr〈印の字〉, shown, shownText, srcName}） */
  function open(spec) {
    D.s = {
      ...spec, id: ++D.seq, path: [], hist: [], group: [], val: { agg: "count", column: "" }, meta: null,
      ans: null, err: "", loading: true, sel: null, openK: new Set(), fq: "",
      rv: { ans: null, rows: [], loading: true, err: "", sort: "", desc: false, sx: 0, sy: 0 },
    };
    paint(); load();
    try { TPA.local.set(HINT_KEY, 1); } catch (_) { /* 覚えられなくても明細は開く */ }
  }
  /** 窓へ尋ねる（path: 絞り・group: 階層〈空なら分けない〉・rv: 行の並べ替え） */
  async function ask(s, path, group, offset, limit) {
    const r = await fetch("/api/dashboard/drill", TPA.json("POST", { panel: s.panel, drill: { ...s.drill, path, group, val: s.val, sort: s.rv.sort, desc: s.rv.desc, offset, limit } }));
    const d = await r.json().catch(() => ({}));
    if (!r.ok) throw new Error(d.error || `明細を読めませんでした（${r.status}）`);
    return d;
  }
  /** いまの段を読む（階層と、選んだ節が無ければ明細の行も同じ問い合わせで） */
  async function load() {
    const s = D.s; if (!s) return;
    const my = (s.ask = (s.ask || 0) + 1);
    s.loading = true; s.err = "";
    if (!s.sel) { s.rv.loading = true; s.rv.rows = []; s.rv.sy = 0; }
    paintMain();
    try {
      const d = await ask(s, pathConds(s), s.group, 0, PAGE);
      if (D.s !== s || my !== s.ask) return;
      s.ans = d;
      if (!s.meta && !d.unsupported) s.meta = metaOf(d);
      if (!s.sel) { s.rv.ans = d; s.rv.rows = d.rows || []; s.rv.err = ""; s.rv.loading = false; }
      if (!s.hist.length && !s.path.length) { s.rootN = d.total; s.rootCell = cellName(s); }
    } catch (e) { if (D.s === s && my === s.ask) { s.err = e.message; if (!s.sel) { s.rv.err = e.message; s.rv.loading = false; } } }
    if (D.s !== s || my !== s.ask) return;
    s.loading = false;
    paint();
    if (s.sel) loadRows(0);
  }
  /** 明細の行を読む（選んだ節があればその節で絞る。offset から続きを読む） */
  async function loadRows(offset) {
    const s = D.s; if (!s) return;
    const rv = s.rv, my = (rv.ask = (rv.ask || 0) + 1);
    rv.loading = true; if (!offset) { rv.rows = []; rv.sy = 0; }
    if (!offset) paintRows();
    try {
      const d = await ask(s, pathConds(s).concat(s.sel ? nodeConds(s, s.sel) : []), [], offset, PAGE);
      if (D.s !== s || my !== rv.ask) return;
      rv.ans = d; rv.rows = offset ? rv.rows.concat(d.rows || []) : d.rows || []; rv.err = "";
    } catch (e) { if (D.s === s && my === rv.ask) rv.err = e.message; }
    if (D.s !== s || my !== rv.ask) return;
    rv.loading = false;
    paintRows();
  }
  /** 列の形を、読んだ行から見る: 日付（年月日の頭）・数・種類の数（分けるのに向く列を先に勧める） */
  function metaOf(a) {
    const cols = a.columns || [], rows = (a.rows || []).slice(0, 600), out = {};
    const dateRe = /^\d{4}[-/]\d{1,2}([-/]\d{1,2})?/;
    cols.forEach((c, i) => {
      const vs = rows.map((r) => r[i]).filter((v) => v != null && v !== "");
      const n = vs.length || 1;
      const date = vs.length > 0 && vs.filter((v) => dateRe.test(String(v))).length / n >= 0.8;
      const numeric = !date && vs.length > 0 && vs.filter((v) => typeof v === "number" || (/^-?[\d,]+(\.\d+)?$/.test(String(v).trim()) && String(v).trim() !== "")).length / n >= 0.8;
      out[c] = { date, numeric, kinds: new Set(vs.map(String)).size, filled: vs.length };
    });
    if (a.multi) out[PART_COL] = { date: false, numeric: false, kinds: (a.parts || []).length, filled: rows.length };
    return out;
  }
  /** 分けるのに向く列（種類が 2〜30・値のある列。組みに使った列は先に）。段に無い物から 4 つまで */
  function suggest(s) {
    const a = s.ans || {}, m = s.meta || {}, used = new Set(a.used || []), inG = new Set(s.group.map((g) => g.column)), inP = new Set(s.path.map((p) => p.column));
    return Object.keys(m).filter((c) => !inG.has(c) && !inP.has(c) && !m[c].numeric && m[c].kinds >= 2 && m[c].kinds <= 30 && m[c].filled > 0)
      .sort((x, y) => (used.has(y) - used.has(x)) || (m[x].kinds - m[y].kinds)).slice(0, 4);
  }

  /* ---------------- 段を動かす ---------------- */
  function setGroup(g, msg) {
    const s = D.s; s.group = g.slice(0, MAX_GROUP); s.sel = null; s.openK.clear(); load();
    if (msg) D.host.say(msg);
  }
  function addLevel(col) {
    const s = D.s; if (!s || s.group.some((g) => g.column === col)) return;
    if (s.group.length >= MAX_GROUP) { D.host.say(`分けるのは ${MAX_GROUP} 段までです（札を外してから置いてください）`); return; }
    setGroup(s.group.concat([{ column: col, part: (s.meta[col] || {}).date ? "ym" : "" }]));
  }
  /** 節で絞った明細を新しい段にする（パンくずが 1 つ伸びる）。残りの段で続けて分ける */
  function drillInto(keys) {
    const s = D.s; if (!s || !keys.length || keys.some((k) => k == null)) return;
    const node = nodeAt(s, keys);
    s.hist.push({ path: s.path, group: s.group, n: s.ans ? s.ans.total : null, openK: new Set(s.openK) });
    s.path = s.path.concat(nodeConds(s, keys).map((c, i) => ({ ...c, name: levelName(s.group[i]), n: i === keys.length - 1 && node ? node.n : null })));
    s.group = s.group.slice(keys.length);
    s.sel = null; s.openK.clear();
    load();
  }
  /** パンくずの i 段目へ戻る（0 はパネルの数） */
  function crumbGo(i) {
    const s = D.s; if (!s || i >= s.hist.length) return;
    const h = s.hist[i];
    s.path = h.path; s.group = h.group; s.openK = h.openK; s.hist = s.hist.slice(0, i); s.sel = null;
    load();
  }
  function nodeAt(s, keys) {
    let list = ((s.ans || {}).tree || {}).nodes || [], n = null;
    for (const k of keys) { n = list.find((x) => x.k === k); if (!n) return null; list = n.kids || []; }
    return n;
  }
  function select(keys) {
    const s = D.s;
    s.sel = s.sel && JSON.stringify(s.sel) === JSON.stringify(keys) ? null : keys;
    paintTree();
    if (s.sel) loadRows(0); else { s.rv.ans = s.ans; s.rv.rows = (s.ans && s.ans.rows) || []; s.rv.sy = 0; paintRows(); }
  }

  /* ---------------- 描く ---------------- */
  /** 札の期間は、同じ年なら短く: 2026-09-20〜2026-10-03 → 2026/9/20〜10/3（1280 で終わりの日と「あと n 列」が切れた。版 3.197.0） */
  const shortRange = (t) => String(t == null ? "" : t).replace(/(\d{4})-(\d\d)-(\d\d)〜\1-(\d\d)-(\d\d)/, (_, y, m, d, m2, d2) => `${y}/${+m}/${+d}〜${+m2}/${+d2}`);
  function cellName(s) {
    const a = s.ans || {};
    const cs = (a.conds || []).filter((c) => c.from === "cell").map((c) => c.value);
    return cs.length ? cs.join(" · ") : s.drill.keep ? "その他（上位に入らなかった行）" : `${s.title}（総計）`;
  }
  const unitOf = (a) => { const m = a.measure || {}; return m.agg === "lots" ? (a.source === "work" ? "本" : "ロット") : m.agg === "count" ? "件" : ""; };
  /** 確かめの札（パネルの数と、明細の行から数え直した数が同じか。パンくずのいちばん上の段だけ） */
  function checkHtml(s) {
    const a = s.ans || {}, ck = a.check || {}, m = a.measure || {};
    const what = m.agg === "lots" || m.agg === "count" ? "" : `${m.name || ""} `;
    if (s.drill.rs && ck.again != null) {
      const n = s.drill.avg || 1, per = Number(ck.again) / n;
      const same = ck.same != null ? ck.same : s.shown != null && n > 1 && Math.abs(Number(s.shown) - per) <= Math.max(0.051, Math.abs(per) * 0.005);
      return n > 1 ? `<span class="dd-ok${same ? "" : " is-bad"}" title="棒の数は ${n} か月の月平均です">${same ? "✓ パネルと同じ" : "! パネルと違う"} ${esc(what)}${n} か月の計 ${esc(num(ck.again))} ${esc(unitOf(a))}（棒は月平均）</span>`
        : `<span class="dd-ok" title="棒の数は出来高を稼働の数で割った率です。明細は出来高の元の行です">${esc(s.drill.span || "")}の出来高 ${esc(what)}${esc(num(ck.again))} ${esc(unitOf(a))}（棒は率）</span>`;
    }
    if (ck.same === true) return `<span class="dd-ok" title="明細の行から数え直した数（${esc(num(ck.again))}）が、パネルの数（${esc(num(ck.raw))}）と同じです">✓ パネルと同じ ${esc(what)}${esc(num(ck.again))} ${esc(unitOf(a))}</span>`;
    if (ck.same === false) return `<span class="dd-ok is-bad" title="明細の行から数え直した数と、パネルの数が違います">! パネルと違う（明細 ${esc(num(ck.again))}・パネル ${esc(num(ck.raw))}）</span>`;
    if (s.drill.keep && s.shown != null && ck.again != null) {
      const same = Math.abs(Number(s.shown) - Number(ck.again)) < 1e-9;
      return `<span class="dd-ok${same ? "" : " is-bad"}">${same ? "✓ パネルと同じ" : "! パネルと違う"} ${esc(what)}${esc(num(ck.again))} ${esc(unitOf(a))}</span>`;
    }
    return "";
  }
  /** パンくず: 段 0 はパネルの数、段 k は k 回目の「この中で分析」で足した絞り（1 回に 2 段ぶん絞ったら 1 つの札に 2 つの値） */
  function crumbsHtml(s) {
    const pathAt = (k) => (k < s.hist.length ? s.hist[k].path : s.path), depth = s.hist.length;
    const root = `<button type="button" class="dd2-cr${depth ? "" : " is-on"}"${depth ? ' data-dd-crumb="0"' : ""} title="${esc(s.title)} の数（いちばん上の段）${depth ? "へ戻る" : ""}"><small>${esc(s.title)}</small><span><b>${esc(s.rootCell || s.shownText || "")}</b><i>${s.rootN != null ? `${Number(s.rootN).toLocaleString()} 行` : ""}</i></span></button>`;
    let out = root;
    for (let k = 1; k <= depth; k++) {
      const add = pathAt(k).slice(pathAt(k - 1).length), last = k === depth, n = add.length ? add[add.length - 1].n : null;
      const what = add.map((p) => p.name).join(" › "), val = add.map((p) => keyText(p.value)).join(" › ");
      out += `<span class="dd2-sep" aria-hidden="true">›</span><button type="button" class="dd2-cr${last ? " is-on" : ""}"${last ? "" : ` data-dd-crumb="${k}"`} title="${esc(what)}＝${esc(val)} で絞った段${last ? "" : "へ戻る"}"><small>${esc(what)}</small><span><b>${esc(val)}</b><i>${n != null ? `${Number(n).toLocaleString()} 行` : ""}</i></span></button>`;
    }
    return out;
  }
  function paint() {
    const s = D.s;
    let box = document.querySelector("#dashDrill");
    if (!s || !D.host || !D.host.active()) { D.ro?.disconnect(); if (box) box.remove(); document.body.classList.remove("dd2-on"); mark(); return; }
    mark();
    if (!box) {
      box = document.createElement("div"); box.id = "dashDrill"; box.className = "dd2"; box.setAttribute("role", "dialog"); box.setAttribute("aria-modal", "true"); box.setAttribute("aria-label", "明細の分析");
      document.body.append(box);
      box.addEventListener("click", onClick); box.addEventListener("change", onChange); box.addEventListener("input", onInput); box.addEventListener("dblclick", onDbl);
      box.addEventListener("pointerdown", (e) => { const bar = e.target.closest(".dd-hbar"); if (bar && e.button === 0) barDrag(bar.closest(".dd-in"), e); });
    }
    document.body.classList.add("dd2-on");
    const src = (s.ans && s.ans.sourceName) || s.srcName || "";
    box.innerHTML = `<div class="dd2-box"><header class="dd2-hd"><b class="dd2-lab">明細の分析</b>${src ? `<span class="dd-srcname" title="データ">${esc(src)}</span>` : ""}`
      + `<nav class="dd2-crumbs" aria-label="絞った段">${crumbsHtml(s)}</nav><span class="dd-sp"></span>`
      + `<span class="dd-temp" title="閉じると消え、ダッシュボードの組みは変わりません（保存もしません）">一時の表示（組みは変わりません）</span>`
      + `<button type="button" class="dd2-close" data-dd-close title="閉じる（Esc は 1 つ前の段へ）">閉じる ×</button></header>`
      + `<div class="dd2-main"><aside class="dd2-fields" data-dnd-trash aria-label="明細の列"></aside>`
      + `<section class="dd2-ana" aria-label="分けて数える"><div class="dd2-setup"></div><div class="dd2-tree" role="tree"></div></section>`
      + `<section class="dd2-rows" aria-label="明細の行"><div class="dd-in"></div></section></div></div>`;
    // 明細の行の面は、階層の表の高さ（中身まで）で大きさが変わる: 変わったら表の高さを行の倍数に測り直す
    D.ro?.disconnect();
    D.ro = new ResizeObserver(() => { cancelAnimationFrame(D.rf); D.rf = requestAnimationFrame(() => { if (D.s) paintRows(); }); });
    D.ro.observe(box.querySelector(".dd2-rows"));
    const ana = box.querySelector(".dd2-ana");
    DND().attach(ana.closest(".dd2-main"), {
      lists: () => ({ rows: D.s.group, cols: [], vals: [D.s.val] }),
      max: { rows: MAX_GROUP, cols: 0, vals: 1 },
      itemOf: (col, role) => (role === "rows" ? { column: col, part: ((D.s.meta || {})[col] || {}).date ? "ym" : "" } : { agg: "sum", column: col }),
      canDrop: (role) => role !== "cols",
      commit: (L, msg) => {
        const v = L.vals[0] || { agg: "count", column: "" };
        D.s.val = v.agg ? v : { agg: "count", column: "" };
        setGroup(L.rows, msg);
      },
      toast: (t) => D.host.say(t),
    });
    paintMain();
  }
  function paintMain() {
    if (!document.querySelector("#dashDrill") || !D.s) return;
    paintFields(); paintSetup(); paintTree(); paintRows();
  }
  function paintFields() {
    const s = D.s, box = document.querySelector("#dashDrill .dd2-fields"); if (!box) return;
    const m = s.meta || {}, q = s.fq.trim().toLowerCase(), used = new Set(((s.ans || {}).used) || []);
    const inG = new Set(s.group.map((g) => g.column)), isV = s.val.column;
    const cols = Object.keys(m).filter((c) => m[c].filled > 0 && (!q || colName(c).toLowerCase().includes(q)));
    const kind = (c) => (m[c].date ? ["日付", "is-date"] : m[c].numeric ? ["数", "is-num"] : ["字", "is-text"]);
    const items = cols.map((c) => {
      const [k, cls] = kind(c), on = inG.has(c) || isV === c;
      return `<li class="pv-f dd2-f${on ? " is-on" : ""}"${DND().fieldAttrs(c, m[c].numeric ? ["rows", "vals"] : ["rows"])} title="引いて「分ける」${m[c].numeric ? "か「数える」" : ""}へ置く（ダブルクリックで「分ける」へ）"><span><b>${esc(colName(c))}</b><small class="dd2-k ${cls}">${k}・${m[c].kinds.toLocaleString()} 種${used.has(c) ? "・組み" : ""}</small></span>`
        + `<button type="button" class="dd2-fadd" data-dd-add="${esc(c)}" aria-label="「${esc(colName(c))}」で分ける" title="分ける段の最後に足す"${on ? " disabled" : ""}>＋</button></li>`;
    }).join("");
    const hidden = Object.keys(m).filter((c) => m[c].filled === 0).length;
    box.innerHTML = `<div class="dd2-fh"><b>明細の列</b><small>${cols.length} 列</small></div><input type="search" class="dd2-fq" data-dd-fq placeholder="列を探す" value="${esc(s.fq)}" aria-label="列を探す">`
      + `<ul class="dd2-fl">${items || '<li class="dd2-none">当たる列がありません</li>'}</ul>${hidden ? `<p class="dd2-fn">値の無い ${hidden} 列は出していません</p>` : ""}`;
  }
  function paintSetup() {
    const s = D.s, box = document.querySelector("#dashDrill .dd2-setup"); if (!box) return;
    const m = s.meta || {};
    const chips = s.group.map((g, i) => {
      const sel = (m[g.column] || {}).date ? `<select data-dd-part="${i}" aria-label="「${esc(colName(g.column))}」の区切り">${PARTS.map(([k, n]) => `<option value="${k}"${(g.part || "") === k ? " selected" : ""}>${n}</option>`).join("")}</select>` : "";
      return `<span class="pv-chip r" title="${i + 1} 段目: ${esc(levelName(g))}"${DND().chipAttrs("rows", i)}><em class="dd2-lv">${i + 1}</em><b>${esc(colName(g.column))}</b>${sel}<button type="button" data-dd-rm="${i}" aria-label="「${esc(colName(g.column))}」を外す">×</button></span>`;
    }).join("");
    const nums = Object.keys(m).filter((c) => m[c].numeric);
    const vsel = `<select data-dd-agg aria-label="数え方">${Object.entries(AGG).map(([k, n]) => `<option value="${k}"${s.val.agg === k ? " selected" : ""}${(k === "sum" || k === "avg") && !nums.length ? " disabled" : ""}>${n}</option>`).join("")}</select>`;
    const vcol = s.val.agg === "sum" || s.val.agg === "avg" ? `<select data-dd-vcol aria-label="数える列">${nums.map((c) => `<option${s.val.column === c ? " selected" : ""}>${esc(c)}</option>`).join("")}</select>` : "";
    const sug = suggest(s);
    box.innerHTML = `<div class="dd2-sl"><span class="pv-w">分ける<small>上から階層</small></span><div class="pv-slot dd2-slot" data-role="rows">${chips}${s.group.length ? "" : '<span class="dd2-ph">左の列をここへ引いて置く</span>'}</div>`
      + (sug.length && s.group.length < MAX_GROUP ? `<span class="dd2-sug"><small>${s.group.length ? "次に" : "よく分かれる列"}</small>${sug.map((c) => `<button type="button" class="dd2-sb" data-dd-add="${esc(c)}" title="「${esc(colName(c))}」で分ける">＋ ${esc(colName(c))}</button>`).join("")}</span>` : "")
      + `</div><div class="dd2-sl"><span class="pv-w">数える</span><div class="pv-slot dd2-slot is-v" data-role="vals" title="数の列を引いて置くと、その列の合計で数えます"><span class="pv-chip v"${DND().chipAttrs("vals", 0, s.val.agg === "sum" || s.val.agg === "avg")}>${vsel}${vcol}${s.val.agg === "sum" || s.val.agg === "avg" ? `<button type="button" data-dd-vx aria-label="数え方を行の数に戻す">×</button>` : ""}</span></div>`
      + `${s.group.length > 1 ? '<span class="dd-sp"></span><button type="button" class="pv-btn dd2-all" data-dd-openall>すべて開く</button><button type="button" class="pv-btn dd2-all" data-dd-closeall>すべて閉じる</button>' : ""}</div>`;
  }
  /** 節の値の字（値・行の数） */
  const vText = (s, n) => (s.val.agg === "count" ? `${Number(n.n).toLocaleString()}` : num(n.v));
  function paintTree() {
    const s = D.s, box = document.querySelector("#dashDrill .dd2-tree"); if (!box) return;
    const a = s.ans;
    box.classList.toggle("has-lots", !!(a && a.lotsBy)); box.classList.toggle("no-n", !!s.val && s.val.agg === "count");
    if (!a) { box.innerHTML = s.err ? `<p class="dd-msg is-err">${esc(s.err)}</p>` : '<p class="dd-msg">元の行を読んでいます…</p>'; return; }
    if (a.unsupported) { box.innerHTML = `<p class="dd-msg is-no">${esc(a.unsupported)}</p>`; return; }
    const t = a.tree;
    if (!s.group.length || !t) {
      box.innerHTML = `<div class="dd2-empty"><b>${Number(a.total || 0).toLocaleString()} 行</b>${a.lotsBy ? `<span>${a.source === "work" ? "作業" : "ロット"}数 ${Number(a.lots || 0).toLocaleString()}</span>` : ""}<p>左の列を「分ける」へ引いて置くと、この明細をその列の値ごとに数えます。2 つ以上置くと、上から順に階層で分けます。</p></div>`;
      return;
    }
    const head = `<div class="dd2-th" role="presentation"><span>${s.group.map((g) => esc(levelName(g))).join(" › ")}</span><span class="dd2-thv">${esc(valName(s.val))}</span>${s.val.agg === "count" ? "" : '<span class="dd2-thn">行</span>'}${a.lotsBy ? `<span class="dd2-thn">${a.source === "work" ? "作業" : "ロット"}</span>` : ""}<span class="dd2-thg"></span></div>`;
    const out = [];
    const walk = (list, keys, lv, max) => {
      for (const n of list) {
        const ks = keys.concat([n.k]), id = JSON.stringify(ks), kids = n.kids || [], openK = s.openK.has(id), has = kids.length > 0;
        const other = n.k == null, sel = s.sel && JSON.stringify(s.sel) === id;
        const w = max > 0 && typeof n.v === "number" ? Math.max(0, n.v / max * 100) : 0;
        out.push(`<div class="dd2-node${sel ? " is-sel" : ""}${other ? " is-other" : ""}" role="treeitem" aria-level="${lv + 1}"${has ? ` aria-expanded="${openK}"` : ""} aria-selected="${!!sel}" style="--lv:${lv}" data-dd-node='${esc(id)}'${other ? "" : ' tabindex="0"'}>`
          + `<span class="dd2-nk">${has ? `<button type="button" class="dd2-car" data-dd-tog aria-label="${openK ? "閉じる" : "開く"}">${openK ? "▾" : "▸"}</button>` : '<i class="dd2-car0"></i>'}<span class="dd2-kt" title="${esc(levelName(s.group[lv]))}＝${esc(keyText(n.k))}">${esc(other ? `ほか ${n.other} 種` : keyText(n.k))}</span></span>`
          + `<span class="dd2-bar"><i style="width:${w.toFixed(1)}%"></i></span><b class="dd2-nv">${esc(vText(s, n))}</b>${s.val.agg === "count" ? "" : `<span class="dd2-nn">${Number(n.n).toLocaleString()}</span>`}${a.lotsBy ? `<span class="dd2-nn">${Number(n.lots).toLocaleString()}</span>` : ""}`
          + `<span class="dd2-ng">${other ? "" : `<button type="button" class="dd2-go" data-dd-go title="${esc(keyText(n.k))} の ${Number(n.n).toLocaleString()} 行だけで、続けて分けて数えます（パンくずに 1 段足します）">この中で分析 ›</button>`}</span></div>`);
        if (has && openK) { const mx = Math.max(0, ...kids.map((x) => (typeof x.v === "number" ? x.v : 0))); walk(kids, ks, lv + 1, mx); }
      }
    };
    const top = t.nodes || [];
    walk(top, [], 0, Math.max(0, ...top.map((x) => (typeof x.v === "number" ? x.v : 0))));
    box.innerHTML = head + `<div class="dd2-tb">${out.join("")}</div>`
      + `<div class="dd2-tf"><b>計</b> ${esc(vText(s, t))}${s.val.agg === "count" ? " 行" : ""}<span>${top.length.toLocaleString()} 種${t.cut ? "・多すぎるので下の段を畳んでいます（節で絞ってから分けてください）" : ""}</span></div>`;
  }
  /* ---------------- 明細の行（前の版の表と同じ作り） ---------------- */
  function columnsOf(rv) {
    const a = rv.ans || {}, cols = a.columns || [], used = (a.used || []).filter((c) => cols.includes(c));
    const order = used.concat(cols.filter((c) => !used.includes(c))).map((c) => ({ name: c, at: cols.indexOf(c), used: used.includes(c) }));
    const filled = order.filter((c) => c.used || rv.rows.some((r) => r[c.at] != null && r[c.at] !== ""));
    const out = a.multi ? [{ name: "設備", at: cols.length, used: true, part: true }].concat(filled) : filled;
    return { cols: out, empty: order.length - filled.length };
  }
  const cellText = (v) => (v == null ? "" : typeof v === "number" ? (Number.isInteger(v) ? String(v) : String(Math.round(v * 1e6) / 1e6)) : String(v));
  function scopeName(s) {
    if (!s.sel) return s.path.length ? s.path.map((p) => keyText(p.value)).join(" › ") : cellName(s);
    return s.sel.map((k) => keyText(k)).join(" › ");
  }
  function paintRows() {
    const s = D.s, inn = document.querySelector("#dashDrill .dd2-rows .dd-in"); if (!inn) return;
    const rv = s.rv, a = rv.ans;
    if (!a) { inn.innerHTML = rv.err ? `<p class="dd-msg is-err">${esc(rv.err)}</p>` : '<p class="dd-msg">元の行を読んでいます…</p>'; return; }
    if (a.unsupported) { inn.innerHTML = `<div class="dd-ttl"><h2>${esc(s.shownText || s.title)}</h2></div><p class="dd-msg is-no">${esc(a.unsupported)}</p>`; return; }
    const { cols, empty } = columnsOf(rv), rows = rv.rows;
    const conds = (a.conds || []).filter((c) => c.what !== "データ").map((c) => `<span class="dd-c${c.from === "cell" ? " is-cell" : c.from === "path" ? " is-path" : ""}" title="${c.from === "cell" ? "この数の行・列" : c.from === "path" ? "分析で絞った所" : c.from === "filter" ? "パネルの条件" : "パネル・スライサーの決まり"}"><i>${esc(c.what)}</i>${esc(shortRange(c.value))}</span>`).join("");
    const notes = s.path.length || s.sel ? "" : (a.notes || []).map((n) => `<p class="dd-note">${esc(n)}</p>`).join("");
    const one = a.parts && a.parts.length === 1 && Array.isArray(a.parts[0].rowids);
    const why = !one ? (a.parts && a.parts.length > 1 ? "設備をまたぐ明細は、一覧の 1 つの画面に入りません（Excel に出力で全部の行を出せます）" : "この表は行の番号が無いので、一覧で同じ行を開けません") : "";
    inn.innerHTML = `<div class="dd-ttl"><h2 title="${esc(s.title)} の数から">${esc(scopeName(s))}</h2><span class="dd-big">${(a.total || 0).toLocaleString()}<small>行</small></span>${s.path.length || s.sel ? "" : checkHtml(s)}${s.sel ? '<button type="button" class="dd2-unsel" data-dd-unsel title="選んだ節を外して、この段の全部の行を見る">× 選んだ節を外す</button>' : ""}</div>${notes}`
      + `<div class="dd-chips">${conds}<span class="dd-sp"></span>`
      + '<button type="button" class="dd-side is-l" data-dd-side="-1" hidden></button><button type="button" class="dd-side is-r" data-dd-side="1" hidden></button></div>'
      + `<div class="dd-tbox"><div class="dd-tw" tabindex="0"><table class="dd-t"><thead><tr><th class="dd-n">#</th>${cols.map((c) => `<th class="${c.used ? "is-used" : ""}${rv.sort === c.name ? " is-sort" : ""}"${c.part ? "" : ` data-dd-sort="${esc(c.name)}"`} title="${c.part ? "設備（作業実績のファイル）" : c.used ? "この数の組みに使った列（押すと並べ替え）" : "押すと並べ替え"}">${c.used ? '<span class="dd-dot" aria-hidden="true"></span>' : ""}${esc(c.name)}${rv.sort === c.name ? (rv.desc ? " ▼" : " ▲") : ""}</th>`).join("")}</tr></thead><tbody></tbody></table></div>`
      + '<div class="dd-hbar" style="visibility:hidden"><i></i></div>'
      + `<div class="dd-sum"><b>計</b> ${(a.total || 0).toLocaleString()} 行${a.lotsBy ? `・${a.source === "work" ? "作業" : "ロット"}数 ${(a.lots || 0).toLocaleString()}` : ""}<span>列 ${cols.length}${empty ? `（値の無い ${empty} 列は畳んでいます）` : ""}</span></div></div>`
      + `<div class="dd-ft"><button type="button" class="btn-primary" data-dd-list${one ? "" : " disabled"} title="${esc(why || "同じ行を、一覧の画面で一時の絞りとして開きます（一覧の覚えは変えません）")}">一覧で開く ›</button>`
      + '<button type="button" class="pv-btn" data-dd-xlsx title="この明細の全部の行を Excel のファイルに出力します">↓ Excel に出力</button><button type="button" class="pv-btn" data-dd-copy title="この明細の全部の行を、タブ区切りでコピーします（Excel に貼れます）">コピー</button>'
      + (rv.loading ? '<span class="dd-wait">読んでいます…</span>' : "") + "</div>";
    fitTable(inn, cols, rows, rv);
  }
  /** 表の高さを行の高さの倍数にし（行の途中で切らない）、見える分だけ描く。右・下に送れる印 */
  function fitTable(inn, cols, rows, rv) {
    const tw = inn.querySelector(".dd-tw"), tb = inn.querySelector("tbody"), box = inn.querySelector(".dd-tbox");
    if (!inn.clientHeight) return;   // まだ置かれていない
    const head = inn.querySelector("thead").getBoundingClientRect().height || ROW_H;
    tw.style.height = "0px";
    const cs = getComputedStyle(inn), kids = [...inn.children];
    const used = kids.reduce((x, k) => x + k.offsetHeight, 0) + (parseFloat(cs.rowGap) || 0) * Math.max(0, kids.length - 1) + (parseFloat(cs.paddingTop) || 0) + (parseFloat(cs.paddingBottom) || 0);
    const rest = inn.clientHeight - used - 2;
    const n = Math.max(3, Math.min(rows.length || 3, Math.floor((rest - head) / ROW_H)));
    tw.style.height = `${Math.round(head + n * ROW_H)}px`;
    const draw = () => {
      const top = Math.max(0, Math.floor(tw.scrollTop / ROW_H) - 10), end = Math.min(rows.length, top + n + 30);
      const pad = (h) => (h > 0 ? `<tr class="dd-pad" style="height:${h}px"><td colspan="${cols.length + 1}"></td></tr>` : "");
      tb.innerHTML = pad(top * ROW_H) + rows.slice(top, end).map((r, k) => `<tr><td class="dd-n">${top + k + 1}</td>${cols.map((c) => `<td class="${c.used ? "is-used" : ""}">${esc(cellText(r[c.at]))}</td>`).join("")}</tr>`).join("") + pad((rows.length - end) * ROW_H);
      box.classList.toggle("is-more-r", tw.scrollLeft + tw.clientWidth < tw.scrollWidth - 2);
      box.classList.toggle("is-more-b", tw.scrollTop + tw.clientHeight < tw.scrollHeight - 2);
      sides(inn);
      if (!rv.loading && rv.ans && rv.rows.length < (rv.ans.total || 0) && end >= rv.rows.length - 5) { rv.loading = true; loadRows(rv.rows.length); }
    };
    tw.onscroll = () => { rv.sx = tw.scrollLeft; rv.sy = tw.scrollTop; draw(); };
    draw();
    if (rv.sx || rv.sy) { tw.scrollLeft = rv.sx || 0; tw.scrollTop = rv.sy || 0; draw(); }
  }
  function outside(tw) {
    const cs = colsAt(tw), a = tw.scrollLeft, b = a + tw.clientWidth;
    return { left: cs.filter((c) => c.l < a - 1).map((c) => c.th), right: cs.filter((c) => c.r > b + 1).map((c) => c.th) };
  }
  /** 見出しの列の位置（表の中の座標。見出しは sticky なので見た目の位置で測る） */
  function colsAt(tw) {
    const tr = tw.getBoundingClientRect(), o = tr.left + tw.clientLeft - tw.scrollLeft;
    return [...tw.querySelectorAll("thead th")].slice(1).map((th) => { const q = th.getBoundingClientRect(); return { th, l: q.left - o, r: q.right - o }; });
  }
  /** 表の上の札「‹ 前 n 列」「あと n 列 ›」と細い送り棒 */
  function sides(inn) {
    const tw = inn.querySelector(".dd-tw"), bar = inn.querySelector(".dd-hbar"); if (!tw || !bar) return;
    const o = outside(tw), wide = tw.scrollWidth > tw.clientWidth + 2;
    for (const [el, list, text] of [[inn.querySelector(".dd-side.is-l"), o.left, (n) => `‹ 前 ${n} 列`], [inn.querySelector(".dd-side.is-r"), o.right, (n) => `あと ${n} 列 ›`]]) {
      el.hidden = !list.length; el.textContent = list.length ? text(list.length) : "";
      el.title = list.length ? `${el.classList.contains("is-r") ? "右" : "左"}に続く列: ${list.map((th) => th.textContent.replace(/[▲▼]/g, "").trim()).join("・")}（押すと送ります。表の上で Shift＋ホイールでも）` : "";
    }
    bar.style.visibility = wide ? "" : "hidden";
    if (wide) {
      const w = tw.clientWidth, k = w / tw.scrollWidth, i = bar.firstElementChild;
      bar.style.width = `${w}px`;
      i.style.width = `${Math.max(24, Math.round(w * k))}px`;
      i.style.transform = `translateX(${Math.round((tw.scrollLeft / Math.max(1, tw.scrollWidth - w)) * (w - Math.max(24, Math.round(w * k))))}px)`;
    }
  }
  /** 端の札を押した: 次の列を見える所の端へ（列の区切りで止める） */
  function sideGo(inn, dir) {
    const tw = inn.querySelector(".dd-tw"), cs = colsAt(tw), a = tw.scrollLeft, w = tw.clientWidth, max = tw.scrollWidth - w;
    const cut = dir > 0 ? cs.find((c) => c.r > a + w + 1) : [...cs].reverse().find((c) => c.l < a - 1);
    if (!cut) return;
    if (dir > 0) {
      const head = cs.find((c) => c.l >= a - 1), least = head ? head.l + 1 : a + 1;
      const stop = cs.find((c) => c.l >= Math.max(cut.r - w, least)) || cut;
      tw.scrollLeft = Math.min(max, Math.round(stop.l));
    } else {
      const stop = cs.find((c) => c.l >= cut.r - w) || cs[0];
      tw.scrollLeft = stop === cs[0] ? 0 : Math.round(Math.min(stop.l, cut.l));
    }
  }
  function barDrag(inn, e) {
    const tw = inn.querySelector(".dd-tw"), bar = inn.querySelector(".dd-hbar"), r = bar.getBoundingClientRect(), th = bar.firstElementChild.offsetWidth;
    const to = (x) => { tw.scrollLeft = ((x - r.left - th / 2) / Math.max(1, r.width - th)) * (tw.scrollWidth - tw.clientWidth); };
    to(e.clientX);
    const mv = (ev) => to(ev.clientX), up = () => { removeEventListener("pointermove", mv); removeEventListener("pointerup", up); };
    addEventListener("pointermove", mv); addEventListener("pointerup", up);
    e.preventDefault();
  }

  /* ---------------- 押す ---------------- */
  async function allRows(s) {
    const rv = s.rv, a = rv.ans || {}, total = Math.min(a.total || 0, 50000);
    let rows = rv.rows.slice();
    while (rows.length < total) {
      const d = await ask(s, pathConds(s).concat(s.sel ? nodeConds(s, s.sel) : []), [], rows.length, 5000).catch(() => null);
      if (!d || !(d.rows || []).length) break;
      rows = rows.concat(d.rows);
    }
    return rows;
  }
  async function exportRows(kind) {
    const s = D.s; if (!s || !s.rv.ans || s.rv.ans.unsupported) return;
    const { cols } = columnsOf(s.rv), rows = await allRows(s);
    const head = cols.map((c) => c.name), body = rows.map((r) => cols.map((c) => r[c.at] ?? ""));
    if (kind === "copy") {
      const tsv = [head, ...body].map((r) => r.map((v) => String(v).replace(/[\t\r\n]+/g, " ")).join("\t")).join("\n");
      try { await navigator.clipboard.writeText(tsv); D.host.say(`明細 ${body.length.toLocaleString()} 行をコピーしました（Excel に貼り付けられます）`); } catch (_) { D.host.say("この PC ではクリップボードに入れられませんでした"); }
      return;
    }
    if (!window.XlsxWriter) return;
    const a = s.rv.ans, cond = [["項目", "値"], ["パネル", s.title], ["数", cellName(s)], ...(a.conds || []).map((c) => [c.what, c.value]), ...(s.sel ? nodeConds(s, s.sel).map((c) => [colName(c.column), keyText(c.value)]) : []), ["行の数", a.total], ["出力", new Date().toLocaleString("ja-JP")]];
    const bytes = await window.XlsxWriter.build([{ name: "明細", rows: [head, ...body], header: true }, { name: "明細の条件", rows: cond, header: true }]);
    const p = (n) => String(n).padStart(2, "0"), d = new Date(), app = document.querySelector('meta[name="tpa-app"]')?.content || "アプリ";
    const safe = (x) => String(x).replace(/[\\/:*?"<>|]/g, "_").slice(0, 40);
    TPA.download(new Blob([bytes], { type: window.XlsxWriter.MIME }), `${safe(app.trim())}_明細_${safe(s.title)}_${safe(scopeName(s))}_${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}_${p(d.getHours())}${p(d.getMinutes())}.xlsx`);
    D.host.say(`明細 ${body.length.toLocaleString()} 行を Excel に出力しました`);
  }
  function openList() {
    const s = D.s, a = s && s.rv.ans; if (!a || !a.parts || a.parts.length !== 1) return;
    const part = a.parts[0], src = a.source || "lot";
    let equip = "";
    if (src === "work") { const x = (D.host.sources() || []).find((y) => y.key === "work"), e = ((x && x.equips) || []).find((y) => y.name === part.name); equip = e ? e.key : ""; }
    const ok = window.LotList && window.LotList.openDrill({ source: src, equip, table: part.table, rowids: part.rowids, panel: s.title, cell: scopeName(s), value: num(a.total) });
    if (ok) close(); else D.host.say("この明細は一覧で開けません");
  }
  const nodeKeys = (el) => { try { return JSON.parse(el.dataset.ddNode); } catch (_) { return null; } };
  function onClick(e) {
    const s = D.s; if (!s) return;
    const b = e.target.closest("button");
    const node = e.target.closest("[data-dd-node]");
    if (!b && node) { const ks = nodeKeys(node); if (ks && !ks.some((k) => k == null)) select(ks); return; }
    if (!b) return;
    if (b.hasAttribute("data-dd-close")) { close(); return; }
    if (b.dataset.ddCrumb != null) { crumbGo(+b.dataset.ddCrumb); return; }
    if (b.dataset.ddAdd != null) { addLevel(b.dataset.ddAdd); return; }
    if (b.dataset.ddRm != null) { const g = s.group.slice(); g.splice(+b.dataset.ddRm, 1); setGroup(g); return; }
    if (b.hasAttribute("data-dd-vx")) { s.val = { agg: "count", column: "" }; setGroup(s.group); return; }
    if (b.hasAttribute("data-dd-tog") && node) { const id = node.dataset.ddNode; if (s.openK.has(id)) s.openK.delete(id); else s.openK.add(id); paintTree(); return; }
    if (b.hasAttribute("data-dd-go") && node) { drillInto(nodeKeys(node)); return; }
    if (b.hasAttribute("data-dd-openall")) { const add = (list, keys) => list.forEach((n) => { const ks = keys.concat([n.k]); if ((n.kids || []).length) { s.openK.add(JSON.stringify(ks)); add(n.kids, ks); } }); add(((s.ans || {}).tree || {}).nodes || [], []); paintTree(); return; }
    if (b.hasAttribute("data-dd-closeall")) { s.openK.clear(); paintTree(); return; }
    if (b.hasAttribute("data-dd-unsel")) { select(s.sel); return; }
    if (b.dataset.ddSort != null) { const c = b.dataset.ddSort; s.rv.desc = s.rv.sort === c ? !s.rv.desc : false; s.rv.sort = c; loadRows(0); return; }
    if (b.dataset.ddSide != null) { sideGo(b.closest(".dd-in"), +b.dataset.ddSide); return; }
    if (b.hasAttribute("data-dd-list")) { openList(); return; }
    if (b.hasAttribute("data-dd-xlsx")) { exportRows("xlsx"); return; }
    if (b.hasAttribute("data-dd-copy")) { exportRows("copy"); }
  }
  function onDbl(e) {
    const f = e.target.closest(".dd2-f[data-dnd-col]"); if (f) { addLevel(f.dataset.dndCol); return; }
    const node = e.target.closest("[data-dd-node]"); if (node && !e.target.closest("button")) { const ks = nodeKeys(node); if (ks && !ks.some((k) => k == null)) drillInto(ks); }
  }
  function onChange(e) {
    const s = D.s, x = e.target;
    if (x.dataset.ddPart != null) { const g = s.group.map((y) => ({ ...y })); g[+x.dataset.ddPart].part = x.value; setGroup(g); return; }
    if (x.matches("[data-dd-agg]")) {
      const nums = Object.keys(s.meta || {}).filter((c) => s.meta[c].numeric);
      s.val = x.value === "sum" || x.value === "avg" ? { agg: x.value, column: nums.includes(s.val.column) ? s.val.column : nums[0] || "" } : { agg: x.value, column: "" };
      setGroup(s.group); return;
    }
    if (x.matches("[data-dd-vcol]")) { s.val = { ...s.val, column: x.value }; setGroup(s.group); }
  }
  function onInput(e) { if (e.target.matches("[data-dd-fq]")) { D.s.fq = e.target.value; const pos = e.target.selectionStart; paintFields(); const q = document.querySelector("#dashDrill [data-dd-fq]"); q.focus(); q.setSelectionRange(pos, pos); } }
  document.addEventListener("click", (e) => { const th = e.target.closest && e.target.closest("#dashDrill th[data-dd-sort]"); if (!th || !D.s) return; const c = th.dataset.ddSort, rv = D.s.rv; rv.desc = rv.sort === c ? !rv.desc : false; rv.sort = c; loadRows(0); });
  document.addEventListener("keydown", (e) => {
    if (!D.s || !document.querySelector("#dashDrill")) return;
    if (e.key === "Enter" && e.target.matches && e.target.matches("#dashDrill [data-dd-node]")) { const ks = nodeKeys(e.target); if (ks) (e.ctrlKey ? drillInto : select)(ks); e.preventDefault(); return; }
    if (e.key !== "Escape" || document.querySelector(".tpa-menu, .us-card, .pv-ghost")) return;
    e.preventDefault();
    if (D.s.sel) select(D.s.sel); else if (D.s.hist.length) crumbGo(D.s.hist.length - 1); else close();
  });
  window.addEventListener("resize", () => { clearTimeout(D.rt); D.rt = setTimeout(() => { if (D.s) paintRows(); }, 120); });

  /** 押した数の印（橙の枠）と押したパネル（橙の縁と影。窓を閉じた後に、どの数を見ていたかが分かる）。窓の下で描き直されても付け直す */
  function mark() {
    const g = grid(); if (!g) return null;
    g.querySelectorAll(".dd-src").forEach((x) => x.classList.remove("dd-src"));
    g.querySelectorAll(".db-p.dd-keep").forEach((x) => x.classList.remove("dd-keep"));
    const s = D.s; if (!s) return null;
    const pe = g.querySelector(`.db-p[data-id="${CSS.escape(s.panelId)}"]`); if (!pe) return null;
    pe.classList.add("dd-keep");
    const el = [...pe.querySelectorAll("[data-dr]")].find((x) => x.dataset.dr === s.dr);
    if (el) el.classList.add("dd-src");
    return pe;
  }
  function close() { D.s = null; paint(); }

  const api = {
    mount(host) { D.host = host; },
    open, close, closeAll: close, sync: mark,
    isOpen: () => !!D.s,
    hintSeen: () => { try { return !!TPA.local.get(HINT_KEY, 0); } catch (_) { return true; } },
    markHint: () => { try { TPA.local.set(HINT_KEY, 1); } catch (_) { /* 覚えられなくてよい */ } },
    _paint: () => paint(),
    /** 評価関数（ui-eval-drill.mjs）の見る口 */
    _state: () => {
      const s = D.s; if (!s) return { open: false, tabs: [], cur: -1 };
      const a = s.ans || {}, rv = s.rv.ans || {}, cur = { title: s.title, cell: s.ans ? cellName(s) : "", total: a.total, all: a.all, lots: a.lots, check: a.check, unsupported: a.unsupported, loaded: s.rv.rows.length, rowsTotal: rv.total, err: s.err || s.rv.err, loading: s.loading || s.rv.loading };
      return { open: true, tabs: [cur], cur: 0, path: s.path.map((p) => ({ column: p.column, part: p.part, value: p.value })), group: s.group.map((g) => ({ ...g })), val: { ...s.val }, sel: s.sel, tree: a.tree || null, depth: s.hist.length };
    },
    _addLevel: (c) => addLevel(c), _drill: (keys) => drillInto(keys), _select: (keys) => select(keys), _crumb: (i) => crumbGo(i),
  };
  window.DashDrill = api;
  if (window.DashDrillHost) api.mount(window.DashDrillHost);
})();
