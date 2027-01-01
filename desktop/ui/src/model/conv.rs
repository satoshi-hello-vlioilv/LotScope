//! 変換表（マスタ）を一覧の列に当てる計画。決まりは今の画面の conversions.js の plan・planAll・applyTo と同じ。
//!
//! 当てると式 `conv('表', [列]…)` になるだけなので、答えは計算列と同じ道（model/made.rs）で出る。
//! - replace … 入力の列の値を作り替える
//! - add … 列を足す（名は当て方の column。{列} は入力の列の名。置き場は left・after・end）
//! - 入力に合う列が無くても、同じ名の変換表があれば、その表の conv を中に書く（1 段まで）

use super::list::Layout;
use serde_json::{json, Value};

/// 足す列の名の字数。
const NAME: usize = 60;

/// 1 列に当てる物。
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub column: String,
    pub formula: String,
    pub add: bool,
    /// 足す列の置き場（left・after・ほかは末尾）と、after の相手
    pub place: String,
    pub after: String,
}

/// 変換表 1 つの計画。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub name: String,
    pub replace: bool,
    pub targets: Vec<Target>,
    /// 当てられないときの、一覧に無い入力
    pub missing: Vec<String>,
    /// もう同じ式が当たっている
    pub done: bool,
}

impl Plan {
    pub fn ok(&self) -> bool {
        !self.targets.is_empty()
    }

    /// 選ぶ行の言い方（名と同じ列は言わない）。
    fn short(&self) -> String {
        let to = self.targets.iter().map(|t| t.column.as_str()).filter(|c| *c != self.name).collect::<Vec<_>>().join("・");
        let what = match (self.replace, self.done) {
            (true, false) => "作り替える",
            (true, true) => "✓ 作り替えた",
            (false, false) => "列を足す",
            (false, true) => "✓ 足した",
        };
        if to.is_empty() {
            what.into()
        } else {
            format!("{what}: {to}")
        }
    }

    /// 何が替わるか。
    fn how(&self) -> String {
        let to = self.targets.iter().map(|t| t.column.as_str()).collect::<Vec<_>>().join("・");
        let what = match (self.replace, self.done) {
            (true, false) => "を作り替え",
            (true, true) => "を作り替えた",
            (false, false) => "を足す",
            (false, true) => "を足した",
        };
        format!("{to} {what}")
    }

    /// これから当てられる。
    pub fn ready(&self) -> bool {
        self.ok() && !self.done
    }
}

pub fn word(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

pub fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// 名前の見比べ方（半角・全角、大文字・小文字、空白の違いを見ない）。
pub(super) fn norm(t: &str) -> String {
    lotscope_core::access::py_nfkc_upper(t).chars().filter(|c| !c.is_whitespace()).collect()
}

/// 入力に当てる列の候補（決めていなければ、入力の名）。
fn cands(input: &Value) -> Vec<&str> {
    match input["columns"].as_array() {
        Some(a) => a.iter().filter_map(Value::as_str).collect(),
        None => vec![word(&input["name"])],
    }
}

/// 候補のうち、一覧の列に最初に当たる物（同じ名が先、次に見比べて同じ名）。
fn matched(cands: &[&str], cols: &[String]) -> Option<String> {
    let same = cands.iter().find(|c| cols.iter().any(|x| x == *c)).map(|c| c.to_string());
    same.or_else(|| cands.iter().find_map(|c| cols.iter().find(|x| norm(x) == norm(c)).cloned()))
}

fn quote(t: &str) -> String {
    if t.contains('\'') {
        format!("\"{t}\"")
    } else {
        format!("'{t}'")
    }
}

fn table<'a>(items: &'a [Value], name: &str) -> Option<&'a Value> {
    // 同じ名が 2 つあれば、後の物（今の画面の Map と同じ）
    items.iter().rev().find(|x| word(&x["name"]) == name)
}

/// 表 x の入力に列を当てた式（足りなければ None）。first は 1 つ目の入力に決めた列。
fn formula(items: &[Value], x: &Value, cols: &[String], first: &str, deep: bool) -> Option<String> {
    let mut args = vec![quote(word(&x["name"]))];
    for (i, input) in arr(&x["inputs"]).iter().enumerate() {
        let col = if i == 0 && !first.is_empty() { Some(first.to_string()) } else { matched(&cands(input), cols) };
        args.push(match col {
            Some(c) => format!("[{c}]"),
            None => inner(items, x, input, cols, deep)?,
        });
    }
    Some(format!("conv({})", args.join(", ")))
}

