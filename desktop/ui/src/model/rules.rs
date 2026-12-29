//! 読み替えルール（条件 → 出す字・色）と、同じ組み立てで作る列（段 G3-7c。今の画面の lotlist-rules.js）。
//!
//! 行は上から順に見て、最初に当てはまった行を使う。行の中の条件は「かつ」「または」でつなぎ、かつ が先に結ぶ。かっこは中を先に決める。
//! 条件の無い行は「どれにも当てはまらないとき」。覚えの形は今の画面と同じ JSON のまま持つ（知らない鍵も落とさない）。
//! 当たるかどうかは、ルールを同じ意味の式にして窓の式の係に聞く（画面の見え方と、並べ替え・絞り込みの数え方が分かれない）。

use lotscope_core::formula::{check, js_num_text, js_regex, regex_risk, text_of, Formula, Tables, V};
use serde_json::{json, Value};

use crate::theme::pal;

/// 式の中で「この列の値」を指す名。
pub const SELF: &str = "[この列]";
/// かっこの入れ子は 3 段まで（読み取れる深さ）。
pub const DEEP: usize = 3;

/// 比べ方（鍵・選びの字〈部品の文と同じ言葉〉・読み方の字）。
pub const OPS: [(&str, &str, &str); 14] = [
    ("eq", "と同じ", "＝"),
    ("ne", "と違う", "≠"),
    ("gt", "より大きい", "＞"),
    ("ge", "以上", "≧"),
    ("lt", "より小さい", "＜"),
    ("le", "以下", "≦"),
    ("between", "の範囲内", "が範囲内"),
    ("contains", "を含む", "を含む"),
    ("startsWith", "で始まる", "で始まる"),
    ("endsWith", "で終わる", "で終わる"),
    ("empty", "が空欄", "が空欄"),
    ("notEmpty", "が空欄でない", "が空欄でない"),
    ("regex", "に正規表現で一致", "が正規表現に一致"),
    ("formula", "が真（0 でない）", ""),
];

/// 色（鍵・名前）。
pub const COLORS: [(&str, &str); 5] = [("", "色なし"), ("ok", "良い"), ("ng", "悪い"), ("warn", "注意"), ("muted", "目立たせない")];

/// 覚えの鍵（名前 → {rows, self}。今の画面の localStorage と同じ）。
pub const KEY: &str = "tpa.lotlist.rules.v1";

/// 色の、セルの字の色・太さ・地。
pub fn tone(color: &str) -> Option<(u32, bool, Option<u32>)> {
    match color {
        "ok" => Some((pal::OK, true, None)),
        "ng" => Some((pal::DANGER, true, None)),
        "warn" => Some((pal::WARN_INK, true, Some(pal::AMBER_SOFT))),
        "muted" => Some((pal::QUIET, false, None)),
        _ => None,
    }
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// 覚えの値 → 字（無ければ空）。
fn word(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_f64().map_or(String::new(), js_num_text),
        v => v.to_string(),
    }
}

fn is(v: &Value, k: &str, want: &str) -> bool {
    v[k].as_str() == Some(want)
}

/// 「または」で区切ったまとまり（それぞれの中は かつ）。先頭のつなぎは見ない。
fn either(items: &[Value]) -> Vec<Vec<&Value>> {
    let mut out: Vec<Vec<&Value>> = Vec::new();
    for it in items {
        match out.last_mut() {
            Some(g) if !is(it, "join", "or") => g.push(it),
            _ => out.push(vec![it]),
        }
    }
    out
}

fn is_num(t: &str) -> bool {
    let t = t.strip_prefix('-').unwrap_or(t);
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    let (a, b) = t.split_once('.').map_or((t, None), |(a, b)| (a, Some(b)));
    digits(a) && (a == "0" || !a.starts_with('0')) && b.is_none_or(digits)
}

/// 行 → 同じ意味の式を組む係。
struct Writer<'a> {
    own: &'a str,
    notes: Vec<String>,
}

