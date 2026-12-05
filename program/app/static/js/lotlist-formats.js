/* =========================================================================
   共有の書式（一覧の表示ルールに名前を付けて共有に置き、ほかの設備・ほかの PC で呼び出して当てる）
   - 置き場はサーバー（GET/POST/PUT/DELETE /api/masters/formats。前の版の display_formats）。全員で 1 つ
   - 中身を取り出す・当てる・元に戻すのは一覧の部品（window.LotList.formats: capture・places・apply・undo）
   - 当てた所には「どの書式の何版を当てたか」を覚える（KEY.applied）。共有の書式がその後で上書きされたら、札で知らせる
   - 書けるのは現場のマスタを書ける人（canEdit）。呼び出して当てるのは誰でも（当てた先はこの PC の覚え）
   ========================================================================= */
(function () {
  "use strict";
  const { $, esc } = TPA;
  const KEY = { applied: "tpa.lotlist.formatApplied.v1" };   // {範囲: {id, name, rev}}
  const F = () => window.LotList.formats;
  let panel = null, btn = null, list = { items: [], canEdit: false, shared: false }, to = "here", picked = new Set(), undo = null, busy = false;

  const applied = () => TPA.local.get(KEY.applied, {});
  function remember(places, f) {
    const all = applied();
    places.forEach((pl) => { if (f) all[pl.key] = { id: f.id, name: f.name, rev: f.rev }; else delete all[pl.key]; });
    TPA.local.set(KEY.applied, all);
  }
  /** いまの所に当てた書式と、その後で共有の書式が上書きされたか → {name, newer} か null */
  function hereState() {
    const pl = F().places()[0], a = pl && applied()[pl.key];
    if (!a) return null;
    const f = list.items.find((x) => x.id === a.id);
    return { name: f ? f.name : a.name, newer: !!(f && f.rev > a.rev), gone: !f, id: a.id };
  }
  const who = (f) => [f.updatedBy && f.updatedBy.pc, f.updatedBy && f.updatedBy.login].filter(Boolean).join("／");
  const when = (s) => String(s || "").slice(5, 16).replace("T", " ").replace("-", "/");

  async function fetchList() {
    const src = F().here().source;
    const r = await fetch(`/api/masters/formats?source=${src}`, { cache: "no-store" });
    const d = await r.json().catch(() => ({}));
    if (!r.ok) throw new Error(d.error || "共有の書式を読めませんでした");
    list = { items: d.items || [], canEdit: !!d.canEdit, shared: !!d.shared, skip: TPA.skipNote(d, "display_formats", { here: (s) => !s || s === src }) };   // 読めない行の知らせ（版 3.107.0）
    paintButton();
  }
  /** 入口の札（いまの所に当てた書式の名前・共有で上書きされたら印）。件数の行の札は版 3.25.0 で外した（入口の札と同じ物が 2 か所にあった。
      件数の行を 1 段に収める比べ: ui-proposals/2026-10-toolbar*） */
  function paintButton() {
    if (!btn) return;
    const st = hereState();
    btn.querySelector(".fm-now").textContent = st ? st.name : "";
    btn.classList.toggle("has-now", !!st);
    btn.classList.toggle("is-newer", !!(st && st.newer));
    btn.title = st ? (st.newer ? `「${st.name}」が共有で上書きされています。開いて当て直せます` : `この所には共有の書式「${st.name}」を当てています`)
      : "表示列・並び・条件・スライサー・色付けに名前を付けて共有に置き、ほかの設備・ほかの PC で呼び出します";
  }

  /* ---------------- 窓（2026-10-formats の K3: 上から 当てる所 → 結果と元に戻す → 書式の一覧 → 置く） ----------------
     行の主の行動は「当てる」1 つ（上書き・削除は「…」で開く）。部品は札。設備を選ぶ欄では、各設備にいま当たっている書式を名前の横に */
  function render(msg) {
    const h = F().here(), places = F().places(), st = hereState(), work = h.source === "work", ap = applied();
    const chips = (f) => f.parts.length ? f.parts.map((p) => `<i>${esc(p)}</i>`).join("") : "<i>中身なし</i>";
    const items = list.items.map((f) => {
      const cur = st && st.id === f.id;
      return `<li class="fm-item${cur ? " is-current" : ""}" data-id="${f.id}">
        <div class="fm-main"><b>${esc(f.name)}</b>${cur ? `<span class="fm-tag${st.newer ? " is-newer" : ""}">${st.newer ? "更新あり" : "当てている"}</span>` : ""}
          <span class="fm-parts">${chips(f)}</span>
          <small class="fm-who">${esc(f.origin || f.table || "")}${f.origin || f.table ? " ・ " : ""}${esc(who(f))} ${esc(when(f.updatedAt))}${f.note ? " ・ " + esc(f.note) : ""}</small></div>
        <div class="fm-acts"><button type="button" class="fm-apply" data-act="apply">当てる</button>
          ${list.canEdit ? `<button type="button" class="fm-more" data-act="more" aria-expanded="false" title="上書き・削除">…</button>` : ""}</div>
        ${list.canEdit ? `<div class="fm-subs" hidden><button type="button" data-act="over">いまの表示（${esc(h.origin)}）で上書き</button>
          <button type="button" class="fm-del" data-act="del">共有から削除</button><small>削除しても、当てた所の表示はそのまま残ります</small></div>` : ""}</li>`;
    }).join("");
    const others = places.filter((p) => !p.here);
    const curOf = (p) => (ap[p.key] ? `<small class="fm-cur">${esc(ap[p.key].name)}</small>` : "");
    const toHtml = !work ? "" : `<fieldset class="fm-to"><legend>当てる所</legend>
        <label><input type="radio" name="fmTo" value="here"${to === "here" ? " checked" : ""}> この設備（${esc(places[0] ? places[0].label : "")}）</label>
        <label><input type="radio" name="fmTo" value="pick"${to === "pick" ? " checked" : ""}${others.length ? "" : " disabled"}> 設備を選ぶ（${picked.size + 1} / ${places.length} 台）</label>
        <div class="fm-equips"${to === "pick" ? "" : " hidden"}>
          <label class="fm-all"><input type="checkbox" data-all${others.length && others.every((p) => picked.has(p.key)) ? " checked" : ""}> 全部</label>
          ${others.map((p) => `<label><input type="checkbox" data-key="${esc(p.key)}"${picked.has(p.key) ? " checked" : ""}> ${esc(p.label)}${curOf(p)}</label>`).join("")}
        </div></fieldset>`;
    panel.innerHTML = `<div class="fm-head"><b>共有の書式</b>${list.shared ? '<span class="fm-shared">全員の PC</span>' : '<span class="fm-shared is-local">この PC だけ</span>'}${list.skip || ""}
        <small>表示列・並び・条件・スライサー・色付けに名前を付けて共有に置き、ほかの${work ? "設備・ほかの" : ""} PC で呼び出します</small></div>
      ${toHtml}
      <p class="fm-msg" id="fmMsg" aria-live="polite"${msg ? "" : " hidden"}>${msg || ""}</p>
      <ul class="fm-list" role="list">${items || `<li class="fm-empty">まだ書式はありません。${list.canEdit ? "下で、いまの表示に名前を付けて置けます。" : ""}</li>`}</ul>
      ${list.canEdit ? `<form class="fm-save" id="fmSave"><label for="fmName">いまの表示（${esc(h.origin)}）を書式として置く</label>
          <div><input id="fmName" maxlength="40" autocomplete="off" placeholder="名前（例: 標準・検査用）" value="${esc(st && !st.gone ? st.name : "")}"><button type="submit">置く</button></div></form>`
        : '<p class="fm-note">書式を置く・上書きするのは、マスタを書ける人だけです（呼び出して当てるのは誰でもできます）。</p>'}`;
  }
  const say = (html, ng) => { const m = $("#fmMsg"); if (!m) return; m.hidden = false; m.innerHTML = html; m.classList.toggle("is-ng", !!ng); };

  function targets(f) {
    const places = F().places(f && f.table);
    return to === "pick" ? places.filter((p) => p.here || picked.has(p.key)) : places.slice(0, 1);
  }
  function applyOne(f) {
    const tg = targets(f);
    const r = F().apply(f.body, tg);
    remember(tg, f);
    undo = r.undo;
    paintButton(); render();
    const where = tg.length > 1 ? `${tg.length} 台の設備` : `「${esc(tg[0].label)}」`;
    say(`「${esc(f.name)}」を${where}に当てました${r.rules ? `（読み替えルール ${r.rules} 個も）` : ""}。 <button type="button" class="fm-undo" data-act="undo">元に戻す</button>`);
  }
  async function send(method, url, body) {
    const w = TPA.waiting({ title: "共有の書式を保存しています", from: list.shared ? "共有のマスタ" : "", now: "書き込んでいます…", delay: 350 });
    try {
      const r = await fetch(url, method === "DELETE" ? { method } : TPA.json(method, body));
      const d = await r.json().catch(() => ({}));
      return { ok: r.ok, status: r.status, data: d };
    } finally { w.done(); }
  }
  async function save(name) {
    const h = F().here(), body = F().capture();
    if (!Object.keys(body).length) { say("置ける表示ルールがありません（表示列・並び・条件などを整えてから置いてください）", true); return; }
    const same = list.items.find((f) => f.name === name);
    if (same && !confirm(`書式「${name}」はもうあります。いまの表示で上書きしますか？（ほかの PC で呼び出す内容が変わります）`)) return;
    const res = same ? await send("PUT", `/api/masters/formats/${same.id}`, { body, base_rev: same.rev })
      : await send("POST", "/api/masters/formats", { name, source: h.source, table: h.table, origin: h.origin, body });
    await afterWrite(res, `「${esc(name)}」を共有に置きました（${(res.data.parts || []).join("・")}）`);
    if (res.ok) { remember(F().places().slice(0, 1), res.data); paintButton(); }
  }
  async function afterWrite(res, okText) {
    try { await fetchList(); } catch (_) { /* 一覧は次に開いたとき */ }
    render();
    if (res.ok) say(okText);
    else if (res.status === 409 && res.data.kind === "conflict") say("開いたあとに、ほかの PC がこの書式を直しました。読み直したので、もう一度してください。", true);
    else say(esc(res.data.error || "保存できませんでした"), true);
  }

  async function open() {
    if (!panel.hidden) { close(); return; }
    panel.hidden = false; btn.setAttribute("aria-expanded", "true");
    TPA.dismissable(panel, close, { keep: btn });
    panel.innerHTML = '<p class="fm-loading">共有の書式を読んでいます…</p>';
    place();
    try { await fetchList(); render(); } catch (e) { panel.innerHTML = `<p class="fm-msg is-ng">${esc(e.message)}</p>`; return; }
    place();
    panel.querySelector(".fm-apply, #fmName")?.focus();
  }
  function close() { panel.hidden = true; btn.setAttribute("aria-expanded", "false"); }
  /** 面を入口の下に、画面の中へ置く（右端を入口にそろえ、左右 8px の余白。下は画面の下端まで） */
  const place = () => { if (!panel.hidden) TPA.placeBelow(panel, btn, "right"); };

  function bind() {
    panel.addEventListener("change", (e) => {
      const x = e.target;
      if (x.name === "fmTo") { to = x.value; render(); return; }
      if (x.hasAttribute("data-all")) { F().places().filter((p) => !p.here).forEach((p) => (x.checked ? picked.add(p.key) : picked.delete(p.key))); render(); return; }
      if (x.dataset.key) { if (x.checked) picked.add(x.dataset.key); else picked.delete(x.dataset.key); render(); }
    });
    panel.addEventListener("submit", (e) => {
      e.preventDefault();
      const name = $("#fmName").value.trim();
      if (!name) { say("名前を入れてください", true); $("#fmName").focus(); return; }
      if (!busy) { busy = true; save(name).finally(() => { busy = false; }); }
    });
    panel.addEventListener("click", async (e) => {
      const b = e.target.closest("[data-act]"); if (!b || busy) return;
      if (b.dataset.act === "undo") { if (undo) { F().undo(undo); remember(undo.map((u) => u.place), null); undo = null; paintButton(); render(); say("当てる前の表示に戻しました"); } return; }
      const li = b.closest(".fm-item"), f = li && list.items.find((x) => x.id === +li.dataset.id); if (!f) return;
      if (b.dataset.act === "apply") { applyOne(f); return; }
      if (b.dataset.act === "more") { const sub = li.querySelector(".fm-subs"), on = sub.hidden; sub.hidden = !on; b.setAttribute("aria-expanded", String(on)); return; }
      busy = true;
      try {
        if (b.dataset.act === "over" && confirm(`書式「${f.name}」を、いまの表示（${F().here().origin}）で上書きします。ほかの PC で呼び出す内容が変わります。よろしいですか？`)) {
          const res = await send("PUT", `/api/masters/formats/${f.id}`, { body: F().capture(), base_rev: f.rev });
          await afterWrite(res, `「${esc(f.name)}」を上書きしました`);
          if (res.ok) { remember(F().places().slice(0, 1), res.data); paintButton(); }
        } else if (b.dataset.act === "del" && confirm(`書式「${f.name}」を共有から消します（当てた所の表示はそのまま残ります）。よろしいですか？`)) {
          await afterWrite(await send("DELETE", `/api/masters/formats/${f.id}?rev=${f.rev}`), `「${esc(f.name)}」を消しました`);
        }
      } finally { busy = false; }
    });
  }

  /** 一覧の道具の行に入口を置く（lotlist.js の mount のあと）。元・設備が替わったら refresh で札を描き直す */
  function mount() {
    const row = $("#llColBtn")?.parentElement; if (!row || $("#llFormatBtn")) return;
    btn = Object.assign(document.createElement("button"), { id: "llFormatBtn", type: "button", className: "fm-entry" });
    btn.setAttribute("aria-haspopup", "dialog"); btn.setAttribute("aria-expanded", "false"); btn.setAttribute("aria-controls", "llFormatPanel");
    btn.innerHTML = '<span class="fm-key">書式</span><b class="fm-now"></b><i class="hd-caret" aria-hidden="true">▾</i>';
    row.insertBefore(btn, $("#llViewBtn"));
    panel = Object.assign(document.createElement("div"), { id: "llFormatPanel", className: "fm-panel", hidden: true });
    panel.setAttribute("role", "dialog"); panel.setAttribute("aria-label", "共有の書式");
    row.parentElement.append(panel);
    btn.onclick = open;
    bind();
  }
  /** 元・設備・表が替わった: 札を描き直す（共有の一覧は、開いたとき・初めてだけ読む） */
  async function refresh() {
    if (!btn) return;
    to = "here"; picked.clear(); undo = null;
    if (!panel.hidden) close();
    try { await fetchList(); } catch (_) { paintButton(); }
  }
  window.LotListFormats = { mount, refresh, open };
})();

