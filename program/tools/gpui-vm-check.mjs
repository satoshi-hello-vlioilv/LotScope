// 評価関数（開発用。版 3.156.0。GPUI 移し 段 G1）: GPUI の画面の見せる値（view model）を、今の Web の画面の DOM の字と突き合わせる。
//   node program/tools/gpui-vm-check.mjs [1728x1152,1536x864,1280x720] [--bless] [--vm 書き出した.json]
// --vm: vm_dump を流さず、書き出し済みの見せる値を読む（変異の確かめ: 値を 1 か所替えて NG になるかを見る）
// 作る間の道具: --only 字 は名前に字を含む押す操作の筋書きだけを、指した大きさだけで流す（--bless とは一緒に使えない。「字1|字2」はどれかを含む物）。
//   --web-shots フォルダ は押す操作の後の Web の画面を web-act<筋書きの番号>-<大きさ>.png に撮る（GPUI の撮影 examples/shoot の act<n> と見比べる）
// 前に組んでおく物: cd desktop && cargo build --example ui_serve && cargo build -p lotscope-ui --example vm_dump（TPA_VM_DUMP で替えられる）
//
// GPUI の側は vm_dump（desktop/ui/examples/vm_dump.rs）が、撮影と同じ場面で窓を出さずに画面を起こし、読み込みが済んだ見せる値を書く。
// Web の側は ui-harness の同じ場面（同じ「今」）でダッシュボードを開き、DOM の字を取り出す。両方を同じ「字の形」（下の textOf・webText）に直して、
// 大きさごとに比べる（画素・幅では比べない。program/docs/GPUI_PLAN.md の「突き合わせの評価関数」）。比べる物:
// 1. 見出し帯: 名前・副題・版・タブの名前と並び（出さないタブは出さない）・データ元の札・自分の札・マスタ管理の有無
// 2. 道具の段: ボードの名前・範囲・★、時刻（「hh:mm の数」。数字は伏せる）
// 3. 絞りの段: 期間の札と選んだ札・月・日付・設備の札と選んだ札・設備…
// 4. パネルごと（並び順）: 題（スライサーで替えた期間の言葉も）・スライサーが効いている札・添え書き・注意の札の字・下の知らせ、中身の字（数字の札: 数・単位・添え書き／横棒・時の縦棒: グラフの字の並び／
//    合わせた表: 0 本の印・まとまりの題と計・列の札・行ごとの名前とセルの字／当たる行が無い知らせ）。元の時刻は伏せる
// 5. 焼いた答え: 比べて合った GPUI の字の形を program/tests/fixtures/gpui_vm_dash.json に残し（--bless で書く）、いつもそれとも比べる
//    （G8 で Web の画面を消しても、この表が答えとして残る）
// 6. 押す操作（段 G2。G2a-2 から面〈設備…・日付の暦・スライサー ▾〉の中身も比べる）: 筋書きの表 program/tests/fixtures/gpui_dash_acts.json の筋書きごとに、Web は頁を開いて（覚えは空）手順の印
//    [data-名="値"] を順に押し、GPUI は vm_dump --acts が同じ名前の押せる物の置き場へ本物の押下を送る。押した後の字の形を 1〜4 と同じく比べる
//    （押した札が正しい操作につながっているか・覚えの書き方・引き直しの組みまで。焼いた答えにも acts として残す）
// 7. 押せる物の形の崩れ（版 3.181.0）: 起こした画面と筋書きごとの後に、幅か高さが 4px 未満に潰れた押せる物・見えている範囲から横に 4px より外へはみ出た物が無いこと
// 全部合えば終了コード 0。合わない所は、大きさ・場所・Web の字・GPUI の字を出す
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { comparable, exported, unzip, near, pictureOf, samePicture, watchPictures } from "./xlsx-parts.mjs";
import { execFile } from "node:child_process";
import { promisify } from "node:util";

const { launch, answered, parseView, sleep, sweepStale, ownedWork, removeWork, PROGRAM } = await import("./ui-harness.mjs");
import { fontConf, fontsOk } from "./gpui-fonts.mjs";

const argv = process.argv.slice(2);
const BLESS = argv.includes("--bless");
const vi = argv.indexOf("--vm");
const GIVEN = vi >= 0 ? path.resolve(argv[vi + 1]) : null;
const SIZES = (argv.find((a) => /^\d+x\d+/.test(a)) || "1728x1152,1536x864,1280x720").split(",");
const DESKTOP = path.resolve(PROGRAM, "..", "desktop");
const EXE = process.env.TPA_VM_DUMP || path.join(DESKTOP, "target", "debug", "examples", os.platform() === "win32" ? "vm_dump.exe" : "vm_dump");
const BAKED = path.join(PROGRAM, "tests", "fixtures", "gpui_vm_dash.json");
const ACTS_FILE = path.join(PROGRAM, "tests", "fixtures", "gpui_dash_acts.json");
const ACTS = JSON.parse(fs.readFileSync(ACTS_FILE, "utf8"));
// Web だけ別の手順で押す筋書きは、理由（why）が要る（今の画面の不具合を黙って避けない）
/** 大きさで部品が替わる筋書き（狭いと札が選ぶ欄になる など）は、行う大きさを sizes に書く */
const actsOf = (s) => ACTS.acts.filter((a) => !a.sizes || a.sizes.includes(s));
// 場面（版 3.191.0）: 筋書きに "flow": true があれば、工程を流れるロットを足した場面（TPA_UI_FLOW=1。鋳造番号の列と設備グループ「工程別」がある）で流す
const inScene = (s, flow) => actsOf(s).filter((a) => !!a.flow === flow);
const SCENES = [false, true].filter((flow) => !flow || ACTS.acts.some((a) => a.flow));
const noWhy = ACTS.acts.filter((a) => a.web && !a.why).map((a) => a.name);
if (noWhy.length) { console.log(`NG  web の手順に理由（why）がありません: ${noWhy.join("・")}`); process.exit(1); }
// 意図して Web と違う字（differs: [{at, why}]。GPUI が今の画面の不具合を写さず直した所）は、その道の差を比べない。理由が要る
// 筋書きの表の頭の differs は、どの筋書きにも効く（GPUI がわざと違えた、ずっと続く字。理由が要るのは同じ）
const ALL_DIFFERS = ACTS.differs || [];
const badDiffers = [...ACTS.acts, { name: "（表の頭の differs）", differs: ALL_DIFFERS }].filter((a) => (a.differs || []).some((d) => !d.at || !d.why)).map((a) => a.name);
if (badDiffers.length) { console.log(`NG  differs に道（at）か理由（why）がありません: ${badDiffers.join("・")}`); process.exit(1); }
// sizes を書いた differs は、その大きさだけで比べない
const hits = (d, s, x) => (!d.sizes || d.sizes.includes(s)) && (x.at === d.at || x.at.startsWith(`${d.at}.`) || x.at.startsWith(`${d.at}[`));
const usedDiffers = new Set();
const kept = (a, s, ds) => ds.filter((x) => { const d = [...(a.differs || []), ...ALL_DIFFERS].filter((y) => hits(y, s, x)); d.forEach((y) => usedDiffers.add(y).add(`${s}|${ACTS.acts.indexOf(a)}|${y.at}`)); return !d.length; });
const arg = (k) => { const i = argv.indexOf(k); return i >= 0 ? argv[i + 1] : null; };
const ONLY = arg("--only"), WEB_SHOTS = arg("--web-shots") && path.resolve(arg("--web-shots"));
// 筋書きの番号（1 から。--only で絞っても元の番号）
const ACT_NO = new Map(ACTS.acts.map((a, i) => [a.name, i + 1]));
if (ONLY) {
  if (BLESS) { console.log("NG  --only と --bless は一緒に使えません（焼いた答えは全部の筋書きで書く）"); process.exit(1); }
  ACTS.acts = ACTS.acts.filter((a) => ONLY.split("|").some((w) => a.name.includes(w)));
}
// 指した大きさだけを流す（CI は大きさごとに仕事を分ける）。焼くのは全部の大きさで
if (BLESS && ACTS.sizes.some((s) => !SIZES.includes(s))) { console.log("NG  大きさを絞ったまま --bless はできません（焼いた答えは全部の大きさで書く）"); process.exit(1); }
ACTS.sizes = ACTS.sizes.filter((s) => SIZES.includes(s));
/** ロットの流れの下の段の選んだロットの所（探す欄の字・当たらない一言・使い方・札）と、工程表（頭・行の字）。GPUI の見せる値から */
const gPick = (f) => { const p = f.pick && (f.pick.One || f.pick.Set);
  return [f.find, f.miss, f.hint ? "使い方" : "", !p ? "" : f.pick.One ? `${p.name}${p.split ? "⚠" : ""}${p.lt}` : `${p.word}${p.n}:${p.mems.map((m) => m[1] + (m[2] ? "*" : "")).join(",")}${p.more.length ? `＋${p.more.length}` : ""}`].join("|"); };
const gSteps = (s, show, lt) => ({ head: [s.name, lt ? s.lt : "", s.split ? "⚠" : "", show[2] ? (s.long ? `長い待ち${s.long[0]}工程・計${s.long[1]}` : "長い待ちなし") : "", show[1] ? `凡例${show[0] ? "＋" : ""}` : ""].join("|"),
  rows: s.rows.map((r) => [r.name + (r.n > 1 ? `×${r.n}` : ""), ...r.cells.slice(0, 3), (r.long ? "▲" : "") + r.cells[3], r.bar.map((x) => (x * 100).toFixed(1)).join("+")].join("|")) });
/** 手順の字（「名=値」・「名」）→ 今の画面の印の選び方 */
/** 打つ欄・押せる物のうち data-* の印の無い物（GPUI の名前 → 今の画面の要素。無ければ null で、data-* の印で探す） */
const webSel = (name) => {
  // 図の箱（tips=<パネル>。設備ごとに並べた図は tips=<パネル>|<設備>）
  const tb = /^tips=([^|]+)(?:\|(.+))?$/.exec(name);
  if (tb) return `#dashGrid .db-p[data-id=${JSON.stringify(tb[1])}] ${tb[2] ? `.dp-facet:has(h4[title^=${JSON.stringify(tb[2])}]) ` : ""}:is(.dp-chart svg, svg.og-svg, svg.oa-chart)`;
  const fixed = { "db-setname": ".db-pop #dbSetName", "db-setstdck": ".db-pop #dbSetStd", "db-savename": ".db-pop #dbSaveName", "db-savestdck": ".db-pop #dbSaveStd",
    "db-unstar": ".db-pop #dbUnstar", "db-rows": "#dashBar [data-db-rows]",
    // 組む所の左の縁とカラムの欄の境（段 G2c-2b-3。印は class だけ）
    "de-wgrip": "#dbEditor .de-wgrip", "de-split": "#dbEditor .de-split" }[name];
  if (fixed) return fixed;
  if (name.startsWith("db-setscope=")) return `.db-pop .db-radio:has(input[name="dbSetScope"][value=${JSON.stringify(name.slice(12))}])`;
  if (name.startsWith("db-scope=")) return `.db-pop .db-radio:has(input[name="dbScope"][value=${JSON.stringify(name.slice(9))}])`;
  // パネルのスライサーの値の札・選びを外す（GPUI は db-spv=<パネル>:<値>・db-spclear=<パネル>）と、見出しの「積み上げ｜合計」（db-flat=<パネル>:<0 か 1>。版 3.197.0）
  const sp = /^db-(spv|flat)=([^:]+):(.*)$/.exec(name);
  if (sp) return `#dashGrid .db-p[data-id=${JSON.stringify(sp[2])}] [data-db-${sp[1]}=${JSON.stringify(sp[3])}]`;
  if (name.startsWith("db-spclear=")) return `#dashGrid .db-p[data-id=${JSON.stringify(name.slice(11))}] [data-db-spclear]`;
  // 編集のモード（段 G2c-1）: パネルの組む・複製・消す・⋯（GPUI は db-edit=<パネル> など）・四隅（db-rz=<パネル>:<向き>）・空いたマス（db-cell=x,y）
  const pb = /^db-(edit|dup|del|more)=(.*)$/.exec(name);
  if (pb) return `#dashGrid .db-p[data-id=${JSON.stringify(pb[2])}] .db-ph [data-db-${pb[1]}]`;
  if (name.startsWith("db-rz=")) { const [pid, dir] = name.slice(6).split(":"); return `#dashGrid .db-p[data-id=${JSON.stringify(pid)}] [data-rz=${JSON.stringify(dir)}]`; }
  if (name.startsWith("db-cell=")) return `#dashGrid [data-cell=${JSON.stringify(name.slice(8))}]`;
  // 条件の行の比べ方・値（GPUI は vf-op=<行>・vf-val=<行>）
  const crow = /^vf-(op|val)=(\d+)$/.exec(name);
  if (crow) return `:is(.db-pop, .vf-pop) .vf-crow[data-i="${crow[2]}"] [data-vf-${crow[1]}]`;
  // パネルの「絞る」と絞り込みの札の ×（GPUI は db-filter=<パネル>・db-qdrop=<パネル>:<鍵>）
  if (name.startsWith("db-filter=")) return `#dashGrid .db-p[data-id=${JSON.stringify(name.slice(10))}] [data-db-filter]`;
  if (name.startsWith("db-qdrop=")) { const [pid, ...k] = name.slice(9).split(":"); return `#dashGrid .db-p[data-id=${JSON.stringify(pid)}] [data-db-qdrop=${JSON.stringify(k.join(":"))}]`; }
  // 稼働のガントの横の範囲（段 G2c-4f。GPUI は添え書きの行の札 ow-bar=<パネル>:<印>・面の中の札 ow-pop=<印>・日の欄 ow-d=<from か to>・時 ow-hh=<from か to>）
  if (name.startsWith("ow-bar=")) { const i = name.indexOf(":"); return `#dashGrid .db-p[data-id=${JSON.stringify(name.slice(7, i))}] .db-psub ${stepSel(name.slice(i + 1))}`; }
  if (name.startsWith("ow-pop=")) return `.ow-pop ${stepSel(name.slice(7))}`;
  if (name.startsWith("oa-")) return `#dashGrid ${stepSel(name)}`;
  // ロットの流れ（段 G2c-4h）: レーンの名前（lg-exp=<パネル>:<レーン>）・すべて（lg-expall=<パネル>）・前から／全部（lg-fit=<パネル>:<front か all>）・隠れた作業の印（lg-cov=<パネル>:<レーン>:<何番目>）
  const lg = /^lg-(exp|expall|fit|cov)=([^:]+)(?::(\w+))?(?::(\d+))?$/.exec(name);
  if (lg) return `#dashGrid .db-p[data-id=${JSON.stringify(lg[2])}] ${{ exp: `.lg-exp[data-lg-exp="${lg[3]}"]`, expall: ".lg-expall", fit: `[data-lg-fit="${lg[3]}"]`, cov: `:nth-child(1 of .lg-cov[data-lg-exp="${lg[3]}"])` }[lg[1]]}`;
  // ロットを選ぶ（段 G2c-4h-2）: 棒（lg-lot=<パネル>:<何本目のロット>:<何本目の棒>。選ぶ前の並び）・探す欄・札（lg-one・lg-focus=<パネル>:<何番目>）・
  // 送る口（lg-step=<パネル>:<prev か next>）・×（lg-unpick=<パネル>〈引き出しの頭は :det〉）・工程表の ×n（lg-batch=<パネル>:<行>）・表の下へ（lg-more）
  const lp = /^lg-(lot|find|one|focus|step|unpick|batch|more)=([^:]+)(?::(\w+))?(?::(\d+))?$/.exec(name);
  if (lp) {
    const n = +(lp[3] || 0) + 1;
    return `#dashGrid .db-p[data-id=${JSON.stringify(lp[2])}] ${{ lot: `:nth-child(${n} of .lg-lot) :nth-child(${+(lp[4] || 0) + 1} of .lg-bead)`, find: ".lg-find",
      one: `:nth-child(${n} of .lg-mem:not([hidden]))`, focus: `:nth-child(${n} of .lg-ttab:not([hidden]))`, step: `.lg-tstep .lg-tgo${lp[3] === "prev" ? ":first-child" : ":last-child"}`,
      unpick: `${lp[3] ? ".lg-det" : ".og-foot"} [data-lg-unpick]`, batch: `tbody tr:nth-child(${n}) .lg-batch`, more: ".lg-tmore" }[lp[1]]}`;
  }
  // 目盛りの帯（なぞる・ホイール・ダブルクリック）・拡大中の札・下の段の口（描いた数・畳んだ札・色）と、開いた面の行（段 G2c-4h-3。lg-row=<ロットのキー〈間は空き〉>・lc-pick=<色分け>）
  const lz = /^(lg-(?:plot|unzoom|shown|hid)|lc-open)=(.+)$/.exec(name);
  if (lz) return `#dashGrid .db-p[data-id=${JSON.stringify(lz[2])}] ${{ "lg-plot": ".lg-plot", "lg-unzoom": "[data-lg-unzoom]", "lg-shown": "[data-lg-shown]", "lg-hid": "[data-lg-hid]", "lc-open": "[data-lc-open]" }[lz[1]]}`;
  if (name.startsWith("lg-row=")) return `.lg-rest [data-lg-one="${name.slice(7).replaceAll(" ", "\u001f")}"]`;
  if (name.startsWith("lc-pick=")) return `.lgc-pop .lgc-it[data-lc-pick=${JSON.stringify(name.slice(8))}]`;
  if (name === "lc-back") return ".lgc-pop .lgc-back";
  if (name === "lc-calc") return ".lgc-pop [data-lc-calc]";
  if (name.startsWith("ow-")) return `.ow-pop ${stepSel(name)}`;
  // 数の印（段 G2b。GPUI は dr=<パネル>|<印の字>）
  if (name.startsWith("dr=")) { const at = name.indexOf("|"); return `#dashGrid .db-p[data-id=${JSON.stringify(name.slice(3, at))}] [data-dr=${JSON.stringify(name.slice(at + 1))}]`; }
  // 明細の窓（段 G2b）: 列の ＋ と勧めの札（どちらも data-dd-add）・列の行（ダブルクリック）・節の ▸ と「この中で分析」（節の印の中）。ほかは data-dd-* の印
  const dd = /^dd-(add|sb|f|tog|go)=(.*)$/.exec(name);
  if (dd) {
    const v = JSON.stringify(dd[2]);
    return { add: `#dashDrill .dd2-fadd[data-dd-add=${v}]`, sb: `#dashDrill .dd2-sb[data-dd-add=${v}]`, f: `#dashDrill .dd2-f[data-dnd-col=${v}]`,
      tog: `#dashDrill [data-dd-node=${v}] [data-dd-tog]`, go: `#dashDrill [data-dd-node=${v}] [data-dd-go]` }[dd[1]];
  }
  // 札を引いて置く（段 G2c-2b-3。GPUI は {de|dd}-chip=<役>:<i>・{de|dd}-slot=<役>・{de|dd}-trash・de-f=<列>）
  const dz = /^(de|dd)-(chip|slot|trash)(?:=(.*))?$/.exec(name);
  if (dz) {
    const root = dz[1] === "de" ? "#dbEditor" : "#dashDrill";
    if (dz[2] === "chip") { const [r, i] = dz[3].split(":"); return `${root} .pv-chip[data-dnd-role="${r}"][data-dnd-i="${i}"]`; }
    if (dz[2] === "slot") return `${root} .pv-slot[data-role="${dz[3]}"]`;
    return dz[1] === "de" ? "#dbEditor .de-fields" : "#dashDrill .dd2-fields";
  }
  if (name.startsWith("de-f=")) return `#dbEditor .pv-f[data-dnd-col=${JSON.stringify(name.slice(5))}]`;
  if (name.startsWith("dd-")) return `#dashDrill ${stepSel(name)}`;
  // 組む所（段 G2c-2）: カラムの札（GPUI は de-add=<役>|<列>）・文の札の × とまとめ方（de-x=<役>:<i>・de-part=<役>:<i>）・打つ欄（題・検索・から・まで）。
  // ほかは #dbEditor の中の data-de-* の印
  const de = /^de-(add|x|part)=(.*)$/.exec(name);
  if (de) {
    const [a, b] = de[1] === "add" ? de[2].split("|") : de[2].split(":");
    return `#dbEditor [data-de-${de[1]}=${JSON.stringify(a)}][data-${de[1] === "add" ? "col" : "i"}=${JSON.stringify(b)}]`;
  }
  // デザインのタブ（段 G2c-3a）: 枠と数字の形はラジオを札に見せた物（GPUI は de-frame=<鍵>・de-kpilook=<鍵>）。押すのは札（label）
  // 書式のタブ（段 G2c-3b）の札も同じ（分類・負の数・横・縦・字の大きさ。段 G2c-3c のグラフの数値・横軸の字の向き・凡例・字）
  // 設備の欄（段 G2c-4a）の出し方・グループの決め方・並びの札も（GPUI は de-split=<鍵>・de-egsrc=<鍵>・de-eord=<hand か def〈決まった順〉>）
  const radio = /^de-(frame|kpilook|ltspan|ltavg|fncat|fnneg|falign|fvalign|fnsize|flabels|fxrot|flegend|fsize|split|egsrc|eord|oqty|rankby|ospan|olots|oorder|ofit|oaxis|omerge|othread|oview|linkmode|role-\d|build-\d|lcpct-\d|lconly|look)=(.*)$/.exec(name);
  if (radio && radio[1] === "olots") radio[1] = "opick";
  if (radio) return `#dbEditor label:has(> input[name="de-${radio[1]}"][value=${JSON.stringify(radio[1] === "eord" && radio[2] === "def" ? "" : radio[2])}])`;
  // 設備の並びの ↑↓（GPUI は de-eomove=<i>:<-1 か 1>）・グループの設備の札と名前（de-egm=<k>:<設備>・de-eggname=<k>）
  const eom = /^de-eomove=(\d+):(-?1)$/.exec(name);
  if (eom) return `#dbEditor [data-de-eomove="${eom[1]}"][data-d="${eom[2]}"]`;
  // 設備の並びの ⋮⋮ と行（GPUI は de-eogrip=<i>・de-eorow=<i>。引いて並べる dnd: の元と先）
  // 合わせた表（版 3.196.0。GPUI は行の鍵で名付ける: de-row・de-grip・de-rup・de-rdown・de-rshow=<行>・de-rgrp・de-ggrip=<見出し>・de-look=<見せ方>・de-color=<色>）
  const bd = /^de-(row|grip|rup|rdown|rshow|rgrp|ggrip|color)=(.*)$/.exec(name);
  if (bd) {
    const q = JSON.stringify(bd[2]), r = `#deBoard [data-de-row=${q}]`, g = `#deBoard [data-de-rgrp=${q}]`;
    return { row: r, rgrp: g, grip: `${r} [data-de-grip]`, ggrip: `${g} > .de-rgh [data-de-grip]`, color: `#deLook [data-de-color=${q}]` }[bd[1]] || `${r} [data-de-${bd[1]}]`;
  }
  const eog = /^de-eo(grip|row)=(\d+)$/.exec(name);
  if (eog) return `#dbEditor .de-eord > li:nth-child(${+eog[2] + 1})${eog[1] === "grip" ? " [data-de-eogrip]" : ""}`;
  const egm = /^de-egm=(\d+):(.*)$/.exec(name);
  if (egm) return `#dbEditor .de-eg[data-k="${egm[1]}"] [data-de-egm=${JSON.stringify(egm[2])}]`;
  if (name.startsWith("de-eggname=")) return `#dbEditor .de-eg[data-k="${name.slice(11)}"] [data-de-eggname]`;
  // 系列の札（段 G2c-3c。GPUI は de-slab=<i>:<鍵>・de-sdash・de-skind・de-saxis。今の画面は i 番目の系列の行の札）と × （de-serx=<i>）
  const ser = /^de-(slab|sdash|skind|saxis)=(\d+):(.*)$/.exec(name);
  if (ser) return `#dbEditor .de-sers > .de-ser:nth-child(${+ser[2] + 1}) label:has(> input[data-de-${ser[1]}][value=${JSON.stringify(ser[3])}])`;
  if (name.startsWith("de-serx=")) return `#dbEditor .de-sers > .de-ser:nth-child(${+name.slice(8) + 1}) [data-de-serx]`;
  // 基準線（段 G2c-3c。GPUI は de-refv=<i>・de-refl=<i>・de-refc=<i>:<色の番号>）: 今の画面は i 番目の基準線の行の欄と色の札
  const ref = /^de-(refv|refl|refc)=(\d+)(?::(\d+))?$/.exec(name);
  if (ref) return `#dbEditor .de-ref[data-i="${ref[2]}"] ${ref[1] === "refc" ? `.de-sw:nth-child(${+ref[3] + 1})` : `[data-de-${ref[1]}]`}`;
  // ④ 置き方の見本の札（段 G2c-3b 後半。GPUI は de-kpair=<鍵>・de-kmeta=<鍵>。既定〈鍵が空〉は def）
  const kl = /^de-(kpair|kmeta)=(.*)$/.exec(name);
  if (kl) return `#dbEditor [data-de-klay="${kl[1]}"][data-v=${JSON.stringify(kl[2] === "def" ? "" : kl[2])}]`;
  // 千・万で割る（GPUI は de-fdiv）は、今の画面では単位と同じ data-de-funit の選ぶ欄。例の札（GPUI は de-nex=<番号>）は並びの番号
  // このパネルだけの列を作る面（段 G2c-4c）: 名前・式の欄・「部品から作る」の見出し。計算列のまとまりを畳む口（fx-fold）と、部品の欄
  // （GPUI は fb-kind=<形>・fb-col=<項>・fb-val=<項>・fb-op=<項>・fb-dec・fb-drop=<項>・fb-add・fb-apply=<replace か insert>、ほかは data-k の名）
  if (name === "fx-fold") return "#dbEditor [data-fx-fold]";
  const fb = /^fb-([a-z]+)(?:=(.*))?$/.exec(name);
  if (fb) {
    const [, k, v] = fb, at = `#deCalcFb .fb-term >> nth=${v}`;
    return { kind: `#deCalcFb [data-kind="${v}"]`, col: `${at} >> select`, val: `${at} >> input`, op: `#deCalcFb [data-k="op.${v}"]`, dec: '#deCalcFb [data-k="decimals"]',
      drop: `#deCalcFb [data-drop="${v}"]`, add: "#deCalcFb [data-add]", apply: `#deCalcFb [data-apply="${v}"]` }[k] || `#deCalcFb [data-k="${k}"]`;
  }
  // 合わせるデータ（段 G2c-4i）: カードの「組む ›」（de-lnkgo=<番号>）・計算の選ぶ欄（lc-side=<計算>:<前 0 か後ろ 1>）・式に差し込む札（lc-key=<計算>:<札>）・ほかは data-lc-*
  if (name.startsWith("de-lnkgo=")) return `#deData [data-de-tab="${name.slice(9)}"]`;
  const lc = /^lc-(side|key)=(\d+):(.*)$/.exec(name);
  if (lc) return lc[1] === "side" ? `#deData [data-lc-side="${lc[2]}"][data-k="${lc[3]}"]` : `#deData [data-lc-key=${JSON.stringify(lc[3])}][data-i="${lc[2]}"]`;
  if (/^lc-(kind|dec|name|text|unit|add|del|cut)=/.test(name)) return `#deData ${stepSel(name)}`;
  const deFixed = { "de-calcname": "#deCalcName", "de-calcexpr": "#deCalcExpr", "de-calcparts": ".de-fbwrap > summary", "de-title": "#deTitle", "de-search": "#deSearch", "de-fdiv": "[data-de-funit]" }[name];
  if (name.startsWith("de-nex=")) return `#dbEditor [data-de-nex] >> nth=${+name.slice(7)}`;
  if (deFixed) return `#dbEditor ${deFixed}`;
  if (name.startsWith("de-")) return `#dbEditor ${stepSel(name)}`;
  // 値の計算の段（段 G2c-2b-2。GPUI は pc-q=<i>:<計算>・pc-dec=<i>:<桁 か 空>・pc-head=<i>:<0 か 1>、ほかは pc-in=<i>・pc-unit=<i>・pc-allhead）と、
  // 割る数・基準の数の面（#dePerPop の data-cp-*。なし〈割らない〉は cp-pick=）
  const pc = /^pc-(q|dec|head)=(\d+):(.*)$/.exec(name);
  if (pc) return `#dbEditor [data-pc-${pc[1]}=${JSON.stringify(pc[3])}][data-pc-${{ q: "qi", dec: "di", head: "hi" }[pc[1]]}="${pc[2]}"]`;
  if (name.startsWith("pc-")) return `#dbEditor ${stepSel(name)}`;
  if (name.startsWith("cp-")) return `#dePerPop ${stepSel(name)}`;
  return null;
};
const stepSel = (s) => { const i = s.indexOf("="); return i < 0 ? `[data-${s}]` : `[data-${s.slice(0, i)}=${JSON.stringify(s.slice(i + 1))}]`; };