impl Writer<'_> {
    fn note(&mut self, t: String) {
        if !self.notes.contains(&t) {
            self.notes.push(t);
        }
    }

    fn fixed(&self, e: &str) -> String {
        format!("({})", e.replace(SELF, self.own))
    }

    /// 固定の値 → 式の字（text は、数に読めても字のまま比べる）。
    fn lit(&mut self, t: &str, text: bool) -> String {
        match () {
            _ if !text && is_num(t) => t.into(),
            _ if !t.contains('\'') => format!("'{t}'"),
            _ if !t.contains('"') => format!("\"{t}\""),
            _ => {
                self.note(format!("「{t}」は ' と \" を両方含むので式にできません（' を外しました）"));
                format!("'{}'", t.replace('\'', ""))
            }
        }
    }

    fn side(&mut self, sd: &Value, text: bool) -> String {
        match sd["kind"].as_str() {
            _ if sd.is_null() => "''".into(),
            Some("self") => self.own.into(),
            Some("column") => format!("[{}]", word(&sd["column"])),
            Some("calc") => {
                let (src, e) = (word(&sd["expr"]), self.fixed(&word(&sd["expr"])));
                if check(&e).is_ok() {
                    return e;
                }
                self.note(format!("式「{src}」は読めないので、空欄として比べます（版 3.123.0。前は式全体が読めなくなった）"));
                "''".into()
            }
            _ => self.lit(&word(&sd["value"]), text),
        }
    }

    fn cond(&mut self, c: &Value) -> String {
        let l = self.side(&c["left"], false);
        let op = c["op"].as_str().unwrap_or("");
        match op {
            "formula" => l,
            "empty" => format!("trim({l}) = ''"),
            "notEmpty" => format!("trim({l}) <> ''"),
            "eq" | "ne" | "gt" | "ge" | "lt" | "le" => {
                let sign = [("eq", "="), ("ne", "<>"), ("gt", ">"), ("ge", ">="), ("lt", "<"), ("le", "<=")];
                let sign = sign.iter().find(|s| s.0 == op).map_or("=", |s| s.1);
                format!("cmp({l}, {}) {sign} 0", self.side(&c["right"], true))
            }
            "between" => {
                let (a, b) = (self.side(&c["right"], true), self.side(&c["right2"], true));
                format!("(cmp({l}, {a}) >= 0 and cmp({l}, {b}) <= 0)")
            }
            "contains" | "startsWith" | "endsWith" | "regex" => {
                let func = if op == "regex" { "match".into() } else { op.to_lowercase() };
                if !is(&c["right"], "kind", "value") {
                    let r = self.side(&c["right"], true);
                    return if op == "regex" { format!("{func}({l}, {r})") } else { format!("(len({r}) > 0 and {func}({l}, {r}))") };
                }
                let v = word(&c["right"]["value"]);
                if v.is_empty() && op != "regex" {
                    return "0".into();
                }
                if op == "regex" {
                    let units: Vec<u16> = v.encode_utf16().collect();
                    if let Some(why) = regex_risk(&units) {
                        self.note(format!("正規表現「{v}」: {why}。この条件は「当たらない」にしました"));
                        return "0".into();
                    }
                    if js_regex(&units).is_err() {
                        self.note(format!("正規表現「{v}」は読めないので、この条件は「当たらない」にしました"));
                        return "0".into();
                    }
                }
                format!("{func}({l}, {})", self.side(&c["right"], true))
            }
            _ => {
                self.note(format!("知らない比べ方（{op}）は式にできません"));
                "0".into()
            }
        }
    }

    fn logic(&mut self, items: &[Value]) -> String {
        let mut any = Vec::new();
        for g in either(items) {
            let mut all = Vec::new();
            for it in g {
                all.push(match it["items"].as_array() {
                    Some(x) if x.is_empty() => "(1)".into(),
                    Some(x) => format!("({})", self.logic(x)),
                    None => self.cond(it),
                });
            }
            any.push(all.join(" and "));
        }
        match any.len() {
            1 => any.remove(0),
            _ => any.iter().map(|g| format!("({g})")).collect::<Vec<_>>().join(" or "),
        }
    }

    /// 行の出す値（空欄は、この列の値のまま）。
    fn out(&mut self, r: &Value) -> String {
        let t = word(&r["text"]);
        if let Some(e) = t.strip_prefix('=').filter(|_| r["text"].is_string()) {
            let e = self.fixed(e);
            if check(&e).is_ok() {
                return e;
            }
            self.note(format!("出す値の式「{t}」は読めないので、その行の値は空欄にしました"));
            return "''".into();
        }
        if t.is_empty() {
            self.own.into()
        } else {
            self.lit(&t, false)
        }
    }
}

/// 上から順の if の入れ子。out は行ごとの答え、other はどれにも当たらないときの答え。
fn nest(w: &mut Writer, rows: &[Value], out: impl Fn(&mut Writer, usize, &Value) -> String, other: String) -> String {
    let (mut tail, mut body) = (other, Vec::new());
    for (i, r) in rows.iter().enumerate() {
        let conds = list(&r["conditions"]);
        if conds.is_empty() {
            tail = out(w, i, r);
            break;
        }
        body.push((w.logic(conds), out(w, i, r)));
    }
    body.into_iter().rev().fold(tail, |rest, (c, v)| format!("if({c}, {v}, {rest})"))
}

