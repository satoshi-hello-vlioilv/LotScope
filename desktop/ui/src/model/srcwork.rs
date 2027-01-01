//! 実績の設備の登録の決まり: 段の要約・直すこと・表の行・探し直した結果の言葉。

use super::fmt;
use super::srcform::{Bit, Look};
use serde::Serialize;
use serde_json::Value;

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn bit(look: Look, text: String) -> Bit {
    Bit { look, text, tip: String::new() }
}

/// 段の見出しの要約（wl: 読んだ登録。読む前は数だけ）。
pub fn summary(src: &Value, wl: Option<&Value>, warns: Vec<Bit>) -> Vec<Bit> {
    let Some(d) = wl else {
        let n = src["equipCount"].as_i64().map_or("-".to_string(), |n| n.to_string());
        return std::iter::once(bit(Look::Plain, format!("{n} 台を表示"))).chain(warns).collect();
    };
    let list = arr(&d["items"]);
    let shown = list.iter().filter(|x| x["visible"] == true).count();
    let mut out = vec![bit(Look::Bold, format!("{} 台", list.len())), bit(Look::Plain, format!("（表示 {shown}）"))];
    out.extend(warns);
    out.extend(super::sources::skip_tag(arr(&d["skipped"])).map(|(text, tip)| Bit { look: Look::Warn, text, tip }));
    for x in list {
        if x["state"] == "missing" {
            out.push(bit(Look::Miss, format!("{} 見つからない", s(x, "name"))));
        } else if x["stale"] == true {
            out.push(bit(Look::Warn, format!("{} 古い", s(x, "name"))));
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Tone {
    Bad,
    Warn,
    Plain,
}

/// 次の手。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub enum Next {
    /// 読めない行の面を開く
    Skips,
    /// 接続の欄で直す（欄）
    Conn(String),
    /// 結ぶファイルを選ぶ（行）
    Relink(i64),
    Scan,
}

/// 直すこと 1 つ。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Todo {
    pub tag: String,
    pub tone: Tone,
    pub text: String,
    /// 添え書き（次の手が無いとき）
    pub note: String,
    pub next: Option<(String, Next)>,
}

/// 直すことの全部（無ければ空）。
pub fn todos(d: &Value, can: bool) -> Vec<Todo> {
    let one = |tag: &str, tone, text: String, next: Option<(&str, Next)>| Todo {
        tag: tag.into(),
        tone,
        text,
        note: String::new(),
        next: next.map(|(t, n)| (t.into(), n)),
    };
    let mut out = Vec::new();
    let skipped = arr(&d["skipped"]);
    if !skipped.is_empty() {
        let few: Vec<String> = skipped.iter().take(3).map(|x| format!("{} 行目（{}）", x["row"], s(x, "why"))).collect();
        let stop = if skipped.iter().any(|x| x["why"] == "表でない行") {
            "表でない行がある間は、どの行の直す・並べ替え・探し直し・登録を消すも止めています"
        } else {
            "この行に当たる直す・並べ替え・探し直しを止めています"
        };
        let text = format!("work_log_files.json の {}{}。{stop}", few.join("・"), if skipped.len() > 3 { " ほか" } else { "" });
        out.push(one("読めない行", Tone::Bad, text, Some(("理由と消し方", Next::Skips))));
    }
    for w in arr(&d["settingsWarn"]) {
        let next = Some(("接続の欄で直す", Next::Conn(s(w, "field").into())));
        out.push(one(&format!("{}が数でない", s(w, "label")), Tone::Warn, s(w, "text").into(), next));
    }
    if !s(d, "error").is_empty() {
        return out;
    }
    let (items, loose) = (arr(&d["items"]), arr(&d["new"]));
    for x in items.iter().filter(|x| x["state"] == "missing") {
        let next = (can && !loose.is_empty()).then(|| ("結ぶファイルを選ぶ", Next::Relink(x["id"].as_i64().unwrap_or(0))));
        let mut t = one("見つからない", Tone::Bad, format!("{}: {} がフォルダにありません", s(x, "name"), s(x, "file")), next);
        if t.next.is_none() {
            t.note = "名前が変わったか、消されました".into();
        }
        out.push(t);
    }
    for x in items.iter().filter(|x| x["stale"] == true) {
        let text = format!(
            "{}: {} 時間、更新されていません（ファイルを書く元のアプリ・仕組みが止まっていないか確かめてください）",
            s(x, "name"),
            hours(x)
        );
        out.push(one("古い", Tone::Warn, text, None));
    }
    for (st, tag, tail, fix) in [
        ("renamed", "名前が変わった", "同じファイルをたどって読んでいます", "登録の名前を直す"),
        ("reformed", "形式が変わった", "同じ設備として読んでいます（キー・設備名・表・備考はそのまま）", "登録のファイルを直す"),
    ] {
        let v: Vec<String> =
            items.iter().filter(|x| x["state"] == st).map(|x| format!("{}（{} → {}）", s(x, "name"), s(x, "file"), s(x, "now"))).collect();
        if !v.is_empty() {
            out.push(one(tag, Tone::Warn, format!("{}。{tail}", v.join("・")), can.then_some((fix, Next::Scan))));
        }
    }
    if !loose.is_empty() {
        let names: Vec<&str> = loose.iter().map(|f| s(f, "equipment")).collect();
        let text = format!("{} 個（{}）", loose.len(), names.join("・"));
        out.push(one("登録していない", Tone::Plain, text, can.then_some(("設備として足す", Next::Scan))));
    }
    out
}

fn hours(x: &Value) -> i64 {
    x["ageHours"].as_f64().unwrap_or(0.).round() as i64
}

/// 表の 1 行。
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    pub id: i64,
    pub key: String,
    pub name: String,
    pub file: String,
    /// 札（字・調子・説明）
    pub tags: Vec<(String, Tone, String)>,
    pub at: String,
    pub size: String,
    pub table: String,
    pub on: bool,
    /// 結ぶファイルを選べる
    pub relink: bool,
}

