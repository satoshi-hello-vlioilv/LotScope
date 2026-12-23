//! 合わせた表（visual board）。今の画面の dashboard-panels.js の board・groupModel・boardOrder・shrink と同じ決まり。
//!
//! 行の段（既定は設備）を共通にして、列のまとまり（それぞれほかのパネルと同じ組み方で数えた答え）を横に並べる。
//! 場面の「設備ごとの仕掛と前日の実績」は、仕掛ロット数（棒）＋前日の直ごとの実績本数（濃淡・計・0 本の印）。

use super::ptable::{grown, pads};
use super::{dash, drill, fmt, panel::cell};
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
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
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
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub enum Part {
    Cells(Vec<Cell>),
    /// まとまりの答えのエラー（最初の行だけ字）
    Error(String),
    /// 読めなかった設備（絵と理由を 1 行で）
    Failed(String),
    /// その設備がデータの設備に無い（「実績の設備にありません」）
    NotIn(String),
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Row {
    pub name: String,
    pub parts: Vec<Part>,
    /// まとまりごと・セルごとの明細の印（今の画面の data-dr {g, r: [行の鍵], c: 列の鍵, m: 0}。数の無いセルは None）
    pub dr: Vec<Vec<Option<String>>>,
}

impl Row {
    /// 濃淡の札のある行（札の上下 1px ずつ行が高い。表の高さの見積もり `table_h`）。
    pub fn tall(&self) -> bool {
        self.parts.iter().any(|p| matches!(p, Part::Cells(c) if c.iter().any(|c| matches!(c, Cell::Heat { .. }))))
    }
}

/// まとまりの見出し（題・計・列の札・まとまりの色）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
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
    /// 計の明細の印（{g, r: [], c: [], m: 0}。計が無い・0 なら None）
    pub dr: Option<String>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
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

impl Cell {
    /// セルの字（表の値をコピーするとき。今の画面の innerText）。
    pub fn text(&self) -> String {
        match self {
            Cell::Bar { text, .. } | Cell::Heat { text, .. } | Cell::Plain { text } => text.clone(),
            Cell::Zero => "0".into(),
            Cell::Na => "–".into(),
            Cell::Sum { text, flag } => flag.as_ref().map_or(text.clone(), |f| format!("{text} {f}")),
        }
    }
}

/// 表の値をタブ区切りに（今の画面の tableTsv: 見出しの 2 段〈行の段の名前・まとまりの題と計 → 列の札〉と、行ごとの名前とセルの字。行の区切りは CRLF）。
pub fn tsv(b: &Board) -> String {
    let mut lines = Vec::new();
    let mut h1 = vec![b.row_name.clone()];
    // 列をまたぐ題は始めの列だけに書き、残りは空ける（前は 2 段目の札と下の数が左へずれた）
    let span = |h: &Head| if h.cols.is_empty() { 1 } else { h.cols.len() + usize::from(h.sum) };
    for h in &b.heads {
        h1.push(format!("{} {}", h.title, h.total).trim().to_string());
        h1.extend(std::iter::repeat_n(String::new(), span(h) - 1));
    }
    lines.push(h1.join("\t"));
    if b.heads.iter().any(|h| !h.cols.is_empty()) {
        let mut h2 = vec![String::new()];
        for h in &b.heads {
            h2.extend(h.cols.iter().cloned());
            if h.sum || h.cols.is_empty() {
                h2.push(if h.cols.is_empty() { String::new() } else { "計".into() });
            }
        }
        lines.push(h2.join("\t"));
    }
    for r in &b.rows {
        let mut c = vec![r.name.clone()];
        for (p, h) in r.parts.iter().zip(&b.heads) {
            match p {
                Part::Cells(cells) => c.extend(cells.iter().map(|x| match x {
                    // 0 本の印は数にくっつけない（貼った先で数でなくなる）
                    Cell::Sum { text, .. } => text.clone(),
                    x => x.text(),
                })),
                Part::Error(t) | Part::Failed(t) | Part::NotIn(t) => {
                    c.push(t.clone());
                    c.extend(std::iter::repeat_n(String::new(), span(h) - 1));
                }
            }
        }
        lines.push(c.join("\t"));
    }
    lines.join("\r\n")
}

/// まとまりの 1 行（札・鍵・列ごとの値・計）。
type MRow = (String, String, Vec<Option<f64>>, Option<f64>);

struct Model {
    cols: Vec<(Vec<String>, String)>,
    rows: Vec<MRow>,
    total: Option<f64>,
    failed: Vec<(String, String)>,
    parts: Option<Vec<String>>,
    none: f64,
    err: Option<String>,
    shifts_of: Vec<(String, Vec<String>)>,
}

impl Model {
    fn row(&self, label: &str) -> Option<&MRow> {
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
    let mut out = Model {
        cols: Vec::new(),
        rows: Vec::new(),
        total: None,
        failed: Vec::new(),
        parts: None,
        none: 0.,
        err: None,
        shifts_of: Vec::new(),
    };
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
            p.iter()
                .enumerate()
                .map(|(i, k)| arr(&orders[1 + i]).iter().position(|o| o.as_str() == Some(k)).unwrap_or(usize::MAX))
                .collect()
        };
        paths.sort_by_key(rank);
        out.cols = paths
            .into_iter()
            .map(|p| {
                let l = p.iter().enumerate().map(|(i, k)| label(a, 1 + i, k)).collect::<Vec<_>>().join("・");
                (p, l)
            })
            .collect();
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
            let per = dash::period_text(
                &Value::Null,
                &serde_json::json!({"period": {"kind": pr["kind"], "n": pr["n"], "name": pr["name"], "ranges": [r], "column": ""}}),
            );
            // period_text の頭（名前と日の幅）だけ使い、暦の札はまとまりの basis で付け直す
            let head = per.trim_end_matches("（）").to_string();
            let basis = if s(pr, "column") == "@workday" {
                if s(g, "basis") == "cal" {
                    "（太陽暦）"
                } else {
                    "（現場歴）"
                }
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
    let zero_of =
        |gi: usize, k: &str| total_of(&models[gi], k) == 0. && models.iter().enumerate().any(|(j, m)| j != gi && total_of(m, k) > 0.);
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
                total: format!(
                    "計 {}{}",
                    m.total.map(fmt::num).unwrap_or_else(|| "–".into()),
                    if u.is_empty() { String::new() } else { format!(" {u}") }
                ),
                cols: m.cols.iter().map(|c| c.1.clone()).collect(),
                sum: !m.cols.is_empty() && g["total"].as_bool() == Some(true),
                bar: m.cols.is_empty() && matches!(s(g, "look"), "bar" | "stack"),
                color: if s(g, "color").is_empty() { dash::source_color(s(g, "source")) } else { parse_hex(s(g, "color")).unwrap_or(0) },
                dr: m.total.filter(|t| *t != 0.).map(|_| drill::key(Some(gi), &[], &[], 0)),
            }
        })
        .collect();
    let rows = order
        .iter()
        .enumerate()
        .map(|(ri, k)| {
            let (parts, dr) = gs
                .iter()
                .enumerate()
                .map(|(gi, g)| {
                    let p = part(g, gi, k, ri == 0, &models[gi], answers.get(gi), row_dim, &flagged[gi]);
                    let keys = keys_of(&p, gi, k, &models[gi]);
                    (p, keys)
                })
                .unzip();
            Row { name: k.clone(), parts, dr }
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
            let none = if m.none != 0. {
                format!("・{} {}", if row_dim == "@equip" { "設備なし" } else { "空欄" }, fmt::num(m.none))
            } else {
                String::new()
            };
            let nf = arr(&gs[gi]["filters"]).len();
            format!("{}{at}{none}{}", s(a, "sourceName"), if nf > 0 { format!("・条件 {nf}") } else { String::new() })
        })
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("　");
    Board { row_name: if row_dim == "@equip" { "設備".into() } else { row_dim.to_string() }, heads, rows, flags, meta }
}

