//! 一覧の「保存した見方」（段 G3-3d）: 条件・並べ替え・まとめ・スライサー・検索をまるごと名前で残し、呼び出す。
//!
//! 覚えは今の画面と同じ tpa.lotlist.views.v1（全部の表の 1 つの並び。{id, name, table, savedAt, filters, sorts, arrange, slicer, slicerOpen, search}）。
//! pivot は集計表・グラフの組み方。work は作業実績の「作業でまとめる」の形。「いつも適用（固定）」の条件は入れない。

use super::list::{sorts_json, sorts_of, Sort, MAX_SORTS};
use super::listcond::{locked, plain};
use super::listslicer as sl;
use super::pivot::Pivot;
use super::work::Conf;
use serde_json::{json, Map, Value};

pub const VIEWS: &str = "tpa.lotlist.views.v1";
pub const ARRANGE: &str = "tpa.lotlist.arrange.v1";
/// 残せる数（多いときは古い物から落とす）と、名の長さ
const MOST: usize = 200;
const NAME: usize = 40;
/// 見方に入る物の名（札の並びと同じ順。札はこの名で始まる）
pub const KINDS: [&str; 7] = ["条件", "並べ替え", "まとめ", "スライサー", "検索", "集計表・グラフ", "作業でまとめる"];

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// いまの一覧の形（arrange・slicer は全部の表の覚えのまま）。
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub conds: Vec<Value>,
    pub sorts: Vec<Sort>,
    pub arrange: Value,
    pub slicer: Value,
    pub search: String,
    /// 集計表の、この表の組み方
    pub pivot: Value,
    /// 作業でまとめる形（作業実績だけ。ほかは空）
    pub work: Value,
}

/// 札の、残す項（選んでいないときの空の並びは書かない）。
fn card(c: &Value) -> Value {
    let keys: &[&str] = if sl::is_time(c) { &["column", "kind", "from", "to"] } else { &["column", "key", "sel", "one", "hide0", "order"] };
    let blank = |v: &Value| v.is_null() || *v == json!("") || *v == json!([]) || *v == json!(false);
    let mut m: Map<String, Value> = keys.iter().filter(|k| !blank(&c[**k])).map(|k| (k.to_string(), c[*k].clone())).collect();
    if c["order"] == "manual" && c["manual"].is_array() {
        m.insert("manual".into(), c["manual"].clone());
    }
    Value::Object(m)
}

/// まとめの段（列の名の無い物は読まない）。
fn levels(a: &Value) -> Vec<Value> {
    let one = |l: &Value| {
        let c = l["column"].as_str().filter(|c| !c.is_empty())?;
        let dir = l["dir"].as_str().filter(|d| ["desc", "first"].contains(d)).unwrap_or("asc");
        Some(json!({"column": c, "dir": dir, "lot": l["lot"] == true}))
    };
    list(&a["levels"]).iter().filter_map(one).take(MAX_SORTS).collect()
}

/// いまの形を、見方に残す形に。
pub fn captured(s: &Shape, table: &str) -> Value {
    let a = &s.arrange[table];
    let lv = levels(a);
    let arrange =
        if lv.is_empty() { Value::Null } else { json!({"levels": lv, "heads": a["heads"] != false, "suppress": a["suppress"] == true}) };
    json!({
        "filters": s.conds.iter().filter(|f| !locked(f)).map(plain).collect::<Vec<_>>(),
        "sorts": sorts_json(&s.sorts),
        "arrange": arrange,
        "slicer": sl::cards(&s.slicer, table).iter().map(card).collect::<Vec<_>>(),
        "slicerOpen": sl::open(&s.slicer, table),
        "search": s.search,
        "pivot": s.pivot,
        "work": s.work,
    })
}

/// 入っている物の札（「条件 1」「並べ替え なし」…）。
pub fn tags(v: &Value) -> Vec<String> {
    let n = |k: &str, n: usize, unit: &str| if n > 0 { format!("{k} {n}{unit}") } else { format!("{k} なし") };
    let sliced = list(&v["slicer"]).iter().filter(|c| !list(&c["sel"]).is_empty() || sl::is_time(c) && sl::active(c)).count();
    let mut out = vec![
        n("条件", list(&v["filters"]).len(), ""),
        n("並べ替え", list(&v["sorts"]).len(), ""),
        n("まとめ", list(&v["arrange"]["levels"]).len(), "段"),
        n("スライサー", sliced, ""),
    ];
    if let Some(q) = v["search"].as_str().filter(|q| !q.is_empty()) {
        out.push(format!("検索「{q}」"));
    }
    if v["pivot"]["view"] == "pivot" {
        out.push("集計表・グラフ".into());
    }
    if let Some(m) = v["work"]["mode"].as_str().filter(|m| !m.is_empty() && *m != "none") {
        let total = if v["work"]["total"].as_str().is_some_and(|t| !t.is_empty()) { "・合計" } else { "" };
        out.push(format!("作業でまとめる: {}{total}", if m == "day" { "日ごと" } else { "日＋直ごと" }));
    }
    out
}

