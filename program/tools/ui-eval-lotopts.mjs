// 評価関数（開発用。版 3.162.0。利用者の要望 2026-12-15）: ダッシュボードの「ロットの流れ」（lotgantt）の 3 つの選び。形は採点 2026-12-lotopts。
//   (1) 作業開始・終了の列を、日付と時刻の列（利用者が作った計算列も）から選べる  (2) 待ちの糸を滑らかにする形（ops.thread = "curve"）
//   (3) 多くて出し切れないときに、スクロールで全部を描く形（ops.fit = "all"）
//   node program/tools/ui-eval-lotopts.mjs [1728x1152,1536x864,1280x720]
// 場面は工程を流れるロットを足した形（この本が TPA_UI_FLOW=1 を付けて開発用サーバーを起こす）。計算列は ui-harness.mjs の LOT_MANY_CALC と同じ 3 つ。
// 答え（人が場面から決めた）: 日付と時刻の列は BOX実績_作業開始_日付・BOX実績_作業終了_日付・…_年月日時分秒（数の 14 桁）と、計算列の
// 炉入れ時刻（日付 ＋ 空白 ＋ 時刻）・炉入れ番号時刻（14 桁の数）。日付だけ（作業日・炉出し日）・時刻だけ（開始）・字（作業区分）は入らない。
// 1. 組む所の作業開始・作業終了の候補 ＝ 上の答えの列（元の列と計算列〈ƒx〉に分けて）。日時と読めない列を選んだ形は「（日時と読めません）」で残す
// 2. 作業開始に計算列の炉入れ時刻（日付 ＋ 時刻の字）を選ぶと、既定（作業開始の日付の列）と同じロットを同じ最初の作業開始（分まで）で描く。
//    炉入れ番号時刻（年月日時分秒の数。焼鈍炉 ANF の形の設備だけが持つ）を選ぶと、ANF の作業を既定と同じ作業開始で描く。
//    設備の稼働のガント（同じ選ぶ欄）でも、作業開始に炉入れ時刻を選ぶと、答えの作業開始の列が炉入れ時刻になり、どの棒の作業開始も（分まで）既定の
//    棒のどれかと同じ（計算列は分までなので、秒だけ違う 2 つの作業は 1 回の作業にまとまることがある）
// 3. 滑らかな糸: 糸はどれも 3 次の曲線で、両端で水平（制御点の y が端の y）。曲線の真ん中（t ＝ 0.5）は長い待ちの ▲ の真ん中と同じ点
//    （▲ は糸の上に乗る）。直線の形（既定）は曲線を描かない
// 4. スクロールで全部: 答えの全ロットを描く・図が縦に送れて横には送れない・目盛りの帯（写し）は送る箱の外の上に残り、送った後も帯の下に
//    レーンが覗かない・最後のレーンの下の端まで送れる・背の高いレーンの名前は上の端から 24px 以内。前から描く形（既定）は送る箱を持たない
//    送る箱の下（下の段か、図の下の端の札）に「▼ あと n レーン」があり、いちばん下まで送ると消える。背の高いレーンの真ん中まで送ると、そのレーンの頭（工程名・右の平均）が
//    送る箱の見える所に付いて来る（帯の名前は帯の所に留まる）。下の段に「全 n ロット［前から描く］」。押すと前から入るだけ描き
//    （送る箱が無くなり「n／全部 ロット」と「↕ 全部描く」）、「↕ 全部描く」で全部に戻す。パネルの決め（ops.fit）は替えない
//    凡例の待ちの糸の印は、滑らかな糸なら曲線（.lg-k-cur）、直線なら直線（.lg-k-str）
// 5. 入り切る組（パネルが高い）でスクロールで全部にしても、送る箱を作らない（要らないスクロールをしない）
// 6. 組む所の「多いとき」「待ちの線」の行が 1 段に収まり、押すと ops.fit・ops.thread が替わって描き直す。読めた例（開始 → 終了）は作業終了の行の下
// 7. 頁の誤りが無い
// 全部合えば終了コード 0
import { launch, sleep, waitDash } from "./ui-harness.mjs";

