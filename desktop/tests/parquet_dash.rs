//! Parquet の作業実績（版 3.168.0）: 作業実績のフォルダの設備ファイルを Parquet にしても、ダッシュボードの答えが SQLite の形と同じか。
//! ダッシュボードの焼いた本（tests/baked/dashboard.json）の場面と問い合わせ（パネルの形ごと 100 余り）を使い、
//! ① SQLite の形のまま窓に尋ね、② 設備ファイルを同じ中身の Parquet（実績_*.parquet。列の型は値の型から。tests/common/pq_write.rs）に替え、
//! 設定の型（pattern）と結ぶファイルの名前を .parquet にして、別の写しの置き場の窓に同じ問い合わせを尋ね、③ 答えを比べる。
//! 違ってよいのは、ファイルの名前（.parquet）と、読めない設備ファイル（実績_BAD。中身が SQLite でも Parquet でもない）の理由の字だけ。
//! 写しの係が Parquet を SQLite の写しに変える道（mirror.rs の convert_parquet）を、本物の問い合わせの全部の形で通す。
//! 先の速くする道（Arrow で直に数える）も、この試験で答えが同じことを見る。
mod common;
#[path = "common/pq_write.rs"]
mod pq_write;

use arrow_array::{ArrayRef, RecordBatch};
use common::dash::{sent, strip};
use lotscope_core::lot::Lot;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// 読めない設備ファイル（場面の BAD。設備の名前と、ファイル名の幹）
const BAD: (&str, &str) = ("BAD", "実績_BAD");

/// 写せない理由の知らせの頭（ここから後が、SQLite の形と Parquet の形で違う言葉）
const NOT_COPIED: &str = "共有の元ファイルを、まだ手元へ写せていません（";

/// 答えの中の名前 k の鍵を、どの深さでも外す
fn drop_key(v: &mut Value, k: &str) {
    match v {
        Value::Object(m) => {
            m.remove(k);
            m.values_mut().for_each(|x| drop_key(x, k));
        }
        Value::Array(a) => a.iter_mut().for_each(|x| drop_key(x, k)),
        _ => {}
    }
}

/// 答えの字の .parquet を .sqlite3 に戻す（ファイルの名前だけが違う所をそろえる）
fn as_sqlite(v: &mut Value) {
    match v {
        Value::String(s) if s.contains(".parquet") => *s = s.replace(".parquet", ".sqlite3"),
        Value::Object(o) => o.values_mut().for_each(as_sqlite),
        Value::Array(a) => a.iter_mut().for_each(as_sqlite),
        _ => {}
    }
}

