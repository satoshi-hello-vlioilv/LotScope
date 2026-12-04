/* =========================================================================
   ダッシュボード（版 3.37.0。最初の画面。版 3.36.0 の 1 枚の表を、グリッドのパネルの 1 つにした）
   - 利用者の要望（2026-10）: グリッドにパネルを置き、大きさを変え、パネルごとにいろいろなデータから条件を組んでグラフや表を作る
     （各一覧の集計表・グラフを組むのと同じ感じで。Power BI のように）。スクロールしない（どの大きさの窓でも全部が見える）
   - グリッド: 横 12 列 × 縦 rows 段（4〜16。既定 8）。段の高さ＝窓の高さを段の数で割る。パネルは {x, y, w, h}（列・段の数）
   - パネルの中身は dashboard-panels.js（大きさに合わせて描く）・組む所は dashboard-editor.js（変えるとグリッドの中のパネルがすぐ描き直る）
   - 数はサーバー（POST /api/dashboard/query。合わせた表〈版 3.38.0〉も同じ道）。出ているあいだは 1 分ごとに引き直す（サーバーは写しから数え、
     同じ組み・同じ写しなら前の答えを返す）
   - ダッシュボードの置き場は /api/dashboards（共通デフォルト・共通・ID・標準。集計表の組み方と同じ決まり）。組み込みの「標準」は書き換えられず、
     直したら「別名で保存」。最後に開いた物をこの PC で覚える（tpa.dash.v1）
   - 編集: 「編集」で入る。見出しを掴んで動かす・四隅の角で大きさ（版 3.41.0。前は右下だけ）・パネルを選んで 矢印＝動かす／Shift+矢印＝大きさ（右下の角）／Alt+Shift+矢印＝大きさ（左上の角）／Enter＝組む／Delete＝消す（2 回押し）。
     Ctrl+Z＝元に戻す。重なる所には置けない（影が赤になる）
   ========================================================================= */
