//! 転写・ピッチ計算の画面の見せる値（段 G6-1）。今の画面の static/js/app.js の計算の所と同じ決まり。
//!
//! - 表の行（工程）と条件を持ち、中身の `/api/calculate` へ送る本文を組み、答えからセルの字・印を決める
//! - 空欄なら中身の自動値を出す列（`AUTOS`）・最終設備（KEN）の後の空き行の畳み・発見設備の選び・CSV もここ
//! - 列の定義・並びは `calccol`、取込の結果の 1 行は `lotreport`

use super::calccol::{self, Col, Kind, Memo, View};
use super::fmt::upto;
use super::fmttab::num_text;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};

/// 空欄なら中身が決める列: 名前・出どころの名・自動値の名・出す桁（None は字）・単位・わけ・手入力のときの言葉。
struct Auto {
    key: &'static str,
    source: &'static str,
    auto: &'static str,
    digits: Option<usize>,
    unit: &'static str,
    why: &'static str,
    manual: &'static str,
}

const AUTOS: [Auto; 3] = [
    Auto {
        key: "off_back_m",
        source: "off_back_source",
        auto: "auto_off_back_m",
        digits: Some(1),
        unit: " m",
        why: "エンドバック（自動）: 前工程との重量差から",
        manual: "重量差からの自動値は",
    },
    Auto {
        key: "inner_diameter_mm",
        source: "inner_diameter_source",
        auto: "auto_inner_diameter_mm",
        digits: Some(0),
        unit: " mm",
        why: "内径（自動）: 設備ごとの既定",
        manual: "自動の値は",
    },
    Auto {
        key: "rewind_master",
        source: "rewind_source",
        auto: "auto_rewind_master",
        digits: None,
        unit: "",
        why: "巻取方向（自動）: 設備マスタの値",
        manual: "設備マスタの値は",
    },
];

/// 表の行の、画面が持つ名前と、空の行の値（板厚の差は画面に出さず、取り込んだ値をそのまま送る）。
const BLANK: [(&str, Option<i64>); 15] = [
    ("equipment", None),
    ("unwind", None),
    ("thickness", None),
    ("width", None),
    ("weight", None),
    ("off_front_m", None),
    ("off_back_m", None),
    ("off_front_thickness_mm", Some(0)),
    ("off_back_thickness_mm", Some(0)),
    ("work_date", None),
    ("design_split", Some(1)),
    ("horizontal_split", Some(1)),
    ("vertical_split", Some(1)),
    ("inner_diameter_mm", None),
    ("rewind_master", None),
];
/// まだ実績が無い工程（設計の設備名だけ）で、空欄のままにする名前。
const PLANNED_BLANK: [&str; 6] = ["unwind", "design_split", "horizontal_split", "vertical_split", "off_front_m", "off_back_m"];
/// 最後に入っている設備がこれなら、後ろに工程は来ない（検査）。
const FINAL: [&str; 1] = ["KEN"];
const DEFAULT_ROWS: usize = 25;

/// 表の 1 行（工程）。
#[derive(Clone, Debug, PartialEq)]
pub struct Row(BTreeMap<&'static str, Value>);

impl Default for Row {
    fn default() -> Self {
        Self(BLANK.iter().map(|(k, n)| (*k, n.map_or(json!(""), |n| json!(n)))).collect())
    }
}

impl Row {
    pub fn get(&self, key: &str) -> &Value {
        self.0.get(key).unwrap_or(&Value::Null)
    }

    fn put(&mut self, key: &str, v: Value) {
        if let Some(x) = self.0.get_mut(key) {
            *x = v;
        }
    }

    /// 欄に出す字（数は JS の String(n) と同じ）。
    pub fn text(&self, key: &str) -> String {
        text(self.get(key))
    }

    fn name(&self) -> String {
        self.text("equipment").trim().to_string()
    }

    fn n(&self, key: &str) -> f64 {
        number(self.get(key)).unwrap_or(0.)
    }

    /// 実績がある工程か（設備名と板厚がある。計算に使う行）。
    fn done(&self) -> bool {
        !self.name().is_empty() && self.n("thickness") > 0.
    }

    fn blank(&self, key: &str) -> bool {
        self.text(key).is_empty()
    }
}

/// 字（数は String(n)・字はそのまま・無ければ空）。
fn text(v: &Value) -> String {
    v.as_str().map_or_else(|| num_text(v), str::to_string)
}

/// 数（JS の Number(v)。空・読めない字は None）。
fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| typed(v.as_str()?))
}

/// 打った字の数（数の欄。読めない字は無し）。
fn typed(t: &str) -> Option<f64> {
    t.trim().parse::<f64>().ok().filter(|f| f.is_finite())
}

