// 評価関数（開発用。版 3.238.0。GPUI 移し 段 G7-5）: GPUI の見出しの帯の見せる値を、今の Web の画面の DOM の字と突き合わせる。
//   node program/tools/gpui-head-check.mjs [大きさ…] [--bless] [--only 字1|字2] [--web-shots フォルダ]
// 前に組んでおく物: cd desktop && cargo build --example ui_serve && cargo build -p lotscope-ui --example vm_dump（TPA_VM_DUMP で替えられる）
//
// 筋書きの表 program/tests/fixtures/gpui_head_acts.json の筋書きごとに、両方の画面で同じ所を押し・打ち・引き、押した後の字を大きさごとに比べる（流れは gpui-acts.mjs）:
// 1. 見出しのタブ: 並びと名前・選んだタブ・帯に入りきらない数（ほか N ▾）・指を置いたときの説明・右クリックのメニュー・名前を直している欄・つかんでいる間の差し込む線・この PC の覚え（tpa.tabs.v1）
//    見出しの右: 「アプリ」のメニュー・ショートカットの窓・更新履歴・自分の権限の面（出す字・押せるか・説明）
//    離れる前の確かめ（版 3.241.0）: 保存していない変更の窓・使用の禁止の覆い・更新の指示の帯・終わる途中か
//    接続と版の知らせ（版 3.240.0）: 接続の札・版の横の札・切断の帯・推奨アップデートの帯・更新履歴の窓の上の箱
//    Tab で進んだときの焦点の所（見出しと知らせの帯）・印刷に送った 1 枚の見出しの字と絵の大きさ（版 3.242.0）
// 2. 押せる物の形の崩れ（vm_dump の layout）
// 3. 焼いた答え program/tests/fixtures/gpui_vm_head.json（--bless で、Web と合ったときだけ書く。G8 で Web の画面を消しても残る）
// 全部合えば終了コード 0
import { runActs, dragTo } from "./gpui-acts.mjs";

