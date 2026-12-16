//! Parquet の型の写し方の事例の表（program/tests/fixtures/parquet_cases.json。人が仕様から書いた答え）を、窓の
//! src/parquet_src.rs で確かめる（版 3.167.0）。事例ごとに Arrow の列を作り、本物の Parquet のファイルに書き（ArrowWriter）、
//! 写しの係と同じ to_sqlite で SQLite に変え、typeof と値を比べる（読む道〈Parquet の型の戻し方〉ごと確かめる）。
//! ほかに: 列の名前の決まり・書きかけの Parquet（末尾の欠け）を footer_check が止める・info（行の数と列）・head_db（先頭だけ）。
mod common;

use arrow_array::builder::{Int64Builder, ListBuilder};
use arrow_array::types::*;
use arrow_array::*;
use arrow_schema::{DataType, Field, Fields, Schema};
use lotscope_core::parquet_src;
use parquet::arrow::ArrowWriter;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

fn table() -> Value {
    let p = common::program().join("tests").join("fixtures").join("parquet_cases.json");
    serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
}

fn ints(v: &[Value]) -> Vec<Option<i64>> {
    v.iter().map(|x| x.as_i64()).collect()
}

fn floats(v: &[Value]) -> Vec<Option<f64>> {
    v.iter()
        .map(|x| match x {
            Value::Null => None,
            Value::String(s) => Some(match s.as_str() {
                "NaN" => f64::NAN,
                "Infinity" => f64::INFINITY,
                "-Infinity" => f64::NEG_INFINITY,
                o => panic!("知らない小数の字 {o}"),
            }),
            n => n.as_f64(),
        })
        .collect()
}

fn texts(v: &[Value]) -> Vec<Option<&str>> {
    v.iter().map(Value::as_str).collect()
}

fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn decimals(v: &[Value]) -> Vec<Option<i128>> {
    v.iter().map(|x| x.as_str().map(|s| s.parse().unwrap())).collect()
}

