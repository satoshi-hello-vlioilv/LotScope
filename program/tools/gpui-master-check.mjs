// 評価関数（開発用。版 3.229.0。GPUI 移し 段 G7）: GPUI のマスタ管理の見せる値を、今の Web の画面の DOM の字と突き合わせる。
//   node program/tools/gpui-master-check.mjs [大きさ…] [--bless] [--only 字1|字2] [--web-shots フォルダ]
// 前に組んでおく物: cd desktop && cargo build --example ui_serve && cargo build -p lotscope-ui --example vm_dump（TPA_VM_DUMP で替えられる）
//
// 筋書きの表 program/tests/fixtures/gpui_master_acts.json の筋書きごとに、両方の画面で同じ所を押し・打ち、押した後の字を大きさごとに比べる（流れは gpui-acts.mjs）:
// 1. 置き場の帯（手元のみ・共有・確かめ中・届かない・版と最終更新・読めない行の数と一覧）・左の頁の並びと札
// 2. 一覧（見出し・件数・全部の行の字・選んだ行・閲覧のみ）・右の詳細（題・欄の名と値と言い添え・必須・押せるボタン・知らせ・競合の見比べ・誤り）
// 3. データ元（版 3.230.0）: グループと行・行のメニュー・そのほかの接続・直す欄の 5 つの段（要約・欄・言い添え・知らせ）・結合（鍵・方式ごとの行の数・持ってくる列・
//    当たった数の字）・実績の設備（直すこと・数・行）・場所を選ぶ窓。写した時刻・更新の時刻・一時フォルダ・場面のポートは場面ごとに違うので、印に替えて比べる
// 4. 勤務体系・設備グループ（版 3.231.0）: 一覧・欄の値・設備の札（入切・ルール・除く・説明）・24 時間の帯の位置・すき間と重なりの言葉・ルールごとの当たる設備・知らせ
// 5. アクセス権限の「見出しのタブ」（版 3.232.0）: 人の札・グループごとの升（全部 ✓／✕ n）・区分の升・人ごとの例外の札とメニュー・探す・絞る・畳む・まとめの数・知らせ
// 6. 変換表（版 3.233.0）: 一覧（当て方ごと・同梱のままかの札）・当て方と足す列・入力と当てる列（列のあるデータの印）・判定の行の札・条件を直す欄・試した答えと当たった行・
//    当てる列を選ぶ面（データごとの列と値の例）・取り込む前の違い・知らせ
// 7. アプリの配布（版 3.237.0）: 置き場と「いつ確かめたか」・全員のマスタの置き場・流れの 3 段・渡すアドレス・版の行と手・置いている進み・置き場を変える欄と変えた後の形・知らせ
// 8. 確かめの窓（保存していない変更・削除・読めない行を消す）・押せる物の形の崩れ（vm_dump の layout）
// 9. 焼いた答え program/tests/fixtures/gpui_vm_master.json（--bless で、Web と合ったときだけ書く。G8 で Web の画面を消しても残る）
// 保存・削除は場面の作り物の答え（answer:）で流す（場面のマスタは書き換えない）。全部合えば終了コード 0
import os from "node:os";
import { runActs } from "./gpui-acts.mjs";

