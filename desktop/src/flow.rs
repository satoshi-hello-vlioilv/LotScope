//! 流れの列（版 3.171.0。利用者の要望 2026-12-17: 設備ごとの 日量 × 平均滞留時間 × 平均作業時間 を、バブルに限らず自由に組み合わせたい）。
//!
//! 作業実績（データ元「実績」）の列に、ロットの流れから数える 5 つの列を足す。計算列と同じに、段・値・条件・期間・明細・計算列の式で使える
//! （1 行ごとの値。言葉は HINTS。組む所の札の説明にも出す）:
//! - 流れ_滞留(時間): 同じロットの前の工程（別の設備でも）の作業終了の最も遅い時刻 → この作業開始。負は 0。前の工程が無ければ空
//! - 流れ_作業時間(時間): 作業開始 → 作業終了（作業の読み〈operation::read_ops〉の決まり: 同じ作業開始の行は 1 つの作業・終わりが前なら
//!   翌日・168 時間を超える／逆の作業と、動いている作業は空）。1 つの作業のどの行も同じ値
//! - 流れ_前の設備: その最も遅い作業終了の工程の設備
//! - 流れ_工程の順: ロットの中で何番目の工程か（作業開始の読める工程を 1 から）
//! - 流れ_チャージの頭: その作業（同じ設備で作業開始が同じ行＝1 チャージ。集計の「ロット数」と同じまとめ方）の最初の行が 1、ほかは 0。
//!   条件に「＝ 1」を置くと 1 チャージ 1 行になる: 作業時間のようにチャージで同じ値はチャージごとの平均になるが、重量・出来高・滞留のように
//!   行ごとに違う値は最初の行の値だけになる（チャージで束ねた和ではない。作った後の採点の割れ C）
//!
//! 数え方の決まり（walk: 待ち・前の設備・工程の順）と集め方（gather・split_far）はロットの流れのパネルと同じ関数。ただし平均は同じにならない
//! ことがある（作った後の採点の割れ E）: 集計は期間に入る行だけを行の数で重む（同じロットが 1 つの作業に 2 行なら 2 回）。パネルの設備ごとの
//! 平均の待ち（flowEquips の wait）は、選んだロットの期間の前後 62 日の工程も入れ、1 工程 1 回で数える。期間の無いとき・1 ロット 1 行なら同じ。
//! ロットは、データ元のロット番号の列で見分ける（パネルのキーの既定と同じ）。表は、表示する全部の作業実績の設備から、パネルの期間の前後 62 日まで
//! 読んで作る（パネルの設備・条件・検索には依らない: 前の工程が別の設備・条件の外でも滞留を数える。表示しない設備の工程は入らない）。
//! 読めない設備は飛ばして数え、パネルの知らせ（note）で、その設備を通ったロットの後ろの工程が違う数になることを言う。表は設備ファイルの指紋と期間と時（%H）で覚え（CACHE）、同じ鍵を作っている途中の問い合わせは
//! 作り終わりを待って同じ表を使う（BUILDING。ダッシュボードを開くとパネルが同時に問うので、表を何枚も作らない）。
//! 集計（pivot::open_part）は、行の番号から表を引く SQL の関数（ls_flow）を接続に登録し、列の式にする（計算列の式の引数も差し替える）。
//! 答えは desktop/tests/flow_cases.rs が、人が仕様から書いた事例の表（program/tests/fixtures/flow_cases.json）とロットの流れの答えに突き合わせる。

use crate::lotflow;
use crate::operation::{self, ReadArgs, NO_LOT};
use crate::pivot::Part;
use chrono::NaiveDateTime;
use rusqlite::functions::FunctionFlags;
use rusqlite::types::Value as SqlValue;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub const WAIT: &str = "流れ_滞留(時間)";
pub const WORK: &str = "流れ_作業時間(時間)";
pub const PREV: &str = "流れ_前の設備";
pub const ORDER: &str = "流れ_工程の順";
pub const HEAD: &str = "流れ_チャージの頭";
/// 列の並び（ls_flow の 2 つ目の引数は、この並びの番号）
pub const COLUMNS: [&str; 5] = [WAIT, WORK, PREV, ORDER, HEAD];
/// 表を引く SQL の関数の名前
const FUNC: &str = "ls_flow";
/// 覚える表の数（パネルの期間ごと。古い物から捨てる）
const KEEP: usize = 4;

