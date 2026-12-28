//! 一覧の計算列（表に無い列を式で作る・元の列の値を式で作り替える）。
//!
//! 式の計算は窓の答えの係と同じ `lotscope_core::formula`。届いた行に、計算列の値と作り替えた値を書き足しておき、
//! 表・カード・Excel・幅の測りは、どれも元の列と同じ道（`row[列]`）で読む。作り替える前の値は `BEFORE` の下に取っておく。

use lotscope_core::formula::{js_num_text, text_of, Calc, CalcColumns, Tables, V};
use serde_json::{json, Value};

use super::list::Layout;
use super::rules::{Hit, Rule, SELF};
use std::collections::HashMap;

/// 作り替える前の値を取っておく鍵（列の名前に使えない字）。
const BEFORE: &str = "\u{0}before";
/// 読み替えルールの答え（列 → [出す字か null, 色]）を書いておく鍵。
const SEEN: &str = "\u{0}seen";

/// 値を数えるときに、サーバーへ尋ねられる元の列の数（値の組で尋ねる）と、渡せる値の組の数。
const USES: usize = 4;
const TUPLES: usize = 1000;

/// 式を持つ列 1 つ。
struct Fx {
    col: String,
    /// 元のデータの列の値を作り替える
    over: bool,
    deps: Vec<String>,
}

/// この表の計算列。
#[derive(Default)]
pub struct Made {
    /// 元にした、列・式・表示名（同じなら作り直さない）
    key: Value,
    set: Option<CalcColumns>,
    fx: Vec<Fx>,
    tables: Tables,
    /// 読み替えルールの覚えと、列に付いたルール
    book: Value,
    rules: Vec<(String, Rule)>,
    /// 読み替えルールが見る書式と、表示名 → 列
    layout: Option<Layout>,
    named: HashMap<String, String>,
}

/// 読み替えルールが決めた、出す字（ルールが決めていなければ None）。
pub fn seen<'a>(row: &'a Value, c: &str) -> Option<&'a str> {
    row.get(SEEN)?.get(c)?.get(0)?.as_str()
}

/// 読み替えルールの色（ok・ng・warn・muted。無ければ空）。
pub fn color<'a>(row: &'a Value, c: &str) -> &'a str {
    row.get(SEEN).and_then(|s| s.get(c)?.get(1)?.as_str()).unwrap_or("")
}

fn value_of(v: &Value) -> V {
    match v {
        Value::Null => V::Null,
        Value::Number(n) => n.as_f64().map_or(V::Null, V::Num),
        Value::String(s) => V::text(s),
        v => V::text(&v.to_string()),
    }
}

/// 式の答え → 見せる字。数の小数の誤差は有効 12 桁で丸めて見せない（3.7053000000000003 → 3.7053）。
fn text_from(v: &V) -> String {
    match v {
        V::Num(n) if n.is_finite() && n.fract() != 0. => js_num_text(format!("{n:.11e}").parse().unwrap_or(*n)),
        v => String::from_utf16_lossy(&text_of(v)),
    }
}

/// 覚えの式のうち、中身のある物（[この列] は、その列の名に替える）。
fn formulas(l: &Layout, source: &[String]) -> Vec<(String, String)> {
    let all = l.value()["formulas"].as_object().into_iter().flatten();
    let one = |(c, f): (&String, &Value)| {
        let f = f.as_str().filter(|f| !f.trim().is_empty())?;
        Some((c.clone(), if source.contains(c) { f.replace(SELF, &format!("[{c}]")) } else { f.to_string() }))
    };
    all.filter_map(one).collect()
}

impl Made {
    fn key_of(l: &Layout, source: &[String]) -> Value {
        json!([source, l.value()["formulas"], l.value()["names"]])
    }

    /// 列に付いている読み替えルール（列・ルールの中身）と、比べる値に効く書式。
    fn rules_key(&self, l: &Layout) -> Value {
        let on = l.value()["rules"].as_object().into_iter().flatten();
        let on: Vec<_> = on.filter_map(|(c, n)| Some((c, self.book.get(n.as_str()?).filter(|b| b["rows"].is_array())?))).collect();
        let shown = on.iter().any(|(_, b)| b["self"] == "shown");
        if on.is_empty() {
            Value::Null
        } else {
            json!([on, if shown { l.value()["formats"].clone() } else { Value::Null }])
        }
    }