/* =========================================================================
   見方（版 3.129.0。利用者の改良依頼 9 2026-11-27。決め方: 採点「見方」（program/docs/SCORING_RECORDS.md の行） の H）
   - 表示列の設定（並び・隠す・幅・揃え・表示名・書式・計算列の式・ルールで作る列）＋読み替えルール＋変換表の当て方（conv の式と変換表の名前・版）
     ＋並べ替え・まとめを「見方」として名前を付けて置き、ダッシュボードと同じ置き場（自分だけ・全員（共有）・全員の既定 ★）で共有する。
     条件・スライサー・色付けは「プリセット ▾」（保存した見方）に残す
   - 置き場は窓の道 /api/views（desktop/src/view_presets.rs。行の決まりはダッシュボード・セットと同じ preset_rows）。差は POST /api/views/plan
   - 道具の行の入口は「プリセット ▾」と「見方 ▾」の 2 つ。前の「書式 ▾」「表示の設定 ▾」は見方の面の下の段へ移す（働きはそのまま）
   - ★標準: その表をまだ直していない人には開いたときに当てる。直した人には「標準と違う」の札だけ。当てる前の形は「自分の見方（当てる前）」として
     自分だけに残し、標準に無い自分の列は消さずに隠す（差の道の merged）。当てた後は右下の知らせの［元に戻す］で戻す
   - 前の版から: この PC の表示列の保存した設定（colPresets）は 1 度だけ「自分だけ」へ。共有の書式の行は窓が「全員（共有）」の見方として並べ、
     その条件・スライサー・色付けは 1 度だけ「プリセット」側へ（LotList.formats.importParts）。初期設定は窓が「全員の既定」の見方として並べる
   ========================================================================= */