/// 事例の型の名前と値 → Arrow の列
fn column(ty: &str, v: &[Value]) -> ArrayRef {
    let utc = Some(Arc::<str>::from("UTC"));
    match ty {
        "int64" => Arc::new(Int64Array::from(ints(v))),
        "int8" => Arc::new(Int8Array::from(ints(v).into_iter().map(|x| x.map(|x| x as i8)).collect::<Vec<_>>())),
        "uint16" => Arc::new(UInt16Array::from(ints(v).into_iter().map(|x| x.map(|x| x as u16)).collect::<Vec<_>>())),
        "uint32" => Arc::new(UInt32Array::from(ints(v).into_iter().map(|x| x.map(|x| x as u32)).collect::<Vec<_>>())),
        "uint64" => Arc::new(UInt64Array::from(v.iter().map(Value::as_u64).collect::<Vec<_>>())),
        "float64" => Arc::new(Float64Array::from(floats(v))),
        "float32" => Arc::new(Float32Array::from(floats(v).into_iter().map(|x| x.map(|x| x as f32)).collect::<Vec<_>>())),
        "float16" => {
            type F16 = <Float16Type as ArrowPrimitiveType>::Native;
            Arc::new(Float16Array::from(floats(v).into_iter().map(|x| x.map(|x| F16::from_f32(x as f32))).collect::<Vec<_>>()))
        }
        "bool" => Arc::new(BooleanArray::from(v.iter().map(Value::as_bool).collect::<Vec<_>>())),
        "utf8" => Arc::new(StringArray::from(texts(v))),
        "large_utf8" => Arc::new(LargeStringArray::from(texts(v))),
        "utf8_view" => Arc::new(StringViewArray::from(texts(v))),
        "dict_utf8" => Arc::new(texts(v).into_iter().collect::<DictionaryArray<Int32Type>>()),
        "binary" => {
            let b: Vec<Vec<u8>> = texts(v).into_iter().map(|s| hex(s.unwrap())).collect();
            Arc::new(BinaryArray::from_iter_values(b))
        }
        "date32" => Arc::new(Date32Array::from(ints(v).into_iter().map(|x| x.map(|x| x as i32)).collect::<Vec<_>>())),
        "date64" => Arc::new(Date64Array::from(ints(v))),
        "timestamp_s" => Arc::new(TimestampSecondArray::from(ints(v))),
        "timestamp_ms" => Arc::new(TimestampMillisecondArray::from(ints(v))),
        "timestamp_us" => Arc::new(TimestampMicrosecondArray::from(ints(v))),
        "timestamp_ns" => Arc::new(TimestampNanosecondArray::from(ints(v))),
        "timestamp_s_utc" => Arc::new(TimestampSecondArray::from(ints(v)).with_timezone_opt(utc)),
        "timestamp_ms_utc" => Arc::new(TimestampMillisecondArray::from(ints(v)).with_timezone_opt(utc)),
        "time32_s" => Arc::new(Time32SecondArray::from(ints(v).into_iter().map(|x| x.map(|x| x as i32)).collect::<Vec<_>>())),
        "time32_ms" => Arc::new(Time32MillisecondArray::from(ints(v).into_iter().map(|x| x.map(|x| x as i32)).collect::<Vec<_>>())),
        "time64_us" => Arc::new(Time64MicrosecondArray::from(ints(v))),
        "time64_ns" => Arc::new(Time64NanosecondArray::from(ints(v))),
        "duration_s" => Arc::new(DurationSecondArray::from(ints(v))),
        "duration_ms" => Arc::new(DurationMillisecondArray::from(ints(v))),
        "decimal128_10_2" => Arc::new(Decimal128Array::from(decimals(v)).with_precision_and_scale(10, 2).unwrap()),
        "decimal128_18_0" => Arc::new(Decimal128Array::from(decimals(v)).with_precision_and_scale(18, 0).unwrap()),
        "decimal128_38_0" => Arc::new(Decimal128Array::from(decimals(v)).with_precision_and_scale(38, 0).unwrap()),
        "decimal256_40_3" => Arc::new(
            Decimal256Array::from(decimals(v).into_iter().map(|x| x.map(arrow_buffer::i256::from_i128)).collect::<Vec<_>>())
                .with_precision_and_scale(40, 3)
                .unwrap(),
        ),
        "list_int64" => {
            let mut b = ListBuilder::new(Int64Builder::new());
            for x in v {
                match x {
                    Value::Null => b.append(false),
                    Value::Array(xs) => {
                        for e in xs {
                            b.values().append_option(e.as_i64());
                        }
                        b.append(true);
                    }
                    o => panic!("{o}"),
                }
            }
            Arc::new(b.finish())
        }
        "struct_b_a" => {
            let bs: Vec<Option<&str>> = v.iter().map(|x| x.get("b").and_then(Value::as_str)).collect();
            let a_s: Vec<Option<i64>> = v.iter().map(|x| x.get("a").and_then(Value::as_i64)).collect();
            let nulls: Vec<bool> = v.iter().map(|x| !x.is_null()).collect();
            let fields = Fields::from(vec![Field::new("b", DataType::Utf8, true), Field::new("a", DataType::Int64, true)]);
            Arc::new(StructArray::new(
                fields,
                vec![Arc::new(StringArray::from(bs)), Arc::new(Int64Array::from(a_s))],
                Some(arrow_buffer::NullBuffer::from(nulls)),
            ))
        }
        o => panic!("事例の型 {o} を試験が知らない"),
    }
}

/// 列 1 つの Parquet を書く
fn write(path: &Path, name: &str, col: ArrayRef) {
    let schema = Arc::new(Schema::new(vec![Field::new(name, col.data_type().clone(), true)]));
    let batch = RecordBatch::try_new(schema.clone(), vec![col]).unwrap();
    let mut w = ArrowWriter::try_new(std::fs::File::create(path).unwrap(), schema, None).unwrap();
    w.write(&batch).unwrap();
    w.close().unwrap();
}

