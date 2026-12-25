//! Lot（窓が答える問い合わせの係。src/lot.rs）の試験（版 3.143.0 で lot.rs の中から移した。lot.rs の子のモジュールなので、
//! 中の持ち物〈gate・settings など〉も見られる）
use super::*;
use crate::test_work::TestWork;

/// 本文の門が断った答えか（版 3.104.0。前は窓が答えずに中身へ回した本文）
fn body_refused(r: Option<(u16, Value)>) -> bool {
    matches!(r, Some((400, ref v)) if v["kind"] == "body")
}
use std::cell::Cell;
use std::time::Duration;

fn fixture(dir: &std::path::Path) -> PathBuf {
    let p = dir.join("src.sqlite3");
    let c = rusqlite::Connection::open(&p).unwrap();
    c.execute_batch("CREATE TABLE [仕掛] ([ロット番号] TEXT, [重量] REAL); INSERT INTO [仕掛] VALUES ('L1', 1.5), ('L2', 2.0);").unwrap();
    p
}

#[test]
fn answers_with_the_mirror() {
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-{}", std::process::id())));
    let src = fixture(&dir);
    let lot = Lot::new(dir.join("cache"));
    let asked = Cell::new(0);
    let ask = || {
        asked.set(asked.get() + 1);
        Ok(json!({"source": src.display().to_string(), "refresh_seconds": 60, "stale_hours": 36, "table": "", "page_size": 500}))
    };
    let (st, v) = lot.handle_with("GET", "/api/lotlist", "page=1", &ask).expect("Rust が答える");
    assert_eq!((st, v["count"].as_i64(), v["source"]["mirrored"].as_bool()), (200, Some(2), Some(true)), "写してから引く: {v}");
    let (_, s) = lot.handle_with("GET", "/api/lotlist/source", "", &ask).unwrap();
    assert_eq!(s["mirrored"], true);
    assert_eq!(asked.get(), 1, "設定は覚えている間は1回だけ尋ねる");
    // 再読込は今すぐ確かめるだけ: 変わっていない元は写さず、変わった元は写す（SHARED_READ.md の R2）
    let (_, r) = lot.handle_with("POST", "/api/lotlist/refresh", "", &ask).unwrap();
    assert_eq!(
        (r["result"]["updated"].as_bool(), r["result"]["skipped"].as_bool()),
        (Some(false), Some(true)),
        "変わっていない元は写さない: {r}"
    );
    let mtime = std::fs::metadata(&src).unwrap().modified().unwrap() + std::time::Duration::from_secs(1);
    std::fs::File::options().write(true).open(&src).unwrap().set_modified(mtime).unwrap();
    let (_, r) = lot.handle_with("POST", "/api/lotlist/refresh", "", &ask).unwrap();
    assert_eq!(r["result"]["updated"], true, "変わった元は写す: {r}");
    // 前の版の比べる口（?engine=python）は版 3.132.0 で外した: 付いていても同じに答える
    let (_, py) = lot.handle_with("GET", "/api/lotlist", "page=1&engine=python", &ask).expect("engine=python でも窓が答える");
    assert_eq!(py["count"], v["count"]);
    assert!(lot.handle_with("GET", "/api/lotlist/settings", "", &ask).is_none(), "設定そのものは窓の道ではない");
    lot.invalidate();
    assert!(lot.handle_with("GET", "/api/lotlist", "", &ask).is_some());
    assert_eq!(asked.get(), 2, "保存のあとは尋ね直す");
}

/// 試験の片づけが写しの係を止める（版 3.134.0。目録 guards の mirror-stop）: 品質（lot_list）と作業実績の写しの係を起こした Lot の
/// 作業場所を remove_test_work で消し、wake() で次の周回を起こして、周回と同じ道（refresh）をこの糸で通す（眠って待たない）。
/// 止める印を見ない形（前の形）では、周回の終わりの <キー>.state.json の書き込み（write_json_atomic の create_dir_all）が
/// 消した db_cache を作り直して落ちる。直した形では作業場所は 0 のまま
#[test]
fn removing_the_test_work_stops_the_mirrors() {
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-stop-{}", std::process::id())));
    let src = fixture(&dir);
    let lot = Lot::new(dir.join("local").join("db_cache"));
    let ask = || Ok(json!({"source": src.display().to_string(), "refresh_seconds": 60, "stale_hours": 36, "table": "", "page_size": 500}));
    let (st, v) = lot.handle_with("GET", "/api/lotlist", "page=1", &ask).unwrap();
    assert_eq!((st, v["source"]["mirrored"].as_bool()), (200, Some(true)), "{v}");
    lot.notice(&json!({"id": 0, "event": "mirror", "prefix": "work_log", "key": "k1", "remote": src.display().to_string(), "interval": 60, "stale": 36}));
    let q = lot.mirror.lock().unwrap().clone().expect("品質の写しの係");
    let w = lot.lists.work.peek("k1").expect("作業実績の写しの係");
    w.wait_first(Duration::from_secs(30));
    let cache = dir.join("local").join("db_cache");
    assert!(cache.join("lot_list.state.json").exists() && cache.join("work_log").join("work_log_k1.state.json").exists());
    assert!(q.running() && w.running(), "背景の糸が動いている");
    lot.remove_test_work(&dir);
    let keeping = std::env::var("TPA_KEEP_WORK").is_ok_and(|v| v == "1");
    assert_eq!(dir.exists(), keeping, "片づけで消える（TPA_KEEP_WORK=1 なら残して場所を言う）");
    let _ = std::fs::remove_dir_all(&cache); // 残した回も、止めた係が置き場を書き直さないことを見る
    for m in [&q, &w] {
        m.wake();
        m.refresh();
    }
    let left: Vec<_> = walk(&cache);
    assert!(left.is_empty() && !cache.exists(), "止めた写しの係が、消した作業場所を作り直した: {left:?}");
    assert!(!q.running() && !w.running(), "止める印で背景の糸が抜ける");
}

