//! データ元の結合の決まり: 相手・鍵・方式・持ってくる列と、試した答えの言葉。

use super::fmt;
use serde::Serialize;
use serde_json::{json, Value};

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

/// 方式（値・名前・どの行を残すか）。
pub const HOWS: [(&str, &str); 4] = [("inner", "内部結合"), ("left", "左外部結合"), ("right", "右外部結合"), ("full", "完全外部結合")];

/// 方式の札の説明。
pub fn how_note(how: &str, me: &str, other: &str) -> String {
    match how {
        "inner" => "両方にある行だけ".into(),
        "left" => format!("{me}の行は全部残す"),
        "right" => format!("{other}の行は全部残す"),
        _ => "両方の行を全部残す".into(),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Join {
    pub with: String,
    pub how: String,
    pub on: Vec<(String, String)>,
    /// 持ってくる列（空は全部）
    pub cols: Vec<String>,
    /// 相手の列を読み終えたら、鍵の見当を入れる
    #[serde(skip)]
    pub pending: bool,
}

impl Default for Join {
    fn default() -> Self {
        Join { with: String::new(), how: "left".into(), on: Vec::new(), cols: Vec::new(), pending: false }
    }
}

impl Join {
    pub fn complete(&self) -> bool {
        !self.with.is_empty() && !self.on.is_empty() && self.on.iter().all(|(a, b)| !a.is_empty() && !b.is_empty())
    }

    /// 持ってくる候補（相手の列のうち、鍵でない物）。
    pub fn bring<'a>(&self, right: &'a [String]) -> Vec<&'a String> {
        right.iter().filter(|c| !self.on.iter().any(|(_, b)| b == *c)).collect()
    }

    pub fn takes(&self, c: &str) -> bool {
        self.cols.is_empty() || self.cols.iter().any(|x| x == c)
    }

    /// 列の印を替える（全部に印があれば「全部」〈空〉にそろえる。最後の 1 つは外せない）。
    pub fn toggle(&mut self, c: &str, right: &[String]) {
        let all: Vec<String> = self.bring(right).into_iter().cloned().collect();
        let on: Vec<String> = all.iter().filter(|x| (x.as_str() == c) != self.takes(x)).cloned().collect();
        if !on.is_empty() {
            self.cols = if on.len() == all.len() { Vec::new() } else { on };
        }
    }

    /// 相手を選んだ: 名前の同じ列を鍵に入れておく（無ければ空の 1 行）。
    pub fn suggest(&mut self, left: Option<&[String]>, right: Option<&[String]>) {
        let blank = || vec![(String::new(), String::new())];
        self.pending = left.is_none() || right.is_none();
        let (Some(l), Some(r)) = (left, right) else {
            self.on = blank();
            return;
        };
        let norm = |t: &str| lotscope_core::access::py_nfkc_upper(t.trim());
        let same = l.iter().filter_map(|a| Some((a.clone(), r.iter().rfind(|b| norm(b) == norm(a))?.clone())));
        self.on = same.take(3).collect();
        if self.on.is_empty() {
            self.on = blank();
        }
    }
}

pub fn read(v: &Value) -> Vec<Join> {
    let one = |j: &Value| Join {
        with: s(j, "with").into(),
        how: s(j, "how").into(),
        on: j["on"]
            .as_array()
            .map(|a| a.iter().map(|p| (crate::model::sources::text(&p[0]), crate::model::sources::text(&p[1]))).collect())
            .unwrap_or_default(),
        cols: strs(&j["cols"]),
        pending: false,
    };
    v.as_array().map(|a| a.iter().map(one).collect()).unwrap_or_default()
}

/// 置く形（組み終えた物だけ）。
pub fn value(list: &[Join]) -> Value {
    list.iter().filter(|j| j.complete()).map(|j| json!({"with": j.with, "how": j.how, "on": j.on, "cols": j.cols})).collect()
}

/// 試す分: 組み終えた結合まで（途中の物があれば、その前まで）。
pub fn ready(list: &[Join]) -> &[Join] {
    &list[..list.iter().position(|j| !j.complete()).unwrap_or(list.len())]
}