/// 送る数（整数は整数の字で）。
fn num(f: f64) -> Value {
    if f.fract() == 0. && f.abs() < 1e15 {
        json!(f as i64)
    } else {
        json!(f)
    }
}

/// 表の数の字（toLocaleString("ja-JP")。無ければ空）。
fn shown(v: &Value, digits: usize) -> String {
    number(v).map_or(String::new(), |f| upto(f, digits))
}

/// 無ければ「-」。
fn dash(t: String) -> String {
    if t.is_empty() {
        "-".into()
    } else {
        t
    }
}

/// 左の「解析条件」の欄（打った字のまま持つ）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cond {
    Pitch,
    SoilA,
    SoilB,
    Tol,
}

impl Cond {
    pub const ALL: [Cond; 4] = [Cond::Pitch, Cond::SoilA, Cond::SoilB, Cond::Tol];

    pub fn key(self) -> &'static str {
        match self {
            Cond::Pitch => "pitch",
            Cond::SoilA => "soilA",
            Cond::SoilB => "soilB",
            Cond::Tol => "tolerance",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Cond::Pitch => "発見ピッチ",
            Cond::SoilA => "汚れ位置A",
            Cond::SoilB => "汚れ位置B",
            Cond::Tol => "誤差",
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Cond::Pitch => "mm",
            Cond::SoilA | Cond::SoilB => "m",
            Cond::Tol => "%",
        }
    }

    /// 表のタブ v で使う欄か（誤差は両方で使う）。
    pub fn of(self, v: View) -> bool {
        match self {
            Cond::Pitch => v == View::Pitch,
            Cond::SoilA | Cond::SoilB => v == View::Transfer,
            Cond::Tol => true,
        }
    }
}

/// 札の調子（一致・対象外・発見/AN）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Ok,
    No,
    Na,
}

/// セルの見せる値。
#[derive(Clone, Debug, PartialEq)]
pub enum Show {
    /// 打てる・選べる欄（字・自動値か・指を置いたときの言葉）
    Edit {
        text: String,
        auto: bool,
        tip: String,
    },
    /// 取り込んだ値
    Ro(String),
    /// 計算した字（工程で無い行は空）
    Calc(String),
    /// 頭・尾（頭なら true）
    HeadTail(bool),
    Mark(&'static str, Mark),
    /// 候補ロール（字と、径・基準）。空なら「該当なし」
    Cands(Vec<(String, String)>),
    /// 計算していない行
    Dim,
}

/// 表の 1 行の見せる値。
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub no: usize,
    pub found: bool,
    pub matched: bool,
    pub cells: Vec<Show>,
}

impl Line {
    /// 行の字（発見・一致の印と、列ごとの字。自動の値は「字（自動）」。候補ロールは字と説明）。評価関数が今の画面と比べる。
    pub fn words(&self, cols: &[&Col]) -> Vec<String> {
        let cell = |(c, v): (&&Col, &Show)| match (v, c.kind) {
            (Show::Edit { text, auto: false, tip }, Kind::Pick(_, none)) if text.is_empty() => format!("{none}{}", said(tip)),
            (Show::Edit { text, auto, tip }, _) => format!("{text}{}{}", if *auto { "（自動）" } else { "" }, said(tip)),
            (Show::Ro(t) | Show::Calc(t), _) => t.clone(),
            (Show::HeadTail(head), _) => if *head { "頭" } else { "尾" }.to_string(),
            (Show::Mark(t, _), _) => (*t).to_string(),
            (Show::Cands(all), _) if all.is_empty() => "該当なし".into(),
            (Show::Cands(all), _) => all.iter().map(|(t, tip)| format!("{t}{}", said(tip))).collect::<Vec<_>>().join(" "),
            (Show::Dim, _) => String::new(),
        };
        let mark = format!("{}{}", if self.found { "発見" } else { "" }, if self.matched { "一致" } else { "" });
        [mark].into_iter().chain(cols.iter().zip(&self.cells).map(cell)).collect()
    }
}

/// 指を置いたときの言葉（あれば括弧で）。
fn said(tip: &str) -> String {
    if tip.is_empty() {
        String::new()
    } else {
        format!("〔{tip}〕")
    }
}

/// 畳みの行（この行の後ろから・字・開いているか）。
#[derive(Clone, Debug, PartialEq)]
pub struct Fold {
    pub start: usize,
    pub text: String,
    pub open: bool,
}

/// 発見設備の選び 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub key: String,
    pub label: String,
    /// まだ実績が無い（選べない）
    pub off: bool,
}

