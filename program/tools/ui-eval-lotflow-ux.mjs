// 評価関数（開発用。版 3.154.0。ロットの流れのレビューの残りの 7 件 2026-12-12）: ダッシュボードの「ロットの流れ」（lotgantt）の速さ・横の位置・色・
// 触れ方・キーボード・選びを残す・拡大・工程の軸。ui-eval-lotflow.mjs（見分け・数珠・選び方・工程表）と組で見る。
//   node program/tools/ui-eval-lotflow-ux.mjs [1728x1152,1536x864,1280x720]
// 場面は工程を流れるロットを足した形（この本が TPA_UI_FLOW=1 を付けて開発用サーバーを起こす。tests/ui_window_scene.py の add_work_flow と、
// 設備グループの組「工程別」〈焼鈍 ＝ ANF・CAL〉）。
// 1. 速さ（答えの上限 500 ロット。答えのロットを写して 500 本にする）: 初めの描き 300ms 以内・ロットを選んでから 50ms 以内（3 回の中央値）。
//    選び替えるときは図を作り直さない（同じ図の要素のまま、印〈class〉と工程表の引き出しの中身だけを替える）。初めに選ぶときは図の下に工程表の
//    引き出しが出て図の高さが替わるので組み直す（版 3.160.0。ui-eval-lotdetail.mjs。初めの描きと同じ 300ms 以内）
// 2. 横の位置: どの棒も、左の端と右の端が作業開始・作業終了から計算した位置と 1px 以内（尺は時刻の目盛り 2 つの字と位置から出す。実装の数を使わない）
// 3. 色: 既定の色分け（最初のキー〈鋳造番号〉ごと）で、隣の鋳造の色の差（CIEDE2000）が、ふつうの見え方・P 型・D 型（Machado 2009 の重さ 1.0）で 15 以上
// 4. 触れ方（親で受ける 1 つの仕組み）: 触れたロットだけが濃く・ほかが薄い。:has() の触れ方の決まりを使わない。図に SVG の <title> を持たない。
//    触れると HTML の説明が 1 つだけ出て、指の近くに置かれ、ほかの棒に移ると中身が替わり（説明は 1 つのまま）、図から出ると消える
// 5. キーボード: ロットは role="button" で、名前（aria-label）にキーの組と LT。Tab で入るのは 1 本だけ（ほかは tabindex=-1）。
//    ロットに入って ↓ で次のロット・↑ で前のロットを選び、そこへ移る（描いた順）。Enter で選ぶ
// 6. 選びを残す: 選んだロットは、頁を読み直しても・期間を替えても残る
// 7. 拡大: 時刻の軸の上をなぞると、なぞった範囲が図の幅いっぱいになる（棒の位置は 2 と同じく 1px 以内）。ホイールで指の所を中心に拡大。
//    ダブルクリックで元の範囲。「ほか n ロット」を押すと描いていないロットの一覧が出て、押すとそのロットを選ぶ
// 8. 工程の軸: 組む所で縦の軸を「設備」と設備グループの組（工程別）で替えられる。工程別では ANF と CAL が 1 つのレーン「焼鈍」に入り、
//    そのレーンの中を設備ごとの帯に分けて帯に設備名を出す（どの棒も自分の設備の帯にある。棒が細くても設備が分かる。採点 2026-12-lotux の K）
// 9. 頁の誤りが無い
// 10. 狭い所の字（作った後の採点 2026-12-lotux）: 拡大した図の ×n の字は互いに重ならず図の右の端を越えない（まとめた棒はロットごとに同じ所に描くので、
//     同じ所の字は 1 つと数える）。狭いパネルでロットを選んだ後、下の段の札の名と × が切れず、描いた数の口がパネルの中。右の工程表の頭の行が入る（3 つの大きさとも）
//     探して何十本も当たったとき（狭いパネルと全幅のパネル。版 3.154.1）: a. 札の中身（× も）が札の枠の内（縁と内の余白の内側）に収まる・
//     b. 出す札は今の 1 本を含む続いた並びで、入るだけ出す（両隣の 1 本を出すと溢れる）。隠した札は印（＋n の数 ＝ 隠した本数・‹ i／n ›）・
//     c. 工程表の頭の送る口 ‹ › は 24×24px 以上・コントラスト 4.5 以上・d. 描いた数の口の添え字（〜順に）は、札を 1 本まで間引き、探す欄を詰めても
//     入らないときだけ畳む・e. 下の段の ＋n を押すと隠した札のロットの一覧がパネルの中に開き、押すとその 1 本に絞る・
//     f. 段の入力欄（探す欄）に打った字が欄の内に収まる（詰めた欄で字の終わりが切れた）
// 全部合えば終了コード 0
import { launch, sleep, waitDash } from "./ui-harness.mjs";

process.env.TPA_UI_FLOW = "1";
const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${String(JSON.stringify(got)).slice(0, 900)}`}`); if (!ok) fails.push(name); };
const VIEWS = (process.argv[2] || "1728x1152,1536x864,1280x720").split(",").map((v) => { const [w, h] = v.split("x").map(Number); return { width: w, height: h }; });
const KEYS = ["鋳造番号", "ロット番号"];
const PANEL = { id: "lot", x: 0, y: 0, w: 12, h: 5, title: "", visual: "lotgantt", source: "work", period: { column: "@workday", kind: "days", n: 3 }, ops: { keys: KEYS }, body: { rows: [], cols: [], measures: [{ agg: "lots" }] } };
const LAYOUT = { rows: 8, panels: [PANEL,
  { ...PANEL, id: "lotel", y: 5, h: 3, ops: { keys: KEYS, axis: "elapsed", order: "lead" } }] };
const P = (id) => `#dashGrid .db-p[data-id="${id}"]`;
const settle = async (p) => { await sleep(300); await waitDash(p); await sleep(600); };
const answer = (p, id) => p.evaluate((k) => Dashboard._state().answers[k], id);
const picks = (p, id) => p.$$eval(`${P(id)} .lg-lot.is-pick`, (gs) => gs.map((g) => g.dataset.lgLot));
const median = (xs) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)];
const natural = (a, b) => String(a).localeCompare(String(b), "ja", { numeric: true });