/// i 番目の結合で「この元」が持つ列（元の列と、前の結合で持ってきた列）。
pub fn left_cols(
    base: Option<&[String]>,
    list: &[Join],
    i: usize,
    of: impl Fn(&str) -> Option<Vec<String>>,
    name: impl Fn(&str) -> String,
) -> Option<Vec<String>> {
    let mut out = base?.to_vec();
    for j in &list[..i] {
        let Some(r) = of(&j.with) else { continue };
        let got: Vec<String> = match j.cols.is_empty() {
            true => j.bring(&r).into_iter().cloned().collect(),
            false => r.iter().filter(|c| j.cols.contains(c)).cloned().collect(),
        };
        for c in got {
            let c = if out.contains(&c) { format!("{c}（{}）", name(&j.with)) } else { c };
            out.push(c);
        }
    }
    Some(out)
}

/// 方式ごとに残る行の数（内部・左・右・完全。どの方式で試した答えからでも出せる）。
pub fn counts(st: &Value) -> [Option<i64>; 4] {
    let n = |k: &str| st[k].as_i64();
    let (Some(out), Some(miss)) = (n("out"), n("miss")) else { return [None; 4] };
    let (how, ro) = (s(st, "how"), n("rightOnly"));
    let m = out - if matches!(how, "left" | "full") { miss } else { 0 } - if matches!(how, "right" | "full") { ro.unwrap_or(0) } else { 0 };
    [Some(m), Some(m + miss), ro.map(|r| m + r), ro.map(|r| m + miss + r)]
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Tone {
    Good,
    Plain,
    Note,
    Warn,
}

/// 当たった数の帯（言葉は、選んだ方式に合わせる）。
pub fn result(st: &Value, how: &str, me: &str, other: &str) -> Vec<(Tone, String)> {
    let n = |k: &str| st[k].as_f64().unwrap_or(0.);
    let w = |k: &str| fmt::num(n(k));
    let mut out = vec![(Tone::Good, format!("✓ {} 行が当たりました", w("hit"))), (Tone::Plain, format!("（{me} {} 行のうち）", w("rows")))];
    if n("miss") > 0. {
        let then = if matches!(how, "inner" | "right") { "外れます" } else { "、持ってくる列が空のまま残ります" };
        out.push((Tone::Note, format!("{} 行は相手が無いので{then}{}", w("miss"), sample(st))));
    }
    if n("rightOnly") > 0. && matches!(how, "right" | "full") {
        out.push((Tone::Note, format!("{other}だけの {} 行を足します（{me}の列は空）", w("rightOnly"))));
    }
    if n("rightDup") > 0. {
        out.push((
            Tone::Warn,
            format!(
                "⚠ {other}に鍵が同じ組が {} あります。当たった行が 2 行以上に増えます（相手の行を 1 つにするか、鍵を足してください）",
                w("rightDup")
            ),
        ));
    }
    out
}

fn sample(st: &Value) -> String {
    let cell = |v: &Value| Some(crate::model::sources::text(v)).filter(|t| !t.is_empty()).unwrap_or("空".into());
    let row = |r: &Value| r.as_array().map(|a| a.iter().map(cell).collect::<Vec<_>>().join(" / ")).unwrap_or_default();
    let list: Vec<String> = st["missSample"].as_array().map(|a| a.iter().take(2).map(row).collect()).unwrap_or_default();
    if list.is_empty() {
        String::new()
    } else {
        format!("（例: {}）", list.join("・"))
    }
}

/// 数えなかった設備の知らせ（実績は設備ごとに組む）。
pub fn skipped(d: &Value) -> Vec<(Tone, String)> {
    let failed = d["failed"].as_array().map_or(&[][..], Vec::as_slice);
    if failed.is_empty() {
        return Vec::new();
    }
    let names = |v: &[&Value]| {
        let few: Vec<&str> = v.iter().take(4).map(|x| s(x, "name")).collect();
        format!("{}{}", few.join("・"), if v.len() > 4 { format!(" ほか {}", v.len() - 4) } else { String::new() })
    };
    let (join, other): (Vec<&Value>, Vec<&Value>) = failed.iter().partition(|x| x["kind"] == "join");
    let n = |k: &str| fmt::num(d[k].as_f64().unwrap_or(0.));
    let mut out = vec![(Tone::Plain, format!("（{} / {} 台の設備で数えました）", n("counted"), n("total")))];
    for (v, why) in [(join, "鍵の列が無く"), (other, "読めず")] {
        if !v.is_empty() {
            out.push((Tone::Note, format!("{} 台は{why}数えていません（{}）", v.len(), names(&v))));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(t: &[&str]) -> Vec<String> {
        t.iter().map(|t| t.to_string()).collect()
    }

    /// 相手を選ぶと、全角・半角の違いを見ずに、名前の同じ列を 3 つまで鍵にする。読み終えるまでは待つ。
    #[test]
    fn same_names_become_keys() {
        let mut j = Join::default();
        j.suggest(Some(&v(&["ﾛｯﾄ番号", "幅"])), None);
        assert!(j.pending && !j.complete());
        j.suggest(Some(&v(&["ﾛｯﾄ番号", "幅"])), Some(&v(&["ロット番号", "厚"])));
        assert_eq!(j.on, [("ﾛｯﾄ番号".to_string(), "ロット番号".to_string())]);
        assert!(!j.pending);
    }

    /// 残る行の数は、どの方式で試した答えからでも同じ。
    #[test]
    fn counts_do_not_depend_on_the_tried_way() {
        // 当たり 7・相手なし 3・相手だけ 2
        for (how, out) in [("inner", 7), ("left", 10), ("right", 9), ("full", 12)] {
            let st = json!({"how": how, "out": out, "miss": 3, "rightOnly": 2});
            assert_eq!(counts(&st), [Some(7), Some(10), Some(9), Some(12)], "{how}");
        }
        assert_eq!(counts(&json!({"how": "left", "out": 10, "miss": 3})), [Some(7), Some(10), None, None]);
    }

    /// 前の結合で持ってきた列も、次の結合の鍵に使える。名前が重なれば相手の名を添える。
    #[test]
    fn later_joins_see_brought_columns() {
        let a = Join { with: "b".into(), on: vec![("k".into(), "k2".into())], ..Join::default() };
        let of = |k: &str| (k == "b").then(|| v(&["k2", "幅", "色"]));
        let got = left_cols(Some(&v(&["k", "幅"])), &[a, Join::default()], 1, of, |_| "台帳".into());
        assert_eq!(got.unwrap(), v(&["k", "幅", "幅（台帳）", "色"]));
    }

    /// 全部に印があれば「全部」、最後の 1 つの印は外せない。
    #[test]
    fn at_least_one_column_is_brought() {
        let r = v(&["k", "a", "b"]);
        let mut j = Join { on: vec![("k".into(), "k".into())], ..Join::default() };
        j.toggle("a", &r);
        assert_eq!(j.cols, v(&["b"]));
        j.toggle("b", &r);
        assert_eq!(j.cols, v(&["b"]));
        j.toggle("a", &r);
        assert!(j.cols.is_empty());
    }

    /// 当たらない行の言葉は、選んだ方式に合わせる。
    #[test]
    fn words_follow_the_way() {
        let st = json!({"rows": 1200, "hit": 900, "miss": 300, "rightOnly": 5, "missSample": [["L1", null]]});
        let all = |how| result(&st, how, "品質", "台帳").into_iter().map(|x| x.1).collect::<String>();
        assert!(all("inner").contains("300 行は相手が無いので外れます（例: L1 / 空）") && !all("inner").contains("足します"));
        assert!(all("left").contains("空のまま残ります"));
        assert!(all("full").contains("台帳だけの 5 行を足します"));
    }

    /// 途中の結合より後ろは試さない。置く形には、組み終えた物だけを入れる。
    #[test]
    fn unfinished_joins_are_not_sent() {
        let done = Join { with: "b".into(), on: vec![("a".into(), "b".into())], ..Join::default() };
        let list = [done.clone(), Join::default(), done];
        assert_eq!((ready(&list).len(), value(&list).as_array().unwrap().len()), (1, 2));
        assert_eq!(read(&value(&list[..1])), list[..1]);
    }
}
