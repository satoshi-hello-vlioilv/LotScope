//! 合わせた表（visual board）。今の画面の dashboard-panels.js の board・groupModel・boardOrder・shrink と同じ決まり。
//!
//! 行の段（既定は設備）を共通にして、列のまとまり（それぞれほかのパネルと同じ組み方で数えた答え）を横に並べる。
//! 場面の「設備ごとの仕掛と前日の実績」は、仕掛ロット数（棒）＋前日の直ごとの実績本数（濃淡・計・0 本の印）。

use super::{dash, fmt, panel::cell};
use serde_json::Value;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn first_num(v: Option<&[Value]>) -> Option<f64> {
    v.and_then(|v| v.first()).and_then(Value::as_f64)
}

/// 1 つのセル。
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    /// 列の段の無い棒のまとまり: 棒の長さ（0〜1）と数（0 なら「–」）
    Bar { frac: f32, text: String },
    /// 濃淡: 数と地の濃さ（0.1 + 0.35 × n / 最大。小数 2 桁）
    Heat { text: String, alpha: f32 },
    /// 直はあるが 0
    Zero,
    /// その設備の勤務体系に無い直（「–」）
    Na,
    /// 列の段の無い数（濃淡・棒のどちらでもない見せ方）
    Plain { text: String },
    /// 計の欄（0 本の印があれば「0 本」）
    Sum { text: String, flag: Option<String> },
}

/// 1 つのまとまりの、ある行の中身。
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Cells(Vec<Cell>),
    /// まとまりの答えのエラー（最初の行だけ字）
    Error(String),
    /// 読めなかった設備（絵と理由を 1 行で）
    Failed(String),
    /// その設備がデータの設備に無い（「実績の設備にありません」）
    NotIn(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub parts: Vec<Part>,
}

/// まとまりの見出し（題・計・列の札・まとまりの色）。
#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    pub title: String,
    /// 「計 1,200 ロット」
    pub total: String,
    /// 列の札（最後に「計」を足すかは sum）
    pub cols: Vec<String>,
    pub sum: bool,
    /// 列の段の無い棒のまとまり（見出しは 2 段ぶん・欄は伸びる）
    pub bar: bool,
    pub color: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Board {
    /// 行の段の名前（「設備」）
    pub row_name: String,
    pub heads: Vec<Head>,
    pub rows: Vec<Row>,
    /// 表の上の段: 0 本の印（「前日 0 本」と設備の並び）
    pub flags: Vec<(String, String)>,
    /// 表の上の段の右: まとまりごとの元・設備なし・条件
    pub meta: String,
}

struct Model {
    cols: Vec<(Vec<String>, String)>,
    rows: Vec<(String, String, Vec<Option<f64>>, Option<f64>)>, // (札, 鍵, 列ごとの値, 計)
    total: Option<f64>,
    failed: Vec<(String, String)>,
    parts: Option<Vec<String>>,
    none: f64,
    err: Option<String>,
    shifts_of: Vec<(String, Vec<String>)>,
}

impl Model {
    fn row(&self, label: &str) -> Option<&(String, String, Vec<Option<f64>>, Option<f64>)> {
        self.rows.iter().find(|r| r.0 == label)
    }
    fn failed(&self, k: &str) -> Option<&str> {
        self.failed.iter().find(|f| f.0 == k).map(|f| f.1.as_str())
    }
}

fn label(a: &Value, i: usize, k: &str) -> String {
    a["labels"][i][k].as_str().map(str::to_string).unwrap_or_else(|| k.to_string())
}

