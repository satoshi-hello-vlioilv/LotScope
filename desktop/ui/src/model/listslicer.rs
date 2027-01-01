//! 一覧のスライサー（段 G3-3c）: 足した列の値（重複なし）と件数を並べて押して絞る札と、日付の列の期間を柱の山で決めるタイムライン。
//!
//! 覚えは今の画面と同じ tpa.lotlist.slicer.v1（{open: {画面: 開いているか}, place, width, height, zoom, tables: {表: [札]}}）。
//! 札は {column, key, sel, one?, hide0?, order?, manual?}（値で選ぶ）か {column, kind: "time", from?, to?}（期間で選ぶ）。
//! 知らない項は残して書く（計算列の札・ほかの版が足した項を、この画面の保存で消さない）。

use chrono::{Datelike, NaiveDate};
use serde_json::{json, Value};

pub const KEY: &str = "tpa.lotlist.slicer.v1";
/// 値がこの数以上なら「値を探す」の欄を出す
pub const SEARCH_FROM: usize = 6;
pub const BLANK: &str = "（空欄）";
/// 手で並べた値を覚える数
const MAX_MANUAL: usize = 1000;
/// 面の幅（左右）・高さ（上）: 既定・下限・上限
pub const WIDTH: (f32, f32, f32) = (280., 200., 560.);
pub const HEIGHT: (f32, f32, f32) = (260., 140., 640.);
pub const PLACES: [(&str, &str); 3] = [("left", "左"), ("right", "右"), ("top", "上")];
pub const ORDERS: [(&str, &str); 5] = [
    ("", "値の順（既定）"),
    ("count-desc", "件数の多い順"),
    ("count-asc", "件数の少ない順"),
    ("value-desc", "値の逆順"),
    ("manual", "手で並べる"),
];

/// 値 1 つと、ほかの絞り込みのもとでの件数・絞り込みを外したときの件数。
#[derive(Clone, Debug, PartialEq)]
pub struct Val {
    pub value: String,
    pub count: i64,
    pub all: i64,
}

pub fn shown(v: &str) -> &str {
    if v.is_empty() {
        BLANK
    } else {
        v
    }
}

fn s<'a>(c: &'a Value, k: &str) -> &'a str {
    c[k].as_str().unwrap_or("")
}

pub fn strs(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect()
}

/// 項を決める（空・false なら項ごと消す。今の画面の delete と同じ）。
fn put(c: &mut Value, k: &str, v: Value) {
    let Some(m) = c.as_object_mut() else { return };
    if v.is_null() || v == false || v == "" {
        m.remove(k);
    } else {
        m.insert(k.into(), v);
    }
}

// ---- 覚え ----

pub fn cards(memo: &Value, table: &str) -> Vec<Value> {
    memo["tables"][table].as_array().cloned().unwrap_or_default()
}

/// 覚えの項を 1 つ書き換えた物（ほかは残す）。
fn with(memo: &Value, change: impl FnOnce(&mut Value)) -> Value {
    let mut m = if memo.is_object() { memo.clone() } else { json!({}) };
    change(&mut m);
    m
}

pub fn keep_cards(memo: &Value, table: &str, cs: Vec<Value>) -> Value {
    with(memo, |m| {
        if !m["tables"].is_object() {
            m["tables"] = json!({});
        }
        put(&mut m["tables"], table, if cs.is_empty() { Value::Null } else { Value::Array(cs) });
    })
}

/// 開いているか（画面ごと。古い覚えの「全体で 1 つ」は、まだ決めていない画面に引き継ぐ）。
pub fn open(memo: &Value, scope: &str) -> bool {
    let o = &memo["open"];
    match o.as_bool() {
        Some(b) => b,
        None => o[super::source::id_of(scope)].as_bool().or(o["all"].as_bool()).unwrap_or(false),
    }
}

pub fn keep_open(memo: &Value, scope: &str, on: bool) -> Value {
    with(memo, |m| {
        if !m["open"].is_object() {
            m["open"] = json!({"all": m["open"] == true});
        }
        m["open"][super::source::id_of(scope)] = json!(on);
    })
}

pub fn place(memo: &Value) -> &'static str {
    PLACES.iter().find(|p| memo["place"] == p.0).map_or("left", |p| p.0)
}

pub fn keep_place(memo: &Value, place: &str) -> Value {
    with(memo, |m| m["place"] = json!(place))
}

