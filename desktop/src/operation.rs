//! 設備の稼働（版 3.63.0。前の版と同じ答え）: 作業実績の作業開始・作業終了から、設備ごとの稼働の区間（ガントチャート）・
//! 勤務時間・稼働率と、品種ごとの ABC 分析・換算係数・全設備のリードタイム・基準の期間での換算を数える。
//! 数は前の版と同じく整数と小数を分けて持つ（空の和は 0・round(整数) は整数）。和は前の版と同じ足し方（Python 3.13 の sum の足し方。aggregate::N::sum。小数だけの和は aggregate::py_sum）。
//! 答えが同じことは desktop/tests/ops_parity.rs（← 焼いた表 desktop/tests/baked（前の版の答え合わせ役 ops））と dash_parity.rs の稼働の組で確かめる。

use crate::aggregate::{py_round, py_sum, N};
use crate::formula::{Calc, Tables};
use crate::lotlist::{self, qi, Exprs};
use crate::pivot::{self, Fail, Part};
use crate::pyfmt::{self, Py};
use crate::worksum::{self, hm, Clock, Own, Segment};
use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::Arc;

pub const MAX_HOURS: i64 = 168;
pub const MAX_OPS: usize = 1500;
pub const MAX_DAYS: i64 = 62;
const MAX_ROWS: i64 = 400_000;
pub const QTYS: &[&str] = &["lots", "time"];
pub const LEAD_AROUND_DAYS: i64 = 62;
pub const KEY_SEP: &str = "／";
/// ロットの流れのキーの値をつなぐ字（版 3.153.0。値に出ない制御文字 US。KEY_SEP「／」でつなぐと、値の中の「／」で別のロットが同じ字になる）
pub const LOT_SEP: &str = "\u{1f}";

/// ロットの流れのキーの 1 つの値をそろえる（版 3.153.0）: NFKC・大文字・前後の空白を外す（全角と半角・大文字と小文字の書き分けを同じロットに）、
/// 整数の値の小数点以下の 0 を外す（数の列の 107.0 と字の列の 107 を同じロットに）
pub fn lot_part(s: &str) -> String {
    let k = crate::access::py_key(s);
    match k.split_once('.') {
        Some((i, f)) if !f.is_empty() && f.bytes().all(|b| b == b'0') && is_int(i) => i.to_string(),
        _ => k,
    }
}

fn is_int(s: &str) -> bool {
    let d = s.strip_prefix('-').unwrap_or(s);
    !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())
}
const MAX_CLS: usize = 4;
const END_CANDIDATES: &[&str] = &["BOX実績_作業終了_日付"];
const SERIAL_RANGE: (f64, f64) = (20000.0, 80000.0);

type R<T> = Result<T, Fail>;

/// 行が多すぎるときの直し方（流れの列〈flow.rs〉は条件で絞れないので、この文を外して自分の直し方を言う）
pub const NARROW: &str = "期間・条件で絞ってください。";

/// 当たる行が上限（MAX_ROWS）を超えたときの誤りの文（試験 read_capped が、集計の文と並べて文字を固定する）
pub fn too_many_text(n: i64) -> String {
    format!("当たる行が多すぎます（{} 行。{} 行まで）。{NARROW}", pivot::commas_pub(n), pivot::commas_pub(MAX_ROWS))
}

fn invalid<T>(m: impl Into<String>) -> R<T> {
    Err(Fail::Invalid(m.into()))
}

fn iso(t: NaiveDateTime) -> String {
    t.format("%Y-%m-%d %H:%M:%S").to_string()
}

fn day0(d: NaiveDate) -> NaiveDateTime {
    d.and_time(NaiveTime::MIN)
}

