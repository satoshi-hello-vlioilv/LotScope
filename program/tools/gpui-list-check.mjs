// 評価関数（開発用。版 3.199.0。GPUI 移し 段 G3）: GPUI の一覧の見せる値を、今の Web の画面の DOM の字と突き合わせる。
//   node program/tools/gpui-list-check.mjs [大きさ…] [--bless] [--only 字] [--web-shots フォルダ]
//   大きさ（1728x1152 など）を渡すと、その大きさだけを比べる（CI は大きさごとに分けて並べる）。--bless と渡すと、その大きさの答えだけを書き換える。無ければ全部
// 前に組んでおく物: cd desktop && cargo build --example ui_serve && cargo build -p lotscope-ui --example vm_dump（TPA_VM_DUMP で替えられる）
//
// 筋書きの表 program/tests/fixtures/gpui_list_acts.json の筋書きごとに、両方の画面で同じ印を押し、押した後の字を大きさごとに比べる:
// 1. 見出しの 2 段目（元の札）・件数・元データの札・選んでいる表・当たる行が無い知らせ
// 2. 列の並び・見出しの名前・並べ替えの向き・幅の固定・目印の色・見出しの右クリックの面・幅（字体をそろえて測る。差は 1px まで: ちょうど 0.5px の丸めが、測る側の小さな誤差で分かれる）
// 3. GPUI の窓に見えている行（番号と、列ごとの字）。Web は同じ番号の行まで送って読む
// 4. 押せる物の形の崩れ（vm_dump の layout）・書き出した Excel のファイルの名前と中身（xlsx-parts.mjs。書き出した時刻はそろえる）
// 5. 焼いた答え program/tests/fixtures/gpui_vm_list.json（--bless で、Web と合ったときだけ書く。行は数と指紋。G8 で Web の画面を消しても残る）
// 筋書きに web（Web だけの手順）を書くときは理由 why が要る。全部合えば終了コード 0
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { launch, answered, parseView, sleep, upload, ownedWork, removeWork, PROGRAM } from "./ui-harness.mjs";
import { fontConf, fontsOk } from "./gpui-fonts.mjs";
import { comparable, exported, samePicture, setting, unzip, watchPictures } from "./xlsx-parts.mjs";

const argv = process.argv.slice(2), arg = (k) => { const i = argv.indexOf(k); return i >= 0 ? argv[i + 1] : null; };
const BLESS = argv.includes("--bless"), ONLY = arg("--only"), SHOTS = arg("--web-shots") && path.resolve(arg("--web-shots"));
const FIX = path.join(PROGRAM, "tests", "fixtures"), BAKED = path.join(FIX, "gpui_vm_list.json"), ACTS_FILE = path.join(FIX, "gpui_list_acts.json");
const DESKTOP = path.resolve(PROGRAM, "..", "desktop");
const EXE = process.env.TPA_VM_DUMP || path.join(DESKTOP, "target", "debug", "examples", os.platform() === "win32" ? "vm_dump.exe" : "vm_dump");
const DOC = JSON.parse(fs.readFileSync(ACTS_FILE, "utf8")), ACTS = DOC.acts.filter((a) => !ONLY || ONLY.split("|").some((x) => a.name.includes(x)));
if (BLESS && ONLY) { console.log("NG  --only と --bless は一緒に使えません（焼いた答えは全部の筋書きで書く）"); process.exit(1); }

const ALL = DOC.sizes, SIZES = argv.filter((a) => /^\d+x\d+$/.test(a));
if (SIZES.some((s) => !ALL.includes(s))) { console.log(`NG  筋書きの表に無い大きさ: ${SIZES.filter((s) => !ALL.includes(s)).join("・")}（ある物: ${ALL.join("・")}）`); process.exit(1); }
if (SIZES.length) DOC.sizes = SIZES;

let n = 0, bad = 0;
const check = (name, ds) => { n++; if (ds.length) { bad++; console.log(`NG  ${name}\n    ${JSON.stringify(ds.slice(0, 8)).slice(0, 1600)}`); } else console.log(`OK  ${name}`); };
const clock = (t) => t.replace(/\d+\/\d+ \d+:\d+/, "M/D hh:mm");
/** 違う所（道と両方の値） */
function diff(web, gpui, at = "") {
  if (web && gpui && typeof web === "object" && typeof gpui === "object")
    return [...new Set([...Object.keys(web), ...Object.keys(gpui)])].flatMap((k) => diff(web[k], gpui[k], `${at}.${k}`));
  return web === gpui ? [] : [{ at, web, gpui }];
}
/** 列の幅の 1px までの差は、同じとみなす */
// まとめている間は、1 列目（見出しの字・字下げ）と段の列（太い字・件数）を、どちらも中身が入る幅まで広げる（広げ方が違うので比べない）
const eased = (w, g) => { const wide = (i, c) => g.group && (!i || g.group.some((l) => c[0] === l.slice(0, -1).trim()));
  // 表示列のファイルを読んだ結果は、今の画面は窓の足元の 1 行、新しい画面はほかの設定と同じ知らせ（view/saved.rs）に出す
  const panel = w.panel && /^読み込(みました（|めませんでした)/.test(w.panel.note) ? { panel: { ...w.panel, note: g.panel?.note } } : {};
  // 列を作った・消した・式を外したことは、新しい画面だけが足元で言う（式に誤りのある断りも）
  if (panel.panel == null && w.panel && /(作りました|変換表を \d+ つ当てました|元に戻しました|既定に戻しました|削除しました|外しました)/.test(g.panel?.note ?? "")) panel.panel = { ...w.panel, note: g.panel.note };
  // 戻せることは、今の画面は言葉で、新しい画面は知らせの隣の「元に戻す」で伝える
  if (panel.panel == null && w.panel && g.panel) panel.panel = { ...w.panel, note: w.panel.note.replace("（保存するまでは元に戻せます）", "") };
  // ルールで作る列の「値のある行・値の種類」: 今の画面は全部の行をサーバーに尋ねて数え、新しい画面は読み込んだ行で試した件数を作り方の段に出す
  const d = (panel.panel ?? w.panel)?.detail;
  if (/^ルールで決まる/.test(d?.kind ?? "") && g.panel?.detail?.kind === "ルールで決まる値") panel.panel = { ...(panel.panel ?? w.panel), detail: { ...d, kind: g.panel.detail.kind, have: g.panel.detail.have } };
  return { ...w, ...panel, cols: w.cols.map((c, i) => { const x = g.cols[i]?.[3]; return [...c.slice(0, 3), Math.abs(c[3] - x) <= 1 || wide(i, c) ? x : c[3]]; }) }; };
/** 右クリックの面の、比べる物（隠した列だけの面は今の画面に無い） */
const menuOf = (m) => (m && m.col ? { head: m.head, width: m.col.width, locked: m.col.locked, tint: m.col.tint, tinted: m.col.tinted, filtered: m.col.filtered, hidden: m.hidden.map((h) => h[1]) } : null);
/** 「表示列」の窓の、比べる物（読み替え・変換表など、まだ移していない段は比べない） */
// 右クリックの面の言葉の違い（今の画面は、式を小窓で書くので「…」が付く）を、新しい画面の言葉にそろえる
const SAME = [["作り方を開く", "式を直す"], ["作り方を作る", "式を書く"], ["作り方（式）を付ける", "式で値を作り替える"], [/^選んだ作った列 (\d+) 列を削除$/, "作った列を削除（$1）"], ["削除できる列がありません", "作った列を削除"]];
const worded = ([n, ...x]) => [SAME.reduce((t, [a, b]) => t.replace(a, b), n.replace(/…$/, "")), ...x];
const panelOf = (p) => { if (!p) return null; const [v, m] = p, d = v.detail;
  return { title: v.title, chips: v.chips.map((c) => c.slice(1)), q: v.q || "", all: v.all, count: v.count, note: v.note, presets: v.presets, ask: v.ask,
    lines: v.lines.map((l) => [l.key, l.name, l.sel, l.focus, l.shown, l.made, l.changes.join("・"), [l.was, l.sample ?? "（値のある行がありません）"].filter((t) => t != null).join(" ")]),
    detail: d && { label: d.label, have: d.have, kind: d.kind, look: d.look, wide: d.wide, note: d.wide_note, width: d.width, data: d.data, head: d.head, fmt: d.fmt, format: d.made ? null : (({ patterns, unread, ...f }) => f)(d.format) },
    menu: m && [m.head, ...m.rows.flatMap((r) => (r.Item ? [[r.Item.label, r.Item.disabled]] : []))] }; };
/** 「表の見せ方」の面の、比べる物（並び・まとめ と そのほか は、まだ移していない） */
const viewOf = (v) => (v ? { pad: v.look.pad, gap: v.look.gap, over: v.look.over, pack: v.pack ?? -1, none: v.look.freeze === 0, heads: v.heads, sample: v.sample } : null);
/** 「値で絞る」の面の、比べる物 */
const said = (bits) => (bits || []).map((b) => Object.values(b)[0]).join("").replace(/\s+/g, " ").trim();
const filterOf = (p) => { if (!p) return null; const v = p.vf, c = v.conds;
  return { head: `${p.label}|${p.state}`, sort: p.list.sort, locked: p.list.locked, search: v.search, add: v.add, all: v.wait || v.err ? "" : `${v.all_label}${{ On: "*", Mixed: "~", Off: "" }[v.all]}`,
    rows: v.rows.map((r) => `${r.label}${r.count ?? ""}${r.on ? "*" : ""}${r.zero ? "0" : ""}`), err: v.err, more: v.more || "",
    conds: c && { open: c.open, small: c.small, rows: c.open ? c.rows.map((r) => `${r.op}|${r.value}|${r.off ? "-" : ""}|${said(r.read)}${r.hits || ""}`) : [], add: c.open ? c.add || "" : "" }, ok: p.ok, clear: p.clear }; };
