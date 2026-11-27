// 改良依頼 8（2026-11-27。利用者の原文「品質のタブに入っているデータは標準的な汎用ルール内の仕組みで表示されていないので、他のタブのような
// 多段の作りにできません。品質関係データを集めたいので、品質タブの中に今回の品質データが入っている形にしたいです。カスタムできる範囲に
// 納められるように汎用の仕組みに納められるよう改良してください。」）の案（回 1。決まり 2026-10-17・合格点 80・最大 3 回）。
//
// 撮る場面（ui-harness.mjs の状態 qt-add 〜 qt-off）: 品質関係のデータ元 2 つ（クレーム台帳・検査成績。役割 品質・グループ「品質」。ファイルは無い作り物）を足し、
//   qt-add（データ元の表）→ qt-tabs（見出しの「品質」）→ qt-card（「品質」のグループの札「クレーム台帳」）→ qt-src（データ元の表を頭へ送った所）
//   → qt-menu（品質データの行を右クリック）→ qt-edit（品質データの欄の「名前とタブ」）→（今だけ）qt-manual（今の形で品質を手で「品質」へ入れた所）。
//
//   bash 撮る: TPA_UI_EXE=…/desktop/target/debug/examples/ui_serve TPA_UI_PROGRAM=…/program node program/tools/ui-variants.mjs 出力 \
//     program/tools/ui-proposals/2026-11-qualitytab.mjs --from qt-add --states qt-add,qt-tabs,qt-card,qt-src,qt-menu,qt-edit   （--view 1536x864・--view 1280x720 でも）
//
// どの案も中身は同じ（2026-11-qualitytab.json の common_build）: 品質データ（キー lot）を、既定でグループ「品質」に入れる（移す前の形からは 1 度だけ移す）。
//   品質データのキー lot・画面 list・覚えの範囲（表の名前そのまま・lotlist:<表>）・ダッシュボードの source "lot"・タブの権限のキー lot は替えない
//   （替えると前の版の表示列・書式・スライサー・色付け・パネルの参照が離れる）。見出しのタブ「品質」はグループ「品質」のタブになり、置き場（2 番目）と Alt＋1 を引き継ぐ。
//   データ元の名前は「品質データ」（グループの名前と同じ「品質」にしない。前の版で名前を変えた人の名前はそのまま）。
//   案の画面では、窓の答え GET /api/sources を頁の中で直して、品質データをグループ「品質」の頭に入れて返す（窓・保存は変えない）。
//   案ごとに違うのは、グループの持ち方（行の値だけ／グループの行）・見出しの見せ方（札の段／2 段の見出し）・データ元の表の見せ方・特別な働きの見せ方・移すときの流れ。