/// 面の大きさ（上に置いたときは高さ、左右なら幅）。
pub fn size(memo: &Value) -> f32 {
    let (k, (def, lo, hi)) = if place(memo) == "top" { ("height", HEIGHT) } else { ("width", WIDTH) };
    memo[k].as_f64().map(|v| v as f32).filter(|v| (lo..=hi).contains(v)).unwrap_or(def)
}

/// 札の並びの値の行の高さ・送り・一度に見せる行の数
pub const ROW: f32 = 26.;
pub const STEP: f32 = 29.;
pub const SEE: usize = 12;

/// 値の行を見せる高さ。room に入り切らないときは、続きがあると分かるように最後の行を半分だけ見せる。
pub fn rows_high(n: usize, room: Option<f32>) -> f32 {
    let all = n.min(SEE) as f32 * STEP;
    let Some(room) = room.filter(|r| *r < all) else { return all };
    let half = ROW * 0.55;
    ((room - half) / STEP + 0.01).floor().max(2.) * STEP + half
}

/// 上に置いた面の高さ。引いて決めていなければ、中身が見える高さに。room は表と分け合う高さ。
/// high は中身の高さ（上限を渡すと、その中で行の切りのよい高さ）。もう少しで全部見えるなら全部見せ、足りなければ表に 4 割を残す。
pub fn top_high(memo: &Value, high: impl Fn(Option<f32>) -> f32, room: f32) -> f32 {
    if memo["height"].is_number() {
        return size(memo);
    }
    let all = high(None);
    let h = if all <= room * 0.66 { all } else { high(Some(room * 0.58)) };
    h.clamp(HEIGHT.1, HEIGHT.2)
}

/// 引いて決めた大きさをやめる（上は中身に合わせ、横は元の幅）。
pub fn free_size(memo: &Value) -> Value {
    let k = if place(memo) == "top" { "height" } else { "width" };
    with(memo, |m| {
        if let Some(o) = m.as_object_mut() {
            o.remove(k);
        }
    })
}

pub fn keep_size(memo: &Value, v: f32) -> Value {
    let (k, (_, lo, hi)) = if place(memo) == "top" { ("height", HEIGHT) } else { ("width", WIDTH) };
    with(memo, |m| m[k] = json!(v.clamp(lo, hi).round() as i64))
}

// ---- 札 ----

pub fn is_time(c: &Value) -> bool {
    c["kind"] == "time"
}

/// 一覧を絞っているか（値を選んだ・期間を決めた）。
pub fn active(c: &Value) -> bool {
    if is_time(c) {
        !s(c, "from").is_empty() || !s(c, "to").is_empty()
    } else {
        c["sel"].as_array().is_some_and(|a| !a.is_empty())
    }
}

pub fn new_card(column: &str, key: &str, time: bool) -> Value {
    if time {
        json!({"column": column, "kind": "time", "sel": []})
    } else {
        json!({"column": column, "key": key, "sel": []})
    }
}

/// 一覧へ渡す絞り込み（絞っている札だけ。but の列は除く＝その列の件数を数えるとき。計算列〈表に無い列〉はまだ渡さない）。
pub fn filters(cs: &[Value], but: &str, known: impl Fn(&str) -> bool) -> Vec<Value> {
    let on = cs.iter().filter(|c| active(c) && s(c, "column") != but && known(s(c, "column")));
    on.map(|c| {
        if is_time(c) {
            return json!({"column": c["column"], "op": "date_range", "value": format!("{}..{}", s(c, "from"), s(c, "to"))});
        }
        let mut f = json!({"column": c["column"], "op": "in", "value": c["sel"].to_string()});
        put(&mut f, "key", c["key"].clone());
        f
    })
    .collect()
}

/// 選択・期間を外す（札は残す）。
pub fn cleared(c: &mut Value) {
    c["sel"] = json!([]);
    put(c, "from", Value::Null);
    put(c, "to", Value::Null);
}

/// 値を押した: 入れる・外す。1 つだけ選ぶ札はその値だけ（もう一度押すと選ばない）。
pub fn toggle(c: &mut Value, v: &str) {
    let sel = strs(&c["sel"]);
    let next: Vec<String> = if c["one"] == true {
        if sel == [v] {
            Vec::new()
        } else {
            vec![v.to_string()]
        }
    } else if sel.iter().any(|x| x == v) {
        sel.into_iter().filter(|x| x != v).collect()
    } else {
        sel.into_iter().chain([v.to_string()]).collect()
    };
    c["sel"] = json!(next);
}