/// 左の「結果サマリ」1 つ（名・値・単位）。
pub type Kpi = (&'static str, String, &'static str);

/// 基本情報 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct Info {
    pub name: &'static str,
    pub value: String,
    pub unit: &'static str,
    pub tip: String,
}

/// 計算の画面の状態。
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub view: View,
    pub rows: Vec<Row>,
    /// 取り込んだロット（無ければ空の物）
    pub lot: Value,
    pub result: Option<Value>,
    /// 発見設備（"番号:設備名"）
    pub found: String,
    /// 利用者が手で選んだ（取り込み直すまで自動で変えない）
    pub manual: bool,
    /// 空き行の畳みを開いているか
    pub open: bool,
    /// 設備名 → 検査計があるか
    pub meter: HashMap<String, bool>,
    conds: [String; 4],
    unwind: String,
    max_rows: usize,
}

impl Sheet {
    /// 画面の設定（/api/config）から。
    pub fn new(config: &Value) -> Self {
        let d = &config["defaults"];
        let or = |k: &str, v: &str| d.get(k).filter(|x| !x.is_null()).map_or_else(|| v.to_string(), text);
        let mut s = Self {
            conds: [or("found_pitch_mm", "610"), or("soil_a_m", ""), or("soil_b_m", ""), or("tolerance_percent", "5")],
            unwind: text(&config["default_unwind"]),
            max_rows: config["max_rows"].as_f64().filter(|n| *n >= 1.).map_or(DEFAULT_ROWS, |n| n as usize),
            lot: json!({}),
            ..Self::default()
        };
        s.clear();
        s
    }

    /// 検索欄の初めの字（覚えたロット → 設定の既定）。
    pub fn query(config: &Value, last: &str) -> String {
        if last.is_empty() {
            text(&config["defaults"]["query"])
        } else {
            last.to_string()
        }
    }

    fn clear(&mut self) {
        self.rows = vec![Row::default(); self.max_rows];
    }

    pub fn cond(&self, c: Cond) -> &str {
        &self.conds[c as usize]
    }

    pub fn set_cond(&mut self, c: Cond, t: &str) {
        self.conds[c as usize] = t.trim().to_string();
    }

    pub fn lot_no(&self) -> String {
        text(&self.lot["lot_no"])
    }

    /// セルを打った・選んだ。替わったら true。
    pub fn edit(&mut self, row: usize, key: &str, t: &str) -> bool {
        let Some(col) = calccol::col(key).filter(|c| c.editable()) else { return false };
        let v = match col.kind {
            Kind::Num => typed(t).map_or(json!(""), num),
            _ => json!(t),
        };
        let Some(r) = self.rows.get_mut(row).filter(|r| *r.get(key) != v) else { return false };
        r.put(key, v);
        if key == "equipment" && !self.unwind.is_empty() && r.blank("unwind") && !r.name().is_empty() {
            r.put("unwind", json!(self.unwind));
        }
        if matches!(key, "equipment" | "thickness") {
            self.refind();
        }
        true
    }

    /// 読んだロットを表へ。
    pub fn apply(&mut self, lot: &Value) {
        self.lot = lot.clone();
        self.manual = false;
        self.result = None;
        self.clear();
        for (row, p) in self.rows.iter_mut().zip(lot["processes"].as_array().into_iter().flatten()) {
            for (k, _) in BLANK {
                if let Some(v) = p.get(k).filter(|v| !v.is_null() && v.as_str() != Some("")) {
                    row.put(k, v.clone());
                }
            }
            // 取込の「後ｵﾌ」が空欄（0）の行は空欄のまま＝エンドバックの自動値を使う（手で入れた 0 とは区別する）
            if row.n("off_back_m") == 0. {
                row.put("off_back_m", json!(""));
            }
            if !text(&p["equipment"]).is_empty() && p["thickness"].is_null() {
                PLANNED_BLANK.iter().for_each(|k| row.put(k, json!("")));
            }
        }
        self.refind();
    }

    /// 検査計の有無をまだ知らない設備名（names が空なら表の設備）。
    pub fn unknown(&self, lot: Option<&Value>) -> Vec<String> {
        let names: Vec<String> = match lot {
            Some(l) => l["processes"].as_array().into_iter().flatten().map(|p| text(&p["equipment"]).trim().to_string()).collect(),
            None => self.rows.iter().map(Row::name).collect(),
        };
        let mut out: Vec<String> = Vec::new();
        for n in names {
            if !n.is_empty() && !self.meter.contains_key(&n) && !out.contains(&n) {
                out.push(n);
            }
        }
        out
    }