/// セルごとの明細の印（今の画面の bd: 数のあるセルだけ。直の段の数の無い直〈鍵が \u{0} で始まる〉と勤務体系に無い直は付けない）。
fn keys_of(p: &Part, gi: usize, label: &str, m: &Model) -> Vec<Option<String>> {
    let Part::Cells(cells) = p else { return vec![None] };
    let Some(r) = m.row(label) else { return vec![None; cells.len()] };
    let rk = [Value::String(r.1.clone())];
    let has = |c: &Cell| match c {
        Cell::Zero | Cell::Na => false,
        Cell::Bar { text, .. } => text != "–",
        Cell::Heat { .. } => true,
        Cell::Plain { text } | Cell::Sum { text, .. } => text != "0",
    };
    cells
        .iter()
        .enumerate()
        .map(|(ci, c)| {
            if !has(c) {
                return None;
            }
            match (m.cols.get(ci), c) {
                (Some((path, _)), Cell::Heat { .. } | Cell::Plain { .. }) if !path.first().is_some_and(|x| x.starts_with('\u{0}')) => {
                    Some(drill::key(Some(gi), &rk, &drill::strs(path), 0))
                }
                (Some(_), Cell::Heat { .. } | Cell::Plain { .. }) => None,
                _ => Some(drill::key(Some(gi), &rk, &[], 0)),
            }
        })
        .collect()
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
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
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

/// 表の高さ（字の大きさ・余白から。行の高さ＝字の行 1.4 + 上下の余白 + 線 1。濃淡の札のある行は札の上下 1px ずつ高い〈`tall` の行ごと。
/// 今の画面の行は中身で高さが決まり、札の無い行〈実績がまだ 0 の日〉は低い〉。見出しは 0.92em で、1 段目は題と計の 2 行）。
pub fn table_h(fs: f32, pv: f32, tall: &[bool], two_rows_head: bool) -> f32 {
    let line = fs * 1.4;
    let head_line = fs * 0.92 * 1.4;
    let head1 = head_line * 2. + 2. * pv + 1.;
    let head2 = if two_rows_head { head_line + 2. * pv + 1. } else { 0. };
    let row = line + 2. * pv + 1.;
    head1 + head2 + tall.iter().map(|&t| row + if t { 2. } else { 0. }).sum::<f32>()
}

/// 列に分けた表のうち、いちばん高い 1 本の高さ（per 行ずつ前から分ける。今の画面の .dp-tbl を並べた scrollHeight）。
fn split_h(fs: f32, pv: f32, tall: &[bool], per: usize, two: bool) -> f32 {
    tall.chunks(per.max(1)).map(|c| table_h(fs, pv, c, two)).fold(table_h(fs, pv, &[], two), f32::max)
}

/// 詰め方を決める（shrink と列に分ける・行を隠す）。w・avail は表に使える幅と高さ、tall は行ごとの濃淡の札の有無（行の数もこれ）、two は見出しが 2 段。
pub fn fit(w: f32, avail: f32, sizes: &[f32], tall: &[bool], two: bool) -> Fit {
    let n = tall.len();
    for k in 1..=3usize {
        if k > 1 && w / k as f32 >= 470. || k == 1 {
            let per = n.div_ceil(k);
            for &fs in sizes {
                let (pv0, ph) = pads(fs);
                let h = split_h(fs, pv0, tall, per, two);
                if h > avail + 1. {
                    continue;
                }
                let trs = per + if two { 2 } else { 1 };
                let pv = grown(pv0, avail - h, trs).filter(|&g| split_h(fs, g, tall, per, two) <= avail + 1.).unwrap_or(pv0);
                return Fit { k, fs, pv, ph, per, hidden: 0 };
            }
        } else {
            break;
        }
    }
    // 11px でも入らない: 1 本の表で、前から入る行だけ描く
    let per = (0..=n).rev().find(|&m| table_h(11., 2., &tall[..m], two) <= avail).unwrap_or(0);
    Fit { k: 1, fs: 11., pv: 2., ph: 6., per, hidden: n - per }
}

/// 表の列の幅（今の画面の fitWidth と表の自動の組み方: 普段 → 狭い形 is-narrow → もっと狭い形 is-narrower）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Widths {
    /// 0 普段・1 狭い形・2 もっと狭い形（それでも入らなければ 2 のまま右が切れる）
    pub stage: u8,
    /// 字の大きさ（もっと狭い形は 11.5）と横の余白
    pub fs: f32,
    pub ph: f32,
    /// 棒の欄の棒と数の間・濃淡の札の最小の幅（em）と横の余白・0 本の印の左の間と横の余白
    pub bar_gap: f32,
    pub heat_em: f32,
    pub heat_pad: f32,
    pub flag_ml: f32,
    pub flag_pad: f32,
    /// 行の名前の列
    pub name: f32,
    /// まとまりごとの列の幅（列の段の無いまとまりは 1 つ。計の欄があれば最後）
    pub groups: Vec<Vec<f32>>,
}

