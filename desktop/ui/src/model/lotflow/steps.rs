//! 選んだロットの工程表（段 G2c-4h-2。今の画面の stepsOf・lgDrawer・lotSteps）。図の下の引き出しと、工程表のパネルが同じ表を使う。

use super::pick::{batch_in, Pick};
use super::{lt_text, scene, Scene, L};
use crate::model::gantt::{day_text, hm};
use crate::model::panel::s;
use crate::model::screen::Measure;
use serde::Serialize;
use serde_json::Value;

/// 引き出しの高さの上限（パネルの割合）・頭の段と表の 1 行の高さ
const DRAWER_MAX: f32 = 0.46;
pub const HEAD: f32 = 33.;
pub const ROW: f32 = 19.;
/// 工程表のパネルの頭の段（畳んだ札を送る口を出すときは高い）
pub const PANEL_HEAD: f32 = 20.;
pub const PANEL_HEAD_TALL: f32 = 28.;
/// 頭の 2 段目（何本も選んで LT・長い待ちの計・凡例を外したとき、表の下に空きがあれば出す）
pub const PANEL_SUB: f32 = 20.;
/// 工程の平均との差がこれ（分）より大きい待ちを「長い待ち」とする
const LONG: f64 = 0.5;

/// 表の 1 行（1 つの工程）
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Step {
    pub name: String,
    /// 1 回の作業に入ったロットの数と、作業の印（1 ロットなら 1）
    pub n: usize,
    #[serde(skip)]
    pub batch: String,
    /// 開始・終了・作業・待ち
    pub cells: [String; 4],
    /// 作業の長さが分からない（字を淡く）・最初の工程（待ちが無い）
    pub no_work: bool,
    pub first: bool,
    pub long: bool,
    pub run: bool,
    /// 時間の内訳（待ち・作業。いちばん長い行を 1 とした割合）
    pub bar: (f32, f32),
}

/// 選んだロット 1 本の表と、頭の行
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Steps {
    pub key: String,
    pub color: u32,
    pub name: String,
    pub lt: String,
    pub split: bool,
    /// 長い待ちの工程の数と、その待ちの和（無ければ「長い待ちなし」）
    pub long: Option<(usize, String)>,
    pub rows: Vec<Step>,
    /// 列の幅（工程・開始・終了・作業・待ち。残りは時間の内訳）と、左右の余白
    pub cols: [f32; 5],
    pub pad: (f32, f32),
}

/// 図の下の引き出し
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Drawer {
    pub h: f32,
    pub steps: Steps,
    /// 頭の凡例の添え書き（工程の平均より長い）・凡例・要約を出すか
    pub show: [bool; 3],
}

/// 何本も選んだときの、表に出すロットの札（入るだけ）と、入らないときに前後へ送る口
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Tabs {
    pub word: String,
    pub tabs: Vec<(String, String, bool)>,
    /// （前のロット・何本目・全部・次のロット）
    pub go: Option<(String, usize, usize, String)>,
}

/// 工程表のパネル
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Sheet {
    pub steps: Option<Steps>,
    /// 答えにロットが 1 本も無い
    pub empty: String,
    /// 表が無いときの一言と添え書き
    pub say: (String, String),
    pub tabs: Option<Tabs>,
    pub show: [bool; 3],
    /// ロットの LT を出すか
    pub lt: bool,
    /// 行の上下の余白
    pub pad: f32,
    pub head: f32,
    /// LT・長い待ちの計・凡例を頭の 2 段目に出すか
    pub sub: bool,
    /// 時間の内訳の見出しの添え書きを出すか
    pub wide: bool,
}

pub(super) fn name(l: &L) -> String {
    l.parts.join(" ")
}

/// ロットの LT の一言
pub(super) fn lt(l: &L) -> String {
    if l.state == "open" {
        return "LT –（終了なし）".into();
    }
    let run = if l.state == "run" { "（作業中）" } else { "" };
    format!("LT {}{run}・工程 {}・待ち {}", lt_text(l.lead), lt_text(l.busy), lt_text(l.wait))
}

/// 工程ごとの待ち（分。最初の工程は無し）: 作業開始の順に、それまでの工程の最も遅い作業終了から
pub(super) fn waits(l: &L) -> Vec<Option<f64>> {
    let mut order: Vec<usize> = (0..l.steps.len()).collect();
    order.sort_by(|a, b| l.steps[*a].from.total_cmp(&l.steps[*b].from));
    let mut out = vec![None; l.steps.len()];
    let mut reach: Option<f64> = None;
    for k in order {
        let st = &l.steps[k];
        out[k] = reach.map(|r| ((st.from - r) / 60.).max(0.));
        // 作業中の「いま」は終わりとみなさない
        if let Some(e) = st.end.filter(|_| !st.run) {
            reach = Some(reach.map_or(e, |r| r.max(e)));
        }
    }
    out
}

