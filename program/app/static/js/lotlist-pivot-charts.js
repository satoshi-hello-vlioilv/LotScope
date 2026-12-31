/* =========================================================================
   集計表・グラフの描き方（版 3.27.0〜。組み方・表・覚えは lotlist-pivot.js。ここはグラフの形の登録と、答え → SVG だけ）
   - グラフの形は DEFS の 1 か所に登録する（鍵・名前・目的のまとまり・絵・説明・向く組み方・描く関数）。
     画面の形を選ぶ所（lotlist-pivot.js）・組み方のプリセット（前の版の pivot_presets の CHARTS）は、この鍵で揃える
   - 目的のまとまり（GROUPS）: 推移を見る・比べる・内訳を見る・ばらつきを見る・関係を見る・表。形が増えても、まず目的で選べる
   - 描く関数は ctx = {m: 表の形（buildModel）, d: サーバーの答え, s: 組み方, W, H, measName, dimName, label, compact} → {svg, legend, side, note?}（note: パネルの下に出す知らせ。ダッシュボードは凡例の添え書きを出さないので）
     compact（版 3.37.0。ダッシュボードのパネル）: 余白を詰め、横の傾向の面（side）の分を空けない（パネルの大きさに収める）
   - 数え方はサーバー（前の版の pivot）。ここでは足し上げ・並べ替え・割合・管理限界（I 管理図）・回帰の直線だけを数える
   ========================================================================= */