/** 押した後に読み込みが済むまで待つ（ui-harness の waitDash は、パネルが 1 枚以上あるのを待つ。ダッシュボードを一覧から全部外すと
    パネルが 0 枚になるので、ここでは「引き直した時刻〈hh:mm の数。refresh が組みを描いて問い合わせを始めた後に書く〉か、1 つも無いときの知らせ〈.db-none。このときは引き直さない〉が出て、
    待っているパネルが無い」を待つ） */
const settled = async (page) => { await answered(page); return page.waitForFunction(() => (!!document.querySelector("#dashBar .db-when")?.textContent.trim() || !!document.querySelector("#dashGrid .db-none")
  // 編集のモード（段 G2c-1）の道具の段には時刻を出さない（2 段目があれば描き終えている）
  || !!document.querySelector("#dashBar .db-r2"))
  && [...document.querySelectorAll("#dashGrid .db-p")].every((p) => !p.dataset.wait)
  // 組む所（段 G2c-2）: データを替えるとカラムを読み終えてからパネルを引き直す（読んでいる間は data-de-fwait）
  && !document.querySelector("#dbEditor [data-de-fwait]")
  // 割る数・基準の数の面（段 G2c-2b-2）: 基準の数を数えている間は待つ
  && !/数を数えています/.test(document.querySelector("#dePerPop .cp-note")?.textContent || "")
  // 名前を付けて保存の面: 書いている間（「保存しています…」）は待つ。編集のモードは道具の 2 段目があるだけで済んだと見るので、書き終える前に
  // 次の操作（編集をやめる）を押すと、今の画面はまだ保存前と見て「変えた所を捨てますか」を出す（遅い runner で落ちた。版 3.167.0 の CI）
  && !/保存しています/.test(document.querySelector(".db-pop .db-poperr")?.textContent || "")
  // 浮かぶ「値で絞る」の面（段 G2c-2b）: 値を数えている間（.vf-wait）は待つ
  && !document.querySelector(".vf-pop .vf-wait")
  // 明細の窓（段 G2b）: 元の行を読んでいる間（.dd-msg・.dd-wait の「読んでいます」）は待つ
  && ![...document.querySelectorAll("#dashDrill .dd-msg, #dashDrill .dd-wait")].some((x) => /読んでいます/.test(x.textContent)), null, { timeout: 30000 }); };

/** パネルを絞る面が開いていれば、変更が効くまで待つ（今の画面は値で絞る部品が 120ms〈打つ字は 350ms〉、面がさらに 200ms 待ってから
    パネルを引き直す。GPUI は面の字をその場で描き直し、引き直しは 300ms 後。どちらも効き終えた形で比べる） */
const emitted = async (page) => {
  if (await page.locator(".df-pop").count()) await sleep(600);
  // 組む所（段 G2c-2）: 組みを直すと、今の画面は 250ms 待ってからパネルを引き直す（dashboard.js の onChange）。待つ印（data-wait）が付く前に
  // 読むと、前の答えのまま比べ、続けて押すと前の問い合わせが捨てられる（値の計算の段の覚えた総計が抜ける）。引き直しが始まるまで待つ
  else if (await page.locator("#dbEditor .de-head").count()) await sleep(400);
};

let n = 0, bad = 0;
const check = (name, ok, got, max = 1200) => { n++; if (!ok) { bad++; console.log(`NG  ${name}\n    ${JSON.stringify(got).slice(0, max)}`); } else console.log(`OK  ${name}`); };

/** 字の正規化: 空白（全角も）を 1 つに・前後を落とす・時刻の数字を伏せる */
const CLOCK = /\d{1,2}\/\d{1,2} \d{1,2}:\d{2}|\d{1,2}:\d{2}/g;
const norm = (t) => String(t ?? "").replace(/[\s　]+/g, " ").trim().replace(CLOCK, "hh:mm");