(function () {
  "use strict";
  const { $, esc } = TPA;
  const KEY = { applied: "tpa.lotlist.viewApplied.v1", moved: "tpa.lotlist.viewsMoved.v1", colPresets: "tpa.lotlist.colPresets.v1" };
  const F = () => window.LotList.formats, LC = () => window.LotListColumns;
  const SCOPE = () => TPA.scope;
  const S = { list: null, target: "", pop: null, popOff: null, win: null, winOff: null, differs: null, to: "here", picked: new Set(), undo: null, err: "" };
  let btn = null;

  const here = () => { const h = F().here(), pl = F().places()[0]; return { ...h, target: pl ? pl.target : "" }; };
  const srcCols = (h) => (h.columns || []).filter((c) => !LC().isComputed(h.target, c));
  const convNames = () => (window.Conversions ? window.Conversions.items().map((x) => x.name) : []);
  const CONV_RE = /conv\(\s*(['"])(.*?)\1/g;
  const convOf = (layout) => { const out = []; Object.values((layout && layout.formulas) || {}).forEach((e) => { for (const m of String(e).matchAll(CONV_RE)) if (!out.includes(m[2])) out.push(m[2]); }); return out; };
  const madeOf = (l) => [...new Set(Object.keys((l && l.formulas) || {}).concat(Object.keys((l && l.ruleCols) || {})))];
  const applied = () => TPA.local.get(KEY.applied, {});
  const emptyLayout = (l) => !l || Object.values(l).every((v) => (Array.isArray(v) ? !v.length : !Object.keys(v || {}).length));
  const short = (xs, n = 4) => (xs.length <= n ? xs.join("・") : `${xs.slice(0, n).join("・")} ほか ${xs.length - n}`);
  const when = (s) => String(s || "").slice(5, 16).replace("T", " ").replace("-", "/");
  const who = (x) => [x.updatedBy && x.updatedBy.pc, x.updatedBy && x.updatedBy.login].filter(Boolean).join("／");
  /** 読めなかった理由: 窓が対象（target）を受けない表（400）は "off"（この表は対象外）、ほかは言葉 */
  const errOf = (e) => (e && e.status === 400 ? "off" : (e && e.message) || "読めませんでした");
  const query = (h) => new URLSearchParams({ target: h.target, source: h.source || "", table: h.table || "" });

  async function api(method, url, body) {
    const r = await fetch(url, body === undefined ? { method, cache: "no-store" } : TPA.json(method, body));
    const d = await r.json().catch(() => ({}));
    if (!r.ok) { const e = new Error(d.error || `見方を${method === "GET" ? "読め" : "書け"}ませんでした`); e.status = r.status; throw e; }
    return d;
  }
  async function load() {
    const h = here(); if (!h.target) return null;
    S.list = await api("GET", `/api/views?${query(h)}`); S.target = h.target;
    await moveOld(h);
    return S.list;
  }
  const std = () => (S.list ? S.list.items.find((x) => String(x.id) === String(S.list.standardId)) || null : null);
  /** 差（窓の道）。いまの表示列と見方 x を比べる */
  function plan(x) {
    const h = here(), cap = F().capture();
    return api("POST", "/api/views/plan", { columns: srcCols(h), current: LC().layoutOf(h.target), body: x.body, tables: convNames(), sorts: cap.sorts || [] });
  }

  /* ---------------- 前の版からの移し（1 度だけ。前の物は消さない） ---------------- */
  async function moveOld(h) {
    const moved = TPA.local.get(KEY.moved, {}); let changed = false, posted = false;
    // この PC の表示列の保存した設定 → 自分だけ
    for (const p of TPA.local.get(KEY.colPresets, []).filter((p) => p && p.table === h.table && p.name && p.body)) {
      const k = `cp|${h.target}|${p.name}`; if (moved[k]) continue;
      if (!S.list.login) break;
      if (S.list.items.some((x) => x.scope === "me" && x.name === p.name)) { moved[k] = 1; changed = true; continue; }
      try { await api("POST", "/api/views", { name: p.name, scope: "me", target: h.target, body: { columns: p.body }, note: "この PC の表示列の保存した設定から移しました" }); moved[k] = 1; changed = posted = true; }
      catch (e) { if (e.status === 400) { moved[k] = 1; changed = true; } }   // 中身の無い設定は移さない（もう尋ねない）
    }
    // 共有の書式の条件・スライサー・色付け → プリセット側（この所）
    for (const x of S.list.items.filter((x) => x.parts && Object.keys(x.parts).length).concat(S.list.partsOnly || [])) {
      const k = `fp|${h.target}|${x.id}`; if (moved[k]) continue;
      try { F().importParts(x.name, x.parts); } catch (_) { /* 移せない部品は飛ばす（書式の行は残る） */ }
      moved[k] = 1; changed = true;
    }
    if (changed) TPA.local.set(KEY.moved, moved);
    if (posted) S.list = await api("GET", `/api/views?${query(h)}`);
  }

  /* ---------------- 入口の札（見方 名前 ▾ と 標準と違う） ---------------- */
  function paint() {
    if (!btn) return;
    const a = applied()[S.target], s = std(), cur = a && S.list ? S.list.items.find((x) => String(x.id) === String(a.id)) : null;
    const name = cur ? (S.differs ? `${cur.name}（直した）` : cur.name) : "自分で直した";
    const badge = s && S.differs ? '<span class="vw-diffb" title="開発者の標準と違います">標準と違う</span>' : s && cur && String(cur.id) === String(s.id) ? '<span class="vw-starb" aria-label="標準">★</span>' : "";
    // 版 3.130.0（採点「版 3.130.0 の仕上げ」（program/docs/SCORING_RECORDS.md の行） の built の勧め c）: 読めない・この表では使えないときは「…」のままにせず、言葉で言う（仕掛・足したデータ元の表は見方の対象外）
    const now = S.list ? name : S.err === "off" ? "対象外" : S.err ? "読めません" : "…";
    btn.innerHTML = `<span class="vw-key">見方</span><b class="vw-now${S.err ? " is-off" : ""}">${esc(now)}</b>${badge}<i class="hd-caret" aria-hidden="true">▾</i>`;
    if (S.err) { btn.title = S.err === "off" ? `見方は品質データ・作業実績の一覧で使えます（この表は対象外）。面の下の段の「表示の設定 ▾」「書式 ▾」は使えます` : `見方を読めませんでした: ${S.err}`; return; }
    btn.title = s ? `見方: 表示列・計算列・ルール・変換表の当て方・並べ替えのまとまり。★標準「${s.name}」` : "見方: 表示列・計算列・ルール・変換表の当て方・並べ替えのまとまり（前の「書式」と「表示の設定」もここ）";
  }
  /** 表が替わったとき: 並びを読み、まだ直していない表なら★を当て、直した表なら差があるかを見る */
  async function refresh() {
    if (!btn) return;
    closePop(); S.list = null; S.err = ""; S.differs = null; S.to = "here"; S.picked.clear(); paint();
    let list; try { list = await load(); } catch (e) { S.err = errOf(e); paint(); return; }
    const s = std(); if (!list || !s) { paint(); return; }
    const h = here();
    if (!applied()[h.target] && emptyLayout(LC().layoutOf(h.target))) { try { await apply(s, { auto: true }); } catch (_) { paint(); } return; }
    await refreshDiffers();
  }
  async function refreshDiffers() { const s = std(); if (!s) { S.differs = null; paint(); return; } try { S.differs = (await plan(s)).differs; } catch (_) { S.differs = null; } paint(); }

  /* ---------------- 面（H: 入口の下に開く） ---------------- */
  function chips(body, missing = []) {
    const l = body.columns || {}, made = madeOf(l), conv = convOf(l).concat((body.conv || []).map((c) => c.name)).filter((n, i, a) => a.indexOf(n) === i);
    const h = here(), src = srcCols(h), cols = src.concat(made.filter((c) => !src.includes(c))).filter((c) => !(l.hidden || []).includes(c));
    const ng = conv.some((n) => missing.includes(n));
    return `<span class="vw-chips"><span class="vw-c" title="出す列の数"><i>列</i>${cols.length}</span>`
      + (made.length ? `<span class="vw-c is-fx" title="計算列: ${esc(made.join("・"))}"><i>ƒx</i>${esc(short(made, 3))}</span>` : "")
      + (conv.length ? `<span class="vw-c is-cv${ng ? " is-ng" : ""}" title="変換表の当て方: ${esc(conv.join("・"))}"><i>変換表</i>${esc(short(conv, 3))}${ng ? " ⚠" : ""}</span>` : "")
      + ((body.sorts || []).length ? `<span class="vw-c"><i>並べ替え</i>${body.sorts.length}</span>` : "") + "</span>";
  }
  const missingOf = (x) => { const names = convNames(); return convOf(x.body.columns).concat((x.body.conv || []).map((c) => c.name)).filter((n, i, a) => a.indexOf(n) === i && names.length && !names.includes(n)); };
  function row(x) {
    const s = std(), star = s && String(s.id) === String(x.id), a = applied()[S.target], on = a && String(a.id) === String(x.id), miss = missingOf(x);
    const mig = x.migrated ? `<span class="vw-mig" title="前の版の${x.migrated.from === "ui_defaults" ? "初期設定" : "共有の書式"}から移しました">${x.migrated.from === "ui_defaults" ? "初期設定" : "書式"}から</span>` : "";
    return `<div class="vw-row${star ? " is-std" : ""}${on ? " is-on" : ""}" data-vw-id="${esc(String(x.id))}"><div class="vw-rm"><div class="vw-rn"><b title="${esc(x.name)}">${esc(x.name)}</b>`
      + (star ? '<span class="vw-badge">★ 標準</span>' : "") + (on ? '<span class="vw-onb">当てている</span>' : "") + mig + "</div>"
      + chips(x.body, miss) + (miss.length ? `<div class="vw-miss" role="note">⚠ 変換表「${esc(miss.join("・"))}」がマスタにありません（当てるとその列は空）</div>` : "") + "</div>"
      + `<div class="vw-acts">${star ? '<button type="button" class="vw-diffbtn" data-vw-act="diff">差を見る</button>' : '<button type="button" class="vw-more" data-vw-act="diff" title="中身と、当てると変わることを見ます">中身 ›</button>'}`
      + `<button type="button" class="${star ? "btn-primary" : "pv-btn"} vw-apply" data-vw-act="apply">当てる</button></div></div>`;
  }
  function listHtml() {
    const L = S.list, items = (L && L.items) || [];
    const groups = SCOPE().ORDER.slice().reverse().map((k) => { const xs = items.filter((x) => x.scope === k); return xs.length ? `<div class="vw-g">${SCOPE().head(k)}${xs.map(row).join("")}</div>` : ""; }).join("");
    // 版 3.131.0（採点「版 3.130.0 の仕上げ」（program/docs/SCORING_RECORDS.md の行） の built_2 の勧め 1）: 対象外の表では頭の説明を出さず（理由と同じことを 2 度言わない）、
    // 理由を 2 文 2 行（文ごとに 1 行。★ 標準を消す確かめの段と同じ形）にする
    const off = !L && S.err === "off";
    return `<div class="vw-head"><b>見方</b>${off ? "" : "<small>表示列・計算列・ルール・変換表の当て方・並べ替えのまとまり。条件は「プリセット」へ</small>"}</div>`
      + `<div class="vw-list">${L ? groups || '<p class="vw-empty">まだ見方がありません。下の「＋ いまの見方を置く…」で置けます。</p>'
        : off ? '<p class="vw-empty vw-offwhy" role="note"><span class="vw-dl2">この表は見方の対象外です（品質データ・作業実績の一覧で使えます）。</span><span class="vw-dl2">下の段の「表示の設定 ▾」「書式 ▾」は使えます。</span></p>'
          : S.err ? `<p class="vw-empty">見方を読めませんでした: ${esc(S.err)}</p>` : '<p class="vw-empty">読んでいます…</p>'}</div>`
      + `<p class="vw-msg" aria-live="polite" hidden></p>` + footHtml();
  }
  function footHtml() {
    const pls = F().places(), work = pls.length > 1;
    const sel = `<label class="vw-to" title="作業実績では、ほかの設備にもまとめて当てられます（前の「書式」の 設備を選ぶ）"><span>当てる所</span><select data-vw-to>`
      + `<option value="here"${S.to === "here" ? " selected" : ""}>${esc(work ? `この設備（${pls[0].label}）` : `この表（${pls[0] ? pls[0].label : ""}）`)}</option>`
      + (work ? `<option value="pick"${S.to === "pick" ? " selected" : ""}>設備を選ぶ…（${S.to === "pick" ? S.picked.size : 1}/${pls.length} 台）</option>` : "") + "</select></label>";
    const pick = work && S.to === "pick" ? `<div class="vw-pick">${pls.map((p) => `<label><input type="checkbox" data-vw-pick="${esc(p.key)}"${S.picked.has(p.key) || p.here ? " checked" : ""}${p.here ? " disabled" : ""}>${esc(p.label)}</label>`).join("")}</div>` : "";
    return `<div class="vw-foot">${sel}<span class="vw-sp"></span><span class="vw-old" data-vw-old></span>${S.err ? "" : '<button type="button" class="pv-btn" data-vw-act="save">＋ いまの見方を置く…</button>'}</div>${pick}`;
  }
  function openPop(html = listHtml()) {
    closePop(true);
    const el = document.createElement("div"); el.className = "vw-pop"; el.id = "llViewsPanel"; el.setAttribute("role", "dialog"); el.setAttribute("aria-label", "見方"); el.innerHTML = html;
    document.body.append(el); S.pop = el; btn.setAttribute("aria-expanded", "true");
    mountOld(el);
    TPA.placeBelow(el, btn, "right");
    S.popOff = TPA.dismissable(el, () => closePop(), { keep: { contains: (t) => btn.contains(t) || !!(t && t.closest && t.closest("#llProfileMenu, #llFormatPanel, .vw-modal, .tpa-saved, .vw-toast")) } });
    el.addEventListener("click", onPop); el.addEventListener("change", onPopChange);
    return el;
  }
  /** 前の「表示の設定 ▾」「書式 ▾」のボタンを面の下の段へ（働きはそのまま。閉じたら見えない置き場へ戻す） */
  const park = () => { let p = $("#vwPark"); if (!p) { p = Object.assign(document.createElement("div"), { id: "vwPark", hidden: true }); document.body.append(p); } return p; };
  function mountOld(el) {
    const slot = el.querySelector("[data-vw-old]"); if (!slot) return;
    const pb = $("#llProfileBtn"), fb = $("#llFormatBtn");
    // 版 3.130.0（採点「見方」〈program/docs/SCORING_RECORDS.md の行〉の built の勧め）: 前の名前「表示の設定」で探す人が迷わないよう、前の名前に戻す（働きは開いた面の
    // 書き出し…・読み込み…・初期設定に戻す と説明に。「表示の設定 書き出し・読み込み ▾」は面の幅で下の段が 2 段に折れた）
    if (pb) { pb.textContent = "表示の設定 ▾"; pb.title = "表示の設定: 品質異常・作業実績の両方の表示列・スライサー・並び・見せ方・登録した条件を書き出す・読み込む・初期設定に戻す（前の「表示の設定 ▾」。開発者は今の表示を初期設定に）"; slot.append(pb); }
    if (fb) { fb.title = "前の版の共有の書式（表示列・条件・スライサー・色付けをまとめて当てる。ほかの設備へも）"; slot.append(fb); }
  }
  function closePop(keepBtn) {
    if (S.popOff) S.popOff(); S.popOff = null;
    if (S.pop) { const p = park(); S.pop.querySelectorAll("#llProfileBtn, #llFormatBtn").forEach((b) => p.append(b)); S.pop.remove(); S.pop = null; }
    if (!keepBtn && btn) btn.setAttribute("aria-expanded", "false");
  }
  const say = (t, ng) => { const m = S.pop && S.pop.querySelector(".vw-msg"); if (m) { m.hidden = false; m.textContent = t; m.classList.toggle("is-ng", !!ng); } };
  const byId = (id) => S.list && S.list.items.find((x) => String(x.id) === String(id));
  async function onPop(e) {
    const b = e.target.closest("[data-vw-act]"); if (!b) return;
    const act = b.dataset.vwAct, x = byId(b.closest("[data-vw-id]")?.dataset.vwId);
    try {
      if (act === "apply" && x) { closePop(); await apply(x); }
      else if (act === "diff" && x) { closePop(); await openWin(x, x === std() ? "diff" : "content"); }
      else if (act === "save") openSave();
      else if (act === "back") openPop();
      else if (act === "dosave") await doSave();
    } catch (err) { if (S.pop) say(err.message, true); else toast(`<b>${esc(err.message)}</b>`, "is-ng"); }
  }
  function onPopChange(e) {
    const t = e.target;
    if (t.matches("[data-vw-to]")) { S.to = t.value; openPop(); }
    else if (t.matches("[data-vw-pick]")) { if (t.checked) S.picked.add(t.dataset.vwPick); else S.picked.delete(t.dataset.vwPick); const o = S.pop.querySelector('[data-vw-to] option[value="pick"]'); if (o) o.textContent = `設備を選ぶ…（${targets().length}/${F().places().length} 台）`; }
    else if (t.matches("#vwStd")) t.dataset.touched = "1";
    else if (t.matches("#vwName, [name=vwScope]")) paintSave();
  }
  if (typeof document !== "undefined") document.addEventListener("input", (e) => { if (S.pop && e.target && e.target.id === "vwName") paintSave(); });
  const targets = () => { const pls = F().places(); return S.to === "pick" ? pls.filter((p) => p.here || S.picked.has(p.key)) : pls.slice(0, 1); };

  /* ---------------- 当てる ---------------- */
  async function apply(x, { auto = false } = {}) {
    const h = here(), before = LC().layoutOf(h.target), p = await plan(x);
    // 当てる前の形を「自分の見方（当てる前）」として自分だけに残す（同じ名前は上書き）
    if (!auto && !emptyLayout(before) && p.differs && S.list && S.list.login) {
      const name = "自分の見方（当てる前）", cap = F().capture(), body = { columns: before };
      if (cap.rules) body.rules = cap.rules; if (cap.sorts) body.sorts = cap.sorts;
      const old = S.list.items.find((y) => y.scope === "me" && y.name === name);
      try { if (old) await api("PUT", `/api/views/${old.id}`, { body, base_rev: old.rev }); else await api("POST", "/api/views", { name, scope: "me", target: h.target, body }); } catch (_) { /* 残せなくても元に戻すで戻せる */ }
    }
    const body = { columns: p.merged };
    ["rules", "sorts", "arrange"].forEach((k) => { if (x.body[k]) body[k] = x.body[k]; });
    const pls = targets(), prev = applied()[h.target], res = F().apply(body, pls);
    const all = applied(); pls.forEach((pl) => { all[pl.target] = { id: x.id, rev: x.rev, name: x.name }; }); TPA.local.set(KEY.applied, all);
    S.undo = { undo: res.undo, prev, target: h.target };
    S.differs = false; paint();
    const miss = p.diff.conv.missing;
    toast(`<b>「${esc(x.name)}」を当てました</b><small>${miss.length ? `⚠ 変換表「${esc(miss.join("・"))}」が無いので、その列は空です` : auto ? "開発者の標準です" : "前の見方は自分だけに残しました"}</small><button type="button" class="is-main" data-vw-undo>元に戻す</button>`, miss.length ? "is-ng" : "");
    try { await load(); paint(); } catch (_) { /* 札だけ前のまま */ }
    return p;
  }
  function undo() {
    const u = S.undo; if (!u) return false;
    F().undo(u.undo); const all = applied(); if (u.prev) all[u.target] = u.prev; else delete all[u.target]; TPA.local.set(KEY.applied, all);
    S.undo = null; toast("<b>当てる前の見方に戻しました</b>"); refreshDiffers();
    return true;
  }
  let toastTimer = 0;
  function toast(html, cls = "") {
    document.querySelector(".vw-toast")?.remove(); clearTimeout(toastTimer);
    const el = document.createElement("div"); el.className = `vw-toast ${cls}`; el.setAttribute("role", "status"); el.innerHTML = html; document.body.append(el);
    el.querySelector("[data-vw-undo]")?.addEventListener("click", undo);
    toastTimer = setTimeout(() => el.remove(), 15000);
  }

  /* ---------------- 確かめの窓（いま → 見方 の左右・中身｜当てると変わること） ---------------- */
  const TAG = { hide: ["− 隠す", "is-hide"], show: ["＋ 出す", "is-add"], same: ["＝ 同じ", "is-same"], add: ["＋ 足す", "is-add"], keep: ["◇ 残す", "is-keep"], missing: ["⚠ 無い", "is-ng"], change: ["＋ そろえる", "is-add"] };
  const line = (k, n, text, title = text) => `<div class="vw-dl ${TAG[k][1]}"><span class="vw-dt">${TAG[k][0]}${n === "" ? "" : ` ${n}`}</span><span class="vw-ds" title="${esc(title)}">${esc(text)}</span></div>`;
  function diffHtml(p) {
    const d = p.diff, g = (t, xs) => (xs.length ? `<div class="vw-dg"><h5>${t}</h5>${xs.join("")}</div>` : "");
    const cols = [d.columns.hide.length ? line("hide", `${d.columns.hide.length}列`, `${short(d.columns.hide, 3)}（消えません）`, d.columns.hide.join("・")) : "",
      d.columns.show.length ? line("show", `${d.columns.show.length}列`, short(d.columns.show, 3), d.columns.show.join("・")) : "",
      d.columns.same.length ? line("same", `${d.columns.same.length}列`, "並び・幅は見方にそろえます") : ""].filter(Boolean);
    const names = (xs) => xs.map((x) => x.column || x);
    const calc = [d.calc.same.length ? line("same", d.calc.same.length, short(names(d.calc.same), 3)) : "",
      d.calc.add.length ? line("add", d.calc.add.length, short(d.calc.add.map((x) => (x.was ? `${x.column}（式を替える）` : x.column)), 3), d.calc.add.map((x) => `${x.column}: ${x.rule ? `ルール「${x.rule}」` : x.expr}`).join("\n")) : "",
      d.calc.keep.length ? line("keep", d.calc.keep.length, `${short(d.calc.keep, 2)}（自分の列。隠す）`, `${d.calc.keep.join("・")}（見方に無い自分の列。消さずに隠します）`) : ""].filter(Boolean);
    const conv = [d.conv.same.length ? line("same", "", short(d.conv.same, 3)) : "", d.conv.add.length ? line("add", "", short(d.conv.add, 3)) : "",
      d.conv.keep.length ? line("keep", "", short(d.conv.keep, 3)) : "", d.conv.missing.length ? line("missing", "", `${short(d.conv.missing, 2)}（マスタに無い。列は空）`) : ""].filter(Boolean);
    const other = [d.sortsSame === false ? line("change", "", "並べ替え・まとめ") : "", line("same", "", "条件・スライサー・色付け（プリセット）")].filter(Boolean);
    return `<div class="vw-diff">${g("表示列", cols)}${g("計算列", calc)}${g("変換表", conv)}${g("そのほか", other)}</div>`;
  }
  function contentHtml(x) {
    const l = x.body.columns || {}, h = here(), src = srcCols(h), made = madeOf(l), all = src.concat(made.filter((c) => !src.includes(c)));
    const order = (l.order || []).filter((c) => all.includes(c)).concat(all.filter((c) => !(l.order || []).includes(c))).filter((c) => !(l.hidden || []).includes(c));
    const names = convNames(), conv = convOf(l).concat((x.body.conv || []).map((c) => c.name)).filter((n, i, a) => a.indexOf(n) === i);
    const rev = (n) => ((x.body.conv || []).find((c) => c.name === n) || {}).rev;
    return `<div class="vw-sec"><h5>表示列 ${order.length} 列</h5><div class="vw-cols">${order.map((c) => `<span>${esc(l.names && l.names[c] ? l.names[c] : c)}</span>`).join("")}</div></div>`
      + (made.length ? `<div class="vw-sec"><h5>計算列・ルール</h5><table class="vw-t"><tr><th>列</th><th>作り方</th></tr>${made.map((c) => `<tr><td>${esc(c)}</td><td>${esc(l.ruleCols && l.ruleCols[c] ? `ルール「${l.ruleCols[c]}」` : (l.formulas || {})[c] || "")}</td></tr>`).join("")}</table></div>` : "")
      + (conv.length ? `<div class="vw-sec"><h5>変換表の当て方</h5><table class="vw-t"><tr><th>変換表</th><th>当てる列</th><th>マスタ</th></tr>${conv.map((n) => {
        const cs = Object.entries(l.formulas || {}).filter(([, e]) => String(e).includes(n)).map(([c]) => c), ok = !names.length || names.includes(n);
        return `<tr><td>${esc(n)}</td><td>${esc(short(cs, 3) || "—")}</td><td class="${ok ? "is-ok" : "is-ng"}">${ok ? `✓ あります${rev(n) != null ? `（保存した時の版 ${esc(String(rev(n)))}）` : ""}` : "⚠ ありません"}</td></tr>`;
      }).join("")}</table></div>` : "");
  }
  async function openWin(x, tab = "diff") {
    closeWin();
    const h = here(), cur = { columns: LC().layoutOf(h.target), sorts: F().capture().sorts || [] }, p = await plan(x);
    const s = std(), star = s && String(s.id) === String(x.id), a = applied()[h.target];
    const canStar = !star && !x.migrated && x.canEdit, canDel = !x.migrated && x.canEdit;
    const wrap = document.createElement("div"); wrap.className = "vw-modal";
    wrap.innerHTML = `<div class="vw-win" role="dialog" aria-modal="true" aria-label="見方を当てる前に"><div class="vw-wh"><b title="${esc(x.name)}">${esc(x.name)}</b>${star ? '<span class="vw-badge">★ 標準</span>' : ""}`
      + `<small>${SCOPE().icon(x.scope)}${esc(SCOPE().NAME[x.scope] || "")}${who(x) ? `・${esc(who(x))}` : ""}${x.updatedAt ? `・${esc(when(x.updatedAt))}` : ""}</small><span class="vw-sp"></span><button type="button" class="vw-x" data-vw-close aria-label="閉じる">×</button></div>`
      + `<div class="vw-cmp"><div><h5>いま（${esc(a ? a.name : "自分で直した")}）</h5>${chips(cur)}</div><span class="vw-arrow" aria-hidden="true">→</span><div><h5>${esc(x.name)}${star ? " ★" : ""}</h5>${chips(x.body, p.diff.conv.missing)}</div></div>`
      + `<div class="vw-tabs" role="tablist"><button type="button" role="tab" data-vw-tab="content" aria-selected="${tab === "content"}">中身</button><button type="button" role="tab" data-vw-tab="diff" aria-selected="${tab === "diff"}">当てると変わること</button></div>`
      + `<div class="vw-body" data-vw-body></div><p class="vw-safe">当てる前の見方は「自分の見方（当てる前）」として自分だけに残ります（元に戻すで戻せます）</p>`
      + `<div class="vw-wacts">${canStar ? '<button type="button" class="btn-ghost" data-vw-w="star">★ 標準にする</button>' : ""}${canDel ? `<button type="button" class="vw-del${star ? " is-std" : ""}" data-vw-w="del" title="${esc(star ? "この見方を消すと★標準が無くなります（押すと、何が起きるかを確かめてから消します）" : "この見方を消します（押すと確かめてから消します）")}">${star ? "★ 標準を消す…" : "消す…"}</button>` : ""}`
      + `<span class="vw-sp"></span><button type="button" class="pv-btn" data-vw-close>やめる</button><button type="button" class="btn-primary" data-vw-w="apply">当てる</button></div></div>`;
    document.body.append(wrap); S.win = wrap;
    const show = (t) => { wrap.querySelectorAll("[data-vw-tab]").forEach((b) => b.setAttribute("aria-selected", String(b.dataset.vwTab === t))); wrap.querySelector("[data-vw-body]").innerHTML = t === "diff" ? diffHtml(p) : contentHtml(x); };
    show(tab);
    S.winOff = TPA.dismissable(wrap.firstElementChild, () => closeWin());
    wrap.addEventListener("click", async (e) => {
      const t = e.target.closest("[data-vw-tab]"); if (t) { show(t.dataset.vwTab); return; }
      if (e.target.closest("[data-vw-close]")) { closeWin(); return; }
      const w = e.target.closest("[data-vw-w]"); if (!w) return;
      try {
        if (w.dataset.vwW === "apply") { closeWin(); await apply(x); }
        else if (w.dataset.vwW === "star") { await api("PUT", `/api/views/${x.id}`, { standard: true, base_rev: x.rev }); closeWin(); await load(); await refreshDiffers(); toast(`<b>「${esc(x.name)}」を★標準にしました</b>`); }
        else if (w.dataset.vwW === "del") askDel(wrap, x, star);
        else if (w.dataset.vwW === "delno") { wrap.querySelector(".vw-delask")?.remove(); wrap.querySelector(".vw-wacts").hidden = false; wrap.querySelector("[data-vw-w=del]")?.focus(); }
        else if (w.dataset.vwW === "delyes") { await api("DELETE", `/api/views/${x.id}?rev=${x.rev}`); closeWin(); await load(); await refreshDiffers(); toast(`<b>見方「${esc(x.name)}」を消しました</b>${star ? "<small>★標準は無くなりました</small>" : ""}`); }
      } catch (err) { toast(`<b>${esc(err.message)}</b>`, "is-ng"); }
    });
    wrap.querySelector("[data-vw-w=apply]").focus();
    return p;
  }
  /** 消す前の確かめ（版 3.130.0。採点「見方」〈program/docs/SCORING_RECORDS.md の行〉の built の勧め）: 前は★標準も薄い［消す］と OS の確かめの窓だけで、★が無くなる重みが見えなかった。
      窓の下の段を赤い確かめの段に替え、何が起きるか（★標準が無くなる・まだ直していない人に当たらない・いま当てている人の表示はそのまま）を言う。
      手は前と同じ 2 手（消す… → 消す）。初めの焦点は「やめる」。説明は文ごとに 1 行（版 3.130.0 の作った後の採点 b: 1 つの段落だと 1536・1280 で
      「人の表示はそのままです。」だけが 2 行目に回った） */
  function askDel(wrap, x, star) {
    const acts = wrap.querySelector(".vw-wacts"); if (!acts || wrap.querySelector(".vw-delask")) return;
    const what = star
      ? ["★標準が無くなります", ["まだこの表を直していない人と新しい PC には、どの見方も当たらなくなります。", "いま当てている人の表示はそのままです。"]]
      : [`${SCOPE().NAME[x.scope] || ""}の並びから消えます`, ["元に戻せません。", "いま当てている人の表示はそのままです。"]];
    acts.hidden = true;
    acts.insertAdjacentHTML("afterend", `<div class="vw-delask${star ? " is-std" : ""}" role="alertdialog" aria-label="見方を消す前に"><div class="vw-dq"><b>「${esc(x.name)}」を消すと、${esc(what[0])}</b><small>${what[1].map((t) => `<span class="vw-dl2">${esc(t)}</span>`).join("")}</small></div>`
      + `<button type="button" class="pv-btn" data-vw-w="delno">やめる</button><button type="button" class="btn-danger" data-vw-w="delyes">${star ? "★ 標準を消す" : "消す"}</button></div>`);
    wrap.querySelector("[data-vw-w=delno]").focus();
  }
  function closeWin() { if (S.winOff) S.winOff(); S.winOff = null; S.win?.remove(); S.win = null; }

  /* ---------------- いまの見方を置く（ダッシュボードの名前を付けて保存と同じ言葉と形） ---------------- */
  const PARTS = [["cols", "表示列"], ["calc", "計算列"], ["conv", "変換表の当て方"], ["rules", "読み替えルール"], ["sorts", "並べ替え・まとめ"]];
  const isConvCol = (l, c) => /conv\(/.test(String((l.formulas || {})[c] || ""));
  function openSave() {
    const h = here(), l = LC().layoutOf(h.target), cap = F().capture(), made = madeOf(l), conv = convOf(l), src = srcCols(h);
    const note = { cols: `${src.concat(made.filter((c) => !src.includes(c))).filter((c) => !(l.hidden || []).includes(c)).length} 列の並び・幅・表示名`,
      calc: short(made.filter((c) => !isConvCol(l, c)), 3) || "ありません", conv: short(conv, 3) || "ありません",
      rules: short(Object.keys(cap.rules || {}), 3) || "使っていません", sorts: (cap.sorts || []).length ? `${cap.sorts.length} 段` : "ありません" };
    const L = S.list || {}, ok = { me: !!L.login, all: !!L.canEditCommon, default: !!L.canEditDefault };
    const s0 = ok.all ? "all" : "me";
    const cards = SCOPE().ORDER.filter((k) => k !== "default" || ok.default).map((k) => `<label class="vw-sc${ok[k] ? "" : " is-off"}${k === s0 ? " is-on" : ""}" title="${ok[k] ? "" : k === "all" ? "全員（共有）に置けるのは、マスタを書ける権限の人だけです" : "ログイン ID が分かりません"}">`
      + `<input type="radio" name="vwScope" value="${k}"${k === s0 ? " checked" : ""}${ok[k] ? "" : " disabled"}><b>${SCOPE().icon(k)}${SCOPE().NAME[k]}</b><small><i>見える</i>${SCOPE().SCOPES[k].see}<br><i>直せる</i>${SCOPE().SCOPES[k].edit}</small></label>`).join("");
    const a = applied()[h.target];
    openPop(`<div class="vw-head"><b>いまの見方を置く</b><small>同じ置き場に同じ名前があれば上書きします</small></div>`
      + `<label class="vw-field"><span>名前</span><input type="text" id="vwName" maxlength="40" value="${esc(a ? a.name : "")}" placeholder="例: 品質の標準"></label>`
      + `<div class="vw-field"><span>入れる物</span><div class="vw-parts">${PARTS.map(([k, t]) => `<label class="vw-pt"><input type="checkbox" data-vw-part="${k}"${k === "cols" ? " checked disabled" : k === "sorts" && !(cap.sorts || []).length ? "" : " checked"}><b>${t}</b><small title="${esc(note[k])}">${esc(note[k])}</small></label>`).join("")}</div></div>`
      + `<div class="vw-field"><span>置き場</span><div class="vw-scopes">${cards}</div></div>`
      + `<label class="vw-pt vw-stdpt"><input type="checkbox" id="vwStd"><b>★ 標準にする</b><small>まだこの表を直していない人と、新しく入れた PC に当たります</small></label>`
      + `<p class="vw-msg" aria-live="polite" hidden></p><div class="vw-sacts"><button type="button" class="btn-ghost" data-vw-act="back">戻る</button><span class="vw-sp"></span><button type="button" class="btn-primary" data-vw-act="dosave" id="vwDoSave">保存</button></div>`);
    paintSave(); S.pop.querySelector("#vwName").focus();
  }
  function saveTarget() {
    const name = (S.pop.querySelector("#vwName").value || "").trim(), scope = (S.pop.querySelector("input[name=vwScope]:checked") || {}).value || "me";
    const same = S.list && S.list.items.find((x) => !x.migrated && x.scope === scope && x.name === name);
    return { name, scope, same };
  }
  function paintSave() {
    if (!S.pop) return;
    const b = S.pop.querySelector("#vwDoSave"); if (!b) return;
    const { name, scope, same } = saveTarget();
    S.pop.querySelectorAll(".vw-sc").forEach((l) => l.classList.toggle("is-on", !!l.querySelector("input:checked")));
    b.textContent = name ? `「${name}」〔${SCOPE().NAME[scope]}〕に${same ? "上書き保存" : "保存"}` : "保存"; b.disabled = !name;
    const st = S.pop.querySelector("#vwStd"); if (st && st.dataset.touched !== "1") st.checked = !!(same && same.standard);
  }
  async function doSave() {
    const h = here(), { name, scope, same } = saveTarget(); if (!name) return null;
    const want = Object.fromEntries([...S.pop.querySelectorAll("[data-vw-part]")].map((c) => [c.dataset.vwPart, c.checked]));
    const l = TPA.clone(LC().layoutOf(h.target)), cap = F().capture();
    Object.keys(l.formulas || {}).forEach((c) => { const cv = isConvCol(l, c); if ((cv && !want.conv) || (!cv && !want.calc)) { delete l.formulas[c]; delete (l.ruleCols || {})[c]; delete (l.builds || {})[c]; } });
    if (!want.rules) l.rules = {};
    const body = { columns: l };
    if (want.rules && cap.rules) body.rules = cap.rules;
    if (want.conv) { const rev = window.Conversions ? window.Conversions.revision() : null; const c = convOf(l).map((n) => ({ name: n, rev })); if (c.length) body.conv = c; }
    if (want.sorts) { if (cap.sorts) body.sorts = cap.sorts; if (cap.arrange) body.arrange = cap.arrange; }
    const standard = S.pop.querySelector("#vwStd").checked;
    const done = same ? await api("PUT", `/api/views/${same.id}`, { body, standard, base_rev: same.rev }) : await api("POST", "/api/views", { name, scope, target: h.target, body, standard });
    const all = applied(); all[h.target] = { id: done.id, rev: done.rev, name: done.name }; TPA.local.set(KEY.applied, all);
    closePop(); await load(); await refreshDiffers();
    toast(`<b>「${esc(name)}」〔${esc(SCOPE().NAME[scope])}〕に保存しました</b>${standard ? "<small>★ 標準</small>" : ""}`);
    return done;
  }

  /* ---------------- 入口 ---------------- */
  function mount() {
    const col = $("#llColBtn"); if (!col || $("#llViewsBtn")) return;
    btn = Object.assign(document.createElement("button"), { id: "llViewsBtn", type: "button", className: "vw-entry" });
    btn.setAttribute("aria-haspopup", "dialog"); btn.setAttribute("aria-expanded", "false"); btn.setAttribute("aria-controls", "llViewsPanel");
    col.after(btn);
    // 前の「書式 ▾」「表示の設定 ▾」は道具の行から外し、見方の面の下の段に出す（閉じている間は見えない置き場）
    ["#llFormatBtn", "#llProfileBtn"].forEach((s) => { const b = $(s); if (b) park().append(b); });
    btn.onclick = async () => {
      if (S.pop) { closePop(); return; }
      openPop();
      if (!S.list) { try { await load(); S.err = ""; } catch (e) { S.err = errOf(e); paint(); if (S.pop) openPop(); return; } if (S.pop) openPop(); }
    };
    paint();
  }
  // 一覧の入口と同じ時に（lotlist.js が LotListFormats.mount・refresh を呼ぶ）
  const base = window.LotListFormats;
  window.LotListFormats = { ...base, mount: () => { base.mount(); mount(); refresh(); }, refresh: async () => { await base.refresh(); await refresh(); } };
  window.LotListViews = { mount, refresh, open: () => btn && btn.click(), close: () => { closePop(); closeWin(); }, plan, load, list: () => S.list, std,
    apply: (id) => apply(byId(id)), undo, openWin: (id, tab) => openWin(byId(id), tab), openSave, doSave, differs: () => S.differs };
})();