/* ------------------------------------------------------------------ 共通の部品（頁の中で動く。window.QT） */
function lib(cfg) {
  if (window.QT) return;
  const Q = (window.QT = { cfg });
  const G = "品質";
  Q.esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
  Q.keep = (fn, ms = 150) => { const t = () => { try { fn(); } catch (e) { console.warn("案:", e.message); } }; t(); setInterval(t, ms); };
  Q.LIST_ICON = '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2 3.5h12M2 8h12M2 12.5h8"/></svg>';
  /* 窓の答えを直す: 品質データをグループ「品質」の頭へ（作るときは窓が移した形を返す） */
  const of = window.fetch.bind(window);
  window.fetch = async (u, o) => {
    const url = typeof u === "string" ? u : (u && u.url) || "";
    const method = ((o && o.method) || "GET").toUpperCase();
    if (method !== "GET" || !/^\/api\/sources(\?|$)/.test(url)) return of(u, o);
    const r = await of(u, o);
    const d = await r.clone().json().catch(() => null);
    if (!d || !d.items) return r;
    const lot = d.items.find((x) => x.key === "lot");
    if (!lot) return r;
    lot.group = G; lot.groupSet = G; lot.name = cfg.lotName || "品質データ";
    const rest = d.items.filter((x) => x !== lot && x.group === G), others = d.items.filter((x) => x !== lot && x.group !== G);
    d.items = [lot, ...rest, ...others];
    return new Response(JSON.stringify(d), { status: 200, headers: { "Content-Type": "application/json" } });
  };
  /* 見出し: グループ「品質」のタブを前の「品質」の置き場（ダッシュボードの次）へ・Alt＋1 */
  Q.keep(() => {
    const t = document.querySelector('.screen-tabs .screen-tab[data-screen="grp:品質"]'), dash = document.getElementById("tabDash");
    if (!t || !dash) return;
    if (dash.nextElementSibling !== t && !t.hidden) dash.after(t);
    if (!t.dataset.qtTitle) { t.dataset.qtTitle = "1"; t.title = "品質（品質データ・クレーム台帳・検査成績）。中の札で切り替えます（Alt+1）"; }
    if (cfg.listIcon) { const svg = t.querySelector("svg"); if (svg && !svg.dataset.qt) { svg.outerHTML = Q.LIST_ICON.replace("<svg", '<svg data-qt="1"'); } }
    if (cfg.noCur) t.querySelector(".tab-cur")?.remove();
    if (cfg.after) cfg.after(t);
  });
  /* データ元の表: グループ「品質」を前の品質の置き場（表の頭）へ（作るときは窓の並びのとおり。master-sources.js の grouped がグループなしを頭にする所を、並びの順に） */
  Q.keep(() => {
    const heads = [...document.querySelectorAll("#masterSettings tr.sr-gh[data-group]")], q = heads.find((h) => h.dataset.group === G);
    if (!q || heads[0] === q) return;
    const rows = [q];
    for (let n = q.nextElementSibling; n && !n.classList.contains("sr-gh"); n = n.nextElementSibling) rows.push(n);
    rows.forEach((r) => heads[0].before(r));
  });
  /* 品質データの欄の説明（前の「アプリの決まったタブなので、外せません」）を、グループの中の札の言い方に */
  Q.keep(() => {
    const p = [...document.querySelectorAll("#masterSettings .sr-card.is-open .ps-hint, #masterSettings .sr-card.is-open small, #masterSettings .sr-card.is-open p")].find((x) => /アプリの決まったタブなので/.test(x.textContent) && !x.children.length);
    if (p) p.textContent = "品質データは消せません。グループ（既定は「品質」）・並び・名前・タブを出す人は、ほかのデータ元と同じに変えられます。";
  });
}

/* 案の頁に当てる文（lib と案ごとの続きを 1 つの文に） */
const run = (cfg, more = "") => ["script", `(${lib})({ ${cfg} }); (() => { const Q = window.QT; ${more} })();`];

/* ------------------------------------------------------------------ 案ごとの続き */

// B: グループを 1 つの行に（グループの設定: 名前・印・代表・見出しの置き場・権限）
const B_MORE = `
  Q.keep(() => {
    /* 札の段: 代表（★）の札が頭。グループの見出しの字は「品質」の印つき */
    const bar = document.getElementById("llEquipBar");
    if (bar && bar.dataset.kind === "grp") {
      const lab = bar.querySelector(".eq-lab");
      if (lab && lab.textContent === "品質" && !lab.dataset.qt) { lab.dataset.qt = "1"; lab.innerHTML = Q.LIST_ICON.replace("<svg", '<svg class="qt-ico"') + "品質"; }
      const c = bar.querySelector('.eq-chip[data-equip="list"]');
      if (c && !c.querySelector(".qt-star")) c.insertAdjacentHTML("afterbegin", '<span class="qt-star" title="代表: グループのタブを押すと最初に開く">★</span>');
    }
    /* データ元の表: グループの見出しに 印・代表・置き場・グループの設定… */
    document.querySelectorAll('#masterSettings tr.sr-gh[data-group]').forEach((h) => {
      const g = h.dataset.group; if (!g || h.querySelector(".qt-gset")) return;
      const td = h.querySelector("td"), b = td.querySelector("b");
      const rep = g === "品質" ? "品質データ" : (document.querySelector('#masterSettings tr.sr-row[data-group="' + g + '"] .sr-nm b') || {}).textContent || "";
      if (b && g === "品質") b.insertAdjacentHTML("beforebegin", Q.LIST_ICON.replace("<svg", '<svg class="qt-ico"'));
      b?.nextElementSibling?.insertAdjacentHTML("afterend", '<span class="qt-gmeta">代表 <b>★ ' + Q.esc(rep) + '</b>' + (g === "品質" ? '・見出しの 2 番目（Alt+1）' : '') + '</span>');
      td.querySelector('[data-sr-rename]')?.insertAdjacentHTML("beforebegin", '<button type="button" class="sr-gren qt-gset">グループの設定…</button>');
    });
    /* 品質データの欄: グループの札の下に 代表 */
    const f = document.querySelector('#masterSettings .sr-card.is-open .sr-gfield');
    if (f && !document.querySelector(".qt-repline")) f.insertAdjacentHTML("afterend", '<div class="qt-repline"><input type="checkbox" checked aria-label="代表"><span>このグループの代表にする（見出しの「品質」のタブを押すと最初に開く・★）</span></div>');
  });`;