/** 押す所の名前（GPUI の probe の名）→ 今の画面の CSS */
const sel = (name) => {
  const [, k, v] = name.match(/^([^=]*)=?(.*)$/s);
  return {
    tab: `.screen-tabs [data-screen="${v}"]`, "tab-more": ".screen-tabs .tab-more", "tab-edit": ".screen-tabs .tab-edit",
    "db-editmode": "[data-db-editmode]", "db-del": `#dashGrid .db-p[data-id="${v}"] .db-ph [data-db-del]`, us: `.us-card [data-us="${v}"]`, banAgain: "[data-ban=again]", banQuit: "[data-ban=quit]",
    updMore: "[data-upd=more]", updGo: "[data-upd=go]", updHow: "[data-upd=how]", mt: `#masterTabs [data-tab="${v}"]`, mf: `#masterFormBody [data-field="${v}"]`, lcv: `#lcList li[data-col="${v}"] .lc-vis`,
    recLater: "[data-rec-later]", recGo: "[data-rec-go]", menu: `.tpa-menu button:has(span:text-is("${v}"))`,
  }[k] || `#${k}`;
};
async function press(page, kind, rest, mine) {
  if (kind === "key" && /tab$/.test(rest)) mine.tabbed = true;
  if (kind === "right") await page.click(sel(rest), { button: "right" });
  // 窓の ×（窓は閉じる前にこの知らせを画面へ出す）
  else if (rest === "close-window") await page.evaluate(() => window.dispatchEvent(new Event("tpa:close-requested")));
  // 印刷の窓の代わり。今の画面は、印刷する 1 枚（#hcPrint）を作ってから窓を出す
  else if (kind === "print") await page.evaluate(() => { window.__printed = []; window.print = () => {
    const box = document.querySelector("#hcPrint"), img = box.querySelector("img"), [left, right] = [...box.querySelectorAll(".hc-cap > *")].map((e) => e.textContent);
    window.__printed.push([left, right, [img.naturalWidth, img.naturalHeight].map((v) => v / window.devicePixelRatio)]);
    window.dispatchEvent(new Event("afterprint"));
  }; });
  else if (kind === "dnd" || kind === "hold") await dragTo(page, rest, sel, kind === "hold");
  else return false;
  return true;
}
/** 場面の一時フォルダの名（起こすたびに違う） */
const steady = (v) => JSON.parse(JSON.stringify(v).replace(/\/tmp\/(tpa-ui|ls-scene)-[^/"]+/g, "（場面）"));
/** 焼く答えの、PC と人と版で変わる字を印に替える（更新履歴の中身は版ごとに増えるので、Web と比べるだけで焼かない） */
const bake = ({ tips: [me, app], over, leave, ...a }) => {
  const mark = ([k, v, more]) => ({ ログインID: [k, "《この人》", more], PC名: [k, "《この PC》", "《取り方》"], 版: [k, "《版》", more] }[k] || [k, v, more]);
  const own = (o) => o && { ...o, ...(o.me && { me: o.me.map(mark) }), ...(o.entries && { entries: o.entries.length > 0, version: "《版》" }), ...(o.menu && { menu: o.menu.map(([n, t, ...r]) => [n, t.replace(/\d+\.\d+\.\d+/, "《版》"), ...r]) }) };
  const ban = leave.ban && [leave.ban[0].map(([k, v]) => [k, k === "対象" ? "《この PC》 ／ 《この人》" : v]), leave.ban[1]];
  return { ...a, leave: { ...leave, ban }, tips: [me.replace(/^.* ／ .*(?=・[^・]*・マスタ編集)/, "《この人》 ／ 《この PC》"), app], over: own(over) };
};
/** いま焦点のある、見出しの帯と知らせの帯の所の名前（ほかの所は空） */
const focusOf = (page) => page.evaluate(() => {
  const e = document.activeElement, d = e.dataset;
  // 開いた面の中の焦点は、面の側の決まり（面は開いた所の外に置く）
  if (document.querySelector("#mePop:not(.hidden), #appMenu:not(.hidden)")) return "";
  if (e.closest(".screen-tabs")) return d.screen ? `tab=${d.screen}` : "tab-more";
  if (d.upd) return { more: "updMore", go: "updGo", how: "updHow" }[d.upd];
  return "recLater" in d ? "recLater" : "recGo" in d ? "recGo" : ["verBadge", "verNew", "meChip", "masterBtn", "appBtn", "quitBtn"].find((id) => id === e.id) || "";
});
/** Tab で進んだ筋書きだけ、焦点の所も比べる（GPUI の見せる値は、ほかの筋書きでは空） */
/** 印刷した 1 枚。時刻は、形だけを見る */
const sheets = (l) => l?.map(([left, right, size]) => [left, right.replace(/^\d{4}\/\d\d\/\d\d \d\d:\d\d/, "《時刻》"), size]);
const webOf = async (page, mine) => { const printed = sheets(await page.evaluate(() => window.__printed)), focus = mine.tabbed && (await focusOf(page)); return { ...(await textOf(page)), ...(printed && { printed }), ...(focus && { focus }) }; };
const textOf = (page) => page.evaluate(() => {
  const all = (s, at = document) => [...at.querySelectorAll(s)], tx = (e) => (e ? e.textContent.trim() : "");
  const tabs = all(".screen-tabs [data-screen]:not([data-denied]):not([data-ingroup])"), menu = document.querySelector(".tpa-menu"), mark = document.querySelector(".tpa-sort-mark");
  const open = (s) => { const e = document.querySelector(s); return e && !e.classList.contains("hidden") ? e : null; };
  const TPA_NOTES = "この PC へ 3.9.0 を写しました。";   // 筋書きの notes の字
  const flat = (t) => t.replace(/\s+/g, ""), seen = (b) => b.getClientRects().length > 0;
  const am = open("#appMenu"), me = open("#mePop"), sc = open("#shortcutModal"), cl = open("#changelogModal");
  const over = () => {
    if (am) return { menu: all("button", am).map((b) => [tx(b.querySelector("b")), tx(b.querySelector("small")), b.disabled, b.classList.contains("is-warn")]) };
    if (me) return { me: all("dt", me).map((t) => { const d = t.nextElementSibling, s = tx(d.querySelector("small")); return [tx(t), tx(d).slice(0, tx(d).length - s.length), s]; }), note: tx(me.querySelector(".me-note")) };
    if (sc) {
      const [dir, ...paths] = all(".sc-where code", sc).map(tx), msg = sc.querySelector("#scMsg");
      return { title: tx(sc.querySelector("h3")), lead: tx(sc.querySelector("#scBody > div")), notes: all("li", sc).map(tx), dir, why: sc.querySelector("#scGo").title,
        places: all(".sc-places span", sc).map((s, i) => [tx(s.firstChild), !!s.querySelector(".ok"), paths[i]]), btns: all(".sc-acts button", sc).filter(seen).map(tx),
        msg: msg.classList.contains("hidden") ? null : [msg.classList.contains("ok"), flat(tx(msg))] };
    }
    if (cl) {
      const at = cl.querySelector("#clShortcut")?.parentElement, dir = at && tx(at.querySelector("code")), box = cl.querySelector("#clUpdate:not(.hidden)");
      const rows = box ? all(".cl-update-row", box).filter((r) => r !== at).map((r) => [tx(r.querySelector(".cl-update-text")), r.querySelector("#clApply")]) : [];
      const tone = (box?.className.match(/tone-(\w+)/) || [])[1], main = rows.find(([t]) => t !== TPA_NOTES);
      return { version: tx(cl.querySelector(".cl-ver")), about: [main ? [tone[0].toUpperCase() + tone.slice(1), flat(main[0]), main[1] && tx(main[1])] : null, rows.some(([t]) => t === TPA_NOTES) ? [TPA_NOTES] : []],
        box: at ? [tx(at.querySelector(".cl-update-text")).replace(`（${dir}）`, ""), dir] : null,
        entries: all(".cl-entry", cl).map((e) => [tx(e.querySelector("h4").firstChild), tx(e.querySelector("small")), !!e.querySelector(".cl-now"), all("li", e).map(tx)]) };
    }
    return null;
  };
  const ask = document.querySelector(".us-card"), ban = document.querySelector("#banCover"), ub = document.querySelector("#updBand");
  const leave = {
    ask: ask && { title: tx(ask.querySelector("h3")), what: tx(ask.querySelector(".us-body p")).replace("前に、次の変更をどうしますか。", ""), list: all("li", ask).map(tx), notes: all(".us-act small", ask).map(tx), err: tx(ask.querySelector(".us-err")) },
    ban: ban && [all("dt", ban).map((t) => [tx(t), tx(t.nextElementSibling)]), !!ban.querySelector(".ban-dirty")],
    order: ub && [tx(ub.querySelector("b")).replace(" へ更新します", ""), tx(ub.querySelector(".upd-why")), tx(ub.querySelector(".upd-sp").nextElementSibling), all("button", ub).map(tx)],
    going: !!window.__tpaQuitting,
  };
  const conn = document.querySelector("#conn"), ver = document.querySelector("#verNew"), cut = open("#revokedBar"), rec = document.querySelector("#recBand:not([hidden])");
  const notice = { link: [tx(conn), conn.title.replace("バックエンドとの接続状態", "アプリ（窓）と接続中")], cut: cut && tx(cut),
    tag: ver.classList.contains("hidden") ? null : [tx(ver), /^開き直して/.test(tx(ver)) ? "" : ver.title, ver.classList.contains("is-rec") ? "Recommend" : ver.classList.contains("is-ready") ? "Ready" : "Old"],
    rec: rec && [tx(rec.querySelector("b")).replace("推奨アップデート ", ""), tx(rec.querySelector(".rec-note")), tx(rec.querySelector("[data-rec-go]")) !== "取り込みの様子"] };
  return {
    notice, leave, over: over(), tips: [document.querySelector("#meChip").title, document.querySelector("#appBtn").title], role: tx(document.querySelector("#meChip")), dot: !document.querySelector("#appDot").hidden,
    tabs: tabs.filter((b) => b.getClientRects().length).map((b) => tx(b.querySelector(".tab-name")) + (b.getAttribute("aria-selected") === "true" ? "*" : "")),
    // 「最初の画面」の言い添えは、並べ替えた後は本当でないので GPUI は言わない
    tabTips: tabs.map((b) => b.title.replace("最初の画面。", "")),
    more: +(tx(document.querySelector(".tab-more")).match(/\d+/) || [0])[0],
    menu: menu ? { head: tx(menu.querySelector(".tm-head")), rows: all("button", menu).map((b) => [tx(b.querySelector("span").firstChild), b.classList.contains("is-on"), b.disabled, b.title, tx(b.querySelector("kbd"))]) } : null,
    // 引いている間の、差し込む線の所（並びの番号の前）
    line: mark ? tabs.filter((b) => b.getBoundingClientRect().left + 1 < mark.getBoundingClientRect().left + 2).length : null,
    edit: document.querySelector(".tab-edit")?.value ?? null,
    memo: TPA.local.get("tpa.tabs.v1", {}) || {},
  };
});
/** 名前を直している間、狭い窓では、GPUI は欄で広がった分だけ後ろのタブを「ほか」へ移す（今の画面は右の端の「終了」を押し出す）。そのときは並びの数を比べない。
    付け替えた長い名前をもう少し切れば全部並ぶとき、GPUI は「ほか」へ隠さずに切る（どの画面も 1 手で開ける）ので、そのときも比べない。
    版の横の札が出て帯が詰まったときは、札と字の幅の差で GPUI のほうがタブを多く見せることがある（少なく見せたら落とす） */
/** 作った後の窓は、GPUI は場所ごとの有無とボタンの名も直す（今の画面は、作る前の「✕ ありません」と「作る」を残す） */
const after = (v) => (v.over?.msg ? { ...v, over: { ...v.over, places: v.over.places.length, btns: v.over.btns.length } } : v);
/** 起動してすぐ止められた PC では、今の画面は自分の名をまだ読んでいない（「- ／ -」）。開き直している間は、GPUI の帯はその事だけを言う */
const told = (v) => {
  const { ban, order, ...rest } = v.leave, going = order?.[3].find((t) => /^開き直して/.test(t));
  return { ...v, leave: { ...rest, ban: ban && [ban[0].filter(([k]) => k !== "対象"), ban[1]], order: going ? [order[0], order[1], "", [going]] : order } };
};
const folded = (web, got) => (v) => (web.edit === null && !(web.more && !got.more) && !(web.notice.tag && got.more < web.more) ? v : { ...v, tabs: undefined, more: undefined });
await runActs({
  name: "head", what: "見出しの帯", sel, press, webOf,
  gpuiOf({ strip, appbox, focus, printed }) {
    if (!strip) return null;
    const { tips, ...tabs } = strip, got = steady({ ...tabs, tabTips: tips, ...appbox, ...(printed && { printed: sheets(printed) }), ...(focus && !focus.startsWith("db-") && { focus }) }), msg = got.over?.msg;
    if (got.over?.about?.[0]) got.over.about[0][1] = got.over.about[0][1].replace(/\s+/g, "");
    if (msg) { const [ok, words, made, no] = msg; got.over.msg = [ok, [words, ...made, ...(no.length ? ["作れなかったもの:", ...no] : [])].join("").replace(/\s+/g, "")]; }
    return { keep: bake(got), fit: (web) => [steady(web), got].map(folded(web, got)).map(after).map(told) };
  },
});
