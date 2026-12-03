//! 転写距離・ピッチ計算（src/calc.rs）が Python の道（POST /api/calculate・POST /api/equipment/inspection）と同じ答えか
//! （版 3.72.0。順 6 の 1 段目）。前の版の答え合わせ役 calc が場面ごとに置き場と設定を作り、本文ごとの Python の答えを出す。
//! ここでは同じ置き場（access::Place の読み方）と設定で窓の道に同じ本文を当て、状態・本文が同じか（数は 0 と 0.0 を分けて比べる）を見る。
//! 版 3.116.0 から窓はどの形も答える（Python が例外で答える形・大きな整数・答えに NaN の出る形。任せる歩は 0）。
//! 2 乗は C の pow のまま（利用者の決め 2026-11-18）。窓の答えは焼いた表（tests/baked/calc.json。詰めた形）に持ち、表とだけ比べる。
//! 乱数の事例（前の版は場面ごとに 40 件）は、版 3.132.0 から場面ごとに乱数 0〜4 の 5 件と、Windows で最後の桁が違う乱数 2・24・29
//! （tests/baked/nt/calc.json の上書き）だけを表に残す（3 場面で 17 件。採点「焼いた表を小さくする」の B'。割り算の組み替え〈変異 M2〉を
//! 捕まえるのは乱数の歩だけなので、全部は外さない: 変異の記録は tests/baked/books.json の calc の why）。
//! Windows で最後の桁が違う歩は、Windows の CI が nt の表と比べる。

mod common;

use da_core::access::Place;
use da_core::calc::{handle, Masters};
use serde_json::{json, Value};

#[test]
fn calc_matches_table() {
    let base = common::work("calc");
    let mut bk = common::bake::Bake::open("calc", &base);
    let oracle = bk.table_oracle();
    let (mut bad, mut answered, mut typed) = (vec![], 0, 0);
    let table: Value = serde_json::from_str(include_str!("../../program/tests/fixtures/calc_error_cases.json")).unwrap();
    let kinds = table["kinds"].as_object().unwrap().clone();
    for sc in oracle["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let place = Place::from_json(&sc["conf"]["place"]);
        // 読めないマスタの場面は、読めない理由の言葉のまま渡す（本物の道 Lot::calc_route と同じ）
        let masters = Masters::read(place.rows_told("equipment_master"), place.rows_told("roll_master"));
        // 設定の calculation は束の値のまま（版 3.116.0: null・並びも Python と同じ例外の答えになる。前は null を {} にして渡した）
        let calc = sc["calculation"].clone();
        for c in sc["cases"].as_array().unwrap() {
            let case = format!("{name} / {}", c["name"].as_str().unwrap());
            let path = c["path"].as_str().unwrap();
            // 書く道の本文の門（版 3.104.0。本物の道 Lot::handle_body と同じく部品より先）
            let r = match common::gate("POST", path, c["body"].as_str().unwrap().as_bytes()) {
                Err(a) => Some(a),
                Ok(b) => handle(path, &b, &calc, &masters),
            };
            let Some((status, got)) = r else {
                bad.push(format!("{case}: 窓が答えない"));
                continue;
            };
            answered += 1;
            // 画面へ返す字（held::reply_bytes: 大きな整数は桁のまま・NaN と Infinity は null）で比べる
            let got = common::json_keep(&da_core::held::reply_bytes(&got)).expect("窓の答えの字");
            let (want_status, want) = bk.want_step(&case);
            bk.note(&case, &format!("POST {path}"), &json!({"status": status, "json": got}));
            // Python の例外の答え（type の欄つき）は、どれも事例の表の種類で、日本語の言葉（版 3.115.0。前は「'thickness'」などの例外の字）
            if let Some(ty) = want["type"].as_str() {
                typed += 1;
                let e = want["error"].as_str().unwrap_or("");
                // 読めないマスタは種類に無く、読めない理由の言葉のまま（「手元の … が読めません（…）」）
                let unreadable = ty == "MasterUnreadable" && e.contains("が読めません");
                if !unreadable && (!kinds.contains_key(ty) || !e.starts_with("計算の入力")) {
                    bad.push(format!("{case}: 例外の答えが事例の表に無い {ty}: {e}"));
                }
            }
            if status as i64 != want_status {
                bad.push(format!("{case}: 状態 {want_status} / 窓 {status}: {}", got.to_string().chars().take(200).collect::<String>()));
            } else if let Some(d) = common::diff(&bk.s(&want), &bk.s(&got), "") {
                bad.push(format!("{case}: {d}"));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&base);
    println!("窓が答えた {answered}");
    assert!(answered >= 1200, "窓が答えた数が少ない: {answered}");
    // 乱数の事例（変異 M2 を捕まえる歩）は場面ごとに残す
    let rand =
        |sc: &Value| sc["cases"].as_array().unwrap().iter().filter(|c| c["name"].as_str().unwrap_or("").starts_with("乱数 ")).count();
    let per: Vec<usize> = oracle["scenarios"].as_array().unwrap().iter().map(rand).filter(|n| *n > 0).collect();
    assert!(per.len() == 3 && per.iter().all(|n| *n >= 5), "乱数の事例が少ない: {per:?}");
    assert!(typed >= 150, "例外の答えが少ない: {typed}");
    bk.finish();
    assert!(bad.is_empty(), "{} 件の食い違い（答えた {answered}）:\n{}", bad.len(), bad.join("\n"));
}
