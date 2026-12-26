//! パネルを絞る面（今の画面の dashboard-filter.js の DashFilter）: この PC だけの絞り込み（覚えの quick）を、設備・期間・値と条件で決める。
//!
//! 3 つのまとまり（設備・期間・値と条件）を畳める段にし、開くのは 1 つだけ。畳んだ段の見出しには、いま選んでいる物の要約を出す。
//! 設備と値は同じ「値で絞る」の部品（model::vfilter）。値の候補は、そのパネルの組み（データ・組んだ条件・期間）に当たる行の値と件数
//! （/api/dashboard/query で数える）。ここは問い合わせの組み・答えの読み方・描く物を決める純粋な関数。

use super::vfilter::{by_column, col_text, picked_text, Val, Vf, VfView};
use serde::Serialize;
use serde_json::{json, Value};

/// 期間の種類（PERIOD_KINDS。組む所・パネルを絞る面・パネルの添え書きで同じ言葉。サーバーの pivot.PERIODS と同じ鍵）。
pub const PERIOD_KINDS: [(&str, &str); 10] = [
    ("today", "今日"),
    ("yesterday", "前日"),
    ("days", "直近 n 日（今日を含む）"),
    ("days_before", "直近 n 日（今日を含まない）"),
    ("this_month", "今月"),
    ("last_month", "先月"),
    ("months", "直近 n か月（今月を含む）"),
    ("this_year", "今年"),
    ("last_year", "昨年"),
    ("years", "直近 n 年（今年を含む）"),
];

/// 数 n を持つ種類 → (単位, 上限, 既定)（PERIOD_N。上限はサーバーと同じ）。
pub fn period_unit(kind: &str) -> Option<(&'static str, i64, i64)> {
    match kind {
        "days" | "days_before" => Some(("日", 3660, 7)),
        "months" => Some(("か月", 120, 3)),
        "years" => Some(("年", 10, 3)),
        _ => None,
    }
}

fn num_of(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(t) if t.trim().is_empty() => Some(0.),
        Value::String(t) => t.trim().parse().ok(),
        Value::Null => Some(0.),
        Value::Bool(b) => Some(*b as i64 as f64),
        _ => None,
    }
}

/// 期間 → 数 n（種類の上限に収める。periodN）。
pub fn period_n(pr: &Value) -> i64 {
    let Some((_, max, def)) = period_unit(pr["kind"].as_str().unwrap_or("")) else { return 0 };
    let n = num_of(&pr["n"]).map(f64::trunc).filter(|x| x.is_finite() && *x != 0.).map(|x| x as i64).unwrap_or(def);
    n.clamp(1, max)
}

/// 種類を選び直したときの数（単位が同じなら今の数・違えば既定。periodNFor）。
pub fn period_n_for(old: &Value, kind: &str) -> Value {
    let Some((u, _, def)) = period_unit(kind) else {
        return if old["n"].is_null() || old["n"] == json!(0) || old["n"] == json!("") { json!(7) } else { old["n"].clone() };
    };
    match period_unit(old["kind"].as_str().unwrap_or("")) {
        Some((ou, _, _)) if ou == u => json!(period_n(&json!({"kind": kind, "n": old["n"]}))),
        _ => json!(def),
    }
}

/// 期間の短い言葉（直近 7 日・直近 7 日（今日を除く）・今年 など。periodWord）。
pub fn period_word(pr: &Value) -> String {
    let k = pr["kind"].as_str().unwrap_or("");
    if k.is_empty() {
        return String::new();
    }
    let n = period_n(pr);
    match k {
        "days" => format!("直近 {n} 日"),
        "days_before" => format!("直近 {n} 日（今日を除く）"),
        "months" => format!("直近 {n} か月"),
        "years" => format!("直近 {n} 年"),
        _ => PERIOD_KINDS.iter().find(|x| x.0 == k).map(|x| x.1.to_string()).unwrap_or_default(),
    }
}

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}

pub fn is_empty(q: &Value) -> bool {
    super::slice::quick_empty(q)
}

