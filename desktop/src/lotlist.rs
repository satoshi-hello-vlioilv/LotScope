//! 品質異常を品質データ（SQLite）から引く。前の版と**同じ答え**を作る。
//!
//! 絞り込み・並べ替え・ページ・まとめ（ロット番号）・日付の列・0 件の手がかりの決まりは前の版と同じ。SQL の文も同じ物を作り、
//! SQL の中の CStr・Val・ToDate・Nz は Rust の関数（pyfmt）として SQLite に入れる。
//! 答えが同じことは desktop/tests/lotlist_parity.rs が焼いた表（desktop/tests/baked）と比べて確かめる。

use crate::formula::{self, Tables};
use crate::gather;
use crate::pyfmt::{self, Py};
use crate::worksum::Grouping;
use chrono::{Datelike, Duration as Days, NaiveDate};
use rusqlite::functions::{Context, FunctionFlags};
use rusqlite::types::{Value as SqlValue, ValueRef};
use rusqlite::{params_from_iter, Connection, OpenFlags};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

const MAX_FILTERS: usize = 20;
/// 色付け（条件付き書式）の組の数・1 回に渡す値の数の上限（前の版と同じ値）
const MAX_MARKS: usize = 8;
const MARK_VARS: usize = 30000;
const MAX_SORTS: usize = 4;
const PAGE_SIZE_MAX: i64 = 5000;
pub const PAGE_SIZE_DEFAULT: i64 = 500;
const DATE_SAMPLE: usize = 60;
const DATE_RATIO: f64 = 0.8;
/// 表の候補（設定の表が無いとき。品質・作業実績・データ元。前の版と同じ並び）
pub const TABLE_CANDIDATES: &[&str] = &["仕掛", "品質情報", "品質", "保留"];
pub const WORK_TABLES: &[&str] = &["実績", "作業実績"];
/// データ元の「ロット番号の列」を「なし」にした印（前の版と同じ字）
pub const LOT_NONE: &str = "-";

/// どの元を引くか（版 3.60.0。品質だけでなく作業実績・データ元も同じ部品で引く）
#[derive(Debug, Clone)]
pub struct Opts {
    /// 設定の表（無ければ候補 → 最初の表）
    pub table: String,
    pub candidates: &'static [&'static str],
    /// 設定の件数（引数に page_size が無いとき。0 は既定）
    pub page_size: i64,
    /// データ元の「ロット番号の列」（None・"" は自動・"-" は無い・列名はその列）
    pub lot_col: Option<String>,
    /// 品質データか（表が 1 つも無いときの言葉。候補が品質の物かで言い分ける）
    pub quality: bool,
}

impl Opts {
    /// 品質データ（設定の表・件数）
    pub fn quality(table: &str, page_size: i64) -> Opts {
        Opts { table: table.into(), candidates: TABLE_CANDIDATES, page_size, lot_col: None, quality: true }
    }
    fn no_table(&self) -> String {
        format!("{}にテーブルが1つもありません。", if self.quality { "品質データ" } else { "データ" })
    }
    fn pick(&self, names: &[String], asked: &str) -> String {
        if names.iter().any(|n| n == asked) {
            asked.into()
        } else {
            pick_table(names, &self.table, self.candidates)
        }
    }
}
const LOT_COLUMN_CANDIDATES: &[&str] = &["ロット番号", "ﾛｯﾄ番号", "ロット№", "LTNO"];
const ALLOWED_OPS: &[&str] = &[
    "contains",
    "not_contains",
    "eq",
    "neq",
    "starts",
    "not_starts",
    "starts_any",
    "ends",
    "not_ends",
    "gt",
    "gte",
    "lt",
    "lte",
    "empty",
    "not_empty",
    "within_days",
    "within_weeks",
    "within_months",
    "within_years",
    // スライサー: 選んだ値のどれか（slice_key で比べる。空欄も選べる）
    "in",
    // スライサーの計算列: 式が使う列（columns）の値の組のどれか
    "tuple_in",
    // タイムライン: 日付と読める値が、その間（両端を含む）にある行
    "date_range",
    // 明細（版 3.126.0）: ダッシュボードの数の元の行（行の番号の並び）だけ。一覧で開く一時の絞りで、覚えに書かない
    "rowid_in",
];
/// 明細の一時の絞りで渡せる行の番号の数
const MAX_ROWIDS: usize = 50_000;
/// スライサーで一度に選べる値の数・並べる値の数（前の版と同じ値）
const MAX_IN_VALUES: usize = 1000;
const MAX_SLICER_VALUES: usize = 1000;
/// 計算列のスライサー: 式が使う列の数の上限・値の組を並べる数（前の版と同じ値）
const MAX_TUPLE_COLUMNS: usize = 4;
const MAX_COMBOS: usize = 5000;
const ROWID_NAMES: &[&str] = &["rowid", "_rowid_", "oid"];

/// 画面が送る問い合わせ文字（/api/lotlist の引数）。無い物は None。
#[derive(Debug, Default, Clone)]
pub struct Args {
    pub table: String,
    pub page: Option<String>,
    pub page_size: Option<String>,
    pub search: String,
    pub filters: String,
    pub sorts: String,
    pub group: bool,
    /// 色付け（条件付き書式）の組の並び（JSON）。行は絞らない
    pub marks: String,
    /// 計算列（表示列の設定の式 {formulas, names} の JSON）。並べ替えに計算列を使う（版 3.59.0。式は src/formula.rs）
    pub calc: String,
    /// まとめる段（列の名の JSON の並び）・列の書式（列 → 書式の JSON）・中身を数えるまとまり（始まりと行の数の JSON の並び）。
    /// 段があれば、行は段の値ごとに集めた並びで返す（gather.rs。新しい画面の一覧）
    pub levels: String,
    pub formats: String,
    pub heads: String,
    /// 作業でまとめるとき、行を作業の並びのまま 1 ページずつ返し、1 ページ目に作業ごとの行の数を添える（新しい画面の一覧）
    pub runs: bool,
}

impl Args {
    /// 問い合わせ文字（a=1&b=2）から。
    pub fn from_query(query: &str) -> Args {
        let mut a = Args::default();
        for (k, v) in parse_query(query) {
            match k.as_str() {
                "table" => a.table = v,
                "page" => a.page = Some(v),
                "page_size" => a.page_size = Some(v),
                "search" => a.search = v,
                "filters" => a.filters = v,
                "sorts" => a.sorts = v,
                "group" => a.group = v == "1",
                "marks" => a.marks = v,
                "calc" => a.calc = v,
                "levels" => a.levels = v,
                "formats" => a.formats = v,
                "heads" => a.heads = v,
                "runs" => a.runs = v == "1",
                _ => {}
            }
        }
        a
    }
}

/// 問い合わせ文字を読む（+ は空白・%xx は戻す。同じ名前は最初の物。前の版と同じ）。
pub fn parse_query(q: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for part in q.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = part.split_once('=').unwrap_or((part, ""));
        let (k, v) = (unquote(k), unquote(v));
        if !out.iter().any(|(n, _)| *n == k) {
            out.push((k, v));
        }
    }
    out
}