/// いまの形が、残した見方と違う所の名（いま呼び出したら変わる所。固定になっている条件・この表に無い列・古い見方に無い項は、呼び出しと同じく数えない）。
pub fn differs(v: &Value, s: &Shape, table: &str, known: impl Fn(&str) -> bool) -> Vec<&'static str> {
    let sig = |s: &Shape| {
        let conds: Vec<Value> = s.conds.iter().filter(|f| !locked(f)).map(|f| json!([f["column"], f["op"], f["value"]])).collect();
        let cards = sl::cards(&s.slicer, table);
        let mut cards: Vec<Value> =
            cards.iter().filter(|c| sl::active(c)).map(|c| json!([c["column"], c["sel"], c["from"], c["to"]])).collect();
        cards.push(json!(sl::open(&s.slicer, table)));
        [
            json!(conds),
            sorts_json(&s.sorts),
            json!(levels(&s.arrange[table])),
            json!(cards),
            json!(s.search),
            Pivot::sign(&s.pivot),
            s.work.clone(),
        ]
    };
    let (then, now) = (sig(&applied(v, s, table, known)), sig(s));
    KINDS.into_iter().zip(then.iter().zip(&now)).filter(|(_, (a, b))| a != b).map(|(k, _)| k).collect()
}

/// 呼び出した後の形。固定の条件は残す・この表に無い列の並べ替えとまとめは入れない・札の無い見方は、いまの札の選びだけを外す。
pub fn applied(v: &Value, s: &Shape, table: &str, known: impl Fn(&str) -> bool) -> Shape {
    let mut conds: Vec<Value> = s.conds.iter().filter(|f| locked(f)).cloned().collect();
    super::listpreset::add(&mut conds, list(&v["filters"]));
    let mut sorts: Vec<Sort> = sorts_of(&v["sorts"]).into_iter().filter(|x| known(&x.column)).collect();
    sorts.truncate(MAX_SORTS);
    let lv: Vec<Value> = levels(&v["arrange"]).into_iter().filter(|l| l["column"].as_str().is_some_and(&known)).collect();
    let mut arrange = s.arrange.clone();
    // まとめの無い表に、まとめの無い見方を当てたときは、覚えを増やさない
    if !lv.is_empty() || !levels(&s.arrange[table]).is_empty() {
        let mut all: Map<String, Value> = arrange.as_object().cloned().unwrap_or_default();
        let mut one: Map<String, Value> = all.get(table).and_then(Value::as_object).cloned().unwrap_or_default();
        if v["arrange"].is_object() {
            one.insert("heads".into(), json!(v["arrange"]["heads"] != false));
            one.insert("suppress".into(), json!(v["arrange"]["suppress"] == true));
        }
        one.insert("levels".into(), Value::Array(lv));
        all.insert(table.into(), Value::Object(one));
        arrange = Value::Object(all);
    }
    let whole = |c: &Value| {
        let mut c = c.clone();
        if !c["sel"].is_array() {
            c["sel"] = json!([]);
        }
        c
    };
    let mut cards: Vec<Value> = list(&v["slicer"]).iter().filter(|c| c["column"].is_string()).map(whole).collect();
    if cards.is_empty() {
        cards = sl::cards(&s.slicer, table);
        cards.iter_mut().for_each(sl::cleared);
    }
    let mut slicer = sl::keep_cards(&s.slicer, table, cards);
    if let Some(on) = v["slicerOpen"].as_bool() {
        slicer = sl::keep_open(&slicer, table, on);
    }
    // 集計表の無い古い見方は、いまの組み方のまま
    let pivot = if v["pivot"].is_object() { v["pivot"].clone() } else { s.pivot.clone() };
    let work = if s.work.is_object() { Conf::load(&json!({"x": s.work}), "x").wear(&v["work"]).view() } else { Value::Null };
    Shape { conds, sorts, arrange, slicer, search: v["search"].as_str().unwrap_or("").to_string(), pivot, work }
}

