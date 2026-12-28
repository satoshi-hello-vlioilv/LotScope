//! 明細の分析（今の画面の dashboard-drill.js。版 3.141.0 の画面いっぱいの窓）の状態と見せる値。
//!
//! 入口はパネルの数の印（今の画面の data-dr: 数字 {r:[],c:[],m}・棒 {r:[行の鍵],c:[列の鍵],m}・合わせた表 {g,r:[行の鍵],c,m}）。
//! 押すと、数を尋ねたときと同じ組み（asked）と印の鍵で POST /api/dashboard/drill に尋ね、窓（頭の帯のパンくず・左の明細の列・
//! 分ける／数える・階層の表・明細の行）を開く。どれも一時的（覚えない・保存しない・組みを変えない）。閉じれば消える。
//! ここは画面の作りを知らない: 押した物 → 状態の変え方（次に何を読むか）と、状態 → 描く物（字・印）を決めるだけ。
//! 読むのは view（view::drill）が、ここで作った問い合わせの中身で行い、答えをここへ返す。

use super::dnd;
use super::fmt;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// 1 回に読む明細の行（PAGE）・行の高さ（ROW_H）・分ける段の上限（MAX_GROUP）・設備の列（PART_COL）・初めての知らせの覚え（HINT_KEY）。
pub const PAGE: usize = 1000;
pub const ROW_H: f32 = 27.;
pub const MAX_GROUP: usize = 4;
pub const PART_COL: &str = "@part";
pub const HINT_KEY: &str = "tpa.drill.hint.v1";
/// 初めて数を押せるパネルを見たときの知らせ（dashboard.js の sayLater）
pub const HINT: &str = "数（表のセル・棒・数字）を押すと、その数の元の行（明細）を一時的に見られます";
/// 日付の列の区切り（値のまま・年・年月・年月日）と数え方
pub const PARTS: [(&str, &str); 4] = [("", "値のまま"), ("y", "年"), ("ym", "年月"), ("ymd", "年月日")];
pub const AGG: [(&str, &str); 4] = [("count", "行の数"), ("lots", "ロット数"), ("sum", "合計"), ("avg", "平均")];

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

pub use super::cell::js_str;

/// 数の印（今の画面の data-dr の字。JSON.stringify と同じ並び: 合わせた表は g が先）。
pub fn key(g: Option<usize>, r: &[Value], c: &[Value], m: usize) -> String {
    let j = |x: &[Value]| serde_json::to_string(x).unwrap_or_else(|_| "[]".into());
    match g {
        Some(g) => format!("{{\"g\":{g},\"r\":{},\"c\":{},\"m\":{m}}}", j(r), j(c)),
        None => format!("{{\"r\":{},\"c\":{},\"m\":{m}}}", j(r), j(c)),
    }
}

/// 鍵の並び（文字の鍵）→ 値の並び。
pub fn strs(k: &[String]) -> Vec<Value> {
    k.iter().map(|x| Value::String(x.clone())).collect()
}

/// 右クリックのメニューの「この数の明細を見る（名前）」の名前（今の画面の drName: 表は行の見出しと数・グラフは印の題・数字はその字。
/// 「:」と続く空白は 1 つの空白に、空白はまとめて、28 字まで）。
pub fn menu_name(row_head: &str, text: &str) -> String {
    let t = format!("{}{}", if row_head.is_empty() { String::new() } else { format!("{row_head} ") }, text.trim());
    let mut out = String::new();
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        if c == ':' {
            while chars.peek().is_some_and(|x| x.is_whitespace()) {
                chars.next();
            }
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    let joined = out.split_whitespace().collect::<Vec<_>>().join(" ");
    // slice(0, 28) は UTF-16 の 28 単位まで
    let mut n = 0;
    joined
        .chars()
        .take_while(|c| {
            n += c.len_utf16();
            n <= 28
        })
        .collect()
}

/// 開く物（今の画面の drillFrom が DashDrill.open に渡す物）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Spec {
    pub panel_id: String,
    pub title: String,
    /// 数を尋ねたときの組み（asked）
    pub panel: Value,
    /// {r, c, m, keep?, rs?/avg?/span?, g?(合わせた表), side?(別のデータと合わせた答え)}
    pub drill: Value,
    /// 印の字（押した数を窓の外で橙に囲む）
    pub dr: String,
    pub shown: Option<f64>,
    pub shown_text: String,
    pub src_name: String,
}

/// 印から開く物を作る（drillFrom）。panel: 組んだパネル・asked: 数を尋ねた組み・text: 押した数の字（数字は単位まで・棒は題）・
/// sources: データの一覧（/api/dashboard/sources の items）・
/// measures: 答えの値の並び（別のデータと合わせた答えの、値の側）。
pub fn spec(panel: &Value, asked: &Value, dr: &str, text: &str, title: &str, sources: &[Value], measures: &Value) -> Option<Spec> {
    let k: Value = serde_json::from_str(dr).ok()?;
    let mut drill = json!({"r": k.get("r").cloned().unwrap_or(json!([])), "c": k.get("c").cloned().unwrap_or(json!([])), "m": k["m"].as_i64().unwrap_or(0)});
    if !k["keep"].is_null() {
        drill["keep"] = k["keep"].clone();
    }
    if !k["rs"].is_null() {
        drill["rs"] = k["rs"].clone();
        drill["avg"] = json!(k["avg"].as_f64().filter(|a| *a != 0.).unwrap_or(1.));
        drill["span"] = json!(k["span"].as_str().unwrap_or(""));
    }
    let board = s(panel, "visual") == "board";
    if board {
        drill["g"] = json!(k["g"].as_i64().unwrap_or(0));
    }
    if !asked["link"].is_null() && asked["link"] != json!(false) {
        // 値が持つ側の番号（計算〈不良率など〉は式で先に書いたデータの側。差・達成率は側の外）
        let m = drill["m"].clone();
        let side = &measures[m.as_u64().unwrap_or(0) as usize]["side"];
        drill["side"] = if side.is_null() { m } else { side.clone() };
    }
    // 見せた数（数字の字から数と「.」「,」「-」だけ・「,」を外す）。k.v があればそれ
    let digits: String = text.chars().filter(|c| c.is_ascii_digit() || ".,-".contains(*c)).filter(|c| *c != ',').collect();
    let shown = k["v"].as_f64().or_else(|| if digits.is_empty() { None } else { digits.parse().ok() });
    let shown_text = match k["v"].as_f64() {
        Some(v) => fmt::num((v * 100.).round() / 100.),
        None => text.trim().chars().take(12).collect(),
    };
    let src_key = if board {
        let g = drill["g"].as_u64().unwrap_or(0) as usize;
        s(&panel["groups"][g], "source").to_string()
    } else {
        s(panel, "source").to_string()
    };
    let src_name = sources.iter().find(|x| s(x, "key") == src_key).map(|x| s(x, "name").to_string()).unwrap_or_default();
    Some(Spec {
        panel_id: s(panel, "id").to_string(),
        title: title.to_string(),
        // 設備ごとに並べた図の数は、その設備だけの明細を開く
        panel: super::facet::only(asked, k["f"].as_str()),
        drill,
        dr: dr.to_string(),
        shown,
        shown_text,
        src_name,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Level {
    pub column: String,
    pub part: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Val {
    pub agg: String,
    pub column: String,
}

impl Default for Val {
    fn default() -> Self {
        Self { agg: "count".into(), column: String::new() }
    }
}

/// パンくずの 1 つの絞り（列・区切り・値・段の名前・その節の行の数）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Step {
    pub column: String,
    pub part: String,
    pub value: Value,
    pub name: String,
    pub n: Option<f64>,
}

/// 「この中で分析」の前の段（戻ると、この形に戻す）。
#[derive(Clone, Debug, PartialEq)]
pub struct Hist {
    pub path: Vec<Step>,
    pub group: Vec<Level>,
    pub open: BTreeSet<String>,
}

/// 明細の行の面（読んだ答え・行・並べ替え・送った所）。
#[derive(Clone, Debug, Default)]
pub struct Rows {
    pub ans: Option<Value>,
    pub rows: Vec<Value>,
    pub loading: bool,
    pub err: String,
    pub sort: String,
    pub desc: bool,
    /// 横に送った幅（px）と縦に送った高さ（px）
    pub sx: f32,
    pub sy: f32,
    pub ask: u64,
}

/// 列の形（読んだ行から見る: 日付・数・種類の数・値のある行の数）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ColMeta {
    pub date: bool,
    pub numeric: bool,
    pub kinds: usize,
    pub filled: usize,
}

/// 次に読む物。
#[derive(Clone, Debug, PartialEq)]
pub enum Load {
    None,
    /// いまの段（階層と、選んだ節が無ければ行も）
    Main,
    /// 明細の行（offset から）
    Rows(usize),
}

/// Esc の動き（選んだ節を外す → 1 つ前の段へ → 閉じる）。
#[derive(Clone, Debug, PartialEq)]
pub enum Esc {
    Unselect,
    Back,
    Close,
}

#[derive(Clone, Debug)]
pub struct State {
    pub spec: Spec,
    pub path: Vec<Step>,
    pub hist: Vec<Hist>,
    pub group: Vec<Level>,
    pub val: Val,
    pub meta: Option<Vec<(String, ColMeta)>>,
    pub ans: Option<Value>,
    pub err: String,
    pub loading: bool,
    pub sel: Option<Vec<Value>>,
    pub open: BTreeSet<String>,
    pub fq: String,
    pub rv: Rows,
    pub root_n: Option<f64>,
    pub root_cell: String,
    pub ask: u64,
}

fn col_name(c: &str) -> String {
    if c == PART_COL {
        "ファイル（設備）".into()
    } else {
        c.to_string()
    }
}

fn part_name(p: &str) -> &'static str {
    PARTS.iter().find(|x| x.0 == p).unwrap_or(&PARTS[0]).1
}

fn level_name(g: &Level) -> String {
    format!("{}{}", col_name(&g.column), if g.part.is_empty() { String::new() } else { format!("（{}）", part_name(&g.part)) })
}

/// 鍵の字（ほかの束は「ほか」・空は「（空）」）。
pub fn key_text(k: &Value) -> String {
    match k {
        Value::Null => "ほか".into(),
        Value::String(t) if t.is_empty() => "（空）".into(),
        x => js_str(x),
    }
}

fn agg_name(a: &str) -> &'static str {
    AGG.iter().find(|x| x.0 == a).map(|x| x.1).unwrap_or(AGG[0].1)
}