/// 段ごとの決まり（dashboard.css の .db-table と .dp-flow.is-narrow・is-narrower）: 横の余白・名前の列・棒の欄・直の欄・計の欄の最小。
struct Stage {
    ph: f32,
    name: f32,
    bar: f32,
    shift: f32,
    sum: f32,
    bar_gap: f32,
    heat_em: f32,
    heat_pad: f32,
    flag_ml: f32,
    flag_pad: f32,
}

/// 表 1 本の列の幅を決める（w はその表の幅。measure は字の幅〈字・大きさ・太字〉）。
/// 普段の形は幅の決まった列（名前 110・直 68・計 90）を残し、余りを棒の欄へ。狭い形は中身の幅で、余りを列の幅の比で配る。
pub fn widths(b: &Board, rows: &[&Row], f: &Fit, w: f32, measure: super::screen::Measure) -> Widths {
    let stages = [
        Stage {
            ph: f.ph,
            name: 110.,
            bar: 200.,
            shift: 68.,
            sum: 90.,
            bar_gap: 10.,
            heat_em: 2.2,
            heat_pad: 6.,
            flag_ml: 6.,
            flag_pad: 6.,
        },
        Stage { ph: 5., name: 0., bar: 96., shift: 0., sum: 0., bar_gap: 6., heat_em: 1.6, heat_pad: 4., flag_ml: 6., flag_pad: 6. },
        Stage { ph: 3., name: 0., bar: 64., shift: 0., sum: 0., bar_gap: 6., heat_em: 1.6, heat_pad: 4., flag_ml: 3., flag_pad: 4. },
    ];
    let mut last = None;
    for (si, st) in stages.iter().enumerate() {
        let fs = if si == 2 { 11.5 } else { f.fs };
        let hf = fs * 0.92;
        let pad = 2. * st.ph;
        let name = rows.iter().map(|r| measure(&r.name, fs, true)).fold(measure(&b.row_name, hf, true), f32::max) + pad;
        let name = name.max(st.name);
        let mut groups: Vec<Vec<f32>> = Vec::new();
        for (gi, g) in b.heads.iter().enumerate() {
            let title = measure(&g.title, hf, true).max(measure(&g.total, hf, true)) + pad;
            let cells = || {
                rows.iter().filter_map(move |r| match r.parts.get(gi) {
                    Some(Part::Cells(c)) => Some(c),
                    _ => None,
                })
            };
            let cell_w = |c: &Cell| match c {
                Cell::Bar { .. } => st.bar_gap + 3.6 * fs,
                Cell::Heat { text, .. } => (measure(text, fs, false) + 2. * st.heat_pad).max(st.heat_em * fs),
                Cell::Zero => measure("0", fs, false),
                Cell::Na => measure("–", fs, false),
                Cell::Plain { text } => measure(text, fs, false),
                Cell::Sum { text, flag } => {
                    measure(text, fs, true) + flag.as_ref().map_or(0., |fl| st.flag_ml + measure(fl, 11.5, true) + 2. * st.flag_pad)
                }
            };
            let n = if g.cols.is_empty() { 1 } else { g.cols.len() + usize::from(g.sum) };
            let mut ws: Vec<f32> = (0..n)
                .map(|ci| {
                    let content = cells().filter_map(|c| c.get(ci)).map(cell_w).fold(0., f32::max) + pad;
                    if g.cols.is_empty() {
                        let min = if g.bar { st.bar } else { 0. };
                        content.max(title).max(min)
                    } else if ci < g.cols.len() {
                        content.max(measure(&g.cols[ci], hf, true) + pad).max(st.shift)
                    } else {
                        content.max(measure("計", hf, true) + pad).max(st.sum)
                    }
                })
                .collect();
            // 列の段のあるまとまりの題（列をまたぐ 1 つのセル）が入らなければ、足りない分を列に等しく配る
            let short = title - ws.iter().sum::<f32>();
            if !g.cols.is_empty() && short > 0. {
                ws.iter_mut().for_each(|x| *x += short / n as f32);
            }
            groups.push(ws);
        }
        let borders = 2. * b.heads.len().saturating_sub(1) as f32;
        let total = name + borders + groups.iter().flatten().sum::<f32>();
        let mut out = Widths {
            stage: si as u8,
            fs,
            ph: st.ph,
            bar_gap: st.bar_gap,
            heat_em: st.heat_em,
            heat_pad: st.heat_pad,
            flag_ml: st.flag_ml,
            flag_pad: st.flag_pad,
            name,
            groups,
        };
        if total <= w + 1. || si == 2 {
            let extra = w - total;
            if extra > 0. {
                spread(&mut out, b, extra, si == 0);
            }
            return out;
        }
        last = Some(out);
    }
    last.expect("段は 3 つ")
}

