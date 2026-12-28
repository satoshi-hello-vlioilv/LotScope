//! 一覧の色付け（段 G3-4c）: 行は絞らず、条件に当たった所（条件の列のセル・行全体）に色を付ける。
//!
//! 覚えは今の画面と同じ tpa.lotlist.marks.v1（{tables: {表: [{id, conds, tone, target, on}]}}）。並びが優先の順で、上の組が勝つ。
//! 当たるかは中身が絞り込みと同じ式で決め、送った組ごとに、ページの中の行の位置と、絞った全件で当たる数を返す。

use super::vfilter::{cond_label, no_value_op as no_value};
use serde_json::{json, Map, Value};
use std::collections::{BTreeSet, HashMap};

pub const KEY: &str = "tpa.lotlist.marks.v1";
/// 1 つの表の組の数・1 組の条件の数
pub const MAX: usize = 8;
pub const CONDS: usize = 6;

/// 色 1 つ（鍵・名・意味・地・字・印）。意味は決めてある（赤＝悪い・黄＝注意 …）。
pub struct Tone {
    pub key: &'static str,
    pub name: &'static str,
    pub means: &'static str,
    pub bg: u32,
    pub ink: u32,
    pub bar: u32,
}

const fn tone(key: &'static str, name: &'static str, means: &'static str, bg: u32, ink: u32, bar: u32) -> Tone {
    Tone { key, name, means, bg, ink, bar }
}

pub const TONES: [Tone; 6] = [
    tone("red", "赤", "悪い", 0xfde4e1, 0xa52a1f, 0xd9473a),
    tone("amber", "黄", "注意", 0xfff1cf, 0x7a5200, 0xe3a21a),
    tone("green", "緑", "良い", 0xddf3e4, 0x1d6b3a, 0x36a061),
    tone("blue", "青", "確かめる", 0xe1ecfb, 0x1f4f8a, 0x3f7fd0),
    tone("violet", "紫", "分ける", 0xefe6fb, 0x5a3592, 0x8a5fd0),
    tone("gray", "灰", "目立たせない", 0xeef1f4, 0x55616d, 0x9aa6b2),
];

/// 色付け 1 組。
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub id: String,
    pub conds: Vec<Value>,
    /// TONES の番号
    pub tone: usize,
    /// 行全体に当てる（しなければ条件の列のセルだけ）
    pub row: bool,
    pub on: bool,
}

impl Rule {
    fn of(v: &Value, i: usize) -> Self {
        let text = |f: &Value, k: &str| match &f[k] {
            Value::String(s) => s.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        let conds = v["conds"].as_array().into_iter().flatten();
        let conds = conds.map(|f| (text(f, "column"), text(f, "op"), text(f, "value"))).filter(|c| !c.0.is_empty() && !c.1.is_empty());
        Self {
            // 名の無い組にも、並びの番号から決まる名を付ける（読むたびに替わると、当たった印と結べない）
            id: Some(text(v, "id")).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("m{i}")),
            conds: conds.map(|(c, op, value)| json!({"column": c, "op": op, "value": value})).collect(),
            tone: TONES.iter().position(|t| v["tone"] == t.key).unwrap_or(0),
            row: v["target"] == "row",
            on: v["on"] != false,
        }
    }

    fn value(&self) -> Value {
        let target = if self.row { "row" } else { "cells" };
        json!({"id": self.id, "conds": self.conds, "tone": TONES[self.tone].key, "target": target, "on": self.on})
    }

    pub fn words(&self) -> String {
        self.conds.iter().map(cond_label).collect::<Vec<_>>().join(" かつ ")
    }

    /// 描く字: 前の条件と同じ列なら、列の名を繰り返さない（「重量 ≧ 5000 かつ < 5500」）。
    pub fn brief(&self) -> String {
        let one = |(i, f): (usize, &Value)| {
            let (word, c) = (cond_label(f), f["column"].as_str().unwrap_or(""));
            let same = i > 0 && self.conds[i - 1]["column"] == f["column"];
            let cut = word.strip_prefix(c).map(|t| t.trim_start().to_string()).filter(|t| same && !t.is_empty());
            cut.unwrap_or(word)
        };
        self.conds.iter().enumerate().map(one).collect::<Vec<_>>().join(" かつ ")
    }