    /// 検査計の有無の答えを覚える（答えに無い設備は無し）。発見設備が替わったら true。
    pub fn metered(&mut self, asked: &[String], got: &Value) -> bool {
        for n in asked {
            self.meter.insert(n.clone(), got["inspection"][n] == true);
        }
        let before = self.found.clone();
        self.refind();
        self.found != before
    }

    fn found_key(i: usize, r: &Row) -> String {
        format!("{}:{}", i + 1, r.text("equipment"))
    }

    /// 発見設備を選び直す: 手で選んだ物が残っていればそのまま。自動は、実績の設備のうち検査計のある最後（無ければ最後の実績）。
    fn refind(&mut self) {
        let done: Vec<(String, bool)> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.done())
            .map(|(i, r)| (Self::found_key(i, r), self.meter.get(&r.name()).copied().unwrap_or(false)))
            .collect();
        if self.manual && done.iter().any(|d| d.0 == self.found) {
            return;
        }
        self.found = done.iter().rev().find(|d| d.1).or(done.last()).map_or(String::new(), |d| d.0.clone());
    }

    /// 発見設備の選び。
    pub fn founds(&self) -> Vec<Found> {
        let named = self.rows.iter().enumerate().filter(|(_, r)| !r.name().is_empty());
        named
            .map(|(i, r)| {
                let (off, meter) = (!r.done(), self.meter.get(&r.name()) == Some(&true));
                let label = format!(
                    "{}: {}{}{}",
                    i + 1,
                    r.text("equipment"),
                    if off { "（未実績）" } else { "" },
                    if meter { "　◉ 検査計" } else { "" }
                );
                Found { key: Self::found_key(i, r), label, off }
            })
            .collect()
    }

    /// 発見設備の欄に指を置いたときの言葉（表が空なら無し）。
    pub fn found_tip(&self) -> String {
        if self.rows.iter().all(|r| r.name().is_empty()) {
            return String::new();
        }
        let meter = self.rows.iter().any(|r| r.done() && self.meter.get(&r.name()) == Some(&true));
        let none = if meter { "" } else { "（検査計のある設備が無いため、最後の実績の設備）" };
        format!("自動: 実績の設備のうち検査計がある最後の設備{none}。手ではどの設備でも選べます（設備マスタの「検査計」）")
    }

    /// 手で選ぶ。
    pub fn pick(&mut self, key: &str) {
        self.manual = true;
        self.found = key.to_string();
    }

    /// 計算へ送る本文（使う工程が 1 つも無ければ None）。設備名だけの行は送らない。
    pub fn body(&self) -> Option<Value> {
        let procs: Vec<Value> = self
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.done())
            .map(|(i, r)| {
                let n = |k| num(r.n(k));
                let maybe = |k| number(r.get(k)).map_or(Value::Null, num);
                let one = |k| num(if r.n(k) == 0. { 1. } else { r.n(k) });
                json!({
                    "no": i + 1, "equipment": r.text("equipment"), "unwind": r.text("unwind"),
                    "thickness": n("thickness"), "width": n("width"), "weight": n("weight"),
                    "off_front_m": n("off_front_m"), "off_back_m": maybe("off_back_m"),
                    "inner_diameter_mm": maybe("inner_diameter_mm"), "rewind_master": r.text("rewind_master"),
                    "off_front_thickness_mm": n("off_front_thickness_mm"), "off_back_thickness_mm": n("off_back_thickness_mm"),
                    "work_date": r.text("work_date"), "design_split": one("design_split"),
                    "horizontal_split": one("horizontal_split"), "vertical_split": one("vertical_split"),
                })
            })
            .collect();
        if procs.is_empty() {
            return None;
        }
        let first = self.rows.iter().enumerate().find(|(_, r)| r.done()).map(|(i, r)| Self::found_key(i, r));
        let found = if self.found.is_empty() { first.unwrap_or_default() } else { self.found.clone() };
        let mut lot = self.lot.as_object().cloned().unwrap_or_else(Map::new);
        lot.insert("processes".into(), procs.into());
        let cond = |c: Cond| typed(self.cond(c));
        Some(json!({"lot": lot, "inputs": {
            "found_equipment": found, "found_pitch_mm": num(cond(Cond::Pitch).unwrap_or(0.)),
            "soil_a_m": cond(Cond::SoilA).map(num), "soil_b_m": cond(Cond::SoilB).map(num),
            "tolerance_percent": num(cond(Cond::Tol).unwrap_or(0.)),
        }}))
    }

    /// 工程 no の計算の答え。
    fn process(&self, no: usize) -> Option<&Value> {
        self.result.as_ref()?["processes"].as_array()?.iter().find(|p| p["no"].as_u64() == Some(no as u64))
    }

    /// 表の行（畳んだ行も。見せる所で `fold` から除く）。
    pub fn lines(&self, cols: &[&Col]) -> Vec<Line> {
        let found = self.found.split(':').next().and_then(|n| n.parse::<usize>().ok());
        let line = |(i, r): (usize, &Row)| {
            let p = self.process(i + 1);
            Line {
                no: i + 1,
                found: p.is_some() && found == Some(i + 1),
                matched: p.is_some_and(|p| p["transfer_match"] == true),
                cells: cols.iter().map(|c| cell(c, r, i + 1, p)).collect(),
            }
        };
        self.rows.iter().enumerate().map(line).collect()
    }

    /// 最終設備の後の空き行の畳み（無ければ None）。
    pub fn fold(&self) -> Option<Fold> {
        let last = self.rows.iter().rposition(|r| !r.name().is_empty())?;
        let start = last + 1;
        if start == self.rows.len() || !FINAL.contains(&self.rows[last].name().to_uppercase().as_str()) {
            return None;
        }
        let (name, n) = (self.rows[last].text("equipment"), self.rows.len() - start);
        let text = if self.open {
            format!("▴ {name} 以降の空き行 {n} 行を畳む")
        } else {
            format!("▾ {name} で最終工程です（以降の空き行 {n} 行を畳んでいます）— 開く")
        };
        Some(Fold { start, text, open: self.open })
    }

    /// 基本情報（どれも取り込んだ値。比重は計算の既定の値のときだけ「既定」）。
    pub fn infos(&self) -> Vec<Info> {
        let t = |k: &str| dash(text(&self.lot[k]));
        let n = |k: &str, d| dash(shown(&self.lot[k], d));
        let info = |name, value: String, unit| Info { name, tip: if value == "-" { String::new() } else { value.clone() }, value, unit };
        let own = number(&self.lot["density"]).filter(|d| *d > 0.);
        let got = self.result.as_ref().and_then(|r| Some((number(&r["density"])?, r["density_source"] == "default")));
        let density = match (got, own) {
            (Some((d, true)), _) => (upto(d, 3), "既定", "取り込んだロットに比重が無いため、設定の既定値で計算しています"),
            (Some((d, false)), _) => (upto(d, 3), "", "LotDsp から取り込んだ比重"),
            (None, Some(d)) => (upto(d, 3), "", "LotDsp から取り込んだ比重"),
            (None, None) => ("-".to_string(), "", ""),
        };
        vec![
            info("ロットNo.", t("lot_no"), ""),
            info("検査No.", t("inspection_no"), ""),
            info("鋳造No.", t("casting_no"), ""),
            info("オーダーNo.", t("order_no"), ""),
            info("製造材質", t("material"), ""),
            info("製造調質", t("temper"), ""),
            info("製造板厚", n("product_thickness", 3), "mm"),
            info("製造板幅", n("product_width", 1), "mm"),
            info("製造板丈", n("product_length", 1), "mm"),
            Info { name: "比重", value: density.0, unit: density.1, tip: density.2.into() },
            info("用途コード", t("use_code"), ""),
            info("用途名称", t("use_name"), ""),
        ]
    }

    /// 発見板厚。
    pub fn found_thickness(&self) -> String {
        let v = self.result.as_ref().and_then(|r| number(&r["found_thickness_mm"])).filter(|v| *v != 0.);
        v.map_or("-".into(), |v| upto(v, 3))
    }

    /// 結果サマリ（表のタブに合わせて出し分ける）。
    pub fn kpis(&self) -> Vec<Kpi> {
        let ps = self.result.as_ref().and_then(|r| r["processes"].as_array());
        let count = |f: &dyn Fn(&Value) -> usize| ps.map_or("-".to_string(), |l| l.iter().map(f).sum::<usize>().to_string());
        match self.view {
            View::Transfer => {
                let ready = self.result.as_ref().filter(|r| r["soil_positions_ready"] == true);
                let actual = ready.map_or("-".into(), |r| dash(shown(&r["actual_transfer_distance_m"], 3)));
                vec![("実転写距離", actual, "m"), ("一致工程数", count(&|p| usize::from(p["transfer_match"] == true)), "工程")]
            }
            View::Pitch => vec![("候補ロール数", count(&|p| p["roll_candidates"].as_array().map_or(0, Vec::len)), "本")],
        }
    }

    /// 見せている列の CSV（答えがあるときだけ）。名前と中身。
    pub fn csv(&self, cols: &[&Col]) -> Option<(String, String)> {
        self.result.as_ref()?;
        let head: Vec<String> = cols.iter().map(|c| format!("{} {}", c.name, c.unit).trim().to_string()).collect();
        let mut lines = vec![head.join(",")];
        for (i, r) in self.rows.iter().enumerate().filter(|(_, r)| !r.name().is_empty()) {
            let p = self.process(i + 1).unwrap_or(&Value::Null);
            let cells = cols.iter().map(|c| format!("\"{}\"", csv_text(c, r, i + 1, p).replace('"', "\"\"")));
            lines.push(cells.collect::<Vec<_>>().join(","));
        }
        let lot = self.lot_no();
        let name = format!("転写ピッチ解析_{}_{}.csv", if lot.is_empty() { "result" } else { &lot }, self.view.key());
        Some((name, format!("\u{feff}{}", lines.join("\r\n"))))
    }
}

