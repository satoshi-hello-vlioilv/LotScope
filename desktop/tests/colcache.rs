//! 列の写し（版 3.152.0。src/colcache.rs）の評価関数。ダッシュボードのパネルが同じ設備ファイルを別々に読み直さず、窓のメモリの写しを使っても、
//! 答えが SQL の道と同じ・古い答えを返さない・メモリが上限と手放しを守る、を見る。
//!
//! 1. 期間の先絞りの Rust の絞り（Col::keep）が、SQLite の述語（pivot.rs の period_prefilter）と同じ行の集合になる（値ごとに突き合わせ。変異つき: 範囲の端・区切り・字の型を
//!    1 つ崩すと落ちる）
//! 2. 写しを使う道（read_rows_capped の mem）が、今の SQL の道と同じ行・同じ順を返す（索引つきの表・空・整数・小数・塊・全角数字・重複する列・NULL の置き場）
//! 3. 古さ: 書き換えると次の問いは新しい中身（署名が変わる）。ファイルが消えた旧世代の入れ物は捨てる
//! 4. 同時に来た問いは 1 回だけ読む（単一飛行）
//! 5. 上限（MB）を超えたら古い列から捨てる・使われなくなれば全部手放す
//! 6. 使えない問い（rowid の無い表・ビュー・小さい表）は今の道へ戻る（None）
//! 7. 作った後の採点（版 3.152.0）で見つかった穴: 行の数が変わらない書き換え・-wal だけの変化・読んでいる最中の書き換え・同じファイルの 2 表・
//!    ファイルの消えた入れ物の片付け（sweep に頼らない）・表の大きさの上限（セルの見積もりと字の置き場）・列の名の大文字小文字・上限を超える行の誤りの文・
//!    使える問いの条件（usable）

use lotscope_core::colcache::{self, Ask, Col};
use lotscope_core::pivot::{read_rows_capped, Select};
use lotscope_core::worksum::Own;
use rusqlite::types::Value as V;
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

/// 設定（環境変数）と、窓の全体で 1 つの写しの置き場を使うので、試験は 1 本ずつ順に流す
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner())
}

static N: AtomicUsize = AtomicUsize::new(0);