/** 押す所の名前（GPUI の probe の名）→ 今の画面の CSS */
const sel = (name) => {
  const [, k, v] = name.match(/^([^=]*)=?(.*)$/s), [i, a, b] = v.split("."), BOX = "#masterSettings";
  const field = () => (i === "c" ? `[data-sr-conn="${a}"]` : i !== "j" ? `[data-sr="${v}"]`
    : a === "0" && b === "with" ? '[data-jn-i="0"] [data-jn-with]' : "");
  // 勤務体系・設備グループ（左で選び右で直す頁）: pf は欄（name・set・note・find・seg.番号.項・rule.番号〈.op〉）、pa は行の印、pq は設備の札
  const put = { name: "#shName:visible,#egName:visible,#cvName:visible", set: "#egSet", note: "#egNote", find: "#egSearch", seg: `.sh-seg[data-i="${a}"] .sh-${b}`, rule: `.eg-rule[data-i="${a}"] [data-eg-r${b === "op" ? "op" : "v"}]` }[i];
  // 変換表（直す頁の欄は pf・条件のセルは cvCell=行.入力・行と条件の印は pa）
  const cv = { col: "#cvCol", other: "#cvOther", mode: "#cvMode", place: "#cvPlace", else: "#cvOtherKind", out: `[data-cv-out="${a}"]`, try: `[data-cv-try="${a}"]`, in: `[data-cv-${{ name: "iname", type: "itype", cols: "cols" }[b]}="${a}"]`,
    t: `[data-cv-t${{ op: "op", v: "v", min: "min", max: "max" }[b]}="${a}"]` }[i];
  const page = {
    pf: k === "pf" && cv, pa: { ...Object.fromEntries(["up", "down", "del"].map((x) => [x, `[data-cv-${x === "del" ? "rdel" : x}="${a}"],${BOX} .sh-seg[data-i="${a}"] [data-sh="${x}"]`])), idel: `[data-cv-idel="${a}"]`, tdel: `[data-cv-tdel="${a}"]` }[i],
    cvCell: `tr[data-r="${i}"] td.cv-cond:nth-child(${+a + 3}) button`, cvInc: `[data-cv-t${a}inc="${i}"]`, cvInput: "[data-cv-iadd]", cvOr: "[data-cv-tadd]", cvAny: "[data-cv-tany]", cvShut: "[data-cv-close]",
    cvExport: "[data-cv-export]", cvImport: "[data-cv-import]", cvTake: "[data-cv-impgo]", cvTakeStd: "[data-cv-impstd]", cvTakeNo: "[data-cv-impno]", cvTMenu: "[data-cv-tmenu]", cvHist: "[data-cvb-hist]", cvHistOne: "[data-cvb-th]",
  }[k];
  if (page) return `${BOX} ${page}`;
  const pop = { pf: { cols: "[data-cp-q]", own: "[data-cp-own]" }[v], cvOwn: "[data-cp-add]", cvColsShut: "[data-cp-close]", cvUp: `[data-cp-up="${v}"]`, cvOff: `[data-cp-drop="${v}"]`, cvCol: `section:has(h5:has-text("${{ lot: "品質データ" }[v.split("|")[0]]}")) [data-cp-col="${v.split("|")[1]}"]` }[k];
  if (pop) return `.cv-colpop ${pop}`;
  const hist = {
    cvhPt: /^\d+$/.test(v) ? `.cvh-list .cvh-pt >> nth=${v}` : `[data-cvh-pt="${v}"]`, cvhPick: `[data-cvh-pick="${v}"]`, cvhRows: `[data-cvb-diff="${v}"]`, cvhGo: "[data-cvh-go]", cvhGoAll: "[data-cvh-goall]", cvhUndo: "[data-cvh-undo]", cvhAll: "[data-cvh-all]",
    cvhKeep: '[data-cvh-mk="all"]', cvhKeepOne: '[data-cvh-mk="one"]', cvhKeepName: "[data-cvh-mkname]", cvhKeepPick: '[data-cvh-mk="pick"]', cvhStdNow: "[data-cvh-stdnow]", cvhStdPre: "[data-cvb-bundled]", cvhStdYes: "[data-cvh-std]", cvhStdNo: "[data-cvh-stdno]",
  }[k];
  if (hist) return `.cvh-dlg ${hist}`;
  // 利用状況: 一覧の押す所（pzs 許可・pzu 更新／取り消す・pzh 履歴・pzf 記録を消す）は PC の印で指す
  const by = (act) => `${BOX} ${act}[data-key="${v}"]`;
  const pz = {
    pzv: `[data-view="${v}"]`, pzc: `[data-f="${v}"]`, pzt: `[data-sort="${v}"]`, pzGo: ".pz-go", pzh: `[data-hist="${v}"]`, pzAll: "#pzAll", pzMore: "#pzMore", pzDays: "#pzDays", pzDaysSave: "#pzDaysSave", pzPrune: "#pzPrune",
  }[k] || { pzs: ".pz-sw", pzu: '.pz-line [data-pz]', pzf: '[data-pz="forget"]' }[k];
  if (pz) return ["pzs", "pzu", "pzf"].includes(k) ? by(pz) : `${BOX} ${pz}`;
  const ask = { pzWay: `.pz-opt [value="${v}"]`, pzReason: "#pzReason", pzNo: "[data-no]", pzYes: "[data-go]" }[k];
  if (ask) return `.pz-pop ${ask}`;
  // マスタの置き場
  const sp = { spParent: "#mpParent", spName: "#mpName", spPick: "#mpForm .pp-open", spGo: "#mpGo", spFollow: '[data-pin="follow"]', spPublish: '[data-pin="publish"]', spChip: `.pp-chip[data-i="${v}"]` }[k];
  if (sp) return `${BOX} ${sp}`;
  // アプリの配布
  const rl = { rlChange: "#dzPlaceBtn", rlZip: "#dzZip", rlCopyPath: "#dzCopy", rlGive: `[data-dist="${v}"]`, rlDel: `[data-remove="${v}"]`, rlPush: "[data-rec-on],#masterSettings [data-rec-off]",
    rlParent: "#dzPlParent", rlName: "#dzPlName", rlPick: "#dzPlaceBox .pp-open", rlGo: "#dzPlGo", rlCopy: "#dzPlCopy", rlChip: `#dzPlaceBox .pp-chip[data-i="${v}"]` }[k];
  if (rl) return `${BOX} ${rl}`;
  const src = {
    pk: `[data-sh-pick="${v}"],${BOX} [data-eg-pick="${v}"],${BOX} [data-cv-pick="${v}"]`, pkNewIn: `[data-eg-newin="${v}"]`, pkTmpl: `[data-sh-tmpl="${v}"]`, pq: `[data-sh-eq="${v}"],${BOX} [data-eg-eq="${v}"]`, pa: i === "rdel" ? `[data-eg-rdel="${a}"]` : `.sh-seg[data-i="${a}"] [data-sh="${i}"]`,
    pf: k === "pf" && put.replace(/,/g, `,${BOX} `), pkNew: `[data-sh-new],${BOX} [data-eg-new],${BOX} [data-cv-new]`, pkAdd: `[data-sh-add],${BOX} [data-cv-radd]`, pkRule: "[data-eg-radd]", pkDel: `[data-sh-delete],${BOX} [data-eg-delete]`, pkSave: `[data-sh-save],${BOX} [data-eg-save],${BOX} [data-cv-save]`,
    srFold: `[data-sr-fold="${v}"]`, srRename: `[data-sr-rename="${v}"]`, srInto: `[data-sr-gadd="${v}"]`, sr: `tr[data-key="${v}"]`, srEdit: `[data-sr-edit="${v}"]`, srName: ".sr-ask input", srNameOk: ".sr-ask .btn-primary",
    othEdit: `.sr-edit[data-oth-open="${v}"]`, othField: "[data-oth]", othCheck: "[data-oth-check]", othClose: "[data-oth-close]", srSec: `[data-sr-sec="${v}"]`, srf: k === "srf" && field(), srPick: k === "srPick" && `.pp-row:has(${field()}) .pp-open`,
    srGroupNew: "[data-sr-gnew]", srGroupName: "[data-sr-gname]", srGroupTo: `[data-sr-gpick="${v}"]`, srCheck: "[data-sr-check]", srSave: "[data-sr-save]", srClose: "[data-sr-close]",
    jnAdd: "[data-jn-add]", jnDel: `[data-jn-i="${i}"] [data-jn-del]`, jnHow: `[data-jn-i="${i}"] [data-jn-how="${a}"]`, jnKeyDel: `[data-jn-i="${i}"] [data-jn-key="${a}"] [data-jn-delkey]`,
  }[k];
  if (src) return `${BOX} ${src}`;
  // 見出しのタブ: tc は升（タブ|区分）・tg はグループの升（グループ|区分）・tx は例外（タブ|人の行。+ は「＋ 例外」）
  const cut = v.lastIndexOf("|"), [l, rr] = [v.slice(0, cut), v.slice(cut + 1)];
  const ta = { tp: `[data-ta-person="${v}"]`, tf: `[data-ta-fold="${v}"]`, tc: `[data-ta-cell="${l}"][data-role="${rr}"]`, tg: `[data-ta-gall="${l}"][data-role="${rr}"]`, tx: rr === "+" ? `[data-ta-add="${l}"]` : `[data-ta-ex="${l}"][data-row="${rr}"]` }[k];
  if (ta) return `${BOX} ${ta}`;
  return {
    menu: `.tpa-menu button:not([disabled]):has-text(${JSON.stringify(v)})`, tab: `.screen-tabs [data-screen="${v}"]`, "ll-src-manage": ".eq-manage[data-ll-settings]:visible", "ll-src-add": "[data-ll-addsrc]:visible", "ll-src-join": "[data-ll-ingroup]:visible", "ll-src-new": '.tpa-menu button:has-text("新しいグループ")', "ll-src-open": "#mstOpenSources",
    masterSearch: "#masterSearch:visible,#srSearch:visible,#taSearch:visible", ppUp: ".pp-dlg .pp-up", ppRow: `.pp-dlg .pp-row-i:has(.pp-nm:text-is("${v}"))`, ppGo: ".pp-dlg .pp-go",
    mta: `.ta-seg [data-ta-mode="${v}"]`, mt: `#masterTabs [data-tab="${v}"]`, mr: `#masterBody tr[data-id="${v}"]`, mf: `#masterFormBody [data-field="${v}"]`, us: `.us-card [data-us="${v}"]`, skipNote: "#masterPlace .tpa-skip",
    skipDel: `.tpa-skipmenu button[role=menuitem]:not([disabled]) >> nth=${v}`, skipNo: ".tpa-confirm [data-act=no]", skipYes: ".tpa-confirm [data-act=ok]",
  }[k] || `#${k}`;
};