/** GPUI の見せる値 → 字の形 */
function textOf(vm) {
  const h = vm.head, d = vm.dash, typed = vm.typed || ["", "", "", "", "", "", ""];
  // 値で絞る部品（検索・（すべて選択）の印 * ~・値の行・条件の行「比べ方|値|- 押せない|読み方」・状態・外す）
  const bitsText = (bs) => (bs || []).map((b) => Object.values(b)[0]).join("");
  const vfText = (x) => x && { search: typed[3], add: x.add ?? null, all: x.wait || x.err ? "" : `${x.all_label}${{ On: "*", Mixed: "~", Off: "" }[x.all]}`,
    rows: x.rows.map((r) => `${r.label}${r.count ?? ""}${r.on ? "*" : ""}${r.zero ? "0" : ""}`), wait: x.wait, err: x.err, none: !x.wait && !x.err && !x.rows.length,
    conds: x.conds && { open: x.conds.open, small: x.conds.small,
      rows: x.conds.open ? x.conds.rows.map((r, i) => `${r.op}|${typed[4 + i]}|${r.off ? "-" : ""}|${bitsText(r.read)}${r.hits || ""}`) : [], add: x.conds.open ? x.conds.add || "" : "" },
    state: x.state, clear: x.clear };
  const head = { name: h.name, subtitle: h.subtitle, version: h.version, tabs: h.tabs.map((t) => t.name), route: h.route, role: h.role_name, master: h.master, appDot: h.app_dot };
  const chips = (cs) => cs.map((c) => `${c.label}${c.on ? "*" : ""}`);
  const sl = d.slicer, has = (k) => sl.parts.includes(k);
  const slicer = sl && { periods: has("period") ? chips(sl.periods) : [], month: has("period") ? sl.month : "", date: has("date") ? sl.date.label : "",
    equips: has("equip") ? chips(sl.equips) : [], pick: has("equip") ? sl.equip_pick.label : "", hits: sl.hits || "", none: sl.none };
  const body = (b) => {
    if (typeof b === "string") return { kind: b };
    const [kind, v] = Object.entries(b)[0];
    // 数字の形（段 G2c-3a）: 目標までの棒（1 行の形）とメーターは、今の画面の字の組み立て（kpiTarget）と同じ形に
    const tg = kind === "Kpi" && v.target;
    if (tg && tg.look === "gauge") return { kind: "Gauge", num: `${tg.num}${tg.unit}`, rate: `${tg.ok ? "✓ " : ""}達成 ${tg.rate}`, meta: [`目標 ${tg.goal}${tg.unit}`, v.meta].filter(Boolean).join("|") };
    if (tg) { const row = tg.look === "row"; return { kind: "KpiBar", row, num: tg.num, unit: tg.unit, rate: `${tg.ok ? "✓ " : ""}${tg.rate}${row ? `／${tg.goal}${tg.unit}` : ""}`,
      meta: `目標 ${tg.goal}${tg.unit}${v.meta ? `　${v.meta}` : ""}`, fill: `${+(tg.fill * 100).toFixed(1)}%`, color: tg.ncolor != null ? hx(tg.ncolor) : "" }; }   // 今の画面の style の width は toFixed(1) の字を、読む側が 80% に直す
    // 数の字の色（書式コードの [赤] など→書式の字の色）と配置・太字（段 G2c-3b。今の画面の箱の data-al・data-va・data-nb）
    // ④ 置き方（段 G2c-3b 後半）: 添え書きを上に置くか・添えの値「名前|数」・同じ大きさで並べた値「左右か上下|名前|数と単位|色」
    if (kind === "Kpi") return { kind, num: v.pair ? `${v.pair.items[0].text}${v.pair.items[0].unit}` : v.text, unit: v.pair ? "" : v.unit, meta: v.meta,
      color: v.color != null ? hx(v.color) : "", look: `${v.align}|${v.valign}|${v.bold ? "" : "off"}`, top: v.top, subs: v.subs.map((x) => `${x.name}|${x.text}`),
      pair: v.pair ? v.pair.items.map((x) => `${v.pair.side ? "side" : "stack"}|${x.name}|${x.text}${x.unit}|${x.color != null ? hx(x.color) : ""}`) : [] };
    // 設備ごとに並べる（段 G2a-4）: 小さな数字ごとに「設備の名前|数と単位」
    if (kind === "Facets") return v.items.length ? { kind, items: v.items.map((x) => { const y = body(x.body); return `${x.name}|${y.kind === "Kpi" ? y.num + y.unit : JSON.stringify(y)}`; }) } : { kind: "Empty" };
    if (kind === "Bars" && v[0].empty) return { kind: "Empty" };
    if (kind === "Trend" && v.empty) return { kind: "Empty" };
    // 字の並びは今の画面の SVG の並び: 横棒は行ごとに名前と値（棒の中か右）→ 基準線の名前。時の縦棒は縦の目盛り → 棒の中の値 → 横の札 → 基準線の名前 → 棒の上の値
    // 基準線は線の区間の数（値の札の所で切る: G2c-3c-2）も比べる
    const cuts = (refs) => (refs.length ? { refs: refs.map((r) => r.segs.length).join(",") } : {});
    const lgOf = (x) => (x.legend.length ? { legend: `${x.legend_below ? "下" : "上"}:${x.legend.map((l) => l.name).join("")}` } : {});
    if (kind === "Bars") { const [bars] = v; return { kind, texts: [...bars.rows.flatMap((r) => [r.name, ...r.cells.filter((c) => c.at && (c.at[2] || r.cells.length < 2)).map((c) => c.text)]), ...bars.rows.flatMap((r) => (r.cells.length < 2 ? [] : r.cells.filter((c) => c.at && !c.at[2]).map((c) => c.tag + c.text))), ...bars.refs.map((r) => r.text)], ...cuts(bars.refs), ...lgOf(bars) }; }
    // 時の縦棒（段 G2c-4b-1: 系列の並び）: 左の目盛り → 右の目盛り → 棒の中の値（印の並び）→ 横の札（折った字はつなぐ）→ 基準線の名前 → 月の名前（月で区切った日）→ 値の札。凡例の段の置き場と字
    // 縦棒（版 3.184.0）: 目盛り → 項目ごとに（棒の値〈中か上〉→ 項目の名前）→ 基準線の名前。凡例の段も
    if (kind === "Trend" && v.column) {
      const gw = v.layout.iw / v.n, at = (x) => Math.floor((x.x - v.layout.pl) / gw);
      const items = v.xticks.flatMap((t, i) => [...[...v.insides, ...v.labels].filter((x) => at(x) === i).sort((a, b) => a.x - b.x).map((x) => x.text), ...(t ? [t.replaceAll("\n", "")] : [])]);
      return { kind: "Bars", texts: [...v.ticks.map((t) => t[1]), ...items, ...v.refs.map((r) => r.text), ...v.months.map((m) => m[1])], ...cuts(v.refs),
        ...lgOf(v) };
    }
    if (kind === "Trend") {
      const texts = [...v.ticks.map((t) => t[1]), ...v.rticks.map((t) => t[1]), ...v.insides.map((x) => x.text), ...v.xticks.filter(Boolean).map((x) => x.replaceAll("\n", "")), ...v.refs.map((r) => r.text), ...v.months.map((m) => m[1]), ...v.labels.map((x) => x.text), ...v.outs.map((x) => x.text)];
      return { kind, texts, ...cuts(v.refs), ...lgOf(v) };
    }
    // 長期推移・設備の実力（版 3.188.0）: 目盛り → 棒ごとの字 → 区切りの見出し → 基準線の名前 → 平均線の札 → 棒の上の値。凡例の段には知らせも
    if (kind === "Long") {
      if (v.empty) return { kind: "Empty", text: v.empty };
      const of = (...rs) => v.texts.filter((x) => rs.includes(x.role)).map((x) => x.text);
      return { kind, texts: [...v.ticks.map((t) => t[1]), ...of("tick", "future", "nothing", "inside"), ...of("group"), ...v.refs.map((r) => r.text), ...of("tag"), ...of("value")], ...cuts(v.refs),
        lines: v.lines.length, sep: v.sep != null, ...(v.legend.length ? { legend: `${v.legend_below ? "下" : "上"}:${v.legend.map((l) => l.name).join("")}${v.note}` } : {}) };
    }
    // 稼働のガント（版 3.189.0）: 図の字を描いた順に（見出しの添え書きは「稼働率」と同じ字の箱）・印の数（棒・作業中・続く・勤務時間・区切り）・棒の色・下の段の字
    if (kind === "Gantt") {
      if (v.empty) return { kind: "Empty", text: v.empty };
      const of = (k) => v.items.flatMap((x) => (x[k] ? [x[k]] : [])), rects = of("Rect"), name = (f) => (typeof f === "string" ? f : Object.keys(f)[0]);
      const n = (k) => rects.filter((r) => name(r.fill) === k).length, rule = (k) => of("Rule").filter((r) => r.kind === k).length;
      return { kind, texts: of("Text").reduce((a, x) => (x.role === "HeadSub" ? [...a.slice(0, -1), a[a.length - 1] + x.text] : [...a, x.text]), []),
        marks: [n("Bar"), n("Run"), of("Cut").length, n("On"), n("NoEnd"), n("RateFill"), rule("Shift"), rule("Day"), rule("OwnDay"), rule("Now")].join(","),
        colors: [...new Set(rects.filter((r) => name(r.fill) === "Bar").map((r) => hx(r.fill.Bar)))].sort().join(","), foot: [...v.keys, ...v.legend].map((x) => x[1]).join("") };
    }
    // ABC 分析（版 3.190.0）: 設備の札（選ぶ欄なら 〔いま〕）・図の字（線 → 棒の名前〈段はつなぐ〉→ 軸）と印の数と棒の色・表の見出しと行（見えるセルだけ）・下の段
    if (kind === "Abc") {
      if (v.empty) return { kind: "Empty" };
      const c = v.chart, names = c ? [...Map.groupBy(c.texts.filter((t) => t.name), (t) => t.x).values()].map((g) => g.map((t) => t.text).join("")) : [];
      const rest = c ? c.texts.filter((t) => !t.name).map((t) => t.text) : [], k = rest.findIndex((t, i) => rest[i + 1] === "0");
      const cell = (x) => { const [n, y] = Object.entries(x)[0]; return n === "Cum" ? y[0] : n === "Rank" ? y[0] : y; };
      return { kind, tabs: v.select ? `〔${v.tabs.find((t) => t.on).label}〕` : v.tabs.map((t) => `${t.label}${t.on ? "*" : ""}`).join(","), note: v.note,
        chart: c ? { texts: [...rest.slice(0, k), ...names, ...rest.slice(k)], marks: `${c.lims.length},${c.bars.length},${c.line.length}`, colors: c.bars.map((b) => hx(b[4])).join(",") } : null,
        heads: v.cols.map((x) => x.head).join("|"), rows: v.none ? ["当たる作業がありません"] : v.rows.map((r) => r.map(cell).join("|")),
        foot: v.foot.map((f) => f.parts.map((p) => { const [n, y] = Object.entries(p)[0]; return n === "Badge" ? y[0] : y; }).join("")) };
    }
    // ロットの流れ（版 3.191.0）: 目盛りの帯・レーン・ロットの字（描いた順）と印の数、棒と糸の色、下の段の字。探す欄・色の口は後の段で移す
    if (kind === "Lots") {
      if (v.empty) return { kind: "Empty", text: v.empty };
      const T = (xs, ...rs) => xs.filter((x) => x.Text && (!rs.length || rs.includes(x.Text.role))).map((x) => x.Text.text), lots = v.lots.flatMap((l) => l.items);
      const n = (k) => lots.filter((x) => x[k]).length, rule = (xs, k) => xs.filter((x) => x.Line && x.Line.kind === k).length, bands = v.lanes.flatMap((l) => l.bands);
      return { kind, head: [...T(v.head, "Tick", "Day"), ...T(v.head, "Now"), ...T(v.head, "Key"), ...T(v.head, "ExpAll")], avghead: T(v.head, "Head", "HeadSub").join(""),
        lanes: v.lanes.map((l) => `${T(l.head).join("|")}@${Math.round(l.y)}+${Math.round(l.h)}`), bands: T(bands), counts: T(lots, "Count", "CountOut", "CountChip").sort(), labels: T(lots, "Label").sort(),
        marks: [rule(v.head, "Grid"), rule(v.head, "Day"), rule(v.head, "Now"), n("Thread"), n("Bead"), lots.filter((x) => x.Bead && x.Bead.run).length, n("Open"), n("End"), v.over.filter((x) => x.Hidden).length].join(","),
        at: lots.filter((x) => x.Bead).map((x) => [x.Bead.x, x.Bead.y, x.Bead.w, x.Bead.h].map(Math.round).join(" ")).sort().slice(0, 24), colors: [...new Set(lots.filter((x) => x.Bead).map((x) => hx(x.Bead.color)))].sort().join(","),
        scroll: !!v.view, legend: v.low === 2 ? "" : v.legend.map(([cs, t]) => `${cs.map(hx).join("+")}${t}`).join("|"), keys: `${v.keys.map(([k, t]) => `${k.Word || k.Name || ""}${t}`).join("")}`,
        lowkey: T(v.head, "LowKey", "LowNote").join(""), shown: v.low === 2 ? T(v.head, "Low").join("") : v.shown ? `${v.shown[0]}に ${v.shown[1]}／${v.shown[2]} ロット` : "", note: v.note === "Front" ? "↕ 全部描く" : v.note ? `${v.note.All}前から描く` : "",
        pick: v.low === 2 ? "" : gPick(v.foot), sel: [v.lots.filter((l) => l.on).length, v.lots.filter((l) => l.on).flatMap((l) => l.items).filter((x) => x.Wait).length].join(","),
        hint: T(v.head, "Hint").join(""), zoom: v.zoom ? `拡大中 ${v.zoom}⟲ 元の範囲` : "", over: v.head.filter((x) => x.Over).map((x) => `${Math.round(x.Over.x)}+${Math.round(x.Over.w)}`).join(","),
        color: v.low === 2 ? "" : `色${v.foot.named ? ` ${v.color.name}` : ""}${v.color.over ? (v.foot.tag ? "・この PC" : "・⟲") : ""}${v.foot.brief && v.foot.legend_n ? "・短い名" : ""}`,
        drawer: v.drawer ? gSteps(v.drawer.steps, v.drawer.show, true) : null, tip: v.tip.join("|") };
    }
    // パネルのスライサー（版 3.197.0）: 頭の字・値の札（* 選んだ・~ ほかを選んでいる）と量の棒・列の数と札の高さ・効く先
    if (kind === "Slicer") return !v.cards.length ? { kind } : { kind, head: v.picked ? `${v.picked} / ${v.cards.length} を選んでいます× 選びを外す` : `すべて（${v.cards.length}）`,
      cards: v.cards.map((c) => `${c.label}|${c.num}|${c.pct}${c.on ? "*" : c.out ? "~" : ""}`), size: `${v.cols}|${v.h}`, foot: v.foot };
    // 工程表のパネル（版 3.192.0）
    if (kind === "Steps") return v.empty ? { kind: "Empty", text: v.empty } : { kind, say: v.say.join(""), table: v.steps ? gSteps(v.steps, v.show, v.lt) : null,
      tabs: v.tabs ? [v.tabs.word, ...v.tabs.tabs.map((x) => `${x[1]}${x[2] ? "*" : ""}`), v.tabs.go ? `‹${v.tabs.go[1]}／${v.tabs.go[2]}›` : ""].join("|") : "" };
    // バブル（版 3.172.0）: 今の画面の svg の字の並び（縦の目盛り・基準線・横の目盛り・名前・横と縦の軸の名前）と、凡例の段の置き場（上・下）と字
    if (kind === "Bubble") return v.empty ? { kind: "Empty" }
      : { kind, texts: [...v.yticks.map((t) => t[1]), ...v.refs.map((r) => r.text), ...v.xticks.map((t) => t[1]), ...v.names.map((n) => n.text), v.xname, v.yname],
        legend: v.legend ? `${v.legend_below ? "下" : "上"}:${v.legend}` : "" };
    // 下絵で描く図（版 3.219.0。積み上げ・ドーナツ・パレート図…）: 割り付けは新しい画面の方が細かい（字が入る所だけに書く・一覧を並べる）ので、
    // 図の種類と、押す所の鍵（drs）・説明（tips）・下の知らせ（foot）で比べる
    if (kind === "Plot") return v.empty ? { kind: "Empty", text: v.empty } : { kind };
    // 表だけの形（版 3.187.0）: 字の大きさ・見出し（字と 2 段目。途中の月は 2 行）・行（見出しの字〈縦にまとめた行の続きは書かない〉とセルの字）
    if (kind === "Table") return !v.rows.length ? { kind: "Empty", text: v.empty } : { kind, fs: String(v.fs), heads: v.heads.map((h) => h.text + h.small),
      rows: v.rows.map((r) => [r.kind, ...r.names.map((n) => n.text).filter(Boolean), ...r.cells.map((c) => c.text)].join("|")),
      align: `${v.align}|${v.plain ? "off" : ""}` };
    if (kind === "Board") {
      const [b, f] = v;
      // セル（版 3.196.0 から見せ方 kind と字 text の組）: 信号は印（●▲✕）と字・計は字と 0 の印
      const cell = (c) => {
        const [k, x] = typeof c.kind === "string" ? [c.kind] : Object.entries(c.kind)[0];
        return k === "Sig" ? `${{ Ok: "●", Warn: "▲", Alert: "✕" }[x]}${c.text}` : k === "Sum" ? `${c.text}${x || ""}` : k === "NoBar" ? `${x}${c.text}` : k === "Stack" ? x.map((s) => s[2] + s[3]).join("") : c.text;
      };
      const part = (p) => { const [k, x] = Object.entries(p)[0]; return k === "Cells" ? x.map(cell) : [x]; };
      // 設備グループの見出しの行（▸）は、列に分けた 2 本目からの頭に「（続き）」で繰り返す（model::board の chunks と同じ）
      const line = (r) => (r.group ? [`▸${r.name}`, r.group.count] : [r.name, ...r.parts.flatMap(part)]);
      const rows = f.cuts.flatMap((cut, i) => {
        const c = b.rows.slice(i * f.per, (i + 1) * f.per);
        const head = i && c[0].inner ? b.rows.slice(0, i * f.per).filter((r) => r.group).slice(-1) : [];
        return [...head.map((r) => line({ ...r, name: `${r.name}（続き）` })), ...c.slice(0, cut).map(line)];
      });
      return { kind, fs: String(f.fs), flags: b.flags.map(([a, c]) => `${a}${c}`), meta: b.meta, heads: b.heads.map((g) => `${g.title}${g.total}${g.lim}`), cols: b.heads.flatMap((g) => (g.cols.length ? [...g.cols, ...(g.sum ? ["計"] : [])] : [])),
        rows };
    }
    return { kind, value: v };
  };
  // 稼働のガントの題の横の札（内訳は畳むと出ない）と、添え書きの行の右の横の範囲の札（* いまの範囲・! 面が開いている。段 G2c-4f）
  const ownOf = (o) => (o ? [`${o.short[0] ? o.rate[0].replace("全体の", "") : o.rate[0]}${o.rate[1]}${o.short[0] ? "" : o.rate[2]}`, ...(o.no_end ? [`${o.no_end[0]}${o.short[1] ? "" : o.no_end[1]}`] : []), ...o.warns.map((w) => (o.short[1] ? w.brief : w.full))] : []);
  const owChip = (c) => `${c.text}${c.caret ? "▾" : ""}${c.on ? "*" : ""}${c.open ? "!" : ""}`;
  const winBarOf = (b) => (b ? b.items.flatMap((i) => (i === "Sep" ? ["|"] : i.Label ? [i.Label[0]] : i.Chips.map(owChip))) : []);
  const warn = (w) => (w ? `${w.head || w.count}${w.more}` : "");
  // パネルの見せ方（段 G2c-3a。今の画面の inkOf と同じ形）: 枠|系列の色の頭|印の色（横棒は行の色・時の縦棒は押せる印〈棒・点〉の色の並び。
  // 角丸・グラデーション・枠だけ・淡い塗り・影は /スタイル。時の縦棒は系列の色で塗った棒だけ: 今の画面の ST.apply は点〈白の地〉に当てない）
  const STYLED = ["round", "grad", "outline", "soft", "shadow"];
  const inkOf = (p) => {
    const [kind, v] = typeof p.body === "string" ? [p.body, null] : Object.entries(p.body)[0];
    const sfx = STYLED.includes(p.look.style) ? `/${p.look.style}` : "";
    const marks = kind === "Bars" && !v[0].empty ? [...new Set(v[0].rows.flatMap((r) => r.cells.map((c) => hx(c.color))))]
      : kind === "Trend" && !v.empty ? [...new Set(v.shapes.flatMap((s) => { const [k, x] = Object.entries(s)[0];
        return k === "Rect" ? [`${hx(x.color)}${x.styled ? sfx : ""}`] : k === "Dot" ? [hx(x.color)] : []; }))]
      : kind === "Long" ? [...new Set(v.rects.filter((r) => r.key).map((r) => `${hx(r.color)}${r.styled ? sfx : ""}`))] : [];
    return `${p.look.frame}|${hx(p.look.pc)}|${marks.slice(0, 8).map((m) => (kind === "Trend" || kind === "Long" ? m : `${m}${sfx}`)).join(",")}`;
  };
  // 面（段 G2a-2）: 設備…（チェックの印 * 選んだ・~ 途中）・日付の暦（日の印 E 始めか終わり・I 間・T 今日）・スライサー ▾（出す物の印 - 選べない）
  const pop = (() => {
    const p = d.pop;
    if (!p) return null;
    if (p === "PickWait") return { kind: "PickWait" };
    const [k, v] = Object.entries(p)[0];
    if (k === "Pick") return { kind: k, sets: v.sets.map((n) => `${n}${n === v.set ? "*" : ""}`),
      groups: v.groups.map((g) => ({ name: g.name, count: g.name ? g.count : "", mark: g.name ? (g.mixed ? "~" : g.all ? "*" : "") : "", members: g.members.map(([m, on]) => `${m}${on ? "*" : ""}`) })) };
    // 題を変える（版 3.197.0）: 今の画面は prompt。開いたときの字を比べる（手順の dialog=!）
    if (k === "Title") return { kind: k, value: typed.at(-1) };
    // 打つ欄は欄の中の字そのもの（vm_dump の typed。今の画面の type=date の value は 2026-10-01 の形、GPUI の欄は 2026/10/01 と見せる）
    const day = (t) => t.replaceAll("/", "-");
    // ロットの流れの下の段から開く面（段 G2c-4h-3）
    const way = (x) => `${x.name}${x.sub ? `|${x.sub}` : ""}${x.on ? "*" : ""}${x.colors.length ? `:${x.colors.map(hx).join("+")}` : ""}`;
    if (v.List) return { kind: "LotList", head: v.List.head, rows: v.List.rows.map((r) => `${hx(r.color)}${r.name}|${r.lt}`) };
    if (v.Color) return { kind: "LotColor", back: v.Color.back ? v.Color.back[1] : "", keys: v.Color.keys.map(way), state: v.Color.state.map(way), cols: v.Color.cols ? v.Color.cols.map(way) : "wait" };
    if (k === "Win") return { kind: k, title: v.title, rows: v.rows.map(([n, cs]) => `${n}:${cs.map(owChip).join(",")}`),
      edges: v.edges.map((e, i) => `${e.name}:${day(typed[i])} ${e.time}:${e.steps.map((c) => c.text).join(",")}`), at: v.at == null ? "" : (v.at * 100).toFixed(1), say: v.say };
    if (k === "Date") return { kind: k, title: v.title, first: v.first, days: v.days.map((x) => `${x.n}${x.end ? "E" : x.inside ? "I" : ""}${x.today ? "T" : ""}`), say: v.say, from: day(typed[0]), to: day(typed[1]), clear: v.range };
    // パネルを絞る（段 G2a-4）: 段の見出しは「名前|要約」と印（* 効いている・ ▾ 開いている）。選ぶ欄は「値=見せる字」。値の行は「字 件数」と印（* 選んだ・0 は 0 件）
    if (k === "Filter") {
      const sec = (x) => `${x.name}|${x.sum}${x.on ? "*" : ""}${x.open ? " ▾" : ""}`;
      const opt = (opts, cur) => { const o = opts.find((x) => x[0] === cur); return `${cur}=${o ? o[1] : ""}`; };
      const pb = v.per && v.per[1];
      const shown = v.val.open ? v.vf : v.eq && v.eq.open ? v.vf_eq : null;
      return { kind: k, status: v.status, chips: v.chips.map((c) => `${c.col}${c.rest}${c.on ? "*" : ""}`), err: v.err,
        secs: [v.eq, v.per && v.per[0], v.val].filter(Boolean).map(sec),
        per: v.per && v.per[0].open ? { kind: opt(pb.kinds, pb.kind), n: pb.n ? typed[6] : "", col: pb.cols ? opt(pb.cols, pb.col) : "" } : null,
        val: v.val.open ? { cols: v.cols ? v.cols.map((x) => x[1]) : "wait", col: v.cols ? opt(v.cols, v.col) : "" } : null,
        vf: vfText(shown), clear: v.clear };
    }
    if (k === "Vf") return { kind: k, head: `${v.label}|${v.state}`, vf: { ...vfText(v.vf), state: "", clear: false }, ok: v.ok, clear: v.clear };
    // セットとして保存（段 G2a-4）: 置き場の札の印 * 選んだ・- 押せない
    // 名前を付けて保存（段 G2c-1）: 書けない名前の帯・負ける★を外す印（* 入っている・- 押せない）・保存のボタン（- 押せない）
    if (k === "SaveAs") return { kind: k, title: v.title, note: v.note, name: typed[2], scopes: v.scopes.map((o) => `${o.name}見える${o.see}直せる${o.edit}${o.on ? "*" : ""}${o.ok ? "" : "-"}`),
      std: v.std, no: v.no, unstar: v.unstar ? `${v.unstar[0]}${v.unstar[1]}${v.unstar[2] ? "*" : ""}${v.unstar[3] ? "" : "-"}` : "", button: `${v.button}${v.ok ? "" : "-"}`, err: v.err };
    if (k === "SetSave") return { kind: k, title: v.title, note: v.note, name: typed[2], scopes: v.scopes.map((o) => `${o.name}見える${o.see}直せる${o.edit}${o.on ? "*" : ""}${o.ok ? "" : "-"}`), std: v.std, err: v.err };
    // ダッシュボードを選ぶ面（段 G2a-3）: 行の印 * いまの物・ボタンの印 - 押せない・! もう一度押すと消える
    if (k === "Board") {
      const line = (r) => `${r.name}${r.star}${r.swap ? "組み込みと入れ替え" : ""}${r.inset ? "タブ" : ""}${r.small}${r.inner}${r.on ? "*" : ""}`;
      const grp = (g) => ({ head: g.scope ? `${g.name}直せる${g.edit}` : "", rows: g.rows.map(line) });
      const btn = (b) => `${b.label}${b.on ? "" : "-"}${b.armed ? "!" : ""}`;
      return { kind: k, now: `いま開いている${v.now_set}›${v.now_name}`, sets: v.sets.map(grp), setFor: v.set_for, setActs: v.set_acts.map(btn),
        title: v.title, boards: v.boards.map(grp), acts: v.acts.map(btn), hidden: v.hidden.map((x) => `${x.name}${x.from}戻す${x.ok ? "" : "-"}`) };
    }
    return { kind: k, note: v.note, on: v.on, state: v.state, parts: v.parts.map(([, name, , on]) => `${name}${on ? "*" : ""}${v.on ? "" : "-"}`), slicers: v.slicers_text };
  })();
  // 右クリックのメニュー（段 G2a-3）: [まとまり]・---（線）・「絵 名前（押せない理由） キー」と印（- 押せない・! 赤）
  const menu = d.menu && { head: d.menu.head, rows: d.menu.rows.map((r) => {
    if (r === "Sep") return "---";
    const [k, v] = Object.entries(r)[0];
    if (k === "Group") return `[${v}]`;
    return `${v.icon} ${v.label}${v.disabled && v.why ? `（${v.why}）` : ""}${v.key ? ` ${v.key}` : ""}${v.disabled ? " -" : ""}${v.danger ? " !" : ""}`;
  }) };
  const sb = d.set_bar;
  const picker = sb ? [sb.name, sb.scope, sb.star] : [d.picker.name, d.picker.scope, d.picker.star];
  const tabs = sb ? sb.tabs.map((t) => `${t.name}${t.on ? "*" : ""}${t.out ? "~" : ""}`) : [];
  // ダッシュボードが 1 つも無いときのグリッドの真ん中の知らせ（見出し|次にすること）と、「編集」を出すか
  const none = d.none ? `${d.none[0]}|${d.none[1]}` : "";
  // 数の印（段 G2b。今の画面の data-dr の字）: 数字（設備ごとに並べた数字も 1 つずつ）・横棒の棒・推移の日の棒・表のまとまりの計とセル（並べた字）
  const drs = (b) => {
    if (typeof b === "string") return [];
    const [kind, v] = Object.entries(b)[0];
    const k = (r) => JSON.stringify({ r, c: [], m: 0 });
    // 同じ大きさで並べた値（段 G2c-3b 後半。今の画面の kpiPair の DR(i)）は、値ごとに m を数える
    if (kind === "Kpi" && v.pair) return v.pair.items.flatMap((x, i) => (x.dr ? [JSON.stringify({ r: [], c: [], m: v.at[i] })] : []));
    if (kind === "Kpi") return v.dr ? [JSON.stringify({ r: [], c: [], m: v.at[0] })] : [];
    if (kind === "Facets") return v.items.flatMap((x) => drs(x.body).map((y) => JSON.stringify({ ...JSON.parse(y), f: x.name })));
    if (kind === "Bars") return v[0].empty ? [] : v[0].rows.flatMap((r) => r.cells.map((c) => JSON.stringify({ r: r.key, c: c.c, m: v[0].m })));
    // 時の縦棒（段 G2c-4b-1）: 押せる印（棒・点）ごとに {r: [日], c: 列の葉, m: 値の番号}
    if (kind === "Trend") return v.empty ? [] : v.shapes.flatMap((s) => { const [t, x] = Object.entries(s)[0]; return x.key && (t === "Rect" || t === "Dot") ? [JSON.stringify({ r: x.key.r, c: x.key.c, m: x.key.m })] : []; });
    // 長期推移（版 3.188.0）: 押せる棒の鍵の字そのまま（{r,c,m} か、年の棒・実力の rs・avg・span・v）
    if (kind === "Long") return v.rects.map((r) => r.key).filter(Boolean);
    if (kind === "Plot") return [...new Set([...v.marks.map((x) => x.Box && x.Box.key), ...v.zones.map((z) => z.key)].filter(Boolean).map((x) => JSON.stringify({ r: x.r, c: x.c, m: x.m })))];
    if (kind === "Table") return v.rows.flatMap((r) => r.cells.map((c) => c.dr).filter(Boolean));
    if (kind === "Board") return [...v[0].heads.map((h) => h.dr).filter(Boolean), ...v[0].rows.flatMap((r) => r.parts.flatMap((p) => (p.Cells || []).map((c) => c.dr)).filter(Boolean))];
    return [];
  };
  // 編集のモード（段 G2c-1）: 1 段目のやめる／確かめの段・並べ方・段の数（「段n|選べない数」）か枚数・スライサー ▾ と効いているスライサーの札・元に戻す・状態・
  // 保存（- 押せない）・空いたマス・選んだパネル
  const e = d.edit, eb = e && e.bar;
  const ed = e && { leave: eb.armed ? "変えた所を捨てますか|戻る|捨てる" : eb.leave, flow: eb.scroll ? "scroll" : "fit",
    rows: eb.scroll ? eb.count : `段${eb.rows_now}|${eb.rows.filter((r) => r[1]).length}`, cfg: `スライサー${eb.slicer_off ? " OFF" : ""} ▾`,
    clear: eb.slice_word ? `スライサー ${eb.slice_word} ×` : "", undo: eb.undo, state: eb.dirty ? "未保存の変更" : "変更なし", save: eb.can_save ? `保存${eb.dirty ? "" : "-"}` : "",
    cells: e.cells.map((c) => `${c[0]},${c[1]}`).sort(), sel: e.sel };
  // パネルの道具（組む・編集の 3 つ〈! 消す？〉・⋯）と、升の置き場「x,y,w,h」
  const tool = (t) => (t === "View" ? "組む" : t === "More" ? "⋯" : t.Composing ? "組んでいます" : `edit${t.Edit.armed ? "!" : ""}`);
  // 縦に並べる型（段 G2c-1）: 編集の下に足す帯の字・見ているときの下の知らせの帯の字
  const fl = d.flow, fb = fl && fl.bar;
  const flow = fl && { band: fl.band ? fl.band[1] || "＋ パネル最後のパネルの右か下に足します" : "",
    bar: fb ? (fb.end ? `${fb.total} 枚を全部見ています${fb.top ? "" : "↑ いちばん上へ"}` : `↓ 下にあと ${fb.below} 枚`) : "" };
  // 指を置いた図の物の説明（最後の手順が hover: のとき）と、パネルごとの説明の字（並びは問わず、同じ字は 1 つに。段 G2c-5b）
  const tip = d.tip ? d.tip.lines.join("\n") : "";
  return { focus: vm.focus, tip, head, bar: { picker, tabs, when: e ? "" : d.when, off: !e && d.slicer_off ? "スライサー OFF" : "", edit: !d.none && !e }, ed, flow, none, slicer, pop, menu,
    drill: drillOf(d.drill, d.drill_rows), compose: composeOf(d.compose, d.focus_tag, typed.slice(0, -1)),
    // パネルは読む順（段・列の順）に並べて比べる（今の画面の要素の並びは作った順で、消して戻すと終わりに回る）
    panels: [...d.panels].sort((a, b) => a.at[1] - b.at[1] || a.at[0] - b.at[0]).map((p) => ({ title: p.title, badge: p.badge, own: ownOf(p.own), sub: p.sub + p.flat_note, flat: p.flat ? p.flat[1].map((w, i) => `${w}${(i === 1) === p.flat[0] ? "*" : ""}`).join("|") : "", win: winBarOf(p.win), warn: warn(p.warn), foot: p.foot, filt: p.filt, quick: p.quick.map((x) => x[1]), body: body(p.body),
      ink: inkOf(p), drs: drs(p.body).sort(), tips: [...new Set(vm.tips[p.id])].sort(), tools: tool(p.tools), at: p.at.join(",") })) };
}

/** 組む所（段 G2c-2）の見せる値 → 字の形（webCompose と同じ形）。typed の 8〜13 は組む所の打つ欄（題・検索・期間の数・上位・から・まで）。
    比べる物: 題と空のときの案内・中身のタブ（on は *・既定から変えた印は •）・カラムの欄（「名前|添え書き|行列値の札〈押した形は *〉」・頭の - は使えない列・
    §fx は計算列の見出し・§raw は元の列の見出し）・段の見出し（データの中身のときだけ）・数える物の札・データ・作業日の数え方・文（全体の／行ごとに・
    行・列・値の札と選んだまとめ方・集計・表し方・入れ替え・基準の数の口・小計）・期間（種類・数と単位・から／まで・日付の列）・条件の札・並べ方と上位・連動・
    焦点の枠の下の札 */