    fn uses(&self, c: &str) -> bool {
        self.conds.iter().any(|f| f["column"] == c)
    }

    /// この表に無い列を使っている（中身は当てない）。
    pub fn missing(&self, names: &[String]) -> bool {
        self.conds.iter().any(|f| !names.iter().any(|n| f["column"] == n.as_str()))
    }

    pub fn live(&self) -> bool {
        self.on && !self.conds.is_empty()
    }
}

/// この表の組。
pub fn of(memo: &Value, table: &str) -> Vec<Rule> {
    memo["tables"][table].as_array().into_iter().flatten().enumerate().map(|(i, v)| Rule::of(v, i)).collect()
}

/// 覚えに書く形（無くなった表の項は消す）。
pub fn keep(memo: &Value, table: &str, rules: &[Rule]) -> Value {
    let mut m: Map<String, Value> = memo["tables"].as_object().cloned().unwrap_or_default();
    if rules.is_empty() {
        m.remove(table);
    } else {
        m.insert(table.to_string(), rules.iter().map(Rule::value).collect());
    }
    json!({ "tables": m })
}

/// まだ使っていない色（組どうしを見分けやすく。無ければ初めの色）。
pub fn free(rules: &[Rule]) -> usize {
    (0..TONES.len()).find(|i| !rules.iter().any(|r| r.tone == *i)).unwrap_or(0)
}

/// 新しい組の名（ほかの組と重ならない番号）。
pub fn fresh_id(rules: &[Rule]) -> String {
    (1..).map(|n| format!("g{n}")).find(|id| !rules.iter().any(|r| r.id == *id)).unwrap_or_default()
}

/// 作りかけの条件のうち、列と値の揃った物だけ（要らない値は空にする）。
pub fn ready(conds: &[Value]) -> Vec<Value> {
    let one = |f: &Value| {
        let (c, op) = (f["column"].as_str()?, f["op"].as_str()?);
        let value = if no_value(op) { "" } else { f["value"].as_str().unwrap_or("").trim() };
        (!c.is_empty() && (no_value(op) || !value.is_empty())).then(|| json!({"column": c, "op": op, "value": value}))
    };
    conds.iter().filter_map(one).collect()
}

/// 中身へ送った組と、その答え。
#[derive(Default)]
pub struct Hits {
    /// 送った組の（名・条件）。並びは送った順
    sent: Vec<(String, Vec<Value>)>,
    counts: Vec<Option<i64>>,
    /// 行の番号 → 当たった組（送った順の番号の印）
    rows: HashMap<usize, u8>,
    /// 届いた行の、当たり方の種類（隠れた組を、行を全部たどらずに見つける）
    kinds: BTreeSet<u8>,
}

/// 行 1 つの色（行全体の色・その行に当たった、セルの組）。
#[derive(Clone, Default)]
pub struct Paint<'a> {
    pub row: Option<&'a Tone>,
    whole: Option<&'a Rule>,
    cells: Vec<&'a Rule>,
}

impl Paint<'_> {
    pub fn cell(&self, c: &str) -> Option<&'static Tone> {
        self.cells.iter().find(|r| r.uses(c)).map(|r| &TONES[r.tone])
    }

    /// この組の色が、行かどれかのセルに出る。
    fn shows(&self, r: &Rule) -> bool {
        let top = |f: &Value| self.cells.iter().find(|x| x.uses(f["column"].as_str().unwrap_or(""))).is_some_and(|x| x.id == r.id);
        self.whole.is_some_and(|w| w.id == r.id) || (!r.row && r.conds.iter().any(top))
    }
}

impl Hits {
    fn asks(rules: &[Rule]) -> Vec<(String, Vec<Value>)> {
        rules.iter().filter(|r| r.live()).take(MAX).map(|r| (r.id.clone(), r.conds.clone())).collect()
    }

    /// 読み直す前に、いまの組を送る形にする（続きのページにも同じ物を送る）。
    pub fn begin(&mut self, rules: &[Rule]) {
        self.sent = Self::asks(rules);
    }

    /// 問い合わせに足す字（無ければ空）。
    pub fn param(&self) -> String {
        if self.sent.is_empty() {
            String::new()
        } else {
            self.sent.iter().map(|s| Value::from(s.1.clone())).collect::<Value>().to_string()
        }
    }