/// 数える元（合わせた表は 1 つ目のまとまり。baseOf）。
pub fn base_of(p: &Value) -> Value {
    if s(&p["visual"]) == "board" {
        let mut b = arr(&p["groups"]).first().cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
        b["equips"] = p["equips"].clone();
        b
    } else {
        p.clone()
    }
}

/// 設備で絞れるパネルか（合わせた表は行が設備・ほかはデータが設備を見分けられる）。
pub fn has_equip(p: &Value, sources: &[Value]) -> bool {
    if s(&p["visual"]) == "board" {
        return p["rows"]["column"] == "@equip";
    }
    let src = s(&base_of(p)["source"]).to_string();
    sources.iter().find(|x| s(&x["key"]) == src).is_some_and(|x| super::slice::truthy(&x["equip"]))
}

/// 開いたときの絞り込み（無ければ空の形）。
pub fn start(q: &Value) -> Value {
    let mut x = if q.is_object() { q.clone() } else { json!({}) };
    for k in ["filters", "equips"] {
        if !x[k].is_array() {
            x[k] = json!([]);
        }
    }
    if x.get("period").is_none() {
        x["period"] = Value::Null;
    }
    x
}

/// 絞り込みの短い字（見出しの下の札。key で 1 つずつ外す。chips）。
pub fn chips(q: &Value) -> Vec<(String, String)> {
    if is_empty(q) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let eq: Vec<&str> = arr(&q["equips"]).iter().map(s).collect();
    if !eq.is_empty() {
        let more = if eq.len() > 3 { format!(" ほか {}", eq.len() - 3) } else { String::new() };
        out.push(("equips".into(), format!("設備 {}{more}", eq[..eq.len().min(3)].join("・"))));
    }
    if !s(&q["period"]["kind"]).is_empty() {
        out.push(("period".into(), format!("期間 {}", period_word(&q["period"]))));
    }
    for (col, fs) in by_column(&q["filters"]) {
        out.push((format!("c:{col}"), col_text(&col, &fs)));
    }
    out
}

/// 札の × で 1 つ外す（drop）。
pub fn drop(q: &Value, key: &str) -> Value {
    let mut x = start(q);
    if key == "equips" {
        x["equips"] = json!([]);
    } else if key == "period" {
        x["period"] = Value::Null;
    } else if let Some(c) = key.strip_prefix("c:") {
        let keep: Vec<Value> = arr(&x["filters"]).iter().filter(|f| s(&f["column"]) != c).cloned().collect();
        x["filters"] = Value::Array(keep);
    }
    x
}

/* ---- 問い合わせ ---- */

/// カラムを読む（POST /api/dashboard/fields の中身）。
pub fn fields_ask(p: &Value) -> Value {
    let b = base_of(p);
    json!({"source": b["source"], "equip": if b["equip"].is_null() { json!("") } else { b["equip"].clone() }, "calc": if b["calc"].is_null() { Value::Null } else { b["calc"].clone() }})
}

fn or_empty(v: &Value) -> Value {
    if v.is_null() || v == &json!(false) || v == &json!("") {
        json!("")
    } else {
        v.clone()
    }
}

/// 列の値と件数を数えるパネル（valuesOf: その組み〈データ・組んだ条件・期間〉と、ほかの列の絞り込み〈except の列は除く〉に当たる行）。
pub fn values_ask(p: &Value, column: &str, date: bool, except: &str, q: &Value) -> Value {
    let b = base_of(p);
    let own: Vec<Value> = arr(&q["filters"]).iter().filter(|f| except.is_empty() || s(&f["column"]) != except).cloned().collect();
    let qe = arr(&q["equips"]);
    let equips = if !qe.is_empty() {
        json!(qe)
    } else if b["equips"].is_array() {
        b["equips"].clone()
    } else {
        json!([])
    };
    let mut filters: Vec<Value> = arr(&b["filters"]).to_vec();
    filters.extend(own);
    json!({"panel": {"visual": "none", "source": b["source"], "equip": or_empty(&b["equip"]), "equips": equips, "calc": b["calc"], "search": or_empty(&b["search"]),
        "filters": filters, "period": if b["period"].is_object() { b["period"].clone() } else { Value::Null },
        "basis": if s(&b["basis"]).is_empty() { json!("work") } else { b["basis"].clone() },
        "body": {"rows": [{"column": column, "part": if date { "date" } else { "" }}], "cols": [], "measures": [{"agg": "count"}], "grand": false}}})
}