fn val_name(v: &Val) -> String {
    if matches!(v.agg.as_str(), "sum" | "avg") && !v.column.is_empty() {
        format!("{}: {}", agg_name(&v.agg), col_name(&v.column))
    } else {
        agg_name(&v.agg).to_string()
    }
}

/// 数の字（無ければ「–」・数は fmt・ほかは字のまま）。
fn num(v: &Value) -> String {
    match v {
        Value::Null => "–".into(),
        Value::Number(n) => fmt::num(n.as_f64().unwrap_or(0.)),
        x => js_str(x),
    }
}

fn count(v: &Value) -> String {
    fmt::num(v.as_f64().unwrap_or(0.))
}

/// 列の形を読んだ行から見る（metaOf）。
pub fn meta_of(a: &Value) -> Vec<(String, ColMeta)> {
    let rows: Vec<&Value> = arr(&a["rows"]).iter().take(600).collect();
    let mut out: Vec<(String, ColMeta)> = Vec::new();
    for (i, c) in arr(&a["columns"]).iter().enumerate() {
        let vs: Vec<&Value> = rows.iter().map(|r| &r[i]).filter(|v| !v.is_null() && v.as_str() != Some("")).collect();
        let n = vs.len().max(1) as f64;
        let date = !vs.is_empty() && vs.iter().filter(|v| is_date(&js_str(v))).count() as f64 / n >= 0.8;
        let numeric =
            !date && !vs.is_empty() && vs.iter().filter(|v| v.is_number() || is_num_text(js_str(v).trim())).count() as f64 / n >= 0.8;
        let kinds = vs.iter().map(|v| js_str(v)).collect::<BTreeSet<_>>().len();
        let m = ColMeta { date, numeric, kinds, filled: vs.len() };
        let name = js_str(c);
        match out.iter_mut().find(|x| x.0 == name) {
            Some(x) => x.1 = m,
            None => out.push((name, m)),
        }
    }
    if a["multi"].as_bool() == Some(true) {
        out.push((PART_COL.into(), ColMeta { date: false, numeric: false, kinds: arr(&a["parts"]).len(), filled: rows.len() }));
    }
    out
}

/// /^\d{4}[-/]\d{1,2}([-/]\d{1,2})?/ の頭
fn is_date(t: &str) -> bool {
    let b = t.as_bytes();
    if b.len() < 6 || !b[..4].iter().all(u8::is_ascii_digit) || !matches!(b[4], b'-' | b'/') {
        return false;
    }
    b[5].is_ascii_digit()
}

/// /^-?[\d,]+(\.\d+)?$/
fn is_num_text(t: &str) -> bool {
    let t = t.strip_prefix('-').unwrap_or(t);
    let (int, frac) = match t.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (t, None),
    };
    !int.is_empty()
        && int.chars().all(|c| c.is_ascii_digit() || c == ',')
        && frac.is_none_or(|f| !f.is_empty() && f.chars().all(|c| c.is_ascii_digit()))
}

impl State {
    pub fn new(spec: Spec) -> Self {
        Self {
            spec,
            path: Vec::new(),
            hist: Vec::new(),
            group: Vec::new(),
            val: Val::default(),
            meta: None,
            ans: None,
            err: String::new(),
            loading: true,
            sel: None,
            open: BTreeSet::new(),
            fq: String::new(),
            rv: Rows { loading: true, ..Rows::default() },
            root_n: None,
            root_cell: String::new(),
            ask: 0,
        }
    }

    fn meta(&self, c: &str) -> Option<&ColMeta> {
        self.meta.as_ref()?.iter().find(|x| x.0 == c).map(|x| &x.1)
    }

    fn numeric_cols(&self) -> Vec<String> {
        self.meta.iter().flatten().filter(|x| x.1.numeric).map(|x| x.0.clone()).collect()
    }

    fn path_conds(&self) -> Vec<Value> {
        self.path.iter().map(|p| json!({"column": p.column, "part": p.part, "value": p.value})).collect()
    }

    fn node_conds(&self, keys: &[Value]) -> Vec<Value> {
        keys.iter()
            .enumerate()
            .filter_map(|(i, k)| self.group.get(i).map(|g| json!({"column": g.column, "part": g.part, "value": k})))
            .collect()
    }

    fn body(&self, path: Vec<Value>, group: &[Level], offset: usize, limit: usize) -> Value {
        let mut d = self.spec.drill.clone();
        d["path"] = Value::Array(path);
        d["group"] = json!(group);
        d["val"] = json!(self.val);
        d["sort"] = json!(self.rv.sort);
        d["desc"] = json!(self.rv.desc);
        d["offset"] = json!(offset);
        d["limit"] = json!(limit);
        json!({"panel": self.spec.panel, "drill": d})
    }

    /// いまの段を読む問い合わせの中身と、その番号（古い答えを捨てる）。
    pub fn begin_main(&mut self) -> (u64, Value) {
        self.ask += 1;
        self.loading = true;
        self.err.clear();
        if self.sel.is_none() {
            self.rv.loading = true;
            self.rv.rows.clear();
            self.rv.sy = 0.;
        }
        (self.ask, self.body(self.path_conds(), &self.group, 0, PAGE))
    }

    /// いまの段の答え → 次に読む物（選んだ節があれば、その節の行）。my が古ければ何もしない。
    pub fn got_main(&mut self, my: u64, r: Result<Value, String>) -> Load {
        if my != self.ask {
            return Load::None;
        }
        match r {
            Ok(d) => {
                if self.meta.is_none() && d["unsupported"].is_null() {
                    self.meta = Some(meta_of(&d));
                }
                if self.sel.is_none() {
                    self.rv.rows = arr(&d["rows"]).to_vec();
                    self.rv.ans = Some(d.clone());
                    self.rv.err.clear();
                    self.rv.loading = false;
                }
                let top = self.hist.is_empty() && self.path.is_empty();
                self.ans = Some(d);
                if top {
                    self.root_n = self.ans.as_ref().and_then(|a| a["total"].as_f64());
                    self.root_cell = self.cell_name();
                }
            }
            Err(e) => {
                if self.sel.is_none() {
                    self.rv.err = e.clone();
                    self.rv.loading = false;
                }
                self.err = e;
            }
        }
        self.loading = false;
        if self.sel.is_some() {
            Load::Rows(0)
        } else {
            Load::None
        }
    }

