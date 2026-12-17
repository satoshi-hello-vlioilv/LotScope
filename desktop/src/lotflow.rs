//! ロットの流れ（版 3.153.0。ダッシュボードの「ロットの流れ（ガント）」）: 設備ごとに読んだ作業（operation::read_ops。ロットを見分けるキーの列の
//! 組で束ねた物）を、ロットごとに並べ直す。1 ロット ＝ キーの列の値の組・工程 ＝ そのロットが通った設備での作業。画面（dashboard-ops.js の lotgantt）は
//! 縦に工程（route の順のレーン）・横に時刻を取り、ロットを工程ごとの作業の玉と待ちの糸でつないだ数珠に描く。
//!
//! - どのロットを出すか（pick）: 期間に作業のあったロット（既定）・期間に最初の作業が始まったロット（first）・期間に最後の作業が始まったロット（last）。
//!   ロットの作業は、期間の前後（operation::LEAD_AROUND_DAYS）まで読んで、期間の外の工程も出す（流れを途中で切らない）
//! - リードタイム（lead）＝ 最初の作業開始〜最後の作業終了。最後の作業が動いている（作業終了がまだ無い）なら「いま」まで（state = run）。
//!   最後の作業の作業終了が分からなければ出さない（state = open）
//! - 作業（busy）＝ 工程の区間を重ねた長さ。待ち（wait）＝ リードタイム − 作業
//! - 工程の順（route）: 設備を、ロットの中で通った順番の平均で並べた物（画面のレーンを上から流れの順に並べる）
//! - 設備ごと（equips）: 通ったロットの数・1 工程の平均の作業時間・その工程の前の平均の待ち（前の工程の作業終了〜この作業開始）
//!
//! 答えは desktop/tests/lotflow_cases.rs が、人が仕様から書いた事例の表（program/tests/fixtures/lotflow_cases.json）と突き合わせる。

use crate::aggregate::py_round;
use crate::operation::{self, why_text, Op, Read, ReadArgs, LOT_SEP};
use crate::pivot::Part;
use crate::pyfmt;
use crate::worksum::Own;
use chrono::NaiveDateTime;
use serde_json::{json, Map, Value};
use std::cmp::Ordering;
use std::collections::HashMap;

/// 答えに入れるロットの数の上限（パネルに入るのは高さしだい。入らないロットは画面が「ほか n ロット」）
pub const MAX_LOTS: usize = 500;
/// キーの列の数の上限
pub const MAX_KEYS: usize = 4;
/// 同じキーの作業がこの日数より離れたら、別のロットとして分ける（1 年で一周するロット番号が、読んだ期間に 2 回出た疑い。知らせる）
pub const SPLIT_DAYS: i64 = 30;

/// どのロットを出すか
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    Any,
    First,
    Last,
}

/// ロットの並び
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    Start,
    Lead,
    Key,
}

impl Pick {
    pub fn of(s: &str) -> Pick {
        match s {
            "first" => Pick::First,
            "last" => Pick::Last,
            _ => Pick::Any,
        }
    }
}

impl Order {
    pub fn of(s: &str) -> Order {
        match s {
            "lead" => Order::Lead,
            "key" => Order::Key,
            _ => Order::Start,
        }
    }
}

/// 数え方
pub struct Opts<'a> {
    pub pick: Pick,
    pub order: Order,
    /// 見出しの列（空なら画面がキーの最後の列の値を出す）
    pub label: &'a str,
    /// 色分けの列（空なら画面の既定の色分け。@lot・@step の描き方だけの選びは dashboard.rs が空にして渡す）
    pub color: &'a str,
    pub max: usize,
}

/// 1 本のロットが通った工程 1 つ
struct Step<'a> {
    eq: usize,
    op: &'a Op,
    /// ロットの番号（op.lots の何番目か。流れの列が元の行へ戻すのに使う）
    li: usize,
    vals: &'a HashMap<String, Own>,
}

impl Step<'_> {
    fn inside(&self) -> bool {
        !self.op.carry && !self.op.after
    }
}

fn iso(t: NaiveDateTime) -> String {
    t.format("%Y-%m-%d %H:%M:%S").to_string()
}

fn mins(a: NaiveDateTime, b: NaiveDateTime) -> f64 {
    (b - a).num_seconds() as f64 / 60.0
}

