// 採点 2026-12-lotopts（版 3.162.0。利用者の要望 2026-12-15）の案の定義: ダッシュボードのロットの流れ・ガントの 3 つの要望
//   27. 作業開始・終了の列を、日付時刻の列（ユーザーが作った計算列も）から自由に選べる（候補を値で決める: 窓の札の stamp）
//   28. ロットをつなぐ糸を滑らかにする形（ops.thread = "curve"）
//   29. 出し切れないときの 3 つの出す順に、スクロールで全部出す形を足す（ops.fit = "all"。図を縦に送り、目盛りの帯は上に残す）
// 撮る状態は dash-lotflow-many（直近 7 日の低いパネル 2 枚。上は糸が滑らか・下は経過時間の軸でスクロールで全部）・dash-lotflow-many-scroll（下を送った所）・
// dash-lotflow-many-edit（上のパネルを組む所で開いた所）・dash-lotflow-many-cols（作業開始の候補を一覧に開いた所）。場面は TPA_UI_FLOW=1。
//
//   TPA_UI_FLOW=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-lotopts.mjs \
//     --states dash-lotflow-many,dash-lotflow-many-scroll,dash-lotflow-many-edit,dash-lotflow-many-cols --from dash-lotflow-many [--view 1536x864]
//
// 決めた案: J（2 回目・86.8 点）。版 3.162.0 で J を本物にし、案を撮る口（window.__lgVariant）は外した。いまの画面では、この定義を当てても
// 案の違いは再現しない（記録として残す。案の画像は採点のファイル 2026-12-lotopts.json の seen と self_check）。
//
// 案は描き方の選び（dashboard-editor.js・dashboard-ops.js の window.__lgVariant。案を撮る間だけの口。決めたら外す）を替える:
//   old  … 今の形（候補は日付の列か名前に開始・終了の語・滑らかな糸とスクロールは無い）
//   ed   … 組む所: rows（「多いとき［前から描く｜スクロールで全部］」と「糸［直線｜滑らか］」の 2 行を足す）・order4（出す順の 4 つ目に「全部をスクロール」）・
//          line（作業開始〜終了を 1 行に・「描き方」の 1 行にチェック 2 つ）
//   ex   … 作業開始の下に、いまの答えの最初の作業で読めた例（開始 → 終了）。数の日時の候補に「（数の日時）」
//   pane … パネル: foot（下の段に「↕ 全部描く」の札・全部のときは「全 n ロット・送って見る［前から描く］」・凡例の糸を［直線｜滑らか］の札に）・
//          cue（送る箱の下に「▼ 送ると続きのレーン」・下の段に「全 n ロットを描いています」）
const V = (v) => [["script", `window.__lgVariant = ${JSON.stringify(v)};`]];
// 案の札（D・F）の形: 下の段の札と同じ 24px の段。全部描いている知らせは情報の色（青の淡い地に濃い字）
const CSS_FOOT = `.v-allbtn{flex:none;height:24px;padding:0 8px;border:1px solid var(--info-ink);border-radius:4px;background:var(--surface);color:var(--info-ink);font:inherit;font-weight:700;white-space:nowrap}
.v-allon{flex:none;margin-left:auto;display:inline-flex;align-items:center;gap:8px;height:24px;padding:0 4px 0 10px;border-radius:4px;background:var(--info-pale,#e6f0f8);color:var(--info-ink);font-weight:700;white-space:nowrap}
.v-allon button{height:20px;padding:0 6px;border:1px solid var(--line);border-radius:3px;background:var(--surface);color:var(--ink);font:inherit;font-size:12px}
.v-thr{display:inline-flex;align-items:center;gap:2px}.v-thr b{margin-left:4px;padding:0 6px;border:1px solid var(--line);border-radius:3px;font-weight:600}.v-thr b.on{background:var(--info-ink);border-color:var(--info-ink);color:#fff}`;
const CSS_CUE = `.v-cue{position:relative;z-index:1;flex:none;margin-top:-28px;height:28px;display:flex;align-items:flex-end;justify-content:center;padding-bottom:3px;
background:linear-gradient(to bottom,rgba(255,255,255,0),var(--surface) 70%);color:var(--info-ink);font-size:12px;font-weight:700;pointer-events:none;line-height:1}`;
const CSS_LINE = `.v-til{margin:0 2px;color:var(--muted)}.de-row:has(.v-til){flex-wrap:nowrap;align-items:flex-start}#dbEditor .de-row:has(.v-til) select{width:200px;min-width:0}`;
const CSS_EX = `.v-ex{flex-basis:100%;margin-left:60px;color:var(--muted)}`;

