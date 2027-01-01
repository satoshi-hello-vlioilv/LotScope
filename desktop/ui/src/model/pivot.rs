//! 一覧の集計表・グラフ（段 G4-1。今の画面の lotlist-pivot.js）: いまの絞り込みに当たる全件を、行・列・値で集計する。
//! 組み方そのもの（札・まとめ方・値の計算）はダッシュボードの組む所と同じ `compose::Compose` に任せ、ここは一覧だけの事を持つ:
//! 表ごとの覚え・問い合わせの字・形を選んだとき足りない段と値を入れる決まり・月の送り・知らせの字。

use super::compose::{Compose, Fields, Sent, ADDITIVE, LIST_MEASURES};
use super::panel::is_time_dim;
use super::pcalc::{Band, Raws};
use super::ptable::dim_name;
use super::slice::truthy;
use super::visual::{self, Form, GROUPS};
use serde::Serialize;
use serde_json::{json, Map, Value};

/// 覚えの名前（範囲〈表の名前〉ごと。今の画面と同じ形）。
pub const KEY: &str = "tpa.lotlist.pivot.v1";
/// 計算列のまとまりを畳む覚えの、この画面の名前（tpa.calcfold.v1 の中）。
pub const FOLD: &str = "pivot";
/// 行ごとの分かれ方（四分位・密度）も頼む形。
const BOXY: [&str; 3] = ["box", "violin", "xbar"];

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

/// 何も組んでいない形（blank）。
fn blank() -> Value {
    json!({"view": "list", "rows": [], "cols": [], "measures": [], "chart": "time", "sub": true, "grand": true, "chartAt": 0,
           "split": false, "labels": false, "month": "", "preset": null})
}

/// カラムの役（すぐに形を替えるとき、足りない段と値に入れる物）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roles {
    pub date: Option<String>,
    pub weight: Option<String>,
    pub num2: Option<String>,
    pub few1: Option<String>,
    pub few2: Option<String>,
    pub lot: Option<String>,
}

/// 組んでいる集計表。
#[derive(Default)]
pub struct Pivot {
    /// 集計表を見ているか（偽は一覧）
    pub on: bool,
    /// どの表の組み方か
    pub scope: String,
    pub comp: Compose,
    /// 当てた組み方（プリセット）の印。ここでは持ち回るだけ
    preset: Value,
    /// 読んだカラムの手がかりが、どの表・どの写し・どの計算列の物か
    pub sig: String,
    /// 計算の無い総計の覚え（値の計算の「前 → 後」）
    pub raws: Raws,
    /// raws を覚えたときの絞り込みと月（替わったら捨てる: 絞る前の総計を「計算の前」に出さない）
    raws_for: String,
    /// 答え（列の名前のまま）と、表示名に替えた答え
    pub answer: Option<Value>,
    pub shown: Option<Value>,
    pub err: String,
    /// 読み直している間（前の答えを淡く出しておく）
    pub busy: bool,
    /// いまの答えを描いた形（パネルの形）
    look: Value,
    /// 「グラフの形」を開いているか
    pub pick: bool,
}

/// 月を送る口（◀ 月 ▶）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Months {
    /// いまの月（空はすべて）と選び（鍵・字）
    pub cur: String,
    pub list: Vec<(String, String)>,
    /// ◀ ▶ の行き先（端は None）
    pub prev: Option<String>,
    pub next: Option<String>,
}

/// グラフの形の選び 1 つ（形と、いまの組み方に向くか）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pick {
    pub form: Form,
    pub fit: bool,
}

/// 見せる値（表の中身は `ptable::Sheet`・図は `screen::Body`）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Vm {
    pub fields: Fields,
    pub sent: Sent,
    pub sub: bool,
    pub grand: bool,
    /// すべて外す（組んでいる物があるときだけ押せる）
    pub clear: bool,
    pub band: Option<Band>,
    pub chart: Form,
    /// 開いている「グラフの形」（目的ごと）
    pub picks: Vec<(String, Vec<Pick>)>,
    /// グラフにする値（値が 2 つ以上で、1 つの値を描く形のとき）: いまの番号と名前
    pub at: Option<(usize, Vec<String>)>,
    /// 時系列を選んでいるが、行の 1 段目が日付でないので縦棒で描いている（ボタンの字と絵で言う）
    pub bars: bool,
    /// 数値ラベル（図があるとき）・月で区切る（行の 1 段目が日のとき）・月の送り
    pub labels: Option<bool>,
    pub split: Option<bool>,
    pub months: Option<Months>,
    /// ヒストグラムの区間の幅と、自動で決めた幅か
    pub bin: Option<(f64, bool)>,
    /// 知らせ（読めない訳・切った数）と、行が無いときか
    pub notes: Vec<String>,
    pub empty: bool,
    pub busy: bool,
    pub hint: String,
}

/// 月の字（2026-10 → 2026年10月）。
pub fn month_name(k: &str) -> String {
    let n = |t: Option<&str>| t.and_then(|t| t.parse::<u32>().ok());
    match (n(k.get(..4)), n(k.get(5..7))) {
        (Some(y), Some(m)) => format!("{y}年{m}月"),
        _ => k.to_string(),
    }
}

/// 日の段か（isDay: 月の段をその上に足せる）。
fn is_day(d: &Value) -> bool {
    match s(d, "column") {
        "@workday" => s(d, "part").is_empty(),
        c => !c.starts_with('@') && s(d, "part") == "date",
    }
}

pub(super) fn comma(n: u64) -> String {
    super::fmt::num(n as f64)
}

/// 覚えの範囲から、組み方の元（作業実績か、品質などの一覧か）。
pub fn source_of(scope: &str) -> &'static str {
    if scope.starts_with("wl:") {
        "work"
    } else {
        "lot"
    }
}

/// 作業実績だけの段（作業日・直）。
fn specials(basis: &str) -> Value {
    let day = dim_name(&json!({"column": "@workday"}), &json!({"basis": basis}));
    json!([
        {"column": "@workday", "name": day, "hint": "作業開始の日"},
        {"column": "@shift", "name": "直", "hint": "勤務体系の直"}
    ])
}

/// 段・値の列の名前を、表示名に替えた物。
fn named(v: &Value, label: &dyn Fn(&str) -> String) -> Value {
    let mut v = v.clone();
    if let Some(c) = v["column"].as_str().filter(|c| !c.is_empty()).map(label) {
        v["column"] = json!(c);
    }
    v
}

impl Pivot {
    /// 覚え（all は覚えの全部）から、この表の組み方を読む。
    pub fn load(all: &Value, scope: &str) -> Self {
        let mut st = blank();
        if let (Some(o), Some(have)) = (st.as_object_mut(), all[scope].as_object()) {
            for (k, v) in have {
                o.insert(k.clone(), v.clone());
            }
        }
        let mut body = Map::new();
        for k in ["rows", "cols", "measures", "sub", "grand", "chartAt", "split", "labels", "month"] {
            let keep = match k {
                "rows" | "cols" | "measures" if !st[k].is_array() => json!([]),
                _ => st[k].clone(),
            };
            body.insert(k.into(), keep);
        }
        let comp = Compose {
            list: true,
            p: json!({"visual": st["chart"], "source": source_of(scope), "fmt": {}, "body": body}),
            ..Default::default()
        };
        Self { on: s(&st, "view") == "pivot", scope: scope.into(), comp, preset: st["preset"].clone(), ..Default::default() }
    }