(() => {
  const { $, esc } = TPA;
  const P = window.DashPanels, E = window.DashEditor, Q = window.DashFilter, D = window.DashSlicer;
  const KEY = "tpa.dash.v1";
  const POLL_MS = 60000, RETRY_MS = 1500, COLS = 12, GAP = 10, HISTORY = 30;
  // 置き場の言葉（版 3.49.0。利用者の要望 2026-10-21 の 4 回目の 1: 「共通」と「共通デフォルト」の違いが分からなかった）。
  // 違いは「だれに見えるか」ではなく「だれが直せるか」と「★の強さ」なので、名前と添え書きでそれを言う。マスタの値（ID・共通・共通デフォルト）は変えない
  // 2026-10-dashsave の 2 回目で決めた G: 置き場は人の印と「見える」「直せる」の 2 行（面の見出しと保存の窓の札で同じ形）
  // 言葉と印は shared.js の TPA.scope（集計表の組み方と同じ）
  const { SCOPES, NAME: SCOPE_NAME, ORDER: SCOPE_ORDER } = TPA.scope;
  const scopeIcon = TPA.scope.icon;
  const STAR_RULE = `★＝アプリを開いたときに最初に出す物。${TPA.scope.RULE}`;
  const S = {
    list: [], login: "", canEditCommon: false, canEditDefault: false, standardId: null, rowsRange: [4, 16], scrollRows: 1200, maxPanels: [24, 300],
    id: null, layout: null, saved: "", edit: false, history: [], sel: "", sources: [],
    tree: null, answers: new Map(), at: 0, timer: null, active: false, loading: false, msg: "", confirm: "", pop: null, editing: "",
    sets: [], setStd: null, setId: null, setMax: 12, hidden: [],
    flat: new Set(),     // 積み上げを一時的に合計で見ているパネル（版 3.136.0。保存しない・覚えない。ほかのダッシュボードを開くと戻る）
  };

  /* ---------------- 覚え・置き場 ---------------- */
  const mem = () => TPA.local.get(KEY, {});
  const remember = (patch) => TPA.local.set(KEY, { ...mem(), ...patch });
  /** id（数の字・"b:鍵"）→ ダッシュボード。組み込みを入れ替えた物は、組み込みの id（replaces）でも見つかる（セットのタブ・覚えた id。版 3.48.0） */
  const byId = (id) => (id == null ? null : S.list.find((x) => String(x.id) === String(id)) || S.list.find((x) => x.replaces && x.replaces === String(id)) || null);
  const current = () => byId(S.id);
  /** 保存できるか: 書ける物・組み込み（開発者は全員の分を、ほかの人は自分の分を入れ替える。版 3.48.0） */
  const canSaveIt = (it) => !!it && (it.builtin ? !!(S.canEditDefault || S.login) : it.canEdit);
  /** 組み込みを入れ替える置き場（開発者＝共通デフォルト〈全員〉・ほかの人＝自分の ID） */
  const swapScope = () => (S.canEditDefault ? "default" : "me");
  const dirty = () => !!S.layout && JSON.stringify(S.layout) !== S.saved;
  const panelOf = (id) => (S.layout ? S.layout.panels.find((x) => x.id === id) : null);
  // 保存していない変更の見張り（版 3.43.0。unsaved.js）: 画面を移る・アプリを閉じる前に聞く。保存せずに進むなら、保存した並びへ戻して編集を出る
  TPA.unsaved.watch("dash:layout", { scope: "dash", dirty: () => S.edit && dirty(),
    label: () => `ダッシュボード「${(current() || {}).name || ""}」の並び・パネル`,
    canSave: () => canSaveIt(current()),
    save: async () => { if (S.editing) closeEditor(); await save(); return !dirty(); },
    discard: () => { if (S.editing) closeEditor(); if (S.id != null) open(S.id); } });
  /* この PC の絞り込み（版 3.39.0。パネルを絞る: dashboard-filter.js）。ダッシュボードごと・パネルごとに覚える（tpa.dash.v1 の quick） */
  const quickOf = (id) => ((mem().quick || {})[String(S.id)] || {})[id] || null;
  function setQuick(id, q) {
    const all = { ...(mem().quick || {}) }, mine = { ...(all[String(S.id)] || {}) };
    if (Q.isEmpty(q)) delete mine[id]; else mine[id] = q;
    all[String(S.id)] = mine;
    remember({ quick: all });
  }
  /* スライサー（版 3.41.0。利用者の要望 6）: ダッシュボード全体の期間・設備。この PC の見え方として、ダッシュボードごとに覚える（tpa.dash.v1 の slice） */
  const sliceState = () => ((mem().slice || {})[String(S.id)]) || null;
  function setSlice(v) {
    const all = { ...(mem().slice || {}) }, x = { ...(v || {}) };
    if (!x.period || !x.period.kind) delete x.period;
    if (!(x.equips || []).length) delete x.equips;
    if (x.period || x.equips || x.set) all[String(S.id)] = x; else delete all[String(S.id)];
    remember({ slice: all });
    refresh(false); paintBar();
    if (popEl && S.pop === "slice") { popEl.innerHTML = D.pickHtml(sliceState(), sliceInfo()); D.mixed(popEl); }
  }
  const canEquip = (src) => !!(S.sources.find((x) => x.key === src) || {}).equip;
  /** 帯のスライサーの設定（版 3.52.0。ダッシュボードに保存する）: {off: 出さない（効きもしない）, parts: 出す物 period・date・equip} */
  //   見ているときに「スライサー ▾」で変えた物は、この PC の見え方（tpa.dash.v1 の bar）として、ダッシュボードの設定の上に重ねる
  const barMine = () => (mem().bar || {})[String(S.id)] || {};
  const barCfg = () => ({ ...((S.layout && S.layout.slicer) || {}), ...(S.edit ? {} : barMine()) });
  const barParts = () => barCfg().parts || D.PART_KEYS;
  /** 帯の設定を変える（編集中はダッシュボードに入れ、保存すると全員。見ているときはこの PC だけ） */
  function setBarCfg(patch) {
    const clean = (x) => { const o = {}; if (x.off) o.off = true; if (x.parts && D.PART_KEYS.some((k) => !x.parts.includes(k))) o.parts = D.PART_KEYS.filter((k) => x.parts.includes(k)); return o; };
    if (S.edit) commit((L) => { const o = clean({ ...(L.slicer || {}), ...patch }); if (Object.keys(o).length) L.slicer = o; else delete L.slicer; });
    else { const all = { ...(mem().bar || {}) }, o = { ...barMine(), ...patch };
      if (o.off === false && !((S.layout || {}).slicer || {}).off) delete o.off;
      all[String(S.id)] = o; remember({ bar: all }); }
    refresh(false); paintBar();
    if (S.layout) S.layout.panels.forEach((x) => paintPanel(x.id));
    if (popEl && S.pop === "cfg") popEl.innerHTML = D.cfgHtml(barCfg(), cfgInfo());
  }
  const cfgInfo = () => ({ edit: S.edit, slicers: S.layout ? S.layout.panels.filter((x) => x.visual === "slicer").length : 0 });
  const sliceOf = (p) => (p.noslice || barCfg().off ? null : sliceState());
  /* パネルのスライサー（版 3.52.0。visual slicer）: 押した値は、この PC の見え方としてダッシュボードごと・パネルごとに覚える（tpa.dash.v1 の pick）。
     同じデータのほかのパネル（スライサーのパネルどうしも）を、その列の値で絞る（in の条件）。自分は絞らない（値の札は全部出して、選びを見せる） */
  const pickOf = (id) => ((mem().pick || {})[String(S.id)] || {})[id] || [];
  function setPick(id, vals) {
    const all = { ...(mem().pick || {}) }, mine = { ...(all[String(S.id)] || {}) };
    if ((vals || []).length) mine[id] = vals.slice(); else delete mine[id];
    if (Object.keys(mine).length) all[String(S.id)] = mine; else delete all[String(S.id)];
    remember({ pick: all });
    refresh(false);
    if (S.layout) S.layout.panels.forEach((x) => paintPanel(x.id));
  }
  /** スライサーのパネルの列（行の段 1 つ目） */
  const pickColumn = (s) => (((s.body || {}).rows || [])[0] || {}).column || "";
  /** p を絞るスライサーのパネルの条件 → [{source, filter, id}]（同じデータ・選んだ値があるもの） */
  const pickFilters = (p) => (S.layout ? S.layout.panels : []).filter((s) => s.visual === "slicer" && s.id !== p.id && pickColumn(s) && pickOf(s.id).length)
    .map((s) => ({ id: s.id, source: s.source, filter: { column: pickColumn(s), op: "in", value: JSON.stringify(pickOf(s.id)) } }));
  /** パネルのスライサーの選びを当てる（合わせた表はまとまりごと・合わせたデータは同じデータの側だけ） */
  function withPicks(p) {
    const fs = pickFilters(p); if (!fs.length || p.noslice) return p;
    const x = TPA.clone(p), add = (o) => { const mine = fs.filter((f) => f.source === o.source).map((f) => f.filter); if (mine.length) o.filters = (o.filters || []).concat(mine); };
    if (x.visual === "board") (x.groups || []).forEach(add); else if (x.link) (x.link.sides || []).forEach(add); else add(x);
    return x;
  }
  /** 描くときの組み（スライサーのパネルは選んだ値など・合計で見ているパネルは _flat） */
  const viewOf = (p) => (S.flat.has(p.id) ? { ...slicerView(p), _flat: true } : slicerView(p));
  /* 積み上げ ⇄ 合計（版 3.136.0。利用者の要望 2026-12-03）: 積み上げの形のパネルを、一時的に棒 1 本の合計で見る（押せば明細も合計の行）。
     保存しない（この画面を開いている間だけ）。切り替えは見出しの 2 つの札と右クリックのメニュー */
  const flatOn = (id) => S.flat.has(id);
  const canFlat = (p, a) => !!(a && a.d && P.stackable(p, a.d));
  function setFlat(id, on) {
    if (on) S.flat.add(id); else S.flat.delete(id);
    paintPanel(id, true);
    say(on ? "積み上げを一時的に合計にしました（棒を押すと、合計の明細を開きます。保存はされません）" : "積み上げに戻しました");
  }
  const flatWord = (p) => (p.visual === "capacity" ? "全体で表示中（一時的）" : "合計で表示中（一時的）");
  /** 見出しの「積み上げ｜合計」（設備の実力は「並べる｜全体」）。採点「長期推移」（2026-12-longterm）3 回目で決めた H2 */
  function flatCtl(p, a) {
    if (!canFlat(p, a) || S.edit) return "";
    const on = flatOn(p.id), cap = p.visual === "capacity", w0 = cap ? "並べる" : "積み上げ", w1 = cap ? "全体" : "合計";
    const tip = cap ? "設備ごとに並べた実力を、一時的に全体（選んだ設備の出来高の計 ÷ 稼働の計）の 1 本にします。保存はされません"
      : "積み上げを一時的に合計（棒 1 本）にします。合計の棒を押すと、内訳をまとめた明細を開きます。保存はされません";
    return `<span class="db-flat" role="radiogroup" aria-label="棒の見せ方" title="${esc(tip)}"><button type="button" role="radio" aria-checked="${!on}" class="${on ? "" : "on"}" data-db-flat="0">${w0}</button><button type="button" role="radio" aria-checked="${on}" class="${on ? "on" : ""}" data-db-flat="1">${w1}</button></span>`;
  }
  /** スライサーのパネルを描くときの組み（選んだ値・効くパネルの数・データの名前を添える） */
  const slicerView = (p) => (p.visual !== "slicer" ? p : { ...p, _picked: pickOf(p.id), _srcName: (S.sources.find((x) => x.key === p.source) || {}).name || "",
    _hits: (S.layout ? S.layout.panels : []).filter((x) => x.id !== p.id && !x.noslice && (x.visual === "board" ? x.groups || [] : x.link ? x.link.sides || [] : [x]).some((o) => o.source === p.source)).length });
  /* 日付の暦（版 3.52.0）: 見ている月と、押した始めの日（終わりを待っている） */
  const cal = { month: "", from: "" };
  function openCal() {
    const per = (sliceState() || {}).period || {}, t = today() || new Date().toISOString().slice(0, 10);
    cal.month = (per.kind === "range" ? per.to || per.from : t).slice(0, 7); cal.from = "";
    openPop("date", "#dashSlicer [data-ds-date]", D.calHtml(cal, per, t), "db-calpop");
  }
  const paintCal = () => { if (popEl && S.pop === "date") popEl.innerHTML = D.calHtml(cal, (sliceState() || {}).period || {}, today()); };
  function setRange(a, b) {
    const [from, to] = [a, b || a].sort();
    cal.from = ""; setSlice({ ...(sliceState() || {}), period: { kind: "range", from, to } });
    closePop(); say(`日付 ${D.rangeWord({ from, to })} で数えています`);
  }
  /** p に効いているパネルのスライサー → [{id, column, values}] */
  const picksOn = (p) => (p.noslice ? [] : pickFilters(p).filter((f) => (p.visual === "board" ? p.groups || [] : p.link ? p.link.sides || [] : [p]).some((o) => o.source === f.source))
    .map((f) => ({ id: f.id, column: f.filter.column, values: pickOf(f.id) })));
  /** 答えの「いま」（月の名前を、サーバーのいまで決める） */
  const today = () => { for (const a of S.answers.values()) { const n = a && a.d && (a.d.now || ((a.d.groups || [])[0] || {}).now); if (n) return n.slice(0, 10); } return ""; };
  function sliceInfo() {
    const sl = sliceState(), ps = S.layout ? S.layout.panels : [];
    const hits = ps.filter((p) => { const h = Q.sliceHits(p, sl, canEquip); return h.period || h.equip; }).length;
    return { tree: S.tree || {}, today: today(), hits, total: ps.length, open: S.pop === "slice", parts: barParts(), dateOpen: S.pop === "date", cfgOpen: S.pop === "cfg" };
  }
  async function loadTree() {
    try { const r = await fetch("/api/dashboard/equip-tree", { cache: "no-store" }); if (r.ok) S.tree = await r.json(); } catch (_) { /* 設備の札が出ないだけ */ }
    paintBar();
    if (S.layout) S.layout.panels.forEach((p) => paintPanel(p.id, true));     // 添え書きの設備をグループの名前で（設備グループが分かってから）
    if (popEl && S.pop === "slice") { popEl.innerHTML = D.pickHtml(sliceState(), sliceInfo()); D.mixed(popEl); }
  }
  /** 数えるときのパネル（組んだパネル＋スライサー＋この PC のパネルの絞り込み） */
  const asked = (p) => withPicks(Q.merge(Q.slice(p, sliceOf(p), canEquip), quickOf(p.id)));
  /** 鍵の順によらない字（サーバーは鍵を並べて返す。名前を付けて保存した後も、同じ組みを同じ鍵と見る: 版 3.52.2） */
  const canon = (v) => JSON.stringify(v, (k, x) => (x && typeof x === "object" && !Array.isArray(x) ? Object.fromEntries(Object.keys(x).sort().map((key) => [key, x[key]])) : x));
  const qkey = (p0) => { const p = asked(p0); return canon(p.visual === "board" ? [p.visual, p.rows, p.groups, p.equips, p.egroup, p.filters, p.order, p.calc] : [p.visual, p.source, p.equip, p.equips, p.egroup, p.esplit, p.link, p.body, p.filters, p.search, p.period, p.basis, p.calc, p.ops, p.eorder]); };   // 数を引き直す組み（題・見せ方・書式・置き場は入れない。サーバーが読む項目は全部入れる: 合わせた表の order〈見出しの設備グループ〉も。版 3.43.0）

  async function loadList() {
    const r = await fetch("/api/dashboards", { cache: "no-store" });
    const d = await r.json().catch(() => ({}));
    if (!r.ok) throw new Error(d.error || "ダッシュボードを読めませんでした");
    Object.assign(S, { list: d.items || [], login: d.login || "", canEditCommon: !!d.canEditCommon, canEditDefault: !!d.canEditDefault,
      standardId: d.standardId, rowsRange: d.rowsRange || [4, 16], scrollRows: d.scrollRows || 1200, maxPanels: d.maxPanels || [24, 300], hidden: d.hidden || [],
      skip: TPA.skipNote(d, "dashboards", { here: (s) => s === "dash" || s === "dashset" || s === "dashoff" || s === "" }) });     // 読めない行・読めないファイルの知らせ（版 3.107.0。道具の行の札）
  }
  /* ---------------- セット（版 3.46.0。利用者の要望 2026-10-21 の 7）: いくつかのダッシュボードの束を、道具の行のタブで切り替える。
     置き場は /api/dashboard-sets（共通デフォルト＝開発者の標準のセット・共通・自分のパターンと ★標準。ダッシュボードと同じ決まり）。
     いま使っているセットはこの PC に覚える（tpa.dash.v1 の set。"" はセットを使わない）。覚えが無ければ ★標準のセット ---------------- */
  async function loadSets() {
    try {
      const r = await fetch("/api/dashboard-sets", { cache: "no-store" }), d = await r.json();
      if (r.ok) Object.assign(S, { sets: d.items || [], setStd: d.standardId ?? null, setMax: d.max || 12 });
    } catch (_) { S.sets = []; }
    const m = mem();
    const want = m.set === "" ? null : m.set != null ? m.set : S.setStd;
    S.setId = S.sets.some((x) => String(x.id) === String(want)) ? want : m.set === "" ? null : S.setStd;
  }
  const curSet = () => S.sets.find((x) => String(x.id) === String(S.setId)) || null;
  /** セットのダッシュボード（見えない物・消えた物は飛ばす） */
  const setDash = (st = curSet()) => (st ? [...new Set(st.body.items.map(byId).filter(Boolean))] : []);
  /** セットのタブに入っているか（組み込みを入れ替えた物は、組み込みの id でも） */
  const inItems = (st, x) => !!(st && x && (st.body.items.includes(String(x.id)) || (x.replaces && st.body.items.includes(x.replaces))));
  const itemKey = (st, x) => (st.body.items.includes(String(x.id)) ? String(x.id) : x.replaces || String(x.id));
  function useSet(id) {
    S.setId = id == null ? null : id; remember({ set: id == null ? "" : id });
    const ds = setDash();
    if (ds.length && !ds.some((x) => String(x.id) === String(S.id))) open(ds[0].id); else paintBar();
  }
  async function writeSet(method, id, body, done) {
    const r = await fetch(id ? `/api/dashboard-sets/${id}` : "/api/dashboard-sets", method === "DELETE" ? { method } : TPA.json(method, body));
    const d = await r.json().catch(() => ({}));
    if (!r.ok) { say("✕ " + (d.error || (r.status === 409 ? "ほかの PC が先に直しました。開き直してください。" : `保存できませんでした（${r.status}）`))); return null; }
    await loadSets();
    if (method === "POST") useSet(d.id); else paintBar();
    if (done) say(done);
    return d;
  }
  /** いまのセットの並びを書き換える（入れる・外す・左右へ）。書けないセットなら、自分のセットとして作るように知らせる */
  async function editSet(items, done) {
    const st = curSet(); if (!st) return;
    if (!st.canEdit) { say(`「${st.name}」は書き換えられません（${SCOPE_NAME[st.scope]}）。「セットとして保存…」で自分のセットにしてください`); return; }
    if (!items.length) { say("セットには 1 つ以上のダッシュボードが要ります（セットを消すときは「このセットを消す」）"); return; }
    await writeSet("PUT", st.id, { body: { items }, base_rev: st.rev }, done);
  }
  async function loadSources() {
    try { const d = await (await fetch("/api/dashboard/sources", { cache: "no-store" })).json(); S.sources = d.items || []; S.egroupSets = d.egroupSets || []; } catch (_) { S.sources = []; S.egroupSets = []; }
  }
  /** 開く: 覚えた物 → 標準 → 組み込み */
  function open(id, { keepEdit = false } = {}) {
    const it = byId(id) || byId(S.standardId) || S.list[S.list.length - 1];
    if (!it) {           // ダッシュボードが 1 つも無い（組み込みも外した。版 3.48.0）: 空のグリッドに、作る・戻すの知らせ
      S.id = null; S.layout = { rows: 8, panels: [] }; S.saved = JSON.stringify(S.layout); S.history = []; S.sel = ""; S.edit = false;
      paint(); return;
    }
    S.id = it.id; S.layout = TPA.clone(it.body); S.saved = JSON.stringify(S.layout); S.history = []; S.sel = ""; S.flat.clear();
    if (!keepEdit) S.edit = false;
    window.DashDrill?.closeAll();          // 明細（版 3.126.0）は開いていたダッシュボードの数の物
    remember({ id: it.id });
    paint(); refresh();
  }

  /* ---------------- 数を引く ---------------- */
  // 答えに通し番号を付ける（描き直すかの決め手。版 3.41.0: 組み替え・保存のたびに全部のパネルを描き直していた）
  let ansSeq = 0;
  const setAnswer = (id, a) => { a.n = ++ansSeq; S.answers.set(id, a); };
  async function queryPanel(p) {
    const k = qkey(p), old = S.answers.get(p.id);
    // 待ち始めの時刻は、待っている間（引いている・写している・写し直している）は保つ（引き直すたびに 0 秒へ戻ると、字がちらついた）
    const waiting0 = old && old.since && (old.busy || waitInfo(old, p));
    // 問い合わせの印（版 3.97.0）: 待っている間、GET /api/dashboard/progress でこの印の段（何を・n/m・経過・前回）を尋ねる
    const tag = askTag(p.id);
    setAnswer(p.id, { ...(old || {}), key: k, busy: true, since: waiting0 ? old.since : Date.now(), ask: tag, prog: null });
    paintPanel(p.id);
    let a;
    try {
      const r = await fetch(`/api/dashboard/query?ask=${encodeURIComponent(tag)}`, TPA.json("POST", { panel: asked(p) }));
      const d = await r.json().catch(() => ({}));
      // 1 台も写し終えていない間の失敗の答えも、写しの様子（copy: 台・バイト・あと何秒）を持つ（版 3.97.0）
      a = r.ok ? { key: k, d, at: Date.now() } : { key: k, err: d.error || `読めませんでした（${r.status}）`, kind: d.kind || "error", d: old && old.key === k ? old.d : null, at: old && old.at,
        copy: d.copy && d.copy.total ? d.copy : null, copyAt: Date.now() };
    } catch (e) { a = { key: k, err: String(e), kind: "error" }; }
    const now = panelOf(p.id);
    if (!now || qkey(now) !== k) return;                 // 引いている間に組みが変わった（新しい方が引き直す）
    const still = waitInfo(a, p);                            // まだ写している: 待ち始めの時刻と、引き直した回数を引き継ぐ
    if (still) { const b = S.answers.get(p.id); a.since = b && b.since; a.tries = ((old && old.tries) || 0) + 1; }
    setAnswer(p.id, a);
    paintPanel(p.id);
    if (S.editing === p.id && E.isOpen()) E.answered();
    // 写している最中: 答え全部（kind）か、合わせた表のまとまりか、写し終えていない設備がある（写し終えた設備だけの途中の数。版 3.46.0）
    const stillCopying = (x) => !!x && (x.kind === "copying" || (x.failed || []).some((f) => f.kind === "copying"));
    // 前の写しで数えた設備がある（最初の写し直しが済んでいない。版 3.92.0 の mirrors[].refreshing）も、写し終えるまで引き直す
    const refreshing = (x) => !!x && (x.mirrors || []).some((m) => m && m.refreshing);
    const copying = stillCopying(a) || (a.d && (stillCopying(a.d) || refreshing(a.d) || (a.d.groups || []).some((g) => stillCopying(g) || refreshing(g))));
    // 引き直しの間は 1.5 秒。写せない設備が残り続けるときは延ばす（8 回目から 6 秒。作った後の採点: 1.5 秒ごとがずっと続いた）
    if (copying) setTimeout(() => { const q = panelOf(p.id); if (q && S.active && qkey(q) === k) queryPanel(q); }, (a.tries || 0) >= 8 ? RETRY_MS * 4 : RETRY_MS);
  }
  /** 全部を引き直す（force でなければ、組みが変わったパネルだけ） */
  function refresh(force = true) {
    if (!S.layout) return;
    S.at = Date.now();
    const ps = S.layout.panels;
    ps.forEach((p) => { const a = S.answers.get(p.id); if (force || !a || a.key !== qkey(p)) askOrLater(p); });
    paintBar();
  }
  /* 縦に並べる型（版 3.140.0）: 見えていないパネルの数は引かず、見える所の近く（上下に半画面）に来たときに引く。何十枚並べても、
     1 分ごとの引き直しと開いた時の待ちは見えている数枚の分だけ（画面 1 枚の型は全部が見えているので、今までどおり全部を引く） */
  const later = new Set(), near = new Set();
  let io = null;
  function askOrLater(p) {
    if (!isScroll() || near.has(p.id) || !panelEl(p.id) || typeof IntersectionObserver === "undefined") { later.delete(p.id); queryPanel(p); return; }
    later.add(p.id);
  }
  function watchNear(el) {
    if (typeof IntersectionObserver === "undefined") return;
    if (!io) io = new IntersectionObserver((es) => es.forEach((x) => {
      const id = x.target.dataset.id;
      if (!x.isIntersecting) { near.delete(id); return; }
      near.add(id);
      const p = panelOf(id);
      if (p && later.delete(id) && S.active) queryPanel(p);
    }), { root: $("#dashGrid"), rootMargin: "50% 0px 50% 0px" });
    io.observe(el);
  }

  /* ---------------- 描く ---------------- */
  // パネルの中の札で見せ方を替えた（ABC 分析の設備の札など。版 3.46.0）: そのパネルだけ描き直す（数は引き直さない）
  document.addEventListener("dash:repaint", (e) => { const el = e.target.closest && e.target.closest(".db-p"); if (el) paintPanel(el.dataset.id, true); });
  /* 2 つの型（版 3.140.0。利用者の要望 2026-12-04「画面 1 枚が基本。同じ型のパネルを初心者向けに軒並み貼っておく形も。その形は縦スクロールだけ許し、
     パネルをいくつでも足せる」）:
     - 画面 1 枚の型（既定。layout.flow なし）: 段の数（4〜16）で窓の高さを等しく割る。スクロールしない
     - 縦に並べる型（layout.flow = "scroll"）: 段の高さは窓の高さ ÷ SCREEN_ROWS で固定（既定の型の 8 段と同じ大きさのパネル）。段は中身に合わせて
       下へ伸び（保存する rows は下の端）、グリッドだけが縦に送れる（横には送らない。道具の行は動かない）。編集の間は下に足す所を出す
     段の数を読む所は、下の 3 つだけを使う（描く段・置ける段の上限・下の端） */
  const SCREEN_ROWS = 8, EXTRA_ROWS = 3;
  const isScroll = () => !!(S.layout && S.layout.flow === "scroll");
  const bottomRow = () => Math.max(0, ...(S.layout ? S.layout.panels.map((p) => p.y + p.h) : [0]));
  /** 描く段の数（縦に並べる型: 1 画面より短ければ 1 画面。編集の間は下に足す所の段も） */
  const gridRows = () => !isScroll() ? S.layout.rows : Math.max(SCREEN_ROWS, bottomRow() + (S.edit ? addRows() : 0));
  /** 置ける段の上限（縦に並べる型は下へいくらでも〈サーバーの上限まで〉） */
  const roomRows = () => isScroll() ? S.scrollRows : S.layout.rows;
  const maxPanels = () => S.maxPanels[isScroll() ? 1 : 0];
  /** グリッドの段の高さ: 画面 1 枚の型は段の数で等しく割る・縦に並べる型は固定の高さ（--rowh。窓の大きさが変わったら測り直す） */
  const rowTemplate = () => isScroll() ? `repeat(${gridRows()}, var(--rowh, 120px))` : `repeat(${S.layout.rows}, minmax(0, 1fr))`;
  /* 縦に並べる型の見せ方（採点 2026-12-dashscroll の案の印。決めた後に定数へ畳む） */
  const FLOW = () => window.__DSV || { sw: "seg", add: "band", more: "strip", sizes: false };
  const addRows = () => FLOW().add === "band" ? 1 : EXTRA_ROWS;
  function measureRow() {
    const g = $("#dashGrid"); if (!g || !isScroll()) return;
    // 高さは画面 1 枚の型のグリッドと同じ所（グリッドの上の端から画面の下の余白まで）で測る。下の知らせの帯の分を引かない
    // （引くと 1 段が低くなり、1 段のパネルの字が切れた。2 回目の自分の確かめ・1280×720）
    const box = $("#dashScreen"), pad = parseFloat(getComputedStyle(box).paddingBottom) || 0;
    const avail = box.getBoundingClientRect().bottom - pad - g.getBoundingClientRect().top;
    const h = Math.max(48, Math.floor((avail - GAP * (SCREEN_ROWS - 1)) / SCREEN_ROWS));
    if (g.style.getPropertyValue("--rowh") !== `${h}px`) g.style.setProperty("--rowh", `${h}px`);
  }
  /** 縦に並べる型では、保存する段の数＝下の端（画面 1 枚の型へ戻すときの段の数にもなる） */
  function settleRows(L) { if (L.flow === "scroll") L.rows = Math.max(S.rowsRange[0], Math.min(S.scrollRows, Math.max(...L.panels.map((p) => p.y + p.h), 0))); }
  function paint() {
    const box = $("#dashScreen");
    if (!box) return;
    paintBar();
    const g = $("#dashGrid");
    if (!S.layout) { g.innerHTML = `<p class="db-wait">${esc(S.msg || "読んでいます…")}</p>`; return; }
    g.querySelector(":scope > .db-wait")?.remove();      // 読む前の知らせ（中身がまだ無い間の物。前は残り、縦に並べる型では下の端に出た）
    box.classList.toggle("is-edit", S.edit);
    if (S.edit) window.DashDrill?.closeAll();          // 編集に入ったら明細を閉じる（明細は見ているときだけ）
    // 初めての 1 回だけ、数を押すと明細を見られることを知らせる（版 3.126.0）
    // 版 3.135.0: 急がない知らせ（sayLater）。ほかの知らせ（「ダッシュボード『…』を作りました」など）を出している間は、その知らせが消えてから出す
    // （前は 0.6 秒後に上書きし、作った知らせが読めなかった）。出したときに印を付ける（後に回している間に閉じても、初めての 1 回を失わない）
    else if (window.DashDrill && !DashDrill.hintSeen() && !S.hintQueued && S.layout.panels.length) { S.hintQueued = true; setTimeout(() => sayLater("数（表のセル・棒・数字）を押すと、その数の元の行（明細）を一時的に見られます", () => DashDrill.markHint()), 600); }
    if (!S.edit) sayNext();                              // 編集中に後に回した知らせは、編集を終えて描き直したときに出す
    g.style.setProperty("--rows", gridRows());
    g.classList.toggle("is-scroll", isScroll());
    box.classList.toggle("is-scroll", isScroll());
    measureRow();
    g.style.gridTemplateRows = rowTemplate(g);
    const ids = new Set(S.layout.panels.map((p) => p.id));
    [...g.querySelectorAll(".db-p")].forEach((el) => { if (!ids.has(el.dataset.id)) el.remove(); });
    S.layout.panels.forEach((p) => {
      let el = g.querySelector(`.db-p[data-id="${CSS.escape(p.id)}"]`);
      if (!el) {
        el = document.createElement("section");
        el.className = "db-p"; el.dataset.id = p.id;
        el.innerHTML = '<div class="db-ph"></div><div class="db-psub"></div><div class="db-pq" hidden></div><div class="db-pb"></div><div class="db-pf" hidden></div>' + ["nw", "ne", "sw", "se"].map((d) => `<i class="db-rz" data-rz="${d}" aria-hidden="true"></i>`).join("");
        g.append(el);
        if (ro) ro.observe(el);
        watchNear(el);
      }
      place(el, p);
    });
    paintCells();
    paintFlow();
    S.layout.panels.forEach((p) => paintPanel(p.id));
    // ダッシュボードが 1 つも無い（組み込みも外した。版 3.48.0）: 何をすればよいかをグリッドの真ん中に
    let none = g.querySelector(".db-none");
    if (!S.edit && !current() && !S.layout.panels.length) {
      if (!none) { none = document.createElement("div"); none.className = "db-none"; g.append(none); }
      none.innerHTML = `<b>ダッシュボードがありません</b><span>左上の ▾ から「＋ 空から作る」か、${(S.hidden || []).length ? "「外した組み込み」を戻してください" : "ほかのダッシュボードを開いてください"}</span>`
        + `<button type="button" class="btn-primary" data-db-pick>ダッシュボードを選ぶ ▾</button>`;
    } else if (none) none.remove();
  }
  function place(el, p) {
    el.style.gridColumn = `${p.x + 1} / span ${p.w}`;
    el.style.gridRow = `${p.y + 1} / span ${p.h}`;
    el.tabIndex = 0;
    el.classList.toggle("is-sel", S.edit && S.sel === p.id);
    el.classList.toggle("is-editing", S.editing === p.id);
    const frame = p.frame || (p.emph ? "emph" : "card");
    el.classList.toggle("is-emph", frame === "emph");
    window.DashStyle.FRAMES.forEach(([f]) => { if (f !== "card" && f !== "emph") el.classList.toggle(`is-frame-${f}`, frame === f); });
    el.style.setProperty("--pc", P.seriesColors(p.visual === "board" ? { ...p, source: ((p.groups || [])[0] || {}).source } : p)[0]);
  }
  /* ---------------- 並べ方（版 3.140.0）: 画面 1 枚に収める ⇄ 縦に並べる ---------------- */
  const FLOW_WORD = { fit: "1 画面に収める", scroll: "縦に並べる" };
  const FLOW_TIP = { fit: "窓の高さに全部のパネルを収めます（スクロールしない。段の数で高さを割る）",
    scroll: "パネルを下へいくつでも並べます（縦にだけスクロール。パネルの大きさは 1 画面の型の 8 段と同じ）" };
  const flowIcon = (f) => f === "fit"
    ? '<svg viewBox="0 0 16 16" aria-hidden="true"><rect x="2" y="3" width="12" height="10" rx="1.5"/><path d="M5 6h6M5 9h6"/></svg>'
    : '<svg viewBox="0 0 16 16" aria-hidden="true"><rect x="3" y="1.5" width="10" height="13" rx="1.5"/><path d="M8 5v6M6 9l2 2 2-2"/></svg>';
  /** 編集に入ったときの知らせ（足す所は型で違う: 画面 1 枚は空いたマス・縦に並べる型は下の「＋ パネル」） */
  const editHint = () => `見出しで動かす・四隅で大きさ・${isScroll() ? (FLOW().add === "band" ? "下の「＋ パネル」で足す" : "下の空いたマスで足す") : "空いたマスで足す"}`;
  /** 道具の行（編集）: 並べ方の切り替えと、画面 1 枚の型の段の数／縦に並べる型の枚数 */
  function flowCtl() {
    const now = isScroll() ? "scroll" : "fit", v = FLOW();
    const rowsSel = (extra = "") => `<label class="pv-ck" title="グリッドの段の数（多いほど 1 段が低い）">段<select data-db-rows>${Array.from({ length: S.rowsRange[1] - S.rowsRange[0] + 1 }, (_, i) => S.rowsRange[0] + i)
      .map((n) => `<option${!isScroll() && n === S.layout.rows ? " selected" : ""}${n < minRows() ? " disabled" : ""}>${n}</option>`).join("")}${extra}</select></label>`;
    const count = `<small class="db-count" title="縦に並べる型のパネルの数（${maxPanels()} 枚まで）">${S.layout.panels.length} 枚</small>`;
    if (v.sw === "select") return rowsSel(`<option value="scroll"${isScroll() ? " selected" : ""}>縦に並べる（スクロール）</option>`) + (isScroll() ? count : "");
    const btn = (f) => `<button type="button" class="db-flowb${f === now ? " is-on" : ""}" data-db-flow="${f}" aria-pressed="${f === now}" aria-label="${FLOW_WORD[f]}" title="${FLOW_WORD[f]}: ${esc(FLOW_TIP[f])}">${flowIcon(f)}${v.sw === "icon" ? "" : FLOW_WORD[f]}</button>`;
    return `<span class="db-flow${v.sw === "icon" ? " is-icon" : ""}" role="group" aria-label="並べ方">${btn("fit")}${btn("scroll")}</span>` + (isScroll() ? count : rowsSel());
  }
  /** 並べ方を替える。縦に並べた物を 1 画面に戻すのは、全部が 16 段・24 枚に入るときだけ（入らなければ、何を直せばよいかを言う） */
  function setFlow(f) {
    if ((f === "scroll") === isScroll()) return;
    if (f === "fit") {
      const b = bottomRow(), n = S.layout.panels.length;
      if (b > S.rowsRange[1] || n > S.maxPanels[0]) {
        say(`1 画面に収まりません（${b > S.rowsRange[1] ? `パネルが ${b} 段目まであります。${S.rowsRange[1]} 段までに` : ""}${n > S.maxPanels[0] ? `${b > S.rowsRange[1] ? "・" : ""}${n} 枚あります。${S.maxPanels[0]} 枚までに` : ""}してから戻してください）`);
        paintBar(); return;
      }
      commit((L) => { delete L.flow; L.rows = Math.max(SCREEN_ROWS, b, S.rowsRange[0]); }, "1 画面に収める型にしました（スクロールしません）");
    } else {
      commit((L) => { L.flow = "scroll"; }, "縦に並べる型にしました。下の「＋」でパネルをいくつでも足せます");
    }
    $("#dashGrid").scrollTop = 0;
  }
  /** 縦に並べる型の添え物: 編集の下に足す帯・見ているときの「下にまだある」の知らせ（グリッドの下の細い帯か、道具の行。中身には被せない） */
  function paintFlow() {
    const g = $("#dashGrid"), v = FLOW(), on = isScroll();
    g.querySelector(".db-addband")?.remove();
    if (on && S.edit && v.add === "band") {
      const band = document.createElement("div");
      band.className = "db-addband"; band.style.gridColumn = "1 / -1"; band.style.gridRow = `${bottomRow() + 1}`;
      const full = S.layout.panels.length >= maxPanels();
      band.innerHTML = full ? `<span>パネルは ${maxPanels()} 枚までです</span>`
        : v.sizes
          ? `<span class="db-addl">＋ パネル</span>` + [[4, 2, "1/3 の幅"], [6, 3, "半分の幅"], [12, 3, "全部の幅"]].map(([w, h, t]) => `<button type="button" data-db-addat="${w},${h}" title="${w}×${h} のパネルを、最後のパネルの右か下に足して、組む所を開きます"><i class="db-szi" style="--w:${w / 12}"></i>${t}</button>`).join("")
            + `<small>最後のパネルの右か下に足します</small>`
          : `<button type="button" class="is-wide" data-db-addat="4,2" title="最後のパネルの右か下に足して、組む所を開きます">＋ パネル</button><small>最後のパネルの右か下に足します</small>`;
      g.append(band);
    }
    const box = $("#dashScreen");
    let bar = box.querySelector(".db-flowbar");
    if (on && !S.edit && v.more !== "tool") {
      if (!bar) { bar = document.createElement("div"); bar.className = "db-flowbar"; box.append(bar); }
    } else bar?.remove();
    paintScrollState();
  }
  /** 送った位置に合わせる: 下にまだ何枚あるか（下の端より下にあるパネルの数）・何枚目まで見えているか・何画面目か */
  function paintScrollState() {
    const g = $("#dashGrid"); if (!g || !S.layout) return;
    const v = FLOW(), bar = $("#dashScreen .db-flowbar"), chip = $("#dashBar .db-moreb");
    if (!bar && !chip) return;
    g.classList.toggle("is-more", false);
    const gb = g.getBoundingClientRect(), els = [...g.querySelectorAll(".db-p")];
    const below = els.filter((el) => el.getBoundingClientRect().top > gb.bottom - 24).length, n = els.length, seen = n - below;
    const end = g.scrollTop + g.clientHeight >= g.scrollHeight - 2, top = g.scrollTop < 2;
    const down = (t) => `<button type="button" class="db-fb" data-db-scrolldown title="1 画面分 下へ送ります（ホイールでも送れます）">${t}</button>`;
    const up = `<button type="button" class="db-fb is-quiet" data-db-scrolltop title="いちばん上へ戻ります">↑ いちばん上へ</button>`;
    if (chip) {
      chip.hidden = !n; chip.disabled = end;
      chip.innerHTML = end ? "全部見ています" : `↓ 下にあと <b>${below}</b> 枚`;
      return;
    }
    if (v.more === "pages") {
      const pages = Math.max(1, Math.ceil((g.scrollHeight - 2) / g.clientHeight)), at = end ? pages : Math.min(pages, Math.floor(g.scrollTop / g.clientHeight + 0.5) + 1);
      bar.innerHTML = `<button type="button" class="db-fb is-quiet" data-db-scrollup${top ? " disabled" : ""} aria-label="前の画面">▲</button><span class="db-fbt">画面 <b>${at}</b> / ${pages}</span>`
        + `<button type="button" class="db-fb is-quiet" data-db-scrolldown${end ? " disabled" : ""} aria-label="次の画面">▼</button><small>パネル ${n} 枚・縦に送れます</small>`;
      return;
    }
    if (v.more === "fade") g.classList.toggle("is-more", !end);
    bar.innerHTML = end
      ? `<span class="db-fbt">${n} 枚を全部見ています</span>${top ? "" : up}`
      : (v.more === "fade" ? `<span class="db-fbt">${seen} / ${n} 枚を表示</span>` : "") + down(`↓ 下にあと <b>${below}</b> 枚`);
  }
  /** 編集のとき: 空いたマスの印（押すと、そこにパネルを足す） */
  function paintCells() {
    const g = $("#dashGrid");
    g.querySelectorAll(".db-cell").forEach((x) => x.remove());
    if (!S.edit) return;
    const used = occupancy();
    for (let y = 0; y < gridRows(); y++) for (let x = 0; x < COLS; x++) {
      if (isScroll() && FLOW().add === "band" && y >= bottomRow()) continue;     // 下に足す所の帯（paintFlow）の段にはマスを出さない
      if (used[y][x]) continue;
      const c = document.createElement("button");
      c.type = "button"; c.className = "db-cell"; c.dataset.cell = `${x},${y}`; c.tabIndex = -1;
      c.style.gridColumn = `${x + 1}`; c.style.gridRow = `${y + 1}`;
      c.setAttribute("aria-label", `空き（${x + 1} 列・${y + 1} 段）にパネルを足す`);
      g.prepend(c);
    }
  }
  function titleOf(p) { return p.title || E.autoTitle(p); }
  /* スライサーで期間を替えたパネルは、題の期間の言葉（前日・今月など）をスライサーの期間に置き換えて見せる（版 3.41.0。2026-10-dashslice の 1 回目の採点:
     先月を選ぶと「前日の実績本数」に先月の数が出て、言葉と数が食い違った）。置き換えた所は印を付け、元の題は札の説明に残す */
  /** パネルが組んだ期間の短い言葉（前日・今月・直近 14 日。合わせた表は期間を組んだ最初のまとまり） */
  const ownPeriod = (p) => { const o = (p.visual === "board" ? p.groups || [] : p.link ? p.link.sides || [] : [p]).find((x) => x.period && x.period.kind); return o ? sliceWord(o.period) : ""; };
  const PERIOD_WORD = /前日|昨日|今日|本日|今月|先月|直近\s*\d+\s*日/;
  function titleHtml(p) {
    const t = titleOf(p), hit = Q.sliceHits(p, sliceOf(p), canEquip);
    if (!hit.period || !PERIOD_WORD.test(t)) return esc(t);
    const m = PERIOD_WORD.exec(t);
    return `${esc(t.slice(0, m.index))}<mark class="db-tsw" title="スライサーで「${esc(m[0])}」から替えています">${esc(sliceWord(sliceState().period))}</mark>${esc(t.slice(m.index + m[0].length))}`;
  }
  const SPLIT_NAME = { series: "設備ごとの系列", facet: "設備ごとに並べる", sum: "合算" };
  function metaOf(p, a) {
    if (p.visual === "board") return "";
    const name = (k) => (S.sources.find((x) => x.key === k) || {}).name || k;
    if (p.link && (p.link.sides || []).length) {     // 別のデータを合わせたパネル（版 3.40.0）: データごとの役割・元・作り方
      const role = { target: "目標", actual: "実績" };
      return p.link.sides.map((x) => `${role[x.role] ? role[x.role] + " " : ""}${x.title || name(x.source)}${x.build === "cum" ? "（積み上げ）" : ""}`).join(" ／ ");
    }
    const src = name(p.source) || (a && a.d && a.d.sourceName);
    const equip = p.equip ? ((S.sources.find((x) => x.key === "work") || {}).equips || []).find((e) => e.key === p.equip)?.name
      : (p.equips || []).length ? eqWord(p.equips) : "";
    const split = a && a.d && a.d.esplit && (p.equips || []).length !== 1 ? `（${SPLIT_NAME[a.d.esplit] || ""}）` : "";
    const per = a && a.d ? P.periodText(p, a.d) : "";
    const cond = (p.filters || []).length ? `条件 ${p.filters.length}` : "";
    return [src + (equip ? `・${equip}` : p.source === "work" ? "・全設備" : "") + split, per, cond].filter(Boolean).join("　");
  }
  const NARROW = 360;      // これより狭いパネルの見出しは、操作を「⋯」1 つに畳む（ボタンが見出しからはみ出さない）
  function headHtml(p, a, width, fold = false) {
    const warn = a && a.d ? P.notes(a.d).concat(a.err ? [`いまの数は前の物です（${a.err}）`] : []) : [];
    const badge = warn.length ? `<span class="db-warnb" title="${esc(warn.join("\n"))}" aria-label="${esc(warn.join("。"))}">⚠ ${warn.length}</span>` : "";
    const dot = p.visual === "board" ? "" : `<i class="db-dot" style="--c:${P.colorOf(p.source)}" aria-hidden="true"></i>`;
    // 組んでいるパネルは「組んでいます」（押せない・押した形）。押すと組む所を開き直してパネルが大きくなる、という意味と挙動のずれを無くす（版 3.69.0）
    const tools = S.editing === p.id
      ? `<button type="button" class="db-pbtn is-on" data-db-editing disabled aria-pressed="true" title="このパネルを組んでいます（右の組む所で直し、「当てる」か「やめる」で閉じます）">組んでいます</button>`
      : S.edit && (width < NARROW || fold)
      ? `<button type="button" class="db-pbtn db-more" data-db-more aria-haspopup="true" title="このパネルの操作（組む・複製・消す）" aria-label="このパネルの操作">⋯</button>`
      : S.edit
      ? `<button type="button" class="db-pbtn" data-db-edit title="このパネルを組む（Enter）">組む</button><button type="button" class="db-pbtn" data-db-dup title="同じパネルを空いた所に足す">複製</button>`
        + `<button type="button" class="db-pbtn is-danger${S.confirm === "del:" + p.id ? " is-armed" : ""}" data-db-del title="このパネルを消す（Delete。もう一度押すと消えます）">${S.confirm === "del:" + p.id ? "消す？" : "消す"}</button>`
      : `<button type="button" class="db-pbtn db-quiet" data-db-edit title="このパネルを組み直す（編集に入ります）">組む</button>`;
    // 絞る（見ているとき・編集のときとも。この PC の見え方）。効いていれば数を出す（状態が見える）
    const qn = Q.chips(quickOf(p.id)).length;
    const filt = (width < NARROW || fold) && S.edit ? "" : `<button type="button" class="db-pbtn db-filt${qn ? " is-on" : ""}" data-db-filter aria-haspopup="dialog" title="このパネルだけを、設備・期間・値で絞ります（この PC の見え方）">`
      + `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 3h12l-4.5 5.2V13l-3 1.2V8.2z"/></svg>${qn ? `絞り込み ${qn}` : "絞る"}</button>`;
    return `${dot}<h3 title="${esc(titleOf(p))}">${titleHtml(p)}</h3><span class="db-sp"></span>`
      + badge + flatCtl(p, a) + filt + tools;
  }
  /* ---- 待っている様子（版 3.97.0。利用者の要望 2026-11-11。3 回目の採点で決めた I2。前は回る印・上の縁の進みの線・道具の行の棒の 3 つ）----
     印は 1 つ: 待っている間だけ、題の左のデータの色の点が、字の n/m と同じだけ満ちる 16px の円になる（n/m の無い段は輪だけ。
     前回より長くかかると、円の内側に茶色の輪と「前回 n.n 秒より長くかかっています」）。終われば元の点に戻る。
     字は添え書きの段（数字のパネルは数の横の添え書き）に「段 → 何を → あとどのくらい」。数がまだ無い背の高いパネルは中身の真ん中に同じ円と字。
     段はサーバーが知らせる（GET /api/dashboard/progress。窓 desktop/src/progress.rs・Python 前の版の dash_progress）。円の量と字の n/m は同じ数から出す。
     狭くて入らなければ（前回）→ データの名前（画面ぜんぶで）→ あとどのくらい → 段の言葉を短く の順に省き、最後まで n/m と「写した n/m 台分」を残す。
     道具の行は「2 / 6 枚 済み・待っている 4 枚・あと約 2 秒」の字と、写している間だけデータ元の札（同じ円）。
     数え直しで 0.7 秒より早く済む物は出さない（1 分ごとの引き直しでちらつかない） */
  const WAIT_SHOW = 0.7;
  let askSeq = 0;
  /** 問い合わせの印（英数字と - _ . だけ・80 字まで。サーバーの valid_ask と同じ） */
  const askTag = (id) => `${String(id).replace(/[^A-Za-z0-9._-]/g, "_").slice(0, 60) || "p"}-${++askSeq}`;
  const s1 = (x) => (Math.round((x || 0) * 10) / 10).toFixed(1);
  const srcName = (k) => (S.sources.find((x) => x.key === k) || {}).name || "";
  /** 写している最中の数え方: 答えの copy（そのデータ元の設備だけ）。copy を持たない答えは、写しているまとまりだけで数える
      （前は合わせた表のまとまりの写しを全部足して、仕掛の写しまで 6/12 と数えた） */
  function copyOf(d) {
    if (!d) return null;
    if (d.copy && d.copy.total) return d.copy;
    const cop = (g) => (g.failed || []).filter((f) => f && f.kind === "copying").length;
    const g = [d, ...(d.groups || [])].find((x) => x && cop(x));
    return g ? { name: g.sourceName || "", done: (g.mirrors || []).length, total: (g.mirrors || []).length + cop(g) } : null;
  }
  const unitOf = (stage) => (stage === "read" || stage === "copy" || stage === "gantt" ? " 台" : "");
  /** 答え → 待っている様子（待っていなければ null）。
      {kind, data（〜を）, verb, what（何を。n/m）, n, of（円の量。無ければ null）, sec（経過）, prev（前回）, over（前回を超えた）, busy} */
  function waitInfo(a, p) {
    if (!a) return null;
    const d = a.d || {}, g = a.prog && !a.prog.done ? a.prog : null, vis = (p && p.visual) || "";
    // 前回と比べる時間は、数えている段（読む・集計・ガント・ABC）にいた時間だけ（countMs）。写しを待つ・準備の間は比べず、
    // あとどのくらいも言わない（作った後の採点: 待っているだけのパネルに「前回より長くかかっています」が出た）
    const counting = !!g && ["read", "count", "gantt", "abc"].includes(g.stage);
    const sec = g ? (counting && g.countMs != null ? g.countMs : g.elapsedMs) / 1000 : a.since ? (Date.now() - a.since) / 1000 : 0;
    const prev = counting && g.prevMs ? g.prevMs / 1000 : null;
    // data … どのデータを（狭ければ画面ぜんぶで省く。添え書きの「実績」などが言う）・calc … どの計算を（省かない。段の言葉を短くする lv 3 からは省く）
    const base = { sec, prev, over: !!(prev && sec > prev), busy: !!a.busy, data: "", calc: "", n: null, of: null, what: "" };
    const cp = copyOf(a.d) || a.copy || null;
    if (cp || (a.kind === "copying" && !a.d)) {        // 写しているデータの写し待ち（写した分だけの途中の数）
      const live = g && g.stage === "copy" && g.of ? g : null;
      // 数え方は答えの copy（そのデータ元の写す設備）を先に使う（段の知らせは、答えがまだ無い最初の 2 秒だけ）
      const n = cp ? cp.done : live ? live.n : null, of = cp ? cp.total : live ? live.of : null;
      return { ...base, prev: null, over: false, kind: "copy", verb: "写し待ち", n, of, copy: cp || (live ? { name: srcName(p && p.source), done: n, total: of } : null),
        // 1 台も写し終えていない間は数が出ていないので「いまの数は」と言わない（数の無いパネルが「いまの数は…の分」と言う食い違い）
        what: of ? (n ? `いまの数は写した ${n}/${of} 台の分` : `写した 0/${of} 台・写し終えると数が出ます`) : "共有から写しています", short: of ? `写した ${n}/${of} 台分` : "写し待ち" };
    }
    if (!a.busy) {
      const ref = [d, ...(d.groups || [])].reduce((k, x) => k + ((x && x.mirrors) || []).filter((m) => m && m.refreshing).length, 0);
      return ref ? { ...base, kind: "refresh", verb: "写し直し待ち", what: `いまの数は前の写しの分（${ref} 台）` } : null;
    }
    if (!g) return { ...base, kind: "busy", verb: a.d ? "数え直し" : "数えています" };
    const grp = g.group && (vis === "board" || (p && p.link)) ? g.group : null;
    if (grp) return { ...base, kind: "group", calc: vis === "board" ? "合わせた表を" : "データを", verb: vis === "board" ? "組む" : "合わせる", n: grp[0], of: grp[1], what: `${grp[0]}/${grp[1]} 済み` };
    const nof = g.of > 1 ? { n: g.n, of: g.of, what: `${g.n}/${g.of}${unitOf(g.stage)}` } : {};
    const src = srcName(p && p.source);
    const by = {
      plan: { verb: "準備" },
      copy: { data: src ? `${src}を` : "", verb: "写す" },
      read: { data: src ? `${src}を` : "", verb: "読む" },
      count: { verb: "集計する" },
      gantt: { calc: "稼働のガントを", verb: "組む" },
      abc: { calc: "ABC 分析の品種を", verb: "並べる" },
    }[g.stage] || { verb: "数えています" };
    return { ...base, kind: g.stage, ...by, ...(["plan", "count", "abc"].includes(g.stage) ? {} : nof) };
  }
  const waitShown = (w) => !!w && (!w.busy || w.sec >= WAIT_SHOW || w.kind === "copy");
  /** あとどのくらい（前回からの見込みは「まもなく」「あと約 n 秒」まで。前回が無ければ経過の秒だけ） */
  function etaOf(w) {
    if (w.kind === "copy" || w.kind === "refresh") return "";
    if (w.over) return `<i class="db-wover">前回 ${s1(w.prev)} 秒より長くかかっています（${s1(w.sec)} 秒）</i>`;
    if (w.prev) { const left = w.prev - w.sec; return left < 1 ? "まもなく" : `あと約 ${Math.ceil(left)} 秒`; }
    return `${s1(w.sec)} 秒`;
  }
  /** 字（段 → 何を → あとどのくらい）。lv … 0 全部 / 1（前回）を省く / 2 あとどのくらいを省く / 3 段の言葉を短く / 4 単位も省く。noData … データの名前を省く */
  function waitText(w, lv, noData) {
    if (w.kind === "copy") return lv >= 3 || (lv >= 2 && w.of) ? esc(w.short) : `<b>写し待ち</b> ${esc(noData && w.of ? w.what.replace(/^いまの数は/, "") : w.what)}`;
    const step = `<b>${esc((lv >= 3 ? "" : w.calc) + (lv >= 3 || noData ? "" : w.data) + w.verb)}</b>`;
    // n/m を持たない「何を」は、段の言葉を短くする所（lv 3）で省く。n/m は最後まで残す
    const what = lv >= 3 && !/\d/.test(w.what) ? "" : lv >= 4 ? w.what.replace(/ (台|済み)$/, "") : w.what;
    // 前回より長いことは、lv 3 まで字で言う（lv 4 は円の茶色の輪・説明・道具の行の「前回より長い n 枚」に任せる）
    const eta = w.over ? (lv >= 4 ? "" : lv >= 2 ? '<i class="db-wover">前回より長い</i>' : etaOf(w)) : lv >= 2 ? "" : etaOf(w);
    const detail = lv < 1 && w.prev && !w.over ? `（前回 ${s1(w.prev)} 秒）` : "";
    return [what ? `${step} ${esc(what)}` : step, eta].filter(Boolean).join("・") + detail;
  }
  /** 説明（title）の全文: 段・何を・経過・前回 */
  const waitTitle = (p, w, a) => [titleOf(p), `${w.calc}${w.data}${w.verb} ${w.what}`.trim(), w.kind === "copy" ? "" : `経過 ${s1(w.sec)} 秒`,
    w.prev ? `前回 ${s1(w.prev)} 秒` : "", a && a.d && a.at ? `いま出ている数は ${hm(a.at)} の数` : ""].filter(Boolean).join("・");
  const hm = (t) => { const d = new Date(t || Date.now()); return `${TPA.pad2(d.getHours())}:${TPA.pad2(d.getMinutes())}`; };
  /** 円（字の n/m と同じ量。n/m の無い段は輪だけ・前回を超えたら内側に茶色の輪） */
  const pieStyle = (w) => `--f:${w.of ? Math.round((Math.min(w.n, w.of) / w.of) * 100) : 0}%`;
  const pieClass = (w) => `${w.of ? "" : " is-ring"}${w.over ? " is-over" : ""}`;
  const W = { lv: {}, noData: false };     // 省く段（同じ形・同じ幅のパネルでそろえる）と、データの名前を省くか（画面ぜんぶ）
  const setHtml = (el, html) => { if (el.dataset.h !== html) { el.innerHTML = html; el.dataset.h = html; } };
  /** 1 枚のパネルの円と字を、描き直さずに当て直す（0.5 秒ごと） */
  function paintWait(el, a) {
    const p = panelOf(el.dataset.id), w = waitInfo(a, p), show = waitShown(w);
    // 待っている印（撮影・評価関数が「描き終えたか」を見る。前は回る印 .db-spin と中身の「数えています…」で見ていた）
    if (a && (a.busy || (!a.d && !a.err) || (a.kind === "copying" && !a.d))) el.dataset.wait = "1"; else delete el.dataset.wait;
    el.classList.toggle("is-wait", show);
    const ph = el.querySelector(".db-ph"), sub = el.querySelector(".db-psub"), km = el.querySelector(".db-pb .dp-kmeta:not([hidden])");
    const center = el.querySelector(".db-pb .db-wcenter");
    // 題の頭の点 → 円（合わせた表は点が無いので、待っている間だけ円を置く）
    let dot = ph && ph.querySelector(".db-dot");
    if (show && ph && !dot) { ph.insertAdjacentHTML("afterbegin", `<i class="db-dot is-own" style="--c:${el.style.getPropertyValue("--pc") || "#3f6591"}" aria-hidden="true"></i>`); dot = ph.querySelector(".db-dot"); }
    if (dot) {
      dot.classList.toggle("is-pie", show);
      dot.classList.toggle("is-ring", show && !w.of);
      dot.classList.toggle("is-over", show && w.over);
      if (show) { dot.style.setProperty("--f", pieStyle(w).slice(4)); dot.title = waitTitle(p, w, a); dot.removeAttribute("aria-hidden"); dot.setAttribute("role", "img"); dot.setAttribute("aria-label", dot.title); }
      else if (dot.classList.contains("is-own")) dot.remove();
      else { dot.removeAttribute("title"); dot.removeAttribute("role"); dot.removeAttribute("aria-label"); dot.setAttribute("aria-hidden", "true"); }
    }
    const big = !!center && el.querySelector(".db-pb").clientHeight >= 140;
    if (center) {
      center.hidden = !show || !big;
      if (show && big) setHtml(center, `<i class="db-dot is-pie${pieClass(w)}" style="--c:${dot ? dot.style.getPropertyValue("--c") : "#3f6591"};${pieStyle(w)}" aria-hidden="true"></i>`
        + `<div class="db-wc1">${waitText(w, 1, W.noData).split("・")[0]}</div><div class="db-wc2">${[waitText(w, 0, W.noData).split("・").slice(1).join("・")].filter(Boolean).join("")}</div>`);
      if (show && big) center.title = waitTitle(p, w, a);
    }
    // 添え書きの段の字（数のまだ無い背の高いパネルは真ん中に出したので、ここには出さない）
    const host = sub && !sub.hidden && !sub.dataset.wonly ? sub : km || sub;
    const want = show && !big && host;
    el.querySelectorAll(".db-wst").forEach((x) => { if (!want || x.parentElement !== host) x.remove(); });
    if (sub && sub.dataset.wonly && (!want || host !== sub)) { sub.hidden = true; delete sub.dataset.wonly; }
    if (!want) return;
    if (host === sub && sub.hidden) { sub.hidden = false; sub.dataset.wonly = "1"; }     // 添え書きの無い数字のパネル: 段を出して待ちの字だけ
    let st = host.querySelector(".db-wst");
    if (!st) { host.insertAdjacentHTML("beforeend", '<span class="db-wst"></span>'); st = host.querySelector(".db-wst"); }
    st.title = waitTitle(p, w, a);
    // 入る所まで省く（同じ形・同じ幅のパネルは同じ段にそろえる。データの名前を省くのは画面ぜんぶ）
    const gk = `${host === km ? "k" : "s"}${Math.round(el.clientWidth / 20)}`;
    const pb = el.querySelector(".db-pb");
    const over = () => {
      if (host.scrollWidth > host.clientWidth + 1) return true;
      if (!pb.contains(host)) return false;
      const b = pb.getBoundingClientRect(), r = host.getBoundingClientRect();
      return r.bottom > b.bottom + 1 || host.scrollHeight > host.clientHeight + 1;
    };
    let lv = W.lv[gk] || 0;
    setHtml(st, waitText(w, lv, W.noData));
    if (lv < 1 && over()) setHtml(st, waitText(w, ++lv, W.noData));
    if (!W.noData && over()) { W.noData = true; setHtml(st, waitText(w, lv, true)); }
    while (lv < 4 && over()) setHtml(st, waitText(w, ++lv, W.noData));
    W.lv[gk] = Math.max(W.lv[gk] || 0, lv);
  }
  /** 道具の行: 写している間だけデータ元の札（同じ円）と、「2 / 6 枚 済み・待っている 4 枚・あと約 2 秒」の字 */
  function paintWaitBar() {
    const box = document.querySelector("#dashBar .db-wbar"); if (!box) return;
    const rows = (S.layout ? S.layout.panels : []).filter((p) => S.answers.has(p.id)).map((p) => ({ p, a: S.answers.get(p.id), w: waitInfo(S.answers.get(p.id), p) }));
    const wait = rows.filter((x) => waitShown(x.w));
    box.hidden = !wait.length;
    if (!wait.length) { box.innerHTML = ""; box.title = ""; delete box.dataset.h; W.lv = {}; W.noData = false; return; }
    const done = rows.filter((x) => !x.w).length;
    const copies = [...new Map(wait.filter((x) => x.w.copy).map((x) => [x.w.copy.name, x])).values()];
    const mb = (b) => (b / 1048576).toFixed(b >= 10485760 ? 0 : 1);
    const chips = copies.map((x) => { const c = x.w.copy;
      // あとどのくらい: 答えの leftSec（設備ごとの済んだバイト÷経過から、いちばん遅く終わる設備の残り）を、答えを受け取ってからの時間だけ減らす。
      // 速さがまだ分からない間は、写し始めてからの秒だけ
      const got = x.a.d && copyOf(x.a.d) === c ? x.a.at : x.a.copyAt;   // この見込みを受け取った時刻
      const left = c.leftSec != null ? c.leftSec - (Date.now() - (got || Date.now())) / 1000 : null;
      const eta = left != null ? (left < 1 ? "まもなく" : `あと約 ${Math.ceil(left)} 秒`) : `${s1(x.a.since ? (Date.now() - x.a.since) / 1000 : 0)} 秒`;
      const detail = [c.bytes ? `いま写している設備 ${mb(c.bytes[0])} / ${mb(c.bytes[1])} MB` : "", c.rate ? `${mb(c.rate)} MB/秒` : "",
        c.leftSec == null ? "速さがまだ分からないので、あとどのくらいは写し始めてからの秒で出しています" : ""].filter(Boolean).join("・");
      return `<span class="db-wcopy" title="${esc(`${c.name}: 共有から手元へ写しています（${c.done}/${c.total} 台を写し終えました${detail ? `。${detail}` : ""}）。写し終えた設備から数え、全部を写し終えると正しい数になります`)}">`
        + `<i class="db-dot is-pie" style="--c:${P.colorOf((x.p.visual === "board" ? "work" : x.p.source) || "work")};--f:${Math.round((c.done / Math.max(1, c.total)) * 100)}%" aria-hidden="true"></i>`
        + `<b>${esc(c.name)}</b><span>共有から写しています ${c.done}/${c.total} 台・${eta}</span></span>`; }).join("");
    const lefts = wait.filter((x) => x.w.prev && !x.w.over).map((x) => x.w.prev - x.w.sec);
    const left = lefts.length ? Math.max(...lefts) : null, over = wait.filter((x) => x.w.over).length;
    const txt = `<span class="db-wtxt"><b>${done} / ${rows.length} 枚 済み</b>・待っている ${wait.length} 枚`
      + (left != null ? `・${left < 1 ? "まもなく" : `あと約 ${Math.ceil(left)} 秒`}` : "") + (over ? `・<i class="db-wover">前回より長い ${over} 枚</i>` : "") + "</span>";
    setHtml(box, chips + txt);
    box.title = wait.map((x) => waitTitle(x.p, x.w, x.a)).join("\n");
  }
  function paintWaits() {
    if (!S.active || !S.layout) return;
    S.layout.panels.forEach((p) => { const el = document.querySelector(`#dashGrid .db-p[data-id="${CSS.escape(p.id)}"]`); if (el) paintWait(el, S.answers.get(p.id)); });
    paintWaitBar();
  }
  /** 待っている問い合わせの段を尋ねる（待っている間だけ・1 度に 1 つ・全部の印を 1 回で） */
  let polling = false;
  async function pollProgress() {
    const busy = [...S.answers.values()].filter((a) => a && a.busy && a.ask && a.since && Date.now() - a.since >= 300);
    if (polling || !busy.length) return;
    polling = true;
    try {
      const r = await fetch(`/api/dashboard/progress?ask=${busy.map((a) => encodeURIComponent(a.ask)).join(",")}`, { cache: "no-store" });
      const d = r.ok ? await r.json() : {};
      for (const a of S.answers.values()) if (a && a.busy && a.ask && d.asks && d.asks[a.ask]) a.prog = d.asks[a.ask];
    } catch (_) { /* 尋ねられなくても待ちの字は経過で出る */ } finally { polling = false; }
    paintWaits();
  }
  setInterval(() => {
    if (!S.active) return;
    const vals = [...S.answers.values()];
    if (vals.some((a) => a && a.busy)) pollProgress();
    if (vals.some((a) => a && (a.busy || copyOf(a.d)))) paintWaits();
  }, 500);
  /** パネルを描く。組み・答え・大きさ・編集の様子が前に描いた時と同じなら描かない（force で必ず） */
  function paintPanel(id, force = false) {
    const p = panelOf(id), el = document.querySelector(`#dashGrid .db-p[data-id="${CSS.escape(id)}"]`);
    if (!p || !el) return;
    queueMicrotask(() => window.DashDrill?.sync());     // 明細の印と置き場（版 3.126.0。描き直しで印が作り直される）
    const a1 = S.answers.get(id), bd = el.querySelector(".db-pb");
    const sig = canon([{ ...p, x: 0, y: 0 }, a1 ? a1.n : 0, el.clientWidth, el.clientHeight, bd.clientWidth, bd.clientHeight, S.edit, S.editing === id, S.confirm, flatOn(id), quickOf(id), sliceOf(p), picksOn(p), p.visual === "slicer" ? pickOf(id) : 0, S.sources.length]);
    if (!force && el._sig === sig) return;
    el._sig = sig;
    // 形を替えた直後は、前の形の答え（合わせた表の答えとふつうの答えは形が違う）では描かない（引き直した答えを待つ）
    const a0 = S.answers.get(id), a = a0 && a0.d && (p.visual === "board") !== !!a0.d.groups ? { ...a0, d: null, err: "" } : a0;
    const ph = el.querySelector(".db-ph");
    ph.innerHTML = headHtml(p, a, el.clientWidth);
    el.setAttribute("aria-label", titleOf(p));
    // 添え書き（元・期間・条件）は見出しの下の 2 行目（見出しは題と操作だけで 1 行）。数字の形は数の下に出す
    const meta = metaOf(asked(p), a), subEl = el.querySelector(".db-psub");
    subEl.hidden = !meta || p.visual === "kpi"; subEl.textContent = meta; subEl.title = meta;
    // JSON の列を分けた表のパネル（版 3.120.0）: 何を何行に分け、何行を数えていないか。語の途中で折らずに、入らなければ「▲ n 行…」を次の段の頭に
    const jx = window.JsonExpand && JsonExpand.note(S.sources.find((x) => x.key === p.source), S.sources);
    subEl.classList.toggle("has-jx", !!jx && p.visual !== "kpi");
    if (jx && p.visual !== "kpi") {
      subEl.hidden = false;
      subEl.innerHTML = `<span>${esc(jx[0])}</span>${jx[1] ? `<span class="db-jxn">${esc(jx[1])}</span>` : ""}${jx[2] ? `<span class="db-jxwarn">${esc(jx[2])}</span>` : ""}`;
      subEl.title = [meta, ...jx].filter(Boolean).join("\n");
    }
    // 効いている絞り込みの札（見出しの下。× で 1 つずつ外す）
    const qc = Q.chips(quickOf(id)), qEl = el.querySelector(".db-pq"), hit = Q.sliceHits(p, sliceOf(p), canEquip), sl = sliceState();
    // スライサーが効いているパネルには札（外すのは道具の行のスライサーで）
    // スライサーが効いているパネルは、見出しの題の横に札（段を増やさない: 1 段の数字のパネルで数が隠れた）。外すのは道具の行のスライサーで
    // 期間は「元の期間→スライサーの期間」（前日→9月・今月→9月。2 回目の採点: 前日と今月のパネルが同じ題と数に見えた）
    // パネルのスライサーで絞られているパネルも同じ札に「列 値」を足す（版 3.52.0。「条件 1」だけでは何で絞ったか分からない）
    const pk = picksOn(p).map((x) => `${x.column === "@equip" ? "設備" : x.column} ${x.values.slice(0, 2).join("・")}${x.values.length > 2 ? ` ほか ${x.values.length - 2}` : ""}`);
    const sw = [hit.period ? `${ownPeriod(p) ? ownPeriod(p) + "→" : ""}${sliceWord(sl.period)}` : "", hit.equip ? eqWord(sl.equips) : ""].concat(pk).filter(Boolean).join("・");
    el.classList.toggle("is-sliced", !!sw);
    const h3 = el.querySelector(".db-ph h3");
    const badgeHtml = sw ? `<span class="db-sbadge" title="スライサー（${esc(sw)}）で数えています。外すのは道具の行のスライサーか、スライサーのパネルで"><svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 3h12l-4.5 5.2V13l-3 1.2V8.2z"/></svg>${esc(sw)}</span>` : "";
    // 形ごとの題の横の札（稼働のパネルは全体の稼働率。dashboard-ops.js）
    const own = a && a.d && window.DashOps ? DashOps.badge(p, a.d) : "";
    if (own && h3) h3.insertAdjacentHTML("afterend", own);
    if (sw && h3) h3.insertAdjacentHTML("afterend", badgeHtml);
    // 題が切れるなら、印を絵だけに畳む（中身は印の説明に。3 回目の採点: 1280 の数字のパネルで「9月 の実績…」と切れた）・形の札は内訳を隠す
    const tb = el.querySelector(".db-ph h3"), sb = el.querySelector(".db-ph .db-sbadge"), ob = el.querySelector(".db-ph .og-badge");
    if (tb && ob && tb.scrollWidth > tb.clientWidth + 1) ob.classList.add("is-short");
    const nb = el.querySelector(".db-ph .og-nbadge");                // 区間なしの札も、題が切れるなら設備の名前を隠す（説明に残る）
    if (tb && nb && tb.scrollWidth > tb.clientWidth + 1) nb.classList.add("is-short");
    if (tb && sb && tb.scrollWidth > tb.clientWidth + 1) sb.classList.add("is-icon");
    // 編集で題が切れるなら、操作を「⋯」1 つに畳む（2026-10-dashslice の 2 回目の採点: 1280 の数字のパネルで題が「前日の実績…」と切れた）
    const t3 = el.querySelector(".db-ph h3");
    if (S.edit && t3 && t3.scrollWidth > t3.clientWidth + 1 && !ph.querySelector("[data-db-more]")) {
      ph.innerHTML = headHtml(p, a, el.clientWidth, true);
      if (own) ph.querySelector("h3").insertAdjacentHTML("afterend", own.replace('class="og-badge"', 'class="og-badge is-short"').replace('class="og-nbadge"', 'class="og-nbadge is-short"'));
      if (sw) ph.querySelector("h3").insertAdjacentHTML("afterend", badgeHtml.replace('class="db-sbadge"', 'class="db-sbadge is-icon"'));
    }
    qEl.hidden = !qc.length;
    qEl.innerHTML = qc.map((c) => `<span class="db-qchip">${esc(c.text)}<button type="button" data-db-qdrop="${esc(c.key)}" aria-label="「${esc(c.text)}」の絞り込みを外す">×</button></span>`).join("");
    const body = el.querySelector(".db-pb"), foot = el.querySelector(".db-pf");
    const size = { w: body.clientWidth, h: body.clientHeight };
    let note = "";
    if (!a || (!a.d && !a.err)) body.innerHTML = '<div class="db-wcenter" hidden></div>';     // 待ちの円と字は paintWait が入れる（版 3.97.0）
    else if (a.err && !a.d) body.innerHTML = errHtml(a);
    else {
      body.classList.toggle("is-busy", !!a.busy);
      note = p.visual === "board" ? P.board(body, p, a.d, size.h) : P.render(body, viewOf(p), a.d, size, p.visual === "kpi" ? meta : "");
    }
    foot.hidden = !note; foot.textContent = note || ""; foot.title = note || "";
    if (note && body.clientHeight < size.h - 2) {          // 下の知らせの分だけ低くなった: もう一度、新しい高さで描く
      if (a && a.d && p.visual === "board") P.board(body, p, a.d, body.clientHeight);
      else if (a && a.d) P.render(body, viewOf(p), a.d, { w: body.clientWidth, h: body.clientHeight }, p.visual === "kpi" ? meta : "");
    }
    // 合計（全体）で見ている間は、添え書きの行の右に知らせ（高い図も低い図も同じ置き場。図の高さを変えない。
    //   採点「長期推移の残りの指摘」〈2026-12-longterm2〉2 回目で決めた J。前は高い図は図の左上・低い図は凡例の行の頭で、置き場が違った）
    if (flatOn(id) && canFlat(p, a)) { subEl.hidden = false; subEl.insertAdjacentHTML("beforeend", `<span class="db-flatnote">${flatWord(p)}</span>`); }
    // 組んでいる数字のパネル: 選んだ置き方で数が小さくなりすぎたら、組む所の ④ で知らせる（版 3.96.0。置き方は替えない）
    if (S.editing === id && p.visual === "kpi") { const k = body.querySelector(".dp-kpi"); E.kfit(k && k.dataset.ktight ? k.dataset.ktight : ""); }
    paintWait(el, a1);
    paintWaitBar();
  }
  const md = (d) => (d ? `${+d.slice(5, 7)}/${+d.slice(8, 10)}` : "");
  /** スライサーの期間の短い字（日付で決めた期間は 10/5〜10/20・1 日だけなら 10/20。版 3.52.0） */
  const sliceWord = (per) => (per.kind === "range" ? (per.from === per.to || !per.to ? md(per.from) : `${md(per.from)}〜${md(per.to)}`) : P.PERIOD_N[per.kind] ? P.periodWord(per) : per.kind === "month" || per.kind === "this_month" || per.kind === "last_month" ? D.monthName(D.backOf(per), today()) : { today: "今日", yesterday: "前日" }[per.kind] || "");
  /** 設備の並びの短い字: 設備グループとちょうど同じならグループの名前（スライサーの札と同じ言葉）、ほかは 3 つまで */
  const eqWord = (list) => { const g = D.groupsOf(S.tree || {}, (sliceState() || {}).set).find((x) => !x.none && D.same(x.members, list)); return g ? g.name : `${list.slice(0, 3).join("・")}${list.length > 3 ? ` ほか ${list.length - 3}` : ""}`; };
  function errHtml(a) {
    if (a.kind === "copying") return '<div class="db-wcenter" hidden></div>';     // 写し待ち: 円と字は paintWait（版 3.97.0）
    return `<div class="dp-err"><b>数えられませんでした</b><span>${esc(a.err)}</span><button type="button" class="pv-btn" data-db-edit>パネルを組み直す</button></div>`;
  }

  /* ---------------- 道具の行 ---------------- */
  function paintBar() {
    const bar = $("#dashBar"); if (!bar) return;   // 道具の行（.db-tools）
    const it = current(), std = it && String(it.id) === String(S.standardId);
    const t = S.at ? new Date(S.at) : null, when = t ? `${TPA.pad2(t.getHours())}:${TPA.pad2(t.getMinutes())}` : "";
    const st = curSet(), ds = setDash(st);
    const icon = `<svg viewBox="0 0 16 16" aria-hidden="true"><rect x="2" y="2" width="5" height="5" rx="1"/><rect x="9" y="2" width="5" height="5" rx="1"/><rect x="2" y="9" width="5" height="5" rx="1"/><rect x="9" y="9" width="5" height="5" rx="1"/></svg>`;
    // セットを使っているとき（版 3.46.0）: 選ぶ札はセットの名前、ダッシュボードは右のタブ（いまの物がセットの外なら、点線のタブで足して見せる）
    // セットの札とタブは 1 つの枠（束の名前とその中身を 1 つの塊に。同じ G）
    const pick = st && !S.edit
      ? `<div class="db-setbox"><button type="button" class="db-pick is-set" data-db-pick aria-haspopup="true" aria-expanded="${S.pop === "pick"}" title="セットを替える・作る・★標準にする／ダッシュボードをセットに入れる・外す">`
        + `${icon}<b>${esc(st.name)}</b><small>セット・${esc(SCOPE_NAME[st.scope] || "")}</small>${String(st.id) === String(S.setStd) ? '<i class="db-std" title="標準のセット（アプリを開いたときに出す物）">★</i>' : ""}<i aria-hidden="true">▾</i></button>`
        + `<div class="db-tabs" role="tablist" aria-label="セットのダッシュボード">${ds.map((x, i) => `<button type="button" role="tab" class="db-tab${String(x.id) === String(S.id) ? " on" : ""}" aria-selected="${String(x.id) === String(S.id)}" data-db-tab="${esc(String(x.id))}" title="${esc(x.name)}">${esc(x.name)}</button>`).join("")}`
        + (it && !ds.some((x) => String(x.id) === String(it.id)) ? `<button type="button" role="tab" class="db-tab is-out on" aria-selected="true" title="セットに入っていないダッシュボード（▾ の面でセットに入れられます）">${esc(it.name)}</button>` : "") + "</div></div>"
      : `<button type="button" class="db-pick" data-db-pick aria-haspopup="true" aria-expanded="${S.pop === "pick"}" title="ほかのダッシュボードを開く・標準にする・名前を変える・消す・セットを使う">`
      + `${icon}<b>${esc(it ? it.name : "ダッシュボード")}</b>${it ? `<small>${esc(SCOPE_NAME[it.scope] || "")}${it.builtin ? "・組み込み" : it.replaces ? "・組み込みと入れ替え" : ""}</small>` : ""}${std ? '<i class="db-std" title="標準（最初に開く物）">★</i>' : ""}<i aria-hidden="true">▾</i></button>`;
    const msg = `<span class="db-msg" aria-live="polite">${esc(S.msg)}</span>`;
    if (!S.edit) {
      bar.innerHTML = pick + (S.skip || "") + msg + `<span class="db-wbar" hidden></span><span class="db-sp"></span>${barCfg().off && S.layout ? D.cfgBtn(sliceInfo(), true) : ""}<small class="db-when" title="出ているあいだは 1 分ごとに引き直します">${when ? `${when} の数` : ""}</small>`
        + (isScroll() && FLOW().more === "tool" ? `<button type="button" class="pv-btn db-moreb" data-db-scrolldown title="1 画面分 下へ送ります（ホイールでも送れます）" hidden></button>` : "")
        + `<button type="button" class="pv-btn" data-db-refresh title="いま引き直す">↻ 引き直す</button>`
        // ダッシュボードが 1 つも無いときは「編集」を出さない（何を編集するのか分からない。空の画面の知らせから作る・戻す）
        + (it ? `<button type="button" class="btn-primary db-editbtn" data-db-editmode title="パネルを足す・動かす・大きさを変える・組む">編集</button>` : "");
      paintWaitBar();
      paintSlicer();
      paintScrollState();
      return;
    }
    const rows = flowCtl();
    const canSave = canSaveIt(it);
    const leave = S.confirm === "leave"
      ? `<span class="db-armed">変えた所を捨てますか</span><button type="button" class="btn-ghost" data-db-stay>戻る</button><button type="button" class="pv-btn is-danger" data-db-discard>捨てる</button>`
      : `<button type="button" class="btn-ghost" data-db-leave>${dirty() ? "やめる" : "編集を終える"}</button>`;
    paintSlicer();
    const sl = sliceState(), sw = sl ? [sl.period && sl.period.kind ? sliceWord(sl.period) : "", (sl.equips || []).length ? eqWord(sl.equips) : ""].filter(Boolean).join("・") : "";
    bar.innerHTML = pick + (S.skip || "") + `<span class="db-editing">編集中</span>`
      + (sw ? `<button type="button" class="ds-mini" data-ds-clear title="スライサー（${esc(sw)}）が効いています。押すと外します">スライサー ${esc(sw)} ×</button>` : "")
      + `<button type="button" class="pv-btn" data-db-add title="空いた所にパネルを足して、組む所を開きます">＋ パネル</button>${rows}`
      + `<button type="button" class="pv-btn" data-ds-cfg aria-haspopup="dialog" title="帯のスライサーを出す・出さない／出す物（このダッシュボードの設定。保存すると全員）／列の値で絞るパネルを足す">スライサー${barCfg().off ? " OFF" : ""} ▾</button>`
      + `<button type="button" class="pv-btn" data-db-undo${S.history.length ? "" : " disabled"} title="元に戻す（Ctrl+Z）">元に戻す</button>`
      + msg + `<span class="db-sp"></span>${leave}`
      + (canSave ? `<button type="button" class="btn-primary" data-db-save${dirty() ? "" : " disabled"}${it.builtin ? ` title="${esc(swapWord(it))}"` : ""}>保存</button>` : "")
      + `<button type="button" class="${canSave ? "pv-btn" : "btn-primary"}" data-db-saveas aria-haspopup="true" title="名前を付けて、別のダッシュボードとして保存します">名前を付けて保存…</button>`;
  }
  /** スライサーの帯（道具の行の下の細い帯。2026-10-dashslice の 3 回目で決めた C2）。編集のときは出さない（道具の行の「スライサー … ×」で分かる）。
      帯にも入り切らない狭い窓だけ、詰めた形（選ぶ欄） */
  function paintSlicer() {
    const w = $("#dashSlicer"); if (!w) return;
    w.hidden = !!S.edit || !S.layout || !!barCfg().off;
    if (w.hidden) return;
    w.innerHTML = D.barHtml(sliceState(), sliceInfo());
    if (w.scrollWidth > w.clientWidth + 1) w.innerHTML = D.compactHtml(sliceState(), sliceInfo());
  }
  // 道具の行の知らせ（6 秒で消える）。消えたとき（say("") でも）、後に回した急がない知らせ（sayLater）があれば次に出す（版 3.135.0）。
  // 知らせの欄はここだけで書く（S.msg を直に書くと 6 秒の消しが置かれず、後に回した知らせが次の say まで出ない。版 3.135.0 の作った後の採点の割れ b）
  function say(t) {
    S.msg = t || ""; const m = document.querySelector("#dashBar .db-msg"); if (m) m.textContent = S.msg; clearTimeout(say.t);
    if (t) say.t = setTimeout(() => say(""), 6000);
    else sayNext();
  }
  say.later = [];
  /** 後に回した知らせを 1 つ出す: 知らせの欄が空で、編集中でないときだけ（編集中は出さずに、編集を終えて描き直したとき〈paint〉へ回す） */
  function sayNext() {
    if (S.msg || S.edit || !say.later.length) return;
    const [next, shown] = say.later.shift(); say(next); if (shown) shown();
  }
  /** 急がない知らせ: 知らせの欄が空なら今出し、ほかの知らせを出している間・編集中は、後に回す（上書きして読めなくしない）。shown は出したときに呼ぶ */
  const sayLater = (t, shown) => { say.later.push([t, shown]); sayNext(); };

  /* ---------------- 浮かぶ面（ダッシュボードを選ぶ・名前を付けて保存・1 枚の表の条件） ---------------- */
  let popEl = null, popOff = null;
  function closePop() { if (popOff) popOff(); popOff = null; if (popEl) popEl.remove(); popEl = null; S.pop = null; paintBar(); }
  /** anchor … 開く元の要素か、その選び方（字）。前の面を閉じると道具の行を描き直すので、要素はそのあとで探し直す
      （描き直しで外れた要素の下に開いて、面が左上に出ていた: 2026-10-dashslice の 1 回目の採点） */
  function openPop(kind, anchor, html, cls = "") {
    const sel = typeof anchor === "string" ? anchor : null;
    closePop();
    if (sel || !anchor.isConnected) anchor = document.querySelector(sel || `[data-db-${kind}]`) || anchor;
    S.pop = kind;
    popEl = document.createElement("div");
    popEl.className = `db-pop ${cls}`; popEl.setAttribute("role", "dialog");
    popEl.innerHTML = html;
    document.body.append(popEl);
    TPA.placeBelow(popEl, anchor);
    popOff = TPA.dismissable(popEl, closePop, { keep: { contains: (t) => !!(t && t.closest && t.closest(kind === "slice" ? "[data-ds-pick]" : kind === "date" ? "[data-ds-date]" : kind === "cfg" ? "[data-ds-cfg]" : `[data-db-${kind}]`)) } });
    popEl.addEventListener("click", onPopClick);
    popEl.addEventListener("change", onPopChange);
    paintBar();
    return popEl;
  }
  function pickHtml() {
    const it = current(), st = curSet();
    const row = (x) => `<button type="button" class="db-li${String(x.id) === String(S.standardId) ? " is-std" : ""}${String(x.id) === String(S.id) ? " on" : ""}" data-db-open="${esc(String(x.id))}">`
      + `<b>${esc(x.name)}</b>${starHtml(x)}`
      // いまのセットのタブに入っている物に印（同じ採点: 面の中で、どれがセットに入っているかが見えなかった）
      + `${x.replaces ? `<i class="db-swap" title="組み込みの「${esc(x.name)}」の代わりに出しています（▾ の「組み込みに戻す」で戻せます）">組み込みと入れ替え</i>` : ""}`
      + `${inItems(st, x) ? `<i class="db-inset" title="いまのセット「${esc(st.name)}」のタブに入っています">タブ</i>` : ""}<small>${x.body.panels.length} 枚${x.builtin ? "・組み込み" : ""}</small></button>`;
    const list = SCOPE_ORDER.map((k) => { const xs = S.list.filter((x) => x.scope === k); return xs.length ? `<div class="db-lg">${groupHead(k)}${xs.map(row).join("")}</div>` : ""; }).join("");
    const canStd = it && !it.builtin && it.canEdit && String(it.id) !== String(S.standardId);
    // 消す（版 3.48.0）: 組み込みは一覧から外す（開発者は全員の・ほかの人は自分の）。入れ替えた物は「組み込みに戻す」も
    const canDel = it && (it.builtin ? canSaveIt(it) : it.canEdit);
    const swapped = it && it.replaces && it.canEdit;
    // 面は 2 列（左＝セット・右＝ダッシュボード。2026-10-sets の 2 回目で決めた G: 1 列では 1280 で面の下が画面の外へ切れた）
    return `<div class="db-pcol">${setsHtml()}</div><div class="db-pcol"><div class="db-pophead"><b>ダッシュボード</b><small>${STAR_RULE}</small></div>${list}`
      + `<div class="db-popacts">${canStd ? `<button type="button" class="pv-btn" data-db-std title="アプリを開いたときに「${esc(it.name)}」を出します（${esc(SCOPE_NAME[it.scope])}の★）">★ 最初に開く物にする</button>` : ""}`
      + `<button type="button" class="pv-btn" data-db-new title="パネルの無いダッシュボードを、編集で作り始めます">＋ 空から作る</button>`
      + (swapped ? `<button type="button" class="pv-btn" data-db-unswap title="入れ替えた物を消して、組み込みの「${esc(it.name)}」に戻します">組み込みに戻す</button>` : "")
      + (canDel ? `<button type="button" class="pv-btn is-danger${S.confirm === "remove" ? " is-armed" : ""}" data-db-remove title="${esc(it.builtin || it.replaces ? `${hideWord()}（「外した組み込み」から戻せます）` : "")}">${S.confirm === "remove" ? "もう一度押すと消えます" : "いまの物を消す"}</button>` : "") + "</div>"
      + hiddenHtml() + "</div>";
  }
  /** 置き場の見出し（名前と、だれに見えて・だれが直せるか） */
  const groupHead = (k) => TPA.scope.head(k);
  /** ★: いま効いている物（最初に開く）は塗り、★を付けたが先の置き場の★に負けている物は白抜き（なぜ開かないかが見える） */
  const starHtml = (x) => (String(x.id) === String(S.standardId) ? '<i class="db-std" title="アプリを開いたときに最初に出す物">★ 最初に開く</i>'
    : x.standard ? `<i class="db-std is-off" title="★を付けていますが、${esc(SCOPE_NAME[(byId(S.standardId) || {}).scope] || "先の置き場")}の★が先に効いています">☆</i>` : "");
  /* ---- 組み込みを外す・入れ替える（版 3.48.0。利用者の要望 2026-10-21 の 3 回目の 1） ---- */
  const swapWord = (it) => `組み込みの「${it.name}」を、直した物と入れ替えます（${S.canEditDefault ? "全員の一覧で。全員の既定" : "自分の一覧だけ"}）`;
  const hideWord = () => (S.canEditDefault ? "全員の一覧から外します（全員の既定）" : "自分の一覧から外します");
  /** 外した組み込みの並びと「戻す」（戻せるのは、外した置き場を書ける人） */
  function hiddenHtml() {
    const xs = S.hidden || [];
    if (!xs.length) return "";
    const ok = (x) => (x.scope === "default" ? S.canEditDefault : !!S.login);
    return `<div class="db-lg db-hid"><span>外した組み込み</span>${xs.map((x) => `<div class="db-hidli"><b>${esc(x.name)}</b><small>${x.scope === "default" ? "全員の一覧から" : "自分の一覧から"}</small>`
      + `<button type="button" class="pv-btn" data-db-unhide="${esc(x.id)}" data-scope="${x.scope}"${ok(x) ? "" : ' disabled title="全員の一覧から外した物を戻せるのは、開発者だけです"'}>戻す</button></div>`).join("")}</div>`;
  }
  /** 外した組み込みの鍵を書く（scope の分を keys に） */
  async function writeHidden(scope, keys) {
    const r = await fetch("/api/dashboards-hidden", TPA.json("PUT", { scope, keys }));
    if (!r.ok) { say("✕ " + ((await r.json().catch(() => ({}))).error || `書けませんでした（${r.status}）`)); return false; }
    await loadList();
    return true;
  }
  const hiddenKeys = (scope) => (S.hidden || []).filter((x) => x.scope === scope).map((x) => x.id.slice(2));
  /** セットの段（面の上）: セットの並び（自分・共通・共通デフォルト。★標準）と「使わない」・いまのセットの操作 */
  function setsHtml() {
    const st = curSet(), it = current(), ds = setDash(st), inSet = inItems(st, it);
    // 置き場の言葉はダッシュボードと同じ（自分・共通・共通デフォルト。2026-10-sets の 1 回目の採点: 札は「共通デフォルト」・面は「標準のセット」で揃っていなかった）
    const row = (x) => `<button type="button" class="db-li db-setli${String(x.id) === String(S.setId) ? " on" : ""}" data-db-set="${esc(String(x.id))}">`
      + `<b>${esc(x.name)}</b>${String(x.id) === String(S.setStd) ? '<i class="db-std" title="アプリを開いたときに最初に出すセット">★ 最初に開く</i>' : ""}<small>${setDash(x).length} 枚</small>`
      // 中のダッシュボードの名前（開かずに中身が分かる。同じ G）
      + `<span class="db-setin">${esc(setDash(x).map((d) => d.name).join("・"))}</span></button>`;
    const list = SCOPE_ORDER.map((k) => { const xs = S.sets.filter((x) => x.scope === k); return xs.length ? `<div class="db-lg">${groupHead(k)}${xs.map(row).join("")}</div>` : ""; }).join("");
    const none = `<button type="button" class="db-li${S.setId == null ? " on" : ""}" data-db-set=""><b>セットを使わない</b><small>1 枚ずつ開く</small></button>`;
    const pos = st && it ? st.body.items.indexOf(itemKey(st, it)) : -1;
    const acts = st ? `<div class="db-popacts db-setacts">`
      // 何に効くかを名前で言う（同じ 1 回目の採点: 外す・左へ・右へが、どのダッシュボードに効くのかを推測させた）
      + (st.canEdit ? (inSet ? `<span class="db-setfor">「${esc(it.name)}」のタブ</span><button type="button" class="pv-btn" data-db-setmove="-1"${pos > 0 ? "" : " disabled"} title="「${esc(it.name)}」のタブを左へ">← 左へ</button><button type="button" class="pv-btn" data-db-setmove="1"${pos >= 0 && pos < st.body.items.length - 1 ? "" : " disabled"} title="「${esc(it.name)}」のタブを右へ">右へ →</button>`
        + `<button type="button" class="pv-btn" data-db-setout title="「${esc(it.name)}」を、このセットのタブから外します">− セットから外す</button>`
        : `<button type="button" class="pv-btn" data-db-setin${it && ds.length < S.setMax ? "" : " disabled"} title="いまのダッシュボードを、このセットのタブの最後に足します">＋「${esc(it ? it.name : "")}」をセットに入れる</button>`) : "")
      + (String(st.id) !== String(S.setStd) && st.canEdit ? '<button type="button" class="pv-btn" data-db-setstd title="アプリを開いたときに、このセットを出します">★ 最初に開くセットにする</button>' : "")
      + (st.canEdit ? `<button type="button" class="pv-btn is-danger${S.confirm === "setdel" ? " is-armed" : ""}" data-db-setdel>${S.confirm === "setdel" ? "もう一度押すと消えます" : "このセットを消す"}</button>` : "")
      + "</div>" : "";
    return `<div class="db-pophead"><b>セット</b><small>いくつかのダッシュボードの束。道具の行のタブで切り替えます（★の決まりはダッシュボードと同じ）</small></div>`
      + `<div class="db-lg">${none}</div>${list}${acts}`
      + `<div class="db-popacts"><button type="button" class="pv-btn" data-db-setsave title="${st ? "いまのセットのタブの並びを、名前を付けて別のセットとして置きます" : "いまのダッシュボードから、新しいセットを作ります"}">＋ セットとして保存…</button></div>`;
  }
  function setSaveHtml() {
    const st = curSet(), it = current();
    const items = st ? st.body.items.slice() : it ? [String(it.id)] : [];
    const opt = (k, n, ok, why) => `<label class="db-radio${ok ? "" : " is-off"}" title="${esc(ok ? "" : why)}"><input type="radio" name="dbSetScope" value="${k}"${k === (S.canEditDefault ? "default" : "me") ? " checked" : ""}${ok ? "" : " disabled"}>${n}</label>`;
    const names = items.map((k) => (S.list.find((x) => String(x.id) === String(k)) || {}).name).filter(Boolean);
    return `<div class="db-pophead"><b>セットとして保存</b><small>${esc(names.join("・") || "（ダッシュボードがありません）")} をタブに並べたセットを置きます</small></div>`
      + `<label class="db-field">名前<input id="dbSetName" maxlength="40" value="${esc(st ? `${st.name} のコピー` : "わたしのセット")}"></label>`
      + scopeField("dbSetScope", S.canEditDefault ? "default" : "me")
      + `<label class="pv-ck"><input type="checkbox" id="dbSetStd" checked>★ 最初に開くセットにする</label>`
      + `<div class="db-popacts"><span class="db-sp"></span><button type="button" class="btn-primary" data-db-dosetsave data-items="${esc(JSON.stringify(items))}">保存</button></div><p class="db-poperr" aria-live="polite"></p>`;
  }
  /** 置き場の選び（名前と、だれに見えて・だれが直せるか。書けない置き場は理由を添えて押せない） */
  function scopeField(name, cur) {
    const ok = { me: [!!S.login, "ログイン ID が分かりません"], all: [S.canEditCommon, "全員（共有）に置けるのは、マスタを書ける権限の人だけです"], default: [S.canEditDefault, ""] };
    return `<div class="db-field"><span>置き場</span>${SCOPE_ORDER.filter((k) => k !== "default" || S.canEditDefault).map((k) => `<label class="db-radio${ok[k][0] ? "" : " is-off"}" title="${esc(ok[k][0] ? "" : ok[k][1])}">`
      + `<input type="radio" name="${name}" value="${k}"${k === cur ? " checked" : ""}${ok[k][0] ? "" : " disabled"}><b>${scopeIcon(k)}${SCOPES[k].name}</b>`
      + `<small><i>見える</i>${SCOPES[k].see}<br><i>直せる</i>${SCOPES[k].edit}</small></label>`).join("")}</div>`;
  }
  function saveAsHtml() {
    const it = current();
    // 最初の置き場と名前: いまの物の置き場（書けるなら）と名前。同じ名前なら「上書き」と出る（版 3.49.0: 前は必ず「〜 のコピー」・自分で、
    // 「標準」と打ち直しても別の物が増えた）
    const scope = it && (it.builtin ? swapScope() : it.canEdit ? it.scope : "me") || "me";
    return `<div class="db-pophead"><b>名前を付けて保存</b><small>同じ置き場に同じ名前があれば上書きします</small></div>`
      + `<label class="db-field">名前<input id="dbSaveName" maxlength="40" value="${esc(it ? it.name : "わたしのダッシュボード")}"></label>`
      + scopeField("dbScope", scope)
      + `<label class="pv-ck"><input type="checkbox" id="dbSaveStd"${it && String(it.id) === String(S.standardId) ? " checked" : ""}>★ 最初に開く物にする</label>`
      + `<div class="db-saveplan" id="dbSavePlan" aria-live="polite"></div>`
      + `<div class="db-popacts"><span class="db-sp"></span><button type="button" class="btn-primary" data-db-dosave>保存</button></div><p class="db-poperr" aria-live="polite"></p>`;
  }
  /** 名前を付けて保存の行き先（版 3.49.0）: 同じ置き場の同じ名前 → 上書き／組み込みと同じ名前（自分だけ・全員の既定）→ 組み込みの代わり（上書き）／ほか → 新しく。
      ★を付けるとき、先の置き場に★があれば、その★に負けることと、外せるなら外す選びを返す */
  function savePlan(name, scope, star) {
    const same = S.list.find((x) => !x.builtin && x.scope === scope && x.name === name);
    const builtinNames = new Set(S.list.filter((x) => x.builtin || x.replaces).map((x) => x.name).concat((S.hidden || []).map((x) => x.name)));
    const plan = same ? { kind: "over", row: same, ok: same.canEdit }
      : scope !== "all" && builtinNames.has(name) ? { kind: "swap", ok: true } : { kind: "new", ok: true };
    const top = byId(S.standardId);
    plan.beaten = star && top && !top.builtin && SCOPE_ORDER.indexOf(top.scope) < SCOPE_ORDER.indexOf(scope) && (!same || String(top.id) !== String(same.id)) ? top : null;
    return plan;
  }
  function paintSavePlan() {
    const el = popEl && popEl.querySelector("#dbSavePlan"); if (!el) return;
    const name = (popEl.querySelector("#dbSaveName").value || "").trim(), scope = (popEl.querySelector('input[name="dbScope"]:checked') || {}).value || "me";
    const p = savePlan(name, scope, popEl.querySelector("#dbSaveStd").checked), btn = popEl.querySelector("[data-db-dosave]");
    const where = `「${esc(name)}」〔${SCOPE_NAME[scope]}〕`;
    el.className = `db-saveplan is-${p.kind}`;
    // 行き先（新しく・上書き）は主のボタンが言う（2026-10-dashsave の G）。帯は、書けない・★が負けるときだけ
    el.innerHTML = (name && !p.ok ? `<span class="db-planno">${where}は直せない置き場の物です。別の名前にしてください</span>` : "")
      + (p.beaten ? `<label class="pv-ck db-unstar"><input type="checkbox" id="dbUnstar"${p.beaten.canEdit ? " checked" : " disabled"}>`
        + `「${esc(p.beaten.name)}」〔${SCOPE_NAME[p.beaten.scope]}〕の★を外す<small>${p.beaten.canEdit ? "外さないと、アプリを開いたときはそちらが先に出ます" : "その★が先に効くので、アプリを開いたときはそちらが出ます（外せるのは直せる人だけ）"}</small></label>` : "");
    if (btn) {
      const at = `「${name}」〔${SCOPE_NAME[scope]}〕`;
      btn.textContent = name ? `${at}に${p.kind === "new" ? "保存" : "上書き保存"}` : "保存";
      btn.dataset.plan = p.kind;
      btn.title = p.kind === "swap" ? `組み込みの「${name}」を、いまの並びで置き換えます（${scope === "me" ? "自分の一覧だけ" : "全員の一覧"}。▾ の「組み込みに戻す」で戻せます）`
        : p.kind === "over" ? `${at}を、いまの並びで上書きします` : `${at}として新しく置きます`;
      btn.disabled = !name || !p.ok;
    }
  }
  /** スライサーの「設備…」の面のチェック */
  function onPopChange(e) {
    const x = e.target, sl = { ...(sliceState() || {}) }, eq = new Set(sl.equips || []);
    if (x.matches("#dbSaveName, [name=dbScope], #dbSaveStd")) { paintSavePlan(); return; }
    if (x.matches("[data-ds-set]")) { setSlice({ ...sl, set: x.value }); return; }
    // 暦の打つ欄: 「から」は始めの日として覚えるだけ（続けて「まで」を打てるよう、描き直さない）・「まで」を打つと当たる
    if (x.matches("[data-ds-from]")) { cal.from = x.value || ""; return; }
    if (x.matches("[data-ds-to]")) { const a = popEl.querySelector("[data-ds-from]").value; if (a && x.value) setRange(a, x.value); return; }
    if (x.matches("[data-ds-on]")) { setBarCfg({ off: !x.checked }); return; }
    if (x.matches("[data-ds-part]")) { const cur = barParts(); setBarCfg({ parts: D.PART_KEYS.filter((k) => (k === x.dataset.dsPart ? x.checked : cur.includes(k))) }); return; }
    if (x.matches("[data-ds-eq]")) { if (x.checked) eq.add(x.dataset.dsEq); else eq.delete(x.dataset.dsEq); }
    else if (x.matches("[data-ds-gck]")) { const g = D.groupsOf(S.tree || {}, sl.set).find((y) => y.name === x.dataset.dsGck); (g ? g.members : []).forEach((m) => (x.checked ? eq.add(m) : eq.delete(m))); }
    else return;
    const names = (S.tree && S.tree.names) || [];
    setSlice({ ...sl, equips: names.filter((n) => eq.has(n)) });
  }
  async function onPopClick(e) {
    const t = e.target.closest("button"); if (!t) return;
    if (t.hasAttribute("data-ds-done")) { closePop(); return; }
    if (t.hasAttribute("data-ds-all")) { setSlice({ ...(sliceState() || {}), equips: [] }); return; }
    if (t.dataset.dsDay) { if (!cal.from) { cal.from = t.dataset.dsDay; paintCal(); } else setRange(cal.from, t.dataset.dsDay); return; }
    if (t.dataset.dsCalm) { const [y, m] = cal.month.split("-").map(Number), k = y * 12 + m - 1 + +t.dataset.dsCalm; cal.month = `${Math.floor(k / 12)}-${String((k % 12) + 1).padStart(2, "0")}`; paintCal(); return; }
    if (t.hasAttribute("data-ds-dateclear")) { setSlice({ ...(sliceState() || {}), period: null }); closePop(); say("日付を外しました"); return; }
    if (t.hasAttribute("data-ds-addpanel")) { closePop(); addSlicerPanel(); return; }
    if (t.dataset.dbOpen) { if (S.edit && dirty()) { say("編集中の変えた所を保存するか、やめてから開いてください"); return; } closePop(); open(t.dataset.dbOpen); return; }
    if (t.hasAttribute("data-db-std")) { await writeLayout("PUT", current().id, { standard: true }, "標準にしました"); closePop(); return; }
    if (t.hasAttribute("data-db-new")) { closePop(); startBlank(); return; }
    if (t.hasAttribute("data-db-remove")) {
      if (S.confirm !== "remove") { S.confirm = "remove"; popEl.innerHTML = pickHtml(); return; }
      S.confirm = ""; const it = current(); closePop();
      if (!it.builtin) {
        const r = await fetch(`/api/dashboards/${it.id}?rev=${it.rev}`, { method: "DELETE" });
        if (!r.ok) { say("消せませんでした: " + ((await r.json().catch(() => ({}))).error || r.status)); return; }
      }
      // 組み込み・組み込みを入れ替えた物は、組み込みも一覧から外す（コードの物は消せないので外す。戻せる）
      const key = it.builtin ? String(it.id).slice(2) : (it.replaces || "").slice(2);
      if (key) { const scope = S.canEditDefault ? "default" : "me"; if (!(await writeHidden(scope, [...new Set(hiddenKeys(scope).concat([key]))]))) return; }
      else await loadList();
      open(S.standardId); say(`「${it.name}」を${key ? "一覧から外しました（▾ の「外した組み込み」から戻せます）" : "消しました"}`); return;
    }
    if (t.hasAttribute("data-db-unswap")) {        // 入れ替えた物を消して、組み込みに戻す
      const it = current(); closePop();
      const r = await fetch(`/api/dashboards/${it.id}?rev=${it.rev}`, { method: "DELETE" });
      if (!r.ok) { say("戻せませんでした: " + ((await r.json().catch(() => ({}))).error || r.status)); return; }
      await loadList(); open(it.replaces); say(`組み込みの「${it.name}」に戻しました`); return;
    }
    if (t.dataset.dbUnhide) {                       // 外した組み込みを戻す
      const scope = t.dataset.scope, id = t.dataset.dbUnhide;
      if (!(await writeHidden(scope, hiddenKeys(scope).filter((k) => k !== id.slice(2))))) return;
      closePop(); open(id); say("組み込みを一覧に戻しました"); return;
    }
    if (t.hasAttribute("data-db-dosave")) { saveAs(); return; }
    // セット（版 3.46.0）
    if (t.dataset.dbSet != null) { if (S.edit && dirty()) { say("編集中の変えた所を保存するか、やめてから替えてください"); return; } closePop(); useSet(t.dataset.dbSet || null); return; }
    if (t.hasAttribute("data-db-setsave")) { openPop("setsave", "[data-db-pick]", setSaveHtml(), "db-savepop"); popEl.querySelector("#dbSetName")?.select(); return; }
    if (t.hasAttribute("data-db-dosetsave")) {
      const name = (popEl.querySelector("#dbSetName").value || "").trim(), scope = (popEl.querySelector('input[name="dbSetScope"]:checked') || {}).value || "me", err = popEl.querySelector(".db-poperr");
      if (!name) { err.textContent = "名前を入れてください"; return; }
      err.textContent = "保存しています…";
      const d = await writeSet("POST", null, { name, scope, standard: popEl.querySelector("#dbSetStd").checked, body: { items: JSON.parse(t.dataset.items || "[]") } }, `セット「${name}」を保存しました`);
      if (d) closePop(); else err.textContent = "✕ 保存できませんでした（道具の行の知らせ）";
      return;
    }
    const st = curSet(), it = current();
    if (st && t.hasAttribute("data-db-setin")) { await editSet(st.body.items.concat([String(it.id)]), `「${it.name}」をセット「${st.name}」に入れました`); if (popEl) popEl.innerHTML = pickHtml(); return; }
    if (st && t.hasAttribute("data-db-setout")) { await editSet(st.body.items.filter((k) => k !== itemKey(st, it)), `「${it.name}」をセット「${st.name}」から外しました`); if (popEl) popEl.innerHTML = pickHtml(); return; }
    if (st && t.dataset.dbSetmove) {
      const xs = st.body.items.slice(), i = xs.indexOf(itemKey(st, it)), j = i + +t.dataset.dbSetmove;
      if (i < 0 || j < 0 || j >= xs.length) return;
      xs.splice(j, 0, xs.splice(i, 1)[0]); await editSet(xs, ""); if (popEl) popEl.innerHTML = pickHtml(); return;
    }
    if (st && t.hasAttribute("data-db-setstd")) { await writeSet("PUT", st.id, { standard: true, base_rev: st.rev }, `セット「${st.name}」を標準にしました`); if (popEl) popEl.innerHTML = pickHtml(); return; }
    if (st && t.hasAttribute("data-db-setdel")) {
      if (S.confirm !== "setdel") { S.confirm = "setdel"; popEl.innerHTML = pickHtml(); return; }
      S.confirm = ""; closePop();
      const r = await fetch(`/api/dashboard-sets/${st.id}?rev=${st.rev}`, { method: "DELETE" });
      if (!r.ok) { say("消せませんでした: " + ((await r.json().catch(() => ({}))).error || r.status)); return; }
      await loadSets(); useSet(S.setId); say(`セット「${st.name}」を消しました`); return;
    }
    const mid = popEl && popEl.dataset.panel;
    if (mid && t.hasAttribute("data-db-edit")) { closePop(); openEditor(mid); return; }
    if (mid && t.hasAttribute("data-db-dup")) { closePop(); duplicate(mid); return; }
    if (mid && t.hasAttribute("data-db-del")) { if (S.confirm === "del:" + mid) { closePop(); remove(mid); } else { S.confirm = "del:" + mid; popEl.innerHTML = moreHtml(mid); } }
  }
  const moreHtml = (id) => `<button type="button" class="db-li" data-db-edit><b>組む</b><small>Enter</small></button><button type="button" class="db-li" data-db-dup><b>複製</b></button>`
    + `<button type="button" class="db-li is-danger${S.confirm === "del:" + id ? " is-armed" : ""}" data-db-del><b>${S.confirm === "del:" + id ? "もう一度押すと消えます" : "消す"}</b><small>Delete</small></button>`;

  /* ---------------- 保存 ---------------- */
  /** 置き場へ書く。local（中身だけの上書き）なら並びを読み直さず、答えの 1 件だけを差し替える（版 3.41.0: 保存のたびに全部のダッシュボードを読み直し、
      全部のパネルを描き直していた）。描き直すのは、サーバーが直した中身が今の組みと違うときだけ */
  async function writeLayout(method, id, body, done, { local = false } = {}) {
    const r = await fetch(id ? `/api/dashboards/${id}` : "/api/dashboards", TPA.json(method, body));
    const d = await r.json().catch(() => ({}));
    if (!r.ok) {
      const why = d.error || (r.status === 409 ? "ほかの PC が先に直しました。開き直してから直してください。" : `保存できませんでした（${r.status}）`);
      return { error: why };
    }
    const i = local ? S.list.findIndex((x) => String(x.id) === String(d.id)) : -1;
    if (i >= 0) S.list[i] = d; else await loadList();
    S.id = d.id; remember({ id: d.id });
    const same = canon(d.body) === canon(S.layout);
    if (!same) S.layout = TPA.clone(d.body);
    S.saved = JSON.stringify(S.layout);
    if (same) paintBar(); else paint();
    say(done);
    return { ok: d };
  }
  let saving = false;
  async function save() {
    const it = current(); if (!it || saving || !canSaveIt(it)) return;
    saving = true;
    // 押したらすぐ「保存しています…」（共有のマスタが遅くても、押せたかが分かる）
    const btn = document.querySelector("[data-db-save]");
    if (btn) { btn.disabled = true; btn.textContent = "保存しています…"; }
    say("保存しています…");
    try {
      // 組み込み（版 3.48.0）: 直した物を、その組み込みと入れ替える物として置く（開発者は共通デフォルト＝全員・ほかの人は自分の ID）。標準だったら標準のまま
      const r = it.builtin
        ? await writeLayout("POST", null, { name: it.name, scope: swapScope(), standard: String(it.id) === String(S.standardId), body: { ...S.layout, replaces: String(it.id).slice(2) } },
          `組み込みの「${it.name}」を直した物と入れ替えました（${S.canEditDefault ? "全員" : "自分の一覧"}。▾ の「組み込みに戻す」で戻せます）`)
        : await writeLayout("PUT", it.id, { body: S.layout, base_rev: it.rev }, "保存しました", { local: !S.layout.panels.some((x) => x.legacy) });   // 前の版の 1 枚の表は、並びを読み直して前の版の条件を入れ直す
      if (r.error) { say("✕ " + r.error); paintBar(); }
    } finally { saving = false; }
  }
  async function saveAs() {
    const name = (popEl.querySelector("#dbSaveName").value || "").trim(), scope = (popEl.querySelector('input[name="dbScope"]:checked') || {}).value || "me";
    const err = popEl.querySelector(".db-poperr"), star = popEl.querySelector("#dbSaveStd").checked, unstar = popEl.querySelector("#dbUnstar");
    if (!name) { err.textContent = "名前を入れてください"; return; }
    const p = savePlan(name, scope, star);
    if (!p.ok) return;
    err.textContent = "保存しています…";
    // 上書きは、その物の中身と★だけを書く（組み込みの代わりの印〈replaces〉はサーバーが名前から付ける）
    const what = p.kind === "new" ? "保存しました" : "上書きしました";
    const r = p.kind === "over"
      ? await writeLayout("PUT", p.row.id, { body: S.layout, base_rev: p.row.rev, ...(star ? { standard: true } : {}) }, `「${name}」を${what}`)
      : await writeLayout("POST", null, { name, scope, standard: star, body: S.layout }, `「${name}」を${what}`);
    if (r.error) { err.textContent = "✕ " + r.error; return; }
    if (p.beaten && unstar && unstar.checked) {
      // ★を外すだけ（開いている物・並びは替えない）
      const b = await fetch(`/api/dashboards/${p.beaten.id}`, TPA.json("PUT", { standard: false, base_rev: p.beaten.rev }));
      await loadList(); paintBar();
      say(b.ok ? `「${name}」を${what}（「${p.beaten.name}」の★を外しました）` : `「${name}」を${what}。「${p.beaten.name}」の★は外せませんでした（${b.status}）`);
    }
    closePop();
  }

  /* ---------------- 編集: 置き場の計算 ---------------- */
  function occupancy(skip = "") {
    const g = Array.from({ length: Math.max(gridRows(), bottomRow()) }, () => new Array(COLS).fill(""));
    S.layout.panels.forEach((p) => { if (p.id === skip) return; for (let y = p.y; y < p.y + p.h; y++) for (let x = p.x; x < p.x + p.w; x++) if (g[y]) g[y][x] = p.id; });
    return g;
  }
  const fits = (r, skip) => {
    if (r.x < 0 || r.y < 0 || r.w < 1 || r.h < 1 || r.x + r.w > COLS || r.y + r.h > roomRows() || r.h > S.rowsRange[1]) return false;
    const g = occupancy(skip);
    for (let y = r.y; y < r.y + r.h; y++) for (let x = r.x; x < r.x + r.w; x++) if (g[y] && g[y][x]) return false;     // 下の端より下は空き
    return true;
  };
  /** 空いた所（大きい方から: w×h → 小さくしていく）。無ければ null */
  function freeSpot(w = 4, h = 2) {
    for (const [ww, hh] of [[w, h], [3, 2], [2, 2], [3, 1], [2, 1], [1, 1]]) {
      // 縦に並べる型は下の端のすぐ下まで探す（必ず見つかる）。空きは上から: 途中の空き → 最後の段の右 → 下
      const last = isScroll() ? bottomRow() : roomRows() - hh;
      for (let y = 0; y <= last; y++) for (let x = 0; x + ww <= COLS; x++) if (fits({ x, y, w: ww, h: hh })) return { x, y, w: ww, h: hh };
    }
    return null;
  }
  const minRows = () => Math.max(S.rowsRange[0], ...(S.layout ? S.layout.panels.map((p) => p.y + p.h) : [0]));
  function commit(mut, why = "") {
    S.history.push(JSON.stringify(S.layout));
    if (S.history.length > HISTORY) S.history.shift();
    mut(S.layout);
    settleRows(S.layout);
    S.confirm = "";
    paint();
    refresh(false);
    if (why) say(why);
  }
  function undo() {
    if (!S.history.length) return;
    S.layout = JSON.parse(S.history.pop());
    if (S.editing && !panelOf(S.editing)) closeEditor();
    paint(); refresh(false); say("元に戻しました");
  }
  const newId = () => { let i = S.layout.panels.length + 1; while (panelOf(`p${i}`)) i++; return `p${i}`; };
  /** パネルの数の上限（画面 1 枚の型 24・縦に並べる型 300。サーバーと同じ数）。超えるなら知らせて false */
  function roomForMore() {
    if (S.layout.panels.length < maxPanels()) return true;
    say(`パネルは ${maxPanels()} 枚までです${isScroll() ? "" : "。もっと並べるときは「縦に並べる」にしてください"}`); return false;
  }
  function addPanel(at) {
    if (!roomForMore()) return;
    // 縦に並べる型の「＋ パネル」（道具の行・下の帯）は、どちらも最後のパネルの右か下へ（上の途中の空きには入れない）
    const spot = at && at.tail ? tailSpot(at.w, at.h) : at ? { x: at.x, y: at.y, w: 1, h: 1 } : isScroll() ? tailSpot(4, 2) : freeSpot();
    if (!spot) { say("空きがありません。パネルを小さくするか、段を増やしてください"); return; }
    // 押したマスなら、そこから右下へ空いている分だけ広げる（4×2 まで。sizes で大きさの候補を渡せる）
    if (at && !at.tail) { for (const [w, h] of at.sizes || [[4, 2], [3, 2], [2, 2], [4, 1], [3, 1], [2, 1]]) if (fits({ x: at.x, y: at.y, w, h })) { spot.w = w; spot.h = h; break; } }
    const src = (S.sources.find((x) => x.place) || {}).key || "work";
    const p = { id: newId(), ...spot, title: "", visual: "kpi", source: src, equip: "", body: { rows: [], cols: [], measures: [{ agg: "lots" }], grand: true, labels: true }, filters: [], search: "", period: null, sort: "", top: 0, basis: "work" };
    commit((L) => L.panels.push(p));
    S.sel = p.id; openEditor(p.id); showPanel(p.id);
  }
  /** 「＋ 列の値で絞るパネルを足す…」（版 3.52.0）: 編集に入り、空いた所にスライサーのパネルを足して組む所を開く。
      値の札にする列は、種類の少ない字の列（2〜30 種類）を先に入れておく（組む所の行の段で替えられる） */
  async function addSlicerPanel() {
    if (!S.edit) { S.edit = true; S.confirm = ""; paint(); }
    let spot = freeSpot(3, 3) || freeSpot(2, 3) || freeSpot(2, 2);
    // 空きが無ければ、下に段を 3 つ足してそこへ置く（段の上限まで）
    if (!roomForMore()) return;
    if (!spot && !isScroll() && S.layout.rows + 3 <= S.rowsRange[1]) { const y = S.layout.rows; commit((L) => { L.rows += 3; }); spot = freeSpot(3, 3) || { x: 0, y, w: 3, h: 3 }; }
    if (!spot) { say("空きがありません。パネルを小さくするか、段を減らしたパネルを消してください"); return; }
    const src = (S.sources.find((x) => x.place) || S.sources[0] || {}).key || "work";
    let col = "";
    try {
      const r = await fetch("/api/dashboard/fields", TPA.json("POST", { source: src }));
      const d = r.ok ? await r.json() : {};
      col = (d.fields || []).filter((f) => !f.numeric && !f.date && f.kinds >= 2 && f.kinds <= 30).sort((a, b) => a.kinds - b.kinds).map((f) => f.column)[0]
        || ((d.special || []).some((x) => x.column === "@equip") ? "@equip" : "");
    } catch (_) { /* 列は組む所で選ぶ */ }
    const p = { id: newId(), ...spot, title: "", visual: "slicer", source: src, equip: "", body: { rows: col ? [{ column: col }] : [], cols: [], measures: [{ agg: "lots" }], grand: false, labels: true },
      filters: [], search: "", period: null, sort: "", top: 0, basis: "work" };
    commit((L) => L.panels.push(p));
    S.sel = p.id; openEditor(p.id);
    say(col ? `スライサーのパネルを足しました（「${col === "@equip" ? "設備" : col}」の値の札）。行の段で列を替えられます` : "スライサーのパネルを足しました。行の段（値の札にする列）を選んでください");
  }
  function duplicate(id) {
    const p = panelOf(id); if (!p || !roomForMore()) return;
    const spot = nextTo(p) || freeSpot(p.w, p.h);
    if (!spot) { say("空きがありません。パネルを小さくするか、段を増やしてください"); return; }
    const q = { ...TPA.clone(p), id: newId(), ...spot };
    commit((L) => L.panels.push(q), "複製しました");
    S.sel = q.id; showPanel(q.id);
  }
  /** 写しの置き場（縦に並べる型・版 3.140.0）: 元の右 → 元のすぐ下の段の左から → null（freeSpot に任せる）。同じ形が読む順に並ぶ */
  function nextTo(p) {
    if (!isScroll()) return null;
    if (fits({ x: p.x + p.w, y: p.y, w: p.w, h: p.h })) return { x: p.x + p.w, y: p.y, w: p.w, h: p.h };
    for (let x = 0; x + p.w <= COLS; x++) if (fits({ x, y: p.y + p.h, w: p.w, h: p.h })) return { x, y: p.y + p.h, w: p.w, h: p.h };
    return null;
  }
  /** 下に足す所（縦に並べる型の帯）: 最後のパネルの段の右 → その下。上の途中の空きには入れない（「下に足す」と言った所に出す） */
  function tailSpot(w, h) {
    const b = bottomRow(), lastTop = Math.max(0, ...S.layout.panels.filter((p) => p.y + p.h === b).map((p) => p.y));
    for (let y = S.layout.panels.length ? lastTop : 0; y <= b; y++) for (let x = 0; x + w <= COLS; x++) if (fits({ x, y, w, h })) return { x, y, w, h };
    return { x: 0, y: b, w, h };
  }
  /** 足した・写したパネルを見える所へ（縦に並べる型で、下に足したパネルが見えないままにしない） */
  const showPanel = (id) => requestAnimationFrame(() => { const el = panelEl(id); if (el && isScroll()) el.scrollIntoView({ block: "nearest", behavior: "smooth" }); });
  function remove(id) {
    if (S.confirm !== "del:" + id) { S.confirm = "del:" + id; paintPanel(id); return; }
    if (S.editing === id) closeEditor();
    commit((L) => { L.panels = L.panels.filter((x) => x.id !== id); }, "消しました（元に戻す で戻せます）");
    S.answers.delete(id);
  }
  function startBlank() {
    S.id = null; S.layout = { rows: 8, panels: [] }; S.saved = ""; S.history = []; S.edit = true; S.sel = "";
    paint(); say("「＋ パネル」か、空いたマスを押してパネルを足します");
  }

  /* ---------------- 編集: 掴んで動かす・大きさを変える ---------------- */
  let drag = null;
  function cellSize() {
    // 縦に並べる型はグリッドが送れるので、高さは中身の全部（scrollHeight）・上の端は送った分だけ上（画面 1 枚の型は同じ数になる）
    const el = $("#dashGrid"), b = el.getBoundingClientRect(), n = gridRows(), H = el.scrollHeight;
    const g = { left: b.left, top: b.top - el.scrollTop, width: b.width, height: H };
    return { g, cw: (g.width - GAP * (COLS - 1)) / COLS, ch: (H - GAP * (n - 1)) / n };
  }
  function ghost(r, ok) {
    let el = $("#dbGhost");
    if (!el) { el = document.createElement("div"); el.id = "dbGhost"; el.className = "db-ghost"; $("#dashGrid").append(el); }
    el.style.gridColumn = `${r.x + 1} / span ${r.w}`; el.style.gridRow = `${r.y + 1} / span ${r.h}`;
    el.classList.toggle("is-bad", !ok);
    el.textContent = `${r.w} × ${r.h}${ok ? "" : "（重なるので置けません）"}`;
  }
  function onDown(e) {
    if (!S.edit || e.button !== 0) return;
    const el = e.target.closest(".db-p"); if (!el) return;
    const rz = e.target.closest("[data-rz]"), head = e.target.closest(".db-ph");
    if (!rz && (!head || e.target.closest("button,select,input"))) return;
    const p = panelOf(el.dataset.id); if (!p) return;
    e.preventDefault();
    S.sel = p.id;
    const { cw, ch } = cellSize();
    drag = { id: p.id, mode: rz ? "size" : "move", dir: rz ? rz.dataset.rz || "se" : "", x0: e.clientX, y0: e.clientY, r0: { x: p.x, y: p.y, w: p.w, h: p.h }, cw: cw + GAP, ch: ch + GAP, r: null,
      st0: $("#dashGrid").scrollTop, cx: e.clientX, cy: e.clientY };
    el.classList.add("is-drag");
    document.body.classList.add("db-dragging");
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp, { once: true });
  }
  /** 角（nw・ne・sw・se）を dx・dy マス引いた大きさ（向かいの角は動かない。1 マスより小さく・グリッドの外へはしない） */
  const sized = (r0, dir, dx, dy) => TPA.grid.sized(r0, dir, dx, dy, COLS, roomRows());   // 1 枚の高さの上限（16 段）は fits が見る   // 方眼の決まりは shared.js（カードの設計と同じ）
  function onMove(e) {
    if (!drag) return;
    if (e) { drag.cx = e.clientX; drag.cy = e.clientY; edgeScroll(); }
    // 送った分（縦に並べる型で、引いている間にグリッドを送った）も動かした量に入れる
    const g = $("#dashGrid"), dx = Math.round((drag.cx - drag.x0) / drag.cw), dy = Math.round((drag.cy - drag.y0 + g.scrollTop - drag.st0) / drag.ch), r0 = drag.r0;
    const r = drag.mode === "move"
      ? { ...r0, x: Math.max(0, Math.min(COLS - r0.w, r0.x + dx)), y: Math.max(0, Math.min(roomRows() - r0.h, r0.y + dy)) }
      : sized(r0, drag.dir, dx, dy);
    drag.r = r; drag.ok = fits(r, drag.id);
    ghost(r, drag.ok);
  }
  /** 引いている間、グリッドの上下の端に近ければ送る（縦に並べる型。下へ伸ばす・下のパネルの所へ動かす） */
  function edgeScroll() {
    if (!drag || !isScroll() || drag.raf) return;
    const step = () => {
      drag && (drag.raf = 0);
      if (!drag) return;
      const g = $("#dashGrid"), b = g.getBoundingClientRect(), edge = 56;
      const v = drag.cy > b.bottom - edge ? Math.min(24, drag.cy - (b.bottom - edge)) : drag.cy < b.top + edge ? -Math.min(24, b.top + edge - drag.cy) : 0;
      if (!v) return;
      const before = g.scrollTop;
      if (v > 0 && g.scrollTop + g.clientHeight >= g.scrollHeight - 1) { const n = gridRows() + 1; g.style.gridTemplateRows = `repeat(${n}, var(--rowh, 120px))`; }   // 下の端: 段を 1 つ足して下へ
      g.scrollTop += v;
      if (g.scrollTop !== before) onMove(null);
      drag.raf = requestAnimationFrame(step);
    };
    drag.raf = requestAnimationFrame(step);
  }
  function onUp() {
    if (drag && drag.raf) cancelAnimationFrame(drag.raf);
    window.removeEventListener("pointermove", onMove);
    document.body.classList.remove("db-dragging");
    const d = drag; drag = null;
    $("#dbGhost")?.remove();
    document.querySelectorAll(".db-p.is-drag").forEach((x) => x.classList.remove("is-drag"));
    if (!d) return;
    if (d.r && d.ok && JSON.stringify(d.r) !== JSON.stringify(d.r0)) commit((L) => Object.assign(L.panels.find((x) => x.id === d.id), d.r));
    else { if (d.r && !d.ok) say("ほかのパネルと重なるので置けません"); paint(); }
  }
  function onKey(e) {
    if (!S.active) return;
    if (S.edit && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z" && !e.target.closest("input,select,textarea")) { e.preventDefault(); undo(); return; }
    const el = e.target.closest && e.target.closest(".db-p");
    if (el && e.target === el && !S.editing && (e.key === "ContextMenu" || (e.shiftKey && e.key === "F10"))) {   // キーで右クリックのメニュー
      e.preventDefault(); const r = el.getBoundingClientRect(); panelMenu(el.dataset.id, r.left + 24, r.top + 30); return;
    }
    if (!S.edit || !el || e.target !== el) return;
    const p = panelOf(el.dataset.id); if (!p) return;
    const dir = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (dir) {
      e.preventDefault();
      // Shift＋矢印＝右下の角・Alt＋Shift＋矢印＝左上の角（版 3.41.0。四隅から大きさを変えるのと同じ）
      const r = e.shiftKey && e.altKey ? sized(p, dir[0] ? "w" : "n", dir[0], dir[1]) : e.shiftKey ? { ...p, w: p.w + dir[0], h: p.h + dir[1] } : { ...p, x: p.x + dir[0], y: p.y + dir[1] };
      if (fits(r, p.id)) { commit((L) => Object.assign(L.panels.find((x) => x.id === p.id), { x: r.x, y: r.y, w: r.w, h: r.h })); focusPanel(p.id); }
      else say(e.shiftKey ? "それ以上は大きくできません（ほかのパネルか、グリッドの端）" : "そこへは動かせません（ほかのパネルか、グリッドの端）");
      return;
    }
    if (e.key === "Enter") { e.preventDefault(); openEditor(p.id); return; }
    if (e.key === "Delete") { e.preventDefault(); remove(p.id); }
  }
  const focusPanel = (id) => requestAnimationFrame(() => document.querySelector(`#dashGrid .db-p[data-id="${CSS.escape(id)}"]`)?.focus());

  /* ---------------- 組む所（dashboard-editor.js） ---------------- */
  let editBase = null;      // 組む前のパネル（やめたら戻す）
  /** パネルの中身を np に置き換える（置き場 x・y・w・h は今のまま）。形を替えると項目が変わる（合わせた表 ↔ ふつうのパネル）ので、無くなった項目は消す */
  function replacePanel(cur, np) {
    const at = { x: cur.x, y: cur.y, w: cur.w, h: cur.h };
    Object.keys(cur).forEach((k) => { if (!(k in np)) delete cur[k]; });
    return Object.assign(cur, np, at);
  }
  function openEditor(id) {
    const p = panelOf(id); if (!p || S.editing === id) return;   // 組んでいる最中に開き直さない（焦点の枠が 1.5 倍ずつ大きくなる）
    if (!S.edit) { S.edit = true; }
    S.editing = id; S.sel = id; editBase = TPA.clone(p);
    $("#dashScreen").classList.add("has-editor");
    focusFrame(id);
    paint();
    E.open({ panel: p, sources: S.sources, toast: say, answer: () => (S.answers.get(id) || {}).d, egroupSets: () => S.egroupSets || [],
      // 作った基準の数（版 3.103.0。ダッシュボードで共通。無ければ既定の 2 つ）。直したら、ほかのパネルの写しと値も付いていく
      bases: () => (S.layout && Array.isArray(S.layout.bases) ? S.layout.bases : null),
      setBases: (list, ren) => {
        if (!S.layout) return;
        const added = list.length > (Array.isArray(S.layout.bases) ? S.layout.bases : E.OWN_DEFAULT).length;
        S.layout.bases = TPA.clone(list);
        S.layout.panels.forEach((q) => { if (q.id !== id) { E.syncBases(q, list, ren); if (S.answers.has(q.id)) queryPanel(q); } });
        say(`作った数を${added ? "置きました" : "直しました"}（このダッシュボードで共通。保存するまでは、この PC の画面だけです）`);
      },
      onChange: (np) => { replacePanel(panelOf(id), np); place(document.querySelector(`#dashGrid .db-p[data-id="${CSS.escape(id)}"]`), panelOf(id)); paintPanel(id); clearTimeout(openEditor.t); openEditor.t = setTimeout(() => { const q = panelOf(id), a = S.answers.get(id); if (q && (!a || a.key !== qkey(q))) queryPanel(q); }, 250); },   // 題・見せ方・書式だけなら引き直さない（版 3.43.0）
      onApply: (np) => {
        const cur = panelOf(id), base = editBase; closeEditor();
        if (!cur) return;
        replacePanel(cur, base);           // 元に戻す の履歴に「組む前」を残してから当てる
        commit((L) => replacePanel(L.panels.find((x) => x.id === id), np), "当てました（保存するまでは、この PC の画面だけです）");
      },
      onCancel: () => { const cur = panelOf(id); if (cur && editBase) replacePanel(cur, editBase); closeEditor(); paint(); refresh(false); },
      // 組む所の幅を変えた → 組むパネルを左の空きに置き直して描き直す
      onResize: () => { unfocus(); focusFrame(id); paintPanel(id); },
    });
    // 開く前に描いたパネルの「きつい」の印を、開いた組む所の ④ に知らせる（開く前は組む所がまだ無く、知らせが消えていた。版 3.96.0）
    if (p.visual === "kpi") { const k = document.querySelector(`#dashGrid .db-p[data-id="${CSS.escape(id)}"] .db-pb .dp-kpi`); E.kfit(k && k.dataset.ktight ? k.dataset.ktight : ""); }
  }
  /** 焦点（2026-10-grid の 1 回目で 1 位の D）: 組む間、組むパネルをグリッドの左の空きに大きく出し（グリッドの大きさの 1.5 倍まで・
      窓に収まる大きさ）、ほかのパネルは淡い幕で覆う。組む所は右に重ねる（グリッドは縮めない＝ほかのパネルの字が切れない） */
  /** 組んでいるパネルを、組む所の左の空きに確定後と同じ大きさで見せる（版 3.92.0。前は 1.5 倍に広げて描き直し、確定後と字の置き場がずれた）。
      パネルはグリッドでの大きさのまま描き、空きに入らないときだけ同じ並びのまま縮めて見せる（transform。中の描き方は確定後と同じ） */
  function focusFrame(id) {
    const el = document.querySelector(`#dashGrid .db-p[data-id="${CSS.escape(id)}"]`), g = $("#dashGrid");
    if (!el || !g) return;
    const r = el.getBoundingClientRect(), gr = g.getBoundingClientRect(), ed = E.width() + 24;   // 組む所の幅は引いて変えられる（版 3.45.0）
    const aw = Math.max(240, innerWidth - ed - gr.left - 16), ah = gr.height, TAG = 30;
    const z = Math.min(1, (aw - 24) / r.width, (ah - TAG - 24) / r.height);
    const w = r.width * z, h = r.height * z, left = Math.round(gr.left + (aw - w) / 2), top = Math.round(gr.top + (ah - h - TAG) / 2);
    Object.assign(el.style, { position: "fixed", left: `${left}px`, top: `${top}px`, width: `${Math.round(r.width)}px`, height: `${Math.round(r.height)}px`,
      transformOrigin: "0 0", transform: z < 1 ? `scale(${z.toFixed(4)})` : "" });
    el.classList.add("is-focus");
    if (!$("#dbScrim")) $("#dashScreen").insertAdjacentHTML("beforeend", '<div id="dbScrim" class="db-scrim" aria-hidden="true"></div>');
    $("#dbFocusTag")?.remove();
    $("#dashScreen").insertAdjacentHTML("beforeend", `<p id="dbFocusTag" class="db-ftag" style="left:${left}px;top:${Math.round(top + h + 8)}px">${z < 1
      ? `確定後の ${Math.round(z * 100)}%（空きに入るよう縮めています。並び・字の置き場は確定後と同じ）`
      : `確定後と同じ大きさ（${Math.round(r.width)}×${Math.round(r.height)}）。並び・字の置き場も同じ`}</p>`);
  }
  function unfocus() {
    document.querySelectorAll("#dashGrid .db-p.is-focus").forEach((el) => { el.classList.remove("is-focus"); ["position", "left", "top", "width", "height", "transform", "transformOrigin"].forEach((k) => { el.style[k] = ""; }); });
    $("#dbScrim")?.remove(); $("#dbFocusTag")?.remove();
  }
  function closeEditor() {
    S.editing = ""; editBase = null; E.close(); unfocus();
    $("#dashScreen")?.classList.remove("has-editor");
    requestAnimationFrame(() => paint());
  }

  /* ---------------- パネルを絞る（dashboard-filter.js） ---------------- */
  function openFilter(id, anchor) {
    const p = panelOf(id); if (!p) return;
    if (Q.isOpen()) { Q.close(); return; }
    const a = S.answers.get(id), keys = p.visual === "board" && a && a.d && a.d.groups ? P.boardKeys(p, a.d) : null;
    Q.open({ anchor, panel: p, quick: quickOf(id), sources: S.sources, boardKeys: keys, canMove: S.edit,
      onChange: (q) => { setQuick(id, q); refresh(false); paintPanel(id); },
      onMove: () => {          // この PC の絞り込みを、組んだ条件へ移す（保存すると全員に効く）
        const q = quickOf(id); if (!q) return;
        setQuick(id, null);
        commit((L) => { const x = L.panels.find((y) => y.id === id); Object.assign(x, Q.merge(x, q)); }, "絞り込みをパネルの条件にしました（保存すると全員に効きます）");
      } });
  }

  /* ---------------- 右クリックのメニュー（版 3.44.0。利用者の要望 2026-10-17 の 6。TPA.menu: 表示列の窓と同じ形） ----------------
     パネルの上: 見る（引き直す・絞る・絞り込みを外す）・写す（画像をコピー・画像で保存・表の値をコピー）・組む（組む・題・複製・パネルをコピー）・消す。
     空いた所: ここにパネルを足す・貼り付け・すべて引き直す・画面の画像をコピー・元に戻す。
     組み・並びを変える項目は、見ているときに選んでも編集に入ってから行う（保存するまでは、この PC の画面だけ）。
     「パネルをコピー」はこの PC に覚え（tpa.dash.clip.v1）、ほかのダッシュボードにも貼り付けられる */
  const CLIP = "tpa.dash.clip.v1";
  const clip = () => TPA.local.get(CLIP, null);
  const editing = () => { if (!S.edit) { S.edit = true; S.confirm = ""; paint(); } };
  const panelEl = (id) => document.querySelector(`#dashGrid .db-p[data-id="${CSS.escape(id)}"]`);
  /** パネルの表（数字・グラフは数の並び）を、Excel に貼れる形（タブ区切り）に。表が無ければ "" */
  function tableTsv(el) {
    const t = el && el.querySelector(".db-pb table"); if (!t) return "";
    return [...t.rows].map((r) => [...r.cells].map((c) => c.innerText.replace(/\s+/g, " ").trim()).join("\t")).join("\r\n");
  }
  async function copyText(text, done) {
    try { await navigator.clipboard.writeText(text); say(done); } catch (_) { say("この PC ではクリップボードに入れられませんでした"); }
  }
  /** 写したパネルを置く（at のマスから・無ければ空いた所）。大きさは写した時のまま、入らなければ小さく */
  function paste(at) {
    const c = clip(); if (!c || !S.layout || !roomForMore()) return;
    editing();
    let spot = null;
    if (at) for (const [w, h] of [[c.w, c.h], [Math.min(c.w, 4), Math.min(c.h, 2)], [2, 2], [2, 1], [1, 1]]) if (fits({ x: at.x, y: at.y, w, h })) { spot = { x: at.x, y: at.y, w, h }; break; }
    spot = spot || freeSpot(c.w, c.h);
    if (!spot) { say("空きがありません。パネルを小さくするか、段を増やしてください"); return; }
    const p = { ...TPA.clone(c.panel), id: newId(), ...spot };
    commit((L) => L.panels.push(p), `「${titleOf(p)}」を貼り付けました（元に戻す で戻せます）`);
    S.sel = p.id; focusPanel(p.id);
  }
  /** 押した所のマス（グリッドの外なら null） */
  function cellAt(x, y) {
    if (!S.layout) return null;
    const { g, cw, ch } = cellSize(), cx = Math.floor((x - g.left) / (cw + GAP)), cy = Math.floor((y - g.top) / (ch + GAP));
    return cx >= 0 && cy >= 0 && cx < COLS && cy < gridRows() ? { x: cx, y: cy } : null;
  }
  const shot = (f, el, part) => requestAnimationFrame(() => requestAnimationFrame(() => window.Hardcopy && Hardcopy[f](el, part)));   // メニューが消えてから写す
  function panelMenu(id, x, y, dr = null) {
    const p = panelOf(id), el = panelEl(id); if (!p || !el) return;
    // 押した数の名前（表は行の見出し・グラフは印の題〈「保留: 216」〉・数字はその字）
    const drName = dr ? ((dr.closest("tr") && dr.closest("tr").querySelector("th") ? dr.closest("tr").querySelector("th").textContent.trim() + " " : "") + (dr.textContent || "").trim().replace(/:\s*/, " ")).replace(/\s+/g, " ").slice(0, 28) : "";
    const qn = Q.chips(quickOf(id)).length, tsv = tableTsv(el), c = clip(), name = titleOf(p), room = !!freeSpot(p.w, p.h);
    S.sel = id; document.querySelectorAll("#dashGrid .db-p").forEach((x2) => x2.classList.toggle("is-sel", S.edit && x2 === el));
    el.classList.add("is-menu");            // どのパネルのメニューかを枠で見せる（閉じたら外す）
    TPA.menu({ x, y, head: name, onClose: () => el.classList.remove("is-menu"), items: [
      { group: "見る" },
      dr && !S.edit ? { icon: "☰", label: drName ? `この数の明細を見る（${drName}）` : "この数の明細を見る", why: "この数の元の行を、一時的に見ます（押す・ダブルクリックでも）", run: () => drillFrom(dr) } : null,
      canFlat(p, S.answers.get(id)) && !S.edit ? { icon: "Σ", label: flatOn(id) ? "積み上げに戻す" : "積み上げを一時的に合計にする", why: "棒 1 本の合計で見ます（押すと合計の明細）。保存はされません", run: () => setFlat(id, !flatOn(id)) } : null,
      { icon: "↻", label: "このパネルを引き直す", run: () => queryPanel(p) },
      { icon: "⧩", label: qn ? `絞り込みを直す（${qn}）…` : "このパネルを絞る…", run: () => openFilter(id, el.querySelector("[data-db-filter]") || el.querySelector(".db-ph")) },
      qn ? { icon: "×", label: "絞り込みを外す", run: () => { setQuick(id, null); refresh(false); paintPanel(id); } } : null,
      { group: "写す" },
      { icon: "🖼", label: "パネルの画像をコピー", why: "Excel・メール・チャットに貼り付けられます", run: () => shot("copy", el, name) },
      { icon: "⤓", label: "パネルの画像を保存", run: () => shot("save", el, name) },
      { icon: "▦", label: "表の値をコピー", disabled: !tsv, why: tsv ? "タブ区切りで、Excel にそのまま貼り付けられます" : "表のパネルだけ（ほかは画像で）",
        run: () => copyText(tsv, "表の値をコピーしました（Excel に貼り付けられます）") },
      { group: "組む" },
      { icon: "✎", label: "組む…", key: "Enter", run: () => openEditor(id) },
      { icon: "Ａ", label: "題を変える…", run: () => {
        const v = prompt("パネルの題（空にすると、組みから自動で付けます）", p.title || name); if (v == null) return;
        editing(); commit((L) => { L.panels.find((q) => q.id === id).title = v.trim().slice(0, 60); }, "題を変えました（保存するまでは、この PC の画面だけです）");
      } },
      { icon: "⧉", label: "複製", disabled: !room, why: room ? "同じパネルを、空いた所に足します" : "空きがありません（段を増やす）", run: () => { editing(); duplicate(id); } },
      { icon: "⎘", label: "パネルをコピー", why: "ほかのダッシュボードにも貼り付けられます（右クリック →「貼り付け」）",
        run: () => { const { x: _x, y: _y, id: _i, ...rest } = TPA.clone(p); TPA.local.set(CLIP, { panel: rest, w: p.w, h: p.h, name }); say(`「${name}」をコピーしました（空いた所を右クリック →「貼り付け」）`); } },
      c ? { icon: "📋", label: `貼り付け「${c.name}」`, disabled: !room, why: room ? "空いた所に置きます" : "空きがありません", run: () => paste(null) } : null,
      { sep: true },
      { icon: "🗑", label: "このパネルを消す", key: "Delete", danger: true, why: "元に戻す（Ctrl+Z）で戻せます",
        run: () => { editing(); S.confirm = "del:" + id; remove(id); } },
    ] });
  }
  function gridMenu(x, y) {
    const at = cellAt(x, y), free = at && fits({ ...at, w: 1, h: 1 }), c = clip(), room = !!freeSpot(1, 1);
    TPA.menu({ x, y, head: (current() || {}).name || "ダッシュボード", items: [
      { group: "パネル" },
      { icon: "＋", label: free ? "ここにパネルを足す" : "パネルを足す", disabled: !room, why: room ? "" : "空きがありません（段を増やす）", run: () => { editing(); addPanel(free ? at : null); } },
      { icon: "📋", label: c ? `貼り付け「${c.name}」` : "貼り付け", disabled: !c || !room, why: !c ? "パネルの右クリックで写せます" : !room ? "空きがありません" : free ? "ここに置きます" : "空いた所に置きます",
        run: () => paste(free ? at : null) },
      { icon: "↶", label: "元に戻す", key: "Ctrl+Z", disabled: !S.edit || !S.history.length, run: () => undo() },
      { group: "画面" },
      { icon: "↻", label: "すべて引き直す", run: () => refresh(true) },
      { icon: "🖼", label: "画面の画像をコピー", run: () => shot("copy") },
      S.edit ? null : { icon: "✎", label: "編集に入る", run: () => { editing(); say(editHint()); } },
    ] });
  }
  function onMenu(e) {
    if (!S.active || !S.layout || S.editing || drag) return;
    const t = e.target; if (!t.closest || t.closest("input,select,textarea")) return;
    const pEl = t.closest(".db-p");
    if (pEl) { e.preventDefault(); panelMenu(pEl.dataset.id, e.clientX, e.clientY, t.closest("[data-dr]")); return; }
    if (t.closest("#dashGrid")) { e.preventDefault(); gridMenu(e.clientX, e.clientY); }
  }

  /* ---------------- 押す ---------------- */
  /** 明細（版 3.126.0）: 数の印（[data-dr]）から、数を尋ねたときと同じ組み（asked）とセルの鍵で開く */
  function drillFrom(el) {
    const pEl = el.closest(".db-p"), p = pEl && panelOf(pEl.dataset.id); if (!p || !window.DashDrill) return;
    let k; try { k = JSON.parse(el.dataset.dr); } catch (_) { return; }
    const q = asked(p), drill = { r: k.r || [], c: k.c || [], m: k.m || 0 };
    if (k.keep) drill.keep = k.keep;
    if (k.rs) { drill.rs = k.rs; drill.avg = k.avg || 1; drill.span = k.span || ""; }    // 長期推移の年の棒（版 3.136.0）: その年の月の行を全部・棒の数は月平均
    if (p.visual === "board") drill.g = k.g || 0;
    if (q.link) drill.side = drill.m;            // 別のデータと合わせた答え: 値の番号が側（差・達成率は側の外）
    const shownText = k.v != null ? String(k.v) : (el.querySelector("b") || el).textContent.replace(/[^\d.,-]/g, "").replace(/,/g, "");
    const src = S.sources.find((x) => x.key === (p.visual === "board" ? ((p.groups || [])[drill.g] || {}).source : p.source));
    window.DashDrill.open({ panelId: p.id, title: titleOf(p), panel: q, drill, dr: el.dataset.dr, shown: shownText === "" ? null : Number(shownText), shownText: k.v != null ? (Math.round(k.v * 100) / 100).toLocaleString("ja-JP") : (el.textContent || "").trim().slice(0, 12), srcName: src ? src.name : "" });
  }
  function onClick(e) {
    const t = e.target; if (!t.closest) return;
    const b = t.closest("button"); const pEl = t.closest(".db-p");
    if (S.edit && pEl && !b && !S.editing) { S.sel = pEl.dataset.id; document.querySelectorAll("#dashGrid .db-p").forEach((x) => x.classList.toggle("is-sel", x === pEl)); }
    // 数を押す（版 3.126.0）: 明細を開く（編集中・組んでいる間は開かない）
    if (!b && pEl && !S.edit && !S.editing) { const dr = t.closest("[data-dr]"); if (dr && pEl.contains(dr)) { drillFrom(dr); return; } }
    if (!b) return;
    if (b.dataset.dbTab) { if (S.edit && dirty()) { say("編集中の変えた所を保存するか、やめてから開いてください"); return; } open(b.dataset.dbTab); return; }
    if (b.dataset.dbFlat != null && pEl) { setFlat(pEl.dataset.id, b.dataset.dbFlat === "1"); return; }
    if (b.hasAttribute("data-db-pick")) { if (S.pop === "pick") closePop(); else { S.confirm = ""; openPop("pick", b, pickHtml(), "db-pickpop"); } return; }
    if (b.hasAttribute("data-db-refresh")) { refresh(true); return; }
    // スライサー
    if (b.dataset.dsPeriod != null) { const k = b.dataset.dsPeriod; setSlice({ ...(sliceState() || {}), period: k ? { kind: k, ...(k === "days" ? { n: 7 } : {}) } : null }); return; }
    if (b.dataset.dsBack != null) { const k0 = D.backOf((sliceState() || {}).period); setSlice({ ...(sliceState() || {}), period: D.periodBack(Math.max(0, (k0 ?? 0) + +b.dataset.dsBack)) }); return; }
    if (b.hasAttribute("data-ds-all")) { setSlice({ ...(sliceState() || {}), equips: [] }); return; }
    if (b.dataset.dsGroup != null) {
      const g = D.groupsOf(S.tree || {}, (sliceState() || {}).set).find((x) => x.name === b.dataset.dsGroup), cur = (sliceState() || {}).equips || [];
      const on = g && cur.length === g.members.length && g.members.every((m) => cur.includes(m));
      setSlice({ ...(sliceState() || {}), equips: on || !g ? [] : g.members.slice() }); return;
    }
    if (b.hasAttribute("data-ds-pick")) { if (S.pop === "slice") closePop(); else { const el = openPop("slice", "#dashSlicer [data-ds-pick]:not([hidden])", D.pickHtml(sliceState(), sliceInfo()), "db-slicepop"); D.mixed(el); if (!S.tree) loadTree(); } return; }
    if (b.hasAttribute("data-ds-clear")) { setSlice({ set: (sliceState() || {}).set }); say("スライサーを外しました"); return; }
    if (b.hasAttribute("data-ds-date")) { if (S.pop === "date") closePop(); else openCal(); return; }
    if (b.hasAttribute("data-ds-cfg")) { if (S.pop === "cfg") closePop(); else openPop("cfg", "#dashBar [data-ds-cfg], #dashSlicer:not([hidden]) [data-ds-cfg]", D.cfgHtml(barCfg(), cfgInfo()), "db-cfgpop"); return; }
    if (b.hasAttribute("data-db-editmode")) { S.edit = true; S.confirm = ""; paint(); say(editHint()); return; }
    if (b.hasAttribute("data-db-leave")) { if (dirty()) { S.confirm = "leave"; paintBar(); } else { S.edit = false; closeEditor(); paint(); } return; }
    if (b.hasAttribute("data-db-stay")) { S.confirm = ""; paintBar(); return; }
    if (b.hasAttribute("data-db-discard")) { S.confirm = ""; closeEditor(); const id = S.id; S.edit = false; if (id != null) open(id); else open(S.standardId); return; }
    if (b.hasAttribute("data-db-save")) { save(); return; }
    if (b.hasAttribute("data-db-saveas")) { if (S.pop === "saveas") closePop(); else {
      openPop("saveas", b, saveAsHtml(), "db-savepop"); paintSavePlan();
      popEl.addEventListener("input", (e) => { if (e.target.id === "dbSaveName") paintSavePlan(); });
      const nm = popEl.querySelector("#dbSaveName");
      nm.select();
      nm.addEventListener("keydown", (e) => { if (e.key === "Enter" && !TPA.composing(e)) { e.preventDefault(); saveAs(); } });   // 名前を打って Enter で保存（版 3.43.0）
    } return; }
    if (b.hasAttribute("data-db-add")) { addPanel(); return; }
    if (b.dataset.dbFlow) { setFlow(b.dataset.dbFlow); return; }
    if (b.dataset.dbAddat) { const [w, h] = b.dataset.dbAddat.split(",").map(Number); addPanel({ tail: true, w, h }); return; }
    if (b.hasAttribute("data-db-scrolldown") || b.hasAttribute("data-db-scrollup")) { const g = $("#dashGrid"); g.scrollBy({ top: g.clientHeight * (b.hasAttribute("data-db-scrollup") ? -1 : 1), behavior: "smooth" }); return; }
    if (b.hasAttribute("data-db-scrolltop")) { $("#dashGrid").scrollTo({ top: 0, behavior: "smooth" }); return; }
    if (b.hasAttribute("data-db-undo")) { undo(); return; }
    if (b.dataset.cell) { const [x, y] = b.dataset.cell.split(",").map(Number); addPanel({ x, y }); return; }
    const id = pEl && pEl.dataset.id;
    if (!id) return;
    if (b.hasAttribute("data-db-filter")) { openFilter(id, b); return; }
    // パネルのスライサー（版 3.52.0）: 値の札を押すと選ぶ・もう一度で外す
    if (b.dataset.dbSpv != null) { const v = b.dataset.dbSpv, cur = pickOf(id); setPick(id, cur.includes(v) ? cur.filter((x) => x !== v) : cur.concat([v])); return; }
    if (b.hasAttribute("data-db-spclear")) { setPick(id, []); say("スライサーの選びを外しました"); return; }
    if (b.dataset.dbQdrop) { setQuick(id, Q.drop(quickOf(id), b.dataset.dbQdrop)); refresh(false); paintPanel(id); return; }
    if (b.hasAttribute("data-db-more")) { if (S.pop === "more") closePop(); else { const el = openPop("more", b, moreHtml(id), "db-morepop"); el.dataset.panel = id; } return; }
    if (b.hasAttribute("data-db-edit")) { openEditor(id); return; }
    if (b.hasAttribute("data-db-dup")) { duplicate(id); return; }
    if (b.hasAttribute("data-db-del")) remove(id);
  }
  function onChange(e) {
    const t = e.target;
    if (t.matches && t.matches("[data-ds-psel]")) { if (t.value === "@range") return; const [k, n] = t.value.split(":"); setSlice({ ...(sliceState() || {}), period: k ? { kind: k, ...(k === "days" ? { n: 7 } : n ? { n: +n } : {}) } : null }); return; }
    if (t.matches && t.matches("[data-ds-gsel]")) {
      if (t.value === "@pick") { const el = openPop("slice", "#dashSlicer [data-ds-gsel]", D.pickHtml(sliceState(), sliceInfo()), "db-slicepop"); D.mixed(el); return; }
      if (t.value === "@custom") return;
      const g = D.groupsOf(S.tree || {}, (sliceState() || {}).set).find((x) => x.name === t.value);
      setSlice({ ...(sliceState() || {}), equips: g ? g.members.slice() : [] }); return;
    }
    if (t.matches && t.matches("[data-db-rows]")) {
      if (t.value === "scroll") { setFlow("scroll"); return; }
      const n = +t.value;
      if (isScroll()) { setFlow("fit"); if (!isScroll() && n >= minRows()) commit((L) => { L.rows = n; }); return; }
      if (n >= minRows()) commit((L) => { L.rows = n; });
    }
  }

  /* ---------------- 大きさが変わったら描き直す（窓・グリッドの段・パネルそのもの〈焦点など〉） ---------------- */
  let ro = null, roT = 0;
  const sizes = new Map();
  function watchSize() {
    if (ro || typeof ResizeObserver === "undefined") return;
    ro = new ResizeObserver(() => { clearTimeout(roT); roT = setTimeout(() => {
      if (!S.active || !S.layout || drag) return;
      measureRow(); paintScrollState();          // 縦に並べる型: 窓の高さが変われば段の高さも（1 画面に 8 段）
      S.layout.panels.forEach((p) => {      // 大きさが変わったパネルだけ描き直す
        const el = document.querySelector(`#dashGrid .db-p[data-id="${CSS.escape(p.id)}"]`); if (!el) return;
        const k = `${el.clientWidth}x${el.clientHeight}`;
        if (sizes.get(p.id) !== k) { sizes.set(p.id, k); paintPanel(p.id); }
      });
    }, 120); });
    ro.observe($("#dashGrid"));
    document.querySelectorAll("#dashGrid .db-p").forEach((el) => ro.observe(el));
  }

  let bound = false;
  function bind() {
    if (bound) return; bound = true;
    const box = $("#dashScreen");
    box.addEventListener("click", onClick);
    box.addEventListener("change", onChange);
    $("#dashGrid").addEventListener("pointerdown", onDown);
    $("#dashGrid").addEventListener("scroll", () => requestAnimationFrame(paintScrollState), { passive: true });
    $("#dashGrid").addEventListener("contextmenu", onMenu);
    // ダブルクリックでも明細（版 3.126.0。Excel のピボットと同じ手。1 回目の押すで開いているので、同じ数なら開いたまま）
    $("#dashGrid").addEventListener("dblclick", (e) => { if (S.edit || S.editing) return; const dr = e.target.closest && e.target.closest("[data-dr]"); if (dr) drillFrom(dr); });
    window.DashDrill?.mount({ active: () => S.active && !S.edit, sources: () => S.sources, say });
    document.addEventListener("keydown", onKey);
    window.addEventListener("resize", () => { clearTimeout(bind.rt); bind.rt = setTimeout(() => { if (S.active) paintBar(); }, 150); });
    // マスタ（設備グループなど）が変わったら、選び（まとめ方）を読み直し、出ていれば数え直す（版 3.39.0）
    document.addEventListener("tpa:masters-changed", () => { loadTree(); loadSources().then(() => { if (S.active && S.layout) refresh(true); }); });
    watchSize();
  }

  async function start() {
    bind();
    if (S.loading) return;
    S.loading = true;
    try {
      await Promise.all([loadList(), loadSources()]);
      await loadSets();
      loadTree();
      // セットを使っていれば、覚えたダッシュボード（セットの中なら）か、セットの 1 つ目を開く
      const ds = setDash(), m = mem();
      if (!S.layout) open(ds.length && !ds.some((x) => String(x.id) === String(m.id)) ? ds[0].id : m.id);
      else { paint(); refresh(false); }
    } catch (e) { say(String(e.message || e)); paint(); }   // say を通す（6 秒で消え、後に回した知らせが続いて出る）
    S.loading = false;
  }

  /** JSON の列を分けた表から、鍵ごとの値の合計のパネルを、新しいダッシュボード（名前は分けた表の名前）に作って開く（版 3.120.0。js/json-expand.js の
      「新しいダッシュボードに…を作る」）。組み込みの標準・ほかのダッシュボードは書き換えない。同じ名前の自分のダッシュボードがあれば、それを作り直す → {ok, name} か {why} */
  let lastMade = null;   // 最後に作ったダッシュボード（「見る」で来たときに、作った知らせを出し直す）
  async function addJsonPanel(v) {
    if (!S.layout) { await start(); }
    await Promise.all([loadSources(), loadList()]);
    const rows = v.shape === "dict" && v.keyCol ? [{ column: v.keyCol, part: "" }] : [];
    // 中身に合う大きさのパネルを 12 × 8 に敷き詰める（版 3.120.0 の作った後の採点 3 回目: 1 枚を全幅・全段にすると、組む所の見本が縮んで
    // 字が読めず〈1280 で 0.38 倍〉、棒も間延びした）。棒のパネルは幅 4 列・高さ 4 段（1280 の組む所でも縮めずに見せる大きさ）。
    // 同じ組みの合計と平均の棒・設備ごとの表（合計・平均・ロット数）・全部の合計とロット数の数字で、右と下を空けない
    // 値の桁を決めておく（版 3.121.0。前は棒 933.44 と表 933.439 で同じ値の桁が違った）: 合計 1 桁・平均 2 桁。ロット数は整数。
    // 数字のパネルの単位はどちらも付けない（前は「1,167 ロット」だけに単位が付き、合計には無かった。何の数かは題で言う）
    const meas = (agg) => (agg === "lots" ? { agg: "lots", utext: "" } : { agg, column: v.valueCol, dec: agg === "avg" ? 2 : 1 });
    const base = { source: v.source, equip: "", top: 0, basis: "work", search: "", period: null,
      filters: rows.length ? [{ column: v.keyCol, op: "not_empty", value: "" }] : [] };   // 空の鍵（分けずに残した行）は数えない
    const panel = (id, at, title, visual, b, extra = {}) => ({ id, ...at, title, visual, sort: visual === "bar" ? "desc" : "", ...base,
      body: { rows: [], cols: [], grand: false, labels: true, chartAt: 0, sub: false, ...b }, ...extra });
    const valueName = v.valueCol || "値", keyName = v.keyCol || "鍵";
    const panels = rows.length ? [
      panel("p1", { x: 0, y: 0, w: 4, h: 4 }, v.title, "bar", { rows, measures: [meas("sum")] }),
      panel("p2", { x: 0, y: 4, w: 4, h: 4 }, `${keyName}ごとの${valueName}の平均`, "bar", { rows, measures: [meas("avg")] }),
      // 数字のパネルは 2 段（前は 3 段で、1728 では 1 つの数の上下に大きな空きが残った）。空いた 1 段は表へ
      panel("p3", { x: 4, y: 0, w: 8, h: 6 }, `${keyName}ごとの${valueName}（表）`, "none", { rows, measures: [meas("sum"), meas("avg"), meas("lots")], grand: true }),
      panel("p4", { x: 4, y: 6, w: 4, h: 2 }, `全部の${valueName}`, "kpi", { measures: [meas("sum")], grand: true }),
      panel("p5", { x: 8, y: 6, w: 4, h: 2 }, "ロット数", "kpi", { measures: [meas("lots")], grand: true }),
    ] : [
      panel("p1", { x: 0, y: 0, w: 4, h: 8 }, v.title, "kpi", { measures: [meas("sum")], grand: true }),
      panel("p2", { x: 4, y: 0, w: 4, h: 8 }, `${valueName}の平均`, "kpi", { measures: [meas("avg")], grand: true }),
      panel("p3", { x: 8, y: 0, w: 4, h: 8 }, "ロット数", "kpi", { measures: [meas("lots")], grand: true }),
    ];
    const p = panels[0];
    const body = { rows: 8, panels };
    const name = String(v.name || "JSON の列").slice(0, 40);
    const had = S.list.find((x) => !x.builtin && x.canEdit && x.name === name && x.scope === "me");
    S.edit = false; S.sel = "";
    const r = had ? await writeLayout("PUT", had.id, { body, base_rev: had.rev }, `「${name}」を作り直しました`)
      : await writeLayout("POST", null, { name, scope: "me", standard: false, body }, `ダッシュボード「${name}」を作りました`);
    if (r.error) return { why: r.error };
    lastMade = { name, at: Date.now() };
    return { ok: true, name, id: p.id, count: panels.length };
  }
  /** 題で探したパネルを選んで見える所へ（足したパネルの「見る」） */
  function focusPanelTitled(title) {
    const p = S.layout && [...S.layout.panels].reverse().find((x) => x.title === title); if (!p) return;
    S.sel = p.id; paint();
    // 作った知らせ（say は 6 秒で消える）は、「見る」で来たときに出し直す（窓の大きさ・作るのにかかった秒によらず出る）
    if (lastMade && Date.now() - lastMade.at < 10 * 60 * 1000) say(`ダッシュボード「${lastMade.name}」を作りました`);
    const el = document.querySelector(`#dashGrid .db-p[data-id="${CSS.escape(p.id)}"]`);
    if (el) { el.scrollIntoView({ block: "nearest" }); el.focus({ preventScroll: true }); }
  }

  // データ元が替わった（JSON の列を分けた表を作った など。版 3.120.0）: データの並びを読み直し、組む所にも渡す
  document.addEventListener("tpa:sources-changed", () => { loadSources().then(() => { if (window.DashEditor) DashEditor.setSources(S.sources); }); });

  window.Dashboard = {
    addJsonPanel, focusPanelTitled,
    activate() {
      S.active = true;
      start();
      if (S.layout) refresh(Date.now() - S.at > POLL_MS / 2);
      clearInterval(S.timer);
      S.timer = setInterval(() => { if (!S.editing && !drag) refresh(true); }, POLL_MS);
    },
    deactivate() { S.active = false; clearInterval(S.timer); S.timer = null; closePop(); window.DashDrill?.closeAll(); },
    /** 評価関数・試験から: いまの組みと答え */
    /** 案を撮る道具（ui-variants.mjs）から: 組みを置き換えて描く（保存はしない） */
    /** 案を撮る道具から: スライサーの字（compact で詰めた形）。置き場を替える案が、道具の行の外に描くため */
    _slicerHtml: (compact = false) => (compact ? D.compactHtml : D.barHtml)(sliceState(), sliceInfo()),
    _flat: (id, on) => setFlat(id, !!on),     // 評価関数（ui-eval-longterm.mjs）・撮る状態: 積み上げを一時的に合計に（版 3.136.0）
    _paint() { paint(); },
    _say(t) { say(t); },
    _setLayout(l) { S.layout = TPA.clone(l); S.saved = JSON.stringify(S.layout); S.answers.clear(); paint(); refresh(true); },
    _open(id) { open(id); },                   // 評価関数（ui-eval-json.mjs）から: そのダッシュボードを開く（版 3.120.0）
    _layout: () => TPA.clone(S.layout),        // 評価関数の見る口（版 3.103.0。tools/ui-eval-capacity.mjs）
    _state: () => ({ id: S.id, edit: S.edit, layout: TPA.clone(S.layout), answers: Object.fromEntries([...S.answers].map(([k, v]) => [k, v.d || { error: v.err }])) }),
    _asked: (id) => { const p = panelOf(id); return p ? asked(p) : null; },   // 評価関数（ui-eval-drill.mjs）: 数を尋ねた組み（版 3.126.0）
    _dirty: () => dirty(),
    // 評価関数（ui-eval-drill.mjs）から: 道具の行の知らせ（版 3.135.0。後に回した知らせが出ないままにならない・編集中は出さない）
    _say: (t) => say(t), _sayLater: (t) => sayLater(t), _msg: () => ({ msg: S.msg, later: say.later.map((x) => x[0]), edit: S.edit }),
    _sayReset: () => { say.later.length = 0; say(""); },
  };
})();

