//! ロットの流れ（版 3.153.0。ダッシュボードの「ロットの流れ（ガント）」）の評価関数: 人が仕様から書いた事例の表
//! program/tests/fixtures/lotflow_cases.json の設備ごとの作業実績を SQLite の表に作り、窓の lotflow::count（ダッシュボードと同じ道:
//! 設備ごとに operation::read_ops でキーの列の組ごとに読み、ロットごとに工程を並べる）で数えて、want に書いた所だけを突き合わせる。
//! 見る事: キーの列の組み合わせで同じロット番号の別のロットを分ける・どれかが空の行はロットにしない・キーを選ばなければロット番号の列・
//! 期間とどのロットを出すか（期間に作業のあった・始まった・最後の作業が始まった）・期間の外の工程も棒にする・動いている工程はいままで・
//! 作業終了の記録が無ければリードタイムを出さない・重なる作業は 1 回だけ数える・並び（作業開始・リードタイム・キーの数の所は数）・
//! 工程の順（route）・設備ごとの平均の作業と待ち・キーの列が無い設備のわけ・設備ごとの対象期間の処理の数（時間の重なる作業は 1 回）と日量
//! （処理 ÷ 換算稼働日。版 3.159.0）。

use chrono::NaiveDateTime;
use lotscope_core::formula::Tables;
use lotscope_core::lotflow::{self, Opts, Order, Pick, Stop};
use lotscope_core::lotlist::WORK_TABLES;
use lotscope_core::operation::ReadArgs;
use lotscope_core::pivot::Part;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

const COLUMNS: [&str; 5] = ["鋳造番号", "ロット番号", "作業開始", "作業終了", "品種"];

fn cases() -> Vec<Value> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../program/tests/fixtures/lotflow_cases.json");
    let v: Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
    v["cases"].as_array().unwrap().clone()
}

/// 設備ごとの作業実績のファイル（表「実績」）を作る
fn parts(dir: &std::path::Path, equips: &[Value]) -> Vec<Part> {
    equips
        .iter()
        .map(|e| {
            let name = e["name"].as_str().unwrap();
            let cols: Vec<String> = match e.get("columns") {
                Some(Value::Array(a)) => a.iter().map(|x| x.as_str().unwrap().to_string()).collect(),
                _ => COLUMNS.iter().map(|x| x.to_string()).collect(),
            };
            let path = dir.join(format!("実績_{name}.sqlite3"));
            let c = rusqlite::Connection::open(&path).unwrap();
            c.execute_batch(&format!("CREATE TABLE 実績 ({})", cols.iter().map(|x| format!("[{x}]")).collect::<Vec<_>>().join(",")))
                .unwrap();
            for row in e["rows"].as_array().unwrap() {
                let vals: Vec<rusqlite::types::Value> = row
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| match x {
                        Value::Null => rusqlite::types::Value::Null,
                        v => rusqlite::types::Value::Text(v.as_str().unwrap().to_string()),
                    })
                    .collect();
                let q = format!("INSERT INTO 実績 VALUES ({})", vec!["?"; cols.len()].join(","));
                c.execute(&q, rusqlite::params_from_iter(vals.iter())).unwrap();
            }
            Part {
                path,
                table: "実績".into(),
                preferred_table: "実績".into(),
                candidates: WORK_TABLES,
                // 勤務体系の直（shifts: [[名前, 始め, 終わり], …]。版 3.159.0 の日量）。無ければ勤務体系の無い設備
                work: e.get("shifts").map(|sh| lotscope_core::pivot::Work {
                    clock: lotscope_core::worksum::Clock::new(lotscope_core::worksum::segments_of(&json!({"区分": json!(sh
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|x| json!({"name": x[0], "start": x[1], "end": x[2]}))
                        .collect::<Vec<_>>())
                    .to_string()}))),
                    basis: "work".into(),
                    start: String::new(),
                }),
                equip: None,
                name: name.into(),
                lot_col: None,
            }
        })
        .collect()
}