/// （すべて）: 見えている値を全部選ぶ（全部選んでいれば全部外す）。1 つだけ選ぶ札は選ばない。
pub fn toggle_all(c: &mut Value, seen: &[Val]) {
    let sel = strs(&c["sel"]);
    let next: Vec<String> = if c["one"] == true {
        Vec::new()
    } else if !seen.is_empty() && seen.iter().all(|v| sel.contains(&v.value)) {
        sel.into_iter().filter(|x| !seen.iter().any(|v| v.value == *x)).collect()
    } else {
        let more: Vec<String> = seen.iter().filter(|v| !sel.contains(&v.value)).map(|v| v.value.clone()).collect();
        sel.into_iter().chain(more).collect()
    };
    c["sel"] = json!(next);
}

/// 値の並び。件数の順は同じ件数なら値の順のまま・値の逆順でも空欄は最後・手で並べた値の後ろに、まだ並べていない値を値の順で。
pub fn ordered(c: &Value, vals: &[Val]) -> Vec<Val> {
    let mut out = vals.to_vec();
    match s(c, "order") {
        "count-desc" => out.sort_by_key(|v| std::cmp::Reverse((v.count, v.all))),
        "count-asc" => out.sort_by_key(|v| (v.count, v.all)),
        "value-desc" => {
            out.reverse();
            out.sort_by_key(|v| v.value.is_empty());
        }
        "manual" => {
            let by = strs(&c["manual"]);
            out.sort_by_key(|v| by.iter().position(|m| *m == v.value).unwrap_or(by.len()));
        }
        _ => {}
    }
    out
}

/// 見えている値（0 件を隠す・値を探す字に合う物）。
pub fn seen(c: &Value, vals: &[Val], q: &str) -> Vec<Val> {
    let (sel, q) = (strs(&c["sel"]), q.trim().to_lowercase());
    let hide = |v: &Val| c["hide0"] == true && v.count == 0 && !sel.contains(&v.value);
    ordered(c, vals).into_iter().filter(|v| !hide(v) && (q.is_empty() || shown(&v.value).to_lowercase().contains(&q))).collect()
}

/// 選び方を替える。1 つだけにしたときは、選んでいた値の先頭（札の並びで）だけ残す。
pub fn set_one(c: &mut Value, on: bool, vals: &[Val]) {
    if on {
        let sel = strs(&c["sel"]);
        let first = ordered(c, vals).into_iter().map(|v| v.value).find(|v| sel.contains(v)).or(sel.first().cloned());
        c["sel"] = json!(first.into_iter().collect::<Vec<_>>());
    }
    put(c, "one", json!(on));
}

pub fn set_hide0(c: &mut Value, on: bool) {
    put(c, "hide0", json!(on));
}

/// 値の並びを替える。手で並べるは、今見えている並びから始める。
pub fn set_order(c: &mut Value, order: &str, vals: &[Val]) {
    if order == "manual" && s(c, "order") != "manual" {
        c["manual"] = json!(ordered(c, vals).into_iter().take(MAX_MANUAL).map(|v| v.value).collect::<Vec<_>>());
    }
    put(c, "order", json!(order));
    if order != "manual" {
        put(c, "manual", Value::Null);
    }
}

/// 手で並べた値の from を to の所へ（見えている値の番号）。隠れている値はその場所のまま。
pub fn move_value(c: &mut Value, vals: &[Val], seen: &[Val], from: usize, to: usize) {
    let keys: Vec<String> = seen.iter().map(|v| v.value.clone()).collect();
    let all: Vec<String> = ordered(c, vals).into_iter().map(|v| v.value).collect();
    c["manual"] = json!(reslot(&all, &keys, from, to).into_iter().take(MAX_MANUAL).collect::<Vec<_>>());
    c["order"] = json!("manual");
}

/// 札の並びを替える（keys は出ている札の列。出ていない札〈計算列など〉はその場所のまま）。
pub fn move_card(cs: &[Value], keys: &[String], from: usize, to: usize) -> Vec<Value> {
    let all: Vec<String> = cs.iter().map(|c| s(c, "column").to_string()).collect();
    let order = reslot(&all, keys, from, to);
    order.iter().filter_map(|k| cs.iter().find(|c| s(c, "column") == k).cloned()).collect()
}

fn reslot(all: &[String], keys: &[String], from: usize, to: usize) -> Vec<String> {
    let mut next = keys.to_vec();
    if from >= next.len() {
        return all.to_vec();
    }
    let it = next.remove(from);
    next.insert(to.min(next.len()), it);
    let mut next = next.into_iter();
    all.iter().map(|k| if keys.contains(k) { next.next().unwrap_or_else(|| k.clone()) } else { k.clone() }).collect()
}

