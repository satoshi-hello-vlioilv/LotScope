//! マスタを書く道の本文の数の字が Python と同じに読めるか（版 3.77.0）。program/tests/fixtures/jsonnum_cases.json
//! （前の版の焼く道具が同梱と同じ Python で焼いた凍った答え。版 3.131.0 で道具を消した）で、窓の判定（master_rows::unreadable）を確かめる:
//! - 窓が答える（unreadable でない）物は、値の str() が Python と同じ字（マスタに置く字）
//! - Python が読み、有限の小数か i64 に入る整数（整数の -0 を除く）・真偽・null は、窓が必ず答える（任せすぎない）
//! - 字の中の数（{"v": "字"}）は数として見ない（字はどれも窓が答え、字のまま置く）
//!
//! 書く道の組（権限・勤務体系・設備・ロール）はみな同じ判定を使う。

use da_core::master_rows::unreadable;
use da_core::worksum::py_str;
use serde_json::Value;

#[test]
fn numbers_in_bodies_read_like_python() {
    let t: Value = serde_json::from_str(include_str!("../../program/tests/fixtures/jsonnum_cases.json")).unwrap();
    let cases = t["cases"].as_array().unwrap();
    assert!(cases.len() >= 60, "事例が少ない");
    let mut bad = vec![];
    for c in cases {
        let s = c["s"].as_str().unwrap();
        let body = format!("{{\"v\": {s}}}");
        let plain = c["plain"].as_bool().unwrap();
        if unreadable(body.as_bytes()) {
            if plain {
                bad.push(format!("{s}: 窓が答えるべきなのに Python に任せた"));
            }
        } else {
            let got: Value = serde_json::from_str(&body).unwrap();
            if !c["loads"].as_bool().unwrap() || got["v"].is_array() {
                bad.push(format!("{s}: Python は読めないのに窓は読んだ"));
            } else if Some(py_str(&got["v"]).as_str()) != c["str"].as_str() {
                bad.push(format!("{s}: Python の str() {} / 窓 {}", c["str"], py_str(&got["v"])));
            }
        }
        // 並びの中・項目でない鍵の値でも同じ判定（数の字は本文のどこにあっても見る）
        for wrap in [format!("{{\"v\": [{s}]}}"), format!("{{\"x\": {{\"updated_by\": {s}}}, \"v\": 1}}")] {
            if plain == unreadable(wrap.as_bytes()) && c["loads"].as_bool().unwrap() {
                bad.push(format!("{wrap}: 包んだ形で判定が変わる"));
            }
        }
        // 字の中の数は見ない
        let in_str = format!("{{\"v\": {}}}", serde_json::to_string(&format!("a {s} b")).unwrap());
        if unreadable(in_str.as_bytes()) {
            bad.push(format!("{in_str}: 字の中の数で Python に任せた"));
        }
    }
    assert!(bad.is_empty(), "{} 件の食い違い:\n{}", bad.len(), bad.join("\n"));
}

/// 人の決めの錨（版 3.131.0。採点「整理の 3 回目」の first_fixes 5: 表を Python から取り直す試験と焼く道具を
/// 消したので、その試験が見ていた端をここで見る。表は凍った答え）
#[test]
fn the_frozen_table_covers_the_known_edges() {
    use serde_json::json;
    let t: Value = serde_json::from_str(include_str!("../../program/tests/fixtures/jsonnum_cases.json")).unwrap();
    let case = |s: &str| t["cases"].as_array().unwrap().iter().find(|c| c["s"] == s).cloned().unwrap_or_else(|| panic!("{s} が表に無い"));
    // 整数の -0 は Python では int の 0（窓の serde は小数の -0.0）・小数の -0.0 はどちらも -0.0
    assert_eq!((case("-0")["str"].clone(), case("-0")["plain"].clone()), (json!("0"), json!(false)));
    assert_eq!((case("-0.0")["str"].clone(), case("-0.0")["plain"].clone()), (json!("-0.0"), json!(true)));
    assert_eq!(
        (case("1e16")["str"].clone(), case("1e400")["str"].clone(), case("NaN")["str"].clone()),
        (json!("1e+16"), json!("inf"), json!("nan"))
    );
    assert_eq!((case("9223372036854775808")["plain"].clone(), case("00")["loads"].clone()), (json!(false), json!(false)));
}
