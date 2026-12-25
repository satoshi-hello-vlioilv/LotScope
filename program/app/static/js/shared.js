/* =========================================================================
   画面の共通部品（どのファイルも同じ書き方を写さない）
   - window.TPA の1つだけを出す。上の階層に名前を置かない（app.js・master.js は上の階層で $ などを
     宣言しているので、ここで宣言するとぶつかって読み込めなくなる）。
   - 最初に読み込む（index.html）。list-formula.js は WaveLog と同じものを保つため使わない。
   ========================================================================= */
(function () {
  "use strict";
  const ESC = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };
  /* 日本語の変換中か（どの欄でも。TPA.afterIme が、確定まで描き直しを待つ）。確定の後、その欄の確定の受け手（compositionend）の後で、待たせた物を呼ぶ */
  let imeNow = false;
  const imeLater = new Map();
  document.addEventListener("compositionstart", () => { imeNow = true; }, true);
  document.addEventListener("compositionend", () => {
    imeNow = false;
    setTimeout(() => { if (imeNow) return; const fs = [...imeLater.values()]; imeLater.clear(); fs.forEach((f) => f()); }, 0);
  }, true);

  /* 覚える場所（localStorage / sessionStorage）。プライベート・容量切れ・止められた PC でも投げずに既定で動く。
     get/set は JSON で、getRaw/setRaw は文字のまま（以前から文字で覚えている項目のため）。
     changed(k): 中身が変わったときだけ呼ぶ（localStorage は画面の設定の控えへ送る。下の uiState）。 */
  const store = (area, changed = () => {}) => {
    const setRaw = (k, v) => { try { if (area().getItem(k) === String(v)) return; area().setItem(k, String(v)); changed(k); } catch (_) { /* 覚えられなくても動く */ } };
    return {
      get(k, d) { try { const v = JSON.parse(area().getItem(k)); return v == null ? d : v; } catch (_) { return d; } },
      set: (k, v) => setRaw(k, JSON.stringify(v)),
      getRaw(k, d = null) { try { const v = area().getItem(k); return v == null ? d : v; } catch (_) { return d; } },
      setRaw,
      remove(k) { try { if (area().getItem(k) == null) return; area().removeItem(k); changed(k); } catch (_) { /* 覚えられなくても動く */ } },
    };
  };

  /* 画面の設定の控え（前の版の ui_state）。localStorage は画面の置き場（オリジン）ごとに別なので、
     WebView の作業場所が消えても戻せるように・以前のブラウザ版（ポートの置き場）で使い込んだ設定を引き継ぐために、
     覚え直すたびに「変わった名前だけ」を控えに重ね、開くときに控えの版（rev）が進んでいれば戻す（サーバーが TPA_UI_STATE として画面に埋める）。
     - 控えに入れるのは tpa. で始まる名前だけ。どの版の控えと揃っているかは tpa. で始まらない名前（REV）に覚える
     - 送ったあと、控えの版が自分の続き（＋1）でなければ、ほかの窓も重ねている。REV を進めず、次に開くとき控え全体から戻す
     - 一度も揃えたことのない画面に設定があれば、それは前の版から使ってきた設定。控えは足りない名前だけ補い、手元をすべて重ねる
       （先に開いたデスクトップ版の「まだ何も決めていない設定」で、使い込んだ設定を消さない） */
  const uiState = (() => {
    const PREFIX = "tpa.", REV = "tpaUiRev", DELAY_MS = 1500, URL = "/api/ui-state";
    const ls = () => window.localStorage;
    const appKeys = () => { const out = []; for (let i = 0; i < ls().length; i++) { const k = ls().key(i); if (k && k.startsWith(PREFIX)) out.push(k); } return out; };
    const pending = new Set();                         // 送っていない名前
    // 閉じる瞬間の送り方。使えない・投げる WebView（Linux の WebKitGTK は自前の仕組み tpa:// 宛てで投げる）では false → fetch で送る
    const sendBeacon = (url, body) => { try { return !!navigator.sendBeacon && navigator.sendBeacon(url, new Blob([body], { type: "application/json" })); } catch (_) { return false; } };
    let timer = null;
    function save(beacon) {
      clearTimeout(timer); timer = null;
      if (!pending.size) return Promise.resolve();
      try {
        const changed = {}, removed = [], keys = [...pending];
        keys.forEach((k) => { const v = ls().getItem(k); if (v == null) removed.push(k); else changed[k] = v; });
        pending.clear();
        const body = JSON.stringify({ changed, removed }), base = +ls().getItem(REV) || 0;
        if (beacon && sendBeacon(URL, body)) return Promise.resolve();
        return fetch(URL, { method: "POST", headers: { "Content-Type": "application/json" }, body, keepalive: body.length < 60000 })
          .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
          // 自分の続きなら控えと揃っている。そうでなくても「一度は送れた」（前の版の設定は控えに入った）印に 0 を置き、
          // 次に開くとき控え全体から戻す（印が無いままだと、開くたびに前の版の設定として重ね続ける）
          .then((d) => { if (d.rev === base + 1) ls().setItem(REV, String(d.rev)); else if (ls().getItem(REV) == null) ls().setItem(REV, "0"); })
          .catch(() => { keys.forEach((k) => pending.add(k)); });   // 送れなかった名前は次に送る（戻り値: 送り終えたら解決）
      } catch (_) { /* 送れなくても画面は動く */ }
      return Promise.resolve();
    }
    function touched(k) {
      if (!String(k).startsWith(PREFIX)) return;
      pending.add(k); clearTimeout(timer); timer = setTimeout(save, DELAY_MS);
    }
    (function restore() {
      try {
        const snap = window.TPA_UI_STATE;
        if (!snap) return;                                   // 控えを埋めていない画面（LotDsp 照合など）は戻さない
        const rev = ls().getItem(REV), keys = snap.keys || {}, local = appKeys();
        if (rev == null && local.length) {                   // 前の版から使ってきた設定
          Object.entries(keys).forEach(([k, v]) => { if (ls().getItem(k) == null) ls().setItem(k, v); });
          local.forEach(touched);
        } else if (rev == null && !local.length && !(snap.rev || 0)) {
          // 入れたばかりの PC（画面の設定も控えも無い）: 開発者が置いた一覧の表示の初期設定を当てる（前の版の ui_defaults）
          const defs = (window.TPA_UI_PROFILE || {}).defaults || {};
          Object.entries(defs).forEach(([k, v]) => { ls().setItem(k, v); touched(k); });
        } else if ((snap.rev || 0) > (+rev || 0)) {
          local.forEach((k) => { if (!(k in keys)) ls().removeItem(k); });
          Object.entries(keys).forEach(([k, v]) => ls().setItem(k, v));
          ls().setItem(REV, String(snap.rev));
        }
      } catch (_) { /* 戻せなくても既定で動く */ }
    })();
    addEventListener("pagehide", () => save(true));
    document.addEventListener("visibilitychange", () => { if (document.visibilityState === "hidden") save(true); });
    return { touched, flush: () => save(false) };
  })();

  let measureCtx = null;

  /* 重なって開く窓（更新履歴・マスタ管理とその上のフォーム・削除の確認・取込ダイアログ）。
     Esc はいちばん上に開いている1枚だけを閉じる（登録した順＝重なる順。後から登録した物ほど上）。
     ほかが先に Esc を使った（preventDefault）ときは何もしない（メニュー・問い合わせ中のモーダルが先）。 */
  const layers = [];
  // Esc を受けるのはいちばん上（最後に開いた）の窓・面だけ（版 3.110.0）。前は document の捕まえで先に登録された窓（共有の書式の窓）も同じ Esc を
  // 受け、読めない行の面・確かめの窓と一緒に閉じた（開いた順の逆に 1 段ずつ戻らない）
  // 外側の押下も同じ（下の窓は、上の面・確かめの窓の中の押下を「外側」と見て閉じていた）。要素が頁から外れた物は数えない（閉じ損ねた物が残っても止まらない）
  const escStack = [];
  const escTop = (me) => escStack.filter((x) => !x.el || x.el.isConnected).pop() === me;
  const escOff = (me) => { const i = escStack.indexOf(me); if (i >= 0) escStack.splice(i, 1); };
  const isShown = (el) => !el.hidden && !el.classList.contains("hidden");
  document.addEventListener("keydown", (e) => {
    if (e.key !== "Escape" || e.defaultPrevented) return;
    const top = layers.filter((l) => isShown(l.el)).pop();
    if (top) { e.preventDefault(); top.close(); }
  });

  /* 書き出したファイルの置き場所の知らせ（右下・閉じるまで残る）。どこから書き出しても（表示列・並び・表示の設定・計算の CSV）同じ所に出る。
     デスクトップ版は窓（desktop/src/main.rs の on_download）が保存し終えたとき tpa:saved {path, ok} を送るので、置いた場所の全文と
     「フォルダを開く」「パスをコピー」を出す。届かないとき（ブラウザで開いたとき）は、ブラウザのダウンロード先に置いたと言う。 */
  const saved = (() => {
    let el = null, fallback = 0;
    const close = () => { if (el) { el.remove(); el = null; } };
    const show = (ok, title, body, path) => {
      close();
      el = document.createElement("div");
      el.className = `tpa-saved${ok ? "" : " is-ng"}`;
      el.setAttribute("role", "status");
      el.innerHTML = `<button type="button" class="tpa-saved-x" aria-label="閉じる" title="閉じる">×</button>
        <b class="tpa-saved-t">${TPA.esc(title)}</b>${body}
        ${path ? `<div class="tpa-saved-acts"><button type="button" class="is-main" data-act="reveal">フォルダを開く</button><button type="button" data-act="copy">パスをコピー</button></div>` : ""}
        <small class="tpa-saved-msg" aria-live="polite"></small>`;
      document.body.appendChild(el);
      const box = el, msg = (t) => { box.querySelector(".tpa-saved-msg").textContent = t; };
      box.querySelector(".tpa-saved-x").onclick = close;
      box.querySelectorAll("[data-act]").forEach((b) => b.onclick = async () => {
        if (b.dataset.act === "copy") {
          try { await navigator.clipboard.writeText(path); msg("パスをコピーしました。"); } catch (_) { msg("コピーできませんでした。パスを選んで写してください。"); }
          return;
        }
        try {
          const r = await fetch("/__desktop/reveal", TPA.json("POST", { path }));
          if (!r.ok) msg(((await r.json().catch(() => ({}))).error) || "フォルダを開けませんでした。");
        } catch (_) { msg("フォルダを開けませんでした。"); }
      });
    };
    window.addEventListener("tpa:saved", (e) => {
      clearTimeout(fallback);
      const { path, ok } = e.detail || {};
      if (!ok || !path) { show(false, "✕ 書き出せませんでした", '<span class="tpa-saved-p">保存先に書き込めなかったか、途中で止まりました。もう一度書き出してください。</span>', ""); return; }
      const name = String(path).split(/[\\/]/).pop();
      show(true, `✓ 書き出しました「${name}」`, `<span class="tpa-saved-l">置いた場所</span><code class="tpa-saved-p">${TPA.esc(path)}</code>`, path);
    });
    return {
      /** 書き出しを始めた（name: ファイルの名前）。デスクトップ版の知らせが来なければ、ブラウザのダウンロード先と言う */
      expect(name) {
        clearTimeout(fallback);
        fallback = setTimeout(() => show(true, `✓ 書き出しました「${name}」`,
          '<span class="tpa-saved-p">ブラウザのダウンロード先（ふつうは「ダウンロード」フォルダ）に置きました。ブラウザのダウンロードの一覧（Ctrl＋J）からも開けます。</span>', ""), 2500);
      },
    };
  })();

  /* 条件の比べ方（一覧の条件・ダッシュボードのパネルの条件で同じ。サーバーは 前の版の lot_list の ALLOWED_OPS）。
     版 3.54.0（決め方: ui-proposals/2026-10-wildcard の B）: 字・数・空欄・日付の段に分け、言葉を「〜で始まる／〜で始まらない」の型にそろえる
     （設備グループのルール・変換表と同じ言葉）。字の比べ方の値には Excel と同じ * ?（全角も）・~ が使える（wild の部品） */
  const FILTER_OPS = [
    ["contains", "を含む", "字"], ["not_contains", "を含まない", "字"], ["eq", "と同じ", "字"], ["neq", "と違う", "字"],
    ["starts", "で始まる", "字"], ["not_starts", "で始まらない", "字"], ["ends", "で終わる", "字"], ["not_ends", "で終わらない", "字"],
    ["gt", "より大きい（>）", "数"], ["gte", "以上（≧）", "数"], ["lt", "より小さい（<）", "数"], ["lte", "以下（≦）", "数"],
    ["empty", "が空欄", "空欄"], ["not_empty", "が空欄でない", "空欄"],
    // 日付と読める列だけ: 今日から数えて N 日（週・か月・年）以内（サーバーが ToDate(列) >= 今日−N で絞る）
    ["within_days", "日以内（今日から）", "日付"], ["within_weeks", "週間以内（今日から）", "日付"], ["within_months", "か月以内（今日から）", "日付"], ["within_years", "年以内（今日から）", "日付"],
  ];
  const OP_GROUPS = { 字: "字で比べる（* ? が使えます）", 数: "数で比べる", 空欄: "空かどうか", 日付: "日付（今日から）" };
  const OP_SIGN = { gt: ">", gte: ">=", lt: "<", lte: "<=" };
  const TEXT_OPS = new Set(FILTER_OPS.filter((x) => x[2] === "字").map((x) => x[0]));
  const REL_UNIT = { within_days: "日", within_weeks: "週間", within_months: "か月", within_years: "年" };
  const opLabel = (op) => (FILTER_OPS.find((x) => x[0] === op) || [op, op])[1];
  const opShort = (op) => OP_SIGN[op] || opLabel(op);
  const noValueOp = (op) => op === "empty" || op === "not_empty";
  /** 比べ方の選びの中身（段ごとの optgroup）。ops: [[鍵, 名前, 段?]]（段の無い物は段の外）、cur: 選んでいる鍵 */
  const opOptions = (ops, cur) => {
    const opt = ([k, n]) => `<option value="${k}"${k === cur ? " selected" : ""}>${n}</option>`;
    const groups = [...new Set(ops.map((x) => x[2] || ""))];
    return groups.map((g) => (g ? `<optgroup label="${OP_GROUPS[g] || g}">${ops.filter((x) => x[2] === g).map(opt).join("")}</optgroup>` : ops.filter((x) => !x[2]).map(opt).join(""))).join("");
  };
  const relText = (f) => `${f.value}${REL_UNIT[f.op]}以内` + (String(f.value) === "0" && f.op === "within_days" ? "（今日）" : "");
  /** 値を選ぶ条件（op "in"。値の並びの JSON）の短い字: 「CR1・CR2 ほか 3」（版 3.45.0。列の値のチェックで絞る） */
  const inText = (f) => { let v = []; if (f.op === "tuple_in") v = f.names || []; else try { v = JSON.parse(f.value || "[]"); } catch (_) { /* 読めない並び */ } v = Array.isArray(v) ? v.map((x) => (x === "" ? "（空欄）" : String(x))) : [];
    return v.length ? v.slice(0, 2).join("・") + (v.length > 2 ? ` ほか ${v.length - 2}` : "") : "（どれも選んでいません）"; };
  /** 条件の短い字（「列 中身」の形。中身は 字:「CR」で始まらない・一致: = 汚れ（値を選ぶ条件と同じ記号）・数: >= 3000・空欄: が空欄） */
  const condLabel = (f) => (f.op === "in" || f.op === "tuple_in" ? `${f.column} = ${inText(f)}` : f.op in REL_UNIT ? `${f.column} ${relText(f)}`
    : noValueOp(f.op) ? `${f.column} ${opLabel(f.op)}` : f.op === "eq" || f.op === "neq" ? `${f.column} ${f.op === "eq" ? "=" : "≠"} ${f.value}`
    : TEXT_OPS.has(f.op) ? `${f.column} 「${f.value}」${opLabel(f.op)}` : `${f.column} ${opShort(f.op)} ${f.value}`);

  /* 値の * ?（Excel と同じ。版 3.54.0。サーバーの lot_list.like_pattern と同じ読み方）: * は何文字でも・? は 1 字（全角の ＊ ？ も）・
     ~ の後ろの * ? ~ はその字そのもの。parse → [{t: "lit", s} | {t: "any"} | {t: "one"}] */
  const WILD = { "*": "any", "＊": "any", "?": "one", "？": "one" };
  function wildParse(v) {
    const out = [], s = String(v ?? "");
    for (let i = 0; i < s.length; i++) {
      let ch = s[i], t = WILD[ch] || "lit";
      if (ch === "~" && i + 1 < s.length && (WILD[s[i + 1]] || s[i + 1] === "~")) { ch = s[++i]; t = "lit"; }
      if (t === "lit" && out.length && out[out.length - 1].t === "lit") out[out.length - 1].s += ch;
      else out.push(t === "lit" ? { t, s: ch } : { t });
    }
    return out;
  }
  const wild = {
    has: (v) => wildParse(v).some((x) => x.t !== "lit"),
    /** 字 text が、比べ方 op・値 v に当たるか（英字の大小は区別しない＝サーバーの LIKE と同じ。空欄は否定の比べ方だけに当たる） */
    test(op, v, text) {
      const parts = wildParse(op === "eq" || op === "neq" ? String(v).trim() : v);
      const body = parts.map((x) => (x.t === "any" ? ".*" : x.t === "one" ? "." : x.s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"))).join("");
      const wrap = { contains: [".*", ".*"], not_contains: [".*", ".*"], starts: ["", ".*"], not_starts: ["", ".*"], ends: [".*", ""], not_ends: [".*", ""], eq: ["", ""], neq: ["", ""] }[op];
      if (!wrap) return true;
      const t = op === "eq" || op === "neq" ? String(text ?? "").trim() : String(text ?? "");
      const hit = new RegExp(`^${wrap[0]}${body}${wrap[1]}$`, "is").test(t);
      return op.startsWith("not_") || op === "neq" ? !hit : hit;
    },
    /** 値の読み方の 1 行（「C」＋1 字＋「1」で始まらない 値）。字の比べ方で値があるときだけ。HTML（値は esc 済み） */
    read(op, v) {
      if (!TEXT_OPS.has(op) || String(v ?? "").trim() === "") return "";
      const parts = wildParse(op === "eq" || op === "neq" ? String(v).trim() : v);
      const words = parts.map((x) => (x.t === "any" ? "何文字でも" : x.t === "one" ? "1 字" : `<b>「${TPA.esc(x.s)}」</b>`));
      return `${words.join("＋")} ${opLabel(op)}値`;
    },
    LEGEND: "<code>*</code> 何文字でも　<code>?</code> 1 字　<code>~*</code> * そのもの",
  };

  /* 置き場の言葉（版 3.49.0。利用者の要望 2026-10-21 の 4 回目の 1: 「共通」と「共通デフォルト」の違いが分からなかった）。
     ダッシュボード・セット・集計表の組み方で同じ言葉と形にする（2026-10-dashsave の 2 回目で決めた G: 人の印と「見える」「直せる」）。
     マスタの値（ID・共通・共通デフォルト）は変えない。★（最初に開く物・当てる物）は ORDER の順に先にある物が勝つ */
  const SCOPES = {
    me: { name: "自分だけ", see: "この ID にだけ", edit: "自分で", icon: "M8 7a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM2 15c0-3 3-5 6-5s6 2 6 5" },
    all: { name: "全員（共有）", see: "全員", edit: "マスタを書ける人", icon: "M5 7a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM11 7a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM.5 14c0-2.5 2-4 4.5-4s4.5 1.5 4.5 4M6.5 14c0-2.5 2-4 4.5-4s4.5 1.5 4.5 4" },
    default: { name: "全員の既定", see: "全員", edit: "開発者だけ", icon: "M3 7h10v8H3zM5 7V5a3 3 0 0 1 6 0v2" },
  };
  const scope = {
    SCOPES, ORDER: ["me", "all", "default"],
    NAME: Object.fromEntries(Object.entries(SCOPES).map(([k, v]) => [k, v.name])),
    RULE: "自分だけ → 全員（共有）→ 全員の既定 の順に、先にある★が勝ちます",
    icon: (k) => `<svg class="tpa-sci" viewBox="0 0 16 16" aria-hidden="true"><path d="${SCOPES[k].icon}"/></svg>`,
    /** 見出し（印・名前・見える・直せる。CSS は common の .tpa-sch） */
    head: (k, extra = "") => `<span class="tpa-sch"><b>${scope.icon(k)}${SCOPES[k].name}${extra}</b><small><i>見える</i>${SCOPES[k].see}　<i>直せる</i>${SCOPES[k].edit}</small></span>`,
    who: (k) => `見える: ${SCOPES[k].see}・直せる: ${SCOPES[k].edit}`,
  };

  /* 方眼の決まり（版 3.55.0。ダッシュボードのパネルとカードの設計〈card-form.js〉で同じ）。r = {x, y, w, h}（升） */
  const grid = {
    /** 角（nw・ne・sw・se）を dx・dy 升引いた大きさ（向かいの角は動かない。1 升より小さく・方眼の外へはしない） */
    sized(r0, dir, dx, dy, cols, rows) {
      const r = { x: r0.x, y: r0.y, w: r0.w, h: r0.h };
      if (dir.includes("e")) r.w = Math.max(1, Math.min(cols - r0.x, r0.w + dx));
      if (dir.includes("w")) { const x = Math.max(0, Math.min(r0.x + r0.w - 1, r0.x + dx)); r.w = r0.x + r0.w - x; r.x = x; }
      if (dir.includes("s")) r.h = Math.max(1, Math.min(rows - r0.y, r0.h + dy));
      if (dir.includes("n")) { const y = Math.max(0, Math.min(r0.y + r0.h - 1, r0.y + dy)); r.h = r0.y + r0.h - y; r.y = y; }
      return r;
    },
    overlaps: (a, b) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h,
    /** r が方眼の中にあり、ほか（others の id が self 以外）と重ならないか */
    fits: (r, others, self, cols) => r.x >= 0 && r.y >= 0 && r.w >= 1 && r.h >= 1 && r.x + r.w <= cols && !others.some((o) => o.id !== self && grid.overlaps(r, o)),
  };

  // 読めない行の知らせ（版 3.107.0）: 札の覚え・何の行かの言葉・マスタ管理のタブ・消す道（言葉は 1 か所）
  const SKIPS = new Map();
  let SKIP_SEQ = 0;
  const SKIP_WHAT = { pivot_presets: "組み方", pivot_quick: "すぐに見るの選び", display_formats: "共有の書式", equipment_master: "設備マスタ",
    roll_master: "ロールマスタ", shift_patterns: "勤務体系", equipment_groups: "設備グループ", conversions: "変換表", dashboard_settings: "前の版の条件",
    access_permissions: "アクセス権限", tab_access: "タブの権限", path_settings: "参照先",
    // 版 3.108.0 からデータ元・作業実績の登録・変換表の標準も行を隔てる（言葉はマスタ管理のタブの名前と同じ）
    data_sources: "データ元", work_log_files: "実績の設備", conversion_defaults: "変換表の標準" };
  const SKIP_TAB = { equipment_master: "equipment", roll_master: "rolls", shift_patterns: "shifts", equipment_groups: "egroups", conversions: "conv",
    access_permissions: "access", data_sources: "sources", work_log_files: "worklog", conversion_defaults: "conv" };
  // 何行目かで消せるマスタ（版 3.108.0。id で引けない行〈id が字〉・表でない行も消す道 /api/masters/rows/…。サーバーの master_repository.ROW_DELETE と同じ）
  const SKIP_ROWS = new Set(["equipment_master", "roll_master", "shift_patterns", "equipment_groups", "conversions", "display_formats", "path_settings",
    "data_sources", "work_log_files", "conversion_defaults"]);
  // 読みでは隔てず使うマスタ（版 3.108.0。サーバーの row_check の FILTERED に無く STATUS で知らせる物）。面の言葉を分ける（版 3.109.0）
  const READ_KEEP = new Set(["data_sources", "work_log_files"]);
  // 表でない行（一覧から飛ばす行）か（版 3.113.0）
  const isBadRow = (s) => s && s.why === "表でない行";
  // 面の行の並び（版 3.113.0）: この画面の行のうち一覧から飛ばした行（読みで使うマスタでは表でない行だけ）→ 使っている行 → ほかの画面の行
  const skipOrder = (it, sk) => {
    const used = READ_KEEP.has(it.file), mine = sk.filter(it.hit);
    return [...mine.filter((s) => !used || isBadRow(s)), ...mine.filter((s) => used && !isBadRow(s)), ...sk.filter((s) => !it.hit(s))];
  };
  const SKIP_DEL = { equipment_master: "/api/masters/equipment", roll_master: "/api/masters/rolls", shift_patterns: "/api/masters/shifts",
    equipment_groups: "/api/masters/equipgroups", conversions: "/api/masters/conversions", display_formats: "/api/masters/formats",
    pivot_presets: "/api/pivot-presets" };
  document.addEventListener("click", (e) => { const b = e.target.closest && e.target.closest(".tpa-skip[data-skip]"); if (b) { e.preventDefault(); e.stopPropagation(); TPA.openSkip(b); } }, true);
  // 置き場の状態（版 3.110.0。サーバーの GET /api/masters/status: mode・reachable・masters[名前].source）。読めない行を直す所の言葉を
  // 手元のみ・共有・共有に届かないで言い分ける（前は置き場によらず「共有のフォルダの …json」で、手元のみの PC の帯と食い違った）
  let PLACE = null, placeAt = 0, placeAsk = null;
  const PLACE_FRESH_MS = 15000;
  const placeLoad = () => {
    if (placeAsk) return placeAsk;
    placeAsk = fetch("/api/masters/status", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null))
      .then((d) => { if (d && d.mode) { PLACE = d; placeAt = Date.now(); } return PLACE; }).catch(() => PLACE)
      .finally(() => { placeAsk = null; });
    return placeAsk;
  };
  // 面・確かめの窓を開く前に、置き場の状態を新しくしておく（古ければ尋ねる。待つのは 1.5 秒まで）
  const placeFresh = () => (PLACE && Date.now() - placeAt < PLACE_FRESH_MS ? Promise.resolve(PLACE)
    : Promise.race([placeLoad(), new Promise((r) => setTimeout(() => r(PLACE), 1500))]));
  // 焦点を戻す札（版 3.110.0）: 帯・道具の行は描き直しで札の要素が替わるので、要素ではなくマスタの名前（と置き場の要素）で探し直す
  let skipOrigin = null;
  const skipBadge = (o) => {
    if (!o) return null;
    const all = [...document.querySelectorAll(".tpa-skip[data-skip]")].filter((b) => b.offsetParent && SKIPS.get(b.dataset.skip)?.file === o.file);
    return all.find((b) => o.home && b.closest(`#${CSS.escape(o.home)}`)) || all[0] || null;
  };
  const toBadge = () => { const b = skipBadge(skipOrigin); if (b) b.focus({ preventScroll: true }); return b; };
  // 札に焦点があるまま描き直されたら（帯の見張り・一覧の読み直し）、同じマスタの新しい札へ焦点を当て直す（焦点が body に落ちない）
  new MutationObserver(() => {
    if (!skipOrigin || !skipOrigin.focused || document.activeElement !== document.body) return;
    if (skipOrigin.focused.isConnected) { skipOrigin.focused = null; return; }   // 人が外した焦点は戻さない
    const b = toBadge(); skipOrigin.focused = b || null;
  }).observe(document.documentElement, { childList: true, subtree: true });
  document.addEventListener("focusin", (e) => {
    if (!skipOrigin) return;
    skipOrigin.focused = e.target.closest && e.target.closest(".tpa-skip[data-skip]") ? e.target : null;
  });
  /* 委譲の表（版 3.146.0。採点「画面の JS の長い関数」（program/docs/SCORING_RECORDS.md の行）の案 B）: 押された・替わった要素から、表の上から順に最初に当たった行の受け手を呼ぶ
     （長い if の鎖の代わり。受け手は行ごとの短い関数）。条件は字のデータで書く（program/tools/delegate-check.mjs が画面なしで読み、
     前の鎖と同じ受け手を選ぶか・届かない行が無いかを見る。そのため、この部品は外の名を使わない）:
       has(札) … data-* の札がある（dataset[札] != null。hasAttribute と同じ）・val(札) … 札が空でない・is(選び方) … matches に当たる・
       when(関数) … 関数が真・any(条件, …) … どれかに当たる。
     table([[条件, 受け手(要素, 知らせ)], …]) → { rows, pick(要素) → 当たった行か null, run(要素, 知らせ) → 呼んだか } */
  const delegate = (() => {
    const has = (k) => ({ has: k }), val = (k) => ({ val: k }), is = (sel) => ({ is: sel }), when = (fn) => ({ when: fn }), any = (...cs) => ({ any: cs });
    const hit = (c, el) => (c.any ? c.any.some((x) => hit(x, el)) : c.has != null ? el.dataset[c.has] != null : c.val != null ? !!el.dataset[c.val]
      : c.is != null ? el.matches(c.is) : !!c.when(el));
    const table = (rows) => {
      const pick = (el) => rows.find(([c]) => hit(c, el)) || null;
      return { rows, pick, run: (el, ...args) => { const r = pick(el); if (r) r[1](el, ...args); return !!r; } };
    };
    return { has, val, is, when, any, hit, table };
  })();
  window.TPA = {
    scope, grid, delegate,
    FILTER_OPS, REL_UNIT, opLabel, opShort, noValueOp, relText, condLabel, inText, opOptions, wild, TEXT_OPS,
    /** HTML に差し込む文字を無害にする（& < > " ' ）。 */
    esc: (s) => String(s == null ? "" : s).replace(/[&<>"']/g, (c) => ESC[c]),
    /** 一覧の答えの読めない行・読めないファイルの知らせ（版 3.107.0。サーバーの skipped・unreadable）→ 知らせの札の HTML（無ければ ""）。
        札の形はダッシュボードのパネルの知らせ（.db-warnb）をそのまま使う。file はマスタのファイルの名前（dashboards など）。
        作った後の採点の直し（画面の 1〜4）: 札は押せる（焦点が当たる）ボタンで、押すと理由の面（TPA.menu の形）が開く。
        数は今の面の元に当たる行だけ（here: 元の字・その並び・判定の関数。無ければ全部）、ほかは面の「ほかの画面の行」で言う。
        何の行かは SKIP_WHAT の 1 か所の言葉で言う。消す・直す所への道筋は面の中（マスタを直せる人には消す・マスタ管理へ、ほかの人には管理者に知らせる） */
    skipNote(d, file, opts = {}) {
      const sk = (d && d.skipped) || [], un = d && d.unreadable;
      const here = opts.here, hit = (s) => (here == null ? true : typeof here === "function" ? here(s.source || "")
        : Array.isArray(here) ? here.includes(s.source || "") : (s.source || "") === here);
      const mine = sk.filter(hit);
      if (!mine.length && !un) return "";
      const kinds = [...new Set(mine.map((s) => TPA.skipWhat(file, s.source)))];
      const what = kinds.join("・") || TPA.skipWhat(file, "");
      const id = `s${++SKIP_SEQ}`;
      SKIPS.set(id, { d: { skipped: sk, unreadable: un }, file, hit, what, reload: opts.reload || null });
      if (!PLACE) placeLoad();   // 面・確かめの窓の言葉（置き場）を前もって尋ねておく
      // 札は短く（何の行かは 1 語。詳しい言葉は面の頭。2 回目の採点の弱い所 5: 長い札が主の「標準 ▾」より目を引いた）
      const word = kinds.length === 1 ? kinds[0] : TPA.skipWhat(file, "", true);
      const label = opts.label || (un ? `⚠ ${TPA.skipWhat(file, "", true)}のファイルが読めません` : `⚠ ${word}の読めない行 ${mine.length}`);
      const tip = un ? un : `${file}.json の ${mine.map((s) => `${s.row} 行目（${s.why}）`).slice(0, 3).join("・")}${mine.length > 3 ? " ほか" : ""}が読めません。押すと理由と直し方`;
      return `<button type="button" class="${opts.cls || "db-warnb"} tpa-skip" data-skip="${id}" aria-haspopup="menu" title="${TPA.esc(tip)}">${TPA.esc(label)}</button>`;
    },
    /** 直すファイルの置き場の言葉（版 3.110.0。サーバーの置き場の状態から。帯の「この PC のアプリの data/ に保存します」と同じ言葉）。
        手元のみ（共有しないマスタも）→「この PC のアプリの data/ の X.json」・共有 →「共有のフォルダの X.json」・共有に届かない →
        「共有のフォルダ（いまは届きません）の X.json」。状態がまだ分からなければ「マスタの置き場の X.json」 */
    skipWhere(file) {
      const p = PLACE, m = p && p.masters && p.masters[file];
      if (!p) return `マスタの置き場の ${file}.json`;
      if (p.mode !== "shared" || (m && m.source === "local")) return `この PC のアプリの data/ の ${file}.json`;
      if (p.reachable === false) return `共有のフォルダ（いまは届きません）の ${file}.json`;
      return `共有のフォルダの ${file}.json`;
    },
    /** 置き場の状態を渡す（マスタ管理は自分で尋ねた /api/masters/status を渡す。同じ答えを 2 回尋ねない） */
    setPlace(p) { if (p && p.mode) { PLACE = p; placeAt = Date.now(); } },
    /** 消した後の一言を消す（版 3.110.0。マスタ管理のタブを替えた・閉じたとき。ほかのタブの上に残さない） */
    toastClear() { document.querySelector(".tpa-toast")?.remove(); },
    /** 何の行か（知らせの言葉の 1 か所。file はマスタ、source は行の元） */
    skipWhat(file, source = "", short = false) {
      if (file === "dashboards") {
        if (short) return "ダッシュボード";
        return source.startsWith("card:") ? "カードの設計" : source === "dashset" ? "ダッシュボードのセット" : source === "dashoff" ? "外した組み込み" : "保存したダッシュボード";
      }
      return SKIP_WHAT[file] || file;
    },
    /** 札を押したときの理由の面（押した札の下に開く。外側・Esc で閉じる）。版 3.110.0: 開く前に置き場の状態を新しくし（言葉）、
        押した札をマスタの名前で覚える（Esc で面を閉じたら札へ焦点を戻す。札が描き直されていれば同じマスタの新しい札へ）。
        focusRow は面を開き直したときに焦点を置く行の番号（確かめの窓をやめた後。開いた順の逆に 1 段ずつ戻る） */
    async openSkip(btn, { focusRow = null, was = false } = {}) {
      const it = SKIPS.get(btn.dataset.skip); if (!it) return;
      skipOrigin = { file: it.file, home: btn.closest("[id]")?.id || "", focused: null };
      await placeFresh();
      if (!btn.isConnected) btn = skipBadge(skipOrigin) || btn;   // 待つ間に描き直された
      const me = TPA.me || {}, admin = ["access_permissions", "tab_access", "path_settings"].includes(it.file);
      const can = !me.revoked && (admin ? !!me.canEditAdminMaster : me.canEditFieldMaster !== false);
      const tab = SKIP_TAB[it.file];
      const sk = it.d.skipped || [], mine = sk.filter(it.hit), others = sk.filter((s) => !it.hit(s));
      const route = (s) => TPA.skipRoute(it.file, s.source || "", s.id, s);
      const row = (s) => {
        const del = can && route(s);
        const why = `${TPA.skipWhat(it.file, s.source || "")}・${s.why}`;
        // 消せる行の × は確かめの窓の「× 消す」と同じ赤（版 3.109.0。前は灰の小さな字で、確かめの赤とそろわなかった）
        return { icon: del ? "×" : "⚠", icoCls: del ? "is-del" : "", label: `${s.row} 行目 ${s.summary || ""}`.trim(), why: del ? `${why}。押すとこの行を消します（元に戻せません）` : why,
                 note: del ? `${why}。押すと消します` : "", disabled: !del, run: () => TPA.skipDelete(it, s, del) };
      };
      const items = [];
      if (it.d.unreadable) items.push({ group: "ファイル" }, { icon: "⚠", label: `${it.file}.json が読めません`, why: it.d.unreadable, disabled: true });
      // データ元・実績の設備の読めない行は、版 3.108.0 から一覧・読みでは隔てず使う（直す・並べ替え・探し直しだけを止める）。ほかのマスタは一覧で飛ばす。
      // 見出しは 1 段に短く、止めている事は面の下の小さな字で言う（版 3.109.0。前は「一覧では飛ばしています」と今の動きに合わなかった）
      const used = READ_KEEP.has(it.file);
      // 読みで使うマスタ（データ元・実績の設備）でも、表でない行は一覧から飛ばしている（版 3.113.0 の作った後の採点の割れ 8: 前は表でない行も
      // 「一覧・読みでは使っています」の下に出した）。並びは skipOrder の 1 か所（確かめの窓をやめた後の焦点の行の数え方と同じ）
      const order = skipOrder(it, sk);
      const skippedRows = order.filter((s) => it.hit(s) && (!used || isBadRow(s))), usedRows = order.filter((s) => it.hit(s) && used && !isBadRow(s));
      if (skippedRows.length) items.push({ group: "この画面の行（一覧では飛ばしています）" }, ...skippedRows.map(row));   // 何の行かは面の頭で言う
      if (usedRows.length) items.push({ group: "この画面の行（一覧・読みでは使っています）" }, ...usedRows.map(row));
      if (others.length) items.push({ group: "ほかの画面の行" }, ...order.filter((s) => !it.hit(s)).map(row));
      items.push({ sep: true });
      // マスタ管理の中か（中では「マスタ管理で見る」「マスタ管理で直せます」と言わない。版 3.108.0: 一般ユーザーの言葉も）
      const inMaster = !!document.querySelector("#masterOverlay") && !document.querySelector("#masterOverlay.hidden");
      const where = TPA.skipWhere(it.file);   // 置き場ごとの言葉（版 3.110.0）
      const rest = sk.some((s) => !route(s)) ? `ほかは${where} を直します` : `消さずに直すときは、${where} を直します`;
      if (!can) items.push({ icon: "ⓘ", label: "管理者（マスタを直せる人）に知らせてください", disabled: true,
        why: inMaster ? `${it.file}.json の何行目かを伝えると、管理者がこの画面で消すか、${where} を直します` : `${it.file}.json の何行目かを伝えると、マスタ管理か、${where} で直せます` });
      else if (tab && window.openMasterAt && !inMaster) items.push({ icon: "›", label: "マスタ管理で見る", run: () => window.openMasterAt(tab) });
      else if (tab) items.push({ icon: "ⓘ", lead: "×", label: " の行は押すと消せます", why: rest, disabled: true });   // マスタ管理の中では「見る」を出さない
      else items.push({ icon: "ⓘ", label: "消すか、ファイルを直してください", why: `× の行は押すと消せます。${rest}`, disabled: true });
      // 止める範囲の言葉（版 3.113.0 の作った後の採点 B3）: 表でない行があると、そのファイルの保存は全部止まる（どの行の直す・並べ替え・探し直し・
      // 登録を消すも。サーバーの _normalize_all・窓の master_rows::prepare）。表でない行が無ければ、その行に当たる書きだけ
      if (used && mine.length) items.push({ foot: mine.some(isBadRow) ? "表でない行がある間は、どの行の直す・並べ替え・探し直し・登録を消すも止めています（その行を消すか直すと戻ります）"
        : "この行に当たる直す・並べ替え・探し直しは、消すか直すまで止めています" });
      const r = btn.getBoundingClientRect();
      // 面は字を切らずに折り返し、知らせ・直し方は本文の色で出す（.tpa-skipmenu。2 回目の採点の減点 1〜3）
      TPA.menu({ x: r.left, y: r.bottom + 4, head: `${it.what}の読めない行（${it.file}.json）`, items, cls: "tpa-skipmenu",
        // Esc で閉じたら押した札へ（焦点が body に落ちて、次の Esc でマスタ管理まで閉じない）。外側を押したときは押した所のまま
        onClose: (byEsc) => { if (byEsc && (document.activeElement === document.body || !document.activeElement)) toBadge(); } });
      if (focusRow != null) {   // 確かめの窓をやめた後: 押した行に焦点（menu が 1 つ目の行へ置く焦点の後に）
        requestAnimationFrame(() => requestAnimationFrame(() => {
          const rowsOf = [...document.querySelectorAll(".tpa-skipmenu button[role=menuitem]")].filter((b) => !b.disabled && b.querySelector(".tm-ico.is-del"));
          const b = rowsOf[focusRow] || rowsOf[0];
          b?.focus({ preventScroll: true });
          // マウスで「やめる」を押したとき（版 3.111.0。共通の決め 1）: マウスの後は :focus-visible が出ないので、押した行に輪と札「やめた行」を付ける。
          // 4 秒か、別の行へ焦点が移るか、キーを押すと消す（焦点はその行のまま）
          if (b && was) {
            b.classList.add("was");
            const clear = () => { b.classList.remove("was"); clearTimeout(t); b.removeEventListener("blur", clear); document.removeEventListener("keydown", clear, true); };
            const t = setTimeout(clear, 4000);
            b.addEventListener("blur", clear);
            document.addEventListener("keydown", clear, true);
          }
        }));
      }
    },
    /** 読めない行を消す道（マスタ・元 → DELETE の道）。id で引ける行はそのマスタの道、引けない行（id が字・表でない行）は何行目かで消す道
        （版 3.108.0。s は知らせの行 {row, summary}。要約が違えば消さない）。どちらも無ければ null */
    skipRoute(file, source, id, s) {
      const base = file === "dashboards"
        ? (source.startsWith("card:") ? "/api/card-forms" : source === "dashset" ? "/api/dashboard-sets" : source === "dash" ? "/api/dashboards" : "")
        : SKIP_DEL[file] || "";
      if (id != null && base) return `${base}/${id}`;
      if (s && s.row && s.summary != null && s.key && SKIP_ROWS.has(file))
        return `/api/masters/rows/${file}/${s.row}?summary=${encodeURIComponent(s.summary)}&key=${encodeURIComponent(s.key)}`;
      return null;
    },
    /** 読めない行を消す（版 3.109.0。採点 2026-11-delegates-3109-ui（記録は版 3.119.0 で片付けた） で決めた C）: 画面の真ん中の確かめの窓で、何のマスタの何行目か・中身（要約）・
        理由を見せてから消し、消した後は一言（中身と残りの数。帯の札の数と同じ）を出す。前は小さな面で「ファイル名の n 行目を消しますか」だけを聞き、
        消した後は何も言わなかった */
    async skipDelete(it, s, url) {
      const what = TPA.skipWhat(it.file, s.source || "");
      await placeFresh();
      let how = "";
      TPA.toastClear();   // 前に消した一言を確かめの窓の後ろに残さない（版 3.113.0 の作った後の採点の弱い所 6）
      const sure = await TPA.confirmBox({ title: `${what}の読めない行を消しますか`,
        rows: [["ファイル", `${it.file}.json の ${s.row} 行目`], ["中身", s.summary || "（要約なし）"], ["理由", s.why || ""]],
        note: `消すと元に戻せません。消さずに直すときは、${TPA.skipWhere(it.file)} を直します。`, ok: "× 消す", cancel: "やめる",
        onClose: (h) => { how = h; }, restore: false });
      if (!sure) {
        // やめた（版 3.110.0。採点 2026-11-stage2-ui（記録は版 3.119.0 で片付けた） の D）: Esc・「やめる」は開いた順の逆に 1 段ずつ戻る＝読めない行の面を開き直し、押した行に焦点
        // （もう一度 Esc で面を閉じて札へ、3 度目でマスタ管理を閉じる）。後ろ（窓の外）を押したときは全部やめて札へ
        const badge = skipBadge(skipOrigin);
        if (badge && how !== "back") {
          const sk = it.d.skipped || [];   // 面の行の並び（skipOrder: 飛ばした行 → 使っている行 → ほかの画面の行）のうち、消せる行の中の何番目か
          const n = skipOrder(it, sk).filter((x) => TPA.skipRoute(it.file, x.source || "", x.id, x)).indexOf(s);
          TPA.openSkip(badge, { focusRow: n >= 0 ? n : 0, was: how === "cancel" });
        } else badge?.focus({ preventScroll: true });
        return;
      }
      const r = await fetch(url, { method: "DELETE" }); const d = await r.json().catch(() => ({}));
      if (!r.ok) { alert(d.error || `消せませんでした（${r.status}）`); return; }
      // 残りの数は帯の札と同じ数え方（今の面の元に当たる行）。ほかの画面の行を消しても札の数は変わらない（版 3.109.0 の作った後の採点の割れ 4）
      const left = Math.max(0, (it.d.skipped || []).filter(it.hit).length - (it.hit(s) ? 1 : 0));
      const msg = `✓ ${what}の ${s.row} 行目${s.summary ? `（${s.summary}）` : ""}を消しました。`;
      const rest = left ? `読めない行は残り ${left}` : "読めない行はもうありません";
      if (it.reload) await it.reload(); else { TPA.session.set("tpa.skipToast", [msg, rest]); location.reload(); return; }
      TPA.toast(msg, { rest });
    },
    /** 真ん中の確かめの窓（版 3.109.0）: 題・項目の表（[名前, 値]）・説明・［やめる］［ok］。焦点は「やめる」（いちばん安全な方）。
        Esc・後ろを押す・Tab で外へ出ない。→ Promise<bool>（ok を押したときだけ true） */
    confirmBox({ title, rows = [], note = "", ok = "OK", cancel = "やめる", onClose = null, restore = true }) {
      return new Promise((done) => {
        const id = `tpaConfirm${++SKIP_SEQ}`;
        const back = document.createElement("div");
        back.className = "tpa-confirm-back";
        back.innerHTML = `<div class="tpa-confirm" role="dialog" aria-modal="true" aria-labelledby="${id}"><h3 id="${id}">${TPA.esc(title)}</h3>`
          + (rows.length ? `<dl>${rows.map(([k, v]) => `<dt>${TPA.esc(k)}</dt><dd>${TPA.esc(v)}</dd>`).join("")}</dl>` : "")
          + (note ? `<p>${TPA.esc(note)}</p>` : "")
          + `<div class="tpa-confirm-btns"><button type="button" class="btn-ghost" data-act="no">${TPA.esc(cancel)}</button>`
          + `<button type="button" class="tpa-confirm-ok" data-act="ok">${TPA.esc(ok)}</button></div></div>`;
        const before = document.activeElement;
        // how（版 3.110.0）: "ok"・"cancel"（やめるの釦）・"esc"・"back"（後ろを押した）。restore が偽なら開く前の要素へ焦点を戻さない
        // （呼んだ側が戻し先を決める。面から開いた窓は、面の行が消えているので戻すと body に落ちた）
        const me = { el: back };
        escStack.push(me);
        const close = (yes, how) => {
          back.remove(); document.removeEventListener("keydown", key, true); escOff(me);
          if (restore && before?.isConnected) before.focus({ preventScroll: true });
          onClose?.(how); done(yes);
        };
        const key = (e) => {
          if (e.key === "Escape") { if (!escTop(me)) return; e.preventDefault(); e.stopImmediatePropagation(); close(false, "esc"); return; }
          if (e.key === "Tab") {   // 窓の中の 2 つの釦だけを回る
            const bs = [...back.querySelectorAll("button")], i = bs.indexOf(document.activeElement);
            e.preventDefault(); bs[(i + (e.shiftKey ? -1 : 1) + bs.length) % bs.length].focus();
          }
        };
        // 後ろの押下は click で閉じる（mousedown で閉じると、続く click を下の窓が「外側」と見て一緒に閉じた）
        back.addEventListener("mousedown", (e) => { if (e.target === back) e.preventDefault(); });
        back.addEventListener("click", (e) => { if (e.target === back) close(false, "back"); });
        back.addEventListener("click", (e) => { const b = e.target.closest("button[data-act]"); if (b) close(b.dataset.act === "ok", b.dataset.act === "ok" ? "ok" : "cancel"); });
        document.addEventListener("keydown", key, true);
        document.body.append(back);
        back.querySelector('[data-act="no"]').focus();
      });
    },
    /** 短い知らせ（版 3.109.0。消した後の一言など）: 数秒で消え、マウスが乗っている間は消さない（role=status で読み上げにも届く）。
        マスタ管理の中では表（か設定の面）の枠の中の下に出し、右の直す欄にまたがらない。ほかの画面では窓の下の真ん中。
        rest は後ろに添える短い字（残りの数など）で、途中で折らない（入らなければ丸ごと次の段へ） */
    toast(text, { rest = "", ms = 6000 } = {}) {
      document.querySelector(".tpa-toast")?.remove();
      const el = document.createElement("div");
      el.className = "tpa-toast"; el.setAttribute("role", "status");
      el.textContent = text;
      if (rest) el.insertAdjacentHTML("beforeend", ` <span class="tpa-toast-rest">${TPA.esc(rest)}</span>`);
      document.body.append(el);
      const inMaster = document.querySelector("#masterOverlay:not(.hidden)");
      // 枠は画面に見えている表（いちばん広く見えている物。版 3.113.0: データ元の欄の中の実績の設備の表のように、上の一覧の表が送り出されて
      // 見えていないときに、その表を枠にしなかった）
      const seen = (x) => { const r = x.getBoundingClientRect(); return Math.max(0, Math.min(r.bottom, innerHeight) - Math.max(r.top, 0)) * (r.width > 0 ? 1 : 0); };
      const frame = inMaster && [...inMaster.querySelectorAll(".master-table-wrap, #masterSettings")].filter((x) => x.offsetParent && seen(x) > 0)
        .sort((a, b) => (b.matches(".master-table-wrap") - a.matches(".master-table-wrap")) || seen(b) - seen(a))[0];
      if (frame) {
        const r = frame.getBoundingClientRect();
        // 枠が送る箱（データ元の欄の中の実績の設備の表など）の下へはみ出していれば、見えている下の縁に置く（版 3.113.0 の作った後の採点 B4:
        // 1280 で一言が表の枠と下の段〈保存・閉じる〉の境にまたがった）
        let bottom = r.bottom;
        for (let a = frame.parentElement; a && a !== inMaster; a = a.parentElement) {
          const oy = getComputedStyle(a).overflowY;
          if (oy === "auto" || oy === "scroll") { bottom = Math.min(bottom, a.getBoundingClientRect().bottom); break; }
        }
        // 欄の下に貼り付いた段（確かめる・保存）の上
        const acts = frame.closest(".sr-card")?.querySelector(".sr-acts");
        if (acts && acts.offsetParent) bottom = Math.min(bottom, acts.getBoundingClientRect().top);
        el.classList.add("in-frame");
        el.style.maxWidth = `${Math.max(200, r.width - 32)}px`;
        el.style.left = `${r.left + r.width / 2}px`;
        el.style.bottom = `${Math.max(8, innerHeight - bottom + 16)}px`;
      }
      let timer = null;
      const start = () => { clearTimeout(timer); timer = setTimeout(() => el.remove(), ms); };
      el.addEventListener("mouseenter", () => clearTimeout(timer));
      el.addEventListener("mouseleave", start);
      start();
      return el;
    },
    $: (s, r = document) => r.querySelector(s),
    $$: (s, r = document) => [...r.querySelectorAll(s)],
    local: store(() => window.localStorage, uiState.touched),
    /** 画面の設定の控えを今すぐ送る（待たずに。試験・終了の前） */
    saveUiState: () => uiState.flush(),
    session: store(() => window.sessionStorage),
    /** JSON を送る fetch の2つめの引数。例: fetch(url, TPA.json("POST", {names})) */
    json: (method, body) => ({ method, headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) }),
    pad2: (n) => String(n).padStart(2, "0"),
    /** 既定の数の設定が数でないときの札（版 3.106.0）: 欄の名前（サーバーの services/num_setting.LABELS）＋「が数でない」。見出し・「直すこと」で同じ言葉 */
    numWarnTag: (label) => `${label}が数でない`,
    /** 文字の幅（px）を測る（列の幅を中身に合わせるため）。font は CSS の font と同じ書き方。 */
    textWidth(text, font) {
      if (!measureCtx) measureCtx = document.createElement("canvas").getContext("2d");
      measureCtx.font = font;
      return measureCtx.measureText(String(text)).width;
    },
    /** 作ったファイルを保存させ、置いた場所を右下に知らせる。 */
    download(blob, name) {
      const a = document.createElement("a");
      a.href = URL.createObjectURL(blob);
      a.download = name;
      a.click();
      saved.expect(name);
      setTimeout(() => URL.revokeObjectURL(a.href), 0);
    },
    /** 設定を JSON のファイルに書き出す（形は WaveLog と同じ {kind, version, savedAt, items}）。読むのは pickJson。 */
    saveJson(kind, items, name) {
      const body = JSON.stringify({ kind, version: 1, savedAt: new Date().toISOString(), items }, null, 1);
      TPA.download(new Blob([body], { type: "application/json" }), name);
    },
    /** saveJson で書いた設定のファイルを選ばせて読む → items（1件以上）。選ばずに閉じたら null。
        別の種類（kind）・壊れたファイルは、何が違うかを言う Error で投げる（what: 「表示列」など、誤りの文に使う名前）。
        kind が null なら種類を問わない（表示列: WaveLog など、前から読めていたファイルを読めなくしない）。 */
    pickJson(kind, what) {
      return new Promise((resolve, reject) => {
        // 選ぶ間だけ頁に付ける（頁に付けない欄は、ブラウザによって選んだ後の change が届かない。版 3.43.0）
        const input = Object.assign(document.createElement("input"), { type: "file", accept: ".json,application/json", hidden: true });
        document.body.appendChild(input);
        input.addEventListener("cancel", () => { input.remove(); resolve(null); });
        input.addEventListener("change", async () => {
          input.remove();
          const file = input.files[0]; if (!file) { resolve(null); return; }
          try {
            let d;
            try { d = JSON.parse(await file.text()); } catch (_) { throw new Error(`「${file.name}」は設定のファイル（JSON）として読めません`); }
            if (!d || (kind && d.kind !== kind)) throw new Error(`「${file.name}」は${what}の設定ファイルではありません`);
            const items = Array.isArray(d.items) ? d.items.filter((x) => x && typeof x === "object") : [];
            if (!items.length) throw new Error(`「${file.name}」に${what}の設定が入っていません`);
            resolve(items);
          } catch (e) { reject(e); }
        });
        input.click();
      });
    },
    /** 値だけの深い写し（設定・下書きを元と切り離す）。 */
    clone: (v) => JSON.parse(JSON.stringify(v)),
    /* 日本語入力（IME）の変換中か。変換中の input・keydown（確定の Enter も）は、まだ打ち終わっていない字なので扱わない */
    composing: (e) => !!(e && (e.isComposing || e.keyCode === 229)),
    /** 打った字に応じて fn(el) を呼ぶ。変換中は呼ばず、確定したとき（compositionend）に呼ぶ。
        変換中に欄を描き直す・探しに行くと、未確定の字が強制確定されてしまう（ローマ字で打てない） */
    onText(el, fn) {
      el.addEventListener("input", (e) => { if (!TPA.composing(e)) fn(el, e); });
      el.addEventListener("compositionend", (e) => fn(el, e));
    },
    /** onText の、描き直す面の中の欄（selector に合う欄）に効く形。面ごと描き直す欄は、こちらで受ける
        （版 3.46.0。値で絞る面・変換表の当てる列・設備グループの設備を探す欄が、打つたびに面を作り直して変換を壊していた） */
    onTextIn(root, selector, fn) {
      const at = (e) => { const el = e.target.closest ? e.target.closest(selector) : null; return el && root.contains(el) ? el : null; };
      root.addEventListener("input", (e) => { const el = at(e); if (el && !TPA.composing(e)) fn(el, e); });
      root.addEventListener("compositionend", (e) => { const el = at(e); if (el) fn(el, e); });
    },
    /** 日本語の変換中なら、確定してから fn を呼ぶ（key ごとに最後の 1 つ）。裏で値を読み直した後の描き直しなどに使う
        （変換中に欄を作り直すと、未確定の字が確定されてしまう）。変換中でなければすぐ呼ぶ */
    afterIme(key, fn) {
      if (!imeNow) return fn();
      imeLater.set(key, fn);
    },

    /** 欄の大きさ（右下の角で広げた高さ・幅）をこの PC に覚え、欄を作り直しても当て直す（key ごと）。
        詳しい所を描き直す画面（表示列の「この列の作り方」など）では、打つたびに欄が作り直されて元の大きさへ戻っていた。
        初めの 1 回（当て直した大きさの知らせ）は覚えない。窓が閉じて 0 になったときも覚えない */
    keepSize(el, key, { width = false } = {}) {
      if (!el || typeof ResizeObserver === "undefined") return;
      const k = `tpa.ui.size.${key}.v1`, saved = TPA.local.get(k, null);
      if (saved && saved.h) el.style.height = saved.h + "px";
      if (width && saved && saved.w) el.style.width = saved.w + "px";
      let first = true;
      new ResizeObserver(() => {
        if (first) { first = false; return; }
        const r = el.getBoundingClientRect();
        if (r.height < 8 || !el.isConnected) return;
        TPA.local.set(k, { h: Math.round(r.height), ...(width ? { w: Math.round(r.width) } : {}) });
      }).observe(el);
    },

    /** 重なって開く窓を登録する。Esc（いちばん上の1枚）と、backdrop なら窓の外側（背景）を押したときに close()。 */
    layer(el, close, { backdrop = true } = {}) {
      const entry = { el, close };
      layers.push(entry);
      if (backdrop) el.addEventListener("click", (e) => { if (e.target === el) close(); });
      return () => { const i = layers.indexOf(entry); if (i >= 0) layers.splice(i, 1); };   // 窓を捨てるとき（いくつも開くカード）
    },

    /** 開いたメニューを、外側を押す・Esc で閉じる。onClose(byEsc) を1度だけ呼ぶ。戻り値は見張りを外す関数。
        開いた操作そのものの押下で閉じないよう、見張りは次の描画から。keep の中を押しても閉じない（開いたボタン）。
        event: 外側の押下を click で見るか mousedown で見るか（選択欄・つまみを触るメニューは mousedown）。 */
    dismissable(el, onClose, { keep = null, event = "click" } = {}) {
      let live = true;
      const me = { el };
      escStack.push(me);
      const outside = (e) => { if (escTop(me) && !el.contains(e.target) && !(keep && keep.contains(e.target))) done(false); };
      const key = (e) => { if (e.key === "Escape" && escTop(me)) { e.preventDefault(); e.stopPropagation(); done(true); } };
      const off = () => {
        live = false; cancelAnimationFrame(raf); escOff(me);
        document.removeEventListener(event, outside, true); document.removeEventListener("keydown", key, true);
      };
      const done = (byEsc) => { if (live) { off(); onClose(byEsc); } };
      const raf = requestAnimationFrame(() => {
        if (live) { document.addEventListener(event, outside, true); document.addEventListener("keydown", key, true); }
      });
      return off;
    },
    /** メニューを基準の要素の下に置く（左端か右端をそろえ、画面の左右からはみ出さない）。above ＝ 上に入るなら上を先に（パネルの下の段から開く面:
        大きさによらず同じ向きに開き、下のパネルに被さらない。版 3.174.0） */
    placeBelow(el, anchor, align = "left", { above = false } = {}) {
      TPA.keepPlaced(el, () => TPA.placeBelow(el, anchor, align, { above }));
      if (!anchor.isConnected) { TPA.placeAt(el, el.offsetLeft, el.offsetTop); return; }   // 基準の札が描き直されて無くなった: 今の所のまま、窓の中へ
      const r = anchor.getBoundingClientRect(), w = el.offsetWidth, h = el.offsetHeight;
      // 下に入らず上に入るなら、押した物の上に開く（窓の下の帯から開く面。版 3.56.0）
      const fitsUp = r.top - 6 - h >= 8, fitsDown = r.bottom + 6 + h <= innerHeight - 8;
      const up = above ? fitsUp || !fitsDown : !fitsDown && fitsUp;
      const top = Math.round(up ? r.top - 6 - h : r.bottom + 6);
      el.style.top = `${top}px`;
      // 中でスクロールする窓は、置いた位置から画面の下端までに収める（下が切れて届かない所を作らない）
      if (!up && /auto|scroll/.test(getComputedStyle(el).overflowY)) el.style.maxHeight = `${Math.max(160, innerHeight - top - 8)}px`;
      el.style.left = `${Math.round(Math.max(8, Math.min(align === "right" ? r.right - w : r.left, innerWidth - w - 8)))}px`;
    },
    /** 引いて並べ替える（版 3.28.0。作業実績の設備のタブ・マスタ管理の設備の一覧）。中身を描き直しても効くよう、root に 1 回だけ付ける。
        items(): 並べる要素の並び／keyOf(el): 要素の鍵／handle: つかめる所（CSS の選び方。省けば要素そのもの）／axis: "x"（横に並ぶ）か "y"（か、それを返す関数）
        onOrder(keys): 並びが変わったとき（鍵の並び）。5px より動かしたときだけ引いたとみなし、そのあとのクリックは食べる（タブが切り替わらない）。
        引いている間は、要素に is-dragging・差し込む所に縦か横の線（.tpa-sort-mark）。Esc で取りやめ */
    sortable(root, { items, keyOf, handle = null, axis: axisOpt = "x", enabled = () => true, onOrder }) {
      let drag = null, axis = "x";
      const mark = () => drag.mark || (drag.mark = document.body.appendChild(Object.assign(document.createElement("div"), { className: `tpa-sort-mark is-${axis}` })));
      const stop = () => { if (!drag) return; drag.el.classList.remove("is-dragging"); drag.mark?.remove(); document.body.classList.remove("tpa-sorting"); drag = null; };
      root.addEventListener("pointerdown", (e) => {
        if (e.button !== 0 || !enabled()) return;
        const grip = handle ? e.target.closest(handle) : null, el = items().find((x) => x.contains(e.target));
        if (!el || (handle && !grip) || e.target.closest("input,select,textarea,label")) return;
        axis = typeof axisOpt === "function" ? axisOpt() : axisOpt;   // 置き場で向きが変わる物（スライサーのカード）は引き始めに読む
        drag = { el, x: e.clientX, y: e.clientY, on: false, at: -1, id: e.pointerId };
      });
      addEventListener("pointermove", (e) => {
        if (!drag || e.pointerId !== drag.id) return;
        if (!drag.on) { if (Math.hypot(e.clientX - drag.x, e.clientY - drag.y) < 5) return; drag.on = true; drag.el.classList.add("is-dragging"); document.body.classList.add("tpa-sorting"); }
        e.preventDefault();
        const list = items(), pos = axis === "x" ? e.clientX : e.clientY;
        let at = list.findIndex((x) => { const r = x.getBoundingClientRect(); return pos < (axis === "x" ? r.left + r.width / 2 : r.top + r.height / 2); });
        if (at < 0) at = list.length;
        drag.at = at;
        const ref = list[Math.min(at, list.length - 1)].getBoundingClientRect(), end = at >= list.length, m = mark();
        if (axis === "x") Object.assign(m.style, { left: `${(end ? ref.right : ref.left) - 2}px`, top: `${ref.top}px`, height: `${ref.height}px`, width: "" });
        else Object.assign(m.style, { top: `${(end ? ref.bottom : ref.top) - 2}px`, left: `${ref.left}px`, width: `${ref.width}px`, height: "" });
      }, { passive: false });
      addEventListener("pointerup", (e) => {
        if (!drag || e.pointerId !== drag.id) return;
        const { on, el, at } = drag;
        stop();
        if (!on) return;
        // 引いた後のクリックは食べる。離した所が押した所と違うとクリックは起きないので、食べる見張りはこの入力の間だけ
        // （残すと次の本物のクリックを食べる。クリックは pointerup と同じ入力の中で続けて届くので、次の順番で外す）
        const eat = (c) => { c.stopPropagation(); c.preventDefault(); };
        addEventListener("click", eat, { capture: true, once: true });
        setTimeout(() => removeEventListener("click", eat, { capture: true }), 0);
        const keys = items().map(keyOf), from = keys.indexOf(keyOf(el));
        if (from < 0 || at < 0) return;
        const to = at > from ? at - 1 : at;
        if (to === from) return;
        keys.splice(to, 0, keys.splice(from, 1)[0]);
        onOrder(keys);
      });
      addEventListener("keydown", (e) => { if (drag && e.key === "Escape") { e.preventDefault(); stop(); } }, true);
      addEventListener("pointercancel", stop);
    },
    /** 並びの中の 1 つを前後へ動かした鍵の並び（キーで動かすとき）。動かせなければ null */
    moveKey(keys, key, step) {
      const i = keys.indexOf(key), j = i + step;
      if (i < 0 || j < 0 || j >= keys.length) return null;
      const out = keys.slice(); out.splice(j, 0, out.splice(i, 1)[0]);
      return out;
    },
    /** 右クリックのメニュー（版 3.44.0。表示列の窓・ダッシュボードで同じ形）。押した位置に出し、外側・Esc で閉じる。
        items: [{ label, run, key?（右に添えるキーの字）, icon?（左の 1 字）, danger?, disabled?, why?（押せない理由・説明）, note?（押せる項目の下に添える説明。版 3.107.0）, on?（いま効いている印 ✓）,
                  icoCls?（左の字の組。is-del は消す印の赤）, lead?（名前の頭の字。tm-lead の組で赤。版 3.109.0）} |
                { group: "見出し" }（まとまりの見出し。前に線） | { sep: true }（線） | { foot: "説明" | ["1 行目", "2 行目"] }（面の下の小さな字。版 3.109.0。並びは行ごとに折らない。版 3.130.0）]
        head: いちばん上の太字（何に対するメニューか）。矢印・Home・End で移り、Enter で押す。戻り値: 閉じる関数 */
    menu({ x, y, head = "", items, onClose = null, cls = "" }) {
      document.querySelector(".tpa-menu")?._close?.();
      const m = document.createElement("div");
      m.className = `tpa-menu${cls ? ` ${cls}` : ""}`; m.setAttribute("role", "menu");
      const acts = [];
      m.innerHTML = (head ? `<p class="tm-head">${TPA.esc(head)}</p>` : "") + items.filter(Boolean).map((it) => {
        if (it.sep) return '<hr class="tm-sep">';
        if (it.group) return `<p class="tm-group">${TPA.esc(it.group)}</p>`;
        // 面の下の小さな説明（押せない。版 3.109.0）。並び（版 3.130.0）は 1 つずつ折らない行（語の途中で折れない）
        if (it.foot) return `<p class="tm-foot">${Array.isArray(it.foot) ? it.foot.map((t) => `<span class="tm-fl">${TPA.esc(t)}</span>`).join("") : TPA.esc(it.foot)}</p>`;
        acts.push(it);
        return `<button type="button" role="menuitem" data-i="${acts.length - 1}" class="${it.danger ? "is-danger" : ""}${it.on ? " is-on" : ""}"${it.disabled ? " disabled" : ""}${it.why ? ` title="${TPA.esc(it.why)}"` : ""}>`
          + `<i class="tm-ico${it.icoCls ? ` ${it.icoCls}` : ""}" aria-hidden="true">${it.on ? "✓" : TPA.esc(it.icon || "")}</i><span>${it.lead ? `<b class="tm-lead">${TPA.esc(it.lead)}</b>` : ""}${TPA.esc(it.label)}${(it.disabled && it.why) || it.note ? `<small class="tm-why">${TPA.esc(it.disabled && it.why ? it.why : it.note)}</small>` : ""}</span>${it.key ? `<kbd>${TPA.esc(it.key)}</kbd>` : ""}</button>`;
      }).join("");
      document.body.append(m);
      // 下に入らなければ、押した所の上に開く（押した行をメニューで覆わない）。上にも入らなければ画面に収める
      TPA.placeAt(m, x, y + m.offsetHeight > innerHeight - 8 && y - m.offsetHeight >= 8 ? y - m.offsetHeight : y);
      let off = null;
      const close = (byEsc) => { if (!m.isConnected) return; off?.(); m.remove(); onClose?.(byEsc === true); };
      m._close = close;
      off = TPA.dismissable(m, close, { event: "mousedown" });
      m.addEventListener("contextmenu", (e) => e.preventDefault());
      m.addEventListener("click", (e) => {
        const b = e.target.closest("button[data-i]"); if (!b || b.disabled) return;
        close(); acts[+b.dataset.i].run();
      });
      m.addEventListener("keydown", (e) => {
        const bs = [...m.querySelectorAll("button:not(:disabled)")], i = bs.indexOf(document.activeElement);
        const go = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: bs.length - 1 }[e.key];
        if (go == null) return;
        e.preventDefault(); bs[(go + bs.length) % bs.length]?.focus();
      });
      requestAnimationFrame(() => m.querySelector("button:not(:disabled)")?.focus({ preventScroll: true }));
      return close;
    },
    /** 開いている面を、窓の大きさが変わったら置き直す（版 3.194.0。開いたまま窓を縮めると、下の「OK」や右の端が窓の外へ出て届かなかった）。
        面 1 つに置き方 1 つ（後に渡した方）。閉じた面・隠した面の分は、次に窓の大きさが変わったときに忘れる */
    keepPlaced: (() => {
      const live = new Map(); let raf = 0;
      const again = () => { raf = 0; [...live].forEach(([el, put]) => (el.isConnected && !el.hidden ? put() : live.delete(el))); };
      return (el, put) => {
        if (!live.size) addEventListener("resize", () => { if (!raf) raf = requestAnimationFrame(again); });
        live.set(el, put);
      };
    })(),
    /** 中に送る並びを持つ面（値で絞る・パネルを絞る）を、窓の中へ高さごと収める（版 3.194.0）。anchor の下か x・y に置き、
        下の空きに中身が入らず、縮めた形も keep より低くなるなら、上へずらす（floor まで）。縮むのは面の中の並び（CSS の側で決める）で、
        決めるボタンはいつも見える。前は面ごとに決まりを書いていて、条件を足すとボタンが面の外へはみ出した */
    placeFit(el, { anchor = null, align = "left", x = 100, y = 100, floor = 8, keep = Infinity }) {
      el.style.maxHeight = ""; el.style.top = "";
      const at = anchor && anchor.isConnected;
      if (at) TPA.placeBelow(el, anchor, align); else TPA.placeAt(el, x, y);
      TPA.keepPlaced(el, () => TPA.placeFit(el, { anchor, align, x, y, floor, keep }));
      const top = el.getBoundingClientRect().top, room = innerHeight - top - 8;
      el.style.maxHeight = "";                                                            // placeBelow が下の空きに切り詰めた分を戻して、要る高さを測る
      const need = Math.min(el.offsetHeight + el.scrollHeight - el.clientHeight, innerHeight - floor - 8);
      const t = need <= room ? top : room >= Math.min(need, keep) ? top : Math.max(floor, innerHeight - need - 8);
      el.style.top = `${t}px`; el.style.maxHeight = `${Math.min(need, innerHeight - t - 8)}px`;
    },
    /** メニューを押した位置に置く（画面からはみ出さない）。 */
    placeAt(el, x, y) {
      el.style.left = `${Math.round(Math.max(8, Math.min(x, innerWidth - el.offsetWidth - 8)))}px`;
      el.style.top = `${Math.round(Math.max(8, Math.min(y, innerHeight - el.offsetHeight - 8)))}px`;
    },

    /** 動かせる・大きさを変えられる窓（表示列・読み替えルール・カード）。位置と大きさを key でこの PC に覚え、
        [data-drag] の見出しを掴んで動かせる（見出しが画面に残る範囲）。w・h・top は覚えが無いときの大きさと上端、
        align は覚えが無いときの左右の置き場（center＝真ん中／right＝右寄せ。後ろの一覧を隠しすぎない窓）。
        大きさは4辺と4隅の取っ手（CSS の resize は overflow:clip の窓では効かないので使わない）。
        細かく合わせる: 動かす・変えるあいだは画面の端とほかの窓（[data-float]）の辺へ 8px で吸い付き（Alt を押すと吸い付かない）、
        位置と大きさを窓の隅に数で出す。窓の中で Alt+矢印＝動かす・Alt+Shift+矢印＝大きさ（10px。Ctrl も押すと 1px）。
        w・h・top は数か、覚えが無いときに呼ぶ関数（画面の大きさから決める。カードは一覧に重ねて大きく: 版 3.56.0）。left: 同じく左端（関数。align より先）。
        戻り値: place() 覚えた位置に置く（画面が変わっていれば収める）／ remember() いまの位置と大きさを覚える（隠す前に）／
                rect() いまの位置と大きさ／ setRect({x,y,w,h}, keep) 置く（画面に収める。keep=false なら覚えない）。 */
    floatPanel(panel, { key = "", w = 1200, h = 780, top = 40, left = null, align = "center", minW = 400, minH = 300 }) {
      const val = (v) => (typeof v === "function" ? v() : v);
      const SNAP = 8, KEY_STEP = 10;
      panel.dataset.float = "";
      const remember = () => {
        if (panel.hidden || !key) return;
        const b = panel.getBoundingClientRect();
        if (b.width < minW || b.height < minH) return;   // 出ていない・畳まれた大きさは覚えない
        TPA.local.set(key, { x: Math.round(b.left), y: Math.round(b.top), w: Math.round(b.width), h: Math.round(b.height) });
      };
      const rect = () => { const b = panel.getBoundingClientRect(); return { x: b.left, y: b.top, w: b.width, h: b.height }; };
      const apply = (r) => {
        const pw = Math.max(minW, Math.min(innerWidth - 8, Math.round(r.w))), ph = Math.max(minH, Math.min(innerHeight - 8, Math.round(r.h)));
        Object.assign(panel.style, { width: pw + "px", height: ph + "px",
          left: Math.round(Math.max(0, Math.min(r.x, innerWidth - 80))) + "px", top: Math.round(Math.max(0, Math.min(r.y, innerHeight - 40))) + "px" });
      };
      /* 吸い付く先の線（画面の端・ほかの窓の辺）。x の線と y の線 */
      const guides = () => {
        const xs = [0, innerWidth], ys = [0, innerHeight];
        document.querySelectorAll("[data-float]").forEach((el) => {
          if (el === panel || el.hidden || !el.isConnected) return;
          const b = el.getBoundingClientRect(); if (!b.width) return;
          xs.push(b.left, b.right); ys.push(b.top, b.bottom);
        });
        return { xs, ys };
      };
      const snap = (v, lines) => { let best = v, d = SNAP + 1; lines.forEach((l) => { const k = Math.abs(l - v); if (k < d) { d = k; best = l; } }); return best; };
      let readout = null, readTimer = null;
      const showRead = () => {
        if (!readout) { readout = document.createElement("div"); readout.className = "fp-read"; panel.append(readout); }
        const r = rect();
        readout.textContent = `${Math.round(r.x)}, ${Math.round(r.y)}　${Math.round(r.w)} × ${Math.round(r.h)}`;
        readout.hidden = false; clearTimeout(readTimer); readTimer = setTimeout(() => { if (readout) readout.hidden = true; }, 1200);
      };
      /* 掴んで動かす・大きさを変える（edge: "move" か n/s/e/w の組み合わせ） */
      const grab = (e, edge) => {
        if (e.button !== 0) return;
        e.preventDefault(); e.stopPropagation();
        const r0 = rect(), x0 = e.clientX, y0 = e.clientY, g = guides();
        document.body.classList.add("fp-busy");
        panel.classList.add("is-moving");
        const move = (ev) => {
          const dx = ev.clientX - x0, dy = ev.clientY - y0, free = ev.altKey;
          let { x, y, w: rw, h: rh } = r0;
          if (edge === "move") {
            x += dx; y += dy;
            if (!free) {
              const sx = snap(x, g.xs), sx2 = snap(x + rw, g.xs) - rw, sy = snap(y, g.ys), sy2 = snap(y + rh, g.ys) - rh;
              x = sx !== x ? sx : sx2; y = sy !== y ? sy : sy2;
            }
          } else {
            if (edge.includes("e")) { rw = Math.max(minW, r0.w + dx); if (!free) rw = snap(x + rw, g.xs) - x; }
            if (edge.includes("s")) { rh = Math.max(minH, r0.h + dy); if (!free) rh = snap(y + rh, g.ys) - y; }
            if (edge.includes("w")) { let nx = Math.min(r0.x + r0.w - minW, r0.x + dx); if (!free) nx = snap(nx, g.xs); rw = r0.x + r0.w - nx; x = nx; }
            if (edge.includes("n")) { let ny = Math.min(r0.y + r0.h - minH, r0.y + dy); if (!free) ny = snap(ny, g.ys); rh = r0.y + r0.h - ny; y = ny; }
          }
          apply({ x, y, w: rw, h: rh }); showRead();
        };
        const up = () => {
          document.removeEventListener("mousemove", move); document.removeEventListener("mouseup", up);
          document.body.classList.remove("fp-busy"); panel.classList.remove("is-moving"); remember();
        };
        document.addEventListener("mousemove", move); document.addEventListener("mouseup", up);
      };
      panel.querySelector("[data-drag]").addEventListener("mousedown", (e) => { if (!e.target.closest("button,input,select,label,a")) grab(e, "move"); });
      ["n", "s", "e", "w", "ne", "nw", "se", "sw"].forEach((edge) => {
        const hd = document.createElement("i");
        hd.className = `fp-h fp-${edge}`; hd.setAttribute("aria-hidden", "true");
        hd.addEventListener("mousedown", (e) => grab(e, edge));
        panel.append(hd);
      });
      panel.addEventListener("keydown", (e) => {
        const dir = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
        if (!dir || !e.altKey || e.target.closest("input,select,textarea")) return;
        e.preventDefault(); e.stopPropagation();
        const step = e.ctrlKey ? 1 : KEY_STEP, r = rect();
        if (e.shiftKey) apply({ ...r, w: r.w + dir[0] * step, h: r.h + dir[1] * step });
        else apply({ ...r, x: r.x + dir[0] * step, y: r.y + dir[1] * step });
        showRead(); remember();
      });
      new ResizeObserver(remember).observe(panel);
      return {
        remember, rect,
        setRect(r, keep = true) { apply(r); if (keep) remember(); },
        place() {
          let r = key ? TPA.local.get(key, null) : null;
          if (!r || r.w < minW || r.h < minH) r = null;
          // 出すときは見出し帯（画面のタブ・マスタ管理・終了）を覆わない。低い画面（フル HD・150% の 720px など）では、上ではなく高さを縮める
          // （以前は高さを窓に合わせて上端を 12px まで上げ、カードが見出し帯の操作を隠した。版 3.32.0。評価関数 ui-eval-narrow.mjs）
          const floor = Math.round(document.querySelector("body > header")?.getBoundingClientRect().bottom || 0) + 8;
          const pw = Math.min(innerWidth - 24, r ? r.w : val(w)), ph = Math.max(Math.min(minH, innerHeight - floor - 12), Math.min(innerHeight - floor - 12, r ? r.h : val(h)));
          const x0 = r ? r.x : left != null ? val(left) : align === "right" ? innerWidth - pw - 24 : (innerWidth - pw) / 2;
          Object.assign(panel.style, { width: pw + "px", height: ph + "px",
            left: Math.max(12, Math.min(x0, innerWidth - pw - 12)) + "px",
            top: Math.max(floor, Math.min(r ? r.y : val(top), innerHeight - ph - 12)) + "px" });
        },
      };
    },

    /** ドラッグで並べ替える（計算の表の見出し・列表示の窓の行・一覧のカードの項目で同じ）。鍵は各要素の data-col。
        axis: 前後どちらに入るかを上下（vertical）で決めるか左右（horizontal）で決めるか。
        canDrop(鍵, 相手の鍵) が偽の相手には落とせない（同じまとまりの中だけ など）。onDrop(鍵, 相手の鍵, 後ろか)。
        落とす先には drop-before／drop-after、掴んでいる要素には dragging のクラスが付く。 */
    dragSort(root, selector, { axis = "horizontal", canDrop = () => true, onDrop }) {
      let dragKey = null;
      const clear = () => root.querySelectorAll(".drop-before,.drop-after").forEach((el) => el.classList.remove("drop-before", "drop-after"));
      const isAfter = (el, e) => { const r = el.getBoundingClientRect(); return axis === "vertical" ? e.clientY > r.top + r.height / 2 : e.clientX > r.left + r.width / 2; };
      root.querySelectorAll(selector).forEach((el) => {
        el.addEventListener("dragstart", (e) => { dragKey = el.dataset.col; e.dataTransfer.effectAllowed = "move"; el.classList.add("dragging"); });
        el.addEventListener("dragend", () => { dragKey = null; el.classList.remove("dragging"); clear(); });
        el.addEventListener("dragover", (e) => {
          if (!dragKey || dragKey === el.dataset.col || !canDrop(dragKey, el.dataset.col)) return;
          e.preventDefault(); clear(); el.classList.add(isAfter(el, e) ? "drop-after" : "drop-before");
        });
        el.addEventListener("drop", (e) => {
          if (!dragKey) return;
          e.preventDefault(); const k = dragKey, after = isAfter(el, e); clear(); onDrop(k, el.dataset.col, after);
        });
      });
    },

    /** 権限区分 → 色の鍵（見出しの札 role-*・マスタの札 c-*）。登録が無い区分は一般ユーザー（user）。 */
    roleKey: (role) => ({ "開発者": "dev", "メンテナンス者": "maint", "設備作業者": "op" })[role] || "user",

    /** 待ちの窓（WAITING）。時間がかかると分かっている処理のあいだ、画面の上に「何を・どれを・いま何をしているか・何秒たったか」を出す。
        delay ms のうちに済めば出さない（速い処理でちらつかせない）。出ているあいだは後ろを触れない（Esc で後ろの窓も閉じない）。
        background: 窓だけ閉じて処理は続けてよい処理なら、「裏で続ける」（Esc でも）を出す（読むだけの処理。書き換える処理には出さない）。
        const w = TPA.waiting({ title, subject, from, now, note, delay, background });  w.now("いまのこと"); w.done();
        出ていたかは w.shown（済んだあとに「待たせた」ことを言うかどうかに使える）。 */
    waiting({ title, subject = "", from = "", now = "", note = "", delay = 350, background = false } = {}) {
      let el = null, timer = 0, tick = 0, done = false, back = false, prev = null;
      const t0 = performance.now();
      const sec = () => Math.floor((performance.now() - t0) / 1000);
      const blockEsc = (e) => {
        if (e.key !== "Escape" || !el) return;
        e.preventDefault(); e.stopPropagation();
        if (background) hide(true);
      };
      const hide = (toBack) => {
        if (toBack) back = true;
        clearInterval(tick);
        window.removeEventListener("keydown", blockEsc, true);
        if (el) { el.remove(); el = null; if (prev && prev.isConnected) prev.focus(); }
      };
      const show = () => {
        if (done || back) return;
        prev = document.activeElement;
        el = document.createElement("div");
        el.className = "fetch-overlay tpa-wait";
        el.setAttribute("role", "dialog"); el.setAttribute("aria-modal", "true"); el.setAttribute("aria-busy", "true");
        el.setAttribute("aria-label", title);
        el.innerHTML = `<div class="fetch-card" tabindex="-1">
            <div class="fetch-head"><h3>${TPA.esc(title)}</h3>${subject ? `<b class="fetch-lot">${TPA.esc(subject)}</b>` : ""}</div>
            ${from ? `<div class="fetch-route wait-from" title="${TPA.esc(from)}">${TPA.esc(from)}</div>` : ""}
            <div class="wait-now" aria-live="polite"><i class="wait-spin" aria-hidden="true"></i><span></span></div>
            ${note ? `<p class="wait-note" title="${TPA.esc(note)}">${TPA.esc(note)}</p>` : ""}
            <div class="fetch-foot"><span class="fetch-time" aria-label="経過">0 秒</span>
              ${background ? '<button type="button" class="btn-ghost wait-back" title="この窓を閉じます。処理は裏で続き、済むと画面に出ます">裏で続ける <kbd>Esc</kbd></button>' : ""}</div></div>`;
        document.body.append(el);
        el.querySelector(".wait-now span").textContent = now || "お待ちください…";
        el.querySelector(".wait-back")?.addEventListener("click", () => hide(true));
        window.addEventListener("keydown", blockEsc, true);
        el.querySelector(".fetch-card").focus();
        tick = setInterval(() => { if (el) el.querySelector(".fetch-time").textContent = `${sec()} 秒`; }, 250);
        api.shown = true;
      };
      const api = {
        shown: false,
        /** いま何をしているか（段が進んだら差し替える） */
        now(text) { now = text; if (el) el.querySelector(".wait-now span").textContent = text; },
        /** 済んだ（出ていれば閉じる）。何度呼んでもよい */
        done() { done = true; clearTimeout(timer); hide(false); },
        /** 「裏で続ける」を押したか */
        get background() { return back; },
      };
      timer = setTimeout(show, Math.max(0, delay));
      return api;
    },
  };
  // 消した後に頁を読み直す画面（ダッシュボード・一覧の面）でも、読み直した後に消した後の一言を出す（版 3.109.0）
  const pendingToast = () => {
    const m = TPA.session.get("tpa.skipToast", null);
    if (Array.isArray(m) && m.length === 2) { TPA.session.remove("tpa.skipToast"); TPA.toast(String(m[0]), { rest: String(m[1]) }); }
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", pendingToast); else pendingToast();
})();