/** 今の画面の字（GPUI の view/master.rs の shown と同じ形） */
const webOf = (page) => page.evaluate(() => {
  const $ = (s, r = document) => r.querySelector(s), all = (s, r = document) => [...r.querySelectorAll(s)], t = (e) => (e ? e.textContent.trim() : "");
  const shown = (e) => !!e && !e.hidden && !e.classList.contains("hidden") && e.getClientRects().length > 0, own = (e) => t(e.firstChild);
  if (!shown($("#masterOverlay"))) return null;
  const note = $("#masterFormNotice"), skip = $("#masterPlace .tpa-skip"), menu = $(".tpa-skipmenu"), rows = all("#masterBody tr[data-id]"), us = $(".us-card"), del = $("#masterDeleteOverlay"), box = $(".tpa-confirm");
  const cells = (r) => [...r.cells].map(t);
  const field = (f) => { const e = $("input,select,textarea", f); return [own($("label", f)), e.value, !!$(".req", f), t($(".f-hint", f))]; };
  const notice = () => (note.classList.contains("conflict")
    ? [t($("b", note)), $("#cfAddNew") ? null : all("tbody tr", note).map((r) => [...r.cells].map(t))] : t(note));
  const err = $("#masterFormError"), undo = $("#masterFormCancelBtn");
  // 読めない行の面: 行ごとの「3 行目 要約」と理由（面の下の直し方の段は、言い方が違うので比べない）
  const list = () => all("button[role=menuitem]", menu).map((b) => b.textContent.replace(/\s+/g, "")).filter((x) => /^[×⚠]\d+行目/.test(x)).map((x) => x.replace(/。.*$/, "").slice(1));
  return {
    place: [t($("#masterPlace .place-tag")), t($("#masterPlace .place-dir")), t($("#masterPlace .place-meta"))],
    nav: all("#masterTabs .tab").map((b) => [own(b), t($(".tab-count,.tab-state", b)), b.classList.contains("active")]),
    skips: skip ? { count: +t(skip).match(/(\d+)$/)[1], list: shown(menu) ? list() : null } : null,
    page: shown($("#masterDetail")) ? {
      modes: shown($("#masterOverlay .ta-seg")) ? $(".ta-seg [data-ta-mode=tabs]").classList.contains("on") : null, find: $("#masterSearch").placeholder, count: t($("#masterCount")), readOnly: shown($("#masterRO")), heads: all("#masterHead th").map(t), rows: rows.map(cells),
      sel: ((i) => (i < 0 ? null : i))(rows.findIndex((r) => r.getAttribute("aria-selected") === "true")),
      form: shown($("#masterFormBody")) ? {
        title: t($("#masterFormTitle")), fields: all("#masterFormBody .f-field").map(field), error: shown(err) ? t(err) : null, notice: shown(note) ? notice() : null,
        undo: shown(undo) ? t(undo) : null, delete: shown($("#masterFormDelBtn")), save: shown($("#masterFormSaveBtn")),
      } : null,
    } : null,
    ask: us ? { title: t($("h3", us)), what: t($(".us-body p", us)).replace(/前に、.*$/, ""), list: all("li", us).map(t), notes: all(".us-act small", us).map(t), err: t($(".us-err", us)) }
      : shown(del) ? { title: t($("h3", del)), what: t($("#masterDeleteMsg")) }
        : box ? { title: t($("h3", box)), what: all("dd", box).map(t) } : null,
  };
});

/** 今の「データ元」の頁の字（GPUI の view/master/sources.rs の src_shown と同じ形） */
const sourcesOf = (page) => page.evaluate(() => {
  const $ = (s, r = document) => r?.querySelector(s), all = (s, r = document) => (r ? [...r.querySelectorAll(s)] : []), t = (e) => (e ? e.textContent.trim() : ""), box = $("#masterSettings .sr-page");
  if (!box) return null;
  const on = (e) => !!e && !e.hidden && !e.classList.contains("hidden") && e.getClientRects().length > 0, said = (e) => (on(e) && t(e) ? t(e) : null), own = (e) => t(e?.firstChild);
  const row = (r) => {
    if (r.classList.contains("sr-formrow")) return [t($(".sr-name b", r))];
    const nm = $(".sr-nm", r), sw = $(".sr-sw", r), skip = $(".sr-skip", nm);
    return [`${$(".sr-tree", nm) ? "└" : ""}${t($("b", nm))}`, t($(".sr-role", nm)), t($(".sr-fname", r)), t($(".sr-state", r)), t($("span", sw)), sw.classList.contains("is-locked"), t($(".sr-jc", r)), !!$("[data-sr-grip]", r), skip ? +t(skip).match(/(\d+)$/)[1] : null];
  };
  const groups = [], others = [], rows = all(":scope > tbody > tr", $(".sr-table", box));
  let g = null, other = null;
  for (const r of rows) {
    if (r.classList.contains("sr-oh")) g = { rows: [] };
    else if (r.classList.contains("sr-gh")) {
      const b = all("[data-sr-all]", r);
      g = { name: $("[data-sr-fold]", r).dataset.srFold, note: t($("small", r)), shut: t($(".sr-gt", r)) === "▸", edit: !!$("[data-sr-gadd]", r), all: b.length ? b.map((x) => !x.disabled) : null, empty: false, rows: [] };
      groups.push(g);
    } else if (r.classList.contains("sr-empty")) g.empty = true;
    else if (r.classList.contains("sr-orow")) others.push([t($(".sr-nm", r)), t($(".sr-fname", r)), !$(".sr-dflt", r)]);
    else if ($(".sr-other", r)) {
      const f = $("[data-oth]", r);
      others.push([t($(".sr-name b", r))]);
      other = { label: own($("label", r)), hint: t($(".ps-hint", r)), value: f.value, now: t($(".sr-conn-h", r)).replace(/^[^:]*: /, ""), changed: !!$(".changed", r), said: said($("[data-oth-result]", r)) };
    } else if (!/^\+/.test($(".sr-card", r)?.dataset.key || "")) g.rows.push(row(r));
  }
  const m = $(".tpa-menu:not(.tpa-skipmenu)");
  const menu = m && { head: t($(".tm-head", m)), rows: all(":scope > *:not(.tm-head,.tm-sep)", m).map((e) => (e.tagName !== "BUTTON" ? (e.className === "tm-foot" && $(".tm-fl", e) ? all(".tm-fl", e).map(t) : t(e))
    : [own(e.children[1]), t($(".tm-ico", e)) === "✓", e.disabled, t($(".tm-why", e)) || e.title, t($("kbd", e))])) };
  const card = $(".sr-card.is-open:not(.sr-other)", box), sec = $(".sr-sec.is-open", card);
  const pick = (s) => all("option", s).map(t);
  const field = (l) => {
    const f = $("input,select", l), id = f.dataset.srConn ? `c.${f.dataset.srConn}` : f.dataset.sr;
    return { id, label: own($("span", l)), value: f.value, hint: f.placeholder || "", note: all("small", l).map(t).join(" "), opts: f.tagName === "SELECT" ? pick(f) : null };
  };
  const chips = (e) => ({ id: "group", label: t($(".sr-glab", e)), value: $("[data-sr=group]", e).value, hint: "", note: "", opts: all("[data-sr-gpick]", e).map(t) });
  const num = (e) => (/\d/.test(t(e)) ? +t(e).replace(/[^\d]/g, "") : null);
  const join = (e) => ({
    with: $("[data-jn-with]", e).value ? t($("[data-jn-with]", e).selectedOptions[0]) : "", how: $("[data-jn-how][aria-checked=true]", e)?.dataset.jnHow || "left", on: all("[data-jn-key]", e).map((k) => all("select", k).map((s) => s.value.replace("（ありません）", ""))),
    counts: all("[data-jn-how] em", e).map(num), cols: all("[data-jn-col]", e).map((c) => [c.dataset.jnCol, c.checked]), words: t($("[data-jn-res]", e)),
  });
  const wl = $("[data-sr-wl]", sec);
  const work = wl && {
    todo: all(".wl-todo > div", wl).map((d) => [t($(".m-chip", d)), t(d.children[1]), t($("small", d)), t($("button", d)) || null]), tally: all(".wl-n", wl).map(t),
    rows: all("tr[data-id]", wl).map((r) => [$(".wl-name", r).value, $("[data-wl=vis]", r).checked, t($(".m-ident", r)), all(".m-chip", $(".wl-file", r)).map(t), ...all("td.num", r).map(t), $(".wl-table", r).value, !!$("[data-wl=relink]", r)]),
  };
  return {
    lead: t($(".ps-lead", box)), groups, others, menu, other,
    card: card && {
      title: t($(".sr-name b", card)), heads: all(".sr-sec", card).map((s) => [t($(".sr-sh b", s)), t($(".sr-sum", s)).replace(/[\s・]/g, "")]), open: t($(".sr-sh b", sec)),
      fields: [...all(".sr-sb label:not(.sr-wl label, .jn label)", sec).map(field), ...all(".sr-gfield", sec).map(chips)], note: all(".sr-sb > .ps-hint", sec).map(t).join(""), said: said($("[data-sr-result]", card)),
      join: $("[data-jn-box]", sec) && all("[data-jn-i]", sec).map(join), work, path: null,
    },
    moved: t($("#srMoved")) || null, said: said($("#srNotice")), naming: $(".sr-ask input", box)?.value ?? null,
  };
});

