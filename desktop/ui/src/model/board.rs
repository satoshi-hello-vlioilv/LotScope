//! 合わせた表（visual board）。今の画面の dashboard-panels.js の board・groupModel・boardOrder・shrink と同じ決まり。
//!
//! 行の段（既定は設備）を共通にして、列のまとまり（それぞれほかのパネルと同じ組み方で数えた答え）を横に並べる。
//! 場面の「設備ごとの仕掛と前日の実績」は、仕掛ロット数（棒）＋前日の直ごとの実績本数（濃淡・計・0 本の印）。

use super::panel::{cell, meas_fmt};
use super::ptable::{grown, pads};
use super::{dash, drill, fmt};
use serde_json::Value;
use std::borrow::Cow;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn first_num(v: Option<&[Value]>) -> Option<f64> {
    v.and_then(|v| v.first()).and_then(Value::as_f64)
}

/// セルの見せ方（今の画面の valHtml・groupCells）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub enum Kind {
    /// 列の段の無い棒のまとまり: 棒の長さ（0〜1）と、右の数（0 なら「–」）
    Bar(f32),
    /// 棒のまとまりの 0 の行: 棒の所に 0 本の印（右に数）
    NoBar(String),
    /// 数の地の濃さ（0.1 + 0.35 × n / 最大。小数 2 桁）
    Heat(f32),
    /// 数の左の小さな棒（列の段のあるまとまりの「棒」）
    Mini(f32),
    /// 数の左の線の上の点
    Dot(f32),
    /// 信号の印（しきい値を決めていないまとまりは Plain）
    Sig(Level),
    /// 積み上げ帯: 列ごとの長さと色・数の字・列の名
    Stack(Vec<(f32, u32, String, String)>),
    /// 小さな線: 列ごとの高さ（0〜1。勤務体系に無い直は None で、線を切る）
    Spark(Vec<Option<f32>>),
    /// その設備の勤務体系に無い直（「–」）
    Na,
    /// 数だけ
    Plain,
    /// 計の欄（0 本の印があれば「0 本」）
    Sum(Option<String>),
}

/// 信号の段（しきい値 limits の warn・alert）。
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub enum Level {
    Ok,
    Warn,
    Alert,
}

impl Level {
    /// 印と色（色だけで分けない）。
    pub fn mark(self) -> (&'static str, u32) {
        match self {
            Level::Ok => ("●", 0x1d6b46),
            Level::Warn => ("▲", 0x9a6400),
            Level::Alert => ("✕", 0xb3261e),
        }
    }
}

/// 1 つのセル: 見せ方・字・書式コードの色（[赤] など）・明細の印（今の画面の data-dr {g, r, c, m: 0}。数の無いセルは None）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Cell {
    pub kind: Kind,
    pub text: String,
    pub color: Option<u32>,
    pub dr: Option<String>,
}

/// 1 つのまとまりの、ある行の中身。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub enum Part {
    Cells(Vec<Cell>),
    /// まとまりの答えのエラー（最初の行だけ字）
    Error(String),
    /// 読めなかった設備（絵と理由を 1 行で）
    /// セルの字は短い訳（全文は今の画面では指を乗せたとき）
    Failed(String),
    /// その設備がデータの設備に無い（「実績の設備にありません」）
    NotIn(String),
}

/// 表の 1 行（設備グループの見出しの行も 1 行。中身は無い）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Row {
    pub name: String,
    pub parts: Vec<Part>,
    /// 設備グループの見出しの行（.db-gtr）
    pub group: Option<Group>,
    /// 見出しの下の行（名前を字下げする）
    pub inner: bool,
}

/// 設備グループの見出し: 「3 台」と、どのグループにも入らない行の見出しか。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Group {
    pub count: String,
    pub none: bool,
}

/// 行の高さの種類（表の高さの見積もり）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RowH {
    /// 濃淡の札（札の上下 1px ずつ高い）・小さな線（高さ 20 の絵）・設備グループの見出しの行・見出しの下の行
    pub heat: bool,
    pub spark: bool,
    pub group: bool,
    pub inner: bool,
    /// 読めない・設備が無い訳の行（字は 12px のままなので、表の字が小さいとこの行だけ高い: .db-ng）
    pub ng: bool,
    /// 「0 本」の印のある行（印の字は 11.5px のままなので、表の字が 11px だとこの行だけ高い: .db-flag）
    pub flag: bool,
}

/// 小さな線の絵の大きさ
pub const SPARK: (f32, f32) = (120., 20.);
/// 見出しの行の上下の余白と線（.db-gtr。線は上の行と分け合い、実測で 1px ぶん）
const GROUP_PAD: f32 = 5. + 4. + 1.;
/// 読めない訳の字の大きさ（.db-ng。表の字の大きさで変わらない）
pub const NG_FS: f32 = 12.;

/// 「0 本」の印の字の大きさ（.db-flag。表の字の大きさで変わらない）
const FLAG_FS: f32 = 11.5;

/// 「0 本」の印の行の高さ: 字の下の線でそろえて置くので、表の字が印より小さいときだけ、ずれた分も高い（今の画面で測ると 11px の表は 1px 高く、
/// 11.5px の表は変わらない）。
fn flag_h(fs: f32) -> f32 {
    FLAG_FS * 1.4 + (FLAG_FS - fs).max(0.) * 0.6
}

/// 見出し（列・設備グループ）の字の大きさ。表の字を詰めても 11px より小さくしない。
pub fn head_fs(fs: f32) -> f32 {
    (fs * 0.92).max(11.)
}

impl RowH {
    /// 行の高さ（下の線 1 を入れて）。
    pub fn height(self, fs: f32, pv: f32) -> f32 {
        if self.group {
            return head_fs(fs) * 1.4 + GROUP_PAD;
        }
        let line = if self.spark { (fs * 1.4).max(SPARK.1) } else { fs * 1.4 };
        let heat = if self.heat { fs * 1.4 + 2. } else { 0. };
        let ng = if self.ng { NG_FS * 1.4 } else { 0. };
        let flag = if self.flag { flag_h(fs) } else { 0. };
        line.max(heat).max(ng).max(flag) + 2. * pv + 1.
    }
}

impl Row {
    pub fn cells(&self) -> impl Iterator<Item = &Cell> {
        self.parts.iter().flat_map(|p| match p {
            Part::Cells(c) => c.as_slice(),
            _ => &[],
        })
    }

    pub fn h(&self) -> RowH {
        RowH {
            heat: self.cells().any(|c| matches!(c.kind, Kind::Heat(_))),
            spark: self.cells().any(|c| matches!(c.kind, Kind::Spark(_))),
            group: self.group.is_some(),
            inner: self.inner,
            ng: self.parts.iter().any(|p| matches!(p, Part::Error(_) | Part::Failed(_))),
            flag: self.cells().any(|c| matches!(c.kind, Kind::Sum(Some(_)) | Kind::NoBar(_))),
        }
    }

    /// 列に分けた続きの頭に置く見出し（「CR ライン（続き）」）。
    fn cont(&self) -> Row {
        Row { name: format!("{}（続き）", self.name), ..self.clone() }
    }
}

/// 列の段を 1 つの絵にまとめた列の札: 積み上げ帯の色と札・小さな線の「始め → 終わり」（cols に入れた字を描く）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub enum Fold {
    Stack(Vec<(u32, String)>),
    Spark,
}

