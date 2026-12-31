/* =========================================================================
   ダッシュボードのパネルの中身（版 3.37.0。グリッドと組み立ては dashboard.js・dashboard-editor.js）
   パネルの大きさに合わせて描く（スクロールしない）:
     数字（kpi）   … 値の総計を大きく。字の大きさはパネルの高さと幅で決める。値が 2 つ以上なら 2 つ目からは下に小さく
     グラフ        … 集計表と同じ描き方（lotlist-pivot-charts.js）を、パネルの幅・高さ・詰めた形（compact）で。
                     種類の段（設備・仕掛区分など）は、入る数だけ（大きい順にしていれば上位）を描き、残りの数を下に出す
     表（none）    … 集計表と同じ表。字と行の高さを詰めて収め、それでも入らない行は「ほか n 行」
     合わせた表（board）… 行の段を共通にして列のまとまりを横に並べる（版 3.38.0。設備ごとの仕掛と前日の実績はこの形）。表と同じ詰め方
   数え方はサーバー（POST /api/dashboard/query → 前の版の pivot の query_many）。ここは答えを描くだけ
   ========================================================================= */
(function () {
  "use strict";
  const { esc } = TPA;
  /** 数字のパネルの明細の鍵（版 3.126.0。総計＝行も列も空）。j は値の番号 */
  const DR = (j) => ` data-dr="${esc(JSON.stringify({ r: [], c: [], m: j }))}"`;
  const C = window.LotListPivotCharts;
  const PART_NAME = { date: "年月日", ym: "年月", year: "年", month: "月", weekday: "曜日", hour: "時", bin: "区間" };
  const CATEGORY = new Set(["column", "bar", "lollipop", "pareto", "waterfall", "donut", "treemap", "stack", "stack100", "hstack", "hstack100", "box", "violin"]);   // 種類の段を並べる形（入る数だけ描く）
  /* 色（2026-10-grid の 2 回目）: 色＝データの種類。仕掛（データ元）＝藍・作業実績＝青緑・品質データ＝琥珀（1 枚の表の仕掛の棒・実績の濃淡も同じ）。
     種類の少ない段（8 つまで。仕掛区分など）の 1 系列の棒・ドーナツは、名前ごとに決まった色（どのパネルでも同じ名前は同じ色） */
  const SOURCE_COLOR = { lot: "#b5822a", work: "#2f7d78", src: "#3f6591" };
  // 合わせるデータの役割の色（組む所の札・全体の表の行の頭・グラフの系列で同じ）。差＝灰・達成率＝琥珀
  const ROLE_COLOR = { target: "#7658ae", actual: "#2f7d78", "": "#5a6f77", diff: "#5a6f77", rate: "#b5822a" };
  const kindOf = (src) => (src === "lot" ? "lot" : src === "work" ? "work" : "src");
  const colorOf = (src) => SOURCE_COLOR[kindOf(src)];
  // 名前ごとの色は、データの種類の色（藍・青緑・琥珀）を使わない（区分の色が「作業実績」などと読めないように。2026-10-grid の 2 回目の指摘）
  // 警告の赤（前日 0 本の札・読めない）と近い赤・桃も使わない（3 回目の指摘）
  // 長期推移・設備の実力（版 3.136.0）: 凡例は低いパネルでも出す（色がどの設備か・どの線が何の平均かを言う所。採点 1 回目の指摘 2: 1280 で消えた）
  const LONG = new Set(["longterm", "capacity"]);
  const CAT = C.CAT;   // 種類の色（版 3.121.0 から集計表と同じ物: lotlist-pivot-charts.js の catColors）
  /* 色の組（版 3.39.0。書式 palette。利用者の要望 7）: "" はデータの種類の色（今まで）。版 3.69.0 から組は dashboard-style.js に
     （カラフル・単色の濃淡・自分で作った組 custom〈fmt.pcolors〉。利用者の要望 2026-11-04 の 2） */
  const ST = window.DashStyle, PALETTES = ST.PALETTES;
  /** パネルごとに描いた系列・項目の色（名前 → 色）。組む所の「系列」の見本に使う（描いた色そのもの） */
  const drawn = new Map();
  const drawnSer = new Map();     // パネルごとに描いた系列の形と目盛り（名前 → {kind, axis}。組む所の「自動（棒）」。版 3.46.0）
  const hash = (t) => { let h = 0; for (const ch of String(t)) h = (h * 31 + ch.codePointAt(0)) >>> 0; return h; };
  /** その図の名前の並び → 名前ごとの色（名前で決まる色。図の中で同じ色が重なれば次の色へ＝同じ図に同じ色は出さない） */
  const catColors = (names, list = CAT) => C.catColors(names, list);
  /** 設備を手で並べたパネル（eorder）の系列の色の番号: 決まった順（p._eqs。作業実績の設備の並び。無い元は名前の順）のときの番号のまま
      （並べ替えても、同じ設備は同じ色。版 3.182.0）。設備のほかの名前（グループ）は、いまの並びのまま先頭に。手で並べていなければ null */
  function handRank(p, names) {
    if (!(p.eorder || []).length) return null;
    const eqs = p._eqs || [...names].sort(), at = new Map([...names].sort((a, b) => eqs.indexOf(a) - eqs.indexOf(b)).map((n, i) => [n, i]));
    return (n, k) => at.get(n) ?? k;
  }
  /** パネルの系列の色の並び（色の組を選んでいればその組。無ければデータの種類の色から） */
  function seriesColors(p) {
    if (p._facetColor) return [p._facetColor, ...C.COLORS.filter((c) => c !== p._facetColor)];   // 並べる: その設備の色（重ねるときの系列の色と同じ）
    const pal = ST.paletteOf(p.fmt);
    if (pal) return pal.c.concat(C.COLORS.filter((c) => !pal.c.includes(c)));
    const src = colorOf(p.source);
    return [src, ...C.COLORS.filter((c) => c !== src)];
  }

  /* ---- 名前（集計表と同じ言葉。列はそのままの名前） ---- */
  const workdayName = (p) => `作業日（${(p && p.basis) === "cal" ? "太陽暦" : "現場歴"}）`;
  const dimName = (x, p) => (x.column === "@equip" ? "設備" : x.column === "@egroup" ? `設備グループ${x.part && x.part !== "@panel" ? `（${x.part}）` : ""}` : x.column === "@shift" ? "直"
    : x.column === "@workday" ? workdayName(p) + (x.part ? `（${{ ym: "年月", year: "年" }[x.part] || ""}）` : "")
      : x.column + (x.part ? `（${PART_NAME[x.part] || x.part}）` : ""));
  // 別のデータを合わせた答え（版 3.40.0。link）の値は、サーバーが役割つきの名前（目標：仕掛のロット数 など）を付ける
  /** 別のデータと合わせた答えの系列の色: 役割の色。データどうしの計算（版 3.183.0）があるときは、元の数を落ち着いた色・計算を強い色で 1 つずつ分ける */
  let calcCols = null;               // 色は CSS の札（dashboard.css の --lc-side-*・--lc-ink-*）で決め、ここは札を読む（読めない間は覚えない）
  const calcColors = () => {
    if (calcCols) return calcCols;
    const cs = getComputedStyle(document.documentElement), of = (k) => [1, 2, 3, 4].map((i) => cs.getPropertyValue(`--lc-${k}-${i}`).trim()), got = { side: of("side"), ink: of("ink") };
    if (got.side.every(Boolean) && got.ink.every(Boolean)) calcCols = got;
    return got;
  };
  const linkColors = (ms) => {
    const { side, ink } = calcColors(), calc = ms.some((x) => x.role === "calc");
    return ms.map((x) => (x.role === "calc" ? ink[(x.calc || 0) % 4] : calc && !x.role ? side[(x.side || 0) % 4] : ROLE_COLOR[x.role]) || ROLE_COLOR.diff);
  };
  /** 役割（目標・実績）の後ろに置くデータの名（版 3.194.0）: 役割の「実績」と元の「実績」が同じ字で重なったので「実績のデータ」と言う */
  const dataOf = (n) => (!n || n.endsWith("データ") ? n : `${n}のデータ`);
  const measName = (m) => (m.role != null && m.name ? m.name : C.measLabel(m));
  /** 見出し・数字の名前に出す字（版 3.92.0）: 計算の式を出さない値は式を外す（系列の色・書式の鍵は measName のまま） */
  const headName = (m) => (m.role != null && m.name ? m.name : C.measHead(m));
  /** グラフの系列・系列ごとの書式の名前（版 3.138.0。利用者の不具合 2026-12-04: 見出しを「式を出さない」にしても、グラフの凡例・題に［値÷1000］が出た）:
      見出しの字（headName）。式を外した名が別の値と同じになるときだけ、式つきの名で見分ける */
  function seriesNamer(ms) {
    const hs = (ms || []).map(headName);
    return (m) => { const h = headName(m); return hs.filter((x) => x === h).length > 1 ? measName(m) : h; };
  }
  /** 値 m の系列の名と、前の名（式つきの名・式を外した名）。系列ごとの書式は前の名で決めた物も引く（式を出す・出さないを替えても色が残る） */
  const serAliases = (ms, m) => { const n = seriesNamer(ms)(m); return [n, ...[measName(m), headName(m)].filter((x, i, a) => x !== n && a.indexOf(x) === i)]; };
  /** 書式の系列ごとの色・書式（fmt.colors・fmt.series）を、いまの系列の名で引ける形に（前の名で決めた物を写す。元は変えない） */
  function serFmt(fm, ms) {
    let out = fm || {};
    ["colors", "series"].forEach((k) => {
      const src = out[k]; if (!src) return;
      let map = null;
      (ms || []).forEach((m) => { const [n, ...old] = serAliases(ms, m); const o = src[n] == null && old.find((x) => src[x] != null); if (o) { map = map || { ...src }; map[n] = src[o]; } });
      if (map) out = { ...out, [k]: map };
    });
    return out;
  }
  const md = (iso) => { const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso || ""); return m ? `${+m[2]}/${+m[3]}` : iso || ""; };
  /** 期間の見せ方（「前日 10/15（現場歴）」「直近 14 日 10/2〜10/15」）。設備で日が違えば、いちばん多い範囲 */
  function periodText(p, d) {
    if (d && d.window && window.DashOps) return DashOps.winText(p, d);     // 稼働のガントの見る範囲（版 3.161.0）
    const pr = d && d.period;
    if (!pr) return "";
    const r = (pr.ranges || [])[0], basis = pr.column === "@workday" ? `（${(p && p.basis) === "cal" ? "太陽暦" : "現場歴"}）` : `（${pr.column}）`;
    const span = r ? (r.from === r.to ? md(r.from) : `${md(r.from)}〜${md(r.to)}`) : "";
    const name = PERIOD_N[pr.kind] ? periodWord(pr) : pr.kind === "range" ? "" : pr.name;     // 日付で決めた期間は日付だけ（版 3.52.0。1280 の数字のパネルで添え書きが 2 段に折れた）
    return `${name ? name + " " : ""}${span}${basis}${(pr.ranges || []).length > 1 ? "・設備で日が違います" : ""}`;
  }

  /* ---- 表の形（集計表と同じ buildModel）。種類の段は並べ替え・上位 N を当てる ---- */
  function modelOf(p, d) {
    const b = p.body || {};
    const s = { sub: !!b.sub && p.visual === "none", grand: !!b.grand, chart: p.visual, chartAt: b.chartAt || 0, labels: (p.fmt || {}).labels ? (p.fmt.labels !== "none") : b.labels !== false, split: false, month: "" };
    const m = C.buildModel(d, s);
    return { m, s };
  }
  /** パネルのヒートマップに描く行の数（1 行に数が入る高さ。前は日付の字が上下で触れ合った。版 3.220.0。GPUI の heat_fit と同じ式） */
  const heatFit = (p, d, H) => Math.max(2, Math.floor((H - 26 - (H >= 120 && (p.fmt || {}).legend !== "none" ? 20 : 0) - (d.dims.cols.length > 1 ? 14 : 0)) / 15));
  /** 行の葉を並べ替え（大きい順・小さい順）、入る数（fit）か上位 N（top）に切る → {m, rest}（rest＝描かなかった行の数） */
  function trimRows(m, p, fit) {
    // 小計のある表（版 3.40.0）は、グループの下に小計が来る並びのまま（並べ替え・上位で小計の行が後ろへ回らない）
    if (m.rows.some((r) => r.type === "sub")) return { m, rest: 0, total: m.rows.filter((r) => r.type === "data").length };
    const data = m.rows.filter((r) => r.type === "data"), other = m.rows.filter((r) => r.type !== "data");
    const j = Math.min((p.body || {}).chartAt || 0, Math.max(0, m.M - 1)), all = m.cols.find((c) => c.type === "all") || m.cols[m.cols.length - 1] || { type: "all", path: [] };
    const val = (r) => { const v = m.value(r, { type: "all", path: [] }, j); return v == null ? (m.value(r, all, j) || 0) : v; };
    let rows = data.slice();
    if (p.sort === "desc") rows.sort((a, b) => val(b) - val(a));
    else if (p.sort === "asc") rows.sort((a, b) => val(a) - val(b));
    const limit = Math.max(1, Math.min(p.top || Infinity, fit || Infinity));
    const rest = Math.max(0, rows.length - limit);
    // 日付の並び（並べ替え・上位 n なし）で幅に入らないときは、新しい方を残す（版 3.140.0。前は古い方から入るだけ描き、いちばん新しい日〈前日〉を落とした）
    const newest = rest > 0 && !p.sort && !p.top && C.isTimeDim(((p.body || {}).rows || [])[0]);
    rows = newest ? rows.slice(-limit) : rows.slice(0, limit);
    // 「設備 → 日付」の棒を幅（横棒は高さ）で切るとき: 端の設備が 3 本以下しか入らなければ設備の切れ目で止め、出した設備と残りの数を言う（版 3.184.0。前は名前の入らない 1 本が端に残った）
    let span = "";
    const dims = (p.body || {}).rows || [];
    if (rest > 0 && !p.sort && !p.top && !newest && dims.length > 1 && C.isTimeDim(dims[dims.length - 1]) && ["column", "time", "lollipop", "bar"].includes(p.visual)) {
      const up = (r) => m.rowName({ path: r.path.slice(0, -1) }), end = up(rows[rows.length - 1]), part = rows.filter((r) => up(r) === end).length;
      if (part <= 3 && part < rows.length && part < data.filter((r) => up(r) === end).length) rows = rows.slice(0, -part);
      const last = rows.length && up(rows[rows.length - 1]), cut = rows.filter((r) => up(r) === last).length < data.filter((r) => up(r) === last).length;
      const names = [...new Set(rows.map(up))], left = new Set(data.map(up)).size - names.length;
      const unit = dims.length === 2 && dims[0].column === "@equip" ? "設備" : "組";
      span = `（${names.length > 1 ? `${names[0]}〜${names[names.length - 1]}` : names[0]}${cut ? " の途中" : ""}${left ? `・ほか ${left} ${unit}` : ""}）`;
    }
    // whole … 並びのまま切った図の棒の長さは、描かなかった行も入れた最大に合わせる（ANF の 1 だけが並ぶと、どれも右端まで伸びて多く見えた。版 3.185.0）
    const unit = dims.length > 1 ? "行" : C.isDay(dims[0]) ? "日" : (dims[0] || {}).column === "@equip" ? "設備" : "行";      // 数の単位
    return { m: { ...m, rows: rows.concat(other), whole: rest > 0 && !p.sort && !p.top ? data : null }, rest: data.length - rows.length, total: data.length, newest, span, unit };
  }

  /** 上位 N で切った表（版 3.92.0）: 切った行を「その他（n 行）」の 1 行にまとめ、総計をその表の行の足し上げにする（表の中で数が合う）。
      足し上げられる値（件数・ロット数・合計・個数で、割合などの見せ方でない物）だけ。平均・最大などは「その他」を空にし、総計はサーバーの全体のまま。
      ロット数は行ごとのロットの数を足すので、同じロットが 2 つの行にあると全体のロットの数（重ならない数）より大きくなる（表の中で合わせることを先にした） */
  function withOther(t, m0, d) {
    if (!t.rest) return t;
    const data = m0.rows.filter((r) => r.type === "data"), kept = new Set(t.m.rows.filter((r) => r.type === "data"));
    const cut = data.filter((r) => !kept.has(r)), add = d.measures.map((x) => C.ADDITIVE.has(x.agg) && !x.show);
    const other = { type: "other", path: [], n: cut.length };
    const sum = (rows, c, j) => rows.reduce((a, r) => { const v = m0.value(r, c, j); return typeof v === "number" ? a + v : a; }, 0);
    const value = (r, c, j) => {
      if (r.type === "other") return add[j] ? sum(cut, c, j) : null;
      if (r.type === "grand" && add[j]) return sum(data, c, j);
      return m0.value(r, c, j);
    };
    const rows = t.m.rows.filter((r) => r.type === "data"), rest = t.m.rows.filter((r) => r.type !== "data");
    return { ...t, m: { ...t.m, value, rows: [...rows, other, ...rest] } };
  }

  /* ---- 値の見せ方（版 3.43.0。書式の配置・字。Excel のセルの書式の「配置」「フォント」に当たる） ----
     align: left・center・right（数字・表のセルの横の置き場）・valign: top・middle・bottom（数字の縦の置き場）・
     nsize: s・l・xl（字の大きさ。数字は入りきらなければ縮める）・bold: off（太字にしない）・ncolor: 字の色（表示形式の [赤] などが先） */
  const SIZE_RATE = { s: 0.75, l: 1.25, xl: 1.5 };
  function look(box, fm) {
    const f = fm || {};
    const set = (k, v) => { if (v) box.dataset[k] = v; else delete box.dataset[k]; };
    set("al", f.align); set("va", f.valign); set("nz", f.nsize); set("nb", f.bold === "off" ? "off" : "");
    if (f.ncolor) box.style.setProperty("--dp-nc", f.ncolor); else box.style.removeProperty("--dp-nc");
  }
  /** 数字の自動の単位（本・ロット・件）。表示形式に単位の字（"本" など）を入れたら、そちらに任せて出さない */
  const autoUnit = (p, m) => {
    if (m && m.utext != null) return esc(m.utext);     // 値ごとの単位（版 3.92.0。組む所の値の計算の段で決めた字。空は単位なし）
    const u = (p.fmt || {}).utext;
    if (u != null) return esc(u);          // 書式の「単位」で決めた字（版 3.45.0。空なら単位を出さない）
    if (!m || ((p.fmt || {}).num && window.NumFormat && NumFormat.hasLiteral(p.fmt.num))) return "";
    return m.agg === "lots" ? (p.source === "work" ? "本" : "ロット") : m.agg === "count" ? "件" : "";
  };

  /* ---- 数字（kpi） ---- */
  /** 数字の形で見せる順: データどうしの計算（不良率など。版 3.183.0）があれば計算を先（大きい数）、元の数は後。at … 答えの値の番号（明細の鍵） */
  function kpiOrder(d) {
    const cell = (d.cells || []).find((x) => !x.r.length && !x.c.length), all = d.measures || [], v = cell ? cell.v : [];
    const at = all.map((_, i) => i), calc = at.filter((i) => all[i].role === "calc"), ord = calc.concat(at.filter((i) => all[i].role !== "calc"));
    // 計算がそろう期間だけの計なら、並べる元の数もその計に使った数（−2,765 の下に、引いても合わない全部の計を並べない）
    const used = TPA.linkCalc.spans(d, String)[0], use = (i) => (used && all[i].side != null && all[i].role !== "calc" ? used.terms[TPA.linkCalc.MARKS[all[i].side]] ?? v[i] : v[i]);
    return { at: ord, ms: ord.map((i) => all[i]), vals: cell ? ord.map(use) : [], span: used ? used.span : "" };
  }
  function kpi(box, p, d0, W, H, sub1 = "") {
    const { at, ms, vals, span } = kpiOrder(d0), sub0 = [span, sub1].filter(Boolean).join("　"), d = { ...d0, measures: ms }, main = vals[0], fm = p.fmt || {};
    if ((fm.kpi === "bar" || fm.kpi === "gauge") && typeof main === "number" && fm.target) return kpiTarget(box, p, d, W, H, sub0, main);
    if ((fm.kpair === "side" || fm.kpair === "stack") && vals.length > 1) return kpiPair(box, p, d, W, H, sub0, vals, at);
    const fm0 = numOnly(fm, ms[0]);          // 値の桁（版 3.50.1）を重ねた書式（単位は下の小さな字で 1 回だけ）
    const text = main == null ? "–" : C.numText(main, fm0);
    const unit = autoUnit(p, ms[0]);
    // 字の大きさ: 高さの 5 割・幅に収まる大きさ（数字 1 字 ≒ 0.6em・単位は 1 字 ≒ 0.34em〈字の 0.32 倍の大きさ〉）の小さい方。14〜88px
    // 添え書き（期間・元）の置き場は、組む所の ④ で選んだとおり（kmeta: 無し＝数の下・top＝数の上・row＝数の横に 1 列）。
    // 前は低いパネル（中身の高さ 96px 未満）を黙って横 1 列にしていた。編集中と確定後でパネルの高さが違うと、同じ設定なのに
    // 片方は下・片方は横になり、組む所で「期間を下」を押しても見本が横のままだった（利用者の報告 2026-11-11）。
    // いまは選んだ置き場を変えない。入りきらなければ数を縮め、それでも入らなければ添え書きを 11px にし、なお入らなければ添え書きを出さない（squeeze）。
    // 数が 16px 未満になる形・それでも入らない形は、組む所の ④ で知らせる（kfit）
    const row = fm.kmeta === "row", top = fm.kmeta === "top";
    const metaH = sub0 ? 22 : 0;                    // 添え書き（1 行・12px の字で高さ 17px）と間（4px）の分
    const room = row ? H : H - metaH;
    const wide = row ? W * 0.55 : W - 8;   // 横に並べるときは、数に幅の 55% まで（残りは添え書き）
    const z = SIZE_RATE[fm.nsize] || 1;    // 書式の字の大きさ（版 3.43.0）。入りきらなければ下で縮める
    // 低いパネル（数の高さの空きが 100px 未満）は、空いた高さいっぱいまで（下・上でも横 1 列と同じ大きさに近づける）
    const rate = row ? 0.92 : room < 100 ? 0.9 : vals.length > 1 ? 0.42 : 0.56;
    const size = Math.round(Math.max(14, Math.min(88 * z, room * rate * z, wide / Math.max(2, text.length * 0.62 + unit.length * 0.36 + 0.2))));
    const sub = vals.slice(1, 4).map((v, i) => `<span><small>${esc(headName(ms[i + 1]))}</small><b>${C.numHtml(v, C.measFmt(fm, ms[i + 1]))}</b></span>`).join("");
    const metaHtml = sub0 ? `<small class="dp-kmeta" title="${esc(sub0)}"${row ? ` style="-webkit-line-clamp:${Math.max(1, Math.min(2, Math.floor(H / 16)))}"` : ""}>${esc(sub0)}</small>` : "";
    box.innerHTML = `<div class="dp-kpi${row ? " is-row" : ""}">${top ? metaHtml : ""}<b class="dp-num" style="font-size:${size}px"${main == null ? "" : DR(at[0])}>${main == null ? "–" : C.numHtml(main, fm0)}<small>${unit}</small></b>`
      + (sub && room > size + 40 ? `<div class="dp-ksub">${sub}</div>` : "")
      + (top ? "" : metaHtml) + "</div>";
    // 描いた後に、いま居る面に収まるまで数を小さくする（測った時と面の大きさが違っても、はみ出さない）
    const num = box.querySelector(".dp-num"), limit = box.clientHeight || H;
    // 横に並べる形は、数そのものが収まるかだけを見る（添え書きは 2 行で切る。添え書きが長いと数が 14px まで縮んだ: 版 3.41.0）
    const over = row ? () => box.scrollHeight > limit + 1 || num.getBoundingClientRect().height > limit + 1 || num.offsetWidth > W * 0.62 || spill(box) : () => box.scrollHeight > limit + 1 || box.scrollWidth > box.clientWidth + 1 || spill(box);
    for (let f = size; f > 12 && over(); f -= 1) num.style.fontSize = `${f - 1}px`;   // 1px ずつ（版 3.149.0。2px だと開始の大きさの偶奇で、低いカードの「特大」が「中」より 1px 小さく止まった）
    squeeze(box, over);
  }
  /** 選んだ置き方のまま数を縮めても入らない: まず添え書きを 11px にする。それでも入らない（1280 の 1 段のパネルは中身の高さが 20px ほどで、
      数と添え書きを上下に重ねる高さが無い）ときは、置き場は変えずに添え書きを出さず（中身は数の説明〈title〉に）、数を入るだけ大きくし直す。
      数が 16px 未満・添え書きを出せない形は「きつい」の印（組む所の ④ で、どう直せば出せるかを知らせる） */
  function squeeze(box, over) {
    const meta = box.querySelector(".dp-kmeta"), kpi = box.querySelector(".dp-kpi"), nums = [...box.querySelectorAll(".dp-num")];
    const px = () => Math.min(...nums.map((x) => parseFloat(x.style.fontSize) || 99));
    if (meta && over()) meta.style.fontSize = "11px";
    let hid = false;
    if (meta && over()) {
      meta.hidden = true; hid = true;
      if (kpi) kpi.title = meta.title;
      const cap = Math.min(88, box.clientHeight);
      for (let f = px() + 2; f <= cap; f += 2) {
        nums.forEach((x) => { x.style.fontSize = `${f}px`; });
        if (over()) { nums.forEach((x) => { x.style.fontSize = `${f - 2}px`; }); break; }
      }
    }
    if (!kpi) return;
    if (px() < 16 || hid || over()) kpi.dataset.ktight = `${Math.round(px())}${hid ? " hid" : ""}`; else delete kpi.dataset.ktight;
  }
  /** 数・名前・添え書きが中身の枠の外へ出ているか（縦の真ん中に寄せた形は、上へあふれても scrollHeight に出ないので枠と比べる） */
  function spill(box) {
    const b = box.getBoundingClientRect();
    return [...box.querySelectorAll(".dp-num,.dp-kmeta,.dp-kv>small,.dp-ksub")].some((x) => { if (x.hidden) return false; const r = x.getBoundingClientRect();
      return r.top < b.top - 0.5 || r.bottom > b.bottom + 0.5 || r.left < b.left - 0.5 || r.right > b.right + 0.5; });
  }

  /** 数の字だけの書式（値ごとの単位〈suffix〉は外す。単位は数の後ろの小さな字で 1 回だけ出す。版 3.92.0） */
  const numOnly = (fm, m) => { const f = C.measFmt(fm, m); return f.suffix == null ? f : { ...f, suffix: undefined }; };
  /** 数字のパネルで 2 つ以上の値を同じ大きさで並べる（版 3.92.0。利用者の要望 2026-11-10 の 5。3 回目の採点で決めた F3）:
      side＝左右に並べ、間に仕切りの線（単位と線の間は 8px 以上）・stack＝上下に並べ、数の右端をそろえる。名前は各数の上（左右）か左（上下）。
      添え書き（期間・元）は kmeta（top＝上・無し＝下・row＝数の右横に 1 列。版 3.96.0 で横 1 列も効くように）。入りきらなければ、どの数も同じだけ縮める（単位より先に数を縮める） */
  function kpiPair(box, p, d, W, H, sub0, vals, at) {
    const fm = p.fmt || {}, ms = d.measures || [], side = fm.kpair === "side", n = Math.min(3, vals.length);
    const items = vals.slice(0, n).map((v, i) => ({ name: headName(ms[i]), text: v == null ? "–" : C.numText(v, numOnly(fm, ms[i])), html: v == null ? "–" : C.numHtml(v, numOnly(fm, ms[i])), unit: autoUnit(p, ms[i]) }));
    const row = fm.kmeta === "row", top = fm.kmeta === "top";
    const z = SIZE_RATE[fm.nsize] || 1, room = H - (sub0 && !row ? 20 : 0), Wn = row && sub0 ? W * 0.62 : W;   // 横 1 列は、数に幅の 62% まで（残りは添え書き）
    const longest = Math.max(...items.map((x) => x.text.length * 0.62 + x.unit.length * 0.36 + 0.4));
    const size = Math.round(Math.max(14, Math.min(72 * z, (side ? room - 18 : room / n - 14) * 0.9 * z, ((side ? Wn / n : Wn * 0.7) - 28) / longest)));
    const metaHtml = sub0 ? `<small class="dp-kmeta" title="${esc(sub0)}">${esc(sub0)}</small>` : "";
    const cells = items.map((x, i) => `<div class="dp-kv"><small>${esc(x.name)}</small><b class="dp-num" style="font-size:${size}px"${vals[i] == null ? "" : DR(at[i])}>${x.html}<small>${x.unit}</small></b></div>`).join("");
    box.innerHTML = `<div class="dp-kpi is-pair${row ? " is-row" : ""}">${top ? metaHtml : ""}<div class="dp-kpair ${side ? "is-side" : "is-stack"}">${cells}</div>${top ? "" : metaHtml}</div>`;
    const nums = [...box.querySelectorAll(".dp-num")], pair = box.querySelector(".dp-kpair"), limit = box.clientHeight || H;
    // 数（単位まで）が札の中身の幅に入るか（札の右の余白〈仕切りの線との間〉に入り込まない）。
    // 上下に 2 つ（is-stack）の札は display:contents で枠が無い（測ると幅 0 で、いつも「入らない」になり数が 12px まで縮んでいた）。並びの幅で見る
    const inBox = (c) => { if (getComputedStyle(c).display === "contents") return true;
      const num = c.querySelector(".dp-num"), end = num.lastElementChild || num, r = c.getBoundingClientRect(), cs = getComputedStyle(c);
      const z = c.offsetWidth ? r.width / c.offsetWidth : 1;     // 組む所は縮めて見せる（transform）: 余白も同じだけ縮めて比べる（縮めた枠と縮めない余白を比べて、数が 12px まで縮んでいた）
      return end.getBoundingClientRect().right <= r.right - (parseFloat(cs.paddingRight) + parseFloat(cs.borderRightWidth)) * z + 0.5; };
    const over = () => box.scrollHeight > limit + 1 || box.scrollWidth > box.clientWidth + 1 || pair.scrollWidth > pair.clientWidth + 1 || (row && sub0 && pair.offsetWidth > W * 0.66)
      || [...pair.children].some((c) => c.scrollWidth > c.clientWidth + 1 || !inBox(c)) || spill(box);
    for (let f = size; f > 12 && over(); f -= 2) nums.forEach((x) => { x.style.fontSize = `${f - 2}px`; });
    // 空きがあれば大きくする（見積もりは数字 1 字を広めに数えるので、広いパネルで数が小さく下が空いた。作った後の採点）
    const cap = Math.min(88 * z, (side ? room : room / n) * 0.6);      // 1 つの数のパネルと同じ割合（高さの 6 割まで）
    for (let f = parseFloat(nums[0].style.fontSize) + 2; f <= cap; f += 2) {
      nums.forEach((x) => { x.style.fontSize = `${f}px`; });
      if (over()) { nums.forEach((x) => { x.style.fontSize = `${f - 2}px`; }); break; }
    }
    squeeze(box, over);
  }

  /** 数字の形（版 3.39.0。書式 kpi）: 目標に対する進み。bar＝数と、目標までの横の棒（達成率）・gauge＝半円のメーター（真ん中に数・下に達成率） */
  function kpiTarget(box, p, d, W, H, sub0, v) {
    const fm = p.fmt, t = fm.target, rate = v / t, col = seriesColors(p)[0], fill = Math.max(0, Math.min(1, rate));
    const unit = autoUnit(p, d.measures[0]);
    const rateText = `${Math.round(rate * 1000) / 10}%`, ok = rate >= 1;
    if (fm.kpi === "gauge") {
      const R = Math.max(24, Math.min(H - 34, W / 2 - 12)), cx = W / 2, cy = R + 6, a = Math.PI * (1 - fill);
      const pt = (ang, r) => `${(cx + r * Math.cos(ang)).toFixed(1)},${(cy - r * Math.sin(ang)).toFixed(1)}`, th = Math.max(8, R * 0.22);
      const arc = (from, to, c) => `<path d="M${pt(from, R)}A${R},${R} 0 0 1 ${pt(to, R)}" fill="none" stroke="${c}" stroke-width="${th}" stroke-linecap="butt"/>`;
      box.innerHTML = `<div class="dp-gauge"><svg viewBox="0 0 ${W} ${cy + 4}" width="${W}" height="${cy + 4}" role="img" aria-label="目標 ${esc(C.numText(t, fm))} に対して ${esc(rateText)}">`
        + arc(Math.PI, 0, "#e4e9ee") + (fill > 0 ? arc(Math.PI, a, col) : "")
        + `<text x="${cx}" y="${cy - R * 0.18}" text-anchor="middle" class="dp-gnum" style="font-size:${Math.round(Math.max(14, Math.min(54, R * 0.5)))}px">${esc(C.numText(v, fm))}<tspan class="dp-gunit">${unit}</tspan></text></svg>`
        + `<div class="dp-grate"><b class="${ok ? "is-ok" : ""}">${ok ? "✓ " : ""}達成 ${esc(rateText)}</b><small>目標 ${esc(C.numText(t, fm))}${unit}</small>${sub0 ? `<small class="dp-kmeta" title="${esc(sub0)}">${esc(sub0)}</small>` : ""}</div></div>`;
      return;
    }
    if (H < 90) {          // 低いパネル（1 段）: 数・棒・達成率を 1 行に（添え書きは札の題に）
      const sz = Math.round(Math.max(14, Math.min(40, H * 0.62)));
      box.innerHTML = `<div class="dp-kbar is-row" title="目標 ${esc(C.numText(t, fm))}${unit}${sub0 ? `　${esc(sub0)}` : ""}"><b class="dp-num" style="font-size:${sz}px">${C.numHtml(v, fm)}<small>${unit}</small></b>`
        + `<div class="dp-track" role="img" aria-label="目標 ${esc(C.numText(t, fm))} に対して ${esc(rateText)}"><i style="width:${(fill * 100).toFixed(1)}%;background:${col}"></i></div>`
        + `<span class="dp-krate${ok ? " is-ok" : ""}">${ok ? "✓ " : ""}${esc(rateText)}<small>／${esc(C.numText(t, fm))}${unit}</small></span></div>`;
      return;
    }
    const size = Math.round(Math.max(14, Math.min(64, (H - 40) * 0.62, (W - 8) / Math.max(2, C.numText(v, fm).length * 0.62 + 1))));
    box.innerHTML = `<div class="dp-kbar"><div class="dp-krow"><b class="dp-num" style="font-size:${size}px">${C.numHtml(v, fm)}<small>${unit}</small></b><span class="dp-krate${ok ? " is-ok" : ""}">${ok ? "✓ " : ""}${esc(rateText)}</span></div>`
      + `<div class="dp-track" role="img" aria-label="目標 ${esc(C.numText(t, fm))} に対して ${esc(rateText)}"><i style="width:${(fill * 100).toFixed(1)}%;background:${col}"></i></div>`
      + `<small class="dp-kmeta">目標 ${esc(C.numText(t, fm))}${unit}${sub0 ? `　${esc(sub0)}` : ""}</small></div>`;
  }

  /* ---- グラフ ---- */
  /** k … 1 行に並べる系列の数（横棒を列で分けたとき）: 棒が 6px（棒ごとに名を書く 5 つからは、数字の高さが入る 9px）より細くならない行の数にする（前は行を詰めて、棒と字が重なって読めなかった。版 3.185.0） */
  function fitCount(kind, W, H, k = 1) {
    if (kind === "bar" && k > 1) return Math.max(1, Math.floor((H - 28) / Math.max(17, k < 5 ? k * 6 / 0.86 : k * 9 / 0.94)));
    if (kind === "bar" || kind === "hstack" || kind === "hstack100") return Math.max(2, Math.floor((H - 28) / 17));     // 横の形: 1 行 17px（積み上げ横棒は下に目盛り）
    if (["donut", "treemap", "pareto", "waterfall"].includes(kind)) return Infinity;     // 全体を分ける形は全部の行を渡し、入らない分は図が「その他」にまとめる（前は先頭の 10・40 行や幅に入る行だけで割合を出し、計が全体と合わなかった。版 3.219.0）
    if (kind === "box" || kind === "violin") return Math.max(2, Math.floor((W - 54) / 34));
    return Math.max(2, Math.floor((W - 54) / 26));     // 縦棒・パレート・積み上げ: 1 本 26px まで
  }
  /* 積み上げを一時的に合計にする（版 3.136.0。利用者の要望 2026-12-03: ドリルダウンのとき、積み上げを解いて棒 1 本の合計で見たい）。
     列の段を外した答えにする（サーバーは列の段の頭が空の数〈その行の全体〉をいつも返すので、数え直さない。明細の鍵も列が空の鍵になる） */
  const STACKS = new Set(["time", "stack", "stack100", "hstack", "hstack100", "stackarea", "longterm", "capacity"]);
  /** 時系列の形: 低いパネル（1280 の 131px）でも凡例を出す（系列を色だけで見分けさせない。版 3.182.0） */
  const TREND = new Set(["time", "line", "area", "combo", "stackarea"]);
  /** 合計にできるか（積み上げの形で、列に段がある答え） */
  const stackable = (p, d) => !!d && STACKS.has(p.visual) && !p.link && ((d.dims || {}).cols || []).length > 0;
  function flatAnswer(d) {
    const nr = d.dims.rows.length;
    return { ...d, dims: { ...d.dims, cols: [] }, cells: d.cells.filter((x) => x.c.length === 0), orders: (d.orders || []).slice(0, nr), labels: (d.labels || []).slice(0, nr) };
  }
  function chart(box, p, d0, W, H) {
    const d = p._flat && stackable(p, d0) ? flatAnswer(d0) : d0;
    const { m: m0, s } = modelOf(p, d);
    if (!m0.rows.some((r) => r.type === "data")) { box.innerHTML = '<p class="dp-empty">当たる行がありません（条件・期間を見直してください）</p>'; return ""; }
    const kind = p.visual;
    // 数の無い行を先に除いてから切る（切った後に除くと、何件のうちの何件かが描いた箱と合わなかった。版 3.220.0）
    if (["box", "violin"].includes(kind) && d.boxes && !d.even) {
      const has = new Set(d.boxes.map((b) => JSON.stringify(b.r)));
      m0.rows = m0.rows.filter((r) => r.type !== "data" || has.has(JSON.stringify(r.path)));
    }
    let m = m0, note = "";
    // 時系列なのに行の 1 段目が日付でないとき（版 3.184.0）: 縦棒と同じ並べ方・上位で 80 本まで描き、縦棒で描くわけも言う（前は並べ方が効かず、81 本目からを黙って描かなかった）
    const swap = shapeOf(p, d) !== kind;
    if (CATEGORY.has(kind) || kind === "heat" || swap) {
      const fit = swap ? 80 : kind === "heat" ? heatFit(p, d, H) : fitCount(kind, W, H, m0.nc ? m0.cols.filter((c) => c.type === "data").length : 1);
      const t = trimRows(m0, p, fit);
      m = t.m;
      const grows = !p.top && fit < 80, hint = t.span ? t.span.replace(/）$/, grows ? "。広げると出ます）" : "）") : grows ? "（広げると出ます）" : "";      // 上位 n・80 本の限りで切ったときは、大きくしても増えない
      if (t.rest) note = `${p.sort ? (p.sort === "desc" ? "大きい順" : "小さい順") + "に " : t.newest ? "新しい方の " : ""}${t.total - t.rest} / ${t.total} ${t.unit}を描いています${hint}`;
      if (swap) note = ["行の 1 段目が日付でないので縦棒", note].filter(Boolean).join("・");
    }
    if (d.link && (C.get(kind) || {}).one) note = [note, oneNote(d)].filter(Boolean).join("・");
    // 凡例を描く高さ（列の段・値が 2 つ以上のときだけ。低いパネルでは出さない）
    const fm = serFmt(p.fmt, d.measures);
    const lb = (p.fmt || {}).labels || ((p.body || {}).labels === false ? "none" : "top");
    const wantLegend = fm.legend !== "none" && !(kind === "bar" && C.barsNamed(m, H, lb, fm)) && !(kind === "stackarea" && C.areaNamed(m, d, H, fm)) && (m.nc > 0 || d.measures.length > 1 || ["bubble", "diag45", "xbar", "waterfall", "longterm", "capacity"].includes(kind)) && (H >= 150 || (H >= 120 && (TREND.has(kind) || (m.nc > 0 && ["bar", "column"].includes(kind)))) || (H >= 90 && LONG.has(kind))) && kind !== "donut" && kind !== "treemap";
    const gh = Math.max(60, H - (wantLegend ? 20 : 0));
    const colors = seriesColors(p), pal = ST.paletteOf(fm);
    const r0 = (d.dims.rows || [])[0], few = m.nr === 1 && m.nc === 0 && r0 && !r0.column.startsWith("@") && !C.isTimeDim(r0) && m0.rows.filter((r) => r.type === "data").length <= 8;   // 描けた行でなく全部の行で決める（版 3.120.0: 窓が狭いと行を減らして色が替わった）
    const rowColor = few || (pal && ["column", "bar", "lollipop", "donut", "treemap", "bubble"].includes(kind) && m.nc === 0)
      ? catColors(m0.rows.filter((r) => r.type === "data").map((r) => m0.rowName(r)).sort(), pal ? pal.c : CAT) : null;
    // 別のデータを合わせた答え（版 3.40.0）: 色は役割の色（組む所の札と同じ: 目標＝紫・実績＝青緑）・目標と実績は同じ目盛り
    const link = !!d.link;
    const cols = link && !(fm.palette) ? [...linkColors(d.measures), ...colors.slice(d.measures.length)] : colors;     // 値の後ろは既定の色（管理図の線・パレート図の累計は値の番号の先の色を使う）
    // 列の段の種類（厚・薄など 8 つまで）の系列は名前で決まる色（集計表と同じ。色の組を選んだ・別のデータと合わせたときは今までの色）
    const catColor = !link && !pal && !p._facetColor ? C.fewColors(d.dims.cols, m0.cols.filter((c) => c.type === "data").map((c) => m0.colName(c))) : null;
    const cd = d.dims.cols || [], eqCol = cd.length === 1 && /^@e(quip|group)$/.test(cd[0].column);
    const rank = eqCol ? handRank(p, m0.cols.filter((c) => c.type === "data").map((c) => m0.colName(c))) : null;
    const out = C.draw(kind, { m, d, s, W, H: gh, measName: seriesNamer(d.measures), dimName: (x) => dimName(x, p), label: (c) => c, compact: true, colors: cols, rowColor, catColor, rank, fmt: fm, oneAxis: link, drill: true, flat: !!p._flat, extent: p._extent, many: !!p._facetColor });
    box._top = out.top; box._reach = out.reach;
    if (!p._facetColor) { drawn.set(p.id, new Map(out.used || [])); drawnSer.set(p.id, new Map(out.ser || [])); }
    // スタイル（版 3.69.0。角丸・グラデーション・枠だけ・淡い塗り・影・太い線）: 系列・項目の色で塗った印だけに当てる
    if (fm.style) out.svg = ST.apply(out.svg, fm.style, [...cols, ...(out.used || []).map((x) => x[1])]);
    const sideOk = out.side && (kind === "donut" ? W - (Math.min(gh / 2 - 6, W / 2 - 8, 160) * 2 + 16) >= 150 : W >= 760);
    // 長期推移・設備の実力で凡例が下のとき: 下の知らせ（※10月は途中 など）を凡例と同じ行に入れ、図の高さを 1 行分空ける（採点 2 回目の指摘 3: 1280 で下の図が低い）
    // 凡例は下（長期推移・設備の実力の既定。参考画像の並び。採点「長期推移」3 回目で決めた H2）
    const legBottom = fm.legend === "bottom" || (LONG.has(kind) && (!fm.legend || fm.legend === "auto"));
    const lowLeg = LONG.has(kind) && legBottom && H < 260;   // 高いパネルは下の行のまま（凡例の行に入らず切れるので）
    // 低い図でも、知らせが凡例の行に入りきらなければ下の行へ（字の途中で切らない。採点「長期推移・設備の実力の残りの指摘」（program/docs/SCORING_RECORDS.md の行） の 1 回目: 1280 の設備の実力で
    //   「※2024年は 3 か月の…」と切れた）。凡例の幅は字の幅＋印と間（1 つ 28px）で見積もる
    const legPlain = (out.legend || "").replace(/<small class="pv-cnote">[\s\S]*?<\/small>/g, ""), legItems = (legPlain.match(/<i[ >]/g) || []).length;
    const legW = C.textW(legPlain.replace(/<[^>]+>/g, ""), 12) + legItems * 28, noteFits = !!out.note && legW + C.textW(out.note, 12) + 16 <= W;
    const legNote = lowLeg && noteFits;
    // 系列が多くて入りきらなければ、間を 12px から 4px まで詰める（名前を途中で切らない）
    const legLines = (legPlain.match(/<i class="is-line(?:"| is-dash| is-short)/g) || []).length, legTight = legItems > 1 && legW + legLines * 5 > W;   // 詰めるときは線の印を短く・印と字の間も詰める
    const legGap = legItems > 1 ? Math.max(4, Math.min(12, Math.floor((W - (legW - legItems * (legTight ? 14 : 12))) / (legItems - 1)))) : 12;
    const legend = wantLegend ? `<div class="dp-legend${legTight ? " is-tight" : ""}" style="--lg:${legGap}px">${legNote ? (out.legend || "").replace(/<small class="pv-cnote">/g, '<small class="pv-cnote dp-lnote">') : (out.legend || "").replace(/<small class="pv-cnote">[\s\S]*?<\/small>/g, "")}</div>` : "";
    const cls = `dp-chart${fm.grid === false ? " no-grid" : ""}${fm.size ? ` fs-${fm.size}` : ""}`;
    box.innerHTML = legBottom ? `<div class="${cls}">${out.svg}${sideOk ? out.side : ""}</div>${legend}` : `${legend}<div class="${cls}">${out.svg}${sideOk ? out.side : ""}</div>`;
    if (link || LONG.has(kind)) fitLegend(box.querySelector(".dp-legend"), link ? shortNames(p, d.measures) : [], link && sameTail(d.measures));
    return [note, legNote && wantLegend ? "" : out.note || ""].filter(Boolean).join("・");   // 形からの知らせ（ウォーターフォールの「計の棒は出しません」など）も下に
  }

  /** 合わせたデータの値の短い名（版 3.194.0）: 目標・実績・差・達成率・データの名（「実績の実績本数」→「実績」）。同じ名になる物は元の名のまま → [元の名, 短い名] */
  const ROLE_SHORT = { target: "目標", actual: "実績", diff: "差", rate: "達成率" };
  function shortNames(p, ms) {
    const name = seriesNamer(ms), sides = (p.link || {}).sides || [];
    const one = (m) => ROLE_SHORT[m.role] || (m.role === "" && !(sides[m.side] || {}).title ? name(m).replace(/の.*$/, "") : name(m)), xs = ms.map(one);
    return ms.map((m, i) => [name(m), xs.indexOf(xs[i]) === xs.lastIndexOf(xs[i]) ? xs[i] : name(m)]);
  }
  /** 目標と実績が同じ物を数えているか（「目標：実績の実績本数」と「実績：実績の実績本数」は、役割だけが違う）。そのときは入っても短い名にする */
  const sameTail = (ms) => { const xs = ms.filter((m) => m.role === "target" || m.role === "actual")
    .map((m) => headName(m).replace(/^.*?：|（積み上げ）$/g, "")); return xs.length > 1 && xs.every((x) => x === xs[0]); };
  /** 1 段に入りきらない凡例: まず短い名に替え（版 3.194.0。足したばかりの達成率の名が「ほか 1」に畳まれた）、それでも入らなければ
      名前の途中で切らず、入る所まで出して「ほか N」（指を置けば残りの名前。版 3.183.0。データを 4 つまで合わせる図） */
  function fitLegend(leg, names, brief) {
    const row = leg && (leg.querySelector(".pv-legend") || leg), it = row ? [...row.children] : [];
    if (!it.length || (!brief && row.scrollWidth <= leg.clientWidth)) return;
    it.forEach((x) => { const t = x.lastChild, n = t && names.find(([a]) => t.textContent === a || t.textContent === `${a}（左）` || t.textContent === `${a}（右）`);
      if (n && n[1] !== n[0]) { x.title = n[0]; t.textContent = n[1] + t.textContent.slice(n[0].length); } });
    leg.classList.remove("is-tight"); leg.style.setProperty("--lg", "12px");
    if (row.scrollWidth <= leg.clientWidth) return;
    leg.classList.add("is-tight"); leg.style.setProperty("--lg", "4px");
    if (row.scrollWidth <= leg.clientWidth) return;
    const more = document.createElement("small"), end = () => leg.getBoundingClientRect().right, cut = [];
    more.className = "dp-lmore"; row.appendChild(more);
    while (it.length > 1 && (more.textContent = `ほか ${cut.length}`, more.getBoundingClientRect().right > end())) { const x = it.pop(); cut.unshift(x.textContent.trim()); x.remove(); }
    more.textContent = `ほか ${cut.length}`; more.title = cut.join("・");
  }

  /* ---- 表（集計表と同じ表を、字と行の高さを詰めて収める。入らない列・行は出さず、数を下に言う） ---- */
  const NO_ROWS = "当たる行がありません（条件・期間を見直してください）";
  const TOO_LOW = "高さが足りず、表が入りません（パネルを高くすると出ます）";
  const whole = new WeakMap();       // 描いた表・設備ごとの格子 → 出さなかった列・行・設備も入れた表を作る口
  /** 表の値をコピーするときの表（[{name: 設備の名前か "", tb}]。版 3.187.0。前は画面に出ている行だけを写し、出さなかった行は知らせもなく落ちた） */
  const wholeTables = (el) => { const fc = el.querySelector(".dp-facets"), tbs = [...el.querySelectorAll("table")];
    return fc && whole.has(fc) ? whole.get(fc)() : tbs.map((tb) => ({ name: "", tb: whole.has(tb) ? whole.get(tb)() : tb })); };
  const tableOf = (p, d, x, all) => { const ms = d.measures.slice(0, x.M);
    return C.tableHtml({ ...x, allCols: all.cols }, { ...d, measures: ms }, { measName: headName, dimName: (y) => dimName(y, p), num: (v, j) => C.numHtml(v, C.measFmt(p.fmt, ms[j])), drill: true }); };
  const fullTable = (p, d0) => { const d = partialMark(calcd(p, d0)), m0 = modelOf(p, d).m, m = withOther(trimRows(m0, p, Infinity), m0, d).m, tb = document.createElement("table");
    tb.innerHTML = tableOf(p, d, m, m); return tb; };
  function table(box, p, d, W, H) {
    const { m: m0, s } = modelOf(p, d);
    if (!m0.rows.some((r) => r.type === "data" || r.type === "all")) { box.innerHTML = `<p class="dp-empty">${NO_ROWS}</p>`; return ""; }
    const t = withOther(trimRows(m0, p, Infinity), m0, d), plain = !p.sort && !p.top;
    const put = (x) => {
      box.innerHTML = `<div class="dp-tbl"><table class="pv-table">${tableOf(p, d, x, t.m)}</table></div>`;
      whole.set(box.querySelector("table"), () => { const tb = document.createElement("table"); tb.innerHTML = tableOf(p, d, t.m, t.m); return tb; });
      return box.querySelector(".dp-tbl");
    };
    const c = fitCols(put, t.m, C.isTimeDim(d.dims.cols[0] || {}), H);
    const old = plain && m0.nr === 1 && C.isTimeDim(d.dims.rows[0]), rows = fitRows(c.wrap, H, old);
    // 見出しと 1 行（と総計）も入らない低いパネル: 見出しだけを見せず、値が出ない訳と直し方を言う（版 3.187.0。前は黙って切れた）
    if (c.wrap.scrollHeight > H + 1) { box.innerHTML = `<p class="dp-empty is-low">${TOO_LOW}</p>`; return ""; }
    const sums = p.link && s.grand ? TPA.linkCalc.spans(d, (v) => C.fmt(v)).map((x) => `総計の${x.name}＝${x.sum}（${x.short}）`) : [];
    return [...sums, restText([[c.hidden, "列", c.old], [rows, "行", old]])].filter(Boolean).join("・");
  }
  /** 表を幅に収める（版 3.187.0。前は右の列が知らせなしに切れた）: 字を 12px まで詰めても入らなければ、入る数の列だけを出す
      （日付の列は新しい方を残す。列の段が無ければ値の列を後ろから）。総計の列は残し、全部の列の計のまま → {wrap, hidden: 出さなかった列, old: 古い方か} */
  function fitCols(put, m, time, H) {
    let wrap = put(m);
    shrink(wrap, H, true);
    const wide = () => wrap.scrollWidth > wrap.clientWidth + 1;
    const data = m.cols.filter((c) => c.type === "data"), n = m.nc ? data.length : m.M;
    if (n < 2 || !wide()) return { wrap, hidden: 0 };
    const old = m.nc > 0 && time;
    const cut = (k) => {
      if (!m.nc) return { ...m, M: k };
      const keep = old ? data.slice(-k) : data.slice(0, k);
      const under = (c) => keep.some((x) => c.path.every((y, i) => y === x.path[i]));
      return { ...m, cols: m.cols.filter((c) => (c.type === "data" ? keep.includes(c) : c.type === "sub" ? under(c) : true)) };
    };
    let lo = 1, hi = n - 1;
    while (lo < hi) { const k = Math.ceil((lo + hi) / 2); wrap = put(cut(k)); shrink(wrap, H, true); if (wide()) hi = k - 1; else lo = k; }
    wrap = put(cut(lo));
    return { wrap, hidden: n - lo, old };
  }
  /** 表を高さ H に収める: 字を 14 → 11px まで詰め、それでも入らなければ下の行を隠す（old: 日付の行は古い方〈上〉から。いちばん新しい日を残す） → 隠した行の数 */
  function fitRows(wrap, H, old) {
    if (!wrap || !shrink(wrap, H, true)) return 0;
    const rows = [...wrap.querySelector("table").tBodies[0].rows];
    // 下の総計と「その他」は隠さない（版 3.92.0。表の中で数が合うように）
    let keepLast = 0;
    while (keepLast < rows.length - 1 && rows[rows.length - 1 - keepLast].matches(".is-grand,.is-other")) keepLast++;
    // 縦にまたがる見出し（小計のある表の上の段）は、隠した行の分だけまたがりを縮める（縮めないと下の行の字の列がずれた: 3 回目の採点の 1280 の小計の表）
    const spans = rows.flatMap((tr, r) => [...tr.cells].filter((c) => c.rowSpan > 1).map((c) => ({ c, r })));
    const last = rows.length - 1 - keepLast;
    let hidden = 0;
    for (; hidden < last && wrap.scrollHeight > H + 1; hidden++) {
      const i = old ? hidden : last - hidden;
      rows[i].hidden = true;
      spans.forEach((x) => { if (x.r < i && x.r + x.c.rowSpan > i) x.c.rowSpan -= 1; });
    }
    return hidden;
  }
  const moreText = (n, what) => (n ? `ほか ${n} ${what}（広げると出ます）` : "");
  /** 出さなかった列と行の知らせ（[数, 単位, 古い方か] の並び） */
  const restText = (xs) => { const on = xs.filter((x) => x[0]), old = on.some((x) => x[2]);
    return on.length ? `${on.map((x) => `${x[2] ? "古い" : "ほか"} ${x[0]} ${x[1]}`).join("・")}${old ? "は省略" : ""}（広げると出ます）` : ""; };

  /* ---- 合わせた表（visual board。版 3.38.0）。行の段（既定は設備）を共通にして、列のまとまり（それぞれほかのパネルと同じ組み方で数えた答え）を
     横に並べる。版 3.36.0 の「設備ごとの仕掛と前日の実績」は、この形の標準の組み（仕掛ロット数〈棒〉＋前日の直ごとの実績本数〈濃淡・計・0 本の印〉）。
     行の並び: 値の大きい順（どのまとまりの計で）・名前の順・設備の並び（作業実績の設備の並び）・手で並べる（list。隠す hide） ---- */
  const ago = (sec) => { if (!sec) return ""; const t = new Date(sec * 1000), z = TPA.pad2; return `${t.getMonth() + 1}/${t.getDate()} ${z(t.getHours())}:${z(t.getMinutes())}`; };
  const cellOf = (a, r, c) => ((a.cells || []).find((x) => x.r.length === r.length && x.c.length === c.length && x.r.every((k, i) => k === r[i]) && x.c.every((k, i) => k === c[i])) || {}).v;
  const unitOf = (g) => (g.measure.agg === "lots" ? (g.source === "work" ? "本" : "ロット") : g.measure.agg === "count" ? "件" : "");
  const groupColor = (g) => g.color || colorOf(g.source);
  /** まとまりの題（空なら組み方から: 「前日 10/15 の実績本数（現場歴）」「仕掛のロット数」） */
  function groupTitle(g, a) {
    if (g.title) return g.title;
    const word = g.measure.agg === "lots" ? (g.source === "work" ? "実績本数" : "ロット数") : headName(g.measure);
    const pr = a && a.period, r = pr && (pr.ranges || [])[0];
    if (pr && r) {
      const name = PERIOD_N[pr.kind] ? periodWord(pr) : pr.kind === "range" ? "" : pr.name, span = r.from === r.to ? md(r.from) : `${md(r.from)}〜${md(r.to)}`;
      return `${name ? name + " " : ""}${span} の${word}${pr.column === "@workday" ? `（${g.basis === "cal" ? "太陽暦" : "現場歴"}）` : ""}`;
    }
    const src = (a && a.sourceName) || "";
    return src && !word.startsWith(src) ? `${src}の${word}` : word;     // 「実績の実績本数」と重ねない
  }
  /** 表の見出しの題: 同じ題のまとまりがあるときは、どの見出しにも組む所の札と同じ番号を前に付ける */
  const headTitles = (gs, as) => gs.map((g, i) => groupTitle(g, (as || [])[i])).map((t, i, all) => (new Set(all).size < all.length ? `${"①②③④"[i]} ${t}` : t));
  /** 読めない設備のセルの字（狭いまとまりでも切れない長さ。全文は指を乗せたとき） */
  const SHORT = { copying: "写しています…", missing: "ファイルなし" };
  /** 1 つのまとまりの答え → {rows: Map(行の鍵 → {label, v: [列ごとの値], total}), cols: [{key, label}], total, missing: Set, failed: Map, none} */
  function groupModel(g, a, rowDim) {
    const out = { rows: new Map(), cols: [], total: null, failed: new Map(), parts: null, none: 0, err: a && a.error ? a : null };
    if (!a || a.error) return out;
    const nc = (a.dims.cols || []).length, labels = a.labels || [], orders = a.orders || [];
    if (nc) {
      const leaves = (a.cells || []).filter((x) => x.r.length === 1 && x.c.length === nc).map((x) => JSON.stringify(x.c));
      const rank = (path) => path.map((k, i) => (orders[1 + i] || []).indexOf(k));
      out.cols = [...new Set(leaves)].map((j) => JSON.parse(j)).sort((x, y) => { const p = rank(x), q = rank(y); for (let i = 0; i < p.length; i++) if (p[i] !== q[i]) return p[i] - q[i]; return 0; })
        .map((path) => ({ path, label: path.map((k, i) => (labels[1 + i] || {})[k] ?? k).join("・") }));
      // 直の段: 勤務体系の直は、前日に作業が無くても列に並べる（勤務体系の順。直の外・時刻なしは後ろ）
      if (nc === 1 && a.dims.cols[0].column === "@shift" && (a.shifts || []).length) {
        const have = new Set(out.cols.map((c) => c.label)), at = (c) => { const i = a.shifts.indexOf(c.label); return i < 0 ? 1e6 + out.cols.indexOf(c) : i; };
        out.cols = out.cols.concat(a.shifts.filter((n) => !have.has(n)).map((n) => ({ path: ["\u0000" + n], label: n }))).sort((x, y) => at(x) - at(y));
        out.shiftsOf = new Map((a.parts || []).map((x) => [x.name, new Set(x.shifts || [])]));
      }
    }
    for (const k of orders[0] || []) {
      const label = (labels[0] || {})[k] ?? k;
      if (rowDim === "@equip" && k === "") { out.none = (cellOf(a, [k], []) || [0])[0] || 0; continue; }   // 設備の分からない行は表に出さず、数だけ言う
      out.rows.set(label, { key: k, v: out.cols.map((c) => (cellOf(a, [k], c.path) || [null])[0]), total: (cellOf(a, [k], []) || [null])[0] });
    }
    out.total = (cellOf(a, [], []) || [null])[0];
    (a.failed || []).concat(a.skipped || []).forEach((f) => out.failed.set(f.name, { short: SHORT[f.kind] || "読めません", why: f.kind === "copying" ? "写しています…" : f.error }));
    if (a.parts) out.parts = new Set(a.parts.map((x) => x.name));
    return out;
  }
  function boardOrder(p, keys, models, equipOrder) {
    const o = p.order || {}, by = o.by || "value", hide = new Set(o.hide || []);
    const name = (a, b) => a.localeCompare(b, "ja");
    const shown = keys.filter((k) => !hide.has(k));
    if (by === "name") return shown.sort(name);
    if (by === "equip" || by === "manual") {
      const list = by === "manual" ? (o.list || []) : (equipOrder || []), at = (k) => { const i = list.indexOf(k); return i < 0 ? Infinity : i; };
      return shown.sort((a, b) => at(a) - at(b) || name(a, b));
    }
    const m = models[Math.min(o.group || 0, models.length - 1)], val = (k) => { const r = m && m.rows.get(k); return r && r.total != null ? r.total : 0; };
    // 数の無い行（読めない・そのデータに無い）は、どちらの向きでも下に（前は小さい順で 0 と 1 の間に混ざった）
    const gone = (k) => (m && !m.rows.has(k) && (m.failed.has(k) || !(m.parts && m.parts.has(k))) ? 1 : 0);
    return shown.sort((a, b) => gone(a) - gone(b) || (o.dir === "asc" ? val(a) - val(b) : val(b) - val(a)) || name(a, b));
  }
  const NONE_GROUP = "（グループなし）";
  /** 並べた行の鍵を設備グループ（order.tree。答えの d.tree）の見出しの下にまとめる → [{name, keys, none}]（まとめないなら 1 つ・name ""）。
      グループの並びは手で並べた順（order.glist）→ マスタの並び。グループに入らない行は最後の「グループなし」（版 3.41.0。利用者の要望 4） */
  function groupRows(p, flat, d) {
    const o = p.order || {}, tree = o.tree && d && d.tree;
    if (!tree) return [{ name: "", keys: flat }];
    const of = new Map();
    tree.forEach((g) => g.members.forEach((m) => { if (!of.has(m)) of.set(m, g.name); }));
    const gl = o.glist || [], at = (n) => { const i = gl.indexOf(n); return i < 0 ? Infinity : i; };
    const names = tree.map((g) => g.name).filter((n, i, a) => a.indexOf(n) === i && flat.some((k) => of.get(k) === n));
    names.sort((a, b) => at(a) - at(b) || names.indexOf(a) - names.indexOf(b));
    const out = names.map((n) => ({ name: n, keys: flat.filter((k) => of.get(k) === n) }));
    const rest = flat.filter((k) => !of.has(k));
    return rest.length ? out.concat([{ name: NONE_GROUP, keys: rest, none: true }]) : out;
  }
  /** 合わせた表の行の鍵（いまの並び。隠した行も入れる）をグループごとに → [{name, keys}]。組む所の行の札に使う */
  function boardTree(p, d) {
    const gs = p.groups || [], rowDim = (p.rows || {}).column || "@equip";
    const models = gs.map((g, i) => groupModel(g, ((d && d.groups) || [])[i], rowDim));
    const keys = [...new Set(models.flatMap((m) => [...m.rows.keys(), ...(rowDim === "@equip" ? [...m.failed.keys()] : [])]))];
    return groupRows(p, boardOrder({ ...p, order: { ...(p.order || {}), hide: [] } }, keys, models, d && d.equipOrder), d);
  }
  /** 合わせた表の行の鍵（いまの並び。隠した行も入れる・グループの順） */
  const boardKeys = (p, d) => boardTree(p, d).flatMap((g) => g.keys);
  /** 合わせた表を描く（d = {groups: [答え], equipOrder}）→ 下に出す知らせの字 */
  function board(box, p, d, H) {
    look(box, p.fmt);
    if (!d) { box.innerHTML = '<p class="dp-wait">数えています…</p>'; return ""; }
    const gs = p.groups || [], rowDim = (p.rows || {}).column || "@equip";
    const models = gs.map((g, i) => groupModel(g, (d.groups || [])[i], rowDim));
    const keys = [...new Set(models.flatMap((m) => [...m.rows.keys(), ...(rowDim === "@equip" ? [...m.failed.keys()] : [])]))];
    const tree = groupRows(p, boardOrder(p, keys, models, d.equipOrder), d), order = tree.flatMap((g) => g.keys);
    // 0 の印: まとまりの計が 0（行が無い＝0）で、ほかのまとまりに数がある行
    const zeroOf = (gi, k) => { const r = models[gi].rows.get(k); return !(r && r.total) && models.some((m, j) => j !== gi && ((m.rows.get(k) || {}).total || 0) > 0); };
    const flags = gs.map((g, gi) => (g.zero && !models[gi].err ? order.filter((k) => zeroOf(gi, k) && !models[gi].failed.has(k) && !(models[gi].parts && !models[gi].parts.has(k))) : []));
    // 列の段を 1 つの絵にまとめる見せ方（積み上げ帯・小さな線）は、列の段があっても 1 列（＋計）
    const ROWLOOK = new Set(["stack", "spark"]);
    const folded = (gi) => ROWLOOK.has(gs[gi].look) && models[gi].cols.length > 0;
    const span = (gi) => (folded(gi) ? 1 + (gs[gi].total ? 1 : 0) : Math.max(1, models[gi].cols.length + (models[gi].cols.length && gs[gi].total ? 1 : 0)));
    // 字（題・見出し）と、セルの字（表示形式の色つき）。まとまりの値に桁を決めていれば、その桁（版 3.50.1）
    const fmtN = (n, g) => (n == null ? "–" : C.numText(n, C.measFmt(p.fmt, g && g.measure))), fmtH = (n, g) => C.numHtml(n, C.measFmt(p.fmt, g && g.measure));
    const SEG = PALETTES.calm.c;
    /** 信号（しきい値 limits: warn・alert・dir〈high＝大きいと悪い・low＝小さいと悪い〉）→ ok・warn・alert か ""（決めていない） */
    const levelOf = (g, v) => {
      const L = g.limits; if (!L || typeof v !== "number") return "";
      const bad = (x) => x != null && (L.dir === "low" ? v <= x : v >= x);
      return bad(L.alert) ? "alert" : bad(L.warn) ? "warn" : "ok";
    };
    const SIG = { ok: ["●", "よい"], warn: ["▲", "注意"], alert: ["✕", "要対応"] };
    /** 1 つの数の札（見せ方ごと）。mx … その段の最大・base … 割合の分母 */
    const valHtml = (g, v, mx, base, all) => {
      const n = v || 0;
      // 印の後の数は、まとまりのいちばん長い数の幅にそろえる（前は桁の数で棒・点の始まりが行ごとにずれ、大小を読み違えた）
      const lined = () => `<span class="db-dn" style="min-width:${Math.max(...all.map((x) => fmtN(x || 0, g).length))}ch">${fmtH(n, g)}</span>`;
      if (g.look === "heat" && n) return `<span style="--h:${(0.1 + 0.35 * n / mx).toFixed(2)}">${fmtH(n, g)}</span>`;
      if (g.look === "bar" && n) return `<span class="db-mini"><i style="width:${(n / mx * 100).toFixed(1)}%"></i></span>${lined()}`;
      if (g.look === "dot") return `<span class="db-dotl"><i style="left:${(n / mx * 100).toFixed(1)}%"></i></span>${lined()}`;
      if (g.look === "share") return base ? `<span title="${esc(fmtN(n, g))}">${(Math.round(n / base * 1000) / 10).toFixed(1)}%</span>` : "–";
      if (g.look === "signal") { const lv = levelOf(g, n); return lv ? `<span class="db-sig is-${lv}" title="${SIG[lv][1]}">${SIG[lv][0]}</span>${lined()}` : fmtH(n, g); }
      return fmtH(n, g);
    };
    // 明細の鍵（版 3.126.0）: まとまり g の行の鍵・列の鍵
    const bd = (gi, r, c) => (r ? ` data-dr="${esc(JSON.stringify({ g: gi, r: [r.key], c, m: 0 }))}"` : "");
    const groupCells = (g, gi, k) => {
      const m = models[gi], r = m.rows.get(k), col = groupColor(g), grp = gi ? " db-grp" : "", bar = g.look === "bar" || g.look === "stack";
      const side = m.cols.length || bar ? "" : " is-num";      // 数だけのまとまりでは、訳も数の側へ寄せる
      const zero = flags[gi].includes(k) ? `<em class="db-flag" title="ほかのまとまりに数があるのに、${esc(groupTitle(g, d.groups[gi]))}が 0 でした">0 ${unitOf(g)}</em>` : "";
      if (m.err) return `<td class="db-ng${grp}" colspan="${span(gi)}">${gi === 0 || k === order[0] ? esc(m.err.error) : ""}</td>`;
      // 読めなかった設備（版 3.149.0）: 1 行（絵＋短い理由）。全文は title と、見出しの注意の面。前は 3 行に折り返して行の高さを崩した
      if (m.failed.has(k)) { const { short, why } = m.failed.get(k); return `<td class="db-ng${side}${grp}" colspan="${span(gi)}" title="${esc(why)}"><span class="db-ngt">`
        + `<svg class="db-wi" viewBox="0 0 16 16" aria-hidden="true"><path d="M8 1.8 14.8 13.6H1.2z"/><path d="M8 6.2v3.6"/><circle cx="8" cy="11.6" r=".6"/></svg>`
        + `<span>${esc(short)}</span></span></td>`; }
      if (!r && m.parts && !m.parts.has(k)) return `<td class="db-na${side}${grp}" colspan="${span(gi)}">${esc((d.groups[gi] || {}).sourceName || "")}の${rowDim === "@equip" ? "設備" : "行"}にありません</td>`;
      // データにその行が無い（0 とは違う）: どの見せ方でも「–」。設備の一覧のあるデータ（実績）で数の無い設備は 0
      const gone = !r && !m.parts, NA = "–";
      const maxOf = (vals) => Math.max(1, ...vals.filter((v) => typeof v === "number"));
      const totals = [...m.rows.values()].map((x) => x.total);
      if (!m.cols.length) {
        const v = r ? r.total : 0;
        if (bar) {
          const mx = maxOf(totals);
          return `<td class="db-lots${grp}" style="--gc:${col}"${v ? bd(gi, r, []) : ""}><div>${zero ? `<span class="db-nobar">${zero}</span>` : `<span class="db-bar"><i style="width:${((v || 0) / mx * 100).toFixed(1)}%"></i></span>`}<b>${gone ? NA : fmtH(v || 0, g)}</b></div></td>`;
        }
        if (zero) return `<td class="num db-s db-zero${grp}">${gone ? NA : fmtH(0, g)}${zero}</td>`;
        if (gone) return `<td class="num db-s is-na${grp}">${NA}</td>`;
        const sum = totals.reduce((a, x) => a + (x || 0), 0);
        return `<td class="num db-s${grp}${v ? "" : " is-zero"} db-l-${g.look}" style="--gc:${col}"${v ? bd(gi, r, []) : ""}>${valHtml(g, v, maxOf(totals), sum, totals)}</td>`;
      }
      const t = r ? r.total || 0 : 0, own = m.shiftsOf && m.shiftsOf.get(k);
      const noShift = (c) => !!(own && own.size && !own.has(c.label) && (d.groups[gi].shifts || []).includes(c.label));   // その設備の勤務体系に無い直
      const sumCell = g.total ? `<td class="num db-sum"${t ? bd(gi, r, []) : ""}>${gone ? NA : fmtH(t, g)}${zero}</td>` : "";
      if (gone && g.look !== "stack") return m.cols.slice(0, folded(gi) ? 1 : Infinity).map((c, ci) => `<td class="num db-s is-na${ci ? "" : grp}">${NA}</td>`).join("") + sumCell;
      if (folded(gi)) {
        const vs = m.cols.map((c, ci) => (r ? r.v[ci] || 0 : 0));
        if (g.look === "stack") {
          const mx = maxOf(totals);
          const segs = vs.map((v, ci) => (v ? `<i style="width:${(v / mx * 100).toFixed(2)}%;background:${SEG[ci % SEG.length]};color:${window.DashOps.onFill(SEG[ci % SEG.length])}" title="${esc(m.cols[ci].label)} ${esc(fmtN(v, g))}"><b>${esc(fmtN(v, g))}</b><small>${esc(m.cols[ci].label)}</small></i>` : "")).join("");
          return `<td class="db-stk${grp}"><span class="db-stack">${segs}</span></td>${sumCell}`;
        }
        const mx = maxOf(vs), w = 120, h = 20, step = vs.length > 1 ? w / (vs.length - 1) : 0;
        // 勤務体系に無い直は 0 ではないので、線を切る（続きの点が 1 つだけなら短い横の線）
        const at = (v, i) => [i * step, h - 2 - (v / mx) * (h - 4)], runs = [[]];
        vs.forEach((v, i) => { if (noShift(m.cols[i])) runs.push([]); else runs[runs.length - 1].push(at(v, i)); });
        const on = runs.filter((x) => x.length), end = on.length ? on[on.length - 1][on[on.length - 1].length - 1] : at(0, 0);
        const lines = on.map((q) => (q.length > 1 ? q : [[q[0][0] - 2, q[0][1]], [q[0][0] + 2, q[0][1]]]).map((o) => o.map((n) => n.toFixed(1)).join(",")).join(" "))
          .map((o) => `<polyline points="${o}" fill="none" stroke="${col}" stroke-width="1.8"/>`).join("");
        return `<td class="db-spk${grp}"><svg viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" role="img" aria-label="${esc(m.cols.map((c, i) => `${c.label} ${noShift(c) ? NA : fmtN(vs[i], g)}`).join("・"))}">${lines}<circle cx="${end[0].toFixed(1)}" cy="${end[1].toFixed(1)}" r="2.4" fill="${col}"/></svg></td>${sumCell}`;
      }
      const every = [...m.rows.values()].flatMap((x) => x.v), mx = maxOf(every);
      const cells = m.cols.map((c, ci) => {
        const v = r ? r.v[ci] : 0, gl = ci ? "" : grp;
        if (noShift(c)) return `<td class="num db-s is-na${gl}" title="この設備の勤務体系に無い直">–</td>`;
        const n = v || 0;
        return `<td class="num db-s${gl}${n ? "" : " is-zero"} db-l-${g.look}" style="--gc:${col}"${n && !String(c.path[0]).startsWith("\u0000") ? bd(gi, r, c.path) : ""}>${valHtml(g, n, mx, t, every)}</td>`;
      }).join("");
      return cells + sumCell;
    };
    const rowName = rowDim === "@equip" ? "設備" : dimName(p.rows || { column: rowDim }, p);
    const allCols = 1 + gs.reduce((n, g, gi) => n + span(gi), 0);
    // 設備グループの見出しの行（版 3.41.0）: グループの名前と台数。行の頭は字下げ（どのグループの設備か、形で分かる）
    const rowList = tree.flatMap((t) => (t.name ? [`<tr class="db-gtr${t.none ? " is-none" : ""}"><th colspan="${allCols}" scope="rowgroup"><span>${esc(t.name)}</span><small>${t.keys.length} 台</small></th></tr>`] : [])
      .concat(t.keys.map((k) => `<tr${t.name ? ' class="db-gin"' : ""}><th scope="row">${esc(k)}</th>${gs.map((g, gi) => groupCells(g, gi, k)).join("")}</tr>`)));
    const titles = headTitles(gs, d.groups);
    // 信号の印の意味: しきい値を見出しに添える（「▲20〜 ✕30〜」。小さいほど悪いなら「▲〜20」）
    const limText = (g) => { const L = (g.look === "signal" && g.limits) || {}, one = (v, s) => (v == null ? "" : ` ${s}${L.dir === "low" ? `〜${fmtN(v, g)}` : `${fmtN(v, g)}〜`}`); const x = one(L.warn, "▲") + one(L.alert, "✕"); return x && `<i class="db-lim">${x}</i>`; };
    const head1 = gs.map((g, gi) => {
      const m = models[gi], a = (d.groups || [])[gi] || {}, cls = gi ? "db-grp" : "";
      const tip = [a.sourceName, ...(a.mirrors || []).slice(0, 1).map((x) => x && x.at ? `元 ${ago(x.at)}` : ""), m.none ? `${rowDim === "@equip" ? "設備なし" : "空欄"} ${C.fmt(m.none)}` : ""].filter(Boolean).join("・");
      return `<th class="${cls}${m.cols.length ? "" : (g.look === "bar" || g.look === "stack" ? " db-lots" : " num")}" colspan="${span(gi)}"${m.cols.length ? "" : ' rowspan="2"'} title="${esc(tip)}">${esc(titles[gi])}<small${m.total ? ` data-dr="${esc(JSON.stringify({ g: gi, r: [], c: [], m: 0 }))}"` : ""}>計 ${m.total == null ? "–" : fmtN(m.total)}${unitOf(g) ? ` ${unitOf(g)}` : ""}${limText(g)}</small></th>`;
    }).join("");
    const head2 = gs.map((g, gi) => {
      const m = models[gi];
      if (!m.cols.length) return "";
      const sum = g.total ? '<th class="num db-sum">計</th>' : "";
      if (folded(gi)) return `<th class="db-key${gi ? " db-grp" : ""}">${g.look === "stack" ? m.cols.map((c, ci) => `<span><i style="background:${SEG[ci % SEG.length]}"></i>${esc(c.label)}</span>`).join("") : `${esc(m.cols[0].label)} → ${esc(m.cols[m.cols.length - 1].label)}`}</th>${sum}`;
      return m.cols.map((c, ci) => `<th class="num db-s${ci || !gi ? "" : " db-grp"}">${esc(c.label)}</th>`).join("") + sum;
    }).join("");
    const thead = `<thead><tr><th rowspan="2">${esc(rowName)}</th>${head1}</tr><tr>${head2}</tr></thead>`;
    const warn = gs.map((g, gi) => (flags[gi].length ? `<span class="db-warn" title="ほかのまとまりに数があるのに、${esc(groupTitle(g, d.groups[gi]))}が 0 だった${rowDim === "@equip" ? "設備" : "行"}"><b>${esc(groupTitle(g, d.groups[gi]).replace(/ .*$/, ""))} 0 ${unitOf(g)}</b>${flags[gi].map(esc).join("・")}</span>` : "")).join("");
    // まとまりごとの添え書き（元・設備なし・条件の数。ふつうのパネルの添え書きと同じ「条件 n」）
    // 同じデータを並べたまとまりの同じ添え書きは 1 回だけ（前は同じ時刻が 3 つ並び、右の端が切れた）
    // 隠した行は計に入ったままなので、数と名前を断る（見えている行の和と計が合わないのを、数え間違いに見せない）
    const hid = ((p.order || {}).hide || []).filter((k) => keys.includes(k));
    const hidText = hid.length ? [`隠した${rowDim === "@equip" ? "設備" : "行"} ${hid.length}（${hid.slice(0, 2).map(esc).join("・")}${hid.length > 2 ? " ほか" : ""}。計には含む）`] : [];
    const meta = [...hidText, ...new Set(models.map((m, gi) => { const a = (d.groups || [])[gi] || {}, at = (a.mirrors || [])[0], nf = (gs[gi].filters || []).length; return `${esc(a.sourceName || "")}${at && at.at ? ` 元 ${esc(ago(at.at))}` : ""}${m.none ? `・${rowDim === "@equip" ? "設備なし" : "空欄"} ${C.fmt(m.none)}` : ""}${nf ? `・条件 ${nf}` : ""}`; }).filter(Boolean))].join("　");
    box.innerHTML = `<div class="db-boardhead">${warn}<span class="db-sp"></span><small class="db-meta" title="${esc(meta)}">${meta}</small></div><div class="dp-flow"></div>`;
    const head = box.querySelector(".db-boardhead"), flow = box.querySelector(".dp-flow"), avail = H - (head ? head.offsetHeight + 4 : 0);
    flow.style.maxHeight = avail + "px";
    const cols = 1 + gs.reduce((n, g, gi) => n + span(gi), 0);
    if (!rowList.length) { flow.innerHTML = `<table class="db-table">${thead}<tbody><tr><td colspan="${cols}" class="dp-empty">当たる行がありません。</td></tr></tbody></table>`; return ""; }
    // 入らなければ、字を詰める → 行を 2〜3 つの列に分けて横に並べる（幅が足りるとき）→ 下の行を隠す の順（2026-10-grid の 2 回目。どの行も見えるように）
    // 幅が足りなければ、列の幅 → 字と余白を詰める（fitWidth。右の列が切れない）
    const W = box.clientWidth;
    for (let k = 1; k <= 3; k++) {
      if (k > 1 && W / k < 470) break;
      const per = Math.ceil(rowList.length / k);
      flow.style.setProperty("--k", k);
      // 列に分けた続きがグループの途中から始まるなら、そのグループの見出しを「（続き）」で頭に置く
      const headAt = (j) => { for (let x = j; x >= 0; x--) if (rowList[x].startsWith('<tr class="db-gtr')) return rowList[x].replace("</span>", "（続き）</span>"); return ""; };
      flow.innerHTML = Array.from({ length: k }, (_, i) => { const a = i * per, cont = a > 0 && rowList[a] && rowList[a].startsWith('<tr class="db-gin"') ? headAt(a) : "";
        return `<div class="dp-tbl"><table class="db-table">${thead}<tbody>${cont}${rowList.slice(a, (i + 1) * per).join("")}</tbody></table></div>`; }).join("");
      flow.classList.remove("is-narrow", "is-narrower");   // 高さで字を決めてから、幅で詰める（前は先に幅で詰め、入る 12px の表まで 11.5px にした）
      if (!shrink(flow, avail)) { fitWidth(flow); return ""; }
    }
    fitWidth(flow);
    const more = moreText([...flow.querySelectorAll(".dp-tbl")].reduce((a, t) => a + fitRows(t, avail), 0), rowDim === "@equip" ? "設備" : "行");
    // 隠れた行に読めない設備があれば、名前と訳を知らせに添える（表のどこにも出ないまま見落とさない）
    const lost = [...flow.querySelectorAll("tr[hidden]")].filter((tr) => tr.querySelector(".db-ngt")).map((tr) => `${tr.cells[0].textContent} ${tr.querySelector(".db-ngt").textContent}`);
    return lost.length ? `${more}・⚠ ${lost.join("・")}` : more;
  }
  /** 表の幅がパネルに入らなければ、詰める段（is-narrow → is-narrower）を 1 つずつ当てる */
  function fitWidth(flow) {
    const over = () => [...flow.querySelectorAll(".dp-tbl")].some((t) => t.scrollWidth > t.clientWidth + 1);
    flow.classList.remove("is-narrow", "is-narrower");
    if (!over()) return;
    flow.classList.add("is-narrow");
    if (over()) flow.classList.add("is-narrower");
  }
  /** 字を 14 → 11px まで詰めて高さに入るか試す → 入らなければ true（詰めた最後のまま） */
  /** 表を高さ H に合わせる: 入る中でいちばん大きな字（15 → 11px）にし、まだ下が空けば行の上下の余白で埋める（縦長のパネルの下が空かない）。
      11px でも入らなければ true（呼んだ所が列に分ける・行を隠す） */
  const TBL_FS = [15, 14, 13, 12, 11.5, 11], TBL_FROM = { s: TBL_FS.slice(3), l: [17, ...TBL_FS], xl: [19, 17, ...TBL_FS] };
  /** fitW: 幅にも入る字にする（12px まで。それより小さくはしない。入らなければ呼んだ所が列を減らす） */
  function shrink(wrap, H, fitW) {
    const nz = wrap.closest("[data-nz]"), sizes = (nz && TBL_FROM[nz.dataset.nz]) || TBL_FS;   // 書式の字の大きさ（版 3.187.0。前は表で効かなかった）
    const tbs = [...wrap.querySelectorAll("table")];
    const set = (fs, pv) => tbs.forEach((tb) => { tb.style.fontSize = fs + "px"; tb.style.setProperty("--tfs", fs + "px"); tb.style.setProperty("--dp-pad", `${pv}px ${fs >= 13 ? 8 : 6}px`); });
    for (const fs of sizes) {
      const pv = fs >= 14 ? 5 : fs >= 13 ? 4 : fs >= 12 ? 3 : 2;
      set(fs, pv);
      if (wrap.scrollHeight > H + 1 || (fitW && fs > 12 && wrap.scrollWidth > wrap.clientWidth + 1)) continue;
      const rows = Math.max(...tbs.map((tb) => tb.rows.length)), spare = H - wrap.scrollHeight;
      // 空きは行の上下に配って埋める（版 3.121.0 で上限 9 → 14px。採点「計算列を集計表・グラフで使う」（program/docs/SCORING_RECORDS.md の行） の built: 総計の下に約 170px の空き）
      if (spare > rows * 2) { set(fs, pv + Math.min(14, Math.floor(spare / rows / 2))); if (wrap.scrollHeight > H + 1) set(fs, pv); }
      return false;
    }
    return true;
  }

  /** 描いている形: 時系列を選んでも、行の 1 段目が時の段でなければ縦棒（組む所の系列の欄も、この形で並べる。版 3.184.0） */
  const shapeOf = (p, d) => (p.visual === "time" && d && d.dims && !C.isTimeDim((d.dims.rows || [])[0]) ? "column" : p.visual);
  /* ---- 設備ごとに並べる（版 3.40.0。esplit facet）: 設備ごとの答え（d.facets）を、同じ形の小さな表・グラフ・数字にして格子に並べる。
     格子の列の数は、パネルの縦横の比に合う数（小さな図がなるべく正方形に近い）。入らない設備は「ほか n 設備」 ---- */
  const FEW_KINDS = / 種類のうち(先頭の|古い方の)分$/, DEEPER = "4 段目からは合わせて描いています";
  /** 設備ごとのヒートマップの列をそろえる（同じ横の位置が、設備によって違う材質だった。列がほとんど重ならなければ〈直の決まりが違うなど〉そろえない。版 3.220.0。GPUI の facet::same_cols と同じ） */
  function sameCols(p, d, fs) {
    const dims = ((fs[0] || {}).answer || {}).dims || {}, nr = (dims.rows || []).length, nc = (dims.cols || []).length, off = ((d.dims || {}).rows || []).length;
    if (p.visual !== "heat" || !nc) return fs;
    const leaves = (a) => new Map(a.cells.filter((c) => c.c.length === nc).map((c) => [JSON.stringify(c.c), c.c]));
    const all = new Map(fs.flatMap((f) => [...leaves(f.answer)]));
    if (all.size * 2 > Math.max(...fs.map((f) => leaves(f.answer).size)) * 3) return fs;
    const swap = (a, key) => (a[key] || []).map((x, i) => (i >= nr && (d[key] || [])[off + i - nr]) || x);      // 並びと名前は、全部の設備を合わせた答えの物
    return fs.map((f) => {
      const a = f.answer, have = leaves(a), add = [...all].filter(([k]) => !have.has(k)).map(([, c]) => ({ r: [], c, v: a.measures.map(() => null) }));
      return { ...f, answer: { ...a, cells: [...a.cells, ...add], orders: swap(a, "orders"), labels: swap(a, "labels") } };
    });
  }
  /** 設備ごとの小さな図の日付をそろえる（版 3.185.0）: ある設備だけに無い日は 0 本の行を足す（率・平均は空）。前は設備ごとに始まりと終わりの日が違い、
      同じ横の位置が違う日だった。日付 1 段の図だけ。足し上げない値の棒には足さない（0 と読める） */
  function sameDays(p, fs) {
    const boxes = ["box", "violin"].includes(p.visual), heat = ["heat", "swimlane"].includes(p.visual) || boxes, a0 = (fs[0] || {}).answer || {}, rows = (a0.dims || {}).rows || [],
      sums = (a0.measures || []).map((m) => ["count", "lots", "sum", "n"].includes(m.agg) && !m.show);
    if (rows.length !== 1 || !C.isTimeDim(rows[0]) || !(heat || TREND.has(p.visual) || (["bar", "column"].includes(p.visual) && sums.every(Boolean)))) return fs;
    const daysOf = (f) => new Set((boxes ? f.answer.boxes || [] : f.answer.cells).filter((c) => c.r.length === 1).map((c) => c.r[0]));
    const all = [...new Set(fs.flatMap((f) => [...daysOf(f)]))].sort(), labels = Object.assign({}, ...fs.map((f) => (f.answer.labels || [])[0]));
    return fs.map((f) => {
      const have = daysOf(f), a = f.answer, add = all.filter((k) => !have.has(k)).map((k) => ({ r: [k], c: [], v: sums.map((s) => (s && !heat ? 0 : null)) }));
      const own = boxes ? a.cells.filter((c) => !c.r.length || all.includes(c.r[0])) : a.cells;        // 箱のある日だけでそろえ、無い設備は場所を空ける（版 3.220.0）
      return { ...f, answer: { ...a, even: boxes, cells: [...own, ...add], orders: [all, ...(a.orders || []).slice(1)], labels: [labels, ...(a.labels || []).slice(1)] } };
    });
  }
  const PLOTS = new Set(["stack", "stack100", "hstack", "hstack100", "donut", "treemap", "pareto", "waterfall", "hist", "box", "violin", "heat", "scatter",
    "control", "xbar", "diag45", "sankey", "swimlane"]);
  /** 値の範囲を全部の図でそろえる形（箱ひげ・散布図は縦と横・管理図は限界の線まで・ヒートマップとスイムレーンは色の濃さ。平均の最大では、ひげや外れ値が切れた。版 3.220.0） */
  const SPANS = new Set(["box", "violin", "heat", "scatter", "control", "xbar", "diag45", "swimlane"]);
  const joined = (xs) => (xs[0] || []).map((_, i) => (i % 2 ? Math.max : Math.min)(...xs.map((x) => x[i])));
  function facets(box, p, d, W, H) {
    // 期間も渡す（長期推移の途中の月は期間の終わりで決まる。渡さないと、設備ごとの図だけ途中の月も月平均に入れていた。版 3.188.0）
    const fs = sameCols(p, d, sameDays(p, d.facets || [])).map((f) => ({ ...f, answer: { period: d.period, ...f.answer } }));
    if (!fs.length) { box.innerHTML = '<p class="dp-empty">当たる設備がありません（設備・条件・期間を見直してください）</p>'; return ""; }
    const kpiLike = p.visual === "kpi", minW = kpiLike ? 120 : 200, minH = kpiLike ? 64 : 120;
    let best = null;
    for (let cols = 1; cols <= fs.length; cols++) {
      const rows = Math.ceil(fs.length / cols), w = (W - (cols - 1) * 8) / cols, h = (H - (rows - 1) * 8) / rows;
      const fit = Math.min(fs.length, Math.max(1, Math.floor(W / (minW + 8))) * Math.max(1, Math.floor(H / (minH + 8))));
      const score = (w >= minW && h >= minH ? 1e6 : 0) - Math.abs(Math.log((w / h) / (kpiLike ? 2.2 : 1.4)));
      if (!best || score > best.score) best = { cols, rows, w, h, score, fit };
    }
    const shown = best.w >= minW && best.h >= minH ? fs : fs.slice(0, best.fit);
    const cols = shown === fs ? best.cols : Math.max(1, Math.floor(W / (minW + 8))), rows = Math.ceil(shown.length / cols);
    const cw = (W - (cols - 1) * 8) / cols, ch = (H - (rows - 1) * 8) / rows;
    box.innerHTML = `<div class="dp-facets" style="--fc:${cols}">${shown.map((f, i) => `<section class="dp-facet" data-i="${i}"><h4 title="${esc(f.name)}">${esc(f.name)}</h4><div class="dp-fbox"></div></section>`).join("")}</div>`;
    // 縦軸は全部の小さな図で同じ（設備どうしを高さで比べられる。2026-10-dashlink の採点）。色は重ねるときのその設備の色
    const fm0 = p.fmt || {}, j = Math.min((p.body || {}).chartAt || 0, ((d.measures || []).length || 1) - 1);
    const hist = p.visual === "hist";      // 区間（1 段目）ごとの、1 つ目の値の計
    const leafMax = (a) => { const nr = hist ? 1 : a.dims.rows.length, nc = hist ? 0 : a.dims.cols.length; 
      return Math.max(0, ...a.cells.filter((c) => c.r.length === nr && !(hist && c.r[0] === "") && c.c.length === (nc && STACKS.has(p.visual) ? 0 : nc)).map((c) => +c.v[hist ? 0 : j] || 0)); };
    // 長期推移・設備の実力の棒は月の合計・割った値なので、日の値でなく描いた図の縦軸の上でそろえる（前は日の最大で切れ、8 も 14 も同じ高さに見えた。版 3.188.0）
    const drawn1 = (a) => { const el = document.createElement("div"); chart(el, { ...p, esplit: "", _facetColor: C.COLORS[0] }, a, cw - 14, ch - 26); return el; };
    const longTop = (a) => drawn1(a)._top || 0;
    // 値を 2 つ以上積む形も、描いた図の積んだ高さでそろえる（1 つの値の最大で切ると、どの棒も同じ高さになった。版 3.219.0）
    const pileTop = (a) => Math.max(0, ...(drawn1(a)._reach || []));
    const top = Math.max(...shown.map((f) => (LONG.has(p.visual) ? longTop : ["stack", "hstack"].includes(p.visual) ? pileTop : leafMax)(f.answer)),
      ...(hist ? [] : fm0.refs || []).map((r) => +r.value || 0));
    // 滝グラフは前の棒に積むので、1 本の大きさでなく積んだ所の端でそろえる（1 本の最大で切ると、計がどの設備も同じ高さになった。版 3.219.0）
    const fall = p.visual === "waterfall";
    const spans = SPANS.has(p.visual) ? joined(shown.map((f) => drawn1(f.answer)._reach).filter(Boolean)) : null;
    const extent = fall ? shown.flatMap((f) => drawn1(f.answer)._reach || []) : spans && spans.length ? spans : null;
    const pal = seriesColors(p), rank = handRank(p, fs.map((f) => f.name)) || ((_, i) => i), base = (n, i) => (fm0.colors || {})[n] || pal[(rank(n, i) + 1) % pal.length];
    const one = (f, i) => ({ ...p, esplit: "", _facetColor: base(f.name, i), _extent: extent, fmt: { ...fm0, legend: fm0.legend || (kpiLike ? "none" : ""), ...(fm0.ymax == null && top > 0 && !kpiLike && !fall && !spans && p.visual !== "none" ? { ymax: top } : {}) } });
    if (p.visual === "none") whole.set(box.querySelector(".dp-facets"), () => fs.map((f, i) => ({ name: f.name, tb: fullTable(one(f, i), f.answer) })));
    const notes = [], marks = new Set(), colsCut = new Set();
    let cut = "";      // 小さな図が行を切ったときの知らせ（「新しい方の 5 / 14 を…」の頭）
    box.querySelectorAll(".dp-facet").forEach((sec, i) => {
      sec.style.setProperty("--fc0", base(shown[i].name, i));
      const nt0 = render(sec.querySelector(".dp-fbox"), one(shown[i], i), shown[i].answer, kpiLike ? { w: cw - 2, h: ch - 22 } : { w: cw - 14, h: ch - 26 });      // グラフは枠・余白・題の内（前は右 12px・下 4px が切れた）
      const nt = (nt0 || "").replace(/新しい方の [\d,]+ \/ [\d,]+ (?:日|か月|年|時)を描いています(?!（)/, "日付は新しい方の分だけ").replace(/ほか [\d,]+ レーン（広げると出ます）/, "レーンは一部だけ");      // 日の数は設備で違う（スイムレーン図。版 3.221.0）
      if (!cut && nt) { const x = nt.split("・").find((t) => /^(?!列は)[^「]*\d \/ \d/.test(t)); if (x) cut = `図ごとに${x.split(" / ")[0]} 行まで`; }
      (nt || "").split("・").filter((t) => PLOTS.has(p.visual) && /^列は.*\d \/ \d/.test(t)).forEach((t) => colsCut.add(t));
      if (nt && p.visual === "none") notes.push(nt);
      // 積み上げ・ドーナツなどの知らせのうち、どの設備にも言えること（数の入らない字）を 1 回だけ言う（版 3.219.0）
      if (PLOTS.has(p.visual)) (nt || "").split("・").filter((x) => x && (FEW_KINDS.test(x) || x.includes("＝") || x === DEEPER || !/[0-9]/.test(x)))
        .forEach((x) => marks.add(FEW_KINDS.test(x) ? `種類が多い設備は${x.match(FEW_KINDS)[1]}分だけ` : x));
      // 長期推移の目盛りの ※ のわけは、並べた図の下で 1 回だけ言う（前は ※ だけが出て、わけがどこにも無かった。版 3.188.0）
      if (LONG.has(p.visual)) (nt || "").split("・").filter((x) => x.startsWith("※")).forEach((x) => marks.add(x.replace(/は途中なので、.*$/, "は途中（月平均に含めず）")));
      // どの設備の数か（明細はその設備だけを開く。前は全部の設備を合わせた明細が開き、見せた数と合わなかった）
      sec.querySelectorAll("[data-dr]").forEach((x) => { x.dataset.dr = JSON.stringify({ ...JSON.parse(x.dataset.dr), f: shown[i].name }); });
    });
    // 小さな表は、何を省いたか（列か行か・日付なら古い方）を言う。直し方は、後ろの「ほか n 設備」と 1 回だけ言う
    const kinds = ["列", "行"].filter((k) => notes.some((x) => x.includes(` ${k}`))).map((k) => (notes.some((x) => new RegExp(`古い \\d+ ${k}`).test(x)) ? "古い" : "") + k);
    if (kinds.length) cut = `入らない${kinds.join("・")}は省略${fs.length > shown.length ? "" : "（広げると出ます）"}`;
    // 列を切ったこと（行とは別に言う。設備で数が違えば、数は言わない。版 3.220.0）
    if (colsCut.size) cut = [cut, colsCut.size === 1 ? [...colsCut][0] : `列は${[...colsCut][0].includes("新しい") ? "新しい方の" : "先頭の"}分だけ`].filter(Boolean).join("・");
    const more = fs.length > shown.length ? `ほか ${fs.length - shown.length} 設備（広げると出ます）` : "", said = [cut, ...marks];
    return (PLOTS.has(p.visual) ? [more, ...said] : [...said, more]).filter(Boolean).join("・");
  }

  /** パネルの中身を描く（sub: 数字の形の下に出す添え書き〈期間・元〉）→ 下に出す知らせの字（描かなかった行など） */
  /** 値の計算（版 3.45.0。要望 3: 書式の「計算」＝ 値÷1000・値×100 など）。答えの数（cells の v）を式で置き換えた写し。
      設備ごとに並べる形は、設備ごとの答えに当てる。同じ写しに 2 度当てない（並べる形は 1 枚ずつ render を通る） */
  const CALCD = Symbol("calcd");
  function calcd(p, d) {
    const fn = window.NumFormat && (p.fmt || {}).expr ? NumFormat.expr(p.fmt.expr).fn : null;
    if (!fn || !d || d[CALCD] || d.equips) return d;
    const one = (a) => (a && a.cells ? { ...a, cells: a.cells.map((c) => ({ ...c, v: c.v.map((x) => (typeof x === "number" ? fn(x) : x)) })), [CALCD]: true } : a);
    return d.facets ? { ...d, facets: d.facets.map((f) => ({ ...f, answer: one(f.answer) })), [CALCD]: true } : one(d);
  }
  /** パネルのスライサー（版 3.52.0。visual slicer。2026-10-dslicer の G）: 行の段 1 つ目の値ごとに、件数と量の棒を持つ札を縦に 1 列で並べる。
      札はパネルの高さに広げ（26〜56px）、入らなければ名前と数が入る限り列を分け、次に下の知らせの行を札に譲り、それでも入らなければ中で送る。
      押した値（p._picked）は濃い地。押すと dashboard.js が選びを覚え、同じデータのほかのパネル（p._hits 枚）を絞る */
  function slicer(box, p, d, W, H) {
    const lab = (d.labels || [])[0] || {}, cnt = new Map((d.cells || []).filter((c) => c.r.length === 1).map((c) => [c.r[0], c.v[0]]));
    const items = ((d.orders || [])[0] || []).map((k) => ({ value: k === "" ? "" : k[0] === "$" ? k.slice(1) : String(lab[k] ?? k), label: k === "" ? "（空欄）" : String(lab[k] ?? k), n: +cnt.get(k) || 0 })).sort((a, b) => (a.value === "") - (b.value === "") || b.n - a.n || a.label.localeCompare(b.label, "ja", { numeric: true }));   // 多い順（自分の選びでは数が変わらないので、押しても並びが動かない）
    if (!items.length) { box.innerHTML = '<p class="dp-empty">値がありません（データ・条件を見直してください）</p>'; return ""; }
    const picked = new Set(p._picked || []), max = Math.max(1, ...items.map((x) => x.n)), fm = (v) => C.fmt(v);
    const gap = 6, wide = (t) => [...t].reduce((a, c) => a + (c < "\u0100" || (c >= "\uff61" && c <= "\uff9f") ? 7.5 : 13), 0);
    const need = Math.max(...items.map((x) => wide(x.label) + wide(fm(x.n)) + 30)), most = Math.max(1, Math.floor((W + gap) / (need + gap)));
    const tall = (c, foot) => { const rows = Math.ceil(items.length / c); return Math.floor((H - 26 - (foot ? 23 : 0) - gap * (rows - 1)) / rows); };
    // 知らせの行を出せる形から順に、札が 26px 以上になる列の数を探す（効く先が無い知らせは、札が入らなくても残す）
    let cols = 0, foot = p._hits != null;
    const seek = () => { for (let c = 1; c <= most && !cols; c++) if (tall(c, foot) >= 26) cols = c; };
    seek();
    if (!cols && p._hits) { foot = false; seek(); }
    const h = Math.max(26, Math.min(56, tall(cols || most, foot)));
    cols = cols || most;
    const head = `<div class="sp-head"><span>${picked.size ? `<b>${picked.size}</b> / ${items.length} を選んでいます` : `すべて（${items.length}）`}</span>`
      + (picked.size ? '<button type="button" class="sp-clear" data-db-spclear title="選びを外して、すべてに戻します">× 選びを外す</button>' : "") + "</div>";
    const cards = items.map((x) => { const on = picked.has(x.value);
      return `<button type="button" class="sp-v${on ? " on" : ""}${picked.size && !on ? " is-out" : ""}" data-db-spv="${esc(x.value)}" aria-pressed="${on}" title="${esc(x.label)}: ${esc(fm(x.n))}（押すと選ぶ・もう一度で外す）">`
        + `<span class="sp-l">${esc(x.label)}</span><span class="sp-n">${esc(fm(x.n))}</span><i style="width:${Math.round(x.n / max * 100)}%" aria-hidden="true"></i></button>`; }).join("");
    const say = foot ? `<div class="sp-foot">${p._hits ? `同じデータ（${esc(p._srcName || "")}）の ${p._hits} 枚のパネルに効きます` : "同じデータのパネルがありません（効く先がありません）"}</div>` : "";
    box.innerHTML = `<div class="sp-wrap">${head}<div class="sp-list" style="--sp-cols:${cols};--sp-h:${h}px" role="group" aria-label="値で絞る">${cards}</div>${say}</div>`;
    return "";
  }
  /** 途中の月（版 3.103.0。採点の指摘 7）: 基準の数を数えた答えの月の段で、終わりまで数えていない月の札に「途中（10/1〜10/2）」を添える */
  function partialMark(d) {
    const pt = d && d.bases && d.bases.partial;
    if (!pt || !d.labels) return d;
    const labels = d.labels.map((x) => ({ ...x }));
    Object.entries(pt).forEach(([i, keys]) => Object.entries(keys).forEach(([k, [a, b]]) => {
      if (labels[+i] && labels[+i][k] != null) labels[+i][k] = `${labels[+i][k]}\n途中（${md(a)}〜${md(b)}）`;     // 表は 2 行（th は pre-line）・グラフの字は空白で 1 行
    }));
    return { ...d, labels };
  }
  function render(box, p, d, size, sub = "") {
    d = partialMark(calcd(p, d));
    const W = Math.max(60, Math.floor(size.w)), H = Math.max(40, Math.floor(size.h));
    look(box, p.fmt);
    if (["gantt", "abc", "lotgantt"].includes(p.visual)) return d.kind === p.visual ? window.DashOps[p.visual](box, p, d, W, H) : "";   // 稼働・ABC 分析（版 3.46.0）・ロットの流れ（版 3.153.0。dashboard-ops.js）
    if (d.facets) return facets(box, p, d, W, H);
    if (p.visual === "slicer") return slicer(box, p, d, W, H);
    if (p.visual === "kpi") { kpi(box, p, d, W, H, sub); return ""; }
    if (p.visual === "none") return table(box, p, d, W, Math.floor(size.h));
    return chart(box, p, d, W, H);
  }

  /** 値を 1 つしか描けない形の知らせ: 何を描いているか（計算だけの図は、題にも軸にも計算の名が出なかった。版 3.194.0） */
  function oneNote(d) {
    const m = d.measures[0], many = d.measures.length > 1, calc = m.role === "calc";
    return many || calc ? `「${m.name}${calc && m.utext ? `（${m.utext}）` : ""}」${many ? "だけ" : ""}を描いています` : "";
  }

  /** 組む所のカードの「グラフのどこに出るか」（版 3.194.0）: i 番目のデータをいま何で描くか（棒・線・面。推移の形のほかは ""）。
      前は役割で決め打ちで、目標を ② に替えると、カードは「棒」・図は線と食い違った */
  function sideKind(p, d, i) {
    const m = ((p.link.sides[i] || {}).measure) || { agg: "lots" }, v = p.visual, ms = (d && d.measures) || [];
    if (!TREND.has(v)) return "";
    const base = v === "combo" ? (i ? "line" : "bar") : i || v === "line" ? "line" : v === "time" ? (C.ADDITIVE.has(m.agg) && !m.show ? "bar" : "line") : "area";
    const own = ms[i] && ms[i].side === i ? ((serFmt(p.fmt, ms).series || {})[seriesNamer(ms)(ms[i])] || {}).kind : "";
    return { bar: "棒", line: "線", area: "面" }[own || base] || "";
  }

  /** パネルの知らせ（読めなかった設備・効かない条件・ロット数の注意）。見出しの ⚠ の札に出す（中身の上に被せない） */
  function notes(d) {
    const out = [];
    const all = [...(d.failed || []), ...(d.skipped || [])], bad = all.filter((x) => x.kind !== "copying"), wait = all.filter((x) => x.kind === "copying");
    const names = (xs) => [...new Set(xs.map((x) => x.name))].join("・");      // 合わせたデータがどちらも読めない設備は 1 回だけ
    // 入れた直後など、共有から写している最中の設備は「読めない」ではなく待ち（写し終えると数に入る。画面は 4 秒ごとに引き直す。版 3.46.0）
    if (wait.length) out.push(`写しています（写し終えると数に入ります）: ${names(wait)}`);
    if (bad.length) out.push(`読めない設備: ${names(bad)}`);
    if ((d.ignoredFilters || []).length) out.push(`効かない条件（表に無い列）: ${d.ignoredFilters.join("・")}`);
    if (d.equipIgnored) out.push("このデータは設備を見分けられないので、設備の選び・まとめは効きません（データ元で設備の列を決めてください）");
    if (d.note) out.push(d.note);
    if (d.bases && d.bases.outside) out.push(`直の分からない実績が ${d.bases.outside.toLocaleString()} 行あります（勤務体系の直の外・時刻なし。稼働直・稼働率には入りません）`);
    if (d.bases && (d.bases.noShift || []).length) out.push(`勤務体系の無い設備（${d.bases.noShift.join("・")}）は、1日の直数が 0 なので直で割れません（マスタ管理の「勤務体系」）`);
    return out;
  }

  /* ---- 期間の種類（組む所・パネルを絞る面・パネルの添え書きで同じ言葉。サーバーの pivot.PERIODS と同じ鍵）。
     版 3.69.0（利用者の要望 2026-11-04 の 4）: 今日を含まない n 日・今月を含む n か月・今年・昨年・今年を含む n 年 ---- */
  const PERIOD_KINDS = [["today", "今日"], ["yesterday", "前日"], ["days", "直近 n 日（今日を含む）"], ["days_before", "直近 n 日（今日を含まない）"],
    ["this_month", "今月"], ["last_month", "先月"], ["months", "直近 n か月（今月を含む）"], ["this_year", "今年"], ["last_year", "昨年"], ["years", "直近 n 年（今年を含む）"]];
  /** 数 n を持つ種類 → [単位, 上限, 既定]（上限はサーバーと同じ） */
  const PERIOD_N = { days: ["日", 3660, 7], days_before: ["日", 3660, 7], months: ["か月", 120, 3], years: ["年", 10, 3] };
  /** 期間 → 数 n（種類の上限に収める） */
  const periodN = (pr) => { const u = PERIOD_N[pr && pr.kind]; return u ? Math.max(1, Math.min(u[1], Math.trunc(+pr.n) || u[2])) : 0; };
  /** 期間の短い言葉（直近 7 日・直近 7 日（今日を除く）・直近 3 か月・今年 など。日付で決める・n か月前は呼ぶ側が決める → 空） */
  function periodWord(pr) {
    if (!pr || !pr.kind) return "";
    const n = periodN(pr);
    return { days: `直近 ${n} 日`, days_before: `直近 ${n} 日（今日を除く）`, months: `直近 ${n} か月`, years: `直近 ${n} 年` }[pr.kind]
      || (PERIOD_KINDS.find((x) => x[0] === pr.kind) || ["", ""])[1];
  }
  /** 数 n の欄（n を持つ種類だけ）。attrs … 欄の印（data-de-pn など）・cls … 欄の class */
  const periodNInput = (pr, attrs, cls) => { const u = PERIOD_N[pr && pr.kind];
    return u ? `<input type="number" min="1" max="${u[1]}" ${attrs} value="${periodN(pr)}" aria-label="${u[0] === "日" ? "日" : u[0]}の数" class="${cls}">${u[0]}` : ""; };
  /** 種類を選び直したときの数（単位が同じなら今の数・違えば既定） */
  const periodNFor = (old, kind) => { const u = PERIOD_N[kind]; if (!u) return old && old.n ? old.n : 7;
    const ou = PERIOD_N[old && old.kind]; return ou && ou[0] === u[0] ? periodN({ kind, n: old.n }) : u[2]; };

  window.DashPanels = { sideKind, dataOf, shapeOf, wholeTables, stackable, flatAnswer, withOther, trimRows, PERIOD_KINDS, PERIOD_N, periodN, periodWord, periodNInput, periodNFor, ROLE_COLOR, linkColors, render, calcd, autoUnit, board, notes, periodText, measName, headName, seriesNamer, serAliases, serFmt, dimName, md, colorOf, kindOf, groupTitle, unitOf, boardKeys, boardTree, NONE_GROUP, SOURCE_COLOR, PALETTES, seriesColors, drawnColor: (id, name) => (drawn.get(id) || new Map()).get(name),
    drawnSeries: (id, name) => (drawnSer.get(id) || new Map()).get(name) || null };
})();