/** スライサーの、比べる物（値が無い札の知らせは今の画面に無い。知らせの句点は見ない） */
const slicerOf = (s) => s && { ...s, cards: s.cards.map((c) => ({ ...c, say: /^(値がありません|当てはまる値)/.test(c.say) ? "" : c.say.replace(/。$/, "") })) };
// 「初期設定に戻す」の行は題だけを比べる（いつ・だれが配ったかは、流した時刻と、ほかの大きさの筋書きが先に配ったかで変わる）
const noDay = ([n, ...x]) => (n === "初期設定に戻す" ? [n] : [n, ...x]);
/** GPUI の見せる値を、比べる形に */
// 当たる行が無いときの知らせは、スライサーの選びも書く（今の画面は書かないので外して比べる）
const gOf = (v) => ({ bar: barOf(v.bar), size: `${v.size}%`, count: v.count, fresh: clock(v.fresh[0]), table: v.table, note: v.sliced.reduce((t, x) => t.replace(` ／ ${x}`, ""), v.note),
  cols: v.cols.map((c) => [c.label, c.sort ? (c.sort[1] ? "desc" : "asc") : v.group?.levels.some((l) => l[0] === c.label && l[1] === "≡") ? "first" : "", c.lot, Math.round(c.width)]),
  locked: v.cols.filter((c) => c.locked).map((c) => c.label), tints: Object.fromEntries(v.cols.filter((c) => c.tint != null).map((c) => [c.label, c.tint])), menu: menuOf(v.menu), panel: panelOf(v.panel), ...(v.ruling ? { ruling: v.ruling } : {}), look: v.look, view: viewOf(v.view), conds: v.conds.map((c) => `${c.column} ${c.words}`), short: v.short, filter: filterOf(v.filter), preset: { ...v.preset, ...(v.preset.set ? { set: v.preset.set.map(noDay) } : {}), menu: v.preset.menu && v.preset.menu.map(([a, b, c]) => [a, b.replace(/（いまの形のまま.*/, ""), c]) }, slicer: slicerOf(v.slicer), sliced: v.sliced, group: v.group && v.group.levels.map((l) => l.join(" ")),
  // 色付けの組（無ければ項ごと出さない）と、開いている面の作りかけ（当たる行の先読みは今の画面に無い）
  ...(v.marks.length ? { marks: v.marks.map((m) => [m.words, m.tone, m.row, m.on, m.count == null ? "" : m.count.toLocaleString("en")]) } : {}), ...(v.mark ? { mark: { conds: v.mark.conds, tone: v.mark.tone, row: v.mark.row, ok: v.mark.ok } } : {}),
  // まとめている間は、行の名（見出しは g 番号・行は r 番号）ごとに、形（見出しの深さ・省いた面・切れ目の線）と字
  ...(v.cards.length ? { cards: cardsOf(v.cards) } : {}), ...(v.drill ? { drill: v.drill } : {}), ...(v.pivot ? { pivot: pivotOf(v.pivot) } : {}),
  ...(v.work && !v.pivot ? { work: workOf(v.work) } : {}), ...(v.sched ? { sched: v.pivot ? { strip: schedOf(v.sched).strip } : schedOf(v.sched) } : {}),
  rows: v.pivot ? {} : Object.fromEntries(v.rows.map(([i, r], k) => [v.group ? v.group.at[k] : v.work?.at.length ? v.work.at[k] : i, r && [...(v.group ? [v.group.rows[k]] : []), ...r.map((x) => x.trim()), ...(v.paint[k] ? [v.paint[k]] : [])]])) });

/** 集計表・グラフ: 文・カラムの札（入れた役に *）・値の計算・形・月・表の見出しと初めの 30 行・下の行。見ていないときは項ごと出さない */
const pivotOf = (p) => ({ fields: p.fields.Rows.rows.map((r) => `${r.name}|${r.sub}|${["行", "列", "値"].filter((_, i) => r.btns[i] != null).map((w, _, l) => `${w}${r.btns[["行", "列", "値"].indexOf(w)] ? "*" : ""}`).join("")}`),
  sent: [p.sent.rows.map((c) => [c.name, c.part].filter(Boolean).join(" ")), p.sent.cols.map((c) => [c.name, c.part].filter(Boolean).join(" ")), p.sent.vals.map((c) => [c.name, c.agg].filter(Boolean).join(" "))], swap: p.sent.swap, sub: p.sub, grand: p.grand, clear: p.clear,
  band: (p.band?.items || []).map((x) => [x.name, x.bad || (x.out ? `${x.out.before}→${x.out.after}` : ""), x.quick || "", x.dec == null ? "" : String(x.dec)]), chart: p.chart.n, picks: p.picks.map(([g, l]) => `${g}: ${l.map((x) => `${x.form.n}${x.form.on ? "*" : ""}${x.fit ? " 向く" : ""}`).join("・")}`),
  at: p.at && p.at[1][p.at[0]], labels: p.labels, bin: p.bin && [String(p.bin[0]), p.bin[1]], split: p.split, months: p.months && { cur: p.months.list.find((x) => x[0] === p.months.cur)[1], n: p.months.list.length, prev: p.months.prev != null, next: p.months.next != null }, notes: p.notes, empty: p.empty, hint: p.hint, table: p.table ?? null, ...kitOf(p.kit) });
/** すぐに見るの札（当てた * ・変えた ~・使えない x・最初に当てる ★）と「組み方」のボタン・開いた面の節 */
const kitOf = (k) => (k ? { quick: k.chips.map((c) => `${c.name}${c.star ? "★" : ""}${c.off ? "x" : { on: "*", moved: "~" }[c.mark] || ""}`), kit: `${k.name}${k.on ? "*" : k.name ? "（変えた）" : ""}`,
  kits: k.secs.map((s) => [s.lines.map((l) => `${l.pin ? "☑" : "☐"}${l.name}${l.star}|${ends(l.inside)}${l.now ? "*" : ""}${l.off ? "x" : ""}${l.edit ? " 直せる" : ""}`), s.lines.length ? "" : s.empty.replace("右で", "下で")]) } : {});

/** Web の印（GPUI の押せる物の名前 → 今の画面の要素） */
const sel = (name) => {
  const i = name.indexOf("="), k = i < 0 ? name : name.slice(0, i), v = JSON.stringify(name.slice(i + 1));
  return { tab: `.screen-tabs [data-screen=${v}]`, lh: `#llHead th[data-col=${v}] .th-in`, llSearch: "#llSearch", llTable: "#llTable", "ll-clear-all": "[data-ll-clear-all]",
    lc: `#lcList li[data-col=${v}]`, lcn: `#lcList li[data-col=${v}] .lc-name`, lcv: `#lcList li[data-col=${v}] .lc-vis`, "lc-chip": `#lcChips [data-chip=${i > 0 && name.slice(i + 1) === "all" ? '""' : v}]`,
    lcW: `input[name=lcW][value=${v}]`, lcAD: `input[name=lcAD][value=${v}]`, lcAH: `input[name=lcAH][value=${v}]`, lcK: `input[name=lcK][value=${v}]`, lcDec: "#lcDec", "lc-step": `.lc-step[data-step=${v}] h4`, lcInl: "#lcList .lc-inl input",
    lcClearq: "[data-clearq]", "vm-pack": `[data-pack="${{ ゆったり: "roomy", ふつう: "normal", 詰める: "tight", 最も詰める: "tightest" }[name.slice(i + 1)]}"]`, "vm-ov": `#llViewMenu [data-ov=${v}]`, "vm-fz": `[data-freeze=${v}]`, "ll-lens": `#llBody tr[data-i=${v}] .ll-lens`, "vm-lens": "#llFeatLens", us: `.us-card [data-us=${v}]`, menu: `.tpa-menu button:not([disabled]):has-text(${v})` }[k] || (/^(ll|lc)[A-Z]\w+$/.test(k) ? `#${k}` : null);
};
/** 見出しの 2 段目（同じグループの元の札・グループに入れる）と、一覧の拡大の刻み */
const inBar = (name) => {
  const [k, v = ""] = name.split(/=(.*)/s);
  if (k === "sd-blk") { const [eq, i] = v.split("|"); return `#llSched .sd-lane:has(.sd-ln:text-is(${JSON.stringify(eq)})) .sd-blk >> nth=${i}`; }
  return { "sd-pick": `#llSched [data-sd-pick="${v}"]`, "sd-kama": `#llSched .sd-kama [data-sd-kama="${v}"]`, "sd-flow": "#llSched [data-sd-tl]", "wk-mode": `[data-wk-mode="${v}"]`, "wk-basis": `[data-wk-basis="${v}"]`, "wk-order": "[data-wk-order]", "wk-zero": "[data-wk-zero]", "wk-total": "[data-wk-total]", "wk-start": "[data-wk-start]", "wk-day": `[data-wk-day="${v.split("|")[0]}"]${v.includes("|") ? `[data-wk-shift="${v.split("|")[1]}"]` : ":not([data-wk-shift])"}`, "ll-plus": `#llBody tr[data-i="${v}"] .wk-plus`, "wk-unpick": "[data-wk-unpick]", "vm-tick": `#llZoomSteps [data-step="${v}"]`, eq: `#llEquipBar .eq-chip:has-text(${JSON.stringify(v)})`, "ll-src-join": "[data-ll-ingroup]", "ll-src-to": `.tpa-menu button:has-text(${JSON.stringify(v)})` }[k] || null;
};
/** 2 段目の、比べる物: 札の名（選んだ札に *。設備は、見つからない札に !・更新が止まった札に ~）か、共有のファイルの名とグループに入れられるか */
const barOf = (b) => (b?.Sched ? [...b.Sched.chips.map((c) => c.name + (c.on ? "*" : "")), b.Sched.auto, !!b.Sched.url] : b?.Equips ? b.Equips.chips.map((c) => `${c.name}${c.on ? "*" : ""}${c.off ? "!" : ""}${c.stale ? "~" : ""}`) : b?.Group ? b.Group.map((c) => c.name + (c.on ? "*" : "")) : b?.One ? [b.One.file, !!b.One.groups] : null);
/** スケジュールの上の段: 主の数・札〈選んだ札に *〉・時刻〈取った時刻は回ごとに替わるので見ない〉・抜き出し方・知らせ・図〈目盛り・設備ごとの帯の字。淡い帯に -〉・釜番の札と、
    見えている行の区分の色・日付の境 */
const schedOf = (v) => { const s = v.strip, h = s?.hot, c = (x) => `${x.text} ${x.count} ${x.small}`.replace(/ +/g, " ").trim() + (x.on ? "*" : "");
  return { strip: s && { lead: s.lead, label: s.label, chips: s.chips.map(c), meta: s.meta.slice(0, 2).map((m) => m[1]), down: s.down,
    ...(h ? { rule: h.rule, notes: h.notes.join("／"), flow: h.flow && { ticks: h.flow.ticks.map((t) => t.text + (t.day ? "*" : "")), lanes: h.flow.lanes.map((l) => [l.eq, ...l.bands.map((b) => b.text + (b.dim ? "-" : ""))]) }, kama: h.kama.map(c) } : {}) },
    kinds: v.kinds.filter(([, k, t]) => k || t).map(([i, k, t]) => `${i} ${k ?? ""}${t ? " 境" : ""}`) }; };
