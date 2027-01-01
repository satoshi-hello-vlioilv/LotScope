//! ピボット集計（前の版と同じ答え。版 3.61.0 から窓）。
//!
//! 一覧と同じ絞り込み（検索・条件・列で絞り込む・スライサー）に当たる全件を数える。答えの形・決め方は 前の版の pivot の説明と同じ:
//! 行・列（dims）は最大 3 段（値のまま・日付のまとめ・数の区間・作業日・直・設備・設備グループ）、値（measures）は最大 6 つ
//! （src/aggregate.rs）、小計・総計は段の頭の組すべて、箱ひげ（box）・月で絞る（month）・期間（period）・計算列（calc）・
//! いくつかのファイル（query_many。ダッシュボードの「作業実績 すべての設備」など）・設備で絞る（equips）・設備のまとめ（egroups）・
//! 設備グループの段（sets）。
//! 答えが同じことは desktop/tests/routes_parity.rs（一覧の集計の道）と pivot_parity.rs（いくつかのファイル・期間・設備のまとめ・
//! 計算列・箱ひげ）が焼いた表（desktop/tests/baked）と突き合わせて確かめる。

use crate::aggregate::{self, Acc, OutCell, N};
use crate::capacity::{self, Cells, OwnBase};
use crate::formula::{self, Calc, CalcColumns, Tables};
use crate::lotlist::{self, connect_ro, json_str, json_truthy, qi, sql_err, Exprs};
use crate::pyfmt::{self, Py};
use crate::worksum::{self, normalize_part, Clock, Own, OUTSIDE};
use chrono::{Datelike, Duration as Days, NaiveDate, NaiveDateTime};
use rusqlite::types::Value as SqlValue;
use serde_json::{json, Map, Value};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

pub const MAX_DIMS: usize = 3;
pub const MAX_MEASURES: usize = 6;
const MAX_ROW_KEYS: usize = 2000;
const MAX_COL_KEYS: usize = 120;
const MAX_ROWS: i64 = 1_000_000;
const DATE_PARTS: &[&str] = &["year", "ym", "date", "month", "weekday", "hour"];
const WORK_DIMS: &[&str] = &["@workday", "@shift"];
pub const EQUIP_DIM: &str = "@equip";
pub const EGROUP_DIM: &str = "@egroup";
pub const PANEL_SET: &str = "@panel";
const NO_GROUP: &str = "グループなし";
const NO_GROUP_KEY: &str = "!none";
const NO_EQUIP: &str = "設備なし";
const OTHER_EQUIP: &str = "その他の設備";
const WORKDAY_PARTS: &[&str] = &["", "ym", "year"];
const WD: [&str; 7] = ["月", "火", "水", "木", "金", "土", "日"];
const BLANK: &str = "（空欄）";
const DATE_RATIO: f64 = 0.8;
const DENS_POINTS: usize = 24;
const DENS_SAMPLE: usize = 2000;
const PERIOD_MAX_DAYS: i64 = 3660;
const PRE_MARGIN: i64 = 2;
const PRE_GLOB: &str = "[0-9][0-9][0-9][0-9][-/.][0-9][0-9][-/.][0-9][0-9]*";

/// 期間の種類と名前（前の版と同じ並び）
pub const PERIODS: &[(&str, &str)] = &[
    ("today", "今日"),
    ("yesterday", "前日"),
    ("days", "直近 n 日"),
    ("this_month", "今月"),
    ("last_month", "先月"),
    ("month", "n か月前"),
    ("range", "日付で決める"),
    // 版 3.69.0: 今日を含まない n 日・今月を含む n か月・今年・昨年・今年を含む n 年
    ("days_before", "直近 n 日（今日を含まない）"),
    ("months", "直近 n か月"),
    ("this_year", "今年"),
    ("last_year", "昨年"),
    ("years", "直近 n 年"),
];

/// 数えられなかった理由（Invalid … 組み方の誤り＝400・Down … 読めない＝503）
#[derive(Debug, Clone, PartialEq)]
pub enum Fail {
    Invalid(String),
    Down(String),
}

impl Fail {
    pub fn text(&self) -> &str {
        match self {
            Fail::Invalid(s) | Fail::Down(s) => s,
        }
    }
}

type R<T> = Result<T, Fail>;

/// 当たる行が上限（MAX_ROWS）を超えたときの誤りの文（試験 read_capped が文字を固定する）
pub fn too_many_text(total: i64) -> String {
    format!("当たる行が多すぎます（{} 行。{} 行まで）。条件で絞ってから集計してください。", commas(total), commas(MAX_ROWS))
}

fn invalid<T>(s: impl Into<String>) -> R<T> {
    Err(Fail::Invalid(s.into()))
}

fn down(e: String) -> Fail {
    Fail::Down(e)
}

/// JSON の値の字（偽の値は ""。Python の str(v or "") の書式）
fn py_s(v: Option<&Value>) -> String {
    match v {
        Some(x) if json_truthy(x) => json_str(x),
        _ => String::new(),
    }
}

/// 数に読める JSON の値（真偽は読まない）
fn num_json(v: Option<&Value>) -> Option<f64> {
    match v {
        None | Some(Value::Bool(_)) => None,
        Some(x) => worksum::num(&Own::of_json(Some(x)).py()),
    }
}

/// 数の鍵の字（1.0 → "1"・0.1+0.2 → "0.3"）
fn num_text(f: f64) -> String {
    let r = aggregate::py_round(f, 10);
    if r == r.trunc() && r.is_finite() {
        if r == 0.0 {
            "0".into()
        } else {
            format!("{r:.0}")
        }
    } else {
        pyfmt::float_repr(r)
    }
}

fn day_label(day: &str) -> String {
    let wd = NaiveDate::parse_from_str(day, "%Y-%m-%d").map(|d| WD[d.weekday().num_days_from_monday() as usize]).unwrap_or("");
    format!("{}/{}/{}({wd})", &day[..4], &day[5..7], &day[8..10])
}

/// date.fromisoformat（Python 3.13: YYYY-MM-DD・YYYYMMDD・週の形）→ 'YYYY-MM-DD'
fn iso_date(s: &str) -> Option<NaiveDate> {
    let b = s.as_bytes();
    let digits = |r: std::ops::Range<usize>| {
        b.get(r.clone()).filter(|x| x.iter().all(u8::is_ascii_digit)).map(|x| std::str::from_utf8(x).unwrap().parse::<u32>().unwrap())
    };
    let ymd = |y: u32, m: u32, d: u32| (y >= 1).then(|| NaiveDate::from_ymd_opt(y as i32, m, d)).flatten();
    let week = |y: u32, w: u32, d: u32| {
        (y >= 1 && (1..=7).contains(&d))
            .then(|| NaiveDate::from_isoywd_opt(y as i32, w, chrono::Weekday::try_from((d - 1) as u8).ok()?))
            .flatten()
    };
    match b.len() {
        10 if b[4] == b'-' && b[7] == b'-' => ymd(digits(0..4)?, digits(5..7)?, digits(8..10)?),
        10 if b[4] == b'-' && b[5] == b'W' && b[8] == b'-' => week(digits(0..4)?, digits(6..8)?, digits(9..10)?),
        8 if b[4] == b'-' && b[5] == b'W' => week(digits(0..4)?, digits(6..8)?, 1),
        8 if b[4] == b'W' => week(digits(0..4)?, digits(5..7)?, digits(7..8)?),
        8 => ymd(digits(0..4)?, digits(4..6)?, digits(6..8)?),
        7 if b[4] == b'W' => week(digits(0..4)?, digits(5..7)?, 1),
        _ => None,
    }
}

fn iso_day(v: Option<&Value>) -> String {
    let s: String = py_s(v).chars().take(10).collect();
    iso_date(&s).map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default()
}

fn ymd(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

// ------------------------------------------------------------------ 段・値
/// 1 つの段
#[derive(Debug, Clone)]
pub struct Dim {
    pub column: String,
    pub part: String,
    width: Option<N>,
    origin: Option<N>,
    auto: bool,
    bin: bool,
}

impl Dim {
    fn plain(column: &str, part: &str) -> Dim {
        Dim { column: column.into(), part: part.into(), width: None, origin: None, auto: false, bin: false }
    }
    fn json(&self) -> Value {
        let mut m = Map::new();
        m.insert("column".into(), json!(self.column));
        m.insert("part".into(), json!(self.part));
        if self.bin {
            m.insert("width".into(), self.width.map(N::json).unwrap_or(Value::Null));
            m.insert("origin".into(), self.origin.map(N::json).unwrap_or(Value::Null));
            if self.auto {
                m.insert("auto".into(), json!(true));
            }
        }
        m.insert("name".into(), json!(dim_name(self)));
        Value::Object(m)
    }
}

fn part_label(p: &str) -> &'static str {
    match p {
        "year" => "年",
        "ym" => "年月",
        "date" => "年月日",
        "month" => "月",
        "weekday" => "曜日",
        "hour" => "時",
        _ => "区間",
    }
}

/// 段の見せる名前（列と区切りから）
pub fn dim_name_of(column: &str, part: &str) -> String {
    dim_name(&Dim::plain(column, part))
}

/// 段の見せる名前
pub fn dim_name(d: &Dim) -> String {
    match d.column.as_str() {
        EQUIP_DIM => "設備".into(),
        EGROUP_DIM => {
            format!("設備グループ{}", if d.part.is_empty() || d.part == PANEL_SET { String::new() } else { format!("（{}）", d.part) })
        }
        "@workday" => {
            if d.part.is_empty() {
                "作業日".into()
            } else {
                format!("作業日（{}）", part_label(&d.part))
            }
        }
        "@shift" => "直".into(),
        c if d.part.is_empty() => c.into(),
        c => format!("{c}（{}）", part_label(&d.part)),
    }
}

/// 行・列・値の JSON（字か並び）→ 物の並び
fn parse_list(text: &str, limit: usize, what: &str) -> R<Vec<Map<String, Value>>> {
    if text.is_empty() {
        return Ok(vec![]);
    }
    let v: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return invalid(format!("{what}の形が違います。")),
    };
    let Value::Array(items) = v else { return invalid(format!("{what}の形が違います。")) };
    Ok(items.into_iter().filter_map(|x| if let Value::Object(o) = x { Some(o) } else { None }).take(limit).collect())
}

/// 条件の並び（読めなければ空）
fn filter_items(text: &str) -> Vec<Map<String, Value>> {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(items)) => items.into_iter().filter_map(|x| if let Value::Object(o) = x { Some(o) } else { None }).collect(),
        _ => vec![],
    }
}

fn clean_dims(text: &str, cs: &[String], work_ok: bool, equip_ok: bool) -> R<Vec<Dim>> {
    let mut out = vec![];
    for d in parse_list(text, MAX_DIMS, "行・列")? {
        let (col, mut part) = (py_s(d.get("column")), py_s(d.get("part")));
        if col == EQUIP_DIM || col == EGROUP_DIM {
            if !equip_ok {
                return invalid("設備・設備グループの段は、設備を見分けられる元（作業実績・設備の列を決めたデータ元）だけで使えます。");
            }
            if col == EGROUP_DIM {
                out.push(Dim::plain(&col, &pyfmt::strip(&part).chars().take(40).collect::<String>()));
                continue;
            }
            part = String::new();
        } else if WORK_DIMS.contains(&col.as_str()) {
            if !work_ok {
                return invalid("作業日・直は作業実績だけで使えます。");
            }
            if !(col == "@workday" && WORKDAY_PARTS.contains(&part.as_str())) {
                part = String::new();
            }
        } else if !cs.contains(&col) {
            return invalid(format!("列「{col}」がありません。"));
        }
        if !(part.is_empty() || DATE_PARTS.contains(&part.as_str()) || part == "bin") {
            part = String::new();
        }
        let mut dim = Dim::plain(&col, &part);
        if part == "bin" {
            dim.bin = true;
            dim.width = Some(N::F(num_json(d.get("width")).unwrap_or(0.0).max(0.0)));
            dim.origin = num_json(d.get("origin")).map(N::F);
        }
        out.push(dim);
    }
    Ok(out)
}

fn clean_measures(text: &str, cs: &[String], names: &[String]) -> R<Vec<Map<String, Value>>> {
    let mut out = vec![];
    for m in parse_list(text, MAX_MEASURES, "値")? {
        out.push(aggregate::clean_with(&m, &|c| cs.iter().any(|x| x == c), names).map_err(Fail::Invalid)?);
    }
    if out.is_empty() {
        out.push(Map::from_iter([("agg".into(), json!("count")), ("column".into(), json!(""))]));
    }
    Ok(out)
}

/// ヒストグラムの区間の幅（整数に読めれば整数）
fn nice_width(lo: f64, hi: f64, n: usize) -> N {
    let span = hi - lo;
    if span <= 0.0 {
        return N::F(1.0);
    }
    let k = ((n.max(1) as f64).log2().ceil() as i64 + 1).clamp(5, 40);
    let raw = span / k as f64;
    let p = raw.log10().floor() as i32;
    let e = if p >= 0 { 10f64.powi(p) } else { 10f64.powf(p as f64) };
    let mut best = (f64::INFINITY, 0.0);
    for m in [1.0, 2.0, 2.5, 5.0, 10.0] {
        let x = m * e;
        let d = (x / raw).ln().abs();
        if d < best.0 {
            best = (d, x);
        }
    }
    let w = best.1;
    if w == w.trunc() {
        N::I(w as i64)
    } else {
        N::F(w)
    }
}

/// 数の並び → 傾向の数
pub fn describe(values: &[f64]) -> Option<Value> {
    let d = Desc::of(values)?;
    Some(d.json())
}

struct Desc {
    n: usize,
    mean: f64,
    sd: f64,
    min: f64,
    q1: f64,
    median: f64,
    q3: f64,
    max: f64,
}

impl Desc {
    fn of(values: &[f64]) -> Option<Desc> {
        let mut xs = values.to_vec();
        xs.sort_by(f64::total_cmp);
        let n = xs.len();
        if n == 0 {
            return None;
        }
        let mean = aggregate::py_sum(xs.iter().copied()) / n as f64;
        let sd = if n > 1 { (aggregate::py_sum(xs.iter().map(|x| (x - mean).powi(2))) / (n - 1) as f64).sqrt() } else { 0.0 };
        let q = |p: f64| aggregate::quantile(&xs, p);
        Some(Desc { n, mean, sd, min: xs[0], q1: q(0.25), median: q(0.5), q3: q(0.75), max: xs[n - 1] })
    }
    fn json(&self) -> Value {
        json!({"n": self.n, "mean": self.mean, "sd": self.sd, "min": self.min, "q1": self.q1, "median": self.median, "q3": self.q3, "max": self.max})
    }
}

/// 分布の形（バイオリン図）
fn density(values: &[f64], d: &Desc) -> Value {
    if d.n < 2 || d.max <= d.min {
        return Value::Null;
    }
    let mut xs = values.to_vec();
    xs.sort_by(f64::total_cmp);
    if xs.len() > DENS_SAMPLE {
        let step = xs.len() as f64 / DENS_SAMPLE as f64;
        xs = (0..DENS_SAMPLE).map(|i| xs[(i as f64 * step) as usize]).collect();
    }
    let or = |a: f64, b: f64| if a != 0.0 { a } else { b };
    let spread = or(or(d.sd.min((d.q3 - d.q1) / 1.34), d.sd), (d.max - d.min) / 4.0);
    let h = 0.9 * spread * (xs.len() as f64).powf(-0.2);
    let (lo, hi) = (d.min, d.max);
    let grid: Vec<f64> = (0..DENS_POINTS).map(|i| lo + (hi - lo) * i as f64 / (DENS_POINTS - 1) as f64).collect();
    let ys: Vec<f64> = grid.iter().map(|g| aggregate::py_sum(xs.iter().map(|x| (-0.5 * ((g - x) / h).powi(2)).exp()))).collect();
    let top = or(ys.iter().copied().fold(f64::NEG_INFINITY, f64::max), 1.0);
    json!({"lo": lo, "hi": hi, "d": ys.iter().map(|y| aggregate::py_round(y / top, 4)).collect::<Vec<_>>()})
}

