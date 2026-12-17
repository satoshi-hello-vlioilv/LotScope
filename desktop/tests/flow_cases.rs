//! 流れの列（版 3.171.0。desktop/src/flow.rs）の評価関数。
//! 1. 人が仕様から書いた事例の表 program/tests/fixtures/flow_cases.json の事例ごとに、設備ごとの作業実績を SQLite の表に作り、flow::build の
//!    行ごとの値（滞留・作業時間・前の設備・工程の順・チャージの頭）と、集計（pivot::query_many。行＝設備）の値（流れの列の平均・ロット数・
//!    チャージの頭の合計・条件「チャージの頭 ＝ 1」での作業時間の平均・計算列の式から読んだ滞留）を、書いた答えと突き合わせる。
//! 2. 読めない設備は飛ばし、その設備と後ろの工程が違う数になることを知らせで言う・同じ鍵の表を同時に問うと 1 つだけ作る（作った後の採点の割れ A・F・G）。
//! 3. ロットの流れの事例の表（lotflow_cases.json。キーがロット番号の列で期間の無い事例）で、集計の設備ごとの滞留の平均が、ロットの流れのパネルの
//!    設備ごとの平均の待ち（flowEquips の wait ÷ 60）と同じになる（同じ集め方・同じ決まり〈lotflow::walk〉で数えている証し。期間のあるときは
//!    同じにならない: flow.rs の頭のコメント）。

use chrono::NaiveDateTime;
use lotscope_core::flow::{self, Table, HEAD, ORDER, PREV, WAIT, WORK};
use lotscope_core::formula::{self, Calc, Tables};
use lotscope_core::lotflow::{self, Opts, Order, Pick};
use lotscope_core::pivot::{self, Ask, Equip, Part, Work};
use lotscope_core::worksum::Clock;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[path = "common/work_files.rs"]
mod work_files;

fn fixture(name: &str) -> Value {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../program/tests/fixtures").join(name);
    serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
}

fn time(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
}

/// 設備ごとの作業実績のファイル（tests/common/work_files.rs。行の番号は rows の並び 1 から）。作業実績のダッシュボードと同じに、どの設備も
/// work（作業開始の列）と設備の名前を持つ
fn parts(dir: &Path, equips: &[Value], cols: &[&str]) -> Vec<Part> {
    let mut ps = work_files::work_parts(dir, equips, cols);
    for p in &mut ps {
        p.work = Some(Work { clock: Clock::new(Default::default()), basis: "work".into(), start: "作業開始".into() });
        p.equip = Some(Equip::Name(p.name.clone()));
    }
    ps
}

/// 行＝設備の集計: 設備の名前 → 値の並び
struct Q<'a> {
    measures: Value,
    filters: Value,
    calc: Option<&'a Calc>,
}

fn pivot_by_equip(ps: Vec<Part>, table: &Table, q: &Q, conv: &Arc<Tables>, now: NaiveDateTime) -> Value {
    let (measures, filters) = (&q.measures, &q.filters);
    let equips: Vec<String> = ps.iter().map(|p| p.name.clone()).collect();
    let (rows, ms, fs) = (json!([{"column": "@equip", "part": ""}]).to_string(), measures.to_string(), filters.to_string());
    let ask = Ask {
        search: "",
        filters: &fs,
        rows: &rows,
        cols: "[]",
        measures: &ms,
        today: now.date(),
        month: "",
        box_col: "",
        period: None,
        now,
        calc: q.calc,
        conv,
        equips: &equips,
        egroups: None,
        sets: None,
        bases: None,
        drill: None,
        flow: Some(table),
    };
    let got = pivot::query_many(ps, &ask).unwrap_or_else(|e| panic!("集計が数えられない: {e:?}"));
    let mut out = serde_json::Map::new();
    for cell in got["cells"].as_array().unwrap() {
        let r = cell["r"].as_array().unwrap();
        if r.len() == 1 && cell["c"].as_array().is_some_and(|c| c.is_empty()) {
            out.insert(r[0].as_str().unwrap().to_string(), cell["v"].clone());
        }
    }
    Value::Object(out)
}

fn near(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => (x - y).abs() < 1e-6, // 集計の答えは小数 6 桁に丸める
        _ => a == b,
    }
}

fn q(measures: Value) -> Q<'static> {
    Q { measures, filters: json!([]), calc: None }
}