/// 絞っている物の要約（検索の段の札の字）。3 つまで並べ、残りは数で。
pub fn words(c: &Value) -> String {
    if is_time(c) {
        return time_text(c);
    }
    let names: Vec<String> = strs(&c["sel"]).iter().map(|v| shown(v).to_string()).collect();
    if names.len() > 3 {
        format!("{} ほか {}", names[..3].join("・"), names.len() - 3)
    } else {
        names.join("・")
    }
}

// ---- タイムライン ----

/// 日付ごと（多すぎれば月ごと）の件数の答え。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Points {
    /// 日ごとに数えたか（false は月ごと）
    pub daily: bool,
    /// 字（YYYY-MM-DD か YYYY-MM）・件数
    pub at: Vec<(String, i64)>,
    /// 日付と読めない値の件数
    pub bad: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub enum Unit {
    Day,
    Month,
    Year,
}

impl Unit {
    pub fn word(self) -> &'static str {
        ["日", "月", "年"][self as usize]
    }
}

/// 山の柱 1 本（両端の日を含む）。
#[derive(Clone, Debug, PartialEq)]
pub struct Bin {
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub n: i64,
}

pub fn date(t: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(t, "%Y-%m-%d").ok()
}

fn first_of(y: i32, m: u32) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(y, m, 1)
}

fn month_end(d: NaiveDate) -> NaiveDate {
    let next = if d.month() == 12 { first_of(d.year() + 1, 1) } else { first_of(d.year(), d.month() + 1) };
    next.and_then(|n| n.pred_opt()).unwrap_or(d)
}

/// 値 1 つの始まりと終わりの日。
fn span(t: &str) -> Option<(NaiveDate, NaiveDate)> {
    match date(t) {
        Some(d) => Some((d, d)),
        None => date(&format!("{t}-01")).map(|d| (d, month_end(d))),
    }
}

pub fn points(d: &Value, daily: bool) -> Points {
    let (mut at, mut bad) = (Vec::new(), 0);
    for v in d["values"].as_array().into_iter().flatten() {
        let (t, n) = (s(v, "value"), v["count"].as_i64().unwrap_or(0));
        let shape = t.len() == if daily { 10 } else { 7 };
        if shape && span(t).is_some() {
            at.push((t.to_string(), n));
        } else if !t.is_empty() {
            bad += n;
        }
    }
    Points { daily, at, bad }
}

/// 件数の山の柱: 期間が 92 日までなら日・10 年までなら月・それより長ければ年。
pub fn bins(p: &Points) -> (Unit, Vec<Bin>) {
    let spans: Vec<(NaiveDate, NaiveDate, i64)> = p.at.iter().filter_map(|(t, n)| span(t).map(|(a, b)| (a, b, *n))).collect();
    let (Some(a), Some(b)) = (spans.first(), spans.last()) else { return (Unit::Day, Vec::new()) };
    let (first, last) = (a.0, b.1);
    let months = (last.year() - first.year()) * 12 + last.month() as i32 - first.month() as i32 + 1;
    let unit = if p.daily && (last - first).num_days() < 92 {
        Unit::Day
    } else if months <= 120 {
        Unit::Month
    } else {
        Unit::Year
    };
    let mut out: Vec<Bin> = Vec::new();
    let mut at = first;
    while at <= last {
        let (start, end) = match unit {
            Unit::Day => (at, at),
            Unit::Month => (at.with_day(1).unwrap_or(at), month_end(at)),
            Unit::Year => {
                (NaiveDate::from_ymd_opt(at.year(), 1, 1).unwrap_or(at), NaiveDate::from_ymd_opt(at.year(), 12, 31).unwrap_or(at))
            }
        };
        out.push(Bin { start, end, n: 0 });
        let Some(next) = end.succ_opt() else { break };
        at = next;
    }
    let mut i = 0;
    for (a, _, n) in spans {
        while i + 1 < out.len() && a > out[i].end {
            i += 1;
        }
        out[i].n += n;
    }
    (unit, out)
}

/// 決めた期間に当たる柱（両端を含む。決めていない側は端まで）。
pub fn picked(c: &Value, bins: &[Bin]) -> (usize, usize) {
    let end = bins.len().saturating_sub(1);
    let hi = date(s(c, "to")).map_or(end, |t| bins.iter().rposition(|b| b.start <= t).unwrap_or(0));
    let lo = date(s(c, "from")).map_or(0, |f| bins.iter().position(|b| b.end >= f).unwrap_or(end));
    (lo.min(hi), hi)
}

