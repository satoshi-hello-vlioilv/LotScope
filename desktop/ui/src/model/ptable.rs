//! 表だけの形（visual none。今の画面の dashboard-panels.js の table・fitCols・fitRows・withOther と、lotlist-pivot-charts.js の
//! buildModel・tableHtml）。見出し・行・セルの字と明細の鍵、入る字の大きさ、出さない列と行の数をここで決め、描く側（view::ptable）は並べるだけ。
//! 入らない列・行は出さずに数を下に言う（日付は新しい方を残す）。総計は、出さなかった列・行も入れた全部の計。

use super::panel::{arr, is_time_dim, label, meas_fmt, num_of, s};
use super::screen::Measure;
use super::slice::truthy;
use super::{fmt, series};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;

/// 行・列の葉の種類（全体・データ・小計・総計・その他）。
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Kind {
    All,
    Data,
    Sub,
    Grand,
    Other,
}

/// 見出しのセルの種類（角・列の段・小計・総計・値の名前）。色はこれで決まる。
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum HeadKind {
    Corner,
    Col,
    Sub,
    Grand,
    Meas,
}

/// 見出しのセル 1 つ。x・w は表の左からの位置と幅、y・h は上からの位置と高さ（px）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Head {
    pub kind: HeadKind,
    pub text: String,
    /// 角の 2 段目（列の段の名前 →）
    pub small: String,
    /// 1 列だけの見出し（数と同じ寄せにする。何列かにまたがる見出しは中央）
    pub one: bool,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// 行の見出し 1 つ（上の段は同じ頭を縦にまとめる: 字は始めの行だけ・下の線は終わりの行だけ）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Name {
    pub text: String,
    pub w: f32,
    pub end: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cell {
    pub text: String,
    /// 書式コードの色（[赤] など）
    pub color: Option<u32>,
    /// 明細の鍵（空の値には無い）
    pub dr: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    pub kind: Kind,
    pub names: Vec<Name>,
    pub cells: Vec<Cell>,
    pub h: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Table {
    pub fs: f32,
    pub pv: f32,
    pub ph: f32,
    pub heads: Vec<Head>,
    pub head_h: f32,
    pub rows: Vec<Row>,
    /// 値の列ごとの幅と種類（小計・総計の列は地の色が違う）
    pub cols: Vec<(f32, Kind)>,
    /// 書式の配置（left・center・right）・太字を外すか・数の字の色
    pub align: String,
    pub plain: bool,
    pub ncolor: Option<u32>,
    /// 行が無いときの字（当たる行が無い・高さが足りない）
    pub empty: &'static str,
}

impl Table {
    fn empty(why: &'static str) -> Self {
        let (heads, rows, cols) = (vec![], vec![], vec![]);
        Table { fs: 12.5, pv: 0., ph: 0., heads, head_h: 0., rows, cols, align: String::new(), plain: false, ncolor: None, empty: why }
    }
}

/// 葉（種類と段ごとの鍵）。その他は切った行の鍵を持つ。
#[derive(Clone, Debug, PartialEq)]
struct Leaf {
    kind: Kind,
    path: Vec<String>,
}

/// 字の大きさの候補（大きい順）。書式の字の大きさ（nsize）で始まりを替える（今の画面の TBL_FS・TBL_FROM）。
pub fn sizes(fm: &Value) -> &'static [f32] {
    const ALL: [f32; 8] = [19., 17., 15., 14., 13., 12., 11.5, 11.];
    match s(fm, "nsize") {
        "s" => &ALL[5..],
        "l" => &ALL[1..],
        "xl" => &ALL,
        _ => &ALL[2..],
    }
}

/// 字の大きさ → 行の上下の余白の始まりと、横の余白（shrink）。
pub fn pads(fs: f32) -> (f32, f32) {
    let pv = match fs {
        f if f >= 14. => 5.,
        f if f >= 13. => 4.,
        f if f >= 12. => 3.,
        _ => 2.,
    };
    (pv, if fs >= 13. { 8. } else { 6. })
}

/// 余った高さを行の上下に配った余白（空きが行の数 × 2 を超えるときだけ・足すのは 14 まで）。
pub fn grown(pv: f32, spare: f32, trs: usize) -> Option<f32> {
    let n = trs.max(1) as f32;
    (spare > n * 2.).then(|| pv + (spare / n / 2.).floor().min(14.))
}

/// 段の名前（dimName）。
pub(super) fn dim_name(x: &Value, p: &Value) -> String {
    let part = s(x, "part");
    let word = |k: &str| {
        let n = match k {
            "date" => "年月日",
            "ym" => "年月",
            "year" => "年",
            "month" => "月",
            "weekday" => "曜日",
            "hour" => "時",
            "bin" => "区間",
            k => k,
        };
        if k.is_empty() {
            String::new()
        } else {
            format!("（{n}）")
        }
    };
    match s(x, "column") {
        "@equip" => "設備".into(),
        "@egroup" if part.is_empty() || part == "@panel" => "設備グループ".into(),
        "@egroup" => format!("設備グループ（{part}）"),
        "@shift" => "直".into(),
        "@workday" => format!("作業日（{}）{}", if s(p, "basis") == "cal" { "太陽暦" } else { "現場歴" }, word(part)),
        c => format!("{c}{}", word(part)),
    }
}

/// 当たる行が無いときの字。
pub const EMPTY: &str = "当たる行がありません（条件・期間を見直してください）";

/// 見出しと 1 行（と総計）も入らない低いパネルの字（見出しだけを見せない）。
pub const TOO_LOW: &str = "高さが足りず、表が入りません（パネルを高くすると出ます）";