fn unquote(s: &str) -> String {
    let b = s.as_bytes();
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                    out.push(h << 4 | l);
                    i += 3;
                    continue;
                }
                out.push(b'%');
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// 識別子を [ ] で括る。
/// 識別子を " " で括る（版 3.52.1: [ ] は中の ] を逃がせず、列名に ] がある表を開けなかった）
pub fn qi(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

pub fn py_of(v: ValueRef<'_>) -> Py<'_> {
    match v {
        ValueRef::Null => Py::None,
        ValueRef::Integer(i) => Py::Int(i),
        ValueRef::Real(f) => Py::Float(f),
        ValueRef::Text(t) => Py::Text(std::str::from_utf8(t).unwrap_or("")),
        ValueRef::Blob(b) => Py::Blob(b),
    }
}

/// 一覧の答えに入れる値（バイナリは大きさだけ。前の版と同じ）。
pub(crate) fn json_of(v: ValueRef<'_>) -> Value {
    match v {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) => json!(f),
        ValueRef::Text(t) => Value::from(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Blob(b) => Value::from(format!("（バイナリ {} バイト）", b.len())),
    }
}

/// 読み取り専用で開き、Access 風の関数を入れる。
pub fn connect_ro(path: &Path) -> Result<Connection, String> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let c = Connection::open_with_flags(path, flags).map_err(|e| match path.try_exists() {
        Ok(false) => format!("データベースが見つかりません: {}", path.display()),
        _ => format!("データベースを開けませんでした: {}（SQLite: {e}）", path.display()),
    })?;
    let _ = c.busy_timeout(std::time::Duration::from_secs(10));
    add_functions(&c)?;
    Ok(c)
}

/// アプリの関数（CStr・Val・Nz・ToDate・SortKey）を接続に入れる（connect_ro と、Parquet の先頭を写したメモリの SQLite〈parquet_src::head_db〉）
pub fn add_functions(c: &Connection) -> Result<(), String> {
    let utf8 = FunctionFlags::SQLITE_UTF8;
    let add = |name: &str, n: i32, flags: FunctionFlags, f: fn(&Context<'_>) -> rusqlite::Result<SqlValue>| {
        c.create_scalar_function(name, n, flags, f).map_err(|e| e.to_string())
    };
    add("CStr", 1, utf8, |ctx| Ok(SqlValue::Text(py_of(ctx.get_raw(0)).cstr())))?;
    add("Val", 1, utf8, |ctx| Ok(SqlValue::Real(pyfmt::val(&py_of(ctx.get_raw(0))))))?;
    add("Nz", 2, utf8, |ctx| {
        let v = ctx.get_raw(0);
        Ok(SqlValue::try_from(if v == ValueRef::Null { ctx.get_raw(1) } else { v })?)
    })?;
    add("ToDate", 1, utf8 | FunctionFlags::SQLITE_DETERMINISTIC, |ctx| {
        Ok(pyfmt::to_date(&py_of(ctx.get_raw(0))).map(SqlValue::Text).unwrap_or(SqlValue::Null))
    })?;
    add("SortKey", 1, utf8 | FunctionFlags::SQLITE_DETERMINISTIC, |ctx| Ok(sort_key(&py_of(ctx.get_raw(0)))))?;
    add("OrderKey", 2, utf8 | FunctionFlags::SQLITE_DETERMINISTIC, |ctx| {
        Ok(order_value(&py_of(ctx.get_raw(0)), ctx.get_raw(1) == ValueRef::Integer(1)))
    })?;
    Ok(())
}

/// 並べ替えの鍵（前の版と同じ）: 空欄（NULL・空白だけ）は NULL、数と数に読める字は数、
/// ほかは前後の空白を除いた字。一覧の「並び・まとめ」で同じ値と見る物を、並べ替えでも隣へ寄せる。
pub fn sort_key(v: &Py) -> SqlValue {
    match v {
        Py::None => SqlValue::Null,
        Py::Int(i) => SqlValue::Integer(*i),
        Py::Float(f) => SqlValue::Real(*f),
        _ => {
            let text = v.cstr();
            let s = pyfmt::strip(&text);
            if s.is_empty() {
                return SqlValue::Null;
            }
            if s.bytes().any(|b| b.is_ascii_digit()) && s.bytes().all(|b| b"0123456789.eE+-".contains(&b)) {
                if let Ok(f) = s.parse::<f64>() {
                    return SqlValue::Real(f);
                }
            }
            SqlValue::Text(s.to_string())
        }
    }
}

/// 並べる順の鍵（SQL の OrderKey(値, 日付の列か)。版 3.182.0）: 同じ値の見分け（sort_key）の上で、字のままでは大小の順に並ばない書き方をそろえる。
/// 日付・日時は 'YYYY-MM-DD[ HH:MM:SS…]'、時刻は時を 4 桁に、桁区切りの数（1,234）は数に。ほかは sort_key のまま（空欄は NULL）。
/// date_col（日付の列の 1 つ目の鍵）は 8 桁の数・年 2 桁も日付に読み、読めない値は NULL（日付の後ろへ回す）。ふだんは年 4 桁と区切り（か「年」）で始まる字だけ（枝番 12-3-4 を日付と読まない）。
/// 事例の表は program/tests/fixtures/order_cases.json。集計・まとめの「同じ値」には使わない（書き方の違う値を 1 つにしない）。
pub fn order_value(v: &Py, date_col: bool) -> SqlValue {
    let key = sort_key(v);
    if date_col {
        return date_order(v).map_or(SqlValue::Null, SqlValue::Text);
    }
    let SqlValue::Text(s) = &key else { return key };
    let b = s.as_bytes();
    if !b[0].is_ascii_digit() && !matches!(b[0], b'+' | b'-') {
        return key;
    }
    let digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
    let rest = &s[digits..];
    if digits == 4 && rest.starts_with(['/', '-', '.', '年']) {
        return date_order(v).map_or(key, SqlValue::Text);
    }
    if digits > 0 && rest.starts_with(':') {
        return time_order(s, digits).map_or(key, SqlValue::Text);
    }
    grouped_number(s).map_or(key, SqlValue::Real)
}

/// 日付・日時 → 字の順が時の順になる字。秒の端数と、時刻と読めない続き（時差つき・「夜」など）は後ろに残す
fn date_order(v: &Py) -> Option<String> {
    let mut out = pyfmt::to_datetime(v, &Py::None)?;
    let text = v.cstr();
    let s = pyfmt::strip(&text);
    if out.len() > 10 {
        if let Some((_, f)) = s.rsplit_once(':').and_then(|(_, sec)| sec.split_once('.')) {
            out.extend(std::iter::once('.').chain(f.chars().take_while(char::is_ascii_digit)));
        }
    } else if let Some((_, tail)) = s.split_once([' ', 'T']) {
        out.push(' ');
        out.push_str(pyfmt::strip(tail));
    }
    Some(out)
}

/// 時刻・長さ（8:05・26:15:30・1:30 PM）→ 時を 4 桁にそろえた字。digits は時の桁数
fn time_order(s: &str, digits: usize) -> Option<String> {
    if s.ends_with(['M', 'm', '.']) {
        // 午前・午後を時に足すのは日時の読み手（to_datetime）なので、決まった日を付けて読む
        return pyfmt::to_datetime(&Py::Text(&format!("2000-01-01 {s}")), &Py::None)
            .filter(|x| x.len() == 19)
            .map(|x| format!("00{}", &x[11..]));
    }
    let two = |x: &str| x.len() == 2 && x.bytes().all(|c| c.is_ascii_digit());
    let (body, frac) = s[digits + 1..].split_once('.').unwrap_or((&s[digits + 1..], ""));
    let ok = digits <= 4 && body.split(':').count() <= 2 && body.split(':').all(two) && frac.bytes().all(|c| c.is_ascii_digit());
    ok.then(|| format!("{s:0>width$}", width = s.len() + 4 - digits))
}

/// 3 桁ごとの「,」で区切った数（-1,234.5）→ 数。区切りの所が違う字（12,34）は None
fn grouped_number(s: &str) -> Option<f64> {
    let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
    let mut parts = whole.trim_start_matches(['+', '-']).split(',');
    let num = |x: &str| x.bytes().all(|c| c.is_ascii_digit());
    let head = parts.next().filter(|x| (1..=3).contains(&x.len()) && num(x));
    let tail: Vec<&str> = parts.collect();
    let ok = head.is_some() && !tail.is_empty() && tail.iter().all(|x| x.len() == 3 && num(x)) && num(frac);
    ok.then(|| s.replace(',', "").parse().ok()).flatten()
}

pub(crate) fn sql_err(e: rusqlite::Error) -> String {
    match e {
        rusqlite::Error::SqliteFailure(_, Some(m)) => m,
        e => e.to_string(),
    }
}

pub fn tables(c: &Connection) -> Result<Vec<String>, String> {
    let mut st = c
        .prepare("SELECT name FROM sqlite_master WHERE type IN ('table','view') AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .map_err(sql_err)?;
    let rows = st.query_map([], |r| r.get::<_, String>(0)).map_err(sql_err)?;
    rows.collect::<Result<_, _>>().map_err(sql_err)
}

/// 設定の表 → 候補の完全一致 → 候補を含む名前 → 最初の表。
pub fn pick_table(names: &[String], preferred: &str, candidates: &[&str]) -> String {
    if !preferred.is_empty() && names.iter().any(|n| n == preferred) {
        return preferred.into();
    }
    for c in candidates {
        if names.iter().any(|n| n == c) {
            return c.to_string();
        }
    }
    for c in candidates {
        if let Some(n) = names.iter().find(|n| n.contains(c)) {
            return n.clone();
        }
    }
    names.first().cloned().unwrap_or_default()
}

pub fn raw_columns(c: &Connection, t: &str) -> Result<Vec<String>, String> {
    let mut st = c.prepare(&format!("PRAGMA table_info({})", qi(t))).map_err(sql_err)?;
    let rows = st.query_map([], |r| r.get::<_, String>(1)).map_err(sql_err)?;
    rows.collect::<Result<_, _>>().map_err(sql_err)
}

pub fn dedup(raw: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for x in raw {
        if !out.contains(x) {
            out.push(x.clone());
        }
    }
    out
}

/// ロット番号の列。over（データ元の「ロット番号の列」）: None・"" は自動・"-" は無い・列名はその列（表に無ければ無い）
pub fn lot_column(cs: &[String], over: Option<&str>) -> String {
    match over {
        Some(LOT_NONE) => return String::new(),
        Some(o) if !o.is_empty() => return if cs.iter().any(|x| x == o) { o.into() } else { String::new() },
        _ => {}
    }
    for c in LOT_COLUMN_CANDIDATES {
        if cs.iter().any(|x| x == c) {
            return c.to_string();
        }
    }
    cs.iter().find(|c| c.contains("ロット") || c.contains("ﾛｯﾄ")).cloned().unwrap_or_default()
}

/// JSON の値の真偽（null・false・0・空の字・空の並び・空の組は偽。Python の真偽の決まり）。
pub fn json_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// JSON から読んだ値の字（Python の str() の書式。字はそのまま・ほかは repr）。
pub fn json_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => json_repr(other),
    }
}