/// 名の形をそろえる（空なら残せない）。
pub fn name(t: &str) -> Option<String> {
    let t: String = t.trim().chars().take(NAME).collect();
    (!t.is_empty()).then_some(t)
}

/// この表の、その名の見方。
pub fn named<'a>(views: &'a Value, table: &str, name: &str) -> Option<&'a Value> {
    list(views).iter().find(|v| v["table"] == table && v["name"] == name)
}

/// 見方 1 つを、いまの形で書き換える（名と、まだ移していない項は残す）。
pub fn overwritten(views: &Value, id: &str, now: &Value, at: &str) -> Value {
    let put = |v: &Value| {
        let mut v = v.clone();
        if v["id"] == id {
            for (k, x) in now.as_object().into_iter().flatten() {
                v[k] = x.clone();
            }
            v["savedAt"] = json!(at);
        }
        v
    };
    list(views).iter().map(put).collect()
}

/// 名を付けて残す（新しい物を先頭に）。
pub fn added(views: &Value, table: &str, id: &str, name: &str, now: &Value, at: &str) -> Value {
    let mut one = now.clone();
    for (k, v) in [("id", id), ("name", name), ("table", table), ("savedAt", at)] {
        one[k] = json!(v);
    }
    std::iter::once(one).chain(list(views).iter().cloned()).take(MOST).collect()
}