/// 1 行の流れの値
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    pub wait: Option<f64>,
    pub work: Option<f64>,
    /// 前の工程の設備（Table::names の番号）
    pub prev: Option<u32>,
    pub order: Option<u32>,
    pub head: bool,
}

/// 流れの表: 設備ごとの、行の番号 → 流れの値
#[derive(Default)]
pub struct Table {
    /// 設備の名前（読めた設備の並び）
    pub names: Arc<Vec<String>>,
    by: HashMap<String, Arc<HashMap<i64, Cell>>>,
    /// 読めなかった設備 {name, error}（飛ばして数えた。知らせは note）
    pub skipped: Vec<Value>,
}

impl Table {
    /// その設備の行の表（読めなかった設備は None）
    pub fn rows(&self, part: &str) -> Option<Arc<HashMap<i64, Cell>>> {
        self.by.get(part).cloned()
    }
}

/// 字（パネルの段・値・条件・期間の JSON など）が流れの列を名指すか
pub fn named_in(text: &str) -> bool {
    COLUMNS.iter().any(|c| text.contains(c))
}

/// 時間（分 → 時間）
fn hours(m: f64) -> f64 {
    m / 60.0
}

/// 流れの列は全部の設備の工程から数え、パネルの条件・検索には依らない（条件では絞れない）。行が多すぎるときの直し方
fn how_to_narrow() -> String {
    format!(
        "流れの列は、表示するすべての作業実績の設備の工程から、パネルの期間の前後 {} 日まで読んで数えます（パネルの条件・検索では絞れません）。\
         行が多すぎるときは、パネルに期間を決めてください。",
        operation::LEAD_AROUND_DAYS
    )
}

/// 流れの列を数えられないわけの文（どの設備も読めない）
pub fn refuse(why: &str) -> String {
    format!("流れの列を数えられません（{why}）。{}", how_to_narrow())
}

/// 読めなかった設備（{name, error}。表の skipped と、写している最中・見つからない設備）のパネルの知らせ（⚠ の札）。無ければ None。
/// 読めない設備を飛ばして数えるので、その設備を通ったロットの後ろの工程の滞留・前の設備・工程の順が違う数になることを言う（作った後の採点の割れ A:
/// 前は「その設備の流れの列は空」としか言わず、後ろの設備の滞留が黙って違う数になった）
pub fn note(skipped: &[Value]) -> Option<String> {
    if skipped.is_empty() {
        return None;
    }
    let what: Vec<String> = skipped
        .iter()
        .map(|x| {
            let (n, e) = (x["name"].as_str().unwrap_or(""), x["error"].as_str().unwrap_or("").replace(operation::NARROW, ""));
            if e.is_empty() {
                n.to_string()
            } else {
                format!("{n}（{}）", e.trim_end_matches('。'))
            }
        })
        .collect();
    // 行が多すぎた設備があるときだけ、直し方（期間を決める。条件では絞れない）を足す
    let many = skipped.iter().any(|x| x["error"].as_str().is_some_and(|e| e.contains(operation::NARROW)));
    Some(format!(
        "流れの列は、読めない設備 {} を飛ばして数えています（その設備の行は空。その設備を通ったロットの後ろの工程の滞留・前の設備・工程の順は、\
         その設備を飛ばした数です）。{}",
        what.join("・"),
        if many { how_to_narrow() } else { String::new() }
    ))
}