pub fn lines(d: &Value, can: bool) -> Vec<Line> {
    let loose = !arr(&d["new"]).is_empty();
    let one = |x: &Value| {
        let (file, now) = (s(x, "file"), s(x, "now"));
        let mut tags = Vec::new();
        let mut add = |t: &str, tone, tip: String| tags.push((t.to_string(), tone, tip));
        if x["stale"] == true {
            add(
                "古い",
                Tone::Warn,
                format!("{} 時間、更新されていません（元のアプリ・ファイルを書く仕組みが止まっていないか確かめてください）", hours(x)),
            );
        }
        match s(x, "state") {
            "ok" => {}
            "renamed" => add(
                "名前が変わった",
                Tone::Warn,
                format!("登録の名前「{file}」→ いま「{now}」。同じファイルをたどって読みます（「探す」で登録の名前も直ります）"),
            ),
            "reformed" => add(
                "形式が変わった",
                Tone::Warn,
                format!("登録のファイル「{file}」→ いま「{now}」（拡張子だけ違う）。同じ設備として読みます（「探す」で登録のファイルも直ります。キー・設備名・表・備考はそのまま）"),
            ),
            "missing" => add("見つからない", Tone::Bad, format!("「{file}」がフォルダにありません。結ぶファイルを選び直してください")),
            _ => add("確かめられない", Tone::Plain, "フォルダに届きません".into()),
        }
        Line {
            id: x["id"].as_i64().unwrap_or(0),
            key: s(x, "key").into(),
            name: s(x, "name").into(),
            file: if now.is_empty() { file } else { now }.into(),
            relink: can && loose && x["state"] == "missing",
            tags,
            at: x["mtime"].as_f64().filter(|t| *t > 0.).map_or("-".into(), stamp),
            size: x["size"].as_f64().map_or("-".into(), |b| format!("{:.1} MB", b / 1048576.)),
            table: s(x, "table").into(),
            on: x["visible"] == true,
        }
    };
    arr(&d["items"]).iter().map(one).collect()
}

fn stamp(t: f64) -> String {
    use chrono::{Local, TimeZone};
    Local.timestamp_opt(t as i64, 0).single().map(|d| d.format("%Y/%m/%d %H:%M").to_string()).unwrap_or_default()
}

/// 設備の数の段（字・調子）。
pub fn tally(d: &Value) -> Vec<(String, Tone)> {
    let list = arr(&d["items"]);
    let n = |f: &dyn Fn(&Value) -> bool| list.iter().filter(|x| f(x)).count();
    let shown = n(&|x| x["visible"] == true);
    let mut out = vec![(format!("表示 {shown}"), Tone::Plain)];
    for (k, word, tone) in [
        (n(&|x| x["state"] == "missing"), "見つからない", Tone::Bad),
        (n(&|x| x["stale"] == true), "古い", Tone::Warn),
        (list.len() - shown, "表示しない", Tone::Plain),
    ] {
        if k > 0 {
            out.push((format!("{word} {k}"), tone));
        }
    }
    out
}