fn temp_db(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("tpa-colcache-{tag}-{}-{}.sqlite3", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let _ = std::fs::remove_file(&p);
    p
}

// ---------------------------------------------------------------- 1. 先絞りの突き合わせ

/// SQLite の述語（pivot.rs の period_prefilter と同じ字）
const SQL_PRE: &str = "(q IS NULL OR NOT (CAST(q AS TEXT) GLOB '[0-9][0-9][0-9][0-9][-/.][0-9][0-9][-/.][0-9][0-9]*') \
                       OR (substr(CAST(q AS TEXT), 1, 4) || '-' || substr(CAST(q AS TEXT), 6, 2) || '-' || substr(CAST(q AS TEXT), 9, 2)) BETWEEN ?1 AND ?2)";

fn values() -> Vec<V> {
    let mut v: Vec<V> =
        vec![V::Null, V::Integer(0), V::Integer(20260604), V::Integer(-5), V::Real(2026.06), V::Real(1.5e20), V::Real(-0.0)];
    let texts = [
        "",
        "x",
        "2026",
        "2026-06",
        "2026-06-0",
        "2026-06-04",
        "2026/06/04 8:15:00",
        "2026.06.04",
        "2026-06-04 junk",
        "2026-6-04",
        "2026-06-4",
        "２０２６-06-04",
        "2026-06-０４",
        "2026_06_04",
        "2026 06 04",
        "20260604",
        "abcd-06-04",
        "2026-06-04\0tail",
        " 2026-06-04",
        "2026-13-40",
        "2026-00-00",
        "0000-00-00",
        "9999-99-99",
        "2026-06-03",
        "2026-06-02",
        "2026-06-01",
        "2026-06-05",
        "2026-06-06",
        "2026-06-07",
        "2026-06-08",
        "2026-05-31",
        "2026-06-30",
        "2026-07-01",
        "2026-06-04T08:15",
        "2026–06–04",
        "2026-06-04　",
        "２０２６/０６/０４",
        "2026/06-04",
        "2026.06/04",
        "日本語の字",
        "2026-06-04日",
        "2026-06-0４",
        "2026-06-04\n",
        "\n2026-06-04",
    ];
    v.extend(texts.iter().map(|t| V::Text(t.to_string())));
    v.push(V::Blob(b"2026-06-04".to_vec()));
    v.push(V::Blob(b"2026-06-09 x".to_vec()));
    v.push(V::Blob(vec![0xff, 0xfe, b'2', b'0', b'2', b'6']));
    v.push(V::Blob(vec![]));
    // 日付の組を総当たり（区切り 3×3・月 00〜13・日 00〜32）
    for sep1 in ['-', '/', '.'] {
        for sep2 in ['-', '/', '.'] {
            for m in [0, 1, 6, 12, 13] {
                for d in [0, 1, 4, 9, 31, 32] {
                    v.push(V::Text(format!("2026{sep1}{m:02}{sep2}{d:02}")));
                    v.push(V::Text(format!("2026{sep1}{m:02}{sep2}{d:02} 8:15:00")));
                }
            }
        }
    }
    v
}

#[test]
fn prefilter_in_rust_equals_the_sql_predicate() {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch("CREATE TABLE t (q);").unwrap();
    let vals = values();
    for v in &vals {
        c.execute("INSERT INTO t VALUES (?1)", [v]).unwrap();
    }
    let col = Col::from_values(&vals);
    let ranges = [
        ("2026-06-02", "2026-06-06"),
        ("2026-06-04", "2026-06-04"),
        ("2026-05-31", "2026-07-01"),
        ("", ""),
        ("2026-06-05", "2026-06-02"),
        ("0000-00-00", "9999-99-99"),
    ];
    let mut compared = 0;
    for (lo, hi) in ranges {
        let sql = format!("SELECT rowid - 1 FROM t WHERE {} ORDER BY rowid", SQL_PRE);
        let sql_kept: Vec<usize> =
            c.prepare(&sql).unwrap().query_map([lo, hi], |r| r.get::<_, i64>(0)).unwrap().map(|x| x.unwrap() as usize).collect();
        let rust_kept: Vec<usize> = (0..vals.len()).filter(|&i| col.keep(i, lo, hi)).collect();
        for (i, v) in vals.iter().enumerate() {
            assert_eq!(sql_kept.contains(&i), rust_kept.contains(&i), "値 {v:?}・範囲 {lo}〜{hi}");
            compared += 1;
        }
    }
    assert!(compared > 600, "{compared}");
}

// ---------------------------------------------------------------- 2. 写しの道と SQL の道

fn make_work(path: &PathBuf, n: usize) {
    make_work_with(path, n, false);
}

/// with_index: 列を覆う索引つき（SQL の道は、索引だけを走査して、rowid と違う順に読むことがある）
fn make_work_with(path: &PathBuf, n: usize, with_index: bool) {
    let c = Connection::open(path).unwrap();
    c.execute_batch("CREATE TABLE 実績 (ロット, 開始, 作業日, 重量, 備考, 塊);").unwrap();
    if with_index {
        c.execute_batch("CREATE INDEX i_cover ON 実績(開始, ロット);").unwrap();
    }
    let mut st = c.prepare("INSERT INTO 実績 VALUES (?1, ?2, ?3, ?4, ?5, ?6)").unwrap();
    for i in 0..n {
        let day = 1 + (i * 7 / n.max(1)) % 28;
        let start: V = match i % 11 {
            0 => V::Null,
            1 => V::Integer(20260604),
            2 => V::Text("不明".into()),
            3 => V::Text(format!("2026-06-{:02}", day)),
            _ => V::Text(format!("2026/06/{:02} {}:{:02}:00", day, i % 24, i % 60)),
        };
        let weight: V = if i % 13 == 0 {
            V::Null
        } else if i % 5 == 0 {
            V::Integer(i as i64)
        } else {
            V::Real(i as f64 / 3.0)
        };
        let blob: V = if i % 17 == 0 { V::Blob(vec![i as u8, 0, 255]) } else { V::Null };
        st.execute(rusqlite::params![
            format!("L{:05}", i % 997),
            start,
            format!("2026/06/{:02}", day),
            weight,
            if i % 7 == 0 { "" } else { "メモ" },
            blob
        ])
        .unwrap();
    }
}

fn ro(path: &PathBuf) -> Connection {
    Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
}

/// SQL の道（今の形）と写しの道の答えを比べる
fn both(path: &PathBuf, cols: &[Option<&str>], period: Option<(&str, &str, &str)>) -> (Vec<Vec<Own>>, Option<Vec<Vec<Own>>>) {
    let c = ro(path);
    let sel = cols.iter().map(|x| x.map(|x| format!("\"{x}\"")).unwrap_or_else(|| "NULL".into())).collect::<Vec<_>>().join(", ");
    let (wh, params): (String, Vec<V>) = match period {
        Some((pc, lo, hi)) => (
            format!(" WHERE {}", SQL_PRE.replace("q", &format!("\"{pc}\"")).replace("?1", "?").replace("?2", "?")),
            vec![V::Text(lo.into()), V::Text(hi.into())],
        ),
        None => (String::new(), vec![]),
    };
    let q = Select { table: "実績", sel: &sel, wh: &wh, params: &params };
    let plain = read_rows_capped(&c, &q, 1_000_000, |n| format!("多い {n}"), None).unwrap();
    let owned: Vec<Option<String>> = cols.iter().map(|x| x.map(String::from)).collect();
    let ask = Ask { path, table: "実績", cols: &owned, period };
    let mem = read_rows_capped(&c, &q, 1_000_000, |n| format!("多い {n}"), Some(&ask)).ok();
    (plain, mem)
}

#[test]
fn memory_path_gives_the_same_rows_as_the_sql_path() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    let p = temp_db("same");
    make_work(&p, 3000);
    let sets: Vec<Vec<Option<&str>>> = vec![
        vec![Some("開始")],
        vec![Some("開始"), Some("ロット"), Some("重量")],
        vec![Some("重量"), None, Some("備考"), Some("重量"), Some("塊")], // 重複する列・NULL の置き場・塊
        vec![Some("作業日"), Some("開始")],
    ];
    let periods = [
        None,
        Some(("開始", "2026-06-05", "2026-06-12")),
        Some(("開始", "2026-06-10", "2026-06-10")),
        Some(("作業日", "2026-06-01", "2026-06-30")),
    ];
    let before = colcache::loads();
    for cols in &sets {
        for period in periods {
            let (plain, mem) = both(&p, cols, period);
            assert_eq!(Some(plain), mem, "列 {cols:?}・期間 {period:?}");
        }
    }
    assert!(colcache::loads() > before, "写しの道を通っていない（読みの回数が増えていない）");
    let _ = std::fs::remove_file(&p);
}

