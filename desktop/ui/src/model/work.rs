//! 作業実績の「作業でまとめる」（段 G5-2。今の画面の lotlist-work.js）: 作業開始が同じ行（幅・丈で分割したロット）を 1 ロットと数え、
//! 日ごと・日＋直ごとのロット数を右の表に出す。数は中身（worksum.rs）が作り、ここは覚え・問い合わせに足す物・表に出す字を決める。

use super::fmt::num;
use super::xlsx::Sheet;
use serde_json::{json, Map, Value};

/// 覚え（範囲 → まとめ方・日付の数え方・並び・作業開始の列・合計する列・0 件の日）
pub const KEY: &str = "tpa.worklog.count.v1";
/// 直の外・時刻なし（中身の答えの直の番号）
const OUTSIDE: i64 = -1;
const NO_TIME: i64 = -2;
/// 勤務体系がまだ無いときに、1 押しで置く型の名
pub const TEMPLATE: &str = "交替勤務(1,2,3直)";

/// まとめ方（鍵・字・説明）
pub const MODES: [(&str, &str, &str); 3] = [
    ("none", "まとめない", "1 行ずつ並べます"),
    ("day", "日ごと", "作業開始が同じ行（分割したロット）を 1 ロットと数え、日ごとのロット数を右に出します"),
    ("dayshift", "日＋直ごと", "作業開始が同じ行（分割したロット）を 1 ロットと数え、日と直ごとのロット数を右に出します"),
];
/// 日付の数え方（鍵・字・説明）
pub const BASIS: [(&str, &str, &str); 2] = [
    (
        "work",
        "現場歴",
        "日を跨ぐ直（3直など）の跨いだ後を、前の日として数えます（勤務体系の「日付の数え方」）。1 回の直が 2 日に割れません",
    ),
    ("cal", "太陽暦", "暦の日付のまま数えます（日を跨ぐ直は 2 日に割れます）"),
];

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.)
}

/// 'YYYY-MM-DD' → 9/29(火)（long は 2026/09/29(火)）。読めなければ「日付なし」。
pub fn day_text(d: &str, long: bool) -> String {
    use chrono::Datelike;
    let Ok(t) = chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d") else { return "日付なし".into() };
    let w = ["日", "月", "火", "水", "木", "金", "土"][t.weekday().num_days_from_sunday() as usize];
    if long {
        format!("{}({w})", t.format("%Y/%m/%d"))
    } else {
        format!("{}/{}({w})", t.month(), t.day())
    }
}

/// 合計の字（大きい数は 3 桁区切り。小数は、100 以上なら 1 桁・小さければ 3 桁まで）。
pub fn total_text(v: f64) -> String {
    let p = if v.abs() >= 100. { 10. } else { 1000. };
    num((v * p).round() / p)
}

/// 押した日・直（日は空なら「日付なし」、直は日ごとなら無い）。
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub day: String,
    pub shift: Option<i64>,
}

/// この範囲の覚え。知らない印は、そのまま残す。
#[derive(Clone, Debug, PartialEq)]
pub struct Conf(Map<String, Value>);

impl Default for Conf {
    fn default() -> Self {
        Self::of(&Value::Null)
    }
}

impl Conf {
    fn of(v: &Value) -> Self {
        let base = json!({"mode": "none", "basis": "work", "order": "desc", "start": "", "total": "", "zero": true});
        let mut m = base.as_object().cloned().unwrap_or_default();
        m.extend(v.as_object().cloned().unwrap_or_default());
        Self(m)
    }

    pub fn load(all: &Value, scope: &str) -> Self {
        Self::of(&all[scope])
    }

    /// 覚えの全部に、この範囲の分を書いた形。
    pub fn keep(&self, all: &Value, scope: &str) -> Value {
        let mut m = all.as_object().cloned().unwrap_or_default();
        m.insert(scope.into(), Value::Object(self.0.clone()));
        Value::Object(m)
    }

