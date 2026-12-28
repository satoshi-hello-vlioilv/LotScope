//! 一覧の「登録した条件」と「プリセット」（段 G3-3b）: 条件に名前を付けて残し、組み合わせで切り替え、いつも適用（固定）にする。
//!
//! 覚えは今の画面と同じ tpa.lotlist.presets.v1（全部の表の 1 つの並び。{id, name, table, filters, group, always}）と、
//! 表ごとに選んでいる物の tpa.lotlist.presetSel.v1（「p:<id>」「g:<組み合わせの名>」）。

use super::listcond::{locked, plain, same};
use super::vfilter as vf;
use serde_json::{json, Map, Value};

pub const SELECTED: &str = "tpa.lotlist.presetSel.v1";
/// 登録できる数（多いときは古い物から落とす）と、組み合わせの名の長さ
const MOST: usize = 200;
const GROUP: usize = 40;

fn text(p: &Value, k: &str) -> String {
    p[k].as_str().unwrap_or("").to_string()
}

fn filters(p: &Value) -> Vec<Value> {
    p["filters"].as_array().cloned().unwrap_or_default()
}

fn holds(fs: &[Value], f: &Value) -> bool {
    fs.iter().any(|x| same(x, f))
}

/// この表の登録した条件。
pub fn of<'a>(presets: &'a Value, table: &'a str) -> impl Iterator<Item = &'a Value> {
    presets.as_array().into_iter().flatten().filter(move |p| p["table"] == table)
}

/// 切り替える物の種類（保存した見方は、まるごと入れ替わる）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    View,
    Group,
    One,
}

/// 切り替える物 1 つ（保存した見方・組み合わせ・登録した条件 1 件）。
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub key: String,
    pub name: String,
    pub kind: Kind,
    pub conds: Vec<Value>,
    /// 保存した見方の中身（ほかは null）
    pub view: Value,
}

/// 切り替えに並べる物: 保存した見方 → 組み合わせ（最初に出てきた順）→ 1 件ずつ。
pub fn entries(presets: &Value, views: &Value, table: &str) -> Vec<Entry> {
    let make = |kind, head: &str, id: &str, name: String, p: &Value| Entry {
        key: format!("{head}:{id}"),
        name,
        kind,
        conds: filters(p),
        view: if kind == Kind::View { p.clone() } else { Value::Null },
    };
    let mut out: Vec<Entry> = of(views, table).map(|v| make(Kind::View, "v", &text(v, "id"), text(v, "name"), v)).collect();
    for p in of(presets, table) {
        let g = text(p, "group");
        if g.is_empty() {
            continue;
        }
        match out.iter_mut().find(|e| e.kind == Kind::Group && e.name == g) {
            Some(e) => e.conds.extend(filters(p)),
            None => out.push(make(Kind::Group, "g", &g, g.clone(), p)),
        }
    }
    out.extend(of(presets, table).map(|p| make(Kind::One, "p", &text(p, "id"), text(p, "name"), p)));
    out
}

/// 選んでいる物（もう無い物を指していれば無し）。
pub fn current<'a>(memo: &Value, table: &str, all: &'a [Entry]) -> Option<&'a Entry> {
    all.iter().find(|e| memo[table] == e.key.as_str())
}

/// 選んだ物の覚え（無ければその表の項を消す）。
pub fn select(memo: &Value, table: &str, key: &str) -> Value {
    let mut m: Map<String, Value> = memo.as_object().cloned().unwrap_or_default();
    if key.is_empty() {
        m.remove(table);
    } else {
        m.insert(table.to_string(), json!(key));
    }
    Value::Object(m)
}

/// 切り替えた後の条件: 前の物の条件を外し、次の物の条件を入れる。手で足した条件と固定の条件はそのまま。
/// 保存した見方から離れるときは、いまの形のまま（外さない）。
pub fn switched(fs: &[Value], from: Option<&Entry>, to: Option<&Entry>) -> Vec<Value> {
    let drop = from.filter(|e| e.kind != Kind::View).map_or(&[][..], |e| &e.conds);
    let mut out: Vec<Value> = fs.iter().filter(|f| locked(f) || !holds(drop, f)).cloned().collect();
    add(&mut out, to.map_or(&[][..], |e| &e.conds));
    out
}

/// まだ効いていない条件だけを足す。
pub fn add(fs: &mut Vec<Value>, more: &[Value]) {
    for f in more {
        if !holds(fs, f) {
            fs.push(plain(f));
        }
    }
}

/// 選んでいる物の条件のうち、いま外している数。
pub fn off(e: &Entry, fs: &[Value]) -> usize {
    e.conds.iter().filter(|f| !holds(fs, f)).count()
}