/// 判定の言葉と調子（表と CSV で同じ）。
fn match_of(p: &Value) -> Option<(&'static str, Mark)> {
    match (p["equipment_flag"].as_i64(), p["transfer_match"].as_bool()) {
        (Some(2), _) => Some(("発見", Mark::Na)),
        (Some(1), _) => Some(("AN", Mark::Na)),
        (_, Some(true)) => Some(("一致", Mark::Ok)),
        (_, Some(false)) => Some(("対象外", Mark::No)),
        _ => None,
    }
}

fn head_tail(p: &Value) -> Option<bool> {
    p["head_tail"].as_f64().filter(|v| *v == 0. || *v == 1.).map(|v| v == 1.)
}

fn round3(v: &Value) -> String {
    match v.as_f64() {
        Some(f) => num_text(&num((f * 1000. + 0.5).floor() / 1000.)),
        None => text(v),
    }
}

fn csv_text(c: &Col, r: &Row, no: usize, p: &Value) -> String {
    match c.kind {
        Kind::No => no.to_string(),
        Kind::Cands => {
            let l: Vec<String> = p[c.key].as_array().into_iter().flatten().map(|x| text(&x["name"])).collect();
            l.join(" / ")
        }
        Kind::HeadTail => head_tail(p).map_or("", |h| if h { "頭" } else { "尾" }).into(),
        Kind::Match => match_of(p).map_or("", |m| m.0).into(),
        Kind::Calc(_) | Kind::Word => round3(&p[c.key]),
        // 自動の列は、空欄で自動値を使っている行だけ、表に出ている自動値を書く
        _ => match AUTOS.iter().find(|a| a.key == c.key && r.blank(c.key) && p[a.source] == "auto") {
            Some(_) => round3(&p[c.key]),
            None => r.text(c.key),
        },
    }
}