#[test]
fn flow_columns_match_the_table() {
    let fx = fixture("flow_cases.json");
    let conv = Arc::new(Tables::default());
    let cols = ["鋳造番号", "ロット番号", "作業開始", "作業終了", "品種", "出来高"];
    let cases = fx["cases"].as_array().unwrap();
    assert!(cases.len() >= 2, "事例の数");
    for (i, cs) in cases.iter().enumerate() {
        let what = format!("#{i} {}", cs["name"].as_str().unwrap());
        let now = time(cs["now"].as_str().unwrap());
        let period = cs.get("period").cloned();
        let dir = lotscope_core::test_work::TestWork::new(std::env::temp_dir().join(format!("tpa-flow-cases-{}-{i}", std::process::id())));
        std::fs::create_dir_all(&*dir).unwrap();
        let ps = parts(&dir, cs["equips"].as_array().unwrap(), &cols);
        let mk = || ps.clone();
        let table = flow::build(mk(), work_files::args(&conv, period.as_ref(), now), now).unwrap();
        // 1. 行ごとの値
        for (eq, want) in cs["want"]["rows"].as_object().unwrap() {
            let rows = table.rows(eq).unwrap_or_else(|| panic!("{what}: {eq} の表が無い"));
            for (r, w) in want.as_array().unwrap().iter().enumerate() {
                let rid = r as i64 + 1;
                let c = rows.get(&rid).copied().unwrap_or_default();
                let prev = c.prev.map(|p| table.names[p as usize].clone());
                let got = json!([c.wait, c.work, prev, c.order, c.head as i64]);
                for (k, (g, x)) in got.as_array().unwrap().iter().zip(w.as_array().unwrap()).enumerate() {
                    assert!(near(g, x), "{what}: {eq} の {rid} 行目の {}: 窓 {g} / 表 {x}", [WAIT, WORK, PREV, ORDER, HEAD][k]);
                }
            }
        }
        // 2. 集計（行＝設備。期間なし）: 流れの列の平均・ロット数（同じ作業開始は 1）・チャージの頭の合計・出来高の合計
        let ms = json!([
            {"column": WAIT, "agg": "avg"}, {"column": WORK, "agg": "avg"}, {"column": "", "agg": "lots"},
            {"column": HEAD, "agg": "sum"}, {"column": "出来高", "agg": "sum"}
        ]);
        let all = pivot_by_equip(mk(), &table, &q(ms), &conv, now);
        // 条件「チャージの頭 ＝ 1」: 1 チャージ 1 行で数えた作業時間の平均
        let heads = Q { filters: json!([{"column": HEAD, "op": "eq", "value": "1"}]), ..q(json!([{"column": WORK, "agg": "avg"}])) };
        let charge = pivot_by_equip(mk(), &table, &heads, &conv, now);
        // 計算列の式から流れの列を読む（作った後の採点の割れ B: 前は黙って空だった）。滞留(分) ＝ 滞留(時間) × 60 の平均 ＝ 滞留の平均 × 60
        let calc = formula::clean_calc(&json!({"formulas": {"滞留(分)": format!("[{WAIT}]*60")}}).to_string()).unwrap();
        let by_calc =
            pivot_by_equip(mk(), &table, &Q { calc: Some(&calc), ..q(json!([{"column": "滞留(分)", "agg": "avg"}])) }, &conv, now);
        for (eq, w) in cs["want"]["pivot"].as_object().unwrap() {
            if eq.starts_with("//") {
                continue;
            }
            let v = &all[eq];
            let got = json!({"wait": v[0], "work": v[1], "lots": v[2], "heads": v[3], "qty": v[4], "charge": charge[eq][0]});
            for (k, x) in w.as_object().unwrap() {
                assert!(near(&got[k], x), "{what}: {eq} の集計 {k}: 窓 {} / 表 {x}（窓の全部 {got}）", got[k]);
            }
            let mins = w["wait"].as_f64().map(|h| json!(h * 60.0)).unwrap_or(Value::Null);
            assert!(near(&by_calc[eq][0], &mins), "{what}: {eq} の計算列（滞留 × 60）の平均: 窓 {} / 表 {mins}", by_calc[eq][0]);
        }
    }
}

/// 読めない設備は飛ばして数え、知らせ（flow::note）でその設備と、後ろの工程が違う数になることを言う（作った後の採点の割れ A・G: 前は
/// 「その設備の流れの列は空」としか言わず、後ろの設備の滞留が黙って違う数になった。行が多すぎるときの「期間・条件で絞って」は、
/// 流れの列は条件では絞れないので言わない）
#[test]
fn an_unreadable_equipment_is_skipped_and_said() {
    let fx = fixture("flow_cases.json");
    let cs = &fx["cases"][0];
    let now = time(cs["now"].as_str().unwrap());
    let conv = Arc::new(Tables::default());
    let dir = lotscope_core::test_work::TestWork::new(std::env::temp_dir().join(format!("tpa-flow-skip-{}", std::process::id())));
    std::fs::create_dir_all(&*dir).unwrap();
    let mut ps = parts(&dir, cs["equips"].as_array().unwrap(), &["鋳造番号", "ロット番号", "作業開始", "作業終了", "品種", "出来高"]);
    ps[0].path = dir.join("無い設備.sqlite3");
    let t = flow::build(ps.clone(), work_files::args(&conv, None, now), now).unwrap();
    assert_eq!(t.skipped.iter().map(|x| x["name"].clone()).collect::<Vec<_>>(), vec![json!("CR1")], "飛ばした設備");
    assert!(t.rows("CR1").is_none() && t.rows("CR2").is_some(), "読めた設備だけの表");
    // CR2 の A は、前の工程（CR1）を飛ばしたので滞留が無い（CR1 を読めれば 2 時間）
    assert_eq!(t.rows("CR2").unwrap().get(&1).and_then(|c| c.wait), None, "飛ばした設備の後ろの滞留");
    let note = flow::note(&t.skipped).expect("知らせ");
    assert!(note.contains("CR1") && note.contains("飛ばして数えています") && note.contains("後ろの工程の滞留"), "知らせ: {note}");
    assert!(!note.contains("期間を決めてください"), "行が多すぎない設備には、期間の直し方を言わない: {note}");
    let many = flow::note(&[json!({"name": "HOT", "error": lotscope_core::operation::too_many_text(400_001)})]).unwrap();
    assert!(
        many.contains("400,001") && many.contains("期間を決めてください") && many.contains("条件・検索では絞れません"),
        "行が多すぎる: {many}"
    );
    assert!(!many.contains(lotscope_core::operation::NARROW), "条件で絞れと言わない: {many}");
    assert_eq!(flow::note(&[]), None, "読めない設備が無ければ知らせない");
    // どの設備も読めなければ数えない
    let none: Vec<_> = ps
        .iter()
        .cloned()
        .map(|mut p| {
            p.path = dir.join("無い.sqlite3");
            p
        })
        .collect();
    let e = flow::build(none, work_files::args(&conv, None, now), now).err().expect("どれも読めないのに表を作った");
    assert!(e.contains("流れの列を数えられません"), "{e}");
}