/// 柱 lo〜hi に決める（両端まで広げた側は限らない）。変わったら true。
pub fn set_time(c: &mut Value, bins: &[Bin], lo: usize, hi: usize) -> bool {
    let Some(end) = bins.len().checked_sub(1) else { return false };
    let lo = lo.min(end);
    let hi = hi.clamp(lo, end);
    let was = (c["from"].clone(), c["to"].clone());
    put(c, "from", if lo == 0 { Value::Null } else { json!(bins[lo].start.to_string()) });
    put(c, "to", if hi == end { Value::Null } else { json!(bins[hi].end.to_string()) });
    was != (c["from"].clone(), c["to"].clone())
}

/// 日付の字で決める（空は限らない。逆なら入れ替える）。
pub fn set_dates(c: &mut Value, from: &str, to: &str) {
    let ok = |t: &str| date(t).map(|d| d.to_string()).unwrap_or_default();
    let (mut a, mut b) = (ok(from), ok(to));
    if !a.is_empty() && !b.is_empty() && a > b {
        std::mem::swap(&mut a, &mut b);
    }
    put(c, "from", json!(a));
    put(c, "to", json!(b));
}

/// 柱を押した: その柱だけ（それだけを選んでいれば全期間へ）。wide（Shift）は、今の期間をその柱まで広げる。
pub fn press_bin(c: &mut Value, bins: &[Bin], i: usize, wide: bool) -> bool {
    let (lo, hi) = picked(c, bins);
    if wide && active(c) {
        set_time(c, bins, lo.min(i), hi.max(i))
    } else if (lo, hi) == (i, i) {
        set_time(c, bins, 0, usize::MAX)
    } else {
        set_time(c, bins, i, i)
    }
}

fn slash(t: &str) -> String {
    t.replace('-', "/")
}

pub fn time_text(c: &Value) -> String {
    match (s(c, "from"), s(c, "to")) {
        ("", "") => "全期間".into(),
        (a, "") => format!("{} から", slash(a)),
        ("", b) => format!("{} まで", slash(b)),
        (a, b) => format!("{} 〜 {}", slash(a), slash(b)),
    }
}

/// 期間の下の字: 絞っていれば日数、いなければ全体の端。どちらも期間の中の件数を添える。
pub fn time_note(c: &Value, p: &Points, bins: &[Bin]) -> String {
    let (Some(a), Some(b)) = (bins.first(), bins.last()) else { return String::new() };
    let (from, to) = (date(s(c, "from")), date(s(c, "to")));
    let hit = |t: &str| span(t).is_some_and(|(x, y)| to.is_none_or(|t| x <= t) && from.is_none_or(|f| y >= f));
    let n: i64 = p.at.iter().filter(|x| hit(&x.0)).map(|x| x.1).sum();
    let num = |v: i64| super::fmt::num(v as f64);
    if active(c) {
        format!("{} 日・{} 件", num((to.unwrap_or(b.end) - from.unwrap_or(a.start)).num_days() + 1), num(n))
    } else {
        format!("{} 〜 {}・{} 件", slash(&a.start.to_string()), slash(&b.end.to_string()), num(n))
    }
}

pub fn bin_text(b: &Bin, unit: Unit) -> String {
    match unit {
        Unit::Day => format!("{}/{}/{}", b.start.year(), b.start.month(), b.start.day()),
        Unit::Month => format!("{}/{}", b.start.year(), b.start.month()),
        Unit::Year => b.start.year().to_string(),
    }
}

/// 目盛り: 日の柱は月・月の柱は年・年の柱は 5 年ごとに区切る（名前と、柱の数）。
pub fn axis(bins: &[Bin], unit: Unit) -> Vec<(String, usize)> {
    let mut out: Vec<((i32, u32), usize)> = Vec::new();
    for b in bins {
        let k = match unit {
            Unit::Day => (b.start.year(), b.start.month()),
            Unit::Month => (b.start.year(), 0),
            Unit::Year => (b.start.year() / 5 * 5, 0),
        };
        match out.last_mut() {
            Some(l) if l.0 == k => l.1 += 1,
            _ => out.push((k, 1)),
        }
    }
    out.into_iter().map(|((y, m), n)| (if unit == Unit::Day { format!("{m}月") } else { y.to_string() }, n)).collect()
}

