//! 組む所の「数える物」の 2 つ目と 3 つ目（段 G2c-4i。今の画面の dashboard-editor.js の startLink・linkHtml・tabsHtml と dashboard-linkedit.js）:
//! 並べる・目標と比べる（別のデータの数を同じ軸でそろえて 1 つのパネルに）と、計算する（① 不良本数 ÷ ② 作業本数 ＝ 不良率 など）。
//! 式の決まりは model::link・計算は窓（link_calc.rs）。ここは組みの直し方と、見せる値だけを持つ。
//!
//! 「全体」の札はパネルの組み p を、データの札はそのデータをふつうのパネルの形にした写し t を組む（side_view・push_side）。

use super::compose::{dim_label, meas_head, part_name, Compose};
use super::link::{self, OPS, PRESETS};
use super::panel::{arr, is_time_dim, s};
use super::slice::truthy;
use lotscope_core::layout_clean::SIDE_MARKS as MARKS;
use serde::Serialize;
use serde_json::{json, Value};

/// 合わせるデータの数の上限
pub const MAX_SIDES: usize = 4;
/// 名前・単位・式の字の上限（窓の layout_clean と同じ）
pub const NAME_MAX: usize = 40;
pub const UNIT_MAX: usize = 8;
pub const TEXT_MAX: usize = 120;
/// 計算の種類（鍵・選ぶ札の字）。
pub const KINDS: [(&str, &str); 6] =
    [("rate", "÷ 率（%）"), ("per", "÷ 1つあたり"), ("diff", "− 差"), ("sum", "＋ 合計"), ("mul", "× 掛け算"), ("raw", "式で書く")];
/// 数える物の 3 つの選び（鍵・名前）。
pub const MODES: [(&str, &str); 3] = [("one", "1 つのデータ"), ("link", "並べる・目標と比べる"), ("calc", "計算する（不良率など）")];
pub const ROLES: [(&str, &str); 3] = [("target", "目標"), ("actual", "実績"), ("", "比べる")];
pub const BUILDS: [(&str, &str); 2] = [("as", "そのまま"), ("cum", "積み上げ")];
/// 日付の軸の単位（細かい順。鍵・名前）
const CUTS: [(&str, &str); 3] = [("date", "日"), ("ym", "年月"), ("year", "年")];
/// 右の目盛りで小さすぎる計算を知らせる形・足し上げる値だけを描く形
const TREND: [&str; 4] = ["time", "line", "area", "combo"];
const SUMS: [&str; 4] = ["longterm", "donut", "treemap", "sankey"];

/// 組んでいる計算 1 つ（text … いまの字・expr … 最後に読めた式〈パネルに出ている物〉・raw … 式の欄で書く）。書きかけは組みに入れない。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Calc {
    pub name: String,
    pub text: String,
    pub expr: String,
    pub pct: bool,
    pub unit: String,
    pub dec: u64,
    pub error: String,
    pub raw: bool,
}

/// 「並べる」と「計算する」を行き来する間、組む所を閉じるまで覚えておく物。
#[derive(Clone, Debug, Default, PartialEq)]
struct Kept {
    calcs: Vec<Calc>,
    roles: Vec<String>,
    extra: Value,
}

/// カラムを読み終えたらすること（合わせ始める・計算で始める・データを替えた後の軸）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum After {
    Link,
    Calc,
    Key,
}

/// 組む所の合わせるデータの状態。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub calcs: Vec<Calc>,
    kept: Option<Kept>,
    pub after: Option<After>,
}

/// 2 つのデータの計算の形（①÷②。データは空のことがある）。
type Pair = (Option<usize>, char, Option<usize>);

fn pair(text: &str) -> Option<Pair> {
    let cs: Vec<char> = text.chars().collect();
    let at = cs.iter().position(|c| matches!(c, '÷' | '−' | '＋' | '×'))?;
    let one = |xs: &[char]| match xs {
        [] => Some(None),
        [c] => link::mark_at(*c).map(Some),
        _ => None,
    };
    Some((one(&cs[..at])?, cs[at], one(&cs[at + 1..])?))
}

fn join((a, op, b): Pair) -> String {
    let m = |x: Option<usize>| x.map_or("", |i| MARKS[i]);
    format!("{}{op}{}", m(a), m(b))
}

fn op_of(kind: &str) -> char {
    PRESETS.iter().find(|x| x.0 == kind).map_or('÷', |x| x.2)
}

fn dec_of(kind: &str) -> u64 {
    PRESETS.iter().find(|x| x.0 == kind).map_or(1, |x| x.4.into())
}

impl Calc {
    fn read(c: &Value) -> Self {
        let e = link::tight(s(c, "expr"));
        let dec = c["dec"].as_u64().unwrap_or(2);
        Self {
            name: s(c, "name").into(),
            text: e.clone(),
            expr: e,
            pct: truthy(&c["pct"]),
            unit: s(c, "unit").into(),
            dec,
            ..Default::default()
        }
    }

    fn save(&self) -> Value {
        let mut o = json!({"name": if self.name.is_empty() { "計算" } else { &self.name }, "expr": self.expr, "dec": self.dec});
        if self.pct {
            o["pct"] = json!(true);
        } else if !self.unit.is_empty() {
            o["unit"] = json!(self.unit);
        }
        o
    }

    pub fn kind(&self) -> &'static str {
        match pair(&self.text) {
            Some((_, op, _)) if !self.raw && (!self.pct || op == '÷') => match op {
                '÷' if self.pct => "rate",
                '÷' => "per",
                '−' => "diff",
                '＋' => "sum",
                _ => "mul",
            },
            _ => "raw",
        }
    }

    /// 字を確かめて、読めれば式に当てる（読めないうちは前の式のまま）。n … データの数。
    fn put(&mut self, text: &str, n: usize) {
        self.text = text.to_string();
        match link::check(text, n) {
            Ok(e) => {
                if !self.raw {
                    self.text = e.clone();
                }
                self.expr = e;
                self.error.clear();
            }
            Err(e) => {
                let half = !self.raw && matches!(pair(text), Some((a, _, b)) if a.is_none() || b.is_none());
                self.error = if half { "データを選んでください".into() } else { e };
            }
        }
    }

    fn called(&self) -> &str {
        if self.name.is_empty() {
            "計算"
        } else {
            &self.name
        }
    }
}

