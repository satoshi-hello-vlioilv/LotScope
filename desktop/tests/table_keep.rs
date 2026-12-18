//! 表の名の引き継ぎ（版 3.173.0。利用者の不具合 2026-12-18「sqlite3 で読み込んで作っていた後、parquet などデータファイル名やファイル形式を
//! 変更すると書式が初期化されてしまう」）: 一覧の書式・並べ方・ピボットの組み・カードの形・保存した見え方は「元 ＋ 表の名」を鍵に覚える
//! （lotlist.js の scope・target・colTable と、表示の書式〈display_formats の 表〉・見え方〈view:…〉・カードの形〈card:…〉）。
//! 表が 1 つしか無い Parquet の写しの表の名をファイル名の幹から作ると、ファイルの名前・形式を替えたとたんに表の名が替わり、鍵が外れて
//! 書式などが初期化されたように見える。この本は、ファイルを替えても窓が答える表の名（一覧の答えの table）が前と同じかを見る。
//! 写しの表の名の決まり（mirror.rs の TableRule・parquet_table）: 登録の表 → 前の写しで列の並びが同じ表 → この PC の前の写しで読んでいた表
//! （台帳 _mirror.json の table。前の版の台帳は写しの中から決め直す）→ 既定（作業実績は「実績」）→ ファイル名の幹。
//!   ① 品質データ: SQLite（表「品質情報」）→ 同じ中身の Parquet に替える。前の表を覚えている画面（table=品質情報）も、覚えの無い引きも「品質情報」
//!   ② Parquet の名前だけ替える: 「品質情報」のまま
//!   ③ 別の PC（写しの置き場が空）: 設定の表（lot_list.table）が「品質情報」なら「品質情報」
//!   ④ 作業実績: SQLite の表が「作業実績」・設備の行の表は空 → Parquet に替えても「作業実績」（既定の「実績」にしない）
//!   ⑤⑥ 足したデータ元: SQLite（表「受入記録」。候補に当たらない名）→ Parquet → また SQLite に戻しても「受入記録」
//!   ⑦ 既に初期化された人の戻し方: 登録の表を後から前の名にすると、元が変わらなくても写し直して前の名で読む
//!   ⑧ SQLite に表が 2 つあり既定でない表（控え）を見ていた: その表だけの Parquet は、前の写しで列の並びが同じ表の名（控え）で写す
//!   ⑨ 作業実績の設備のファイルを名前と形式を一緒に替えた（実績_CR1.sqlite3 → CR1.parquet）: 「探す」が列の並びを確かめて同じキーに結ぶ
//!   ⑩⑪⑫ 品質・データ元・作業実績の元の場所を替えて保存すると、登録の表が空なら前に読んでいた表の名を置く（前の元を読んだことの無い PC も
//!      同じ名で読む）。場所を替えない保存し直しでは置かない
//!   ⑬ ⑧ を保存の道で: 置くのは列の並びが同じ前の表（既定の表を置かない）。どれか分からなければ置かない（作った後の採点の割れ 1）
//!   ⑭ 表は場所・ファイルと同じ書き込みで置く（答えの行に表があり、版が共有の行と同じ。割れ 4）
//!   ⑯ 作業実績の「結ぶファイル」で選び直したときも、表が空なら前に読んでいた表の名を同じ書き込みで置く
//!   ⑮ 窓が置く品質の表の行は版 0（画面が続けて表を開いたときの版 0 で保存しても 409 にならない。割れ 2）
mod common;
#[path = "common/pq_write.rs"]
mod pq_write;

use lotscope_core::lot::Lot;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

/// 品質データの SQLite（表「品質情報」と、候補に当たらない別の表「控え」）
fn quality_sqlite(dir: &Path) -> PathBuf {
    let p = dir.join("品質.sqlite3");
    let c = rusqlite::Connection::open(&p).unwrap();
    c.execute_batch(
        "CREATE TABLE [品質情報] ([ロット番号] TEXT, [合金] TEXT, [重量] REAL);
         INSERT INTO [品質情報] VALUES ('L1', '5052', 1.5), ('L2', '3004', 2.0), ('L3', '5052', 2.5);
         CREATE TABLE [控え] ([メモ] TEXT); INSERT INTO [控え] VALUES ('x');",
    )
    .unwrap();
    p
}