    pub fn get(&self, k: &str) -> &str {
        self.0.get(k).and_then(Value::as_str).unwrap_or("")
    }

    pub fn set(&mut self, k: &str, v: Value) {
        self.0.insert(k.into(), v);
    }

    pub fn on(&self) -> bool {
        self.get("mode") != "none"
    }

    pub fn desc(&self) -> bool {
        self.get("order") != "asc"
    }

    pub fn zero(&self) -> bool {
        self.0.get("zero").is_none_or(|z| *z != json!(false))
    }

    fn cal(&self) -> bool {
        self.get("basis") == "cal"
    }

    pub fn by_shift(&self) -> bool {
        self.get("mode") == "dayshift"
    }

    fn mode_name(&self) -> &'static str {
        MODES.iter().find(|m| m.0 == self.get("mode")).unwrap_or(&MODES[0]).1
    }

    fn basis(&self) -> &'static (&'static str, &'static str, &'static str) {
        &BASIS[usize::from(self.cal())]
    }

    /// 保存した見方に入れる形（押した日・直は入れない）。
    pub fn view(&self) -> Value {
        let one = |k: &str| (k.to_string(), self.0.get(k).cloned().unwrap_or(Value::Null));
        Value::Object(["mode", "basis", "order", "start", "total", "zero"].iter().map(|k| one(k)).collect())
    }

    /// 保存した見方を当てた形（字と真偽の合う項だけ）。
    pub fn wear(&self, v: &Value) -> Self {
        let mut c = self.clone();
        for k in ["mode", "basis", "order", "start", "total"] {
            if v[k].is_string() {
                c.set(k, v[k].clone());
            }
        }
        if v["zero"].is_boolean() {
            c.set("zero", v["zero"].clone());
        }
        c
    }

    /// 一覧の問い合わせに足す物（まとめないときは無し）。today は今日（0 件の日を、最後の作業から今日まで埋める）。
    pub fn sent(&self, pick: Option<&Pick>, today: &str) -> Vec<(&'static str, String)> {
        if !self.on() {
            return Vec::new();
        }
        let mut q: Vec<(&'static str, String)> =
            vec![("work", "1".into()), ("runs", "1".into()), ("basis", self.get("basis").into()), ("order", self.get("order").into())];
        for k in ["start", "total"] {
            q.extend(Some(self.get(k)).filter(|v| !v.is_empty()).map(|v| (k, v.to_string())));
        }
        if self.zero() {
            q.extend([("fill", "1".to_string()), ("until", today.to_string())]);
        }
        if let Some(p) = pick {
            q.push(("day", if p.day.is_empty() { "-".into() } else { p.day.clone() }));
            q.extend(p.shift.map(|n| ("shift", n.to_string())));
        }
        q
    }

    /// 集計表・スライサーに足す物（作業開始の列・日付の数え方。まとめていなくても効く）。
    pub fn beside(&self) -> Vec<(&'static str, String)> {
        ["basis", "start"].into_iter().map(|k| (k, self.get(k).to_string())).filter(|x| !x.1.is_empty()).collect()
    }
}

/// 表の列の頭（shift は直の番号）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Head {
    pub text: String,
    pub small: String,
    pub kind: Kind,
    #[serde(skip)]
    pub tip: String,
}

/// 列の役（色と字の強さが違う）。
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub enum Kind {
    Day,
    /// 直（色の番号。直の外・時刻なしは None）
    Shift(Option<usize>),
    Total,
    Sum,
    Rows,
}

/// 表のます 1 つ。
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Cell {
    pub text: String,
    /// 下に小さく出す合計
    pub small: String,
    /// 多さの色の濃さ（0〜1）
    pub deep: f32,
    pub on: bool,
    /// 押すと絞る直（None は日の全体）。押せないますは go が false
    pub go: bool,
    pub shift: Option<i64>,
    #[serde(skip)]
    pub tip: String,
}