fn text(v: Option<&Own>) -> String {
    match v {
        None | Some(Own::None) => String::new(),
        Some(x) if !x.py().truthy() => String::new(),
        Some(x) => pyfmt::strip(&x.py().py_str()).to_string(),
    }
}

/// 字の並びを、数の所は数として比べる（L2 ＜ L10）
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut s = String::new();
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        s.push(c);
                        it.next();
                    }
                    s
                };
                let (p, q) = (take(&mut x), take(&mut y));
                let (pt, qt) = (p.trim_start_matches('0'), q.trim_start_matches('0'));
                let o = pt.len().cmp(&qt.len()).then_with(|| pt.cmp(qt)).then_with(|| p.len().cmp(&q.len()));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                if c != d {
                    return c.cmp(&d);
                }
                x.next();
                y.next();
            }
        }
    }
}

/// 区間を重ねた長さ（分）
fn union_minutes(mut spans: Vec<(NaiveDateTime, NaiveDateTime)>) -> f64 {
    spans.sort();
    let (mut total, mut cur): (f64, Option<(NaiveDateTime, NaiveDateTime)>) = (0.0, None);
    for (a, b) in spans {
        cur = match cur {
            Some((x, y)) if a <= y => Some((x, y.max(b))),
            Some((x, y)) => {
                total += mins(x, y);
                Some((a, b))
            }
            None => Some((a, b)),
        };
    }
    if let Some((x, y)) = cur {
        total += mins(x, y);
    }
    total
}

/// 1 本のロットの答え（並べる前）
struct Lot<'a> {
    key: String,
    parts: Vec<String>,
    /// 同じキーの作業が SPLIT_DAYS より離れていたので分けたロット（取り違えの疑い）
    split: bool,
    steps: Vec<Step<'a>>,
    start: NaiveDateTime,
    end: Option<NaiveDateTime>,
    lead: Option<f64>,
    busy: f64,
    state: &'static str,
}

/// count が数えられなかったわけ
pub enum Stop {
    /// どの設備も読めない（読めなかった設備とわけ）
    NoEquips(Vec<Value>),
    /// 組み方の誤り（そのまま答える）
    Answer(Value),
}

/// count の答え
pub struct Counted {
    pub flow: Map<String, Value>,
    pub skipped: Vec<Value>,
    pub range: Option<(String, String)>,
    pub start: String,
    pub end: String,
}

/// 設備のファイルを順に読み（キーの列の組でロットを見分ける）、ロットの流れを数える。args は設備ごとの読む引数の元（検索・条件・期間・計算列）。
/// ロットの作業は期間の前後（operation::LEAD_AROUND_DAYS）まで読み、期間の外の工程も出す。キーの列が無い設備は読まずに、わけを skipped に
pub fn count<'a>(
    parts: Vec<Part>,
    args: impl Fn() -> ReadArgs<'a>,
    keys: &[String],
    o: &Opts,
    now: NaiveDateTime,
) -> Result<Counted, Stop> {
    let (mut reads, mut names, mut skipped, mut works) = (vec![], vec![], vec![], vec![]);
    let (mut range, mut start, mut end): (Option<(String, String)>, String, String) = (None, String::new(), String::new());
    let total = parts.len();
    for (i, part) in parts.into_iter().enumerate() {
        crate::progress::step("read", i, total); // ロットの流れ: 読み終えた設備 i / total
        let mut a = args();
        a.cols = [o.label, o.color].into_iter().filter(|c| !c.is_empty()).map(String::from).collect();
        a.lots = true;
        a.keys = keys.to_vec();
        a.reach = true;
        a.around = if a.period.is_some() { operation::LEAD_AROUND_DAYS } else { 0 };
        let r = match operation::read_ops(&part, &a) {
            Ok(r) => r,
            Err(e) => {
                skipped.push(json!({"name": part.name, "error": e.text()}));
                continue;
            }
        };
        if let Some((x, y)) = &r.range {
            let span = chrono::NaiveDate::parse_from_str(y, "%Y-%m-%d").ok().zip(chrono::NaiveDate::parse_from_str(x, "%Y-%m-%d").ok());
            if span.is_some_and(|(y, x)| (y - x).num_days() + 1 > operation::MAX_DAYS) {
                return Err(Stop::Answer(
                    json!({"error": format!("ロットの流れの期間は {} 日までです（期間を短くしてください）。", operation::MAX_DAYS),
                                               "kind": "invalid", "status": 400}),
                ));
            }
        }
        if start.is_empty() {
            start = r.start.clone();
        }
        if end.is_empty() {
            end = r.end.clone();
        }
        if range.is_none() {
            range = r.range.clone();
        }
        names.push(part.name.clone());
        works.push(part.work.clone());
        reads.push(r);
    }
    if reads.is_empty() {
        return Err(Stop::NoEquips(skipped));
    }
    // 画面に出すキーの列の名前: 選んだ列か、ロット番号の列（設備ごとに名前が違えば最初の設備の物）
    let shown: Vec<String> =
        if keys.is_empty() { reads.iter().map(|r| r.lot.clone()).find(|x| !x.is_empty()).into_iter().collect() } else { keys.to_vec() };
    if shown.is_empty() {
        return Err(Stop::Answer(
            json!({"error": "ロット番号の列が無いので、ロットを見分けられません（組む所の「キー」でロットを見分ける列を選んでください）。",
                                       "kind": "invalid", "status": 400}),
        ));
    }
    let mut flow = flow(&reads, &names, &shown, o, now);
    // 設備ごとの対象期間の処理の数と日量（版 3.159.0）を、設備ごとの平均に添える
    if let Some(Value::Array(es)) = flow.get_mut("flowEquips") {
        for ((e, r), w) in es.iter_mut().zip(&reads).zip(&works) {
            if let (Value::Object(e), Value::Object(t)) = (e, through(r, w.as_ref(), now)) {
                e.extend(t);
            }
        }
    }
    Ok(Counted { flow, skipped, range, start, end })
}