/// 1 つのまとまりの答え → 列・行・計・読めない設備（groupModel）。
fn model(a: Option<&Value>, row_dim: &str) -> Model {
    let mut out = Model { cols: Vec::new(), rows: Vec::new(), total: None, failed: Vec::new(), parts: None, none: 0., err: None, shifts_of: Vec::new() };
    let Some(a) = a else { return out };
    if let Some(e) = a["error"].as_str() {
        out.err = Some(e.to_string());
        return out;
    }
    let col_dims = arr(&a["dims"]["cols"]);
    let nc = col_dims.len();
    let orders = arr(&a["orders"]);
    if nc > 0 {
        let mut paths: Vec<Vec<String>> = Vec::new();
        for x in arr(&a["cells"]) {
            if arr(&x["r"]).len() == 1 && arr(&x["c"]).len() == nc {
                let p: Vec<String> = arr(&x["c"]).iter().filter_map(Value::as_str).map(str::to_string).collect();
                if !paths.contains(&p) {
                    paths.push(p);
                }
            }
        }
        let rank = |p: &Vec<String>| -> Vec<usize> {
            p.iter().enumerate().map(|(i, k)| arr(&orders[1 + i]).iter().position(|o| o.as_str() == Some(k)).unwrap_or(usize::MAX)).collect()
        };
        paths.sort_by_key(rank);
        out.cols = paths.into_iter().map(|p| {
            let l = p.iter().enumerate().map(|(i, k)| label(a, 1 + i, k)).collect::<Vec<_>>().join("・");
            (p, l)
        }).collect();
        // 直の段: 勤務体系の直は、数が無くても列に並べる（勤務体系の順。直の外・時刻なしは後ろ）
        let shifts: Vec<&str> = arr(&a["shifts"]).iter().filter_map(Value::as_str).collect();
        if nc == 1 && s(&col_dims[0], "column") == "@shift" && !shifts.is_empty() {
            for n in &shifts {
                if !out.cols.iter().any(|c| c.1 == *n) {
                    out.cols.push((vec![format!("\u{0}{n}")], n.to_string()));
                }
            }
            let at: Vec<(String, usize)> = out
                .cols
                .iter()
                .enumerate()
                .map(|(i, c)| (c.1.clone(), shifts.iter().position(|x| *x == c.1).unwrap_or(1_000_000 + i)))
                .collect();
            out.cols.sort_by_key(|c| at.iter().find(|x| x.0 == c.1).map(|x| x.1).unwrap_or(usize::MAX));
            out.shifts_of = arr(&a["parts"])
                .iter()
                .map(|x| (s(x, "name").to_string(), arr(&x["shifts"]).iter().filter_map(Value::as_str).map(str::to_string).collect()))
                .collect();
        }
    }
    for k in arr(&orders.first().cloned().unwrap_or(Value::Null)).iter().filter_map(Value::as_str) {
        if row_dim == "@equip" && k.is_empty() {
            out.none = first_num(cell(a, &[k], &[])).unwrap_or(0.);
            continue;
        }
        let v = out.cols.iter().map(|(p, _)| first_num(cell(a, &[k], &p.iter().map(String::as_str).collect::<Vec<_>>()))).collect();
        out.rows.push((label(a, 0, k), k.to_string(), v, first_num(cell(a, &[k], &[]))));
    }
    out.total = first_num(cell(a, &[], &[]));
    for f in arr(&a["failed"]).iter().chain(arr(&a["skipped"])) {
        let why = if s(f, "kind") == "copying" { "写しています…".to_string() } else { s(f, "error").to_string() };
        out.failed.push((s(f, "name").to_string(), why));
    }
    if a["parts"].is_array() {
        out.parts = Some(arr(&a["parts"]).iter().map(|x| s(x, "name").to_string()).collect());
    }
    out
}

/// 単位（ロット数は実績なら「本」・ほかは「ロット」・件数は「件」）。
fn unit_of(g: &Value) -> &'static str {
    match s(&g["measure"], "agg") {
        "lots" if s(g, "source") == "work" => "本",
        "lots" => "ロット",
        "count" => "件",
        _ => "",
    }
}

/// まとまりの題（groupTitle）: 題が無ければ組み方から「前日 10/2 の実績本数（現場歴）」。
fn group_title(g: &Value, a: Option<&Value>) -> String {
    if !s(g, "title").is_empty() {
        return s(g, "title").into();
    }
    let word = match s(&g["measure"], "agg") {
        "lots" if s(g, "source") == "work" => "実績本数".to_string(),
        "lots" => "ロット数".to_string(),
        _ => s(&g["measure"], "name").to_string(),
    };
    let pr = a.map(|a| &a["period"]).filter(|p| p.is_object());
    if let Some(pr) = pr {
        if let Some(r) = arr(&pr["ranges"]).first() {
            let per = dash::period_text(&Value::Null, &serde_json::json!({"period": {"kind": pr["kind"], "n": pr["n"], "name": pr["name"], "ranges": [r], "column": ""}}));
            // period_text の頭（名前と日の幅）だけ使い、暦の札はまとまりの basis で付け直す
            let head = per.trim_end_matches("（）").to_string();
            let basis = if s(pr, "column") == "@workday" {
                if s(g, "basis") == "cal" { "（太陽暦）" } else { "（現場歴）" }
            } else {
                ""
            };
            return format!("{head} の{word}{basis}");
        }
    }
    let src = a.map(|a| s(a, "sourceName")).unwrap_or("");
    format!("{src}{}{word}", if src.is_empty() { "" } else { "の" })
}