    /// 明細の行を読む問い合わせの中身と番号（選んだ節があればその節で絞る）。
    pub fn begin_rows(&mut self, offset: usize) -> (u64, Value) {
        self.rv.ask += 1;
        self.rv.loading = true;
        if offset == 0 {
            self.rv.rows.clear();
            self.rv.sy = 0.;
        }
        (self.rv.ask, self.rows_body(offset, PAGE))
    }

    /// いまの段の行を offset から limit 行読む問い合わせの中身。
    pub fn rows_body(&self, offset: usize, limit: usize) -> Value {
        let mut path = self.path_conds();
        if let Some(sel) = &self.sel {
            path.extend(self.node_conds(sel));
        }
        self.body(path, &[], offset, limit)
    }

    /// 書き出せる行の表が出ているか。
    pub fn has_rows(&self) -> bool {
        self.rv.ans.as_ref().is_some_and(|a| a["unsupported"].is_null())
    }

    /// 行の数（読んでいない分も）。
    pub fn total(&self) -> usize {
        self.rv.ans.as_ref().and_then(|a| a["total"].as_u64()).unwrap_or(0) as usize
    }

    /// タブ区切りの字（Excel に貼る）。
    pub fn tsv(&self, rows: &[Value]) -> String {
        let clean = |t: String| t.split(['\t', '\r', '\n']).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
        let text = |v: &Value| if v.is_null() { String::new() } else { clean(js_str(v)) };
        let (cols, _) = columns_of(&self.rv);
        let head = cols.iter().map(|c| clean(c.name.clone())).collect::<Vec<_>>().join("\t");
        let body = rows.iter().map(|r| cols.iter().map(|c| text(&r[c.at])).collect::<Vec<_>>().join("\t"));
        std::iter::once(head).chain(body).collect::<Vec<_>>().join("\n")
    }

    /// Excel のシート（明細・明細の条件）。when は出力した日時。
    pub fn sheets(&self, rows: Vec<Value>, when: String) -> Vec<super::xlsx::Sheet> {
        let (cols, _) = columns_of(&self.rv);
        let n = rows.len();
        let head = cols.iter().map(|c| Value::from(c.name.clone())).collect();
        let body = rows.into_iter().map(|r| cols.iter().map(|c| r[c.at].clone()).collect());
        let a = self.rv.ans.as_ref().unwrap_or(&Value::Null);
        let mut conds: Vec<Vec<Value>> = vec![
            vec!["項目".into(), "値".into()],
            vec!["パネル".into(), self.spec.title.clone().into()],
            vec!["数".into(), self.cell_name().into()],
        ];
        conds.extend(arr(&a["conds"]).iter().map(|c| vec![c["what"].clone(), c["value"].clone()]));
        for c in self.node_conds(self.sel.as_deref().unwrap_or_default()) {
            conds.push(vec![col_name(s(&c, "column")).into(), key_text(&c["value"]).into()]);
        }
        conds.push(vec!["行の数".into(), a["total"].clone()]);
        if n < self.total() {
            conds.push(vec!["出した行".into(), format!("先頭の {n} 行").into()]);
        }
        conds.push(vec!["出力".into(), when.into()]);
        let sheet = |name: &str, rows| super::xlsx::Sheet { name: name.into(), rows, head: true, ..Default::default() };
        vec![sheet("明細", std::iter::once(head).chain(body).collect()), sheet("明細の条件", conds)]
    }

    /// Excel のファイルの名前。
    pub fn file_name(&self, app: &str, stamp: &str) -> String {
        let safe = |t: &str| super::xlsx::cut(&crate::save::safe(t), 40);
        format!("{}_明細_{}_{}_{stamp}.xlsx", safe(app), safe(&self.spec.title), safe(&self.scope_name()))
    }

    pub fn got_rows(&mut self, my: u64, offset: usize, r: Result<Value, String>) {
        if my != self.rv.ask {
            return;
        }
        match r {
            Ok(d) => {
                let rows = arr(&d["rows"]).to_vec();
                if offset > 0 {
                    self.rv.rows.extend(rows);
                } else {
                    self.rv.rows = rows;
                }
                self.rv.ans = Some(d);
                self.rv.err.clear();
            }
            Err(e) => self.rv.err = e,
        }
        self.rv.loading = false;
    }

    /// 続きの行を読むか（見える行の終わりが読んだ行の終わりの 5 行手前まで来た）。
    pub fn need_more(&self, end: usize) -> Option<usize> {
        let total = self.rv.ans.as_ref().and_then(|a| a["total"].as_u64()).unwrap_or(0) as usize;
        (!self.rv.loading && self.rv.ans.is_some() && self.rv.rows.len() < total && end + 5 >= self.rv.rows.len())
            .then_some(self.rv.rows.len())
    }

    /// 分ける段を替える（選んだ節と開いた節を外して読み直す）。
    pub fn set_group(&mut self, g: Vec<Level>) -> Load {
        self.group = g.into_iter().take(MAX_GROUP).collect();
        self.sel = None;
        self.open.clear();
        Load::Main
    }

    /// 段の最後に列を足す（日付の列は年月で）。もう 4 段なら知らせの字を返す。
    pub fn add_level(&mut self, col: &str) -> Result<Load, String> {
        if self.group.iter().any(|g| g.column == col) {
            return Ok(Load::None);
        }
        if self.group.len() >= MAX_GROUP {
            return Err(format!("分けるのは {MAX_GROUP} 段までです（札を外してから置いてください）"));
        }
        let part = if self.meta(col).is_some_and(|m| m.date) { "ym" } else { "" };
        let mut g = self.group.clone();
        g.push(Level { column: col.to_string(), part: part.into() });
        Ok(self.set_group(g))
    }

    /// 札を引いて組み替える枠（分ける＝行・数える＝値の 1 つ。今の画面の DND().attach の lists）。
    pub fn dnd_lists(&self) -> dnd::Lists {
        dnd::Lists {
            rows: self.group.iter().map(|g| json!({"column": g.column, "part": g.part})).collect(),
            cols: Vec::new(),
            vals: vec![json!({"agg": self.val.agg, "column": self.val.column})],
        }
    }

    /// 枠ごとに置ける数（分ける 4 段・列は無い・数える 1 つ）。
    pub fn dnd_max(&self) -> dnd::Max {
        dnd::Max::of(MAX_GROUP, 0, 1)
    }

    /// 列の札を置ける役（数の列は「数える」にも）。
    pub fn dnd_col_roles(&self, col: &str) -> Vec<dnd::Role> {
        if self.meta(col).is_some_and(|m| m.numeric) {
            vec![dnd::Role::Rows, dnd::Role::Vals]
        } else {
            vec![dnd::Role::Rows]
        }
    }

    /// 数えるの札を引けるか（合計・平均の列のときだけ。行の数は動かす物が無い）。
    pub fn dnd_val_on(&self) -> bool {
        matches!(self.val.agg.as_str(), "sum" | "avg")
    }

    /// 列の札を置いたときに足す物（分けるは日付の列なら年月・数えるは合計）。
    pub fn dnd_item(&self, col: &str, role: dnd::Role) -> Value {
        if role == dnd::Role::Vals {
            json!({"agg": "sum", "column": col})
        } else {
            json!({"column": col, "part": if self.meta(col).is_some_and(|m| m.date) { "ym" } else { "" }})
        }
    }

    /// 組み替えた枠を当てる（今の画面の commit: 数えるが空なら行の数）。
    pub fn set_lists(&mut self, l: dnd::Lists) -> Load {
        let v = l.vals.first();
        self.val = match v.map(|v| s(v, "agg")).filter(|a| !a.is_empty()) {
            Some(a) => Val { agg: a.to_string(), column: s(v.unwrap(), "column").to_string() },
            None => Val::default(),
        };
        self.set_group(l.rows.iter().map(|g| Level { column: s(g, "column").to_string(), part: s(g, "part").to_string() }).collect())
    }

    /// 札を引いて放した。→ 次に読む物・知らせ（動かない理由。読み直さないときは Load::None）。
    pub fn dnd_drop(&mut self, src: &dnd::Src, to: Option<dnd::To>, trash: bool) -> (Load, String) {
        let r = dnd::drop(&self.dnd_lists(), src, to, trash, self.dnd_max(), |c, role| self.dnd_item(c, role));
        match r.lists {
            Some(l) => (self.set_lists(l), r.msg),
            None => (Load::None, r.msg),
        }
    }

    pub fn remove_level(&mut self, i: usize) -> Load {
        let mut g = self.group.clone();
        if i < g.len() {
            g.remove(i);
        }
        self.set_group(g)
    }