const schedWeb = (page) => page.evaluate(() => {
  const S = document.querySelector("#llSched"), t = (e) => (e ? e.textContent.replace(/\s+/g, " ").trim() : "");
  if (S.hidden) return null;
  const c = (b) => { const x = b.cloneNode(true), n = x.querySelector("b"), m = x.querySelector("small"); n?.remove(); m?.remove(); return `${t(x)} ${t(n)} ${t(m)}`.replace(/ +/g, " ").trim() + (b.classList.contains("is-on") ? "*" : ""); };
  const L = S.querySelector(".sd-tl"), hot = S.dataset.mode === "hot", all = (e, q) => [...e.querySelectorAll(q)];
  const kinds = all(document, "#llBody tr[data-i]").flatMap((tr) => { const k = tr.matches(".sd-stop") ? "Stop" : tr.matches(".sd-inspect") ? "Inspect" : tr.matches(".sd-self") ? "Own" : "", d = tr.matches(".sd-daybreak"); return k || d ? [`${tr.dataset.i} ${k}${d ? " 境" : ""}`] : []; });
  return { strip: { lead: [t(S.querySelector(".sd-lead b")), t(S.querySelector(".sd-lead span"))], label: t(S.querySelector(".sd-row .sd-klab")), chips: all(S, ".sd-row .sd-kchip").map(c), meta: all(S, ".sd-meta b").slice(0, 2).map(t), down: !!S.querySelector(".sd-err"),
    ...(hot ? { rule: t(S.querySelector(".sd-rule")).replace("抜き出し方: ", ""), notes: t(S.querySelector(".sd-notes")), flow: L && { ticks: all(L, ".sd-axis span").map((e) => t(e) + (e.matches(".is-day") ? "*" : "")), lanes: all(L, ".sd-lane").map((l) => [t(l.querySelector(".sd-ln")), ...all(l, ".sd-blk").map((b) => t(b) + (b.matches(".is-dim") ? "-" : ""))]) }, kama: all(S, ".sd-kama .sd-kchip").map(c) } : {}) }, kinds };
});
/** 作業でまとめる: まとめ方・開いた分割・右の欄（題・説明・案内・表の見出しと合計と日の行〈押した所に *〉・選びの欄）。切り替えが無ければ項ごと出さない */
const workOf = (w) => { const c = (x) => `${x.text}${x.small}${x.on ? "*" : ""}`, p = w.pane, name = (l, k) => l.find((x) => x[0] === k)?.[1] ?? k;
  return { mode: w.mode, plus: w.plus.map(([i, n, on]) => `${i} ${on ? "－" : "＋"}${n}`), pane: p && (p.lost ? { title: p.title, start: p.start } : { title: p.title + (p.sum && `・${p.sum}の合計`), order: p.desc ? "新しい順 ▼" : "古い順 ▲", sub: p.sub, pattern: p.pattern, cal: p.cal, total: name(p.total[1], p.total[0]), ask: p.ask != null, notes: p.notes,
    zero: p.zero, filled: p.filled, heads: p.heads.map(c), sums: p.sums.map(c), days: p.lines.map((l) => `${l.on ? "*" : ""}${l.cells.map(c).join(" ")}`), start: p.start }) }; };