/* =========================================================================
   明細（版 3.126.0。利用者の改良依頼 2026-11-17 の 7「ダッシュボードの表やグラフの数値から、簡易的(一時的)に明細まで見られる」。
   決め方: 採点「ダッシュボードの数から明細へ」（program/docs/SCORING_RECORDS.md の行） の 3 回目の P〈明細のタブ〉83.0 点と、その採点の指摘 1〜9）。
   - 入口: 数の印（[data-dr]: 表のセル・小計・総計・その他・棒・点・扇形・数字・合わせた表のセルと計）を押す・ダブルクリック・右クリックの
     「この数の明細を見る」（dashboard.js）。数の上は指の形、初めての 1 回だけ「数を押すと明細」を知らせる
   - 置き場: 押したパネルを覆わず、ほかのパネルを丸ごと覆ういちばん広い四角（パネルの途中に縁を置かない）。押したパネルは橙の縁と影
   - 頭の帯: 「明細」・データの名前・明細のタブ（5 つ目からは古いタブを「前の n ▾」に畳む）・一時の言葉・「すべて閉じる」。
     Esc はいまのタブを閉じる（最後のタブなら明細を閉じる）
   - 中: 題・行の数・確かめの札（明細から数え直した数がパネルの数と同じか）→ 知らせ（値の計算・見せ方・割る数）→ 範囲の札と「内訳 ▾」→
     表（組みに使った列を先に・見出しで並べ替え・行の高さの倍数の高さ・右と下に送れる印）と計の行 → 一覧で開く ›・Excel に出力・コピー
   - 一時的: 画面の中だけ（覚えない・保存しない・組みを変えない）。閉じれば消える
   数と行は窓（POST /api/dashboard/drill。desktop/src/dashboard.rs の drill・pivot.rs の Drill）が、数を出したときと同じ鍵の決まりで選ぶ
   ========================================================================= */