/// ルールと同じ意味の式と、式にできなかった所の知らせ。own は式の中の「この列の値」（作った列は '' … 元の値が無い）。
pub fn formula(rows: &[Value], own: &str) -> (String, Vec<String>) {
    let mut w = Writer { own, notes: Vec::new() };
    let color = |w: &mut Writer, r: &Value| {
        if r["color"].as_str().is_some_and(|c| !c.is_empty()) {
            w.note("色（●良い・悪い…）は式にできません。色が要るなら、式の列にも同じルールを付けてください".into());
        }
    };
    let e = nest(
        &mut w,
        rows,
        |w, _, r| {
            color(w, r);
            w.out(r)
        },
        own.into(),
    );
    (e, w.notes)
}

/// どの行に当たるかを決める物（ルールを 1 度だけ読み解いておく）。
pub struct Rule {
    rows: Vec<Value>,
    /// 当たった行の番号（1 から。当たらなければ 0）を答える式
    which: Option<Formula>,
    outs: Vec<Option<Formula>>,
    /// 比べるのは表示の値（値を整えた後）か、元のデータか
    pub shown: bool,
}

/// 当たった行の、出す字（空欄は「元の値のまま」）と色。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hit {
    pub row: usize,
    pub text: String,
    pub color: &'static str,
}

impl Rule {
    /// body は覚えの形 {rows, self}。式の中の「この列の値」は [この列] のまま、尋ねる側（lookup）が答える。
    pub fn new(body: &Value) -> Self {
        let rows = list(&body["rows"]).to_vec();
        let mut w = Writer { own: SELF, notes: Vec::new() };
        let which = nest(&mut w, &rows, |_, i, _| (i + 1).to_string(), "0".into());
        let out = |r: &Value| Formula::compile(r["text"].as_str()?.strip_prefix('=')?).ok();
        Self { which: Formula::compile(&which).ok(), outs: rows.iter().map(out).collect(), shown: is(body, "self", "shown"), rows }
    }

    pub fn hit(&self, lookup: &dyn Fn(&str) -> V, tables: &Tables) -> Option<Hit> {
        let V::Num(n) = self.which.as_ref()?.run(lookup, tables) else { return None };
        let row = (n as usize).checked_sub(1)?;
        let (r, say) = (self.rows.get(row)?, |v: &V| String::from_utf16_lossy(&text_of(v)));
        let t = word(&r["text"]);
        let text = if t.starts_with('=') { self.outs[row].as_ref().map_or(String::new(), |f| say(&f.run(lookup, tables))) } else { t };
        let color = COLORS.iter().map(|c| c.0).find(|c| is(r, "color", c)).unwrap_or("");
        Some(Hit { row, text, color })
    }
}

/// 読み方（ことばで 1 行）。かっこは（ ）、かつ が先に結ぶ所は［ ］で示す（かつ と または が混ざるときだけ）。
pub fn read(items: &[Value], label: &dyn Fn(&str) -> String, own: &str) -> String {
    let side = |sd: &Value| match sd["kind"].as_str() {
        _ if sd.is_null() => String::new(),
        Some("self") => own.to_string(),
        Some("column") => label(&word(&sd["column"])),
        Some("calc") => format!("式〔{}〕", word(&sd["expr"]).chars().take(24).collect::<String>()),
        _ if word(&sd["value"]).is_empty() => "（空欄）".into(),
        _ => format!("「{}」", word(&sd["value"])),
    };
    let one = |c: &Value| {
        let (l, op) = (side(&c["left"]), c["op"].as_str().unwrap_or(""));
        let w = OPS.iter().find(|o| o.0 == op).map_or(op, |o| o.2);
        match op {
            "formula" => format!("{l} が真"),
            "empty" | "notEmpty" => format!("{l} {w}"),
            "between" => format!("{l} が {}〜{}", side(&c["right"]), side(&c["right2"])),
            "eq" | "ne" | "gt" | "ge" | "lt" | "le" => format!("{l} {w} {}", side(&c["right"])),
            _ => format!("{l} が {} {w}", side(&c["right"])),
        }
    };
    let groups = either(items);
    let mixed = groups.len() > 1 && groups.iter().any(|g| g.len() > 1);
    let say = |g: &Vec<&Value>| {
        let all = g.iter().map(|it| it["items"].as_array().map_or_else(|| one(it), |x| format!("（{}）", read(x, label, own))));
        let t = all.collect::<Vec<_>>().join(" かつ ");
        if mixed && g.len() > 1 {
            format!("［{t}］")
        } else {
            t
        }
    };
    groups.iter().map(say).collect::<Vec<_>>().join(" または ")
}