/// 表の 1 日。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Line {
    pub day: String,
    /// 作業の無い日（淡く出す）
    pub empty: bool,
    /// 日の全体で絞っている
    pub on: bool,
    pub cells: Vec<Cell>,
}

/// 右の欄に見せる値。
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct Vm {
    pub title: String,
    /// 題の横（合計する列の名）
    pub sum: String,
    /// 作業開始の列が見つからない（ほかの項は空）
    pub lost: bool,
    pub desc: bool,
    pub sub: String,
    /// この設備の勤務体系の名
    pub pattern: String,
    /// 太陽暦か（選べるときだけ）
    pub cal: Option<bool>,
    /// 合計する列（選んだ物・選べる物〈列の名・見出し〉）
    pub total: (String, Vec<(String, String)>),
    /// 直が決まっていない（None はそうでない・true は、ここで決められる）
    pub ask: Option<bool>,
    pub notes: Vec<String>,
    pub zero: bool,
    /// 足した 0 件の日の数
    pub filled: usize,
    pub heads: Vec<Head>,
    pub sums: Vec<Cell>,
    pub lines: Vec<Line>,
    /// 作業開始の列（選んだ物・選べる物）と、時刻を読む列
    pub start: (String, Vec<String>),
    pub time: String,
}

/// 届いた答え（work）と、その覚え・押した日と直。
pub struct Work<'a> {
    pub c: &'a Conf,
    pub d: &'a Value,
    pub pick: Option<&'a Pick>,
}