/// UTC の日時の字 → この PC の時刻の字（秒未満はそのまま）
fn local_of(utc: &str) -> String {
    let (main, frac) = utc.split_at(19);
    let t = chrono::NaiveDateTime::parse_from_str(main, "%Y-%m-%d %H:%M:%S").unwrap().and_utc().timestamp();
    let l = chrono::DateTime::from_timestamp(t + parquet_src::local_offset(t), 0).unwrap();
    format!("{}{frac}", l.format("%Y-%m-%d %H:%M:%S"))
}

fn got(c: &rusqlite::Connection, table: &str, col: &str) -> Vec<(String, Value)> {
    let q = lotscope_core::lotlist::qi;
    let mut st = c.prepare(&format!("SELECT typeof({0}), {0} FROM {1} ORDER BY rowid", q(col), q(table))).unwrap();
    let rows = st
        .query_map([], |r| {
            let ty: String = r.get(0)?;
            let v = match r.get_ref(1)? {
                rusqlite::types::ValueRef::Null => Value::Null,
                rusqlite::types::ValueRef::Integer(i) => Value::from(i),
                rusqlite::types::ValueRef::Real(f) => {
                    if f.is_infinite() {
                        Value::from(if f > 0.0 { "Infinity" } else { "-Infinity" })
                    } else {
                        Value::from(f)
                    }
                }
                rusqlite::types::ValueRef::Text(t) => Value::from(String::from_utf8_lossy(t).into_owned()),
                rusqlite::types::ValueRef::Blob(b) => Value::from(b.iter().map(|x| format!("{x:02x}")).collect::<String>()),
            };
            Ok((ty, v))
        })
        .unwrap();
    rows.map(Result::unwrap).collect()
}

#[test]
fn each_type_like_the_table() {
    let t = table();
    let cases = t["cases"].as_array().unwrap();
    assert!(cases.len() >= 30, "事例は 30 以上");
    // 時差の写しを見分けるため、この試験の間は日本の時刻帯にする（UTC の PC〈CI〉では時差 0 で、時差を足さない割れが素通りした）。
    // Unix は TZ を見る（POSIX の字なので時刻帯の表が無くてよい）。Windows は TZ を見ないので、PC の時刻帯のまま比べる
    #[cfg(unix)]
    {
        std::env::set_var("TZ", "JST-9");
        assert_eq!(parquet_src::local_offset(1_704_067_200), 9 * 3600, "時刻帯が効いている");
    }
    let work = common::work("parquet-cases");
    std::fs::create_dir_all(&*work).unwrap();
    let mut bad = vec![];
    for (k, c) in cases.iter().enumerate() {
        let name = c["name"].as_str().unwrap();
        let src = work.join(format!("c{k}.parquet"));
        let dst = work.join(format!("c{k}.sqlite3"));
        write(&src, "値", column(c["type"].as_str().unwrap(), c["values"].as_array().unwrap()));
        let n = parquet_src::to_sqlite(&src, &dst, "表", &|_, _| false).unwrap_or_else(|e| panic!("{name}: {}", e.text));
        let want: Vec<(String, Value)> = c["expect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                let ty = e[0].as_str().unwrap();
                match ty {
                    "text_local" => ("text".to_string(), Value::from(local_of(e[1].as_str().unwrap()))),
                    _ => (ty.to_string(), e[1].clone()),
                }
            })
            .collect();
        assert_eq!(n as usize, want.len(), "{name}: 行の数");
        let have = got(&rusqlite::Connection::open(&dst).unwrap(), "表", "値");
        if have != want {
            bad.push(format!("{name}: 期待 {want:?} ／ 写し {have:?}"));
        }
    }
    assert!(bad.is_empty(), "写し方が表と違う:\n{}", bad.join("\n"));
}