/// 行 i に来ない訳（上に「どれにも当てはまらないとき」がある）。
pub fn dead(rows: &[Value], i: usize) -> bool {
    rows.iter().take(i).any(|r| list(&r["conditions"]).is_empty())
}

/* ---- 直す ---- */

/// 条件の場所: 行・その中の位置・かっこの中の位置…
pub type Path = Vec<usize>;

/// 新しい条件（left は始まりの左辺）。
pub fn blank(join: &str, left: &Value) -> Value {
    json!({"join": join, "left": left, "op": "eq", "right": {"kind": "value", "value": ""}})
}

/// 場所の入っている並びと、その中の位置。
fn at<'a>(rows: &'a mut [Value], p: &[usize]) -> Option<(&'a mut Vec<Value>, usize)> {
    let (i, rest) = (p.last()?, p.get(1..p.len() - 1)?);
    let mut l = rows.get_mut(*p.first()?)?.get_mut("conditions")?.as_array_mut()?;
    for k in rest {
        l = l.get_mut(*k)?.get_mut("items")?.as_array_mut()?;
    }
    (*i < l.len()).then_some((l, *i))
}

pub fn item<'a>(rows: &'a mut [Value], p: &[usize]) -> Option<&'a mut Value> {
    at(rows, p).map(|(l, i)| &mut l[i])
}

/// 足す（行か、かっこの中の終わりへ）。
pub fn add(rows: &mut [Value], p: &[usize], new: Value) {
    let l = match p {
        [r] => rows.get_mut(*r).and_then(|r| r.get_mut("conditions")),
        p => item(rows, p).and_then(|g| g.get_mut("items")),
    };
    if let Some(l) = l.and_then(Value::as_array_mut) {
        l.push(new);
    }
}

/// 中が空になったかっこを消す。
fn prune(l: &mut Vec<Value>) {
    l.retain_mut(|it| match it.get_mut("items").and_then(Value::as_array_mut) {
        Some(x) => {
            prune(x);
            !x.is_empty()
        }
        None => true,
    });
}

/// 条件・かっこを消す（空になったかっこも）。
pub fn remove(rows: &mut [Value], p: &[usize]) {
    if let Some((l, i)) = at(rows, p) {
        l.remove(i);
    }
    if let Some(l) = p.first().and_then(|r| rows.get_mut(*r)).and_then(|r| r["conditions"].as_array_mut()) {
        prune(l);
    }
}

/// 条件をかっこでくくる（つなぎは、かっこが引き継ぐ）。
pub fn wrap(rows: &mut [Value], p: &[usize]) {
    if let Some(it) = item(rows, p) {
        let join = std::mem::replace(&mut it["join"], "and".into());
        *it = json!({"join": if join == "or" { "or" } else { "and" }, "items": [it.take()]});
    }
}

/// かっこを外す（中の先頭が、かっこのつなぎを引き継ぐ）。
pub fn unwrap(rows: &mut [Value], p: &[usize]) {
    let Some((l, i)) = at(rows, p) else { return };
    let mut g = l.remove(i);
    let mut inner = g["items"].as_array_mut().map(std::mem::take).unwrap_or_default();
    if let Some(x) = inner.first_mut() {
        x["join"] = if is(&g, "join", "or") { "or" } else { "and" }.into();
    }
    l.splice(i..i, inner);
}

/// 比べ方を替える（要らなくなった右辺は落とし、要る右辺を足す）。
pub fn set_op(c: &mut Value, op: &str) {
    c["op"] = op.into();
    let Some(m) = c.as_object_mut() else { return };
    let empty = || json!({"kind": "value", "value": ""});
    if matches!(op, "empty" | "notEmpty" | "formula") {
        m.remove("right");
    } else {
        m.entry("right").or_insert_with(empty);
    }
    if op == "between" {
        m.entry("right2").or_insert_with(empty);
    } else {
        m.remove("right2");
    }
}