/// 列を覆う索引のある表: SQL の道は索引の順に読むことがあり、写しの道は rowid の順（列どうしの行をそろえるため）。行の集まりは同じ（順だけが違いうる）
#[test]
fn indexed_table_gives_the_same_rows_in_rowid_order() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    let p = temp_db("index");
    make_work_with(&p, 3000, true);
    let key = |r: &Vec<Own>| format!("{r:?}");
    for (cols, period) in [
        (vec![Some("開始")], None),
        (vec![Some("開始"), Some("ロット")], Some(("開始", "2026-06-05", "2026-06-12"))),
        (vec![Some("重量"), Some("開始")], None),
    ] {
        let (mut plain, mem) = both(&p, &cols, period);
        let mut mem = mem.expect("写しの道");
        plain.sort_by_key(key);
        mem.sort_by_key(key);
        assert_eq!(plain, mem, "列 {cols:?}・期間 {period:?}");
    }
    // 写しの道の順は rowid の順（表を rowid の順に読んだ列と、列の組が変わっても行がずれない）
    let c = ro(&p);
    let all: Vec<(i64, String)> = c
        .prepare("SELECT rowid, ロット FROM 実績 ORDER BY rowid")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(|x| x.unwrap())
        .collect();
    let ask = Ask { path: &p, table: "実績", cols: &[Some("ロット".to_string()), Some("開始".to_string())], period: None };
    let rows = colcache::rows(&c, &ask, 3000).unwrap();
    for (i, (_, lot)) in all.iter().enumerate() {
        assert_eq!(rows[i][0], Own::Text(lot.clone()), "行 {i}");
    }
    let _ = std::fs::remove_file(&p);
}