    /// 読み替えルールの覚え（名前 → {rows, self}）が届いた・替わった。
    pub fn use_rules(&mut self, book: Value) {
        self.book = book;
    }

    /// 列か式か表示名が替わっていたら作り直す。替わったら true（読んである行に書き直す）。
    pub fn renew(&mut self, l: &Layout, source: &[String]) -> bool {
        let key = json!([Self::key_of(l, source), self.rules_key(l)]);
        if key == self.key {
            return false;
        }
        self.key = key;
        self.build(l, source);
        true
    }

    /// 同じ計算をもう 1 つ（書き出しの間に、画面の式が替わっても混ざらないように）。
    pub fn again(&self, l: &Layout, source: &[String]) -> Self {
        let mut m = Self { tables: self.tables.clone(), book: self.book.clone(), ..Self::default() };
        m.renew(l, source);
        m
    }

    /// 式のある列か（元の列の値を作り替えていれば true・表に無い列なら false）。
    pub fn over(&self, c: &str) -> Option<bool> {
        self.fx.iter().find(|f| f.col == c).map(|f| f.over)
    }

    /// 変換表が届いた・替わった。
    pub fn use_tables(&mut self, tables: Tables) {
        self.tables = tables;
    }

    fn build(&mut self, l: &Layout, source: &[String]) {
        let names = l.value()["names"].as_object().into_iter().flatten();
        let names: Vec<(String, String)> = names.filter_map(|(c, n)| Some((c.clone(), n.as_str()?.to_string()))).collect();
        self.named = names.iter().map(|(c, n)| (n.clone(), c.clone())).collect();
        let on = l.value()["rules"].as_object().into_iter().flatten();
        self.rules = on.filter_map(|(c, n)| Some((c.clone(), Rule::new(self.book.get(n.as_str()?)?)))).collect();
        self.layout = (!self.rules.is_empty()).then(|| l.clone());
        let formulas = formulas(l, source);
        let cols: Vec<String> = formulas.iter().map(|(c, _)| c.clone()).collect();
        let set = CalcColumns::new(&Calc { formulas, names, equips: Vec::new() }, source);
        let one = |col: String| Fx { over: source.contains(&col), deps: set.raw_deps(&col), col };
        self.fx = cols.into_iter().map(one).collect();
        self.set = Some(set);
    }

    /// 元の列と、式で作った列（作った順に後ろへ）。式がまだ空の列も、列としてはある。
    pub fn columns(l: &Layout, source: &[String]) -> Vec<String> {
        let made = l.value()["formulas"].as_object().into_iter().flat_map(serde_json::Map::keys);
        source.iter().chain(made.filter(|c| !source.contains(c))).cloned().collect()
    }

    /// 1 行に、式の答えを書き足す（前に書いた分は、元の値に戻してから）。
    pub fn fill(&self, row: &mut Value) {
        self.count(row);
        self.read(row);
    }

    /// 読み替えルールに当たった列の、出す字と色を書き足す。式の答えが出てから。
    fn read(&self, row: &mut Value) {
        let mut seen = serde_json::Map::new();
        for (c, r) in &self.rules {
            let Some(l) = &self.layout else { continue };
            if let Some(Hit { text, color, .. }) = self.hit(l, c, r, false, row) {
                seen.insert(c.clone(), json!([Some(text).filter(|t| !t.is_empty()), color]));
            }
        }
        if let Some(m) = row.as_object_mut() {
            m.remove(SEEN);
            if !seen.is_empty() {
                m.insert(SEEN.into(), seen.into());
            }
        }
    }

    /// 行 row の列 c に、ルール r のどの行が当たるか。none は、c に元の値が無い（値そのものをルールで作る）。
    pub fn hit(&self, l: &Layout, c: &str, r: &Rule, none: bool, row: &Value) -> Option<Hit> {
        let look = |k: &str| {
            let own = format!("[{k}]") == SELF;
            let k = if own { c } else { k };
            let k = if row.get(k).is_some() { k } else { self.named.get(k).map_or(k, String::as_str) };
            match r.shown {
                _ if none && k == c => V::Null,
                true => V::text(&l.formatted_text(row, k)),
                false => value_of(&row[k]),
            }
        };
        r.hit(&look, &self.tables)
    }