/** 今の「勤務体系」「設備グループ」の頁の字（GPUI の view/master/pair.rs の pair_shown と同じ形） */
const pairOf = (page) => page.evaluate(() => {
  const $ = (s, r = document) => r?.querySelector(s), all = (s, r = document) => (r ? [...r.querySelectorAll(s)] : []), t = (e) => (e ? e.textContent.trim() : ""), box = $("#masterSettings .sh-page"), v = (s) => $(s, box).value;
  const shift = $("#shName", box), group = $("#egName", box), note = $("#shNotice,#egNotice", box), pct = (e, k) => Math.round(parseFloat(e.style[k]) * 100) / 10000;
  if (!shift && !group) return null;
  const line = (b) => { const n = $(".eg-n", b), all = t($("small", b)); return [t($("b", b)), n ? all.slice(0, -t(n).length) : all, n ? parseInt(t(n), 10) : null, b.classList.contains("is-on")]; };
  const has = (e, k) => e.classList.contains(k), chip = (b) => [t(b).replace(/^≈/, ""), b.getAttribute("aria-pressed") === "true", has(b, "is-rule"), has(b, "is-out"), b.title];
  const say = (e) => [...e.childNodes].filter((n) => n.nodeName !== "INPUT").map((n) => n.textContent).join("").replace(/\s+/g, "");
  const base = { new: !/^直している/.test(t($(".sh-mode", box))), name: (shift || group).value, said: has(note, "hidden") ? null : t(note), delete: !!$("[data-sh-delete],[data-eg-delete]", box), save: !!$("[data-sh-save],[data-eg-save]", box) };
  const chips = all(".sh-eq", box).map(chip), sum = say($(".sh-eqsum", box));
  return { base, more: shift ? {
    list: all(".sh-item", box).map(line).map(([a, b, , on]) => [a, b, on]), equips: chips.map((c) => c.slice(0, 2)), sum, cover: [has($(".sh-cov", box), "is-warn"), t($(".sh-cov", box))], bars: all(".sh-piece", box).map((e) => [pct(e, "left"), pct(e, "width")]),
    segs: all(".sh-seg[data-i]", box).map((r) => { const off = $("select.sh-off", r), next = t($(".sh-next", r)) === "翌日"; return [$(".sh-name", r).value, $(".sh-start", r).value, $(".sh-end", r).value, next, off ? +off.value : null]; }),
  } : {
    list: all(".eg-set", box).map((g) => [t($(".eg-setname", g)), all(".sh-item", g).map(line)]), set: v("#egSet"), note: v("#egNote"), rules: all(".eg-rule", box).map((r) => [$("[data-eg-rv]", r).value, $("[data-eg-rop]", r).value, t($(".eg-hit", r)) || null]), sum, equips: chips,
  } };
});

/** 今の「変換表」の頁の字（GPUI の view/master/pair/conv.rs の conv_shown と同じ形） */
const convOf = (page) => page.evaluate(() => {
  const $ = (s, r = document) => r?.querySelector(s), all = (s, r = document) => (r ? [...r.querySelectorAll(s)] : []), t = (e) => (e ? e.textContent.trim() : ""), box = $("#masterSettings .cv-page"), pop = $(".cv-colpop");
  if (!box) return null;
  const list = [], opt = (s) => $(s, box)?.selectedOptions[0], on = (e) => e.classList.contains("is-on"), last = t($(".cv-iostate b:nth-of-type(2)", box));
  for (const e of $(".sh-list", box).children) {
    if (e.className === "cv-lgrp") list.push([t(e), []]);
    else if (e.dataset.cvPick) list.at(-1)[1].push([t($("b", e)), t($("small", e)), t($(".cv-stchip", e)), on(e)]);
  }
  const alias = (a) => [t($("b", a)), all(".cv-src", a).map(t)], inputs = all(".cv-in", box).map((r) => [$("[data-cv-iname]", r).value, t($("[data-cv-itype]", r).selectedOptions[0]), all(".cv-alias", r).map(alias)]);
  const ed = $(".cv-celled", box), at = ed && t($("b", ed)).match(/^(\d+) 行目 ・ (.*)$/), v = (e, s) => $(s, e)?.value, yes = (e, s) => $(s, e).checked;
  const test = (e) => { const op = v(e, "[data-cv-top]"); return op === "range" ? [op, v(e, "[data-cv-tmin]"), yes(e, "[data-cv-tmininc]"), v(e, "[data-cv-tmax]"), yes(e, "[data-cv-tmaxinc]")] : $("[data-cv-tv]", e) ? [op, v(e, "[data-cv-tv]")] : [op]; };
  const ans = $(".cv-tryout", box), hit = ans && t($("small", ans)).match(/^（(\d+) 行目/), add = $("#cvCol", box), note = $("#cvNotice", box), imp = $(".cv-imp", box);
  return {
    base: { new: /新しい表/.test(t($(".cv-top", box))), name: v(box, "#cvName"), said: note.classList.contains("hidden") ? null : t(note), delete: !!$("[data-cv-tmenu]", box) && !!$("[data-cv-save]", box), save: !!$("[data-cv-save]", box) },
    more: {
      list, std: t($(".cv-iostate b", box)), last: last || null, preset: /プリセット/.test(t($(".cv-top", box))), replace: opt("#cvMode").value === "replace", add: add && [add.value, opt("#cvPlace").value],
      other: [opt("#cvOtherKind").value, t($(".cv-other b", box))], inputs, rows: all("tr[data-r]", box).map((r) => [v(r, "[data-cv-out]"), all("td.cv-cond", r).map((c) => all(".cv-c", c).map((x) => x.textContent))]),
      cell: ed && { at: [+at[1], at[2]], tests: all(".cv-test", ed).map(test) }, expr: t($(".cv-expr", box)) || null, try: ans && [t($("b", ans)), hit ? +hit[1] : null],
      pop: pop && { name: t($(".cv-cphead b", pop)).replace(/^「|」に当てる列$/g, ""), mine: all(".cv-cpchosen .cv-alias b", pop).map(t),
        srcs: all(".cv-cpsrc", pop).map((s) => [[...$("h5", s).childNodes].filter((n) => n.nodeType === 3).map((n) => n.data).join(""), all(".cv-cpi", s).map((c) => [t($("b", c).firstChild), t($("small", c)).replace("（値なし）", ""), $("input", c).checked, t($(".cv-also", c))])]) },
      incoming: imp && all("li", imp).map((l) => [!!$(".rep", l), t($("b", l)).slice(1, -1), t(l).slice(t($(".cv-imptag", l)).length + t($("b", l)).length).trim()]),
    },
  };
});