fn json_repr(v: &Value) -> String {
    match v {
        Value::Null => "None".into(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        Value::Number(n) => match (n.as_i64(), n.as_u64()) {
            (Some(i), _) => i.to_string(),
            (_, Some(u)) => u.to_string(),
            _ => pyfmt::float_repr(n.as_f64().unwrap_or(0.0)),
        },
        Value::String(s) => pyfmt::str_repr(s),
        Value::Array(a) => format!("[{}]", a.iter().map(json_repr).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => {
            format!("{{{}}}", o.iter().map(|(k, v)| format!("{}: {}", pyfmt::str_repr(k), json_repr(v))).collect::<Vec<_>>().join(", "))
        }
    }
}

/// it.get(key) or 既定 を str にして strip（偽の値は既定。前の版と同じ読み方）。
fn field(it: &Map<String, Value>, key: &str, default: &str) -> String {
    match it.get(key) {
        Some(v) if json_truthy(v) => pyfmt::strip(&json_str(v)).to_string(),
        _ => default.to_string(),
    }
}

#[derive(Debug, Clone)]
pub struct Filter {
    pub column: String,
    pub op: String,
    pub value: String,
    /// in のときだけ: 値をまとめる形（slice_key_kind）
    pub key: String,
    /// tuple_in のときだけ: 値の組の列
    pub columns: Vec<String>,
}

fn safe_filters(text: &str, cs: &[String]) -> Vec<Filter> {
    safe_filters_calc(text, cs, &[])
}

/// calc … 計算列の名前（条件に使える。式は build_filter_where の exprs で渡す）
pub fn safe_filters_calc(text: &str, cs: &[String], calc: &[String]) -> Vec<Filter> {
    if text.is_empty() {
        return vec![];
    }
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(text) else { return vec![] };
    filters_of(&items, cs, calc)
}

/// 条件の並び（JSON の配列）→ 使える条件だけ（前の版と同じ）。
fn filters_of(items: &[Value], cs: &[String], calc: &[String]) -> Vec<Filter> {
    let mut out = vec![];
    for it in items.iter().take(MAX_FILTERS) {
        let Value::Object(it) = it else { continue };
        let (column, op, value) = (field(it, "column", ""), field(it, "op", "contains"), field(it, "value", ""));
        if op == "rowid_in" {
            out.push(Filter { column: String::new(), op, value, key: String::new(), columns: vec![] });
            continue;
        }
        if op == "tuple_in" {
            let columns = tuple_columns(it.get("columns"), cs);
            if !columns.is_empty() {
                out.push(Filter { column, op, value, key: String::new(), columns });
            }
            continue;
        }
        if (cs.contains(&column) || calc.contains(&column)) && ALLOWED_OPS.contains(&op.as_str()) {
            let key = if op == "in" { slice_key_kind(&it.get("key").map(json_str).unwrap_or_default()) } else { String::new() };
            out.push(Filter { column, op, value, key, columns: vec![] });
        }
    }
    out
}

/// 色付け（条件付き書式）の組の並び → [条件の並び または None]。組の中に、無い列・使えない比べ方の条件が 1 つでもあれば
/// None（当てない。外して当てると、広く当たってしまう）。前の版と同じ。
fn safe_marks(text: &str, cs: &[String]) -> Vec<Option<Vec<Filter>>> {
    if text.is_empty() {
        return vec![];
    }
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(text) else { return vec![] };
    items
        .iter()
        .take(MAX_MARKS)
        .map(|rule| {
            let given: Vec<Value> = match rule {
                Value::Array(fs) => fs.iter().filter(|f| f.is_object()).take(MAX_FILTERS).cloned().collect(),
                _ => vec![],
            };
            let fl = filters_of(&given, cs, &[]);
            (!given.is_empty() && fl.len() == given.len()).then_some(fl)
        })
        .collect()
}

fn sql_of_json(v: &Value) -> SqlValue {
    match v {
        Value::Null => SqlValue::Null,
        Value::Bool(b) => SqlValue::Integer(*b as i64),
        Value::Number(n) => n.as_i64().map(SqlValue::Integer).unwrap_or_else(|| SqlValue::Real(n.as_f64().unwrap_or(0.0))),
        Value::String(t) => SqlValue::Text(t.clone()),
        other => SqlValue::Text(other.to_string()),
    }
}

/// 色付け: ページの行（{列: 値}）が、どの組に当たるか。→ 組ごとに当たった行の位置（0 から）の並び。
/// 判定は絞り込みと同じ式（build_filter_where）を、その行の値だけを並べた表（VALUES）に当てる。
fn mark_rows(c: &Connection, marks: &[Option<Vec<Filter>>], rows: &[Value], today: NaiveDate) -> Result<Vec<Vec<i64>>, String> {
    let mut out: Vec<Vec<i64>> = vec![vec![]; marks.len()];
    let mut live = vec![];
    for (k, fl) in marks.iter().enumerate() {
        if let Some(fl) = fl {
            live.push((k, build_filter_where(fl, today, &Exprs::new())?));
        }
    }
    if live.is_empty() || rows.is_empty() {
        return Ok(out);
    }
    let mut cols: Vec<String> = live
        .iter()
        .flat_map(|(k, _)| marks[*k].as_ref().unwrap().iter())
        .flat_map(|f| if f.op == "tuple_in" { f.columns.clone() } else { vec![f.column.clone()] })
        .collect();
    cols.sort();
    cols.dedup();
    let names: Vec<String> = std::iter::once("_tpa_i".to_string()).chain(cols.iter().cloned()).collect();
    let sel = live.iter().map(|(_, (parts, _))| format!("({})", parts.join(" AND "))).collect::<Vec<_>>().join(", ");
    let tail: Vec<SqlValue> = live.iter().flat_map(|(_, (_, ps))| ps.iter().cloned()).collect();
    let step = (MARK_VARS.saturating_sub(tail.len()) / names.len()).max(1);
    let head = names.iter().map(|n| qi(n)).collect::<Vec<_>>().join(", ");
    let one = format!("({})", vec!["?"; names.len()].join(", "));
    for (s, part) in rows.chunks(step).enumerate().map(|(i, p)| (i * step, p)) {
        let vals = vec![one.as_str(); part.len()].join(", ");
        let sql = format!("WITH m({head}) AS (VALUES {vals}) SELECT {}, {sel} FROM m", qi("_tpa_i"));
        let mut args: Vec<SqlValue> = vec![];
        for (i, r) in part.iter().enumerate() {
            args.push(SqlValue::Integer((s + i) as i64));
            args.extend(cols.iter().map(|x| r.get(x).map(sql_of_json).unwrap_or(SqlValue::Null)));
        }
        args.extend(tail.iter().cloned());
        let mut st = c.prepare(&sql).map_err(sql_err)?;
        let mut got = st.query(params_from_iter(args.iter())).map_err(sql_err)?;
        while let Some(r) = got.next().map_err(sql_err)? {
            let i: i64 = r.get(0).map_err(sql_err)?;
            for (j, (k, _)) in live.iter().enumerate() {
                if r.get::<_, Option<i64>>(1 + j).map_err(sql_err)?.unwrap_or(0) != 0 {
                    out[*k].push(i);
                }
            }
        }
    }
    Ok(out)
}

/// 色付け: 絞り込んだ全件のうち、組ごとに当たる行の数（当てない組は None）。
fn mark_counts(
    c: &Connection,
    t: &str,
    marks: &[Option<Vec<Filter>>],
    wh: &str,
    params: &[SqlValue],
    today: NaiveDate,
) -> Result<Vec<Option<i64>>, String> {
    let mut out = vec![];
    for fl in marks {
        let Some(fl) = fl else {
            out.push(None);
            continue;
        };
        let (parts, ps) = build_filter_where(fl, today, &Exprs::new())?;
        let sql = format!(
            "SELECT COUNT(*) FROM {}{}{}",
            qi(t),
            if wh.is_empty() { " WHERE " } else { "" },
            if wh.is_empty() { parts.join(" AND ") } else { format!("{wh} AND {}", parts.join(" AND ")) }
        );
        let all: Vec<SqlValue> = params.iter().cloned().chain(ps).collect();
        out.push(Some(count(c, &sql, &all)?));
    }
    Ok(out)
}

/// 計算列のスライサーが渡す列の並び → 実在する列だけ（1〜4 列・重ならない）。合わなければ空。
fn tuple_columns(v: Option<&Value>, cs: &[String]) -> Vec<String> {
    let Some(Value::Array(items)) = v else { return vec![] };
    if items.is_empty() || items.len() > MAX_TUPLE_COLUMNS {
        return vec![];
    }
    let cols: Vec<String> = items.iter().map(json_str).collect();
    let mut seen = std::collections::HashSet::new();
    if cols.iter().all(|c| cs.contains(c) && seen.insert(c.clone())) {
        cols
    } else {
        vec![]
    }
}

/// tuple_in の値（[[値, …], …] の JSON）→ 組の並び（長さ n の組だけ・数か字か null だけ）。
fn tuple_values(value: &str, n: usize) -> Vec<Vec<SqlValue>> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(value) else { return vec![] };
    let one = |x: &Value| -> Option<SqlValue> {
        match x {
            Value::Null => Some(SqlValue::Null),
            Value::String(s) => Some(SqlValue::Text(s.clone())),
            Value::Number(k) => Some(k.as_i64().map(SqlValue::Integer).unwrap_or_else(|| SqlValue::Real(k.as_f64().unwrap_or(0.0)))),
            _ => None,
        }
    };
    items
        .iter()
        .filter_map(|t| match t {
            Value::Array(xs) if xs.len() == n => xs.iter().map(one).collect::<Option<Vec<_>>>(),
            _ => None,
        })
        .take(MAX_IN_VALUES)
        .collect()
}

/// スライサーで値をまとめる形: 日付だけ・年月・年。ほかは ""。
fn slice_key_kind(v: &str) -> String {
    let k = sort_key_kind(v);
    if ["date", "month", "year"].contains(&k.as_str()) {
        k
    } else {
        String::new()
    }
}

/// 空欄の決まり（版 3.51.1。前の版と同じ）: 前後の空白（半角・全角・タブ・改行）を除いて空なら空欄。
/// 集計の段・スライサーの値・条件（値を選ぶ・空欄・空欄以外・＝・≠）で同じ決まり（版 3.61.0 まで窓の一覧だけ空白を除かずに比べていた）
const BLANK_CHARS: &str = "' ' || char(9, 10, 13, 12288)";

/// 列（か SQL の式）を字にして前後の空白を除いた式
pub fn trimmed(q: &str) -> String {
    format!("TRIM(CStr({q}), {BLANK_CHARS})")
}

/// スライサーの値（見えている値）の式。前後の空白を除き、空は NULL。expr … 列の代わりの式（計算列）
fn slice_key(col: &str, key: &str, expr: Option<&String>) -> String {
    let q = expr.cloned().unwrap_or_else(|| qi(col));
    let plain = format!("NULLIF({}, '')", trimmed(&q));
    let head = match key {
        "date" => format!("ToDate({q})"),
        "month" => format!("SUBSTR(ToDate({q}), 1, 7)"),
        "year" => format!("SUBSTR(ToDate({q}), 1, 4)"),
        _ => return plain,
    };
    format!("COALESCE({head}, {plain})")
}

/// in の値（JSON 配列の文字）→ 字の並び。読めなければ空。
fn in_values(value: &str) -> Vec<String> {
    match serde_json::from_str::<Value>(value) {
        Ok(Value::Array(items)) => items.iter().filter_map(|x| x.as_str().map(str::to_string)).take(MAX_IN_VALUES).collect(),
        _ => vec![],
    }
}

/// date_range の値（"YYYY-MM-DD..YYYY-MM-DD"。片側は空でもよい）→ (始め, 終わり)。読めない側は None。
fn date_range(value: &str) -> (Option<String>, Option<String>) {
    let one = |x: &str| -> Option<String> {
        let x = x.trim();
        let b = x.as_bytes();
        let shape = b.len() == 10 && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() });
        let d = if shape { NaiveDate::parse_from_str(x, "%Y-%m-%d").ok()? } else { return None };
        (d.year() >= 1).then(|| d.format("%Y-%m-%d").to_string())
    };
    let (head, tail) = value.split_once("..").unwrap_or((value, ""));
    (one(head), one(tail))
}