/** 稼働の組み方の行の中の物 → 字。typed は ABC の打つ欄〈係数の期間の数・から・まで、段の線 50 個〉 */
function opsText(x, typed) {
  if (x === "PeriodRange") return `［${typed[1]}］〜［${typed[2]}］`;
  const [k, y] = Object.entries(x)[0], on = (b, t) => `${b ? "*" : ""}${t}`;
  switch (k) {
    case "Sel": case "Need": return `〔${y[1]}〕`;
    case "Segs": return y[1].map((s) => on(s[2], s[1])).join("");
    case "Checks": return y.map((s) => on(s[2], s[1])).join("");
    case "Auto": return `${y}自動`;
    case "Chips": return y[1].map((c, i) => `${c}${i ? "←" : ""}×`).join("×");
    case "PeriodN": return `［${typed[0]}］${y}`;
    case "Lims": return `${y.bad ? y.bad[1] : ""}${y.lines.map(([b], i) => `${b[0]}≦［${typed[3 + i]}］%${y.lines.length > 1 ? "×" : ""}`).join("")}${y.add ? "＋ 線" : ""}残りが${y.rest[0]}`;
    default: return y;
  }
}
/** 合わせるデータの所（段 G2c-4i。webCompose の lnk と同じ形）。typed … 名前・計算ごとの名前 4・式 4・単位 4 */
function linkOf(v, data, typed, gv) {
  const seg = (xs) => xs.map(([, n, on]) => `${n}${on ? "*" : ""}`).join(",");
  const W = v.whole, L = W && W.Link, C = W && W.Calc, sd = v.side, both = L && L.both ? "" : "-";
  const part = (p) => `${p.label}(${p.num})`;
  const band = (b, i) => `${b.bad ? "!" : ""}${b.parts ? part(b.parts[0]) : `［${typed[5 + i]}］(${b.raw[1]})`}〔${b.kind}〕${b.parts ? part(b.parts[1]) : ""}＝${typed[1 + i]}(${b.ans}${b.ans_unit})`
    + `|${[b.warn, b.why].filter(Boolean).join(" ")}|${b.raw ? (b.pct ? "%" : "数") : ""}|${b.pct ? "" : typed[9 + i]}|${b.dec}`;
  const tabs = [...v.tabs.map((t) => `${t.name}|${t.small}${t.bad ? ` ⚠ ${t.bad}` : ""}${t.on ? "*" : ""}`), ...(!v.tabs.length ? [] : v.more ? [v.add] : [`${v.add}4 つまで`])];
  const ft = sd || gv, foot = ft ? `${ft.left ? "" : "-"}← 左へ,${ft.right ? "" : "-"}右へ →,${ft.del ? "" : "-"}この${gv ? "まとまり" : "データ"}を外す` : "";
  if (!data) return { tabs, foot };
  return { tabs, foot, modes: seg(v.modes), side: sd ? `${sd.calc ? "" : seg(sd.roles)}|${typed[0]}|${sd.placeholder}|${seg(sd.builds)}|${sd.hint}` : "",
    cards: L ? L.cards.map((c) => `${c.title}|${seg(c.roles)}|${c.axis}|${c.val}|${seg(c.builds)}|${c.place.join("")}`)
      : C ? C.cards.map((c) => `${c.no}${c.name}|${c.meta}|${c.total}${c.whole}|${seg(c.builds)}`) : [],
    extra: L ? `差（実績−目標）${L.diff ? "*" : ""}${both},達成率（実績÷目標 %）${L.rate ? "*" : ""}${both}` : "",
    axis: C && C.axis ? `${C.axis[0]}${C.axis[1] ? `${C.axis[1][1]}にそろえる` : ""}` : "",
    graph: C ? `${C.only ? "計算だけ*,元の数も" : "計算だけ,元の数も*"}|${C.graph}` : "", bands: C ? C.bands.map(band) : [], full: C ? C.full : false };
}
/** 合わせた表の組む所（版 3.196.0。webCompose の board と同じ形）: 表全体〈行・並び・見出し・行の札「名前|隠す-|押せる↑↓」〉と、まとまりの見せ方の節 */
function boardOf(v, pane, typed) {
  const w = v.whole, g = v.group;
  if (w && pane === "data") return { rows: w.rows, by: w.by, group: w.group || "", tree: w.tree == null ? "" : w.tree,
    list: w.list.flatMap((x) => [...(x.name ? [`▸${x.name}|${((h) => `${x.items.length - h} 台${h ? `・隠した ${h}` : ""}`)(x.items.filter((r) => r.hidden).length)}${x.none ? "|なし" : ""}`] : []), ...x.items.map((r) => `${r.key}|${r.hidden ? "隠す" : ""}|${r.up ? "↑" : ""}${r.down ? "↓" : ""}`)]) };
  if (g && pane === "design") return { looks: g.looks.map(([, n, on]) => `${n}${on ? "*" : ""}`).join(","), colors: g.colors.map(([k, c, on]) => `${k ? "" : "自"}#${c.toString(16).padStart(6, "0")}${on ? "*" : ""}`).join(","),
    limits: g.limits ? `${typed[1]}|${typed[2]}|${g.limits}` : "", total: g.total == null ? "" : g.total ? "計の列*" : "計の列", zero: g.zero, title: typed[0], placeholder: g.placeholder };
  return null;
}
function composeOf(v, tag, typed) {
  if (!v) return null;
  const bd = typed.slice(-3), lk = typed.slice(-16, -3);     // 終わりの 3 個は合わせた表のまとまりの欄（boardOf）・その前の 13 個は合わせるデータの欄（linkOf）
  typed = typed.slice(0, -16);
  const f = v.fields;
  const fields = !f || f === "Wait" ? "wait" : f.Err != null ? [`none:${f.Err}`] : (() => {
    const { rows, fx, fx_at, raw_at, hint } = f.Rows, out = [];
    const all = fx ? fx.n + fx.bad : 0;
    const fxs = !fx ? null : `§fx${all ? `${fx.n}|${fx.folded ? "開く ▾" : "畳む ▴"}|${fx.folded ? `${all} 列を畳んでいます` : "一覧で作った列・このパネルの列"}|` : ""}＋ このパネルだけの列`;
    // 計算列の 2 段目（式と種類。読めない式は理由と直す口）
    const fxl = (x) => (x.bad ? `式が読めません · ${x.mine ? "ここで直す ›" : "表示列で直す ›"}` : `= ${x.formula} · ${x.kind}`);
    rows.forEach((r, i) => {
      if (i === fx_at && fxs) out.push(fxs);
      if (i === fx_at && hint) out.push(`hint:${hint}`);
      // 稼働の形の札は［色］1 つ
      if (r.word) { out.push(`${r.name}${r.fx && r.fx.mine ? "✎" : ""}|${r.sub}|${r.btns[2] == null ? "" : `${r.word}${r.btns[2] ? "*" : ""}`}`); return; }
      if (i === raw_at) out.push("§raw");
      out.push(`${r.off ? "-" : ""}${r.name}${r.fx && r.fx.mine ? "✎" : ""}|${r.fx ? fxl(r.fx) : r.sub}|${r.btns.map((b, k) => (b == null ? "" : `${"行列値"[k]}${b ? "*" : ""}`)).join("")}`);
    });
    if (fx_at >= rows.length && fxs) out.push(fxs, ...(hint ? [`hint:${hint}`] : []));
    if (!rows.length) out.push("none:当たるカラムがありません");
    return out;
  })();
  const data = v.pane === "data", st = v.sent, pr = v.period;
  return {
    size: `${+v.w.toFixed(2)},${+v.fw.toFixed(2)}`, title: typed[8], placeholder: v.placeholder, tabs: v.tabs.map((t) => `${t.name}${t.on ? "*" : ""}${t.dot ? "•" : ""}`), fields,
    steps: data ? v.steps.map((x) => `${x.no}${x.name}${x.small}`) : [],
    lnk: linkOf(v.link, data, lk, v.board.group), board: boardOf(v.board, v.pane, bd), source: data && !v.link.whole ? (v.sources.find((x) => x[0] === v.source) || [, ""])[1] : "", basis: data && !v.link.whole ? v.basis || "" : "",
    // 数字の文（「全体の … を出す」）は行・列の枠を描かない（形を数字に替えても行の段は残る。今の画面の sentenceHtml と同じ）
    sent: data && st ? { kpi: st.kpi, rows: st.kpi ? [] : st.rows.map((c) => `${c.name}|${c.part || ""}`), cols: st.kpi ? [] : st.cols.map((c) => `${c.name}|${c.part || ""}`),
      vals: st.vals.map((m) => `${m.name}|${m.agg || ""}|${m.show}|${parOf(m, m.i, typed)}`), swap: st.kpi || st.side || st.group ? "" : st.swap ? "on" : "off", addbase: st.add_base, sub: st.sub ? `${st.sub[0]}${st.sub[1] ? "*" : ""}` : "" } : null,
    period: data && pr ? { kind: pr.name, n: pr.n ? `${typed[10]}${pr.n[1]}` : "", range: pr.range ? `${typed[12]}〜${typed[13]}` : "",
      col: pr.col ? (pr.col[1].find((x) => x[0] === pr.col[0]) || [, "（日付の列がありません）"])[1] : "" } : null,
    conds: data ? v.conds.map(([c, t]) => `${c}|${t}`) : [], sort: data && v.sort ? `${{ "": "決まった順（名前・日付）", desc: "値の大きい順", asc: "値の小さい順" }[v.sort[0]]}|${typed[11]}` : "",
    slice: data && v.slice != null ? v.slice : null, tag: tag ? tag[1] : "",
    // 見本から組む（段 G2c-2b）: 開いているか・札「✓ 名前|説明」と印 *（いまの組みと同じ）
    ex: data && v.examples ? { open: v.examples.open, chips: v.examples.chips.map((c) => `${c.on ? "✓ " : ""}${c.name}|${c.small}${c.on ? "*" : ""}`) } : null,
    // 何の推移を見るか（版 3.188.0）: 札「名前|式*」・一言・区切り・年度の始まり・平均線
    lt: data && v.lt ? { cards: v.lt.cards.map((c) => `${c.name}|${c.small}${c.on ? "*" : ""}`), hint: v.lt.hint.join(""), span: v.lt.span.map((c) => `${c.name}${c.on ? "*" : ""}`).join(","),
      fy: v.lt.fy ? `${v.lt.fy} 月` : "", avg: v.lt.avg.map((c) => `${c.name}${c.on ? "*" : ""}`).join(",") } : null,
    // このパネルだけの列を作る面（段 G2c-4c）: 題・打つ欄〈typed の終わりの 13 個: 名前・式・部品の値 8・区切り・文字数・何文字目から〉・知らせ・
    // 決めるボタン（- は押せない）・消すボタン・開いた部品（形・文〈〔選ぶ欄〕［打つ欄］〉・できる式・読めない理由）
    fx: v.calc ? makeOf(v.calc, typed.slice(-13)) : null,
    calc: data && v.band ? calcOf(v.band, typed) : null, cpop: data && v.per_pop ? cpopOf(v.per_pop, typed) : null,
    // ③ 形（版 3.172.0）: いまの形・すべての形のボタンの字・向く形・開いているときの目的ごとの並び「まとまり|名前,名前*」（* は選んでいる形）
    vis: data && v.vis ? { cur: v.vis.cur ? v.vis.cur.n : "", more: v.vis.open ? "閉じる" : v.vis.hint ? "形を変える…" : `すべての形（${v.vis.all}）…`, hint: v.vis.hint, fit: v.vis.fit.map((f) => f.n),
      grid: v.vis.grid.map(([g, xs]) => `${g}|${xs.map((f) => `${f.n}${f.on ? "*" : ""}`).join(",")}`) } : null,
    // ④ 置き方（段 G2c-3b 後半）: 2 段の見本の札「名前」と印（* は選んでいる・- は押せない〈値が 1 つ〉）・段の名前の添え書き・きつい形の知らせ
    klay: data && v.klay ? { pair: v.klay.pair.map((c) => `${c.name}${c.on ? "*" : ""}${!v.klay.two && c.key ? "-" : ""}`).join(","),
      meta: v.klay.meta.map((c) => `${c.name}${c.on ? "*" : ""}`).join(","), hint: v.klay.two ? "" : "（値が 2 つ以上のとき）", note: kpx(v.klay.note) } : null,
    // 稼働の組み方（版 3.189.0）: 行ごとに「見出し|〔選ぶ欄〕字」と、下の決まり
    ops: data && v.ops ? [...v.ops.rows.map(([l, xs]) => `${l}|${xs.map((x) => opsText(x, typed.slice(-66, -13))).join("")}`), v.ops.hint] : null,
    design: v.pane === "design" && v.design ? designOf(v.design, typed) : null,
    fmt: v.pane === "fmt" && v.fmt ? fmtOf(v.fmt, typed) : null, equip: data ? equipOf(v.equip, typed) : null };
}

/** このパネルだけの列を作る面（段 G2c-4c。webCompose の fx と同じ形） */
function makeOf(x, typed) {
  const at = { Word: (p) => p.text, Pick: (p) => `〔${p.text}〕`, Type: (p) => `［${p.text}］`, Drop: () => "×", Add: (p) => p.text };
  return { title: x.title, name: typed[0], expr: typed[1], msg: x.msg, why: x.why, warn: x.warn, go: `${x.go}${x.ok ? "" : "-"}`,
    del: !x.del ? "" : x.sure ? "もう一度押すと消します（使っている段・値・条件からも外します）" : "この計算列を消す",
    parts: x.parts && { kinds: x.parts.kinds.map(([n, on]) => `${n}${on ? "*" : ""}`).join(","), say: x.parts.sentence.map((p) => at[p.t](p)).join(""), formula: x.parts.formula,
      err: x.parts.err, ok: x.parts.ok } };
}

/** ① の設備の欄（段 G2c-4a。webCompose の equip と同じ形）: 設備の行「字|on|▾▴|すべてに戻す」・開いた箱（読んでいる間は wait。「すべての印|n を選んでいます」・
    札「名前|件数*」・出しきれない数）・並び「いまの札|添え書き」と手で並べた表（読んでいる間は wait）・出し方（置いた所の知らせ、か札・説明・グループの決め方・
    合算の名前と添え書き・グループ「名前|設備*!〈* 入っている・! ほかのグループにも〉」・設備を数えているか・マスタ「まとめ方|グループ:設備」・グループに入らない設備） */
function equipOf(x, typed) {
  if (!x || !x.pick) return null;
  const k = x.pick, o = x.order, sp = x.split;
  return {
    pick: `${k.text}|${k.on ? "on" : ""}|${k.open ? "▴" : "▾"}${k.on ? "|すべてに戻す" : ""}`,
    box: !k.open ? null : k.items == null ? "wait" : { all: `${k.picked ? "" : "*"}${k.picked ? `|${k.picked} を選んでいます` : ""}`,
      items: k.items.map((i) => `${i.label || "（空欄）"}|${i.n}${i.on ? "*" : ""}`), more: k.more ? `ほか ${k.more}（検索で絞ってください）` : "" },
    order: o ? `${o.hand ? "手で並べる" : "決まった順"}|${o.hint}` : "", keys: o && o.hand ? o.keys || "wait" : null,
    split: !sp ? null : sp.mode != null ? { mode: sp.mode, sum: sp.sum ? typed[62] : null, rest: sp.rest ?? null } : sp.placed ? { placed: sp.placed } : {
      chips: sp.chips.map((c) => `${c.name}${c.on ? "*" : ""}`).join(","), why: sp.why,
      src: sp.src == null ? null : ({ panel: "このパネルで作る", master: "設備グループのマスタ" }[sp.src] || ""),
      sum: sp.sum ? `${typed[62]}|${sp.sum[1]}` : null,
      groups: sp.groups ? sp.groups.map((g, i) => `${typed[63 + i]}|${g.members.map(([n, on, t]) => `${n}${on ? "*" : ""}${t ? "!" : ""}`).join(",")}`) : null,
      counting: sp.counting, master: sp.master ? `${sp.master.sets.length ? sp.master.cur : "（設備グループがまだありません）"}|${sp.master.prev.map(([n, t]) => `${n}:${t}`).join("/")}` : null,
      rest: sp.rest ?? null } };
}

/** ④ 置き方の知らせの「数が Npx まで小さくなります」の数は、字を測った大きさ（画面の字の組みで 1px ずれる）。大きさは比べないので伏せる（Web の側も同じ） */
const kpx = (t) => t.replace(/数が \d+px/, "数が Npx");

/** 書式のタブ（段 G2c-3b。webCompose の fmt と同じ形）: 見本「見出し|字と単位|色」・読めないコードの知らせ・数字の単位の欄〈typed の 51〉と横の字・
    分類の札・分類ごとの欄（選ぶ欄の字・桁区切り・負の数の札〈赤の形は「赤」〉・前・後ろの字〈typed の 48・49〉・コード〈typed の 50〉）・
    配置と字（横・縦・字の大きさの札・太字・字の色〈決めていなければ空〉）・グラフの書式の残りがあるか */
function fmtOf(f, typed) {
  const on = (x) => `${x.name}${x.on ? "*" : ""}`, n = f.num, a = f.align;
  return { sample: n.sample.map((c) => `${c.head}|${c.text}${c.unit}|${c.color != null ? hx(c.color) : ""}`), warn: n.warn,
    unit: n.unit ? `${typed[51]}|${n.unit.set ? "自動に戻す" : "自動"}` : null, cats: n.cats.map(on).join(","),
    units: n.units ?? null, digits: n.digits ?? null, div: n.div ?? null, dec: n.dec ?? null, sep: n.sep ?? null,
    negs: n.negs.map((x) => `${x.text}${x.red ? "赤" : ""}${x.on ? "*" : ""}`).join(","),
    pre: n.pre ? typed[48] : null, suf: n.suf != null ? typed[49] : null, code: n.code != null ? typed[50] : null,
    align: a ? { al: a.aligns.map(on).join(","), va: a.valigns ? a.valigns.map(on).join(",") : null, nz: a.nsizes.map(on).join(","), bold: a.bold,
      ncolor: a.ncolor != null ? hx(a.ncolor) : "" } : null,
    chart: f.chart ? chartOf(f.chart, typed) : null };
}

/** 書式のタブのグラフの節（段 G2c-3c。webCompose の fmt.chart と同じ形）: 縦軸の欄は typed の 52・53、基準線の値・名前は 54〜57・58〜61 */
function chartOf(c, typed) {
  const on = (x) => `${x.name}${x.on ? "*" : ""}`, j = (l) => (l ? l.map(on).join(",") : "");
  return { labels: j(c.labels), axes: c.axes.join(","), xdate: c.xdate, xrot: j(c.xrots), y: `${typed[52]}|${typed[53]}|${c.grid}`, legend: j(c.legends), size: j(c.sizes),
    refs: c.refs.map((r, i) => `${typed[54 + i]}|${typed[58 + i]}|${r.colors.findIndex((x) => x[1])}`), add: c.add_ok ? "" : "-",
    series: c.series.length ? c.series.map((s) => [s.name, hx(s.color), s.set ? "set" : "", j(s.kinds), j(s.axes), j(s.labels), j(s.dash), s.now ? s.now[1] : ""].join("|"))
      : ["数え終えると、系列の名前が並びます"] };
}

/** デザインのタブ（段 G2c-3a。webCompose の design と同じ形）: テーマ・枠・数字の形（札と、棒・メーターのときの目標の欄〈typed の 47〉|空のときの知らせ）・
    スタイル・色の組（「まとまり|名前:見本の色」と印 *）・自分の色の並び（| の後の - は「＋ 色」を押せない）。色は #rrggbb */
const hx = (c) => `#${c.toString(16).padStart(6, "0")}`;
function designOf(v, typed) {
  const on = (x) => `${x.name}${x.on ? "*" : ""}`;
  return { themes: v.themes.map(on), frames: v.frames.map(on),
    kpi: v.kpi ? { segs: v.kpi.segs.map(on).join(","), target: v.kpi.target == null ? null : `${typed[47]}|${v.kpi.target ? "" : "目標を入れると出ます"}` } : null,
    styles: v.styles.map(on), pals: v.pals.map((g) => `${g.name}|${g.chips.map((c) => `${on(c)}:${c.colors.map(hx).join("")}`).join(",")}`),
    own: v.own ? `${v.own.map(hx).join(",")}|${v.own.length >= 10 ? "-" : ""}` : null };
}

/** 値の札の決める数（段 G2c-2b-2: p%点の p・Cpk の下限・上限。typed の 26〜31・32〜37・38〜43）→「p90,下限1」 */
const parOf = (m, i, typed) => (m.par || []).map((l) => `${l}${typed[{ p: 26, 下限: 32, 上限: 38 }[l] + i]}`).join(",");

/** 値の計算の段（段 G2c-2b-2）: 値ごとに「名前|式の欄|変わり方（読めない式は !理由）|よく使う計算|小数|割る数（無ければ空・割らなければ 基準）|
    単位の欄|単位の欄の空の案内|見出し」・すべての値で式を出すか（無ければ null）・灰の札の知らせ。typed の 14〜19 は式・20〜25 は単位の欄 */
const DEC_NAMES = { null: "自動", 0: "整数", 1: "1桁", 2: "2桁", 3: "3桁" };
function calcOf(b, typed) {
  const out = (it) => (it.bad ? `!${it.bad}` : it.out ? (it.out.before != null ? `${it.out.before}→${it.out.after}` : `計 ${it.out.after}`) : "");
  return { items: b.items.map((it) => [it.name, typed[14 + it.i], out(it), it.quick || "", DEC_NAMES[it.dec ?? null] || "", it.per == null ? "" : it.per || "基準",
    typed[20 + it.i], it.unit_ph, it.head == null ? "" : it.head ? "出さない" : "式を出す"].join("|")), all: b.all_head ?? null, note: b.note };
}

/** 割る数・基準の数の面（段 G2c-2b-2）: 題・例の見出し・行「印（* 選んでいる・~ 値にある・- 使えない）名前|数え方|例|総計|✎」・知らせ・なし（割らない）
    （on 押せる・- 押せない・空は無い）。作る所は 名前・式・単位の欄（typed の 44〜46）・設備ごとに足すか・知らせ（! は読めない）・作る／直す */
function cpopOf(v, typed) {
  if (v.form) {
    const f = v.form;
    return { head: v.title, form: { name: typed[44], expr: typed[45], unit: typed[46], each: f.each, msg: `${f.bad ? "!" : ""}${f.msg}`, save: f.save } };
  }
  const mark = (it) => `${it.on ? "*" : ""}${it.had ? "~" : it.off ? "-" : ""}`;
  return { head: v.title, ex: v.ex_head, items: [...v.fixed, ...v.own].map((it) => `${mark(it)}${it.name}|${it.how}|${it.ex}|${it.tot}|${it.edit ? "✎" : ""}`),
    note: v.note || "", none: v.none == null ? "" : v.none ? "on" : "-" };
}

/** 明細の窓（段 G2b）の見せる値 → 字の形（webDrill と同じ形）。行の表の端の札（列の幅で決まる）・読んでいる印は比べない */
function drillOf(v, rows) {
  if (!v) return null;
  const st = v.setup;
  const tree = (() => {
    const t = v.tree;
    if (t === "Wait") return "wait";
    const [k, x] = Object.entries(t)[0];
    if (k === "Err") return `err:${x}`;
    if (k === "No") return `no:${x}`;
    if (k === "Empty") return `${x.total} 行|${x.lots || ""}`;
    return { head: [x.head, x.thv, x.thn ? "行" : null, x.lots_head].filter((y) => y != null).join("|"),
      nodes: x.nodes.map((n) => `${n.lv}:${n.has ? (n.open ? "▾" : "▸") : ""}${n.text}|${n.v}|${[n.n, n.lots].filter((y) => y != null).join("|")}${n.sel ? "*" : ""}${n.other ? "~" : ""}`),
      foot: `計 ${x.foot}|${x.foot_right}` };
  })();
  const rv = (() => {
    const r = v.rows;
    if (r === "Wait") return "wait";
    const [k, x] = Object.entries(r)[0];
    if (k === "Err") return `err:${x}`;
    if (k === "No") return `no:${x.title}|${x.msg}`;
    return { title: x.title, big: `${x.big}行`, check: x.check ? `${x.check.text}${x.check.bad ? "!" : ""}` : "", unsel: x.unsel, notes: x.notes,
      conds: x.conds.map((c) => `${c.what}|${c.value}|${["cell", "path"].includes(c.from) ? c.from : ""}`),
      cols: x.cols.map((c) => `${c.used ? "•" : ""}${c.name}${c.sort === true ? " ▼" : c.sort === false ? " ▲" : ""}`), rows: rows.map((r) => r.join("|")),
      sum: `計 ${x.sum}|${x.sum_right}`, list: x.list_ok };
  })();
  return { src: v.src, crumbs: v.crumbs.map((c) => `${c.small}|${c.value}|${c.n}${c.on ? "*" : ""}`),
    fields: v.fields.map((f) => `${f.name}|${f.info}${f.on ? "*" : ""}`), fcount: `${v.fields.length} 列`, hidden: v.hidden ? `値の無い ${v.hidden} 列は出していません` : "",
    chips: st.chips.map((c, i) => `${i + 1}${c.name}${c.part != null ? `|${c.part}` : ""}`), sug: st.sug.length ? `${st.sug_head}:${st.sug.map((x) => `＋ ${x[1]}`).join(",")}` : "",
    agg: st.agg, aggOff: st.agg_off, vcol: st.vcol || "", all: st.all, tree, rows: rv };
}

