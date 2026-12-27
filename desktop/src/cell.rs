//! 一覧のセルの字（今の画面と同じ字）。画面（desktop/ui）と、一覧のまとめ（gather）が使う。

use serde_json::{json, Value};

/// JavaScript の String(v)（数は読み戻せるいちばん短い字・整数は小数点なし）。
pub fn js_str(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::String(t) => t.clone(),
        Value::Number(n) => match (n.as_i64(), n.as_f64()) {
            (Some(i), _) => i.to_string(),
            (None, Some(f)) if f.fract() == 0. && f.abs() < 1e21 => format!("{f:.0}"),
            (None, Some(f)) => f.to_string(),
            _ => n.to_string(),
        },
        Value::Bool(b) => b.to_string(),
        x => x.to_string(),
    }
}

/// セルの字（元の値のまま。空は空の字。改行とタブは、今の画面と同じく空白 1 つ: 行の高さを測る字と描く字をそろえる）。数は今の画面と同じく、小数の誤差を見せず（有効 12 桁）、大きな整数は JavaScript の数の字。
pub fn text(row: &Value, c: &str) -> String {
    words(&row[c])
}

/// 値 1 つの、セルに出す字。
pub fn words(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() != 0. => js_str(&json!(format!("{f:.11e}").parse::<f64>().unwrap_or(f))),
            // 2 の 53 乗を超える整数は、JavaScript の数と同じ値に丸める（-0 は 0）
            Some(f) if f.abs() < 1e21 => format!("{}", if f == 0. { 0. } else { f }),
            _ => js_str(v),
        },
        v => {
            let t = js_str(v);
            let brk = ['\r', '\n', '\t'];
            if t.contains(brk) {
                t.split(brk).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
            } else {
                t
            }
        }
    }
}