/// 打てる欄の見せる値: 空欄で自動値を使っていれば、その値と「自動」の印。
fn edit_of(c: &Col, r: &Row, p: Option<&Value>) -> Show {
    let own = r.text(c.key);
    let Some(a) = AUTOS.iter().find(|a| a.key == c.key) else { return Show::Edit { text: own, auto: false, tip: String::new() } };
    let auto = p.map(|p| &p[a.auto]).filter(|v| !v.is_null() && v.as_str() != Some(""));
    let say = |v: &Value| format!("{}{}", a.digits.map_or_else(|| text(v), |d| shown(v, d)), a.unit);
    if !own.is_empty() {
        let tip = auto.map_or(String::new(), |v| format!("手入力の値を使っています（{} {}）", a.manual, say(v)));
        return Show::Edit { text: own, auto: false, tip };
    }
    if p.is_none_or(|p| p[a.source] != "auto") {
        return Show::Edit { text: own, auto: false, tip: String::new() };
    }
    let v = auto.unwrap_or(&Value::Null);
    let shown = match a.digits {
        Some(d) => number(v).map_or(String::new(), |f| num_text(&num((f * 10f64.powi(d as i32) + 0.5).floor() / 10f64.powi(d as i32)))),
        None => text(v),
    };
    let back = if a.digits.is_none() { "「自動」を選ぶ" } else { "消す" };
    Show::Edit {
        text: shown, auto: true, tip: format!("{} {}。手で入れるとその値を使います（{back}と自動に戻ります）", a.why, say(v))
    }
}

fn cell(c: &Col, r: &Row, no: usize, p: Option<&Value>) -> Show {
    match c.kind {
        Kind::No => Show::Ro(no.to_string()),
        Kind::Ro => Show::Ro(r.text(c.key)),
        _ if c.editable() => edit_of(c, r, p),
        _ => match p {
            None => Show::Dim,
            Some(p) => result_cell(c, p),
        },
    }
}