/// まとまりの見出し（題・計・列の札・まとまりの色）。
/// しきい値の前の空き。
pub const LIM_ML: f32 = 8.;

impl Head {
    fn lim_w(&self, measure: impl Fn(&str) -> f32) -> f32 {
        if self.lim.is_empty() {
            0.
        } else {
            measure(&self.lim) + LIM_ML
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Head {
    pub title: String,
    /// 「計 1,200 ロット」
    pub total: String,
    /// 信号のしきい値（「 ▲20〜 ✕30〜」）
    pub lim: String,
    /// 列の札（最後に「計」を足すかは sum）
    pub cols: Vec<String>,
    pub sum: bool,
    /// 列の段の無い棒のまとまり（見出しは 2 段ぶん・欄は伸びる）
    pub bar: bool,
    pub color: u32,
    /// 列の段を 1 つの絵にまとめる見せ方（積み上げ帯・小さな線）。cols は 1 つ
    pub fold: Option<Fold>,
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
    /// 書式の配置（left・center・right）・棒の数の太字を外すか・数の字の色
    pub align: String,
    pub thin: bool,
    pub ncolor: Option<u32>,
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
        if let Some(g) = &r.group {
            let n: usize = b.heads.iter().map(span).sum();
            lines.push(format!("{} {}{}", r.name, g.count, "\t".repeat(n)));
            continue;
        }
        let mut c = vec![r.name.clone()];
        for (p, h) in r.parts.iter().zip(&b.heads) {
            match p {
                Part::Cells(cells) => c.extend(cells.iter().map(|x| match x.kind {
                    // 信号の印は字のまま写す（今の画面の textContent）。0 本の印は書かない（貼った先で数でなくなる）
                    Kind::Sig(l) => format!("{} {}", l.mark().0, x.text),
                    _ => x.text.clone(),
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
        let why = match s(f, "kind") {
            "copying" => "写しています…",
            "missing" => "ファイルなし",
            _ => "読めません",
        };
        out.failed.push((s(f, "name").to_string(), why.to_string()));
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
pub fn group_title(g: &Value, a: Option<&Value>) -> String {
    if !s(g, "title").is_empty() {
        return s(g, "title").into();
    }
    let word = match s(&g["measure"], "agg") {
        "lots" if s(g, "source") == "work" => "実績本数".to_string(),
        "lots" => "ロット数".to_string(),
        _ => super::series::name(&[], &g["measure"]),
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
    // 「実績の実績本数」と重ねない
    if src.is_empty() || word.starts_with(src) {
        return word;
    }
    format!("{src}の{word}")
}

/// 表の見出しの題（headTitles）: 同じ題のまとまりが並ぶときは、どの見出しにも組む所の札と同じ番号を前に付ける。
fn head_titles(gs: &[Value], answers: &[Value]) -> Vec<String> {
    let all: Vec<String> = gs.iter().enumerate().map(|(i, g)| group_title(g, answers.get(i))).collect();
    let twice = all.iter().enumerate().any(|(i, t)| all[..i].contains(t));
    let name = |(i, t): (usize, &String)| match lotscope_core::layout_clean::SIDE_MARKS.get(i) {
        Some(m) if twice => format!("{m} {t}"),
        _ => t.clone(),
    };
    all.iter().enumerate().map(name).collect()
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
            // 数の無い行（読めない・そのデータに無い）は、どちらの向きでも下に
            let gone = |k: &str| {
                models.get(gi).is_some_and(|m| {
                    m.row(k).is_none() && (m.failed(k).is_some() || !m.parts.as_ref().is_some_and(|ps| ps.iter().any(|x| x == k)))
                })
            };
            shown.sort_by(|a, b| {
                let c = if asc { val(a).total_cmp(&val(b)) } else { val(b).total_cmp(&val(a)) };
                gone(a).cmp(&gone(b)).then(c).then_with(|| name(a, b))
            });
        }
    }
    shown
}

/// どのグループにも入らない行の見出し（NONE_GROUP）。
pub(super) const NONE_GROUP: &str = "（グループなし）";

/// 行の段（決めていなければ設備）。
fn row_dim(p: &Value) -> &str {
    match s(&p["rows"], "column") {
        "" => "@equip",
        c => c,
    }
}

/// まとまりごとの答えと、行の鍵（どれかのまとまりにある行・読めない設備）。
fn models(p: &Value, d: &Value) -> (Vec<Model>, Vec<String>) {
    let rd = row_dim(p);
    let answers = arr(&d["groups"]);
    let models: Vec<Model> = arr(&p["groups"]).iter().enumerate().map(|(i, _)| model(answers.get(i), rd)).collect();
    let mut keys: Vec<String> = Vec::new();
    for m in &models {
        let failed = m.failed.iter().map(|f| f.0.clone()).filter(|_| rd == "@equip");
        for k in m.rows.iter().map(|r| r.0.clone()).chain(failed) {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    (models, keys)
}

/// 設備グループの見出しの下にまとめた行（見出しなしは name が空の 1 つ）。
#[derive(Clone, Debug, PartialEq)]
pub struct Branch {
    pub name: String,
    pub keys: Vec<String>,
    pub none: bool,
}

/// 並べた行の鍵を設備グループ（order.tree。答えの d.tree）の見出しの下にまとめる（groupRows）。
/// グループの並びは手で並べた順（order.glist）→ マスタの並び。グループに入らない行は最後の「グループなし」。
fn branches(p: &Value, flat: Vec<String>, d: &Value) -> Vec<Branch> {
    let o = &p["order"];
    let Some(tree) = d["tree"].as_array().filter(|_| super::slice::truthy(&o["tree"])) else {
        return vec![Branch { name: String::new(), keys: flat, none: false }];
    };
    let of = |k: &str| tree.iter().find(|g| arr(&g["members"]).iter().any(|m| m.as_str() == Some(k))).map(|g| s(g, "name"));
    let mut names: Vec<&str> = Vec::new();
    for g in tree {
        let n = s(g, "name");
        if !names.contains(&n) && flat.iter().any(|k| of(k) == Some(n)) {
            names.push(n);
        }
    }
    let hand = arr(&o["glist"]);
    names.sort_by_key(|n| hand.iter().position(|x| x.as_str() == Some(n)).unwrap_or(usize::MAX));
    let mut out: Vec<Branch> = names
        .iter()
        .map(|n| Branch { name: n.to_string(), keys: flat.iter().filter(|k| of(k) == Some(n)).cloned().collect(), none: false })
        .collect();
    let rest: Vec<String> = flat.into_iter().filter(|k| of(k).is_none()).collect();
    if !rest.is_empty() {
        out.push(Branch { name: NONE_GROUP.into(), keys: rest, none: true });
    }
    out
}

/// 行の鍵（いまの並び。隠した行も入れる）をグループごとに（boardTree。組む所の行の札）。
pub fn tree(p: &Value, d: &Value) -> Vec<Branch> {
    let (models, keys) = models(p, d);
    let mut q = p.clone();
    if let Some(o) = q["order"].as_object_mut() {
        o.remove("hide");
    }
    let flat = order(&q, keys, &models, arr(&d["equipOrder"]));
    branches(&q, flat, d)
}

pub fn board(p: &Value, d: &Value) -> Board {
    let gs = arr(&p["groups"]);
    let row_dim = row_dim(p);
    let answers = arr(&d["groups"]);
    let (models, keys) = models(p, d);
    let hid = hid_text(p, &keys, row_dim);
    let tree = branches(p, order(p, keys, &models, arr(&d["equipOrder"])), d);
    let order: Vec<&String> = tree.iter().flat_map(|b| &b.keys).collect();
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
                .filter(|k| zero_of(gi, k) && m.failed(k).is_none() && !m.parts.as_ref().is_some_and(|ps| !ps.iter().any(|x| x == **k)))
                .map(|k| k.to_string())
                .collect()
        })
        .collect();
    let titles = head_titles(gs, answers);
    let heads = gs
        .iter()
        .enumerate()
        .map(|(gi, g)| {
            let m = &models[gi];
            let u = unit_of(g);
            let fold = folded(g, m).then(|| {
                if s(g, "look") == "stack" {
                    Fold::Stack(m.cols.iter().enumerate().map(|(i, c)| (seg_color(i), c.1.clone())).collect())
                } else {
                    Fold::Spark
                }
            });
            let cols: Vec<String> = match &fold {
                Some(Fold::Stack(x)) => vec![x.iter().map(|c| c.1.as_str()).collect()],
                Some(Fold::Spark) => vec![format!("{} → {}", m.cols[0].1, m.cols[m.cols.len() - 1].1)],
                None => m.cols.iter().map(|c| c.1.clone()).collect(),
            };
            Head {
                title: titles[gi].clone(),
                total: format!(
                    "計 {}{}",
                    m.total.map(|t| meas_fmt(&p["fmt"], &Value::Null).text(t)).unwrap_or_else(|| "–".into()),
                    if u.is_empty() { String::new() } else { format!(" {u}") }
                ),
                lim: lim_text(&p["fmt"], g),
                cols,
                fold,
                sum: !m.cols.is_empty() && g["total"].as_bool() == Some(true),
                bar: m.cols.is_empty() && matches!(s(g, "look"), "bar" | "stack"),
                color: color_of(g),
                dr: m.total.filter(|t| *t != 0.).map(|_| drill::key(Some(gi), &[], &[], 0)),
            }
        })
        .collect();
    let row = |k: &String, first: bool, inner: bool| Row {
        name: k.clone(),
        parts: gs
            .iter()
            .enumerate()
            .map(|(gi, g)| {
                let src = answers.get(gi).map(|a| s(a, "sourceName")).unwrap_or("");
                Part::of(&Of { g, gi, m: &models[gi], fm: &p["fmt"], src, a: answers.get(gi), row_dim, flags: &flagged[gi] }, k, first)
            })
            .collect(),
        group: None,
        inner,
    };
    let first = order.first().copied();
    let mut rows = Vec::new();
    for b in &tree {
        let head = !b.name.is_empty();
        if head {
            let group = Some(Group { count: format!("{} 台", b.keys.len()), none: b.none });
            rows.push(Row { name: b.name.clone(), parts: vec![], group, inner: false });
        }
        rows.extend(b.keys.iter().map(|k| row(k, Some(k) == first, head)));
    }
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
        // 同じデータを並べたまとまりの同じ添え書きは 1 回だけ
        .fold(Vec::new(), |mut v: Vec<String>, t| {
            if !v.contains(&t) {
                v.push(t);
            }
            v
        });
    // 隠した行は計に入ったままなので、数と名前を断る
    let meta = hid.into_iter().chain(meta).collect::<Vec<_>>().join("　");
    let row_name = if row_dim == "@equip" { "設備".into() } else { super::ptable::dim_name(&p["rows"], p) };
    let fm = &p["fmt"];
    Board {
        row_name,
        heads,
        rows,
        flags,
        meta,
        align: s(fm, "align").to_string(),
        thin: s(fm, "bold") == "off",
        ncolor: super::look::hex_of(&fm["ncolor"]),
    }
}

/// 隠した行の断り（「隠した設備 1（CR2。計には含む）」）。
fn hid_text(p: &Value, keys: &[String], row_dim: &str) -> Option<String> {
    let hid: Vec<&str> = arr(&p["order"]["hide"]).iter().filter_map(Value::as_str).filter(|k| keys.iter().any(|x| x == k)).collect();
    let what = if row_dim == "@equip" { "設備" } else { "行" };
    let names = hid.iter().take(2).copied().collect::<Vec<_>>().join("・");
    let rest = if hid.len() > 2 { " ほか" } else { "" };
    (!hid.is_empty()).then(|| format!("隠した{what} {}（{names}{rest}。計には含む）", hid.len()))
}

/// まとまりの色（groupColor: 決めた色か、データの種類の色）。
pub fn color_of(g: &Value) -> u32 {
    parse_hex(s(g, "color")).unwrap_or_else(|| dash::source_color(s(g, "source")))
}

/// 積み上げ帯の色（落ち着いた色の組を列の順に）。
fn seg_color(i: usize) -> u32 {
    const SEG: [u32; 6] = [0x3a6db0, 0xc27a1e, 0x159483, 0x7458c4, 0x5d8f1f, 0xb2507f];
    SEG[i % SEG.len()]
}

/// 列の段を 1 つの絵にまとめる見せ方か（積み上げ帯・小さな線は、列の段があっても 1 列〈＋計〉）。
fn folded(g: &Value, m: &Model) -> bool {
    matches!(s(g, "look"), "stack" | "spark") && !m.cols.is_empty()
}

/// 信号の印の意味: しきい値を見出しに添える（「▲20〜 ✕30〜」。小さいほど悪いなら「▲〜20」。limText）。
fn lim_text(fm: &Value, g: &Value) -> String {
    let l = &g["limits"];
    if s(g, "look") != "signal" {
        return String::new();
    }
    let one = |(k, mark): (&str, &str)| {
        let v = meas_fmt(fm, &g["measure"]).text(l[k].as_f64()?);
        Some(if s(l, "dir") == "low" { format!(" {mark}〜{v}") } else { format!(" {mark}{v}〜") })
    };
    [("warn", "▲"), ("alert", "✕")].into_iter().filter_map(one).collect()
}

/// 信号の段（levelOf）: しきい値を決めていなければ None。
fn level_of(g: &Value, v: f64) -> Option<Level> {
    let l = g["limits"].as_object()?;
    let low = l.get("dir").and_then(Value::as_str) == Some("low");
    let bad = |k: &str| l.get(k).and_then(Value::as_f64).is_some_and(|x| if low { v <= x } else { v >= x });
    Some(if bad("alert") {
        Level::Alert
    } else if bad("warn") {
        Level::Warn
    } else {
        Level::Ok
    })
}

fn parse_hex(t: &str) -> Option<u32> {
    u32::from_str_radix(t.strip_prefix('#')?, 16).ok()
}

/// まとまり 1 つのセルを作る材料。
struct Of<'a> {
    g: &'a Value,
    gi: usize,
    m: &'a Model,
    fm: &'a Value,
    src: &'a str,
    a: Option<&'a Value>,
    row_dim: &'a str,
    flags: &'a [String],
}

impl Of<'_> {
    /// 数の字と色（値ごとの桁・表示形式）。
    fn cell(&self, kind: Kind, v: f64, dr: Option<String>) -> Cell {
        let f = meas_fmt(self.fm, &self.g["measure"]);
        Cell { kind, text: f.text(v), color: f.color(v), dr }
    }

    /// 1 つの数のセル（valHtml）。mx … その段の最大・base … 割合の分母。
    fn value(&self, n: f64, mx: f64, base: f64, dr: Option<String>) -> Cell {
        let at = (n / mx) as f32;
        let kind = match s(self.g, "look") {
            "heat" if n != 0. => Kind::Heat(heat_alpha(n, mx)),
            "bar" if n != 0. => Kind::Mini(at),
            "dot" => Kind::Dot(at),
            "share" => {
                let text = if base == 0. { "–".into() } else { fmt::fixed((n / base * 1000. + 0.5).floor() / 10., 1) + "%" };
                return Cell { kind: Kind::Plain, text, color: None, dr };
            }
            "signal" => level_of(self.g, n).map_or(Kind::Plain, Kind::Sig),
            _ => Kind::Plain,
        };
        self.cell(kind, n, dr)
    }
}

impl Part {
    fn of(x: &Of, k: &str, first: bool) -> Part {
        let (g, m) = (x.g, x.m);
        if let Some(e) = &m.err {
            return Part::Error(if x.gi == 0 || first { e.clone() } else { String::new() });
        }
        if let Some(why) = m.failed(k) {
            return Part::Failed(why.to_string());
        }
        let r = m.row(k);
        if r.is_none() && m.parts.as_ref().is_some_and(|ps| !ps.iter().any(|x| x == k)) {
            return Part::NotIn(format!("{}の{}にありません", x.src, if x.row_dim == "@equip" { "設備" } else { "行" }));
        }
        // 明細の印: 数のあるセルだけ
        let dr = |n: f64, path: &[String]| {
            r.filter(|_| n != 0.).map(|r| drill::key(Some(x.gi), &[Value::String(r.1.clone())], &drill::strs(path), 0))
        };
        let max_of = |vals: &mut dyn Iterator<Item = f64>| vals.fold(1f64, f64::max);
        let top = max_of(&mut m.rows.iter().filter_map(|r| r.3));
        let t = r.and_then(|r| r.3).unwrap_or(0.);
        // データにその行が無い（0 とは違う）: どの見せ方でも「–」。設備の一覧のあるデータ（実績）で数の無い設備は 0
        let gone = r.is_none() && m.parts.is_none();
        let na = |kind: Kind| Cell { kind, text: "–".into(), color: None, dr: None };
        let flag = x.flags.iter().any(|f| f == k).then(|| format!("0 {}", unit_of(g)));
        if m.cols.is_empty() {
            if matches!(s(g, "look"), "bar" | "stack") {
                let c = x.cell(flag.map_or(Kind::Bar((t / top) as f32), Kind::NoBar), t, dr(t, &[]));
                return Part::Cells(vec![if gone { Cell { text: "–".into(), color: None, ..c } } else { c }]);
            }
            if flag.is_some() {
                return Part::Cells(vec![if gone { na(Kind::Sum(flag)) } else { x.cell(Kind::Sum(flag), 0., None) }]);
            }
            if gone {
                return Part::Cells(vec![na(Kind::Na)]);
            }
            let sum = m.rows.iter().filter_map(|r| r.3).sum();
            return Part::Cells(vec![x.value(t, top, sum, dr(t, &[]))]);
        }
        let at = |ci: usize| r.and_then(|r| r.2[ci]).unwrap_or(0.);
        // その設備の勤務体系に無い直
        let own = m.shifts_of.iter().find(|x| x.0 == k).map(|x| &x.1).filter(|o| !o.is_empty());
        let shifts = x.a.map(|a| arr(&a["shifts"])).unwrap_or(&[]);
        let no_shift = |name: &String| own.is_some_and(|o| !o.contains(name)) && shifts.iter().any(|x| x.as_str() == Some(name));
        let mut cells: Vec<Cell> = if gone && s(g, "look") != "stack" {
            vec![na(Kind::Na); if folded(g, m) { 1 } else { m.cols.len() }]
        } else if folded(g, m) {
            let vs = (0..m.cols.len()).map(at);
            let kind = if s(g, "look") == "stack" {
                let seg = |(i, v): (usize, f64)| ((v / top) as f32, seg_color(i), x.cell(Kind::Plain, v, None).text, m.cols[i].1.clone());
                Kind::Stack(vs.enumerate().filter(|(_, v)| *v != 0.).map(seg).collect())
            } else {
                let mx = max_of(&mut vs.clone());
                Kind::Spark(vs.zip(&m.cols).map(|(v, c)| (!no_shift(&c.1)).then_some((v / mx) as f32)).collect())
            };
            vec![Cell { kind, text: String::new(), color: None, dr: None }]
        } else {
            let mx = max_of(&mut m.rows.iter().flat_map(|r| r.2.iter().flatten().copied()));
            let cell = |(ci, (path, name)): (usize, &(Vec<String>, String))| {
                if no_shift(name) {
                    return Cell { kind: Kind::Na, text: "–".into(), color: None, dr: None };
                }
                // 数の無い直（鍵が \u{0} で始まる）には明細が無い
                let real = !path.first().is_some_and(|p| p.starts_with('\u{0}'));
                x.value(at(ci), mx, t, dr(at(ci), path).filter(|_| real))
            };
            m.cols.iter().enumerate().map(cell).collect()
        };
        if g["total"].as_bool() == Some(true) {
            cells.push(if gone { na(Kind::Sum(flag)) } else { x.cell(Kind::Sum(flag), t, dr(t, &[])) });
        }
        Part::Cells(cells)
    }
}

/// 濃淡の地の濃さ（toFixed(2) と同じ字の値）。
fn heat_alpha(n: f64, mx: f64) -> f32 {
    let a = 0.1 + 0.35 * n / mx;
    (a * 100.).round() as f32 / 100.
}

/// 表の詰め方: 列に分ける数 k・字の大きさ・行の上下の余白・横の余白・描く行の数。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Fit {
    pub k: usize,
    pub fs: f32,
    pub pv: f32,
    pub ph: f32,
    /// 列に分けた 1 本あたりの行の数
    pub per: usize,
    /// 列ごとの、描く行の数（11px でも入らないときは、前から入る数まで）
    pub cuts: Vec<usize>,
    /// 隠した行の数（下の知らせ「ほか n 設備」）
    pub hidden: usize,
}

/// 行が無いときの詰め方（知らせの 1 行だけ。字の大きさは表の既定）。
const NO_ROWS: Fit = Fit { k: 1, fs: 13.5, pv: 5., ph: 10., per: 0, cuts: vec![], hidden: 0 };

/// 表の高さ（字の大きさ・余白から。見出しは 0.92em で、1 段目は題と計の 2 行。行の高さは RowH::height）。
pub fn table_h(fs: f32, pv: f32, rows: &[RowH], two_rows_head: bool) -> f32 {
    let head_line = head_fs(fs) * 1.4;
    let head1 = head_line * 2. + 2. * pv + 1.;
    let head2 = if two_rows_head { head_line + 2. * pv + 1. } else { 0. };
    head1 + head2 + rows.iter().map(|r| r.height(fs, pv)).sum::<f32>()
}

/// 列に分けた 1 本ずつの行（per 行ずつ前から。グループの途中から始まる列は、頭に見出しを置く）。
fn split(rows: &[RowH], per: usize) -> Vec<Vec<RowH>> {
    let head = RowH { group: true, ..RowH::default() };
    rows.chunks(per.max(1))
        .enumerate()
        .map(|(i, c)| (i > 0 && c[0].inner).then_some(head).into_iter().chain(c.iter().copied()).collect())
        .collect()
}

/// 詰め方を決める（shrink と列に分ける・行を隠す）。w・avail は表に使える幅と高さ、two は見出しが 2 段。
pub fn fit(w: f32, avail: f32, sizes: &[f32], rows: &[RowH], two: bool) -> Fit {
    let n = rows.len();
    if n == 0 {
        return NO_ROWS;
    }
    let ks = (1..=3usize).take_while(|&k| k == 1 || w / k as f32 >= 470.);
    let mut last = (1, n, vec![]);
    for k in ks {
        let per = n.div_ceil(k);
        let tabs = split(rows, per);
        // 今の画面の scrollHeight と同じに、整数に丸めて比べる
        let h = |fs: f32, pv: f32| tabs.iter().map(|t| table_h(fs, pv, t, two)).fold(0., f32::max).round();
        for &fs in sizes {
            let (pv0, ph) = pads(fs);
            let tall = h(fs, pv0);
            if tall > avail + 1. {
                continue;
            }
            let trs = tabs.iter().map(Vec::len).max().unwrap_or(0) + if two { 2 } else { 1 };
            let pv = grown(pv0, avail - tall, trs).filter(|&g| h(fs, g) <= avail + 1.).unwrap_or(pv0);
            return Fit { k, fs, pv, ph, per, cuts: rows.chunks(per).map(<[RowH]>::len).collect(), hidden: 0 };
        }
        last = (k, per, tabs);
    }
    // いちばん小さい字でも入らない: 最後に分けた列のまま、列ごとに前から入る行だけ描く（1 行は残す）
    let (k, per, tabs) = last;
    let cuts: Vec<usize> = tabs
        .iter()
        .zip(rows.chunks(per))
        .map(|(t, c)| {
            let cont = t.len() - c.len();
            (1..=c.len()).rev().find(|&m| table_h(11., 2., &t[..cont + m], two) <= avail + 1.).unwrap_or(1)
        })
        .collect();
    let hidden = n - cuts.iter().sum::<usize>();
    Fit { k, fs: 11., pv: 2., ph: 6., per, cuts, hidden }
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
    /// 点の線の長さ
    pub dot: f32,
    pub heat_em: f32,
    pub heat_pad: f32,
    pub flag_ml: f32,
    pub flag_pad: f32,
    /// まとまりごとの、棒・点・信号の印の後の数の幅（いちばん長い数。印の始まりを全部の行でそろえる）
    pub num: Vec<f32>,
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
    stack: f32,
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
            stack: 200.,
            shift: 68.,
            sum: 90.,
            bar_gap: 10.,
            heat_em: 2.2,
            heat_pad: 6.,
            flag_ml: 6.,
            flag_pad: 6.,
        },
        Stage {
            ph: 5.,
            name: 0.,
            bar: 96.,
            stack: 96.,
            shift: 0.,
            sum: 0.,
            bar_gap: 6.,
            heat_em: 1.6,
            heat_pad: 4.,
            flag_ml: 6.,
            flag_pad: 6.,
        },
        Stage {
            ph: 3.,
            name: 0.,
            bar: 64.,
            stack: 96.,
            shift: 0.,
            sum: 0.,
            bar_gap: 6.,
            heat_em: 1.6,
            heat_pad: 4.,
            flag_ml: 3.,
            flag_pad: 4.,
        },
    ];
    let mut last = None;
    for (si, st) in stages.iter().enumerate() {
        let fs = if si == 2 { f.fs.min(11.5) } else { f.fs };
        let hf = head_fs(fs);
        let dot = if si == 0 { 44. } else { 36. };
        let pad = 2. * st.ph;
        let name_w = |r: &&Row| measure(&r.name, fs, true) + if r.inner { (INDENT - st.ph).max(0.) } else { 0. };
        let name = rows.iter().filter(|r| r.group.is_none()).map(name_w).fold(measure(&b.row_name, hf, true), f32::max) + pad;
        let name = name.max(st.name);
        let (mut groups, mut nums): (Vec<Vec<f32>>, Vec<f32>) = Default::default();
        for (gi, g) in b.heads.iter().enumerate() {
            let title = measure(&g.title, hf, true).max(measure(&g.total, hf, true) + g.lim_w(|t| measure(t, hf, false))) + pad;
            let cells = || {
                rows.iter().filter_map(move |r| match r.parts.get(gi) {
                    Some(Part::Cells(c)) => Some(c),
                    _ => None,
                })
            };
            let marked = |c: &&Cell| matches!(c.kind, Kind::Mini(_) | Kind::Dot(_) | Kind::Sig(_));
            let num = cells().flatten().filter(marked).map(|c| measure(&c.text, fs, false)).fold(0., f32::max);
            nums.push(num);
            let cell_w = |c: &Cell| {
                let text = if marked(&c) { num } else { measure(&c.text, fs, false) };
                match &c.kind {
                    Kind::Bar(_) | Kind::NoBar(_) => st.bar_gap + 3.6 * fs,
                    Kind::Heat(_) => (text + 2. * st.heat_pad).max(st.heat_em * fs),
                    Kind::Mini(_) => 2.4 * fs + 6. + text,
                    Kind::Dot(_) => DOT_ML + dot + 12. + text,
                    Kind::Sig(_) => 1.3 * fs + 4. + text,
                    Kind::Stack(_) => 0.,
                    Kind::Spark(_) => SPARK.0,
                    Kind::Na | Kind::Plain => text,
                    Kind::Sum(flag) => {
                        let flag = flag.as_ref().map_or(0., |fl| st.flag_ml + measure(fl, FLAG_FS, true) + 2. * st.flag_pad);
                        measure(&c.text, fs, true) + flag
                    }
                }
            };
            let key_w = |ci: usize| match &g.fold {
                Some(Fold::Stack(x)) => x.iter().map(|c| 9. + 4. + measure(&c.1, hf, true) + 10.).sum(),
                _ => measure(&g.cols[ci], hf, true),
            };
            let n = if g.cols.is_empty() { 1 } else { g.cols.len() + usize::from(g.sum) };
            let mut ws: Vec<f32> = (0..n)
                .map(|ci| {
                    let content = cells().filter_map(|c| c.get(ci)).map(cell_w).fold(0., f32::max) + pad;
                    if g.cols.is_empty() {
                        let min = if g.bar { st.bar } else { st.shift };
                        content.max(title).max(min)
                    } else if ci < g.cols.len() {
                        let min = match g.fold {
                            None => st.shift,
                            Some(Fold::Stack(_)) => st.stack,
                            Some(Fold::Spark) => 0.,
                        };
                        content.max(key_w(ci) + pad).max(min)
                    } else {
                        (content.max(measure("計", hf, true) + pad) + SUM_PL - st.ph).max(st.sum)
                    }
                })
                .collect();
            // 列の段のあるまとまりの題と「実績の設備にありません」（列をまたぐ 1 つのセル）が入らなければ、足りない分を列に等しく配る。
            // 読めない訳（.db-ng）は … で切るので、幅に数えない（今の画面の max-width: 0）
            let not_in = rows.iter().filter_map(|r| match r.parts.get(gi) {
                Some(Part::NotIn(t)) => Some(measure(t, fs, false) + pad),
                _ => None,
            });
            let short = not_in.fold(title, f32::max) - ws.iter().sum::<f32>();
            if short > 0. {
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
            dot,
            heat_em: st.heat_em,
            heat_pad: st.heat_pad,
            flag_ml: st.flag_ml,
            flag_pad: st.flag_pad,
            num: nums,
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

/// 計の列の左の余白（列の数と続けて読ませない）。
const SUM_PL: f32 = 14.;

/// 点と数の線の左の間（左の列の数から離す）。
pub const DOT_ML: f32 = 10.;

/// 見出しの下の行の、名前の左の余白（.db-gin）。
pub const INDENT: f32 = 18.;

/// 隠れた行の知らせ（どこまで描くかは f）。読めない設備が隠れていれば、名前と訳を添える（表のどこにも出ないまま見落とさない）。
pub fn more_text(b: &Board, f: &Fit) -> String {
    if f.hidden == 0 {
        return String::new();
    }
    let gone = b.rows.chunks(f.per.max(1)).zip(&f.cuts).flat_map(|(c, &cut)| &c[cut..]);
    let lost: Vec<String> = gone
        .filter_map(|r| {
            r.parts.iter().find_map(|p| match p {
                Part::Failed(why) => Some(format!("{} {why}", r.name)),
                _ => None,
            })
        })
        .collect();
    let more = format!("ほか {} {}（広げると出ます）", f.hidden, if b.row_name == "設備" { "設備" } else { "行" });
    if lost.is_empty() {
        more
    } else {
        format!("{more}・⚠ {}", lost.join("・"))
    }
}

/// 描く行を列に分けた表ごとの行（f.per 行ずつ・k 本まで。グループの途中から始まる列は、頭に「（続き）」の見出し）。
pub fn chunks<'a>(b: &'a Board, f: &Fit) -> Vec<Vec<Cow<'a, Row>>> {
    if b.rows.is_empty() {
        return vec![vec![]];
    }
    let head = |i: usize| b.rows[..i].iter().rev().find(|r| r.group.is_some()).map(|r| Cow::Owned(r.cont()));
    b.rows
        .chunks(f.per.max(1))
        .zip(&f.cuts)
        .enumerate()
        .map(|(i, (c, &cut))| {
            let cont = if i > 0 && c[0].inner { head(i * f.per) } else { None };
            cont.into_iter().chain(c[..cut].iter().map(Cow::Borrowed)).collect()
        })
        .collect()
}

/// 列に分けた表ごとの列の幅（.dp-flow の格子: 表の間 10・2 本目からは左の線 2 と余白 10 が表の幅の内）。
pub fn table_widths(b: &Board, f: &Fit, w: f32, measure: super::screen::Measure) -> Vec<Widths> {
    let k = f.k.max(1) as f32;
    let each = (w - (k - 1.) * 10.) / k;
    chunks(b, f)
        .iter()
        .enumerate()
        .map(|(i, rows)| widths(b, &rows.iter().map(AsRef::as_ref).collect::<Vec<_>>(), f, if i > 0 { each - 12. } else { each }, measure))
        .collect()
}

/// 余りの幅を配る: 普段の形は幅の決まっていない欄（棒・積み上げ帯・小さな線。無ければ全部の列）へ、狭い形は全部の列へ、いまの幅の比で。
fn spread(out: &mut Widths, b: &Board, extra: f32, fixed: bool) {
    let free: Vec<usize> = b.heads.iter().enumerate().filter(|(_, g)| g.bar || g.fold.is_some()).map(|(gi, _)| gi).collect();
    if fixed && !free.is_empty() {
        let sum: f32 = free.iter().map(|&gi| out.groups[gi][0]).sum();
        free.iter().for_each(|&gi| out.groups[gi][0] += extra * out.groups[gi][0] / sum);
        return;
    }
    let sum = out.name + out.groups.iter().flatten().sum::<f32>();
    if sum <= 0. {
        return;
    }
    let k = 1. + extra / sum;
    out.name *= k;
    for (g, h) in out.groups.iter_mut().zip(&b.heads) {
        let need = g.clone();
        g.iter_mut().for_each(|x| *x *= k);
        // 数の列（直など）は同じ幅に: 字の長い列（直の外）だけ広いと、間がまばらに見える（中身が入る幅があるときだけ）
        let n = if h.fold.is_some() { 0 } else { h.cols.len() };
        let even = g[..n].iter().sum::<f32>() / n.max(1) as f32;
        if n > 1 && need[..n].iter().all(|x| *x <= even) {
            g[..n].fill(even);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ptable::sizes;
    use super::*;
    use serde_json::json;

    fn c(kind: Kind, text: &str) -> Cell {
        Cell { kind, text: text.into(), color: None, dr: None }
    }
    /// 印を外したセル（見せ方と字だけを比べる）
    fn bare(p: &Part) -> Vec<Cell> {
        let Part::Cells(x) = p else { panic!("{p:?}") };
        x.iter().map(|x| Cell { dr: None, ..x.clone() }).collect()
    }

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
        let x = bare(&b.rows[0].parts[1]);
        assert_eq!(x[0], c(Kind::Heat(0.45), "3"));
        assert_eq!((&x[1], &x[3], &x[4]), (&c(Kind::Plain, "0"), &c(Kind::Na, "–"), &c(Kind::Na, "–")));
        assert_eq!(x[5], c(Kind::Heat(0.22), "1"));
        assert_eq!(x[6], c(Kind::Sum(None), "4"));
        assert_eq!(bare(&b.rows[0].parts[0]), [c(Kind::Bar(1.), "30")]);
        // 明細の印: 数のあるセルと計だけ（0・勤務体系に無い直には無い）
        let dr: Vec<bool> = b.rows[0].cells().map(|x| x.dr.is_some()).collect();
        assert_eq!(dr, [true, true, false, false, false, false, true, true]);
        // CAL: 仕掛はあるが前日 0 本（印）・SL3: 読めない
        assert_eq!(bare(&b.rows[2].parts[1]).last(), Some(&c(Kind::Sum(Some("0 本".into())), "0")));
        assert_eq!(b.rows[3].parts[1], Part::Failed("ファイルなし".into()));
        assert_eq!(bare(&b.rows[3].parts[0]), [c(Kind::Bar(0.), "–")]);
        assert_eq!(b.flags, [("前日 0 本".to_string(), "CAL".to_string())]);
        assert_eq!(b.meta, "仕掛・設備なし 4　実績");
        // 表の値のコピー: 見出しの 2 段（行の段の名前・まとまりの題と計 → 列の札と計）と行（CRLF・タブ区切り）
        let t = tsv(&b);
        let lines: Vec<&str> = t.split("\r\n").collect();
        assert_eq!(lines.len(), 2 + 4);
        assert!(lines[0].starts_with("設備\t仕掛"), "{}", lines[0]);
        assert_eq!(lines[1], "\t\t1直\t2直\t3直\t4直\t5直\t直の外\t計");
        assert_eq!(lines[2], "L-1\t30\t3\t0\t0\t–\t–\t1\t4");
        assert_eq!(lines[5], "SL3\t–\tファイルなし\t\t\t\t\t\t");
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
        let tall = [RowH { heat: true, ..Default::default() }; 13];
        let f = fit(964., 807., sizes(&Value::Null), &tall, true);
        assert_eq!((f.k, f.fs, f.pv, f.ph, f.hidden, f.cuts), (1, 15., 14., 8., 0, vec![13]));
        let f = fit(964., 300., sizes(&Value::Null), &tall, true);
        assert!(f.fs < 15. && f.hidden == 0, "{f:?}");
        let f = fit(600., 120., sizes(&Value::Null), &tall, true);
        assert!(f.hidden > 0 && f.cuts[0] + f.hidden == 13, "{f:?}");
        assert!((table_h(15., 14., &[], true) - (67.64 + 48.32)).abs() < 0.01);
        // 訳の行は 12px の字の高さを残す（11px の表で 1.4px 高い）
        assert!((RowH { ng: true, ..Default::default() }.height(11., 2.) - RowH::default().height(11., 2.) - 1.4).abs() < 0.01);
        assert_eq!(RowH { ng: true, ..Default::default() }.height(15., 5.), RowH::default().height(15., 5.));
        // 「0 本」の印の行も同じ（11px の表で 1px 高い。12px の表では変わらない）
        let flag = RowH { flag: true, ..Default::default() };
        assert!((flag.height(11., 2.) - RowH::default().height(11., 2.) - 1.).abs() < 0.01);
        for (fs, pv) in [(11.5, 2.), (12., 3.)] {
            assert_eq!(flag.height(fs, pv), RowH::default().height(fs, pv));
        }
        // 濃淡の札の無い行は 2px 低い（実績がまだ 0 の「今日」: 13 行・使える高さ 435 は 13px で入る〈札の無い 13 行は 421.8、札のある 13 行は 447.8〉。札のある行なら 12px）
        assert_eq!(fit(712., 435., sizes(&Value::Null), &[RowH::default(); 13], true).fs, 13.);
        assert_eq!(fit(712., 435., sizes(&Value::Null), &tall, true).fs, 12.);
    }

    /// 分けても入らない表は、分けた列のまま、列ごとに入る行だけ描く（前は 1 本の表に戻って、横が空いたまま多く隠した）。
    /// グループの途中から始まる列は、頭に「（続き）」の見出しを置き、その高さも数える。
    #[test]
    fn split_keeps_the_columns_and_repeats_the_group() {
        let rows = [RowH::default(); 40];
        let f = fit(964., 200., sizes(&Value::Null), &rows, false);
        assert_eq!((f.k, f.per, f.cuts.len()), (2, 20, 2));
        assert_eq!(f.cuts.iter().sum::<usize>() + f.hidden, 40);
        // 見出し 1 つと下の 5 行（2 本に分けると 3 行ずつ）
        let row = |name: &str, g: bool| Row {
            name: name.into(),
            parts: vec![],
            group: g.then(|| Group { count: "5 台".into(), none: false }),
            inner: !g,
        };
        let mut b = board(&json!({"groups": []}), &json!({}));
        b.rows = vec![row("CR", true), row("A", false), row("B", false), row("C", false), row("D", false), row("E", false)];
        let hs: Vec<RowH> = b.rows.iter().map(Row::h).collect();
        // 1 本で入る高さより低く、2 本なら入る高さ
        let one = table_h(11., 2., &hs, false);
        let f = fit(964., one - 5., sizes(&Value::Null), &hs, false);
        assert_eq!((f.k, f.hidden), (2, 0));
        let names: Vec<Vec<String>> = chunks(&b, &f).iter().map(|c| c.iter().map(|r| r.name.clone()).collect()).collect();
        assert_eq!(names, [vec!["CR", "A", "B"], vec!["CR（続き）", "C", "D", "E"]]);
    }

    /// 見せ方ごとのセル（今の画面の valHtml・groupCells）: 小さな棒・点・割合・信号・積み上げ帯・小さな線・表示形式。
    #[test]
    fn looks_match_the_web() {
        let (mut p, d) = scene();
        let at = |p: &Value| bare(&board(p, &d).rows[0].parts[1]);
        for (look, first, zero) in [
            ("bar", c(Kind::Mini(1.), "3"), c(Kind::Plain, "0")),
            ("dot", c(Kind::Dot(1.), "3"), c(Kind::Dot(0.), "0")),
            ("share", c(Kind::Plain, "75.0%"), c(Kind::Plain, "0.0%")),
            ("signal", c(Kind::Plain, "3"), c(Kind::Plain, "0")),
            ("num", c(Kind::Plain, "3"), c(Kind::Plain, "0")),
        ] {
            p["groups"][1]["look"] = json!(look);
            let x = at(&p);
            assert_eq!((&x[0], &x[1], x.len()), (&first, &zero, 7), "{look}");
        }
        // 信号: 大きいほど悪い（3 以上は要対応・1 以上は注意）と、小さいほど悪い
        p["groups"][1]["look"] = json!("signal");
        p["groups"][1]["limits"] = json!({"dir": "high", "warn": 1, "alert": 3});
        let x = at(&p);
        assert_eq!((&x[0].kind, &x[1].kind, &x[5].kind), (&Kind::Sig(Level::Alert), &Kind::Sig(Level::Ok), &Kind::Sig(Level::Warn)));
        p["groups"][1]["limits"] = json!({"dir": "low", "warn": 1, "alert": 0});
        let x = at(&p);
        assert_eq!((&x[0].kind, &x[1].kind, &x[5].kind), (&Kind::Sig(Level::Ok), &Kind::Sig(Level::Alert), &Kind::Sig(Level::Warn)));
        // 列の段を 1 つの絵に（計の列は残る）
        p["groups"][1]["look"] = json!("stack");
        let b = board(&p, &d);
        let x = bare(&b.rows[0].parts[1]);
        assert_eq!(
            x[0].kind,
            Kind::Stack(vec![(0.75, seg_color(0), "3".into(), "1直".into()), (0.25, seg_color(5), "1".into(), "直の外".into())])
        );
        assert_eq!((x.len(), &x[1]), (2, &c(Kind::Sum(None), "4")));
        assert_eq!(b.heads[1].cols, ["1直2直3直4直5直直の外"]);
        p["groups"][1]["look"] = json!("spark");
        let b = board(&p, &d);
        assert_eq!(bare(&b.rows[0].parts[1])[0].kind, Kind::Spark(vec![Some(1.), Some(0.), Some(0.), None, None, Some(1. / 3.)]));
        assert_eq!(b.heads[1].cols, ["1直 → 直の外"]);
        // 小数 1 桁の書式
        p["groups"][1]["look"] = json!("num");
        p["fmt"] = json!({"digits": 1, "unit": "none"});
        let b = board(&p, &d);
        assert_eq!((bare(&b.rows[0].parts[1])[0].text.as_str(), b.heads[1].total.as_str()), ("3.0", "計 5.0 本"));
    }

    /// 並べて見分けられる字: 同じ題は番号つき・同じ元の添え書きは 1 回・データに無い行はどの見せ方でも「–」。
    #[test]
    fn same_names_and_missing_rows_read_the_same() {
        let (mut p, mut d) = scene();
        p["groups"][0]["title"] = json!("");
        assert_eq!(board(&p, &d).heads[0].title, "仕掛のロット数");
        d["groups"][1]["period"] = Value::Null;
        {
            let k = "groups";
            let (g, a) = (p[k][1].clone(), d[k][1].clone());
            p[k].as_array_mut().unwrap().push(g);
            d[k].as_array_mut().unwrap().push(a);
        }
        let b = board(&p, &d);
        assert_eq!(b.heads.iter().map(|h| h.title.as_str()).collect::<Vec<_>>(), ["① 仕掛のロット数", "② 実績本数", "③ 実績本数"]);
        assert_eq!(b.meta.matches("実績").count(), 1, "{}", b.meta);
        // 仕掛に無い SL3 は「–」、実績の設備の一覧にある CAL は 0
        for look in ["num", "heat", "bar", "dot", "share", "signal"] {
            p["groups"][0]["look"] = json!(look);
            p["groups"][0]["limits"] = json!({"alert": 100});
            let b = board(&p, &d);
            let row = |k: &str| b.rows.iter().find(|r| r.name == k).unwrap();
            assert_eq!(bare(&row("SL3").parts[0])[0].text, "–", "{look}");
            assert!(!matches!(bare(&row("SL3").parts[0])[0].kind, Kind::Sig(_)), "{look}");
            assert_eq!(bare(&row("CAL").parts[1])[0].text, "0", "{look}");
        }
    }

    /// 列の段を外しても 0 の行の印は残る（棒は棒の所・ほかは数の右）・隠した行は断る・信号のしきい値は見出しに出る。
    #[test]
    fn zero_marks_hidden_rows_and_limits_are_told() {
        let (mut p, mut d) = scene();
        p["groups"][1]["cols"] = json!([]);
        d["groups"][1]["dims"]["cols"] = json!([]);
        let cal = |b: &Board| bare(&b.rows.iter().find(|r| r.name == "CAL").unwrap().parts[1])[0].clone();
        assert_eq!(cal(&board(&p, &d)), c(Kind::Sum(Some("0 本".into())), "0"));
        p["groups"][1]["look"] = json!("bar");
        assert_eq!(cal(&board(&p, &d)), c(Kind::NoBar("0 本".into()), "0"));
        p["order"]["hide"] = json!(["CR2", "いない設備"]);
        p["groups"][1]["look"] = json!("signal");
        p["groups"][1]["limits"] = json!({"warn": 2, "alert": 3});
        let b = board(&p, &d);
        assert!(b.meta.starts_with("隠した設備 1（CR2。計には含む）　仕掛"), "{}", b.meta);
        assert_eq!((b.heads[1].total.as_str(), b.heads[1].lim.as_str()), ("計 5 本", " ▲2〜 ✕3〜"));
        p["groups"][1]["limits"] = json!({"dir": "low", "alert": 3});
        assert_eq!(board(&p, &d).heads[1].lim, " ✕〜3");
    }

    /// 数の無い行はどちらの向きでも下・隠れた行に読めない設備があれば、知らせに名前と訳を添える。
    #[test]
    fn rows_without_a_number_sink_and_are_told() {
        let (mut p, d) = scene();
        for dir in ["asc", "desc"] {
            p["order"]["dir"] = json!(dir);
            assert_eq!(board(&p, &d).rows.last().unwrap().name, "SL3", "{dir}");
        }
        let b = board(&p, &d);
        let n = b.rows.len();
        let f = |cut: usize| Fit { k: 1, fs: 11., pv: 2., ph: 6., per: n, cuts: vec![cut], hidden: n - cut };
        assert_eq!(more_text(&b, &f(n)), "");
        assert_eq!(more_text(&b, &f(n - 1)), "ほか 1 設備（広げると出ます）・⚠ SL3 ファイルなし");
    }

    /// 点と数: 数の欄はまとまりで同じ幅（線の始まりが桁の数でずれない）。見出しの字は 11px より小さくしない。
    #[test]
    fn marks_line_up_whatever_the_digits() {
        let (mut p, d) = scene();
        p["groups"][0]["look"] = json!("dot");
        let b = board(&p, &d);
        let measure = |t: &str, fs: f32, _: bool| t.chars().count() as f32 * fs / 2.;
        let f = Fit { k: 1, fs: 12., pv: 3., ph: 6., per: b.rows.len(), cuts: vec![b.rows.len()], hidden: 0 };
        let w = widths(&b, &b.rows.iter().collect::<Vec<_>>(), &f, 900., &measure);
        assert_eq!(w.num, [12., 0.]);
        assert_eq!((head_fs(11.), head_fs(15.)), (11., 13.8));
    }

    /// 設備グループの見出しの下にまとめる（並びは手で並べた順 → マスタの順。入らない行は最後の「グループなし」）。
    #[test]
    fn groups_the_rows_under_headings() {
        let (mut p, mut d) = scene();
        p["order"]["tree"] = json!("ライン別");
        d["tree"] = json!([{"name": "L ライン", "members": ["L-1", "SL3"]}, {"name": "CR ライン", "members": ["CR2"]}, {"name": "空", "members": ["無い"]}]);
        let names = |p: &Value| {
            board(p, &d)
                .rows
                .iter()
                .map(|r| r.group.as_ref().map_or(r.name.clone(), |g| format!("▸{} {}", r.name, g.count)))
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&p), ["▸L ライン 2 台", "L-1", "SL3", "▸CR ライン 1 台", "CR2", "▸（グループなし） 1 台", "CAL"]);
        p["order"]["glist"] = json!(["CR ライン"]);
        p["order"]["hide"] = json!(["SL3"]);
        assert_eq!(names(&p), ["▸CR ライン 1 台", "CR2", "▸L ライン 1 台", "L-1", "▸（グループなし） 1 台", "CAL"]);
        // 組む所の行の札は、隠した行も出す
        let t: Vec<(String, Vec<String>)> = tree(&p, &d).into_iter().map(|b| (b.name, b.keys)).collect();
        assert_eq!(t[1], ("L ライン".to_string(), vec!["L-1".to_string(), "SL3".to_string()]));
    }

    /// 表の列の幅: 広ければ普段の形（決まった幅・余りは棒の欄）、狭ければ狭い形 → もっと狭い形（今の画面の fitWidth の順）。
    #[test]
    fn widths_narrow_in_the_web_order() {
        let head = |bar: bool, cols: &[&str]| Head {
            lim: String::new(),
            title: "前日の実績".into(),
            total: "計 21 本".into(),
            cols: cols.iter().map(|c| c.to_string()).collect(),
            sum: !bar,
            bar,
            color: 0,
            fold: None,
            dr: None,
        };
        let row = Row {
            name: "L-1".into(),
            group: None,
            inner: false,
            parts: vec![
                Part::Cells(vec![c(Kind::Bar(1.), "231")]),
                Part::Cells(vec![c(Kind::Heat(0.4), "3"), c(Kind::Plain, "0"), c(Kind::Sum(None), "4")]),
            ],
        };
        let b = Board {
            row_name: "設備".into(),
            heads: vec![head(true, &[]), head(false, &["1直", "2直"])],
            rows: vec![row],
            flags: vec![],
            meta: String::new(),
            align: String::new(),
            thin: false,
            ncolor: None,
        };
        let rows: Vec<&Row> = b.rows.iter().collect();
        let f = Fit { k: 1, fs: 15., pv: 5., ph: 8., per: 1, cuts: vec![1], hidden: 0 };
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
        // 数の列は、字の長い見出しがあっても同じ幅
        let mut l = b.clone();
        l.heads[1].cols[1] = "直の外".into();
        let even = widths(&l, &rows, &f, 520., &m);
        assert_eq!((even.stage, even.groups[1][0]), (1, even.groups[1][1]));
        // もっと狭い: 字は 11.5・余白 3。入らなくても 2 のまま
        let tiny = widths(&b, &rows, &f, 200., &m);
        assert_eq!((tiny.stage, tiny.fs, tiny.ph), (2, 11.5, 3.));
        // 高さに合わせて 11 にした表は、大きく戻さない
        assert_eq!(widths(&b, &rows, &Fit { fs: 11., ..f.clone() }, 200., &m).fs, 11.);
    }
}