process.env.TPA_UI_FLOW = "1";
const fails = [];
const check = (name, ok, got) => { console.log(`${ok ? "OK " : "NG "} ${name}${ok ? "" : `: ${String(JSON.stringify(got)).slice(0, 900)}`}`); if (!ok) fails.push(name); };
const VIEWS = (process.argv[2] || "1728x1152,1536x864,1280x720").split(",").map((v) => { const [w, h] = v.split("x").map(Number); return { width: w, height: h }; });
const KEYS = ["鋳造番号", "ロット番号"];
const CALC = { formulas: { "炉入れ時刻": "concat(date([BOX実績_作業開始_日付]), ' ', [開始])", "炉入れ番号時刻": "[BOX実績_作業開始_年月日時分秒] * 1",
  "炉出し日": "date([BOX実績_作業終了_日付])" }, names: {}, own: ["炉入れ時刻", "炉入れ番号時刻", "炉出し日"] };
const STAMP_RAW = ["BOX実績_作業開始_日付", "BOX実績_作業終了_日付", "BOX実績_作業開始_年月日時分秒", "BOX実績_作業終了_年月日時分秒"];
const STAMP_CALC = ["炉入れ時刻", "炉入れ番号時刻"];
const NOT_STAMP = ["作業日", "炉出し日", "開始", "作業区分"];
const panel = (id, ops, y, h) => ({ id, x: 0, y, w: 12, h, title: "", visual: "lotgantt", source: "work", period: { column: "@workday", kind: "days", n: 7 },
  calc: CALC, ops: { keys: KEYS, ...ops }, body: { rows: [], cols: [], measures: [{ agg: "lots" }] } });
const P = (id) => `#dashGrid .db-p[data-id="${id}"]`;
const settle = async (p) => { await sleep(300); await waitDash(p); await sleep(600); };
const setLayout = async (p, l) => { await p.evaluate((x) => Dashboard._setLayout(x), l); await settle(p); };
const sameSet = (a, b) => a.length === b.length && [...a].sort().join("|") === [...b].sort().join("|");

/** ロットごとの作業（設備名と作業開始〈分まで〉）。答えの steps */
const works = (p, id) => p.evaluate(([id]) => {
  const d = Dashboard._state().answers[id];
  return d && d.lots ? Object.fromEntries(d.lots.map((l) => [l.key, l.steps.map((s) => [(d.equips[s[2]] || {}).name, String(s[0] || "").slice(0, 16)])])) : null;
}, [id]);
const firstOf = (w) => Object.entries(w || {}).map(([k, ss]) => [k, (ss[0] || [])[1]]).sort((a, b) => (a[0] < b[0] ? -1 : 1));
// 同じキーの別のロット（番号の一周）を見分ける印（\u001e の後の日付）は外す: ANF だけの答えでは、前のロットに ANF の作業が無ければ印が付かない
const anfOf = (w) => Object.entries(w || {}).map(([k, ss]) => [k.split("\u001e")[0], ss.filter((s) => s[0] === "ANF").map((s) => s[1]).sort()]).filter(([, x]) => x.length)
  .sort((a, b) => (a[0] < b[0] ? -1 : 1));