fn ymd(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn date_of(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()
}

fn mins(a: NaiveDateTime, b: NaiveDateTime) -> f64 {
    (b - a).num_seconds() as f64 / 60.0
}

/// 作業終了の列
pub fn end_column(cs: &[String], preferred: &str, start: &str) -> String {
    if !preferred.is_empty() && cs.iter().any(|c| c == preferred) {
        return preferred.into();
    }
    for c in END_CANDIDATES {
        if cs.iter().any(|x| x == c) {
            return c.to_string();
        }
    }
    if start.contains("開始") {
        let alt = start.replace("開始", "終了");
        if cs.contains(&alt) {
            return alt;
        }
    }
    cs.iter().find(|c| c.contains("作業終了") && (c.contains("日付") || c.contains("日時"))).cloned().unwrap_or_default()
}

/// 'YYYY-MM-DD HH:MM[:SS]' → 日時（時刻の無い日付・読めない字は None）
pub fn dt_of(stamp: &str) -> Option<NaiveDateTime> {
    // 速い道（版 3.169.0）: 'YYYY-MM-DD HH:MM:SS' の ASCII の字は字を切らずに作る。作れない値（秒 60〈chrono の %S は閏秒として受ける〉・無い日）は下の道へ
    if let Some(pyfmt::Stamp { y, m, d, hms: Some((h, mi, s)) }) = pyfmt::Stamp::parse(stamp) {
        if let Some(t) = NaiveDate::from_ymd_opt(y as i32, m, d).and_then(|x| x.and_hms_opt(h, mi, s)) {
            return Some(t);
        }
    }
    if stamp.chars().count() < 16 {
        return None;
    }
    NaiveDateTime::parse_from_str(stamp, "%Y-%m-%d %H:%M:%S").or_else(|_| NaiveDateTime::parse_from_str(stamp, "%Y-%m-%d %H:%M")).ok()
}

// ------------------------------------------------------------------ 勤務時間（直の時間帯）
/// 作業日 first〜last の勤務時間 → [(始め, 終わり, 区分の名前, 作業日)]
pub fn shift_windows(segments: &[Segment], first: &str, last: &str, basis: &str) -> Vec<(NaiveDateTime, NaiveDateTime, String, String)> {
    let clock = Clock::new(segments.to_vec());
    let (Some(lo), Some(hi)) = (date_of(first), date_of(last)) else { return vec![] };
    let mut out = vec![];
    let mut d = lo - Duration::days(1);
    while d <= hi + Duration::days(1) {
        let base = day0(d);
        for seg in segments {
            let (s, e) = (hm(&seg.start).unwrap_or(0) as i64, hm(&seg.end).unwrap_or(0) as i64);
            let a = base + Duration::minutes(s);
            let b = base + Duration::minutes(if e > s { e } else { e + 24 * 60 });
            let next = base + Duration::days(1);
            let pieces = if e > s { vec![(a, b)] } else { vec![(a, next), (next, b)] };
            for (x, y) in pieces {
                if x >= y {
                    continue;
                }
                let (day, _) = clock.place(&iso(x), basis);
                if first <= day.as_str() && day.as_str() <= last {
                    out.push((x, y, seg.name.clone(), day));
                }
            }
        }
        d += Duration::days(1);
    }
    out.sort_by_key(|w| w.0);
    out
}

/// 作業日 first〜last の区切り → [(始め, 終わり, 作業日)]
pub fn work_days(segments: &[Segment], first: &str, last: &str, basis: &str) -> Vec<(NaiveDateTime, NaiveDateTime, String)> {
    let clock = Clock::new(segments.to_vec());
    let (Some(lo), Some(hi)) = (date_of(first), date_of(last)) else { return vec![] };
    let mut marks: Vec<i64> = vec![0];
    if !segments.is_empty() && basis == "work" {
        for s in segments {
            marks.push(hm(&s.start).unwrap_or(0) as i64);
            marks.push(hm(&s.end).unwrap_or(0) as i64);
        }
    }
    marks.sort();
    marks.dedup();
    let begin = |d: NaiveDate| -> NaiveDateTime {
        for c in [d - Duration::days(1), d, d + Duration::days(1)] {
            for m in &marks {
                let t = day0(c) + Duration::minutes(*m);
                if clock.place(&iso(t), basis).0 == ymd(d) {
                    return t;
                }
            }
        }
        day0(d)
    };
    let (mut out, mut d) = (vec![], lo);
    while d <= hi {
        out.push((begin(d), begin(d + Duration::days(1)), ymd(d)));
        d += Duration::days(1);
    }
    out
}

/// 区間を重ねる
fn merge(mut spans: Vec<(NaiveDateTime, NaiveDateTime)>) -> Vec<(NaiveDateTime, NaiveDateTime)> {
    spans.sort();
    let mut out: Vec<(NaiveDateTime, NaiveDateTime)> = vec![];
    for (a, b) in spans {
        match out.last_mut() {
            Some(l) if a <= l.1 => {
                if b > l.1 {
                    l.1 = b;
                }
            }
            _ => out.push((a, b)),
        }
    }
    out
}

fn overlap_minutes(spans: &[(NaiveDateTime, NaiveDateTime)], a: NaiveDateTime, b: NaiveDateTime) -> f64 {
    let mut t = 0.0;
    for (x, y) in spans {
        let (lo, hi) = ((*x).max(a), (*y).min(b));
        if hi > lo {
            t += mins(lo, hi);
        }
    }
    t
}

/// 作業と勤務時間 → 稼働率の答え
fn utilization(
    ops: &[Op],
    windows: &[(NaiveDateTime, NaiveDateTime, String, String)],
    clip: Option<(NaiveDateTime, NaiveDateTime)>,
) -> Map<String, Value> {
    let mut spans = merge(ops.iter().filter_map(|o| Some((o.start?, o.end?))).collect());
    if let Some((c0, c1)) = clip {
        spans = spans.into_iter().filter(|(a, b)| *b > c0 && *a < c1).map(|(a, b)| (a.max(c0), b.min(c1))).collect();
    }
    let shift_min = N::sum(windows.iter().map(|(a, b, _, _)| N::F(mins(*a, *b))));
    let mut by: Vec<((String, String), f64, f64)> = vec![];
    for (a, b, name, day) in windows {
        let k = (day.clone(), name.clone());
        let i = match by.iter().position(|x| x.0 == k) {
            Some(i) => i,
            None => {
                by.push((k, 0.0, 0.0));
                by.len() - 1
            }
        };
        by[i].1 += mins(*a, *b);
        by[i].2 += overlap_minutes(&spans, *a, *b);
    }
    let busy = N::sum(by.iter().map(|x| N::F(x.2)));
    let total = N::sum(spans.iter().map(|(a, b)| N::F(mins(*a, *b))));
    let rows: Vec<Value> = by
        .iter()
        .map(|((day, shift), m, b)| {
            json!({"day": day, "shift": shift, "min": py_round(*m, 2), "busy": py_round(*b, 2),
                   "rate": if *m != 0.0 { json!(py_round(b / m, 4)) } else { Value::Null }})
        })
        .collect();
    let outside = (total.f() - busy.f()).max(0.0);
    let mut out = Map::new();
    out.insert("shiftMin".into(), shift_min.round(2).json());
    out.insert("busyMin".into(), busy.round(2).json());
    out.insert("outsideMin".into(), json!(py_round(outside, 2)));
    out.insert("rate".into(), if shift_min.f() != 0.0 { json!(py_round(busy.f() / shift_min.f(), 4)) } else { Value::Null });
    out.insert("byShift".into(), json!(rows));
    out
}

// ------------------------------------------------------------------ 作業を読む
/// 作業 1 本（read_ops が読んだ作業の 1 つ）
#[derive(Debug, Clone)]
pub struct Op {
    pub start: Option<NaiveDateTime>,
    pub end: Option<NaiveDateTime>,
    pub n: i64,
    /// 列の値（最初の行の値）と数の和（数でない値は足さない）。並びは Read::cols（設備ごとに違う。col_at で引く。版 3.170.0: 作業ごとの
    /// 列の名前の表をやめた。大きい作業実績で作業 1 本ずつ表を作り・写し・捨てる所が ABC の時間の半分を超えていた）
    pub values: Vec<Own>,
    pub nums: Vec<f64>,
    pub why: String,
    pub carry: bool,
    pub after: bool,
    pub running: bool,
    /// ロット番号 → その行の列の値（入った順）
    pub lots: Vec<(String, HashMap<String, Own>)>,
    pub steps: i64,
    /// 作業の行の番号と、その行のロット（lots の番号。ロットにできない行は NO_LOT）。ReadArgs::rowids のときだけ（版 3.171.0。流れの列: flow.rs）
    pub rids: Vec<(i64, u32)>,
}

/// Op::rids の「ロットにできない行」
pub const NO_LOT: u32 = u32::MAX;

/// 1 設備を読んだ答え（read_ops の答え）
pub struct Read {
    pub ops: Vec<Op>,
    pub start: String,
    pub end: String,
    pub range: Option<(String, String)>,
    pub lot: String,
    /// 作業の values・nums の列の名前の並び（読んだ列。設備ごとに違う）
    pub cols: Vec<String>,
}

/// 読んだ行の番号（整数。読めなければ -1）
fn row_id(v: &Own) -> i64 {
    match v.py() {
        Py::Int(i) => i,
        _ => -1,
    }
}

/// 列の名前 → Read::cols の番号
pub fn col_at(cols: &[String], name: &str) -> Option<usize> {
    cols.iter().position(|x| x == name)
}

/// 読む引数（read_ops の引数）
pub struct ReadArgs<'a> {
    pub search: &'a str,
    pub filters: &'a str,
    pub today: NaiveDate,
    pub calc: Option<&'a Calc>,
    pub conv: &'a Arc<Tables>,
    pub period: Option<&'a Value>,
    pub now: NaiveDateTime,
    pub end: &'a str,
    pub start: &'a str,
    pub cols: Vec<String>,
    pub reach: bool,
    pub lots: bool,
    /// ロットを見分けるキーの列（版 3.153.0。ロットの流れのガント）。空なら設備ごとのロット番号の列 1 つ（前と同じ）。
    /// 値を lot_part でそろえ、LOT_SEP でつないだ字を 1 本のロットにする（鋳造番号 × ロット番号 など）。どれかが空の行はロットにしない
    pub keys: Vec<String>,
    pub around: i64,
    /// 行の番号も読む（版 3.171.0。流れの列〈flow.rs〉が、作業の工程の値を元の行へ戻す）。行の番号の無い表（WITHOUT ROWID・ビュー）は読めない
    pub rowids: bool,
}

/// 日時を読む列の順。only … 組む所で選んだ列（版 3.73.0）: その列だけで読み、名前の似たほかの列へ移らない
fn stamp_columns(cs: &[String], first: &str, word: &str, only: bool) -> Vec<(String, String)> {
    let mut names: Vec<String> = vec![];
    for c in std::iter::once(first.to_string()).chain(
        cs.iter().filter(|c| !only && *c != first && c.contains(word) && ["日付", "日時", "時分秒"].iter().any(|k| c.contains(k))).cloned(),
    ) {
        if !c.is_empty() && !names.contains(&c) {
            names.push(c);
        }
    }
    names.into_iter().map(|c| (c.clone(), worksum::time_column(cs, &c))).collect()
}

