/* =========================================================================
   ダッシュボードの稼働のパネル（版 3.46.0。利用者の要望 2026-10-21 の 1・2）。数はサーバー（前の版の operation・前の版の dashboard の _ops_answer）
   - 稼働（gantt）: 選んだ設備（選ばなければすべて）を 1 枚のガントチャートに並べ、行の右に稼働率（勤務時間＝直の時間に対する稼働の割合）。
     横は期間の時間。勤務時間の外は斜線の地（稼働率の分母に入らない時間）・直の境に細い線・作業は棒（色分けの列を選べば、その値ごとの色）
   - ABC 分析と換算係数（abc）: 設備ごと（札で切り替え。全設備も）に、品種を量の大きい順に並べ、累積構成比で A・B・C に分け、
     1 本あたりの平均作業時間 ÷ 基準 ＝ 換算係数 と、換算本数を出す。広いパネルは左にパレート図（棒＝ABC の色・線＝累積構成比）
   パネルの大きさに合わせて描く（スクロールしない）。入らない設備・品種は「ほか n」と下に出す
   ========================================================================= */
(function () {
  "use strict";
  const { esc } = TPA;
  const WORK = "#2f7d78";
  // ABC は順位なので 1 つの色（藍）の濃淡（A＝濃い → C＝淡い。字は A・B が白・C が墨）。ガントの色分けとは色を分ける（同じ色で別の意味にしない: 2026-10-ops の 1 回目の採点）
  /* 段は A・B・C に限らない（版 3.51.0。利用者の要望 2026-10-22）: 段の数（ranks.count）に合わせて、同じ藍の濃淡を A（濃い）→ 最後（淡い）に割り振る。
     3 段なら今までの 3 色。4 段以上は A → B の色 → C の色を 2 つの区間で等分する。字は地との差（明るさ）で白か墨 */
  const hex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const mix = (a, b, t) => "#" + a.map((v, i) => Math.round(v + (b[i] - v) * t).toString(16).padStart(2, "0")).join("");
  const lum = (h) => hex(h).map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }).reduce((a, v, i) => a + v * [0.2126, 0.7152, 0.0722][i], 0);
  /** 塗った面の上の字: 白との差が 4.5 以上なら白、でなければ墨（段が多いときの中間の藍は墨でも 4.5 に届かないので、黒。段の色の字はどれもここで決める） */
  const INK = "#1b2733";
  const onFill = (c) => (1.05 / (lum(c) + 0.05) >= 4.5 ? "#fff" : (lum(c) + 0.05) / (lum(INK) + 0.05) >= 4.5 ? INK : "black");
  const rank = (c, n) => ({ c, n, f: onFill(c) });
  const RANK = { A: rank("#24446a", "A"), B: rank("#4d6e96", "B"), C: rank("#c3ccd5", "C") };
  const STOPS = [RANK.A.c, RANK.B.c, RANK.C.c].map(hex);
  function rankStyle(ri, count, name) {
    if (count <= 3) { const r = [RANK.A, RANK.B, RANK.C][Math.min(ri, 2)] || RANK.C; return { ...r, n: name || r.n }; }
    const t = Math.min(1, ri / (count - 1)), c = t <= 0.5 ? mix(STOPS[0], STOPS[1], t * 2) : mix(STOPS[1], STOPS[2], (t - 0.5) * 2);
    return { c, n: name, f: onFill(c) };
  }
  /** 答えの段の決まり（無ければ今までの A 70%・B 90%） */
  const ranksOf = (cur, o) => cur.ranks || { each: o.rankBy === "each", lims: o.lims || [o.a || 70, o.b || 90], count: o.rankBy === "each" ? (cur.items || []).length : (o.lims || [0, 0]).length + 1 };
  const qWordOf = (q) => (q === "lots" ? "本数" : q === "time" ? "負荷" : `${q}`);
  const rankName = (i) => { let s = ""; for (i += 1; i > 0; i = Math.floor((i - 1) / 26)) s = String.fromCharCode(65 + ((i - 1) % 26)) + s; return s; };
  // ガントの棒の色分け: 白い字が 4.5 以上で読める濃さ（琥珀 #c27a1e は 3.4 で読みにくかった）。藍は ABC の色なので使わない
  const CATS = ["#9a5f12", "#0f6f63", "#5e46a8", "#4a7318", "#953f68", "#5a6f77", "#7a5410", "#2f5f7a"];
  const ms = (s) => Date.parse(String(s).replace(" ", "T"));
  const pad2 = (n) => String(n).padStart(2, "0");
  const pct = (r) => (r == null ? "–" : `${(r * 100).toFixed(r < 0.1 ? 1 : 0)}%`);
  const hours = (min) => (min >= 600 ? `${Math.round(min / 60)}` : `${(min / 60).toFixed(1)}`) + " 時間";
  const hm = (t) => { const d = new Date(t); return `${d.getHours()}:${pad2(d.getMinutes())}`; };
  const WD = "日月火水木金土";
  // 区間を出せないわけの短い言い方（行の札。版 3.47.0。サーバー 前の版の operation の WHY と同じ順の言葉）。
  // 「作業終了が空」は「終了の記録なし」: 同じ行の作業中の棒（作業終了がまだ無い）と取り違えない言い方（2026-10-ops4 の 3 回目で決めた T）
  const WHY_SHORT = { "作業終了が空": "終了の記録なし", "作業終了に時刻が無い": "終了に時刻なし", "作業終了が日時と読めない": "終了が読めない",
    "作業終了が作業開始より前": "終了が開始より前", "作業開始が日時と読めない": "開始が読めない" };
  const whyShort = (why) => { const ks = Object.keys(why || {}); if (!ks.length) return ""; const w = WHY_SHORT[ks[0]] || ks[0]; return ks.length > 1 ? `${w} ほか` : w; };
  const dayText = (t) => { const d = new Date(t); return `${d.getMonth() + 1}/${d.getDate()}(${WD[d.getDay()]})`; };
  /** 字の幅（px）と、幅に入る字（入らなければ「…」）。グラフと同じ測り方（lotlist-pivot-charts.js。版 3.47.0 で字の数の見積もりから替えた） */
  const textW = (s, px, weight) => window.LotListPivotCharts.textW(s, px, weight);
  const fitW = (s, w, px, weight) => window.LotListPivotCharts.fitW(s, w, px, weight);

  // 作業中（作業終了がまだ無い）の棒に重ねる斜線の模様（稼働とロットの流れで同じ）
  const RUN_PAT = '<pattern id="ogRun" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">'
    + '<line x1="0" y1="0" x2="0" y2="7" stroke="#fff" stroke-opacity=".4" stroke-width="3"/></pattern>';

  /* ---------------- 稼働（ガントチャート） ---------------- */
  // 区分の色: 一度決めた色は、この頁の間（元と列ごと）変えない。新しく出た区分には次の色。
  // 出た順や、範囲に出た区分だけで並べて決めると、横の範囲を替えるたびに色が入れ替わる（版 3.161.0。採点 2026-12-ganttwin の作った後の指摘）
  const catMemo = new Map();
  function catColors(key, names) {
    let m = catMemo.get(key);
    if (!m) catMemo.set(key, (m = new Map()));
    names.forEach((n) => { if (!m.has(n)) m.set(n, CATS[m.size % CATS.length]); });
    return m;
  }
  function gantt(box, p, d, W, H) {
    const eqs = d.equips || [];
    if (!eqs.length) { box.innerHTML = '<p class="dp-empty">当たる設備がありません</p>'; return ""; }
    const r0 = d.range || [], lo = ms(`${r0[0]} 00:00:00`), hi0 = ms(`${r0[1]} 00:00:00`) + 86400000;
    // 横の範囲: 設備ごとの見る範囲（サーバーの view: 勤務時間の最初〜最後を、期間の作業の始め・終わりまで広げた物。版 3.47.0）を合わせた範囲。
    // 期間より前から続く作業・いま動いている作業は、範囲の端で切って「続く」の印を付ける（前は範囲を作業に合わせて広げ、何十時間もの作業で図が縮んだ）
    let x0 = Infinity, x1 = -Infinity;
    eqs.forEach((e) => { if (e.view) { x0 = Math.min(x0, ms(e.view[0])); x1 = Math.max(x1, ms(e.view[1])); } });
    if (!Number.isFinite(x0)) eqs.forEach((e) => { (e.windows || []).forEach((w) => { x0 = Math.min(x0, ms(w[0])); x1 = Math.max(x1, ms(w[1])); }); });
    if (!Number.isFinite(x0)) { x0 = lo; x1 = hi0; }
    const span = Math.max(3600000, x1 - x0);
    // 区分は多い順（同じ数は名の順）に、初めて出た区分の色を決める
    const nCat = new Map();
    eqs.forEach((e) => (e.ops || []).forEach((o) => { if (o[3]) nCat.set(o[3], (nCat.get(o[3]) || 0) + 1); }));
    const colorOf = catColors(`${p.source || ""}|${(p.ops || {}).color || ""}`, [...nCat.keys()].sort((a, b) => nCat.get(b) - nCat.get(a) || (a < b ? -1 : a > b ? 1 : 0)));
    const cats = [...colorOf.keys()].filter((c) => nCat.has(c)); // 凡例も色を決めた順（範囲を替えても凡例の場所が動かない）
    const legend = cats.length > 1 || (cats.length === 1 && (p.ops || {}).color);
    const AX = 38, FOOT = 20;
    const LW = Math.max(44, Math.min(Math.max(120, W * 0.2), Math.max(...eqs.map((e) => textW(e.name, 12.5, 700))) + 16));
    const RW = W >= 620 ? 156 : W >= 420 ? 92 : 56;
    const TW = Math.max(60, W - LW - RW - 8);
    const avail = H - AX - FOOT;
    let rh = Math.min(64, Math.floor(avail / eqs.length));
    let shown = eqs;
    if (rh < 14) { rh = 14; shown = eqs.slice(0, Math.max(1, Math.floor(avail / 14))); }
    const X = (t) => LW + ((t - x0) / span) * TW;
    const g = [];
    // 時刻の目盛り（幅に合わせて 1・2・3・6・12 時間おき）
    const days = (x1 - x0) / 86400000, stepH = [1, 2, 3, 4, 6, 12, 24].find((h) => (TW / (span / 3600000)) * h >= (days > 1.5 ? 34 : 30)) || 24;
    const first = new Date(x0); first.setMinutes(0, 0, 0);
    // 1 日おきの目盛りは 0 時だけになり、何も言わない。日付の札に任せる（ロットの流れと同じ。版 3.189.0。前は 14 日の範囲で「0 0 0 …」だけだった）
    const hourly = stepH < 24 || !eqs.some((e) => (e.days || []).length);
    // 「いま」は目盛りの段に、線の真上の目盛りとして置く。重なる時の数は書かない（日付の札に食い込まない。版 3.189.0）
    const now = ms(d.now || ""), nowOn = now >= x0 && now <= x1, nowW = textW("いま", 11, 700) / 2;
    const nowX = Math.max(LW + nowW, Math.min(LW + TW - nowW, X(now)));
    for (let t = first.getTime(); hourly && t <= x1; t += 3600000) {
      if (t < x0) continue;
      const h = new Date(t).getHours();
      // 端の目盛りは図の内へ寄せる（範囲を時で決めると端に目盛りが来て、左の「時」・右の「稼働率」に付いた。版 3.161.0）
      const tx = X(t), side = tx - LW < 10 ? -1 : LW + TW - tx < 10 ? 1 : 0;
      const near = nowOn && Math.abs(tx - nowX) < nowW + textW(String(h), 11) / 2 + 4 + (side ? 5 : 0);
      if (h % stepH === 0 && !near) g.push(`<text class="og-tick" x="${tx - side}" y="${AX - 4}" text-anchor="${["start", "middle", "end"][side + 1]}">${h}</text>`);
    }
    // 日の区切り（版 3.48.0。利用者の要望 2026-10-21 の 3 回目の 4）: サーバーの作業日の区切り（現場歴なら 7:00〜翌 7:00・太陽暦なら 0 時〜）に
    // 境の線と日付の札を引く（前は現場歴でも暦の 0 時に引き、日付の札が作業日とずれた）。設備で区切りが違えば（勤務体系が違う）、その行だけ自分の区切り
    const dayKey = (e) => (e.days || []).map((x) => x[0]).join();
    const counts = new Map(); eqs.forEach((e) => { if ((e.days || []).length) counts.set(dayKey(e), (counts.get(dayKey(e)) || 0) + 1); });
    const mainKey = [...counts.entries()].sort((u, v) => v[1] - u[1])[0]?.[0] || "";
    const mainDays = (eqs.find((e) => dayKey(e) === mainKey) || {}).days || [];
    const basisWord = d.basis === "cal" ? "太陽暦" : "現場歴";
    // 日付の札: 曜日つきが 1 日の幅に入らなければ月/日だけにし、それも入らなければ何日かおきに書く（版 3.189.0。前は 1 つも出ず、どの日か読めなかった）
    const span1 = (x) => [Math.max(LW, X(ms(x[0]))), Math.min(LW + TW, X(ms(x[1])))], noon = (x) => ms(`${x[2]} 12:00:00`);
    const dw = Math.max(1, ...mainDays.map((x) => { const [a, b] = span1(x); return b - a; }));
    const widest = (f) => Math.max(0, ...mainDays.map((x) => textW(f(noon(x)), 12, 700))) + 6, brief = (t) => dayText(t).replace(/\(.+\)$/, "");
    const word = dw > widest(dayText) ? dayText : brief, every = word === brief ? Math.max(1, Math.ceil(widest(brief) / dw)) : 1;
    // 間を空けて書くとき、範囲の端で切れた最初の日は飛ばす（切れた日の細い所に書くと、次の札までの間がそろわない）
    const skip = every > 1 && mainDays.length > 1 && span1(mainDays[0])[1] - span1(mainDays[0])[0] < dw * 0.9 ? 1 : 0;
    mainDays.forEach((x, i) => {
      const [a] = span1(x), b = i < skip || (i - skip) % every ? a : span1(mainDays[Math.min(i + every, mainDays.length) - 1])[1];
      if (i) g.push(`<line class="og-day" x1="${a}" x2="${a}" y1="${AX + 1}" y2="${AX + shown.length * rh}"/>`);      // 目盛りの字に掛けない
      const t = noon(x), lbl = word(t);
      if (b - a > textW(lbl, 12, 700) + 6) g.push(`<text class="og-dayl" x="${a + 3}" y="11">${lbl}<title>${esc(`${dayText(t)} の作業日（${basisWord}）: ${hm(ms(x[0]))}〜翌 ${hm(ms(x[1]))}`)}</title></text>`);
    });
    if (hourly) g.push(`<text class="og-tick og-unit" x="${LW - 6}" y="${AX - 4}" text-anchor="end">時</text>`);
    g.push(`<text class="og-head" x="${LW + TW + 10}" y="${AX - 4}">稼働率${RW >= 156 ? '<tspan class="og-headsub" dx="40">稼働/勤務 h</tspan>' : ""}<title>稼働率 ＝ 作業していた時間 ÷ 勤務時間（直の時間）</title></text>`);
    shown.forEach((e, i) => {
      const y = AX + i * rh, bh = Math.max(8, Math.round(rh * 0.62)), by = y + (rh - bh) / 2;
      g.push(`<g class="og-row${i % 2 ? " is-alt" : ""}" data-i="${i}"><rect class="og-off" x="${LW}" y="${y + 1}" width="${TW}" height="${rh - 2}"/>`);
      (e.windows || []).forEach((w, k) => {
        const a = X(ms(w[0])), next = e.windows[k + 1];
        // 次の直との 1.5px 未満の間は埋める（勤務の外の斜線が、点のよごれに見えた）
        let b = X(ms(w[1])); if (next && X(ms(next[0])) - b < 1.5) b = X(ms(next[0])) + 0.5;
        g.push(`<rect class="og-on" x="${a}" y="${y + 1}" width="${Math.max(0, b - a)}" height="${rh - 2}"><title>${esc(`${w[2]}（${w[3].slice(5).replace("-", "/")}）${hm(ms(w[0]))}〜${hm(ms(w[1]))}`)}</title></rect>`);
        // 直の境の線は、日ごとの目盛りになる長い範囲では日の境だけに（短い作業の棒と紛れる。版 3.189.0）
        if (k && (hourly || e.days.some((x) => x[0] === w[0]))) g.push(`<line class="og-sep" x1="${a}" x2="${a}" y1="${y + 1}" y2="${y + rh - 1}"/>`);
      });
      if ((e.days || []).length && dayKey(e) !== mainKey) e.days.slice(1).forEach((x) => { const a = X(ms(x[0])); if (a > LW && a < LW + TW) g.push(`<line class="og-day is-own" x1="${a}" x2="${a}" y1="${y + 1}" y2="${y + rh - 1}"><title>${esc(`${e.name} の作業日の区切り（勤務体系 ${e.pattern || "なし"}）`)}</title></line>`); });
      // 棒の字は、次の棒の始まりまでに入るときだけ（版 3.47.0。前は棒の幅だけを見て、重なる次の棒が字の上に描かれた）
      const starts = (e.ops || []).map((o) => X(Math.max(ms(o[0]), x0))).sort((u, v) => u - v);
      (e.ops || []).forEach((o) => {
        const t0 = ms(o[0]), t1 = ms(o[1]), cutL = t0 < x0, cutR = t1 > x1, run = o[5] === "r";
        const a = X(Math.max(t0, x0)), b = Math.max(a + 1.5, X(Math.min(t1, x1))), c = o[3] ? colorOf.get(o[3]) || WORK : WORK;
        const min = Math.round((t1 - t0) / 60000), long = min >= 1440 ? `${(min / 60).toFixed(1)} 時間` : `${min} 分`;
        const tip = `${o[2] || "作業"}${o[4] > 1 ? `（${o[4]} 本に分割）` : ""}\n${dayText(t0)} ${hm(t0)}〜${run ? "いま（作業終了がまだありません）" : `${t1 - t0 >= 86400000 || new Date(t0).getDate() !== new Date(t1).getDate() ? `${dayText(t1)} ` : ""}${hm(t1)}`}（${long}）`
          + `${o[5] === "c" || cutL ? "\n期間より前から続いている作業" : ""}${o[3] ? `\n${(p.ops || {}).color || ""}: ${o[3]}` : ""}`;
        g.push(`<rect class="og-bar${run ? " is-run" : ""}" x="${a}" y="${by}" width="${b - a}" height="${bh}" rx="2" fill="${c}"><title>${esc(tip)}</title></rect>`);
        if (run) g.push(`<rect class="og-run" x="${a}" y="${by}" width="${b - a}" height="${bh}" rx="2"/>`);       // 作業中: 斜めの縞（色だけで分けない）
        // 続く印は、入る幅の棒にだけ（細い棒では白い印が淡い地に出て見えない）
        const wide = b - a >= 7;
        if (cutL && wide) g.push(`<path class="og-cut" d="M${a + 5} ${by + 2}L${a + 1.5} ${by + bh / 2}L${a + 5} ${by + bh - 2}"/>`);   // ‹ 前から続く
        if ((cutR || run) && wide) g.push(`<path class="og-cut" d="M${b - 5} ${by + 2}L${b - 1.5} ${by + bh / 2}L${b - 5} ${by + bh - 2}"/>`);   // › 後ろへ続く
        const room = Math.min(b, starts.find((sx) => sx > a + 0.5) ?? Infinity) - a;
        if (o[2] && rh >= 18 && room > textW(o[2], 11) + 8 + (cutL ? 6 : 0)) g.push(`<text class="og-bl${run ? " is-run" : ""}" x="${a + 4 + (cutL ? 6 : 0)}" y="${by + bh / 2 + 3.6}">${esc(o[2])}</text>`);
      });
      // 棒の無い行は、そのわけを行の中に出す（前は空の行で、出ないのか作業が無いのか分からなかった。版 3.47.0）
      const why = Object.entries(e.why || {}).map(([k, n]) => `${k} ${n} 本`).join("・");
      const msg = e.error ? `読めません: ${e.error}` : !(e.ops || []).length ? (e.noEnd ? `作業 ${e.count} 本の区間が分かりません（${why}）` : "この期間の作業はありません") : "";
      if (msg && rh >= 14) {     // 字の下に地を敷き（直の境の線が字を貫かない）、「いま」の線が掛かるなら線の右へ（入らなければ線の手前で止める）
        const bold = e.error || e.noEnd ? 700 : 400, full = textW(msg, 12, bold), hit = nowOn && X(now) > LW + 2 && X(now) < LW + 14 + full, right = LW + TW - 8;
        const past = hit && X(now) + 10 + full <= right, tx = past ? X(now) + 10 : LW + 8, t = fitW(msg, (hit && !past ? Math.max(X(now) - 8, tx + 60) : right) - tx, 12, bold);
        g.push(`<rect class="og-on" x="${tx - 4}" y="${y + 1}" width="${textW(t, 12, bold) + 8}" height="${rh - 2}"/>`);
        g.push(`<text class="og-msg${bold > 400 ? " is-warn" : ""}" x="${tx}" y="${y + rh / 2 + 4}">${esc(t)}<title>${esc(msg)}</title></text>`);
      }
      else if (e.noEnd && rh >= 14) {     // 棒はあるが、区間の分からない作業がある: 行の右の端に琥珀の丸い札「区間なし n・わけ」（入らなければ「区間なし n」）
        const tip = `${e.name}: 作業 ${e.count} 本のうち ${e.noEnd} 本は区間が分からないので棒にしていません（${why}）。稼働率にも入りません`;
        let t = `区間なし ${e.noEnd}・${whyShort(e.why)}`;
        if (rh < 18 || textW(t, 11, 700) + 20 > Math.min(TW * 0.4, 260)) t = `区間なし ${e.noEnd}`;
        const tw = textW(t, 11, 700), ph = Math.min(Math.max(rh - 4, 14), 18), py = y + (rh - ph) / 2, right = LW + TW - 6;
        const px = (nowOn && X(now) < right + 2 && X(now) > right - tw - 18 ? X(now) - 4 : right) - tw - 16;   // 「いま」の線が字を横切るなら、線の手前へ
        g.push(`<g class="og-nb"><rect class="og-nbr" x="${px}" y="${py}" width="${tw + 16}" height="${ph}" rx="${ph / 2}"/><text class="og-nend" x="${px + 8}" y="${py + ph / 2 + 3.4}">${esc(t)}</text><title>${esc(tip)}</title></g>`);
      }
      g.push(`<text class="og-name${e.error ? " is-err" : ""}" x="${LW - 8}" y="${y + rh / 2 + 4}" text-anchor="end">${esc(fitW(e.name, LW - 10, 12.5, 700))}<title>${esc(e.error ? `${e.name}: ${e.error}` : `${e.name}　勤務体系: ${e.pattern || "なし（稼働率を出せません）"}`)}</title></text>`);
      // 稼働率: 数（太字）と細い棒（勤務時間に対する割合）。広いときは稼働／勤務の時間も
      const rx = LW + TW + 10, rate = e.rate, bw = RW >= 156 ? RW - 42 - 66 - 10 : RW >= 92 ? RW - 42 - 10 : 0;
      const tipR = e.error ? `${e.name}: 読めないので稼働率を出せません` : e.rate == null ? `${e.name}: 勤務体系が無いので稼働率を出せません（マスタ管理の「勤務体系」）` : `${e.name}: 稼働 ${hours(e.busyMin)} ／ 勤務 ${hours(e.shiftMin)}${e.outsideMin ? `（勤務時間の外の稼働 ${hours(e.outsideMin)}）` : ""}`;
      g.push(`<text class="og-rate" x="${rx}" y="${y + rh / 2 + 4}">${pct(rate)}<title>${esc(tipR)}</title></text>`);
      if (bw > 14 && rate != null) {
        const bx = rx + 42;
        g.push(`<rect class="og-rtrack" x="${bx}" y="${y + rh / 2 - 3}" width="${bw}" height="6" rx="3"/><rect class="og-rfill" x="${bx}" y="${y + rh / 2 - 3}" width="${Math.min(1, rate) * bw}" height="6" rx="3"/>`);
        if (RW >= 156) g.push(`<text class="og-rsub" x="${bx + bw + 6}" y="${y + rh / 2 + 4}">${(e.busyMin / 60).toFixed(1)}/${(e.shiftMin / 60).toFixed(0)}<title>${esc(tipR)}</title></text>`);
      }
      g.push("</g>");
    });
    // いま（範囲がいまを含むとき。右の端・左の端に置いたいまも引く: 版 3.161.0）。字は線の真上（図の外へは出ない）
    const bottom = AX + shown.length * rh;
    if (nowOn) {
      const nx = X(now);
      g.push(`<line class="og-now" x1="${nx}" x2="${nx}" y1="${AX - 2}" y2="${bottom}"/>`);
      g.push(`<text class="og-nowl" x="${nowX}" y="${AX - 4}" text-anchor="middle">いま</text>`);
    }
    const leg = legend ? `<span class="og-leg">${cats.slice(0, 8).map((c) => `<span><i style="background:${colorOf.get(c)}"></i>${esc(c)}</span>`).join("")}${cats.length > 8 ? `<span>ほか ${cats.length - 8}</span>` : ""}</span>` : "";
    box.innerHTML = `<div class="og-wrap"><svg class="og-svg" viewBox="0 0 ${W} ${AX + shown.length * rh + 2}" width="${W}" height="${AX + shown.length * rh + 2}" role="img" aria-label="設備の稼働のガントチャート">`
      + `<defs><pattern id="ogHatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="6" height="6" fill="#f3f4f5"/><line x1="0" y1="0" x2="0" y2="6" stroke="#dde1e4" stroke-width="2"/></pattern>`
      + `${RUN_PAT}</defs>`
      + g.join("") + "</svg>"
      + `<div class="og-foot"><span class="og-key"><span><i class="og-k-on"></i>勤務時間</span><span><i class="og-k-off"></i>勤務の外</span>${legend ? "" : `<span><i style="background:${WORK}"></i>作業</span>`}`
      + `${eqs.some((e) => (e.ops || []).some((o) => o[5] === "r")) ? '<span title="作業終了がまだ無い、いちばん新しい作業（いままでの区間）"><i class="og-k-run"></i>作業中</span>' : ""}</span>${leg}</div></div>`;
    // 横の範囲の札と面が読む様子（決めた範囲・答えのいま・描いた範囲）。開いている面は合わせ直す
    box.querySelector(".og-wrap").__ow = { w: winOf(p), now, s: [x0, x1] };
    if (winPopEl && winPopEl.__repaint && box.closest(".db-p")) winPopEl.__repaint();
    const more = eqs.length - shown.length;
    return more > 0 ? `ほか ${more} 台（パネルを高くすると出ます）` : "";
  }

  /* ---------------- 稼働のガントの横の範囲（版 3.161.0。利用者の要望 2026-12-14 #25「期間を日付・時間の単位で決めたい・そこにいまがあれば線」。採点 2026-12-ganttwin の E） ----------------
     w ＝ {mode: "now", h: 時間, at: いまの置き場 0〜1}（いまに付いて動く h 時間）・{mode: "fix", from, to}（日時で決めた範囲。時の単位）・null（期間の日）。
     答えは窓（operation::view_window）が w で読んだ範囲（d.window）。覚えは dashboard.js（この PC の見え方。tpa.dash.v1 の gwin）。
     操作はパネルの添え書きの行の右の札（範囲 期間の日・6〜72 時間｜いまを 中央・右から 1/4・右の端｜日時… と、日時の範囲を送る ◀ ▶）。
     入らない幅では長さと置き場を 1 つの札（「24 時間・右から 1/4 ▾」。押すと面）に畳む。どの札も「範囲を替えた」の知らせ（dash:gwin）をパネルへ出すだけ */
  const WIN_HS = [6, 12, 24, 48, 72];
  const WIN_ATS = [[0.5, "中央"], [0.75, "右から 1/4"], [1, "右の端"]];
  const HOUR = 3600000;
  const ymdhm = (t) => { const x = new Date(t); return `${x.getFullYear()}-${pad2(x.getMonth() + 1)}-${pad2(x.getDate())} ${pad2(x.getHours())}:${pad2(x.getMinutes())}`; };
  const mdhm = (t) => { const x = new Date(t); return `${x.getMonth() + 1}/${x.getDate()} ${hm(t)}`; };
  const winOf = (p) => { const w = (p.ops || {}).win; return w && (w.mode === "now" || w.mode === "fix") ? w : null; };
  /** 範囲を決めたか（題に期間の日を言わない。dashboard-editor.js の autoTitle） */
  const winOn = (p) => !!winOf(p);
  /** 答えの範囲 [はじめ, おわり]（ms）。範囲を決めていなければ期間の日の範囲（設備の見る範囲を合わせた物） */
  function winSpan(d) {
    if (d.window) return [ms(d.window[0]), ms(d.window[1])];
    let a = Infinity, b = -Infinity;
    (d.equips || []).forEach((e) => { if (e.view) { a = Math.min(a, ms(e.view[0])); b = Math.max(b, ms(e.view[1])); } });
    return Number.isFinite(a) ? [a, b] : null;
  }
  /** 範囲の字（添え書き）: 「10/3 4:30〜10/4 4:30・24 時間（いまに付いて動く）」 */
  function winText(p, d) {
    const s = winSpan(d); if (!s) return "";
    const same = new Date(s[0]).toDateString() === new Date(s[1] - 1).toDateString();
    return `${mdhm(s[0])}〜${same ? hm(s[1]) : mdhm(s[1])}・${winH(s)} 時間${(winOf(p) || {}).mode === "now" ? "（いまに付いて動く）" : ""}`;
  }
  const winH = (s) => Math.max(1, Math.round((s[1] - s[0]) / HOUR));
  const fixOf = (a, b) => ({ mode: "fix", from: ymdhm(a), to: ymdhm(Math.max(b, a + HOUR)) });
  /** 範囲をずらす（長さの 1/4。時の単位にそろえる） */
  const winShift = (s, dir) => { const k = Math.max(1, Math.round(winH(s) / 4)) * HOUR * dir, a = Math.round((s[0] + k) / HOUR) * HOUR; return fixOf(a, a + (s[1] - s[0])); };
  /** いまを置く範囲（長さ・置き場のどちらかを替える。期間の日・日時の範囲からは 24 時間・右から 1/4 で始める） */
  const nowWin = (w, patch) => ({ mode: "now", h: w && w.mode === "now" ? w.h : 24, at: w && w.mode === "now" ? w.at : 0.75, ...patch });
  /** パネルへ「範囲を替えた」を知らせる（null ＝ 期間の日に戻す） */
  const winEmit = (pEl, w) => { if (pEl && pEl.isConnected) pEl.dispatchEvent(new CustomEvent("dash:gwin", { bubbles: true, detail: { win: w } })); };
  const chip = (attr, on, text, tip = "") => `<button type="button" class="ds-chip${on ? " on" : ""}" ${attr} aria-pressed="${on}"${tip ? ` title="${esc(tip)}"` : ""}>${text}</button>`;
  const atName = (at) => (WIN_ATS.find((x) => x[0] === at) || [, `左から ${Math.round(at * 100)}%`])[1];

  /** 範囲を決める面の中身（今の w・答えのいま・答えの範囲 s）。fix ＝ 日時で決める所だけ（「日時…」の札）・ほかは長さと置き場（畳んだ札） */
  function winFormHtml(w, now, s, fix) {
    const row = (word, inner) => `<div class="ow-row"><span class="ow-l">${word}</span>${inner}</div>`;
    let body;
    if (fix) {
      const a = s ? s[0] : now - 24 * HOUR, b = s ? s[1] : now;
      // 分のある時刻（期間の日の端 5:45 など）は、そのまま見せる（下の字と食い違わない）。選び直すと時ちょうど
      const part = (t) => (new Date(t).getMinutes() ? `<option value="${new Date(t).getHours()}" selected>${hm(t)}</option>` : "");
      const hours = (t) => part(t) + Array.from({ length: 24 }, (_, i) => {
        const on = !part(t) && i === new Date(t).getHours();
        return `<option value="${i}"${on ? " selected" : ""}>${i}:00</option>`;
      }).join("");
      const steps = (k) => [[-24, "−1 日"], [-1, "−1 時"], [1, "＋1 時"], [24, "＋1 日"]].map(([d, n]) => chip(`data-ow-step="${k},${d}"`, false, n)).join("");
      const one = (k, t, word) => row(word, `<input type="date" class="ow-date" data-ow-d="${k}" value="${ymdhm(t).slice(0, 10)}" aria-label="${word}の日">`
        + `<select class="ow-hour" data-ow-hh="${k}" aria-label="${word}の時">${hours(t)}</select><span class="ow-steps">${steps(k)}</span>`);
      body = one("from", a, "から") + one("to", b, "まで");
    } else {
      const h = w && w.mode === "now" ? w.h : null, at = w && w.mode === "now" ? w.at : null;
      const chips = (word, items) => row(word, `<span class="ds-chips" role="group" aria-label="${word}">${items.join("")}</span>`);
      body = chips("長さ", WIN_HS.map((x) => chip(`data-ow-seth="${x}"`, x === h, `${x} 時間`)))
        + chips("いまの置き場", WIN_ATS.map(([v, n]) => chip(`data-ow-setat="${v}"`, v === at, n)));
    }
    // 見本の帯: 範囲の中のいまの位置（いまを置く・日時の範囲にいまが入るとき）
    const nowAt = w && w.mode === "now" ? w.at : s && now >= s[0] && now <= s[1] ? (now - s[0]) / (s[1] - s[0]) : null;
    return `<div class="ow-head"><b>${fix ? "日時で決める範囲" : "いまを置く範囲"}</b><small>この PC の見え方（保存しません）</small></div>${body}`
      + `<div class="ow-prev"><span class="ow-bar">${nowAt != null ? `<i style="left:${(nowAt * 100).toFixed(1)}%"></i>` : ""}</span>`
      + `<small>${s ? esc(`${mdhm(s[0])}〜${mdhm(s[1])}`) : ""}${nowAt == null ? "（いまは範囲の外）" : ""}</small></div>`;
  }
  /** 面の札・欄 → 次の w（undefined は何もしない。null は期間の日に戻す）。添え書きの行の札と面で同じ決まり */
  function winAct(b, x) {
    const w = x.w, s = x.s || [x.now - 24 * HOUR, x.now], d = b.dataset;
    if (d.owSet === "period") return null;
    if (d.owSeth) return nowWin(w, { h: +d.owSeth });
    if (d.owSetat) return nowWin(w, { at: +d.owSetat });
    if (d.owNudge) return winShift(s, +d.owNudge);
    if (d.owStep) {
      const [k, n] = d.owStep.split(","), a = s[0] + (k === "from" ? +n * HOUR : 0), z = s[1] + (k === "to" ? +n * HOUR : 0);
      return fixOf(Math.min(a, z - HOUR), Math.max(z, a + HOUR));
    }
    return undefined;
  }
  /** 日時の欄を読む → 次の w（読めなければ undefined） */
  function winRead(el) {
    const v = (k) => { const dd = el.querySelector(`[data-ow-d="${k}"]`), hh = el.querySelector(`[data-ow-hh="${k}"]`); return dd && hh ? ms(`${dd.value} ${pad2(+hh.value)}:00:00`) : NaN; };
    const a = v("from"), b = v("to");
    return Number.isFinite(a) && Number.isFinite(b) ? fixOf(Math.min(a, b), Math.max(a, b)) : undefined;
  }
  /** パネルの描いた範囲の様子（描くたびにガントの包みに置く） */
  const winState = (pEl) => ((pEl && pEl.querySelector(".og-wrap")) || {}).__ow || {};
  /** 範囲を決める面（押した札の下）。変えるとすぐ当てる（Esc・外を押すと閉じる） */
  let winPopEl = null, winPopOff = null;
  function winClose() {
    if (winPopOff) winPopOff();
    winPopOff = null; if (winPopEl) winPopEl.remove(); winPopEl = null;
    document.querySelectorAll('[data-ow-open][aria-expanded="true"]').forEach((b) => b.setAttribute("aria-expanded", "false"));
  }
  function winOpen(anchor, fix) {
    winClose();
    const id = anchor.closest(".db-p").dataset.id, cur = () => document.querySelector(`.db-p[data-id="${CSS.escape(id)}"]`);
    const el = document.createElement("div");
    el.className = "db-pop ow-pop"; el.setAttribute("role", "dialog"); el.setAttribute("aria-label", fix ? "日時で決める範囲" : "いまを置く範囲");
    // 描き直した後の札（添え書きの行は描くたびに作り直す）の下に置き直す
    const at = () => (cur() && cur().querySelector(fix ? "[data-ow-open=fix]" : "[data-ow-open=now]")) || anchor;
    const paint = () => {
      const x = winState(cur()), a = at();
      el.innerHTML = winFormHtml(x.w, x.now, x.s, fix);
      if (a.isConnected) { a.setAttribute("aria-expanded", "true"); TPA.placeBelow(el, a); }
    };
    el.__panel = id; el.__kind = fix ? "fix" : "now";
    document.body.append(el); winPopEl = el; paint();
    const set = (w) => { winEmit(cur(), w); setTimeout(paint, 0); };
    el.addEventListener("click", (e) => { const b = e.target.closest("button"), next = b && winAct(b, winState(cur())); if (next !== undefined) set(next); });
    el.addEventListener("change", () => { const next = winRead(el); if (next !== undefined) set(next); });
    winPopOff = TPA.dismissable(el, winClose, { keep: { contains: (t) => !!(t && t.closest && t.closest("[data-ow-open]")) } });
    // 数を引き直して描き直したら、見本の帯と札の下の置き場を合わせる
    el.__repaint = paint;
  }
  /** まだ入らないときの添え書き: 元の名を落とし、それでも切れるなら後ろの長さ・暦の言葉も落とす（いま見ている範囲の日時を残す。全文は説明に） */
  const tightMeta = (m) => { const a = m.includes("　") ? m.slice(m.indexOf("　") + 1) : m; return [a, a.replace(/・\d+ 時間(（[^（）]*）)?$|（[^（）]*）$/, "")]; };
  /** 添え書きの行の右の札（パネルの見出し。dashboard.js が添え書きの字の後ろに置く）。compact ＝ 長さと置き場を 1 つの札に畳む */
  function winBar(p, d, compact, tight = false) {
    const w = winOf(p), s = winSpan(d), now = w && w.mode === "now", fix = w && w.mode === "fix";
    const sep = '<i class="ow-sep" aria-hidden="true"></i>';
    // 面を開く札（開いている間は aria-expanded で押した形。描き直しても保つ）
    const opener = (k) => `data-ow-open="${k}" aria-haspopup="dialog" aria-expanded="${!!(winPopEl && winPopEl.__panel === p.id && winPopEl.__kind === k)}"`;
    const lens = compact ? chip(opener("now"), now, now ? `${w.h} 時間・${atName(w.at)}<i>▾</i>` : "いまを置く<i>▾</i>", "いまを置いた範囲の長さと置き場を決める")
      : WIN_HS.map((x) => chip(`data-ow-seth="${x}"`, now && w.h === x, `${x} 時間`, `いまの前後 ${x} 時間（時間がたつと一緒に動く）`)).join("")
        + `</span>${sep}<span class="ow-cl">${now ? "いまを" : "24 時間で いまを"}</span><span class="ds-chips">`
        + WIN_ATS.map(([v, n]) => chip(`data-ow-setat="${v}"`, now && w.at === v, n, now ? `いまを範囲の${n}に置く` : `いまを範囲の${n}に置く（長さは 24 時間で始める）`)).join("");
    const nudge = fix && s ? chip('data-ow-nudge="-1" aria-label="範囲を前へ"', false, "◀", `範囲を前へ（${Math.max(1, Math.round(winH(s) / 4))} 時間）`)
      + chip('data-ow-nudge="1" aria-label="範囲を後ろへ"', false, "▶", `範囲を後ろへ（${Math.max(1, Math.round(winH(s) / 4))} 時間）`) : "";
    return `<span class="ow-chips" role="group" aria-label="横の範囲（この PC の見え方）">`
      + `${tight ? "" : '<span class="ow-cl" title="横の範囲。この PC の見え方として、ダッシュボードごと・パネルごとに覚えます（保存しません）">範囲</span>'}<span class="ds-chips">`
      + chip('data-ow-set="period"', !w, "期間の日", "パネルの期間（作業日）で見る") + lens + `</span>${sep}<span class="ds-chips">`
      + chip(opener("fix"), !!fix, "日時…", "日時（時の単位）で範囲を決める（範囲は左の添え書きに出ます）") + nudge + "</span></span>";
  }

  /* ---------------- ロットの流れ（版 3.153.0。利用者の要望 2026-12-11） ----------------
     縦 ＝ 工程（設備のレーン。上から流れの順）・横 ＝ 時刻。棒 ＝ その工程でロットを作業した時間帯。1 本のロットは、工程ごとの棒を
     待ち（前の工程の作業終了〜次の作業開始）の糸で上から下へつないだ数珠。キーの列の組（鋳造番号 × ロット番号 など）は、1 年で一周する
     ロット番号を取り違えないための見分け。同じ時間に同じ工程にいる棒は、レーンの中で段に分けて重ねない。1 回の作業に何ロットも入る工程
     （焼鈍炉の 1 炉など: 同じ設備・同じ作業開始と作業終了）は 1 本の棒にまとめ、ロットの数を添える。ロットに触れるとそのロットだけが浮き、
     押すと選んだままにして（もう一度押すと外す）、ほかの工程の同じロットの棒も分かるようにし、下の段にキー・リードタイム・工程／待ちを出す
     （同じ画面のほかのロットの流れのパネルでも同じロットを浮かせる）。糸はふだん薄い灰で、触れた・押したロットだけロットの色にする。
     キーが 2 つ以上なら、最初のキー（鋳造番号など）でロットの色を分け、時刻の目盛りの下に最初のキーの帯（その値の最初の作業開始の位置）を出す。
     選ぶのは 1 本か組（まとめた棒を押す＝その作業の全ロット・探す欄＝当たる全ロット）で、Esc で外す。表し方 steps は選んだロットの工程表（lotSteps）。
     描く順: lgScene（色・横の尺度）→ lgLayout（棒の単位・段・高さ）→ lgAxis・lgLanes・lgHeads・lgLot → lgFoot */
  const ltText = (m) => (m == null ? "–" : m >= 6000 ? `${Math.round(m / 60)}h` : `${(m / 60).toFixed(1)}h`);
  const LG_ORDER = { "": "始まった順", lead: "LT の長い順", key: "キーの順" };
  // 選んだロット（どのロットの流れのパネルでも同じロットを浮かせる）。keys … 浮かせるロット（まとめた棒を押す・探すと
  // 何本も）、focus … 下の段と工程表に出す 1 本、why … 何本も選んだわけ（batch ＝ 同じ作業・find ＝ 探した）。
  // 頁の印（#…&lot=…）に残し、頁を読み直しても・期間を替えても選んだままにする（版 3.154.0。レビューの指摘 13。保存した組みは替えない）
  const PICK_MARK = "lot", PICK_MAX = 100;
  function readPick() {
    try {
      const m = new RegExp(`(?:^|[#&])${PICK_MARK}=([^&]*)`).exec(location.hash || ""), [keys, focus, why] = m ? JSON.parse(decodeURIComponent(m[1])) : [];
      return Array.isArray(keys) && keys.length ? { keys: keys.map(String), focus: String(focus || keys[0]), why: String(why || "") } : null;
    } catch { return null; }
  }
  function writePick() {
    const rest = (location.hash || "").replace(/^#/, "").split("&").filter((x) => x && !x.startsWith(`${PICK_MARK}=`)), ks = lotPick.keys;
    if (ks.length) rest.push(`${PICK_MARK}=${encodeURIComponent(JSON.stringify([ks.length > PICK_MAX ? [lotPick.focus] : ks, lotPick.focus, lotPick.why]))}`);
    try { history.replaceState(history.state, "", `${location.pathname}${location.search}${rest.length ? `#${rest.join("&")}` : ""}`); } catch { /* 印を書けない頁（file: など）は覚えない */ }
  }
  let lotPick = readPick() || { keys: [], focus: "", why: "" }, lotFind = "", lotMiss = "";
  const isPicked = (k) => lotPick.keys.includes(k);
  // 探す欄の字は、探して選んだ間だけ残す（外す・ほかの選び方で選ぶと空ける。欄の字と選んだロットを食い違わせない）
  const setPick = (keys, focus = keys[0] || "", why = "") => {
    lotPick = { keys, focus: keys.length ? focus : "", why }; lotMiss = "";
    if (why !== "find") lotFind = "";
    writePick();
    syncLots();
  };
  /** キーの値をそろえる（窓の operation::lot_part と同じ: NFKC・大文字・前後の空白・整数の「.0」） */
  const lotNorm = (x) => { const k = String(x).normalize("NFKC").toUpperCase().trim(), m = k.match(/^(-?\d+)\.0+$/); return m ? m[1] : k; };
  /** 探す: 空白で分けた語のどれもがキーの値のどれかと同じロット（無ければ、どれもがキーの値のどれかに含まれるロット）。鋳造番号だけなら、その鋳造の全ロット */
  function findLots(d, q) {
    const words = String(q).normalize("NFKC").split(/[\s・]+/).map(lotNorm).filter(Boolean), lots = (d && d.lots) || [];
    if (!words.length) return [];
    const parts = (l) => (l.parts || [l.key]).map(lotNorm), all = (hit) => lots.filter((l) => words.every((w) => parts(l).some((v) => hit(v, w))));
    const same = all((v, w) => v === w);
    return (same.length ? same : all((v, w) => v.includes(w))).map((l) => l.key);
  }
  /** 1 回の作業（同じ設備・同じ作業開始と作業終了）の印と、その作業に入ったロット（答えの全ロットから） */
  const batchKey = (s) => `${s[2]}|${s[0]}|${s[1] || ""}|${s[5]}`;
  const batchOf = (d, at) => ((d && d.lots) || []).filter((l) => l.steps.some((s) => batchKey(s) === at)).map((l) => l.key);
  // 設備ごとに 1 本（版 3.159.0。利用者の要望 2026-12-14・お手本の生産ガントチャート。採点 2026-12-lotmerge の S）: 同じ時刻に作業の重なる設備は、
  // 段に分けず 1 本に重ねる（後に始まった作業を上に）。設備名「▸ 名前 同時 n」を押すと、その設備を段に分けて広げる・まとめる。下の段の「すべて展開／すべてまとめる」。
  // 始めの形は組みの ops.merge（"eq" ＝ まとめて始める）。押して替えた形は、この画面のあいだだけ（パネルの id → { sig: 組みの印, all: 全部〈null は組みのまま〉, lanes: レーン → 広げる }）
  const lgExp = new Map();
  const lgExpOf = (p) => { let st = lgExp.get(p.id); if (!st || st.sig !== zsig(p)) { st = { sig: zsig(p), all: null, lanes: new Map() }; lgExp.set(p.id, st); } return st; };
  const LG_TH = [5, 18], LG_LP = [2, 10], LG_LANE = 12, BAND_MIN = 13, LG_LP_MAX = 40;
  // 選んだロットの工程表の引き出し（図の下）: パネルの高さに対する上限の割合・頭の行と表の見出しの高さ・1 行の高さ（最初の見積もり。下の段の
  // はみ出し・空きは描いた後に測って直す〈lgOver〉）
  // 引き出しの高さ: 頭の行（縁 1px ＋ 30px ＋ 余り 2px）と、表の行（19px。CSS の .lg-det .lg-table tr と同じ）× 行の数（見出し ＋ 答えの中で工程のいちばん多いロット）。
  // ロットによらず同じ高さ（選び替えで図の高さが替わらない: 図を作り直さず印と引き出しの中身だけ替える。ui-eval-lotflow-ux の 50ms）
  const LG_THEAD_SUB = 20, LG_SCROLL_MIN = 120, LG_DRAWER_MAX = 0.46, LG_DRAWER_HEAD = 33, LG_DRAWER_ROW = 19;
  /** 下の段の高さ（px）: 図との間 6 ＋ 上の段（探す欄・色 ▾・色の凡例）24 ＋ 間 4 ＋ 記号の凡例の段 16
      （版 3.174.0 に 2 段に。前の 1 段は 6 ＋ 24 ＝ 30。少なく見積もると、入り切る図にも送る箱ができる: ui-eval-lotopts の 5） */
  const LG_BEAD = 4, LG_MARK = 10, LG_MARKGAP = 40;   // 短い作業の棒の幅（色が分かる幅）・隠れた作業の点と終わりの刻みに要る、棒の上下の余白の計・点を平均で 1 つまで出す幅（版 3.191.0）
  const LG_FEW = 8;   // 低いパネルで描けるロットがこれより少なければ、同じ時刻の作業をまとめて始める（「すべて広げる」を押すと広がる。版 3.191.0）
  const LG_TINY = 60, LG_KEYH = 20;   // 送る箱の見える高さがこれより低ければ、記号の凡例（間と段の高さ）を出さずに図へ回す（版 3.191.0）
  const LG_FOOT = 50;
  const LG_BH_N = 7;   // 数 の札を重ねずに読める棒の太さ（px。工程表の引き出しを出しても、これより細くしない）
  const LG_LOWMAX = 0.6;   // 低いパネルで選んだロットを言う字の、図の幅に占める割合の上限
  const LG_BH_IN = 11;   // 上下の余白つきで書ける太さ。これより細い棒は、棒と同じ色の札で書く（字の下が棒の外に出て欠けた。版 3.191.0）
  // スクロールで全部（ops.fit = "all"）の段の高さの下限（棒 7px）と、探す図の高さの上限（px。500 ロットの経過時間の軸でも足りる）
  const LG_TH_ALL = 10, LG_TH_FIT = 7, LG_REST = 20, LG_CUT = 40, LG_SCROLL_MAX = 200000;
  const LG_CURVE = 14;
  const LG_SB = 12;      // 図を縦に送る箱（lg-scroll）の送りの棒の幅（CSS の scrollbar-width: thin と scrollbar-gutter で取る幅）   // 滑らかな糸の制御点を横にずらす最小の幅（px）
  const LG_TH_FOLD = 26, LG_LP_MAX_FOLD = 80;   // まとめた帯のあるときの段の高さ・レーンの上下の間の上限
  // 段の高さ（LG_TH・LG_TH_FOLD）・レーンの間（LG_LP_MAX・LG_LP_MAX_FOLD）を使い切っても余るときの上限（下に大きな空きを残さない。作った後の採点 2026-12-lotmerge）。
  // [段の高さ, レーンの間]。まとめた形は棒を先に高くし（レーンに棒 1 本だけの間延びを減らす）、残りをレーンの間に回す
  const LG_FILL = { open: [22, 80], fold: [34, 160] };
  const LG_HEAD_SLIDE = 14;   // キーの札を同じ段に置くために右へずらしてよい幅（px）
  const LG_EXPW = 22, LG_HID = 2, LG_HIDGAP = 18;   // 名前の前の ▸ と間・隠れたとみなす見えている幅（px）・隠れた作業の印をまとめる近さ（px）   // 段の高さ・レーンの上下の間・レーンの最小（工程名の字が入る）

  // 最初のキー（鋳造など）ごとの色は、隣の値を分けるだけの 2 色の互い違い（版 3.154.0。レビューの指摘 9。採点 2026-12-lotux の K）。前の 8 色の繰り返しは
  // 遠い鋳造が同じ色になり、色で鋳造を見分けられるように見えて取り違えた。値の見分けは軸の下の鋳造の字と、選んだときの札の字で。
  // 青と茶は P 型・D 型（Machado 2009 の重さ 1.0）でも CIEDE2000 で 43 以上離れ、白い字が 5.4 以上で読める
  const ALT2 = ["#1d5f8f", "#9a5a0f"];
  // 拡大した横の範囲（パネルの id → [始め, 終わり]。時刻の軸は時刻・経過時間の軸は経過のミリ秒。この画面のあいだだけ。版 3.154.0。レビューの指摘 7）
  // 組み（選び・期間・条件）を替えたら元の範囲に戻す（印 zsig が合うときだけ使う）
  // 前から描く（この画面のあいだだけ。版 3.162.0）: パネルの決めが「スクロールで全部」でも、押したパネルは出す順の前から入るだけ描く。
  // パネルの id → 押した時の決め（zsig）。決めを替えたら（zsig が違えば）元の決めに戻る
  const lgFront = new Map();
  // 色分けは置き場を替えないので印に入れない（「色 ▾」で替えるたびに、拡大した範囲・広げた設備が元に戻っていた。版 3.193.0）
  const lgZoom = new Map(), zsig = (p) => JSON.stringify([{ ...p.ops, color: 0 }, p.period || null, p.filters || null, p.source || ""]);
  /** 色・出すロット・横の尺度・レーン（工程）など、描く物の元 */
  function lgScene(p, d, W) {
    const eqs = d.equips || [], o = p.ops || {}, keys = d.keys && d.keys.length ? d.keys : ["ロット"];
    // 描くロットの上限（幅しだい）。選んだロットは上限の外でも描く（探したロット・ほかのパネルで押したロット）
    // スクロールで全部（ops.fit = "all"）は上限なし（答えのロットを全部。窓の上限 MAX_LOTS まで）
    const front = o.fit === "all" && lgFront.get(p.id) === zsig(p);
    const scroll = o.fit === "all" && !front, all = d.lots || [], cap = scroll ? all.length : Math.max(8, Math.min(120, Math.floor(W / 8)));
    const extra = all.slice(cap).filter((l) => isPicked(l.key));
    const lots = all.slice(0, Math.max(0, cap - extra.length)).concat(extra);
    const elapsed = o.axis === "elapsed", now = ms(d.now || "");
    const endOf = (s) => (s[1] ? ms(s[1]) : s[5] === "r" ? now : null);
    const eqName = (i) => (eqs[i] || {}).name || "";
    // 設備の並び: 設備を手で並べたパネル（eorder）はその順（サーバーが並べた equips の順）、決まった順は流れの順（route）
    const route = d.route || [], order = (p.eorder || []).length ? eqs.map((_, i) => i) : route.concat(eqs.map((_, i) => i).filter((i) => !route.includes(i)));
    // レーン: 既定は設備ごと。縦の軸を設備グループの組（工程別など。版 3.154.0。レビューの指摘 11）にしたときは、同じグループ（工程）の設備を 1 つのレーンに
    // （レーンの印は、流れの順で最初の設備の番号。グループに入らない設備は自分のレーン）
    const procOf = (i) => (o.lane === "egroup" ? (eqs[i] || {}).proc || "" : "");
    const head0 = new Map(); order.forEach((i) => { const g = procOf(i); if (g && !head0.has(g)) head0.set(g, i); });
    const laneOf = (i) => (procOf(i) ? head0.get(procOf(i)) : i);
    const members = (lane) => order.filter((i) => laneOf(i) === lane);
    const used = new Set(lots.flatMap((l) => l.steps.map((s) => laneOf(s[2]))));
    const lanes = [...new Set(order.map(laneOf))].filter((i) => used.has(i)), stepColor = new Map(lanes.map((e, i) => [e, CATS[(i + 7) % CATS.length]]));
    const laneName = (lane) => procOf(lane) || eqName(lane);
    // 工程のレーンの平均: 設備ごとの平均をロットの数で重み付けして合わせる
    const laneStat = (lane) => {
      const es = members(lane).map((i) => ({ ...(eqs[i] || {}), name: eqName(i) })), n = es.reduce((a, e) => a + (e.lots || 0), 0);
      const w = (k) => (es.some((e) => e[k] != null) && n ? es.reduce((a, e) => a + (e[k] || 0) * (e.lots || 0), 0) / n : es.length === 1 ? es[0][k] : null);
      const pds = es.filter((e) => e.perDay != null);
      return { avg: w("avg"), wait: w("wait"), lots: n, perDay: pds.length ? pds.reduce((a, e) => a + e.perDay, 0) : null, es };
    };
    const multi = new Set(lanes.filter((lane) => members(lane).length > 1));
    // ロットの色: 既定はキーが 2 つ以上なら最初のキーごと（鋳造など）・1 つならロットごと。ほかにロットごと・工程ごと（棒は工程の色）・
    // ロットの状態（LT の長さ。版 3.174.0）・列の値ごと（式の列も）
    const mode = o.color === "@step" ? "step" : o.color === "@lot" ? "lot" : o.color === "@lt" ? "lt" : o.color ? "col" : "group";
    const lt = mode === "lt" ? ltBins(d) : null;
    const byCol = mode === "col" || !!lt, stepMode = mode === "step", byKey = mode === "group" && keys.length > 1;
    const head = (l) => (l.parts || [l.key])[0];
    const groupOf = (l) => (lt ? lt.of(l) : byCol ? (l.steps.find((s) => s[4]) || [])[4] || "" : byKey ? head(l) : l.key);
    // 色は値の順（数の所は数として）で決める。パネルの並び（始まった順・LT の長い順）で替えると、同じロットがパネルごとに違う色になる。
    // LT の長さは区分の順（短い→長い→作業中→不明）で、色は区分ごとに決めた色
    const groups = lt ? lt.names.filter((n) => (d.lots || []).some((l) => lt.of(l) === n))
      : [...new Set((d.lots || []).map(groupOf))].sort((a, b) => String(a).localeCompare(String(b), "ja", { numeric: true }));
    const pal = byKey ? ALT2 : CATS, gColor = lt ? lt.color : new Map(groups.map((g, i) => [g, pal[i % pal.length]]));
    let x0 = Infinity, x1 = -Infinity;
    lots.forEach((l) => {
      const b = elapsed ? ms(l.start) : 0;
      l.steps.forEach((s) => { x0 = Math.min(x0, ms(s[0]) - b); x1 = Math.max(x1, (endOf(s) ?? ms(s[0])) - b); });
    });
    if (elapsed) x0 = 0;
    const span0 = Math.max(3600000, x1 - x0); x1 += span0 * 0.02; if (!elapsed) x0 -= span0 * 0.02;
    const full = [x0, x1], z0 = lgZoom.get(p.id), z = z0 && z0[2] === elapsed && z0[3] === zsig(p) ? z0 : null;
    if (z) [x0, x1] = z;
    // まとめる・広げるのは時刻の軸だけ（経過時間の軸はロットごとに 0 がずれるので、同じ時刻にならない）。同時の作業（同じ設備で時刻の重なる
    // 別の作業）のある図だけ、名前の欄の上（目盛りの下）に「すべて広げる／すべてまとめる」を置く（鋳造の字の段が無い図はその段を足す）
    const foldable = !elapsed && lgConc(lots, endOf);
    const heads = keys.length > 1 && !elapsed, OV = z ? 20 : 0;   // 拡大中の札と元の範囲の帯の段。日付の段と重ねない（日の境の線が何日か分からなかった。版 3.193.0）
    // 左の幅: レーンの名前（工程のレーンは、その右に設備ごとの帯の設備名も）が入る幅。同時の作業のある図は、名前の前の ▸ と後ろの「同時 n」の分も
    const expW = foldable ? LG_EXPW + textW("同時 00", 11, 700) : 0;
    const sub = (i) => (members(i).length < 2 ? 0 : textW(laneName(i), 12.5, 700) + expW + 10 + Math.max(...members(i).map((e) => textW(eqName(e), 11, 600))));
    // 名前の欄の上の「すべてまとめる」も入る幅に（狭いパネルで入らないときは札を短く: lgExpAll）
    const allW = foldable ? textW("まとめる", 12, 700) + 8 : 0;
    const LW = Math.max(56, Math.min(W * 0.16, Math.max(allW, ...lanes.map((i) => Math.max(textW(laneName(i), 12.5, 700) + expW, sub(i)))) + 24)), RW = W >= 620 ? 164 : 0;
    const TW = Math.max(80, W - LW - RW - 10), XR = LW + TW, X = (t) => LW + ((t - x0) / (x1 - x0)) * TW;
    // 時刻の目盛りを出さない図（12 時間が 30px に満たない長い期間）は、目盛りの段を詰める（版 3.191.0）
    const TY = 26 + OV - (!elapsed && TW / ((x1 - x0) / 3600000) * 12 < 30 ? 14 : 0), AX = TY + 6 + (heads ? 26 : foldable ? 24 : 0);
    const lotColor = (l) => gColor.get(groupOf(l)) || WORK;
    // レーンをまとめるか: 押して替えた形（レーンごと → 全部）→ 組みの既定（ops.merge が "eq" ならまとめて始める）
    const st = lgExpOf(p), folds = (lane) => foldable && (st.lanes.get(lane) ?? st.all ?? (o.merge === "eq" || S.auto));
    // auto … 低いパネルで描けるのが数本だけなので、押して決めていないレーンをまとめたか（lgFit が決める）・canAuto … そうしてよいか
    const S = { auto: false, canAuto: foldable && o.merge !== "eq" && st.all == null, allSet: st.all != null,
      p, d, W, o, eqs, keys, lots, elapsed, now, endOf, scroll, front, curve: o.thread === "curve",
      eqName, foldable, folds, order, lanes, laneOf, laneName, laneStat, stepColor, byCol, stepMode, byKey, head, groups, gColor,
      x0, x1, full, zoomed: !!z, heads, OV, AX, TY, FOOT: LG_FOOT, LW, RW, TW, XR, X, lotColor, multi, members, mode,
      laneSub: (lane) => (multi.has(lane) ? [`設備: ${members(lane).map(eqName).join("・")}`] : []),
      // 工程のレーン（設備が 2 つ以上）は、中を設備ごとの帯に分ける（組の鍵は「レーン:設備」。採点 2026-12-lotux の K。棒が細くても、どの帯かで設備が分かる）
      bandOf: (i) => (multi.has(laneOf(i)) ? `${laneOf(i)}:${i}` : laneOf(i)),
      beadColor: (l, s) => (stepMode ? stepColor.get(laneOf(s[2])) || WORK : lotColor(l)),
      labelName: o.label || keys.at(-1) || "",
      labelOf: (l) => (o.label ? (l.steps[0] || [])[3] || "" : (l.parts || [l.key]).slice(-1)[0]) };
    return S;
  }

  /** 棒の単位と段と高さ。時刻の軸では同じ設備・同じ作業開始と作業終了の工程（1 回の作業に入ったロット）を 1 本にする（経過時間の軸では 1 ロットの 1 工程が 1 本）。
      単位を作業開始の順に、前の棒と 3px 以上離れる段へ入れる。段（5〜18px）・レーンの上下の間（2〜10px）で、パネルに入る大きい方を探す。
      段 5px・間 2px でも入らないときは、段の多いレーンから段の数を抑え、抑えた段は
      折り返して重ねる（パネルの外へ出さない。下の段に知らせる） */
  /** いちばん上のレーンの「+n」が、まとまりの名の下の段（字の下の端は S.AX − 2）に触れない分だけ、レーン全体を下げる高さ（版 3.192.0。前は名に重なった） */
  function lgTopPad(S, L) {
    const [y, h] = L.laneY.get(S.lanes[0]) || [0, 0];
    if (!S.heads || !L.folded.size || !lgMarkFits(S, L) || ![...lgHidNear(S, L)].some(([, q]) => q.some((m) => m.u.eq === S.lanes[0]))) return 0;
    return Math.max(0, Math.ceil(S.AX + 8.5 - (y + (h - L.bh) / 2)));
  }
  /** 決まった置き方のレーン全体を、その分だけ下げる（本数や高さを探す間は下げずに比べ、最後に 1 回だけ） */
  function lgDown(S, L) {
    // 下げた分だけレーンも縮むので、足りない分をもう一度取る
    for (let M = L, pad = 0, k = 0; ; k++) {
      const more = k < 3 ? lgTopPad(S, M) : 0;
      if (!more) return M;
      pad += more;
      M = lgLayout(S, L.lots, L.avail - pad, pad);
      if (M.dense !== L.dense) return L;
    }
  }
  function lgLayout(S, lots, avail, pad = 0) {
    // 段の組（band）: ふつうはレーンが 1 つの組。工程のレーンを設備ごとの組に分ける形（S.bandOf）では、レーンの中を設備ごとの帯に分けて積む
    const units = new Map(), unitOf = new Map(), tracks = new Map();
    // 1 回の作業に入ったロットの数は、描いていないロットも数える（描いた数だと、棒の 数 が描く本数で変わる。版 3.191.0）
    const keyOf = (s) => `${s[2]}|${s[0]}|${s[1] || ""}|${s[5]}`;
    if (!S.batch) { S.batch = new Map(); S.d.lots.forEach((l) => l.steps.forEach((s) => S.batch.set(keyOf(s), (S.batch.get(keyOf(s)) || 0) + 1))); }
    lots.forEach((l, li) => l.steps.forEach((s, k) => {
      const base = S.elapsed ? ms(l.start) : 0, a = S.X(ms(s[0]) - base), e = S.endOf(s), b = e == null ? a + 7 : S.X(e - base);
      const uk = !S.elapsed ? keyOf(s) : `${li}:${k}`;
      if (!units.has(uk)) {
        units.set(uk, { eq: S.laneOf(s[2]), bk: S.bandOf(s[2]), a, b: Math.max(a + LG_BEAD, b), ta: ms(s[0]), tb: e ?? ms(s[0]) + 60000,
          n: S.elapsed ? 1 : S.batch.get(uk) || 1, track: 0, room: Infinity, next: S.XR, out: b < S.LW || a > S.XR });
      }
      unitOf.set(`${li}:${k}`, units.get(uk));
    }));
    const last = new Map();
    // 段に入れるのは、横の範囲（拡大した範囲）に見える棒だけ（見えない棒で段を増やさない）。段は時刻で分ける: 前の作業の作業終了より前に始まる作業だけを
    // 次の段へ（版 3.159.0。前は棒の間が 3px 未満でも次の段へ入れ、画面の幅で段の数が替わった。採点 2026-12-lotmerge の 3 回目）。段の数は、
    // その設備で同時に動いていた作業の最大の数と同じ（設備名の「同時 n」）。時刻の軸のとき（経過時間の軸は、ロットごとの 0 からの時間で同じに分ける）
    [...units.values()].filter((u) => !u.out).sort((u, v) => u.ta - v.ta || u.a - v.a).forEach((u) => {
      if (!tracks.has(u.bk)) tracks.set(u.bk, []);
      const ts = tracks.get(u.bk), at = S.elapsed ? u.a : u.ta;
      let t = ts.findIndex((end) => at >= end.t + (S.elapsed ? 3 : 0));
      if (t < 0) { t = ts.length; ts.push({ t: -Infinity, x: -Infinity }); }
      const prev = last.get(`${u.bk}:${t}`);
      if (prev) prev.next = u.a;
      u.room = u.a - ts[t].x; ts[t] = { t: Math.max(ts[t].t, S.elapsed ? u.b : u.tb), x: Math.max(ts[t].x, u.b) }; u.track = t; last.set(`${u.bk}:${t}`, u);
    });
    const { folded, nTrack } = lgFold(S, units, tracks);
    // レーンごとの組（流れの順）と、組ごとに要る段の数
    const bandsOf = new Map(S.lanes.map((i) => {
      const ks = [...new Set(S.members(i).map(S.bandOf))].filter((k) => tracks.has(k));
      return [i, ks.length ? ks : [S.bandOf(i)]];
    }));
    const nb = (k) => Math.max(1, (tracks.get(k) || []).length);
    const need = S.lanes.map((i) => bandsOf.get(i).reduce((a, k) => a + nb(k), 0));
    const total = (ns, t, lp) => ns.reduce((a, n) => a + Math.max(LG_LANE, n * t + lp), 0);
    let cap = Math.max(...need);
    while (cap > 1 && total(need.map((n) => Math.min(n, cap)), LG_TH[0], LG_LP[0]) > avail) cap--;
    const dense = cap < Math.max(...need), capOf = new Map();
    S.lanes.forEach((i, n) => bandsOf.get(i).forEach((k) => capOf.set(k, need[n] <= cap ? nb(k) : Math.max(1, Math.floor((nb(k) * cap) / need[n])))));
    const nOf = new Map(S.lanes.map((i) => [i, bandsOf.get(i).reduce((a, k) => a + capOf.get(k), 0)])), ns = S.lanes.map((i) => nOf.get(i));
    // 設備ごとの帯は、1 段でも帯の名（11px）が点線に詰まらない高さ（BAND_MIN）にする。その分を先に除いて段の高さを決める
    const split = S.lanes.filter((i) => bandsOf.get(i).length > 1), avail0 = avail;
    avail -= split.reduce((a, i) => a + bandsOf.get(i).length * 6, 0);
    if (dense) units.forEach((u) => { const c = capOf.get(u.bk) || 1; if (u.track >= c) { u.track %= c; u.room = 0; u.next = u.b; } });
    // まとめた帯のあるときは段がとても少ないので、棒を高く（数 の字が棒の中に入る）・レーンの間を広く取って図の高さに合わせる
    const TH1 = folded.size ? LG_TH_FOLD : LG_TH[1], LPM = folded.size ? LG_LP_MAX_FOLD : LG_LP_MAX;
    let th = LG_TH[0], LP = LG_LP[0];
    for (let lp = LG_LP[1]; lp >= LG_LP[0] && th === LG_TH[0] && LP === LG_LP[0]; lp -= 2) {
      const t = Math.min(TH1, Math.floor((avail - ns.length * lp) / ns.reduce((a, n) => a + n, 0)));
      if (t >= (lp > LG_LP[0] ? 8 : LG_TH[0]) && total(ns, t, lp) <= avail) { th = t; LP = lp; }
    }
    // 12px に満たないレーンの余りの分も段を高くする（入り切らない図でも、レーンが伸びない所まで。版 3.191.0）
    const more = (t) => total(ns, t + 1, LP) <= Math.max(avail, total(ns, t, LP));
    while (th < TH1 && more(th)) th++;
    // 段が最も高くなっても余るとき（拡大して段が減ったなど）は、レーンの上下の間を広げて図の高さに合わせる（下に大きな空きを残さない。作った後の採点）
    while (LP < LPM && total(ns, th, LP + 2) <= avail) LP += 2;
    // まだ余るとき（段の少ない図）は、段を高く・レーンの間を広げる
    const [thF, lpF] = folded.size ? LG_FILL.fold : LG_FILL.open;
    while (th < thF && more(th)) th++;
    while (LP < lpF && total(ns, th, LP + 2) <= avail) LP += 2;
    avail = avail0;
    const bandH = (i, k) => (bandsOf.get(i).length > 1 ? Math.max(BAND_MIN, capOf.get(k) * th) : capOf.get(k) * th);
    const inner = (i) => bandsOf.get(i).reduce((a, k) => a + bandH(i, k), 0), bandTop = new Map();
    const laneY = new Map(); let y = S.AX + pad;
    S.lanes.forEach((i) => {
      const h = Math.max(LG_LANE, inner(i) + LP); laneY.set(i, [y, h]);
      let by = y + (h - inner(i)) / 2; bandsOf.get(i).forEach((k) => { bandTop.set(k, by); by += bandH(i, k); });
      y += h;
    });
    const yOf = (u) => { const k = u.bk, i = u.eq; return bandTop.get(k) + (bandH(i, k) - capOf.get(k) * th) / 2 + u.track * th + th / 2; };
    // 組の帯（設備ごとに分けた工程のレーンだけ）: [設備の番号, 上の y, 高さ]
    const bands = new Map(split.map((i) => [i, bandsOf.get(i).map((k) => [+String(k).split(":")[1], bandTop.get(k), bandH(i, k)])]));
    return { lots, avail, units, unitOf, folded, nTrack, dense, th, bh: Math.max(4, th - 3, Math.min(6, th - 2)), laneY, bands, bottom: y, yOf,
      tight: Math.min(...[...laneY.values()].map((v) => v[1])) < 16,
      index: new Map(lots.map((l, i) => [l.key, i])) };
  }

  /** まとめた帯で、作業の終わりが後の作業の下に隠れたか（見えている所の最後が本当の終わりより前） */
  /** 棒の上の点と下の刻みを出すか（余白の無い段では隣の段の棒に重なり、点が詰まった段では点と数が重なって読めない。版 3.191.0） */
  const lgMarkFits = (S, L) => L.marks ??= [...L.laneY].every(([i, [, h]]) => h / Math.max(1, (L.bands.get(i) || []).length) - L.bh >= LG_MARK)
    && [...lgHidNear(S, L).values()].every((q) => q.length * LG_MARKGAP <= S.TW);
  /** 何本も選んだとき、まとめた帯で選んだ作業どうしが重なる所: 後に始まった作業を上に、重ねずに分けて描く（作業 → 見えている所の組。重ならない作業は無し）。
      前はどれも全部の長さで描き、数の札がぶつかって「43」のように読めた（版 3.192.0） */
  function lgPickOver(S, L) {
    const out = new Map(), by = new Map();
    if (lotPick.keys.length < 2) return out;
    L.lots.forEach((l, li) => isPicked(l.key) && l.steps.forEach((s, k) => {
      const u = L.unitOf.get(`${li}:${k}`);
      if (u.fold && !u.out) by.set(u.bk, (by.get(u.bk) || new Set()).add(u));
    }));
    by.forEach((set) => {
      const us = [...set].sort((u, v) => u.a - v.a || u.ta - v.ta);
      us.forEach((u, k) => {
        let vis = [[u.a, u.b]];
        us.slice(k + 1).forEach((v) => {
          vis = vis.flatMap(([p, q]) => (v.b <= p || v.a >= q ? [[p, q]] : [[p, v.a], [v.b, q]])).filter(([p, q]) => q - p > 0.5);
        });
        if (vis.length !== 1 || vis[0][0] !== u.a || vis[0][1] !== u.b) out.set(u, vis);
      });
    });
    return out;
  }
  const lgEndHid = (u) => !!u.fold && (u.vis.length ? u.vis[u.vis.length - 1][1] : u.a) < u.b - 0.5;
  /** 同じ設備で時刻の重なる別の作業（1 回の作業 ＝ 設備・作業開始・作業終了・状態が同じ工程の組）があるか。区間は [作業開始, 作業終了)、
      作業中は今まで、終了の記録が無ければ 1 分（lgLayout の段の分け方と同じ） */
  function lgConc(lots, endOf) {
    const by = new Map(), seen = new Set();
    lots.forEach((l) => l.steps.forEach((s) => {
      const k = batchKey(s);
      if (seen.has(k)) return;
      seen.add(k);
      const a = ms(s[0]), e = endOf(s);
      if (!by.has(s[2])) by.set(s[2], []);
      by.get(s[2]).push([a, e ?? a + 60000]);
    }));
    return [...by.values()].some((q) => { q.sort((x, y) => x[0] - y[0]); let end = -Infinity; return q.some(([a, b]) => { const hit = a < end; end = Math.max(end, b); return hit; }); });
  }

  /** まとめた帯（設備ごとに 1 本）: 帯ごとの段の数（nTrack。時刻の軸では、同時に動いていた作業の最大の数と同じ: 段は時刻の重なりで分ける）を覚え、
      まとめるレーン（S.folds）の帯は 1 段にする。後に始まった作業を上に重ねるので、作業ごとに見えている所（u.vis。自分の始め〜終わりから、
      後に始まった作業の所を除いた区間）だけを描く。u.room（字の置き場）は、前に始まった作業の最も遅い終わりからの間 */
  function lgFold(S, units, tracks) {
    const byBand = new Map(), folded = new Set();
    [...units.values()].filter((u) => !u.out).forEach((u) => { if (!byBand.has(u.bk)) byBand.set(u.bk, []); byBand.get(u.bk).push(u); });
    const nTrack = new Map([...tracks].map(([k, ts]) => [k, ts.length]));
    byBand.forEach((us, k) => {
      if ((nTrack.get(k) || 0) < 2 || !S.folds(us[0].eq)) return;
      folded.add(k);
      us.sort((x, y) => x.a - y.a || x.ta - y.ta);
      us.forEach((u, i) => {
        const later = us.slice(i + 1);
        u.fold = true; u.track = 0; u.next = later.length ? later[0].a : S.XR;
        u.room = i ? u.a - Math.max(...us.slice(0, i).map((w) => w.b)) : u.room;
        let vis = [[u.a, u.b]];
        later.forEach((w) => { vis = vis.flatMap(([x0, x1]) => (w.b <= x0 || w.a >= x1 ? [[x0, x1]] : [[x0, w.a], [w.b, x1]].filter(([a, b]) => b - a > 0.5))); });
        u.vis = vis; u.visW = vis.reduce((a, [x0, x1]) => a + x1 - x0, 0);
      });
      tracks.get(k).length = 1;
    });
    return { folded, nTrack };
  }

  /** 段に入り切らないときは、重ねて描かず、出す順の前から入る数のロットだけ描く（何本を描いたかは下に書く）。選んだロットは入らなくても
      後ろの分と替えて描く（ほかのパネルで押したロットも浮かせる）。1 本も入らないときだけ、段の数を抑えて重ねる（lgLayout の dense） */
  const lgFit = (S, avail) => lgDown(S, lgFitAt(S, avail));
  function lgFitAt(S, avail) {
    if (S.scroll) return lgScroll(S, avail);
    const L = lgSome(S, avail);
    // 描けるのが数本だけか半分に届かないなら、同じ時刻の作業をまとめた形で全体を見せる（版 3.191.0。広げる・まとめるを押して決めたときは、その形のまま）
    if (S.auto || !S.canAuto || !(L.dense || L.lots.length < Math.min(LG_FEW, S.lots.length) || L.lots.length * 2 < S.d.lots.length)) return L;
    S.auto = true;
    const F = lgSome(S, avail);
    if (!F.dense && (L.dense || F.lots.length > L.lots.length)) return F;
    S.auto = false;
    return L;
  }
  function lgSome(S, avail) {
    const L = lgLayout(S, S.lots, avail);
    if (!L.dense) return L;
    const picks = S.lots.filter((l) => isPicked(l.key)).length;
    const take = (m) => { let room = Math.max(0, m - picks); return S.lots.filter((l) => isPicked(l.key) || room-- > 0); };
    let lo = 0, hi = S.lots.length - 1;
    while (lo < hi) { const m = Math.ceil((lo + hi) / 2); if (lgLayout(S, take(m), avail).dense) hi = m - 1; else lo = m; }
    return lo ? lgLayout(S, take(lo), avail) : L;
  }

  /** スクロールで全部（ops.fit = "all"。版 3.162.0。利用者の要望 2026-12-15）: 重ねず・削らず、全部のロットを描く。パネルに入れば
      パネルの高さで（前の形と同じ）、入らない（段が詰まる・段が LG_TH_ALL より低い）ときは、段が LG_TH_ALL になる最も低い図の高さで描き、
      レーンの所をパネルの中で縦に送る（目盛りの帯は上に残す: lgScrollBox の lg-stick）。図の高さは段の高さに沿って増えるので、2 分で探す */
  function lgScroll(S, avail) {
    const ok = (L) => !L.dense && L.th >= LG_TH_ALL, L = lgLayout(S, S.lots, avail);
    if (!L.dense && L.th >= LG_TH_FIT) return L;   // 送らずに読める高さで全部入るなら、送る図にしない（版 3.191.0）
    let lo = avail, hi = Math.max(avail * 2, 400);
    while (!ok(lgLayout(S, S.lots, hi)) && hi < LG_SCROLL_MAX) { lo = hi; hi *= 2; }
    while (hi - lo > 4) { const m = (lo + hi) / 2; if (ok(lgLayout(S, S.lots, m))) hi = m; else lo = m; }
    return lgLayout(S, S.lots, Math.ceil(hi));
  }

  /** レーンの名前。同時の作業のある（広げると段が 2 つ以上になる）レーンは、押せる「▸ 名前 同時 n」（▸ まとめている・▾ 広げている。n ＝ 同時に動いていた
      作業の最大の数）。押すと、そのレーンを広げる・まとめる（Enter・Space でも） */
  function lgName(S, L, i, n, nm, cy, lh) {
    // 待ちがいちばん長い工程の名前の地（意味は凡例と右の欄。どちらも無い低いパネルでは lgNote が外す）
    const tall = Math.min(lh, 16), pill = (x, w) => (lgTopWaits(S).has(n) ? `<rect class="lg-top is-name" x="${x - 4}" y="${cy - tall / 2}" width="${w + 8}" height="${tall}" rx="${tall / 2}"/>` : "");
    const fs = L.tight ? 11 : 12.5, cls = `og-name${L.tight ? " is-tight" : ""}`, ks = [...new Set(S.members(i).map(S.bandOf))];
    const many = S.foldable && ks.some((k) => (L.nTrack.get(k) || 0) > 1), x0 = lgAnyConc(S, L) ? 26 : 16;   // 押せる名前のある図は、字の頭をそろえる
    if (!many) {
      const t = fitW(nm, S.LW - x0 - 6, fs, 700);
      return `${pill(x0, textW(t, fs, 700))}<text class="${cls}" x="${x0}" y="${cy + 4}" data-lg-tip="lane" data-lg-n="${n}">${esc(t)}</text>`;
    }
    const c = lgConcOf(S, L, i), fold = ks.some((k) => L.folded.has(k)), word = c > 1 ? `同時 ${c}` : "", tell = (L.tell ??= lgConcFits(S, L));
    const name = fitW(nm, S.LW - 32 - (tell ? textW(word, 11, 700) + 6 : 0), fs, 700);
    return `<g class="lg-exp" role="button" tabindex="0" aria-expanded="${!fold}" aria-label="${esc(`${nm}${word ? `（${word}）` : ""}を${fold ? "広げる" : "まとめる"}`)}"`
      + ` data-lg-exp="${i}" data-lg-tip="exp" data-lg-n="${n}"><rect class="lg-expr" x="2" y="${cy - 10}" width="${S.LW - 6}" height="20" rx="4"/>`
      + pill(17, textW(name, fs, 700) + 9) + `<text class="lg-expa" x="15" y="${cy + 4}">${fold ? "▸" : "▾"}</text>`
      + `<text class="${cls}" x="26" y="${cy + 4}">${esc(name)}${tell ? `<tspan class="lg-expx" dx="6">${word}</tspan>` : ""}</text></g>`;
  }
  /** レーンの同時の作業の最大の数 */
  const lgConcOf = (S, L, i) => Math.max(...[...new Set(S.members(i).map(S.bandOf))].map((k) => L.nTrack.get(k) || 1));
  /** 名前の後ろの「同時 n」を出すか。名前が切れるほど狭い図では、どのレーンにも出さない（設備が分かる方が先。版 3.191.0） */
  const lgConcFits = (S, L) => S.lanes.every((i) => { const n = lgConcOf(S, L, i);
    return n < 2 || textW(S.laneName(i), L.tight ? 11 : 12.5, 700) + 6 + textW(`同時 ${n}`, 11, 700) <= S.LW - 32; });
  /** 押せる名前（同時の作業のあるレーン）が 1 つでもあるか */
  const lgAnyConc = (S, L) => S.foldable && [...L.nTrack.values()].some((n) => n > 1);
  /** すべて広げる／すべてまとめる（名前の欄の上。まとめた帯が 1 つでもあれば広げる）。設備名の ▸ と同じ欄で、目と手が名前の列から離れない */
  function lgExpAll(S, L) {
    // 押して決めた後は、描けるロットが減って同時の作業が無くなっても残す（元の形に戻す口が消えていた。版 3.191.0）
    if (!lgAnyConc(S, L) && !(S.foldable && S.allSet)) return [];
    const fold = L.folded.size > 0, cy = S.AX - 14, word = fold ? "広げる" : "まとめる", tw = textW(word, 12, 700);
    // 名前の欄が狭いときは、左右の余白を詰めて出す（まとめる口が消えると、レーンごとに押すしかない。版 3.191.0）
    const w = Math.min(tw + 22, S.LW - 10);
    if (w < tw + 4) return [];
    return [`<g class="lg-expall" role="button" tabindex="0" data-lg-expall data-lg-tip="expall" aria-label="${fold ? "すべて広げる" : "すべてまとめる"}">`
      + `<rect class="lg-expallr" x="6" y="${cy - 10}" width="${w}" height="20" rx="10"/><text class="lg-expallt" x="${6 + w / 2}" y="${cy + 4}" text-anchor="middle">${word}</text></g>`];
  }
  /** 平均の待ちがいちばん長いレーン（見せる桁で同じなら全部。どれも同じなら無し。最初の工程に待ちは無い）: 図で最初に見る所として、地を付ける（版 3.191.0） */
  function lgTopWaits(S) {
    if (S.topWaits) return S.topWaits;
    const ws = S.lanes.map((i, n) => (n ? S.laneStat(i).wait : 0) || 0), most = ltText(Math.max(...ws)), top = ws.map((w, n) => [w, n]).filter(([w]) => w > 0 && ltText(w) === most);
    return (S.topWaits = new Set(top.length < ws.filter((w) => w > 0).length ? top.map((x) => x[1]) : []));
  }
  /** レーンの地・工程名・右の平均 */
  function lgLanes(S, L) {
    const g = [];
    // 待ちの頭はどの行もそろえる（平均の作業のいちばん長い行の後ろ。そろえると日量に触れるときだけ、行ごとに詰める。版 3.191.0）
    const z = L.tight ? 11 : 12, stats = S.lanes.map((i) => S.laneStat(i)), avgW = (e) => textW(ltText(e.avg), z, 700), wide = Math.max(...stats.map(avgW));
    const pdW = Math.max(...stats.map((e) => textW(pdText(e.perDay), z, 700)));
    const waitW = (pre) => Math.max(...stats.map((e, n) => (n ? textW(pre + ltText(e.wait), z, 700) : 0)));
    const fits = (a, pre) => 12 + a + 8 + waitW(pre) + 6 + pdW + 8 <= S.RW;
    // 見出しの「待ち」の下に入れば、行には時間だけを書く。入らなければ「待ち」を付けて行どうしでそろえる
    const under = Math.max(wide, textW("平均の作業", 11, 700) - 2), [most, pre] = fits(under, "") ? [under, ""] : [wide, "待ち "], even = fits(most, pre);
    const top = lgTopWaits(S);
    S.lanes.forEach((i, n) => {
      const [ly, lh] = L.laneY.get(i), e = S.laneStat(i), nm = S.laneName(i), cy = lgMid(S, ly, lh);
      g.push(`<rect class="lg-lane${n % 2 ? " is-alt" : ""}" x="0" y="${ly}" width="${S.W}" height="${lh}"/>`
        // スクロールで全部: レーンの頭（印・工程名・右の平均）を 1 つの組にし、送った所に合わせてレーンの中を下へ付いて来させる（lgScrollTrack）
        + (S.scroll ? `<g class="lg-lhead" data-ly="${ly}" data-lh="${lh}" data-cy="${cy}">` : "")
        + `<rect class="lg-mark" x="6" y="${cy - 6}" width="5" height="12" rx="1.5"${S.stepMode ? ` style="fill:${S.stepColor.get(i)}"` : ""}/>`
        + lgName(S, L, i, n, nm, cy, lh));
      if (S.RW) {
        const tight = L.tight ? " is-tight" : "";   // 詰まった段は、上下の行の字が触れないように名前と同じ大きさ（版 3.191.0）
        const wx = S.XR + 12 + (even ? most : avgW(e)) + 8, wt = n ? pre + ltText(e.wait) : "", tall = Math.min(lh, 16);
        if (top.has(n)) g.push(`<rect class="lg-top" x="${wx - 4}" y="${cy - tall / 2}" width="${textW(wt, z, 700) + 8}" height="${tall}" rx="${tall / 2}"/>`);
        g.push(`<text class="lg-avg${tight}" x="${S.XR + 12}" y="${cy + 4}" data-lg-tip="avg" data-lg-n="${n}">${ltText(e.avg)}`
          + `<tspan class="lg-avgw${top.has(n) ? " is-top" : ""}" x="${wx}">${wt}</tspan></text>`
          + `<text class="lg-avg lg-pd${tight}" x="${S.XR + S.RW - 8}" y="${cy + 4}" text-anchor="end" data-lg-tip="avg" data-lg-n="${n}">${pdText(e.perDay)}</text>`);
      }
      if (S.scroll) g.push("</g>");
      // 工程のレーンの中の設備ごとの帯: 左の欄の右寄せに設備名（帯の真ん中）と帯の高さの細い縦の線（工程名と設備名を 1 つの名前に読ませない）、帯の間に点線。
      // 帯は付いて来るレーンの頭の組の外（帯の名前は帯の所に留まる）
      (L.bands.get(i) || []).forEach(([e, by, bh], k) => {
        if (k) g.push(`<line class="lg-bandl" x1="${S.LW - 4}" x2="${S.XR}" y1="${by}" y2="${by}"/>`);
        g.push(`<line class="lg-bandk" x1="${S.LW - 3}" x2="${S.LW - 3}" y1="${by + 1.5}" y2="${by + bh - 1.5}"/>`);
        g.push(`<text class="lg-bandn" x="${S.LW - 7}" y="${lgMid(S, by, bh) + 4}" text-anchor="end">${esc(S.eqName(e))}</text>`);
      });
    });
    return g.concat(lgRightHead(S));
  }
  /** レーン・帯の名前の高さ。スクロールで全部を出すときの背の高いレーンは、上の端に寄せる（真ん中だと最初の画面に名前が出ない） */
  const lgMid = (S, y, h) => y + (S.scroll ? Math.min(h / 2, 16) : h / 2);
  /** 右の欄の見出し（平均の作業・待ち・日量） */
  const lgRightHead = (S) => (!S.RW ? [] : [`<text class="og-head" x="${S.XR + 12}" y="${S.TY}" data-lg-tip="avghead">平均の作業<tspan class="og-headsub" dx="6">待ち</tspan></text>`
    + `<text class="og-head" x="${S.XR + S.RW - 8}" y="${S.TY}" text-anchor="end" data-lg-tip="pdhead">日量<tspan class="og-headsub" dx="3">回/日</tspan></text>`]);

  /** 目盛り（図の右端 XR を越えない）・日の線・いまの線 */
  function lgAxis(S, L) {
    // 拡大できる手がかり（拡大していない間、目盛りの段の左の空き〈レーンの名前の欄の上〉に。採点 2026-12-lotux の 3 回目: 図の中に手がかりが無い）。
    // 目盛りの数とは 14px 以上離す（近いと軸の字の続きに見える。作った後の採点）
    const { X, x0, x1, AX, TY, LW, XR } = S;
    const zh = S.zoomed ? null : ["↔ なぞって拡大", "↔ 拡大"].find((w) => 8 + textW(w, 11, 600) <= LW - (S.elapsed ? 23 : 6)), zEnd = zh ? 8 + textW(zh, 11, 600) + 14 : -Infinity;
    const pxH = S.TW / ((x1 - x0) / 3600000), inside = (x, w) => x - w / 2 >= Math.max(LW - 8, zEnd) && x + w / 2 <= XR;
    // 目盛りの帯の地（なぞると拡大・ホイールで拡大・ダブルクリックで戻す。字より下に敷き、字の上でもなぞれるよう、押した所は座標で見る: lgBind）
    const g = [`<rect class="lg-plot${S.zoomed ? " is-zoomed" : ""}" x="${LW}" y="0" width="${S.TW}" height="${AX - 2}" data-lg-tip="plot"/>`];
    // 案 overview: 図の上の端に、元の範囲の帯と、いま見ている範囲の窓
    // 拡大中の札（左上の HTML の札）の右の端。上の端の窓はその右から
    const chipEnd = S.zoomed ? LW + 2 + textW(`拡大中 ${zoomText(S)}⟲ 元の範囲`, 12, 700) + 30 : -Infinity;
    if (zh) g.push(`<text class="lg-zhint" x="8" y="${TY}">${zh}</text>`);
    // 拡大中は、上の端（札の右）に元の範囲の帯と、いま見ている窓（全体のどこを見ているか）
    if (S.OV) {
      const ox = Math.max(LW, chipEnd + 6), ow = XR - ox, f0 = S.full[0], f1 = S.full[1], wx = (t) => ox + ((t - f0) / (f1 - f0)) * ow;
      const bar = (cls, x, w) => `<rect class="${cls}" x="${x}" y="${S.OV - 14}" width="${w}" height="5" rx="2.5"/>`;
      g.push(bar("lg-ov", ox, ow), bar("lg-ovw", wx(x0), Math.max(4, wx(x1) - wx(x0))));
    }
    if (S.elapsed) {
      const st = [1, 2, 3, 6, 12, 24, 48, 72, 168].find((h) => pxH * h >= 44) || 336;
      for (let h = Math.ceil(x0 / 3600000 / st) * st; h * 3600000 <= x1; h += st) {
        const x = X(h * 3600000), lb = `${h}h`;
        g.push(`<line class="lg-grid" x1="${x}" x2="${x}" y1="${AX}" y2="${L.bottom}"/>`);
        if (inside(x, textW(lb, 12))) g.push(`<text class="og-tick" x="${x}" y="${TY}" text-anchor="middle">${lb}</text>`);
      }
      // 名前の欄が狭くて手がかり（zh）が入らないときは、軸の説明に続けて言う
      const ew = "ロットごとに最初の作業開始を 0 にそろえた経過時間", says = [...(S.zoomed || zh ? [] : [`${ew}（目盛りをなぞって拡大）`]), ew].find((w) => XR - LW >= textW(w, 12, 700));
      if (says) g.push(`<text class="og-dayl" x="${LW}" y="${11 + S.OV}">${says}</text>`);
      return g;
    }
    const stepH = [1, 2, 3, 4, 6, 12, 24].find((h) => pxH * h >= 30) || 24, f = new Date(x0); f.setMinutes(0, 0, 0);
    const nowL = S.now > x0 && S.now < x1 ? X(S.now) - 3 - textW("いま", 11, 700) - 4 : Infinity;   // 「いま」の字の左の端
    // 日の線と日付は、「10/30」が入る間隔（日）に間引く（7 日からは月曜にそろう。前は 1 日の幅に入らないと日付が全部消え、点線だけが並んだ）
    const wd = textW("10/30", 12, 700) + 6, stepD = [1, 2, 3, 5, 7, 14, 28].find((n) => pxH * 24 * n >= wd) || 56;
    // 「いま」の字に触れる時刻は出さない（赤い字の下に数字が半分のぞいた）
    const hitsNow = (x, w) => nowL < Infinity && x + w / 2 > nowL && x - w / 2 < X(S.now) + 2;
    const dayOn = (t) => { const e = new Date(t); return (Date.UTC(e.getFullYear(), e.getMonth(), e.getDate()) / 86400000 - 4) % stepD === 0; };
    // 曜日は、どの日付にも入るときだけ付ける（字の幅の差で、付く日と付かない日が混ざった。版 3.191.0）
    const day0 = new Date(x0), days = [];
    day0.setHours(0, 0, 0, 0);
    for (const e = new Date(day0); e <= x1; e.setDate(e.getDate() + 1)) if (dayOn(e.getTime())) days.push(textW(dayText(e.getTime()), 12, 700));
    const week = Math.max(0, ...days) + 6 <= pxH * 24 * stepD;
    let nowW = "いま", dayL = nowL, lastD = null;
    const forms = (t) => { const full = dayText(t), short = full.replace(/\(.+\)$/, ""); return week ? [full, short] : [short]; };
    // 最後の日付が「いま」の字に触れて入らないときは、「10/3 いま」と 1 つにする（線だけが残り、何日か分からなかった。版 3.191.0）
    if (nowL < Infinity) {
      const e = new Date(S.now); e.setHours(0, 0, 0, 0);
      // 添えるのは今日の日付だけ（日付を間引いた長い期間で、何日も前の日付を「いま」に付けない）
      const d = e.getTime(), sd = dayText(d).replace(/\(.+\)$/, ""), word = `${sd} いま`, left = X(S.now) - 3 - textW(word, 11, 700) - 4, before = Math.max(x0, d - stepD * 86400000);
      if (d > x0 && dayOn(d) && textW(sd, 12, 700) > nowL - X(d) - 4 && X(before) + 3 + textW(forms(before).at(-1), 12, 700) <= left) { nowW = word; dayL = left; lastD = d; }
    }
    for (let t = f.getTime() + 3600000; t <= x1; t += 3600000) {
      const h = new Date(t).getHours(), x = X(t);
      if (h === 0 && dayOn(t)) {
        L.days.push(x);
        g.push(`<line class="og-day" x1="${x}" x2="${x}" y1="${AX}" y2="${L.bottom}"/>`);
        // 日付の字は、次の日の線と「いま」の字の手前までに入る形（曜日つき → 月/日）で。入らなければ出さない（目盛りの 0 が日の境を言う）
        const room = Math.min(X(Math.min(x1, t + stepD * 86400000)), S.now > t ? dayL : Infinity) - x - 4;
        const word = t !== lastD && forms(t).find((w) => textW(w, 12, 700) <= room);
        if (word) g.push(`<text class="og-dayl" x="${x + 3}" y="${11 + S.OV}">${word}</text>`);
      }
      const hw = textW(String(h), 12);
      if (h % stepH === 0 && (h || stepH < 24) && inside(x, hw) && !hitsNow(x, hw)) g.push(`<text class="og-tick" x="${x}" y="${TY}" text-anchor="middle">${h}</text>`);
    }
    const d0 = new Date(x0), next = X(new Date(d0.getFullYear(), d0.getMonth(), d0.getDate() + 1).getTime());
    if (next - LW > textW(forms(x0)[0], 12, 700) + 10) g.push(`<text class="og-dayl" x="${LW + 2}" y="${11 + S.OV}">${forms(x0)[0]}</text>`);
    if (S.now > x0 && S.now < x1) {
      g.push(`<line class="og-now" x1="${X(S.now)}" x2="${X(S.now)}" y1="${TY + 4}" y2="${L.bottom}"/>`
        + `<text class="og-nowl" x="${X(S.now) - 3}" y="${11 + S.OV}" text-anchor="end">${nowW}</text>`);
    }
    return g;
  }

  /** 最初のキーの値（鋳造番号）の帯: まとまりの最初の作業開始の所に 1 回。2 段に互い違いに置き、入らなければ後ろの区切り（-107 など）だけにする */
  function lgHeads(S, L, XR = S.XR, low = XR, tail = false) {
    if (!S.heads) return [];
    let left = 0;
    const g = [], right = [S.LW - 4, S.LW - 4], short = (k) => { const m = String(k).match(/[-_/ .][^-_/ .]*$/); return m ? m[0] : k; };
    const first = new Map(), last = new Map();
    L.lots.forEach((l) => {
      const k = S.head(l), x = S.X(ms(l.start));
      if (!first.has(k) || x < first.get(k)) first.set(k, x);
      last.set(k, Math.max(last.get(k) ?? -Infinity, x));
    });
    // 拡大して範囲の外から続く鋳造は左の端に、右の端で入らない字は右の端にそろえて全部の字で（前は後ろの区切り「-120」だけが残り、切れた字に見えた）
    const before = [...first].filter((f) => f[1] < S.LW).sort((u, v) => v[1] - u[1])[0];   // 範囲の左から続く鋳造（いちばん後に入った 1 つ）
    [...first].sort((u, v) => u[1] - v[1]).forEach(([k, x0]) => {
      if (x0 > S.XR || (x0 < S.LW && k !== before?.[0])) return;
      for (const word of [tail ? short(k) : k]) {
        const w = textW(word, 11, 700), xr = [XR, low], x1 = xr.map((e) => Math.min(Math.max(x0, S.LW), e - w));
        // 前の札に少し（LG_HEAD_SLIDE まで）重なるだけなら、右へずらして同じ段に置く（目盛りの下の 1 段の並びが、数 px の重なりで 2 段に割れない）
        const at = (r) => (x1[r] < x0 - 48 && x0 >= S.LW ? null : x1[r] >= right[r] + 6 ? x1[r] : right[r] + 6 - x1[r] <= LG_HEAD_SLIDE && right[r] + 6 + w <= xr[r] ? right[r] + 6 : null);
        const row = [0, 1].find((r) => at(r) != null);
        if (row == null) continue;
        const x = at(row);
        const fill = S.byKey ? ` style="fill:${S.gColor.get(k)}"` : "";
        g.push(`<text class="lg-head" x="${x}" y="${S.AX - 16 + row * 12}"${fill} data-lg-tip="head" data-lg-head="${esc(k)}">${esc(word)}</text>`);
        right[row] = x + w;
        return;
      }
      left++;
    });
    // 全部の字で半分も出せないときだけ、どの名も後ろの区切り（-120 など）だけにする（全部の字と混ぜない。版 3.191.0）
    const all = [...first.values()].filter((x) => x <= S.XR && x >= S.LW).length;
    // 名の入らなかった数（黙って抜けると、描いていないように見える。版 3.191.0）。「いま」の線にも重ねない
    const end = Math.min(XR, S.now == null ? XR : S.X(S.now) - 4);
    // その字の入る所が残らなければ、下の段の名をその分だけ手前で止める
    const again = () => lgHeads(S, L, XR, end - textW(`ほか ${first.size}`, 11, 700) - 10);
    if (!tail && left * 2 > all) {
      const h = lgHeads(S, L, XR, low, true);
      if (h.left < left) return h.left && !h.more && low === XR ? again() : h;
    }
    const word = `ほか ${left}`, at = [1, 0].find((r) => left && right[r] + 10 + textW(word, 11, 700) <= end);
    if (!tail && left && at == null && low === XR) return again();
    if (at != null) g.push(`<text class="lg-headn" x="${right[at] + 10}" y="${S.AX - 16 + at * 12}">${word}</text>`);
    return Object.assign(g, { left, more: at != null });
  }

  /** ロットの名乗り（キーの列 値・…）と、LT の一言 */
  const lotWho = (keys, l) => keys.map((k, j) => `${k} ${(l.parts || [l.key])[j] || "（空欄）"}`).join("・");
  const lotLt = (l) => (l.state === "open" ? "LT –（終了なし）"
    : `LT ${ltText(l.lead)}${l.state === "run" ? "（作業中）" : ""}・工程 ${ltText(l.busy)}・待ち ${ltText(l.wait)}`);
  /** 札の LT: 狭い段では「・工程 …」から畳む（途中で切れた字を見せない。版 3.192.0） */
  const lotLtHtml = (l) => lotLt(l).replace(/・.*$/, '<span class="lg-pl2">$&</span>');
  const splitTip = (d) => `同じキーの作業が ${d.splitDays} 日より離れていたので、別のロットとして分けています（1 年で一周するロット番号なら、年などの列をキーに足すと確かになります）`;
  const lotName = (l) => (l.parts || [l.key]).join(" ");

  /* 説明（触れたとき・キーボードで入ったときの HTML の 1 つの札。版 3.154.0。レビューの指摘 12: 前は棒・糸・ロットごとに SVG の <title> を持ち、
     描くたびに数百の説明の字を作っていた）。印の data-lg-tip の種類ごとに、触れた時に答えから組み立てる */
  const lotLead = (l) => (l.state === "open" ? "リードタイム: 最後の工程の作業終了が分からない"
    : `リードタイム ${ltText(l.lead)}${l.state === "run" ? "（作業中。いままで）" : ""}（工程 ${ltText(l.busy)}・待ち ${ltText(l.wait)}）`);
  const stepUntil = (S, s) => {
    const e = S.endOf(s), t0 = ms(s[0]);
    return e == null ? `（${s[6] || "作業終了の記録なし"}）` : s[5] === "r" ? "いま（作業中）"
      : `${new Date(t0).getDate() !== new Date(e).getDate() ? `${dayText(e)} ` : ""}${hm(e)}（${ltText((e - t0) / 60000)}）`;
  };
  const LG_TIPS = {
    lot: (S, L, l) => [lotWho(S.keys, l), lotLead(l), ...(l.split ? [splitTip(S.d)] : []), l.steps.map((s) => S.eqName(s[2])).join(" → ")],
    bead: (S, L, l, el) => {
      const k = +el.dataset.lgK, s = l.steps[k], u = L.unitOf.get(`${L.index.get(l.key)}:${k}`), t0 = ms(s[0]);
      return [`${lotWho(S.keys, l)}・${S.eqName(s[2])}${s[3] ? `（${s[3]}）` : ""}`, `${dayText(t0)} ${hm(t0)}〜${stepUntil(S, s)}`,
        ...(u && u.n > 1 ? [`同じ作業に ${u.n} ロット（押すと全部を選ぶ）`] : []), lotLead(l)];
    },
    str: (S, L, l, el) => {
      const a = l.steps[+el.dataset.lgP], b = l.steps[+el.dataset.lgK], wait = Math.max(0, (ms(b[0]) - S.endOf(a)) / 60000);
      return [lotWho(S.keys, l), `${S.eqName(a[2])} → ${S.eqName(b[2])} の待ち ${ltText(wait)}`];
    },
    wm: (S, L, l, el) => {
      const a = l.steps[+el.dataset.lgP], b = l.steps[+el.dataset.lgK], wait = waitsOf(l).get(+el.dataset.lgK), avg = (S.eqs[b[2]] || {}).wait;
      return [lotWho(S.keys, l), `▲ ${S.eqName(a[2])} → ${S.eqName(b[2])} の待ち ${ltText(wait)}`, `${S.eqName(b[2])} の前の平均の待ち ${ltText(avg)} より ${ltText(wait - avg)} 長い`];
    },
    lane: (S, L, l, el) => { const n = +el.dataset.lgN; return [S.laneName(S.lanes[n]), `流れの ${n + 1} 番目の工程`, ...S.laneSub(S.lanes[n])]; },
    avg: (S, L, l, el) => {
      const n = +el.dataset.lgN, e = S.laneStat(S.lanes[n]);
      return [S.laneName(S.lanes[n]), `1 工程の平均の作業 ${ltText(e.avg)}${n ? `・その前の平均の待ち ${ltText(e.wait)}` : ""}（${e.lots || 0} ロット）`,
        ...pdLines(e)];
    },
    exp: (S, L, l, el) => {
      const i = +el.dataset.lgExp, open = el.getAttribute("aria-expanded") === "true", ks = [...new Set(S.members(i).map(S.bandOf))];
      const c = Math.max(...ks.map((k) => L.nTrack.get(k) || 1));
      return [S.laneName(i), c > 1 ? `同時 ${c} ＝ 同じ時刻に動いていた作業の最大の数` : "時刻の近い作業があります",
        open ? "広げています: 同じ時刻の作業を段に分けて（押すとまとめる）" : "まとめています: 1 本に重ね、後に始まった作業が上（押すと広げる）", ...S.laneSub(i)];
    },
    expall: (S, L) => (L.folded.size ? ["すべて広げる", "同時の作業のある設備を全部、段に分けて広げます", "設備名を押すと 1 つずつ（この画面のあいだだけ）"]
      : ["すべてまとめる", "同時の作業のある設備を全部、1 本にまとめます", "設備名を押すと 1 つずつ（この画面のあいだだけ）"]),
    cov: (S, L, l, el) => [`隠れた作業 ${el.dataset.lgN}`, "まとめた帯で、後に始まった作業の下に全部が隠れています", "押すと、この設備を広げます"],
    pdhead: () => ["平均処理日量", "対象期間に 1 日あたり何回作業したか（時間の重なる作業は 1 回〈1 チャージ〉。集計の値「ロット数」は同じ作業開始の行を 1 と数える）", "作業の回数 ÷ 換算稼働日（稼働した直の数 ÷ 1 日の直数。稼働した直 ＝ 作業開始のある直）"],
    avghead: () => ["工程ごとの平均", "1 工程の作業の時間と、その工程の前の待ち（前の工程の作業終了〜作業開始）"],
    plot: (S) => [S.zoomed ? `拡大中: ${zoomText(S)}` : "時刻の目盛り", "なぞると、その範囲に拡大します", "ホイールで拡大・縮小、ダブルクリックで元の範囲"],
    head: (S, L, l, el) => [`${S.keys[0]} ${el.dataset.lgHead}`, "字の位置は、この値の最初のロットの作業開始", "触れている間、この値のロットを全部浮かせます"],
  };
  /** 平均処理日量の字（1 日あたりの作業の回数。小数 1 桁・100 以上は整数） */
  const pdText = (x) => (x == null ? "–" : x >= 100 ? String(Math.round(x)) : x.toFixed(1));
  /** 平均処理日量の説明（設備ごとに: 作業の回数 ÷ 換算稼働日〈稼働直 ÷ 1 日の直数〉） */
  const pdLines = (e) => [`平均処理日量 ${pdText(e.perDay)} 回/日（時間の重なる作業は 1 回）`, ...e.es.map((q) => (q.perDay == null
    ? `${q.name}: ${q.spd ? "この期間に稼働した直がありません" : "勤務体系が無いので出せません"}（作業 ${q.charges ?? 0} 回）`
    : `${q.name}: 作業 ${q.charges} 回 ÷ 換算稼働日 ${q.opDays} 日（稼働直 ${q.shiftsOn} ÷ 1 日の直数 ${q.spd}）＝ ${pdText(q.perDay)}`))];
  /** 拡大した範囲の字（時刻の軸は日時・経過時間の軸は時間） */
  const zoomText = (S) => {
    if (S.elapsed) return `${Math.round(S.x0 / 3600000)}h〜${Math.round(S.x1 / 3600000)}h`;
    const same = new Date(S.x0).toDateString() === new Date(S.x1).toDateString();
    return `${dayText(S.x0)} ${hm(S.x0)}〜${same ? "" : `${dayText(S.x1)} `}${hm(S.x1)}`;
  };
  let tipEl = null;
  /** 説明の札を出す（x・y は指か、キーボードで入った棒の位置。画面の端では内側へ寄せる）。lines の 1 行目は太字 */
  function tipShow(lines, x, y) {
    if (!tipEl) { tipEl = document.createElement("div"); tipEl.className = "lg-tip"; tipEl.setAttribute("role", "tooltip"); document.body.append(tipEl); }
    tipEl.replaceChildren(...lines.map((t, i) => Object.assign(document.createElement(i ? "span" : "b"), { textContent: t })));
    tipEl.hidden = false;
    tipMove(x, y);
  }
  function tipMove(x, y) {
    if (!tipEl || tipEl.hidden) return;
    const w = tipEl.offsetWidth, h = tipEl.offsetHeight, gap = 14;
    const left = x + gap + w > innerWidth - 4 ? Math.max(4, x - gap - w) : x + gap, top = y + gap + h > innerHeight - 4 ? Math.max(4, y - gap - h) : y + gap;
    tipEl.style.transform = `translate(${Math.round(left)}px,${Math.round(top)}px)`;
  }
  const tipHide = () => { if (tipEl) tipEl.hidden = true; };
  /** 触れた・入った印の説明（答えから組み立てる。説明の無い所は null） */
  function tipOf(box, el) {
    const S = box._lgS, L = box._lgL, mark = el && el.closest("[data-lg-tip], .lg-lot");
    if (!S || !mark) return null;
    const g = mark.closest(".lg-lot"), l = g ? L.lots[L.index.get(g.dataset.lgLot)] : null;
    const kind = mark.dataset.lgTip || "lot", f = LG_TIPS[kind];
    return f && (l || !g) ? f(S, L, l, mark) : null;
  }

  /** 待ちの糸の形: 直線（既定）か、滑らか（ops.thread = "curve"。版 3.162.0。利用者の要望 2026-12-15）。滑らかは前の棒の終わりから水平に出て、
      次の棒の始めへ水平に入る対称な 3 次の曲線（制御点を横に dx ずらす）。対称なので曲線の真ん中（t ＝ 0.5）は直線の真ん中と同じ点で、長い待ちの ▲ は
      曲線の上に乗る。横の間が狭い（縦に落ちる）糸も S の字に曲がるよう、dx は横の間の半分と LG_CURVE の大きい方 */
  function lgThread(S, x0, y0, x1, y1) {
    if (!S.curve || Math.abs(y1 - y0) < 0.5) return `M${x0} ${y0}L${x1} ${y1}`;
    const dx = Math.max((x1 - x0) / 2, LG_CURVE);
    return `M${x0} ${y0}C${x0 + dx} ${y0} ${x1 - dx} ${y1} ${x1} ${y1}`;
  }

  /** まとめた帯の数の左右の余白（合わせて）と、数の代わりに「·」を出す幅 */
  const LG_NUMPAD = 4, LG_DOT = 5;
  /** 細い棒の数の札（棒と同じ色。字だけを重ねると、棒が 2 本に切れて見える。x … 字の右の端）。棒 [p, q] の中に収める
      （右の端は 1px 内側。はみ出すと、隣の作業とのすき間が埋まって 1 本の棒に見える。版 3.191.0） */
  const lgChip = (cls, x, cy, nw, c, [p, q]) => {
    const x0 = Math.max(p, x - nw - 3), x1 = x > q ? x + 3 : Math.min(q - 1, x + 3);
    const r = (k, e) => `<rect class="lg-chip${cls}${k}" x="${x0}" y="${cy - 5.5 - e}" width="${x1 - x0}" height="${11 + 2 * e}" rx="3" fill="${c}"/>`;
    // 上下に縁（段の間隔より背が高いので、隣の段の棒とつながって見えた。左右は自分の棒の上なので付けない）
    return r(" is-edge", 0.8) + r("", 0);
  };
  /** 数の字の右の端: 棒の右の端から 4px。狭い棒では真ん中 */
  const lgNumEnd = ([p, q], w) => q - Math.min(LG_NUMPAD, (q - p - w) / 2);

  /** 1 本のロット（糸 → 棒 → まとめた数 → 字）。ロットは押せる物（role=button。名前はキーの組と LT。Tab で入るのは 1 本だけ: rove） */
  function lgLot(S, L, li, picked) {
    const l = L.lots[li], c = S.lotColor(l), { endOf } = S;
    const out = [`<g class="lg-lot${picked ? " is-pick" : ""}${picked && l.key === lotPick.focus ? " is-focus" : ""}" data-lg-lot="${esc(l.key)}" role="button" tabindex="-1" aria-pressed="${picked}"`
      + ` aria-label="${esc(`${lotWho(S.keys, l)}・${lotLt(l)}`)}">`];
    const us = l.steps.map((s, k) => L.unitOf.get(`${li}:${k}`)), pos = us.map((u) => [u.a, u.b, L.yOf(u)]);
    let prev = -1, waits = null;   // waits: 長い待ちの ▲ を描くときだけ数える（waitsOf）
    l.steps.forEach((s, k) => {
      if (prev >= 0 && endOf(l.steps[prev]) != null) {
        const [, pb, py] = pos[prev], [a, , cy] = pos[k], ax = Math.max(pb, a);
        if (!(pb <= S.LW && ax <= S.LW) && !(pb >= S.XR && ax >= S.XR)) {
          const far = Math.min(S.XR, ax) - pb > S.TW / 4 ? " is-long" : "";
          out.push(`<path class="lg-str${far}" d="${lgThread(S, pb, py, ax, cy)}" stroke="${S.stepMode ? CATS[5] : c}" data-lg-tip="str" data-lg-p="${prev}" data-lg-k="${k}"/>`);
          // 工程の平均より長い待ち: 糸の真ん中に小さな ▲（選んだ 1 本だけ見せる〈CSS〉。字は出さず、触れると説明。工程表の ▲ と同じ印。採点 2026-12-lotdetail の U）
          if (longWait((waits ??= waitsOf(l)).get(k), (S.eqs[s[2]] || {}).wait)) {
            const mx = (pb + ax) / 2, my = (py + cy) / 2;
            out.push(`<path class="lg-wm" d="M${mx} ${my - 6}L${mx + 6} ${my + 5}H${mx - 6}Z" data-lg-tip="wm" data-lg-p="${prev}" data-lg-k="${k}"/>`);
          }
        }
      }
      if (endOf(s) != null || prev < 0) prev = k;
    });
    l.steps.forEach((s, k) => {
      const [a0, b0, cy] = pos[k], e = endOf(s), run = s[5] === "r", bc = S.beadColor(l, s), u = us[k], bh = L.bh;
      if (b0 < S.LW || a0 > S.XR) return;      // 拡大した範囲の外の工程は描かない
      const a = Math.max(S.LW, a0), b = Math.min(S.XR, b0);
      if (e == null) {
        const r = bh / 2 + 1;
        const mark = `d="M${a} ${cy - r}L${a + r} ${cy}L${a} ${cy + r}L${a - r} ${cy}Z" stroke="${bc}"`;
        L.tops.push(`<path ${mark}/>`);   // どの棒よりも手前にもう 1 度描く（後のロットの棒に欠かれて、印と分からなかった。版 3.191.0）
        out.push(`<path class="lg-open" ${mark} data-lg-tip="bead" data-lg-k="${k}"/>`);
        return;
      }
      const at = u.n > 1 ? ` data-lg-at="${esc(batchKey(s))}"` : "";
      if (u.fold) {
        // まとめた帯: 見えている所だけを、白い縁で区切って描く（後に始まった作業に隠れた所は描かない）。触れた・選んだときは、隠れた所も含めた
        // 作業の始め〜終わりを枠で示す。ロットの数は、字の入る見えている所の右の端に（広げた形と同じ側）
        const over = picked && L.over.get(u), part = !over && u.visW < u.b - u.a - 0.5;   // over: 選んだ作業どうしが重なる所は、分けて描く
        const vs = (over || u.vis).map(([p, q]) => [Math.max(S.LW, p), Math.min(S.XR, q)]).filter(([p, q]) => q > p);
        // 選んだときは隠れた所も含めて全部を描く（選んだロットは上に重ねる。隠れた所だけの作業でも選んだ色が見える）
        if (part) out.push(`<rect class="lg-full" x="${a}" y="${cy - bh / 2}" width="${b - a}" height="${bh}" rx="${Math.min(2, bh / 2)}" fill="${bc}"${at} data-lg-tip="bead" data-lg-k="${k}"/>`);
        vs.forEach(([p, q]) => {
          out.push(`<rect class="lg-bead is-fold${part ? " is-part" : ""}${q - p < 3 ? " is-thin" : ""}" x="${p}" y="${cy - bh / 2}" width="${q - p}" height="${bh}" rx="${Math.min(2, bh / 2)}"`
            + ` fill="${bc}"${at} data-lg-tip="bead" data-lg-k="${k}"/>`);
          if (run) out.push(`<rect class="og-run" x="${p}" y="${cy - bh / 2}" width="${q - p}" height="${bh}" rx="2"/>`);
        });
        if (part) out.push(`<rect class="lg-own" x="${a - 1}" y="${cy - bh / 2 - 1.5}" width="${b - a + 2}" height="${bh + 3}" rx="2"/>`);
        // 終わりが後の作業に隠れたときは、本当の終わりに短い刻みを棒の下の外に（棒を横切らない。棒の上の点〈全部が隠れた作業〉と分ける）
        if (lgEndHid(u) && b0 <= S.XR && lgMarkFits(S, L)) out.push(`<path class="lg-end" d="M${b} ${cy + bh / 2 + 1.5}V${cy + bh / 2 + 6}" stroke="${bc}"/>`);
        // 数 は、字の入る見えている所の右の端に。一部が隠れた作業を選んだときは、全部の長さの棒の右の端に替える（広げた形と同じ所）
        const nw = textW(`${u.n}`, 11, 700), chip = bh < LG_BH_IN;
        const wide = vs.find(([p, q]) => q - p > nw + LG_NUMPAD);
        const lab = (cls, x, v) => `${chip ? lgChip(cls, x, cy, nw, bc, v) : ""}<text class="lg-n${cls}" x="${x}" y="${cy + 3.8}" text-anchor="end">${u.n}</text>`;
        if (u.n < 2) return;
        if (wide) L.told = true;
        if (wide) out.push(lab(part ? " lg-unpickn" : "", run && chip ? wide[0] + nw + 3 : lgNumEnd(wide, nw), wide));
        // 数の入らない棒は「·」（何も書かないと、1 ロットの棒と見分けられない。版 3.191.0）
        const dot = wide ? null : vs.reduce((m, v) => (!m || v[1] - v[0] >= m[1] - m[0] ? v : m), null);
        if (dot && dot[1] - dot[0] >= LG_DOT) { L.skip = true; out.push(`<text class="lg-n${part ? " lg-unpickn" : ""}" x="${(dot[0] + dot[1]) / 2}" y="${cy + 3.8}" text-anchor="middle">·</text>`); }
        if (part && b - a > nw + 8) out.push(lab(" lg-pickn", b - 4, [a, b]));
        return;
      }
      out.push(`<rect class="lg-bead" x="${a}" y="${cy - bh / 2}" width="${b - a}" height="${bh}" rx="${Math.min(3, bh / 2)}" fill="${bc}"${at} data-lg-tip="bead" data-lg-k="${k}"/>`);
      if (run) out.push(`<rect class="og-run" x="${a}" y="${cy - bh / 2}" width="${b - a}" height="${bh}" rx="2"/>`);
      if (u.n < 2) return;
      // まとめた棒のロットの数: 棒の中 → 棒の右の外（次の棒との間）→ 棒の右の端に棒と同じ色の札で重ねる（狭い大きさでも落とさない）。
      // 置いた字の箱（L.nLab。字の高さ 14px、上下 2px までの重なりは字の形が触れない）と重なる所には置かない。縦に詰んだ棒の端の字は、
      // 棒の上を左へずらして互い違いに（作った後の採点: 1280 の拡大で字が重なった）。まとめた棒はロットごとに同じ所に描くので、
      // 同じ棒（同じ所）の字は先に決めた所に描く（選んだロットの組の中にも字が要る: 薄めたロットの字に頼らない）
      const nw = textW(`${u.n}`, 11, 700), step = nw + 14, bar = `${a}|${b}|${cy}`;
      const put = (cls, x, end) => {
        L.told = true;
        const back = cls === " is-chip" ? lgChip("", x, cy, nw, bc, [a, b]) : "";
        out.push(`${back}<text class="lg-n${cls}" x="${x}" y="${cy + 3.8}"${end ? ' text-anchor="end"' : ""}>${u.n}</text>`);
      };
      const same = L.nLab.find((q) => q[4] === bar);
      if (same) { put(...same[5]); return; }
      const lab = (cls, x, end) => {
        const x0 = end ? x - nw : x, pad = cls === " is-chip" ? 3.5 : 0,   // 札は字の左右に余白がある（隣の段の札と角が触れない分も空ける）
          r = [x0 - pad, x0 + nw + pad, cy - 7, cy + 7, bar, [cls, x, end]];
        if (L.nLab.some((q) => q[0] < r[1] && r[0] < q[1] && q[2] < r[3] - 2 && r[2] < q[3] - 2)) return false;
        L.nLab.push(r);
        put(cls, x, end);
        return true;
      };
      if (bh >= LG_BH_IN && b - a > nw + 8 && lab("", b - 4, true)) return;
      // 棒の右の外は、次の棒・「いま」の線・図の右の端の 7px 手前までに字が入るときだけ（作った後の採点 2026-12-lotdetail: 1280 で次の棒といまの線に触れた）
      const nowX = S.now != null && S.X(S.now) > b ? S.X(S.now) : Infinity;
      const ox = b + 3, thin = bh < LG_BH_IN;
      // 作業中の棒は縞を隠さないよう左の端に（縞の残る幅が無ければ出さない）。ほかの細い棒は、まず棒の右の端の札で置き場をそろえる（版 3.191.0）
      if (thin && (run ? b - a > nw + 16 && lab(" is-chip", a + nw + 3, true) : b - a > nw + 4 && lab(" is-chip", lgNumEnd([a, b], nw), true))) return;
      // 棒の外の字に日の点線が重なるときは、線の右まで送る（版 3.191.0）
      const day = L.days.find((x) => x > b + 1 && x < ox + nw + 1), aside = day ? day + 3 : ox;
      const free = (x, gap) => L.th >= 7 && Math.min(u.next, S.XR, nowX) - x > nw + gap;
      // 送った先が自分の棒より次の棒に近いなら置かない（次の棒の数に見える）
      if (free(aside, day ? Math.max(7, 2 * (aside - b)) : 7) && lab(" is-out", aside, false)) return;
      if (run) return;
      if (![1, 2, 0.5, 1.5, 1.25, 0.75, 1.75].some((k) => b - a > nw + 4 + k * step && lab(" is-chip", b - 2 - k * step, true))
        // 隣の段の札にわずかに触れるだけなら、棒の右の端から少しはみ出して置く
        && !(b - a > nw + 4 && Math.min(u.next, S.XR, nowX) > b + 7 && lab(" is-chip", b + 2, true))
        && day && free(ox, 7)) lab(" is-out", ox, false);
    });
    // 字: 最初の棒の左（前の棒との間に入るとき）。キーの最後の列（ロット番号など）か、見出しの列
    const word = S.labelOf(l), [fa, , fy] = pos[0], ww = textW(word, 11, 700) + 6;
    // 段が細いときは、隣の段の棒と並ぶ所にも置かない（字が上下の棒に挟まれて読めない。版 3.191.0）
    const clear = () => L.th >= 9 || ![...L.units.values()].some((q) => q.bk === us[0].bk && Math.abs(q.track - us[0].track) === 1 && q.a < fa && fa - ww < q.b);
    if (word && fa - S.LW > ww && fa <= S.XR && us[0].room > ww + 4
      // 隣の段の字と縦に触れる所には置かない（版 3.191.0）
      && !L.nLab.some((q) => q[4] !== li && q[0] < fa - 3 && fa - ww + 3 < q[1] && q[2] < fy + 5 && fy - 5 < q[3]) && clear()) {
      L.nLab.push([fa - ww + 3, fa - 3, fy - 7, fy + 7, li]);
      L.labs.push([li, word]);
      out.push(`<text class="lg-lab" x="${fa - 3}" y="${fy + 3.8}" text-anchor="end" fill="${S.stepMode || us[0].n > 1 ? "currentColor" : c}">${esc(word)}</text>`);
    }
    out.push("</g>");
    return out.join("");
  }

  /** まとめた帯で後の作業に丸ごと隠れた作業の印（棒の上の「+n」。近い印は 1 つにまとめる）。押すと、その設備を段に分けて広げる */
  function lgHidMarks(S, L) {
    const out = [];
    if (!lgMarkFits(S, L)) return out;
    lgHidNear(S, L).forEach((q) => q.forEach(({ x, n, u }) => {
      const top = L.yOf(u) - L.bh / 2, lane = u.eq;
      out.push(`<g class="lg-cov" data-lg-exp="${lane}" data-lg-tip="cov" data-lg-n="${n}"><rect class="lg-covr" x="${x - 10}" y="${top - 12}" width="20" height="12"/>`
        + `<text x="${x}" y="${top - 2}" text-anchor="middle">+${n}</text></g>`);
    }));
    return out;
  }
  /** 隠れた作業を、帯ごとに近い物どうしでまとめる（帯 → [{ x, n, u }]） */
  function lgHidNear(S, L) {
    const by = new Map();
    L.units.forEach((u) => {
      if (!u.fold || u.out || u.visW >= LG_HID) return;
      const x = Math.max(S.LW, Math.min(S.XR, u.a)), q = by.get(u.bk) || [];
      const c = q.find((m) => Math.abs(m.x - x) <= LG_HIDGAP);
      if (c) c.n++; else q.push({ x, n: 1, u });
      by.set(u.bk, q);
    });
    return by;
  }

  /** スクロールで全部の送る箱（採点 2026-12-lotopts の J。版 3.162.0）: 送った所に合わせ、レーンの頭（印・工程名・右の平均）をそのレーンの中で
      見える上の端へ付いて来させ（レーンの下の端の手前で止まる。背の高いレーンを送っても、いまどの工程かが消えない）、いちばん下まで送ったら
      「▼ あと n レーン」を消す（is-end） */
  function lgScrollTrack(box, S) {
    const sc = box.querySelector(".lg-scroll"), sbox = box.querySelector(".lg-sbox");
    if (!sc || !sbox) return;
    const heads = [...sc.querySelectorAll(".lg-lhead")].map((g) => [g, +g.dataset.ly, +g.dataset.lh, +g.dataset.cy]);
    const on = () => {
      const top = sc.scrollTop + S.AX;
      heads.forEach(([g, ly, lh, cy]) => {
        const dy = Math.max(cy, Math.min(top + 16, ly + lh - 10)) - cy;
        if (+g.dataset.dy !== dy) { g.dataset.dy = dy; g.setAttribute("transform", `translate(0 ${dy})`); }
      });
      // 下の端が出ているか、名前が淡く消えた所（.lg-cue の 28px の半分）に入ったレーンを「あと」に数える
      const bot = top + sc.clientHeight, end = sc.scrollTop + sc.clientHeight >= sc.scrollHeight - 2;
      const n = end ? 0 : [...S.lanes].filter((i) => { const [ly, lh] = box._lgL.laneY.get(i); return ly + lh > bot + 4 || ly + lh / 2 + 5 > bot - 14; }).length;
      box.querySelectorAll(".lg-left").forEach((b) => { b.textContent = n ? `▼ あと ${n} レーン` : ""; });
      sbox.classList.toggle("is-end", end);
    };
    sc.addEventListener("scroll", on, { passive: true });
    on();
  }
  /** スクロールで全部の知らせ（下の段）: 送る箱で全部を描いているときは「全 n ロット［前から描く］」、この画面で前から描くに
      替えたときは「↕ 全部描く」（パネルの決めに戻す）。どちらもこの画面のあいだだけ（パネルの決めは組む所の「多いとき」） */
  function lgFitNote(S, L) {
    if (L.sbox && S.scroll) {
      const all = S.d.count || S.d.lots.length, n = L.lots.length;
      return `<span class="lg-allon" title="パネルの決め「多いとき: スクロールで全部」。図を縦に送ると続きのレーン"><b class="lg-left"></b>${n >= all ? `全 ${n}` : `${n}／${all}`} ロット`
        + '<button type="button" data-lg-fit="front" title="出す順の前から、パネルに入るだけ描く（この画面のあいだだけ）">前から描く</button></span>';
    }
    if (!S.front || (L.lots.length >= (S.d.count || S.d.lots.length) && L.th >= LG_TH_FIT)) return "";
    return '<button type="button" class="lg-allbtn" data-lg-fit="all" title="全部のロットを描いて縦に送る（パネルの決めに戻す）">↕ 全部描く</button>';
  }
  /** 描いたロットの数（全部を描けないとき。出す順の前から描いた数／答えのロットの数） */
  function lgShown(S, L) {
    const all = S.d.count || S.d.lots.length, n = L.lots.length, order = LG_ORDER[S.o.order || ""] || "出す順";
    if (n >= all) return S.front ? `<span class="lg-shown is-all"><span class="lg-sx">${order}に </span>${n}／${all} ロット</span>` : "";
    const tip = `パネルに入り切らないので、${order}の前から ${n} ロットだけ描いています（ほか ${all - n} ロット）。押すと描いていないロットの一覧（押すと選んで描く）`;
    return `<button type="button" class="lg-shown" title="${tip}" aria-haspopup="true" aria-expanded="false" data-lg-shown="${n}/${all}">`
      + `<span class="lg-sx">${order}に </span>${n}／${all} ロット<span class="lg-dd" aria-hidden="true">▾</span></button>`;
  }
  /** ロットの一覧の窓（押すとそのロットを選ぶ）を、開いた口（btn）の上に出す。同じ口でもう一度押すと閉じ、別の口なら替える。
      描いていないロット（「n／全部 ロット」）と、下の段で畳んだ札（＋n。版 3.154.1）の 2 つが使う */
  function lgList(box, btn, name, head, lots) {
    const old = box.querySelector(".lg-rest"), S = box._lgS, wrap = box.querySelector(".lg-wrap");
    old?.remove();
    box.querySelectorAll('[aria-haspopup][aria-expanded="true"]').forEach((x) => x.setAttribute("aria-expanded", "false"));
    if ((old && old._by === btn) || !S || !wrap) return;
    const el = document.createElement("div");
    el.className = "lg-rest"; el.setAttribute("role", "dialog"); el.setAttribute("aria-label", name); el._by = btn;
    el.innerHTML = `<p class="lg-rest-h">${esc(head)}</p><div class="lg-rest-l">${lots.map((l) => `<button type="button" data-lg-one="${esc(l.key)}"`
      + ` style="--lc:${S.lotColor(l)}"><i></i><b>${esc(lotName(l))}</b><small>${esc(l.state === "open" ? "LT –" : `LT ${ltText(l.lead)}`)}</small></button>`).join("")}</div>`;
    wrap.append(el);
    // 開いた口の左に合わせ、パネルの内に収める（右の端の口は右に寄る）
    const w = wrap.getBoundingClientRect(), b = btn.getBoundingClientRect();
    el.style.left = `${Math.max(6, Math.min(b.left - w.left, w.width - el.offsetWidth - 6))}px`;
    // 口のすぐ上に（引き出し・記号の凡例の段の高さによらない。前は下の端から決まった高さに置き、段の並びによっては開いた口に被さった。版 3.193.0）
    el.style.bottom = `${w.bottom - b.top + 4}px`;
    el.style.maxHeight = `${Math.max(80, Math.min(280, b.top - w.top - 10))}px`;
    btn.setAttribute("aria-expanded", "true");
    el.querySelector("button")?.focus();
  }
  /** 描いていないロットの一覧（「n／全部 ロット」を押す。押すとそのロットを選んで描く） */
  function lgRest(box, btn) {
    const L = box._lgL, rest = ((box._lgS || {}).d?.lots || []).filter((l) => L && !L.index.has(l.key));
    lgList(box, btn, "描いていないロット", `描いていないロット ${rest.length}（押すと選んで描く）`, rest);
  }
  /** 下の段で畳んだ札のロットの一覧（＋n を押す。押すとその 1 本に絞る。札と同じ働き） */
  function lgHid(box, btn) {
    const lots = box._lg?.lots || [], keys = [...btn.closest(".lg-pick").querySelectorAll(".lg-mem[hidden]")].map((x) => x.dataset.lgOne);
    lgList(box, btn, "ほかのロット", `ほかの ${keys.length} ロット（押すとこの 1 本に絞る）`, keys.map((k) => lots.find((l) => l.key === k)).filter(Boolean));
  }

  const UNPICK = '<button type="button" data-lg-unpick aria-label="選んだロットを外す（Esc）" title="選んだロットを外す（Esc）">×</button>';
  /** 1 本のロットの札（色・キー・同じキーの別の回の印・LT・×）。下の段と工程表の頭で同じ物 */
  const pickPill = (S, l) => `<span class="lg-pick" style="--lc:${S.lotColor(l)}"><i></i><b>${esc(lotName(l))}</b>`
    + `${l.split ? `<em class="lg-warn" title="${esc(splitTip(S.d))}">⚠同じキーの別の回あり</em>` : ""}${S.det ? "" : `<span class="lg-plt">${lotLtHtml(l)}</span>`}${UNPICK}</span>`;   // LT は引き出しの頭が言えば繰り返さない
  const setWord = () => `${lotPick.why === "batch" ? "同じ作業の" : "当たる"} ${lotPick.keys.length} ロット`;
  /** 札の字（狭いときは「同じ作業の」「当たる」を畳んで数だけに: .lg-pick.is-short） */
  const setWordHtml = () => `<span class="lg-sx">${lotPick.why === "batch" ? "同じ作業の" : "当たる"} </span>${lotPick.keys.length} ロット`;
  /** 何本もの札の字: 最後のキー（ロット番号など）で短く。同じ字が組の中で重なる（探して鋳造をまたいだ）ときは、キーの組の全部で（R1 が何本も並ばないように） */
  const setNames = (S, lots) => {
    const short = lots.map((l) => S.labelOf(l) || lotName(l));
    return new Map(lots.map((l, i) => [l.key, new Set(short).size === short.length ? short[i] : lotName(l)]));
  };
  /** 選んだロット: 1 本ならその札、何本も（同じ作業・探した）なら数と 1 本ずつの札（押すとその 1 本に絞る）。どちらも × で外す */
  function lgPicked(S) {
    const lots = S.d.lots || [], one = lots.find((l) => l.key === lotPick.focus);
    if (lotPick.keys.length === 1 && one) return pickPill(S, one);
    const set = lotPick.keys.map((k) => lots.find((l) => l.key === k)).filter(Boolean), names = setNames(S, set);
    const mem = set.map((l) => `<button type="button" class="lg-mem${l.key === lotPick.focus ? " is-on" : ""}"`
      + ` data-lg-one="${esc(l.key)}" title="${esc(`${lotWho(S.keys, l)}（押すとこの 1 本に絞る）`)}">${esc(names.get(l.key))}</button>`);
    // 畳んだ札の口（＋n。thinOut が本数を書く。押すと畳んだロットの一覧）
    const more = '<button type="button" class="lg-more" data-lg-hid aria-haspopup="true" aria-expanded="false" hidden><span data-lg-n></span><span class="lg-dd" aria-hidden="true">▾</span></button>';
    return `<span class="lg-pick is-set" title="${esc(setWord())}"><b>${setWordHtml()}</b>${mem.join("")}${more}${UNPICK}</span>`;
  }

  /** 探す欄（キーの値を打って Enter。候補は答えの全ロット） */
  const lgFind = (S) => `<input type="search" class="lg-find${lotMiss ? " is-miss" : ""}" list="lgk-${esc(S.p.id)}" value="${esc(lotFind)}" placeholder="キーで探す" aria-label="キーでロットを探す（Enter で選ぶ）"`
    + ` title="キーの値を打って Enter で選ぶ（鋳造番号だけなら、その鋳造の全ロット。全角・半角や大文字・小文字は問わない）">`
    + `<datalist id="lgk-${esc(S.p.id)}">${(S.d.lots || []).map((l) => `<option value="${esc(lotName(l))}">`).join("")}</datalist>`;

  /** 下の段の選んだロットの所（当たらなかった一言・選んだロットの札か使い方の一言）。選びを替えたとき、ここだけ書き直す（syncLots） */
  function lgPickArea(S) {
    const miss = lotMiss ? `<span class="lg-miss" role="status">「${esc(lotMiss)}」に当たるロットはありません（この期間・条件のロットから探します）</span>` : "";
    return miss + (lotPick.keys.length ? lgPicked(S) : miss ? "" : '<span class="lg-hint">ロットを押すと選び、ほかの工程の同じロットも浮きます</span>');
  }
  /** 下の段: 探す欄・選んだロット（か使い方の一言）・列の色の凡例・印の凡例 */
  /* ---- ロットの色分け（版 3.174.0。採点 2026-12-lotcolor の U）----
     下の段の「色 ▾」で、組みを開かずにパネルの上で替える（この PC の見え方。dashboard.js がパネルごとに覚え、組みの色が替わったら忘れる）。
     替えた色は組む所の「色分け」の行にも出し、当てると組みに残る。区分は キーと工程・ロットの状態（LT の長さ）・列の値（式の列も） */
  // 色は CSS の札（dashboard.css の :root の --lg-lt-*）で決め、ここは札を読む（色を 1 か所で決める。読めない間は覚えずに読み直す）
  const LT_VARS = ["short", "normal", "long", "run", "none"];
  let ltCols = null;
  const ltColors = () => {
    if (ltCols) return ltCols;
    const cs = getComputedStyle(document.documentElement), xs = LT_VARS.map((v) => cs.getPropertyValue(`--lg-lt-${v}`).trim());
    if (xs.every(Boolean)) ltCols = xs;
    return xs;
  };
  const LT_PARTS = "短い・ふつう・長い・途中", LT_NAME = `LT の長さ（${LT_PARTS}）`;
  /** LT の長さの区分: 仕上がったロットの LT を 3 等分した境で 短い・ふつう・長い。まだ流れている途中と LT の分からないロットは別の区分
      （作業中の LT は「いままで」なので、仕上がったロットと比べると短く見え、短いに紛れる）→ {names, of(ロット), color} */
  function ltBins(d) {
    const xs = (d.lots || []).filter((l) => l.state === "done" && l.lead != null).map((l) => l.lead).sort((a, b) => a - b);
    const q = (f) => (xs.length ? xs[Math.min(xs.length - 1, Math.floor(f * xs.length))] : 0);
    const t1 = q(1 / 3), t2 = q(2 / 3);
    const names = [`短い 〜${ltText(t1)}`, `ふつう ${ltText(t1)}〜${ltText(t2)}`, `長い ${ltText(t2)}〜`, "途中（まだ流れている）", "LT 不明"];
    const of = (l) => (l.state === "run" ? names[3] : l.state !== "done" || l.lead == null ? names[4] : l.lead < t1 ? names[0] : l.lead < t2 ? names[1] : names[2]);
    const cs = ltColors();
    return { names, of, color: new Map(names.map((n, i) => [n, cs[i]])), cuts: [t1, t2] };
  }
  const lcKey = (p, keys) => (keys || (p.ops || {}).keys || ["ロット"])[0];
  /** 色分けの名（札・面・組む所の言葉をそろえる） */
  const lcName = (p, v, keys) => (v === "@step" ? "工程ごと" : v === "@lot" ? "ロットごと" : v === "@lt" ? "LT の長さ" : v || `${lcKey(p, keys)}ごと`);
  // 字は見本の説明（title）にも持つ（狭いと見本だけにする: lgFootFit の shorten(".lg-cleg")）
  // 範囲を言う名（「短い 〜23.0h」）は、狭いと頭の語だけにする（後ろの色を「ほか n」に隠すより先に。版 3.193.0）
  const lcSw = (c, t, cut) => { const k = cut ? t.search(/ |（/) : -1, a = k < 0 ? t : t.slice(0, k);
    return `<span title="${esc(t)}"><i style="background:${c}"></i><span>${esc(a)}${k < 0 ? "" : `<em class="lgc-rng">${esc(t.slice(k))}</em>`}</span></span>`; };
  /** 重ねた見本と名（色が回る分け方の凡例。tail は説明だけに足す字） */
  // 「交互」の前は、狭いと畳む（何を分けるかは「色 ▾」の名が、何色かは見本が言う。版 3.193.0）
  const lcMix = (cs, t, tail = "") => {
    const k = tail ? t.lastIndexOf("交互") : 0;
    return `<span title="${esc(t + tail)}">${cs.map((c, i) => `<i style="background:${c}${i ? ";margin-left:-2px" : ""}"></i>`).join("")}<span>`
      + `${k ? `<em class="lgc-rng">${esc(t.slice(0, k))}</em>` : ""}${esc(t.slice(k))}</span></span>`;
  };
  /** 色の凡例（いつも出す。いまの色分けの値と色）。8 つまで・残りは「ほか n」 */
  /** 色のまとまりの名（ロットごとの色はキーの値をつないだ字） */
  const lcGroup = (S, g) => (S.byCol ? g : ((S.d.lots || []).find((l) => l.key === g) || { parts: [g] }).parts.join(" ")) || "（空欄）";
  /** 何色かを回す色分けの [見本の色, 名]（色ごとの名があるなら null） */
  const lcCycle = (S) => (S.stepMode ? null : S.byKey ? [ALT2, `隣の${S.keys[0]}を 2 色で交互`]
    // 色を使い切らない本数なら、色ごとの名を言う（合金をキーにすると 4 色で、どの色がどれか分からなかった。版 3.191.0）
    : !S.byCol && S.groups.length > 8 ? [CATS.slice(0, 3), "ロットごとに 8 色を回す"] : null);
  function lcLegend(S, max = 8) {
    const more = (n) => `<span class="lgc-more"${n > max ? "" : " hidden"}>ほか ${Math.max(0, n - max)}</span>`;
    if (S.stepMode) return S.lanes.slice(0, max).map((i) => lcSw(S.stepColor.get(i), S.laneName(i))).join("") + more(S.lanes.length);
    const mix = lcCycle(S);
    if (mix) return lcMix(...mix, ...(S.byKey ? ["（目盛りの下の字と同じ色）"] : []));
    return S.groups.slice(0, max).map((g) => lcSw(S.gColor.get(g), lcGroup(S, g), (S.p.ops || {}).color === "@lt")).join("") + more(S.groups.length);
  }
  /** 「色 ▾」の札（押すと色分けの面）。パネルで替えている間は印（is-over）を付ける */
  function lcBtn(S) {
    const p = S.p, cur = (p.ops || {}).color || "", over = p._lcBase != null, open = !!(lcPopEl && lcPopEl.__panel === p.id);
    const tip = `ロットの色分け: ${lcName(p, cur, S.keys)}（押すと替える）${over ? `。この PC で替えています（組んだ色は ${lcName(p, p._lcBase, S.keys)}）` : ""}`;
    // 名は狭いと隠す（lgFootFit の shorten）ので、読み上げの名は札の説明と同じ字にする
    return `<button type="button" class="lgc-btn${over ? " is-over" : ""}" data-lc-open aria-haspopup="dialog" aria-expanded="${open}" title="${esc(tip)}" aria-label="${esc(tip)}">`
      // 替えている印は色（青い地）だけにしない: 「この PC」の字も出す（作った後の採点 2026-12-lotcolor の減点 color_only）
      + `<span class="lgc-dots" aria-hidden="true"><i></i><i></i><i></i></span>色 <b>${esc(lcName(p, cur, S.keys))}</b>`
      + `${over ? '<em class="lgc-tag">⟲<span> この PC</span></em>' : ""}<span aria-hidden="true">▾</span></button>`;
  }
  /** 列の値で色分けできる列（パネルの元・設備・計算列ごとに覚える。読む間は null） */
  const lcCols = new Map();
  const lcColsKey = (p) => JSON.stringify([p.source || "", p.equip || "", p.calc || null]);
  function lcColsOf(p, done) {
    const k = lcColsKey(p);
    if (lcCols.has(k)) return lcCols.get(k);
    lcCols.set(k, null);
    window.DashFilter.fieldsOf(p).then((f) => {
      const keys = new Set((p.ops || {}).keys || []);
      lcCols.set(k, window.DashFilter.fewCols((f && f.fields) || []).filter((c) => !keys.has(c)));
    }, () => lcCols.set(k, [])).then(done);
    return null;
  }
  /** 色分けの面（押した札の下。選ぶと当てて閉じる。Esc・外を押すと閉じる） */
  let lcPopEl = null, lcPopOff = null;
  function lcClose() {
    if (lcPopOff) lcPopOff();
    lcPopOff = null; if (lcPopEl) lcPopEl.remove(); lcPopEl = null;
    document.querySelectorAll('[data-lc-open][aria-expanded="true"]').forEach((b) => b.setAttribute("aria-expanded", "false"));
  }
  function lcPopHtml(p, keys) {
    const cur = (p.ops || {}).color || "", pv = (cs) => `<span class="lgc-pv" aria-hidden="true">${cs.map((c) => `<i style="background:${c}"></i>`).join("")}</span>`;
    // sub ＝ 名の下の添え字（区分の並び。名を 1 行に保つ: 作った後の自分の確かめで「LT の長さ（短い・ふつう・長い・作業中）」が 2 行に折れた）
    const it = (v, t, cs, sub = "") => `<button type="button" role="menuitemradio" aria-checked="${cur === v}" class="lgc-it${cur === v ? " on" : ""}" data-lc-pick="${esc(v)}">`
      + `<i class="lgc-r" aria-hidden="true"></i><span>${esc(t)}${sub ? `<small>${esc(sub)}</small>` : ""}</span>${cs ? pv(cs) : ""}</button>`;
    const sec = (t, body, c) => `<div class="lgc-sec lgc-s${c}" role="group" aria-label="${esc(t)}"><div class="lgc-h">${esc(t)}</div>${body}</div>`;
    const cols = lcColsOf(p, () => { if (lcPopEl && lcPopEl.__panel === p.id) lcPopEl.__paint(); });
    const colBody = cols == null ? '<p class="lgc-note">列を読んでいます…</p>'
      : cols.length ? cols.map((c) => it(c, c)).join("") : '<p class="lgc-note">値の種類が 60 までの列がありません</p>';
    const back = p._lcBase != null ? `<button type="button" class="lgc-back" data-lc-pick="${esc(p._lcBase)}" title="組む所で決めた色分けに戻す">⟲ 組んだ色（${esc(lcName(p, p._lcBase, keys))}）に戻す</button>` : "";
    // 工程ごとの見本は、1 つ目の工程からの色（lgScene の stepColor と同じ並び。版 3.193.0）
    return `<div class="lgc-top"><b>ロットの色分け</b>${back}</div>`
      + sec("キーと工程", it("", `${lcKey(p, keys)}ごと`, ALT2) + it("@lot", "ロットごと", CATS.slice(0, 4)) + it("@step", "工程ごと", [7, 0, 1, 2].map((i) => CATS[i])), "k")
      + sec("ロットの状態", it("@lt", "LT の長さ", ltColors().slice(0, 4), LT_PARTS), "s")
      + sec("列の値", `<div class="lgc-cols">${colBody}</div>`, "c")
      + `<div class="lgc-foot"><button type="button" class="lgc-calc" data-lc-calc>＋ 区分の列を式で作る…</button><small>例: if([板厚] &gt;= 3, "厚", "薄")</small></div>`;
  }
  function lcOpen(anchor) {
    lcClose();
    const pEl = anchor.closest(".db-p"), id = pEl.dataset.id, cur = () => document.querySelector(`.db-p[data-id="${CSS.escape(id)}"]`);
    const sOf = (pe) => { const w = pe && pe.querySelector(".lg-wrap"); return w && w.parentElement._lgS; }, S = sOf(pEl);
    if (!S) return;
    const el = document.createElement("div");
    el.className = "db-pop lgc-pop"; el.setAttribute("role", "dialog"); el.setAttribute("aria-label", "ロットの色分け");
    const at = () => (cur() && cur().querySelector("[data-lc-open]")) || anchor;
    el.__panel = id;
    el.__paint = () => {
      const a = at(), S2 = sOf(cur()) || S;
      el.innerHTML = lcPopHtml(S2.p, S2.keys);
      if (a.isConnected) { a.setAttribute("aria-expanded", "true"); TPA.placeBelow(el, a, "left", { above: true }); }
    };
    document.body.append(el); lcPopEl = el; el.__paint();
    el.addEventListener("click", (e) => {
      const b = e.target.closest("button"), pe = cur();
      if (!b || !pe) return;
      if (b.dataset.lcCalc != null) { lcClose(); pe.dispatchEvent(new CustomEvent("dash:edit", { bubbles: true, detail: { calc: true } })); return; }
      if (b.dataset.lcPick == null) return;
      lcClose();
      pe.dispatchEvent(new CustomEvent("dash:lcolor", { bubbles: true, detail: { color: b.dataset.lcPick } }));
    });
    lcPopOff = TPA.dismissable(el, lcClose, { keep: { contains: (t) => !!(t && t.closest && t.closest("[data-lc-open]")) } });
    const first = el.querySelector(".lgc-it.on") || el.querySelector(".lgc-it");
    if (first) first.focus({ preventScroll: true });
  }
  document.addEventListener("click", (e) => {
    const b = e.target.closest && e.target.closest("[data-lc-open]");
    if (!b || !b.closest(".db-p")) return;
    if (lcPopEl && lcPopEl.__panel === b.closest(".db-p").dataset.id) lcClose(); else lcOpen(b);
  });
  /** 下の段（2 段。採点 2026-12-lotcolor の U）: 上の段 ＝ 探す欄・「色 ▾」・色の凡例（いつも出す）・選んだロット（か使い方の一言）・描いた数。
      下の段 ＝ 図の記号の凡例（小さく）。替える所と色の意味が隣り合い、1280 でも記号の凡例が消えない */
  function lgFoot(S, L) {
    const pickHtml = `<span class="lg-picked">${lgPickArea(S)}</span>`;
    const legend = `<span class="og-leg lg-cleg">${lcLegend(S)}</span>`;
    const anyRun = L.lots.some((l) => l.state === "run"), anyOpen = L.lots.some((l) => l.steps.some((s) => !s[1] && s[5] !== "r"));
    const anyEnd = [...L.units.values()].some((u) => !u.out && lgEndHid(u) && u.b <= S.XR) && lgMarkFits(S, L);
    const anyHid = [...L.units.values()].some((u) => u.fold && !u.out && u.visW < LG_HID) && lgMarkFits(S, L);
    return `<div class="og-foot">${lgFind(S)}${lcBtn(S)}${legend}${pickHtml}${lgShown(S, L)}${lgFitNote(S, L)}</div>`
      + `<div class="lg-keyrow"><span class="og-key"><span><i class="lg-k-bead"></i>工程の作業</span>`
      + `${L.told ? '<span title="1 回の作業（同じ設備・同じ作業開始と作業終了）に入ったロットの数。押すと全部を選びます"><b class="lg-k-n">n</b>' + `同じ作業のロット${L.skip ? "（· は省略）" : ""}</span>` : ""}`
      + `${anyHid ? '<span title="まとめた帯で、後の作業の下に全部が隠れた作業（押すと広げる）"><b class="lg-k-n">+n</b>隠れた作業</span>' : ""}`
      + `${anyEnd ? '<span title="まとめた帯で、後の作業の下に隠れた作業の本当の終わり（棒の下の短い刻み）"><i class="lg-k-end"></i>隠れた終わり</span>' : ""}`
      // 待ちの糸の印は、図の糸と同じ形（滑らかな糸なら曲線）
      + (L.nostr ? "" : S.curve ? '<span><svg class="lg-k-cur" width="12" height="9" aria-hidden="true"><path d="M0 7.5C6 7.5 6 1.5 12 1.5"/></svg>待ち（次の工程まで）</span>'
        : '<span><i class="lg-k-str"></i>待ち（次の工程まで）</span>')
      + `${lgTopWaits(S).size ? '<span title="平均の待ちがいちばん長い工程（名前と右の欄の待ちに同じ色）"><i class="lg-k-top"></i>待ちが最長の工程</span>' : ""}`
      // 作業中は棒の色に縞を重ねる（色は色分けのまま）ので、見本は形だけ（白抜きに縞）
      + `${anyRun ? '<span title="作業終了がまだ無い工程（いままで）。棒の色はそのままで縞を重ねます"><i class="lg-k-run"></i>作業中</span>' : ""}`
      + `${anyOpen ? '<span title="作業終了の記録が無い工程（区間が分からないので、作業開始に印だけ）"><i class="lg-k-open"></i>終了の記録なし</span>' : ""}`
      // 棒の横の名が何の値か（いちばん左上の名を見本に。版 3.191.0）
      + `${L.lab && S.labelName ? `<span title="棒の横の字: ${esc(S.labelName)}"><b class="lg-k-n">${esc(L.lab)}</b>${esc(S.labelName)}</span>` : ""}`
      + `${L.dense ? '<span class="lg-dense" title="段が入り切らないので、同じ段に重ねています（パネルを高くすると分かれます）">重ねて表示</span>' : ""}</span></div>`;
  }

  /** 選びを、どのロットの流れのパネル（経過時間の軸・工程表など）にも映す。図は作り直さず印（class）を替える（版 3.154.0。レビューの指摘 8:
      前は選ぶたびに全部のパネルを描き直していた）。印だけでは映せないパネル（選んだロットが描いてない・工程表・下の段の高さが変わった）だけ描き直す */
  /** 選んだロットの棒に掛かる、ほかのロットの棒の数を隠す（枠に半分だけ隠れた数が残った。版 3.192.0。GPUI は view::lotflow の labels） */
  function lgUnder(svg) {
    const n = (x, k) => +x.getAttribute(k);
    const up = [...svg.querySelectorAll(".lg-lot.is-pick .lg-bead, .lg-lot.is-pick .lg-full")].map((x) => [n(x, "x"), n(x, "y"), n(x, "x") + n(x, "width"), n(x, "y") + n(x, "height")]);
    svg.querySelectorAll(".lg-n.is-under").forEach((x) => x.classList.remove("is-under"));
    if (up.length) svg.querySelectorAll(".lg-lot:not(.is-pick) .lg-n").forEach((t) => {
      const x = n(t, "x"), y = n(t, "y");
      if (up.some((b) => x > b[0] - 2 && x - 8 < b[2] && y > b[1] && y - 9 < b[3])) t.classList.add("is-under");
    });
  }
  /** 重ねる順: ほかのロット → 選んだロット → 表に出している 1 本 */
  const lgRank = (k) => (isPicked(k) ? 1 + (k === lotPick.focus) : 0);
  const syncLots = () => document.querySelectorAll(".lg-wrap").forEach((w) => {
    const box = w.parentElement;
    if (!(box && box._lgSync && box._lgSync())) w.dispatchEvent(new CustomEvent("dash:repaint", { bubbles: true }));
  });

  /** 描き直しても、図のロットにあった入り所（キーボードの居場所）を同じロットに戻す（引き出しを出す・閉じると図を組み直す: Enter で選んで ↓ で次へ、が途切れない） */
  function lotgantt(box, ...args) {
    const a = document.activeElement, fk = a && box.contains(a) && a.matches(".lg-lot") ? a.dataset.lgLot : null;
    const r = lgPaint(box, ...args);
    if (fk && !box.contains(document.activeElement)) box.querySelector(`.lg-lot[data-lg-lot="${CSS.escape(fk)}"]`)?.focus({ preventScroll: true });
    return r;
  }
  /** 低いのでまとめた形で始めているパネルと、その断り（組む所が読む） */
  const lgAutoIds = new Set(), lgAutoWord = (p) => (lgAutoIds.has(p.id) && !(p.ops || {}).merge && (p.ops || {}).axis !== "elapsed" ? "いまは低いのでまとめて表示中" : "");
  function lgPaint(box, p, d, W, H, fit, crop) {
    box._lg = d; box._lgSync = null; box._lgS = null;
    lgBind(box);
    tipHide();
    if (!(d.lots || []).length) { box.innerHTML = `<p class="dp-empty">当たるロットがありません（期間・条件・キーの列を確かめてください）</p>`; return ""; }
    if ((p.ops || {}).view === "steps") return lotSteps(box, p, d, W);
    // 選んだロットの工程表の引き出し（図の下。工程表のパネルが同じボードにあるときは出さない〈同じ表を 2 つ並べない〉）
    let S = lgScene(p, d, crop ? W - LG_SB : W);
    // 引き出しを出すと全部のレーンが入らない（スクロールで全部なら、見える所が 3 レーンほどに満たない）低いパネルでは出さず、下の段の札か描いた数の所（lgLow）で選んだロットを言う（版 3.192.0。前は引き出しが
    // パネルの下に切れて何も出なかった）。出した形で置いてみて、入らないときだけ組み直す（高さを合わせる 2 回目の描きは、初めの答えのまま）
    const first = !fit && !crop, want = lgDrawerLot(d), drawerMax = want ? lgDrawerH(d, H) : 0;
    let pickL = first || box._lgRoomy ? want : null;
    const base = (fit || H) - S.AX - S.FOOT, place = () => { const L0 = lgFit(S, base); return pickL ? lgRoom(S, L0, base, drawerMax) : [0, L0]; };
    let [drawerH, L] = place();
    if (first && pickL) {
      box._lgRoomy = lgScrolls(S, L, base - drawerH) ? base - drawerH >= LG_SCROLL_MIN : L.bottom <= S.AX + base - drawerH + 1;
      if (!box._lgRoomy) { pickL = null; S = lgScene(p, d, W); [drawerH, L] = place(); }   // 置き方（lgFit）は S に書くので、S から作り直す
    }
    // スクロールで全部の図が送る箱に入るときは、送りの棒の幅（LG_SB）だけ細く描き直す（横にはみ出さない）
    if (lgScrolls(S, L, base - drawerH)) { S = lgScene(p, d, W - LG_SB); [drawerH, L] = place(); }
    L.sbox = crop || lgScrolls(S, L, base - drawerH);
    const tiny = L.sbox && !crop && base - drawerH < LG_TINY;
    // ロット（選んだロットは後に描く＝上に重ねる）。ロットは描く範囲（拡大した範囲）で切る
    const seq = L.lots.map((l, li) => li).sort((i, j) => lgRank(L.lots[i].key) - lgRank(L.lots[j].key));
    L.tops = [];
    L.over = lgPickOver(S, L);
    L.days = [];   // 日の点線の x（lgAxis）
    L.labs = [];   // 棒の横に書いた名（凡例の見本）
    L.nLab = [];   // 置いた 数 の字の箱（lgLot）
    const has = L.lots.some((l) => isPicked(l.key)), clip = `lgc-${String(p.id).replace(/[^\w-]/g, "_")}`;
    const head = [...lgAxis(S, L), ...lgHeads(S, L), ...lgExpAll(S, L)];
    const g = [...lgLanes(S, L), ...head, `<g class="lg-lots" clip-path="url(#${clip})">`,
      ...seq.map((li) => lgLot(S, L, li, isPicked(L.lots[li].key))), "</g>"];
    L.lab = (L.labs.sort((a, b) => a[0] - b[0])[0] || [])[1];
    // 数を 1 つも書いていない図では、「·」も出さない（何の省略か分からない。版 3.191.0）
    if (!L.told && L.skip) { L.skip = false; g.forEach((x, i) => { g[i] = x.replace(/<text class="lg-n[^>]*>·<\/text>/g, ""); }); }
    g.push(`<g class="lg-tops" clip-path="url(#${clip})" aria-hidden="true">${L.tops.join("")}</g>`, ...lgHidMarks(S, L));
    // 糸が横 1px に 1 本より多い図は、その分だけ淡くする（合金のような値をキーにすると、糸が灰色の帯になって棒も読めなかった）。2 本より多いと
    // 淡くしても帯にしかならないので出さない（触れた・選んだロットの糸だけ出す。版 3.191.0）
    S.det = !!pickL;
    const strands = L.lots.reduce((n, l) => n + Math.max(0, l.steps.length - 1), 0), thread = strands > S.TW * 2 ? 0 : Math.min(0.3, 0.3 * S.TW / Math.max(1, strands));
    L.nostr = !thread;
    const cls = `${has ? " has-pick" : ""}${thread ? "" : " is-nostr"}${lotPick.keys.length === 1 ? " is-one" : ""}${L.dense ? " is-dense" : ""}`;
    const svg = `<svg class="og-svg lg-svg${cls}" style="--lg-th:${thread.toFixed(3)}" viewBox="0 0 ${S.W} ${L.bottom + 2}"`
      + ` width="${S.W}" height="${L.bottom + 2}" role="group" aria-label="ロットの流れ（縦は工程・横は時刻。ロットごとに工程の作業の棒を待ちの糸でつないだ図。↑↓ で前後のロット）">`
      + `<defs>${RUN_PAT}<clipPath id="${clip}"><rect x="${S.LW}" y="0" width="${S.TW}" height="${L.bottom + 2}"/></clipPath></defs>${g.join("")}</svg>`;
    box.innerHTML = `<div class="og-wrap lg-wrap">${lgScrollBox(S, L, svg, head, crop ? H - S.AX : base - drawerH + (tiny ? LG_KEYH : 0), crop)}`
      + `${S.zoomed ? `<button type="button" class="lg-zoom" style="left:${S.LW + 2}px" data-lg-unzoom title="元の範囲に戻す（ダブルクリックでも）">拡大中 ${esc(zoomText(S))}<b>⟲ 元の範囲</b></button>` : ""}`
      + `${lgFoot(S, L)}${pickL ? lgDrawer(S, d, pickL, drawerH) : ""}</div>`;
    if (tiny) box.querySelector(".lg-keyrow").hidden = true;
    // 下の段がパネルの下へ出た・パネルの下が空いたら、その分だけ図の高さを替えて描き直す（1 回だけ）
    const over = lgOver(box);
    if (Math.abs(over) > 1 && !fit) return lgPaint(box, p, d, W, H, H - Math.ceil(over));
    // 下の段を出さなくてもレーンが入らなければ、図だけを送る箱に入れて描き直す（版 3.191.0。前は下のレーンが黙って切れた）
    if ((crop || (over > 1 && !L.sbox)) && !pickL && lgLow(box, S, L, H, crop) && !crop) return lgPaint(box, p, d, W, H, fit, true);
    // 下の段だけが出ているときも、棒の数と ◇ の意味を言う
    if (box.querySelector(".lg-keyrow").hidden && !box.querySelector(".og-foot").hidden) lgNote(box, S, L, null);
    // 1px までのはみ出しは描き直さないが、下の段の欄の下の枠が欠けるので、図の下の余白（2px）へ寄せる（版 3.191.0）
    if (lgOver(box) > 0.2) box.querySelector(".og-foot").style.marginTop = "-1px";
    box._lgS = S; box._lgL = L;
    // 組む所の「同じ時刻」の行に、いまの形を言う（組みが「広げる」でも、低いパネルはまとめた形で始まる。版 3.191.0）
    lgAutoIds[S.auto ? "add" : "delete"](p.id);
    const said = document.querySelector(`[data-de-lgauto="${CSS.escape(p.id)}"]`);
    if (said) said.textContent = lgAutoWord(p);
    lgScrollTrack(box, S);
    lgUnder(box.querySelector(".lg-svg"));
    lgRove(box);
    lgFootFit(box);
    lgMore(box);
    // 選びを替えたとき（syncLots）: 印を替え、下の段の選んだロットの所だけ書き直す。選んだロットが描いてない・下の段の高さが変わったときは描き直す
    const noRoom = !!want && !pickL;   // 引き出しの入らない低いパネル（選び替えても引き出しは出ない）
    box._lgSync = () => {
      // 引き出しを出す・閉じるときは描き直す（図の高さが替わる）。出したまま替えるときは中身だけ（高さはロットによらず同じ: lgDrawerH）
      const want = lgDrawerLot(d), det = box.querySelector(".lg-det");
      if ((!want !== !det && !(want && noRoom)) || box.querySelector(".og-foot").hidden) return false;
      // 測る物（lgMore・lgFootFit）は全部書き換えた後にまとめて（間で測ると、500 ロットの図の配置をその度に計算し直す。版 3.192.0）
      const redo = det && det.dataset.lgDet !== want.key;
      if (redo) det.outerHTML = lgDrawer(S, d, want, drawerH);
      const svg = box.querySelector(".lg-svg");
      if (!svg || lotPick.keys.some((k) => !L.index.has(k) && (d.lots || []).some((l) => l.key === k))) return false;
      let any = false;
      const had = document.activeElement;
      // 選んだ作業どうしの重なりが替わったロットは描き直す
      const was = L.over, fk = had && had.closest?.(".lg-lot") && svg.contains(had) ? had.dataset.lgLot : null;
      L.over = lgPickOver(S, L);
      if (was.size || L.over.size) {
        svg.querySelectorAll(".lg-lot").forEach((x) => {
          const li = L.index.get(x.dataset.lgLot);
          if (L.lots[li].steps.some((s, k) => { const u = L.unitOf.get(`${li}:${k}`); return was.has(u) || L.over.has(u); })) x.outerHTML = lgLot(S, L, li, isPicked(L.lots[li].key));
        });
      }
      svg.querySelectorAll(".lg-lot").forEach((x) => {
        const on = isPicked(x.dataset.lgLot);
        if (x.classList.contains("is-pick") !== on) { x.classList.toggle("is-pick", on); x.setAttribute("aria-pressed", on); }
        x.classList.toggle("is-focus", on && x.dataset.lgLot === lotPick.focus);
        if (on) { any = true; x.parentNode.append(x); }       // 選んだロットは上に重ねる
      });
      const lead = svg.querySelector(".lg-lot.is-focus");
      if (lead) lead.parentNode.append(lead);                 // 表に出している 1 本は、いちばん上に
      svg.classList.toggle("has-pick", any);
      lgUnder(svg);
      svg.classList.toggle("is-one", lotPick.keys.length === 1);
      if (had && had !== document.activeElement && had.isConnected) had.focus({ preventScroll: true });
      else if (fk && !had.isConnected) svg.querySelector(`.lg-lot[data-lg-lot="${CSS.escape(fk)}"]`)?.focus({ preventScroll: true });   // 上に重ねる時に外れた入り所を戻す
      const area = box.querySelector(".lg-picked"), find = box.querySelector(".lg-find");
      if (area) {
        area.innerHTML = lgPickArea(S);
        const leg = box.querySelector(".lg-cleg");
        if (leg) { leg.innerHTML = lcLegend(S); leg.hidden = false; }
        box.querySelectorAll(".lg-keyrow .og-key, .lg-keyrow .og-key > span").forEach((x) => { x.hidden = false; });
        lgFootFit(box);
      }
      if (find) { find.classList.toggle("is-miss", !!lotMiss); if (find.value !== lotFind) find.value = lotFind; }
      box.querySelector(".lg-rest")?.remove();
      lgRove(box);
      if (redo) lgMore(box);
      return Math.abs(lgOver(box) - over) <= 1;
    };
    return "";
  }
  /** スクロールで全部の図の箱: 図がパネルに入らない（L.bottom が見える高さ view ＋ 目盛りの帯を越える）ときだけ、レーンの所を縦に送る箱（lg-scroll）に入れ、
      目盛りの帯（目盛り・鋳造の字・すべて広げる・右の欄の見出し）の写しを箱の上に置く（lg-stick。貼り付き〈sticky〉は撮り直しの瞬間に位置がずれ、
      下の棒が上の端から覗いたので使わない。本の図は目盛りの帯の高さだけ上へずらし、帯は送る箱の外で切れる）。写しは本の図の後に置き、並びで上に出す
      （box.querySelector(".lg-svg") はいつも本の図を指す）。写しの押せる物は Tab で入らない（本の図の物に入る） */
  const lgScrolls = (S, L, view) => S.scroll && L.bottom + 2 > view + S.AX + 0.5;
  function lgScrollBox(S, L, svg, head, view, low) {
    if (!L.sbox) return svg;
    const stick = `<div class="lg-stick" aria-hidden="true"><svg class="og-svg lg-svg lg-svgc" viewBox="0 0 ${S.W} ${S.AX}"`
      + ` width="${S.W}" height="${S.AX}"><rect class="lg-stickbg" x="0" y="0" width="${S.W}" height="${S.AX}"/>`
      + `${head.concat(lgRightHead(S)).join("").replace(/tabindex="0"/g, 'tabindex="-1"')}</svg></div>`;
    // 送る箱の下の端を淡く消す（いちばん下まで送ると消える: lgScrollTrack の is-end）
    // 字（あと何レーン）は、下の段があればそこ（.lg-allon の前）に、無ければ箱の下の段の札に（棒の上に札を重ねない。版 3.191.0）
    const room = low && view >= LG_CUT + LG_REST ? LG_REST : 0;
    const cue = view < (room ? LG_CUT : LG_TINY) ? "" : '<div class="lg-cue" aria-hidden="true"></div>'
      + (room ? `<div class="lg-cuerow" aria-hidden="true" style="height:${room}px"><b class="lg-left"></b></div>` : "");
    return `<div class="lg-sbox"><div class="lg-scroll" style="height:${Math.max(LG_LANE * 2, view - room)}px;--lg-ax:-${S.AX}px">${svg}</div>${stick}${cue}</div>`;
  }
  /** 箱の中身が収まらない: 中身が箱の幅を越えるか、子が内の余白（縁の内側の余白）に食い込む（scrollWidth は内の余白を数えないので、
      札の × が枠に詰まっても見逃していた。版 3.154.1） */
  const spill = (x) => {
    if (x.scrollWidth > x.clientWidth + 1) return true;
    const b = x.getBoundingClientRect(), cs = getComputedStyle(x), px = (k) => parseFloat(cs[k]) || 0;
    const L = b.left + px("borderLeftWidth") + px("paddingLeft") - 0.5, R = b.right - px("borderRightWidth") - px("paddingRight") + 0.5;
    return [...x.children].some((c) => { const q = c.getBoundingClientRect(); return q.width > 0 && (q.left < L || q.right > R); });
  };
  /** 横に入らない段を、軽い物から順に畳む。row か、残したい物（keep）のどれかが収まらない（spill）間だけ、folds を 1 つずつ当てる。
      畳みは (row, bad) を受ける（bad: いま収まらないか。少しずつ畳む thinOut が測り直す） */
  function foldRow(row, keep, folds) {
    if (!row) return;
    const bad = () => spill(row) || [...row.querySelectorAll(keep)].some(spill);
    for (const f of folds) {
      if (!bad()) return;
      f(row, bad);
    }
  }
  const hideAll = (sel) => (row) => row.querySelectorAll(sel).forEach((x) => { x.hidden = true; });
  const shorten = (sel) => (row) => row.querySelectorAll(sel).forEach((x) => x.classList.add("is-short"));
  /** 何本もの札（sel）を、今の 1 本（.is-on）を中にした続いた並びで入るだけ出す（途中を抜くと並びが飛んで読み違えるので、続いた並びに）。
      今の 1 本から後ろ・前と交互に 1 本ずつ足し、溢れた側はそこで止める（溢れた 1 本は戻す）。足す数は入る本数だけなので、何百本選んでも速い。
      畳んだことは印（.lg-more: 前後へ送る口・data-lg-n の印には畳んだ本数）で見せる（印なしで消さない。版 3.154.1: 前は今の 1 本のほかを全部外し、
      全幅でも 1 本と ＋23 になって空きを残した） */
  const thinOut = (sel) => (row, bad) => {
    const xs = [...row.querySelectorAll(sel)], on = Math.max(0, xs.findIndex((x) => x.classList.contains("is-on")));
    if (!xs.length) return;
    let a = on, b = on;
    const mark = () => {
      const n = xs.length - (b - a + 1);
      row.classList.toggle("is-folded", n > 0);     // 畳んだ段（送る口の組を出すときだけ段を高くする: .lg-thead.is-folded）
      row.querySelectorAll(".lg-more").forEach((m) => {
        const c = m.querySelector("[data-lg-n]");
        m.hidden = !n;
        if (c) { c.textContent = `＋${n}`; m.title = `ほか ${n} ロット（押すと一覧）`; }
      });
    };
    xs.forEach((x, i) => { x.hidden = i !== on; });
    mark();
    const shut = [a === 0, b === xs.length - 1];     // [前, 後ろ] これ以上足せない
    for (let back = true; !(shut[0] && shut[1]); back = !back) {
      const k = shut[0] || (back && !shut[1]) ? 1 : 0, i = k ? ++b : --a;
      xs[i].hidden = false; mark();
      if (bad()) { xs[i].hidden = true; if (k) b--; else a++; mark(); shut[k] = true; }
      else shut[k] = k ? b === xs.length - 1 : a === 0;
    }
  };
  /** 下の段（上の段）が横に入らないときは、使い方の一言 → 色の凡例を後ろから「ほか n」へ（1 つは残す。版 3.174.0 から記号の凡例は 2 段目）→
      「色 ▾」の札の名（凡例と札の説明に残る）→ 札の添え字 → 何本もの札（入るだけ）→
      探す欄を詰める → 描いた数の口の添え字 → 色の凡例（選んだロットの札が入らないときだけ。選びを外すと戻る）の順に畳む
      （探す欄・選んだロット・描いた数は残す）。描いた数の口の添え字（「始まった順に」）は、どの順の前から描いたか
      なので、札を 1 本まで間引き、探す欄を詰めても入らないときだけ畳む。詰めた・畳んだ後は、空いた幅に札を入れ直す（作った後の採点 2026-12-lotfold:
      札より先に畳んでいた）。選んだロットの札は縮めると LT から切れる（.lg-plt）ので、札の LT が切れている間も凡例から外す
      （作った後の採点: 1280 で札が色の四角だけになった） */
  /** 色の凡例を後ろから 1 つずつ外し、外した数を「ほか n」に書く（最初の 1 つは残す。この段では消さない: 採点 2026-12-lotcolor） */
  const legThin = (row, bad) => {
    const leg = row.querySelector(".lg-cleg"), more = leg && leg.querySelector(".lgc-more");
    if (!more) return;
    const xs = [...leg.children].filter((x) => x !== more && !x.hidden), n0 = more.hidden ? 0 : parseInt(more.textContent.replace(/\D/g, ""), 10) || 0;
    for (let k = xs.length - 1; k >= 1 && bad(); k--) {
      xs[k].hidden = true; more.hidden = false;
      more.textContent = `ほか ${n0 + xs.length - k}`;
      more.title = xs.slice(k).map((x) => x.textContent).join("・");
    }
  };
  /** 記号の凡例の段（下の段の 2 段目）が入らないときは、後ろの記号から外す */
  const keyThin = (row, bad) => { const xs = [...row.querySelectorAll(".og-key > span")]; for (let k = xs.length - 1; k >= 1 && bad(); k--) xs[k].hidden = true; };
  const lgFootFit = (box) => {
    // 選びが替わると段の幅の要りようも替わるので、前に詰めた物を全部戻してから詰め直す（選びを外したら、選ぶ前と同じ形に戻る）
    box.querySelectorAll(".og-foot .is-short").forEach((x) => x.classList.remove("is-short"));
    const mems = thinOut(".lg-pick .lg-mem"), refill = (f) => (row, bad) => { f(row); mems(row, bad); };
    // 色の凡例を外す。空いたら、色分けの名を戻す（見本も名も無いと、何の色か分からない。版 3.193.0）
    const noLeg = (row, bad) => {
      refill(hideAll(".lg-cleg"))(row, bad);
      const b = row.querySelector(".lgc-btn.is-short");
      if (b) { b.classList.remove("is-short"); b.classList.toggle("is-short", bad()); }
    };
    const free = (f) => (row) => { if (!row.querySelector(".lg-pick, .lg-miss")) f(row); };
    // 色の凡例（.lg-cleg）は縮む欄なので、段は溢れず凡例だけが隣の字へ重なる。凡例の溢れも見る（版 3.191.0）
    foldRow(box.querySelector(".og-foot"), ".lg-pick, .lg-plt, .lg-cleg", [hideAll(".lg-hint"), shorten(".lg-cleg"),
      // 何色が何かと、何で色分けしたかは、（選んでいなければ）探す欄の広さと描いた数の順の名より先に残す（図に多い色の意味が「ほか 3」に隠れていた。版 3.193.0）
      free(shorten(".lg-find")), free(shorten(".lg-shown")), shorten(".lgc-tag"), legThin, shorten(".lgc-btn"),
      shorten(".lg-pick"), mems, refill(shorten(".lg-find")), refill(shorten(".lg-shown")),
      // それでも選んだロットの札が入らない（狭いパネルで何本も選んだ）ときだけ、色の凡例を隠して札を入れ直す（選びを外すと戻る）
      noLeg, hideAll(".lg-pl2"), hideAll(".lg-plt")]);
    foldRow(box.querySelector(".lg-keyrow"), ".og-key", [keyThin]);
  };
  /** 下の段の下の端と、パネルの箱の下の端の差（px。正ならはみ出し） */
  const lgOver = (box) => {
    const ft = box.querySelector(".lg-det") || box.querySelector(".lg-keyrow:not([hidden])") || box.querySelector(".og-foot");
    return ft ? ft.getBoundingClientRect().bottom - box.getBoundingClientRect().bottom : 0;
  };
  /** 低いパネルで下の段が入らないとき（版 3.191.0。前は下の段がパネルの下に切れ、83 本のうち 2 本だけ描いていることが分からなかった）:
      記号の凡例の段を出さない → まだ入らなければ下の段も出さず、描いたロットの数だけを名前の欄の上（「すべて広げる」の所。塞がっていればその右、まとまりの名の段なら図の右の端）に出す */
  function lgLow(box, S, L, H, crop) {
    const n = L.lots.length, all = S.d.count || S.d.lots.length, foot = box.querySelector(".og-foot");
    box.querySelector(".lg-keyrow").hidden = true;
    if (!crop && foot.getBoundingClientRect().bottom - box.getBoundingClientRect().bottom <= 1) return false;
    foot.hidden = true;
    // まとまりの名の段では、「いま」の線に重ねず、名はその手前まで
    const said = lgLowPick(S, L);
    lgNote(box, S, L, said || (n < all ? `${n}／${all} ロット` : ""), !!said);
    return L.bottom + 2 > H + 1;
  }
  /** 下の段の出ない低いパネルで、選んだロットを言う字（札と同じ言葉。選んでいなければ空。版 3.192.0） */
  const lgLowPick = (S, L) => {
    const n = L.lots.length, all = S.d.count || S.d.lots.length, drawn = n < all ? `　${n}／${all} ロット` : "";
    const one = lotPick.keys.length === 1 && (S.d.lots || []).find((l) => l.key === lotPick.focus);
    if (!one) return lotPick.keys.length ? setWord() + drawn : "";
    // 描いた数は残し、入らなければ「・工程 …」→ 外し方の順に畳む
    const full = `${lotName(one)}　${lotLt(one)}`, short = full.replace(/・.*$/, ""), off = "（もう一度押すと外れる）";
    const says = [full + off + drawn, short + off + drawn, short + drawn];
    return says.find((t) => textW(t, 12, 700) <= S.TW * LG_LOWMAX) || says[2];
  };
  /** 記号の凡例の出ない低いパネルで、棒の数と ◇ の意味を「広げる」の右の空きに言う（版 3.191.0）。下の段も出ないときは、描いたロットの数（few）と
      色の名も。few が null なら下の段は出ている */
  function lgNote(box, S, L, few, picked) {
    const pill = box.querySelector(".lg-expall"), mid = few == null;
    if (!S.RW) box.querySelectorAll(".lg-top.is-name").forEach((x) => x.remove());   // 意味を言う所（右の欄・凡例）が無い
    if (mid && !pill) return;
    const notes = L.told && !picked ? [`数字＝ロット数${L.skip ? "（· は省略）" : ""}`] : [];
    if (!picked && box.querySelector(".lg-lots .lg-open")) notes.push("◇＝終了の記録なし");
    // 名の段では名を減らさないよう 1 つだけ、名の無い段では入るだけ言う
    const from = S.LW + (few ? textW(few, 12, 700) + 14 : 0);
    while (notes.length > 1 && (S.heads || from + textW(notes.join("　"), 11, 400) > S.XR)) notes.pop();
    const note = notes.join("　");
    if (mid && !note) return;
    const fw = Math.max(few ? textW(few, 12, 700) : 0, note ? textW(note, 11, 400) : 0);
    const nx = S.now == null ? NaN : S.X(S.now), edge = S.RW ? S.XR : S.W, fx = nx > edge - fw - 5 ? Math.min(edge, nx - 5) : edge;   // 右の平均の欄には入れない（見出しの続きに読める）
    if (S.heads && pill && (few || note)) {
      box.querySelectorAll(".lg-head, .lg-headn").forEach((x) => x.remove());
      const hs = lgHeads(S, L, Math.min(S.XR, fx - fw - 8)).join("");
      box.querySelectorAll(".lg-stick svg, svg.lg-svg").forEach((x) => x.insertAdjacentHTML("beforeend", hs));
    }
    const at = !pill ? 'x="6"' : S.heads ? `x="${fx}" text-anchor="end"` : `x="${S.LW}"`;
    const add = (x) => (box.querySelector(".lg-stick svg") || box.querySelector(".lg-svg")).insertAdjacentHTML("beforeend", x);
    if (few) add(`<text class="lg-lown" ${at} y="${S.AX - (S.heads && pill && note ? 17 : 10)}">${few}</text>`);
    // 記号の凡例が出ないときも、棒の数が何かを言う（まとまりの名の段なら、描いた数の下。その幅は越えない。版 3.191.0）
    const say = (x, y, end) => add(`<text class="lg-note" x="${x}" y="${y}"${end ? ' text-anchor="end"' : ""}>${note}</text>`);
    if (note && S.heads && pill) say(fx, S.AX - 4, true);
    let nextX = S.LW + (few && pill ? textW(few, 12, 700) + 14 : 0);
    // 色の名を目盛りの下に（「すべて広げる」の右）。全部が入るときだけ
    if (!mid && !S.heads && !S.stepMode && !S.byKey && S.groups.length <= 8) {
      const word = (t) => textW(t, 12, 700), gap = word("■ ");
      let x = nextX;
      const row = S.groups.map((g) => { const t = lcGroup(S, g), at = x; x += gap + word(t) + 10;
        return `<text class="lg-lown lg-lleg" x="${at}" y="${S.AX - 10}" style="fill:${S.gColor.get(g)}">■</text><text class="lg-lown lg-lleg" x="${at + gap}" y="${S.AX - 10}">${esc(t)}</text>`; });
      if (x - 10 <= S.XR) add(row.join(""));
      if (x - 10 <= S.XR) nextX = x;
    }
    if (note && !S.heads && nextX + textW(note, 11, 400) <= S.XR) { say(nextX, S.AX - 10, false); nextX += textW(note, 11, 400) + 14; }
    // 何色かを回す色分け（ロットごとに 8 色 など）も、色の意味を言う（棒の数の意味の後ろ。「いま」の線の手前まで。短く「を回す」は省く）
    const mix = mid || S.heads ? null : lcCycle(S);
    if (mix) {
      const sw = textW("■", 12, 700) + 1, at = nextX + sw * mix[0].length + 3, name = mix[1].replace(/を回す$/, "");
      const t = (x, s, c = "") => `<text class="lg-lown lg-lleg" x="${x}" y="${S.AX - 10}"${c && ` style="fill:${c}"`}>${esc(s)}</text>`;
      if (at + textW(name, 12, 700) <= Math.min(S.XR, nx - 4 > nextX ? nx - 4 : Infinity)) add(mix[0].map((c, i) => t(nextX + sw * i, "■", c)).join("") + t(at, name));
    }
  }
  /** 引き出しに出すロット: 選んだ 1 本（何本も選んだときは表に出す 1 本〈lotPick.focus〉）。工程表のパネルがボードにあるときは出さない（null） */
  /** 引き出しの高さ（px）: 答えの中で工程のいちばん多いロットが入る高さ。パネルの高さの LG_DRAWER_MAX まで（超えた分は表の中で送る） */
  const lgDrawerH = (d, H) => Math.min(Math.round(H * LG_DRAWER_MAX), LG_DRAWER_HEAD + LG_DRAWER_ROW * (1 + Math.max(1, ...(d.lots || []).map((l) => l.steps.length))));
  /** 引き出しの高さを、押す前の図の読める度合いを保つ高さまで下げる（行 1 本ずつ。見出しと 4 行まで。超えた分は表の中で送る）: 押す前に描けていた
      ロット（L0）が全部描け、棒の太さが 数 の字の入る太さ（LG_BH_N）を割らない。下げないと、低いパネル（1280 の高さ 5 のパネル）で押したとたんに
      描いていたロットが「ほか n ロット」へ消え、まとめた棒の 数 が消え、細い帯の外の 数 が隣の帯に被る（作った後の採点 2026-12-lotdetail） → [高さ, 図の置き方] */
  function lgRoom(S, L0, base, max) {
    if (S.scroll) return [max, L0];        // スクロールで全部: 図は送るので、引き出しの分は見える高さを減らすだけ（ロットは削らない）
    const min = Math.min(max, LG_DRAWER_HEAD + LG_DRAWER_ROW * 5);
    if (L0.dense) return [max, lgFit(S, base - max)];
    for (let h = max; ; h = Math.max(min, h - LG_DRAWER_ROW)) {
      const L = lgDown(S, lgLayout(S, L0.lots, base - h));
      if (!L.dense && L.bh >= Math.min(L0.bh, LG_BH_N)) return [h, L];
      if (h <= min) return [h, lgFit(S, base - h)];
    }
  }
  const lgDrawerLot = (d) => (document.querySelector(".db-p.is-lotsteps") ? null : (d.lots || []).find((x) => x.key === lotPick.focus) || null);
  /** 選んだロットの工程表の引き出し（図の下。採点 2026-12-lotdetail の U）: 工程表のパネルと同じ表（stepsOf）を、頭の行（どのロットか・凡例・閉じる）と一緒に。
      高さは行の数に合わせ、パネルの高さの LG_DRAWER_MAX まで（超えた分は表の中で送る） */
  function lgDrawer(S, d, l, h) {
    const { c, body, who, sum } = stepsOf(S, d, l);
    return `<div class="lg-det" role="region" aria-label="選んだロットの工程表" data-lg-det="${esc(l.key)}" style="height:${h}px"><div class="lg-thead">${who}${sum}`
      + `<span class="lg-tkey"><i class="lg-tw"></i>待ち<i class="lg-tw is-long"></i>長い待ち<b class="lg-up">▲</b><small class="lg-tks">（工程の平均より長い）</small>`
      + `<i class="lg-tk" style="background:${c}"></i>作業</span>${UNPICK}</div>`
      + `<div class="lg-tab"><table class="db-table lg-table">${LG_THEAD}<tbody>${body}</tbody></table></div>`
      + '<button type="button" class="lg-tmore" data-lg-more hidden title="表の下へ送る"></button></div>';
  }
  /** 引き出しの表の下に隠れた行の数を、表の右下の印（▼ あと n 工程。押すと表の下へ送る）で見せる（低いパネルでは図の棒の太さを保つため引き出しを
      低くするので、▲ のある行が送らないと見えないことがある: 隠れた行があることを見えるように）。描いた後・中身を替えた後・表を送った後に数え直す */
  function lgMore(box) {
    const det = box.querySelector(".lg-det"), m = det && det.querySelector(".lg-tmore");
    // 頭の行は、狭いパネルでは凡例・長い待ちの計の順に畳む（版 3.192.0。前は凡例が切れ、× がパネルの外へ押し出された）
    foldRow(det && det.querySelector(".lg-thead"), ".lg-tname, .lg-tkey", [hideAll(".lg-tks"), hideAll(".lg-tkey"), hideAll(".lg-tsum")]);
    if (!m) return;
    const tab = det.querySelector(".lg-tab"), b = tab.getBoundingClientRect().bottom;
    const hid = [...tab.querySelectorAll("tbody tr")].filter((tr) => tr.getBoundingClientRect().bottom > b + 2), up = hid.filter((tr) => tr.matches(".is-long")).length;
    m.hidden = !hid.length;
    m.innerHTML = hid.length ? `▼ あと ${hid.length} 工程${up ? `<b class="lg-up">・▲ ${up}</b>` : ""}` : "";
  }
  /** Tab で入るロットは 1 本だけ（選んだ 1 本か、描いた最初のロット）。↑↓ で前後へ移る（lgBind） */
  function lgRove(box) {
    const L = box._lgL, gs = box.querySelectorAll(".lg-lot");
    if (!L) return;
    const want = L.index.has(lotPick.focus) ? lotPick.focus : (L.lots[0] || {}).key;
    gs.forEach((g) => g.setAttribute("tabindex", g.dataset.lgLot === want ? "0" : "-1"));
  }
  /** 触れたロット（親で受ける 1 つの仕組み。版 3.154.0。レビューの指摘 8: 前は CSS の :has(.lg-lot:hover) で、触れるたびに図全体の形を見直していた） */
  function lgHot(box, gs) {
    const svg = box.querySelector(".lg-svg"), list = gs ? [].concat(gs) : [], sig = list.map((g) => g.dataset.lgLot).join("\n");
    if (!svg || (svg._hotSig || "") === sig) return;
    (svg._hot || []).forEach((g) => g.classList.remove("is-hot"));
    svg._hot = list; svg._hotSig = sig;
    list.forEach((g) => g.classList.add("is-hot"));
    svg.classList.toggle("has-hot", list.length > 0);
  }
  /** 触れた所で浮かせるロット: ロットの印ならその 1 本、鋳造の字（最初のキーの値）ならその値の全ロット（どの棒がその鋳造かを色に頼らず見せる） */
  function lgHotOf(box, el) {
    const g = el.closest(".lg-lot");
    if (g) return g;
    const hd = el.closest("[data-lg-head]"), S = box._lgS, L = box._lgL;
    if (!hd || !S || !L) return null;
    const keys = new Set(L.lots.filter((l) => String(S.head(l)) === hd.dataset.lgHead).map((l) => l.key));
    return [...box.querySelectorAll(".lg-lot")].filter((x) => keys.has(x.dataset.lgLot));
  }
  /** なぞる・ホイールで決めた横の範囲（パネルの今の尺の px で a〜b）にする。範囲は 30 分より狭くしない・元の範囲より広げない */
  function lgZoomTo(box, a, b) {
    const S = box._lgS;
    if (!S) return;
    const t = (x) => S.x0 + ((x - S.LW) / S.TW) * (S.x1 - S.x0);
    let lo = t(Math.min(a, b)), hi = t(Math.max(a, b));
    if (hi - lo < 1800000) { const m = (lo + hi) / 2; lo = m - 900000; hi = m + 900000; }
    lo = Math.max(S.full[0], lo); hi = Math.min(S.full[1], hi);
    if (hi - lo >= S.full[1] - S.full[0] - 1) lgZoom.delete(S.p.id); else lgZoom.set(S.p.id, [lo, hi, S.elapsed, zsig(S.p)]);
    box.querySelector(".lg-wrap").dispatchEvent(new CustomEvent("dash:repaint", { bubbles: true }));
  }

  /** 広げる・まとめる（lane: そのレーン・null: 全部）。押した名前に入り所を戻す（キーボードで続けて替えられる） */
  function lgExpand(box, lane, refocus) {
    const S = box._lgS, L = box._lgL;
    if (!S || !L) return;
    const st = lgExpOf(S.p), foldedLane = (i) => S.members(i).map(S.bandOf).some((k) => L.folded.has(k));
    // 全部: まとめた帯が 1 つでもあれば全部を広げ、無ければ全部をまとめる。1 つ: そのレーンの今の形の逆に（st は「まとめるか」）
    if (lane == null) { st.all = L.folded.size === 0; st.lanes.clear(); } else st.lanes.set(lane, !foldedLane(lane));
    tipHide();
    box.querySelector(".lg-wrap").dispatchEvent(new CustomEvent("dash:repaint", { bubbles: true }));
    if (refocus) box.querySelector(lane == null ? ".lg-expall" : `.lg-exp[data-lg-exp="${lane}"]`)?.focus({ preventScroll: true });
  }
  /** 押す・探す・触れる・キーボード・拡大（パネルの箱に 1 回だけ付ける。答えは描くたびに box._lg） */
  function lgBind(box) {
    if (box.dataset.lgBound) return;
    box.dataset.lgBound = "1";
    box.addEventListener("scroll", (ev) => { if (ev.target.matches && ev.target.matches(".lg-det .lg-tab")) lgMore(box); }, true);   // 表を送ると、隠れた行の数を数え直す
    let drag = null, dragged = false;
    // 指の下の物。待ちの糸が棒の上に重なる所（まとめた帯では、隠れた作業から出る糸が、見えている作業の棒の真ん中から出る）は、棒を先に取る
    // （棒を押したつもりで、糸のロット 1 本だけを選ばない。触れたときの浮き・説明も押したときと同じ物）
    const hitOf = (ev) => {
      const t = ev.target;
      return t.closest && t.closest(".lg-str") ? document.elementsFromPoint(ev.clientX, ev.clientY).find((x) => x.matches(".lg-bead, .lg-open")) || t : t;
    };
    box.addEventListener("click", (ev) => {
      if (dragged) { dragged = false; return; }        // なぞって拡大した後の click は選びにしない
      const t = hitOf(ev), d = box._lg, at = t.closest("[data-lg-at], [data-lg-batch]"), one = t.closest("[data-lg-one]"), g1 = t.closest("[data-lg-lot]");
      if (t.closest("[data-lg-shown]")) return lgRest(box, t.closest("[data-lg-shown]"));
      if (t.closest("[data-lg-hid]")) return lgHid(box, t.closest("[data-lg-hid]"));
      const fit = t.closest("[data-lg-fit]");
      if (fit) {   // 前から描く／全部描く（この画面のあいだだけ）
        const P = box._lgS.p;
        if (fit.dataset.lgFit === "front") lgFront.set(P.id, zsig(P)); else lgFront.delete(P.id);
        return box.querySelector(".lg-wrap").dispatchEvent(new CustomEvent("dash:repaint", { bubbles: true }));
      }
      if (t.closest("[data-lg-unzoom]")) { lgZoom.delete(box._lgS.p.id); return box.querySelector(".lg-wrap").dispatchEvent(new CustomEvent("dash:repaint", { bubbles: true })); }
      if (t.closest("[data-lg-unpick]")) return setPick([]);
      if (t.closest("[data-lg-more]")) { const tab = box.querySelector(".lg-det .lg-tab"); return tab && tab.scrollTo({ top: tab.scrollHeight }); }
      const ex = t.closest("[data-lg-exp]");
      if (ex || t.closest("[data-lg-expall]")) return lgExpand(box, ex ? +ex.dataset.lgExp : null);
      if (one) return setPick([one.dataset.lgOne]);
      // 工程表の頭の札: 選んだロットの組はそのまま、表に出す 1 本だけを替える
      const fo = t.closest("[data-lg-focus], [data-lg-step]");   // 表のロットの札・前後へ送る口（組はそのまま）
      if (fo) return setPick(lotPick.keys, fo.dataset.lgFocus || fo.dataset.lgStep, lotPick.why);
      // まとめた棒（1 回の作業）: その作業に入った全ロット。工程表の ×n は、表のロットのまま
      if (at) {
        const keys = batchOf(d, at.dataset.lgAt || at.dataset.lgBatch), same = keys.length === lotPick.keys.length && keys.every(isPicked);
        return setPick(same && !at.dataset.lgBatch ? [] : keys, at.dataset.lgBatch ? lotPick.focus : g1.dataset.lgLot, "batch");
      }
      if (g1) { const k = g1.dataset.lgLot; return setPick(lotPick.keys.length === 1 && isPicked(k) ? [] : [k]); }
      // 図の空いた所（目盛りの帯を除く）を押しても、選んだロットを外す。一覧の外を押すと一覧を閉じる
      if (!t.closest(".lg-rest")) box.querySelector(".lg-rest")?.remove();
      if (lotPick.keys.length && t.closest(".lg-svg") && !t.closest(".lg-plot")) setPick([]);
    });
    box.addEventListener("keydown", (ev) => {
      const f = ev.target.closest(".lg-find"), g = ev.target.closest(".lg-lot");
      if (f && ev.key === "Enter") {
        ev.preventDefault();
        lotFind = f.value;
        const keys = findLots(box._lg, f.value);
        if (keys.length) return setPick(keys, keys[0], "find");
        lotMiss = f.value;
        return syncLots();
      }
      const ex = ev.target.closest(".lg-exp, .lg-expall");
      if (ex && (ev.key === "Enter" || ev.key === " ")) { ev.preventDefault(); return lgExpand(box, ex.matches(".lg-expall") ? null : +ex.dataset.lgExp, true); }
      if (!g || !box._lgL) return;
      if (ev.key === "Enter" || ev.key === " ") { ev.preventDefault(); return g.dispatchEvent(new MouseEvent("click", { bubbles: true })); }
      if (ev.key !== "ArrowDown" && ev.key !== "ArrowUp") return;
      // ↑↓: 描いた順の前・次のロットを選び、そこへ移る
      ev.preventDefault();
      const ks = box._lgL.lots.map((l) => l.key), i = ks.indexOf(g.dataset.lgLot), k = ks[Math.max(0, Math.min(ks.length - 1, i + (ev.key === "ArrowDown" ? 1 : -1)))];
      if (!k) return;
      setPick([k]);
      const to = box.querySelector(`.lg-lot[data-lg-lot="${CSS.escape(k)}"]`);
      if (to) { to.focus(); const r = to.querySelector(".lg-bead, .lg-open")?.getBoundingClientRect(); const tip = tipOf(box, to); if (r && tip) tipShow(tip, r.right, r.top); }
    });
    // 触れる: 触れたロットを浮かせ、説明の札を出す（説明は 1 つ。中身と置き場を替える）
    // 押した後は、指が動くまで説明を出さない（押して描き直した図の、指の下に来た目盛りの説明が図を覆わない。採点 2026-12-lotux）
    let still = null;
    const moved = (ev) => !still || Math.hypot(ev.clientX - still[0], ev.clientY - still[1]) >= 4;
    const hover = (ev) => {
      const t = hitOf(ev);
      lgHot(box, moved(ev) ? lgHotOf(box, t) : null);
      const tip = moved(ev) && tipOf(box, t);
      if (tip) tipShow(tip, ev.clientX, ev.clientY); else tipHide();
    };
    box.addEventListener("pointerdown", (ev) => { still = [ev.clientX, ev.clientY]; tipHide(); }, true);
    box.addEventListener("pointerover", (ev) => { if (!drag) hover(ev); });
    box.addEventListener("pointermove", (ev) => {
      if (drag) return;
      if (still && moved(ev)) { still = null; hover(ev); } else tipMove(ev.clientX, ev.clientY);
    });
    box.addEventListener("pointerleave", () => { lgHot(box, null); tipHide(); });
    box.addEventListener("focusout", () => tipHide());
    // 拡大: 目盛りの帯（図の上の端〜レーンの上）をなぞる・ホイール・ダブルクリックで戻す
    const plotAt = (ev) => {
      const S = box._lgS, svg = box.querySelector(".lg-svg");
      if (!S || !svg) return null;
      // 座標で見る（なぞる間は指を箱が捕まえるので、押した物〈target〉では図の中か分からない）
      // 留めた目盛りの帯の写し（スクロールで全部）の上は、写しの上の端から測る（本の図の目盛りの帯は送って見えないことがある）
      const c = ev.target.closest && ev.target.closest(".lg-svgc"), r = svg.getBoundingClientRect(), x = ev.clientX - r.left;
      const y = ev.clientY - (c ? c.getBoundingClientRect().top : r.top), inPlot = x >= S.LW && x <= S.XR && y >= 0 && y <= r.height;
      return { x, y, onAxis: inPlot && y < S.AX, inPlot, r };
    };
    box.addEventListener("pointerdown", (ev) => {
      const at = plotAt(ev);
      // 図の上で押したときだけ（図に重ねた札〈拡大中の札など〉を押したときは、その札の働きにする）
      if (!at || !at.onAxis || ev.button !== 0 || !ev.target.closest(".lg-svg")) return;
      ev.preventDefault();
      tipHide();
      const svg = box.querySelector(".lg-svg"), band = document.createElementNS("http://www.w3.org/2000/svg", "rect");
      band.setAttribute("class", "lg-band"); band.setAttribute("y", "0"); band.setAttribute("height", svg.getAttribute("height"));
      svg.append(band);
      drag = { x0: at.x, x: at.x, band, id: ev.pointerId };
      box.setPointerCapture?.(ev.pointerId);
      const paint = () => { band.setAttribute("x", Math.min(drag.x0, drag.x)); band.setAttribute("width", Math.abs(drag.x - drag.x0)); };
      paint();
      const move = (e) => { const S = box._lgS, x = e.clientX - at.r.left; drag.x = Math.max(S.LW, Math.min(S.XR, x)); paint(); };
      const up = () => {
        box.removeEventListener("pointermove", move); box.removeEventListener("pointerup", up); box.removeEventListener("pointercancel", up);
        const { x0, x } = drag; band.remove(); drag = null;
        if (Math.abs(x - x0) >= 6) { dragged = true; setTimeout(() => { dragged = false; }, 0); lgZoomTo(box, x0, x); }
      };
      box.addEventListener("pointermove", move); box.addEventListener("pointerup", up); box.addEventListener("pointercancel", up);
    });
    box.addEventListener("wheel", (ev) => {
      const at = plotAt(ev);
      // 縦に送る図（スクロールで全部）のレーンの上では、ホイールは送るのに使う。拡大は目盛りの帯の上だけ（前は図の上で回しても送れなかった。版 3.193.0）
      if (!at || !at.inPlot || !ev.deltaY || (!at.onAxis && box.querySelector(".lg-scroll"))) return;
      ev.preventDefault();
      const S = box._lgS, f = ev.deltaY < 0 ? 0.6 : 1 / 0.6;       // 指の所を中心に、1 目盛りで 0.6 倍（戻すと 1/0.6 倍）
      lgZoomTo(box, at.x - (at.x - S.LW) * f, at.x + (S.XR - at.x) * f);
    }, { passive: false });
    box.addEventListener("dblclick", (ev) => {
      const at = plotAt(ev);
      if (!at || !at.onAxis || !box._lgS) return;
      lgZoom.delete(box._lgS.p.id);
      box.querySelector(".lg-wrap").dispatchEvent(new CustomEvent("dash:repaint", { bubbles: true }));
    });
  }
  // Esc: 開いた一覧を閉じる → 選んだロットを外す（ほかの入力欄で打っているときは、その欄に任せる。窓・メニューの Esc は先に受けて止める）
  document.addEventListener("keydown", (ev) => {
    if (ev.key !== "Escape" || ev.defaultPrevented) return;
    const rest = document.querySelector(".lg-rest");
    if (rest) { rest.remove(); return; }
    if (!lotPick.keys.length) return;
    const t = ev.target.closest ? ev.target : document.body;
    if (!t.closest("input, textarea, select, [contenteditable]") || t.closest(".lg-find")) setPick([]);
  });

  /** 選んだロットの工程表（ops.view = "steps"）: 工程（ガントのレーンの順）・開始・終了・作業・待ちと、待ちと作業の長さの帯（時間の内訳）。
      待ちが工程の平均の待ちより長い所は ▲ と注意の色。1 回の作業に何ロットも入った行は ×n（ガントの棒と同じ形。押すと、その作業の全ロットを
      ガントで浮かせる）。表の頭の 1 行に、どのロットの表か（色・キー・LT。表の主なので大きく）・何本も選んだときはその札（押すと表の 1 本を替える。
      選んだ組はそのまま）・帯の凡例。行の上下の余白は、パネルの空きに合わせて広げる（狭い大きさでは詰め、広い大きさで表の下が空かない） */
  const LG_THEAD = '<thead><tr><th>工程</th><th>開始</th><th>終了</th><th class="num">作業</th><th class="num">待ち</th>'
    + '<th class="lg-tbh" title="行ごとの待ちと作業の長さ。このロットでいちばん長い行（待ち＋作業）を全幅にした割合">時間の内訳<small>（このロットで最も長い行＝全幅）</small></th></tr></thead>';
  const FIRST_WAIT = '<span class="lg-tab-na" title="最初の工程（前の工程が無い）">–</span>';
  /** ロット l の工程ごとの待ち（分。工程の番号 → 待ち。最初の工程は無し）: 作業開始の順に、それまでの工程の最も遅い作業終了から
      （窓の工程ごとの平均の待ちと同じ数え方）。工程表の待ち・▲ と、図の糸の ▲（lgLot）が同じ数を使う */
  function waitsOf(l) {
    const wait = new Map(), t = (x) => ms(x);
    let reach = null;
    l.steps.map((s, k) => k).sort((i, j) => t(l.steps[i][0]) - t(l.steps[j][0])).forEach((k) => {
      const s = l.steps[k];
      if (reach != null) wait.set(k, Math.max(0, (t(s[0]) - reach) / 60000));
      if (s[1]) reach = Math.max(reach ?? -Infinity, t(s[1]));
    });
    return wait;
  }
  /** 工程の平均より長い待ちか（工程表の ▲・図の糸の ▲。平均との差が 0.5 分より大きい） */
  const longWait = (w, avg) => w != null && avg != null && w > avg + 0.5;
  /** 選んだロット l の工程表の行（工程の流れの順。開始・終了・作業・待ち〈平均より長い待ちに ▲〉・時間の内訳の棒）と頭の名前。工程表のパネル（lotSteps）と、
      ロットの流れのパネルの中の工程表（lgDetail）が同じ物を使う */
  function stepsOf(S, d, l) {
    const rank = new Map(S.order.map((e, i) => [e, i])), t = (x) => (x ? ms(x) : null), when = (x) => `${dayText(x)} ${hm(x)}`, c = S.lotColor(l);
    const wait = waitsOf(l);
    const workOf = (s) => { const e = S.endOf(s); return e == null ? null : (e - t(s[0])) / 60000; };
    const rows = l.steps.map((s, k) => k).sort((i, j) => (rank.get(l.steps[i][2]) ?? 1e9) - (rank.get(l.steps[j][2]) ?? 1e9) || t(l.steps[i][0]) - t(l.steps[j][0]));
    const most = Math.max(1, ...rows.map((k) => (wait.get(k) || 0) + (workOf(l.steps[k]) || 0))), pct = (m) => `${((m || 0) / most * 100).toFixed(1)}%`;
    const body = rows.map((k) => {
      const s = l.steps[k], w = wait.get(k), wk = workOf(s), avg = (S.eqs[s[2]] || {}).wait, long = longWait(w, avg), nm = S.eqName(s[2]);
      const n = batchOf(d, batchKey(s)).length;
      const work = wk == null ? `<span class="lg-tab-na">${esc(s[6] || "終了の記録なし")}</span>` : `${ltText(wk)}${s[5] === "r" ? "（作業中）" : ""}`;
      const wtip = long ? ` title="${esc(`${nm} の平均の待ち ${ltText(avg)} より ${ltText(w - avg)} 長い`)}"` : avg != null ? ` title="平均の待ち ${ltText(avg)}"` : "";
      const bar = `<td class="lg-tbar" aria-hidden="true"><span class="lg-tw${long ? " is-long" : ""}" style="width:${pct(w)}"></span>`
        + `<span class="lg-tk${s[5] === "r" ? " is-run" : ""}" style="width:${pct(wk)};background:${c}"></span></td>`;
      return `<tr${long ? ' class="is-long"' : ""} data-lg-eq="${esc(nm)}"><th scope="row">${esc(nm)}`
        + `${n > 1 ? `<button type="button" class="lg-batch" style="background:${c}" data-lg-batch="${esc(batchKey(s))}" title="同じ作業（1 回の炉など）に入った ${n} ロット。押すとガントで全部を浮かせる">×${n}</button>` : ""}</th>`
        + `<td>${when(t(s[0]))}</td><td>${s[1] ? when(t(s[1])) : s[5] === "r" ? "いま（作業中）" : "–"}</td><td class="num">${work}</td>`
        + `<td class="num lg-twait"${wtip}>${w == null ? FIRST_WAIT : `${long ? '<b class="lg-up" aria-label="平均より長い">▲</b>' : ""}${ltText(w)}`}</td>${bar}</tr>`;
    }).join("");
    const who = `<span class="lg-tname" title="${esc(lotWho(S.keys, l))}"><i style="background:${c}"></i><b>${esc(lotName(l))}</b><small>${lotLt(l)}</small></span>`
      + `${l.split ? `<em class="lg-warn" title="${esc(splitTip(d))}">⚠同じキーの別の回あり</em>` : ""}`;
    // 頭の要約（下の段の札〈LT・工程・待ち〉に無い事）: 長い待ちの工程の数と、その待ちの和（どこで滞ったかの量）
    const long = rows.map((k) => wait.get(k)).filter((w, i) => longWait(w, (S.eqs[l.steps[rows[i]][2]] || {}).wait));
    const sum = `<span class="lg-tsum">${long.length ? `長い待ち <b>${long.length}</b> 工程・計 <b>${ltText(long.reduce((a, b) => a + b, 0))}</b>` : "長い待ちなし"}</span>`;
    return { c, rows, body, who, sum };
  }

  function lotSteps(box, p, d, W) {
    const S = lgScene(p, d, W), l = (d.lots || []).find((x) => x.key === lotPick.focus);
    if (!l) {
      // 選んだロットが、このパネルの期間・条件の答えに無い（ガントと期間・条件が違う）ときは、そうと書く
      const name = lotPick.focus.split("\u001e")[0].split("\u001f").join(" ");
      const say = lotPick.focus ? `選んだロット ${esc(name)} は、このパネルの期間・条件に入っていません`
        : "上のガントでロットを押すと、ここに工程表が出ます<small>工程ごとの開始・終了・作業・待ちを、待ちの長い所に ▲ を付けて出します</small>";
      // 選ぶ前も表の見出しを出す（どんな表が出るかを先に見せる。一言は見出しの下の空いた所の真ん中）
      box.innerHTML = `<div class="lg-wrap lg-tab-wrap"><div class="lg-tab is-empty"><table class="db-table lg-table">${LG_THEAD}</table><p class="lg-tab-empty">${say}</p></div></div>`;
      return "";
    }
    const { c, rows, body, who, sum } = stepsOf(S, d, l);
    // 何本も選んだ（まとめた棒・探した）ときは、表がそのうちのどれかを札で示し、押すと替える
    // 下の段の札（押すと選びを 1 本に絞る）と働きが違うので、形も替える（表のロットを選ぶタブ。選んだ組は替えない）
    const lots = d.lots || [], picked = lotPick.keys.map((k) => lots.find((x) => x.key === k)).filter(Boolean), names = setNames(S, picked);
    const mem = (x) => `<button type="button" role="tab" aria-selected="${x.key === l.key}" class="lg-ttab${x.key === l.key ? " is-on" : ""}"`
      + ` data-lg-focus="${esc(x.key)}" title="${esc(`${lotWho(S.keys, x)}（押すとこのロットの工程表。選んだ ${lotPick.keys.length} ロットはそのまま）`)}">${esc(names.get(x.key))}</button>`;
    // 札が入り切らないとき（foldRow）は、今の 1 本のほかの札を畳み、前後へ送る口（‹ i/n ›。組はそのまま）を出す（作った後の採点 4 回目: 探した 24 ロットが 1 本の札だけになった）
    const ks = lotPick.keys, at = ks.indexOf(l.key);
    const go = (dir, w) => `<button type="button" class="lg-tgo" data-lg-step="${esc(ks[(at + dir + ks.length) % ks.length])}" aria-label="${w}のロットの工程表">`
      + `${dir < 0 ? "‹" : "›"}</button>`;
    const set = ks.length < 2 ? ""
      : `<span class="lg-tset" role="tablist" aria-label="表に出すロット"><small>表に出すロット（${setWord()}）</small>`
        + `${picked.map(mem).join("")}`
        + `<span class="lg-tstep lg-more" hidden>${go(-1, "前")}<small>${at + 1}／${ks.length}</small>${go(1, "次")}</span></span>`;
    const key = `<span class="lg-tkey"><i class="lg-tw"></i>待ち<i class="lg-tw is-long"></i>長い待ち<b class="lg-up">▲</b>`
      + `<small class="lg-tks">（工程の平均より長い）</small><i class="lg-tk" style="background:${c}"></i>作業</span>`;
    box.innerHTML = `<div class="lg-wrap lg-tab-wrap"><div class="lg-thead">${who}${sum}${set}${key}</div>`
      + `<div class="lg-tab"><table class="db-table lg-table">${LG_THEAD}<tbody>${body}</tbody></table></div></div>`;
    // 頭の行が入らないときは、凡例の添え書き → 凡例の順に外す（どのロットの表かと札は残す。作った後の採点: 1280 で凡例が右に切れた）。
    // 何本も選んだときは、札の添え書き（表に出すロット…）→ 凡例 → 長い待ちの要約 → ロットの LT → 表に出している 1 本のほかの札、の順に（作った後の採点 3 回目）
    foldRow(box.querySelector(".lg-thead"), ".lg-tname, .lg-tset", [hideAll(".lg-tks"), hideAll(".lg-tset > small"), hideAll(".lg-tkey"), hideAll(".lg-tsum"), hideAll(".lg-tname small"),
      thinOut(".lg-tset > .lg-ttab")]);
    // 何本も選んで頭の行から LT・長い待ちの計・凡例を外したとき、表の下に空きがあれば 2 段目に出す（版 3.192.0）
    const tab = box.querySelector(".lg-tab"), tb = tab.firstChild, th = box.querySelector(".lg-thead"), tsum = th.querySelector(".lg-tsum");
    if (tsum.hidden && tab.clientHeight - tb.offsetHeight >= LG_THEAD_SUB) {
      th.insertAdjacentHTML("afterend", '<div class="lg-thead is-sub"></div>');
      const sub = th.nextElementSibling;
      sub.append(th.querySelector(".lg-tname small"), tsum, th.querySelector(".lg-tkey"));
      sub.querySelectorAll("[hidden]").forEach((x) => { x.hidden = false; });
      foldRow(sub, ".lg-tkey", [hideAll(".lg-tks"), hideAll(".lg-tkey")]);
    }
    // 行の上下の余白: 表の下の空きを行に配る（1〜9px）
    const spare = tab.clientHeight - tb.offsetHeight, per = Math.floor(spare / (rows.length + 1) / 2);
    if (per > 0) tb.style.setProperty("--lg-pad", `${Math.min(9, 1 + per)}px`);
    return "";
  }


  /* ---------------- ABC 分析と換算係数 ---------------- */
  const picked = new Map();          // パネルの id → 見ている設備（"" は全設備）。この画面のあいだだけ覚える
  const md = (s) => { const m = /^\d{4}-(\d{2})-(\d{2})/.exec(s || ""); return m ? `${+m[1]}/${+m[2]}` : ""; };
  const rangeText = (r) => (r && r[0] ? (r[0] === r[1] ? md(r[0]) : `${md(r[0])}〜${md(r[1])}`) : "");
  const qtyName = (q) => (q === "lots" ? "本数" : q === "time" ? "作業時間" : `${q}の計`);
  const num1 = (v) => v.toLocaleString("ja-JP", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const qtyText = (q, v) => (v == null ? "–" : q === "time" ? `${(v / 60).toFixed(1)}h` : (Math.round(v * 10) / 10).toLocaleString("ja-JP"));
  function abc(box, p, d, W, H) {
    const eqs = d.equips || [];
    if (!eqs.length) { box.innerHTML = '<p class="dp-empty">当たる設備がありません</p>'; return ""; }
    const o = p.ops || {}, q = d.qty || o.qty || "lots";
    if (!d.cls) { box.innerHTML = '<p class="dp-empty">品種の列を選んでください（組む所の「品種」）</p>'; return ""; }
    const want = picked.has(p.id) ? picked.get(p.id) : eqs.length > 1 ? "" : eqs[0].name;
    const cur = want === "" ? { name: "全設備", ...d.all } : eqs.find((e) => e.name === want) || eqs[0];
    const tabs = eqs.length > 1 ? `<div class="oa-tabs" role="tablist" aria-label="設備">${[{ name: "" }].concat(eqs).map((e) => {
      const on = (e.name || "") === (want === "" ? "" : cur.name);
      return `<button type="button" role="tab" class="oa-tab${on ? " on" : ""}" aria-selected="${on}" data-oa-eq="${esc(e.name)}">${esc(e.name || "全設備")}</button>`;
    }).join("")}</div>` : "";
    const items = cur.items || [];
    const wide = W >= 680 && !(o.hide || []).includes("chart"), chartW = wide ? Math.round(Math.min(W * 0.42, 420)) : 0;
    const tabH = tabs ? 30 : 0, footH = (o.hide || []).includes("foot") ? 0 : 24, headH = 24;
    const rows = items.slice(0, Math.max(1, Math.floor((H - tabH - footH - headH) / 17)));
    // 狭いパネルで入らない列は、描いた後に測って要らない順に隠す（構成比 → 換算本数 → 累積の帯 → 平均作業。版 3.47.0: 前は幅を決め打ちで
    // 判断し、組む所を開いて狭まった 1280 の画面で表の右が切れた）。印 oa-x1〜7（版 3.190.0: 4 つ隠しても入らないと、換算の列が黙って切れていた。
    // 占有時間 → 換算本数 → 換算係数 も隠し、隠した列の名は下の段の「狭いので省略」に出す）
    // 品種の列が 2 つ以上（組み合わせ。版 3.47.0）なら、列ごとに見出しを分ける（狭ければ 1 つの欄に「／」で）
    const cl = d.clsList && d.clsList.length ? d.clsList : [d.cls], split = cl.length > 1 && W - chartW >= 420 + cl.length * 70;
    const keyHead = split ? cl.map((c) => `<th scope="col" class="oa-k" title="品種の列: ${esc(c)}">${esc(c)}</th>`).join("")
      : `<th scope="col" title="品種の列: ${esc(cl.join(" × "))}">${esc(cl.join(" × "))}</th>`;
    const keyCells = (x) => (split ? (x.parts || [x.key]).map((v, i) => `<${i ? "td" : "th scope=\"row\""} class="oa-k" title="${esc(v || "（空欄）")}">${esc(v || "（空欄）")}</${i ? "td" : "th"}>`).join("")
      : `<th scope="row" title="${esc(x.key || "（空欄）")}">${esc((x.parts || [x.key]).map((v) => v || "（空欄）").join("／"))}</th>`);
    // 表示項目（版 3.48.0。利用者の要望 2026-10-21 の 3 回目の 5）: 組む所で出さないと決めた項目（o.hide）は列・図・下の段から外す。
    // ABC（rank）を出さなければ、棒・累積の帯は 1 つの色で、A・B の線も引かない
    const off = new Set(o.hide || []), show = (k) => !off.has(k), plain = RANK.B;
    const RK = ranksOf(cur, o), rs = (x) => rankStyle(x.ri ?? Math.max(0, "ABC".indexOf(x.rank)), RK.count, x.rank);
    const rankTip = RK.each ? `${qWordOf(q)}の大きい順に、品種ごとに A・B・C …（${RK.count} 段）`
      : `${qWordOf(q)}の累積構成比で ${RK.lims.map((v, i) => `${rankName(i)}（〜${+v}%）`).join("・")}・${rankName(RK.lims.length)}（残り）`;
    const lead = want === "" && d.span === "lead";       // 全設備のリードタイム（版 3.48.0。要望 6）: 1 本＝1 ロット・作業時間＝最初の作業開始〜最後の作業終了
    // 列（版 3.49.0。利用者の要望 2026-10-21 の 4 回目の 2）: 負荷を見積もる流れの順に 本数 → 平均作業（平均 LT）→ 占有時間（本数 × 平均）→ 構成比（本数・負荷）
    // → 累積と ABC（並べた量で）→ 換算係数（平均 ÷ 基準）→ 換算本数（本数 × 係数 ＝ 占有時間 ÷ 基準）。前は量の列 1 つだけで、量を作業時間にすると
    // 本数が出ず、作業時間の合計（区間の分かる作業だけ）を「リードタイム」と呼んでいた
    const unit = lead ? "ロット" : "本", ref = cur.ref;
    // 1 本あたりの時間: 列の中で 10 時間を超える物があれば列ごと時間で（11915.1 分 → 198.6h）、無ければ分。1 つの列で単位を混ぜない
    const inH = items.some((x) => x.avg != null && x.avg >= 600);
    const dur = (m) => (m == null ? "–" : inH ? `${(m / 60).toFixed(1)}h` : `${m.toFixed(1)} 分`);
    const hrs = (m) => (m == null ? "–" : `${(m / 60).toLocaleString("ja-JP", { maximumFractionDigits: m >= 6000 ? 0 : 1 })}h`);
    const lt = lead ? "平均 LT" : "平均作業", qWord = qWordOf(q);
    const COLS = [
      q !== "lots" && q !== "time" ? ["qty", `<th scope="col" title="ABC の並びに使う量">${esc(qtyName(q))}</th>`, (x) => `<td>${qtyText(q, x.qty)}</td>`] : null,
      ["lots", `<th scope="col" title="${lead ? "同じロット番号を 1 本と数えます（全設備のリードタイム）" : "作業の本数（分割したロットは 1 本）"}">${lead ? "ロット数" : "本数"}</th>`, (x) => `<td>${x.lots.toLocaleString("ja-JP")}</td>`],
      ["avg", `<th scope="col" class="oa-x4" title="${lead ? "1 ロットあたりの平均リードタイム（全設備の最初の作業開始〜最後の作業終了）" : "1 本あたりの平均作業時間（作業開始〜作業終了）"}">${lt}</th>`, (x) => `<td class="oa-x4">${dur(x.avg)}</td>`],
      ["occ", `<th scope="col" class="oa-x5" title="占有時間 ＝ ${lead ? "ロット数" : "本数"} × ${lt}（工場をその品種が占める時間の見積もり。区間の分からない${unit}も平均で見積もる）">占有時間</th>`, (x) => `<td class="oa-x5">${hrs(x.occ)}</td>`],
      ["share", `<th scope="col" class="oa-x1" title="${lead ? "ロット数" : "本数"}の構成比">本数比</th>`, (x) => `<td class="oa-x1">${(x.lotShare ?? x.share).toFixed(1)}%</td>`],
      ["lshare", '<th scope="col" class="oa-x3" title="占有時間の構成比（負荷の割合。本数比と比べると、手間のかかる品種が分かる）">負荷比</th>', (x) => `<td class="oa-x3${x.occShare - (x.lotShare ?? 0) >= 2 ? " is-up" : ""}">${(x.occShare ?? 0).toFixed(1)}%</td>`],
      ["cum", `<th scope="col" title="${qWord}の累積構成比（ABC の分け方）">累積（${qWord}）</th>`, (x, r) => `<td>`
        + `<span class="oa-cum oa-x2"><i style="width:${Math.min(100, x.cum)}%;background:${show("rank") ? r.c : plain.c}"></i></span><span class="oa-cumn">${x.cum.toFixed(1)}%</span></td>`],
      ["rank", `<th scope="col" title="${esc(rankTip)}">ABC</th>`, (x, r) => `<td class="oa-rk"><b class="oa-rank" style="--rc:${r.c};--rf:${r.f}">${r.n}</b></td>`],
      ["factor", ref ? `<th scope="col" class="oa-x7" title="地点 A（基準の期間 ${esc(rangeText(ref.range))}）の換算係数 ＝ A の${lt} ÷ A の基準">係数（A）</th>`
        : `<th scope="col" class="oa-x7" title="${lt} ÷ 基準の作業時間（基準を 1.00 としたときの何倍か）">換算係数</th>`,
        (x) => { const f = ref ? x.refFactor : x.factor; return `<td class="oa-x7 oa-f${f != null && Math.abs(f - 1) >= 0.15 ? " is-far" : ""}${ref && f == null ? " is-none" : ""}"${ref && f == null ? ' title="地点 A に無い品種（1.00 で換算）"' : ""}>${f == null ? (ref ? "1.00*" : "–") : f.toFixed(2)}</td>`; }],
      ["conv", ref ? `<th scope="col" class="oa-x6" title="${lead ? "ロット数" : "本数"}（地点 B ＝ パネルの期間）× 地点 A の係数">換算本数（A）</th>`
        : `<th scope="col" class="oa-x6" title="${lead ? "ロット数" : "本数"} × 換算係数（＝ 占有時間 ÷ 基準）">換算本数</th>`,
        (x) => { const v = ref ? x.refConv : x.conv; return `<td class="oa-x6">${v == null ? "–" : num1(v)}</td>`; }],
    ].filter((c) => c && (c[0] === "qty" || c[0] === "lots" || show(c[0])));
    const head = `<tr>${keyHead}${COLS.map((c) => c[1]).join("")}</tr>`;
    const body = rows.map((x) => {
      const r = rs(x);
      return `<tr class="oa-r-${x.rank}">${keyCells(x)}${COLS.map((c) => c[2](x, r)).join("")}</tr>`;
    }).join("");
    // 下の段の段ごとの品種の数（品種ごとに 1 段なら、数は 1 ずつなので「A〜AD の 30 段」とまとめる）
    const counts = [...new Map(items.map((x) => [x.rank, x])).values()].map((x) => [x, items.filter((y) => y.rank === x.rank).length]);
    const base = (ref ? ref.base : cur.base) || {};
    const foot = !show("foot") ? "" : `<div class="oa-foot">${show("rank") ? `<span class="oa-fa" title="${esc(rankTip)}">${RK.each && counts.length > 1 ? `品種ごと <b class="oa-rank is-s" style="--rc:${rs(counts[0][0]).c};--rf:${rs(counts[0][0]).f}">${counts[0][0].rank}</b>〜<b class="oa-rank is-s" style="--rc:${rs(counts[counts.length - 1][0]).c};--rf:${rs(counts[counts.length - 1][0]).f}">${counts[counts.length - 1][0].rank}</b> ${counts.length} 段`
        : counts.map(([x, n]) => `<b class="oa-rank is-s" style="--rc:${rs(x).c};--rf:${rs(x).f}">${x.rank}</b>${n} 品種`).join("　")}</span>` : ""}`
      + (lead ? '<span class="oa-flt" title="全設備の作業時間: 同じロット番号の、全設備の作業開始のいちばん早い時刻〜作業終了のいちばん遅い時刻（組む所の「全設備の時間」で積み上げに替えられます）">リードタイム</span>' : "")
      + (show("occ") ? `<span class="oa-fo" title="占有時間の計 ＝ 換算本数の計 × 基準の作業時間">占有時間の計 <b>${hrs(cur.occ)}</b></span>` : "")
      // 地点 A の係数で換算したとき（版 3.49.0）: A の期間と、B の本数の換算本数の計・A に無い品種の本数
      + (ref ? `<span class="oa-fc oa-fref" title="${esc(`地点 A（${rangeText(ref.range)}）の換算係数で、この期間（地点 B）の${unit}数を換算した計。A に無い品種 ${ref.missing} ${unit}は 1.00 で数えています`)}">A（${esc(rangeText(ref.range))}）の係数<i class="oa-frn">で換算 <b>${num1(ref.conv)}</b>（実${unit}数 ${num(ref.lots)}${ref.missing ? `・A に無い ${ref.missing}` : ""}）</i></span>` : "")
      + (show("factor") || show("conv") ? `<span class="oa-fb" title="換算係数の基準${ref ? "（地点 A）" : ""}">基準${ref ? "（A）" : ""}: ${esc(base.name || "–")}${base.minutes ? ` ${base.minutes.toFixed(1)} 分 ＝ 1.00` : ""}</span>` : "")
      + (show("conv") && !ref ? `<span class="oa-fc">換算本数の計 <b>${num1(cur.conv || 0)}</b>（実${unit}数 ${num(cur.lots)}）</span>` : "")
      // 作業時間の分からない作業（換算係数・平均作業に入らない）の数と理由（版 3.47.0。前は黙って「–」だった）
      + "\u0000NOCHART\u0000"
      + `${cur.noEnd ? `<span class="oa-nend" title="${esc(`区間（作業開始〜作業終了）が分からないので、平均作業・換算係数に入れていない${lead ? "ロット" : "作業"}: ${Object.entries(cur.why || {}).map(([k, n]) => `${k} ${n} ${unit}`).join("・")}`)}">区間なし ${cur.noEnd} ${unit}</span>` : ""}<span class="oa-rest"></span></div>`;
    // パレート図の棒の数: 棒の下の名前（組み合わせなら列ごとの段のいちばん長い値）が入る幅で（版 3.47.0。前は 1 本 22px で、名前が「A11…」と切れた）
    const nameW = Math.max(18, ...items.slice(0, 30).flatMap((x) => (x.parts && x.parts.length > 1 ? x.parts : [x.key || "空"]).map((v) => textW(v || "空", 11))));
    const chart = show("chart") && wide && H - tabH - footH >= 96 ? pareto(items.slice(0, Math.max(3, Math.min(items.length, Math.floor((chartW - 86) / Math.max(22, nameW + 8))))), chartW, H - tabH - footH, RK, items.length, show("rank") ? rs : null, q === "time" ? (v) => qtyText(q, v) : undefined) : "";
    // パレート図・列を出す項目に入れているのに、パネルが狭い・低いので描けないときは、そう言う（✓ と見た目を食い違わせない。2026-10-dash8 の作った後の採点）。
    // 字は列を隠し終えてから入れる（下の段が無ければ、表の上に）
    const lost = show("chart") && !chart && items.length ? ["パレート図"] : [], noChart = '<span class="oa-nochart" hidden></span>';
    box.innerHTML = `<div class="oa-wrap">${tabs}${show("foot") ? "" : `<div class="oa-notes" hidden>${noChart}</div>`}<div class="oa-main">${chart}<div class="oa-tbl"><table class="oa-table"><thead>${head}</thead><tbody>${body || `<tr><td colspan="${2 + COLS.length + (split ? cl.length - 1 : 0)}" class="dp-empty">当たる作業がありません</td></tr>`}</tbody></table></div></div>${foot.replace("\u0000NOCHART\u0000", noChart)}</div>`;
    const wrap = box.querySelector(".oa-wrap"), tw = box.querySelector(".oa-tbl"), tb = box.querySelector(".oa-table tbody");
    // 幅: 表の列（oa-x1〜4 の順に隠す）・設備の札（入らなければ選ぶ欄に替える）・下の段（基準 → 換算本数の計 → ABC の数の順に隠す）
    for (let k = 1; k <= 7 && tw && tw.scrollWidth > tw.clientWidth + 1; k++) wrap.classList.add(`no-x${k}`);
    // 隠した列の名（累積の帯 oa-x2 は列でないので言わない）
    if (tw) tw.querySelectorAll("thead th").forEach((h) => { if (!h.offsetWidth) lost.push(h.textContent); });
    const nc = wrap.querySelector(".oa-nochart");
    if (nc && lost.length) {
      nc.hidden = nc.parentElement.hidden = false; nc.textContent = `狭いので省略: ${lost.join("・")}`;
      nc.title = `パネルを広げると出ます: ${lost.join("・")}（パレート図は幅 680px 以上で、高さが足りるとき）`;
    }
    const tl = box.querySelector(".oa-tabs");
    if (tl && tl.scrollWidth > tl.clientWidth + 1) {
      tl.innerHTML = `<label class="oa-tsel">設備<select data-oa-sel aria-label="設備">${[{ name: "" }].concat(eqs).map((e) => `<option value="${esc(e.name)}"${(e.name || "") === (want === "" ? "" : cur.name) ? " selected" : ""}>${esc(e.name || "全設備")}</option>`).join("")}</select></label>`;
    }
    // 入る行だけ（描いた高さで測る）。入らない品種は下に「ほか n 品種」
    let rest = items.length - rows.length;
    const trim = () => { while (tw && tb && tb.rows.length > 1 && tw.scrollHeight > tw.clientHeight + 1) { tb.deleteRow(-1); rest++; } };
    trim();
    // 下の段を出さない組みでは、入らない品種を、省いた物と一緒に表の上で言う（版 3.190.0。前は黙って落ちた）。入る中でいちばん詳しい言い方で
    if (nc && !show("foot") && rest > 0) {
      nc.hidden = nc.parentElement.hidden = false; trim();
      const om = nc.textContent, few = lost.length > 1 ? `狭いので ${lost.length} 項目を省略` : om, r0 = `ほか ${rest} 品種`, r1 = `${r0}（パネルを高くすると出ます）`;
      const ways = [[om, r1], [om, r0], [few, r1], [few, r0]].map((x) => x.filter(Boolean).join(" ／ "));
      ways.some((t) => { nc.textContent = t; return nc.parentElement.scrollWidth <= nc.parentElement.clientWidth + 1; });
    }
    // 足を隠したパネル（ohide に foot）には「ほか n 品種」の置き場が無い（版 3.153.0: 置き場が無いまま字を入れて描きが止まっていた）
    if (rest > 0) { const rs = box.querySelector(".oa-rest"); if (rs) rs.textContent = `ほか ${rest} 品種（パネルを高くすると出ます）`; }
    // 品種が少なくて下が空くときは、行を高くして埋める（18〜28px。2026-10-ops の 3 回目で決めた G: 表の下が大きく空いていた）
    else if (tw && tb && tb.rows.length) {
      const free = tw.clientHeight - tw.querySelector("thead").offsetHeight, rh = Math.max(18, Math.min(28, Math.floor(free / tb.rows.length) - 1));
      if (rh > 18) tw.style.setProperty("--oa-rh", `${rh}px`);
    }
    // 知らせと下の段は、字（ほか n 品種 も）が出そろってから幅に収める
    const ft = box.querySelector(".oa-foot"), over = (e) => e && e.scrollWidth > e.clientWidth + 1;
    if (nc && lost.length > 1 && (show("foot") || !rest) && over(nc.parentElement)) nc.textContent = `狭いので ${lost.length} 項目を省略`;
    // 地点 A の換算の計は、いつの係数かだけを最後まで残す（見出しの「（A）」がどの期間か分からなくなる）
    const drop = (sel) => { if (over(ft)) { const x = ft.querySelector(sel); if (x) x.remove(); } };
    [".oa-fb", ".oa-fo", ".oa-fc:not(.oa-fref)", ".oa-frn"].forEach(drop);
    // まだ入らなければ、残りの品種の数だけを言う（中身の段の数より先に、出し方の説明を落とす）
    if (rest > 0 && over(ft)) { const rs = ft.querySelector(".oa-rest"); if (rs) { rs.title = rs.textContent; rs.textContent = `ほか ${rest} 品種`; } }
    [".oa-fa", ".oa-fref"].forEach(drop);
    if (!box.dataset.oaBound) {
      box.dataset.oaBound = "1";
      box.addEventListener("click", (e) => {
        const b = e.target.closest("[data-oa-eq]"); if (!b) return;
        picked.set(p.id, b.dataset.oaEq);
        box.dispatchEvent(new CustomEvent("dash:repaint", { bubbles: true }));
      });
      box.addEventListener("change", (e) => {
        const x = e.target.closest("[data-oa-sel]"); if (!x) return;
        picked.set(p.id, x.value);
        box.dispatchEvent(new CustomEvent("dash:repaint", { bubbles: true }));
      });
    }
    return "";
  }
  /** パレート図（棒＝量の大きい順・ABC の色。線＝累積構成比。A・B の線） */
  const LIM_GAP = 12;       // 線の字どうしの間（11px の字が重ならない）
  /** 下から上へ並ぶ字の縦の位置を、LIM_GAP ずつ離して lo〜hi に収める（上へ逃がし、上の端に当たれば下へ戻す）。入らない数なら元のまま */
  const spreadY = (ys, lo, hi) => {
    if (ys.length * LIM_GAP > hi - lo) return ys;
    const out = ys.slice();
    for (let i = 1; i < out.length; i++) out[i] = Math.min(out[i], out[i - 1] - LIM_GAP);
    for (let i = out.length - 1, floor = lo; i >= 0; i--) { out[i] = Math.max(out[i], floor); floor = out[i] + LIM_GAP; }
    return out;
  };
  function pareto(items, W, H, RK, all = items.length, rs = null, qText = (v) => (Math.round(v * 10) / 10).toLocaleString("ja-JP")) {
    const ranks = !!rs;
    if (!items.length || H < 80) return "";
    const cut = all > items.length;       // 棒にしたのが上位だけなら、図の左上にそう書く（版 3.47.0。省いたことが見えなかった: 2026-10-ops4 の 2 回目の採点）
    // 品種が組み合わせ（版 3.47.0）なら、棒の下の名前を列ごとの段にする（A1100 と H14。1 段の「A1100／H14」より棒の幅に入る）
    const rows = Math.min(3, Math.max(1, ...items.map((x) => (x.parts || [x.key]).length)));
    // 右の余白は、線の札（「W 80.5%」など）のいちばん長い字が入る幅（版 3.51.0。線が増えて名前が 2 字・小数の % になると、48px では右端が切れた）
    const limTxt = ranks && !RK.each ? RK.lims.filter((v) => v < 100).map((v, i) => `${rankName(i)} ${+v}%`) : [];
    // 左の余白は、縦軸のいちばん上の字が入る幅（版 3.190.0: 34px 決め打ちで「54,198.7」の頭が切れ、作業時間は分のままだった）
    const max = Math.max(...items.map((x) => x.qty)) || 1, L = Math.max(34, Math.ceil(textW(qText(max), 11)) + 6);
    const R = Math.max(48, ...limTxt.map((t) => Math.ceil(textW(t, 11)) + 8)), T = cut ? 26 : 12, B = 10 + 12 * rows, iw = W - L - R, ih = H - T - B, n = items.length, bw = iw / n;
    const y = (v) => T + ih - (v / max) * ih, yc = (c) => T + ih - (c / 100) * ih;
    const g = [`<line class="oa-ax" x1="${L}" x2="${L + iw}" y1="${T + ih}" y2="${T + ih}"/>`];
    // 段の線（線はいくつでも。版 3.51.0）: 線はみな引き、字は近い線どうしを上下へ逃がして全部書く（版 3.190.0。前は 3 本以上だと、いちばん上の
    // 線の名が消えて 100% の線に見えた）。入らない数なら、前の字と離れる物だけ（ほかは線の title で見える）。品種ごとの段（each）は線が無い
    const lims = ranks && !RK.each ? RK.lims.filter((v) => v < 100) : [];
    const near = lims.length === 2 && yc(lims[0]) - yc(lims[1]) < 12;
    const ys = near ? [yc(lims[0]) + 11, yc(lims[1]) - 3] : spreadY(lims.map((v) => yc(v) + 4), 10, T + ih + 4);
    let lastY = Infinity;
    lims.forEach((v, i) => {
      const k = rankName(i), ty = ys[i];
      g.push(`<line class="oa-lim" x1="${L}" x2="${L + iw}" y1="${yc(v)}" y2="${yc(v)}"><title>${esc(`${k} の線 ${+v}%`)}</title></line>`);
      if (lastY - ty >= LIM_GAP) { g.push(`<text class="oa-liml" x="${L + iw + 4}" y="${ty}">${k} ${+v}%</text>`); lastY = ty; }
    });
    items.forEach((x, i) => {
      const r = ranks ? rs(x) : RANK.B, h = T + ih - y(x.qty);
      g.push(`<rect x="${L + i * bw + bw * 0.14}" y="${y(x.qty)}" width="${bw * 0.72}" height="${Math.max(0, h)}" fill="${r.c}" rx="1.5"><title>${esc(`${x.key || "（空欄）"}: ${ranks ? `${x.rank}・` : ""}構成比 ${x.share.toFixed(1)}%・累積 ${x.cum.toFixed(1)}%`)}</title></rect>`);
      const cx = L + i * bw + bw / 2, ps = rows > 1 ? (x.parts || [x.key]).slice(0, rows) : [x.key];
      if (bw >= 24) g.push(`<text class="oa-xl" x="${cx}" y="${T + ih + 13}" text-anchor="middle">${ps.map((v, k) => `${k ? `<tspan x="${cx}" dy="12">` : ""}${esc(fitW(v || "空", bw - 4, 11))}${k ? "</tspan>" : ""}`).join("")}</text>`);
    });
    const pts = items.map((x, i) => `${L + i * bw + bw / 2},${yc(x.cum)}`).join(" ");
    g.push(`<polyline class="oa-halo" points="${pts}"/><polyline class="oa-line" points="${pts}"/>`
      + items.map((x, i) => `<circle class="oa-dot" cx="${L + i * bw + bw / 2}" cy="${yc(x.cum)}" r="2.6"/>`).join(""));
    g.push(`<text class="oa-axl" x="${L - 4}" y="${T + 4}" text-anchor="end">${esc(qText(max))}</text><text class="oa-axl" x="${L - 4}" y="${T + ih + 4}" text-anchor="end">0</text>`);
    if (lastY - T > 16) g.push(`<text class="oa-axl" x="${L + iw + 4}" y="${T + 4}">100%</text>`);   // B の線の字と重なるなら出さない
    if (cut) g.push(`<text class="oa-axl oa-cut" x="${L}" y="11">上位 ${items.length} / 全 ${all} 品種</text>`);
    return `<svg class="oa-chart" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" role="img" aria-label="パレート図（品種の量の大きい順と累積構成比）">${g.join("")}</svg>`;
  }

  /** 見出しの題の横の札: 稼働のパネルは全体の稼働率と内訳（いちばん最初に見る数。2026-10-ops の 3 回目で決めた G。
      前は図のいちばん上の右の字で、題から離れていた）。dashboard.js が見出しを描くたびに呼ぶ */
  function badge(p, d) {
    if (p.visual === "lotgantt" && d && d.kind === "lotgantt") return (p.ops || {}).view === "steps" ? "" : lotBadge(d);
    if (p.visual !== "gantt" || !d || d.kind !== "gantt" || !d.total) return "";
    const t = d.total;
    // 区間の分からない作業があれば、全体の稼働率の札のすぐ横に琥珀の丸い札「区間なし n 本 設備」（パネルを開いた所で気付き、どの設備かまで分かる。
    // 行の札と同じ言葉・同じ形。版 3.47.0。2026-10-ops4 の 3 回目で決めた T）
    const nb = (d.equips || []).filter((e) => e.noEnd), n = nb.reduce((a, e) => a + e.noEnd, 0);
    const who = nb.slice(0, 2).map((e) => e.name).join("・") + (nb.length > 2 ? ` ほか ${nb.length - 2}` : "");
    const tip = `区間（作業開始〜作業終了）が分からないので棒にしていない作業: ${nb.map((e) => `${e.name} ${e.noEnd} 本（${Object.entries(e.why || {}).map(([k, x]) => `${k} ${x} 本`).join("・")}）`).join("、")}。稼働率にも入りません`;
    return `<span class="og-badge" title="全部の設備の稼働 ÷ 勤務時間（直の時間）"><span><span class="og-sx">全体の</span>稼働率</span>`
      + `<b>${pct(t.rate)}</b><small>稼働 ${hours(t.busyMin || 0)} ／ 勤務 ${hours(t.shiftMin || 0)}</small></span>`
      + (n ? `<span class="og-nbadge" data-noend="${n}" title="${esc(tip)}">区間なし ${n} 本<small>${esc(who)}</small></span>` : "");
  }

  /** ロットの流れの札: ロットの数と、仕上がったロットの平均のリードタイム・その中の工程の割合（作業中・終了の記録なしは別の札） */
  /** 注意の札（n が 0 なら出さない）。cls … 足す class、data … 数を持たせる data の名（評価関数が読む） */
  const num = (n) => (n || 0).toLocaleString("ja-JP");
  const nBadge = (n, { cls = "", data = "" }, tip, text) => (!n ? ""
    : `<span class="og-nbadge${cls ? ` ${cls}` : ""}"${data ? ` data-${data}="${n}"` : ""} title="${esc(tip)}">${text}</span>`);
  function lotBadge(d) {
    const tip = `この期間のロット ${d.count || 0} 本（作業中 ${d.running || 0}）。平均のリードタイムと工程の割合は、仕上がった ${d.done || 0} ロットで数えています`;
    const share = d.busyShare == null ? "" : `・工程 ${Math.round(d.busyShare * 100)}%`;
    return `<span class="og-badge" title="${esc(tip)}">ロット<b>${(d.count || 0).toLocaleString("ja-JP")}</b><small>平均 LT ${ltText(d.avgLead)}${share}</small></span>`
      + nBadge(d.noEnd, { data: "noend" }, `作業終了の記録が無い工程のあるロット ${d.noEnd} 本（${Object.entries(d.why || {}).map(([k, n]) => `${k} ${n}`).join("・")}）。`
        + "その工程は棒にできず、リードタイムも出せないことがあります", `<span><span class="og-sx">終了の</span>記録なし ${d.noEnd}<span class="og-sx"> ロット</span></span>`)
      + nBadge(d.split, { data: "lg-split" }, `${splitTip(d)}。該当 ${d.split} ロット`, `<span>⚠ <span class="og-sx">同じキーの</span>別ロット ${d.split}</span>`)
      + nBadge(d.noKey, { cls: "is-plain", data: "lg-nokey" }, `キーの列（${(d.keys || []).join("・")}）のどれかが空の作業 ${num(d.noKey)} 件は、ロットを見分けられないので数えず、描いていません`,
        `<span><span class="og-sx">キーが</span>空 ${num(d.noKey)}<span class="og-sx"> 作業</span></span>`);
  }

  // 横の範囲の札（パネルの添え書きの行）。描き直しても効くよう、頁に 1 回だけ付ける
  document.addEventListener("click", (e) => {
    const b = e.target.closest && e.target.closest("[data-ow-open],[data-ow-nudge],[data-ow-set],[data-ow-seth],[data-ow-setat]");
    const pEl = b && !b.closest(".ow-pop") && b.closest(".db-p");
    if (!pEl) return;
    if (b.dataset.owOpen) {
      const fix = b.dataset.owOpen === "fix";
      if (winPopEl && winPopEl.getAttribute("aria-label") === (fix ? "日時で決める範囲" : "いまを置く範囲")) winClose(); else winOpen(b, fix);
      return;
    }
    const next = winAct(b, winState(pEl));
    if (next !== undefined) winEmit(pEl, next);
  });
  window.DashOps = { onFill, gantt, abc, lotgantt, badge, RANK, rankStyle, rankName, winOn, winText, winBar, tightMeta, LT_NAME, ltBins, lgAutoWord };
})();
