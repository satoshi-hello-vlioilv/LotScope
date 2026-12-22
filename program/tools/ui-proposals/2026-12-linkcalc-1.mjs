// 案の定義: ダッシュボードで、違うデータどうしの計算（不良率＝① 不良の本数 ÷ ② 作業の本数 など）を組む所の見せ方。
//   node program/tools/ui-variants.mjs 出力フォルダ program/tools/ui-proposals/2026-12-linkcalc-1.mjs --states dash-linkcalc --from dash-linkcalc
// どの案も、窓の計算（link.calcs）は同じ。違うのは、組む所の「全体」の札で計算をどう決めさせるか。

const N1 = "不良本数", N2 = "作業本数";
const segs = (xs, on) => `<span class="de-segs">${xs.map((x, i) => `<span class="de-seg${i === on ? " on" : ""}">${x}</span>`).join("")}</span>`;
const row = (l, body, cls = "") => `<div class="de-row v-row ${cls}"><span class="de-l">${l}</span>${body}</div>`;
const PICK2 = `<div class="de-row de-linkpick"><span class="de-l">数える物</span>${segs(["1 つのデータ", "別のデータと合わせる（目標・率など）"], 1)}</div>`;
const PICK3 = `<div class="de-row de-linkpick"><span class="de-l">数える物</span>${segs(["1 つのデータ", "目標と実績", "データどうしの計算（率など）"], 2)}</div>`;
const inp = (v, w, tip = "") => `<input class="v-in" style="width:${w}px" value="${v}" title="${tip}">`;
const chk = (t, on = true) => `<label class="pv-ck"><input type="checkbox"${on ? " checked" : ""}>${t}</label>`;
const side = (n, name, src, key, val, extra = "") => `<div class="v-side"><b class="v-no">${n}</b><div class="v-sb"><b class="v-snm">${name}</b><span class="v-smeta">${src}・${val}</span><span class="v-smeta">${key}</span></div>${extra}</div>`;
const S1 = (x) => side("①", N1, "品質データ", "発生日（年月）", "ロット数", x), S2 = (x) => side("②", N2, "実績", "作業日（年月）", "ロット数", x);
const setData = (html) => ["script", `const d = document.querySelector("#deData"); d.innerHTML = ${JSON.stringify(html)};`];
const head = (t, s) => ["script", `const st = document.querySelector("#dbEditor .de-step"); st.innerHTML = "<i>1</i>${t}<small>${s}</small>";`];
const swap = (label) => ["script", `const s = document.querySelectorAll("#deData .de-linkpick .de-seg"); if (s[1]) s[1].lastChild.textContent = ${JSON.stringify(label)};`];
const tabAdd = `<button type="button" class="de-tab v-ctab"><i aria-hidden="true"></i>＝ 不良率<small>計算</small></button>`;

const BASE = `.v-row{align-items:flex-start;margin-top:10px}.v-row>.de-l{line-height:30px}
.v-in{height:30px;border:1px solid var(--edit-line);border-radius:7px;background:var(--edit-field);font:inherit;font-size:13px;font-weight:700;padding:0 9px;color:var(--ink)}
.v-no{font-size:17px;line-height:1.2;color:var(--h-input)}.v-side{display:flex;gap:8px;align-items:flex-start;min-width:0;padding:9px 11px;border:1px solid var(--line);border-radius:10px;background:#fff}
.v-sb{display:flex;flex-direction:column;gap:2px;min-width:0}.v-snm{font-size:13.5px;color:var(--ink)}.v-smeta{font-size:12px;color:var(--muted);white-space:nowrap}
.v-op{font-size:22px;font-weight:800;color:var(--ink);line-height:1}.v-chip{display:inline-flex;align-items:center;gap:5px;height:28px;padding:0 10px;border:1px solid var(--line);border-radius:7px;background:#fff;font-size:12.5px;font-weight:700;color:var(--ink);white-space:nowrap}
.v-chip.on{background:var(--input-soft);border-color:var(--h-input);color:var(--h-input)}
.v-hint{font-size:12px;color:var(--muted)}.v-res{border-color:#b5822a;background:color-mix(in srgb,#b5822a 7%,#fff)}.v-res .v-no,.v-res .v-val{color:#8a5f14}
.v-val{font-size:20px;font-weight:800;font-variant-numeric:tabular-nums;white-space:nowrap}.v-f{display:flex;align-items:center;gap:8px;flex-wrap:wrap;flex:1;min-width:0}`;

