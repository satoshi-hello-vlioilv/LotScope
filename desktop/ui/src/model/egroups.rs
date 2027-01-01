//! 設備グループの直す欄の決まり: 下書き・名前のルール・いま当てはまる設備・札の入切。

use super::shifts::{flip, strs};
use lotscope_core::access::py_nfkc_upper;
use serde::Serialize;
use serde_json::{json, Value};

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn norm(t: &str) -> String {
    py_nfkc_upper(t.trim())
}

/// 比べ方（値・言葉）。
pub const OPS: [(&str, &str); 5] =
    [("prefix", "で始まる"), ("suffix", "で終わる"), ("contains", "を含む"), ("equals", "と同じ"), ("regex", "に当たる（正規表現）")];

pub fn op_word(op: &str) -> &'static str {
    OPS.iter().find(|x| x.0 == op).map_or("", |x| x.1)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Rule {
    pub op: String,
    pub value: String,
}

/// 直しているグループ。
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Draft {
    pub id: Option<i64>,
    pub rev: Value,
    pub name: String,
    /// まとめ方
    pub set: String,
    pub equipment: Vec<String>,
    pub rules: Vec<Rule>,
    /// ルールに当たるが除く設備
    pub except: Vec<String>,
    pub note: String,
}

fn rules_of(v: &Value) -> Vec<Rule> {
    arr(v).iter().map(|r| Rule { op: s(r, "op").into(), value: s(r, "value").into() }).collect()
}

impl Draft {
    pub fn of(g: &Value) -> Self {
        Draft {
            id: g["id"].as_i64(),
            rev: g["rev"].clone(),
            name: s(g, "name").into(),
            set: s(g, "set").into(),
            equipment: strs(&g["equipment"]),
            rules: rules_of(&g["rules"]),
            except: strs(&g["except"]),
            note: s(g, "note").into(),
        }
    }

    /// 値のあるルールだけ。
    fn real(&self) -> Vec<&Rule> {
        self.rules.iter().filter(|r| !r.value.trim().is_empty()).collect()
    }

    pub fn body(&self) -> Value {
        let rules = self.real();
        let except: &[String] = if rules.is_empty() { &[] } else { &self.except };
        let mut b =
            json!({"name": self.name, "set": self.set, "equipment": self.equipment, "rules": rules, "except": except, "note": self.note});
        if self.id.is_some() {
            b["base_rev"] = self.rev.clone();
        }
        b
    }

    pub fn same(&self, o: &Draft) -> bool {
        (&self.rules, &self.except, &self.set) == (&o.rules, &o.except, &o.set)
            && (self.id, &self.name, &self.equipment, &self.note) == (o.id, &o.name, &o.equipment, &o.note)
    }

    /// ルールに当たる設備か（並べた名前の順。除く設備も当たる）。
    fn ruled(&self, names: &[String]) -> Vec<bool> {
        let rules: Vec<_> = self.rules.iter().map(|r| (r.op.as_str(), r.value.as_str())).collect();
        lotscope_core::pivot::rules_pick(&rules, names.iter().map(String::as_str))
    }

    fn out(&self, name: &str) -> bool {
        self.except.iter().any(|x| norm(x) == norm(name))
    }