const B_CSS = `
  .qt-star{color:#c98a12;margin-right:5px;font-size:12px}
  .eq-lab .qt-ico,.sr-gh .qt-ico{width:13px;height:13px;margin-right:5px;vertical-align:-2px;fill:none;stroke:currentColor;stroke-width:1.6;stroke-linecap:round}
  .qt-gmeta{margin-left:12px;font-size:12px;color:var(--muted)} .qt-gmeta b{color:var(--ink);font-weight:700}
  .qt-repline{display:flex;flex-direction:row;align-items:center;justify-content:flex-start;gap:8px;margin-top:10px;font-size:12.5px;color:var(--ink)} .qt-repline input{margin:0}`;

// C: 2 段の見出し（グループのタブの下の札の段を、見出しの帯から続くタブの段に。どのグループも同じ）
const C_CSS = `
  .ll-screen:has(#llEquipBar[data-kind="grp"]:not([hidden])){padding-top:0}
  .ll-screen:has(#llEquipBar[data-kind="grp"]:not([hidden])) .ll-panel{border-top-left-radius:0;border-top-right-radius:0}
  body:has(#lotListScreen:not(.hidden) #llEquipBar[data-kind="grp"]:not([hidden])) .screen-tabs .screen-tab[aria-selected="true"]{background:#2b5568!important;color:#fff!important}
  #llEquipBar[data-kind="grp"]{background:#2b5568;border-bottom:0;padding:6px 16px 0;margin:0}
  #llEquipBar[data-kind="grp"] .eq-lab{display:none}
  #llEquipBar[data-kind="grp"] .eq-chip{color:#d9e6ec;height:32px}
  #llEquipBar[data-kind="grp"] .eq-chip:hover{background:rgba(255,255,255,.14);color:#fff}
  #llEquipBar[data-kind="grp"] .eq-chip[aria-selected="true"]{background:var(--bg,#f2f5f7);color:var(--ink);box-shadow:none;border-color:transparent;height:33px}
  #llEquipBar[data-kind="grp"] .eq-manage{background:transparent;color:#e6eef2;border-color:rgba(255,255,255,.35)}
  #llEquipBar[data-kind="grp"] .eq-more{background:transparent;color:#fff;border-color:rgba(255,255,255,.4)}`;

// D: データ元の表を、グループごとの枠で（枠の頭に 見出しのタブの置き場・＋ ここに足す。品質の枠がいちばん上）
const D_MORE = `
  Q.keep(() => {
    document.querySelectorAll('#masterSettings tr.sr-gh[data-group]').forEach((h) => {
      const g = h.dataset.group; if (h.querySelector(".qt-dadd")) return;
      const td = h.querySelector("td"), small = td.querySelector("small");
      if (g) small?.insertAdjacentHTML("afterend", '<span class="qt-tabpos" title="見出しのタブ「' + Q.esc(g) + '」' + (g === "品質" ? '（2 番目・Alt+1）' : '') + '">タブ「' + Q.esc(g) + '」' + (g === "品質" ? '・Alt+1' : '') + '</span>');
      td.querySelector(".sr-gall")?.insertAdjacentHTML("beforebegin", '<button type="button" class="sr-gren qt-dadd" title="このグループに入れてデータ元を足す">＋ ここに足す</button>');
      if (!td.querySelector(".sr-gall")) td.insertAdjacentHTML("beforeend", '<button type="button" class="sr-gren qt-dadd" title="このグループに入れてデータ元を足す">＋ ここに足す</button>');
    });
  });`;