#[test]
fn unusable_questions_go_back_to_the_sql_path() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    let p = temp_db("back");
    make_work(&p, 300);
    let c = ro(&p);
    // rowid の無い表・ビューには写しを使わない
    drop(c);
    let w = Connection::open(&p).unwrap();
    w.execute_batch("CREATE VIEW v AS SELECT * FROM 実績; CREATE TABLE norow (a INTEGER PRIMARY KEY, b) WITHOUT ROWID; INSERT INTO norow VALUES (1, 'x'), (2, 'y');").unwrap();
    drop(w);
    let c = ro(&p);
    for (table, col, whole) in [("v", "開始", 300), ("norow", "b", 2)] {
        let ask = Ask { path: &p, table, cols: &[Some(col.to_string())], period: None };
        assert!(colcache::rows(&c, &ask, whole).is_none(), "{table}");
    }
    // 小さい表（min_rows 未満）・使わない設定
    std::env::set_var("TPA_COLCACHE_MIN", "5000");
    let ask = Ask { path: &p, table: "実績", cols: &[Some("開始".to_string())], period: None };
    assert!(colcache::rows(&c, &ask, 300).is_none());
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    std::env::set_var("TPA_COLCACHE_OFF", "1");
    assert!(colcache::rows(&c, &ask, 300).is_none());
    std::env::remove_var("TPA_COLCACHE_OFF");
    assert!(colcache::rows(&c, &ask, 300).is_some());
    // 表の行の数と合わない（読み中に変わった）ときは入れない
    assert!(colcache::rows(&c, &ask, 299).is_none());
    let _ = std::fs::remove_file(&p);
}

// ---------------------------------------------------------------- 3. 古さ

#[test]
fn rewriting_the_file_gives_the_new_content() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    let p = temp_db("stale");
    make_work(&p, 500);
    let cols = [Some("ロット")];
    let (a, m) = both(&p, &cols, None);
    assert_eq!(Some(a.clone()), m);
    let w = Connection::open(&p).unwrap();
    w.execute("UPDATE 実績 SET ロット = 'NEW' WHERE rowid = 1", []).unwrap();
    w.execute("INSERT INTO 実績 (ロット) VALUES ('ADDED')", []).unwrap();
    drop(w);
    let (b, m) = both(&p, &cols, None);
    assert_eq!(b.len(), a.len() + 1);
    assert_eq!(b[0], vec![Own::Text("NEW".into())]);
    assert_eq!(Some(b), m, "書き換えたあとの写しの道は新しい中身");
    let _ = std::fs::remove_file(&p);
}