impl Work<'_> {
    fn shifts(&self) -> &[Value] {
        arr(&self.d["shifts"])
    }

    fn buckets(&self) -> &[Value] {
        arr(&self.d["buckets"])
    }

    /// 直の列を出すか（日＋直ごとで、勤務体系が決まっている）。
    pub fn with_shift(&self) -> bool {
        self.c.by_shift() && !self.shifts().is_empty()
    }

    pub fn shift_name(&self, i: i64) -> String {
        match usize::try_from(i).ok() {
            Some(k) => {
                let name = self.shifts().get(k).map(|x| s(x, "name")).unwrap_or("");
                if name.is_empty() {
                    format!("直{}", k + 1)
                } else {
                    name.into()
                }
            }
            None if i == NO_TIME => "時刻なし".into(),
            None if self.shifts().is_empty() => String::new(),
            None => "直の外".into(),
        }
    }

    fn shift_tip(&self, i: i64) -> String {
        match usize::try_from(i).ok().and_then(|k| self.shifts().get(k)) {
            Some(x) => {
                let next = if x["crosses"] == true { "翌" } else { "" };
                format!("{} {}〜{next}{}", s(x, "name"), s(x, "start"), s(x, "end"))
            }
            None if i == NO_TIME => "作業開始に時刻が無い（日付だけの）作業。直を決められません".into(),
            None => "作業開始の時刻が、どの直の時間帯にも入らない作業（直の間の空き時間など）".into(),
        }
    }

    /// 押した日・直の字。
    pub fn pick_text(&self, p: &Pick) -> String {
        let shift = p.shift.filter(|_| self.c.by_shift()).map(|i| format!(" {}", self.shift_name(i)));
        format!("{}{}", day_text(&p.day, false), shift.unwrap_or_default())
    }

    /// 表の日の並びと、直の列（番号の順 → 直の外 → 時刻なし）。
    fn pivot(&self) -> (Vec<(&str, Vec<&Value>)>, Vec<i64>) {
        let mut days: Vec<(&str, Vec<&Value>)> = Vec::new();
        for b in self.buckets() {
            match days.iter_mut().find(|d| d.0 == s(b, "day")) {
                Some(d) => d.1.push(b),
                None => days.push((s(b, "day"), vec![b])),
            }
        }
        let has = |i: &i64| self.buckets().iter().any(|b| b["shift"].as_i64() == Some(*i));
        let cols = if self.with_shift() {
            (0..self.shifts().len() as i64).chain([OUTSIDE, NO_TIME].into_iter().filter(has)).collect()
        } else {
            Vec::new()
        };
        (days, cols)
    }

    fn total_column(&self) -> &str {
        s(self.d, "totalColumn")
    }

    /// ますの説明（12ロット（15行・うち分割した作業 2）・重量の合計 1,234）。
    fn tip(&self, list: &[&Value], label: &dyn Fn(&str) -> String) -> String {
        let split = match sum(list, "split") {
            0. => String::new(),
            x => format!("・うち分割した作業 {}", num(x)),
        };
        let total = match self.total_column() {
            "" => String::new(),
            c => format!("・{}の合計 {}", label(c), total_text(sum(list, "sum"))),
        };
        format!("{}ロット（{}行{split}）{total}", num(sum(list, "works")), num(sum(list, "rows")))
    }

    pub fn vm(&self, label: &dyn Fn(&str) -> String) -> Vm {
        let (c, d) = (self.c, self.d);
        let column = s(d, "column").to_string();
        let mut cands: Vec<String> = Vec::new();
        for x in std::iter::once(column.as_str()).chain(arr(&d["candidates"]).iter().filter_map(Value::as_str)) {
            if !x.is_empty() && !cands.iter().any(|y| y == x) {
                cands.push(x.into());
            }
        }
        let start = (column.clone(), cands);
        if column.is_empty() {
            return Vm { title: "日・直ごとのロット数".into(), lost: true, start, ..Default::default() };
        }
        let (days, cols) = self.pivot();
        let (by_shift, total) = (self.with_shift(), self.total_column());
        let unit = if by_shift { "日・直" } else { "日" };
        let mut notes = Vec::new();
        let t = &d["total"];
        if by_shift && n(t, "noTime") > 0. {
            notes.push(format!("時刻の無い作業が {} あります（直を決められないので「時刻なし」に数えました）。", num(n(t, "noTime"))));
        }
        if n(t, "noStamp") > 0. {
            notes.push(format!(
                "作業開始が空か日時と読めない行が {} あります（空の行は 1 行ずつ、同じ字の行は 1 作業と数えました）。",
                num(n(t, "noStamp"))
            ));
        }
        if c.zero() && n(d, "fillSkipped") > 0. {
            notes.push(format!(
                "表の期間が {} 日あり、長すぎるため 0 件の日は埋めていません（作業開始の日付を確かめてください）。",
                num(n(d, "fillSkipped"))
            ));
        }
        let head = |text: String, small: &str, kind: Kind, tip: String| Head { text, small: small.into(), kind, tip };
        let basis = c.basis();
        let mut heads = vec![head("日".into(), &format!("（{}）", basis.1), Kind::Day, basis.2.into())];
        for i in &cols {
            heads.push(head(self.shift_name(*i), "", Kind::Shift(usize::try_from(*i).ok().map(|k| k % 6)), self.shift_tip(*i)));
        }
        if by_shift {
            heads.push(head("計".into(), "", Kind::Total, String::new()));
        } else {
            heads.push(head("ロット".into(), "", Kind::Total, String::new()));
            if !total.is_empty() {
                let tip = format!("{}の合計（分割したロットも 1 行ずつ足します）", label(total));
                heads.push(head(label(total), "合計", Kind::Sum, tip));
            }
            heads.push(head("行".into(), "", Kind::Rows, "登録の行の数（分割したロットも 1 行ずつ）".into()));
        }
        let small = |list: &[&Value]| if total.is_empty() { String::new() } else { total_text(sum(list, "sum")) };
        let most = |b: &&(&str, Vec<&Value>)| {
            if by_shift {
                b.1.iter().map(|x| n(x, "works")).fold(0., f64::max)
            } else {
                sum(&b.1, "works")
            }
        };
        let max = days.iter().filter(|b| !b.0.is_empty()).map(|b| most(&b)).fold(1., f64::max);
        // 直の列の後ろの列（計。日ごとは ロット・合計・行）
        let tail = |list: &[&Value]| -> Vec<Cell> {
            let plain = |text: String| Cell { text, ..Default::default() };
            let works = plain(num(sum(list, "works")));
            if by_shift {
                return vec![Cell { small: small(list), ..works }];
            }
            let extra = (!total.is_empty()).then(|| plain(total_text(sum(list, "sum"))));
            std::iter::once(works).chain(extra).chain([plain(num(sum(list, "rows")))]).collect()
        };
        let all: Vec<&Value> = self.buckets().iter().collect();
        let worked = days.iter().filter(|b| sum(&b.1, "works") > 0.).count();
        let idle = match days.len() - worked {
            0 => String::new(),
            x => format!("作業のあった日 {} 日・0 件の日 {} 日", num(worked as f64), num(x as f64)),
        };
        let mut sums =
            vec![Cell { text: "合計".into(), small: format!("{}日", num(days.len() as f64)), tip: idle, ..Default::default() }];
        for i in &cols {
            let list: Vec<&Value> = all.iter().copied().filter(|b| b["shift"].as_i64() == Some(*i)).collect();
            let tip = format!("{} の合計 {}", self.shift_name(*i), self.tip(&list, label));
            sums.push(Cell { text: num(sum(&list, "works")), small: small(&list), tip, ..Default::default() });
        }
        sums.extend(tail(&all).into_iter().map(|x| Cell { tip: self.tip(&all, label), ..x }));
        let picked = |day: &str, i: Option<i64>| self.pick.is_some_and(|p| p.day == day && p.shift == i);
        let line = |(day, list): &(&str, Vec<&Value>)| {
            let empty = !day.is_empty() && sum(list, "works") == 0.;
            let long = day_text(day, true);
            let on = picked(day, None);
            let tip = match empty {
                true => format!("{long}: 作業がありません（0 件）"),
                false => format!("{long}: {}\n押すと、一覧をこの日に絞ります", self.tip(list, label)),
            };
            let mut cells = vec![Cell { text: day_text(day, false), go: !empty, tip, ..Default::default() }];
            let dash = || Cell { text: "–".into(), ..Default::default() };
            for i in &cols {
                cells.push(match list.iter().find(|b| b["shift"].as_i64() == Some(*i)).filter(|_| !empty) {
                    None => dash(),
                    Some(b) => Cell {
                        text: num(n(b, "works")),
                        small: small(&[b]),
                        deep: (n(b, "works") / max) as f32,
                        on: picked(day, Some(*i)),
                        go: true,
                        shift: Some(*i),
                        tip: format!("{long} {}: {}\n押すと、一覧をこの日・直に絞ります", self.shift_name(*i), self.tip(&[b], label)),
                    },
                });
            }
            let mut end = tail(list);
            if empty {
                end[0].small.clear();
                end.iter_mut().skip(1).for_each(|x| *x = dash());
            } else if !by_shift {
                end[0].deep = (sum(list, "works") / max) as f32;
            }
            cells.extend(end);
            Line { day: day.to_string(), empty, on, cells }
        };
        let nums = arr(&d["numeric"]).iter().filter_map(Value::as_str).map(|x| (x.to_string(), label(x))).collect();
        Vm {
            title: format!("{unit}ごとのロット数"),
            sum: if total.is_empty() { String::new() } else { label(total) },
            lost: false,
            desc: c.desc(),
            sub: format!("分割したロット（作業開始が同じ行）は 1 と数えます。数を押すと一覧をその{unit}に絞ります。"),
            pattern: if c.by_shift() { s(&d["pattern"], "name").into() } else { String::new() },
            cal: self.shifts().iter().any(|x| x["crosses"] == true).then(|| c.cal()),
            total: (c.get("total").into(), nums),
            ask: (c.by_shift() && self.shifts().is_empty()).then(|| d["canEditShifts"] == true),
            notes,
            zero: c.zero(),
            filled: if c.zero() { n(d, "empty") as usize } else { 0 },
            heads,
            sums,
            lines: days.iter().map(line).collect(),
            start,
            time: s(d, "timeColumn").into(),
        }
    }

    // ---- Excel ----

    /// 一覧のシートの、頭に足す列の名。
    pub fn sheet_heads(&self) -> Vec<String> {
        let mut out = vec![format!("作業日（{}）", self.c.basis().1)];
        out.extend(self.with_shift().then(|| "直".to_string()));
        out.push("分割（同じ作業開始の行）".into());
        out
    }

    /// 一覧のシートの 1 行の頭（row は中身の work.rows の 1 行、len は同じ作業の行の数）。
    pub fn sheet_cells(&self, row: &Value, len: usize) -> Vec<Value> {
        let mut out = vec![json!(day_text(row[1].as_str().unwrap_or(""), true))];
        out.extend(self.with_shift().then(|| json!(self.shift_name(row[2].as_i64().unwrap_or(OUTSIDE)))));
        out.push(if len > 1 { json!(len) } else { json!("") });
        out
    }

    /// 日・直ごとのロット数のシート（右の表と同じ数。値は数のまま）。
    pub fn sheet(&self, label: &dyn Fn(&str) -> String) -> Sheet {
        let (days, cols) = self.pivot();
        let total = self.total_column();
        let sums = !total.is_empty();
        let named = |t: &str| format!("{t}（{}の合計）", label(total));
        let mut head = vec![format!("日（{}）", self.c.basis().1)];
        head.extend(cols.iter().map(|i| self.shift_name(*i)).chain(["計（ロット）".into()]));
        if sums {
            head.extend(cols.iter().map(|i| named(&self.shift_name(*i))).chain([named("計")]));
        }
        head.extend(["行".into(), "うち分割した作業".into()]);
        // 合計の行の「計」は、窓が数えた合計（画面の合計の行と同じ数）
        let line = |first: String, list: &[&Value], all: bool| -> Vec<Value> {
            let whole = |k: &str| if all { json!(n(&self.d["total"], k)) } else { json!(sum(list, k)) };
            let part = |k: &str| -> Vec<Value> {
                let one = |i: &i64| {
                    let hit: Vec<&Value> = list.iter().copied().filter(|b| b["shift"].as_i64() == Some(*i)).collect();
                    if hit.is_empty() && !all {
                        json!("")
                    } else {
                        json!(sum(&hit, k))
                    }
                };
                cols.iter().map(one).chain([whole(k)]).collect()
            };
            let mut out = vec![json!(first)];
            out.extend(part("works"));
            if sums {
                out.extend(part("sum"));
            }
            out.extend([whole("rows"), whole("split")]);
            out
        };
        let all: Vec<&Value> = self.buckets().iter().collect();
        let rows = std::iter::once(head.into_iter().map(Value::from).collect())
            .chain(days.iter().map(|(d, list)| line(day_text(d, true), list, false)))
            .chain([line("合計".into(), &all, true)])
            .collect();
        let name = if cols.is_empty() { "日ごとのロット数" } else { "日・直ごとのロット数" };
        Sheet { name: name.into(), rows, head: true, tints: Vec::new(), digits: Vec::new() }
    }

    /// 「出力の条件」の行。
    pub fn conds(&self, label: &dyn Fn(&str) -> String) -> Vec<[String; 2]> {
        let c = self.c;
        let pattern = match s(&self.d["pattern"], "name") {
            "" => String::new(),
            t => format!("・直: {t}"),
        };
        let mut out = vec![
            ["作業でまとめる".into(), format!("{}（作業開始「{}」が同じ行を 1 ロット）", c.mode_name(), s(self.d, "column"))],
            ["日付の数え方".into(), format!("{}{pattern}", c.basis().1)],
        ];
        if !self.total_column().is_empty() {
            out.push(["合計する列".into(), label(self.total_column())]);
        }
        out.push(["0 件の日".into(), if c.zero() { "出す" } else { "出さない" }.into()]);
        out.extend(self.pick.map(|p| ["右の表で絞った日・直".into(), self.pick_text(p)]));
        out
    }
}

