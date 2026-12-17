//! 設備ごとの作業実績のファイル（表「実績」）を、人が書いた事例の表の equips から作る（ロットの流れ〈tests/lotflow_cases.rs〉と
//! 流れの列〈tests/flow_cases.rs〉が #[path] で読む）。
//! equips の 1 つは {name, rows: [[値…]], columns?: [列…], shifts?: [[直の名前, 始め, 終わり]…]}。値は字か null（字のまま入れる）。
//! 行の番号は rows の並び 1 から。columns が無ければ呼び手の既定の列。shifts があれば勤務体系の直（日量を数える設備）、無ければ勤務体系の無い設備。
#![allow(dead_code)]

use chrono::NaiveDateTime;
use lotscope_core::formula::Tables;
use lotscope_core::lotlist::WORK_TABLES;
use lotscope_core::operation::ReadArgs;
use lotscope_core::pivot::{Part, Work};
use lotscope_core::worksum::{segments_of, Clock};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;

/// 作業実績のファイルを作り、数える元（Part）を返す。work は shifts がある設備だけ（start は空: 作業開始の列は候補から探す）
pub fn work_parts(dir: &Path, equips: &[Value], columns: &[&str]) -> Vec<Part> {
    equips
        .iter()
        .map(|e| {
            let name = e["name"].as_str().unwrap();
            let cols: Vec<String> = match e.get("columns") {
                Some(Value::Array(a)) => a.iter().map(|x| x.as_str().unwrap().to_string()).collect(),
                _ => columns.iter().map(|x| x.to_string()).collect(),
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
                        v => rusqlite::types::Value::Text(v.as_str().unwrap().into()),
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
                work: e.get("shifts").map(|sh| Work { clock: clock_of(sh), basis: "work".into(), start: String::new() }),
                equip: None,
                name: name.into(),
                lot_col: None,
            }
        })
        .collect()
}

/// 読む引数（期間だけ。列は作業開始・作業終了。検索・条件・計算列は無し）。数える道（lotflow::count・flow::build）が自分の分を足して使う
pub fn args<'a>(conv: &'a Arc<Tables>, period: Option<&'a Value>, now: NaiveDateTime) -> impl Fn() -> ReadArgs<'a> {
    move || ReadArgs {
        search: "",
        filters: "[]",
        today: now.date(),
        calc: None,
        conv,
        period,
        now,
        end: "作業終了",
        start: "作業開始",
        cols: vec![],
        reach: false,
        lots: false,
        keys: vec![],
        around: 0,
        rowids: false,
    }
}

/// 勤務体系の直（[[名前, 始め, 終わり]…]）の時計
fn clock_of(shifts: &Value) -> Clock {
    let segs: Vec<Value> = shifts.as_array().unwrap().iter().map(|x| json!({"name": x[0], "start": x[1], "end": x[2]})).collect();
    Clock::new(segments_of(&json!({"区分": json!(segs).to_string()})))
}