/// 箱ひげの数
fn box_stats(values: &[f64]) -> Option<Value> {
    let d = Desc::of(values)?;
    let iqr = d.q3 - d.q1;
    let (lo_lim, hi_lim) = (d.q1 - 1.5 * iqr, d.q3 + 1.5 * iqr);
    let inside: Vec<f64> = values.iter().copied().filter(|x| lo_lim <= *x && *x <= hi_lim).collect();
    let mut out: Vec<f64> = values.iter().copied().filter(|x| *x < lo_lim || *x > hi_lim).collect();
    out.sort_by(|a, b| (-(a - d.median).abs()).total_cmp(&-(b - d.median).abs()));
    let mut shown: Vec<f64> = out.iter().take(30).copied().collect();
    shown.sort_by(f64::total_cmp);
    let mut v = d.json();
    let m = v.as_object_mut().unwrap();
    m.insert("lo".into(), json!(if inside.is_empty() { d.min } else { inside.iter().copied().fold(f64::INFINITY, f64::min) }));
    m.insert("hi".into(), json!(if inside.is_empty() { d.max } else { inside.iter().copied().fold(f64::NEG_INFINITY, f64::max) }));
    m.insert("out".into(), json!(shown));
    m.insert("outN".into(), json!(out.len()));
    m.insert("dens".into(), density(values, &d));
    Some(v)
}

// ------------------------------------------------------------------ 設備
/// 列の値 → 設備名
#[derive(Debug, Clone)]
pub struct EquipMatcher {
    prefix: bool,
    names: Vec<(String, String)>,
}

impl EquipMatcher {
    /// names … 設備の名前の並び。mode … 「そのまま」「前方一致」
    pub fn new(names: &[String], mode: &str) -> EquipMatcher {
        let mut sorted: Vec<String> = names.iter().map(|x| pyfmt::strip(x).to_string()).collect();
        sorted.sort_by_key(|x| std::cmp::Reverse(normalize_part(x).chars().count()));
        let mut seen = HashSet::new();
        let mut out = vec![];
        for n in sorted {
            let k = normalize_part(&n);
            if !k.is_empty() && seen.insert(k.clone()) {
                out.push((k, n));
            }
        }
        EquipMatcher { prefix: mode == "前方一致", names: out }
    }
    pub fn name(&self, value: &Py) -> String {
        let v = if *value == Py::None { String::new() } else { pyfmt::strip(&value.py_str()).to_string() };
        if v.is_empty() {
            return v;
        }
        let k = normalize_part(&v);
        if self.prefix {
            return match self.names.iter().find(|(nk, _)| k.starts_with(nk.as_str())) {
                Some((_, n)) => n.clone(),
                None => v.split(pyfmt::is_space).find(|x| !x.is_empty()).unwrap_or("").to_string(),
            };
        }
        self.names.iter().find(|(nk, _)| *nk == k).map(|(_, n)| n.clone()).unwrap_or(v)
    }
}

/// 設備の段の決め方
#[derive(Debug, Clone)]
pub enum Equip {
    /// ファイルが 1 設備（作業実績）
    Name(String),
    /// 列の値から見分ける（データ元の設備の列）
    Column(String, EquipMatcher),
}

impl Equip {
    fn column(&self) -> &str {
        match self {
            Equip::Name(_) => "",
            Equip::Column(c, _) => c,
        }
    }
}

const RULE_OPS: &[&str] = &["prefix", "suffix", "contains", "equals", "regex"];

pub(crate) enum Rule {
    Prefix(String),
    Suffix(String),
    Contains(String),
    Equals(String),
    Regex(fancy_regex::Regex),
}

/// 設備グループの決まり [{op, value}] → 比べる係
pub(crate) fn compile_rules(rules: Option<&Value>) -> Vec<Rule> {
    let mut out = vec![];
    for r in rules.and_then(Value::as_array).into_iter().flatten() {
        let (op, v) = (py_s(r.get("op")), pyfmt::strip(&py_s(r.get("value"))).to_string());
        if v.is_empty() || !RULE_OPS.contains(&op.as_str()) {
            continue;
        }
        if op == "regex" {
            let units: Vec<u16> = v.encode_utf16().collect();
            if formula::regex_risk(&units).is_some() {
                continue;
            }
            if crate::equip_regex::check(&v).0 != crate::equip_regex::Verdict::Ok {
                continue; // Python の正規表現と意味の違う・読めない書き方は当てない（版 3.102.0。src/equip_regex.rs。前の版と同じ答え）
            }
            if let Ok(rx) = fancy_regex::Regex::new(&format!("(?i){v}")) {
                out.push(Rule::Regex(rx));
            }
            continue;
        }
        let nv = normalize_part(&v);
        out.push(match op.as_str() {
            "prefix" => Rule::Prefix(nv),
            "suffix" => Rule::Suffix(nv),
            "contains" => Rule::Contains(nv),
            _ => Rule::Equals(nv),
        });
    }
    out
}

/// 設備グループの決まり（比べ方・値）に、並べた設備名のどれが当たるか（名前は normalize_part して比べる。画面の札が使う）
pub fn rules_pick<'a>(rules: &[(&str, &str)], names: impl IntoIterator<Item = &'a str>) -> Vec<bool> {
    let rules: Vec<Value> = rules.iter().map(|(op, v)| json!({"op": op, "value": v})).collect();
    let rules = compile_rules(Some(&json!(rules)));
    names.into_iter().map(|n| rules_hit(&rules, &normalize_part(n))).collect()
}

/// 1 つの設備名に当たるか。試験だけの口（tests/equip_regex_cases.rs。版 3.147.0 から配る窓に入れない）
#[cfg(any(test, feature = "testing"))]
pub fn rules_match(rules: &Value, name: &str) -> bool {
    rules_hit(&compile_rules(Some(rules)), &normalize_part(name))
}

pub(crate) fn rules_hit(rules: &[Rule], k: &str) -> bool {
    rules.iter().any(|r| match r {
        Rule::Prefix(v) => k.starts_with(v.as_str()),
        Rule::Suffix(v) => k.ends_with(v.as_str()),
        Rule::Contains(v) => k.contains(v.as_str()),
        Rule::Equals(v) => k == v,
        Rule::Regex(rx) => rx.is_match(k).unwrap_or(false),
    })
}

/// 設備のまとめ
pub struct EquipGroups {
    rest: String,
    other: String,
    names: Vec<String>,
    map: HashMap<String, String>,
    rules: Vec<(String, Vec<Rule>, HashSet<String>)>,
    memo: std::cell::RefCell<HashMap<String, Option<String>>>,
}

impl EquipGroups {
    pub fn new(groups: Option<&Value>, rest: &str, other: &str) -> EquipGroups {
        let mut g = EquipGroups {
            rest: if ["keep", "other", "hide"].contains(&rest) { rest.into() } else { "keep".into() },
            other: if pyfmt::strip(other).is_empty() { OTHER_EQUIP.into() } else { pyfmt::strip(other).into() },
            names: vec![],
            map: HashMap::new(),
            rules: vec![],
            memo: Default::default(),
        };
        for x in groups.and_then(Value::as_array).into_iter().flatten() {
            let n = pyfmt::strip(&py_s(x.get("name"))).to_string();
            if n.is_empty() {
                continue;
            }
            if !g.names.contains(&n) {
                g.names.push(n.clone());
            }
            for m in x.get("members").and_then(Value::as_array).into_iter().flatten() {
                g.map.entry(normalize_part(&py_s(Some(m)))).or_insert_with(|| n.clone());
            }
            if x.get("rules").is_some_and(json_truthy) {
                let ex = x.get("except").and_then(Value::as_array).into_iter().flatten().map(|e| normalize_part(&py_s(Some(e)))).collect();
                g.rules.push((n.clone(), compile_rules(x.get("rules")), ex));
            }
        }
        g
    }
    fn on(&self) -> bool {
        !self.names.is_empty()
    }
    fn group_of(&self, name: &str) -> Option<String> {
        let k = normalize_part(name);
        if let Some(hit) = self.memo.borrow().get(&k) {
            return hit.clone();
        }
        let g = self
            .map
            .get(&k)
            .cloned()
            .or_else(|| self.rules.iter().find(|(_, t, ex)| !ex.contains(&k) && rules_hit(t, &k)).map(|(n, _, _)| n.clone()));
        self.memo.borrow_mut().insert(k, g.clone());
        g
    }
    /// 設備名 → (まとまりの名前, 並び〈入らない設備は -1〉)
    fn place(&self, name: &str) -> (String, i64) {
        if let Some(g) = self.group_of(name) {
            let at = self.names.iter().position(|n| *n == g).unwrap_or(0) as i64;
            return (g, at);
        }
        if self.rest == "other" {
            return (self.other.clone(), self.names.iter().position(|n| *n == self.other).unwrap_or(self.names.len()) as i64);
        }
        (name.into(), -1)
    }
    fn keeps(&self, name: &str) -> bool {
        self.rest != "hide" || self.group_of(name).is_some()
    }
}

// ------------------------------------------------------------------ 段の鍵
/// 並べる鍵の 1 つ（数か字。数は字より前）
#[derive(Debug, Clone, PartialEq)]
enum Sk {
    N(f64),
    S(String),
}

fn sk_cmp(a: &[Sk], b: &[Sk]) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    for (x, y) in a.iter().zip(b) {
        let o = match (x, y) {
            (Sk::N(p), Sk::N(q)) => p.partial_cmp(q).unwrap_or(Equal),
            (Sk::S(p), Sk::S(q)) => p.cmp(q),
            (Sk::N(_), Sk::S(_)) => Less,
            (Sk::S(_), Sk::N(_)) => Greater,
        };
        if o != Equal {
            return o;
        }
    }
    a.len().cmp(&b.len())
}

fn n(x: impl Into<f64>) -> Sk {
    Sk::N(x.into())
}
fn s(x: impl Into<String>) -> Sk {
    Sk::S(x.into())
}

type KeyOut = (String, Vec<Sk>, String);

/// 値を覚える鍵（1 と 1.0 は同じ鍵）
#[derive(Hash, PartialEq, Eq, Clone)]
enum Mk {
    Null,
    Num(u64),
    Text(String),
    Blob(Vec<u8>),
}

fn mk(v: &Own) -> Mk {
    let f = |x: f64| Mk::Num(if x == 0.0 { 0f64.to_bits() } else { x.to_bits() });
    match v {
        Own::None => Mk::Null,
        Own::Int(i) => f(*i as f64),
        Own::Float(x) => f(*x),
        Own::Text(t) => Mk::Text(t.clone()),
        Own::Blob(b) => Mk::Blob(b.clone()),
    }
}

/// 1 つの段の鍵の作り方。鍵は段ごとの通し番号（Ids）にして覚える
struct Keyer<'a> {
    dim: &'a Dim,
    clock: Option<&'a Clock>,
    basis: &'a str,
    equip: Option<&'a Equip>,
    order: usize,
    by_name: bool,
    groups: Option<&'a EquipGroups>,
    sets: &'a HashMap<String, EquipGroups>,
    memo: HashMap<(Mk, Mk), usize>,
}

/// 段ごとの鍵の通し番号（鍵の字・並べる鍵・見せる字は初めて出たもの）
#[derive(Default)]
struct Ids {
    at: HashMap<String, usize>,
    keys: Vec<KeyOut>,
}

impl Ids {
    fn id(&mut self, k: KeyOut) -> usize {
        if let Some(&i) = self.at.get(&k.0) {
            return i;
        }
        self.at.insert(k.0.clone(), self.keys.len());
        self.keys.push(k);
        self.keys.len() - 1
    }
}

impl<'a> Keyer<'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        dim: &'a Dim,
        clock: Option<&'a Clock>,
        basis: &'a str,
        equip: Option<&'a Equip>,
        order: usize,
        by_name: bool,
        groups: Option<&'a EquipGroups>,
        sets: &'a HashMap<String, EquipGroups>,
    ) -> Keyer<'a> {
        Keyer { dim, clock, basis, equip, order, by_name, groups, sets, memo: HashMap::new() }
    }

    fn key(&mut self, v: &Own, tv: &Own, ids: &mut Ids, places: &mut HashMap<(Mk, Mk), (String, i64)>) -> usize {
        let work = WORK_DIMS.contains(&self.dim.column.as_str());
        let mkey = (mk(v), if work { mk(tv) } else { Mk::Null });
        if let Some(&i) = self.memo.get(&mkey) {
            return i;
        }
        let out = self.make(v, tv, places);
        let i = ids.id(out);
        self.memo.insert(mkey, i);
        i
    }

    fn equip_name(&self, v: &Own) -> String {
        match self.equip {
            Some(Equip::Name(n)) => n.clone(),
            Some(Equip::Column(_, m)) => m.name(&v.py()),
            None => {
                let p = v.py();
                if p.truthy() {
                    pyfmt::strip(&p.py_str()).to_string()
                } else {
                    String::new()
                }
            }
        }
    }

    fn make(&self, v: &Own, tv: &Own, places: &mut HashMap<(Mk, Mk), (String, i64)>) -> KeyOut {
        let (col, part) = (self.dim.column.as_str(), self.dim.part.as_str());
        if col == EGROUP_DIM {
            let name = self.equip_name(v);
            let grp = self.sets.get(part).filter(|g| g.on());
            let (g, at) = match grp {
                Some(g) if !name.is_empty() => g.place(&name),
                _ => (String::new(), -1),
            };
            if at < 0 {
                return (NO_GROUP_KEY.into(), vec![n(1), n(0), s("")], NO_GROUP.into());
            }
            return (g.clone(), vec![n(0), n(at as f64), s(g.clone())], g);
        }
        if col == EQUIP_DIM {
            let name = self.equip_name(v);
            if name.is_empty() {
                return (String::new(), vec![n(1), n(0), s("")], NO_EQUIP.into());
            }
            let ord = if matches!(self.equip, Some(Equip::Name(_))) { self.order } else { 0 } as f64;
            if let Some(gr) = self.groups.filter(|g| g.on()) {
                let (g, at) = gr.place(&name);
                let o = if at >= 0 { at as f64 } else { 10_000.0 + ord };
                return (g.clone(), vec![n(0), n(o), s(g.clone())], g);
            }
            return (name.clone(), vec![n(0), n(ord), s(name.clone())], name);
        }
        if WORK_DIMS.contains(&col) {
            let pk = (mk(v), mk(tv));
            let (day, idx) = match places.get(&pk) {
                Some(x) => x.clone(),
                None => {
                    let stamp = pyfmt::to_datetime(&v.py(), &tv.py()).unwrap_or_default();
                    let got = self.clock.map(|c| c.place(&stamp, self.basis)).unwrap_or((String::new(), worksum::NO_TIME));
                    places.insert(pk, got.clone());
                    got
                }
            };
            if col == "@workday" {
                if day.is_empty() {
                    return (String::new(), vec![n(1), s("")], "日付なし".into());
                }
                return match part {
                    "ym" => (day[..7].into(), vec![n(0), s(&day[..7])], format!("{}/{}", &day[..4], &day[5..7])),
                    "year" => (day[..4].into(), vec![n(0), s(&day[..4])], format!("{}年", &day[..4])),
                    _ => (day.clone(), vec![n(0), s(day.clone())], day_label(&day)),
                };
            }
            let name = if idx >= 0 {
                self.clock.and_then(|c| c.segments.get(idx as usize)).map(|g| g.name.clone()).unwrap_or_default()
            } else if idx == OUTSIDE {
                "直の外".into()
            } else {
                "時刻なし".into()
            };
            let sk = if idx >= 0 { vec![n(0), n(idx as f64), s(name.clone())] } else { vec![n(1), n(-idx as f64), s(name.clone())] };
            let key = if self.by_name && idx >= 0 { name.clone() } else { idx.to_string() };
            return (key, sk, name);
        }
        if part.is_empty() {
            return match lotlist::sort_key(&v.py()) {
                SqlValue::Null => (String::new(), vec![n(2), n(0), s("")], BLANK.into()),
                SqlValue::Integer(i) => {
                    let t = num_text(i as f64);
                    (format!("#{t}"), vec![n(0), n(i as f64), s("")], t)
                }
                SqlValue::Real(f) => {
                    let t = num_text(f);
                    (format!("#{t}"), vec![n(0), n(f), s("")], t)
                }
                SqlValue::Text(k) => (format!("${k}"), vec![n(1), n(0), s(k.clone())], k),
                SqlValue::Blob(_) => (String::new(), vec![n(2), n(0), s("")], BLANK.into()),
            };
        }
        if part == "bin" {
            let Some(f) = worksum::num(&v.py()) else { return (String::new(), vec![n(1), n(0)], BLANK.into()) };
            let (w, o) = (self.dim.width.unwrap_or(N::F(1.0)), self.dim.origin.unwrap_or(N::F(0.0)));
            let k = ((f - o.f()) / w.f() + 1e-9).floor();
            let st = o.f() + k * w.f();
            return (num_text(st), vec![n(0), n(st)], format!("{}〜{}", num_text(st), num_text(st + w.f())));
        }
        let Some(stamp) = pyfmt::to_datetime(&v.py(), &Py::None) else { return (String::new(), vec![n(1), s("")], BLANK.into()) };
        stamp_key(part, &stamp)
    }
}