/// 並べ方（boardOrder）: 値の大きい順（どのまとまりの計で）・名前の順・設備の並び・手で並べる。隠す行は除く。
fn order(p: &Value, keys: Vec<String>, models: &[Model], equip_order: &[Value]) -> Vec<String> {
    let o = &p["order"];
    let hide: Vec<&str> = arr(&o["hide"]).iter().filter_map(Value::as_str).collect();
    let mut shown: Vec<String> = keys.into_iter().filter(|k| !hide.contains(&k.as_str())).collect();
    // 名前の比べ方（ICU の ja の照合の代わりに字の順。同じ値・同じ名前の並びにだけ効く）
    let name = |a: &String, b: &String| a.cmp(b);
    match s(o, "by") {
        "name" => shown.sort_by(name),
        by @ ("equip" | "manual") => {
            let list: Vec<&str> = if by == "manual" { arr(&o["list"]) } else { equip_order }.iter().filter_map(Value::as_str).collect();
            let at = |k: &str| list.iter().position(|x| *x == k).unwrap_or(usize::MAX);
            shown.sort_by(|a, b| at(a).cmp(&at(b)).then_with(|| name(a, b)));
        }
        _ => {
            let gi = (o["group"].as_u64().unwrap_or(0) as usize).min(models.len().saturating_sub(1));
            let val = |k: &str| models.get(gi).and_then(|m| m.row(k)).and_then(|r| r.3).unwrap_or(0.);
            let asc = s(o, "dir") == "asc";
            shown.sort_by(|a, b| {
                let c = if asc { val(a).total_cmp(&val(b)) } else { val(b).total_cmp(&val(a)) };
                c.then_with(|| name(a, b))
            });
        }
    }
    shown
}