fn sum(list: &[&Value], k: &str) -> f64 {
    // 空の並びの sum は -0 になる
    list.iter().map(|b| n(b, k)).fold(0., |a, b| a + b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conf(v: Value) -> Conf {
        Conf::load(&json!({"x": v}), "x")
    }

    fn answer() -> Value {
        json!({
            "column": "開始", "timeColumn": "", "candidates": ["開始", "終了"], "numeric": ["重量"], "totalColumn": "重量",
            "pattern": {"name": "三交替"}, "canEditShifts": true, "empty": 1, "fillSkipped": 0,
            "shifts": [{"name": "1直", "start": "08:00", "end": "16:00", "crosses": false}, {"name": "2直", "start": "16:00", "end": "00:00", "crosses": true}],
            "total": {"works": 8, "rows": 11, "sum": 1234.56, "split": 2, "noTime": 1, "noStamp": 0},
            "buckets": [
                {"day": "2025-10-03", "shift": 0, "works": 4, "rows": 6, "sum": 1000.0, "split": 2},
                {"day": "2025-10-03", "shift": 1, "works": 2, "rows": 2, "sum": 200.06, "split": 0},
                {"day": "2025-10-02", "shift": null, "works": 0, "rows": 0, "sum": 0, "split": 0},
                {"day": "2025-10-01", "shift": -2, "works": 1, "rows": 2, "sum": 34.5, "split": 0},
                {"day": "", "shift": -1, "works": 1, "rows": 1, "sum": 0, "split": 0}]
        })
    }

    /// 覚えは範囲ごと。知らない印は残り、まとめないときは何も足さない。
    #[test]
    fn conf_is_kept_and_sent() {
        let c = conf(json!({"mode": "day", "x": 1, "total": "重量"}));
        assert_eq!(c.keep(&json!({"y": 1}), "x")["x"]["x"], 1);
        let sent =
            |c: &Conf, p: Option<&Pick>| c.sent(p, "2025-10-05").iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("&");
        assert_eq!(sent(&c, None), "work=1&runs=1&basis=work&order=desc&total=重量&fill=1&until=2025-10-05");
        let p = Pick { day: String::new(), shift: Some(-2) };
        let c = conf(json!({"mode": "dayshift", "zero": false, "order": "asc"}));
        assert_eq!(sent(&c, Some(&p)), "work=1&runs=1&basis=work&order=asc&day=-&shift=-2");
        assert!(conf(json!({})).sent(Some(&p), "").is_empty());
        assert_eq!(conf(json!({"start": "開始"})).beside(), [("basis", "work".to_string()), ("start", "開始".to_string())]);
        // 保存した見方は、形の合う項だけを当てる
        let worn = c.wear(&json!({"mode": "day", "zero": true, "total": 3}));
        assert_eq!((worn.get("mode"), worn.zero(), worn.get("total"), worn.get("order")), ("day", true, "", "asc"));
    }

    /// 日×直の表: 直の外・時刻なしの列は、あるときだけ。0 件の日は計だけ 0・ほかは –。
    #[test]
    fn table_by_day_and_shift() {
        let (d, c) = (answer(), conf(json!({"mode": "dayshift", "total": "重量"})));
        let p = Pick { day: "2025-10-03".into(), shift: Some(1) };
        let v = Work { c: &c, d: &d, pick: Some(&p) }.vm(&|c| format!("[{c}]"));
        let heads: Vec<&str> = v.heads.iter().map(|h| h.text.as_str()).collect();
        assert_eq!(heads, ["日", "1直", "2直", "直の外", "時刻なし", "計"]);
        let text = |l: &[Cell]| l.iter().map(|c| format!("{}{}", c.text, c.small)).collect::<Vec<_>>();
        assert_eq!(text(&v.sums), ["合計4日", "41,000", "2200.1", "10", "134.5", "81,234.6"]);
        assert_eq!(text(&v.lines[0].cells), ["10/3(金)", "41,000", "2200.1", "–", "–", "61,200.1"]);
        assert_eq!(text(&v.lines[1].cells), ["10/2(木)", "–", "–", "–", "–", "0"]);
        assert_eq!(v.lines[3].cells[0].text, "日付なし");
        assert!(v.lines[1].empty && !v.lines[1].cells[0].go && !v.lines[3].empty);
        assert!(v.lines[0].cells[2].on && !v.lines[0].on && v.lines[0].cells[1].deep == 1.);
        assert_eq!(
            v.lines[0].cells[1].tip,
            "2025/10/03(金) 1直: 4ロット（6行・うち分割した作業 2）・[重量]の合計 1,000\n押すと、一覧をこの日・直に絞ります"
        );
        assert_eq!((v.cal, v.ask, v.notes.len(), v.filled), (Some(false), None, 1, 1));
        assert_eq!(Work { c: &c, d: &d, pick: None }.pick_text(&p), "10/3(金) 2直");
    }

    /// 日ごとの表は、ロット・合計・行。直が決まっていなければ、日＋直ごとでも日ごとに出して、決め方を聞く。
    #[test]
    fn table_by_day() {
        let (mut d, c) = (answer(), conf(json!({"mode": "day"})));
        d["totalColumn"] = json!("");
        let v = Work { c: &c, d: &d, pick: None }.vm(&|c| c.into());
        assert_eq!(v.heads.iter().map(|h| h.text.as_str()).collect::<Vec<_>>(), ["日", "ロット", "行"]);
        assert_eq!(v.lines[0].cells.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["10/3(金)", "6", "8"]);
        assert_eq!((v.title.as_str(), v.pattern.as_str(), v.lines[0].cells[1].deep), ("日ごとのロット数", "", 1.));
        d["shifts"] = json!([]);
        let c = conf(json!({"mode": "dayshift"}));
        let v = Work { c: &c, d: &d, pick: None }.vm(&|c| c.into());
        assert_eq!((v.ask, v.cal, v.heads.len(), v.title.as_str()), (Some(true), None, 3, "日ごとのロット数"));
        d["column"] = json!("");
        let v = Work { c: &c, d: &d, pick: None }.vm(&|c| c.into());
        assert!(v.lost && v.start.1 == ["開始", "終了"]);
    }

    /// Excel: 一覧の頭に作業日・直・分割、別のシートに右の表と同じ数。
    #[test]
    fn excel_has_the_same_numbers() {
        let (d, c) = (answer(), conf(json!({"mode": "dayshift"})));
        let p = Pick { day: "2025-10-03".into(), shift: None };
        let w = Work { c: &c, d: &d, pick: Some(&p) };
        assert_eq!(w.sheet_heads(), ["作業日（現場歴）", "直", "分割（同じ作業開始の行）"]);
        assert_eq!(w.sheet_cells(&json!(["k", "2025-10-03", 1, "t"]), 3), [json!("2025/10/03(金)"), json!("2直"), json!(3)]);
        assert_eq!(w.sheet_cells(&json!(["k", "", -1, ""]), 1), [json!("日付なし"), json!("直の外"), json!("")]);
        let s = w.sheet(&|c| c.into());
        assert_eq!(s.rows[0].len(), 13);
        assert_eq!(s.rows[2][1..6], [json!(""), json!(""), json!(""), json!(""), json!(0.0)]);
        assert_eq!(s.rows.last().unwrap()[5], json!(8.0));
        let conds = w.conds(&|c| c.into());
        assert_eq!(
            conds.iter().map(|c| c[0].as_str()).collect::<Vec<_>>(),
            ["作業でまとめる", "日付の数え方", "合計する列", "0 件の日", "右の表で絞った日・直"]
        );
        assert_eq!(conds[1][1], "現場歴・直: 三交替");
    }
}