const LIST = [
  // 方向: 足す（今の形を変えず、足す値の段の下に、名前と式を書く段を足す）
  {
    key: "A", name: "A 式の段を足す（今の合わせ方の下に、名前＝式を書く）", css: BASE, ops: [
      swap("別のデータと合わせる（目標・率など）"),
      ["insert", row("計算", `<div class="v-f">${inp("不良率", 110)}<b>＝</b>${inp("①÷②", 190)}${chk("% で出す")}<span class="v-hint">小数</span>${inp("1", 40)}<span class="v-hint">①〜④ と ＋−×÷（ ）</span></div>`) + row("", '<span class="v-chip">＋ 計算を足す</span>'), "beforeend", "#deData"],
    ],
  },
  // 方向: 文にする（穴埋めの文 1 つで決める。式は書かせない）
  {
    key: "B", name: "B 穴埋めの文（① を ② で 割って 不良率 を出す）",
    css: `${BASE}.v-say{flex:1;padding:12px 14px;border:1px solid var(--line);border-radius:10px;background:#fff;font-size:13.5px;line-height:2.7}.v-say .v-chip{margin:0 4px;vertical-align:middle}.v-say .v-in{margin:0 4px}`, ops: [
      swap("別のデータと合わせる（目標・率など）"),
      ["insert", row("計算", `<div class="v-say"><span class="v-chip">① ${N1} ▾</span>を<span class="v-chip">② ${N2} ▾</span>で<span class="v-chip on">割って ÷ ▾</span><br>${inp("不良率", 120)}として<span class="v-chip">% ▾</span><span class="v-chip">小数 1 桁 ▾</span>で出す</div>`) + row("", '<span class="v-chip">＋ 計算を足す</span><span class="v-chip">式で書く…</span>'), "beforeend", "#deData"],
    ],
  },
  // 方向: 置き場（計算を、データと同じ並びの札 1 枚にする）
  {
    key: "C", name: "C 計算の札（①・② の隣に「＝ 不良率」の札）",
    css: `${BASE}.v-ctab{border-top:4px solid #b5822a}.v-t{border-collapse:collapse;font-size:12.5px;font-variant-numeric:tabular-nums}.v-t th,.v-t td{padding:4px 14px;border-bottom:1px solid var(--line-soft);text-align:right}.v-t th:first-child{text-align:left}.v-t th{color:var(--muted)}`, ops: [
      ["insert", tabAdd, "beforebegin", "#deTabs .de-tab.is-add"],
      ["script", `const ts = document.querySelectorAll("#deTabs .de-tab"); ts.forEach((x) => x.classList.toggle("on", x.classList.contains("v-ctab")));`],
      head("計算", "データどうしの数から新しい数を作る"),
      setData(row("名前", inp("不良率", 180)) + row("式", `<div class="v-f">${inp("① ÷ ②", 260)}</div>`)
        + row("入れる", `<div class="v-f"><span class="v-chip">① ${N1}</span><span class="v-chip">② ${N2}</span>${["＋", "−", "×", "÷", "（", "）"].map((x) => `<span class="v-chip">${x}</span>`).join("")}</div>`)
        + row("出し方", `<div class="v-f">${segs(["数のまま", "%"], 1)}<span class="v-hint">小数</span>${inp("1", 40)}${chk("元の数（①②）も出す")}</div>`)
        + row("確かめ", `<table class="v-t"><tr><th>年月</th><th>① ${N1}</th><th>② ${N2}</th><th>＝ 不良率</th></tr><tr><th>26/07</th><td>60</td><td>747</td><td>8.0 %</td></tr><tr><th>26/08</th><td>60</td><td>792</td><td>7.6 %</td></tr><tr><th>26/09</th><td>43</td><td>755</td><td>5.7 %</td></tr></table>`)),
    ],
  },
  // 方向: 目的から選ぶ（よくある計算を札で選ばせ、式は後ろに隠す）
  {
    key: "D", name: "D 目的から選ぶ（率・1 つあたり・差・比・合計・自由な式）",
    css: `${BASE}.v-goal{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:8px;flex:1}.v-g{display:flex;flex-direction:column;gap:2px;padding:9px 11px;border:1px solid var(--line);border-radius:10px;background:#fff;min-width:0}.v-g b{font-size:13.5px}.v-g span{font-size:12px;color:var(--muted)}.v-g.on{border:2px solid var(--h-input);background:var(--input-soft);padding:8px 10px}`, ops: [
      head("計算", "何を出すか・どのデータで"),
      setData(PICK3 + row("出す物", `<div class="v-goal">${[["率（%）", "① ÷ ② × 100（不良率）", 1], ["1 つあたり", "① ÷ ②（1 本あたり重量）"], ["差", "① − ②"], ["合計", "① ＋ ②"], ["掛け算", "① × ②"], ["自由な式", "①〜④ と かっこ"]].map(([a, b, on]) => `<div class="v-g${on ? " on" : ""}"><b>${a}</b><span>${b}</span></div>`).join("")}</div>`)
        + row("データ", `<div class="v-f" style="align-items:stretch">${S1()}${S2()}</div>`)
        + row("名前", `<div class="v-f">${inp("不良率", 150)}<span class="v-hint">小数</span>${inp("1", 40)}${chk("元の数（①②）も出す")}</div>`)),
    ],
  },
  // 方向: 式の形で見せる（データのカードそのものを ① ÷ ② ＝ 不良率 の 1 本の式に並べる）
  {
    key: "E", name: "E 式の形に並べる（① ÷ ② ＝ 不良率 を 1 本の帯で）",
    css: `${BASE}.v-eq{display:grid;grid-template-columns:minmax(0,1fr) auto minmax(0,1fr) auto minmax(0,1.05fr);gap:8px;align-items:center;flex:1}.v-eq .v-side{height:100%}.v-row{margin-top:12px}`, ops: [
      head("計算", "データどうしの数から新しい数を出す"),
      setData(PICK3 + row("式", `<div class="v-eq">${S1()}<span class="v-chip v-opb">÷ ▾</span>${S2()}<span class="v-op">＝</span><div class="v-side v-res"><div class="v-sb"><b class="v-snm">不良率 ✎</b><span class="v-val">6.7 %</span><span class="v-smeta">199 ÷ 2,964</span></div></div></div>`)
        + row("出し方", `<div class="v-f">${segs(["数のまま", "%"], 1)}<span class="v-hint">小数</span>${inp("1", 40)}${chk("元の数（①②）も出す")}<span class="v-chip">式で書く…</span></div>`)),
    ],
  },
  // 方向: 流れ（E の式の帯の下に、よくある計算の札と、名前・式の 1 行。式は字でも直せて、間違いはその場で言う）
  {
    key: "F", name: "F 式の帯＋よくある計算の札＋書ける式（結果の数がその場で出る）",
    css: `${BASE}.v-eq{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr);gap:8px;flex:1}.v-out{flex:1;display:grid;grid-template-columns:minmax(0,1fr) auto;gap:8px 14px;align-items:center;padding:10px 12px;border:1px solid #b5822a;border-left:5px solid #b5822a;border-radius:10px;background:color-mix(in srgb,#b5822a 6%,#fff)}.v-line{display:flex;align-items:center;gap:7px;flex-wrap:wrap}.v-big{text-align:right}.v-big small{display:block;font-size:12px;color:var(--muted);white-space:nowrap}.v-big .v-val{color:#8a5f14;font-size:22px}`, ops: [
      head("計算", "データどうしの数から新しい数を出す"),
      setData(PICK3 + row("データ", `<div class="v-eq">${S1()}${S2()}</div>`)
        + row("計算", `<div class="v-out"><div class="v-line">${inp("不良率", 100)}<b>＝</b>${inp("① ÷ ②", 150)}${segs(["数", "%"], 1)}<span class="v-hint">小数</span>${inp("1", 36)}</div><div class="v-big"><span class="v-val">6.7 %</span><small>199 ÷ 2,964</small></div></div>`)
        + row("よく使う", `<div class="v-f">${[["率 ①÷② %", 1], ["1 つあたり ①÷②"], ["差 ①−②"], ["合計 ①＋②"]].map(([a, on]) => `<span class="v-chip${on ? " on" : ""}">${a}</span>`).join("")}<span class="v-chip">＋ 計算を足す</span></div>`)
        + row("グラフ", `<div class="v-f">${segs(["計算だけ", "元の数（①②）も"], 1)}</div>`)),
    ],
  },
];

// 組む所は後から出て、答えが届くたびに描き直されるので、案の組み替えは「出ていて、まだ当たっていないとき」に当てる
const late = (ops) => [["script", `const ops = ${JSON.stringify(ops)}, at = (s) => document.querySelector(s);
  setInterval(() => { const t = at("#deTitle"); if (!t || t.value !== "月ごとの不良率" || !at("#deData .de-lnkc") || at(".v-row")) return;
    for (const [k, a, b, c] of ops) k === "script" ? new Function(a)() : at(c).insertAdjacentHTML(b, a); }, 60);`]];
export const PROPOSALS = LIST.map((x) => ({ ...x, ops: late(x.ops) }));