/// 組む所の手（札・選ぶ欄）。番号はデータか計算の 0 からの番号。
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Mode(&'static str),
    /// 札で組む物を替える（None は全体）
    Tab(Option<usize>),
    SideAdd,
    /// 組んでいるデータを左（-1）・右（1）へ／外す
    SideMove(i32),
    SideDel,
    Role(usize, &'static str),
    Build(usize, &'static str),
    Extra(&'static str),
    Add(&'static str),
    Del(usize),
    Cut(&'static str),
    Pct(usize, bool),
    Only(bool),
}

/// 手の後にすること。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Done {
    pub msg: Option<String>,
    /// 組みが変わった（パネルを入れ替える）
    pub changed: bool,
    /// カラムを読む
    pub reload: bool,
}

/* ---- 組みの直し方 ---- */

impl Compose {
    /// いま組んでいる物（パネル全体か、合わせるデータをふつうのパネルの形にした写し）。
    pub fn t(&self) -> &Value {
        self.side.as_ref().map_or(&self.p, |x| &x.1)
    }

    pub fn t_mut(&mut self) -> &mut Value {
        match self.side.as_mut() {
            Some(x) => &mut x.1,
            None => &mut self.p,
        }
    }

    /// 組んでいるデータの番号（全体・ふつうのパネルは None）。
    pub fn side_at(&self) -> Option<usize> {
        self.side.as_ref().map(|x| x.0)
    }

    pub(super) fn sides(&self) -> &[Value] {
        arr(&self.p["link"]["sides"])
    }

    fn side_mut(&mut self, i: usize) -> Option<&mut Value> {
        self.p["link"]["sides"].get_mut(i)
    }

    /// 計算を組んでいるか（「計算する」）。
    pub fn calc_on(&self) -> bool {
        self.is_link() && !self.link.calcs.is_empty()
    }

    /// 開いたときに、組みの計算を読む。
    pub(super) fn link_open(&mut self) {
        self.link = State { calcs: arr(&self.p["link"]["calcs"]).iter().map(Calc::read).collect(), ..Default::default() };
    }

    /// 合わせるデータの札を組んでいるか（合わせた表のまとまりは in_group）。
    pub fn in_side(&self) -> bool {
        self.side.is_some() && !self.is_board()
    }

    /// 札で組む物を分けた組みの「全体」か（合わせたデータの全体・合わせた表の表全体。カラムと文は無い）。
    pub fn is_whole(&self) -> bool {
        self.side.is_none() && (self.is_link() || self.is_board())
    }

    /// 組んだ写しを、パネルのそのデータ（まとまり）へ書き戻す（pushGroup。外へ渡す前に呼ぶ）。
    pub fn push_side(&mut self) {
        if self.is_board() {
            self.push_group();
            return;
        }
        let Some((i, t)) = self.side.clone() else { return };
        let Some(g) = self.side_mut(i).and_then(Value::as_object_mut) else { return };
        for k in ["source", "equip", "filters", "search", "period", "basis"] {
            g.insert(k.into(), t[k].clone());
        }
        g.insert("measure".into(), arr(&t["body"]["measures"]).first().cloned().unwrap_or_else(|| json!({"agg": "lots"})));
        g.insert("key".into(), arr(&t["body"]["rows"]).first().cloned().unwrap_or(Value::Null));
        for (k, have) in [("equips", !arr(&t["equips"]).is_empty()), ("calc", truthy(&t["calc"]))] {
            if have {
                g.insert(k.into(), t[k].clone());
            } else {
                g.remove(k);
            }
        }
    }

    /// 組む物を替える（select）。カラムの読み直しは呼ぶ側が fields_ask の違いで決める。
    pub(super) fn select(&mut self, i: Option<usize>) {
        self.push_side();
        self.side = i.and_then(|i| {
            let v = if self.is_board() { self.view_group(i) } else { self.sides().get(i).map(side_view) };
            v.map(|v| (i, v))
        });
        self.q.clear();
        self.eq.reset();
        self.pc_bad.clear();
        self.per_pop = None;
        self.calc = None;
    }

    /// このデータの軸の既定（sideKey）: ほかのデータの軸と同じ種類（日・設備）があればそれ、無ければ作業日・設備・日付の列。
    fn side_key(&self) -> Value {
        let at = self.side_at();
        let other = self.sides().iter().enumerate().find(|(i, x)| Some(*i) != at && truthy(&x["key"])).map(|(_, x)| x["key"].clone());
        let has = |c: &str| self.special().iter().any(|x| s(x, "column") == c);
        let date = self.all_fields().iter().find(|f| truthy(&f["date"])).map(|f| s(f, "column").to_string());
        let equip = json!({"column": "@equip", "part": ""});
        // 時の軸は、ほかのデータと同じ区切り（日・年月・年）で始める
        let cut = other.as_ref().map(cut_of).filter(|c| CUTS.iter().any(|x| x.0 == c));
        if other.as_ref().is_some_and(|o| s(o, "column") == "@equip") && has("@equip") {
            return equip;
        }
        if cut.is_some() || other.is_none() {
            let c = cut.unwrap_or_else(|| "date".into());
            if has("@workday") {
                return json!({"column": "@workday", "part": if c == "date" { "" } else { &c }});
            }
            if let Some(d) = &date {
                return json!({"column": d, "part": c});
            }
        }
        if let Some(o) = other.filter(|o| self.field(s(o, "column")).is_some() || has(s(o, "column"))) {
            return o;
        }
        if has("@equip") {
            equip
        } else {
            date.map_or(Value::Null, |d| json!({"column": d, "part": "date"}))
        }
    }

    /// いまの組みを 1 つ目のデータにして、2 つ目を足す（startLink）。続きは 2 つ目のカラムを読んでから（link_loaded）。
    fn start_link(&mut self, calc: bool, sources: &[Value]) -> Option<String> {
        let day = self.all_fields().iter().find(|f| truthy(&f["date"])).map(|f| s(f, "column").to_string());
        let workday = self.special().iter().any(|x| s(x, "column") == "@workday");
        let p = &self.p;
        let key = match (arr(&p["body"]["rows"]).first(), day) {
            (Some(k), _) => k.clone(),
            (None, _) if workday => json!({"column": "@workday", "part": if calc { "ym" } else { "" }}),
            (None, Some(d)) if calc => json!({"column": d, "part": "ym"}),
            _ => json!({"column": "@equip", "part": ""}),
        };
        let or = |k: &str, v: Value| if truthy(&p[k]) { p[k].clone() } else { v };
        let mut first = json!({"title": "", "role": "target", "build": "as", "source": p["source"], "equip": or("equip", json!("")), "equips": or("equips", json!([])),
            "filters": or("filters", json!([])), "search": or("search", json!("")), "period": or("period", Value::Null), "basis": or("basis", json!("work")),
            "key": key, "measure": arr(&p["body"]["measures"]).first().cloned().unwrap_or_else(|| json!({"agg": "lots"}))});
        let mut second = first.clone();
        for (k, v) in [("role", "actual"), ("source", "work"), ("equip", ""), ("search", "")] {
            second[k] = json!(v);
        }
        for k in ["equips", "filters"] {
            second[k] = json!([]);
        }
        second["measure"] = json!({"agg": "lots"});
        if truthy(&p["calc"]) {
            first["calc"] = p["calc"].clone();
        }
        let mut msg = None;
        let visual = self.visual().to_string();
        let keep: &[&str] = if calc {
            // 「計算する」: 2 つ目は 1 つ目と違うデータ（作業実績 → 場所の決まったほかのデータ）
            first["role"] = json!("");
            second["role"] = json!("");
            if s(&first, "source") == "work" {
                let other = sources.iter().find(|x| s(x, "key") != "work" && truthy(&x["place"])).map_or("work", |x| s(x, "key"));
                second["source"] = json!(other);
            }
            // 期間の列はデータで違う（条件は写さない）
            if truthy(&second["period"]["column"]) {
                second["period"] = Value::Null;
            }
            &["time", "line", "area", "column", "bar", "none", "kpi"]
        } else {
            msg = Some("① 目標・② 実績 にしました（上の札で切り替えて決めます）".to_string());
            &["diag45", "time", "line", "area", "column", "bar", "none", "scatter"]
        };
        if !keep.contains(&visual.as_str()) {
            let to = match calc {
                true if is_time_dim(&first["key"]) => "time",
                true => "column",
                false => "diag45",
            };
            self.p["visual"] = json!(to);
        }
        if calc && self.visual() == "kpi" {
            self.p["body"]["grand"] = json!(true);
        }
        self.p["link"] = json!({"sides": [first, second]});
        if let Some(o) = self.p.as_object_mut() {
            o.remove("egroup");
            o.remove("esplit");
        }
        self.select(Some(1));
        self.link.after = Some(if calc { After::Calc } else { After::Link });
        msg
    }

    /// 組んでいるデータのカラムを読み終えた（読めなかったときも）。→ すること。
    pub fn link_loaded(&mut self, sources: &[Value]) -> Done {
        let Some(a) = self.link.after.take() else { return Done::default() };
        if self.side.is_none() {
            return Done::default();
        }
        let mut msg = None;
        let key = self.side_key();
        let rows = || if key.is_null() { json!([]) } else { json!([key]) };
        match a {
            After::Link if !arr(&self.t()["body"]["rows"]).is_empty() => {}
            After::Link | After::Key => {
                let v = rows();
                self.t_mut()["body"]["rows"] = v;
            }
            After::Calc => {
                // 同じ長さの期間（直近 6 か月 など）を、このデータの日付の列で
                let pr = &self.sides()[0]["period"];
                if !key.is_null() && s(&key, "column") != "@equip" && truthy(&pr["kind"]) {
                    let mut pr = pr.clone();
                    pr["column"] = key["column"].clone();
                    self.t_mut()["period"] = pr;
                }
                let v = rows();
                self.t_mut()["body"]["rows"] = v;
                self.select(None);
                self.calc_begin(sources);
                msg = Some("① と ② から率を出しました。「組む ›」で、それぞれ何を数えるかを決めます".into());
            }
        }
        Done { msg, changed: true, reload: false }
    }

    /// 合わせるのをやめる（1 つ目のデータの組みで、ふつうのパネルに戻す）。
    pub fn unlink(&mut self) {
        self.push_side();
        let x = self.sides().first().cloned().unwrap_or_default();
        self.side = None;
        for (k, v) in [
            ("source", Value::Null),
            ("equip", json!("")),
            ("equips", json!([])),
            ("filters", json!([])),
            ("search", json!("")),
            ("period", Value::Null),
            ("basis", json!("work")),
        ] {
            self.p[k] = if truthy(&x[k]) { x[k].clone() } else { v };
        }
        if truthy(&x["calc"]) {
            self.p["calc"] = x["calc"].clone();
        }
        self.p["body"]["rows"] = if truthy(&x["key"]) { json!([x["key"]]) } else { json!([]) };
        self.p["body"]["cols"] = json!([]);
        self.p["body"]["measures"] = json!([if truthy(&x["measure"]) { x["measure"].clone() } else { json!({"agg": "lots"}) }]);
        if let Some(o) = self.p.as_object_mut() {
            o.remove("link");
        }
        self.link = State::default();
        self.eq.reset();
    }

    /// 書きかけでない計算を組みに入れる（commit の前半）。
    fn calc_commit(&mut self) {
        let cs: Vec<Value> = self.link.calcs.iter().filter(|c| !c.expr.is_empty()).map(Calc::save).collect();
        let Some(l) = self.p["link"].as_object_mut() else { return };
        if cs.is_empty() {
            l.remove("calcs");
            l.remove("only");
        } else {
            l.insert("calcs".into(), Value::Array(cs));
        }
    }

    /// データの名前（名前を付けていなければ、データの元の名前）。
    fn side_name(&self, i: usize, sources: &[Value]) -> String {
        let x = &self.sides().get(i).unwrap_or(&Value::Null).clone();
        let n = if s(x, "title").is_empty() { source_name(sources, s(x, "source")) } else { s(x, "title").into() };
        if n.is_empty() {
            "データ".into()
        } else {
            n
        }
    }

    /// 計算 1 つを足す。まだ組んでいないデータの組（①②・③④・①③・①④）から。
    fn calc_add(&mut self, kind: &str, sources: &[Value]) -> Option<String> {
        if self.link.calcs.len() >= link::MAX {
            return Some(format!("計算は {} つまでです", link::MAX));
        }
        let n = self.sides().len();
        let k = if kind == "raw" { "rate" } else { kind };
        let used: Vec<Vec<usize>> = self.link.calcs.iter().map(|c| c.text.chars().filter_map(link::mark_at).collect()).collect();
        let (a, b) =
            [(0, 1), (2, 3), (0, 2), (0, 3)].into_iter().filter(|x| x.1 < n).find(|x| !used.contains(&vec![x.0, x.1])).unwrap_or((0, 1));
        let first = link::preset_name(k, &self.side_name(a, sources));
        let have = |n: &str| self.link.calcs.iter().any(|c| c.name == n);
        let name = if have(&first) { (2..).map(|j| format!("{first}{j}")).find(|n| !have(n)).unwrap_or(first) } else { first };
        let e = join((Some(a), op_of(k), Some(b)));
        self.link.calcs.push(Calc {
            name,
            text: e.clone(),
            expr: e,
            pct: k == "rate",
            dec: dec_of(k),
            raw: kind == "raw",
            ..Default::default()
        });
        self.calc_commit();
        None
    }

    /// 「計算する」を始める（前に組んだ計算を覚えていれば戻す）。
    fn calc_begin(&mut self, sources: &[Value]) {
        let n = self.sides().len();
        let kept = self.link.kept.take().map(|k| k.calcs).unwrap_or_default();
        self.link.calcs = if kept.iter().all(|c| link::uses(&c.text).iter().all(|i| *i < n)) { kept } else { Vec::new() };
        let roles = self.sides().iter().map(|x| s(x, "role").to_string()).collect();
        self.link.kept = Some(Kept { calcs: Vec::new(), roles, extra: self.p["link"]["extra"].clone() });
        for i in 0..n {
            if let Some(x) = self.side_mut(i) {
                x["role"] = json!("");
            }
        }
        if let Some(l) = self.p["link"].as_object_mut() {
            l.remove("extra");
        }
        if self.link.calcs.is_empty() {
            self.calc_add("rate", sources);
        } else {
            self.calc_commit();
        }
    }

    /// 「並べる・目標と比べる」へ戻す（計算と役割は、組む所を閉じるまで覚えておく）。
    fn calc_stop(&mut self) {
        let k = self.link.kept.take().unwrap_or_default();
        for i in 0..self.sides().len() {
            if let Some(x) = self.side_mut(i) {
                x["role"] = json!(k.roles.get(i).map_or("", String::as_str));
            }
        }
        if truthy(&k.extra) {
            self.p["link"]["extra"] = k.extra;
        }
        self.link.kept = Some(Kept { calcs: std::mem::take(&mut self.link.calcs), ..Default::default() });
        self.calc_commit();
    }

    /// データを動かした・外した後の番号の付け直し（to: 前 → 新しい番号。外した物は None）。→ 外したデータを使っていた計算の知らせ。
    fn calc_moved(&mut self, to: &dyn Fn(usize) -> Option<usize>) -> Option<String> {
        let n = self.sides().len();
        let mut msg = None;
        for c in &mut self.link.calcs {
            let lost = link::uses(&c.text).iter().any(|i| to(*i).is_none());
            let text = link::moved(&c.text, to);
            c.expr = link::renumber(&c.expr, to).unwrap_or_default();
            c.put(&text, n);
            if lost {
                c.raw |= pair(&text).is_none();
                msg = Some(format!("「{}」は外したデータを使っていました。データを選び直してください", c.name));
            }
        }
        self.calc_commit();
        msg
    }

    /// 手を当てる。
    pub fn link_act(&mut self, a: Act, sources: &[Value]) -> Done {
        let mut msg = None;
        let mut changed = true;
        match a {
            // 2 つ目のデータのカラムを読んでいる間は、ほかの組みへ移らない（読み終えて軸が決まってから）
            Act::Mode(_) | Act::Tab(_) if self.link.after.is_some() => changed = false,
            Act::Mode(k) => match (k, self.is_link(), self.calc_on()) {
                ("calc", false, _) => {
                    msg = self.start_link(true, sources);
                    changed = false;
                }
                ("link", false, _) => {
                    msg = self.start_link(false, sources);
                    changed = false;
                }
                ("calc", true, false) => self.calc_begin(sources),
                ("link", true, true) => self.calc_stop(),
                ("one", true, _) => {
                    self.unlink();
                    msg = Some("1 つ目のデータだけのパネルに戻しました".into());
                }
                _ => changed = false,
            },
            Act::Tab(i) => {
                self.select(i);
                changed = false;
            }
            Act::SideAdd if self.is_board() => {
                if let Err(m) = self.group_add() {
                    return Done { msg: Some(m), ..Default::default() };
                }
            }
            Act::SideMove(d) if self.is_board() => changed = self.group_shift(d),
            Act::SideDel if self.is_board() => {
                if let Err(m) = self.group_del() {
                    return Done { msg: Some(m), ..Default::default() };
                }
            }
            Act::SideAdd => {
                let n = self.sides().len();
                if n >= MAX_SIDES {
                    return Done { msg: Some(format!("合わせるデータは {MAX_SIDES} つまでです")), ..Default::default() };
                }
                self.push_side();
                let last = self.sides().last().cloned().unwrap_or_default();
                let src = if s(&last, "source").is_empty() { json!("work") } else { last["source"].clone() };
                let g = json!({"title": "", "role": "", "build": "as", "source": src, "equip": "", "filters": [], "search": "", "period": null,
                    "basis": "work", "key": last["key"], "measure": {"agg": "lots"}});
                if let Some(l) = self.p["link"]["sides"].as_array_mut() {
                    l.push(g);
                }
                self.select(Some(n));
            }
            Act::SideMove(d) => {
                let Some(i) = self.side_at() else { return Done::default() };
                let Some(j) = i.checked_add_signed(d as isize).filter(|j| *j < self.sides().len()) else { return Done::default() };
                self.push_side();
                if let Some(l) = self.p["link"]["sides"].as_array_mut() {
                    l.swap(i, j);
                }
                if self.calc_on() {
                    msg = self.calc_moved(&|k| {
                        Some(if k == i {
                            j
                        } else if k == j {
                            i
                        } else {
                            k
                        })
                    });
                }
                self.side = Some((j, side_view(&self.sides()[j])));
            }
            Act::SideDel => {
                let Some(i) = self.side_at() else { return Done::default() };
                if self.sides().len() <= 2 {
                    let m = "合わせるデータは 2 つ以上要ります（やめるときは「全体」で「1 つのデータ」を選びます）";
                    return Done { msg: Some(m.into()), ..Default::default() };
                }
                self.side = None;
                if let Some(l) = self.p["link"]["sides"].as_array_mut() {
                    l.remove(i);
                }
                if self.calc_on() {
                    msg = self.calc_moved(&|k| match k.cmp(&i) {
                        std::cmp::Ordering::Less => Some(k),
                        std::cmp::Ordering::Equal => None,
                        std::cmp::Ordering::Greater => Some(k - 1),
                    });
                }
                self.select(None);
            }
            Act::Role(i, k) => {
                // 目標・実績は 1 つずつ
                for (j, x) in self.p["link"]["sides"].as_array_mut().into_iter().flatten().enumerate() {
                    if j == i || (!k.is_empty() && s(x, "role") == k) {
                        x["role"] = json!(if j == i { k } else { "" });
                    }
                }
            }
            Act::Build(i, k) => {
                if let Some(x) = self.side_mut(i) {
                    x["build"] = json!(k);
                }
            }
            Act::Extra(k) => {
                let mut ex = arr(&self.p["link"]["extra"]).to_vec();
                match ex.iter().position(|x| x == k) {
                    Some(at) => {
                        ex.remove(at);
                    }
                    None => ex.push(json!(k)),
                }
                self.p["link"]["extra"] = Value::Array(ex);
            }
            Act::Add(k) => msg = self.calc_add(k, sources),
            Act::Del(i) => {
                if self.link.calcs.len() < 2 || i >= self.link.calcs.len() {
                    return Done::default();
                }
                self.link.calcs.remove(i);
                self.calc_commit();
            }
            Act::Cut(to) => {
                for x in self.p["link"]["sides"].as_array_mut().into_iter().flatten() {
                    let day = s(&x["key"], "column") == "@workday";
                    x["key"]["part"] = json!(if day && to == "date" { "" } else { to });
                }
            }
            Act::Pct(i, on) => {
                if let Some(c) = self.link.calcs.get_mut(i) {
                    c.pct = on;
                }
                self.calc_commit();
            }
            Act::Only(on) => {
                if let Some(l) = self.p["link"].as_object_mut() {
                    if on {
                        l.insert("only".into(), json!(true));
                    } else {
                        l.remove("only");
                    }
                }
            }
        }
        // 組む物のデータが替わったら、カラムを読み直す（全体の札はカラムを使わない）
        let reload = !self.is_whole() && self.asked != self.fields_ask();
        if reload {
            self.fields = None;
            self.err.clear();
        } else if self.link.after.is_some() && self.fields.is_some() {
            // 2 つ目のデータのカラムはもう読んである（同じデータ）: そのまま続ける
            let d = self.link_loaded(sources);
            return Done { msg: d.msg.or(msg), changed: true, reload: false };
        }
        Done { msg, changed, reload }
    }

    /// 選ぶ欄（lc-kind=番号・lc-side=番号:前か後ろ・lc-dec=番号）で選んだ。計算の欄でなければ false。
    pub fn link_pick(&mut self, name: &str, v: &str, sources: &[Value]) -> bool {
        let Some((k, at)) = name.split_once('=') else { return false };
        let n = self.sides().len();
        let (i, back) = at.split_once(':').map_or((at, false), |(i, b)| (i, b == "1"));
        let Some(mut c) = i.parse::<usize>().ok().and_then(|i| self.link.calcs.get(i)).cloned() else { return false };
        let i: usize = i.parse().unwrap_or(0);
        let name_of = |x: Option<usize>| self.side_name(x.unwrap_or(0), sources);
        match k {
            "lc-side" => {
                let (Some((a, op, b)), Some(to)) = (pair(&c.text), v.chars().next().and_then(link::mark_at)) else { return true };
                // 名前を自分で付けていなければ、データに合わせる（前の名は、選ぶ前の ① の名から）
                let was = a.map_or_else(|| link::preset_name("rate", "データ"), |a| link::preset_name("rate", &name_of(Some(a))));
                let next = if back { (a, op, Some(to)) } else { (Some(to), op, b) };
                c.put(&join(next), n);
                if !back && c.pct && c.name == was {
                    c.name = link::preset_name("rate", &name_of(Some(to)));
                }
            }
            "lc-kind" => {
                let m = pair(&c.text);
                if v == "raw" {
                    c.raw = true;
                    c.put(&c.text.clone(), n);
                } else {
                    let u = link::uses(&c.text);
                    let first = name_of(m.and_then(|m| m.0));
                    let auto = c.name.is_empty() || PRESETS.iter().any(|q| link::preset_name(q.0, &first) == c.name);
                    c.raw = false;
                    c.pct = v == "rate";
                    if auto {
                        c.name = link::preset_name(v, &first);
                        c.dec = dec_of(v);
                    }
                    let (a, b) = m.map_or((u.first().copied(), u.get(1).copied()), |m| (m.0, m.2));
                    c.put(&join((a, op_of(v), b)), n);
                }
            }
            "lc-dec" => c.dec = v.parse().unwrap_or(2),
            _ => return false,
        }
        self.link.calcs[i] = c;
        self.calc_commit();
        true
    }

    /// 計算の欄に打った（式・名前・単位）。
    pub fn link_type(&mut self, what: &str, i: usize, v: &str) {
        let n = self.sides().len();
        let cut = |m: usize| v.trim().chars().take(m).collect::<String>();
        let Some(c) = self.link.calcs.get_mut(i) else { return };
        match what {
            "text" => c.put(&v.chars().take(TEXT_MAX).collect::<String>(), n),
            "name" => c.name = cut(NAME_MAX),
            _ => c.unit = cut(UNIT_MAX),
        }
        self.calc_commit();
    }

    /// 組んでいるデータの名前。
    pub fn set_side_title(&mut self, v: &str) {
        if let Some(x) = self.side_at().and_then(|i| self.side_mut(i)) {
            x["title"] = json!(v.trim().chars().take(NAME_MAX).collect::<String>());
        }
    }

    /// 書きかけのまま当てたときの知らせ（読めた式が前にある物は前の形で、まだ無い物は出さずに当てた）。無ければ None。
    pub fn bad_note(&self) -> Option<String> {
        if !self.calc_on() {
            return None;
        }
        let of = |has: bool| {
            let xs = self.link.calcs.iter().filter(|c| !c.error.is_empty() && c.expr.is_empty() != has);
            xs.map(|c| format!("「{}」", c.called())).collect::<String>()
        };
        let (old, none) = (of(true), of(false));
        let mut out = Vec::new();
        if !old.is_empty() {
            out.push(format!("書きかけの計算{old}は、直す前の式で当てました"));
        }
        if !none.is_empty() {
            out.push(format!("書きかけの計算{none}は、式がまだ読めないので出していません"));
        }
        (!out.is_empty()).then(|| out.join("。"))
    }
}

/// 合わせるデータ → ふつうのパネルの形（groupView。行の段は軸 1 つ・値は 1 つ）。
fn side_view(g: &Value) -> Value {
    let or = |k: &str, v: Value| if truthy(&g[k]) { g[k].clone() } else { v };
    let mut t = json!({"visual": "none", "source": g["source"], "equip": or("equip", json!("")), "equips": or("equips", json!([])), "filters": or("filters", json!([])),
        "search": or("search", json!("")), "period": or("period", Value::Null), "basis": or("basis", json!("work")),
        "body": {"rows": if truthy(&g["key"]) { json!([g["key"]]) } else { json!([]) }, "cols": [], "measures": [or("measure", json!({"agg": "lots"}))], "grand": true}});
    if truthy(&g["calc"]) {
        t["calc"] = g["calc"].clone();
    }
    t
}

/// 日付の軸の単位（日・年月・年の鍵。日付の軸でなければ、そのまとめ方の鍵）。
fn cut_of(k: &Value) -> String {
    match (s(k, "column"), s(k, "part")) {
        ("@workday", "") => "date".into(),
        (_, p) => p.into(),
    }
}

fn source_name(sources: &[Value], key: &str) -> String {
    sources.iter().find(|x| s(x, "key") == key).map(|x| s(x, "name").to_string()).unwrap_or_default()
}

/// 役割（目標・実績）の後ろに置くデータの名（dataOf）: 役割の「実績」と元の「実績」が同じ字で重なったので「実績のデータ」と言う。
pub(super) fn data_of(n: &str) -> String {
    if n.is_empty() || n.ends_with("データ") {
        n.into()
    } else {
        format!("{n}のデータ")
    }
}

/// 軸の字（keyText）。
fn key_text(k: &Value) -> String {
    if !truthy(k) {
        return "（軸を選ぶ）".into();
    }
    let part = s(k, "part");
    let tail = if part.is_empty() { String::new() } else { format!("（{}）", part_name(s(k, "column"), part)) };
    format!("{}{tail}", dim_label(k))
}

/* ---- 見せる値 ---- */

/// 選びの札 1 枚（鍵・名前・選んでいるか）。
pub type Seg = (&'static str, &'static str, bool);

fn segs(list: &[(&'static str, &'static str)], cur: &str) -> Vec<Seg> {
    list.iter().map(|(k, n)| (*k, *n, *k == cur)).collect()
}

/// 札（全体・データ ①〜④）。
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Tab {
    /// None は全体
    pub i: Option<usize>,
    pub name: String,
    pub small: String,
    pub on: bool,
    /// 役割（帯の色）
    pub role: String,
    /// 計算の組みか（帯は図のデータごとの色）
    pub calc: bool,
    /// 書きかけの計算の数（全体の札だけ）
    pub bad: usize,
    /// 帯の色（合わせた表のまとまり。無ければ役割か、図のデータごとの色）
    pub color: Option<u32>,
}

/// 合わせ方のカード（並べる・目標と比べる）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Card {
    pub title: String,
    pub role: String,
    pub roles: Vec<Seg>,
    pub axis: String,
    pub val: String,
    pub builds: Vec<Seg>,
    /// グラフのどこに出るか（前の字・強い字）
    pub place: (String, String),
}

/// 「計算する」のデータの札（番号・名前・何を数えるか・全部の計・計の添え書き・作り方）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct CalcCard {
    pub no: &'static str,
    pub name: String,
    pub meta: String,
    pub total: String,
    pub whole: String,
    pub builds: Vec<Seg>,
}

/// 計算の札の、前か後ろのデータ（番号・選ぶ札の字・計に使った数）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Part {
    pub at: Option<usize>,
    pub label: String,
    pub num: String,
}

/// 計算 1 つ（数の入った等式）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Band {
    pub kind: &'static str,
    /// 2 つのデータの形のとき（前・後ろ）
    pub parts: Option<(Part, Part)>,
    /// 式で書くとき（いまの字・計に使った数を入れた式）
    pub raw: Option<(String, String)>,
    pub name: String,
    pub ans: String,
    pub ans_unit: String,
    pub error: bool,
    pub bad: bool,
    /// 知らせ（強い字・ふつうの字）
    pub warn: String,
    pub why: String,
    pub pct: bool,
    pub unit: String,
    pub dec: u64,
}