/// 葉の並びに小計・総計を入れる（buildModel の leaves）。
fn with_sums(paths: Vec<Vec<String>>, n: usize, sub: bool, month: bool, grand: bool) -> Vec<Leaf> {
    if n == 0 {
        return vec![Leaf { kind: Kind::All, path: vec![] }];
    }
    let mut out = Vec::new();
    for (k, p) in paths.iter().enumerate() {
        out.push(Leaf { kind: Kind::Data, path: p.clone() });
        let top = if sub {
            n - 1
        } else if month {
            1
        } else {
            0
        };
        for lv in (1..=top).rev() {
            if paths.get(k + 1).is_none_or(|q| q[..lv] != p[..lv]) {
                out.push(Leaf { kind: Kind::Sub, path: p[..lv].to_vec() });
            }
        }
    }
    if grand {
        out.push(Leaf { kind: Kind::Grand, path: vec![] });
    }
    out
}

/// 表の全部（切る前）: 行・列の葉と、値を引く口。
struct Full<'a> {
    p: &'a Value,
    d: &'a Value,
    nr: usize,
    nc: usize,
    rows: Vec<Leaf>,
    cols: Vec<Leaf>,
    /// 上位 N で切った行（その他にまとめた行）と、残した行
    cut: Vec<Vec<String>>,
    kept: Vec<Vec<String>>,
    cells: HashMap<(Vec<&'a str>, Vec<&'a str>), &'a [Value]>,
    /// 値ごとの、表でそろえる小数の桁（autoDigits）
    auto: Vec<Option<usize>>,
    add: Vec<bool>,
}

fn keys(v: &Value) -> Vec<&str> {
    arr(v).iter().map(|k| k.as_str().unwrap_or("")).collect()
}

impl<'a> Full<'a> {
    fn new(p: &'a Value, d: &'a Value) -> Self {
        let (rd, cd, ms) = (arr(&d["dims"]["rows"]), arr(&d["dims"]["cols"]), arr(&d["measures"]));
        let (sub, grand) = (truthy(&p["body"]["sub"]), truthy(&p["body"]["grand"]));
        let mut f = Full {
            p,
            d,
            nr: rd.len(),
            nc: cd.len(),
            rows: with_sums(series::row_leaves(d), rd.len(), sub, super::trend::day_at(d) == 1, grand),
            cols: with_sums(series::col_leaves(d), cd.len(), sub, false, grand),
            cut: vec![],
            kept: vec![],
            cells: arr(&d["cells"]).iter().map(|x| ((keys(&x["r"]), keys(&x["c"])), arr(&x["v"]))).collect(),
            auto: vec![],
            add: ms.iter().map(|m| series::ADDITIVE.contains(&s(m, "agg")) && !truthy(&m["show"])).collect(),
        };
        f.trim();
        f.auto = (0..ms.len()).map(|j| if ms[j]["dec"].is_null() { f.digits(j) } else { None }).collect();
        f
    }

