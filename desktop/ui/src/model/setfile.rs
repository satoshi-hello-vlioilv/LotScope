//! 設定のファイル（今の画面の shared.js の saveJson・pickJson。版 3.213.0）: 形は {kind, version, savedAt, items}。
//! 表示の設定・表示列・並びとまとめを、同じ形で書き、同じ言葉で断る（今の画面・WaveLog と行き来できる）。

use super::arrange::ARRANGE;
use super::list::{Layout, MAX_SORTS, SORTS};
use super::tabs::memo;
use serde::Serialize;
use serde_json::{json, Map, Value};

/// ファイルの種類
pub const PROFILE: &str = "tpa-lotlist-display";
pub const COLUMNS: &str = "tpa-lotlist-column-layouts";
pub const ORDER: &str = "tpa-lotlist-arrange";

/// 書く字（字下げは 1 字。at は書いた時刻）。
pub fn write(kind: &str, items: &[Value], at: &str) -> String {
    let mut out = Vec::new();
    let mut s = serde_json::Serializer::with_formatter(&mut out, serde_json::ser::PrettyFormatter::with_indent(b" "));
    let d = json!({"kind": kind, "version": 1, "savedAt": at, "items": items});
    d.serialize(&mut s).expect("字にできる値だけを渡す");
    String::from_utf8(out).expect("serde_json は UTF-8 で書く")
}

/// 読んだ字から 1 件ずつを取り出す（what は断る言葉に使う名。kind が無ければ種類を問わない）。
pub fn read(text: &str, file: &str, kind: Option<&str>, what: &str) -> Result<Vec<Value>, String> {
    let d: Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| format!("「{file}」は設定ファイルとして読めません"))?;
    if d.is_null() || kind.is_some_and(|k| d["kind"] != k) {
        return Err(format!("「{file}」は{what}の設定ファイルではありません"));
    }
    let items: Vec<Value> = d["items"].as_array().into_iter().flatten().filter(|x| x.is_object() || x.is_array()).cloned().collect();
    if items.is_empty() {
        return Err(format!("「{file}」に{what}の設定が入っていません"));
    }
    Ok(items)
}

fn target(x: &Value) -> Option<&str> {
    x["target"].as_str().filter(|t| !t.is_empty())
}

/// いま見ている所の分（無くても 1 件だけなら、それを当てる）と、ほかの所の分に分ける。
pub fn mine<'a>(items: &'a [Value], here: &str) -> (Option<&'a Value>, Vec<(&'a str, &'a Value)>) {
    let own = items.iter().position(|x| target(x) == Some(here)).or((items.len() == 1).then_some(0));
    let rest = items.iter().enumerate().filter(|(i, _)| Some(*i) != own);
    let rest = rest.filter_map(|(_, x)| target(x).filter(|t| *t != here).map(|t| (t, &x["body"]))).collect();
    (own.map(|i| &items[i]["body"]), rest)
}

/* ---- 表示の設定（この PC の一覧の見せ方の全部） ---- */

/// 配られている初期設定と、この PC ができる事（GET /api/ui-defaults）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub keys: Vec<String>,
    pub defaults: Map<String, Value>,
    /// いつ・だれが配ったか（配られていなければ空）
    pub who: String,
    /// 初期設定を配れる人か（開発者）
    pub can: bool,
}