/** 変換表の「履歴と戻す」の窓の字（GPUI の view/master/pair/hist.rs の hist_shown と同じ形） */
const histOf = (page) => page.evaluate(() => {
  const box = document.querySelector(".cvh-dlg"), $ = (s, r = box) => r?.querySelector(s), all = (s, r = box) => (r ? [...r.querySelectorAll(s)] : []), t = (e) => (e ? e.textContent.trim() : "");
  if (!box) return null;
  const one = (t($(".cvh-head b")).match(/^「(.*)」の履歴と戻す$/) || [])[1] ?? null, sure = $(".cvh-conf"), head = !sure && $(".cvh-dhead"), undo = $("[data-cvh-undo]"), k = one === null ? 1 : 0;
  const card = (c) => [t($(".cvh-pt1 b", c)), t($(".cvh-k", c)), t($(".cvh-sc", c)) || null, t($(".cvh-pt2", c)), t($(".cvh-pt3", c)), c.classList.contains("is-on")];
  const rows = (tr) => { const n = tr.nextElementSibling; return n?.classList.contains("cvh-rowsx") ? all(".cvh-rt > tbody > tr", n).map((r) => [+t(r.cells[0]), ...[...r.cells].slice(1).map(t)]) : null; };
  const line = (tr) => [k ? $("[data-cvh-pick]", tr).checked : null, t(tr.cells[k]), t(tr.cells[k + 1]), t(tr.cells[k + 2]), t($(".cvh-st", tr)), t(tr.cells[k + 3]).slice(t($(".cvh-st", tr)).length).trim(), rows(tr)];
  return {
    name: one, standard: t($(".cvh-std p b:nth-of-type(3)")), msg: $(".cvh-msg") ? t($(".cvh-msg")).slice(0, undo ? -t(undo).length : undefined).trim() : null, undo: !!undo,
    pins: all(".cvh-pins .cvh-pt").map(card), points: all(".cvh-list .cvh-pt").map(card),
    det: head && { title: t($(".cvh-title b")), say: t($(".cvh-say")), std: $(".cvh-stdline") && all("b", $(".cvh-stdline")).map(t), go: [t($("[data-cvh-go]")), !$("[data-cvh-go]").disabled], all: t($("[data-cvh-goall]")) || null,
      tables: all(".cvh-dt > tbody > tr:not(.cvh-rowsx):not(.cvh-samerow)").map(line), same: k ? all(".cvh-samerow .cvh-nb").map(t) : null } || null,
    sure: sure && [/^今の表/.test(t($(".cvh-title b"))), all(".cvh-dt > tbody > tr").map((r) => [...[...r.cells].slice(0, 3).map(t), t(r.cells[3].firstChild), r.classList.contains("is-same")])],
  };
});

/** 今の「見出しのタブ」の頁の字（GPUI の view/master/tabs.rs の ta_shown と同じ形） */
const tabsOf = (page) => page.evaluate(() => {
  const $ = (s, r = document) => r?.querySelector(s), all = (s, r = document) => (r ? [...r.querySelectorAll(s)] : []), t = (e) => (e ? e.textContent.trim() : ""), box = $("#masterSettings .ta-page"), m = $(".tpa-menu:not(.tpa-skipmenu)");
  if (!box) return null;
  const said = $("#taNotice", box), save = $("#taSave", box), none = all(":scope > .ps-hint:not(.ta-foot)", box).map(t)[0] || null;
  const rows = all(".ta-mx tbody tr", box).map((r) => (r.classList.contains("ta-g")
    ? { group: $("[data-ta-fold]", r).dataset.taFold, n: +t($("th small", r)), shut: t($(".ta-fold", r)) === "▸", cells: all(".ta-gall", r).map(t) }
    : { tab: t($("th", r)), listed: !r.classList.contains("is-off"), off: all("td.ta-c", r).slice(1).map((c) => t(c) === "✕"), ex: all(".ta-chip", r).map(t) }));
  const people = all(".ta-pp", box).map((b) => [t(b.firstChild), t($("small", b)), +(t($("em", b)).match(/\d+/) || [0])[0], b.getAttribute("aria-pressed") === "true"]);
  return {
    roles: all(".ta-mx thead th", box).slice(2, -1).map(t), only: $("#taOnly", box).checked, rows, none: none && none.replace("「」に当たるタブはありません。", "出さないタブ・例外のあるタブは、まだありません。"), people,
    sums: t($(".ta-sum", box)).match(/\d+/g).map(Number), dirty: !!save && !save.disabled, can: !!save, said: said.classList.contains("hidden") ? null : t(said),
    menu: m && { head: t($(".tm-head", m)), rows: all("button", m).map((b) => [t(b.children[1].firstChild), b.disabled, t($(".tm-why", b))]) },
  };
});

/** 場所を選ぶ窓の字（GPUI の view/pathpick.rs の shown と同じ形） */
const pathOf = (page) => page.evaluate(() => {
  const $ = (s, r = document) => r?.querySelector(s), all = (s, r = document) => (r ? [...r.querySelectorAll(s)] : []), t = (e) => (e ? e.textContent.trim() : ""), dlg = $(".pp-dlg");
  const state = $(".pp-state", dlg);
  const side = (h) => { const out = []; for (let e = h.nextElementSibling; e && e.tagName !== "H5"; e = e.nextElementSibling) out.push({ label: t($("span", e)).replace(/^\S+ /, ""), path: t($("small", e)), on: e.classList.contains("is-on"), off: e.classList.contains("is-off") }); return [t(h), out]; };
  return dlg && {
    title: t($(".pp-hd b", dlg)), note: t($(".pp-hd small", dlg)), crumbs: all(".pp-crumb button", dlg).map(t), rows: all(".pp-row-i", dlg).map((r) => [t($(".pp-nm", r)), !r.classList.contains("is-file"), t($(".pp-mk", r)) || null]),
    state: state?.getClientRects().length ? t(state) || null : null, foot: all(".pp-empty", dlg).map(t).join("") || null, side: all("h5", dlg).map(side), pick: $(".pp-go", dlg).disabled ? null : $(".pp-go", dlg).title,
  };
});