/// 描く行を列に分けた表ごとの行（f.per 行ずつ・k 本まで）。
pub fn chunks<'a>(b: &'a Board, f: &Fit) -> Vec<Vec<&'a Row>> {
    let rows: Vec<&Row> = b.rows.iter().take(f.per * f.k).collect();
    rows.chunks(f.per.max(1)).map(<[&Row]>::to_vec).collect()
}

/// 列に分けた表ごとの列の幅（.dp-flow の格子: 表の間 10・2 本目からは左の線 2 と余白 10 が表の幅の内）。
pub fn table_widths(b: &Board, f: &Fit, w: f32, measure: super::screen::Measure) -> Vec<Widths> {
    let k = f.k.max(1) as f32;
    let each = (w - (k - 1.) * 10.) / k;
    chunks(b, f).iter().enumerate().map(|(i, rows)| widths(b, rows, f, if i > 0 { each - 12. } else { each }, measure)).collect()
}

/// 余りの幅を配る: 普段の形は棒の欄（無ければ幅の決まっていない欄）へ、狭い形は全部の列へ幅の比で。
fn spread(out: &mut Widths, b: &Board, extra: f32, fixed: bool) {
    let free: Vec<(usize, usize)> =
        b.heads.iter().enumerate().filter(|(_, g)| g.cols.is_empty() && (g.bar || !fixed)).map(|(gi, _)| (gi, 0)).collect();
    if fixed && !free.is_empty() {
        let each = extra / free.len() as f32;
        free.iter().for_each(|&(gi, ci)| out.groups[gi][ci] += each);
        return;
    }
    let sum = out.name + out.groups.iter().flatten().sum::<f32>();
    if sum <= 0. {
        return;
    }
    let k = 1. + extra / sum;
    out.name *= k;
    out.groups.iter_mut().flatten().for_each(|x| *x *= k);
}