/// 名を付け直す。同じ表にその名の見方がほかにあれば、付け直さない（同じ名が 2 つ並ぶと見分けられない）。
pub fn renamed(views: &Value, table: &str, id: &str, name: &str) -> Option<Value> {
    if named(views, table, name).is_some_and(|v| v["id"] != id) {
        return None;
    }
    let put = |v: &Value| {
        let mut v = v.clone();
        if v["id"] == id {
            v["name"] = json!(name);
        }
        v
    };
    Some(list(views).iter().map(put).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eq(c: &str, v: &str) -> Value {
        json!({"column": c, "op": "eq", "value": v})
    }

    fn shape() -> Shape {
        let mut fixed = eq("設備", "CR1");
        fixed["locked"] = json!(true);
        Shape {
            conds: vec![fixed, eq("合金", "A")],
            sorts: vec![Sort { column: "重量".into(), desc: true }],
            arrange: json!({"仕掛": {"levels": [{"column": "客先"}], "heads": false}, "別": {"levels": []}}),
            slicer: json!({"open": {"lot": true}, "tables": {"仕掛": [
                {"column": "設備", "key": "", "sel": ["L-1"], "hide0": true}, {"column": "検査日", "kind": "time", "sel": [], "from": "2026-01-01"}]}}),
            search: "L00".into(),
            pivot: Value::Null,
            work: Value::Null,
        }
    }

    const T: &str = "仕掛";

    #[test]
    fn a_view_brings_the_whole_shape_back() {
        let v = captured(&shape(), T);
        assert_eq!(v["filters"], json!([eq("合金", "A")]), "固定の条件は入れない");
        assert_eq!(v["arrange"], json!({"levels": [{"column": "客先", "dir": "asc", "lot": false}], "heads": false, "suppress": false}));
        assert_eq!(v["slicer"][0], json!({"column": "設備", "sel": ["L-1"], "hide0": true}));
        assert_eq!(tags(&v), ["条件 1", "並べ替え 1", "まとめ 1段", "スライサー 2", "検索「L00」"]);
        assert!(differs(&v, &shape(), T, |_| true).is_empty());
        let mut other = shape();
        other.conds.push(eq("客先", "Z"));
        (other.sorts, other.search) = (Vec::new(), String::new());
        other.slicer = sl::keep_open(&sl::keep_cards(&other.slicer, T, Vec::new()), T, false);
        assert_eq!(differs(&v, &other, T, |_| true), ["条件", "並べ替え", "スライサー", "検索"], "変わった所の名");
        let back = applied(&v, &other, T, |_| true);
        assert_eq!((back.conds.len(), back.sorts.len(), back.search.as_str()), (2, 1, "L00"));
        assert!(sl::open(&back.slicer, T) && differs(&v, &back, T, |_| true).is_empty());
    }

    #[test]
    fn a_view_brings_the_pivot_back() {
        let mut s = shape();
        s.pivot = json!({"view": "pivot", "rows": [{"column": "設備"}], "cols": [], "measures": [], "chart": "bar"});
        let v = captured(&s, T);
        assert_eq!(tags(&v).last().map(String::as_str), Some("集計表・グラフ"));
        assert!(differs(&v, &s, T, |_| true).is_empty());
        let mut now = shape();
        assert_eq!(differs(&v, &now, T, |_| true), ["集計表・グラフ"], "一覧に戻していたら、変更あり");
        now = applied(&v, &now, T, |_| true);
        assert_eq!(now.pivot, s.pivot);
        let mut old = v.clone();
        old.as_object_mut().unwrap().remove("pivot");
        assert_eq!(applied(&old, &s, T, |_| true).pivot, s.pivot, "集計表の無い古い見方は、いまの組み方のまま");
        assert!(differs(&old, &s, T, |_| true).is_empty());
    }

    /// 作業でまとめる形も残る。形の無い古い見方は、いまの形のまま。
    #[test]
    fn a_view_brings_the_work_grouping_back() {
        let mut s = shape();
        s.work = json!({"mode": "day", "basis": "work", "order": "desc", "start": "", "total": "重量", "zero": true});
        let v = captured(&s, T);
        assert_eq!(tags(&v).last().map(String::as_str), Some("作業でまとめる: 日ごと・合計"));
        let mut now = shape();
        now.work = Conf::default().view();
        assert_eq!(differs(&v, &now, T, |_| true), ["作業でまとめる"]);
        assert_eq!(applied(&v, &now, T, |_| true).work, s.work);
        let mut old = v.clone();
        old.as_object_mut().unwrap().remove("work");
        assert_eq!(applied(&old, &s, T, |_| true).work, s.work);
        assert!(applied(&v, &shape(), T, |_| true).work.is_null(), "作業実績でない一覧には当てない");
    }

    #[test]
    fn unknown_columns_and_missing_cards_do_not_break_the_list() {
        let v = json!({"filters": [eq("設備", "CR1")], "sorts": [{"column": "無い", "dir": "asc"}], "slicer": []});
        let s = applied(&v, &shape(), T, |c| c != "無い");
        assert_eq!((s.conds.len(), s.sorts.len()), (1, 0), "固定と同じ条件は重ねない");
        let cs = sl::cards(&s.slicer, T);
        assert_eq!((cs.len(), cs.iter().any(sl::active)), (2, false), "札は残して選びだけ外す");
        assert!(sl::open(&s.slicer, T), "開いているかの無い古い見方は、開き閉じを変えない");
        assert_eq!(s.arrange["仕掛"]["levels"], json!([]));
        assert!(differs(&v, &s, T, |c| c != "無い").is_empty(), "固定の条件と、無い列の並べ替えは、変更に数えない");
    }

    #[test]
    fn saving_over_keeps_what_this_screen_does_not_know() {
        let now = captured(&shape(), T);
        let mut all = added(&json!([{"id": "z", "name": "朝", "table": "別"}]), T, "a", "朝", &now, "t1");
        all[0]["pivot"] = json!({"view": "pivot"});
        assert_eq!(named(&all, T, "朝").map(|v| &v["id"]), Some(&json!("a")));
        let empty = Shape {
            conds: vec![],
            sorts: vec![],
            arrange: Value::Null,
            slicer: Value::Null,
            search: String::new(),
            pivot: all[0]["pivot"].clone(),
            work: Value::Null,
        };
        let all = overwritten(&all, "a", &captured(&empty, T), "t2");
        assert_eq!((&all[0]["name"], &all[0]["savedAt"], &all[0]["filters"]), (&json!("朝"), &json!("t2"), &json!([])));
        assert_eq!(tags(&all[0]).last().map(String::as_str), Some("集計表・グラフ"));
        assert_eq!(renamed(&all, T, "a", "夜").unwrap()[0]["name"], "夜");
        let two = added(&all, T, "b", "昼", &now, "t3");
        assert_eq!((renamed(&two, T, "a", "昼"), renamed(&two, T, "a", "朝").is_some()), (None, true), "ほかの見方と同じ名にしない");
        assert_eq!((name("  "), name(&"あ".repeat(50)).map(|t| t.chars().count())), (None, Some(NAME)));
        let many: Value = (0..MOST).map(|i| json!({"id": i})).collect();
        assert_eq!(added(&many, T, "n", "x", &now, "t").as_array().map(Vec::len), Some(MOST));
    }
}