/// 「全体」の札の中身。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Whole {
    Link {
        cards: Vec<Card>,
        diff: bool,
        rate: bool,
        /// 目標と実績が 1 つずつ決まっているか（差・達成率を選べる）
        both: bool,
    },
    Calc {
        cards: Vec<CalcCard>,
        /// 軸の知らせと、そろえる手（鍵・名前）
        axis: Option<(String, Option<(&'static str, &'static str)>)>,
        bands: Vec<Band>,
        full: bool,
        only: bool,
        /// 「計算だけ／元の数も」が効かない形（値を 1 つしか描けない・計算を描けない）
        fixed: bool,
        graph: String,
    },
}

/// データの札の頭（役割か名前・作り方）と、足（左右へ・外す）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Side {
    pub i: usize,
    pub calc: bool,
    pub roles: Vec<Seg>,
    pub title: String,
    pub placeholder: String,
    pub builds: Vec<Seg>,
    pub hint: &'static str,
    pub left: bool,
    pub right: bool,
    pub del: bool,
}

/// 組む所の合わせるデータの見せる値。
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Vm {
    /// 数える物の 3 つの選び（データの札では出さない）
    pub modes: Vec<Seg>,
    pub tabs: Vec<Tab>,
    pub more: bool,
    /// 足す札の字
    pub add: &'static str,
    pub whole: Option<Whole>,
    pub side: Option<Side>,
}