pub(super) fn is_long(wait: Option<f64>, avg: Option<f64>) -> bool {
    wait.zip(avg).is_some_and(|(w, a)| w > a + LONG)
}

/// 工程の前の平均の待ち（分）
pub(super) fn avg_wait(sc: &Scene, eq: usize) -> Option<f64> {
    sc.eqs.get(eq).and_then(|e| e["wait"].as_f64())
}

const HEADS: [&str; 5] = ["工程", "開始", "終了", "作業", "待ち"];

/// 工程の流れの順の表
pub(super) fn steps(sc: &Scene, li: usize) -> Steps {
    let l = &sc.all[li];
    let waits = waits(l);
    let when = |t: f64| format!("{} {}", day_text(t), hm(t));
    let work = |k: usize| l.steps[k].end.map(|e| (e - l.steps[k].from) / 60.);
    let rank = |k: usize| sc.order.iter().position(|e| *e == l.steps[k].eq).unwrap_or(usize::MAX);
    let mut order: Vec<usize> = (0..l.steps.len()).collect();
    order.sort_by(|a, b| rank(*a).cmp(&rank(*b)).then(l.steps[*a].from.total_cmp(&l.steps[*b].from)));
    let sum = |k: usize| waits[k].unwrap_or(0.) + work(k).unwrap_or(0.);
    let most = order.iter().map(|k| sum(*k)).fold(1., f64::max);
    let row = |k: &usize| {
        let (st, w, m) = (&l.steps[*k], waits[*k], work(*k));
        let to = match st.end {
            _ if st.run => "いま（作業中）".into(),
            Some(e) => when(e),
            None => "–".into(),
        };
        let done = match m {
            Some(m) => format!("{}{}", lt_text(Some(m)), if st.run { "（作業中）" } else { "" }),
            None if st.why.is_empty() => "終了の記録なし".into(),
            None => st.why.clone(),
        };
        let part = |m: Option<f64>| (m.unwrap_or(0.) / most) as f32;
        Step {
            name: sc.name(st.eq).into(),
            n: batch_in(sc.all, &st.batch).count(),
            batch: st.batch.clone(),
            cells: [when(st.from), to, done, w.map_or("–".into(), |w| lt_text(Some(w)))],
            no_work: m.is_none(),
            first: w.is_none(),
            long: is_long(w, avg_wait(sc, st.eq)),
            run: st.run,
            bar: (part(w), part(m)),
        }
    };
    let rows: Vec<Step> = order.iter().map(row).collect();
    let long: Vec<f64> = order.iter().zip(&rows).filter(|(_, r)| r.long).filter_map(|(k, _)| waits[*k]).collect();
    let long = (!long.is_empty()).then(|| (long.len(), lt_text(Some(long.iter().sum()))));
    let (cols, pad) = columns(&rows, sc.w, sc.measure);
    Steps { key: l.key.clone(), color: sc.lot_color(li), name: name(l), lt: lt(l), split: l.split, long, rows, cols, pad }
}

/// 列の幅（字の幅いっぱい）。狭いパネルでは左右の余白を詰める
fn columns(rows: &[Step], w: f32, measure: Measure) -> ([f32; 5], (f32, f32)) {
    let pad = if w > 820. { (10., 14.) } else { (6., 8.) };
    let cell = |r: &Step, i: usize| match i {
        // 名前と ×n の札（左の間 6・左右の余白 6 と枠）
        0 => measure(&r.name, 13., true) + if r.n > 1 { measure(&format!("×{}", r.n), 11.5, true) + 20. } else { 0. },
        // ▲ と右の間 4
        4 if r.long => measure("▲", 13., true) + 4. + measure(&r.cells[3], 13., true),
        _ => measure(&r.cells[i - 1], 13., false),
    };
    let cols = std::array::from_fn(|i| {
        let head = measure(HEADS[i], 12., true);
        (rows.iter().map(|r| cell(r, i)).fold(head, f32::max) + pad.0 + pad.1).ceil()
    });
    (cols, pad)
}