/// 入力と同じ名の変換表の式。
fn inner(items: &[Value], x: &Value, input: &Value, cols: &[String], deep: bool) -> Option<String> {
    let sub = table(items, word(&input["name"])).filter(|s| !deep && word(&s["name"]) != word(&x["name"]))?;
    formula(items, sub, cols, "", true)
}

/// 変換表 x を、一覧の列 cols（いまの式 now）に当てる計画。
fn plan(items: &[Value], x: &Value, cols: &[String], now: &Value) -> Plan {
    let (name, inputs) = (word(&x["name"]).to_string(), arr(&x["inputs"]));
    let (a, replace) = (&x["apply"], x["apply"]["mode"] == "replace");
    let Some(head) = inputs.first() else { return Plan { name, replace, ..Plan::default() } };
    let column = Some(word(&a["column"])).filter(|c| !c.is_empty()).unwrap_or(&name);
    let firsts: Vec<String> = match (replace, word(&a["column"]).contains("{列}")) {
        (true, _) => matched(&cands(head), cols).into_iter().collect(),
        (_, true) => {
            let want: Vec<String> = cands(head).iter().map(|c| norm(c)).collect();
            cols.iter().filter(|c| want.contains(&norm(c))).cloned().collect()
        }
        _ => vec![String::new()],
    };
    let one = |first: &String| {
        let f = formula(items, x, cols, first, false)?;
        let to = if replace { first.clone() } else { column.replace("{列}", first).chars().take(NAME).collect() };
        Some(Target { column: to, formula: f, add: !replace, place: word(&a["place"]).into(), after: first.clone() })
    };
    let targets: Vec<Target> = firsts.iter().filter_map(one).collect();
    let short = |i: &&Value| matched(&cands(i), cols).is_none() && inner(items, x, i, cols, false).is_none();
    let missing = if targets.is_empty() { inputs.iter().filter(short).map(|i| word(&i["name"]).into()).collect() } else { Vec::new() };
    let done = !targets.is_empty() && targets.iter().all(|t| now[&t.column] == t.formula.as_str());
    Plan { name, replace, targets, missing, done }
}

/// 変換表を順に計画する（off は外した表。先に足す列を、後の表が入力に使う）。
pub fn plans(items: &[Value], off: &[String], cols: &[String], now: &Value) -> Vec<Plan> {
    let mut cols = cols.to_vec();
    let on = items.iter().filter(|x| !off.iter().any(|o| o == word(&x["name"])));
    on.map(|x| {
        let p = plan(items, x, &cols, now);
        for t in &p.targets {
            if !cols.contains(&t.column) {
                cols.push(t.column.clone());
            }
        }
        p
    })
    .collect()
}

/// 計画を表示列の設定に当てる。order はいまの並び（もう並んでいる列は動かさない）。
pub fn applied(l: &Layout, plans: &[Plan], mut order: Vec<String>, cols: &[String]) -> Layout {
    let mut l = l.clone();
    for t in plans.iter().filter(|p| p.ready()).flat_map(|p| &p.targets) {
        l = l.written(&t.column, &t.formula, cols);
        if order.contains(&t.column) {
            continue;
        }
        let at = match t.place.as_str() {
            "left" => 0,
            "after" => order.iter().position(|c| *c == t.after).map_or(order.len(), |i| i + 1),
            _ => order.len(),
        };
        order.insert(at, t.column.clone());
    }
    l.with("order", json!(order))
}

/// 「表示列」の窓の帯に出す物。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Strip {
    pub words: String,
    /// 当てるボタンの字（当てられる表が無ければ空）
    pub go: String,
    pub picks: usize,
    pub lines: Vec<Line>,
    /// 元の列が無くて当てられない表と、足りない物
    pub none: Vec<(String, String)>,
}

/// 選ぶ 1 行。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Line {
    pub name: String,
    /// 作り替える列・足す列
    pub how: String,
    /// 表の中身
    pub note: String,
    pub on: bool,
    pub done: bool,
    /// 元の列の値を作り替える（でなければ列を足す）
    pub replace: bool,
}