/** 図の形（描いたロット・送る箱・糸・▲・レーンの名前） */
const look = (p, id) => p.evaluate(([id]) => {
  const box = document.querySelector(`#dashGrid .db-p[data-id="${id}"]`), d = Dashboard._state().answers[id];
  const svg = box && box.querySelector(".lg-svg:not(.lg-svgc)"), sc = box && box.querySelector(".lg-scroll");
  if (!svg || !d) return null;
  const nums = (s) => (s.match(/-?[\d.]+/g) || []).map(Number);
  const curves = [], lines = [];
  svg.querySelectorAll(".lg-str").forEach((s) => { const t = s.getAttribute("d"); (t.includes("C") ? curves : lines).push([t, s.dataset.lgP, s.dataset.lgK, s.closest(".lg-lot")]); });
  // 曲線: M x0 y0 C c1x c1y c2x c2y x1 y1。両端で水平・t ＝ 0.5 の点
  const bez = curves.map(([t]) => { const [x0, y0, c1x, c1y, c2x, c2y, x1, y1] = nums(t);
    return { flat: Math.abs(c1y - y0) < 0.01 && Math.abs(c2y - y1) < 0.01, mid: [(x0 + 3 * c1x + 3 * c2x + x1) / 8, (y0 + 3 * c1y + 3 * c2y + y1) / 8] }; });
  // ▲（.lg-wm: M mx my-6 L mx+6 my+5 H mx-6 Z）の真ん中と、同じ糸（同じロット・同じ前後の工程）の曲線の真ん中
  const wm = [...svg.querySelectorAll(".lg-wm")].map((w) => {
    const [mx, y6] = nums(w.getAttribute("d")), g = w.closest(".lg-lot");
    const i = curves.findIndex(([, a, b, gg]) => gg === g && a === w.dataset.lgP && b === w.dataset.lgK);
    return { at: [mx, y6 + 6], mid: i < 0 ? null : bez[i].mid, line: i < 0 };
  });
  const r = (e) => e.getBoundingClientRect();
  const lanes = [...svg.querySelectorAll(".lg-lane")].map((x) => [+x.getAttribute("y"), +x.getAttribute("height")]);
  const names = [...svg.querySelectorAll(".og-name")].map((t) => +t.getAttribute("y"));
  // レーンの名前の高さ: 背の高いレーン（80px 以上）の名前の字の下の端 − レーンの上の端
  const tall = lanes.filter(([, h]) => h >= 80).map(([y, h]) => { const ny = names.find((n) => n > y && n <= y + h); return ny == null ? null : ny - y; });
  return { lots: d.lots.length, drawn: svg.querySelectorAll(".lg-lot").length, curves: curves.length, lines: lines.length,
    flatNg: bez.filter((b) => !b.flat).length, wm, tall,
    scroll: sc ? { sh: sc.scrollHeight, ch: sc.clientHeight, sw: sc.scrollWidth, cw: sc.clientWidth } : null };
}, [id]);

/** 送った後の帯の形: 帯（写し）は送る箱の外の上・帯の下の端 ＝ 送る箱の上の端・最後のレーンの下の端まで見える */
const scrolled = (p, id) => p.evaluate(async ([id]) => {
  const box = document.querySelector(`#dashGrid .db-p[data-id="${id}"]`), sc = box.querySelector(".lg-scroll"), st = box.querySelector(".lg-stick");
  if (!sc || !st) return null;
  sc.scrollTop = 1e6; await new Promise((r) => setTimeout(r, 300));
  const a = st.getBoundingClientRect(), b = sc.getBoundingClientRect(), svg = sc.querySelector(".lg-svg"), lanes = [...svg.querySelectorAll(".lg-lane")];
  const last = lanes[lanes.length - 1].getBoundingClientRect();
  // 帯の下の端より上に、送った図（本の図）の物が見えていないか: 帯の所を点で見る
  const peek = [];
  for (let x = a.left + 4; x < a.right - 4; x += 23) for (const y of [a.top + 1, a.top + a.height / 2, a.bottom - 1]) {
    const h = document.elementFromPoint(x, y);
    if (h && h.closest(".lg-scroll")) peek.push([Math.round(x), Math.round(y), h.getAttribute("class")]);
  }
  return { top: sc.scrollTop, gap: Math.round((b.top - a.bottom) * 10) / 10, peek: peek.slice(0, 4), lastIn: last.bottom <= b.bottom + 1.5 && last.bottom > b.top,
    shown: getComputedStyle(st).display !== "none" && a.height > 10 };
}, [id]);