fn key_text(k: &Value) -> String {
    match k {
        Value::String(t) => t.clone(),
        Value::Null => "null".into(),
        x => x.to_string(),
    }
}

fn lab_of(lab: &Value, k: &str) -> String {
    match lab.get(k) {
        Some(Value::String(t)) => t.clone(),
        Some(Value::Null) | None => k.to_string(),
        Some(x) => x.to_string(),
    }
}

/// 数えた答え → 値の候補（決まった順＝日付・名前の順。件数の無い値は 0）。
pub fn values_of(d: &Value, date: bool) -> Vec<Val> {
    let lab = &arr(&d["labels"]).first().cloned().unwrap_or(Value::Null);
    let cnt = |k: &str| {
        arr(&d["cells"])
            .iter()
            .find(|x| arr(&x["r"]).len() == 1 && key_text(&x["r"][0]) == k)
            .and_then(|x| x["v"][0].as_f64())
            .map(|n| n as i64)
            .unwrap_or(0)
    };
    arr(&d["orders"])
        .first()
        .map(|o| arr(o).to_vec())
        .unwrap_or_default()
        .iter()
        .map(|k| {
            let k = key_text(k);
            let value = if k.is_empty() {
                String::new()
            } else if date {
                k.clone()
            } else if let Some(r) = k.strip_prefix('$') {
                r.to_string()
            } else {
                lab_of(lab, &k)
            };
            Val { value, label: lab_of(lab, &k), count: Some(cnt(&k)) }
        })
        .collect()
}

fn equip_ask(b: &Value, filters: Value, period: Value) -> Value {
    json!({"panel": {"visual": "none", "source": b["source"], "equip": or_empty(&b["equip"]), "calc": b["calc"], "filters": filters, "period": period,
        "basis": if s(&b["basis"]).is_empty() { json!("work") } else { b["basis"].clone() },
        "body": {"rows": [{"column": "@equip"}], "cols": [], "measures": [{"agg": "count"}], "grand": false}}})
}

/// 設備の候補を数える問い合わせ（equipsOf: 並びは期間・条件で絞らない、その元のすべての設備〈絞っているときだけ別に数える〉・
/// 件数はその組みの期間・条件の数）→ (すべての設備, 件数)。
pub fn equip_asks(p: &Value) -> (Option<Value>, Value) {
    let b = base_of(p);
    let fs = if b["filters"].is_array() { b["filters"].clone() } else { json!([]) };
    let per = if b["period"].is_object() { b["period"].clone() } else { Value::Null };
    let narrowed = !arr(&fs).is_empty() || super::slice::truthy(&per);
    (narrowed.then(|| equip_ask(&b, json!([]), Value::Null)), equip_ask(&b, fs, per))
}

pub fn equips_of(all: Option<&Value>, d: &Value) -> Vec<Val> {
    let names = |x: &Value| -> Vec<String> {
        let lab = arr(&x["labels"]).first().cloned().unwrap_or(Value::Null);
        arr(&x["orders"])
            .first()
            .map(|o| arr(o).to_vec())
            .unwrap_or_default()
            .iter()
            .map(key_text)
            .filter(|k| !k.is_empty())
            .map(|k| lab_of(&lab, &k))
            .collect()
    };
    let lab = arr(&d["labels"]).first().cloned().unwrap_or(Value::Null);
    let cnt = |name: &str| {
        arr(&d["cells"])
            .iter()
            .filter(|x| arr(&x["r"]).len() == 1)
            .find(|x| lab_of(&lab, &key_text(&x["r"][0])) == name)
            .and_then(|x| x["v"][0].as_f64())
            .map(|n| n as i64)
            .unwrap_or(0)
    };
    names(all.unwrap_or(d)).into_iter().map(|n| Val { value: n.clone(), label: n.clone(), count: Some(cnt(&n)) }).collect()
}