    pub fn set_part(&mut self, i: usize, part: &str) -> Load {
        let mut g = self.group.clone();
        if let Some(x) = g.get_mut(i) {
            x.part = part.to_string();
        }
        self.set_group(g)
    }

    /// 数え方を替える（合計・平均は数の列〈いまの列が数の列ならそのまま・ほかは最初の数の列〉）。
    pub fn set_agg(&mut self, agg: &str) -> Load {
        let nums = self.numeric_cols();
        self.val = if matches!(agg, "sum" | "avg") {
            let col = if nums.contains(&self.val.column) { self.val.column.clone() } else { nums.first().cloned().unwrap_or_default() };
            Val { agg: agg.into(), column: col }
        } else {
            Val { agg: agg.into(), column: String::new() }
        };
        self.set_group(self.group.clone())
    }

    pub fn set_vcol(&mut self, col: &str) -> Load {
        self.val.column = col.to_string();
        self.set_group(self.group.clone())
    }

    /// 数え方を行の数に戻す（×）。
    pub fn reset_val(&mut self) -> Load {
        self.val = Val::default();
        self.set_group(self.group.clone())
    }

    fn node_at(&self, keys: &[Value]) -> Option<&Value> {
        let mut list = arr(&self.ans.as_ref()?["tree"]["nodes"]);
        let mut n = None;
        for k in keys {
            let x = list.iter().find(|x| x["k"] == *k)?;
            n = Some(x);
            list = arr(&x["kids"]);
        }
        n
    }

    /// 節で絞った明細を新しい段にする（この中で分析: パンくずが 1 つ伸び、残りの段で続けて分ける）。
    pub fn drill_into(&mut self, keys: &[Value]) -> Load {
        if keys.is_empty() || keys.iter().any(Value::is_null) {
            return Load::None;
        }
        let n = self.node_at(keys).and_then(|x| x["n"].as_f64());
        self.hist.push(Hist { path: self.path.clone(), group: self.group.clone(), open: self.open.clone() });
        let last = keys.len() - 1;
        let add: Vec<Step> = keys
            .iter()
            .enumerate()
            .filter_map(|(i, k)| {
                let g = self.group.get(i)?;
                Some(Step {
                    column: g.column.clone(),
                    part: g.part.clone(),
                    value: k.clone(),
                    name: level_name(g),
                    n: if i == last { n } else { None },
                })
            })
            .collect();
        self.path.extend(add);
        self.group = self.group.split_off(keys.len().min(self.group.len()));
        self.sel = None;
        self.open.clear();
        Load::Main
    }

    /// パンくずの i 段目へ戻る（0 はパネルの数）。
    pub fn crumb_go(&mut self, i: usize) -> Load {
        if i >= self.hist.len() {
            return Load::None;
        }
        let h = self.hist[i].clone();
        self.path = h.path;
        self.group = h.group;
        self.open = h.open;
        self.hist.truncate(i);
        self.sel = None;
        Load::Main
    }

    /// 節を選ぶ（もう一度で外す）。外したら段の全部の行に戻す（読まない）。
    pub fn select(&mut self, keys: &[Value]) -> Load {
        if self.sel.as_deref() == Some(keys) {
            self.sel = None;
            self.rv.ans = self.ans.clone();
            self.rv.rows = self.ans.as_ref().map(|a| arr(&a["rows"]).to_vec()).unwrap_or_default();
            self.rv.sy = 0.;
            Load::None
        } else {
            self.sel = Some(keys.to_vec());
            Load::Rows(0)
        }
    }

    pub fn toggle(&mut self, id: &str) {
        if !self.open.remove(id) {
            self.open.insert(id.to_string());
        }
    }

    pub fn open_all(&mut self) {
        fn add(list: &[Value], keys: &[Value], out: &mut BTreeSet<String>) {
            for n in list {
                let mut ks = keys.to_vec();
                ks.push(n["k"].clone());
                if !arr(&n["kids"]).is_empty() {
                    out.insert(serde_json::to_string(&ks).unwrap_or_default());
                    add(arr(&n["kids"]), &ks, out);
                }
            }
        }
        let nodes = self.ans.as_ref().map(|a| arr(&a["tree"]["nodes"]).to_vec()).unwrap_or_default();
        add(&nodes, &[], &mut self.open);
    }

    pub fn sort(&mut self, col: &str) -> Load {
        self.rv.desc = self.rv.sort == col && !self.rv.desc;
        self.rv.sort = col.to_string();
        Load::Rows(0)
    }

    pub fn esc(&self) -> Esc {
        if self.sel.is_some() {
            Esc::Unselect
        } else if !self.hist.is_empty() {
            Esc::Back
        } else {
            Esc::Close
        }
    }

    /// 押した数の名前（パンくずのいちばん上・行の題）。
    pub fn cell_name(&self) -> String {
        let a = self.ans.as_ref().unwrap_or(&Value::Null);
        let cs: Vec<String> = arr(&a["conds"]).iter().filter(|c| s(c, "from") == "cell").map(|c| js_str(&c["value"])).collect();
        if !cs.is_empty() {
            cs.join(" · ")
        } else if !self.spec.drill["keep"].is_null() {
            "その他（上位に入らなかった行）".into()
        } else {
            format!("{}（総計）", self.spec.title)
        }
    }

    pub fn scope_name(&self) -> String {
        match &self.sel {
            Some(sel) => sel.iter().map(key_text).collect::<Vec<_>>().join(" › "),
            None if !self.path.is_empty() => self.path.iter().map(|p| key_text(&p.value)).collect::<Vec<_>>().join(" › "),
            None => self.cell_name(),
        }
    }

    /// 勧める列（種類が 2〜30・値のある字の列。組みに使った列を先に・種類の少ない順に 4 つまで）。
    pub fn suggest(&self) -> Vec<String> {
        let a = self.ans.as_ref().unwrap_or(&Value::Null);
        let used: Vec<&str> = arr(&a["used"]).iter().filter_map(Value::as_str).collect();
        let mut out: Vec<(&String, &ColMeta)> = self
            .meta
            .iter()
            .flatten()
            .filter(|(c, m)| {
                !self.group.iter().any(|g| g.column == *c)
                    && !self.path.iter().any(|p| p.column == *c)
                    && !m.numeric
                    && (2..=30).contains(&m.kinds)
                    && m.filled > 0
            })
            .map(|(c, m)| (c, m))
            .collect();
        out.sort_by_key(|(c, m)| (!used.contains(&c.as_str()), m.kinds));
        out.into_iter().take(4).map(|x| x.0.clone()).collect()
    }
}

/// 確かめの札（パネルの数と、明細の行から数え直した数が同じか）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Check {
    pub text: String,
    pub bad: bool,
    pub tip: String,
}

/// パンくずの 1 つの札（小さい字・値・行の数・いまの段か・押すと戻る段）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Crumb {
    pub small: String,
    pub value: String,
    pub n: String,
    pub on: bool,
    pub go: Option<usize>,
    pub tip: String,
}

/// 左の明細の列の 1 行。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Field {
    pub col: String,
    pub name: String,
    /// 日付・数・字
    pub kind: &'static str,
    /// 「字・231 種・組み」
    pub info: String,
    /// 段か数え方に使っている（＋ を押せない）
    pub on: bool,
}

/// 分ける段の札（段の番号・列・区切り〈日付の列だけ〉）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Chip {
    pub name: String,
    pub part: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Setup {
    pub chips: Vec<Chip>,
    /// 「よく分かれる列」・「次に」（勧めが無い・4 段なら空）
    pub sug_head: String,
    pub sug: Vec<(String, String)>,
    /// 数え方（字・押せない数え方）と、合計・平均の列
    pub agg: String,
    pub agg_off: Vec<String>,
    pub vcol: Option<String>,
    pub vcols: Vec<String>,
    /// すべて開く・閉じる（段が 2 つ以上）
    pub all: bool,
}

/// 階層の表の 1 行（節）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Node {
    /// 節の鍵の並び（JSON の字）と鍵
    pub id: String,
    #[serde(skip)]
    pub keys: Vec<Value>,
    pub lv: usize,
    /// 子がある（▸・▾）・開いている・選んだ・「ほか n 種」
    pub has: bool,
    pub open: bool,
    pub sel: bool,
    pub other: bool,
    pub text: String,
    pub tip: String,
    /// 棒の長さ（0〜100）
    pub w: f32,
    pub v: String,
    pub n: Option<String>,
    pub lots: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Tree {
    /// 読んでいる・読めない・この数は明細を出せない
    Wait,
    Err(String),
    No(String),
    /// 分けていない（行の数・ロット数と、手の説明）
    Empty {
        total: String,
        lots: Option<String>,
    },
    Table {
        head: String,
        thv: String,
        thn: bool,
        lots_head: Option<String>,
        nodes: Vec<Node>,
        foot: String,
        foot_right: String,
    },
}