/** 頁の中: Web の DOM → 字の形（textOf と同じ形） */
function webText() {
  const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const tx = (el) => (el ? el.textContent : "");
  const rgbHex = (c) => `#${c.match(/\d+/g).slice(0, 3).map((y) => (+y).toString(16).padStart(2, "0")).join("")}`;
  const shown = (el) => !!el && !el.hidden && getComputedStyle(el).display !== "none";
  const tabs = $$(".screen-tabs .screen-tab").filter((b) => shown(b) && !b.classList.contains("tab-more")).map((b) => tx($(".tab-name", b)));
  const mb = $("#modeBadge");
  const head = { name: tx($(".brand h1")), subtitle: tx($(".brand-sub")), version: tx($("#verBadge")).replace(/^VER/, ""), tabs,
    route: tx(mb).replace(tx($(".mb-key", mb)), ""), role: tx($("#meChip")), master: shown($("#masterBtn")), appDot: shown($("#appDot")) };
  const pick = $("#dashBar .db-pick");
  const own = (el) => (el ? [...el.childNodes].filter((x) => x.nodeType === 3).map((x) => x.textContent).join("") : "");
  // 数の字（.dp-num の small〈単位〉を除いた字。書式コードの色は numHtml が span で包む）とその色（#rrggbb。無ければ空）
  const ntext = (el) => (el ? [...el.childNodes].filter((x) => !(x.nodeType === 1 && x.tagName === "SMALL")).map((x) => x.textContent).join("") : "");
  const ncol = (el) => {
    const s = el && $("span[style*=color]", el), m = s && /#[0-9a-f]{6}/i.exec(s.getAttribute("style"));
    return m ? m[0].toLowerCase() : "";
  };
  const offb = $("#dashBar [data-ds-cfg]");
  const setTabs = $$("#dashBar .db-tab").map((t) => `${tx(t)}${t.classList.contains("on") ? "*" : ""}${t.classList.contains("is-out") ? "~" : ""}`);
  const r2 = $("#dashBar .db-r2");
  const bar = { picker: [tx($("b", pick)), tx($("small", pick)), !!$(".db-std", pick)], tabs: setTabs, when: tx($("#dashBar .db-when")), off: r2 ? "" : own(offb),
    edit: !!$("#dashBar [data-db-editmode]") };
  // 編集のモード（段 G2c-1。textOf の ed と同じ形）
  const rs = r2 && $("[data-db-rows]", r2), sv = r2 && $("[data-db-save]", r2), armed = $("#dashBar .db-armed");
  const ed = r2 ? { leave: armed ? `${tx(armed)}|${tx($("#dashBar [data-db-stay]"))}|${tx($("#dashBar [data-db-discard]"))}` : tx($("#dashBar [data-db-leave]")),
    flow: $(".db-flowb.is-on", r2)?.dataset.dbFlow || "", rows: rs ? `段${rs.value}|${$$("option:disabled", rs).length}` : tx($(".db-count", r2)),
    cfg: tx($("[data-ds-cfg]", r2)), clear: tx($("[data-ds-clear]", r2)), undo: !$("[data-db-undo]", r2).disabled, state: tx($(".db-state", r2)),
    save: sv ? `${tx(sv)}${sv.disabled ? "-" : ""}` : "", cells: $$("#dashGrid [data-cell]").map((c) => c.dataset.cell).sort(),
    sel: $("#dashGrid .db-p.is-sel")?.dataset.id || "" } : null;
  const ne = $("#dashGrid .db-none"), none = ne ? `${tx($("b", ne))}|${tx($("span", ne))}` : "";
  const chips = (g) => (g ? $$(".ds-chip:not(.ds-pick)", g).map((c) => `${c.textContent}${c.classList.contains("on") ? "*" : ""}`) : []);
  const grp = (sel) => $$("#dashSlicer .ds-chips").find((g) => g.querySelector(sel));
  const slicer = shown($("#dashSlicer")) && $("#dashSlicer .ds-bar") ? { periods: chips(grp("[data-ds-period]")), month: tx($("#dashSlicer .ds-month b")), date: tx($("#dashSlicer .ds-date")), equips: chips(grp("[data-ds-all]")),
    pick: own($("#dashSlicer .ds-pick")), hits: tx($("#dashSlicer .ds-hits")), none: tx($("#dashSlicer .ds-l.is-none")) } : null;
  const pe = $(".db-pop"), vp = $(".vf-pop");
  // 値で絞る部品（パネルを絞る面に埋め込んだ形〈下に状態と外す〉と、浮かぶ面〈状態は見出し・外すは下のボタン。ここでは空〉）
  const vfOf = (ve) => {
    if (!ve) return null;
    const all = $("[data-vf-all]", ve), cd = $(".vf-conds", ve), cadd = cd && $("[data-vf-cadd]", cd);
    return { search: $("[data-vf-search]", ve).value, add: $("[data-vf-addmode]", ve) ? $("[data-vf-addmode]", ve).checked : null,
      all: all ? `${tx(all.parentNode)}${all.checked ? "*" : all.indeterminate ? "~" : ""}` : "",
      rows: $$(".vf-it", ve).map((l) => `${tx($(".vf-lab", l))}${tx($(".vf-n b", l))}${$("input", l).checked ? "*" : ""}${l.classList.contains("is-zero") ? "0" : ""}`),
      wait: !!$(".vf-wait", ve), err: tx($(".vf-err", ve)), none: !!$(".vf-none", ve),
      conds: cd ? { open: cd.classList.contains("is-open"), small: tx($(".vf-ctog small", cd)),
        rows: $$(".vf-crow", cd).map((r) => `${$("[data-vf-op]", r).value}|${$("[data-vf-val]", r).value}|${$("[data-vf-val]", r).disabled ? "-" : ""}|${tx($(".vf-read", r))}`), add: tx(cadd) } : null,
      state: tx($(".vf-estate .vf-state", ve)), clear: !!$(".vf-estate [data-vf-clear]", ve) };
  };
  let pop = null;
  const owBtn = (b) => `${tx(b)}${b.classList.contains("on") ? "*" : ""}${b.getAttribute("aria-expanded") === "true" ? "!" : ""}`;
  if (vp) {
    // 浮かぶ「値で絞る」の面（段 G2c-2b。組む所の条件）: 見出し〈列|状態〉・部品・OK と「絞り込みを外す」を押せるか
    pop = { kind: "Vf", head: `${tx($(".vf-head b", vp))}|${tx($(".vf-head .vf-state", vp))}`, vf: vfOf(vp), ok: !$("[data-vf-ok]", vp).disabled,
      clear: !$(".vf-foot [data-vf-clear]", vp).disabled };
  } else if (pe && pe.classList.contains("db-slicepop")) {
    pop = $(".df-none", pe) ? { kind: "PickWait" } : { kind: "Pick", sets: $$("[data-ds-set] option", pe).map((o) => `${o.textContent}${o.selected ? "*" : ""}`),
      groups: $$(".ds-g", pe).map((g) => { const ck = $("[data-ds-gck]", g);
        return { name: tx($(".ds-gh b", g)), count: tx($(".ds-gh small", g)), mark: ck ? (ck.indeterminate ? "~" : ck.checked ? "*" : "") : "", members: $$("[data-ds-eq]", g).map((x) => `${x.dataset.dsEq}${x.checked ? "*" : ""}`) }; }) };
  } else if (pe && pe.classList.contains("db-calpop")) {
    pop = { kind: "Date", title: tx($(".ds-calh b", pe)), first: $$(".ds-cal > span", pe).length,
      days: $$(".ds-day", pe).map((b) => `${b.textContent}${b.classList.contains("is-end") ? "E" : b.classList.contains("is-in") ? "I" : ""}${b.classList.contains("is-today") ? "T" : ""}`),
      say: tx($(".ds-calsay", pe)), from: $("[data-ds-from]", pe).value, to: $("[data-ds-to]", pe).value, clear: !!$("[data-ds-dateclear]", pe) };
  } else if ($(".lg-rest")) {
    pop = { kind: "LotList", head: tx($(".lg-rest-h")), rows: $$(".lg-rest [data-lg-one]").map((b) => `${rgbHex(getComputedStyle($("i", b)).backgroundColor)}${tx($("b", b))}|${tx($("small", b))}`) };
  } else if (pe && pe.classList.contains("lgc-pop")) {
    const way = (b) => { const s = $("span", b), sm = $("small", s), pv = $$(".lgc-pv i", b);
      return `${tx(s.firstChild)}${sm ? `|${tx(sm)}` : ""}${b.classList.contains("on") ? "*" : ""}${pv.length ? `:${pv.map((i) => rgbHex(getComputedStyle(i).backgroundColor)).join("+")}` : ""}`; };
    const of = (c) => $$(`.lgc-s${c} .lgc-it`, pe).map(way);
    pop = { kind: "LotColor", back: tx($(".lgc-back", pe)), keys: of("k"), state: of("s"), cols: /読んでいます/.test(tx($(".lgc-sc", pe))) ? "wait" : of("c") };
  } else if (pe && pe.classList.contains("ow-pop")) {
    // 稼働のガントの横の範囲を決める面（段 G2c-4f）
    const lab = (r) => tx($(".ow-l", r)), rows = $$(".ow-row", pe), i = $(".ow-bar i", pe);
    pop = { kind: "Win", title: tx($(".ow-head b", pe)), rows: rows.filter((r) => !$(".ow-date", r)).map((r) => `${lab(r)}:${$$("button", r).map(owBtn).join(",")}`),
      edges: rows.filter((r) => $(".ow-date", r)).map((r) => `${lab(r)}:${$(".ow-date", r).value} ${$(".ow-hour", r).selectedOptions[0].textContent}:${$$("button", r).map(tx).join(",")}`),
      at: i ? parseFloat(i.style.left).toFixed(1) : "", say: tx($(".ow-prev small", pe)) };
  } else if (pe && pe.classList.contains("df-pop")) {
    const vis = (el) => !!el && el.getClientRects().length > 0;
    const sel = (el) => (el ? `${el.value}=${el.selectedOptions[0]?.textContent ?? ""}` : "");
    const secs = $$(".df-sec", pe).filter((x) => !x.hidden).map((x) => { const h = $(".df-sech", x), sum = $(".df-sum", h);
      return `${tx($("b", h))}|${tx(sum)}${sum.classList.contains("on") ? "*" : ""}${x.classList.contains("is-open") ? " ▾" : ""}`; });
    const per = $('[data-sec="per"].is-open', pe) ? { kind: sel($("[data-df-pkind]", pe)), n: $("[data-df-pn]", pe)?.value || "", col: sel($("[data-df-pcol]", pe)) } : null;
    const colSel = $("[data-df-col]", pe);
    const val = $('[data-sec="val"].is-open', pe) ? { cols: colSel ? $$("option", colSel).map((o) => o.textContent) : "wait", col: sel(colSel) } : null;
    const ve = $$(".vf-embed", pe).find(vis);
    const vf = vfOf(ve);
    pop = { kind: "Filter", status: tx($(".df-st", pe)), chips: $$(".df-chip", pe).map((c) => `${tx($(".df-chipb", c))}${c.classList.contains("on") ? "*" : ""}`), err: tx($(".df-top .db-poperr", pe)),
      secs, per, val, vf, clear: !$("[data-df-clear]", pe).disabled };
  } else if (pe && $("#dbSaveName", pe)) {
    const un = $("#dbUnstar", pe), dos = $("[data-db-dosave]", pe);
    pop = { kind: "SaveAs", title: tx($(".db-pophead b", pe)), note: tx($(".db-pophead small", pe)), name: $("#dbSaveName", pe).value,
      scopes: $$(".db-radio", pe).map((l) => `${tx(l)}${$("input", l).checked ? "*" : ""}${$("input", l).disabled ? "-" : ""}`), std: $("#dbSaveStd", pe).checked,
      no: tx($(".db-planno", pe)), unstar: un ? `${tx(un.parentNode)}${un.checked ? "*" : ""}${un.disabled ? "-" : ""}` : "", button: `${tx(dos)}${dos.disabled ? "-" : ""}`,
      err: tx($(".db-poperr", pe)) };
  } else if (pe && $("#dbSetName", pe)) {
    pop = { kind: "SetSave", title: tx($(".db-pophead b", pe)), note: tx($(".db-pophead small", pe)), name: $("#dbSetName", pe).value,
      scopes: $$(".db-radio", pe).map((l) => `${tx(l)}${$("input", l).checked ? "*" : ""}${$("input", l).disabled ? "-" : ""}`), std: $("#dbSetStd", pe).checked, err: tx($(".db-poperr", pe)) };
  } else if (pe && pe.classList.contains("db-cfgpop")) {
    pop = { kind: "Cfg", note: tx($(".db-pophead small", pe)), on: $("[data-ds-on]", pe).checked, state: tx($(".ds-swrow small", pe)),
      parts: $$(".ds-part", pe).map((l) => `${tx($("b", l))}${$("input", l).checked ? "*" : ""}${l.classList.contains("is-dim") ? "-" : ""}`), slicers: tx($$(".ds-ph", pe)[1]?.querySelector("small")) };
  } else if (pe && pe.classList.contains("db-pickpop")) {
    const cols = $$(".db-pcol", pe);
    const grp = (lg) => ({ head: tx($(".tpa-sch", lg)), rows: $$(".db-li", lg).map((b) => `${tx(b)}${b.classList.contains("on") ? "*" : ""}`) });
    const lgs = (c) => $$(":scope > .db-lg:not(.db-hid)", c).map(grp);
    const btn = (b) => `${tx(b)}${b.disabled ? "-" : ""}${b.classList.contains("is-armed") ? "!" : ""}`;
    pop = { kind: "Board", now: tx($(".db-now", pe)), sets: lgs(cols[0]), setFor: tx($(".db-setfor", cols[0])), setActs: $$(".db-setacts button", cols[0]).map(btn),
      title: tx($(".db-pophead b", cols[1])), boards: lgs(cols[1]), acts: $$(":scope > .db-popacts button", cols[1]).map(btn),
      hidden: $$(".db-hidli", cols[1]).map((h) => `${tx(h)}${$("button", h).disabled ? "-" : ""}`) };
  }
  const me = $(".tpa-menu"), mp = $(".db-pop.db-morepop");
  // 狭いパネルの「⋯」の面（段 G2c-1。GPUI は見出しと絵の無いメニュー）: 「字 キー」と印（! 赤）
  const menu = mp ? { head: "", rows: $$(".db-li", mp).map((x) => `${tx($("b", x))}${$("small", x) ? ` ${tx($("small", x))}` : ""}${x.classList.contains("is-danger") ? " !" : ""}`) } : me && { head: tx($(".tm-head", me)), rows: [...me.children].filter((x) => !x.classList.contains("tm-head")).map((x) => {
    if (x.tagName === "HR") return "---";
    if (x.classList.contains("tm-group")) return `[${tx(x)}]`;
    const sp = $("span", x), why = $(".tm-why", sp), label = [...sp.childNodes].filter((c) => c !== why).map((c) => c.textContent).join("");
    return `${tx($(".tm-ico", x))} ${label}${x.disabled && why ? `（${tx(why)}）` : ""}${$("kbd", x) ? ` ${tx($("kbd", x))}` : ""}${x.disabled ? " -" : ""}${x.classList.contains("is-danger") ? " !" : ""}`;
  }) };
  // パネルの見せ方（段 G2c-3a）: 枠・系列の色の頭（--pc）・横棒と時の縦棒の印の色（同じ物は 1 つ。スタイルを当てた印は /スタイル）
  const FR = (window.DashStyle ? window.DashStyle.FRAMES : []).map((f) => f[0]);
  const markOf = (el) => {
    // 線・面の点（circle）は白い地に系列の色の縁なので、縁の色で読む（段 G2c-3c-2。ロリポップの丸は縁が無く、中を系列の色で塗る）
    const f = (el.tagName === "circle" ? el.getAttribute("stroke") || el.getAttribute("fill") : el.getAttribute("fill")) || "", g = /^url\(#(.+)\)$/.exec(f);
    const c = g ? el.ownerSVGElement.querySelector(`[id="${g[1]}"] stop[offset="1"]`).getAttribute("stop-color") : f;
    const fo = el.getAttribute("fill-opacity");
    const st = g ? "grad" : fo === ".22" ? "outline" : fo === ".62" ? "soft" : el.getAttribute("filter") ? "shadow" : el.getAttribute("rx") === "4" ? "round" : "";
    return `${c.toLowerCase()}${st ? `/${st}` : ""}`;
  };
  const inkOf = (p, kind) => {
    const frame = p.classList.contains("is-emph") ? "emph" : FR.find((f) => p.classList.contains(`is-frame-${f}`)) || "card";
    const marks = kind === "Bars" || kind === "Trend" || kind === "Long" ? [...new Set($$(".dp-chart svg [data-dr]", p).map(markOf))].slice(0, 8) : [];
    return `${frame}|${p.style.getPropertyValue("--pc").trim().toLowerCase()}|${marks.join(",")}`;
  };
  const body = (p) => {
    const sp = $(".sp-list", p), spw = $(".sp-head", p);
    if (spw) return { kind: "Slicer", head: tx(spw), cards: $$(".sp-v", p).map((b) => `${tx($("span", b))}|${tx($(".sp-n", b))}|${Math.round(parseFloat($("i", b).style.width))}${b.classList.contains("on") ? "*" : b.classList.contains("is-out") ? "~" : ""}`),
      size: `${getComputedStyle(sp).gridTemplateColumns.split(" ").length}|${$(".sp-v", sp).offsetHeight}`, foot: tx($(".sp-foot", p)) };
    const fc = $$(".dp-facet", p);
    if (fc.length) return { kind: "Facets", items: fc.map((f) => { const num = $(".dp-num", f); return `${tx($("h4", f))}|${num ? own(num) + tx($("small", num)) : JSON.stringify(body($(".dp-fbox", f)))}`; }) };
    // 数字の形（段 G2c-3a）: 目標までの棒（低いパネルは 1 行の形）とメーター
    const kb = $(".dp-kbar", p), ga = $(".dp-gauge", p);
    if (kb) { const num = $(".dp-num", kb); return { kind: "KpiBar", row: kb.classList.contains("is-row"), num: ntext(num), unit: tx($("small", num)), rate: tx($(".dp-krate", kb)),
      meta: kb.classList.contains("is-row") ? kb.title : tx($(".dp-kmeta", kb)), fill: $(".dp-track i", kb).style.width,
      color: ncol(num) || kb.parentElement.style.getPropertyValue("--dp-nc").trim().toLowerCase() }; }
    if (ga) return { kind: "Gauge", num: tx($(".dp-gnum", ga)), rate: tx($(".dp-grate b", ga)), meta: $$(".dp-grate small", ga).map(tx).join("|") };
    const kpi = $(".dp-kpi", p);
    if (kpi) {
      const num = $(".dp-num", kpi), bx = kpi.parentElement, pr = $(".dp-kpair", kpi), mt = $(".dp-kmeta", kpi);
      const nc = (n) => ncol(n) || bx.style.getPropertyValue("--dp-nc").trim().toLowerCase();
      return { kind: "Kpi", num: pr ? tx(num) : ntext(num), unit: pr ? "" : tx($("small", num)), meta: tx(mt), color: nc(num),
        look: `${bx.dataset.al || ""}|${bx.dataset.va || ""}|${bx.dataset.nb || ""}`,
        top: !!mt && !!(mt.compareDocumentPosition(pr || num) & Node.DOCUMENT_POSITION_FOLLOWING),
        subs: $$(".dp-ksub > span", kpi).map((x) => `${tx($("small", x))}|${tx($("b", x))}`),
        pair: pr ? $$(".dp-kv", pr).map((x) => { const n = $(".dp-num", x); return `${pr.classList.contains("is-side") ? "side" : "stack"}|${tx($(":scope > small", x))}|${tx(n)}|${nc(n)}`; }) : [] };
    }
    // 工程表（版 3.192.0）: 頭の行と表の行の字。引き出しとパネルで同じ
    const seenT = (x) => (x && shown(x) ? tx(x) : "");
    const lgT = (e) => ({ head: [tx($(".lg-tname b", e)), seenT($(".lg-tname small, .is-sub > small", e)), $(".lg-warn", e) ? "⚠" : "", seenT($(".lg-tsum", e)).replace(/ /g, ""),
      shown($(".lg-tkey", e)) ? `凡例${shown($(".lg-tks", e)) ? "＋" : ""}` : ""].join("|"),
      rows: $$("tbody tr", e).map((r) => [...[...r.children].slice(0, 5).map((c) => tx(c)), $$(".lg-tw,.lg-tk", r).map((x) => (+x.style.width.slice(0, -1)).toFixed(1)).join("+")].join("|")) });
    const lt = $(".lg-tab-wrap", p);
    if (lt) return { kind: "Steps", say: tx($(".lg-tab-empty", lt)), table: $(".lg-tname", lt) ? lgT(lt) : null,
      tabs: $(".lg-tset", lt) ? [seenT($(".lg-tset > small", lt)), ...$$(".lg-ttab", lt).filter(shown).map((x) => tx(x) + (x.matches(".is-on") ? "*" : "")), seenT($(".lg-tstep", lt))].join("|") : "" };
    const tb = $(".lg-wrap", p) ? [] : $$(".db-table", p);   // ロットの流れの引き出しの工程表は Lots の中で読む
    if (tb.length) {
      const bh = $(".db-boardhead", p);
      const head1 = $$("thead tr:first-child th", tb[0]).slice(1).map((th) => tx(th));
      const cols = $$("thead tr:nth-child(2) th", tb[0]).map((th) => tx(th));
      const rows = tb.flatMap((t) => $$("tbody tr", t).filter((tr) => !tr.hidden).map((tr) => tr.matches(".db-gtr") ? [`▸${tx($("span", tr))}`, tx($("small", tr))] : [tx($("th", tr)), ...$$("td", tr).map((td) => tx(td))]));
      return { kind: "Board", fs: String(parseFloat(getComputedStyle(tb[0]).fontSize)), flags: $$(".db-warn", bh).map(tx), meta: tx($(".db-meta", bh)), heads: head1, cols, rows };
    }
    const pt = $(".dp-tbl .pv-table", p);
    if (pt) return { kind: "Table", fs: String(parseFloat(getComputedStyle(pt).fontSize)), heads: $$("thead th", pt).map((h) => tx(h)),
      rows: $$("tbody tr", pt).filter((tr) => !tr.hidden).map((tr) => [{ "is-grand": "Grand", "is-sub": "Sub", "is-other": "Other" }[tr.className] || (tx(tr.cells[0]) === "（全体）" ? "All" : "Data"),
        ...[...tr.cells].map((c) => tx(c))].join("|")), align: `${pt.closest(".dp-tbl").parentElement.dataset.al || ""}|${pt.closest(".dp-tbl").parentElement.dataset.nb || ""}` };
    if ($(".dp-empty", p)) return $(".dp-empty.is-low", p) ? { kind: "Empty", text: tx($(".dp-empty", p)) } : { kind: "Empty" };
    // 描けない理由（長期推移の形だけ言葉も比べる）
    const ce = $(".dp-chart .pv-cempty", p);
    if (ce) return /^(長期推移|設備の実力)/.test(tx(ce)) ? { kind: "Empty", text: tx(ce) } : { kind: "Empty" };
    const oa = $(".oa-wrap", p);
    if (oa) {
      const c = $(".oa-chart", oa), row = (tr) => [...tr.cells].filter(shown).map(tx).join("|"), rgb = (x) => x.getAttribute("fill").toLowerCase();
      return { kind: "Abc", tabs: $("select", oa) ? `〔${$("select", oa).selectedOptions[0].textContent}〕` : $$(".oa-tab", oa).map((b) => `${tx(b)}${b.classList.contains("on") ? "*" : ""}`).join(","),
        note: shown($(".oa-notes", oa)) ? tx($(".oa-notes", oa)) : "",
        chart: c ? { texts: $$("text", c).map(tx), marks: `${$$(".oa-lim", c).length},${$$("rect", c).length},${$$(".oa-dot", c).length}`, colors: $$("rect", c).map(rgb).join(",") } : null,
        heads: row($("thead tr", oa)), rows: $$("tbody tr", oa).map(row), foot: $$(".oa-foot > span", oa).filter((x) => shown(x) && x.textContent).map(tx) };
    }
    const lw = $(".lg-wrap", p);
    if (lw) {
      const lgPk = (f) => { const k = $(".lg-pick", f), more = $(".lg-more", f);
        return [$(".lg-find", f).value, tx($(".lg-miss", f)), seenT($(".lg-hint", f)) && "使い方", !k ? "" : k.matches(".is-set")
          ? `${seenT($(".lg-sx", k)).trim()}${tx($("b", k)).match(/(\d+) ?ロット/)[1]}:${$$(".lg-mem", k).filter(shown).map((x) => tx(x) + (x.matches(".is-on") ? "*" : "")).join(",")}${more && shown(more) ? tx($("[data-lg-n]", more)) : ""}`
          : `${tx($("b", k))}${$(".lg-warn", k) ? "⚠" : ""}${tx($(".lg-plt:not([hidden])", k)?.querySelector(".lg-pl2[hidden]") ? $(".lg-plt", k).firstChild : $(".lg-plt:not([hidden])", k))}`].join("|"); };
      const sv = $(".lg-svg:not(.lg-svgc)", lw), t = (q) => $$(q, sv).map(tx), n = (q) => $$(q, sv).length, nx = (x, k) => Math.round(+x.getAttribute(k)), hex6 = (c) => (/^rgb/.test(c) ? `#${c.match(/\d+/g).slice(0, 3).map((y) => (+y).toString(16).padStart(2, "0")).join("")}` : c.toLowerCase());
      const names = $$("text.og-name", sv), avgs = $$("text.lg-avg:not(.lg-pd)", sv), pds = t("text.lg-pd"), ft = $(".og-foot", lw);
      const lane = (r, i) => { const e = names[i].closest(".lg-exp"), x = $(".lg-expx", names[i]);
        const nm = x ? [tx(names[i]).slice(0, -tx(x).length), tx(x)] : [tx(names[i])], av = avgs[i] ? [tx(avgs[i].firstChild), tx($(".lg-avgw", avgs[i])), pds[i]].filter(Boolean) : [];
        return `${[...(e ? [tx($(".lg-expa", e))] : []), ...nm, ...av].join("|")}@${nx(r, "y")}+${nx(r, "height")}`; };
      const bead = $$(".lg-bead, .lg-full", sv).filter(shown);
      return { kind: "Lots", head: [...$$(".og-tick, .og-dayl", sv), ...$$("text.og-nowl", sv), ...$$(".lg-head, .lg-headn", sv), ...$$(".lg-expallt", sv)].map(tx), avghead: t("text.og-head").join(""), lanes: $$(".lg-lane", sv).map(lane), bands: t(".lg-bandn"),
        counts: $$(".lg-n", sv).filter(shown).map(tx).sort(), labels: t(".lg-lab").sort(), marks: [n(".lg-grid"), n(".og-day"), n(".og-now"), sv.classList.contains("is-nostr") ? 0 : n(".lg-str"), bead.length, n("rect.og-run"), n(".lg-open"), n(".lg-end"), n(".lg-cov")].join(","),
        at: bead.map((x) => ["x", "y", "width", "height"].map((k) => nx(x, k)).join(" ")).sort().slice(0, 24), colors: [...new Set(bead.map((x) => x.getAttribute("fill").toLowerCase()))].sort().join(","), scroll: !!$(".lg-scroll", lw),
        legend: (shown(ft) ? $$(".lg-cleg > span[title]:not(.lgc-more)", lw) : []).map((x) => `${$$("i", x).map((i) => hex6(i.style.backgroundColor)).join("+")}${tx(x)}`).join("|"), keys: $$(".lg-keyrow .og-key > span", lw).filter((x) => x.getClientRects().length).map(tx).join(""), lowkey: $$(".lg-lleg, .lg-note", lw).map(tx).join(""), shown: tx($(".lg-lown:not(.lg-lleg)", sv) || $(".lg-shown", ft)).replace("▾", ""), note: tx($(".lg-allon, .lg-allbtn", ft)).replace(/^▼ あと \d+ レーン/, ""),
        pick: shown(ft) ? lgPk(ft) : "", sel: [$$(".lg-lot.is-pick", sv).length, sv.classList.contains("is-one") ? n(".lg-lot.is-pick .lg-wm") : 0].join(","),
        hint: t(".lg-zhint").join(""), zoom: tx($("[data-lg-unzoom]", lw)), over: $$(".lg-ov, .lg-ovw", sv).map((x) => `${nx(x, "x")}+${nx(x, "width")}`).join(","),
        color: shown(ft) && $(".lgc-btn", ft) ? `色${seenT($(".lgc-btn b", ft)) ? ` ${tx($(".lgc-btn b", ft))}` : ""}${$(".lgc-tag", ft) ? ($(".lgc-tag.is-short", ft) ? "・⟲" : "・この PC") : ""}${$(".lg-cleg.is-short:not([hidden]) .lgc-rng", ft) ? "・短い名" : ""}` : "",
        drawer: $(".lg-det", lw) ? lgT($(".lg-det", lw)) : null, tip: $$(".lg-tip:not([hidden]) > *").filter(shown).map(tx).join("|") };
    }
    const og = $(".og-svg", p);
    if (og) {
      const n = (q) => $$(q, og).length;
      return { kind: "Gantt", texts: $$("text", og).map((x) => { const c = x.cloneNode(true); c.querySelectorAll("title").forEach((y) => y.remove()); return tx(c); }),
        marks: [n(".og-bar"), n("rect.og-run"), n(".og-cut"), n(".og-on"), n(".og-nbr"), n(".og-rfill"), n(".og-sep"), n(".og-day:not(.is-own)"), n(".og-day.is-own"), n(".og-now")].join(","),
        colors: [...new Set($$(".og-bar", og).map((x) => x.getAttribute("fill")))].sort().join(","), foot: tx($(".og-foot", p)) };
    }
    const svg = $(".dp-chart svg", p);
    if (svg) {
      const texts = $$("text", svg).map((x) => { const c = x.cloneNode(true); c.querySelectorAll("title").forEach((y) => y.remove()); return tx(c); });   // 指を置いた札（title）は絵の字でない
      // 凡例の段は図の上か下か（.dp-legend が .dp-chart の後なら下）と字
      const lg = $(".dp-legend", p), below = !!lg && !!lg.previousElementSibling && lg.previousElementSibling.matches(".dp-chart");
      if (/^(100% )?積み上げ横?棒グラフ$|^(ドーナツグラフ|ツリーマップ|パレート図|ウォーターフォール図|ヒストグラム|箱ひげ図|バイオリン図|ヒートマップ|散布図|管理図|X̄-R 管理図|45度線管理図|サンキー図|スイムレーン図)$/.test(svg.getAttribute("aria-label") || "")) return { kind: "Plot" };
      if (svg.getAttribute("aria-label") === "バブルチャート") return { kind: "Bubble", texts, legend: lg ? `${below ? "下" : "上"}:${tx(lg)}` : "" };
      // 時の縦棒（trendChart）と横棒（barChart）は図の名前で見分ける（前は横の札が「9/20」の形かで見分け、横軸の日付の形を替えると外れた）
      // 基準線の線の区間の数（line は 1・path は M の数: 値の札の所で切る。G2c-3c-2）
      const segs = $$(".pv-ref", svg).map((x) => (x.tagName.toLowerCase() === "line" ? 1 : ((x.getAttribute("d") || "").match(/M/g) || []).length));
      const cuts = segs.length ? { refs: segs.join(",") } : {};
      if (/^(長期推移|設備の実力)/.test(svg.getAttribute("aria-label") || "")) return { kind: "Long", texts, ...cuts, lines: $$(".lt-avg", svg).length, sep: !!$(".lt-sep", svg),
        ...(lg ? { legend: `${below ? "下" : "上"}:${tx(lg)}` } : {}) };
      if (/^(時系列のグラフ|折れ線グラフ|面グラフ|積み上げ面グラフ|組み合わせのグラフ)$/.test(svg.getAttribute("aria-label") || "")) return { kind: "Trend", texts, ...cuts, ...(lg ? { legend: `${below ? "下" : "上"}:${tx(lg)}` } : {}) };
      return { kind: "Bars", texts, ...cuts, ...(lg ? { legend: `${below ? "下" : "上"}:${tx(lg)}` } : {}) };
    }
    return { kind: "?" };
  };
  // 升の置き場（style の grid-column「x+1 / span w」・grid-row「y+1 / span h」）→「x,y,w,h」
  const at = (p) => {
    const span = (v) => { const m = /(\d+)\s*\/\s*span\s*(\d+)/.exec(v); return m ? [+m[1] - 1, +m[2]] : [0, 1]; };
    const [x, w] = span(p.style.gridColumn), [y, h] = span(p.style.gridRow);
    return `${x},${y},${w},${h}`;
  };
  const order = (p) => at(p).split(",").map(Number);
  // 題の横の札（畳んで隠した内訳は除く）・横の範囲の札（段 G2c-4f）
  const seen = (b) => [...b.childNodes].filter((n) => n.nodeType === 3 || shown(n)).map((n) => (n.nodeType === 3 ? n.textContent : seen(n))).join("");
  const once = (on, xs) => (on ? [...new Set(xs)] : xs);      // 同じ鍵の点が 2 つある図（X̄ と R）は、GPUI の側と同じく 1 つに数える
  const panels = $$("#dashGrid .db-p").sort((a, b) => { const [ax, ay] = order(a), [bx, by] = order(b); return ay - by || ax - bx; }).map((p) => {
    const sub = $(".db-psub", p), foot = $(".db-pf", p);
    const b = body(p);
    return { title: tx($(".db-ph h3", p)), badge: tx($(".db-ph .db-sbadge", p)), own: $$(".db-ph :is(.og-badge, .og-nbadge)", p).filter(shown).map(seen), sub: shown(sub) ? tx($(".ow-meta", sub) || sub) : "",
      flat: $$(".db-ph .db-flat button", p).map((x) => `${tx(x)}${x.classList.contains("on") ? "*" : ""}`).join("|"),
      win: [...(sub ? sub.querySelectorAll(".ow-chips :is(.ow-cl, .ow-sep, button)") : [])].map((x) => (x.className === "ow-sep" ? "|" : x.tagName === "BUTTON" ? owBtn(x) : tx(x))), warn: tx($(".db-ph .db-warnb", p)), foot: shown(foot) ? tx(foot) : "",
      filt: tx($(".db-ph [data-db-filter]", p)), quick: $$(".db-pq .db-qchip", p).map(own), body: b, ink: inkOf(p, b.kind), drs: once(!!$('svg[aria-label="X̄-R 管理図"]', p), $$("[data-dr]", p).filter((x) => !x.closest(".pv-table tr[hidden]")).map((x) => x.dataset.dr)).sort(), tips: [...new Set($$("svg title", p).map((x) => x.textContent))].sort(),
      tools: $(".db-ph [data-db-more]", p) ? "⋯" : $(".db-ph [data-db-dup]", p) ? `edit${$(".db-ph [data-db-del].is-armed", p) ? "!" : ""}` : $(".db-ph [data-db-editing]", p) ? "組んでいます" : "組む", at: at(p) };
  });
  // 明細の窓（段 G2b）
  const dd = $("#dashDrill");
  const drill = dd && $(".dd2-box", dd) ? (() => {
    const msgOf = (box) => { const m = $(".dd-msg", box); return m ? (m.classList.contains("is-err") ? `err:${tx(m)}` : m.classList.contains("is-no") ? `no:${tx(m)}` : "wait") : null; };
    const te = $(".dd2-tree", dd);
    const tree = msgOf(te) ?? ($(".dd2-empty", te) ? `${tx($(".dd2-empty b", te))}|${tx($(".dd2-empty span", te))}` : (() => {
      const tf = $(".dd2-tf", te), sp = $("span", tf);
      return { head: $$(".dd2-th > span", te).map(tx).filter((t) => t !== "").join("|"),
        nodes: $$(".dd2-node", te).map((n) => `${+n.getAttribute("aria-level") - 1}:${tx($(".dd2-car", n))}${tx($(".dd2-kt", n))}|${tx($(".dd2-nv", n))}|${$$(".dd2-nn", n).map(tx).join("|")}${n.classList.contains("is-sel") ? "*" : ""}${n.classList.contains("is-other") ? "~" : ""}`),
        foot: `${tx(tf).slice(0, tx(tf).length - tx(sp).length)}|${tx(sp)}` };
    })());
    const ri = $(".dd2-rows .dd-in", dd);
    const rows = $(".dd-msg.is-no", ri) ? `no:${tx($(".dd-ttl h2", ri))}|${tx($(".dd-msg", ri))}` : msgOf(ri) ?? (() => {
      const sum = $(".dd-sum", ri), ss = $("span", sum), big = $(".dd-big", ri), ok = $(".dd-ok", ri);
      return { title: tx($(".dd-ttl h2", ri)), big: tx(big), check: ok ? `${tx(ok)}${ok.classList.contains("is-bad") ? "!" : ""}` : "", unsel: !!$("[data-dd-unsel]", ri), notes: $$(".dd-note", ri).map(tx),
        conds: $$(".dd-c", ri).map((c) => `${tx($("i", c))}|${tx(c).slice(tx($("i", c)).length)}|${c.classList.contains("is-cell") ? "cell" : c.classList.contains("is-path") ? "path" : ""}`),
        cols: $$(".dd-t thead th", ri).slice(1).map((th) => `${th.classList.contains("is-used") ? "•" : ""}${tx(th)}`),
        rows: $$(".dd-t tbody tr:not(.dd-pad)", ri).slice(0, 20).map((tr) => $$("td", tr).slice(1).map(tx).join("|")),
        sum: `${tx(sum).slice(0, tx(sum).length - tx(ss).length)}|${tx(ss)}`, list: !$("[data-dd-list]", ri).disabled };
    })();
    const fs = $$(".dd2-f", dd), agg = $("[data-dd-agg]", dd), sug = $(".dd2-sug", dd);
    return { src: tx($(".dd-srcname", dd)), crumbs: $$(".dd2-cr", dd).map((c) => `${tx($("small", c))}|${tx($("b", c))}|${tx($("i", c))}${c.classList.contains("is-on") ? "*" : ""}`),
      fields: fs.map((f) => `${tx($("b", f))}|${tx($(".dd2-k", f))}${f.classList.contains("is-on") ? "*" : ""}`), fcount: tx($(".dd2-fh small", dd)), hidden: tx($(".dd2-fn", dd)),
      chips: $$('.dd2-slot[data-role="rows"] .pv-chip', dd).map((c) => `${tx($(".dd2-lv", c))}${tx($("b", c))}${$("select", c) ? `|${$("select", c).selectedOptions[0].textContent}` : ""}`),
      sug: sug ? `${tx($("small", sug))}:${$$(".dd2-sb", sug).map(tx).join(",")}` : "",
      agg: agg.selectedOptions[0].textContent, aggOff: $$("option:disabled", agg).map((o) => o.value), vcol: $("[data-dd-vcol]", dd)?.value || "", all: !!$("[data-dd-openall]", dd), tree, rows };
  })() : null;
  // 値の計算の段と、割る数・基準の数の面（段 G2c-2b-2。calcOf・cpopOf と同じ形）
  const webCalc = (bd) => {
    if (!bd) return null;
    const on = (x) => (x ? tx(x) : ""), ah = $("[data-pc-allhead]", bd);
    const item = (it) => {
      const bad = $(".pc-bad", it), u = $("[data-pc-unit]", it), per = $(".pc-per b", it);
      return [tx($(".pc-name", it)), $("[data-pc-in]", it).value, bad ? `!${tx(bad)}` : tx($(".pc-out", it)), on($(".pc-q.on", it)),
        on($(".pc-dec:not(.pc-head) button.on", it)), per ? tx(per) : "", u.value, u.placeholder, on($(".pc-head button.on", it))].join("|");
    };
    return { items: $$(".pc-item", bd).map(item), all: ah ? ah.checked : null, note: !!$(".cp-bnote", bd) };
  };
  const webCpop = (pp) => {
    if (!pp || !$(".cp-head", pp)) return null;
    const head = tx($(".cp-head b", pp));
    if ($(".cp-form", pp)) {
      const msg = $("[data-cp-omsg]", pp), v = (k) => $(`[data-cp-${k}]`, pp).value;
      return { head, form: { name: v("oname"), expr: v("oexpr"), unit: v("ounit"), each: $("[data-cp-oeach]", pp).checked,
        msg: `${msg.classList.contains("is-bad") ? "!" : ""}${tx(msg)}`, save: tx($("[data-cp-osave]", pp)) } };
    }
    const none = $('.cp-ft [data-cp-pick=""]', pp);
    const item = (b) => {
      const mark = `${b.classList.contains("on") ? "*" : ""}${b.classList.contains("is-have") ? "~" : b.disabled ? "-" : ""}`;
      return `${mark}${$("b", b).firstChild.textContent.trim()}|${tx($("small", b))}|${$$("em", b).map(tx).join("|")}|${$("[data-cp-edit]", b) ? "✎" : ""}`;
    };
    return { head, ex: tx($$(".cp-hd span", pp)[1]), items: $$(".cp-it", pp).map(item), note: tx($(".cp-note", pp)), none: none ? (none.disabled ? "-" : "on") : "" };
  };
  const gd = $("#dashGrid");
  const flow = gd && gd.classList.contains("is-scroll") ? { band: tx($(".db-addband", gd)), bar: tx($("#dashScreen .db-flowbar")) } : null;
  // 組む所（段 G2c-2。composeOf と同じ形）
  const de = $("#dbEditor");
  const compose = de && $(".de-head", de) && de.offsetWidth ? (() => {
    const sel = (x) => (x && x.selectedOptions[0] ? tx(x.selectedOptions[0]) : "");
    // 合わせたデータの「全体」の札: カラム・文・期間は隠れている（前の札の字が残っている）
    const whole = de.classList.contains("is-whole");
    const fl = $("#deFields", de);
    const fields = whole || $("[data-de-fwait]", fl) ? "wait" : [...fl.children].flatMap((c) => (c.matches(".fx-head.is-raw") ? ["§raw"]
      : c.matches(".fx-head") ? [`§fx${$(".fx-n", c) ? `${tx($(".fx-n", c))}|${tx($(".fx-fold", c))}|${tx($("small", c))}|` : ""}${tx($(".fx-add", c))}`]
      : c.matches(".de-ophint") ? [`hint:${tx(c)}`]
      // 稼働の形の札（色・キー・品種）: 計算列の印「式 ✎」は名前の中
      : $("[data-de-opick], [data-de-okeyp]", c) || ($(".sx-calc", c) && !$(".pv-r", c)) ? [`${c.querySelector("b").firstChild.textContent}${$("[data-de-calcopen]", c) ? "✎" : ""}|${tx($(":scope > span > small, :scope > small", c))}|${$$(".pv-r", c).map((b) => `${tx(b)}${b.classList.contains("on") ? "*" : ""}`).join("")}`]
      : c.matches(".pv-f") ? [`${c.classList.contains("is-off") ? "-" : ""}${tx($(":scope > span > b", c))}${tx($(":scope > span > [data-de-calcopen]", c))}|${tx($(".fx-l", c) || $(":scope > span > small, :scope > small", c))}|${$$(".pv-r", c).map((b) => `${tx(b)}${b.classList.contains("on") ? "*" : ""}`).join("")}`]
      : c.matches(".pv-none") ? [`none:${tx(c)}`] : []));
    const data = !!$('.de-pane[data-pane="data"]', de)?.offsetParent;
    const se = $("#deSent .pv-sent", de), chip = (c, k) => `${tx($("b", c))}|${sel($(`select[data-de-${k}]`, c))}`;
    const sw = se && $("[data-de-swap]", se), sb = se && $("[data-de-sub]", de);
    const sent = data && se && !whole ? { kpi: tx($(":scope > .pv-w", se)) === "全体の", rows: $$('.pv-slot[data-role="rows"] .pv-chip', se).map((c) => chip(c, "part")),
      cols: $$('.pv-slot[data-role="cols"] .pv-chip', se).map((c) => chip(c, "part")),
      vals: $$('.pv-slot[data-role="vals"] .pv-chip', se).map((c) => [tx($("b", c)), sel($("select[data-de-agg]", c)), sel($("select[data-de-show]", c)),
        $$(".de-par", c).map((l) => `${tx(l)}${$("input", l).value}`).join(",")].join("|")),
      swap: sw ? (sw.disabled ? "off" : "on") : "", addbase: !!$("[data-de-addbase]", se), sub: sb ? `${tx(sb.closest("label"))}${sb.checked ? "*" : ""}` : "" } : null;
    const pk = $("[data-de-pkind]", de), pn = $("[data-de-pn]", de), pf = $("[data-de-pfrom]", de);
    const period = data && pk && !whole ? { kind: sel(pk), n: pn ? `${pn.value}${pn.nextSibling && pn.nextSibling.nodeType === 3 ? pn.nextSibling.textContent : ""}` : "",
      range: pf ? `${pf.value}〜${$("[data-de-pto]", de).value}` : "", col: sel($("[data-de-pcol]", de)) } : null;
    const so = $("#deSort [data-de-sort]", de), sl = $("#deSlice [data-de-slice], #deBoard [data-de-slice]", de), ti = $("#deTitle", de);
    // 組む所とカラムの欄の幅（段 G2c-2b-3。applySize が書く style.width と --de-fw）
    const size = `${parseFloat(de.style.width) || 0},${parseFloat(de.style.getPropertyValue("--de-fw")) || 0}`;
    return { size, title: ti.value, placeholder: ti.placeholder, tabs: $$("#dePtabs .de-ptab", de).map((b) => `${tx(b)}${b.classList.contains("on") ? "*" : ""}${$(".de-pdot", b) ? "•" : ""}`), fields,
      steps: data ? $$(".de-step", de).filter((x) => x.offsetParent).map(tx) : [],
      lnk: (() => {
        const segs = (x) => $$(".de-seg", x).map((l) => `${tx(l)}${$("input", l).checked ? "*" : ""}`).join(",");
        const segsOf = (n) => { const i = $(`input[name="de-${n}"]`, de); return i ? segs(i.closest(".de-segs")) : ""; };
        const dis = (b) => `${b.disabled ? "-" : ""}${tx(b)}`, dd = $("#deData", de), st = $("[data-de-stitle]", dd), of = (x, a) => $(`[data-lc-out="${a}"]`, x);
        const stRow = st && st.closest(".de-row"), side = st && $(".de-tab.on.is-side", de);
        const tabs = $$(".de-tab", de).map((t) => (t.matches(".is-add") ? tx(t) : `${tx($(".de-tabn", t)) || [...t.childNodes].filter((n) => n.nodeType === 3).map((n) => n.data).join("").trim()}|${tx($("small", t))}${t.classList.contains("on") ? "*" : ""}`));
        const foot = $$("#deGacts button", de).map(dis).join(",");
        if (!data) return { tabs, foot };
        const link = $$(".de-lnkcard", dd).map((c) => { const [r, b] = $$(".de-lnkrow", c); return [tx($(".de-lcnm", c)), segs(r), ...$$(".de-lnkkv b", c).map(tx), segs(b), tx($(".de-lnkwhere", c))].join("|"); });
        const calc = $$(".de-lccard", dd).map((c) => `${tx($(".de-lcno", c))}${tx($(".de-lcnm", c))}|${tx($(".de-lcmeta", c))}|${$(".de-lct > span", c).textContent}|${segs(c)}`);
        const bands = $$("[data-lc-band]", dd).map((b, i) => {
          const two = $$("[data-lc-side]", b), t = $("[data-lc-text]", b), u = $("[data-lc-unit]", b), p = $(`input[name="de-lcpct-${i}"]:checked`, b), n = (k) => tx(of(b, `v${k}-${i}`));
          return `${b.classList.contains("is-bad") ? "!" : ""}${t ? `［${t.value}］(${n(0)})` : `${sel(two[0])}(${n(0)})`}〔${$("[data-lc-kind]", b).value}〕${t ? "" : `${sel(two[1])}(${n(1)})`}`
            + `＝${$("[data-lc-name]", b).value}(${of(b, `ans-${i}`).textContent})|${tx(of(b, `why-${i}`))}|${p ? tx(p.closest("label")) : ""}|${u ? u.value : ""}|${$("[data-lc-dec]", b).value}`;
        });
        const ax = $(".de-lcaxis", dd);
        return { tabs, foot, modes: segsOf("linkmode"), side: side ? `${segs(stRow)}|${st.value}|${st.placeholder}|${segs(stRow.nextElementSibling)}|${tx($("small.de-hint", stRow.nextElementSibling))}` : "",
          cards: [...link, ...calc], extra: $$("[data-de-extra]", dd).map((x) => `${tx(x.closest("label"))}${x.checked ? "*" : ""}${x.disabled ? "-" : ""}`).join(","), axis: ax ? ax.textContent : "",
          graph: $('[name="de-lconly"]', dd) ? `${segsOf("lconly")}|${tx(of(dd, "graph"))}` : "", bands, full: !!$("[data-lc-add]:disabled", dd) };
      })(), source: data && !whole ? sel($("[data-de-src]", de)) : "", basis: data && !whole ? sel($("[data-de-basis]", de)) : "",
      // 合わせた表の組む所（版 3.196.0。boardOf と同じ形）
      board: (() => {
        const br = $("[data-de-brows]", de), lk = $("input[data-de-look]", de), pick = (k) => { const x = $(`#dbEditor [data-de-${k}]`); return x ? sel(x) : ""; };
        if (data && whole && br) return { rows: sel(br), by: pick("border"), group: pick("bgroup"), tree: pick("btree"), list: $$("#deBoard .de-rgrp, #deBoard .de-rowi", de).map((x) => (x.matches(".de-rgrp")
          ? `▸${tx($(".de-rgh b", x))}|${tx($(".de-rgh small", x))}${x.matches(".is-none") ? "|なし" : ""}`
          : `${x.dataset.deRow}|${x.matches(".is-hidden") ? "隠す" : ""}|${$("[data-de-rup]", x).disabled ? "" : "↑"}${$("[data-de-rdown]", x).disabled ? "" : "↓"}`)) };
        if (!lk || !lk.closest(".de-pane").offsetParent) return null;
        const w = $("[data-de-lwarn]", de), t = $("[data-de-total]", de), g = $("[data-de-gtitle]", de);
        return { looks: $$("#deLook .de-looks .de-frame", de).map((l) => `${tx(l)}${l.classList.contains("on") ? "*" : ""}`).join(","),
          colors: $$("#deLook .de-sw", de).map((b) => `${tx(b)}${/#[0-9a-f]{6}/i.exec(b.getAttribute("style"))[0].toLowerCase()}${b.classList.contains("on") ? "*" : ""}`).join(","),
          limits: w ? `${w.value}|${$("[data-de-lalert]", de).value}|${pick("ldir")}` : "", total: t ? `計の列${t.checked ? "*" : ""}` : "", zero: $("[data-de-zero]", de).checked, title: g.value, placeholder: g.placeholder };
      })(),
      sent, period, conds: data ? $$("#deCond .df-chip", de).map((c) => { const b = tx($("b", c)); return `${b}|${tx($(".df-chipb", c)).slice(b.length)}`; }) : [],
      sort: data && so ? `${sel(so)}|${$("#deSort [data-de-top]", de).value}` : "", slice: data && sl ? sl.checked : null, tag: tx($(".db-ftag")),
      ex: data && $(".cp-ex", de) ? { open: $(".cp-ex", de).dataset.open === "true",
        chips: $$(".cp-exb", de).map((b) => `${tx($("b", b))}|${tx($("small", b))}${b.classList.contains("on") ? "*" : ""}`) } : null,
      lt: (() => {
        const l = $(".lt-purpose", de);
        if (!data || !l) return null;
        const segs = (n) => $$(`input[data-de-${n}]`, l).map((i) => { const x = i.closest("label"); return `${tx(x)}${i.checked ? "*" : ""}`; }).join(",");
        return { cards: $$(".lt-pb", l).map((b) => `${tx($("b", b))}|${tx($("span", b))}${b.classList.contains("on") ? "*" : ""}`), hint: tx($(".lt-khint", l)), span: segs("ltspan"), fy: sel($("[data-de-ltfy]", l)), avg: segs("ltavg") };
      })(),
      fx: (() => {
        const bx = $("#deCalcBox", de);
        if (!bx || bx.hidden) return null;
        const go = $("[data-de-calcok]", bx), fbx = $(".de-fbwrap", bx), se = $(".fb-sentence", bx);
        const say = (x) => [...x.childNodes].map((c) => (c.nodeType === 3 ? c.textContent : c.matches("select") ? `〔${sel(c)}〕` : c.matches("input") ? `［${c.value}］` : c.children.length ? say(c) : tx(c))).join("");
        return { title: tx($(".de-calchead b", bx)), name: $("#deCalcName", bx).value, expr: $("#deCalcExpr", bx).value, msg: tx($("#deCalcMsg", bx)), why: tx($("#deCalcWhy", bx)),
          warn: $("#deCalcMsg", bx).classList.contains("is-warn"), go: `${tx(go)}${go.disabled ? "-" : ""}`, del: tx($("[data-de-calcdel]", bx)),
          parts: !fbx.open ? null : { kinds: $$(".fb-kinds button", bx).map((b) => `${tx(b)}${b.getAttribute("aria-checked") === "true" ? "*" : ""}`).join(","), say: say(se),
            formula: tx($(".fb-code", bx)), err: tx($(".fb-ng", bx)), ok: !$("[data-apply]", bx).disabled } };
      })(),
      ops: (() => {
        const bx = $(".de-ops", de);
        if (!data || !bx || !bx.offsetParent) return null;
        // 打つ欄はその値・選びとチェックは入っていれば * ・読めない線のわけも字のまま
        const say = (x) => (x.matches("select") ? `〔${sel(x)}〕` : x.matches("input") ? (/^(radio|checkbox)$/.test(x.type) ? (x.checked ? "*" : "") : `［${x.value}］`) : [...x.childNodes].map((c) => (c.nodeType === 3 ? c.textContent : say(c))).join("").trim());
        return $$(".de-ops", de).flatMap((b) => [...b.children]).map((r) => (r.matches(".de-row") ? `${tx($(".de-l", r))}|${[...r.childNodes].filter((c) => c !== $(".de-l", r)).map((c) => (c.nodeType === 3 ? c.textContent.trim() : say(c))).join("")}` : tx(r)));
      })(),
      calc: data && !whole ? webCalc($("#deSent .pc-band", de)) : null, cpop: data ? webCpop($("#dePerPop")) : null,
      vis: (() => {
        const vf = $(".de-vfit, .de-form", de), grid = $(".de-vis", de);
        if (!data || !vf || !vf.offsetParent) return null;
        const name = (b) => tx($("span", b));
        return { cur: tx($(".pv-cbtn.on span", vf)), more: tx($("[data-de-formmore]", vf)), hint: tx($("small.de-hint", vf)), fit: $$(".pv-cbtn:not(.on)", vf).map(name),
          grid: grid && grid.dataset.open === "true" ? $$(".de-vrow", grid).map((r) => `${tx($(".de-vg", r))}|${$$(".pv-cbtn", r).map((b) => `${name(b)}${b.classList.contains("on") ? "*" : ""}`).join(",")}`) : [] };
      })(),
      // ① の設備の欄（段 G2c-4a。equipOf と同じ形）
      equip: (() => {
        const eb = data && $("[data-de-eqopen]", de);
        if (!eb) return null;
        const box = $(".de-eqbox", de), on = (l) => `${tx(l).trim()}${l.classList.contains("on") ? "*" : ""}`;
        const eo = $("input[data-de-eord]", de), eoRow = eo && eo.closest(".de-row"), ol = $(".de-eord", de);
        const hand = !!$("label.on > input[data-de-eord][value=hand]", de);
        const putHint = $(".de-eqput > small.de-hint", de), chips = $$(".de-splits .de-frame", de);
        const ckn = box && $(".df-ck .df-n", box), more = box && $(":scope > small.df-n", box);
        const egname = $("[data-de-egname]", de), egset = $("select[data-de-egset]", de), egrest = $("select[data-de-egrest]", de);
        const addRow = $("[data-de-egadd]", de)?.closest(".de-row");
        return {
          pick: `${eb.firstChild.textContent}|${eb.classList.contains("is-on") ? "on" : ""}|${tx($("i", eb))}${$("[data-de-eqall]", de) ? "|すべてに戻す" : ""}`,
          box: !box ? null : $(".df-grid", box) ? { all: `${$("[data-ck-deq-all]", box).checked ? "*" : ""}${ckn ? `|${tx(ckn)}` : ""}`,
            items: $$(".df-it", box).map((l) => `${tx($("span", l))}|${tx($("small", l))}${$("input", l).checked ? "*" : ""}`), more: more ? tx(more) : "" } : "wait",
          order: eoRow ? `${tx($("label.on", eoRow))}|${tx($(":scope > small.de-hint", eoRow))}` : "",
          keys: hand ? (ol ? $$("li b", ol).map(tx) : "wait") : null,
          split: $("[data-de-egmode]", de) ? { mode: sel($("[data-de-egmode]", de)), sum: egname ? egname.value : null, rest: egrest ? sel(egrest) : null } : !putHint && !chips.length ? null : !chips.length ? { placed: tx(putHint) } : {
            chips: chips.map(on).join(","), why: tx($(".de-splitwhy", de)),
            src: $("input[data-de-egsrc]", de) ? tx($("label.on:has(> input[data-de-egsrc])", de)) : null,
            sum: egname ? `${egname.value}|${tx(egname.closest(".de-row").querySelector("small.de-hint"))}` : null,
            groups: $$(".de-eg", de).length || addRow ? $$(".de-eg", de).map((g) => `${$("[data-de-eggname]", g).value}|${$$("[data-de-egm]", g).map((b) => `${b.dataset.deEgm}${b.getAttribute("aria-pressed") === "true" ? "*" : ""}${b.title ? "!" : ""}`).join(",")}`) : null,
            counting: /数えています/.test(tx(addRow && $("small.de-hint", addRow))),
            master: egset ? `${sel(egset)}|${$$(".de-egprev > span", de).map((s) => `${tx($("b", s))}:${tx(s).slice(tx($("b", s)).length)}`).join("/")}` : null,
            rest: egrest ? sel(egrest) : null } };
      })(),
      // ④ 置き方（段 G2c-3b 後半。webCompose の klay と同じ形）
      klay: (() => {
        const rows = $$("#deKLay .de-kthumbs", de);
        if (!data || rows.length < 2) return null;
        const chip = (b) => `${tx($("small", b))}${b.classList.contains("on") ? "*" : ""}${b.disabled ? "-" : ""}`, nt = $("#deKNote", de);
        return { pair: $$(".de-kth", rows[0]).map(chip).join(","), meta: $$(".de-kth", rows[1]).map(chip).join(","), hint: tx($("#deKLay .de-kcap .de-hint", de)),
          note: nt && !nt.hidden ? tx(nt).replace(/数が \d+px/, "数が Npx") : "" };
      })(),
      // デザインのタブ（段 G2c-3a。designOf と同じ形）
      design: (() => {
        const dp = $('.de-pane[data-pane="design"]', de);
        if (!dp || !dp.offsetParent || $("[data-de-look]", dp)) return null;   // まとまりの見せ方の節は board で読む
        const on = (x, n) => `${n}${x.classList.contains("on") ? "*" : ""}`;
        const sw = (b) => $$("span i", b).map((i) => /#[0-9a-f]{6}/i.exec(i.getAttribute("style") || "")[0].toLowerCase()).join("");
        const tg = $("[data-de-target]", dp), pcs = $$(".de-pc input[type=color]", dp), add = $("[data-de-paladd]", dp);
        return { themes: $$(".de-theme", dp).map((b) => on(b, tx(b))), frames: $$("#deLook .de-frames .de-frame", dp).map((l) => on(l, tx(l))),
          kpi: $("#deLook .de-segs", dp) ? { segs: $$("#deLook .de-seg", dp).map((l) => on(l, tx(l))).join(","), target: tg ? `${tg.value}|${tx($("#deLook .de-hint.is-warn:not([hidden])", dp))}` : null } : null,
          styles: $$(".de-sty", dp).map((b) => on(b, tx($("span", b)))),
          pals: $$(".de-palg", dp).map((g) => `${tx($(":scope > small", g))}|${$$(".de-pal", g).map((b) => `${on(b, tx(b))}:${sw(b)}`).join(",")}`),
          own: $(".de-pcrow", dp) ? `${pcs.map((i) => i.value).join(",")}|${add && add.disabled ? "-" : ""}` : null };
      })(),
      // 書式のタブ（段 G2c-3b。fmtOf と同じ形）
      fmt: (() => {
        const fp = $('.de-pane[data-pane="fmt"]', de);
        if (!fp || !fp.offsetParent) return null;
        const on = (l) => `${tx(l)}${l.classList.contains("on") ? "*" : ""}`, group = (k) => $$(`label:has(> input[name="de-${k}"])`, fp);
        const join = (k) => (group(k).length ? group(k).map(on).join(",") : null);
        const val = (k) => { const x = $(`[data-de-${k}]`, fp); return x ? x.value : null; };
        const std = !!$('label.on:has(> input[name="de-fncat"][value=""])', fp), ut = $("[data-de-futext]", fp), sep = $("[data-de-nsep]", fp);
        const th = $$("#deNumSample th", fp), td = $$("#deNumSample td", fp);
        return { sample: th.map((h, i) => `${tx(h)}|${tx(td[i])}|${ncol(td[i])}`), warn: tx($(".de-nwarn", fp)),
          unit: ut ? `${ut.value}|${$("[data-de-futextx]", fp) ? "自動に戻す" : tx($(".de-unit .de-hint", fp))}` : null, cats: join("fncat"),
          units: std ? sel($("[data-de-funit]", fp)) : null, digits: std ? sel($("[data-de-fdigits]", fp)) : null,
          div: !std && $("[data-de-funit]", fp) ? sel($("[data-de-funit]", fp)) : null, dec: $("[data-de-fndec]", fp) ? sel($("[data-de-fndec]", fp)) : null,
          sep: sep ? sep.checked : null, negs: join("fnneg") || "", pre: val("npre"), suf: val("nsuf"), code: val("ncode"),
          align: group("falign").length ? { al: join("falign"), va: join("fvalign"), nz: join("fnsize"), bold: $("[data-de-fbold]", fp).checked,
            ncolor: $("[data-de-fncolorx]", fp) ? $("[data-de-fncolor]", fp).value.toLowerCase() : "" } : null,
          // グラフの節（段 G2c-3c。chartOf と同じ形）: 数値・横軸の札と日付の形・縦軸「最小|最大|補助線」・凡例と字・基準線「値|名前|色の番号」と
          // 足せるか・系列「名前|色|決めた印|形|目盛り|数値|線|いまの印」か数える前の知らせ
          chart: $("[data-de-flabels]", fp) ? (() => {
            const sg = (s, k) => { const g = $$(`label:has(> input[data-de-${k}])`, s); return g.length ? g.map(on).join(",") : ""; };
            const sers = $$(".de-sers > .de-ser", fp);
            // 軸の行の名前（数値の行の後の 2 行: 項目の軸・値の軸。横棒は「縦軸,横軸」）
            const axes = $$(":scope > .de-row > .de-l", $("[data-de-flabels]", fp).closest(".de-sec")).slice(1).map(tx).join(",");
            return { labels: join("flabels"), axes, xdate: sel($("[data-de-fxdate]", fp)), xrot: join("fxrot") || "",
              y: `${val("fymin")}|${val("fymax")}|${$("[data-de-fgrid]", fp).checked}`, legend: join("flegend"), size: join("fsize"),
              refs: $$(".de-ref", fp).map((r) => `${$("[data-de-refv]", r).value}|${$("[data-de-refl]", r).value}|${$$(".de-sw", r).findIndex((b) => b.classList.contains("on"))}`),
              add: $("[data-de-refadd]", fp).disabled ? "-" : "",
              series: sers.length ? sers.map((s) => [tx($(".de-scol > span:not(.de-snow)", s)), $("input[type=color]", s).value.toLowerCase(), s.classList.contains("is-set") ? "set" : "",
                sg(s, "skind"), sg(s, "saxis"), sg(s, "slab"), sg(s, "sdash"), tx($(".de-snow", s))].join("|"))
                : [tx($("[data-de-flabels]", fp).closest(".de-fmt").lastElementChild.querySelector(".de-hint"))] };
          })() : null };
      })() };
  })() : null;
  return { focus: "", tip: window.vmTip || "", head, bar, ed, flow, none, slicer, pop, menu, drill, panels, compose };
}

/** 図の中の、説明に字 w のある物の上の点（窓の座標）。真ん中（線は端から 2 入った所）に別の物が重なっていれば、箱の中を探す。無ければ null */
function tipSpot(svg, w) {
  const t = [...svg.querySelectorAll("title")].find((x) => x.textContent.includes(w)), e = t && t.parentElement;
  if (!e) return null;
  const r = e.getBoundingClientRect(), on = (p) => { const h = document.elementFromPoint(...p); return h && (h === e || e.contains(h)); };
  const line = /^(path|line)$/i.test(e.tagName) && e.getPointAtLength(2), m = e.getScreenCTM();
  const ps = [line ? [line.x * m.a + m.e, line.y * m.d + m.f] : [r.x + r.width / 2, r.y + r.height / 2]];
  for (let i = 1; i < 20; i++) for (let j = 1; j < 20; j++) ps.push([r.x + r.width * i / 20, r.y + r.height * j / 20]);
  return ps.find(on) || null;
}

/** 字の形を正規化（空白・時刻）。Web の「…」で切った字は、GPUI の字の頭と合えば同じに */
// 写した字（表の値のコピー。版 3.187.0）: 行ごとに、区切りのタブを見える字にして比べる（写していなければ付けない）
const clipOf = (t) => (t ? { clip: t.split("\r\n").map((l) => l.replaceAll("\t", "⇥")) } : {});
const deep = (v) => (Array.isArray(v) ? v.map(deep) : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, deep(x)])) : typeof v === "string" ? norm(v) : v);
const same = (web, gp) => (typeof web === "string" && typeof gp === "string" && web.endsWith("…") ? gp.startsWith(web.slice(0, -1)) : JSON.stringify(web) === JSON.stringify(gp));