    fn at(&self, r: &[String], c: &[String], j: usize) -> Option<&'a Value> {
        let k = |p: &[String]| -> Vec<String> { p.to_vec() };
        let (r, c) = (k(r), k(c));
        let key = (r.iter().map(String::as_str).collect::<Vec<_>>(), c.iter().map(String::as_str).collect::<Vec<_>>());
        self.cells.get(&key).and_then(|v| v.get(j)).filter(|v| !v.is_null())
    }

    /// 並べ替え・上位 N（trimRows・withOther）。小計のある表は並びのまま。
    fn trim(&mut self) {
        if self.rows.iter().any(|r| r.kind == Kind::Sub) {
            return;
        }
        let (mut data, rest): (Vec<Leaf>, Vec<Leaf>) = std::mem::take(&mut self.rows).into_iter().partition(|r| r.kind == Kind::Data);
        let j = (self.p["body"]["chartAt"].as_u64().unwrap_or(0) as usize).min(self.add.len().saturating_sub(1));
        let val = |r: &Leaf| num_of(self.at(&r.path, &[], j)).unwrap_or(0.);
        match s(self.p, "sort") {
            "desc" => data.sort_by(|a, b| val(b).total_cmp(&val(a))),
            "asc" => data.sort_by(|a, b| val(a).total_cmp(&val(b))),
            _ => {}
        }
        let top = self.p["top"].as_u64().filter(|t| *t > 0).map_or(usize::MAX, |t| t as usize);
        if data.len() > top {
            self.cut = data.split_off(top).into_iter().map(|r| r.path).collect();
            self.kept = data.iter().map(|r| r.path.clone()).collect();
            data.push(Leaf { kind: Kind::Other, path: vec![] });
        }
        data.extend(rest);
        self.rows = data;
    }

    /// セルの値（withOther の value: 上位 N で切った表では、足し上げる値のその他・総計を表の行の足し上げにする）。
    fn value(&self, r: &Leaf, c: &Leaf, j: usize) -> Value {
        let sum = |rows: &mut dyn Iterator<Item = &Vec<String>>| json!(rows.filter_map(|p| num_of(self.at(p, &c.path, j))).sum::<f64>());
        let add = self.add.get(j).copied().unwrap_or(false);
        match r.kind {
            Kind::Other if add => sum(&mut self.cut.iter()),
            Kind::Other => Value::Null,
            Kind::Grand if add && !self.cut.is_empty() => sum(&mut self.kept.iter().chain(&self.cut)),
            _ => self.at(&r.path, &c.path, j).cloned().unwrap_or(Value::Null),
        }
    }

    /// 表でそろえる小数の桁（autoDigits: 整数だけなら None・いちばん大きい数が 1,000 以上なら 1・1 以上なら 2・ほかは 3）。
    fn digits(&self, j: usize) -> Option<usize> {
        let (mut top, mut frac) = (0f64, false);
        for r in &self.rows {
            for c in &self.cols {
                if let Some(v) = self.value(r, c, j).as_f64().filter(|v| v.is_finite()) {
                    top = top.max(v.abs());
                    frac |= v.fract() != 0.;
                }
            }
        }
        frac.then_some(match top {
            t if t >= 1000. => 1,
            t if t >= 1. => 2,
            _ => 3,
        })
    }

    fn row_label(&self, lv: usize, k: &str) -> String {
        label(self.d, lv, k)
    }

    fn col_label(&self, lv: usize, k: &str) -> String {
        label(self.d, self.nr + lv, k)
    }

    fn key(&self, r: &Leaf, c: &Leaf, j: usize) -> String {
        let t = |v: &Value| v.to_string();
        let (rk, ck) = (t(&json!(r.path)), t(&json!(c.path)));
        match r.kind {
            Kind::Other => format!("{{\"r\":[],\"c\":{ck},\"m\":{j},\"keep\":{}}}", t(&json!(self.kept))),
            _ => format!("{{\"r\":{rk},\"c\":{ck},\"m\":{j}}}"),
        }
    }

    fn cell(&self, r: &Leaf, c: &Leaf, j: usize) -> Cell {
        let v = self.value(r, c, j);
        if v.is_null() {
            return Cell { text: "–".into(), color: None, dr: None };
        }
        let fm = meas_fmt(&self.p["fmt"], &self.d["measures"][j]);
        let (text, color) = match v.as_f64() {
            Some(n) => (fm.text_auto(n, self.auto[j]), fm.color(n)),
            None => (v.as_str().map_or_else(|| v.to_string(), str::to_string), None),
        };
        Cell { text, color, dr: Some(self.key(r, c, j)) }
    }

    /// 行の見出しの字（上の段から。1 つにまとめる行〈小計・総計・その他・全体〉は 1 つ）。
    fn names(&self, r: &Leaf) -> Vec<String> {
        match r.kind {
            Kind::Grand => vec!["総計".into()],
            Kind::Other => vec![format!("その他（{} 行）", self.cut.len())],
            Kind::Sub => vec![format!("{} 小計", series::leaf_name(self.d, &r.path, 0))],
            Kind::All => vec!["（全体）".into()],
            Kind::Data => r.path.iter().enumerate().map(|(i, k)| self.row_label(i, k)).collect(),
        }
    }
}

/// 出す列と値（列の段が無い表は、値の列を減らす）。
struct Shown {
    cols: Vec<Leaf>,
    m: usize,
}

impl Full<'_> {
    /// 列を k 個だけ出す形（fitCols の cut）。None なら全部。
    fn shown(&self, k: Option<usize>, old: bool) -> Shown {
        let m = self.add.len();
        let Some(k) = k else { return Shown { cols: self.cols.clone(), m } };
        if self.nc == 0 {
            return Shown { cols: self.cols.clone(), m: k };
        }
        let data: Vec<&Leaf> = self.cols.iter().filter(|c| c.kind == Kind::Data).collect();
        let keep = if old { &data[data.len() - k..] } else { &data[..k] };
        let on = |c: &Leaf| match c.kind {
            Kind::Data => keep.contains(&c),
            Kind::Sub => keep.iter().any(|x| x.path.starts_with(&c.path)),
            _ => true,
        };
        Shown { cols: self.cols.iter().filter(|c| on(c)).cloned().collect(), m }
    }
}

/// 見出しのセル（置き場は葉の番号と段）。
struct HeadCell {
    kind: HeadKind,
    text: String,
    small: String,
    /// 始まりの列（値の列の番号）と数・始まりの段と数。角は列の番号を使わない
    at: usize,
    n: usize,
    row: usize,
    rows: usize,
}

fn heads(f: &Full, sh: &Shown) -> (Vec<HeadCell>, usize) {
    let (d, m) = (f.d, sh.m);
    let meas_row = m > 1 || f.nc == 0;
    let nrows = f.nc + usize::from(meas_row);
    let join = |k: &str| arr(&d["dims"][k]).iter().map(|x| dim_name(x, f.p)).collect::<Vec<_>>().join(" ＞ ");
    let small = if f.nc > 0 { format!("{} →", join("cols")) } else { String::new() };
    let mut out = vec![HeadCell { kind: HeadKind::Corner, text: join("rows"), small, at: 0, n: 0, row: 0, rows: nrows }];
    for lv in 0..f.nc {
        let mut i = 0;
        while i < sh.cols.len() {
            let c = &sh.cols[i];
            let cell = |kind, text, n, rows| HeadCell { kind, text, small: String::new(), at: i * m, n: n * m, row: lv, rows };
            if c.kind == Kind::Grand {
                if lv == 0 {
                    out.push(cell(HeadKind::Grand, "総計".into(), 1, f.nc));
                }
                i += 1;
                continue;
            }
            if c.kind == Kind::Sub && c.path.len() <= lv {
                if c.path.len() == lv {
                    out.push(cell(HeadKind::Sub, format!("{} 小計", f.col_label(lv - 1, &c.path[lv - 1])), 1, f.nc - lv));
                }
                i += 1;
                continue;
            }
            let n =
                sh.cols[i..].iter().take_while(|x| x.kind != Kind::Grand && x.path.len() > lv && x.path[..=lv] == c.path[..=lv]).count();
            out.push(cell(HeadKind::Col, f.col_label(lv, &c.path[lv]), n, 1));
            i += n;
        }
    }
    if meas_row {
        for i in 0..sh.cols.len() {
            for (j, x) in arr(&d["measures"]).iter().take(m).enumerate() {
                let text =
                    if !x["role"].is_null() && !s(x, "name").is_empty() { s(x, "name").to_string() } else { super::compose::meas_head(x) };
                out.push(HeadCell { kind: HeadKind::Meas, text, small: String::new(), at: i * m + j, n: 1, row: f.nc, rows: 1 });
            }
        }
    }
    (out, nrows)
}