    fn count(&self, row: &mut Value) {
        let Some(m) = row.as_object_mut() else { return };
        if let Some(Value::Object(old)) = m.remove(BEFORE) {
            for (c, v) in old {
                match v {
                    Value::Array(mut a) => drop(m.insert(c, a.pop().unwrap_or(Value::Null))),
                    _ => drop(m.remove(&c)),
                }
            }
        }
        let Some(set) = self.set.as_ref().filter(|_| !self.fx.is_empty()) else { return };
        let answers: Vec<String> = self.fx.iter().map(|f| self.answer(set, f, &|c| m.get(c).map_or(V::Null, value_of))).collect();
        let mut before = serde_json::Map::new();
        for (f, t) in self.fx.iter().zip(answers) {
            let was = m.insert(f.col.clone(), t.into());
            // 元の値は [値]、元のデータに無い列は null（戻すときに列ごと消す）
            before.insert(f.col.clone(), was.filter(|_| f.over).map_or(Value::Null, |v| json!([v])));
        }
        m.insert(BEFORE.into(), before.into());
    }

    fn answer(&self, set: &CalcColumns, f: &Fx, get: &dyn Fn(&str) -> V) -> String {
        let vals: Vec<V> = f.deps.iter().map(|c| get(c)).collect();
        text_from(&set.value(&f.col, &f.deps, &vals, &self.tables))
    }

    /// 計算列 c の値を数える問い合わせ（使う元の列の並びの字）。数えられない式は、その訳。
    pub fn ask(&self, c: &str) -> Result<String, String> {
        match self.uses(c) {
            None => Err("式がまだ無いか、式に誤りがあるため、値を数えられません".into()),
            Some([]) => Err("式が元の列を使っていないため、値で選べません".into()),
            Some(u) if u.len() > USES => Err(format!("式が元の列を {} 列使っています。値で選べるのは {USES} 列までです", u.len())),
            Some(u) => Ok(json!(u).to_string()),
        }
    }

    /// 元の列の値の組の答え → 一覧に出る字ごとの件数と、その字になる組。
    pub fn combos(&self, l: &Layout, c: &str, d: &Value) -> Combos {
        let uses = self.uses(c).unwrap_or_default().to_vec();
        let fx = self.fx.iter().find(|f| f.col == c);
        let mut out = Combos { uses, cut: d["truncated"] == true, ..Combos::default() };
        let mut at: HashMap<String, usize> = HashMap::new();
        for x in d["combos"].as_array().into_iter().flatten() {
            let (Some(set), Some(fx)) = (&self.set, fx) else { break };
            let get = |k: &str| out.uses.iter().position(|u| u == k).map_or(V::Null, |i| value_of(&x["values"][i]));
            let t = super::colfmt::apply(l.format(c), &self.answer(set, fx, &get)).trim().to_string();
            let i = *at.entry(t.clone()).or_insert_with(|| {
                out.vals.push(Combo { value: t, ..Combo::default() });
                out.vals.len() - 1
            });
            let v = &mut out.vals[i];
            v.count += x["count"].as_i64().unwrap_or(0);
            v.all += x["all"].as_i64().unwrap_or(0);
            v.sets.push(x["values"].clone());
        }
        // 数は数の順・字は字の順。空欄は最後
        let key = |v: &str| v.replace(',', "").parse::<f64>().ok().filter(|n| n.is_finite());
        out.vals.sort_by(|a, b| {
            let (x, y) = (key(&a.value), key(&b.value));
            let nums = match (x, y) {
                (Some(x), Some(y)) => x.total_cmp(&y),
                _ => y.is_some().cmp(&x.is_some()),
            };
            a.value.is_empty().cmp(&b.value.is_empty()).then(nums).then_with(|| a.value.cmp(&b.value))
        });
        out
    }

    /// 計算列 c が使う元の列（読めない式・表に無い列を使う式は None）。
    pub fn uses(&self, c: &str) -> Option<&[String]> {
        let set = self.set.as_ref()?;
        self.fx.iter().find(|f| f.col == c && !set.broken(c)).map(|f| f.deps.as_slice())
    }
}

/// 計算列の値 1 つ（一覧に出る字・件数・外したときの件数・その字になる元の値の組）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Combo {
    pub value: String,
    pub count: i64,
    pub all: i64,
    sets: Vec<Value>,
}

/// 計算列の値の並び。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Combos {
    uses: Vec<String>,
    pub vals: Vec<Combo>,
    /// 組が多すぎて切った
    pub cut: bool,
}