/// 字の大きさ（%）。70〜160 を 10 ずつ
pub const ZOOM: (i64, i64, i64) = (70, 160, 10);

pub fn zoom(m: &Value) -> i64 {
    m["zoom"].as_i64().filter(|z| (ZOOM.0..=ZOOM.1).contains(z)).unwrap_or(100)
}

pub fn keep_zoom(m: &Value, to: i64) -> Value {
    let mut m = if m.is_object() { m.clone() } else { json!({}) };
    m["zoom"] = json!(to.clamp(ZOOM.0, ZOOM.1));
    m
}

/// 読めた値（札ごと）。
#[derive(Clone, Debug)]
pub enum Got {
    /// 値と、多すぎて切ったか
    Values(Vec<Val>, bool),
    Time(Points),
    Bad(String),
}

pub fn values(d: &Value) -> Got {
    let one =
        |v: &Value| Val { value: s(v, "value").to_string(), count: v["count"].as_i64().unwrap_or(0), all: v["all"].as_i64().unwrap_or(0) };
    Got::Values(d["values"].as_array().into_iter().flatten().map(one).collect(), d["truncated"] == true)
}

/// 計算列の値。
pub fn made_values(c: &super::made::Combos) -> Got {
    Got::Values(c.vals.iter().map(|v| Val { value: v.value.clone(), count: v.count, all: v.all }).collect(), c.cut)
}

/// 「（すべて）」の印と数。
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct All {
    pub on: usize,
    pub of: usize,
}

pub fn all_of(c: &Value, seen: &[Val]) -> All {
    let sel = strs(&c["sel"]);
    All { on: seen.iter().filter(|v| sel.contains(&v.value)).count(), of: seen.len() }
}

/// 札 1 枚の見せる値。
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct CardVm {
    pub column: String,
    pub label: String,
    pub time: bool,
    /// 「2 選択」「期間」（絞っていなければ空）
    pub on: String,
    /// 値の行:「CR1|123」（選んでいれば *）
    pub rows: Vec<String>,
    pub all: String,
    /// 値の並び（既定なら空）・隠している 0 件の値の数
    pub order: String,
    pub zero: usize,
    /// 期間・その下の字・柱（字と件数。中なら *）・目盛り
    pub range: String,
    pub note: String,
    pub bars: Vec<String>,
    pub axis: Vec<String>,
    /// 値が無い・多すぎる・読めない
    pub say: String,
}

/// 開いている面の見せる値。
#[derive(Clone, Debug, serde::Serialize)]
pub struct Vm {
    pub place: &'static str,
    pub size: f32,
    pub zoom: i64,
    pub cards: Vec<CardVm>,
}