/// 明細の行の表の列（名前・組みに使った列・並べ替えの印・設備の列）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Col {
    pub name: String,
    #[serde(skip)]
    pub at: usize,
    pub used: bool,
    pub sort: Option<bool>,
    pub part: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cond {
    pub what: String,
    pub value: String,
    pub from: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Table {
    pub title: String,
    pub big: String,
    pub check: Option<Check>,
    /// 「× 選んだ節を外す」
    pub unsel: bool,
    pub notes: Vec<String>,
    pub conds: Vec<Cond>,
    pub cols: Vec<Col>,
    /// 値の無い列の数（畳んだ）
    pub empty: usize,
    pub sum: String,
    pub sum_right: String,
    /// 一覧で開けるか・開けない理由
    pub list_ok: bool,
    /// その一覧が、もう新しい画面にあるか（いまは品質データだけ）
    pub list_here: bool,
    pub list_why: String,
    pub loading: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum RowsView {
    Wait,
    Err(String),
    No { title: String, msg: String },
    Table(Box<Table>),
}

/// 窓の見せる値。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct View {
    pub src: String,
    pub crumbs: Vec<Crumb>,
    pub fields: Vec<Field>,
    pub hidden: usize,
    pub setup: Setup,
    pub tree: Tree,
    pub rows: RowsView,
}

fn unit_of(a: &Value) -> &'static str {
    match s(&a["measure"], "agg") {
        "lots" if s(a, "source") == "work" => "本",
        "lots" => "ロット",
        "count" => "件",
        _ => "",
    }
}

fn lots_word(a: &Value) -> &'static str {
    if s(a, "source") == "work" {
        "作業"
    } else {
        "ロット"
    }
}

/// 確かめの札（checkHtml）。パンくずのいちばん上の段だけ。
pub fn check(st: &State) -> Option<Check> {
    let a = st.ans.as_ref()?;
    let ck = &a["check"];
    let m = &a["measure"];
    let what = if matches!(s(m, "agg"), "lots" | "count") { String::new() } else { format!("{} ", s(m, "name")) };
    let u = unit_of(a);
    let d = &st.spec.drill;
    let again = ck["again"].as_f64();
    if !d["rs"].is_null() {
        if let Some(ag) = again {
            let n = d["avg"].as_f64().unwrap_or(1.);
            let per = ag / n;
            let same = ck["same"]
                .as_bool()
                .unwrap_or_else(|| st.spec.shown.is_some_and(|sh| n > 1. && (sh - per).abs() <= 0.051f64.max(per.abs() * 0.005)));
            return Some(if n > 1. {
                Check {
                    text: format!(
                        "{} {what}{} か月の計 {} {u}（棒は月平均）",
                        if same { "✓ パネルと同じ" } else { "! パネルと違う" },
                        fmt::num(n),
                        num(&ck["again"])
                    ),
                    bad: !same,
                    tip: format!("棒の数は {} か月の月平均です", fmt::num(n)),
                }
            } else {
                Check {
                    text: format!("{}の出来高 {what}{} {u}（棒は率）", s(d, "span"), num(&ck["again"])),
                    bad: false,
                    tip: "棒の数は出来高を稼働の数で割った率です。明細は出来高の元の行です".into(),
                }
            });
        }
    }
    match ck["same"].as_bool() {
        Some(true) => Some(Check {
            text: format!("✓ パネルと同じ {what}{} {u}", num(&ck["again"])),
            bad: false,
            tip: format!("明細の行から数え直した数（{}）が、パネルの数（{}）と同じです", num(&ck["again"]), num(&ck["raw"])),
        }),
        Some(false) => Some(Check {
            text: format!("! パネルと違う（明細 {}・パネル {}）", num(&ck["again"]), num(&ck["raw"])),
            bad: true,
            tip: "明細の行から数え直した数と、パネルの数が違います".into(),
        }),
        None => {
            let (sh, ag) = (st.spec.shown?, again?);
            if d["keep"].is_null() {
                return None;
            }
            let same = (sh - ag).abs() < 1e-9;
            Some(Check {
                text: format!("{} {what}{} {u}", if same { "✓ パネルと同じ" } else { "! パネルと違う" }, num(&ck["again"])),
                bad: !same,
                tip: String::new(),
            })
        }
    }
}

/// パンくず（crumbsHtml）: 段 0 はパネルの数、段 k は k 回目の「この中で分析」で足した絞り。
pub fn crumbs(st: &State) -> Vec<Crumb> {
    let depth = st.hist.len();
    let path_at = |k: usize| if k < depth { &st.hist[k].path } else { &st.path };
    let root_value = if st.root_cell.is_empty() { st.spec.shown_text.clone() } else { st.root_cell.clone() };
    let mut out = vec![Crumb {
        small: st.spec.title.clone(),
        value: root_value,
        n: st.root_n.map(|n| format!("{} 行", fmt::num(n))).unwrap_or_default(),
        on: depth == 0,
        go: (depth > 0).then_some(0),
        tip: format!("{} の数（いちばん上の段）{}", st.spec.title, if depth > 0 { "へ戻る" } else { "" }),
    }];
    for k in 1..=depth {
        let (now, before) = (path_at(k), path_at(k - 1));
        let add = &now[before.len().min(now.len())..];
        let last = k == depth;
        let what = add.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(" › ");
        let val = add.iter().map(|p| key_text(&p.value)).collect::<Vec<_>>().join(" › ");
        out.push(Crumb {
            small: what.clone(),
            value: val.clone(),
            n: add.last().and_then(|p| p.n).map(|n| format!("{} 行", fmt::num(n))).unwrap_or_default(),
            on: last,
            go: (!last).then_some(k),
            tip: format!("{what}＝{val} で絞った段{}", if last { "" } else { "へ戻る" }),
        });
    }
    out
}

/// 明細の行の列（columnsOf）: 組みに使った列を先に・値の無い列は畳む・設備をまたぐ明細は頭に設備の列。
pub fn columns_of(rv: &Rows) -> (Vec<Col>, usize) {
    let null = Value::Null;
    let a = rv.ans.as_ref().unwrap_or(&null);
    let cols: Vec<String> = arr(&a["columns"]).iter().map(js_str).collect();
    let used: Vec<String> = arr(&a["used"]).iter().map(js_str).filter(|c| cols.contains(c)).collect();
    let order: Vec<Col> = used
        .iter()
        .chain(cols.iter().filter(|c| !used.contains(c)))
        .map(|c| Col {
            name: c.clone(),
            at: cols.iter().position(|x| x == c).unwrap_or(0),
            used: used.contains(c),
            sort: (rv.sort == *c).then_some(rv.desc),
            part: false,
        })
        .collect();
    let n = order.len();
    let filled: Vec<Col> =
        order.into_iter().filter(|c| c.used || rv.rows.iter().any(|r| !r[c.at].is_null() && r[c.at].as_str() != Some(""))).collect();
    let empty = n - filled.len();
    let out = if a["multi"].as_bool() == Some(true) {
        let mut v = vec![Col { name: "設備".into(), at: cols.len(), used: true, sort: None, part: true }];
        v.extend(filled);
        v
    } else {
        filled
    };
    (out, empty)
}

/// 表のセルの字（数は整数ならそのまま・ほかは小数 6 桁まで）。
pub fn cell_text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Number(n) => {
            let f = n.as_f64().unwrap_or(0.);
            if n.is_i64() || n.is_u64() || f.fract() == 0. {
                js_str(v)
            } else {
                js_str(&json!((f * 1e6).round() / 1e6))
            }
        }
        x => js_str(x),
    }
}