/// 写し終えるまで待つ（元を替えた直後は 503 copying）。30 秒まで
fn wait(ask: impl Fn() -> (u16, Value)) -> Value {
    for _ in 0..300 {
        let (st, v) = ask();
        if st == 200 {
            return v;
        }
        assert_eq!(v["kind"], "copying", "{v}");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!("30 秒待っても写し終えない");
}

/// 品質の一覧を引く（q は問い合わせの字）→ 答え
fn list(lot: &Lot, src: &RefCell<(String, String)>, q: &str) -> Value {
    let ask = || {
        let (s, t) = src.borrow().clone();
        Ok(json!({"source": s, "refresh_seconds": 60, "stale_hours": 36, "table": t, "page_size": 500}))
    };
    wait(|| lot.handle_with("GET", "/api/lotlist", q, &ask).expect("窓が答える"))
}

#[test]
fn quality_table_survives_file_change() {
    let work = common::work("tablekeep");
    let sq = quality_sqlite(&work);
    let src = RefCell::new((sq.display().to_string(), String::new()));
    let lot = Lot::new(work.join("db_cache"));
    let v = list(&lot, &src, "page=1");
    assert_eq!(v["table"], "品質情報", "SQLite の形: 候補の「品質情報」を読む");
    let n = v["count"].clone();
    // ① SQLite → Parquet（中身は同じ）
    let pq = work.join("品質データ.parquet");
    pq_write::sqlite_to_parquet(&sq, "品質情報", &pq, 1000).unwrap();
    *src.borrow_mut() = (pq.display().to_string(), String::new());
    lot.invalidate();
    let mut bad = vec![];
    for q in ["page=1&table=%E5%93%81%E8%B3%AA%E6%83%85%E5%A0%B1", "page=1"] {
        let v = list(&lot, &src, q);
        if v["table"] != "品質情報" || v["count"] != n {
            bad.push(format!("① Parquet に替えた（{q}）: 表 {} ・ {} 行", v["table"], v["count"]));
        }
    }
    // ② Parquet の名前だけ替える
    let pq2 = work.join("品質データ_2.parquet");
    std::fs::rename(&pq, &pq2).unwrap();
    *src.borrow_mut() = (pq2.display().to_string(), String::new());
    lot.invalidate();
    let v = list(&lot, &src, "page=1");
    if v["table"] != "品質情報" {
        bad.push(format!("② Parquet の名前を替えた: 表 {}", v["table"]));
    }
    // ③ 別の PC（写しの置き場が空）・設定の表が「品質情報」
    let fresh = Lot::new(work.join("db_cache_other_pc"));
    let src3 = RefCell::new((pq2.display().to_string(), "品質情報".to_string()));
    let v = list(&fresh, &src3, "page=1");
    if v["table"] != "品質情報" {
        bad.push(format!("③ 別の PC・設定の表「品質情報」: 表 {}", v["table"]));
    }
    assert!(bad.is_empty(), "ファイルを替えると表の名が替わる（書式などの鍵が外れる）:\n{}", bad.join("\n"));
}

/// 窓に尋ねる（lists の形の設定）。写し終えるまで待つ
fn ask_lists(lot: &Lot, path: &str, q: &str, lists: &RefCell<Value>) -> Value {
    let ask = || Ok(json!({"source": "", "lists": lists.borrow().clone()}));
    wait(|| lot.handle_with("GET", path, q, &ask).expect("窓が答える"))
}

/// 表を 1 つ持つ SQLite（表の名 t。候補に当たらない名でもよい）
fn one_table(p: &Path, t: &str) {
    let c = rusqlite::Connection::open(p).unwrap();
    c.execute_batch(&format!(
        "CREATE TABLE [{t}] ([ロット番号] TEXT, [作業日] TEXT); INSERT INTO [{t}] VALUES ('L1', '2026-12-01'), ('L2', '2026-12-02');"
    ))
    .unwrap();
}

/// 共有の置き場（マスタは空・この人は開発者）と設定（cfg に共有の置き場を足す）を作る → 設定のファイル
fn shared_setup(work: &Path, locals: &[&str], mut cfg: Value) -> PathBuf {
    let share = work.join("share");
    for d in [work.join("base"), share.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    for l in locals {
        std::fs::create_dir_all(work.join(l)).unwrap();
        std::fs::write(work.join(l).join("instance_id"), format!("inst-{l}")).unwrap();
    }
    cfg["master_share"] = json!({"dir": share});
    let path = work.join("config.json");
    std::fs::write(&path, cfg.to_string()).unwrap();
    let id = lotscope_core::bundle::login_id();
    let perm = json!({"schema": 1, "revision": 1, "rows": [{"id": 1, "ログインID": id, "PC名": "", "権限区分": "開発者", "マスタ編集": "編集可", "rev": 1}]});
    std::fs::write(share.join("access_permissions.json"), perm.to_string()).unwrap();
    let doc = json!({"schema": 1, "revision": 4, "rows": []}).to_string();
    for n in ["path_settings", "data_sources", "work_log_files", "equipment_master", "equipment_groups", "shift_patterns", "conversions"] {
        std::fs::write(share.join(format!("{n}.json")), &doc).unwrap();
    }
    path
}

/// PC（置き場 local・写しの置き場 cache）の窓
fn pc(work: &Path, local: &str, cache: &str) -> Lot {
    use lotscope_core::bundle::{Builder, Env};
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let lot = Lot::new(work.join(local).join(cache));
    let env = Env { base: work.join("base"), program, local: work.join(local), config: work.join("config.json"), now: None };
    lot.set_bundle(Builder::new(env));
    lot
}

fn down() -> Result<Value, String> {
    Err("中身が答えません".into())
}

/// 窓に尋ねる（本文つき）
fn call(lot: &Lot, m: &str, p: &str, q: &str, body: &[u8]) -> (u16, Value) {
    lot.handle_body_with(m, p, q, body, &down).expect("窓が答える")
}

/// 登録の表（lot_list.table。無い・空は ""）
fn registered(lot: &Lot) -> Value {
    let (_, v) = call(lot, "GET", "/api/settings", "", b"");
    let it = v["items"].as_array().unwrap().iter().find(|i| i["key"] == "lot_list.table").map(|i| i["value"].clone());
    json!(it.and_then(|x| x.as_str().map(str::to_string)).unwrap_or_default())
}

/// 品質の元を p にして保存する
fn put_source(lot: &Lot, p: &Path) {
    let (st, v) = call(lot, "PUT", "/api/settings/lot_list.source", "", json!({"value": p.display().to_string()}).to_string().as_bytes());
    assert_eq!(st, 200, "{v}");
}

#[test]
fn work_and_sources_keep_table() {
    let work = common::work("tablekeep2");
    let folder = work.join("実績");
    std::fs::create_dir_all(&folder).unwrap();
    // ④ 作業実績: SQLite の表が「作業実績」・設備の行の表は空 → Parquet（実績_X.parquet）に替えても「作業実績」
    let sq = folder.join("実績_X.sqlite3");
    one_table(&sq, "作業実績");
    let wl = |file: &str, pattern: &str| {
        json!({"hidden": [], "sources": [], "shifts": [], "work": {"folder": folder.display().to_string(), "pattern": pattern, "table": "",
            "refresh_seconds": 60, "stale_hours": 36, "page_size": 500, "canEditShifts": false,
            "rows": [{"キー": "k1", "設備名": "X", "ファイル名": file, "ファイルID": "", "表示": "有", "表": ""}]}})
    };
    let lists = RefCell::new(wl("実績_X.sqlite3", "実績_*.sqlite3"));
    let lot = Lot::new(work.join("cache"));
    let mut bad = vec![];
    let v = ask_lists(&lot, "/api/worklog", "equip=k1", &lists);
    assert_eq!(v["table"], "作業実績", "SQLite の形: 候補の「作業実績」: {v}");
    let pq = folder.join("実績_X.parquet");
    pq_write::sqlite_to_parquet(&sq, "作業実績", &pq, 1000).unwrap();
    std::fs::remove_file(&sq).unwrap();
    *lists.borrow_mut() = wl("実績_X.parquet", "実績_*.parquet");
    lot.invalidate();
    let v = ask_lists(&lot, "/api/worklog", "equip=k1", &lists);
    if v["table"] != "作業実績" || v["count"] != 2 {
        bad.push(format!("④ 作業実績を Parquet に替えた: 表 {} ・ {} 行", v["table"], v["count"]));
    }
    // ⑤ 追加のデータ元: SQLite（表「受入記録」。候補に当たらない）→ Parquet → また SQLite（別の名前）に戻す
    let m_sq = work.join("受入.sqlite3");
    one_table(&m_sq, "受入記録");
    let src = |place: &Path, table: &str| {
        json!({"hidden": [], "shifts": [], "work": {"rows": []}, "sources": [{"key": "m1", "kind": "file", "name": "受入", "api": "/api/src/m1",
            "place": place.display().to_string(), "table": table, "joins": [], "read": {}}]})
    };
    *lists.borrow_mut() = src(&m_sq, "");
    lot.invalidate();
    let v = ask_lists(&lot, "/api/src/m1", "", &lists);
    assert_eq!(v["table"], "受入記録", "{v}");
    let m_pq = work.join("受入データ.parquet");
    pq_write::sqlite_to_parquet(&m_sq, "受入記録", &m_pq, 1000).unwrap();
    *lists.borrow_mut() = src(&m_pq, "");
    lot.invalidate();
    let v = ask_lists(&lot, "/api/src/m1", "", &lists);
    if v["table"] != "受入記録" {
        bad.push(format!("⑤ 追加の元を Parquet に替えた: 表 {}", v["table"]));
    }
    // ⑥ Parquet → SQLite に戻す（表の名はファイルの中の名。前と同じ「受入記録」）
    let m_sq2 = work.join("受入_戻し.sqlite3");
    one_table(&m_sq2, "受入記録");
    *lists.borrow_mut() = src(&m_sq2, "");
    lot.invalidate();
    let v = ask_lists(&lot, "/api/src/m1", "", &lists);
    if v["table"] != "受入記録" {
        bad.push(format!("⑥ SQLite に戻した: 表 {}", v["table"]));
    }
    // ⑦ 既に初期化された人の救い方: 覚えの無い PC で Parquet を読むと幹の名（受入データ）。登録の表を「受入記録」にすると写し直して「受入記録」
    let other = Lot::new(work.join("cache_other"));
    *lists.borrow_mut() = src(&m_pq, "");
    let v = ask_lists(&other, "/api/src/m1", "", &lists);
    assert_eq!(v["table"], "受入データ", "覚えの無い PC・登録の表が空: 幹の名（今までどおり）: {v}");
    *lists.borrow_mut() = src(&m_pq, "受入記録");
    other.invalidate();
    let mut got = Value::Null;
    for _ in 0..100 {
        got = ask_lists(&other, "/api/src/m1", "", &lists);
        if got["table"] == "受入記録" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if got["table"] != "受入記録" {
        bad.push(format!("⑦ 登録の表を後から「受入記録」にした: 表 {}", got["table"]));
    }
    assert!(bad.is_empty(), "ファイルを替えると表の名が替わる（書式などの鍵が外れる）:\n{}", bad.join("\n"));
}

#[test]
fn other_table_keeps_its_name() {
    // ⑧ SQLite に表が 2 つあり、画面が既定でない表（控え）を見ていた。その表だけを Parquet に書き出して替える →
    //    前の写しで列の並びが同じ表（控え）の名で写す（既定の「品質情報」にしない）
    let work = common::work("tablekeep3");
    let sq = quality_sqlite(&work);
    let src = RefCell::new((sq.display().to_string(), String::new()));
    let lot = Lot::new(work.join("db_cache"));
    let q = "page=1&table=%E6%8E%A7%E3%81%88";
    assert_eq!(list(&lot, &src, q)["table"], "控え");
    let pq = work.join("控え.parquet");
    pq_write::sqlite_to_parquet(&sq, "控え", &pq, 1000).unwrap();
    std::fs::rename(&pq, work.join("メモ.parquet")).unwrap();
    *src.borrow_mut() = (work.join("メモ.parquet").display().to_string(), String::new());
    lot.invalidate();
    let v = list(&lot, &src, q);
    assert_eq!((v["table"].as_str(), v["count"].as_i64()), (Some("控え"), Some(1)), "⑧ 列の並びが同じ前の表の名で写す: {v}");
}

#[test]
fn work_file_renamed_and_reformed_keeps_the_key() {
    // ⑨ 作業実績の設備のファイルを、名前と形式を一緒に替えた（実績_CR1.sqlite3 → CR1.parquet）。「探す」がこの PC の写しと列の並びが
    //    同じことを確かめて同じ設備（同じキー）に結び直す → キーで覚えた書式（wl:<キー>:…）・ダッシュボードのパネルの設備が外れない。表の名も「作業実績」のまま
    let work = common::work("tablekeep4");
    let folder = work.join("実績");
    std::fs::create_dir_all(&folder).unwrap();
    let sq = folder.join("実績_CR1.sqlite3");
    one_table(&sq, "作業実績");
    shared_setup(&work, &["local"], json!({"work_log": {"folder": folder, "pattern": "*"}}));
    let lot = pc(&work, "local", "db_cache");
    let ask = |m: &str, p: &str, q: &str| call(&lot, m, p, q, b"");
    let (st, v) = ask("POST", "/api/masters/worklog/scan", "");
    assert_eq!(st, 200, "{v}");
    let key = v["items"][0]["key"].as_str().unwrap().to_string();
    let q = format!("equip={key}");
    let read = |lot: &Lot| wait(|| call(lot, "GET", "/api/worklog", &q, b""));
    assert_eq!(read(&lot)["table"], "作業実績");
    pq_write::sqlite_to_parquet(&sq, "作業実績", &folder.join("CR1.parquet"), 1000).unwrap();
    std::fs::remove_file(&sq).unwrap();
    let (st, v) = ask("POST", "/api/masters/worklog/scan", "");
    let items = v["items"].as_array().unwrap();
    assert_eq!(
        (st, items.len(), items[0]["key"].as_str(), items[0]["file"].as_str(), v["result"]["reformed"].as_array().map(Vec::len)),
        (200, 1, Some(key.as_str()), Some("CR1.parquet"), Some(1)),
        "⑨ 名前と形式を一緒に替えても同じキーの設備に結ぶ: {v}"
    );
    assert_eq!(items[0]["table"], "作業実績", "⑭ 「探す」の答えの行にも表がある（同じ書き込みで置く）: {v}");
    let v = read(&lot);
    assert_eq!((v["table"].as_str(), v["count"].as_i64()), (Some("作業実績"), Some(2)), "⑨ 結び直した後も表は「作業実績」: {v}");
    // ⑫ 結び直した設備の表が空なら、前に読んでいた表の名を登録に置く → 前のファイルを読んだことの無い PC も「作業実績」で読む（置かなければ既定の「実績」）
    let (_, v) = ask("GET", "/api/masters/worklog", "");
    assert_eq!(v["items"][0]["table"], "作業実績", "⑫ 結び直した設備の表: {v}");
    assert_eq!(read(&pc(&work, "local", "db_cache_other"))["table"], "作業実績", "⑫ 前のファイルを読んだことの無い PC");
    // ⑯ 「結ぶファイル」で選び直した（PUT のファイル名）: 表が空なら前のファイルで読んでいた表の名を同じ書き込みで置く
    let put = |id: &Value, body: Value| {
        let (st, v) = call(&lot, "PUT", &format!("/api/masters/worklog/{id}"), "", body.to_string().as_bytes());
        assert_eq!(st, 200, "{v}");
        v
    };
    let (_, v) = ask("GET", "/api/masters/worklog", "");
    let it = v["items"][0].clone();
    let v = put(&it["id"], json!({"表": "", "base_rev": it["rev"]}));
    std::fs::copy(folder.join("CR1.parquet"), folder.join("CR1_new.parquet")).unwrap();
    let v = put(&it["id"], json!({"ファイル名": "CR1_new.parquet", "base_rev": v["rev"]}));
    assert_eq!(v["表"], "作業実績", "⑯ 結ぶファイルを選び直したとき、表が空なら前に読んでいた表の名を置く: {v}");
}

#[test]
fn quality_source_change_records_the_table_for_other_pcs() {
    // ⑩ 品質データの元を SQLite（表「品質情報」）から Parquet に替えて保存すると、登録の表が空なら「品質情報」を置く（版 3.173.0。採点の指摘 ⑤）。
    //    前の元を読んだことの無い PC（写しの置き場が空）も「品質情報」で読む＝共有の書式・見え方・カードの形の鍵が外れない
    let work = common::work("tablekeep5");
    let share = work.join("share");
    shared_setup(&work, &["local", "local2"], json!({}));
    let sq = quality_sqlite(&work);
    let pq = work.join("品質データ.parquet");
    pq_write::sqlite_to_parquet(&sq, "品質情報", &pq, 1000).unwrap();
    let read = |lot: &Lot| wait(|| call(lot, "GET", "/api/lotlist", "page=1", b""));
    let a = pc(&work, "local", "db_cache");
    put_source(&a, &sq);
    assert_eq!(read(&a)["table"], "品質情報");
    assert_eq!(registered(&a), json!(""), "SQLite を選んだだけでは表を置かない");
    put_source(&a, &sq); // 同じ場所のまま保存し直す（読んだ後）: 場所は替わっていないので置かない（「自動」のまま）
    assert_eq!(registered(&a), json!(""), "同じ場所の保存し直しでは表を置かない");
    put_source(&a, &pq);
    assert_eq!(registered(&a), json!("品質情報"), "⑩ 元を替えたとき、前に読んでいた表の名を登録に置く");
    assert_eq!(read(&a)["table"], "品質情報");
    let b = pc(&work, "local2", "db_cache");
    assert_eq!(read(&b)["table"], "品質情報", "⑩ 前の元を読んだことの無い PC も登録の表で読む");
    // ⑮ 画面の「データ元」は場所 → 表の順に 1 つずつ置く（表は開いたときの版 0 で）。窓が置いた表の行は版 0 なので、続く表の保存が版の食い違い（409）にならない
    let (st, v) = call(&a, "PUT", "/api/settings/lot_list.table", "", json!({"value": "品質情報", "base_rev": 0}).to_string().as_bytes());
    assert_eq!(st, 200, "⑮ 場所に続けて表を保存する（開いたときの版 0）: {v}");
    // ⑪ 足したデータ元（場所を「データ元」で直す）: SQLite（表「受入記録」）→ Parquet（受入データ.parquet）に替えて保存すると、表が空なら「受入記録」を置く
    let m_sq = work.join("受入.sqlite3");
    one_table(&m_sq, "受入記録");
    let m_pq = work.join("受入データ.parquet");
    pq_write::sqlite_to_parquet(&m_sq, "受入記録", &m_pq, 1000).unwrap();
    let body = json!({"表示名": "受入", "場所": m_sq.display().to_string()}).to_string();
    let (st, v) = call(&a, "POST", "/api/sources", "", body.as_bytes());
    assert_eq!(st, 201, "{v}");
    // 共有のデータ元のマスタの行（キー・表・版）
    let src_row = || {
        let doc: Value = serde_json::from_slice(&std::fs::read(share.join("data_sources.json")).unwrap()).unwrap();
        doc["rows"].as_array().unwrap().iter().find(|x| x["表示名"] == "受入").cloned().expect("足した元")
    };
    let key = src_row()["キー"].as_str().unwrap().to_string();
    let path = format!("/api/sources/{key}");
    let read_src = |lot: &Lot| wait(|| call(lot, "GET", &format!("/api/src/{key}"), "", b""));
    assert_eq!(read_src(&a)["table"], "受入記録");
    let (st, _) = call(&a, "PUT", &path, "", json!({"備考": "場所は同じ"}).to_string().as_bytes());
    assert_eq!((st, &src_row()["表"]), (200, &json!("")), "場所を替えない保存では表を置かない");
    let (st, v) = call(&a, "PUT", &path, "", json!({"場所": m_pq.display().to_string()}).to_string().as_bytes());
    assert_eq!(st, 200, "{v}");
    let row = src_row();
    assert_eq!(row["表"], json!("受入記録"), "⑪ データ元の場所を替えたとき、前に読んでいた表の名を置く");
    // ⑭ 表は場所と同じ書き込みで置く: 答えの行に表があり、版は共有の行と同じ（別に書くと版が 2 つ上がり、答えの行が古くなる。作った後の採点の割れ 4）
    assert_eq!((&v["row"]["表"], &v["row"]["rev"]), (&json!("受入記録"), &row["rev"]), "⑭ 答えの行が共有の行と同じ: {v}");
    b.invalidate(); // ほかの PC は設定を 10 秒覚える（SETTINGS_TTL）。その後の形
    assert_eq!(read_src(&b)["table"], "受入記録", "⑪ 前の元を読んだことの無い PC も登録の表で読む");
}

#[test]
fn other_table_survives_the_save_path() {
    // ⑬ ⑧ を「保存」の道で: 既定でない表（控え）を見ていて、元をその表だけの Parquet に替えて保存する → 登録に置くのは列の並びが同じ前の表（控え）。
    //    既定の表（品質情報）を置くと、ほかの PC も含めて控えの中身を「品質情報」の名で読み、品質情報の書式が当たる（作った後の採点の割れ 1）。
    //    列の並びが前のどの表とも違い、前の写しに表が 2 つ以上あるときは、どれか分からないので置かない
    let work = common::work("tablekeep6");
    shared_setup(&work, &["local"], json!({}));
    let sq = quality_sqlite(&work);
    let pq = work.join("メモ.parquet");
    pq_write::sqlite_to_parquet(&sq, "控え", &pq, 1000).unwrap();
    let other = work.join("別物.sqlite3");
    one_table(&other, "別物");
    let other_pq = work.join("別物.parquet");
    pq_write::sqlite_to_parquet(&other, "別物", &other_pq, 1000).unwrap();
    let lot = pc(&work, "local", "db_cache");
    let read = |q: &str| wait(|| call(&lot, "GET", "/api/lotlist", q, b""));
    let q = "page=1&table=%E6%8E%A7%E3%81%88";
    put_source(&lot, &sq);
    assert_eq!(read(q)["table"], "控え");
    put_source(&lot, &other_pq);
    assert_eq!(registered(&lot), json!(""), "⑬ 列の並びが前のどの表とも違い、前の表が 2 つ: 置かない");
    put_source(&lot, &sq);
    read(q);
    put_source(&lot, &pq);
    assert_eq!(registered(&lot), json!("控え"), "⑬ 列の並びが同じ前の表（控え）を置く（既定の「品質情報」にしない）");
    let v = read("page=1");
    assert_eq!((v["table"].as_str(), v["count"].as_i64()), (Some("控え"), Some(1)), "⑬ 控えの中身を控えの名で読む: {v}");
}