/// 日時の数（1899/12/30 からの日数）→ 日時の字
fn serial(v: &Py) -> Option<String> {
    let f = match *v {
        Py::Int(i) => i as f64,
        Py::Float(f) => f,
        Py::Text(t) => {
            let f = pyfmt::py_float(t).ok()?;
            if !t.contains('.') {
                return None;
            }
            f
        }
        _ => return None,
    };
    if !(SERIAL_RANGE.0 <= f && f < SERIAL_RANGE.1) {
        return None;
    }
    let secs = (f * 86400.0).round_ties_even() as i64;
    Some(iso(day0(NaiveDate::from_ymd_opt(1899, 12, 30)?) + Duration::seconds(secs)))
}

fn blank(v: &Py) -> bool {
    match *v {
        Py::None => true,
        Py::Text(t) => pyfmt::strip(t).is_empty(),
        _ => false,
    }
}

/// 値 1 つが作業の時刻（日付と時刻）として読めるか（read_stamp と同じ読み方。時刻が別の列にある形は数えない。版 3.162.0: 組む所の
/// 作業開始・終了の列の候補を、列の名前ではなく値で決める）。整数は年月日時分秒の 14 桁だけ（1899/12/30 からの日数の整数は時刻の無い日なので数えない）
pub fn stamp_value(v: &Py) -> bool {
    if let Py::Int(i) = *v {
        if !(10_000_000_000_000..100_000_000_000_000).contains(&i) {
            return false;
        }
    }
    read_stamp(&[(*v, Py::None)]).0.is_some()
}

/// 列の組の値 → (日時, 日付だけの字, 読めなかった訳)
fn read_stamp(vals: &[(Py, Py)]) -> (Option<NaiveDateTime>, String, &'static str) {
    let (mut day, mut why) = (String::new(), "blank");
    for (v, t) in vals {
        if blank(v) {
            continue;
        }
        let texty = matches!(v, Py::Text(_));
        let mut stamp = if texty || t.truthy() { pyfmt::to_datetime(v, t) } else { serial(v).or_else(|| pyfmt::to_datetime(v, t)) };
        if let (Some(s), Py::Text(tx)) = (&stamp, v) {
            if char_len(s) == 10 && tx.contains('.') {
                stamp = serial(v).or(stamp);
            }
        }
        let s = stamp.unwrap_or_default();
        if let Some(d) = dt_of(&s) {
            let day = if s.is_ascii() { s.get(..10).unwrap_or(&s).to_string() } else { s.chars().take(10).collect() };
            return (Some(d), day, "");
        }
        if !s.is_empty() {
            if day.is_empty() {
                day = s;
            }
            why = "notime";
        } else if why == "blank" {
            why = "unread";
        }
    }
    (None, day, why)
}

/// 字の数（ASCII ならバイトの数。速い道の答えはいつも ASCII。版 3.169.0）
fn char_len(s: &str) -> usize {
    if s.is_ascii() {
        s.len()
    } else {
        s.chars().count()
    }
}

fn why_rank(w: &str) -> i32 {
    match w {
        "blank" => 1,
        "unread" => 2,
        "notime" => 3,
        _ => 0,
    }
}

fn py_float_of(v: &Own) -> Option<f64> {
    match v {
        Own::Int(i) => Some(*i as f64),
        Own::Float(f) => Some(*f),
        Own::Text(t) => pyfmt::py_float(t).ok(),
        Own::Blob(b) => std::str::from_utf8(b).ok().and_then(|t| pyfmt::py_float(t).ok()),
        Own::None => None,
    }
}