/* ---- 面の状態と描く物 ---- */

/// 面の状態（開いているパネル・絞り込み・開いている段・値で絞る列・読んだカラムと設備・知らせ）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DfIn {
    pub panel: String,
    pub q: Value,
    /// 開いている段（eq・per・val・"" は畳む）
    pub sec: String,
    /// 値で絞る列
    pub col: String,
    pub fields: Option<Value>,
    pub has_equip: bool,
    pub err: String,
    /// 値で絞る部品（設備の段・値の段の列）と、設備の候補（読んでいる間は None）
    pub vf_eq: Option<Vf>,
    pub vf: Option<Vf>,
    pub equips: Option<Vec<Val>>,
    /// 開いている選ぶ欄（df-pkind・df-pcol・df-col・vf-op=<i>）
    pub sel: Option<String>,
}

/// 段の見出し（名前・要約・効いているか・開いているか）。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Sec {
    pub name: String,
    pub sum: String,
    pub on: bool,
    pub open: bool,
}

/// 選ぶ欄（鍵・見せる字）。
pub type Opts = Vec<(String, String)>;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PerBody {
    pub kinds: Opts,
    pub kind: String,
    /// 数の欄（n を持つ種類だけ: 値・単位）
    pub n: Option<(String, String)>,
    /// 期間で絞る日付（種類を選んでいるときだけ）
    pub cols: Option<Opts>,
    pub col: String,
}

/// 値・条件の段で絞っている列の札。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FChip {
    pub col: String,
    pub rest: String,
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DfPop {
    pub status: String,
    pub on: bool,
    pub chips: Vec<FChip>,
    pub err: String,
    pub eq: Option<Sec>,
    pub per: Option<(Sec, PerBody)>,
    pub val: Sec,
    /// 値で絞る列の選び（カラムを読んでいる間は None）
    pub cols: Option<Opts>,
    pub col: String,
    pub vf_eq: Option<VfView>,
    pub vf: Option<VfView>,
    pub sel: Option<String>,
    pub clear: bool,
    /// 「パネルの条件にする」を出す（編集のとき。押せるのは絞り込みがあるとき）
    pub to_conds: bool,
}

/// 期間で絞る日付の列（作業実績は作業日も）。
fn period_cols(d: &DfIn, p: &Value) -> Opts {
    let work = s(&base_of(p)["source"]) == "work";
    let mut out: Opts = if work { vec![("@workday".into(), "作業日".into())] } else { Vec::new() };
    if let Some(f) = &d.fields {
        for x in arr(&f["fields"]).iter().filter(|x| super::slice::truthy(&x["date"]) && !super::slice::truthy(&x["error"])) {
            out.push((s(&x["column"]).into(), s(&x["column"]).into()));
        }
    }
    out
}

/// 期間の種類を選び直した期間（列はいまの列か、作業日か、最初の日付の列）。
pub fn set_kind(d: &DfIn, p: &Value, kind: &str) -> Value {
    if kind.is_empty() {
        return Value::Null;
    }
    let work = s(&base_of(p)["source"]) == "work";
    let first = d
        .fields
        .as_ref()
        .and_then(|f| arr(&f["fields"]).iter().find(|x| super::slice::truthy(&x["date"])).map(|x| s(&x["column"]).to_string()));
    let old = &d.q["period"];
    let col = if !s(&old["column"]).is_empty() {
        s(&old["column"]).to_string()
    } else if work {
        "@workday".into()
    } else {
        first.unwrap_or_default()
    };
    json!({"column": col, "kind": kind, "n": period_n_for(old, kind)})
}

