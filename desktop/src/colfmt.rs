//! 列の書式（段 G3-4a。今の画面の lotlist-columns.js の formatValue・parseDateTime・formatDate・formatSummary と同じ字）。
//! 読めない値は元の字のまま出す（書式のせいで値が消えない）。覚えは layout.v1 の formats[列] の {kind, decimals, thousands, pattern, prefix, suffix}。

use crate::jsnum;
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, Timelike};
use serde_json::{json, Value};

pub const KINDS: [(&str, &str); 4] = [("", "そのまま"), ("number", "数値"), ("datetime", "日付・時刻"), ("text", "文字")];
pub const PATTERNS: [&str; 8] =
    ["yyyy/MM/dd", "yyyy/MM/dd HH:mm", "yyyy/MM/dd HH:mm:ss", "yy/MM/dd HH:mm", "MM/dd", "M月d日", "yyyy年M月d日(ddd)", "HH:mm"];
/// 選べる小数の桁（0〜）と、日付の形・単位の字の長さの上限
pub const DECIMALS: usize = 6;
const LONG: usize = 60;
const UNIT: usize = 8;
const DOW: [&str; 7] = ["日", "月", "火", "水", "木", "金", "土"];

/// 頭の数字を min〜max 字ぶん読む（返すのは数と残り）。
fn digits(s: &str, min: usize, max: usize) -> Option<(u32, &str)> {
    let n = s.bytes().take(max).take_while(u8::is_ascii_digit).count();
    (n >= min).then(|| (s[..n].parse().unwrap_or(0), &s[n..]))
}

fn one<'a>(s: &'a str, of: &[char]) -> Option<&'a str> {
    s.strip_prefix(of)
}

/// 「8:15」「08:15:30」（返すのは秒と残り）。
fn clock(s: &str) -> Option<(i64, &str)> {
    let (h, s) = digits(s, 1, 2)?;
    let (m, s) = digits(one(s, &[':'])?, 2, 2)?;
    let (sec, s) = one(s, &[':']).and_then(|s| digits(s, 2, 2)).unwrap_or((0, s));
    Some((i64::from(h * 3600 + m * 60 + sec), s))
}

/// 日付の後ろの時刻（間に空きか T が 1 つ以上）。
fn after(s: &str, gap: fn(char) -> bool) -> Option<(i64, &str)> {
    let t = s.trim_start_matches(gap);
    (t.len() < s.len()).then(|| clock(t)).flatten()
}

/// 日付・時刻に読む。形は、今の画面と同じ 4 つ（2026/1/2・26-01-02・20260102・12:34）。無い日（2 月 30 日）は読まない。
pub fn parse(v: &str) -> Option<NaiveDateTime> {
    let s = v.trim();
    let (sep, gap) = (['/', '-', '.'], |c: char| c == ' ' || c == 'T');
    let ymd = |y: usize, seps: [&[char]; 2]| {
        let (y, s) = digits(s, y, y)?;
        let (m, s) = digits(one(s, seps[0])?, 1, 2)?;
        let (d, s) = digits(one(s, seps[1])?, 1, 2)?;
        Some(((y, m, d), s))
    };
    // 4 桁の年は、後ろに続く字があっても読む
    let long = ymd(4, [&['/', '-', '.', '年'], &['/', '-', '.', '月']]).map(|(d, s)| {
        let s = s.strip_prefix('日').unwrap_or(s);
        (d, after(s, gap).map_or(0, |t| t.0))
    });
    // 2 桁の年と 8 桁の数字は、終わりまで合うときだけ
    let whole = |d, s: &str, gap| match s {
        "" => Some((d, 0)),
        _ => after(s, gap).filter(|t| t.1.is_empty()).map(|t| (d, t.0)),
    };
    let short = || ymd(2, [&sep, &sep]).and_then(|(d, s)| whole(d, s, gap));
    let solid = || {
        let (y, s) = digits(s, 4, 4)?;
        let (m, s) = digits(s, 2, 2)?;
        let (d, s) = digits(s, 2, 2)?;
        whole((y, m, d), s, char::is_whitespace)
    };
    if let Some(((y, m, d), sec)) = long.or_else(short).or_else(solid) {
        let y = if y < 100 { y + 2000 } else { y };
        // JavaScript の Date と同じく、はみ出した日と時は先へ送り、月が変われば読まない
        let t = NaiveDate::from_ymd_opt(y as i32, m, 1)?.and_hms_opt(0, 0, 0)? + Duration::days(i64::from(d) - 1) + Duration::seconds(sec);
        return (t.month() == m).then_some(t);
    }
    let (sec, rest) = clock(s)?;
    rest.is_empty().then(|| NaiveDate::from_ymd_opt(2000, 1, 1)?.and_hms_opt(0, 0, 0)?.checked_add_signed(Duration::seconds(sec)))?
}

