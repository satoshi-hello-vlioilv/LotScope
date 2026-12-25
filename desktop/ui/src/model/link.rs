//! 合わせたデータどうしの計算の、画面を持たない決まり（段 G2c-4i。今の画面の dashboard-linkcalc.js）:
//! 式を読む・見せる・番号を付け直す・答えの添え書き。例: 不良率 ＝ ① 品質の不良本数 ÷ ② 作業実績の作業本数（% で出す）。
//! 計算そのものは窓（link_calc.rs）が行う。式の読み手は窓の num_expr。
//! 事例は人が書いた表 `program/tests/fixtures/link_expr_cases.json`（今の画面の tools/linkcalc-check.mjs も同じ表を流す）。

use super::panel::{arr, s};
use lotscope_core::layout_clean::SIDE_MARKS as MARKS;
use lotscope_core::num_expr;
use serde_json::Value;

/// 組める計算の数
pub const MAX: usize = 4;
/// 式に入れる字の札
pub const OPS: [&str; 6] = ["＋", "−", "×", "÷", "(", ")"];

/// よく使う計算（鍵・既定の名前・つなぐ字・% で出すか・小数の桁）。
pub const PRESETS: [(&str, &str, char, bool, u8); 5] = [
    ("rate", "率", '÷', true, 1),
    ("per", "1つあたり", '÷', false, 2),
    ("diff", "差", '−', false, 0),
    ("sum", "合計", '＋', false, 0),
    ("mul", "掛け算", '×', false, 2),
];

/// 番号の字（①〜④）→ 0 からの番号。
pub fn mark_at(c: char) -> Option<usize> {
    MARKS.iter().position(|m| m.starts_with(c))
}

/// 書いた字 → 番号の角かっこを外し、数・番号・かっこの間の x を掛け算にした形。
fn bare(src: &str) -> String {
    let cs: Vec<char> = MARKS.iter().fold(src.to_string(), |t, m| unbracket(&t, m)).chars().collect();
    let edge = |c: char, open: bool| {
        mark_at(c).is_some() || c.is_ascii_digit() || if open { matches!(c, '(' | '（') } else { matches!(c, ')' | '）') }
    };
    (0..cs.len())
        .map(|i| {
            let side = |mut it: Box<dyn Iterator<Item = &char> + '_>| it.find(|c| !c.is_whitespace()).copied();
            let x = matches!(cs[i], 'x' | 'X' | 'ｘ' | 'Ｘ')
                && side(Box::new(cs[..i].iter().rev())).is_some_and(|c| edge(c, false))
                && side(Box::new(cs[i + 1..].iter())).is_some_and(|c| edge(c, true));
            if x {
                '×'
            } else {
                cs[i]
            }
        })
        .collect()
}

/// ［ ① ］・[①] の角かっこを外す（中の空白も）。
fn unbracket(t: &str, m: &str) -> String {
    let (mut out, mut rest) = (String::new(), t);
    while let Some(at) = rest.find(m) {
        let (head, tail) = (&rest[..at], &rest[at + m.len()..]);
        let (h, l) = (head.trim_end(), tail.trim_start());
        match (h.strip_suffix(['[', '［']), l.strip_prefix([']', '］'])) {
            (Some(h), Some(l)) => {
                out.push_str(h);
                rest = l;
            }
            _ => {
                out.push_str(head);
                rest = tail;
            }
        }
        out.push_str(m);
    }
    out + rest
}

/// 式の見せ方: 字をそろえ（× ÷ ＋ −）、2 つをつなぐ演算子の前後を空ける。
pub fn show(src: &str) -> String {
    let mut out = String::new();
    let mut last = None;
    for c in bare(src).chars().filter(|c| !c.is_whitespace() && !matches!(c, '[' | ']')) {
        let c = match c {
            '+' => '＋',
            '-' | '－' | '–' => '−',
            '*' | '＊' | '✕' => '×',
            '/' | '／' => '÷',
            '（' => '(',
            '）' => ')',
            '．' => '.',
            '＾' => '^',
            '０'..='９' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            c => c,
        };
        let joins =
            matches!(c, '＋' | '−' | '×' | '÷' | '^') && last.is_some_and(|l: char| mark_at(l).is_some() || l.is_ascii_digit() || l == ')');
        if joins {
            out.extend([' ', c, ' ']);
        } else {
            out.push(c);
        }
        last = Some(c);
    }
    out.trim().to_string()
}