/// 選んでいない組が、もう全部効いているときのわけ（固定の条件か、手で足した条件か。効いていなければ None）。
pub fn live(e: &Entry, fs: &[Value]) -> Option<&'static str> {
    if off(e, fs) > 0 {
        return None;
    }
    let fixed = e.conds.iter().all(|f| fs.iter().any(|x| same(x, f) && x["locked"] == true));
    Some(if fixed { "固定" } else { "手で足して適用中" })
}

/// 外している条件の字「合金 = A3004」（無ければ空）。
pub fn missing(e: &Entry, fs: &[Value]) -> String {
    let left: Vec<String> = e.conds.iter().filter(|f| !holds(fs, f)).map(vf::cond_label).collect();
    left.join(" ・ ")
}

/// その条件 1 つだけを持つ登録（星の印）。
pub fn saved<'a>(presets: &'a Value, table: &'a str, f: &Value) -> Option<&'a Value> {
    of(presets, table).find(|p| matches!(p["filters"].as_array().map(Vec::as_slice), Some([x]) if same(x, f)))
}

/// 「2条件 ／ 設備 = CR1 ・ 重量 ≧ 5」（切り替える物の中身。保存した見方は、入っている物の数）。
pub fn inside(e: &Entry) -> String {
    if e.kind == Kind::View {
        return super::listview::tags(&e.view).join("・");
    }
    let words: Vec<String> = e.conds.iter().map(vf::cond_label).collect();
    format!("{}条件 ／ {}", e.conds.len(), words.join(" ・ "))
}

/// 整える面の 1 行。
#[derive(Clone, Debug, serde::Serialize)]
pub struct Line {
    #[serde(skip)]
    pub id: String,
    pub name: String,
    pub group: String,
    pub always: bool,
    /// もう全部効いている（足す物が無い）
    pub on: bool,
    #[serde(skip)]
    pub conds: Vec<Value>,
}

pub fn lines(presets: &Value, table: &str, fs: &[Value]) -> Vec<Line> {
    let one = |p: &Value| {
        let conds = filters(p);
        let on = conds.iter().all(|f| holds(fs, f));
        Line { id: text(p, "id"), name: text(p, "name"), group: text(p, "group"), always: p["always"] == true, on, conds }
    };
    of(presets, table).map(one).collect()
}

/// 見せる値（ボタンの字と、開いている面）。
#[derive(Debug, Default, serde::Serialize)]
pub struct Vm {
    pub name: String,
    pub note: String,
    /// 切り替えの並び: 名・中身・選んでいるか（先頭は「なし」）
    pub menu: Option<Vec<(String, String, bool)>>,
    pub edit: Option<Vec<Line>>,
    /// いまの形に入っている物（切り替えの面）と、整える見方（名・入っている物）
    pub now: Option<Vec<String>>,
    pub views: Option<Vec<(String, String)>>,
    /// 表示の設定の面: 題・説明・押せるか
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set: Option<Vec<(String, String, bool)>>,
}

/// 条件を 1 つ登録する（もうあれば何もしない）。新しい物を先頭に。
pub fn save(presets: &Value, table: &str, f: &Value, id: &str) -> Value {
    if saved(presets, table, f).is_some() {
        return presets.clone();
    }
    let name: String = vf::cond_label(f).chars().take(60).collect();
    let one = json!({"id": id, "name": name, "table": table, "filters": [plain(f)], "group": "", "always": false});
    let rest = presets.as_array().into_iter().flatten().cloned();
    Value::Array(std::iter::once(one).chain(rest).take(MOST).collect())
}

fn edited(presets: &Value, id: &str, change: impl Fn(&mut Value)) -> Value {
    let mut all = presets.as_array().cloned().unwrap_or_default();
    all.iter_mut().filter(|p| p["id"] == id).for_each(change);
    Value::Array(all)
}

/// 組み合わせの名を決める（空なら、どの組み合わせにも入れない）。
pub fn grouped(presets: &Value, id: &str, name: &str) -> Value {
    let name: String = name.trim().chars().take(GROUP).collect();
    edited(presets, id, |p| p["group"] = json!(name))
}

/// 「いつも適用（固定）」の入り切り。
pub fn always(presets: &Value, id: &str, on: bool) -> Value {
    edited(presets, id, |p| p["always"] = json!(on))
}

pub fn removed(presets: &Value, id: &str) -> Value {
    Value::Array(presets.as_array().into_iter().flatten().filter(|p| p["id"] != id).cloned().collect())
}