const LINE: f32 = 1.4;
/// 値の名前の段の字・角の 2 段目の字（lotlist-pivot.css の .pv-mh・.pv-corner small）。
pub const MEAS_FS: f32 = 12.;
pub const SMALL_FS: f32 = 11.;

fn lines(t: &str) -> f32 {
    t.lines().count().max(1) as f32
}

/// 見出しの段ごとの高さ（角が高ければ、足りない分を段の高さの比で配る）。
fn head_rows(hc: &[HeadCell], nrows: usize, fs: f32, pv: f32) -> Vec<f32> {
    let mut hs = vec![0f32; nrows];
    for c in hc.iter().filter(|c| c.kind != HeadKind::Corner && c.rows == 1) {
        let z = if c.kind == HeadKind::Meas { MEAS_FS } else { fs };
        hs[c.row] = hs[c.row].max(z * LINE * lines(&c.text) + 2. * pv + 1.);
    }
    let line = |t: &str, z: f32| if t.is_empty() { 0. } else { z * LINE };
    let need = line(&hc[0].text, fs) + line(&hc[0].small, SMALL_FS) + 2. * pv + 1.;
    let sum: f32 = hs.iter().sum();
    if need > sum {
        let n = nrows as f32;
        hs.iter_mut().for_each(|h| *h = if sum > 0. { *h * need / sum } else { need / n });
    }
    hs
}

fn row_h(kind: Kind, names: &[String], fs: f32, pv: f32) -> f32 {
    let extra = match kind {
        Kind::Grand => 2.,
        Kind::Other => 1.,
        _ => 0.,
    };
    fs * LINE * names.iter().map(|n| lines(n)).fold(1., f32::max) + 2. * pv + 1. + extra
}

/// 足りない分を、幅の比で配る。
fn widen(ws: &mut [f32], need: f32) {
    let sum: f32 = ws.iter().sum();
    if sum > 0. && need > sum {
        ws.iter_mut().for_each(|w| *w *= need / sum);
    }
}

/// 表の行（描く候補）: 種類・見出しの字・セル。
struct Line {
    leaf: Leaf,
    names: Vec<String>,
    cells: Vec<Cell>,
}

fn text_w(t: &str, fs: f32, bold: bool, measure: Measure) -> f32 {
    t.lines().map(|l| measure(l, fs, bold)).fold(0., f32::max)
}

/// 列の幅（行の見出しの段ごと・値の列ごと）。中身の幅のまま（表の幅へは広げない）。
fn col_widths(f: &Full, hc: &[HeadCell], ls: &[Line], ncol: usize, (fs, ph): (f32, f32), measure: Measure) -> (Vec<f32>, Vec<f32>) {
    let w = |t: &str, z: f32, b: bool| text_w(t, z, b, measure) + 2. * ph + 1.;
    let mut names = vec![2. * ph + 1.; f.nr.max(1)];
    let mut cols = vec![0f32; ncol];
    for l in ls {
        if l.names.len() == names.len() {
            names.iter_mut().zip(&l.names).for_each(|(x, t)| *x = x.max(w(t, fs, true)));
        }
        let bold = matches!(l.leaf.kind, Kind::Sub | Kind::Grand);
        cols.iter_mut().zip(&l.cells).for_each(|(x, c)| *x = x.max(w(&c.text, fs, bold)));
    }
    for l in ls.iter().filter(|l| l.names.len() != f.nr.max(1)) {
        widen(&mut names, w(&l.names[0], fs, true));
    }
    let corner = w(&hc[0].text, fs, true).max(if hc[0].small.is_empty() { 0. } else { w(&hc[0].small, SMALL_FS, false) });
    widen(&mut names, corner);
    // 狭いまとまりから（1 列ずつの見出し → 列をまたぐ見出し）
    let mut hs: Vec<&HeadCell> = hc[1..].iter().collect();
    hs.sort_by_key(|c| c.n);
    for c in hs {
        let z = if c.kind == HeadKind::Meas { MEAS_FS } else { fs };
        let (span, need) = (&mut cols[c.at..c.at + c.n], w(&c.text, z, true));
        if c.n == 1 {
            span[0] = span[0].max(need);
        } else {
            widen(span, need);
        }
    }
    (names, cols)
}

/// 出さなかった列と行の知らせ（restText）。(数・単位・古い方か)
fn rest_text(xs: &[(usize, &str, bool)]) -> String {
    let on: Vec<_> = xs.iter().filter(|x| x.0 > 0).collect();
    if on.is_empty() {
        return String::new();
    }
    let t = on.iter().map(|x| format!("{} {} {}", if x.2 { "古い" } else { "ほか" }, x.0, x.1)).collect::<Vec<_>>().join("・");
    format!("{t}{}（広げると出ます）", if on.iter().any(|x| x.2) { "は省略" } else { "" })
}