/// 表を作る。parts は表示する全部の作業実績の設備、args は期間だけを持つ読む引数（検索・条件・計算列は空にして渡す）。
/// 読めない設備は飛ばして skipped に入れる（知らせは note）。どの設備も読めなければ Err
pub fn build<'a>(parts: Vec<Part>, args: impl Fn() -> ReadArgs<'a>, now: NaiveDateTime) -> Result<Table, String> {
    let (mut reads, mut names, mut skipped) = (vec![], vec![], vec![]);
    let total = parts.len();
    for (i, part) in parts.into_iter().enumerate() {
        crate::progress::step("flow", i, total); // 流れの列: 読み終えた設備 i / total
        let mut a = args();
        a.lots = true;
        a.keys = vec![]; // データ元のロット番号の列（ロットの流れのパネルの既定と同じ）
        a.reach = true;
        a.around = if a.period.is_some() { operation::LEAD_AROUND_DAYS } else { 0 };
        a.rowids = true;
        match operation::read_ops(&part, &a) {
            Ok(r) => {
                names.push(part.name.clone());
                reads.push(r);
            }
            Err(e) => skipped.push(json!({"name": part.name, "error": e.text()})),
        }
    }
    crate::progress::step("flow", total, total);
    if reads.is_empty() {
        return Err(refuse(
            &note(&skipped).map(|_| "読める設備がありません".to_string()).unwrap_or_else(|| "作業実績の設備がありません".into()),
        ));
    }
    let mut maps: Vec<HashMap<i64, Cell>> = reads.iter().map(|_| HashMap::new()).collect();
    // 作業ごと: 作業時間とチャージの頭（作業の最初の行〈行の番号の最も小さい行〉が 1）
    for (eq, r) in reads.iter().enumerate() {
        for op in &r.ops {
            let work = match (op.start, op.end) {
                (Some(a), Some(b)) if !op.running => Some(hours((b - a).num_seconds() as f64 / 60.0)),
                _ => None,
            };
            let first = op.rids.iter().map(|x| x.0).filter(|x| *x >= 0).min();
            for &(rid, _) in &op.rids {
                if rid >= 0 {
                    maps[eq].insert(rid, Cell { work, head: Some(rid) == first, ..Cell::default() });
                }
            }
        }
    }
    // ロットの工程ごと: 滞留・前の設備・工程の順を、そのロットの行へ
    for st in lotflow::flow_steps(&reads, 1, now) {
        for &(rid, li) in &st.op.rids {
            if li == NO_LOT || li as usize != st.li || rid < 0 {
                continue;
            }
            let c = maps[st.eq].entry(rid).or_default();
            c.wait = st.wait.map(hours);
            c.prev = st.prev.map(|p| p as u32);
            c.order = Some(st.order as u32);
        }
    }
    let by = names.iter().cloned().zip(maps.into_iter().map(Arc::new)).collect();
    Ok(Table { names: Arc::new(names), by, skipped })
}

type Kept = Vec<(String, Arc<Table>)>;
static CACHE: Mutex<Kept> = Mutex::new(Vec::new());
/// 作っている途中の鍵（鍵ごとの錠。同じ鍵の問い合わせは作り終わりを待つ。作った後の採点の割れ F: パネル 3 枚が同時に表を 3 枚作っていた）
static BUILDING: Mutex<Vec<(String, Arc<Mutex<()>>)>> = Mutex::new(Vec::new());

fn kept(key: &str) -> Option<Arc<Table>> {
    CACHE.lock().ok().and_then(|m| m.iter().find(|(k, _)| k == key).map(|(_, t)| t.clone()))
}

/// 覚えた表（key: 設備ファイルの指紋・期間・時。呼ぶ所が作る）を返す。無ければ make で作って覚える（作れなければ覚えない）。
/// 同じ鍵を別の糸が作っている間は、作り終わりを待って覚えた表を使う（作れなかったときは、待った糸が作り直す）
pub fn cached(key: &str, make: impl FnOnce() -> Result<Table, String>) -> Result<Arc<Table>, String> {
    if let Some(t) = kept(key) {
        return Ok(t);
    }
    let gate = {
        let mut b = BUILDING.lock().map_err(|_| "流れの列の表を作れません（錠）".to_string())?;
        match b.iter().find(|(k, _)| k == key) {
            Some((_, g)) => g.clone(),
            None => {
                let g = Arc::new(Mutex::new(()));
                b.push((key.to_string(), g.clone()));
                g
            }
        }
    };
    let held = gate.lock().unwrap_or_else(|e| e.into_inner());
    let got = match kept(key) {
        Some(t) => Ok(t),
        None => make().map(|t| {
            let t = Arc::new(t);
            if let Ok(mut m) = CACHE.lock() {
                m.retain(|(k, _)| k != key);
                if m.len() >= KEEP {
                    m.remove(0);
                }
                m.push((key.to_string(), t.clone()));
            }
            t
        }),
    };
    drop(held);
    if let Ok(mut b) = BUILDING.lock() {
        b.retain(|(_, g)| !Arc::ptr_eq(g, &gate)); // 待っている糸は自分の錠の写しを持つので、外してよい
    }
    got
}