/// 覚える形（見せ方から空白を除いた字）。
pub fn tight(src: &str) -> String {
    show(src).split_whitespace().collect()
}

/// 式を確かめる（n … データの数）→ 覚える形か、直し方の言葉。
pub fn check(text: &str, n: usize) -> Result<String, String> {
    let b = bare(text);
    let over: Vec<&str> = MARKS.iter().skip(n).copied().filter(|m| b.contains(m)).collect();
    if b.trim().is_empty() {
        return Err("式が空です。①②と ＋−×÷ で書きます".into());
    }
    if !over.is_empty() {
        return Err(format!("{} のデータはありません", over.join("・")));
    }
    let names: Vec<String> = MARKS.iter().take(n).map(|m| m.to_string()).collect();
    let src = MARKS.iter().fold(b, |t, m| t.replace(m, &format!("[{m}]")));
    match num_expr::compile_with(&src, Some(&names), false) {
        Ok(_) => Ok(tight(text)),
        Err(e) if e.contains("使っていません") => Err("データの番号（①②…）がありません".into()),
        Err(e) if e.contains("途中で終わって") => Err("式が途中です（後ろにデータか数が要ります）".into()),
        Err(e) => {
            let e = MARKS.iter().fold(e, |t, m| t.replace(&format!("[{m}]"), m));
            Err(e.replacen("数か値", "データか数", 1).replacen("「*」", "「×」", 1).replacen("「/」", "「÷」", 1))
        }
    }
}

/// 式が使うデータの番号（0 から）。
pub fn uses(e: &str) -> Vec<usize> {
    MARKS.iter().enumerate().filter(|(_, m)| e.contains(**m)).map(|(i, _)| i).collect()
}

/// データを動かした・外したときの番号の付け直し（to: 前の番号 → 新しい番号。外したデータは None）。外したデータの所は空にする。
pub fn moved(e: &str, to: &dyn Fn(usize) -> Option<usize>) -> String {
    e.chars()
        .filter_map(|c| match mark_at(c) {
            Some(i) => to(i).and_then(|j| MARKS[j].chars().next()),
            None => Some(c),
        })
        .collect()
}

/// 番号の付け直し。外したデータを使う式は None。
pub fn renumber(e: &str, to: &dyn Fn(usize) -> Option<usize>) -> Option<String> {
    uses(e).iter().all(|i| to(*i).is_some()).then(|| moved(e, to))
}

/// よく使う計算の既定の名前（title … ①の名前。「不良本数」なら率の名は「不良率」）。
pub fn preset_name(key: &str, title: &str) -> String {
    let stem = (key == "rate").then(|| stem_of(title)).flatten();
    match (stem, key) {
        (Some(t), _) => format!("{t}率"),
        (_, "mul") => "積".into(),
        _ => PRESETS.iter().find(|x| x.0 == key).unwrap_or(&PRESETS[0]).1.into(),
    }
}

/// 数の名前の頭（「不良の本数」→「不良」。20 字まで）。いちばん短い頭を取る（JS の {1,20}? と同じ）。
fn stem_of(title: &str) -> Option<String> {
    const TAILS: [&str; 7] = ["本数", "件数", "個数", "枚数", "ロット数", "重量", "数"];
    let cs: Vec<char> = title.chars().collect();
    (1..=20.min(cs.len())).find_map(|n| {
        let rest: String = cs[n..].iter().collect();
        let rest = rest.strip_prefix('の').unwrap_or(&rest);
        TAILS.contains(&rest).then(|| cs[..n].iter().collect())
    })
}

/// 期間の字を短く（2026/06 → 26/06）。
fn short(d: &str) -> String {
    let (mut out, mut rest) = (String::new(), d);
    while let Some(at) = rest.find("20") {
        let t = &rest[at + 2..];
        let year = t.len() >= 3 && t.as_bytes()[..2].iter().all(u8::is_ascii_digit) && t.as_bytes()[2] == b'/';
        out.push_str(&rest[..at + if year { 0 } else { 2 }]);
        rest = t;
    }
    out + rest
}