/// want に書いた鍵だけを比べる（lots は本数と、書いた鍵。steps は [設備, 作業開始, 作業終了, 棒の字, 印, わけ]）
fn check(what: &str, got: &serde_json::Map<String, Value>, want: &Value, names: &[String]) {
    for (k, w) in want.as_object().unwrap() {
        match k.as_str() {
            "lots" => {
                let gl = got["lots"].as_array().unwrap();
                let wl = w.as_array().unwrap();
                assert_eq!(
                    gl.iter().map(|x| x["key"].clone()).collect::<Vec<_>>(),
                    wl.iter().map(|x| x["key"].clone()).collect::<Vec<_>>(),
                    "{what}: ロットの並び"
                );
                for (g, wlot) in gl.iter().zip(wl) {
                    for (lk, lv) in wlot.as_object().unwrap() {
                        if lk == "steps" {
                            let gs: Vec<Value> = g["steps"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .map(|s| json!([names[s[2].as_u64().unwrap() as usize], s[0], s[1], s[3], s[5], s[6]]))
                                .collect();
                            assert_eq!(&Value::Array(gs), lv, "{what}: {} の工程", wlot["key"]);
                        } else {
                            assert_eq!(&g[lk], lv, "{what}: {} の {lk}", wlot["key"]);
                        }
                    }
                }
            }
            "route" => {
                let r: Vec<Value> = got["route"].as_array().unwrap().iter().map(|i| json!(names[i.as_u64().unwrap() as usize])).collect();
                assert_eq!(&Value::Array(r), w, "{what}: 工程の順");
            }
            // 設備ごとも、書いた鍵だけ（版 3.159.0 に処理の数と日量を足した）
            "equips" => {
                let ge = got["flowEquips"].as_array().unwrap();
                let we = w.as_array().unwrap();
                assert_eq!(ge.len(), we.len(), "{what}: 設備の数");
                for (g, x) in ge.iter().zip(we) {
                    for (ek, ev) in x.as_object().unwrap() {
                        assert_eq!(&g[ek], ev, "{what}: 設備 {} の {ek}", x["name"]);
                    }
                }
            }
            "skipped" => assert_eq!(&got["skipped"], w, "{what}: 読めなかった設備"),
            _ => assert_eq!(&got[k], w, "{what}: {k}"),
        }
    }
}

#[test]
fn lot_flow_matches_the_table() {
    let all = cases();
    assert!(all.len() >= 9, "事例の数");
    let conv = Arc::new(Tables::default());
    for (i, cs) in all.iter().enumerate() {
        let what = format!("#{i} {}", cs["name"].as_str().unwrap());
        // same_as: 前の事例と同じ設備（と期間）で、問い方だけを替える
        let base = cs.get("same_as").and_then(Value::as_u64).map(|j| &all[j as usize]).unwrap_or(cs);
        let dir = std::env::temp_dir().join(format!("tpa-lotflow-cases-{}-{i}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ps = parts(&dir, base["equips"].as_array().unwrap());
        let now = NaiveDateTime::parse_from_str(cs["now"].as_str().unwrap(), "%Y-%m-%d %H:%M:%S").unwrap();
        let period = base.get("period").cloned();
        let ask = &cs["ask"];
        let keys: Vec<String> =
            ask["keys"].as_array().map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect()).unwrap_or_default();
        let s = |k: &str| ask.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let (label, color) = (s("label"), s("color"));
        let o = Opts { pick: Pick::of(&s("pick")), order: Order::of(&s("order")), label: &label, color: &color, max: lotflow::MAX_LOTS };
        let args = || ReadArgs {
            search: "",
            filters: "[]",
            today: now.date(),
            calc: None,
            conv: &conv,
            period: period.as_ref(),
            now,
            end: "作業終了",
            start: "作業開始",
            cols: vec![],
            reach: false,
            lots: false,
            keys: vec![],
            around: 0,
        };
        let names: Vec<String> = ps.iter().map(|p| p.name.clone()).collect();
        let want = &cs["want"];
        match lotflow::count(ps, args, &keys, &o, now) {
            Ok(c) => {
                assert!(want.get("noEquips").is_none(), "{what}: 数えないはずが数えた");
                // 読めた設備の名前（route・steps の番号は読めた設備の並び）
                let read: Vec<String> = names.iter().filter(|n| !c.skipped.iter().any(|x| x["name"] == json!(n))).cloned().collect();
                let mut got = c.flow.clone();
                got.insert("skipped".into(), json!(c.skipped));
                check(&what, &got, want, &read);
            }
            Err(Stop::NoEquips(skipped)) => assert_eq!(json!(skipped), want["noEquips"], "{what}: 読めなかった設備"),
            Err(Stop::Answer(v)) => panic!("{what}: 数えられない: {v}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