#[test]
fn entries_of_removed_files_are_forgotten() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    colcache::sweep(Duration::ZERO);
    let p = temp_db("gone");
    make_work(&p, 400);
    let _ = both(&p, &[Some("ロット")], None);
    assert!(colcache::resident_bytes() > 0);
    std::fs::remove_file(&p).unwrap(); // 写しの係が旧世代を片付けた形
    let q = temp_db("gone2");
    make_work(&q, 400);
    let _ = both(&q, &[Some("開始")], None); // 次の読みで、ファイルの無い入れ物を捨てる
    colcache::sweep(Duration::ZERO);
    assert_eq!(colcache::resident_bytes(), 0, "ファイルの無い入れ物と、使われなくなった入れ物は手放す");
    let _ = std::fs::remove_file(&q);
}

// ---------------------------------------------------------------- 4. 単一飛行

#[test]
fn concurrent_questions_read_each_column_once() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    colcache::sweep(Duration::ZERO);
    let p = temp_db("flight");
    make_work(&p, 4000);
    let before = colcache::loads();
    let handles: Vec<_> = (0..6)
        .map(|k| {
            let p = p.clone();
            std::thread::spawn(move || {
                let c = ro(&p);
                let ask =
                    Ask {
                        path: &p, table: "実績", cols: &[Some("開始".to_string())], period: Some(("開始", "2026-06-01", "2026-06-30"))
                    };
                let _ = k;
                colcache::rows(&c, &ask, 4000).map(|r| r.len())
            })
        })
        .collect();
    let lens: Vec<Option<usize>> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(lens.iter().all(|l| l.is_some() && *l == lens[0]), "{lens:?}");
    assert_eq!(colcache::loads() - before, 1, "同時に来た 6 本の問いが、同じ列を 1 回だけ読む");
    let _ = std::fs::remove_file(&p);
}

// ---------------------------------------------------------------- 5. 上限と手放し

#[test]
fn memory_is_capped_and_released() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    colcache::sweep(Duration::ZERO);
    let p = temp_db("cap");
    make_work(&p, 40_000);
    let c = ro(&p);
    // 1 MB の上限: 列を順に使うと、古い列から捨てて上限に収まる
    std::env::set_var("TPA_COLCACHE_MB", "2");
    for col in ["ロット", "開始", "作業日", "備考", "重量"] {
        let ask = Ask { path: &p, table: "実績", cols: &[Some(col.to_string())], period: None };
        let rows = colcache::rows(&c, &ask, 40_000).expect("上限があっても、いま頼まれた列は読める");
        assert_eq!(rows.len(), 40_000);
    }
    assert!(colcache::resident_bytes() <= 2 * 1024 * 1024, "上限 2 MB のとき、常駐は上限に収まる: {}", colcache::resident_bytes());
    std::env::remove_var("TPA_COLCACHE_MB");
    // 使われなくなったら全部手放す
    colcache::sweep(Duration::from_secs(3600));
    assert!(colcache::resident_bytes() > 0, "まだ使われなくなっていない");
    colcache::sweep(Duration::ZERO);
    assert_eq!(colcache::resident_bytes(), 0);
    let _ = std::fs::remove_file(&p);
}

// ---------------------------------------------------------------- 7. 作った後の採点で見つかった穴

fn lots(rows: &[Vec<Own>]) -> Vec<String> {
    rows.iter().map(|r| format!("{:?}", r[0])).collect()
}

#[test]
fn update_that_keeps_the_row_count_gives_the_new_content() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    colcache::sweep(Duration::ZERO);
    let p = temp_db("upd");
    make_work(&p, 500);
    let cols = [Some("ロット")];
    let (a, m) = both(&p, &cols, None);
    assert_eq!(Some(a.clone()), m);
    let w = Connection::open(&p).unwrap();
    // 行の数も列の長さも変えない（古い写しを「長さの違い」では見つけられない書き換え）
    w.execute("UPDATE 実績 SET ロット = 'SAME-COUNT' WHERE rowid IN (1, 2, 3)", []).unwrap();
    drop(w);
    let (b, m) = both(&p, &cols, None);
    assert_eq!(b.len(), a.len());
    assert_eq!(b[0], vec![Own::Text("SAME-COUNT".into())]);
    assert_eq!(Some(b), m, "行の数が同じ書き換えのあとも、写しの道は新しい中身（署名で捨てる）");
    let _ = std::fs::remove_file(&p);
}