/// 日付を形（yyyy・MM・ddd…。'…' の中はそのまま）の字に。
pub fn date_text(t: NaiveDateTime, pattern: &str) -> String {
    const TOKENS: [&str; 17] = ["yyyy", "yy", "MM", "M", "dddd", "ddd", "dd", "d", "HH", "H", "hh", "h", "mm", "m", "ss", "s", "tt"];
    let mut out = String::new();
    let mut s = if pattern.is_empty() { PATTERNS[0] } else { pattern };
    while let Some(c) = s.chars().next() {
        if let Some((lit, rest)) = s.strip_prefix('\'').and_then(|s| s.split_once('\'')) {
            out.push_str(lit);
            s = rest;
            continue;
        }
        let Some(k) = TOKENS.iter().find(|k| s.starts_with(**k)) else {
            out.push(c);
            s = &s[c.len_utf8()..];
            continue;
        };
        let (h, dow) = (t.hour(), DOW[t.weekday().num_days_from_sunday() as usize]);
        let half = if h % 12 == 0 { 12 } else { h % 12 };
        out.push_str(&match *k {
            "yyyy" => t.year().to_string(),
            "yy" => format!("{:02}", t.year() % 100),
            "MM" => format!("{:02}", t.month()),
            "M" => t.month().to_string(),
            "dddd" => format!("{dow}曜日"),
            "ddd" => dow.into(),
            "dd" => format!("{:02}", t.day()),
            "d" => t.day().to_string(),
            "HH" => format!("{h:02}"),
            "H" => h.to_string(),
            "hh" => format!("{half:02}"),
            "h" => half.to_string(),
            "mm" => format!("{:02}", t.minute()),
            "m" => t.minute().to_string(),
            "ss" => format!("{:02}", t.second()),
            "s" => t.second().to_string(),
            _ => if h < 12 { "午前" } else { "午後" }.into(),
        });
        s = &s[k.len()..];
    }
    out
}

fn word<'a>(f: &'a Value, k: &str) -> &'a str {
    f[k].as_str().unwrap_or("")
}

/// 決めた小数の桁（字でも数でも覚えてある。決めていなければ None）。
pub fn decimals(f: &Value) -> Option<usize> {
    match &f["decimals"] {
        Value::String(t) => t.trim().parse().ok(),
        v => v.as_u64().map(|n| n as usize),
    }
}

/// 数の字を JavaScript の Number と同じに読む（「,」は抜く。数えられない物は None）。0x10 だけは読まない（品番の字が 16 に化けるため）。
fn number(raw: &str) -> Option<f64> {
    let t = raw.replace(',', "");
    let t = t.trim();
    let plain = t.bytes().all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b));
    if t.is_empty() {
        return Some(0.);
    }
    plain.then(|| t.parse::<f64>().ok()).flatten().filter(|v| v.is_finite())
}

/// その種類で読める値か（文字は何でも読める）。
pub fn reads(kind: &str, raw: &str) -> bool {
    match kind {
        "number" => number(raw).is_some(),
        "datetime" => parse(raw).is_some(),
        _ => true,
    }
}

/// 値の字に書式を当てた字。
pub fn apply(f: &Value, raw: &str) -> String {
    let wrap = |x: &str| format!("{}{x}{}", word(f, "prefix"), word(f, "suffix"));
    if raw.trim().is_empty() {
        return raw.into();
    }
    match word(f, "kind") {
        "number" => number(raw).map(|v| {
            let t = decimals(f).map_or_else(|| jsnum::upto(v, 20), |n| jsnum::fixed(v, n));
            wrap(&if f["thousands"] == true { t } else { t.replace(',', "") })
        }),
        "datetime" => parse(raw).map(|t| wrap(&date_text(t, word(f, "pattern")))),
        "text" => Some(wrap(raw.trim())),
        _ => None,
    }
    .unwrap_or_else(|| raw.into())
}

