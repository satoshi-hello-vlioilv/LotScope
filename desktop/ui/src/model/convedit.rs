//! 変換表（マスタ）を直す決まり: 下書き・条件の札の字・試しの答え・列の幅・当てる列の選び・取り込む前の違い。描く所は `view::master::conv`。

use super::conv::{arr, norm, word};
use lotscope_core::formula::{text_of, Formula, Tables, V};
use serde_json::{json, Map, Value};

/// 書き出すファイルの種類。
pub const KIND: &str = "tpa-conversions";
/// 入力の数の上限。
pub const INPUTS: usize = 8;
/// 比べ方（選びの並び）。
pub const OPS: [(&str, &str); 11] = [
    ("eq", "と同じ"),
    ("ne", "と違う"),
    ("starts", "で始まる"),
    ("nstarts", "で始まらない"),
    ("ends", "で終わる"),
    ("nends", "で終わらない"),
    ("contains", "を含む"),
    ("ncontains", "を含まない"),
    ("range", "の範囲"),
    ("empty", "空欄"),
    ("filled", "空欄でない"),
];
pub const MODES: [(&str, &str); 2] = [("replace", "列の値を作り替える"), ("add", "列を足す")];
pub const PLACES: [(&str, &str); 3] = [("left", "いちばん左"), ("after", "元の列の右"), ("end", "右の端")];
pub const OTHERS: [(&str, &str); 4] = [("keep", "元の値のまま"), ("blank", "空欄"), ("text", "字を出す"), ("formula", "式")];

/// 条件 1 つ。
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Test {
    pub op: String,
    pub vals: Vec<String>,
    /// 範囲の端（打った字のまま）と、その端を含むか
    pub min: String,
    pub max: String,
    pub min_inc: bool,
    pub max_inc: bool,
}

impl Test {
    pub fn new(op: &str) -> Self {
        let vals = if ["range", "empty", "filled"].contains(&op) { Vec::new() } else { vec![String::new()] };
        Test { op: op.into(), vals, min_inc: true, max_inc: true, ..Test::default() }
    }