/// 時刻の文字（`2024-01-01 12:34:56` の形）→ 軸の（印・並び・表の字）。
/// 切り出しは字の単位（Python の切り出しと同じ）。時刻の桁に全角の数字が入る値（`20240101１２３４５６` など。
/// isdigit は全角も数字と読む）でも、バイトの境目で割って窓が終わらない（版 3.152.1）
fn stamp_key(part: &str, stamp: &str) -> KeyOut {
    let cs: Vec<char> = stamp.chars().collect();
    let cut = |a: usize, b: usize| -> String { cs.get(a..b).map(|x| x.iter().collect()).unwrap_or_default() };
    let d = NaiveDate::parse_from_str(&cut(0, 10), "%Y-%m-%d").ok();
    match part {
        "year" => (cut(0, 4), vec![n(0), s(cut(0, 4))], format!("{}年", cut(0, 4))),
        "ym" => (cut(0, 7), vec![n(0), s(cut(0, 7))], format!("{}/{}", cut(0, 4), cut(5, 7))),
        "date" => (cut(0, 10), vec![n(0), s(cut(0, 10))], day_label(&cut(0, 10))),
        "month" => (cut(5, 7), vec![n(0), s(cut(5, 7))], format!("{}月", cut(5, 7).parse::<u32>().unwrap_or(0))),
        "weekday" => {
            let w = d.map(|d| d.weekday().num_days_from_monday()).unwrap_or(0);
            (w.to_string(), vec![n(0), n(w)], WD[w as usize].into())
        }
        "hour" if cs.len() < 13 => (String::new(), vec![n(1), s("")], "時刻なし".into()),
        "hour" => (cut(11, 13), vec![n(0), s(cut(11, 13))], format!("{}時", cut(11, 13).parse::<u32>().unwrap_or(0))),
        _ => (String::new(), vec![n(1), s("")], BLANK.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_width_digits_in_the_time_do_not_split_a_character() {
        // 14 桁の値の時刻の桁が全角でも、to_datetime は `2024-01-01 １２:３４:５６` を返す。時の切り出しでバイトの境目を割らない
        let stamp = pyfmt::to_datetime(&Py::Text("20240101１２３４５６"), &Py::None).expect("読めるはず");
        assert!(!stamp.is_ascii(), "全角の桁が残る形のはず: {stamp}");
        let (key, _, label) = stamp_key("hour", &stamp);
        assert_eq!(key, "１２");
        assert_eq!(label, "0時", "全角の数字は読めず 0 時（これまでの答え）");
        // 半角の値は、これまでどおり
        let (key, _, label) = stamp_key("hour", "2024-01-01 07:30:00");
        assert_eq!((key.as_str(), label.as_str()), ("07", "7時"));
        assert_eq!(stamp_key("hour", "2024-01-01").2, "時刻なし");
        assert_eq!(stamp_key("date", "2024-01-01 07:30:00").0, "2024-01-01");
    }
}

fn is_day(d: &Dim) -> bool {
    (d.column == "@workday" && d.part.is_empty()) || (d.column != "@workday" && d.part == "date")
}

/// 月で絞れる段の番号。無ければ None
fn day_dim(dims: &[Dim]) -> Option<usize> {
    if dims.first().is_some_and(is_day) {
        return Some(0);
    }
    if dims.len() > 1 && dims[0].part == "ym" && dims[1].column == dims[0].column && is_day(&dims[1]) {
        return Some(1);
    }
    None
}

// ------------------------------------------------------------------ 期間
/// 確かめた期間
#[derive(Debug, Clone)]
pub struct Period {
    pub column: String,
    pub kind: String,
    pub n: i64,
    from: Option<String>,
    to: Option<String>,
}

impl Period {
    fn json(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("column".into(), json!(self.column));
        m.insert("kind".into(), json!(self.kind));
        m.insert("n".into(), json!(self.n));
        if let (Some(f), Some(t)) = (&self.from, &self.to) {
            m.insert("from".into(), json!(f));
            m.insert("to".into(), json!(t));
        }
        m
    }
}

/// 整数に読む（偽の値・読めない値は既定 d。読み方は Python の int()）
fn py_int_or(v: Option<&Value>, d: i64) -> i64 {
    match v {
        // 版 3.104.0 から pyfmt::py_int_of の 1 つ（i64 に入らない数は端へ。前と同じ）
        Some(x) if json_truthy(x) => pyfmt::py_int_of(x.into()).map_or(d, |n| n.saturating()),
        _ => d,
    }
}

pub fn clean_period(p: Option<&Value>) -> R<Option<Period>> {
    let Some(Value::Object(p)) = p else { return Ok(None) };
    if !p.get("kind").is_some_and(json_truthy) {
        return Ok(None);
    }
    let (kind, col) = (py_s(p.get("kind")), py_s(p.get("column")));
    if !PERIODS.iter().any(|(k, _)| *k == kind) {
        return invalid("期間の種類が違います。");
    }
    if col.is_empty() {
        return invalid("期間で絞る日付の列を選んでください。");
    }
    let n = py_int_or(p.get("n"), 7);
    let (from, to) = if kind == "range" { (Some(iso_day(p.get("from"))), Some(iso_day(p.get("to")))) } else { (None, None) };
    Ok(Some(Period { column: col, kind, n, from, to }))
}

/// 期間の種類 → (はじめ, おわり)
pub fn period_range(p: &Period, today: &str) -> R<(String, String)> {
    if p.kind == "range" {
        let (f, t) = (p.from.clone().unwrap_or_default(), p.to.clone().unwrap_or_default());
        let a = if f.is_empty() { t.clone() } else { f.clone() };
        let b = if t.is_empty() { f } else { t };
        if a.is_empty() {
            return invalid("期間の日付（から・まで）を入れてください。");
        }
        return Ok(if a <= b { (a, b) } else { (b, a) });
    }
    let Some(d) = iso_date(today) else { return Err(Fail::Down(format!("Invalid isoformat string: {}", pyfmt::str_repr(today)))) };
    let one = |x: NaiveDate| (ymd(x), ymd(x));
    Ok(match p.kind.as_str() {
        "today" => one(d),
        "yesterday" => one(d - Days::days(1)),
        "days" => {
            let k = (if p.n == 0 { 7 } else { p.n }).clamp(1, PERIOD_MAX_DAYS);
            (ymd(d - Days::days(k - 1)), ymd(d))
        }
        "days_before" => {
            let k = (if p.n == 0 { 7 } else { p.n }).clamp(1, PERIOD_MAX_DAYS);
            (ymd(d - Days::days(k)), ymd(d - Days::days(1)))
        }
        "months" => {
            let back = (if p.n == 0 { 3 } else { p.n }).clamp(1, 120) - 1;
            let t = d.year() as i64 * 12 + d.month() as i64 - 1 - back;
            (ymd(NaiveDate::from_ymd_opt(t.div_euclid(12) as i32, t.rem_euclid(12) as u32 + 1, 1).unwrap()), ymd(d))
        }
        "this_year" => (ymd(NaiveDate::from_ymd_opt(d.year(), 1, 1).unwrap()), ymd(d)),
        "last_year" => {
            (ymd(NaiveDate::from_ymd_opt(d.year() - 1, 1, 1).unwrap()), ymd(NaiveDate::from_ymd_opt(d.year() - 1, 12, 31).unwrap()))
        }
        "years" => {
            let back = (if p.n == 0 { 3 } else { p.n }).clamp(1, 10) - 1;
            (ymd(NaiveDate::from_ymd_opt(d.year() - back as i32, 1, 1).unwrap()), ymd(d))
        }
        "this_month" => (ymd(d.with_day(1).unwrap()), ymd(d)),
        "last_month" => {
            let last = d.with_day(1).unwrap() - Days::days(1);
            (ymd(last.with_day(1).unwrap()), ymd(last))
        }
        "month" => {
            let back = (if p.n == 0 { 1 } else { p.n }).clamp(1, 120);
            let t = d.year() as i64 * 12 + d.month() as i64 - 1 - back;
            let (y, m) = (t.div_euclid(12), t.rem_euclid(12));
            let first = NaiveDate::from_ymd_opt(y as i32, m as u32 + 1, 1).unwrap();
            let next = NaiveDate::from_ymd_opt((y + (m + 1) / 12) as i32, ((m + 1) % 12) as u32 + 1, 1).unwrap();
            (ymd(first), ymd(next - Days::days(1)))
        }
        _ => return invalid("期間の種類が違います。"),
    })
}

/// 読む問い（`read_rows_capped` の引数）: 表・SELECT の列の並び（空なら行数だけ）・" WHERE …"（無ければ空）・条件の値
#[derive(Clone, Copy)]
pub struct Select<'a> {
    pub table: &'a str,
    pub sel: &'a str,
    pub wh: &'a str,
    pub params: &'a [SqlValue],
}

/// 当たる行を読む（集計の open_part と稼働の operation.rs が同じ流れ。版 3.151.1）。`sel` は SELECT の列の並び（空なら列は読まず行数だけ）、
/// `wh` は " WHERE …"（無ければ空）、`cap` は読んでよい行の上限、`too_many(当たる行の数)` は上限を超えたときの誤りの文。
/// 前は「WHERE 付きの COUNT(*) で数えてから、同じ WHERE で SELECT」と同じ行を 2 回走査していた（先絞りの述語の評価が重く、1 ファイル 6 万行で
/// それぞれ約 20 ms）。表全体の行の数（述語なしの COUNT は約 2 ms）が上限以下なら、当たる行も上限以下と決まるので、WHERE 付きの COUNT は省く。
/// 表全体が上限を超えるとき・列を読まないとき（行数だけが答え）は、今までと同じく WHERE 付きの COUNT で確かめてから読む（誤りの文・数は同じ）。
/// 版 3.152.0: `mem`（列の写しの頼み。検索・フィルタ・計算列・明細を使わない問いだけが渡す）があり、写しを使える大きさの表なら、ファイルを読まずに
/// 窓のメモリの写し（colcache.rs）から作る（同じ行。順は rowid の順で、索引つきの表では今の SQL の道が索引の順に返すことがあり、並びが違う場合がある。
/// 集計の値は並びによらない。使えなければ以下の SQL の道）
pub fn read_rows_capped(
    c: &rusqlite::Connection,
    q: &Select,
    cap: i64,
    too_many: impl Fn(i64) -> String,
    mem: Option<&crate::colcache::Ask>,
) -> R<Vec<Vec<Own>>> {
    let Select { table, sel, wh, params } = *q;
    let count_only = sel.is_empty();
    let whole_n: Option<i64> = if count_only {
        None
    } else {
        Some(c.query_row(&format!("SELECT COUNT(*) FROM {}", qi(table)), [], |r| r.get(0)).map_err(|e| down(sql_err(e)))?)
    };
    if let (Some(ask), Some(whole)) = (mem, whole_n) {
        if let Some(rows) = crate::colcache::rows(c, ask, whole) {
            // 写しは先絞りまで済んだ行（SQL の道の WHERE 付きの COUNT と同じ数）
            if rows.len() as i64 > cap {
                return invalid(too_many(rows.len() as i64));
            }
            return Ok(rows);
        }
    }
    if whole_n.is_none_or(|w| w > cap) {
        let total: i64 = c
            .query_row(&format!("SELECT COUNT(*) FROM {}{wh}", qi(table)), rusqlite::params_from_iter(params.iter()), |r| r.get(0))
            .map_err(|e| down(sql_err(e)))?;
        if total > cap {
            return invalid(too_many(total));
        }
        if count_only {
            return Ok(vec![vec![]; total as usize]);
        }
    }
    let read = || -> Result<Vec<Vec<Own>>, rusqlite::Error> {
        let mut st = c.prepare(&format!("SELECT {sel} FROM {}{wh}", qi(table)))?;
        let n = st.column_count();
        let mut rows = st.query(rusqlite::params_from_iter(params.iter()))?;
        let mut out = vec![];
        while let Some(r) = rows.next()? {
            out.push((0..n).map(|i| r.get_ref(i).map(Own::of_ref)).collect::<Result<Vec<_>, _>>()?);
        }
        Ok(out)
    };
    read().map_err(|e| {
        // 読めなかった（条件の式の誤り・無い関数など）: 前の形は先の COUNT で落ちて、その文を返していた。誤りの文を変えないよう、同じ COUNT を引き直して、
        // それが落ちればその文を返す（誤りの道は冷たいので引き直しても構わない）。COUNT が通るなら読む側の誤りをそのまま返す
        let counted = c.query_row(&format!("SELECT COUNT(*) FROM {}{wh}", qi(table)), rusqlite::params_from_iter(params.iter()), |r| {
            r.get::<_, i64>(0)
        });
        down(sql_err(counted.err().unwrap_or(e)))
    })
}

/// 期間の先絞りの範囲（稼働の operation.rs も使う）
pub(crate) fn period_bounds_pub(span: Option<&(String, String)>) -> Option<(String, String)> {
    period_bounds(span)
}

/// 期間の先絞り（稼働の operation.rs も使う）
pub(crate) fn period_prefilter_pub(col: &str, span: Option<&(String, String)>) -> Option<(String, Vec<SqlValue>)> {
    period_prefilter(col, span)
}

/// 計算列を接続に登録する → (名前 → SQL の式, 計算列の並び, 読めない計算列)（稼働の operation.rs も使う）
pub(crate) fn calc_exprs_pub(
    c: &rusqlite::Connection,
    calc: Option<&Calc>,
    cs: &[String],
    conv: &Arc<Tables>,
) -> R<(Exprs, Vec<String>, Vec<String>)> {
    calc_exprs(c, calc, cs, conv).map(|(e, o, b, _)| (e, o, b))
}

/// 千の位の区切り（稼働の operation.rs も使う）
pub(crate) fn commas_pub(n: i64) -> String {
    commas(n)
}

/// 期間の先絞りの範囲（前後 PRE_MARGIN 日の余白つき。SQL の先絞りとメモリの写しの絞り〈colcache.rs〉が同じ範囲を使う）
pub(crate) fn period_bounds(span: Option<&(String, String)>) -> Option<(String, String)> {
    let (lo, hi) = span?;
    let at = |x: &str, k: i64| NaiveDate::parse_from_str(x, "%Y-%m-%d").map(|d| ymd(d + Days::days(k))).unwrap_or_default();
    Some((at(lo, -PRE_MARGIN), at(hi, PRE_MARGIN)))
}

/// 期間の先絞り
fn period_prefilter(col: &str, span: Option<&(String, String)>) -> Option<(String, Vec<SqlValue>)> {
    let (lo, hi) = period_bounds(span)?;
    let t = format!("CAST({} AS TEXT)", qi(col));
    Some((
        format!(
            "({q} IS NULL OR NOT ({t} GLOB '{PRE_GLOB}') OR (substr({t}, 1, 4) || '-' || substr({t}, 6, 2) || '-' || substr({t}, 9, 2)) BETWEEN ? AND ?)",
            q = qi(col)
        ),
        vec![SqlValue::Text(lo), SqlValue::Text(hi)],
    ))
}

// ------------------------------------------------------------------ 数える
/// 作業実績のとき（作業日・直・ロット数の決め方）
#[derive(Debug, Clone)]
pub struct Work {
    pub clock: Clock,
    pub basis: String,
    pub start: String,
}

/// 数える 1 つのファイル
#[derive(Debug, Clone)]
pub struct Part {
    pub path: PathBuf,
    pub table: String,
    pub preferred_table: String,
    pub candidates: &'static [&'static str],
    pub work: Option<Work>,
    pub equip: Option<Equip>,
    pub name: String,
    pub lot_col: Option<String>,
}

