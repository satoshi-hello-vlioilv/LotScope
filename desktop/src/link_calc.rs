//! 合わせたデータどうしの計算（版 3.183.0）: 別のデータと合わせる（link）で軸をそろえた 2〜4 つのデータの数（①〜④）を、
//! 利用者の式（四則・かっこ。読み手は num_expr）に当てる。例: 不良率 ＝ ① 品質の不良本数 ÷ ② 作業実績の作業本数。
//! 決まり（事例の表は program/tests/fixtures/link_calc_cases.json）:
//! - 軸の値ごとに計算する。計は計どうしで計算する（月ごとの率の平均ではない）
//! - 数えたデータ（件数・ロット数・合計・種類の数）に行の無い軸の値は 0（不良の無かった月の不良率は 0 %）。平均などは答え無し
//! - 日付の軸では、そのデータのいちばん古い値〜新しい値の外は分からない（データの始まる前の月を 0 と言わない）。日付の単位（日・年月・年）が
//!   違う値も分からない（年月で数えたデータに、日の値の 0 は言えない）
//! - 日付の軸でデータの期間がずれていれば、計は式のデータがどれも分かる軸の値だけを足して計算し、そう知らせる
//! - 0 で割る所・分からない所は答え無し（–）

use crate::layout_clean::{side_expr, SIDE_MARKS};
use crate::lotlist::json_str;
use crate::num_expr::{self, Expr};
use crate::{aggregate::py_round, lotlist::json_truthy};
use serde_json::{json, Map, Value};

/// 合わせるデータ 1 つの性質
#[derive(Debug, Clone, Copy)]
pub struct Side {
    /// 行が無ければ 0 と読める（件数・ロット数・合計・種類の数。平均・最大などは読めない）
    pub zero: bool,
    /// 軸の値どうしを足した数が計になる（件数・ロット数・合計。種類の数は月ごとに重なるので足せない）
    pub adds: bool,
    /// 積み上げ（累計）
    pub cum: bool,
}

impl Side {
    /// 確かめたデータの組み（link.sides の 1 つ）から。値に計算（expr）があるときは、0 が 0 のまま・倍が倍になる計算（÷1000 など）だけを
    /// 足せる値と見る（+5 のような計算や、割合の見せ方〈show〉・割る数〈per〉の付いた値は、行の無い所を 0 と読まない）
    pub fn of(x: &Value) -> Side {
        let m = &x["measure"];
        let (agg, expr) = (m["agg"].as_str().unwrap_or(""), m["expr"].as_str().unwrap_or(""));
        let plain = !json_truthy(&m["show"]) && !json_truthy(&m["per"]);
        let keeps = expr.is_empty()
            || num_expr::compile(expr).ok().flatten().is_some_and(|e| {
                let f = |v: f64| e.apply(v);
                match (f(0.0), f(1.0), f(3.0)) {
                    (Some(a), Some(b), Some(c)) => a == 0.0 && (c - 3.0 * b).abs() <= 1e-9 * c.abs().max(1e-12),
                    _ => false,
                }
            });
        let adds = plain && keeps && ["lots", "count", "sum", "n"].contains(&agg);
        Side { zero: adds || (plain && keeps && agg == "distinct"), adds, cum: x["build"] == "cum" }
    }
}

/// 軸の値 1 つの、データごとの数。None … そのデータに行が無い・Some(None) … 行はあるが数が無い
pub type Row = (String, Vec<Option<Option<f64>>>);

pub struct Calcs {
    list: Vec<(Value, Expr, Vec<usize>)>,
}

pub struct Answer {
    /// 軸の値の順・計算の順の答え
    pub rows: Vec<Vec<Value>>,
    pub total: Vec<Value>,
    /// 計に使った数（組む所が「199 ÷ 2,964」と見せる）: 計算ごとの {terms: {①: 数, …}, span: 期間がそろわず絞った範囲（無ければ空）,
    /// miss: [[番号, 無い軸の値のいちばん古い物, その数], …], none: そろう軸の値が 1 つも無い}
    pub used: Vec<Value>,
    pub notes: Vec<String>,
}

/// 計に使った数（番号 → 数）
fn terms(used: &[usize], at: &dyn Fn(usize) -> Option<f64>) -> Value {
    used.iter().map(|i| (SIDE_MARKS[*i].to_string(), at(*i).map_or(Value::Null, |x| json!(py_round(x, 10))))).collect::<Map<_, _>>().into()
}