#[test]
fn change_only_in_the_wal_is_seen() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    colcache::sweep(Duration::ZERO);
    let p = temp_db("wal");
    let w = Connection::open(&p).unwrap();
    w.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;").unwrap();
    w.execute_batch("CREATE TABLE 実績 (ロット, 開始, 作業日, 重量, 備考, 塊);").unwrap();
    {
        let tx = w.unchecked_transaction().unwrap();
        for i in 0..600 {
            tx.execute("INSERT INTO 実績 (ロット) VALUES (?1)", [format!("L{i}")]).unwrap();
        }
        tx.commit().unwrap();
    }
    w.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap(); // 本体に書き出す
    let cols = [Some("ロット")];
    let (a, m) = both(&p, &cols, None);
    assert_eq!(Some(a.clone()), m);
    // 以後の書き換えは -wal にだけ入る（本体の更新時刻・大きさは同じ）。読む側の接続は本体＋ -wal を見る
    w.execute("UPDATE 実績 SET ロット = 'IN-WAL' WHERE rowid = 5", []).unwrap();
    let wal = std::fs::metadata(format!("{}-wal", p.display())).map(|m| m.len()).unwrap_or(0);
    assert!(wal > 0, "書き換えが -wal に入っている");
    let (b, m) = both(&p, &cols, None);
    assert_eq!(b[4], vec![Own::Text("IN-WAL".into())], "SQL の道は -wal の中身も見る");
    assert_eq!(Some(b), m, "-wal だけが変わったときも、写しの道は新しい中身");
    drop(w);
    let _ = std::fs::remove_file(&p);
}

#[test]
fn rewrite_during_the_read_is_not_cached() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    colcache::sweep(Duration::ZERO);
    let p = temp_db("midread");
    make_work(&p, 800);
    let c = ro(&p);
    let cols = [Some("ロット".to_string())];
    let ask = Ask { path: &p, table: "実績", cols: &cols, period: None };
    let hook_path = p.clone();
    colcache::set_after_load_hook(Some(std::sync::Arc::new(move || {
        let w = Connection::open(&hook_path).unwrap();
        w.execute("UPDATE 実績 SET ロット = 'DURING' WHERE rowid = 1", []).unwrap();
    })));
    let first = colcache::rows(&c, &ask, 800);
    colcache::set_after_load_hook(None);
    assert!(first.is_none(), "読んでいる最中に署名が変わったら、写しは入れず今の道へ戻る");
    assert_eq!(colcache::resident_bytes(), 0, "入れていない");
    let c2 = ro(&p);
    let again = colcache::rows(&c2, &ask, 800).expect("次の問いは読み直して写す");
    assert_eq!(again[0], vec![Own::Text("DURING".into())]);
    let _ = std::fs::remove_file(&p);
}