(function () {
  const { esc } = TPA;
  const PAGE = 1000, ROW_H = 27, MAX_TABS = 4, HINT_KEY = "tpa.drill.hint.v1";   // 出すタブは 4 つまで（5 つ目からは古い方を「前の n ▾」）
  const D = { tabs: [], cur: -1, host: null, seq: 0, inner: null };
  const C = () => window.LotListPivotCharts;
  const num = (v) => (v == null ? "–" : typeof v === "number" ? C().numText(v, null) : String(v));
  const grid = () => document.querySelector("#dashGrid");
  const tab = () => D.tabs[D.cur] || null;

  /** 押したパネルを覆わず、ほかのパネルを丸ごと覆ういちばん広い四角（右・左・下・上の四角を、掛かるパネルの外の縁まで広げる） */
  function cover(pe) {
    const g = grid().getBoundingClientRect(), p = pe.getBoundingClientRect();
    const hit = (a, b) => Math.min(a.right, b.right) - Math.max(a.left, b.left) > 2 && Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 2;
    const uni = (rs) => ({ left: Math.min(...rs.map((r) => r.left)), top: Math.min(...rs.map((r) => r.top)), right: Math.max(...rs.map((r) => r.right)), bottom: Math.max(...rs.map((r) => r.bottom)) });
    const ps = [...grid().querySelectorAll(".db-p")].filter((e) => e !== pe).map((e) => e.getBoundingClientRect());
    const cs = [{ left: p.right + 1, top: p.top, right: g.right, bottom: g.bottom }, { left: g.left, top: p.top, right: p.left - 1, bottom: g.bottom },
      { left: g.left, top: p.bottom + 1, right: g.right, bottom: g.bottom }, { left: g.left, top: g.top, right: g.right, bottom: p.top - 1 }];
    let best = null;
    for (const c of cs) {
      if (c.right - c.left < 40 || c.bottom - c.top < 40) continue;
      let box = c;
      for (let i = 0; i < 12; i++) {
        const hs = ps.filter((r) => hit(r, box)); if (!hs.length) { box = null; break; }
        const u = uni(hs); if (u.left === box.left && u.top === box.top && u.right === box.right && u.bottom === box.bottom) break; box = u;
      }
      if (!box || hit(box, p) || box.right - box.left < 420 || box.bottom - box.top < 240) continue;
      const area = (box.right - box.left) * (box.bottom - box.top);
      if (!best || area > best.area) best = { ...box, area };
    }
    // 入る所が無い（パネルが 1 枚・押したパネルが画面いっぱい）: グリッドの右半分に重ねる
    return best || { left: g.left + g.width / 2, top: g.top, right: g.right, bottom: g.bottom };
  }

  const keyOf = (t) => `${t.panelId}\u0001${t.dr}`;
  /** 開く（spec: {panelId, title, panel〈asked〉, drill, dr〈印の字〉, shown〈押した数の字〉}） */
  function open(spec) {
    const k = keyOf(spec), at = D.tabs.findIndex((t) => keyOf(t) === k);
    if (at >= 0) { D.cur = at; paint(); return; }
    const t = { ...spec, id: ++D.seq, ans: null, err: "", rows: [], loading: true, sort: "", desc: false, pick: null };
    D.tabs.push(t); D.cur = D.tabs.length - 1;
    paint(); load(t, 0);
    try { TPA.local.set(HINT_KEY, 1); } catch (_) { /* 覚えられなくても明細は開く */ }
  }
  async function load(t, offset) {
    t.loading = true; if (!offset) { t.rows = []; t.sy = 0; } if (tab() === t) paintBody();   // 読み直し（並べ替え）は上から。続きを読むときは送り位置を保つ
    const my = (t.ask = (t.ask || 0) + 1);
    try {
      const r = await fetch("/api/dashboard/drill", TPA.json("POST", { panel: t.panel, drill: { ...t.drill, sort: t.sort, desc: t.desc, offset, limit: PAGE } }));
      const d = await r.json().catch(() => ({}));
      if (my !== t.ask) return;
      if (!r.ok) throw new Error(d.error || `明細を読めませんでした（${r.status}）`);
      if (d.unsupported) { t.ans = { unsupported: d.unsupported }; t.err = ""; }
      else { t.ans = d; t.rows = offset ? t.rows.concat(d.rows || []) : d.rows || []; t.err = ""; }
    } catch (e) { if (my === t.ask) t.err = e.message; }
    t.loading = false;
    if (D.tabs.includes(t)) paint();
  }
  function closeTab(i) {
    if (i < 0 || i >= D.tabs.length) return;
    D.tabs.splice(i, 1);
    D.cur = D.tabs.length ? Math.min(D.cur >= i ? D.cur - 1 : D.cur, D.tabs.length - 1) : -1;
    if (D.cur < 0 && D.tabs.length) D.cur = D.tabs.length - 1;
    paint();
  }
  function closeAll() { D.tabs = []; D.cur = -1; D.inner = null; paint(); }

  /** 押した数の印（橙の枠）と押したパネル（橙の縁と影）。描き直しで印が作り直されても付け直す */
  function mark() {
    document.querySelectorAll("#dashGrid .dd-src").forEach((e) => e.classList.remove("dd-src"));
    document.querySelectorAll("#dashGrid .db-p.dd-keep").forEach((e) => e.classList.remove("dd-keep"));
    const t = tab(); if (!t) return null;
    const pe = grid().querySelector(`.db-p[data-id="${CSS.escape(t.panelId)}"]`); if (!pe) return null;
    pe.classList.add("dd-keep");
    const el = [...pe.querySelectorAll("[data-dr]")].find((x) => x.dataset.dr === t.dr);
    if (el) el.classList.add("dd-src");
    return pe;
  }

  /** 描き直さずに、印と置き場だけを合わせる（パネルが描き直されたとき・大きさが変わったとき。表の送り位置を残す） */
  function place() {
    const box = document.querySelector("#dashDrill"), t = tab();
    if (!box || !t) return;
    const pe = mark();
    if (!pe || !D.host || !D.host.active()) { box.remove(); return; }
    const r = cover(pe);
    Object.assign(box.style, { left: `${Math.round(r.left)}px`, top: `${Math.round(r.top)}px`, width: `${Math.round(r.right - r.left)}px`, height: `${Math.round(r.bottom - r.top)}px` });
  }

  /* ---------------- 描く ---------------- */
  function cellName(t) {
    const a = t.ans || {};
    const cs = (a.conds || []).filter((c) => c.from === "cell").map((c) => c.value);
    return cs.length ? cs.join(" · ") : t.drill.keep ? "その他（上位に入らなかった行）" : `${t.title}（総計）`;
  }
  /** タブの名前（短く。総計はパネルの題） */
  function tabName(t) {
    const cs = ((t.ans || {}).conds || []).filter((c) => c.from === "cell").map((c) => c.value);
    return cs.length ? cs.join(" · ") : t.drill.keep ? "その他" : t.title;
  }
  const unitOf = (a) => { const m = a.measure || {}; return m.agg === "lots" ? (a.source === "work" ? "本" : "ロット") : m.agg === "count" ? "件" : ""; };
  function checkHtml(t) {
    const a = t.ans || {}, ck = a.check || {}, m = a.measure || {};
    const what = m.agg === "lots" || m.agg === "count" ? "" : `${m.name || ""} `;
    // 長期推移・設備の実力の年の棒（版 3.136.0）: 明細はその年の月の行を全部。棒の数は月平均（か率）。
    //   足せる値（件数・合計）は、サーバーがその年の月のセルの計（値の計算の前）と明細から数えた数を比べる（ck.same）。
    //   ロット数は、明細の数を月の数で割って棒の数と比べる（月をまたぐロットがあると少し違いうる）
    if (t.drill.rs && ck.again != null) {
      const n = t.drill.avg || 1, per = Number(ck.again) / n;
      const same = ck.same != null ? ck.same : t.shown != null && n > 1 && Math.abs(Number(t.shown) - per) <= Math.max(0.051, Math.abs(per) * 0.005);
      return n > 1 ? `<span class="dd-ok${same ? "" : " is-bad"}" title="棒の数は ${n} か月の月平均です">${same ? "✓ パネルと同じ" : "! パネルと違う"} ${esc(what)}${n} か月の計 ${esc(num(ck.again))} ${esc(unitOf(a))}（棒は月平均）</span>`
        : `<span class="dd-ok" title="棒の数は出来高を稼働の数で割った率です。明細は出来高の元の行です">${esc(t.drill.span || "")}の出来高 ${esc(what)}${esc(num(ck.again))} ${esc(unitOf(a))}（棒は率）</span>`;
    }
    if (ck.same === true) return `<span class="dd-ok" title="明細の行から数え直した数（${esc(num(ck.again))}）が、パネルの数（${esc(num(ck.raw))}）と同じです">✓ パネルと同じ ${esc(what)}${esc(num(ck.again))} ${esc(unitOf(a))}</span>`;
    if (ck.same === false) return `<span class="dd-ok is-bad" title="明細の行から数え直した数と、パネルの数が違います">! パネルと違う（明細 ${esc(num(ck.again))}・パネル ${esc(num(ck.raw))}）</span>`;
    if (t.drill.keep && t.shown != null && ck.again != null) {
      const same = Math.abs(Number(t.shown) - Number(ck.again)) < 1e-9;
      return `<span class="dd-ok${same ? "" : " is-bad"}">${same ? "✓ パネルと同じ" : "! パネルと違う"} ${esc(what)}${esc(num(ck.again))} ${esc(unitOf(a))}</span>`;
    }
    return "";
  }
  function columnsOf(t) {
    const a = t.ans || {}, cols = a.columns || [], used = (a.used || []).filter((c) => cols.includes(c));
    const order = used.concat(cols.filter((c) => !used.includes(c))).map((c) => ({ name: c, at: cols.indexOf(c), used: used.includes(c) }));
    // 読んだ行のどれにも値の無い列は出さない（数を言う）
    const filled = order.filter((c) => c.used || t.rows.some((r) => r[c.at] != null && r[c.at] !== ""));
    const out = a.multi ? [{ name: "設備", at: cols.length, used: true, part: true }].concat(filled) : filled;
    return { cols: out, empty: order.length - filled.length };
  }
  function rowsOf(t) {
    if (!t.pick) return t.rows;
    const { at, v } = t.pick;
    return t.rows.filter((r) => String(r[at] ?? "") === v);
  }
  const cellText = (v) => (v == null ? "" : typeof v === "number" ? (Number.isInteger(v) ? String(v) : String(Math.round(v * 1e6) / 1e6)) : String(v));

  function tabsHtml(max = MAX_TABS) {
    // 出すタブ: 新しい方から max 個（いまのタブはいつも出す）。ほかは「前の n ▾」に畳む
    let show = D.tabs.slice(-max);
    if (D.cur >= 0 && !show.includes(D.tabs[D.cur])) show = [D.tabs[D.cur], ...show.slice(1)];
    const hidden = D.tabs.length - show.length;
    const one = (t) => { const i = D.tabs.indexOf(t), a = t.ans || {}, v = a.check ? num(a.check.cell ?? a.check.again) : t.shownText || "";
      return `<span class="dd-tab${i === D.cur ? " is-on" : ""}" role="tab" aria-selected="${i === D.cur}"><button type="button" class="dd-tabb" data-dd-tab="${i}" title="${esc(t.title)} の ${esc(cellName(t))}">${esc(t.ans ? tabName(t) : "…")}${v ? ` <b>${esc(v)}</b>` : ""}</button>`
        + `<button type="button" class="dd-tabx" data-dd-x="${i}" aria-label="この明細を閉じる" title="この明細を閉じる（Esc）">×</button></span>`; };
    return (hidden ? `<button type="button" class="dd-more" data-dd-more title="前に開いた明細（押すと選べます）">前の ${hidden} ▾</button>` : "") + show.map(one).join("");
  }
  function paint() {
    let box = document.querySelector("#dashDrill");
    const t = tab(), pe = mark();
    if (!t || !pe || !D.host || !D.host.active()) { if (box) box.remove(); return; }
    if (!box) { box = document.createElement("section"); box.id = "dashDrill"; box.className = "dd"; box.setAttribute("aria-label", "明細"); document.body.append(box); box.addEventListener("click", onClick); box.addEventListener("change", onChange);
      box.addEventListener("pointerdown", (e) => { const bar = e.target.closest(".dd-hbar"); if (bar && e.button === 0) barDrag(bar.closest(".dd-in"), e); }); }
    const r = cover(pe);
    Object.assign(box.style, { left: `${Math.round(r.left)}px`, top: `${Math.round(r.top)}px`, width: `${Math.round(r.right - r.left)}px`, height: `${Math.round(r.bottom - r.top)}px` });
    const src = (t.ans && t.ans.sourceName) || t.srcName || "";
    box.innerHTML = `<div class="dd-strip"><b class="dd-lab">明細</b>${src ? `<span class="dd-srcname" title="データ">${esc(src)}</span>` : ""}<div class="dd-tabs" role="tablist">${tabsHtml()}</div><span class="dd-sp"></span>`
      + `<span class="dd-temp" title="閉じると消え、ダッシュボードの組みは変わりません（保存もしません）">一時の表示（組みは変わりません）</span>`
      + `<button type="button" class="dd-all" data-dd-all title="明細をすべて閉じる">すべて閉じる</button></div><div class="dd-in"></div>`;
    // 頭の帯に入らなければ、タブを減らす → 一時の言葉を短く（字を切らない・重ねない）
    const strip = box.querySelector(".dd-strip"), tabsEl = box.querySelector(".dd-tabs"), temp = box.querySelector(".dd-temp");
    const over = () => strip.scrollWidth > strip.clientWidth + 1;
    // 入らなければ: タブを 2 つまで減らす → 一時の言葉を短く → タブを 1 つ → 一時の言葉は吹き出しだけ（字を切らない・重ねない）
    for (let m = MAX_TABS - 1; m >= 2 && over(); m--) tabsEl.innerHTML = tabsHtml(m);
    if (over()) temp.textContent = "一時の表示";
    if (over()) tabsEl.innerHTML = tabsHtml(1);
    if (over()) temp.hidden = true;
    paintBody();
  }
  function paintBody() {
    const box = document.querySelector("#dashDrill"), t = tab(); if (!box || !t) return;
    const inn = box.querySelector(".dd-in"), a = t.ans;
    if (!a) { inn.innerHTML = t.err ? `<p class="dd-msg is-err">${esc(t.err)}</p>` : '<p class="dd-msg">元の行を読んでいます…</p>'; return; }
    if (a.unsupported) { inn.innerHTML = `<div class="dd-ttl"><h2>${esc(t.shownName || t.title)}</h2></div><p class="dd-msg is-no">${esc(a.unsupported)}</p>`; return; }
    const { cols, empty } = columnsOf(t), rows = rowsOf(t);
    const conds = (a.conds || []).filter((c) => c.what !== "データ").map((c) => `<span class="dd-c${c.from === "cell" ? " is-cell" : ""}" title="${c.from === "cell" ? "この数の行・列" : c.from === "filter" ? "パネルの条件" : "パネル・スライサーの決まり"}"><i>${esc(c.what)}</i>${esc(c.value)}</span>`).join("");
    const notes = (a.notes || []).map((n) => `<p class="dd-note">${esc(n)}</p>`).join("");
    const one = a.parts && a.parts.length === 1 && Array.isArray(a.parts[0].rowids);
    const why = !one ? (a.parts && a.parts.length > 1 ? "設備をまたぐ明細は、一覧の 1 つの画面に入りません（Excel に出力で全部の行を出せます）" : "この表は行の番号が無いので、一覧で同じ行を開けません") : "";
    inn.innerHTML = `<div class="dd-ttl"><h2 title="${esc(t.title)} の数から">${esc(cellName(t))}</h2><span class="dd-big">${(a.total || 0).toLocaleString()}<small>行</small></span>${checkHtml(t)}</div>${notes}`
      + `<div class="dd-chips">${conds}<span class="dd-sp"></span>`
      // 右・左に続く列の札（版 3.127.0）: 表の上の範囲の札の行の右（表の右の端の真上）。見出しの行には重ねない（見出しの字を隠さない・切らない）
      + '<button type="button" class="dd-side is-l" data-dd-side="-1" hidden></button><button type="button" class="dd-side is-r" data-dd-side="1" hidden></button>'
      + `<button type="button" class="dd-inb" data-dd-inner aria-expanded="${!!D.inner}" title="明細の多い値を列ごとに見ます">内訳 ▾</button></div>`
      + (t.pick ? `<div class="dd-picked">内訳で絞っています: <b>${esc(t.pick.col)}＝${esc(t.pick.v || "（空）")}</b>（${rows.length.toLocaleString()} 行）<button type="button" class="dd-pickx" data-dd-unpick>× 外す</button></div>` : "")
      + `<div class="dd-tbox"><div class="dd-tw" tabindex="0"><table class="dd-t"><thead><tr><th class="dd-n">#</th>${cols.map((c) => `<th class="${c.used ? "is-used" : ""}${t.sort === c.name ? " is-sort" : ""}"${c.part ? "" : ` data-dd-sort="${esc(c.name)}"`} title="${c.part ? "設備（作業実績のファイル）" : c.used ? "この数の組みに使った列（押すと並べ替え）" : "押すと並べ替え"}">${c.used ? '<span class="dd-dot" aria-hidden="true"></span>' : ""}${esc(c.name)}${t.sort === c.name ? (t.desc ? " ▼" : " ▲") : ""}</th>`).join("")}</tr></thead><tbody></tbody></table></div>`
      // 右・左に続く列（版 3.127.0。前は薄い影だけで、送り棒も出ず、右に列があると分からなかった）: 札「あと n 列 ›」「‹ 前 n 列」（範囲の札の行）と細い送り棒
      + '<div class="dd-hbar" style="visibility:hidden"><i></i></div>'
      + `<div class="dd-sum"><b>計</b> ${(t.pick ? rows.length : a.total || 0).toLocaleString()} 行${a.lotsBy ? `・${a.source === "work" ? "作業" : "ロット"}数 ${(a.lots || 0).toLocaleString()}` : ""}<span>列 ${cols.length}${empty ? `（値の無い ${empty} 列は畳んでいます）` : ""}</span></div></div>`
      + `<div class="dd-ft"><button type="button" class="btn-primary" data-dd-list${one ? "" : " disabled"} title="${esc(why || "同じ行を、一覧の画面で一時の絞りとして開きます（一覧の覚えは変えません）")}">一覧で開く ›</button>`
      + '<button type="button" class="pv-btn" data-dd-xlsx title="明細の全部の行を Excel のファイルに出力します">↓ Excel に出力</button><button type="button" class="pv-btn" data-dd-copy title="明細の全部の行を、タブ区切りでコピーします（Excel に貼れます）">コピー</button>'
      + (t.loading ? '<span class="dd-wait">読んでいます…</span>' : "") + "</div>";
    if (D.inner) innerPop(inn);
    fitTable(inn, cols, rows, t);
  }
  /** 表の高さを行の高さの倍数にし（行の途中で切らない）、見える分だけ描く。右・下に送れる印 */
  function fitTable(inn, cols, rows, t) {
    const tw = inn.querySelector(".dd-tw"), tb = inn.querySelector("tbody"), box = inn.querySelector(".dd-tbox");
    const head = inn.querySelector("thead").getBoundingClientRect().height || ROW_H;
    // 表を 0 にした高さで、ほかの段が使う高さを測る（残りを行の高さの倍数に。行の途中で切らない）
    tw.style.height = "0px";
    const cs = getComputedStyle(inn), kids = [...inn.children];
    const used = kids.reduce((a, k) => a + k.offsetHeight, 0) + (parseFloat(cs.rowGap) || 0) * Math.max(0, kids.length - 1) + (parseFloat(cs.paddingTop) || 0) + (parseFloat(cs.paddingBottom) || 0);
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
      // 読んだ行の終わりに近づいたら、続きを読む
      if (!t.pick && !t.loading && t.ans && t.rows.length < (t.ans.total || 0) && end >= t.rows.length - 5) { t.loading = true; load(t, t.rows.length); }
    };
    // 送り位置はタブが覚え、描き直し（窓の大きさ・ほかのタブの読み終わり・続きの行の読み始め）でも戻す（版 3.131.0。前は表を作り直すたびに左上へ戻った）
    tw.onscroll = () => { t.sx = tw.scrollLeft; t.sy = tw.scrollTop; draw(); };
    draw();
    if (t.sx || t.sy) { tw.scrollLeft = t.sx || 0; tw.scrollTop = t.sy || 0; draw(); }
  }
  /** 見えている所の外の列（見出しの th の位置で数える。一部でも切れていれば外に数える）。{ left: [th…], right: [th…] } */
  function outside(tw) {
    const cs = cols(tw), a = tw.scrollLeft, b = a + tw.clientWidth;
    return { left: cs.filter((c) => c.l < a - 1).map((c) => c.th), right: cs.filter((c) => c.r > b + 1).map((c) => c.th) };
  }
  /** 見出しの列の位置（表の中の座標。見た目の位置で測る。見出しは sticky なので offsetLeft は表の外の箱から測られ、当てにしない。版 3.131.0） */
  function cols(tw) {
    const tr = tw.getBoundingClientRect(), o = tr.left + tw.clientLeft - tw.scrollLeft;
    return [...tw.querySelectorAll("thead th")].slice(1).map((th) => { const q = th.getBoundingClientRect(); return { th, l: q.left - o, r: q.right - o }; });
  }
  /** 表の上の札「‹ 前 n 列」「あと n 列 ›」と細い送り棒（版 3.127.0）。札は範囲の札の行の右（見出しの行には重ねない） */
  function sides(inn) {
    const tw = inn.querySelector(".dd-tw"), bar = inn.querySelector(".dd-hbar"); if (!tw || !bar) return;
    const o = outside(tw), wide = tw.scrollWidth > tw.clientWidth + 2;
    for (const [el, list, text] of [[inn.querySelector(".dd-side.is-l"), o.left, (n) => `‹ 前 ${n} 列`], [inn.querySelector(".dd-side.is-r"), o.right, (n) => `あと ${n} 列 ›`]]) {
      el.hidden = !list.length; el.textContent = list.length ? text(list.length) : "";
      el.title = list.length ? `${el.classList.contains("is-r") ? "右" : "左"}に続く列: ${list.map((th) => th.textContent.replace(/[▲▼]/g, "").trim()).join("・")}（押すと送ります。表の上で Shift＋ホイールでも）` : "";
    }
    bar.style.visibility = wide ? "" : "hidden";   // 表の下の縁に重ねる（高さを取らない）
    if (wide) {
      const w = tw.clientWidth, k = w / tw.scrollWidth, i = bar.firstElementChild;
      bar.style.width = `${w}px`;
      i.style.width = `${Math.max(24, Math.round(w * k))}px`;
      i.style.transform = `translateX(${Math.round((tw.scrollLeft / Math.max(1, tw.scrollWidth - w)) * (w - Math.max(24, Math.round(w * k))))}px)`;
    }
  }
  /** 端の札を押した: 次の列（右なら切れている最初の列の左の端を、左なら前の列を見える所の左の端へ。列の区切りで止める） */
  function sideGo(inn, dir) {
    const tw = inn.querySelector(".dd-tw"), cs = cols(tw), a = tw.scrollLeft, w = tw.clientWidth, max = tw.scrollWidth - w;
    const cut = dir > 0 ? cs.find((c) => c.r > a + w + 1) : [...cs].reverse().find((c) => c.l < a - 1);
    if (!cut) return;
    if (dir > 0) {
      // 切れている最初の列が入り切る所まで、列の区切りで送る（左の端に来るのは列の頭）。少しだけ切れているときも、
      // 左の端の列を 1 つは送る（前は 4px 切れの列で「#」の列だけを隠して止まり、押しても列が送られなかった。版 3.131.0）
      const head = cs.find((c) => c.l >= a - 1), least = head ? head.l + 1 : a + 1;
      const stop = cs.find((c) => c.l >= Math.max(cut.r - w, least)) || cut;
      tw.scrollLeft = Math.min(max, Math.round(stop.l));
    } else {
      // 左に切れている最後の列が見える所に入る所まで（列の区切りで止める。いちばん左なら # の列も見せる）
      const stop = cs.find((c) => c.l >= cut.r - w) || cs[0];
      tw.scrollLeft = stop === cs[0] ? 0 : Math.round(Math.min(stop.l, cut.l));
    }
  }
  /** 細い送り棒を押す・引く（押した所へ送る） */
  function barDrag(inn, e) {
    const tw = inn.querySelector(".dd-tw"), bar = inn.querySelector(".dd-hbar"), r = bar.getBoundingClientRect(), th = bar.firstElementChild.offsetWidth;
    const to = (x) => { tw.scrollLeft = ((x - r.left - th / 2) / Math.max(1, r.width - th)) * (tw.scrollWidth - tw.clientWidth); };
    to(e.clientX);
    const mv = (ev) => to(ev.clientX), up = () => { removeEventListener("pointermove", mv); removeEventListener("pointerup", up); };
    addEventListener("pointermove", mv); addEventListener("pointerup", up);
    e.preventDefault();
  }
  /** 内訳: 列を選ぶと、明細の多い値（読んだ行で数える）。値を押すと、その値の行だけ（一時） */
  function innerPop(inn) {
    const t = tab(), { cols } = columnsOf(t), pickable = cols.filter((c) => !c.part);
    if (!pickable.length) return;
    if (!D.inner || !pickable.some((c) => c.name === D.inner)) {
      const few = pickable.find((c) => !c.used && new Set(t.rows.map((r) => r[c.at])).size <= 30);
      D.inner = (few || pickable[0]).name;
    }
    const c = pickable.find((x) => x.name === D.inner), counts = new Map();
    t.rows.forEach((r) => { const v = r[c.at] == null ? "" : String(r[c.at]); counts.set(v, (counts.get(v) || 0) + 1); });
    const top = [...counts].sort((a, b) => b[1] - a[1]).slice(0, 8), max = top.length ? top[0][1] : 1;
    const part = t.rows.length < ((t.ans || {}).total || 0) ? `（読んだ ${t.rows.length.toLocaleString()} 行で数えました）` : "";
    const pop = document.createElement("div");
    pop.className = "dd-inner";
    pop.innerHTML = `<div class="dd-ih"><b>内訳</b><select data-dd-icol aria-label="内訳を見る列">${pickable.map((x) => `<option${x.name === D.inner ? " selected" : ""}>${esc(x.name)}</option>`).join("")}</select><small>${esc(part)}</small><span class="dd-sp"></span><button type="button" class="dd-ix" data-dd-inner aria-label="内訳を閉じる">×</button></div>`
      + `<div class="dd-il">${top.map(([v, n]) => `<button type="button" class="dd-iv" data-dd-pick="${esc(v)}" title="${esc(v || "（空）")} の ${n} 行だけを見る"><span class="dd-iname">${esc(v || "（空）")}</span><span class="dd-ibar"><i style="width:${(n / max * 100).toFixed(1)}%"></i></span><b>${n.toLocaleString()}</b></button>`).join("")}${counts.size > 8 ? `<small class="dd-irest">ほか ${counts.size - 8} 種類</small>` : ""}</div>`;
    inn.querySelector(".dd-chips").after(pop);
  }

  /* ---------------- 押す ---------------- */
  async function allRows(t) {
    const a = t.ans || {}, total = Math.min(a.total || 0, 50000);
    let rows = t.rows.slice();
    while (rows.length < total) {
      const r = await fetch("/api/dashboard/drill", TPA.json("POST", { panel: t.panel, drill: { ...t.drill, sort: t.sort, desc: t.desc, offset: rows.length, limit: 5000 } }));
      const d = await r.json(); if (!r.ok || !(d.rows || []).length) break;
      rows = rows.concat(d.rows);
    }
    return rows;
  }
  async function exportRows(kind) {
    const t = tab(); if (!t || !t.ans || t.ans.unsupported) return;
    const { cols } = columnsOf(t), rows = t.pick ? rowsOf(t) : await allRows(t);
    const head = cols.map((c) => c.name), body = rows.map((r) => cols.map((c) => r[c.at] ?? ""));
    if (kind === "copy") {
      const tsv = [head, ...body].map((r) => r.map((v) => String(v).replace(/[\t\r\n]+/g, " ")).join("\t")).join("\n");
      try { await navigator.clipboard.writeText(tsv); D.host.say(`明細 ${body.length.toLocaleString()} 行をコピーしました（Excel に貼り付けられます）`); } catch (_) { D.host.say("この PC ではクリップボードに入れられませんでした"); }
      return;
    }
    if (!window.XlsxWriter) return;
    const a = t.ans, cond = [["項目", "値"], ["パネル", t.title], ["数", cellName(t)], ...(a.conds || []).map((c) => [c.what, c.value]), ["行の数", a.total], ["出力", new Date().toLocaleString("ja-JP")]];
    const bytes = await window.XlsxWriter.build([{ name: "明細", rows: [head, ...body], header: true }, { name: "明細の条件", rows: cond, header: true }]);
    const p = (n) => String(n).padStart(2, "0"), d = new Date(), app = document.querySelector('meta[name="tpa-app"]')?.content || "アプリ";   // アプリ名は app/brand.json（画面の <meta name="tpa-app">）
    const safe = (s) => String(s).replace(/[\\/:*?"<>|]/g, "_").slice(0, 40);
    TPA.download(new Blob([bytes], { type: window.XlsxWriter.MIME }), `${safe(app.trim())}_明細_${safe(t.title)}_${safe(cellName(t))}_${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}_${p(d.getHours())}${p(d.getMinutes())}.xlsx`);
    D.host.say(`明細 ${body.length.toLocaleString()} 行を Excel に出力しました`);
  }
  function openList() {
    const t = tab(), a = t && t.ans; if (!a || !a.parts || a.parts.length !== 1) return;
    const part = a.parts[0], src = a.source || "lot";
    let equip = "";
    if (src === "work") { const s = (D.host.sources() || []).find((x) => x.key === "work"), e = ((s && s.equips) || []).find((x) => x.name === part.name); equip = e ? e.key : ""; }
    const ok = window.LotList && window.LotList.openDrill({ source: src, equip, table: part.table, rowids: part.rowids, panel: t.title, cell: cellName(t), value: num((a.check || {}).cell ?? a.total) });
    if (!ok) D.host.say("この明細は一覧で開けません");
  }
  function onClick(e) {
    const b = e.target.closest("button"); if (!b) return;
    const t = tab();
    if (b.dataset.ddTab != null) { D.cur = +b.dataset.ddTab; D.inner = null; paint(); return; }
    if (b.dataset.ddX != null) { closeTab(+b.dataset.ddX); return; }
    if (b.hasAttribute("data-dd-all")) { closeAll(); return; }
    if (b.hasAttribute("data-dd-more")) {
      const r = b.getBoundingClientRect(), hidden = D.tabs.slice(0, D.tabs.length - MAX_TABS);
      TPA.menu({ x: r.left, y: r.bottom + 4, head: "前に開いた明細", items: hidden.map((x) => ({ label: `${tabName(x)} ${x.ans && x.ans.check ? num(x.ans.check.cell ?? x.ans.check.again) : ""}`, why: x.title, run: () => { D.cur = D.tabs.indexOf(x); paint(); } })) });
      return;
    }
    if (!t) return;
    if (b.dataset.ddSort != null) { const c = b.dataset.ddSort; t.desc = t.sort === c ? !t.desc : false; t.sort = c; load(t, 0); return; }
    if (b.hasAttribute("data-dd-inner")) { D.inner = D.inner ? null : ""; paintBody(); return; }
    if (b.dataset.ddPick != null) { t.pick = { col: D.inner, at: columnsOf(t).cols.find((c) => c.name === D.inner).at, v: b.dataset.ddPick }; t.sy = 0; D.inner = null; paintBody(); return; }
    if (b.hasAttribute("data-dd-unpick")) { t.pick = null; t.sy = 0; paintBody(); return; }
    if (b.dataset.ddSide != null) { sideGo(b.closest(".dd-in"), +b.dataset.ddSide); return; }
    if (b.hasAttribute("data-dd-list")) { openList(); return; }
    if (b.hasAttribute("data-dd-xlsx")) { exportRows("xlsx"); return; }
    if (b.hasAttribute("data-dd-copy")) { exportRows("copy"); }
  }
  function onChange(e) { if (e.target.matches("[data-dd-icol]")) { D.inner = e.target.value; paintBody(); } }
  // 見出しの th は button でないので、並べ替えは th を押しても（押す所を広く）
  document.addEventListener("click", (e) => { const th = e.target.closest && e.target.closest("#dashDrill th[data-dd-sort]"); if (!th) return; const t = tab(); if (!t) return; const c = th.dataset.ddSort; t.desc = t.sort === c ? !t.desc : false; t.sort = c; load(t, 0); });
  document.addEventListener("keydown", (e) => {
    if (e.key !== "Escape" || !tab() || !document.querySelector("#dashDrill")) return;
    if (document.querySelector(".tpa-menu, .us-card")) return;      // メニュー・確かめの窓が先
    e.preventDefault(); closeTab(D.cur);
  });
  window.addEventListener("resize", () => { clearTimeout(D.rt); D.rt = setTimeout(() => { if (tab()) paint(); }, 120); });   // 大きさが変われば表の行の数も変わる

  window.DashDrill = {
    mount(host) { D.host = host; },
    open, close: () => closeTab(D.cur), closeAll, sync: place,
    isOpen: () => !!tab(),
    hintSeen: () => { try { return !!TPA.local.get(HINT_KEY, 0); } catch (_) { return true; } },
    markHint: () => { try { TPA.local.set(HINT_KEY, 1); } catch (_) { /* 覚えられなくてよい */ } },
    /** 評価関数（ui-eval-drill.mjs）の見る口: タブ・いまの答え */
    _state: () => ({ tabs: D.tabs.map((t) => ({ title: t.title, cell: t.ans ? cellName(t) : "", total: t.ans && t.ans.total, lots: t.ans && t.ans.lots, check: t.ans && t.ans.check, unsupported: t.ans && t.ans.unsupported, loaded: t.rows.length, err: t.err, loading: t.loading })), cur: D.cur }),
  };
})();