/// 数の字（小数 2 桁まで。無ければ「–」）。
fn num(v: Option<f64>) -> String {
    v.map_or("–".into(), |v| super::fmt::upto(v, 2))
}

impl Compose {
    /// 計算 c の答え（値・計に使った数）。いまの式とまだ合わない答え（数え直している間）は None。
    fn calc_ans<'a>(&self, c: &Calc, d: Option<&'a Value>) -> Option<(Option<f64>, &'a Value)> {
        let d = d?;
        let k = self.link.calcs.iter().filter(|x| !x.expr.is_empty()).position(|x| std::ptr::eq(x, c))?;
        let ms = arr(&d["measures"]);
        let j = ms.iter().position(|m| s(m, "role") == "calc" && m["calc"].as_u64() == Some(k as u64))?;
        let g = arr(&d["cells"]).iter().find(|x| arr(&x["r"]).is_empty() && arr(&x["c"]).is_empty())?;
        let used = d["link"]["calcs"].get(k)?;
        let same = link::tight(s(&ms[j], "expr")) == c.expr && (s(&ms[j], "utext") == "%") == c.pct;
        same.then(|| (g["v"][j].as_f64(), used))
    }

    fn band_vm(&self, c: &Calc, d: Option<&Value>, sources: &[Value]) -> Band {
        let kind = c.kind();
        let live = !c.expr.is_empty() && c.error.is_empty();
        let a = if c.error.is_empty() { self.calc_ans(c, d) } else { None };
        let sp = a.map(|a| link::span_text(a.1));
        let part = |g: Option<usize>| Part {
            at: g,
            label: g.map_or("データを選ぶ".into(), |g| format!("{} {}", MARKS[g], self.side_name(g, sources))),
            num: match (g, a) {
                (Some(g), Some(a)) if truthy(&a.1["terms"]) => num(a.1["terms"][MARKS[g]].as_f64()),
                (Some(_), _) if live => "…".into(),
                _ => "–".into(),
            },
        };
        let two = if kind == "raw" { None } else { pair(&c.text) };
        let cum: String = link::uses(&c.expr)
            .into_iter()
            .filter(|j| self.sides().get(*j).is_some_and(|x| s(x, "build") == "cum"))
            .map(|j| MARKS[j])
            .collect();
        let (warn, why) = if !c.error.is_empty() {
            (format!("⚠ {}", c.error), if c.expr.is_empty() { "直すまで出しません" } else { "前の式で表示中" }.to_string())
        } else {
            match (&sp, a) {
                (Some(sp), _) if sp.none => {
                    ("⚠ そろう日付がありません（データの日付の単位と期間を確かめてください）".into(), String::new())
                }
                (Some(_), Some((None, _))) => (String::new(), "計を出せません（0 で割る・足せない数）".into()),
                (Some(sp), _) => {
                    let why = if sp.why.is_empty() { String::new() } else { format!("（{}）", sp.why) };
                    let cum = if cum.is_empty() { String::new() } else { format!("・{cum}は積み上げ（累計）") };
                    (String::new(), format!("使った数は{}{why}{cum}", sp.span))
                }
                _ => Default::default(),
            }
        };
        let (ans, shown) = match a {
            _ if !live => ("–".to_string(), false),
            None => ("…".into(), false),
            Some((None, _)) => ("–".into(), false),
            Some((Some(v), _)) => (super::fmt::fixed(v, c.dec as usize), true),
        };
        Band {
            kind,
            parts: two.map(|(x, _, y)| (part(x), part(y))),
            raw: (kind == "raw").then(|| {
                let sum = a.filter(|_| live).map(|a| link::sum_text(&c.text, a.1, &|v| num(Some(v)))).unwrap_or_default();
                (link::show(&c.text), sum)
            }),
            name: c.name.clone(),
            ans,
            ans_unit: if !shown {
                String::new()
            } else if c.pct {
                "%".into()
            } else {
                c.unit.clone()
            },
            error: !c.error.is_empty(),
            bad: !c.error.is_empty() || sp.is_some_and(|x| x.none),
            warn,
            why,
            pct: c.pct,
            unit: c.unit.clone(),
            dec: c.dec,
        }
    }

    /// 軸の知らせ（軸が決まっていない・日付とほかが交ざる・日付の単位が違う）と、いちばん粗い単位にそろえる手。
    fn axis_note(&self) -> Option<(String, Option<(&'static str, &'static str)>)> {
        let ks: Vec<&Value> = self.sides().iter().map(|x| &x["key"]).collect();
        if let Some(i) = ks.iter().position(|k| !truthy(k)) {
            return Some((format!("⚠ {} の軸が決まっていません。「組む ›」で行の段を 1 つ決めてください", MARKS[i]), None));
        }
        let time: Vec<bool> = ks.iter().map(|k| is_time_dim(k)).collect();
        if time.iter().any(|t| *t != time[0]) {
            return Some(("⚠ 日付の軸と日付でない軸が交ざっています。「組む ›」で同じ種類の軸にそろえてください".into(), None));
        }
        let cs: Vec<usize> = ks.iter().map(|k| CUTS.iter().position(|c| c.0 == cut_of(k))).collect::<Option<_>>()?;
        let to = *cs.iter().max()?;
        if !time[0] || cs.iter().all(|c| *c == cs[0]) {
            return None;
        }
        let each: Vec<String> = cs.iter().enumerate().map(|(i, c)| format!("{}{}", MARKS[i], CUTS[*c].1)).collect();
        Some((format!("⚠ 日付の単位が違います（{}）", each.join("・")), Some(CUTS[to])))
    }

    /// グラフの行の添え書き: 値を 1 つしか描けない形・右の目盛りで小さすぎる計算（黙って見えなくしない）。
    fn graph_note(&self, d: Option<&Value>) -> String {
        let visual = self.visual();
        let form = super::visual::name(visual);
        let live: Vec<&Calc> = self.link.calcs.iter().filter(|c| !c.expr.is_empty()).collect();
        if SUMS.contains(&visual) {
            return format!("⚠ {form}は計算（率・差など）を描けません。時系列・縦棒などへ");
        }
        if super::visual::one(visual) {
            return if live.len() > 1 {
                format!("{form}は「{}」だけを描きます", live[0].name)
            } else {
                format!("{form}は計算だけを描きます")
            };
        }
        let Some(d) = d.filter(|_| TREND.contains(&visual)) else { return String::new() };
        let tops: Vec<(&str, f64)> = arr(&d["measures"])
            .iter()
            .enumerate()
            .filter(|(_, m)| s(m, "role") == "calc")
            .map(|(j, m)| {
                let cells = arr(&d["cells"]).iter().filter(|x| !arr(&x["r"]).is_empty());
                (s(m, "name"), cells.map(|x| x["v"][j].as_f64().unwrap_or(0.).abs()).fold(0., f64::max))
            })
            .filter(|x| x.1 > 0.)
            .collect();
        let max = tops.iter().map(|x| x.1).fold(0., f64::max);
        let low: String = tops.iter().filter(|x| x.1 < max * 0.05).map(|x| format!("「{}」", x.0)).collect();
        if low.is_empty() {
            low
        } else {
            format!("⚠ {low}は小さすぎて 0 に見えます。別のパネルへ")
        }
    }

    /// i 番目のデータをいま何で描くか（棒・線・面。推移の形のほかは ""。今の画面の sideKind）。
    /// 前は役割で決め打ちで、目標を ② に替えると、カードは「棒」・図は線と食い違った。
    fn side_kind(&self, d: Option<&Value>, i: usize) -> &'static str {
        let (v, m) = (self.visual(), &self.sides()[i]["measure"]);
        if !TREND.contains(&v) {
            return "";
        }
        let agg = if truthy(m) { s(m, "agg") } else { "lots" };
        let base = match v {
            "combo" if i == 0 => "bar",
            "line" | "combo" => "line",
            _ if i > 0 => "line",
            "time" if super::compose::ADDITIVE.contains(&agg) && !truthy(&m["show"]) => "bar",
            "time" => "line",
            _ => "area",
        };
        let ms = d.map_or(&[][..], |d| arr(&d["measures"]));
        let own = ms.get(i).filter(|x| x["side"].as_u64() == Some(i as u64)).map(|x| {
            let f = super::series::ser_fmt(&self.p["fmt"], ms);
            s(&f["series"][super::series::name(ms, x).as_str()], "kind").to_string()
        });
        match own.as_deref().filter(|k| !k.is_empty()).unwrap_or(base) {
            "bar" => "棒",
            "line" => "線",
            "area" => "面",
            _ => "",
        }
    }

    fn whole_vm(&self, d: Option<&Value>, sources: &[Value]) -> Whole {
        let m0 = json!({"agg": "lots"});
        let meas = |x: &Value| meas_head(if truthy(&x["measure"]) { &x["measure"] } else { &m0 });
        let builds = |x: &Value| segs(&BUILDS, if s(x, "build") == "cum" { "cum" } else { "as" });
        if self.calc_on() {
            let totals = d.map(|d| arr(&d["link"]["totals"])).filter(|t| t.len() == self.sides().len());
            let cards = self.sides().iter().enumerate().map(|(i, x)| CalcCard {
                no: MARKS[i],
                name: self.side_name(i, sources),
                meta: format!("{}・{}　{}", source_name(sources, s(x, "source")), meas(x), key_text(&x["key"])),
                total: totals.map_or("…".into(), |t| num(t[i].as_f64())),
                whole: if matches!(s(&x["measure"], "agg"), "lots" | "distinct") { "重なりを除く計" } else { "全部の計" }.into(),
                builds: builds(x),
            });
            let one = super::visual::one(self.visual());
            let fixed = one || SUMS.contains(&self.visual());
            return Whole::Calc {
                cards: cards.collect(),
                axis: self.axis_note(),
                bands: self.link.calcs.iter().map(|c| self.band_vm(c, d, sources)).collect(),
                full: self.link.calcs.len() >= link::MAX,
                only: if fixed { one } else { truthy(&self.p["link"]["only"]) },
                fixed,
                graph: self.graph_note(d),
            };
        }
        let diag = matches!(self.visual(), "diag45" | "scatter");
        let place = |r: &str, i: usize| {
            let (a, b) = match (r, diag, self.side_kind(d, i)) {
                ("target", true, _) => ("→ 45度線の", "横軸"),
                ("actual", true, _) => ("→ 45度線の", "縦軸"),
                (_, _, "") => ("→ 並べて比べる", ""),
                (_, _, k) => ("→ グラフの", k),
            };
            (a.to_string(), b.to_string())
        };
        let cards = self.sides().iter().enumerate().map(|(i, x)| {
            let title = if s(x, "title").is_empty() { data_of(&source_name(sources, s(x, "source"))) } else { s(x, "title").into() };
            Card {
                title: format!("{} {title}", MARKS[i]),
                role: s(x, "role").into(),
                roles: segs(&ROLES, s(x, "role")),
                axis: key_text(&x["key"]),
                val: meas(x),
                builds: builds(x),
                place: place(s(x, "role"), i),
            }
        });
        let ex = |k: &str| arr(&self.p["link"]["extra"]).iter().any(|x| x == k);
        let has = |r: &str| self.sides().iter().any(|x| s(x, "role") == r);
        Whole::Link { cards: cards.collect(), diff: ex("diff"), rate: ex("rate"), both: has("target") && has("actual") }
    }

    /// 組む所の合わせるデータの見せる値（ふつうのパネルでは、数える物の選びだけ）。d … 組むパネルのいまの答え。
    pub fn link_vm(&self, d: Option<&Value>, sources: &[Value]) -> Vm {
        let on = self.calc_on();
        let mode = match (self.is_link(), on) {
            (false, _) => "one",
            (_, true) => "calc",
            _ => "link",
        };
        let at = self.side_at();
        let modes = if at.is_none() { segs(&MODES, mode) } else { Vec::new() };
        if !self.is_link() {
            return Vm { modes, ..Default::default() };
        }
        let head = Tab {
            i: None,
            name: "全体".into(),
            small: if on { "計算・形" } else { "合わせ方・形" }.into(),
            on: at.is_none(),
            role: String::new(),
            calc: on,
            bad: if on { self.link.calcs.iter().filter(|c| !c.error.is_empty()).count() } else { 0 },
            color: None,
        };
        let sides = self.sides().iter().enumerate().map(|(i, g)| {
            let (role, title) = (s(g, "role"), s(g, "title"));
            let name = match ROLES.iter().find(|r| r.0 == role && !role.is_empty()) {
                Some(r) => r.1.to_string(),
                None if on => self.side_name(i, sources),
                None if title.is_empty() => "比べる".into(),
                None => title.into(),
            };
            Tab {
                i: Some(i),
                name: format!("{} {name}", MARKS[i]),
                small: match (title.is_empty(), role.is_empty()) {
                    (false, false) => title.into(),
                    (false, true) if on => source_name(sources, s(g, "source")),
                    // 計算では 1 段目が元の名なので、数える値を言う（同じ字を 2 度言わない）
                    (true, true) if on && truthy(&g["measure"]) => meas_head(&g["measure"]),
                    (true, true) if on => meas_head(&json!({"agg": "lots"})),
                    _ => data_of(&source_name(sources, s(g, "source"))),
                },
                on: at == Some(i),
                role: role.into(),
                calc: on,
                bad: 0,
                color: None,
            }
        });
        let n = self.sides().len();
        let side = at.map(|i| {
            let g = &self.sides()[i];
            let cum = s(g, "build") == "cum";
            Side {
                i,
                calc: on,
                roles: segs(&ROLES, s(g, "role")),
                title: s(g, "title").into(),
                placeholder: source_name(sources, s(g, "source")),
                builds: segs(&BUILDS, if cum { "cum" } else { "as" }),
                hint: if cum { "軸の並びに足していく（累計）" } else { "軸の値ごとの数のまま" },
                left: i > 0,
                right: i + 1 < n,
                del: n > 2,
            }
        });
        Vm {
            modes,
            tabs: std::iter::once(head).chain(sides).collect(),
            more: n < MAX_SIDES,
            add: "＋ データ",
            whole: at.is_none().then(|| self.whole_vm(d, sources)),
            side,
        }
    }

    /// 計算の選ぶ欄の選び（値・字）といまの値。計算の欄でなければ None。
    pub fn link_opts(&self, name: &str, sources: &[Value]) -> Option<(Vec<(String, String)>, String)> {
        let (k, at) = name.split_once('=')?;
        let (i, back) = at.split_once(':').map_or((at, false), |(i, b)| (i, b == "1"));
        let c = self.link.calcs.get(i.parse::<usize>().ok()?)?;
        match k {
            "lc-kind" => Some((KINDS.iter().map(|(k, n)| (k.to_string(), n.to_string())).collect(), c.kind().into())),
            "lc-dec" => Some(((0..=4).map(|n| (n.to_string(), dec_text(n))).collect(), c.dec.to_string())),
            "lc-side" => {
                let (a, _, b) = pair(&c.text)?;
                let cur = if back { b } else { a };
                let mut xs: Vec<(String, String)> = Vec::new();
                if cur.is_none() {
                    xs.push((String::new(), "データを選ぶ".into()));
                }
                xs.extend((0..self.sides().len()).map(|j| (MARKS[j].to_string(), format!("{} {}", MARKS[j], self.side_name(j, sources)))));
                Some((xs, cur.map_or(String::new(), |i| MARKS[i].into())))
            }
            _ => None,
        }
    }

    /// 合わせたデータの組み方（fitInfo: 値＝データの数〈どれも数〉。軸が日なら時の形）。
    pub(super) fn link_fit(&self) -> super::visual::Fit {
        let n = self.sides().len();
        let k = &self.sides()[0]["key"];
        let on = self.calc_on();
        super::visual::Fit {
            rows: 1,
            meas: n,
            num_meas: n,
            add_meas: if on { 0 } else { n },
            additive: !on,
            time: truthy(k) && is_time_dim(k),
            month: truthy(k) && super::compose::is_month_dim(k),
            ..Default::default()
        }
    }
}

