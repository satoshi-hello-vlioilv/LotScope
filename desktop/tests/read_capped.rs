//! 当たる行を読む共通の部品（src/pivot.rs の read_rows_capped。集計の open_part と稼働の operation.rs が使う。版 3.151.1）が、
//! 前の形（WHERE 付きの COUNT(*) で数えてから、同じ WHERE で SELECT）と、答えも誤りの文も同じか。
//! 表の大きさ・上限・条件・列の並びを総当たりで比べる: 上限ちょうど・上限の 1 つ上・条件で上限以下に落ちる表・条件が何にも当たらない表・
//! 列を読まない（行数だけの）問い・SQL の誤り（無い関数・無い列）。上限を超えたときの文に、当たる行の数が入ることも見る。

use lotscope_core::pivot::{read_rows_capped, Fail, Select};
use lotscope_core::worksum::Own;
use rusqlite::types::Value as SqlValue;
use rusqlite::Connection;

type Rows = Vec<Vec<Own>>;

/// 前の形（集計の open_part が持っていた流れ。COUNT → 上限 → 列が無ければ行数だけ → SELECT）
fn legacy(c: &Connection, sel: &str, wh: &str, params: &[SqlValue], cap: i64) -> Result<Rows, Fail> {
    let down = |e: rusqlite::Error| match e {
        rusqlite::Error::SqliteFailure(_, Some(m)) => Fail::Down(m),
        e => Fail::Down(e.to_string()),
    };
    let total: i64 =
        c.query_row(&format!("SELECT COUNT(*) FROM \"t\"{wh}"), rusqlite::params_from_iter(params.iter()), |r| r.get(0)).map_err(down)?;
    if total > cap {
        return Err(Fail::Invalid(format!("多すぎます（{total} 行。{cap} 行まで）")));
    }
    if sel.is_empty() {
        return Ok(vec![vec![]; total as usize]);
    }
    let mut st = c.prepare(&format!("SELECT {sel} FROM \"t\"{wh}")).map_err(down)?;
    let n = st.column_count();
    let mut rows = st.query(rusqlite::params_from_iter(params.iter())).map_err(down)?;
    let mut out = vec![];
    while let Some(r) = rows.next().map_err(down)? {
        out.push((0..n).map(|i| r.get_ref(i).map(Own::of_ref).unwrap_or(Own::None)).collect());
    }
    Ok(out)
}

fn shared(c: &Connection, sel: &str, wh: &str, params: &[SqlValue], cap: i64) -> Result<Rows, Fail> {
    read_rows_capped(c, &Select { table: "t", sel, wh, params }, cap, |total| format!("多すぎます（{total} 行。{cap} 行まで）"), None)
}

fn table(n: i64) -> Connection {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch("CREATE TABLE t (a INTEGER, b TEXT, c REAL);").unwrap();
    for i in 0..n {
        c.execute("INSERT INTO t VALUES (?1, ?2, ?3)", rusqlite::params![i, format!("行{i}"), i as f64 / 4.0]).unwrap();
    }
    c
}

#[test]
fn same_answer_as_count_then_select() {
    let wheres: Vec<(&str, Vec<SqlValue>)> = vec![
        ("", vec![]),
        (" WHERE a < ?", vec![SqlValue::Integer(10)]),
        (" WHERE a >= ? AND a < ?", vec![SqlValue::Integer(40), SqlValue::Integer(60)]),
        (" WHERE a < 0", vec![]),
        (" WHERE b LIKE ?", vec![SqlValue::Text("%7%".into())]),
    ];
    let sels = ["a", "a, b", "b, c, a + 1", "\"a\", NULL, 'x'", ""];
    let mut compared = 0;
    for n in [0, 1, 49, 50, 51, 200] {
        let c = table(n);
        for cap in [0, 1, 10, 49, 50, 51, 199, 200, 1000] {
            for (wh, params) in &wheres {
                for sel in sels {
                    let (a, b) = (legacy(&c, sel, wh, params, cap), shared(&c, sel, wh, params, cap));
                    assert_eq!(a, b, "表 {n} 行・上限 {cap}・条件「{wh}」・列「{sel}」");
                    compared += 1;
                }
            }
        }
    }
    assert_eq!(compared, 6 * 9 * 5 * 5);
}