/** 送る箱の形: ▼ の知らせが見えるか・下の段の知らせ・凡例の糸の印 */
const boxLook = (p, id) => p.evaluate(([id]) => {
  const box = document.querySelector(`#dashGrid .db-p[data-id="${id}"]`), cue = [...box.querySelectorAll(".lg-left")].find((x) => getComputedStyle(x).display !== "none" && x.getBoundingClientRect().height > 0);
  const on = box.querySelector(".og-foot .lg-allon"), btn = box.querySelector(".og-foot .lg-allbtn"), shown = box.querySelector(".og-foot [data-lg-shown]");
  return { sbox: !!box.querySelector(".lg-sbox"), cue: cue ? cue.textContent : "",
    on: on ? on.textContent.trim() : null, front: !!(on && on.querySelector('[data-lg-fit="front"]')), all: !!(btn && btn.matches('[data-lg-fit="all"]')),
    shown: shown ? shown.dataset.lgShown : null, kcur: !!box.querySelector(".lg-keyrow .lg-k-cur"), kstr: !!box.querySelector(".lg-keyrow .lg-k-str") };   // 記号の凡例は下の段の 2 段目（版 3.174.0）
}, [id]);
/** いちばん背の高いレーンの真ん中まで送り、そのレーンの頭（工程名）が送る箱の見える所にあるか。帯の名前は帯の所（動かない） */
const headAt = (p, id) => p.evaluate(async ([id]) => {
  const box = document.querySelector(`#dashGrid .db-p[data-id="${id}"]`), sc = box.querySelector(".lg-scroll");
  if (!sc) return null;
  const ax = -parseFloat(sc.style.getPropertyValue("--lg-ax")) || 0;
  const hs = [...sc.querySelectorAll(".lg-lhead")].map((g) => ({ g, ly: +g.dataset.ly, lh: +g.dataset.lh })).sort((a, b) => b.lh - a.lh);
  const t = hs[0];
  if (!t || t.lh < sc.clientHeight * 0.6) return { tall: t ? t.lh : 0, view: sc.clientHeight };
  const bands = [...sc.querySelectorAll(".lg-bandn")].map((x) => [x, x.getBoundingClientRect().top]);
  sc.scrollTop = t.ly + t.lh / 2 - ax;
  await new Promise((r) => setTimeout(r, 250));
  const v = sc.getBoundingClientRect(), nm = t.g.querySelector(".og-name").getBoundingClientRect();
  const moved = bands.filter(([x, y0]) => Math.abs(x.getBoundingClientRect().top - (y0 - sc.scrollTop)) > 1).length;
  const r = { tall: t.lh, view: sc.clientHeight, top: Math.round(nm.top - v.top), inView: nm.top >= v.top && nm.bottom <= v.bottom, bandsMoved: moved,
    mid: Math.round(+t.g.dataset.dy || 0) };
  sc.scrollTop = 0; await new Promise((r) => setTimeout(r, 200));
  r.dy = Math.round(+t.g.dataset.dy || 0);   // 戻すと付いて来た量は 0（レーンの頭は元の所）
  return r;
}, [id]);