const workWeb = (page) => page.evaluate(() => {
  const S = document.querySelector("#llWorkSwitch"), P = document.querySelector("#llWork"), t = (e) => (e ? e.textContent.replace(/\s+/g, " ").trim() : ""), all = (q, e = P) => [...e.querySelectorAll(q)];
  if (!S || S.hidden || !S.offsetParent) return null;
  const x = (e) => (e.matches(".wk-empty *") && e.matches("th") ? t(e) : [...e.querySelectorAll("b, small, .wk-sumv").length ? [t(e).replace(/ /g, "")] : [t(e)]][0]) + (e.matches("td.is-pick") ? "*" : "");
  const T = P.querySelector(".wk-pv"), total = P.querySelector("[data-wk-total]"), cal = P.querySelector("[data-wk-basis][aria-checked=true]"), start = P.querySelector("[data-wk-start]"), notes = all(".wk-note").filter((e) => !e.matches(".is-ask")).map(t);
  const starts = start && [start.value, [...start.options].map((o) => o.value).filter(Boolean)];
  const pane = P.hidden ? null : !T ? { title: t(P.querySelector(".wk-title")), start: starts } : { title: t(P.querySelector(".wk-title")), order: t(P.querySelector("[data-wk-order]")), sub: t(P.querySelector("p.wk-sub")), pattern: t(P.querySelector(".wk-meta b")), cal: cal ? cal.dataset.wkBasis === "cal" : null,
    total: total.value ? total.selectedOptions[0].text : "", ask: !!P.querySelector(".wk-note.is-ask"), notes, zero: P.querySelector("[data-wk-zero]").checked, filled: +t(P.querySelector(".wk-zero small")).replace(/\D/g, ""),
    heads: [...T.querySelectorAll("thead tr:first-child th")].map(x), sums: [...T.querySelector(".wk-sum").children].map(x), days: [...T.querySelectorAll("tbody tr")].map((r) => (r.matches(".is-pick") ? "*" : "") + [...r.children].map(x).join(" ")), start: starts };
  return { mode: S.querySelector("[data-wk-mode][aria-checked=true]").dataset.wkMode, pane, plus: [...document.querySelectorAll("#llBody .wk-plus")].map((b) => `${b.closest("tr").dataset.i} ${b.getAttribute("aria-expanded") === "true" ? "－" : "＋"}${t(b).slice(1)}`) };
});
/** 焼く形: 0 件の日は今日まで並ぶので、毎日変わる。作業のあった日だけにする */
const workBaked = (w) => (w?.pane?.zero ? { ...w, pane: { ...w.pane, filled: 0, sums: ["合計", ...w.pane.sums.slice(1)], days: w.pane.days.filter((d) => !/^\S+ (– )*0( –)*$/.test(d)) } } : w);
/** 見出しの右クリックの面の中（目印の色は名前で引く） */
const inMenu = (name) => {
  const [k, v] = [name.slice(0, name.indexOf("=")), JSON.stringify(name.slice(name.indexOf("=") + 1))];
  return { cm: `.ll-colmenu [data-a=${v}]`, "cm-show": `.ll-colmenu [data-show=${v}]`, "cm-tint": `.ll-colmenu .cm-tint[aria-label=${v}]`, lw: `#llHead th[data-col=${v}] .col-resize` }[k] || null;
};
/** 見出しの下の ▾・「値で絞る」の面の中・効いている条件 */
const inFilter = (name) => {
  const [k, v] = name.split(/=(.*)/s), q = JSON.stringify(v ?? "");
  return { lf: `#llHead th[data-fcol=${q}] .ll-fbtn`, llCondBtn: "#llCondBtn", condx: `[data-cond-x=${q}]`, llClearFilters: "#llClearFilters", "vf-v": `.vf-pop [data-vf-v=${q}]`, "vf-sort": `.vf-pop [data-vf-sort=${q}]`,
    "vf-op": `.vf-crow[data-i=${q}] [data-vf-op]`, "vf-val": `.vf-crow[data-i=${q}] [data-vf-val]`, "vf-cdel": `[data-vf-cdel=${q}]` }[k] || (/^vf-/.test(k) ? `.vf-pop [data-${k}]` : null);
};
/** プリセットのボタン・切り替えの面・登録した条件の窓（登録の印は毎回変わるので、並びの番号で引く） */
const inPreset = (name) => {
  const [k, v] = name.split("="), nth = (s) => `:nth-match(${s}, ${+v + 1})`;
  return { llPresetBtn: "#llPresetBtn", llPresetManage: "#llPresetManage", llPresetModalClose: "#llPresetModalClose", "cond-save": `[data-cond-save="${v}"]`, pk: nth("[data-preset-key]"),
    "pm-group": nth("#llPresetRows .ll-pm-group"), "pm-lock": nth("#llPresetRows .ll-pm-lock"), "pm-apply": nth("#llPresetRows .ll-pm-apply"), "pm-del": nth("#llPresetRows .ll-pm-del"),
    llViewSave: "#llViewSave", "vw-name": nth("#llViewRows .ll-pm-vname"), "vw-apply": nth("#llViewRows .ll-pm-vapply"), "vw-put": nth("#llViewRows .ll-pm-vput"), "vw-del": nth("#llViewRows .ll-pm-vdel") }[k] || null;
};
/** 表示の設定の面・明細から開いた帯（明細はダッシュボードの数を押して開く） */
const inSet = (name) => {
  const [k, v] = name.split(/=(.*)/s), at = (v ?? "").indexOf("|");
  return { dr: `#dashGrid .db-p[data-id=${JSON.stringify((v ?? "").slice(0, at))}] [data-dr=${JSON.stringify((v ?? "").slice(at + 1))}]`, "db-edit": `#dashGrid .db-p[data-id=${JSON.stringify(v ?? "")}] .db-ph [data-db-edit]`, "db-editmode": "[data-db-editmode]", "db-saveas": "[data-db-saveas]", "db-savename": ".db-pop #dbSaveName", "db-dosave": "[data-db-dosave]", "db-leave": "[data-db-leave]", "de-src": "#dbEditor [data-de-src]", "de-apply": "#dbEditor [data-de-apply]", "dd-list": "#dashDrill [data-dd-list]", "ll-drback": "[data-ll-drback]", "ll-droff": "[data-ll-droff]" }[k]
    || (/^pf-(export|import|reset|publish)$/.test(k) ? `#llProfileMenu [data-act=${k.slice(3)}]` : null);
};
/** 押すとファイルが出る物・設定のファイルを選ばせる物・頁を開き直す物 */
const OUT = /^(llExcelBtn|llArrExport|lcExport|pf-export)$/, IN = /^(llArrImport|lcImport|pf-import)$/, REOPEN = /^pf-(import|reset)$/;
/** 頁ごとの、次に選ぶ設定のファイル */
const GIVEN = new Map();
/** スライサーの面（足す所は選びの欄なので press で選ぶ。0 件・並び・札の並びは ⋯ の面の中） */
const inSlicer = (name) => {
  const [k, v] = name.split(/=(.*)/s), q = JSON.stringify(v ?? ""), card = (c, s) => `.sx-card[data-col=${JSON.stringify(c)}] ${s}`, [c, x] = (v ?? "").split(/\|(.*)/s);
  return { llSlicerBtn: "#llSlicerBtn", "sx-close": "#llSlicer [data-close]", "sx-to": `#llSlicer [data-place=${q}]`, "sx-v": card(c, `.sx-v[data-v=${JSON.stringify(x ?? "")}]`), "sx-all": card(v, "[data-all]"), "sx-clr": card(v, "[data-clr]"), "sx-rm": card(v, "[data-rm]"),
    "sx-ord": card(v, "[data-order-clear]"), "sx-q": card(v, ".sx-q"), "sx-show0": card(v, "[data-show0]"), "sx-menu": card(v, "[data-menu]"), "sx-grip": card(v, ".sx-grip"), "sx-vgrip": card(c, `.sx-v[data-v=${JSON.stringify(x ?? "")}] .sx-vgrip`), "sx-zoombtn": "#llSlicer [data-zoom]", "sx-zoom": `.sx-zoompop [data-${{ up: "zp", down: "zm", reset: "z100" }[v]}]`, "sx-card": `.sx-card[data-col=${q}]`, "sx-edge": "#llSlicerEdge", "sx-m": `.sx-menu button:has-text(${q})`,
    "tl-range": card(v, "[data-tl-edit]"), "tl-from": card(v, "[data-tl-from]"), "tl-to": card(v, "[data-tl-to]"), "tl-lo": card(v, '[data-tl-h="lo"]'), "tl-hi": card(v, '[data-tl-h="hi"]'), "tl-bin": card(c, `[data-tl-bin="${x}"]`) }[k] || null;
};
/** 集計表・グラフ（選ぶ欄は selectOption で選ぶ。札は「役:番号」） */
const inPivot = (name) => {
  const [k, v = ""] = name.split(/=(.*)/s), [role, i] = v.split(":"), q = JSON.stringify(v), at = v.split(/\|(.*)/s), chip = (r) => `.pv-slot[data-role=${r}] .pv-chip`;
  return { "pv-view": `[data-pv-view=${q}]`, "pv-add": `#lotListScreen [data-pv-add=${at[0]}][data-col=${JSON.stringify(at[1] ?? "")}]`, "pv-x": `[data-pv-x=${role}][data-i="${i}"]`, "pv-mx": `[data-pv-mx="${v}"]`, "pv-swap": "[data-pv-swap]", "pv-clear": "[data-pv-clear]", "pv-opt": `[data-pv-opt=${v}]`,
    "pv-part": `[data-pv-part=${role}][data-i="${i}"]`, "pv-agg": `[data-pv-agg="${v}"]`, "pv-month": "[data-pv-month]", "pv-mprev": '[data-pv-mstep="-1"]', "pv-mnext": '[data-pv-mstep="1"]', "pv-at": "[data-pv-chartat]", "pv-pick": "#llPvChartBtn", "pv-binw": "#llPivot [data-pv-binw]", "pv-binauto": "#llPivot [data-pv-binauto]", "pv-form": `[data-pv-chart=${q}]`, "pv-search": "#llPvSearch",
    "pv-slot": `.pv-slot[data-role=${v}]`, "pv-chip": `:nth-match(${chip(role)}, ${+i + 1})`, "pv-f": `.pv-f[data-dnd-col=${q}]`, "pv-quick": `.pv-bar [data-pv-quick=${q}]`, "pv-qpick": "#llPvPreset", "pv-papply": `[data-pv-papply=${q}]`, "pv-pin": `[data-pv-pin=${q}]`, "pv-pstd": `[data-pv-pstd=${q}]`, "pv-pover": `[data-pv-pover=${q}]`, "pv-pren": `[data-pv-pren=${q}]`, "pv-pdel": `[data-pv-pdel=${q}]`,
    "pv-pnew": "#llPvPName", "pv-psave": "[data-pv-psave]", "pv-pscope": `[name=llPvPScope][value=${q}]`, "pv-pquick": "#llPvPQuick", "pv-pfirst": "#llPvPStd", "pv-qleft": `[data-pv-qmove=${q}][data-d="-1"]`, "pv-qright": `[data-pv-qmove=${q}][data-d="1"]`, "pv-qreset": "[data-pv-qreset]", lcFxPivot: "#lcFxPivot",
    "pc-in": `#llPvHead [data-pc-in="${v}"]`, "pc-q": `#llPvHead [data-pc-qi="${role}"][data-pc-q=${JSON.stringify(i ?? "")}]`, "pc-dec": `#llPvHead [data-pc-di="${role}"][data-pc-dec="${i}"]` }[k] || null;
};
/** 「表示列」の窓の変換表の帯 */
const inConv = (name) => { const [k, v] = name.split(/=(.*)/s); return { lcConvGo: "#lcConv [data-cv-apply]", lcConvMore: "#lcConv [data-cv-more]", lcCv: `#lcConv [data-cv-pick=${JSON.stringify(v ?? "")}]` }[k] || null; };
/** まとめる段（今の画面は「表の見せ方」の面と、件数の横の帯。見出し行は番号で引く） */
const inGroup = (name) => {
  const [k, v] = name.split("="), q = JSON.stringify(v ?? "");
  return { gtab: "#llActiveTabs [data-kind=group]", look: `#llViewMenu [data-look=${q}]`, gall: `#llGroupBar [data-gall=${q}]`, gdir: `#llGroupBar [data-gdir=${q}]`, gx: `#llGroupBar [data-gx=${q}]`, gh: `#llBody tr[data-g=${q}] .ll-gtog`, lvd: `#llLevels .vm-lv[data-col=${JSON.stringify((v ?? "").split("|")[0])}] [data-lv-dir="${(v ?? "").split("|")[1]}"]` }[k] || null;
};
/** 色付け（今の画面は件数の横の「効いている物」のタブに凡例、「色付け」の面に組の並び） */
const inMark = (name) => {
  const [k, v] = name.split("="), nth = (s, i) => `:nth-match(${s}, ${+i + 1})`, item = (i, s) => `${nth("#llMarkMenu .mk-item", i)} ${s}`, at = k.match(/^(mk-tone|mk-to)(\d+)$/), cond = (s) => `.mk-cond[data-ci="${v}"] ${s}`;
  if (at) return item(at[2], at[1] === "mk-to" ? "[data-mk-target]" : `[data-mk-tone=${v}]`);
  return { mtab: "#llActiveTabs [data-kind=marks]", "mk-col": cond("[data-c-col]"), "mk-op": cond("[data-c-op]"), "mk-val": cond("[data-c-val]"), "mk-cx": cond("[data-c-x]"), "mk-add": "[data-c-add]", "mk-dtone": `[data-d-tone=${v}]`, "mk-dto": "[data-d-target]", "mk-go": "[data-mk-make]",
    "mk-on": item(v, "[data-mk-on]"), "mk-up": item(v, "[data-mk-up]"), "mk-x": item(v, "[data-mk-x]"), "mk-chip": nth("#llMarkSum .mk-chip", v) }[k] || null;
};
/** カード（k は開いた順の番号。今の画面の窓は開いた順に並ぶ） */
const inCard = (name) => {
  const [k, v = ""] = name.split(/=(.*)/s), [c, x] = v.split(/\|(.*)/s), box = (s) => `:nth-match(.ll-cardwin, ${+c + 1}) ${s}`, shelf = (a) => `#llCardShelf [data-sh=${a}][data-k="${v}"]`;
  return { lr: `#llBody tr[data-i="${v}"] td:nth-child(2)`, "cd-pin": box("[data-card=pin]"), "cd-prev": box("[data-card=prev]"), "cd-next": box("[data-card=next]"), "cd-x": box("[data-card=close]"), "cd-hide": box("[data-k=hideEmpty]"),
    "cd-design": box("[data-cf=pick]"), "cd-sib": box(`[data-k=sibs] button:nth-of-type(${x})`), "cd-tab": box(`.cfv-tab[title^=${JSON.stringify(`${x}（`)}]`), cv: `${box(`.cfv-sec.is-fold:has-text(${JSON.stringify(x ?? "")})`)}, ${box(`.cfv-i:has(> .cfv-l:text-is(${JSON.stringify(x ?? "")}))`)}`,
    "sh-pin": shelf("pin"), "sh-front": shelf("front"), "sh-x": shelf("x"), "sh-lay": "#llCardShelf [data-sh=lay]", "sh-diff": "#llCardShelf [data-sh=diff]", "sh-all": "#llCardShelf [data-sh=all]", lay: `.lk-laymenu [data-lay="${v}"]` }[k] || null;
};
/** カードの設計を直す所（今の画面は、足す・保存の選びがメニュー） */
const inCardEdit = (name) => {
  const [k, v = ""] = name.split(/=(.*)/s), q = JSON.stringify(v), side = (s) => `.cf-side ${s}`, st = (p, a, x) => `${p} [data-${a}=${k.slice(3)}][data-v="${x}"]`;
  if (/^ci-(fs|bold|color|bg|align|border|lab)$/.test(k)) return st(".cf-side", "st", v);
  if (/^cl-/.test(k)) return st(".cf-look", "lk", v);
  if (k === "ce-add" && v) return `.tpa-menu button > span:text-matches("^${v}(（|…|$)")`;
  return { "cd-edit": `:nth-match(.ll-cardwin, ${+v + 1}) [data-cf=edit]`, "ce-add": "[data-cf=add]", "ce-look": "[data-cf=look]", "ce-undo": "[data-cf=undo]", "ce-save": "[data-cf=save]", "ce-done": "[data-cf=done]",
    "ce-tab": "[data-tabadd]", "ce-tabname": ".cfv-tabin", "ce-tabx": ".cfv-tab[aria-selected=true] .cfv-tabx", "ce-rz": `.cfv-i.is-sel [data-rz=${v}]`, "ce-ask-drop": "[data-us=discard]", menu: `.tpa-menu button:not([disabled]):has-text(${q})`,
    "ci-label": side("[data-sd=label]"), "ci-text": side("[data-sd=text]"), "ci-expr": side("[data-sd=expr]"), "ci-col": side("[data-sd=col]"), "ci-tab": side("[data-sd=tab]"), "ci-shut": side("[data-sd=shut]"), "ci-fold": side("[data-sd=fold]"),
    "cs-name": "[data-sv=name]", "cs-std": "[data-sv=std]", "cs-ok": "[data-sv=ok]" }[k] || null;
};
/** カードの見せる値 */
const KIND = { field: "", combo: "式 ", text: "字 ", section: "■ ", dates: "日付 " };
const editOf = (e) => ({ name: e.name, dirty: e.dirty, undo: e.undo, sel: e.sel, at: e.at.map(([n, ...r]) => `${n} ${r}`), ask: e.ask,
  side: e.side && { head: e.side.head, label: e.side.label, what: e.side.what, note: e.side.note, fold: e.side.head.startsWith("見出し") || e.side.head.startsWith("畳める") ? e.side.fold : null, st: Object.values({ ...e.side.st, lab: /^(列|組み)/.test(e.side.head) ? e.side.st.lab : "" }).join("|") } });