    /// いまの組み方（保存した見方に入れる形。覚えの 1 つの表の分と同じ）。
    pub fn state(&self) -> Value {
        self.keep(&Value::Null)[&self.scope].clone()
    }

    /// 組み方の、比べる所（見ている方・行・列・値・図の形）。無い項は、まだ何も組んでいない形で補う。
    pub fn sign(st: &Value) -> Value {
        let st = Self::load(&json!({"x": st}), "x").state();
        json!([st["view"], st["rows"], st["cols"], st["measures"], st["chart"]])
    }

    /// 覚えに書く形（ほかの表の分・知らない印はそのまま）。
    pub fn keep(&self, all: &Value) -> Value {
        let mut m = all.as_object().cloned().unwrap_or_default();
        let mut st = m.get(&self.scope).and_then(Value::as_object).cloned().unwrap_or_default();
        st.insert("view".into(), json!(if self.on { "pivot" } else { "list" }));
        st.insert("chart".into(), self.comp.p["visual"].clone());
        st.insert("preset".into(), self.preset.clone());
        for (k, v) in self.body().as_object().into_iter().flatten() {
            st.insert(k.clone(), v.clone());
        }
        m.insert(self.scope.clone(), Value::Object(st));
        Value::Object(m)
    }

    pub fn body(&self) -> &Value {
        &self.comp.p["body"]
    }

    fn rows(&self) -> &[Value] {
        arr(&self.body()["rows"])
    }

    fn measures(&self) -> &[Value] {
        arr(&self.body()["measures"])
    }

    pub fn chart(&self) -> &str {
        s(&self.comp.p, "visual")
    }

    /// 作業実績の集計表か（作業日・直の段が使える）。
    pub fn is_work(&self) -> bool {
        s(&self.comp.p, "source") == "work"
    }