impl Combos {
    /// まだ読めていない（読めなかった）。
    pub fn wait(&self) -> bool {
        self.uses.is_empty()
    }

    /// 選んだ値の行だけにする条件（サーバーは、元の列の値の組で絞る）。
    pub fn filter(&self, column: &str, picked: &[String]) -> Value {
        let sets = picked.iter().filter_map(|p| self.vals.iter().find(|v| v.value == *p)).flat_map(|v| &v.sets);
        let sets: Vec<&Value> = sets.take(TUPLES).collect();
        json!({"column": column, "op": "tuple_in", "columns": self.uses, "value": json!(sets).to_string(), "names": picked})
    }
}

/// マスタの変換表の答え → 式が引く表。
pub fn tables(d: &Value) -> Tables {
    let all = d["items"].as_array().into_iter().flatten().filter_map(|x| Some((x["name"].as_str()?.to_string(), x.clone())));
    Tables::from_text(&Value::Object(all.collect()).to_string())
}

/// 作り替える前の値（作り替えていなければ、いまの値）。
pub fn before<'a>(row: &'a Value, c: &str) -> &'a Value {
    match row[BEFORE].get(c) {
        Some(Value::Array(a)) => a.first().unwrap_or(&Value::Null),
        _ => &row[c],
    }
}