/// ロットを集めた結果（並べる前）と、描けなかった数
struct Gathered<'a> {
    lots: Vec<Lot<'a>>,
    /// 期間の作業のうち、キーの列のどれかが空でロットにできなかった作業の数
    no_key: i64,
    no_start: i64,
    no_end: i64,
    why: Vec<(String, i64)>,
}

/// 設備ごとに読んだ作業を、ロットごとの工程に集め直す（同じロットの同じ作業は 1 つ）。pick で出すロットを選ぶ
fn gather<'a>(reads: &'a [Read], n_keys: usize, o: &Opts, now: NaiveDateTime) -> Gathered<'a> {
    let mut by: Vec<(String, Vec<Step>)> = vec![];
    let mut at: HashMap<&str, usize> = HashMap::new();
    let mut no_key = 0;
    for (eq, r) in reads.iter().enumerate() {
        for op in &r.ops {
            if op.lots.is_empty() && !op.carry && !op.after {
                no_key += 1;
            }
            for (li, (ln, vals)) in op.lots.iter().enumerate() {
                let i = *at.entry(ln.as_str()).or_insert_with(|| {
                    by.push((ln.clone(), vec![]));
                    by.len() - 1
                });
                by[i].1.push(Step { eq, op, li, vals });
            }
        }
    }
    let mut g = Gathered { lots: vec![], no_key, no_start: 0, no_end: 0, why: vec![] };
    for (key, split, steps) in by.into_iter().flat_map(|(k, st)| split_far(k, st)) {
        let timed: Vec<&Step> = steps.iter().filter(|s| s.op.start.is_some()).collect();
        let (Some(first), Some(last)) = (timed.first(), timed.last()) else {
            // 作業開始の読める工程が無いロットは描けない（期間に作業があれば、その数を出す）
            if steps.iter().any(Step::inside) {
                g.no_start += 1;
            }
            continue;
        };
        let keep = match o.pick {
            Pick::Any => steps.iter().any(Step::inside),
            Pick::First => first.inside(),
            Pick::Last => last.inside(),
        };
        if !keep {
            continue;
        }
        let start = first.op.start.unwrap();
        let ends: Vec<NaiveDateTime> = timed.iter().filter_map(|s| s.op.end).collect();
        let running = timed.iter().any(|s| s.op.running);
        let (end, state) = match last.op.end {
            Some(_) if running => (Some(now), "run"),
            Some(_) => (ends.iter().max().copied(), "done"),
            None => (None, "open"),
        };
        let end = end.filter(|e| *e > start);
        let state = if end.is_none() { "open" } else { state };
        let lead = end.map(|e| mins(start, e));
        let busy = union_minutes(timed.iter().filter_map(|s| Some((s.op.start?, s.op.end?))).collect());
        if steps.iter().any(|s| s.op.end.is_none()) {
            g.no_end += 1;
            for s in steps.iter().filter(|s| s.op.end.is_none()) {
                let w = if s.op.start.is_none() { "nostart".to_string() } else { s.op.why.clone() };
                let w = why_text(if w.is_empty() { "blank" } else { &w });
                match g.why.iter_mut().find(|x| x.0 == w) {
                    Some(x) => x.1 += 1,
                    None => g.why.push((w, 1)),
                }
            }
        }
        let base = key.split(SPLIT_MARK).next().unwrap_or_default();
        let parts: Vec<String> = if n_keys > 1 { base.split(LOT_SEP).map(String::from).collect() } else { vec![base.to_string()] };
        g.lots.push(Lot { key, parts, split, steps, start, end, lead, busy, state });
    }
    g
}

