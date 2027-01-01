// 評価関数（開発用。版 3.229.0。GPUI 移し 段 G7）: GPUI のマスタ管理の見せる値を、今の Web の画面の DOM の字と突き合わせる。
//   node program/tools/gpui-master-check.mjs [大きさ…] [--bless] [--only 字1|字2] [--web-shots フォルダ]
// 前に組んでおく物: cd desktop && cargo build --example ui_serve && cargo build -p lotscope-ui --example vm_dump（TPA_VM_DUMP で替えられる）
//
// 筋書きの表 program/tests/fixtures/gpui_master_acts.json の筋書きごとに、両方の画面で同じ所を押し・打ち、押した後の字を大きさごとに比べる（流れは gpui-acts.mjs）:
// 1. 置き場の帯（手元のみ・共有・確かめ中・届かない・版と最終更新・読めない行の数と一覧）・左の頁の並びと札
// 2. 一覧（見出し・件数・全部の行の字・選んだ行・閲覧のみ）・右の詳細（題・欄の名と値と言い添え・必須・押せるボタン・知らせ・競合の見比べ・誤り）
// 3. 確かめの窓（保存していない変更・削除・読めない行を消す）・押せる物の形の崩れ（vm_dump の layout）
// 4. 焼いた答え program/tests/fixtures/gpui_vm_master.json（--bless で、Web と合ったときだけ書く。G8 で Web の画面を消しても残る）
// 保存・削除は場面の作り物の答え（answer:）で流す（場面のマスタは書き換えない）。全部合えば終了コード 0
import { runActs } from "./gpui-acts.mjs";

/** 押す所の名前（GPUI の probe の名）→ 今の画面の CSS */
const sel = (name) => {
  const [, k, v] = name.match(/^([^=]*)=?(.*)$/s);
  return {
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

/** GPUI の見せる値 → 比べる 2 つ（読めない行は Web の面の字の並びにそろえる） */
function gpuiOf({ master: m }) {
  if (m === undefined) return null;
  const list = m?.skips?.list?.map(([row, why, summary]) => `${row}行目${summary}設備マスタ・${why}`.replace(/\s+/g, ""));
  return { size: m?.page ? `（行 ${m.page.rows.length}）` : "", keep: m, fit: (web) => [web, list ? { ...m, skips: { ...m.skips, list } } : m] };
}
await runActs({ name: "master", what: "マスタ管理", sel, gpuiOf, webOf, press: null });
