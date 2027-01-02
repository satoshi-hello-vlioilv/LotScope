// 評価関数（開発用。版 3.238.0。GPUI 移し 段 G7-5）: GPUI の見出しの帯の見せる値を、今の Web の画面の DOM の字と突き合わせる。
//   node program/tools/gpui-head-check.mjs [大きさ…] [--bless] [--only 字1|字2] [--web-shots フォルダ]
// 前に組んでおく物: cd desktop && cargo build --example ui_serve && cargo build -p lotscope-ui --example vm_dump（TPA_VM_DUMP で替えられる）
//
// 筋書きの表 program/tests/fixtures/gpui_head_acts.json の筋書きごとに、両方の画面で同じ所を押し・打ち・引き、押した後の字を大きさごとに比べる（流れは gpui-acts.mjs）:
// 1. 見出しのタブ: 並びと名前・選んだタブ・帯に入りきらない数（ほか N ▾）・指を置いたときの説明・右クリックのメニュー・名前を直している欄・つかんでいる間の差し込む線・この PC の覚え（tpa.tabs.v1）
// 2. 押せる物の形の崩れ（vm_dump の layout）
// 3. 焼いた答え program/tests/fixtures/gpui_vm_head.json（--bless で、Web と合ったときだけ書く。G8 で Web の画面を消しても残る）
// 全部合えば終了コード 0
import { runActs, dragTo } from "./gpui-acts.mjs";

/** 押す所の名前（GPUI の probe の名）→ 今の画面の CSS */
const sel = (name) => {
  const [, k, v] = name.match(/^([^=]*)=?(.*)$/s);
  return {
    tab: `.screen-tabs [data-screen="${v}"]`, "tab-more": ".screen-tabs .tab-more", "tab-edit": ".screen-tabs .tab-edit",
    menu: `.tpa-menu button:has(span:text-is("${v}"))`,
  }[k];
};
async function press(page, kind, rest) {
  if (kind === "right") await page.click(sel(rest), { button: "right" });
  else if (kind === "dnd" || kind === "hold") await dragTo(page, rest, sel, kind === "hold");
  else return false;
  return true;
}
/** 場面の一時フォルダの名（起こすたびに違う） */
const steady = (v) => JSON.parse(JSON.stringify(v).replace(/\/tmp\/(tpa-ui|ls-scene)-[^/"]+/g, "（場面）"));
const webOf = (page) => page.evaluate(() => {
  const all = (s, at = document) => [...at.querySelectorAll(s)], tx = (e) => (e ? e.textContent.trim() : "");
  const tabs = all(".screen-tabs [data-screen]:not([data-denied]):not([data-ingroup])"), menu = document.querySelector(".tpa-menu"), mark = document.querySelector(".tpa-sort-mark");
  return {
    tabs: tabs.filter((b) => b.getClientRects().length).map((b) => tx(b.querySelector(".tab-name")) + (b.getAttribute("aria-selected") === "true" ? "*" : "")),
    // 「最初の画面」の言い添えは、並べ替えた後は本当でないので GPUI は言わない
    tips: tabs.map((b) => b.title.replace("最初の画面。", "")),
    more: +(tx(document.querySelector(".tab-more")).match(/\d+/) || [0])[0],
    menu: menu ? { head: tx(menu.querySelector(".tm-head")), rows: all("button", menu).map((b) => [tx(b.querySelector("span").firstChild), b.classList.contains("is-on"), b.disabled, b.title, tx(b.querySelector("kbd"))]) } : null,
    // 引いている間の、差し込む線の所（並びの番号の前）
    line: mark ? tabs.filter((b) => b.getBoundingClientRect().left + 1 < mark.getBoundingClientRect().left + 2).length : null,
    edit: document.querySelector(".tab-edit")?.value ?? null,
    memo: TPA.local.get("tpa.tabs.v1", {}) || {},
  };
});
/** 名前を直している間、狭い窓では、GPUI は欄で広がった分だけ後ろのタブを「ほか」へ移す（今の画面は右の端の「終了」を押し出す）。そのときは並びの数を比べない。
    付け替えた長い名前をもう少し切れば全部並ぶとき、GPUI は「ほか」へ隠さずに切る（どの画面も 1 手で開ける）ので、そのときも比べない */
const folded = (web, got) => (v) => (web.edit === null && !(web.more && !got.more) ? v : { ...v, tabs: undefined, more: undefined });
await runActs({
  name: "head", what: "見出しの帯", sel, press, webOf,
  gpuiOf({ strip }) { const got = strip && steady(strip); return got && { keep: got, fit: (web) => [steady(web), got].map(folded(web, got)) }; },
});