    /// 作業開始の列と日付の数え方（作業実績だけ。問い合わせと、作業日の名に効く）。
    pub fn set_beside(&mut self, xs: &[(&'static str, String)]) {
        for k in ["basis", "start"] {
            self.comp.p[k] = xs.iter().find(|x| x.0 == k).map_or(Value::Null, |x| json!(x.1));
        }
        if self.is_work() {
            if let Some(f) = self.comp.fields.as_mut() {
                f["special"] = specials(s(&self.comp.p, "basis"));
            }
        }
    }

    pub fn has_rows(&self) -> bool {
        !self.rows().is_empty()
    }

    /// 読んだカラムの手がかりを入れる: 一覧が日付とみる列に印を付け、表示名を添える（組む所と同じ部品が読む形）。
    pub fn set_fields(&mut self, d: &Value, dates: &[String], label: &dyn Fn(&str) -> String, calc: Option<&Value>) {
        let mut fs = arr(&d["fields"]).to_vec();
        for f in &mut fs {
            let c = s(f, "column").to_string();
            f["date"] = json!(dates.contains(&c) || truthy(&f["calc"]) && truthy(&f["date"]));
            f["label"] = json!(label(&c));
        }
        let special = if self.is_work() { specials(s(&self.comp.p, "basis")) } else { json!([]) };
        self.comp.fields = Some(json!({"special": special, "fields": fs}));
        self.comp.p["calc"] = calc.cloned().unwrap_or(Value::Null);
        self.comp.err.clear();
    }

    /// この表のカラム。
    pub fn columns(&self) -> Vec<String> {
        self.comp.all_fields().iter().filter(|f| !truthy(&f["error"])).map(|f| s(f, "column").to_string()).collect()
    }

    /// 月で区切れるか（行の 1 段目が日の段）。
    pub fn can_month(&self) -> bool {
        self.rows().first().is_some_and(is_day)
    }

    /// 集計の問い合わせの字（base は一覧と同じ絞り込み）。
    pub fn query(&self, base: &str) -> String {
        let b = self.body();
        let mut rows = self.rows().to_vec();
        if truthy(&b["split"]) && self.can_month() {
            rows.insert(0, json!({"column": rows[0]["column"], "part": "ym"}));
        }
        let ms = if self.measures().is_empty() { json!([{"agg": "count"}]) } else { b["measures"].clone() };
        let text = [json!(rows).to_string(), b["cols"].to_string(), ms.to_string()];
        let mut q = vec![("rows", text[0].as_str()), ("cols", text[1].as_str())];
        if self.can_month() && !s(b, "month").is_empty() {
            q.push(("month", s(b, "month")));
        }
        q.push(("measures", &text[2]));
        if BOXY.contains(&self.chart()) {
            if let Some(m) = self.measures().iter().find(|m| self.is_num_measure(m)) {
                q.push(("box", s(m, "column")));
            }
        }
        if self.is_work() {
            q.extend(["basis", "start"].into_iter().map(|k| (k, s(&self.comp.p, k))).filter(|x| !x.1.is_empty()));
        }
        let calc = self.comp.p["calc"].to_string();
        if truthy(&self.comp.p["calc"]) {
            q.push(("calc", &calc));
        }
        [base, &crate::api::q(&q)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("&")
    }

    /// これから base の絞り込みで集計する（計算の前の総計は、同じ絞り込みの物だけを使う。sig … 表・写し・計算列の印: 計算列の式を
    /// 替えた後・取り込み直した後も、前の数を残さない）。
    pub fn narrowed(&mut self, sig: &str, base: &str) {
        // 月は、送るとき（行の 1 段目が日の段のとき）だけ効き、その列の月になる
        let month = Some(s(self.body(), "month")).filter(|m| self.can_month() && !m.is_empty());
        let month = month.map(|m| format!("{m} {}", self.rows()[0]["column"]));
        let now = format!("{sig}\u{1}{base}\u{1}{month:?}");
        if self.raws_for != now {
            self.raws.clear();
            self.raws_for = now;
        }
    }

    /// 表に並ぶ行と列を決める物の印（絞り込み・月・段。値の計算や桁を替えただけなら同じ）。
    pub fn rows_sig(&self) -> String {
        let b = self.body();
        format!("{}\u{1}{}\u{1}{}\u{1}{}", self.raws_for, b["rows"], b["cols"], b["split"])
    }

    fn is_num_measure(&self, m: &Value) -> bool {
        !s(m, "column").is_empty() && self.comp.is_num(s(m, "column"))
    }

    /// 答えを入れる（計算の前の総計を覚え、表に出す名前を表示名にした写しを作る）。
    pub fn set_answer(&mut self, d: Value, label: &dyn Fn(&str) -> String) {
        super::pcalc::remember(&mut self.raws, &d);
        self.answer = Some(d);
        self.rename(label);
        (self.busy, self.err) = (false, String::new());
        self.hold_look();
    }

    /// 表示名を当て直す（表示名だけを替えたとき、読み直さない）。
    pub fn rename(&mut self, label: &dyn Fn(&str) -> String) {
        self.shown = self.answer.as_ref().map(|d| {
            let mut d = d.clone();
            let all = |v: &Value| Value::Array(arr(v).iter().map(|x| named(x, label)).collect());
            d["dims"]["rows"] = all(&d["dims"]["rows"]);
            d["dims"]["cols"] = all(&d["dims"]["cols"]);
            d["measures"] = all(&d["measures"]);
            d
        });
    }

    /// 図と表を描くパネルの形（組む所の字を持ち込まない: 書式は既定）。
    /// 答えを待つ間は、いまの答えを取ったときの形のまま（前の答えに新しい組み方を当てると、図が一瞬ほかの値になる）。
    pub fn panel(&self) -> Value {
        if self.busy && !self.look.is_null() {
            return self.look.clone();
        }
        self.look_now()
    }

    /// いまの形を覚える（答えが着いた・見せ方だけを替えた）。
    pub fn hold_look(&mut self) {
        if !self.busy {
            self.look = self.look_now();
        }
    }

    fn look_now(&self) -> Value {
        // 年をまたぐ日の目盛りは年も書く（4/15 が 2 つ並び、どの年か分からなかった）
        let year = |k: &Value| k.as_str().and_then(|k| k.get(..4)).map(str::to_string);
        let days = self.shown.as_ref().map(|d| arr(&d["orders"][0])).filter(|_| {
            let rows = arr(&self.body()["rows"]);
            rows.first().is_some_and(|r| s(r, "part") == "date")
        });
        let years: Vec<String> = days.into_iter().flatten().filter_map(year).collect();
        let fmt = if years.first() != years.last() { json!({"xdate": "ymd"}) } else { json!({}) };
        let (source, basis) = (&self.comp.p["source"], &self.comp.p["basis"]);
        json!({"visual": self.comp.p["visual"], "source": source, "basis": basis, "list": true, "body": self.body(), "fmt": fmt})
    }

    /// 全部外す（行・列・値・月）。
    pub fn clear(&mut self) {
        for (k, v) in [("rows", json!([])), ("cols", json!([])), ("measures", json!([])), ("month", json!(""))] {
            self.comp.p["body"][k] = v;
        }
        self.preset = Value::Null;
        self.comp.pc_bad.clear();
    }

    /// 組み方を当てる（body は `pvpreset::body_of` の形・key は当てた組み方の印）。月の選びは外す。
    pub fn wear(&mut self, body: &Value, key: &Value) {
        self.comp.p["visual"] = body["chart"].clone();
        for (k, v) in body.as_object().into_iter().flatten().filter(|x| x.0 != "chart") {
            self.comp.p["body"][k] = v.clone();
        }
        self.comp.p["body"]["month"] = json!("");
        self.comp.pc_bad.clear();
        self.preset = key.clone();
    }

    /// 当てた組み方の印だけを替える（いまの形で保存した・上書きした）。
    pub fn mark(&mut self, key: &Value) {
        self.preset = key.clone();
    }

    /// 表の列を集計表に置く（一覧の「集計表で値に置く」。今の画面の useCalc）: 数の列は合計を値に・字の列は行に。
    /// 行が空なら、種類の少ない列（無ければ日付の列）を行に置く（行が無いと集計表は何も出さない）。→ 知らせ（Err は置けない訳）。
    pub fn place(&mut self, col: &str, lot: &str, label: &dyn Fn(&str) -> String) -> Result<String, String> {
        let name = label(col);
        if !self.comp.all_fields().iter().any(|f| s(f, "column") == col && !truthy(&f["error"])) {
            return Err(format!("「{name}」は式が読めないので集計できません"));
        }
        let dim = |c: &str| json!({"column": c, "part": self.comp.default_part(c)});
        let has = |xs: &[Value]| xs.iter().any(|x| s(x, "column") == col);
        let (mut rows, mut ms) = (self.rows().to_vec(), self.measures().to_vec());
        let mut out = String::new();
        let said = if self.comp.is_num(col) {
            if rows.is_empty() {
                let r = self.roles(lot);
                rows.extend(r.few1.or(r.date).map(|c| dim(&c)));
            }
            if !has(&ms) {
                for mut m in ms.drain(..(ms.len() + 1).saturating_sub(LIST_MEASURES)) {
                    m["column"] = json!(label(s(&m, "column")));
                    out = format!("（値は {LIST_MEASURES} つまでなので「{}」を外しました）", super::compose::meas_label(&m));
                }
                ms.push(json!({"agg": "sum", "column": col}));
            }
            format!("「{name}」の合計を値に置きました{out}")
        } else {
            let cols: Vec<Value> = arr(&self.body()["cols"]).iter().filter(|d| s(d, "column") != col).cloned().collect();
            if !has(&rows) {
                if rows.len() >= super::compose::MAX_DIMS {
                    return Err(format!("行の段は {} つまでです。1 つ外してから、もう一度押してください", super::compose::MAX_DIMS));
                }
                rows.push(dim(col));
            }
            self.comp.p["body"]["cols"] = json!(cols);
            format!("「{name}」を行に置きました")
        };
        self.comp.p["body"]["rows"] = json!(rows);
        self.comp.p["body"]["measures"] = json!(ms);
        Ok(said)
    }

    /// 印（sub・grand・labels・split）を入れる／外す。→ 読み直しが要るか。
    pub fn toggle(&mut self, k: &str) -> bool {
        let on = truthy(&self.body()[k]);
        self.comp.p["body"][k] = json!(!on);
        k == "split"
    }

    pub fn set_month(&mut self, k: &str) {
        self.comp.p["body"]["month"] = json!(k);
    }

    pub fn set_at(&mut self, i: usize) {
        self.comp.p["body"]["chartAt"] = json!(i);
    }

    /// ヒストグラムの、いまの区間の幅と自動か。
    pub fn bin(&self) -> Option<(f64, bool)> {
        let b = self.answer.as_ref().filter(|_| self.chart() == "hist")?["bins"].get(0)?;
        Some((b["width"].as_f64()?, truthy(&b["auto"])))
    }

    /// 区間の幅を決める（None・0 以下・読めない字は自動に戻す）。→ 替わったか。
    pub fn set_bin(&mut self, w: Option<f64>) -> bool {
        let Some((now, auto)) = self.bin() else { return false };
        let w = w.filter(|w| w.is_finite() && *w > 0.);
        if w.map_or(auto, |w| w == now) {
            return false;
        }
        let mut d = json!({"column": self.rows()[0]["column"], "part": "bin"});
        if let Some(w) = w {
            d["width"] = json!(w);
        }
        self.comp.p["body"]["rows"][0] = d;
        true
    }

    /// カラムの役を当てる（roles）。lot は一覧のロット番号の列。
    pub fn roles(&self, lot: &str) -> Roles {
        let fs = self.comp.all_fields();
        let col = |f: &&Value| s(f, "column").to_string();
        let date = |f: &Value| self.comp.is_date(s(f, "column"));
        let has = |f: &&Value, ws: &[&str]| ws.iter().any(|w| s(f, "column").contains(w));
        let kinds = |f: &Value| f["kinds"].as_u64().unwrap_or(0);
        let nums: Vec<&Value> = fs.iter().filter(|f| truthy(&f["numeric"]) && !date(f)).collect();
        // 名前から当てる: 量（重量 → 数量・長さ → 初めの数）と、2 つ目の数（厚・幅 → 残りの初め）
        let by = |xs: &[&Value], tries: &[&[&str]]| -> Option<String> {
            tries.iter().find_map(|ws| xs.iter().find(|f| has(f, ws))).or(xs.first()).map(col)
        };
        let weight = by(&nums, &[&["重量", "重さ", "質量"], &["数量", "長さ", "枚数"]]);
        let rest: Vec<&Value> = nums.into_iter().filter(|f| Some(col(f)) != weight).collect();
        let num2 = by(&rest, &[&["厚", "幅", "長さ", "速度"]]);
        let mut few: Vec<&Value> = fs.iter().filter(|f| !truthy(&f["numeric"]) && !date(f) && (2..=12).contains(&kinds(f))).collect();
        few.sort_by_key(|f| kinds(f));
        let lot = if lot.is_empty() {
            fs.iter().find(|f| s(f, "column").contains("ロット") && kinds(f) > 12).as_ref().map(col)
        } else {
            Some(lot.to_string())
        };
        Roles {
            date: fs.iter().find(|f| date(f)).as_ref().map(col),
            weight,
            num2,
            few1: few.first().map(col),
            few2: few.get(1).map(col),
            lot,
        }
    }

    /// 形を選ぶ（setChart）: いまの組み方に足りない段・値を入れて、入れた物を知らせる。
    /// Ok((読み直しが要るか, 知らせ))・Err(できない訳。何も変えない)。
    pub fn set_chart(&mut self, k: &str, lot: &str, label: &dyn Fn(&str) -> String) -> Result<(bool, String), String> {
        let r = self.roles(lot);
        let was = self.chart().to_string();
        let (rows, cols, ms) = (self.rows().to_vec(), arr(&self.body()["cols"]).to_vec(), self.measures().to_vec());
        let (mut to_rows, mut to_cols, mut to_ms) = (None::<Vec<Value>>, None::<Vec<Value>>, None::<Vec<Value>>);
        let mut said: Vec<String> = Vec::new();
        let form = visual::name(k).to_string();
        let whole = |c: &String| json!({"column": c, "part": ""});
        let word = |d: &Value| dim_name(&named(d, label), &self.comp.p);
        let avg = |c: &String| json!({"agg": "avg", "column": c});
        let count = || json!({"agg": "count"});
        let is_num = |m: &&Value| self.is_num_measure(m);
        let nums = ms.iter().filter(is_num).count();
        let is_time = |d: Option<&Value>| d.is_some_and(is_time_dim);
        let is_bin = |d: Option<&Value>| d.is_some_and(|d| s(d, "part") == "bin");
        let time = match self.is_work() {
            true => Some(json!({"column": "@workday", "part": ""})),
            false => r.date.as_ref().map(|c| json!({"column": c, "part": "date"})),
        };
        let few = r.few1.as_ref().map(whole);
        if k == "hist" && !is_bin(rows.first()) {
            let first = rows.iter().map(|d| s(d, "column")).find(|c| self.comp.is_num(c));
            let first = first.or_else(|| ms.iter().map(|m| s(m, "column")).find(|c| !c.is_empty()));
            let Some(c) = first.map(str::to_string).or_else(|| r.weight.clone()) else {
                return Err("ヒストグラムにできる数のカラムがありません".into());
            };
            said.push(format!("「{}」を区間に分けて、件数のヒストグラムにしました", label(&c)));
            (to_rows, to_cols, to_ms) = (Some(vec![json!({"column": c, "part": "bin"})]), Some(vec![]), Some(vec![count()]));
        }
        if BOXY.contains(&k) && nums == 0 {
            let Some(w) = &r.weight else { return Err(format!("{form}にできる数のカラムがありません")) };
            to_ms = Some([avg(w)].into_iter().chain(ms.iter().cloned()).take(LIST_MEASURES).collect());
            said.push(format!("値に「{}」の平均を入れ、その分かれ方を描きます", label(w)));
        }
        let adds = !ms.is_empty() && ms.iter().all(|m| ADDITIVE.contains(&s(m, "agg")));
        if matches!(k, "sankey" | "treemap") && !adds {
            to_ms = Some(vec![count()]);
            said.push("値を件数にしました（流れ・内訳は足し上げる値で描きます）".into());
        }
        if k == "sankey" && rows.len() < 2 && cols.is_empty() {
            let mut base = if rows.is_empty() { few.iter().cloned().collect() } else { rows.clone() };
            let next = [&r.few2, &r.few1].into_iter().flatten().find(|c| !base.iter().any(|d| s(d, "column") == *c)).map(whole);
            if let (false, Some(n)) = (base.is_empty(), next) {
                said.push(format!("行に「{}」→「{}」の 2 段を入れました（から → へ）", word(&base[0]), word(&n)));
                base.push(n);
                to_rows = Some(base);
            }
        }
        if let ("swimlane", true, Some(t)) = (k, rows.len() < 2 && cols.is_empty(), &time) {
            let lane = rows.first().filter(|d| !is_time_dim(d)).or(few.as_ref());
            if let Some(l) = lane {
                said.push(format!("行に「{}」（レーン）と「{}」（横）を入れました", word(l), word(t)));
                to_rows = Some(vec![l.clone(), t.clone()]);
            }
        }
        if let ("xbar", false, Some(t)) = (k, is_time(rows.first()), &time) {
            said.push(format!("行を「{}」にしました（日ごとの群の平均と範囲）", word(t)));
            to_rows = Some(vec![t.clone()]);
        }
        if matches!(k, "diag45" | "bubble" | "scatter") && nums < 2 {
            let (Some(a), Some(b)) = (&r.weight, &r.num2) else {
                return Err(format!("{form}にできる数のカラムが 2 つありません"));
            };
            let bubble = k == "bubble";
            to_ms = Some([avg(a), avg(b)].into_iter().chain(bubble.then(count)).collect());
            let (tail, end) = match k {
                "bubble" => ("・件数（円の大きさ）", ""),
                "scatter" => ("", "（1 つ目＝横・2 つ目＝縦）"),
                _ => ("", ""),
            };
            said.push(format!("値を「{}」と「{}」の平均{tail}にしました{end}", label(a), label(b)));
            if let (true, Some(l)) = (rows.is_empty(), &r.lot) {
                to_rows = Some(vec![whole(l)]);
                said.push("行はロットごと".into());
            }
        } else if k == "bubble" && ms.len() < 3 {
            to_ms = Some(ms.iter().cloned().chain([count()]).collect());
            said.push("円の大きさに件数を足しました".into());
        }
        // 行が無いか、ヒストグラムの区間の段のまま別の形にしたとき（区間は形の都合で入れた物）は、その形に向く段に替える
        if (rows.is_empty() || (k != "hist" && is_bin(rows.first()) && was == "hist")) && to_rows.is_none() {
            let want = match k {
                "control" | "line" | "time" => &time,
                "pareto" | "donut" | "stack" | "stack100" | "hstack" | "hstack100" | "box" | "column" | "bar" | "heat" => &few,
                _ => &None,
            };
            if let Some(d) = want {
                said.push(format!("行に「{}」を入れました", word(d)));
                to_rows = Some(vec![d.clone()]);
            }
        }
        if k == "heat" && cols.is_empty() {
            let now = to_rows.as_ref().unwrap_or(&rows);
            let free = [&r.few1, &r.few2].into_iter().flatten().find(|c| !now.iter().any(|d| s(d, "column") == *c)).map(whole);
            if let Some(d) = free {
                said.push(format!("列に「{}」を入れました", word(&d)));
                to_cols = Some(vec![d]);
            }
        }
        // 頼む中身が替わるときだけ読み直す（箱ひげは四分位も頼む）
        let asks = to_rows.is_some() || to_cols.is_some() || to_ms.is_some() || BOXY.contains(&k) != BOXY.contains(&was.as_str());
        self.comp.p["visual"] = json!(k);
        for (key, v) in [("rows", to_rows), ("cols", to_cols), ("measures", to_ms)] {
            if let Some(v) = v {
                self.comp.p["body"][key] = json!(v);
            }
        }
        let said = if said.is_empty() { String::new() } else { format!("{form}: {}", said.join("。")) };
        Ok((asks, said))
    }

    /// 月の送り（◀ は新しい月から遡り、いちばん新しい側は「すべての月」）。
    fn months(&self) -> Option<Months> {
        let d = self.answer.as_ref()?;
        let have: Vec<String> = arr(&d["months"]).iter().filter_map(Value::as_str).map(str::to_string).collect();
        let cur = s(self.body(), "month").to_string();
        // 月を選んだまま当たる行が無くなっても、すべての月へ戻す口は残す
        if (have.is_empty() && cur.is_empty()) || !self.can_month() {
            return None;
        }
        let mut seq = have.clone();
        seq.push(String::new());
        let at = seq.iter().position(|k| *k == cur);
        let mut list = vec![(String::new(), "すべての月".to_string())];
        let missing = at.is_none().then(|| cur.clone());
        list.extend(have.into_iter().chain(missing).map(|k| (k.clone(), month_name(&k))));
        let go = |i: Option<usize>| i.and_then(|i| seq.get(i)).cloned();
        Some(Months { prev: go(at.and_then(|i| i.checked_sub(1))), next: go(at.map(|i| i + 1)), cur, list })
    }

    /// 知らせ（読めない訳・種類が多くて切った数・答えの添え書き）。
    fn notes(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.err.is_empty() {
            out.push(format!("集計できませんでした: {}", self.err));
        }
        let Some(d) = self.answer.as_ref().filter(|_| self.err.is_empty()) else { return out };
        let cut = |k: &str, n: &str, most: &str| {
            d["truncated"][k].as_u64().filter(|x| *x > 0).map(|x| format!("{n}は {} 種類のうち先頭 {most} 種類", comma(x)))
        };
        let cuts: Vec<String> = [cut("rows", "行", "2,000"), cut("cols", "列", "120")].into_iter().flatten().collect();
        if !cuts.is_empty() {
            out.push(format!("種類が多いので、{}だけを出しています（条件で絞るか、まとめ方を粗くしてください）。", cuts.join("・")));
        }
        if !s(d, "note").is_empty() {
            out.push(s(d, "note").into());
        }
        out
    }

    /// 下の 1 行（hintText。計った時間は出さない）。(r, c) は表の行と列の種類の数。
    pub fn hint(&self, (r, c): (usize, usize)) -> String {
        let Some(d) = &self.shown else { return String::new() };
        let ms: Vec<String> = arr(&d["measures"]).iter().map(super::compose::meas_label).collect();
        let month = match s(d, "month") {
            "" => String::new(),
            m => format!(" ・ {}だけ", month_name(m)),
        };
        let pattern = match s(d, "shiftPattern") {
            "" => String::new(),
            t => format!(" ・ 直: {t}"),
        };
        format!(
            "行 {} × 列 {} ・ {} ・ {} 行から（一覧と同じ絞り込み）{month}{pattern}",
            comma(r as u64),
            comma(c as u64),
            ms.join("・"),
            comma(d["count"].as_u64().unwrap_or(0))
        )
    }

    /// 見せる値。folded は計算列のまとまりを畳んでいるか・size は表の行と列の種類の数。
    pub fn vm(&self, folded: bool, size: (usize, usize), label: &dyn Fn(&str) -> String) -> Vm {
        let b = self.body();
        let mut sent = self.comp.sent_vm();
        for (chips, role) in [(&mut sent.rows, "rows"), (&mut sent.cols, "cols")] {
            chips.iter_mut().zip(arr(&b[role])).for_each(|(c, d)| {
                c.name = match s(d, "column") {
                    x if x.starts_with('@') => dim_name(&json!({"column": x}), &self.comp.p),
                    x => label(x),
                }
            });
        }
        for v in &mut sent.vals {
            if let Some(c) = self.measures().get(v.i).map(|m| s(m, "column")).filter(|c| !c.is_empty()) {
                v.name = label(c);
            }
        }
        let mut band = self.comp.band(self.answer.as_ref(), &self.raws, &Value::Null);
        for x in band.iter_mut().flat_map(|b| &mut b.items) {
            if let Some(m) = self.measures().get(x.i) {
                x.name = super::pcalc::bare_name(&named(m, label));
            }
        }
        let fit = self.comp.fit_info();
        let k = self.chart();
        let form = |x: &visual::Def| Form { k: x.k.into(), n: x.n.into(), on: x.k == k };
        let pick = |x: &visual::Def| Pick { form: form(x), fit: x.fits(&fit) && x.k != k && x.k != "none" };
        let picks = if self.pick {
            GROUPS.iter().map(|(g, n)| (n.to_string(), visual::DEFS.iter().filter(|x| x.g == *g).map(pick).collect())).collect()
        } else {
            Vec::new()
        };
        let names: Vec<String> = match &self.shown {
            Some(d) => arr(&d["measures"]).iter().map(super::compose::meas_label).collect(),
            None => Vec::new(),
        };
        let no_cols = arr(&b["cols"]).is_empty();
        // 行の 1 段目が日付でない時系列は、値を 1 つだけ縦棒で描く
        let bars = k == "time" && self.shown.as_ref().is_some_and(|d| !super::trend::is_time(d));
        let at = (self.has_rows() && names.len() > 1 && (visual::one(k) || bars) && !(no_cols && k == "stack"))
            .then(|| ((b["chartAt"].as_u64().unwrap_or(0) as usize).min(names.len() - 1), names));
        let ready = self.has_rows() && self.answer.is_some();
        Vm {
            fields: self.comp.fields_vm(folded),
            sent,
            sub: truthy(&b["sub"]),
            grand: truthy(&b["grand"]),
            clear: self.has_rows() || !no_cols || !self.measures().is_empty(),
            band,
            chart: Form { k: k.into(), n: visual::name(k).into(), on: true },
            picks,
            at,
            bars,
            // 列の段の無い横棒は、いつも棒の右に数を書く（入れても外しても同じなので出さない）
            labels: (ready && !matches!(k, "none" | "heat" | "swimlane" | "sankey") && !(k == "bar" && no_cols))
                .then(|| truthy(&b["labels"])),
            split: (ready && self.can_month()).then(|| truthy(&b["split"])),
            months: if ready { self.months() } else { None },
            bin: if ready { self.bin() } else { None },
            notes: self.notes(),
            empty: !self.has_rows(),
            busy: self.busy,
            hint: if ready { self.hint(size) } else { String::new() },
        }
    }

    /// 選ぶ欄の選び（文の札の選ぶ欄に、グラフにする値と月を足した物）。
    pub fn opts(&self, name: &str) -> (Vec<super::compose::Opt>, String) {
        let plain = |xs: Vec<(String, String)>| xs.into_iter().map(|(k, n)| (k, n, false, None)).collect();
        match name {
            "pv-month" => self.months().map_or_else(Default::default, |m| (plain(m.list), m.cur)),
            "pv-at" => {
                let names = self.shown.iter().flat_map(|d| arr(&d["measures"])).map(super::compose::meas_label);
                let list = names.enumerate().map(|(i, n)| (i.to_string(), n)).collect();
                (plain(list), self.body()["chartAt"].as_u64().unwrap_or(0).to_string())
            }
            n => super::compose::opts(&self.comp, &n.replacen("pv-", "de-", 1), &[], self.answer.as_ref()),
        }
    }
}

/// 形を選んで足した物の知らせ（終わりまで読めるように）: 1 段に入らなければ、かっこの中（軸の決まり）を省く。
pub fn brief_said(t: &str, room: &dyn Fn(&str) -> bool) -> String {
    let mut out = t.to_string();
    while let (false, Some(a)) = (room(&out), out.find('（')) {
        let Some(b) = out[a..].find('）') else { break };
        out.replace_range(a..a + b + '）'.len_utf8(), "");
    }
    out
}

/// 1 段に入らない知らせを短くする: かっこの中（どうするか）→ 前置き（種類が多いので、）の順に省く。room … その字が 1 段に入るか。
pub fn brief_note(t: &str, room: &dyn Fn(&str) -> bool) -> String {
    if room(t) {
        return t.to_string();
    }
    let Some((head, _)) = t.split_once('（') else { return t.to_string() };
    if room(head) {
        return head.to_string();
    }
    head.split_once('、').map_or(head, |x| x.1).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn same(c: &str) -> String {
        c.to_string()
    }

    fn fields() -> Value {
        json!({"fields": [
            {"column": "ロット番号", "kinds": 900, "many": false},
            {"column": "発生日", "kinds": 40},
            {"column": "設備", "kinds": 8},
            {"column": "不良名", "kinds": 7},
            {"column": "板厚", "numeric": true, "kinds": 60},
            {"column": "重量", "numeric": true, "many": true, "kinds": 1000},
            {"column": "客先", "kinds": 1}
        ]})
    }

    fn pivot(st: Value) -> Pivot {
        let mut p = Pivot::load(&json!({"仕掛": st}), "仕掛");
        p.set_fields(&fields(), &["発生日".into()], &same, None);
        p
    }

    /// 作業実績の集計表: 作業日・直が分ける列に足され、日付の数え方と作業開始の列を尋ねるときに渡す。
    #[test]
    fn 作業実績では作業日と直で分けられる() {
        let mut p = Pivot::load(&json!({"wl:CR1": {"rows": [{"column": "@workday"}], "chart": "bar"}}), "wl:CR1");
        assert!(p.is_work() && !pivot(json!({})).is_work());
        p.set_beside(&[("basis", "cal".into()), ("start", "開始".into())]);
        p.set_fields(&fields(), &["発生日".into()], &same, None);
        let special = &p.comp.fields.as_ref().unwrap()["special"];
        assert_eq!((special[0]["name"].as_str(), special[1]["name"].as_str()), (Some("作業日（太陽暦）"), Some("直")));
        p.set_beside(&[("basis", "work".into())]);
        assert_eq!(p.comp.fields.as_ref().unwrap()["special"][0]["name"], "作業日（現場歴）");
        let q = p.query("");
        assert!(q.contains("basis=work") && !q.contains("start="));
        assert!(!pivot(json!({"rows": [{"column": "設備"}]})).query("").contains("basis="));
    }

    /// 覚え: 無い所は既定・ほかの表の分と知らない印は残る・書いて読むと同じ形。
    #[test]
    fn 表ごとに組み方を覚える() {
        let all = json!({"ほか": {"view": "pivot"}, "仕掛": {"view": "pivot", "rows": [{"column": "設備", "part": ""}], "mine": 1}});
        let mut p = Pivot::load(&all, "仕掛");
        assert!(p.on && p.has_rows());
        assert_eq!((p.chart(), &p.body()["sub"], &p.body()["labels"]), ("time", &json!(true), &json!(false)));
        p.on = false;
        p.toggle("labels");
        let kept = p.keep(&all);
        assert_eq!(kept["ほか"], all["ほか"]);
        assert_eq!((&kept["仕掛"]["view"], &kept["仕掛"]["labels"], &kept["仕掛"]["mine"]), (&json!("list"), &json!(true), &json!(1)));
        assert_eq!(kept["仕掛"]["rows"], all["仕掛"]["rows"]);
        assert!(!Pivot::load(&Value::Null, "新しい表").on);
    }

    /// 年をまたぐ日の図は、横の目盛りに年も書く（同じ年の中は月/日のまま）。
    #[test]
    fn day_ticks_say_the_year_only_across_years() {
        let mut p = pivot(json!({"rows": [{"column": "発生日", "part": "date"}]}));
        let at = |p: &mut Pivot, days: Value| {
            p.shown = Some(json!({"orders": [days, []]}));
            p.panel()["fmt"].clone()
        };
        assert_eq!(at(&mut p, json!(["2025-12-30", "2026-01-04", ""])), json!({"xdate": "ymd"}));
        assert_eq!(at(&mut p, json!(["2026-01-04", "2026-03-01"])), json!({}));
    }

    /// 計算の前の総計は、同じ絞り込み・同じ月の物だけを覚えておく（絞った後も、絞る前の数を「計算の前」に出していた）。
    #[test]
    fn totals_before_the_calc_belong_to_one_filter() {
        let mut p = pivot(json!({"rows": [{"column": "設備", "part": ""}], "measures": [{"agg": "sum", "column": "重量"}]}));
        let d = json!({"measures": [{"agg": "sum", "column": "重量"}], "cells": [{"r": [], "c": [], "v": [4940.0]}], "orders": [[], []]});
        p.narrowed("", "table=x");
        p.set_answer(d, &same);
        p.narrowed("", "table=x");
        assert_eq!(p.raws.len(), 1, "同じ絞り込みなら残る");
        p.narrowed("", "table=x&search=CR1");
        assert!(p.raws.is_empty());
        // 計算列の式を替えた後・取り込み直した後も残さない
        p.raws.insert("a".into(), 1.);
        p.narrowed("式を替えた", "table=x&search=CR1");
        assert!(p.raws.is_empty());
    }

    /// 月を選んだまま当たる行が無くなっても、すべての月へ戻せる。
    #[test]
    fn a_picked_month_without_rows_can_be_left() {
        let of = |month: &str| {
            let mut p = pivot(json!({"rows": [{"column": "発生日", "part": "date"}], "month": month}));
            p.set_answer(json!({"measures": [{"agg": "count"}], "months": [], "cells": [], "orders": [[]]}), &same);
            p.months().map(|m| m.list.into_iter().map(|x| x.0).collect::<Vec<_>>())
        };
        assert_eq!((of("2025-03"), of("")), (Some(vec![String::new(), "2025-03".to_string()]), None));
    }

    /// 段を年月に替える・別の日付の列に替えると、選んだ月は効かない・別の月になるので、計算の前の総計も残さない。
    #[test]
    fn totals_before_the_calc_follow_the_month_really_sent() {
        let mut p = pivot(json!({"rows": [{"column": "発生日", "part": "date"}], "month": "2025-03"}));
        p.narrowed("", "table=x");
        p.raws.insert("a".into(), 1.);
        p.narrowed("", "table=x");
        assert_eq!(p.raws.len(), 1);
        p.comp.p["body"]["rows"][0]["part"] = json!("ym");
        p.narrowed("", "table=x");
        assert!(p.raws.is_empty(), "年月にすると月は送らない");
    }

    /// 答えを待つ間は、前の答えを前の組み方のまま描く（値を外した直後、図が一瞬ほかの値になった）。
    #[test]
    fn the_old_answer_keeps_its_own_shape_while_waiting() {
        let ms = json!([{"agg": "count"}, {"agg": "sum", "column": "重量"}]);
        let mut p = pivot(json!({"rows": [{"column": "設備", "part": ""}], "measures": ms, "chart": "bar", "chartAt": 1}));
        p.set_answer(json!({"dims": {"rows": [], "cols": []}, "measures": ms, "cells": [], "orders": [[]]}), &|c| c.to_string());
        p.comp.p["visual"] = json!("column");
        p.hold_look();
        p.comp.remove_value(0);
        p.busy = true;
        let at = |p: &Pivot| (p.panel()["body"]["chartAt"].clone(), p.panel()["visual"].clone());
        assert_eq!(at(&p), (json!(1), json!("column")));
        p.busy = false;
        assert_eq!(at(&p).0, json!(0));
    }

    /// グラフにする値は、番号でなく値に付いて動く（前の値を外すと、図が黙って隣の値に替わった）。
    #[test]
    fn the_drawn_value_follows_its_value() {
        let ms = json!([{"agg": "count"}, {"agg": "sum", "column": "重量"}, {"agg": "lots"}]);
        let new = || pivot(json!({"rows": [{"column": "設備", "part": ""}], "measures": ms, "chart": "bar", "chartAt": 1}));
        let at = |p: &Pivot| p.body()["chartAt"].as_u64().unwrap();
        let mut p = new();
        p.comp.remove_value(0);
        assert_eq!(at(&p), 0, "前の値を外す");
        let mut p = new();
        p.comp.add_value("@count").unwrap();
        assert_eq!(at(&p), 0, "札をもう一度押して外す");
        let mut p = new();
        p.comp.set_agg(1, "avg");
        p.comp.remove_value(2);
        assert_eq!(at(&p), 1, "集計を替えても・後ろの値を外しても同じ値");
        p.comp.remove_value(1);
        assert_eq!(at(&p), 0, "その値を外したら 1 つ目");
    }

    /// グラフにする値の欄は、値を 1 つだけ描く図のとき（行の 1 段目が日付でない時系列は縦棒で、1 つ目の値しか描かない）。
    #[test]
    fn the_drawn_value_can_be_chosen_when_only_one_is_drawn() {
        let ms = json!([{"agg": "count"}, {"agg": "sum", "column": "重量"}]);
        let at = |col: &str, part: &str, chart: &str| {
            let mut p = pivot(json!({"rows": [{"column": col, "part": part}], "measures": ms, "chart": chart, "chartAt": 1}));
            let d = json!({"measures": ms, "dims": {"rows": [{"column": col, "part": part}], "cols": []}, "cells": [], "orders": [[]]});
            p.set_answer(d, &same);
            p.vm(false, (1, 1), &same).at.map(|x| x.0)
        };
        assert_eq!((at("設備", "", "time"), at("設備", "", "column")), (Some(1), Some(1)));
        assert_eq!((at("発生日", "date", "time"), at("設備", "", "none")), (None, None));
        let bars = |col: &str, part: &str| {
            let mut p = pivot(json!({"rows": [{"column": col, "part": part}], "chart": "time"}));
            p.set_answer(
                json!({"measures": ms, "dims": {"rows": [{"column": col, "part": part}], "cols": []}, "cells": [], "orders": [[]]}),
                &same,
            );
            p.vm(false, (1, 1), &same).bars
        };
        assert_eq!((bars("設備", ""), bars("発生日", "date")), (true, false), "縦棒で描いていることをボタンでも言う");
    }

    /// 列の段の無い横棒は、いつも棒の右に数を書くので「数値ラベル」を出さない（入れても外しても同じだった）。
    #[test]
    fn a_bar_without_columns_hides_the_label_box() {
        let at = |chart: &str, cols: Value| {
            let mut p = pivot(json!({"rows": [{"column": "設備", "part": ""}], "cols": cols, "chart": chart}));
            let d = json!({"measures": [{"agg": "count"}], "dims": {"rows": [{"column": "設備", "part": ""}], "cols": cols}, "cells": [], "orders": [[], []]});
            p.set_answer(d, &same);
            p.vm(false, (1, 1), &same).labels
        };
        let col = json!([{"column": "合金", "part": ""}]);
        assert_eq!((at("bar", json!([])), at("bar", col), at("column", json!([]))), (None, Some(false), Some(false)));
    }

    /// 問い合わせ: 値が無ければ件数・月で区切ると年月の段が上に足る・月は日の段のときだけ・箱ひげは数の列も頼む。
    #[test]
    fn 問い合わせの字() {
        let q = |p: &Pivot| lotscope_core::shell::percent_decode(&p.query("table=x"));
        let mut p = pivot(json!({"rows": [{"column": "発生日", "part": "date"}], "split": true, "month": "2026-10"}));
        assert_eq!(
            q(&p),
            r#"table=x&rows=[{"column":"発生日","part":"ym"},{"column":"発生日","part":"date"}]&cols=[]&month=2026-10&measures=[{"agg":"count"}]"#
        );
        p.comp.p["body"]["rows"] = json!([{"column": "設備", "part": ""}]);
        p.comp.p["body"]["measures"] = json!([{"agg": "lots"}, {"agg": "avg", "column": "重量"}]);
        p.comp.p["visual"] = json!("box");
        let t = q(&p);
        assert!(!t.contains("month=") && !t.contains("\"ym\"") && t.ends_with("&box=重量"), "{t}");
    }

    /// 役: 日付は一覧が日付とみる列・量は名前から・種類の少ない列は少ない順（1 種類は入らない）。
    #[test]
    fn カラムの役() {
        let r = pivot(json!({})).roles("");
        let t = |x: &str| Some(x.to_string());
        assert_eq!(
            r,
            Roles {
                date: t("発生日"), weight: t("重量"), num2: t("板厚"), few1: t("不良名"), few2: t("設備"), lot: t("ロット番号")
            }
        );
    }

    /// 形を選ぶと、足りない段と値を入れて知らせる。入れられないときは何も変えない。
    #[test]
    fn 形に足りない物を入れる() {
        let mut p = pivot(json!({}));
        let label = |c: &str| if c == "不良名" { "欠陥".to_string() } else { c.to_string() };
        assert_eq!(p.set_chart("bar", "", &label), Ok((true, "横棒: 行に「欠陥」を入れました".into())));
        assert_eq!(p.set_chart("pareto", "", &label), Ok((false, String::new())));
        let said = "ヒストグラム: 「重量」を区間に分けて、件数のヒストグラムにしました";
        assert_eq!(p.set_chart("hist", "", &label), Ok((true, said.into())));
        assert_eq!(p.body()["rows"], json!([{"column": "重量", "part": "bin"}]));
        // 形の都合で入れた区間の段は、次の形に向く段へ替わる
        assert_eq!(p.set_chart("time", "", &label), Ok((true, "時系列: 行に「発生日（年月日）」を入れました".into())));
        assert_eq!(p.set_chart("heat", "", &label), Ok((true, "ヒートマップ: 列に「欠陥」を入れました".into())),);
        let mut p = pivot(json!({}));
        let r = p.set_chart("scatter", "", &label).unwrap();
        assert_eq!(r.1, "散布図: 値を「重量」と「板厚」の平均にしました（1 つ目＝横・2 つ目＝縦）。行はロットごと");
        let mut p = pivot(json!({}));
        p.comp.fields = Some(json!({"fields": [{"column": "設備", "kinds": 8}]}));
        assert_eq!(p.set_chart("box", "", &label), Err("箱ひげ図にできる数のカラムがありません".into()));
        assert_eq!(p.chart(), "time");
    }

    /// 計算列を置く: 数は値（合計）・行が空なら種類の少ない列も入る。字は行。もう置いてある列は二重に置かない。読めない式と、段の上限は断る。
    #[test]
    fn a_made_column_is_placed() {
        let label = |c: &str| c.to_string();
        let cols = |p: &Pivot, k: &str| arr(&p.body()[k]).iter().map(|x| s(x, "column").to_string()).collect::<Vec<_>>();
        let mut p = pivot(json!({"measures": []}));
        assert_eq!(p.place("重量", "", &label), Ok("「重量」の合計を値に置きました".into()));
        assert_eq!((cols(&p, "rows"), &p.body()["measures"]), (vec!["不良名".to_string()], &json!([{"agg": "sum", "column": "重量"}])));
        p.place("重量", "", &label).unwrap();
        assert_eq!(p.measures().len(), 1);
        // 値がいっぱいなら、いちばん前の値を外し、外した事を言う
        let full: Vec<Value> = ["avg", "min", "max", "median"].iter().map(|a| json!({"agg": a, "column": "板厚"})).collect();
        let mut p = pivot(json!({"measures": full}));
        let said = p.place("重量", "", &label).unwrap();
        assert!(said.ends_with("（値は 4 つまでなので「板厚の平均」を外しました）") && p.measures().len() == 4, "{said}");
        // 列に置いてある字の列は、行へ移る（同じ列を 2 か所に置かない）
        let mut p = pivot(json!({"rows": [{"column": "不良名", "part": ""}], "cols": [{"column": "設備", "part": ""}]}));
        assert_eq!(p.place("設備", "", &label), Ok("「設備」を行に置きました".into()));
        assert_eq!((cols(&p, "rows"), cols(&p, "cols")), (vec!["不良名".to_string(), "設備".into()], vec![]));
        let full: Vec<Value> = ["設備", "不良名", "発生日"].iter().map(|c| json!({"column": c, "part": ""})).collect();
        let mut p = pivot(json!({"rows": full}));
        assert!(p.place("客先", "", &label).unwrap_err().starts_with("行の段は 3 つまでです"));
        assert_eq!(p.place("無い列", "", &label), Err("「無い列」は式が読めないので集計できません".into()));
        assert_eq!(p.rows().len(), 3);
    }

    /// 月の送り: ◀ は「すべての月」から新しい月へ遡り、いちばん古い月で止まる。答えに無い月を選んでいても選びに残る。
    #[test]
    fn 月を送る() {
        let mut p = pivot(json!({"rows": [{"column": "発生日", "part": "date"}]}));
        p.set_answer(json!({"months": ["2026-08", "2026-09"], "dims": {"rows": [], "cols": []}, "measures": [], "count": 3}), &same);
        let go = |p: &Pivot| p.months().map(|m| (m.prev, m.next)).unwrap();
        assert_eq!(go(&p), (Some("2026-09".into()), None));
        p.set_month("2026-08");
        assert_eq!(go(&p), (None, Some("2026-09".into())));
        p.set_month("2026-01");
        assert_eq!(go(&p), (None, None));
        assert_eq!(p.opts("pv-month").0.last().map(|o| o.1.clone()), Some("2026年1月".into()));
    }

    /// 値は空のままでよく 4 つまで・集計を替えると計算を外す・集計の選びは 4 つ・数でない列に［値］は出ない。
    #[test]
    fn 一覧の値の決まり() {
        let mut p = pivot(json!({"measures": [{"agg": "sum", "column": "重量", "expr": "÷1000", "dec": 2}]}));
        p.comp.set_agg(0, "avg");
        assert_eq!(p.body()["measures"], json!([{"agg": "avg", "column": "重量"}]));
        assert_eq!(p.opts("pv-agg=0").0.iter().map(|o| o.1.as_str()).collect::<Vec<_>>(), ["合計", "平均", "最小", "最大"]);
        p.comp.remove_value(0);
        assert!(p.measures().is_empty());
        for c in ["@lots", "@count", "重量", "板厚"] {
            assert!(p.comp.add_value(c).is_ok(), "{c}");
        }
        p.comp.p["body"]["measures"][3] = json!({"agg": "avg", "column": "板厚"});
        assert_eq!(p.comp.add_value("板厚"), Err("値は 4 つまでです".into()));
        let Fields::Rows { rows, .. } = p.comp.fields_vm(false) else { panic!() };
        let of = |k: &str| rows.iter().find(|r| r.key == k).map(|r| r.btns).unwrap();
        assert_eq!((of("設備")[2], of("重量")[2]), (None, Some(true)));
    }

    /// 切った知らせと、下の 1 行（表示名・選んだ月）。
    #[test]
    fn 知らせと下の行() {
        let mut p = pivot(json!({"rows": [{"column": "設備", "part": ""}]}));
        let d = json!({"dims": {"rows": [{"column": "設備", "part": ""}], "cols": []}, "measures": [{"agg": "sum", "column": "重量"}],
                       "count": 1500, "month": "2026-10", "truncated": {"rows": 2345, "cols": 0}});
        p.set_answer(d, &|c| format!("<{c}>"));
        assert_eq!(p.hint((1200, 1)), "行 1,200 × 列 1 ・ <重量>の合計 ・ 1,500 行から（一覧と同じ絞り込み） ・ 2026年10月だけ");
        assert_eq!(p.notes().len(), 1);
        assert!(p.notes()[0].starts_with("種類が多いので、行は 2,345 種類のうち先頭 2,000 種類だけを"), "{:?}", p.notes());
        p.err = "x".into();
        assert_eq!(p.notes(), ["集計できませんでした: x"]);
    }

    /// 狭い幅では、知らせを語の途中で折らずに短くする。
    #[test]
    fn a_long_note_is_cut_at_a_phrase() {
        let t = "種類が多いので、列は 715 種類のうち先頭 120 種類だけを出しています（条件で絞ってください）。";
        let at = |w: usize| brief_note(t, &|x| x.chars().count() <= w);
        assert_eq!(at(99), t);
        assert_eq!(at(45), "種類が多いので、列は 715 種類のうち先頭 120 種類だけを出しています");
        assert_eq!(at(34), "列は 715 種類のうち先頭 120 種類だけを出しています");
        assert_eq!(brief_note("短くできない", &|_| false), "短くできない");
    }

    /// 形を選んで足した物の知らせは、入らなければかっこの中だけを省く（終わりの「行に何を足したか」を残す）。
    #[test]
    fn what_a_form_added_is_told_to_the_end() {
        let t = "散布図: 値を平均にしました（1 つ目＝横）。行は「ロット番号」にしました";
        assert_eq!(brief_said(t, &|_| true), t);
        assert_eq!(brief_said(t, &|x| x.chars().count() < 30), "散布図: 値を平均にしました。行は「ロット番号」にしました");
        assert_eq!(brief_said("閉じない（字", &|_| false), "閉じない（字");
    }

    /// 区間の幅: 決めると行の段に入り、0・読めない字・空は自動に戻す。同じ幅なら替えない。ヒストグラムのほかでは欄が無い。
    #[test]
    fn 区間の幅を決める() {
        let mut p = pivot(json!({}));
        assert_eq!((p.bin(), p.set_bin(Some(5.))), (None, false));
        p.set_chart("hist", "", &|c: &str| c.to_string()).unwrap();
        p.answer = Some(json!({"bins": [{"width": 500.0, "auto": true}]}));
        assert_eq!(p.bin(), Some((500., true)));
        assert!(!p.set_bin(None) && !p.set_bin(Some(500.)) && !p.set_bin(Some(-1.)));
        assert!(p.set_bin(Some(250.)));
        assert_eq!(p.body()["rows"], json!([{"column": "重量", "part": "bin", "width": 250.0}]));
        p.answer = Some(json!({"bins": [{"width": 250.0, "auto": false}]}));
        assert!(p.set_bin(Some(0.)));
        assert_eq!(p.body()["rows"], json!([{"column": "重量", "part": "bin"}]));
    }
}