/// 探し直した結果の言葉と、気を付けることがあるか。
pub fn scanned(k: &Value) -> (String, bool) {
    let names = |v: &Value| arr(v).iter().filter_map(Value::as_str).collect::<Vec<_>>().join("・");
    let mut out = vec![format!("ファイル {} 個を見つけました", fmt::num(k["files"].as_f64().unwrap_or(0.)))];
    let n = |f: &str| arr(&k[f]).len();
    if n("added") > 0 {
        out.push(format!("新しく {} 台を足しました（{}）", n("added"), names(&k["added"])));
    }
    if n("renamed") > 0 {
        let v: Vec<String> = arr(&k["renamed"]).iter().map(|x| format!("{} → {}", s(x, "from"), s(x, "to"))).collect();
        out.push(format!("名前が変わった {} 台をたどりました（{}）", v.len(), v.join("・")));
    }
    if n("reformed") > 0 {
        let v: Vec<String> = arr(&k["reformed"]).iter().map(|x| format!("{}: {} → {}", s(x, "name"), s(x, "from"), s(x, "to"))).collect();
        out.push(format!("形式が変わった {} 台を同じ設備に結びました（{}。キー・設備名・表・備考はそのまま）", v.len(), v.join("・")));
    }
    if n("missing") > 0 {
        out.push(format!("見つからない {} 台（{}）: 表の選択で結ぶファイルを選び直せます", n("missing"), names(&k["missing"])));
    }
    (format!("✓ {}", out.join("。")), n("missing") > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn x(name: &str, more: Value) -> Value {
        let mut v = json!({"id": 1, "key": name, "name": name, "file": format!("実績_{name}.sqlite3"), "now": "", "state": "ok", "stale": false,
            "visible": true, "mtime": null, "size": null, "table": "", "ageHours": 0});
        for (k, n) in more.as_object().unwrap() {
            v[k] = n.clone();
        }
        v
    }

    fn all() -> Value {
        json!({"error": "", "new": [], "items": [x("A", json!({})), x("B", json!({"stale": true, "ageHours": 40.4})),
            x("C", json!({"state": "missing", "id": 7, "visible": false})), x("D", json!({"state": "renamed", "now": "D2.sqlite3"}))]})
    }

    /// 直すことは、見つからない → 古い → たどった物の順。結べるファイルがあるときだけ、次の手を出す。
    #[test]
    fn a_missing_file_offers_the_next_step() {
        let mut d = all();
        let t = todos(&d, true);
        assert_eq!(t.iter().map(|t| t.tag.as_str()).collect::<Vec<_>>(), ["見つからない", "古い", "名前が変わった"]);
        assert!(t[0].next.is_none() && !t[0].note.is_empty() && t[1].text.starts_with("B: 40 時間"));
        d["new"] = json!([{"file": "実績_E.sqlite3", "equipment": "E"}]);
        let t = todos(&d, true);
        assert_eq!(t[0].next, Some(("結ぶファイルを選ぶ".into(), Next::Relink(7))));
        assert_eq!(t[3].next, Some(("設備として足す".into(), Next::Scan)));
        assert!(todos(&d, false).iter().all(|t| t.next.is_none()) && lines(&d, true)[2].relink && !lines(&d, false)[2].relink);
    }

    /// フォルダに届かない間は、ファイルの有無を言わない。読めない行は届かなくても言う。
    #[test]
    fn an_unreachable_folder_hides_file_words() {
        let mut d = all();
        d["error"] = json!("届きません");
        assert!(todos(&d, true).is_empty());
        d["skipped"] = json!([{"row": 3, "why": "表でない行"}]);
        let t = todos(&d, true);
        assert!(t.len() == 1 && t[0].text.contains("どの行の直す"));
    }

    /// 見出しの要約は、台数と、直すことのある設備の名。
    #[test]
    fn a_summary_names_the_troubled() {
        let w: Vec<String> = summary(&json!({}), Some(&all()), Vec::new()).into_iter().map(|b| b.text).collect();
        assert_eq!(w, ["4 台", "（表示 3）", "B 古い", "C 見つからない"]);
        assert_eq!(summary(&json!({"equipCount": 12}), None, Vec::new())[0].text, "12 台を表示");
        assert_eq!(tally(&all()).iter().map(|t| t.0.as_str()).collect::<Vec<_>>(), ["表示 3", "見つからない 1", "古い 1", "表示しない 1"]);
    }

    /// 探し直した結果は、起きたことだけを言う。
    #[test]
    fn a_scan_says_what_happened() {
        let (t, bad) = scanned(&json!({"files": 3, "added": ["E"], "renamed": [], "missing": []}));
        assert_eq!((t.as_str(), bad), ("✓ ファイル 3 個を見つけました。新しく 1 台を足しました（E）", false));
        assert!(scanned(&json!({"files": 0, "added": [], "renamed": [{"from": "a", "to": "b"}], "missing": ["C"]})).1);
    }
}