pub fn pop(d: &DfIn, p: &Value, edit: bool) -> DfPop {
    let q = &d.q;
    let pr = &q["period"];
    let kind = s(&pr["kind"]).to_string();
    let groups = by_column(&q["filters"]);
    let eqs: Vec<String> = arr(&q["equips"]).iter().map(|x| s(x).to_string()).collect();
    let pcols = period_cols(d, p);
    let per_ok = s(&p["visual"]) != "board" && !pcols.is_empty();
    let sec = |name: &str, sum: String, on: bool, k: &str| Sec { name: name.into(), sum, on, open: d.sec == k };
    let eq =
        d.has_equip.then(|| sec("設備", if eqs.is_empty() { "すべての設備".into() } else { picked_text(&eqs, 3) }, !eqs.is_empty(), "eq"));
    let per = per_ok.then(|| {
        let mut kinds: Opts = vec![(String::new(), "組んだ期間のまま".into())];
        kinds.extend(PERIOD_KINDS.iter().map(|(k, n)| (k.to_string(), n.to_string())));
        let body = PerBody {
            kinds,
            kind: kind.clone(),
            n: period_unit(&kind).map(|(u, _, _)| (period_n(pr).to_string(), u.to_string())),
            cols: (!kind.is_empty()).then(|| pcols.clone()),
            col: s(&pr["column"]).into(),
        };
        (sec("期間", if kind.is_empty() { "組んだ期間のまま".into() } else { period_word(pr) }, !kind.is_empty(), "per"), body)
    });
    let val = sec(
        "値・条件",
        if groups.is_empty() {
            "絞っていません".into()
        } else {
            groups.iter().map(|(c, fs)| col_text(c, fs)).collect::<Vec<_>>().join("／")
        },
        !groups.is_empty(),
        "val",
    );
    let cols = d.fields.as_ref().map(|f| {
        let mut o: Opts = vec![(String::new(), "列を選ぶ…".into())];
        for x in arr(&f["fields"]).iter().filter(|x| !super::slice::truthy(&x["error"])) {
            let c = s(&x["column"]);
            let calc = if super::slice::truthy(&x["calc"]) { "（式）" } else { "" };
            let used = if arr(&q["filters"]).iter().any(|f| s(&f["column"]) == c) { "  ●" } else { "" };
            o.push((c.into(), format!("{c}{calc}{used}")));
        }
        o
    });
    let n_on = usize::from(!eqs.is_empty()) + usize::from(per_ok && !kind.is_empty()) + usize::from(!groups.is_empty());
    DfPop {
        status: if n_on > 0 { format!("{n_on} 項目が効いています") } else { "絞っていません".into() },
        on: n_on > 0,
        chips: groups
            .iter()
            .map(|(c, fs)| FChip { col: c.clone(), rest: col_text(c, fs)[c.len() + 1..].to_string(), on: *c == d.col })
            .collect(),
        err: d.err.clone(),
        eq,
        per,
        val,
        cols,
        col: d.col.clone(),
        vf_eq: if d.sec == "eq" { d.vf_eq.as_ref().map(Vf::view) } else { None },
        vf: if d.col.is_empty() { None } else { d.vf.as_ref().map(Vf::view) },
        sel: d.sel.clone(),
        clear: !is_empty(q),
        to_conds: edit,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods() {
        assert_eq!(period_word(&json!({"kind": "days", "n": "30"})), "直近 30 日");
        assert_eq!(period_word(&json!({"kind": "days", "n": 99999})), "直近 3660 日");
        assert_eq!(period_word(&json!({"kind": "months"})), "直近 3 か月");
        assert_eq!(period_word(&json!({"kind": "this_year"})), "今年");
        assert_eq!(period_n_for(&json!({"kind": "days", "n": 30}), "days_before"), json!(30));
        assert_eq!(period_n_for(&json!({"kind": "days", "n": 30}), "months"), json!(3));
        assert_eq!(period_n_for(&json!({"kind": "days", "n": 30}), "today"), json!(30));
        assert_eq!(period_n_for(&Value::Null, "today"), json!(7));
    }

    #[test]
    fn chips_and_drop() {
        let q = json!({"equips": ["A", "B", "C", "D"], "period": {"kind": "days", "n": 7, "column": "@workday"},
            "filters": [{"column": "合金", "op": "in", "value": "[\"x\"]"}, {"column": "合金", "op": "contains", "value": "a"}]});
        let c = chips(&q);
        assert_eq!(c.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["設備 A・B・C ほか 1", "期間 直近 7 日", "合金 x・「a」を含む"]);
        assert!(chips(&drop(&drop(&drop(&q, "equips"), "period"), "c:合金")).is_empty());
        assert!(chips(&json!(null)).is_empty());
    }

    #[test]
    fn answers_to_values() {
        let d = json!({"labels": [{"$a": "a", "k1": "合金A"}], "orders": [["", "$a", "k1"]], "cells": [{"r": ["$a"], "v": [3]}, {"r": ["k1"], "v": [2]}, {"r": [], "v": [5]}]});
        assert_eq!(
            values_of(&d, false),
            [
                Val { value: "".into(), label: "".into(), count: Some(0) },
                Val { value: "a".into(), label: "a".into(), count: Some(3) },
                Val { value: "合金A".into(), label: "合金A".into(), count: Some(2) },
            ]
        );
        let all = json!({"labels": [{"e1": "CR1", "e2": "CR2"}], "orders": [["e1", "e2", ""]]});
        let cnt = json!({"labels": [{"e2": "CR2"}], "orders": [["e2"]], "cells": [{"r": ["e2"], "v": [4]}]});
        assert_eq!(
            equips_of(Some(&all), &cnt).iter().map(|x| (x.value.as_str(), x.count)).collect::<Vec<_>>(),
            [("CR1", Some(0)), ("CR2", Some(4))]
        );
        let p = json!({"visual": "bar", "source": "work", "filters": [{"column": "a"}], "period": {"kind": "days"}});
        let (a, b) = equip_asks(&p);
        assert!(a.unwrap()["panel"]["filters"] == json!([]) && b["panel"]["filters"] == json!([{"column": "a"}]));
        let v = values_ask(&p, "合金", false, "合金", &json!({"equips": ["CR1"], "filters": [{"column": "合金"}, {"column": "b"}]}));
        assert_eq!(v["panel"]["filters"], json!([{"column": "a"}, {"column": "b"}]));
        assert_eq!(v["panel"]["equips"], json!(["CR1"]));
    }

    #[test]
    fn pop_sections() {
        let p = json!({"visual": "bar", "source": "work"});
        let mut d = DfIn { q: start(&Value::Null), has_equip: true, ..Default::default() };
        let v = pop(&d, &p, false);
        assert_eq!((v.status.as_str(), v.on, v.clear), ("絞っていません", false, false));
        assert_eq!(v.eq.as_ref().unwrap().sum, "すべての設備");
        assert_eq!(v.per.as_ref().unwrap().0.sum, "組んだ期間のまま", "作業実績は作業日で期間を選べる");
        assert!(v.cols.is_none(), "カラムを読んでいる間");
        d.fields =
            Some(json!({"fields": [{"column": "日付", "date": true}, {"column": "式", "calc": true}, {"column": "壊れ", "error": "x"}]}));
        d.q["period"] = set_kind(&d, &p, "days");
        d.q["filters"] = json!([{"column": "式", "op": "empty", "value": ""}]);
        let v = pop(&d, &p, false);
        assert_eq!(v.status, "2 項目が効いています");
        let (s, b) = v.per.unwrap();
        assert_eq!((s.sum.as_str(), b.n.clone(), b.col.as_str()), ("直近 7 日", Some(("7".into(), "日".into())), "@workday"));
        assert_eq!(b.cols.unwrap(), [("@workday".to_string(), "作業日".to_string()), ("日付".into(), "日付".into())]);
        assert_eq!(v.cols.unwrap().iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["列を選ぶ…", "日付", "式（式）  ●"]);
        assert_eq!(v.chips, [FChip { col: "式".into(), rest: "が空欄".into(), on: false }]);
        assert!(pop(&d, &json!({"visual": "board"}), true).to_conds);
        assert!(pop(&d, &json!({"visual": "board"}), false).per.is_none(), "合わせた表は期間の段を出さない");
    }
}