(function () {
  "use strict";
  const { esc } = TPA;
  // 系列の色。ダッシュボードのパネルは draw の ctx.colors で替える（データの種類の色。描く間だけ差し替える: draw）
  const REST = "#a9b4be";   // 「その他」の色
  let COLORS = ["#b5822a", "#2f7d78", "#4a62b0", "#c9564a", "#7658ae", "#5c8a2a", "#1f6aa8", "#8a5f18", "#5a6f77", "#d35d8e", "#0d8191", "#a5372c"];
  const ALERT = "#c9564a", WARN = "#b5822a", MUTED = "#6b7680", INK = "#33404d";
  const ADDITIVE = new Set(["count", "lots", "sum", "n"]);
  const SEP = "\u001f";
  const ALL = { type: "all", path: [] };        // 列の段の頭が空＝その行の全体（サーバーは段の頭の組をすべて数えるので、いつもある）
  /* 明細の鍵（版 3.126.0。ダッシュボードの数から元の行へ）: ctx.drill のときだけ、数の印（棒・点・扇形）にセルの行・列の鍵と値の番号を付ける。
     鍵は答えの cells の r・c と同じ字（窓の POST /api/dashboard/drill がそのまま受け取る） */
  let DRL = false;
  const drA = (r, c, j) => (DRL && r ? ` data-dr="${esc(JSON.stringify({ r, c: c || [], m: j || 0 }))}"` : "");
  const TIME_PARTS = new Set(["date", "ym", "year", "hour"]);

  /* ---- 字と目盛り ---- */
  const fmt = (v) => {
    if (v == null || v === "") return "";
    if (typeof v !== "number") return String(v);
    if (Number.isInteger(v)) return v.toLocaleString("ja-JP");
    return v.toLocaleString("ja-JP", { maximumFractionDigits: Math.abs(v) >= 1000 ? 1 : 3 });
  };
  const short = (v) => (Math.abs(v) >= 1e8 ? `${+(v / 1e8).toFixed(1)}億` : Math.abs(v) >= 1e4 ? `${+(v / 1e4).toFixed(1)}万` : fmt(Math.round(v * 100) / 100));
  const pct = (v) => `${(Math.round(v * 1000) / 10).toFixed(1)}%`;
  const clip = (t, n) => (t.length > n ? t.slice(0, n - 1) + "…" : t);
  /* ---- 字の幅で決める名前（版 3.47.0。利用者の要望 2026-10-21 の 2 回目の 5。評価関数 tools/ui-eval-labels.mjs） ----
     前は項目の名前を字の数で切っていた（12 字・1 本の幅 ÷ 8 字 など）。字の幅（全角・半角）も余白も見ないので、入る名前も「…」になり、
     斜めにした字は図の下からはみ出し、積み上げでは隣と重なった。いまは字の幅を測り、入れば切らない。入らないときだけ、使える幅で「…」 */
  const AXPX = () => (F.size === "l" ? 13 : 11);          // 軸の字の大きさ（.pv-ax。書式の字の大きさ「大」は 13px）
  let MEAS = null;
  /** 字の幅（px）。画面の字（体の字体）で測る。測れなければ全角 1・半角 0.58 のおおよそ */
  function textW(t, px = AXPX(), weight = 400) {
    const str = String(t ?? "");
    try {
      if (!MEAS) { MEAS = document.createElement("canvas").getContext("2d"); MEAS.fam = getComputedStyle(document.body).fontFamily || "sans-serif"; }
      MEAS.font = `${weight} ${px}px ${MEAS.fam}`;
      return MEAS.measureText(str).width;
    } catch (e) { return [...str].reduce((w, ch) => w + (/[ -~｡-ﾟ]/.test(ch) ? 0.58 : 1), 0) * px; }
  }
  /** 幅 w（px）に入る名前: 入ればそのまま・入らなければ入るところまでで「…」 */
  function fitW(t, w, px = AXPX(), weight = 400) {
    const str = String(t ?? "");
    if (textW(str, px, weight) <= w) return str;
    const cs = [...str];
    let lo = 1, hi = Math.max(1, cs.length - 1);
    while (lo < hi) { const mid = (lo + hi + 1) >> 1; if (textW(cs.slice(0, mid).join("") + "…", px, weight) <= w) lo = mid; else hi = mid - 1; }
    return cs.slice(0, lo).join("") + "…";
  }
  /** lines 段まで折る: 段ごとに幅 w に入るところまで（後ろ 6 割に区切りの字〈空白・・・-・（〉があれば、そこで）→ 段の並び（最後の段は残り全部。入るかは呼ぶ側が測る） */
  function wrapN(t, w, lines, px = AXPX()) {
    let cs = [...String(t ?? "")];
    const out = [];
    while (out.length < lines - 1 && cs.length) {
      let k = cs.length;
      while (k > 1 && textW(cs.slice(0, k).join(""), px) > w) k--;
      if (k >= cs.length) break;
      const brk = cs.slice(0, k).map((ch, i) => (/[\s・･\-_/〜（(]/.test(ch) ? i : -1)).filter((i) => i >= k * 0.4).pop();
      if (brk != null && brk > 0) k = /[（(]/.test(cs[brk]) ? brk : brk + 1;
      out.push(cs.slice(0, k).join("").trimEnd());
      cs = [...cs.slice(k).join("").trimStart()];
    }
    if (cs.length) out.push(cs.join(""));
    return out;
  }
  /** 横軸の項目の名前の置き方（縦棒・パレート・積み上げ・箱ひげ・バイオリン・項目の折れ線）: names・iw（軸の長さ）・H・step（何個おきに書くか）
      → {extra（下の余白に足す高さ）, every（何個おきに書くか）, text(i, x, y)（y は 1 段目の字の下の線）}。
      書式で字の向き（xrot）を決めていなければ、1 段で入る → 2 段で入る → 斜め（35°。下の余白に入る長さまで切る）の順に選ぶ。turn … 書式の代わりの向き */
  function catAxis(names, iw, H, ctx, step = 1, turn = 0) {
    const px = AXPX(), gw = (iw / Math.max(1, names.length)) * step, slot = gw - 6, rot = F.xrot ? +F.xrot : turn;
    const need = Math.max(0, ...names.map((t) => textW(t, px)));
    if (!rot && need <= slot) return { extra: 0, every: step, text: (i, x, y) => `<text x="${x}" y="${y}" text-anchor="middle" class="pv-ax">${esc(names[i])}</text>` };
    // 2 段（高いグラフは 3 段）まで折って入るなら折る（横に読める。斜めより目が動かない）
    for (let k = 2; !rot && slot >= 40 && k <= (H >= 200 ? 3 : 2); k++) {
      const ls = names.map((t) => wrapN(t, slot, k, px));
      if (ls.every((l) => l.length <= k && textW(l[l.length - 1], px) <= slot)) {
        const rows = Math.max(...ls.map((l) => l.length));
        return { extra: (px + 2) * (rows - 1), every: step,
          text: (i, x, y) => `<text x="${x}" y="${y}" text-anchor="middle" class="pv-ax">${ls[i].map((t, j) => (j ? `<tspan x="${x}" dy="${px + 2}">${esc(t)}</tspan>` : esc(t))).join("")}</text>` };
      }
    }
    const deg = rot || 35, rad = (deg * Math.PI) / 180, sn = Math.sin(rad), cs = Math.cos(rad);
    const room = Math.max(40, Math.min(ctx.compact ? H * 0.42 : 150, 170));            // 斜めの字に使える下の余白の高さ
    const L = Math.max(px * 2, Math.min(need, (room - 12 - px * cs) / sn));             // 字の長さの上限
    const every = step * Math.max(1, Math.ceil((px + 2) / Math.max(1, gw * sn)));        // 平らに並ぶ字の間（幅 × sin）が字の高さより狭ければ間引く
    return { extra: Math.max(0, Math.ceil(8 + L * sn + px * cs + 2) - 24), every,
      // 左の端: 字の上の端は傾きの分だけ左へ出る（px × sin）。図の左の端を越えない長さまで
      text: (i, x, y) => `<text transform="translate(${x + 3},${y - 8}) rotate(-${deg})" text-anchor="end" class="pv-ax">${esc(fitW(names[i], cs > 0.01 ? Math.min(L, (x + 3 - px * sn - 1) / cs - 1) : L, px))}</text>` };
  }

  /* ---- 書式（版 3.39.0。ダッシュボードのパネルの書式 fmt。描く間だけ draw が置く。一覧の集計表は空＝今までの描き方） ----
     labels … 数値ラベル（none・top〈上〉・inside〈棒の中。積み上げはそれぞれの段〉・both。空なら組み方の「数値ラベル」で top か none）
     xdate  … 横軸の日付の形（md 10/2・mdw 10/2(金)・d 2・dw 2(金)・ymd 2026/10/2・ym 26/10・w 金）。xrot … 横軸の字の向き（0・45・90）
     digits … 小数の桁・unit … 単位（none・k〈千〉・man〈万〉。空は 万・億 を自動）・ymin/ymax … 縦軸の範囲・grid … 補助線（false で消す）
     refs   … 基準線 [{value, label, color}]・colors … 系列・項目の名前 → 色 */
  let F = {};
  const LBL = { top: false, inside: false };
  /** 数値ラベル・目盛りの字（書式の桁・単位。無ければ short と同じ） */
  // 単位で割る（千・万・百万・億）。表示形式（F.num。Excel の書式コード・num-format.js）があれば、割った数をその形で書く（単位の字はコードに入れる）
  const DIVS = { k: [1e3, "千"], man: [1e4, "万"], m: [1e6, "百万"], oku: [1e8, "億"], none: [1, ""] };
  function nf(v) {
    if (v == null || v === "" || typeof v !== "number") return v == null ? "" : String(v);
    const u = F.unit || "auto", dg = F.digits;
    if (F.num && window.NumFormat) return NumFormat.text(v / (DIVS[u] || [1])[0], F.num);
    if (u === "auto" && dg == null) return short(v);
    const [div, suf] = DIVS[u] || (Math.abs(v) >= 1e8 ? [1e8, "億"] : Math.abs(v) >= 1e4 ? [1e4, "万"] : [1, ""]);
    const x = v / div;
    return (dg == null ? (TDIG != null ? fixed(x, TDIG) : fmt(Math.round(x * 100) / 100)) : x.toLocaleString("ja-JP", { minimumFractionDigits: dg, maximumFractionDigits: dg })) + suf;
  }
  /** 数値ラベルの字（版 3.50.1）: 値ごとの桁（measures の dec）があればその桁。系列の名前が分かれば、その系列の値の桁（SDEC）。
      パネルの書式で桁・表示形式を決めていれば、そちらが勝つ（measFmt と同じ決まり）。目盛りは nf のまま（桁で 0.25 が 0 にならない） */
  let SDEC = new Map(), LDEC = null;
  /** 別のデータを合わせた答えの率（達成率・計算の %）か。値の札と、率だけの目盛りに % を付ける（版 3.194.0。3,700.0 が件数に見えた） */
  const isPct = (m) => !!m && (m.role === "rate" || (m.role === "calc" && m.utext === "%"));
  /** その側の目盛りが率だけか（率だけの側は目盛りの字に % が付くので、左の余白を PCT_PL に広げる: 「4,000%」の頭が切れた） */
  const sidePct = (ms, series, side) => { const on = series.filter((q) => q.axis === side); return on.length > 0 && on.every((q) => isPct(ms[q.j])); };
  const PCT_PL = 54;
  let PCTS = new Map(), LPCT = false;      // 値の名 → 率か・名前の分からない所（SDEC・LDEC と同じ決まり）
  const pctNf = (on) => (v) => { const t = nf(v); return on && t && !F.num ? `${t}%` : t; };
  function lf(v, name) {
    const dg = name != null && SDEC.has(name) ? SDEC.get(name) : LDEC, out = pctNf(name != null && PCTS.has(name) ? PCTS.get(name) : LPCT);
    if (dg == null || F.digits != null || F.num) return out(v);
    const keep = F;
    F = { ...F, digits: dg, unit: F.unit && F.unit !== "auto" ? F.unit : "none" };
    try { return out(v); } finally { F = keep; }
  }
  /** 系列・項目の色（書式で名前に色を決めていれば、その色） */
  // 描いた色は USED に控える（版 3.41.0。組む所の「系列」の見本は、描いた色そのもの: 見本と線の色が食い違っていた）
  let USED = null;
  let SER = null;      // 描いた系列の形と目盛り（名前 → {kind, axis}。組む所の「自動（棒）」に使う。版 3.46.0）
  /* 種類の色（版 3.121.0。採点「計算列を集計表・グラフで使う」（program/docs/SCORING_RECORDS.md の行） の built: 同じ区分〈厚・薄〉が集計表と組む所で違う色だった）: 種類の少ない段（8 つまで）の値は、
     名前で決まる色にする（集計表・ダッシュボードで同じ。図の中で同じ色が重なれば次の色へ）。CATF は描く間だけ（draw の ctx.catColor） */
  const CAT = ["#7658ae", "#5c8a2a", "#8a5f18", "#5a6f77", "#7a7a1f", "#8e4f76"];
  const hashOf = (t) => { let h = 0; for (const ch of String(t)) h = (h * 31 + ch.codePointAt(0)) >>> 0; return h; };
  /** base … 名前の色を選ぶ頭の色の数（既定は全部）。頭の色が尽きた名前だけ、残りの色へ（見分けやすい順に並べた組の頭 8 色を使う: longChart） */
  function catColors(names, list = CAT, base = list.length) {
    const used = new Set(), map = new Map(), b = Math.min(base, list.length);
    names.forEach((n) => {
      let i = hashOf(n) % b;
      for (let k = 0; k < b && used.has(i); k++) i = (i + 1) % b;
      if (used.has(i)) i = list.findIndex((_, x) => !used.has(x));
      if (i < 0) i = hashOf(n) % list.length;
      used.add(i); map.set(n, list[i]);
    });
    return (n) => map.get(n) || list[hashOf(n) % b];
  }
  /** 色の組から、見分けやすい順に n 色を選ぶ（OKLab の距離で、選んだ色からいちばん遠い色を次に。頭は組の 1 色目）。積み上げの隣の段は
      明るさより色合いで見分けるので、明るさの差は 0.3 倍に数える（1 倍では赤と暗い赤・黄土と茶が両方残った） */
  function oklab(hex) {
    const v = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
    const l = Math.cbrt(0.4122214708 * v[0] + 0.5363325363 * v[1] + 0.0514459929 * v[2]), m = Math.cbrt(0.2119034982 * v[0] + 0.6806995451 * v[1] + 0.1073969566 * v[2]),
      s = Math.cbrt(0.0883024619 * v[0] + 0.2817188376 * v[1] + 0.6299787005 * v[2]);
    return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s];
  }
  function distinctColors(list, n) {
    const ok = list.filter((c) => /^#[0-9a-f]{6}$/i.test(c));
    if (ok.length <= 1) return list;
    const lab = ok.map(oklab), dist = (a, b) => Math.hypot(0.3 * (a[0] - b[0]), a[1] - b[1], a[2] - b[2]), out = [0];
    while (out.length < Math.min(n, ok.length)) {
      let best = -1, bd = -1;
      ok.forEach((_, i) => { if (out.includes(i)) return; const d = Math.min(...out.map((k) => dist(lab[i], lab[k]))); if (d > bd) { bd = d; best = i; } });
      out.push(best);
    }
    return out.map((i) => ok[i]);
  }
  /** 行・列の段の種類の色（集計表・ダッシュボードの共通の決め方）: 段が 1 つで時の段でなく、8 種類までなら名前で決まる色 → 関数（当てないなら null） */
  function fewColors(dims, names, list = CAT) {
    const d0 = (dims || [])[0];
    // 色の数より多い種類は、名前の色にしない（版 3.136.0。前は 8 つまでを 6 色で塗り、2 つの名前が同じ色になった〈LS3・ＣＲ２・ﾛｰﾙ1 が同じ緑〉）
    if ((dims || []).length !== 1 || !d0 || String(d0.column).startsWith("@") || isTimeDim(d0) || !names.length || names.length > Math.min(8, list.length)) return null;
    return catColors([...names].sort(), list);
  }
  let CATF = null;
  // 系列の名前と並びの番号 → 色の番号（描く間だけ。ctx.rank。設備を手で並べても色が入れ替わらない: dashboard-panels.js の handRank。版 3.182.0）
  let RANK = (_, k) => k;
  // 列が設備の系列の色は 2 つ目から（描く間だけ 1）: 折れ線・設備ごとの小さな図と、横棒の内訳・縦棒・積み上げで、同じ設備が同じ色（版 3.185.0）
  let OFF = 0;
  /** 積み上げ棒に重ねる折れ線の色（棒の色と混ざらない濃い色。2 つ目以降の値の順） */
  const LINE_INK = [INK, ALERT, MUTED];
  const cof = (name, fallback) => { const c = (F.colors && F.colors[name]) || fallback; if (USED && !USED.has(name)) USED.set(name, c); return c; };
  /** 縦軸の上の端（書式の ymax か、きりの良い最大）と下の端（ymin か 0）。基準線も入る高さにする（前は目標 20 の線が上の端〈6〉に貼り付き、目標が 6 に見えた。版 3.188.0） */
  const refTop = (v) => Math.max(v, ...(F.refs || []).map((r) => +r.value || 0));
  const topOf = (v) => (F.ymax != null && (F.ymax > 0 || v <= 0) ? F.ymax : niceMax(refTop(v)));
  const lowOf = (top) => (F.ymin != null && F.ymin < top ? F.ymin : 0);
  /** 範囲の目盛り（管理図・箱ひげ・散布図）に書式の縦軸の範囲を当てる */
  function rangeFix(r) {
    if (F.ymin == null && F.ymax == null) return r;
    const lo = F.ymin != null ? F.ymin : r.lo, hi = F.ymax != null && F.ymax > lo ? F.ymax : Math.max(r.hi, lo + 1e-9);
    return { lo, hi, ticks: niceRange(lo, hi).ticks.filter((t) => t >= lo - 1e-9 && t <= hi + 1e-9) };
  }
  /** 基準線の字（名前があれば「名前 値」）と、その見積もりの幅（漢字・かなは字の大きさ・ほかは 0.62 倍・前後 4px。GPUI の panel::ref_w と同じ） */
  const refOut = (v) => (F.ymax != null && v > F.ymax) || (F.ymin != null && v < F.ymin);   // 決めた範囲の外の線は端に描くので、そう言う
  const refText = (r) => `${r.label || ""}${r.label ? " " : ""}${nf(r.value)}${refOut(r.value) ? "（枠の外）" : ""}`;
  const refW = (text) => { const px = AXPX(); return [...text].reduce((a, ch) => a + (ch.codePointAt(0) >= 0x2e80 ? px : px * 0.62), 0) + 4; };
  /** 時の縦棒の右の空き（GPUI の panel::ref_pad）: 基準線の名前は描く所の右の外（右の目盛りがあれば目盛りの字の外）に置き、入らなければ右を空ける。
      → {pr: 右の空き, off: 名前の左の端の描く所の右の端からの離れ}。前は名前を描く所の中に置き、右の端の棒の値の札や棒に重なった（G2c-3c-2 の採点） */
  function refPad(base, right) {
    const off = right ? 58 : 4, wmax = Math.max(0, ...(F.refs || []).map((r) => refW(refText(r))));
    return { pr: wmax > 0 ? Math.max(base, off + wmax + 2) : base, off };
  }
  /** 区間 lo〜hi から、cuts（[始め, 終わり]。値の札の所: 前後 2px 広げる）を抜いた区間（GPUI の panel::ref_gaps） */
  function refGaps(lo, hi, cuts) {
    const cs = cuts.map(([a, b]) => [a - 2, b + 2]).filter(([a, b]) => b > lo && a < hi).sort((p, q) => p[0] - q[0]), out = [];
    let at = lo;
    for (const [a, b] of cs) { if (a > at) out.push([at, a]); at = Math.max(at, b); }
    if (at < hi) out.push([at, hi]);
    return out;
  }
  /** 区切った基準線（segs が 1 つなら line・2 つ以上か 0 なら path の小道〈破線の模様は区間ごとに頭から〉）。p(a, b) … 区間 → 小道の字 */
  const refStroke = (segs, line, p, c, tip) => {
    const attr = `stroke="${c}" stroke-width="1.6" stroke-dasharray="6 3" class="pv-ref"`;
    return segs.length === 1 ? `<line ${line(segs[0])} ${attr}>${tip}</line>` : `<path d="${segs.map(p).join("")}" fill="none" ${attr}>${tip}</path>`;
  };
  /** 基準線（書式の refs）: 横の線と名前。y … 値 → 縦の位置。描く範囲の外の線は描かない。
      o（時の縦棒）… {placed: 値の札の枠, tx: 名前の左の端}: 線は値の札を横切る所で切り（札の上下 1px の中を通る線だけ）、名前は描く所の右の外に、
      線の高さの順に前の名前より 13px 以上下に（GPUI の panel::ref_cut・ref_names と同じ）。o が無ければ名前は右の端の上 */
  function refLines(y, x0, x1, top, bottom, o) {
    const rs = (F.refs || []).map((r) => ({ r, yy: y(r.value) })).filter((q) => q.yy >= top - 0.5 && q.yy <= bottom + 0.5);
    let prev = -Infinity;
    if (o) [...rs].sort((a, b) => a.yy - b.yy).forEach((q) => { q.ty = Math.max(q.yy + 4, prev + 13); prev = q.ty; });
    return rs.map(({ r, yy, ty }) => {
      const c = r.color || ALERT, tip = `<title>${esc(r.label || "基準")} ${esc(fmt(r.value))}</title>`;
      const segs = o ? refGaps(x0, x1, o.placed.filter((b) => b.y0 - 1 <= yy && yy <= b.y1 + 1).map((b) => [b.x0, b.x1])) : [[x0, x1]];
      return refStroke(segs, ([a, b]) => `x1="${a}" x2="${b}" y1="${yy}" y2="${yy}"`, ([a, b]) => `M${a} ${yy}H${b}`, c, tip)
        + `<text x="${o ? o.tx : x1 - 2}" y="${o ? ty : yy - 4}"${o ? "" : ' text-anchor="end"'} class="pv-ax pv-ref-t" fill="${c}">${esc(refText(r))}</text>`;
    }).join("");
  }
  /** 横棒で基準線の名前のために上に空ける帯の高さ（名前の字 11〜13px と、その下の空き） */
  const REF_BAND = 14;
  /** 縦の基準線（横棒・ヒストグラム: 値が横に並ぶ形）。x … 値 → 横の位置。placed（横棒の右の値の札の枠）を渡せば、線は札を横切る所で切る
      （GPUI の panel::bar_ref_segs。前は線が値の字を横切った: G2c-3c-2 の採点） */
  function refLinesX(x, top, bottom, left, right, placed = []) {
    return (F.refs || []).map((r) => {
      const xx = x(r.value);
      if (!(xx >= left - 0.5 && xx <= right + 0.5)) return "";
      const c = r.color || ALERT, tip = `<title>${esc(r.label || "基準")} ${esc(fmt(r.value))}</title>`;
      const segs = refGaps(top, bottom, placed.filter((b) => b.x0 - 1 <= xx && xx <= b.x1 + 1).map((b) => [b.y0, b.y1]));
      return refStroke(segs, ([a, b]) => `x1="${xx}" x2="${xx}" y1="${a}" y2="${b}"`, ([a, b]) => `M${xx} ${a}V${b}`, c, tip)
        + `<text x="${xx + 3}" y="${top + 10}" class="pv-ax pv-ref-t" fill="${c}">${esc(refText(r))}</text>`;
    }).join("");
  }
  /** 横軸の字。書式で向きを決めていれば傾ける（決めていなければ、呼ぶ所の今までの描き方） */
  function xText(x, y, text, cls = "pv-ax") {
    const rot = F.xrot ? +F.xrot : 0;
    if (!rot) return `<text x="${x}" y="${y}" text-anchor="middle" class="${cls}">${esc(text)}</text>`;
    return `<text transform="translate(${x + 3},${y - 8}) rotate(-${rot})" text-anchor="end" class="${cls}">${esc(text)}</text>`;
  }
  /** 点の名前を、ほかの名前・点と重ならない物だけ描く（散布図・45度線・バブル）。items: [{x, y, text, r}] → <text> の並び */
  function freeLabels(items, W, H) {
    const boxes = items.map((it) => ({ x0: it.x - (it.r || 3), x1: it.x + (it.r || 3), y0: it.y - (it.r || 3), y1: it.y + (it.r || 3) })), out = [];
    items.forEach((it) => {
      const w = it.text.length * 11 + 2, b = { x0: it.x + (it.r || 3) + 2, x1: it.x + (it.r || 3) + 2 + w, y0: it.y - (it.r || 3) - 13, y1: it.y - (it.r || 3) + 1 };
      if (b.x1 > W || b.y0 < 0) return;
      if (boxes.some((o) => o !== b && b.x0 < o.x1 && o.x0 < b.x1 && b.y0 < o.y1 && o.y0 < b.y1)) return;
      boxes.push(b);
      out.push(`<text x="${b.x0}" y="${b.y1 - 2}" class="pv-vl">${esc(it.text)}</text>`);
    });
    return out.join("");
  }
  /** 系列ごとの書式（版 3.41.0。fmt.series: 名前 → {label: ""（パネルの数値に従う）・top・below・off, dash: true〈破線〉}） */
  const serFmt = (name) => (F.series && F.series[name]) || {};
  /** その系列に数値ラベルを付けるか（系列の書式で上・下を決めていれば、パネルの数値が「なし」でも付ける） */
  const labelWant = (name) => { const l = serFmt(name).label; return l === "off" ? false : l === "top" || l === "below" ? true : LBL.top; };
  /** 白の上の小さい字に使う色: 色相はそのまま、コントラスト（WCAG）が 4.5 以上になるまで濃くする（線の琥珀 #b5822a は 3.4 で読みにくかった） */
  function textInk(hex) {
    const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
    const lum = (k) => c.map((v) => { const x = Math.round(v * k) / 255; return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; }).reduce((s, x, i) => s + x * [0.2126, 0.7152, 0.0722][i], 0);
    let k = 1; while (1.05 / (lum(k) + 0.05) < 4.5) k -= 0.02;
    return "#" + c.map((v) => Math.round(v * k).toString(16).padStart(2, "0")).join("");
  }
  /** 数値ラベルを 1 つ置く: ほかのラベル（placed）と重なる・描く所（top〜bottom・左右）を出るなら置かない → <text> か "" */
  function labelAt(placed, cx, by, text, color, W, top = -Infinity, bottom = Infinity, plate = false, ink = "") {
    const w = String(text).length * 6.4 + 4, b = { x0: cx - w / 2, x1: cx + w / 2, y0: by - 11, y1: by + 2 };
    if (b.x0 < 0 || b.x1 > W || b.y0 < top || b.y1 > bottom + 2) return "";   // 底の線の下は軸の字の所（版 3.183.0: 前は 14px まで許し、軸の日付に重なった）
    if (placed.some((o) => b.x0 < o.x1 && o.x0 < b.x1 && b.y0 < o.y1 && o.y0 < b.y1)) return "";
    placed.push(b);
    // plate: 線を避けられないときは、字の下に白い札を敷く（線の切れ端が字に掛からない）
    return (plate ? `<rect x="${b.x0 - 1}" y="${b.y0 - 1}" width="${w + 2}" height="${b.y1 - b.y0 + 3}" rx="3" fill="#fff" opacity=".94"/>` : "")
      + `<text x="${cx}" y="${by}" text-anchor="middle"`
      + ` class="pv-vl${ink ? " pv-in" : color ? " pv-vt" : ""}"${ink ? ` style="stroke:${ink};stroke-width:4px;paint-order:stroke;stroke-linejoin:round"`
        : color ? ` style="--vt:${textInk(color)};--vn:${color}"` : ""}>${esc(text)}</text>`;
  }
  /** 横の字を傾けたときに下に足す余白（いちばん長い字から） */
  const tiltPad = (names) => { const rot = F.xrot ? +F.xrot : 0, len = Math.min(14, Math.max(2, ...names.map((t) => String(t).length))); return rot === 90 ? len * 8 : rot === 45 ? len * 5.5 : 0; };
  /** 0 から始まる目盛りの最大（4 等分した目盛りがきりの良い数: 1・2・4・6・8・10 × 10^k） */
  const niceMax = (v) => { if (v <= 0) return 1; const e = 10 ** Math.floor(Math.log10(v)); return [1, 2, 4, 6, 8, 10].map((k) => k * e).find((x) => x >= v); };
  /** 負の値がある図の目盛り: どの軸（ranges … {hi, lo}）も同じ高さに 0 が来るよう、4 等分のうち下から k 本目を 0 にする → 軸ごとの {hi, lo}。
      負が無ければ null（今までどおり 0 から）。左右の 0 がずれると、棒と線の正負を読み違える（版 3.183.0: 前は負の値を 0 に押さえて描いた） */
  function signedScale(ranges) {
    if (!ranges.some((r) => r.lo < 0)) return null;
    const nice = (v) => { if (!(v > 0)) return 1; const e = 10 ** Math.floor(Math.log10(v)); return [1, 2, 2.5, 5, 10].map((q) => q * e).find((x) => x >= v * (1 - 1e-9)); };
    let best = null;
    for (let k = 1; k <= 4; k++) {
      if (k === 4 && ranges.some((r) => r.hi > 0)) break;
      const steps = ranges.map((r) => nice(Math.max(k < 4 ? r.hi / (4 - k) : 0, -r.lo / k)));
      const waste = ranges.reduce((a, r, i) => a * (r.hi - r.lo > 0 ? (steps[i] * 4) / (r.hi - r.lo) : 1), 1);
      if (!best || waste < best.waste - 1e-9) best = { waste, out: steps.map((s) => ({ hi: s * (4 - k), lo: -s * k })) };
    }
    return best.out;
  }
  /** 0 から始めない目盛り（管理図・箱ひげ・散布図）: きりの良い刻みで lo〜hi を 4〜6 つに分ける */
  function niceRange(lo, hi) {
    if (!(hi > lo)) { const pad = Math.abs(hi) * 0.1 || 1; lo -= pad; hi += pad; }
    const raw = (hi - lo) / 4, e = 10 ** Math.floor(Math.log10(raw)), step = [1, 2, 2.5, 5, 10].map((k) => k * e).find((x) => x >= raw);
    const a = Math.floor(lo / step) * step, b = Math.ceil(hi / step) * step;
    const ticks = []; for (let t = a; t <= b + step / 2; t += step) ticks.push(Math.round(t / step) * step);
    return { lo: a, hi: b, ticks };
  }
  const legendItem = ([name, color, kind]) => (kind === "cap" ? `<b class="pv-legcap">${esc(name)}</b>`
    : `<span><i class="${/^line/.test(kind) ? `is-${kind.replace("-", " is-")}` : ""}" style="--c:${color}"></i>${esc(name)}</span>`);
  const legendHtml = (items) => `<span class="pv-legend">${items.map(legendItem).join("")}</span>`;
  /** 縦の目盛りの置き場（下の端からの割合）。字が重ならない数だけ（低いグラフは 3 つか 2 つ） */
  const axisFr = (h, whole) => wholeFr(whole, h >= 110 ? [4, 5, 3, 2, 1] : h >= 54 ? [2, 1] : [1]) || (h >= 110 ? [0, 0.25, 0.5, 0.75, 1] : h >= 54 ? [0, 0.5, 1] : [0, 1]);
  /** 整数だけの図（本数・件数）の目盛り: 上の端を割り切れる数で分ける（4 等分では 1.5 本・2.5 本になった。版 3.184.0・3.185.0）。割り切れなければ null */
  function wholeFr(whole, parts) {
    const k = whole > 0 ? parts.find((x) => whole % x === 0) : 0;
    return k ? Array.from({ length: k + 1 }, (_, i) => i / k) : null;
  }
  /** 値がどれも整数で 0 から始まる目盛りなら、その上の端（axisFr の whole）。ほかは 0 */
  const wholeTop = (vals, max, lo) => (!lo && vals.every((v) => v == null || Number.isInteger(v)) ? max : 0);
  /** 左（か右）の目盛りと横の補助線（0〜max を 4 等分） */
  function axisY(x0, y0, h, max, right, W, color = MUTED, fmtv = nf, lo = 0, grid = !right, whole = 0) {
    // 目盛りの字が重ならない数だけ（低いグラフ＝ダッシュボードの小さなパネルは 3 つか 2 つ）。lo … 縦軸の下の端（書式の ymin。既定 0）。
    // grid … 補助線を引くか（既定は左の目盛りだけ。左の目盛りが無いグラフは右の目盛りが引く）
    return axisFr(h, whole).map((f) => { const y = y0 + h * (1 - f); return `${!grid || F.grid === false ? "" : `<line x1="${x0}" x2="${W - 56}" y1="${y}" y2="${y}" class="pv-grid"/>`}<text x="${right ? W - 50 : x0 - 6}" y="${y + 4}" text-anchor="${right ? "start" : "end"}" fill="${color}" class="pv-ax">${esc(fmtv(lo + (max - lo) * f))}</text>`; }).join("");
  }
  /** 範囲の目盛り（niceRange）と補助線。y は値 → 縦の位置 */
  const axisRange = (r, x0, x1, y) => r.ticks.filter((t, i, a) => a.length < 3 || Math.abs(y(a[0]) - y(a[a.length - 1])) / (a.length - 1) >= 16 || i % 2 === 0).map((t) => `${F.grid === false ? "" : `<line x1="${x0}" x2="${x1}" y1="${y(t)}" y2="${y(t)}" class="pv-grid"/>`}<text x="${x0 - 6}" y="${y(t) + 4}" text-anchor="end" class="pv-ax">${esc(nf(t))}</text>`).join("");
  const svgOf = (W, H, g, label) => `<svg viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" role="img" aria-label="${esc(label)}">${g}</svg>`;
  /** 足し上げる値だけの形で描けないときの字（合わせたデータの計算〈率・差など。版 3.183.0〉は、値の種類の話でなく計算と言う） */
  const noSum = (x, name, text) => empty(x.role === "calc" ? `${name}は、計算（率・差など）の「${esc(x.name)}」を描けません。時系列・折れ線・縦棒などを選んでください。` : text);
  const empty = (text) => ({ svg: `<div class="pv-cempty">${text}</div>`, legend: "", side: "" });
  /** 余白（詰めた形は小さく）と、横の傾向の面の幅（詰めた形は 0） */
  const pad = (ctx, wide, tight) => (ctx.compact ? tight : wide);
  const sideW = (ctx) => (ctx.compact ? 0 : 250);
  /** 数値ラベルの間引き: 字の幅が 1 本ぶんの幅に入らなければ、何本おきかに（% は 2 字分の幅） */
  const thinOf = (vals, slot, text = nf) => Math.max(1, Math.ceil(Math.max(0, ...vals.map((v) => (v ? text(v).replace("%", "00").length * 6.2 + 4 : 0))) / Math.max(slot, 1)));
  const statsBox = (title, rows, note = "") => `<div class="pv-stats"><b>${esc(title)}</b><table>${rows.map(([k, v, cls]) => `<tr${cls ? ` class="${cls}"` : ""}><th>${esc(k)}</th><td>${esc(typeof v === "number" ? fmt(v) : v)}</td></tr>`).join("")}</table>${note ? `<small class="pv-cnote">${note}</small>` : ""}</div>`;

  /* ---- 答えの読み方 ---- */
  /** 答えが月で区切った形か（行の 1 段目が年月・2 段目が同じ列の日）→ 日の段の番号（1）か 0 */
  const isDay = (x) => !!x && ((x.column === "@workday" && !x.part) || (x.column !== "@workday" && !x.column.startsWith("@") && x.part === "date"));
  const dayAt = (d) => { const r = d.dims.rows; return r.length > 1 && r[0].part === "ym" && r[1].column === r[0].column && isDay(r[1]) ? 1 : 0; };
  const isTimeDim = (x) => !!x && (x.column === "@workday" || TIME_PARTS.has(x.part));
  const isTime = (d) => isTimeDim(d.dims.rows[dayAt(d)]);
  /** 値を 1 つだけ描く図か（1 つの値を描く形・行の 1 段目が日付でなく縦棒で描く時系列） */
  const oneValue = (kind, d) => !!(byKey.get(kind) || {}).one || (kind === "time" && !isTime(d));
  /** 月に分けられる時の段か（年月・年月日・作業日〈日・年月〉。長期推移の向く組み方） */
  const isMonthDim = (x) => !!x && (x.column === "@workday" ? x.part !== "year" : x.part === "ym" || x.part === "date");
  const dataRows = (m) => m.rows.filter((r) => r.type === "data" && r.path.length);
  const dataCols = (m, n = 12) => m.cols.filter((c) => c.type === "data" || c.type === "all").slice(0, n);
  const chartAt = (ctx) => Math.min(ctx.s.chartAt || 0, ctx.d.measures.length - 1);
  function tickText(k, part) {
    const xd = F.xdate || "";
    if (part === "date" && /^\d{4}-\d{2}-\d{2}$/.test(k)) {
      const m = +k.slice(5, 7), dd = +k.slice(8, 10), w = "日月火水木金土"[new Date(k + "T00:00:00").getDay()];
      return { mdw: `${m}/${dd}(${w})`, d: `${dd}`, dw: `${dd}(${w})`, ymd: `${k.slice(0, 4)}/${m}/${dd}`, w, ym: `${k.slice(2, 4)}/${k.slice(5, 7)}` }[xd] || `${m}/${dd}`;
    }
    if (part === "ym" && /^\d{4}-\d{2}$/.test(k)) return xd === "ymd" ? `${k.slice(0, 4)}/${k.slice(5, 7)}` : ["md", "mdw", "d", "dw", "w"].includes(xd) ? `${+k.slice(5, 7)}月` : `${k.slice(2, 4)}/${k.slice(5, 7)}`;
    return k;
  }
  /** 横の目盛り。時の段（日付・年月）は間も空けて並べる（無い日は値なし）。そうでなければ表の並びのまま（cat）。L は横に並べる段 */
  function axisOf(m, d, L) {
    const data = dataRows(m), x = d.dims.rows[L];
    if (!isTimeDim(x)) {
      const ticks = [...new Set(data.map((r) => r.path[L]))];
      const pos = new Map(ticks.map((k, i) => [k, i]));
      return { ticks, at: (k) => pos.get(k) ?? -1, part: "", cat: true };
    }
    const part = x.column === "@workday" ? ({ ym: "ym", year: "year" }[x.part] || "date") : x.part;
    const keys = [...new Set(data.map((r) => r.path[L]).filter(Boolean))].sort();
    if (!keys.length) return { ticks: [], at: () => -1, part };
    let ticks = keys;
    if (part === "date" && /^\d{4}-\d{2}-\d{2}$/.test(keys[0])) {
      const days = [], a = new Date(keys[0] + "T00:00:00"), b = new Date(keys[keys.length - 1] + "T00:00:00");
      if ((b - a) / 864e5 > 1999) { a.setTime(b.getTime()); a.setDate(a.getDate() - 1999); }      // 長ければ新しい方の 2000 日（打ち間違いの古い日付が 1 つあっても、いまの日付は残る。版 3.221.0）
      for (let t = new Date(a); t <= b; t.setDate(t.getDate() + 1)) days.push(`${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, "0")}-${String(t.getDate()).padStart(2, "0")}`);
      ticks = days;
    } else if (part === "ym" && /^\d{4}-\d{2}$/.test(keys[0])) {
      const out = []; let [y, mo] = keys[0].split("-").map(Number); const [y2, m2] = keys[keys.length - 1].split("-").map(Number);
      while ((y < y2 || (y === y2 && mo <= m2)) && out.length < 600) { out.push(`${y}-${String(mo).padStart(2, "0")}`); mo++; if (mo > 12) { mo = 1; y++; } }
      ticks = out;
    }
    const pos = new Map(ticks.map((k, i) => [k, i]));
    return { ticks, at: (k) => pos.get(k) ?? -1, part };
  }

  /* ================= 推移を見る ================= */
  /** 時系列・折れ線・面・積み上げ面（mode: time・line・area・stackarea）: 1 つ目の値＝棒（足し上げる値。折れ線・面の形では線と面）、
      2 つ目以降＝折れ線（右の目盛り）。列の段があれば 1 つ目の値を列ごとに（時系列・組み合わせの足し上げる値は積み上げの棒・積み上げ面は積んだ面＝高さがその日の合計）、
      2 つ目以降の値は列を合わせた全体の折れ線（右の目盛り。版 3.148.0: 前は列の段があると 2 つ目以降の値を捨てていた）。
      月で区切ったとき（日の段の上に年月の段）は、日を横に並べ、月の境目に線と月の名前。数値ラベルは 1 つ目の系列の上（入り切る本数だけ）。
      棒の中のラベル（書式 inside）は、積み上げの段ごとに入る高さなら。
      描く順: 置き場（trendLayout）→ 系列（trendSeries）→ 縦の目盛り（trendScale・trendAxes）→ 棒・面・線（trendMarks）
      → 横の目盛りと月の境目（trendTicks）→ 数値ラベル（trendLabels）。
      t はこの描きの置き場・系列・目盛りを持つ 1 つの物（部品はどれも t だけを受ける） */
  function trendChart(ctx, mode) {
    const L = dayAt(ctx.d), ax = axisOf(ctx.m, ctx.d, L);
    if (!ax.ticks.length) return empty("描く行がありません。");
    // 系列を先に決め（形・目盛りは書式でも替わる）、右の目盛りの系列があれば置き場で右を空ける
    // 合わせたデータの計算（role calc。版 3.183.0。不良率など）は元の数と桁が違うので右。計算だけを出すときは、1 つ目と単位が同じ計算を左に
    const m0 = ctx.d.measures[0], sameCalc = (x) => m0.role === "calc" && (m0.utext || "") === (x.utext || "");
    const oneAxis = (j) => { const x = ctx.d.measures[j]; return ctx.oneAxis && x.role !== "rate" && (x.role !== "calc" || sameCalc(x)); };
    const series = trendSeries({ ctx, m: ctx.m, d: ctx.d, ax, L, n: ax.ticks.length, oneAxis }, mode);
    const lay = (more) => {
      const t = trendLayout(ctx, L, ax, series.some((q) => q.axis === "right"), more, sidePct(ctx.d.measures, series, "left"));
      t.series = series; return Object.assign(t, trendScale(t));
    };
    let t = lay(0);
    t.layers = areaLayers(t);
    if (ctx.compact && areaNamed(ctx.m, ctx.d, ctx.H, F)) {      // 層の中に入らない名は右の端へ（その分だけ右を空ける。areaNamed）
      const wide = Math.max(...series.map((q) => nameW(q.name)));
      if (t.layers.some((a) => !a.at)) { t = lay(wide + 4); t.layers = areaLayers(t); t.wide = wide; }
    }
    const { m, d, s, n } = t;
    // 数値ラベルを先に置き（基準線はその枠の所で切る: refLines）、描く並びは今までどおり 横の目盛り・基準線 → 数値ラベル
    let g = trendAxes(t) + trendMarks(t);
    const labels = trendLabels(t);
    g += trendTicks(t, labels.placed) + labels.g + (t.wide ? outNames(t) : "");
    const legend = trendLegend(t)
      + `<small class="pv-cnote">${n} 刻み・${esc(ctx.dimName(d.dims.rows[L]))}${m.nr > L + 1 ? "（上の段の小計で描きます）" : ""}`
      + `${labels.thin > 1 ? `・数値は ${labels.thin} 本おき${s.month ? "" : "（月を選ぶと全部出ます）"}` : ""}</small>`;
    return { svg: svgOf(t.W, t.H, g, { time: "時系列のグラフ", line: "折れ線グラフ", area: "面グラフ", stackarea: "積み上げ面グラフ", combo: "組み合わせのグラフ" }[mode] || "グラフ"), legend,
      // 下の段（設備など）は図に出ないので、置いた効き目が分かるように言う（版 3.184.0）
      note: ctx.compact && m.nr > L + 1 ? `${d.dims.rows.slice(L + 1).map((x) => ctx.dimName(x).replace(/（.*$/, "")).join("・")}は合わせて描いています` : "" };
  }
  /** 凡例の順: データどうしの計算（不良率など。版 3.183.0）を先に（系列が多くて後ろが入りきらないときも、見たい数の名が残る） */
  const calcFirst = (d, series) => { const calc = (q) => (d.measures[q.j] || {}).role === "calc"; return [...series.filter(calc), ...series.filter((q) => !calc(q))]; };
  /** 線の点の形（0 丸・1 塗った四角・2 塗った三角）: 線が 5 本以上なら 4 本ごとに替える（11 台の線が、近い色だけで分かれていた。版 3.185.0） */
  const dotOf = (series, q) => Math.floor(series.filter((x) => x.kind === "line" || x.kind === "area").indexOf(q) / 4) % 3;
  /** 推移の凡例。積み上げ棒＋折れ線（版 3.148.0）は、左の目盛りの積み上げ棒の組を「1 つ目の値の名前（左）」の見出しの後ろに並べ、
      右の目盛りの線は「名前（右）」（採点: 品種ごとに「（左）」が付くと、棒の組と線の組の区切りが無く、どちらの軸かを読み取る手間が要った） */
  function trendLegend(t) {
    const { ctx, d, series } = t, two = series.some((q) => q.axis === "right");
    const side = (q) => (q.axis === "left" ? "（左）" : "（右）");
    // 点の形を分けた図（線が 5 本以上）は、丸の線の凡例にも丸を描く（版 3.185.0: 印の無い線だけが別の物に見えた）
    const round = series.some((o) => dotOf(series, o) > 0) ? "line-dot" : "line", mark = (q) => (q.kind === "line" ? [round, "line-sq", "line-tri"][dotOf(series, q)] : "bar");
    if (!(series.some((q) => q.extra) && series.some((q) => q.stackd))) return legendHtml(calcFirst(d, series).map((q) => [q.name + (two ? side(q) : ""), q.color, mark(q)]));
    return legendHtml([[`${ctx.measName(d.measures[0])}（左）`, "", "cap"], ...series.filter((q) => q.stackd).map((q) => [q.name, q.color, "bar"]),
      ...series.filter((q) => !q.stackd).map((q) => [q.name + side(q), q.color, mark(q)])]);
  }
  /** 推移の置き場: 余白（pl・pr・pt・pb）・描く所の幅と高さ（iw・ih）・横の位置 x(i)・棒の幅 bw・項目の軸の置き方 cat。
      hasRight … 右の目盛りの系列があるか（trendSeries の後で決める。書式で 1 つ目の系列を右へ移しても空ける） */
  function trendLayout(ctx, L, ax, hasRight, more = 0, pctL = false) {
    const { m, d, s, W, H } = ctx, n = ax.ticks.length, months = L === 1 && ax.part === "date";
    const lab = (k) => m.lab(L, k);
    const tickOf = (k) => (ax.cat ? lab(k) : tickText(k, ax.part));
    // 右の目盛りを描くときは、目盛りの字の分だけ右を空ける（詰めた形の 40px では字が棒に重なった: 2026-10-dashlink の採点）
    // 基準線があれば、その名前の分も右を空ける（refPad。cut … 足した空き: 右の目盛りの字と補助線の右の端はこの分だけ左へ）
    const base = (hasRight ? Math.max(56, pad(ctx, 60, 40)) : pad(ctx, 60, 16)) + more, { pr, off } = refPad(base, hasRight), cut = pr - base;
    const pl = pad(ctx, 60, pctL ? PCT_PL : 44), pt = months ? 30 : LBL.top ? 22 : 12, iw = W - pl - pr;
    const cat = ax.cat ? catAxis(ax.ticks.map(tickOf), iw, H, ctx) : null;      // 項目の軸は字の幅で置き方を決める（版 3.47.0）
    const pb = pad(ctx, 40, 26) + (cat ? cat.extra : tiltPad(ax.ticks.map(tickOf))), ih = H - pt - pb;
    const x = (i) => pl + iw * (i + 0.5) / Math.max(n, 1), bw = Math.max(2, Math.min(40, iw / Math.max(n, 1) * 0.7));
    return { hasRight, ctx, m, d, s, W, H, L, ax, n, months, lab, tickOf, pl, pr, cut, off, pt, iw, cat, pb, ih, x, bw };
  }
  /** 推移の系列 [{name, j, c, axis, kind, color, v}]（形 kind: bar・stack・line・area・sarea。軸 axis: left・right） */
  function trendSeries(t, mode) {
    const { ctx, m, d, ax, L, n, oneAxis } = t;
    const series = [], colsData = dataCols(m);
    const additive0 = ADDITIVE.has(d.measures[0].agg) && !d.measures[0].show;
    // 積み上げ棒＋折れ線（版 3.148.0。利用者の要望 2026-12-08: 品種別の重量の積み上げと、件数の折れ線）: 列の段があり値が 2 つ以上なら、
    // 1 つ目の値を列ごとに積み（時系列・組み合わせ）、2 つ目以降の値は列を合わせた（その行の全体の）折れ線を右の目盛りに重ねる
    const extra = m.nc > 0 && d.measures.length > 1;
    const stack = m.nc > 0 && additive0 && (mode === "time" || mode === "stackarea" || (mode === "combo" && extra));
    const kind0 = mode === "time" ? (stack ? "stack" : "bar") : mode === "stackarea" && stack ? "sarea" : mode === "area" || mode === "stackarea" ? "area" : "line";
    if (m.nc) {
      const colKind = stack ? (mode === "stackarea" ? "sarea" : "stack") : kind0 === "bar" ? "line" : kind0;
      colsData.forEach((c, k) => {
        const nm = m.colName(c);
        series.push({ name: nm, j: 0, c, axis: "left", kind: colKind, stackd: stack, color: cof(nm, CATF ? CATF(nm) : COLORS[(RANK(nm, k) + 1) % COLORS.length]) });
      });
      if (extra) d.measures.forEach((mm, j) => {
        if (!j) return;
        const nm = ctx.measName(mm);
        series.push({ name: nm, j, c: ALL, axis: oneAxis(j) ? "left" : "right", kind: "line", extra: true, color: cof(nm, LINE_INK[(j - 1) % LINE_INK.length]) });
      });
    }
    // ctx.oneAxis（別のデータを合わせた答え。目標と実績は同じ単位）: 達成率（%）のほかは左の同じ目盛り
    else d.measures.forEach((mm, j) => { const nm = ctx.measName(mm); series.push({ name: nm, j, c: ALL, axis: j === 0 || oneAxis(j) ? "left" : "right", kind: j === 0 ? (kind0 === "bar" && !ADDITIVE.has(mm.agg) ? "line" : kind0 === "sarea" ? "area" : kind0) : "line", color: cof(nm, COLORS[j % COLORS.length]) }); });
    // 組み合わせ（版 3.46.0。利用者の要望 2026-10-21 の 3: グラフ同士を汎用に組み合わせる）: 1 つ目の系列は棒・ほかは折れ線（既定）。
    // どの形でも、書式の「系列」で系列ごとに形（棒・線・面）と軸（左・右）を決められる（値・列の段・設備ごとの系列・別のデータ〈目標と実績〉のどれでも）
    const combo = mode === "combo";
    series.forEach((q, i) => {
      const f = serFmt(q.name), auto = combo && !q.stackd && !q.extra;      // 積んだ系列と全体の線は、形・目盛りを自動で決めない
      if (f.kind) q.kind = f.kind; else if (auto) q.kind = i === 0 ? "bar" : "line";
      if (f.axis) q.axis = f.axis; else if (auto && !oneAxis(q.j)) q.axis = "auto";
    });
    // 横に並べる段（日付など）ごとの値。その下にも段があれば、答えの中のその段の小計を使う
    // （版 3.184.0。前は小計の行を出さない組みで葉を足し上げ、平均や重なりを除くロット数が実際より大きく出た）
    const at = (r) => ax.at(r.path[L]);
    const pick = (ser) => {
      const v = new Array(n).fill(null);
      dataRows(m).forEach((r) => { const i = at(r); if (i >= 0 && v[i] == null) v[i] = m.value({ path: r.path.slice(0, L + 1) }, ser.c, ser.j); });
      return v;
    };
    // 時の段の足し上げる値（件数・ロット数・合計）は、無い日を 0 に（作業しなかった日＝0。線が途切れない）。平均などは無いまま
    // 別のデータと合わせたとき（版 3.183.0）は、そのデータの始まる前・終わった後を 0 にしない（無かったのか、まだ無いのか分からない）
    series.forEach((q) => {
      q.v = pick(q); if (ax.cat || !ADDITIVE.has(d.measures[q.j].agg) || d.measures[q.j].show) return;
      const has = (v) => v != null, lo = ctx.oneAxis ? q.v.findIndex(has) : 0, hi = ctx.oneAxis ? q.v.findLastIndex(has) : n - 1;
      q.v = q.v.map((v, i) => (i >= lo && i <= hi ? v ?? 0 : v));
    });
    // 組み合わせの軸の既定: 1 つ目の系列と桁が 3 倍より違う系列は右の目盛り（同じくらいなら左の目盛りで重ねて比べる）
    const peak = (q) => Math.max(0, ...q.v.filter((v) => v != null).map(Math.abs));
    series.forEach((q, i) => { if (q.axis !== "auto") return; const a = peak(series[0]), b = peak(q); q.axis = i === 0 || !a || !b || (b / a <= 3 && a / b <= 3) ? "left" : "right"; });
    if (SER) series.forEach((q) => SER.set(q.name, { kind: q.kind === "stack" ? "bar" : q.kind === "sarea" ? "area" : q.kind, axis: q.axis }));
    return series;
  }
  /** 推移の縦の目盛り: 積む系列 stacked と日ごとの積んだ高さ tops・棒の系列 barQ・左右の目盛りの上下（maxL・loL・maxR）・
      縦の位置 y(値, 系列)・底 base0 */
  function trendScale(t) {
    const { ax, series, pt, ih } = t;
    const stacked = series.filter((q) => q.kind === "stack" || q.kind === "sarea");
    const tops = stacked.length ? ax.ticks.map((_, i) => stacked.reduce((a, q) => a + (q.v[i] || 0), 0)) : [];
    const maxL = topOf(Math.max(0, ...tops, ...series.filter((q) => q.axis === "left" && !stacked.includes(q)).flatMap((q) => q.v.filter((v) => v != null))));
    const loL = lowOf(maxL);
    const maxR = niceMax(Math.max(0, ...series.filter((q) => q.axis === "right").flatMap((q) => q.v.filter((v) => v != null))));
    // 負の値（差 など）があれば、左右とも 0 を同じ高さにそろえて下へ延ばす（書式で縦軸の範囲を決めた左は、そのまま）
    const vals = (side) => [...(side === "left" ? tops : []), ...series.filter((q) => q.axis === side && !stacked.includes(q)).flatMap((q) => q.v.filter((v) => v != null))];
    const fixed = F.ymin != null || F.ymax != null, use = ["left", "right"].filter((s) => vals(s).length && !(fixed && s === "left"));
    const sg = signedScale(use.map((s) => ({ hi: Math.max(0, ...vals(s)), lo: Math.min(0, ...vals(s)) })));
    const L = (sg && sg[use.indexOf("left")]) || { hi: maxL, lo: loL }, R = (sg && sg[use.indexOf("right")]) || { hi: maxR, lo: 0 };
    const y = (v, q) => (q.axis === "left" ? pt + ih * (1 - Math.max(0, Math.min(1, (v - L.lo) / (L.hi - L.lo)))) : pt + ih * (1 - (R.lo ? (v - R.lo) / (R.hi - R.lo) : v / R.hi)));
    // zero(系列) … 棒と面の根元（0 の高さ。目盛りが 0 より上から始まるなら底）
    const base0 = pt + ih, zero = (q) => (sg ? y(0, q) : base0);
    return { stacked, tops, barQ: series.filter((q) => q.kind === "bar"), maxL: L.hi, loL: L.lo, maxR: R.hi, loR: R.lo, y, base0, zero, signed: !!sg };
  }
  /** 推移の縦の目盛り（左の目盛りの系列があれば左・右の目盛りの系列があれば右）。左に系列が無いときは左を描かず、
      補助線は右の目盛りに引く（前は系列の無い左に「0〜1」の目盛りを描いていた） */
  function trendAxes(t) {
    const { series, pl, pt, ih, maxL, loL, maxR, loR } = t, W = t.W - t.cut;
    const rq = series.find((q) => q.axis === "right"), left = !rq || series.some((q) => q.axis === "left");
    // 補助線は描く所の右の端まで（前は右の余白 56px で止まり、右の目盛りが無い図では右端の棒が線の外に出た）
    const vals = (side) => series.filter((q) => q.axis === side).flatMap((q) => q.v), wL = wholeTop(vals("left"), maxL, loL), wR = wholeTop(vals("right"), maxR, loR);
    // 負にならない値（ロット数 など）の側には、0 をそろえるために延ばした負の目盛りの字を出さない（「-20 本」と出た。版 3.185.0）
    const nfOf = (side) => { const pos = vals(side).every((v) => v == null || v >= 0); const f = pctNf(sidePct(t.d.measures, series, side)); return (v) => (pos && v < 0 ? "" : f(v)); };
    const nL = nfOf("left"), nR = nfOf("right");
    let g = left ? axisY(pl, pt, ih, maxL, false, t.W - t.pr + 56, series.some((q) => q.axis === "left" && q.kind === "bar") ? COLORS[0] : MUTED, nL, loL, true, wL) : "";
    if (rq) g += axisY(pl, pt, ih, maxR, true, W, rq.extra ? rq.color : COLORS[1], nR, loR, !left, wR);
    // 目盛りの字の枠（版 3.182.0）: 値の札の障りにする（前は右の端の日の札が右の目盛りの字に重なった）
    const box = (f, x, text, right) => { const w = String(text).length * 6.4, y = pt + ih * (1 - f); return { x0: right ? x : x - w, x1: right ? x + w : x, y0: y - 5, y1: y + 5, pt: true }; };
    t.tickBoxes = [...(left ? axisFr(ih, wL).map((f) => box(f, pl - 6, nL(loL + (maxL - loL) * f), false)) : []),
      ...(rq ? axisFr(ih, wR).map((f) => box(f, W - 50, nR(loR + (maxR - loR) * f), true)) : [])];
    return g;
  }
  /** 推移の棒・面・線: 積み上げの棒 → 積み上げ面 → 棒（2 つ以上は横に並べる）→ 面 → 線と点 */
  function trendMarks(t) {
    const { series, stacked, tops, barQ, ax, n, L, lab, x, y, bw, iw, zero } = t;
    let g = "";
    const inDone = (t.inDone = new Set());      // 1 つ目の棒の系列で、値を棒の中に書いた日（trendLabels は上に同じ数を重ねて書かない）
    if (stacked.length && stacked[0].kind === "stack") ax.ticks.forEach((k, i) => {
      let up = 0, down = 0;           // 正は 0 から上へ、負は 0 から下へ積む
      stacked.forEach((q) => {
        const v = q.v[i] || 0; if (!v) return;
        const base = v < 0 ? down + v : up;
        // 上に段が続けば 1px 空ける（似た色が続いても境が見える。版 3.182.0）
        const y1 = y(base + Math.abs(v), q), y0 = y(base, q), gap = y0 - y1 >= 3 && base + v < tops[i] ? 1 : 0;
        g += `<rect x="${x(i) - bw / 2}" y="${y1 + gap}" width="${bw}" height="${Math.max(0, y0 - y1 - gap)}" fill="${q.color}" opacity=".88"${L === 0 ? drA([k], q.c.path, q.j) : ""}><title>${esc(lab(k))}: ${esc(q.name)} ${esc(fmt(v))}（計 ${esc(fmt(tops[i]))}）</title></rect>`;
        if (LBL.inside && y0 - y1 >= 13 && bw >= lf(v, q.name).length * 6.2 + 2) g += `<text x="${x(i)}" y="${(y0 + y1) / 2 + 4}" text-anchor="middle" class="pv-vl pv-in">${esc(lf(v, q.name))}</text>`;
        if (v < 0) down += v; else up += v;
      });
    });
    if (stacked.length && stacked[0].kind === "sarea") {      // 積み上げ面: 下の系列から順に、前の高さの上に重ねる
      t.layers.forEach(({ q, lo, hi, at }) => {
        const top = hi.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(v, q).toFixed(1)}`).join("");
        const bot = lo.map((v, i) => `L${x(n - 1 - i).toFixed(1)},${y(lo[n - 1 - i], q).toFixed(1)}`).join("");
        g += `<path d="${top}${bot}Z" fill="${q.color}" opacity=".78"><title>${esc(q.name)}</title></path>`;
        if (LBL.inside) hi.forEach((v, i) => { const h = y(lo[i], q) - y(v, q), val = q.v[i] || 0; if (val && h >= 13 && iw / n >= lf(val, q.name).length * 6.2) g += `<text x="${x(i)}" y="${(y(v, q) + y(lo[i], q)) / 2 + 4}" text-anchor="middle" class="pv-vl pv-in">${esc(lf(val, q.name))}</text>`; });
        else if (at) g += `<text x="${at.cx}" y="${at.y}" text-anchor="middle" class="pv-vl pv-in">${esc(q.name)}</text>`;
      });
    }
    // 棒の系列が 2 つ以上（組み合わせで棒にした系列）は、横に並べる（重ねて隠さない）
    const nb = barQ.length, sw = nb > 1 ? bw / nb : bw;
    barQ.forEach((q, k) => { const off = -bw / 2 + k * sw; q.v.forEach((v, i) => {
      if (!v) return;
      const z = zero(q), h = Math.abs(z - y(v, q));      // 負の棒は 0 の線から下へ
      g += `<rect x="${x(i) + off}" y="${Math.min(z, y(v, q))}" width="${nb > 1 ? Math.max(1, sw - 1) : bw}" height="${h}" fill="${q.color}" opacity=".82"${L === 0 ? drA([ax.ticks[i]], q.c.path, q.j) : ""}><title>${esc(lab(ax.ticks[i]))}: ${esc(q.name)} ${esc(fmt(v))}</title></rect>`;
      if (LBL.inside && h >= 16 && sw >= lf(v, q.name).length * 6.2 + 2) {
        g += `<text x="${x(i) + off + sw / 2}" y="${y(v, q) + (v < 0 ? -5 : 13)}" text-anchor="middle" class="pv-vl pv-in">${esc(lf(v, q.name))}</text>`;
        if (q === series[0]) inDone.add(i);
      }
    }); });
    series.filter((q) => q.kind === "area").forEach((q) => {
      const pts = q.v.map((v, i) => (v == null ? null : [x(i), y(v, q)])).filter(Boolean);
      if (pts.length > 1) g += `<path d="M${pts[0][0].toFixed(1)},${zero(q)}${pts.map(([a, b]) => `L${a.toFixed(1)},${b.toFixed(1)}`).join("")}L${pts[pts.length - 1][0].toFixed(1)},${zero(q)}Z" fill="${q.color}" opacity="${series.length > 1 ? 0.22 : 0.3}"/>`;
    });
    series.filter((q) => q.kind === "line" || q.kind === "area").forEach((q) => {
      let path = "", pen = false;
      q.v.forEach((v, i) => { if (v == null) { pen = false; return; } path += `${pen ? "L" : "M"}${x(i).toFixed(1)},${y(v, q).toFixed(1)}`; pen = true; });
      // 積み上げ棒に重ねる全体の線（extra）は、白い縁取りを敷いて棒の色から離し、少し細くして主（棒）と従（線）の差を付ける
      if (q.extra && stacked.length) g += `<path d="${path}" fill="none" class="pv-halo"/>`;
      const over = q.extra && stacked.length > 0, sw = over ? 1.8 : 2.2, dash = serFmt(q.name).dash ? ' stroke-dasharray="6 4"' : "";
      g += `<path d="${path}" fill="none" stroke="${q.color}" stroke-width="${sw}"${over ? ' stroke-linejoin="round"' : ""}${dash}/>`;
      const r = q.kind === "area" ? 2.2 : over ? 3.4 : 2.8;
      if (n <= 120) q.v.forEach((v, i) => { if (v != null) g += dotMark(dotOf(series, q), x(i), y(v, q), r, q.color,
        `${L === 0 ? drA([ax.ticks[i]], q.c.path, q.j) : ""}><title>${esc(lab(ax.ticks[i]))}: ${esc(q.name)} ${esc(fmt(v))}</title>`); });
    });
    return g;
  }
  const nameW = (t) => [...t].reduce((a, c) => a + (c < "\u0100" ? 6.6 : 11.5), 0);        // 名の幅の見積もり（GPUI の name_w と同じ）
  /** 積み上げ面の層の名（版 3.185.0）: 名前の幅の中で層がいちばん厚い所に書く。字の高さ（11px）が入らない層は書かない（凡例の色で見る）。
      層を色だけで見分けていた（採点の指摘）。top・bot … i 日目の層の上と下の高さ。GPUI の trend::band_name と同じ */
  function bandName(name, n, x, top, bot) {
    const hw = nameW(name) / 2 + 2, dx = n > 1 ? x(1) - x(0) : 0;
    const on = (f, px) => { const p = Math.min(Math.max((px - x(0)) / dx, 0), n - 1), i = Math.min(Math.floor(p), n - 2); return f(i) + (f(i + 1) - f(i)) * (p - i); };
    let best = null;
    for (let k = 0; k <= 2 * (n - 1); k++) {        // 日と、日の間の真ん中を試す
      const cx = x(0) + k * dx / 2, ps = [cx - hw, cx + hw];
      if (!dx || ps[0] < x(0) || ps[1] > x(n - 1)) continue;
      for (let i = 0; i < n; i++) if (x(i) > ps[0] && x(i) < cx + hw) ps.push(x(i));
      const t = Math.max(...ps.map((p) => on(top, p))), b = Math.min(...ps.map((p) => on(bot, p)));
      if (b - t >= 11 && (!best || b - t > best.room + 0.01)) best = { room: b - t, cx, y: (t + b) / 2 + 4 };
    }
    return best;
  }
  /** 積み上げ面の層（下から）: 積んだ下と上 lo・hi と、層の中の名の置き場 at（入らない・中に値を書く図では null） */
  function areaLayers({ stacked, n, x, y }) {
    let acc = new Array(n).fill(0);
    return stacked.filter((q) => q.kind === "sarea").map((q) => {
      const lo = acc, hi = lo.map((a, i) => a + (q.v[i] || 0)); acc = hi;
      return { q, lo, hi, at: LBL.inside ? null : bandName(q.name, n, x, (i) => y(hi[i], q), (i) => y(lo[i], q)) };
    });
  }
  /** 積み上げ面のどの層にも名を付けられるか（版 3.185.0）: 層の中に入らない名は右の端に積む順で並べ、引き出し線でつなぐ（薄い層を凡例の色だけで
      見分けていた）。付けられれば凡例は同じことの繰り返しなので省く。H … 凡例を省いた図の高さ。GPUI の trend::area_named と同じ */
  function areaNamed(m, d, H, fm) {
    const cols = m.nc ? dataCols(m).map((c) => m.colName(c)) : [], m0 = d.measures[0], k = cols.length;
    if (k < 5 || d.measures.length > 1 || !ADDITIVE.has(m0.agg) || m0.show || fm.legend === "none" || (fm.refs || []).length) return false;
    if (!isTimeDim(d.dims.rows[dayAt(d)]) || cols.some((t) => nameW(t) > 90 || ((fm.series || {})[t] || {}).kind || ((fm.series || {})[t] || {}).axis)) return false;
    return (H - 12) / (k - 1) >= (cols.some((t) => /[^\x00-\xff]/.test(t)) ? 11.5 : 9.5);
  }
  /** 右の端の名: 最後の日の層の真ん中の高さに、重なる分は上下へ逃がして並べる（上から積む順） */
  function outNames({ ctx, layers, n, x, y, wide }) {
    const out = layers.filter((a) => !a.at).reverse(), step = Math.min(13, (ctx.H - 12) / Math.max(1, out.length - 1));
    const xe = x(n - 1), tx = ctx.W - 4 - wide, mid = out.map(({ q, lo, hi }) => (y(lo[n - 1], q) + y(hi[n - 1], q)) / 2), at = [];
    mid.forEach((v, i) => at.push(Math.max(v + 4, 9, i ? at[i - 1] + step : 0)));
    for (let i = at.length - 1, cap = ctx.H - 3; i >= 0; i--, cap -= step) at[i] = Math.min(at[i], cap);
    return out.map(({ q }, i) => `<path d="M${xe + 1},${mid[i]}H${xe + 12}L${tx - 4},${at[i] - 4}" fill="none" stroke="${q.color}" stroke-width="1.4"/>`).join("")
      + out.map(({ q }, i) => `<text x="${tx}" y="${at[i]}" class="pv-vl">${esc(q.name)}</text>`).join("");
  }
  /** 線の点 1 つ（形は dotOf の番号。rest … 明細の鍵と題） */
  function dotMark(form, cx, cy, r, color, rest) {
    if (form === 1) return `<rect x="${cx - r - 0.4}" y="${cy - r - 0.4}" width="${2 * r + 0.8}" height="${2 * r + 0.8}" fill="${color}"${rest}</rect>`;
    if (form === 2) return `<path d="M${cx},${cy - r - 1.6}L${cx + r + 1.4},${cy + r + 0.6}L${cx - r - 1.4},${cy + r + 0.6}Z" fill="${color}"${rest}</path>`;
    return `<circle cx="${cx}" cy="${cy}" r="${r}" fill="#fff" stroke="${color}" stroke-width="1.8"${rest}</circle>`;
  }
  /** 推移の横の目盛りの字・底の線・参照線と、月の境目（月で区切ったとき: 月が替わる所に縦の点線、月の真ん中の上に「2026年9月」） */
  function trendTicks(t, placed) {
    const { series, ax, n, months, cat, tickOf, x, y, iw, W, H, pl, pr, pt, pb, base0, signed, zero } = t;
    let g = "";
    const every = cat ? cat.every : Math.max(1, Math.ceil(n / Math.max(4, Math.floor(iw / (F.xrot && +F.xrot ? 18 : 70)))));
    // 傾けた札は棒の幅で切らない（ほかのグラフと同じく 150px まで。前は「9/2…」と欠けた）
    ax.ticks.forEach((k, i) => { if (i % every === 0) g += cat ? cat.text(i, x(i), H - pb + 16) : xText(x(i), H - pb + 16, fitW(tickOf(k), F.xrot && +F.xrot ? 150 : (iw / n) * every - 4)); });
    const leftQ = series.find((q) => q.axis === "left") || series[0], ay = signed ? zero(leftQ) : base0;
    g += `<line x1="${pl}" x2="${W - pr}" y1="${ay}" y2="${ay}" class="pv-axis"/>`;
    g += refLines((v) => y(v, leftQ), pl, W - pr, pt, base0, { placed, tx: W - pr + t.off });
    if (!months) return g;
    let from = 0;
    ax.ticks.forEach((k, i) => {
      if (!(i === n - 1 || ax.ticks[i + 1].slice(0, 7) !== k.slice(0, 7))) return;
      if (i < n - 1) { const xb = (x(i) + x(i + 1)) / 2; g += `<line x1="${xb}" x2="${xb}" y1="${pt - 18}" y2="${base0}" class="pv-msep"/>`; }
      const name = `${+k.slice(0, 4)}年${+k.slice(5, 7)}月`, half = name.length * 6;     // 月の名前は描く所（左右の目盛りの内側）に収める
      g += `<text x="${Math.min(W - pr - half, Math.max(pl + half, (x(from) + x(i)) / 2))}" y="${pt - 8}" text-anchor="middle" class="pv-mname">${esc(name)}</text>`;
      from = i + 1;
    });
    return g;
  }
  /** 推移の数値ラベル → {g, thin（何本おきに出したか）}: 1 つ目の系列（積み上げなら積んだ高さ）の上と、線・面のどの系列にも */
  function trendLabels(t) {
    const { series, stacked, tops, barQ, n, x, y, bw, iw, W, pt, base0, zero, signed } = t;
    let g = "", thin = 1;
    // 底と違う高さの 0 の線（負の値がある図）も障りにする
    const z0 = zero(stacked[0] || series[0]), line0 = signed ? [{ x0: x(0) - bw, x1: x(n - 1) + bw, y0: z0 - 1, y1: z0 + 1, pt: true }] : [];
    const placed = [...t.tickBoxes, ...line0];   // 描いた数値ラベルの枠（系列どうしで重ならない）と障り（縦の目盛りの字・線の点）
    // 線の点と脚（棒の札も線の札も避ける。版 3.182.0: 前は棒の上の札が線の脚を隠した）
    const allLines = series.filter((q) => q.kind === "line" || q.kind === "area");
    const segs = allLines.flatMap((q) => q.v.map((v, i) => (v != null && q.v[i + 1] != null ? [x(i), y(v, q), x(i + 1), y(q.v[i + 1], q)] : null)).filter(Boolean));
    // 線の脚は 2px おきに調べる（8 等分では、長い脚が字の枠をすり抜けた: 2026-10-combo の 2 回目の採点）
    const crosses = (b) => segs.some(([ax, ay, bx, by]) => { const k = Math.max(2, Math.ceil(Math.hypot(bx - ax, by - ay) / 2)); for (let s = 0; s <= k; s++) { const px = ax + (bx - ax) * s / k, py = ay + (by - ay) * s / k; if (px > b.x0 - 1 && px < b.x1 + 1 && py > b.y0 - 1 && py < b.y1 + 1) return true; } return false; });
    const lead = stacked.length ? { v: tops, y: (v) => y(v, stacked[0]), name: "" } : series[0] && series[0].kind === "bar" ? { v: series[0].v, y: (v) => y(v, series[0]), name: series[0].name } : null;
    // 札の幅の中で、積んだ高さがいちばん高い所（積み上げ面の谷に置くと、札の白い縁が両脇の斜面を欠いた。版 3.185.0）。棒はその日の高さ
    const roof = (i, hw) => {
      const at = (k) => lead.y(lead.v[k]);
      if (!stacked.length || stacked[0].kind !== "sarea") return at(i);
      const edge = (k) => (k < 0 || k >= n ? at(i) : at(i) + (at(k) - at(i)) * Math.min(1, (hw + 2) / Math.abs(x(k) - x(i))));
      return Math.min(at(i), edge(i - 1), edge(i + 1));
    };
    if (lead && labelWant(lead.name)) {
      thin = thinOf(lead.v, iw / Math.max(n, 1), (v) => lf(v, lead.name));
      // 線（2 つ目の値）の点がラベルの所を通るなら、ラベルは棒の中へ（入らなければ出さない。値は棒の title で見える）。
      // 目標の棒と実績の線を重ねたとき、線が数字を横切っていた（2026-10-dashlink の 2 回目の採点）
      lead.v.forEach((v, i) => {
        // 数値ラベルが両方: 棒の中に書けた日は上に同じ数を重ねない（入らない棒だけ上に。横棒と同じ。積み上げは上が合計で数が違うので両方）
        if (!v || i % thin || (!stacked.length && t.inDone.has(i))) return;
        if (v < 0) { g += labelAt(placed, x(i), lead.y(v) + 13, lf(v, lead.name), "", W); return; }       // 負の棒は、棒の先（下）に
        const lw = lf(v, lead.name).length * 3.2 + 2, ly = roof(i, lw) - 5;
        const hit = allLines.some((q) => q.v[i] != null && Math.abs(y(q.v[i], q) - (ly - 4)) < 13) || crosses({ x0: x(i) - lw, x1: x(i) + lw, y0: ly - 11, y1: ly + 2 });
        if (!hit) { g += labelAt(placed, x(i), ly, lf(v, lead.name), "", W); return; }
        // 棒の中の字には棒の色の縁（線の脚が字を横切っても、字の所だけ線が隠れる。3 回目の採点: 山の点で線の脚が字に掛かった）
        // 線の点と脚も避ける: 頭のすぐ下に線が通れば、線の下へずらす（40px まで。前は点の輪が札の下に隠れた）。置いた枠は線の札の障りにする
        if (stacked.length || z0 - lead.y(v) < 18 || bw < lf(v, lead.name).length * 6.2 + 2) return;
        const hw = Math.min(lf(v, lead.name).length * 3.2 + 2, bw / 2), dots = allLines.filter((q) => q.v[i] != null).map((q) => y(q.v[i], q));
        const clear = (b) => dots.every((dy) => dy + 4 <= b - 12 || dy - 4 >= b + 3) && !crosses({ x0: x(i) - hw, x1: x(i) + hw, y0: b - 11, y1: b + 2 });
        let by = lead.y(v) + 15; const end = Math.min(z0 - 3, by + 40);
        while (by <= end && !clear(by)) by += 2;
        if (by > end) return;
        placed.push({ x0: x(i) - hw, x1: x(i) + hw, y0: by - 11, y1: by + 2 });
        const edge = `stroke:${series[0].color};stroke-width:4px;paint-order:stroke;stroke-linejoin:round`;
        g += `<text x="${x(i)}" y="${by}" text-anchor="middle" class="pv-vl pv-in" style="${edge}">${esc(lf(v, lead.name))}</text>`;
      });
    }
    // 線・面の系列（版 3.41.0。利用者の要望: 折れ線で 1 つの系列にしかラベルが付かなかった）: どの系列にも付ける。
    // 置き場は系列ごとの書式（上・下）か、自動（その点で値がいちばん小さい系列は下・ほかは上）。ほかのラベルと重なれば反対側、それも重なれば出さない。
    // 系列が 2 つ以上なら、字を系列の色にする（どの線の数か分かる）
    const lineQ = series.filter((q) => (q.kind === "line" || q.kind === "area") && labelWant(q.name));
    // 点は障りにする（ラベルが点に被らない）・線の脚は避けられれば避ける（2026-10-dashslice の 1 回目の採点: 同じ日の近い値で字が重なり、線と被った）
    allLines.forEach((q) => q.v.forEach((v, i) => { if (v != null) placed.push({ x0: x(i) - 3.5, x1: x(i) + 3.5, y0: y(v, q) - 3.5, y1: y(v, q) + 3.5, pt: true }); }));
    // 棒も障り（線のラベルが棒の頭に被らない。同じ 2 回目の採点: 「2,864.6」が棒の上に被った）
    const bars = barQ.flatMap((q) => q.v.map((v, i) => (v ? { x0: x(i) - bw / 2, x1: x(i) + bw / 2, y0: Math.min(zero(q), y(v, q)), y1: Math.max(zero(q), y(v, q)) } : null)).filter(Boolean));
    // 札には 2px の白い縁がある: 棒の頭のすぐ上に置けば頭を欠き、棒の幅いっぱいに置けば棒が上下 2 つに見えた（版 3.184.0 の 3 回目の採点）
    const onBar = (b) => bars.some((o) => b.x0 < o.x1 && o.x0 < b.x1 && b.y0 < o.y1 && o.y0 < b.y1 + 2);
    const inBar = (b) => bars.some((o) => o.x0 <= b.x0 - 4 && b.x1 + 4 <= o.x1 && o.y0 <= b.y0 - 3 && b.y1 <= o.y1);
    const shown = new Map();         // 同じ日に同じ値の系列は、ラベルを 1 つにまとめる（字の色は墨）
    // 1 点の札を置く → 置けたか（同じ値の系列の札が済んでいれば置けたのと同じ）。turn … "peak"＝いちばん高い点・"clean"＝1 つも置けなかった系列の、
    // 線にも棒の端にも掛からない所・"last"＝最後の手（下に敷いてでも）
    const place = (q, v, i, turn) => {
      const pos = serFmt(q.name).label, tint = series.length > 1 ? q.color : "";
      const same = lineQ.filter((r) => r !== q && r.v[i] === v);
      if (same.length && shown.has(`${i}:${v}`)) return true;
      const cy = y(v, q), others = lineQ.filter((r) => r !== q && r.v[i] != null && r.v[i] !== v).map((r) => r.v[i]);
      const low = pos === "below" || (pos !== "top" && others.length > 0 && others.every((o) => v < o));
      // 置き場の候補: 上・下（自動は値の小さい系列が下）、次に点に掛けたまま左右へずらした所（書式で決めた側は点の右・左）。
      // 自動は、線の脚も棒も避けられる所 → 自分の棒の中で線を避けられる上・下（札の両脇に棒の色が残るときだけ。
      // 幅いっぱいだと縁取りが棒を横に切る）。無ければ出さない（値は点に指を置けば見える。版 3.182.0:
      // 前は札を線の上に敷き、線が点の手前で切れて見えた・横の候補が隣の日の棒に乗り、隣の日の値に見えた）
      const w = String(lf(v, q.name)).length * 6.4 + 4, side = w / 2 + 6;
      // 右の目盛りがあれば、字の右の端を描く所の中に収める（「3.2万%」が右の「4万%」に触れた。全角と % は 2 つ分。版 3.194.0）
      const text = String(lf(v, q.name)), wide = (text.length + (text.match(/[^\x20-\x7e]|%/g) || []).length) * 3.2 + 2, lim = t.hasRight ? t.pl + iw - wide : Infinity, x0 = Math.min(x(i), lim);
      const ud = (low ? [[0, 15], [0, -7]] : [[0, -7], [0, 15]]).map(([dx, dy]) => [x0 + dx, cy + dy]);
      const inner = (low ? [18, -10] : [-10, 18]).map((dy) => [x0, cy + dy]);       // 棒の中の札は色の縁の分だけ点から離す
      // 横へ逃がすのは、札が自分の点の上（下）に掛かったままの所まで（前は点の間へ出て、どの点の値か迷った。版 3.182.0）
      const near2 = w / 2 - 4, tries = [...ud, [x0, cy - 10], ...ud.flatMap(([, by]) => [near2 / 2, -near2 / 2, near2, -near2].map((dx) => [x0 + dx, by]))];
      const at = ([cx, by]) => ({ x0: cx - w / 2, x1: cx + w / 2, y0: by - 11, y1: by + 2 });
      // 自動は最初の日より左・最後の日より右へ逃がさない（左の端の日の札が左へ逃げ、目盛りの数に見えた）
      const clean = turn === "clean", auto = !clean && turn !== "last" && pos !== "top" && pos !== "below", inDays = ([cx]) => cx >= x(0) - 0.5 && cx <= x(n - 1) + 0.5;
      // 線が 5 本以上なら、すぐ下（40px まで）に別の線の点がある札を点の下に置かない（下の点の値に見えた。版 3.185.0）
      const under = lineQ.length >= 5 && allLines.some((r) => r.v[i] != null && y(r.v[i], r) > cy + 0.5 && y(r.v[i], r) < cy + 40);
      const free = (p) => p[0] <= lim + 0.5 && !crosses(at(p)) && (!clean || !onBar(at(p)) || inBar(at(p))) && (!auto || (inDays(p) && !(under && p[1] > cy)));
      // 系列の書式で上・下を決めていれば、その側で線の脚を避けられる所（真上か真下 → その側の右・左）→ 反対の側で避けられる所 → その側に札を敷いて
      // （前は脚の上に札を敷くだけで、下にした山の値が下りの 2 本の線の間に入った: G2c-3c-2 の採点。鋭い山は下の側の横も脚に掛かる。
      // GPUI の panel::line_labels と同じ）
      const sides = (dy) => [[side, dy], [-side, dy]].map(([dx, d]) => [x0 + dx, cy + d]);
      const near = [ud[0], ...sides(low ? 13 : -5)], far = [ud[1], ...sides(low ? -5 : 13)];
      const order = !auto ? [...[...near, ...far].filter(free).map((p) => [p, false]), ...(clean ? [] : ud.map((p) => [p, !free(p)]))]
        : [...tries.filter((p) => free(p) && !onBar(at(p))), ...inner.filter((p) => free(p) && inBar(at(p)))].map((p) => [p, false]);
      const put = (p, plate) => labelAt(placed, p[0], p[1], lf(v, q.name), same.length ? "" : tint, W,
        Math.max(0, pt - 18.01), base0 - 3, plate, !plate && inBar(at(p)) ? textInk(q.color) : "");     // 上の端の値の札も入る・底の線に掛けない
      // いちばん高い点が棒の中にあって置けないときは、その棒の値の札の上へ（低い点だけに値が付き、最大が読めなかった。版 3.185.0）
      // ほかの線の点がその上にある日は飛ばさない（合計の 114 が積の点の上に乗り、積の値に見えた。版 3.194.0）
      if (turn === "peak" && auto && !allLines.some((r) => r !== q && r.v[i] != null && y(r.v[i], r) < cy)
        && bars.some((o) => o.x0 < x(i) && x(i) < o.x1 && o.y0 <= cy && cy <= o.y1)) {
        const over = [...placed, ...bars].filter((o) => o.x0 < x(i) + w / 2 && o.x1 > x(i) - w / 2).map((o) => o.y0), p = [x0, Math.min(...over) - 5];
        if (free(p)) order.push([p, false]);
      }
      let txt = "";
      for (const [p, plate] of order) { txt = put(p, plate); if (txt) break; }
      if (txt) { g += txt; if (same.length) shown.set(`${i}:${v}`, true); }
      return !!txt;
    };
    // どの系列も、いちばん高い点の札を先に置く（間引きと早い者勝ちで、低い点に札が付き山に付かなかった。版 3.185.0）
    const peak = new Map(lineQ.map((q) => [q, q.v.reduce((a, v, i) => (v != null && (a < 0 || v > q.v[a]) ? i : a), -1)]).filter(([, i]) => i >= 0));
    const done = new Set([...peak].sort((a, b) => b[0].v[b[1]] - a[0].v[a[1]]).filter(([q, i]) => place(q, q.v[i], i, "peak")).map(([q]) => q));
    lineQ.forEach((q) => {
      const th = thinOf(q.v, iw / Math.max(n, 1), (v) => lf(v, q.name));
      thin = Math.max(thin, th);
      const pts = q.v.map((v, i) => [v, i]).filter(([v, i]) => v != null && i % th === 0 && i !== peak.get(q));
      // 自動で 1 つも置けない系列（棒が細かく並ぶ図）は、大きい値から順に、札を敷いてでも 1 つは出す（数値を付けたのに何も出ないと、消えたと見える）
      const some = pts.map(([v, i]) => place(q, v, i)).some(Boolean) || done.has(q);
      // 線が 5 本以上なら出さない（点が混んだ所の横に出た数が、隣の点の値に見えた。版 3.185.0）
      if (some || lineQ.length >= 5) return;
      const tops = q.v.map((v, i) => [v, i]).filter(([v]) => v != null).sort((a, b) => b[0] - a[0]);
      ["clean", "last"].some((turn) => tops.some(([v, i]) => place(q, v, i, turn)));
    });
    return { g, thin, placed: placed.filter((o) => !o.pt) };
  }
  /** 管理図（I 管理図・個々の値）: 行の葉を並びのまま点にし、中心線＝平均、管理限界＝平均 ± 3σ（σ＝隣どうしの差〈移動範囲〉の平均 ÷ 1.128）。
      限界の外の点は赤、中心線の同じ側に 9 点以上続く所（連）は橙（JIS Z 9020-2 の判定ルール 1・2） */
  /** 管理図の仲間の行の葉: 日付やロット番号の無い（空欄）は、並びの中の場所が無いので点にしない（1 点だけ大きく外れ、限界を広げた。版 3.221.0） */
  const placedRows = (m) => dataRows(m).filter((r) => !r.path.includes(""));
  /** 点の印（色のほかに形でも分ける。版 3.221.0）: ふつうは丸・限界の外は ◆・同じ側に続く所は ■。more … 属性、tip … 説明の字 */
  function flagDot(x, y, kind, r, c, more, tip) {
    const k = r * 1.35, at = `stroke="${c}" stroke-width="${r > 3 ? 1.8 : 1.6}"${more}><title>${tip}</title>`;
    if (kind === "out") return `<path d="M${x},${y - k}L${x + k},${y}L${x},${y + k}L${x - k},${y}Z" fill="${c}" ${at}</path>`;
    if (kind === "run") return `<rect x="${x - r * 0.8}" y="${y - r * 0.8}" width="${r * 1.6}" height="${r * 1.6}" fill="${c}" ${at}</rect>`;
    return `<circle cx="${x}" cy="${y}" r="${r}" fill="#fff" ${at}</circle>`;
  }
  const NO_PLACE = "（空欄）は除いています", NO_SPREAD = "散らばりが 0 なので管理限界は引いていません", OUT_IS = "◆＝管理限界の外", BEYOND = "軸の範囲の外は描いていません";
  const cutRows = (d) => ((d.truncated || {}).rows ? `${fmt(d.truncated.rows)} 種類のうち${isTimeDim(d.dims.rows[0]) ? "古い方の" : "先頭の"}分` : "");
  /** 列の種類が多くて切れた答えのとき（並びの先頭の列だけなので、日付なら古い方だけになる。版 3.221.0） */
  const cutCols = (m, d, many) => {
    if (!(d.truncated || {}).cols) return "";
    const old = isTimeDim(d.dims.cols[0]), from = old ? "古い方の" : "先頭の";
    return many ? `列は${from}分だけ` : `列は${from} ${fmt(m.cols.filter((c) => c.type === "data").length)} / ${fmt(d.truncated.cols)} 種類だけ`;
  };
  /** 中心線と管理限界: 散らばりが 0 なら限界は引かない（全部の点が外れに見えた）・0 より小さい値の無い数では、0 未満の下の限界を引かない（版 3.221.0） */
  /** 限界・中心線と比べるときの、足し算の揺れの分（同じ値だけの並びでも、平均はわずかにずれる。版 3.221.0） */
  const slackOf = (cl) => 1e-9 * Math.max(1, Math.abs(cl));
  function limitsOf(spread, cl, ucl, lcl, vs) {
    const eps = slackOf(cl), on = spread > eps, low = on && (lcl > 1e-9 || vs.some((v) => v < 0)), hi = on ? ucl : cl;
    return { on, low, cl, ucl, lcl, out: (v) => on && (v > ucl + eps || (low && v < lcl - eps)), reach: [Math.min(...vs, low ? lcl : Infinity), Math.max(...vs, hi)],
      rows: [["UCL", ucl, "pv-lim", on], ["CL", cl, "pv-cl", true], ["LCL", lcl, "pv-lim", low]].filter((x) => x[3]) };
  }
  /** 限界の線と、右の端の名（近い名は下へ逃がす） */
  function limitLines(lim, y, x0, x1, r) {
    let at = -Infinity;
    return lim.rows.filter(([, v]) => v >= r.lo - 1e-9 && v <= r.hi + 1e-9).map(([k, v, cls]) => { at = Math.max(at + 12, y(v) + 4);
      return `<line x1="${x0}" x2="${x1}" y1="${y(v)}" y2="${y(v)}" class="${cls}"><title>${k}: ${esc(fmt(v))}</title></line><text x="${x1 + 4}" y="${at}" class="pv-ax ${cls}-t">${k} ${esc(nf(v))}</text>`; }).join("");
  }
  /** 折れ線（軸の範囲の外の点で切る） */
  const lineIn = (vs, x, y, r) => { let up = false;
    return vs.map((v, i) => { if (v < r.lo - 1e-9 || v > r.hi + 1e-9) { up = false; return ""; } const c = `${up ? "L" : "M"}${x(i).toFixed(1)},${y(v).toFixed(1)}`; up = true; return c; }).join(""); };
  function controlChart(ctx) {
    const { m, d, W, H } = ctx, j = chartAt(ctx);
    const pts = placedRows(m).map((r) => ({ r, v: m.value(r, ALL, j) })).filter((p) => p.v != null);
    if (pts.length < 3) return empty("管理図は、点（行の葉）が 3 つ以上あるときに描けます。行に日付・作業日・ロット番号などの順の段を入れてください。");
    const vs = pts.map((p) => p.v), n = vs.length, mean = vs.reduce((a, b) => a + b, 0) / n;
    const mr = vs.slice(1).reduce((a, v, i) => a + Math.abs(v - vs[i]), 0) / (n - 1), sigma = mr / 1.128;
    const lim = limitsOf(sigma, mean, mean + 3 * sigma, mean - 3 * sigma, vs);
    // 判定: 限界の外（ルール 1）・中心線の同じ側に 9 点以上（ルール 2）
    const out = vs.map(lim.out), run = new Array(n).fill(false), sideOf = (v) => (Math.abs(v - mean) > slackOf(mean) ? Math.sign(v - mean) : 0);
    for (let i = 0, k = 0; i < n; i = k) {
      const side = sideOf(vs[i]); k = i + 1;
      while (k < n && side !== 0 && sideOf(vs[k]) === side) k++;
      if (side !== 0 && k - i >= 9) for (let t = i; t < k; t++) run[t] = true;
    }
    // 右の余白は、管理限界の字（UCL 93.83 など）の幅まで（桁の多い値で右の端が切れない）
    const limW = Math.max(...lim.rows.map(([k, v]) => textW(`${k} ${nf(v)}`, AXPX()))) + 8;
    const sw = sideW(ctx), w = W - sw, pl = pad(ctx, 60, 44), pr = Math.max(pad(ctx, 64, 56), limW), pt = 14;
    const pb = pad(ctx, 40, 26) + tiltPad(pts.map((p) => tickLabel(m, d, p.r))), iw = w - pl - pr, ih = H - pt - pb;
    const r = rangeFix(spanOf(ctx, ...lim.reach)), hid = (v) => v < r.lo - 1e-9 || v > r.hi + 1e-9;
    const y = (v) => pt + ih * (1 - (v - r.lo) / (r.hi - r.lo)), x = (i) => pl + iw * (i + 0.5) / n;
    let g = axisRange(r, pl, w - pr, y) + refLines(y, pl, w - pr, pt, pt + ih) + limitLines(lim, y, pl, w - pr, r);
    g += `<path d="${lineIn(vs, x, y, r)}" fill="none" stroke="${COLORS[2]}" stroke-width="1.8"/>`;
    vs.forEach((v, i) => { if (hid(v)) return; const c = out[i] ? ALERT : run[i] ? WARN : COLORS[2];
      g += flagDot(x(i), y(v), out[i] ? "out" : run[i] ? "run" : "", out[i] || run[i] ? 4.2 : 3, c, drA(pts[i].r.path, [], j),
      `${esc(m.rowName(pts[i].r))}: ${esc(fmt(v))}${out[i] ? "（管理限界の外）" : run[i] ? "（中心線の同じ側に 9 点以上）" : ""}`); });
    if (LBL.top) { const thin = thinOf(vs, iw / n); vs.forEach((v, i) => { if (i % thin === 0 && !hid(v))
      g += `<text x="${x(i)}" y="${y(v) - 7}" text-anchor="middle" class="pv-vl">${esc(lf(v))}</text>`; }); }
    const every = Math.max(1, Math.ceil(n / Math.max(4, Math.floor(iw / (F.xrot && +F.xrot ? 18 : 80)))));
    pts.forEach((p, i) => { if (i % every === 0) g += xText(x(i), H - pb + 16, F.xrot && +F.xrot ? fitW(tickLabel(m, d, p.r), 150) : fitW(tickLabel(m, d, p.r), (iw / n) * every - 4)); });
    g += `<line x1="${pl}" x2="${w - pr}" y1="${pt + ih}" y2="${pt + ih}" class="pv-axis"/>`;
    const nOut = out.filter(Boolean).length, nRun = run.filter(Boolean).length;
    const side = statsBox(`${ctx.measName(d.measures[j])} の管理図`, [["点の数", n], ["中心線（平均）", mean], ["UCL（＋3σ）", lim.on ? lim.ucl : "—"], ["LCL（−3σ）", lim.low ? lim.lcl : "—"], ["σ（移動範囲から）", sigma],
      ["管理限界の外", `${nOut} 点`, nOut ? "is-alert" : ""], ["同じ側に 9 点以上", `${nRun} 点`, nRun ? "is-warn" : ""]],
    "I 管理図: σ＝隣どうしの差の平均 ÷ 1.128。◆＝限界の外、■＝中心線の同じ側に 9 点以上続く所");
    const many = (k) => (ctx.many ? "" : `（${k} 点）`), blank = dataRows(m).length > placedRows(m).length ? NO_PLACE : "";
    const note = joinNote([vs.some(hid) ? BEYOND : "", nOut ? OUT_IS + many(nOut) : "", nRun ? `■＝中心線の同じ側に 9 点以上${many(nRun)}` : "", !nOut && !ctx.many && lim.on ? "管理限界の外の点はありません" : "",
      blank, cutRows(d), lim.on && !lim.low ? "下の限界は 0 未満なので描いていません" : "", lim.on ? "管理限界＝平均±3σ（σは隣どうしの差から）" : NO_SPREAD]);
    return { svg: svgOf(w, H, g, "管理図"), legend: legendHtml([[ctx.measName(d.measures[j]), COLORS[2], "line"], ["管理限界（±3σ）", ALERT, "line"]]), side, reach: lim.reach, note: ctx.compact ? note : "" };
  }
  /** 行の葉の横の字（時の段なら短く 6/4、そうでなければ行の名前） */
  const tickLabel = (m, d, r) => { const L = r.path.length - 1, x = d.dims.rows[L]; return x && isTimeDim(x) ? tickText(r.path[L], x.column === "@workday" ? ({ ym: "ym", year: "year" }[x.part] || "date") : x.part) : m.rowName(r); };

  /* ================= 比べる ================= */
  /** 行の葉の名前（時の段なら書式の日付の形。そうでなければ行の名前） */
  const isDayLeaf = (d, r) => !!d.dims.rows[r.path.length - 1] && isTimeDim(d.dims.rows[r.path.length - 1]);
  const upName = (m, r) => m.rowName({ path: r.path.slice(0, -1) });
  /** 棒の名前: いちばん下の段が時の段なら短い日付。上の段（設備など）があれば頭に付ける（版 3.184.0。前は 9/20 だけが設備の数だけ並び、どの設備か分からなかった） */
  const catName = (m, d, r) => (!isDayLeaf(d, r) ? m.rowName(r) : r.path.length > 1 ? `${upName(m, r)} ${tickLabel(m, d, r)}` : tickLabel(m, d, r));
  /** 縦棒の上の段の帯 [{from, to, name}]: 行が「設備など → 日付」で、上の段が 1 続きずつ並ぶとき（並べ替えでばらけた・日付だけなら null） */
  const upBands = (m, d, data) => {
    if (!data.length || data[0].path.length < 2 || !isDayLeaf(d, data[0])) return null;
    const out = [];
    data.forEach((r, i) => { const name = upName(m, r), b = out[out.length - 1]; if (b && b.name === name) b.to = i; else out.push({ from: i, to: i, name }); });
    return new Set(out.map((b) => b.name)).size === out.length ? out : null;
  };
  /** 上の段の帯がある縦棒の日付: 帯ごとに数え始めて every おきに書く（前は通しで間引き、設備ごとに出る日が違った）→ 書く番号の Set */
  const bandTicks = (n, every, bands) => {
    const out = new Set();
    let last = -Infinity;
    (bands || [{ from: 0, to: n - 1 }]).forEach((b, q, all) => {
      for (let i = b.from; i <= b.to; i += every) if (i - last >= every && (i === b.from || q === all.length - 1 || b.to + 1 - i >= every)) { out.add(i); last = i; }
    });
    return out;
  };
  /** 棒の上の値を書く棒 → 番号の Set。大きい値から順に置き、先に置いた札・隣の棒・設備の境の線（seps）に掛かる札は書かない・境の線に近い札は 3px まで離す・札の間は 4px 空ける（2 と 2 が 22 に読めない）→ 棒の番号 → 字の真ん中の x
      （版 3.184.0。前は何本おきかで間引き、いちばん高い棒に値が無いことがあった・札が隣の高い棒を欠いた）。1 つも置けなければ最大の棒に書く。
      （自分の棒の幅に入る字は、隣の高い棒に接していても書く）
      cands … [{id, v, bw, x（棒の真ん中）, y（字の下の線）, len（字数）}]・bodies … [{id, x0, x1, y0, y1}] */
  const barLabels = (cands, bodies, seps) => {
    const out = new Map(), placed = [];
    const list = cands.slice().sort((a, b) => Math.abs(b.v) - Math.abs(a.v) || a.id - b.id);
    list.forEach((c0) => {
      const w = c0.len * 3.2, sep = seps.find((x) => Math.abs(x - c0.x) < w + 2), c = { ...c0, x: sep == null ? c0.x : sep + (c0.x < sep ? -1 : 1) * (w + 2) };
      const y0 = c.y - 9, y1 = c.y + 1, hit = (b, pad) => b.x0 < c.x + w + pad && b.x1 > c.x - w - pad && b.y0 < y1 && b.y1 > y0;
      if (placed.some((b) => hit(b, 4)) || bodies.some((b) => b.id !== c.id && hit(b, w * 2 <= c.bw ? 0 : 2)) || Math.abs(c.x - c0.x) > 3) return;
      placed.push({ x0: c.x - w, x1: c.x + w, y0: y0 + 2, y1: y1 - 2 });      // 数字の高さは 8px。段違いの札は横に接しても読める
      out.set(c.id, c.x);
    });
    if (!out.size && list.length) out.set(list[0].id, list[0].x);
    return out;
  };
  /** 横棒の右の値の札を選ぶ（列で分けた棒だけ。1 つの系列は全部書く）: 大きい値から順に、先に置いた札・隣の棒に掛からない札だけ（数字の高さは 8px） */
  const sideLabels = (cands, bodies) => {
    const out = [], hit = (b, c, pad) => b.x0 < c.x1 + pad && b.x1 > c.x0 - pad && b.y0 < c.y + (c.up - 8) / 1.5 && b.y1 > c.y - c.up;      // up … 字の高さ（数字と英字は 8・仮名と漢字は 11 と、下へ 2）
    cands.slice().sort((a, b) => Math.abs(b.v) - Math.abs(a.v) || a.id - b.id).forEach((c) => {
      if (!out.some((o) => hit({ x0: o.x0, x1: o.x1, y0: o.y - o.up, y1: o.y + (o.up - 8) / 1.5 }, c, 2)) && !bodies.some((b) => b.id !== c.id && b.x1 > b.x0 && hit(b, c, 1))) out.push(c);
    });
    return out.sort((a, b) => a.id - b.id);
  };
  /** 横棒を列で分けた図で、どの棒の札にも名を書けるか（書ければ凡例は同じことの繰り返しなので省き、その高さを棒に回す。版 3.185.0）。
      labels … 数値ラベルの置き方・H … 凡例を省いた図の高さ・fm … 書式。棒が、隣の棒に掛からず札を置ける太さ（数字と英字は 9px・仮名と漢字は 14.5px: sideLabels）のとき。GPUI の all_named と同じ */
  function barsNamed(m, H, labels, fm) {
    const names = m.nc ? dataCols(m).map((c) => m.colName(c)) : [], n = Math.min(80, dataRows(m).length), k = names.length;
    if (k < 5 || !n || labels !== "top" || names.some((t) => nameW(t) > 90 || ((fm.series || {})[t] || {}).label === "off")) return false;
    const bh = (H - 8 - ((fm.refs || []).length ? REF_BAND : 0)) / n * (n < 2 ? 0.96 : 0.94) / k;
    return bh >= (names.some((t) => /[^\x00-\xff]/.test(t)) ? 14.5 : 9);
  }
  /** 縦棒・横棒・ロリポップ（dir: column・bar・lollipop）: 行の葉ごとに、列の葉（1 つ目の値）か値（グラフにする値を選ぶ）の棒（ロリポップは線と点） */
  function barChart(ctx, dir, wanted) {
    const { m, d, W, H } = ctx, data = dataRows(m).slice(0, 80), colsData = dataCols(m), j = chartAt(ctx);
    const series = m.nc ? colsData.map((c, k) => { const nm = m.colName(c); return { name: nm, c, j, color: cof(nm, CATF ? CATF(nm) : COLORS[(RANK(nm, k) + OFF) % COLORS.length]) }; })
      : [{ name: ctx.measName(d.measures[j]), c: ALL, j, color: cof(ctx.measName(d.measures[j]), COLORS[j % COLORS.length]) }];
    const vals = data.map((r) => series.map((q) => m.value(r, q.c, q.j) || 0));
    const span = [0, ...(m.whole ? m.whole.flatMap((r) => series.map((q) => m.value(r, q.c, q.j) || 0)) : vals.flat())];      // 目盛りの範囲を決める値
    // 負の値（差 など）があれば、0 の線から下（横棒は左）へ描く（書式で範囲を決めていれば、そのまま）
    const sg = F.ymin == null && F.ymax == null ? signedScale([{ hi: Math.max(...span), lo: Math.min(...span) }]) : null;
    const max = sg ? sg[0].hi : topOf(Math.max(...span)), lo = sg ? sg[0].lo : lowOf(max);
    const fill = (r, q) => cof(m.rowName(r), ctx.rowColor && series.length === 1 ? ctx.rowColor(m.rowName(r)) : q.color);
    const frac = (v) => Math.max(0, Math.min(1, (v - lo) / (max - lo))), z = sg ? frac(0) : 0;
    const names = data.map((r) => catName(m, d, r));
    let g = "";
    if (dir !== "bar") {
      // 名前の置き方は字の幅で決める（1 段 → 2 段 → 斜め。書式で向きを決めていれば、その向き。版 3.47.0）
      const bands = upBands(m, d, data), pl = pad(ctx, 60, LPCT ? PCT_PL : 44), pr = pad(ctx, 20, 10), pt = (LBL.top ? 22 : 12) + (bands ? 18 : 0), iw = W - pl - pr;
      const xs = bands ? data.map((r) => tickLabel(m, d, r)) : names;
      let cat = catAxis(xs, iw, H, ctx);
      // 帯のある図は、もう少し立てれば全部の日付が入るなら 60° に（9 月だけが並び 10 月が出ない、をなくす）
      if (bands && cat.every > 1) { const c2 = catAxis(xs, iw, H, ctx, 1, 60); if (c2.every === 1) cat = c2; }
      const pb = pad(ctx, 56, 30) + cat.extra, ih = H - pt - pb, gw = iw / Math.max(data.length, 1), bw = Math.max(2, Math.min(36, gw * 0.8 / series.length));
      g += axisY(pl, pt, ih, max, false, W - pr + 56, MUTED, pctNf(LPCT), lo, true, wholeTop(span, max, lo));
      const ticks = bandTicks(data.length, cat.every, bands), ns = series.length, lolli = dir === "lollipop", cands = [], bodies = [];
      // 数値ラベルが両方: 棒の中に入る棒は中だけ・入らない棒は上（同じ数を 2 つ書かない。横棒と同じ）
      const inFit = (v, q) => LBL.inside && !lolli && v && Math.abs(ih * frac(v) - ih * z) >= 16 && bw >= lf(v, q.name).length * 6.2 + 2;
      const topY = (v) => pt + ih - ih * frac(v) - (lolli ? 9 : 4) * (v < 0 ? -1 : 1) + (v < 0 ? 9 : 0);
      vals.forEach((row, i) => row.forEach((v, k) => {
        const q = series[k], id = i * ns + k, x0 = pl + gw * i + (gw - bw * ns) / 2 + bw * k, a = pt + ih - ih * frac(v), b = pt + ih - ih * z;
        if (v && !lolli) bodies.push({ id, x0, x1: x0 + bw, y0: Math.min(a, b), y1: Math.max(a, b) });
        if (v && !inFit(v, q) && labelWant(q.name) && serFmt(q.name).label !== "below") cands.push({ id, v, bw, x: x0 + bw / 2, y: topY(v), len: String(lf(v, q.name)).length });
      }));
      const labeled = barLabels(cands, bodies, (bands || []).slice(1).map((b) => pl + gw * b.from));
      data.forEach((r, i) => {
        series.forEach((q, k) => {
          const v = vals[i][k], h = ih * frac(v), y0 = pt + ih - ih * z, len0 = Math.abs(h - ih * z), len = len0 && Math.max(2, len0);
          const neg = v < 0, bx = pl + gw * i + (gw - bw * series.length) / 2 + bw * k, c = fill(r, q);
          const tip = `<title>${esc(m.rowName(r))}${series.length > 1 ? ` / ${esc(q.name)}` : ""}: ${esc(fmt(v))}</title>`;
          if (dir === "lollipop") g += `<line x1="${bx + bw / 2}" x2="${bx + bw / 2}" y1="${y0}" y2="${pt + ih - h}" stroke="${c}" stroke-width="2"/><circle cx="${bx + bw / 2}" cy="${pt + ih - h}" r="${Math.max(3, Math.min(7, bw / 3))}" fill="${c}"${drA(r.path, q.c.path, q.j)}>${tip}</circle>`;
          else g += `<rect x="${bx}" y="${neg ? y0 : y0 - len}" width="${bw}" height="${len}" fill="${c}"${drA(r.path, q.c.path, q.j)}>${tip}</rect>`;
          if (labeled.has(i * ns + k)) g += `<text x="${labeled.get(i * ns + k)}" y="${topY(v)}" text-anchor="middle" class="pv-vl" style="stroke-width:2.2px">${esc(lf(v, q.name))}</text>`;
          if (inFit(v, q)) g += `<text x="${bx + bw / 2}" y="${pt + ih - h + (neg ? -5 : 13)}" text-anchor="middle" class="pv-vl pv-in">${esc(lf(v, q.name))}</text>`;
        });
        if (ticks.has(i)) g += cat.text(i, pl + gw * (i + 0.5), H - pb + 16);
      });
      g += `<line x1="${pl}" x2="${W - pr}" y1="${pt + ih - ih * z}" y2="${pt + ih - ih * z}" class="pv-axis"/>` + refLines((v) => pt + ih * (1 - frac(v)), pl, W - pr, pt, pt + ih);
      // 上の段（設備など）の境の点線と名前（月で区切った日の図と同じ見た目。帯に 1 字も入らなければ名前は出さない）
      (bands || []).forEach((b) => {
        const x0 = pl + gw * b.from, x1 = pl + gw * (b.to + 1);
        if (b.from) g += `<line x1="${x0}" x2="${x0}" y1="${pt - (LBL.top ? 30 : 18)}" y2="${pt + ih}" class="pv-msep"/>`;
        const t = fitW(b.name, x1 - x0 - 4, 11.5, 800);
        if (t && (t === b.name || t.length > 2)) g += `<text x="${(x0 + x1) / 2}" y="${pt - (LBL.top ? 20 : 8)}" text-anchor="middle" class="pv-mname">${esc(t)}</text>`;
      });
    } else {
      // 名前の字の幅（いちばん長い名前を測る。幅の 4 割まで）だけ左を空ける（版 3.47.0。前は字の数 × 12.5px・詰めない形は 160px 決め打ちで、長い名前が左へはみ出した）
      // 棒の太さ（版 3.149.0）: 行が高いとき（項目が少なく 1 行が 56px を超える）は 18px 止まりにせず、行の高さの 3 割強（30px まで）。前は 100px の行に 18px の細い棒で、白が目立った
      const longest = Math.max(0, ...names.map((t) => textW(t)));
      // 基準線があれば、上に名前の帯（REF_BAND）を空けて、名前が 1 行目の棒に掛からないようにする（線は帯の上から引く）
      const rt = pad(ctx, 8, 4), band = (F.refs || []).length ? REF_BAND : 0;
      const pl = Math.round(Math.max(ctx.compact ? 44 : 80, Math.min(W * 0.4, longest + 16))), pt = rt + band;
      // 列で 5 つ以上に分けた棒は、値の札に系列の名を付ける（「L-1 4」。どの棒がどの設備かを色だけで見分けていた: 版 3.185.0 の採点）
      const tags = series.map((q) => (series.length >= 5 && LBL.top && series.every((x) => nameW(x.name) <= 90) ? `${q.name} ` : ""));
      const tagW = tags[0] ? Math.max(...vals.flatMap((vs) => vs.map((v, k) => nameW(tags[k]) + String(lf(v, series[k].name)).length * 6.4))) + 12 : 0;
      const pr = Math.max(pad(ctx, 70, 52), tagW);
      const boxes = [];      // 棒の右の値の札の枠（基準線はその所で切る）
      const rh = (H - pad(ctx, 30, 8) - band) / Math.max(data.length, 1);
      const bh = Math.max(3, Math.min(Math.max(18, Math.min(30, rh * 0.32)), rh * (series.length < 2 ? 0.75 : data.length < 2 ? 0.96 : series.length < 5 ? 0.86 : 0.94) / series.length)), iw = W - pl - pr;
      const ns = series.length, cands = [], bodies = [];   // 列で分けた横棒の札は大きい棒から置き、隣の棒・札に重なる札は書かない（barLabels の横の形。版 3.185.0）
      const side = (c) => {
        boxes.push({ x0: c.x0, x1: c.x1 + 4, y0: c.y - 11, y1: c.y + 2 });
        g += `<text x="${c.x0}" y="${c.y}" class="${LBL.top ? "pv-vl" : "pv-ax"}"${ns > 1 ? ' style="stroke-width:2.2px"' : ""}>${esc(c.tx)}</text>`;
      };
      data.forEach((r, i) => {
        g += `<text x="${pl - 8}" y="${pt + rh * (i + 0.5) + 4}" text-anchor="end" class="pv-ax">${esc(fitW(names[i], pl - 10))}</text>`;
        series.forEach((q, k) => {
          const v = vals[i][k], w = Math.abs(iw * frac(v) - iw * z), x1 = v < 0 ? pl + iw * z - w : pl + iw * z, by = pt + rh * i + (rh - bh * series.length) / 2 + bh * k;
          bodies.push({ id: i * ns + k, x0: x1, x1: x1 + w, y0: by, y1: by + bh });
          g += `<rect x="${x1}" y="${by}" width="${w}" height="${bh}" fill="${fill(r, q)}"${drA(r.path, q.c.path, q.j)}><title>${esc(m.rowName(r))}${series.length > 1 ? ` / ${esc(q.name)}` : ""}: ${esc(fmt(v))}</title></rect>`;
          if (LBL.inside && v && w >= lf(v, q.name).length * 6.2 + 8 && bh >= 11) g += `<text x="${x1 + w - 4}" y="${by + bh / 2 + 4}" text-anchor="end" class="pv-vl pv-in">${esc(lf(v, q.name))}</text>`;
          // 棒の右の値: 数値ラベルが上なら太字。1 つの系列は目盛りの代わりに灰色で書く（ただし書式で「なし」・系列の数値を「出さない」なら書かない）
          // 答えの無い計算（どちらかのデータが無い月 など）は 0 と書かない
          else if (!(d.measures[q.j].role === "calc" && m.value(r, q.c, q.j) == null) && serFmt(q.name).label !== "off" && (LBL.top || (series.length === 1 && F.labels !== "none"))) {
            const tx = tags[k] + lf(v, q.name), x0 = x1 + w + 6;
            const c = { id: i * ns + k, v, tx, x0, x1: x0 + nameW(tags[k]) + (tx.length - tags[k].length) * 6.4, y: by + bh / 2 + 4, up: /[^\x00-\xff]/.test(tags[k]) ? 11 : 8 };
            if (ns > 1) cands.push(c); else side(c);
          }
        });
      });
      sideLabels(cands, bodies).forEach(side);
      if (sg) g += `<line x1="${pl + iw * z}" x2="${pl + iw * z}" y1="${pt}" y2="${pt + rh * data.length}" class="pv-axis"/>`;
      g += refLinesX((v) => pl + iw * frac(v), rt, pt + rh * data.length, pl, pl + iw, boxes);
    }
    const note = (wanted ? '<small class="pv-cnote">時系列は、行の 1 段目が日付（年月日・年月・年）か作業日のときに描けます。いまは棒で出しています</small>' : "")
      + (dataRows(m).length > 80 ? '<small class="pv-cnote">先頭 80 件まで描いています</small>' : "");
    return { svg: svgOf(W, H, g, dir === "lollipop" ? "ロリポップ図" : "棒グラフ"), legend: legendHtml(series.map((q) => [q.name, q.color, "bar"])) + note };
  }
  /** パレート図: 行の葉を値の大きい順に並べた棒と、累積の割合の折れ線（右の目盛り 0〜100%）・80% の線。
      描き切れない分（下位）は「その他」にまとめて最後に（足し上げる値のときだけ。平均などは足せないので先頭だけ） */
  function paretoChart(ctx) {
    const { m, d, s, W, H } = ctx, j = chartAt(ctx), add = sumsUp(d.measures[j]);
    const own = dataRows(m).map((r) => ({ name: m.rowName(r), v: m.value(r, ALL, j) || 0, path: r.path }));
    let items = own.filter((x) => x.v > 0).sort((a, b) => b.v - a.v);
    const all = kindsOf(d, own.length), kinds = all > own.length ? all : items.length;
    if (!items.length) return empty("パレート図にできる値（0 より大きい値）がありません。");
    const pl = pad(ctx, 60, 44), pr = pad(ctx, 56, 44), pt = LBL.top ? 24 : 14, iw = W - pl - pr;
    const K = Math.min(items.length, Math.max(5, Math.min(30, Math.floor(iw / 38))));
    const sum = items.reduce((a, x) => a + x.v, 0), more = unseen(ctx, j, own.length, sum), total = sum + (more ? more.v : 0);
    items = add ? tail(items, K, more) : items.slice(0, K);
    let cum = 0;
    items.forEach((x) => { cum += x.v; x.cum = cum / total; });
    const cat = catAxis(items.map((x) => x.name), iw, H, ctx), pb = pad(ctx, 56, 30) + cat.extra, ih = H - pt - pb;
    const max = F.ymax > 0 ? F.ymax : niceMax(items[0].v), n = items.length, gw = iw / n, bw = Math.max(4, Math.min(48, gw * 0.78));
    const y = (v) => pt + ih * (1 - v / max), yp = (p) => pt + ih * (1 - p);
    let g = axisY(pl, pt, ih, max, false, W - pr + 56, COLORS[0]);
    if (add) [0, 0.25, 0.5, 0.75, 1].filter((f) => Math.abs(f - 0.8) * ih >= 14).forEach((f) => {
      g += `<text x="${W - pr + 6}" y="${yp(f) + 4}" class="pv-ax" fill="${COLORS[1]}">${f * 100}%</text>`; });      // 80% と字が重なる目盛りは書かない
    if (add) g += `<line x1="${pl}" x2="${W - pr}" y1="${yp(0.8)}" y2="${yp(0.8)}" class="pv-p80"/><text x="${W - pr + 6}" y="${yp(0.8) + 4}" class="pv-ax pv-p80-t">80%</text>`;
    const k80 = items.findIndex((x) => x.cum >= 0.8 - 1e-9);
    // 目盛りは項目の大きさで決めるので、まとめた「その他」が目盛りを超えたら上まで描いて切れ目を入れ、数は棒の中に（前は図の上へはみ出した）
    const broken = items.some((x) => x.rest && x.v > max);
    items.forEach((x, i) => {
      const cx = pl + gw * (i + 0.5), over = x.v > max;
      g += `<rect x="${cx - bw / 2}" y="${y(Math.min(x.v, max))}" width="${bw}" height="${pt + ih - y(Math.min(x.v, max))}" fill="${x.rest ? REST : cof(x.name, COLORS[0])}" opacity="${!add || i <= k80 || x.rest ? 1 : 0.55}"${x.rest ? "" : drA(x.path, [], j)}><title>${esc(x.name)}: ${esc(fmt(x.v))}${add ? `（${pct(x.v / total)}・累積 ${pct(x.cum)}）` : ""}</title></rect>`;
      if (i % cat.every === 0) g += cat.text(i, cx, H - pb + 16);
      if (over) {
        g += `<line x1="${cx - bw / 2 - 2}" x2="${cx + bw / 2 + 2}" y1="${pt + 17}" y2="${pt + 11}" stroke="var(--surface)" stroke-width="3"/>`;
      }
      // まとめた「その他」の値は棒の下の方に（棒の上は累積の線が通る）。幅が足りなければ線の点の上
      if (x.rest) {
        const low = ih >= 24 && textW(lf(x.v), 12) <= gw - 4;
        if (LBL.top || LBL.inside) g += `<text x="${cx}" y="${low ? pt + ih - 8 : pt - 9}" text-anchor="middle" class="pv-vl">${esc(lf(x.v))}</text>`;
        return;
      }
      const inside = LBL.inside && pt + ih - y(x.v) >= 16 && bw >= lf(x.v).length * 6.2 + 2;      // 中に入る棒は中だけ（同じ数を 2 つ書かない。縦棒と同じ）
      if (LBL.top && !inside) g += `<text x="${cx}" y="${y(x.v) - 5}" text-anchor="middle" class="pv-vl">${esc(lf(x.v))}</text>`;
      if (inside) g += `<text x="${cx}" y="${y(x.v) + 13}" text-anchor="middle" class="pv-vl pv-in">${esc(lf(x.v))}</text>`;
    });
    if (add) g += `<path d="${items.map((x, i) => `${i ? "L" : "M"}${(pl + gw * (i + 0.5)).toFixed(1)},${yp(x.cum).toFixed(1)}`).join("")}" fill="none" stroke="${COLORS[1]}" stroke-width="2.2"/>`;
    if (add) items.forEach((x, i) => {
      g += `<circle cx="${pl + gw * (i + 0.5)}" cy="${yp(x.cum)}" r="3" fill="#fff" stroke="${COLORS[1]}" stroke-width="1.8"><title>累積 ${pct(x.cum)}</title></circle>`; });
    g += `<line x1="${pl}" x2="${W - pr}" y1="${pt + ih}" y2="${pt + ih}" class="pv-axis"/>`;
    // 全部の棒が濃いときは「上位 4 件で 100%」と言わない（上位を選ぶ役に立たない）
    const upTo = !add ? "" : items[k80].rest ? `・上位 ${k80} 件で ${pct(k80 ? items[k80 - 1].cum : 0)}（80% には届きません）`
      : k80 + 1 < items.length ? `・上位 ${k80 + 1} 件で ${pct(items[k80].cum)}（濃い棒）` : "";
    const why = add ? untold(ctx, j, total, own.some((x) => x.v < 0), own.length)
      : [kinds > items.length ? `上位 ${items.length} / ${kinds} 件` : "", `${noSumName(d.measures[j])}は足せないので、累積の割合は出しません`];
    // 上位 n を決めた図は、その n 件で割る。全部の中の割合と読まれないように言う（「大きい順に 3 / 15 行を…」がパネルの下に出るので、並びは繰り返さない）
    const some = +s.top > 0 && own.length < d.cells.filter((c) => c.r.length === m.nr && !c.c.length).length;
    const say = joinNote([some && s.sort === "desc" ? upTo.replace(/^・/, "") : `大きい順${upTo}`, some && add ? "割合は、描いた分の中で" : "",
      items.some((x) => !x.rest && x.v > max) ? PAST : broken ? "その他の棒は途中まで" : "",
      F.ymin > 0 ? "縦軸は 0 から（最小は使いません）" : "", ...why, picked(ctx)]), note = `<small class="pv-cnote">${say}</small>`;
    return { svg: svgOf(W, H, g, "パレート図"), legend: legendHtml([[ctx.measName(d.measures[j]), COLORS[0], "bar"], ...(add ? [["累積の割合（右）", COLORS[1], "line"]] : [])]) + note,
      note: ctx.compact ? say : "" };
  }

  /** ウォーターフォール図（版 3.50.0。利用者の要望 2026-10-22 の 3）: 行の段の並びのまま、1 つ目の値（グラフにする値）を前の棒の終わりから
      積み増す（増えた分は上へ・減った分は下へ浮かせた棒）。足し上げる値（件数・ロット数・合計）なら、終わりに「計」の棒（0 から）を立てる。
      棒の間は細い点線で前の終わりとつなぐ。色は 増加・減少・計（書式の名前ごとの色で替えられる）。増減は棒の向きと数値ラベルの符号でも分かる */
  /** 行が日付の順に並んでいるか（空欄は並びの端に来るので、日付の鍵だけで見る） */
  const inDays = (xs) => { const ds = xs.map((x) => x.path[0]).filter((k) => /^\d/.test(k)); return ds.length > 0 && ds.every((k, i) => !i || ds[i - 1] <= k); };
  function waterfallChart(ctx) {
    const { m, d, W, H } = ctx, j = chartAt(ctx), add = sumsUp(d.measures[j]);
    // 日付・作業日の段は、時系列と同じ短い形（9/21）で書く（長い形は斜めになり、隣の札や値の字に被った: 2026-10-pvdrag の作った後の採点）
    const x0 = d.dims.rows[0], tpart = m.nr === 1 && isTimeDim(x0) ? (x0.column === "@workday" ? ({ ym: "ym", year: "year" }[x0.part] || "date") : x0.part) : null;
    const nameOf = (r) => (tpart ? tickText(r.path[0], tpart) : m.rowName(r));
    let items = dataRows(m).map((r) => ({ name: nameOf(r), v: m.value(r, ALL, j), path: r.path })).filter((x) => typeof x.v === "number");
    if (!items.length) return empty("ウォーターフォール図にできる値がありません。");
    const pl = pad(ctx, 64, 44), pr = pad(ctx, 20, 10), pt = LBL.top ? 26 : 14, iw = W - pl - pr;
    const K = Math.max(3, Math.min(40, Math.floor(iw / 30))) - (add ? 1 : 0);
    const more = add ? unseen(ctx, j, dataRows(m).length, items.reduce((a, x) => a + x.v, 0), true) : null;
    if (items.length > K && add && !more && tpart && inDays(items)) {
      // 日付の並びで入らないときは、新しい方を残して古い方をまとめる（前は先頭の古い日だけが残り、新しい日が「その他」に入った。版 3.219.0）
      const old = items.slice(0, items.length - K + 1);
      items = [{ name: `${old[old.length - 1].name} まで（${old.length} 件）`, v: old.reduce((a, x) => a + x.v, 0), rest: true }, ...items.slice(items.length - K + 1)];
    } else items = add ? tail(items, K, more) : items.slice(0, K);
    let run = 0;
    const bars = items.map((x) => { const from = run; run += x.v; return { ...x, from, to: run, kind: x.v >= 0 ? "up" : "down" }; });
    if (add) bars.push({ name: "計", v: run, from: 0, to: run, kind: "total" });
    const reach = bars.flatMap((b) => [b.from, b.to]), ends = [...reach, ...(ctx.extent || [])], hi0 = Math.max(0, ...ends), lo0 = Math.min(0, ...ends);
    const r = lo0 < 0 ? rangeFix(niceRange(lo0, hi0)) : null, top = r ? r.hi : topOf(hi0), lo = r ? r.lo : lowOf(top);
    const cat = catAxis(bars.map((b) => b.name), iw, H, ctx), pb = pad(ctx, 40, 24) + cat.extra, ih = H - pt - pb;
    const y = (v) => pt + ih * (1 - (v - lo) / ((top - lo) || 1)), n = bars.length, gw = iw / n, bw = Math.max(4, Math.min(56, gw * 0.7));
    const col = { up: cof("増加", "#2f7d78"), down: cof("減少", ALERT), total: cof("計", "#4f5d69") };   // 意味の色（系列の色の組に左右されない）
    let g = r ? axisRange(r, pl, W - pr, y) : axisY(pl, pt, ih, top, false, W - pr + 56, MUTED, nf, lo);
    g += refLines(y, pl, W - pr, pt, pt + ih);
    if (lo < 0) g += `<line x1="${pl}" x2="${W - pr}" y1="${y(0)}" y2="${y(0)}" class="pv-axis"/>`;
    const sign = (v) => (v > 0 ? "+" : v < 0 ? "−" : "") + lf(Math.abs(v));
    bars.forEach((b, i) => {
      const cx = pl + gw * (i + 0.5), y0 = y(Math.max(b.from, b.to)), y1 = y(Math.min(b.from, b.to)), h = Math.max(1, y1 - y0);
      const word = b.kind === "total" ? "計" : !b.v ? "増減なし" : b.kind === "up" ? "増加" : "減少";
      g += `<rect class="pv-wf pv-wf-${b.kind}" x="${cx - bw / 2}" y="${y0}" width="${bw}" height="${h}" fill="${b.rest ? REST : col[b.kind]}" rx="1.5"${b.rest || !b.path ? "" : drA(b.path, [], j)}>`
        + `<title>${esc(b.path && !b.rest ? m.rowName(b) : b.name)}: ${esc(b.kind === "total" ? fmt(b.v) : (b.v > 0 ? "+" : "") + fmt(b.v))}（${word}・${esc(fmt(b.from))} → ${esc(fmt(b.to))}）</title></rect>`;
      // 前の棒の終わり（＝この棒の始まり）とつなぐ点線
      if (i && b.kind !== "total") g += `<line x1="${cx - gw + bw / 2}" x2="${cx - bw / 2}" y1="${y(b.from)}" y2="${y(b.from)}" class="pv-wf-link"/>`;
      if (b.kind === "total" && i) g += `<line x1="${cx - gw + bw / 2}" x2="${cx - bw / 2}" y1="${y(b.to)}" y2="${y(b.to)}" class="pv-wf-link"/>`;
      if (i % cat.every === 0) g += cat.text(i, cx, H - pb + 16);
      const t = b.kind === "total" ? lf(b.v) : sign(b.v);
      // 値の字は増加・減少とも棒の上の端（減少の棒の下に置くと、横軸の札に被る）
      const inside = LBL.inside && h >= 16 && bw >= String(t).length * 6.2 + 2;
      const low = b.rest && LBL.top && !inside && h >= 22 && textW(t, 12) + 6 <= gw * 1.3;      // まとめた分は棒の中へ（棒の上は「計」の字と重なる）
      if (LBL.top && !inside) g += `<text x="${cx}" y="${low ? y1 - 8 : y0 - 5}" text-anchor="middle" class="pv-vl">${esc(t)}</text>`;
      if (inside) g += `<text x="${cx}" y="${y0 + 13}" text-anchor="middle" class="pv-vl pv-in">${esc(t)}</text>`;
    });
    if (lo >= 0) g += `<line x1="${pl}" x2="${W - pr}" y1="${pt + ih}" y2="${pt + ih}" class="pv-axis"/>`;
    const legend = [["▲ 増加", col.up, "bar"], ["▼ 減少", col.down, "bar"]].concat(add ? [["計", col.total, "bar"]] : []);
    const cut = bars.some((b) => past(Math.max(b.from, b.to), top) || past(-Math.min(b.from, b.to), -lo)) ? PAST : "";
    const note = joinNote([...(add ? untold(ctx, j, run, false, dataRows(m).length) : [`${ctx.measName(d.measures[j])}は足し上げられないので、計の棒は出しません`]), cut]);
    return { svg: svgOf(W, H, g, "ウォーターフォール図"), legend: legendHtml(legend) + (note ? `<small class="pv-cnote">${esc(note)}</small>` : ""), note, reach };
  }

  /* ================= 長期推移・設備の実力（版 3.136.0。利用者の要望 2026-12-03） =================
     長期推移: 過去の年（年度）は 1 本ずつの月平均の棒・今年（今年度）は 12 か月の月ごとの棒。列の段（か足し上げる値が 2 つ以上）で積み上げ、
       平均線（今年の月平均・過去の月平均）を引く。
     設備の実力: 同じ区切りで、出来高（1 つ目の値。ロット数〈設備ごとに作業開始が同じ行は 1 ロット〉・重量の合計など）を割る数で割った率。
       日量＝出来高 ÷ 換算稼働日（稼働直 ÷ 勤務体系の 1日の直数。設備ごとに当てて足す）・直あたり＝出来高 ÷ 稼働直（実績のある作業日×直。
       1 本も作っていない直は数えない）。年の棒・平均線は月の率の平均でなく、合計どうしの割り算（Σ出来高 ÷ Σ割る数）。列の段は並べる（積まない）
     区切りは書式 lt（{span: "fy"〈年度〉, fy: 始まりの月 1〜12〈既定 4〉, avg: both・cur・past・none, per: "shift"〈直あたり。既定は日量〉}）。
     「今」は期間の終わり（期間が無ければ答えのいちばん新しい月）。月の数は期間の中の月（期間が無ければ答えの最初の月から）で数える */
  const LT_SPAN = { year: "年", fy: "年度" };
  /** 長期推移・設備の実力の書式（既定を埋めた形） */
  const ltOpts = (fm) => { const o = (fm && fm.lt) || {}, fy = Math.max(1, Math.min(12, Math.trunc(+o.fy) || 4));
    return { span: o.span === "fy" && fy !== 1 ? "fy" : "year", fy: o.span === "fy" && fy !== 1 ? fy : 1, avg: ["cur", "past", "none"].includes(o.avg) ? o.avg : "both", per: CAP_BASE[o.per] ? o.per : "day" }; };
  /** 設備の実力の割る数（値の基準の数の名前）と、実力の名前（版 3.139.0: 稼働日あたり・暦日あたりを足した。利用者の要望 2026-12-04:
      長期推移に割る数を付けた形と設備の実力の形が別々で、どれを選べばよいか分からなかった → 1 つの「実力（あたり）」の選びに） */
  const CAP_BASE = { day: "換算稼働日", shift: "稼働直", wday: "稼働日", cal: "期間の日数" };
  const CAP_UNIT = { day: "日量", shift: "直あたり", wday: "稼働日あたり", cal: "暦日あたり" };
  const ymOf = (k) => (/^\d{4}-\d{2}/.test(String(k ?? "")) ? String(k).slice(0, 7) : "");
  const ymNum = (ym) => +ym.slice(0, 4) * 12 + (+ym.slice(5, 7) - 1);
  const numYm = (n) => `${Math.floor(n / 12)}-${String((n % 12) + 1).padStart(2, "0")}`;
  /** 答え → 長期推移の形（描かずに数だけ。評価関数 tools/longterm-check.mjs）。
      m … buildModel・d … 答え（period の ranges を見る）・o … ltOpts・series … [{name, get(r)〈出来高〉, den?(r)〈割る数。あれば率の形〉}]
      → {bars: [{kind: "past"|"month", label, months〈期間の中の月の数〉, keys〈行の鍵〉, vals〈系列ごと〉, nums, dens, total, future}],
         cur: {year, label}, avg: {cur, curN, past, pastN, years, pastLabel}} か null（月の鍵が無い）
      率の形: vals＝Σ出来高÷Σ割る数（割る数が 0 なら null）・total＝全系列のΣ出来高÷全系列のΣ割る数・平均線も同じ割り算 */
  function longModel(m, d, o, series) {
    const rows = dataRows(m).filter((r) => ymOf(r.path[0]));
    if (!rows.length) return null;
    const ratio = series.some((q) => q.den);
    const yearOf = (ym) => Math.floor((ymNum(ym) - (o.fy - 1)) / 12);   // その月の年（年度は始まりの月から）
    const startOf = (y) => y * 12 + (o.fy - 1);                          // その年（年度）の最初の月の番号
    const data = rows.map((r) => ymNum(ymOf(r.path[0])));
    const pr = d.period && (d.period.ranges || [])[0];
    const refN = pr && ymOf(pr.to) ? ymNum(ymOf(pr.to)) : Math.max(...data);
    // 途中の月（期間の終わりが月の末日でない）: 足し上げる値の月平均には入れない（3 日分の月が平均を下げない）。率は途中でも同じ重みで比べられるので入れる
    const lastDay = (n) => new Date(Date.UTC(Math.floor(n / 12), (n % 12) + 1, 0)).getUTCDate();
    const partN = pr && /^\d{4}-\d{2}-\d{2}/.test(pr.to || "") && +pr.to.slice(8, 10) < lastDay(refN) ? refN : null;
    // 数える月の始め: 期間の始めと、答えの最初の月の遅い方（データの無い前の月で年の月平均を薄めない: 4 月から始まった年は 9 か月で割る）
    const fromN = Math.max(pr && ymOf(pr.from) ? ymNum(ymOf(pr.from)) : -Infinity, Math.min(...data));
    const cy = yearOf(numYm(refN));
    const label = (y) => (o.span === "fy" ? `${y}年度` : `${y}年`);
    const inSpan = (n) => n >= fromN && n <= refN;
    const sums = (rs, f) => series.map((q) => rs.reduce((a, r) => a + Math.max(0, (f(q) && f(q)(r)) || 0), 0));
    const sumAll = (xs) => xs.reduce((a, b) => a + b, 0);
    /** 行の集まり → 棒の数（months … 月平均で割る月の数。率の形では使わない） */
    function bar(rs, months) {
      const nums = sums(rs, (q) => q.get);
      if (!ratio) { const vals = nums.map((v) => v / months); return { nums, vals, total: rs.length ? sumAll(vals) : null }; }
      const dens = sums(rs, (q) => q.den), N = sumAll(nums), Dn = sumAll(dens);
      return { nums, dens, vals: nums.map((v, k) => (dens[k] > 0 ? v / dens[k] : null)), total: Dn > 0 ? N / Dn : null };
    }
    // 過去の年: 期間の始めの年から去年まで全部（データの無い年も none の棒で場所を取る。版 3.138.0。利用者の不具合 2026-12-04:
    //   データのある年だけを描いたので、直近 5 年にしても描く範囲が変わらなかった）。期間が無ければ答えの最初の年から
    const y0 = pr && ymOf(pr.from) ? yearOf(ymOf(pr.from)) : yearOf(numYm(Math.min(...data)));
    const bars = Array.from({ length: Math.max(0, cy - y0) }, (_, i) => y0 + i).map((y) => {
      const rs = rows.filter((r) => yearOf(ymOf(r.path[0])) === y);
      if (!rs.length) return { kind: "past", year: y, label: label(y), months: 0, keys: [], none: true, nums: series.map(() => 0), vals: series.map(() => null), total: null };
      const months = Array.from({ length: 12 }, (_, i) => startOf(y) + i).filter(inSpan).length || 1;
      return { kind: "past", year: y, label: label(y), months, keys: rs.map((r) => r.path), ...bar(rs, months) };
    });
    for (let i = 0; i < 12; i++) {
      const n = startOf(cy) + i, ym = numYm(n), rs = rows.filter((r) => ymOf(r.path[0]) === ym);
      bars.push({ kind: "month", ym, label: `${+ym.slice(5, 7)}月`, months: 1, keys: rs.map((r) => r.path), ...bar(rs, 1), future: n > refN, partial: n === partN });
    }
    const cur = bars.filter((b) => b.kind === "month" && inSpan(ymNum(b.ym)) && (ratio || !b.partial)), past = bars.filter((b) => b.kind === "past" && !b.none);
    const pastN = past.reduce((a, b) => a + b.months, 0);
    const avgOf = (bs, n) => {
      if (!bs.length) return null;
      if (!ratio) return n ? bs.reduce((a, b) => a + (b.total || 0) * b.months, 0) / n : null;
      const N = sumAll(bs.map((b) => sumAll(b.nums))), Dn = sumAll(bs.map((b) => sumAll(b.dens)));
      return Dn > 0 ? N / Dn : null;
    };
    return { ratio, bars, cur: { year: cy, label: label(cy) },
      avg: { cur: avgOf(cur, cur.length), curN: cur.length, past: avgOf(past, pastN), pastN, years: past.length,
        pastLabel: past.length ? (past.length === 1 ? past[0].label : `${past[0].label}〜${past[past.length - 1].label}`) : "" } };
  }
  /** 設備の実力の値の並び → {num〈出来高の値の番号〉, den〈割る数の値の番号〉} か理由の字 */
  function capPick(d, per) {
    const ms = d.measures, num = ms.findIndex((x) => ADDITIVE.has(x.agg) && x.agg !== "base" && !x.show && !x.per);
    const den = ms.findIndex((x) => x.agg === "base" && x.base === CAP_BASE[per]);
    if (num < 0) return "設備の実力は、出来高の値（ロット数・重量の合計など）で描けます。";
    if (den < 0) return `設備の実力の${CAP_UNIT[per]}には、値に「${CAP_BASE[per]}」が要ります（組む所で形を選び直すと入ります）。`;
    return { num, den };
  }
  /** 長期推移（mode "sum"）と設備の実力（mode "cap"）のグラフ。
      描く順: 系列（ltSeries）→ 年と月の棒の答え（longModel）→ 置き場と縦の目盛り（ltLayout）→ 棒と目盛りの名（ltBars）
      → 区切りの見出し（ltGroups）
      → 平均線と札（ltAvgLines）→ 棒の上の数（ltValueLabels）。lt はこの描きの置き場・目盛りを持つ 1 つの物 */
  function longChart(ctx, mode = "sum") {
    const { m, d, W } = ctx, o = ltOpts(F), cap = mode === "cap";
    let j = chartAt(ctx), den = -1;
    if (cap) { const pk = capPick(d, o.per); if (typeof pk === "string") return empty(pk); j = pk.num; den = pk.den; }
    else if (!ADDITIVE.has(d.measures[j].agg) || d.measures[j].show) return noSum(d.measures[j], "長期推移", "長期推移は、足し上げる値（件数・ロット数・合計）で描けます（年の棒は月平均にするため）。");
    const series = ltSeries(ctx, cap, o, j, den);
    const lm = longModel(m, d, o, series);
    if (!lm) return empty(`${cap ? "設備の実力" : "長期推移"}は、行の 1 段目が日付・作業日（年月か年月日）のときに描けます。`);
    const lt = ltLayout(ctx, cap, o, j, lm, series);
    const { bars, pl, pt, ih, H, top, lo, nPast, sepX, group, showCur, vt } = lt;
    let g = axisY(pl, pt, ih, top, false, W + 36, MUTED, nf, lo);
    if (nPast) g += `<line x1="${sepX}" x2="${sepX}" y1="${pt - 6}" y2="${H - 4}" class="lt-sep"/>`;
    const drawn = ltBars(lt);
    g += drawn.g + ltGroups(lt);
    const avgs = ltAvgLines(lt, drawn.vls);
    g += avgs.g + ltValueLabels(lt, avgs.lines, avgs.boxes, drawn.vls);
    const { lines } = avgs;
    // 凡例が図の幅に入らなければ、線の名を短い名に（「過去の直あたり（2024年〜2025年・2 年）」が右で切れた）
    const legW = (ls) => series.concat(ls).reduce((a, x) => a + textW(x.name, 12) + 28, 0);
    let lnames = lines.map((l) => ({ name: l.inLegend ? `${l.text} ${vt(l.v)}` : l.text, color: l.color, dash: l.leg }));
    if (legW(lnames) > W) lnames = lines.map((l) => ({ name: l.inLegend ? `${l.short} ${vt(l.v)}` : l.short, color: l.color, dash: l.leg }));
    // 詰めても（印と字 14・間 4）入らなければ、線の札に名のある線は凡例から外す（版 3.197.0。最後の名が途中で切れた）
    const tight = [...series, ...lnames].reduce((a, q) => a + textW(q.name, 12) + 18, 0);
    if (tight > W) lnames = lnames.filter((_, i) => lines[i].inLegend);
    const legend = legendHtml(series.map((q) => [q.name, q.color, "bar"]).concat(lnames.map((l) => [l.name, l.color, l.dash])));
    const more = cap && m.nc ? m.cols.filter((c) => c.type === "data").length - series.length : 0;
    const part = bars.find((b) => b.partial);
    // 途中の月のわけは 1 回だけ言う（前は「※ 10月は途中・10月は途中なので、…」と同じことが並んだ。版 3.188.0）
    const why = part && !cap && showCur, mark = why && `※ ${part.label}は途中`, had = why && drawn.foot.includes(mark);
    // 設備を並べた図の凡例は設備の名なので、何を何で割った数かは知らせの頭で言う（題にも凡例にも出ず、分からなかった）
    const note = [group ? `${CAP_UNIT[o.per]}（${ctx.measName(d.measures[j])} ÷ ${CAP_BASE[o.per]}）` : "", ...drawn.foot.filter((x) => x !== mark),
      more > 0 ? `${series.length} / ${series.length + more} 台（設備で絞れます）` : "", group && !more ? "平均線は全体のときだけ" : "",
      why ? `${had ? "※ " : ""}${part.label}は途中なので、${lm.cur.label}の月平均に入れていません` : ""].filter((x, i, a) => x && a.indexOf(x) === i).join("・");
    const ttl = `${cap ? `設備の実力（${CAP_UNIT[o.per]}）` : "長期推移"}（${lm.bars[0].label}〜${lm.cur.label}）`;
    return { svg: svgOf(W, H, g, ttl), legend: legend + (note ? `<small class="pv-cnote">${esc(note)}</small>` : ""), note, top: lt.top };
  }
  /** 長期推移・設備の実力の系列 [{name, cp〈列の鍵〉, mj〈値の番号〉, get(行), den(行)〈実力の割る数〉, color}] */
  function ltSeries(ctx, cap, o, j, den) {
    const { m, d } = ctx;
    if (m.nc) {
      const cs = m.cols.filter((c) => c.type === "data"), lim = cap ? 8 : 12;
      // 同じ名前（設備）は、どのパネルでも同じ色（名前を NFKC で読みそろえた字の色。採点 1 回目の指摘 4: 上と右下で CR1 の色が違った）
      // 色は、色の組から見分けやすい順に並べた頭の 8 色を名前で（採点「長期推移・設備の実力の残りの指摘」（program/docs/SCORING_RECORDS.md の行） で決めた J。前は 12 色から名前で選び、黄土・茶・オリーブが並んだ）。
      // 組の並びはデータの種類で頭が替わる（dashboard-panels.js の seriesColors）ので、並べ直してから選ぶ（どのパネルでも同じ名前は同じ色）
      const pal = distinctColors([...COLORS].sort(), COLORS.length);
      const key = (nm) => String(nm).normalize("NFKC").toUpperCase(), byName = catColors(cs.map((c) => key(m.colName(c))).sort(), pal, 8);
      const series = cs.slice(0, lim).map((c) => { const nm = m.colName(c); return { name: nm, cp: c.path, mj: j, get: (r) => m.value(r, c, j), den: cap ? (r) => m.value(r, c, den) : null, color: cof(nm, CATF ? CATF(nm) : byName(key(nm))) }; });
      if (!cap && cs.length > lim) series.push({ name: `その他（${cs.length - lim}）`, cp: null, mj: j,
        get: (r) => cs.slice(lim).reduce((a, c) => a + (m.value(r, c, j) || 0), 0), color: REST });
      return series;
    }
    if (cap) return [{ name: `${CAP_UNIT[o.per]}（${ctx.measName(d.measures[j])} ÷ ${CAP_BASE[o.per]}）`, cp: [], mj: j, get: (r) => m.value(r, ALL, j), den: (r) => m.value(r, ALL, den), color: cof(CAP_UNIT[o.per], COLORS[0]) }];
    const ms = d.measures.map((x, k) => [x, k]).filter(([x]) => ADDITIVE.has(x.agg) && !x.show && x.agg !== "base");
    return (ms.length > 1 ? ms : [[d.measures[j], j]]).map(([x, k], i) => { const nm = ctx.measName(x); return { name: nm, cp: [], mj: k, get: (r) => m.value(r, ALL, k), color: cof(nm, COLORS[i % COLORS.length]) }; });
  }
  /** 長期推移の置き場と縦の目盛り: 平均線を出すか（showCur・showPast）・目盛りの上下（top・lo）・余白・
      横の位置 xOf(i)・棒の幅 bwOf・縦の位置 yOf・区切りの x（sepX） */
  function ltLayout(ctx, cap, o, j, lm, series) {
    const { d, W, H } = ctx;
    const { bars, avg } = lm, nPast = bars.filter((b) => b.kind === "past").length, group = cap && series.length > 1;
    const wantAvg = !group;
    const showCur = wantAvg && avg.cur != null && (o.avg === "both" || o.avg === "cur"), showPast = wantAvg && avg.past != null && (o.avg === "both" || o.avg === "past");
    const hi = Math.max(0, ...bars.map((b) => (group ? Math.max(0, ...b.vals.map((v) => v || 0)) : b.total || 0)), showCur ? avg.cur : 0, showPast ? avg.past : 0);
    // 縦軸の上: 4 等分した目盛りもきりの良い数になる上の端を細かく（1・1.2・1.6・2・2.4・3・4・6・8・10 × 10^k）。
    // 前の 4 等分の数（1・2・4・6・8・10）では 201 が 400 になり上が半分空いた。2.5 は目盛りが 62.5 になるので使わない
    const fine = (v) => { if (v <= 0) return 1; const e = 10 ** Math.floor(Math.log10(v)); return [1, 1.2, 1.6, 2, 2.4, 3, 4, 6, 8, 10].map((k) => k * e).find((x) => x >= v * 1.04); };
    const top = F.ymax != null ? F.ymax : fine(refTop(hi)), lo = lowOf(top);
    // 棒の上の数・平均線の札は値の書式で（実力も量と同じ。前は実力だけ目盛りの書き方〈1.1万〉で、量の 9,592.4 と混ざった。採点「設備の実力の入口を 1 つに」（program/docs/SCORING_RECORDS.md の行） の 1 回目）
    const vt = (v) => lf(cap ? Math.round(v * 100) / 100 : v);
    const pl = pad(ctx, 60, 44), pr = pad(ctx, 20, 12), pt = LBL.top || cap ? 24 : 14;
    // 低い図は区切りの見出しの段（2026年 など）を省く: 棒の高さを残し、見出しの字の下半分が切れないように（年は凡例の平均線の名にある。版 3.188.0）
    const heads = H - pt - 42 >= 22, pb = heads ? pad(ctx, 52, 42) : 26, iw = Math.max(40, W - pl - pr), ih = Math.max(22, H - pt - pb);
    // 横の置き場: 過去の棒と月の棒の間に区切りの隙間（1 本の半分）
    const gapU = nPast ? 0.5 : 0, units = bars.length + gapU, gw = iw / units;
    const xOf = (i) => pl + gw * (i + 0.5 + (i >= nPast ? gapU : 0));
    const bwOf = (b) => Math.max(4, Math.min(64, gw * 0.68));
    const yOf = (v) => pt + ih * (1 - Math.max(0, Math.min(1, (v - lo) / ((top - lo) || 1))));
    const sepX = nPast ? pl + gw * (nPast + gapU / 2) : 0;
    return { ctx, d, W, H, cap, o, j, lm, series, bars, avg, nPast, group, showCur, showPast, top, lo, vt, pl, pr, pt, pb, heads, iw, ih, gw, xOf, bwOf, yOf, sepX };
  }
  /** 長期推移の棒（過去の年・今年の月）と目盛りの名 → {g, vls〈棒の上の数。平均線の後に描く〉, foot〈下の知らせ〉} */
  function ltBars(lt) {
    const { ctx, d, cap, o, j, series, bars, group, pt, ih, gw, xOf, bwOf, yOf, vt } = lt;
    let g = "";
    const vls = [];      // 棒の上の数は平均線の後に描く（線が字を消さない。白い縁取り。採点 1 回目の指摘 1）
    // 明細の鍵: 月の棒（長期推移）はその月のセルの鍵。年の棒・設備の実力は行の鍵の集まり（rs）と、棒の数（v）・月の数（avg）・名前（span）
    const dKey = (b, q, v) => {
      if (!DRL || !q.cp || !b.keys.length) return "";
      const k = !cap && b.keys.length === 1 && b.kind === "month" ? { r: b.keys[0], c: q.cp, m: q.mj } : { r: [], rs: b.keys, c: q.cp, m: q.mj, avg: cap ? 1 : b.months, span: b.label, v };
      return ` data-dr="${esc(JSON.stringify(k))}"`;
    };
    const capTip = (b, k) => { const n = k < 0 ? b.nums.reduce((a, x) => a + x, 0) : b.nums[k], dn = k < 0 ? b.dens.reduce((a, x) => a + x, 0) : b.dens[k];
      return `${ctx.measName(d.measures[j])} ${fmt(n)} ÷ ${CAP_BASE[o.per]} ${fmt(Math.round(dn * 100) / 100)}`; };
    const foot = [];
    bars.forEach((b, i) => {
      const cx = xOf(i), bw = bwOf(b), past = b.kind === "past", op = past ? 0.6 : 0.92;   // 過去の薄さ: 0.5 では薄い赤と薄い桃が近く見えた（採点「長期推移・設備の実力の残りの指摘」（program/docs/SCORING_RECORDS.md の行） の 1 回目）
      const what = past ? (cap ? `${b.label}（${b.months} か月の合計から）` : `${b.label}の月平均（${b.months} か月）`) : b.label;
      // データの無い過去の年（期間の中）: 棒の場所に薄い「なし」（期間の年の数が見える。0 の棒と見分ける）
      if (b.none) g += `<text x="${cx}" y="${yOf(0) - 5}" text-anchor="middle" class="pv-ax lt-none"><title>${esc(b.label)}: 期間の中ですが、データがありません</title>${esc(fitW("なし", Math.max(gw - 2, 16)))}</text>`;
      else if (group) {      // 設備の実力で系列が 2 つ以上: 並べる（率は足せない）
        const sw = bw / series.length;
        series.forEach((q, k) => {
          const v = b.vals[k]; if (v == null) return;
          const x0 = cx - bw / 2 + sw * k, y1 = yOf(v);
          g += `<rect x="${x0}" y="${y1}" width="${Math.max(1, sw - 1)}" height="${Math.max(0, yOf(0) - y1)}" fill="${q.color}" opacity="${op}" class="lt-bar${past ? " is-past" : ""}"${dKey(b, q, v)}><title>${esc(what)} / ${esc(q.name)}: ${esc(fmt(Math.round(v * 100) / 100))}（${esc(capTip(b, k))}）</title></rect>`;
        });
      } else {
        let base = 0;
        series.forEach((q, k) => {
          const v = b.vals[k]; if (!v) return;
          const y1 = yOf(base + v), y0 = yOf(base);
          const tip = cap ? `${esc(fmt(Math.round(v * 100) / 100))}（${esc(capTip(b, k))}）` : esc(fmt(v));
          g += `<rect x="${cx - bw / 2}" y="${y1}" width="${bw}" height="${Math.max(0, y0 - y1)}" fill="${q.color}" opacity="${op}"${y0 - y1 >= 6 ? ' stroke="#fff" stroke-width="1"' : ""} class="lt-bar${past ? " is-past" : ""}"${dKey(b, q, v)}><title>${esc(what)} / ${esc(q.name)}: ${tip}</title></rect>`;
          const t = lf(v);
          if (!cap && LBL.inside && y0 - y1 >= 14 && bw >= textW(t) + 4) g += `<text x="${cx}" y="${(y0 + y1) / 2 + 4}" text-anchor="middle" class="pv-vl pv-in">${esc(t)}</text>`;
          base += v;
        });
        if (b.total && (cap || LBL.top || !LBL.inside)) vls.push({ x: cx, y: yOf(b.total) - 5, t: vt(b.total) });
      }
      // 目盛りの名前: 月の数の足りない年は「（9か月）」・途中の月は「（途中）」。入らなければ「※」にして、下の知らせで言う
      const extra = past && !b.none && b.months < 12 ? `（${b.months}か月）` : b.partial ? "（途中）" : "";
      let tick = b.label + extra;
      if (extra && textW(tick) > gw - 2) { tick = `${b.label}※`; foot.push(past ? `※ ${b.label}は ${b.months} か月の${cap ? "合計から" : "月平均"}` : `※ ${b.label}は途中`); }
      // 年の名が入らなければ下 2 桁（2024年 → 24年。「202…」と切らない）
      if (textW(tick) > gw - 2) tick = tick.replace(/^\d{2}(\d{2}年)/, "$1");
      // まだ入らなければ「度」→「年・月」の順に外す（25年度※ → 25年※ → 25※・10月※ → 10※。「25年…」「10…」と切ると印も月も読めない。版 3.188.0）
      for (const re of [/度/, /[年月]/]) if (textW(tick) > gw - 2) tick = tick.replace(re, "");
      // 月の名は 12 本でそろえる: 「12月」が入らなければどの月も数だけ・数も詰まるなら 3 か月おき（「101112」とつながって読めない。版 3.188.0）
      if (!past && textW("12月") > gw - 2) tick = tick.replace("月", "");
      if (!past && textW("12") + textW("12※") > (gw - 2) * 2 && (i - lt.nPast) % 3) tick = "";
      if (tick) g += `<text x="${cx}" y="${pt + ih + 15}" text-anchor="middle" class="pv-ax${b.future ? " lt-future" : ""}">${esc(fitW(tick, Math.max(gw - 2, 28)))}</text>`;
    });
    return { g, vls, foot };
  }
  /** 長期推移の区切りの見出し（横軸の下の 2 段目: 過去の年・今年）と底の線・参照線 */
  function ltGroups(lt) {
    const { cap, o, lm, nPast, pl, pr, pt, ih, W, sepX, yOf } = lt;
    let g = "";
    const midPast = nPast ? (pl + sepX) / 2 : 0, midCur = (sepX || pl) + (W - pr - (sepX || pl)) / 2;
    // 過去の組の名: 入らなければ括弧を外す（「過去の年（年の合計…」と切らない。括弧の中は下の知らせ・棒の札でも分かる）
    const pastWord = cap ? `過去の${LT_SPAN[o.span]}（${LT_SPAN[o.span]}の合計から）` : `過去の${LT_SPAN[o.span]}（月平均）`;
    // それも入らなければ「過去」だけに（「過去の…」と切らない。版 3.188.0）
    const past = [pastWord, `過去の${LT_SPAN[o.span]}`, "過去"].find((x, i) => i === 2 || textW(x, 12, 700) <= sepX - pl - 4);
    if (nPast && lt.heads) g += `<text x="${midPast}" y="${pt + ih + 33}" text-anchor="middle" class="lt-grp">${esc(past)}</text>`;
    if (lt.heads) g += `<text x="${midCur}" y="${pt + ih + 33}" text-anchor="middle" class="lt-grp">${esc(lm.cur.label)}</text>`;
    g += `<line x1="${pl}" x2="${W - pr}" y1="${pt + ih}" y2="${pt + ih}" class="pv-axis"/>` + refLines(yOf, pl, W - pr, pt, pt + ih);
    return g;
  }
  /** 平均線（今年＝緑の破線・過去＝紫の点線）と札 → {g, lines〈上から順。札を描けなかった線は inLegend〉, boxes〈札の枠〉}。
      線はそれぞれの区画の中だけに引き、札は区画の右の端に枠つきで（採点「長期推移」3 回目で決めた H2） */
  function ltAvgLines(lt, vls) {
    const { cap, o, lm, avg, bars, group, showCur, showPast, pl, pr, pt, ih, W, sepX, xOf, bwOf, yOf, vt } = lt;
    let g = "";
    const avgWord = cap ? CAP_UNIT[o.per] : "月平均", yr = LT_SPAN[o.span];
    const lines = [];
    if (showCur) lines.push({ cls: "lt-avg-cur", color: "#1b7a4e", v: avg.cur, text: `${lm.cur.label}の${avgWord}（${avg.curN} か月）`, short: `${lm.cur.label}の${avgWord}`,
      x0: sepX || pl, dash: "8 4", leg: "line-dash" });
    if (showPast) lines.push({ cls: "lt-avg-past", color: "#7658ae", v: avg.past, text: `過去の${avgWord}（${avg.pastLabel}・${avg.years} ${yr}）`, x0: pl, short: `過去の${avgWord}`,
      x1: sepX || W - pr, dash: "3 3", leg: "line-short" });
    // 札の置き場: 線の右の端の上（入らなければ下）。棒と棒の上の数・前の札に重ならない所（どこも重なるなら上）
    //   避ける幅は棒と、棒の上の数の字の広い方（字は棒より広い。採点「設備の実力の入口を 1 つに」（program/docs/SCORING_RECORDS.md の行） の 2 回目: 1536 で 9 月の「8,328.9」の端に札が重なった）
    const vlW = (i) => { const v = vls.find((x) => Math.abs(x.x - xOf(i)) < 0.5); return v ? textW(v.t, AXPX(), 700) / 2 + 2 : 0; };
    const tops = bars.map((b, i) => ({ x0: xOf(i) - Math.max(bwOf(b) / 2, vlW(i)), x1: xOf(i) + Math.max(bwOf(b) / 2, vlW(i)),
      y: (group ? Math.min(...b.vals.map((v) => (v == null ? yOf(0) : yOf(v)))) : b.total ? yOf(b.total) : yOf(0)) - 16 }));
    const boxes = [];
    // 基準線と名前にも乗せない（1280 で「2026年の日量 4.44」の札が「目標 20」の線を隠し、目標の線の札に見えた。版 3.188.0）
    const refAt = (F.refs || []).map((r) => ({ y: yOf(r.value), x: W - pr - 2 - refW(refText(r)) }));
    const onRef = (x1, y0, y1) => refAt.some((r) => (y0 < r.y + 2 && r.y - 2 < y1) || (x1 > r.x && y0 < r.y && r.y - 4 - AXPX() < y1));
    const hits = (x0, x1, y0, y1) => onRef(x1, y0, y1) || tops.some((t) => t.x0 < x1 && x0 < t.x1 && t.y < y1 && y0 < yOf(0)) || boxes.some((b) => b.x0 < x1 && x0 < b.x1 && b.y0 < y1 && y0 < b.y1);
    lines.sort((a, b) => yOf(a.v) - yOf(b.v)).forEach((l) => {
      const y = yOf(l.v), x1 = l.x1 || W - pr, t = `${l.text} ${vt(l.v)}`;
      // 近い 2 本を見分ける: 今年は長い破線・過去は細かい点線（色だけで分けない）
      g += `<line x1="${l.x0}" x2="${x1}" y1="${y}" y2="${y}" stroke="${l.color}" style="--c:${l.color}" stroke-dasharray="${l.dash}" class="lt-avg ${l.cls}"><title>${esc(l.text)}: ${esc(fmt(l.v))}</title></line>`;
      // 札の字: 線の区画（区画の中だけの線は区画）に入らなければ短い名（「過去の月平均 153.76」）、それでも入らなければ 2 段（名前／数）。
      //   採点 2 回目の指摘 1: 1280 で過去の札が狭い過去の区画に入らず、線の無い 2026 年の上に浮いた
      const room = x1 - l.x0 - 14;
      const short = `${l.short} ${vt(l.v)}`, w1 = (x) => textW(x, 11.5, 700) + 14;
      let lab = [t], tw = w1(t);
      if (tw > room) { lab = [short]; tw = w1(short); }
      // 短い名でも区画に入らなければ、札は描かず数を凡例の線の名に（2 段の札にしない。採点「長期推移・設備の実力の残りの指摘」（program/docs/SCORING_RECORDS.md の行） の 1 回目: 1728 の右下で
      //   「過去の直あたり／1.53」が 2 段に折れ、左下は 1 段で、同じ札の形がそろわなかった）
      if (tw > room) { l.inLegend = true; return; }
      tw = Math.min(tw, W - pr - pl - 4);
      const bh = 17;
      // 線のすぐ上・下で、右の端 → 左の端（月の棒の無い所）→ 区画の中。どこも重なるときだけ、もう一段上・下（線から離すと、どの線の札か分からない）
      const ys = [y - bh - 3, y + 3, y - bh - 22, y + 22].map((v) => Math.max(pt - 12, Math.min(pt + ih - bh - 1, v)));
      const order = [x1 - tw - 6, l.x0 + 4];   // 区切りの破線の手前に余白
      const cand = order.map((x) => Math.max(pl + 2, Math.min(W - tw - 2, x)));   // 図の外へ出さない
      // どこも重なるなら、線の区画の中を左から右へ探す
      const scan = [];
      for (let x = Math.max(pl + 2, l.x0 + 4); x <= Math.min(W - tw - 2, x1 - tw - 6); x += 16) scan.push(x);   // 線の区画の中だけ（区画の外に浮かせない）
      const free = ([x, v]) => !hits(x, x + tw, v, v + bh);
      const at = [ys.slice(0, 2), ys.slice(2)].flatMap((q) => [...cand, ...scan].flatMap((x) => q.map((v) => [x, v]))).find(free);
      // どこも重なる（低い図）: 札は描かず、数は凡例の線の名に付ける（札が棒の上の数を隠さない。採点「長期推移・設備の実力の残りの指摘」〈program/docs/SCORING_RECORDS.md の行〉2 回目の 1280 の設備の実力）
      if (!at) { l.inLegend = true; return; }
      const [bx, ly] = at;
      boxes.push({ x0: bx, x1: bx + tw, y0: ly, y1: ly + bh });
      const tx = lab.map((x, k) => `<text x="${bx + tw - 7}" y="${ly + 12.5 + k * 14}" text-anchor="end" class="lt-avgt" fill="${l.color}">${esc(fitW(x, tw - 14, 11.5, 700))}</text>`).join("");
      g += `<rect x="${bx}" y="${ly}" width="${tw}" height="${bh}" rx="4" class="lt-avgbox" stroke="${l.color}" style="--c:${l.color}"/>` + tx;
    });
    return { g, lines, boxes };
  }
  /** 棒の上の数（平均線の後に描く）: 平均線に掛かるなら線の上へ、その先に平均線の札があれば札の上へ */
  function ltValueLabels(lt, lines, boxes, vls) {
    const { gw, pr, W, yOf } = lt;
    let g = "";
    // 棒の上の数が平均線に掛かるなら、数を線の上へ（字の上を線が通らない。採点「長期推移・設備の実力の残りの指摘」（program/docs/SCORING_RECORDS.md の行） の 2 回目: 1536・1280 で「144.4」の上を緑の破線が通った）
    // 棒の上の数: どれかが 1 本の幅に入らなければ、どの棒にも描かない（隣の数と重ねない・一部の棒だけに数があると特別に見える。
    //   版 3.138.0: 直近 5 年で棒が増え、1280 の小さいパネルで「152.3154.79」と重なった。数は棒の札〈マウスを乗せる〉で見える）
    if (vls.some((v) => textW(v.t, AXPX(), 700) > gw - 2)) return g;
    const drawn = lines.map((l) => ({ y: yOf(l.v), x0: l.x0, x1: l.x1 || W - pr }));
    vls.forEach((v) => {
      const hw = textW(v.t, AXPX(), 700) / 2 + 2;
      drawn.forEach((l) => { if (v.x + hw > l.x0 && v.x - hw < l.x1 && v.y - 11 < l.y + 2 && v.y + 3 > l.y - 2) v.y = l.y - 5; });
      // 線の上へ動かした先に平均線の札があれば、札の上へ（数を札に重ねない。採点「設備の実力の入口を 1 つに」（program/docs/SCORING_RECORDS.md の行） の 2 回目: 1536 で 9 月の「8,328.9」が札に重なった）
      boxes.forEach((b) => { if (v.x + hw > b.x0 && v.x - hw < b.x1 && v.y - 11 < b.y1 && v.y + 3 > b.y0) v.y = b.y0 - 4; });
      g += `<text x="${v.x}" y="${v.y}" text-anchor="middle" class="pv-vl lt-vl">${esc(v.t)}</text>`;
    });
    return g;
  }

  /* ================= 内訳を見る ================= */
  /** 積み上げ縦棒・100% 積み上げ: 行の葉ごとの棒を、列の葉（1 つ目の値）か値（足し上げる値が 2 つ以上）で積む。列が 12 を超えたら残りを「その他」に。
      棒の中のラベル（書式 inside。100% は今までどおり数値ラベルで）: 段ごとに、入る高さ・幅なら値（100% は割合） */
  function stackChart(ctx, share, horiz = false) {
    const { m, d, W, H } = ctx, data = dataRows(m).slice(0, 60), j = chartAt(ctx);
    let series;
    if (m.nc && !sumsUp(d.measures[j], true)) return noShare(d.measures[j], "積み上げ", "積み上げ（内訳）は、足し上げる値（件数・ロット数・合計）で描けます。平均・最小・最大は割合にできません。");
    if (m.nc) {
      const cs = m.cols.filter((c) => c.type === "data");
      series = cs.slice(0, 12).map((c, k) => { const nm = m.colName(c); return { name: nm, cp: c.path, mj: j, get: (r) => m.value(r, c, j) || 0, color: cof(nm, CATF ? CATF(nm) : COLORS[(RANK(nm, k) + OFF) % COLORS.length]) }; });
      const kinds = (d.truncated || {}).cols || 0;
      // 答えの列は先頭の種類だけ。来た列だけを足すと、棒の計が隣の表の総計と合わない（版 3.219.0）
      if (kinds > cs.length && sumsUp(d.measures[j], true)) series.push({ name: `その他（${kinds - Math.min(cs.length, 12)}）`,
        get: (r) => (m.value(r, ALL, j) || 0) - cs.slice(0, 12).reduce((a, c) => a + (m.value(r, c, j) || 0), 0), color: REST });
      else if (cs.length > 12) series.push({ name: `その他（${cs.length - 12}）`,
        get: (r) => cs.slice(12).reduce((a, c) => a + Math.max(0, m.value(r, c, j) || 0), 0), color: REST });      // 正と負を差し引くと、無い数になる
    } else {
      const ms = d.measures.map((x, k) => [x, k]).filter(([x]) => sumsUp(x));
      series = (ms.length > 1 && ms.some(([, k]) => k === j) ? ms : [[d.measures[j], j]]).map(([x, k], i) => { const nm = ctx.measName(x);
        return { name: nm, cp: [], mj: k, get: (r) => m.value(r, ALL, k) || 0, color: cof(nm, COLORS[i % COLORS.length]) }; });
    }
    const vals = data.map((r) => series.map((q) => Math.max(0, q.get(r)))), tops = vals.map((v) => v.reduce((a, b) => a + b, 0));
    const names = data.map((r) => catName(m, d, r));
    const max = share ? 1 : topOf(Math.max(0, ...tops)), lo = share ? 0 : lowOf(max);
    const laps = d.measures[j].agg === "lots" && sumsUp(d.measures[j], true) && m.nc && data.some((r, i) => tops[i] > (m.value(r, ALL, j) ?? Infinity) + 0.5);
    const left = m.nc && d.measures[j].agg === "lots" && ((d.truncated || {}).cols || 0) > m.cols.filter((c) => c.type === "data").length;
    // まとめた列の負の値・来なかった列の負の計（ロット数の負の残りは、重なりの分）
    const below = (r) => m.nc && (m.cols.filter((c) => c.type === "data").slice(12).some((c) => m.value(r, c, j) < 0)
      || series.some((q) => q.color === REST && !q.cp && d.measures[j].agg !== "lots" && q.get(r) < -1e-6));
    const why = joinNote([!m.nc && series.length > 1 ? "違う値を足して積んでいます" : "", laps ? LAPS : "", left ? "その他は、出したロットを除いた数です" : "",
      data.some((r) => below(r) || series.some((q) => q.cp && q.get(r) < 0)) ? MINUS : "", !share && tops.some((v) => past(v, max)) ? PAST : "", lo > 0 ? LOW : ""]);
    const note = (series.length < 2 ? `<small class="pv-cnote">［列］に段を入れると積めます</small>` : "") + (why ? `<small class="pv-cnote">${why}</small>` : "")
      + (dataRows(m).length > 60 ? '<small class="pv-cnote">先頭 60 件まで描いています</small>' : "");
    const kindName = `${share ? "100% " : ""}積み上げ${horiz ? "横" : ""}棒グラフ`;
    if (horiz) {
      // 横の積み上げ（版 3.48.0。利用者の要望 2026-10-21 の 3 回目の 2）: 行の段を縦に並べ、内訳を左から右へ積む（名前が長い・項目が多いとき）。
      // 左は名前の字の幅（横棒と同じ決め方）・下に目盛り・右に合計の数
      const longest = Math.max(0, ...names.map((t) => textW(t)));
      const pl = Math.round(Math.max(ctx.compact ? 44 : 80, Math.min(W * 0.4, longest + 16))), pr = share ? pad(ctx, 20, 10) : pad(ctx, 64, 48), pb = 20;
      const rt = pad(ctx, 8, 4), pt = rt + (!share && (F.refs || []).length ? REF_BAND : 0);
      const iw = Math.max(20, W - pl - pr), rh = (H - pt - pb) / Math.max(data.length, 1), bh = Math.max(3, Math.min(44, rh * 0.62));
      const xOf = (v) => pl + iw * Math.max(0, Math.min(1, (v - lo) / (max - lo)));
      let g = "";
      const fv = share ? (v) => `${Math.round(v * 100)}%` : nf;
      (iw >= 220 ? [0, 0.25, 0.5, 0.75, 1] : iw >= 110 ? [0, 0.5, 1] : [0, 1]).forEach((f) => {
        const x = pl + iw * f;
        g += `${F.grid === false ? "" : `<line x1="${x}" x2="${x}" y1="${pt}" y2="${H - pb}" class="pv-grid"/>`}<text x="${x}" y="${H - pb + 14}" text-anchor="${f === 0 ? "start" : f === 1 ? "end" : "middle"}" class="pv-ax">${esc(fv(lo + (max - lo) * f))}</text>`;
      });
      const inside = share ? LBL.top || LBL.inside : LBL.inside;
      data.forEach((r, i) => {
        let base = 0;
        const cy = pt + rh * (i + 0.5), by = cy - bh / 2, sum = tops[i] || 1;
        g += `<text x="${pl - 8}" y="${cy + 4}" text-anchor="end" class="pv-ax">${esc(fitW(names[i], pl - 10))}</text>`;
        series.forEach((q, k) => {
          const raw = vals[i][k], v = share ? raw / sum : raw; if (!raw) return;
          const x0 = xOf(base), x1 = xOf(base + v);
          g += `<rect x="${x0}" y="${by}" width="${Math.max(0, x1 - x0)}" height="${bh}" fill="${q.color}" opacity=".9"${q.cp ? drA(r.path, q.cp, q.mj) : ""}><title>${esc(m.rowName(r))} / ${esc(q.name)}: ${esc(fmt(raw))}（${pct(raw / sum)}・計 ${esc(fmt(tops[i]))}）</title></rect>`;
          const t = share ? pct(raw / sum) : lf(raw);
          if (inside && bh >= 12 && x1 - x0 >= textW(t) + 6) g += `<text x="${(x0 + x1) / 2}" y="${cy + 4}" text-anchor="middle" class="pv-vl${q.color === REST ? "" : " pv-in"}">${esc(t)}</text>`;
          base += v;
        });
        if (!share && tops[i] && (LBL.top || series.length > 1)) g += `<text x="${xOf(tops[i]) + 5}" y="${cy + 4}" class="${LBL.top ? "pv-vl" : "pv-ax"}">${esc(lf(tops[i]))}</text>`;
      });
      g += `<line x1="${pl}" x2="${pl}" y1="${pt}" y2="${H - pb}" class="pv-axis"/>` + (share ? "" : refLinesX(xOf, rt, H - pb, pl, pl + iw));
      return { svg: svgOf(W, H, g, kindName), legend: legendHtml(series.map((q) => [q.name, q.color, "bar"])) + note, note: ctx.compact ? why : "", reach: share ? null : tops };
    }
    const pl = pad(ctx, 60, 44), pr = pad(ctx, 20, 10), pt = LBL.top ? 22 : 12, iw = W - pl - pr, cat = catAxis(names, iw, H, ctx);
    const pb = pad(ctx, 56, 30) + cat.extra, ih = H - pt - pb, gw = iw / Math.max(data.length, 1), bw = Math.max(4, Math.min(56, gw * 0.72));
    const yOf = (v) => pt + ih * (1 - Math.max(0, Math.min(1, (v - lo) / (max - lo))));
    let g = axisY(pl, pt, ih, max, false, W + 36, MUTED, share ? (v) => `${Math.round(v * 100)}%` : nf, lo);
    const inside = share ? LBL.top || LBL.inside : LBL.inside;
    data.forEach((r, i) => {
      let base = 0;
      const cx = pl + gw * (i + 0.5), sum = tops[i] || 1;
      series.forEach((q, k) => {
        const raw = vals[i][k], v = share ? raw / sum : raw; if (!raw) return;
        const y1 = yOf(base + v), y0 = yOf(base);
        g += `<rect x="${cx - bw / 2}" y="${y1}" width="${bw}" height="${Math.max(0, y0 - y1)}" fill="${q.color}" opacity=".9"${q.cp ? drA(r.path, q.cp, q.mj) : ""}><title>${esc(m.rowName(r))} / ${esc(q.name)}: ${esc(fmt(raw))}（${pct(raw / sum)}・計 ${esc(fmt(tops[i]))}）</title></rect>`;
        const t = share ? pct(raw / sum) : lf(raw);
        if (inside && y0 - y1 >= 13 && bw >= t.length * 6.2 + 2) g += `<text x="${cx}" y="${(y0 + y1) / 2 + 4}" text-anchor="middle" class="pv-vl${q.color === REST ? "" : " pv-in"}">${esc(t)}</text>`;
        base += v;
      });
      if (LBL.top && !share && tops[i]) g += `<text x="${cx}" y="${yOf(tops[i]) - 4}" text-anchor="middle" class="pv-vl">${esc(lf(tops[i]))}</text>`;
      if (i % cat.every === 0) g += cat.text(i, cx, H - pb + 16);
    });
    g += `<line x1="${pl}" x2="${W - pr}" y1="${pt + ih}" y2="${pt + ih}" class="pv-axis"/>` + (share ? "" : refLines(yOf, pl, W - pr, pt, pt + ih));
    return { svg: svgOf(W, H, g, kindName), legend: legendHtml(series.map((q) => [q.name, q.color, "bar"])) + note, note: ctx.compact ? why : "", reach: share ? null : tops };
  }
  /** 割合の形の、大きい順の残り: most を超える分を「その他」の 1 つにまとめる（計は全部の行の計のまま） */
  /** 割合・内訳にできる値か: 足し上げる値で、表し方（累計・前との差など）を当てていない（足して全体になるのは総計・列の計に対する % だけ。版 3.219.0） */
  // 割る数の名前（割った値は、行ごとに割る数が違うので足せない）。別のデータと合わせた計算（率・差など）の式の［ ］は、割る数でなく元の数の名前
  const perOf = (x) => (x.role === "calc" ? "" : x.per || (/[[［]([^\]］]+)[\]］]/.exec(x.expr || "") || [])[1] || "");
  /** 足して全体になる値か。across … 列の段を 1 本に積むか（「行の計に対する %」は 1 本の中で足せて、「列の計に対する %」は分母が違うので足せない） */
  const sumsUp = (x, across = false) => ADDITIVE.has(x.agg) && !perOf(x) && ["", "pct_total", across ? "pct_row" : "pct_col"].includes(x.show || "");
  const noSumName = (x) => (x.role === "calc" ? "計算（率・差など）の値" : perOf(x) ? "割った値" : ADDITIVE.has(x.agg) ? `表し方「${(SHOWS.find((q) => q[0] === x.show) || ["", ""])[1]}」の値` : "平均など");
  const noShare = (x, name, text) => (perOf(x) ? empty(`${name}（内訳）は、「${perOf(x)}」で割った値では描けません（足しても全体になりません）。`)
    : ADDITIVE.has(x.agg) ? empty(`${name}（内訳）は、${noSumName(x)}では描けません（足しても全体になりません）。`) : noSum(x, name, text));
  /** 図の数の計が、表の数と違うわけ（重なりを含むロット数・描けない負の値）。total … 描いた数の計（版 3.219.0） */
  const LOW = "軸の最小より下は描いていません";      // 積み上げは、下の種類が隠れる
  const PAST = "軸の範囲を超える棒は途中まで", past = (v, top) => v > top + Math.abs(top) * 1e-3;      // 書式で決めた軸の範囲を、棒が超えた
  const LAPS = "ロット数は重なりを含みます", MINUS = "0 より小さい値は描いていません";
  function untold({ m, d }, j, total, minus, came = 0) {
    const w = m.value(ALL, ALL, j), x = d.measures[j], few = x.agg === "lots" && kindsOf(d, came) > came;
    const below = !few && sumsUp(x) && kindsOf(d, came) > came && typeof w === "number" && total - w > Math.abs(w) * 1e-9 + 1e-6;      // 来なかった行の計が負
    return [x.agg === "lots" && !x.show && typeof w === "number" && total > w + 0.5 ? `${LAPS}・重複なしは ${fmt(w)}` : "",
      few ? "行が多く、下位の分は実際より少なめです" : "", minus || below ? MINUS : ""];
  }
  /** 行の種類の本当の数（答えに来るのは 2,000 まで。n … 来た行の数） */
  const kindsOf = (d, n) => (n >= 2000 ? Math.max(n, (d.truncated || {}).rows || 0) : n);
  /** 行の種類が多すぎて答えに来なかった分（窓の答えは 2,000 種類まで）: 総計から来た行の計を引いた残りと種類の数。上位 n を決めた図には入れない */
  function unseen({ m, d }, j, n, sum, signed = false) {
    const kinds = kindsOf(d, n), v = (m.value(ALL, ALL, j) || 0) - sum;      // signed … 負の残りも返す（ウォーターフォール図。ロット数の負の残りは重なりの分）
    return sumsUp(d.measures[j]) && kinds > n && (v > Math.abs(sum) * 1e-9 + 1e-6 || (signed && v < 0 && d.measures[j].agg !== "lots")) ? { v, n: kinds - n } : null;
  }
  /** 行の種類が多くて切れた答えから、大きい順に選んだとき（来なかった種類に、もっと大きい物があるかもしれない。版 3.219.0） */
  const picked = ({ m, d }) => { const n = dataRows(m).length; return kindsOf(d, n) > n ? `大きい順は、並びの先頭 ${fmt(n)} 種類の中から` : ""; };
  const joinNote = (xs) => xs.filter(Boolean).join("・");
  /** ツリーマップの四角 1 つに要る広さ（これより狭い分は「その他」へ。段が 1 つなら字が短い）に入る数（版 3.219.0） */
  const tileFit = (xs, total, W, H, need) => { const k = xs.findIndex((x) => (x.v / total) * W * H < need); return (k < 0 ? xs.length : k) + 1; };
  function tail(xs, most, more = null) {
    if (xs.length <= most && !more) return xs;
    const rest = xs.slice(most - 1);
    return [...xs.slice(0, most - 1), { name: `その他（${rest.length + (more ? more.n : 0)} 件）`, v: rest.reduce((a, x) => a + x.v, 0) + (more ? more.v : 0), rest: true }];
  }
  /** ドーナツ: 行の葉の割合（グラフにする値・列は全体）。大きい順に 9 つ＋その他。真ん中に合計 */
  function donutChart(ctx) {
    const { m, d, W, H } = ctx, j = chartAt(ctx);
    if (!sumsUp(d.measures[j])) return noShare(d.measures[j], "ドーナツ", "ドーナツ（内訳）は、足し上げる値（件数・ロット数・合計）で描けます。平均・最小・最大は割合にできません。");
    const own = dataRows(m).map((r) => ({ name: m.rowName(r), v: m.value(r, ALL, j) || 0, path: r.path }));
    let items = own.filter((x) => x.v > 0).sort((a, b) => b.v - a.v);
    if (!items.length) return empty("割合にできる値（0 より大きい値）がありません。");
    const sum = items.reduce((a, x) => a + x.v, 0), more = unseen(ctx, j, own.length, sum), total = sum + (more ? more.v : 0);
    const why = joinNote([...untold(ctx, j, total, own.some((x) => x.v < 0), own.length), picked(ctx)]);
    // 小さなパネルでは、右の一覧に入る数まで分け、残りは「その他」1 つに（前は下の行が黙って切れた。版 3.219.0）
    items = tail(items, ctx.compact ? Math.max(2, Math.min(10, Math.floor(H / 17))) : 10, more);
    const R = ctx.compact ? Math.max(20, Math.min(H / 2 - 6, W / 2 - 8, 160)) : Math.min(H / 2 - 12, 140), r0 = R * 0.58, cx = R + pad(ctx, 24, 8), cy = H / 2, w = cx + R + pad(ctx, 24, 8);
    let a = -Math.PI / 2, g = "";
    items.forEach((x, i) => {
      x.color = x.rest ? REST : cof(x.name, ctx.rowColor ? ctx.rowColor(x.name) : COLORS[i % COLORS.length]);
      const da = (x.v / total) * Math.PI * 2, b = a + da, big = da > Math.PI ? 1 : 0;
      const p = (rad, ang) => `${(cx + rad * Math.cos(ang)).toFixed(2)},${(cy + rad * Math.sin(ang)).toFixed(2)}`;
      const path = items.length === 1 ? `M${p(R, 0)}A${R},${R} 0 1 1 ${p(R, Math.PI)}A${R},${R} 0 1 1 ${p(R, 0)}M${p(r0, 0)}A${r0},${r0} 0 1 0 ${p(r0, Math.PI)}A${r0},${r0} 0 1 0 ${p(r0, 0)}Z`
        : `M${p(R, a)}A${R},${R} 0 ${big} 1 ${p(R, b)}L${p(r0, b)}A${r0},${r0} 0 ${big} 0 ${p(r0, a)}Z`;
      g += `<path d="${path}" fill="${x.color}" stroke="#fff" stroke-width="1.5" fill-rule="evenodd"${x.rest ? "" : drA(x.path, [], j)}><title>${esc(x.name)}: ${esc(fmt(x.v))}（${pct(x.v / total)}）</title></path>`;
      if (da > 0.32) { const mid = (a + b) / 2, rr = (R + r0) / 2; g += `<text x="${cx + rr * Math.cos(mid)}" y="${cy + rr * Math.sin(mid) + 4}" text-anchor="middle" class="pv-dl">${pct(x.v / total)}</text>`; }
      a = b;
    });
    g += `<text x="${cx}" y="${cy - 4}" text-anchor="middle" class="pv-dtot">${esc(nf(total))}</text><text x="${cx}" y="${cy + 16}" text-anchor="middle" class="pv-ax">${esc(fitW(ctx.measName(d.measures[j]), Math.max(40, (Math.min(H / 2 - 6, w / 2 - 8, 160) - 18) * 2 - textW("の計"))))}の計</text>`;
    const side = `<div class="pv-dlist">${items.map((x) => `<div><i style="--c:${x.color}"></i><span title="${esc(x.name)}">${esc(x.name)}</span><b>${esc(fmt(x.v))}</b><small>${pct(x.v / total)}</small></div>`).join("")}</div>`;
    return { svg: svgOf(w, H, g, "ドーナツグラフ"), legend: `<small class="pv-cnote">大きい順${items.some((x) => x.rest) ? "・10 位から下は「その他」" : ""}・合計 ${esc(fmt(total))}${why ? `・${esc(why)}` : ""}</small>`,
      side, note: ctx.compact ? why : "" };
  }

  /* ================= ばらつきを見る ================= */
  const TOO_FINE = "区間が細かすぎて描けません。区間の幅を広げてください。";
  /** 値の縦軸の範囲（箱ひげ・バイオリン・散布図）: 並べた図では全部の図でそろえ（ctx.extent）、基準線も入れる。
      i … 組の番号（0 が縦・1 が横） */
  function spanOf(ctx, lo, hi, i = 0) {
    const e = ctx.extent || [], rs = i ? [] : (F.refs || []).map((r) => +r.value || 0);
    return niceRange(Math.min(e[2 * i] ?? lo, ...rs), Math.max(e[2 * i + 1] ?? hi, ...rs));
  }
  /** 箱ひげ・バイオリンの説明の字 */
  const boxTip = (name, b) => [`${name}（${fmt(b.n)} 件）`, `最大 ${fmt(b.max)}`, `75% ${fmt(b.q3)}`, `中央値 ${fmt(b.median)}`, `25% ${fmt(b.q1)}`,
    `最小 ${fmt(b.min)}`, `平均 ${fmt(b.mean)}`, ...(b.outN ? [`外れ値 ${fmt(b.outN)} 件`] : [])].join("\n");
  /** ヒストグラム: 行の 1 段目が区間の列のとき。区間の幅を変えられ、横に傾向の数（平均・ばらつき・四分位） */
  function histChart(ctx) {
    const { m, d, s, W, H } = ctx, b = (d.bins || [])[0], x0 = d.dims.rows[0];
    if (!b || !x0 || x0.part !== "bin") return empty("ヒストグラムは、行の 1 段目を数のカラムの「区間」にすると描けます（グラフの形でヒストグラムを選ぶか、数のカラムの［行］を押して、まとめ方を「区間」に）。");
    // 行の段が 2 つ以上でも、区間ごとの計を 1 回だけ数える（前は下の段の最後の値で上書きした。版 3.220.0）
    const data = [...new Set(m.rows.filter((r) => r.type === "data" && r.path[0] !== "").map((r) => r.path[0]))].map((k) => ({ path: [k] }));
    const sw = sideW(ctx), w = W - sw, pl = pad(ctx, 56, 44), pr = 16, pt = LBL.top ? 22 : 12, pb = pad(ctx, 44, 28), iw = w - pl - pr, ih = H - pt - pb;
    const lo = b.origin, nb = Math.max(1, Math.floor((b.max - lo) / b.width + 1e-9) + 1);      // 最大の値の入る区間まで（前は空の区間が右に 1 つ出た）
    if (nb > iw) return empty(TOO_FINE);
    const counts = new Array(nb).fill(0), paths = [];
    data.forEach((r) => { const k = Math.round((Number(r.path[0]) - lo) / b.width); if (k >= 0 && k < nb) { counts[k] = m.value(r, ALL, 0) || 0; paths[k] = r.path; } });
    const max = F.ymax > 0 ? F.ymax : niceMax(Math.max(counts.every(Number.isInteger) ? 1 : 0, ...counts) || 1), bw = iw / nb;
    let g = axisY(pl, pt, ih, max, false, w + 40);
    const thin = thinOf(counts, bw);
    counts.forEach((v, i) => {
      const h = ih * Math.min(1, v / max);
      g += `<rect x="${pl + bw * i + 0.5}" y="${pt + ih - h}" width="${Math.max(1, bw - 1)}" height="${h}" fill="${cof(ctx.label(b.column), COLORS[2])}"${v ? drA(paths[i], [], 0) : ""}><title>${esc(fmt(lo + b.width * i))}〜${esc(fmt(lo + b.width * (i + 1)))}: ${esc(fmt(v))}</title></rect>`;
      if (LBL.top && v && i % thin === 0) g += `<text x="${pl + bw * (i + 0.5)}" y="${pt + ih - h - 4}" text-anchor="middle" class="pv-vl">${esc(nf(v))}</text>`;
    });
    const every = Math.max(1, Math.ceil(nb / Math.max(4, Math.floor(iw / 60))));
    for (let i = 0; i <= nb; i += every) g += `<text x="${pl + bw * i}" y="${H - pb + 16}" text-anchor="middle" class="pv-ax">${esc(nf(lo + b.width * i))}</text>`;
    const st0 = ctx.many ? null : (d.stats || {})[b.column];      // 並べた図には出さない（平均は全部の設備の物。版 3.220.0）
    if (st0 && st0.n) {   // 平均（縦の点線）と ±1σ の帯
      const xv = (v) => pl + iw * (v - lo) / (b.width * nb);
      g += `<rect x="${xv(st0.mean - st0.sd)}" y="${pt}" width="${Math.max(0, xv(st0.mean + st0.sd) - xv(st0.mean - st0.sd))}" height="${ih}" fill="#2f7d78" opacity=".08"/>`
        + `<line x1="${xv(st0.mean)}" x2="${xv(st0.mean)}" y1="${pt}" y2="${pt + ih}" stroke="#2f7d78" stroke-width="2" stroke-dasharray="4 3"><title>平均 ${esc(fmt(st0.mean))}</title></line>`;
    }
    g += `<line x1="${pl}" x2="${w - pr}" y1="${pt + ih}" y2="${pt + ih}" class="pv-axis"/>` + refLinesX((v) => pl + iw * (v - lo) / (b.width * nb), pt, pt + ih, pl, pl + iw);
    const row = (k, v) => `<tr><th>${k}</th><td>${esc(fmt(v))}</td></tr>`;
    const side = `<div class="pv-stats"><b>${esc(ctx.label(b.column))} の傾向</b>`
      + (st0 ? `<table>${row("件数", st0.n)}${row("平均", st0.mean)}${row("標準偏差", st0.sd)}${row("最小", st0.min)}${row("25%", st0.q1)}${row("中央値", st0.median)}${row("75%", st0.q3)}${row("最大", st0.max)}</table>` : "<p>数に読める値がありません</p>")
      + `<label class="pv-binw">区間の幅<input type="number" min="0" step="any" value="${b.width}" data-pv-binw aria-label="区間の幅"><small>${b.auto ? "自動で決めた幅" : "決めた幅"}</small></label>`
      + `<button type="button" class="pv-link" data-pv-binauto${b.auto ? " disabled" : ""}>幅を自動に戻す</button>`
      + '<small class="pv-cnote">緑の点線は平均、淡い帯は平均±標準偏差</small></div>';
    const say = st0 && st0.n ? joinNote([`平均 ${fmt(st0.mean)}（点線）`, `標準偏差 ${fmt(st0.sd)}（淡い帯は平均±標準偏差）`, `${fmt(st0.n)} 件`]) : "",
      over = counts.some((v) => past(v, max)) ? PAST : "",
      off = (F.refs || []).some((r) => r.value < lo || r.value > lo + b.width * nb) ? "範囲の外の基準線は描いていません" : "", minus = counts.some((v) => v < 0) ? MINUS : "",
      blank = m.value({ path: [""] }, ALL, 0) ? "（空欄）は棒に入れていません" : "";
    return { svg: svgOf(w, H, g, "ヒストグラム"), legend: "", side, note: ctx.compact ? joinNote([over, minus, off, blank, say]) : "" };
  }
  /** 箱ひげ図・バイオリンの 1 つずつ: 名前（説明の字と色を決める名前）・tag … 横軸の字（日付は短く）・行の鍵・b … 数の分かれ方 */
  const RAW = "値の計算・表し方は図に当てません", NO_DAYS = "描いた日に値がありません";
  /** 四分位・ひげ・濃さは元の数から数えるので、値の計算も表し方も当たらない（版 3.220.0 から断る） */
  const rawNote = (d) => (d.measures.some((x) => x.column === d.box && (x.expr || x.show)) ? RAW : "");
  const noBox = (ctx, d) => empty((d.boxes || []).length ? NO_DAYS : `「${esc(ctx.label(d.box))}」に数に読める値がありません。`);
  /** 箱とひげの端: 行が少ないと、間を埋めた 75% が、外れ値を除いた最大より大きいことがある（25% と最小も） */
  const boxEnds = (b) => [Math.min(b.lo, b.q1, ...b.out), Math.max(b.hi, b.q3, ...b.out)];
  function boxItems(m, d) {
    const byKey = new Map((d.boxes || []).map((b) => [b.r.join(SEP), b]));
    return dataRows(m).map((r) => ({ name: m.rowName(r), tag: catName(m, d, r), path: r.path, b: byKey.get(r.path.join(SEP)) })).filter((x) => x.b || d.even).slice(0, 40);
  }
  /** 箱ひげ図: 行の葉ごとの数の列の分かれ方（サーバーの boxes: 四分位・ひげ・外れ値）。箱＝25〜75%・太線＝中央値・◆＝平均 */
  function boxChart(ctx) {
    const { m, d, s, W, H } = ctx;
    if (!d.box) return empty("箱ひげ図は、値に数のカラム（平均など）を入れると、行の段ごとのその数の分かれ方を描けます。");
    const items = boxItems(m, d), full = items.filter((x) => x.b);
    if (!full.length) return noBox(ctx, d);
    const pl = pad(ctx, 60, 44), pr = pad(ctx, 20, 10), pt = LBL.top ? 20 : 12, iw0 = W - pl - pr, cat = catAxis(items.map((x) => x.tag), iw0, H, ctx);
    const pb = pad(ctx, 56, 30) + cat.extra, iw = iw0, ih = H - pt - pb, gw = iw / items.length, bw = Math.max(8, Math.min(46, gw * 0.55));
    const reach = [Math.min(...full.map((x) => boxEnds(x.b)[0])), Math.max(...full.map((x) => boxEnds(x.b)[1]))];
    const r = rangeFix(spanOf(ctx, ...reach));
    const y = (v) => pt + ih * (1 - (v - r.lo) / (r.hi - r.lo));
    let g = axisRange(r, pl, W - pr, y) + refLines(y, pl, W - pr, pt, pt + ih);
    items.forEach((x, i) => {
      const b = x.b, cx = pl + gw * (i + 0.5);
      if (i % cat.every === 0) g += cat.text(i, cx, H - pb + 16);
      if (!b) return;
      const tip = boxTip(x.name, b), wh = (on, x1, x2, y1, y2) => (on ? `<line x1="${x1}" x2="${x2}" y1="${y(y1)}" y2="${y(y2)}" class="pv-wh"/>` : ""),
        up = b.hi >= b.q3, dn = b.lo <= b.q1;      // 箱の外へ出るひげだけ
      g += `<g${drA(x.path, [], chartAt(ctx))}><title>${esc(tip)}</title>`
        + wh(up, cx, cx, b.hi, b.q3) + wh(dn, cx, cx, b.q1, b.lo)
        + wh(up, cx - bw / 4, cx + bw / 4, b.hi, b.hi) + wh(dn, cx - bw / 4, cx + bw / 4, b.lo, b.lo)
        + `<rect x="${cx - bw / 2}" y="${y(b.q3)}" width="${bw}" height="${Math.max(1, y(b.q1) - y(b.q3))}" fill="${cof(x.name, COLORS[2])}" fill-opacity=".18" stroke="${cof(x.name, COLORS[2])}" stroke-width="1.5" rx="2"/>`
        + `<line x1="${cx - bw / 2}" x2="${cx + bw / 2}" y1="${y(b.median)}" y2="${y(b.median)}" stroke="${cof(x.name, COLORS[2])}" stroke-width="3"/>`
        + `<path d="M${cx},${y(b.mean) - 4.5}l4.5,4.5l-4.5,4.5l-4.5,-4.5z" fill="${COLORS[0]}"/></g>`;
      b.out.forEach((v) => { g += `<circle cx="${cx}" cy="${y(v)}" r="2.6" fill="#fff" stroke="${ALERT}" stroke-width="1.4"><title>${esc(x.name)}: 外れ値 ${esc(fmt(v))}</title></circle>`; });
      if (LBL.top || LBL.inside) g += `<text x="${cx + bw / 2 + 3}" y="${y(b.median) + 4}" class="pv-vl">${esc(lf(b.median))}</text>`;
    });
    g += `<line x1="${pl}" x2="${W - pr}" y1="${pt + ih}" y2="${pt + ih}" class="pv-axis"/>`;
    return { svg: svgOf(W, H, g, "箱ひげ図"), legend: `<span class="pv-legend"><span><b>${esc(ctx.label(d.box))}</b> の分かれ方</span></span><small class="pv-cnote">箱＝25〜75%・太線＝中央値・◆＝平均・ひげ＝箱の幅の 1.5 倍の内側の端・○＝外れ値${dataRows(m).length > 40 ? "・先頭 40 件まで" : ""}${rawNote(d) && `・${RAW}`}</small>`,
      reach, note: ctx.compact ? joinNote([rawNote(d), "箱＝25〜75%・太線＝中央値・◆＝平均・○＝外れ値", full.some((x) => x.b.outN > x.b.out.length) ? "外れ値が多い箱は、遠い方から一部を描く" : ""]) : "" };
  }

  /* ================= 関係を見る ================= */
  /** ヒートマップ: 行の葉 × 列の葉の値（グラフにする値）を色の濃さで。字が入る幅なら数も */
  function heatChart(ctx) {
    const { m, d, s, W } = ctx, j = chartAt(ctx), rows = dataRows(m).slice(0, 80), allCols = m.nc ? m.cols.filter((c) => c.type === "data") : [ALL];
    // 詰めた形: 名前の字の幅だけ左を空け、行の高さをパネルの高さで割る（パネルに収める）
    const longest = Math.max(0, ...rows.map((r) => textW(catName(m, d, r))));        // 名前の字の幅を測る（日付は短く）
    const pl = Math.round(Math.max(ctx.compact ? 40 : 90, Math.min(W * 0.35, longest + 16))), pt = ctx.compact ? 26 : 46;
    // 入る列だけを描き、切ったことを言う（前は右の端の外へ黙ってはみ出した。版 3.220.0）。日付は新しい方を残す
    const most = Math.min(40, Math.max(1, Math.floor((W - pl - 10) / (ctx.compact ? 14 : 18)))), 
      newer = allCols.length > most && !(d.truncated || {}).cols && isTimeDim(d.dims.cols[0]);
    const cols = newer ? allCols.slice(-most) : allCols.slice(0, most), 
      less = allCols.length > most ? `列は${newer ? "新しい方の" : "先頭の"} ${most} / ${allCols.length}` : "";
    const vals = rows.map((r) => cols.map((c) => m.value(r, c, j)));
    // 空欄のまとまりは濃さの端に入れない（1 行だけ桁違いに大きいと、ほかの升がどれも同じ淡い色になった。版 3.220.0）
    const all = vals.flatMap((vs, i) => vs.map((v, k) => ({ v, ok: ![...rows[i].path, ...(m.nc ? cols[k].path : [])].includes("") }))).filter((x) => x.v != null);
    const flat = (all.some((x) => x.ok) ? all.filter((x) => x.ok) : all).map((x) => x.v), ex = ctx.extent || [];
    // 足し上げない値（平均など）は、いちばん小さい値から塗る（0 から塗ると、どの升も同じ濃さに見えた。版 3.220.0）
    const lo = Math.min(...(sumsUp(d.measures[j]) ? [0] : []), ...(ex.length ? [ex[0]] : flat)), hi = Math.max(ex.length ? ex[1] : -Infinity, ...flat, lo),
      deep = (v) => (hi > lo ? Math.max(0, Math.min(1, (v - lo) / (hi - lo))) : 0.5);
    const blank = all.some((x) => x.v > hi || x.v < lo) ? "（空欄）は濃さの物差しの外" : "";
    const cw = Math.max(ctx.compact ? 14 : 18, Math.min(88, (W - pl - 10) / cols.length));
    const ch = ctx.compact ? Math.max(10, Math.min(30, (ctx.H - pt - 6) / Math.max(rows.length, 1))) : rows.length > 40 ? 18 : 24;
    const H = ctx.compact ? ctx.H : pt + ch * rows.length + 8, w = pl + cw * cols.length + 10;
    const color = (v) => { const t = deep(v); return `hsl(174 ${Math.round(30 + 32 * t)}% ${Math.round(96 - 66 * t)}%)`; };
    let g = "";
    cols.forEach((c, k) => {
      const name = m.nc ? m.colName(c) : ctx.measName(d.measures[j]), cx = pl + cw * (k + 0.5);
      g += cw < 46 ? `<text transform="translate(${cx + 3},${pt - 6}) rotate(-45)" class="pv-ax">${esc(fitW(name, Math.min((pt - 8) / 0.707, (W - cx) / 0.707 - 4)))}</text>` : `<text x="${cx}" y="${pt - 8}" text-anchor="middle" class="pv-ax">${esc(fitW(name, cw - 6))}</text>`;
    });
    rows.forEach((r, i) => {
      const y0 = pt + ch * i;
      g += `<text x="${pl - 8}" y="${y0 + ch / 2 + 4}" text-anchor="end" class="pv-ax">${esc(fitW(catName(m, d, r), pl - 10))}</text>`;
      cols.forEach((c, k) => {
        const v = vals[i][k], x0 = pl + cw * k, t = v == null ? 0 : deep(v);
        g += `<rect x="${x0 + 0.5}" y="${y0 + 0.5}" width="${cw - 1}" height="${ch - 1}" rx="2" fill="${v == null ? "#f3f5f7" : color(v)}"${v == null ? "" : drA(r.path, m.nc ? c.path : [], j)}><title>${esc(m.rowName(r))}${m.nc ? ` / ${esc(m.colName(c))}` : ""}: ${esc(v == null ? "なし" : fmt(v))}</title></rect>`;
        if (v != null && (LBL.top || LBL.inside || cw >= 40) && cw >= 30 && ch >= 14) g += `<text x="${x0 + cw / 2}" y="${y0 + ch / 2 + 4}" text-anchor="middle" class="pv-hv${t > 0.55 ? " is-dark" : ""}">${esc(nf(v))}</text>`;
      });
    });
    const legend = `<span class="pv-legend"><span>${esc(ctx.measName(d.measures[j]))}</span><span class="pv-ramp" style="--a:${color(lo)};--b:${color(hi)}"><small>${esc(nf(lo))}</small><i></i><small>${esc(nf(hi))}</small></span></span>`
      + (m.nc ? "" : '<small class="pv-cnote">［列］に段を入れると、行×列の表になります</small>') + (dataRows(m).length > 80 ? '<small class="pv-cnote">先頭 80 行まで描いています</small>' : "") + (less || blank ? `<small class="pv-cnote">${joinNote([less, blank])}</small>` : "");
    return { svg: svgOf(w, H, g, "ヒートマップ"), legend, reach: flat.length ? [Math.min(...flat), Math.max(...flat)] : null, note: ctx.compact ? joinNote([less, blank]) : "" };
  }
  /** 散布図: 行の葉ごとに、1 つ目の値を横・2 つ目の値を縦にした点。最小二乗の直線と相関係数 */
  function scatterChart(ctx) {
    const { m, d, s, W, H } = ctx;
    if (d.measures.length < 2) return empty("散布図は、値を 2 つ入れると描けます（1 つ目＝横・2 つ目＝縦。行の葉ごとに 1 点）。");
    const pts = dataRows(m).map((r) => ({ r, x: m.value(r, ALL, 0), y: m.value(r, ALL, 1) })).filter((p) => p.x != null && p.y != null);
    if (pts.length < 2) return empty("両方の値がある点が 2 つ未満です。");
    const sw = sideW(ctx), w = W - sw, pl = pad(ctx, 64, 48), pr = 18, pt = 14, pb = pad(ctx, 48, 40), iw = w - pl - pr, ih = H - pt - pb;
    const reach = ["y", "x"].flatMap((k) => [Math.min(...pts.map((p) => p[k])), Math.max(...pts.map((p) => p[k]))]);
    const rx = spanOf(ctx, reach[2], reach[3], 1), ry = rangeFix(spanOf(ctx, reach[0], reach[1]));
    const X = (v) => pl + iw * (v - rx.lo) / (rx.hi - rx.lo), Y = (v) => pt + ih * (1 - (v - ry.lo) / (ry.hi - ry.lo));
    let g = axisRange(ry, pl, w - pr, Y) + refLines(Y, pl, w - pr, pt, pt + ih);
    rx.ticks.forEach((t) => { g += `<line x1="${X(t)}" x2="${X(t)}" y1="${pt}" y2="${pt + ih}" class="pv-grid"/><text x="${X(t)}" y="${pt + ih + 16}" text-anchor="middle" class="pv-ax">${esc(nf(t))}</text>`; });
    const n = pts.length, mx = pts.reduce((a, p) => a + p.x, 0) / n, my = pts.reduce((a, p) => a + p.y, 0) / n;
    // 値が全部同じなら 0（平均の丸めの分だけ残り、意味の無い直線が出た。版 3.220.0）
    const flat = (k, v) => (v <= n * (Math.max(...pts.map((p) => Math.abs(p[k]))) * 1e-12) ** 2 ? 0 : v);
    const sxx = flat("x", pts.reduce((a, p) => a + (p.x - mx) ** 2, 0)), syy = flat("y", pts.reduce((a, p) => a + (p.y - my) ** 2, 0)), sxy = pts.reduce((a, p) => a + (p.x - mx) * (p.y - my), 0);
    const slope = sxx ? sxy / sxx : 0, icpt = my - slope * mx, r = n > 2 && sxx && syy ? sxy / Math.sqrt(sxx * syy) : 0;
    const told = n > 2 && sxx > 0 && syy > 0, all = (d.truncated || {}).rows;      // 点が 2 つだけか、どちらかの値が全部同じなら、相関は言わない（版 3.220.0）
    pts.forEach((p) => { g += `<circle cx="${X(p.x)}" cy="${Y(p.y)}" r="3.4" fill="${COLORS[2]}" fill-opacity=".55" stroke="${COLORS[2]}" stroke-width="1"${drA(p.r.path, [], 0)}><title>${esc(m.rowName(p.r))}: ${esc(fmt(p.x))}, ${esc(fmt(p.y))}</title></circle>`; });
    if ((LBL.top || LBL.inside) && n <= 60) g += freeLabels(pts.map((p) => ({ x: X(p.x), y: Y(p.y), r: 3.4, text: clip(catName(m, d, p.r), 10) })), w, H);
    if (sxx && n >= 3) {
      const ya = Math.max(ry.lo, Math.min(ry.hi, icpt + slope * rx.lo)), yb = Math.max(ry.lo, Math.min(ry.hi, icpt + slope * rx.hi));
      const xa = slope ? (ya - icpt) / slope : rx.lo, xb = slope ? (yb - icpt) / slope : rx.hi;
      g += `<line x1="${X(xa)}" y1="${Y(ya)}" x2="${X(xb)}" y2="${Y(yb)}" stroke="${ALERT}" stroke-width="1.8" stroke-dasharray="6 4"><title>y = ${fmt(slope)} x ${icpt < 0 ? "−" : "＋"} ${fmt(Math.abs(icpt))}</title></line>`;
    }
    const xn = ctx.measName(d.measures[0]), yn = ctx.measName(d.measures[1]);
    g += `<text x="${pl + iw / 2}" y="${H - 8}" text-anchor="middle" class="pv-axn">${esc(xn)} →</text><text transform="translate(14,${pt + ih / 2}) rotate(-90)" text-anchor="middle" class="pv-axn">${esc(yn)} →</text>`;
    const strength = Math.abs(r) >= 0.7 ? "強い" : Math.abs(r) >= 0.4 ? "中くらいの" : Math.abs(r) >= 0.2 ? "弱い" : "ほとんど無い";
    const word = `${strength}${Math.abs(r) >= 0.2 ? (r > 0 ? "正の" : "負の") : ""}相関`;
    if (ctx.many && told) g += `<text x="${w - pr}" y="11" text-anchor="end" class="pv-vl">r = ${fmt(Math.round(r * 1000) / 1000)}</text>`;
    const say = joinNote([told ? `相関係数 ${fmt(Math.round(r * 1000) / 1000)}（${word}）` : "", `${fmt(n)} 点`, cutRows(d), sxx && n >= 3 ? "破線は最小二乗の直線" : ""]);
    const side = statsBox("関係の強さ", [["点の数", n], ["相関係数 r", told ? Math.round(r * 1000) / 1000 : "—"], ["R²", told ? Math.round(r * r * 1000) / 1000 : "—"],
      ["傾き", sxx ? slope : "—"], ["切片", sxx ? icpt : "—"]],
      `${told ? `${word}。` : ""}赤の点線は最小二乗の直線（1 点＝行の葉${dataRows(m).length > n ? `・値の無い ${dataRows(m).length - n} 点は除く` : ""}）`);
    return { svg: svgOf(w, H, g, "散布図"), legend: legendHtml([[`${xn} × ${yn}`, COLORS[2], "bar"]]), side, reach, note: ctx.compact ? say : "" };
  }

  /* ================= 版 3.39.0 で足した形（利用者の要望 2026-10: バイオリン図・45度線管理図など、形を増やす） ================= */
  /** ツリーマップ: 行の葉の割合を、面積の四角で（大きい順に敷き詰める。squarified）。足し上げる値のとき。入る四角に名前と値 */
  /** ツリーマップの四角: 行の depth 段目までで分け、名前の入らない小さい分は「その他」に。半分より多くが「その他」になるなら null（段が細かすぎる。版 3.219.0） */
  function treeItems(ctx, j, depth) {
    const { m, d, W, H } = ctx, by = new Map(), rows = dataRows(m), top = +ctx.s.top > 0;
    rows.forEach((r) => { const p = r.path.slice(0, depth), k = p.join(SEP);
      by.set(k, { path: p, sum: ((by.get(k) || {}).sum || 0) + (m.value(r, ALL, j) || 0), row: depth < m.nr ? { path: p } : r }); });
    // 段を上げた分は、答えの中のその段の小計（ロット数は、葉を足すと重なりが入る）。上位 n の図は、その n 行の計
    const own = [...by.values()].map((x) => ({ name: m.rowName(x.row), tag: catName(m, d, x.row), v: (top ? null : m.value(x.row, ALL, j)) ?? x.sum, path: x.path }));
    const all = own.filter((x) => x.v > 0).sort((a, b) => b.v - a.v);
    if (!all.length) return { none: "割合にできる値（0 より大きい値）がありません。" };
    const sum = all.reduce((a, x) => a + x.v, 0), more = unseen(ctx, j, rows.length, sum), total = sum + (more ? more.v : 0);
    const items = tail(all, Math.min(60, tileFit(all, total, W, H, depth > 1 ? 2000 : 900)), more), last = items[items.length - 1];
    if (more && depth < m.nr && last.rest) last.name = "その他";      // 来なかった分がまとめた段で何種類かは分からない
    return last.rest && last.v / total > (depth > 1 ? 0.5 : 0.95) ? null : { items, total, minus: own.some((x) => x.v < 0), came: rows.length };
  }
  function treemapChart(ctx) {
    const { m, d, W, H } = ctx, j = chartAt(ctx), nr = Math.max(1, m.nr);
    if (!sumsUp(d.measures[j])) return noShare(d.measures[j], "ツリーマップ", "ツリーマップ（内訳）は、足し上げる値（件数・ロット数・合計・個数）で描けます。");
    let depth = nr, got = null;
    while (!(got = treeItems(ctx, j, depth)) && depth > 1) depth--;
    if (!got || got.none) return empty(got ? got.none : "ツリーマップは、1 つずつが小さすぎて描けません。上位だけに絞るか、段を粗くしてください。");
    const { items, total } = got, rects = [];
    // squarified: 短い辺に沿って、縦横の比が悪くならない間は同じ列に積む
    let box = { x: 0, y: 0, w: W, h: H }, rest = items.map((x) => ({ ...x, a: x.v / total * W * H }));
    const worst = (row, side) => { const s2 = row.reduce((a, x) => a + x.a, 0); return Math.max(...row.map((x) => Math.max(side * side * x.a / (s2 * s2), s2 * s2 / (side * side * x.a)))); };
    while (rest.length) {
      const side = Math.min(box.w, box.h);
      let row = [rest[0]], k = 1;
      while (k < rest.length && worst(row.concat([rest[k]]), side) <= worst(row, side)) row.push(rest[k++]);
      rest = rest.slice(k);
      const sum = row.reduce((a, x) => a + x.a, 0), thick = sum / side;
      let off = 0;
      row.forEach((x) => {
        const len = x.a / thick;
        rects.push(box.w >= box.h ? { ...x, x: box.x, y: box.y + off, w: thick, h: len } : { ...x, x: box.x + off, y: box.y, w: len, h: thick });
        off += len;
      });
      box = box.w >= box.h ? { x: box.x + thick, y: box.y, w: box.w - thick, h: box.h } : { x: box.x, y: box.y + thick, w: box.w, h: box.h - thick };
    }
    let g = "";
    rects.forEach((x, i) => {
      const c = x.rest ? REST : cof(x.name, ctx.rowColor ? ctx.rowColor(x.name) : COLORS[i % COLORS.length]);
      g += `<rect x="${x.x + 1}" y="${x.y + 1}" width="${Math.max(0, x.w - 2)}" height="${Math.max(0, x.h - 2)}" rx="3" fill="${c}" opacity=".9"${x.rest || (depth < nr && +ctx.s.top > 0) ? "" : drA(x.path, [], j)}><title>${esc(x.name)}: ${esc(fmt(x.v))}（${pct(x.v / total)}）</title></rect>`;
      if (x.w >= 46 && x.h >= 30) {
        g += `<text x="${x.x + 7}" y="${x.y + 18}" class="pv-tm">${esc(fitW(x.tag || x.name, x.w - 12, 12, 800))}</text>`;
        const vt = `${nf(x.v)}・${pct(x.v / total)}`, vs = x.w - 14 >= vt.length * 6.6 ? vt : x.w - 14 >= nf(x.v).length * 6.6 ? nf(x.v) : "";
        if ((LBL.top || LBL.inside || !ctx.compact) && x.h >= 46 && vs) g += `<text x="${x.x + 7}" y="${x.y + 36}" class="pv-tm is-v">${esc(vs)}</text>`;
      }
    });
    const up = depth < nr ? `細かすぎるので「${d.dims.rows.slice(0, depth).map(ctx.dimName).join(" / ")}」までで分けています` : "";
    // 「面積＝」の断りは、ダッシュボードではパネルの下の知らせに（凡例の中の断りは出さないので、面積が何かを言えなかった。版 3.219.0。パレート図も）
    const say = joinNote([`面積＝${ctx.measName(d.measures[j])}・合計 ${fmt(total)}`, up, items.some((x) => x.rest) ? "小さい分は「その他」に" : "",
      ...untold(ctx, j, total, got.minus, got.came), picked(ctx)]);
    return { svg: svgOf(W, H, g, "ツリーマップ"), legend: `<small class="pv-cnote">${esc(say)}</small>`, note: ctx.compact ? say : "" };
  }
  /** バイオリン図: 行の葉ごとの数の列の分布の形（サーバーの boxes の dens: 密度）を左右に映し、中に四分位の細い箱と中央値の点 */
  function violinChart(ctx) {
    const { m, d, W, H } = ctx;
    if (!d.box) return empty("バイオリン図は、値に数のカラム（平均など）を入れると、行の段ごとのその数の分布の形を描けます。");
    const items = boxItems(m, d), full = items.filter((x) => x.b);
    if (!full.length) return noBox(ctx, d);
    const pl = pad(ctx, 60, 44), pr = pad(ctx, 20, 10), pt = 12, iw0 = W - pl - pr, cat = catAxis(items.map((x) => x.tag), iw0, H, ctx);
    const pb = pad(ctx, 56, 30) + cat.extra, iw = iw0, ih = H - pt - pb, gw = iw / items.length, half = Math.max(5, Math.min(44, gw * 0.42));
    const reach = [Math.min(...full.map((x) => x.b.min)), Math.max(...full.map((x) => x.b.max))], r = rangeFix(spanOf(ctx, ...reach));
    const y = (v) => pt + ih * (1 - (v - r.lo) / (r.hi - r.lo));
    let g = axisRange(r, pl, W - pr, y) + refLines(y, pl, W - pr, pt, pt + ih);
    items.forEach((x, i) => {
      const b = x.b, cx = pl + gw * (i + 0.5), c = cof(x.name, COLORS[2]);
      if (i % cat.every === 0) g += cat.text(i, cx, H - pb + 16);
      if (!b) return;
      const tip = boxTip(x.name, b), dr = drA(x.path, [], chartAt(ctx));
      if (b.dens && b.dens.d && b.dens.d.length > 1) {
        const ds = b.dens.d, k = ds.length - 1, at = (t) => b.dens.lo + (b.dens.hi - b.dens.lo) * t / k;
        const right = ds.map((v, t) => `${t ? "L" : "M"}${(cx + v * half).toFixed(1)},${y(at(t)).toFixed(1)}`).join("");
        const left = ds.map((v, t) => `L${(cx - ds[k - t] * half).toFixed(1)},${y(at(k - t)).toFixed(1)}`).join("");
        g += `<path d="${right}${left}Z" fill="${c}" fill-opacity=".28" stroke="${c}" stroke-width="1.4"${dr}><title>${esc(tip)}</title></path>`;
      } else g += `<line x1="${cx}" x2="${cx}" y1="${y(b.min)}" y2="${y(b.max)}" stroke="${c}" stroke-width="2"${dr}><title>${esc(tip)}</title></line>`;
      g += `<rect x="${cx - 3}" y="${y(b.q3)}" width="6" height="${Math.max(1, y(b.q1) - y(b.q3))}" fill="${INK}" rx="1.5"/><circle cx="${cx}" cy="${y(b.median)}" r="3.2" fill="#fff" stroke="${INK}" stroke-width="1.4"><title>${esc(tip)}</title></circle>`;
      if ((LBL.top || LBL.inside) && gw - half * 2 >= lf(b.median).length * 6.6 + 8) g += `<text x="${cx + half + 3}" y="${y(b.median) + 4}" class="pv-vl">${esc(lf(b.median))}</text>`;
    });
    g += `<line x1="${pl}" x2="${W - pr}" y1="${pt + ih}" y2="${pt + ih}" class="pv-axis"/>`;
    return { svg: svgOf(W, H, g, "バイオリン図"), legend: `<span class="pv-legend"><span><b>${esc(ctx.label(d.box))}</b> の分布の形</span></span><small class="pv-cnote">幅＝その値のあたりの多さ・中の黒い棒＝25〜75%・白い点＝中央値${dataRows(m).length > 40 ? "・先頭 40 件まで" : ""}${rawNote(d) && `・${RAW}`}</small>`,
      reach, note: ctx.compact ? joinNote([rawNote(d), "幅＝その値のあたりの多さ・黒い棒＝25〜75%・白い点＝中央値"]) : "" };
  }
  /* X̄-R 管理図の係数（群の大きさ n → A2・D3・D4。JIS Z 9020-2 の表） */
  const XR = { 2: [1.88, 0, 3.267], 3: [1.023, 0, 2.574], 4: [0.729, 0, 2.282], 5: [0.577, 0, 2.114], 6: [0.483, 0, 2.004], 7: [0.419, 0.076, 1.924], 8: [0.373, 0.136, 1.864],
    9: [0.337, 0.184, 1.816], 10: [0.308, 0.223, 1.777], 11: [0.285, 0.256, 1.744], 12: [0.266, 0.283, 1.717], 13: [0.249, 0.307, 1.693], 14: [0.235, 0.328, 1.672],
    15: [0.223, 0.347, 1.653], 16: [0.212, 0.363, 1.637], 17: [0.203, 0.378, 1.622], 18: [0.194, 0.391, 1.608], 19: [0.187, 0.403, 1.597], 20: [0.18, 0.415, 1.585],
    21: [0.173, 0.425, 1.575], 22: [0.167, 0.434, 1.566], 23: [0.162, 0.443, 1.557], 24: [0.157, 0.451, 1.548], 25: [0.153, 0.459, 1.541] };
  /** 群の大きさ n の係数。表は 25 までなので、26 からは正規分布の範囲の平均 d2 と散らばり d3 を数えて出す（前は 25 で頭打ちで、本当より広い限界になった。版 3.221.0）。
      いちばん大きい値の分布 Φ(z)^n を刻んで足す（大きい群では最大と最小がほぼ独立なので、範囲は平均が 2 倍・分散も 2 倍） */
  const xrOf = (n) => {
    if (XR[n]) return XR[n];
    let phi = 0, was = 0, m1 = 0, m2 = 0;
    for (let i = -800; i < 800; i++) {
      const z = (i + 0.5) * 0.01; phi += Math.exp(-z * z / 2) / Math.sqrt(2 * Math.PI) * 0.01;
      const now = Math.pow(Math.min(phi, 1), n); m1 += z * (now - was); m2 += z * z * (now - was); was = now;
    }
    const d2 = 2 * m1, d3 = Math.sqrt(2 * (m2 - m1 * m1));
    return [3 / (d2 * Math.sqrt(n)), Math.max(0, 1 - 3 * d3 / d2), 1 + 3 * d3 / d2];
  };
  /** X̄-R 管理図: 行の葉＝群（日・ロットなど）。上に群の平均 X̄（中心線 X̿・限界 X̿ ± A2 R̄）、下に群の範囲 R（中心線 R̄・上限 D4 R̄・下限 D3 R̄）。
      群の大きさは平均の n。限界の外の点は赤 */
  function xbarChart(ctx) {
    const { m, d, W, H } = ctx;
    if (!d.box) return empty("この管理図は、値に数のカラム（平均など）を入れると、行の段（日・ロットなど）を群にして描けます。");
    const byKey = new Map((d.boxes || []).map((b) => [b.r.join(SEP), b]));
    const all = placedRows(m).map((r) => ({ r, b: byKey.get(r.path.join(SEP)) })).filter((x) => x.b), pts = all.filter((x) => x.b.n >= 2), j = chartAt(ctx);
    if (pts.length < 3) return empty("この管理図は、値が 2 つ以上ある群（行の葉）が 3 つ以上あるときに描けます。");
    const xs = pts.map((p) => p.b.mean), rs = pts.map((p) => p.b.max - p.b.min), n = pts.length;
    const nbar = Math.max(2, Math.round(pts.reduce((a, p) => a + p.b.n, 0) / n)), [A2, D3, D4] = xrOf(nbar), fx = (v) => +v.toFixed(3);
    const xbb = xs.reduce((a, b) => a + b, 0) / n, rb = rs.reduce((a, b) => a + b, 0) / n;
    const lx = limitsOf(rb, xbb, xbb + A2 * rb, xbb - A2 * rb, xs), lr = limitsOf(rb, rb, D4 * rb, D3 * rb, rs), top = (l) => (l.on ? l.ucl : "—");
    const sw = sideW(ctx), w = W - sw, pl = pad(ctx, 60, 44), pr = pad(ctx, 64, 56), pb = pad(ctx, 40, 26) + tiltPad(pts.map((p) => tickLabel(m, d, p.r))), gap = 18, iw = w - pl - pr;
    const hx = Math.max(40, (H - pb - 10 - gap) * 0.62), hr = Math.max(28, H - pb - 10 - gap - hx), tx = 10, tr = tx + hx + gap;
    const x = (i) => pl + iw * (i + 0.5) / n;
    let g = "", past = "";
    const panel = (vals, top, h, lim, name, at) => {
      const what = `${ctx.label(d.box)} の${at ? "群の範囲" : "群の平均"}`;
      const r = at ? spanOf(ctx, ...lim.reach, 1) : rangeFix(spanOf(ctx, ...lim.reach)), y = (v) => top + h * (1 - (v - r.lo) / (r.hi - r.lo));
      g += axisRange(r, pl, w - pr, y) + (at ? "" : refLines(y, pl, w - pr, top, top + h)) + limitLines(lim, y, pl, w - pr, r);
      g += `<path d="${lineIn(vals, x, y, r)}" fill="none" stroke="${COLORS[2]}" stroke-width="1.6"/>`;
      vals.forEach((v, i) => { const bad = lim.out(v); if (v < r.lo - 1e-9 || v > r.hi + 1e-9) { past = BEYOND; return; }
        g += flagDot(x(i), y(v), bad ? "out" : "", bad ? 4 : 2.8, bad ? ALERT : COLORS[2], drA(pts[i].r.path, [], j),
        `${esc(m.rowName(pts[i].r))}: ${what} ${esc(fmt(v))}（n=${pts[i].b.n}）${bad ? "（管理限界の外）" : ""}`); });
      g += `<text x="${pl + 4}" y="${top + 11}" class="pv-axn">${name}</text>`;
      return vals.filter(lim.out).length;
    };
    const outX = panel(xs, tx, hx, lx, "X̄", 0), outR = panel(rs, tr, hr, lr, "R", 1), outs = outX + outR;
    const every = Math.max(1, Math.ceil(n / Math.max(4, Math.floor(iw / (F.xrot && +F.xrot ? 18 : 80)))));
    pts.forEach((p, i) => { if (i % every === 0) g += xText(x(i), H - pb + 16, F.xrot && +F.xrot ? fitW(tickLabel(m, d, p.r), 150) : fitW(tickLabel(m, d, p.r), (iw / n) * every - 4)); });
    const side = statsBox(`${ctx.label(d.box)} の X̄-R 管理図`, [["群の数", n], ["群の大きさ（平均）", nbar], ["X̿（中心線）", xbb], ["X̄ の UCL", top(lx)], ["X̄ の LCL", lx.low ? lx.lcl : "—"],
      ["R̄", rb], ["R の UCL", top(lr)],
      ["限界の外（X̄）", `${outX} 点`, outX ? "is-alert" : ""], ["限界の外（R）", `${outR} 点`, outR ? "is-alert" : ""]], `A2=${fx(A2)}・D3=${fx(D3)}・D4=${fx(D4)}（n=${nbar}）。◆＝管理限界の外`);
    // 値が 1 つの群は範囲が無いので点にしない。群の大きさがまちまちなら、平均の大きさで引いた限界は目安（版 3.221.0）
    const lone = all.length - pts.length, blank = dataRows(m).length > placedRows(m).length, ns = pts.map((p) => p.b.n), least = Math.min(...ns), most = Math.max(...ns);
    const sizes = least < most ? `群の大きさは ${fmt(least)}〜${fmt(most)}（限界は平均の ${nbar} で引いた目安）` : `群の大きさは ${nbar}`;
    const note = joinNote([past, rawNote(d), outs ? OUT_IS + (ctx.many ? "" : `（${outs} 点）`) : "", !outs && !ctx.many && lx.on ? "管理限界の外の点はありません" : "",
      lone ? `${blank ? "（空欄）と、" : ""}値が 1 つだけの群${ctx.many ? "" : `（${fmt(lone)}）`}は除いています` : blank ? NO_PLACE : "", cutRows(d),
      ctx.many ? "" : sizes, lx.on ? "管理限界は群の範囲 R の平均から" : NO_SPREAD]);
    return { svg: svgOf(w, H, g, "X̄-R 管理図"), legend: legendHtml([[`${ctx.label(d.box)} の群の平均 X̄・範囲 R`, COLORS[2], "line"], ["管理限界", ALERT, "line"]]),
      side, reach: [...lx.reach, ...lr.reach], note: ctx.compact ? note : "" };
  }
  /** 45度線管理図: 行の葉ごとに、1 つ目の値を横・2 つ目の値を縦にした点（同じ目盛り）。45 度の線（縦＝横）と、差（縦−横）の平均 ± 3σ の平行な線。
      2 つの測り方・前後の値が一致しているか（偏り＝線からのずれ、ばらつき＝帯の幅）を見る。帯の外の点は赤 */
  function diag45Chart(ctx) {
    const { m, d, W, H } = ctx;
    if (d.measures.length < 2) return empty("45度線管理図は、値を 2 つ入れると描けます（1 つ目＝横・2 つ目＝縦。行の葉ごとに 1 点。同じ物を 2 通りに測った値など）。");
    const pts = dataRows(m).map((r) => ({ r, x: m.value(r, ALL, 0), y: m.value(r, ALL, 1) })).filter((p) => typeof p.x === "number" && typeof p.y === "number");
    if (pts.length < 3) return empty("両方の値がある点が 3 つ未満です。");
    const n = pts.length, ds = pts.map((p) => p.y - p.x), md = ds.reduce((a, b) => a + b, 0) / n;
    const sd = n > 1 ? Math.sqrt(ds.reduce((a, v) => a + (v - md) ** 2, 0) / (n - 1)) : 0, up = md + 3 * sd, dn = md - 3 * sd;
    // 点そのものの散らばりで帯を引くので、10 点までは、いちばん外れた点も 3σ を超えられない（(n−1)/√n 倍まで）。散らばりが 0 なら帯は引かない（版 3.221.0）
    const few = n <= 10, flat = sd <= slackOf(md), badGap = (v) => !flat && (v > up + 1e-9 || v < dn - 1e-9);
    const all = pts.flatMap((p) => [p.x, p.y]), reach = [Math.min(...all), Math.max(...all)], r = rangeFix(spanOf(ctx, ...reach));
    const sw = sideW(ctx), w = W - sw, pb = pad(ctx, 48, 40), pt = 12, side0 = Math.min(w - pad(ctx, 64, 48) - 18, H - pt - pb), pl = pad(ctx, 64, 48), iw = side0, ih = side0;
    const X = (v) => pl + iw * (v - r.lo) / (r.hi - r.lo), Y = (v) => pt + ih * (1 - (v - r.lo) / (r.hi - r.lo));
    let g = axisRange(r, pl, pl + iw, Y) + refLines(Y, pl, pl + iw, pt, pt + ih);
    r.ticks.forEach((t) => { g += `${F.grid === false ? "" : `<line x1="${X(t)}" x2="${X(t)}" y1="${pt}" y2="${pt + ih}" class="pv-grid"/>`}<text x="${X(t)}" y="${pt + ih + 16}" text-anchor="middle" class="pv-ax">${esc(nf(t))}</text>`; });
    const seg = (off, cls, t) => { const a = r.lo, b = r.hi; return `<line x1="${X(a)}" y1="${Y(a + off)}" x2="${X(b)}" y2="${Y(b + off)}" class="${cls}" clip-path="url(#${cid})"/>${t && iw >= 200 ? `<text x="${pl + iw - 4}" y="${Math.max(pt + 10, Math.min(pt + ih - 4, Y(r.hi + off) - 4))}" text-anchor="end" class="pv-ax ${cls}-t">${t}</text>` : ""}`; };
    const cid = `pvc45-${Math.random().toString(36).slice(2, 9)}`;
    g += `<clipPath id="${cid}"><rect x="${pl}" y="${pt}" width="${iw}" height="${ih}"/></clipPath>`;
    g += seg(0, "pv-cl", "45°") + (flat ? "" : seg(up, "pv-lim", "+3σ") + seg(dn, "pv-lim", "−3σ"));
    const hid = (v) => v < r.lo || v > r.hi;
    pts.forEach((p, i) => { if (hid(p.x) || hid(p.y)) return; const bad = badGap(ds[i]), c = bad ? ALERT : cof(m.rowName(p.r), COLORS[2]);
      const tip = `${esc(m.rowName(p.r))}: 横 ${esc(fmt(p.x))}・縦 ${esc(fmt(p.y))}・差 ${esc(fmt(ds[i]))}${bad ? "（帯の外）" : ""}`;
      g += bad ? flagDot(X(p.x), Y(p.y), "out", 4.2, c, drA(p.r.path, [], 0), tip)
        : `<circle cx="${X(p.x)}" cy="${Y(p.y)}" r="3.4" fill="${c}" fill-opacity="0.6" stroke="${c}" stroke-width="1"${drA(p.r.path, [], 0)}><title>${tip}</title></circle>`; });
    if ((LBL.top || LBL.inside) && n <= 60) g += freeLabels(pts.map((p) => ({ x: X(p.x), y: Y(p.y), r: 4, text: clip(catName(m, d, p.r), 10) })), w, H);
    const xn = ctx.measName(d.measures[0]), yn = ctx.measName(d.measures[1]);
    g += `<text x="${pl + iw / 2}" y="${H - 6}" text-anchor="middle" class="pv-axn">${esc(fitW(xn, iw - 24, 12, 700))} →</text><text transform="translate(14,${pt + ih / 2}) rotate(-90)" text-anchor="middle" class="pv-axn">${esc(clip(yn, Math.max(6, Math.floor(ih / 12))))} →</text>`;
    const nOut = ds.filter(badGap).length;
    const sideHtml = statsBox("45度線管理図", [["点の数", n], ["差（縦−横）の平均", md], ["差の σ", sd], ["帯の上（＋3σ）", up], ["帯の下（−3σ）", dn], ["帯の外", few || flat ? "—" : `${nOut} 点`, nOut ? "is-alert" : ""]],
      "点が 45 度の線に乗れば 2 つの値は一致。線からずれた帯は偏り、帯の幅はばらつき。◆＝帯の外");
    const note = joinNote([pts.some((p) => hid(p.x) || hid(p.y)) ? BEYOND : "", nOut ? `◆＝帯の外${ctx.many ? "" : `（${nOut} 点）`}` : flat ? "" : few ? (ctx.many ? "点の少ない図では、帯の外は判定できません" : "点が少なく、帯の外は判定できません") : ctx.many ? "" : "帯の外の点はありません",
      ctx.many ? "" : `差（縦−横）の平均 ${nf(md)}`, cutRows(d), flat ? "差の散らばりが 0 なので帯は引いていません" : "帯＝差の平均±3σ"]);
    return { svg: svgOf(w, H, g, "45度線管理図"), legend: legendHtml([[`${xn} × ${yn}`, COLORS[2], "bar"], ["45 度の線", "#2f7d78", "line"], ["差の平均 ± 3σ", ALERT, "line"]]),
      side: sideHtml, reach, note: ctx.compact ? note : "" };
  }
  /** バブル: 行の葉ごとに、1 つ目の値＝横・2 つ目＝縦・3 つ目＝円の大きさ（面積が値に比例） */
  function bubbleChart(ctx) {
    const { m, d, W, H } = ctx;
    if (d.measures.length < 3) return empty("バブルは、値を 3 つ入れると描けます（1 つ目＝横・2 つ目＝縦・3 つ目＝円の大きさ）。");
    const pts = dataRows(m).map((r) => ({ r, x: m.value(r, ALL, 0), y: m.value(r, ALL, 1), z: m.value(r, ALL, 2) })).filter((p) => [p.x, p.y, p.z].every((v) => typeof v === "number"));
    if (pts.length < 1) return empty("3 つの値がそろう点がありません。");
    const pl = pad(ctx, 64, 48), pr = 24, pt = 14, pb = pad(ctx, 48, 40), iw = W - pl - pr, ih = H - pt - pb;
    const rx = niceRange(Math.min(...pts.map((p) => p.x)), Math.max(...pts.map((p) => p.x))), ry = rangeFix(niceRange(Math.min(...pts.map((p) => p.y)), Math.max(...pts.map((p) => p.y))));
    const X = (v) => pl + iw * (v - rx.lo) / (rx.hi - rx.lo), Y = (v) => pt + ih * (1 - (v - ry.lo) / (ry.hi - ry.lo));
    const zmax = Math.max(...pts.map((p) => Math.abs(p.z))) || 1, rmax = Math.max(8, Math.min(40, Math.min(iw, ih) / 9));
    let g = axisRange(ry, pl, W - pr, Y) + refLines(Y, pl, W - pr, pt, pt + ih);
    rx.ticks.forEach((t) => { g += `${F.grid === false ? "" : `<line x1="${X(t)}" x2="${X(t)}" y1="${pt}" y2="${pt + ih}" class="pv-grid"/>`}<text x="${X(t)}" y="${pt + ih + 16}" text-anchor="middle" class="pv-ax">${esc(nf(t))}</text>`; });
    const labels = [];
    pts.sort((a, b) => Math.abs(b.z) - Math.abs(a.z)).forEach((p, i) => {
      const rr = Math.max(2.5, rmax * Math.sqrt(Math.abs(p.z) / zmax)), c = cof(m.rowName(p.r), ctx.rowColor ? ctx.rowColor(m.rowName(p.r)) : COLORS[i % COLORS.length]);
      g += `<circle cx="${X(p.x)}" cy="${Y(p.y)}" r="${rr}" fill="${c}" fill-opacity=".45" stroke="${c}" stroke-width="1.2"><title>${esc(m.rowName(p.r))}: ${esc(fmt(p.x))}, ${esc(fmt(p.y))}・大きさ ${esc(fmt(p.z))}</title></circle>`;
      labels.push({ x: X(p.x), y: Y(p.y), r: rr, text: clip(m.rowName(p.r), 8) });
    });
    if ((LBL.top || LBL.inside || !ctx.compact) && pts.length <= 60) g += freeLabels(labels, W, H);
    const xn = ctx.measName(d.measures[0]), yn = ctx.measName(d.measures[1]), zn = ctx.measName(d.measures[2]);
    g += `<text x="${pl + iw / 2}" y="${H - 6}" text-anchor="middle" class="pv-axn">${esc(xn)} →</text><text transform="translate(14,${pt + ih / 2}) rotate(-90)" text-anchor="middle" class="pv-axn">${esc(yn)} →</text>`;
    return { svg: svgOf(W, H, g, "バブルチャート"), legend: `<span class="pv-legend"><span>円の大きさ＝${esc(zn)}</span></span>` };
  }

  /* ================= 版 3.39.0（利用者の追加の要望）: サンキー図・スイムレーン図 ================= */
  /** 段の並び（流れ・レーンに使う 2〜3 段）: 行の段が 2 つ以上なら行の段（3 つまで）、そうでなければ行の段と列の段。
      → {names: [段の名前], flows: [[鍵の並び, 値]]}（いちばん下まで決めた組ごとの値）。値は数の答えのまま */
  function levelsOf(ctx) {
    const { m, d } = ctx, j = chartAt(ctx);
    if (m.nr >= 2) {
      const L = Math.min(3, m.nr);
      const leaf = m.nr === L ? dataRows(m) : m.rows.filter((r) => r.type === "sub" && r.path.length === L);
      const rows = leaf.length ? leaf : dataRows(m).map((r) => ({ ...r, path: r.path.slice(0, L) }));
      return { names: d.dims.rows.slice(0, L).map(ctx.dimName), key: (a, b) => [b == null ? [a] : [a, b], []], lab: (i, k) => m.lab(i, k),
        flows: rows.map((r) => [r.path.slice(0, L), m.value(r, ALL, j) || 0]),
        order: (i) => d.orders[i] || [] };
    }
    if (m.nr === 1 && m.nc >= 1) {
      const cs = m.cols.filter((c) => c.type === "data");
      return { names: [ctx.dimName(d.dims.rows[0]), d.dims.cols.map(ctx.dimName).join(" / ")], key: (a, b) => [a == null ? [] : [a], b == null ? [] : b.split(SEP)], cross: true,
        lab: (i, k) => (i === 0 ? m.lab(0, k) : m.colName({ path: k.split(SEP) })),
        flows: dataRows(m).flatMap((r) => cs.map((c) => [[r.path[0], c.path.join(SEP)], m.value(r, c, j) || 0])),
        order: (i) => (i === 0 ? d.orders[0] || [] : cs.map((c) => c.path.join(SEP))) };
    }
    return null;
  }
  /** サンキー図: 段から段への流れ（行の段 2〜3 つか、行の段と列の段）。帯の太さ＝値。節は段ごとに大きい順に縦に積む（入らない分は「その他」）。
      足し上げる値のとき。帯の色は流れ出る節の色 */
  function sankeyChart(ctx) {
    const { d, W, H } = ctx, j = chartAt(ctx);
    if (!sumsUp(d.measures[j])) return noShare(d.measures[j], "サンキー図", "サンキー図（内訳）は、足し上げる値（件数・ロット数・合計）で描けます。平均・最小・最大は割合にできません。");
    const lv = levelsOf(ctx);
    if (!lv) return empty("サンキー図は、行に段を 2 つ（から → へ。3 つまで）入れるか、行と列に段を入れると描けます（例: 仕掛区分 → 設備）。");
    const K = lv.names.length, flows = lv.flows.filter(([, v]) => v > 0);
    if (!flows.length) return empty("流れにできる値（0 より大きい値）がありません。");
    // 段ごとの節の量（入り・出のうち大きい方）。多ければ大きい順に MAXN−1 個＋その他
    const MAXN = Math.max(3, Math.min(12, Math.floor((H - 20) / 22)));
    const tot = Array.from({ length: K }, () => new Map());
    flows.forEach(([ks, v]) => ks.forEach((k, i) => tot[i].set(k, (tot[i].get(k) || 0) + v)));
    const keep = tot.map((mp) => { const ks = [...mp.entries()].sort((a, b) => b[1] - a[1]).map((x) => x[0]); return ks.length > MAXN ? new Set(ks.slice(0, MAXN - 1)) : new Set(ks); });
    const OTHER = "\u0000その他";
    const fold = (ks) => ks.map((k, i) => (keep[i].has(k) ? k : OTHER));
    const links = new Map(), nodes = Array.from({ length: K }, () => new Map());
    flows.forEach(([ks0, v]) => {
      const ks = fold(ks0);
      ks.forEach((k, i) => nodes[i].set(k, (nodes[i].get(k) || 0) + v));
      for (let i = 0; i + 1 < K; i++) { const key = JSON.stringify([String(i), ks[i], ks[i + 1]]); links.set(key, (links.get(key) || 0) + v); }
    });
    const total = [...nodes[0].values()].reduce((a, b) => a + b, 0);
    const name = (i, k) => (k === OTHER ? `その他（${tot[i].size - keep[i].size}）` : String(lv.lab(i, k)));
    const labW = Math.min(150, Math.max(56, W * 0.16)), nw = 12, pt = 18, pb = 6, gap = 6, ih = H - pt - pb;
    const xs = Array.from({ length: K }, (_, i) => labW + (W - labW * 2 - nw) * (K === 1 ? 0 : i / (K - 1)));
    // 節の位置（大きい順に上から。どの段も同じ縮尺: 段の数の多い所の隙間を引いた高さで決める）
    const maxN = Math.max(...nodes.map((mp) => mp.size)), scale = (ih - gap * (maxN - 1)) / total;
    const pos = nodes.map((mp, i) => { let y = pt; const out = new Map(); [...mp.entries()].sort((a, b) => (a[0] === OTHER) - (b[0] === OTHER) || b[1] - a[1]).forEach(([k, v]) => { out.set(k, { y, h: Math.max(1.5, v * scale), v, out: 0, in: 0 }); y += Math.max(1.5, v * scale) + gap; }); return out; });
    const colorOf = (i, k) => (k === OTHER ? REST : cof(name(i, k), ctx.rowColor && i === 0 ? ctx.rowColor(name(i, k)) : COLORS[[...pos[i].keys()].indexOf(k) % COLORS.length]));
    let g = lv.names.map((n, i) => `<text x="${xs[i] + nw / 2}" y="12" text-anchor="${i === 0 ? "start" : i === K - 1 ? "end" : "middle"}" class="pv-axn">${esc(fitW(n, K === 1 ? W : (W - labW * 2) / Math.max(1, K - 1), 12, 700))}</text>`).join("");
    // 帯（大きい物を先に描くと、小さい帯が上に見える）
    [...links.entries()].sort((a, b) => b[1] - a[1]).forEach(([key, v]) => {
      const [i0, a, b] = JSON.parse(key), i = +i0, s0 = pos[i].get(a), t0 = pos[i + 1].get(b), w = v * scale;
      const y0 = s0.y + s0.out + w / 2, y1 = t0.y + t0.in + w / 2; s0.out += w; t0.in += w;
      const dr = i0 === "0" && a !== OTHER && b !== OTHER ? drA(...lv.key(a, b), j) : "";
      const x0 = xs[i] + nw, x1 = xs[i + 1], mx = (x0 + x1) / 2;
      g += `<path d="M${x0},${y0}C${mx},${y0} ${mx},${y1} ${x1},${y1}" fill="none" stroke="${colorOf(i, a)}" stroke-opacity=".38" stroke-width="${Math.max(1, w)}"${dr}><title>${esc(name(i, a))} → ${esc(name(i + 1, b))}: ${esc(fmt(v))}（${pct(v / total)}）</title></path>`;
    });
    pos.forEach((mp, i) => mp.forEach((n, k) => {
      g += `<rect x="${xs[i]}" y="${n.y}" width="${nw}" height="${n.h}" rx="2" fill="${colorOf(i, k)}"${k === OTHER || (i && !lv.cross) ? "" : drA(...(i ? lv.key(null, k) : lv.key(k)), j)}><title>${esc(name(i, k))}: ${esc(fmt(n.v))}</title></rect>`;
      if (n.h >= 9 || mp.size <= 8) {
        const tx = i === 0 ? xs[i] - 5 : xs[i] + nw + 5;      // 最初の段は節の左・ほかは右に名前
        g += `<text x="${tx}" y="${n.y + n.h / 2 + 4}" text-anchor="${i === 0 ? "end" : "start"}" class="pv-ax pv-sk">${esc(fitW(name(i, k), labW - 8 - (LBL.top || LBL.inside || !ctx.compact ? textW(` ${nf(n.v)}`) : 0)))}${LBL.top || LBL.inside || !ctx.compact ? ` ${esc(nf(n.v))}` : ""}</text>`;
      }
    }));
    const old = ctx.m.nr < 2 ? cutCols(ctx.m, d, ctx.many) : "";
    return { svg: svgOf(W, H, g, "サンキー図"), legend: `<small class="pv-cnote">${[cutRows(d), old].filter(Boolean).map((x) => `${x}・`).join("")}帯の太さ＝${esc(ctx.measName(d.measures[j]))}（${old && "この分の"}計 ${esc(fmt(total))}）・${lv.names.map(esc).join(" → ")}</small>`,
      note: ctx.compact ? joinNote([old, cutRows(d), `帯の太さ＝${ctx.measName(d.measures[j])}`, `${old && "この分の"}計 ${fmt(total)}`, ...untold(ctx, j, total, lv.flows.some(([, v]) => v < 0), dataRows(ctx.m).length),
        d.dims.rows.length > 3 ? "4 段目からは合わせて描いています" : ""]) : "" };
  }
  /** 新しい方だけを描いた知らせ（段の形で 日・か月・年・時） */
  const newest = (n, all, x) => `新しい方の ${n} / ${fmt(all)} ${{ ym: "か月", year: "年", hour: "時" }[x.part] || "日"}を描いています`;
  /** スイムレーン図: 行の段の 1 段目（設備など）ごとに横の帯（レーン）を引き、時の段（日付・作業日など。行の 2 段目か列の段）に沿って、
      値のある所に札を置く（濃さ・数＝値）。レーンごとの動き（いつ・どこで・どれだけ）を見る */
  function swimlaneChart(ctx) {
    const { m, d, W, H } = ctx, j = chartAt(ctx);
    const lv = levelsOf(ctx);
    if (!lv || lv.names.length < 2) return empty("スイムレーン図は、行の 1 段目にレーン（設備など）、行の 2 段目か列に時の段（日付・作業日など）を入れると描けます。");
    const xDim = m.nr >= 2 ? d.dims.rows[1] : d.dims.cols[0], time = isTimeDim(xDim);
    const byDay = isTimeDim(d.dims.rows[0]), lanesAll = [...new Set(lv.flows.map(([ks]) => ks[0]))].filter((k) => !byDay || k !== "");      // 日付の無い（空欄）は、時の並びに場所が無い
    // 横の並び: 時の段は日付の順（間の日も）、そうでなければ表の並び（直なら勤務体系の順）
    const seen = new Set(lv.flows.map(([ks]) => ks[1]));
    const rank = xDim.column === "@shift" && (d.shifts || []).length ? d.shifts.concat(lv.order(1)) : lv.order(1);   // 直は勤務体系の順（合わせた表と同じ）
    let less = "", span = 0, ticks = [...seen].sort((a, b) => { const x = rank.indexOf(a), y = rank.indexOf(b); return (x < 0 ? 1e9 : x) - (y < 0 ? 1e9 : y); }), part = "";
    if (time) {
      if (seen.has("")) { ticks = ticks.filter((k) => k !== ""); }      // 日付の無い（空欄）は、時の並びに場所が無い
      ticks.sort();
      part = xDim.column === "@workday" ? ({ ym: "ym", year: "year" }[xDim.part] || "date") : xDim.part;
      if (part === "date" && ticks.length && /^\d{4}-\d{2}-\d{2}$/.test(ticks[0])) {     // 間の日も空けて並べる
        const days = [], a = new Date(ticks[0] + "T00:00:00"), b = new Date(ticks[ticks.length - 1] + "T00:00:00");
        span = Math.round((b - a) / 864e5) + 1;
        if (span > 2000) { a.setTime(b.getTime()); a.setDate(a.getDate() - 1999); }      // 新しい方の 2000 日（前は 400 日で打ち切り、いちばん新しい日が出なかった）
        for (let t = new Date(a); t <= b; t.setDate(t.getDate() + 1)) days.push(`${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, "0")}-${String(t.getDate()).padStart(2, "0")}`);
        ticks = days;
      }
    }
    const tickName = (k) => (time ? tickText(k, part) : String(lv.lab(1, k)));
    const blank = (time && seen.has("")) || (byDay && lv.flows.some(([ks]) => ks[0] === "")) ? NO_PLACE : "";
    const tag = (k) => tickLabel(m, d, { path: [k] });      // レーンが日なら、名は短い日付・入らない分は古い日を外す（版 3.221.0）
    const longest = Math.max(0, ...lanesAll.map((k) => textW(tag(k))));
    const pl = Math.round(Math.max(48, Math.min(W * 0.3, longest + 16))), pr = 8, pt = 6, iw = W - pl - pr;
    // 入る列だけを描き、切ったことを言う（前は細い線の並びになって、いつの分か読めなかった。版 3.221.0）。日付は新しい方を残す
    const most = Math.max(1, Math.floor(iw / 4)), all = span || ticks.length;
    const old = m.nr < 2 ? cutCols(m, d, ctx.many) : "";      // 切れた答えには古い日しか無い（「新しい方の」と言わない）
    if (all > most) { less = old ? (time ? "描いたのは、その終わりの分" : "") : time ? newest(most, all, xDim) : `列は先頭の ${most} / ${all}`; ticks = time ? ticks.slice(-most) : ticks.slice(0, most); }
    const pb = 22 + tiltPad(ticks.map(tickName)), ih = H - pt - pb, fit = Math.max(2, Math.floor(ih / 18)), on = new Set(ticks),
      made = lv.cross && new Set(d.cells.map((x) => x.r.concat(x.c).join(SEP))), real = lv.flows.filter(([ks]) => !made || made.has(ks.join(SEP))),      // 記録の無い升（値 0 で来る）は外す
      some = new Set(real.filter(([ks]) => on.has(ks[1])).map(([ks]) => ks[0])),     // 入らないときは、描く日（列）に値のあるレーンを先に
      lanes = byDay ? lanesAll.slice(-fit) : lanesAll.length > fit ? lanesAll.filter((l) => some.has(l)).concat(lanesAll.filter((l) => !some.has(l))).slice(0, fit) : lanesAll;
    const lh = ih / Math.max(lanes.length, 1), cw = iw / Math.max(ticks.length, 1), at = new Map(ticks.map((k, i) => [k, i]));
    // 行の段が 3 つのときは、2 段目までの小計（前は 3 段目の最後の値で上書きした。版 3.221.0）
    const vals = new Map(real.map(([ks, v]) => [ks[0] + SEP + ks[1], ks.length > 2 ? m.value({ path: ks.slice(0, 2) }, ALL, j) : v]));
    // 濃さの端は、描く升の中のいちばん大きい値（並べた図では、どの図でも同じ端）
    const own = Math.max(0, ...lanes.flatMap((l) => ticks.map((k) => +vals.get(l + SEP + k) || 0))), max = Math.max((ctx.extent || [])[1] ?? own, 1e-9), minus = lv.flows.some(([, v]) => v < 0);
    let g = "";
    lanes.forEach((lane, li) => {
      const y = pt + lh * li, nm = String(lv.lab(0, lane)), c = cof(nm, ctx.rowColor ? ctx.rowColor(nm) : COLORS[li % COLORS.length]);
      g += `<rect x="${pl}" y="${y}" width="${iw}" height="${lh}" fill="${li % 2 ? "#f6f8fa" : "#fff"}"/><text x="${pl - 8}" y="${y + lh / 2 + 4}" text-anchor="end" class="pv-ax">${esc(fitW(tag(lane), pl - 10))}</text>`;
      ticks.forEach((k, i) => {
        const v = vals.get(lane + SEP + k);
        if (typeof v !== "number" || v < 0) return;      // 0 も、記録の無い所と分けて、いちばん淡い升で描く
        const bw = Math.max(2, cw * 0.86), bh = Math.max(3, lh * 0.66), x = pl + cw * i + (cw - bw) / 2, yy = y + (lh - bh) / 2;
        g += `<rect x="${x}" y="${yy}" width="${bw}" height="${bh}" rx="${Math.min(4, bh / 3)}" fill="${c}" fill-opacity="${v ? (0.25 + 0.75 * v / max).toFixed(2) : 0.12}"${drA(...lv.key(lane, k), j)}><title>${esc(nm)} / ${esc(tickName(k))}: ${esc(fmt(v))}</title></rect>`;
        const t = nf(v);
        if ((LBL.top || LBL.inside || cw >= 26) && bw >= t.length * 6.4 + 4 && bh >= 12) g += `<text x="${x + bw / 2}" y="${yy + bh / 2 + 4}" text-anchor="middle" class="pv-vl pv-in">${esc(t)}</text>`;
      });
    });
    g += `<line x1="${pl}" x2="${pl}" y1="${pt}" y2="${pt + ih}" class="pv-axis"/><line x1="${pl}" x2="${W - pr}" y1="${pt + ih}" y2="${pt + ih}" class="pv-axis"/>`;
    const every = Math.max(1, Math.ceil(ticks.length / Math.max(3, Math.floor(iw / (F.xrot && +F.xrot ? 18 : 64)))));
    ticks.forEach((k, i) => { if (i % every === 0) g += xText(pl + cw * (i + 0.5), H - pb + 16, F.xrot && +F.xrot ? fitW(tickName(k), 150) : fitW(tickName(k), cw * every - 4)); });
    const more = lanesAll.length - lanes.length;
    return { svg: svgOf(W, H, g, "スイムレーン図"),
      legend: `<small class="pv-cnote">レーン＝${esc(lv.names[0])}・横＝${esc(lv.names[1])}・濃さ＝${esc(ctx.measName(d.measures[j]))}${more ? `・ほか ${more} レーン（パネルを大きくすると出ます）` : ""}${old && `・${old}`}${less && `・${less}`}</small>`, reach: [0, own],
      note: ctx.compact ? joinNote([more ? (byDay ? newest(lanes.length, lanesAll.length, d.dims.rows[0]) : `ほか ${more} レーン（広げると出ます）`) : "",
        old, less, cutRows(d), blank, `濃さ＝${ctx.measName(d.measures[j])}`, minus ? MINUS : ""]) : "" };
  }

  /* ---- 登録（目的のまとまり → 形）。icon は 20×20 の絵（線の太さは CSS）。one＝グラフにする値を 1 つ選ぶ形 ----
     fit(f): いまの組み方に向くか（"" なら向く・字は向く組み方の説明）。f = {rows, cols, meas, numMeas, addMeas, additive, time, bin}（lotlist-pivot.js の fitInfo） */
  const GROUPS = [["trend", "推移を見る"], ["compare", "比べる・順位"], ["part", "内訳を見る"], ["dist", "ばらつきを見る"], ["rel", "関係を見る"], ["table", "表"]];
  const DEFS = [
    { k: "time", n: "時系列", g: "trend", tip: "日付・年月・作業日の段を、時の流れのまま（間の日も空けて）描きます。1 つ目の値は棒、2 つ目からは折れ線。列の段（品種など）があれば、1 つ目の値を列ごとの積み上げ棒にし、2 つ目からの値は全体の折れ線（右の目盛り）で重ねます",
      icon: "M3 17h14M5 15v-4M8 15V8M11 15v-3M14 15V6M4 9l4-3 3 4 5-6", fit: (f) => (f.time ? "" : "行の 1 段目が日付・作業日のとき"), draw: (c) => (isTime(c.d) ? trendChart(c, "time") : barChart(c, "column", true)) },
    { k: "longterm", n: "長期推移", g: "trend", one: true, tip: "過去の年（年度）は月平均の 1 本・今年（今年度）は月ごとの棒で、長い推移を 1 つの図に積み上げます。平均線（今年・過去の月平均）つき",
      icon: "M3 17h14M4 15v-5M7 15v-5M9.5 3v14M12 15V8M14.5 15v-6M17 15V7M3 9h14", fit: (f) => (f.time && f.month && f.additive ? "" : "行の 1 段目が日付・作業日（年月か年月日）で、値が件数・ロット数・合計のとき"), draw: (c) => longChart(c, "sum") },
    { k: "capacity", n: "設備の実力", g: "trend", tip: "出来高（ロット数など）を稼働の数で割った設備の実力を、長期推移と同じ区切り（過去は年・今年は月）で描きます。日量＝出来高 ÷ 換算稼働日（稼働直 ÷ 1日の直数）・直あたり＝出来高 ÷ 稼働直。1 本も作っていない直は数えません",
      icon: "M3 17h14M5 15V9M8 15V8M10.5 3v14M13 15V7M16 15V6M3 6h14", fit: (f) => (f.time && f.month && f.work ? "" : "作業実績で、行の 1 段目が作業日（年月）のとき（選ぶと出来高と稼働の数を入れます）"), draw: (c) => longChart(c, "cap") },
    { k: "line", n: "折れ線", g: "trend", tip: "値の移り変わりを線で描きます（列の段があれば列ごとの線）。平均などの比べにも",
      icon: "M3 15l4-5 3 3 4-6 3 3", fit: (f) => (f.time ? "" : "行の 1 段目が日付・作業日のとき（種類の段なら縦棒）"), draw: (c) => trendChart(c, "line") },
    { k: "area", n: "面", g: "trend", tip: "値の移り変わりを線と、その下を塗った面で描きます（量の大きさが目に入る）。列の段があれば列ごとの面を重ねる",
      icon: "M3 17h14M3 15l4-6 3 3 4-5 3 3v5H3z", fit: (f) => (f.time ? "" : "行の 1 段目が日付・作業日のとき"), draw: (c) => trendChart(c, "area") },
    { k: "control", n: "管理図", g: "trend", one: true, tip: "並びのままの値に、中心線（平均）と管理限界（±3σ）を引き、外れた点・偏りを色で知らせます（I 管理図）",
      icon: "M3 5h14M3 15h14M3 10h14M4 11l3-3 3 4 3-5 3 3", fit: (f) => (f.time && !f.additive ? "" : "行が日付・作業日の段で、値が平均などのとき（ばらつきの管理）"), draw: controlChart },
    { k: "xbar", n: "X̄-R管理図", g: "trend", tip: "行の段（日・ロットなど）を群にして、群の平均 X̄ と範囲 R の管理図を上下に描きます（群の大きさから A2・D3・D4 で管理限界）",
      icon: "M3 3h14M3 9h14M4 7l3-2 3 3 3-3 3 2M3 12h14M3 17h14M4 15l3-1 3 1 3-2 3 1", fit: (f) => (f.rows && f.numMeas ? "" : "行が日・ロットなどの順の段で、値に数のカラム（平均など）があるとき"), draw: xbarChart },
    { k: "swimlane", n: "スイムレーン", g: "trend", one: true, tip: "行の 1 段目（設備など）ごとのレーンに、時の段（日付・作業日）に沿って値の札を並べます（いつ・どこで・どれだけ）",
      icon: "M2 3h16M2 8h16M2 13h16M2 18h16M4 5h3v2H4zM9 10h4v2H9zM6 15h3v2H6zM14 5h3v2h-3z", fit: (f) => ((f.rows >= 2 || (f.rows && f.cols)) ? "" : "行の 1 段目にレーン（設備など）、行の 2 段目か列に日付・作業日の段があるとき"), draw: swimlaneChart },
    { k: "combo", n: "組み合わせ", g: "compare", tip: "値（系列）ごとに 棒・線・面 と 左・右の目盛り を組み合わせて 1 つのグラフに重ねます（本数の棒と平均の線、目標の線と実績の棒など。書式の「系列」で系列ごとに決められます）。列の段（品種など）と値 2 つ以上なら、1 つ目の値を列ごとの積み上げ棒、2 つ目からの値を全体の折れ線に（品種別の重量の積み上げと件数の線など）",
      icon: "M3 17h14M5 15v-5M9 15V8M13 15v-6M3 9l4-3 4 2 6-4", fit: (f) => (f.rows && (f.meas > 1 || f.cols) ? "" : "値が 2 つ以上（か列の段がある）とき。積み上げ棒＋折れ線は、列に段（品種など）を置き、値を 2 つ以上に"), draw: (c) => trendChart(c, "combo") },
    { k: "column", n: "縦棒", g: "compare", one: true, tip: "行の段ごとに縦の棒で比べます", icon: "M3 17h14M5 15V9M9 15V5M13 15v-4M16 15V8",
      fit: (f) => (f.rows && !f.time && !f.bin ? "" : "行が種類の段（設備・不良名など）のとき"), draw: (c) => barChart(c, "column", false) },
    { k: "bar", n: "横棒", g: "compare", one: true, tip: "行の段ごとに横の棒で比べます（名前が長いとき）", icon: "M3 3v14M3 5h10M3 9h14M3 13h6",
      fit: (f) => (f.rows && !f.time && !f.bin ? "" : "行が種類の段で、名前が長いとき"), draw: (c) => barChart(c, "bar", false) },
    { k: "lollipop", n: "ロリポップ", g: "compare", one: true, tip: "棒の代わりに細い線と点で比べます（項目が多くても軽く読める）", icon: "M3 17h14M5 15V9M9 15V5M13 15v-4M16 15V8M5 8.5h.1M9 4.5h.1M13 10.5h.1M16 7.5h.1",
      fit: (f) => (f.rows && !f.time && !f.bin ? "" : "行が種類の段（設備・不良名など）のとき"), draw: (c) => barChart(c, "lollipop", false) },
    { k: "pareto", n: "パレート図", g: "compare", one: true, tip: "大きい順の棒と累積の割合の線で、上位のどれだけで全体の 80% になるか（重点の項目）を見ます",
      icon: "M3 17h14M4 15V5M7 15V8M10 15v-4M13 15v-2M4 6c4-3 9-3 12-3", fit: (f) => (f.rows && !f.time && !f.bin && f.additive ? "" : "行が種類の段（不良名・設備など）で、値が件数・ロット数・合計のとき"), draw: paretoChart },
    { k: "waterfall", n: "ウォーターフォール", g: "part", one: true, tip: "行の段の並びのまま、値の増え（上へ）と減り（下へ）を前の棒の終わりから積み、終わりに計の棒を立てます（何がどれだけ足し引きされて今の数になったか）",
      icon: "M3 17h14M4 15V9M7 9V6M10 6v4M13 10V8M16 15V8", fit: (f) => (f.rows && !f.bin ? "" : "行に段（並べる項目）があるとき"), draw: waterfallChart },
    { k: "stack", n: "積み上げ", g: "part", one: true, tip: "行の段ごとの棒を、列の段（か 2 つ以上の足し上げる値）で積み上げます。高さ＝合計",
      icon: "M3 17h14M5 15v-4M5 11V7M10 15V9M10 9V4M15 15v-3M15 12V9", fit: (f) => (f.rows && (f.cols || f.addMeas > 1) && f.additive ? "" : "列に段があり（か足し上げる値が 2 つ以上）、値が件数・ロット数・合計のとき"), draw: (c) => stackChart(c, false) },
    { k: "stack100", n: "100%積み上げ", g: "part", one: true, tip: "積み上げを 100% にそろえ、行の段ごとの内訳の割合を比べます",
      icon: "M3 3h14M3 17h14M5 17V3M10 17V3M15 17V3M5 10h5M10 7h5M15 12h0", fit: (f) => (f.rows && (f.cols || f.addMeas > 1) && f.additive ? "" : "列に段があり（か足し上げる値が 2 つ以上）、値が件数・ロット数・合計のとき"), draw: (c) => stackChart(c, true) },
    { k: "hstack", n: "積み上げ横棒", g: "part", one: true, tip: "行の段ごとの横の棒を、列の段（か 2 つ以上の足し上げる値）で左から右へ積み上げます。長さ＝合計（名前が長い・項目が多いとき）",
      icon: "M3 3v14M3 5h5M8 5h4M3 10h8M11 10h5M3 15h3M6 15h4", fit: (f) => (f.rows && (f.cols || f.addMeas > 1) && f.additive ? "" : "列に段があり（か足し上げる値が 2 つ以上）、値が件数・ロット数・合計のとき"), draw: (c) => stackChart(c, false, true) },
    { k: "hstack100", n: "100%積み上げ横棒", g: "part", one: true, tip: "横の積み上げを 100% にそろえ、行の段ごとの内訳の割合を比べます（名前が長い・項目が多いとき）",
      icon: "M3 3v14M17 3v14M3 5h6M9 5h8M3 10h10M13 10h4M3 15h4M7 15h10", fit: (f) => (f.rows && (f.cols || f.addMeas > 1) && f.additive ? "" : "列に段があり（か足し上げる値が 2 つ以上）、値が件数・ロット数・合計のとき"), draw: (c) => stackChart(c, true, true) },
    { k: "stackarea", n: "積み上げ面", g: "part", one: true, tip: "時の流れに沿って、列の段の内訳を面で積み上げます（高さ＝合計。内訳の移り変わり）",
      icon: "M3 17h14M3 15l4-3 4 1 6-4v8H3zM3 11l4-4 4 2 6-5", fit: (f) => (f.time && f.cols && f.additive ? "" : "行の 1 段目が日付・作業日で、列に段があり、値が件数・ロット数・合計のとき"), draw: (c) => (isTime(c.d) ? trendChart(c, "stackarea") : stackChart(c, false)) },
    { k: "donut", n: "ドーナツ", g: "part", one: true, tip: "行の段の割合を輪で見ます（大きい順に 9 つ＋その他）。足し上げる値のとき",
      icon: "M10 3a7 7 0 1 0 7 7h-4a3 3 0 1 1-3-3zM12 3.3a7 7 0 0 1 4.7 4.7h-4.2", fit: (f) => (f.rows && f.additive && !f.time && !f.bin && !f.cols ? "" : "行が種類の段（列なし）で、値が件数・ロット数・合計のとき"), draw: donutChart },
    { k: "sankey", n: "サンキー図", g: "part", one: true, tip: "段から段への流れ（仕掛区分 → 設備など）を、太さが量の帯で描きます。行に段を 2〜3 つ（から → へ）か、行と列に段",
      icon: "M3 4h2v5H3zM3 12h2v4H3zM15 3h2v7h-2zM15 13h2v3h-2zM5 6c5 0 5-2 10-2M5 7.5c5 0 5 4 10 4M5 14c5 0 5 1 10 1.5", fit: (f) => ((f.rows >= 2 || (f.rows && f.cols)) && f.additive ? "" : "行に段を 2 つ（から → へ）か、行と列に段があり、値が件数・ロット数・合計のとき"), draw: sankeyChart },
    { k: "treemap", n: "ツリーマップ", g: "part", one: true, tip: "行の段の割合を四角の面積で敷き詰めます（項目が多い内訳。大きい物から目に入る）",
      icon: "M3 3h14v14H3zM11 3v14M3 11h8M11 8h6M14 8v9", fit: (f) => (f.rows && f.additive && !f.time && !f.bin && !f.cols ? "" : "行が種類の段（列なし）で、値が件数・ロット数・合計のとき"), draw: treemapChart },
    { k: "hist", n: "ヒストグラム", g: "dist", tip: "数の列を区間に分け、件数の山で傾向（ばらつき・偏り）を見ます",
      icon: "M3 17h14M4 15v-3M7 15V8M10 15V4M13 15V9M16 15v-4", fit: (f) => (f.bin ? "" : "行の 1 段目が数のカラムの区間のとき（選ぶと区間に分けます）"), draw: histChart },
    { k: "box", n: "箱ひげ図", g: "dist", tip: "行の段ごとに、数の列の分かれ方（中央値・四分位・外れ値）を並べて比べます",
      icon: "M6 3v3M6 14v3M4 6h4v8H4zM4 10h4M14 5v2M14 13v3M12 7h4v6h-4zM12 9h4", fit: (f) => (f.numMeas && f.rows && !f.time && !f.bin ? "" : "行が種類の段で、値に数のカラム（平均など）があるとき"), draw: boxChart },
    { k: "violin", n: "バイオリン", g: "dist", tip: "行の段ごとに、数の列の分布の形（山の数・偏り）を左右対称の形で並べて比べます。中に四分位と中央値",
      icon: "M6 3c-2 3 2 4 0 7s-2 4 0 7c2-3-2-4 0-7s2-4 0-7zM14 3c-2 4 2 5 0 7s-2 4 0 7c2-3-2-4 0-7s2-3 0-7z", fit: (f) => (f.numMeas && f.rows && !f.time && !f.bin ? "" : "行が種類の段で、値に数のカラム（平均など）があるとき"), draw: violinChart },
    { k: "heat", n: "ヒートマップ", g: "rel", one: true, tip: "行×列の値を色の濃さで見ます（日×直・曜日×時など、偏りの場所を探す）",
      icon: "M3 3h4v4H3zM8 3h4v4H8zM13 3h4v4h-4zM3 8h4v4H3zM8 8h4v4H8zM13 8h4v4h-4zM3 13h4v4H3zM8 13h4v4H8zM13 13h4v4h-4z", fit: (f) => (f.rows && f.cols ? "" : "行と列の両方に段があるとき"), draw: heatChart },
    { k: "scatter", n: "散布図", g: "rel", tip: "2 つの値の関係を点で見ます（1 つ目＝横・2 つ目＝縦。行の葉ごとに 1 点）。相関係数と直線つき",
      icon: "M3 3v14h14M6 13h.1M8 10h.1M10 11h.1M12 7h.1M14 6h.1M9 14h.1", fit: (f) => (f.numMeas >= 2 ? "" : "値に数のカラムが 2 つあるとき"), draw: scatterChart },
    { k: "bubble", n: "バブル", g: "rel", tip: "3 つの値の関係を、横・縦・円の大きさで見ます（行の葉ごとに 1 つの円）",
      icon: "M3 3v14h14M7 12h.1M7 12a2 2 0 1 0 0 .1M12 8a3 3 0 1 0 0 .1M14 13a1.5 1.5 0 1 0 0 .1", fit: (f) => (f.numMeas >= 3 || f.meas >= 3 ? "" : "値が 3 つあるとき"), draw: bubbleChart },
    { k: "diag45", n: "45度線管理図", g: "rel", tip: "2 つの値（2 通りの測り方・前後など）を横と縦にし、45 度の線からのずれ（偏り）と、差の ±3σ の帯（ばらつき）で一致を管理します",
      icon: "M3 3v14h14M4 16L16 4M4 12L12 4M8 16l8-8M8 11h.1M11 9h.1M13 6h.1", fit: (f) => (f.numMeas >= 2 ? "" : "値に数のカラムが 2 つあるとき"), draw: diag45Chart },
    { k: "none", n: "表だけ", g: "table", tip: "グラフを出さず、表だけを広く出します", icon: "M3 4h14v12H3zM3 8h14M3 12h14M8 4v12", fit: () => "", draw: null },
  ];
  /* ---- 答え → 表の形（行・列の葉。小計・総計を入れる）と表（集計表・ダッシュボードのパネルで同じ。版 3.37.0 で lotlist-pivot.js から移した） ---- */
  function buildModel(d, s) {
    const nr = d.dims.rows.length, nc = d.dims.cols.length, M = d.measures.length, split = dayAt(d) === 1;
    // セルの鍵は段の数と字（版 3.92.0。字の join だけだと、段の頭が空〈総計・行の全体〉と 1 段目が空の値〈「-」〉の [""] が同じ鍵になり、
    // 総計が「-」のまとまりの小計で上書きされた）
    const key = (r, c) => `${r.length}:${r.join(SEP)}\u001e${c.length}:${c.join(SEP)}`;
    const cellMap = new Map(d.cells.map((x) => [key(x.r, x.c), x.v]));
    const lab = (i, k) => (d.labels[i] || {})[k] ?? k;
    const leaves = (n, off, axis) => {
      if (!n) return [{ type: "all", path: [] }];
      const have = new Set(d.cells.filter((x) => x[axis].length === n).map((x) => x[axis].join(SEP)));
      const rank = Array.from({ length: n }, (_, i) => new Map((d.orders[off + i] || []).map((k, j) => [k, j])));
      const paths = [...have].map((p) => p.split(SEP)).sort((a, b) => { for (let i = 0; i < n; i++) { const x = rank[i].get(a[i]) ?? 1e9, y = rank[i].get(b[i]) ?? 1e9; if (x !== y) return x - y; } return 0; });
      const out = [];
      paths.forEach((p, k) => {
        out.push({ type: "data", path: p });
        // この段の頭が次の葉で変わる所に小計（下の段から）
        // 月で区切ったときは、月（1 段目）の小計はいつも出す
        if (s.sub || (axis === "r" && split)) for (let lv = s.sub ? n - 1 : 1; lv >= 1; lv--) {
          const next = paths[k + 1];
          if (!next || next.slice(0, lv).join(SEP) !== p.slice(0, lv).join(SEP)) out.push({ type: "sub", path: p.slice(0, lv) });
        }
      });
      if (s.grand) out.push({ type: "grand", path: [] });
      return out;
    };
    const rows = leaves(nr, 0, "r"), cols = leaves(nc, nr, "c");
    const value = (r, c, j) => { const v = cellMap.get(key(r.path, c.path)); return v ? v[j] : null; };
    return { nr, nc, M, rows, cols, value, lab, rowName: (r) => r.path.map((k, i) => lab(i, k)).join(" / "), colName: (c) => c.path.map((k, i) => lab(nr + i, k)).join(" / ") };
  }
  const rows0 = (m) => m.rows;
  /** names: {measName, dimName}（値・段の見せる名前。一覧は列の表示名を使う） */
  /* 表の自動の小数の桁（版 3.121.0。利用者の改良依頼 2026-11-17 の 1 の採点: 547.056 と 1,116.7 が同じ値の列で違った）:
     桁を決めていない値は、その値の表のどの数も同じ桁にする（いちばん大きい数が 1,000 以上なら 1 桁・1 以上なら 2 桁・ほかは 3 桁。整数だけなら整数） */
  let TDIG = null;
  const fixed = (v, dg) => v.toLocaleString("ja-JP", { minimumFractionDigits: dg, maximumFractionDigits: dg });
  function autoDigits(vals) {
    const ns = vals.filter((v) => typeof v === "number" && Number.isFinite(v));
    if (!ns.some((v) => !Number.isInteger(v))) return null;
    const top = Math.max(...ns.map(Math.abs));
    return top >= 1000 ? 1 : top >= 1 ? 2 : 3;
  }
  /** 表と同じ桁の数の字（vals … 表に並ぶ、その値の数） */
  function numAs(v, fm, vals) { TDIG = autoDigits(vals); try { return numText(v, fm); } finally { TDIG = null; } }
  function tableHtml(m, d, { measName, dimName, num = fmt, drill = false }) {
    // 明細の鍵（版 3.126.0。ダッシュボードの表のパネル）: セル・小計・総計・その他（上位に入った行の葉を keep に）
    const keep = drill && rows0(m).some((r) => r.type === "other") ? rows0(m).filter((r) => r.type === "data").map((r) => r.path) : null;
    const dk = (r, c, j) => (!drill ? "" : ` data-dr="${esc(JSON.stringify(r.type === "other" ? { r: [], c: c.path, m: j, keep } : { r: r.path, c: c.path, m: j }))}"`);
    const { nr, nc, M, rows, cols } = m;
    const auto = d.measures.map((x, j) => (x.dec != null ? null : autoDigits(rows.flatMap((r) => (m.allCols || cols).map((c) => m.value(r, c, j))))));
    const num0 = num;
    num = (v, j) => { TDIG = auto[j]; try { return num0 === fmt ? numText(v, null) : num0(v, j); } finally { TDIG = null; } };
    const mNames = d.measures.map((x) => measName(x));
    // 見出し: 列の段ごとの行（同じ頭はまとめる）＋値の名前の行（値が 2 つ以上か、列が無いとき）
    let head = "";
    const withMeasRow = M > 1 || !nc;
    const headRows = nc + (withMeasRow ? 1 : 0);
    const corner = `<th class="pv-corner" rowspan="${headRows}" colspan="${Math.max(1, nr)}">${esc(d.dims.rows.map((x) => dimName(x)).join(" ＞ "))}${nc ? `<small>${esc(d.dims.cols.map((x) => dimName(x)).join(" ＞ "))} →</small>` : ""}</th>`;
    for (let lv = 0; lv < nc; lv++) {
      let tr = lv === 0 ? corner : "";
      for (let i = 0; i < cols.length;) {
        const c = cols[i];
        if (c.type === "grand") { if (lv === 0) tr += `<th class="pv-gt" rowspan="${nc}" colspan="${M}">総計</th>`; i++; continue; }
        if (c.type === "sub" && c.path.length <= lv) { if (c.path.length === lv) tr += `<th class="pv-st" rowspan="${nc - lv}" colspan="${M}">${esc(m.lab(nr + lv - 1, c.path[lv - 1]))} 小計</th>`; i++; continue; }
        let j = i + 1;
        const pref = c.path.slice(0, lv + 1).join(SEP);
        while (j < cols.length && cols[j].type !== "grand" && cols[j].path.length > lv && cols[j].path.slice(0, lv + 1).join(SEP) === pref) j++;
        tr += `<th colspan="${(j - i) * M}">${esc(m.lab(nr + lv, c.path[lv]))}</th>`;
        i = j;
      }
      head += `<tr>${tr}</tr>`;
    }
    if (withMeasRow) head += `<tr>${nc ? "" : corner}${cols.map(() => mNames.map((n) => `<th class="pv-mh">${esc(n)}</th>`).join("")).join("")}</tr>`;
    // 本文: 行の見出し（同じ頭は縦にまとめる）＋数
    const span = (i, lv) => { let j = i + 1; const pref = rows[i].path.slice(0, lv + 1).join(SEP); while (j < rows.length && rows[j].type === "data" && rows[j].path.slice(0, lv + 1).join(SEP) === pref) j++; return j - i; };
    const body = rows.map((r, i) => {
      let th = "";
      if (r.type === "grand") th = `<th colspan="${Math.max(1, nr)}" class="pv-gt">総計</th>`;
      else if (r.type === "other") th = `<th colspan="${Math.max(1, nr)}" class="pv-ot" title="上位に入らなかった ${r.n} 行をまとめた値">その他（${r.n} 行）</th>`;   // 版 3.92.0
      else if (r.type === "sub") th = `<th colspan="${nr}" class="pv-st">${esc(m.rowName(r))} 小計</th>`;   // 段の数に関わらず全段にまたがらせる（列がずれない）
      else if (!nr) th = "<th>（全体）</th>";
      else for (let lv = 0; lv < nr; lv++) {
        const prev = rows[i - 1];
        const cont = prev && prev.type === "data" && prev.path.slice(0, lv + 1).join(SEP) === r.path.slice(0, lv + 1).join(SEP);
        if (!cont) th += `<th rowspan="${lv === nr - 1 ? 1 : span(i, lv)}">${esc(m.lab(lv, r.path[lv]))}</th>`;
      }
      const tds = cols.map((c) => d.measures.map((_, j) => { const v = m.value(r, c, j); return `<td class="${c.type === "grand" ? "pv-gtc" : c.type === "sub" ? "pv-stc" : ""}"${v == null ? "" : dk(r, c, j)}>${num(v, j)}</td>`; }).join("")).join("");
      return `<tr class="${r.type === "grand" ? "is-grand" : r.type === "sub" ? "is-sub" : r.type === "other" ? "is-other" : ""}">${th}${tds}</tr>`;
    }).join("");
    return `<thead>${head}</thead><tbody>${body}</tbody>`;
  }
  /* ---- 値の種類（版 3.39.0。サーバーの 前の版の aggregate と同じ鍵）。g: basic（よく使う）・stat（統計）・kind（種類）。param: 決める数 ---- */
  const AGGS = [
    { k: "sum", n: "合計", g: "basic" }, { k: "avg", n: "平均", g: "basic" }, { k: "min", n: "最小", g: "basic" }, { k: "max", n: "最大", g: "basic" },
    { k: "n", n: "個数", g: "basic", tip: "数に読める値の数" },
    { k: "median", n: "中央値", g: "stat" }, { k: "sd", n: "標準偏差", g: "stat", tip: "標本の標準偏差（n−1 で割る）" }, { k: "var", n: "分散", g: "stat" },
    { k: "range", n: "範囲", g: "stat", tip: "最大 − 最小" }, { k: "cv", n: "変動係数(%)", g: "stat", tip: "標準偏差 ÷ 平均 × 100" },
    { k: "q1", n: "25%点", g: "stat" }, { k: "q3", n: "75%点", g: "stat" }, { k: "iqr", n: "四分位範囲", g: "stat", tip: "75%点 − 25%点" },
    { k: "pct", n: "p%点", g: "stat", param: "p", tip: "小さい方から p% の所の値（90%点など）" }, { k: "mode", n: "最頻値", g: "stat", tip: "いちばん多く出た値（同じ数なら小さい方）" },
    { k: "cpk", n: "工程能力 Cpk", g: "stat", param: "spec", tip: "規格（下限・上限）に対する工程能力。min(上限−平均, 平均−下限) ÷ 3σ" },
    { k: "distinct", n: "種類の数", g: "kind", any: true, tip: "重複の無い値の数（数でない列も）" },
  ];
  const SHOWS = [["", "そのまま"], ["pct_total", "総計に対する%"], ["pct_row", "行の計に対する%"], ["pct_col", "列の計に対する%"], ["cum", "累計"], ["diff", "前との差"], ["rank", "順位（大きい順）"]];
  const aggOf = (k) => AGGS.find((a) => a.k === k);
  /** 値の名前（件数・ロット数・〇〇の平均・〇〇の90%点（累計）・計算〈版 3.50.0〉は［値÷1000］）。label(列) → 見せる列の名前。
      サーバーの aggregate.name と同じ字（系列の色・書式の鍵にもなる） */
  function measLabel(m, label = (c) => c) {
    const show = m.show ? `（${(SHOWS.find((x) => x[0] === m.show) || ["", ""])[1]}）` : "";
    // 割る数（版 3.103.0。基準の数 per）は計算の後ろに「÷稼働直」（サーバーの aggregate.name と同じ字）
    const calc = (m.expr ? exprText(m.expr) : m.per ? "値" : "") + (m.per ? `÷${m.per}` : "");
    const ex = calc ? `［${calc}］` : "";
    if (m.agg === "base") return (m.base || "") + show + ex;          // 基準の数そのもの（稼働直・稼働率 など）
    if (m.agg === "count" || m.agg === "lots") return (m.agg === "count" ? "件数" : "ロット数") + show + ex;
    const a = aggOf(m.agg) || AGGS[0];
    return `${label(m.column)}の${m.agg === "pct" ? `${m.p || 90}%点` : a.n}${show}${ex}`;
  }
  /** 計算の見せ方（÷1000 → 値÷1000。読めない式は書いたまま） */
  const exprText = (src) => (window.NumFormat && (NumFormat.showText ? NumFormat.showText(src) : NumFormat.expr(src).text)) || String(src);
  const byKey = new Map(DEFS.map((x) => [x.k, x]));
  const iconSvg = (k, size = 18) => { const x = byKey.get(k); return x ? `<svg class="pv-ico" viewBox="0 0 20 20" width="${size}" height="${size}" aria-hidden="true"><path d="${x.icon}"/></svg>` : ""; };
  /** 描く（形が分からなければ縦棒）。高さ: 横棒は行の数で伸ばす・ほかは 300 */
  /** ctx.H があればその高さ（ダッシュボードのパネル: パネルの大きさに合わせる） */
  /** ctx.colors があれば、描く間だけ系列の色を替える（描くのは同じ流れの中で終わるので、ほかの描き方に漏れない）。
      ctx.rowColor(名前) があれば、1 系列の棒を行ごとの色で塗る（ダッシュボード: 同じ種類はどのパネルでも同じ色） */
  /** 書式（fmt の桁・単位）で数を字にする（ダッシュボードの数字・合わせた表）。fmt が空なら fmt と同じ見せ方（丸めない） */
  function numText(v, fm) {
    // 値ごとの単位（版 3.92.0。measFmt が suffix に入れる）: 数の後ろに付ける（数の無い所には付けない）
    const tail = fm && fm.suffix && v != null && v !== "" ? fm.suffix : "";
    if (!fm || (fm.digits == null && !fm.unit && !fm.num)) return (TDIG != null && typeof v === "number" ? fixed(v, TDIG) : fmt(v)) + tail;
    const keep = F; F = fm;
    try { return nf(v) + tail; } finally { F = keep; }
  }
  /** 表のセル・数字の字（HTML）: 表示形式の色（[赤] など）か、書式の字の色（fm.ncolor）を付ける */
  function numHtml(v, fm) {
    if (v == null) return "–";
    const t = esc(numText(v, fm));
    const c = fm && fm.num && window.NumFormat && typeof v === "number" ? NumFormat.format(v / (DIVS[fm.unit] || [1])[0], fm.num).color : "";
    return c ? `<span style="color:${c}">${t}</span>` : t;
  }
  /** 値の桁（版 3.50.1。値ごとの dec）を書式に重ねる: 桁を決めた値は、その桁で書く（書式の桁・表示形式コードを決めていれば、そちらが先）。
      千・万の自動の割り算はせず（表の数は割らずに並べる）、書式で千・万を決めていればそれに従う */
  function measFmt(fm, m) {
    const f0 = fm || {};
    const f = !m || m.dec == null || f0.digits != null || f0.num ? f0 : { ...f0, digits: m.dec, unit: f0.unit && f0.unit !== "auto" ? f0.unit : "none" };
    // 値ごとの単位（版 3.92.0。m.utext）: パネルの書式の単位の字（表示形式の "t" など）を外し、この値の字を付ける。空の字は単位なし
    // 値ごとに単位を決めた値は、パネルの表示形式（"t" や小数の桁を含む書式コード）を引き継がず、値ごとの桁（m.dec。無ければ数に合わせる）で書く
    // （重量は 1 桁の t・ロット数は整数で単位なし、が値の段だけで決まる。パネルの小数 1 桁がロット数に .0 を付けていた）
    if (!m || m.utext == null) return f;
    const { num: _n, numUi: _u, ...rest } = f0;
    return { ...rest, digits: m.dec ?? f0.digits, unit: f0.unit && f0.unit !== "auto" ? f0.unit : "none", suffix: m.utext };
  }
  /** 列の見出しに出す値の名前（版 3.92.0）: 計算の式を出さない値（m.hideExpr）は式を外す。系列の色・書式の鍵は measLabel のまま */
  const measHead = (m, label) => (m && m.hideExpr && m.per ? perHead(m, label) : measLabel(m && m.hideExpr ? { ...m, expr: undefined } : m, label));
  /** 割った値の見出し（版 3.103.0。式は出さず、合計でないと分かる言葉: 重量（t/直）・ロット数（本/直）・重量の平均（÷稼働直））。
      主語は列（合計）か値の名前・括弧の中は値の単位（無ければ ÷割る数）。札・面・列の言葉はこの 1 か所で決める */
  function perHead(m, label = (c) => c) {
    const subj = m.agg === "sum" ? label(m.column) : measLabel({ ...m, expr: undefined, per: undefined, show: undefined }, label);
    const show = m.show ? `（${(SHOWS.find((x) => x[0] === m.show) || ["", ""])[1]}）` : "";
    const u = m.utext != null && String(m.utext).includes("/") ? String(m.utext) : `÷${m.per}`;
    return `${subj}（${u}）${show}`;
  }
  /** ctx.fmt（版 3.39.0）があれば、描く間だけ書式を当てる（数値ラベル・日付の形・桁・単位・縦軸・基準線・名前ごとの色） */
  function draw(kind, ctx) {
    const def = byKey.get(kind) || byKey.get("column");
    const H = ctx.H || (kind === "bar" || kind === "hstack" || kind === "hstack100" ? Math.max(260, Math.min(900, 26 * dataRows(ctx.m).length + 60)) : kind === "donut" ? 320 : kind === "diag45" ? 420 : kind === "xbar" ? 380 : 300);
    const keep = [COLORS, F, LBL.top, LBL.inside, USED, SER, SDEC, LDEC, CATF, DRL, RANK, OFF, PCTS, LPCT];
    DRL = !!ctx.drill;
    if (ctx.colors) COLORS = ctx.colors;
    CATF = ctx.catColor || null;
    RANK = ctx.rank || ((_, k) => k);
    const cd = ((ctx.d && ctx.d.dims) || {}).cols || [];
    OFF = cd.length === 1 && ["@equip", "@egroup"].includes(cd[0].column) ? 1 : 0;
    USED = new Map(); SER = new Map();
    F = ctx.fmt || {};
    // 値ごとの桁（版 3.50.1）: 数値ラベルは系列の値の桁（名前で引く）。名前の分からない所は、グラフにする値の桁。目盛りは自動のまま
    const ms = (ctx.d && ctx.d.measures) || [];
    SDEC = new Map(ctx.measName ? ms.filter((m) => m.dec != null).map((m) => [ctx.measName(m), m.dec]) : []);
    const m0 = ms[Math.min((ctx.s && ctx.s.chartAt) || 0, Math.max(ms.length - 1, 0))];
    LDEC = (m0 || {}).dec ?? null; LPCT = isPct(m0);
    PCTS = new Map(ctx.measName ? ms.map((m) => [ctx.measName(m), isPct(m)]) : []);
    const lb = F.labels || (ctx.s && ctx.s.labels ? "top" : "none");
    LBL.top = lb === "top" || lb === "both"; LBL.inside = lb === "inside" || lb === "both";
    try { const out = def.draw({ ...ctx, H }); return { ...out, used: [...USED], ser: [...SER] }; }
    finally { [COLORS, F, LBL.top, LBL.inside, USED, SER, SDEC, LDEC, CATF, DRL, RANK, OFF, PCTS, LPCT] = keep; }
  }
  /* ---- 計算列の札（版 3.121.0。利用者の改良依頼 2026-11-17 の 1。採点「計算列を集計表・グラフで使う」 の N）: 一覧の集計表と、ダッシュボードの組む所で
     同じ形・同じ言葉。カラムの欄の頭に「ƒx 計算列 n」のまとまり（畳める。画面ごとに覚える）、札の 2 段目は札の幅いっぱいに式と種類。
     2 段目は語の切れ目（空白と「 · 」の後ろ）でだけ折り、2 行まで（3 行目からは … で、吹き出しに全部）。読めない式は理由と直す口 */
  const FX_KEY = "tpa.calcfold.v1";
  const fxFolded = (where) => !!(TPA.local.get(FX_KEY, {}) || {})[where];
  function setFxFolded(where, on) { const a = { ...(TPA.local.get(FX_KEY, {}) || {}) }; a[where] = !!on; TPA.local.set(FX_KEY, a); }
  const FX_MARK = '<i class="fx-mark" aria-hidden="true">ƒx</i>';
  /** まとまりの見出し。n: 使える計算列の数・bad: 読めない式の数・add: 作る口の言葉・addAttr: 作る口の印 */
  function fxHead({ n, bad = 0, sub, add, addAttr, where }) {
    const folded = fxFolded(where);
    if (!n && !bad) {
      // 計算列が無い表は、作る口の 1 行だけ（版 3.121.0。前は「計算列はまだありません」の 3 行が欄の頭を取った）
      return `<div class="fx-head is-none">${FX_MARK}<button type="button" class="fx-add" ${addAttr}>${esc(add)}</button></div>`;
    }
    return `<div class="fx-head${folded ? " is-folded" : ""}"><span class="fx-hl">${FX_MARK}<b>計算列</b><span class="fx-n">${n}</span></span>`
      + `<button type="button" class="fx-fold" data-fx-fold="${esc(where)}" aria-expanded="${!folded}" title="計算列のまとまりを${folded ? "開きます" : "畳みます（元の列が上に来ます）"}">${folded ? "開く ▾" : "畳む ▴"}</button>`
      + `<small>${folded ? `${n + bad} 列を畳んでいます` : esc(sub)}</small><button type="button" class="fx-add" ${addAttr}>${esc(add)}</button></div>`;
  }
  const fxRawHead = () => '<div class="fx-head is-raw"><span class="fx-hl"><b>元の列</b></span><small>データの列</small></div>';
  /** 札の 2 段目（式と種類。読めない式は理由と直す口） */
  function fxLine({ formula, kind, bad, fixAttr = "", fix = "表示列で直す ›" }) {
    if (bad) return `<div class="fx-l"><span class="nw fx-why">式が読めません</span><span class="fx-dot"> · </span><button type="button" class="nw fx-fix" ${fixAttr}>${fix}</button></div>`;
    return `<div class="fx-l"><code>= ${esc(formula)}</code>${kind ? `<span class="fx-dot"> · </span><span class="nw">${esc(kind)}</span>` : ""}</div>`;
  }
  /** 札の吹き出し: 名前・式（全部） */
  const fxTip = (name, formula, bad) => `${name}（計算列。一覧の表示列で作った列）\n= ${formula}${bad ? "\n式が読めません。表示列の「この列の作り方」で直してください" : ""}`;

  window.LotListPivotCharts = { DEFS, barsNamed, areaNamed, longModel, ltOpts, capPick, CAP_BASE, CAP_UNIT, GROUPS, get: (k) => byKey.get(k), oneValue, draw, iconSvg, fmt, short, numText, numAs, numHtml, textW, fitW, AGGS, SHOWS, aggOf, measLabel, measHead, perHead, exprText, measFmt, dayAt, isDay, isTimeDim, isMonthDim, ADDITIVE, COLORS, buildModel, tableHtml, autoDigits, CAT, catColors, fewColors,
    fx: { head: fxHead, rawHead: fxRawHead, line: fxLine, tip: fxTip, MARK: FX_MARK, folded: fxFolded, setFolded: setFxFolded } };
})();