    /// グループに入る設備。
    pub fn members<'a>(&self, names: &'a [String]) -> Vec<&'a String> {
        let mine = |n: &str| self.equipment.iter().any(|x| norm(x) == norm(n));
        let hit = names.iter().zip(self.ruled(names));
        hit.filter(|(n, rule)| mine(n) || (*rule && !self.out(n))).map(|(n, _)| n).collect()
    }

    /// 札を押す: ルールで入る設備は除く ⇄ 戻す、ほかは選ぶ ⇄ 外す。
    pub fn tap(&mut self, name: &str) {
        let by = self.ruled(&[name.to_string()])[0] && !self.equipment.iter().any(|x| x == name);
        flip(if by { &mut self.except } else { &mut self.equipment }, name);
    }

    /// ルール 1 つにいま当てはまる設備の言葉（値が無ければ None）。
    pub fn hits(&self, i: usize, names: &[String]) -> Option<String> {
        let r = self.rules.get(i).filter(|r| !r.value.trim().is_empty())?;
        let one = Draft { rules: vec![r.clone()], except: self.except.clone(), ..Draft::default() };
        let v: Vec<&str> = one.members(names).into_iter().map(String::as_str).collect();
        Some(match v.len() {
            0 => "→ いま 0 設備（当たる設備がありません）".into(),
            n => format!("→ いま {n} 設備: {}", v.join("・")),
        })
    }

    /// 設備の段の言葉（大事な数・続き）。
    pub fn total(&self, names: &[String]) -> (String, String) {
        match self.members(names).len() {
            0 => ("設備を選ぶか、ルールを足してください".into(), String::new()),
            n => {
                let both = !self.rules.is_empty() && !self.equipment.is_empty();
                let out = names.iter().zip(self.ruled(names)).filter(|(n, rule)| *rule && self.out(n)).count();
                let mut more = Vec::new();
                more.extend(both.then(|| format!("ルールのほかに選んだ {}", self.equipment.len())));
                more.extend((out > 0).then(|| format!("ルールから除いた {out}")));
                let more = if more.is_empty() { String::new() } else { format!("（{}）", more.join("・")) };
                (format!("{n} 設備"), format!("を合算します{more}"))
            }
        }
    }

    pub fn saved(&self, names: &[String]) -> String {
        let n = self.real().len();
        let rules = if n > 0 { format!("・ルール {n}") } else { String::new() };
        format!("✓ 「{}」を保存しました（{} 設備{rules}）。このまとめ方を使うパネルにすぐ効きます", self.name, self.members(names).len())
    }
}

/// 設備の札。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Chip {
    pub name: String,
    pub on: bool,
    /// ルールに当たる
    pub rule: bool,
    /// ルールに当たるが除いている
    pub out: bool,
    pub tip: String,
}

/// 探す字に当たる設備の札。
pub fn chips(d: &Value, g: &Draft, names: &[String], find: &str) -> Vec<Chip> {
    let q = norm(find);
    let seen = |n: &str| {
        let Some(x) = arr(&d["seen"]).iter().find(|x| x["name"] == n) else { return String::new() };
        let from = Some(strs(&x["from"]).join("・")).filter(|t| !t.is_empty()).unwrap_or("グループに書いてある名前".into());
        let n = x["n"].as_f64().filter(|n| *n > 0.).map(|n| format!("（{} 件）", super::fmt::num(n)));
        format!("{from}{}", n.unwrap_or_default())
    };
    let one = |(n, rule): (&String, bool)| {
        let out = rule && g.except.contains(n);
        let why = match (rule, out) {
            (false, _) => "",
            (_, true) => "・ルールに当たるが除いています（押すと入れる）",
            _ => "・ルールで入っています（押すと除く）",
        };
        Chip { name: n.clone(), on: g.equipment.contains(n) || (rule && !out), rule, out, tip: format!("{}{why}", seen(n)) }
    };
    names.iter().zip(g.ruled(names)).filter(|(n, _)| q.is_empty() || norm(n).contains(&q)).map(one).collect()
}

/// 左の一覧: まとめ方と、その中のグループ（番号・名前・添え書き・ルールで入る台数）。
pub type Lines = Vec<(String, Vec<(i64, String, String, Option<usize>)>)>;