/// 同じ鍵の表を同時に問うと、1 つだけ作り、ほかは作り終わりを待って同じ表を使う（作った後の採点の割れ F: パネル 3 枚が表を 3 枚作っていた）
#[test]
fn concurrent_asks_build_the_table_once() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let made = Arc::new(AtomicUsize::new(0));
    let key = format!("flow-cases-once-{}", std::process::id());
    let got: Vec<_> = (0..4)
        .map(|_| {
            let (made, key) = (made.clone(), key.clone());
            std::thread::spawn(move || {
                flow::cached(&key, || {
                    made.fetch_add(1, Ordering::SeqCst);
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    Ok(Table::default())
                })
                .unwrap()
            })
        })
        .collect::<Vec<_>>() // 糸を全部起こしてから待つ（遅延の iterator のままだと 1 本ずつ起こして待つので、同時に問わない）
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();
    assert_eq!(made.load(Ordering::SeqCst), 1, "表を作った数");
    assert!(got.windows(2).all(|w| Arc::ptr_eq(&w[0], &w[1])), "同じ表を使う");
}

#[test]
fn average_wait_matches_the_lot_flow_panel_without_period() {
    let fx = fixture("lotflow_cases.json");
    let cases = fx["cases"].as_array().unwrap();
    let conv = Arc::new(Tables::default());
    let cols = ["鋳造番号", "ロット番号", "作業開始", "作業終了", "品種"];
    let mut seen = 0;
    for (i, cs) in cases.iter().enumerate() {
        // ロット番号の列で見分ける事例（流れの列はデータ元のロット番号の列で見分ける）・既定の列の事例だけ
        let base = cs.get("same_as").and_then(Value::as_u64).map(|j| &cases[j as usize]).unwrap_or(cs);
        let keys = cs["ask"]["keys"].as_array().map(|a| a.len()).unwrap_or(0);
        let equips = base["equips"].as_array().unwrap();
        // 期間のあるパネルは、選んだロットの期間の前後の工程も平均に入れるので、集計（期間に入る行）とは同じにならない（flow.rs の頭のコメント）
        if keys > 0 || base.get("period").is_some() || equips.iter().any(|e| e.get("columns").is_some()) {
            continue;
        }
        let what = format!("#{i} {}", cs["name"].as_str().unwrap());
        let now = time(cs["now"].as_str().unwrap());
        let period: Option<Value> = None;
        let dir = lotscope_core::test_work::TestWork::new(std::env::temp_dir().join(format!("tpa-flow-par-{}-{i}", std::process::id())));
        std::fs::create_dir_all(&*dir).unwrap();
        let ps = parts(&dir, equips, &cols);
        let mk = || ps.clone();
        let o = Opts { pick: Pick::Any, order: Order::Start, label: "", color: "", max: usize::MAX };
        let panel =
            lotflow::count(mk(), work_files::args(&conv, period.as_ref(), now), &[], &o, now).unwrap_or_else(|_| panic!("{what}: パネル"));
        let table = flow::build(mk(), work_files::args(&conv, period.as_ref(), now), now).unwrap();
        let avg = pivot_by_equip(mk(), &table, &q(json!([{"column": WAIT, "agg": "avg"}])), &conv, now);
        for e in panel.flow["flowEquips"].as_array().unwrap() {
            let name = e["name"].as_str().unwrap();
            let want = e["wait"].as_f64();
            let got = avg.get(name).and_then(|v| v[0].as_f64()).map(|h| (h * 60.0 * 100.0).round() / 100.0);
            assert_eq!(got, want, "{what}: {name} の平均の待ち（分）: 集計 {got:?} / パネル {want:?}");
            seen += 1;
        }
    }
    assert!(seen >= 4, "突き合わせた設備が足りません: {seen}");
}