/// 1 設備のファイル → 作業の並び
pub fn read_ops(part: &Part, a: &ReadArgs) -> R<Read> {
    #[cfg(any(test, feature = "testing"))]
    crate::slow::wait("ops", &part.name); // 試験と撮る道具だけ（版 3.118.3。src/slow.rs の ops）
    let down = |e: String| Fail::Down(e);
    let (clock, basis) = match &part.work {
        Some(w) => (w.clock.clone(), w.basis.clone()),
        None => (Clock::new(vec![]), "work".to_string()),
    };
    let back = Duration::hours(MAX_HOURS) + Duration::days(1);
    let c = lotlist::connect_ro(&part.path).map_err(down)?;
    let names = lotlist::tables(&c).map_err(down)?;
    let t =
        if names.contains(&part.table) { part.table.clone() } else { lotlist::pick_table(&names, &part.preferred_table, part.candidates) };
    if t.is_empty() {
        return invalid("表が 1 つもありません。");
    }
    let raw = lotlist::dedup(&lotlist::raw_columns(&c, &t).map_err(down)?);
    let mine = a.calc.and_then(|x| x.for_part(&part.name)); // その設備の式（版 3.74.0）
    let (exprs, calcs, broken) = pivot::calc_exprs_pub(&c, mine.as_ref(), &raw, a.conv)?;
    let mut cs = raw.clone();
    cs.extend(calcs.iter().filter(|x| exprs.contains_key(*x) && !raw.contains(x)).cloned());
    for (chosen, word) in [(a.start, "作業開始"), (a.end, "作業終了")] {
        if !chosen.is_empty() && broken.iter().any(|x| x == chosen) {
            // 選んだ計算列の式が読めない: ほかの列で数えたふりをしない（版 3.73.0）
            return invalid(format!("{word}に選んだ計算列「{chosen}」の式が読めません（一覧の「表示列」で式を直してください）。"));
        }
    }
    let picked = |x: &str| !x.is_empty() && cs.iter().any(|c| c == x);
    let (picked_s, picked_e) = (picked(a.start), picked(a.end));
    let start =
        worksum::start_column(&cs, if a.start.is_empty() { part.work.as_ref().map(|w| w.start.as_str()).unwrap_or("") } else { a.start });
    if start.is_empty() {
        return invalid("作業開始の列がありません（作業実績だけで使えます。組む所の「作業開始」で選んでください）。");
    }
    let stop = end_column(&cs, a.end, &start);
    if stop.is_empty() {
        return invalid("作業終了の列が見つかりません（組む所の「作業終了の列」で選んでください）。");
    }
    let (s_cols, e_cols) = (stamp_columns(&cs, &start, "作業開始", picked_s), stamp_columns(&cs, &stop, "作業終了", picked_e));
    let lot = lotlist::lot_column(&cs, part.lot_col.as_deref());
    if a.lots {
        let lost: Vec<&str> = a.keys.iter().filter(|k| !cs.contains(k)).map(String::as_str).collect();
        if !lost.is_empty() {
            return invalid(format!("キーの列「{}」がありません（この設備の作業実績に無い列です）。", lost.join("」「")));
        }
    }
    // ロットを見分ける列: 選んだキーの列（組み合わせ）か、無ければロット番号の列 1 つ（前と同じ）
    let key_cols: Vec<String> = if !a.lots {
        vec![]
    } else if a.keys.is_empty() {
        [lot.clone()].into_iter().filter(|x| !x.is_empty()).collect()
    } else {
        a.keys.clone()
    };
    let mut want: Vec<String> = vec![];
    for x in a.cols.iter().chain(std::iter::once(&lot)).chain(key_cols.iter()) {
        if !x.is_empty() && cs.contains(x) && !want.contains(x) {
            want.push(x.clone());
        }
    }
    let bad: Vec<&String> = want.iter().filter(|x| broken.contains(x)).collect();
    if !bad.is_empty() {
        return invalid(format!(
            "計算列「{}」の式が読めません（一覧の「表示列」で式を直してください）。",
            bad.iter().map(|x| x.as_str()).collect::<Vec<_>>().join("」「")
        ));
    }
    let (mut where_parts, mut params) = lotlist::search_filter_where(&c, &t, &raw, a.search, a.filters, a.today, &exprs).map_err(down)?;
    let plain = where_parts.is_empty(); // 検索・フィルタが無い（あとから足す期間の先絞りだけ）。列の写しを使える条件の 1 つ（版 3.152.0）
    let mut bounds: Option<(String, String)> = None;
    let mut bounds_col = String::new();
    let mut span: Option<(String, String)> = None;
    let period = match a.period {
        Some(p) => pivot::clean_period(Some(p))?,
        None => None,
    };
    if let Some(p) = &period {
        let now_s = iso(a.now);
        let day = if p.column == "@workday" { clock.place(&now_s, &basis).0 } else { ymd(a.now.date()) };
        let sp = pivot::period_range(p, if day.is_empty() { &now_s[..10] } else { &day })?;
        let pcol = if p.column == "@workday" { start.clone() } else { p.column.clone() };
        if !cs.contains(&pcol) {
            return invalid(format!("期間で絞る列「{pcol}」がありません。"));
        }
        if raw.contains(&pcol) {
            let d0 = date_of(&sp.0).unwrap_or(a.today);
            let lo = if a.reach || a.around > 0 {
                ymd(d0 - if a.around > 0 { Duration::days(a.around) } else { Duration::days(back.num_days()) })
            } else {
                sp.0.clone()
            };
            let hi = if a.around > 0 { ymd(date_of(&sp.1).unwrap_or(a.today) + Duration::days(a.around)) } else { sp.1.clone() };
            bounds = pivot::period_bounds_pub(Some(&(lo.clone(), hi.clone())));
            bounds_col = pcol.clone();
            if let Some((w, wp)) = pivot::period_prefilter_pub(&pcol, Some(&(lo, hi))) {
                where_parts.push(w);
                params.extend(wp);
            }
        }
        span = Some(sp);
    }
    let wh = if where_parts.is_empty() { String::new() } else { format!(" WHERE {}", where_parts.join(" AND ")) };
    let pc = match &period {
        Some(p) if p.column != "@workday" && p.column != start => p.column.clone(),
        _ => String::new(),
    };
    let mut sel: Vec<String> = vec![];
    for (x, y) in s_cols.iter().chain(e_cols.iter()) {
        sel.push(x.clone());
        sel.push(y.clone());
    }
    sel.extend(want.iter().cloned());
    if !pc.is_empty() {
        sel.push(pc.clone());
    }
    let sql_of = |x: &String| if x.is_empty() { "NULL".to_string() } else { exprs_get(&exprs, x).unwrap_or_else(|| qi(x)) };
    let mut sel_sql = sel.iter().map(sql_of).collect::<Vec<_>>().join(", ");
    // 行の番号（流れの列）: 選ぶ列の最後に置く（列の写しは行の番号を持たないので使わない）
    if a.rowids {
        match lotlist::rowid_name(&c, &t, &raw) {
            Some(r) => sel_sql = format!("{sel_sql}, {r}"),
            None => {
                return invalid("行の番号が無い表（WITHOUT ROWID の表・ビュー）なので、流れの列（滞留・作業時間など）を数えられません。")
            }
        }
    }
    // 列の写し（colcache.rs）: 検索・フィルタ・計算列が無く、選ぶ列がどれも元の列（空の名は NULL の置き場）のとき
    let cols: Vec<Option<String>> = sel.iter().map(|x| (!x.is_empty()).then(|| x.clone())).collect();
    let usable = !a.rowids && crate::colcache::usable(plain, &cols, |x| exprs_get(&exprs, x).is_some());
    let ask = usable.then(|| crate::colcache::Ask {
        path: &part.path,
        table: &t,
        cols: &cols,
        period: bounds.as_ref().map(|(lo, hi)| (bounds_col.as_str(), lo.as_str(), hi.as_str())),
    });
    let q = pivot::Select { table: &t, sel: &sel_sql, wh: &wh, params: &params };
    let rid_at = sel.len(); // 行の番号の位置（a.rowids のとき）
    let rows: Vec<Vec<Own>> = pivot::read_rows_capped(&c, &q, MAX_ROWS, too_many_text, ask.as_ref())?;
    let (ns, ne) = (s_cols.len() * 2, e_cols.len() * 2);
    // 日時の列の組の値（行ごとに器を使い回す。版 3.170.0）
    fn pairs<'r>(buf: &mut Vec<(Py<'r>, Py<'r>)>, row: &'r [Own], at: usize, k: usize) {
        buf.clear();
        buf.extend((0..k).map(|i| (row[at + 2 * i].py(), row[at + 2 * i + 1].py())));
    }
    let lo_carry = match &span {
        Some(sp) if a.reach || a.around > 0 => {
            ymd(date_of(&sp.0).unwrap() - if a.around > 0 { Duration::days(a.around) } else { Duration::days(back.num_days()) })
        }
        _ => String::new(),
    };
    let hi_after = match &span {
        Some(sp) if a.around > 0 => ymd(date_of(&sp.1).unwrap() + Duration::days(a.around)),
        _ => String::new(),
    };
    let mut ops: Vec<Op> = vec![];
    // 作業の鍵（作業開始の日時の字・読めなければ work_key の字・空なら '#n'）→ 作業の番号。鍵は字と 1 対 1 の数（版 3.170.0）
    let mut at: HashMap<worksum::LotKey, usize> = HashMap::new();
    let mut last_any: Option<NaiveDateTime> = None;
    let (mut sv, mut ev) = (Vec::with_capacity(s_cols.len()), Vec::with_capacity(e_cols.len()));
    for row in &rows {
        pairs(&mut sv, row, 0, s_cols.len());
        let (s_dt, s_day, _) = read_stamp(&sv);
        // 作業日で期間を見るときだけ日時の字を作る
        let stamp = if span.is_some() && pc.is_empty() { s_dt.map(iso).unwrap_or(s_day) } else { String::new() };
        if let Some(s) = s_dt {
            if last_any.is_none_or(|l| s > l) {
                last_any = Some(s);
            }
        }
        let (mut carry, mut after) = (false, false);
        if let Some(sp) = &span {
            let day = if !pc.is_empty() {
                pyfmt::to_datetime(&row[ns + ne + want.len()].py(), &Py::None).unwrap_or_default().chars().take(10).collect::<String>()
            } else if stamp.is_empty() {
                String::new()
            } else {
                clock.place(&stamp, &basis).0
            };
            if day.is_empty() {
                continue;
            }
            if !(sp.0 <= day && day <= sp.1) {
                if (a.reach || a.around > 0) && lo_carry <= day && day < sp.0 && s_dt.is_some() {
                    carry = true;
                } else if a.around > 0 && sp.1 < day && day <= hi_after && s_dt.is_some() {
                    after = true;
                } else {
                    continue;
                }
            }
        }
        let k = match s_dt {
            Some(t) => worksum::LotKey::at(t),
            None => match worksum::work_key(&row[0].py(), &row[1].py()) {
                k if k.is_empty() => worksum::LotKey::Text(format!("#{}", ops.len())),
                k => worksum::LotKey::of(k),
            },
        };
        let i = match at.get(&k) {
            Some(i) => *i,
            None => {
                ops.push(Op {
                    start: s_dt,
                    end: None,
                    n: 0,
                    values: row[ns + ne..ns + ne + want.len()].to_vec(),
                    nums: vec![0.0; want.len()],
                    why: if s_dt.is_some() { String::new() } else { "nostart".into() },
                    carry,
                    after,
                    running: false,
                    lots: vec![],
                    steps: 0,
                    rids: vec![],
                });
                at.insert(k, ops.len() - 1);
                ops.len() - 1
            }
        };
        let o = &mut ops[i];
        o.n += 1;
        pairs(&mut ev, row, ns, e_cols.len());
        let (mut e, _, why) = read_stamp(&ev);
        if let (Some(ee), Some(ss)) = (e, o.start) {
            if ee < ss && ee.date() == ss.date() {
                e = Some(ee + Duration::days(1));
            }
        }
        if e.is_some() && (o.end.is_none() || e > o.end) {
            o.end = e;
        } else if e.is_none() && o.end.is_none() && why_rank(why) > why_rank(&o.why) {
            o.why = why.into();
        }
        if !key_cols.is_empty() {
            // 選んだキーの列（ロットの流れ）は値をそろえて LOT_SEP でつなぐ。ロット番号の列 1 つ（前の形）はそのまま
            let part_of = |k: &String| {
                let lv = &row[ns + ne + want.iter().position(|x| x == k).unwrap_or(0)];
                match (lv.py().truthy(), a.keys.is_empty()) {
                    (false, _) => String::new(),
                    (true, true) => pyfmt::strip(&lv.py().py_str()).to_string(),
                    (true, false) => lot_part(&lv.py().py_str()),
                }
            };
            let parts: Vec<String> = key_cols.iter().map(part_of).collect();
            let ln = if parts.iter().any(String::is_empty) { String::new() } else { parts.join(LOT_SEP) };
            let mut li = NO_LOT;
            if !ln.is_empty() {
                li = match o.lots.iter().position(|(x, _)| *x == ln) {
                    Some(j) => j as u32,
                    None => {
                        let vals = want.iter().enumerate().map(|(j, col)| (col.clone(), row[ns + ne + j].clone())).collect();
                        o.lots.push((ln, vals));
                        (o.lots.len() - 1) as u32
                    }
                };
            }
            if a.rowids {
                o.rids.push((row_id(&row[rid_at]), li));
            }
        } else if a.rowids {
            o.rids.push((row_id(&row[rid_at]), NO_LOT));
        }
        for (j, v) in row[ns + ne..ns + ne + want.len()].iter().enumerate() {
            if let Some(f) = py_float_of(v) {
                o.nums[j] += f;
            }
        }
    }
    for o in ops.iter_mut() {
        match (o.start, o.end) {
            (None, _) => {
                o.end = None;
                o.why = "nostart".into();
            }
            (Some(s), Some(e)) => {
                o.why = if e <= s {
                    "before".into()
                } else if e - s > Duration::hours(MAX_HOURS) {
                    "long".into()
                } else {
                    String::new()
                };
                if !o.why.is_empty() {
                    o.end = None;
                }
            }
            (Some(_), None) => {
                if o.why.is_empty() {
                    o.why = "blank".into();
                }
            }
        }
    }
    ops.sort_by_key(|o| (o.start.is_none(), o.start.unwrap_or(NaiveDateTime::MIN)));
    if a.reach {
        if let Some(newest) = ops.iter_mut().rev().find(|o| o.start.is_some()) {
            let s = newest.start.unwrap();
            let age = a.now - s;
            if newest.end.is_none()
                && newest.why == "blank"
                && Some(s) == last_any
                && age > Duration::zero()
                && age <= Duration::hours(MAX_HOURS)
            {
                newest.end = Some(a.now);
                newest.running = true;
                newest.why = String::new();
            }
        }
        ops.retain(|o| !(o.carry && o.end.is_none()));
    }
    Ok(Read { ops, start, end: stop, range: span, lot, cols: want })
}