const app = await launch();
const errors = [];
try {
  for (const view of VIEWS) {
    const tag = `[${view.width}]`;
    const p = await app.newPage("light", view, { screen: "dash" });
    p.on("pageerror", (e) => errors.push(`${tag}: ${e.message}`));
    await waitDash(p);

    // 2. 作業開始に計算列（日付 ＋ 時刻の字・14 桁の数）
    await setLayout(p, { rows: 12, panels: [panel("lot", {}, 0, 4), panel("cs", { start: "炉入れ時刻" }, 4, 4), panel("cn", { start: "炉入れ番号時刻" }, 8, 4)] });
    const [w0, ws, wn] = [await works(p, "lot"), await works(p, "cs"), await works(p, "cn")];
    const [a0, as] = [firstOf(w0), firstOf(ws)];
    check(`${tag} 2. 作業開始に計算列（炉入れ時刻）を選ぶと、既定と同じロット（${a0.length}）を同じ最初の作業開始（分まで）で描く`,
      a0.length >= 20 && JSON.stringify(a0) === JSON.stringify(as), [a0.length, as.length, as.find((x, i) => JSON.stringify(x) !== JSON.stringify(a0[i]))]);
    const [n0, nn] = [anfOf(w0), anfOf(wn)];
    check(`${tag} 2. 作業開始に計算列（炉入れ番号時刻）を選ぶと、ANF の作業（${n0.length} ロット）を既定と同じ作業開始で描く（ほかの設備は列が空）`,
      n0.length >= 5 && JSON.stringify(n0) === JSON.stringify(nn), [n0.length, nn.length, nn.map((x, i) => [x, n0[i]]).find(([x, y]) => JSON.stringify(x) !== JSON.stringify(y))]);

    // 2. 設備の稼働のガントでも
    const gp = (id, ops, y) => ({ ...panel(id, ops, y, 4), visual: "gantt", ops, body: { rows: [], cols: [], measures: [{ agg: "count" }] } });
    await setLayout(p, { rows: 8, panels: [gp("g0", {}, 0), gp("g1", { start: "炉入れ時刻" }, 4)] });
    const gt = await p.evaluate(() => {
      const s = Dashboard._state().answers, ops = (a) => new Map((a.equips || []).map((e) => [e.name, (e.ops || []).map((o) => String(o[0]).slice(0, 16))]));
      const a = ops(s.g0), b = ops(s.g1);
      const miss = [...b].flatMap(([n, xs]) => xs.filter((x) => !(a.get(n) || []).includes(x)).map((x) => `${n} ${x}`));
      const na = [...a.values()].reduce((t, x) => t + x.length, 0), nb = [...b.values()].reduce((t, x) => t + x.length, 0);
      return { col: [s.g0.startColumn, s.g1.startColumn], na, nb, miss: miss.slice(0, 5) };
    });
    check(`${tag} 2. ガントの作業開始に計算列（炉入れ時刻）を選ぶと、どの棒（${gt.nb}）の作業開始も既定の棒（${gt.na}）のどれかと同じ（分まで）`,
      gt.col[1] === "炉入れ時刻" && gt.col[0] !== "炉入れ時刻" && gt.nb >= gt.na * 0.98 && gt.nb <= gt.na && gt.na > 300 && !gt.miss.length, gt);

    // 3. 糸（直線は既定）
    await setLayout(p, { rows: 8, panels: [panel("lot", {}, 0, 4), panel("cur", { thread: "curve" }, 4, 4)] });
    const ln = await look(p, "lot"), cu = await look(p, "cur");
    check(`${tag} 3. 直線の形（既定）は曲線を描かない（直線 ${ln && ln.lines}）`, ln && ln.curves === 0 && ln.lines > 20, ln && [ln.curves, ln.lines]);
    check(`${tag} 3. 滑らかな糸は 3 次の曲線で両端が水平（曲線 ${cu && cu.curves}・直線 ${cu && cu.lines}〈高さが同じ糸〉）`,
      cu && cu.curves > 20 && cu.flatNg === 0 && cu.curves > cu.lines, cu && [cu.curves, cu.lines, cu.flatNg]);
    // ▲ は選んだロットだけ見せる（CSS）が、描いた物は全部ある。曲線の真ん中との差
    const off = cu ? cu.wm.map((w) => (w.mid ? Math.hypot(w.at[0] - w.mid[0], w.at[1] - w.mid[1]) : (w.line ? 0 : 99))) : [];
    check(`${tag} 3. 長い待ちの ▲（${off.length}）は曲線の真ん中（t ＝ 0.5）に乗る（最大のずれ ${Math.max(0, ...off).toFixed(2)}px）`,
      off.length > 0 && Math.max(...off) < 0.05, cu && cu.wm.slice(0, 3));

    // 4. スクロールで全部（低いパネル 2 枚: 時刻の軸と経過時間の軸）・前から描く（既定）
    await setLayout(p, { rows: 8, panels: [panel("cap", {}, 0, 2), panel("all", { fit: "all" }, 2, 2),
      panel("el", { fit: "all", axis: "elapsed", order: "lead" }, 4, 4)] });
    // 低いパネルで入るのが数本だけなら、同じ時刻の作業をまとめて始める（版 3.191.0）。広げるを押すと、前から入るだけ
    const cap0 = await look(p, "cap");
    // レーンが入り切らない高さでは図を縦に送り、「すべて広げる」は上に残す目盛りの帯（lg-stick）の方が押せる
    await ((await p.$(`${P("cap")} .lg-stick [data-lg-expall]`)) || (await p.$(`${P("cap")} [data-lg-expall]`))).click(); await settle(p);
    check(`${tag} 4. 前から描く（既定）の低いパネルは、まとめた形で広げた形より多く描く（${cap0 && cap0.drawn}／${cap0 && cap0.lots}）`, cap0 && cap0.drawn > 8, cap0 && [cap0.drawn, cap0.lots]);
    const cap = await look(p, "cap"), all = await look(p, "all"), el = await look(p, "el");
    check(`${tag} 4. 前から描く（既定）で「すべて広げる」を押すと、全部は描かない（${cap && cap.drawn}／${cap && cap.lots}）`, cap && cap.drawn < cap.lots && cap.drawn < cap0.drawn, cap && [cap.drawn, cap.lots]);
    for (const [nm, x] of [["時刻の軸", all], ["経過時間の軸", el]]) {
      const s = x && x.scroll;
      check(`${tag} 4. ${nm}: 全ロット（${x && x.lots}）を描き、縦に送れて横には送れない`, x && x.drawn === x.lots && s && s.sh > s.ch + 10 && s.sw <= s.cw + 1, x && [x.drawn, x.lots, s]);
      const sd = await scrolled(p, nm === "時刻の軸" ? "all" : "el");
      check(`${tag} 4. ${nm}: 送った後も目盛りの帯は上に見え、帯の下にレーンが覗かない・最後のレーンまで送れる`,
        sd && sd.top > 0 && sd.shown && Math.abs(sd.gap) <= 1 && !sd.peek.length && sd.lastIn, sd);
    }
    // ▼ の知らせ（送った後は scrolled がいちばん下まで送っている）・付いて来るレーンの頭・下の段の知らせ・凡例
    const bx = await boxLook(p, "el");
    check(`${tag} 4. いちばん下まで送ると ▼ の知らせが消え、下の段に「全 n ロット［前から描く］」`,
      bx.sbox && !bx.cue && bx.front && /^全 \d+ ロット前から描く$/.test(bx.on || "") && !bx.all, bx);
    await p.evaluate(() => { const sc = document.querySelector('#dashGrid .db-p[data-id="el"] .lg-scroll'); sc.scrollTop = 0; });
    await sleep(250);
    const b0 = await boxLook(p, "el");
    check(`${tag} 4. 送る前は、あと何レーンあるかが見える`, /^▼ あと [1-9]\d* レーン$/.test(b0.cue), b0);
    const hd = await headAt(p, "el");
    check(`${tag} 4. 背の高いレーン（${hd && hd.tall}px）の真ん中まで送ると、工程名が送る箱の見える所に付いて来る（帯の名前は動かない）・戻すと元の所`,
      hd && hd.inView && hd.mid > 0 && hd.top <= 40 && hd.bandsMoved === 0 && hd.dy === 0, hd);
    const ka = await boxLook(p, "all");
    check(`${tag} 4. 凡例の待ちの糸は直線の印（滑らかな糸のパネルは下の 6 で曲線の印）`, ka.kstr && !ka.kcur, ka);
    await p.click(`${P("el")} [data-lg-fit="front"]`); await settle(p);
    const fr = await boxLook(p, "el"), frl = await look(p, "el");
    const keep = await p.evaluate(() => Dashboard._state().layout.panels.find((x) => x.id === "el").ops.fit);
    check(`${tag} 4. 前から描くを押すと、送る箱が無くなり前から入るだけ描く（${frl && frl.drawn}／${frl && frl.lots}）・「↕ 全部描く」が出る・パネルの決めは替えない`,
      !fr.sbox && fr.all && fr.shown && frl.drawn < frl.lots && keep === "all", [fr, frl && [frl.drawn, frl.lots], keep]);
    await p.click(`${P("el")} [data-lg-fit="all"]`); await settle(p);
    const ba = await boxLook(p, "el"), bal = await look(p, "el");
    check(`${tag} 4. 「↕ 全部描く」で全部に戻る`, ba.sbox && ba.front && bal.drawn === bal.lots, [ba, bal && [bal.drawn, bal.lots]]);
    const tallNg = el ? el.tall.filter((t) => t == null || t > 24) : [null];
    check(`${tag} 4. 背の高いレーン（${el && el.tall.length}）の名前は上の端から 24px 以内`, el && el.tall.length > 0 && !tallNg.length, el && el.tall);

    // 5. 入り切る組
    await setLayout(p, { rows: 8, panels: [panel("big", { fit: "all" }, 0, 8)] });
    const big = await look(p, "big");
    check(`${tag} 5. 入り切る組（高いパネル）は、全ロット（${big && big.lots}）を描いて送る箱を作らない`, big && big.drawn === big.lots && !big.scroll, big && [big.drawn, big.lots, big.scroll]);

    // 1・6. 組む所
    await setLayout(p, { rows: 8, panels: [panel("lot", {}, 0, 8)] });
    await p.click("[data-db-editmode]"); await sleep(500);
    await p.click(`${P("lot")} [data-db-edit]`); await p.waitForSelector("#deFields .pv-f"); await settle(p);
    const sel = await p.evaluate(() => ["start", "end"].map((k) => {
      const s = document.querySelector(`#dbEditor [data-de-o${k}]`);
      if (!s) return null;
      const g = (lb) => [...s.querySelectorAll("optgroup")].filter((x) => x.label.startsWith(lb)).flatMap((x) => [...x.querySelectorAll("option")]);
      return { raw: g("元の列").map((o) => o.value), calc: g("計算列").map((o) => [o.value, o.textContent.startsWith("ƒx ")]),
        all: [...s.options].map((o) => o.value).filter(Boolean) };
    }));
    for (const [i, word] of [[0, "作業開始"], [1, "作業終了"]]) {
      const s = sel[i];
      check(`${tag} 1. ${word}の候補 ＝ 日付と時刻の元の列（${STAMP_RAW.length}）と計算列（ƒx ${STAMP_CALC.join("・")}）`,
        s && sameSet(s.raw, STAMP_RAW) && sameSet(s.calc.map((c) => c[0]), STAMP_CALC) && s.calc.every((c) => c[1]) && !s.all.some((v) => NOT_STAMP.includes(v)), s);
    }
    const rows = await p.evaluate(() => ["ofit", "othread"].map((k) => {
      const r = [...document.querySelectorAll("#dbEditor .de-row")].find((x) => x.querySelector(`[data-de-${k}]`));
      if (!r) return null;
      const segs = [...r.querySelectorAll(".de-seg")];
      return { label: r.querySelector(".de-l")?.textContent.trim(), names: segs.map((x) => x.textContent.trim()), lines: new Set(segs.map((x) => Math.round(x.getBoundingClientRect().top))).size };
    }));
    check(`${tag} 6. 組む所に「多いとき」（前から描く・スクロールで全部）と「待ちの線」（直線・滑らか）の行。どちらも 1 段`,
      rows[0] && rows[1] && rows[0].names.join("|") === "前から描く|スクロールで全部" && rows[1].names.join("|") === "直線|滑らか" && rows[0].lines === 1 && rows[1].lines === 1, rows);
    await p.click('#dbEditor .de-seg:has([data-de-othread][value="curve"])'); await settle(p);
    await p.click('#dbEditor .de-seg:has([data-de-ofit][value="all"])'); await settle(p);
    const ops = await p.evaluate(() => Dashboard._state().layout.panels.find((x) => x.id === "lot").ops);
    const now = await look(p, "lot");
    check(`${tag} 6. 押すと ops.thread ＝ curve・ops.fit ＝ all になり、曲線で全ロットを描く`,
      ops.thread === "curve" && ops.fit === "all" && now && now.curves > 0 && now.drawn === now.lots, [ops, now && [now.curves, now.drawn, now.lots]]);
    const kc = await boxLook(p, "lot");
    check(`${tag} 6. 滑らかな糸の凡例は曲線の印`, kc.kcur && !kc.kstr, kc);
    const ex = await p.evaluate(() => { const r = document.querySelector("#dbEditor .de-row:has([data-de-oend])"), x = document.querySelector("#dbEditor .de-stex");
      return { inEnd: !!(r && x && r.contains(x)), text: x ? x.textContent : null, one: document.querySelectorAll("#dbEditor .de-stex").length }; });
    check(`${tag} 6. 読めた例（開始 → 終了）は作業終了の行の下に 1 つ`, ex.inEnd && ex.one === 1 && /読めた例: \d\d\/\d\d \d\d:\d\d → /.test(ex.text), ex);
    // 日時と読めない列を選んだ形（前の組で作業日を選んでいた）は、消さずに「（日時と読めません）」で残す
    await p.evaluate(() => { const s = document.querySelector("#dbEditor [data-de-ostart]"); s.insertAdjacentHTML("beforeend", '<option value="作業日">作業日</option>');
      s.value = "作業日"; s.dispatchEvent(new Event("change", { bubbles: true })); });
    await settle(p);
    const lost = await p.evaluate(() => { const s = document.querySelector("#dbEditor [data-de-ostart]"); return s ? [s.value, s.selectedOptions[0]?.textContent] : null; });
    check(`${tag} 1. 日時と読めない列を選んだ形は「（日時と読めません）」で残す`, lost && lost[0] === "作業日" && /日時と読めません/.test(lost[1]), lost);
    await p.close();
  }
  check("7. 頁の誤りが無い", !errors.length, errors.slice(0, 5));
} finally {
  await app.close();
}
console.log(fails.length ? `\nNG ${fails.length}` : "\nOK");
process.exit(fails.length ? 1 : 0);