fn result_cell(c: &Col, p: &Value) -> Show {
    match c.kind {
        Kind::Match => match_of(p).map_or(Show::Calc(String::new()), |m| Show::Mark(m.0, m.1)),
        Kind::HeadTail => head_tail(p).map_or(Show::Calc(String::new()), Show::HeadTail),
        Kind::Cands => Show::Cands(p[c.key].as_array().into_iter().flatten().map(cand).collect()),
        Kind::Calc(d) => Show::Calc(shown(&p[c.key], d)),
        _ => Show::Calc(text(&p[c.key])),
    }
}

/// 候補ロールの札（名と場所・径と基準）。
fn cand(x: &Value) -> (String, String) {
    let base = text(&x["reference"]);
    let base = if base.is_empty() { base } else { format!(" / 基準 {base}") };
    (format!("{}（{}）", text(&x["name"]), text(&x["location"])), format!("径 φ{}{base}", shown(&x["diameter_max_mm"], 1)))
}

/// 見出しの「計算」のタブに添えるロット番号（取り込んでいれば）と、指を置いたときの言葉。
pub fn tab_note(lot: &str) -> String {
    let now = if lot.is_empty() { String::new() } else { format!("いま取り込んでいるロット: {lot}\n") };
    format!("{now}転写・ピッチ計算。検索欄でロット番号を直接問い合わせることもできます（Alt+2）")
}

/// 見せている列の覚えと表から、画面に出す物を 1 つに（突き合わせの道具と画面が同じ物を見る）。
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub cols: Vec<&'static Col>,
    pub lines: Vec<Line>,
    pub fold: Option<Fold>,
}