/* ---- 色の差（CIEDE2000）と色覚の型（Machado 2009・重さ 1.0。線形の RGB に掛ける） ---- */
const lin = (v) => { v /= 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; };
const unlin = (v) => Math.round(255 * Math.min(1, Math.max(0, v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055)));
const rgbOf = (c) => { const m = String(c).match(/^#([0-9a-f]{6})$/i); if (m) return [0, 2, 4].map((i) => parseInt(m[1].slice(i, i + 2), 16)); const r = String(c).match(/\d+(\.\d+)?/g); return r ? r.slice(0, 3).map(Number) : [0, 0, 0]; };
const CVD = { n: [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
  p: [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]],
  d: [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]] };
const sim = (rgb, t) => { const c = rgb.map(lin); return CVD[t].map((r) => unlin(r[0] * c[0] + r[1] * c[1] + r[2] * c[2])); };
const lab = (rgb) => {
  const [r, g, b] = rgb.map(lin), f = (t) => (t > 0.008856 ? Math.cbrt(t) : 7.787 * t + 16 / 116);
  const x = f((r * 0.4124 + g * 0.3576 + b * 0.1805) / 0.95047), y = f(r * 0.2126 + g * 0.7152 + b * 0.0722), z = f((r * 0.0193 + g * 0.1192 + b * 0.9505) / 1.08883);
  return [116 * y - 16, 500 * (x - y), 200 * (y - z)];
};
function de00([L1, a1, b1], [L2, a2, b2]) {
  const rad = Math.PI / 180, C1 = Math.hypot(a1, b1), C2 = Math.hypot(a2, b2), Cb = (C1 + C2) / 2, G = 0.5 * (1 - Math.sqrt(Cb ** 7 / (Cb ** 7 + 25 ** 7)));
  const ap1 = a1 * (1 + G), ap2 = a2 * (1 + G), Cp1 = Math.hypot(ap1, b1), Cp2 = Math.hypot(ap2, b2), hue = (x, y) => { const v = Math.atan2(y, x) / rad; return v < 0 ? v + 360 : v; };
  const hp1 = hue(ap1, b1), hp2 = hue(ap2, b2), dL = L2 - L1, dC = Cp2 - Cp1;
  let dh = hp2 - hp1; if (Cp1 * Cp2 === 0) dh = 0; else if (dh > 180) dh -= 360; else if (dh < -180) dh += 360;
  const dH = 2 * Math.sqrt(Cp1 * Cp2) * Math.sin((dh * rad) / 2), Lb = (L1 + L2) / 2, Cpb = (Cp1 + Cp2) / 2;
  let hb = hp1 + hp2; if (Cp1 * Cp2 !== 0) hb = Math.abs(hp1 - hp2) > 180 ? (hb + 360) / 2 : hb / 2;
  const T = 1 - 0.17 * Math.cos((hb - 30) * rad) + 0.24 * Math.cos(2 * hb * rad) + 0.32 * Math.cos((3 * hb + 6) * rad) - 0.2 * Math.cos((4 * hb - 63) * rad);
  const dt = 30 * Math.exp(-(((hb - 275) / 25) ** 2)), RC = 2 * Math.sqrt(Cpb ** 7 / (Cpb ** 7 + 25 ** 7));
  const SL = 1 + (0.015 * (Lb - 50) ** 2) / Math.sqrt(20 + (Lb - 50) ** 2), SC = 1 + 0.045 * Cpb, SH = 1 + 0.015 * Cpb * T, RT = -Math.sin(2 * dt * rad) * RC;
  return Math.sqrt((dL / SL) ** 2 + (dC / SC) ** 2 + (dH / SH) ** 2 + RT * (dC / SC) * (dH / SH));
}
const DE_MIN = 15;

/** 棒の横の位置: 時刻の目盛り（何時の字とその位置）2 つで尺を出し、どの棒も左右の端が時刻から計算した位置と 1px 以内か（実装の尺の数は使わない）。
    描く範囲（.lg-plot。拡大した後は端で切る）の外へ出る棒は、端の位置と比べる。pxDay … 1 日の幅（px） */
const xCheck = (p, id) => p.$eval(P(id), (panel, id2) => {
  const svg = panel.querySelector(".lg-svg"), a = Dashboard._state().answers[id2];
  const ticks = [...svg.querySelectorAll("text.og-tick:not(.og-unit)")].map((t) => [+t.getAttribute("x"), +t.textContent]).filter((x) => Number.isFinite(x[1]));
  if (ticks.length < 2 || !a) return { ng: ["時刻の目盛りが 2 つない"], n: 0 };
  const ms = (s) => Date.parse(String(s).replace(" ", "T")), dh = ((ticks[1][1] - ticks[0][1]) + 24) % 24 || 24, pxHour = (ticks[1][0] - ticks[0][0]) / dh;
  const plot = svg.querySelector(".lg-plot"), lo = plot ? +plot.getAttribute("x") : -Infinity, hi = plot ? lo + +plot.getAttribute("width") : Infinity;
  // 錨: 描いた棒のうち、端で切られていない最初の棒（その作業開始の時刻と左の端）
  const stepOf = (l, m, k) => (m.dataset.lgK != null ? l.steps[+m.dataset.lgK] : l.steps[k]);
  let t = NaN, xOfBead = NaN;
  for (const g of svg.querySelectorAll(".lg-lot")) {
    const l = a.lots.find((x) => x.key === g.dataset.lgLot), marks = [...g.querySelectorAll(".lg-bead, .lg-open")];
    const k = marks.findIndex((m) => m.classList.contains("lg-bead") && +m.getAttribute("x") > lo + 0.5 && +m.getAttribute("x") < hi - 4);
    if (l && k >= 0) { t = ms(stepOf(l, marks[k], k)[0]); xOfBead = +marks[k].getAttribute("x"); break; }
  }
  // 最初の目盛りの時刻の候補（前後 400 日のその時）のうち、錨の棒の左の端に 1.5px で合う物（候補どうしは 1 日の幅だけ離れるので 1 つに決まる）
  const mid = (d) => { const x = new Date(d); x.setHours(0, 0, 0, 0); return x.getTime(); };
  let t0 = null;
  for (let k = -400; k <= 400 && t0 == null; k++) {
    const cand = mid(t) + k * 86400000 + ticks[0][1] * 3600000, x = ticks[0][0] + ((t - cand) / 3600000) * pxHour;
    if (Math.abs(x - xOfBead) <= 1.5) t0 = cand;
  }
  if (t0 == null) return { ng: ["目盛りと棒が合わない", xOfBead, ticks.slice(0, 3)], n: 0 };
  const X = (tt) => ticks[0][0] + ((tt - t0) / 3600000) * pxHour;
  const ng = []; let n = 0;
  const lotsByKey = new Map(a.lots.map((l) => [l.key, l])), now = ms(a.now || "");
  svg.querySelectorAll(".lg-lot").forEach((g) => {
    const l = lotsByKey.get(g.dataset.lgLot); if (!l) return;
    [...g.querySelectorAll(".lg-bead, .lg-open")].forEach((m, k) => {
      if (!m.classList.contains("lg-bead")) return;
      const s = stepOf(l, m, k); if (!s) return;
      const e = s[1] ? ms(s[1]) : s[5] === "r" ? now : null, xa = +m.getAttribute("x"), xb = xa + +m.getAttribute("width");
      const wa = Math.max(lo, Math.min(hi, X(ms(s[0])))), wb = e == null ? null : Math.max(lo, Math.min(hi, X(e)));
      n++;
      if (Math.abs(xa - wa) > 1) ng.push([l.key, k, "左", +xa.toFixed(2), +wa.toFixed(2)]);
      // 右の端: 棒の最小の幅（3px）より長い棒だけ
      if (wb != null && wb - wa > 3.5 && Math.abs(xb - wb) > 1) ng.push([l.key, k, "右", +xb.toFixed(2), +wb.toFixed(2)]);
    });
  });
  return { ng, n, pxDay: pxHour * 24 };
}, id);

/** 500 ロットの答え: 答えのロットを、キーを替えて時刻を少しずつずらした写しで 500 本にする（その場の答えを書き換え、描き直す） */
const grow500 = (p, ids) => p.evaluate((ks) => {
  const sh = (s, d) => { if (!s) return s; const t = new Date(Date.parse(s.replace(" ", "T")) + d), z = (n) => String(n).padStart(2, "0");
    return `${t.getFullYear()}-${z(t.getMonth() + 1)}-${z(t.getDate())} ${z(t.getHours())}:${z(t.getMinutes())}:${z(t.getSeconds())}`; };
  ks.forEach((id) => {
    const a = Dashboard._state().answers[id], base = a.lots.slice();
    for (let i = 0; a.lots.length < 500; i++) {
      const l = base[i % base.length], d = (Math.floor(i / base.length) + 1) * 7 * 60000, parts = [`${l.parts[0]}x${Math.floor(i / base.length) + 1}`, l.parts[1]];
      a.lots.push({ ...l, key: parts.join("\u001f"), parts, start: sh(l.start, d), end: sh(l.end, d), steps: l.steps.map((s) => [sh(s[0], d), sh(s[1], d), ...s.slice(2)]) });
    }
    a.count = a.lots.length;
  });
}, ids);
/** パネルを描き直す時間（ms。描き直しの合図から、配置を測り終えるまで） */
const paintMs = (p, id) => p.$eval(P(id), (panel) => {
  const t0 = performance.now();
  panel.querySelector(".db-pb").dispatchEvent(new CustomEvent("dash:repaint", { bubbles: true }));
  void panel.getBoundingClientRect(); void document.body.offsetHeight;
  return performance.now() - t0;
});
/** ロットを押してから、そのロットに選んだ印が付き、配置を測り終えるまでの時間（ms）。印が後の枠で付く作りなら、付くまで待つ */
const pickMs = (p, id, key) => p.$eval(P(id), (panel, k) => new Promise((done) => {
  const t0 = performance.now(), bead = panel.querySelector(`.lg-lot[data-lg-lot="${CSS.escape(k)}"] .lg-bead`);
  bead.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  const has = () => !!document.querySelector(`${"#dashGrid"} .lg-lot.is-pick[data-lg-lot="${CSS.escape(k)}"]`);
  void document.body.offsetHeight;
  if (has()) return done(performance.now() - t0);
  const wait = () => (has() ? done(performance.now() - t0) : requestAnimationFrame(wait));
  requestAnimationFrame(wait);
}), key);

/* ---- 何本も選んだときの札の畳み（版 3.154.1。作った後の採点 2026-12-lotux の残りの 3 点） ----
   下の段の札（.lg-pick.is-set の .lg-mem・印 .lg-more）と工程表の頭（.lg-tset の .lg-ttab・送る口 .lg-tstep）を、どちらも同じ物差しで見る:
   a. 札の中身（× も）が札の枠の内（縁と内の余白の内側）に収まる（狭いパネルで × が枠に詰まった）
   b. 出す札は今の 1 本（is-on）を含む続いた並びで、隠した札があれば印（＋n の数 ＝ 隠した本数・‹ i／n ›）を出す。
      並びの両隣の隠した札を 1 本出すと段が溢れる（＝入るだけ出している。全幅で 1 本と ＋23 に畳んで空きを残した）
   c. 送る口 ‹ › は 24×24px 以上で、字と地のコントラスト 4.5 以上（小さく薄かった）
   f. 段の入力欄（探す欄）に打った字が欄の内に収まる（詰めた欄で字の終わりが切れた） */
async function foldCheck(p, label) {
  const r = await p.evaluate((ids) => {
    const vis = (e) => !!e && !e.closest("[hidden]") && e.getBoundingClientRect().width > 0;
    // 箱の中身が内の余白の内側に収まらない（横・縦）か、中身が箱の幅を越える
    const spill = (x) => {
      if (!vis(x)) return false;
      const b = x.getBoundingClientRect(), cs = getComputedStyle(x), px = (k) => parseFloat(cs[k]) || 0;
      const L = b.left + px("borderLeftWidth") + px("paddingLeft"), R = b.right - px("borderRightWidth") - px("paddingRight");
      const T = b.top + px("borderTopWidth"), B = b.bottom - px("borderBottomWidth");
      return x.scrollWidth > x.clientWidth + 1 || [...x.children].filter(vis).some((c) => { const q = c.getBoundingClientRect(); return q.left < L - 0.5 || q.right > R + 0.5 || q.top < T - 0.5 || q.bottom > B + 0.5; });
    };
    const rgb = (c) => (String(c).match(/[\d.]+/g) || [0, 0, 0]).slice(0, 3).map(Number);
    const lum = (c) => { const [r, g, b] = rgb(c).map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
    const bg = (e) => { for (let x = e; x; x = x.parentElement) { const c = getComputedStyle(x).backgroundColor; if (c && !/rgba\(.*,\s*0\)$/.test(c) && c !== "transparent") return c; } return "rgb(255,255,255)"; };
    const contrast = (e) => { const a = lum(getComputedStyle(e).color), b = lum(bg(e)); return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05); };
    const groups = [
      { name: "下の段", row: document.querySelector(`${ids[0]} .og-foot`), box: document.querySelector(`${ids[0]} .og-foot .lg-pick.is-set`), mem: ".lg-mem", more: ".lg-more" },
      { name: "工程表の頭", row: document.querySelector(`${ids[1]} .lg-thead`), box: document.querySelector(`${ids[1]} .lg-tset`), mem: ".lg-ttab", more: ".lg-tstep" }];
    const out = {};
    for (const g of groups) {
      if (!g.box) { out[g.name] = { box: false }; continue; }
      const mems = [...g.box.querySelectorAll(g.mem)], on = mems.findIndex((x) => x.classList.contains("is-on")), shown = mems.map(vis);
      const idx = shown.map((v, i) => (v ? i : -1)).filter((i) => i >= 0), hid = mems.length - idx.length, more = g.box.querySelector(g.more);
      const bad = () => spill(g.row) || spill(g.box) || [...g.box.querySelectorAll(g.mem)].some(spill);
      // 並びの両隣の隠した札を 1 本ずつ出してみて、溢れないなら「まだ入る」
      const room = [idx[0] - 1, idx[idx.length - 1] + 1].filter((i) => i >= 0 && i < mems.length && !shown[i]).filter((i) => {
        mems[i].hidden = false; const fits = !bad(); mems[i].hidden = true; return fits;
      });
      const o = { box: true, fit: !bad(), on: on >= 0 && shown[on], run: idx.length > 0 && idx[idx.length - 1] - idx[0] + 1 === idx.length,
        mark: hid ? vis(more) && (g.mem !== ".lg-mem" || (more.textContent.match(/\d+/) || [""])[0] === String(hid)) : !vis(more), full: !room.length };
      if (g.more === ".lg-tstep" && vis(more)) {
        o.go = [...more.querySelectorAll(".lg-tgo")].map((b) => { const q = b.getBoundingClientRect(); return { w: +q.width.toFixed(1), h: +q.height.toFixed(1), c: +contrast(b).toFixed(2) }; });
        o.goOk = o.go.length === 2 && o.go.every((x) => x.w >= 24 && x.h >= 24 && x.c >= 4.5);
      }
      o.n = `${idx.length}／${mems.length}`;
      // d. 描いた数の口の添え字（「始まった順に」など）は、札を 1 本まで間引いても入らないときだけ畳む（先に畳むと、どの順の前から描いたかが消える）
      const sh = g.row.querySelector(".lg-shown");
      if (g.mem === ".lg-mem" && sh) {
        if (!sh.classList.contains("is-short")) o.word = true;
        else {     // 畳んだ添え字を戻し、札を今の 1 本だけにしても溢れるか（探す欄を先に詰めてある）
          const was = mems.map((x) => x.hidden), find = g.row.querySelector(".lg-find");
          mems.forEach((x, i) => { x.hidden = i !== on; }); sh.classList.remove("is-short");
          o.word = bad() && !!find && find.classList.contains("is-short");
          sh.classList.add("is-short"); mems.forEach((x, i) => { x.hidden = was[i]; });
        }
      }
      // f. 段の入力欄（探す欄）に打った字が欄の内に収まる（詰めた欄で字の終わりが切れた。作った後の採点 2026-12-lotfold の 3 回目）
      o.typed = [...g.row.querySelectorAll("input")].filter(vis).map((x) => ({ v: x.value, sw: x.scrollWidth, cw: x.clientWidth }));
      o.typedOk = o.typed.every((x) => x.sw <= x.cw);
      out[g.name] = o;
    }
    return out;
  }, [P("lot"), P("lotst")]);
  for (const [name, o] of Object.entries(r)) {
    check(`${label} 10a. ${name}の札の中身（× も）が札の枠の内に収まる`, o.box && o.fit, o);
    check(`${label} 10b. ${name}の札は今の 1 本を含む続いた並びで入るだけ出し（${o.n}）、隠した札は印（数 ＝ 隠した本数）で見せる`, o.box && o.on && o.run && o.mark && o.full, o);
    if (o.typed && o.typed.length) check(`${label} 10f. ${name}の入力欄に打った字（${o.typed.map((x) => x.v).join("・")}）が欄の内に収まる`, o.typedOk, o.typed);
    if ("word" in o) check(`${label} 10d. ${name}の描いた数の口の添え字（〜順に）は、札を 1 本まで間引き探す欄を詰めても入らないときだけ畳む（${o.n}）`, o.word, o);
    if (o.go || name === "工程表の頭") check(`${label} 10c. ${name}の送る口 ‹ › は 24×24px 以上・コントラスト 4.5 以上`, !o.go || o.goOk, o.go);
  }
}

/** e. 下の段の ＋n は押せる口で、押すと隠した札のロットの一覧が開く（一覧の札 ＝ 隠した札。押すとその 1 本に絞る）。
    前は押せない印で、残りのロットへは工程表の頭の › を何度も押すしかなかった（作った後の採点 2026-12-lotfold の 2 回目） */
async function moreList(p, label) {
  const more = await p.$(`${P("lot")} .og-foot .lg-more:not([hidden])`);
  if (!more) return;
  const hid = await p.$$eval(`${P("lot")} .og-foot .lg-mem[hidden]`, (xs) => xs.map((x) => x.dataset.lgOne));
  await more.click(); await sleep(300);
  const got = await p.evaluate((id) => {
    const r = document.querySelector(`${id} .lg-rest`), box = document.querySelector(id).getBoundingClientRect();
    if (!r) return null;
    const q = r.getBoundingClientRect();
    return { keys: [...r.querySelectorAll("[data-lg-one]")].map((x) => x.dataset.lgOne), inside: q.left >= box.left - 0.5 && q.right <= box.right + 0.5 && q.top >= box.top - 0.5 };
  }, P("lot"));
  check(`${label} 10e. 下の段の ＋n を押すと、隠した札のロットの一覧（${hid.length} 本）がパネルの中に開く`,
    !!got && got.inside && JSON.stringify(got.keys) === JSON.stringify(hid), got && { n: got.keys.length, inside: got.inside });
  if (got && got.keys.length) {
    const want = got.keys[got.keys.length - 1];
    await (await p.$$(`${P("lot")} .lg-rest [data-lg-one]`)).pop().click(); await sleep(500);
    const now = await p.evaluate((id) => [...document.querySelectorAll(`${id} .lg-lot.is-pick`)].map((g) => g.dataset.lgLot), P("lot"));
    check(`${label} 10e. 一覧のロットを押すと、その 1 本に絞る`, now.length === 1 && now[0] === want, now.length);
  }
}

const app = await launch();
const errors = [];
try {
  for (const [vi, view] of VIEWS.entries()) {
    const tag = `${view.width}x${view.height}`;
    const p = await app.newPage("light", view, { screen: "dash" });
    p.on("pageerror", (e) => errors.push(`${tag}: ${e.message}`));
    await waitDash(p);
    await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT); await settle(p);
    const a = await answer(p, "lot");
    check(`${tag} 答えがロットの流れ（ロットあり）`, a && a.kind === "lotgantt" && (a.lots || []).length > 0, a && [a.kind, a.error]);
    if (!a || !a.lots) { await p.close(); continue; }
    // 2. 横の位置
    const xc = await xCheck(p, "lot");
    check(`${tag} 2. どの棒も左右の端が時刻から計算した位置と 1px 以内（${xc.n} 本）`, xc.n > 20 && !xc.ng.length, xc.ng.slice(0, 6));
    // 10. 狭い所の字（作った後の採点 2026-12-lotux）: 拡大した図の ×n の字は互いに重ならず図の右の端を越えない。
    //     狭いパネルでロットを選んだ後、下の段の札の名と × は切れず（凡例から先に外す）、描いた数の口はパネルの中。右の工程表の頭の行は入る
    {
      const pl = await p.$eval(`${P("lot")} .lg-svg`, (svg) => { const r = svg.querySelector(".lg-plot"), b = svg.getBoundingClientRect(); return { x: b.left + +r.getAttribute("x"), w: +r.getAttribute("width"), y: b.top + 20 }; });
      await p.mouse.move(pl.x + pl.w * 0.3, pl.y); await p.mouse.down(); await p.mouse.move(pl.x + pl.w * 0.45, pl.y, { steps: 4 }); await p.mouse.move(pl.x + pl.w * 0.6, pl.y, { steps: 4 }); await p.mouse.up(); await sleep(500);
      const nb = await p.$eval(`${P("lot")} .lg-svg`, (svg) => {
        const r = svg.querySelector(".lg-plot"), XR = svg.getBoundingClientRect().left + +r.getAttribute("x") + +r.getAttribute("width");
        const seen = new Set(), ns = [...svg.querySelectorAll(".lg-n")].map((e) => e.getBoundingClientRect()).filter((b) => { const k = `${b.left.toFixed(1)}|${b.top.toFixed(1)}`; return !seen.has(k) && seen.add(k); });
        const ov = []; ns.forEach((a, i) => ns.slice(i + 1).forEach((b) => { const w = Math.min(a.right, b.right) - Math.max(a.left, b.left), h = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top); if (w > 0.5 && h > 2.5) ov.push([Math.round(a.left), Math.round(a.top), Math.round(b.top), +h.toFixed(1)]); }));
        return { n: ns.length, ov, out: ns.filter((b) => b.right > XR + 0.5).length, zoomed: !!document.querySelector("[data-lg-unzoom]") };
      });
      check(`${tag} 10. 拡大した図の ×n の字（${nb.n} 個）は互いに重ならず（字の箱の上下 2px まで）、図の右の端を越えない`, nb.zoomed && nb.n > 0 && !nb.ov.length && !nb.out, nb);
      if (nb.zoomed) { await p.click(`${P("lot")} [data-lg-unzoom]`); await sleep(400); }   // 拡大はパネルごとに残るので、元の範囲に戻してから次へ
      const w = view.width >= 1600 ? 4 : 6;
      await p.evaluate((l) => Dashboard._setLayout(l), { rows: 8, panels: [{ ...PANEL, w, h: 5 }, { ...PANEL, id: "lotst", x: w, w: 12 - w, h: 5, ops: { keys: KEYS, view: "steps" } }] }); await settle(p);
      const last = (await p.$$(`${P("lot")} .lg-lot .lg-bead`)).pop();   // キーに区切りの字があるので、選び方の字でなく要素で押す
      await last.click(); await sleep(600);
      const ft = await p.evaluate((ids) => {
        const box = document.querySelector(ids[0]), pr = box.getBoundingClientRect(), pill = box.querySelector(".og-foot .lg-pick"), sh = box.querySelector("[data-lg-shown]");
        const inside = (e, o) => { if (!e) return false; const r = e.getBoundingClientRect(), q = o.getBoundingClientRect(); return r.width > 0 && r.left >= q.left - 0.5 && r.right <= q.right + 0.5; };
        const th = document.querySelector(`${ids[1]} .lg-thead`), sp = document.querySelector(ids[1]).getBoundingClientRect();
        return { pill: !!pill, name: inside(pill && pill.querySelector("b"), pill), x: inside(pill && pill.querySelector("[data-lg-unpick]"), pill),
          shown: !sh || sh.getBoundingClientRect().right <= pr.right + 0.5, head: !!th && th.scrollWidth <= th.clientWidth + 1 && th.getBoundingClientRect().right <= sp.right + 0.5,
          name2: !!th && inside(th.querySelector(".lg-tname"), th) };
      }, [P("lot"), P("lotst")]);
      check(`${tag} 10. 狭いパネルで選んだ後、下の段の札の名と × が切れず、描いた数の口がパネルの中。右の工程表の頭の行が入る`, Object.values(ft).every(Boolean), ft);
      await p.keyboard.press("Escape"); await sleep(200);
      // まとめた棒（×n）を押して何本も選んだとき: 下の段の札の × と、工程表の頭の表に出している 1 本の札が切れない
      const bat = (await p.$$(`${P("lot")} .lg-bead[data-lg-at]`)).pop();   // まとめた棒はロットごとに同じ所に描くので、上に描いた（後の）1 本を押す
      if (bat) { await bat.click(); await sleep(600); }
      const fb = await p.evaluate((ids) => {
        const box = document.querySelector(ids[0]), pill = box.querySelector(".og-foot .lg-pick.is-set"), th = document.querySelector(`${ids[1]} .lg-thead`), sp = document.querySelector(ids[1]).getBoundingClientRect();
        const inside = (e, o) => { if (!e) return false; const r = e.getBoundingClientRect(), q = o.getBoundingClientRect(); return r.width > 0 && r.left >= q.left - 0.5 && r.right <= q.right + 0.5; };
        return { set: !!pill, x: !!pill && inside(pill.querySelector("[data-lg-unpick]"), pill) && pill.scrollWidth <= pill.clientWidth + 1,
          on: !!th && inside(th.querySelector(".lg-ttab.is-on"), th), head: !!th && th.scrollWidth <= th.clientWidth + 1 && th.getBoundingClientRect().right <= sp.right + 0.5 };
      }, [P("lot"), P("lotst")]);
      check(`${tag} 10. まとめた棒を押して何本も選んだ後、下の段の札の × と、工程表の頭の表に出しているロットの札が切れない`, !!bat && Object.values(fb).every(Boolean), fb);
      await p.keyboard.press("Escape"); await sleep(200);
      // 探して何十本も当たったとき: 畳んだ札は印（下の段は ＋n、工程表の頭は ‹ i/n ›）で見せ、頭の › で組を保ったまま表のロットを替えられる
      await p.fill(`${P("lot")} .lg-find`, "K26-12"); await p.press(`${P("lot")} .lg-find`, "Enter"); await sleep(600);
      const many = () => p.evaluate((ids) => {
        const box = document.querySelector(ids[0]), th = document.querySelector(`${ids[1]} .lg-thead`), vis = (e) => !!e && !e.closest("[hidden]") && e.getBoundingClientRect().width > 0;
        const mems = [...box.querySelectorAll(".og-foot .lg-mem")], tabs = th ? [...th.querySelectorAll(".lg-tset > .lg-ttab")] : [];
        return { n: Dashboard._state ? (document.querySelector(`${ids[0]} .og-foot .lg-pick b`)?.textContent || "") : "", folded: mems.some((x) => !vis(x)), more: vis(box.querySelector(".og-foot .lg-more")),
          tfolded: tabs.some((x) => !vis(x)), step: vis(th && th.querySelector(".lg-tstep")), lot: th?.querySelector(".lg-tname b")?.textContent || "" };
      }, [P("lot"), P("lotst")]);
      const m1 = await many();
      const nxt = await p.$(`${P("lotst")} .lg-tstep .lg-tgo:last-child`);
      if (nxt && m1.step) { await nxt.click(); await sleep(500); }
      const m2 = await many();
      check(`${tag} 10. 探して何本も当たったとき、畳んだ札は印で見せ（下の段 ＋n・頭 ‹ i/n ›）、頭の › で組を保ったまま表のロットが替わる`,
        (!m1.folded || m1.more) && (!m1.tfolded || (m1.step && m2.lot !== m1.lot && m2.n === m1.n)) && (m1.folded || m1.tfolded), [m1, m2]);
      await foldCheck(p, `${tag} 狭いパネル`);
      await moreList(p, `${tag} 狭いパネル`);
      await p.keyboard.press("Escape"); await sleep(200); await p.keyboard.press("Escape"); await sleep(200);
      // 描いていないロットの一覧の字（LT も）は 11px 以上
      await p.evaluate((l) => Dashboard._setLayout(l), { rows: 8, panels: [{ ...PANEL, w: 3, h: 5 }] }); await settle(p);
      const sh = await p.$(`${P("lot")} [data-lg-shown]`);
      if (sh) { await sh.click(); await sleep(400); }
      const small = await p.$$eval(".lg-rest *", (xs) => xs.filter((x) => [...x.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())).map((x) => [x.textContent.trim().slice(0, 12), parseFloat(getComputedStyle(x).fontSize)]).filter((x) => x[1] < 11));
      check(`${tag} 10. 描いていないロットの一覧の字は 11px 以上`, !!sh && !small.length, small.slice(0, 4));
      await p.keyboard.press("Escape"); await sleep(200);
      // 全幅のパネル（上下に並べる）で同じく探す: 札は入るだけ出す（1 本と ＋n に畳んで空きを残さない）
      await p.evaluate((l) => Dashboard._setLayout(l), { rows: 8, panels: [{ ...PANEL, w: 12, h: 5 }, { ...PANEL, id: "lotst", y: 5, w: 12, h: 3, ops: { keys: KEYS, view: "steps" } }] }); await settle(p);
      await p.fill(`${P("lot")} .lg-find`, "K26-12"); await p.press(`${P("lot")} .lg-find`, "Enter"); await sleep(600);
      await foldCheck(p, `${tag} 全幅のパネル`);
      await moreList(p, `${tag} 全幅のパネル`);
      await p.keyboard.press("Escape"); await sleep(200);
      await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT); await settle(p);
    }
    if (vi === 0) {
      // 3. 色（隣の鋳造の色の差）
      const castFill = await p.$$eval(`${P("lot")} .lg-lot`, (gs) => gs.map((g) => [g.dataset.lgLot.split("\u001f")[0], g.querySelector(".lg-bead")?.getAttribute("fill") || ""]));
      const fillOf = new Map(castFill.filter((x) => x[1]));
      const casts = [...fillOf.keys()].sort(natural);
      const worst = { n: [99, ""], p: [99, ""], d: [99, ""] };
      casts.slice(1).forEach((c, i) => {
        const x = rgbOf(fillOf.get(casts[i])), y = rgbOf(fillOf.get(c));
        for (const t of ["n", "p", "d"]) { const v = de00(lab(sim(x, t)), lab(sim(y, t))); if (v < worst[t][0]) worst[t] = [+v.toFixed(1), `${casts[i]}→${c}`]; }
      });
      check(`${tag} 3. 隣の鋳造の色の差（CIEDE2000）が、ふつう・P 型・D 型のどれでも ${DE_MIN} 以上`, casts.length > 3 && ["n", "p", "d"].every((t) => worst[t][0] >= DE_MIN), worst);
      // 4. 触れ方
      const hasRule = await p.evaluate(() => [...document.styleSheets].some((s) => { try { return [...s.cssRules].some((r) => /:has\([^)]*lg-lot[^)]*:hover/.test(r.cssText)); } catch { return false; } }));
      check(`${tag} 4. 触れ方を :has() の決まりで見ない（親で受ける 1 つの仕組み）`, !hasRule, hasRule);
      const titles = await p.$$eval(`${P("lot")} .lg-svg title`, (xs) => xs.length);
      check(`${tag} 4. 図に SVG の <title> を持たない（説明は HTML の 1 つ）`, titles === 0, titles);
      const keys = await p.$$eval(`${P("lot")} .lg-lot`, (gs) => gs.map((g) => g.dataset.lgLot));
      const beadBox = async (k) => { const el = await p.$(`${P("lot")} .lg-lot[data-lg-lot="${k}"] .lg-bead`); return el ? el.boundingBox() : null; };
      const b1 = await beadBox(keys[0]), b2 = await beadBox(keys[Math.floor(keys.length / 2)]);
      await p.mouse.move(b1.x + b1.width / 2, b1.y + b1.height / 2); await sleep(250);
      const tip = () => p.evaluate(() => { const ts = [...document.querySelectorAll(".lg-tip")], vis = ts.filter((t) => !t.hidden && getComputedStyle(t).display !== "none" && getComputedStyle(t).visibility !== "hidden" && t.getBoundingClientRect().width > 0);
        const r = vis[0] && vis[0].getBoundingClientRect(); return { n: ts.length, vis: vis.length, text: vis[0] ? vis[0].textContent : "", r: r && { l: r.left, t: r.top, r: r.right, b: r.bottom }, vw: innerWidth, vh: innerHeight }; });
      const op = (k) => p.$$eval(`${P("lot")} .lg-lot`, (gs, kk) => gs.map((g) => [g.dataset.lgLot === kk, +getComputedStyle(g).opacity]), k);
      const o1 = await op(keys[0]), t1 = await tip(), l1 = a.lots.find((l) => l.key === keys[0]);
      check(`${tag} 4. 触れたロットだけ濃く、ほかは薄い`, o1.filter((x) => x[0]).every((x) => x[1] > 0.9) && o1.filter((x) => !x[0]).every((x) => x[1] < 0.5), o1.slice(0, 4));
      const near = (t, bx) => t.r && Math.min(Math.abs(t.r.l - bx.x), Math.abs(t.r.r - bx.x), Math.abs(t.r.t - bx.y), Math.abs(t.r.b - bx.y)) <= 40 + bx.height;
      check(`${tag} 4. 触れると HTML の説明が 1 つ出る（そのロットのキー・指の近く・画面の中）`, t1.n === 1 && t1.vis === 1 && l1.parts.every((x) => t1.text.includes(x)) && near(t1, b1) && t1.r.l >= 0 && t1.r.r <= t1.vw && t1.r.b <= t1.vh, t1);
      await p.mouse.move(b2.x + b2.width / 2, b2.y + b2.height / 2); await sleep(250);
      const t2 = await tip(), l2 = a.lots.find((l) => l.key === keys[Math.floor(keys.length / 2)]);
      check(`${tag} 4. ほかの棒に移ると説明の中身が替わる（説明は 1 つのまま）`, t2.n === 1 && t2.vis === 1 && t2.text !== t1.text && l2.parts.every((x) => t2.text.includes(x)), t2);
      await p.mouse.move(5, 5); await sleep(250);
      const t3 = await tip();
      check(`${tag} 4. 図から出ると説明が消える`, t3.vis === 0, t3);
      // 5. キーボード
      const roles = await p.$$eval(`${P("lot")} .lg-lot`, (gs) => gs.map((g) => [g.getAttribute("role"), g.getAttribute("aria-label") || "", g.getAttribute("tabindex")]));
      const labelOk = roles.every((r, i) => { const l = a.lots.find((x) => x.key === keys[i]); return r[0] === "button" && l && l.parts.every((x) => r[1].includes(x)) && /LT/.test(r[1]); });
      check(`${tag} 5. ロットは role="button" で、名前にキーの組と LT`, labelOk, roles.slice(0, 3));
      check(`${tag} 5. Tab で入るのは 1 本だけ（ほかは tabindex=-1）`, roles.filter((r) => r[2] === "0").length === 1 && roles.filter((r) => r[2] === "-1").length === roles.length - 1, roles.map((r) => r[2]).slice(0, 8));
      const order = a.lots.map((l) => l.key).filter((k) => keys.includes(k));
      await p.focus(`${P("lot")} .lg-lot[data-lg-lot="${order[0]}"]`).catch(() => {});
      await p.keyboard.press("Enter"); await sleep(300);
      const e1 = await picks(p, "lot");
      await p.keyboard.press("ArrowDown"); await sleep(300);
      const d1 = await picks(p, "lot"), f1 = await p.evaluate(() => document.activeElement?.dataset?.lgLot || "");
      await p.keyboard.press("ArrowUp"); await sleep(300);
      const u1 = await picks(p, "lot"), f2 = await p.evaluate(() => document.activeElement?.dataset?.lgLot || "");
      check(`${tag} 5. Enter で選び、↓ で次・↑ で前のロットを選んでそこへ移る（描いた順）`, e1.join() === order[0] && d1.join() === order[1] && f1 === order[1] && u1.join() === order[0] && f2 === order[0], [e1, d1, f1, u1, f2, order.slice(0, 2)]);
      // 6. 選びを残す
      const keep = order[2];
      await p.click(`${P("lot")} .lg-lot[data-lg-lot="${keep}"] .lg-bead`); await sleep(300);
      await p.evaluate((l) => Dashboard._setLayout(l), { ...LAYOUT, panels: LAYOUT.panels.map((x) => ({ ...x, period: { ...x.period, n: 5 } })) }); await settle(p);
      check(`${tag} 6. 期間を替えても選んだロットが残る`, (await picks(p, "lot")).join() === keep, await picks(p, "lot"));
      await p.reload(); await waitDash(p);
      await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT); await settle(p);
      check(`${tag} 6. 頁を読み直しても選んだロットが残る`, (await picks(p, "lot")).join() === keep, await picks(p, "lot"));
      await p.keyboard.press("Escape"); await sleep(300);
      // 7. 拡大
      const plot = await p.$eval(`${P("lot")} .lg-svg`, (svg) => { const r = svg.querySelector(".lg-plot"), b = svg.getBoundingClientRect(); return r ? { x: +r.getAttribute("x"), w: +r.getAttribute("width"), left: b.left, top: b.top } : null; });
      check(`${tag} 7. 時刻の軸に、なぞって拡大する所がある`, !!plot, plot);
      if (plot) {
        const before = await xCheck(p, "lot"), xa = plot.x + plot.w * 0.25, xb = plot.x + plot.w * 0.75, y = plot.top + 20;
        await p.mouse.move(plot.left + xa, y); await p.mouse.down(); await p.mouse.move(plot.left + (xa + xb) / 2, y, { steps: 4 }); await p.mouse.move(plot.left + xb, y, { steps: 4 }); await p.mouse.up(); await sleep(500);
        const z = await xCheck(p, "lot");
        check(`${tag} 7. なぞった範囲が図の幅いっぱいになる（1 日の幅 ${before.pxDay?.toFixed(1)} → ${z.pxDay?.toFixed(1)}px・棒の位置は 1px 以内）`,
          z.pxDay && Math.abs(z.pxDay / before.pxDay - plot.w / (xb - xa)) < 0.06 && !z.ng.length, [before.pxDay, z.pxDay, z.ng.slice(0, 4)]);
        await p.mouse.move(plot.left + plot.x + plot.w / 2, y); await p.mouse.wheel(0, -300); await sleep(500);
        const w = await xCheck(p, "lot");
        check(`${tag} 7. ホイールで拡大する（1 日の幅が広がる）`, w.pxDay > z.pxDay * 1.1 && !w.ng.length, [z.pxDay, w.pxDay, w.ng.slice(0, 3)]);
        await p.mouse.dblclick(plot.left + plot.x + plot.w / 2, y); await sleep(500);
        const r = await xCheck(p, "lot");
        check(`${tag} 7. ダブルクリックで元の範囲に戻る`, Math.abs(r.pxDay - before.pxDay) < 0.5, [before.pxDay, r.pxDay]);
      }
      // 7. ほか n ロットの一覧（狭いパネル）
      await p.evaluate((l) => Dashboard._setLayout(l), { rows: 8, panels: [{ ...PANEL, w: 3, h: 3 }] }); await settle(p);
      const shown = await p.$eval(`${P("lot")}`, (x) => x.querySelector("[data-lg-shown]")?.dataset.lgShown || "");
      const drawnKeys = await p.$$eval(`${P("lot")} .lg-lot`, (gs) => gs.map((g) => g.dataset.lgLot));
      if (shown) await p.click(`${P("lot")} [data-lg-shown]`); await sleep(400);
      const list = await p.$$eval(".lg-rest [data-lg-one], .lg-rest [data-lg-rest]", (xs) => xs.map((x) => x.dataset.lgOne || x.dataset.lgRest));
      const rest = a.lots.map((l) => l.key).filter((k) => !drawnKeys.includes(k));
      check(`${tag} 7. 「ほか n ロット」を押すと、描いていないロットの一覧が出る（${rest.length} 本）`, !!shown && list.length === rest.length && rest.every((k) => list.includes(k)), [shown, list.length, rest.length]);
      if (list.length) { await p.click(`.lg-rest [data-lg-one="${list[0]}"], .lg-rest [data-lg-rest="${list[0]}"]`); await sleep(500); }
      check(`${tag} 7. 一覧のロットを押すと、そのロットを選んで描く`, list.length > 0 && (await picks(p, "lot")).join() === list[0], [await picks(p, "lot"), list[0]]);
      await p.keyboard.press("Escape"); await sleep(300);
      // 8. 工程の軸（設備グループの組「工程別」）
      await p.evaluate((l) => Dashboard._setLayout(l), { rows: 8, panels: [{ ...PANEL, ops: { keys: KEYS, lane: "egroup", laneSet: "工程別" } }] }); await settle(p);
      const pg = await p.$eval(P("lot"), (x) => {
        // 「焼鈍」のレーンの中の設備ごとの帯: 帯の名（.lg-bandn）と帯の縦の線（.lg-bandk。帯の上〜下）。レーンの棒の真ん中が、その棒の作業の設備の帯の中にあるか
        const names = [...x.querySelectorAll(".og-name")].map((t) => t.firstChild.textContent), at = names.indexOf("焼鈍");
        const r = at >= 0 && x.querySelectorAll(".lg-lane")[at].getBoundingClientRect();
        const ks = [...x.querySelectorAll(".lg-bandk")].map((k) => k.getBoundingClientRect());
        const bands = [...x.querySelectorAll(".lg-bandn")].map((t, i) => { const c = t.getBoundingClientRect(); return [t.textContent, (c.top + c.bottom) / 2, ks[i] ? ks[i].top - 2 : NaN, ks[i] ? ks[i].bottom + 2 : NaN]; });
        const d = Dashboard._state().answers.lot, eqOf = (b) => { const l = d.lots.find((v) => v.key === b.closest(".lg-lot").dataset.lgLot); return d.equips[l.steps[+b.dataset.lgK][2]].name; };
        const beads = r ? [...x.querySelectorAll(".lg-bead")].filter((b) => { const c = b.getBoundingClientRect(); return c.top >= r.top - 1 && c.bottom <= r.bottom + 1; }) : [];
        const wrong = beads.filter((b) => { const c = b.getBoundingClientRect(), y = (c.top + c.bottom) / 2, band = bands.find((v) => v[0] === eqOf(b)); return !band || !(y >= band[2] && y <= band[3]); });
        const inLane = r && bands.every(([, y]) => y >= r.top && y <= r.bottom);
        return { names, bands: bands.map((b) => b[0]), beads: beads.length, wrong: wrong.length, inLane };
      });
      const a8 = await answer(p, "lot");
      const viaAnf = a8.lots.filter((l) => l.steps.some((s) => a8.equips[s[2]].name === "ANF")).length, viaCal = a8.lots.filter((l) => l.steps.some((s) => a8.equips[s[2]].name === "CAL")).length;
      check(`${tag} 8. 工程別では ANF と CAL が 1 つのレーン「焼鈍」（ほかの設備は自分のレーン）`, pg.names.includes("焼鈍") && !pg.names.includes("ANF") && !pg.names.includes("CAL") && pg.names.includes("HOT") && viaAnf > 0 && viaCal > 0, [pg.names, viaAnf, viaCal]);
      check(`${tag} 8. 工程のレーンの中を設備ごとの帯に分け、帯に設備名（ANF・CAL）。レーンの棒 ${pg.beads} 本がどれも自分の設備の帯にある`,
        pg.bands.join() === "ANF,CAL" && pg.inLane && pg.beads > 0 && !pg.wrong, pg);
      await p.click("[data-db-editmode]"); await sleep(300);
      await p.click(`${P("lot")} [data-db-edit]`); await p.waitForSelector("#deFields .pv-f"); await settle(p);
      const lane = await p.$$eval("#dbEditor [data-de-olane] option, #dbEditor input[data-de-olane]", (xs) => xs.map((x) => x.textContent || x.value));
      check(`${tag} 8. 組む所で縦の軸を「設備」と設備グループの組（工程別）で替えられる`, lane.some((t) => t.includes("設備")) && lane.some((t) => t.includes("工程別")), lane);
      await p.click("[data-de-cancel]").catch(() => {}); await sleep(300);
      // 1. 速さ（500 ロット）
      await p.evaluate((l) => Dashboard._setLayout(l), LAYOUT); await settle(p);
      await grow500(p, ["lot", "lotel"]);
      const first = []; for (let i = 0; i < 3; i++) first.push(await paintMs(p, "lot"));
      await paintMs(p, "lotel");
      check(`${tag} 1. 500 ロットの初めの描きが 300ms 以内（${median(first).toFixed(0)}ms）`, median(first) <= 300, first.map((x) => +x.toFixed(0)));
      // 初めに選ぶと、図の下に工程表の引き出しが出て図の高さが替わる（組み直す: 初めの描きと同じ 300ms 以内）。その後の選び替えは引き出しの高さが同じなので組み直さない
      const ks = await p.$$eval(`${P("lot")} .lg-lot`, (gs) => gs.map((g) => g.dataset.lgLot)), sel = [];
      const open = await pickMs(p, "lot", ks[1]); await sleep(200);
      check(`${tag} 1. 500 ロットで初めに選ぶ（工程表の引き出しを出して図を組み直す）のが 300ms 以内（${open.toFixed(0)}ms）`, open <= 300, open);
      const svg0 = await p.evaluate(() => { window.__lgSvg = document.querySelector('#dashGrid .db-p[data-id="lot"] .lg-svg'); return !!window.__lgSvg; });
      for (const k of [ks[3], ks[9], ks[15]]) sel.push(await pickMs(p, "lot", k));
      check(`${tag} 1. 500 ロットで選んでから 50ms 以内（${median(sel).toFixed(0)}ms）`, median(sel) <= 50, sel.map((x) => +x.toFixed(0)));
      const same = await p.evaluate(() => window.__lgSvg && window.__lgSvg.isConnected);
      check(`${tag} 1. 選び替えるときは図を作り直さない（同じ図の要素のまま印だけ替える）`, svg0 && same, same);
      await p.keyboard.press("Escape"); await sleep(200);
    }
    await p.close();
  }
  check("9. 頁の誤りが無い", !errors.length, errors.slice(0, 5));
} finally {
  await app.close();
}
console.log(fails.length ? `\nNG ${fails.length} 件` : "\n全部合いました");
process.exit(fails.length ? 1 : 0);