/// 表を組む（図と下の知らせ）。
pub fn table(p: &Value, d: &Value, w: f32, h: f32, measure: Measure) -> (Table, String) {
    let f = Full::new(p, d);
    if !f.rows.iter().any(|r| matches!(r.kind, Kind::Data | Kind::All)) {
        return (Table::empty(EMPTY), String::new());
    }
    let (rd, cd) = (arr(&d["dims"]["rows"]), arr(&d["dims"]["cols"]));
    let plain = s(p, "sort").is_empty() && p["top"].as_u64().unwrap_or(0) == 0;
    let old_rows = plain && f.nr == 1 && is_time_dim(&rd[0]);
    let old_cols = f.nc > 0 && is_time_dim(&cd[0]);
    let tail = f.rows.iter().rev().take_while(|r| matches!(r.kind, Kind::Grand | Kind::Other)).count().min(f.rows.len() - 1);
    let body = f.rows.len() - tail;
    // 字を作って測るのは、いちばん小さい字でも見える行だけ（行が何千もある表で重くしない）
    let most = ((h / (11. * LINE + 5.)).ceil() as usize + 1).min(body);
    let pick = |n: usize| -> Vec<usize> { if old_rows { body - n..body } else { 0..n }.chain(body..f.rows.len()).collect() };
    let lines_of = |sh: &Shown, n: usize| -> Vec<Line> {
        let line = |i: usize| {
            let r = &f.rows[i];
            let cells = sh.cols.iter().flat_map(|c| (0..sh.m).map(move |j| (c, j))).map(|(c, j)| f.cell(r, c, j)).collect();
            Line { leaf: r.clone(), names: f.names(r), cells }
        };
        pick(n).into_iter().map(line).collect()
    };
    // 全部の行の高さ（描かない行も入れる）
    let all_h = |hc: &[HeadCell], nrows: usize, fs: f32, pv: f32| {
        let rows: f32 = f.rows.iter().map(|r| row_h(r.kind, &f.names(r), fs, pv)).sum();
        head_rows(hc, nrows, fs, pv).iter().sum::<f32>() + rows
    };
    let fits = |v: f32, max: f32| v.round() <= max + 1.;
    // 字の大きさを選ぶ（shrink）→ (字, 上下の余白, 高さに入ったか)
    let shrink = |hc: &[HeadCell], nrows: usize, ls: &[Line], ncol: usize| -> (f32, f32, bool) {
        for &fs in sizes(&p["fmt"]) {
            let (pv, ph) = pads(fs);
            let tall = all_h(hc, nrows, fs, pv);
            if !fits(tall, h) {
                continue;
            }
            if fs > 12. {
                let (a, b) = col_widths(&f, hc, ls, ncol, (fs, ph), measure);
                if !fits(a.iter().chain(&b).sum(), w) {
                    continue;
                }
            }
            let pv = grown(pv, h - tall.round(), nrows + f.rows.len()).filter(|&g| fits(all_h(hc, nrows, fs, g), h)).unwrap_or(pv);
            return (fs, pv, true);
        }
        (11., 2., false)
    };
    let wide = |sh: &Shown| -> bool {
        let (hc, nrows) = heads(&f, sh);
        let (ls, ncol) = (lines_of(sh, most), sh.cols.len() * sh.m);
        let fs = shrink(&hc, nrows, &ls, ncol).0;
        let (a, b) = col_widths(&f, &hc, &ls, ncol, (fs, pads(fs).1), measure);
        !fits(a.iter().chain(&b).sum(), w)
    };
    let units = if f.nc > 0 { f.cols.iter().filter(|c| c.kind == Kind::Data).count() } else { f.add.len() };
    let mut sh = f.shown(None, old_cols);
    let mut hidden_cols = 0;
    if units > 1 && wide(&sh) {
        let (mut lo, mut hi) = (1, units - 1);
        while lo < hi {
            let k = (lo + hi).div_ceil(2);
            if wide(&f.shown(Some(k), old_cols)) {
                hi = k - 1;
            } else {
                lo = k;
            }
        }
        sh = f.shown(Some(lo), old_cols);
        hidden_cols = units - lo;
    }
    let (hc, nrows) = heads(&f, &sh);
    let ncol = sh.cols.len() * sh.m;
    let (fs, pv, ok) = shrink(&hc, nrows, &lines_of(&sh, most), ncol);
    let hs = head_rows(&hc, nrows, fs, pv);
    let head_h: f32 = hs.iter().sum();
    let mut n = body;
    if !ok {
        n = most;
        let sum = |n: usize| pick(n).iter().map(|&i| row_h(f.rows[i].kind, &f.names(&f.rows[i]), fs, pv)).sum::<f32>();
        while n > 1 && !fits(head_h + sum(n), h) {
            n -= 1;
        }
        if !fits(head_h + sum(n), h) {
            return (Table::empty(TOO_LOW), String::new());
        }
    }
    let ls = lines_of(&sh, n);
    let ph = pads(fs).1;
    let (mut nw, mut cw) = col_widths(&f, &hc, &ls, ncol, (fs, ph), measure);
    // 余った幅は、全部の列へ幅の比で（表は width:100%）
    let total: f32 = nw.iter().chain(&cw).sum();
    if total < w {
        nw.iter_mut().chain(cw.iter_mut()).for_each(|x| *x *= w / total);
    }
    let left: f32 = nw.iter().sum();
    let x_of = |i: usize| left + cw[..i].iter().sum::<f32>();
    let head = |c: HeadCell| {
        let (x, cwid) = if c.kind == HeadKind::Corner { (0., left) } else { (x_of(c.at), cw[c.at..c.at + c.n].iter().sum()) };
        let (y, ch) = (hs[..c.row].iter().sum(), hs[c.row..c.row + c.rows].iter().sum());
        Head { kind: c.kind, one: c.n == 1 && c.kind != HeadKind::Corner, text: c.text, small: c.small, x, y, w: cwid, h: ch }
    };
    let rows = (0..ls.len())
        .map(|i| {
            let l = &ls[i];
            let names = if l.leaf.kind != Kind::Data {
                vec![Name { text: l.names[0].clone(), w: left, end: true }]
            } else {
                let same =
                    |o: Option<&Line>, lv: usize| o.is_some_and(|o| o.leaf.kind == Kind::Data && o.leaf.path[..=lv] == l.leaf.path[..=lv]);
                let up = i.checked_sub(1).and_then(|k| ls.get(k));
                let name = |(lv, t): (usize, &String)| Name {
                    text: if same(up, lv) { String::new() } else { t.clone() },
                    w: nw[lv],
                    end: !same(ls.get(i + 1), lv),
                };
                l.names.iter().enumerate().map(name).collect()
            };
            Row { kind: l.leaf.kind, names, cells: l.cells.clone(), h: row_h(l.leaf.kind, &l.names, fs, pv) }
        })
        .collect();
    let cols = sh.cols.iter().flat_map(|c| (0..sh.m).map(|_| c.kind)).enumerate().map(|(i, k)| (cw[i], k)).collect();
    let fm = &p["fmt"];
    let t = Table {
        fs,
        pv,
        ph,
        heads: hc.into_iter().map(head).collect(),
        head_h,
        rows,
        cols,
        align: s(fm, "align").to_string(),
        plain: s(fm, "bold") == "off",
        ncolor: super::look::hex_of(&fm["ncolor"]),
        empty: "",
    };
    // 総計の列の計算（不良率など）が、そろう期間だけの計のとき: 使った数と期間を言う
    let sums = if super::slice::truthy(&p["link"]) && super::slice::truthy(&p["body"]["grand"]) {
        super::link::spans(d, &super::fmt::num)
    } else {
        Vec::new()
    };
    let sums = sums.into_iter().map(|(name, sum, short)| format!("総計の{name}＝{sum}（{short}）"));
    let rest = rest_text(&[(hidden_cols, "列", old_cols), (body - n, "行", old_rows)]);
    (t, sums.chain((!rest.is_empty()).then_some(rest)).collect::<Vec<_>>().join("・"))
}