const cardsOf = (l) => l.map((c) => ({ ...(c.edit ? { edit: editOf(c.edit) } : {}), lot: c.lot, sub: c.sub.replace(/^.*（開いたときの値）$/, "一覧にない行"), pinned: c.pinned, front: c.front, sibs: c.sibs.join(","), tabs: c.tabs.map(([n, k, on]) => `${n} ${k}${on ? "*" : ""}`), design: c.design, hide: c.hide,
  cells: c.cells.map((x) => `${KIND[x.kind]}${x.kind === "section" ? x.text : `${x.label}=${x.dates ? x.dates.map((d) => `${d.gap ? `${d.gap} ` : ""}${d.label} ${d.text.trim() || "—"}`).join("・") : x.text.replace(/\s+/g, " ").trim() || "—"}`}${x.diff ? " 違い" : ""}${x.open == null || c.edit ? "" : x.open ? " 開" : " 閉"}`) }));
/** 引いて置く（先の決まりは道具 scene.rs の dnd と同じ: +60 は横へ、|left・|right は先の左の端・右 1/4。hold は放さない） */
async function drag(page, rest, hold) {
  const [from, to0] = rest.split(">"), [, to, at] = to0.match(/^(.*?)(?:\|(left|right|end|low))?$/), box = async (n) => page.locator(inBar(n) || inPivot(n) || sel(n) || inMenu(n) || inSlicer(n) || inCard(n) || inCardEdit(n)).first().boundingBox();
  if (/^pv-f=/.test(from)) await page.locator(inPivot(from)).scrollIntoViewIfNeeded();
  const a = await box(from), x = /^pv-(chip|f)=/.test(from) ? a.x + 12 : a.x + a.width / 2, y = a.y + a.height / 2, b = /^[+-]/.test(to) ? null : await box(to);
  const dx = b ? { left: b.x + 4, right: b.x + b.width * 0.75 }[at] ?? b.x + b.width / 2 : x + Number(to);
  await page.mouse.move(x, y);
  await page.mouse.down();
  const dy = b && /^(lc|sx|pv)/.test(to) ? b.y + b.height * (at === "low" ? 0.75 : 0.5) : y;
  for (let i = 1; i <= 5; i++) await page.mouse.move(x + ((dx - x) * i) / 5, y + ((dy - y) * i) / 5);
  if (hold) return;
  await page.mouse.up();
  await sleep(400);   // 今の画面は、幅を放してから 0.3 秒後に確かめる
}
const calm = async (page) => { await sleep(400); await answered(page); await page.waitForFunction(() => !document.querySelector("#lotListScreen.is-loading") && !document.querySelector(".vf-pop .vf-wait"), null, { timeout: 30000 }); await sleep(150); };
/** 組み方の中身: 今の画面は行と形だけ、新しい画面は列と値も言うので、はじめ（行）と終わり（形）を比べる */
function ends(x) { const p = x.split(/ [·・] /); return p.length > 1 ? `${p[0]}・${p.at(-1)}` : x; }
/** 頁ごとの、書き出したファイル（名前と中身） */
const SAVED = new Map();
/** 頁ごとの、開いている選びの欄 */
const PICKING = new Map();
async function press(page, st) {
  const [, kind, rest] = st.match(/^(?:(type|pick|ask|shift|ctrl|wheel|dnd|hold|right|dbl|cdbl|key|file):)?(.*)$/s);
  if (kind === "file") { const at = rest.indexOf("|"); GIVEN.set(page, upload(rest.slice(0, at), rest.slice(at + 1))); return; }
  // 送るのは、比べるときに GPUI と同じ行まで送って読むので、ここではしない（送る量の決まりは画面ごとに違う）
  if (kind === "wheel" || (kind === "dnd" && /^ll-.bar/.test(rest))) return;
  if (kind === "dnd" || kind === "hold") { await drag(page, rest, kind === "hold"); await calm(page); return; }
  if (kind === "key") { await page.keyboard.press({ escape: "Escape", enter: "Enter", f2: "F2", up: "ArrowUp", left: "ArrowLeft", right: "ArrowRight", down: "ArrowDown", "alt+up": "Alt+ArrowUp", "alt+down": "Alt+ArrowDown", "shift+f10": "Shift+F10", "ctrl+pagedown": "Control+PageDown", "ctrl+pageup": "Control+PageUp", delete: "Delete", "shift+left": "Shift+ArrowLeft", "alt+shift+left": "Alt+Shift+ArrowLeft", "ctrl+z": "Control+z", "ctrl+s": "Control+s", "shift+ctrl+s": "Control+Shift+s" }[rest]); await calm(page); return; }
  const at = kind === "type" || kind === "ask" ? rest.lastIndexOf("=") : kind === "pick" ? rest.indexOf("|") : rest.length, name = rest.slice(0, at), text = rest.slice(at + 1);
  // 集計表の Excel は、今の画面では集計表の段のボタン
  if (/^wk-opt=/.test(name)) { await PICKING.get(page).selectOption(name.slice(7)); await calm(page); return; }
  const css = (name === "llExcelBtn" && (await page.locator("[data-pv-xlsx]:visible").count()) && "[data-pv-xlsx]") || inBar(name) || inPivot(name) || inConv(name) || sel(name) || inMenu(name) || inPreset(name) || inFilter(name) || inSlicer(name) || inGroup(name) || inMark(name) || inCard(name) || inCardEdit(name) || inSet(name);
  if (/^dr=/.test(name)) await page.waitForSelector(css, { state: "attached", timeout: 60000 });
  if (!css || !(await page.locator(css).count())) throw new Error(`押す所「${st}」がありません`);
  const el = page.locator(css).first();
  // 右の欄の選びは、今の画面では選びの欄（wk-opt= で選ぶ）
  if (/^wk-(total|start)$/.test(name)) { PICKING.set(page, el); return; }
  // 今の画面は、確かめを窓（confirm）で聞く。「ask:」で受ける
  const yes = (d) => d.accept(text);
  if (kind === "ask") page.on("dialog", yes);
  if (OUT.test(name)) { const f = await exported(page, el, SHOTS); SAVED.set(page, name === "llExcelBtn" ? comparable(f.name, unzip(f.bytes)) : setting(f.name, f.bytes.toString())); }
  else if (IN.test(name) || REOPEN.test(name)) {
    const back = REOPEN.test(name) ? page.waitForEvent("load", { timeout: 60000 }).then(() => page.waitForSelector(".screen-tabs [data-screen=list]")) : null;
    if (IN.test(name)) { const [fc] = await Promise.all([page.waitForEvent("filechooser"), el.click()]); await fc.setFiles(GIVEN.get(page)); } else await el.click();
    await back;
  }
  else if (kind === "ask") await el.click();
  else if (/^lcDec=/.test(name)) await el.selectOption(name.slice(6));   // 今の画面は選びの欄
  // 行の上はカードが覆うことがあるので、押した事だけを伝える
  else if (/^lr=/.test(name)) await el.dispatchEvent("dblclick", { ctrlKey: kind === "cdbl" });
  // 今の画面では、2 枚目のカードがカードの棚を覆う
  else if (/^(sh-|cd-|ce-tabx)/.test(name) && !kind) await el.dispatchEvent("click");
  else if (/^cd-design=/.test(name)) await el.selectOption(await el.evaluate((s, t) => [...s.options].find((o) => o.text.startsWith(`${t}（`)).value, text));
  else if (kind === "type") await el.fill(text);
  else if (kind === "pick") await (text.startsWith("期間:") ? el.evaluate((s, v) => { s.selectedIndex = [...s.options].findIndex((o) => o.value === v && o.dataset.kind === "time"); s.dispatchEvent(new Event("change", { bubbles: true })); }, text.slice(3)) : el.selectOption(text));
  // 帯の中へ送ってから（横に送った先の列の ▾ は、送り終えた所を押す）
  else if (/^lf=/.test(name)) { await el.scrollIntoViewIfNeeded(); await el.click(); }
  else if (kind === "right") await el.click({ button: "right" });
  else if (kind === "dbl") await el.dblclick();
  else await el.click({ shift: { modifiers: ["Shift"] }, ctrl: { modifiers: ["Control"] } }[kind] || {});
  page.off("dialog", yes);
  await calm(page);
}
/** 今の画面の集計表・グラフ（見ていなければ null） */
const pivotWeb = (page) => page.evaluate(`(() => { ${ends}; return (${pivotRead})(); })()`);
function pivotRead() {
  const P = document.querySelector("#llPivot"), t = (e) => (e ? e.textContent.replace(/\s+/g, " ").trim() : ""), $ = (s) => P.querySelector(s), all = (s, r = P) => [...r.querySelectorAll(s)];
  if (!P || P.hidden || !$("#llPvHead")) return null;
  const chip = (c) => { const s = c.querySelector("select"); return [t(c.querySelector("b")), s ? s.selectedOptions[0].text : ""].filter(Boolean).join(" "); }, ck = (k) => $(`[data-pv-opt=${k}]`)?.checked ?? null, msg = $("#llPvMsg"), mo = $("[data-pv-month]"), at = $("[data-pv-chartat]"), pop = document.querySelector(".pv-cgrp") && [...document.querySelectorAll(".pv-cgrp")];
  const pre = $("#llPvPreset"), box = document.querySelector("#llPvPresetPop"), has = (e, c) => e.classList.contains(c), said = (e) => t(e.querySelector("b")).replace(/ ?[★☆]$/, ""), star = (e) => t(e.querySelector(".pv-star"));
  const secs = box ? [...box.querySelectorAll(".pv-psec")].slice(1, -1).map((h) => { const l = []; let n = h.nextElementSibling; for (; n && has(n, "pv-pi"); n = n.nextElementSibling) l.push(n); return [l, l.length ? "" : t(n)]; }) : [];
  const kit = { quick: all(".pv-bar .pv-quick").map((b) => `${t(b.querySelector("span"))}${star(b)}${b.disabled ? "x" : has(b, "is-on") ? "*" : has(b, "is-moved") ? "~" : ""}`), kit: t(pre.querySelector(".pv-pname")).replace(/^: /, "") + (has(pre, "is-on") ? "*" : ""),
    kits: secs.map(([l, none]) => [l.map((r) => `${r.querySelector("[data-pv-pin]").checked ? "☑" : "☐"}${said(r)}${star(r)}|${ends(t(r.querySelector("small")))}${has(r, "is-now") ? "*" : ""}${has(r, "is-miss") ? "x" : ""}${r.querySelector(".pv-pact") ? " 直せる" : ""}`), none]) };
  const T = $(".pv-table"), own = (e) => [...e.childNodes].filter((x) => x.nodeName !== "SMALL").map((x) => x.textContent).join("").trim();
  return { fields: all("#llPvFields .pv-f").map((f) => `${t(f.querySelector("b"))}|${t(f.querySelector("small") || f.querySelector(".fx-l .nw"))}|${all("button.pv-r", f).map((b) => t(b) + (b.classList.contains("on") ? "*" : "")).join("")}`),
    sent: ["rows", "cols", "vals"].map((r) => all(`.pv-slot[data-role=${r}] .pv-chip`).map(chip)), swap: !$("[data-pv-swap]").disabled, sub: ck("sub"), grand: ck("grand"), clear: !$("[data-pv-clear]").disabled,
    band: all("#llPvHead .pc-item").map((x) => [t(x.querySelector(".pc-name")), t(x.querySelector(".pc-out")).replace(/ ?→ ?/, "→"), t(x.querySelector(".pc-q.on")), x.querySelector(".pc-dec .on")?.dataset.pcDec ?? ""]), chart: t($("#llPvChartBtn b")),
    picks: pop ? pop.map((g) => `${t(g.querySelector(".pv-cgn"))}: ${[...g.querySelectorAll(".pv-cbtn")].map((b) => `${t(b.querySelector("span"))}${b.classList.contains("on") ? "*" : ""}${b.querySelector("i, .pv-fit") ? " 向く" : ""}`).join("・")}`) : [],
    at: at ? at.selectedOptions[0].text : null, labels: ck("labels"), bin: !$("[data-pv-binw]") ? null : [$("[data-pv-binw]").value, $("[data-pv-binauto]").disabled], split: ck("split"), months: mo && { cur: mo.selectedOptions[0].text, n: mo.options.length, prev: !$('[data-pv-mstep="-1"]').disabled, next: !$('[data-pv-mstep="1"]').disabled },
    notes: msg.hidden ? [] : msg.innerHTML.split("<br>").map((x) => x.replace(/<[^>]*>/g, "").trim()), empty: !!$(".pv-empty"), hint: t($(".pv-hint")).replace(/ ・ [\d.,]+ ?ms$/, ""),
    table: T && { heads: all("thead th", T).map((h) => [own(h), t(h.querySelector("small"))]), count: all("tbody tr", T).length, rows: all("tbody tr", T).slice(0, 30).map((r) => [...r.cells].map(t)) }, ...kit };
}
/** 今の画面の字。want は GPUI に見えている行の番号 */
async function webOf(page, want, at) {
  const top = await page.evaluate(() => {
    const t = (e) => (e && !e.hidden ? e.textContent.replace(/\s+/g, " ").trim() : ""), $ = (s) => document.querySelector(s);
    const w = [...document.querySelectorAll("#llCols col")].map((c) => Math.round(parseFloat(c.style.width)));
    const E = $("#llEquipBar"), bar = E.dataset.kind === "sch" ? [...[...E.querySelectorAll(".eq-chip")].map((c) => c.textContent.trim() + (c.getAttribute("aria-selected") === "true" ? "*" : "")), t(E.querySelector(".sd-auto")), !!E.querySelector(".sd-cm3")] : E.dataset.kind === "work" ? [...E.querySelectorAll(".eq-chip")].map((c) => c.firstChild.textContent.trim() + (c.getAttribute("aria-selected") === "true" ? "*" : "") + (c.matches(".is-missing") ? "!" : "") + (c.matches(".is-stale") ? "~" : "")) : E.dataset.kind === "grp" ? [...E.querySelectorAll(".eq-chip")].map((c) => c.textContent.trim() + (c.getAttribute("aria-selected") === "true" ? "*" : "")) : [t(E.querySelector(".eq-file")), !!E.querySelector("[data-ll-ingroup]")];
    const note = $("#llNote"), heads = [...document.querySelectorAll("#llHead tr:first-child th")], name = (th) => t(th.querySelector(".th-in"));
    const tinted = Object.values(JSON.parse(sessionStorage.getItem("tpa.lotlist.tint.v1") || "{}"))[0] || {};
    const rgb = (th) => getComputedStyle(th).backgroundColor.match(/\d+/g).slice(0, 3).reduce((a, v) => a * 256 + +v, 0);
    const m = $(".ll-colmenu"), lab = (k) => [...m.querySelectorAll(".cm-label")].map((e) => t(e)).find((x) => x.startsWith(k)) || "", on = m && [...m.querySelectorAll(".cm-tint")].findIndex((b) => b.classList.contains("is-on"));
    const menu = m && { head: t(m.querySelector(".cm-head")), width: lab("幅: ").slice(3), locked: t(m.querySelector("[data-a=lock]")) === "幅の固定を解く", tint: on < 0 ? null : on,
      filtered: !!m.querySelector("[data-a=unfilter]"), tinted: +(t(m.querySelector("[data-a=untintAll]")).match(/（(\d+)列/)?.[1] || 0), hidden: [...m.querySelectorAll("[data-show]")].map((b) => t(b).slice(1, -4)) };
    const P = $("#llColumnPanel"), up = P && !P.hidden, tm = $(".tpa-menu"), ck = (n) => $(`input[name=${n}]:checked`)?.value ?? "", tip = (e, k) => (e ? e.title.replace(/^変えたこと: /, "") : k);
    const card = up && $("#lcDetail .lc-card"), dd = (k) => t([...card.querySelectorAll("dt")].find((e) => t(e) === k)?.nextElementSibling), now = up && $(".lc-step[data-step=look] .lc-now");
    const li0 = (k) => !!document.querySelector(`#lcList li.is-focus .${k}`);
    const panel = up ? { title: t($("#lcTitle")), chips: [...document.querySelectorAll("#lcChips [data-chip]")].map((b) => [t(b), b.classList.contains("is-on")]), q: t($("#lcChips .lc-q")).replace(/ ?× 外す$/, ""),
      all: [$("#lcAll").checked, $("#lcAll").indeterminate], count: t($("#lcCount")), note: t($("#lcNote")), presets: [...$("#lcPresetSel").options].slice(1).map((o) => o.value), ask: !!$(".us-card"),
      lines: [...document.querySelectorAll("#lcList li[data-col]")].map((li) => [li.dataset.col, li.querySelector(".lc-inl input")?.value ?? t(li.querySelector(".lc-inl")), li.classList.contains("is-sel"), li.classList.contains("is-focus"),
        li.querySelector(".lc-vis").checked, !!li.querySelector(".is-calc"), tip(li.querySelector(".lc-chg"), ""), t(li.querySelector(".lc-sample"))]),
      detail: { label: t(card.querySelector(".lc-cardhead b")), have: dd("値のある行"), kind: dd("値の種類"), look: [t(now), now.classList.contains("is-set")], wide: ck("lcW"), note: t($(".lc-step[data-step=look] .lc-hint")), width: $("#lcWidth").value, data: ck("lcAD"), head: ck("lcAH"), fmt: [t($(".lc-step[data-step=fmt] .lc-now")), $(".lc-step[data-step=fmt] .lc-now").classList.contains("is-set")],
        format: li0("is-calc") ? null : { kind: ck("lcK"), decimals: $("#lcDec")?.value ?? "", thousands: !!$("#lcThou")?.checked, pattern: $("#lcPattern")?.value ?? "yyyy/MM/dd", prefix: $("#lcPre")?.value ?? "", suffix: $("#lcSuf")?.value ?? "",
          tries: [...document.querySelectorAll(".lc-step[data-step=result] tr")].slice(1).map((r) => [t(r.cells[0]), t(r.cells[2]).replace(/ 変わりません$/, "")]) } },
      menu: tm && [t(tm.firstElementChild), ...[...tm.querySelectorAll("button")].map((b) => [[...b.querySelector("span").childNodes].filter((x) => x.nodeType === 3).map((x) => x.data).join(""), b.disabled])] } : null;
    // 一覧に効いている見せ方（当たっている CSS から読む）と、開いている「表の見せ方」の面
    const G = $("#llGrid"), at = (k) => parseFloat(getComputedStyle(G).getPropertyValue(k)), V = $("#llViewMenu"), picked = (s) => [...V.querySelectorAll(s)].findIndex((b) => b.getAttribute("aria-checked") === "true");
    const look = { pad: at("--ll-cell-padx"), over: G.dataset.overflow || "ellipsis", gap: [1, 2, 4, 7, 11].indexOf(at("--ll-row-pad")), freeze: heads.filter((th) => getComputedStyle(th).left !== "auto").length };
    const view = V && !V.hidden ? { pad: +V.querySelector("#llCellPad").value, gap: +V.querySelector("#llGap").value - 1, over: ["ellipsis", "clip", "wrap"][picked("button[data-ov]")], pack: picked("[data-pack]"),
      none: V.querySelector("[data-freeze='0']").getAttribute("aria-pressed") === "true", heads: [...V.querySelectorAll(".vm-fz")].map((b) => [t(b).replace("📌", "").trim(), b.classList.contains("is-on"), !b.disabled]), sample: t(V.querySelector(".is-now .vm-cell")) } : null;
    // 効いている条件（ボタンの説明の行）・見出しの下の段の字・開いている「値で絞る」の面
    const conds = $("#llCondBtn").title.split("\n").slice(1, -1), short = [...document.querySelectorAll("#llHead .ll-frow th")].map((th) => t(th.querySelector("span")));
    const F = $(".vf-pop"), all = F && F.querySelector("[data-vf-all]"), cd = F && F.querySelector(".vf-conds"), of = (s) => t(F.querySelector(s));
    const filter = F && { head: `${of(".vf-head b")}|${of(".vf-state")}`, sort: F.querySelector("[data-vf-sort].on")?.dataset.vfSort ?? "", locked: of(".vf-locked").replace(/^固定: /, ""),
      search: F.querySelector("[data-vf-search]").value, add: F.querySelector("[data-vf-addmode]")?.checked ?? null, all: all ? `${t(all.parentNode)}${all.checked ? "*" : all.indeterminate ? "~" : ""}` : "",
      rows: [...F.querySelectorAll(".vf-it")].map((l) => `${t(l.querySelector(".vf-lab"))}${t(l.querySelector(".vf-n b"))}${l.querySelector("input").checked ? "*" : ""}${l.classList.contains("is-zero") ? "0" : ""}`), err: of(".vf-err"), more: of(".vf-more"),
      conds: cd && { open: cd.classList.contains("is-open"), small: t(cd.querySelector(".vf-ctog small")), rows: [...cd.querySelectorAll(".vf-crow")].map((r) => `${r.querySelector("[data-vf-op]").value}|${r.querySelector("[data-vf-val]").value}|${r.querySelector("[data-vf-val]").disabled ? "-" : ""}|${t(r.querySelector(".vf-read"))}`),
        add: t(cd.querySelector("[data-vf-cadd]")) }, ok: !F.querySelector("[data-vf-ok]").disabled, clear: !F.querySelector("[data-vf-clear]").disabled };
    // プリセットのボタン・切り替えの面・登録した条件の窓
    const pf = $("#llProfileMenu"), set = pf && !pf.hidden && [...pf.querySelectorAll("[data-act]")].map((b) => [t(b.querySelector("b")).replace(/ 開発者$/, ""), t(b.querySelector("small")), !b.disabled]).map(([n, ...x]) => (n === "初期設定に戻す" ? [n] : [n, ...x]));
    const M = $(".fb-preset-menu"), D = $("#llPresetModal"), keys = new Set(conds);
    const preset = { name: t($("#llPresetName")), note: t($("#llPresetNote")),
      menu: M && [...M.querySelectorAll("[data-preset-key]")].map((b) => [t(b.querySelector(".fb-preset-label")), t(b.querySelector(".fb-preset-sub")).replace(/（保存した見方は.*/, ""), b.classList.contains("is-current")]),
      edit: D && !D.hidden ? [...D.querySelectorAll("#llPresetRows tr[data-id]")].map((r) => ({ name: t(r.querySelector(".ll-pm-cond")), group: r.querySelector(".ll-pm-group").value, always: r.querySelector(".ll-pm-lock").checked, on: keys.has(t(r.querySelector(".ll-pm-cond"))) })) : null,
      now: M && [...M.querySelectorAll(".fb-preset-tags i")].map(t), views: D && !D.hidden ? [...D.querySelectorAll("#llViewRows tr[data-id]")].map((r) => [r.querySelector(".ll-pm-vname").value, [...r.querySelectorAll(".ll-pm-tags i")].map(t).join("・")]) : null, ...(set ? { set } : {}) };
    // 開いているスライサーの札と、効いている札の字
    const S = $("#llSlicer"), first = (e) => (e ? e.firstChild.textContent.trim() : ""), star = (e, c) => (e.classList.contains(c) ? "*" : "");
    const slicer = S && !S.hidden ? { place: S.querySelector(".sx-place [aria-checked=true]").dataset.place, size: parseFloat(S.style.flexBasis), zoom: parseInt(t(S.querySelector(".sx-zoombtn b"))),
      cards: [...S.querySelectorAll(".sx-card")].map((c) => { const q = (s) => c.querySelector(s), time = "time" in c.dataset, all = q("[data-all]");
        return { column: c.dataset.col, label: first(q(".sx-ch > b")), time, on: t(q(".sx-clr")).replace(/ ×$/, ""), order: first(q("[data-order-clear]")), zero: +(t(q(".sx-zero")).match(/^0 件 (\d+)/)?.[1] || 0), all: all ? (c.classList.contains("is-one") ? "1 つだけ" : t(all.querySelector(":scope > i"))) : "",
          rows: [...c.querySelectorAll(".sx-v[data-v]:not([hidden])")].map((r) => `${t(r.querySelector("em"))}|${r.dataset.n}${star(r, "is-on")}`), range: t(q(".tl-range b")), note: t(q(".tl-sum")),
          bars: [...c.querySelectorAll("[data-tl-bin]")].map((b) => `${b.title.split("\n")[0].replace(/：(\d+) 件$/, "|$1")}${star(b, "on")}`), axis: [...c.querySelectorAll(".tl-axis span")].map((s) => s.textContent), say: t(q(".sx-more")).replace(/。$/, "").replace(/^日付と読めない値が ([\d,]+) 件あります（期間を決めると外れます）$/, "日付でない $1 件は、絞ると外れます") }; }) } : null;
    const sliced = [...document.querySelectorAll("#llSlicerSum .sx-chip")].map((c) => { const x = c.cloneNode(true); x.querySelector("button").remove(); return t(x); });
    const gb = $("#llGroupBar"), group = gb.hidden ? null : [...gb.querySelectorAll(".ll-glv")].map((l) => `${l.childNodes[1].textContent} ${t(l.querySelector("[data-gdir]"))}`);
    // 色付けの組（凡例の札）と、開いている面の作りかけ
    const marks = [...document.querySelectorAll("#llMarkSum .mk-chip")].map((c) => [t(c.querySelector(".mk-chip-t")), c.className.match(/mk-(red|amber|green|blue|violet|gray)/)[1], c.title.includes("（行全体・"), !c.classList.contains("is-off"), t(c.querySelector("i"))]);
    const K = $("#llMarkMenu"), mark = K && !K.hidden ? { conds: [...K.querySelectorAll(".mk-cond")].map((c) => [c.querySelector("[data-c-col]").value, c.querySelector("[data-c-op]").value, c.querySelector("[data-c-val]").value]), tone: K.querySelector("[data-d-tone][aria-checked=true]").dataset.dTone, row: K.querySelector("[data-d-target]").value === "row", ok: !K.querySelector("[data-mk-make]").disabled } : null;
    const wins = [...document.querySelectorAll(".ll-cardwin")], high = Math.max(...wins.map((e) => +e.style.zIndex)), word = (e, cut) => { const x = e.cloneNode(true); x.querySelectorAll(cut).forEach((y) => y.remove()); return t(x); };
    const cell = (e) => { const k = e.className.match(/k-(\w+)/)[1], f = e.querySelector("[data-fold]"), days = () => [...e.querySelectorAll(".cfv-dates > li")].reduce((a, li) => (li.matches(".cfv-gap") ? { ...a, gap: `${t(li)} ` } : { gap: "", l: [...a.l, `${a.gap}${t(li.querySelector("small"))} ${t(li.querySelector("b"))}`] }), { gap: "", l: [] }).l.join("・");
      return `${{ field: "", combo: "式 ", text: "字 ", section: "■ ", dates: "日付 " }[k]}${k === "section" ? word(e.querySelector(".cfv-sec"), "i, small") : `${word(e.querySelector(".cfv-l"), ".cfv-diff, .cfv-tag")}=${k === "dates" ? days() : t(e.querySelector(".cfv-v"))}`}${e.classList.contains("is-diff") ? " 違い" : ""}${f ? (f.getAttribute("aria-expanded") === "true" ? " 開" : " 閉") : ""}`; };
    const spotOf = (e) => { const [x, w] = e.style.gridColumn.match(/\d+/g), [y, h] = e.style.gridRow.match(/\d+/g); return `${x - 1},${y - 1},${w},${h}`; }, nameOf = (e) => (e.matches(".k-section") ? word(e.querySelector(".cfv-sec"), "i, small") : e.matches(".k-text") ? t(e) : word(e.querySelector(".cfv-l"), ".cfv-diff, .cfv-tag"));
    const CF = $(".cf-side"), sd = (k) => CF.querySelector(`[data-sd=${k}]`), pressed = (k) => CF.querySelector(`[data-st=${k}][aria-pressed=true]`)?.dataset.v ?? "", hint = CF && CF.querySelector(".cf-hint");
    const sideOf = CF && { head: t(CF.querySelector("header b")), label: sd("label")?.value || "", what: sd("col")?.value ?? sd("expr")?.value ?? sd("text")?.value ?? [...CF.querySelectorAll("[data-sd=dcol]:checked")].map((x) => x.value).join("・"), note: hint ? (hint.matches(".is-ng") ? t(hint) : t(hint.querySelector("b")).replace("（空）", "")) : "",
      fold: sd("fold") ? [sd("fold").checked, sd("shut").checked] : null, st: ["fs", "bold", "color", "bg", "align", "lab", "border"].map(pressed).join("|") };
    const editing = (e) => { const n = e.querySelector(".cf-name"); if (!n) return {}; const all = [...e.querySelectorAll(".cfv-i")], on = all.find((x) => x.matches(".is-sel")); return { edit: { name: n.title, dirty: !!n.querySelector("i"), undo: !e.querySelector("[data-cf=undo]").disabled, sel: on ? nameOf(on) : "", at: all.map((x) => `${nameOf(x)} ${spotOf(x)}`), ask: !!$(".us-card"), side: sideOf } }; };
    const cards = wins.map((e) => { const q = (s) => e.querySelector(s), d = q("[data-cf=pick]"); return { ...editing(e), lot: t(q("[data-k=lot]")), sub: t(q("[data-k=sub]")).replace(/^この行はいまの一覧にありません.*/, "一覧にない行"), pinned: e.classList.contains("is-pinned"), front: +e.style.zIndex === high,
      sibs: [...e.querySelectorAll("[data-k=sibs] button")].map((b) => b.dataset.i).join(","), tabs: [...e.querySelectorAll(".cfv-tab")].map((b) => `${b.firstChild.textContent} ${t(b.querySelector("small"))}${b.getAttribute("aria-selected") === "true" ? "*" : ""}`), design: d ? d.selectedOptions[0].text.replace(/（[^（]*）$/, "") : q(".cf-name").title, hide: !!q("[data-k=hideEmpty]")?.checked, cells: [...e.querySelectorAll(".cfv-i")].map(cell) }; });
    const drill = t($(".ll-drsay")).replace(/ ?だけを出しています.*/, "");
    const ruling = up ? [...document.querySelectorAll("#lcDetail .lc-rrows li:not(.lc-empty)")].map((li) => [t(li.querySelector(".lc-rread")), t(li.querySelector(".lc-rval")).replace("（空欄）", ""), li.querySelector(".lc-rval").className.match(/cell-(\w+)/)?.[1] ?? ""]) : [];
    return { ...(drill ? { drill } : {}), ...(ruling.length ? { ruling } : {}), ...(cards.length ? { cards } : {}), ...(marks.length ? { marks } : {}), ...(mark ? { mark } : {}), group, slicer, sliced, preset, conds, short, filter, look, view, menu, panel, locked: heads.filter((th) => th.querySelector(".is-locked")).map(name), tints: Object.fromEntries(heads.filter((th) => th.dataset.col in tinted).map((th) => [name(th), rgb(th)])),
      bar, size: $("#llZoomBtnValue").textContent, count: t($("#llCount")), fresh: t($("#llFresh")), table: $("#llTable").value,
      note: note.hidden ? "" : [...note.childNodes].filter((x) => !(x.className || "").includes("ll-note-acts")).map((x) => x.textContent).join("").trim(),
      cols: heads.map((th, i) => [name(th), th.dataset.sort || "", th.classList.contains("ll-lotcol"), w[i]]) };
  });
  if (top.panel?.menu) top.panel.menu = top.panel.menu.map((x) => (Array.isArray(x) ? worded(x) : x));
  const rows = {};
  for (const i of want) {
    const read = () => page.evaluate((k) => {
      const tr = document.querySelector(/^g/.test(k) ? `#llBody tr[data-g="${k.slice(1)}"]` : `#llBody tr[data-i="${k.replace("r", "")}"]`), t = (e) => e.textContent.replace(/\s+/g, " ").trim();
      if (!tr) return tr;
      const names = [...document.querySelectorAll("#llHead tr:first-child th")].map((th) => t(th.querySelector(".th-in"))), cells = [...tr.cells];
      const tone = (e) => e.className.match(/mk-(red|amber|green|blue|violet|gray)/)?.[1];
      const read = cells.flatMap((c, i) => { const x = c.className.match(/(?:^| )cell-(\w+)/); return x ? [`${names[i]} 字 ${x[1]}`] : []; });
      const paint = [...(tr.classList.contains("mk-row") ? [`行 ${tone(tr)}`] : []), ...cells.flatMap((c, i) => (c.classList.contains("mk-cell") ? [`${names[i]} ${tone(c)}`] : [])), ...read].join("・");
      if (!/^[gr]/.test(k)) return [...cells.map((c) => (c.querySelector(".ll-lot") || c).textContent.trim()), ...(paint ? [paint] : [])];
      if (tr.dataset.g) return [`${tr.getAttribute("aria-expanded") === "true" ? "▾" : "▸"}${tr.dataset.depth}`, ...cells.map((c, i) => (i ? t(c) : [".ll-gk", ".ll-gv, .ll-lot", ".ll-gn"].map((s) => t(c.querySelector(s))).join(" ")))];
      const deco = cells.flatMap((c, i) => (c.classList.contains("ll-rep") ? [`|${names[i]} 省く`] : c.classList.contains("ll-btop") ? [`|${names[i]} ${c.querySelector(".ll-bn")?.textContent ?? "1件"}`] : []));
      const cut = [0, 1, 2].filter((d) => tr.classList.contains(`gb-${d}`)).map((d) => `|線${d}`);
      return [[(tr.dataset.anc || "").split(" ").filter(Boolean).length, ...deco, ...cut].join(""), ...cells.map((c) => { const x = c.cloneNode(true); x.querySelectorAll(".ll-bn, .ll-bnone").forEach((e) => e.remove()); return (x.querySelector(".ll-lot") || x).textContent.trim(); }), ...(paint ? [paint] : [])];
    }, i);
    let got = await read();
    for (let k = 0; !got && k < 20; k++) {
      await page.evaluate((r) => { const w = document.querySelector(".ll-grid-wrap"); w.scrollTop = r * w.scrollHeight; }, at(i, +top.count.match(/[\d,]+/)[0].replace(/,/g, "")));
      await sleep(150);
      got = await read();
    }
    rows[i] = got;
  }
  const pivot = await pivotWeb(page), work = pivot ? null : await workWeb(page), sched = await schedWeb(page);
  // 行の色は、GPUI が見せている行の分だけを比べる
  if (sched && pivot) delete sched.kinds; else if (sched) sched.kinds = sched.kinds.filter((x) => x.split(" ")[0] in rows || `r${x.split(" ")[0]}` in rows);
  // 開いた分割の札は、GPUI が見せている行の分だけを比べる
  if (work) work.plus = work.plus.filter((x) => x.split(" ")[0] in rows);
  return { ...top, fresh: clock(top.fresh), ...(work ? { work } : {}), ...(sched ? { sched } : {}), rows, ...(pivot ? { pivot } : {}) };
}