/// 引き出しの高さ: 答えの中で工程のいちばん多いロットが入る高さ（ロットを替えても同じ）。パネルの高さの割合まで
pub(super) fn drawer_h(all: &[L], h: f32) -> f32 {
    let most = all.iter().map(|l| l.steps.len()).max().unwrap_or(1).max(1);
    (h * DRAWER_MAX).round().min(HEAD + ROW * (1 + most) as f32)
}

/// 頭の凡例「待ち 長い待ち▲（工程の平均より長い） 作業」の幅（四角 14・四角の左の間 6・間 4）
fn key_w(note: bool, z: f32, measure: Measure) -> f32 {
    let sw = 24.;
    let long = measure("長い待ち", z, false) + measure("▲", z, true) + 10.;
    let words = measure("待ち", z, false) + long + measure("作業", z, false) + if note { measure(NOTE, z, false) + 4. } else { 0. };
    sw * 3. + words + 8.
}

pub const NOTE: &str = "（工程の平均より長い）";

pub(super) fn sum_text(st: &Steps) -> String {
    match &st.long {
        Some((n, t)) => format!("長い待ち {n} 工程・計 {t}"),
        None => "長い待ちなし".into(),
    }
}

/// ロットの名乗り（色 12・名 16px・LT 12px・別の回の注意）の幅
fn who_w(st: &Steps, lt: bool, measure: Measure) -> f32 {
    let warn = if st.split { 14. + measure(SPLIT, 13., true) } else { 0. };
    20. + measure(&st.name, 16., true) + if lt { 8. + measure(&st.lt, 12., false) } else { 0. } + warn
}

pub const SPLIT: &str = "⚠同じキーの別の回あり";

/// 引き出しの頭: 入らなければ、凡例の添え書き → 凡例 → 要約の順に外す
pub(super) fn drawer(sc: &Scene, li: usize, h: f32, w: f32) -> Drawer {
    let steps = steps(sc, li);
    let m = sc.measure;
    let need = |[note, key, sum]: [bool; 3]| {
        let key = if key { 14. + key_w(note, 11.5, m) } else { 0. };
        // 左右の余白 6・閉じる 24 と間 14
        12. + who_w(&steps, true, m) + key + if sum { 14. + m(&sum_text(&steps), 12.5, true) } else { 0. } + 38.
    };
    let show = [[true; 3], [false, true, true], [false, false, true]].into_iter().find(|s| need(*s) <= w).unwrap_or([false; 3]);
    Drawer { h, steps, show }
}

/// 何本もの札を、今の 1 本を中にした続いた並びで入るだけ（今の 1 本から後ろ・前と交互に足す）→ 出す並び
pub(super) fn run_of(ws: &[f32], on: usize, gap: f32, room: f32) -> std::ops::Range<usize> {
    let (mut a, mut b) = (on, on + 1);
    let fits = |a: usize, b: usize| ws[a..b].iter().sum::<f32>() + gap * (b - a) as f32 <= room;
    let mut open = (on > 0, b < ws.len());
    let mut back = true;
    while open.0 || open.1 {
        if !open.0 || (back && open.1) {
            if fits(a, b + 1) {
                b += 1;
                open.1 = b < ws.len();
            } else {
                open.1 = false;
            }
        } else if fits(a - 1, b) {
            a -= 1;
            open.0 = a > 0;
        } else {
            open.0 = false;
        }
        back = !back;
    }
    a..b
}

/// 札の名: 最後のキー（ロット番号など）で短く。組の中で重なるときは、キーの全部で
pub(super) fn names(sc: &Scene, set: &[usize]) -> Vec<String> {
    let full = |i: &usize| name(&sc.all[*i]);
    let short: Vec<String> =
        set.iter().map(|i| Some(sc.label_of(&sc.all[*i])).filter(|t| !t.is_empty()).unwrap_or_else(|| full(i))).collect();
    let kinds: std::collections::HashSet<&String> = short.iter().collect();
    if kinds.len() == short.len() {
        short
    } else {
        set.iter().map(full).collect()
    }
}

/// 工程表のパネルの列の幅の下限（工程は ×n の札まで・日時は「10/1(木) 16:26」・待ちは「▲ 10.5h」が入る幅。左右の余白も）
pub const COLS: [f32; 5] = [86., 119., 119., 60., 71.];