pub fn lines(d: &Value) -> Lines {
    let one = |g: &Value| {
        let rules = rules_of(&g["rules"]);
        let words = strs(&g["equipment"]).into_iter().chain(rules.iter().map(|r| format!("「{}」{}", r.value, op_word(&r.op))));
        let n = (!rules.is_empty()).then(|| arr(&g["matched"]).len());
        (g["id"].as_i64().unwrap_or(0), s(g, "name").to_string(), words.collect::<Vec<_>>().join("・"), n)
    };
    arr(&d["sets"]).iter().map(|x| (s(x, "name").to_string(), arr(&x["groups"]).iter().map(one).collect())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<String> {
        ["L-1", "L-2", "CR1", "cr2", "ANF"].map(String::from).to_vec()
    }

    fn rule(op: &str, v: &str) -> Rule {
        Rule { op: op.into(), value: v.into() }
    }

    /// 入る設備は、選んだ設備と、ルールに当たる設備から除く設備を引いた物。全角・小文字の違いは見ない。
    #[test]
    fn members_are_chosen_or_ruled() {
        let g =
            Draft { equipment: vec!["ANF".into()], rules: vec![rule("prefix", "ｃｒ")], except: vec!["CR1".into()], ..Draft::default() };
        assert_eq!(g.members(&names()), ["cr2", "ANF"]);
        // 空のルールは、何にも当たらない
        let g = Draft { rules: vec![rule("contains", " ")], ..Draft::default() };
        assert!(g.members(&names()).is_empty() && g.hits(0, &names()).is_none());
    }

    /// ルールで入る設備の札は「除く」、ほかの札は「選ぶ」になる。
    #[test]
    fn a_tap_on_a_ruled_chip_excludes_it() {
        let mut g = Draft { rules: vec![rule("prefix", "L-")], ..Draft::default() };
        g.tap("L-1");
        g.tap("ANF");
        assert_eq!((g.except.clone(), g.equipment.clone()), (vec!["L-1".to_string()], vec!["ANF".to_string()]));
        let c = chips(&json!({"seen": []}), &g, &names(), "");
        assert!(!c[0].on && c[0].out && c[1].on && c[1].rule && c[4].on && !c[4].rule);
        assert_eq!(g.total(&names()).1, "を合算します（ルールのほかに選んだ 1・ルールから除いた 1）");
        g.tap("L-1");
        assert!(g.except.is_empty());
    }

    /// ルールの行は、いま当てはまる設備を言う。
    #[test]
    fn a_rule_says_what_it_hits() {
        let g = Draft { rules: vec![rule("prefix", "L-"), rule("equals", "無い"), rule("regex", "(")], ..Draft::default() };
        assert_eq!(g.hits(0, &names()).unwrap(), "→ いま 2 設備: L-1・L-2");
        assert!(g.hits(1, &names()).unwrap().contains("当たる設備がありません") && g.hits(2, &names()).unwrap().contains("いま 0"));
        assert_eq!(g.total(&names()), ("2 設備".into(), "を合算します".into()));
    }

    /// 値の無いルールは送らず、ルールが無ければ除く設備も送らない。
    #[test]
    fn empty_rules_are_not_sent() {
        let mut g = Draft { id: Some(2), rev: json!(4), rules: vec![rule("prefix", "")], except: vec!["L-1".into()], ..Draft::default() };
        let b = g.body();
        assert_eq!((&b["rules"], &b["except"], &b["base_rev"]), (&json!([]), &json!([]), &json!(4)));
        g.rules[0].value = "L-".into();
        assert_eq!(g.body()["except"], json!(["L-1"]));
        assert!(g.saved(&names()).contains("（1 設備・ルール 1）"));
    }

    /// 一覧の添え書きは、設備とルールを続けて言い、台数はルールのあるグループだけに出す。
    #[test]
    fn a_line_lists_equipment_and_rules() {
        let g = json!({"id": 1, "name": "L", "equipment": ["ANF"], "rules": [{"op": "prefix", "value": "L-"}], "matched": ["ANF", "L-1"]});
        let p = json!({"id": 2, "name": "P", "equipment": ["CR1"]});
        let v = lines(&json!({"sets": [{"name": "ライン別", "groups": [g, p]}]}));
        assert_eq!(v[0].1[0], (1, "L".into(), "ANF・「L-」で始まる".into(), Some(2)));
        assert_eq!(v[0].1[1].3, None);
    }
}