/// 窓の見せる値。
pub fn view(st: &State) -> View {
    let null = Value::Null;
    let a = st.ans.as_ref().unwrap_or(&null);
    let src = st.ans.as_ref().map(|a| s(a, "sourceName").to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| st.spec.src_name.clone());
    // 左の明細の列
    let q = st.fq.trim().to_lowercase();
    let used: Vec<&str> = arr(&a["used"]).iter().filter_map(Value::as_str).collect();
    let meta = st.meta.clone().unwrap_or_default();
    let fields = meta
        .iter()
        .filter(|(c, m)| m.filled > 0 && (q.is_empty() || col_name(c).to_lowercase().contains(&q)))
        .map(|(c, m)| {
            let kind = if m.date {
                "日付"
            } else if m.numeric {
                "数"
            } else {
                "字"
            };
            Field {
                col: c.clone(),
                name: col_name(c),
                kind,
                info: format!("{kind}・{} 種{}", fmt::num(m.kinds as f64), if used.contains(&c.as_str()) { "・組み" } else { "" }),
                on: st.group.iter().any(|g| g.column == *c) || st.val.column == *c,
            }
        })
        .collect();
    let hidden = meta.iter().filter(|x| x.1.filled == 0).count();
    // 分ける・数える
    let sug = if st.group.len() < MAX_GROUP { st.suggest() } else { Vec::new() };
    let nums = st.numeric_cols();
    let sum_avg = matches!(st.val.agg.as_str(), "sum" | "avg");
    let setup = Setup {
        chips: st
            .group
            .iter()
            .map(|g| Chip {
                name: col_name(&g.column),
                part: st.meta(&g.column).filter(|m| m.date).map(|_| part_name(&g.part).to_string()),
            })
            .collect(),
        sug_head: if sug.is_empty() {
            String::new()
        } else if st.group.is_empty() {
            "よく分かれる列".into()
        } else {
            "次に".into()
        },
        sug: sug.iter().map(|c| (c.clone(), col_name(c))).collect(),
        agg: agg_name(&st.val.agg).to_string(),
        agg_off: if nums.is_empty() { vec!["sum".into(), "avg".into()] } else { Vec::new() },
        vcol: sum_avg.then(|| st.val.column.clone()),
        vcols: if sum_avg { nums } else { Vec::new() },
        all: st.group.len() > 1,
    };
    View { src, crumbs: crumbs(st), fields, hidden, setup, tree: tree(st), rows: rows(st) }
}

fn v_text(st: &State, n: &Value) -> String {
    if st.val.agg == "count" {
        count(&n["n"])
    } else {
        num(&n["v"])
    }
}

/// 階層の表（paintTree）。
fn tree(st: &State) -> Tree {
    let Some(a) = &st.ans else {
        return if st.err.is_empty() { Tree::Wait } else { Tree::Err(st.err.clone()) };
    };
    if let Some(u) = a["unsupported"].as_str() {
        return Tree::No(u.to_string());
    }
    let lots_by = !a["lotsBy"].is_null() && a["lotsBy"] != json!(false) && a["lotsBy"] != json!("");
    let t = &a["tree"];
    if st.group.is_empty() || t.is_null() {
        return Tree::Empty { total: count(&a["total"]), lots: lots_by.then(|| format!("{}数 {}", lots_word(a), count(&a["lots"]))) };
    }
    let is_count = st.val.agg == "count";
    let mut nodes = Vec::new();
    fn walk(st: &State, list: &[Value], keys: &[Value], lv: usize, max: f64, lots_by: bool, out: &mut Vec<Node>) {
        for n in list {
            let mut ks = keys.to_vec();
            ks.push(n["k"].clone());
            let id = serde_json::to_string(&ks).unwrap_or_default();
            let kids = arr(&n["kids"]);
            let open = st.open.contains(&id);
            let other = n["k"].is_null();
            let w = match n["v"].as_f64() {
                Some(v) if max > 0. => (v / max * 100.).max(0.) as f32,
                _ => 0.,
            };
            let name = st.group.get(lv).map(level_name).unwrap_or_default();
            out.push(Node {
                id: id.clone(),
                keys: ks.clone(),
                lv,
                has: !kids.is_empty(),
                open,
                sel: st.sel.as_deref() == Some(ks.as_slice()),
                other,
                text: if other { format!("ほか {} 種", js_str(&n["other"])) } else { key_text(&n["k"]) },
                tip: format!("{name}＝{}", key_text(&n["k"])),
                w,
                v: v_text(st, n),
                n: (st.val.agg != "count").then(|| count(&n["n"])),
                lots: lots_by.then(|| count(&n["lots"])),
            });
            if !kids.is_empty() && open {
                let mx = kids.iter().map(|x| x["v"].as_f64().unwrap_or(0.)).fold(0., f64::max);
                walk(st, kids, &ks, lv + 1, mx, lots_by, out);
            }
        }
    }
    let top = arr(&t["nodes"]);
    let mx = top.iter().map(|x| x["v"].as_f64().unwrap_or(0.)).fold(0., f64::max);
    walk(st, top, &[], 0, mx, lots_by, &mut nodes);
    Tree::Table {
        head: st.group.iter().map(level_name).collect::<Vec<_>>().join(" › "),
        thv: val_name(&st.val),
        thn: !is_count,
        lots_head: lots_by.then(|| lots_word(a).to_string()),
        nodes,
        foot: format!("{}{}", v_text(st, t), if is_count { " 行" } else { "" }),
        foot_right: format!(
            "{} 種{}",
            fmt::num(top.len() as f64),
            if t["cut"].as_bool() == Some(true) {
                "・多すぎるので下の段を畳んでいます（節で絞ってから分けてください）"
            } else {
                ""
            }
        ),
    }
}

/// 明細の行の面（paintRows）。
fn rows(st: &State) -> RowsView {
    let rv = &st.rv;
    let Some(a) = &rv.ans else {
        return if rv.err.is_empty() { RowsView::Wait } else { RowsView::Err(rv.err.clone()) };
    };
    if let Some(u) = a["unsupported"].as_str() {
        let title = if st.spec.shown_text.is_empty() { st.spec.title.clone() } else { st.spec.shown_text.clone() };
        return RowsView::No { title, msg: u.to_string() };
    }
    let (cols, empty) = columns_of(rv);
    let deep = !st.path.is_empty() || st.sel.is_some();
    let conds = arr(&a["conds"])
        .iter()
        .filter(|c| s(c, "what") != "データ")
        .map(|c| Cond { what: s(c, "what").into(), value: super::fmt::short_range(&js_str(&c["value"])), from: s(c, "from").into() })
        .collect();
    let notes = if deep { Vec::new() } else { arr(&a["notes"]).iter().map(js_str).collect() };
    let parts = arr(&a["parts"]);
    let one = parts.len() == 1 && parts[0]["rowids"].is_array();
    let here = one && a["source"].as_str().unwrap_or("lot") == "lot";
    let why = if here {
        "同じ行を、一覧の画面で一時の絞りとして開きます（一覧の覚えは変えません）".into()
    } else if one {
        format!("「{}」の一覧は、まだこの画面にありません（Excel に出力で全部の行を出せます）", js_str(&a["sourceName"]))
    } else if parts.len() > 1 {
        "設備をまたぐ明細は、一覧の 1 つの画面に入りません（Excel に出力で全部の行を出せます）".into()
    } else {
        "この表は行の番号が無いので、一覧で同じ行を開けません".into()
    };
    let lots_by = !a["lotsBy"].is_null() && a["lotsBy"] != json!(false) && a["lotsBy"] != json!("");
    RowsView::Table(Box::new(Table {
        title: st.scope_name(),
        big: count(&a["total"]),
        check: if deep { None } else { check(st) },
        unsel: st.sel.is_some(),
        notes,
        conds,
        sum: format!(
            "{} 行{}",
            count(&a["total"]),
            if lots_by { format!("・{}数 {}", lots_word(a), count(&a["lots"])) } else { String::new() }
        ),
        sum_right: format!("列 {}{}", cols.len(), if empty > 0 { format!("（値の無い {empty} 列は畳んでいます）") } else { String::new() }),
        cols,
        empty,
        list_ok: one,
        list_here: here,
        list_why: why,
        loading: rv.loading,
    }))
}

/// 1 行の字（表の列の並び。設備の列は行の最後の値〈設備をまたぐ明細の行は最後に設備の名前〉）。
pub fn row_texts(cols: &[Col], r: &Value) -> Vec<String> {
    cols.iter().map(|c| cell_text(&r[c.at])).collect()
}

/// 行の表の初めの n 行の字（突き合わせが読む）。
pub fn first_rows(rv: &Rows, n: usize) -> Vec<Vec<String>> {
    if rv.ans.as_ref().is_none_or(|a| !a["unsupported"].is_null()) {
        return Vec::new();
    }
    let (cols, _) = columns_of(rv);
    rv.rows.iter().take(n).map(|r| row_texts(&cols, r)).collect()
}