#[test]
fn tables_like_the_table() {
    for c in table()["tables"].as_array().unwrap() {
        assert_eq!(parquet_src::table_name(Path::new(c["file"].as_str().unwrap())), c["expect"].as_str().unwrap(), "{}", c["name"]);
    }
}

#[test]
fn names_like_the_table() {
    for c in table()["names"].as_array().unwrap() {
        let fields: Vec<String> = c["fields"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
        let want: Vec<String> = c["expect"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
        assert_eq!(parquet_src::column_names(&fields), want, "{}", c["name"]);
    }
}

/// 名前の重なる列も SQLite の表になる・info は末尾の情報から行の数と列・head_db は先頭だけ（アプリの関数つき）
#[test]
fn info_and_head() {
    let work = common::work("parquet-info");
    std::fs::create_dir_all(&*work).unwrap();
    let src = work.join("実績_01.parquet");
    let n = 30_000;
    let a: ArrayRef = Arc::new(Int64Array::from_iter_values(0..n));
    let b: ArrayRef = Arc::new(StringArray::from_iter_values((0..n).map(|i| format!("CR{}", i % 3))));
    let schema = Arc::new(Schema::new(vec![Field::new("番号", DataType::Int64, false), Field::new("番号", DataType::Utf8, false)]));
    let mut w = ArrowWriter::try_new(std::fs::File::create(&src).unwrap(), schema.clone(), None).unwrap();
    w.write(&RecordBatch::try_new(schema, vec![a, b]).unwrap()).unwrap();
    w.close().unwrap();
    let (table, rows, cols) = parquet_src::info(&src).unwrap();
    assert_eq!((table.as_str(), rows), ("実績_01", n));
    assert_eq!(cols, vec!["番号".to_string(), "番号_2".to_string()]);
    let c = parquet_src::head_db(&src, parquet_src::HEAD_ROWS).unwrap();
    let k: i64 = c.query_row("SELECT COUNT(*) FROM \"実績_01\"", [], |r| r.get(0)).unwrap();
    assert_eq!(k, parquet_src::HEAD_ROWS as i64, "先頭だけ");
    let s: String = c.query_row("SELECT SortKey(\"番号_2\") FROM \"実績_01\" LIMIT 1", [], |r| r.get(0)).unwrap();
    assert_eq!(s, "CR0", "アプリの関数が入っている");
    let dst = work.join("x.sqlite3");
    let seen = std::sync::Mutex::new((0u64, 0u64));
    let tick = |d: u64, t: u64| {
        *seen.lock().unwrap() = (d, t);
        false
    };
    assert_eq!(parquet_src::to_sqlite(&src, &dst, &table, &tick).unwrap(), n, "全部の行");
    let (d, t) = *seen.lock().unwrap();
    assert!(t == n as u64 && d > 0 && d < t, "途中の知らせは済んだ行と全部の行（{d} / {t}）");
    let stopped = parquet_src::to_sqlite(&src, &dst, &table, &|_, _| true).unwrap_err();
    assert!(!stopped.full && stopped.stopped);
}

/// 書きかけ（末尾の欠け）・印の無いファイルは footer_check が止める。書き終えたファイルは通す
#[test]
fn footer_check_stops_partial_files() {
    let work = common::work("parquet-footer");
    std::fs::create_dir_all(&*work).unwrap();
    let src = work.join("a.parquet");
    write(&src, "x", Arc::new(Int64Array::from(vec![1, 2, 3])));
    assert!(parquet_src::footer_check(&src).is_ok());
    let all = std::fs::read(&src).unwrap();
    for cut in [all.len() - 1, all.len() - 8, all.len() / 2, 4] {
        let p = work.join(format!("cut{cut}.parquet"));
        std::fs::write(&p, &all[..cut]).unwrap();
        assert!(parquet_src::footer_check(&p).is_err(), "{cut} バイトで切ったファイルは止める");
    }
    let mut broken = all.clone();
    let k = broken.len() - 10;
    broken[k] ^= 0xff; // 末尾の情報の長さを壊す
    let p = work.join("broken.parquet");
    std::fs::write(&p, &broken).unwrap();
    assert!(parquet_src::footer_check(&p).is_err(), "末尾の情報が読めない");
    assert!(parquet_src::is_parquet(Path::new("x/A.PARQUET")) && !parquet_src::is_parquet(Path::new("x/a.sqlite3")));
}

/// 試験用の作業実績の Parquet（設備・数の 2 列。n 行）
fn work_log(path: &Path, n: i64) {
    let a: ArrayRef = Arc::new(StringArray::from_iter_values((0..n).map(|i| format!("CR{}", i % 2 + 1))));
    let b: ArrayRef = Arc::new(Int64Array::from_iter_values(0..n));
    let schema = Arc::new(Schema::new(vec![Field::new("設備", DataType::Utf8, false), Field::new("数", DataType::Int64, false)]));
    let mut w = ArrowWriter::try_new(std::fs::File::create(path).unwrap(), schema.clone(), None).unwrap();
    w.write(&RecordBatch::try_new(schema, vec![a, b]).unwrap()).unwrap();
    w.close().unwrap();
}

/// 写しの係を流す試験の錠（試験の空き TPA_DISK_FREE_MB を立てる間、ほかの試験の写しの係に効かせない）
static MIRRORS: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn leftovers(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    v.sort();
    v
}

/// 写しの係（mirror.rs）の Parquet の道: 生で写す → 末尾を確かめる → SQLite の写しに変える → 世代の写しとして読める。
/// 書きかけ（末尾の欠け）は見送り（busy）、作業のファイルを残さない。変える決まりの版（conv）が違う台帳は写し直す。
/// 止まった窓が残した `<キー>.g<n>.parquet.tmp` は掃除する
#[test]
fn mirror_turns_parquet_into_a_generation() {
    use lotscope_core::mirror::{DbMirror, LEDGER};
    let _one = MIRRORS.lock().unwrap_or_else(|e| e.into_inner());
    let work = common::work("parquet-mirror");
    let share = work.join("share");
    let cache = work.join("cache");
    std::fs::create_dir_all(&share).unwrap();
    let src = share.join("実績_CR1.parquet");
    let all = {
        work_log(&src, 5000);
        std::fs::read(&src).unwrap()
    };
    // 1. 書きかけ（末尾の欠け）: 見送り・写しも作業のファイルも無い
    std::fs::write(&src, &all[..all.len() - 10]).unwrap();
    let m = DbMirror::new("work_log_CR1", &src.display().to_string(), &cache, 60, 36.0);
    let r = m.refresh();
    assert_eq!((r["busy"].as_bool(), r["updated"].as_bool()), (Some(true), Some(false)), "{r}");
    assert!(r["reason"].as_str().unwrap().contains("書いている途中"), "{r}");
    assert!(m.read_path().is_none());
    assert_eq!(leftovers(&cache), Vec::<String>::new(), "作業のファイルを残さない");
    // 2. 書き終えた: 世代の写し（SQLite）になり、表の名前はファイルの名前
    std::fs::write(&src, &all).unwrap();
    let r = m.refresh();
    assert_eq!(r["updated"], true, "{r}");
    let p = m.read_path().unwrap();
    assert!(p.extension().unwrap() == "sqlite3", "{p:?}");
    let c = lotscope_core::lotlist::connect_ro(&p).unwrap();
    let (n, s): (i64, i64) = c.query_row("SELECT COUNT(*), SUM(\"数\") FROM \"実績_CR1\"", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert_eq!((n, s), (5000, 5000 * 4999 / 2));
    drop(c);
    let ledger: Value = serde_json::from_slice(&std::fs::read(cache.join(LEDGER)).unwrap()).unwrap();
    assert_eq!(ledger["work_log_CR1"]["signature"]["conv"], parquet_src::CONV_VERSION, "変える決まりの版を印に入れる");
    // 3. 変わらなければ写さない。止まった窓の残した生の写しは掃除する
    let stray = cache.join("work_log_CR1.g9.parquet.tmp");
    std::fs::write(&stray, b"x").unwrap();
    let r = m.refresh();
    assert_eq!(r["skipped"], true, "{r}");
    assert!(!stray.exists(), "残った生の写しを掃除する");
    // 4. 変える決まりの版が違う（前の版が変えた写し）なら、元が同じでも写し直す
    let mut l = ledger.clone();
    l["work_log_CR1"]["signature"]["conv"] = Value::from(parquet_src::CONV_VERSION - 1);
    std::fs::write(cache.join(LEDGER), serde_json::to_vec(&l).unwrap()).unwrap();
    let r = m.refresh();
    assert_eq!(r["updated"], true, "版の違う写しは写し直す: {r}");
    // 5. Parquet として読めない（印はあるが中が壊れている）: 見送り・作業のファイルを残さない
    let mut broken = all.clone();
    let k = broken.len() - 8;
    broken[k] ^= 0x5a; // 末尾の情報の長さを壊す
    std::fs::write(&src, &broken).unwrap();
    let r = m.refresh();
    assert_eq!((r["busy"].as_bool(), r["updated"].as_bool()), (Some(true), Some(false)), "1 回目は書いている途中と見る: {r}");
    assert_eq!(leftovers(&cache), Vec::<String>::new(), "作業のファイルを残さない");
    assert!(m.read_path().is_some(), "前の写しを使い続ける");
    // 6. 同じ印のまま 2 回続けて読めなければ、壊れていると言い、busy を外す（ふつうの間隔に戻る）
    let r = m.refresh();
    assert_eq!((r["busy"].as_bool(), r["updated"].as_bool()), (None, Some(false)), "2 回目は busy でない: {r}");
    assert!(r["reason"].as_str().unwrap().contains("壊れているか、Parquet ではありません"), "{r}");
    // 7. 手元の空きが見込みより少なければ、写さずに見送る（作業のファイルを作らない・何度でも同じ）。空きができれば写す
    work_log(&src, 6000);
    std::env::set_var("TPA_DISK_FREE_MB", "0");
    for _ in 0..2 {
        let r = m.refresh();
        assert_eq!((r["busy"].as_bool(), r["updated"].as_bool()), (None, Some(false)), "{r}");
        let why = r["reason"].as_str().unwrap();
        assert!(why.contains("ディスクの空きが足りない") && why.contains("空き 0 MB・要る見込み"), "{r}");
        assert_eq!(leftovers(&cache), Vec::<String>::new(), "写していない");
    }
    std::env::remove_var("TPA_DISK_FREE_MB");
    assert_eq!(m.refresh()["updated"], true, "空きができれば写す");
    // 8. フォルダの Parquet（Spark などの形）は、まだ読めないと言う
    let dir = share.join("spark.parquet");
    std::fs::create_dir_all(&dir).unwrap();
    let d = DbMirror::new("lot", &dir.display().to_string(), &cache, 60, 36.0);
    let r = d.refresh();
    assert_eq!(r["reason"], parquet_src::DIR_TEXT, "{r}");
    assert!(d.not_ready_text().contains(parquet_src::DIR_TEXT));
}

/// 列の無い Parquet（空の表）
fn no_columns(path: &Path) {
    let schema = Arc::new(Schema::empty());
    let b = RecordBatch::try_new_with_options(schema.clone(), vec![], &RecordBatchOptions::new().with_row_count(Some(3))).unwrap();
    let mut w = ArrowWriter::try_new(std::fs::File::create(path).unwrap(), schema, None).unwrap();
    w.write(&b).unwrap();
    w.close().unwrap();
}

/// 「確かめる」と写しの係は同じ決まりで答える: 「開けました」と言うファイルは写せ、写せないファイルは同じ訳で「読めません」と言う
#[test]
fn check_and_mirror_agree() {
    use lotscope_core::mirror::DbMirror;
    let _one = MIRRORS.lock().unwrap_or_else(|e| e.into_inner());
    let work = common::work("parquet-agree");
    let share = work.join("share");
    std::fs::create_dir_all(&share).unwrap();
    let check = |p: &Path| lotscope_core::builder::check_sqlite(&p.display().to_string(), "", "仕掛", "");
    // SQLite が自分の表に使う名で始まるファイル: 表は「表_」を前に足した名で、写しも同じ名で読める
    let a = share.join("sqlite_x.parquet");
    work_log(&a, 10);
    let r = check(&a);
    assert_eq!((r["ok"].as_bool(), r["detail"]["table"].as_str()), (Some(true), Some("表_sqlite_x")), "{r}");
    let m = DbMirror::new("a", &a.display().to_string(), &work.join("cache"), 60, 36.0);
    assert_eq!(m.refresh()["updated"], true);
    let c = lotscope_core::lotlist::connect_ro(&m.read_path().unwrap()).unwrap();
    assert_eq!(c.query_row("SELECT COUNT(*) FROM \"表_sqlite_x\"", [], |r| r.get::<_, i64>(0)).unwrap(), 10);
    // 列の無いファイル: どちらも「列が 1 本もありません」
    let z = share.join("zero.parquet");
    no_columns(&z);
    let r = check(&z);
    assert_eq!(r["ok"], false, "{r}");
    assert!(r["message"].as_str().unwrap().contains("列が 1 本もありません"), "{r}");
    let m = DbMirror::new("z", &z.display().to_string(), &work.join("cache"), 60, 36.0);
    let r = m.refresh();
    assert!(r["updated"] == false && r["reason"].as_str().unwrap().contains("列が 1 本もありません"), "{r}");
    // フォルダの Parquet は、確かめるも同じ字
    let dir = share.join("spark.parquet");
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(check(&dir)["message"], format!("{}。", parquet_src::DIR_TEXT));
}

/// 接続の確かめ（POST /api/sources/check の check_sqlite）は Parquet も開ける: 表はファイルの名前・行の数・設備の列の値の例。
/// 読めない Parquet は「Parquet のファイルとして読めません」
#[test]
fn check_opens_parquet() {
    let work = common::work("parquet-check");
    std::fs::create_dir_all(&*work).unwrap();
    let src = work.join("実績_CR1.parquet");
    work_log(&src, 3000);
    let r = lotscope_core::builder::check_sqlite(&src.display().to_string(), "", "作業実績", "設備");
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["detail"]["table"], "実績_CR1");
    assert_eq!(r["detail"]["rows"], 3000);
    let msg = r["message"].as_str().unwrap();
    assert!(msg.contains("設備の列「設備」の値の例: CR1・CR2。"), "{msg}");
    assert!(msg.starts_with("開けました（Parquet。手元で SQLite の写しに変えて使います）。表 1 個"), "Parquet であることを言う: {msg}");
    let r = lotscope_core::builder::check_sqlite(&src.display().to_string(), "", "作業実績", "無い列");
    assert_eq!(r["ok"], false, "{r}");
    let bad = work.join("bad.parquet");
    std::fs::write(&bad, b"PAR1 not really PAR1").unwrap();
    let r = lotscope_core::builder::check_sqlite(&bad.display().to_string(), "", "作業実績", "");
    assert_eq!(r["ok"], false);
    assert!(r["message"].as_str().unwrap().starts_with("Parquet のファイルとして読めません"), "{r}");
}