/// 分けたロットのキーの後ろに付ける字（RS）と、その回の最初の作業開始の日
const SPLIT_MARK: char = '\u{1e}';

/// 1 つのキーの工程を作業開始の順に並べ、前の工程の終わり（無ければ作業開始）から SPLIT_DAYS より離れた所で分ける。
/// 分けたら、どの回もキーの後ろに SPLIT_MARK と回の最初の日を付けて別のロットにする（作業開始の読めない工程は最後の回に）
fn split_far(key: String, mut steps: Vec<Step>) -> Vec<(String, bool, Vec<Step>)> {
    steps.sort_by_key(|s| (s.op.start.is_none(), s.op.start, s.eq));
    let mut runs: Vec<Vec<Step>> = vec![];
    let mut reach: Option<NaiveDateTime> = None;
    for s in steps {
        match (s.op.start, reach, runs.last_mut()) {
            (Some(a), Some(r), Some(_)) if (a - r).num_days() > SPLIT_DAYS => runs.push(vec![]),
            (_, _, None) => runs.push(vec![]),
            _ => {}
        }
        if let Some(a) = s.op.start {
            reach = Some(reach.map_or(a, |r| r.max(a)).max(s.op.end.unwrap_or(a)));
        }
        runs.last_mut().unwrap().push(s);
    }
    if runs.len() < 2 {
        return runs.into_iter().map(|st| (key.clone(), false, st)).collect();
    }
    runs.into_iter()
        .map(|st| {
            let day = st.first().and_then(|s| s.op.start).map(|t| t.format("%Y-%m-%d").to_string()).unwrap_or_default();
            (format!("{key}{SPLIT_MARK}{day}"), true, st)
        })
        .collect()
}

/// 工程の順: ロットの中で通った順番（同じ設備を 2 回通れば最初の回）の平均。同じなら設備の並び
fn route_of(lots: &[Lot], n_equips: usize) -> Vec<usize> {
    let mut rank: Vec<(f64, i64)> = vec![(0.0, 0); n_equips];
    for l in lots {
        let mut seen: Vec<usize> = vec![];
        for s in l.steps.iter().filter(|s| s.op.start.is_some()) {
            if !seen.contains(&s.eq) {
                seen.push(s.eq);
            }
        }
        let n = seen.len();
        for (i, eq) in seen.into_iter().enumerate() {
            rank[eq].0 += if n > 1 { i as f64 / (n - 1) as f64 } else { 0.0 };
            rank[eq].1 += 1;
        }
    }
    let mut route: Vec<usize> = (0..n_equips).filter(|i| rank[*i].1 > 0).collect();
    route.sort_by(|a, b| {
        let (x, y) = (rank[*a].0 / rank[*a].1 as f64, rank[*b].0 / rank[*b].1 as f64);
        x.partial_cmp(&y).unwrap_or(Ordering::Equal).then(a.cmp(b))
    });
    route
}