/// 読めない設備ファイルの理由の字を 1 つの印にする（SQLite の形と Parquet の形で言葉が違う。読めないことは同じ）
fn bad_reason(v: &mut Value) {
    match v {
        Value::Object(o) => {
            let is_bad = o.get("remote").and_then(Value::as_str).is_some_and(|r| r.contains(BAD.1)) || o.get("name") == Some(&json!(BAD.0));
            for (k, x) in o.iter_mut() {
                if is_bad && (k == "reason" || k == "error") {
                    *x = json!("@読めない");
                } else {
                    bad_reason(x);
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(bad_reason),
        Value::String(s) if s.contains(BAD.1) => *s = format!("@{} の知らせ", BAD.1),
        // 読めない設備だけを数える組は、答えの本文の error が写せない理由（設備の名前を持たない。場面で写せないのは BAD だけ）
        Value::String(s) if s.starts_with(NOT_COPIED) => *s = "@読めない".into(),
        _ => {}
    }
}

/// 設備の行で選んだ表（場面の TLV の「別表」）の名前を「実績」にする。Parquet のファイルは表が 1 つで、作業実績の写しの表の名前は「実績」
/// （設備の行の「表」は選ぶ表が無いので当たらず、窓は唯一の表を読む）
fn picked_table(v: &mut Value, picked: &[String]) {
    match v {
        Value::Object(o) => {
            for (k, x) in o.iter_mut() {
                if k == "table" && x.as_str().is_some_and(|t| picked.iter().any(|p| p == t)) {
                    *x = json!("実績");
                } else {
                    picked_table(x, picked);
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| picked_table(x, picked)),
        _ => {}
    }
}

/// 窓に尋ねてそろえた答え（状態と本文）
fn ask_all(lot: &Lot, cases: &[Value], settings: &Value) -> Vec<Value> {
    let ask = || Ok(settings.clone());
    cases
        .iter()
        .map(|c| match lot.handle_body_with("POST", "/api/dashboard/query", "", &sent(c), &ask) {
            Some((st, mut body)) => {
                strip(&mut body);
                json!({"status": st, "body": body})
            }
            None => json!({"status": "窓が答えない"}),
        })
        .collect()
}

/// 1 つのファイルの中の、SQLite の形で読む表（設備の行の「表」→ 作業実績の表「実績」→ 最初の表。窓の pick_table と同じ順）
fn table_of(p: &Path, preferred: &str) -> Option<String> {
    let c = rusqlite::Connection::open_with_flags(p, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let mut st = c.prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name").ok()?;
    let names: Vec<String> = st.query_map([], |r| r.get(0)).ok()?.filter_map(Result::ok).collect();
    Some(lotscope_core::lotlist::pick_table(&names, preferred, lotscope_core::lotlist::WORK_TABLES)).filter(|t| !t.is_empty())
}

/// 作業実績のフォルダの設備ファイルを Parquet に替える → (替えたファイル, 字と数が混ざった列)。更新時刻は元と同じにする（更新が止まった HOT）
/// tables: ファイル名 → 設備の行の「表」
fn to_parquet(folder: &Path, tables: &std::collections::HashMap<String, String>) -> (Vec<PathBuf>, Vec<String>) {
    let (mut done, mut mixed) = (vec![], vec![]);
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder).unwrap().filter_map(|e| e.ok().map(|e| e.path())).collect();
    files.sort();
    for src in files.into_iter().filter(|p| p.extension().is_some_and(|x| x == "sqlite3")) {
        let dst = src.with_extension("parquet");
        let mtime = std::fs::metadata(&src).unwrap().modified().unwrap();
        let name = src.file_name().unwrap().to_string_lossy().into_owned();
        match table_of(&src, tables.get(&name).map(String::as_str).unwrap_or("")) {
            Some(t) => {
                let w = pq_write::sqlite_to_parquet(&src, &t, &dst, 1000).unwrap_or_else(|e| panic!("{}: {e}", src.display()));
                assert!(w.rows > 0, "{}: 行が無い", src.display());
                mixed.extend(w.mixed.iter().map(|c| format!("{}:{c}", src.display())));
            }
            None => {
                std::fs::copy(&src, &dst).unwrap();
            }
        }
        std::fs::File::options().write(true).open(&dst).unwrap().set_modified(mtime).unwrap();
        std::fs::remove_file(&src).unwrap();
        done.push(dst);
    }
    (done, mixed)
}

#[test]
fn parquet_work_log_answers_like_sqlite() {
    let work = common::work("pqdash");
    let mut bk = common::bake::Bake::open("dashboard", &work);
    bk.script = Some(("ui_scene.py", vec![work.to_string_lossy().into_owned(), "dashboard".into()]));
    let o = bk.table_oracle();
    let settings = o["settings"].clone();
    let cases: Vec<Value> = o["cases"].as_array().unwrap().clone();
    // ① SQLite の形
    let want = ask_all(&Lot::new(work.join("db_cache")), &cases, &settings);
    // ② 設備ファイルを Parquet に
    let folder = PathBuf::from(settings["lists"]["work"]["folder"].as_str().unwrap());
    let rows = settings["lists"]["work"]["rows"].as_array().unwrap();
    let tables: std::collections::HashMap<String, String> =
        rows.iter().map(|r| (r["ファイル名"].as_str().unwrap_or("").to_string(), r["表"].as_str().unwrap_or("").to_string())).collect();
    let (made, mixed) = to_parquet(&folder, &tables);
    let picked: Vec<String> = tables.values().filter(|t| !t.is_empty() && *t != "実績").cloned().collect();
    assert!(!picked.is_empty(), "設備の行で表を選んだ設備（場面の TLV）が無い");
    assert!(made.len() >= 10, "Parquet に替えた設備ファイルが少ない: {made:?}");
    assert!(mixed.is_empty(), "字と数が混ざった列がある（Parquet に替えると型が変わる）: {mixed:?}");
    let mut pq = settings.clone();
    pq["lists"]["work"]["pattern"] = json!("実績_*.parquet");
    for r in pq["lists"]["work"]["rows"].as_array_mut().unwrap() {
        let name = r["ファイル名"].as_str().unwrap().replace(".sqlite3", ".parquet");
        r["ファイル名"] = json!(name);
    }
    let got = ask_all(&Lot::new(work.join("db_cache_pq")), &cases, &pq);
    // ②' 型だけ .parquet に替え、設備の行は .sqlite3 の名前のまま（版 3.171.0。「探す」の前）: 拡張子だけ違うファイルを同じ設備として読む
    // （lists::resolve の形式を替えた決まり）。答えは行の名前を替えた形と同じ（違ってよいのは、登録の名前と違うことの印 renamed と、登録の名前の拡張子と、読めない設備ファイルの理由の字だけ）
    let mut only_pattern = settings.clone();
    only_pattern["lists"]["work"]["pattern"] = json!("実績_*.parquet");
    let reformed = ask_all(&Lot::new(work.join("db_cache_pq2")), &cases, &only_pattern);
    let mut drift = vec![];
    for ((c, a), b) in cases.iter().zip(&got).zip(&reformed) {
        let (mut a, mut b) = (a.clone(), b.clone());
        for v in [&mut a, &mut b] {
            drop_key(v, "renamed");
            as_sqlite(v); // 見つからない設備（場面の SL3）の知らせは、登録の名前（.parquet／.sqlite3）を言う
            bad_reason(v); // 読めない設備ファイル（BAD）の理由は、写しの段（書いている途中と見て見送る／読めない）で字が変わる
        }
        if let Some(d) = common::diff(&a, &b, "") {
            drift.push(format!("{}: {d}", c["name"].as_str().unwrap_or("")));
        }
    }
    assert!(
        drift.is_empty(),
        "型だけ替えた形（行は .sqlite3 の名前）の答えが、行の名前を替えた形と違う（{} 組）:\n{}",
        drift.len(),
        drift.join("\n")
    );
    // ③ 比べる
    let mut bad = vec![];
    let (mut answered, mut used_bad) = (0, 0);
    for ((c, w), g) in cases.iter().zip(&want).zip(&got) {
        let (mut w, mut g) = (w.clone(), g.clone());
        as_sqlite(&mut g);
        picked_table(&mut w, &picked);
        let before = w.clone();
        bad_reason(&mut w);
        bad_reason(&mut g);
        used_bad += (before != w) as usize;
        answered += (w["status"] == 200) as usize;
        if let Some(d) = common::diff(&w, &g, "") {
            bad.push(format!("{}: {d}", c["name"].as_str().unwrap_or("")));
        }
    }
    eprintln!(
        "Parquet の作業実績: {} 組（答え {answered}・読めない設備の知らせを含む {used_bad}）・設備ファイル {} 本",
        cases.len(),
        made.len()
    );
    assert!(answered >= 35, "答えた組が少ない: {answered}");
    assert!(bad.is_empty(), "Parquet の形の答えが SQLite の形と違う（{} 組）:\n{}", bad.len(), bad.join("\n"));
}

// ------------------------------------------------------------------ 測り（版 3.168.0。ふだんは流さない）
// 作業実績の設備ファイル 30 本 × 100 万行（TPA_PQ_FILES・TPA_PQ_ROWS で替える）を Parquet で作り、ダッシュボードの場面の設定で
// ① Parquet の形: 最初の問い合わせ（全部の設備の写しと Parquet → SQLite の変え・数え）の所要・パネルごとの所要
// ② SQLite の形: ①の写しを元の設備ファイルにして、同じ問い合わせの所要
// を測って標準エラーに書く。時間は機械で替わるので合否は付けない（答えの数が両方の形で同じことだけ見る）。
//     cd desktop && cargo test --release --locked --test parquet_dash -- --ignored --nocapture measure
// 空きは約 8 GB 要る（Parquet 約 1 GB・写し 2 組）。測った数は program/tools/ui-proposals/2026-12-parquet.json の measured に書く

/// 測る問い合わせ（場面の組の名前。どれも全部の設備を数える形。期間の無い組は 3 年の全部の行を数える）
const MEASURE: [&str; 9] = [
    "組み込み workTotal",
    "組み込み workMonth",
    "組み込み workDays",
    "数字 実績 直近 7 日・合計",
    "並べる 割合（行）・順位",
    "まとめ 合算（名前）",
    "設備グループの段 ライン別×設備",
    "稼働 ガント（版 3.63.0 から窓）",
    "ABC 全期間 合金・作業時間",
];

/// 作り物の作業実績（列は場面の設備ファイルと同じ 16 本。作業開始の順に並ぶ: 本物のファイルは書き足していく）
fn work_batch(eq: usize, rows: usize, days: i64) -> RecordBatch {
    use arrow_array::builder::{Float64Builder, Int64Builder, StringBuilder};
    let mut s = (eq as u64 + 1) * 0x9E37_79B9;
    let mut rnd = move |n: u64| {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s % n
    };
    let today = chrono::NaiveDate::from_ymd_opt(2026, 10, 2).unwrap();
    let mut t: Vec<StringBuilder> = (0..12).map(|_| StringBuilder::new()).collect();
    let (mut th_in, mut th_out, mut wt) = (Float64Builder::new(), Float64Builder::new(), Float64Builder::new());
    let (mut width, mut speed) = (Int64Builder::new(), Int64Builder::new());
    let per_day = rows as f64 / days as f64;
    for i in 0..rows {
        let d = today - chrono::Duration::days(days - (i as f64 / per_day) as i64);
        let start = (i as f64 % per_day / per_day * 1440.0) as i64 + rnd(3) as i64;
        let (h, m) = (start / 60 % 24, start % 60);
        let th = [0.3, 0.5, 1.0, 2.0, 3.0][rnd(5) as usize];
        let w = 500.0 + rnd(55000) as f64 / 10.0;
        let end = d.and_hms_opt(0, 0, 0).unwrap() + chrono::Duration::minutes(start + (12.0 + w / 70.0 * (1.0 + 1.0 / th)) as i64);
        let day = d.format("%Y/%m/%d").to_string();
        let texts = [
            format!("L{:06}C{}", rnd(900_000), rnd(10)),
            format!("{day} {h}:{m:02}:00"),
            day.clone(),
            format!("{h:02}:{m:02}"),
            format!("{:02}:{:02}", (start + 40) / 60 % 24, (start + 40) % 60),
            ["通常", "通常", "通常", "再処理", "試作"][rnd(5) as usize].to_string(),
            ["作業者A", "作業者B", "作業者C"][rnd(3) as usize].to_string(),
            ["A1100", "A5052", "A3004"][rnd(3) as usize].to_string(),
            ["H14", "O", "H24"][rnd(3) as usize].to_string(),
            ["", "", "", "速度落とし", "ロール替え後", "\0"][rnd(6) as usize].to_string(),
            format!("{} {}:{:02}:00", end.format("%Y/%m/%d"), end.format("%-H"), end.format("%M")),
        ];
        for (b, x) in t.iter_mut().zip(&texts) {
            if x == "\0" {
                b.append_null();
            } else {
                b.append_value(x);
            }
        }
        th_in.append_value(th);
        th_out.append_value((th * (0.5 + rnd(45) as f64 / 100.0) * 1000.0).round() / 1000.0);
        width.append_value(800 + rnd(801) as i64);
        wt.append_value(w);
        speed.append_value(80 + rnd(521) as i64);
    }
    let mut f = |i: usize| -> ArrayRef { std::sync::Arc::new(t[i].finish()) };
    let cols: Vec<ArrayRef> = vec![
        f(0),
        f(1),
        f(2),
        f(3),
        f(4),
        f(5),
        f(6),
        std::sync::Arc::new(th_in.finish()),
        std::sync::Arc::new(th_out.finish()),
        std::sync::Arc::new(width.finish()),
        std::sync::Arc::new(wt.finish()),
        std::sync::Arc::new(speed.finish()),
        f(7),
        f(8),
        f(9),
        f(10),
    ];
    RecordBatch::try_from_iter(WORK_COLUMNS.iter().map(|n| n.to_string()).zip(cols)).unwrap()
}

/// 場面の設備ファイルと同じ列（program/tests/lotlist_fixture.py の WORK_COLUMNS）
const WORK_COLUMNS: [&str; 16] = [
    "ロット番号",
    "BOX実績_作業開始_日付",
    "作業日",
    "開始",
    "終了",
    "作業区分",
    "作業者",
    "入側板厚",
    "出側板厚",
    "板幅",
    "重量",
    "速度",
    "合金",
    "調質",
    "備考",
    "BOX実績_作業終了_日付",
];

/// 設備ファイルを files 本作る（設備 E01…。Snappy で圧縮: Parquet を書く道具のふつうの形）
fn make_large(folder: &Path, files: usize, rows: usize) {
    use parquet::arrow::ArrowWriter;
    use parquet::basic::Compression;
    use parquet::file::properties::WriterProperties;
    let jobs = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..jobs {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if i >= files {
                    break;
                }
                let b = work_batch(i, rows, 1095);
                let props = WriterProperties::builder().set_compression(Compression::SNAPPY).build();
                let f = std::fs::File::create(folder.join(format!("実績_E{:02}.parquet", i + 1))).unwrap();
                let mut w = ArrowWriter::try_new(f, b.schema(), Some(props)).unwrap();
                for k in (0..b.num_rows()).step_by(65536) {
                    w.write(&b.slice(k, 65536.min(b.num_rows() - k))).unwrap();
                }
                w.close().unwrap();
            });
        }
    });
}

/// 長い理由の字の頭
fn cut(v: &Value) -> String {
    v.as_str().unwrap_or("").chars().take(60).collect()
}

/// 1 つの形を測る → [(組, 秒, 答え)]。最初の組は、全部の設備の写し（Parquet は SQLite への変え）を含む
fn measure_form(lot: &Lot, cases: &[Value], settings: &Value) -> Vec<(String, f64, Value)> {
    let ask = || Ok(settings.clone());
    let mut out = vec![];
    for c in cases {
        let t = std::time::Instant::now();
        // 写している間は「写しています」（503 copying。写せた設備だけで答えるときは failed に copying の設備）が返る。画面と同じく、
        // 全部の設備を写し終えるまで問い直す（最初の組の所要に写しの時間が入る）
        let (st, mut v) = loop {
            let (st, v) = lot.handle_body_with("POST", "/api/dashboard/query", "", &sent(c), &ask).unwrap();
            let copying = |x: &Value| x["kind"] == "copying";
            if !(st == 503 && copying(&v)) && !v["failed"].as_array().is_some_and(|a| a.iter().any(copying)) {
                break (st, v);
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        };
        let secs = t.elapsed().as_secs_f64();
        strip(&mut v);
        // 答えられない組（行の上限など）も、所要と理由を記録する（合否は付けない）
        let failed = v["failed"].as_array().map(|a| a.len()).unwrap_or(0);
        let why = if st != 200 {
            format!(" {}", cut(&v["error"]))
        } else if failed > 0 {
            format!(" 数えられない設備 {failed}（{}）", cut(&v["failed"][0]["error"]))
        } else {
            String::new()
        };
        eprintln!("  {:<36} {secs:>8.2} 秒 {st}{why}", c["name"].as_str().unwrap_or(""));
        as_sqlite(&mut v);
        out.push((c["name"].as_str().unwrap().to_string(), secs, v));
    }
    out
}

#[test]
#[ignore]
fn measure() {
    let files: usize = std::env::var("TPA_PQ_FILES").ok().and_then(|s| s.parse().ok()).unwrap_or(30);
    let rows: usize = std::env::var("TPA_PQ_ROWS").ok().and_then(|s| s.parse().ok()).unwrap_or(1_000_000);
    let work = common::work("pqmeasure");
    let mut bk = common::bake::Bake::open("dashboard", &work);
    bk.script = Some(("ui_scene.py", vec![work.to_string_lossy().into_owned(), "dashboard".into()]));
    let o = bk.table_oracle();
    let cases: Vec<Value> =
        MEASURE.iter().map(|n| o["cases"].as_array().unwrap().iter().find(|c| c["name"] == *n).unwrap().clone()).collect();
    let big = work.join("大きい実績");
    std::fs::create_dir_all(&big).unwrap();
    let t = std::time::Instant::now();
    make_large(&big, files, rows);
    let bytes: u64 = std::fs::read_dir(&big).unwrap().filter_map(|e| e.ok()?.metadata().ok()).map(|m| m.len()).sum();
    eprintln!(
        "Parquet {files} 本 × {rows} 行を作った: {:.1} 秒・{:.1} MB（1 本 {:.1} MB）",
        t.elapsed().as_secs_f64(),
        bytes as f64 / 1e6,
        bytes as f64 / 1e6 / files as f64
    );
    let mut s = o["settings"].clone();
    let wl = &mut s["lists"]["work"];
    wl["folder"] = json!(big.to_string_lossy());
    wl["pattern"] = json!("実績_*.parquet");
    wl["refresh_seconds"] = json!(86400);
    wl["stale_hours"] = json!(1_000_000);
    wl["rows"] = json!((1..=files)
        .map(|i| json!({"キー": format!("big{i:02}"), "ファイル名": format!("実績_E{i:02}.parquet"), "ファイルID": "", "並び": null, "表": "", "表示": "有", "設備名": format!("E{i:02}")}))
        .collect::<Vec<_>>());
    let pq_cache = work.join("cache_pq");
    eprintln!("Parquet の形:");
    let pq = measure_form(&Lot::new(pq_cache.clone()), &cases, &s);
    // SQLite の形: Parquet の形の写し（設備ごとの SQLite）を元の設備ファイルにする（同じ中身）
    for i in 1..=files {
        let g = std::fs::read_dir(pq_cache.join("work_log"))
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .find(|p| {
                p.file_name().unwrap().to_string_lossy().starts_with(&format!("work_log_big{i:02}.g"))
                    && p.extension().is_some_and(|x| x == "sqlite3")
            })
            .unwrap();
        std::fs::rename(&g, big.join(format!("実績_E{i:02}.sqlite3"))).unwrap();
        std::fs::remove_file(big.join(format!("実績_E{i:02}.parquet"))).unwrap();
    }
    std::fs::remove_dir_all(&pq_cache).unwrap();
    let wl = &mut s["lists"]["work"];
    wl["pattern"] = json!("実績_*.sqlite3");
    for r in wl["rows"].as_array_mut().unwrap() {
        r["ファイル名"] = json!(r["ファイル名"].as_str().unwrap().replace(".parquet", ".sqlite3"));
    }
    eprintln!("SQLite の形:");
    let sq = measure_form(&Lot::new(work.join("cache_sq")), &cases, &s);
    eprintln!("パネルの所要（秒。最初の組は全部の設備の写し〈Parquet は SQLite への変え〉を含む）");
    eprintln!("{:<40} {:>10} {:>10}", "パネル", "Parquet", "SQLite");
    let mut bad = vec![];
    for ((n, a, pa), (_, b, pb)) in pq.iter().zip(&sq) {
        eprintln!("{n:<40} {a:>10.2} {b:>10.2}");
        if let Some(d) = common::diff(pb, pa, "") {
            bad.push(format!("{n}: {d}"));
        }
    }
    assert!(bad.is_empty(), "答えが両方の形で違う: {bad:?}");
}