/** 設備を並べ替えた筋書きの後は、名前の順に戻す（scene.rs の reset_order も同じ） */
async function unorder(page, a) {
  if (!a.steps.some((s) => /^dnd:eq=|^key:ctrl-shift-/.test(s))) return;
  const at = new URL(page.url()).origin, d = await (await page.request.get(`${at}/api/worklog/files`)).json();
  const r = await page.request.put(`${at}/api/masters/worklog/order`, { data: { keys: d.items.sort((a, b) => (a.name < b.name ? -1 : 1)).map((x) => x.key) } });
  if (!r.ok()) throw new Error(`設備の並びを戻せません: ${await r.text()}`);
}

/** グループに入れた筋書きの後は、元のとおりに外す（場面の道具 scene.rs の reset_ui_state も同じ） */
async function ungroup(page, a) {
  if (!a.steps.some((s) => s.startsWith("ll-src-to="))) return;
  const at = new URL(page.url()).origin, d = await (await page.request.get(`${at}/api/sources`)).json(), w = d.items.find((x) => x.key === "wip");
  const r = await page.request.post(`${at}/api/sources/wip/quick`, { data: { "グループ": "", base_rev: w.rev || 0 } });
  if (!r.ok()) throw new Error(`仕掛をグループから外せません: ${await r.text()}`);
}