    /// 答えを受け取る。at はそのページの始まりの行。数は全部の行で数えた物なので、初めのページの物を使う。
    pub fn take(&mut self, d: &Value, at: usize, first: bool) {
        if first {
            self.rows.clear();
            self.kinds.clear();
            self.counts = d["markCounts"].as_array().into_iter().flatten().map(Value::as_i64).collect();
        }
        let mut page: HashMap<usize, u8> = HashMap::new();
        for (k, hit) in d["marks"].as_array().into_iter().flatten().enumerate().take(MAX) {
            for i in hit.as_array().into_iter().flatten().filter_map(Value::as_u64) {
                *page.entry(at + i as usize).or_default() |= 1 << k;
            }
        }
        self.kinds.extend(page.values());
        self.rows.extend(page);
    }

    /// 答えを持っていない組がある（色・当てる所・順・消すだけなら、読み直さない）。
    pub fn lacks(&self, rules: &[Rule]) -> bool {
        Self::asks(rules).iter().any(|a| !self.sent.contains(a))
    }

    fn at(&self, r: &Rule) -> Option<usize> {
        self.sent.iter().position(|s| s.0 == r.id && s.1 == r.conds)
    }

    /// 絞った全件で当たる数（まだ・当てられないなら無い）。
    pub fn count(&self, r: &Rule) -> Option<i64> {
        self.at(r).and_then(|k| self.counts.get(k).copied().flatten())
    }

    /// 行の色（同じ所に何組も当たったら、上の組）。
    pub fn paint<'a>(&self, row: usize, rules: &'a [Rule]) -> Paint<'a> {
        self.rows.get(&row).map_or_else(Paint::default, |bits| self.paint_of(*bits, rules))
    }

    /// 当たる行はあるのに、届いた行のどこでも上の組の色に隠れている。
    pub fn under(&self, r: &Rule, rules: &[Rule]) -> bool {
        let Some(k) = self.at(r).filter(|_| r.live()) else { return false };
        let mut hits = self.kinds.iter().filter(|b| **b & (1 << k) != 0).peekable();
        hits.peek().is_some() && hits.all(|b| !self.paint_of(*b, rules).shows(r))
    }

    fn paint_of<'a>(&self, bits: u8, rules: &'a [Rule]) -> Paint<'a> {
        let hit = |r: &&Rule| r.live() && self.at(r).is_some_and(|k| bits & (1 << k) != 0);
        let (whole, cells): (Vec<&Rule>, Vec<&Rule>) = rules.iter().filter(hit).partition(|r| r.row);
        Paint { row: whole.first().map(|r| &TONES[r.tone]), whole: whole.first().copied(), cells }
    }
}

/// 見せる値の 1 組（条件の字・色・行全体か・使っているか・当たる数・無い列）。
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Seen {
    pub words: String,
    pub tone: &'static str,
    pub row: bool,
    pub on: bool,
    pub count: Option<i64>,
    pub missing: bool,
    /// 上の組の色に隠れて、どこにも出ていない
    pub under: bool,
}