/// 表の値をタブ区切りに（今の画面の tableTsv）: 出さなかった列・行も全部。列をまたぐ見出しは始めの列だけに書き、縦にまとめた行の見出しは
/// 行ごとに書く（Excel でそのまま絞れる・列がずれない）。
pub fn tsv(p: &Value, d: &Value) -> String {
    let f = Full::new(p, d);
    let sh = f.shown(None, false);
    let (hc, nrows) = heads(&f, &sh);
    let nn = f.nr.max(1);
    let one = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut grid = vec![vec![String::new(); nn + sh.cols.len() * sh.m]; nrows];
    for c in &hc {
        let at = if c.kind == HeadKind::Corner { 0 } else { nn + c.at };
        grid[c.row][at] = one(&format!("{} {}", c.text, c.small));
    }
    for r in &f.rows {
        let mut names = f.names(r);
        names.resize(nn, String::new());
        let cells = sh.cols.iter().flat_map(|c| (0..sh.m).map(move |j| (c, j))).map(|(c, j)| f.cell(r, c, j).text);
        grid.push(names.iter().map(|t| one(t)).chain(cells).collect());
    }
    grid.iter().map(|r| r.join("\t")).collect::<Vec<_>>().join("\r\n")
}

/// コピーする字（設備ごとに並べた表は、設備の名前の行と表を順に。間は 1 行空ける）。
pub fn copy(p: &Value, d: &Value) -> String {
    let one = |a: &Value| tsv(p, partial_mark(a, "\n").as_ref().unwrap_or(a));
    match d["facets"].as_array() {
        Some(fs) => fs.iter().map(|f| format!("{}\r\n{}", s(f, "name"), one(&f["answer"]))).collect::<Vec<_>>().join("\r\n\r\n"),
        None => one(d),
    }
}

/// 途中の月（今の画面の partialMark）: 終わりまで数えていない月の札に「途中（10/1〜10/2）」を添えた答え。無ければ None。
/// sep … 札との間（表は 2 行・図の字は空白で 1 行）。
pub fn partial_mark(d: &Value, sep: &str) -> Option<Value> {
    let pt = d["bases"]["partial"].as_object().filter(|m| !m.is_empty())?;
    let mut d2 = d.clone();
    for (i, ks) in pt {
        let i: usize = i.parse().ok()?;
        for (k, r) in ks.as_object()? {
            let Some(l) = d["labels"][i][k].as_str() else { continue };
            d2["labels"][i][k] = json!(format!("{l}{sep}途中（{}〜{}）", fmt::md(r[0].as_str()?), fmt::md(r[1].as_str()?)));
        }
    }
    Some(d2)
}

#[cfg(test)]
mod tests {
    use super::super::screen::estimate;
    use super::*;