/// 工程表のパネル
pub fn sheet(p: &Value, d: &Value, w: f32, h: f32, measure: Measure) -> Sheet {
    let all = super::read_lots(d, crate::model::gantt::sec(&d["now"]));
    let pick = Pick::read(p);
    let wide = w > 820.;
    if all.is_empty() {
        return Sheet { empty: super::NO_LOTS.into(), ..Default::default() };
    }
    let Some(li) = all.iter().position(|l| l.key == pick.focus) else {
        let name = pick.focus.split('\u{1e}').next().unwrap_or("").replace('\u{1f}', " ");
        let say = if pick.focus.is_empty() {
            let more = "工程ごとの開始・終了・作業・待ちを、待ちの長い所に ▲ を付けて出します";
            ("上のガントでロットを押すと、ここに工程表が出ます".into(), more.into())
        } else {
            (format!("選んだロット {name} は、このパネルの期間・条件に入っていません"), String::new())
        };
        return Sheet { say, wide, ..Default::default() };
    };
    let sc = scene(p, d, &all, w, measure);
    let mut st = steps(&sc, li);
    // 選ぶ前の見出し・ロットを替えた表と、列の始まりをそろえる
    st.cols = std::array::from_fn(|i| st.cols[i].max(COLS[i]));
    let set: Vec<usize> = pick.keys.iter().filter_map(|k| all.iter().position(|l| l.key == *k)).collect();
    let many = pick.keys.len() > 1;
    let names = if many { names(&sc, &set) } else { vec![] };
    let ws: Vec<f32> = names.iter().map(|t| measure(t, 12., true) + 12.).collect();
    let word = format!("表に出すロット（{} {} ロット）", pick.word(), pick.keys.len());
    // 頭の行: 入らなければ、凡例の添え書き → 札の添え書き → 凡例 → 要約 → LT → 表に出している 1 本のほかの札の順に外す
    let need = |[note, small, key, sum, lt]: [bool; 5]| {
        let tabs = if many { 14. + if small { measure(&word, 12., false) + 6. } else { 0. } } else { 0. };
        20. + who_w(&st, lt, measure)
            + if sum { 14. + measure(&sum_text(&st), 12.5, true) } else { 0. }
            + tabs
            + if key { 14. + key_w(note, 12., measure) } else { 0. }
    };
    let tabs_w = ws.iter().sum::<f32>() + 4. * ws.len() as f32;
    let shows: [[bool; 5]; 6] = std::array::from_fn(|n| std::array::from_fn(|i| i >= n));
    let fit = shows.into_iter().find(|s| need(*s) + tabs_w <= w);
    let [note, small, key, sum, lt] = fit.unwrap_or([false; 5]);
    let on = set.iter().position(|i| *i == li).unwrap_or(0);
    let tabs = many.then(|| {
        // 送る口（24 × 2 と「i／n」）を除いた幅に入るだけ
        let (n, at) = (pick.keys.len(), pick.keys.iter().position(|k| *k == pick.focus).unwrap_or(0));
        let go_w = 70. + measure(&format!("{}／{n}", at + 1), 13., true);
        let range = if fit.is_some() { 0..ws.len() } else { run_of(&ws, on, 4., w - need([false; 5]) - go_w) };
        let go = (range.len() < ws.len()).then(|| (pick.keys[(at + n - 1) % n].clone(), at + 1, n, pick.keys[(at + 1) % n].clone()));
        let tabs = range.map(|i| (all[set[i]].key.clone(), names[i].clone(), i == on)).collect();
        Tabs { word: if small { word.clone() } else { String::new() }, tabs, go }
    });
    let head = if tabs.as_ref().is_some_and(|t| t.go.is_some()) { PANEL_HEAD_TALL } else { PANEL_HEAD };
    // 表の下の空きを、行の上下の余白に配る（1〜9px）
    let n = st.rows.len() as f32 + 1.;
    let sub = !sum && h - head - n * 18. >= PANEL_SUB;
    let (note, key, sum, lt) = if sub {
        let need = |note: bool| 20. + measure(&st.lt, 12., false) + 28. + measure(&sum_text(&st), 12.5, true) + key_w(note, 12., measure);
        (need(true) <= w, need(false) <= w, true, true)
    } else {
        (note, key, sum, lt)
    };
    let spare = ((h - head - if sub { PANEL_SUB } else { 0. } - n * 18.) / n / 2.).floor().max(0.);
    Sheet {
        empty: String::new(),
        steps: Some(st),
        say: Default::default(),
        tabs,
        show: [note, key, sum],
        lt,
        pad: (1. + spare).min(9.),
        head,
        sub,
        wide,
    }
}

/// パネルの表し方が工程表か
pub fn is_sheet(p: &Value) -> bool {
    s(p, "visual") == "lotgantt" && s(&p["ops"], "view") == "steps"
}