/// 問い合わせ（query_many の引数。rows・cols・measures・filters は JSON の字）
pub struct Ask<'a> {
    pub search: &'a str,
    pub filters: &'a str,
    pub rows: &'a str,
    pub cols: &'a str,
    pub measures: &'a str,
    pub today: NaiveDate,
    pub month: &'a str,
    pub box_col: &'a str,
    pub period: Option<&'a Value>,
    pub now: NaiveDateTime,
    pub calc: Option<&'a Calc>,
    pub conv: &'a Arc<Tables>,
    pub equips: &'a [String],
    pub egroups: Option<&'a Value>,
    pub sets: Option<&'a Value>,
    /// 作った基準の数（版 3.103.0）
    pub bases: Option<&'a Value>,
    /// 明細（版 3.126.0）: このセルの元の行も返す
    pub drill: Option<&'a Drill>,
    /// 流れの列の表（版 3.171.0。flow.rs。パネルが流れの列を使うときだけ、作業実績のダッシュボードが作って渡す）
    pub flow: Option<&'a crate::flow::Table>,
}

/// 明細（版 3.126.0。利用者の改良依頼 2026-11-17 の 7: ダッシュボードの数から元の行を一時的に見る。Excel のピボットのドリルダウン）。
/// セルの行・列の鍵（答えの cells の r・c と同じ字）で、数えるときと同じ鍵の決まり（日付のまとめ・区間・作業日・直・設備の読みそろえ・
/// 設備グループ）を通った行だけを選ぶ。小計・総計は鍵が短いだけで同じ道
#[derive(Debug, Clone, Default)]
pub struct Drill {
    pub r: Vec<String>,
    pub c: Vec<String>,
    /// 上位 N に入らなかった行（その他）: 行の葉（全部の段の鍵）がこれに無い行。r は空
    pub keep: Option<HashSet<Vec<String>>>,
    /// 行の鍵のどれか（版 3.136.0。長期推移の年の棒: その年の月の行の鍵をまとめて。r は空）: 行の鍵の頭がこのどれかと同じ行
    pub rs: Option<Vec<Vec<String>>>,
    /// 値の番号（確かめに数え直す値）
    pub m: usize,
    /// 並べ替え（列・大きい順）
    pub sort: Option<(String, bool)>,
    pub offset: usize,
    pub limit: usize,
    /// 明細の中を更に絞る（版 3.141.0。再分析で押した所: 列＝値の並び。全部に合う行だけ）
    pub path: Vec<DrillCond>,
    /// 明細の行を階層に分けて数える（版 3.141.0。再分析の段。空なら分けない）
    pub group: Vec<DrillCol>,
    /// 階層の数え方（件数・ロット数・数の列の合計・平均）
    pub val: DrillVal,
}

/// 明細の列（版 3.141.0）: 列の名前と、日付の区切り（"" そのまま・"y" 年・"ym" 年月・"ymd" 年月日）。"@part" はファイル（設備）の名前
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DrillCol {
    pub column: String,
    pub part: String,
}

/// 明細の絞り（版 3.141.0）: 列（区切り込み）の値の字が value と同じ
#[derive(Debug, Clone, Default)]
pub struct DrillCond {
    pub col: DrillCol,
    pub value: String,
}

/// 階層の数え方（版 3.141.0）: agg は count・lots・sum・avg（sum・avg は column の数）
#[derive(Debug, Clone, Default)]
pub struct DrillVal {
    pub agg: String,
    pub column: String,
}

/// 再分析の階層の段の上限・1 つの段のまとまりの上限（超えた分は「ほか」に足す）・木の節の上限（超えた所から下は畳む）
pub const DRILL_GROUP_MAX: usize = 4;
pub const DRILL_KIDS_MAX: usize = 200;
pub const DRILL_NODES_MAX: usize = 20_000;
/// ファイル（設備）の名前の列（明細の行がいくつかのファイルにまたがるとき）
pub const DRILL_PART_COL: &str = "@part";

/// 明細の値の字（絞り・階層の鍵。空は ""）
fn own_text(v: &Own) -> String {
    match v {
        Own::None | Own::Blob(_) => String::new(),
        Own::Int(i) => i.to_string(),
        Own::Float(_) => own_json(v).to_string(),
        Own::Text(t) => t.clone(),
    }
}

/// 明細の値の数（合計・平均。字の数は桁の区切りを外して読む。読めなければ無し）
fn own_num(v: &Own) -> Option<f64> {
    match v {
        Own::Int(i) => Some(*i as f64),
        Own::Float(f) => f.is_finite().then_some(*f),
        Own::Text(t) => t.trim().replace(',', "").parse::<f64>().ok().filter(|f| f.is_finite()),
        _ => None,
    }
}

/// 日付の区切り（版 3.141.0）: 2026-12-04・2026/12/4・2026-12-04 08:00 の頭の年・月・日を読み、年（y）・年月（ym）・年月日（ymd）の字にそろえる。
/// 読めない字はそのまま（日付でない列に区切りを付けても、値で分ける）
pub fn drill_part(text: &str, part: &str) -> String {
    let t = text.trim();
    if part.is_empty() {
        return text.to_string();
    }
    let mut it = t.split(['-', '/', ' ', 'T', '.']);
    let y = it.next().unwrap_or("");
    if y.len() != 4 || !y.bytes().all(|b| b.is_ascii_digit()) {
        return t.to_string();
    }
    let num2 = |s: Option<&str>| -> Option<u32> {
        let d: String = s?.chars().take_while(char::is_ascii_digit).collect();
        if d.is_empty() || d.len() > 2 {
            return None;
        }
        d.parse().ok()
    };
    match part {
        "y" => y.to_string(),
        "ym" => match num2(it.next()) {
            Some(m) if (1..=12).contains(&m) => format!("{y}-{m:02}"),
            _ => t.to_string(),
        },
        "ymd" => match (num2(it.next()), num2(it.next())) {
            (Some(m), Some(d)) if (1..=12).contains(&m) && (1..=31).contains(&d) => format!("{y}-{m:02}-{d:02}"),
            _ => t.to_string(),
        },
        _ => t.to_string(),
    }
}

/// 再分析の木を作る材料: 行ごとの段の鍵・ロットの番号・数
struct TreeCx<'a> {
    keys: Vec<Vec<String>>,
    lks: Vec<u64>,
    nums: Vec<Option<f64>>,
    lots_on: bool,
    val: &'a DrillVal,
    group: &'a [DrillCol],
}

impl TreeCx<'_> {
    /// 行の集まりの数: 行の数・ロット数・値
    fn stat(&self, idx: &[usize]) -> Value {
        let n = idx.len();
        let lots = if self.lots_on { idx.iter().map(|&i| self.lks[i]).collect::<HashSet<_>>().len() } else { n };
        let xs: Vec<f64> = idx.iter().filter_map(|&i| self.nums[i]).collect();
        let sum: f64 = xs.iter().sum();
        let v = match self.val.agg.as_str() {
            "lots" => json!(lots),
            "sum" => serde_json::Number::from_f64(sum).map(Value::Number).unwrap_or(Value::Null),
            "avg" if !xs.is_empty() => serde_json::Number::from_f64(sum / xs.len() as f64).map(Value::Number).unwrap_or(Value::Null),
            "avg" => Value::Null,
            _ => json!(n),
        };
        json!({"n": n, "lots": lots, "v": v})
    }
    /// lv 段目で分けた節（日付の区切りの段は鍵の順・ほかは値の大きい順）。多すぎる段の残りは「ほか」の 1 節に、木の節の上限を超えたら下を畳む
    fn build(&self, idx: &[usize], lv: usize, budget: &mut usize, cut: &mut bool) -> Vec<Value> {
        let mut by: Vec<(String, Vec<usize>)> = vec![];
        let mut at: HashMap<&str, usize> = HashMap::new();
        for &i in idx {
            let k = self.keys[i][lv].as_str();
            match at.get(k) {
                Some(&j) => by[j].1.push(i),
                None => {
                    at.insert(k, by.len());
                    by.push((k.to_string(), vec![i]));
                }
            }
        }
        let mut nodes: Vec<(String, Vec<usize>, Value)> = by
            .into_iter()
            .map(|(k, ix)| {
                let st = self.stat(&ix);
                (k, ix, st)
            })
            .collect();
        let date = !self.group[lv].part.is_empty();
        let vnum = |x: &Value| x["v"].as_f64().unwrap_or(f64::NEG_INFINITY);
        nodes.sort_by(|a, b| {
            let key = || match (a.0.is_empty(), b.0.is_empty()) {
                (true, false) => std::cmp::Ordering::Greater, // 空は後ろ
                (false, true) => std::cmp::Ordering::Less,
                _ => own_cmp(&key_own(&a.0), &key_own(&b.0)),
            };
            if date {
                key()
            } else {
                vnum(&b.2).partial_cmp(&vnum(&a.2)).unwrap_or(std::cmp::Ordering::Equal).then_with(key)
            }
        });
        let rest: Vec<usize> = nodes.iter().skip(DRILL_KIDS_MAX).flat_map(|x| x.1.iter().copied()).collect();
        let rest_groups = nodes.len().saturating_sub(DRILL_KIDS_MAX);
        nodes.truncate(DRILL_KIDS_MAX);
        let mut out = vec![];
        for (k, ix, mut st) in nodes {
            st["k"] = json!(k);
            *budget = budget.saturating_sub(1);
            if lv + 1 < self.group.len() {
                if *budget > 0 {
                    st["kids"] = json!(self.build(&ix, lv + 1, budget, cut));
                } else {
                    *cut = true;
                }
            }
            out.push(st);
        }
        if rest_groups > 0 {
            let mut st = self.stat(&rest);
            st["k"] = Value::Null;
            st["other"] = json!(rest_groups);
            out.push(st);
        }
        out
    }
}

/// 鍵の字の比べ方（数の字は数で）
fn key_own(k: &str) -> Own {
    if let Ok(i) = k.parse::<i64>() {
        return Own::Int(i);
    }
    match k.parse::<f64>() {
        Ok(f) if f.is_finite() => Own::Float(f),
        _ => Own::Text(k.to_string()),
    }
}

/// 明細に返す行の上限（1 回の問い合わせ）と、一覧で開くときに渡す行の番号の上限
pub const DRILL_PAGE_MAX: usize = 5000;
pub const DRILL_ROWIDS_MAX: usize = 50_000;
const DRILL_ROWID: &str = "\u{1}rowid";

/// 明細の 1 つの値 → JSON（数は数・字は字・空は null）
fn own_json(v: &Own) -> Value {
    match v {
        Own::None => Value::Null,
        Own::Int(i) => json!(i),
        Own::Float(f) => serde_json::Number::from_f64(*f).map(Value::Number).unwrap_or(Value::Null),
        Own::Text(t) => json!(t),
        Own::Blob(b) => json!(format!("（{} バイトのデータ）", b.len())),
    }
}

/// 明細の並べ替えの比べ方（数どうしは数で・ほかは字で。空は後ろ）
fn own_cmp(a: &Own, b: &Own) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    let num = |v: &Own| match v {
        Own::Int(i) => Some(*i as f64),
        Own::Float(f) => Some(*f),
        Own::Text(t) => t.trim().parse::<f64>().ok(),
        _ => None,
    };
    match (a, b) {
        (Own::None, Own::None) => Equal,
        (Own::None, _) => Greater,
        (_, Own::None) => Less,
        _ => match (num(a), num(b)) {
            (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(Equal),
            _ => a.py().py_str().cmp(&b.py().py_str()),
        },
    }
}

struct State {
    name: String,
    table: String,
    dims: Vec<Dim>,
    nr: usize,
    ms: Vec<Map<String, Value>>,
    pos: Vec<(i64, i64)>,
    mpos: Vec<i64>,
    bpos: i64,
    lots_by: &'static str,
    kpos: (i64, i64),
    ppos: (i64, i64),
    start: String,
    data: Vec<Vec<Own>>,
    clock: Option<Clock>,
    basis: String,
    equip: Option<Equip>,
    epos: i64,
    ignored: Vec<String>,
    places: HashMap<(Mk, Mk), (String, i64)>,
    /// 基準の数（版 3.103.0）: 作業日・直の列（作業実績は作業開始と時刻・データ元は日付の列）と設備の列・期間の範囲
    cpos: (i64, i64),
    upos: i64,
    range: Option<(String, String)>,
    /// 明細（版 3.126.0）: 返す列と読む位置・行の番号の位置（無ければ -1）
    show: Vec<(String, i64)>,
    rid: i64,
}

/// 計算列の名前 → SQL の式・計算列の並び（読めない物も）・読めない計算列・係
type CalcExprs = (Exprs, Vec<String>, Vec<String>, Option<CalcColumns>);

/// 計算列を接続に登録する → (計算列の名前 → SQL の式, 計算列の並び〈読めない物も〉, 読めない計算列, 係)
fn calc_exprs(c: &rusqlite::Connection, calc: Option<&Calc>, cs: &[String], conv: &Arc<Tables>) -> R<CalcExprs> {
    let Some(calc) = calc else { return Ok((Exprs::new(), vec![], vec![], None)) };
    let exprs = formula::register(c, calc, cs, conv, qi).map_err(|e| down(sql_err(e)))?;
    let cc = CalcColumns::new(calc, cs);
    let broken = cc.calcs.iter().filter(|x| cc.broken(x)).cloned().collect();
    let order = cc.calcs.clone();
    Ok((exprs, order, broken, Some(cc)))
}