/// サーバーに計算させる式（並べ替えのキーに計算列があるときに添える）。その式が読む式の列を 1 段足す。
pub fn asked(l: &Layout, source: &[String], wanted: &[&str]) -> Option<Value> {
    let all = formulas(l, source);
    let find = |c: &str| all.iter().find(|(k, _)| k == c);
    let names = l.value()["names"].as_object();
    let real = |n: &str| names.into_iter().flatten().find(|(_, v)| v.as_str() == Some(n)).map_or(n.to_string(), |(c, _)| c.clone());
    let mut out = serde_json::Map::new();
    for (c, f) in wanted.iter().filter(|c| !source.iter().any(|s| s == *c)).filter_map(|c| find(c)) {
        out.insert(c.clone(), f.as_str().into());
        for d in lotscope_core::formula::check(f).unwrap_or_default() {
            if let Some((k, f)) = find(&real(&d)) {
                out.entry(k.clone()).or_insert_with(|| f.as_str().into());
            }
        }
    }
    let names = json!(names.cloned().unwrap_or_default());
    (!out.is_empty()).then(|| json!({"formulas": out, "names": names}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cols(t: &str) -> Vec<String> {
        t.split(' ').map(str::to_string).collect()
    }

    fn made(l: &Layout, source: &str) -> Made {
        let mut m = Made::default();
        assert!(m.renew(l, &cols(source)));
        assert!(!m.renew(l, &cols(source)), "同じ物なら作り直さない");
        m
    }

    #[test]
    fn made_columns_answer_like_the_window() {
        let l = Layout::from_value(json!({"names": {"重量": "重さ"},
            "formulas": {"計": "[重さ] * 1.1 + [板厚]", "倍": "[計] * 2", "空": "", "誤り": "[重量", "板厚": "[この列] + 1"}}));
        let source = cols("重量 板厚");
        assert_eq!(Made::columns(&l, &source)[..2], source[..], "元の列が先");
        let m = made(&l, "重量 板厚");
        let mut row = json!({"重量": "3", "板厚": 2});
        m.fill(&mut row);
        assert_eq!(
            (&row["計"], &row["板厚"], &row["誤り"]),
            (&json!("6.3"), &json!("3"), &json!("")),
            "表示名でも引け、作り替えた後の値を見る"
        );
        assert_eq!(row["空"], Value::Null, "式の無い列は値が無い");
        assert_eq!((before(&row, "板厚"), before(&row, "重量")), (&json!(2), &json!("3")));
        let first = row.clone();
        m.fill(&mut row);
        assert_eq!(row, first, "2 度書いても、作り替えを重ねない");
        Made::default().fill(&mut row);
        assert_eq!(row, json!({"重量": "3", "板厚": 2}), "式が無くなれば元の行に戻る");
        assert_eq!((m.uses("計"), m.uses("誤り")), (Some(&source[..]), None));
    }

    /// 読み替えルールは、式の答えに付き、出す字と色を決める。ルールを替えると、元の字に戻る
    #[test]
    fn rules_decide_what_the_list_shows() {
        let num = |v: &str| json!({"kind": "value", "value": v});
        let row = |side: Value, v: &str, text: &str, color: &str| json!({"conditions": [{"left": side, "op": "ge", "right": num(v)}], "text": text, "color": color});
        let me = || json!({"kind": "self"});
        let book = json!({"重さ": {"rows": [row(me(), "6", "重い", "ng"), row(json!({"kind": "column", "column": "おもさ"}), "2", "", "ok")]},
            "見た目": {"self": "shown", "rows": [row(me(), "2.2", "多", "")]}});
        let l = Layout::from_value(json!({"names": {"重量": "おもさ"}, "formulas": {"倍": "[重量] * 2"},
            "rules": {"倍": "重さ", "重量": "見た目", "板厚": "無いルール"}, "formats": {"重量": {"kind": "number", "decimals": 0}}}));
        let mut m = Made::default();
        m.use_rules(book);
        assert!(m.renew(&l, &cols("重量 板厚")));
        let rows = [3., 2.4, 1.].map(|w| {
            let mut r = json!({"重量": w, "板厚": 9});
            m.fill(&mut r);
            [l.shown(&r, "倍"), color(&r, "倍").into(), l.shown(&r, "重量"), l.shown(&r, "板厚")]
        });
        assert_eq!(rows[0], ["重い", "ng", "多", "9"]);
        assert_eq!(rows[1], ["4.8", "ok", "2", "9"], "出す字が空なら元の値のまま、色だけ付く。表示の値は 2 なので当たらない");
        assert_eq!(rows[2], ["2", "", "1", "9"]);
        let mut r = json!({"重量": 3});
        m.fill(&mut r);
        m.use_rules(json!({}));
        assert!(m.renew(&l, &cols("重量 板厚")), "ルールの中身が替わったら作り直す");
        m.fill(&mut r);
        assert_eq!((l.shown(&r, "倍"), color(&r, "倍")), ("6".into(), ""));
    }

    #[test]
    fn made_values_are_counted_by_what_the_list_shows() {
        let l = Layout::from_value(
            json!({"formulas": {"区": "if([板厚] >= 3, '厚', '')", "無": "1", "多": "[a]+[b]+[c]+[d]+[e]", "数": "[板厚] * 10"}}),
        );
        let m = made(&l, "板厚 a b c d e");
        assert_eq!(m.ask("区").as_deref(), Ok("[\"板厚\"]"));
        assert!(m.ask("無").is_err() && m.ask("多").is_err() && m.ask("知らない").is_err());
        let d = json!({"combos": [{"values": ["1"], "count": 5, "all": 9}, {"values": ["3"], "count": 2, "all": 2}, {"values": [4], "count": 1, "all": 3}]});
        let got = m.combos(&l, "区", &d);
        let seen: Vec<_> = got.vals.iter().map(|v| (v.value.as_str(), v.count, v.all)).collect();
        assert_eq!(seen, [("厚", 3, 5), ("", 5, 9)], "同じ字はまとめ、空欄は最後");
        let f = got.filter("区", &["厚".into()]);
        assert_eq!((&f["op"], &f["columns"], &f["value"]), (&json!("tuple_in"), &json!(["板厚"]), &json!("[[\"3\"],[4]]")));
        let nums = m.combos(&l, "数", &json!({"combos": [{"values": [10]}, {"values": [2]}, {"values": ["x"]}]}));
        assert_eq!(nums.vals.iter().map(|v| v.value.as_str()).collect::<Vec<_>>(), ["20", "100", ""], "数の順");
        let l = l.formatted("数", "kind", json!("number")).formatted("数", "decimals", json!(1));
        let nums = m.combos(&l, "数", &json!({"combos": [{"values": [2], "count": 1}]}));
        assert_eq!(nums.vals[0].value, "20.0", "候補の字は、書式を当てた一覧の字");
    }

    #[test]
    fn made_columns_ask_the_server_with_what_they_read() {
        let l = Layout::from_value(json!({"names": {"計": "合計"}, "formulas": {"計": "[重量]", "倍": "[合計] * 2", "別": "1"}}));
        let got = asked(&l, &cols("重量"), &["倍", "重量"]).unwrap();
        assert_eq!(got, json!({"formulas": {"倍": "[合計] * 2", "計": "[重量]"}, "names": {"計": "合計"}}));
        assert_eq!(asked(&l, &cols("重量"), &["重量"]), None);
    }
}