const D_CSS = `
  #masterSettings tr.sr-gh[data-group]:not([data-group=""]) td{background:#e4eef2;border-top:10px solid var(--surface,#fff);box-shadow:inset 4px 0 0 #2f7f8a}
  #masterSettings tr.sr-gh[data-group="品質"] td{border-top:0}
  #masterSettings tr.sr-row[data-group]:not([data-group=""]) td:first-child{box-shadow:inset 4px 0 0 #2f7f8a}
  #masterSettings tr.sr-row[data-group]:not([data-group=""]) td{background:#f7fafb}
  .qt-tabpos{margin-left:10px;padding:1px 8px;border-radius:9px;background:#fff;border:1px solid #b8ccd4;font-size:12px;color:#24505e}
  .qt-dadd{margin-left:6px}`;

// E: 品質データの特別な働きを「働き」の札に（どのデータ元でも同じ欄で入れる・外す。品質データは今の働きが入った形）
const E_MORE = `
  const CAPS = [["lotdsp", "LotDsp の接続"], ["lens", "虫眼鏡（LotDsp で開く）"], ["calc", "ロット番号で計算へ取り込む"], ["density", "比重を計算へ渡す"]];
  Q.keep(() => {
    const bar = document.getElementById("llEquipBar");
    const c = bar && bar.dataset.kind === "grp" && bar.querySelector('.eq-chip[data-equip="list"]');
    if (c && !c.querySelector(".qt-cap")) c.insertAdjacentHTML("beforeend", '<span class="qt-cap" title="品質データの働き: LotDsp の接続・虫眼鏡・計算へ取り込む">LotDsp</span>');
    document.querySelectorAll('#masterSettings tr.sr-row[data-key] .sr-jc').forEach((td) => {
      const k = td.closest("tr").dataset.key; if (td.querySelector(".qt-caps") || k !== "lot") return;
      td.insertAdjacentHTML("afterbegin", '<span class="qt-caps"><i>LotDsp</i><i>虫眼鏡</i><i>計算へ</i></span>');
    });
    const acc = document.querySelector('#masterSettings .sr-card.is-open .sr-acc');
    if (acc && !acc.querySelector(".qt-capsec") && document.querySelector('#masterSettings .sr-card.is-open [data-sr-sec="lot"]')) {
      const isLot = !!document.querySelector('#masterSettings .sr-card.is-open [data-sr-sec="conn"]') && /LotDsp|lot_list|SIKADEF/.test(acc.textContent);
      acc.insertAdjacentHTML("beforeend", '<section class="qt-capsec"><div class="qt-capsh"><span class="qt-car">▾</span><b>働き</b><span class="qt-capsum">'
        + CAPS.map(([, n]) => Q.esc(n)).join("・") + '</span></div><div class="qt-capbox">' + CAPS.map(([k, n]) => '<span class="qt-capi"><input type="checkbox" checked disabled aria-label="' + Q.esc(n) + '"><span>' + Q.esc(n) + '</span></span>').join("")
        + '<small>ロット番号の列のあるデータ元なら、どれにも入れられます（LotDsp の接続は品質データだけ）</small></div></section>');
    }
  });`;
const E_CSS = `
  .qt-cap{margin-left:6px;padding:0 6px;border-radius:8px;background:#e3eef6;color:#1f4f7a;font-size:11px;font-weight:700;vertical-align:1px}
  .qt-caps{display:inline-flex;gap:4px;margin-right:8px} .qt-caps i{font-style:normal;padding:1px 7px;border-radius:9px;background:#e3eef6;color:#1f4f7a;font-size:11.5px;font-weight:700}
  .qt-capsec{border-top:1px solid var(--line)} .qt-capsh{display:flex;align-items:center;gap:12px;padding:9px 14px;font-size:13.5px}
  .qt-capsh .qt-car{color:var(--h-input);font-size:11px;width:12px} .qt-capsh b{min-width:105px} .qt-capsum{color:var(--muted);font-size:13px}
  .qt-capsec .qt-capbox{display:flex;flex-wrap:wrap;gap:6px 18px;padding:8px 12px 10px 30px;font-size:12.5px}
  .qt-capi{display:inline-flex;flex-direction:row;align-items:center;gap:6px} .qt-capi input{margin:0}
  .qt-capsec .qt-capbox small{flex-basis:100%;color:var(--muted)}`;