fn open_part(
    part: &Part,
    a: &Ask,
    period: Option<&Period>,
    need_equip: bool,
    span: Option<&(String, String)>,
    own: &[OwnBase],
) -> R<State> {
    #[cfg(any(test, feature = "testing"))]
    crate::slow::wait("open", &part.name); // 試験と撮る道具だけ（版 3.118.3。src/slow.rs の open）
    let work = part.work.as_ref();
    let c = connect_ro(&part.path).map_err(down)?;
    let names = lotlist::tables(&c).map_err(down)?;
    let t =
        if names.contains(&part.table) { part.table.clone() } else { lotlist::pick_table(&names, &part.preferred_table, part.candidates) };
    if t.is_empty() {
        return Err(down("表が 1 つもありません。".into()));
    }
    let raw_cs = lotlist::dedup(&lotlist::raw_columns(&c, &t).map_err(down)?);
    let mine = a.calc.and_then(|x| x.for_part(&part.name)); // その設備の式（版 3.74.0）
                                                            // 流れの列（版 3.171.0）: 行の番号から表を引く式。計算列の式からも元の列と同じに読める（計算列の引数の列を式に差し替える）。
                                                            // 同じ名前の元の列・計算列があれば、そちらを使う
    let flow: Vec<(String, String)> = match a.flow.filter(|_| part.work.is_some()).zip(lotlist::rowid_name(&c, &t, &raw_cs)) {
        Some((ft, rid)) => crate::flow::register(&c, ft, &part.name, rid)
            .map_err(|e| down(sql_err(e)))?
            .into_iter()
            .filter(|(name, _)| !raw_cs.contains(name) && !mine.as_ref().is_some_and(|m| m.formulas.iter().any(|(n, _)| n == name)))
            .collect(),
        None => vec![],
    };
    let mut seen_cs = raw_cs.clone();
    seen_cs.extend(flow.iter().map(|(n, _)| n.clone()));
    let (mut exprs, mut calcs, broken, _) = calc_exprs(&c, mine.as_ref(), &seen_cs, a.conv)?;
    for e in exprs.values_mut() {
        for (name, sql) in &flow {
            *e = e.replace(&qi(name), sql);
        }
    }
    for (name, sql) in flow {
        exprs.insert(name.clone(), sql);
        calcs.push(name);
    }
    let used: HashSet<String> = filter_items(a.rows)
        .iter()
        .chain(filter_items(a.cols).iter())
        .chain(filter_items(a.measures).iter())
        .map(|d| py_s(d.get("column")))
        .collect();
    let mut bad: Vec<&String> = broken.iter().filter(|b| used.contains(*b)).collect();
    bad.sort();
    if !bad.is_empty() {
        return invalid(format!(
            "計算列「{}」の式が読めません（一覧の「表示列」で式を直してください）。",
            bad.iter().map(|x| x.as_str()).collect::<Vec<_>>().join("」「")
        ));
    }
    let mut cs = raw_cs.clone();
    cs.extend(calcs.iter().filter(|x| exprs.contains_key(*x) && !raw_cs.contains(x)).cloned());
    let start = work.map(|w| worksum::start_column(&cs, &w.start)).unwrap_or_default();
    let tcol = if start.is_empty() { String::new() } else { worksum::time_column(&cs, &start) };
    let equip = part.equip.clone().filter(|e| e.column().is_empty() || cs.iter().any(|x| x == e.column()));
    let rd = clean_dims(a.rows, &cs, !start.is_empty(), equip.is_some())?;
    let cd = clean_dims(a.cols, &cs, !start.is_empty(), equip.is_some())?;
    let ms = clean_measures(a.measures, &cs, &capacity::names_of(own))?;
    let (fixed, _) = capacity::uses(&ms, own);
    if !a.box_col.is_empty() && !cs.iter().any(|x| x == a.box_col) {
        return invalid(format!("箱ひげの列「{}」がありません。", a.box_col));
    }
    if let Some(p) = period {
        if p.column != "@workday" && !cs.contains(&p.column) {
            return invalid(format!("期間で絞る列「{}」がありません。", p.column));
        }
        if p.column == "@workday" && start.is_empty() {
            return invalid("作業日の期間は作業実績だけで使えます。");
        }
    }
    let ignored: Vec<String> = filter_items(a.filters)
        .iter()
        .filter(|f| !matches!(f.get("op").and_then(Value::as_str), Some("tuple_in" | "rowid_in")))
        .map(|f| py_s(f.get("column")))
        .filter(|col| !col.is_empty() && !cs.contains(col))
        .collect();
    let (mut where_parts, mut params) =
        lotlist::search_filter_where(&c, &t, &raw_cs, a.search, a.filters, a.today, &exprs).map_err(down)?;
    let plain = where_parts.is_empty(); // 検索・フィルタが無い（あとから足す期間の先絞りだけ）。列の写しを使える条件の 1 つ（版 3.152.0）
    let pcol = period.map(|p| if p.column == "@workday" { start.clone() } else { p.column.clone() }).unwrap_or_default();
    if !pcol.is_empty() && raw_cs.contains(&pcol) {
        if let Some((w, wp)) = period_prefilter(&pcol, span) {
            where_parts.push(w);
            params.extend(wp);
        }
    }
    let wh = if where_parts.is_empty() { String::new() } else { format!(" WHERE {}", where_parts.join(" AND ")) };
    let lot = lotlist::lot_column(&cs, part.lot_col.as_deref());
    let mut need: Vec<String> = vec![];
    let mut use_col = |col: &str| -> i64 {
        if col.is_empty() {
            return -1;
        }
        if let Some(i) = need.iter().position(|x| x == col) {
            return i as i64;
        }
        need.push(col.into());
        need.len() as i64 - 1
    };
    let epos = match &equip {
        Some(e) if need_equip => use_col(e.column()),
        _ => -1,
    };
    let dims: Vec<Dim> = rd.iter().chain(cd.iter()).cloned().collect();
    let mut pos = vec![];
    for d in &dims {
        if WORK_DIMS.contains(&d.column.as_str()) {
            pos.push((use_col(&start), use_col(&tcol)));
        } else if d.column == EQUIP_DIM || d.column == EGROUP_DIM {
            pos.push((use_col(equip.as_ref().map(|e| e.column()).unwrap_or("")), -1));
        } else {
            pos.push((use_col(&d.column), -1));
        }
    }
    let mpos: Vec<i64> = ms.iter().map(|m| use_col(m["column"].as_str().unwrap_or(""))).collect();
    let bpos = use_col(a.box_col);
    let lots_by = if !start.is_empty() {
        "work"
    } else if !lot.is_empty() {
        "lot"
    } else {
        ""
    };
    let kpos = match lots_by {
        "work" => (use_col(&start), use_col(&tcol)),
        "lot" => (use_col(&lot), -1),
        _ => (-1, -1),
    };
    let ppos = match period {
        Some(p) if p.column == "@workday" => (use_col(&start), use_col(&tcol)),
        Some(p) => (use_col(&p.column), -1),
        None => (-1, -1),
    };
    // 基準の数（版 3.103.0。前の版と同じ順で確かめる）
    let (mut cpos, mut upos) = ((-1, -1), -1);
    if !fixed.is_empty() {
        if !start.is_empty() {
            cpos = (use_col(&start), use_col(&tcol));
        } else {
            let lack: Vec<&str> = capacity::NEED_SHIFT.iter().copied().filter(|x| fixed.contains(*x)).collect();
            if !lack.is_empty() {
                return invalid(format!(
                    "基準の数「{}」は、作業日と直のある作業実績だけで使えます（このデータは直が分かりません）。",
                    lack.join("」「")
                ));
            }
            let day_col = match period {
                Some(p) if p.column != "@workday" => p.column.clone(),
                _ => dims
                    .iter()
                    .find(|d| cs.contains(&d.column) && DATE_PARTS.contains(&d.part.as_str()))
                    .map(|d| d.column.clone())
                    .unwrap_or_default(),
            };
            if day_col.is_empty() {
                return invalid("稼働日を数える日付の列がありません（期間で絞るか、日付の列を年月日・年月などで段に置いてください）。");
            }
            cpos = (use_col(&day_col), -1);
        }
        if let Some(e) = &equip {
            if !e.column().is_empty() {
                upos = use_col(e.column());
            }
        }
    }
    // 明細（版 3.126.0）: 元の列（と使える計算列）を全部読み、行の番号（一覧で開く）も読む
    let rid_name = lotlist::rowid_name(&c, &t, &raw_cs);
    let mut show = vec![];
    let mut rid = -1;
    if a.drill.is_some() {
        for col in raw_cs.iter().chain(calcs.iter().filter(|x| exprs.contains_key(*x) && !raw_cs.contains(x))) {
            let p = use_col(col);
            show.push((col.clone(), p));
        }
        if rid_name.is_some() {
            rid = use_col(DRILL_ROWID);
        }
    }
    let sel = need
        .iter()
        .map(|x| if x == DRILL_ROWID { rid_name.unwrap_or("rowid").to_string() } else { exprs.get(x).cloned().unwrap_or_else(|| qi(x)) })
        .collect::<Vec<_>>()
        .join(", ");
    // 列の写し（colcache.rs）を使える問い: 検索・フィルタ・計算列・明細が無い（使う列がどれも元の列）。先絞りの範囲は SQL の先絞りと同じ（period_bounds）
    let period_ask = (!pcol.is_empty() && raw_cs.contains(&pcol)).then(|| period_bounds(span)).flatten();
    let cols: Vec<Option<String>> = need.iter().map(|x| Some(x.clone())).collect();
    let usable = crate::colcache::usable(plain && a.drill.is_none(), &cols, |x| x == DRILL_ROWID || exprs.contains_key(x));
    let ask = usable.then(|| crate::colcache::Ask {
        path: &part.path,
        table: &t,
        cols: &cols,
        period: period_ask.as_ref().map(|(lo, hi)| (pcol.as_str(), lo.as_str(), hi.as_str())),
    });
    let data = read_rows_capped(&c, &Select { table: &t, sel: &sel, wh: &wh, params: &params }, MAX_ROWS, too_many_text, ask.as_ref())?;
    Ok(State {
        name: part.name.clone(),
        table: t,
        nr: rd.len(),
        dims,
        ms,
        pos,
        mpos,
        bpos,
        lots_by,
        kpos,
        ppos,
        start,
        data,
        clock: work.map(|w| w.clock.clone()),
        basis: work.map(|w| w.basis.clone()).unwrap_or_else(|| "work".into()),
        equip,
        epos,
        ignored,
        places: HashMap::new(),
        cpos,
        upos,
        range: None,
        show,
        rid,
    })
}

/// 明細（版 3.126.0）: この行の鍵（段ごとの番号）が、セルの行・列の鍵の頭と同じか（その他は、行の葉が上位に無いか）
fn drill_hit(dr: &Drill, ks: &[u32], ids: &[Ids], nr: usize) -> bool {
    let key = |i: usize| ids[i].keys[ks[i] as usize].0.as_str();
    if dr.r.len() > nr || nr + dr.c.len() > ks.len() {
        return false;
    }
    if dr.r.iter().enumerate().any(|(i, k)| key(i) != k) || dr.c.iter().enumerate().any(|(i, k)| key(nr + i) != k) {
        return false;
    }
    if let Some(rs) = &dr.rs {
        if !rs.iter().any(|r| r.len() <= nr && r.iter().enumerate().all(|(i, k)| key(i) == k)) {
            return false;
        }
    }
    match &dr.keep {
        Some(keep) => !keep.contains(&(0..nr).map(|i| key(i).to_string()).collect::<Vec<_>>()),
        None => true,
    }
}

/// 明細の答え: 列・その頁の行（列の並びの配列）・行の数・ロット数・数え直した値・セルの数・ファイルごとの行の数と行の番号
#[allow(clippy::too_many_arguments)]
fn drill_answer(
    dr: &Drill,
    states: &[State],
    picked: &[(usize, usize)],
    lks: &[u64],
    count: i64,
    lots: i64,
    again: Vec<Value>,
    raw: Option<Vec<aggregate::Cell>>,
    cell: Option<Vec<aggregate::Cell>>,
) -> Value {
    let mut columns: Vec<String> = vec![];
    for st in states {
        for (c, _) in &st.show {
            if !columns.contains(c) {
                columns.push(c.clone());
            }
        }
    }
    let val = |pi: usize, ri: usize, col: &str| -> &Own {
        let st = &states[pi];
        st.show.iter().find(|(c, _)| c == col).map(|(_, p)| get(&st.data[ri], *p)).unwrap_or(&Own::None)
    };
    // 再分析（版 3.141.0）: 押して絞った所（path）に合う行だけにし、行の数・ロット数・行の番号もその行で数える
    let key_of = |pi: usize, ri: usize, c: &DrillCol| -> String {
        if c.column == DRILL_PART_COL {
            states[pi].name.clone()
        } else {
            drill_part(&own_text(val(pi, ri, &c.column)), &c.part)
        }
    };
    let lots_on = states.iter().all(|s| !s.lots_by.is_empty());
    let keep: Vec<usize> =
        (0..picked.len()).filter(|&i| dr.path.iter().all(|cd| key_of(picked[i].0, picked[i].1, &cd.col) == cd.value)).collect();
    let (picked, lks): (Vec<(usize, usize)>, Vec<u64>) = keep.iter().map(|&i| (picked[i], lks.get(i).copied().unwrap_or(i as u64))).unzip();
    let all = count;
    let (count, lots) = if dr.path.is_empty() {
        (count, lots)
    } else {
        (picked.len() as i64, if lots_on { lks.iter().collect::<HashSet<_>>().len() as i64 } else { picked.len() as i64 })
    };
    let tree = (!dr.group.is_empty()).then(|| {
        let group = &dr.group[..dr.group.len().min(DRILL_GROUP_MAX)];
        let cx = TreeCx {
            keys: picked.iter().map(|&(pi, ri)| group.iter().map(|c| key_of(pi, ri, c)).collect()).collect(),
            lks: lks.clone(),
            nums: picked
                .iter()
                .map(|&(pi, ri)| if dr.val.column.is_empty() { None } else { own_num(val(pi, ri, &dr.val.column)) })
                .collect(),
            lots_on,
            val: &dr.val,
            group,
        };
        let all_ix: Vec<usize> = (0..picked.len()).collect();
        let (mut budget, mut cut) = (DRILL_NODES_MAX, false);
        let nodes = cx.build(&all_ix, 0, &mut budget, &mut cut);
        let mut t = cx.stat(&all_ix);
        t["nodes"] = json!(nodes);
        t["cut"] = json!(cut);
        t["levels"] = json!(group.iter().map(|c| json!({"column": c.column, "part": c.part})).collect::<Vec<_>>());
        t["val"] = json!({"agg": if dr.val.agg.is_empty() { "count" } else { dr.val.agg.as_str() }, "column": dr.val.column});
        t
    });
    let picked = &picked[..];
    let mut order: Vec<(usize, usize)> = picked.to_vec();
    if let Some((col, desc)) = &dr.sort {
        if columns.contains(col) {
            order.sort_by(|a, b| {
                let o = own_cmp(val(a.0, a.1, col), val(b.0, b.1, col));
                if *desc {
                    o.reverse()
                } else {
                    o
                }
            });
        }
    }
    let limit = if dr.limit == 0 { 500 } else { dr.limit.min(DRILL_PAGE_MAX) };
    let rows: Vec<Value> = order
        .iter()
        .skip(dr.offset)
        .take(limit)
        .map(|&(pi, ri)| {
            let mut r: Vec<Value> = columns.iter().map(|c| own_json(val(pi, ri, c))).collect();
            if states.len() > 1 {
                r.push(json!(states[pi].name));
            }
            Value::Array(r)
        })
        .collect();
    let mut parts: Vec<Value> = vec![];
    for (pi, st) in states.iter().enumerate() {
        let mine: Vec<usize> = picked.iter().filter(|x| x.0 == pi).map(|x| x.1).collect();
        if mine.is_empty() {
            continue;
        }
        let ids: Value = if st.rid >= 0 && mine.len() <= DRILL_ROWIDS_MAX {
            json!(mine.iter().map(|&ri| own_json(get(&st.data[ri], st.rid))).collect::<Vec<_>>())
        } else {
            Value::Null
        };
        parts.push(json!({"name": st.name, "table": st.table, "rows": mine.len(), "rowids": ids}));
    }
    let cells = |v: Option<Vec<aggregate::Cell>>| {
        v.map(|x| json!(x.iter().map(|c| c.map(N::json).unwrap_or(Value::Null)).collect::<Vec<_>>())).unwrap_or(Value::Null)
    };
    let mut out = json!({
        "columns": columns, "multi": states.len() > 1, "rows": rows, "offset": dr.offset, "total": count, "lots": lots,
        "again": again, "raw": cells(raw), "cell": cells(cell), "m": dr.m, "parts": parts,
        "equipColumn": states.iter().find_map(|s| s.equip.as_ref().map(|e| e.column().to_string()).filter(|c| !c.is_empty())),
    });
    if !dr.path.is_empty() {
        out["all"] = json!(all); // 押した数の行の数（絞る前）
    }
    if let Some(t) = tree {
        out["tree"] = t;
    }
    out
}