impl Profile {
    pub fn of(d: &Value) -> Self {
        let defaults = d["defaults"].as_object().cloned().unwrap_or_default();
        let by: Vec<&str> = ["pc", "login"].iter().filter_map(|k| d["updatedBy"][k].as_str()).filter(|t| !t.is_empty()).collect();
        let at: String = d["updatedAt"].as_str().unwrap_or("").chars().skip(5).take(11).collect();
        let who = [at.replacen('T', " ", 1).replacen('-', "/", 1), by.join("／")];
        let who = if defaults.is_empty() { String::new() } else { who.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ") };
        let keys = d["keys"].as_array().into_iter().flatten().filter_map(|k| k.as_str().map(str::to_string)).collect();
        Self { keys, defaults, who, can: d["canPublish"] == true }
    }

    /// この PC で覚えている物（名前 → 字）。
    pub fn current(&self, ui_state: &Value) -> Map<String, Value> {
        self.keys.iter().filter_map(|k| ui_state["keys"][k].as_str().map(|t| (k.clone(), t.into()))).collect()
    }

    /// 書き出す 1 件ずつ。
    pub fn items(&self, ui_state: &Value) -> Vec<Value> {
        self.current(ui_state).into_iter().map(|(k, v)| json!({"key": k, "value": v})).collect()
    }

    /// 読んだ物のうち、表示の設定の名前だけ。
    pub fn chosen(&self, items: &[Value]) -> Result<Map<String, Value>, String> {
        let one = |x: &Value| {
            let k = x["key"].as_str().filter(|k| self.keys.iter().any(|n| n == k))?;
            x["value"].is_string().then(|| (k.to_string(), x["value"].clone()))
        };
        let out: Map<String, Value> = items.iter().filter_map(one).collect();
        if out.is_empty() {
            return Err("このファイルには、一覧の表示の設定が入っていません".into());
        }
        Ok(out)
    }
}

/* ---- 並び・まとめ（{levels, heads, suppress, sorts}） ---- */

/// 読んだ 1 件を、覚えの 2 つ（まとめる段・見出しで決めた並べ替え）に直す。have に無い列は飛ばし、その数も返す。
fn clean(b: &Value, have: impl Fn(&str) -> bool) -> (Value, Vec<Value>, usize) {
    let mut skipped = 0;
    let mut take = |k: &str, dirs: &[&'static str], lot: bool| -> Vec<Value> {
        let all = b[k].as_array().into_iter().flatten().filter(|x| x["column"].as_str().is_some_and(|c| !c.is_empty()));
        let mut out = Vec::new();
        for x in all.take(MAX_SORTS) {
            if !have(x["column"].as_str().unwrap_or("")) {
                skipped += 1;
                continue;
            }
            let dir = dirs.iter().find(|d| x["dir"] == **d).unwrap_or(&"asc");
            let mut one = json!({"column": x["column"], "dir": dir});
            if lot {
                one["lot"] = Value::Bool(x["lot"] == true);
            }
            out.push(one);
        }
        out
    };
    let (levels, sorts) = (take("levels", &["desc", "first"], true), take("sorts", &["desc"], false));
    (json!({"levels": levels, "heads": b["heads"] != false, "suppress": b["suppress"] == true}), sorts, skipped)
}

/// 同じ元のほかの表も覚えていれば、その表の名。
pub fn other_orders(ui_state: &Value, here: &str) -> Vec<String> {
    let id = super::source::id_of;
    let ours = |t: &&String| *t != here && id(t) == id(here);
    memo(ui_state, ARRANGE).as_object().into_iter().flat_map(Map::keys).filter(ours).cloned().collect()
}

/// 覚えている表 1 つの、書き出す 1 件。
pub fn order_item(ui_state: &Value, table: &str) -> Value {
    let mut b = memo(ui_state, ARRANGE)[table].clone();
    if !b.is_object() {
        b = json!({});
    }
    b["sorts"] = memo(ui_state, SORTS)[table].clone();
    let (mut body, sorts, _) = clean(&b, |_| true);
    body["sorts"] = Value::Array(sorts);
    json!({"target": table, "body": body})
}

/// 読み込んだ並び・まとめ。
#[derive(Debug, PartialEq)]
pub struct Orders {
    /// 書き直す覚え（まとめる段・並べ替え）
    pub arrange: Value,
    pub sorts: Value,
    /// この表の分もあったか
    pub own: bool,
    /// 読んだ結果の添え書き（言うことが無ければ空）
    pub say: String,
}

/// 読んだ物を覚えに入れる（ほかの表の分は、その表を開いたときに効く）。
pub fn take_orders(ui_state: &Value, items: &[Value], here: &str, names: &[String]) -> Orders {
    let map = |k: &str| memo(ui_state, k).as_object().cloned().unwrap_or_default();
    let (mut arrange, mut sorts) = (map(ARRANGE), map(SORTS));
    let mut keep = |t: &str, (a, s, _): (Value, Vec<Value>, usize)| {
        arrange.insert(t.into(), a);
        if s.is_empty() {
            sorts.remove(t);
        } else {
            sorts.insert(t.into(), Value::Array(s));
        }
    };
    let (own, rest) = mine(items, here);
    let n = rest.len();
    for (t, b) in rest {
        keep(t, clean(b, |_| true));
    }
    let mut say = match own {
        Some(b) => {
            let c = clean(b, |c| names.iter().any(|n| n == c));
            let skipped = c.2;
            keep(here, c);
            if skipped > 0 {
                format!("この表に無い {skipped} 列ぶんは飛ばしました。")
            } else {
                String::new()
            }
        }
        None => format!("この表「{here}」の分は入っていません。"),
    };
    if n > 0 {
        say += &format!("ほかの表の {n} 件は、その表を開いたときに効きます。");
    }
    Orders { arrange: Value::Object(arrange), sorts: Value::Object(sorts), own: own.is_some(), say }
}

/* ---- 表示列 ---- */

/// 読み込んだ表示列: この一覧の分（下書きに当てる）と、ほかの一覧の分を足した覚え（無ければ None）。
pub fn take_columns<'a>(all: &Value, items: &'a [Value], here: &str) -> (Option<&'a Value>, Option<Value>) {
    let (own, rest) = mine(items, here);
    if rest.is_empty() {
        return (own, None);
    }
    let mut m = all.as_object().cloned().unwrap_or_default();
    for (t, b) in rest {
        m.insert(t.into(), Layout::from_value(b.clone()).full());
    }
    (own, Some(Value::Object(m)))
}