pub fn board(p: &Value, d: &Value) -> Board {
    let gs = arr(&p["groups"]);
    let row_dim = match s(&p["rows"], "column") {
        "" => "@equip",
        c => c,
    };
    let answers = arr(&d["groups"]);
    let models: Vec<Model> = gs.iter().enumerate().map(|(i, _)| model(answers.get(i), row_dim)).collect();
    let mut keys: Vec<String> = Vec::new();
    for m in &models {
        let failed = m.failed.iter().map(|f| f.0.clone()).filter(|_| row_dim == "@equip");
        for k in m.rows.iter().map(|r| r.0.clone()).chain(failed) {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    let order = order(p, keys, &models, arr(&d["equipOrder"]));
    let total_of = |m: &Model, k: &str| m.row(k).and_then(|r| r.3).unwrap_or(0.);
    let zero_of = |gi: usize, k: &str| total_of(&models[gi], k) == 0. && models.iter().enumerate().any(|(j, m)| j != gi && total_of(m, k) > 0.);
    let flagged: Vec<Vec<String>> = gs
        .iter()
        .enumerate()
        .map(|(gi, g)| {
            let m = &models[gi];
            if g["zero"].as_bool() != Some(true) || m.err.is_some() {
                return Vec::new();
            }
            order
                .iter()
                .filter(|k| zero_of(gi, k) && m.failed(k).is_none() && !m.parts.as_ref().is_some_and(|ps| !ps.iter().any(|x| x == *k)))
                .cloned()
                .collect()
        })
        .collect();
    let heads = gs
        .iter()
        .enumerate()
        .map(|(gi, g)| {
            let m = &models[gi];
            let u = unit_of(g);
            Head {
                title: group_title(g, answers.get(gi)),
                total: format!("計 {}{}", m.total.map(fmt::num).unwrap_or_else(|| "–".into()), if u.is_empty() { String::new() } else { format!(" {u}") }),
                cols: m.cols.iter().map(|c| c.1.clone()).collect(),
                sum: !m.cols.is_empty() && g["total"].as_bool() == Some(true),
                bar: m.cols.is_empty() && matches!(s(g, "look"), "bar" | "stack"),
                color: if s(g, "color").is_empty() { dash::source_color(s(g, "source")) } else { parse_hex(s(g, "color")).unwrap_or(0) },
            }
        })
        .collect();
    let rows = order
        .iter()
        .enumerate()
        .map(|(ri, k)| Row {
            name: k.clone(),
            parts: gs.iter().enumerate().map(|(gi, g)| part(g, gi, k, ri == 0, &models[gi], answers.get(gi), row_dim, &flagged[gi])).collect(),
        })
        .collect();
    let flags = gs
        .iter()
        .enumerate()
        .filter(|(gi, _)| !flagged[*gi].is_empty())
        .map(|(gi, g)| {
            let t = group_title(g, answers.get(gi));
            let head = t.split(' ').next().unwrap_or("").to_string();
            (format!("{head} 0 {}", unit_of(g)), flagged[gi].join("・"))
        })
        .collect();
    let meta = models
        .iter()
        .enumerate()
        .map(|(gi, m)| {
            let a = answers.get(gi).unwrap_or(&Value::Null);
            let at = a["mirrors"][0]["at"].as_f64().filter(|t| *t > 0.).map(|t| format!(" 元 {}", fmt::ago(t))).unwrap_or_default();
            let none = if m.none != 0. { format!("・{} {}", if row_dim == "@equip" { "設備なし" } else { "空欄" }, fmt::num(m.none)) } else { String::new() };
            let nf = arr(&gs[gi]["filters"]).len();
            format!("{}{at}{none}{}", s(a, "sourceName"), if nf > 0 { format!("・条件 {nf}") } else { String::new() })
        })
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("　");
    Board { row_name: if row_dim == "@equip" { "設備".into() } else { row_dim.to_string() }, heads, rows, flags, meta }
}

fn parse_hex(t: &str) -> Option<u32> {
    u32::from_str_radix(t.strip_prefix('#')?, 16).ok()
}

#[allow(clippy::too_many_arguments)]
fn part(g: &Value, _gi: usize, k: &str, first: bool, m: &Model, a: Option<&Value>, row_dim: &str, flags: &[String]) -> Part {
    if let Some(e) = &m.err {
        return Part::Error(if first { e.clone() } else { String::new() });
    }
    if let Some(why) = m.failed(k) {
        return Part::Failed(why.to_string());
    }
    let r = m.row(k);
    if r.is_none() && m.parts.as_ref().is_some_and(|ps| !ps.iter().any(|x| x == k)) {
        let src = a.map(|a| s(a, "sourceName")).unwrap_or("");
        return Part::NotIn(format!("{src}の{}にありません", if row_dim == "@equip" { "設備" } else { "行" }));
    }
    let max_of = |vals: &mut dyn Iterator<Item = f64>| vals.fold(1f64, f64::max);
    if m.cols.is_empty() {
        let v = r.and_then(|r| r.3).unwrap_or(0.);
        let mx = max_of(&mut m.rows.iter().filter_map(|r| r.3));
        let text = if v != 0. { fmt::num(v) } else { "–".into() };
        return Part::Cells(vec![if matches!(s(g, "look"), "bar" | "stack") {
            Cell::Bar { frac: (v / mx) as f32, text }
        } else if s(g, "look") == "heat" && v != 0. {
            Cell::Heat { text: fmt::num(v), alpha: heat_alpha(v, mx) }
        } else {
            Cell::Plain { text: fmt::num(v) }
        }]);
    }
    let mx = max_of(&mut m.rows.iter().flat_map(|r| r.2.iter().flatten().copied()));
    let own = m.shifts_of.iter().find(|x| x.0 == k).map(|x| &x.1);
    let shifts: Vec<&str> = a.map(|a| arr(&a["shifts"]).iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let mut cells: Vec<Cell> = m
        .cols
        .iter()
        .enumerate()
        .map(|(ci, c)| {
            if own.is_some_and(|o| !o.is_empty() && !o.contains(&c.1)) && shifts.contains(&c.1.as_str()) {
                return Cell::Na;
            }
            let n = r.and_then(|r| r.2[ci]).unwrap_or(0.);
            if n == 0. {
                Cell::Zero
            } else if s(g, "look") == "heat" {
                Cell::Heat { text: fmt::num(n), alpha: heat_alpha(n, mx) }
            } else {
                Cell::Plain { text: fmt::num(n) }
            }
        })
        .collect();
    if g["total"].as_bool() == Some(true) {
        let t = r.and_then(|r| r.3).unwrap_or(0.);
        let flag = flags.iter().any(|f| f == k).then(|| format!("0 {}", unit_of(g)));
        cells.push(Cell::Sum { text: fmt::num(t), flag });
    }
    Part::Cells(cells)
}

/// 濃淡の地の濃さ（toFixed(2) と同じ字の値）。
fn heat_alpha(n: f64, mx: f64) -> f32 {
    let a = 0.1 + 0.35 * n / mx;
    (a * 100.).round() as f32 / 100.
}

/// 表の詰め方: 列に分ける数 k・字の大きさ・行の上下の余白・横の余白・描く行の数。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub k: usize,
    pub fs: f32,
    pub pv: f32,
    pub ph: f32,
    /// 列に分けた 1 本あたりの行の数（描く行の数）
    pub per: usize,
    /// 隠した行の数（11px でも入らないとき。下の知らせ「ほか n 設備」）
    pub hidden: usize,
}

/// 表の高さ（字の大きさ・余白から。行の高さ＝字の行 1.4 + 上下の余白 + 線 1。濃淡の札のある行は札の上下 1px ずつ高い。見出しは 0.92em で、1 段目は題と計の 2 行）。
pub fn table_h(fs: f32, pv: f32, rows: usize, tall: bool, two_rows_head: bool) -> f32 {
    let line = fs * 1.4;
    let head_line = fs * 0.92 * 1.4;
    let head1 = head_line * 2. + 2. * pv + 1.;
    let head2 = if two_rows_head { head_line + 2. * pv + 1. } else { 0. };
    let row = line + 2. * pv + 1. + if tall { 2. } else { 0. };
    head1 + head2 + rows as f32 * row
}

/// 詰め方を決める（shrink と列に分ける・行を隠す）。w・avail は表に使える幅と高さ、tall は濃淡の札のある表、two は見出しが 2 段。
pub fn fit(w: f32, avail: f32, n: usize, tall: bool, two: bool) -> Fit {
    const SIZES: [f32; 6] = [15., 14., 13., 12., 11.5, 11.];
    for k in 1..=3usize {
        if k > 1 && w / k as f32 >= 470. || k == 1 {
            let per = n.div_ceil(k);
            for fs in SIZES {
                let pv0 = if fs >= 14. {
                    5.
                } else if fs >= 13. {
                    4.
                } else if fs >= 12. {
                    3.
                } else {
                    2.
                };
                let ph = if fs >= 13. { 8. } else { 6. };
                let h = table_h(fs, pv0, per, tall, two);
                if h > avail + 1. {
                    continue;
                }
                let trs = per + if two { 2 } else { 1 };
                let spare = avail - h;
                let mut pv = pv0;
                if spare > trs as f32 * 2. {
                    let more = pv0 + (spare / trs as f32 / 2.).floor().min(14.);
                    if table_h(fs, more, per, tall, two) <= avail + 1. {
                        pv = more;
                    }
                }
                return Fit { k, fs, pv, ph, per, hidden: 0 };
            }
        } else {
            break;
        }
    }
    // 11px でも入らない: 1 本の表で、入る行だけ描く
    let row = 11. * 1.4 + 2. * 2. + 1. + if tall { 2. } else { 0. };
    let fits = (((avail - table_h(11., 2., 0, tall, two)) / row).floor().max(0.)) as usize;
    let per = fits.min(n);
    Fit { k: 1, fs: 11., pv: 2., ph: 6., per, hidden: n - per }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 場面の板の答え（q-board）を縮めた形: 仕掛（棒）＋前日の直ごとの実績（濃淡・計・0 本の印）。
    fn scene() -> (Value, Value) {
        let p = json!({"groups": [
            {"source": "src:wip", "look": "bar", "measure": {"agg": "lots"}, "title": "仕掛ロット数", "total": true, "zero": false},
            {"source": "work", "cols": [{"column": "@shift"}], "look": "heat", "measure": {"agg": "lots"}, "title": "", "total": true, "zero": true, "basis": "work"}],
            "order": {"by": "value", "dir": "desc", "group": 0}, "rows": {"column": "@equip"}});
        let g0 = json!({"dims": {"cols": [], "rows": [{"column": "@equip"}]}, "sourceName": "仕掛",
            "cells": [{"r": [], "c": [], "v": [60]}, {"r": ["L-1"], "c": [], "v": [30]}, {"r": ["CR2"], "c": [], "v": [20]}, {"r": ["CAL"], "c": [], "v": [6]}, {"r": [""], "c": [], "v": [4]}],
            "labels": [{"": "設備なし"}], "orders": [["CAL", "CR2", "L-1", ""]], "mirrors": [{"at": 0}]});
        let g1 = json!({"dims": {"cols": [{"column": "@shift"}], "rows": [{"column": "@equip"}]}, "sourceName": "実績",
            "cells": [{"r": [], "c": [], "v": [5]}, {"r": ["L-1"], "c": [], "v": [4]}, {"r": ["L-1"], "c": ["1直"], "v": [3]}, {"r": ["L-1"], "c": ["-1"], "v": [1]},
                {"r": ["CR2"], "c": [], "v": [1]}, {"r": ["CR2"], "c": ["4直"], "v": [1]}],
            "labels": [{}, {"-1": "直の外"}], "orders": [["CR2", "L-1"], ["1直", "4直", "-1"]], "shifts": ["1直", "2直", "3直", "4直", "5直"],
            "parts": [{"name": "L-1", "shifts": ["1直", "2直", "3直"]}, {"name": "CR2", "shifts": ["4直", "5直"]}, {"name": "CAL", "shifts": ["1直", "2直", "3直"]}],
            "failed": [{"name": "SL3", "kind": "missing", "error": "見つかりません"}],
            "period": {"kind": "yesterday", "name": "前日", "column": "@workday", "ranges": [{"from": "2026-10-02", "to": "2026-10-02"}]}});
        (p, json!({"groups": [g0, g1], "equipOrder": []}))
    }

    #[test]
    fn scene_board_matches_the_web() {
        let (p, d) = scene();
        let b = board(&p, &d);
        assert_eq!(b.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["L-1", "CR2", "CAL", "SL3"], "仕掛の計の大きい順・読めない設備は後ろ（0）");
        assert_eq!(b.heads[0].total, "計 60 ロット");
        assert_eq!(b.heads[1].title, "前日 10/2 の実績本数（現場歴）");
        assert_eq!(b.heads[1].cols, ["1直", "2直", "3直", "4直", "5直", "直の外"]);
        assert!(b.heads[0].bar && !b.heads[1].bar && b.heads[1].sum);
        // L-1: 棒 30/30・濃淡 1直 3（mx 3 → 0.45）・勤務体系に無い 4直 5直は「–」・直の外 1・計 4
        let Part::Cells(c) = &b.rows[0].parts[1] else { panic!() };
        assert_eq!(c[0], Cell::Heat { text: "3".into(), alpha: 0.45 });
        assert_eq!((&c[1], &c[3], &c[4]), (&Cell::Zero, &Cell::Na, &Cell::Na));
        assert_eq!(c[5], Cell::Heat { text: "1".into(), alpha: 0.22 });
        assert_eq!(c[6], Cell::Sum { text: "4".into(), flag: None });
        assert_eq!(b.rows[0].parts[0], Part::Cells(vec![Cell::Bar { frac: 1., text: "30".into() }]));
        // CAL: 仕掛はあるが前日 0 本（印）・SL3: 読めない
        let Part::Cells(c) = &b.rows[2].parts[1] else { panic!() };
        assert_eq!(c.last(), Some(&Cell::Sum { text: "0".into(), flag: Some("0 本".into()) }));
        assert_eq!(b.rows[3].parts[1], Part::Failed("見つかりません".into()));
        assert_eq!(b.rows[3].parts[0], Part::Cells(vec![Cell::Bar { frac: 0., text: "–".into() }]));
        assert_eq!(b.flags, [("前日 0 本".to_string(), "CAL".to_string())]);
        assert_eq!(b.meta, "仕掛・設備なし 4　実績");
    }

    #[test]
    fn not_in_source_and_order_by_name() {
        let (mut p, mut d) = scene();
        d["groups"][0]["cells"].as_array_mut().unwrap().push(json!({"r": ["XYZ"], "c": [], "v": [2]}));
        d["groups"][0]["orders"][0].as_array_mut().unwrap().push(json!("XYZ"));
        p["order"] = json!({"by": "name"});
        let b = board(&p, &d);
        assert_eq!(b.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["CAL", "CR2", "L-1", "SL3", "XYZ"]);
        assert_eq!(b.rows[4].parts[1], Part::NotIn("実績の設備にありません".into()));
    }

    /// 詰め方: 1728 の板（幅 964・使える高さ 807・13 行）は 15px で入り、空きを行の余白に配る（今の画面で測った 14px の余白）。
    #[test]
    fn fit_matches_the_web() {
        let f = fit(964., 807., 13, true, true);
        assert_eq!((f.k, f.fs, f.pv, f.ph, f.hidden), (1, 15., 14., 8., 0));
        let f = fit(964., 300., 13, true, true);
        assert!(f.fs < 15. && f.hidden == 0, "{f:?}");
        let f = fit(600., 120., 13, true, true);
        assert!(f.hidden > 0 && f.per + f.hidden == 13, "{f:?}");
        assert!((table_h(15., 14., 0, true, true) - (67.64 + 48.32)).abs() < 0.01);
    }
}
