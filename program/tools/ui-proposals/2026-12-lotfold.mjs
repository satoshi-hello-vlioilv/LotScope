// 採点 2026-12-lotfold（版 3.154.1）: ロットの流れで何本も選んだとき（探して 24 ロット当たったなど）の札と送る口の見せ方。
// 作った後の採点 2026-12-lotux（80.2 点）の残りの 3 点（狭いパネルで × が札の枠に詰まる・全幅でも 1 本と ＋n に畳む・送る口 ‹ › が小さい）のうち、
// 畳み方（入るだけ出す。thinOut）と溢れの判定（内の余白まで数える。spill）は作りで直した（評価関数 ui-eval-lotflow-ux の 10a・10b）。
// ここで比べるのは見せ方: 下の段の札（.lg-pick.is-set の .lg-mem と ＋n の .lg-more）と、工程表の頭の札（.lg-ttab）と送る口（.lg-tstep の ‹ i／n ›）。
// どの案も CSS だけ（描くたびに畳みを測り直すので、頁を開く前から当てた CSS で入る本数が決まる）。
//
//   TPA_UI_FLOW=1 node program/tools/ui-variants.mjs 出力 program/tools/ui-proposals/2026-12-lotfold.mjs \
//     --states dash-lotflow-rest-find,dash-lotflow-find --from dash-lotflow-rest [--view 1536x864]

/** 送る口を 24×24 の押せる大きさにし、頭の行をその高さに（頭の行は overflow:hidden なので、行を高くしないと口が切れる） */
const BIG_GO = `.lg-thead{height:28px}
.lg-tgo{display:inline-grid;place-items:center;width:24px;height:24px;padding:0;font-size:18px;line-height:1;color:var(--ink)}`;

export const PROPOSALS = [
  { key: "now", name: "今（畳み方だけ直した形）", css: "", ops: [] },
  {
    key: "A",
    name: "A 口だけ大きく（‹ › を 24px の枠つきの口・字は濃い色。ほかは今のまま）",
    css: `${BIG_GO}
.lg-tgo{border:1px solid var(--line);border-radius:4px;background:var(--surface)}
.lg-tgo:hover{border-color:var(--lg-gray);background:var(--surface-4)}
.lg-tstep{gap:4px}.lg-tstep small{font-size:12px;color:var(--ink);font-weight:700;padding:0 2px}`,
    ops: [],
  },
  {
    key: "B",
    name: "B 1 つの部品に（‹ i／n › を枠で囲んだ 1 つの組・下の段の札も高さ 24px に広げ、＋n は灰の札）",
    css: `${BIG_GO}
.lg-tstep{height:24px;gap:0;border:1px solid var(--line);border-radius:6px;background:var(--surface);overflow:hidden}
.lg-tgo{height:22px;border:0;border-radius:0}.lg-tgo:hover{background:var(--surface-4);border:0}
.lg-tstep small{align-self:stretch;display:inline-flex;align-items:center;padding:0 6px;border-left:1px solid var(--line);border-right:1px solid var(--line);font-size:12px;font-weight:700;color:var(--ink)}
.lg-wrap .og-foot{height:24px}
.lg-pick.is-set{height:24px;padding-left:10px;gap:5px}
.lg-mem{height:20px;font-size:12px}
.lg-pick .lg-more{padding:0 6px;height:20px;line-height:20px;border-radius:3px;background:var(--surface-4);color:var(--ink)}`,
    ops: [],
  },
  {
    key: "C",
    name: "C 両端に置く（‹ を札の並びの前・› を後ろに置き、i／n は › の後ろ。口は丸い 24px）",
    css: `${BIG_GO}
.lg-tstep:not([hidden]){display:contents}
.lg-tset > small{order:-3}
.lg-tstep .lg-tgo:first-child{order:-2}
.lg-tset > .lg-ttab{order:-1}
.lg-tgo{border-radius:50%;background:var(--surface-4)}
.lg-tgo:hover{background:var(--line)}
.lg-tstep small{font-size:12px;font-weight:700;color:var(--muted);margin-left:2px}`,
    ops: [],
  },
  {
    key: "D",
    name: "D 札の形をそろえる（下の段の札も頭と同じ下線の札に・＋n と口は同じ灰の地。口は 24px）",
    css: `${BIG_GO}
.lg-wrap .og-foot{height:24px}
.lg-pick.is-set{height:24px;gap:2px}
.lg-mem{height:22px;padding:0 6px;border:0;border-bottom:2px solid transparent;border-radius:0;background:none;color:var(--muted);font-size:12px}
.lg-mem:hover{color:var(--ink);border-bottom-color:var(--line)}
.lg-mem.is-on{color:var(--ink);border-bottom-color:var(--ink);box-shadow:none;font-weight:800}
.lg-pick .lg-more{padding:0 6px;height:20px;line-height:20px;border-radius:10px;background:var(--surface-4);color:var(--ink)}
.lg-tgo{border-radius:4px;background:var(--surface-4)}
.lg-tgo:hover{background:var(--line)}
.lg-tstep{gap:4px}.lg-tstep small{font-size:12px;font-weight:700;color:var(--ink)}`,
    ops: [],
  },
  {
    key: "E",
    name: "E 強い口（‹ › を濃い地に白の字の丸い 24px に。i／n は太字）",
    css: `${BIG_GO}
.lg-tgo{border-radius:50%;background:var(--ink);color:var(--surface)}
.lg-tgo:hover{background:var(--lg-gray);color:var(--surface)}
.lg-tstep{gap:4px}.lg-tstep small{font-size:12.5px;font-weight:800;color:var(--ink);padding:0 2px}`,
    ops: [],
  },
  {
    key: "F",
    name: "F ゆとりを足す（下の段の札を 24px・札の中を 20px に広げて上下の詰まりを無くし、口は枠つきの 24px・i／n は 13px）",
    css: `${BIG_GO}
.lg-wrap .og-foot{height:24px}
.lg-pick.is-set{height:24px;padding:0 4px 0 10px;gap:6px}
.lg-mem{height:20px;font-size:12px;padding:0 7px}
.lg-mem.is-on{background:var(--surface);box-shadow:inset 0 -2px 0 var(--ink)}
.lg-pick .lg-more{font-size:12.5px;color:var(--ink)}
.lg-tgo{border:1px solid var(--line);border-radius:6px;background:var(--surface)}
.lg-tgo:hover{border-color:var(--lg-gray);background:var(--surface-4)}
.lg-tstep{gap:6px}.lg-tstep small{font-size:13px;font-weight:700;color:var(--ink)}`,
    ops: [],
  },
];