/// 上限を超えたときは、当たる行の数（条件のあとの数）が文に入り、誤りの種別は Invalid（組み方の誤り＝400）
#[test]
fn over_cap_reports_matching_rows() {
    let c = table(200);
    let e = shared(&c, "a", " WHERE a < ?", &[SqlValue::Integer(120)], 100).unwrap_err();
    assert_eq!(e, Fail::Invalid("多すぎます（120 行。100 行まで）".into()));
    // 表全体は上限を超えるが、条件で上限以下に落ちる表は読める
    assert_eq!(shared(&c, "a", " WHERE a < ?", &[SqlValue::Integer(100)], 100).unwrap().len(), 100);
    // ちょうど上限は読める・1 つ上は断る
    assert_eq!(shared(&c, "a", "", &[], 200).unwrap().len(), 200);
    assert!(matches!(shared(&c, "a", "", &[], 199), Err(Fail::Invalid(_))));
}

/// SQL の誤り（無い関数・無い列）は、前の形と同じ文の Down（読めない＝503）
#[test]
fn sql_errors_are_the_same() {
    // 上限以下の表（先に表全体の数で読みに行く道）と、上限を超える表（先に条件つきの数えを引く道）の両方
    for (n, cap) in [(3, 1000), (200, 100)] {
        let c = table(n);
        for (sel, wh) in [("a", " WHERE no_such_fn(a) > 0"), ("no_such_col", ""), ("a", " WHERE no_such_col = 1")] {
            let (a, b) = (legacy(&c, sel, wh, &[], cap), shared(&c, sel, wh, &[], cap));
            // 条件も無く表が上限を超える組（200 行・上限 100）は、前の形も列の誤りに届く前に「多すぎます」で断る（Invalid）。どちらの形でも同じになることを見る
            if !(cap == 100 && wh.is_empty()) {
                assert!(matches!(a, Err(Fail::Down(_))), "前の形は Down のはず: {a:?}");
            }
            assert_eq!(a, b, "表 {n} 行・条件「{wh}」・列「{sel}」");
        }
    }
}

/// 小さい表（上限以下）では、WHERE 付きの走査が 1 回に減る（答えが同じだけでなく、条件の式が行ごとに呼ばれる回数で見る）
#[test]
fn small_table_scans_once() {
    use rusqlite::functions::FunctionFlags;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    let c = table(100);
    let calls = Arc::new(AtomicUsize::new(0));
    let k = calls.clone();
    c.create_scalar_function("probe", 1, FunctionFlags::SQLITE_UTF8, move |ctx| {
        k.fetch_add(1, Ordering::SeqCst);
        ctx.get::<i64>(0)
    })
    .unwrap();
    let wh = " WHERE probe(a) < 10";
    legacy(&c, "a, b", wh, &[], 1000).unwrap();
    let before = calls.swap(0, Ordering::SeqCst);
    let got = shared(&c, "a, b", wh, &[], 1000).unwrap();
    let after = calls.swap(0, Ordering::SeqCst);
    assert_eq!((got.len(), before, after), (10, 200, 100), "前の形は 2 回走査（200 回）・今は 1 回（100 回）");
    // 表全体が上限を超えるときは、前と同じく条件つきの数えを先に引く（メモリを使う前に断る）
    shared(&c, "a, b", wh, &[], 50).unwrap();
    assert_eq!(calls.swap(0, Ordering::SeqCst), 200);
}

/// 本物の上限の文（集計 100 万行・稼働 40 万行）を固定する。上限の数や言い回しを直すと、画面に出る文が変わるので、ここで気づく
#[test]
fn real_messages_are_pinned() {
    assert_eq!(
        lotscope_core::pivot::too_many_text(1_000_001),
        "当たる行が多すぎます（1,000,001 行。1,000,000 行まで）。条件で絞ってから集計してください。"
    );
    assert_eq!(
        lotscope_core::operation::too_many_text(400_001),
        "当たる行が多すぎます（400,001 行。400,000 行まで）。期間・条件で絞ってください。"
    );
}