/// 接続に表を引く関数を登録し、列の名前 → SQL の式（rowid は行の番号の名前）を返す
pub fn register(c: &Connection, table: &Table, part: &str, rowid: &str) -> rusqlite::Result<Vec<(String, String)>> {
    let rows = table.rows(part).unwrap_or_default();
    let names = table.names.clone();
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    c.create_scalar_function(FUNC, 2, flags, move |ctx| {
        let (rid, k): (i64, i64) = (ctx.get(0)?, ctx.get(1)?);
        let Some(x) = rows.get(&rid) else { return Ok(SqlValue::Null) };
        let num = |v: Option<f64>| v.map_or(SqlValue::Null, SqlValue::Real);
        Ok(match k {
            0 => num(x.wait),
            1 => num(x.work),
            2 => x.prev.and_then(|p| names.get(p as usize)).map_or(SqlValue::Null, |n| SqlValue::Text(n.clone())),
            3 => x.order.map_or(SqlValue::Null, |o| SqlValue::Integer(o as i64)),
            _ => SqlValue::Integer(x.head as i64),
        })
    })?;
    Ok(COLUMNS.iter().enumerate().map(|(k, c)| (c.to_string(), format!("{FUNC}({rowid}, {k})"))).collect())
}

/// 組む所のカラムの札の説明（COLUMNS の並び）
const HINTS: [&str; 5] = [
    "同じロット（ロット番号の列。30 日より離れたら別のロット）の前の工程（別の設備でも）の作業終了の最も遅い時刻から、この作業開始までの時間。\
     負は 0・前の工程が無ければ空。平均は行の数で重む",
    "作業開始から作業終了までの時間。同じ設備で作業開始が同じ行は 1 つの作業（1 チャージ）で、どの行も同じ値。終わりの記録が無い・7 日より長い・\
     動いている作業は空。チャージごとの平均は、条件「流れ_チャージの頭 ＝ 1」で",
    "この作業の前の工程（作業終了の最も遅い工程）の設備",
    "ロットの中で何番目の工程か（作業開始の読める工程を 1 から）",
    "同じ設備で作業開始が同じ行（1 チャージ）の最初の行だけ 1。合計はロット数と同じ。条件「＝ 1」で 1 チャージ 1 行（作業時間などチャージで同じ値の\
     平均に。重量・出来高・滞留などの行ごとの値は最初の行だけになるので、合計は条件なしで）",
];

/// どの札にも足す言葉（どこから数えるか）
const HINT_FROM: &str =
    "表示するすべての作業実績の設備から、パネルの期間の前後 62 日まで読んで数える（パネルの条件・検索・設備の絞りには依らない）";

/// 組む所のカラムの札（作業実績だけ）。数は読まずに出す（表は使うときに作る）。equips … 設備の数（前の設備の種類の上限）
pub fn fields(equips: usize) -> Vec<Value> {
    COLUMNS
        .iter()
        .zip(HINTS)
        .map(|(c, h)| {
            let (kinds, many) = if *c == PREV { (equips, false) } else { (crate::pivot::KINDS_MAX, true) };
            json!({"column": c, "kinds": kinds, "many": many, "numeric": *c != PREV, "date": false, "flow": true,
                   "hint": format!("{h}。{HINT_FROM}")})
        })
        .collect()
}