fn exprs_get(exprs: &Exprs, x: &str) -> Option<String> {
    exprs.get(x).cloned()
}

pub fn minutes(o: &Op) -> Option<f64> {
    match (o.start, o.end) {
        (Some(s), Some(e)) if !o.running => Some(mins(s, e)),
        _ => None,
    }
}

pub fn why_text(k: &str) -> String {
    match k {
        "blank" => "作業終了が空".into(),
        "notime" => "作業終了に時刻が無い".into(),
        "unread" => "作業終了が日時と読めない".into(),
        "before" => "作業終了が作業開始より前".into(),
        "long" => format!("{} 日より長い", MAX_HOURS / 24),
        "nostart" => "作業開始が日時と読めない".into(),
        "last" => "最後の作業の作業終了が空".into(),
        x => x.into(),
    }
}

/// 区間を出せない作業の理由ごとの数（多い順）
fn reasons<'a>(ops: impl IntoIterator<Item = &'a Op>) -> Value {
    let mut by: Vec<(String, i64)> = vec![];
    count_why(&mut by, ops);
    why_map(by)
}

/// 理由ごとの数を足す（出た順。why_map が多い順にする）
fn count_why<'a>(by: &mut Vec<(String, i64)>, ops: impl IntoIterator<Item = &'a Op>) {
    for o in ops {
        if o.end.is_none() && !o.why.is_empty() {
            match by.iter_mut().find(|x| x.0 == o.why) {
                Some(x) => x.1 += 1,
                None => by.push((o.why.clone(), 1)),
            }
        }
    }
}

fn why_map(mut by: Vec<(String, i64)>) -> Value {
    by.sort_by_key(|x| -x.1);
    let mut m = Map::new();
    for (k, n) in by {
        m.insert(why_text(&k), json!(n));
    }
    Value::Object(m)
}

// ------------------------------------------------------------------ ガントチャート
/// ガントの見る窓の長さの上限（時間。MAX_DAYS 日）
pub const WIN_MAX_HOURS: i64 = MAX_DAYS * 24;

/// ガントの見る窓（版 3.159.0。利用者の要望 2026-12-14）: 稼働のパネルの ops.win から、横の範囲（はじめ・おわり。分の単位）を決める。
/// - `{"mode": "now", "h": 時間, "at": いまの置き場}`: いまを範囲の左から at（0〜1。既定 0.75 ＝ 右から 1/4）の所に置いた h 時間（既定 24）の範囲。
///   いまに付いて動く（画面は 1 分ごとに引き直す）
/// - `{"mode": "fix", "from": "YYYY-MM-DD HH:MM", "to": …}`: 決めた日時の範囲（逆なら入れ替える）
///
/// 窓が無い・読めない・長さが 0 なら None（今までどおり期間の日で見る）。長さは WIN_MAX_HOURS で切る
pub fn view_window(win: Option<&Value>, now: NaiveDateTime) -> Option<(NaiveDateTime, NaiveDateTime)> {
    let w = win?.as_object()?;
    let num = |k: &str| {
        w.get(k).and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))).filter(|x: &f64| x.is_finite())
    };
    let minute = |t: NaiveDateTime| t.with_second(0).and_then(|x| x.with_nanosecond(0));
    let max = Duration::hours(WIN_MAX_HOURS);
    match w.get("mode").and_then(Value::as_str)? {
        "now" => {
            let h = num("h").unwrap_or(24.0).clamp(1.0, WIN_MAX_HOURS as f64);
            let at = num("at").unwrap_or(0.75).clamp(0.0, 1.0);
            let len = Duration::minutes((h * 60.0).round() as i64);
            let a = minute(now)? - Duration::minutes((h * 60.0 * at).round() as i64);
            Some((a, a + len))
        }
        "fix" => {
            let t = |k: &str| -> Option<NaiveDateTime> {
                let s = w.get(k)?.as_str()?.trim().replace('T', " ");
                let s = s.get(..16).unwrap_or(&s);
                NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").ok().or_else(|| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok().map(day0))
            };
            let (a, b) = (t("from")?, t("to")?);
            let (a, b) = if a <= b { (a, b) } else { (b, a) };
            (b > a).then_some((a, b.min(a + max)))
        }
        _ => None,
    }
}