/** 2 つの字の形を葉まで比べ、合わない所を返す */
function diff(a, b, at = "", out = []) {
  if (a && b && typeof a === "object" && typeof b === "object") {
    const keys = Array.isArray(a) || Array.isArray(b) ? [...Array(Math.max(a.length || 0, b.length || 0)).keys()] : [...new Set([...Object.keys(a), ...Object.keys(b)])];
    if (Array.isArray(a) !== Array.isArray(b)) out.push({ at, web: a, gpui: b });
    else for (const k of keys) diff(a[k], b[k], `${at}${Array.isArray(a) ? `[${k}]` : `.${k}`}`, out);
  } else if (!same(a, b)) out.push({ at, web: a, gpui: b });
  return out;
}

/** 下絵の図（版 3.219.0）で、新しい画面だけがすること: 名前の入らない四角を「その他」へ寄せる（ツリーマップ）・凡例に入らない名前の探し方を言う。
    寄せた分は、件数と値の計が画面の四角と合うときだけ、同じとみなす */
const HINT = ["升の数は、指すと出ます", "書けない列の名は、升を指すと出ます", "ひげ＝箱の幅の 1.5 倍の内側の端", "色の名前は、棒を指すと出ます", "入らない数は、棒を指すと出ます", "線は累積の割合", "書けない数は、点を指すと出ます", "入らない数は、四角を指すと出ます", "数は指すと出ます", "書けない中央値は、指すと出ます", "書けない数は、棒を指すと出ます", "入らない数は、升を指すと出ます", "書けない名前は、点を指すと出ます", "名前は指すと出ます"], cutFoot = (t, x) => t.split("・").filter((y) => y !== x).join("・");
const SMALL = "小さい分は「その他」に";
function plotEased(w, b) {
  if (!w.foot.startsWith("面積＝")) return;
  const read = (t) => { const m = /^(.*): ([\d,.]+)（/.exec(t), k = m && /^その他（([\d,]+) 件）$/.exec(m[1]), num = (x) => +x.replaceAll(",", ""); return m ? { t, v: num(m[2]), rest: !!k, n: k ? num(k[1]) : 1 } : null; };
  const [a, c] = [w.tips.map(read), b.tips.map(read)], of = (xs) => xs.filter((x) => x.rest).reduce((s, x) => ({ n: s.n + x.n, v: s.v + x.v }), { n: 0, v: 0 });
  if ([...a, ...c].some((x) => !x)) return;
  const gone = a.filter((x) => !x.rest && !b.tips.includes(x.t)), same = gone.reduce((s, x) => ({ n: s.n + 1, v: s.v + x.v }), of(a)), got = of(c);
  const keys = w.drs.filter((x) => !b.drs.includes(x));
  if (!gone.length || same.n !== got.n || Math.abs(same.v - got.v) > 1e-6 || keys.length !== gone.length) return;
  const biggest = Math.max(...gone.map((x) => x.v));
  if (c.some((x) => !x.rest && x.v < biggest)) return;      // 寄せるのは小さい方からだけ
  b.tips = [...b.tips.filter((_, k) => !c[k].rest), ...gone.map((x) => x.t), ...a.filter((x) => x.rest).map((x) => x.t)].sort();
  b.drs = [...b.drs, ...keys].sort();
  if (!w.foot.includes(SMALL)) b.foot = cutFoot(b.foot, SMALL);
}

