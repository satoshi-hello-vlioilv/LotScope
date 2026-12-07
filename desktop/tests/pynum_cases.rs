//! 数の読み方が前の版（Python の int()・float()・\d の決まり）と同じか（版 3.75.0）。program/tests/fixtures/pynum_cases.json
//! （前の版から焼いた凍った表）を、窓の pyfmt（int()・float()・\d の数字）と worksum::hm（勤務体系の時刻）が同じに読むかを突き合わせる。
//! 版 3.104.0: i64 に入らない数は桁の字（pyfmt::PyInt::Big。前は端へ丸めた）・読めない字の誤りの文（ASCII の印字できる字だけの事例）・
//! str.isspace の全部の字を前後に付けた事例（int()・float() は U+001C〜U+001F を空白に読まない）・4,300 桁の上限。
//! 作った後の採点から: 誤りの文（int_err・float_err）を全部の事例で 1 字まで（印字できない字の repr の逃がし）。

use lotscope_core::{pyfmt, worksum};
use serde_json::Value;

#[test]
fn numbers_read_like_the_old_version() {
    let t: Value = serde_json::from_str(include_str!("../../program/tests/fixtures/pynum_cases.json")).unwrap();
    // 数字の範囲が Python の \d と同じ（足りないと、その系統の数字を窓だけ読めない）
    let want: Vec<(u32, u32)> =
        t["digits"].as_array().unwrap().iter().map(|r| (r[0].as_u64().unwrap() as u32, r[1].as_u64().unwrap() as u32)).collect();
    assert_eq!(pyfmt::DIGITS, want.as_slice(), "数字の範囲が Python（Unicode {}）と違う", t["unicode"]);
    let mut bad = vec![];
    for c in t["cases"].as_array().unwrap() {
        let s = c["s"].as_str().unwrap();
        let int = pyfmt::py_int(s);
        // 誤りの文も 1 字まで（版 3.104.0 の作った後の採点: repr の逃がしは Python の isprintable の表〈src/printable_table.rs〉）
        let ok_int = match &c["int"] {
            Value::Null => match &int {
                Err(e) => Some(e.as_str()) == c["int_err"].as_str(),
                Ok(_) => false,
            },
            Value::String(x) => int.as_ref().ok() == Some(&pyfmt::PyInt::Big(x.clone())),
            v => int.as_ref().ok().and_then(|n| n.small()) == v.as_i64(),
        };
        let fl = pyfmt::py_float(s);
        let ok_float = match &c["float"] {
            Value::Null => fl.as_ref().err().map(String::as_str) == c["float_err"].as_str(),
            Value::String(x) if x == "nan" => fl.as_ref().is_ok_and(|f| f.is_nan()),
            Value::String(x) if x == "inf" => fl.as_ref().is_ok_and(|f| *f == f64::INFINITY),
            Value::String(x) if x == "-inf" => fl.as_ref().is_ok_and(|f| *f == f64::NEG_INFINITY),
            v => fl.as_ref().ok().copied() == v.as_f64(),
        };
        let d = !s.is_empty() && s.chars().all(|ch| pyfmt::digit(ch).is_some());
        let hm = worksum::hm(s).map(|m| m as u64);
        if !ok_int || !ok_float || d != c["d"].as_bool().unwrap() || hm != c["hm"].as_u64() {
            bad.push(format!(
                "{s:?}: Python int={} float={} d={} hm={} / 窓 int={int:?} float={fl:?} d={d} hm={hm:?}",
                c["int"], c["float"], c["d"], c["hm"]
            ));
        }
    }
    assert!(t["cases"].as_array().unwrap().len() > 400, "事例が少ない");
    assert!(bad.is_empty(), "{} 件の食い違い:\n{}", bad.len(), bad.join("\n"));
}

/// 人の決めの錨（版 3.131.0。採点「整理の 3 回目」の first_fixes 5: 表を取り直す試験を消したので、
/// その試験が見ていた端をここで見る。表は凍った答え）
#[test]
fn the_frozen_table_covers_the_known_edges() {
    let t: Value = serde_json::from_str(include_str!("../../program/tests/fixtures/pynum_cases.json")).unwrap();
    let systems: u64 = t["digits"].as_array().unwrap().iter().map(|r| (r[1].as_u64().unwrap() - r[0].as_u64().unwrap() + 1) / 10).sum();
    assert_eq!(systems, 68, "Python 3.13（Unicode 15.1）の数字は 68 系統");
    let case = |s: &str| t["cases"].as_array().unwrap().iter().find(|c| c["s"] == s).cloned().unwrap_or_else(|| panic!("{s} が表に無い"));
    assert_eq!(case("᠑:30")["hm"], 90, "モンゴルの数字の時刻も Python は読む");
    assert_eq!(
        (case("²")["int"].clone(), case("--5")["int"].clone(), case("1_0")["int"].clone()),
        (Value::Null, Value::Null, serde_json::json!(10))
    );
    assert_eq!((case("1e400")["float"].clone(), case("nan")["float"].clone()), (serde_json::json!("inf"), serde_json::json!("nan")));
    assert_eq!(
        (case("4\u{1c}")["int"].clone(), case("4\u{1c}")["float"].clone(), case("4\u{85}")["int"].clone()),
        (Value::Null, Value::Null, serde_json::json!(4))
    );
    assert_eq!(case("99999999999999999999")["int"], "99999999999999999999");
    assert!(case(&"1".repeat(4301))["int_err"].as_str().unwrap().starts_with("Exceeds the limit (4300 digits)"));
}