/// 計に使った数を式に入れた字（199 ÷ 2,964）。used … 窓の答えの link.calcs の 1 つ。
pub fn sum_text(expr: &str, used: &Value, num: &dyn Fn(f64) -> String) -> String {
    show(expr)
        .chars()
        .map(|c| match mark_at(c) {
            Some(i) => used["terms"][MARKS[i]].as_f64().map_or("–".into(), num),
            None => c.to_string(),
        })
        .collect()
}

/// 計の範囲の添え書き: 「26/06〜26/10 の月ごとの計」・「26/05は②が無い」・そろう所が無いか。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    pub span: String,
    pub why: String,
    pub none: bool,
}

pub fn span_text(used: &Value) -> Span {
    // 同じ所が無いデータは 1 つにまとめる（26/05は②④が無い）
    let mut by: Vec<(String, String)> = Vec::new();
    for m in arr(&used["miss"]) {
        let n = m[2].as_i64().unwrap_or(0);
        let at = format!("{}{}", short(m[1].as_str().unwrap_or("")), if n > 1 { format!(" など {n} つ") } else { String::new() });
        let mark = m[0].as_str().unwrap_or("");
        match by.iter_mut().find(|x| x.0 == at) {
            Some(x) => x.1.push_str(mark),
            None => by.push((at, mark.into())),
        }
    }
    let why: Vec<String> = by.into_iter().map(|(at, m)| format!("{at}は{m}が無い")).collect();
    let sp = s(used, "span");
    // 軸の値ごとの数を足した計（重なりを除いた全部の計とは違う）
    let per = match sp.split('〜').next().map_or(0, |x| x.chars().count()) {
        4 => "年ごとの",
        7 => "月ごとの",
        10 => "日ごとの",
        _ => "",
    };
    let none = super::slice::truthy(&used["none"]);
    let span = if !sp.is_empty() {
        format!("{} の{per}計", short(sp))
    } else if none || used.is_null() {
        String::new()
    } else {
        "全部の計".into()
    };
    Span { span, why: why.join("・"), none }
}

/// 値を 1 つしか描けない形（今の画面の図の登録の one）。
pub const ONE: [&str; 17] = [
    "longterm",
    "control",
    "swimlane",
    "column",
    "bar",
    "lollipop",
    "pareto",
    "waterfall",
    "stack",
    "stack100",
    "hstack",
    "hstack100",
    "stackarea",
    "donut",
    "sankey",
    "treemap",
    "heat",
];

/// 数えるときの組み: データどうしの計算（不良率など）があり、値を 1 つしか描けない形なら、計算だけを尋ねる
/// （元の数を描いて、見たい率が消えないように。今の画面の withCalc）。
pub fn with_calc(mut p: Value) -> Value {
    if ONE.contains(&s(&p, "visual")) && !arr(&p["link"]["calcs"]).is_empty() {
        p["link"]["only"] = true.into();
    }
    p
}

/// 値を 1 つしか描けない形の知らせ: 何を描いているか（計算だけの図は、題にも軸にも計算の名が出なかった）。
pub fn one_note(visual: &str, d: &Value) -> String {
    let ms = arr(&d["measures"]);
    let Some(m) = ms.first().filter(|_| super::slice::truthy(&d["link"]) && ONE.contains(&visual)) else { return String::new() };
    let (many, calc) = (ms.len() > 1, s(m, "role") == "calc");
    if !many && !calc {
        return String::new();
    }
    let unit = if calc && !s(m, "utext").is_empty() { format!("（{}）", s(m, "utext")) } else { String::new() };
    format!("「{}{unit}」{}を描いています", s(m, "name"), if many { "だけ" } else { "" })
}