#[cfg(test)]
mod tests {
    use super::super::ptable::sizes;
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
        assert_eq!(
            b.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
            ["L-1", "CR2", "CAL", "SL3"],
            "仕掛の計の大きい順・読めない設備は後ろ（0）"
        );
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
        // 表の値のコピー: 見出しの 2 段（行の段の名前・まとまりの題と計 → 列の札と計）と行（CRLF・タブ区切り）
        let t = tsv(&b);
        let lines: Vec<&str> = t.split("\r\n").collect();
        assert_eq!(lines.len(), 2 + 4);
        assert!(lines[0].starts_with("設備\t仕掛"), "{}", lines[0]);
        assert_eq!(lines[1], "\t\t1直\t2直\t3直\t4直\t5直\t直の外\t計");
        assert_eq!(lines[2], "L-1\t30\t3\t0\t0\t–\t–\t1\t4");
        assert_eq!(lines[5], "SL3\t–\t見つかりません\t\t\t\t\t\t");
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
        let tall = [true; 13];
        let f = fit(964., 807., sizes(&Value::Null), &tall, true);
        assert_eq!((f.k, f.fs, f.pv, f.ph, f.hidden), (1, 15., 14., 8., 0));
        let f = fit(964., 300., sizes(&Value::Null), &tall, true);
        assert!(f.fs < 15. && f.hidden == 0, "{f:?}");
        let f = fit(600., 120., sizes(&Value::Null), &tall, true);
        assert!(f.hidden > 0 && f.per + f.hidden == 13, "{f:?}");
        assert!((table_h(15., 14., &[], true) - (67.64 + 48.32)).abs() < 0.01);
        // 濃淡の札の無い行は 2px 低い（実績がまだ 0 の「今日」: 13 行・使える高さ 435 は 13px で入る〈札の無い 13 行は 421.8、札のある 13 行は 447.8〉。札のある行なら 12px）
        assert_eq!(fit(712., 435., sizes(&Value::Null), &[false; 13], true).fs, 13.);
        assert_eq!(fit(712., 435., sizes(&Value::Null), &tall, true).fs, 12.);
    }

    /// 表の列の幅: 広ければ普段の形（決まった幅・余りは棒の欄）、狭ければ狭い形 → もっと狭い形（今の画面の fitWidth の順）。
    #[test]
    fn widths_narrow_in_the_web_order() {
        let head = |bar: bool, cols: &[&str]| Head {
            title: "前日の実績".into(),
            total: "計 21 本".into(),
            cols: cols.iter().map(|c| c.to_string()).collect(),
            sum: !bar,
            bar,
            color: 0,
            dr: None,
        };
        let row = Row {
            name: "L-1".into(),
            dr: vec![],
            parts: vec![
                Part::Cells(vec![Cell::Bar { frac: 1., text: "231".into() }]),
                Part::Cells(vec![Cell::Heat { text: "3".into(), alpha: 0.4 }, Cell::Zero, Cell::Sum { text: "4".into(), flag: None }]),
            ],
        };
        let b = Board {
            row_name: "設備".into(),
            heads: vec![head(true, &[]), head(false, &["1直", "2直"])],
            rows: vec![row],
            flags: vec![],
            meta: String::new(),
        };
        let rows: Vec<&Row> = b.rows.iter().collect();
        let f = Fit { k: 1, fs: 15., pv: 5., ph: 8., per: 1, hidden: 0 };
        let m = super::super::screen::estimate;
        let sum = |w: &Widths| w.name + w.groups.iter().flatten().sum::<f32>() + 2.;
        // 広い: 普段の形。名前 110・直 68・計 90 のまま、余りは棒の欄
        let wide = widths(&b, &rows, &f, 900., &m);
        assert_eq!((wide.stage, wide.name, wide.groups[1].clone()), (0, 110., vec![68., 68., 90.]));
        assert!((sum(&wide) - 900.).abs() < 0.01, "{wide:?}");
        // 普段の形の最小（110 + 200 + 68×2 + 90 + 線 2 = 538）に足りない: 狭い形（中身の幅・棒は 96 以上）で、表の幅に収める
        let narrow = widths(&b, &rows, &f, 500., &m);
        assert_eq!((narrow.stage, narrow.ph), (1, 5.));
        assert!((sum(&narrow) - 500.).abs() < 0.01, "{narrow:?}");
        // もっと狭い: 字は 11.5・余白 3。入らなくても 2 のまま
        let tiny = widths(&b, &rows, &f, 200., &m);
        assert_eq!((tiny.stage, tiny.fs, tiny.ph), (2, 11.5, 3.));
    }
}