/// 1 本のロットの工程を作業開始の順にたどり、工程ごとに f(工程, 待ち, 前の工程の設備, 工程の順) を呼ぶ（版 3.171.0 に equips_of から切り出した）。
/// 待ち（滞留）＝ 前の工程の作業終了の最も遅い時刻 → この作業開始（分。負は 0。前の工程の終わりが無ければ None）・前の工程の設備 ＝ その最も遅い
/// 作業終了の工程の設備・工程の順 ＝ 作業開始の読める工程の何番目か（1 から）。作業開始の読めない工程は数えない。
/// 設備ごとの平均の待ち（equips_of）と、ダッシュボードの流れの列（flow.rs の steps）が同じ決まりで数える
fn walk<'s, 'a>(steps: &'s [Step<'a>], mut f: impl FnMut(&'s Step<'a>, Option<f64>, Option<usize>, usize)) {
    let mut prev: Option<(NaiveDateTime, usize)> = None;
    for (n, s) in steps.iter().filter(|s| s.op.start.is_some()).enumerate() {
        let a = s.op.start.unwrap();
        f(s, prev.map(|(p, _)| mins(p, a).max(0.0)), prev.map(|(_, e)| e), n + 1);
        if let Some(b) = s.op.end {
            if prev.is_none_or(|(p, _)| b > p) {
                prev = Some((b, s.eq));
            }
        }
    }
}

/// 設備ごと: 通ったロット・1 工程の平均の作業時間・その工程の前の平均の待ち
fn equips_of(lots: &[Lot], names: &[String]) -> Vec<Value> {
    let mut eq_stat: Vec<(i64, f64, i64, f64, i64)> = vec![(0, 0.0, 0, 0.0, 0); names.len()];
    for l in lots {
        let mut seen: Vec<usize> = vec![];
        walk(&l.steps, |s, wait, _, _| {
            let st = &mut eq_stat[s.eq];
            if !seen.contains(&s.eq) {
                seen.push(s.eq);
                st.0 += 1;
            }
            if let Some(b) = s.op.end.filter(|_| !s.op.running) {
                st.1 += mins(s.op.start.unwrap(), b);
                st.2 += 1;
            }
            if let Some(w) = wait {
                st.3 += w;
                st.4 += 1;
            }
        });
    }
    names
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let (lots_n, w, wn, g, gn) = eq_stat[i];
            json!({"name": n, "lots": lots_n,
                   "avg": if wn > 0 { json!(py_round(w / wn as f64, 2)) } else { Value::Null },
                   "wait": if gn > 0 { json!(py_round(g / gn as f64, 2)) } else { Value::Null }})
        })
        .collect()
}

/// ロットの 1 つの工程の流れの値（flow_steps の答え）
pub struct FlowStep<'a> {
    /// 設備（reads の番号）と作業
    pub eq: usize,
    pub op: &'a Op,
    /// ロットの番号（op.lots の何番目か。Op::rids の 2 つ目と同じ）
    pub li: usize,
    /// その工程の前の待ち（分）・前の工程の設備（reads の番号）・工程の順（1 から）
    pub wait: Option<f64>,
    pub prev: Option<usize>,
    pub order: usize,
}

/// ロットの流れの工程ごとの値（版 3.171.0。ダッシュボードの流れの列〈flow.rs〉）: パネルと同じ集め方（gather・split_far）で、期間に作業のあった
/// ロットの工程を、待ち・前の工程の設備・工程の順と一緒に返す（walk の決まり。設備ごとの平均の待ち〈flowEquips の wait〉と同じ）
pub fn flow_steps(reads: &[Read], n_keys: usize, now: NaiveDateTime) -> Vec<FlowStep<'_>> {
    let o = Opts { pick: Pick::Any, order: Order::Start, label: "", color: "", max: usize::MAX };
    let g = gather(reads, n_keys, &o, now);
    let mut out = vec![];
    for l in &g.lots {
        walk(&l.steps, |s, wait, prev, order| out.push(FlowStep { eq: s.eq, op: s.op, li: s.li, wait, prev, order }));
    }
    out
}