// 2 回目（1 回目は 1 位 F 78.8 点で届かず。全案に共通の減点「送った後にレーンの名前と右の欄が上へ消える」を解く 3 通りと、採点の直し
// 〈下の段から前から描くに戻す・いちばん下で ▼ を消す・凡例の糸を曲線に・読めた例は作業終了の下〉を組む）:
//   lh   … stick（送った所にレーンの頭〈名前・右の欄〉を貼り付ける）・repeat（背の高いレーンは 200px ごとに名前と右の欄を繰り返す）・
//          head（送った所の右の欄の上に、いま見ているレーンの札〈名前・平均・日量〉を浮かせる。図の棒に重ねない）
//   pane … cue2（cue ＋下の段の知らせに［前から描く］・いちばん下まで送ると ▼ を消す）  leg … 滑らかの形で凡例の糸の見本を曲線に  ex: "end" … 読めた例を作業終了の下に
const CSS_CURL = `.lg-sbox{position:relative}.v-curl{position:absolute;z-index:2;display:flex;gap:10px;align-items:center;height:22px;margin-top:4px;padding:0 10px;
border-radius:11px;background:var(--surface);box-shadow:0 1px 3px rgba(0,0,0,.2);font-size:12px;color:var(--muted);pointer-events:none;white-space:nowrap}.v-curl b{color:var(--ink);font-size:12.5px}`;
const CSS_FIX = `.v-end .v-cue{display:none}.v-kc{flex:none;margin-right:4px;vertical-align:middle}.v-kc path{fill:none;stroke:var(--lg-gray);stroke-width:1.5;opacity:.6}`;
const FIX = { ed: "rows", pane: "cue2", leg: true, ex: "end" };
export const PROPOSALS = [
  { key: "現", name: "現 今の形（候補は日付の列か名前で・直線の糸・前から描くだけ）", css: "", ops: V({ old: true }) },
  { key: "G", name: "G F ＋送った所にレーンの頭（名前・平均・日量）を貼り付ける", css: CSS_FOOT + CSS_CUE, ops: V({ ed: "rows", pane: "cue", lh: "stick" }) },
  { key: "H", name: "H F ＋背の高いレーンは 200px ごとに名前と右の欄を繰り返す", css: CSS_FOOT + CSS_CUE, ops: V({ ed: "rows", pane: "cue", lh: "repeat" }) },
  { key: "I", name: "I F ＋送った所の右の欄の上に、いま見ているレーンの札（名前・平均・日量）", css: CSS_FOOT + CSS_CUE + CSS_CURL, ops: V({ ed: "rows", pane: "cue", lh: "head" }) },
  { key: "J", name: "J G ＋下の段の知らせに［前から描く］・下まで送ると ▼ を消す・凡例の糸を曲線・読めた例（作業終了の下）と数の日時の印",
    css: CSS_FOOT + CSS_CUE + CSS_FIX + CSS_EX, ops: V({ ...FIX, lh: "stick" }) },
  { key: "K", name: "K I ＋ J と同じ直し（下の段の［前から描く］・▼ を消す・凡例の曲線・読めた例）", css: CSS_FOOT + CSS_CUE + CSS_CURL + CSS_FIX + CSS_EX, ops: V({ ...FIX, lh: "head" }) },
  { key: "L", name: "L H ＋ J と同じ直し（下の段の［前から描く］・▼ を消す・凡例の曲線・読めた例）", css: CSS_FOOT + CSS_CUE + CSS_FIX + CSS_EX, ops: V({ ...FIX, lh: "repeat" }) },
];
// 1 回目の案（記録のために残す。撮るのは上の PROPOSALS）
export const ROUND1 = [
  { key: "現", name: "現 今の形（候補は日付の列か名前で・直線の糸・前から描くだけ）", css: "", ops: V({ old: true }) },
  { key: "A", name: "A 組む所に 2 行（多いとき［前から描く｜スクロールで全部］・糸［直線｜滑らか］）＋候補を元の列と計算列に分ける", css: "", ops: V({ ed: "rows" }) },
  { key: "B", name: "B 出す順の 4 つ目に「全部をスクロール」＋糸の行＋候補を分ける", css: "", ops: V({ ed: "order4" }) },
  { key: "C", name: "C 作業の時刻を 1 行（開始〜終了）＋描き方の 1 行にチェック 2 つ", css: CSS_LINE, ops: V({ ed: "line" }) },
  { key: "D", name: "D A ＋パネルの下の段で替える（↕ 全部描く・前から描く・糸［直線｜滑らか］）", css: CSS_FOOT, ops: V({ ed: "rows", pane: "foot" }) },
  { key: "E", name: "E A ＋作業開始の下に読めた例（開始 → 終了）・数の日時の印", css: CSS_EX, ops: V({ ed: "rows", ex: true }) },
  { key: "F", name: "F A ＋送る箱の下に「▼ 送ると続き」・下の段に「全 n ロットを描いています」", css: CSS_FOOT + CSS_CUE, ops: V({ ed: "rows", pane: "cue" }) },
];