fn relative_unit(op: &str) -> Option<&'static str> {
    match op {
        "within_days" => Some("days"),
        "within_weeks" => Some("weeks"),
        "within_months" => Some("months"),
        "within_years" => Some("years"),
        _ => None,
    }
}

/// 「今日から N 単位前」の日付（N は 0 以上の整数、読めなければ 0）。
pub fn cutoff_date(op: &str, value: &str, today: NaiveDate) -> Result<String, String> {
    let n: i64 = match pyfmt::py_float(value) {
        Err(_) => 0,
        Ok(f) if f.is_nan() => 0,
        Ok(f) if f.is_infinite() => return Err("cannot convert float infinity to integer".into()),
        Ok(f) => (f.trunc().clamp(-1e15, 1e15) as i64).max(0),
    };
    let range = || "date value out of range".to_string();
    let d = match relative_unit(op).unwrap_or("days") {
        "days" => today.checked_sub_signed(Days::try_days(n).ok_or_else(range)?).ok_or_else(range)?,
        "weeks" => today.checked_sub_signed(Days::try_weeks(n).ok_or_else(range)?).ok_or_else(range)?,
        unit => {
            let months = n.checked_mul(if unit == "years" { 12 } else { 1 }).ok_or_else(range)?;
            let total = today.year() as i64 * 12 + today.month0() as i64 - months;
            let (y, m) = (total.div_euclid(12), total.rem_euclid(12) + 1);
            if !(1..=9999).contains(&y) {
                return Err(format!("year {y} is out of range"));
            }
            let first_next =
                if m == 12 { NaiveDate::from_ymd_opt(y as i32 + 1, 1, 1) } else { NaiveDate::from_ymd_opt(y as i32, m as u32 + 1, 1) };
            let last = first_next.and_then(|d| d.pred_opt()).map(|d| d.day()).unwrap_or(28);
            NaiveDate::from_ymd_opt(y as i32, m as u32, today.day().min(last)).ok_or_else(range)?
        }
    };
    if d.year() < 1 {
        return Err(range());
    }
    Ok(d.format("%Y-%m-%d").to_string())
}
/// LIKE の逃がしの印（値の % _ \ を字として比べる）
/// LIKE の逃がしの印（値の % _ \\ を字として比べる）
const LIKE_ESCAPE: &str = "ESCAPE '\\'";

/// 値 → (LIKE の型, * ? を使ったか)。Excel と同じ * ?（全角の ＊ ？ も）。~ の後ろの * ? ~ はその字そのもの。
/// mode: contains・starts・ends・exact（前の版と同じ型）
pub fn like_pattern(value: &str, mode: &str) -> (String, bool) {
    let chars: Vec<char> = value.chars().collect();
    let (mut out, mut wild, mut i) = (String::new(), false, 0);
    let lit = |out: &mut String, ch: char| {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    };
    while i < chars.len() {
        let ch = chars[i];
        let is_wild = |c: char| matches!(c, '*' | '＊' | '?' | '？');
        if ch == '~' && i + 1 < chars.len() && (is_wild(chars[i + 1]) || chars[i + 1] == '~') {
            i += 1;
            lit(&mut out, chars[i]);
        } else if matches!(ch, '*' | '＊') {
            out.push('%');
            wild = true;
        } else if matches!(ch, '?' | '？') {
            out.push('_');
            wild = true;
        } else {
            lit(&mut out, ch);
        }
        i += 1;
    }
    let p = match mode {
        "contains" => format!("%{out}%"),
        "starts" => format!("{out}%"),
        "ends" => format!("%{out}"),
        _ => out,
    };
    (p, wild)
}