const WORK = ownedWork("tpa-listcheck-");
try {
  const out = path.join(WORK, "vm.json"), acts = path.join(WORK, "acts.json");
  fs.writeFileSync(acts, JSON.stringify({ ...DOC, acts: ACTS }));
  if (!SHOTS) process.env.FONTCONFIG_FILE = fontConf(WORK);
  const env = { ...process.env };
  delete env.FONTCONFIG_FILE;
  // GPUI の側は起こすのが速いので先に流す（見えている行の番号を Web の側が使う）
  await promisify(execFile)(EXE, [out, "--sizes", "none", "--acts", acts], { env, maxBuffer: 1 << 26, cwd: path.join(DESKTOP, "ui") });
  const dump = JSON.parse(fs.readFileSync(out, "utf8")), baked = fs.existsSync(BAKED) ? JSON.parse(fs.readFileSync(BAKED, "utf8")) : { acts: {} }, keep = {};
  await Promise.all(DOC.sizes.map(async (s) => {
    const h = await launch(), errs = [];
    try {
      let first = true;
      for (const a of ACTS) {
        const v = dump.acts[s]?.[a.name]?.list;
        if (!v) { check(`${s}: 「${a.name}」の一覧を GPUI が書いている`, [{ at: "", gpui: null }]); continue; }
        const page = await h.newPage("light", parseView(s), { screen: "dash" });
        page.on("pageerror", (e) => errs.push(`${a.name}: ${e.message}`));
        if (first && !SHOTS) await fontsOk(page, s);
        first = false;
        await watchPictures(page);
        for (const st of a.web || a.steps) await press(page, st);
        if (SHOTS) { fs.mkdirSync(SHOTS, { recursive: true }); await page.screenshot({ path: path.join(SHOTS, `web-list${DOC.acts.indexOf(a) + 1}-${s}.png`) }); }
        const g = gOf(v), w = await webOf(page, Object.keys(g.rows), (i, n) => (v.group ? (v.group.from + v.group.at.indexOf(i)) / v.group.total : i / Math.max(1, n)));
        check(`${s}: 「${a.name}」（${a.steps.join(" → ")}）の後の字が Web の画面と同じ（列 ${g.cols.length}・行 ${Object.keys(g.rows).length}）`, diff(eased(w, g), g));
        const files = (dump.acts[s][a.name].files || []).filter((f) => !f.image).map((f) => (f.json ? setting(f.name, f.json) : comparable(f.name, f.files))), theirs = SAVED.get(page);
        if (theirs || files.length) check(`${s}: 「${a.name}」で書き出したファイルの名前と中身が Web の画面と同じ（${files[0]?.name}${files[0]?.files ? `・${files[0].files["xl/worksheets/sheet1.xml"].length - 1} 行` : ""}）`, files.length === 1 ? diff(theirs, files[0]) : [{ at: "", gpui: `${files.length} 個` }]);
        const pic = await samePicture(page, dump.acts[s][a.name].files || []);
        if (pic) check(`${s}: 「${a.name}」で置いた画像の名前と大きさが Web の画面と同じ（${pic.name}）`, pic.diff);
        const sum = crypto.createHash("sha256").update(JSON.stringify(g.rows)).digest("hex").slice(0, 12), rows = Object.keys(g.rows);
        const b = ((keep[s] ||= {})[a.name] = { ...g, ...(g.work ? { work: workBaked(g.work) } : {}), rows: rows.length ? `${rows[0]}〜${rows.at(-1)}:${sum}` : "" });
        if (!BLESS) check(`${s}: 「${a.name}」が焼いた答えと同じ`, baked.acts[s]?.[a.name] ? diff(baked.acts[s][a.name], b) : [{ at: "", web: "焼いた答えがありません（--bless）" }]);
        await ungroup(page, a);
        await unorder(page, a);
        await page.context().close();
      }
    } finally {
      check(`${s}: Web の画面の誤りが無い`, errs);
      await h.close();
    }
    check(`${s}: 押せる物が潰れず、横に切れない`, Object.entries(dump.layout?.[s] || {}).flatMap(([a, l]) => [...l.narrow, ...l.cut].map((x) => `${a}: ${x}`)));
  }));
  check("web の手順には理由（why）がある", ACTS.filter((a) => a.web && !a.why).map((a) => a.name));
  if (BLESS && !bad) {
    // 1 本の筋書きを 1 行に（列が 40 本あり、項ごとに行を分けると表が長くなる）
    const size = (s) => ` "${s}": {\n${ACTS.filter((a) => keep[s][a.name]).map((a) => `  ${JSON.stringify(a.name)}: ${JSON.stringify(keep[s][a.name])}`).join(",\n")}\n }`;
    const about = "gpui-list-check.mjs --bless が書く（GPUI の一覧の見せる値。Web の画面と合った物）。手で直さない";
    // 焼かなかった大きさは、いま書いてある答えのまま（古ければ、その大きさの突き合わせが落ちる）
    const now = fs.existsSync(BAKED) ? JSON.parse(fs.readFileSync(BAKED, "utf8")).acts : {};
    ALL.filter((s) => !keep[s]).forEach((s) => { keep[s] = now[s] || {}; });
    fs.writeFileSync(BAKED, `{\n"//": ${JSON.stringify(about)},\n"acts": {\n${ALL.map(size).join(",\n")}\n}}\n`);
    console.log("焼きました: program/tests/fixtures/gpui_vm_list.json");
  } else if (BLESS) console.log("NG  Web と合わないので焼きません");
} finally { removeWork(WORK); }
console.log(`${n - bad} / ${n} OK`);
process.exit(bad ? 1 : 0);