/* ---- 2 回目（1 回目の 1 位 F 78.2 点に、採点の指摘を入れる: 送る口を 1 つの組に・矢印の字を口の中心に・下の段の高さを 24px にそろえる・
        × も 24px・頭と下の段の札の形をそろえる・全幅の右の空きに札をもう 1 本） ---- */
/** F の下の段（札 20px・選んだ札は白地と下線）を、探す欄・描いた数の口・× まで 24px の段にそろえる */
const ROW24 = `.lg-wrap .og-foot{height:24px}
.lg-find,.lg-shown{height:24px}
.lg-pick.is-set{height:24px;padding:0 0 0 10px;gap:6px}
.lg-mem{height:20px;font-size:12px;padding:0 7px}
.lg-mem.is-on{background:var(--surface);box-shadow:inset 0 -2px 0 var(--ink)}
.lg-pick .lg-more{font-size:12.5px;color:var(--ink)}
.lg-pick.is-set [data-lg-unpick]{width:24px;height:22px;padding:0;border-radius:0 999px 999px 0;font-size:14px}
.lg-pick.is-set [data-lg-unpick]:hover{background:var(--surface-4);color:var(--ink)}`;
/** 送る口を 1 つの組（‹ | i／n | ›）に。組の高さ 26px（中の口は 24×24）・枠は白地との差を強め、矢印の字を口の中心に */
const GROUP = `.lg-thead{height:30px}
.lg-tstep{height:26px;gap:0;border:1px solid var(--pop-line);border-radius:6px;background:var(--surface);overflow:hidden}
.lg-tgo{display:inline-grid;place-items:center;width:24px;height:24px;padding:0 0 2px;border:0;border-radius:0;font-size:18px;line-height:1;color:var(--ink);background:none}
.lg-tgo:hover{background:var(--surface-4);border:0}
.lg-tstep small{align-self:stretch;display:inline-flex;align-items:center;padding:0 7px;border-left:1px solid var(--line);border-right:1px solid var(--line);font-size:13px;font-weight:700;color:var(--ink)}`;

PROPOSALS.push(
  {
    key: "G",
    name: "G 段と組（F の札に、送る口を ‹ i／n › の 1 つの組にし、下の段は探す欄から × まで 24px にそろえる）",
    css: `${ROW24}\n${GROUP}`,
    ops: [],
  },
  {
    key: "H",
    name: "H 同じ札に（G に加え、工程表の頭のロットのタブも下の段と同じ箱の札にする。今の 1 本は白地と下線）",
    css: `${ROW24}\n${GROUP}
.lg-tset{gap:6px}
.lg-ttab{height:22px;padding:0 7px;border:1px solid var(--pop-line);border-radius:3px;background:var(--surface-4);color:var(--ink);font-size:12px}
.lg-ttab:hover{border-color:var(--lg-gray);border-bottom-color:var(--lg-gray)}
.lg-ttab.is-on{background:var(--surface);border-color:var(--ink);box-shadow:inset 0 -2px 0 var(--ink)}`,
    ops: [],
  },
  {
    key: "I",
    name: "I 詰めて多く（G の札の左右の余白と間を詰め、全幅で札を 1〜2 本多く出す）",
    css: `${ROW24}\n${GROUP}
.lg-pick.is-set{gap:4px}
.lg-mem{padding:0 5px}`,
    ops: [],
  },
  {
    key: "J",
    name: "J 同じ札で詰める（H の箱の札を、下の段も頭も左右を詰めて多く出す）",
    css: `${ROW24}\n${GROUP}
.lg-pick.is-set{gap:4px}
.lg-mem{padding:0 5px}
.lg-tset{gap:4px}
.lg-ttab{height:22px;padding:0 5px;border:1px solid var(--pop-line);border-radius:3px;background:var(--surface-4);color:var(--ink);font-size:12px}
.lg-ttab:hover{border-color:var(--lg-gray);border-bottom-color:var(--lg-gray)}
.lg-ttab.is-on{background:var(--surface);border-color:var(--ink);box-shadow:inset 0 -2px 0 var(--ink)}`,
    ops: [],
  },
  {
    key: "K",
    name: "K 離した口（G の段に、送る口は枠つきの 24px の口 2 つ・間に i／n。組の枠は付けない）",
    css: `${ROW24}
.lg-thead{height:28px}
.lg-tgo{display:inline-grid;place-items:center;width:24px;height:24px;padding:0 0 2px;border:1px solid var(--pop-line);border-radius:6px;font-size:18px;line-height:1;color:var(--ink);background:var(--surface)}
.lg-tgo:hover{border-color:var(--lg-gray);background:var(--surface-4)}
.lg-tstep{gap:6px}.lg-tstep small{font-size:13px;font-weight:700;color:var(--ink)}`,
    ops: [],
  },
);
