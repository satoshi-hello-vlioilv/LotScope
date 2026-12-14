// 採点 2026-12-ganttwin（版 3.161.0。利用者の要望 2026-12-14 #25）の案の定義:
//   「現在時刻の線が位置設定できなかったり、任意の期間設定出来ない」→ 答え: 設備のガント・いまの線は範囲の中の置き場・
//   「期間指定ができない、任意の期間を日付・時間単位で調整したい。そこに今が有れば線を引く」
// 窓の側は版 3.159.0 で済み（ops.win: now ＝ いまを置いた h 時間・fix ＝ 日時の範囲。operation::view_window）。今の画面は範囲を決める操作が無い。
// 範囲はこの PC の見え方（dashboard.js の gwin）。案は操作の置き場と形を替える（dashboard-ops.js の window.__ogVariant.ui。案を撮る間だけの口）:
//   A … 添え書きの範囲の字を押すと面（決め方・長さ・いまの置き場・日時）
//   B … 図の下の段に ◀ ▶（ずらす）− ＋（長さ）いま
//   C … 図を左右に引くと範囲・いまの印を引くと置き場（下の段に案内と「期間の日に戻す」）
//   D … 組む所の「横の範囲」だけ（保存して全員に効く。見ているときの操作は無い）
//   E … 図の上の札の列（範囲 期間の日・6〜72 時間・いまを 中央・右から 1/4・右の端・日時…）
//   F … A の面 ＋ B の下の段の操作
// 撮る状態: dash-ops（範囲を決める前）・dash-ops-win（いまを右から 1/4 に置いた 24 時間）・dash-ops-win-open（操作を開いた所。__ogOpen）
//
//   node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-ganttwin.mjs --states dash-ops,dash-ops-win,dash-ops-win-open --from dash [--view 1536x864]
const sleep = "const sleep = (t) => new Promise((r) => setTimeout(r, t));";
const G = '#dashGrid .db-p[data-id="gantt"]';
const V = (ui, open) => [["script", `window.__ogVariant = ${JSON.stringify({ ui })}; ${sleep} window.__ogOpen = async () => { ${open} };`]];
const CLICK_SUB = `document.querySelector('${G} .db-psub [data-ow-open]')?.click();`;
// 案 C: 図の上を左右に引いている途中（離さない）
const DRAG = `const s = document.querySelector('${G} .og-svg'), r = s.getBoundingClientRect(), y = r.top + r.height * 0.5;
  const ev = (t, x, el) => (el || window).dispatchEvent(new PointerEvent(t, { bubbles: true, clientX: x, clientY: y, button: 0, pointerId: 1 }));
  ev("pointerdown", r.left + r.width * 0.42, s); ev("pointermove", r.left + r.width * 0.5); ev("pointermove", r.left + r.width * 0.66);`;
const EDIT = `document.querySelector("[data-db-editmode]")?.click(); await sleep(400);
  document.querySelector('${G} [data-db-edit]')?.click(); await sleep(1500);
  document.querySelector('[data-de-owin] [data-ow-mode="now"]')?.click(); await sleep(1200);
  document.querySelector("[data-de-owin]")?.scrollIntoView({ block: "center" });`;
export const PROPOSALS = [
  { key: "現", name: "現 今の形（範囲は期間の日だけ・いまの線は期間に入るとき）", css: "", ops: [["script", "window.__ogVariant = { ui: 'none' };"]] },
  { key: "A", name: "A 添え書きの範囲を押して開く面（決め方・長さ・いまの置き場・日時）", css: "", ops: V("A", CLICK_SUB) },
  { key: "B", name: "B 図の下の段に ◀ ▶ − ＋ いま", css: "", ops: V("B", `document.querySelector('${G} [data-ow-nudge="1"]')?.click();`) },
  { key: "C", name: "C 図を左右に引いて範囲・いまの印を引いて置き場", css: "", ops: V("C", DRAG) },
  { key: "D", name: "D 組む所の「横の範囲」だけ（保存して全員）", css: "", ops: V("D", EDIT) },
  { key: "E", name: "E 図の上の札の列（長さ・いまの置き場・日時…）", css: "", ops: V("E", `document.querySelector('${G} .ow-chips [data-ow-open]')?.click();`) },
  { key: "F", name: "F A の面 ＋ B の下の段の操作", css: "", ops: V("F", CLICK_SUB) },
];