/** 拡大した図は、図の幅（字の幅が画面と GPUI で 1% ほど違う）の 1px がそのまま範囲の数分になり、棒の置き場・端で切れる棒の数・帯の左の端が
    数 px ずれる。拡大中の図だけ、数 px の内なら同じと見て、GPUI の側を画面の字にそろえてから比べる（範囲の時刻・色・字の中身は今までどおり比べる） */
function eased(web, gpui) {
  const g = structuredClone(gpui);
  (web.panels || []).forEach((w, i) => {
    const to = g.panels?.[i];
    if (typeof w.foot === "string" && typeof to?.foot === "string") {
      HINT.filter((x) => !w.foot.includes(x)).forEach((x) => { to.foot = cutFoot(to.foot, x); });
      to.foot = to.foot.replace("太線＝中央値（指すと数）", "太線＝中央値").replace("幅＝多さ", "幅＝その値のあたりの多さ").replace("◆平均", "◆＝平均").replace("○外れ値", "○＝外れ値").replace("（淡い帯）", "（淡い帯は平均±標準偏差）").replace(/新しい (\d+) 行/, "$1 行まで");      // 数の無い箱があることを、幅が足りないときの短い形で
      for (const x of ["細かすぎるので", "図ごとに", "新しい方の ", "・◆＝平均", "・○＝外れ値", "を描いています（広げると出ます）", "（広げると出ます）"]) if (w.foot.includes(x) && !to.foot.includes(x)) w.foot = w.foot.replace(x, "");
      // 幅が足りないとき、GPUI は終わりの物から「続きは…」に替える（今の画面は途中で切る）。書けた所までが同じなら、同じと見る
      const more = "・続きは広げると出ます";
      if (to.foot.endsWith(more) && w.foot.startsWith(to.foot.slice(0, -more.length))) to.foot = w.foot;
      // 差の平均は、図の横に差の表を置けたときは表の中に書く
      if (!to.foot.includes("差（縦−横）の平均")) w.foot = w.foot.replace(/・差（縦−横）の平均 [-\d.,]+/, "");
      if (w.foot.includes(SMALL) && !to.foot.includes(SMALL)) w.foot = cutFoot(w.foot, SMALL);      // 幅が足りないとき、GPUI は見れば分かるこの字を省く
    }
    if (w.body?.kind === "Plot" && g.panels?.[i]?.body?.kind === "Plot") plotEased(w, g.panels[i]);
    const a = w.body, b = g.panels?.[i]?.body, nums = (t) => String(t).split(/[ +,]/).map(Number);
    if (!a?.zoom || !b?.zoom) return;
    const near = (x, y, k) => { const p = nums(x), q = nums(y); return p.length === q.length && p.every((v, j) => Math.abs(v - q[j]) <= k); };
    if (near(a.over, b.over, 6)) b.over = a.over;
    if (near(a.marks, b.marks, 1)) b.marks = a.marks;
    // 棒は左から決まった本数だけ書くので、並びの端の 1〜2 本は入れ替わる
    const rest = [...b.at], lone = a.at.filter((x) => { const j = rest.findIndex((y) => near(x, y, 3)); if (j >= 0) rest.splice(j, 1); return j < 0; });
    if (lone.length <= 2) b.at = a.at;
    const more = [...b.labels], miss = a.labels.filter((x) => { const j = more.indexOf(x); if (j >= 0) more.splice(j, 1); return j < 0; });
    if (miss.length + more.length <= 1) b.labels = a.labels;
  });
  return g;
}