    /// 行 r（鍵）× 列 c（鍵）の足し上げた数の答え（葉・行の計・列の計・総計）。数は f(行の番号, 列の番号)。
    fn ans(rows: Value, cols: Value, rk: &[Vec<String>], ck: &[Vec<String>], f: impl Fn(usize, usize) -> f64) -> Value {
        let (nr, nc) = (arr(&rows).len(), arr(&cols).len());
        let mut cells = Vec::new();
        let mut put = |r: &[String], c: &[String], v: f64| cells.push(json!({"r": r, "c": c, "v": [v]}));
        let sum = |a: usize, r: &[String], b: usize, c: &[String]| -> f64 {
            let (ri, ci) = (rk.iter().enumerate(), || ck.iter().enumerate());
            ri.filter(|(_, x)| x[..a] == r[..a])
                .flat_map(|(i, _)| ci().filter(|(_, y)| y[..b] == c[..b]).map(move |(j, _)| (i, j)))
                .map(|(i, j)| f(i, j))
                .sum()
        };
        for a in 0..=nr {
            let mut rs: Vec<Vec<String>> = rk.iter().map(|x| x[..a].to_vec()).collect();
            rs.dedup();
            for b in 0..=nc {
                let mut cs: Vec<Vec<String>> = ck.iter().map(|x| x[..b].to_vec()).collect();
                cs.dedup();
                for r in &rs {
                    cs.iter().for_each(|c| put(r, c, sum(a, r, b, c)));
                }
            }
        }
        let order = |ks: &[Vec<String>], i: usize| {
            let mut o: Vec<String> = ks.iter().map(|x| x[i].clone()).collect();
            o.sort();
            o.dedup();
            o
        };
        let orders: Vec<_> = (0..nr).map(|i| order(rk, i)).chain((0..nc).map(|i| order(ck, i))).collect();
        json!({"dims": {"rows": rows, "cols": cols}, "measures": [{"agg": "lots"}], "cells": cells, "orders": orders, "labels": vec![json!({}); nr + nc]})
    }

    fn ks(xs: &[&str]) -> Vec<Vec<String>> {
        xs.iter().map(|x| x.split('/').map(String::from).collect()).collect()
    }

    fn days(n: usize) -> Vec<Vec<String>> {
        (1..=n).map(|i| vec![format!("2026-09-{i:02}")]).collect()
    }

    fn texts(t: &Table) -> Vec<String> {
        t.rows
            .iter()
            .map(|r| r.names.iter().map(|n| n.text.clone()).chain(r.cells.iter().map(|c| c.text.clone())).collect::<Vec<_>>().join("|"))
            .collect()
    }

    #[test]
    fn grouped_rows_with_subtotals() {
        let d = ans(json!([{"column": "甲"}, {"column": "乙"}]), json!([]), &ks(&["A/x", "A/y", "B/x"]), &[vec![]], |i, _| i as f64 + 1.);
        let (t, note) = table(&json!({"body": {"sub": true, "grand": true}}), &d, 400., 300., &estimate);
        assert_eq!(texts(&t), ["A|x|1", "|y|2", "A 小計|3", "B|x|3", "B 小計|3", "総計|6"]);
        assert_eq!((t.rows[0].names[0].end, t.rows[1].names[0].end), (false, true), "まとめた見出しの下の線は終わりの行だけ");
        assert_eq!(note, "");
        assert_eq!(t.heads.iter().map(|h| h.text.as_str()).collect::<Vec<_>>(), ["甲 ＞ 乙", "ロット数"]);
        let w: f32 = t.rows[0].names.iter().map(|n| n.w).chain(t.cols.iter().map(|c| c.0)).sum();
        assert!((w - 400.).abs() < 0.1, "幅いっぱい {w}");
    }

    #[test]
    fn columns_that_do_not_fit_are_counted_and_new_days_stay() {
        let d = ans(json!([{"column": "@equip"}]), json!([{"column": "@workday"}]), &ks(&["L-1", "L-2"]), &days(20), |_, _| 1.);
        let p = json!({"body": {"grand": true}});
        let (t, note) = table(&p, &d, 560., 200., &estimate);
        let cols: Vec<&str> = t.heads.iter().filter(|h| h.kind == HeadKind::Col).map(|h| h.text.as_str()).collect();
        assert_eq!(cols.last(), Some(&"2026-09-20"), "いちばん新しい日を残す");
        assert_eq!(note, format!("古い {} 列は省略（広げると出ます）", 20 - cols.len()));
        assert_eq!(t.rows[0].cells.last().map(|c| c.text.as_str()), Some("20"), "総計は出さなかった列も入れた計");
        assert!(t.fs >= 12. && t.cols.iter().map(|c| c.0).sum::<f32>() < 560.);
        // 日付でない列は前から・ほか n 列
        let d = ans(
            json!([]),
            json!([{"column": "@equip"}]),
            &[vec![]],
            &ks(&["CR1", "CR2", "DL2", "HOT", "L-1", "L-2", "LS3", "SL1", "TLV"]),
            |_, _| 1.,
        );
        let (t, note) = table(&p, &d, 260., 90., &estimate);
        assert_eq!((t.heads[1].text.as_str(), t.rows[0].names[0].text.as_str()), ("CR1", "（全体）"));
        assert!(note.starts_with("ほか ") && note.ends_with(" 列（広げると出ます）"), "{note}");
    }