/// * ? を使っていない値の、~ を外した字（「A~*B」→「A*B」）
fn unescape_wild(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    let (mut out, mut i) = (String::new(), 0);
    while i < chars.len() {
        if chars[i] == '~' && i + 1 < chars.len() && matches!(chars[i + 1], '*' | '＊' | '?' | '？' | '~') {
            i += 1;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn build_filter_where(filters: &[Filter], today: NaiveDate, exprs: &Exprs) -> Result<(Vec<String>, Vec<SqlValue>), String> {
    let (mut parts, mut params): (Vec<String>, Vec<SqlValue>) = (vec![], vec![]);
    let text = |s: String| SqlValue::Text(s);
    for f in filters {
        let (col, op, value) = (exprs.get(&f.column).cloned().unwrap_or_else(|| qi(&f.column)), f.op.as_str(), f.value.as_str());
        match op {
            "rowid_in" => {
                // 行の番号の並び（JSON の整数の配列）。整数だけを式に書く（字は入らない）
                let ids: Vec<i64> = serde_json::from_str::<Value>(value)
                    .ok()
                    .and_then(|v| v.as_array().map(|a| a.iter().filter_map(Value::as_i64).take(MAX_ROWIDS).collect()))
                    .unwrap_or_default();
                parts.push(if ids.is_empty() {
                    "0=1".into()
                } else {
                    format!("rowid IN ({})", ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(","))
                });
            }
            "contains" | "not_contains" | "starts" | "not_starts" | "ends" | "not_ends" => {
                // 字を比べる（* ? を使える）。否定は空欄も当たる（前の版と同じ）
                let mode = if op.ends_with("contains") {
                    "contains"
                } else if op.ends_with("starts") {
                    "starts"
                } else {
                    "ends"
                };
                if op.starts_with("not_") {
                    parts.push(format!("(CStr({col}) NOT LIKE ? {LIKE_ESCAPE} OR {col} IS NULL)"));
                } else {
                    parts.push(format!("CStr({col}) LIKE ? {LIKE_ESCAPE}"));
                }
                params.push(text(like_pattern(value, mode).0));
            }
            "eq" | "neq" => {
                // 前後の空白は除いて比べる（集計の段と同じ値。空なら空欄と同じ）。* ? があれば全体を型で（前の版と同じ）
                let (pat, wild) = like_pattern(value, "exact");
                let not = if op == "neq" { "NOT " } else { "" };
                if wild {
                    parts.push(format!("COALESCE({}, '') {not}LIKE ? {LIKE_ESCAPE}", trimmed(&col)));
                    params.push(text(pat));
                } else {
                    parts.push(format!("COALESCE({}, ''){}", trimmed(&col), if op == "eq" { "=?" } else { "<>?" }));
                    params.push(text(unescape_wild(value)));
                }
            }
            "starts_any" => {
                let vals: Vec<&str> = if value.is_empty() { vec![] } else { value.split(',').filter(|x| !x.is_empty()).take(60).collect() };
                if vals.is_empty() {
                    parts.push("0=1".into());
                } else {
                    parts.push(format!("({})", vals.iter().map(|_| format!("CStr({col}) LIKE ?")).collect::<Vec<_>>().join(" OR ")));
                    params.extend(vals.iter().map(|v| text(format!("{v}%"))));
                }
            }
            "empty" => parts.push(format!("COALESCE({}, '')=''", trimmed(&col))),
            "not_empty" => parts.push(format!("COALESCE({}, '')<>''", trimmed(&col))),
            "gt" | "gte" | "lt" | "lte" => {
                let sign = match op {
                    "gt" => ">",
                    "gte" => ">=",
                    "lt" => "<",
                    _ => "<=",
                };
                parts.push(format!("Val(CStr({col})) {sign} ?"));
                params.push(SqlValue::Real(pyfmt::val(&Py::Text(value))));
            }
            "in" => {
                let vals = in_values(value);
                let k = slice_key(&f.column, &f.key, exprs.get(&f.column));
                let some: Vec<&String> = vals.iter().filter(|v| !v.is_empty()).collect();
                let mut ors = vec![];
                if !some.is_empty() {
                    ors.push(format!("{k} IN ({})", vec!["?"; some.len()].join(",")));
                }
                if vals.iter().any(|v| v.is_empty()) {
                    ors.push(format!("{k} IS NULL"));
                }
                parts.push(if ors.is_empty() { "0=1".into() } else { format!("({})", ors.join(" OR ")) });
                params.extend(some.into_iter().map(|v| text(v.clone())));
            }
            "tuple_in" => {
                // 値の組のどれか。IS で比べる（空＝NULL の組も当たる・数は数で比べる）
                let tuples = tuple_values(value, f.columns.len());
                let one = format!("({})", f.columns.iter().map(|x| format!("{} IS ?", qi(x))).collect::<Vec<_>>().join(" AND "));
                parts.push(if tuples.is_empty() { "0=1".into() } else { format!("({})", vec![one; tuples.len()].join(" OR ")) });
                params.extend(tuples.into_iter().flatten());
            }
            "date_range" => {
                // 日付と読める値だけが当たる（両側とも読めなければ、日付と読める行すべて）
                let (lo, hi) = date_range(value);
                let mut and = vec![format!("ToDate({col}) IS NOT NULL")];
                for (sign, v) in [(">=", lo), ("<=", hi)] {
                    if let Some(v) = v {
                        and.push(format!("ToDate({col}) {sign} ?"));
                        params.push(text(v));
                    }
                }
                parts.push(format!("({})", and.join(" AND ")));
            }
            _ if relative_unit(op).is_some() => {
                parts.push(format!("ToDate({col}) >= ?"));
                params.push(text(cutoff_date(op, value, today)?));
            }
            _ => {}
        }
    }
    Ok((parts, params))
}

/// 全列の検索の式（前の版と同じ当たり方）: 表の全列のどれかに語を含む行。検索の索引を使えれば索引で引く（版 3.66.0。
/// src/search_index.rs。答えは同じ・速さだけ違う）、使えなければ全列に CStr LIKE
pub fn search_part(c: &Connection, table: &str, cs: &[String], q: &str) -> (String, Vec<SqlValue>) {
    let (pat, wild) = like_pattern(q, "contains");
    if let Some(x) = crate::search_index::clause(c, table, cs, q, &pat, wild, LIKE_ESCAPE) {
        return x;
    }
    (
        format!("({})", cs.iter().map(|x| format!("CStr({}) LIKE ? {LIKE_ESCAPE}", qi(x))).collect::<Vec<_>>().join(" OR ")),
        cs.iter().map(|_| SqlValue::Text(pat.clone())).collect(),
    )
}

/// 一覧・スライサー・集計に共通の絞り込み（検索＋条件）→ (WHERE の式の並び, 値の並び)。
/// exprs … 計算列の名前 → SQL の式（条件に使える。検索は表の列だけ＝一覧と同じ）
/// c・table … 検索の索引を引く接続と表（src/search_index.rs）
#[allow(clippy::too_many_arguments)]
pub fn search_filter_where(
    c: &Connection,
    table: &str,
    cs: &[String],
    search: &str,
    filters: &str,
    today: NaiveDate,
    exprs: &Exprs,
) -> Result<(Vec<String>, Vec<SqlValue>), String> {
    let (mut parts, mut params): (Vec<String>, Vec<SqlValue>) = (vec![], vec![]);
    let q = pyfmt::strip(search);
    if !q.is_empty() {
        let (w, wp) = search_part(c, table, cs, q);
        parts.push(w);
        params.extend(wp);
    }
    let calc: Vec<String> = exprs.keys().cloned().collect();
    let (fp, fpp) = build_filter_where(&safe_filters_calc(filters, cs, &calc), today, exprs)?;
    parts.extend(fp);
    params.extend(fpp);
    Ok((parts, params))
}

/// 並べ替え1つ（列・向き・鍵の形）。鍵の形は画面が列の書式から決める。
pub type Sort = (String, &'static str, String);

/// 鍵の形: date・month・year・round:N（N は 0〜10）。分からなければ ""（そのままの値）。
fn sort_key_kind(v: &str) -> String {
    let k = v.to_lowercase();
    if ["date", "month", "year"].contains(&k.as_str()) {
        return k;
    }
    match k.strip_prefix("round:") {
        Some(n) if (1..=2).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()) => {
            format!("round:{}", n.parse::<u32>().unwrap_or(0).min(10))
        }
        _ => String::new(),
    }
}

fn safe_sorts(text: &str, cs: &[String]) -> Vec<Sort> {
    let items = if text.is_empty() { Value::Array(vec![]) } else { serde_json::from_str(text).unwrap_or(Value::Array(vec![])) };
    let mut out: Vec<Sort> = vec![];
    for it in items.as_array().into_iter().flatten() {
        let (col, dir, key) = match it {
            Value::String(s) => (pyfmt::strip(s).to_string(), String::new(), String::new()),
            Value::Object(o) => (field(o, "column", ""), field(o, "dir", ""), field(o, "key", "")),
            _ => continue,
        };
        if !cs.contains(&col) || out.iter().any(|(c, _, _)| *c == col) {
            continue;
        }
        out.push((col, if dir.to_lowercase() == "desc" { "DESC" } else { "ASC" }, sort_key_kind(&key)));
        if out.len() >= MAX_SORTS {
            break;
        }
    }
    out
}

/// 並べ替えに使う式の並び。ふだんは OrderKey（ロット番号の列は大小を同じにした SortKey）・小数 N 桁で見せる列は丸めた数。
/// 日付の列（dates。date_columns）と、日付だけ・年月・年で見せる列は、日付の鍵が先・日付と読めない字はその後ろ（どちらの向きでも。
/// 「不明」が ▼ 新しい順の先頭に並ばない）。
fn order_key(col: &str, lot: &str, key: &str, expr: Option<&String>, dates: &[String]) -> Vec<String> {
    let q = expr.cloned().unwrap_or_else(|| qi(col));
    let plain = format!("OrderKey({q}, 0)");
    let head = match key {
        "date" => Some(format!("ToDate({q})")),
        "month" => Some(format!("SUBSTR(ToDate({q}), 1, 7)")),
        "year" => Some(format!("SUBSTR(ToDate({q}), 1, 4)")),
        "" if expr.is_none() && col != lot && dates.iter().any(|c| c == col) => Some(format!("OrderKey({q}, 1)")),
        _ => None,
    };
    if let Some(h) = head {
        let rest = format!("CASE WHEN {h} IS NULL THEN {plain} END");
        return vec![h, rest];
    }
    if let Some(n) = key.strip_prefix("round:") {
        return vec![format!("CASE WHEN typeof({plain}) IN ('integer', 'real') THEN ROUND({plain}, {n}) ELSE {plain} END")];
    }
    vec![if col == lot { format!("SortKey(UPPER(CStr({q})))") } else { plain }]
}

/// 計算列の名前 → SQL の式（formula::register）
pub type Exprs = HashMap<String, String>;

/// [(列, 向き, 鍵の形)] → ORDER BY の後ろ。exprs … 計算列の名前 → SQL の式。空欄はどちらの向きでも最後（Excel と同じ。版 3.182.0。
/// 前は ▲ で先頭に集まり、空欄の多い列では 1 画面ぜんぶが空欄になった）
fn order_sql(order: &[Sort], lot: &str, exprs: &Exprs, dates: &[String]) -> String {
    order
        .iter()
        .flat_map(|(c, d, k)| order_key(c, lot, k, exprs.get(c), dates).into_iter().map(move |x| format!("{x} {d} NULLS LAST")))
        .collect::<Vec<_>>()
        .join(",")
}

fn lot_key(col: &str) -> String {
    format!("UPPER(TRIM(CStr({})))", qi(col))
}

pub(crate) fn rowid_name(c: &Connection, t: &str, raw_cs: &[String]) -> Option<&'static str> {
    let kind: Option<String> = c.query_row("SELECT type FROM sqlite_master WHERE name = ?", [t], |r| r.get(0)).ok();
    if kind.as_deref() != Some("table") {
        return None;
    }
    for name in ROWID_NAMES {
        if raw_cs.iter().any(|x| x.to_lowercase() == name.to_lowercase()) {
            continue;
        }
        return c.prepare(&format!("SELECT {name} FROM {} LIMIT 0", qi(t))).ok().map(|_| *name);
    }
    None
}

/// まとめた並びの SQL（鍵の式 key と、並べ替えの前に置く式 lead を選べる形。作業実績の「作業でまとめる」）
#[allow(clippy::too_many_arguments)]
fn grouped_sql_by(
    t: &str,
    raw_cs: &[String],
    key: &str,
    lead: &[String],
    lot: &str,
    wh: &str,
    order: &[Sort],
    size: i64,
    rid: Option<&str>,
    exprs: &Exprs,
    dates: &[String],
) -> String {
    let mut by: Vec<String> = lead.to_vec();
    if !order.is_empty() {
        by.push(order_sql(order, lot, exprs, dates));
    }
    let over = if by.is_empty() { String::new() } else { format!("ORDER BY {}", by.join(",")) };
    let cols = raw_cs.iter().map(|x| qi(x)).collect::<Vec<_>>().join(", ");
    let steps = "
        k AS (SELECT *, CASE WHEN _tpa_k0 = '' THEN '#' || _tpa_rn ELSE _tpa_k0 END AS _tpa_k FROM b),
        g AS (SELECT *, MIN(_tpa_rn) OVER (PARTITION BY _tpa_k) AS _tpa_first, COUNT(*) OVER (PARTITION BY _tpa_k) AS _tpa_n FROM k),
        p AS (SELECT *, ROW_NUMBER() OVER (ORDER BY _tpa_first, _tpa_rn) AS _tpa_pos FROM g),
        q AS (SELECT *, MIN(_tpa_pos) OVER (PARTITION BY _tpa_k) AS _tpa_head FROM p),";
    let page = format!("r AS (SELECT *, DENSE_RANK() OVER (ORDER BY (_tpa_head - 1) / {size}) AS _tpa_page FROM q)");
    let qt = qi(t);
    match rid {
        Some(rid) => {
            let tail = raw_cs.iter().map(|x| format!("{qt}.{}", qi(x))).collect::<Vec<_>>().join(", ");
            format!(
                "WITH b AS (SELECT {rid} AS _tpa_id, ROW_NUMBER() OVER ({over}) AS _tpa_rn, {key} AS _tpa_k0 FROM {qt}{wh}),\
{steps} {page} SELECT {tail}, r._tpa_n, r._tpa_pos - r._tpa_head + 1, r._tpa_pos FROM r \
JOIN {qt} ON {qt}.{rid} = r._tpa_id WHERE r._tpa_page = ? ORDER BY r._tpa_pos"
            )
        }
        None => format!(
            "WITH b AS (SELECT *, ROW_NUMBER() OVER ({over}) AS _tpa_rn, {key} AS _tpa_k0 FROM {qt}{wh}),\
{steps} {page} SELECT {cols}, _tpa_n, _tpa_pos - _tpa_head + 1, _tpa_pos FROM r WHERE _tpa_page = ? ORDER BY _tpa_pos"
        ),
    }
}

/// 読んだ行（各行の値と、続きの数の列）。
type Rows = (Vec<Vec<Value>>, Vec<Vec<i64>>);

/// 行を読む（各行の値と、続きの数の列）。
fn read_rows(c: &Connection, sql: &str, params: &[SqlValue], ncols: usize) -> Result<Rows, String> {
    let mut st = c.prepare(sql).map_err(sql_err)?;
    let total = st.column_count();
    let mut rows = st.query(params_from_iter(params.iter())).map_err(sql_err)?;
    let (mut vals, mut extra) = (vec![], vec![]);
    while let Some(r) = rows.next().map_err(sql_err)? {
        let mut v = Vec::with_capacity(ncols);
        for i in 0..ncols {
            v.push(json_of(r.get_ref(i).map_err(sql_err)?));
        }
        let mut x = vec![];
        for i in ncols..total {
            x.push(r.get::<_, i64>(i).map_err(sql_err)?);
        }
        vals.push(v);
        extra.push(x);
    }
    Ok((vals, extra))
}

fn count(c: &Connection, sql: &str, params: &[SqlValue]) -> Result<i64, String> {
    c.query_row(sql, params_from_iter(params.iter()), |r| r.get::<_, Option<i64>>(0)).map(|v| v.unwrap_or(0)).map_err(sql_err)
}

pub fn date_columns(c: &Connection, t: &str, cs: &[String]) -> Result<Vec<String>, String> {
    let mut out = vec![];
    for col in cs {
        let q = qi(col);
        let mut st = c
            .prepare(&format!("SELECT {q} FROM {} WHERE {q} IS NOT NULL AND CStr({q})<>'' LIMIT {DATE_SAMPLE}", qi(t)))
            .map_err(sql_err)?;
        let mut rows = st.query([]).map_err(sql_err)?;
        let (mut n, mut dated) = (0usize, 0usize);
        while let Some(r) = rows.next().map_err(sql_err)? {
            n += 1;
            if pyfmt::to_date(&py_of(r.get_ref(0).map_err(sql_err)?)).is_some() {
                dated += 1;
            }
        }
        if n > 0 && dated as f64 / n as f64 >= DATE_RATIO {
            out.push(col.clone());
        }
    }
    Ok(out)
}

type DateKey = (String, u128, String, Vec<String>);

/// 写しは世代ごとに別のファイルなので、(ファイル, 更新時刻, 表, 列) が同じなら前の答えを使う（前の版と同じ）。
fn date_columns_cached(path: &Path, c: &Connection, t: &str, cs: &[String]) -> Result<Vec<String>, String> {
    static CACHE: OnceLock<Mutex<HashMap<DateKey, Vec<String>>>> = OnceLock::new();
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok());
    let Some(mtime) = mtime else { return date_columns(c, t, cs) };
    let key = (path.display().to_string(), mtime.as_nanos(), t.to_string(), cs.to_vec());
    let cache = CACHE.get_or_init(Mutex::default);
    if let Some(v) = cache.lock().unwrap().get(&key) {
        return Ok(v.clone());
    }
    let v = date_columns(c, t, cs)?;
    let mut m = cache.lock().unwrap();
    if m.len() > 32 {
        m.clear();
    }
    m.insert(key, v.clone());
    Ok(v)
}

fn date_hints(c: &Connection, t: &str, filters: &[Filter], today: NaiveDate) -> Result<Vec<Value>, String> {
    let mut out = vec![];
    let qt = qi(t);
    for f in filters.iter().filter(|f| relative_unit(&f.op).is_some()) {
        let col = qi(&f.column);
        let cut = cutoff_date(&f.op, &f.value, today)?;
        let (dated, newest, oldest): (i64, Option<String>, Option<String>) = c
            .query_row(
                &format!("SELECT COUNT(*), MAX(ToDate({col})), MIN(ToDate({col})) FROM {qt} WHERE ToDate({col}) IS NOT NULL"),
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(sql_err)?;
        let mut raw = Value::Null;
        if let Some(n) = &newest {
            let mut st = c.prepare(&format!("SELECT {col} FROM {qt} WHERE ToDate({col}) = ? LIMIT 1")).map_err(sql_err)?;
            let mut rows = st.query([n]).map_err(sql_err)?;
            if let Some(r) = rows.next().map_err(sql_err)? {
                raw = json_of(r.get_ref(0).map_err(sql_err)?);
            }
        }
        let alone = count(c, &format!("SELECT COUNT(*) FROM {qt} WHERE ToDate({col}) >= ?"), &[SqlValue::Text(cut.clone())])?;
        let filled = count(c, &format!("SELECT COUNT(*) FROM {qt} WHERE {col} IS NOT NULL AND CStr({col})<>''"), &[])?;
        out.push(json!({"column": f.column, "op": f.op, "value": f.value, "cutoff": cut, "dated": dated, "filled": filled,
                        "newest": newest, "newestRaw": raw, "oldest": oldest, "alone": alone}));
    }
    Ok(out)
}

/// 一覧の1ページ（前の版と同じ答え）。default_page_size は設定の件数（引数に page_size が無いとき）。
/// スライサーに並べる値（重複なし）と、ほかの絞り込みのもとでの件数（前の版と同じ答え）。
/// 失敗は (状態, 理由)。列が無いときは 400。
pub fn slicer(path: &Path, a: &Args, column: &str, key: &str, o: &Opts, today: NaiveDate) -> Result<Value, (u16, String)> {
    let t0 = Instant::now();
    let down = |e: String| (503, e);
    let q = pyfmt::strip(&a.search).to_string();
    let c = connect_ro(path).map_err(down)?;
    let names = tables(&c).map_err(down)?;
    let t = o.pick(&names, &a.table);
    if t.is_empty() {
        return Err((503, o.no_table()));
    }
    let cs = dedup(&raw_columns(&c, &t).map_err(down)?);
    if !cs.iter().any(|x| x == column) {
        return Err((400, format!("列「{column}」がありません。")));
    }
    let kind = slice_key_kind(key);
    let (mut where_parts, mut params): (Vec<String>, Vec<SqlValue>) = (vec![], vec![]);
    if !q.is_empty() {
        let (w, wp) = search_part(&c, &t, &cs, &q);
        where_parts.push(w);
        params.extend(wp);
    }
    let (fp, fpp) = build_filter_where(&safe_filters(&a.filters, &cs), today, &Exprs::new()).map_err(down)?;
    where_parts.extend(fp);
    params.extend(fpp);
    let hit = if where_parts.is_empty() {
        "COUNT(*)".to_string()
    } else {
        format!("SUM(CASE WHEN {} THEN 1 ELSE 0 END)", where_parts.join(" AND "))
    };
    let sql = format!(
        "SELECT v, n, a FROM (SELECT {} AS v, {hit} AS n, COUNT(*) AS a FROM {} GROUP BY 1) ORDER BY OrderKey(v, 0) NULLS LAST, v LIMIT {}",
        slice_key(column, &kind, None),
        qi(&t),
        MAX_SLICER_VALUES + 1
    );
    let mut st = c.prepare(&sql).map_err(|e| down(sql_err(e)))?;
    let mut rows = st.query(rusqlite::params_from_iter(params.iter())).map_err(|e| down(sql_err(e)))?;
    let mut values = vec![];
    while let Some(r) = rows.next().map_err(|e| down(sql_err(e)))? {
        let v: Option<String> = r.get(0).map_err(|e| down(sql_err(e)))?;
        let n: Option<i64> = r.get(1).map_err(|e| down(sql_err(e)))?;
        let all: i64 = r.get(2).map_err(|e| down(sql_err(e)))?;
        values.push(json!({"value": v.unwrap_or_default(), "count": n.unwrap_or(0), "all": all}));
    }
    let truncated = values.len() > MAX_SLICER_VALUES;
    values.truncate(MAX_SLICER_VALUES);
    Ok(json!({
        "table": t, "column": column, "key": kind, "values": values, "truncated": truncated,
        "timing": {"server": t0.elapsed().as_millis() as i64},
    }))
}

/// 計算列のスライサー: 式が使う列（columns の JSON）の値の組（重複なし・元の型のまま）と、ほかの絞り込みのもとでの件数
/// （前の版と同じ答え）。画面が組ごとに式を計算してスライサーの値にする。失敗は (状態, 理由)。
pub fn slicer_combos(path: &Path, a: &Args, columns: &str, o: &Opts, today: NaiveDate) -> Result<Value, (u16, String)> {
    let t0 = Instant::now();
    let down = |e: String| (503, e);
    let q = pyfmt::strip(&a.search).to_string();
    let c = connect_ro(path).map_err(down)?;
    let names = tables(&c).map_err(down)?;
    let t = o.pick(&names, &a.table);
    if t.is_empty() {
        return Err((503, "表が 1 つもありません。".into()));
    }
    let cs = dedup(&raw_columns(&c, &t).map_err(down)?);
    let cols = tuple_columns(serde_json::from_str::<Value>(columns).ok().as_ref(), &cs);
    if cols.is_empty() {
        return Err((400, format!("計算列のスライサーは、表にある列を 1〜{MAX_TUPLE_COLUMNS} 個使う式だけです。")));
    }
    let (mut where_parts, mut params): (Vec<String>, Vec<SqlValue>) = (vec![], vec![]);
    if !q.is_empty() {
        let (w, wp) = search_part(&c, &t, &cs, &q);
        where_parts.push(w);
        params.extend(wp);
    }
    let (fp, fpp) = build_filter_where(&safe_filters(&a.filters, &cs), today, &Exprs::new()).map_err(down)?;
    where_parts.extend(fp);
    params.extend(fpp);
    let hit = if where_parts.is_empty() {
        "COUNT(*)".to_string()
    } else {
        format!("SUM(CASE WHEN {} THEN 1 ELSE 0 END)", where_parts.join(" AND "))
    };
    let keys = cols.iter().map(|x| qi(x)).collect::<Vec<_>>().join(", ");
    let tie = cols.iter().map(|x| format!("SortKey({0}), {0}", qi(x))).collect::<Vec<_>>().join(", ");
    let sql = format!(
        "SELECT {keys}, {hit} AS n, COUNT(*) AS a FROM {} GROUP BY {keys} ORDER BY n DESC, a DESC, {tie} LIMIT {}",
        qi(&t),
        MAX_COMBOS + 1
    );
    let k = cols.len();
    let mut st = c.prepare(&sql).map_err(|e| down(sql_err(e)))?;
    let mut rows = st.query(rusqlite::params_from_iter(params.iter())).map_err(|e| down(sql_err(e)))?;
    let mut combos = vec![];
    while let Some(r) = rows.next().map_err(|e| down(sql_err(e)))? {
        let mut values = vec![];
        for i in 0..k {
            values.push(json_of(r.get_ref(i).map_err(|e| down(sql_err(e)))?));
        }
        let n: Option<i64> = r.get(k).map_err(|e| down(sql_err(e)))?;
        let all: i64 = r.get(k + 1).map_err(|e| down(sql_err(e)))?;
        combos.push(json!({"values": values, "count": n.unwrap_or(0), "all": all}));
    }
    let truncated = combos.len() > MAX_COMBOS;
    combos.truncate(MAX_COMBOS);
    Ok(
        json!({"table": t, "columns": cols, "combos": combos, "truncated": truncated, "timing": {"server": t0.elapsed().as_millis() as i64}}),
    )
}

/// 1 ページ分（前の版と同じ答え）。o … どの元を引くか（表・候補・件数・ロット番号の列）。
/// conv … 計算列の式の conv が引く変換表。grouping … 作業でまとめる係（作業実績の work=1。src/worksum.rs）
pub fn query(
    path: &Path,
    a: &Args,
    o: &Opts,
    today: NaiveDate,
    conv: &Arc<Tables>,
    mut grouping: Option<&mut Grouping>,
) -> Result<Value, String> {
    let default_page_size = o.page_size;
    let t0 = Instant::now();
    // page は max(1, 整数に読んだ page)（読み方は Python の int()）。i64 に入らない頁（Big）は桁のまま持ち、問い合わせで落とす（下の start・p.push。
    // 前の版と同じ 503）。版 3.104.0 の作った後の採点: 前は i64 の端へ丸めて 200 の空の頁を答えた
    let page: Option<i64> = match a.page.as_deref() {
        None | Some("") => Some(1),
        Some(p) => match pyfmt::py_int(p)? {
            pyfmt::PyInt::Small(n) => Some(n.max(1)),
            pyfmt::PyInt::Big(s) if s.starts_with('-') => Some(1),
            pyfmt::PyInt::Big(_) => None,
        },
    };
    let size = match a.page_size.as_deref() {
        None => {
            if default_page_size == 0 {
                PAGE_SIZE_DEFAULT
            } else {
                default_page_size
            }
        }
        Some("") => PAGE_SIZE_DEFAULT,
        Some(s) => pyfmt::py_int(s)?.saturating(),
    }
    .clamp(1, PAGE_SIZE_MAX);
    let q = pyfmt::strip(&a.search).to_string();
    let c = connect_ro(path)?;
    let names = tables(&c)?;
    let t = o.pick(&names, &a.table);
    if t.is_empty() {
        return Err(o.no_table());
    }
    let raw_cs = raw_columns(&c, &t)?;
    let cs = dedup(&raw_cs);
    let (mut where_parts, mut params): (Vec<String>, Vec<SqlValue>) = (vec![], vec![]);
    if !q.is_empty() {
        let (w, wp) = search_part(&c, &t, &cs, &q);
        where_parts.push(w);
        params.extend(wp);
    }
    let fl = safe_filters(&a.filters, &cs);
    let (fp, fpp) = build_filter_where(&fl, today, &Exprs::new())?;
    where_parts.extend(fp);
    params.extend(fpp);
    let base = (if where_parts.is_empty() { String::new() } else { format!(" WHERE {}", where_parts.join(" AND ")) }, params.clone());
    let lot = lot_column(&cs, o.lot_col.as_deref());
    // 計算列（版 3.59.0）: 式を SQLite の関数にして、並べ替えの鍵に使う。読めない式の列は並べ替えから外れる
    let exprs = match formula::clean_calc(&a.calc) {
        Some(calc) => formula::register(&c, &calc, &raw_cs, conv, qi).map_err(sql_err)?,
        None => Exprs::new(),
    };
    let sortable: Vec<String> = cs.iter().cloned().chain(exprs.keys().filter(|k| !cs.contains(k)).cloned()).collect();
    let order_parts = safe_sorts(&a.sorts, &sortable);
    let dcols = date_columns_cached(path, &c, &t, &cs)?;
    // まとめの係（作業でまとめる）: 鍵・並べ替えの前に置く式・帯で押した日・直の絞り込み（数の帯は外した物で数える）
    let plan = match grouping.as_deref_mut() {
        Some(g) => g.prepare(&c, &cs)?,
        None => None,
    };
    if let Some((w, p)) = plan.as_ref().and_then(|p| p.filter.clone()) {
        where_parts.extend(w);
        params.extend(p);
    }
    let wh = if where_parts.is_empty() { String::new() } else { format!(" WHERE {}", where_parts.join(" AND ")) };
    let order = if order_parts.is_empty() { String::new() } else { format!(" ORDER BY {}", order_sql(&order_parts, &lot, &exprs, &dcols)) };
    let qt = qi(&t);
    let total = count(&c, &format!("SELECT COUNT(*) FROM {qt}{wh}"), &params)?;
    // start = (page - 1) * size。i64 を超えると「datatype mismatch」（503。前の版と同じ答え。前の版は OFFSET の字が小数に読まれた）
    let start = page.and_then(|p| (p - 1).checked_mul(size));
    let mut out = Map::new();
    let levels = gather::Plan::of(&a.levels, &a.formats, &cs, &lot).filter(|_| plan.is_none());
    let (rows, first, last) = if let Some(lv) = levels {
        let rid = rowid_name(&c, &t, &raw_cs);
        let from = gather::From { c: &c, path, table: &t, cs: &raw_cs, wh: &wh, order: &order, params: &params, rid };
        let all = from.arranged(&lv)?;
        if a.heads.is_empty() {
            let start = start.ok_or("datatype mismatch")?;
            let rows = from.page(&all, start as usize, size as usize)?;
            if start == 0 {
                out.insert("runs".into(), all.runs_json());
            }
            let fl = if rows.is_empty() { (0, 0) } else { (start + 1, start + rows.len() as i64) };
            (rows, fl.0, fl.1)
        } else {
            out.insert("heads".into(), Value::Array(from.heads(&lv, &all, &a.heads)?));
            (vec![], 0, 0)
        }
    } else if let (Some(p), true) = (&plan, a.runs) {
        let salt = grouping.as_deref().map(|g| g.salt()).unwrap_or_default();
        let mut by = p.lead.clone();
        by.extend((!order_parts.is_empty()).then(|| order_sql(&order_parts, &lot, &exprs, &dcols)));
        let order = format!(" ORDER BY {}", by.join(","));
        let rid = rowid_name(&c, &t, &raw_cs);
        let from = gather::From { c: &c, path, table: &t, cs: &raw_cs, wh: &wh, order: &order, params: &params, rid };
        let all = from.arranged(&gather::Plan::by_key(&p.key, format!("{salt}{}", a.calc)))?;
        let start = start.ok_or("datatype mismatch")?;
        let rows = from.page(&all, start as usize, size as usize)?;
        if start == 0 {
            out.insert("runs".into(), all.runs_json());
        }
        out.insert("groupCount".into(), json!(all.runs.len()));
        let fl = if rows.is_empty() { (0, 0) } else { (start + 1, start + rows.len() as i64) };
        (rows, fl.0, fl.1)
    } else if plan.is_some() || (a.group && !lot.is_empty()) {
        let (key, lead) = match &plan {
            Some(p) => (p.key.clone(), p.lead.clone()),
            None => (lot_key(&lot), vec![]),
        };
        let sql = grouped_sql_by(&t, &raw_cs, &key, &lead, &lot, &wh, &order_parts, size, rowid_name(&c, &t, &raw_cs), &exprs, &dcols);
        let mut p = params.clone();
        // 頁は SQL の引数（i64 に入らない頁は断る。断る言葉は前の版と同じ）
        p.push(SqlValue::Integer(page.ok_or("Python int too large to convert to SQLite INTEGER")?));
        let (rows, extra) = read_rows(&c, &sql, &p, raw_cs.len())?;
        let groups: Vec<Value> = extra.iter().map(|x| json!([x[0], x[1]])).collect();
        let (first, last) = (extra.first().map(|x| x[2]).unwrap_or(0), extra.last().map(|x| x[2]).unwrap_or(0));
        let gc = count(
            &c,
            &format!("SELECT COUNT(DISTINCT NULLIF(k, '')) + COALESCE(SUM(k = ''), 0) FROM (SELECT {key} AS k FROM {qt}{wh})"),
            &params,
        )?;
        out.insert("groups".into(), Value::Array(groups));
        out.insert("groupCount".into(), json!(gc));
        (rows, first, last)
    } else {
        let start = start.ok_or("datatype mismatch")?;
        let (rows, _) = read_rows(&c, &format!("SELECT * FROM {qt}{wh}{order} LIMIT {size} OFFSET {start}"), &params, raw_cs.len())?;
        let fl = if rows.is_empty() { (0, 0) } else { (start + 1, start + rows.len() as i64) };
        (rows, fl.0, fl.1)
    };
    let hints = if total == 0 { date_hints(&c, &t, &fl, today)? } else { vec![] };
    let rows: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let mut m = Map::new();
            for (col, v) in raw_cs.iter().zip(r) {
                m.insert(col.clone(), v); // 同じ名前の列は後ろの値（前の版と同じ）
            }
            Value::Object(m)
        })
        .collect();
    if let Some(g) = grouping.as_deref() {
        // 続きのページは、日・直ごとの数を数え直さない（1 ページ目と同じ）
        let part = a.runs && start.is_some_and(|s| s > 0);
        out.insert("work".into(), g.extra(&c, &t, &cs, &dcols, &base.0, &base.1, &rows, part)?);
    }
    let ml = safe_marks(&a.marks, &cs);
    if !ml.is_empty() {
        out.insert("marks".into(), json!(mark_rows(&c, &ml, &rows, today)?));
        out.insert("markCounts".into(), json!(mark_counts(&c, &t, &ml, &wh, &params, today)?));
    }
    let base = json!({
        "table": t, "tables": names, "columns": cs, "lotColumn": lot, "dateColumns": dcols,
        "today": today.format("%Y-%m-%d").to_string(), "dateHints": hints, "rows": rows,
        "count": total, "page": page, "page_size": size, "range": [first, last],
        "filters_applied": fl.len(),
        "sorts": order_parts.iter().map(|(c, d, k)| {
            let mut o = json!({"column": c, "dir": d.to_lowercase()});
            if !k.is_empty() {
                o["key"] = json!(k);
            }
            o
        }).collect::<Vec<_>>(),
        "timing": {"server": t0.elapsed().as_millis() as u64},
    });
    if let Value::Object(b) = base {
        out.extend(b);
    }
    Ok(Value::Object(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_text_like_python() {
        let a = Args::from_query("search=%E6%97%A5+%E6%9C%AC&page=2&group=1&page=9&filters=%5B%5D&x=%zz");
        assert_eq!((a.search.as_str(), a.page.as_deref(), a.group, a.filters.as_str()), ("日 本", Some("2"), true, "[]"));
        assert_eq!(unquote("100%"), "100%");
        assert_eq!(unquote("%zz%4"), "%zz%4");
    }

    #[test]
    fn like_pattern_like_python() {
        // 事例の表は前の版の試験と同じ物（program/tests/fixtures/like_cases.json）
        let cases: Value = serde_json::from_str(include_str!("../../program/tests/fixtures/like_cases.json")).unwrap();
        for x in cases["patterns"].as_array().unwrap() {
            let got = like_pattern(x["value"].as_str().unwrap(), x["mode"].as_str().unwrap());
            assert_eq!(got, (x["pattern"].as_str().unwrap().to_string(), x["wild"].as_bool().unwrap()), "{x}");
        }
        assert_eq!(unescape_wild("A~*B~~~x"), "A*B~~x");
    }

    #[test]
    fn date_range_like_python() {
        let s = |x: &str| Some(x.to_string());
        assert_eq!(date_range("2025-04-01..2025-09-30"), (s("2025-04-01"), s("2025-09-30")));
        assert_eq!(date_range(" 2025-04-01 .."), (s("2025-04-01"), None), "片側だけ");
        assert_eq!(date_range("..2025-02-30"), (None, None), "無い日は読まない");
        assert_eq!(date_range("2025-4-1..0000-01-01"), (None, None), "形の違う字・0 年は読まない");
        assert_eq!(date_range("2025-04-01"), (s("2025-04-01"), None), "区切りが無ければ始めだけ");
    }

    #[test]
    fn cutoff_like_python() {
        let d = NaiveDate::from_ymd_opt(2026, 3, 31).unwrap();
        assert_eq!(cutoff_date("within_months", "1", d).unwrap(), "2026-02-28", "月末に合わせる");
        assert_eq!(cutoff_date("within_years", "2", NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()).unwrap(), "2022-02-28");
        assert_eq!(cutoff_date("within_days", "x", d).unwrap(), "2026-03-31", "読めなければ 0");
        assert_eq!(cutoff_date("within_weeks", "1.9", d).unwrap(), "2026-03-24", "小数は切り捨て");
        assert_eq!(cutoff_date("within_days", "-5", d).unwrap(), "2026-03-31", "負は 0");
        assert!(cutoff_date("within_days", "inf", d).is_err());
    }

    /// 一覧の見出しを押したときの並び（▲ と ▼）を、人が仕様から書いた事例の表と比べる（本物の問い合わせの口で）
    #[test]
    fn header_sort_orders_by_meaning() {
        let table: Value = serde_json::from_str(include_str!("../../program/tests/fixtures/order_cases.json")).unwrap();
        let dir = std::env::temp_dir().join(format!("lotscope-order-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut bad = vec![];
        for (i, case) in table["cases"].as_array().unwrap().iter().enumerate() {
            let db = dir.join(format!("{i}.sqlite3"));
            let c = Connection::open(&db).unwrap();
            c.execute_batch("CREATE TABLE t (ロット番号, 値)").unwrap();
            for (n, v) in case["values"].as_array().unwrap().iter().enumerate() {
                let v = match v {
                    Value::Null => SqlValue::Null,
                    Value::Number(x) => SqlValue::Integer(x.as_i64().unwrap()),
                    x => SqlValue::Text(x.as_str().unwrap().into()),
                };
                c.execute("INSERT INTO t VALUES (?, ?)", rusqlite::params![format!("L{n}"), v]).unwrap();
            }
            drop(c);
            let asc = case["asc"].as_array().unwrap().clone();
            let blanks = case["blanks"].as_u64().unwrap_or(0) as usize;
            let last = case["last"].as_array().cloned().unwrap_or_default();
            for (dir, mut want) in [("asc", asc.clone()), ("desc", asc.into_iter().rev().collect::<Vec<_>>())] {
                want.extend(last.iter().cloned());
                for group in [false, true] {
                    let a = Args { sorts: json!([{"column": "値", "dir": dir}]).to_string(), group, ..Args::default() };
                    let today = NaiveDate::from_ymd_opt(2026, 10, 3).unwrap();
                    let got = query(&db, &a, &Opts::quality("t", 500), today, &Arc::default(), None).unwrap();
                    let got: Vec<Value> = got["rows"].as_array().unwrap().iter().map(|r| r["値"].clone()).collect();
                    let (head, tail) = got.split_at(got.len() - blanks);
                    if head != want || !tail.iter().all(|v| v.as_str().is_none_or(|s| s.trim().is_empty())) {
                        bad.push(format!("{} {dir}（まとめ {group}）: {got:?}（表 {want:?}）", case["name"]));
                    }
                }
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn sort_key_like_python() {
        let k = |v: Py| sort_key(&v);
        for blank in ["", "  ", "\u{3000}"] {
            assert_eq!(k(Py::Text(blank)), SqlValue::Null, "空欄はまとめる");
        }
        assert_eq!(k(Py::None), SqlValue::Null);
        assert_eq!(k(Py::Int(54)), SqlValue::Integer(54));
        assert_eq!(k(Py::Text(" 54 ")), SqlValue::Real(54.0), "数に読める字は数");
        assert_eq!(k(Py::Text("1e-05")), SqlValue::Real(1e-05));
        assert_eq!(k(Py::Text("+.5")), SqlValue::Real(0.5));
        assert_eq!(k(Py::Text("2.")), SqlValue::Real(2.0));
        for (v, want) in [(" 100%", "100%"), ("1-2", "1-2"), ("e5", "e5"), ("a]b ", "a]b"), ("Ｌ－１", "Ｌ－１")] {
            assert_eq!(k(Py::Text(v)), SqlValue::Text(want.into()));
        }
        assert_eq!(k(Py::Blob(b"\x00\x01")), SqlValue::Text("b'\\x00\\x01'".into()));
    }
}