/** 今の「マスタの置き場」の頁の字（GPUI の view/master/place.rs の sp_shown と同じ形） */
const spotOf = (page) => page.evaluate(() => {
  const $ = (s, r = document) => r?.querySelector(s), all = (s, r = document) => (r ? [...r.querySelectorAll(s)] : []), t = (e) => (e ? e.textContent.trim() : ""), own = (e) => t(e?.firstChild);
  const box = $("#masterSettings .mp-page"), pin = $(".pin-line", box), form = $("#mpForm", box), none = $(".pin-none", pin), state = $("#mpState", form);
  if (!box) return null;
  const words = { follow: "この PC をそろえる", publish: "この PC の置き場を配る" };
  return {
    now: [t($(".mp-tag", box)), t($(".mp-where", box)), t($(".mp-now small", box))],
    pin: { dir: t($("code", pin)), off: pin.classList.contains("is-off"), tags: all(".m-chip", pin).map((c) => [t(c), c.title]), note: [t(none), none?.title || ""], acts: all("[data-pin]", pin).map((b) => words[b.dataset.pin]) },
    form: form && {
      parent: $("#mpParent").value, name: $("#mpName").value, copy: false, inside: [], tree: all(".dz-t-root > li", form).map((r) => [own(r).replace(/^📁 /, ""), all("li", r).map((l) => [t(l).slice(0, -t($("em", l)).length || undefined).replace(/^📁 /, ""), t($("em", l))])]),
      say: t(state), go: $("#mpGo").disabled ? null : t($("#mpGo")), chips: all(".pp-chip", form).map((c) => [t($("code", c)), t($("small", c))]),
    },
    why: $(".mp-why", box) ? own($(".mp-why", box)) : null,
    hist: all(".mp-hist li", box).map((l) => [$("code", l) ? t($("code", l)) : "", t($("small", l))]), said: t($(".ps-result", box)) || null,
  };
});

/** 今の「アプリの配布」の頁の字（GPUI の view/master/release.rs の rl_shown と同じ形） */
const releaseOf = (page) => page.evaluate(() => {
  const $ = (s, r = document) => r?.querySelector(s), all = (s, r = document) => (r ? [...r.querySelectorAll(s)] : []), t = (e) => (e ? e.textContent.trim().replace(/\s+/g, " ") : ""), own = (e) => t(e?.firstChild);
  const box = $("#masterSettings"), where = $(".pin-2", box), bad = $(".dz-bad", box), fresh = t($(".dz-fresh", box)), form = $("#dzPlaceBox:not([hidden])", box), none = $("#dzNoPy:not([hidden])", box), busy = $("#dzProgress", box);
  // 「マスタの置き場」の頁にも同じ形の帯がある
  if ((!where && !bad) || $(".mp-page", box)) return null;
  const words = { follow: "この PC をそろえる", publish: "この PC の置き場を配る" }, pin = $(".pin-masters .pin-line", box), lone = $(".pin-none", pin);
  const flow = all(".dz-step", box).map((li) => {
    const now = $(":scope > span", li), chip = t($(".m-chip", now));
    return [t($(":scope > b", li)), t(now).slice(0, chip ? -chip.length : undefined).trim().replace("（版 3.3.0 までと同じ）", ""), t($(":scope > small", li)).replace(/T(\d\d:\d\d):\d\d/, " $1"), li.classList.contains("is-pending")];
  });
  const item = (li) => [own(li).replace(/^📁 ?/, "") || t($(":scope > b", li)), t($(":scope > em", li))], note = $(".pin-note", where);
  return {
    dir: where ? t($(":scope > .pin-line code", where)) : null, ok: !!where, why: bad ? t($(":scope > b", bad).nextSibling) : null, fresh, adjusted: !!note, change: !!$("#dzPlaceBtn", box),
    pin: pin && { dir: t($("code", pin)), off: pin.classList.contains("is-off"), tags: all(".m-chip", pin).map((c) => [t(c), c.title]), note: [t(lone), lone?.title || ""], acts: all("[data-pin]", pin).map((b) => words[b.dataset.pin]) },
    flow, pushed: !!$(".dz-step .c-rec", box), entry: $(".dz-new code", box) ? t($(".dz-new code", box)) : null, copied: t($("#dzCopy", box)) === "コピーしました", put: !!$("#dzZip", box),
    busy: busy && [t($(".dz-ptitle", busy)).replace("・同梱の Python", ""), $(".is-indet", busy) ? null : parseFloat($(".dz-bar i", busy).style.width) / 100, t($(".dz-pmeta", busy))],
    rows: all(".pz-table tbody tr", box).map((r) => [t($(".pz-ver", r)), r.classList.contains("is-live"), all("td:nth-child(2) .m-chip", r).map(t), t(r.cells[2]), t(r.cells[3]), t(r.cells[4]), all("button", r.cells[5]).map(t)]),
    problems: all(".ps-hint", box).filter((e) => t(e).startsWith("読めない物")).flatMap((e) => [...e.childNodes].filter((c) => c.nodeType === 3).map((c) => t(c).replace(/^読めない物: /, ""))), stopped: none ? [t(none), none.title] : null,
    form: form && {
      parent: $("#dzPlParent").value, name: $("#dzPlName").value, copy: $("#dzPlCopy").checked, tree: all(".dz-t-root > li", form).map((r) => [own(r).replace(/^📁 /, ""), all(":scope > ul > li", r).map(item)]),
      inside: all(".dz-t-new ul li", form).filter((l) => /^📁/.test(t(l))).map((l) => [own(l).replace(/^📁 /, ""), !!$("em", l)]), say: t($("#dzPlState")), go: $("#dzPlGo").disabled ? null : t($("#dzPlGo")),
      chips: all(".pp-chip", form).map((c) => [t($("code", c)), t($("small", c))]),
    },
    said: $(".dz-put .ps-result", box) ? t($(".dz-put .ps-result", box)) : null,
  };
});