pub(crate) fn commas(n: i64) -> String {
    let t = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in t.chars().enumerate() {
        if i > 0 && (t.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 {
        format!("-{out}")
    } else {
        out
    }
}

fn part_today(st_clock: Option<&Clock>, basis: &str, period: &Period, now: NaiveDateTime) -> String {
    let stamp = now.format("%Y-%m-%d %H:%M:%S").to_string();
    let day = match (period.column.as_str(), st_clock) {
        ("@workday", Some(c)) => c.place(&stamp, basis).0,
        _ => String::new(),
    };
    if day.is_empty() {
        ymd(now.date())
    } else {
        day
    }
}

fn get(row: &[Own], i: i64) -> &Own {
    static NONE: Own = Own::None;
    if i >= 0 {
        &row[i as usize]
    } else {
        &NONE
    }
}

struct Acc3 {
    count: i64,
    /// ロットの鍵の番号の集まり（同じファイルの同じ鍵は同じ番号・鍵が空の行は 1 行ずつ別の番号）
    lots: HashSet<u64>,
    accs: Vec<Acc>,
}

/// 1 つのファイル
pub fn query(part: Part, a: &Ask) -> R<Value> {
    query_many(vec![part], a)
}

/// いくつかのファイルを 1 つの集計にまとめる（前の版と同じ答え）
pub fn query_many(parts: Vec<Part>, a: &Ask) -> R<Value> {
    let t0 = Instant::now();
    let period = clean_period(a.period)?;
    let multi = parts.len() > 1;
    let pick: HashSet<String> = a.equips.iter().filter(|x| !pyfmt::strip(x).is_empty()).map(|x| normalize_part(x)).collect();
    let groups =
        a.egroups.filter(|g| json_truthy(g)).map(|g| EquipGroups::new(g.get("groups"), &py_s(g.get("rest")), &py_s(g.get("other"))));
    let gsets: HashMap<String, EquipGroups> = a
        .sets
        .and_then(Value::as_object)
        .map(|m| m.iter().map(|(k, v)| (k.clone(), EquipGroups::new(Some(v), "keep", ""))).collect())
        .unwrap_or_default();
    let need_equip = !pick.is_empty() || groups.as_ref().is_some_and(|g| g.on() && g.rest == "hide");
    let own = capacity::clean_own(a.bases).unwrap_or_default();
    let mut states: Vec<State> = vec![];
    let mut skipped: Vec<Value> = vec![];
    let total = parts.len();
    for (i, part) in parts.iter().enumerate() {
        crate::progress::step("read", i, total); // 読み終えたファイル i / total（版 3.97.0）
        let got = (|| {
            let span = match &period {
                Some(p) => Some(period_range(
                    p,
                    &part_today(
                        part.work.as_ref().map(|w| &w.clock),
                        part.work.as_ref().map(|w| w.basis.as_str()).unwrap_or("work"),
                        p,
                        a.now,
                    ),
                )?),
                None => None,
            };
            open_part(part, a, period.as_ref(), need_equip, span.as_ref(), &own)
        })();
        match got {
            Ok(s) => states.push(s),
            Err(e) if multi => skipped.push(json!({"name": part.name, "error": e.text()})),
            Err(e) => return Err(e),
        }
    }
    if states.is_empty() {
        let tail: String = skipped
            .iter()
            .take(3)
            .map(|x| format!(" {}: {}", x["name"].as_str().unwrap_or(""), x["error"].as_str().unwrap_or("")))
            .collect();
        return invalid(format!("数えられるファイルがありません。{tail}"));
    }
    crate::progress::step("count", 0, 0);
    let mut dims = states[0].dims.clone();
    let (nr, nc) = (states[0].nr, dims.len() - states[0].nr);
    let ms = states[0].ms.clone();
    let groups_on = groups.as_ref().filter(|g| g.on());
    // 設備で絞る（選んだ設備・まとめで数えない設備）。設備を見分けられない元は絞れない（知らせる）
    let mut equip_ignored = false;
    if need_equip {
        for st in states.iter_mut() {
            let Some(eq) = st.equip.clone() else {
                equip_ignored = true;
                continue;
            };
            let dim = Dim::plain(EQUIP_DIM, "");
            let none = HashMap::new();
            let mut ek = Keyer::new(&dim, None, "work", Some(&eq), 0, false, None, &none);
            let mut ids = Ids::default();
            let mut places = HashMap::new();
            let epos = st.epos;
            st.data.retain(|r| {
                let i = ek.key(get(r, epos), &Own::None, &mut ids, &mut places);
                let name = &ids.keys[i].2;
                (pick.is_empty() || pick.contains(&normalize_part(name))) && groups_on.is_none_or(|g| g.keeps(name))
            });
        }
    }
    // 期間で絞る
    let mut ranges: Vec<(String, String)> = vec![];
    if let Some(p) = &period {
        let pdim = Dim::plain(&p.column, if p.column == "@workday" { "" } else { "date" });
        let none = HashMap::new();
        for st in states.iter_mut() {
            let (lo, hi) = period_range(p, &part_today(st.clock.as_ref(), &st.basis, p, a.now))?;
            let mut places = std::mem::take(&mut st.places);
            let mut ids = Ids::default();
            {
                let mut pk = Keyer::new(&pdim, st.clock.as_ref(), &st.basis, None, 0, false, None, &none);
                let (x, y) = st.ppos;
                st.data.retain(|r| {
                    let i = pk.key(get(r, x), get(r, y), &mut ids, &mut places);
                    let k = &ids.keys[i].0;
                    let k = if k.is_empty() { "~" } else { k.as_str() };
                    lo.as_str() <= k && k <= hi.as_str()
                });
            }
            st.places = places;
            st.range = Some((lo.clone(), hi.clone()));
            if !ranges.contains(&(lo.clone(), hi.clone())) {
                ranges.push((lo, hi));
            }
        }
    }
    // 月で絞る
    let dd = day_dim(&dims[..nr]);
    let month = if dd.is_some() { a.month.to_string() } else { String::new() };
    let mut months: BTreeSet<String> = BTreeSet::new();
    if let Some(dd) = dd {
        let none = HashMap::new();
        for st in states.iter_mut() {
            let mut places = std::mem::take(&mut st.places);
            let mut ids = Ids::default();
            let mk_of: Vec<String> = {
                let mut dk = Keyer::new(&dims[dd], st.clock.as_ref(), &st.basis, st.equip.as_ref(), 0, false, None, &none);
                let (x, y) = st.pos[dd];
                st.data
                    .iter()
                    .map(|r| {
                        let i = dk.key(get(r, x), get(r, y), &mut ids, &mut places);
                        ids.keys[i].0.chars().take(7).collect()
                    })
                    .collect()
            };
            st.places = places;
            months.extend(mk_of.iter().filter(|m| !m.is_empty()).cloned());
            if !month.is_empty() {
                let mut it = mk_of.iter();
                st.data.retain(|_| it.next().is_some_and(|m| *m == month));
            }
        }
    }
    // 区間の幅・起点（全部のファイルの値で決める）
    let mut bins = vec![];
    let mut stats = Map::new();
    #[allow(clippy::needless_range_loop)] // 段の番号 i で、ファイルごとの読む列（st.pos[i]）も引く
    for i in 0..dims.len() {
        if dims[i].part != "bin" {
            continue;
        }
        let vals: Vec<f64> =
            states.iter().flat_map(|st| st.data.iter().filter_map(move |r| worksum::num(&get(r, st.pos[i].0).py()))).collect();
        let (lo, hi) = if vals.is_empty() {
            (0.0, 1.0)
        } else {
            (vals.iter().copied().fold(f64::INFINITY, f64::min), vals.iter().copied().fold(f64::NEG_INFINITY, f64::max))
        };
        let d = &mut dims[i];
        if d.width.is_none_or(|w| w.f() == 0.0) {
            d.width = Some(nice_width(lo, hi, vals.len()));
            d.auto = true;
        }
        let w = d.width.unwrap();
        if d.origin.is_none() {
            let k = (lo / w.f()).floor();
            d.origin = Some(match w {
                N::I(wi) => N::I(k as i64 * wi),
                N::F(wf) => N::F(k * wf),
            });
        }
        bins.push(json!({"dim": i, "column": d.column, "width": w.json(), "origin": d.origin.unwrap().json(), "auto": d.auto, "min": lo, "max": hi}));
        stats.insert(d.column.clone(), describe(&vals).unwrap_or(Value::Null));
    }
    let lots_on = ms.iter().any(|m| m["agg"] == "lots");
    // 基準の数（版 3.103.0）: 使う値があれば、セルごと・設備ごとに（作業日, 直）と作業日をためる
    let (fixed, mine) = capacity::uses(&ms, &own);
    let mut base = if fixed.is_empty() {
        None
    } else {
        let ds = dims.iter().map(|d| (d.column.clone(), d.part.clone())).collect();
        let pc = period.as_ref().map(|p| p.column.as_str()).unwrap_or("");
        let mut b = Cells::new(fixed, &mine, &own, ds, nr, pc, multi);
        base_units(&mut b, &states, &dims, &pick, groups_on, &gsets, multi);
        Some(b)
    };
    let mut outside = 0usize; // 作業日はあるが直の分からない行（直の外・時刻なし。稼働直に入らない）
                              // 1 行ずつ鍵を作り、行・列の段の頭の組（小計・総計）ごとに数える
    let mut ids: Vec<Ids> = (0..dims.len()).map(|_| Ids::default()).collect();
    let mut cells: HashMap<Vec<u32>, usize> = HashMap::new();
    let mut accs: Vec<(Vec<u32>, Acc3)> = vec![];
    let mut box_at: HashMap<Vec<u32>, usize> = HashMap::new();
    let mut box_vals: Vec<(Vec<u32>, Vec<f64>)> = vec![];
    let mut lot_ids: HashMap<(usize, worksum::LotKey), u64> = HashMap::new();
    let text_at: Vec<bool> = ms.iter().map(|m| m["agg"].as_str() == Some("distinct")).collect(); // 元の字が要る値（種類の数）
    let (mut key, mut vals, mut texts): (Vec<u32>, Vec<Option<f64>>, Vec<Option<String>>) = (vec![], vec![], vec![]);
    let mut next_lot = 0u64;
    let mut count = 0usize;
    // 明細（版 3.126.0）: 選んだ行（ファイルの番目・行の番目）と、選んだ行だけで数え直した数
    let mut picked: Vec<(usize, usize)> = vec![];
    let mut picked_lk: Vec<u64> = vec![]; // 選んだ行のロットの番号（再分析で絞った後のロット数。版 3.141.0）
    let mut again =
        Acc3 { count: 0, lots: HashSet::new(), accs: ms.iter().map(|m| Acc::new(m["agg"].as_str().unwrap_or("count"))).collect() };
    for (pi, st) in states.iter_mut().enumerate() {
        let mut places = std::mem::take(&mut st.places);
        {
            let mut keyers: Vec<Keyer> =
                dims.iter().map(|d| Keyer::new(d, st.clock.as_ref(), &st.basis, st.equip.as_ref(), pi, multi, groups_on, &gsets)).collect();
            count += st.data.len();
            let mut ks = vec![0u32; dims.len()];
            let uk_dim = Dim::plain(EQUIP_DIM, "");
            let none_sets = HashMap::new();
            let ukey = (st.upos >= 0).then(|| Keyer::new(&uk_dim, None, "work", st.equip.as_ref(), 0, false, None, &none_sets));
            let segs: Option<Vec<String>> = st.clock.as_ref().map(|c| c.segments.iter().map(|g| g.name.clone()).collect());
            for (ri, row) in st.data.iter().enumerate() {
                for (i, kr) in keyers.iter_mut().enumerate() {
                    let (x, y) = st.pos[i];
                    ks[i] = kr.key(get(row, x), get(row, y), &mut ids[i], &mut places) as u32;
                }
                // 基準の数: その行の作業日と直・設備
                let bu = base.as_mut().map(|b| {
                    let (x, y) = st.cpos;
                    let (day, idx) = if !st.start.is_empty() {
                        let pk = (mk(get(row, x)), mk(get(row, y)));
                        match places.get(&pk) {
                            Some(g) => g.clone(),
                            None => {
                                let stamp = pyfmt::to_datetime(&get(row, x).py(), &get(row, y).py()).unwrap_or_default();
                                st.clock.as_ref().map(|c| c.place(&stamp, &st.basis)).unwrap_or((String::new(), worksum::NO_TIME))
                            }
                        }
                    } else {
                        let d = pyfmt::to_datetime(&get(row, x).py(), &Py::None).map(|t| t[..10].to_string()).unwrap_or_default();
                        (d, -2)
                    };
                    let name = match &ukey {
                        Some(k) => k.equip_name(get(row, st.upos)),
                        None => st.name.clone(),
                    };
                    (b.unit(pi, &name, segs.clone(), st.range.clone()), day, idx)
                });
                if bu.as_ref().is_some_and(|(_, day, idx)| !st.start.is_empty() && !day.is_empty() && *idx < 0) {
                    outside += 1;
                }
                let lk = if !st.lots_by.is_empty() {
                    let (x, y) = st.kpos;
                    let k = if st.lots_by == "work" {
                        worksum::work_lot_key(&get(row, x).py(), &get(row, y).py())
                    } else {
                        let p = get(row, x).py();
                        worksum::LotKey::Text(if p.truthy() { pyfmt::strip(&p.py_str()).to_uppercase() } else { String::new() })
                    };
                    if k.is_empty() {
                        next_lot += 1;
                        next_lot
                    } else {
                        *lot_ids.entry((pi, k)).or_insert_with(|| {
                            next_lot += 1;
                            next_lot
                        })
                    }
                } else {
                    next_lot += 1;
                    next_lot
                };
                // 1 行ごとの値と元の字（器は使い回す。元の字は種類の数だけが使う。版 3.169.0）
                vals.clear();
                texts.clear();
                for (j, &p) in st.mpos.iter().enumerate() {
                    let v = get(row, p);
                    let none = *v == Own::None;
                    vals.push(if none { None } else { worksum::num(&v.py()) });
                    texts.push(if none || !text_at[j] { None } else { Some(v.py().py_str()) });
                }
                if st.bpos >= 0 {
                    if let Some(f) = worksum::num(&get(row, st.bpos).py()) {
                        let k: Vec<u32> = ks[..nr].to_vec();
                        let at = *box_at.entry(k.clone()).or_insert_with(|| {
                            box_vals.push((k, vec![]));
                            box_vals.len() - 1
                        });
                        box_vals[at].1.push(f);
                    }
                }
                for ra in 0..=nr {
                    for cb in 0..=nc {
                        key.clear();
                        key.push(ra as u32);
                        key.push(cb as u32);
                        key.extend_from_slice(&ks[..ra]);
                        key.extend_from_slice(&ks[nr..nr + cb]);
                        let at = match cells.get(key.as_slice()) {
                            Some(&i) => i,
                            None => {
                                cells.insert(key.clone(), accs.len());
                                accs.push((
                                    key.clone(),
                                    Acc3 {
                                        count: 0,
                                        lots: HashSet::new(),
                                        accs: ms.iter().map(|m| Acc::new(m["agg"].as_str().unwrap_or("count"))).collect(),
                                    },
                                ));
                                accs.len() - 1
                            }
                        };
                        if let (Some(b), Some((u, day, idx))) = (base.as_mut(), bu.as_ref()) {
                            b.add(&accs[at].0, *u, day, *idx);
                        }
                        let acc = &mut accs[at].1;
                        acc.count += 1;
                        if !st.lots_by.is_empty() && lots_on {
                            acc.lots.insert(lk);
                        }
                        for (j, f) in vals.iter().enumerate() {
                            acc.accs[j].add(*f, texts[j].as_deref());
                        }
                    }
                }
                // 明細（版 3.126.0）: このセルの鍵の頭と同じ行を選び、選んだ行だけで同じ数え方をし直す（確かめ）
                if let Some(dr) = a.drill {
                    if drill_hit(dr, &ks, &ids, nr) {
                        picked.push((pi, ri));
                        picked_lk.push(lk);
                        again.count += 1;
                        if !st.lots_by.is_empty() && lots_on {
                            again.lots.insert(lk);
                        }
                        for (j, f) in vals.iter().enumerate() {
                            again.accs[j].add(*f, texts[j].as_deref());
                        }
                    }
                }
            }
        }
        st.places = places;
    }
    let lots_by = if states.iter().all(|s| !s.lots_by.is_empty()) { states[0].lots_by } else { "" };
    // 鍵の並び（段ごと）と、いちばん下の段の数の上限
    let orders: Vec<Vec<usize>> = ids
        .iter()
        .map(|d| {
            let mut ix: Vec<usize> = (0..d.keys.len()).collect();
            ix.sort_by(|&x, &y| sk_cmp(&d.keys[x].1, &d.keys[y].1));
            ix
        })
        .collect();
    let mut truncated = json!({"rows": false, "cols": false});
    let mut alive: Vec<bool> = vec![true; accs.len()];
    for (axis, n, lim, off) in [("rows", nr, MAX_ROW_KEYS, 0usize), ("cols", nc, MAX_COL_KEYS, nr)] {
        if n == 0 {
            continue;
        }
        let part_of = |key: &Vec<u32>| -> Vec<u32> {
            let (ra, cb) = (key[0] as usize, key[1] as usize);
            if axis == "rows" {
                key[2..2 + ra].to_vec()
            } else {
                key[2 + ra..2 + ra + cb].to_vec()
            }
        };
        let full = |key: &Vec<u32>| key[0] as usize == nr && key[1] as usize == nc;
        let mut leaves: Vec<Vec<u32>> = vec![];
        let mut seen: HashSet<Vec<u32>> = HashSet::new();
        for (k, _) in accs.iter() {
            if full(k) {
                let p = part_of(k);
                if seen.insert(p.clone()) {
                    leaves.push(p);
                }
            }
        }
        if leaves.len() > lim {
            let rank: Vec<HashMap<usize, usize>> =
                (0..n).map(|i| orders[off + i].iter().enumerate().map(|(r, &k)| (k, r)).collect()).collect();
            leaves.sort_by_key(|p| p.iter().enumerate().map(|(i, k)| rank[i][&(*k as usize)]).collect::<Vec<_>>());
            let keep: HashSet<Vec<u32>> = leaves.iter().take(lim).cloned().collect();
            truncated[axis] = json!(leaves.len());
            for (i, (k, _)) in accs.iter().enumerate() {
                let p = part_of(k);
                if p.len() == n && !keep.contains(&p) {
                    alive[i] = false;
                }
            }
        }
    }
    let label_of = |dim: usize, id: u32| -> String { ids[dim].keys[id as usize].0.clone() };
    let envs: Vec<capacity::Env> = match &base {
        Some(b) => accs.iter().zip(&alive).filter(|(_, ok)| **ok).map(|((k, _), _)| b.env(k, &label_of)).collect(),
        None => vec![],
    };
    let mut out_cells: Vec<OutCell> = accs
        .iter()
        .zip(&alive)
        .filter(|(_, ok)| **ok)
        .enumerate()
        .map(|(ci, ((k, acc), _))| {
            let (ra, cb) = (k[0] as usize, k[1] as usize);
            let r = k[2..2 + ra].iter().enumerate().map(|(i, id)| label_of(i, *id)).collect();
            let c = k[2 + ra..2 + ra + cb].iter().enumerate().map(|(i, id)| label_of(nr + i, *id)).collect();
            let v = ms
                .iter()
                .enumerate()
                .map(|(j, m)| {
                    aggregate::clean_cell(match m["agg"].as_str().unwrap_or("") {
                        "base" => envs.get(ci).and_then(|e| e.get(m["base"].as_str().unwrap_or("")).copied().flatten()),
                        "count" => Some(N::I(acc.count)),
                        "lots" => Some(N::I(if lots_by.is_empty() { acc.count } else { acc.lots.len() as i64 })),
                        _ => acc.accs[j].value(m),
                    })
                })
                .collect();
            OutCell { r, c, v }
        })
        .collect();
    let order_keys: Vec<Vec<String>> =
        orders.iter().enumerate().map(|(i, o)| o.iter().map(|&k| ids[i].keys[k].0.clone()).collect()).collect();
    // 割る数のある値の、計算の前の総計
    let pre: Option<Vec<aggregate::Cell>> = if ms.iter().any(|m| m.get("per").and_then(Value::as_str).is_some_and(|s| !s.is_empty())) {
        out_cells.iter().find(|x| x.r.is_empty() && x.c.is_empty()).map(|x| x.v.clone())
    } else {
        None
    };
    // 明細（版 3.126.0）: 値の計算・見せ方を当てる前のセルの数（選んだ行で数え直した数と比べる）
    // 長期推移の年の棒（rs。版 3.136.0）: その年の月のセルの計（足せる値〈件数・合計〉だけ。ロット数は月をまたぐロットを 2 度数えるので無し）
    let drill_raw: Option<Vec<aggregate::Cell>> = a.drill.filter(|d| d.keep.is_none()).and_then(|d| match &d.rs {
        None => out_cells.iter().find(|x| x.r == d.r && x.c == d.c).map(|x| x.v.clone()),
        Some(rs) => {
            let hit: Vec<&aggregate::OutCell> = out_cells.iter().filter(|x| x.c == d.c && rs.contains(&x.r)).collect();
            Some(
                (0..ms.len())
                    .map(|j| match ms[j]["agg"].as_str().unwrap_or("") {
                        "sum" | "count" => {
                            // 値の無いセルだけなら無し（明細から数えた数も無し）
                            let vs: Vec<N> = hit.iter().filter_map(|x| x.v[j]).collect();
                            (!vs.is_empty()).then(|| N::sum(vs))
                        }
                        _ => None,
                    })
                    .collect(),
            )
        }
    });
    aggregate::apply_expr_env(&mut out_cells, &ms, &envs, &capacity::names_of(&own));
    aggregate::apply_show(&mut out_cells, &ms, nr, &order_keys);
    for x in out_cells.iter_mut() {
        for v in x.v.iter_mut() {
            *v = aggregate::clean_cell(*v);
        }
    }
    let leaves: HashSet<Vec<u32>> =
        accs.iter().zip(&alive).filter(|((k, _), ok)| **ok && k[0] as usize == nr).map(|((k, _), _)| k[2..2 + nr].to_vec()).collect();
    let boxes: Vec<Value> = if a.box_col.is_empty() {
        vec![]
    } else {
        box_vals
            .iter()
            .filter(|(k, _)| leaves.contains(k))
            .filter_map(|(k, v)| {
                let mut b = box_stats(v)?;
                b["r"] = json!(k.iter().enumerate().map(|(i, id)| label_of(i, *id)).collect::<Vec<_>>());
                Some(b)
            })
            .collect()
    };
    let note = if !lots_by.is_empty() || !lots_on {
        ""
    } else {
        "ロットを見分ける列（作業開始・ロット番号）が無いので、ロット数は行の数です。"
    };
    let ignored: BTreeSet<String> = states.iter().flat_map(|s| s.ignored.iter().cloned()).collect();
    let cell_json =
        |x: &OutCell| json!({"r": x.r, "c": x.c, "v": x.v.iter().map(|v| v.map(N::json).unwrap_or(Value::Null)).collect::<Vec<_>>()});
    let labels: Vec<Value> = ids.iter().map(|d| Value::Object(d.keys.iter().map(|(k, _, l)| (k.clone(), json!(l))).collect())).collect();
    let mut out = json!({
        "table": states[0].table, "count": count,
        "dims": {"rows": dims[..nr].iter().map(Dim::json).collect::<Vec<_>>(), "cols": dims[nr..].iter().map(Dim::json).collect::<Vec<_>>()},
        "measures": ms.iter().map(|m| { let mut x = m.clone(); x.insert("name".into(), json!(aggregate::name(m))); Value::Object(x) }).collect::<Vec<_>>(),
        "orders": order_keys, "labels": labels, "cells": out_cells.iter().map(cell_json).collect::<Vec<_>>(), "truncated": truncated,
        "bins": bins, "stats": stats, "box": a.box_col, "boxes": boxes, "lotsBy": lots_by, "start": states[0].start, "note": note,
        "months": months.into_iter().collect::<Vec<_>>(), "month": month, "ignoredFilters": ignored.into_iter().collect::<Vec<_>>(),
        "equipIgnored": equip_ignored, "timing": {"server": t0.elapsed().as_millis() as u64},
    });
    if let Some(b) = &base {
        out["bases"] = bases_info(b, &own, &dims, nr, &states, a.now, &label_of);
        if outside > 0 && capacity::NEED_SHIFT.iter().any(|x| b.fixed.contains(*x)) {
            out["bases"]["outside"] = json!(outside);
        }
    }
    if let Some(pre) = pre {
        out["pre"] = json!(pre.iter().map(|v| v.map(N::json).unwrap_or(Value::Null)).collect::<Vec<_>>());
    }
    if let Some(dr) = a.drill {
        let cell = if dr.keep.is_some() || dr.rs.is_some() {
            None
        } else {
            out_cells.iter().find(|x| x.r == dr.r && x.c == dr.c).map(|x| x.v.clone())
        };
        let again_v: Vec<Value> = ms
            .iter()
            .enumerate()
            .map(|(j, m)| {
                let v = match m["agg"].as_str().unwrap_or("") {
                    "base" => None, // 基準の数は勤務体系から数える（行から数え直せない）
                    "count" => Some(N::I(again.count)),
                    "lots" => Some(N::I(if lots_by.is_empty() { again.count } else { again.lots.len() as i64 })),
                    _ => again.accs[j].value(m),
                };
                aggregate::clean_cell(v).map(N::json).unwrap_or(Value::Null)
            })
            .collect();
        out["drill"] = drill_answer(
            dr,
            &states,
            &picked,
            &picked_lk,
            again.count,
            if lots_by.is_empty() { again.count } else { again.lots.len() as i64 },
            again_v,
            drill_raw,
            cell,
        );
    }
    if let Some(p) = &period {
        let name = if p.kind != "month" || ranges.is_empty() {
            PERIODS.iter().find(|(k, _)| *k == p.kind).map(|(_, n)| n.to_string()).unwrap_or_default()
        } else {
            let f = &ranges[0].0;
            format!("{}年{}月", f[..4].parse::<i64>().unwrap_or(0), f[5..7].parse::<i64>().unwrap_or(0))
        };
        let mut m = p.json();
        m.insert("name".into(), json!(name));
        m.insert("ranges".into(), json!(ranges.iter().map(|(a, b)| json!({"from": a, "to": b})).collect::<Vec<_>>()));
        out["period"] = Value::Object(m);
    }
    if states.iter().any(|s| s.clock.is_some()) {
        let mut names: Vec<String> = vec![];
        for seg in states.iter().filter_map(|s| s.clock.as_ref()).flat_map(|c| c.segments.iter()) {
            if !names.contains(&seg.name) {
                names.push(seg.name.clone());
            }
        }
        out["shifts"] = json!(names);
    }
    if multi {
        out["parts"] = json!(states
            .iter()
            .map(|s| json!({"name": s.name, "table": s.table, "count": s.data.len(),
                            "shifts": s.clock.as_ref().map(|c| c.segments.iter().map(|g| g.name.clone()).collect::<Vec<_>>()).unwrap_or_default()}))
            .collect::<Vec<_>>());
        out["skipped"] = json!(skipped);
    }
    Ok(out)
}

/// 足す設備を先に並べる: 作業実績はファイルごとに 1 つ。設備の段の鍵も決める
fn base_units(
    b: &mut Cells,
    states: &[State],
    dims: &[Dim],
    pick: &HashSet<String>,
    groups: Option<&EquipGroups>,
    gsets: &HashMap<String, EquipGroups>,
    multi: bool,
) {
    let uk_dim = Dim::plain(EQUIP_DIM, "");
    let none = HashMap::new();
    for (pi, st) in states.iter().enumerate() {
        let segs: Option<Vec<String>> = st.clock.as_ref().map(|c| c.segments.iter().map(|g| g.name.clone()).collect());
        if !st.start.is_empty() || st.upos < 0 {
            b.unit(pi, &st.name, segs, st.range.clone());
        } else {
            let ek = Keyer::new(&uk_dim, None, "work", st.equip.as_ref(), 0, false, None, &none);
            for row in &st.data {
                b.unit(pi, &ek.equip_name(get(row, st.upos)), segs.clone(), st.range.clone());
            }
        }
    }
    let eds = b.equip_dims.clone();
    for u in b.units.iter_mut() {
        let named = Equip::Name(u.name.clone());
        for &i in &eds {
            let g = if dims[i].column == EQUIP_DIM { groups } else { None };
            let k = Keyer::new(&dims[i], None, "work", Some(&named), u.pi, multi, g, gsets);
            u.ekeys.push(k.make(&Own::Text(u.name.clone()), &Own::None, &mut HashMap::new()).0);
        }
    }
    b.hidden = b
        .units
        .iter()
        .enumerate()
        .filter(|(_, u)| (!pick.is_empty() && !pick.contains(&normalize_part(&u.name))) || groups.is_some_and(|g| !g.keeps(&u.name)))
        .map(|(j, _)| j)
        .collect();
}

/// 答えの基準の数の手がかり: 使った数・作った数・勤務体系の無い設備・途中の月
fn bases_info(
    b: &Cells,
    own: &[OwnBase],
    dims: &[Dim],
    nr: usize,
    states: &[State],
    now: NaiveDateTime,
    name_of: &dyn Fn(usize, u32) -> String,
) -> Value {
    let mut info = json!({
        "fixed": capacity::FIXED.iter().filter(|x| b.fixed.contains(**x)).collect::<Vec<_>>(),
        "own": own.iter().filter(|o| b.own.iter().any(|x| x.name == o.name)).map(|o| o.json.clone()).collect::<Vec<_>>(),
    });
    let no_shift: Vec<&str> = b.units.iter().filter(|u| u.spd == Some(0)).map(|u| u.name.as_str()).collect();
    if !no_shift.is_empty() && capacity::NEED_SHIFT.iter().any(|x| b.fixed.contains(*x)) {
        info["noShift"] = json!(no_shift);
    }
    let stamp = now.format("%Y-%m-%d %H:%M:%S").to_string();
    let ends: Vec<&String> = states.iter().filter_map(|s| s.range.as_ref().map(|r| &r.1)).collect();
    let stop = if !ends.is_empty() {
        ends.iter().map(|x| x.as_str()).max().unwrap_or("").to_string()
    } else {
        states
            .iter()
            .map(|s| {
                let d = s.clock.as_ref().map(|c| c.place(&stamp, &s.basis).0).unwrap_or_default();
                if d.is_empty() {
                    ymd(now.date())
                } else {
                    d
                }
            })
            .max()
            .unwrap_or_default()
    };
    let begin = states.iter().filter_map(|s| s.range.as_ref().map(|r| r.0.clone())).min().unwrap_or_default();
    let spans = b.spans();
    let mut partial = Map::new();
    for (i, d) in dims.iter().enumerate() {
        if d.part != "ym" {
            continue;
        }
        let mut got: std::collections::BTreeMap<String, (String, String)> = std::collections::BTreeMap::new();
        for (k, (lo, hi)) in &spans {
            let (ra, cb) = (k[0] as usize, k[1] as usize);
            let key = if i < nr { (i < ra).then(|| name_of(i, k[2 + i])) } else { (i - nr < cb).then(|| name_of(i, k[2 + ra + i - nr])) };
            let Some(key) = key.filter(|x| !x.is_empty()) else { continue };
            let e = got.entry(key).or_insert_with(|| (lo.clone(), hi.clone()));
            if *lo < e.0 {
                e.0 = lo.clone();
            }
            if *hi > e.1 {
                e.1 = hi.clone();
            }
        }
        let mut keep = Map::new();
        for (k, (lo, hi)) in got {
            if let Some((a, z)) = capacity::key_span("ym", &k) {
                if (a <= stop && stop < z) || (!begin.is_empty() && a < begin && begin <= z) {
                    keep.insert(k, json!([lo, hi]));
                }
            }
        }
        if !keep.is_empty() {
            partial.insert(i.to_string(), Value::Object(keep));
        }
    }
    if !partial.is_empty() {
        info["partial"] = Value::Object(partial);
    }
    info
}

// ------------------------------------------------------------------ カラムの札（版 3.99.0）
/// 札の種類を数える上限（1,000 を超えたら「1,000 種類以上」。前の版と同じ）
pub const KINDS_MAX: usize = 1001;
/// 値の見本の数（前の版と同じ）
pub const SAMPLES: usize = 3;

/// 同じ値の見分け（SortKey の答え）。整数と同じ大きさの小数は同じ値（1 と 1.0。前の版と同じ見分け）
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum KeyV {
    I(i64),
    F(u64),
    T(String),
    B(Vec<u8>),
}

impl KeyV {
    fn of(v: SqlValue) -> Option<KeyV> {
        Some(match v {
            SqlValue::Null => return None,
            SqlValue::Integer(i) => KeyV::I(i),
            SqlValue::Real(f) => {
                if f.fract() == 0.0 && (-9.223_372_036_854_775e18..9.223_372_036_854_775e18).contains(&f) && (f as i64) as f64 == f {
                    KeyV::I(f as i64)
                } else {
                    KeyV::F(f.to_bits())
                }
            }
            SqlValue::Text(t) => KeyV::T(t),
            SqlValue::Blob(b) => KeyV::B(b),
        })
    }
}

/// 1 つのファイルの 1 列の札の材料（合わせる前）
#[derive(Debug, Clone)]
pub struct FieldSet {
    pub column: String,
    pub calc: bool,
    pub broken: bool,
    /// 同じ値の見分け（SortKey）の集合（KINDS_MAX で止める）
    pub keys: HashSet<KeyV>,
    /// 空欄（SortKey が NULL）がある
    pub blank: bool,
    /// 空欄でない値の先頭 sample 個がみな数か（値が無ければ None）
    pub numeric: Option<bool>,
    pub date: bool,
    /// 計算列: 先頭 60 個の 8 割が日付
    pub dated: bool,
    /// 先頭 60 個の 8 割が日付と時刻（作業の時刻として読める: operation::stamp_value）か、日付の列で時刻が別の列にある（〜日付 と 〜時刻）。版 3.162.0
    pub stamp: bool,
    pub deps: Vec<String>,
}

/// 1 つのファイルの札の材料
#[derive(Debug, Clone)]
pub struct FieldSets {
    pub table: String,
    pub fields: Vec<FieldSet>,
}

/// 1 つのファイルの札の材料。合わせ方は merge_fields（作業実績のすべての設備も、1 つのファイルも同じ）
pub fn field_sets(part: &Part, calc: Option<&Calc>, conv: &Arc<Tables>, sample: usize) -> R<FieldSets> {
    let c = connect_ro(&part.path).map_err(down)?;
    let names = lotlist::tables(&c).map_err(down)?;
    let t =
        if names.contains(&part.table) { part.table.clone() } else { lotlist::pick_table(&names, &part.preferred_table, part.candidates) };
    if t.is_empty() {
        return Err(down("表が 1 つもありません。".into()));
    }
    let cs = lotlist::dedup(&lotlist::raw_columns(&c, &t).map_err(down)?);
    let dates: HashSet<String> = lotlist::date_columns(&c, &t, &cs).map_err(down)?.into_iter().collect();
    let qt = qi(&t);
    let hint = |col: &str, sql: &str| -> R<(FieldSet, Vec<Own>)> {
        // 生の値の種類を SQLite の DISTINCT で先に出し、その値にだけ同じ見分け（sort_key）を当てる（作った後の採点で速さを直した: 前は全部の行に
        // SortKey を通してから DISTINCT した。答えは同じ）。値が KINDS_MAX に届いたら止める（1,000 を超えれば many）
        let mut st = c.prepare(&format!("SELECT DISTINCT {sql} FROM {qt}")).map_err(|e| down(sql_err(e)))?;
        let mut rows = st.query([]).map_err(|e| down(sql_err(e)))?;
        let (mut keys, mut blank) = (HashSet::new(), false);
        while let Some(r) = rows.next().map_err(|e| down(sql_err(e)))? {
            let v = r.get_ref(0).map_err(|e| down(sql_err(e)))?;
            match KeyV::of(lotlist::sort_key(&lotlist::py_of(v))) {
                Some(k) => {
                    keys.insert(k);
                    if keys.len() >= KINDS_MAX {
                        break;
                    }
                }
                None => blank = true,
            }
        }
        let mut st =
            c.prepare(&format!("SELECT {sql} FROM {qt} WHERE SortKey({sql}) IS NOT NULL LIMIT {sample}")).map_err(|e| down(sql_err(e)))?;
        let mut rows = st.query([]).map_err(|e| down(sql_err(e)))?;
        let mut vals = vec![];
        while let Some(r) = rows.next().map_err(|e| down(sql_err(e)))? {
            vals.push(r.get_ref(0).map(Own::of_ref).unwrap_or(Own::None));
        }
        let numeric = (!vals.is_empty()).then(|| vals.iter().all(|v| worksum::num(&v.py()).is_some()));
        let f = FieldSet {
            column: col.into(),
            calc: false,
            broken: false,
            keys,
            blank,
            numeric,
            date: false,
            dated: false,
            stamp: false,
            deps: vec![],
        };
        Ok((f, vals))
    };
    // 先頭 60 個のうち、当たる値の割合が DATE_RATIO 以上か
    let most = |vals: &[Own], ok: &dyn Fn(&Py) -> bool| {
        let head: Vec<&Own> = vals.iter().take(60).collect();
        !head.is_empty() && head.iter().filter(|v| ok(&v.py())).count() as f64 / head.len() as f64 >= DATE_RATIO
    };
    let stamp = |vals: &[Own]| most(vals, &crate::operation::stamp_value);
    let mut out = vec![];
    for col in &cs {
        let (mut f, vals) = hint(col, &qi(col))?;
        f.date = dates.contains(col);
        f.stamp = stamp(&vals) || (f.date && !worksum::time_column(&cs, col).is_empty());
        out.push(f);
    }
    let (exprs, calcs, broken, cc) = calc_exprs(&c, calc, &cs, conv)?;
    for col in &calcs {
        if broken.contains(col) {
            out.push(FieldSet {
                column: col.clone(),
                calc: true,
                broken: true,
                keys: HashSet::new(),
                blank: false,
                numeric: None,
                date: false,
                dated: false,
                stamp: false,
                deps: vec![],
            });
            continue;
        }
        let (mut f, vals) = hint(col, &exprs[col])?;
        f.dated = most(&vals, &|v| pyfmt::to_date(v).is_some());
        f.stamp = stamp(&vals);
        f.calc = true;
        f.deps = cc.as_ref().map(|x| x.raw_deps(col)).unwrap_or_default();
        out.push(f);
    }
    Ok(FieldSets { table: t, fields: out })
}

/// ファイルごとの札の材料 [(名前, 材料)] → 札の並び（決まりは src/builder.rs の冒頭）
pub fn merge_fields<T: std::borrow::Borrow<FieldSets>>(per: &[(String, T)]) -> Vec<Value> {
    // 値は写さずに借りて数える（合わせる手を軽く。作った後の採点で速さを直した）
    struct Acc<'a> {
        keys: HashSet<&'a KeyV>,
        most: usize,
        blank: bool,
        nums: Vec<bool>,
        date: bool,
        dated: bool,
        stamp: bool,
        calc: bool,
        deps: Option<Vec<String>>,
        broken: Vec<String>,
        seen: usize,
    }
    let mut acc: HashMap<String, Acc> = HashMap::new();
    let (mut raw_order, mut calc_order) = (vec![], vec![]);
    for (name, d) in per {
        for f in &d.borrow().fields {
            let m = acc.entry(f.column.clone()).or_insert_with(|| {
                if f.calc {
                    calc_order.push(f.column.clone());
                } else {
                    raw_order.push(f.column.clone());
                }
                Acc {
                    keys: HashSet::new(),
                    most: 0,
                    blank: false,
                    nums: vec![],
                    date: false,
                    dated: false,
                    stamp: false,
                    calc: f.calc,
                    deps: None,
                    broken: vec![],
                    seen: 0,
                }
            });
            m.seen += 1;
            if f.broken {
                m.broken.push(name.clone());
                continue;
            }
            if m.deps.is_none() && f.calc {
                m.deps = Some(f.deps.clone());
            }
            if crate::builder::KINDS_UNION {
                for k in &f.keys {
                    if m.keys.len() >= KINDS_MAX {
                        break;
                    }
                    m.keys.insert(k);
                }
            }
            m.most = m.most.max(f.keys.len());
            m.blank |= f.blank;
            if let Some(n) = f.numeric {
                m.nums.push(n);
            }
            m.date |= f.date;
            m.dated |= f.dated;
            m.stamp |= f.stamp;
        }
    }
    let mut out = vec![];
    for col in raw_order.iter().chain(&calc_order) {
        let m = &acc[col];
        if m.calc && m.broken.len() == m.seen {
            out.push(
                json!({"column": col, "calc": true, "kinds": 0, "many": false, "numeric": false, "date": false, "error": "式が読めません"}),
            );
            continue;
        }
        let n = (if crate::builder::KINDS_UNION { m.keys.len() } else { m.most }).min(KINDS_MAX);
        let kinds = (n + usize::from(m.blank && n > 0)).min(KINDS_MAX);
        let numeric = !m.nums.is_empty() && m.nums.iter().all(|x| *x);
        let mut x = Map::new();
        x.insert("column".into(), json!(col));
        x.insert("kinds".into(), json!(kinds));
        x.insert("many".into(), json!(kinds > KINDS_MAX - 1));
        x.insert("numeric".into(), json!(numeric));
        x.insert("date".into(), json!(if m.calc { m.dated && !numeric } else { m.date }));
        if n == 0 && m.blank {
            x.insert("blankOnly".into(), json!(true));
        }
        if m.stamp {
            x.insert("stamp".into(), json!(true));
        }
        if m.calc {
            x.insert("calc".into(), json!(true));
            x.insert("deps".into(), json!(m.deps.clone().unwrap_or_default()));
            if !m.broken.is_empty() {
                x.insert("brokenIn".into(), json!(m.broken));
            }
        }
        out.push(Value::Object(x));
    }
    out
}

/// いくつかのファイルの札（作業実績のすべての設備・1 つのファイル）: 読めたファイルの札を合わせた答えと、読めなかったファイル [{name, error, kind}]。
/// 計算列の無い札は、合わせた全部のファイルの指紋（場所・更新時刻・大きさ・表の選び方）の並びごとに、合わせた答えを覚える（版 3.99.0。
/// 前は 1 ファイルずつ覚えた。値の集合は数えている間だけ持つ）。読めないファイルがあれば覚えない。progress の read に n/m を載せる
pub fn fields_many(
    parts: &[Part],
    calc: &dyn Fn(&Part) -> Option<Calc>,
    plain: bool,
    conv: &Arc<Tables>,
    sample: usize,
) -> (String, Vec<Value>, Vec<Value>) {
    let key =
        plain.then(|| parts.iter().map(|p| fields_key(p, sample)).collect::<Option<Vec<String>>>()).flatten().map(|v| v.join("\u{1d}"));
    if let Some(k) = &key {
        if let Some(v) = FIELDS.lock().ok().and_then(|m| m.get(k).cloned()) {
            crate::progress::step("read", parts.len(), parts.len());
            return (v.0, v.1, vec![]);
        }
    }
    let (mut per, mut failed) = (vec![], vec![]);
    for (i, p) in parts.iter().enumerate() {
        crate::progress::step("read", i, parts.len()); // 読み終えたファイル i / 全部（版 3.99.0）
                                                       // 計算列の無い札は、ファイルごとの材料も覚える（作った後の採点で速さを直した: 1 台だけ写しが新しくなったとき、その 1 台だけ数え直す。
                                                       // 前の窓は 1 ファイルずつ覚えていた）。値の集合の大きさに上限を設け（SETS_KEYS_MAX）、超えたら全部を捨てる
        let fp = if plain { fields_key(p, sample) } else { None };
        if let Some(d) = fp.as_ref().and_then(|k| SETS.lock().ok().and_then(|m| m.0.get(k).cloned())) {
            per.push((p.name.clone(), d));
            continue;
        }
        match field_sets(p, calc(p).as_ref(), conv, sample) {
            Ok(d) => {
                let d = Arc::new(d);
                if let (Some(k), Ok(mut m)) = (fp, SETS.lock()) {
                    let n: usize = d.fields.iter().map(|f| f.keys.len() + 1).sum();
                    if m.1 + n > SETS_KEYS_MAX {
                        m.0.clear();
                        m.1 = 0;
                    }
                    if n <= SETS_KEYS_MAX {
                        m.0.insert(k, d.clone());
                        m.1 += n;
                    }
                }
                per.push((p.name.clone(), d));
            }
            Err(e) => failed.push(json!({"name": p.name, "error": e.text(), "kind": "error"})),
        }
    }
    crate::progress::step("read", parts.len(), parts.len());
    let table = per.first().map(|(_, d)| d.table.clone()).unwrap_or_default();
    let fields = merge_fields(&per);
    if let (Some(k), true) = (key, failed.is_empty()) {
        if let Ok(mut m) = FIELDS.lock() {
            if m.len() >= FIELDS_KEEP {
                m.clear();
            }
            m.insert(k, (table.clone(), fields.clone()));
        }
    }
    (table, fields, failed)
}

/// 札の「日付と時刻として読める」印（stamp）を残すか。頼んだ所（ダッシュボードの組む所の作業開始・終了の候補）だけに残し、ほかの札の答えは
/// 前の版と同じ形にする（版 3.162.0）
pub fn keep_stamps(mut fields: Vec<Value>, keep: bool) -> Vec<Value> {
    if !keep {
        fields.iter_mut().filter_map(Value::as_object_mut).for_each(|x| {
            x.remove("stamp");
        });
    }
    fields
}

/// 集計の左のカラムの札に出す手がかり（1 つのファイル）
pub fn fields(part: &Part, calc: Option<&Calc>, conv: &Arc<Tables>, sample: usize) -> R<Value> {
    let (table, fields, failed) = fields_many(std::slice::from_ref(part), &|_| calc.cloned(), calc.is_none(), conv, sample);
    let fields = keep_stamps(fields, false);
    if let Some(f) = failed.first() {
        return Err(down(f["error"].as_str().unwrap_or("").to_string()));
    }
    Ok(json!({"table": table, "fields": fields}))
}

/// 覚えたファイルごとの札の材料（ファイルの指紋 → 材料）と、覚えている値の数の計。値の数が SETS_KEYS_MAX を超えたら全部を捨てる
/// （1 ファイル 20 列 × 1,001 値でも 2 万。40 万なら作業実績 20 台の多い形も入り、字の値で数十 MB に収まる）
type KeptSets = (HashMap<String, Arc<FieldSets>>, usize);
static SETS: std::sync::LazyLock<std::sync::Mutex<KeptSets>> = std::sync::LazyLock::new(Default::default);
const SETS_KEYS_MAX: usize = 400_000;

/// 覚えたカラムの札（合わせたファイルの指紋の並び → (表, 札)）。数が多くなったら全部を捨てる（写しの版が替わると古い鍵は使われない）
type Kept = (String, Vec<Value>);
static FIELDS: std::sync::LazyLock<std::sync::Mutex<HashMap<String, Kept>>> = std::sync::LazyLock::new(Default::default);
const FIELDS_KEEP: usize = 64;

fn fields_key(part: &Part, sample: usize) -> Option<String> {
    let meta = std::fs::metadata(&part.path).ok()?;
    let mtime = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some(format!(
        "{}\u{1e}{mtime}\u{1e}{}\u{1e}{}\u{1e}{}\u{1e}{}\u{1e}{sample}",
        part.path.display(),
        meta.len(),
        part.table,
        part.preferred_table,
        part.candidates.join("\u{1f}")
    ))
}

/// 空欄でない値の見本（決まりは src/builder.rs の冒頭）: 空欄（SortKey が NULL）を除き、表の行の順に、
/// 見せる字（生の値の Python の str）が同じ物を 1 つにして n 個まで
pub fn samples_of(c: &rusqlite::Connection, t: &str, sql: &str, n: usize) -> Result<Vec<String>, String> {
    let mut st =
        c.prepare(&format!("SELECT DISTINCT {sql} FROM {} WHERE SortKey({sql}) IS NOT NULL LIMIT {}", qi(t), n * 4)).map_err(sql_err)?;
    let mut rows = st.query([]).map_err(sql_err)?;
    let mut out: Vec<String> = vec![];
    while let Some(r) = rows.next().map_err(sql_err)? {
        let s = r.get_ref(0).map(Own::of_ref).unwrap_or(Own::None).py().py_str();
        if !out.contains(&s) {
            out.push(s);
        }
        if out.len() >= n {
            break;
        }
    }
    Ok(out)
}

/// 列ごとの値の見本 [(列, 見本)]
pub type Samples = Vec<(String, Vec<String>)>;

/// 表の列の名前と値の見本 → (表, [(列, 見本)])
pub fn column_names(part: &Part, n: usize) -> R<(String, Samples)> {
    let c = connect_ro(&part.path).map_err(down)?;
    let t = lotlist::pick_table(&lotlist::tables(&c).map_err(down)?, &part.preferred_table, part.candidates);
    if t.is_empty() {
        return Err(down("表が 1 つもありません。".into()));
    }
    let mut out = vec![];
    for col in lotlist::dedup(&lotlist::raw_columns(&c, &t).map_err(down)?) {
        let s = samples_of(&c, &t, &qi(&col), n).map_err(down)?;
        out.push((col, s));
    }
    Ok((t, out))
}