#[test]
fn two_tables_in_one_file_keep_their_own_columns() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    colcache::sweep(Duration::ZERO);
    let p = temp_db("twotab");
    make_work(&p, 300);
    let w = Connection::open(&p).unwrap();
    w.execute_batch("CREATE TABLE 別表 (ロット, 開始);").unwrap();
    for i in 0..300 {
        w.execute("INSERT INTO 別表 VALUES (?1, ?2)", rusqlite::params![format!("B{i}"), "2026-06-01"]).unwrap();
    }
    drop(w);
    let c = ro(&p);
    let cols = [Some("ロット".to_string())];
    let a = colcache::rows(&c, &Ask { path: &p, table: "実績", cols: &cols, period: None }, 300).unwrap();
    let b = colcache::rows(&c, &Ask { path: &p, table: "別表", cols: &cols, period: None }, 300).unwrap();
    assert_eq!(a[0], vec![Own::Text("L00000".into())]);
    assert_eq!(b[0], vec![Own::Text("B0".into())]);
    let w = Connection::open(&p).unwrap();
    w.execute("UPDATE 別表 SET ロット = 'B-NEW' WHERE rowid = 1", []).unwrap();
    drop(w);
    let c = ro(&p);
    let a2 = colcache::rows(&c, &Ask { path: &p, table: "実績", cols: &cols, period: None }, 300).unwrap();
    let b2 = colcache::rows(&c, &Ask { path: &p, table: "別表", cols: &cols, period: None }, 300).unwrap();
    assert_eq!(lots(&a2), lots(&a), "同じファイルの別の表の書き換えのあとも、中身は正しい（ファイル単位の署名で読み直す）");
    assert_eq!(b2[0], vec![Own::Text("B-NEW".into())]);
    let _ = std::fs::remove_file(&p);
}

#[test]
fn a_miss_forgets_the_entries_of_removed_files_without_sweep() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    colcache::sweep(Duration::ZERO);
    let p = temp_db("fg1");
    let q = temp_db("fg2");
    make_work(&p, 3000);
    make_work(&q, 3000);
    let cols = [Some("開始".to_string())];
    let ask_q = Ask { path: &q, table: "実績", cols: &cols, period: None };
    let ask_p = Ask { path: &p, table: "実績", cols: &cols, period: None };
    colcache::rows(&ro(&q), &ask_q, 3000).unwrap();
    let only_q = colcache::resident_bytes();
    colcache::sweep(Duration::ZERO);
    colcache::rows(&ro(&p), &ask_p, 3000).unwrap();
    assert!(colcache::resident_bytes() > 0);
    std::fs::remove_file(&p).unwrap();
    colcache::rows(&ro(&q), &ask_q, 3000).unwrap(); // q の列は新しく読む（掃除のあと）→ 読みの前の掃除で p の入れ物が捨てられる
    assert_eq!(colcache::resident_bytes(), only_q, "ファイルの消えた p の入れ物は、次の読みの前に捨てられる（sweep を呼ばなくても）");
    colcache::sweep(Duration::ZERO);
    let _ = std::fs::remove_file(&q);
}

#[test]
fn a_table_over_the_budget_is_not_cached() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    colcache::sweep(Duration::ZERO);
    std::env::set_var("TPA_COLCACHE_MB", "1");
    // (a) セルだけで上限を超える見積もり: 70,000 行 × 1 列 × 16 バイト = 1.1 MB > 1 MB → 読まずに戻る
    let p = temp_db("over1");
    {
        let c = Connection::open(&p).unwrap();
        c.execute_batch("CREATE TABLE 実績 (ロット);").unwrap();
        let tx = c.unchecked_transaction().unwrap();
        for _ in 0..70_000 {
            tx.execute("INSERT INTO 実績 VALUES (1)", []).unwrap();
        }
        tx.commit().unwrap();
    }
    let loads = colcache::loads();
    let cols = [Some("ロット".to_string())];
    let ask = Ask { path: &p, table: "実績", cols: &cols, period: None };
    assert!(colcache::rows(&ro(&p), &ask, 70_000).is_none());
    assert_eq!(colcache::loads(), loads, "見積もりで断るので、読みもしない");
    // (b) セルは収まるが、字の置き場を足すと上限を超える: 5,000 行 × 1,000 字 = 5 MB
    let q = temp_db("over2");
    {
        let c = Connection::open(&q).unwrap();
        c.execute_batch("CREATE TABLE 実績 (備考);").unwrap();
        let tx = c.unchecked_transaction().unwrap();
        let big = "あ".repeat(400);
        for _ in 0..5_000 {
            tx.execute("INSERT INTO 実績 VALUES (?1)", [&big]).unwrap();
        }
        tx.commit().unwrap();
    }
    let cols = [Some("備考".to_string())];
    let ask = Ask { path: &q, table: "実績", cols: &cols, period: None };
    assert!(colcache::rows(&ro(&q), &ask, 5_000).is_none(), "読んだあとの実際の大きさが上限を超えれば、入れずに戻る");
    assert_eq!(colcache::resident_bytes(), 0);
    std::env::remove_var("TPA_COLCACHE_MB");
    let _ = std::fs::remove_file(&p);
    let _ = std::fs::remove_file(&q);
}

