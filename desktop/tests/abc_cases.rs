//! ABC 分析と稼働の作業の読み（版 3.170.0。operation::read_ops・AbcAcc・lead_ops・gantt）の評価関数: 人が仕様から書いた答えと突き合わせる。
//! 設備ごとに列の並びと有る列が違う（ロット番号の列が無い設備・品種の列が片方にだけある）・同じ作業開始の行は 1 本の作業にまとまる
//! （作業終了は遅い方・量は足す・値は最初の行）・作業開始の無い行は 1 行ずつ別の作業・作業終了が作業開始より前の同じ日は翌日・
//! 量の列の数でない字は 0・品種が空・全部の設備の答えは設備ごとの答えを足した物・リードタイム（ロットごと）・ガントの字と色の列。
//! 作業を列の番号で持つ形（版 3.170.0）に変えたとき、設備ごとに列の番号がずれると、ここが落ちる。

use chrono::NaiveDateTime;
use lotscope_core::formula::Tables;
use lotscope_core::lotlist::WORK_TABLES;
use lotscope_core::operation::{self, Read, ReadArgs};
use lotscope_core::pivot::Part;
use serde_json::{json, Map, Value};
use std::sync::Arc;

/// 設備 E1: ロット番号・作業開始・作業終了・合金・重量
const E1: (&str, &[&str], &[[Option<&str>; 5]]) = (
    "E1",
    &["ロット番号", "作業開始", "作業終了", "合金", "重量"],
    &[
        [Some("L1"), Some("2026-09-01 08:00:00"), Some("2026-09-01 09:00:00"), Some("A"), Some("10")],
        // 同じ作業開始: L1 と 1 本の作業（作業終了は遅い方 9:30・重量は 10＋5・合金は最初の行）
        [Some("L2"), Some("2026-09-01 08:00:00"), Some("2026-09-01 09:30:00"), Some("A"), Some("5")],
        // 作業終了が無い（blank）
        [Some("L3"), Some("2026-09-01 10:00:00"), None, Some("B"), Some("7")],
        // 作業開始が無い（nostart）: 1 行ずつ別の作業
        [Some("L4"), None, Some("2026-09-01 12:00:00"), Some("B"), Some("1")],
        [Some("L5"), None, None, Some("B"), Some("2")],
        // 作業終了が作業開始より前の同じ日 → 翌日（23 時間 = 1380 分）。合金が空
        [Some("L6"), Some("2026-09-01 13:00:00"), Some("2026-09-01 12:00:00"), None, Some("2")],
    ],
);

/// 設備 E2: 列の並びが違い、ロット番号の列が無く、品種X が有る
const E2: (&str, &[&str], &[[Option<&str>; 5]]) = (
    "E2",
    &["重量", "品種X", "作業終了", "作業開始", "合金"],
    &[
        [Some("3"), Some("Z"), Some("2026-09-02 09:00:00"), Some("2026-09-02 08:00:00"), Some("B")],
        [Some("4"), Some("Z"), Some("2026-09-02 10:00:00"), Some("2026-09-02 09:00:00"), Some("A")],
        // 重量が数でない字 → 0
        [Some("x"), Some("Y"), Some("2026-09-02 12:00:00"), Some("2026-09-02 10:00:00"), Some("A")],
    ],
);

fn part(dir: &std::path::Path, e: &(&str, &[&str], &[[Option<&str>; 5]])) -> Part {
    let (name, cols, rows) = *e;
    let path = dir.join(format!("実績_{name}.sqlite3"));
    let c = rusqlite::Connection::open(&path).unwrap();
    c.execute_batch(&format!("CREATE TABLE 実績 ({})", cols.iter().map(|x| format!("[{x}]")).collect::<Vec<_>>().join(","))).unwrap();
    for r in rows {
        c.execute(&format!("INSERT INTO 実績 VALUES ({})", vec!["?"; cols.len()].join(",")), rusqlite::params_from_iter(r.iter())).unwrap();
    }
    Part {
        path,
        table: "実績".into(),
        preferred_table: "実績".into(),
        candidates: WORK_TABLES,
        work: None,
        equip: None,
        name: name.into(),
        lot_col: None,
    }
}