pub fn seen(rules: &[Rule], hits: &Hits, names: &[String]) -> Vec<Seen> {
    let one = |r: &Rule| Seen {
        words: r.words(),
        tone: TONES[r.tone].key,
        row: r.row,
        on: r.on,
        count: hits.count(r).filter(|_| r.on),
        missing: r.missing(names),
        under: hits.under(r, rules),
    };
    rules.iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cond(c: &str, op: &str, v: &str) -> Value {
        json!({"column": c, "op": op, "value": v})
    }

    fn rule(id: &str, c: Value, tone: usize, row: bool) -> Rule {
        Rule { id: id.into(), conds: vec![c], tone, row, on: true }
    }

    #[test]
    fn rules_are_read_and_kept_like_the_web() {
        let memo = json!({"tables": {"仕掛": [
            {"id": "a", "conds": [{"column": "重量", "op": "gte", "value": 5000}, {"op": "eq"}], "tone": "blue", "target": "row", "on": false},
            {"conds": [cond("設備", "eq", "CR1")], "tone": "?", "target": "?"}], "別": [1]}});
        let r = of(&memo, "仕掛");
        assert_eq!((r[0].conds.len(), r[0].tone, r[0].row, r[0].on), (1, 3, true, false));
        assert_eq!((r[0].conds[0]["value"].as_str(), r[0].words().as_str()), (Some("5000"), "重量 ≧ 5000"));
        let mut two = r[0].clone();
        two.conds.extend([cond("重量", "lt", "5500"), cond("設備", "eq", "CR1")]);
        assert_eq!(two.brief(), "重量 ≧ 5000 かつ < 5500 かつ 設備 = CR1");
        assert_eq!((r[1].id.as_str(), r[1].tone, r[1].row, r[1].on), ("m1", 0, false, true));
        let kept = keep(&memo, "仕掛", &r[..1]);
        assert_eq!(kept["tables"]["仕掛"][0]["tone"], "blue");
        assert_eq!(kept["tables"]["別"], json!([1]), "ほかの表は触らない");
        assert!(keep(&kept, "仕掛", &[])["tables"].get("仕掛").is_none());
        assert_eq!((free(&r), fresh_id(&r).as_str()), (1, "g1"));
    }

    #[test]
    fn the_upper_rule_wins_where_two_hit() {
        let rules = [
            rule("a", cond("重量", "gte", "1"), 0, false),
            rule("b", cond("重量", "gte", "0"), 1, false),
            rule("c", cond("設備", "eq", "x"), 2, true),
        ];
        let mut h = Hits::default();
        h.begin(&rules);
        h.take(&json!({"marks": [[0], [0, 1], [1]], "markCounts": [1, 2, null]}), 0, true);
        h.take(&json!({"marks": [[2], [], []], "markCounts": [9, 9, 9]}), 500, false);
        let cell = |i: usize, rs: &[Rule]| h.paint(i, rs).cell("重量").map(|t| t.key);
        assert_eq!((cell(0, &rules), cell(1, &rules), cell(502, &rules), cell(2, &rules)), (Some("red"), Some("amber"), Some("red"), None));
        assert!(h.paint(1, &rules).row.is_some_and(|t| t.key == "green") && h.paint(0, &rules).cell("設備").is_none());
        assert_eq!((h.count(&rules[0]), h.count(&rules[2])), (Some(1), None));
        // 重量 ≧ 0 は、≧ 1 の色が上にある行 0・502 では隠れても、行 1 に出る。逆の順なら ≧ 1 はどこにも出ない
        assert_eq!(rules.iter().map(|r| h.under(r, &rules)).collect::<Vec<_>>(), [false; 3]);
        let back = [rule("b", cond("重量", "gte", "0"), 1, false), rule("a", cond("重量", "gte", "1"), 0, false)];
        let mut under = Hits::default();
        under.begin(&back);
        under.take(&json!({"marks": [[0, 1], [0]], "markCounts": [2, 1]}), 0, true);
        assert_eq!((under.under(&back[0], &back), under.under(&back[1], &back)), (false, true));
        // 順を替える・色を替える・消すだけなら、答えはそのまま使える
        let mut turned = vec![rules[1].clone(), rules[0].clone()];
        turned[0].tone = 4;
        assert!(!h.lacks(&turned) && cell(0, &turned) == Some("violet"));
        turned[0].on = false;
        assert_eq!(cell(0, &turned), Some("red"));
        turned[1].conds = vec![cond("重量", "gte", "2")];
        assert!(h.lacks(&turned) && cell(0, &turned).is_none(), "条件を替えた組は、答えが届くまで塗らない");
    }

    #[test]
    fn only_finished_conditions_are_sent() {
        let half = [cond("重量", "gte", " 10 "), cond("重量", "gte", " "), cond("", "eq", "1"), cond("客先", "empty", "残り")];
        assert_eq!(ready(&half), [cond("重量", "gte", "10"), cond("客先", "empty", "")]);
        let mut h = Hits::default();
        assert_eq!(h.param(), "");
        h.begin(&[rule("a", cond("重量", "gte", "1"), 0, false)]);
        assert_eq!(serde_json::from_str::<Value>(&h.param()).unwrap(), json!([[cond("重量", "gte", "1")]]));
        assert!(rule("a", cond("無い", "eq", "1"), 0, false).missing(&["重量".into()]));
    }
}