    fn of(v: &Value) -> Self {
        let end = |k: &str| match &v[k] {
            Value::String(t) => t.clone(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        };
        let vals = arr(&v["v"]).iter().map(|x| word(x).to_string()).collect();
        let inc = |k: &str| v[k] != false;
        Test { op: word(&v["op"]).into(), vals, min: end("min"), max: end("max"), min_inc: inc("minInc"), max_inc: inc("maxInc") }
    }

    /// 比べ方を替える（値は持ち越す）。
    pub fn switch(&mut self, op: &str) {
        let was = std::mem::replace(self, Test::new(op));
        if !self.vals.is_empty() && !was.vals.is_empty() {
            self.vals = was.vals;
        }
    }

    /// 打った値（いくつかは「・」か「,」で区切る）。
    pub fn type_vals(&mut self, t: &str) {
        let all: Vec<&str> = t.split([',', '、', '，', '・']).map(str::trim).collect();
        self.vals = all.iter().filter(|x| !x.is_empty() || all.len() == 1).map(|x| x.to_string()).collect();
    }

    pub fn typed(&self) -> String {
        self.vals.join("・")
    }

    /// 値が入っている（空の「＝」は、セルを開いただけの物なので数えない）。
    pub fn filled(&self) -> bool {
        match self.op.as_str() {
            "empty" | "filled" => true,
            "range" => !self.min.is_empty() || !self.max.is_empty(),
            _ => self.vals.iter().any(|v| !v.is_empty()),
        }
    }

    /// 札の字を、途中で折らない塊に分けた物（値ごと・比べ方の言葉・範囲の両端）。つなぐと札の字になる。
    pub fn chunks(&self) -> Vec<String> {
        let n = self.vals.len();
        let one = |(i, v): (usize, &String)| format!("{}{}", if v.is_empty() { "（空）" } else { v }, if i + 1 < n { "・" } else { "" });
        let mut vals: Vec<String> = self.vals.iter().enumerate().map(one).collect();
        let name = OPS.iter().find(|o| o.0 == self.op).map_or("?", |o| o.1);
        match self.op.as_str() {
            "eq" | "ne" => {
                let mark = if self.op == "eq" { "＝ " } else { "≠ " };
                match vals.first_mut() {
                    Some(v) => v.insert_str(0, mark),
                    None => vals.push(mark.into()),
                }
                vals
            }
            "range" => {
                let (a, b) = (if self.min_inc { "" } else { " ＜" }, if self.max_inc { "" } else { "＜ " });
                match (self.min.is_empty(), self.max.is_empty()) {
                    (false, false) => vec![format!("{}{a}", self.min), format!(" 〜 {b}{}", self.max)],
                    (false, true) => vec![format!("{} {}", if self.min_inc { "≧" } else { "＞" }, self.min)],
                    _ => vec![format!("{} {}", if self.max_inc { "≦" } else { "＜" }, self.max)],
                }
            }
            "empty" | "filled" => vec![name.into()],
            _ => {
                vals.push(format!(" {name}"));
                vals
            }
        }
    }

    fn body(&self) -> Value {
        match self.op.as_str() {
            "empty" | "filled" => json!({"op": self.op}),
            "range" => {
                let mut o = json!({"op": "range", "min": self.min, "max": self.max});
                for (k, on) in [("minInc", self.min_inc), ("maxInc", self.max_inc)] {
                    if !on {
                        o[k] = json!(false);
                    }
                }
                o
            }
            _ => json!({"op": self.op, "v": self.vals}),
        }
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Input {
    pub name: String,
    pub num: bool,
    pub columns: Vec<String>,
}

/// 判定の行。条件は入力の並びと同じ順に持つ（入力の名を替えても付いてくる）。
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Line {
    pub out: String,
    pub when: Vec<Vec<Test>>,
}

/// どれにも当たらないとき。
#[derive(Clone, PartialEq, Debug, Default)]
pub enum Other {
    #[default]
    Keep,
    Blank,
    Text(String),
    Formula(String),
}

impl Other {
    fn of(t: &str, first: &str) -> Self {
        match t.strip_prefix('=') {
            Some(f) if f == format!("[{first}]") => Other::Keep,
            Some(f) => Other::Formula(f.into()),
            None if t.is_empty() => Other::Blank,
            None => Other::Text(t.into()),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Other::Keep => "keep",
            Other::Blank => "blank",
            Other::Text(_) => "text",
            Other::Formula(_) => "formula",
        }
    }

    /// 打つ欄の字（欄の要る形だけ）。
    pub fn typed(&self) -> Option<&str> {
        match self {
            Other::Text(t) | Other::Formula(t) => Some(t),
            _ => None,
        }
    }

    pub fn words(&self) -> String {
        match self {
            Other::Keep => "元の値のまま".into(),
            Other::Formula(f) => format!("={f}"),
            Other::Text(t) => out_words(t),
            Other::Blank => out_words(""),
        }
    }
}

/// 出す値の字。
pub fn out_words(t: &str) -> String {
    if t.is_empty() { "（空欄）" } else { t }.into()
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Draft {
    pub id: Option<i64>,
    pub rev: Value,
    pub preset: bool,
    pub name: String,
    pub inputs: Vec<Input>,
    pub rows: Vec<Line>,
    pub other: Other,
    pub replace: bool,
    pub column: String,
    pub place: String,
    /// 条件を直しているセル（行・入力。保存する物ではない）
    pub cell: Option<(usize, usize)>,
}

impl Draft {
    /// 空の値なら、新しい表。
    pub fn of(v: &Value) -> Self {
        if v["inputs"].is_null() {
            let input = Input { name: "入力".into(), ..Input::default() };
            let row = Line { out: String::new(), when: vec![Vec::new()] };
            return Draft { inputs: vec![input], rows: vec![row], replace: true, place: "end".into(), ..Draft::default() };
        }
        let input = |x: &Value| {
            let columns = arr(&x["columns"]).iter().map(|c| word(c).to_string()).collect();
            Input { name: word(&x["name"]).into(), num: x["type"] == "num", columns }
        };
        let inputs: Vec<Input> = arr(&v["inputs"]).iter().map(input).collect();
        let row = |r: &Value| {
            let when = inputs.iter().map(|i| arr(&r["when"][&i.name]).iter().map(Test::of).collect()).collect();
            Line { out: word(&r["out"]).into(), when }
        };
        let a = &v["apply"];
        Draft {
            id: v["id"].as_i64(),
            rev: v["rev"].clone(),
            preset: v["preset"] == true,
            name: word(&v["name"]).into(),
            rows: arr(&v["rows"]).iter().map(row).collect(),
            other: Other::of(word(&v["other"]), inputs.first().map_or("", |i| &i.name)),
            replace: a["mode"] == "replace",
            column: word(&a["column"]).into(),
            place: Some(word(&a["place"])).filter(|p| !p.is_empty()).unwrap_or("end").into(),
            inputs,
            cell: None,
        }
    }

    /// 直していない（値を入れていない条件は見ない）。
    pub fn same(&self, o: &Draft) -> bool {
        let (mut a, mut b) = (self.body(), o.body());
        // 列の値を作り替える表に、足す列の名前は無い
        for (d, x) in [(self, &mut a), (o, &mut b)] {
            if d.replace {
                x["apply"] = json!("replace");
            }
        }
        a == b
    }

    pub fn body(&self) -> Value {
        let inputs = self.inputs.iter().map(|i| {
            let kind = if i.num { "num" } else { "text" };
            json!({"name": i.name.trim(), "type": kind, "columns": i.columns})
        });
        let inputs: Vec<Value> = inputs.collect();
        let first = self.inputs.first().map_or("", |i| i.name.trim());
        let other = match &self.other {
            Other::Keep => format!("=[{first}]"),
            Other::Blank => String::new(),
            Other::Text(t) => t.clone(),
            Other::Formula(f) => format!("={f}"),
        };
        let apply =
            if self.replace { json!({"mode": "replace"}) } else { json!({"mode": "add", "column": self.column, "place": self.place}) };
        json!({"name": self.name.trim(), "inputs": inputs, "rows": self.rows_body(|_, r| r.out.clone()), "other": other, "apply": apply})
    }

    fn rows_body(&self, out: impl Fn(usize, &Line) -> String) -> Vec<Value> {
        let one = |(i, r): (usize, &Line)| {
            let mut when = Map::new();
            for (input, ts) in self.inputs.iter().zip(&r.when) {
                let ts: Vec<Value> = ts.iter().filter(|t| t.filled()).map(Test::body).collect();
                if !ts.is_empty() {
                    when.insert(input.name.trim().into(), ts.into());
                }
            }
            json!({"when": when, "out": out(i, r)})
        };
        self.rows.iter().enumerate().map(one).collect()
    }

    // ---- 直す ----

    /// 直しているセルの条件。
    pub fn tests(&mut self) -> Option<&mut Vec<Test>> {
        let (r, k) = self.cell?;
        self.rows.get_mut(r)?.when.get_mut(k)
    }

    /// 条件のセルを押す: 開く（不問なら、打つ欄を 1 つ出す）・もう一度で閉じる。
    pub fn tap(&mut self, r: usize, k: usize) {
        let same = self.cell == Some((r, k));
        self.shut();
        if !same {
            self.cell = Some((r, k));
            if let Some(ts) = self.tests().filter(|ts| ts.is_empty()) {
                ts.push(Test::new("eq"));
            }
        }
    }

    /// 条件のセルを閉じる（値を入れなかった条件は外す）。
    pub fn shut(&mut self) {
        if let Some(ts) = self.tests() {
            ts.retain(Test::filled);
        }
        self.cell = None;
    }

    /// 不問にする。
    pub fn any(&mut self) {
        if let Some(ts) = self.tests() {
            ts.clear();
        }
        self.cell = None;
    }

    pub fn drop_row(&mut self, i: usize) {
        self.shut();
        if i < self.rows.len() {
            self.rows.remove(i);
        }
    }

    pub fn add_row(&mut self) {
        self.shut();
        self.rows.push(Line { out: String::new(), when: vec![Vec::new(); self.inputs.len()] });
    }

    pub fn move_row(&mut self, i: usize, down: bool) {
        self.shut();
        let j = if down { i + 1 } else { i.wrapping_sub(1) };
        if i < self.rows.len() && j < self.rows.len() {
            self.rows.swap(i, j);
        }
    }

    pub fn add_input(&mut self) {
        let mut name = format!("入力{}", self.inputs.len() + 1);
        while self.inputs.iter().any(|i| i.name == name) {
            name.push('\'');
        }
        self.inputs.push(Input { name, ..Input::default() });
        for r in &mut self.rows {
            r.when.push(Vec::new());
        }
    }

    /// 入力を外す（行の条件からも外す）。
    pub fn drop_input(&mut self, k: usize) {
        if self.inputs.len() < 2 || k >= self.inputs.len() {
            return;
        }
        self.shut();
        self.inputs.remove(k);
        for r in &mut self.rows {
            r.when.remove(k);
        }
    }

    pub fn rename(&mut self, k: usize, name: &str) {
        let Some(i) = self.inputs.get_mut(k) else { return };
        let was = std::mem::replace(&mut i.name, name.into());
        if matches!(&self.other, Other::Formula(f) if *f == format!("[{was}]")) {
            self.other = Other::Formula(format!("[{name}]"));
        }
    }

    pub fn set_other(&mut self, kind: &str) {
        let first = self.inputs.first().map_or("", |i| &i.name);
        self.other = match (kind, std::mem::take(&mut self.other)) {
            ("blank", _) => Other::Blank,
            ("text", Other::Text(t)) => Other::Text(t),
            ("text", _) => Other::Text("その他".into()),
            ("formula", Other::Formula(f)) => Other::Formula(f),
            ("formula", _) => Other::Formula(format!("[{first}]")),
            _ => Other::Keep,
        };
    }

    /// 欄の値（鍵は name・col・other と、in.番号・out.番号・t.番号.v／min／max）。
    pub fn val(&self, (head, i, part): (&str, usize, &str)) -> String {
        let test = || self.cell.and_then(|(r, k)| self.rows.get(r)?.when.get(k)?.get(i));
        match head {
            "in" => self.inputs.get(i).map_or(String::new(), |x| x.name.clone()),
            "out" => self.rows.get(i).map_or(String::new(), |r| r.out.clone()),
            "col" => self.column.clone(),
            "other" => self.other.typed().unwrap_or("").into(),
            "t" => test().map_or(String::new(), |t| match part {
                "min" => t.min.clone(),
                "max" => t.max.clone(),
                _ => t.typed(),
            }),
            _ => self.name.clone(),
        }
    }

    /// 欄を直す（選ぶ欄の mode・place・else・in.番号.type・t.番号.op も）。
    pub fn set(&mut self, (head, i, part): (&str, usize, &str), v: String) {
        match (head, part) {
            ("in", "type") => self.inputs.iter_mut().skip(i).take(1).for_each(|x| x.num = v == "num"),
            ("in", _) => self.rename(i, v.trim()),
            ("out", _) => self.rows.iter_mut().skip(i).take(1).for_each(|r| r.out.clone_from(&v)),
            ("col", _) => self.column = v,
            ("mode", _) => self.replace = v == "replace",
            ("place", _) => self.place = v,
            ("else", _) => self.set_other(&v),
            ("other", _) => match &mut self.other {
                Other::Text(t) | Other::Formula(t) => *t = v,
                _ => {}
            },
            ("t", _) => {
                let Some(t) = self.tests().and_then(|ts| ts.get_mut(i)) else { return };
                match part {
                    "op" => t.switch(&v),
                    "min" => t.min = v.trim().into(),
                    "max" => t.max = v.trim().into(),
                    _ => t.type_vals(&v),
                }
            }
            _ => self.name = v,
        }
    }

    /// 保存した後の知らせ（others: ほかの表の数・kept: 前の形を履歴に残したか）。
    pub fn saved(&self, others: usize, kept: bool, shared: bool) -> String {
        let kept = if kept { "保存する前の形は履歴に残しました。" } else { "" };
        let far = if shared { "、ほかの PC には数秒で届きます" } else { "ます" };
        let n = self.rows.len();
        format!(
            "✓ 「{}」だけを保存しました（この 1 表・{n} 行。ほかの {others} 表は変えていません）。{kept}この PC の一覧にすぐ効き{far}",
            self.name
        )
    }

    // ---- 見せる ----

    /// 一覧の式での書き方。
    pub fn expr(&self) -> Option<String> {
        let args: Vec<String> = self.inputs.iter().map(|i| format!("[{}]", i.name)).collect();
        (!self.name.is_empty()).then(|| format!("conv('{}', {})", self.name, args.join(", ")))
    }

    /// 試す: 保存する前の表で、値を入れたときの答えと当たった行。値が無ければ None。
    pub fn trial(&self, items: &[Value], vals: &[String]) -> Option<(String, Option<usize>)> {
        if vals.iter().all(String::is_empty) {
            return None;
        }
        const REAL: &str = "\u{1}表";
        const LINE: &str = "\u{1}行";
        let mut all = Map::new();
        for x in items {
            all.insert(word(&x["name"]).into(), x.clone());
        }
        let mut numbered = self.body();
        (numbered["rows"], numbered["other"]) = (self.rows_body(|i, _| format!("={i}")).into(), json!("=-1"));
        all.insert(REAL.into(), self.body());
        all.insert(LINE.into(), numbered);
        let tables = Tables::from_text(&Value::Object(all).to_string());
        let ask = |t: &str| {
            let args: String = (0..self.inputs.len()).map(|i| format!(", [{i}]")).collect();
            let f = Formula::compile(&format!("conv('{t}'{args})")).ok()?;
            let look = |c: &str| V::text(vals.get(c.parse::<usize>().unwrap_or(0)).map_or("", String::as_str));
            Some(String::from_utf16_lossy(&text_of(&f.run(&look, &tables))))
        };
        Some((ask(REAL).unwrap_or_default(), ask(LINE).and_then(|t| t.parse().ok())))
    }
}

/// 左の一覧: 当て方ごとの題と、その表。
pub fn groups(items: &[Value]) -> Vec<(&'static str, Vec<&Value>)> {
    let of = |replace: bool| items.iter().filter(|x| (x["apply"]["mode"] == "replace") == replace).collect::<Vec<_>>();
    let all = [("コードの読み替え（列の値を作り替える）", of(true)), ("判定して列を足す", of(false))];
    all.into_iter().filter(|g| !g.1.is_empty()).collect()
}

/// 時刻の字（2026-11-26T10:42:00 → 11/26 10:42）。
pub fn short_at(t: &str) -> String {
    let n = |a: usize, b: usize| t.get(a..b).and_then(|x| x.parse::<u32>().ok());
    match (n(5, 7), n(8, 10), t.get(11..16)) {
        (Some(m), Some(d), Some(hm)) => format!("{m}/{d} {hm}"),
        _ => String::new(),
    }
}

/// 一覧の札: 同梱のプリセットから直したか（直した・字・説明）。
pub fn chip(hist: &Value, name: &str) -> Option<(bool, String, String)> {
    let s = arr(&hist["state"]).iter().find(|s| s["name"] == name)?;
    if s["edited"] != true {
        return Some((false, "同梱のまま".into(), "同梱のプリセットと同じ中身です".into()));
    }
    let at = word(&s["at"]);
    let what = if s["bundled"] == true { "直した" } else { "足した表" };
    let t = Some(short_at(at)).filter(|t| !t.is_empty()).map_or(what.into(), |t| format!("{what} · {t}"));
    Some((true, t, format!("同梱のプリセットと違います（最後の保存 {at}）")))
}

/// 最後に手で取ったバックアップ。
pub fn last_backup(hist: &Value) -> String {
    let Some(p) = arr(&hist["points"]).iter().find(|p| p["auto"] != true) else { return "まだありません".into() };
    let scope = if p["scope"] == "all" { "全体".into() } else { format!("{} 表", arr(&p["scope"]).len()) };
    format!("{}（{scope}）", short_at(word(&p["at"])))
}

// ---- 当てる列 ----

/// データ元の列 1 つ: 名・値の見本・選んだか・同じ名の列がある、ほかのデータ元の番号。
#[derive(Clone, PartialEq, Debug)]
pub struct Col {
    pub name: String,
    pub samples: String,
    pub on: bool,
    pub also: Vec<usize>,
}

fn has(src: &Value, name: &str) -> bool {
    arr(&src["columns"]).iter().any(|c| norm(word(&c["column"])) == norm(name))
}

/// 名前 name の列があるデータ元の番号。
pub fn homes(srcs: &[Value], name: &str) -> Vec<usize> {
    (0..srcs.len()).filter(|i| has(&srcs[*i], name)).collect()
}

/// データ元 i の列（名前か値で絞る）。
pub fn cols(srcs: &[Value], i: usize, chosen: &[String], find: &str) -> Vec<Col> {
    let (q, mine): (String, Vec<String>) = (norm(find), chosen.iter().map(|c| norm(c)).collect());
    let one = |c: &Value| {
        let (name, n) = (word(&c["column"]).to_string(), norm(word(&c["column"])));
        let samples: Vec<&str> = arr(&c["samples"]).iter().map(word).collect();
        let hit = q.is_empty() || n.contains(&q) || samples.iter().any(|s| norm(s).contains(&q));
        let also = homes(srcs, &name).into_iter().filter(|j| *j != i).collect();
        hit.then(|| Col { on: mine.contains(&n), samples: samples.join("・"), name, also })
    };
    arr(&srcs[i]["columns"]).iter().filter_map(one).collect()
}

/// 列を入れる・外す（同じ意味の名は 1 つだけ）。
pub fn flip(chosen: &mut Vec<String>, name: &str) {
    let n = chosen.len();
    chosen.retain(|c| norm(c) != norm(name));
    if chosen.len() == n && !name.is_empty() {
        chosen.push(name.into());
    }
}

// ---- 取り込む前の違い ----

/// 並びの位置で比べた行の数（消える・増える・変わる）。
fn counts(now: &[Value], then: &[Value]) -> (usize, usize, usize) {
    let (n, m) = (now.len(), then.len());
    let same = |a: &Value, b: &Value| a["out"] == b["out"] && (a["when"] == b["when"] || (blank(&a["when"]) && blank(&b["when"])));
    (n.saturating_sub(m), m.saturating_sub(n), now.iter().zip(then).filter(|(a, b)| !same(a, b)).count())
}

fn blank(w: &Value) -> bool {
    w.as_object().is_none_or(Map::is_empty)
}

/// 取り込む前の確かめの 1 行: 置き換えるか・表の名・言葉。置き換える物を先に並べる。
pub fn incoming(items: &[Value], got: &[Value]) -> Vec<(bool, String, String)> {
    let one = |x: &Value| {
        let (name, rows) = (word(&x["name"]).to_string(), arr(&x["rows"]));
        let Some(now) = items.iter().find(|y| y["name"] == x["name"]) else { return (false, name, format!("{} 行", rows.len())) };
        let was = arr(&now["rows"]);
        let (del, add, chg) = counts(was, rows);
        let say = [(del, "行が消える"), (add, "行が増える"), (chg, "行が変わる")];
        let say: Vec<String> = say.iter().filter(|x| x.0 > 0).map(|(n, t)| format!("{n} {t}")).collect();
        let say = if say.is_empty() { "行は同じ".into() } else { say.join("・") };
        (true, name, format!("{} 行 → {} 行（{say}）", was.len(), rows.len()))
    };
    let mut out: Vec<_> = got.iter().map(one).collect();
    out.sort_by_key(|x| !x.0);
    out
}

// ---- 判定表の列の幅 ----

/// 列ごとの幅（最小・値 1 つの札を折らない・中身と 110 までの見出しが 1 行に入る・長い見出しも 1 行に入る）。0 が番号、1 が出す値、次から条件、最後が行の操作。
#[derive(Clone, Default, Debug)]
pub struct Widths {
    pub lo: Vec<f32>,
    pub one: Vec<f32>,
    pub body: Vec<f32>,
    pub hi: Vec<f32>,
}

/// 入力の名を、折ってよい所（半角ｶﾅとほかの字の境・空白の前）で分けた物。
pub fn name_parts(name: &str) -> Vec<String> {
    let kana = |c: char| ('\u{ff66}'..='\u{ff9f}').contains(&c);
    let mut out = vec![String::new()];
    let mut last = None;
    for c in name.chars() {
        if c.is_whitespace() || last.is_some_and(|l| kana(l) != kana(c)) {
            out.push(String::new());
        }
        out.last_mut().unwrap().push(c);
        last = Some(c);
    }
    out
}

/// 札の塊（chunks）を、幅 room に入る段に分けた物（ws: 塊の幅。段の頭の空白は落とす）。
pub fn rows_of(chunks: &[String], ws: &[f32], room: f32) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    let mut used = 0.;
    for (t, w) in chunks.iter().zip(ws) {
        match rows.last_mut() {
            Some(row) if used + w <= room => {
                row.push_str(t);
                used += w;
            }
            _ => {
                rows.push(t.trim_start().into());
                used = *w;
            }
        }
    }
    rows
}

/// 見えている幅 avail に割り振る。まず全部の最小を取り、値 1 つの札を折らない幅 → 出す値（3 分の 1 まで）→ ほかの列 → 出す値の長い値 → 見出し の順に広げる。
pub fn share(w: &Widths, avail: f32) -> Vec<f32> {
    let mut ws = w.lo.clone();
    let third = (avail / 3.).floor();
    let at = |i: usize, a: f32, b: f32| if i == 1 { a } else { b };
    let goals: [Vec<f32>; 2] = [
        ws.iter().enumerate().map(|(i, v)| at(i, v.max(w.body[i].min(third)), *v)).collect(),
        w.body.iter().enumerate().map(|(i, v)| at(i, 0., *v)).collect(),
    ];
    for goal in [&w.one, &goals[0], &goals[1], &w.body, &w.hi] {
        raise(&mut ws, goal, avail);
    }
    ws
}

/// 足りない分の小さい列から順に目当ての幅まで満たし、満たせない列には残りを足りない分の割合で配る。
fn raise(ws: &mut [f32], goal: &[f32], avail: f32) {
    let mut spare = avail - ws.iter().sum::<f32>();
    let mut order: Vec<usize> = (0..ws.len()).filter(|i| goal[*i] > ws[*i]).collect();
    order.sort_by(|a, b| (goal[*a] - ws[*a]).total_cmp(&(goal[*b] - ws[*b])));
    let short = |ws: &[f32], i: usize| goal[i] - ws[i];
    let fit = order.iter().take_while(|i| {
        let ok = short(ws, **i) <= spare;
        if ok {
            spare -= short(ws, **i);
        }
        ok
    });
    let fit = fit.count();
    for i in &order[..fit] {
        ws[*i] = goal[*i];
    }
    let need: f32 = order[fit..].iter().map(|i| short(ws, *i)).sum();
    for i in &order[fit..] {
        ws[*i] += (short(ws, *i) * spare.max(0.) / need).floor();
    }
}

/// 行の操作を「⋯」の 1 つにまとめるか（最小の幅でも入らない・狭い表で中身が 1 行に入らない）。
pub fn tight(w: &Widths, avail: f32) -> bool {
    let sum = |v: &[f32]| v.iter().sum::<f32>();
    sum(&w.one) > avail || (avail < 900. && sum(&w.body) > avail)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Value {
        json!({"id": 3, "rev": 2, "name": "区分", "preset": true, "other": "その他", "apply": {"mode": "add", "column": "{列}_区分", "place": "after"},
            "inputs": [{"name": "工程", "type": "text", "columns": ["工程", "次工程"]}, {"name": "板厚", "type": "num", "columns": []}],
            "rows": [{"when": {"工程": [{"op": "starts", "v": ["CR", "L"]}], "板厚": [{"op": "range", "min": 1, "max": 2.5, "maxInc": false}]}, "out": "薄い"},
                {"when": {"工程": [{"op": "eq", "v": ["SL"]}]}, "out": "=[板厚] * 2"}]})
    }

    /// 札の字: 塊をつなぐと、今の画面と同じ字になる（値の切れ目・範囲の端を含むか）。
    #[test]
    fn a_condition_reads_as_words() {
        let t = |v: Value| Test::of(&v).chunks();
        assert_eq!(t(json!({"op": "eq", "v": ["A", "", "B"]})), ["＝ A・", "（空）・", "B"]);
        assert_eq!(t(json!({"op": "nstarts", "v": ["T"]})), ["T", " で始まらない"]);
        assert_eq!(t(json!({"op": "range", "min": 1, "max": 2.5, "maxInc": false})), ["1", " 〜 ＜ 2.5"]);
        assert_eq!(t(json!({"op": "range", "min": "8", "minInc": false})), ["＞ 8"]);
        assert_eq!(t(json!({"op": "empty"})), ["空欄"]);
    }

    /// 表の見出しの名は、半角ｶﾅと漢字の境で折る（「ｵｰﾀﾞｰ板 / 厚」と 1 字だけ落とさない）。
    #[test]
    fn a_heading_breaks_between_kana_and_kanji() {
        let p = name_parts("ｵｰﾀﾞｰ板厚");
        assert_eq!(p, ["ｵｰﾀﾞｰ", "板厚"]);
        assert_eq!(rows_of(&p, &[40., 26.], 60.), ["ｵｰﾀﾞｰ", "板厚"]);
        assert_eq!(rows_of(&p, &[40., 26.], 66.), ["ｵｰﾀﾞｰ板厚"]);
        assert_eq!(name_parts("形状区分"), ["形状区分"]);
    }

    /// 札は塊の切れ目でだけ段を替え、どの字も落とさない。
    #[test]
    fn a_long_condition_breaks_between_values() {
        let c = Test::of(&json!({"op": "eq", "v": ["NFCE", "NSCR", "X"]})).chunks();
        assert_eq!(rows_of(&c, &[50., 40., 10.], 100.), ["＝ NFCE・NSCR・X"]);
        assert_eq!(rows_of(&c, &[50., 40., 10.], 95.), ["＝ NFCE・NSCR・", "X"]);
        assert_eq!(rows_of(&c, &[50., 40., 10.], 60.), ["＝ NFCE・", "NSCR・X"]);
        assert_eq!(rows_of(&c, &[50., 40., 10.], 5.).len(), 3);
        let c = Test::of(&json!({"op": "starts", "v": ["T"]})).chunks();
        assert_eq!(rows_of(&c, &[10., 60.], 60.), ["T", "で始まる"]);
    }

    /// 比べ方を替えても打った値は残り、打った字は区切りで分かれる。
    #[test]
    fn typed_values_survive_a_change_of_how() {
        let mut t = Test::new("eq");
        t.type_vals(" A, B・・C、");
        assert_eq!(t.vals, ["A", "B", "C"]);
        t.switch("contains");
        assert_eq!((t.op.as_str(), t.typed().as_str()), ("contains", "A・B・C"));
        t.switch("range");
        assert!(t.vals.is_empty() && !t.filled());
        t.switch("starts");
        assert_eq!(t.vals, [""]);
        t.type_vals("");
        assert_eq!(t.vals, [""]);
    }

    /// 送る本文: 置いた表をそのまま読んで送り返すと、同じ中身になる。
    #[test]
    fn a_table_goes_back_as_it_came() {
        let d = Draft::of(&table());
        let b = d.body();
        assert_eq!((&b["other"], &b["apply"]), (&json!("その他"), &table()["apply"]));
        assert_eq!(b["rows"][0]["when"]["板厚"], json!([{"op": "range", "min": "1", "max": "2.5", "maxInc": false}]));
        assert_eq!(b["rows"][1]["when"], json!({"工程": [{"op": "eq", "v": ["SL"]}]}));
        let new = Draft::of(&Value::Null).body();
        assert_eq!((&new["other"], &new["apply"]), (&json!("=[入力]"), &json!({"mode": "replace"})));
    }

    /// セルを開いただけでは「直した」にしない。閉じると、値の無い条件は外れる。
    #[test]
    fn opening_a_cell_is_not_a_change() {
        let was = Draft::of(&table());
        let mut d = was.clone();
        d.tap(1, 1);
        assert_eq!((d.cell, d.rows[1].when[1].len()), (Some((1, 1)), 1));
        assert!(d.same(&was));
        d.tap(1, 1);
        assert_eq!((d.cell, d.rows[1].when[1].len()), (None, 0));
        d.tap(1, 0);
        assert_eq!((d.rows[1].when[0].len(), d.val(("t", 0, "v")).as_str()), (1, "SL"));
        d.set(("t", 0, "v"), "X・Y".into());
        assert!(!d.same(&was));
        d.any();
        assert!(d.rows[1].when[0].is_empty());
        d.move_row(1, false);
        d.move_row(0, false);
        assert_eq!(d.rows[0].out, "=[板厚] * 2");
        d.drop_row(0);
        assert_eq!((d.rows.len(), d.rows[0].out.as_str()), (1, "薄い"));
    }

    /// 入力の名を替えると、条件と「どれにも当たらないとき」が付いてくる。外すと、行の条件からも外れる。
    #[test]
    fn inputs_keep_their_conditions() {
        let mut d = Draft::of(&table());
        d.set_other("formula");
        assert_eq!(d.other.typed(), Some("[工程]"));
        d.rename(0, "設備");
        assert_eq!(d.other.typed(), Some("[設備]"));
        d.set_other("keep");
        assert_eq!(d.body()["other"], "=[設備]");
        assert_eq!(d.body()["rows"][1]["when"]["設備"][0]["v"][0], "SL");
        d.add_input();
        assert_eq!((d.inputs[2].name.as_str(), d.rows[0].when.len()), ("入力3", 3));
        d.drop_input(0);
        assert_eq!((d.body()["other"].as_str(), d.rows[1].when.iter().flatten().count()), (Some("=[板厚]"), 0));
        d.drop_input(0);
        d.drop_input(0);
        assert_eq!(d.inputs.len(), 1);
    }

    /// 試す: 保存する前の表で、上から当たった行と答えを出す。式の値・ほかの変換表も引ける。
    #[test]
    fn a_trial_tells_the_line_it_hit() {
        let mut d = Draft::of(&table());
        let t = |d: &Draft, a: &str, b: &str| d.trial(&[], &[a.into(), b.into()]);
        assert_eq!(t(&d, "CR2", "2.4"), Some(("薄い".into(), Some(0))));
        assert_eq!(t(&d, "CR2", "2.5"), Some(("その他".into(), None)));
        assert_eq!(t(&d, "SL", "4"), Some(("8".into(), Some(1))));
        assert_eq!(t(&d, "", ""), None);
        d.rows[1].out = "=conv('色', [工程])".into();
        let color = json!({"name": "色", "inputs": [{"name": "x"}], "rows": [{"when": {"x": [{"op": "eq", "v": ["SL"]}]}, "out": "赤"}], "other": ""});
        assert_eq!(d.trial(&[color], &["SL".into(), String::new()]), Some(("赤".into(), Some(1))));
        assert_eq!(out_words(&t(&d, "SL", "").unwrap().0), "（空欄）");
    }

    /// 当てる列: 全角・半角の違う同じ名は 1 つに数え、値でも探せる。ほかのデータ元にもある列が分かる。
    #[test]
    fn columns_are_chosen_across_sources() {
        let c = |n: &str, s: &str| json!({"column": n, "samples": [s]});
        let srcs = [json!({"columns": [c("ｺｰﾄﾞ", "A1"), c("板厚", "2.0")]}), json!({"columns": [c("コード", "B7")]})];
        let mut mine = vec!["コード".to_string()];
        let got = cols(&srcs, 0, &mine, "");
        assert_eq!((got[0].on, got[0].also.clone(), got[1].on, got[1].also.len()), (true, vec![1], false, 0));
        assert_eq!(cols(&srcs, 0, &mine, "2.").len(), 1);
        assert_eq!(homes(&srcs, "ｺｰﾄﾞ"), [0, 1]);
        flip(&mut mine, "ｺｰﾄﾞ");
        assert!(mine.is_empty());
        flip(&mut mine, "板厚");
        assert_eq!(mine, ["板厚"]);
    }

    /// 取り込む前の違い: 置き換える表を先に、行がどれだけ消え・増え・変わるかを言う。
    #[test]
    fn an_import_says_what_it_replaces() {
        let now = [table()];
        let mut cut = table();
        cut["rows"].as_array_mut().unwrap().truncate(1);
        cut["rows"][0]["out"] = json!("厚い");
        let got = incoming(&now, &[json!({"name": "新", "rows": [{}]}), cut, table()]);
        assert_eq!(got[0], (true, "区分".into(), "2 行 → 1 行（1 行が消える・1 行が変わる）".into()));
        assert_eq!(got[1].2, "2 行 → 2 行（行は同じ）");
        assert_eq!(got[2], (false, "新".into(), "1 行".into()));
    }

    /// 列の幅: 余りがあれば出す値から 1 行に入れ、足りなければ分け合い、見えている幅を越えない。
    #[test]
    fn widths_fill_the_room_in_order() {
        let lo = vec![30., 60., 50., 50., 40.];
        let w = Widths { lo: lo.clone(), one: lo, body: vec![30., 200., 120., 300., 40.], hi: vec![30., 200., 150., 300., 40.] };
        assert_eq!(share(&w, 800.), [30., 200., 150., 300., 40.]);
        let got = share(&w, 450.);
        assert_eq!((got[1], got[2]), (150., 120.));
        assert!(got.iter().sum::<f32>() <= 450. && got[3] > 50.);
        assert_eq!(share(&w, 100.), w.lo);
        assert!(tight(&w, 200.) && tight(&w, 600.) && !tight(&w, 900.));
        // 足りないときは、値 1 つの札を折らずに済む列から先に広げる
        let w = Widths { one: vec![30., 60., 80., 110., 40.], ..w };
        let got = share(&w, 270.);
        assert_eq!((got[1], got[2], got[3]), (60., 80., 60.));
    }

    /// 一覧の札と、最後のバックアップ。
    #[test]
    fn a_table_says_if_it_was_changed() {
        let h = json!({"state": [{"name": "A", "edited": true, "bundled": true, "at": "2026-11-26T10:42:00"}, {"name": "B", "edited": false},
            {"name": "C", "edited": true, "at": ""}],
            "points": [{"auto": true}, {"at": "2026-12-01T08:05:00", "scope": ["A", "C"]}]});
        let t = |n: &str| chip(&h, n).map(|c| c.1);
        assert_eq!(
            (t("A").as_deref(), t("B").as_deref(), t("C").as_deref(), t("D")),
            (Some("直した · 11/26 10:42"), Some("同梱のまま"), Some("足した表"), None)
        );
        assert_eq!(last_backup(&h), "12/1 08:05（2 表）");
        assert_eq!(last_backup(&json!({"points": [{"auto": true}]})), "まだありません");
    }
}