pub fn face(s: &Sheet, m: &Memo) -> Face {
    let cols = m.cols(s.view);
    let mut lines = s.lines(&cols);
    let fold = s.fold();
    if let Some(f) = fold.as_ref().filter(|f| !f.open) {
        lines.truncate(f.start);
    }
    Face { cols, lines, fold }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet() -> Sheet {
        let mut s = Sheet::new(&json!({"default_unwind": "上", "max_rows": 6, "defaults": {"tolerance_percent": 5}}));
        s.apply(&json!({"lot_no": "L1", "density": 2.7, "product_thickness": 0.25, "processes": [
            {"equipment": "CR1", "thickness": 2.5, "width": 1000, "weight": 9000.5, "off_back_m": 0, "unwind": "下"},
            {"equipment": "SL1", "thickness": 0.5, "width": 900, "weight": 8000, "off_back_m": 3},
            {"equipment": "KEN", "thickness": null, "design_split": 2}]}));
        s
    }

    fn answered(s: &mut Sheet) {
        s.result = Some(
            json!({"density": 2.7, "density_source": "lot", "found_thickness_mm": 0.5, "soil_positions_ready": false, "processes": [
            {"no": 1, "equipment_flag": 0, "transfer_match": true, "head_tail": 1, "off_back_source": "auto", "auto_off_back_m": 12.34, "off_back_m": 12.34,
             "after_length_m": 12345.6, "transfer_distance_m": 1.23456, "roll_candidates": [{"name": "WR", "location": "入側", "diameter_max_mm": 200.25, "reference": "K1"}]},
            {"no": 2, "equipment_flag": 2, "transfer_match": false, "head_tail": 0, "off_back_source": "input", "auto_off_back_m": 1.5, "off_back_m": 3, "roll_candidates": []}]}),
        );
    }

    fn at(s: &Sheet, row: usize, key: &str) -> Show {
        let cols = [calccol::col(key).unwrap()];
        s.lines(&cols)[row].cells[0].clone()
    }

    /// 取り込んだ後オフの 0 は空欄（自動）・未実績の工程は設備名だけ・計算には板厚のある行だけを送る。
    #[test]
    fn imported_rows_keep_blanks_for_the_automatic_values() {
        let s = sheet();
        assert_eq!((s.rows[0].text("off_back_m"), s.rows[1].text("off_back_m")), (String::new(), "3".into()));
        assert_eq!((s.rows[2].text("equipment"), s.rows[2].text("design_split")), ("KEN".into(), String::new()));
        let b = s.body().unwrap();
        assert_eq!(b["lot"]["processes"].as_array().unwrap().len(), 2);
        assert_eq!(
            (b["lot"]["processes"][0]["off_back_m"].clone(), b["lot"]["processes"][0]["design_split"].clone()),
            (Value::Null, json!(1))
        );
        assert_eq!((b["lot"]["lot_no"].clone(), b["inputs"]["soil_a_m"].clone()), (json!("L1"), Value::Null));
    }

    /// 発見設備は、実績のうち検査計のある最後（無ければ最後の実績）。手で選んだら、その行がある限り変えない。
    #[test]
    fn found_equipment_prefers_the_last_meter_until_picked_by_hand() {
        let mut s = sheet();
        assert_eq!(s.found, "2:SL1");
        assert_eq!(s.unknown(None), ["CR1", "SL1", "KEN"]);
        assert!(s.metered(&["CR1".into(), "SL1".into(), "KEN".into()], &json!({"inspection": {"CR1": true, "KEN": true}})));
        assert_eq!(s.found, "1:CR1", "KEN は未実績なので選ばない");
        assert!(s.founds()[2].off && s.founds()[0].label.ends_with("◉ 検査計"));
        s.pick("2:SL1");
        s.edit(0, "thickness", "3");
        assert_eq!(s.found, "2:SL1");
        s.edit(1, "thickness", "");
        assert_eq!(s.found, "1:CR1", "選んだ行が計算から外れたら自動に戻る");
    }

    /// 空欄の自動値は「自動」の印で出し、手で入れた値には自動値を添えて言う。
    #[test]
    fn blank_cells_show_the_automatic_value() {
        let mut s = sheet();
        answered(&mut s);
        let Show::Edit { text, auto, tip } = at(&s, 0, "off_back_m") else { panic!() };
        assert_eq!((text.as_str(), auto), ("12.3", true));
        assert!(tip.contains("12.3 m。手で入れると"), "{tip}");
        let Show::Edit { text, auto, tip } = at(&s, 1, "off_back_m") else { panic!() };
        assert_eq!((text.as_str(), auto, tip.as_str()), ("3", false, "手入力の値を使っています（重量差からの自動値は 1.5 m）"));
        assert_eq!(at(&s, 0, "transfer_distance_m"), Show::Calc("1.235".into()));
        assert_eq!(at(&s, 1, "transfer_match"), Show::Mark("発見", Mark::Na));
        assert_eq!(at(&s, 2, "transfer_match"), Show::Dim);
        assert_eq!(at(&s, 0, "roll_candidates"), Show::Cands(vec![("WR（入側）".into(), "径 φ200.3 / 基準 K1".into())]));
    }

    /// 最終設備の後の空き行は畳み、1 行で開ける。後ろに設備を足すと畳まない。
    #[test]
    fn rows_after_the_final_inspection_fold() {
        let mut s = sheet();
        let f = face(&s, &Memo::default());
        assert_eq!((f.lines.len(), f.fold.unwrap().text.as_str()), (3, "▾ KEN で最終工程です（以降の空き行 3 行を畳んでいます）— 開く"));
        s.open = true;
        assert_eq!(face(&s, &Memo::default()).lines.len(), 6);
        assert!(s.edit(3, "equipment", "TLV"));
        assert_eq!((s.fold(), s.rows[3].text("unwind")), (None, "上".into()));
    }

    /// CSV は見せている列だけ・自動値は出ている値・「"」は二重にする。
    #[test]
    fn csv_writes_what_the_table_shows() {
        let mut s = sheet();
        assert_eq!(s.csv(&[]), None, "計算していなければ出さない");
        answered(&mut s);
        s.edit(1, "equipment", "S\"L");
        let cols: Vec<_> =
            ["no", "equipment", "off_back_m", "head_tail", "transfer_match", "after_length_m"].map(|k| calccol::col(k).unwrap()).into();
        let (name, t) = s.csv(&cols).unwrap();
        assert_eq!(name, "転写ピッチ解析_L1_transfer.csv");
        let l: Vec<&str> = t.split("\r\n").collect();
        assert_eq!(l[0], "\u{feff}No.,設備 名称,総オフ後 m,頭尾,判定,作業後全長 m");
        assert_eq!(l[1], r#""1","CR1","12.34","頭","一致","12345.6""#);
        assert_eq!(l[2], r#""2","S""L","3","尾","発見","""#);
        assert_eq!(l.len(), 4);
    }

    /// 比重は取り込んだ値。無ければ計算の既定の値に「既定」を添える。数の無い条件は 0・空。
    #[test]
    fn density_says_when_it_is_the_default() {
        let mut s = sheet();
        assert_eq!((s.infos()[9].value.as_str(), s.infos()[9].unit), ("2.7", ""));
        s.result = Some(json!({"density": 2.71, "density_source": "default", "processes": []}));
        assert_eq!((s.infos()[9].value.as_str(), s.infos()[9].unit), ("2.71", "既定"));
        s.set_cond(Cond::SoilA, " 12.5 ");
        s.set_cond(Cond::Tol, "");
        let b = s.body().unwrap();
        assert_eq!((b["inputs"]["soil_a_m"].clone(), b["inputs"]["tolerance_percent"].clone()), (json!(12.5), json!(0)));
    }
}