/// 設備ごとの対象期間の処理の数と日量（版 3.159.0。利用者の要望 2026-12-14）。
/// 処理（charges）: 作業日（勤務体系の現場歴。期間が無ければ読んだ全部）が期間に入る作業を作業開始の順に並べ、前の組の終わりより前に始まる
/// 作業（同じ作業開始なら終了の記録が無くても）を同じ組にまとめ、組を 1 回の処理（同時刻の作業ロットは 1 ロット・1 チャージ）と数える
/// （画面の「同じ時刻: 設備ごとに 1 本」と同じまとめ方）。作業終了は記録の時刻・動いている作業はいま・記録が無ければ作業開始の点。
/// 稼働直（shiftsOn）＝ 期間の作業が 1 つでもあった（作業日, 直）の数・1日の直数（spd）＝ 勤務体系の直の数・
/// 換算稼働日（opDays）＝ 稼働直 ÷ 1日の直数（日ごとの稼働係数〈その日の稼働直 ÷ 1日の直数〉を期間で足した物）・日量（perDay）＝ 処理 ÷ 換算稼働日。
/// 勤務体系の無い設備・直の分からない作業だけの設備は、稼働日を数えられないので日量を出さない（null）
fn through(r: &Read, work: Option<&crate::pivot::Work>, now: NaiveDateTime) -> Value {
    let range = r.range.as_ref();
    let spd = work.map_or(0, |w| w.clock.segments.len() as i64);
    let mut spans: Vec<(NaiveDateTime, NaiveDateTime)> = vec![];
    let mut on: std::collections::HashSet<(String, i64)> = std::collections::HashSet::new();
    for op in &r.ops {
        let Some(a) = op.start else { continue };
        let (day, idx) = match work {
            Some(w) => w.clock.place(&a.format("%Y-%m-%d %H:%M:%S").to_string(), &w.basis),
            None => (a.format("%Y-%m-%d").to_string(), crate::worksum::OUTSIDE),
        };
        if range.is_some_and(|(x, y)| day.as_str() < x.as_str() || day.as_str() > y.as_str()) {
            continue;
        }
        if idx >= 0 {
            on.insert((day, idx));
        }
        let b = op.end.filter(|_| !op.running).or(op.running.then_some(now)).unwrap_or(a).max(a);
        spans.push((a, b));
    }
    spans.sort_by(|x, y| x.0.cmp(&y.0).then(y.1.cmp(&x.1)));
    let mut charges = 0i64;
    let mut cur: Option<(NaiveDateTime, NaiveDateTime)> = None;
    for (a, b) in spans {
        match cur {
            Some((c0, c1)) if a < c1 || a == c0 => cur = Some((c0, c1.max(b))),
            _ => {
                charges += 1;
                cur = Some((a, b));
            }
        }
    }
    let days = if spd > 0 && !on.is_empty() { Some(on.len() as f64 / spd as f64) } else { None };
    json!({"charges": charges, "shiftsOn": on.len(), "spd": spd,
           "opDays": days.map(|d| py_round(d, 2)),
           "perDay": days.map(|d| py_round(charges as f64 / d, 2))})
}

/// ロットの並び（多くて出し切れないとき、どのロットから出すか）
fn sort_lots(lots: &mut [Lot], order: Order, n_keys: usize) {
    match order {
        // 始まった順: キーが 2 つ以上なら、最初のキーの値ごとにまとめる（まとまりの最初の作業開始の順 → まとまりの中は作業開始の順）。
        // 出し切れないときも、同じ鋳造のロットがまとまって残る
        Order::Start => {
            let mut head: HashMap<String, NaiveDateTime> = HashMap::new();
            if n_keys > 1 {
                for l in lots.iter() {
                    let g = head.entry(l.parts[0].clone()).or_insert(l.start);
                    *g = (*g).min(l.start);
                }
            }
            let at = |l: &Lot| head.get(&l.parts[0]).copied().unwrap_or(l.start);
            lots.sort_by(|a, b| {
                at(a)
                    .cmp(&at(b))
                    .then_with(|| natural(&a.parts[0], &b.parts[0]))
                    .then_with(|| a.start.cmp(&b.start))
                    .then_with(|| natural(&a.key, &b.key))
            })
        }
        Order::Lead => lots.sort_by(|a, b| {
            b.lead
                .unwrap_or(-1.0)
                .partial_cmp(&a.lead.unwrap_or(-1.0))
                .unwrap_or(Ordering::Equal)
                .then_with(|| a.start.cmp(&b.start))
                .then_with(|| natural(&a.key, &b.key))
        }),
        Order::Key => lots.sort_by(|a, b| natural(&a.key, &b.key).then_with(|| a.start.cmp(&b.start))),
    }
}