/// 段の見出しに出す、いまの書式（決めていなければ空）。
pub fn summary(f: &Value) -> String {
    let (pre, suf) = (word(f, "prefix"), word(f, "suffix"));
    let unit = !pre.is_empty() || !suf.is_empty();
    match word(f, "kind") {
        "" => String::new(),
        "number" => {
            let mut t = String::from("数値");
            if let Some(n) = decimals(f) {
                t += &format!("・小数{n}桁");
            }
            if f["thousands"] == true {
                t += "・3桁区切り";
            }
            if unit {
                t += &format!("・単位 {pre}〜{suf}");
            }
            t
        }
        "datetime" => format!("日付・時刻（{}）", Some(word(f, "pattern")).filter(|p| !p.is_empty()).unwrap_or(PATTERNS[0])),
        _ if unit => format!("文字（{pre}〜{suf}）"),
        _ => "文字".into(),
    }
}

/// 書式の項を 1 つ替える（種類を「そのまま」にしたら None: 書式ごと消す）。
pub fn changed(f: &Value, k: &str, v: Value) -> Option<Value> {
    let cut = |v: &Value, n: usize| json!(v.as_str().unwrap_or("").chars().take(n).collect::<String>());
    let mut f = if f.is_object() { f.clone() } else { json!({}) };
    f[k] = match k {
        "prefix" | "suffix" => cut(&v, UNIT),
        "pattern" if v.as_str().is_none_or(str::is_empty) => json!(PATTERNS[0]),
        "pattern" => cut(&v, LONG),
        _ => v,
    };
    if f["kind"] == "datetime" && word(&f, "pattern").is_empty() {
        f["pattern"] = json!(PATTERNS[0]);
    }
    (!word(&f, "kind").is_empty()).then_some(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_read_as_the_format_says() {
        let n = |f: Value, v: &str| apply(&f, v);
        let num = |d: Value, t: bool| json!({"kind": "number", "decimals": d, "thousands": t});
        assert_eq!(n(num(json!("2"), true), "1234.565"), "1,234.57", "ちょうど半分は 0 から遠い方へ");
        assert_eq!(n(num(json!(0), false), "1234.5"), "1235");
        assert_eq!(n(num(json!(""), false), "1,234.50"), "1234.5");
        assert_eq!(n(json!({"kind": "number", "prefix": "¥", "suffix": "円"}), "1e3"), "¥1000円");
        for bad in ["abc", "0x10", "12a", "1e400"] {
            assert_eq!(n(num(json!("1"), false), bad), bad, "読めない値は元のまま");
        }
        assert_eq!((n(num(json!("1"), false), ""), n(json!({"kind": "number", "suffix": "mm"}), " ")), (String::new(), " ".into()));
        let d = |p: &str, v: &str| apply(&json!({"kind": "datetime", "pattern": p}), v);
        assert_eq!(d("yyyy年M月d日(ddd)", "2026-01-02T08:15:00"), "2026年1月2日(金)");
        assert_eq!(d("yy/MM/dd HH:mm", "20260102 8:05"), "26/01/02 08:05");
        assert_eq!(d("dddd tt h時'dd'", "26.1.2 13:05"), "金曜日 午後 1時dd");
        assert_eq!(d("HH:mm:ss", "8:05"), "08:05:00");
        assert_eq!(d("", "2025年11月5日"), "2025/11/05");
        for bad in ["2026/02/30", "2026/13/1", "26/1/2 あ", "20260102T08:15", "8:5", "0"] {
            assert_eq!(d("MM/dd", bad), bad, "読めない日付は元のまま");
        }
        assert_eq!(d("MM/dd HH", "2026/01/02あ"), "01/02 00", "4 桁の年は、後ろに字が続いても読む");
        assert_eq!(apply(&json!({"kind": "text", "suffix": "号"}), " A "), "A号");
    }

    #[test]
    fn a_format_changes_one_part_and_goes_away_as_it_is() {
        let f = changed(&Value::Null, "kind", json!("datetime")).unwrap();
        assert_eq!(summary(&f), "日付・時刻（yyyy/MM/dd）");
        assert_eq!(changed(&f, "pattern", json!("")).unwrap()["pattern"], PATTERNS[0]);
        assert_eq!(changed(&f, "kind", json!("")), None);
        let f = changed(&json!({"kind": "number", "x": 1}), "suffix", json!("123456789")).unwrap();
        assert_eq!((&f["suffix"], &f["x"]), (&json!("12345678"), &json!(1)), "長さを切り、知らない項は残す");
        let f = json!({"kind": "number", "decimals": "2", "thousands": true, "suffix": "kg"});
        assert_eq!(summary(&f), "数値・小数2桁・3桁区切り・単位 〜kg");
        assert_eq!((summary(&json!({"kind": "text"})), summary(&Value::Null)), ("文字".into(), String::new()));
    }
}