/// 見る窓を読む日の期間（作業日の から〜まで）にする: 現場歴では朝の区切りより前の時刻は前の作業日なので、はじめの前の日から読む
pub fn window_period(win: (NaiveDateTime, NaiveDateTime)) -> Value {
    let back = |t: NaiveDateTime| ymd(t.date() - Duration::days(1));
    json!({"column": "@workday", "kind": "range", "from": back(win.0), "to": ymd(win.1.date())})
}

/// 区間の並び（勤務時間・作業日）を見る窓で切る（窓に掛からない区間は外し、掛かる区間は窓の端で切る）
pub fn clip_spans<T: Clone>(
    spans: &[(NaiveDateTime, NaiveDateTime, T)],
    win: (NaiveDateTime, NaiveDateTime),
) -> Vec<(NaiveDateTime, NaiveDateTime, T)> {
    spans.iter().filter(|x| x.1 > win.0 && x.0 < win.1).map(|x| (x.0.max(win.0), x.1.min(win.1), x.2.clone())).collect()
}

fn view_of(read: &Read, days: &[(NaiveDateTime, NaiveDateTime, String)]) -> Option<(NaiveDateTime, NaiveDateTime)> {
    if let (Some(f), Some(l)) = (days.first(), days.last()) {
        return Some((f.0, l.1));
    }
    let (a, b) = read.range.as_ref()?;
    Some((day0(date_of(a)?), day0(date_of(b)?) + Duration::days(1)))
}

fn text_of(v: Option<&Own>) -> String {
    match v {
        None => "None".into(),
        Some(x) => x.py().py_str(),
    }
}

/// 1 台の答え
pub fn gantt(
    name: &str,
    read: &Read,
    windows: &[(NaiveDateTime, NaiveDateTime, String, String)],
    label: &str,
    color: &str,
    days: &[(NaiveDateTime, NaiveDateTime, String)],
    win: Option<(NaiveDateTime, NaiveDateTime)>,
) -> Map<String, Value> {
    // 見る窓があれば、横の範囲（棒を出す範囲・稼働率を数える範囲）は窓（版 3.159.0）
    let view = win.or_else(|| view_of(read, days));
    let mine: Vec<&Op> = read.ops.iter().filter(|o| !o.carry).collect();
    let mut out = Map::new();
    out.insert("name".into(), json!(name));
    out.extend(utilization(&read.ops, windows, view));
    let mut bars = vec![];
    for o in &read.ops {
        let (Some(s), Some(e)) = (o.start, o.end) else { continue };
        if let Some((v0, v1)) = view {
            if e <= v0 || s >= v1 {
                continue;
            }
        }
        if bars.len() < MAX_OPS {
            let text = if label.is_empty() { String::new() } else { text_of(col_at(&read.cols, label).map(|j| &o.values[j])) };
            let col = if color.is_empty() {
                String::new()
            } else {
                match col_at(&read.cols, color).map(|j| &o.values[j]) {
                    Some(v) if v.py().truthy() => v.py().py_str(),
                    _ => String::new(),
                }
            };
            bars.push(json!([
                iso(s),
                iso(e),
                if text == "None" { String::new() } else { text },
                col,
                o.n,
                if o.running {
                    "r"
                } else if o.carry {
                    "c"
                } else {
                    ""
                }
            ]));
        }
    }
    out.insert("ops".into(), json!(bars));
    out.insert("windows".into(), json!(windows.iter().map(|(a, b, s, d)| json!([iso(*a), iso(*b), s, d])).collect::<Vec<_>>()));
    out.insert("view".into(), view.map(|(a, b)| json!([iso(a), iso(b)])).unwrap_or(Value::Null));
    out.insert("days".into(), json!(days.iter().map(|(a, b, d)| json!([iso(*a), iso(*b), d])).collect::<Vec<_>>()));
    out.insert("noEnd".into(), json!(mine.iter().filter(|o| o.end.is_none()).count()));
    out.insert("why".into(), reasons(mine.iter().copied()));
    out.insert("count".into(), json!(mine.len()));
    out.insert("carry".into(), json!(read.ops.iter().filter(|o| o.carry).count()));
    out.insert("truncated".into(), json!(read.ops.iter().filter(|o| o.end.is_some()).count() > MAX_OPS));
    out
}

// ------------------------------------------------------------------ 全設備のリードタイム
/// 1 本のロットが通った作業と、その作業でのロットの値
type Passes<'a> = Vec<(&'a Op, &'a HashMap<String, Own>)>;

/// 設備ごとの読んだ答え → (ロットごとの作業 1 本の並び, 作業の値の列の並び〈品種の列と量の列〉)
pub fn lead_ops(reads: &[Read], cls: &[String], qty: &str) -> (Vec<Op>, Vec<String>) {
    let mut cols: Vec<String> = vec![];
    for c in cls.iter().map(String::as_str).chain(Some(qty).filter(|q| !QTYS.contains(q))) {
        if !cols.iter().any(|x| x == c) {
            cols.push(c.to_string());
        }
    }
    let mut by: Vec<(String, Passes)> = vec![];
    let mut at: HashMap<&str, usize> = HashMap::new();
    for r in reads {
        for o in &r.ops {
            for (ln, vals) in &o.lots {
                let i = *at.entry(ln.as_str()).or_insert_with(|| {
                    by.push((ln.clone(), vec![]));
                    by.len() - 1
                });
                by[i].1.push((o, vals));
            }
        }
    }
    let mk = |start, end, vals: &HashMap<String, Own>, why: &str, steps: usize| Op {
        start,
        end,
        n: 1,
        values: cols.iter().map(|c| vals.get(c).cloned().unwrap_or(Own::None)).collect(),
        nums: cols.iter().map(|c| vals.get(c).and_then(py_float_of).unwrap_or(0.0)).collect(),
        why: why.into(),
        carry: false,
        after: false,
        running: false,
        lots: vec![],
        steps: steps as i64,
        rids: vec![],
    };
    let mut out = vec![];
    for (_, xs) in &by {
        let mut timed: Vec<&(&Op, &HashMap<String, Own>)> = xs.iter().filter(|x| x.0.start.is_some()).collect();
        if timed.is_empty() {
            if xs.iter().all(|x| x.0.carry || x.0.after) {
                continue;
            }
            out.push(mk(None, None, xs[0].1, "nostart", xs.len()));
            continue;
        }
        timed.sort_by_key(|x| x.0.start);
        let (first, last) = (timed[0], timed[timed.len() - 1]);
        if last.0.carry || last.0.after {
            continue;
        }
        let a = first.0.start.unwrap();
        let ends: Vec<NaiveDateTime> = timed.iter().filter_map(|x| x.0.end).collect();
        let (mut b, mut why) = if !ends.is_empty() && last.0.end.is_some() {
            (ends.iter().max().copied(), String::new())
        } else if timed.len() > 1 {
            (None, "last".to_string())
        } else {
            (None, if last.0.why.is_empty() { "blank".into() } else { last.0.why.clone() })
        };
        if b.is_some_and(|b| b <= a) {
            b = None;
            why = "before".into();
        }
        out.push(mk(Some(a), b, first.1, &why, timed.len()));
    }
    out.sort_by_key(|o| (o.start.is_none(), o.start.unwrap_or(NaiveDateTime::MIN)));
    (out, cols)
}