/** 今の「利用状況」の頁の字（GPUI の view/master/fleet.rs の fl_shown と同じ形） */
const fleetOf = (page) => page.evaluate(() => {
  const $ = (s, r = document) => r?.querySelector(s), all = (s, r = document) => (r ? [...r.querySelectorAll(s)] : []), t = (e) => (e ? e.textContent.trim().replace(/\s+/g, " ") : ""), own = (e) => t(e?.firstChild);
  const box = $("#masterSettings"), views = $(".pz-views", box);
  if (!views) return null;
  const said = t($("#pzKeepMsg:not(.hidden)", box)) || t($(".tpa-toast")) || null, or = (x, none) => (x === none ? "" : x);
  if ($(".pz-view.on", views).dataset.view === "history") {
    const rows = all(".pz-history tbody tr", box).map((r) => {
      const c = [...r.cells], [from, to] = t(c[1]).split("〜"), was = t($(".m-chip", c[6]));
      return [t(c[0]), c[0].classList.contains("pz-same"), from, to === "● 使用中" ? null : to, t(c[2]), t(c[3]), t(c[4]), or(t(c[5]), "-"), t($(".pz-ver", c[6])), was ? was.replace(/^更新 (.*) →$/, "$1") : null];
    });
    return { hist: true, only: $(".pz-only", box) ? t($(".pz-only", box)).replace(/ の履歴だけ$/, "") : null, rows, more: !!$("#pzMore"), days: $("#pzDays")?.value ?? null, keep: parseInt(t($(".pz-keep .ps-hint b")), 10), said };
  }
  const place = $(".pz-place", box), pop = $(".pz-pop"), dd = (e) => e.nextElementSibling;
  const cut = (x, ...tail) => tail.reduce((a, b) => (b ? a.slice(0, a.lastIndexOf(b)) : a), x).trim();
  const row = (r) => {
    const c = [...r.cells], sw = $(".pz-sw", c[3]), ver = $(".pz-t,.pz-up", c[5]), del = $('[data-pz="forget"]', r);
    return [t($(".m-name", c[0])), !!$(".c-me", c[0]), r.classList.contains("is-banned"), t(c[1]), t(c[2]), sw ? [t(sw), !sw.disabled, sw.title] : [t(c[3]), false, $(".pz-always", c[3]).title], t(c[4]), t($(".pz-ver", c[5])),
      t(ver).replace(/^↻ /, ""), ver.title, t(c[6]), t(c[7]), !del.hidden];
  };
  const ask = pop && {
    title: t($("h5", pop)), go: t($("[data-go]", pop)),
    ...($(".pz-opt", pop) ? { ways: all(".pz-opt", pop).map((o) => [t($("b", o)), t($("small", o)), $("input", o).checked]), note: $(".pz-note", pop) ? t($(".pz-note", pop)) : null }
      : { parts: all("dt:not(.is-left)", pop).map((d) => [t(d), all(".pz-pcs span", dd(d)).map(t), t($("small", dd(d)))]), left: all("dd.is-left .pz-pcs span", pop).map(t) }),
  };
  return {
    hist: false, place: [cut(t(place), t($("b", place)), t($("code", place))), t($("code", place)), !$("b", place)], go: t($(".pz-go", box)) || null,
    cards: all(".pz-cardb", box).map((b) => [t($("span", b)), parseInt(t($("b", b)), 10), t($("small", b)), b.getAttribute("aria-pressed") === "true"]),
    latest: [...$(".pz-card.is-ver", box).children].map(t), heads: all(".pz-th", box).map((b) => [own(b), b.classList.contains("is-on") ? t($("i", b)) : null]),
    rows: all(".pz-users tbody tr", box).map(row), empty: t($(".pz-wrap .master-empty", box)) || null, pop: ask, said,
  };
});

