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
  /** 塗った面の上の字: 白との差が 4.5 以上なら白、でなければ墨（段の色の字はどれもここで決める） */
  const onFill = (c) => (1.05 / (lum(c) + 0.05) >= 4.5 ? "#fff" : "#1b2733");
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
    const cats = [...new Set(eqs.flatMap((e) => (e.ops || []).map((o) => o[3]).filter(Boolean)))];
    const colorOf = new Map(cats.map((c, i) => [c, CATS[i % CATS.length]]));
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
    for (let t = first.getTime(); t <= x1; t += 3600000) {
      if (t < x0) continue;
      const h = new Date(t).getHours();
      if (h % stepH === 0) g.push(`<text class="og-tick" x="${X(t)}" y="${AX - 4}" text-anchor="middle">${h}</text>`);
    }
    // 日の区切り（版 3.48.0。利用者の要望 2026-10-21 の 3 回目の 4）: サーバーの作業日の区切り（現場歴なら 7:00〜翌 7:00・太陽暦なら 0 時〜）に
    // 境の線と日付の札を引く（前は現場歴でも暦の 0 時に引き、日付の札が作業日とずれた）。設備で区切りが違えば（勤務体系が違う）、その行だけ自分の区切り
    const dayKey = (e) => (e.days || []).map((x) => x[0]).join();
    const counts = new Map(); eqs.forEach((e) => { if ((e.days || []).length) counts.set(dayKey(e), (counts.get(dayKey(e)) || 0) + 1); });
    const mainKey = [...counts.entries()].sort((u, v) => v[1] - u[1])[0]?.[0] || "";
    const mainDays = (eqs.find((e) => dayKey(e) === mainKey) || {}).days || [];
    const basisWord = d.basis === "cal" ? "太陽暦" : "現場歴";
    mainDays.forEach((x, i) => {
      const a = Math.max(LW, X(ms(x[0]))), b = Math.min(LW + TW, X(ms(x[1])));
      if (i) g.push(`<line class="og-day" x1="${a}" x2="${a}" y1="${AX + 1}" y2="${AX + shown.length * rh}"/>`);      // 目盛りの字に掛けない
      const t = ms(`${x[2]} 12:00:00`), lbl = mainDays.length > 1 || i === 0 ? dayText(t) : "";
      if (lbl && b - a > textW(lbl, 12, 700) + 6) g.push(`<text class="og-dayl" x="${a + 3}" y="11">${lbl}<title>${esc(`${dayText(t)} の作業日（${basisWord}）: ${hm(ms(x[0]))}〜翌 ${hm(ms(x[1]))}`)}</title></text>`);
    });
    g.push(`<text class="og-tick og-unit" x="${LW - 6}" y="${AX - 4}" text-anchor="end">時</text>`);
    g.push(`<text class="og-head" x="${LW + TW + 10}" y="${AX - 4}">稼働率${RW >= 156 ? '<tspan class="og-headsub" dx="40">稼働/勤務 h</tspan>' : ""}<title>稼働率 ＝ 作業していた時間 ÷ 勤務時間（直の時間）</title></text>`);
    shown.forEach((e, i) => {
      const y = AX + i * rh, bh = Math.max(8, Math.round(rh * 0.62)), by = y + (rh - bh) / 2;
      g.push(`<g class="og-row${i % 2 ? " is-alt" : ""}" data-i="${i}"><rect class="og-off" x="${LW}" y="${y + 1}" width="${TW}" height="${rh - 2}"/>`);
      (e.windows || []).forEach((w, k) => {
        const a = X(ms(w[0])), b = X(ms(w[1]));
        g.push(`<rect class="og-on" x="${a}" y="${y + 1}" width="${Math.max(0, b - a)}" height="${rh - 2}"><title>${esc(`${w[2]}（${w[3].slice(5).replace("-", "/")}）${hm(ms(w[0]))}〜${hm(ms(w[1]))}`)}</title></rect>`);
        if (k) g.push(`<line class="og-sep" x1="${a}" x2="${a}" y1="${y + 1}" y2="${y + rh - 1}"/>`);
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
        if (cutL) g.push(`<path class="og-cut" d="M${a + 5} ${by + 2}L${a + 1.5} ${by + bh / 2}L${a + 5} ${by + bh - 2}"/>`);   // ‹ 前から続く
        if (cutR || run) g.push(`<path class="og-cut" d="M${b - 5} ${by + 2}L${b - 1.5} ${by + bh / 2}L${b - 5} ${by + bh - 2}"/>`);   // › 後ろへ続く
        const room = Math.min(b, starts.find((sx) => sx > a + 0.5) ?? Infinity) - a;
        if (o[2] && rh >= 18 && room > textW(o[2], 11) + 8 + (cutL ? 6 : 0)) g.push(`<text class="og-bl${run ? " is-run" : ""}" x="${a + 4 + (cutL ? 6 : 0)}" y="${by + bh / 2 + 3.6}">${esc(o[2])}</text>`);
      });
      // 棒の無い行は、そのわけを行の中に出す（前は空の行で、出ないのか作業が無いのか分からなかった。版 3.47.0）
      const why = Object.entries(e.why || {}).map(([k, n]) => `${k} ${n} 本`).join("・");
      const msg = e.error ? `読めません: ${e.error}` : !(e.ops || []).length ? (e.noEnd ? `作業 ${e.count} 本の区間が分かりません（${why}）` : "この期間の作業はありません") : "";
      if (msg && rh >= 14) g.push(`<text class="og-msg${e.error || e.noEnd ? " is-warn" : ""}" x="${LW + 8}" y="${y + rh / 2 + 4}">${esc(fitW(msg, TW - 16, 12, e.error || e.noEnd ? 700 : 400))}<title>${esc(msg)}</title></text>`);
      else if (e.noEnd && rh >= 14) {     // 棒はあるが、区間の分からない作業がある: 行の右の端に琥珀の丸い札「区間なし n・わけ」（入らなければ「区間なし n」）
        const tip = `${e.name}: 作業 ${e.count} 本のうち ${e.noEnd} 本は区間が分からないので棒にしていません（${why}）。稼働率にも入りません`;
        let t = `区間なし ${e.noEnd}・${whyShort(e.why)}`;
        if (textW(t, 11, 700) + 20 > Math.min(TW * 0.4, 260)) t = `区間なし ${e.noEnd}`;
        const tw = textW(t, 11, 700), ph = Math.min(rh - 4, 18), px = LW + TW - 6 - tw - 16, py = y + (rh - ph) / 2;
        g.push(`<g class="og-nb"><rect class="og-nbr" x="${px}" y="${py}" width="${tw + 16}" height="${ph}" rx="${ph / 2}"/><text class="og-nend" x="${px + 8}" y="${py + ph / 2 + 4}">${esc(t)}</text><title>${esc(tip)}</title></g>`);
      }
      g.push(`<text class="og-name${e.error ? " is-err" : ""}" x="${LW - 8}" y="${y + rh / 2 + 4}" text-anchor="end">${esc(fitW(e.name, LW - 10, 12.5, 700))}<title>${esc(e.error ? `${e.name}: ${e.error}` : `${e.name}　勤務体系: ${e.pattern || "なし（稼働率を出せません）"}`)}</title></text>`);
      // 稼働率: 数（太字）と細い棒（勤務時間に対する割合）。広いときは稼働／勤務の時間も
      const rx = LW + TW + 10, rate = e.rate, bw = RW >= 156 ? RW - 42 - 66 - 10 : RW >= 92 ? RW - 42 - 10 : 0;
      const tipR = e.error ? `${e.name}: 読めないので稼働率を出せません` : e.rate == null ? `${e.name}: 勤務体系が無いので稼働率を出せません（マスタ管理の「勤務体系」）` : `${e.name}: 稼働 ${hours(e.busyMin)} ／ 勤務 ${hours(e.shiftMin)}${e.outsideMin ? `（勤務時間の外の稼働 ${hours(e.outsideMin)}）` : ""}`;
      g.push(`<text class="og-rate" x="${rx}" y="${y + rh / 2 + 4.5}">${pct(rate)}<title>${esc(tipR)}</title></text>`);
      if (bw > 14 && rate != null) {
        const bx = rx + 42;
        g.push(`<rect class="og-rtrack" x="${bx}" y="${y + rh / 2 - 3}" width="${bw}" height="6" rx="3"/><rect class="og-rfill" x="${bx}" y="${y + rh / 2 - 3}" width="${Math.min(1, rate) * bw}" height="6" rx="3"/>`);
        if (RW >= 156) g.push(`<text class="og-rsub" x="${bx + bw + 6}" y="${y + rh / 2 + 4}">${(e.busyMin / 60).toFixed(1)}/${(e.shiftMin / 60).toFixed(0)}<title>${esc(tipR)}</title></text>`);
      }
      g.push("</g>");
    });
    // いま（期間が今日を含むとき）
    const now = ms(d.now || "");
    if (now > x0 && now < x1) g.push(`<line class="og-now" x1="${X(now)}" x2="${X(now)}" y1="${AX - 2}" y2="${AX + shown.length * rh}"/><text class="og-nowl" x="${X(now) + 3}" y="${AX - 16}">いま</text>`);
    const leg = legend ? `<span class="og-leg">${cats.slice(0, 8).map((c) => `<span><i style="background:${colorOf.get(c)}"></i>${esc(c)}</span>`).join("")}${cats.length > 8 ? `<span>ほか ${cats.length - 8}</span>` : ""}</span>` : "";
    box.innerHTML = `<div class="og-wrap"><svg class="og-svg" viewBox="0 0 ${W} ${AX + shown.length * rh + 2}" width="${W}" height="${AX + shown.length * rh + 2}" role="img" aria-label="設備の稼働のガントチャート">`
      + `<defs><pattern id="ogHatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)"><rect width="6" height="6" fill="#f3f4f5"/><line x1="0" y1="0" x2="0" y2="6" stroke="#dde1e4" stroke-width="2"/></pattern>`
      + `${RUN_PAT}</defs>`
      + g.join("") + "</svg>"
      + `<div class="og-foot"><span class="og-key"><span><i class="og-k-on"></i>勤務時間</span><span><i class="og-k-off"></i>勤務の外</span>${legend ? "" : `<span><i style="background:${WORK}"></i>作業</span>`}`
      + `${eqs.some((e) => (e.ops || []).some((o) => o[5] === "r")) ? '<span title="作業終了がまだ無い、いちばん新しい作業（いままでの区間）"><i class="og-k-run"></i>作業中</span>' : ""}</span>${leg}</div></div>`;
    const more = eqs.length - shown.length;
    return more > 0 ? `ほか ${more} 台（パネルを高くすると出ます）` : "";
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
  // 設備ごとに 1 本（版 3.159.0。利用者の要望 2026-12-14）でまとめた棒の印は「m|設備|始め|終わり」（ミリ秒）。押すと、その設備でその時間帯に
  // 入った全ロット（答えの全ロットから。作業開始が始め〜終わりの前。始めと同じ作業開始なら終了の記録が無くても）を選ぶ
  const MERGE_AT = /^([ms])\|(-?\d+)\|(-?\d+)\|(-?\d+)$/;
  // m: 時間の重なる組（作業開始が組の始め〜終わりの前）・s: 区切った時間帯（その時間帯の全部に掛かっていた工程。終了の記録が無い工程は入らない）
  const inMerged = (m, d) => (s) => {
    const t0 = ms(s[0]), a = +m[3], b = +m[4], e = s[1] ? ms(s[1]) : s[5] === "r" ? ms((d && d.now) || "") : null;
    if (String(s[2]) !== m[2]) return false;
    return m[1] === "s" ? e != null && t0 <= a && e >= b : t0 >= a && (t0 < b || t0 === a);
  };
  const batchOf = (d, at) => {
    const m = MERGE_AT.exec(at), hit = m ? inMerged(m, d) : (s) => batchKey(s) === at;
    return ((d && d.lots) || []).filter((l) => l.steps.some(hit)).map((l) => l.key);
  };
  // 案を撮る間だけの口（採点 2026-12-lotmerge。決めた後に外す）
  const lgVar = () => window.__lgVariant || {};
  // 設備ごとに 1 本を、パネルの下の段の札で替えた形（パネルの id → [する・しない, 組みの印 zsig]。この画面のあいだだけ。組みを替えたら組みの既定 ops.merge に戻す）
  const lgMergeOn = new Map();
  // 案 exp（採点 2026-12-lotmerge の 3 回目・利用者のお手本）: 設備ごとに広げる・まとめるの選び（パネルの id → { sig: 組みの印, all: 全部の選び〈null は既定〉, lanes: レーン → 広げる }）
  const lgExp = new Map();
  const lgExpOf = (p) => { let st = lgExp.get(p.id); if (!st || st.sig !== zsig(p)) { st = { sig: zsig(p), all: null, lanes: new Map() }; lgExp.set(p.id, st); } return st; };
  /** 同じ設備で時間の重なる工程の組（設備ごとに作業開始の順に並べ、組の終わりより前に始まる工程を足す。終了の記録が無い工程は作業開始の点で、
      同じ作業開始なら組に入る）。tol（ミリ秒）があれば、作業開始と作業終了がどちらも tol 以内の工程だけを組にする（ほぼ同じ時刻の作業）。
      工程の印（ロットの順:工程の順）→ 組 { eq, t0, t1, n, open（どれも終了の記録が無い）, colors, spans } */
  function lgGroups(S, lots, tol) {
    const by = new Map(), of = new Map();
    lots.forEach((l, li) => l.steps.forEach((s, k) => {
      const t0 = ms(s[0]), e = S.endOf(s);
      if (!by.has(s[2])) by.set(s[2], []);
      by.get(s[2]).push({ id: `${li}:${k}`, t0, t1: e ?? t0, open: e == null, color: S.lotColor(l) });
    }));
    by.forEach((q, eq) => {
      q.sort((x, y) => x.t0 - y.t0 || y.t1 - x.t1);
      let c = null;
      q.forEach((x) => {
        const join = c && (tol ? Math.abs(x.t0 - c.t0) <= tol && Math.abs(x.t1 - c.t1) <= tol && x.open === c.open : x.t0 < c.t1 || x.t0 === c.t0);
        if (!join) c = { eq, t0: x.t0, t1: x.t1, n: 0, open: true, colors: new Set(), spans: [] };
        c.t1 = Math.max(c.t1, x.t1); c.n++; c.open = c.open && x.open; c.colors.add(x.color); c.spans.push([x.t0, x.t1]);
        of.set(x.id, c);
      });
    });
    return of;
  }
  /** 区切った時間帯（案 seg・segh）: 帯ごとに、工程（作業開始と作業終了のある物）の始め・終わりで時間を区切り、掛かっている工程の組が同じ所を
      つないだ時間帯。{ bk, eq, t0, t1, n, colors } の並び（掛かる工程が無い所は無い） */
  function lgSegs(S, lots) {
    const by = new Map(), out = [];
    lots.forEach((l) => l.steps.forEach((s) => {
      const e = S.endOf(s);
      if (e == null) return;
      const bk = S.bandOf(s[2]);
      if (!by.has(bk)) by.set(bk, []);
      by.get(bk).push({ eq: s[2], t0: ms(s[0]), t1: e, color: S.lotColor(l), id: l.key });
    }));
    by.forEach((q, bk) => {
      const ev = [...new Set(q.flatMap((x) => [x.t0, x.t1]))].sort((x, y) => x - y);
      let cur = null;
      ev.slice(0, -1).forEach((t, i) => {
        const on = q.filter((x) => x.t0 <= t && x.t1 >= ev[i + 1] && x.t1 > x.t0), sig = on.map((x) => x.id).sort().join("\n");
        if (!on.length) { cur = null; return; }
        if (cur && cur.sig === sig && cur.t1 === t) { cur.t1 = ev[i + 1]; return; }
        cur = { bk, eq: on[0].eq, t0: t, t1: ev[i + 1], n: new Set(on.map((x) => x.id)).size, colors: new Set(on.map((x) => x.color)), sig };
        out.push(cur);
      });
    });
    return out;
  }
  const LG_NEAR = 30 * 60000, LG_MIX = "#4f5d6b";   // ほぼ同じ時刻（案 E）の幅・色の混ざった組の棒の色（墨）
  /** まとめた棒の塗り（u.fill）: ロットの色が 1 つならその色・混ざれば墨（工程ごとの色分けはレーンの色）。案の draw が shade（同時のロットの数の濃淡）・
      ticks（ロットごとの作業開始の刻み）なら、棒の横の向きのグラデーション（defs に足す） */
  function lgFill(S, u, id, defs) {
    const c = u.c, base = S.stepMode ? S.stepColor.get(u.eq) || WORK : c.colors.size === 1 ? [...c.colors][0] : LG_MIX, draw = lgVar().draw || "";
    u.fill = base;
    if (c.open || !(draw === "shade" || draw === "ticks") || u.b - u.a < 4) return;
    const off = (t) => Math.min(1, Math.max(0, (S.X(t) - u.a) / (u.b - u.a))), st = [];
    const stop = (o, col, op) => st.push(`<stop offset="${o.toFixed(4)}" stop-color="${col}" stop-opacity="${op}"/>`);
    if (draw === "shade") {
      const ev = [...new Set(c.spans.flatMap((x) => x))].sort((x, y) => x - y);
      const segs = ev.slice(0, -1).map((t, i) => [t, ev[i + 1], c.spans.filter(([a, b]) => a <= t && t < b).length]), max = Math.max(1, ...segs.map((x) => x[2]));
      // 濃さは白と混ぜた色で（棒は組のロットの数だけ同じ所に重ねて描くので、透かしでは重なって潰れる）
      const rgb = [1, 3, 5].map((i) => parseInt(base.slice(i, i + 2), 16));
      segs.forEach(([a, b, n]) => { const col = mix(rgb, [255, 255, 255], 0.72 * (1 - n / max)); stop(off(a), col, 1); stop(off(b), col, 1); });
    } else {
      const w = 1.2 / (u.b - u.a);
      stop(0, base, 1);
      [...new Set(c.spans.map((x) => x[0]))].filter((t) => t > c.t0).sort((x, y) => x - y).forEach((t) => {
        const o = off(t), lo = Math.max(0, o - w), hi = Math.min(1, o + w);
        stop(lo, base, 1); stop(lo, "#fff", 0.95); stop(hi, "#fff", 0.95); stop(hi, base, 1);
      });
      stop(1, base, 1);
    }
    defs.push(`<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="${u.a}" x2="${u.b}" y1="0" y2="0">${st.join("")}</linearGradient>`);
    u.fill = `url(#${id})`;
  }
  const LG_TH = [5, 18], LG_LP = [2, 10], LG_LANE = 12, BAND_MIN = 13, LG_LP_MAX = 40, LG_TH_M = 24, LG_LP_MAX_M = 96;   // 段の高さ・レーンの上下の間・レーンの最小（工程名の字が入る）

  // 最初のキー（鋳造など）ごとの色は、隣の値を分けるだけの 2 色の互い違い（版 3.154.0。レビューの指摘 9。採点 2026-12-lotux の K）。前の 8 色の繰り返しは
  // 遠い鋳造が同じ色になり、色で鋳造を見分けられるように見えて取り違えた。値の見分けは軸の下の鋳造の字と、選んだときの札の字で。
  // 青と茶は P 型・D 型（Machado 2009 の重さ 1.0）でも CIEDE2000 で 43 以上離れ、白い字（×n）が 5.4 以上で読める
  const ALT2 = ["#1d5f8f", "#9a5a0f"];
  // 拡大した横の範囲（パネルの id → [始め, 終わり]。時刻の軸は時刻・経過時間の軸は経過のミリ秒。この画面のあいだだけ。版 3.154.0。レビューの指摘 7）
  // 組み（選び・期間・条件）を替えたら元の範囲に戻す（印 zsig が合うときだけ使う）
  const lgZoom = new Map(), zsig = (p) => JSON.stringify([p.ops || {}, p.period || null, p.filters || null, p.source || ""]);
  /** 色・出すロット・横の尺度・レーン（工程）など、描く物の元 */
  function lgScene(p, d, W) {
    const eqs = d.equips || [], o = p.ops || {}, keys = d.keys && d.keys.length ? d.keys : ["ロット"];
    // 描くロットの上限（幅しだい）。選んだロットは上限の外でも描く（探したロット・ほかのパネルで押したロット）
    const all = d.lots || [], cap = Math.max(8, Math.min(120, Math.floor(W / 14))), extra = all.slice(cap).filter((l) => isPicked(l.key));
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
      const es = members(lane).map((i) => eqs[i] || {}), n = es.reduce((a, e) => a + (e.lots || 0), 0);
      const w = (k) => (es.some((e) => e[k] != null) && n ? es.reduce((a, e) => a + (e[k] || 0) * (e.lots || 0), 0) / n : es.length === 1 ? es[0][k] : null);
      return { avg: w("avg"), wait: w("wait"), lots: n };
    };
    const multi = new Set(lanes.filter((lane) => members(lane).length > 1));
    // ロットの色: 既定はキーが 2 つ以上なら最初のキーごと（鋳造など）・1 つならロットごと。ほかにロットごと・工程ごと（棒は工程の色）・列の値ごと
    const mode = o.color === "@step" ? "step" : o.color === "@lot" ? "lot" : o.color ? "col" : "group";
    const byCol = mode === "col", stepMode = mode === "step", byKey = mode === "group" && keys.length > 1;
    const head = (l) => (l.parts || [l.key])[0];
    const groupOf = (l) => (byCol ? (l.steps.find((s) => s[4]) || [])[4] || "" : byKey ? head(l) : l.key);
    // 色は値の順（数の所は数として）で決める。パネルの並び（始まった順・LT の長い順）で替えると、同じロットがパネルごとに違う色になる
    const groups = [...new Set((d.lots || []).map(groupOf))].sort((a, b) => String(a).localeCompare(String(b), "ja", { numeric: true }));
    const pal = byKey ? ALT2 : CATS, gColor = new Map(groups.map((g, i) => [g, pal[i % pal.length]]));
    let x0 = Infinity, x1 = -Infinity;
    lots.forEach((l) => {
      const b = elapsed ? ms(l.start) : 0;
      l.steps.forEach((s) => { x0 = Math.min(x0, ms(s[0]) - b); x1 = Math.max(x1, (endOf(s) ?? ms(s[0])) - b); });
    });
    if (elapsed) x0 = 0;
    const span0 = Math.max(3600000, x1 - x0); x1 += span0 * 0.02; if (!elapsed) x0 -= span0 * 0.02;
    const full = [x0, x1], z0 = lgZoom.get(p.id), z = z0 && z0[2] === elapsed && z0[3] === zsig(p) ? z0 : null;
    if (z) [x0, x1] = z;
    const heads = keys.length > 1 && !elapsed, OV = z ? 8 : 0, AX = 32 + OV + (heads ? 26 : 0);
    // 左の幅: レーンの名前（工程のレーンは、その右に設備ごとの帯の設備名も）が入る幅
    // 案 exp: 名前の前の ▸ と後ろの ×n の分（▸ 11px・×n の字と間）
    const expW = !elapsed && lgVar().mode === "exp" ? 11 + textW("×00", 11, 700) + 6 : 0;
    const sub = (i) => (members(i).length < 2 ? 0 : textW(laneName(i), 12.5, 700) + expW + 10 + Math.max(...members(i).map((e) => textW(eqName(e), 11, 600))));
    const LW = Math.max(56, Math.min(W * 0.16, Math.max(...lanes.map((i) => Math.max(textW(laneName(i), 12.5, 700) + expW, sub(i)))) + 24)), RW = W >= 620 ? 128 : 0;
    const TW = Math.max(80, W - LW - RW - 10), XR = LW + TW, X = (t) => LW + ((t - x0) / (x1 - x0)) * TW;
    const lotColor = (l) => gColor.get(groupOf(l)) || WORK;
    // 設備ごとに 1 本（時刻の軸だけ。経過時間の軸はロットごとに 0 がずれるので、同じ時刻にならない）: 下の段の札で替えた形 → 組みの既定（ops.merge）
    const v = lgVar(), mo = lgMergeOn.get(p.id), mergeSet = mo && mo[1] === zsig(p) ? mo[0] : o.merge === "eq" || !!v.force;
    const merge = !elapsed && mergeSet ? v.mode || "union" : "";
    return { p, d, W, o, eqs, keys, lots, elapsed, now, endOf, merge, mergeSet, eqName, order, lanes, laneOf, laneName, laneStat, stepColor, byCol, stepMode, byKey, head, groups, gColor,
      x0, x1, full, zoomed: !!z, heads, OV, AX, TY: 26 + OV, FOOT: 30, LW, RW, TW, XR, X, lotColor, multi, members,
      laneSub: (lane) => (multi.has(lane) ? [`設備: ${members(lane).map(eqName).join("・")}`] : []),
      // 工程のレーン（設備が 2 つ以上）は、中を設備ごとの帯に分ける（組の鍵は「レーン:設備」。採点 2026-12-lotux の K。棒が細くても、どの帯かで設備が分かる）
      bandOf: (i) => (multi.has(laneOf(i)) ? `${laneOf(i)}:${i}` : laneOf(i)),
      beadColor: (l, s) => (stepMode ? stepColor.get(laneOf(s[2])) || WORK : lotColor(l)),
      labelOf: (l) => (o.label ? (l.steps[0] || [])[3] || "" : (l.parts || [l.key]).slice(-1)[0]) };
  }

  /** 棒の単位と段と高さ。時刻の軸では同じ設備・同じ作業開始と作業終了の工程（1 回の作業に入ったロット）を 1 本にする（経過時間の軸では 1 ロットの 1 工程が 1 本）。
      単位を作業開始の順に、前の棒と 3px 以上離れる段へ入れる。段（5〜18px）・レーンの上下の間（2〜10px）で、パネルに入る大きい方を探す。
      段 5px・間 2px でも入らないときは、段の多いレーンから段の数を抑え、抑えた段は
      折り返して重ねる（パネルの外へ出さない。下の段に知らせる） */
  function lgLayout(S, lots, avail) {
    // 段の組（band）: ふつうはレーンが 1 つの組。工程のレーンを設備ごとの組に分ける形（S.bandOf）では、レーンの中を設備ごとの帯に分けて積む
    // 設備ごとに 1 本（S.merge）: 同じ設備で時間の重なる工程の組を 1 本の棒（単位）にし、どの帯も 1 段にする。ロットの糸は、そのロットの作業開始・
    // 作業終了の所（own）につなぐ（まとめた棒の端につなぐと、ロットの待ちの長さが変わって見える）
    const units = new Map(), unitOf = new Map(), own = new Map(), tracks = new Map(), defs = [];
    const grp = S.merge === "union" ? lgGroups(S, lots, 0) : S.merge === "near" ? lgGroups(S, lots, LG_NEAR) : null;
    // 案 stripe: 時間の重なる組を外枠（frames）にし、棒は 1 回の作業ごとに枠の中の細い筋に（段の数は帯ごとに 4 まで）
    const frames = S.merge === "stripe" ? lgGroups(S, lots, 0) : null;
    lots.forEach((l, li) => l.steps.forEach((s, k) => {
      const id = `${li}:${k}`, base = S.elapsed ? ms(l.start) : 0, a = S.X(ms(s[0]) - base), e = S.endOf(s), b = e == null ? a + 7 : S.X(e - base);
      const c = grp && grp.get(id), merged = c && c.n > 1;
      const uk = merged ? c : !S.elapsed ? batchKey(s) : id;
      own.set(id, [a, Math.max(a + 3, b)]);
      if (!units.has(uk)) {
        const ua = merged ? S.X(c.t0) : a, ub = merged ? (c.open ? ua + 7 : S.X(c.t1)) : b;
        units.set(uk, { eq: S.laneOf(s[2]), bk: S.bandOf(s[2]), a: ua, b: Math.max(ua + 3, ub), n: 0, track: 0, room: Infinity, next: S.XR, out: ub < S.LW || ua > S.XR,
          c: merged ? c : null });
      }
      units.get(uk).n++; unitOf.set(id, units.get(uk));
    }));
    [...units.values()].filter((u) => u.c).forEach((u, i) => lgFill(S, u, `lgm-${String(S.p.id).replace(/[^\w-]/g, "_")}-${i}`, defs));
    const last = new Map();
    // 段に入れるのは、横の範囲（拡大した範囲）に見える棒だけ（見えない棒で段を増やさない）
    [...units.values()].filter((u) => !u.out).sort((u, v) => u.a - v.a).forEach((u) => {
      if (!tracks.has(u.bk)) tracks.set(u.bk, []);
      const ts = tracks.get(u.bk);
      const one = S.merge && !(S.merge === "cascade" || S.merge === "stripe" || S.merge === "exp");
      let t = one ? 0 : ts.findIndex((end) => u.a >= end + 3);
      if (t < 0 || !ts.length) { t = ts.length; ts.push(-Infinity); }
      const prev = last.get(`${u.bk}:${t}`);
      if (prev) prev.next = u.a;
      u.room = u.a - ts[t]; ts[t] = Math.max(ts[t], u.b); u.track = t; last.set(`${u.bk}:${t}`, u);
    });
    // 案 exp: 帯ごとの段の数（広げたときの段 ＝ 同時に重なっていた作業の数）を覚え、まとめた帯は 1 段に（後に始まった作業を上に重ねる）
    const nT = new Map([...tracks].map(([k, ts]) => [k, ts.length])), folded = new Set();
    if (S.merge === "exp") {
      const st = lgExpOf(S.p), v = lgVar();
      const isFolded = (k, lane) => { const x = st.lanes.get(lane); if (x != null) return !x; if (st.all != null) return !st.all; return !(v.auto && nT.get(k) <= v.auto); };
      tracks.forEach((ts, k) => { const u0 = [...units.values()].find((u) => u.bk === k); if (u0 && ts.length > 1 && isFolded(k, u0.eq)) folded.add(k); });
      const byBand = new Map();
      units.forEach((u) => { if (!folded.has(u.bk) || u.out) return; u.sub = u.track; u.track = 0; u.fold = true; if (!byBand.has(u.bk)) byBand.set(u.bk, []); byBand.get(u.bk).push(u); });
      // 見えている所（u.vis）: 自分の始め〜終わりから、後に始まった作業の所を除いた区間（後に始まった作業が上）
      byBand.forEach((us) => {
        us.sort((x, y) => x.a - y.a);
        us.forEach((u, i) => {
          const nx = us[i + 1]; u.next = nx ? nx.a : S.XR; u.room = i ? u.a - Math.max(...us.slice(0, i).map((w) => w.b)) : u.room;
          let vis = [[u.a, u.b]];
          us.slice(i + 1).forEach((w) => { vis = vis.flatMap(([x0, x1]) => (w.b <= x0 || w.a >= x1 ? [[x0, x1]] : [[x0, w.a], [w.b, x1]].filter(([p, q]) => q - p > 0.5))); });
          u.vis = vis; u.visW = vis.reduce((a2, [p, q]) => a2 + q - p, 0);
        });
      });
      folded.forEach((k) => { tracks.get(k).length = 1; });
    }
    // 案 cascade・stripe: 段は覚えたまま（sub）、帯は 1 段に（cascade は段ごとに少し下へずらして重ねる・stripe は枠の中の細い筋）
    const subN = new Map();
    if (S.merge === "cascade" || S.merge === "stripe") {
      units.forEach((u) => { u.sub = u.track; u.track = 0; u.next = S.XR; if (u.sub) u.room = 0; });
      tracks.forEach((ts, k) => { subN.set(k, Math.min(S.merge === "stripe" ? 4 : 3, ts.length)); ts.length = 1; });
    }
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
    // 設備ごとに 1 本（どのレーンも 1 段）は段がとても少ないので、棒を高く（×n の字が棒の中に入る）・レーンの間を広く取って図の高さに合わせる
    const TH1 = S.merge ? LG_TH_M : LG_TH[1], LPM = S.merge ? LG_LP_MAX_M : LG_LP_MAX;
    let th = LG_TH[0], LP = LG_LP[0];
    for (let lp = LG_LP[1]; lp >= LG_LP[0] && th === LG_TH[0] && LP === LG_LP[0]; lp -= 2) {
      const t = Math.min(TH1, Math.floor((avail - ns.length * lp) / ns.reduce((a, n) => a + n, 0)));
      if (t >= (lp > LG_LP[0] ? 8 : LG_TH[0]) && total(ns, t, lp) <= avail) { th = t; LP = lp; }
    }
    while (th < TH1 && total(ns, th + 1, LP) <= avail) th++;   // 12px に満たないレーンの余りの分も段を高くする
    // 段が最も高くなっても余るとき（拡大して段が減ったなど）は、レーンの上下の間を広げて図の高さに合わせる（下に大きな空きを残さない。作った後の採点）
    while (LP < LPM && total(ns, th, LP + 2) <= avail) LP += 2;
    avail = avail0;
    const bandH = (i, k) => (bandsOf.get(i).length > 1 ? Math.max(BAND_MIN, capOf.get(k) * th) : capOf.get(k) * th);
    const inner = (i) => bandsOf.get(i).reduce((a, k) => a + bandH(i, k), 0), bandTop = new Map();
    const laneY = new Map(); let y = S.AX;
    S.lanes.forEach((i) => {
      const h = Math.max(LG_LANE, inner(i) + LP); laneY.set(i, [y, h]);
      let by = y + (h - inner(i)) / 2; bandsOf.get(i).forEach((k) => { bandTop.set(k, by); by += bandH(i, k); });
      y += h;
    });
    const yOf = (u) => { const k = u.bk, i = u.eq; return bandTop.get(k) + (bandH(i, k) - capOf.get(k) * th) / 2 + u.track * th + th / 2; };
    // 組の帯（設備ごとに分けた工程のレーンだけ）: [設備の番号, 上の y, 高さ]
    const bands = new Map(split.map((i) => [i, bandsOf.get(i).map((k) => [+String(k).split(":")[1], bandTop.get(k), bandH(i, k)])]));
    // 棒の縦の置き場（cascade・stripe は帯の中の段で替える）: [上からのずれ, 高さ]
    const bh = Math.max(4, th - 3);
    const vOf = (u) => {
      const k = subN.get(u.bk) || 1;
      if (S.merge === "cascade" && k > 1) { const o = Math.max(2, Math.round(bh * 0.16)), h = bh - o * (k - 1); return [Math.min(u.sub, k - 1) * o, h]; }
      if (S.merge === "stripe" && k > 1 && u.inFrame) { const h = bh / k; return [(u.sub % k) * h, Math.max(1.5, h - 0.8)]; }
      return [0, bh];
    };
    const segs = S.merge === "seg" || S.merge === "segh" ? lgSegs(S, lots) : [];
    const fr = frames ? [...new Set(frames.values())].filter((c) => c.n > 1) : [];
    if (frames) lots.forEach((l, li) => l.steps.forEach((s, k) => { const c = frames.get(`${li}:${k}`), u = unitOf.get(`${li}:${k}`); if (u && c && c.n > 1) u.inFrame = true; }));
    return { lots, units, unitOf, own, defs, dense, th, bh, vOf, segs, frames: fr, nT, folded, laneY, bands, bottom: y, yOf, tight: Math.min(...[...laneY.values()].map((v) => v[1])) < 16,
      index: new Map(lots.map((l, i) => [l.key, i])) };
  }

  /** 段に入り切らないときは、重ねて描かず、出す順の前から入る数のロットだけ描く（何本を描いたかは下に書く）。選んだロットは入らなくても
      後ろの分と替えて描く（ほかのパネルで押したロットも浮かせる）。1 本も入らないときだけ、段の数を抑えて重ねる（lgLayout の dense） */
  function lgFit(S, avail) {
    const L = lgLayout(S, S.lots, avail);
    if (!L.dense) return L;
    const picks = S.lots.filter((l) => isPicked(l.key)).length;
    const take = (m) => { let room = Math.max(0, m - picks); return S.lots.filter((l) => isPicked(l.key) || room-- > 0); };
    let lo = 0, hi = S.lots.length - 1;
    while (lo < hi) { const m = Math.ceil((lo + hi) / 2); if (lgLayout(S, take(m), avail).dense) hi = m - 1; else lo = m; }
    return lo ? lgLayout(S, take(lo), avail) : L;
  }

  /** 案 exp のレーンの名前: 段が 2 つ以上ある（同時に重なる作業がある）レーンは「▸ 名前 ×n」（n ＝ 広げたときの段の数）。押すと、そのレーンを広げる・まとめる */
  function lgExpName(S, L, i, n, nm, cy) {
    const ks = [...new Set(S.members(i).map(S.bandOf))], k = Math.max(1, ...ks.map((b) => L.nT.get(b) || 1)), fold = ks.some((b) => L.folded.has(b));
    const fs = L.tight ? 11 : 12.5;
    if (k < 2) return `<text class="og-name${L.tight ? " is-tight" : ""}" x="16" y="${cy + 4}" data-lg-tip="lane" data-lg-n="${n}">${esc(fitW(nm, S.LW - 22, fs, 700))}</text>`;
    const xw = textW(`×${k}`, 11, 700) + 4, name = fitW(nm, S.LW - 31 - xw, fs, 700);
    return `<g class="lg-exp" role="button" tabindex="0" aria-expanded="${!fold}" data-lg-exp="${i}" data-lg-tip="exp" data-lg-n="${n}">`
      + `<rect class="lg-expr" x="2" y="${cy - 10}" width="${S.LW - 6}" height="20" rx="4"/>`
      + `<text class="lg-expa" x="14" y="${cy + 4}">${fold ? "▸" : "▾"}</text>`
      + `<text class="og-name${L.tight ? " is-tight" : ""}" x="25" y="${cy + 4}">${esc(name)}<tspan class="lg-expx" dx="4">×${k}</tspan></text></g>`;
  }
  /** レーンの地・工程名・右の平均 */
  function lgLanes(S, L) {
    const g = [];
    S.lanes.forEach((i, n) => {
      const [ly, lh] = L.laneY.get(i), e = S.laneStat(i), nm = S.laneName(i), cy = ly + lh / 2;
      g.push(`<rect class="lg-lane${n % 2 ? " is-alt" : ""}" x="0" y="${ly}" width="${S.W}" height="${lh}"/>`
        + `<rect class="lg-mark" x="6" y="${cy - 6}" width="5" height="12" rx="1.5"${S.stepMode ? ` style="fill:${S.stepColor.get(i)}"` : ""}/>`
        + (S.merge === "exp" ? lgExpName(S, L, i, n, nm, cy)
          : `<text class="og-name${L.tight ? " is-tight" : ""}" x="16" y="${cy + 4}" data-lg-tip="lane" data-lg-n="${n}">${esc(fitW(nm, S.LW - 22, L.tight ? 11 : 12.5, 700))}</text>`));
      // 工程のレーンの中の設備ごとの帯: 左の欄の右寄せに設備名（帯の真ん中）と帯の高さの細い縦の線（工程名と設備名を 1 つの名前に読ませない）、帯の間に点線
      (L.bands.get(i) || []).forEach(([e, by, bh], k) => {
        if (k) g.push(`<line class="lg-bandl" x1="${S.LW - 4}" x2="${S.XR}" y1="${by}" y2="${by}"/>`);
        g.push(`<line class="lg-bandk" x1="${S.LW - 3}" x2="${S.LW - 3}" y1="${by + 1.5}" y2="${by + bh - 1.5}"/>`);
        g.push(`<text class="lg-bandn" x="${S.LW - 7}" y="${by + bh / 2 + 4}" text-anchor="end">${esc(S.eqName(e))}</text>`);
      });
      if (S.RW) {
        g.push(`<text class="lg-avg" x="${S.XR + 12}" y="${cy + 4}" data-lg-tip="avg" data-lg-n="${n}">${ltText(e.avg)}`
          + `<tspan class="lg-avgw" dx="8">${n ? `待ち ${ltText(e.wait)}` : ""}</tspan></text>`);
      }
    });
    if (S.RW) g.push(`<text class="og-head" x="${S.XR + 12}" y="${S.TY}" data-lg-tip="avghead">平均の作業<tspan class="og-headsub" dx="6">待ち</tspan></text>`);
    return g;
  }

  /** 目盛り（図の右端 XR を越えない）・日の線・いまの線 */
  function lgAxis(S, L) {
    // 拡大できる手がかり（拡大していない間、目盛りの段の左の空き〈レーンの名前の欄の上〉に。採点 2026-12-lotux の 3 回目: 図の中に手がかりが無い）。
    // 目盛りの数とは 14px 以上離す（近いと軸の字の続きに見える。作った後の採点）
    const { X, x0, x1, AX, TY, LW, XR } = S;
    const zh = S.zoomed ? null : ["↔ なぞって拡大", "↔ 拡大"].find((w) => 8 + textW(w, 11, 600) <= LW - 6), zEnd = zh ? 8 + textW(zh, 11, 600) + 14 : -Infinity;
    const pxH = S.TW / ((x1 - x0) / 3600000), inside = (x, w) => x - w / 2 >= Math.max(LW - 8, zEnd) && x + w / 2 <= XR;
    // 目盛りの帯の地（なぞると拡大・ホイールで拡大・ダブルクリックで戻す。字より下に敷き、字の上でもなぞれるよう、押した所は座標で見る: lgBind）
    const g = [`<rect class="lg-plot${S.zoomed ? " is-zoomed" : ""}" x="${LW}" y="0" width="${S.TW}" height="${AX - 2}" data-lg-tip="plot"/>`];
    // 案 overview: 図の上の端に、元の範囲の帯と、いま見ている範囲の窓
    // 拡大中の札（左上の HTML の札）の右の端。札の下に隠れる日付の札と、上の端の窓はその右から
    const chipEnd = S.zoomed ? LW + 2 + textW(`拡大中 ${zoomText(S)}⟲ 元の範囲`, 12, 700) + 30 : -Infinity;
    if (zh) g.push(`<text class="lg-zhint" x="8" y="${TY}">${zh}</text>`);
    // 拡大中は、上の端（札の右）に元の範囲の帯と、いま見ている窓（全体のどこを見ているか）
    if (S.OV) {
      const ox = Math.max(LW, chipEnd + 6), ow = XR - ox, f0 = S.full[0], f1 = S.full[1], wx = (t) => ox + ((t - f0) / (f1 - f0)) * ow;
      const bar = (cls, x, w) => `<rect class="${cls}" x="${x}" y="${S.OV - 7}" width="${w}" height="5" rx="2.5"/>`;
      g.push(bar("lg-ov", ox, ow), bar("lg-ovw", wx(x0), Math.max(4, wx(x1) - wx(x0))));
    }
    if (S.elapsed) {
      const st = [1, 2, 3, 6, 12, 24, 48, 72, 168].find((h) => pxH * h >= 44) || 336;
      for (let h = Math.ceil(x0 / 3600000 / st) * st; h * 3600000 <= x1; h += st) {
        const x = X(h * 3600000), lb = h ? `${h}h` : "0";
        g.push(`<line class="lg-grid" x1="${x}" x2="${x}" y1="${AX}" y2="${L.bottom}"/>`);
        if (inside(x, textW(lb, 12))) g.push(`<text class="og-tick" x="${x}" y="${TY}" text-anchor="middle">${lb}</text>`);
      }
      const ex = Math.max(LW, chipEnd), ew = "ロットごとに最初の作業開始を 0 にそろえた経過時間";
      if (XR - ex >= textW(ew, 12, 700)) g.push(`<text class="og-dayl" x="${ex}" y="${11 + S.OV}">${ew}</text>`);
      return g;
    }
    const stepH = [1, 2, 3, 4, 6, 12, 24].find((h) => pxH * h >= 30) || 24, f = new Date(x0); f.setMinutes(0, 0, 0);
    // 拡大中の札（左上の HTML の札）の下に隠れる日付の札は出さない（札が範囲の日付を言う）
    const nowL = S.now > x0 && S.now < x1 ? X(S.now) - 3 - textW("いま", 11, 700) - 4 : Infinity;   // 「いま」の字の左の端
    for (let t = f.getTime() + 3600000; t <= x1; t += 3600000) {
      const h = new Date(t).getHours(), x = X(t);
      if (h === 0) {
        g.push(`<line class="og-day" x1="${x}" x2="${x}" y1="${AX}" y2="${L.bottom}"/>`);
        const lb = dayText(t);
        // 日付の字は、次の日の線と「いま」の字の手前までに入る形（曜日つき → 月/日）で。入らなければ出さない（目盛りの 0 が日の境を言う）
        const room = Math.min(X(Math.min(x1, t + 86400000)), nowL > x ? nowL : Infinity) - x - 6;
        const word = [lb, lb.replace(/\(.+\)$/, "")].find((w) => textW(w, 12, 700) <= room);
        if (x > chipEnd && word) g.push(`<text class="og-dayl" x="${x + 3}" y="${11 + S.OV}">${word}</text>`);
      }
      if (h % stepH === 0 && (h || stepH < 24) && inside(x, textW(String(h), 12))) g.push(`<text class="og-tick" x="${x}" y="${TY}" text-anchor="middle">${h}</text>`);
    }
    const d0 = new Date(x0), next = X(new Date(d0.getFullYear(), d0.getMonth(), d0.getDate() + 1).getTime());
    if (chipEnd < LW && next - LW > textW(dayText(x0), 12, 700) + 10) g.push(`<text class="og-dayl" x="${LW + 2}" y="${11 + S.OV}">${dayText(x0)}</text>`);
    if (S.now > x0 && S.now < x1) {
      g.push(`<line class="og-now" x1="${X(S.now)}" x2="${X(S.now)}" y1="${TY + 4}" y2="${L.bottom}"/>`
        + `<text class="og-nowl" x="${X(S.now) - 3}" y="${TY - 10}" text-anchor="end">いま</text>`);
    }
    return g;
  }

  /** 最初のキーの値（鋳造番号）の帯: まとまりの最初の作業開始の所に 1 回。2 段に互い違いに置き、入らなければ後ろの区切り（-107 など）だけにする */
  function lgHeads(S, L) {
    if (!S.heads) return [];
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
      for (const word of [k, short(k)]) {
        const w = textW(word, 11, 700), x = Math.min(Math.max(x0, S.LW), S.XR - w);
        const row = x >= x0 - 48 || x0 < S.LW ? [0, 1].find((r) => x >= right[r] + 6) : null;
        if (row == null) continue;
        const fill = S.byKey ? ` style="fill:${S.gColor.get(k)}"` : "";
        g.push(`<text class="lg-head" x="${x}" y="${S.AX - 16 + row * 12}"${fill} data-lg-tip="head" data-lg-head="${esc(k)}">${esc(word)}</text>`);
        right[row] = x + w;
        break;
      }
    });
    return g;
  }

  /** ロットの名乗り（キーの列 値・…）と、LT の一言 */
  const lotWho = (keys, l) => keys.map((k, j) => `${k} ${(l.parts || [l.key])[j] || "（空欄）"}`).join("・");
  const lotLt = (l) => (l.state === "open" ? "LT –（終了なし）"
    : `LT ${ltText(l.lead)}${l.state === "run" ? "（作業中）" : ""}・工程 ${ltText(l.busy)}・待ち ${ltText(l.wait)}`);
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
  /** まとめた棒の時間帯の字（日をまたげば終わりにも日付） */
  const spanText = (c) => `${dayText(c.t0)} ${hm(c.t0)}〜${c.open ? "" : `${new Date(c.t0).toDateString() !== new Date(c.t1).toDateString() ? `${dayText(c.t1)} ` : ""}${hm(c.t1)}`}`;
  const LG_TIPS = {
    lot: (S, L, l) => [lotWho(S.keys, l), lotLead(l), ...(l.split ? [splitTip(S.d)] : []), l.steps.map((s) => S.eqName(s[2])).join(" → ")],
    bead: (S, L, l, el) => {
      const k = +el.dataset.lgK, s = l.steps[k], u = L.unitOf.get(`${L.index.get(l.key)}:${k}`), t0 = ms(s[0]);
      return [`${lotWho(S.keys, l)}・${S.eqName(s[2])}${s[3] ? `（${s[3]}）` : ""}`, `${dayText(t0)} ${hm(t0)}〜${stepUntil(S, s)}`,
        ...(u && u.n > 1 ? [u.c ? `この設備で同じ時間帯に ${u.n} ロット（${spanText(u.c)}。押すと全部を選ぶ）` : `同じ作業に ${u.n} ロット（押すと全部を選ぶ）`] : []), lotLead(l)];
    },
    str: (S, L, l, el) => {
      const a = l.steps[+el.dataset.lgP], b = l.steps[+el.dataset.lgK], wait = Math.max(0, (ms(b[0]) - S.endOf(a)) / 60000);
      return [lotWho(S.keys, l), `${S.eqName(a[2])} → ${S.eqName(b[2])} の待ち ${ltText(wait)}`];
    },
    lane: (S, L, l, el) => { const n = +el.dataset.lgN; return [S.laneName(S.lanes[n]), `流れの ${n + 1} 番目の工程`, ...S.laneSub(S.lanes[n])]; },
    avg: (S, L, l, el) => {
      const n = +el.dataset.lgN, e = S.laneStat(S.lanes[n]);
      return [S.laneName(S.lanes[n]), `1 工程の平均の作業 ${ltText(e.avg)}${n ? `・その前の平均の待ち ${ltText(e.wait)}` : ""}（${e.lots || 0} ロット）`];
    },
    seg: (S, L, l, el) => { const n = +el.dataset.lgN, c = { t0: +el.dataset.lgT0, t1: +el.dataset.lgT1 }; return [`この時間帯にこの設備にいた ${n} ロット`, spanText(c), "押すと全部を選ぶ"]; },
    frame: (S, L, l, el) => { const n = +el.dataset.lgN, c = { t0: +el.dataset.lgT0, t1: +el.dataset.lgT1 }; return [`時間の重なる ${n} ロット`, spanText(c), "枠を押すと全部を選ぶ・筋を押すとその作業のロット"]; },
    exp: (S, L, l, el) => { const n = +el.dataset.lgN, open = el.getAttribute("aria-expanded") === "true"; return [S.laneName(S.lanes[n]), open ? "同時の作業を段に分けて見せています（押すと 1 本にまとめる）" : "同時の作業を 1 本に重ねています（押すと段に分けて広げる）", "×n ＝ 同時に重なっていた作業の数（広げたときの段の数）"]; },
    avghead: () => ["工程ごとの平均", "1 工程の作業の時間と、その工程の前の待ち（前の工程の作業終了〜作業開始）"],
    plot: (S) => [S.zoomed ? `拡大中: ${zoomText(S)}` : "時刻の目盛り", "なぞると、その範囲に拡大します", "ホイールで拡大・縮小、ダブルクリックで元の範囲"],
    head: (S, L, l, el) => [`${S.keys[0]} ${el.dataset.lgHead}`, "字の位置は、この値の最初のロットの作業開始", "触れている間、この値のロットを全部浮かせます"],
  };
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

  /** 設備ごとに 1 本の帯の層（ロットの下に描く）: 案 seg・segh の区切った時間帯の棒・案 stripe の時間の重なる組の外枠。どれも押すと入っていたロットを選ぶ */
  function lgMergeLayer(S, L) {
    const out = [], yOf = (c) => L.yOf({ bk: c.bk ?? S.bandOf(c.eq), eq: S.laneOf(c.eq), track: 0 }), bh = L.bh;
    if (L.segs.length) {
      const maxN = new Map(); L.segs.forEach((c) => maxN.set(c.bk, Math.max(maxN.get(c.bk) || 1, c.n)));
      // 細い時間帯の字は、前に置いた字と 4px 以上離れるときだけ（字を重ねない）
      let lastX = -Infinity, lastY = null;
      L.segs.forEach((c) => {
        const a0 = S.X(c.t0), b0 = S.X(c.t1);
        if (b0 < S.LW || a0 > S.XR) return;
        const a = Math.max(S.LW, a0), b = Math.min(S.XR, b0), cy = yOf(c), col = S.stepMode ? S.stepColor.get(S.laneOf(c.eq)) || WORK : c.colors.size === 1 ? [...c.colors][0] : LG_MIX;
        const h = S.merge === "segh" ? Math.max(3, (bh * c.n) / maxN.get(c.bk)) : bh, top = cy + bh / 2 - h;
        out.push(`<rect class="lg-seg" x="${a}" y="${top}" width="${Math.max(1, b - a)}" height="${h}" fill="${col}" data-lg-at="s|${c.eq}|${c.t0}|${c.t1}" data-lg-seg data-lg-tip="seg"`
          + ` data-lg-n="${c.n}" data-lg-t0="${c.t0}" data-lg-t1="${c.t1}"/>`);
        if (c.n < 2) return;
        const nw = textW(`×${c.n}`, 11, 700);
        if (b - a > nw + 8 && h >= 11) { out.push(`<text class="lg-n" x="${b - 4}" y="${top + h / 2 + 3.8}" text-anchor="end">×${c.n}</text>`); return; }
        const x = (a + b) / 2;
        if (lastY === cy && x - nw / 2 < lastX + 4) return;
        out.push(`<text class="lg-n is-out is-halo" x="${x}" y="${top - 2}" text-anchor="middle">×${c.n}</text>`); lastX = x + nw / 2; lastY = cy;
      });
    }
    const fb = [];
    L.frames.forEach((c) => {
      const a0 = S.X(c.t0), b0 = c.open ? S.X(c.t0) + 7 : S.X(c.t1);
      if (b0 < S.LW || a0 > S.XR) return;
      const a = Math.max(S.LW, a0), b = Math.min(S.XR, b0), cy = yOf(c);
      out.push(`<rect class="lg-frame" x="${a - 1}" y="${cy - bh / 2 - 1.5}" width="${b - a + 2}" height="${bh + 3}" rx="3" data-lg-at="m|${c.eq}|${c.t0}|${c.t1}" data-lg-tip="frame"`
        + ` data-lg-n="${c.n}" data-lg-t0="${c.t0}" data-lg-t1="${c.t1}"/>`);
      // 枠のロットの数: 枠の右の端の上（筋の上に字を重ねない）。前に置いた字と重なるときは枠の左の端の上へ、それも重なれば置かない（説明の札に出る）
      const nw = textW(`×${c.n}`, 11, 700), ty = cy - bh / 2 - 3;
      const free = (x0) => !fb.some((q) => q[2] === ty && q[0] < x0 + nw + 3 && x0 < q[1] + 3);
      const x0 = [b - nw, a].find(free);
      if (x0 == null) return;
      fb.push([x0, x0 + nw, ty]);
      out.push(`<text class="lg-n is-out is-halo" x="${x0}" y="${ty}">×${c.n}</text>`);
    });
    return out;
  }

  /** 案 charge・cascade の 1 回の作業の ×n（ロットの上に描く: 後の作業の棒に隠れないように、棒の始めの内側に縁取りの字で）。字の箱が重なる所には置かない */
  function lgMergeTop(S, L) {
    const exp = S.merge === "exp", v = lgVar();
    if (S.merge !== "charge" && S.merge !== "cascade" && !exp) return [];
    const out = [], boxes = [];
    // 案 exp の hid: まとめた帯で後の作業に隠れて 4px も見えない作業の始めに、棒の上の小さな ▾（隠れた作業があると分かる）
    if (exp && v.hid) [...L.units.values()].filter((u) => u.fold && !u.out && u.visW < 4).forEach((u) => {
      const top = L.yOf(u) - L.bh / 2, x = Math.max(S.LW, u.a);
      out.push(`<path class="lg-hid" d="M${x - 3.5} ${top - 6}L${x + 3.5} ${top - 6}L${x} ${top - 1}Z"/>`);
    });
    if (exp && !v.nlab) return out;
    [...L.units.values()].filter((u) => u.n > 1 && !u.out && (!exp || u.fold)).sort((u, v) => u.a - v.a).forEach((u) => {
      const [o, h] = L.vOf(u), cy = L.yOf(u) - L.bh / 2 + o + h / 2, nw = textW(`×${u.n}`, 11, 700);
      const p0 = exp ? u.vis.find(([p, q]) => Math.min(S.XR, q) - Math.max(S.LW, p) >= nw + 5) : [u.a];
      if (!p0) return;
      const x = Math.max(S.LW, p0[0]) + 3;
      const r = [x, x + nw, cy - 7, cy + 7];
      if (boxes.some((q) => q[0] < r[1] + 2 && r[0] < q[1] + 2 && q[2] < r[3] - 2 && r[2] < q[3] - 2) || x + nw > S.XR) return;
      boxes.push(r);
      // まとめた帯（案 exp）の棒は 1 色の塗りなので、棒の中に白い字（縁取りの字は塗りの上で箱に見える）
      out.push(`<text class="lg-n${exp && h >= 9 ? "" : " is-out is-halo"}" x="${x}" y="${cy + 3.8}">×${u.n}</text>`);
    });
    return out;
  }

  /** 1 本のロット（糸 → 棒 → まとめた数 → 字）。ロットは押せる物（role=button。名前はキーの組と LT。Tab で入るのは 1 本だけ: rove） */
  function lgLot(S, L, li, picked) {
    const l = L.lots[li], c = S.lotColor(l), { endOf } = S;
    const out = [`<g class="lg-lot${picked ? " is-pick" : ""}" data-lg-lot="${esc(l.key)}" role="button" tabindex="-1" aria-pressed="${picked}"`
      + ` aria-label="${esc(`${lotWho(S.keys, l)}・${lotLt(l)}`)}">`];
    // 糸と字の所は、ロットの作業の所（設備ごとに 1 本でまとめた棒でも、そのロットの作業開始・作業終了）
    const us = l.steps.map((s, k) => L.unitOf.get(`${li}:${k}`)), segMode = S.merge === "seg" || S.merge === "segh";
    const cyOf = (u) => { const [o, h] = L.vOf(u); return L.yOf(u) - L.bh / 2 + o + h / 2; };
    const pos = us.map((u, k) => [...(S.merge ? L.own.get(`${li}:${k}`) : [u.a, u.b]), cyOf(u)]);
    let prev = -1;
    l.steps.forEach((s, k) => {
      if (prev >= 0 && endOf(l.steps[prev]) != null) {
        const [, pb, py] = pos[prev], [a, , cy] = pos[k], ax = Math.max(pb, a);
        if (!(pb <= S.LW && ax <= S.LW) && !(pb >= S.XR && ax >= S.XR)) {
          out.push(`<path class="lg-str" d="M${pb} ${py}L${ax} ${cy}" stroke="${S.stepMode ? CATS[5] : c}" data-lg-tip="str" data-lg-p="${prev}" data-lg-k="${k}"/>`);
        }
      }
      if (endOf(s) != null || prev < 0) prev = k;
    });
    l.steps.forEach((s, k) => {
      // まとめた棒（u.c: 設備ごとに 1 本の組）は組の始め〜終わりに組の塗りで描き、ロットの作業の所（oa〜ob）は触れた・選んだときだけ枠（.lg-own）で見せる
      const u = us[k], [oa, ob, cy] = pos[k], [a0, b0] = u.c ? [u.a, u.b] : [oa, ob], e = endOf(s), run = s[5] === "r", bc = u.c ? u.fill : S.beadColor(l, s), bh = L.vOf(u)[1];
      if (b0 < S.LW || a0 > S.XR) return;      // 拡大した範囲の外の工程は描かない
      const a = Math.max(S.LW, a0), b = Math.min(S.XR, b0), at = u.n > 1 ? ` data-lg-at="${esc(u.c ? `m|${u.c.eq}|${u.c.t0}|${u.c.t1}` : batchKey(s))}"` : "";
      if (u.c ? u.c.open : e == null) {
        const r = bh / 2 + 1;
        out.push(`<path class="lg-open" d="M${a} ${cy - r}L${a + r} ${cy}L${a} ${cy + r}L${a - r} ${cy}Z" stroke="${bc}"${at} data-lg-tip="bead" data-lg-k="${k}"/>`);
        if (!u.c) return;
      } else if (segMode) {
        // 区切った時間帯（案 seg・segh）: 棒は帯の層（lgMergeLayer）が描く。ロットの作業の所は触れた・選んだときの枠だけ
        const ra = Math.max(S.LW, oa), rb = Math.min(S.XR, ob);
        out.push(`<rect class="lg-own" x="${ra - 1}" y="${cy - L.bh / 2 - 1.5}" width="${rb - ra + 2}" height="${L.bh + 3}" rx="2"/>`);
        return;
      } else if (u.fold) {
        // まとめた帯（案 exp）: 見えている所だけを描く（後に始まった作業に隠れた所は描かない）
        u.vis.forEach(([p, q]) => { const x0 = Math.max(S.LW, p), x1 = Math.min(S.XR, q); if (x1 > x0) out.push(`<rect class="lg-bead is-sep" x="${x0}" y="${cy - bh / 2}" width="${x1 - x0}" height="${bh}" rx="${Math.min(2, bh / 2)}" fill="${bc}"${at} data-lg-tip="bead" data-lg-k="${k}"/>`); });
        // 触れた・選んだときは、隠れた所も含めた作業の始め〜終わりを枠で示す（後の作業の下の所も分かる）
        if (u.visW < u.b - u.a - 0.5) out.push(`<rect class="lg-own" x="${a - 1}" y="${cy - bh / 2 - 1.5}" width="${b - a + 2}" height="${bh + 3}" rx="2"/>`);
      } else {
        out.push(`<rect class="lg-bead${S.merge === "cascade" || S.merge === "charge" ? " is-sep" : ""}" x="${a}" y="${cy - bh / 2}" width="${b - a}" height="${bh}" rx="${Math.min(3, bh / 2)}" fill="${bc}"${at} data-lg-tip="bead" data-lg-k="${k}"/>`);
      }
      const ra = Math.max(S.LW, oa), rb = Math.min(S.XR, ob);
      if (u.c && rb > ra) out.push(`<rect class="lg-own" x="${ra - 1}" y="${cy - bh / 2 - 1.5}" width="${rb - ra + 2}" height="${bh + 3}" rx="2"/>`);
      if (run && u.fold) u.vis.forEach(([p, q]) => { const x0 = Math.max(S.LW, p), x1 = Math.min(S.XR, q); if (x1 > x0) out.push(`<rect class="og-run" x="${x0}" y="${cy - bh / 2}" width="${x1 - x0}" height="${bh}" rx="2"/>`); });
      else if (run && (!u.c || rb > ra)) out.push(`<rect class="og-run" x="${u.c ? ra : a}" y="${cy - bh / 2}" width="${u.c ? rb - ra : b - a}" height="${bh}" rx="2"/>`);
      if (u.n < 2 || u.fold || S.merge === "stripe" || S.merge === "charge" || S.merge === "cascade") return;
      // まとめた棒のロットの数: 棒の中 → 棒の右の外（次の棒との間）→ 棒の右の端に縁取りの字で重ねる（狭い大きさでも落とさない）。
      // 置いた字の箱（L.nLab。字の高さ 14px、上下 2px までの重なりは字の形が触れない）と重なる所には置かない。縦に詰んだ棒の端の字は、
      // 棒の上を左へずらして互い違いに（作った後の採点: 1280 の拡大で字が重なった）。まとめた棒はロットごとに同じ所に描くので、
      // 同じ棒（同じ所）の字は先に決めた所に描く（選んだロットの組の中にも字が要る: 薄めたロットの字に頼らない）
      const nw = textW(`×${u.n}`, 11, 700), step = nw + 6, bar = `${a}|${b}|${cy}`;
      const put = (cls, x, end) => out.push(`<text class="lg-n${cls}" x="${x}" y="${cy + 3.8}"${end ? ' text-anchor="end"' : ""}>×${u.n}</text>`);
      const same = L.nLab.find((q) => q[4] === bar);
      if (same) { put(...same[5]); return; }
      const lab = (cls, x, end) => {
        const x0 = end ? x - nw : x, r = [x0, x0 + nw, cy - 7, cy + 7, bar, [cls, x, end]];
        if (L.nLab.some((q) => q[0] < r[1] && r[0] < q[1] && q[2] < r[3] - 2 && r[2] < q[3] - 2)) return false;
        L.nLab.push(r);
        put(cls, x, end);
        return true;
      };
      // 濃淡・刻みの塗り（グラデーション）の棒は地の濃さが所で替わるので、棒の中の字も縁取りの濃い字に
      if (bh >= 9 && b - a > nw + 8 && lab(String(bc).startsWith("url(") ? " is-out is-halo" : "", b - 4, true)) return;
      if (L.th >= 7 && Math.min(u.next, S.XR) - b > nw + 6 && lab(" is-out", b + 3, false)) return;
      [0, 1, 2].some((k) => b - a > nw + 4 + k * step && lab(" is-out is-halo", b - 2 - k * step, true));
    });
    // 字: 最初の棒の左（前の棒との間に入るとき）。キーの最後の列（ロット番号など）か、見出しの列
    const word = S.labelOf(l), [fa, , fy] = pos[0], ww = textW(word, 11, 700) + 6;
    if (word && L.th >= 9 && fa - S.LW > ww && fa <= S.XR && us[0].room > ww + 4) {
      out.push(`<text class="lg-lab" x="${fa - 3}" y="${fy + 3.8}" text-anchor="end" fill="${S.stepMode ? "currentColor" : c}">${esc(word)}</text>`);
    }
    out.push("</g>");
    return out.join("");
  }

  /** 描いたロットの数（全部を描けないとき。出す順の前から描いた数／答えのロットの数） */
  function lgShown(S, L) {
    const all = S.d.count || S.d.lots.length, n = L.lots.length, order = LG_ORDER[S.o.order || ""] || "出す順";
    if (n >= all) return "";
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
    + `${l.split ? `<em class="lg-warn" title="${esc(splitTip(S.d))}">⚠同じキーの別の回あり</em>` : ""}<span class="lg-plt">${lotLt(l)}</span>${UNPICK}</span>`;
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
  function lgFoot(S, L) {
    const pickHtml = `<span class="lg-picked">${lgPickArea(S)}</span>`;
    const legend = S.byCol ? `<span class="og-leg">${S.groups.slice(0, 8).map((x) => `<span><i style="background:${S.gColor.get(x)}"></i>${esc(x || "（空欄）")}</span>`).join("")}</span>` : "";
    const anyRun = L.lots.some((l) => l.state === "run"), anyOpen = L.lots.some((l) => l.steps.some((s) => !s[1] && s[5] !== "r"));
    // 設備ごとに 1 本の札（時刻の軸だけ。押すと、この画面のあいだだけ替える。組みの既定は組む所の「同じ時刻」）
    const anyFold = S.merge === "exp" && L.folded.size > 0, anyMany = S.merge === "exp" && [...L.nT.values()].some((n) => n > 1);
    const expAll = anyMany ? `<button type="button" class="lg-expall" data-lg-expall title="${anyFold ? "同時の作業のある設備を全部、段に分けて広げます（設備名を押すと 1 つずつ）" : "全部の設備を 1 本にまとめます（設備名を押すと 1 つずつ）"}">`
      + `<b aria-hidden="true">${anyFold ? "▾" : "▸"}</b>${anyFold ? "すべて展開" : "すべてまとめる"}</button>` : "";
    const tog = !S.elapsed && lgVar().foot ? `<button type="button" class="lg-merge" data-lg-merge aria-pressed="${!!S.merge}"`
      + ` title="${S.merge ? "押すと、同じ時間のロットを段に分けて 1 本ずつ描きます" : "押すと、同じ設備で時間の重なるロットを 1 本の棒にまとめます（×n はロットの数）"}">`
      + `<i aria-hidden="true"></i>設備ごとに 1 本</button>` : "";
    // 案 exp: まとめた棒の塗りは 1 ロットの棒と同じなので、墨の印でなく「×n」の字を説明する
    const mkey = S.merge === "exp" ? ([...L.units.values()].some((u) => u.n > 1 && !u.out)
      ? '<span title="同じ設備で同じ時刻に作業したロットの数（1 回の作業・1 チャージ）。押すと全部を選びます"><b class="lg-k-n">×n</b>同じ作業のロット</span>' : "")
      : S.merge && ([...L.units.values()].some((u) => u.c && !u.out) || L.segs.some((c) => c.n > 1) || L.frames.length || [...L.units.values()].some((u) => u.n > 1 && !u.out))
      ? '<span title="同じ設備で時間の重なるロットをまとめた棒。×n はロットの数。押すと全部を選び、触れたロットの作業の所を枠で示します"><i class="lg-k-merge"></i>同じ時間帯（×n）</span>' : "";
    return `<div class="og-foot">${tog}${expAll}${lgFind(S)}${pickHtml}${legend}<span class="og-key"><span><i class="lg-k-bead"></i>工程の作業</span>${mkey}`
      + '<span><i class="lg-k-str"></i>待ち（次の工程まで）</span>'
      + `${anyRun ? '<span title="作業終了がまだ無い工程（いままで）"><i class="og-k-run"></i>作業中</span>' : ""}`
      + `${anyOpen ? '<span title="作業終了の記録が無い工程（区間が分からないので、作業開始に印だけ）"><i class="lg-k-open"></i>終了の記録なし</span>' : ""}`
      + `${L.dense ? '<span class="lg-dense" title="段が入り切らないので、同じ段に重ねています（パネルを高くすると分かれます）">重ねて表示</span>' : ""}</span>`
      + `${lgShown(S, L)}</div>`;
  }

  /** 選びを、どのロットの流れのパネル（経過時間の軸・工程表など）にも映す。図は作り直さず印（class）を替える（版 3.154.0。レビューの指摘 8:
      前は選ぶたびに全部のパネルを描き直していた）。印だけでは映せないパネル（選んだロットが描いてない・工程表・下の段の高さが変わった）だけ描き直す */
  const syncLots = () => document.querySelectorAll(".lg-wrap").forEach((w) => {
    const box = w.parentElement;
    if (!(box && box._lgSync && box._lgSync())) w.dispatchEvent(new CustomEvent("dash:repaint", { bubbles: true }));
  });

  function lotgantt(box, p, d, W, H, fit) {
    box._lg = d; box._lgSync = null; box._lgS = null;
    lgBind(box);
    tipHide();
    if (!(d.lots || []).length) { box.innerHTML = `<p class="dp-empty">当たるロットがありません（期間・条件・キーの列を確かめてください）</p>`; return ""; }
    if ((p.ops || {}).view === "steps") return lotSteps(box, p, d, W);
    const S = lgScene(p, d, W), L = lgFit(S, (fit || H) - S.AX - S.FOOT);
    // ロット（選んだロットは後に描く＝上に重ねる）。ロットは描く範囲（拡大した範囲）で切る
    const seq = L.lots.map((l, li) => li).sort((i, j) => isPicked(L.lots[i].key) - isPicked(L.lots[j].key));
    L.nLab = [];   // 置いた ×n の字の箱（lgLot）
    const has = L.lots.some((l) => isPicked(l.key)), clip = `lgc-${String(p.id).replace(/[^\w-]/g, "_")}`;
    const g = [...lgLanes(S, L), ...lgAxis(S, L), ...lgHeads(S, L), `<g class="lg-lots" clip-path="url(#${clip})">`, ...lgMergeLayer(S, L), ...seq.map((li) => lgLot(S, L, li, isPicked(L.lots[li].key))), ...lgMergeTop(S, L), "</g>"];
    box.innerHTML = `<div class="og-wrap lg-wrap"><svg class="og-svg lg-svg${has ? " has-pick" : ""}${L.dense ? " is-dense" : ""}" viewBox="0 0 ${W} ${L.bottom + 2}"`
      + ` width="${W}" height="${L.bottom + 2}" role="group" aria-label="ロットの流れ（縦は工程・横は時刻。ロットごとに工程の作業の棒を待ちの糸でつないだ図。↑↓ で前後のロット）">`
      + `<defs>${RUN_PAT}${L.defs.join("")}<clipPath id="${clip}"><rect x="${S.LW}" y="0" width="${S.TW}" height="${L.bottom + 2}"/></clipPath></defs>${g.join("")}</svg>`
      + `${S.zoomed ? `<button type="button" class="lg-zoom" style="left:${S.LW + 2}px" data-lg-unzoom title="元の範囲に戻す（ダブルクリックでも）">拡大中 ${esc(zoomText(S))}<b>⟲ 元の範囲</b></button>` : ""}`
      + `${lgFoot(S, L)}</div>`;
    // 下の段がパネルの下へ出た・パネルの下が空いたら、その分だけ図の高さを替えて描き直す（1 回だけ）
    const over = lgOver(box);
    if (Math.abs(over) > 1 && !fit) return lotgantt(box, p, d, W, H, H - Math.ceil(over));
    box._lgS = S; box._lgL = L;
    lgRove(box);
    lgFootFit(box);
    // 選びを替えたとき（syncLots）: 印を替え、下の段の選んだロットの所だけ書き直す。選んだロットが描いてない・下の段の高さが変わったときは描き直す
    box._lgSync = () => {
      const svg = box.querySelector(".lg-svg");
      if (!svg || lotPick.keys.some((k) => !L.index.has(k) && (d.lots || []).some((l) => l.key === k))) return false;
      let any = false;
      const had = document.activeElement;
      svg.querySelectorAll(".lg-lot").forEach((x) => {
        const on = isPicked(x.dataset.lgLot);
        if (x.classList.contains("is-pick") !== on) { x.classList.toggle("is-pick", on); x.setAttribute("aria-pressed", on); }
        if (on) { any = true; x.parentNode.append(x); }       // 選んだロットは上に重ねる
      });
      svg.classList.toggle("has-pick", any);
      if (had && had !== document.activeElement && had.isConnected) had.focus({ preventScroll: true });   // 上に重ねる時に外れた入り所を戻す
      const area = box.querySelector(".lg-picked"), find = box.querySelector(".lg-find");
      if (area) { area.innerHTML = lgPickArea(S); box.querySelectorAll(".og-foot .og-key, .og-foot .og-leg").forEach((x) => { x.hidden = false; }); lgFootFit(box); }
      if (find) { find.classList.toggle("is-miss", !!lotMiss); if (find.value !== lotFind) find.value = lotFind; }
      box.querySelector(".lg-rest")?.remove();
      lgRove(box);
      return Math.abs(lgOver(box) - over) <= 1;
    };
    return "";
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
  /** 下の段が横に入らないときは、使い方の一言 → 印の凡例 → 列の色の凡例 → 札の添え字 → 何本もの札（入るだけ）→ 探す欄を詰める →
      描いた数の口の添え字の順に畳む（探す欄・選んだロット・描いた数は残す）。描いた数の口の添え字（「始まった順に」）は、どの順の前から描いたか
      なので、札を 1 本まで間引き、探す欄を詰めても入らないときだけ畳む。詰めた・畳んだ後は、空いた幅に札を入れ直す（作った後の採点 2026-12-lotfold:
      札より先に畳んでいた）。選んだロットの札は縮めると LT から切れる（.lg-plt）ので、札の LT が切れている間も凡例から外す
      （作った後の採点: 1280 で札が色の四角だけになった） */
  const lgFootFit = (box) => {
    const mems = thinOut(".lg-pick .lg-mem"), refill = (f) => (row, bad) => { f(row); mems(row, bad); };
    foldRow(box.querySelector(".og-foot"), ".lg-pick, .lg-plt", [...[".lg-hint", ".og-key", ".og-leg"].map(hideAll),
      shorten(".lg-pick"), mems, refill(shorten(".lg-find")), refill(shorten(".lg-shown"))]);
  };
  /** 下の段の下の端と、パネルの箱の下の端の差（px。正ならはみ出し） */
  const lgOver = (box) => { const ft = box.querySelector(".og-foot"); return ft ? ft.getBoundingClientRect().bottom - box.getBoundingClientRect().bottom : 0; };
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
    const sg = el.closest("[data-lg-seg], .lg-frame");
    if (sg) { const keys = new Set(batchOf(box._lg, sg.dataset.lgAt)); return [...box.querySelectorAll(".lg-lot")].filter((x) => keys.has(x.dataset.lgLot)); }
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

  /** 押す・探す・触れる・キーボード・拡大（パネルの箱に 1 回だけ付ける。答えは描くたびに box._lg） */
  function lgBind(box) {
    if (box.dataset.lgBound) return;
    box.dataset.lgBound = "1";
    let drag = null, dragged = false;
    box.addEventListener("click", (ev) => {
      if (dragged) { dragged = false; return; }        // なぞって拡大した後の click は選びにしない
      const t = ev.target, d = box._lg, at = t.closest("[data-lg-at], [data-lg-batch]"), one = t.closest("[data-lg-one]"), g1 = t.closest("[data-lg-lot]");
      if (t.closest("[data-lg-shown]")) return lgRest(box, t.closest("[data-lg-shown]"));
      if (t.closest("[data-lg-hid]")) return lgHid(box, t.closest("[data-lg-hid]"));
      if (t.closest("[data-lg-unzoom]")) { lgZoom.delete(box._lgS.p.id); return box.querySelector(".lg-wrap").dispatchEvent(new CustomEvent("dash:repaint", { bubbles: true })); }
      if (t.closest("[data-lg-unpick]")) return setPick([]);
      if (t.closest("[data-lg-expall]") || t.closest("[data-lg-exp]")) {
        const st = lgExpOf(box._lgS.p), L = box._lgL, S = box._lgS, e = t.closest("[data-lg-exp]");
        if (e) { const i = +e.dataset.lgExp; st.lanes.set(i, [...new Set(S.members(i).map(S.bandOf))].some((b) => L.folded.has(b))); }
        else { st.all = L.folded.size > 0; st.lanes.clear(); }
        return box.querySelector(".lg-wrap").dispatchEvent(new CustomEvent("dash:repaint", { bubbles: true }));
      }
      if (t.closest("[data-lg-merge]")) { lgMergeOn.set(box._lgS.p.id, [!box._lgS.mergeSet, zsig(box._lgS.p)]); return box.querySelector(".lg-wrap").dispatchEvent(new CustomEvent("dash:repaint", { bubbles: true })); }
      if (one) return setPick([one.dataset.lgOne]);
      // 工程表の頭の札: 選んだロットの組はそのまま、表に出す 1 本だけを替える
      const fo = t.closest("[data-lg-focus], [data-lg-step]");   // 表のロットの札・前後へ送る口（組はそのまま）
      if (fo) return setPick(lotPick.keys, fo.dataset.lgFocus || fo.dataset.lgStep, lotPick.why);
      // まとめた棒（1 回の作業）: その作業に入った全ロット。工程表の ×n は、表のロットのまま
      if (at) {
        const keys = batchOf(d, at.dataset.lgAt || at.dataset.lgBatch), same = keys.length === lotPick.keys.length && keys.every(isPicked);
        return setPick(same && !at.dataset.lgBatch ? [] : keys, at.dataset.lgBatch ? lotPick.focus : g1 ? g1.dataset.lgLot : keys[0], "batch");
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
      lgHot(box, lgHotOf(box, ev.target));
      const tip = moved(ev) && tipOf(box, ev.target);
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
      const r = svg.getBoundingClientRect(), x = ev.clientX - r.left, y = ev.clientY - r.top, inPlot = x >= S.LW && x <= S.XR && y >= 0 && y <= r.height;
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
      if (!at || !at.inPlot || !ev.deltaY) return;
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
  function lotSteps(box, p, d, W) {
    const S = lgScene(p, d, W), l = (d.lots || []).find((x) => x.key === lotPick.focus);
    if (!l) {
      // 選んだロットが、このパネルの期間・条件の答えに無い（ガントと期間・条件が違う）ときは、そうと書く
      const name = lotPick.focus.split("\u001e")[0].split("\u001f").join(" ");
      const say = lotPick.focus ? `選んだロット ${esc(name)} は、このパネルの期間・条件に入っていません`
        : "上のガントでロットを押すと、ここに工程表が出ます<small>ガントの下の「キーで探す」でも選べます。工程ごとの開始・終了・作業・待ちを、待ちの長い所に ▲ を付けて出します</small>";
      // 選ぶ前も表の見出しを出す（どんな表が出るかを先に見せる。一言は見出しの下の空いた所の真ん中）
      box.innerHTML = `<div class="lg-wrap lg-tab-wrap"><div class="lg-tab is-empty"><table class="db-table lg-table">${LG_THEAD}</table><p class="lg-tab-empty">${say}</p></div></div>`;
      return "";
    }
    const rank = new Map(S.order.map((e, i) => [e, i])), t = (x) => (x ? ms(x) : null), when = (x) => `${dayText(x)} ${hm(x)}`, c = S.lotColor(l);
    // 待ち: 作業開始の順に、それまでの工程の最も遅い作業終了から（窓の工程ごとの平均の待ちと同じ数え方）
    const wait = new Map();
    let reach = null;
    l.steps.map((s, k) => k).sort((i, j) => t(l.steps[i][0]) - t(l.steps[j][0])).forEach((k) => {
      const s = l.steps[k];
      if (reach != null) wait.set(k, Math.max(0, (t(s[0]) - reach) / 60000));
      if (s[1]) reach = Math.max(reach ?? -Infinity, t(s[1]));
    });
    const workOf = (s) => { const e = S.endOf(s); return e == null ? null : (e - t(s[0])) / 60000; };
    const rows = l.steps.map((s, k) => k).sort((i, j) => (rank.get(l.steps[i][2]) ?? 1e9) - (rank.get(l.steps[j][2]) ?? 1e9) || t(l.steps[i][0]) - t(l.steps[j][0]));
    const most = Math.max(1, ...rows.map((k) => (wait.get(k) || 0) + (workOf(l.steps[k]) || 0))), pct = (m) => `${((m || 0) / most * 100).toFixed(1)}%`;
    const body = rows.map((k) => {
      const s = l.steps[k], w = wait.get(k), wk = workOf(s), avg = (S.eqs[s[2]] || {}).wait, long = w != null && avg != null && w > avg + 0.5, nm = S.eqName(s[2]);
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
    box.innerHTML = `<div class="lg-wrap lg-tab-wrap"><div class="lg-thead">${who}${set}${key}</div>`
      + `<div class="lg-tab"><table class="db-table lg-table">${LG_THEAD}<tbody>${body}</tbody></table></div></div>`;
    // 頭の行が入らないときは、凡例の添え書き → 凡例の順に外す（どのロットの表かと札は残す。作った後の採点: 1280 で凡例が右に切れた）。
    // 何本も選んだときは、札の添え書き（表に出すロット…）→ 凡例 → ロットの LT → 表に出している 1 本のほかの札、の順に（作った後の採点 3 回目）
    foldRow(box.querySelector(".lg-thead"), ".lg-tname, .lg-tset", [hideAll(".lg-tks"), hideAll(".lg-tset > small"), hideAll(".lg-tkey"), hideAll(".lg-tname small"),
      thinOut(".lg-tset > .lg-ttab")]);
    // 行の上下の余白: 表の下の空きを行に配る（1〜9px）
    const tab = box.querySelector(".lg-tab"), tb = tab.firstChild, spare = tab.clientHeight - tb.offsetHeight, per = Math.floor(spare / (rows.length + 1) / 2);
    if (per > 0) tb.style.setProperty("--lg-pad", `${Math.min(9, 1 + per)}px`);
    return "";
  }


  /* ---------------- ABC 分析と換算係数 ---------------- */
  const picked = new Map();          // パネルの id → 見ている設備（"" は全設備）。この画面のあいだだけ覚える
  const md = (s) => { const m = /^\d{4}-(\d{2})-(\d{2})/.exec(s || ""); return m ? `${+m[1]}/${+m[2]}` : ""; };
  const rangeText = (r) => (r && r[0] ? (r[0] === r[1] ? md(r[0]) : `${md(r[0])}〜${md(r[1])}`) : "");
  const qtyName = (q) => (q === "lots" ? "本数" : q === "time" ? "作業時間" : `${q}の計`);
  const qtyText = (q, v) => (v == null ? "–" : q === "time" ? `${(v / 60).toFixed(1)}h` : (Math.round(v * 10) / 10).toLocaleString("ja-JP"));
  function abc(box, p, d, W, H) {
    const eqs = d.equips || [];
    if (!eqs.length) { box.innerHTML = '<p class="dp-empty">当たる設備がありません</p>'; return ""; }
    const o = p.ops || {}, q = d.qty || o.qty || "lots";
    if (!d.cls) { box.innerHTML = '<p class="dp-empty">品種の列を選んでください（組む所の「品種の列」）</p>'; return ""; }
    const want = picked.has(p.id) ? picked.get(p.id) : eqs.length > 1 ? "" : eqs[0].name;
    const cur = want === "" ? { name: "全設備", ...d.all } : eqs.find((e) => e.name === want) || eqs[0];
    const tabs = eqs.length > 1 ? `<div class="oa-tabs" role="tablist" aria-label="設備">${[{ name: "" }].concat(eqs).map((e) => {
      const on = (e.name || "") === (want === "" ? "" : cur.name);
      return `<button type="button" role="tab" class="oa-tab${on ? " on" : ""}" aria-selected="${on}" data-oa-eq="${esc(e.name)}">${esc(e.name || "全設備")}</button>`;
    }).join("")}</div>` : "";
    const items = cur.items || [];
    const wide = W >= 680 && !(o.hide || []).includes("chart"), chartW = wide ? Math.round(Math.min(W * 0.42, 420)) : 0;
    const tabH = tabs ? 30 : 0, footH = (o.hide || []).includes("foot") ? 0 : 20, headH = 24;
    const rows = items.slice(0, Math.max(1, Math.floor((H - tabH - footH - headH) / 17)));
    // 狭いパネルで入らない列は、描いた後に測って要らない順に隠す（構成比 → 換算本数 → 累積の帯 → 平均作業。版 3.47.0: 前は幅を決め打ちで
    // 判断し、組む所を開いて狭まった 1280 の画面で表の右が切れた）。印 oa-x1〜4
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
      ["occ", `<th scope="col" title="占有時間 ＝ ${lead ? "ロット数" : "本数"} × ${lt}（工場をその品種が占める時間の見積もり。区間の分からない${unit}も平均で見積もる）">占有時間</th>`, (x) => `<td>${hrs(x.occ)}</td>`],
      ["share", `<th scope="col" class="oa-x1" title="${lead ? "ロット数" : "本数"}の構成比">本数比</th>`, (x) => `<td class="oa-x1">${(x.lotShare ?? x.share).toFixed(1)}%</td>`],
      ["lshare", '<th scope="col" class="oa-x3" title="占有時間の構成比（負荷の割合。本数比と比べると、手間のかかる品種が分かる）">負荷比</th>', (x) => `<td class="oa-x3${x.occShare - (x.lotShare ?? 0) >= 2 ? " is-up" : ""}">${(x.occShare ?? 0).toFixed(1)}%</td>`],
      ["cum", `<th scope="col" title="${qWord}の累積構成比（ABC の分け方）">累積（${qWord}）</th>`, (x, r) => `<td><span class="oa-cum oa-x2"><i style="width:${Math.min(100, x.cum)}%;background:${show("rank") ? r.c : plain.c}"></i></span>${x.cum.toFixed(1)}%</td>`],
      ["rank", `<th scope="col" title="${esc(rankTip)}">ABC</th>`, (x, r) => `<td><b class="oa-rank" style="--rc:${r.c};--rf:${r.f}">${r.n}</b></td>`],
      ["factor", ref ? `<th scope="col" title="地点 A（基準の期間 ${esc(rangeText(ref.range))}）の換算係数 ＝ A の${lt} ÷ A の基準">係数（A）</th>` : `<th scope="col" title="${lt} ÷ 基準の作業時間（基準を 1.00 としたときの何倍か）">換算係数</th>`,
        (x) => { const f = ref ? x.refFactor : x.factor; return `<td class="oa-f${f != null && Math.abs(f - 1) >= 0.15 ? " is-far" : ""}${ref && f == null ? " is-none" : ""}"${ref && f == null ? ' title="地点 A に無い品種（1.00 で換算）"' : ""}>${f == null ? (ref ? "1.00*" : "–") : f.toFixed(2)}</td>`; }],
      ["conv", ref ? `<th scope="col" title="${lead ? "ロット数" : "本数"}（地点 B ＝ パネルの期間）× 地点 A の係数">換算本数（A）</th>` : `<th scope="col" title="${lead ? "ロット数" : "本数"} × 換算係数（＝ 占有時間 ÷ 基準）">換算本数</th>`,
        (x) => { const v = ref ? x.refConv : x.conv; return `<td>${v == null ? "–" : v.toFixed(1)}</td>`; }],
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
      + (ref ? `<span class="oa-fc oa-fref" title="${esc(`地点 A（${rangeText(ref.range)}）の換算係数で、この期間（地点 B）の${unit}数を換算した計。A に無い品種 ${ref.missing} ${unit}は 1.00 で数えています`)}">A（${esc(rangeText(ref.range))}）の係数で換算 <b>${ref.conv.toFixed(1)}</b>（実${unit}数 ${ref.lots}${ref.missing ? `・A に無い ${ref.missing}` : ""}）</span>` : "")
      + (show("factor") || show("conv") ? `<span class="oa-fb" title="換算係数の基準${ref ? "（地点 A）" : ""}">基準${ref ? "（A）" : ""}: ${esc(base.name || "–")}${base.minutes ? ` ${base.minutes.toFixed(1)} 分 ＝ 1.00` : ""}</span>` : "")
      + (show("conv") && !ref ? `<span class="oa-fc">換算本数の計 <b>${(cur.conv || 0).toFixed(1)}</b>（実${unit}数 ${cur.lots || 0}）</span>` : "")
      // 作業時間の分からない作業（換算係数・平均作業に入らない）の数と理由（版 3.47.0。前は黙って「–」だった）
      + "\u0000NOCHART\u0000"
      + `${cur.noEnd ? `<span class="oa-nend" title="${esc(`区間（作業開始〜作業終了）が分からないので、平均作業・換算係数に入れていない${lead ? "ロット" : "作業"}: ${Object.entries(cur.why || {}).map(([k, n]) => `${k} ${n} ${unit}`).join("・")}`)}">区間なし ${cur.noEnd} ${unit}</span>` : ""}<span class="oa-rest"></span></div>`;
    // パレート図の棒の数: 棒の下の名前（組み合わせなら列ごとの段のいちばん長い値）が入る幅で（版 3.47.0。前は 1 本 22px で、名前が「A11…」と切れた）
    const nameW = Math.max(18, ...items.slice(0, 30).flatMap((x) => (x.parts && x.parts.length > 1 ? x.parts : [x.key || "空"]).map((v) => textW(v || "空", 11))));
    const chart = show("chart") && wide && H - tabH - footH >= 96 ? pareto(items.slice(0, Math.max(3, Math.min(items.length, Math.floor((chartW - 82) / Math.max(22, nameW + 8))))), chartW, H - tabH - footH, RK, items.length, show("rank") ? rs : null) : "";
    // パレート図を出す項目に入れているのに、パネルが狭い・低いので描けないときは、そう言う（✓ と見た目を食い違わせない。2026-10-dash8 の作った後の採点）
    const noChart = show("chart") && !chart && items.length ? `<span class="oa-nochart" title="パレート図は、パネルの幅が 680px 以上・高さが足りるときに出します（パネルを広げると出ます）">パレート図はパネルが狭いので省いています</span>` : "";
    box.innerHTML = `<div class="oa-wrap">${tabs}${noChart && !show("foot") ? `<div class="oa-notes">${noChart}</div>` : ""}<div class="oa-main">${chart}<div class="oa-tbl"><table class="oa-table"><thead>${head}</thead><tbody>${body || `<tr><td colspan="${2 + COLS.length + (split ? cl.length - 1 : 0)}" class="dp-empty">当たる作業がありません</td></tr>`}</tbody></table></div></div>${foot.replace("\u0000NOCHART\u0000", noChart)}</div>`;
    const wrap = box.querySelector(".oa-wrap"), tw = box.querySelector(".oa-tbl"), tb = box.querySelector(".oa-table tbody");
    // 幅: 表の列（oa-x1〜4 の順に隠す）・設備の札（入らなければ選ぶ欄に替える）・下の段（基準 → 換算本数の計 → ABC の数の順に隠す）
    for (let k = 1; k <= 4 && tw && tw.scrollWidth > tw.clientWidth + 1; k++) wrap.classList.add(`no-x${k}`);
    const tl = box.querySelector(".oa-tabs");
    if (tl && tl.scrollWidth > tl.clientWidth + 1) {
      tl.innerHTML = `<label class="oa-tsel">設備<select data-oa-sel aria-label="設備">${[{ name: "" }].concat(eqs).map((e) => `<option value="${esc(e.name)}"${(e.name || "") === (want === "" ? "" : cur.name) ? " selected" : ""}>${esc(e.name || "全設備")}</option>`).join("")}</select></label>`;
    }
    const ft = box.querySelector(".oa-foot");
    ["oa-fb", "oa-fo", "oa-fc", "oa-fa"].forEach((c) => { if (ft && ft.scrollWidth > ft.clientWidth + 1) { const x = ft.querySelector(`.${c}`); if (x) x.hidden = true; } });
    const nc = box.querySelector(".oa-foot .oa-nochart");
    if (nc && ft.scrollWidth > ft.clientWidth + 1) nc.textContent = "パレート図は省略（狭い）";
    // 入る行だけ（描いた高さで測る）。入らない品種は下に「ほか n 品種」
    let rest = items.length - rows.length;
    while (tw && tb && tb.rows.length > 1 && tw.scrollHeight > tw.clientHeight + 1) { tb.deleteRow(-1); rest++; }
    // 足を隠したパネル（ohide に foot）には「ほか n 品種」の置き場が無い（版 3.153.0: 置き場が無いまま字を入れて描きが止まっていた）
    if (rest > 0) { const rs = box.querySelector(".oa-rest"); if (rs) rs.textContent = `ほか ${rest} 品種（パネルを高くすると出ます）`; }
    // 品種が少なくて下が空くときは、行を高くして埋める（17〜28px。2026-10-ops の 3 回目で決めた G: 表の下が大きく空いていた）
    else if (tw && tb && tb.rows.length) {
      const free = tw.clientHeight - tw.querySelector("thead").offsetHeight, rh = Math.max(17, Math.min(28, Math.floor(free / tb.rows.length) - 1));
      if (rh > 17) tw.style.setProperty("--oa-rh", `${rh}px`);
    }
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
  function pareto(items, W, H, RK, all = items.length, rs = null) {
    const ranks = !!rs;
    if (!items.length || H < 80) return "";
    const cut = all > items.length;       // 棒にしたのが上位だけなら、図の左上にそう書く（版 3.47.0。省いたことが見えなかった: 2026-10-ops4 の 2 回目の採点）
    // 品種が組み合わせ（版 3.47.0）なら、棒の下の名前を列ごとの段にする（A1100 と H14。1 段の「A1100／H14」より棒の幅に入る）
    const rows = Math.min(3, Math.max(1, ...items.map((x) => (x.parts || [x.key]).length)));
    // 右の余白は、線の札（「W 80.5%」など）のいちばん長い字が入る幅（版 3.51.0。線が増えて名前が 2 字・小数の % になると、48px では右端が切れた）
    const limTxt = ranks && !RK.each ? RK.lims.filter((v) => v < 100).map((v, i) => `${rankName(i)} ${+v}%`) : [];
    const L = 34, R = Math.max(48, ...limTxt.map((t) => Math.ceil(textW(t, 11)) + 8)), T = cut ? 26 : 12, B = 10 + 12 * rows, iw = W - L - R, ih = H - T - B, n = items.length, bw = iw / n;
    const max = Math.max(...items.map((x) => x.qty)) || 1;
    const y = (v) => T + ih - (v / max) * ih, yc = (c) => T + ih - (c / 100) * ih;
    const g = [`<line class="oa-ax" x1="${L}" x2="${L + iw}" y1="${T + ih}" y2="${T + ih}"/>`];
    // 段の線（線はいくつでも。版 3.51.0）: 線はみな引き、字は前の字と 11px 以上離れる物だけ（近い線の字は、線の title で見える）。
    // 2 本のときは今までどおり、近ければ A を線の下・B を線の上へ逃がす。品種ごとの段（each）は線が無い
    const lims = ranks && !RK.each ? RK.lims.filter((v) => v < 100) : [];
    const near = lims.length === 2 && yc(lims[0]) - yc(lims[1]) < 12;
    let lastY = Infinity;
    lims.forEach((v, i) => {
      const k = rankName(i), dy = near ? (i ? -3 : 11) : 4, ty = yc(v) + dy;
      g.push(`<line class="oa-lim" x1="${L}" x2="${L + iw}" y1="${yc(v)}" y2="${yc(v)}"><title>${esc(`${k} の線 ${+v}%`)}</title></line>`);
      if (near || lastY - ty >= 14) { g.push(`<text class="oa-liml" x="${L + iw + 4}" y="${ty}">${k} ${+v}%</text>`); lastY = ty; }
    });
    items.forEach((x, i) => {
      const r = ranks ? rs(x) : RANK.B, h = T + ih - y(x.qty);
      g.push(`<rect x="${L + i * bw + bw * 0.14}" y="${y(x.qty)}" width="${bw * 0.72}" height="${Math.max(0, h)}" fill="${r.c}" rx="1.5"><title>${esc(`${x.key || "（空欄）"}: ${ranks ? `${x.rank}・` : ""}構成比 ${x.share.toFixed(1)}%・累積 ${x.cum.toFixed(1)}%`)}</title></rect>`);
      const cx = L + i * bw + bw / 2, ps = rows > 1 ? (x.parts || [x.key]).slice(0, rows) : [x.key];
      if (bw >= 24) g.push(`<text class="oa-xl" x="${cx}" y="${T + ih + 13}" text-anchor="middle">${ps.map((v, k) => `${k ? `<tspan x="${cx}" dy="12">` : ""}${esc(fitW(v || "空", bw - 4, 11))}${k ? "</tspan>" : ""}`).join("")}</text>`);
    });
    const pts = items.map((x, i) => `${L + i * bw + bw / 2},${yc(x.cum)}`).join(" ");
    g.push(`<polyline class="oa-line" points="${pts}"/>` + items.map((x, i) => `<circle class="oa-dot" cx="${L + i * bw + bw / 2}" cy="${yc(x.cum)}" r="2.6"/>`).join(""));
    g.push(`<text class="oa-axl" x="${L - 4}" y="${T + 4}" text-anchor="end">${(Math.round(max * 10) / 10).toLocaleString("ja-JP")}</text><text class="oa-axl" x="${L - 4}" y="${T + ih + 4}" text-anchor="end">0</text>`);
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
    return `<span class="og-badge" title="全部の設備の稼働 ÷ 勤務時間（直の時間）">全体の稼働率<b>${pct(t.rate)}</b><small>稼働 ${hours(t.busyMin || 0)} ／ 勤務 ${hours(t.shiftMin || 0)}</small></span>`
      + (n ? `<span class="og-nbadge" title="${esc(tip)}">区間なし ${n} 本<small>${esc(who)}</small></span>` : "");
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
      + nBadge(d.noEnd, {}, `作業終了の記録が無い工程のあるロット ${d.noEnd} 本（${Object.entries(d.why || {}).map(([k, n]) => `${k} ${n}`).join("・")}）。`
        + "その工程は棒にできず、リードタイムも出せないことがあります", `<span><span class="og-sx">終了の記録なし </span>${d.noEnd}<span class="og-sx"> ロット</span></span>`)
      + nBadge(d.split, { data: "lg-split" }, `${splitTip(d)}。該当 ${d.split} ロット`, `<span>⚠<span class="og-sx">同じキーの</span>別ロット ${d.split}</span>`)
      + nBadge(d.noKey, { cls: "is-plain", data: "lg-nokey" }, `キーの列（${(d.keys || []).join("・")}）のどれかが空の作業 ${num(d.noKey)} 件は、ロットを見分けられないので数えず、描いていません`,
        `<span><span class="og-sx">キーが</span>空 ${num(d.noKey)}<span class="og-sx"> 作業</span></span>`);
  }

  window.DashOps = { gantt, abc, lotgantt, badge, RANK, rankStyle, rankName };
})();