// ------------------------------------------------------------------ ABC 分析と換算係数
/// 品種の列
pub fn cls_list(cls: Option<&Value>) -> Vec<String> {
    let xs: Vec<Value> = match cls {
        Some(Value::Array(a)) => a.clone(),
        Some(x) => vec![x.clone()],
        None => vec![Value::Null],
    };
    let mut out: Vec<String> = vec![];
    for x in xs {
        let t = if lotlist::json_truthy(&x) { pyfmt::strip(&lotlist::json_str(&x)).to_string() } else { String::new() };
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    out.truncate(MAX_CLS);
    out
}

/// 段の番号 → 名前 A, B, …, Z, AA …
pub fn rank_name(i: usize) -> String {
    let (mut out, mut i) = (String::new(), i + 1);
    while i > 0 {
        let r = (i - 1) % 26;
        i = (i - 1) / 26;
        out.insert(0, (b'A' + r as u8) as char);
    }
    out
}

fn rank_of(i: usize, cum: f64, limits: &[f64], each: bool) -> usize {
    if each {
        return i;
    }
    if i == 0 {
        return 0;
    }
    limits.iter().position(|lim| cum <= lim + 1e-9).unwrap_or(limits.len())
}

struct Item {
    key: String,
    parts: Vec<String>,
    lots: i64,
    timed: i64,
    minutes: f64,
    sum: f64,
    avg: Option<f64>,
    occ: Option<f64>,
    qty: N,
}

/// 作業の並び → 品種ごとの ABC 分析と換算係数（cols は作業の値の列の並び。Read::cols）
pub fn abc(ops: &[&Op], cols: &[String], cls: &[String], qty: &str, base: &str, limits: &[f64], each: bool) -> Map<String, Value> {
    let mut acc = AbcAcc::new(cls, qty);
    acc.add(ops, cols);
    acc.finish(base, limits, each)
}

/// ABC 分析の途中（版 3.170.0）: 設備の順に作業を足し、最後に品種を並べる。全部の設備の作業を 1 つの並びに持たずに数える
/// （足す順は前の版の「全部の作業を 1 つに並べて数える」と同じなので、和も同じ）
pub struct AbcAcc {
    cls: Vec<String>,
    qty: String,
    items: Vec<Item>,
    /// 品種の鍵 → items の番号
    at: HashMap<String, usize>,
    no_end: usize,
    why: Vec<(String, i64)>,
}

impl AbcAcc {
    pub fn new(cls: &[String], qty: &str) -> AbcAcc {
        AbcAcc { cls: cls.to_vec(), qty: qty.into(), items: vec![], at: HashMap::new(), no_end: 0, why: vec![] }
    }

    /// 1 台の作業を足す（cols はその設備の作業の値の列の並び）
    pub fn add(&mut self, ops: &[&Op], cols: &[String]) {
        let pos: Vec<Option<usize>> = self.cls.iter().map(|c| col_at(cols, c)).collect();
        let q = if QTYS.contains(&self.qty.as_str()) { None } else { Some(col_at(cols, &self.qty)) };
        for o in ops {
            let mut parts: Vec<String> = pos
                .iter()
                .map(|j| match j.map(|j| &o.values[j]) {
                    None | Some(Own::None) => String::new(),
                    Some(v) => pyfmt::strip(&v.py().py_str()).to_string(),
                })
                .collect();
            if parts.is_empty() {
                parts.push(String::new());
            }
            let k = parts.join(KEY_SEP);
            let i = match self.at.get(&k) {
                Some(i) => *i,
                None => {
                    self.at.insert(k.clone(), self.items.len());
                    self.items.push(Item { key: k, parts, lots: 0, timed: 0, minutes: 0.0, sum: 0.0, avg: None, occ: None, qty: N::I(0) });
                    self.items.len() - 1
                }
            };
            let x = &mut self.items[i];
            x.lots += 1;
            if let Some(m) = minutes(o) {
                x.timed += 1;
                x.minutes += m;
            }
            if let Some(j) = q {
                x.sum += j.map(|j| o.nums[j]).unwrap_or(0.0);
            }
        }
        self.no_end += ops.iter().filter(|o| minutes(o).is_none()).count();
        count_why(&mut self.why, ops.iter().copied());
    }

    /// 品種を並べて答えにする
    pub fn finish(self, base: &str, limits: &[f64], each: bool) -> Map<String, Value> {
        let AbcAcc { cls: cols, qty, mut items, no_end, why, .. } = self;
        let qty = qty.as_str();
        for x in items.iter_mut() {
            x.avg = if x.timed > 0 { Some(x.minutes / x.timed as f64) } else { None };
            x.occ = x.avg.map(|a| x.lots as f64 * a);
            x.qty = match qty {
                "lots" => N::I(x.lots),
                "time" => N::F(x.occ.unwrap_or(0.0)),
                _ => N::F(x.sum),
            };
        }
        items.sort_by(|a, b| b.qty.f().partial_cmp(&a.qty.f()).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.key.cmp(&b.key)));
        let total = N::sum(items.iter().map(|x| x.qty));
        let mut lims: Vec<f64> = limits.to_vec();
        lims.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let lots_all: i64 = items.iter().map(|x| x.lots).sum();
        let occ_all = N::sum(items.iter().map(|x| N::F(x.occ.unwrap_or(0.0))));
        let timed: Vec<usize> = (0..items.len()).filter(|i| items[*i].avg.is_some()).collect();
        let (rf, ref_name): (Option<f64>, String) = match base {
            "avg" => {
                let n: i64 = timed.iter().map(|i| items[*i].timed).sum();
                let m = py_sum(timed.iter().map(|i| items[*i].minutes));
                (if n > 0 { Some(m / n as f64) } else { None }, "全作業の平均".into())
            }
            "top" => {
                let top = timed.iter().copied().fold(None::<usize>, |best, i| match best {
                    Some(b) if items[b].lots >= items[i].lots => Some(b),
                    _ => Some(i),
                });
                match top {
                    Some(t) => {
                        (items[t].avg, format!("いちばん多い品種「{}」", if items[t].key.is_empty() { "（空欄）" } else { &items[t].key }))
                    }
                    None => (None, String::new()),
                }
            }
            b => match timed.iter().find(|i| items[**i].key == b) {
                Some(i) => (items[*i].avg, format!("品種「{b}」")),
                None => (None, format!("品種「{b}」（作業がありません）")),
            },
        };
        let rf = rf.filter(|r| *r != 0.0);
        let mut run = N::I(0);
        let mut out_items = vec![];
        let mut conv_sum: Vec<N> = vec![];
        for (i, x) in items.iter().enumerate() {
            run = match (run, x.qty) {
                (N::I(a), N::I(b)) => N::I(a + b),
                (a, b) => N::F(a.f() + b.f()),
            };
            let share = if total.f() != 0.0 { py_round(x.qty.f() / total.f() * 100.0, 4) } else { 0.0 };
            let cum = if total.f() != 0.0 { py_round(run.f() / total.f() * 100.0, 4) } else { 0.0 };
            let ri = rank_of(i, cum, &lims, each);
            let factor = match (rf, x.avg) {
                (Some(r), Some(a)) => Some(py_round(a / r, 4)),
                _ => None,
            };
            let conv = factor.map(|f| py_round(x.lots as f64 * f, 4));
            // 換算が無い・0.0 は整数の 0（全部がそれなら計も整数）
            conv_sum.push(conv.filter(|c| *c != 0.0).map(N::F).unwrap_or(N::I(0)));
            out_items.push(json!({
                "key": x.key, "parts": x.parts, "lots": x.lots, "timed": x.timed, "minutes": py_round(x.minutes, 2),
                "avg": x.avg.map(|a| py_round(a, 2)), "occ": x.occ.map(|o| py_round(o, 2)), "qty": x.qty.json(),
                "share": share, "cum": cum, "ri": ri, "rank": rank_name(ri),
                "lotShare": if lots_all != 0 { py_round(x.lots as f64 / lots_all as f64 * 100.0, 4) } else { 0.0 },
                "occShare": if occ_all.f() != 0.0 { py_round(x.occ.unwrap_or(0.0) / occ_all.f() * 100.0, 4) } else { 0.0 },
                "factor": factor, "conv": conv,
            }));
        }
        let mut m = Map::new();
        m.insert("items".into(), json!(out_items));
        m.insert("total".into(), total.json());
        m.insert("base".into(), json!({"minutes": rf.map(|r| py_round(r, 2)), "name": ref_name}));
        m.insert("conv".into(), N::sum(conv_sum).round(4).json());
        m.insert("lots".into(), json!(lots_all));
        m.insert("occ".into(), occ_all.round(2).json());
        m.insert("noEnd".into(), json!(no_end));
        m.insert("why".into(), why_map(why));
        m.insert("cls".into(), json!(cols));
        let ranks = if each { items.len() } else { lims.len() + 1 };
        m.insert("ranks".into(), json!({"each": each, "lims": if each { vec![] } else { lims.clone() }, "count": ranks}));
        m
    }
}