/// 表示列を読んだ結果の添え書き（rest はほかの一覧の分の数）。
pub fn columns_words(own: bool, skipped: usize, rest: usize) -> String {
    let mut out =
        String::from(if own { "「保存」を押すと確定します。" } else { "この一覧の分は入っていません。" });
    if skipped > 0 {
        out += &format!("この一覧に無い {skipped} 列ぶんは飛ばしました。");
    }
    if rest > 0 {
        out += &format!("ほかの一覧の {rest} 件は、その一覧を開いたときに効きます。");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui(keys: &[(&str, Value)]) -> Value {
        json!({"keys": keys.iter().map(|(k, v)| (k.to_string(), Value::String(v.to_string()))).collect::<Map<_, _>>()})
    }

    #[test]
    fn a_file_says_what_is_wrong() {
        let t = write(ORDER, &[json!({"target": "a"})], "2026-12-28T00:00:00.000Z");
        assert!(t.starts_with("{\n \"kind\": \"tpa-lotlist-arrange\",\n \"version\": 1,"), "{t}");
        assert_eq!(read(&format!("\u{feff}{t}"), "x.json", Some(ORDER), "並び・まとめ").unwrap(), [json!({"target": "a"})]);
        let no = |t: &str, k| read(t, "x.json", k, "並び・まとめ").unwrap_err();
        assert_eq!(no("{", Some(ORDER)), "「x.json」は設定ファイルとして読めません");
        assert_eq!(no(&t, Some(PROFILE)), "「x.json」は並び・まとめの設定ファイルではありません");
        assert_eq!(no("null", None), "「x.json」は並び・まとめの設定ファイルではありません");
        assert_eq!(no("{\"items\":[null,1]}", None), "「x.json」に並び・まとめの設定が入っていません");
    }

    #[test]
    fn only_display_names_are_taken() {
        let d = json!({"keys": ["a", "b"], "defaults": {"a": "1"}, "updatedAt": "2026-10-08T09:05:33", "updatedBy": {"pc": "PC-01", "login": "user"}, "canPublish": true});
        let p = Profile::of(&d);
        assert_eq!((p.who.as_str(), p.can), ("10/08 09:05 PC-01／user", true));
        assert_eq!(Profile::of(&json!({"updatedAt": "2026-10-08T09:05:33"})).who, "");
        let ui = json!({"keys": {"b": "2", "other": "3"}});
        assert_eq!(p.items(&ui), [json!({"key": "b", "value": "2"})]);
        let got = p.chosen(&[json!({"key": "a", "value": "9"}), json!({"key": "b", "value": 1}), json!({"key": "other", "value": "3"})]);
        assert_eq!(Value::Object(got.unwrap()), json!({"a": "9"}));
        assert!(p.chosen(&[json!({"key": "other", "value": "3"})]).is_err());
    }

    #[test]
    fn orders_skip_columns_the_table_lacks() {
        let ui = ui(&[(ARRANGE, json!({"t": {"levels": []}, "old": {"levels": []}, "wl:x:t": {}})), (SORTS, json!({"t": [1], "u": [2]}))]);
        assert_eq!(other_orders(&ui, "t"), ["old"]);
        let body = json!({"levels": [{"column": "A", "dir": "first", "lot": true}, {"column": "Z"}, {"column": ""}], "suppress": true, "sorts": [{"column": "B", "dir": "desc"}, {"column": "Y"}]});
        let items = [json!({"target": "u", "body": {"levels": [{"column": "Q", "dir": "?"}]}}), json!({"target": "t", "body": body})];
        let got = take_orders(&ui, &items, "t", &["A".into(), "B".into()]);
        assert!(got.own);
        assert_eq!(got.say, "この表に無い 2 列ぶんは飛ばしました。ほかの表の 1 件は、その表を開いたときに効きます。");
        assert_eq!(got.arrange["t"], json!({"levels": [{"column": "A", "dir": "first", "lot": true}], "heads": true, "suppress": true}));
        assert_eq!(got.arrange["u"]["levels"], json!([{"column": "Q", "dir": "asc", "lot": false}]));
        assert_eq!(got.arrange["old"], json!({"levels": []}));
        assert_eq!(got.sorts, json!({"t": [{"column": "B", "dir": "desc"}]}));
        // この表の名の分が無くても、1 件だけならこの表に当てる。2 件以上なら当てない
        assert!(take_orders(&ui, &[json!({"target": "x", "body": {}})], "t", &[]).own);
        let two = [json!({"target": "x", "body": {}}), json!({"target": "y", "body": {}})];
        assert_eq!(
            take_orders(&ui, &two, "t", &[]).say,
            "この表「t」の分は入っていません。ほかの表の 2 件は、その表を開いたときに効きます。"
        );
    }

    #[test]
    fn columns_of_other_lists_are_kept_whole() {
        let items = [
            json!({"target": "lotlist:t", "body": {"hidden": ["A"]}}),
            json!({"target": "worklog:x", "body": {"hidden": ["B"], "junk": 1}}),
        ];
        let (own, all) = take_columns(&json!({"lotlist:t": {"order": ["Q"]}}), &items, "lotlist:t");
        assert_eq!(own.unwrap(), &json!({"hidden": ["A"]}));
        let all = all.unwrap();
        assert_eq!(all["lotlist:t"], json!({"order": ["Q"]}));
        assert_eq!(
            (&all["worklog:x"]["hidden"], &all["worklog:x"]["junk"], &all["worklog:x"]["widths"]),
            (&json!(["B"]), &Value::Null, &json!({}))
        );
        assert_eq!(columns_words(true, 2, 0), "「保存」を押すと確定します。この一覧に無い 2 列ぶんは飛ばしました。");
        assert_eq!(columns_words(false, 0, 2), "この一覧の分は入っていません。ほかの一覧の 2 件は、その一覧を開いたときに効きます。");
    }
}