// GPUI の見せる値を書き出す
sweepStale();
const WORK = ownedWork("tpa-vmcheck-");
process.once("exit", () => removeWork(WORK));
// 大きさごとに別の vm_dump・別のサーバーで並べて流す（版 3.182.0。大きさどうしは互いに頼らない。前は 1 つずつで通しに 1 時間近くかかった）。
// 同じ大きさの筋書きは今までどおり順に流す
const EVERY = [...new Set([...SIZES, ...ACTS.sizes])];
let dump;
if (GIVEN) dump = JSON.parse(fs.readFileSync(GIVEN, "utf8"));
else {
  if (!fs.existsSync(EXE)) { console.log(`NG  vm_dump がありません（cd desktop && cargo build -p lotscope-ui --example vm_dump）: ${EXE}`); process.exit(1); }
  const parts = await Promise.all(SCENES.flatMap((flow) => EVERY.map(async (s) => {
    const tag = `${s}${flow ? "-flow" : ""}`, out = path.join(WORK, `vm-${tag}.json`), actsFile = path.join(WORK, `acts-${tag}.json`);
    // vm_dump は筋書きを表の sizes の大きさで流すので、その大きさだけの表（--only なら絞った筋書き）を渡す
    fs.writeFileSync(actsFile, JSON.stringify({ ...ACTS, sizes: ACTS.sizes.filter((x) => x === s), acts: inScene(s, flow) }));
    const { stdout, stderr } = await promisify(execFile)(EXE, [out, "--sizes", flow ? "-" : s, "--acts", actsFile], { maxBuffer: 1 << 28, env: { ...process.env, TPA_UI_FLOW: flow ? "1" : "" } });
    process.stdout.write(stdout);
    process.stderr.write(stderr);
    return JSON.parse(fs.readFileSync(out, "utf8"));
  })));
  // 大きさごとの物を、場面をまたいで 1 つに
  const join = (k) => parts.reduce((o, d) => { for (const [s, v] of Object.entries(d[k] || {})) o[s] = { ...o[s], ...v }; return o; }, {});
  dump = { ...parts[0], sizes: join("sizes"), acts: join("acts"), layout: join("layout") };
}
const gpui = Object.fromEntries(SIZES.map((s) => [s, deep(textOf(dump.sizes[s]))]));
const gpuiActs = Object.fromEntries(ACTS.sizes.map((s) => [s, Object.fromEntries(actsOf(s).map((a) => [a.name, dump.acts?.[s]?.[a.name] ? deep({ ...textOf(dump.acts[s][a.name]), ...clipOf(dump.acts[s][a.name].clip) }) : null]))]));

if (!WEB_SHOTS) process.env.FONTCONFIG_FILE = fontConf(WORK);

// Web の DOM と比べる
// 開発用サーバーの場面は起こす時の環境変数で決まるので、起こすのは 1 つずつ
let starting = Promise.resolve();
const start = (flow) => (starting = starting.then(() => { process.env.TPA_UI_FLOW = flow ? "1" : ""; return launch(); }));
async function web(s, flow) {
 const h = await start(flow), acts = inScene(s, flow);
 // 画面の誤り（pageerror）は、字が合っていても落とす（版 3.186.0。前は記録に 1 行出るだけで、組む所の描き直しの誤りを何版も見逃した）
 const errs = [], watch = (page, at) => { page.on("pageerror", (e) => errs.push(`${at}: ${e.message}${(((e.stack || "").match(/[\w.-]+\.js[^)\s]*:\d+:\d+/) || [""])[0]).replace(/^(.)/, " @$1")}`)); return page; };
 try {
  if (!flow && SIZES.includes(s)) {
    const page = watch(await h.newPage("light", parseView(s), { screen: "dash" }), "起こした画面");
    await sleep(300);
    const web = deep(await page.evaluate(webText));
    const ds = diff(web, gpui[s]);
    check(`${s}: 見出し帯・道具の段・絞りの段・パネル ${web.panels.length} 枚の字が Web の画面と同じ`, ds.length === 0 && web.panels.length > 0, ds.slice(0, 12));
    await page.context().close();
  }
  if (ACTS.sizes.includes(s)) {
    for (const a of acts) {
      const page = watch(await h.newPage("light", parseView(s), { screen: "dash", ready: settled }), a.name);
      await watchPictures(page);
      if (!WEB_SHOTS && a === acts[0]) await fontsOk(page, s);
      let missing = "", asked = null, saved = null;
      // web: 今の画面の不具合で同じ手では意図の着地点へ行けない筋書きは、Web だけ別の手順で押す（筋書きの why）
      for (const st of a.web || a.steps) {
        // key:名前 はキーを 1 つ（Esc）。right:panel=<id> はパネルの題を右クリック。menu=<字> は右クリックのメニューの項目
        // pick:名前|値 は選ぶ欄の値を選ぶ（GPUI は欄を押して開き、選び opt:名前|値 を押す）
        if (st.startsWith("pick:")) {
          const at = st.indexOf("|"), name = st.slice(5, at), value = st.slice(at + 1);
          const el = page.locator(webSel(name) || `:is(.db-pop, .vf-pop) ${stepSel(name)}`).first();
          if (!(await el.count())) { missing = st; break; }
          await el.selectOption(name.startsWith("fb-col=") && !value ? "__val" : value);   // 値を打つ項（GPUI の値は空）
          await sleep(150);
          await emitted(page);
          await settled(page);
          continue;
        }
        // clip:fail は、クリップボードに画像を入れられない PC の形（この後のコピーは保存に替わる）
        if (st === "clip:fail") { await page.evaluate(() => { navigator.clipboard.write = async () => { throw new Error("使用中"); }; }); continue; }
        // key:名 は 1 つのキー（key:alt+right は Alt を押したまま。札を動かすキー〈段 G2c-2b-3〉。key:shift+right は境を大きく動かす）
        if (st.startsWith("key:")) {
          const KEY = { right: "ArrowRight", left: "ArrowLeft", up: "ArrowUp", down: "ArrowDown", alt: "Alt", shift: "Shift", ctrl: "Control" };
          await page.keyboard.press(st.slice(4).split("+").map((k) => KEY[k] || k.replace(/^./, (c) => c.toUpperCase())).join("+"));
          await sleep(150); await emitted(page); await settled(page);
          continue;
        }
        // dnd:元>先|所 は札を引いて別の所へ置く（段 G2c-2b-3。GPUI の場面の dnd: と同じ: 札とカラムの行は左から 12px〈名前の字〉・ほかは真ん中で下げ、
        // 先の 真ん中・left〈左の端から 4px。札なら左 1/4〉・right〈札の右 1/4〉・end〈右の端から 6px〉へ 5 回に分けて動かして放す。
        // 先が数〈dnd:de-split>+60〉なら下げた所から横へその px だけ）
        if (st.startsWith("dnd:")) {
          const gt = st.indexOf(">"), from = st.slice(4, gt), [to, at = ""] = st.slice(gt + 1).split("|");
          // 先が数（+60・-120）なら、下げた所から横へその px だけ（境を引いて幅を変える）
          const dx = /^[-+]?\d+(\.\d+)?$/.test(to) ? +to : null;
          const a = page.locator(webSel(from)).first(), b = dx == null ? page.locator(webSel(to)).first() : null;
          // 札が欄の下に隠れていれば、人と同じく見える所まで送ってから引く（1280 では札の説明が折り返して下がる）
          if (await a.count()) await a.scrollIntoViewIfNeeded();
          const ba = (await a.count()) ? await a.boundingBox() : null, bb = b && (await b.count()) ? await b.boundingBox() : null;
          if (!ba || (dx == null && !bb)) { missing = st; break; }
          const x0 = from.includes("-chip=") || from.includes("-f=") ? ba.x + 12 : ba.x + ba.width / 2, y0 = ba.y + ba.height / 2;
          const chip = to.includes("-chip="), x = dx != null ? x0 + dx : at === "left" ? (chip ? bb.x + bb.width * 0.25 : bb.x + 4) : at === "right" ? bb.x + bb.width * 0.75
            : at === "end" ? bb.x + bb.width - 6 : bb.x + bb.width / 2;
          const y = dx != null ? y0 : bb.y + bb.height / 2;
          await page.mouse.move(x0, y0);
          await page.mouse.down();
          for (let i = 1; i <= 5; i++) await page.mouse.move(x0 + ((x - x0) * i) / 5, y0 + ((y - y0) * i) / 5);
          await page.mouse.up();
          await sleep(150); await emitted(page); await settled(page);
          continue;
        }
        // type:名前=字 は打つ欄の中身を字に入れ替える（GPUI は欄を押し、全部を選んで消し、1 字ずつ打つ）。名前は今の画面の印（ds-from・ds-to）か、
        // 印の無い欄の要素（TYPE_SEL）
        if (st.startsWith("type:")) {
          const at = st.lastIndexOf("="), name = st.slice(5, at), text = st.slice(at + 1);
          const el = page.locator(webSel(name) || `:is(.db-pop, .vf-pop) ${stepSel(name)}`).first();
          if (!(await el.count())) { missing = st; break; }
          // 打つ欄の change（期間の数 data-df-pn は change で効く。日付の欄は fill が change も送り、描き直されるので型は先に読む）
          const date = (await el.getAttribute("type")) === "date";
          await el.fill(text);
          if (!date) await el.dispatchEvent("change");
          await sleep(150);
          await emitted(page);
          await settled(page);
          continue;
        }
        // dialog=字 は、次に出る窓（prompt。題を変える）へ字を入れて OK（dialog=! は、出たときの字を控えてやめる）
        if (st.startsWith("dialog=")) {
          const text = st.slice(7);
          page.once("dialog", (d) => { if (text === "!") { asked = d.defaultValue(); return d.dismiss(); } return d.accept(text); });
          continue;
        }
        // wheel:名前|n は要素の真ん中でホイールを n 目盛り（−は奥へ〈拡大〉。段 G2c-4h-3）
        if (st.startsWith("wheel:")) {
          const [name, n] = st.slice(6).split("|"), el = page.locator(webSel(name)).first(), box = (await el.count()) ? await el.boundingBox() : null;
          if (!box) { missing = st; break; }
          await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
          for (let i = 0; i < Math.abs(+n); i++) { await page.mouse.wheel(0, 100 * Math.sign(+n)); await sleep(120); }
          await settled(page);
          continue;
        }
        // drag:名前|dx,dy は引いて置く（段 G2c-1）: 要素の真ん中で押し、升の dx 列・dy 段ぶんを 5 回に分けて動かして離す
        // （升の間は #dashGrid の 1 列目・1 段目の大きさ＋すき間。GPUI の場面の drag: と同じ）
        if (st.startsWith("drag:")) {
          const at = st.lastIndexOf("|"), name = st.slice(5, at), [dx, dy] = st.slice(at + 1).split(",").map(Number);
          const sel = webSel(name) || (name.startsWith("panel=") ? `#dashGrid .db-p[data-id=${JSON.stringify(name.slice(6))}] .db-ph h3` : `#dashScreen ${stepSel(name)}`);
          const el = page.locator(sel).first();
          const box = (await el.count()) ? await el.boundingBox() : null;
          if (!box) { missing = st; break; }
          const [cw, ch] = await page.evaluate(() => {
            const cs = getComputedStyle(document.querySelector("#dashGrid")), first = (v) => parseFloat(v.split(" ")[0]);
            return [first(cs.gridTemplateColumns) + parseFloat(cs.columnGap), first(cs.gridTemplateRows) + parseFloat(cs.rowGap)];
          });
          const x0 = box.x + box.width / 2, y0 = box.y + box.height / 2;
          await page.mouse.move(x0, y0);
          await page.mouse.down();
          for (let i = 1; i <= 5; i++) await page.mouse.move(x0 + (dx * cw * i) / 5, y0 + (dy * ch * i) / 5);
          await page.mouse.up();
          await sleep(150);
          await settled(page);
          continue;
        }
        // dbl:名前 はダブルクリック（段 G2b。数の印・明細の列の行・節）
        // hover:名前 は指を置くだけ（押さない。ホバーの形を撮って見る筋書き）
        const right = st.startsWith("right:"), dbl = st.startsWith("dbl:"), hov = st.startsWith("hover:");
        const [hname, word] = hov ? st.slice(6).split("~") : [];   // hover:tips=パネル~字 は、図の中の、説明にその字のある物に指を置く
        const name = right ? st.slice(6) : dbl ? st.slice(4) : hov ? hname : st;
        let el;
        if (webSel(name)) el = page.locator(webSel(name)).first();
        else if (name.startsWith("panel=")) el = page.locator(`#dashGrid .db-p[data-id=${JSON.stringify(name.slice(6))}] .db-ph h3`).first();
        else if (name.startsWith("menu=")) {
          const label = name.slice(5);
          // 狭いパネルの「⋯」の面（段 G2c-1）は .db-morepop の行（字は b）
          el = (await page.locator(".db-morepop").count()) ? page.locator(".db-morepop .db-li").filter({ has: page.locator("b", { hasText: label }) }).first()
            : page.locator(".tpa-menu button[data-i]").filter({ has: page.locator("span", { hasText: label }) }).first();
        } else {
          // 開いている面の中を先に探す（面は body の終わりに足す。帯と面に同じ印〈ds-all・ds-done〉がある。GPUI も後に描く面の置き場が勝つ）
          const inPop = page.locator(`:is(.db-pop, .vf-pop) ${stepSel(name)}`).locator("visible=true").first();
          el = (await inPop.count()) ? inPop : page.locator(`#dashScreen ${stepSel(name)}`).locator("visible=true").first();
        }
        if (!(await el.count())) { missing = st; break; }
        await page.evaluate(() => { window.vmTip = ""; });
        if (hov) {
          const b = await el.boundingBox(), at = word ? await el.evaluate(tipSpot, word) : [b.x + b.width / 2, b.y + b.height / 2];
          if (word && at) await page.mouse.move(...at); else await el.hover();
          await page.evaluate(([x, y]) => {
            let e = document.elementFromPoint(x, y);
            if (!e || !e.closest("#dashGrid .db-p svg")) return;
            for (; e && e.tagName.toLowerCase() !== "svg"; e = e.parentElement) { const t = [...e.children].find((c) => c.tagName.toLowerCase() === "title"); if (t) { window.vmTip = t.textContent; return; } }
          }, at || [0, 0]);
        } else if (name === "dd-xlsx") { const f = await exported(page, el, WEB_SHOTS); saved = comparable(f.name, unzip(f.bytes)); }
        else if (dbl) await el.dblclick(); else await el.click(right ? { button: "right" } : {});
        await sleep(150);
        await emitted(page);
        await settled(page);
      }
      await sleep(300);
      if (WEB_SHOTS) { fs.mkdirSync(WEB_SHOTS, { recursive: true }); await page.screenshot({ path: path.join(WEB_SHOTS, `web-act${ACT_NO.get(a.name)}-${s}.png`) }); const { pic } = await pictureOf(page); if (pic) fs.writeFileSync(path.join(WEB_SHOTS, `web-act${ACT_NO.get(a.name)}-${s}-pic.png`), Buffer.from(pic, "base64")); }
      const seen = await page.evaluate(webText);
      if (asked != null) seen.pop = { kind: "Title", value: asked };
      // Tab で進んだ筋書きは、いま焦点のある所も（パネルは db-p=<id>・操作は押せる物の名前）
      const tabbed = (a.web || a.steps).some((x) => /^key:.*tab$/.test(x));
      if (tabbed) seen.focus = await page.evaluate(() => {
        const e = document.activeElement, p = e && e.closest("#dashGrid .db-p");
        if (!p) return "";
        if (e === p) return `db-p=${p.dataset.id}`;
        const k = Object.keys(e.dataset).find((x) => x.startsWith("db"));
        return k ? `${k.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}=${p.dataset.id}` : e.tagName;
      });
      const web = deep({ ...seen, ...clipOf((await pictureOf(page)).clip) });
      const g = gpuiActs[s][a.name];
      // 図に指を置く筋書きは、説明が出ていること（どちらも空では、何も比べていない）
      if (/^hover:tips=/.test(a.steps.at(-1))) { check(`${s}: 「${a.name}」で説明が出る（${web.tip.replace(/\n/g, "｜")}）`, web.tip !== "", [{ at: ".tip", web: "説明が出ません（手順の字が図の説明に無いか、別の物の下に隠れています）" }]); }
      // 写した画像（段 G3-8）
      const px = (t) => (/^画像 (\d+)×(\d+)$/.exec(t || "") || []).slice(1).map(Number);
      const pic = await samePicture(page, dump.acts[s]?.[a.name]?.files || []);
      if (pic) check(`${s}: 「${a.name}」で置いた画像の名前と大きさが Web の画面と同じ（${pic.name}）`, pic.ok, pic.diff);
      if (g && near(px(web.clip?.[0]), px(g.clip?.[0]))) web.clip = g.clip;
      // 書き出した Excel（版 3.212.0）: ファイルの名前と、中のファイルの字
      if (saved) {
        const files = (dump.acts[s]?.[a.name]?.files || []).map((f) => comparable(f.name, f.files));
        check(`${s}: 「${a.name}」で書き出した Excel の名前と中身が Web の画面と同じ（${saved.name}）`, files.length === 1 && JSON.stringify(files[0]) === JSON.stringify(saved), files.length === 1 ? diff(saved, files[0]).slice(0, 6) : [{ at: "", gpui: `${files.length} 個` }]);
      }
      const ds = missing ? [{ at: "", web: `押す所「${missing}」がありません` }] : g ? kept(a, s, diff(web, eased(web, g))) : [{ at: "", gpui: "vm_dump が書いていません" }];
      check(`${s}: 押す操作「${a.name}」（${a.steps.join(" → ")}${a.web ? `／Web は ${a.web.join(" → ")}` : ""}）の後の字が Web の画面と同じ`, ds.length === 0, ds.slice(0, 12));
      await page.context().close();
    }
  }
 } finally {
  check(`${s}${flow ? "（工程を流れるロットの場面）" : ""}: Web の画面の誤りが無い`, errs.length === 0, errs);
  await h.close();
 }
}
await Promise.all(SCENES.flatMap((flow) => EVERY.map((s) => web(s, flow))));

// 押せる物の形の崩れ（版 3.181.0。vm_dump の layout: 幅か高さが 4px 未満に潰れた物〈押せる数の棒は除く〉・見えている範囲から横に 4px より外へはみ出た物〈横に送れる所の物は除く〉）。
// 字の突き合わせは字と並びだけを見るので、選ぶ欄が隣の添え書きに押されて幅 0 に潰れても通っていた（段 G2c-4a の採点で見つけた）
for (const s of EVERY) {
  const lay = dump.layout?.[s] || {};
  const faults = Object.entries(lay).flatMap(([a, v]) => [...v.narrow.map((x) => `${a || "起こした画面"}: 潰れた ${x}`), ...v.cut.map((x) => `${a || "起こした画面"}: 横に切れた ${x}`)]);
  check(`${s}: 押せる物が潰れず、横に切れない（起こした画面と押す操作 ${actsOf(s).length} 本の後）`, faults.length === 0, faults.slice(0, 20));
}

// 差がもう無いのに残った differs は落とす（残すと、その所の本物の割れを隠す）。大きさごとに見る
const stale = [...ACTS.acts.flatMap((a, i) => (a.differs || []).flatMap((d) => (d.sizes || a.sizes || ACTS.sizes).filter((s) => ACTS.sizes.includes(s) && !usedDiffers.has(`${s}|${i}|${d.at}`)).map((s) => ({ at: `${a.name}${d.at}`, size: s })))),
  ...(ONLY ? [] : ALL_DIFFERS.filter((d) => !usedDiffers.has(d)).map((d) => ({ at: `（表の頭）${d.at}` })))];
check("differs に、もう要らない物が無い", stale.length === 0, stale, 1e6);
// 焼いた答えと比べる（--bless は、Web と合ったときだけ書く）。版の番号は版を上げるたびに替わるので伏せる
// パネルごとの説明の字は、焼くときは数と指紋だけに（Web とは毎回、字そのもので比べる。全部を焼くと表が倍の大きさになる）
const sum = (xs) => (xs.length ? `${xs.length}:${crypto.createHash("sha256").update(JSON.stringify(xs)).digest("hex").slice(0, 12)}` : "");
const baked0 = (g) => ({ ...g, head: { ...g.head, version: "*" }, panels: g.panels.map((p) => ({ ...p, tips: sum(p.tips) })) });
for (const s of SIZES) gpui[s] = baked0(gpui[s]);
for (const s of ACTS.sizes) for (const a of actsOf(s)) if (gpuiActs[s][a.name]) gpuiActs[s][a.name] = baked0(gpuiActs[s][a.name]);
if (BLESS) {
  if (bad) { console.log("NG  Web と合わないので焼きません"); process.exit(1); }
  fs.writeFileSync(BAKED, JSON.stringify({ "//": "gpui-vm-check.mjs --bless が書く（GPUI の見せる値の字の形。Web の画面と合った物）。手で直さない", sizes: gpui, acts: gpuiActs }, null, 1) + "\n");
  console.log(`焼きました: ${path.relative(path.resolve(PROGRAM, ".."), BAKED)}`);
} else {
  const doc = fs.existsSync(BAKED) ? JSON.parse(fs.readFileSync(BAKED, "utf8")) : {};
  const baked = doc.sizes || {}, bakedActs = doc.acts || {};
  for (const s of SIZES) {
    const ds = baked[s] ? diff(baked[s], gpui[s]) : [{ at: "", web: "焼いた答えがありません（--bless）" }];
    check(`${s}: 焼いた答え（tests/fixtures/gpui_vm_dash.json）と同じ`, ds.length === 0, ds.slice(0, 12));
  }
  for (const s of ACTS.sizes) {
    const ds = actsOf(s).flatMap((a) => { const b = bakedActs[s]?.[a.name]; return b ? diff(b, gpuiActs[s][a.name]).map((x) => ({ ...x, at: `${a.name}${x.at}` })) : [{ at: a.name, web: "焼いた答えがありません（--bless）" }]; });
    check(`${s}: 押す操作 ${actsOf(s).length} 本の焼いた答えと同じ`, ds.length === 0, ds.slice(0, 12));
  }
}
console.log(`${n - bad} / ${n} OK`);
process.exit(bad ? 1 : 0);