/// 基準の期間（地点 A）の換算係数を、いまの期間（地点 B）の答えに当てる
pub fn apply_ref(cur: &mut Map<String, Value>, rf: &Map<String, Value>, ref_range: Option<&(String, String)>) {
    let fac: HashMap<String, f64> = rf
        .get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|x| Some((lotlist::json_str(&x["key"]), x.get("factor")?.as_f64()?)))
        .collect();
    let (mut conv, mut missing) = (0.0_f64, 0_i64);
    if let Some(Value::Array(items)) = cur.get_mut("items") {
        for x in items.iter_mut() {
            let f = fac.get(&lotlist::json_str(&x["key"])).copied();
            let lots = x["lots"].as_i64().unwrap_or(0);
            let rc = py_round(lots as f64 * f.unwrap_or(1.0), 4);
            x["refFactor"] = json!(f);
            x["refConv"] = json!(rc);
            conv += rc;
            if f.is_none() {
                missing += lots;
            }
        }
    }
    let lots = cur.get("lots").cloned().unwrap_or(json!(0));
    cur.insert(
        "ref".into(),
        json!({"range": ref_range.map(|(a, b)| json!([a, b])).unwrap_or(Value::Null), "base": rf.get("base").cloned().unwrap_or(Value::Null),
               "conv": py_round(conv, 4), "missing": missing, "lots": lots}),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    /// 見る窓（版 3.159.0）: いまの置き場・長さ・分への丸め・決めた日時・逆の入れ替え・端の切り・読めない形
    #[test]
    fn view_window_cases() {
        let now = at("2026-10-02 13:47:31");
        let w = |v: Value| view_window(Some(&v), now).map(|(a, b)| (a.to_string(), b.to_string()));
        let p = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        // 既定: 24 時間・いまは左から 3/4（右から 1/4）。秒は落とす
        assert_eq!(w(json!({"mode": "now"})), p("2026-10-01 19:47:00", "2026-10-02 19:47:00"));
        assert_eq!(w(json!({"mode": "now", "h": 8, "at": 0.5})), p("2026-10-02 09:47:00", "2026-10-02 17:47:00"));
        assert_eq!(w(json!({"mode": "now", "h": "12", "at": 1})), p("2026-10-02 01:47:00", "2026-10-02 13:47:00"));
        assert_eq!(w(json!({"mode": "now", "h": 0, "at": -3})), p("2026-10-02 13:47:00", "2026-10-02 14:47:00")); // 1 時間・左の端
        assert_eq!(w(json!({"mode": "now", "h": 99999})).map(|x| x.0), Some("2026-08-17 01:47:00".to_string())); // 62 日で切る（1488 時間の 3/4 ＝ 46.5 日前）
        assert_eq!(
            w(json!({"mode": "fix", "from": "2026-10-02 06:00", "to": "2026-10-03T18:30"})),
            p("2026-10-02 06:00:00", "2026-10-03 18:30:00")
        );
        assert_eq!(
            w(json!({"mode": "fix", "from": "2026-10-03 18:30", "to": "2026-10-02"})),
            p("2026-10-02 00:00:00", "2026-10-03 18:30:00")
        );
        assert_eq!(w(json!({"mode": "fix", "from": "2026-10-02 06:00", "to": "2026-10-02 06:00"})), None); // 長さ 0
        assert_eq!(w(json!({"mode": "fix", "from": "x", "to": "2026-10-02"})), None);
        assert_eq!(w(json!({"mode": "other"})), None);
        assert_eq!(view_window(None, now), None);
        // 読む日の期間: はじめの前の日から（現場歴の朝の前の時刻）
        let (a, b) = view_window(Some(&json!({"mode": "fix", "from": "2026-10-02 06:00", "to": "2026-10-03 18:30"})), now).unwrap();
        assert_eq!(window_period((a, b)), json!({"column": "@workday", "kind": "range", "from": "2026-10-01", "to": "2026-10-03"}));
        // 区間を窓で切る: 外は外し、掛かる区間は端で切る
        let sp = vec![
            (at("2026-10-02 00:00:00"), at("2026-10-02 07:00:00"), 1),
            (at("2026-10-02 07:00:00"), at("2026-10-02 15:00:00"), 2),
            (at("2026-10-03 19:00:00"), at("2026-10-03 23:00:00"), 3),
        ];
        let c = clip_spans(&sp, (a, b));
        assert_eq!(
            c,
            vec![(at("2026-10-02 06:00:00"), at("2026-10-02 07:00:00"), 1), (at("2026-10-02 07:00:00"), at("2026-10-02 15:00:00"), 2)]
        );
    }

    #[test]
    fn small_parts_like_python() {
        assert_eq!(rank_name(0), "A");
        assert_eq!(rank_name(25), "Z");
        assert_eq!(rank_name(26), "AA");
        assert_eq!(rank_name(701), "ZZ");
        assert_eq!(rank_name(702), "AAA");
        assert_eq!(serial(&Py::Text("46297.34375")).as_deref(), Some("2026-10-02 08:15:00"));
        assert_eq!(serial(&Py::Text("46297")), None);
        assert_eq!(serial(&Py::Float(19999.0)), None);
        assert_eq!(end_column(&["作業開始日".into(), "作業終了日".into()], "", "作業開始日"), "作業終了日");
        assert_eq!(cls_list(Some(&json!([" 合金 ", "調質", "合金", "", "a", "b", "c"]))), vec!["合金", "調質", "a", "b"]);
        let m = merge(vec![
            (dt_of("2026-10-01 10:00:00").unwrap(), dt_of("2026-10-01 12:00:00").unwrap()),
            (dt_of("2026-10-01 08:00:00").unwrap(), dt_of("2026-10-01 10:00:00").unwrap()),
        ]);
        assert_eq!(m.len(), 1);
    }
}