/// 名と、足りない物。
fn lacking(p: &Plan) -> (String, String) {
    let why = match p.missing.as_slice() {
        [] => "入力が決まっていません".into(),
        all => format!("この表に無い列: {}", all.join("・")),
    };
    (p.name.clone(), why)
}

/// 何列が替わるか（「4 列を作り替え・3 列を足す」）。
fn counted<'a>(plans: impl Iterator<Item = &'a Plan> + Clone, add: &str) -> String {
    let count = |replace: bool| plans.clone().filter(|p| p.replace == replace).map(|p| p.targets.len()).sum::<usize>();
    let all = [(count(true), "列を作り替え"), (count(false), add)];
    all.iter().filter(|x| x.0 > 0).map(|(n, t)| format!("{n} {t}")).collect::<Vec<_>>().join("・")
}

/// 当てた後の知らせ（これから当てる計画から）。
pub fn told(plans: &[Plan]) -> String {
    let ready = plans.iter().filter(|p| p.ready());
    format!("変換表を {} つ当てました（{}）。保存で確定します", ready.clone().count(), counted(ready, "列を足した"))
}

/// 帯の字と、選ぶ行（変換表が 1 つも無ければ None）。
pub fn strip(items: &[Value], off: &[String], order: &[String], now: &Value) -> Option<Strip> {
    if items.is_empty() {
        return None;
    }
    let all = plans(items, &[], order, now);
    let ready: Vec<&Plan> = all.iter().filter(|p| p.ready()).collect();
    let picked: Vec<&&Plan> = ready.iter().filter(|p| !off.contains(&p.name)).collect();
    let done = all.iter().filter(|p| p.done).count();
    let what = match counted(picked.iter().map(|p| **p), "列を足す") {
        t if t.is_empty() => "（選んでいません）".into(),
        t => format!("（{t}）"),
    };
    let words = match (ready.len(), done) {
        // 1 つだけなら、名と替わる列まで言う
        (1, 0) if picked.len() == 1 => format!("「{}」を当てられます（{}）", ready[0].name, ready[0].how()),
        (0, 1) => all.iter().find(|p| p.done).map(|p| format!("「{}」を当てています（{}）", p.name, p.how())).unwrap_or_default(),
        (0, 0) => "この表に当てられる変換表はありません".into(),
        (0, n) => format!("{n} つ当てています"),
        (n, d) if (1..n).contains(&picked.len()) => {
            let done = if d > 0 { format!("・当てた {d}") } else { String::new() };
            format!("{n} つのうち {} つを選択{what}{done}", picked.len())
        }
        (n, 0) => format!("{n} つ当てられます{what}"),
        (n, d) => format!("あと {n} つ当てられます{what}・当てた {d}"),
    };
    let go = match (ready.len(), picked.len()) {
        (0, _) => String::new(),
        (1, _) => "当てる".into(),
        (n, p) if n == p => "まとめて当てる".into(),
        (_, 0) => "当てる".into(),
        (_, p) => format!("選んだ {p} つを当てる"),
    };
    let line = |p: &Plan| Line {
        how: p.short(),
        note: table(items, &p.name).map(summary).unwrap_or_default(),
        on: p.done || !off.contains(&p.name),
        done: p.done,
        replace: p.replace,
        name: p.name.clone(),
    };
    Some(Strip {
        words,
        go,
        picks: picked.len(),
        lines: all.iter().filter(|p| p.ok()).map(line).collect(),
        none: all.iter().filter(|p| !p.ok()).map(lacking).collect(),
    })
}

/// 式が引いている変換表の名（手で書いた式も）。
pub fn used(formula: &str) -> Option<&str> {
    let t = formula.trim_start().strip_prefix("conv(")?.trim_start();
    let q = t.chars().next().filter(|c| "'\"".contains(*c))?;
    t[1..].split_once(q).map(|x| x.0)
}