pub fn card_vm(c: &Value, label: &str, got: Option<&Got>, q: &str) -> CardVm {
    let mut vm = CardVm { column: s(c, "column").into(), label: label.into(), time: is_time(c), ..Default::default() };
    vm.on = match (active(c), vm.time) {
        (false, _) => String::new(),
        (_, true) => "期間".into(),
        _ => format!("{} 選択", strs(&c["sel"]).len()),
    };
    if !vm.time {
        vm.order = ORDERS
            .iter()
            .find(|o| !o.0.is_empty() && o.0 == s(c, "order"))
            .map_or("", |o| if o.0 == "manual" { "手で並べた順" } else { o.1 })
            .into();
    }
    match got {
        None => vm.say = "読み込み中…".into(),
        Some(Got::Bad(e)) => vm.say = e.clone(),
        Some(Got::Values(vals, more)) if !vm.time => {
            let (sel, here) = (strs(&c["sel"]), seen(c, vals, q));
            let a = all_of(c, &here);
            vm.all = match here.len() {
                0 | 1 => String::new(),
                _ if c["one"] == true => "1 つだけ".into(),
                _ => format!("{} / {}", a.on, a.of),
            };
            vm.rows =
                here.iter().map(|v| format!("{}|{}{}", shown(&v.value), v.count, if sel.contains(&v.value) { "*" } else { "" })).collect();
            vm.zero = if c["hide0"] == true { vals.iter().filter(|v| v.count == 0 && !sel.contains(&v.value)).count() } else { 0 };
            if vals.is_empty() {
                vm.say = "値がありません（ほかの絞り込みを外すと出ることがあります）".into();
            } else if here.is_empty() {
                vm.say = "当てはまる値がありません".into();
            } else if *more {
                vm.say = format!("値が多いため、先頭の {} 通りだけを並べています", vals.len());
            }
        }
        Some(Got::Time(p)) if vm.time => {
            let (unit, b) = bins(p);
            if b.is_empty() {
                vm.say = "日付と読める値がありません（ほかの絞り込みを外すと出ることがあります）".into();
                return vm;
            }
            let (lo, hi) = picked(c, &b);
            (vm.range, vm.note) = (time_text(c), time_note(c, p, &b));
            vm.bars = b
                .iter()
                .enumerate()
                .map(|(i, x)| format!("{}|{}{}", bin_text(x, unit), x.n, if (lo..=hi).contains(&i) { "*" } else { "" }))
                .collect();
            vm.axis = axis(&b, unit).into_iter().map(|a| a.0).collect();
            if p.bad > 0 {
                vm.say = format!("日付でない {} 件は、絞ると外れます", super::fmt::num(p.bad as f64));
            }
        }
        _ => {}
    }
    vm
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vals(v: &[(&str, i64)]) -> Vec<Val> {
        v.iter().map(|(t, n)| Val { value: t.to_string(), count: *n, all: n + 1 }).collect()
    }
    fn names(v: &[Val]) -> Vec<&str> {
        v.iter().map(|v| v.value.as_str()).collect()
    }

    #[test]
    fn values_line_up_as_the_card_says() {
        let v = vals(&[("A", 2), ("B", 9), ("C", 2), ("", 0)]);
        let by = |o: &str| ordered(&json!({"order": o, "manual": ["C", "", "A"]}), &v).into_iter().map(|v| v.value).collect::<Vec<_>>();
        assert_eq!(by(""), ["A", "B", "C", ""]);
        assert_eq!(by("count-desc"), ["B", "A", "C", ""]);
        assert_eq!(by("count-asc"), ["", "A", "C", "B"]);
        assert_eq!(by("value-desc"), ["C", "B", "A", ""]);
        assert_eq!(by("manual"), ["C", "", "A", "B"]);
        let mut c = json!({"column": "x", "sel": ["C", "A"]});
        set_order(&mut c, "manual", &v);
        let all = ordered(&c, &v);
        move_value(&mut c, &v, &all[..3], 2, 0);
        assert_eq!(strs(&c["manual"]), ["C", "A", "B", ""]);
        set_one(&mut c, true, &v);
        assert_eq!(c["sel"], json!(["C"]));
        set_order(&mut c, "", &v);
        assert!(c.get("manual").is_none() && c.get("order").is_none());
    }

    #[test]
    fn picking_all_works_on_what_is_in_sight() {
        let v = vals(&[("CR1", 3), ("CR2", 0), ("L-1", 5), ("", 1)]);
        let mut c = json!({"column": "x", "sel": ["L-1"], "hide0": true});
        assert_eq!(names(&seen(&c, &v, "")), ["CR1", "L-1", ""]);
        assert_eq!(names(&seen(&c, &v, "空")), [""]);
        let cr = seen(&c, &v, "cr");
        toggle_all(&mut c, &cr);
        assert_eq!(c["sel"], json!(["L-1", "CR1"]));
        toggle_all(&mut c, &cr);
        assert_eq!(c["sel"], json!(["L-1"]));
        toggle(&mut c, "CR2");
        assert_eq!(names(&seen(&c, &v, "")), ["CR1", "CR2", "L-1", ""], "選んだ 0 件の値は隠さない");
        c["one"] = json!(true);
        toggle(&mut c, "");
        assert_eq!((c["sel"].clone(), words(&c)), (json!([""]), BLANK.to_string()));
        toggle(&mut c, "");
        assert!(!active(&c));
        assert_eq!(words(&json!({"sel": ["a", "b", "c", "d", "e"]})), "a・b・c ほか 2");
    }

    #[test]
    fn a_card_becomes_a_filter_and_the_memo_keeps_what_it_does_not_know() {
        let cs = [
            json!({"column": "設備", "sel": ["CR1", ""], "key": ""}),
            json!({"column": "日", "kind": "time", "sel": [], "from": "2026-01-02"}),
            json!({"column": "式", "sel": ["x"], "note": 1}),
            json!({"column": "板厚", "sel": []}),
        ];
        let fs = filters(&cs, "", |c| c != "式");
        assert_eq!(
            fs,
            [
                json!({"column": "設備", "op": "in", "value": "[\"CR1\",\"\"]"}),
                json!({"column": "日", "op": "date_range", "value": "2026-01-02.."})
            ]
        );
        assert_eq!(filters(&cs, "設備", |c| c != "式").len(), 1);
        let keys: Vec<String> = ["設備", "日", "板厚"].map(String::from).to_vec();
        let order: Vec<String> = move_card(&cs, &keys, 2, 0).iter().map(|c| s(c, "column").to_string()).collect();
        assert_eq!(order, ["板厚", "設備", "式", "日"], "出ていない札はその場所のまま");
        let memo = json!({"open": true, "zoom": 120, "place": "top", "height": 9, "tables": {"別": [1]}});
        let shut = keep_open(&memo, "異常", false);
        assert!(open(&memo, "異常") && !open(&shut, "異常") && open(&shut, "src:wip:仕掛"), "開き閉じは元ごと");
        assert_eq!((size(&memo), size(&keep_size(&memo, 9999.)), size(&keep_place(&memo, "right"))), (HEIGHT.0, HEIGHT.2, WIDTH.0));
        let m = keep_cards(&memo, "仕掛", cs.to_vec());
        assert_eq!((m["zoom"].clone(), m["tables"]["別"].clone(), cards(&m, "仕掛").len()), (json!(120), json!([1]), 4));
        assert!(keep_cards(&m, "仕掛", Vec::new())["tables"].get("仕掛").is_none());
    }

    #[test]
    fn the_period_snaps_to_the_bars() {
        let p = points(
            &json!({"values": [{"value": "", "count": 4}, {"value": "2026-01-30", "count": 2}, {"value": "2026-02-02", "count": 3}, {"value": "abc", "count": 5}]}),
            true,
        );
        assert_eq!(p.bad, 5);
        let (unit, b) = bins(&p);
        assert_eq!((unit, b.iter().map(|b| b.n).collect::<Vec<_>>()), (Unit::Day, vec![2, 0, 0, 3]));
        assert_eq!(axis(&b, unit), [("1月".to_string(), 2), ("2月".to_string(), 2)]);
        let mut c = new_card("日", "", true);
        assert_eq!(time_note(&c, &p, &b), "2026/01/30 〜 2026/02/02・5 件");
        assert!(press_bin(&mut c, &b, 1, false));
        assert_eq!((time_text(&c), time_note(&c, &p, &b)), ("2026/01/31 〜 2026/01/31".into(), "1 日・0 件".into()));
        press_bin(&mut c, &b, 3, true);
        assert_eq!((picked(&c, &b), time_text(&c).as_str()), ((1, 3), "2026/01/31 から"), "端まで広げた側は限らない");
        set_dates(&mut c, "2026-02-01", "2026-01-31");
        assert_eq!(time_text(&c), "2026/01/31 〜 2026/02/01");
        set_dates(&mut c, "", "2026-01-30");
        press_bin(&mut c, &b, 0, false);
        assert!(!active(&c), "それだけを選んでいる柱をもう一度押すと全期間");
        let (unit, b) = bins(&Points { daily: false, at: vec![("2025-11".into(), 1), ("2026-02".into(), 2)], bad: 0 });
        assert_eq!((unit, b.len(), b[3].end.to_string().as_str()), (Unit::Month, 4, "2026-02-28"));
        assert_eq!(bins(&Points { daily: true, at: vec![("2010-05-01".into(), 1), ("2026-02-01".into(), 2)], bad: 0 }).1.len(), 17);
    }

    #[test]
    fn the_top_pane_fits_what_it_holds() {
        let m = json!({"place": "top"});
        let of = |all: f32| move |cap: Option<f32>| cap.map_or(all, |c| all.min(c));
        assert_eq!(
            [(330., 900.), (330., 510.), (330., 480.), (90., 900.)].map(|(a, r)| top_high(&m, of(a), r).round()),
            [330., 330., 278., 140.]
        );
        let kept = keep_size(&m, 200.);
        assert_eq!((top_high(&kept, of(330.), 900.), top_high(&free_size(&kept), of(330.), 900.)), (200., 330.), "引いて決めた高さが勝つ");
        // 行の送りと同じ高さにする（足りないと、数 px だけ送れて 1 行目の上が欠ける）
        assert_eq!((rows_high(8, None), rows_high(8, Some(400.)), rows_high(40, None)), (8. * STEP, 8. * STEP, 12. * STEP));
        let cut = rows_high(8, Some(150.));
        assert_eq!(rows_high(8, Some(cut)), cut, "切りのよい高さをもう一度渡しても、行が減らない");
        assert!(cut <= 150. && (cut % STEP - ROW * 0.55).abs() < 0.01, "続きのある所は、行の途中で切れて見える");
    }
}