/// 2 台を読む（ダッシュボードの ABC と同じ引数: 品種と量の列・lead ならロット）
fn read_both(tag: &str, cols: &[&str], lead: bool) -> Vec<Read> {
    let dir = std::env::temp_dir().join(format!("tpa-abc-cases-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let conv = Arc::new(Tables::default());
    let now = NaiveDateTime::parse_from_str("2026-09-03 00:00:00", "%Y-%m-%d %H:%M:%S").unwrap();
    let out = [E1, E2]
        .iter()
        .map(|e| {
            let a = ReadArgs {
                search: "",
                filters: "[]",
                today: now.date(),
                calc: None,
                conv: &conv,
                period: None,
                now,
                end: "作業終了",
                start: "作業開始",
                cols: cols.iter().map(|x| x.to_string()).collect(),
                reach: false,
                lots: lead,
                keys: vec![],
                around: 0,
                rowids: false,
            };
            operation::read_ops(&part(&dir, e), &a).unwrap_or_else(|x| panic!("{}: {}", e.0, x.text()))
        })
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    out
}

/// 設備ごとの答えと、全部の設備の答え（ダッシュボードの abc_pass と同じ足し方: 設備の順に足す）
fn abc_of(reads: Vec<Read>, cls: &[&str], qty: &str, lead: bool) -> (Vec<Map<String, Value>>, Map<String, Value>) {
    let cls: Vec<String> = cls.iter().map(|x| x.to_string()).collect();
    let mut acc = operation::AbcAcc::new(&cls, qty);
    let mut each = vec![];
    for r in &reads {
        let mine: Vec<&operation::Op> = r.ops.iter().filter(|x| !x.carry && !x.after).collect();
        each.push(operation::abc(&mine, &r.cols, &cls, qty, "avg", &[80.0, 95.0], false));
        if !lead {
            acc.add(&mine, &r.cols);
        }
    }
    let all = if lead {
        let (ops, cols) = operation::lead_ops(&reads, &cls, qty);
        operation::abc(&ops.iter().collect::<Vec<_>>(), &cols, &cls, qty, "avg", &[80.0, 95.0], false)
    } else {
        acc.finish("avg", &[80.0, 95.0], false)
    };
    (each, all)
}

/// 品種ごとの (鍵, 本数, 時間の分かる本数, 分, 量)
fn items(m: &Map<String, Value>) -> Vec<(String, i64, i64, f64, f64)> {
    m["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| {
            (
                x["key"].as_str().unwrap().to_string(),
                x["lots"].as_i64().unwrap(),
                x["timed"].as_i64().unwrap(),
                x["minutes"].as_f64().unwrap(),
                x["qty"].as_f64().unwrap(),
            )
        })
        .collect()
}

fn it(k: &str, lots: i64, timed: i64, min: f64, q: f64) -> (String, i64, i64, f64, f64) {
    (k.to_string(), lots, timed, min, q)
}

#[test]
fn abc_sums_equipment_with_different_columns() {
    let (each, all) = abc_of(read_both("sum", &["合金", "重量"], false), &["合金"], "重量", false);
    assert_eq!(items(&each[0]), vec![it("A", 1, 1, 90.0, 15.0), it("B", 3, 0, 0.0, 10.0), it("", 1, 1, 1380.0, 2.0)], "E1");
    assert_eq!(items(&each[1]), vec![it("A", 2, 2, 180.0, 4.0), it("B", 1, 1, 60.0, 3.0)], "E2");
    assert_eq!(items(&all), vec![it("A", 3, 3, 270.0, 19.0), it("B", 4, 1, 60.0, 13.0), it("", 1, 1, 1380.0, 2.0)], "全部");
    assert_eq!(all["noEnd"], json!(3));
    assert_eq!(all["why"], json!({"作業開始が日時と読めない": 2, "作業終了が空": 1}));
    assert_eq!(all["lots"], json!(8));
    assert_eq!(all["total"], json!(34.0));
    // 平均の基準: 時間の分かる作業 5 本（90・60・120・60・1380）の平均
    assert_eq!(all["base"]["minutes"], json!(342.0));
}

#[test]
fn abc_class_column_only_on_one_equipment() {
    // 品種X は E2 にだけある: E1 の作業は品種X が空
    let (_, all) = abc_of(read_both("cls", &["品種X", "合金"], false), &["品種X", "合金"], "lots", false);
    let mut got = items(&all);
    got.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        got,
        vec![
            it("Y／A", 1, 1, 120.0, 1.0),
            it("Z／A", 1, 1, 60.0, 1.0),
            it("Z／B", 1, 1, 60.0, 1.0),
            it("／", 1, 1, 1380.0, 1.0),
            it("／A", 1, 1, 90.0, 1.0),
            it("／B", 3, 0, 0.0, 3.0)
        ]
    );
    assert_eq!(all["items"].as_array().unwrap().iter().find(|x| x["key"] == "Z／A").unwrap()["parts"], json!(["Z", "A"]));
}

#[test]
fn abc_lead_time_by_lot() {
    // リードタイム: ロットごと（E2 はロット番号の列が無いので入らない）。L1 と L2 は同じ作業（8:00〜9:30）
    let (_, all) = abc_of(read_both("lead", &["合金", "重量"], true), &["合金"], "重量", true);
    assert_eq!(items(&all), vec![it("A", 2, 2, 180.0, 15.0), it("B", 3, 0, 0.0, 10.0), it("", 1, 1, 1380.0, 2.0)]);
    assert_eq!(all["noEnd"], json!(3));
}

#[test]
fn gantt_label_and_color_by_column_name() {
    let reads = read_both("gantt", &["品種X", "合金"], false);
    let bars = |r: &Read| operation::gantt("x", r, &[], "品種X", "合金", &[], None)["ops"].clone();
    // E1 に品種X は無い: 字は空。色は合金（空の合金は色なし）
    assert_eq!(
        bars(&reads[0]),
        json!([
            ["2026-09-01 08:00:00", "2026-09-01 09:30:00", "", "A", 2, ""],
            ["2026-09-01 13:00:00", "2026-09-02 12:00:00", "", "", 1, ""]
        ])
    );
    assert_eq!(
        bars(&reads[1]),
        json!([
            ["2026-09-02 08:00:00", "2026-09-02 09:00:00", "Z", "B", 1, ""],
            ["2026-09-02 09:00:00", "2026-09-02 10:00:00", "Z", "A", 1, ""],
            ["2026-09-02 10:00:00", "2026-09-02 12:00:00", "Y", "A", 1, ""]
        ])
    );
}