#[test]
fn column_names_are_matched_without_case() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    colcache::sweep(Duration::ZERO);
    let p = temp_db("case");
    {
        let c = Connection::open(&p).unwrap();
        c.execute_batch("CREATE TABLE T (Lot, Start);").unwrap();
        let tx = c.unchecked_transaction().unwrap();
        for i in 0..400 {
            tx.execute("INSERT INTO T VALUES (?1, '2026-06-01')", [i]).unwrap();
        }
        tx.commit().unwrap();
    }
    let c = ro(&p);
    let loads = colcache::loads();
    let a = colcache::rows(&c, &Ask { path: &p, table: "T", cols: &[Some("Lot".into())], period: None }, 400).unwrap();
    let resident = colcache::resident_bytes();
    let b = colcache::rows(&c, &Ask { path: &p, table: "T", cols: &[Some("LOT".into())], period: None }, 400).unwrap();
    assert_eq!(a, b);
    assert_eq!(colcache::loads() - loads, 1, "綴りの大文字・小文字が違っても同じ列（読みは 1 回）");
    assert_eq!(colcache::resident_bytes(), resident, "同じ列が 2 つの鍵で入って倍にならない");
    colcache::sweep(Duration::ZERO);
    let _ = std::fs::remove_file(&p);
}

#[test]
fn rows_over_the_cap_give_the_same_error_on_both_paths() {
    let _g = serial();
    std::env::set_var("TPA_COLCACHE_MIN", "0");
    colcache::sweep(Duration::ZERO);
    let p = temp_db("cap-err");
    make_work(&p, 400);
    let c = ro(&p);
    let cols = [Some("開始".to_string())];
    let q = Select { table: "実績", sel: "\"開始\"", wh: "", params: &[] };
    let ask = Ask { path: &p, table: "実績", cols: &cols, period: None };
    let too = |n: i64| format!("多すぎ {n}");
    let sql = read_rows_capped(&c, &q, 100, too, None).err().map(|e| format!("{e:?}"));
    let mem = read_rows_capped(&c, &q, 100, too, Some(&ask)).err().map(|e| format!("{e:?}"));
    assert!(sql.is_some(), "400 行は上限 100 を超える");
    assert_eq!(sql, mem, "写しの道も同じ誤り（同じ件数の文）");
    // 上限に収まる絞り込みなら、どちらも読める
    let ok_sql = read_rows_capped(&c, &q, 1000, too, None).unwrap();
    let ok_mem = read_rows_capped(&c, &q, 1000, too, Some(&ask)).unwrap();
    assert_eq!(ok_sql, ok_mem);
    colcache::sweep(Duration::ZERO);
    let _ = std::fs::remove_file(&p);
}

#[test]
fn usable_questions_share_one_condition() {
    let c = |x: &[Option<&str>]| x.iter().map(|y| y.map(String::from)).collect::<Vec<_>>();
    let none_special = |_: &str| false;
    assert!(colcache::usable(true, &c(&[Some("a"), None]), none_special), "元の列だけ（NULL の置き場はあってよい）");
    assert!(!colcache::usable(false, &c(&[Some("a")]), none_special), "検索・フィルタ・明細がある");
    assert!(!colcache::usable(true, &c(&[None]), none_special), "選ぶ列が無い");
    assert!(!colcache::usable(true, &c(&[Some("a"), Some("calc")]), |x| x == "calc"), "計算列を使う");
}