/// 答え d のデータどうしの計算のうち、使った数が全部の計と違う物: (名前, 199 ÷ 2,964, 26/06〜26/10)。合わせた表・グラフの下の知らせ。
pub fn spans(d: &Value, num: &dyn Fn(f64) -> String) -> Vec<(String, String, String)> {
    arr(&d["measures"])
        .iter()
        .filter(|m| s(m, "role") == "calc")
        .filter_map(|m| {
            let u = &d["link"]["calcs"][m["calc"].as_u64()? as usize];
            let sp = s(u, "span");
            (!sp.is_empty()).then(|| (s(m, "name").into(), sum_text(s(m, "expr"), u, num), short(sp)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::fmt;
    use super::*;
    use serde_json::json;

    /// 人が書いた事例の表（今の画面の tools/linkcalc-check.mjs と同じ表・同じ見方）。
    #[test]
    fn link_exprs_read_like_the_page() {
        let t: Value = serde_json::from_str(include_str!("../../../../program/tests/fixtures/link_expr_cases.json")).unwrap();
        for c in arr(&t["cases"]) {
            let (text, n) = (s(c, "text"), c["n"].as_u64().unwrap() as usize);
            let r = check(text, n);
            assert_eq!(r.as_deref().ok(), c["expr"].as_str(), "{text} を覚える形");
            if let Some(w) = c["show"].as_str() {
                assert_eq!(show(text), w, "{text} の見せ方");
            }
            match r {
                Ok(e) => assert_eq!(check(&show(&e), n), Ok(e.clone()), "{text} を覚えて読み直す"),
                Err(e) => assert!(e.contains(c["error"].as_str().unwrap()), "{text} の直し方の言葉: {e}"),
            }
        }
        for c in arr(&t["renumber"]) {
            let to = |i: usize| c["to"][i].as_i64().and_then(|x| usize::try_from(x).ok());
            assert_eq!(renumber(s(c, "expr"), &to).as_deref(), c["want"].as_str(), "{c}");
        }
        for c in arr(&t["names"]) {
            assert_eq!(preset_name(c[0].as_str().unwrap(), c[1].as_str().unwrap()), c[2].as_str().unwrap());
        }
    }

    /// 計に使った数と、計の範囲の添え書き（linkcalc-check.mjs の後半と同じ事例）。
    #[test]
    fn link_sums_say_their_span() {
        let used = json!({"terms": {"①": 199, "②": 2964}, "span": "2026/06〜2026/10", "miss": [["②", "2026/05", 1]]});
        assert_eq!(sum_text("①÷②", &used, &|v| fmt::upto(v, 2)), "199 ÷ 2,964");
        let sp = |a: &str, b: &str, none| Span { span: a.into(), why: b.into(), none };
        assert_eq!(span_text(&used), sp("26/06〜26/10 の月ごとの計", "26/05は②が無い", false));
        assert_eq!(span_text(&json!({"none": true, "miss": []})), sp("", "", true));
        assert_eq!(span_text(&json!({"terms": {}})).span, "全部の計");
        let many = json!({"span": "2026/06〜2026/10", "miss": [["②", "2026/05", 1], ["④", "2026/05", 1], ["③", "2026/04", 2]]});
        assert_eq!(span_text(&many).why, "26/05は②④が無い・26/04 など 2 つは③が無い");
        let d = json!({"measures": [{"name": "不良率", "role": "calc", "calc": 0, "expr": "[①]÷[②]"}], "link": {"calcs": [used]}});
        assert_eq!(spans(&d, &|v| fmt::upto(v, 2)), [("不良率".into(), "199 ÷ 2,964".into(), "26/06〜26/10".into())]);
    }

    /// 値を 1 つしか描けない形では、元の数でなく計算を尋ね、残りの値があることを知らせる。
    #[test]
    fn one_value_figures_ask_for_the_calc() {
        let p = |v: &str, c: Value| json!({"visual": v, "link": {"calcs": c}});
        let one = json!([{"name": "率"}]);
        assert_eq!(with_calc(p("bar", one.clone()))["link"]["only"], true);
        assert!(with_calc(p("time", one))["link"]["only"].is_null());
        assert!(with_calc(p("bar", json!([])))["link"]["only"].is_null());
        let d = json!({"link": {}, "measures": [{"name": "率"}, {"name": "差"}]});
        assert_eq!(one_note("bar", &d), "「率」だけを描いています");
        assert_eq!(one_note("time", &d), "");
        assert_eq!(one_note("bar", &json!({"measures": [{"name": "a"}, {"name": "b"}]})), "");
    }

    /// 計算だけを描く図は、何の数かをどこかで言う（題にも軸にも計算の名が出なかった）。
    #[test]
    fn a_calc_alone_is_named_under_the_figure() {
        let d = json!({"link": {"only": true}, "measures": [{"name": "不良率", "role": "calc", "utext": "%"}]});
        assert_eq!(one_note("column", &d), "「不良率（%）」を描いています");
        assert_eq!(one_note("column", &json!({"link": {}, "measures": [{"name": "a", "role": ""}]})), "");
    }
}