/// dir の下のファイルの道（無ければ空。試験の落ちた理由に出す）
fn walk(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

#[test]
fn calc_sorts_with_the_conversion_tables_of_the_settings() {
    // 計算列で並べ替える一覧（版 3.59.0）: 式の conv は設定の答えの変換表を引く。版が同じ間は読み解いた表を使い回し、版が変われば読み直す
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot4-{}", std::process::id())));
    let src = fixture(&dir);
    let lot = Lot::new(dir.join("cache"));
    let table = |out_l1: &str| json!({"t": {"inputs": [{"name": "x", "type": "text"}], "rows": [{"when": {"x": [{"op": "eq", "v": ["L1"]}]}, "out": out_l1}], "other": "b"}});
    let conv = Mutex::new((json!(1), table("c")));
    let ask = || {
        let (rev, tables) = conv.lock().unwrap().clone();
        Ok(json!({"source": src.display().to_string(), "conversions": {"rev": rev, "tables": tables}}))
    };
    let enc = |t: &str| {
        t.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect::<String>()
    };
    let q =
        format!("calc={}&sorts={}", enc(r#"{"formulas": {"k": "conv('t', [ロット番号])"}}"#), enc(r#"[{"column": "k", "dir": "asc"}]"#));
    let order =
        |v: &Value| v["rows"].as_array().unwrap().iter().map(|r| r["ロット番号"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
    let (st, v) = lot.handle_with("GET", "/api/lotlist", &q, &ask).expect("計算列も Rust が答える");
    assert_eq!((st, order(&v)), (200, vec!["L2".to_string(), "L1".to_string()]), "L1→c・L2→b の順（b < c）: {v}");
    assert_eq!(v["sorts"][0]["column"], "k", "計算列で並べた");
    // 版が同じ間は、表が変わっていても読み直さない（設定を尋ね直しても同じ表）
    *conv.lock().unwrap() = (json!(1), table("a"));
    lot.invalidate();
    let (_, v) = lot.handle_with("GET", "/api/lotlist", &q, &ask).unwrap();
    assert_eq!(order(&v), ["L2", "L1"], "版が同じなら前に読み解いた表");
    *conv.lock().unwrap() = (json!(2), table("a"));
    lot.invalidate();
    let (_, v) = lot.handle_with("GET", "/api/lotlist", &q, &ask).unwrap();
    assert_eq!(order(&v), ["L1", "L2"], "版が変われば新しい表（L1→a < L2→b）");
}

#[test]
fn hidden_tabs_unknown_sources_and_window_copies() {
    // 版 3.60.0: 出さないタブは 403・知らない元は 404・スケジュールは束に段が無ければ理由つきの 503・前の版の中身（lists が無い）とは品質だけ
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot5-{}", std::process::id())));
    let src = fixture(&dir);
    let lot = Lot::new(dir.join("cache"));
    // 読めない表（無い表を引く view。集計の中で読めない＝503 と元の様子。前の版の集計のほかの例外と同じ）
    let empty = dir.join("broken.sqlite3");
    rusqlite::Connection::open(&empty)
        .unwrap()
        .execute_batch("CREATE TABLE t (a); INSERT INTO t VALUES (1); CREATE VIEW v AS SELECT * FROM missing;")
        .unwrap();
    let lists = json!({"hidden": ["lot", "wip"], "sources": [
        {"key": "lot", "kind": "file", "name": "品質", "api": "/api/lotlist", "joins": [], "read": {}},
        {"key": "wip", "kind": "file", "name": "仕掛", "api": "/api/src/wip", "place": src.display().to_string(), "joins": [], "read": {}},
        {"key": "m1", "kind": "file", "name": "マスタ", "api": "/api/src/m1", "place": src.display().to_string(), "joins": [], "read": {}},
        {"key": "e1", "kind": "file", "name": "空", "api": "/api/src/e1", "place": empty.display().to_string(), "joins": [], "read": {}},
        {"key": "sch", "kind": "cm3", "name": "スケジュール", "api": "/api/src/sch", "joins": [], "read": {}}],
        "work": {"rows": []}, "shifts": []});
    let ask = || Ok(json!({"source": src.display().to_string(), "lists": lists.clone()}));
    let (st, v) = lot.handle_with("GET", "/api/lotlist", "", &ask).unwrap();
    assert_eq!((st, v["kind"].as_str()), (403, Some("forbidden")), "{v}");
    assert!(v["error"].as_str().unwrap().starts_with("「品質」を見る権限がありません"));
    assert_eq!(lot.handle_with("GET", "/api/src/wip", "", &ask).unwrap().0, 403);
    let (st, v) = lot.handle_with("GET", "/api/src/m1", "", &ask).unwrap();
    assert_eq!((st, v["count"].as_i64(), v["table"].as_str()), (200, Some(2), Some("仕掛")), "{v}");
    assert_eq!(lot.handle_with("GET", "/api/src/%E7%84%A1", "", &ask).unwrap().0, 404, "知らない元");
    // 束にスケジュールの段が無い（版 3.118.0 の作った後の採点の割れ 5）: 理由つきの 503（前は None で中身へ回した）
    for p in ["/api/src/sch", "/api/src/sch/source"] {
        let (st, v) = lot.handle_with("GET", p, "", &ask).expect("段が無くても窓が答える");
        assert_eq!((st, v["kind"].as_str()), (503, Some("settings")), "{p}: {v}");
    }
    // 集計表（版 3.61.0 から窓が答える）: 行の無い組みは件数の総計だけ・出さないタブは 403・組み方の誤りは 400
    let (st, v) = lot.handle_with("GET", "/api/src/m1/pivot", "", &ask).expect("集計表も窓が答える");
    assert_eq!((st, v["cells"][0]["v"][0].as_i64(), v["count"].as_i64()), (200, Some(2), Some(2)), "{v}");
    assert_eq!(lot.handle_with("GET", "/api/src/wip/pivot", "", &ask).unwrap().0, 403);
    let (st, v) = lot.handle_with("GET", "/api/src/m1/pivot", "rows=%5B%7B%22column%22%3A%22%E7%84%A1%22%7D%5D", &ask).unwrap();
    assert_eq!((st, v["error"].as_str()), (400, Some("列「無」がありません。")));
    let (st, v) = lot.handle_with("GET", "/api/src/m1/pivot", "fields=1", &ask).unwrap();
    assert!(st == 200 && v["fields"].as_array().is_some_and(|f| !f.is_empty()), "{v}");
    // 計算列（版 3.121.0）: 画面が添えた式の列が札に並び（読めない式は理由つき）、行・値に使える（重量t＝重量/1000 の合計＝3.5/1000）
    let calc = r#"{"formulas":{"重量t":"[重量]/1000","区分":"if([重量]>=2, \"重\", \"軽\")","寸法":"[重量] & \"x\""}}"#;
    let enc = |t: &str| t.bytes().map(|b| format!("%{b:02X}")).collect::<String>();
    let (st, v) = lot.handle_with("GET", "/api/src/m1/pivot", &format!("fields=1&calc={}", enc(calc)), &ask).unwrap();
    let f = |c: &str| v["fields"].as_array().unwrap().iter().find(|x| x["column"] == c).cloned().unwrap_or(Value::Null);
    assert_eq!((st, f("重量t")["calc"].as_bool(), f("重量t")["numeric"].as_bool()), (200, Some(true), Some(true)), "{v}");
    assert_eq!((f("区分")["calc"].as_bool(), f("区分")["kinds"].as_i64()), (Some(true), Some(2)), "{v}");
    assert_eq!(f("寸法")["error"].as_str(), Some("式が読めません"), "{v}");
    let q = format!(
        "calc={}&rows={}&measures={}",
        enc(calc),
        enc(r#"[{"column":"区分","part":""}]"#),
        enc(r#"[{"agg":"sum","column":"重量t"}]"#)
    );
    let (st, v) = lot.handle_with("GET", "/api/src/m1/pivot", &q, &ask).unwrap();
    assert_eq!(st, 200, "{v}");
    let at = |k: &str| {
        v["cells"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["r"].as_array().is_some_and(|r| r.len() == 1 && r[0] == k))
            .map(|x| x["v"][0].as_f64().unwrap())
    };
    assert!((at("$重").unwrap() - 0.002).abs() < 1e-12 && (at("$軽").unwrap() - 0.0015).abs() < 1e-12, "区分ごとの重量t: {v}");
    // 式を添えなければ、計算列は札にも無く、使えば今までどおり 400
    let (st, v) = lot.handle_with("GET", "/api/src/m1/pivot", &q.replacen(&format!("calc={}&", enc(calc)), "", 1), &ask).unwrap();
    assert_eq!(st, 400, "{v}");
    // スケジュールの集計: 束にスケジュールの段が無い形は理由つきの 503（版 3.118.0 の作った後の採点の割れ 5）
    assert_eq!(lot.handle_with("GET", "/api/src/sch/pivot", "", &ask).map(|r| r.0), Some(503), "スケジュールの段が無い集計");
    let (st, v) = lot.handle_with("GET", "/api/src/e1/pivot", "table=v", &ask).unwrap();
    assert_eq!((st, v["error"].as_str()), (503, Some("no such table: main.missing")), "{v}");
    assert!(v["source"].is_object(), "読めないときは元の様子も返す: {v}");
    let (st, v) = lot.handle_with("GET", "/api/worklog", "equip=x", &ask).unwrap();
    assert_eq!((st, v["kind"].as_str()), (404, Some("unknown")));
    // 「写して」の知らせ（前の版の受け身の中身の形）: 窓が作業実績の写しを始める
    lot.notice(&json!({"id": 0, "event": "mirror", "prefix": "work_log", "key": "k1", "remote": src.display().to_string(), "interval": 60, "stale": 36}));
    let m = lot.lists.work.peek("k1").expect("知らせで写しの係ができる");
    assert!(m.read_path().is_some(), "最初の周回で写す");
    assert!(dir.join("cache").join("work_log").join("work_log_k1.state.json").exists(), "周回の様子を置く");
    // 前の版の中身（lists が無い）とは、品質だけを受け持つ
    let old = || Ok(json!({"source": src.display().to_string()}));
    let lot = Lot::new(dir.join("cache2"));
    assert_eq!(lot.handle_with("GET", "/api/lotlist", "", &old).unwrap().0, 200);
    assert!(lot.handle_with("GET", "/api/src/m1", "", &old).is_none() && lot.handle_with("GET", "/api/worklog", "equip=k", &old).is_none());
}

#[test]
fn work_logs_follow_renames_and_fall_back_to_the_last_copy() {
    // 作業実績の段取り（版 3.60.0）: 名前が変わったファイルは同じファイルID でたどる（renamed）・設備ごとの表・
    // フォルダに届かなくなっても前に写した物で見せる（fail-open）・写していない設備は届かない理由の 503
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot6-{}", std::process::id())));
    let folder = dir.join("実績");
    std::fs::create_dir_all(&folder).unwrap();
    let c = rusqlite::Connection::open(folder.join("実績_A.sqlite3")).unwrap();
    c.execute_batch("CREATE TABLE 実績 (ロット番号 TEXT); INSERT INTO 実績 VALUES ('L1'); CREATE TABLE 別表 (ロット番号 TEXT); INSERT INTO 別表 VALUES ('X1'), ('X2');").unwrap();
    drop(c);
    std::fs::copy(folder.join("実績_A.sqlite3"), folder.join("実績_B.sqlite3")).unwrap();
    std::fs::write(folder.join("実績_D.sqlite3"), "SQLite ではない中身").unwrap(); // 写しを作れない設備
    let fid = |n: &str| crate::lists::file_id(&folder.join(n));
    let lists = json!({"hidden": [], "sources": [], "shifts": [], "work": {"folder": folder.display().to_string(), "pattern": "実績_*.sqlite3",
        "table": "", "refresh_seconds": 60, "stale_hours": 36, "page_size": 500, "canEditShifts": false, "rows": [
        {"キー": "a", "設備名": "A", "ファイル名": "実績_OLD.sqlite3", "ファイルID": fid("実績_A.sqlite3"), "表示": "有", "表": ""},
        {"キー": "b", "設備名": "B", "ファイル名": "実績_b.SQLITE3", "ファイルID": "", "表示": "有", "表": "別表"},
        {"キー": "c", "設備名": "C", "ファイル名": "実績_C.sqlite3", "ファイルID": "", "表示": "有", "表": ""},
        {"キー": "d", "設備名": "D", "ファイル名": "実績_D.sqlite3", "ファイルID": "", "表示": "有", "表": ""}]}});
    let mut lot = Lot::new(dir.join("cache"));
    lot.lists.list_ttl = Duration::ZERO;
    let ask = || Ok(json!({"source": "", "lists": lists.clone()}));
    let (st, v) = lot.handle_with("GET", "/api/worklog", "equip=a", &ask).unwrap();
    assert_eq!((st, v["equip"]["renamed"].as_bool(), v["equip"]["file"].as_str()), (200, Some(true), Some("実績_A.sqlite3")), "{v}");
    let (st, v) = lot.handle_with("GET", "/api/worklog", "equip=b", &ask).unwrap();
    assert_eq!((st, v["table"].as_str(), v["count"].as_i64()), (200, Some("別表"), Some(2)), "大文字小文字の違う登録名・設備ごとの表: {v}");
    let (st, v) = lot.handle_with("GET", "/api/worklog", "equip=c", &ask).unwrap();
    assert_eq!((st, v["kind"].as_str()), (404, Some("missing")), "{v}");
    let (st, v) = lot.handle_with("GET", "/api/worklog", "equip=d", &ask).unwrap();
    assert_eq!((st, v["kind"].as_str()), (503, Some("copying")), "写しを作れない設備は写し待ち: {v}");
    std::fs::rename(&folder, dir.join("退避")).unwrap();
    let (st, v) = lot.handle_with("GET", "/api/worklog", "equip=a", &ask).unwrap();
    assert_eq!((st, v["count"].as_i64()), (200, Some(1)), "届かなくなっても前に写した物で見せる: {v}");
    let (st, v) = lot.handle_with("GET", "/api/worklog", "equip=c", &ask).unwrap();
    assert_eq!((st, v["kind"].as_str()), (503, Some("unreachable")), "写していない設備は届かない理由: {v}");
    assert!(v["error"].as_str().unwrap().starts_with("作業実績のフォルダに届きません（"));
    let (st, v) = lot.handle_with("GET", "/api/worklog", "equip=d", &ask).unwrap();
    assert_eq!((st, v["kind"].as_str()), (503, Some("unreachable")), "写し終えていない係では見せない（前の写しが無い）: {v}");
}

#[test]
fn the_window_answers_ui_defaults() {
    // 版 3.78.0: 一覧の表示の初期設定の 2 本は窓が受ける（本物の道: Lot::handle_body → ui_defaults_route）。範囲の名前は一覧の設定の答え
    // （uiProfileKeys）から。答えに無い（前の版の束）・判定の材料が無い・窓が読めない本文は 答えない（製品では 503）
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-uidef-{}", std::process::id())));
    let (share, local) = (dir.join("share"), dir.join("local"));
    for d in [&share, &local, &dir.join("data")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(local.join("instance_id"), "inst1").unwrap();
    let perm = json!([{"id": 1, "ログインID": "boss", "PC名": "", "権限区分": "開発者", "rev": 1},
                      {"id": 2, "ログインID": "u1", "PC名": "", "権限区分": "一般ユーザー", "rev": 1}]);
    std::fs::write(share.join("access_permissions.json"), json!({"schema": 1, "revision": 1, "rows": perm}).to_string()).unwrap();
    let conf = |login: &str| {
        json!({"who": {"login": login, "pc": "PC-1", "pcSource": "", "key": format!("PC-1@{login}")},
               "place": {"shareDir": share, "shared": ["access_permissions", "tab_access", "ui_defaults"], "data": dir.join("data"),
                         "defaults": dir.join("defaults"), "cache": local.join("master_cache"), "presence": "", "lockTtl": 20.0}})
    };
    let (boss, u1) = (conf("boss"), conf("u1"));
    let keys = json!(["tpa.lotlist.layout.v1", "tpa.lotlist.pageSize.v1"]);
    let ask_boss = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": boss.clone(), "uiProfileKeys": keys.clone()}));
    let ask_u1 = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": u1.clone(), "uiProfileKeys": keys.clone()}));
    let lot = Lot::new(dir.join("cache"));
    let (st, v) = lot.handle_body_with("GET", "/api/ui-defaults", "", b"", &ask_boss).expect("窓が受ける");
    assert_eq!((st, v["canPublish"].clone(), v["keys"].clone(), v["defaults"].clone()), (200, json!(true), keys.clone(), json!({})), "{v}");
    let body = serde_json::to_vec(&json!({"keys": {"tpa.lotlist.pageSize.v1": "50", "知らない": "x"}})).unwrap();
    let (st, v) = lot.handle_body_with("PUT", "/api/ui-defaults", "", &body, &ask_boss).unwrap();
    assert_eq!((st, v["count"].clone(), v["defaults"].clone()), (200, json!(1), json!({"tpa.lotlist.pageSize.v1": "50"})), "{v}");
    let d: Value = serde_json::from_slice(&std::fs::read(share.join("ui_defaults.json")).unwrap()).unwrap();
    assert_eq!(d["rows"][0]["名前"], json!("tpa.lotlist.pageSize.v1"), "共有に置く");
    assert_eq!(lot.handle_body_with("PUT", "/api/ui-defaults", "", b"[1]", &ask_boss).unwrap().0, 400, "表でない本文は 400");
    let lot_u1 = Lot::new(dir.join("cache-u1"));
    assert_eq!(lot_u1.handle_body_with("GET", "/api/ui-defaults", "", b"", &ask_u1).unwrap().1["canPublish"], json!(false));
    assert_eq!(lot_u1.handle_body_with("PUT", "/api/ui-defaults", "", &body, &ask_u1).unwrap().0, 403, "開発者でなければ置けない");
    // 答えない（製品では 503）: 範囲の名前が無い・判定の材料が無い・窓が読めない本文・ほかの方法
    let old = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": boss.clone()}));
    assert!(Lot::new(dir.join("c2")).handle_body_with("GET", "/api/ui-defaults", "", b"", &old).is_none(), "前の版の Python");
    let none = || Ok(json!({"source": "", "lists": {"hidden": []}, "uiProfileKeys": keys.clone()}));
    assert!(Lot::new(dir.join("c3")).handle_body_with("GET", "/api/ui-defaults", "", b"", &none).is_none());
    assert!(body_refused(lot.handle_body_with("PUT", "/api/ui-defaults", "", br#"{"keys": {}, "x": NaN}"#, &ask_boss)));
    assert!(lot.handle_body_with("POST", "/api/ui-defaults", "", b"{}", &ask_boss).is_none());
}

#[test]
fn the_window_answers_dashboard_sets() {
    // 版 3.79.0: ダッシュボードのセットの 4 本は窓が受ける（本物の道: Lot::handle_body → dash_sets_route）。判定の材料が無い・
    // 窓が前の版と同じに書けない本文（小数の名前・NaN）・置き場の行の形が違う・ASCII でない id の道は 答えない（製品では 503）
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-sets-{}", std::process::id())));
    let (share, local) = (dir.join("share"), dir.join("local"));
    for d in [&share, &local, &dir.join("data")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(local.join("instance_id"), "inst1").unwrap();
    let perm = json!([{"id": 1, "ログインID": "boss", "PC名": "", "権限区分": "開発者", "rev": 1}]);
    let doc = |rows: Value| json!({"schema": 1, "revision": 1, "rows": rows}).to_string();
    std::fs::write(share.join("access_permissions.json"), doc(perm)).unwrap();
    let dash = json!([{"id": 1, "名前": "標準", "元": "dash", "範囲": "共通デフォルト", "ログインID": "", "標準": "1", "中身": "{}", "備考": "", "rev": 1}]);
    std::fs::write(share.join("dashboards.json"), doc(dash)).unwrap();
    let conf = json!({"who": {"login": "boss", "pc": "PC-1", "pcSource": "", "key": "PC-1@boss"},
                      "place": {"shareDir": share, "shared": ["access_permissions", "tab_access", "dashboards"], "data": dir.join("data"),
                                "defaults": dir.join("defaults"), "cache": local.join("master_cache"), "presence": "", "lockTtl": 20.0}});
    let ask = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": conf.clone()}));
    let lot = Lot::new(dir.join("cache"));
    let (st, v) = lot.handle_body_with("GET", "/api/dashboard-sets", "", b"", &ask).expect("窓が受ける");
    assert_eq!((st, v["items"].clone(), v["max"].clone(), v["standardId"].clone()), (200, json!([]), json!(12), Value::Null), "{v}");
    let body =
        serde_json::to_vec(&json!({"name": "朝", "scope": "me", "standard": true, "body": {"items": ["1", "b:standard", "1"]}})).unwrap();
    let (st, v) = lot.handle_body_with("POST", "/api/dashboard-sets", "", &body, &ask).unwrap();
    assert_eq!(
        (st, v["id"].clone(), v["body"].clone(), v["standard"].clone()),
        (201, json!(2), json!({"items": ["1", "b:standard"]}), json!(true)),
        "{v}"
    );
    let d: Value = serde_json::from_slice(&std::fs::read(share.join("dashboards.json")).unwrap()).unwrap();
    assert_eq!(d["rows"][1]["中身"], json!(r#"{"items": ["1", "b:standard"]}"#), "置く字は json.dumps と同じ");
    assert_eq!(d["rows"][0]["標準"], json!("1"), "ほかの元（ダッシュボード）の★は外さない");
    let (st, v) = lot.handle_body_with("GET", "/api/dashboard-sets", "", b"", &ask).unwrap();
    assert_eq!((st, v["standardId"].clone(), v["items"][0]["name"].clone()), (200, json!(2), json!("朝")), "{v}");
    let (st, _) = lot.handle_body_with("PUT", "/api/dashboard-sets/2", "", r#"{"name": "朝 2", "base_rev": 9}"#.as_bytes(), &ask).unwrap();
    assert_eq!(st, 409, "開いてから変わった行は直さない");
    assert_eq!(lot.handle_body_with("PUT", "/api/dashboard-sets/1", "", br#"{"name": "x"}"#, &ask).unwrap().0, 400, "セットでない行");
    assert_eq!(lot.handle_body_with("DELETE", "/api/dashboard-sets/2", "rev=1", b"", &ask).unwrap(), (200, json!({"ok": true})));
    // 答えない（製品では 503）: 判定の材料が無い。版 3.105.0 から名前の小数は窓が str() の字で答える。版 3.106.0 から名前が並びの本文は
    // 本文の門が欄の型で断る（前の版と同じ言葉）
    let none = || Ok(json!({"source": "", "lists": {"hidden": []}}));
    assert!(Lot::new(dir.join("c2")).handle_body_with("GET", "/api/dashboard-sets", "", b"", &none).is_none());
    assert!(body_refused(lot.handle_body_with(
        "POST",
        "/api/dashboard-sets",
        "",
        br#"{"name": ["x"], "scope": "me", "body": {"items": ["1"]}}"#,
        &ask
    )));
    let (st, v) = lot
        .handle_body_with("POST", "/api/dashboard-sets", "", br#"{"name": 1.5, "scope": "me", "body": {"items": ["1"]}}"#, &ask)
        .expect("名前の小数は窓が答える");
    assert_eq!((st, v["name"].clone()), (201, json!("1.5")), "{v}");
    assert!(body_refused(lot.handle_body_with("POST", "/api/dashboard-sets", "", br#"{"name": "a", "x": NaN}"#, &ask)));
    assert!(
        lot.handle_body_with("PUT", "/api/dashboard-sets/２", "", b"{}", &ask).is_some(),
        "全角の id も Python の <int:…> と同じに読む"
    );
    assert!(lot.handle_body_with("PATCH", "/api/dashboard-sets/2", "", b"{}", &ask).is_none());
}

#[test]
fn the_window_answers_formats_and_card_forms() {
    // 版 3.80.0: 共有の書式とカードの設計の 4 本ずつは窓が受ける（本物の道: Lot::handle_body → formats_route・cards_route）。
    // 書式は門番を通し、中身は送った順のまま置く。窓が前の版と同じに書けない本文・数の字・ASCII でない id の道は 答えない（製品では 503）
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-fmtcard-{}", std::process::id())));
    let (share, local) = (dir.join("share"), dir.join("local"));
    for d in [&share, &local, &dir.join("data")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(local.join("instance_id"), "inst1").unwrap();
    let perm = json!([{"id": 1, "ログインID": "boss", "PC名": "", "権限区分": "開発者", "rev": 1}]);
    let doc = |rows: Value| json!({"schema": 1, "revision": 1, "rows": rows}).to_string();
    std::fs::write(share.join("access_permissions.json"), doc(perm)).unwrap();
    std::fs::write(share.join("display_formats.json"), doc(json!([]))).unwrap();
    std::fs::write(share.join("dashboards.json"), doc(json!([]))).unwrap();
    let conf = json!({"who": {"login": "boss", "pc": "PC-1", "pcSource": "", "key": "PC-1@boss"},
                      "place": {"shareDir": share, "shared": ["access_permissions", "tab_access", "dashboards", "display_formats"],
                                "data": dir.join("data"), "defaults": dir.join("defaults"), "cache": local.join("master_cache"),
                                "presence": "", "lockTtl": 20.0}});
    let ask = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": conf.clone()}));
    let lot = Lot::new(dir.join("cache"));
    // 共有の書式: 中身の鍵は送った順のまま（serde の Map の字の順ではない）
    let body = r#"{"name": "朝", "source": "lot", "body": {"sorts": [{"col": "b"}], "adhoc": {"z": 1, "a": 2}}}"#.as_bytes();
    let (st, v) = lot.handle_body_with("POST", "/api/masters/formats", "", body, &ask).expect("窓が受ける");
    assert_eq!((st, v["name"].clone()), (201, json!("朝")), "{v}");
    let d: Value = serde_json::from_slice(&std::fs::read(share.join("display_formats.json")).unwrap()).unwrap();
    assert_eq!(d["rows"][0]["中身"], json!(r#"{"sorts":[{"col":"b"}],"adhoc":{"z":1,"a":2}}"#), "置く字は送った順の json.dumps");
    let (st, v) = lot.handle_body_with("GET", "/api/masters/formats", "source=lot", b"", &ask).unwrap();
    assert_eq!((st, v["items"].as_array().map(Vec::len)), (200, Some(1)), "{v}");
    // 版 3.104.0: NaN の本文は本文の門が断る（前は中身へ回した）・全角の id の道も窓が答える（前の版の <int:…> の道と同じ）
    let (st, v) = lot.handle_body_with("POST", "/api/masters/formats", "", br#"{"name": "a", "source": "lot", "x": NaN}"#, &ask).unwrap();
    assert_eq!((st, v), (400, json!({"error": crate::body::E_NONFINITE, "kind": "body"})));
    assert!(lot.handle_body_with("PUT", "/api/masters/formats/１", "", b"{}", &ask).is_some());
    // カードの設計
    let card = br#"{"name": "c", "source": "card:lotlist:T", "scope": "me", "body": {"items": [{"col": "a", "w": "4"}]}}"#;
    let (st, v) = lot.handle_body_with("POST", "/api/card-forms", "", card, &ask).unwrap();
    assert_eq!((st, v["body"]["items"][0]["w"].clone()), (201, json!(4)), "{v}");
    let (st, v) = lot.handle_body_with("GET", "/api/card-forms", "source=card%3Alotlist%3AT", b"", &ask).unwrap();
    assert_eq!((st, v["items"][0]["name"].clone()), (200, json!("c")), "{v}");
    assert_eq!(lot.handle_body_with("GET", "/api/card-forms", "source=bad", b"", &ask).unwrap().0, 400);
    let full = r#"{"name": "d", "source": "card:lotlist:T", "scope": "me", "body": {"items": [{"col": "a", "w": "４"}]}}"#;
    assert!(
        lot.handle_body_with("POST", "/api/card-forms", "", full.as_bytes(), &ask).is_some(),
        "全角の数の字は Python の int() と同じに窓が読む"
    );
    let none = || Ok(json!({"source": "", "lists": {"hidden": []}}));
    assert!(Lot::new(dir.join("c2")).handle_body_with("GET", "/api/card-forms", "source=card%3Alotlist%3AT", b"", &none).is_none());
}

#[test]
fn the_window_answers_pivot_presets() {
    // 版 3.81.0: 組み方のプリセットの 5 本は窓が受ける（本物の道: Lot::handle_body → presets_route）。組み込みの組み方は焼いた表から。
    // 窓が前の版と同じに読めない形（ASCII でないすぐに見るの id・NaN の本文・ASCII でない id の道）は 答えない（製品では 503）
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-presets-{}", std::process::id())));
    let (share, local) = (dir.join("share"), dir.join("local"));
    for d in [&share, &local, &dir.join("data")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(local.join("instance_id"), "inst1").unwrap();
    let doc = |rows: Value| json!({"schema": 1, "revision": 1, "rows": rows}).to_string();
    let perm = json!([{"id": 1, "ログインID": "boss", "PC名": "", "権限区分": "開発者", "rev": 1}]);
    std::fs::write(share.join("access_permissions.json"), doc(perm)).unwrap();
    std::fs::write(share.join("pivot_presets.json"), doc(json!([]))).unwrap();
    std::fs::write(share.join("pivot_quick.json"), doc(json!([]))).unwrap();
    let conf = json!({"who": {"login": "boss", "pc": "PC-1", "pcSource": "", "key": "PC-1@boss"},
                      "place": {"shareDir": share, "shared": ["access_permissions", "tab_access", "pivot_presets", "pivot_quick"],
                                "data": dir.join("data"), "defaults": dir.join("defaults"), "cache": local.join("master_cache"),
                                "presence": "", "lockTtl": 20.0}});
    let ask = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": conf.clone()}));
    let lot = Lot::new(dir.join("cache"));
    let (st, v) = lot.handle_body_with("GET", "/api/pivot-presets", "source=lot", b"", &ask).expect("窓が受ける");
    assert_eq!((st, v["items"].as_array().map(Vec::len), v["quickCustom"].clone()), (200, Some(9), json!(false)), "{v}");
    let body = r#"{"name": "朝", "source": "lot", "scope": "me", "standard": true, "body": {"rows": [{"column": "工程"}], "measures": [{"agg": "sum", "column": "w", "dec": 2.5}]}}"#;
    let (st, v) = lot.handle_body_with("POST", "/api/pivot-presets", "", body.as_bytes(), &ask).unwrap();
    assert_eq!((st, v["body"]["measures"][0]["dec"].clone()), (201, json!(2)), "桁は偶数へ丸める: {v}");
    let (st, v) = lot.handle_body_with("PUT", "/api/pivot-quick", "", br#"{"source": "lot", "keys": ["1", "b:hist", "1"]}"#, &ask).unwrap();
    assert_eq!((st, v["quick"].clone()), (200, json!(["1", "b:hist"])), "{v}");
    let (_, v) = lot.handle_body_with("GET", "/api/pivot-presets", "source=lot", b"", &ask).unwrap();
    assert_eq!((v["quick"].clone(), v["standardId"].clone()), (json!(["1", "b:hist"]), json!(1)), "{v}");
    let q = "{\"source\": \"lot\", \"keys\": [\"\u{b2}\"]}";
    // 版 3.106.0: 「²」は数字（前の版と同じ。Python の isdigit が真。窓は焼いた表 isdigit_table で同じに読む）
    let (st, v) = lot.handle_body_with("PUT", "/api/pivot-quick", "", q.as_bytes(), &ask).unwrap();
    assert_eq!((st, v["quick"].clone()), (200, json!(["\u{b2}"])), "{v}");
    assert!(body_refused(lot.handle_body_with("POST", "/api/pivot-presets", "", br#"{"name": "a", "x": NaN}"#, &ask)));
    assert!(lot.handle_body_with("DELETE", "/api/pivot-presets/\u{ff11}", "", b"", &ask).is_some());
    assert_eq!(lot.handle_body_with("DELETE", "/api/pivot-presets/1", "rev=1", b"", &ask).unwrap(), (200, json!({"ok": true})));
}

#[test]
fn the_window_applies_the_seeds_itself() {
    // 版 3.110.0: 起動の初期値は窓が当てる（係は窓の 1 つ。中身に尋ねない）。置き場は束の材料が
    // 引っ越しの印をたどった後の置き場。2 回目は記録があるので何も書かない
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-seeds-{}", std::process::id())));
    let (old, new) = (work.join("old"), work.join("new"));
    for d in [work.join("local"), work.join("base").join("data"), old.clone(), new.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(old.join("_MOVED.json"), json!({"to": new.to_string_lossy(), "at": "2026-11-13T10:00:00"}).to_string()).unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, json!({"master_share": {"dir": old.to_string_lossy()}}).to_string()).unwrap();
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg, now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let waited = std::cell::Cell::new(0);
    let o = lot.run_seeds(&|_| waited.set(waited.get() + 1)).expect("束の材料は窓が組む");
    assert_eq!(o.applied.len(), 3, "{o:?}");
    let read = |name: &str| -> Value { serde_json::from_slice(&std::fs::read(new.join(format!("{name}.json"))).unwrap()).unwrap() };
    assert_eq!(read("app_seeds")["rows"].as_array().unwrap().len(), 3);
    assert_eq!(read("equipment_master")["rows"].as_array().unwrap().len(), 5);
    assert!(!old.join("app_seeds.json").exists(), "引っ越した後の置き場に当てる");
    let rev = read("equipment_master")["revision"].clone();
    let again = lot.run_seeds(&|_| ()).unwrap();
    assert!(again.applied.is_empty() && again.stopped.is_none(), "{again:?}");
    assert_eq!(read("equipment_master")["revision"], rev, "2 回目は書かない");
    assert_eq!(waited.get(), 0);
}

/// 引っ越した後の置き場（前の置き場 old に印 → new）と配った設定 cfg_text の Lot（試験の置き場）
fn moved_lot(work: &std::path::Path, cfg_text: &str) -> (Lot, PathBuf, PathBuf) {
    let _ = std::fs::remove_dir_all(work);
    let (old, new) = (work.join("old"), work.join("new"));
    for d in [work.join("local"), work.join("base").join("data"), old.clone(), new.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(old.join("_MOVED.json"), json!({"to": new.to_string_lossy(), "at": "2026-11-13T10:00:00"}).to_string()).unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, cfg_text.replace("@OLD", &json!(old.to_string_lossy()).to_string())).unwrap();
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg, now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    (lot, old, new)
}

#[test]
fn the_seeds_never_land_in_the_old_place_while_another_thread_follows_the_move() {
    // 版 3.110.0 の作った後の採点の割れ 1: 起動の同じ瞬間に束を組むほかの糸（更新の係・warm・最初の画面）と初期値の糸が
    // 同時に引っ越しの印をたどると、前は初期値の糸がたどり終える前の古い覚えを読み、前の置き場へ当てた（300 回中 122 回）。
    // 覚えを読む所から覚えを書き終えるまでを 1 本にした（bundle::Builder::place_of）。前の置き場には印の外に何も書かれない
    let base = TestWork::new(std::env::temp_dir().join(format!("da-lot-seeds-race-{}", std::process::id())));
    for round in 0..300 {
        let work = base.join(format!("r{round}"));
        let (lot, old, new) = moved_lot(&work, r#"{"master_share": {"dir": @OLD}}"#);
        let start = std::sync::Barrier::new(2);
        let (_, seeded) = std::thread::scope(|s| {
            let a = s.spawn(|| {
                start.wait();
                lot.own_bundle()
            });
            let b = s.spawn(|| {
                start.wait();
                lot.run_seeds(&|_| ())
            });
            (a.join().unwrap(), b.join().unwrap())
        });
        let left: Vec<String> = std::fs::read_dir(&old).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(left, vec!["_MOVED.json".to_string()], "r{round}: 前の置き場に書いた {seeded:?}");
        assert_eq!(seeded.as_ref().map(|o| o.applied.len()), Ok(3), "r{round}");
        assert!(new.join("app_seeds.json").exists(), "r{round}: 引っ越し先に当たる");
        let _ = std::fs::remove_dir_all(&work);
    }
}

#[test]
fn the_seeds_are_applied_even_when_the_distributed_settings_cannot_be_bundled() {
    // 版 3.110.0 の作った後の採点の割れ 2: 配った設定に NaN・Infinity・i64 を超える整数があると、束は組めない（前は中身に尋ねた）が、
    // 初期値は置き場の材料（寛い読み）だけで当てる。前は窓も中身（seeds を名乗られた）も当てなかった
    let base = TestWork::new(std::env::temp_dir().join(format!("da-lot-seeds-cfg-{}", std::process::id())));
    for (i, extra) in ["NaN", "Infinity", "100000000000000000000"].iter().enumerate() {
        let work = base.join(format!("c{i}"));
        let (lot, old, new) = moved_lot(&work, &format!(r#"{{"master_share": {{"dir": @OLD}}, "lot_list": {{"page_size": {extra}}}}}"#));
        let o = lot.run_seeds(&|_| ()).unwrap_or_else(|e| panic!("{extra}: {e}"));
        assert_eq!(o.applied.len(), 3, "{extra}: {o:?}");
        assert!(new.join("app_seeds.json").exists() && !old.join("app_seeds.json").exists(), "{extra}: 引っ越し先に当てる");
        let eq: Value = serde_json::from_slice(&std::fs::read(new.join("equipment_master.json")).unwrap()).unwrap();
        assert_eq!(eq["rows"].as_array().unwrap().len(), 5, "{extra}");
    }
}

#[test]
fn the_window_builds_the_settings_bundle_itself() {
    // 版 3.84.0: 束は窓が組む（中身が答えなくても窓の道が答える）
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-bundle-{}", std::process::id())));
    std::fs::create_dir_all(work.join("local")).unwrap();
    std::fs::create_dir_all(work.join("base")).unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, r#"{"lot_list": {"source": "/q.sqlite3", "refresh_seconds": 30}, "master_share": {}}"#).unwrap();
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg.clone(), now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    let s = lot.settings_with(&down).expect("Python が答えなくても束がある");
    assert_eq!((s.source.as_str(), s.refresh_seconds), ("/q.sqlite3", 30));
    assert!(s.access["who"]["key"].is_string() && s.lists["sources"].as_array().is_some_and(|a| a.len() >= 4), "{:?}", s.lists);
    // 版 3.112.0: 配った設定が窓の serde の読めない JSON（NaN）でも窓が組む（ほかに尋ねる口は無い）。NaN は答えでは null（前の版と同じ）
    std::fs::write(&cfg, r#"{"lot_list": {"source": "/q.sqlite3", "page_size": NaN, "refresh_seconds": Infinity}}"#).unwrap();
    lot.invalidate();
    let s = lot.settings().expect("NaN の配った設定でも束がある");
    assert_eq!((s.source.as_str(), s.page_size, s.refresh_seconds), ("/q.sqlite3", 500, 60), "答えの null は既定");
    let own = lot.own_bundle().unwrap().unwrap();
    assert_eq!((own["page_size"].clone(), own["refresh_seconds"].clone()), (Value::Null, Value::Null), "{own}");
    // 配った設定が JSON でなく、この PC の覚えた置き場も無い: 置き場が決まらないので束を組まない（理由つき）
    std::fs::write(&cfg, "{").unwrap();
    lot.invalidate();
    let e = lot.settings().unwrap_err();
    assert!(e.contains("config.json") && e.contains("JSON として読めません"), "{e}");
}

#[test]
fn a_broken_section_refuses_only_its_routes() {
    // 版 3.102.0: 束を節ごとに組む。勤務体系が読めない（途中で切れた）と、勤務体系を使う道（作業実績・ダッシュボード）だけが
    // 503 kind settings でどのファイルかを言い、品質の一覧・データ元の並びは答え続ける。表でない行だけなら飛ばして答える。
    // ほかに尋ねない（前は束全部を中身に尋ねた）
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-broken-{}", std::process::id())));
    let data = work.join("base").join("data");
    for d in [work.join("local"), data.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    // BOM 付きの UTF-8（メモ帳の「UTF-8 (BOM 付き)」）でも読む（確か 4）
    std::fs::write(&cfg, format!("\u{feff}{}", json!({"lot_list": {"source": "/無い/q.sqlite3"}, "master_share": {}}))).unwrap();
    std::fs::write(data.join("shift_patterns.json"), r#"["壊れた行", {"id": 1, "名称": "a"}]"#).unwrap();
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg, now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let asked = std::cell::Cell::new(0);
    let down = || -> Result<Value, String> {
        asked.set(asked.get() + 1);
        Err("中身（Python）が答えません".into())
    };
    let s = lot.settings_with(&down).expect("束は組める");
    assert_eq!(asked.get(), 0, "Python に尋ねない");
    assert_eq!(s.source, "/無い/q.sqlite3", "BOM 付きの配った設定を読む");
    // 表でない行だけなら節は読める行で組み、飛ばした行を警告に載せる（版 3.102.0 の作った後の採点の割れ 2）。作業実績も答える
    assert_eq!(
        (s.broken["shifts"]["why"].clone(), s.broken["shifts"]["warn"].clone()),
        (json!("shift_patterns.json の 1 行目が読めません（表でない行）。その行を飛ばして読みました"), json!(true)),
        "{}",
        s.broken
    );
    assert_eq!(s.lists["shifts"].as_array().map(Vec::len), Some(1), "読める行で組む: {}", s.lists["shifts"]);
    let (st, v) = lot.handle_with("GET", "/api/worklog", "equip=CAL", &down).unwrap();
    assert_ne!(v["kind"], json!("settings"), "壊れた行だけなら作業実績は断らない: {st} {v}");
    // ファイルそのものが読めない（途中で切れた）ときは、勤務体系を使う道だけを断る
    std::fs::write(data.join("shift_patterns.json"), r#"[{"id": 1, "名称": "a"}, {"id": 2, "名"#).unwrap();
    lot.invalidate();
    let (st, v) = lot.handle_with("GET", "/api/worklog", "equip=CAL", &down).unwrap();
    assert_eq!((st, v["kind"].clone(), v["broken"].clone()), (503, json!("settings"), json!(["shifts"])), "{v}");
    assert!(v["error"].as_str().unwrap().contains("手元の shift_patterns.json が読めません（途中で切れています"), "{v}");
    let (st, v) = lot.handle_with("GET", "/api/lotlist", "", &down).unwrap();
    assert_ne!(v["kind"], json!("settings"), "品質の一覧は勤務体系を使わない: {st} {v}");
    assert_eq!(lot.sources_list().map(|(st, _)| st), Some(200), "データ元の並びは答える");
}

#[test]
fn the_window_draws_the_page_itself() {
    // 版 3.85.0: 画面と最初の画面の読む道は窓が答える（本物の道: Lot::page・handle_body）
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-page-{}", std::process::id())));
    let share = work.join("share");
    for d in [work.join("local"), work.join("base"), share.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    // refresh_seconds 0: 置けなかった名前を間引かない（下で錠を外した後、すぐまき直す）
    std::fs::write(
        &cfg,
        json!({"master_share": {"dir": share, "refresh_seconds": 0}, "presence": {"heartbeat_interval_seconds": 5}}).to_string(),
    )
    .unwrap();
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg, now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    // 共有にまだ初期設定・変換表が無く、ほかの PC が長く保存していて窓も最初の版を置けない形（版 3.105.0 から、置ければ窓が置いて描く: 下）
    let lock = share.join("master.lock.json");
    let at = chrono::Local::now();
    std::fs::write(
        &lock,
        json!({"token": "t", "holder_pc": "PC-9", "holder_login": "u9", "holder_instance": "other:py",
               "acquired_at": at.format("%Y-%m-%dT%H:%M:%S").to_string(),
               "expires_at": (at + chrono::Duration::seconds(600)).format("%Y-%m-%dT%H:%M:%S").to_string()})
        .to_string(),
    )
    .unwrap();
    // 段 ④（版 3.118.0。採点の first_fixes 3 (d)）: 変換表が読めない（錠）形も、既定の形に落として窓が描く（画面は開く）
    let h = lot.page(false).expect("変換表が読めない（錠）形でも画面を描く");
    let body = String::from_utf8(h.body).unwrap();
    assert!(body.contains(r#"window.TPA_CONVERSIONS = {"items": [], "revision": null};"#), "空の変換表");
    assert!(body.contains(r#""defaults": {}"#), "既定の見せ方");
    let csp = &h.headers.iter().find(|(k, _)| k == "Content-Security-Policy").unwrap().1;
    let nonce = csp.split("nonce-").nth(1).unwrap().split('\'').next().unwrap();
    assert_eq!(body.matches(&format!("nonce=\"{nonce}\"")).count(), 4, "見出しの印と同じ印を 4 つの <script> に");
    let head = lot.page(true).unwrap();
    assert!(head.body.is_empty() && head.headers.iter().any(|(k, v)| k == "Content-Length" && v.parse::<usize>().unwrap() > 1000));
    // 共有に置けば、置いた版で描く
    let doc = json!({"schema": 1, "revision": 4, "rows": []}).to_string();
    for n in ["ui_defaults", "conversions"] {
        std::fs::write(share.join(format!("{n}.json")), &doc).unwrap();
    }
    assert!(String::from_utf8(lot.page(false).unwrap().body).unwrap().contains(r#""revision": 4"#));
    // /api/config・ダッシュボードのデータの並びも窓が答える（束に使うマスタが共有にある形）
    // 版 3.112.0: 共有にまだ参照先が無くても窓が答える（読むときに最初の版を置く。置けなければ写し・同梱の中身で読む）
    assert_eq!(lot.handle_body_with("GET", "/api/config", "", b"", &down).map(|r| r.0), Some(200), "共有にまだ参照先が無い");
    for n in ["path_settings", "data_sources", "work_log_files", "equipment_master", "equipment_groups", "shift_patterns"] {
        std::fs::write(share.join(format!("{n}.json")), &doc).unwrap();
    }
    lot.invalidate();
    let (st, c) = lot.handle_body_with("GET", "/api/config", "", b"", &down).expect("/api/config は窓");
    assert_eq!((st, c["heartbeat_interval_seconds"].as_f64(), c["max_rows"].as_i64()), (200, Some(5.0), Some(25)));
    let (_, d) = lot.handle_body_with("GET", "/api/dashboard/sources", "", b"", &down).expect("データの並びは窓");
    assert_eq!(d["items"][0]["key"], "lot");
    assert!(d["periods"]["today"].is_string());
    // 版 3.105.0: 錠が外れれば、共有にまだ無い初期設定は窓が最初の版を置いて描く
    std::fs::remove_file(&lock).unwrap();
    std::fs::remove_file(share.join("ui_defaults.json")).unwrap();
    assert!(lot.page(false).is_some(), "窓が置いて描く");
    assert!(share.join("ui_defaults.json").exists(), "初期設定の最初の版を置いた");
    // 段 ④（版 3.118.0。採点の first_fixes 3 (a)・verify.py の 4d）: 束の材料を組めない（配った設定が JSON でない）PC でも画面を既定の形で描く
    // （描かないと、入れ替えた直後の PC が 60 秒で前の版へ戻った）
    let bad = work.join("bad.json");
    std::fs::write(&bad, "{ 壊れた設定").unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let env2 = crate::bundle::Env { base: work.join("base"), program, local: work.join("local2"), config: bad, now: None };
    let lot2 = Lot::new(work.join("local2").join("db_cache"));
    lot2.set_bundle(crate::bundle::Builder::new(env2));
    let h = lot2.page(false).expect("配った設定が JSON でなくても画面を描く（画面が開き、心拍を送れる）");
    assert!(String::from_utf8(h.body).unwrap().contains(r#"window.TPA_CONVERSIONS = {"items": [], "revision": null};"#));
    assert!(lot2.page_why().starts_with("束の材料") && lot2.page_why().ends_with("（既定の形で描いた）"), "{}", lot2.page_why());
}

#[test]
fn the_window_answers_the_work_log_registration() {
    // 版 3.91.0: 作業実績の登録の 6 本は窓が答える（本物の道: Lot::handle_body → worklog_route）。
    // 探し直して足した行・並べ替えは一覧の設定（束の work.rows）に効く（invalidate）。答えの古さは差し替えた時刻で測る。
    // 門番（書けない人は 403）・読めない本文は 答えない（製品では 503）
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-worklog-{}", std::process::id())));
    let (share, folder) = (work.join("share"), work.join("実績"));
    for d in [work.join("local"), work.join("base"), share.clone(), folder.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(work.join("local").join("instance_id"), "inst1").unwrap();
    for n in ["実績_A.sqlite3", "実績_B.sqlite3"] {
        std::fs::write(folder.join(n), b"x").unwrap();
    }
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, json!({"master_share": {"dir": share}, "work_log": {"folder": folder, "stale_hours": 1}}).to_string()).unwrap();
    let login = crate::bundle::login_id();
    let perm = |role: &str, edit: &str| json!({"schema": 1, "revision": 1, "rows": [{"id": 1, "ログインID": login, "PC名": "", "権限区分": role, "マスタ編集": edit, "rev": 1}]});
    std::fs::write(share.join("access_permissions.json"), perm("開発者", "編集可").to_string()).unwrap();
    let doc = json!({"schema": 1, "revision": 4, "rows": []}).to_string();
    for n in ["path_settings", "data_sources", "work_log_files", "equipment_master", "equipment_groups", "shift_patterns", "conversions"] {
        std::fs::write(share.join(format!("{n}.json")), &doc).unwrap();
    }
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg.clone(), now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64() + 7200.0;
    lot.set_clock(Arc::new(move || now));
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    let (st, v) = lot.handle_body_with("GET", "/api/masters/worklog", "", b"", &down).expect("Python が起きていなくても窓が答える");
    assert_eq!(
        (st, v["items"].as_array().unwrap().len(), v["new"].as_array().unwrap().len(), v["canEdit"].clone()),
        (200, 0, 2, json!(true))
    );
    let (st, v) = lot.handle_body_with("POST", "/api/masters/worklog/scan", "", b"", &down).unwrap();
    assert_eq!((st, v["result"]["added"].clone()), (200, json!(["A", "B"])), "{v}");
    assert_eq!(
        (v["items"][0]["stale"].clone(), v["items"][0]["ageHours"].as_f64().map(|h| h >= 2.0)),
        (json!(true), Some(true)),
        "差し替えた時刻で 2 時間前"
    );
    let names = |lot: &Lot| -> Vec<Value> {
        lot.settings_with(&down).unwrap().lists["work"]["rows"].as_array().unwrap().iter().map(|r| r["設備名"].clone()).collect()
    };
    assert_eq!(names(&lot), vec![json!("A"), json!("B")], "足した行は一覧の設定に効く");
    let keys: Vec<Value> = v["items"].as_array().unwrap().iter().map(|x| x["key"].clone()).collect();
    let body = json!({"keys": [keys[1], keys[0]]}).to_string();
    let (st, v) = lot.handle_body_with("PUT", "/api/masters/worklog/order", "", body.as_bytes(), &down).unwrap();
    assert_eq!((st, v["items"][0]["name"].clone()), (200, json!("B")));
    let (_, files) = lot.handle_body_with("GET", "/api/worklog/files", "", b"", &down).unwrap();
    assert_eq!(files["items"][0]["name"], json!("B"), "並べ替えは作業実績のタブの並びに効く");
    // 答えない（製品では 503）形
    assert!(body_refused(lot.handle_body_with("PUT", "/api/masters/worklog/order", "", b"", &down)), "空の本文は門が断る");
    assert!(body_refused(lot.handle_body_with("PUT", "/api/masters/worklog/1", "", b"[1]", &down)));
    // 書けない人は門番が断る（読むのは誰でも・canEdit は偽）
    std::fs::write(share.join("access_permissions.json"), perm("一般ユーザー", "部分的編集可").to_string()).unwrap();
    lot.invalidate();
    let (st, v) = lot.handle_body_with("DELETE", "/api/masters/worklog/1", "", b"", &down).unwrap();
    assert_eq!((st, v["kind"].clone()), (403, json!("forbidden")), "{v}");
    let (st, v) = lot.handle_body_with("GET", "/api/worklog/files", "", b"", &down).unwrap();
    assert_eq!((st, v["canEdit"].clone()), (200, json!(false)));
}

#[test]
fn a_3_113_pc_keeps_the_rows_a_3_112_pc_reads_in_the_same_share() {
    // 版 3.113.0（採点の指摘 11。2 台の PC）: 3.112.0 の PC（中身が読む・窓は中身へ回す）と 3.113.0 の PC（窓が答える）が同じ共有で動く。
    // 3.113.0 は入力が表の行を隔て、入力が並びそのものの行は読む。どちらの行も書き戻すときに値を変えない（3.112.0 の PC が前と同じに読む）。
    // 3.113.0 が通した枝の長さの違う後読みの式は、普通の字として置く（3.112.0 の PC は読めずに直すと断るが、ファイルは壊さない）
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-twopc-{}", std::process::id())));
    let share = work.join("share");
    for d in [work.join("local"), work.join("base"), share.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(work.join("local").join("instance_id"), "inst1").unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, json!({"master_share": {"dir": share}}).to_string()).unwrap();
    let login = crate::bundle::login_id();
    let perm = json!({"schema": 1, "revision": 1, "rows": [{"id": 1, "ログインID": login, "PC名": "", "権限区分": "開発者", "マスタ編集": "編集可", "rev": 1}]});
    std::fs::write(share.join("access_permissions.json"), perm.to_string()).unwrap();
    let doc = json!({"schema": 1, "revision": 4, "rows": []}).to_string();
    for n in
        ["path_settings", "data_sources", "work_log_files", "equipment_master", "equipment_groups", "shift_patterns", "conversion_defaults"]
    {
        std::fs::write(share.join(format!("{n}.json")), &doc).unwrap();
    }
    let bad_row = json!({"id": 1, "名前": "入力が表", "入力": {"a": 1, "b": [2]}, "判定": "[]", "rev": 1});
    let list_row = json!({"id": 2, "名前": "並びの入力", "入力": [{"name": "a", "type": "text", "columns": ["列A"]}], "判定": [], "当て方": {"mode": "add"}, "rev": 1});
    std::fs::write(share.join("conversions.json"), json!({"schema": 1, "revision": 4, "rows": [bad_row, list_row]}).to_string()).unwrap();
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg, now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    let (st, v) = lot.handle_body_with("GET", "/api/masters/conversions", "", b"", &down).expect("窓が答える");
    assert_eq!(
        (st, v["items"].as_array().unwrap().len(), v["skipped"][0]["why"].clone()),
        (200, 1, json!("「入力」が並びではありません（表）")),
        "{v}"
    );
    let table = json!({"name": "後読み", "inputs": [{"name": "a"}], "rows": [], "other": "=extract([a], '(?<=L|CR)\\d')"});
    let (st, v) = lot.handle_body_with("POST", "/api/masters/conversions", "", table.to_string().as_bytes(), &down).expect("窓が答える");
    assert_eq!(st, 201, "{v}");
    let (st, _) =
        lot.handle_body_with("PUT", "/api/masters/conversions/2", "", r#"{"name": "並びの入力を直す"}"#.as_bytes(), &down).unwrap();
    assert_eq!(st, 200);
    let (st, v) = lot.handle_body_with("PUT", "/api/masters/conversions/1", "", br#"{"name": "x"}"#, &down).unwrap();
    assert_eq!((st, v["kind"].clone()), (503, json!("master_unreadable")), "隔てた行に触れる書きは断る: {v}");
    let after: Value = serde_json::from_slice(&std::fs::read(share.join("conversions.json")).unwrap()).unwrap();
    let rows = after["rows"].as_array().unwrap();
    assert_eq!(rows[0], bad_row, "隔てた行は値を変えずに書き戻す（3.112.0 の PC は前と同じに読む）");
    assert_eq!(
        (rows[1]["入力"].clone(), rows[1]["判定"].clone(), rows[1]["当て方"].clone()),
        (list_row["入力"].clone(), list_row["判定"].clone(), list_row["当て方"].clone()),
        "並びそのものの値は並びのまま"
    );
    assert_eq!(rows[1]["名前"], json!("並びの入力を直す"));
    assert_eq!(rows[2]["その他"], json!("=extract([a], '(?<=L|CR)\\d')"), "後読みの式は普通の字");
}

#[test]
fn the_window_answers_conversions() {
    // 版 3.93.0: 変換表の 8 本は窓が答える（本物の道: Lot::handle_body → conversions_route）。
    // 足した表・取り込んだ表は一覧の設定（式の conv が引く表）に効く（invalidate）。共有にまだ無い標準は最初の版を置いてから読む。
    // 門番（書けない人は 403）・空の本文は 答えない（製品では 503）
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-conv-{}", std::process::id())));
    let share = work.join("share");
    for d in [work.join("local"), work.join("base"), share.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(work.join("local").join("instance_id"), "inst1").unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, json!({"master_share": {"dir": share}}).to_string()).unwrap();
    let login = crate::bundle::login_id();
    let perm = |edit: &str| json!({"schema": 1, "revision": 1, "rows": [{"id": 1, "ログインID": login, "PC名": "", "権限区分": "一般ユーザー", "マスタ編集": edit, "rev": 1}]});
    std::fs::write(share.join("access_permissions.json"), perm("部分的編集可").to_string()).unwrap();
    let doc = json!({"schema": 1, "revision": 4, "rows": []}).to_string();
    for n in ["path_settings", "data_sources", "work_log_files", "equipment_master", "equipment_groups", "shift_patterns", "conversions"] {
        std::fs::write(share.join(format!("{n}.json")), &doc).unwrap();
    }
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg.clone(), now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    let (st, v) = lot.handle_body_with("GET", "/api/masters/conversions", "", b"", &down).expect("Python が起きていなくても窓が答える");
    assert_eq!((st, v["items"].as_array().unwrap().len(), v["canEdit"].clone()), (200, 0, json!(true)));
    assert_eq!(v["presets"].as_array().unwrap().len(), 9, "標準は同梱のプリセット");
    assert!(share.join("conversion_defaults.json").exists(), "共有にまだ無い標準は、Python が読むときと同じく最初の版を置く");
    let table =
        json!({"name": "課", "inputs": [{"name": "設備"}], "rows": [{"when": {"設備": [{"op": "starts", "v": ["L-"]}]}, "out": "L 課"}]});
    let (st, v) = lot.handle_body_with("POST", "/api/masters/conversions", "", table.to_string().as_bytes(), &down).unwrap();
    assert_eq!((st, v["created"].clone(), v["items"][0]["order"].clone()), (201, json!(1), json!(10)), "{v}");
    let tables = |lot: &Lot| lot.settings_with(&down).unwrap().conversions;
    assert_eq!(tables(&lot)["課"]["rows"][0]["out"], json!("L 課"), "足した表は式の conv が引く表に効く");
    let body = json!({"items": [{"name": "形", "inputs": [{"name": "a"}], "rows": []}], "asDefault": true}).to_string();
    let (st, v) = lot.handle_body_with("POST", "/api/masters/conversions/import", "", body.as_bytes(), &down).unwrap();
    assert_eq!((st, v["added"].clone(), v["customDefaults"].clone(), v["presets"].clone()), (200, json!(1), json!(true), json!(["形"])));
    assert!(tables(&lot).get("形").is_some(), "取り込んだ表も効く");
    // 版 3.125.0: 書くたびに書く前の形が時点として残る（足す・取り込む）。読むのは誰でも・canBackup は「編集可」だけ
    let (st, v) = lot.handle_body_with("GET", "/api/masters/conversions/history", "", b"", &down).unwrap();
    let whys: Vec<&str> = v["points"].as_array().unwrap().iter().map(|p| p["why"].as_str().unwrap_or("")).collect();
    assert_eq!((st, whys, v["canBackup"].clone()), (200, vec!["取り込む前（1 表）", "「課」を足す前"], json!(false)), "{v}");
    // 標準・履歴を書く道は「編集可」だけ（部分的編集可は 403。表を足す・取り込むは前のまま書ける）
    let (st, v) = lot.handle_body_with("POST", "/api/masters/conversions/1/preset", "", b"", &down).unwrap();
    assert_eq!((st, v["kind"].clone()), (403, json!("forbidden")), "{v}");
    let (st, _) = lot.handle_body_with("POST", "/api/masters/conversions/history", "", b"{}", &down).unwrap();
    assert_eq!(st, 403);
    std::fs::write(share.join("access_permissions.json"), perm("編集可").to_string()).unwrap();
    lot.invalidate();
    let (st, v) = lot.handle_body_with("POST", "/api/masters/conversions/1/preset", "", b"", &down).unwrap();
    assert_eq!(
        (st, v["error"].as_str().unwrap_or("")),
        (400, "「課」は同梱のプリセットにありません（標準に戻せるのはプリセットの表だけです）。")
    );
    // 全体を「「課」を足す前」の時点に戻すと、後で足した表（課・形）が消え、標準も戻る。戻す前の形も時点に残る
    let (_, h) = lot.handle_body_with("GET", "/api/masters/conversions/history", "", b"", &down).unwrap();
    let first = h["points"].as_array().unwrap().last().unwrap()["id"].as_str().unwrap().to_string();
    let path = format!("/api/masters/conversions/history/{first}/restore");
    let (st, v) = lot.handle_body_with("POST", &path, "", br#"{"all": true}"#, &down).unwrap();
    assert_eq!((st, v["items"].as_array().unwrap().len(), v["customDefaults"].clone()), (200, 0, json!(false)), "{v}");
    let before = v["before"].as_str().unwrap().to_string();
    let (st, v) = lot
        .handle_body_with("POST", &format!("/api/masters/conversions/history/{before}/restore"), "", br#"{"all": true}"#, &down)
        .unwrap();
    assert_eq!(
        (st, v["items"].as_array().unwrap().len(), v["customDefaults"].clone()),
        (200, 2, json!(true)),
        "戻したことを取り消せる: {v}"
    );
    std::fs::write(share.join("access_permissions.json"), perm("部分的編集可").to_string()).unwrap();
    lot.invalidate();
    let (st, v) = lot.handle_body_with("GET", "/api/masters/conversions/export", "which=defaults", b"", &down).unwrap();
    assert_eq!((st, v["items"][0]["name"].clone()), (200, json!("形")));
    // 答えない（製品では 503）形
    assert!(body_refused(lot.handle_body_with("POST", "/api/masters/conversions", "", b"", &down)), "空の本文は門が断る");
    assert!(body_refused(lot.handle_body_with("PUT", "/api/masters/conversions/1", "", b"[1]", &down)), "表でない真の本文は門が断る");
    // 書けない人は門番が断る（読むのは誰でも・canEdit は偽）
    std::fs::write(share.join("access_permissions.json"), perm("閲覧のみ").to_string()).unwrap();
    lot.invalidate();
    let (st, v) = lot.handle_body_with("DELETE", "/api/masters/conversions/1", "", b"", &down).unwrap();
    assert_eq!((st, v["kind"].clone()), (403, json!("forbidden")), "{v}");
    let (st, v) = lot.handle_body_with("GET", "/api/masters/conversions", "", b"", &down).unwrap();
    assert_eq!((st, v["canEdit"].clone(), v["items"].as_array().unwrap().len()), (200, json!(false), 2));
}

#[test]
fn the_window_answers_equipment_groups() {
    // 版 3.94.0: 設備グループの 4 本は窓が答える（本物の道: Lot::handle_body → equipgroups_route）。
    // 選べる設備は設備の木と同じ数え方（作業実績 → 設備マスタ。出どころつき）。足したグループはダッシュボードの設備グループ（一覧の設定・
    // 設備の木）に効く（invalidate）。一部だけの直しは残りを今の行から。正規表現・門番・空の本文は 答えない（製品では 503）
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-egroups-{}", std::process::id())));
    let share = work.join("share");
    for d in [work.join("local"), work.join("base"), share.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(work.join("local").join("instance_id"), "inst1").unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, json!({"master_share": {"dir": share}}).to_string()).unwrap();
    let login = crate::bundle::login_id();
    let perm = |edit: &str| json!({"schema": 1, "revision": 1, "rows": [{"id": 1, "ログインID": login, "PC名": "", "権限区分": "一般ユーザー", "マスタ編集": edit, "rev": 1}]});
    std::fs::write(share.join("access_permissions.json"), perm("部分的編集可").to_string()).unwrap();
    let doc = |rows: Value| json!({"schema": 1, "revision": 4, "rows": rows}).to_string();
    for n in ["path_settings", "data_sources", "equipment_groups", "shift_patterns", "conversions"] {
        std::fs::write(share.join(format!("{n}.json")), doc(json!([]))).unwrap();
    }
    let wl = json!([{"id": 1, "キー": "w1", "設備名": "L-1", "表示": "無"}, {"id": 2, "キー": "w2", "設備名": "CR1"}]);
    std::fs::write(share.join("work_log_files.json"), doc(wl)).unwrap();
    std::fs::write(share.join("equipment_master.json"), doc(json!([{"id": 1, "設備名": "cr1 "}, {"id": 2, "設備名": "TLV"}]))).unwrap();
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg.clone(), now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    let e = "/api/masters/equipgroups";
    let (st, v) = lot.handle_body_with("GET", e, "", b"", &down).expect("Python が起きていなくても窓が答える");
    assert_eq!((st, v["items"].as_array().unwrap().len(), v["canEdit"].clone()), (200, 0, json!(true)));
    assert_eq!(
        v["seen"],
        json!([{"name": "L-1", "from": ["作業実績"], "n": 0}, {"name": "CR1", "from": ["作業実績", "設備マスタ"], "n": 0},
               {"name": "TLV", "from": ["設備マスタ"], "n": 0}]),
        "作業実績（表示しない設備も）→ 設備マスタ。同じ設備は最初の書き方に 1 つ"
    );
    assert_eq!(v["ruleOps"]["prefix"], json!("で始まる"));
    let body = json!({"name": "L ライン", "set": "ライン別", "equipment": ["X-1"], "rules": [{"op": "prefix", "value": "l-"}]});
    let (st, v) = lot.handle_body_with("POST", e, "", body.to_string().as_bytes(), &down).unwrap();
    assert_eq!((st, v["created"].clone(), v["items"][0]["matched"].clone()), (201, json!(1), json!(["L-1", "X-1"])), "{v}");
    assert_eq!(v["equipments"], json!(["L-1", "CR1", "TLV", "X-1"]), "グループに書いた設備も選べる");
    let groups = |lot: &Lot| lot.settings_with(&down).unwrap().lists["dash"]["equipGroups"].clone();
    assert_eq!(groups(&lot)[0]["name"], json!("L ライン"), "足したグループはダッシュボードの設備グループに効く");
    let (_, tree) = lot.handle_body_with("GET", "/api/dashboard/equip-tree", "", b"", &down).unwrap();
    assert_eq!(tree["sets"][0]["groups"][0]["members"], json!(["L-1"]), "{tree}");
    // ルールだけの直しで設備は消えない（版 3.94.0 で前の版も直した）
    let (st, v) = lot.handle_body_with("PUT", &format!("{e}/1"), "", br#"{"rules": [{"op": "suffix", "value": "1"}]}"#, &down).unwrap();
    assert_eq!(
        (st, v["items"][0]["equipment"].clone(), v["items"][0]["matched"].clone()),
        (200, json!(["X-1"]), json!(["L-1", "CR1", "X-1"]))
    );
    let (st, v) = lot
        .handle_body_with("POST", e, "", json!({"name": "L ライン", "set": "ﾗｲﾝ別", "equipment": "A"}).to_string().as_bytes(), &down)
        .unwrap();
    assert_eq!((st, v["error"].as_str().unwrap_or("")), (409, "まとめ方「ﾗｲﾝ別」には、グループ「L ライン」がもうあります。"));
    // 正規表現（版 3.102.0 から窓が答える。前の版と同じ意味の書き方〈Python の re の決まり〉だけ: src/equip_regex.rs）
    let regex = json!({"name": "R", "rules": [{"op": "regex", "value": "^C"}]}).to_string();
    assert_eq!(lot.handle_body_with("POST", e, "", regex.as_bytes(), &down).map(|(st, _)| st), Some(201), "正規表現は窓が書く");
    let z = json!({"name": "Z", "rules": [{"op": "regex", "value": "^C\\Z"}]}).to_string();
    let (st, v) = lot.handle_body_with("POST", e, "", z.as_bytes(), &down).unwrap();
    assert!(st == 400 && v["error"].as_str().is_some_and(|m| m.contains("窓で写せない書き方")), "{st} {v}");
    // 答えない（製品では 503）形
    assert!(body_refused(lot.handle_body_with("POST", e, "", b"", &down)), "空の本文は門が断る");
    assert!(body_refused(lot.handle_body_with("PUT", &format!("{e}/1"), "", b"[1]", &down)), "表でない真の本文は門が断る");
    // 配る設定の形（CI の自己診断・製品）: CM3 の場所と設備があると、組み込みのスケジュールの元が設備の列を持つ。選べる設備は CM3 に
    // 届くかで決まる（版 3.94.0 は一覧と書ける歩を中身へ回した）。版 3.96.0 から窓がスケジュールの係なので、一覧も書ける歩も窓が答える
    // （届かない CM3 はスケジュールを数えない。前の版と同じ）
    std::fs::write(
        &cfg,
        json!({"master_share": {"dir": share}, "schedule": {"cm3_base_url": "http://127.0.0.1:1", "equipments": "L-1"}}).to_string(),
    )
    .unwrap();
    lot.invalidate();
    let (st, v) = lot.handle_body_with("GET", e, "", b"", &down).expect("スケジュールの元があっても一覧は窓");
    assert_eq!(st, 200);
    assert!(!v["seen"].to_string().contains("スケジュール"), "届かない予定の元は数えない: {}", v["seen"]);
    assert!(lot.handle_body_with("GET", "/api/dashboard/equip-tree", "", b"", &down).is_some(), "設備の木も窓");
    let (st, _) = lot.handle_body_with("PUT", &format!("{e}/1"), "", br#"{"note": "x"}"#, &down).expect("書ける歩も窓");
    assert_eq!(st, 200);
    let (st, v) = lot.handle_body_with("PUT", &format!("{e}/987654321"), "", br#"{"note": "x"}"#, &down).unwrap();
    assert_eq!((st, v["error"].clone()), (404, json!("id=987654321 が見つかりません。")));
    let (st, _) = lot.handle_body_with("DELETE", &format!("{e}/987654321"), "", b"", &down).unwrap();
    assert_eq!(st, 404);
    let (st, v) = lot.handle_body_with("PUT", &format!("{e}/1"), "rev=99", br#"{"note": "x"}"#, &down).unwrap();
    assert_eq!((st, v["kind"].clone()), (409, json!("conflict")), "{v}");
    let (st, _) = lot
        .handle_body_with("POST", e, "", json!({"name": "L ライン", "set": "ライン別", "equipment": "A"}).to_string().as_bytes(), &down)
        .unwrap();
    assert_eq!(st, 409, "名前の重なりも数えずに断る");
    assert!(
        lot.handle_body_with("DELETE", &format!("{e}/987654321"), "rev=1", b"", &down).is_some(),
        "版を添えた無い行は一覧を返す（版 3.96.0 から窓）"
    );
    // 書けない人は門番が断る（読むのは誰でも・canEdit は偽）
    std::fs::write(&cfg, json!({"master_share": {"dir": share}}).to_string()).unwrap();
    std::fs::write(share.join("access_permissions.json"), perm("閲覧のみ").to_string()).unwrap();
    lot.invalidate();
    let (st, v) = lot.handle_body_with("DELETE", &format!("{e}/1"), "", b"", &down).unwrap();
    assert_eq!((st, v["kind"].clone()), (403, json!("forbidden")), "{v}");
    let (st, v) = lot.handle_body_with("GET", e, "", b"", &down).unwrap();
    assert_eq!((st, v["canEdit"].clone(), v["items"].as_array().unwrap().len()), (200, json!(false), 2), "正規表現で足したグループも並ぶ");
}

#[test]
fn the_window_answers_path_settings() {
    // 版 3.89.0: 参照先の項目の 2 本（GET /api/settings・PUT /api/settings/<key>）は窓が答える
    // （本物の道: Lot::handle_body → settings_route。材料は窓の束の材料）。書いたら一覧の設定を捨てて組み直し、次の束・GET に効く。
    // 門番（書けない人は 403）・知らない項目・誤りの言葉・行の版・ブラウザの欄（答えない（製品では 503））
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-pathset-{}", std::process::id())));
    let share = work.join("share");
    for d in [work.join("local"), work.join("base"), share.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(work.join("local").join("instance_id"), "inst1").unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, json!({"master_share": {"dir": share}, "lot_list": {"table": "既定の表"}}).to_string()).unwrap();
    let login = crate::bundle::login_id();
    let perm = json!({"schema": 1, "revision": 1, "rows": [{"id": 1, "ログインID": login, "PC名": "", "権限区分": "開発者", "rev": 1}]});
    std::fs::write(share.join("access_permissions.json"), perm.to_string()).unwrap();
    let doc = json!({"schema": 1, "revision": 4, "rows": []}).to_string();
    for n in ["path_settings", "data_sources", "work_log_files", "equipment_master", "equipment_groups", "shift_patterns", "conversions"] {
        std::fs::write(share.join(format!("{n}.json")), &doc).unwrap();
    }
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg.clone(), now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    let item = |v: &Value, k: &str| v["items"].as_array().unwrap().iter().find(|i| i["key"] == k).unwrap().clone();
    let (st, v) = lot.handle_body_with("GET", "/api/settings", "", b"", &down).expect("Python が起きていなくても窓が答える");
    let t = item(&v, "lot_list.table");
    assert_eq!(
        (st, t["default"].clone(), t["effective"].clone(), t["source"].clone()),
        (200, json!("既定の表"), json!("既定の表"), json!("default"))
    );
    assert_eq!((v["shared"].clone(), v["revision"].clone()), (json!(true), json!(4)), "{v}");
    assert!(v["config_file"].as_str().is_some_and(|c| !c.is_empty()), "{v}");
    // 書く: 行を足す → GET と一覧の設定（束）に効く
    let (st, v) = lot
        .handle_body_with("PUT", "/api/settings/lot_list.table", "", r#"{"value": " 窓の表 ", "base_rev": 0}"#.as_bytes(), &down)
        .unwrap();
    assert_eq!((st, v["row"]["値"].clone(), v["row"]["rev"].clone()), (200, json!("窓の表"), json!(1)), "{v}");
    let (_, v) = lot.handle_body_with("GET", "/api/settings", "", b"", &down).unwrap();
    assert_eq!(
        (item(&v, "lot_list.table")["effective"].clone(), item(&v, "lot_list.table")["source"].clone()),
        (json!("窓の表"), json!("master"))
    );
    assert_eq!(lot.settings_with(&down).unwrap().table, "窓の表", "書いたら一覧の設定を組み直す（invalidate）");
    // 行の版・誤りの言葉・知らない項目・消す
    let (st, v) = lot.handle_body_with("PUT", "/api/settings/lot_list.table", "", br#"{"value": "x", "base_rev": 0}"#, &down).unwrap();
    assert_eq!((st, v["kind"].clone()), (409, json!("conflict")), "{v}");
    let (st, v) = lot.handle_body_with("PUT", "/api/settings/lot_list.refresh_seconds", "", br#"{"value": "10.5"}"#, &down).unwrap();
    assert_eq!((st, v), (400, json!({"error": "「品質の元ファイルを確かめる間隔（秒）」は整数で入れてください。", "kind": "invalid"})));
    assert_eq!(lot.handle_body_with("PUT", "/api/settings/x", "", b"{}", &down).unwrap().0, 400);
    let (st, v) = lot.handle_body_with("PUT", "/api/settings/lot_list.table", "", br#"{"value": ""}"#, &down).unwrap();
    assert_eq!((st, v), (200, json!({"row": null})));
    assert_eq!(lot.settings_with(&down).unwrap().table, "既定の表", "既定へ戻した");
    // ブラウザの欄は窓が確かめて答える（版 3.98.0。Edge・Chrome の名前でなければ 400）
    if !cfg!(windows) {
        let (st, v) =
            lot.handle_body_with("PUT", "/api/settings/lotdsp_import.direct.browser", "", br#"{"value": "C:\\x.exe"}"#, &down).unwrap();
        assert_eq!((st, v["kind"].clone()), (400, json!("invalid")), "{v}");
    }
    // 答えない（製品では 503）: 表でない本文
    assert!(body_refused(lot.handle_body_with("PUT", "/api/settings/lot_list.table", "", b"[1]", &down)));
    // 門番: 閲覧の人は書けない（読むことはできる）
    std::fs::write(share.join("access_permissions.json"), json!({"schema": 1, "revision": 2, "rows": [{"id": 1, "ログインID": login, "PC名": "", "権限区分": "一般ユーザー", "マスタ編集": "閲覧のみ", "rev": 1}]}).to_string()).unwrap();
    let (st, v) = lot.handle_body_with("PUT", "/api/settings/lot_list.table", "", br#"{"value": "y"}"#, &down).unwrap();
    assert_eq!((st, v["kind"].clone()), (403, json!("forbidden")), "{v}");
    // 版 3.144.0: 百分率符号で書いた道も門番が断る（前は門番が符号のままの道で接頭辞を見て通し、係は戻した道で当てて書いた。
    // 採点「道の表」の係が /api/%73ources で 201 を見つけた）。どの書く道の系でも同じ: 設定・データ元・行のマスタ・組む所
    for (m, p, b) in [
        ("PUT", "/api/%73ettings/lot_list.table", r#"{"value": "y"}"#),
        ("POST", "/api/%73ources", r#"{"表示名": "抜け", "場所": "/n.sqlite3"}"#),
        ("POST", "/api/source%73", r#"{"表示名": "抜け", "場所": "/n.sqlite3"}"#),
        ("PUT", "/api/%73ources/wip", r#"{"備考": "抜け"}"#),
        ("POST", "/api/%6Dasters/equipment", r#"{"設備": "抜け"}"#),
    ] {
        // 書けない: 門番が断る（403）か、道を当てる係が無く窓が答えない（製品では 503。設備のマスタは符号のままの道を当てない）
        let got = lot.handle_body_with(m, p, "", b.as_bytes(), &down);
        assert!(got.is_none() || matches!(&got, Some((403, v)) if v["kind"] == "forbidden"), "{m} {p}: {got:?}");
    }
    // 値を重ねる配った設定の段が表でない形（版 3.112.0: 前の版も重ねずに飛ばすので落ちない）は、書く道も窓が書く
    // （前は中身へ回した。効かないことは束の settingsBroken が言う）
    std::fs::write(share.join("access_permissions.json"), perm.to_string()).unwrap();
    std::fs::write(&cfg, json!({"master_share": {"dir": share}, "update": null}).to_string()).unwrap();
    lot.invalidate();
    let put = lot.handle_body_with("PUT", "/api/settings/update.source", "", br#"{"value": "C:/x"}"#, &down);
    assert_eq!(put.map(|r| r.0), Some(200), "段が null でも参照先の行は書く");
    assert!(lot.handle_body_with("GET", "/api/settings", "", b"", &down).is_some(), "まだ重ねる行が無ければ落ちない");
    let ps = json!({"schema": 1, "revision": 5, "rows": [{"id": 1, "項目": "update.source", "値": "C:/x", "rev": 1}]});
    std::fs::write(share.join("path_settings.json"), ps.to_string()).unwrap();
    // 版 3.112.0: 前の版も段が表でない項目を飛ばす（落ちない）。読む道は窓が答え、項目は値を言う
    let (st, v) = lot.handle_body_with("GET", "/api/settings", "", b"", &down).expect("重ねる行があっても窓が答える");
    let up = v["items"].as_array().unwrap().iter().find(|i| i["key"] == "update.source").cloned().unwrap();
    assert_eq!((st, up["value"].clone()), (200, json!("C:/x")), "{up}");
}

#[test]
fn big_integers_in_the_masters_do_not_stop_the_routes() {
    // 版 3.109.0（H3）: 共有のマスタ（参照先・データ元・実績の設備・設備マスタ・勤務体系）に i64・u64 に入らない整数が 1 つ入っても、
    // 窓は束を組み（前は節を broken〈window〉にして一覧・作業実績・ダッシュボード・勤務体系の道を 503 で断った）、LotDsp も答える
    // （前は lotdsp_inputs の split_file で 503「参照先」「設備マスタ」）。ほかに尋ねない。束の材料と答えに印の字（src/held.rs の
    // mark()）が字として漏れない（大きな整数の設備名は前の版と同じ str() の桁の字）
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-bigint-{}", std::process::id())));
    let share = work.join("share");
    for d in [work.join("local"), work.join("base"), share.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(work.join("local").join("instance_id"), "inst1").unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(
        &cfg,
        json!({"master_share": {"dir": share}, "lot_list": {"source": "/無い/q.sqlite3"},
               "lotdsp_import": {"url": "http://127.0.0.1:9/配った/", "api": {"enabled": false}}})
        .to_string(),
    )
    .unwrap();
    let login = crate::bundle::login_id();
    let perm = json!({"schema": 1, "revision": 1, "rows": [{"id": 1, "ログインID": login, "PC名": "", "権限区分": "開発者", "マスタ編集": "編集可", "rev": 1}]});
    std::fs::write(share.join("access_permissions.json"), perm.to_string()).unwrap();
    // 字で書く（json! は u64 を超える整数を持てない）
    let doc = |rows: &str| format!(r#"{{"schema": 1, "revision": 4, "rows": {rows}}}"#);
    let big = "100000000000000000000";
    let master: Value = serde_json::from_slice(&std::fs::read(program.join("data/equipment_master.json")).unwrap()).unwrap();
    let rows = master.get("rows").cloned().unwrap_or(master).to_string();
    let rows = format!(r#"{}, {{"id": 900, "設備名": 18446744073709551616, "n": {big}, "rev": 1}}]"#, rows.trim_end_matches(']'));
    std::fs::write(share.join("equipment_master.json"), doc(&rows)).unwrap();
    for (n, rows) in [
        (
            "path_settings",
            format!(r#"[{{"id": 1, "項目": "lotdsp_import.url", "値": "http://127.0.0.1:9/参照先/", "n": {big}, "rev": 1}}]"#),
        ),
        ("data_sources", format!(r#"[{{"id": 90, "キー": "big", "表示名": "big", "場所": "/big", "n": {big}, "rev": 1}}]"#)),
        (
            "work_log_files",
            format!(r#"[{{"id": 1, "キー": "w1", "設備名": "CAL", "ファイル名": "実績_CAL.sqlite3", "n": {big}, "rev": 1}}]"#),
        ),
        ("shift_patterns", format!(r#"[{{"id": 1, "名称": "交替", "区分": "[]", "n": {big}, "rev": 1}}]"#)),
        ("equipment_groups", "[]".to_string()),
        ("conversions", "[]".to_string()),
    ] {
        std::fs::write(share.join(format!("{n}.json")), doc(&rows)).unwrap();
    }
    let env = crate::bundle::Env { base: work.join("base"), program: program.clone(), local: work.join("local"), config: cfg, now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let asked = std::cell::Cell::new(0);
    let down = || -> Result<Value, String> {
        asked.set(asked.get() + 1);
        Err("中身（Python）が答えません".into())
    };
    let s = lot.settings_with(&down).expect("束は組める");
    assert_eq!(asked.get(), 0, "Python に尋ねない");
    assert!(s.broken.as_object().is_none_or(|m| m.values().all(|w| w["window"] != true)), "窓が組めない節が無い: {}", s.broken);
    fn held_at(v: &Value, at: &str) -> Vec<String> {
        match v {
            Value::Array(a) => a.iter().enumerate().flat_map(|(i, x)| held_at(x, &format!("{at}[{i}]"))).collect(),
            Value::Object(m) => m.iter().flat_map(|(k, x)| held_at(x, &format!("{at}.{k}"))).collect(),
            x if crate::held::is_held(x) => vec![at.to_string()],
            _ => vec![],
        }
    }
    // 印の字で持つのは、行をそのまま渡す所（勤務体系の行）の知らない鍵 n の大きな整数だけ（前の版も数のまま渡す）。設備名・データ元・
    // 実績の設備の名前など、束が字にする所は前の版と同じ str() の桁の字
    let held: Vec<String> = held_at(&s.lists, "lists").into_iter().filter(|p| !p.ends_with(".n")).collect();
    assert_eq!(held, Vec::<String>::new(), "束の材料の字に印の字が残らない");
    let no_settings = |what: &str, got: Option<(u16, Value)>| {
        let (st, v) = got.unwrap_or_else(|| panic!("{what}: 窓が答える"));
        assert_ne!(v["kind"], json!("settings"), "{what}: 503 で断らない: {st} {v}");
        let text = String::from_utf8(crate::held::reply_bytes(&v)).unwrap();
        assert!(!text.contains(crate::held::mark()), "{what}: 答えに印の字が出ない");
        (st, v)
    };
    no_settings("品質の一覧", lot.handle_with("GET", "/api/lotlist", "", &down));
    no_settings("作業実績", lot.handle_with("GET", "/api/worklog", "equip=CAL", &down));
    let (_, v) = no_settings("勤務体系", lot.handle_body_with("GET", "/api/masters/shifts", "", b"", &down));
    assert!(v.to_string().contains("交替"), "{v}");
    let panel = json!({"panel": {"id": "a", "x": 0, "y": 0, "w": 4, "h": 2, "visual": "number", "source": "work",
                                 "body": {"rows": [], "cols": [], "measures": [{"agg": "lots"}]}}});
    if let Some(got) = lot.handle_body_with("POST", "/api/dashboard/query", "", panel.to_string().as_bytes(), &down) {
        no_settings("ダッシュボード", Some(got));
    }
    let fixture = std::fs::read_to_string(program.join("tests/fixtures/lotdsp_progress_L7150C0.html")).unwrap();
    let body = json!({"html": fixture, "lot_no": "L7150C0"}).to_string();
    let (st, _) = no_settings("LotDsp", lot.handle_body_with("POST", "/api/lots/import-lotdsp", "", body.as_bytes(), &down));
    assert_eq!(st, 200);
    assert_eq!(asked.get(), 0, "Python に尋ねない");
}

#[test]
fn the_window_builds_what_it_used_to_hand_over() {
    // 版 3.112.0（段 ③ の最初）: 前の版で窓が束を中身に尋ねた 2 つの節（bundle_window: 結合の字の中の NaN・式が引く変換表の大きな整数）も
    // 窓が組む（ほかに尋ねる口は無い）。前の版も組めない形（間隔が inf）は理由つきで断り（window にしない）、理由はファイルと何行目か
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-window-{}", std::process::id())));
    let data = work.join("base").join("data");
    for d in [work.join("local"), data.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, json!({"lot_list": {"source": "/無い/q.sqlite3"}, "master_share": {}}).to_string()).unwrap();
    // 結合の字の中の NaN（窓の serde が読めない字。前の版は読む）: 窓も J で読んで組む（NaN の鍵は結合に使わない）
    std::fs::write(
        data.join("data_sources.json"),
        r#"[{"id": 1, "キー": "s1", "表示名": "x", "場所": "/x", "結合": "[{\"with\": \"lot\", \"on\": [[\"a\", \"b\"]], \"n\": NaN}]"}]"#,
    )
    .unwrap();
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg, now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let s = lot.settings().expect("束は組める");
    assert!(s.broken.as_object().is_none_or(|m| m.is_empty()), "{}", s.broken);
    let s1 = s.lists["sources"].as_array().unwrap().iter().find(|d| d["key"] == "s1").cloned().unwrap();
    assert_eq!(s1["joins"], json!([{"with": "lot", "how": "left", "on": [["a", "b"]], "cols": []}]), "{s1}");
    let (_, v) = lot.handle("GET", "/api/lotlist", "").unwrap();
    assert_ne!(v["kind"], "settings", "設定では断らない（品質データが無いことは言う）: {v}");
    // 式が引く変換表の大きな整数（10^20）: 束は桁のまま持ち（答えでは数）、式の conv は画面の JavaScript と同じ数の字で比べる
    std::fs::write(data.join("data_sources.json"), r#"[]"#).unwrap();
    std::fs::write(
        data.join("conversions.json"),
        r#"[{"id": "x", "名前": "隔てる行", "入力": "[]"}, {"id": 2, "名前": "大きな判定", "入力": "[{\"name\": \"a\"}]", "判定": "[{\"when\": {\"a\": [{\"op\": \"eq\", \"v\": [100000000000000000000]}]}, \"out\": \"大\"}]", "その他": "小"}]"#,
    )
    .unwrap();
    lot.invalidate();
    let s = lot.settings().expect("束は組める");
    assert!(s.broken.as_object().is_none_or(|m| m.is_empty()), "{}", s.broken);
    let t = lot.tables(&s);
    let run = |x: &str| {
        let f = crate::formula::Formula::compile("conv('大きな判定', [x])").unwrap();
        String::from_utf16_lossy(&crate::formula::text_of(&f.run(&|_| crate::formula::V::text(x), &t)))
    };
    assert_eq!(
        (run("100000000000000000000"), run("1e+20"), run("99999999999999999999")),
        ("大".to_string(), "小".to_string(), "小".to_string()),
        "画面の JavaScript と同じ: 判定の数は 1e20 の double の字「100000000000000000000」で、字の値と比べる"
    );
    // 前の版も組めない形（間隔が inf）は window にせず、ファイルと行を言って断る
    std::fs::write(data.join("conversions.json"), r#"[]"#).unwrap();
    std::fs::write(data.join("data_sources.json"), r#"[{"id": 1, "キー": "s1", "表示名": "x", "場所": "/x", "確かめる間隔": "inf"}]"#)
        .unwrap();
    lot.invalidate();
    let s = lot.settings().expect("束は組める");
    let w = &s.broken["sources"];
    assert!(w["window"].is_null() && w["why"].as_str().unwrap().contains("data_sources.json の 1 行目"), "{w}");
    // データ元の節を使う道だけが断る（版 3.112.0 の作った後の採点の割れ 4: 品質の一覧はデータ元の節を要らない）
    let (st, v) = lot.handle("GET", "/api/src/s1", "").unwrap();
    assert_eq!((st, v["kind"].clone()), (503, json!("settings")), "{v}");
    assert_eq!(v["error"].as_str().unwrap().matches("data_sources.json").count(), 1, "ファイルごとに 1 つ: {v}");
    let (_, v) = lot.handle("GET", "/api/lotlist", "").unwrap();
    assert_ne!(v["kind"], "settings", "品質の一覧は断らない: {v}");
}

#[test]
fn the_ui_state_forms_the_old_version_reads_are_read_and_written_by_the_window() {
    // 版 3.113.0（採点の指摘 3。前は画面の任せ〈中身が起きていれば中身が描く〉と、読めない控えを書き戻さない形を残した）: 控えの 4 形
    // （i64 に入らない版・字の大きな整数の版・対の無い代用字・入れ子 130 段）を窓が前の版と同じに読み（Python の json.loads の形）、画面を描き、
    // 書き込みは版を桁のまま +1・対の無い代用字を \udXXX の字のまま・ほかの名前を残して重ねる（前の版の重ね方も同じに直した）
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-uistate-{}", std::process::id())));
    let local = work.join("local");
    std::fs::create_dir_all(work.join("base").join("data")).unwrap();
    std::fs::create_dir_all(&local).unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, json!({"lot_list": {"source": "/無い/q.sqlite3"}, "master_share": {}}).to_string()).unwrap();
    let lot = Lot::new(local.join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(crate::bundle::Env {
        base: work.join("base"),
        program,
        local: local.clone(),
        config: cfg,
        now: None,
    }));
    let body = br#"{"changed": {"tpa.x": "1"}, "removed": []}"#;
    let deep = format!(r#"{{"rev": 3, "keys": {{"tpa.a": "1"}}, "x": {}{}}}"#, "[".repeat(130), "]".repeat(130));
    for (text, rev, a) in [
        (r#"{"rev": 99999999999999999999, "keys": {"tpa.a": "1"}}"#.to_string(), "100000000000000000000", r#""1""#),
        (r#"{"rev": "99999999999999999999", "keys": {}}"#.to_string(), "100000000000000000000", ""),
        (r#"{"rev": 3, "keys": {"tpa.a": "x\ud800y"}}"#.to_string(), "4", r#""x\ud800y""#),
        (deep, "4", r#""1""#),
    ] {
        let f = local.join("ui_state.json");
        std::fs::write(&f, &text).unwrap();
        assert!(lot.page(false).is_some(), "窓が描く: {text:.60}");
        let (st, got) = lot.handle_body("GET", "/api/ui-state", "", b"").expect("窓が答える");
        let reply = String::from_utf8(crate::held::reply_bytes(&got)).unwrap().replace(' ', "");
        assert_eq!(st, 200);
        assert!(reply.contains(&format!("\"rev\":{}", text[8..text.find(',').unwrap()].trim_matches('"'))), "{reply}");
        let (st, v) = lot.handle_body("POST", "/api/ui-state", "", body).expect("窓が書く");
        assert_eq!(
            (st, String::from_utf8(crate::held::reply_bytes(&v)).unwrap().replace(' ', "")),
            (200, format!("{{\"rev\":{rev}}}")),
            "{text:.60}"
        );
        let after = std::fs::read_to_string(&f).unwrap();
        assert!(after.contains(&format!("\"rev\": {rev}")) && after.contains("\"tpa.x\": \"1\""), "{after}");
        if !a.is_empty() {
            assert!(after.contains(&format!("\"tpa.a\": {a}")), "ほかの名前は残す: {after}");
        }
        assert!(!after.contains("\"x\""), "知らない鍵は書き戻さない（Python と同じ）");
    }
}

#[test]
fn a_seed_that_meets_another_pcs_lock_uses_the_copy_and_is_not_remembered() {
    // 版 3.112.0（採点の指摘 5。前は束を中身に尋ねた〈印 bundle_seed〉）: 共有にまだ無いマスタの最初の版を、ほかの PC が置いている途中
    // （生きた錠）なら、この PC の写し（master_cache）があれば写しで組む。写しも無い（入れたばかりの PC）節だけ組まず（seed・理由「共有の錠」）、
    // その束は覚えない（次の問い合わせでまき直す。錠が外れたら置いて組む）
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-seedlock-{}", std::process::id())));
    let (share, local) = (work.join("share"), work.join("local"));
    for d in [share.clone(), local.join("master_cache"), work.join("base")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(local.join("instance_id"), "inst-a").unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    // 置けなかった名前は見直す間（refresh_seconds）まき直さない（版 3.105.0）ので、試験は短くする
    std::fs::write(
        &cfg,
        json!({"lot_list": {"source": "/無い/q.sqlite3"}, "master_share": {"dir": share, "refresh_seconds": 0.2}}).to_string(),
    )
    .unwrap();
    // 写しは勤務体系だけ（ほかの節のマスタは写しも無い）
    let doc = |rows: Value| json!({"schema": 1, "revision": 2, "updated_at": "", "updated_by": {}, "rows": rows}).to_string();
    std::fs::write(local.join("master_cache").join("shift_patterns.json"), doc(json!([{"id": 1, "名称": "写しの直", "区分": "[]"}])))
        .unwrap();
    let now = crate::master_store::now_local();
    let lock = json!({"token": "other", "holder_pc": "PC-9", "holder_login": "u9", "holder_instance": "other:rs",
                      "acquired_at": crate::master_store::iso(now), "expires_at": crate::master_store::iso(now + chrono::Duration::seconds(60))});
    let lock_file = share.join(crate::master_store::LOCK_FILENAME);
    std::fs::write(&lock_file, lock.to_string()).unwrap();
    let env = crate::bundle::Env { base: work.join("base"), program, local: local.clone(), config: cfg, now: None };
    let lot = Lot::new(local.join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let s = lot.settings().expect("束は組める（Python に尋ねない）");
    assert!(s.broken.get("shifts").is_none(), "写しのある勤務体系は写しで組む: {}", s.broken);
    assert_eq!(s.lists["shifts"][0]["名称"], "写しの直");
    let w = &s.broken["work"];
    assert_eq!((w["seed"].clone(), w["file"].clone()), (json!(true), json!("work_log_files.json")), "{}", s.broken);
    assert!(w["why"].as_str().unwrap().contains("共有の錠"), "{w}");
    assert!(!share.join("work_log_files.json").exists(), "ほかの PC の錠の間は置かない");
    // 覚えない: 錠が外れた次の問い合わせで置いて組む
    std::fs::remove_file(&lock_file).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    let s2 = lot.settings().expect("束");
    assert!(s2.broken.as_object().is_none_or(|m| m.values().all(|w| w["seed"] != true)), "{}", s2.broken);
    assert!(share.join("work_log_files.json").exists(), "錠が外れたら最初の版を置く");
}

#[test]
fn the_window_answers_lotdsp_from_the_bundle() {
    // 版 3.98.0（作った後の採点の割れ 4）: LotDsp の道は本物の配線（Lot::handle_body → bundle.rs の lotdsp_inputs）で材料を読む。
    // 参照先で直した URL が効く（調べる道具の場所）・設備マスタで取込を絞る。設備マスタ・参照先が読めなければ 503 kind settings
    // （前は黙って空の設備マスタ・配った設定に戻り、「すべて設備マスタに無い設備です」と誤った理由で断った）
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-lotdsp-{}", std::process::id())));
    let share = work.join("share");
    for d in [work.join("local"), work.join("base"), share.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(work.join("local").join("instance_id"), "inst1").unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(
        &cfg,
        json!({"master_share": {"dir": share}, "lotdsp_import": {"url": "http://127.0.0.1:9/配った/", "api": {"enabled": false}}})
            .to_string(),
    )
    .unwrap();
    let login = crate::bundle::login_id();
    let perm = json!({"schema": 1, "revision": 1, "rows": [{"id": 1, "ログインID": login, "PC名": "", "権限区分": "開発者", "マスタ編集": "編集可", "rev": 1}]});
    std::fs::write(share.join("access_permissions.json"), perm.to_string()).unwrap();
    let doc = |rows: Value| json!({"schema": 1, "revision": 4, "rows": rows}).to_string();
    for n in ["data_sources", "work_log_files", "equipment_groups", "shift_patterns", "conversions"] {
        std::fs::write(share.join(format!("{n}.json")), doc(json!([]))).unwrap();
    }
    let master: Value = serde_json::from_slice(&std::fs::read(program.join("data/equipment_master.json")).unwrap()).unwrap();
    let rows = master.get("rows").cloned().unwrap_or(master);
    std::fs::write(share.join("equipment_master.json"), doc(rows)).unwrap();
    std::fs::write(
        share.join("path_settings.json"),
        doc(json!([{"id": 1, "項目": "lotdsp_import.url", "値": "http://127.0.0.1:9/参照先/", "rev": 1}])),
    )
    .unwrap();
    let env = crate::bundle::Env { base: work.join("base"), program: program.clone(), local: work.join("local"), config: cfg, now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    let fixture = std::fs::read_to_string(program.join("tests/fixtures/lotdsp_progress_L7150C0.html")).unwrap();
    let body = json!({"html": fixture, "lot_no": "L7150C0"}).to_string();
    let (st, v) = lot.handle_body_with("POST", "/api/lots/import-lotdsp", "", body.as_bytes(), &down).expect("窓が答える");
    assert_eq!(
        (st, v["lot"]["processes"].as_array().map(Vec::len)),
        (200, Some(10)),
        "{}",
        v.to_string().chars().take(300).collect::<String>()
    );
    // 参照先の URL が効く（API を使う設定にして、届かない場所の字に参照先の URL が出る）
    std::fs::write(
        share.join("path_settings.json"),
        doc(json!([{"id": 1, "項目": "lotdsp_import.url", "値": "http://127.0.0.1:9/参照先/", "rev": 1}])),
    )
    .unwrap();
    let cfg2 = work.join("config.json");
    std::fs::write(
        &cfg2,
        json!({"master_share": {"dir": share}, "lotdsp_import": {"url": "http://127.0.0.1:9/配った/", "api": {"timeout_seconds": 1}}})
            .to_string(),
    )
    .unwrap();
    let (st, v) = lot.handle_body_with("GET", "/api/lots/lotdsp-api/survey", "lot=L1", b"", &down).unwrap();
    assert_eq!((st, v["kind"].clone()), (502, json!("unreachable")), "{v}");
    assert!(v["error"].as_str().unwrap().contains("参照先/service/lotdsp"), "参照先で直した URL が効く: {v}");
    // 設備マスタ・参照先が読めない → 503 settings（理由の字つき）。共有のファイルが壊れているときは写しで続ける（前の版と同じ）ので、
    // 共有を使わない置き場（同梱の data/）で壊す。行が表でない形も（前の版も断った）
    let data = work.join("base").join("data");
    std::fs::create_dir_all(&data).unwrap();
    for n in ["equipment_master", "path_settings"] {
        std::fs::copy(program.join("data").join(format!("{n}.json")), data.join(format!("{n}.json"))).unwrap();
    }
    let cfg3 = work.join("config.json");
    std::fs::write(&cfg3, json!({"lotdsp_import": {"url": "http://127.0.0.1:9/配った/", "api": {"enabled": false}}}).to_string()).unwrap();
    for (name, bad, why) in [
        // 表でない行だけのマスタは、版 3.102.0 から前の版と同じく行を飛ばして読む（マスタの画面が badRows で知らせる）ので断らない
        ("equipment_master.json", "{bad", "設備マスタ"),
        ("path_settings.json", "{bad", "参照先"),
    ] {
        let keep = std::fs::read(data.join(name)).unwrap();
        std::fs::write(data.join(name), bad).unwrap();
        for (m, p, b) in [("POST", "/api/lots/import-lotdsp", body.as_str()), ("POST", "/api/lots/fetch-lotdsp-api", r#"{"lot_no": "L1"}"#)]
        {
            let (st, v) = lot.handle_body_with(m, p, "", b.as_bytes(), &down).unwrap();
            assert_eq!(
                (st, v),
                (503, json!({"error": format!("LotDsp の設定・設備マスタを読めません（{why}）。"), "kind": "settings"})),
                "{name} {bad} {p}"
            );
        }
        std::fs::write(data.join(name), keep).unwrap();
    }
    // 途中経過・中止は材料が要らない
    assert_eq!(lot.handle_body_with("GET", "/api/lots/fetch-lotdsp/status", "", b"", &down).unwrap().0, 200);
    // 版 3.113.0（採点の指摘 4）: /api/config の学びと API の状態の道は lotdsp::KeyMap の 1 か所で読み、同じ答え（学びの段・列の形が違っても。
    // 前は /api/config だけが bundle の写し〈lotdsp_status・km_key〉で読み、cols が null・並びで中身へ回した）
    for learned in [
        json!({"actual": {"list": "e", "cols": null}}),
        json!({"design": {"list": "e", "cols": ["a"]}, "lot": [1]}),
        json!({"lot": {"cols": {"lot_no": {"cands": ["n"], "seen": 2}}}}),
    ] {
        std::fs::write(work.join("local").join("lotdsp_api_map.json"), learned.to_string()).unwrap();
        let (st, c) = lot.handle_body_with("GET", "/api/config", "", b"", &down).expect("窓が答える");
        let (st2, a) = lot.handle_body_with("GET", "/api/lots/lotdsp-api/status", "", b"", &down).expect("窓が答える");
        assert_eq!((st, st2), (200, 200), "{learned}");
        assert_eq!(c["lotdsp_api"], a, "{learned}");
    }
}

#[test]
fn the_window_answers_the_place_and_settings_reads() {
    // 版 3.101.0: 置き場と設定の 8 本は窓が答える（本物の道: Lot::handle_body → place_route・fs_route・
    // settings_check_route・tabaccess_route。材料は窓の束の材料）。写して切り替えたら、次の答えは新しい置き場（この PC の覚えから束を組み直す）
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-place-{}", std::process::id())));
    let share = work.join("share");
    for d in [work.join("local"), work.join("base"), share.clone(), work.join("nas")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(work.join("local").join("instance_id"), "inst1").unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, json!({"master_share": {"dir": share, "refresh_seconds": 0}}).to_string()).unwrap();
    let login = crate::bundle::login_id();
    let perm = json!({"schema": 1, "revision": 1, "rows": [{"id": 1, "ログインID": login, "PC名": "", "権限区分": "開発者",
                                                       "マスタ編集": "編集可", "rev": 1}]});
    let doc = json!({"schema": 1, "revision": 4, "rows": []}).to_string();
    for n in crate::master_store::SHARED_ALWAYS.iter().chain(["equipment_master", "roll_master"].iter()) {
        std::fs::write(share.join(format!("{n}.json")), if *n == "access_permissions" { perm.to_string() } else { doc.clone() }).unwrap();
    }
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg.clone(), now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    let ask = |m: &str, p: &str, q: &str, b: &str| lot.handle_body_with(m, p, q, b.as_bytes(), &down);
    // 共有を見るのは 2 秒まで（master_place::SHARE_PROBE_SEC）。新しい置き場の最初の確かめ（全部のマスタを読んで写す）は、並んで流れる
    // 試験で混んだ CI の機械では 2 秒を超え、そのあいだは「確かめ中」（reachable null・写しで答える）が正しい答え（PR #102 の CI）。
    // 確かめ中は false（届かない）にならないことを見て、終わるまで 15 秒まで尋ね直す
    let end = std::time::Instant::now() + std::time::Duration::from_secs(15);
    let (st, v) = loop {
        let (st, v) = ask("GET", "/api/masters/status", "", "").expect("Python が起きていなくても窓が答える");
        if !v["reachable"].is_null() || std::time::Instant::now() > end {
            break (st, v);
        }
        assert_eq!(st, 200, "確かめ中も写しで答える: {v}");
        std::thread::sleep(std::time::Duration::from_millis(200));
    };
    assert_eq!(
        (st, v["mode"].clone(), v["reachable"].clone(), v["masters"]["tab_access"]["revision"].clone()),
        (200, json!("shared"), json!(true), json!(4)),
        "{v}"
    );
    let (st, v) = ask("GET", "/api/masters/place", "", "").unwrap();
    assert_eq!((st, v["canChange"].clone(), v["using"][0]["reachable"].clone()), (200, json!(true), json!(true)), "{v}");
    let body = json!({"parent": work.join("nas"), "name": "New"}).to_string();
    let (st, v) = ask("POST", "/api/masters/place/check", "", &body).unwrap();
    assert_eq!((st, v["mode"].clone(), v["files"].clone()), (200, json!("copy"), json!(18)), "{v}");
    let (st, v) = ask("POST", "/api/masters/place/move", "", &body).unwrap();
    assert_eq!((st, v["from"].clone()), (200, json!(share.to_string_lossy())), "{v}");
    let (_, v) = ask("GET", "/api/masters/status", "", "").unwrap();
    assert_eq!(v["dir"], json!(work.join("nas").join("New").to_string_lossy()), "切り替えた置き場で答える: {v}");
    assert!(share.join("_MOVED.json").exists(), "前の置き場に引っ越し先の印");
    let (st, v) = ask("POST", "/api/fs/browse", "", &json!({"path": *work}).to_string()).unwrap();
    assert_eq!((st, v["exists"].clone()), (200, json!(true)), "{v}");
    assert!(v["entries"].as_array().unwrap().iter().any(|e| e["name"] == "nas"));
    let (st, v) = ask("GET", "/api/fs/places", "", "").unwrap();
    assert_eq!((st, v["items"][0]["key"].clone(), v["items"][0]["reach"].clone()), (200, json!("master"), json!(true)), "{v}");
    let (st, v) = ask("POST", "/api/settings/check", "", r#"{"key": "work_log.pattern", "value": "実績_*.db"}"#).unwrap();
    assert_eq!((st, v["ok"].clone()), (200, json!(true)), "{v}");
    let (st, v) = ask("GET", "/api/masters/tabaccess", "", "").unwrap();
    assert_eq!((st, v["tabs"][0]["key"].clone(), v["canEdit"].clone()), (200, json!("dash"), json!(true)), "{v}");
}

#[test]
fn the_window_answers_update_and_release_place() {
    // 版 3.95.0: 更新の置き場（GET /api/update/settings）と配布の置き場の 3 本は窓が答える
    // （本物の道: Lot::handle_body → release_route。材料は窓の束の材料）。更新の係・配布の画面（main.rs）が読む update_settings も同じ答え。
    // 参照先を窓が書くと次の答えに効く・写す（裏の糸・進み具合・更新時刻）・忙しい・門番・前の版も読めない段
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-release-{}", std::process::id())));
    let share = work.join("share");
    for d in [work.join("local"), work.join("base"), share.clone(), work.join("new")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(work.join("local").join("instance_id"), "inst1").unwrap();
    let rel = work.join("rel").join("LotScope");
    std::fs::create_dir_all(rel.join("3.7.0")).unwrap();
    std::fs::write(rel.join("3.7.0").join("release.json"), "{}").unwrap();
    std::fs::write(rel.join("distribute.json"), "{\"version\": \"3.7.0\"}").unwrap();
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_650_000_000);
    std::fs::File::options().write(true).open(rel.join("distribute.json")).unwrap().set_modified(old).unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, json!({"master_share": {"dir": share}, "update": {"source": "C:/既定の置き場"}}).to_string()).unwrap();
    let login = crate::bundle::login_id();
    let perm = |role: &str| {
        json!({"schema": 1, "revision": 1, "rows": [{"id": 1, "ログインID": login, "PC名": "", "権限区分": role, "マスタ編集": "編集可", "rev": 1}]})
            .to_string()
    };
    std::fs::write(share.join("access_permissions.json"), perm("開発者")).unwrap();
    let doc = json!({"schema": 1, "revision": 4, "rows": []}).to_string();
    for n in ["path_settings", "data_sources", "work_log_files", "equipment_master", "equipment_groups", "shift_patterns", "conversions"] {
        std::fs::write(share.join(format!("{n}.json")), &doc).unwrap();
    }
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg.clone(), now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    let (st, v) = lot.handle_body_with("GET", "/api/update/settings", "", b"", &down).expect("Python が起きていなくても窓が答える");
    assert_eq!(
        (st, v["source"].clone(), v["masters"]["dir"].clone()),
        (200, json!("C:/既定の置き場"), json!(share.to_string_lossy())),
        "{v}"
    );
    assert_eq!(
        (v["who"]["login"].clone(), v["who"]["role"].clone(), v["who"]["canRelease"].clone()),
        (json!(login), json!("開発者"), json!(true))
    );
    assert_eq!(lot.update_settings(), Some(v), "更新の係・配布の画面が読む答えも同じ");
    // 参照先の更新の置き場を窓が書く → 次の答えに効く（「;」の候補は字のまま）
    let (st, _) = lot
        .handle_body_with("PUT", "/api/settings/update.source", "", r#"{"value": " \"D:/a\" ; E:/b ", "base_rev": 0}"#.as_bytes(), &down)
        .unwrap();
    assert_eq!(st, 200);
    assert_eq!(lot.update_settings().unwrap()["source"], "D:/a;E:/b");
    // 確かめる・写す（裏の糸）→ 進み具合 → 写した物は元の更新時刻
    let body = json!({"from": rel, "parent": work.join("new"), "name": "LotScope", "copy": true}).to_string();
    let (st, v) = lot.handle_body_with("POST", "/api/release/place/check", "", body.as_bytes(), &down).unwrap();
    assert_eq!((st, v["mode"].clone(), v["files"].clone()), (200, json!("copy"), json!(2)), "{v}");
    assert_eq!(lot.handle_body_with("GET", "/api/release/place/progress", "", b"", &down).unwrap().1, json!({"state": "idle"}));
    lot.release.hold(true);
    let (st, v) = lot.handle_body_with("POST", "/api/release/place/move", "", body.as_bytes(), &down).unwrap();
    assert_eq!((st, v["kind"].clone()), (409, json!("busy")), "写す係は 1 つ: {v}");
    lot.release.hold(false);
    let (st, v) = lot.handle_body_with("POST", "/api/release/place/move", "", body.as_bytes(), &down).unwrap();
    assert_eq!((st, v["started"].clone()), (200, json!(true)), "{v}");
    let end = Instant::now() + Duration::from_secs(30);
    let p = loop {
        let (_, p) = lot.handle_body_with("GET", "/api/release/place/progress", "", b"", &down).unwrap();
        if p["state"] != "running" || Instant::now() > end {
            break p;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!((p["state"].clone(), p["files"].clone(), p["totalFiles"].clone()), (json!("done"), json!(2), json!(2)), "{p}");
    let copied = work.join("new").join("LotScope").join("distribute.json");
    assert_eq!(std::fs::metadata(copied).unwrap().modified().unwrap(), old, "copy2 と同じく更新時刻を写す");
    assert!(!work.join("local").join("release_move.json").exists(), "写し終えたら写している印を消す");
    let (_, v) = lot.handle_body_with("POST", "/api/release/place/move", "", body.as_bytes(), &down).unwrap();
    assert_eq!((v["mode"].clone(), v["started"].clone()), (json!("switch"), json!(false)), "写した後は既に置き場: {v}");
    // 版 3.106.0: 名前が並びの本文は本文の門が欄の型で断る（前の版と同じ言葉）
    assert!(body_refused(lot.handle_body_with("POST", "/api/release/place/check", "", br#"{"name": ["a"], "parent": "x"}"#, &down)));
    // 門番: 版を置けない人は move を断る（確かめるは門番なし）。だれが（who）も canRelease が偽
    std::fs::write(share.join("access_permissions.json"), perm("一般ユーザー")).unwrap();
    let (st, v) = lot.handle_body_with("POST", "/api/release/place/move", "", body.as_bytes(), &down).unwrap();
    assert_eq!(
        (st, v),
        (
            403,
            json!({"error": "配布の置き場を変えられるのは、開発者・メンテナンス者だけです（この PC は「一般ユーザー」）。", "kind": "forbidden"})
        )
    );
    assert_eq!(lot.handle_body_with("POST", "/api/release/place/check", "", body.as_bytes(), &down).unwrap().0, 200);
    std::thread::sleep(Duration::from_millis(2100)); // me の覚え（2 秒）が切れるのを待つ
    assert_eq!(lot.update_settings().unwrap()["who"]["canRelease"], false);
    // 版 3.112.0: update の段が null は「置かない」の空・字（表でない）は置き場が決まらない（None: 更新の係は控えた置き場を残す。
    // 事例の表 appsettings_cases.json）・並びの置き場は前の版と同じ str()（repr）の字。どれもほかに尋ねない
    for (up, want) in [(json!("x"), None), (Value::Null, Some("")), (json!({"source": ["a"]}), Some("['a']"))] {
        std::fs::write(&cfg, json!({"master_share": {"dir": share}, "update": up}).to_string()).unwrap();
        std::fs::write(share.join("path_settings.json"), &doc).unwrap();
        assert_eq!(lot.update_settings().map(|v| v["source"].as_str().unwrap().to_string()), want.map(String::from), "{up}");
    }
    std::fs::write(&cfg, json!({"master_share": {"dir": share}, "update": {"source": 12}}).to_string()).unwrap();
    assert_eq!(lot.update_settings().unwrap()["source"], "12", "str(12)");
}

#[test]
fn the_window_writes_data_sources_and_rebuilds() {
    // 版 3.90.0: データ元の書く道は窓が答え（本物の道: Lot::handle_body → sources_write_route）、
    // 書いた直後の並び（GET /api/sources）と一覧の設定（束）は新しい行で組み直す。門番
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-srcw-{}", std::process::id())));
    let share = work.join("share");
    for d in [work.join("local"), work.join("base"), share.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(work.join("local").join("instance_id"), "inst1").unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, json!({"master_share": {"dir": share}, "sources": {"wip": {"source": "/w.sqlite3"}}}).to_string()).unwrap();
    let login = crate::bundle::login_id();
    let perm = json!({"schema": 1, "revision": 1, "rows": [{"id": 1, "ログインID": login, "PC名": "", "権限区分": "開発者", "rev": 1}]});
    std::fs::write(share.join("access_permissions.json"), perm.to_string()).unwrap();
    let doc = json!({"schema": 1, "revision": 4, "rows": []}).to_string();
    for n in ["path_settings", "data_sources", "work_log_files", "equipment_master", "equipment_groups", "shift_patterns", "conversions"] {
        std::fs::write(share.join(format!("{n}.json")), &doc).unwrap();
    }
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg, now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    let listed = |lot: &Lot| {
        let (_, v) = lot.sources_list().unwrap();
        v["items"].as_array().unwrap().iter().find(|d| d["key"] == "wip").unwrap()["listed"].clone()
    };
    assert_eq!(listed(&lot), json!(true));
    let _ = lot.settings_with(&down).unwrap(); // 束を覚えさせる（書いた後に捨てるかを見る）
    let (st, v) = lot
        .handle_body_with("POST", "/api/sources/wip/quick", "", r#"{"画面": "無", "表示名": "仕掛2", "base_rev": 0}"#.as_bytes(), &down)
        .unwrap();
    assert_eq!((st, v["row"]["画面"].clone()), (200, json!("無")), "{v}");
    assert_eq!(listed(&lot), json!(false), "書いた直後の並びに効く");
    let lists = lot.settings_with(&down).unwrap().lists;
    let wip = lists["sources"].as_array().unwrap().iter().find(|d| d["key"] == "wip").unwrap().clone();
    assert_eq!(wip["name"], json!("仕掛2"), "一覧の設定（束）も組み直す: {wip}");
    let (st, v) =
        lot.handle_body_with("POST", "/api/sources", "", r#"{"表示名": "足した", "場所": "/a.sqlite3"}"#.as_bytes(), &down).unwrap();
    assert_eq!(st, 201, "{v}");
    let key = v["row"]["キー"].as_str().unwrap().to_string();
    assert!(key.len() == 9 && key.starts_with('s'), "{key}");
    // 版 3.108.0: データ元に読めない行（版が字）があると、前の版は読みでは使い触れる書きだけを断る（隔てて見出しのタブを消さない）。
    // 版 3.113.0 から窓も同じに答える（前は道を中身へ回した）: 足すは通し、その行に触れる書きは理由つきで断る
    let ds = share.join("data_sources.json");
    let before = std::fs::read_to_string(&ds).unwrap();
    let mut d: Value = serde_json::from_str(&before).unwrap();
    d["rows"].as_array_mut().unwrap().push(json!({"id": 30, "キー": "rv", "表示名": "版が字", "場所": "/r.sqlite3", "rev": "abc"}));
    std::fs::write(&ds, d.to_string()).unwrap();
    lot.invalidate();
    let (st, _) =
        lot.handle_body_with("POST", "/api/sources", "", r#"{"表示名": "x", "場所": "/x.sqlite3"}"#.as_bytes(), &down).expect("窓が答える");
    assert_eq!(st, 201, "読めない行があっても足すは通す");
    let (st, v) = lot.handle_body_with("PUT", "/api/sources/rv", "", r#"{"備考": "x"}"#.as_bytes(), &down).expect("窓が答える");
    assert_eq!((st, v["kind"].clone()), (503, json!("master_unreadable")), "読めない行に触れる書きは断る: {v}");
    std::fs::write(&ds, &before).unwrap();
    lot.invalidate();
    assert!(
        lot.handle_body_with("PUT", &format!("/api/sources/{key}"), "", r#"{"備考": "直る"}"#.as_bytes(), &down).is_some(),
        "直せば窓が答える"
    );
    // 門番: 閲覧の人は書けない
    std::fs::write(share.join("access_permissions.json"), json!({"schema": 1, "revision": 2, "rows": [{"id": 1, "ログインID": login, "PC名": "", "権限区分": "一般ユーザー", "マスタ編集": "閲覧のみ", "rev": 1}]}).to_string()).unwrap();
    let (st, v) = lot.handle_body_with("DELETE", &format!("/api/sources/{key}"), "", b"", &down).unwrap();
    assert_eq!((st, v["kind"].clone()), (403, json!("forbidden")), "{v}");
}

#[test]
fn the_window_answers_the_sources_list() {
    // 版 3.87.0: データ元の並び（GET /api/sources）は窓が待たずに答える（見出しのタブを先に描く）。
    // スケジュールのカードは窓の係の状態から（下の版 3.96.0・3.102.0 の確かめ）。
    // まだ開いていない元も写しの様子を台帳から読み、窓が写した元は行の数も言う
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-srclist-{}", std::process::id())));
    let share = work.join("share");
    for d in [work.join("local"), work.join("base"), share.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    let wip = work.join("仕掛.sqlite3");
    let c = rusqlite::Connection::open(&wip).unwrap();
    c.execute_batch("CREATE TABLE 仕掛 (ﾛｯﾄ番号 TEXT); INSERT INTO 仕掛 VALUES ('A'), ('B'), ('C');").unwrap();
    drop(c);
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, json!({"master_share": {"dir": share}, "sources": {"wip": {"source": wip}}}).to_string()).unwrap();
    let doc = json!({"schema": 1, "revision": 4, "rows": []}).to_string();
    for n in ["path_settings", "data_sources", "work_log_files", "equipment_master", "equipment_groups", "shift_patterns", "conversions"] {
        std::fs::write(share.join(format!("{n}.json")), &doc).unwrap();
    }
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg, now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    // 周回の様子のファイル（窓のほかの係が置いた物）: 仕掛は今の元の様子として読む
    let srcs = work.join("local").join("db_cache").join("sources");
    std::fs::create_dir_all(&srcs).unwrap();
    std::fs::write(
        srcs.join("src_wip.state.json"),
        json!({"remote": wip, "at": 1.5, "unreachable": true, "reason": "届きません"}).to_string(),
    )
    .unwrap();
    let t0 = Instant::now();
    let (st, v) = lot.sources_list().expect("Python が起きていなくても窓が答える");
    assert!(t0.elapsed() < Duration::from_secs(2), "待たない: {:?}", t0.elapsed());
    let keys: Vec<&str> = v["items"].as_array().unwrap().iter().filter_map(|d| d["key"].as_str()).collect();
    assert_eq!((st, keys), (200, vec!["lot", "work", "wip", "sch"]));
    let sch = &v["items"][3];
    assert_eq!(
        (sch["mirror"].clone(), sch["equipCount"].clone(), sch["rows"].clone()),
        (Value::Null, json!(3), Value::Null),
        "既定の 3 設備"
    );
    let wipd = &v["items"][2];
    assert_eq!((wipd["mirror"]["mirrored"].clone(), wipd["rows"].clone()), (json!(false), Value::Null), "まだ写していない: {wipd}");
    assert_eq!(wipd["mirror"]["remote"], json!(wip.to_string_lossy()));
    assert_eq!(
        (wipd["mirror"]["unreachable"].clone(), wipd["mirror"]["reason"].clone(), wipd["mirror"]["checkedAt"].clone()),
        (json!(true), json!("届きません"), json!(1.5)),
        "受け身の係は周回の様子のファイルを読む"
    );
    // 品質の写しを中身が受け持つ設定（desktop.lotlist_engine = python）は、段 ④（版 3.118.0）から効かない: 窓が答える（利用者の決め）
    let conf =
        |engine: &str| json!({"master_share": {"dir": share}, "sources": {"wip": {"source": wip}}, "desktop": {"lotlist_engine": engine}});
    std::fs::write(work.join("config.json"), conf("python").to_string()).unwrap();
    lot.invalidate();
    let (_, v) = lot.sources_list().expect("engine = python が残っていても窓が答える");
    assert!(v["items"].as_array().is_some_and(|a| a.iter().all(|d| d.get("shellLists").is_none_or(|x| *x == json!(true)))), "{v}");
    std::fs::write(work.join("config.json"), conf("rust").to_string()).unwrap();
    lot.invalidate();
    // 品質の写しの係が最初の周回の途中でも待たない（届かない共有を指す係を動かしてから尋ねる）
    lot.warm_with(&down);
    let t1 = Instant::now();
    assert!(lot.sources_list().is_some());
    assert!(t1.elapsed() < Duration::from_secs(2), "周回の途中でも待たない: {:?}", t1.elapsed());
    assert!(v["roles"].is_array() && v["newConn"].as_array().is_some_and(|a| a.len() == 5) && v["revision"] == json!(4), "{v}");
    // スケジュールのカードは窓の係の状態から（版 3.96.0）。版 3.102.0 から中身に尋ねる口も無い（main.rs の schedule_card を外した）:
    // スケジュールの設定を組めない形でも中身に尋ねず、組めない理由を添える（前は中身が起きていなければ写しの様子が黙って消えた）
    let bad_sched = json!({"master_share": {"dir": share}, "sources": {"wip": {"source": wip}}, "schedule": {"auto_refresh_sec": "x"}});
    std::fs::write(work.join("config.json"), bad_sched.to_string()).unwrap();
    let (_, v) = lot.sources_list().unwrap();
    let sch = v["items"].as_array().unwrap().iter().find(|d| d["key"] == "sch").cloned().unwrap_or_default();
    assert!(sch["cardWhy"].as_str().is_some_and(|w| w.contains("取り直しの秒が数でない")), "{sch}");
    std::fs::write(work.join("config.json"), conf("rust").to_string()).unwrap();
    // 窓が写した元は行の数も言う
    let _ = lot.handle_with("GET", "/api/src/wip", "", &down);
    lot.lists.src.wait_first(&["wip".to_string()], Duration::from_secs(10));
    let (_, v) = lot.sources_list().unwrap();
    assert_eq!((v["items"][2]["mirror"]["mirrored"].clone(), v["items"][2]["rows"].clone()), (json!(true), json!(3)), "{}", v["items"][2]);
    // 共有にまだ設備マスタ・設備グループの最初の版が無い PC（自己診断の共有の exe の形）: 版 3.105.0 から窓が束を組むときに最初の版を置く
    // （前は種まきを待って、その節だけ組めなかった）。データ元の並びは窓が答える
    for n in ["equipment_master", "equipment_groups"] {
        std::fs::remove_file(share.join(format!("{n}.json"))).unwrap();
    }
    lot.invalidate();
    let own = lot.own_bundle().unwrap().unwrap();
    assert!(own["broken"]["dash"].is_null(), "設備マスタ・設備グループも置いて組む: {}", own["broken"]);
    assert!(share.join("equipment_master.json").exists() && share.join("equipment_groups.json").exists());
    assert_eq!(lot.sources_list().map(|(st, _)| st), Some(200), "データ元の並びは答える");
}

#[test]
fn the_window_answers_dashboards() {
    // 版 3.82.0: ダッシュボードの 5 本は窓が受ける（本物の道: Lot::handle_body → dashboards_route）。組み込みは焼いた表から、
    // 組み込みと同じ名前は中身に replaces。窓が前の版と同じに読めない形・まだ無い前の版の条件のマスタは 答えない（製品では 503）
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-dashboards-{}", std::process::id())));
    let (share, local) = (dir.join("share"), dir.join("local"));
    for d in [&share, &local, &dir.join("data")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(local.join("instance_id"), "inst1").unwrap();
    let doc = |rows: Value| json!({"schema": 1, "revision": 1, "rows": rows}).to_string();
    let perm = json!([{"id": 1, "ログインID": "boss", "PC名": "", "権限区分": "開発者", "rev": 1}]);
    std::fs::write(share.join("access_permissions.json"), doc(perm)).unwrap();
    std::fs::write(share.join("dashboards.json"), doc(json!([]))).unwrap();
    let conf = json!({"who": {"login": "boss", "pc": "PC-1", "pcSource": "", "key": "PC-1@boss"},
                      "place": {"shareDir": share, "shared": ["access_permissions", "tab_access", "dashboards", "dashboard_settings"],
                                "data": dir.join("data"), "defaults": dir.join("defaults"), "cache": local.join("master_cache"),
                                "presence": "", "lockTtl": 20.0}});
    let ask = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": conf.clone()}));
    let lot = Lot::new(dir.join("cache"));
    // 前の版の条件のマスタがまだ無い: 版 3.105.0 から窓も前の版と同じく読むときに最初の版を置いて答える（前は中身へ回した）
    let (st, v) = lot.handle_body_with("GET", "/api/dashboards", "", b"", &ask).expect("窓が受ける");
    let seeded: Value = serde_json::from_slice(&std::fs::read(share.join("dashboard_settings.json")).expect("最初の版を置く")).unwrap();
    assert_eq!((seeded["revision"].clone(), seeded["rows"].clone()), (json!(1), json!([])), "{seeded}");
    assert_eq!((st, v["items"][0]["id"].clone(), v["standardId"].clone()), (200, json!("b:standard"), json!("b:standard")), "{v}");
    let body = r#"{"name": "標準", "scope": "me", "body": {"rows": 8, "panels": []}}"#;
    let (st, v) = lot.handle_body_with("POST", "/api/dashboards", "", body.as_bytes(), &ask).unwrap();
    assert_eq!((st, v["body"]["replaces"].clone()), (201, json!("standard")), "組み込みと同じ名前は入れ替え: {v}");
    let (_, v) = lot.handle_body_with("GET", "/api/dashboards", "", b"", &ask).unwrap();
    assert_eq!((v["items"].as_array().map(Vec::len), v["items"][0]["replaces"].clone()), (Some(1), json!("b:standard")), "{v}");
    let (st, v) = lot.handle_body_with("PUT", "/api/dashboards-hidden", "", br#"{"scope": "me", "keys": ["standard"]}"#, &ask).unwrap();
    assert_eq!((st, v["keys"].clone()), (200, json!(["standard"])), "{v}");
    assert!(body_refused(lot.handle_body_with(
        "POST",
        "/api/dashboards",
        "",
        br#"{"name": "a", "scope": "me", "body": {"rows": NaN}}"#,
        &ask
    )));
    assert!(body_refused(lot.handle_body_with("PUT", "/api/dashboards-hidden", "", b"", &ask)), "本文が要る道の空");
    assert!(lot.handle_body_with("DELETE", "/api/dashboards/\u{ff11}", "", b"", &ask).is_some());
    assert_eq!(lot.handle_body_with("DELETE", "/api/dashboards/1", "rev=1", b"", &ask).unwrap(), (200, json!({"ok": true})));
}

#[test]
fn the_window_writes_equipment_and_rolls() {
    // 版 3.77.0: 設備・ロールの 8 本は窓が受ける（本物の道: Lot::handle_body → equip_route）。読むのは門番なし、書くのは門番を通し、
    // 書いたら一覧の設定を捨てる。窓が前の版と同じに読めない本文・行（整数の -0・並びの値・並びの項目の行）は 答えない（製品では 503）
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-equip-{}", std::process::id())));
    let (share, local) = (dir.join("share"), dir.join("local"));
    for d in [&share, &local, &dir.join("data")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(local.join("instance_id"), "inst1").unwrap();
    let perm = json!([{"id": 1, "ログインID": "boss", "PC名": "", "権限区分": "開発者", "rev": 1},
                      {"id": 2, "ログインID": "v1", "PC名": "", "権限区分": "一般ユーザー", "マスタ編集": "閲覧のみ", "rev": 1}]);
    let doc = |rows: Value| json!({"schema": 1, "revision": 1, "rows": rows}).to_string();
    std::fs::write(share.join("access_permissions.json"), doc(perm)).unwrap();
    std::fs::write(share.join("equipment_master.json"), doc(json!([{"id": 1, "設備名": "ANF", "巻出し方向": "下", "同一工程": "ANI*"}])))
        .unwrap();
    std::fs::write(share.join("roll_master.json"), doc(json!([]))).unwrap();
    let conf = |login: &str| {
        json!({"who": {"login": login, "pc": "PC-1", "pcSource": "", "key": format!("PC-1@{login}")},
               "place": {"shareDir": share, "shared": ["access_permissions", "tab_access", "equipment_master", "roll_master"],
                         "data": dir.join("data"), "defaults": dir.join("defaults"), "cache": local.join("master_cache"),
                         "presence": "", "lockTtl": 20.0}})
    };
    let (boss, v1) = (conf("boss"), conf("v1"));
    let asked = std::cell::Cell::new(0);
    let ask_boss = || {
        asked.set(asked.get() + 1);
        Ok(json!({"source": "", "lists": {"hidden": []}, "access": boss.clone()}))
    };
    let ask_v1 = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": v1.clone()}));
    let lot = Lot::new(dir.join("cache"));
    // ① 読む: 旧い列名は読み替え・版の無い行は 1
    let (st, v) = lot.handle_body_with("GET", "/api/masters/equipment", "", b"", &ask_boss).expect("窓が受ける");
    assert_eq!((st, v[0]["巻取方向"].clone(), v[0]["rev"].clone(), v[0].get("巻出し方向")), (200, json!("下"), json!(1), None), "{v}");
    // ② 足す: 確かめの言葉（同一工程の名前に当たる）・必須の null・足せる形。書いたら一覧の設定を尋ね直す
    let post = |b: Value| lot.handle_body_with("POST", "/api/masters/equipment", "", &serde_json::to_vec(&b).unwrap(), &ask_boss).unwrap();
    let (st, v) = post(json!({"設備名": "ani3"}));
    assert_eq!((st, v["kind"].as_str()), (400, Some("invalid")), "{v}");
    let (st, v) = post(json!({"設備名": null}));
    assert_eq!((st, v["error"].as_str()), (400, Some("設備名は必須です。")), "{v}");
    let before = asked.get();
    let (st, v) = post(json!({"設備名": " L-1 ", "巻取方向": 1.5}));
    assert_eq!((st, v["設備名"].as_str(), v["巻取方向"].as_str()), (201, Some("L-1"), Some("1.5")), "{v}");
    lot.handle_body_with("GET", "/api/masters/rolls", "", b"", &ask_boss).unwrap();
    assert_eq!(asked.get(), before + 1, "書いたら一覧の設定を尋ね直す");
    // ③ ロールを直す・消す（表でない本文の消す道は書かない）
    let (st, r) = lot.handle_body_with("POST", "/api/masters/rolls", "", r#"{"設備": "L-1", "本数": 4}"#.as_bytes(), &ask_boss).unwrap();
    assert_eq!((st, r["本数"].as_str()), (201, Some("4")), "{r}");
    assert!(
        body_refused(lot.handle_body_with("DELETE", "/api/masters/rolls/1", "rev=1", b"[1]", &ask_boss)),
        "表でない本文は門が断る（前は 500）"
    );
    let (st, v) = lot.handle_body_with("DELETE", "/api/masters/rolls/1", "rev=1", b"", &ask_boss).unwrap();
    assert_eq!((st, v["status"].as_str()), (200, Some("deleted")), "{v}");
    // ④ 閲覧のみは門番が断る（読むのはよい）
    let lot_v1 = Lot::new(dir.join("cache-v1"));
    assert_eq!(lot_v1.handle_body_with("GET", "/api/masters/rolls", "", b"", &ask_v1).unwrap().0, 200);
    let (st, v) = lot_v1.handle_body_with("POST", "/api/masters/rolls", "", r#"{"設備": "x"}"#.as_bytes(), &ask_v1).unwrap();
    assert_eq!((st, v["kind"].as_str()), (403, Some("forbidden")), "{v}");
    // ⑤ 答えない（製品では 503）: 並びの値・判定の材料が無い・百分率符号の道（整数の -0 は版 3.104.0 から門が 0 に書き直して窓が答える）
    let (st, v) =
        lot.handle_body_with("POST", "/api/masters/equipment", "", r#"{"設備名": "z", "検査計": -0}"#.as_bytes(), &ask_boss).unwrap();
    assert_eq!((st, v["検査計"].as_str()), (201, Some("0")), "{v}");
    // 版 3.106.0: 並びの本数は本文の門が欄の型で断る
    assert!(body_refused(lot.handle_body_with("POST", "/api/masters/rolls", "", r#"{"設備": "z", "本数": [1]}"#.as_bytes(), &ask_boss)));
    let ask_none = || Ok(json!({"source": "", "lists": {"hidden": []}}));
    assert!(Lot::new(dir.join("c3")).handle_body_with("GET", "/api/masters/equipment", "", b"", &ask_none).is_none());
    assert!(lot.handle_body_with("GET", "/api/masters/%65quipment", "", b"", &ask_boss).is_none());
    // ⑥ 置き場の行の名前の列が並びなら、版 3.107.0 から窓も前の版と同じ str() の字で一覧に出し（隔てない。作った後の採点の割れ 1）、消せる
    std::fs::write(share.join("roll_master.json"), doc(json!([{"id": 9, "設備": ["L-1"]}]))).unwrap();
    let (st, v) = lot.handle_body_with("GET", "/api/masters/rolls", "", b"", &ask_boss).expect("窓が答える");
    assert_eq!((st, v), (200, json!([{"id": 9, "rev": 1, "設備": "['L-1']"}])));
    let (st, v) = lot.handle_body_with("DELETE", "/api/masters/rolls/9", "", b"", &ask_boss).expect("窓が消す");
    assert_eq!((st, v["status"].as_str()), (200, Some("deleted")), "{v}");
    // ⑦ 版 3.108.0: id が字の読めない行を何行目かで消す道（要約と目印）。消した直後の一覧は新しく、一覧の設定も尋ね直す（割れ 5）
    let bad = json!({"id": "x", "設備名": "字の id"});
    std::fs::write(share.join("roll_master.json"), doc(json!([{"id": 1, "設備": "L-1", "rev": 1}, bad.clone()]))).unwrap();
    let (_, v) = lot.handle_body_with("GET", "/api/masters/rolls", "", b"", &ask_boss).unwrap();
    assert_eq!(v.as_array().map(Vec::len), Some(1), "読めない行は一覧に出さない: {v}");
    let q = format!(
        "summary={}&key={}",
        crate::row_check::summary("roll_master", &bad).replace(' ', "%20").replace('\'', "%27"),
        crate::row_check::row_key("roll_master", &bad)
    );
    let before = asked.get();
    let (st, v) = lot.handle_body_with("DELETE", "/api/masters/rows/roll_master/2", &q, b"", &ask_boss).expect("窓が消す");
    assert_eq!((st, v["why"].as_str()), (200, Some("id が数ではありません（'x'）")), "{v}");
    let (_, v) = lot.handle_body_with("GET", "/api/masters/rolls", "", b"", &ask_boss).unwrap();
    assert_eq!(v.as_array().map(Vec::len), Some(1), "{v}");
    assert!(!std::fs::read_to_string(share.join("roll_master.json")).unwrap().contains("字の id"), "ファイルからも消えた");
    assert_eq!(asked.get(), before + 1, "消したら一覧の設定を尋ね直す");
    let (st, _) = lot.handle_body_with("DELETE", "/api/masters/rows/roll_master/2", &q, b"", &ask_boss).unwrap();
    assert_eq!(st, 404, "もう無い行は消さない");
}

#[test]
fn the_window_answers_shift_masters() {
    // 版 3.75.0: 勤務体系の 4 本は窓が受ける（本物の道: Lot::handle_body → shifts_route）。読むのは門番なし、書くのは門番を通し、
    // 書いたら一覧の設定を捨てる。窓が前の版と同じに読めない形（字の id・大きすぎる表示順・NaN の区分・表の適用設備）は 答えない（製品では 503）
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-shifts-{}", std::process::id())));
    let (share, local) = (dir.join("share"), dir.join("local"));
    for d in [&share, &local, &dir.join("data")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(local.join("instance_id"), "inst1").unwrap();
    let perm = json!([{"id": 1, "ログインID": "boss", "PC名": "", "権限区分": "開発者", "rev": 1},
                      {"id": 2, "ログインID": "v1", "PC名": "", "権限区分": "一般ユーザー", "マスタ編集": "閲覧のみ", "rev": 1}]);
    let doc = |rows: Value| json!({"schema": 1, "revision": 1, "rows": rows}).to_string();
    std::fs::write(share.join("access_permissions.json"), doc(perm)).unwrap();
    std::fs::write(share.join("work_log_files.json"), doc(json!([{"id": 1, "キー": "a", "設備名": "CR1"}]))).unwrap();
    // 区分が字でない行（数）は区分なし（並び・表の区分の行は版 3.107.0 から隔てる）
    std::fs::write(share.join("shift_patterns.json"), doc(json!([{"id": 1, "名称": "古い", "区分": 5, "rev": 1}]))).unwrap();
    let conf = |login: &str| {
        json!({"who": {"login": login, "pc": "PC-1", "pcSource": "", "key": format!("PC-1@{login}")},
               "place": {"shareDir": share, "shared": ["access_permissions", "tab_access", "shift_patterns", "work_log_files"],
                         "data": dir.join("data"), "defaults": dir.join("defaults"), "cache": local.join("master_cache"),
                         "presence": "", "lockTtl": 20.0}})
    };
    let (boss, v1) = (conf("boss"), conf("v1"));
    let ask_boss = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": boss.clone()}));
    let ask_v1 = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": v1.clone()}));
    let lot = Lot::new(dir.join("cache"));
    // ① 読む: 区分が字でない行は区分なし（前の版と同じ）・選べる設備は作業実績の登録から
    let (st, v) = lot.handle_body_with("GET", "/api/masters/shifts", "", b"", &ask_boss).expect("窓が受ける");
    assert_eq!(
        (st, v["items"][0]["segments"].clone(), v["equipments"].clone(), v["canEdit"].clone()),
        (200, json!([]), json!(["CR1"]), json!(true)),
        "{v}"
    );
    // ② 足す: 窓が書き、一覧＋created
    let body = serde_json::to_vec(&json!({"name": "日勤", "segments": [{"name": "日勤", "start": "8:15", "end": "17:05"}]})).unwrap();
    let (st, v) = lot.handle_body_with("POST", "/api/masters/shifts", "", &body, &ask_boss).unwrap();
    assert_eq!((st, v["created"].clone(), v["items"].as_array().unwrap().len()), (201, json!(2), 2), "{v}");
    let d: Value = serde_json::from_slice(&std::fs::read(share.join("shift_patterns.json")).unwrap()).unwrap();
    assert_eq!(
        d["rows"][1]["区分"],
        json!(r#"[{"name":"日勤","start":"08:15","end":"17:05","dayOffset":null}]"#),
        "区分の字は json.dumps と同じ"
    );
    // ③ 閲覧のみは門番が断る（読むのはよい）
    let lot_v1 = Lot::new(dir.join("cache-v1")); // 一覧の設定（名乗り）は Lot が覚えるので、人ごとに別の Lot
    let (st, v) = lot_v1.handle_body_with("GET", "/api/masters/shifts", "", b"", &ask_v1).unwrap();
    assert_eq!((st, v["canEdit"].clone()), (200, json!(false)));
    let (st, _) = lot_v1.handle_body_with("DELETE", "/api/masters/shifts/2", "", b"", &ask_v1).unwrap();
    assert_eq!(st, 403);
    // ④ 窓が前の版と同じに読めない形は 答えない（製品では 503）（表の適用設備は版 3.106.0 から本文の門が欄の型で断る）
    assert!(
        body_refused(lot.handle_body_with("POST", "/api/masters/shifts", "", br#"{"name": "a", "equipment": {"a": 1}}"#, &ask_boss)),
        "表の適用設備"
    );
    assert!(
        body_refused(lot.handle_body_with("PUT", "/api/masters/shifts/2", "", br#"{"base_rev": NaN}"#, &ask_boss)),
        "NaN の本文は門が断る"
    );
    // 2 回目の採点で見つけた形: 区分の字の中の NaN（前の版は 400 で断る）・適用設備の大きな整数（前の版は桁のまま置く）
    let nan = br#"{"name": "s1", "segments": "[{\"name\":\"b\",\"start\":\"23:00\",\"end\":\"7:00\",\"dayOffset\":NaN}]"}"#;
    assert!(lot.handle_body_with("POST", "/api/masters/shifts", "", nan, &ask_boss).is_none(), "区分の字の NaN");
    let shift = |eq: &str| format!(r#"{{"name": "大", "equipment": {eq}, "segments": [{{"name": "a", "start": "7:00", "end": "8:00"}}]}}"#);
    for eq in [r#"[12345678901234567890]"#, r#"["CR1", 9223372036854775808]"#] {
        assert!(lot.handle_body_with("POST", "/api/masters/shifts", "", shift(eq).as_bytes(), &ask_boss).is_none(), "{eq}");
    }
    // 版 3.106.0: 適用設備（並びの欄）に数は本文の門が欄の型で断る（前の版と同じ言葉）
    assert!(body_refused(lot.handle_body_with("POST", "/api/masters/shifts", "", shift("99999999999999999999").as_bytes(), &ask_boss)));
    assert!(
        body_refused(lot.handle_body_with("DELETE", "/api/masters/shifts/2", "rev=1", b"[1]", &ask_boss)),
        "表でない本文は門が断る（前は 500）"
    );
    // 大きすぎる表示順も版 3.109.0 から窓が桁のまま答える（int(表示順)。前は中身へ回した）。字の id・NaN の区分の行は版 3.107.0 から
    // 窓も隔てて答える（skipped で知らせる）
    for (bad, order) in [
        (json!({"id": 9, "名称": "大", "表示順": "99999999999999999999"}), "99999999999999999999"),
        (json!({"id": 9, "名称": "数の大", "表示順": 99999999999999999999.0_f64}), "100000000000000000000"),
    ] {
        std::fs::write(share.join("shift_patterns.json"), doc(json!([bad.clone()]))).unwrap();
        let (st, v) = lot.handle_body_with("GET", "/api/masters/shifts", "", b"", &ask_boss).expect("窓が答える");
        let text = String::from_utf8(crate::held::reply_bytes(&v)).unwrap();
        assert!(st == 200 && text.contains(&format!("\"order\": {order}")), "{bad}: {text}");
    }
    for (bad, why, summary) in [
        (json!({"id": "x", "名称": "字の id"}), "id が数ではありません（'x'）", "id 'x'・名称 '字の id'"),
        (
            json!({"id": 9, "名称": "NaN", "区分": "[{\"name\":\"a\",\"start\":\"23:00\",\"end\":\"7:00\",\"dayOffset\":NaN}]"}),
            "「区分」に数でない値（NaN・Infinity）があります",
            "id 9・名称 'NaN'",
        ),
    ] {
        std::fs::write(share.join("shift_patterns.json"), doc(json!([bad.clone()]))).unwrap();
        let (st, v) = lot.handle_body_with("GET", "/api/masters/shifts", "", b"", &ask_boss).expect("窓が隔てて答える");
        // 行の目印（版 3.108.0。何行目かで消す道の確かめ。row_cases が事例の表で前の版と同じ字を見る）
        let key = crate::row_check::row_key("shift_patterns", &crate::held::parse(&bad.to_string()).unwrap());
        let mut want = json!({"row": 1, "why": why, "summary": summary, "key": key});
        if let Some(id) = bad["id"].as_i64() {
            want["id"] = json!(id);
        }
        assert_eq!((st, v["items"].clone(), v["skipped"].clone()), (200, json!([]), json!([want])), "{bad}");
    }
    assert!(lot.handle_body_with("GET", "/api/masters/%73hifts", "", b"", &ask_boss).is_none(), "百分率符号で書いた道は Python");
}

#[test]
fn the_window_writes_access_masters() {
    // 版 3.68.0（順 5 の 2 段目 b）: 権限のマスタを書く 4 本は窓が受ける（中身へ回さない）。門番を通し、窓の書く係で共有と写しを書き、
    // 書いたら権限の覚えを捨てる。判定の材料が無いときと、百分率符号で書いた道は 答えない（製品では 503）
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-awrite-{}", std::process::id())));
    let (share, local) = (dir.join("share"), dir.join("local"));
    for d in [&share, &local, &dir.join("data")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(local.join("instance_id"), "inst1").unwrap();
    let admin = json!({"id": 1, "ログインID": "boss", "PC名": "", "権限区分": "開発者", "rev": 1});
    let op = json!({"id": 2, "ログインID": "u1", "PC名": "", "権限区分": "一般ユーザー", "マスタ編集": "部分的編集可", "rev": 1});
    std::fs::write(share.join("access_permissions.json"), json!({"schema": 1, "revision": 1, "rows": [admin, op]}).to_string()).unwrap();
    let conf = |login: &str| {
        json!({"who": {"login": login, "pc": "PC-1", "pcSource": "", "key": format!("PC-1@{login}")},
               "place": {"shareDir": share, "shared": ["access_permissions", "tab_access"], "data": dir.join("data"),
                         "defaults": dir.join("defaults"), "cache": local.join("master_cache"), "presence": "", "lockTtl": 20.0}})
    };
    let boss = conf("boss");
    let ask_boss = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": boss.clone()}));
    let lot = Lot::new(dir.join("cache"));
    let before = lot.gate.me(&boss).unwrap();
    assert_eq!(before["rows"].as_array().unwrap().len(), 2);
    // ① 足す: 窓が答える（201）。共有と写しに入り、権限の覚えを捨てる（次の me に新しい行）
    let body = serde_json::to_vec(&json!({"ログインID": "n1", "権限区分": "メンテナンス者"})).unwrap();
    let (st, v) = lot.handle_body_with("POST", "/api/masters/access", "", &body, &ask_boss).expect("窓が受ける");
    assert_eq!((st, v["ログインID"].as_str()), (201, Some("n1")), "{v}");
    for f in [share.join("access_permissions.json"), local.join("master_cache/access_permissions.json")] {
        let d: Value = serde_json::from_slice(&std::fs::read(&f).unwrap()).unwrap();
        assert_eq!(d["rows"].as_array().unwrap().len(), 3, "{}", f.display());
        assert_eq!(d["revision"], json!(2));
    }
    assert_eq!(lot.gate.me(&boss).unwrap()["rows"].as_array().unwrap().len(), 3, "書いたら権限の覚えを捨てる");
    // ② タブの権限
    let body = serde_json::to_vec(&json!({"rules": {"work": ["設備作業者"]}})).unwrap();
    let (st, v) = lot.handle_body_with("PUT", "/api/masters/tabaccess", "", &body, &ask_boss).unwrap();
    assert_eq!((st, v["ok"].clone()), (200, json!(true)), "{v}");
    // ③ 消す・行の版
    let (st, _) = lot.handle_body_with("DELETE", "/api/masters/access/3", "rev=1", b"", &ask_boss).unwrap();
    assert_eq!(st, 200);
    // ④ 門番: 部分的編集可は管理のマスタを書けない（中身へ回さずに窓が断る）
    let u1 = conf("u1");
    let ask_u1 = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": u1.clone()}));
    let lot_u1 = Lot::new(dir.join("cache-u1"));
    let (st, v) = lot_u1.handle_body_with("PUT", "/api/masters/access/2", "", b"{}", &ask_u1).unwrap();
    assert_eq!((st, v["kind"].as_str()), (403, Some("forbidden")), "{v}");
    // ⑤ 判定の材料が無い（前の版の束）・百分率符号で書いた道・知らない道は 答えない（製品では 503）
    let ask_none = || Ok(json!({"source": "", "lists": {"hidden": []}}));
    assert!(Lot::new(dir.join("c3")).handle_body_with("POST", "/api/masters/access", "", b"{}", &ask_none).is_none());
    assert!(lot.handle_body_with("POST", "/api/masters/%61ccess", "", b"{}", &ask_boss).is_none());
    assert!(lot.handle_body_with("PUT", "/api/masters/access/x", "", b"{}", &ask_boss).is_none());
    // 読む 2 本（版 3.76.0。main.rs が Lot::access_read へ渡す）: 中身の版（心拍と同じ program の version.py）が分かり、
    // 中身が答えるときだけ窓の me から答える。handle_body は受けない（中身へ回す）
    assert!(lot.handle_body_with("GET", "/api/masters/access", "", b"", &ask_boss).is_none(), "handle_body は受けない");
    // 覚える長さは時計に頼らない（遅い CI で 2 秒を越えても「覚えている間」を確かめられる）
    let mut lot_v = Lot::new(dir.join("cache-v"));
    lot_v.gate = crate::access::Gate::with_ttl(std::time::Duration::from_secs(3600), std::time::Duration::from_secs(3600));
    assert!(lot_v.access_read_with("GET", "/api/access/me", &ask_boss).is_none(), "中身の版が分からなければ Python");
    lot_v.presence.set_version("3.76.0");
    // 版 3.111.0: 中身が止まっていても、窓が me を決められれば窓が答える（出さないタブを出さない）。access_read は
    // 中身の様子を受け取らない（main.rs）
    let (st, v) = lot_v.access_read_with("GET", "/api/masters/access", &ask_boss).expect("窓が答える");
    assert_eq!((st, v["items"].as_array().map(Vec::len), v["matchedId"].clone()), (200, Some(2), json!(1)), "{v}");
    assert_eq!(v["masterEditByRole"]["設備作業者"], json!(["非表示"]), "{v}");
    let (st, v) = lot_v.access_read_with("GET", "/api/access/me", &ask_boss).expect("窓が答える");
    assert_eq!(
        (st, v["loginId"].as_str(), v["version"].as_str(), v["role"].as_str()),
        (200, Some("boss"), Some("3.76.0"), Some("開発者")),
        "{v}"
    );
    // 窓が書いたら、次の読みに新しい行（覚えた me を捨てる）
    let body = serde_json::to_vec(&json!({"ログインID": "n2", "権限区分": "一般ユーザー"})).unwrap();
    assert_eq!(lot_v.handle_body_with("POST", "/api/masters/access", "", &body, &ask_boss).unwrap().0, 201);
    let n_rows = |l: &Lot| l.access_read_with("GET", "/api/masters/access", &ask_boss).unwrap().1["items"].as_array().map(Vec::len);
    let after_window = n_rows(&lot_v).unwrap();
    // 窓の外で書かれた（この窓は書いていない）: 覚えている 2 秒のあいだは前の行、after_write の後は読み直す
    let doc: Value = serde_json::from_slice(&std::fs::read(share.join("access_permissions.json")).unwrap()).unwrap();
    let mut doc2 = doc.clone();
    doc2["rows"].as_array_mut().unwrap().push(json!({"id": 99, "ログインID": "py", "PC名": "", "権限区分": "一般ユーザー", "rev": 1}));
    std::fs::write(share.join("access_permissions.json"), doc2.to_string()).unwrap();
    assert_eq!(n_rows(&lot_v), Some(after_window), "覚えている間は前の答え（Python も同じ覚えの me で答える）");
    lot_v.after_write("POST", "/api/masters/access", 201);
    assert_eq!(n_rows(&lot_v), Some(after_window + 1), "Python が書いた後は読み直す");
    std::fs::write(share.join("access_permissions.json"), doc.to_string()).unwrap();
    lot_v.after_write("DELETE", "/api/masters/access/99", 200);
    assert!(lot_v.access_read_with("POST", "/api/access/me", &ask_boss).is_none(), "読む道は GET だけ");
    assert!(lot_v.access_read_with("GET", "/api/access/me/", &ask_boss).is_none(), "ほかの字の道は Python");
    // 名乗りを読めない（me を決められない）・判定の材料が無いとき
    let ask_bad = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": {"place": boss["place"]}}));
    let lot_b = Lot::new(dir.join("cache-b"));
    lot_b.presence.set_version("3.76.0");
    // 版 3.118.0 の作った後の採点の割れ 1: me を決められない読む道は理由つきの 503（前の版も MasterUnreadable で断った）
    assert_eq!(lot_b.access_read_with("GET", "/api/access/me", &ask_bad).map(|r| r.0), Some(503));
    assert!(Lot::new(dir.join("cache-c")).access_read_with("GET", "/api/access/me", &ask_none).is_none());
    assert!(
        body_refused(lot.handle_body_with("POST", "/api/masters/access", "", r#"{"ログインID": "n", "x": NaN}"#.as_bytes(), &ask_boss)),
        "NaN の本文は門が断る"
    );
    assert!(body_refused(lot.handle_body_with(
        "POST",
        "/api/masters/access",
        "",
        r#"{"ログインID": "n", "x": 1e400}"#.as_bytes(),
        &ask_boss
    )));
    assert!(body_refused(lot.handle_body_with("POST", "/api/masters/access", "", br#"{"x": "\ud800"}"#, &ask_boss)), "片割れの代用字");
    assert!(
        body_refused(lot.handle_body_with("DELETE", "/api/masters/access/1", "rev=1", b"[1]", &ask_boss)),
        "表でない本文は門が断る（前は 500）"
    );
    // 版 3.107.0: タブの権限の行の版が読めない（字）なら、窓もタブの権限を書く道を断る（503。前は中身へ回した）
    let tabs_before = std::fs::read(share.join("tab_access.json")).ok();
    std::fs::write(share.join("tab_access.json"), json!({"rows": [{"id": 1, "タブ": "work", "出さない区分": "", "rev": "x"}]}).to_string())
        .unwrap();
    let body = serde_json::to_vec(&json!({"rules": {"dash": ["一般ユーザー"]}})).unwrap();
    let (st, v) = Lot::new(dir.join("cache-t")).handle_body_with("PUT", "/api/masters/tabaccess", "", &body, &ask_boss).expect("窓が断る");
    assert_eq!((st, v["kind"].as_str()), (503, Some("master_unreadable")), "読めない版のタブの権限の行: {v}");
    match tabs_before {
        Some(b) => std::fs::write(share.join("tab_access.json"), b).unwrap(),
        None => std::fs::remove_file(share.join("tab_access.json")).unwrap(),
    }
    // 数学の太字の 5（𝟓）は前の版の int() も 5 と読む: 版 3.75.0 から窓も同じ表で読んで答える（前は窓の表に無く中身へ回した）
    assert!(
        lot.handle_body_with("DELETE", "/api/masters/access/1", "rev=%F0%9D%9F%93", b"", &ask_boss).is_some(),
        "Python と同じく版の番号 5 と読んで窓が答える"
    );
    assert!(
        lot.handle_body_with("DELETE", "/api/masters/access/1", "rev=%C2%B2", b"", &ask_boss).is_some(),
        "10 進でない数の字（²）: Python の int() は ValueError で版を確かめない。版 3.104.0 から窓も同じ（前は Python に任せた）"
    );
}

#[test]
fn the_real_paths_use_the_shell_me_for_tabs_and_shifts() {
    // 版 3.65.1（順 5 の 1 段目 b）: 窓が答える本物の道（一覧 handle・ダッシュボード handle_body）が、出さないタブと勤務体系を直せるかを
    // 材料に入っていた値でなく窓の me から決める（lists_of を通る）。材料の値はわざと逆にしておく
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-access-{}", std::process::id())));
    let (folder, share, pres) = (dir.join("実績"), dir.join("share"), dir.join("presence"));
    for d in [&folder, &share, &pres] {
        std::fs::create_dir_all(d).unwrap();
    }
    let c = rusqlite::Connection::open(folder.join("実績_A.sqlite3")).unwrap();
    c.execute_batch("CREATE TABLE 実績 (ロット番号 TEXT, 作業日 TEXT); INSERT INTO 実績 VALUES ('L1', '2026-11-04');").unwrap();
    drop(c);
    let perms = |rows: Value| std::fs::write(share.join("access_permissions.json"), json!({"rows": rows}).to_string()).unwrap();
    std::fs::write(share.join("tab_access.json"), json!({"rows": [{"タブ": "work", "出さない区分": "設備作業者"}]}).to_string()).unwrap();
    let lists = json!({"hidden": [], "sources": [], "shifts": [], "dash": {"now": "2026-11-04 10:00:00"},
        "work": {"folder": folder.display().to_string(), "pattern": "実績_*.sqlite3", "table": "", "refresh_seconds": 60, "stale_hours": 36,
                 "page_size": 500, "canEditShifts": false, "rows": [{"キー": "a", "設備名": "A", "ファイル名": "実績_A.sqlite3", "ファイルID": "", "表示": "有", "表": ""}]}});
    let access = json!({"who": {"login": "u1", "pc": "PC-1", "pcSource": "", "key": "PC-1@u1"},
        "place": {"shareDir": share, "shared": ["access_permissions", "tab_access"], "data": dir.join("data"),
                  "defaults": dir.join("defaults"), "cache": dir.join("mcache"), "presence": pres}});
    let ask = || Ok(json!({"source": "", "lists": lists.clone(), "access": access.clone()}));
    let mut lot = Lot::new(dir.join("cache"));
    lot.lists.list_ttl = Duration::ZERO;
    let admin = json!({"id": 9, "ログインID": "boss", "PC名": "", "権限区分": "開発者"});
    let work = |lot: &Lot| lot.handle_with("GET", "/api/worklog", "equip=a&work=1", &ask).unwrap();
    let shifts = |v: &Value| v["work"]["canEditShifts"].clone();
    let renew = |lot: &Lot| lot.after_write("PUT", "/api/masters/access/1", 200); // 権限を書いた後と同じく覚えを捨てる
                                                                                  // ① 設備作業者: 区分の決まりで実績を出さない（材料の hidden は空なのに、窓が断る）。ダッシュボードの実績のパネルも
    perms(json!([admin, {"id": 1, "ログインID": "u1", "PC名": "", "権限区分": "設備作業者"}]));
    let (st, v) = work(&lot);
    assert_eq!((st, v["kind"].as_str()), (403, Some("forbidden")), "一覧は窓の me の出さないタブで断る: {v}");
    let body = serde_json::to_vec(&json!({"panel": {"id": "p", "visual": "kpi", "source": "work", "equips": ["a"]}})).unwrap();
    let (st, v) = lot.handle_body_with("POST", "/api/dashboard/query", "", &body, &ask).unwrap();
    assert_eq!(st, 403, "ダッシュボードのパネルも窓の me の出さないタブで断る: {v}");
    // ② メンテナンス者（現場のマスタを書ける）: 実績を出し、勤務体系を直せる（材料の値は false）
    perms(json!([admin, {"id": 1, "ログインID": "u1", "PC名": "", "権限区分": "メンテナンス者"}]));
    renew(&lot);
    let (st, v) = work(&lot);
    assert_eq!((st, shifts(&v)), (200, json!(true)), "勤務体系は現場のマスタ（部分的編集可でも書ける）: {v}");
    // ③ 部分的編集可: 勤務体系（現場のマスタ）は直せる。管理のマスタと取り違えると false になる
    perms(json!([admin, {"id": 1, "ログインID": "u1", "PC名": "", "権限区分": "一般ユーザー", "マスタ編集": "部分的編集可"}]));
    renew(&lot);
    assert_eq!(shifts(&work(&lot).1), json!(true), "部分的編集可でも勤務体系は直せる");
    // ④ 閲覧のみ: 直せない
    perms(json!([admin, {"id": 1, "ログインID": "u1", "PC名": "", "権限区分": "一般ユーザー", "マスタ編集": "閲覧のみ"}]));
    renew(&lot);
    assert_eq!(shifts(&work(&lot).1), json!(false), "閲覧のみは直せない");
    // ⑥ 設備作業者でマスタ編集が空: 保存した段は既定の「編集可」でも、効く段は区分の上限で「非表示」＝直せない
    //   （実績のタブは出すように区分の決まりを外しておく）
    std::fs::write(share.join("tab_access.json"), json!({"rows": []}).to_string()).unwrap();
    perms(json!([admin, {"id": 1, "ログインID": "u1", "PC名": "", "権限区分": "設備作業者", "マスタ編集": ""}]));
    renew(&lot);
    let (st, v) = work(&lot);
    assert_eq!((st, shifts(&v)), (200, json!(false)), "効く段（区分の上限を掛けた後）で決める: {v}");
    // ⑤ 切断されている: 編集可でも直せない（ボタンを出さない）
    perms(json!([admin, {"id": 1, "ログインID": "u1", "PC名": "", "権限区分": "メンテナンス者"}]));
    let at = chrono::Local::now().naive_local().format("%Y-%m-%dT%H:%M:%S").to_string();
    std::fs::write(pres.join("PC-1@u1.revoke.json"), json!({"by": "boss", "at": at}).to_string()).unwrap();
    let lot2 = {
        let mut l = Lot::new(dir.join("cache2"));
        l.lists.list_ttl = Duration::ZERO;
        l
    };
    assert_eq!(shifts(&work(&lot2).1), json!(false), "切断されている間は直せない");
    // ⑦ 窓が me を決められない（権限の表も写しも読めない）: 版 3.118.0 の作った後の採点の割れ 1 から、3.117.3 と同じく窓が答え続ける
    //   （出さないタブ無し・勤務体系は直せない。前は None で中身へ回し、製品では 503 になった）。書く道と、前の版も断った読む道は理由つきの 503
    std::fs::write(share.join("access_permissions.json"), "{").unwrap();
    std::fs::create_dir_all(dir.join("mcache")).unwrap();
    std::fs::write(dir.join("mcache").join("access_permissions.json"), "[").unwrap();
    let lot3 = Lot::new(dir.join("cache3"));
    let (st, v) = lot3.handle_with("GET", "/api/worklog", "equip=a&work=1", &ask).expect("一覧は窓が答え続ける");
    assert_eq!((st, shifts(&v)), (200, json!(false)), "出さないタブ無し・勤務体系は直せない: {v}");
    let (st, v) = lot3.handle_body_with("POST", "/api/dashboard/query", "", &body, &ask).expect("ダッシュボードも窓が答え続ける");
    assert_eq!(st, 200, "{v}");
    let (st, v) = lot3.handle_body_with("GET", "/api/masters/shifts", "", b"", &ask).expect("勤務体系の一覧も窓");
    assert_eq!((st, v["canEdit"].clone()), (200, json!(false)), "{v}");
    let (st, v) = lot3.handle_body_with("POST", "/api/masters/shifts", "", "{\"名称\": \"x\"}".as_bytes(), &ask).expect("書く道は窓が断る");
    assert_eq!((st, v["kind"].as_str()), (503, Some("master_unreadable")), "{v}");
    assert!(
        v["error"].as_str().unwrap().contains("この PC の写しの access_permissions.json が読めません（"),
        "Python と同じ言葉でどのファイルかを言う: {v}"
    );
    lot3.presence.set_version("3.118.0");
    for path in ["/api/access/me", "/api/masters/access"] {
        let (st, v) = lot3.access_read_with("GET", path, &ask).expect("権限の読む道は窓が断る");
        assert_eq!((st, v["kind"].as_str()), (503, Some("master_unreadable")), "{path}: {v}");
    }
    // データの時刻・再読込は出さないタブを見ないので、窓が答え続ける（中身に回すと同じ台帳に写しの係が 2 つ動く）
    assert_eq!(lot3.handle_with("GET", "/api/lotlist/source", "", &ask).map(|r| r.0), Some(200), "品質のデータの時刻は窓");
    assert_eq!(lot3.handle_with("POST", "/api/lotlist/refresh", "", &ask).map(|r| r.0), Some(200), "品質の再読込は窓");
    assert!(lot3.handle_with("GET", "/api/worklog/source", "equip=a", &ask).is_some(), "作業実績のデータの時刻は窓");
}

#[test]
fn the_window_answers_dashboard_progress() {
    // 版 3.97.0: パネルの問い合わせに印（ask）を付けると、窓が段を覚え、GET /api/dashboard/progress で答える。
    // 前回の時間は同じ組みを数えた時だけ覚える（控えに当たった時は覚え直さない）・窓が答えない形は「python」と経過だけ
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-progress-{}", std::process::id())));
    let folder = dir.join("実績");
    std::fs::create_dir_all(&folder).unwrap();
    let mut rows = vec![];
    for e in ["A", "B", "C"] {
        let c = rusqlite::Connection::open(folder.join(format!("実績_{e}.sqlite3"))).unwrap();
        c.execute_batch("CREATE TABLE 実績 (ロット番号 TEXT, 作業日 TEXT); INSERT INTO 実績 VALUES ('L1', '2026-11-04');").unwrap();
        rows.push(json!({"キー": e.to_lowercase(), "設備名": e, "ファイル名": format!("実績_{e}.sqlite3"), "ファイルID": "", "表示": "有", "表": ""}));
    }
    let lists = json!({"hidden": [], "sources": [], "shifts": [], "dash": {"now": "2026-11-04 10:00:00"},
        "work": {"folder": folder.display().to_string(), "pattern": "実績_*.sqlite3", "table": "", "refresh_seconds": 60, "stale_hours": 36,
                 "page_size": 500, "canEditShifts": false, "rows": rows}});
    let ask = || Ok(json!({"source": "", "lists": lists.clone()}));
    let lot = Lot::new(dir.join("cache"));
    let body = serde_json::to_vec(&json!({"panel": {"id": "p", "visual": "kpi", "source": "work"}})).unwrap();
    let progress = |q: &str| lot.handle_body_with("GET", "/api/dashboard/progress", q, b"", &ask).unwrap();
    let (st, v) = lot.handle_body_with("POST", "/api/dashboard/query", "ask=p-1", &body, &ask).unwrap();
    assert_eq!(st, 200, "{v}");
    let (st, p) = progress("ask=p-1");
    let e = &p["asks"]["p-1"];
    assert_eq!((st, e["done"].as_bool(), e["stage"].as_str()), (200, Some(true), Some("count")), "{p}");
    assert!(e["prevMs"].is_null(), "初回は前回が無い: {e}");
    // 同じ組みを数え直す（控えを捨てる）: 前回の時間を持つ
    lot.forget_dashboard();
    lot.handle_body_with("POST", "/api/dashboard/query", "ask=p-2", &body, &ask).unwrap();
    let prev = progress("ask=p-2").1["asks"]["p-2"]["prevMs"].as_u64();
    assert!(prev.is_some(), "数えた時間を前回として持つ");
    // 控えに当たった問い合わせは前回を覚え直さない（前回は数えた時の時間のまま）
    lot.handle_body_with("POST", "/api/dashboard/query", "ask=p-3", &body, &ask).unwrap();
    lot.handle_body_with("POST", "/api/dashboard/query", "ask=p-4", &body, &ask).unwrap();
    assert_eq!(progress("ask=p-4").1["asks"]["p-4"]["prevMs"].as_u64(), progress("ask=p-3").1["asks"]["p-3"]["prevMs"].as_u64());
    // 印の無い問い合わせ・知らない印は記録しない／答えない
    lot.handle_body_with("POST", "/api/dashboard/query", "", &body, &ask).unwrap();
    assert_eq!(progress("ask=zz,p-1").1["asks"].as_object().unwrap().len(), 1);
    // 窓が答えない形は答えず、段は済みにする（版 3.119.0。前は中身へ回して経過を数え続けた）
    let old = || Ok(json!({"source": "", "lists": {"hidden": []}}));
    let lot2 = Lot::new(dir.join("cache2")); // ダッシュボードの材料（lists.dash）の無い設定
    assert!(lot2.handle_body_with("POST", "/api/dashboard/query", "ask=p-6", &body, &old).is_none());
    assert_eq!(lot2.handle_body_with("GET", "/api/dashboard/progress", "ask=p-6", b"", &old).unwrap().1["asks"]["p-6"]["done"], true);
}

#[test]
fn the_window_answers_the_builder_reads() {
    // 版 3.99.0: 組む所の札（すべての設備）を窓が答え、合わせた本当の種類・値の無い設備を数えない数・13 台目からの列を出す。
    // 印（ask）を付けると読んだ設備 n/m を待ちの段に載せる。窓が答えない形は答えない（段は済み）
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-builder-{}", std::process::id())));
    let folder = dir.join("実績");
    std::fs::create_dir_all(&folder).unwrap();
    let mut rows = vec![];
    for i in 0..14 {
        let e = format!("E{i:02}");
        let c = rusqlite::Connection::open(folder.join(format!("実績_{e}.sqlite3"))).unwrap();
        let extra = if i == 13 { ", 最後だけ TEXT" } else { "" };
        c.execute_batch(&format!("CREATE TABLE 実績 (ロット番号 TEXT, 速度 TEXT{extra});")).unwrap();
        let v = if i == 3 { "NULL".to_string() } else { format!("'{}'", 100 + i) };
        let last = if i == 13 { ", 'z'" } else { "" };
        c.execute_batch(&format!("INSERT INTO 実績 VALUES ('L{i}', {v}{last}); INSERT INTO 実績 VALUES ('共通', {v}{last});")).unwrap();
        rows.push(json!({"キー": e.to_lowercase(), "設備名": e, "ファイル名": format!("実績_{e}.sqlite3"), "ファイルID": "", "表示": "有", "表": "", "並び": i.to_string()}));
    }
    let lists = json!({"hidden": [], "sources": [{"key": "work", "name": "実績"}], "shifts": [], "dash": {"now": "2026-11-04 10:00:00"},
        "work": {"folder": folder.display().to_string(), "pattern": "実績_*.sqlite3", "table": "", "refresh_seconds": 60, "stale_hours": 36,
                 "page_size": 500, "canEditShifts": false, "rows": rows}});
    let ask = || Ok(json!({"source": "", "lists": lists.clone()}));
    let lot = Lot::new(dir.join("cache"));
    let (st, v) = lot.handle_body_with("GET", "/api/dashboard/fields", "source=work&ask=f-1", b"", &ask).expect("窓が答える");
    assert_eq!(st, 200, "{v}");
    let f = |c: &str| v["fields"].as_array().unwrap().iter().find(|x| x["column"] == c).cloned().unwrap_or(Value::Null);
    assert_eq!(f("ロット番号")["kinds"], json!(15), "14 台を合わせた本当の種類（L0〜L13 と 共通）: {v}");
    assert_eq!(
        (f("速度")["numeric"].clone(), f("速度")["kinds"].clone()),
        (json!(true), json!(14)),
        "値の無い E03 は数えない（13 種類＋空欄）"
    );
    assert_eq!(f("最後だけ")["kinds"], json!(1), "14 台目にだけある列も出る");
    let p = lot.handle_body_with("GET", "/api/dashboard/progress", "ask=f-1", b"", &ask).unwrap().1;
    assert_eq!((p["asks"]["f-1"]["stage"].as_str(), p["asks"]["f-1"]["of"].as_u64()), (Some("read"), Some(14)), "{p}");
    // 2 回目は合わせた答えを覚えている（同じ答え）
    assert_eq!(lot.handle_body_with("GET", "/api/dashboard/fields", "source=work", b"", &ask).unwrap().1, v);
    // 版 3.115.0 から本文の門が断る（前は中身へ回した）
    assert_eq!(lot.handle_body_with("POST", "/api/dashboard/fields", "", b"[1]", &ask).unwrap().0, 400, "表でない本文");
    assert_eq!(lot.handle_body_with("POST", "/api/sources/check", "", br#"{"place": ["x"]}"#, &ask).unwrap().0, 400, "字でない場所");
    // 確かめるは材料の要らない道（束が無くても答える）
    let (st, c) = lot.handle_body_with("POST", "/api/sources/check", "", br#"{"place": ""}"#, &ask).unwrap();
    assert_eq!((st, c["ok"].as_bool()), (200, Some(false)));
}

#[test]
fn nocache_counts_the_same_panel_again_for_panels_boards_and_operations() {
    // 版 3.118.3 の first_fixes 3: 遅くする口（src/slow.rs）の nocache は、同じ本文の 2 回目も控えに当たらず数え直す
    // （パネル・合わせた表〈まとまりごとに同じ控えを通る〉・稼働のガントの 3 形）。口が無ければ 2 回目は控えから（待たない）
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-nocache-{}", std::process::id())));
    let folder = dir.join("実績");
    std::fs::create_dir_all(&folder).unwrap();
    let names = ["SLOWNA", "SLOWNB"];
    let mut rows = vec![];
    for e in names {
        let c = rusqlite::Connection::open(folder.join(format!("実績_{e}.sqlite3"))).unwrap();
        c.execute_batch(
            "CREATE TABLE 実績 (ロット番号 TEXT, 作業日 TEXT, 作業開始日時 TEXT, 作業終了日時 TEXT);
             INSERT INTO 実績 VALUES ('L1', '2026-11-03', '2026-11-03 08:00:00', '2026-11-03 09:30:00');
             INSERT INTO 実績 VALUES ('L2', '2026-11-04', '2026-11-04 08:00:00', '2026-11-04 09:00:00');",
        )
        .unwrap();
        rows.push(json!({"キー": e.to_lowercase(), "設備名": e, "ファイル名": format!("実績_{e}.sqlite3"), "ファイルID": "", "表示": "有", "表": ""}));
    }
    let lists = json!({"hidden": [], "sources": [], "shifts": [], "dash": {"now": "2026-11-04 10:00:00"},
        "work": {"folder": folder.display().to_string(), "pattern": "実績_*.sqlite3", "table": "", "refresh_seconds": 60, "stale_hours": 36,
                 "page_size": 500, "canEditShifts": false, "rows": rows}});
    let ask = || Ok(json!({"source": "", "lists": lists.clone()}));
    let lot = Lot::new(dir.join("cache"));
    let m = json!({"agg": "lots"});
    let panels = [
        ("パネル", json!({"id": "k", "visual": "kpi", "source": "work", "body": {"rows": [], "cols": [], "measures": [m], "grand": true}})),
        (
            "合わせた表",
            json!({"id": "b", "visual": "board", "rows": {"column": "@equip", "part": ""},
            "groups": [{"source": "work", "cols": [], "measure": m}, {"source": "work", "cols": [], "measure": {"agg": "rows"}}]}),
        ),
        (
            "稼働のガント",
            json!({"id": "g", "visual": "gantt", "source": "work", "period": {"column": "@workday", "kind": "days", "n": 4},
            "body": {"rows": [], "cols": [], "measures": [m]}}),
        ),
    ];
    // 口を通った回数で見る（壁時計で決めない。版 3.118.3 の作った後の採点の割れ 7）: 控えに当たれば open・ops の口を通らない
    let opened = |body: &[u8]| {
        let before: usize = names.iter().map(|n| crate::slow::calls(n)).sum();
        let (st, v) = lot.handle_body_with("POST", "/api/dashboard/query", "", body, &ask).unwrap();
        assert_eq!(st, 200, "{v}");
        assert!(v.get("error").is_none() && arr_errors(&v) == 0, "{v}");
        names.iter().map(|n| crate::slow::calls(n)).sum::<usize>() - before
    };
    fn arr_errors(v: &Value) -> usize {
        v["groups"].as_array().map(|g| g.iter().filter(|x| x.get("error").is_some()).count()).unwrap_or(0)
    }
    for (what, panel) in panels {
        let body = serde_json::to_vec(&json!({"panel": panel})).unwrap();
        let kind = if what == "稼働のガント" { "ops" } else { "open" };
        let g = crate::slow::guard(Some(json!({kind: 0.001, "only": names})));
        assert!(opened(&body) >= 2, "{what}: 1 回目は 2 台とも数える");
        assert_eq!(opened(&body), 0, "{what}: 口の nocache が無ければ 2 回目は控えから");
        drop(g);
        let g = crate::slow::guard(Some(json!({kind: 0.001, "only": names, "nocache": true})));
        assert!(opened(&body) >= 2, "{what}: nocache なら同じ本文の 2 回目も数え直す");
        assert!(opened(&body) >= 2, "{what}: 3 回目も");
        drop(g);
        let _g = crate::slow::guard(Some(json!({kind: 0.001, "only": ["ほかの設備"], "nocache": true})));
        assert_eq!(opened(&body), 0, "{what}: only に無い設備のパネルは控えのまま（ほかの試験の控えを外さない）");
    }
}

#[test]
fn the_copy_stage_moves_while_waiting() {
    // 作った後の採点（版 3.99.0）: 最初の写しを待つ間も、写し終えた設備の数を数え直して段に記録する（0/m → k/m → m/m の途中が出る）。
    // 前は待つ前と後の 2 回だけで、組む所の札が最大 30 秒「共有から写した 0/m 台」のまま進まなかった。1 台（SLOWX）だけ写しを遅くする
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-copytick-{}", std::process::id())));
    let folder = dir.join("実績");
    std::fs::create_dir_all(&folder).unwrap();
    let mut rows = vec![];
    for e in ["FA", "FB", "SLOWX"] {
        let c = rusqlite::Connection::open(folder.join(format!("実績_{e}.sqlite3"))).unwrap();
        c.execute_batch("CREATE TABLE 実績 (ロット番号 TEXT); INSERT INTO 実績 VALUES ('L1');").unwrap();
        rows.push(json!({"キー": e.to_lowercase(), "設備名": e, "ファイル名": format!("実績_{e}.sqlite3"), "ファイルID": "", "表示": "有", "表": ""}));
    }
    // 遅くする口（版 3.118.3。src/slow.rs）: SLOWX の写しだけを 5,000 バイト/秒に（作り物の 8 KB の元が約 1.6 秒）。前は cfg(test) の SLOW_COPY
    let slow = crate::slow::guard(Some(json!({"copy": 5000, "only": ["SLOWX"]})));
    let lists = json!({"hidden": [], "sources": [{"key": "work", "name": "実績"}], "shifts": [], "dash": {"now": "2026-11-04 10:00:00"},
        "work": {"folder": folder.display().to_string(), "pattern": "実績_*.sqlite3", "table": "", "refresh_seconds": 60, "stale_hours": 36,
                 "page_size": 500, "canEditShifts": false, "rows": rows}});
    let ask = || Ok(json!({"source": "", "lists": lists.clone()}));
    let lot = Lot::new(dir.join("cache"));
    let seen = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| {
        let h = s.spawn(|| lot.handle_body_with("GET", "/api/dashboard/fields", "source=work&ask=c-1", b"", &ask));
        while !h.is_finished() {
            let p = lot.handle_body_with("GET", "/api/dashboard/progress", "ask=c-1", b"", &ask).unwrap().1;
            let e = &p["asks"]["c-1"];
            if e["stage"] == "copy" && e.get("of").is_some() {
                seen.lock().unwrap().push((e["n"].as_u64().unwrap(), e["of"].as_u64().unwrap()));
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        assert_eq!(h.join().unwrap().unwrap().0, 200);
    });
    drop(slow);
    let seen = seen.into_inner().unwrap();
    assert!(seen.contains(&(2, 3)), "写した 2/3 台の途中が段に出る: {seen:?}");
}

#[test]
fn only_master_writes_ask_the_settings_again() {
    for (m, p, s) in [
        ("PUT", "/api/settings/lot_list.source", 200),
        ("POST", "/api/sources", 201),
        ("PUT", "/api/sources/wip/conn", 200),
        ("PUT", "/api/masters/worklog/3", 200),
        ("POST", "/api/masters/shifts", 201),
        ("PUT", "/api/masters/tabaccess", 200),
        ("PUT", "/api/masters/access/2", 200),
        ("PUT", "/api/masters/conversions/x", 200),
        ("POST", "/api/masters/place", 200),
        // ダッシュボードの材料（版 3.62.0）: 設備グループ・設備マスタ
        ("POST", "/api/masters/equipgroups", 201),
        ("DELETE", "/api/masters/equipgroups/4", 200),
        ("PUT", "/api/masters/equipment/1", 200),
    ] {
        assert!(Lot::changes_settings(m, p, s), "{m} {p}");
    }
    for (m, p, s) in [
        ("PUT", "/api/ui-state", 200),
        ("POST", "/api/heartbeat", 200),
        ("POST", "/api/dashboard/query", 200),
        ("GET", "/api/sources", 200),
        ("PUT", "/api/sources/wip", 409),
        ("POST", "/api/masters/formats", 201),
    ] {
        assert!(!Lot::changes_settings(m, p, s), "{m} {p} {s}");
    }
    // つなぎ（after_write）: マスタを書いたあとは設定を尋ね直し、画面の状態の保存では尋ね直さない
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot7-{}", std::process::id())));
    let lot = Lot::new(dir.join("cache"));
    let asked = Cell::new(0);
    let ask = || {
        asked.set(asked.get() + 1);
        Ok(json!({"source": ""}))
    };
    lot.handle_with("GET", "/api/lotlist", "", &ask);
    lot.after_write("PUT", "/api/ui-state", 200);
    lot.handle_with("GET", "/api/lotlist", "", &ask);
    assert_eq!(asked.get(), 1, "画面の状態の保存では尋ね直さない");
    lot.after_write("PUT", "/api/sources/wip", 200);
    lot.handle_with("GET", "/api/lotlist", "", &ask);
    assert_eq!(asked.get(), 2, "データ元を書いたら尋ね直す");
}

#[test]
fn no_source_is_a_reasoned_400_and_unreadable_settings_are_left_unanswered() {
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot2-{}", std::process::id())));
    let lot = Lot::new(dir.join("cache"));
    let ask = || Ok(json!({"source": ""}));
    let (st, v) = lot.handle_with("GET", "/api/lotlist", "", &ask).unwrap();
    assert_eq!((st, v["error"].as_str()), (400, Some(crate::lists::NO_SOURCE)));
    let lot = Lot::new(dir.join("cache3"));
    let dead = || Err("止まっています".to_string());
    assert!(lot.handle_with("GET", "/api/lotlist", "", &dead).is_none());
}

#[test]
fn the_window_answers_the_heartbeat_and_presence() {
    // 版 3.71.0（順 5 の 3 段目）: 心拍・利用状況の 7 本・画面の設定の控えは窓が答える（書き手は窓の 1 つ）。
    // 判定の材料が無いときは答えない（製品では 503）。止まった PC の数え（pythonDown）は前の版（3.117.x）の PC が書く印を読む
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-presence-{}", std::process::id())));
    let (share, local) = (dir.join("share"), dir.join("local"));
    for d in [&share, &local, &dir.join("data")] {
        std::fs::create_dir_all(d).unwrap();
    }
    let admin = json!({"id": 1, "ログインID": "boss", "PC名": "", "権限区分": "開発者"});
    std::fs::write(share.join("access_permissions.json"), json!({"schema": 1, "revision": 1, "rows": [admin]}).to_string()).unwrap();
    let conf = json!({"who": {"login": "boss", "pc": "PC-1", "pcSource": "", "key": "PC-1@boss"},
                      "place": {"shareDir": share, "shared": ["access_permissions", "tab_access"], "data": dir.join("data"),
                                "defaults": dir.join("defaults"), "cache": local.join("master_cache"),
                                "presence": share.join("presence_tpa"), "lockTtl": 20.0}});
    let ask = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": conf.clone()}));
    let lot = Lot::new(local.join("db_cache"));
    lot.presence.set_version("3.71.0");
    // 窓が生きていれば 200 で答え、中身の様子（いつも absent）を添え、利用状況に書く
    let (st, v) = lot.heartbeat_with(&ask).unwrap();
    assert_eq!((st, v["python"]["state"].as_str(), v["revoked"].clone()), (200, Some("absent"), Value::Null), "{v}");
    let mine = share.join("presence_tpa").join("PC-1@boss.json");
    let t0 = Instant::now();
    while !mine.exists() && t0.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let d: Value = serde_json::from_slice(&std::fs::read(&mine).expect("裏の糸が書く")).unwrap();
    assert_eq!((d["version"].as_str(), d["role"].as_str()), (Some("3.71.0"), Some("開発者")));
    assert!(d.get("python").is_none(), "窓は中身の様子を印に書かない（前の版の読み手は起きていると読む）: {d}");
    let (st, v) = lot.handle_body_with("GET", "/api/presence", "", b"", &ask).expect("窓が答える");
    assert_eq!(
        (st, v["fleet"]["total"].as_i64(), v["fleet"]["pythonDown"].as_i64(), v["me"].as_str()),
        (200, Some(1), Some(0), Some("PC-1@boss")),
        "{v}"
    );
    // 前の版（3.117.x）の PC が書いた「中身が止まった」印は、配布の画面の「中身の起きない PC」に数える
    let mut old_pc = d.clone();
    for (k, x) in [("key", "PC-9@old"), ("login", "old"), ("pc", "PC-9"), ("version", "3.117.3")] {
        old_pc[k] = json!(x);
    }
    old_pc["python"] = json!({"state": "stopped", "why": "Python が見つかりません"});
    std::fs::write(share.join("presence_tpa").join("PC-9@old.json"), old_pc.to_string()).unwrap();
    let (st, v) = lot.handle_body_with("GET", "/api/presence", "", b"", &ask).expect("窓が答える");
    assert_eq!((st, v["fleet"]["total"].as_i64(), v["fleet"]["pythonDown"].as_i64()), (200, Some(2), Some(1)), "{v}");
    std::fs::remove_file(share.join("presence_tpa").join("PC-9@old.json")).unwrap();
    let (st, v) = lot.handle_body_with("POST", "/api/ui-state", "", br#"{"changed": {"tpa.a": "1"}}"#, &ask).unwrap();
    assert_eq!((st, v["rev"].as_i64()), (200, Some(1)));
    assert_eq!(lot.handle_body_with("GET", "/api/ui-state", "", b"", &ask).unwrap().1["keys"]["tpa.a"], "1");
    assert!(local.join("ui_state.json").exists(), "作業場所に書く（Python と同じファイル）");
    assert!(body_refused(lot.handle_body_with("POST", "/api/ui-state", "", br#"{"x": "\ud800"}"#, &ask)), "対の無い代用字は門が断る");
    lot.leave();
    assert!(!mine.exists(), "使い終わり: いま使っているの印を消す");
    // 判定の材料（access）が無い前の版の束: 心拍も利用状況も答えない（製品では 503）
    let old = || Ok(json!({"source": "", "lists": {"hidden": []}}));
    let lot2 = Lot::new(dir.join("c2").join("db_cache"));
    assert!(lot2.heartbeat_with(&old).is_none());
    assert!(lot2.handle_body_with("GET", "/api/presence", "", b"", &old).is_none());
    // 設定を組めない: 窓は me を決められないので 503。言葉は窓の言葉（中身の言葉を使わない）
    let fail = || Err("x".to_string());
    let lot3 = Lot::new(dir.join("c3").join("db_cache")); // 設定を覚えていない窓
    let (st, v) = lot3.heartbeat_with(&fail).unwrap();
    assert_eq!((st, v["kind"].as_str()), (503, Some("window_unanswered")), "{v}");
    assert!(!v["error"].as_str().unwrap().contains("Python"), "{v}");
}

#[test]
fn an_admin_bans_and_updates_another_pc() {
    // 版 3.195.0: 管理する PC の指示（POST /api/presence/order）→ 共有の orders → 受けた PC の心拍の答えと門（shell::answer）までを通す
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-order-{}", std::process::id())));
    let share = dir.join("share");
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::create_dir_all(&share).unwrap();
    let row = |id: i64, login: &str, role: &str| json!({"id": id, "ログインID": login, "PC名": "", "権限区分": role});
    let rows = [row(1, "boss", "メンテナンス者"), row(2, "sato", "一般ユーザー"), row(3, "dev", "開発者")];
    std::fs::write(share.join("access_permissions.json"), json!({"schema": 1, "revision": 1, "rows": rows}).to_string()).unwrap();
    let pc = |login: &str, name: &str, version: &str| {
        let local = dir.join(name);
        std::fs::create_dir_all(&local).unwrap();
        let conf = json!({"who": {"login": login, "pc": name, "pcSource": "", "key": format!("{name}@{login}")},
                          "place": {"shareDir": share, "shared": ["access_permissions", "tab_access"], "data": dir.join("data"),
                                    "defaults": dir.join("defaults"), "cache": local.join("master_cache"),
                                    "presence": share.join("presence_tpa"), "lockTtl": 20.0}});
        let lot = Lot::new(local.join("db_cache"));
        lot.presence.set_version(version);
        lot.presence.set_inline_beat(true);
        (lot, conf, local)
    };
    let (boss, cb, lb) = pc("boss", "PC-0", "3.196.0");
    let (sato, cs, ls) = pc("sato", "PC-1", "3.195.0");
    let (old, co, _) = pc("sato", "PC-2", "3.194.0");
    let (dev, cd, _) = pc("dev", "PC-9", "3.195.0");
    let asks = |c: &Value| {
        let c = c.clone();
        move || Ok(json!({"source": "", "lists": {"hidden": []}, "access": c.clone()}))
    };
    let (ab, a_s, ao, ad) = (asks(&cb), asks(&cs), asks(&co), asks(&cd));
    for (l, a) in [(&boss, &ab), (&sato, &a_s), (&old, &ao), (&dev, &ad)] {
        assert_eq!(l.heartbeat_with(a).unwrap().1.get("order"), None, "指示が無ければ鍵ごと出さない");
    }
    let order = |l: &Lot, a: &dyn Fn() -> Result<Value, String>, act: &str, keys: Value| {
        let body = json!({"act": act, "keys": keys, "reason": "移動"}).to_string();
        l.handle_body_with("POST", "/api/presence/order", "", body.as_bytes(), &a).expect("窓が答える")
    };
    // 配る版が決まっていなければ更新させられない
    assert_eq!(order(&boss, &ab, "update", json!(["PC-1@sato"])).1["kind"], "no_release");
    for l in [&lb, &ls] {
        std::fs::write(l.join("want.json"), json!({"version": "3.196.0"}).to_string()).unwrap();
    }
    // だれに出せるか: 自分・開発者は止められない。一般ユーザーは指示できない。止めた PC・前の版・最新の PC は更新から外れる
    assert_eq!(order(&boss, &ab, "ban", json!(["PC-0@boss"])).0, 409, "自分");
    assert_eq!(order(&boss, &ab, "ban", json!(["PC-9@dev"])).0, 409, "開発者");
    assert_eq!(order(&sato, &a_s, "ban", json!(["PC-0@boss"])).0, 403, "一般ユーザー");
    assert_eq!(order(&boss, &ab, "update", json!(["PC-2@sato"])).1["kind"], "too_old");
    let (st, v) = order(&boss, &ab, "update", json!(["PC-1@sato", "PC-2@sato", "PC-0@boss", "PC-7@x", "PC-1@sato"]));
    assert_eq!((st, v["done"].clone(), v["skipped"].as_array().map(Vec::len)), (200, json!(["PC-1@sato"]), Some(3)), "{v}");
    assert_eq!(order(&boss, &ab, "ban", json!(["PC-1@sato"])).0, 200);
    // 受けた PC: 心拍の答えに出て、門が断る（心拍・自分のことは答える）
    let fresh = Lot::new(ls.join("db_cache"));
    fresh.presence.set_version("3.195.0");
    fresh.presence.set_inline_beat(true);
    let v = fresh.heartbeat_with(&a_s).unwrap().1;
    assert_eq!((v["order"]["ban"]["by"].as_str(), v["order"].get("update")), (Some("boss"), None), "止めている間は更新を数えない: {v}");
    assert!(fresh.banned().is_some() && boss.banned().is_none());
    // 一覧: 止めた PC の記録は消せない。許可に戻すと、更新の指示だけが残る
    let (_, v) = boss.handle_body_with("GET", "/api/presence", "", b"", &ab).unwrap();
    let it = |v: &Value, k: &str| v["fleet"]["items"].as_array().unwrap().iter().find(|x| x["key"] == k).cloned().unwrap();
    assert_eq!(it(&v, "PC-1@sato")["order"]["ban"]["reason"], "移動");
    assert!(it(&v, "PC-2@sato").get("order").is_none());
    let (st, _) = boss.handle_body_with("POST", "/api/presence/forget", "", br#"{"key": "PC-1@sato"}"#, &ab).unwrap();
    assert_eq!(st, 409, "止めている PC の記録は消せない");
    assert_eq!(order(&boss, &ab, "unban", json!(["PC-1@sato"])).0, 200);
    let back = Lot::new(ls.join("db_cache"));
    back.presence.set_version("3.195.0");
    back.presence.set_inline_beat(true);
    let v = back.heartbeat_with(&a_s).unwrap().1;
    assert_eq!((v["order"]["update"]["version"].as_str(), v["order"]["update"]["graceSec"].as_i64()), (Some("3.196.0"), Some(300)), "{v}");
    assert!(back.banned().is_none());
    // 配る版で開き直した: 指示は効き終わる
    std::fs::write(
        ls.join("order.json"),
        json!({"key": "PC-1@sato", "role": "一般ユーザー", "order": {"ban": {"by": "boss"}}}).to_string(),
    )
    .unwrap();
    let again = Lot::new(ls.join("db_cache"));
    again.presence.set_version("3.196.0");
    again.presence.set_inline_beat(true);
    assert!(again.banned().is_some(), "開いた直後は前の控え");
    assert_eq!(again.heartbeat_with(&a_s).unwrap().1.get("order"), None, "許可に戻り、配る版にもなった");
    assert!(again.banned().is_none());
}

#[test]
fn the_first_heartbeat_answer_does_not_depend_on_the_count_it_starts() {
    // 版 3.133.0: 心拍の答えは、同じ心拍が立てた数え（裏の糸）に左右されない。前は糸を立てた直後に答えたので、主の糸が数 ms 止まると
    // 裏の糸が先に数え終えて version に値が入り、止まらなければ null と揺れた（main.rs の突き合わせの試験が負荷の下で約 35% 落ちた）。
    // 試験だけの口で裏の糸をその場で流す（＝裏の糸がいちばん早く終わる形）。前の順（糸 → 答え）に戻すと最初の答えに値が入って必ず落ちる。
    // 札は数え終えた後の心拍から出る（共有が遅いと 2 回目もまだ null になりうる。今と同じ振る舞い）
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-hbfirst-{}", std::process::id())));
    let (share, local) = (dir.join("share"), dir.join("local"));
    for d in [&share, &local, &dir.join("data")] {
        std::fs::create_dir_all(d).unwrap();
    }
    // 開発者は最新版の数えから除く（LATEST_EXCLUDED_ROLE）ので、数えに入る一般ユーザーで打つ
    let user = json!({"id": 1, "ログインID": "kimi", "PC名": "", "権限区分": "一般ユーザー"});
    std::fs::write(share.join("access_permissions.json"), json!({"schema": 1, "revision": 1, "rows": [user]}).to_string()).unwrap();
    let conf = json!({"who": {"login": "kimi", "pc": "PC-2", "pcSource": "", "key": "PC-2@kimi"},
                      "place": {"shareDir": share, "shared": ["access_permissions", "tab_access"], "data": dir.join("data"),
                                "defaults": dir.join("defaults"), "cache": local.join("master_cache"),
                                "presence": share.join("presence_tpa"), "lockTtl": 20.0}});
    let ask = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": conf.clone()}));
    let lot = Lot::new(local.join("db_cache"));
    lot.presence.set_version("3.133.0");
    lot.presence.set_inline_beat(true);
    let (st, v) = lot.heartbeat_with(&ask).unwrap();
    assert_eq!(st, 200, "{v}");
    assert!(share.join("presence_tpa").join("PC-2@kimi.json").exists(), "この心拍で数え終えている（その場で流した）");
    assert_eq!(v["version"], Value::Null, "最初の心拍の答えは、同じ心拍が立てた数えを読まない（前の心拍までの数えだけ）: {v}");
    // 次の心拍は数え終えた値を読む（WRITE_INTERVAL の内なので裏の糸は立たず、状態は進まない）
    let (_, v) = lot.heartbeat_with(&ask).unwrap();
    assert_eq!(v["version"]["latestVersion"].as_str(), Some("3.133.0"), "{v}");
    assert_eq!((v["version"]["myVersion"].as_str(), v["version"]["outdated"].as_bool()), (Some("3.133.0"), Some(false)), "{v}");
}

#[test]
fn the_absent_window_is_not_counted_as_a_stopped_pc() {
    // 段 ④（版 3.118.0。採点の first_fixes 3 (b)(c)・8）: 中身を起こさない窓（absent）の心拍は 200 で python {state: absent}。利用状況のいま
    // 使っている印には python の鍵を書かない（版 3.117.x の配布の画面・画面は「書かない＝起きている」と読む）ので、配布の画面の
    // 「中身の起きない PC」（pythonDown）に数えない。窓が答えられなかった回数は印の unanswered（形の名前と回数。1 度も無ければ書かない）
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-absent-{}", std::process::id())));
    let (share, local) = (dir.join("share"), dir.join("local"));
    for d in [&share, &local, &dir.join("data")] {
        std::fs::create_dir_all(d).unwrap();
    }
    let admin = json!({"id": 1, "ログインID": "boss", "PC名": "", "権限区分": "開発者"});
    std::fs::write(share.join("access_permissions.json"), json!({"schema": 1, "revision": 1, "rows": [admin]}).to_string()).unwrap();
    let conf = json!({"who": {"login": "boss", "pc": "PC-1", "pcSource": "", "key": "PC-1@boss"},
                      "place": {"shareDir": share, "shared": ["access_permissions", "tab_access"], "data": dir.join("data"),
                                "defaults": dir.join("defaults"), "cache": local.join("master_cache"),
                                "presence": share.join("presence_tpa"), "lockTtl": 20.0}});
    let ask = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": conf.clone()}));
    let lot = Lot::new(local.join("db_cache"));
    lot.presence.set_version("3.118.0");
    let (st, v) = lot.heartbeat_with(&ask).unwrap();
    assert_eq!((st, v["python"]["state"].as_str()), (200, Some("absent")), "{v}");
    let mine = share.join("presence_tpa").join("PC-1@boss.json");
    let t0 = Instant::now();
    while !mine.exists() && t0.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    let d: Value = serde_json::from_slice(&std::fs::read(&mine).expect("裏の糸が書く")).unwrap();
    assert!(d.get("python").is_none(), "absent は印に書かない（前の版の読み手は起きていると読む）: {d}");
    assert!(!presence::python_down(d.get("python")), "前の版と同じ読み（state が stopped のときだけ止まった PC）");
    let (st, v) = lot.handle_body_with("GET", "/api/presence", "", b"", &ask).expect("窓が答える");
    assert_eq!((st, v["fleet"]["pythonDown"].as_i64(), v["fleet"]["total"].as_i64()), (200, Some(0), Some(1)), "{v}");
    // 窓が答えられなかった回数（振り分けの window_unanswered が数える形の名前）は印に載る
    crate::delegate::note("unanswered GET /api/試験");
    lot.presence.touch("boss", "PC-1", "開発者", "PC-1@boss", true);
    let d: Value = serde_json::from_slice(&std::fs::read(&mine).unwrap()).unwrap();
    assert!(d["unanswered"]["unanswered GET /api/試験"].as_u64().unwrap_or(0) >= 1, "{d}");
    assert!(d.get("python").is_none(), "{d}");
    lot.leave();
}

#[test]
fn the_window_answers_the_schedule() {
    // 版 3.96.0: スケジュール（CM3）は窓がただ 1 つの係（本物の道: Lot::handle_body → lists.src_plan_eq → schedule.rs）。
    // 一覧・設備のタブ・カード・データの時刻・再読込を答え、世代と状態のファイルを置く。受け身の中身の知らせ
    // （event: schedule）でも取り、状態の seq を進める。版 3.118.0 から fetch_engine の python も窓が取る（係を降りない）
    use std::io::{Read, Write};
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-schedule-{}", std::process::id())));
    let share = work.join("share");
    for d in [work.join("local"), work.join("base"), share.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(work.join("local").join("instance_id"), "inst1").unwrap();
    let srv = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = srv.local_addr().unwrap().port();
    let hits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let h2 = hits.clone();
    std::thread::spawn(move || {
        for c in srv.incoming().flatten() {
            let mut c = c;
            let mut buf = vec![0u8; 65536];
            let _ = c.read(&mut buf);
            h2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let body = json!({"status": "SUCCESS", "entity": {"setsubiName": "L-1", "updateTs": 1790982300000_i64, "meisaiList": [
                {"kanryoYotei": "10/03 08:30", "lotNo": "A1", "zaishitsu": "A1100", "inItaAtsu": "1.0", "outItaAtsu": "0.5", "reienHaba": "1", "keijo": "C", "yotoMei": "缶&#12288;材"},
                {"kanryoYotei": "     07:10", "lotNo": "ロール", "zaishitsu": "交換", "inItaAtsu": "7分"}]}})
            .to_string();
            let _ = c.write_all(
                format!("HTTP/1.1 200 OK\r\nContent-Type: application/json;charset=UTF-8\r\nContent-Length: {}\r\n\r\n{body}", body.len())
                    .as_bytes(),
            );
        }
    });
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    let conf = |url: &str| {
        json!({"master_share": {"dir": share}, "schedule": {"cm3_base_url": url, "equipments": "L-1", "timeout_sec": 2}}).to_string()
    };
    std::fs::write(&cfg, conf(&format!("http://127.0.0.1:{port}"))).unwrap();
    let login = crate::bundle::login_id();
    let doc = |rows: Value| json!({"schema": 1, "revision": 4, "rows": rows}).to_string();
    std::fs::write(
        share.join("access_permissions.json"),
        doc(json!([{"id": 1, "ログインID": login, "PC名": "", "権限区分": "開発者", "マスタ編集": "編集可", "rev": 1}])),
    )
    .unwrap();
    for n in ["path_settings", "equipment_groups", "shift_patterns", "conversions", "work_log_files", "equipment_master"] {
        std::fs::write(share.join(format!("{n}.json")), doc(json!([]))).unwrap();
    }
    // スケジュールの行（結合なし）。仕掛と合わせない形
    std::fs::write(share.join("data_sources.json"), doc(json!([{"id": 1, "キー": "sch", "結合": "", "rev": 1}]))).unwrap();
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg.clone(), now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    let (st, v) = lot.handle_body_with("GET", "/api/src/sch", "equip=L-1", b"", &down).expect("Python が起きていなくても窓が答える");
    assert_eq!((st, v["count"].clone(), v["schedule"]["summary"]["count"].clone()), (200, json!(2), json!(1)), "{v}");
    assert_eq!(v["rows"][0]["用途名"], json!("缶 材"), "HTML の文字参照を直す");
    assert_eq!(v["rows"][1]["停止内容"], json!("ロール交換 7分"));
    assert_eq!(v["rows"][1]["完了予定"], json!("10/04 07:10"), "時刻だけの行が前より早ければ翌日");
    let root = work.join("local").join("db_cache").join("schedule");
    let state_file = root.join(format!("{}.state.json", crate::schedule::safe("L-1")));
    let state = |f: &std::path::Path| serde_json::from_slice::<Value>(&std::fs::read(f).unwrap()).unwrap();
    let s1 = state(&state_file);
    assert_eq!((s1["writer"].clone(), s1["seq"].clone()), (json!("rs"), json!(1)));
    assert!(s1["path"].as_str().unwrap().ends_with(".g1.rs.sqlite3"));
    let (_, m) = lot.handle_body_with("GET", "/api/schedule", "", b"", &down).unwrap();
    assert_eq!(m["equipments"][0]["state"], json!("ok"));
    let (_, card) = lot.handle_body_with("GET", "/api/schedule/card", "", b"", &down).unwrap();
    assert_eq!((card["mirror"]["kind"].clone(), card["equipCount"].clone()), (json!("cm3"), json!(1)));
    let (st, src) = lot.handle_body_with("GET", "/api/src/sch/source", "equip=L-1", b"", &down).unwrap();
    assert_eq!((st, src["at"].clone()), (200, json!(1790982300.0)));
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1, "新しい間は取り直さない");
    let (st, _) = lot.handle_body_with("POST", "/api/src/sch/refresh", "equip=L-1", b"", &down).unwrap();
    assert_eq!((st, hits.load(std::sync::atomic::Ordering::SeqCst)), (200, 2), "再読込は今すぐ取り直す");
    assert_eq!(state(&state_file)["path"], s1["path"], "中身が同じなら置き直さない");
    // 受け身の中身の知らせ: 窓が取って状態の seq を進める
    let seq = state(&state_file)["seq"].as_u64().unwrap();
    lot.notice(&json!({"event": "schedule", "equip": "L-1", "termKbn": "4", "inspect": ["点検板"], "maxAge": 0, "force": true, "seq": seq,
                       "fetch": {"cm3_base_url": format!("http://127.0.0.1:{port}"), "init_path": "/x", "client_ip": "1.2.3.4", "timeout_sec": 2, "use_system_proxy": false}}));
    let t0 = Instant::now();
    while state(&state_file)["seq"].as_u64().unwrap() == seq && t0.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 3);
    // 版 3.117.1: https も窓が取る（届かない口なら窓が 502 で答える。中身へ回さない）
    std::fs::write(&cfg, conf("https://127.0.0.1:1")).unwrap();
    lot.invalidate();
    let (st, v) = lot.handle_body_with("POST", "/api/src/sch/refresh", "equip=L-1", b"", &down).expect("https は窓が答える");
    assert!(st == 200 && v.to_string().contains("予定の元"), "{st} {v}");
    // 戻り道（配った設定の schedule.fetch_engine が python）は段 ④（版 3.118.0。利用者の決め）から効かない: 窓が取る（係を降りない）
    let url = format!("http://127.0.0.1:{port}");
    std::fs::write(
        &cfg,
        json!({"master_share": {"dir": share}, "schedule": {"cm3_base_url": url, "equipments": "L-1", "timeout_sec": 2, "fetch_engine": "python"}})
            .to_string(),
    )
    .unwrap();
    lot.invalidate();
    let (st, _) =
        lot.handle_body_with("POST", "/api/src/sch/refresh", "equip=L-1", b"", &down).expect("fetch_engine が python でも窓が答える");
    assert_eq!(st, 200);
    let (st, _) = lot.handle_body_with("GET", "/api/src/sch/source", "equip=L-1", b"", &down).expect("データの時刻も窓");
    assert_eq!(st, 200);
    let s2 = state(&state_file);
    assert_eq!((s2["resigned"].clone(), s2["writer"].clone()), (Value::Null, json!("rs")), "係を降りない: {s2}");
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 4, "窓が取りに行った");
}

#[test]
fn the_window_answers_the_calculation() {
    // 版 3.72.0（順 6 の 1 段目）: POST /api/calculate と POST /api/equipment/inspection は窓が答える（マスタは置き場から読む）。
    // 設定に calculation が無い（前の版の束）・読めない本文は 答えない（製品では 503）
    let dir = TestWork::new(std::env::temp_dir().join(format!("da-lot-calc-{}", std::process::id())));
    let data = dir.join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("equipment_master.json"),
        json!([{"id": 1, "設備名": "TLV", "巻出し方向": "上", "ライン方向": "←", "検査計": "有"}, {"id": 2, "設備名": "L-1", "巻取方向": "下"}]).to_string()).unwrap();
    std::fs::write(
        data.join("roll_master.json"),
        json!([{"id": 1, "設備": "TLV", "入出位置": "出側", "ロール径MAX": "194", "ロール名": "R"}]).to_string(),
    )
    .unwrap();
    let place = json!({"shareDir": "", "shared": [], "data": data, "defaults": dir.join("defaults"), "cache": dir.join("cache"), "presence": "", "lockTtl": 20.0});
    let conf = json!({"who": {"login": "u", "pc": "PC", "key": "PC@u"}, "place": place});
    let ask = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": conf.clone(), "calculation": {}}));
    let lot = Lot::new(dir.join("local").join("db_cache"));
    let body = json!({"lot": {"density": 2.7, "processes": [
        {"no": 1, "equipment": "L-1", "thickness": 1.0, "width": 1000, "weight": 5000, "unwind": "上"},
        {"no": 2, "equipment": "TLV", "thickness": 0.5, "width": 1000, "weight": 4900, "unwind": "下"}]},
        "inputs": {"found_equipment": "2:TLV", "found_pitch_mm": 610, "soil_a_m": 100, "soil_b_m": 103, "tolerance_percent": 5}});
    let b = serde_json::to_vec(&body).unwrap();
    let (st, v) = lot.handle_body_with("POST", "/api/calculate", "", &b, &ask).expect("窓が答える");
    assert_eq!((st, v["actual_transfer_distance_m"].as_f64()), (200, Some(3.0)), "{v}");
    assert_eq!(v["processes"][1]["auto_rewind_master"], "上", "旧い列名（巻出し方向）を巻取方向に読み替える");
    assert_eq!(v["processes"][1]["roll_candidates"][0]["name"], "R");
    let (st, v) = lot.handle_body_with("POST", "/api/equipment/inspection", "", br#"{"names": ["TLV", "L-1", "x"]}"#, &ask).unwrap();
    assert_eq!((st, v["inspection"].clone()), (200, json!({"TLV": true, "L-1": false, "x": false})));
    let (st, v) = lot.handle_body_with("POST", "/api/calculate", "", br#"{"inputs": {}}"#, &ask).unwrap();
    assert_eq!((st, v["error"].as_str()), (400, Some("計算するロット（lot）がありません。")));
    assert!(body_refused(lot.handle_body_with("POST", "/api/calculate", "", b"{\"lot\": NaN}", &ask)), "読めない本文は門が断る");
    // 版 3.116.0: 前の版が例外で答える形（欄が無い・数でない・大きな整数・names が数）も窓が答える（前は中身へ回した）
    let ans = |path: &str, b: &str| lot.handle_body_with("POST", path, "", b.as_bytes(), &ask).expect("窓が答える");
    let (st, v) = ans("/api/calculate", r#"{"lot": {"processes": []}}"#);
    assert_eq!((st, v["error"].as_str(), v["type"].as_str()), (400, Some("計算の入力に「inputs」がありません。"), Some("KeyError")));
    let (st, v) =
        ans("/api/calculate", r#"{"lot": {"processes": [{"no": "x"}]}, "inputs": {"found_equipment": "1", "found_pitch_mm": 1}}"#);
    assert_eq!((st, v["type"].as_str()), (400, Some("ValueError")), "{v}");
    assert_eq!(v["error"], "計算の入力に数で読めない値「x」があります（整数で書いてください）。");
    let big = r#"{"lot": {"processes": [{"no": 123456789012345678901234567890, "equipment": "TLV", "thickness": 1, "width": 1, "weight": 1}]},
        "inputs": {"found_equipment": "123456789012345678901234567890:TLV", "found_pitch_mm": 610}}"#;
    let (st, v) = ans("/api/calculate", big);
    assert_eq!((st, v["processes"][0]["equipment_flag"].as_i64()), (200, Some(2)), "大きな整数の番号も桁のまま比べる: {v}");
    let (st, v) = ans("/api/equipment/inspection", r#"{"names": 5}"#);
    assert_eq!((st, v["kind"].as_str()), (400, Some("body")), "names が数は本文の門が断る: {v}");
    // 版 3.116.0 の作った後の直し: 読めないマスタでも窓が答える（計算は読む所まで進んで 400・検査計は 503。前は任せた）
    std::fs::write(data.join("equipment_master.json"), "{ broken").unwrap();
    let lot2 = Lot::new(dir.join("l3").join("db_cache"));
    let ans = |path: &str, b: &[u8]| lot2.handle_body_with("POST", path, "", b, &ask).expect("読めないマスタでも窓が答える");
    let (st, v) = ans("/api/calculate", &b);
    assert_eq!((st, v["type"].as_str()), (400, Some("MasterUnreadable")), "{v}");
    assert_eq!(v["error"], "手元の equipment_master.json が読めません（JSON として読めません（1 行目））");
    let (st, v) = ans("/api/calculate", br#"{"lot": {"processes": []}, "inputs": {}}"#);
    assert_eq!((st, v["type"].as_str()), (400, Some("KeyError")), "マスタを読む前の誤りが先: {v}");
    let (st, v) = ans("/api/equipment/inspection", br#"{"names": ["TLV"]}"#);
    assert_eq!((st, v["kind"].as_str()), (503, Some("master_unreadable")), "{v}");
    let old = || Ok(json!({"source": "", "lists": {"hidden": []}, "access": conf.clone()}));
    assert!(
        Lot::new(dir.join("l2").join("db_cache")).handle_body_with("POST", "/api/calculate", "", &b, &old).is_none(),
        "calculation の無い前の版の Python"
    );
}

#[test]
fn every_write_reads_the_permission_table_again() {
    // 版 3.143.0（利用者の決め 2026-12-05・採点「リファクタリングの計画」の first_fixes 3）: 書く道は、覚えた権限（2 秒）に頼らず、
    // 書く前にいまの権限の表で決める。開発者として権限を覚えた直後に、表で閲覧のみへ下げてから書くと、どの書く道も 403 で断る
    // （前は設備・ロールのマスタと結合を試す道が、覚えた開発者の権限のまま書けた）。覚える長さは時計に頼らず 1 時間にする
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-reread-{}", std::process::id())));
    let share = work.join("share");
    for d in [work.join("local"), work.join("base"), share.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(work.join("local").join("instance_id"), "inst1").unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, json!({"master_share": {"dir": share}}).to_string()).unwrap();
    let login = crate::bundle::login_id();
    let perm = |role: &str, edit: &str| {
        json!({"schema": 1, "revision": 1, "rows": [{"id": 1, "ログインID": login, "PC名": "", "権限区分": role, "マスタ編集": edit, "rev": 1}]})
            .to_string()
    };
    let doc = json!({"schema": 1, "revision": 4, "rows": []}).to_string();
    for n in [
        "path_settings",
        "data_sources",
        "work_log_files",
        "equipment_master",
        "roll_master",
        "equipment_groups",
        "shift_patterns",
        "conversions",
        "display_formats",
        "dashboards",
        "tab_access",
    ] {
        std::fs::write(share.join(format!("{n}.json")), &doc).unwrap();
    }
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg, now: None };
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    // 全員（共有）の行: 書けるのはマスタを書ける人だけ（preset_rows::Who::gate）。本文は形の確かめを通る物（ほかの試験と同じ）
    let all = |v: Value| {
        let mut v = v;
        v["scope"] = json!("all");
        v.to_string()
    };
    let cases: Vec<(&str, &str, String)> = vec![
        ("POST", "/api/masters/access", json!({"ログインID": "n1", "権限区分": "一般ユーザー"}).to_string()),
        ("PUT", "/api/masters/tabaccess", json!({"rules": {"work": ["設備作業者"]}}).to_string()),
        ("DELETE", "/api/masters/rows/equipment_master/1", String::new()),
        ("POST", "/api/masters/shifts", json!({"名前": "直"}).to_string()),
        ("POST", "/api/masters/equipment", json!({"設備名": "X"}).to_string()),
        ("POST", "/api/masters/rolls", json!({"ロール名": "R"}).to_string()),
        ("PUT", "/api/ui-defaults", json!({}).to_string()),
        ("POST", "/api/dashboard-sets", all(json!({"name": "朝", "body": {"items": ["b:standard"]}}))),
        ("POST", "/api/views", all(json!({"name": "見方", "target": "lotlist:仕掛", "body": {"columns": {"order": ["a"]}}}))),
        (
            "POST",
            "/api/card-forms",
            all(json!({"name": "カード", "source": "card:lotlist:T", "body": {"items": [{"col": "a", "w": "4"}]}})),
        ),
        (
            "POST",
            "/api/pivot-presets",
            all(
                json!({"name": "組み", "source": "lot", "body": {"rows": [{"column": "工程"}], "measures": [{"agg": "sum", "column": "w"}]}}),
            ),
        ),
        ("POST", "/api/dashboards", all(json!({"name": "盤", "body": {"panels": []}}))),
        ("POST", "/api/masters/formats", all(json!({"name": "書式", "body": {}}))),
        ("PUT", "/api/settings/lot_list.source", json!({"value": "x"}).to_string()),
        ("POST", "/api/sources", json!({"name": "元"}).to_string()),
        ("POST", "/api/sources/join/preview", json!({}).to_string()),
        ("POST", "/api/masters/worklog/scan", json!({}).to_string()),
        ("POST", "/api/masters/conversions", json!({"name": "課", "inputs": [{"name": "設備"}], "rows": []}).to_string()),
        ("POST", "/api/masters/equipgroups", json!({"name": "群"}).to_string()),
    ];
    let mut missed = vec![];
    for (i, (method, path, body)) in cases.iter().enumerate() {
        std::fs::write(share.join("access_permissions.json"), perm("開発者", "")).unwrap();
        let mut lot = Lot::new(work.join(format!("cache-{i}")).join("db_cache"));
        lot.gate = crate::access::Gate::with_ttl(Duration::from_secs(3600), Duration::ZERO);
        lot.set_bundle(crate::bundle::Builder::new(env.clone()));
        let access = lot.settings_with(&down).expect("束を組める").access;
        assert_eq!(lot.gate.me(&access).unwrap()["flags"]["role"], json!("開発者"), "覚える前の権限");
        std::fs::write(share.join("access_permissions.json"), perm("一般ユーザー", "閲覧のみ")).unwrap();
        let r = lot.handle_body_with(method, path, "", body.as_bytes(), &down);
        if r.as_ref().map(|r| r.0) != Some(403) {
            missed.push(format!("{method} {path} → {r:?}"));
        }
        lot.remove_test_work(&work.join(format!("cache-{i}")));
    }
    assert!(missed.is_empty(), "覚えた権限のまま書いた（書く前に読み直していない）: {missed:#?}");
}

// ------------------------------------------------------------------ 道の表の行動の試験（版 3.144.0。src/routes.rs）

/// 道の表を当てる場面: 置き場のマスタ（空）と配った設定・この PC の権限の行（区分・マスタ編集）。the_window_answers_path_settings と同じ形
fn routes_scene(tag: &str, role: &str, edit: &str) -> (TestWork, Lot, PathBuf) {
    let work = TestWork::new(std::env::temp_dir().join(format!("da-lot-routes-{tag}-{}", std::process::id())));
    let share = work.join("share");
    for d in [work.join("local"), work.join("base"), share.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(work.join("local").join("instance_id"), "inst-routes").unwrap();
    let program = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("program");
    let cfg = work.join("config.json");
    std::fs::write(&cfg, json!({"master_share": {"dir": share}, "lot_list": {"table": "既定の表"}}).to_string()).unwrap();
    let perm = json!({"schema": 1, "revision": 1, "rows": [{"id": 1, "ログインID": crate::bundle::login_id(), "PC名": "", "権限区分": role, "マスタ編集": edit, "rev": 1}]});
    std::fs::write(share.join("access_permissions.json"), perm.to_string()).unwrap();
    let doc = json!({"schema": 1, "revision": 4, "rows": []}).to_string();
    // 書く道が触るマスタは全部、先に置く（読むときに無ければ種をまく〈master_store の seed。前の版と同じ読みの副作用〉ので、
    // 置いておかないと「書いたか」と「種をまいたか」を見分けられない）
    for n in [
        "path_settings",
        "data_sources",
        "work_log_files",
        "equipment_master",
        "roll_master",
        "equipment_groups",
        "shift_patterns",
        "conversions",
        "display_formats",
        "tab_access",
        "pivot_presets",
        "ui_defaults",
    ] {
        std::fs::write(share.join(format!("{n}.json")), &doc).unwrap();
    }
    let env = crate::bundle::Env { base: work.join("base"), program, local: work.join("local"), config: cfg, now: None };
    let lot = Lot::new(work.join("local").join("db_cache"));
    lot.set_bundle(crate::bundle::Builder::new(env));
    // 読む道を 1 回ずつ当て、読むときにまく種（無いマスタの既定の行: dashboards・pivot_quick など）を先にまかせる。後で置き場のファイルを
    // 比べるとき、増えたファイルも「書いた」と見られる（share_changed）
    for d in crate::routes::ROUTES.iter().filter(|d| d.layer == crate::routes::Layer::Lot && d.method == "GET") {
        let _ = routes_ask(&lot, d.method, &crate::routes::sample(d.rule));
    }
    (work, lot, share)
}

/// 置き場の利用状況に 2 台目の PC の記録を置く（この PC の心拍の記録を写し、鍵・ログイン ID・PC 名を替える）→ 2 台目の鍵
fn routes_other_pc(lot: &Lot, share: &std::path::Path) -> String {
    let _ = lot.heartbeat();
    let dir = share.join("presence_tpa");
    let mine = (0..200)
        .find_map(|_| {
            let f = std::fs::read_dir(&dir).ok().and_then(|r| r.flatten().find(|e| e.path().extension().is_some_and(|x| x == "json")));
            if f.is_none() {
                std::thread::sleep(Duration::from_millis(25)); // 心拍は裏の糸で書く
            }
            f
        })
        .expect("心拍が利用状況の記録を書かない");
    let mut rec: Value = serde_json::from_slice(&std::fs::read(mine.path()).unwrap()).unwrap();
    rec["key"] = json!("other-pc@someone");
    rec["login"] = json!("someone");
    rec["pc"] = json!("other-pc");
    std::fs::write(dir.join("other-pc@someone.json"), rec.to_string()).unwrap();
    "other-pc@someone".into()
}

/// Lot の層の道を 1 本当てる（中身は起きていない）
fn routes_ask(lot: &Lot, m: &str, p: &str) -> Option<(u16, Value)> {
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    lot.handle_body_with(m, p, "", b"{}", &down)
}

#[test]
fn routes_table_writes_from_a_read_only_pc_are_refused() {
    // 表の Guarded の書く道は、閲覧のみの PC では全部 403（道のまま・百分率符号で書いた道の 2 通り。符号の道は、係が戻して当てる
    // 〈decode〉なら 403、当てないなら窓が答えない＝製品では 503）。版 3.143.1 の門番の抜けの種類を、表の全部の道で止める
    use crate::routes::{encoded, sample, Decode, Gate, Layer, Perm, ROUTES};
    let (_w, lot, share) = routes_scene("ro", "一般ユーザー", "閲覧のみ");
    let before = share_files(&share);
    let mut bad = vec![];
    let mut seen = 0;
    for d in ROUTES.iter().filter(|d| d.layer == Layer::Lot && matches!(d.perm, Perm::Guarded(_))) {
        let p = sample(d.rule);
        let raw = routes_ask(&lot, d.method, &p);
        if !matches!(&raw, Some((403, v)) if v["kind"] == "forbidden") {
            bad.push(format!("{} {p}: {raw:?}", d.method));
        }
        let q = encoded(&p);
        let enc = routes_ask(&lot, d.method, &q);
        let decode = d.decode == Decode::Yes;
        let ok = matches!(&enc, Some((403, v)) if v["kind"] == "forbidden") || (!decode && enc.is_none());
        if !ok || (decode && enc.is_none()) {
            bad.push(format!("{} {q}（decode {decode}）: {enc:?}", d.method));
        }
        seen += 1;
    }
    assert!(seen >= 40, "Guarded の書く道が少ない: {seen}");
    // 表の Checked（係の中の門）は、閲覧のみ・一般ユーザーの PC で行ごとに 403 で断り、断る言葉が表の係の言葉。門まで届くように、
    // 本文に相手の PC の鍵を入れ（利用状況の allow・disconnect・forget は記録の無い PC に門の前で 404）、2 台目の PC の記録を置く
    let other = routes_other_pc(&lot, &share);
    let body = json!({"key": other, "days": 30}).to_string();
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    let says = |g: Gate| match g {
        Gate::Presence => "この PC の権限区分（",
        Gate::ReleasePlace => "配布の置き場を変えられるのは",
        Gate::UiDefaults => "初期設定を置けるのは開発者だけ",
        Gate::FolderBrowse => "フォルダを見る補助は使えません",
        Gate::Updater => "（窓そのものの道。Lot には無い）",
    };
    let mut checked = 0;
    for d in ROUTES.iter().filter(|d| d.layer == Layer::Lot && matches!(d.perm, Perm::Checked(_))) {
        let Perm::Checked(g) = d.perm else { unreachable!() };
        let p = sample(d.rule);
        let got = lot.handle_body_with(d.method, &p, "", body.as_bytes(), &down);
        let ok = matches!(&got, Some((403, v)) if v["kind"] == "forbidden" && v["error"].as_str().is_some_and(|e| e.contains(says(g))));
        if !ok {
            bad.push(format!("{} {p}: 表は {g:?} の門なのに: {got:?}", d.method));
        }
        checked += 1;
    }
    assert!(checked >= 9, "Checked の Lot の道が少ない: {checked}");
    // 表の NoWrite（書かない POST）と Local（この PC にだけ書く）は門番を当てない道: 閲覧のみの PC でも forbidden で断らない
    // （Guarded の書く道を NoWrite・Local と書き違えると、ここで 403 が出て止まる）
    for d in ROUTES.iter().filter(|d| d.layer == Layer::Lot && matches!(d.perm, Perm::NoWrite | Perm::Local)) {
        let p = sample(d.rule);
        let got = routes_ask(&lot, d.method, &p);
        if matches!(&got, Some((403, v)) if v["kind"] == "forbidden") {
            bad.push(format!("{} {p}: 表は {:?} なのに門番が断った", d.method, d.perm));
        }
    }
    assert_eq!(share_changed(&before, &share), Vec::<String>::new(), "閲覧のみの PC の書く道で置き場のファイルが変わった");
    assert!(bad.is_empty(), "{} 本:\n{}", bad.len(), bad.join("\n"));
}

/// 置き場の共有のファイル（名と中身。フォルダ〈利用状況など〉は見ない）
fn share_files(share: &std::path::Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(share)
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read(e.path()).unwrap()))
        .collect()
}

/// 置き場の共有のファイルのうち、変わった・増えた・消えた物の名（場面は読む道の種をまいてあるので、増えたファイルも書いた物）
fn share_changed(before: &std::collections::BTreeMap<String, Vec<u8>>, share: &std::path::Path) -> Vec<String> {
    let now = share_files(share);
    let names: std::collections::BTreeSet<&String> = before.keys().chain(now.keys()).collect();
    names.into_iter().filter(|n| before.get(*n) != now.get(*n)).cloned().collect()
}

#[test]
fn routes_table_decode_is_what_the_lot_does() {
    // 表の decode は、係が百分率符号を戻した道でも当てるか: 開発者の PC で、Lot の行ごとに道のままと符号で書いた道を当て、符号の道に
    // 答えるか（答える＝Decode::Yes）を見る。道のままに答えない行は、表で窓が答えない（Layer::Gone）と書いた行と同じ。
    // Shell の行は shell::answer が道の字の完全一致で答えるので、符号の道は handle_body へ回る: 窓が答えるかが decode と同じ
    use crate::routes::{encoded, sample, Decode, Layer, ROUTES};
    let (_w, lot, _share) = routes_scene("dec", "開発者", "全編集可");
    let mut bad = vec![];
    let mut seen = 0;
    let mut unanswered = std::collections::BTreeSet::new();
    for d in ROUTES.iter().filter(|d| matches!(d.layer, Layer::Lot | Layer::Shell | Layer::Gone(_))) {
        let p = sample(d.rule);
        if d.layer != Layer::Shell && routes_ask(&lot, d.method, &p).is_none() {
            unanswered.insert(format!("{} {}", d.method, d.rule));
            continue;
        }
        if encoded(&p) == p {
            // /api/ で始まらない道（/・/lotdsp-link など）は符号の道を作らない: decode は No と書く
            if d.decode != Decode::No {
                bad.push(format!("{} {}: /api/ の外の道は Decode::No", d.method, d.rule));
            }
            continue;
        }
        seen += 1;
        let enc = routes_ask(&lot, d.method, &encoded(&p));
        if enc.is_some() != (d.decode == Decode::Yes) {
            let got = if enc.is_some() { "答えた" } else { "答えない" };
            bad.push(format!("{} {}: 表の decode {:?}・符号の道に {got}", d.method, encoded(&p), d.decode));
        }
    }
    let gone: std::collections::BTreeSet<String> =
        ROUTES.iter().filter(|d| matches!(d.layer, Layer::Gone(_))).map(|d| format!("{} {}", d.method, d.rule)).collect();
    assert_eq!(unanswered, gone, "道のままに窓が答えない行と、表の Layer::Gone の行");
    assert!(seen >= 140, "当たった道が少ない: {seen}");
    assert!(bad.is_empty(), "{} 本:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn routes_table_no_write_and_local_routes_leave_the_share_alone() {
    // 表の NoWrite（書かない POST）と Local（この PC にだけ書く）の道は、開発者の PC で中身のある本文（名前・元・範囲〈自分〉・中身）を
    // 当てても、置き場の共有のファイルを変えない・増やさない。同じ本文で表の Scoped の POST /api/dashboards は dashboards.json を書く
    // （本文が書くのに足りることの確かめ。Scoped の道を Local と書き違えると、ここで置き場が変わって止まる）
    use crate::routes::{sample, Layer, Perm, ROUTES};
    let (_w, lot, share) = routes_scene("nw", "開発者", "全編集可");
    let body = json!({"name": "道の表の試験", "source": "lotlist:既定の表", "target": "lotlist:既定の表", "scope": "me", "standard": false,
        "body": {"panels": []}, "keys": ["x"], "rows": [], "days": 30})
    .to_string();
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    let mut seen = 0;
    for d in ROUTES.iter().filter(|d| d.layer == Layer::Lot && matches!(d.perm, Perm::NoWrite | Perm::Local)) {
        let before = share_files(&share);
        let _ = lot.handle_body_with(d.method, &sample(d.rule), "", body.as_bytes(), &down);
        assert_eq!(share_changed(&before, &share), Vec::<String>::new(), "{} {} が置き場のファイルを変えた", d.method, d.rule);
        seen += 1;
    }
    assert!(seen >= 15, "{seen}");
    let before = share_files(&share);
    let got = lot.handle_body_with("POST", "/api/dashboards", "", body.as_bytes(), &down);
    assert_eq!(
        (got.map(|g| g.0), share_changed(&before, &share)),
        (Some(201), vec!["dashboards.json".to_string()]),
        "本文が書くのに足りない"
    );
}

#[test]
fn routes_table_scoped_rows_keep_the_default_to_developers() {
    // 表の Scoped（行の範囲で書ける人が決まる道。preset_rows::Who::gate）: 全員の既定（共通デフォルト）・全員（共通）・他人の行（ID）の
    // 行を置いた場面で、閲覧のみの一般ユーザーが番号の道（直す・消す）を当てると 403 で断られ、ファイルは変わらない。開発者・全編集可の PC
    // では全員の既定・全員の行を断らない（試験が空回りしない。他人の行は開発者でも書けない）。番号の無い道（足す・隠す・すぐ組む）は、
    // 範囲を「全員の既定」にして送っても通らない（2xx にならない）
    use crate::routes::{sample, Layer, Perm, ROUTES};
    // 道の頭 → 書くマスタと行の元（どの Scoped の道もどれかに当たる）
    let kinds = [
        ("/api/card-forms", "dashboards", "card:lotlist:既定の表"),
        ("/api/dashboard-sets", "dashboards", "dashset"),
        ("/api/dashboards", "dashboards", "dash"),
        ("/api/views", "dashboards", "view:lotlist:既定の表"),
        ("/api/pivot-presets", "pivot_presets", "lotlist:既定の表"),
        ("/api/pivot-quick", "pivot_quick", "lotlist:既定の表"),
    ];
    let body = json!({"name": "全員の既定2", "source": "lotlist:既定の表", "target": "lotlist:既定の表", "scope": "default", "standard": true, "body": {}, "keys": ["x"], "rev": 1}).to_string();
    let down = || -> Result<Value, String> { Err("中身（Python）が答えません".into()) };
    let mut bad = vec![];
    let (mut numbered, mut whole) = (0, 0);
    for d in ROUTES.iter().filter(|d| d.layer == Layer::Lot && matches!(d.perm, Perm::Scoped)) {
        let Some((_, master, src)) =
            kinds.iter().find(|(h, _, _)| d.rule == *h || d.rule.starts_with(&format!("{h}/")) || d.rule.starts_with(&format!("{h}-")))
        else {
            bad.push(format!("{} {}: どのマスタに書く道か、この試験の表に無い", d.method, d.rule));
            continue;
        };
        let p = sample(d.rule);
        let numbered_route = d.rule.contains("<int:item_id>");
        // 番号の無い道は置いた行の範囲によらないので、全員の既定の 1 つだけ
        let scopes: &[(&str, &str)] = if numbered_route {
            &[("共通デフォルト", ""), ("共通", ""), ("ID", "someone-else")]
        } else {
            &[("共通デフォルト", "")]
        };
        for &(scope, owner) in scopes {
            for (role, edit) in [("一般ユーザー", "閲覧のみ"), ("開発者", "全編集可")] {
                let (_w, lot, share) = routes_scene("scoped", role, edit);
                let row = json!({"id": 1, "名前": "置いた行", "元": src, "範囲": scope, "ログインID": owner, "標準": "", "中身": "{}", "備考": "", "rev": 1});
                std::fs::write(share.join(format!("{master}.json")), json!({"schema": 1, "revision": 4, "rows": [row]}).to_string())
                    .unwrap();
                let before = share_files(&share);
                let got = lot.handle_body_with(d.method, &p, "", body.as_bytes(), &down);
                let forbidden = matches!(&got, Some((403, v)) if v["kind"] == "forbidden");
                let passed = matches!(&got, Some((st, _)) if *st < 300);
                match (numbered_route, role == "開発者") {
                    (true, false) if !forbidden => bad.push(format!("閲覧のみ {} {p}: {scope} の行を断らない: {got:?}", d.method)),
                    (true, true) if forbidden && scope != "ID" => {
                        bad.push(format!("開発者 {} {p}: {scope} の行を断った（試験が空回り）: {got:?}", d.method))
                    }
                    (false, false) if passed => bad.push(format!("閲覧のみ {} {p}: 全員の既定に足せた: {got:?}", d.method)),
                    _ => {}
                }
                if role != "開発者" {
                    let kept = share_changed(&before, &share);
                    if !kept.is_empty() {
                        bad.push(format!("閲覧のみ {} {p}（{scope}）: 置き場のファイルが変わった: {kept:?}", d.method));
                    }
                    if numbered_route {
                        numbered += 1
                    } else {
                        whole += 1
                    }
                }
            }
        }
    }
    assert!(numbered >= 30 && whole >= 5, "Scoped の道 × 範囲が少ない: 番号 {numbered}・番号なし {whole}");
    assert!(bad.is_empty(), "{} 本:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn routes_table_no_undeclared_route() {
    // 表に無い道に窓が答えない（道の決め忘れを止める）: 開発者の PC の場面で、候補の道（src の "/api/…" の字・同じファイルの "/api/…" の字に
    // 同じファイルの "/…" の字を足した道・表の見本の道・見本に /x を足した道）を 4 つの方法で handle_body に当て、答えた（方法, 道）は
    // 表の Lot の行に当たる（百分率符号は戻して探す）。先の層が答える道（routes::SHADOWED）は、後の層の係が答えても許す。
    // 係の route_of に新しい道を足して表に書き忘れると、ここで止まる
    use crate::routes::{find, sample, Layer, ROUTES, SHADOWED};
    let (_w, lot, _share) = routes_scene("und", "開発者", "全編集可");
    let lit = regex::Regex::new(r#""(/api/[^"\s{}]*)""#).unwrap();
    let mut cands = std::collections::BTreeSet::new();
    fn rs_files(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                rs_files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let mut files = vec![];
    rs_files(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    // 係は自分の道の頭（"/api/views"）を外し、残りを同じファイルの字（"/plan"）で当てる形が多いので、同じファイルの頭 ＋ 残りの字も候補にする
    let tail = regex::Regex::new(r#""(/[A-Za-z0-9_./-]{1,40})""#).unwrap();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        let heads: Vec<String> = lit.captures_iter(&text).map(|c| c[1].split('?').next().unwrap().to_string()).collect();
        let tails: std::collections::BTreeSet<&str> =
            tail.captures_iter(&text).map(|c| c.get(1).unwrap().as_str()).filter(|t| !t.starts_with("/api/")).collect();
        for h in &heads {
            cands.insert(h.clone());
            if !h.ends_with('/') {
                cands.extend(tails.iter().map(|t| format!("{h}{t}")));
            }
        }
    }
    for d in ROUTES {
        cands.insert(sample(d.rule));
        cands.insert(format!("{}/x", sample(d.rule)));
    }
    assert!(cands.len() >= 300, "候補の道が少ない: {}", cands.len());
    let mut bad = vec![];
    let mut answered = 0;
    for p in &cands {
        for m in ["GET", "POST", "PUT", "DELETE"] {
            if routes_ask(&lot, m, p).is_none() {
                continue;
            }
            answered += 1;
            let q = crate::body::unquote(p);
            let ok = match find(m, &q) {
                Some(d) if d.layer == Layer::Lot => true,
                Some(d) => SHADOWED.iter().any(|(sm, sr, _)| *sm == m && *sr == d.rule),
                None => false,
            };
            if !ok {
                bad.push(format!("{m} {p}: 窓が答えるのに表の Lot の行に当たらない（表 {:?}）", find(m, &q).map(|d| (d.rule, d.layer))));
            }
        }
    }
    assert!(answered >= 150, "答えた道が少ない: {answered}");
    assert!(bad.is_empty(), "{} 本:\n{}", bad.len(), bad.join("\n"));
}