/// 左辺・右辺の種類を替える（左辺を式にすると、式が真かだけを見る）。
pub fn set_side(c: &mut Value, side: &str, to: Value) {
    let calc = is(&to, "kind", "calc");
    c[side] = to;
    if side == "left" && calc {
        set_op(c, "formula");
    } else if side == "left" && is(c, "op", "formula") {
        set_op(c, "eq");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CASES: &str = include_str!("../../../../program/tests/fixtures/rule_formula_cases.json");

    fn value(v: &Value) -> V {
        match v {
            Value::Null => V::Null,
            Value::Number(n) => n.as_f64().map_or(V::Null, V::Num),
            v => V::text(&word(v)),
        }
    }

    /// 人が書いた事例: 式は今の画面と同じ字、当たる行の答えも同じ
    #[test]
    fn rules_answer_like_the_web() {
        let d: Value = serde_json::from_str(CASES).unwrap();
        let mut n = 0;
        for c in list(&d["cases"]) {
            let (name, rows) = (word(&c["name"]), list(&c["rule"]));
            let (e, notes) = formula(rows, "''");
            assert_eq!(e, word(&c["expr"]), "{name}");
            assert_eq!(json!(notes), c["notes"], "{name}");
            let rule = Rule::new(&json!({"rows": rows}));
            for (row, want) in list(&d["rows"]).iter().zip(list(&c["want"])) {
                let look = |k: &str| if k == "この列" { V::Null } else { value(&row[k]) };
                let hit = rule.hit(&look, &Tables::default());
                assert_eq!(hit.map_or(String::new(), |h| h.text), word(want), "{name}: {}", row["ロット番号"]);
                n += 1;
            }
        }
        assert!(n > 80, "{n}");
    }

    #[test]
    fn a_rule_gives_the_first_row_that_fits_with_its_color() {
        let right = |v: &str| json!({"kind": "value", "value": v});
        let body = json!({"self": "shown", "rows": [
            {"conditions": [{"left": {"kind": "self"}, "op": "ge", "right": right("10")}], "text": "", "color": "ng"},
            {"conditions": [{"left": {"kind": "self"}, "op": "ge", "right": right("5")}], "text": "=[この列] * 2", "color": "x\"y"}]});
        let r = Rule::new(&body);
        let at = |n: f64| r.hit(&|_| V::Num(n), &Tables::default());
        assert_eq!(at(12.), Some(Hit { row: 0, text: "".into(), color: "ng" }), "空欄は、元の値のまま（色だけ付く）");
        assert_eq!(at(6.), Some(Hit { row: 1, text: "12".into(), color: "" }), "知らない色は付けない");
        assert_eq!((at(1.), r.shown), (None, true));
        assert_eq!(
            formula(list(&body["rows"]), "[重量]").0,
            "if(cmp([重量], '10') >= 0, [重量], if(cmp([重量], '5') >= 0, ([重量] * 2), [重量]))"
        );
    }

    #[test]
    fn conditions_are_read_in_words_and_edited_in_place() {
        let me = json!({"kind": "self"});
        let mut rows = vec![json!({"conditions": [blank("and", &me)], "text": ""})];
        let say = |rows: &[Value]| read(list(&rows[0]["conditions"]), &|c| format!("<{c}>"), "重量");
        add(&mut rows, &[0], blank("or", &json!({"kind": "column", "column": "a"})));
        add(&mut rows, &[0], blank("and", &me));
        item(&mut rows, &[0, 1]).unwrap()["right"]["value"] = "x".into();
        set_op(item(&mut rows, &[0, 2]).unwrap(), "between");
        assert_eq!(say(&rows), "重量 ＝ （空欄） または ［<a> ＝ 「x」 かつ 重量 が （空欄）〜（空欄）］");
        wrap(&mut rows, &[0, 1]);
        add(&mut rows, &[0, 1], blank("or", &me));
        assert_eq!(say(&rows), "重量 ＝ （空欄） または ［（<a> ＝ 「x」 または 重量 ＝ （空欄）） かつ 重量 が （空欄）〜（空欄）］");
        let mut flat = rows.clone();
        unwrap(&mut flat, &[0, 1]);
        assert_eq!((flat[0]["conditions"][1]["join"].as_str(), list(&flat[0]["conditions"]).len()), (Some("or"), 4));
        remove(&mut rows, &[0, 1, 1]);
        remove(&mut rows, &[0, 1, 0]);
        assert_eq!(say(&rows), "重量 ＝ （空欄） かつ 重量 が （空欄）〜（空欄）", "空になったかっこも消える");
        let c = item(&mut rows, &[0, 1]).unwrap();
        set_side(c, "left", json!({"kind": "calc", "expr": "[a] > 1"}));
        assert_eq!((&c["op"], &c["right"], &c["right2"]), (&json!("formula"), &Value::Null, &Value::Null));
        set_side(c, "left", me.clone());
        assert_eq!((&c["op"], &c["right"]["value"]), (&json!("eq"), &json!("")));
        assert!(item(&mut rows, &[0, 9]).is_none() && item(&mut rows, &[3, 0]).is_none());
        rows.insert(0, json!({"conditions": [], "text": "他"}));
        assert!(dead(&rows, 1) && !dead(&rows, 0));
    }
}