impl Calcs {
    /// 確かめた組み（layout_clean の link.calcs）から。読めない式は無い物とする（確かめが断っている）
    pub fn new(calcs: &[Value], sides: usize) -> Calcs {
        let names: Vec<String> = SIDE_MARKS[..sides].iter().map(|x| x.to_string()).collect();
        let list = calcs
            .iter()
            .filter_map(|c| {
                let text = side_expr(&json_str(&c["expr"]));
                let e = num_expr::compile_with(&text, Some(&names), false).ok()??;
                // 式で先に書いた順（明細はいちばん先のデータの行を開く）
                let mut used: Vec<(usize, usize)> = (0..sides).filter_map(|i| text.find(SIDE_MARKS[i]).map(|at| (at, i))).collect();
                used.sort();
                Some((c.clone(), e, used.into_iter().map(|x| x.1).collect()))
            })
            .collect();
        Calcs { list }
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// 答えの値の並び（measures）に足す項目。単位（% か利用者の字）・小数の桁（既定 2）・明細を開くデータの番号
    pub fn measures(&self) -> Vec<Value> {
        self.list
            .iter()
            .enumerate()
            .map(|(i, (c, _, used))| {
                let mut m = json!({"agg": "calc", "name": c["name"], "role": "calc", "calc": i, "expr": c["expr"], "side": used.first(),
                                   "dec": c.get("dec").cloned().unwrap_or(json!(2))});
                if c.get("unit").is_some_and(json_truthy) {
                    m["utext"] = c["unit"].clone();
                } else {
                    m["utext"] = json!(if c["pct"] == true { "%" } else { "" });
                }
                m
            })
            .collect()
    }

    fn one(c: &Value, e: &Expr, at: &dyn Fn(usize) -> Option<f64>) -> Value {
        let x = e.apply_env(0.0, &|name| SIDE_MARKS.iter().position(|m| *m == name).and_then(at));
        x.map(|x| if c["pct"] == true { x * 100.0 } else { x }).filter(|x| x.is_finite()).map_or(Value::Null, |x| json!(py_round(x, 10)))
    }

    /// sides … データの性質・dated … 軸が日付（鍵が YYYY・YYYY-MM・YYYY-MM-DD。字の順＝時の順）・grand … データごとの計
    pub fn run(&self, sides: &[Side], rows: &[Row], dated: bool, grand: &[Option<f64>]) -> Answer {
        let span: Vec<Option<(&str, &str)>> = (0..sides.len())
            .map(|i| {
                let mut ks = rows.iter().filter(|r| r.1[i].is_some()).map(|r| r.0.as_str());
                let a = ks.next()?;
                Some(ks.fold((a, a), |(lo, hi), k| (lo.min(k), hi.max(k))))
            })
            .collect();
        let known = |r: &Row, i: usize| -> Option<f64> {
            match r.1[i] {
                Some(v) => v,
                None => (sides[i].zero
                    && span[i].is_some_and(|(lo, hi)| !dated || (lo.len() == r.0.len() && lo <= r.0.as_str() && r.0.as_str() <= hi)))
                .then_some(0.0),
            }
        };
        let (mut notes, mut shown) = (vec![], vec![]);
        let total = self
            .list
            .iter()
            .map(|(c, e, used)| {
                let (both, part): (Vec<&Row>, Vec<&Row>) = rows.iter().partition(|r| used.iter().all(|i| known(r, *i).is_some()));
                if !dated || part.is_empty() || used.iter().any(|i| sides[*i].cum) {
                    shown.push(json!({"terms": terms(used, &|i| grand[i]), "span": "", "miss": []}));
                    return Self::one(c, e, &|i| grand[i]);
                }
                let miss: Vec<Value> = used
                    .iter()
                    .filter_map(|i| {
                        let ks: Vec<&str> = part.iter().filter(|r| known(r, *i).is_none()).map(|r| r.0.as_str()).collect();
                        Some(json!([SIDE_MARKS[*i].to_string(), ks.first()?.replace('-', "/"), ks.len()]))
                    })
                    .collect();
                if both.is_empty() {
                    notes.push(format!(
                        "「{}」は、{} がそろう日付が 1 つも無いので計算できません（日付の単位と期間を確かめてください）",
                        json_str(&c["name"]),
                        used.iter().map(|i| SIDE_MARKS[*i]).collect::<String>(),
                    ));
                    shown.push(json!({"terms": terms(used, &|i| grand[i]), "span": "", "miss": miss, "none": true}));
                    return Value::Null;
                }
                let span = format!("{}〜{}", both[0].0.replace('-', "/"), both[both.len() - 1].0.replace('-', "/"));
                notes.push(format!(
                    "「{}」の計は、{} がそろう {span} の数で計算しました",
                    json_str(&c["name"]),
                    used.iter().map(|i| SIDE_MARKS[*i]).collect::<String>(),
                ));
                let at = |i: usize| sides[i].adds.then(|| both.iter().filter_map(|r| known(r, i)).sum());
                shown.push(json!({"terms": terms(used, &at), "span": span, "miss": miss}));
                Self::one(c, e, &at)
            })
            .collect();
        let rows = rows.iter().map(|r| self.list.iter().map(|(c, e, _)| Self::one(c, e, &|i| known(r, i))).collect()).collect();
        Answer { rows, total, used: shown, notes }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sides_read_missing_rows_as_zero_only_when_they_count() {
        let of = |m: Value| {
            let s = Side::of(&json!({"measure": m, "build": "as"}));
            (s.zero, s.adds)
        };
        assert_eq!(of(json!({"agg": "lots"})), (true, true));
        assert_eq!(of(json!({"agg": "sum", "column": "重量", "expr": "÷1000"})), (true, true));
        assert_eq!(of(json!({"agg": "sum", "column": "重量", "expr": "+5"})), (false, false));
        assert_eq!(of(json!({"agg": "sum", "column": "重量", "expr": "x^2"})), (false, false));
        assert_eq!(of(json!({"agg": "count", "show": "row"})), (false, false));
        assert_eq!(of(json!({"agg": "sum", "column": "重量", "per": "稼働直"})), (false, false));
        assert_eq!(of(json!({"agg": "distinct", "column": "品種"})), (true, false));
        assert_eq!(of(json!({"agg": "avg", "column": "重量"})), (false, false));
        assert!(Side::of(&json!({"measure": {"agg": "lots"}, "build": "cum"})).cum);
    }

    /// 画面（dashboard-linkcalc.js）と同じ表: 画面が覚える形の式を窓も読め、画面が断る式は窓も断る
    #[test]
    fn side_exprs_read_like_the_page() {
        let table: Value = serde_json::from_str(include_str!("../../program/tests/fixtures/link_expr_cases.json")).unwrap();
        for c in table["cases"].as_array().unwrap() {
            let names: Vec<String> = SIDE_MARKS[..c["n"].as_u64().unwrap() as usize].iter().map(|x| x.to_string()).collect();
            let reads = |s: &str| matches!(num_expr::compile_with(&side_expr(s), Some(&names), false), Ok(Some(_)));
            assert_eq!(reads(c["expr"].as_str().unwrap_or(c["text"].as_str().unwrap())), c["expr"].is_string(), "{}", c["text"]);
        }
    }

    #[test]
    fn link_calcs_like_the_table() {
        let table: Value = serde_json::from_str(include_str!("../../program/tests/fixtures/link_calc_cases.json")).unwrap();
        let mut bad = vec![];
        for case in table["cases"].as_array().unwrap() {
            let f = |v: &Value| if v == "無" { None } else { Some(v.as_f64()) };
            let sides: Vec<Side> = case["sides"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| Side { zero: x["zero"] == true, adds: x["adds"] == true, cum: x["cum"] == true })
                .collect();
            let rows: Vec<Row> = case["rows"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| (json_str(&r[0]), r.as_array().unwrap()[1..=sides.len()].iter().map(f).collect()))
                .collect();
            let grand: Vec<Option<f64>> = case["grand"].as_array().unwrap().iter().map(Value::as_f64).collect();
            let calcs = Calcs::new(std::slice::from_ref(&case["calc"]), sides.len());
            let a = calcs.run(&sides, &rows, case["dated"] == true, &grand);
            let near = |a: &Value, b: &Value| match (a.as_f64(), b.as_f64()) {
                (Some(a), Some(b)) => (a - b).abs() < 1e-6,
                _ => a.is_null() && b.is_null(),
            };
            let want = case["want"].as_array().unwrap();
            let got: Vec<&Value> = a.rows.iter().map(|r| &r[0]).collect();
            if got.len() != want.len() || !got.iter().zip(want).all(|(a, b)| near(a, b)) || !near(&a.total[0], &case["total"]) {
                bad.push(format!("{}: {got:?} 計 {}（表 {want:?} 計 {}）", case["name"], a.total[0], case["total"]));
            }
            if a.notes.is_empty() == (case["noted"] == true) {
                bad.push(format!("{}: 知らせ {:?}", case["name"], a.notes));
            }
            for (k, v) in case.get("terms").and_then(Value::as_object).into_iter().flatten() {
                if !near(&a.used[0]["terms"][k], v) {
                    bad.push(format!("{}: 計に使った数 {}", case["name"], a.used[0]));
                }
            }
            for k in ["miss", "none"] {
                if case.get(k).is_some_and(|w| *w != a.used[0][k]) {
                    bad.push(format!("{}: {k} {}", case["name"], a.used[0]));
                }
            }
            if let Some(s) = case.get("side") {
                if calcs.measures()[0]["side"] != *s {
                    bad.push(format!("{}: 明細のデータ {}", case["name"], calcs.measures()[0]["side"]));
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