/// 表の中身の短い説明: コードの読み替えは「0 → 0:一般・…」、判定表は出す値の並び。
pub fn summary(x: &Value) -> String {
    let rows = arr(&x["rows"]);
    let out = |r: &Value| match word(&r["out"]) {
        "" => "空欄".to_string(),
        t if t.starts_with('=') => "計算した値".into(),
        t => t.into(),
    };
    if x["apply"]["mode"] == "replace" {
        let from = |r: &Value| {
            let when = r["when"].as_object().and_then(|w| w.values().next()).unwrap_or(&Value::Null);
            word(&when[0]["v"][0]).to_string()
        };
        let pairs: Vec<String> = rows.iter().take(3).map(|r| format!("{} → {}", from(r), out(r))).collect();
        let more = if rows.len() > 3 { format!(" …（{} 行）", rows.len()) } else { String::new() };
        return pairs.join("・") + &more;
    }
    if rows.is_empty() {
        return format!("式で出す: {}", word(&x["other"]).trim_start_matches('='));
    }
    let mut kinds: Vec<String> = Vec::new();
    for t in rows.iter().map(out) {
        if !kinds.contains(&t) {
            kinds.push(t);
        }
    }
    let more = if kinds.len() > 4 { " …" } else { "" };
    format!("{}{more}（{} 行）", kinds[..kinds.len().min(4)].join("・"), rows.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// はじめに入っている変換表（program/app/master_defaults/conversions.json）。
    fn items() -> Vec<Value> {
        let rows: Vec<Value> = serde_json::from_str(include_str!("../../../../program/app/master_defaults/conversions.json")).unwrap();
        let j = |r: &Value, k: &str| serde_json::from_str::<Value>(word(&r[k])).unwrap_or(Value::Null);
        rows.iter()
            .map(
                |r| json!({"name": r["名前"], "inputs": j(r, "入力"), "rows": j(r, "判定"), "other": r["その他"], "apply": j(r, "当て方")}),
            )
            .collect()
    }

    fn cols() -> Vec<String> {
        "BOX番号 設計_設備ｺｰｽ 形状 表面 ｺﾝﾏ5本ｶｰﾄﾞ区分 地取区分 特急区分 BOX実績_設備名 BOX設計_設備名 ﾛｯﾄ番号 用途ｺｰﾄﾞ ｵｰﾀﾞｰ材質 ｵｰﾀﾞｰ調質 ｵｰﾀﾞｰ板厚 ｵｰﾀﾞｰ板幅"
            .split(' ')
            .map(str::to_string)
            .collect()
    }

    fn find<'a>(all: &'a [Plan], name: &str) -> &'a Plan {
        all.iter().find(|p| p.name == name).unwrap()
    }

    #[test]
    fn tables_find_their_columns_like_the_web() {
        let (items, cols) = (items(), cols());
        let all = plans(&items, &[], &cols, &Value::Null);
        let five = find(&all, "ｺﾝﾏ5本区分");
        assert_eq!((five.replace, five.targets[0].column.as_str()), (true, "ｺﾝﾏ5本ｶｰﾄﾞ区分"), "名前の違う列にも当たる");
        assert_eq!(five.targets[0].formula, "conv('ｺﾝﾏ5本区分', [ｺﾝﾏ5本ｶｰﾄﾞ区分])");
        let none = find(&all, "納期符号");
        assert_eq!((none.ok(), none.missing.as_slice()), (false, &["納期符号".to_string()][..]), "足りない入力を言う");
        let shape = &find(&all, "形状区分").targets[0];
        assert_eq!((shape.formula.as_str(), shape.place.as_str()), ("conv('形状区分', [表面], [形状], [用途ｺｰﾄﾞ])", "left"));
        assert!(find(&all, "管理分類").targets[0].formula.starts_with("conv('管理分類', [形状区分], [ｵｰﾀﾞｰ材質]"), "先に足す列を読む");
        let off: Vec<String> = items.iter().map(|x| word(&x["name"]).to_string()).filter(|n| n != "管理分類").collect();
        let alone = plans(&items, &off, &cols, &Value::Null);
        assert!(
            alone[0].targets[0].formula.starts_with("conv('管理分類', conv('形状区分', [表面], [形状], [用途ｺｰﾄﾞ]), "),
            "無ければ中に書く"
        );
        let to: Vec<_> = find(&all, "課名").targets.iter().map(|t| (t.column.as_str(), t.after.as_str())).collect();
        assert_eq!(to, [("BOX実績_設備名_課", "BOX実績_設備名"), ("BOX設計_設備名_課", "BOX設計_設備名")]);
        assert_eq!(matched(&["ﾛｯﾄ番号"], &["ロット 番号".into()]).as_deref(), Some("ロット 番号"), "半角・全角・空白の違いは見ない");
        assert!(plans(&[json!({"name": "空"})], &[], &cols, &Value::Null)[0].targets.is_empty(), "入力の無い表は当てない");
    }

    #[test]
    fn applying_puts_columns_in_place_and_only_once() {
        let (items, cols) = (items(), cols());
        let l = applied(&Layout::default(), &plans(&items, &[], &cols, &Value::Null), cols.clone(), &cols);
        let order: Vec<String> = l.list("order").iter().map(|c| c.to_string()).collect();
        assert_eq!(order[..2], ["管理分類".to_string(), "形状区分".to_string()], "後に当てた物が左");
        let at = order.iter().position(|c| c == "BOX実績_設備名").unwrap();
        assert_eq!(order[at + 1], "BOX実績_設備名_課");
        let again = plans(&items, &[], &order, &l.value()["formulas"]);
        assert!(again.iter().filter(|p| p.ok()).all(|p| p.done), "もう当てた表は、当て直さない");
        assert!(applied(&l, &again, order, &cols) == l);
    }

    #[test]
    fn the_strip_counts_only_what_is_picked() {
        let (items, cols) = (items(), cols());
        let s = strip(&items, &[], &cols, &Value::Null).unwrap();
        assert!(s.words.contains("つ当てられます（3 列を作り替え・4 列を足す）"), "{}", s.words);
        assert_eq!((s.go.as_str(), s.picks), ("まとめて当てる", s.lines.len()));
        assert!(s.none.iter().any(|n| n.0 == "納期符号"), "当てられない表を言う");
        let few = strip(&items, &[], &["設備".to_string()], &Value::Null).unwrap();
        assert_eq!((few.words.as_str(), few.go.as_str()), ("「課名」を当てられます（設備_課 を足す）", "当てる"), "1 つなら名を言う");
        assert!(few.none.contains(&("形状区分".into(), "この表に無い列: 表面・形状・用途ｺｰﾄﾞ".into())), "{:?}", few.none);
        let off = vec!["課名".to_string()];
        let t = strip(&items, &off, &cols, &Value::Null).unwrap();
        assert!(
            t.words.contains("つを選択（3 列を作り替え・2 列を足す）") && t.go == format!("選んだ {} つを当てる", s.picks - 1),
            "{} {}",
            t.words,
            t.go
        );
        let at = |s: &Strip, n: &str| s.lines.iter().find(|l| l.name == n).unwrap().clone();
        assert!(!at(&t, "課名").on);
        assert_eq!(
            (at(&t, "地取区分").how.as_str(), at(&t, "課名").how.as_str()),
            ("作り替える", "列を足す: BOX実績_設備名_課・BOX設計_設備名_課"),
            "同じ名は 2 回言わない"
        );
        assert_eq!(summary(table(&items, "釜番日付").unwrap()), "式で出す: kamadate([釜番])");
        let some = plans(&items, &off, &cols, &Value::Null);
        assert_eq!(told(&some), format!("変換表を {} つ当てました（3 列を作り替え・2 列を足した）。保存で確定します", t.picks));
        let l = applied(&Layout::default(), &some, cols.clone(), &cols);
        let order: Vec<String> = l.list("order").iter().map(|c| c.to_string()).collect();
        let u = strip(&items, &off, &order, &l.value()["formulas"]).unwrap();
        assert!(u.words.starts_with("あと 1 つ") && u.words.ends_with(&format!("・当てた {}", s.picks - 1)), "{}", u.words);
        assert_eq!((u.go.as_str(), strip(&[], &[], &cols, &Value::Null)), ("当てる", None));
    }

    #[test]
    fn a_table_is_told_in_a_few_words() {
        let items = items();
        let say = |n: &str| summary(table(&items, n).unwrap());
        assert!(say("地取区分").starts_with("0 → 0:一般・2 → 2:再手配"), "{}", say("地取区分"));
        assert_eq!(say("特急区分"), "0 → 空欄・1 → 約・2 → 特", "空欄にする組も言う");
        assert!(say("形状区分").starts_with("HOT・2HI・箔"), "{}", say("形状区分"));
        assert_eq!((used("conv('課名', [設備])"), used(" conv(\"a'b\", [x])"), used("left([a], 2)")), (Some("課名"), Some("a'b"), None));
    }
}