/// 横に続く列（今の画面の outside）: 列の幅の並び・前の番号の列の幅 lead・送った幅 sx・見える幅 w → 左に隠れた列・右に隠れた列の数。
pub fn outside(widths: &[f32], lead: f32, sx: f32, w: f32) -> (usize, usize) {
    let mut l = lead;
    let (mut left, mut right) = (0, 0);
    for cw in widths {
        let r = l + cw;
        if l < sx - 1. {
            left += 1;
        }
        if r > sx + w + 1. {
            right += 1;
        }
        l = r;
    }
    (left, right)
}

/// 端の札を押した: 次の列を見える所の端へ（列の区切りで止める。今の画面の sideGo）→ 新しい送り幅。
pub fn side_go(widths: &[f32], lead: f32, sx: f32, w: f32, dir: i32) -> f32 {
    let mut cs = Vec::new();
    let mut l = lead;
    for cw in widths {
        cs.push((l, l + cw));
        l += cw;
    }
    let max = (l - w).max(0.);
    let cut = if dir > 0 { cs.iter().find(|c| c.1 > sx + w + 1.) } else { cs.iter().rev().find(|c| c.0 < sx - 1.) };
    let Some(cut) = cut.copied() else { return sx };
    if dir > 0 {
        let least = cs.iter().find(|c| c.0 >= sx - 1.).map(|c| c.0 + 1.).unwrap_or(sx + 1.);
        let stop = cs.iter().find(|c| c.0 >= (cut.1 - w).max(least)).copied().unwrap_or(cut);
        stop.0.round().min(max)
    } else {
        match cs.iter().find(|c| c.0 >= cut.1 - w).copied() {
            Some(stop) if stop != cs[0] => stop.0.min(cut.0).round(),
            _ => 0.,
        }
    }
}

/// 表の行の数（表の高さを行の倍数に: 空いた高さ rest・見出しの高さ head・読んだ行の数）。3 行は描く。
/// 行の表の下の縁に重ねる横の送り棒の高さ（view/drill.rs の dd-hbar）
pub const HBAR_H: f32 = 7.;

/// 行の表を縦に送れる量。横の送り棒があるときは、その高さの分だけ余計に送れる
/// （送り棒は表の下の縁に重なるので、足さないと最後の行の下が棒に隠れたまま読めない）。
pub fn max_sy(rows: usize, n: usize, hbar: bool) -> f32 {
    let over = rows.saturating_sub(n) as f32 * ROW_H;
    if hbar && rows > 0 {
        over + HBAR_H
    } else {
        over
    }
}

pub fn fit_rows(rest: f32, head: f32, n: usize) -> usize {
    let k = ((rest - head) / ROW_H).floor().max(0.) as usize;
    k.min(if n == 0 { 3 } else { n }).max(3)
}

/// 階層の表の列（今の画面の .dd2-tree の grid）: 名前 minmax(96px,1fr)・棒 minmax(28px,.7fr)・数 64・行 56（数え方が行の数でないとき）・
/// ロット 56（ロットの列があるとき）・この中で分析 124。列の間 10・左右の余白 10・枠 1。
const TREE_FR: [(f32, f32); 2] = [(96., 1.), (28., 0.7)];

/// 階層の表の、幅の決まった所（fr でない列・間・余白・枠）の計。
fn tree_fixed(thn: bool, lots: bool) -> f32 {
    let extra = usize::from(thn) + usize::from(lots);
    2. + 20. + 64. + 124. + 56. * extra as f32 + 10. * (3 + extra) as f32
}

/// 階層の表の名前と棒の列の幅（表の幅 w から。fr の配り方は CSS の格子と同じ）。
pub fn tree_cols(w: f32, thn: bool, lots: bool) -> (f32, f32) {
    let t = super::grid::fr_tracks((w - tree_fixed(thn, lots)).max(0.), &TREE_FR);
    (t[0], t[1])
}

/// 階層の表の列が切れずに入る最小の幅（列の最小の計）。
pub fn tree_min(thn: bool, lots: bool) -> f32 {
    tree_fixed(thn, lots) + TREE_FR.iter().map(|t| t.0).sum::<f32>()
}