/// 小数の桁の字。
pub fn dec_text(n: u64) -> String {
    if n == 0 {
        "整数".into()
    } else {
        format!("小数 {n} 桁")
    }
}

/// 式に入れる札（データの番号・演算子）。
pub fn keys(sides: usize) -> Vec<&'static str> {
    MARKS.iter().take(sides).copied().chain(OPS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources() -> Vec<Value> {
        vec![json!({"key": "work", "name": "実績", "place": "x"}), json!({"key": "qa", "name": "品質データ", "place": "y"})]
    }

    fn work() -> Value {
        json!({"special": [{"column": "@equip", "name": "設備"}, {"column": "@workday", "name": "作業日", "date": true}], "fields": []})
    }

    fn qa() -> Value {
        json!({"special": [], "fields": [{"column": "発生日", "date": true}]})
    }

    /// 作業日ごとの実績の本数のパネルから「数える物」を選び、2 つ目のデータのカラムを読み終えた所まで。
    fn begin(mode: &'static str) -> (Compose, Option<String>) {
        let p = json!({"id": "p1", "visual": "time", "source": "work", "body": {"rows": [{"column": "@workday", "part": ""}], "measures": [{"agg": "lots"}]}});
        let src = sources();
        let mut c = Compose::open(&p, &src, false);
        c.fields = Some(work());
        c.asked = c.fields_ask();
        c.link_act(Act::Mode(mode), &src);
        c.fields = Some(if mode == "calc" { qa() } else { work() });
        c.asked = c.fields_ask();
        let msg = c.link_loaded(&src).msg;
        (c, msg)
    }

    fn calcs(c: &Compose) -> Vec<(String, String, String)> {
        c.link.calcs.iter().map(|x| (x.name.clone(), x.text.clone(), x.expr.clone())).collect()
    }

    /// 「計算する」を選ぶだけで ① ÷ ② の率が出る: 2 つ目は違うデータ・軸はそのデータの日付の列で同じ区切り。
    /// 「並べる」へ戻しても計算は覚えていて、「1 つのデータ」で元のパネルに戻る。
    #[test]
    fn choosing_calc_gives_a_rate_at_once() {
        let src = sources();
        let (mut c, msg) = begin("calc");
        assert!(msg.unwrap().starts_with("① と ② から率を出しました"));
        assert!(c.side_at().is_none() && c.calc_on());
        assert_eq!(c.p["link"]["sides"][1]["source"], "qa");
        assert_eq!(c.p["link"]["sides"][1]["key"], json!({"column": "発生日", "part": "date"}));
        assert_eq!(c.p["link"]["calcs"], json!([{"name": "率", "expr": "①÷②", "dec": 1, "pct": true}]));
        c.link_type("name", 0, "不良率");
        c.link_act(Act::Mode("link"), &src);
        assert!(!c.calc_on() && c.p["link"]["calcs"].is_null());
        c.link_act(Act::Mode("calc"), &src);
        assert_eq!(calcs(&c)[0].0, "不良率");
        c.link_act(Act::Mode("one"), &src);
        assert!(c.p["link"].is_null() && c.p["source"] == "work" && c.p["body"]["rows"][0]["column"] == "@workday");
    }

    /// 書きかけの式は、組みに入れない（パネルは前の式のまま）。当てるときは、そのことを知らせる。
    #[test]
    fn a_half_written_formula_keeps_the_last_one() {
        let (mut c, _) = begin("calc");
        c.link_type("text", 0, "①÷");
        assert!(!c.link.calcs[0].error.is_empty());
        assert_eq!(c.p["link"]["calcs"][0]["expr"], "①÷②");
        assert_eq!(c.bad_note().as_deref(), Some("書きかけの計算「率」は、直す前の式で当てました"));
        c.link_type("text", 0, "②÷①");
        assert_eq!((c.bad_note(), &c.p["link"]["calcs"][0]["expr"]), (None, &json!("②÷①")));
    }

    /// データを動かすと式の番号も付いて行き、外したデータを使っていた計算は、選び直すまで前の答えを出さない。
    #[test]
    fn moving_a_data_keeps_what_the_formula_means() {
        let src = sources();
        let (mut c, _) = begin("calc");
        c.link_act(Act::SideAdd, &src);
        c.link_act(Act::Tab(Some(1)), &src);
        c.link_act(Act::SideMove(1), &src);
        assert_eq!(calcs(&c)[0].1, "①÷③");
        assert_eq!(c.p["link"]["sides"][2]["source"], "qa");
        let d = c.link_act(Act::SideDel, &src);
        assert!(d.msg.unwrap().contains("外したデータを使っていました"));
        assert!(!c.link.calcs[0].error.is_empty() && c.p["link"]["calcs"].is_null());
        // 2 つしか無いときは外せない
        c.link_act(Act::Tab(Some(1)), &src);
        assert!(c.link_act(Act::SideDel, &src).msg.unwrap().starts_with("合わせるデータは 2 つ以上要ります"));
        assert_eq!(c.sides().len(), 2);
    }

    /// 並べる: 目標と実績は 1 つずつ（③ を目標にすると ① は比べる）。両方あるときだけ差と達成率を足せる。
    #[test]
    fn target_and_actual_are_one_each() {
        let src = sources();
        let (mut c, _) = begin("link");
        let roles = |c: &Compose| c.sides().iter().map(|x| s(x, "role").to_string()).collect::<Vec<_>>();
        assert_eq!(roles(&c), ["target", "actual"]);
        c.link_act(Act::SideAdd, &src);
        c.link_act(Act::Role(2, "target"), &src);
        assert_eq!(roles(&c), ["", "actual", "target"]);
        c.link_act(Act::Tab(None), &src);
        let both = |c: &Compose| matches!(c.link_vm(None, &src).whole, Some(Whole::Link { both: true, .. }));
        assert!(both(&c));
        c.link_act(Act::Role(1, ""), &src);
        assert!(!both(&c));
    }

    /// カードの「グラフの棒／線」は、役割でなく、いま描いている形を言う（目標を ② に替えると、カードは棒・図は線と食い違った）。
    #[test]
    fn cards_say_what_the_figure_draws() {
        let src = sources();
        let (mut c, _) = begin("link");
        let words = |c: &Compose| match c.link_vm(None, &src).whole {
            Some(Whole::Link { cards, .. }) => cards.iter().map(|x| x.place.1.clone()).collect::<Vec<_>>(),
            _ => vec![],
        };
        c.link_act(Act::Tab(None), &src);
        assert_eq!(words(&c), ["棒", "線"]);
        c.link_act(Act::Role(1, "target"), &src);
        assert_eq!(words(&c), ["棒", "線"], "目標を ② に替えても、② は線のまま");
        for (v, w) in [("line", ["線", "線"]), ("area", ["面", "線"]), ("column", ["", ""]), ("diag45", ["", "横軸"])] {
            c.p["visual"] = v.into();
            assert_eq!(words(&c), w, "{v}");
        }
    }

    /// 役割の「実績」と元の「実績」を同じ字で並べない。計算の札は、元の名を 2 度言わずに数える値を言う。
    #[test]
    fn side_names_do_not_repeat_the_role() {
        assert_eq!([data_of("実績"), data_of("品質データ"), data_of("")], ["実績のデータ", "品質データ", ""]);
        let src = sources();
        for (mode, want) in [("link", "のデータ"), ("calc", "ロット数")] {
            let (mut c, _) = begin(mode);
            c.link_act(Act::Tab(None), &src);
            let v = c.link_vm(None, &src);
            assert!(v.tabs[1].small.ends_with(want), "{mode} {:?}", v.tabs[1]);
        }
    }
}