// F: 移したことを 1 度だけ知らせる（見出しのタブの中の帯。品質関係のデータ元を足す・元の形に戻す）。右クリックに「グループから出す（決まったタブに戻す）」
const F_MORE = `
  Q.keep(() => {
    const bar = document.getElementById("llEquipBar");
    if (bar && bar.dataset.kind === "grp" && bar.querySelector('.eq-chip[data-equip="list"]') && !document.getElementById("qtNote")) {
      bar.insertAdjacentHTML("afterend", '<div id="qtNote" class="qt-note" role="status"><b>「品質」のタブを、ほかと同じグループのタブにしました。</b>'
        + '<span title="品質データはその中の 1 つです（表示列・書式・スライサー・ダッシュボードはそのまま）。品質関係のデータ元を足すと、ここに札で並びます。">品質データはその中の 1 つです（表示列・書式・ダッシュボードはそのまま）。</span>'
        + '<button type="button" class="pz-btn">＋ データ元を足す…</button><button type="button" class="qt-link">元の形に戻す</button><button type="button" class="qt-x" aria-label="閉じる">×</button></div>');
    }
    const m = document.querySelector(".tpa-menu");
    if (m && /品質データ/.test(m.textContent) && !m.querySelector(".qt-out")) {
      const none = [...m.querySelectorAll("button")].find((b) => b.textContent.trim() === "グループなし");
      if (none) none.insertAdjacentHTML("afterend", '<div class="qt-out">グループなしへ移すと、見出しに決まったタブ「品質データ」が戻ります</div>');
    }
  });`;
const F_CSS = `
  .qt-note{display:flex;align-items:center;flex-wrap:wrap;gap:6px 12px;margin:0;padding:8px 16px;background:#eef6ee;border-bottom:1px solid #c9dfc9;font-size:13px;color:#24402a}
  .qt-note{flex-wrap:nowrap;white-space:nowrap} .qt-note b{flex:none} .qt-note span{color:#3d5a42;flex:1 1 auto;min-width:0;overflow:hidden;text-overflow:ellipsis} .qt-note .pz-btn{flex:none} .qt-note .qt-link,.qt-note .qt-x{flex:none}
  .qt-link{border:0;background:none;color:#1f5f8b;text-decoration:underline;font:inherit;cursor:pointer} .qt-x{border:0;background:none;font-size:16px;color:#567;cursor:pointer}
  .qt-out{padding:0 14px 6px 40px;font-size:11.5px;color:var(--muted)}`;

export const PROPOSALS = [
  { key: "A", name: "既定のグループ「品質」に入れるだけ（今の札の段のまま）", css: "", ops: [run(`lotName: "品質データ"`)] },
  { key: "B", name: "グループを 1 つの行に（印・代表★・置き場・グループの設定）", css: B_CSS, ops: [run(`lotName: "品質データ", listIcon: true, noCur: true`, B_MORE)] },
  { key: "C", name: "2 段の見出し（グループの札を見出しから続くタブの段に）", css: C_CSS, ops: [run(`lotName: "品質データ", listIcon: true, noCur: true`)] },
  { key: "D", name: "データ元の表をグループの枠に（枠の頭にタブの札・＋ ここに足す）", css: D_CSS, ops: [run(`lotName: "品質データ"`, D_MORE)] },
  { key: "E", name: "特別な働きを「働き」の札に（どのデータ元でも同じ欄）", css: E_CSS, ops: [run(`lotName: "品質データ"`, E_MORE)] },
  { key: "F", name: "移したことを 1 度だけ知らせる帯（足す・元に戻す）", css: F_CSS, ops: [run(`lotName: "品質データ"`, F_MORE)] },
];