/** 流している PC の人の名前とホームの道（焼いた PC と CI で違う） */
const NAME = ["LOGNAME", "USER", "LNAME", "USERNAME"].map((k) => process.env[k]).find(Boolean) || os.userInfo().username;
const WHO = [[`"${NAME}あなた"`, '"《この人》あなた"'], [JSON.stringify(os.homedir()), '"《ホーム》"']];
/** 場面ごとに違う字（人の名前・ホームの道・時刻・更新の日・一時フォルダ・ポート）を印に替える */
const steady = (v) => JSON.parse(WHO.reduce((t, [from, to]) => t.replaceAll(from, to), JSON.stringify(v)).replace(/20\d\d\/\d\d\/\d\d \d\d:\d\d/g, "《日時》").replace(/\b\d{1,2}:\d\d\b/g, "《時刻》").replace(/\/tmp\/[^/"\\]+/g, "《場面》").replace(/…\/(?:ls-scene|tpa)[^/"\\]*/g, "…/《場面》").replace(/"(?:ls-scene|tpa-ui)-[^"]+"/g, '"《場面》"').replace(/\d+ ms/g, "《速さ》").replace(/127\.0\.0\.1:\d+/g, "《予定の元》"));
/** GPUI の「データ元」の値を Web の字の形にそろえる（開いた行は名前だけ・要約は中点なしの 1 つの字・結合の知らせは 1 つの字） */
function likeWeb(s) {
  if (!s) return s;
  const c = s.card, { dirty, ...card } = c || {}, open = (r) => (c && r[0].replace("└", "") === c.title ? [c.title] : r);
  return {
    ...s, groups: s.groups.map((g) => ({ ...g, rows: g.shut ? [] : g.rows.map(open) })), others: s.others.map((o) => (s.other && s.other.label.startsWith(o[0]) ? [o[0]] : o)),
    card: c && { ...card, heads: c.heads.map(([h, b]) => [h, b.join("").replace(/[\s・]/g, "")]), join: c.join && c.join.map((j) => ({ ...j, words: j.words.join("") })) },
  };
}

/** ロット番号の段の要約: 今の画面は段を閉じると、見つけた列の名を忘れて「名前で探す」に戻る（GPUI は覚えている）ので、そこだけは今の画面の字にそろえる */
function softHeads(web, s) {
  const was = web?.card?.heads, auto = "自動（名前で探す）";
  if (!was || !s?.card) return s;
  return { ...s, card: { ...s.card, heads: s.card.heads.map(([h, b], i) => [h, was[i]?.[1] === auto && b.startsWith("自動（") ? auto : b]) } };
}

/** 勤務体系・設備グループ: 添え書きの空白と「ルールから除いた n」（GPUI だけが言う）は除く。ルールに当たるが除いた設備は、今の画面は「当たる」から先に外すので印（is-out）が
    一度も出ない（作りの取り違え）。GPUI は出すので、そこだけ今の画面の字にそろえる */
function pairLike(p) {
  if (!p) return p;
  // 変換表: 一覧の要約は比べない（式だけの表・式の行を、今の画面は「（0 行）」「（式）」としか言わない。GPUI は「式で出す: …」と言う）
  if (p.more.expr !== undefined) return { ...p, more: { ...p.more, list: p.more.list.map(([t, v]) => [t, v.map(([a, , ...c]) => [a, ...c])]) } };
  const plain = ([n, on, rule, out, tip]) => (out ? [n, on, false, false, tip.replace(/・ルールに当たるが除いています.*$/, "")] : [n, on, rule, out, tip]);
  return { ...p, more: { ...p.more, sum: p.more.sum.replace(/\s+/g, "").replace(/・?ルールから除いた\d+/, "").replace("（）", ""), ...(p.more.set === undefined ? {} : { equips: p.more.equips.map(plain) }) } };
}

/** 見出しのタブ: メニューの項目は、名前（GPUI は「この人だけ出す」と言い切る）・押せるか・理由だけを比べる */
const tabsLike = (v) => v && { ...v, menu: v.menu && { ...v.menu, rows: v.menu.rows.map(([a, , off, why]) => [a.replace(/^この人だけ/, "だけ"), off, why]) } };

/** 「履歴と戻す」の窓が開いている間は、隠れている頁は比べない（戻した後の頁は、窓を閉じて比べる）。ほかの PC が先に直していたときの言葉は、GPUI は違いを見直すように言う */
const histLike = (m) => {
  if (!m?.hist) return m;
  // 「戻す先」「今と同じです」「（表は変えていません）」は GPUI の言い方（今の画面は「戻る先」と混ざり、0 表でも「0 表が変わります」、断られた後に表がどうなったかを言わない）
  const like = (t) => t.replaceAll("戻る先", "戻す先").replace(/0 表が変わります（同じ (\d+) 表は変わりません）/, "今と同じです（$1 表とも変わりません）");
  const hist = JSON.parse(like(JSON.stringify(m.hist)));
  return { ...m, pair: null, hist: { ...hist, msg: hist.msg && hist.msg.replace(/(読み直したので、).*$/, "$1").replace(/（表は変えていません）$/, "") } };
};

/** 利用状況: 結果の知らせは、今の画面が言うときだけ、印（✓）と文の終わりを除いて比べる（切断・切断を解く・記録を消すは、今の画面は何も言わない。断られた訳は別の窓で言う） */
const fleetLike = (f, w) => f && { ...f, said: f.said && w?.said ? f.said.replace(/^✓ /, "").replace(/。(\d+ 台は見送り)/, " $1") : null };

/** マスタの置き場: 変えるのを断られた言葉は、今の画面は確かめた結果の所に、GPUI は頁の上の帯に出す（確かめた結果は残す）。そろえる・配るの結果は、今の画面は言わない */
const spotLike = (v, w) => {
  // 全員と違う置き場のとき、今の画面は上の箱で「全員の PC で同じ」と言ってしまう・参照の窓の説明は長くて折れる（GPUI は言い分け、1 段に収める）
  const same = (t) => t.replace("この PC だけ、全員の置き場と違う共有フォルダのマスタを使っています。", "共有フォルダに置き、全員の PC で同じマスタを使っています。").replace("置いています。まだ前の置き場を使っている PC があります。", "置き、全員の PC で同じマスタを使っています。");
  const own = (x) => ({ ...x, now: x.now.map(same), path: x.path && { ...x.path, note: "" } });
  if (!v || !w) return v;
  if (!v.form) return own(v);
  const no = v.said && w.form?.say === v.said;
  return { ...own(v), form: no ? { ...v.form, say: w.form.say } : v.form, said: no || !w.said ? null : v.said };
};

/** アプリの配布: 届かないときの置き場の道は GPUI だけが言う・参照の窓の説明は 1 段に収めた。結果の知らせは今の画面が言うときだけ、空白と改行を除いて比べる（置き場を変えるのを断られた言葉は、
    今の画面は欄の下に出し、GPUI は頁の上の帯に出す）・置き場を写している間の行の手は、GPUI だけが引っ込める（写している途中に版を変えさせない） */
const releaseLike = (v, w) => {
  if (!v || !w) return v;
  const no = v.said && w.form && !w.said, bare = (x) => (x == null ? x : x.replace(/\s+/g, ""));
  const idle = v.form && !v.form.go && v.rows.length && v.rows.every((r) => !r[6].length);
  // 消すのを確かめている行は、GPUI はその手だけを出す（隣の「この版に戻す」を押し間違えない）
  const sure = (r) => { const one = r[6].filter((t) => t.startsWith("もう一度")); return one.length ? [...r.slice(0, 6), one] : r; };
  const flow = v.flow.map(([a, b, ...r]) => [a, b.replace("配る版が決まるまでは、置き場の", "決まるまでは、"), ...r]);   // 1 段に収めた
  return { ...v, flow, change: v.form ? w.change : v.change, rows: idle ? v.rows.map((r, i) => [...r.slice(0, 6), w.rows[i]?.[6]]) : v.rows.map(sure), dir: v.ok ? v.dir : null, said: w.said ? bare(v.said) : null, path: v.path && { ...v.path, note: "" }, form: v.form && { ...v.form, say: no ? bare(w.form.say) : bare(v.form.say) } };
};

/** 全員の置き場の札: この PC の道は見出しの帯に出ているので、GPUI は「別の置き場」とだけ言う */
const apart = (v) => JSON.parse(JSON.stringify(v ?? null).replace(/この PC は別: 手元のみ/g, "この PC は手元のみ").replace(/この PC は別: [^"]*/g, "この PC だけ別"));

/** 左の件数: 置き場を変えた直後、今の画面は開いた頁の件数しか出さない（GPUI は全部読み直して出す） */
const navLike = (nav, w) => (w?.spot?.said ? nav.map((n, i) => (w.nav[i]?.[1] === "" ? [n[0], "", n[2]] : n)) : nav);

/** GPUI の見せる値 → 比べる 2 つ（読めない行は Web の面の字の並びにそろえる） */
function gpuiOf({ master: m }) {
  if (m === undefined) return null;
  const list = m?.skips?.list?.map(([row, why, summary]) => `${row}行目${summary}設備マスタ・${why}`.replace(/\s+/g, ""));
  const keep = m && steady(m);
  return { size: m?.page ? `（行 ${m.page.rows.length}）` : m?.pair ? (m.pair.more.equips ? `（設備 ${m.pair.more.equips.length}）` : `（行 ${m.pair.more.rows.length}）`) : m?.tabs ? `（段 ${m.tabs.rows.length}）` : m?.sources ? `（元 ${m.sources.groups.flatMap((g) => g.rows).length}）` : "", keep, fit: (web) => [web && { ...web, fleet: fleetLike(web.fleet, web.fleet), spot: apart(spotLike(web.spot, web.spot)), release: apart(releaseLike(web.release, web.release)), pair: web.pair?.more.expr === undefined ? web.pair : pairLike(web.pair) }, keep && { ...keep, sources: softHeads(web?.sources, likeWeb(keep.sources)), pair: pairLike(keep.pair), tabs: tabsLike(keep.tabs), fleet: fleetLike(keep.fleet, web?.fleet), spot: spotLike(keep.spot, web?.spot), release: releaseLike(keep.release, web?.release), nav: navLike(keep.nav, web), skips: list ? { ...m.skips, list } : m.skips }].map(histLike) };
}
/** 打つ・押すのうち、今の画面だけの流し方: opt は選びの欄で選ぶ・right は右クリック・file は次に選ぶファイル */
async function press(page, kind, rest, mine) {
  if (kind === "file") { const i = rest.indexOf("|"); mine.file = { name: rest.slice(0, i), mimeType: "application/json", buffer: Buffer.from(rest.slice(i + 1)) }; }
  else if (rest === "rlZip") await page.setInputFiles(sel(rest), mine.file);
  else if (rest === "cvImport") { const [ask] = await Promise.all([page.waitForEvent("filechooser"), page.click(sel(rest))]); await ask.setFiles(mine.file); }
  else if (kind === "opt") { const i = rest.lastIndexOf("|"); await page.selectOption(sel(rest.slice(0, i)), rest.slice(i + 1)); }
  else if (kind === "agree") page.once("dialog", (d) => d.accept());   // 今の画面の確かめは confirm（次に出る 1 つに「はい」）
  else if (kind === "right") await page.click(sel(rest), { button: "right" });
  else return false;
  return true;
}
const both = async (page) => {
  const m = await webOf(page), [sources, path, spot, release] = [await sourcesOf(page), await pathOf(page), await spotOf(page), await releaseOf(page)];
  if (sources?.card) sources.card.path = path;
  return m && steady({ ...m, sources, pair: (await pairOf(page)) || (await convOf(page)), hist: await histOf(page), tabs: await tabsOf(page), fleet: await fleetOf(page), spot: spot && { ...spot, path }, release: release && { ...release, path } });
};
await runActs({ name: "master", what: "マスタ管理", sel, gpuiOf, webOf: both, press });