    #[test]
    fn rows_that_do_not_fit_keep_the_newest_day_and_the_total() {
        let d = ans(json!([{"column": "@workday"}]), json!([]), &days(30), &[vec![]], |i, _| i as f64);
        let (t, note) = table(&json!({"body": {"grand": true}}), &d, 300., 200., &estimate);
        assert_eq!(t.fs, 11.);
        let names: Vec<&str> = t.rows.iter().map(|r| r.names[0].text.as_str()).collect();
        assert_eq!(names[names.len() - 2..], ["2026-09-30", "総計"]);
        assert_eq!(note, format!("古い {} 行は省略（広げると出ます）", 30 - (names.len() - 1)));
        assert!(t.head_h + t.rows.iter().map(|r| r.h).sum::<f32>() <= 201.5);
        // 並べ替えた表は、並びの下から
        let (t, note) = table(&json!({"sort": "desc", "body": {"grand": true}}), &d, 300., 200., &estimate);
        assert_eq!(t.rows[0].names[0].text, "2026-09-30");
        assert!(note.starts_with("ほか "), "{note}");
    }

    #[test]
    fn top_n_sums_the_rest_and_the_key_keeps_the_shown_rows() {
        let d = ans(json!([{"column": "甲"}]), json!([]), &ks(&["A", "B", "C", "D"]), &[vec![]], |i, _| i as f64 + 1.);
        let (t, _) = table(&json!({"sort": "desc", "top": 2, "body": {"grand": true}}), &d, 400., 300., &estimate);
        assert_eq!(texts(&t), ["D|4", "C|3", "その他（2 行）|3", "総計|10"]);
        assert_eq!(t.rows[2].cells[0].dr.as_deref(), Some(r#"{"r":[],"c":[],"m":0,"keep":[["D"],["C"]]}"#));
        assert_eq!(t.rows[0].cells[0].dr.as_deref(), Some(r#"{"r":["D"],"c":[],"m":0}"#));
    }

    #[test]
    fn decimals_line_up_in_one_table() {
        let d = ans(json!([{"column": "甲"}]), json!([]), &ks(&["A", "B"]), &[vec![]], |i, _| [547.056, 1116.7][i]);
        let (t, _) = table(&json!({}), &d, 400., 300., &estimate);
        assert_eq!(texts(&t), ["A|547.1", "B|1,116.7"]);
    }

    #[test]
    fn copy_has_every_column_and_lines_up() {
        let (rows, cols) = (json!([{"column": "甲"}, {"column": "乙"}]), json!([{"column": "@workday"}]));
        let d = ans(rows, cols, &ks(&["A/x", "A/y"]), &days(3), |_, _| 1.);
        let t = copy(&json!({"body": {"grand": true}}), &d);
        let lines: Vec<&str> = t.split("\r\n").collect();
        assert_eq!(lines[0], "甲 ＞ 乙 作業日（現場歴） →\t\t2026-09-01\t2026-09-02\t2026-09-03\t総計");
        assert_eq!(lines[2], "A\ty\t1\t1\t1\t3", "縦にまとめた見出しも行ごとに書く");
        assert_eq!(lines[3], "総計\t\t2\t2\t2\t6");
        let f = json!({"facets": [{"name": "L-1", "answer": d}, {"name": "L-2", "answer": d}]});
        assert!(copy(&json!({}), &f).contains("\r\n\r\nL-2\r\n甲"));
    }

    #[test]
    fn unfinished_month_is_marked_and_empty_is_said() {
        let mut d = ans(json!([{"column": "@workday", "part": "ym"}]), json!([]), &ks(&["2026-10"]), &[vec![]], |_, _| 1.);
        d["labels"][0] = json!({"2026-10": "2026/10"});
        d["bases"] = json!({"partial": {"0": {"2026-10": ["2026-10-01", "2026-10-02"]}}});
        let d = partial_mark(&d, "\n").unwrap();
        let (t, _) = table(&json!({}), &d, 300., 80., &estimate);
        assert_eq!(t.rows[0].names[0].text, "2026/10\n途中（10/1〜10/2）");
        assert!((t.rows[0].h - (t.fs * 2.8 + 2. * t.pv + 1.)).abs() < 0.01, "2 行の高さ");
        let none = ans(json!([{"column": "甲"}]), json!([]), &[], &[vec![]], |_, _| 0.);
        assert!(table(&json!({}), &none, 300., 200., &estimate).0.rows.is_empty());
    }

    #[test]
    fn corner_without_row_names_is_one_line() {
        let d = ans(json!([]), json!([{"column": "@equip"}]), &[vec![]], &ks(&["CR1", "CR2"]), |_, _| 1.);
        let (t, _) = table(&json!({}), &d, 535., 55., &estimate);
        assert_eq!((t.fs, t.heads[0].text.as_str(), t.heads[0].small.as_str()), (13., "", "設備 →"));
    }

    #[test]
    fn a_panel_too_low_for_one_row_says_so() {
        let d = ans(json!([]), json!([{"column": "@equip"}]), &[vec![]], &ks(&["CR1", "CR2"]), |_, _| 1.);
        let (t, note) = table(&json!({}), &d, 535., 39., &estimate);
        assert_eq!((t.rows.len(), t.empty, note.as_str()), (0, TOO_LOW, ""), "見出しだけを見せない");
        assert_eq!(table(&json!({}), &d, 535., 40., &estimate).0.rows.len(), 1);
    }

    #[test]
    fn size_setting_moves_the_start() {
        let d = ans(json!([{"column": "甲"}]), json!([]), &ks(&["A"]), &[vec![]], |_, _| 1.);
        let fs = |z: &str| table(&json!({"fmt": {"nsize": z}}), &d, 400., 300., &estimate).0.fs;
        assert_eq!((fs("s"), fs(""), fs("l"), fs("xl")), (12., 15., 17., 19.));
    }
}