/// 登録を直した後の、効いている条件: id の登録が固定ならその条件を入れ、固定の印を付け直す（固定をやめた条件は、印だけを外して残す）。
/// ほかの固定の条件で、手で外してある物は入れ直さない。
pub fn settled(fs: &[Value], presets: &Value, table: &str, id: &str) -> Vec<Value> {
    let fixed: Vec<Value> = of(presets, table).filter(|p| p["always"] == true).flat_map(filters).collect();
    let mut out: Vec<Value> = fs.iter().map(plain).collect();
    for p in of(presets, table).filter(|p| p["id"] == id && p["always"] == true) {
        add(&mut out, &filters(p));
    }
    for f in &mut out {
        if holds(&fixed, f) {
            f["locked"] = json!(true);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eq(c: &str, v: &str) -> Value {
        json!({"column": c, "op": "eq", "value": v})
    }

    fn all() -> Value {
        json!([
            {"id": "a", "name": "設備 = CR1", "table": "仕掛", "filters": [eq("設備", "CR1")], "group": "朝", "always": false},
            {"id": "x", "name": "別", "table": "別の表", "filters": [eq("設備", "CR1")], "group": "朝", "always": true},
            {"id": "b", "name": "重量 ≧ 5", "table": "仕掛", "filters": [{"column": "重量", "op": "gte", "value": "5"}], "group": "朝"},
            {"id": "c", "name": "合金 = A", "table": "仕掛", "filters": [eq("合金", "A")], "group": ""}])
    }

    fn views() -> Value {
        json!([{"id": "v", "name": "朝", "table": "仕掛", "filters": [eq("客先", "Z")]}, {"id": "w", "name": "昼", "table": "別の表"}])
    }

    #[test]
    fn switching_takes_out_only_what_the_last_one_put_in() {
        let mut e = entries(&all(), &views(), "仕掛");
        // 見方から離れるときは、その条件を外さない
        let v = e.remove(0);
        assert_eq!((v.key.as_str(), v.kind, inside(&v).starts_with("条件 1・")), ("v:v", Kind::View, true));
        assert_eq!(switched(&v.conds, Some(&v), None), v.conds);
        let see: Vec<_> = e.iter().map(|e| (e.key.as_str(), e.conds.len())).collect();
        assert_eq!(see, [("g:朝", 2), ("p:a", 1), ("p:b", 1), ("p:c", 1)]);
        let mut fixed = eq("設備", "CR1");
        fixed["locked"] = json!(true);
        let mine = [fixed.clone(), eq("客先", "Z")];
        let on = switched(&mine, None, Some(&e[0]));
        assert_eq!(on.len(), 3, "もう効いている条件は重ねない");
        assert_eq!(switched(&on, Some(&e[0]), Some(&e[3])), [fixed, eq("客先", "Z"), eq("合金", "A")]);
        assert_eq!((off(&e[0], &on), off(&e[0], &mine)), (0, 1));
        assert_eq!([1, 2, 3].map(|i| live(&e[i], &on)), [Some("固定"), Some("手で足して適用中"), None]);
        assert_eq!(missing(&e[0], &mine), crate::model::vfilter::cond_label(&e[2].conds[0]));
        assert_eq!(current(&json!({"仕掛": "p:b"}), "仕掛", &e).map(|e| e.name.as_str()), Some("重量 ≧ 5"));
        assert!(current(&json!({"仕掛": "p:無い"}), "仕掛", &e).is_none());
        assert_eq!(select(&select(&json!({"別": "p:x"}), "仕掛", "p:a"), "仕掛", ""), json!({"別": "p:x"}));
    }

    #[test]
    fn a_condition_is_registered_once_per_table() {
        let f = json!({"column": "客先", "op": "eq", "value": "Z", "locked": true});
        let one = save(&all(), "仕掛", &f, "n");
        assert_eq!(
            one[0],
            json!({"id": "n", "name": "客先 = Z", "table": "仕掛", "filters": [eq("客先", "Z")], "group": "", "always": false})
        );
        assert_eq!(save(&one, "仕掛", &f, "m"), one);
        assert_eq!(save(&one, "別の表", &f, "m").as_array().unwrap().len(), 6, "表が違えば別の登録");
        let many = Value::Array((0..MOST).map(|i| json!({"id": i.to_string(), "table": "他"})).collect());
        assert_eq!(save(&many, "仕掛", &f, "n").as_array().unwrap().len(), MOST);
    }

    #[test]
    fn always_on_locks_now_and_letting_go_keeps_the_condition() {
        let on = always(&all(), "c", true);
        let fs = settled(&[eq("客先", "Z")], &on, "仕掛", "c");
        assert_eq!((fs.len(), locked(&fs[0]), locked(&fs[1])), (2, false, true));
        let fs = settled(&fs, &always(&on, "c", false), "仕掛", "c");
        assert_eq!(fs, [eq("客先", "Z"), eq("合金", "A")]);
        assert_eq!(settled(&fs, &removed(&on, "c"), "仕掛", "c"), fs);
        let two = always(&on, "a", true);
        assert_eq!(settled(&[eq("設備", "CR1")], &two, "仕掛", "a").len(), 1, "手で外したほかの固定は入れ直さない");
        let g = grouped(&all(), "c", &format!(" {} ", "あ".repeat(50)));
        assert_eq!(g[3]["group"].as_str().unwrap().chars().count(), GROUP);
        assert_eq!(entries(&removed(&all(), "a"), &Value::Null, "仕掛")[0].conds.len(), 1);
    }
}