/// 窓の大きさから、真ん中の柱（階層の表）の幅（今の画面の grid: 232px・minmax(468px,.78fr)・minmax(0,1.45fr)・間 10・余白 14 と 12）。
/// need: 中の表の列の最小の計（tree_min）。柱の最小は 468 と need の大きい方（版 3.158.0。今の画面は 468 に留め、1536・1280 で数え方を
/// 合計・平均にすると列の最小の計〈496〉が入らず「この中で分析 ›」が切れた。足りない分は右の行の表〈横に送れる〉から取る）。
pub fn tree_w(win_w: f32, need: f32) -> f32 {
    let inner = win_w - 2. * 14. - 2. * 12.;
    let flex = (inner - 232. - 2. * 10.).max(0.);
    super::grid::fr_tracks(flex, &[(need.max(468.), 0.78), (0., 1.45)])[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st() -> State {
        let p = json!({"id": "board", "visual": "board", "groups": [{"source": "src:wip"}]});
        let sp = spec(
            &p,
            &json!({"id": "board"}),
            r#"{"g":0,"r":["L-1"],"c":[],"m":0}"#,
            "231",
            "設備ごとの仕掛",
            &[json!({"key": "src:wip", "name": "仕掛"})],
            &Value::Null,
        )
        .unwrap();
        State::new(sp)
    }

    fn ans() -> Value {
        json!({
            "columns": ["ロット番号", "日", "材質", "重さ", "空"],
            "rows": [["W1", "2026/09/01", "A", 1, null], ["W2", "2026/09/02", "B", "2,000", ""], ["W3", "2026-09-03", "A", 3.5, null]],
            "total": 3, "lots": 3, "lotsBy": "lot", "source": "src:wip", "sourceName": "仕掛",
            "conds": [{"what": "データ", "value": "仕掛", "from": "panel"}, {"what": "設備", "value": "L-1", "from": "cell"}],
            "check": {"again": 3, "raw": 3, "same": true}, "measure": {"agg": "lots"}, "used": ["材質"],
            "parts": [{"name": "仕掛", "rowids": [1, 2, 3]}], "tree": null
        })
    }

    #[test]
    fn keys_and_spec() {
        assert_eq!(key(None, &[], &[], 0), r#"{"r":[],"c":[],"m":0}"#);
        assert_eq!(key(Some(1), &strs(&["L-1".into()]), &strs(&["1直".into()]), 0), r#"{"g":1,"r":["L-1"],"c":["1直"],"m":0}"#);
        let s = st();
        assert_eq!(s.spec.drill, json!({"r": ["L-1"], "c": [], "m": 0, "g": 0}));
        assert_eq!((s.spec.shown, s.spec.src_name.as_str()), (Some(231.), "仕掛"));
        assert_eq!(menu_name("L-1", "231"), "L-1 231");
        assert_eq!(menu_name("", "保留:  216"), "保留 216");
        assert_eq!(menu_name("", "2026/09/21(月): ロット数 25 ほかほかほかほかほか"), "2026/09/21(月) ロット数 25 ほかほかほか");
    }

    #[test]
    fn flow() {
        let mut s = st();
        let (my, body) = s.begin_main();
        assert_eq!(body["drill"]["path"], json!([]));
        assert_eq!(body["drill"]["limit"], json!(PAGE));
        assert_eq!(s.got_main(my, Ok(ans())), Load::None);
        let m = s.meta.clone().unwrap();
        let get = |c: &str| m.iter().find(|x| x.0 == c).unwrap().1.clone();
        assert!(get("日").date && get("重さ").numeric && !get("材質").numeric);
        assert_eq!((get("材質").kinds, get("空").filled), (2, 0));
        assert_eq!(s.root_cell, "L-1");
        assert_eq!(s.suggest(), ["材質", "ロット番号", "日"]);
        let v = view(&s);
        assert_eq!(v.hidden, 1);
        assert_eq!(v.fields.iter().map(|f| f.info.clone()).collect::<Vec<_>>(), ["字・3 種", "日付・3 種", "字・2 種・組み", "数・3 種"]);
        let RowsView::Table(t) = &v.rows else { panic!() };
        assert_eq!(t.cols.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["材質", "ロット番号", "日", "重さ"]);
        assert_eq!((t.empty, t.sum.as_str(), t.check.as_ref().unwrap().text.as_str()), (1, "3 行・ロット数 3", "✓ パネルと同じ 3 ロット"));
        assert_eq!(v.tree, Tree::Empty { total: "3".into(), lots: Some("ロット数 3".into()) });
        // 段を足す（日付の列は年月で）・数え方
        assert_eq!(s.add_level("日"), Ok(Load::Main));
        assert_eq!(s.group[0].part, "ym");
        assert_eq!(s.set_agg("sum"), Load::Main);
        assert_eq!(s.val, Val { agg: "sum".into(), column: "重さ".into() });
        s.reset_val();
        // 階層の答え・節を選ぶ・この中で分析・戻る
        let mut a = ans();
        a["tree"] = json!({"n": 3, "v": 3, "nodes": [{"k": "A", "n": 2, "v": 2, "lots": 2, "kids": [{"k": "x", "n": 2, "v": 2, "lots": 2}]}, {"k": null, "other": 4, "n": 1, "v": 1, "lots": 1}]});
        let (my, _) = s.begin_main();
        s.got_main(my, Ok(a));
        s.open_all();
        let Tree::Table { nodes, foot, .. } = tree(&s) else { panic!() };
        assert_eq!(
            nodes.iter().map(|n| (n.text.as_str(), n.lv, n.w as i32)).collect::<Vec<_>>(),
            [("A", 0, 100), ("x", 1, 100), ("ほか 4 種", 0, 50)]
        );
        assert_eq!(foot, "3 行");
        assert_eq!(s.select(&[json!("A")]), Load::Rows(0));
        assert_eq!(s.esc(), Esc::Unselect);
        let (_, b) = s.begin_rows(0);
        assert_eq!(b["drill"]["path"], json!([{"column": "日", "part": "ym", "value": "A"}]));
        assert_eq!(s.select(&[json!("A")]), Load::None);
        assert_eq!(s.drill_into(&[json!(null)]), Load::None);
        assert_eq!(s.drill_into(&[json!("A")]), Load::Main);
        assert_eq!((s.path[0].n, s.group.len(), s.esc()), (Some(2.), 0, Esc::Back));
        let c = crumbs(&s);
        assert_eq!((c[1].small.as_str(), c[1].value.as_str(), c[1].n.as_str(), c[0].go), ("日（年月）", "A", "2 行", Some(0)));
        assert_eq!(s.crumb_go(0), Load::Main);
        assert_eq!((s.path.len(), s.group.len(), s.esc()), (0, 1, Esc::Close));
        // 古い答えは捨てる
        let (old, _) = s.begin_main();
        s.begin_main();
        assert_eq!(s.got_main(old, Err("x".into())), Load::None);
        assert!(s.err.is_empty());
    }

    /// 札を引いて置く（分ける 4 段・数えるは合計の 1 つ。今の画面の DND().attach）。
    #[test]
    fn 札を引いて分ける() {
        use dnd::{Role, Src, To};
        let mut s = st();
        let (my, _) = s.begin_main();
        s.got_main(my, Ok(ans()));
        assert_eq!(s.dnd_col_roles("重さ"), [Role::Rows, Role::Vals]);
        assert_eq!(s.dnd_col_roles("材質"), [Role::Rows]);
        let col = |s: &State, k: &str| Src::Col { key: k.into(), roles: s.dnd_col_roles(k) };
        let (c1, c2) = (col(&s, "日"), col(&s, "重さ"));
        assert_eq!(s.dnd_drop(&c1, Some(To { role: Role::Rows, index: 0 }), false), (Load::Main, String::new()));
        assert_eq!(s.group, [Level { column: "日".into(), part: "ym".into() }], "日付の列は年月で分ける");
        assert!(!s.dnd_val_on());
        s.dnd_drop(&c2, Some(To { role: Role::Vals, index: 0 }), false);
        assert_eq!((s.val.agg.as_str(), s.val.column.as_str()), ("sum", "重さ"));
        assert!(s.dnd_val_on());
        // 数えるを欄へ戻すと行の数・列の札は「分ける」の前に差し込む
        s.dnd_drop(&Src::Chip { role: Role::Vals, i: 0 }, None, true);
        assert_eq!(s.val, Val::default());
        let c3 = col(&s, "材質");
        s.dnd_drop(&c3, Some(To { role: Role::Rows, index: 0 }), false);
        assert_eq!(s.group.iter().map(|g| g.column.as_str()).collect::<Vec<_>>(), ["材質", "日"]);
        // 字の列は数えるに置けない
        let (l, msg) = s.dnd_drop(&c3, Some(To { role: Role::Vals, index: 0 }), false);
        assert_eq!((l, msg.as_str()), (Load::None, "このカラムは値に置けません"));
    }

    #[test]
    fn sides_and_fit() {
        let w = [100., 100., 100., 100.];
        assert_eq!(outside(&w, 0., 0., 250.), (0, 2));
        assert_eq!(side_go(&w, 0., 0., 250., 1), 100.);
        assert_eq!(side_go(&w, 0., 150., 250., -1), 0.);
        // 番号の列（30）の後ろから列が並ぶ
        assert_eq!(outside(&w, 30., 0., 250.), (0, 2));
        assert_eq!(side_go(&w, 30., 0., 250., 1), 130.);
        assert_eq!(outside(&w, 30., 130., 250.), (1, 1));
        assert_eq!(side_go(&w, 30., 130., 250., -1), 0.);
        assert_eq!(fit_rows(27. * 10. + 30., 30., 100), 10);
        assert_eq!(fit_rows(10., 30., 100), 3);
        // 横の送り棒があると、最後の行が棒の上まで出るだけ余計に送れる（無いとき・行が無いときは足さない）
        assert_eq!(max_sy(231, 27, false), 204. * ROW_H);
        assert_eq!(max_sy(231, 27, true), 204. * ROW_H + HBAR_H);
        assert_eq!(max_sy(5, 5, true), HBAR_H);
        assert_eq!(max_sy(0, 3, true), 0.);
        assert_eq!(tree_w(1728., 0.).round(), 498.);
        assert_eq!(tree_w(1280., 0.), 468.);
        // 数え方を合計にした形（行・ロットの列あり）: 列の最小の計 496 が柱の最小になり、名前・棒が最小で入る（1280・1536 で切れない）
        assert_eq!(tree_min(true, true), 496.);
        assert_eq!(tree_min(false, true), 430.);
        for ww in [1280., 1536., 1728.] {
            let w = tree_w(ww, tree_min(true, true));
            let (c1, c2) = tree_cols(w, true, true);
            assert!(c1 >= 96. && c2 >= 28. && c1 + c2 + tree_fixed(true, true) <= w + 0.01, "{ww}: {w} {c1} {c2}");
        }
        assert_eq!(tree_w(1280., tree_min(true, true)), 496.);
        // 1728 では fr の分け前（498）が最小より広いので、そのまま
        assert_eq!(tree_w(1728., tree_min(true, true)).round(), 498.);
        // 1728 の窓: 階層の柱 498 → 名前・棒の幅（ロットの列あり）
        let (c1, c2) = tree_cols(498., false, true);
        assert!((c1 + c2 - (498. - 22. - 64. - 124. - 56. - 40.)).abs() < 0.01);
        assert!(c1 > c2 && c2 >= 28.);
        assert_eq!(tree_cols(300., true, true), (96., 28.));
        // 1728 の窓で数え方を合計にした形: 名前が最小 96 に留まっても、計は柱に入る（棒が残りの 30）
        let (c1, c2) = tree_cols(498., true, true);
        assert!((c1 - 96.).abs() < 0.01 && (c1 + c2 - (498. - 22. - 64. - 124. - 112. - 50.)).abs() < 0.01, "{c1} {c2}");
        assert_eq!(cell_text(&json!(0.1234567)), "0.123457");
        assert!(is_num_text("-1,234.5") && !is_num_text("1.") && is_date("2026/9/1"));
    }

    /// 別のデータと合わせた答えの数は、値が持つ側（計算は式で先に書いたデータの側）の明細を開く。側の無い値は値の番号。
    #[test]
    fn linked_values_open_their_own_side() {
        let q = json!({"link": {"source": "work"}});
        let ms = json!([{"side": 0}, {"side": 1}, {"role": "calc", "side": 0}, {"role": "diff"}]);
        let side = |m: i64, asked: &Value| {
            spec(&q, asked, &json!({"r": ["a"], "c": [], "m": m}).to_string(), "3", "", &[], &ms).unwrap().drill["side"].clone()
        };
        assert_eq!([side(1, &q), side(2, &q), side(3, &q)], [json!(1), json!(0), json!(3)]);
        assert!(side(1, &json!({})).is_null());
    }
}