/// 1 本のロットの答え。工程は [作業開始, 作業終了|null, 設備の番号, 見出しの値, 色分けの値, 作業中なら "r", 終了の記録が無いわけ]
fn lot_json(l: &Lot, o: &Opts) -> Value {
    let steps: Vec<Value> = l
        .steps
        .iter()
        .filter(|s| s.op.start.is_some())
        .map(|s| {
            let lab = if o.label.is_empty() { String::new() } else { text(s.vals.get(o.label)) };
            let col = if o.color.is_empty() { String::new() } else { text(s.vals.get(o.color)) };
            let why = if s.op.end.is_some() { String::new() } else { why_text(if s.op.why.is_empty() { "blank" } else { &s.op.why }) };
            json!([iso(s.op.start.unwrap()), s.op.end.map(iso), s.eq, lab, col, if s.op.running { "r" } else { "" }, why])
        })
        .collect();
    json!({"key": l.key, "parts": l.parts, "start": iso(l.start), "end": l.end.map(iso), "state": l.state,
           "lead": l.lead.map(|x| py_round(x, 2)), "busy": py_round(l.busy, 2),
           "wait": l.lead.map(|x| py_round((x - l.busy).max(0.0), 2)),
           "steps": steps, "untimed": l.steps.iter().filter(|s| s.op.start.is_none()).count(), "split": l.split})
}

/// 設備ごとに読んだ作業 → ロットの流れの答え。names は reads と同じ並びの設備の名前、keys は画面に出すキーの列の名前
pub fn flow(reads: &[Read], names: &[String], keys: &[String], o: &Opts, now: NaiveDateTime) -> Map<String, Value> {
    let n_keys = keys.len().max(1);
    let Gathered { mut lots, no_key, no_start, no_end, mut why } = gather(reads, n_keys, o, now);
    let count = lots.len();
    let route = route_of(&lots, reads.len());
    let equips = equips_of(&lots, names);
    sort_lots(&mut lots, o.order, n_keys);
    let done: Vec<f64> = lots.iter().filter(|l| l.state == "done").filter_map(|l| l.lead).collect();
    let busy_done: f64 = lots.iter().filter(|l| l.state == "done" && l.lead.is_some()).map(|l| l.busy).sum();
    let lead_done: f64 = done.iter().sum();
    let max = o.max.min(MAX_LOTS);
    let out_lots: Vec<Value> = lots.iter().take(max).map(|l| lot_json(l, o)).collect();
    let mut m = Map::new();
    m.insert("lots".into(), json!(out_lots));
    m.insert("count".into(), json!(count));
    m.insert("truncated".into(), json!(count > max));
    m.insert("keys".into(), json!(keys));
    m.insert("route".into(), json!(route));
    m.insert("flowEquips".into(), json!(equips));
    m.insert("done".into(), json!(done.len()));
    m.insert("avgLead".into(), if done.is_empty() { Value::Null } else { json!(py_round(lead_done / done.len() as f64, 2)) });
    m.insert("busyShare".into(), if lead_done > 0.0 { json!(py_round(busy_done / lead_done, 4)) } else { Value::Null });
    m.insert("running".into(), json!(lots.iter().filter(|l| l.state == "run").count()));
    m.insert("noStart".into(), json!(no_start));
    m.insert("noKey".into(), json!(no_key));
    m.insert("split".into(), json!(lots.iter().filter(|l| l.split).count()));
    m.insert("splitDays".into(), json!(SPLIT_DAYS));
    m.insert("noEnd".into(), json!(no_end));
    why.sort_by_key(|x| -x.1);
    m.insert("why".into(), Value::Object(why.into_iter().map(|(k, n)| (k, json!(n))).collect()));
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lot_part_merges_spellings_of_one_value() {
        use crate::operation::lot_part;
        for (raw, want) in [
            ("Ｋ２６－１０７", "K26-107"),
            (" r2 ", "R2"),
            ("107.0", "107"),
            ("-3.00", "-3"),
            ("1.05", "1.05"),
            (".0", ".0"),
            ("1.0a", "1.0A"),
            ("12.", "12."),
            ("１０７．０", "107"),
        ] {
            assert_eq!(lot_part(raw), want, "{raw}");
        }
    }

    #[test]
    fn natural_order_reads_digits_as_numbers() {
        assert_eq!(natural("L2", "L10"), Ordering::Less);
        assert_eq!(natural("C1／R10", "C1／R9"), Ordering::Greater);
        assert_eq!(natural("A", "A"), Ordering::Equal);
        assert_eq!(natural("A01", "A1"), Ordering::Greater);
        assert_eq!(natural("", "A"), Ordering::Less);
    }
}
