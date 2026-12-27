//! 窓が焼く係（tests/common/bake.rs。版 3.115.0）そのものの試験: 変異で落ちること（窓の答えを 1 字変える・範囲の外を変える・
//! そろえる決まりを外す）と、場面の宣言の写しと作り直しが同じ形に戻ること。
//! 本の焼いた表（tests/baked/*.json）は使わず、ここで作った小さな表で見る。

mod common;

use common::bake::{diff_tol, materialize, read_today, settle, settle_with, snapshot, unpack_table, Bake, Ctx, Mode};
use serde_json::{json, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};

fn table(answers: Value, routes: Value) -> Value {
    json!({"book": "selftest", "os": "posix", "oracle": {"steps": []}, "scene": {"files": {}, "dirs": {}, "links": {}, "blobs": {}},
           "answers": answers, "routes": routes, "sources": {}})
}

fn finished(bk: Bake) -> Result<(), String> {
    catch_unwind(AssertUnwindSafe(|| bk.finish()))
        .map_err(|e| e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())
}

#[test]
fn a_one_character_change_in_the_window_answer_is_caught() {
    let base = common::work("bake-one-char");
    let t =
        table(json!({"k": {"status": 200, "json": {"a": "窓の答え", "updated_at": "2001-01-01T00:00:00"}}}), json!({"k": "GET /api/x"}));
    let same = |text: &str| {
        let mut bk = Bake::with("selftest", "selftest", Mode::Baked, vec![], Some(t.clone()), &base);
        // 焼いた表と比べる形を明示する（Windows は焼いた表と比べない決め〈nt の上書きは 2 版目〉なので、ここで比べる形にする）
        bk.check = true;
        let _ = bk.table_oracle();
        bk.note("k", "GET /api/x", &json!({"status": 200, "json": {"a": text, "updated_at": "2001-01-01T00:00:00"}}));
        finished(bk)
    };
    assert!(same("窓の答え").is_ok(), "同じ答えは通る");
    let e = same("窓の答へ").expect_err("1 字変えた答えは落ちる");
    assert!(e.contains("焼いた表と違う"), "{e}");
}

#[test]
fn a_scoped_bless_refuses_changes_outside_the_scope() {
    let base = common::work("bake-scope");
    let out = base.join("out");
    let t =
        table(json!({"a": {"status": 200, "json": 1}, "b": {"status": 200, "json": 2}}), json!({"a": "GET /api/x", "b": "POST /api/y"}));
    let run = |a: i64, b: i64| {
        let mut bk = Bake::with("selftest", "selftest", Mode::BlessScope, vec!["POST /api/y".into()], Some(t.clone()), &base);
        bk.out = Some(out.clone());
        let _ = bk.table_oracle();
        bk.note("a", "GET /api/x", &json!({"status": 200, "json": a}));
        bk.note("b", "POST /api/y", &json!({"status": 200, "json": b}));
        finished(bk)
    };
    let e = run(9, 2).expect_err("範囲の外（GET /api/x）が変わったら書かない");
    assert!(e.contains("範囲") && !out.join("selftest.json").exists(), "{e}");
    run(1, 9).expect("範囲の中だけが変わったら書く");
    let w: Value = serde_json::from_slice(&std::fs::read(out.join("selftest.json")).unwrap()).unwrap();
    assert_eq!(w["answers"]["b"]["json"], 9);
    assert_eq!(w["answers"]["a"]["json"], 1);
}

/// 範囲を決めた焼き直しは、許す幅の内で前と同じ歩（@T の秒の揺れ）を前の答えのまま書く（版 3.132.0。採点「焼いた表を小さくする」の
/// first_fixes 2: 前は範囲の外の歩も今回の秒で書き換え、差分に出た）。幅を超えた揺れは範囲の外なら書かない
#[test]
fn a_scoped_bless_keeps_old_answers_within_the_tolerance() {
    let base = common::work("bake-scope-tol");
    let out = base.join("out");
    let t = table(
        json!({"a": {"status": 200, "json": {"at": "@T(-Ts|-22)"}}, "b": {"status": 200, "json": 2}}),
        json!({"a": "GET /api/x", "b": "POST /api/y"}),
    );
    let run = |secs: i64| {
        let mut bk = Bake::with("selftest", "selftest", Mode::BlessScope, vec!["POST /api/y".into()], Some(t.clone()), &base);
        bk.out = Some(out.clone());
        let _ = bk.table_oracle();
        bk.note("a", "GET /api/x", &json!({"status": 200, "json": {"at": format!("@T(-Ts|{secs})")}}));
        bk.note("b", "POST /api/y", &json!({"status": 200, "json": 9}));
        finished(bk)
    };
    run(-17).expect("幅の内の揺れは範囲の外でも変わっていない");
    let w = unpack_table(&serde_json::from_slice(&std::fs::read(out.join("selftest.json")).unwrap()).unwrap());
    assert_eq!(w["answers"]["a"]["json"]["at"], "@T(-Ts|-22)", "前の答えのまま");
    assert_eq!(w["answers"]["b"]["json"], 9, "範囲の中は今回の答え");
    let _ = std::fs::remove_file(out.join("selftest.json"));
    let e = run(-22 - 2 * common::bake::TOL).expect_err("幅を超えた揺れは範囲の外の変わり");
    assert!(e.contains("範囲") && !out.join("selftest.json").exists(), "{e}");
}

/// 利用者の別（root・root でない利用者）は Bake の欄で決まり、試験を流している利用者に左右されない（版 3.115.0 の CI の直し: root でない
/// runner では上の試験が本の答えを変えず variants.user にだけ書いて落ちた）。"user" では本の答えを変えず、違う歩だけを variants.user に持ち、
/// 比べる・範囲を確かめる相手も variants.user を重ねた答え
#[test]
fn the_user_variant_is_chosen_by_the_field_not_by_who_runs_the_test() {
    let base = common::work("bake-variant");
    let out = base.join("out");
    let mut t =
        table(json!({"a": {"status": 200, "json": 1}, "b": {"status": 200, "json": 2}}), json!({"a": "GET /api/x", "b": "POST /api/y"}));
    t["variants"] = json!({"user": {"b": {"status": 200, "json": 5}}});
    let bake = |mode: Mode, variant: &'static str| {
        let mut bk = Bake::with("selftest", "selftest", mode, vec!["POST /api/y".into()], Some(t.clone()), &base);
        assert_eq!(bk.variant, "root", "with は流している利用者によらず root");
        bk.variant = variant;
        bk.out = Some(out.clone());
        bk.check = true;
        let _ = bk.table_oracle();
        bk
    };
    let run = |mode: Mode, variant: &'static str, a: i64, b: i64| {
        let mut bk = bake(mode, variant);
        bk.note("a", "GET /api/x", &json!({"status": 200, "json": a}));
        bk.note("b", "POST /api/y", &json!({"status": 200, "json": b}));
        finished(bk)
    };
    // 焼いた表と比べる: root は本の答え、user は variants.user を重ねた答え
    run(Mode::Baked, "root", 1, 2).expect("root は本の答え");
    run(Mode::Baked, "user", 1, 5).expect("user は variants.user の答え");
    assert!(run(Mode::Baked, "user", 1, 2).is_err(), "user で本の答えは食い違い");
    // 範囲を決めた焼き直し（user）: variants.user と同じなら範囲の外も変わっていない
    assert!(run(Mode::BlessScope, "user", 3, 5).expect_err("範囲の外").contains("範囲"));
    run(Mode::BlessScope, "user", 1, 7).expect("範囲の中だけが変わったら書く");
    let w: Value = serde_json::from_slice(&std::fs::read(out.join("selftest.json")).unwrap()).unwrap();
    assert_eq!(w["answers"]["b"]["json"], 2, "user は本の答えを変えない");
    assert_eq!(w["variants"]["user"]["b"]["json"], 7, "違う歩だけを variants.user に");
    assert!(w["variants"]["user"].get("a").is_none(), "同じ歩は variants.user に持たない");
    // 同じ表を root で焼き直すと本の答えが替わり、variants.user は残す
    run(Mode::BlessScope, "root", 1, 8).expect("root の範囲の中");
    let w: Value = serde_json::from_slice(&std::fs::read(out.join("selftest.json")).unwrap()).unwrap();
    assert_eq!(w["answers"]["b"]["json"], 8);
    assert_eq!(w["variants"]["user"]["b"]["json"], 5, "root の焼き直しは variants.user を変えない");
}

/// 場面の SQLite のファイルは、作った SQLite の版によらない形で比べる（版 3.115.0 の PR #115 の CI の直し: 場面を作る側の
/// SQLite の版が手元〈3.53.1〉と CI で違い、頭の版の番号のバイトだけで「場面のフォルダが表の宣言と違う」になった）。
/// 版の番号と変更の数が違うだけなら同じ・行の値・表の定義・ページの大きさが違えば違う・SQLite として開けない物はバイトのまま
#[test]
fn sqlite_files_in_a_scene_are_compared_by_content_not_by_the_library_version() {
    use common::bake::{decl_cmp, sqlite_logical};
    let base = common::work("bake-sqlite");
    let make = |name: &str, sql: &str| -> Vec<u8> {
        let p = base.join(name);
        let c = rusqlite::Connection::open(&p).unwrap();
        c.execute_batch(sql).unwrap();
        drop(c);
        std::fs::read(&p).unwrap()
    };
    let sql = "CREATE TABLE t(a, b); INSERT INTO t VALUES (1, 'あ'), (2.5, x'00ff'), (NULL, 'い'); PRAGMA user_version = 7;";
    let a = make("a.sqlite3", sql);
    // 別の版の SQLite が書いた形: 版の番号（96〜99）・その版が数えた変更の数（92〜95）・変更の数（24〜27）だけが違う
    let mut other = a.clone();
    other[96..100].copy_from_slice(&3_045_001u32.to_be_bytes());
    other[92..96].copy_from_slice(&9u32.to_be_bytes());
    other[24..28].copy_from_slice(&9u32.to_be_bytes());
    assert_ne!(a, other);
    let b64 = |b: &[u8]| {
        use std::fmt::Write;
        let t = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".as_bytes();
        let mut out = String::new();
        for ch in b.chunks(3) {
            let n = (ch[0] as u32) << 16 | (*ch.get(1).unwrap_or(&0) as u32) << 8 | *ch.get(2).unwrap_or(&0) as u32;
            for (i, sh) in [18, 12, 6, 0].iter().enumerate() {
                let _ = write!(out, "{}", if i <= ch.len() { t[(n >> sh & 63) as usize] as char } else { '=' });
            }
        }
        out
    };
    let scene =
        |b: &[u8]| json!({"files": {"d/x.sqlite3": {"blob": "k"}}, "dirs": {"d": {}}, "links": {}, "blobs": {"k": {"b64": b64(b)}}});
    assert_eq!(decl_cmp(&scene(&a)), decl_cmp(&scene(&other)), "版の番号と変更の数だけが違うファイルは同じ場面");
    assert!(decl_cmp(&scene(&a))["files"]["d/x.sqlite3"]["blob"]["sqlite"]["rows"]["t"].as_array().is_some_and(|r| r.len() == 3));
    // 中身が違えば違う: 行の値・表の定義・user_version・ページの大きさ
    for (what, sql2) in [
        ("行の値", sql.replace("'い'", "'う'")),
        ("行の数", sql.replace(", (NULL, 'い')", "")),
        (
            "表の定義",
            sql.replace("t(a, b)", "t(a, b, c)")
                .replace("'あ')", "'あ', 1)")
                .replace("x'00ff')", "x'00ff', 1)")
                .replace("'い')", "'い', 1)"),
        ),
        ("user_version", sql.replace("= 7", "= 8")),
        ("ページの大きさ", format!("PRAGMA page_size = 8192; {sql}")),
    ] {
        let c = make(&format!("{what}.sqlite3"), &sql2);
        assert_ne!(decl_cmp(&scene(&a)), decl_cmp(&scene(&c)), "{what} が違えば違う場面");
    }
    // SQLite として開けない物（頭だけ SQLite）と SQLite でない物はバイトのまま比べる
    let mut broken = b"SQLite format 3\0".to_vec();
    broken.extend(std::iter::repeat_n(0xAAu8, 200));
    assert!(sqlite_logical(&broken).is_none() && sqlite_logical(b"plain").is_none());
    let mut broken2 = broken.clone();
    broken2[150] = 0xAB;
    assert_ne!(decl_cmp(&scene(&broken)), decl_cmp(&scene(&broken2)));
}

/// 錠の「あと約 n 秒」は、焼いた表との比べでも差 1 までを同じとみなす（版 3.115.0 の PR #115 の CI の直し: 期限は秒まで・今は小数なので、
/// 錠を置いた時刻の秒の端数で同じ錠が 20 にも 19 にもなる）。差 2・持ち主の名前・ほかの数・ほかの言葉の数は許さない
#[test]
fn the_seconds_left_on_a_lock_may_differ_by_one_and_nothing_else() {
    let ans = |who: &str, n: i64| json!({"err": {"error": format!("{who} がマスタを保存中です（あと約{n}秒）。少し待つと保存できます。"), "holder_pc": "PC1", "kind": "locked", "remaining": n}, "status": 409});
    assert!(diff_tol(&ans("PC1／u1", 20), &ans("PC1／u1", 19), "k").is_none(), "20 と 19 は同じ");
    assert!(diff_tol(&ans("PC1／u1", 14), &ans("PC1／u1", 15), "k").is_none(), "14 と 15 は同じ");
    assert!(diff_tol(&ans("PC1／u1", 20), &ans("PC1／u1", 18), "k").is_some(), "差 2 は違う");
    assert!(diff_tol(&ans("PC1／u1", 20), &ans("PC1／u1", 5), "k").is_some());
    assert!(diff_tol(&ans("PC1／u1", 20), &ans("PC2／u1", 20), "k").is_some(), "持ち主が違えば違う");
    assert!(diff_tol(&ans("PC1／u1", 20), &ans("PC2／u1", 19), "k").is_some());
    // 言葉は同じで数だけ・数は同じで言葉だけが違う形も、それぞれ見る
    let mut only_num = ans("PC1／u1", 20);
    only_num["err"]["remaining"] = json!(17);
    assert!(diff_tol(&ans("PC1／u1", 20), &only_num, "k").is_some(), "鍵 remaining の差 3");
    only_num["err"]["remaining"] = json!(19);
    assert!(diff_tol(&ans("PC1／u1", 20), &only_num, "k").is_none());
    // ほかの鍵の数・ほかの言葉の数は 1 つ違っても違う
    assert!(diff_tol(&json!({"status": 409, "left": 20}), &json!({"status": 409, "left": 19}), "k").is_some());
    assert!(diff_tol(&json!({"n": {"remaining2": 20}}), &json!({"n": {"remaining2": 19}}), "k").is_some());
    assert!(diff_tol(&json!("あと 20 秒で閉じます"), &json!("あと 19 秒で閉じます"), "k").is_some());
    assert!(diff_tol(&json!("写した 5/11（あと約20秒）"), &json!("写した 6/11（あと約20秒）"), "k").is_some(), "ほかの数は比べる");
    // 「あと約 n 秒」が片方にしか無い・数が 2 つあって片方が離れている
    assert!(diff_tol(&json!("保存中です（あと約20秒）。"), &json!("保存中です。"), "k").is_some());
    assert!(diff_tol(&json!("あと約20秒・あと約3秒"), &json!("あと約19秒・あと約3秒"), "k").is_none());
    assert!(diff_tol(&json!("あと約20秒・あと約3秒"), &json!("あと約19秒・あと約9秒"), "k").is_some());
}

/// 今から secs 秒ずれた地方時の日時の字（fmt の形）
fn at(secs: i64, fmt: &str) -> String {
    (chrono::Local::now().naive_local() + chrono::Duration::seconds(secs)).format(fmt).to_string()
}

fn now_epoch() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64()
}

#[test]
fn only_times_near_now_are_settled_and_their_shape_and_value_are_kept() {
    // 採点の割れ 1（版 3.115.0 の作った後の直し）: 遠い固定の日時・日時でない字・遠い数・ポートはそのまま比べる。今に近い時刻は形と今からの秒で比べる
    let base = common::work("bake-near");
    let ctx = Ctx::new(&base);
    let differ = |a: Value, b: Value, why: &str| {
        let (x, y) = (settle(&a, &ctx, &[]), settle(&b, &ctx, &[]));
        assert!(diff_tol(&x, &y, "").is_some(), "{why}: {x} / {y}");
    };
    let same = |a: Value, b: Value, why: &str| {
        let (x, y) = (settle(&a, &ctx, &[]), settle(&b, &ctx, &[]));
        assert!(diff_tol(&x, &y, "").is_none(), "{why}: {x} / {y}");
    };
    differ(json!({"v": "2020-01-01 08:00"}), json!({"v": "2020-01-01 09:00"}), "遠い固定の日時は時刻まで比べる（場面の作業実績の見本）");
    differ(json!({"v": "2020-01-01 08:00"}), json!({"v": "1920-01-01 08:00"}), "変異 M2: 見本の日時の年を替える");
    differ(json!({"at": at(-60, "%Y-%m-%dT%H:%M")}), json!({"at": "壊れた字"}), "時刻の鍵でも日時でない字はそのまま");
    differ(json!({"mtime": 1.7e9}), json!({"mtime": 1.8e9}), "遠い更新時刻の数");
    differ(json!({"u": "http://127.0.0.1:8080/x"}), json!({"u": "http://127.0.0.1:9/x"}), "作り物のサーバーでないポート");
    // 変異 M1: 切断の指示の at を、読んだ字のまま返さず「年-月-日T時:分:秒」に書き直す（小数と時差が消える）
    let raw = format!("{}.123456+09:00", at(-30, "%Y-%m-%dT%H:%M:%S"));
    differ(json!({"at": raw.clone()}), json!({"at": at(-30, "%Y-%m-%dT%H:%M:%S")}), "変異 M1: 今に近い時刻の形が替わる");
    differ(
        json!({"at": at(-30, "%Y-%m-%dT%H:%M:%S")}),
        json!({"at": at(-30 - 7200, "%Y-%m-%dT%H:%M:%S")}),
        "今に近い時刻でも 2 時間ずれれば違う",
    );
    same(
        json!({"at": raw}),
        json!({"at": format!("{}.654321+09:00", at(-90, "%Y-%m-%dT%H:%M:%S"))}),
        "今に近い時刻は同じ形で秒の差が TOL の内なら同じ",
    );
    differ(json!({"t": now_epoch()}), json!({"t": now_epoch() - 30.0}), "時刻の鍵でない数はそのまま");
    same(json!({"at": now_epoch()}), json!({"at": now_epoch() - 40.0}), "時刻の鍵の今に近い数");
    differ(json!({"at": now_epoch()}), json!({"at": now_epoch() - 4000.0}), "時刻の鍵の数でも秒の差が TOL を超えれば違う");
}

#[test]
fn a_fixed_date_in_the_baked_table_still_matches_when_that_day_comes_near() {
    // 版 3.201.0: 場面の固定の日付（作り物の予定表の 2026/12/30）は、焼いた日には遠いので表に字のまま残る。その日が近づいても同じ答えは同じ・
    // 1 日や 2 時間ずれた答えは違う（変異: read_today を素通しにすると、近い日の同じ答えが落ちる）
    let base = common::work("bake-fixed-date");
    let ctx = Ctx::new(&base);
    let (day, hour) = (24 * 3600, 3600);
    for ahead in [-3 * day, -day, 0, day, 3 * day, 10 * day] {
        for shape in ["%Y/%m/%d %H:%M:%S", "%Y-%m-%d"] {
            let baked = json!({"v": at(ahead, shape)});
            let differs = |got: String| diff_tol(&read_today(&baked, &[]), &settle(&json!({"v": got}), &ctx, &[]), "").is_some();
            assert!(!differs(at(ahead, shape)), "{ahead} 秒先の固定の日付（{shape}）");
            assert!(differs(at(ahead + day, shape)), "1 日ずれた答え（{shape}）");
            assert!(shape.len() < 10 || differs(at(ahead + 2 * hour, shape)), "2 時間ずれた答え");
        }
        // 時刻の鍵の数（更新時刻）も同じ
        let (t, epoch) = (now_epoch() + ahead as f64, |x: f64| json!({"at": x}));
        let differs = |got: f64| diff_tol(&read_today(&epoch(t), &[]), &settle(&epoch(got), &ctx, &[]), "").is_some();
        assert!(!differs(t) && differs(t + 2.0 * hour as f64), "{ahead} 秒先の固定の更新時刻の数");
    }
}

#[test]
fn only_the_work_folder_and_named_users_are_replaced() {
    // 採点の割れ 3・9: 一時フォルダの字は置き換えない（答え合わせ役の固定の「/tmp/x/../y」を混ぜない）・段の境の前後を見る・
    // 区切りの作業フォルダより上は @ABOVE 1 つ・利用者の名前は名前を書く欄だけ
    let base = common::work("bake-paths");
    let ctx = Ctx::new(&base);
    let w = base.to_string_lossy().into_owned();
    let tmp = std::env::temp_dir().to_string_lossy().trim_end_matches('/').to_string();
    assert_eq!(settle(&json!("/tmp/x/../y"), &ctx, &[]), json!("/tmp/x/../y"));
    assert_eq!(settle(&json!(format!("{tmp}/other")), &ctx, &[]), json!(format!("{tmp}/other")));
    assert_eq!(settle(&json!(format!("{w}/a")), &ctx, &[]), json!("@WORK/a"));
    assert!(!settle(&json!(format!("/x{w}/a")), &ctx, &[]).to_string().contains("@WORK"), "前が道の続きなら置き換えない");
    assert!(!settle(&json!(format!("{w}2/a")), &ctx, &[]).to_string().contains("@WORK"), "後ろが道の続きなら置き換えない");
    // 置き換えた後の区切りは「/」（Windows の「\」も）
    assert_eq!(settle(&json!(format!("{w}\\s0\\a")), &ctx, &[]), json!("@WORK/s0/a"));
    let deep = json!([{"name": "/", "path": "/"}, {"name": "tmp", "path": tmp}, {"name": "x", "path": w}, {"name": "a", "path": format!("{w}/a")}]);
    assert_eq!(
        settle(&deep, &ctx, &[]),
        json!([{"name": "@ABOVE", "path": "@ABOVE"}, {"name": "x", "path": "@WORK"}, {"name": "a", "path": "@WORK/a"}]),
        "作業フォルダの深さに頼らない"
    );
    if let Some(u) = common::bake::os_user() {
        let v = settle(&json!({"login": u, "name": u, "updated_by": {"login": u, "pc": "PC-1"}}), &ctx, &[]);
        assert_eq!(v, json!({"login": "@USER", "name": u, "updated_by": {"login": "@USER", "pc": "PC-1"}}), "名前を書く欄だけ");
    }
}

#[test]
fn the_terminal_key_in_the_question_is_kept_without_the_user_and_comes_back() {
    // 版 3.117.2: 答え合わせ役の問い合わせ（表の oracle）に入る名乗りの表（{key, pc}。ops の設定の答え access.who）の鍵が OS の利用者から
    // 作った字そのものなら @USERKEY@ で持ち、作り直す時に今の利用者で作り直す（前は root で焼いた「PC-ORACLE@root」が root でない利用者で古いと読まれた）。
    // 場面が決めた利用者の鍵（PC-1@boss）・pc の違う鍵はそのまま
    let Some(u) = common::bake::os_user() else { return };
    let mine = lotscope_core::bundle::terminal_key(u, "PC-ORACLE");
    let v = json!({"who": {"key": mine, "login": u, "pc": "PC-ORACLE"}, "other": {"key": "PC-1@boss", "pc": "PC-1"},
                   "elsewhere": {"key": mine, "pc": "PC-2"}});
    let kept = common::bake::named_users(&v, "");
    assert_eq!(kept["who"], json!({"key": "@USERKEY@", "login": "@USER@", "pc": "PC-ORACLE"}));
    assert_eq!(kept["other"], v["other"], "場面が決めた利用者の鍵はそのまま");
    assert_eq!(kept["elsewhere"], v["elsewhere"], "となりの pc から作った字でなければそのまま");
    assert_eq!(common::bake::unnamed_users(&kept), v, "作り直すと今の利用者の鍵");
    // 変異: 作り直さない（印のまま窓に渡す）と元に戻らない
    assert_ne!(kept, v);
}

#[test]
fn the_repository_is_the_same_wherever_it_is_checked_out() {
    // 版 3.115.0 の 2 回目の直し: リポジトリの道は @REPO。家の下にある PC（CI の /home/runner/work/…）でも @HOME/… にならない
    let base = common::work("bake-repo");
    let repo = common::bake::repo_root();
    let p = repo.join("program").join("app").join("master_defaults").to_string_lossy().into_owned();
    let raw = common::program().join("app").to_string_lossy().into_owned();
    for home in [None, repo.parent().map(|h| h.to_string_lossy().into_owned()), Some("/".into())] {
        let ctx = Ctx::with_home(&base, home.as_deref());
        assert_eq!(settle(&json!(p), &ctx, &[]), json!("@REPO/program/app/master_defaults"), "家 {home:?}");
        assert_eq!(settle(&json!(raw), &ctx, &[]), json!("@REPO/program/app"), "desktop/.. の書き方も");
    }
}

#[test]
fn baking_fixes_the_time_zone() {
    // 採点の割れ 4: 焼く・比べるときの時差は UTC（答え合わせ役の地方時の日時が PC の時差で違う更新時刻にならない）
    let base = common::work("bake-tz");
    // 本「selftest」の焼いた表は無いので、開いた後に「焼いた表がありません」で落ちる。時差は表を探す前に
    // 決めるので、時差だけを見る（版 3.115.0 の CI の直し: 前は表だけの形で流すとこの試験だけが落ちた）
    let _ = catch_unwind(AssertUnwindSafe(|| Bake::open("selftest", &base)));
    assert_eq!(std::env::var("TZ").as_deref(), Ok("UTC"));
}

#[test]
fn dropping_a_settle_rule_lets_the_wobble_through() {
    let base = common::work("bake-settle");
    let mut ctx = Ctx::new(&base);
    ctx.url("http://127.0.0.1:40123");
    let a = json!({"msg": format!("最後の更新 {}・3 ms", at(-60, "%Y/%m/%d %H:%M")), "url": "http://127.0.0.1:40123/x", "at": now_epoch()});
    let b = json!({"msg": format!("最後の更新 {}・7 ms", at(-120, "%Y/%m/%d %H:%M")), "url": "http://127.0.0.1:40123/x", "at": now_epoch() - 50.0});
    assert!(diff_tol(&settle(&a, &ctx, &[]), &settle(&b, &ctx, &[]), "").is_none(), "決まりを全部当てれば揺れは消える");
    for drop in ["near", "・@MS ms", "at"] {
        assert!(
            diff_tol(&settle_with(&a, &ctx, &[], Some(drop)), &settle_with(&b, &ctx, &[], Some(drop)), "").is_some(),
            "{drop} を外すと揺れが残る"
        );
    }
    assert_eq!(settle(&json!("http://127.0.0.1:40123/x"), &ctx, &[]), json!("@URL/x"), "作り物のサーバーの URL だけ");
    assert_ne!(settle(&json!({"v": "古い表"}), &ctx, &[]), settle(&json!({"v": "古い衣"}), &ctx, &[]));
}

#[test]
fn a_scoped_bless_refuses_steps_vanishing_outside_the_scope() {
    // 採点の割れ 6: 前の表にあって今回の答えに無い歩も、範囲の外なら止める
    let base = common::work("bake-scope-gone");
    let out = base.join("out");
    let t =
        table(json!({"a": {"status": 200, "json": 1}, "b": {"status": 200, "json": 2}}), json!({"a": "GET /api/x", "b": "POST /api/y"}));
    let run = |note_a: bool| {
        let mut bk = Bake::with("selftest", "selftest", Mode::BlessScope, vec!["POST /api/y".into()], Some(t.clone()), &base);
        bk.out = Some(out.clone());
        let _ = bk.table_oracle();
        if note_a {
            bk.note("a", "GET /api/x", &json!({"status": 200, "json": 1}));
        }
        bk.note("b", "POST /api/y", &json!({"status": 200, "json": 9}));
        finished(bk)
    };
    let e = run(false).expect_err("範囲の外の歩が消えたら書かない");
    assert!(e.contains("消えた") && !out.join("selftest.json").exists(), "{e}");
    run(true).expect("範囲の外が同じなら書く");
}

#[test]
fn a_scene_comes_back_from_its_declaration() {
    let base = common::work("bake-scene");
    let (a, b) = (base.join("a"), base.join("b"));
    std::fs::create_dir_all(a.join("share/sub")).unwrap();
    let now = chrono::Local::now().naive_local();
    let lock = format!(r#"{{"acquired_at": "{}", "dir": "{}"}}"#, now.format("%Y-%m-%dT%H:%M:%S"), a.join("share").display());
    std::fs::write(a.join("share/master.lock.json"), &lock).unwrap();
    std::fs::write(a.join("share/sub/old.txt"), "2001-01-01T00:00:00 は遠い時刻").unwrap();
    std::fs::write(a.join("bin.sqlite3"), [0u8, 1, 2, 255, 0, 7]).unwrap();
    let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    std::fs::File::options().write(true).open(a.join("share/sub/old.txt")).unwrap().set_modified(old).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("share/sub", a.join("link")).unwrap();
        std::process::Command::new("mkfifo").arg(a.join("pipe")).status().unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(a.join("bin.sqlite3"), std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    let decl = snapshot(&a, &Ctx::new(&a), &[]);
    let text = decl.to_string();
    assert!(!text.contains(&a.to_string_lossy().into_owned()), "作業フォルダの字は @WORK にする: {text}");
    assert!(text.contains("@NOW("), "今に近い時刻は今からのずれ: {text}");
    assert!(text.contains("2001-01-01T00:00:00"), "遠い時刻はそのまま");
    materialize(&decl, &b, &Ctx::new(&b));
    let again = snapshot(&b, &Ctx::new(&b), &[]);
    let names = |v: &Value, k: &str| v[k].as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    for k in ["files", "dirs", "links"] {
        assert_eq!(names(&decl, k), names(&again, k), "{k}");
    }
    assert_eq!(std::fs::read(b.join("bin.sqlite3")).unwrap(), [0u8, 1, 2, 255, 0, 7], "バイトのまま");
    assert_eq!(std::fs::metadata(b.join("share/sub/old.txt")).unwrap().modified().unwrap(), old, "遠い更新時刻はそのまま");
    let lock_b = std::fs::read_to_string(b.join("share/master.lock.json")).unwrap();
    // 区切りの字はそろえて比べる: Windows では戻す道の根を「/」で書く（`Ctx::unsub`。版 3.117.0）ので、根は「C:/…/b」・
    // 続きは宣言のままの「\share」になる。Windows は「/」も区切りに読むので、指す先は同じ（PR #117 の Windows の CI で、
    // 字をそのまま比べていたこの行が落ちた）
    let slashed = |s: &str| s.replace('\\', "/");
    assert!(slashed(&lock_b).contains(&slashed(&b.join("share").display().to_string())), "道は作った所の字: {lock_b}");
    assert!(!slashed(&lock_b).contains(&slashed(&a.join("share").display().to_string())), "作る前の所の字が残らない: {lock_b}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::{FileTypeExt, PermissionsExt};
        assert!(std::fs::symlink_metadata(b.join("link")).unwrap().file_type().is_symlink());
        assert!(std::fs::symlink_metadata(b.join("pipe")).unwrap().file_type().is_fifo());
        assert_eq!(std::fs::metadata(b.join("bin.sqlite3")).unwrap().permissions().mode() & 0o777, 0o600);
    }
}

// ------------------------------------------------------------------ 版 3.116.0: 詰める形・場面の台本の指紋・測るだけ

/// 詰める → 開く ＝ 元（往復）。参照は中身の指紋で、1 歩が変わってもほかの歩の行（詰めた字）は動かない。参照の先を 1 字変えると、
/// 開いた答えが変わって表との比べが落ちる。印と同じ形の表・長い繰り返しの字も元に戻る
#[test]
fn packing_round_trips_and_references_do_not_move() {
    use common::bake::{pack_table, unpack_table, PACK_MIN, REP_MIN};
    let long = |c: &str| c.repeat(PACK_MIN);
    let big = format!("{{\"k\": \"{}\", \"m\": \"{}\"}}", "あ".repeat(REP_MIN + 10), "ab".repeat(REP_MIN));
    let answers = json!({
        "a": {"status": 200, "json": {"rows": [long("x"), long("y")], "lot": {"n": long("z")}}},
        "b": {"status": 200, "json": {"rows": [long("x"), long("y")], "lot": {"n": long("z")}, "extra": 1}},
        "c": {"status": 200, "json": {"@same": "印と同じ形の表"}},
        "d": {"status": 200, "json": {"body": big.clone(), "again": big}},
    });
    let t = table(answers.clone(), json!({"a": "GET /a", "b": "GET /b", "c": "GET /c", "d": "GET /d"}));
    let packed = pack_table(&t);
    let text = serde_json::to_string(&packed).unwrap();
    assert!(packed["parts"].as_object().is_some_and(|p| !p.is_empty()), "2 回出る部分は parts に置く");
    assert!(text.len() < serde_json::to_string(&t).unwrap().len() / 2, "詰めた表は小さい: {}", text.len());
    assert!(text.contains("\"@rep\"") && text.contains("\"@lit\""), "長い繰り返しの字は作り方・印と同じ形の表は包む");
    assert_eq!(unpack_table(&packed), t, "詰める → 開く ＝ 元");
    assert_eq!(pack_table(&unpack_table(&packed)), packed, "開く → 詰める ＝ 同じ字（焼き直しで差分が出ない）");
    // 1 歩（b）だけを変えても、ほかの歩（a・c・d）の詰めた字と、変わらない部分の参照は動かない
    let mut changed = t.clone();
    changed["answers"]["b"]["json"]["extra"] = json!(2);
    let p2 = pack_table(&changed);
    for k in ["a", "c", "d"] {
        assert_eq!(p2["answers"][k], packed["answers"][k], "歩 {k} の詰めた字が動いた");
    }
    assert_eq!(p2["answers"]["b"]["json"]["rows"], packed["answers"]["b"]["json"]["rows"], "変わらない部分の参照は同じ指紋");
    // 参照の先（parts の中身）を 1 字変えると、開いた答えが変わる
    let mut tampered = packed.clone();
    let key = packed["answers"]["a"]["json"]["lot"]["@same"].as_str().expect("lot は参照").to_string();
    tampered["parts"][key.as_str()]["n"] = json!(long("z").replacen('z', "Z", 1));
    assert_ne!(unpack_table(&tampered)["answers"]["a"], t["answers"]["a"], "参照の先の 1 字の違いは開いた答えに出る");
    // 参照の先が無い表は分かる言葉で落ちる
    let mut broken = packed.clone();
    broken["parts"].as_object_mut().unwrap().remove(&key);
    let e = catch_unwind(AssertUnwindSafe(|| unpack_table(&broken))).expect_err("参照の先が無い");
    let e = e.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(e.contains("parts にありません"), "{e}");
    // 詰めた表でも、窓の答えの 1 字の違いは落ちる（比べるのは開いた後）
    let base = common::work("bake-packed");
    let same = |text: &str| {
        let mut bk = Bake::with("selftest", "selftest", Mode::Baked, vec![], Some(unpack_table(&packed)), &base);
        bk.check = true;
        let _ = bk.table_oracle();
        for k in ["a", "b", "c", "d"] {
            let mut got = answers[k].clone();
            if k == "a" {
                got["json"]["lot"]["n"] = json!(text);
            }
            bk.note(k, &format!("GET /{k}"), &got);
        }
        finished(bk)
    };
    assert!(same(&long("z")).is_ok(), "同じ答えは通る");
    assert!(same(&long("z").replacen('z', "Z", 1)).expect_err("1 字違う").contains("焼いた表と違う"));
}

/// 場面の台本が作るファイルは、表に中身でなく指紋を持つ: 同じ中身なら同じ指紋（SQLite は作った版によらない形）・1 行違えば違う指紋・
/// 宣言から作り直すときは台本の作った物に触らない
#[test]
fn files_made_by_a_scene_script_are_declared_by_their_fingerprint() {
    use common::bake::{made_print, snapshot_with};
    let base = common::work("bake-made");
    let db = |name: &str, rows: &[i64]| {
        let p = base.join(name);
        let _ = std::fs::remove_file(&p);
        let c = rusqlite::Connection::open(&p).unwrap();
        c.execute_batch("CREATE TABLE t (a)").unwrap();
        for r in rows {
            c.execute("INSERT INTO t VALUES (?1)", [r]).unwrap();
        }
        p
    };
    let (a, b, c) = (db("a.sqlite3", &[1, 2, 3]), db("b.sqlite3", &[1, 2, 3]), db("c.sqlite3", &[1, 2, 4]));
    assert_eq!(made_print(&a), made_print(&b), "同じ中身は同じ指紋");
    assert_ne!(made_print(&a), made_print(&c), "1 行違えば違う指紋");
    std::fs::write(base.join("plain.txt"), "中身").unwrap();
    let ctx = Ctx::new(&base);
    let decl = snapshot_with(&base, &ctx, &[], &["a.sqlite3".to_string()]);
    assert_eq!(decl["files"]["a.sqlite3"], json!({"made": made_print(&a)}), "台本の作る物は指紋だけ（中身も更新時刻も持たない）");
    assert!(decl["files"]["b.sqlite3"]["blob"].is_string() && decl["files"]["plain.txt"]["blob"].is_string());
    assert!(!serde_json::to_string(&decl["blobs"]).unwrap().is_empty());
    // 作り直す: 台本の作る物（a）は書かない（台本が先に作る）。ほかは宣言から戻る
    let again = common::work("bake-made-again");
    materialize(&decl, &again, &Ctx::new(&again));
    assert!(!again.join("a.sqlite3").exists() && again.join("b.sqlite3").exists() && again.join("plain.txt").exists());
    for d in [&base, &again] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// 起こしたままの相手（作り物のサーバー）の URL は名前つきの印にそろえる（版 3.117.0）: 覚えた URL そのものは @URL(名前)、種類の付かない
/// 番地:ポートは @ADDR(名前)。ほかのポート・桁の続くポート・別の番地はそのまま（＝窓が別の口へつなぎに行ったら表との比べで落ちる）。
/// 場面の宣言の中の URL も印で持ち、作り直すときに今の URL へ戻す（流すたびに変わるポートを表に持たない）
#[test]
fn urls_of_live_fakes_are_settled_by_name_and_come_back() {
    let base = common::work("bake-urls");
    let mut ctx = Ctx::new(&base);
    ctx.url_named("cm3", "http://127.0.0.1:41234");
    ctx.url_named("site", "http://127.0.0.1:41299/");
    let v = json!({"url": "http://127.0.0.1:41234/api/init", "Host": "127.0.0.1:41234", "ws": "ws://127.0.0.1:41234/devtools",
                   "site": "http://127.0.0.1:41299/LotDspWeb/#/lotdsp", "other": "http://127.0.0.1:41235/x", "longer": "http://127.0.0.1:412345/x",
                   "pre": "10.127.0.0.1:41234", "closed": "http://127.0.0.1:1", "text": "CM3（http://127.0.0.1:41234）に接続できません"});
    let got = settle(&v, &ctx, &[]);
    assert_eq!(
        got,
        json!({"url": "@URL(cm3)/api/init", "Host": "@ADDR(cm3)", "ws": "ws://@ADDR(cm3)/devtools", "site": "@URL(site)/LotDspWeb/#/lotdsp",
               "other": "http://127.0.0.1:41235/x", "longer": "http://127.0.0.1:412345/x", "pre": "10.127.0.0.1:41234",
               "closed": "http://127.0.0.1:1", "text": "CM3（@URL(cm3)）に接続できません"})
    );
    // 覚えていなければそのまま（＝流すたびに変わるポートが表に残り、bless.py --check の指紋の見張りが落とす）
    assert_eq!(settle(&v, &Ctx::new(&base), &[]), v);
    // 場面の宣言: 中身の URL は印で持ち、別のポートで起こした相手の URL に戻る
    let a = base.join("a");
    std::fs::create_dir_all(&a).unwrap();
    std::fs::write(a.join("config.json"), r#"{"schedule": {"cm3_base_url": "http://127.0.0.1:41234"}, "x": "http://127.0.0.1:41235"}"#)
        .unwrap();
    let mut ca = Ctx::new(&a);
    ca.url_named("cm3", "http://127.0.0.1:41234");
    let decl = snapshot(&a, &ca, &[]);
    let text = decl.to_string();
    assert!(text.contains("@URL(cm3)") && !text.contains("41234") && text.contains("41235"), "{text}");
    let b = base.join("b");
    let mut cb = Ctx::new(&b);
    cb.url_named("cm3", "http://127.0.0.1:50001");
    materialize(&decl, &b, &cb);
    assert_eq!(
        std::fs::read_to_string(b.join("config.json")).unwrap(),
        r#"{"schedule": {"cm3_base_url": "http://127.0.0.1:50001"}, "x": "http://127.0.0.1:41235"}"#
    );
}

/// 流す PC の環境変数のうち答えを PC ごとに変える物（プロキシ・TLS の信じる根の置き場）は、試験の頭で外す（版 3.117.0。common::clean_env）。
/// 関係のない変数（名前が _proxy で終わらない）は残す
#[test]
fn proxy_and_cert_variables_are_removed_before_the_tests() {
    // 終わったら（落ちても）置く前の値へ戻す（版 3.117.0 の作った後の直し・割れ 6 (a): 前は TPA_PROXY_LIKE だけを外し、ほかの 4 つを置いたまま
    // 終わって、同じ実行ファイルの後の試験が clean_command を通さずに起こす子に渡った）
    struct Restore(Vec<(&'static str, Option<std::ffi::OsString>)>);
    impl Drop for Restore {
        fn drop(&mut self) {
            for (k, v) in &self.0 {
                // SAFETY: 置いた時と同じ（この実行ファイルのほかの試験はこれらの変数を読まない）
                unsafe {
                    match v {
                        Some(v) => std::env::set_var(k, v),
                        None => std::env::remove_var(k),
                    }
                }
            }
        }
    }
    const SET: [&str; 5] = ["https_proxy", "ALL_PROXY", "npm_config_https_proxy", "SSL_CERT_FILE", "TPA_PROXY_LIKE"];
    let saved: Vec<(&'static str, Option<std::ffi::OsString>)> = SET.iter().map(|k| (*k, std::env::var_os(k))).collect();
    let restore = Restore(saved.clone());
    // SAFETY: この実行ファイルのほかの試験はこれらの変数を読まない（work() が同じく外すだけ）
    unsafe {
        std::env::set_var("https_proxy", "http://127.0.0.1:9");
        std::env::set_var("ALL_PROXY", "http://127.0.0.1:9");
        std::env::set_var("npm_config_https_proxy", "http://127.0.0.1:9");
        std::env::set_var("SSL_CERT_FILE", "/無い/ca.pem");
        std::env::set_var("TPA_PROXY_LIKE", "残す");
    }
    let names = common::pc_env_names();
    for k in ["https_proxy", "ALL_PROXY", "npm_config_https_proxy", "SSL_CERT_FILE"] {
        assert!(names.iter().any(|n| n == k), "{k}: {names:?}");
    }
    assert!(!names.iter().any(|n| n == "TPA_PROXY_LIKE" || n == "PATH"), "{names:?}");
    let mut c = std::process::Command::new(if cfg!(windows) { "cmd" } else { "env" });
    if cfg!(windows) {
        c.args(["/C", "set"]);
    }
    let out = String::from_utf8_lossy(&common::clean_command(&mut c).output().unwrap().stdout).into_owned();
    let has = |k: &str| out.lines().any(|l| l.split('=').next() == Some(k));
    assert!(!has("https_proxy") && !has("ALL_PROXY") && !has("SSL_CERT_FILE") && has("TPA_PROXY_LIKE"), "{out}");
    drop(restore);
    for (k, v) in &saved {
        assert_eq!(&std::env::var_os(k), v, "{k}: 置く前の値へ戻していない");
    }
}

/// 測るだけ（TPA_MEASURE。表と比べない PC〈Windows〉）: 表と違う歩を試験を落とさずに数えて記録に書く
#[test]
fn measuring_counts_the_steps_that_differ_without_failing() {
    let base = common::work("bake-measure");
    let out = base.join("measure");
    let t = table(
        json!({"same": {"status": 200, "json": {"a": 1}}, "differs": {"status": 200, "json": {"a": "posix の答え"}}, "gone": {"status": 200, "json": {}}}),
        json!({"same": "GET /s", "differs": "GET /d", "gone": "GET /g"}),
    );
    let mut bk = Bake::with("selftest", "measured", Mode::Baked, vec![], Some(t.clone()), &base);
    bk.check = false; // 表と比べない PC（Windows）の形
    bk.measure = Some(out.clone());
    bk.note("same", "GET /s", &json!({"status": 200, "json": {"a": 1}}));
    bk.note("differs", "GET /d", &json!({"status": 200, "json": {"a": "nt の答え"}}));
    bk.note("new", "GET /n", &json!({"status": 200, "json": {}}));
    assert!(finished(bk).is_ok(), "測るだけは落とさない");
    let m: Value = serde_json::from_slice(&std::fs::read(out.join("measured.json")).expect("測りの記録")).unwrap();
    assert_eq!((m["steps"].as_u64(), m["tableSteps"].as_u64()), (Some(3), Some(3)));
    let keys: Vec<&str> = m["differing"].as_array().unwrap().iter().map(|x| x["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["differs", "new"], "違う歩と表に無い歩だけ: {m}");
    assert!(m["differing"][0]["diff"].as_str().unwrap().contains("posix の答え"), "{m}");
    assert_eq!(m["missing"], json!(["gone"]), "表にあって答えなかった歩");
    assert_eq!((&m["form"], &m["finished"]), (&json!("table"), &json!(true)), "流した形と、finish まで流れたか: {m}");
    // 表だけの形（Mode::Baked。段 ④ の後の形。版 3.117.0）でも同じ記録を書く（form: table）。試験が finish に届かなくても（表の答えと
    // 比べて途中で落ちても）、手放すとき（Drop）にそこまでの歩を書く
    let mut bk = Bake::with("selftest", "tabled", Mode::Baked, vec![], Some(t.clone()), &base);
    bk.check = false;
    bk.measure = Some(out.clone());
    bk.note("same", "GET /s", &json!({"status": 200, "json": {"a": 1}}));
    bk.note("differs", "GET /d", &json!({"status": 200, "json": {"a": "nt の答え"}}));
    drop(bk);
    let m: Value = serde_json::from_slice(&std::fs::read(out.join("tabled.json")).expect("表だけの形の測りの記録")).unwrap();
    assert_eq!((&m["form"], &m["finished"]), (&json!("table"), &json!(false)), "{m}");
    let keys: Vec<&str> = m["differing"].as_array().unwrap().iter().map(|x| x["key"].as_str().unwrap()).collect();
    assert_eq!((keys, &m["missing"]), (vec!["differs"], &json!(["gone"])), "{m}");
    // 場面を作れなかった表（宣言が Windows で作れない など）は、理由を sceneError に書いてから落ちる
    let mut broken = t.clone();
    broken["scene"] = json!({"files": {"a.txt": {"blob": "無い"}}, "dirs": {}, "links": {}, "blobs": {}});
    let mut bk = Bake::with("selftest", "noscene", Mode::Baked, vec![], Some(broken), &base.join("noscene"));
    bk.check = false;
    bk.measure = Some(out.clone());
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| bk.table_oracle()));
    assert!(r.is_err(), "場面を作れなければ試験は落ちる");
    drop(bk);
    let m: Value = serde_json::from_slice(&std::fs::read(out.join("noscene.json")).expect("場面を作れなかった表の記録")).unwrap();
    assert!(m["sceneError"].is_string() && m["finished"] == false && m["steps"] == 0, "{m}");
    // 比べる PC（check）では測りの記録を書かない（表と違えば今までどおり落ちる）
    let mut bk = Bake::with("selftest", "checked", Mode::Baked, vec![], Some(table(json!({}), json!({}))), &base);
    bk.check = true;
    bk.measure = Some(out.clone());
    assert!(finished(bk).is_ok() && !out.join("checked.json").exists());
}

/// 版 3.116.0 で足したそろえる決まり 2 つは狭い: 画面の指紋（今の program の指紋の字そのものだけ）と、名乗りの鍵（値「端末@利用者」の
/// 終わりが OS の利用者の名前のときだけ）。許す範囲のすぐ外（別の指紋・別の利用者・別の鍵・端末の名前の違い）はそのまま比べる。
/// 決まりを外すと揺れが残る
#[test]
fn the_build_stamp_and_the_terminal_key_are_settled_narrowly() {
    let base = common::work("bake-stamp");
    let ctx = Ctx::new(&base);
    let stamp = common::bake::build_stamp();
    let (ver, hex) = stamp.rsplit_once('-').expect("版-指紋");
    assert!(hex.len() == 12 && hex.chars().all(|c| c.is_ascii_hexdigit()), "{stamp}");
    let page = |s: &str| json!({"html": format!("<meta name=\"tpa-build\" content=\"{s}\"><script src=\"/static/app.js?v={s}\">")});
    let settled = settle(&page(stamp), &ctx, &[]);
    assert_eq!(settled, json!({"html": "<meta name=\"tpa-build\" content=\"@BUILD\"><script src=\"/static/app.js?v=@BUILD\">"}));
    // 別の指紋（同じ版・12 桁）はそろえない＝古い画面・別の program の指紋は表との比べで落ちる
    let other = format!("{ver}-{}", if hex.starts_with('0') { "1".repeat(12) } else { "0".repeat(12) });
    assert_eq!(settle(&page(&other), &ctx, &[]), page(&other), "別の指紋はそのまま");
    assert_ne!(settle_with(&page(stamp), &ctx, &[], Some("@BUILD")), settled, "決まりを外すと指紋の字が残る");
    // 画面の字（指紋のある字）の中のアプリの版（見出しの札）も @VERSION に。別の版・指紋の無い字の中の版はそのまま
    let badge = |s: &str, v: &str| json!({"html": format!("<meta content=\"{s}\"><button>VER{v}</button> 1{v} {v}.1")});
    assert_eq!(
        settle(&badge(stamp, ver), &ctx, &[]),
        json!({"html": format!("<meta content=\"@BUILD\"><button>VER@VERSION</button> 1{ver} {ver}.1")})
    );
    assert_eq!(
        settle(&badge(stamp, "0.0.1"), &ctx, &[])["html"],
        json!("<meta content=\"@BUILD\"><button>VER0.0.1</button> 10.0.1 0.0.1.1")
    );
    assert_eq!(
        settle(&json!({"text": format!("VER{ver} の画面")}), &ctx, &[]),
        json!({"text": format!("VER{ver} の画面")}),
        "指紋の無い字の中の版はそのまま"
    );
    // 名乗りの表の鍵（端末@利用者。使えない字があれば _ にして sha1 の 6 字）
    let Some(u) = common::bake::os_user() else { return };
    let key = lotscope_core::bundle::terminal_key;
    let who = |pc: &str, k: String| json!({"who": {"key": k, "pc": pc}});
    for pc in ["PC-1", "PC 1:北"] {
        assert_eq!(settle(&who(pc, key(u, pc)), &ctx, &[]), who(pc, key("@USER", pc)), "{pc}: 利用者を @USER にして作り直す");
    }
    assert!(key(u, "PC 1:北").contains('-') && key("@USER", "PC 1:北") != key(u, "PC 1:北"), "使えない字の端末は sha1 の 6 字つき");
    assert_ne!(
        settle(&who("PC-1", key(u, "PC-1")), &ctx, &[]),
        settle(&who("PC-2", key(u, "PC-2")), &ctx, &[]),
        "端末の名前の違いは落ちる"
    );
    let stranger = format!("{u}x");
    assert_eq!(settle(&who("PC-1", key(&stranger, "PC-1")), &ctx, &[]), who("PC-1", key(&stranger, "PC-1")), "別の利用者はそのまま");
    // sha1 の 6 字が違う鍵（作り方の誤り）はそろえない＝表との比べで落ちる
    let wrong = format!("{}-000000", key(u, "PC 1:北").rsplit_once('-').unwrap().0);
    assert_eq!(settle(&who("PC 1:北", wrong.clone()), &ctx, &[]), who("PC 1:北", wrong), "違う sha1 はそのまま");
    assert_eq!(settle(&json!({"key": key(u, "PC-1")}), &ctx, &[]), json!({"key": key(u, "PC-1")}), "となりに pc の無い鍵はそのまま");
    assert_eq!(
        settle_with(&who("PC-1", key(u, "PC-1")), &ctx, &[], Some("who.key")),
        who("PC-1", key(u, "PC-1")),
        "決まりを外すと利用者の名前が残る"
    );
}

/// 詰める形の往復は、2 回出る部分の無い表でも、乱数で作った表でも成り立つ（版 3.116.0 の作った後の採点の割れ 4: 前は parts の無い表が
/// 開かれず、長い繰り返しの字・印と同じ形の表が詰めた形のまま残った）
#[test]
fn packing_round_trips_without_repeats_and_for_random_tables() {
    use common::bake::{pack_table, unpack_table, PACK_MIN, REP_MIN};
    // 重なりの無い表に、長い繰り返しの字と、印と同じ形の表
    let t = table(
        json!({"a": {"status": 200, "json": {"body": "い".repeat(REP_MIN + 5), "mark": {"@rep": [1]}, "lit": {"@lit": {"@same": "x"}}}}}),
        json!({"a": "GET /a"}),
    );
    let packed = pack_table(&t);
    assert_eq!(packed["parts"], json!({}), "2 回出る部分が無くても、詰めた表の印として空の parts を付ける");
    assert!(serde_json::to_string(&packed).unwrap().contains("\"@rep\":[["), "長い繰り返しの字は作り方");
    assert_eq!(unpack_table(&packed), t, "重なりの無い表も 詰める → 開く ＝ 元");
    assert_eq!(pack_table(&unpack_table(&packed)), packed);
    // 乱数の表（決めた種。2000 字の境の前後の繰り返しの字・印と同じ形の表・重なる部分木・重ならない部分木）
    let mut seed = 0x2545F4914F6CDD1Du64;
    let mut rnd = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    fn gen(depth: u32, rnd: &mut dyn FnMut(u64) -> u64) -> Value {
        match rnd(if depth > 3 { 5 } else { 9 }) {
            0 => json!(rnd(1000)),
            1 => json!(["あ", "ab", "x"][rnd(3) as usize].repeat((REP_MIN - 3 + rnd(7) as usize) / [1, 2, 1][rnd(3) as usize])),
            2 => json!("字".repeat(rnd(2 * PACK_MIN as u64) as usize)),
            3 => json!({["@same", "@rep", "@lit"][rnd(3) as usize]: rnd(5)}),
            4 => json!({"k": "重なる部分".repeat(PACK_MIN / 4), "n": rnd(2)}),
            5 | 6 => Value::Array((0..rnd(4)).map(|_| gen(depth + 1, rnd)).collect()),
            _ => Value::Object((0..rnd(4)).map(|i| (format!("k{i}"), gen(depth + 1, rnd))).collect()),
        }
    }
    let (mut with_parts, mut without) = (0, 0);
    for i in 0..300 {
        let answers: serde_json::Map<String, Value> = (0..1 + rnd(4)).map(|k| (format!("s{k}"), gen(0, &mut rnd))).collect();
        let routes: serde_json::Map<String, Value> = answers.keys().map(|k| (k.clone(), json!("GET /x"))).collect();
        let t = table(Value::Object(answers), Value::Object(routes));
        let packed = pack_table(&t);
        if packed["parts"].as_object().is_some_and(|p| p.is_empty()) {
            without += 1;
        } else {
            with_parts += 1;
        }
        assert_eq!(unpack_table(&packed), t, "乱数の表 {i}: 詰める → 開く ＝ 元");
        // 書いた字から読み直しても同じ・詰め直しても同じ
        let reread: Value = serde_json::from_str(&common::bake::lines(&packed, 0)).unwrap();
        assert_eq!(unpack_table(&reread), t, "乱数の表 {i}: 書いた字から読み直す");
        assert_eq!(pack_table(&unpack_table(&reread)), packed, "乱数の表 {i}: 詰め直しても同じ字");
    }
    assert!(with_parts >= 50 && without >= 50, "重なりのある表 {with_parts}・無い表 {without} の両方を見る");
}

/// 詰めた表の字は、窓が同じ試験の中で読んだファイルの鍵の順によらない（版 3.132.0 の作った後の直し・割れ 1）。前は、対の無い代用字・
/// 大きな整数のある部分の指紋と字を held::to_text で作り、to_text は窓が読んだファイルの鍵の順（held の ORDER）で表を組むので、
/// 範囲の焼き直しで窓が共有のファイル（鍵が並べた順でない行）を読むと、答えが同じでも範囲の外の歩の parts の指紋が替わった
#[test]
fn packing_does_not_depend_on_key_orders_the_window_has_read() {
    use common::bake::{lines, pack_table};
    use sha2::Digest;
    // 対の無い代用字のある行（鍵が並べた順でない）を窓と同じ形で読む（held::parse は鍵の順を ORDER に覚える＝窓が共有のファイルを読んだ形）
    // 名前は参照にならない長さ（PACK_MIN 以下）・行は参照になる長さ（PACK_MIN より長い）
    let name = format!("n{}", "x".repeat(90));
    let row =
        lotscope_core::held::parse(&format!(r#"{{"zname": "{name}", "id": "r1", "body": "\ud800"}}"#)).expect("対の無い代用字の行を読む");
    assert!(lotscope_core::held::has_lone(&row), "行に対の無い代用字がある");
    assert!(lotscope_core::held::to_text(&row, None).starts_with(r#"{"zname""#), "窓の答えの字は書かれた順（覚えた順）");
    // 2 つの歩に出る（2 回出る部分は parts に置く）
    let t = table(
        json!({"a": {"status": 200, "json": {"rows": [row.clone()]}}, "b": {"status": 201, "json": {"rows": [row]}}}),
        json!({"a": "GET /a", "b": "GET /b"}),
    );
    let text = lines(&pack_table(&t), 0);
    // 表の字と指紋は鍵を並べた順の字（覚えた順でない）
    let sorted = format!(r#"{{"body": "\ud800", "id": "r1", "zname": "{name}"}}"#);
    let print = format!("{:x}", sha2::Sha256::digest(sorted.as_bytes()))[..12].to_string();
    assert!(text.contains(&sorted), "parts の字が窓の覚えた鍵の順になった: {text}");
    assert!(text.contains(&format!("\"{print}\"")), "指紋が窓の覚えた鍵の順の字から取られた: {text}");
    assert!(!text.contains(r#"{"zname""#), "表の字に覚えた順が出た");
}

/// どの焼いた表（詰めた表）も、今の詰める係で詰め直すと今のファイルと同じ字（版 3.132.0 の作った後の直し・割れ 1）。答えの同じ
/// 範囲の焼き直しで範囲の外の parts の指紋が替わる（詰める係と表の字がずれている）のを、焼き直す前に止める。変異: 表の 1 つの
/// 指紋を別の 12 桁に（参照と一緒に）替えると、開いた答えは同じでも落ちる
#[test]
fn every_packed_table_packs_back_to_its_own_bytes() {
    use common::bake::{baked_dir, lines, pack_table, unpack_table};
    fn repacked(text: &str) -> String {
        let t = common::json_keep(text.as_bytes()).expect("表を読む");
        lines(&pack_table(&unpack_table(&t)), 0) + "\n"
    }
    let mut names: Vec<_> = std::fs::read_dir(baked_dir())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    names.sort();
    // 表ごとに糸を分ける（debug の組みで大きい表は 1 つ 15 秒ほど。順に流すと 95 秒）
    let rows: Vec<Option<(String, String, bool, bool)>> = std::thread::scope(|sc| {
        let hs: Vec<_> = names
            .iter()
            .map(|p| {
                sc.spawn(move || {
                    let text = std::fs::read_to_string(p).unwrap();
                    let t = common::json_keep(text.as_bytes()).expect("表を読む");
                    t.get("parts").and_then(Value::as_object)?;
                    let same = repacked(&text) == text;
                    let lone = text.contains("\\ud");
                    Some((p.file_name().unwrap().to_string_lossy().into_owned(), text, same, lone))
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let rows: Vec<_> = rows.into_iter().flatten().collect();
    let (seen, lone) = (rows.len(), rows.iter().filter(|r| r.3).count());
    let bad: Vec<&str> = rows.iter().filter(|r| !r.2).map(|r| r.0.as_str()).collect();
    // 変異に使う表: parts のある小さい表
    let sample = rows.iter().filter(|r| r.1.len() < 200_000).find_map(|r| {
        let t = common::json_keep(r.1.as_bytes()).unwrap();
        t["parts"].as_object().and_then(|m| m.keys().next().cloned()).map(|h| (r.1.clone(), h))
    });
    assert!(bad.is_empty(), "詰め直すと字が替わる表（python program/tools/bless.py --scope で焼き直す前に詰める係を直す）: {bad:?}");
    assert!(seen >= 30 && lone >= 1, "詰めた表 {seen}・対の無い代用字のある表 {lone}");
    // 変異: 指紋を 1 つ替える（parts の鍵と参照の全部。開いた答えは同じ）
    let (text, h) = sample.expect("parts のある表");
    let tampered = text.replace(&format!("\"{h}\""), "\"000000000000\"");
    assert_ne!(tampered, text);
    let (a, b) = (common::json_keep(text.as_bytes()).unwrap(), common::json_keep(tampered.as_bytes()).unwrap());
    assert_eq!(unpack_table(&a), unpack_table(&b), "変異は開いた答えを変えない");
    assert_ne!(repacked(&tampered), tampered, "指紋を替えた表を見逃した");
}

/// この PC の名前（ホスト名）は、表の「pc」の欄の値がホスト名そのもののときだけ @HOST にそろえる（PR #116 の CI の直し: 名乗りを決めて
/// いない場面の答えに焼いた PC の名前が入り、CI の runner で落ちた）。名乗りの鍵も @HOST で作り直す。ほかの端末の名前・ほかの欄の
/// ホスト名はそのまま比べる（窓の名乗りの係が違う名前を答えたら、表との比べで落ちる）。決まりを外すとホスト名が残る
#[test]
fn the_host_name_is_settled_only_in_the_pc_field() {
    let base = common::work("bake-host");
    let ctx = Ctx::new(&base);
    let (Some(host), Some(u)) = (common::bake::host_name(), common::bake::os_user()) else { return };
    let key = lotscope_core::bundle::terminal_key;
    let who = |pc: &str| json!({"who": {"key": key(u, pc), "pc": pc, "source": "ホスト名"}});
    assert_eq!(settle(&who(host), &ctx, &[]), json!({"who": {"key": key("@USER", "@HOST"), "pc": "@HOST", "source": "ホスト名"}}));
    // ほかの名前（窓がホスト名を読み違えた形: 先頭だけ・FQDN）はそのまま
    for other in [format!("{host}x"), format!("{host}.example.invalid"), "PC-ORACLE".to_string()] {
        assert_eq!(settle(&who(&other), &ctx, &[])["who"]["pc"], json!(other), "ほかの名前はそのまま");
        assert_eq!(settle(&who(&other), &ctx, &[])["who"]["key"], json!(key("@USER", &other)));
    }
    // pc でない欄のホスト名・字の中のホスト名はそのまま
    assert_eq!(
        settle(&json!({"name": host, "text": format!("{host} から")}), &ctx, &[]),
        json!({"name": host, "text": format!("{host} から")})
    );
    assert_eq!(settle_with(&who(host), &ctx, &[], Some("@HOST"))["who"]["pc"], json!(host), "決まりを外すとホスト名が残る");
}

#[test]
fn the_scene_file_id_is_the_window_file_id() {
    // 版 3.117.2 の作った後の採点の割れ 2: 場面の @FID(道) を作り直す字（bake::fid_of）は窓のファイルID（lists::file_id）と同じ字で、空でなく、
    // 名前を変えても同じ（名前の変わった HOT を同じファイルID でたどる routes の歩）。前の試験は unix の写しだけで、Windows では空だった。
    // Windows の CI でも流れる（cargo test の bake_selftest）
    let base = common::work("bake-fid");
    let a = base.join("実績_HOT.sqlite3");
    std::fs::write(&a, b"x").unwrap();
    let fid = common::bake::fid_of(&a);
    assert!(!fid.is_empty(), "ファイルID が空（この OS の形が無い）");
    assert_eq!(fid, lotscope_core::lists::file_id(&a), "窓のファイルID と同じ字");
    let b = base.join("実績_HOT_2026.sqlite3");
    std::fs::rename(&a, &b).unwrap();
    assert_eq!(common::bake::fid_of(&b), fid, "名前を変えても同じファイルID");
    assert!(lotscope_core::lists::same_fid(&fid, &lotscope_core::lists::file_id(&b)));
    // 別のファイルは違う ID（握ったままの a の後に作る）
    let c = base.join("実績_BAD.sqlite3");
    std::fs::write(&c, b"y").unwrap();
    assert_ne!(common::bake::fid_of(&c), fid, "別のファイルは違うファイルID");
    assert_eq!(common::bake::fid_of(&base.join("無い.sqlite3")), "", "無いファイルは空");
}

/// Windows の上書きの表（版 3.117.3。tests/baked/nt/<表>.json）: Windows の形（os が nt）は、posix の本の答えに nt の answers を重ねて比べ、
/// skip の歩は流さず、unmade は場面を作れなかった物と同じ並び。Linux の上で Windows の形を選ぶのは本番と同じ口 Bake::apply_os
/// （nt の表をファイルから読む・札で比べるかを決める。版 3.117.3 の作った後の直し・割れ 2: 前は欄を手で書き替え、本番の読み方を通らなかった）
#[test]
fn the_windows_overlay_is_compared_in_the_windows_form() {
    let base = common::work("bake-nt");
    let t = table(
        json!({"same": {"status": 200, "json": {"a": 1}}, "os": {"status": 200, "json": {"error": "Errno 2 No such file or directory"}},
               "posix_only": {"status": 200, "json": {}}}),
        json!({"same": "GET /s", "os": "GET /o", "posix_only": "GET /p"}),
    );
    let win = json!({"status": 200, "json": {"error": "WinError 2 The system cannot find the file specified"}});
    let nt =
        json!({"book": "selftest", "file": "selftest", "answers": {"os": win}, "posix": {"os": "0"}, "skip": ["posix_only"], "unmade": []});
    // 流し方: Windows の形（表だけの形・札が table）。answers は歩ごとの窓の答え、nt は重ねる表
    let ntf = base.join("nt.json");
    let run = |answers: &[(&str, Value)], nt: &Value| {
        std::fs::write(&ntf, nt.to_string()).unwrap();
        let mut bk = Bake::with("selftest", "selftest", Mode::Baked, vec![], Some(t.clone()), &base);
        bk.apply_os("nt", &ntf, "table");
        for (k, v) in answers {
            bk.note(k, "GET /x", v);
        }
        finished(bk)
    };
    let good = [("same", json!({"status": 200, "json": {"a": 1}})), ("os", win.clone())];
    assert!(run(&good, &nt).is_ok(), "{:?}", run(&good, &nt));
    // 変異 1: nt の答えを 1 字変えると、Windows の形で落ちる（posix の答えを返しても落ちる）
    let mut nt1 = nt.clone();
    nt1["answers"]["os"]["json"]["error"] = json!("WinError 2 The system cannot find the file specified!");
    assert!(run(&good, &nt1).unwrap_err().contains("焼いた表と違う"), "nt の答えの 1 字");
    let posix = [("same", json!({"status": 200, "json": {"a": 1}})), ("os", t["answers"]["os"].clone())];
    assert!(run(&posix, &nt).unwrap_err().contains("焼いた表と違う"), "Windows で posix の答え");
    // 変異 2: 流さない歩（skip）を 1 つ消すと、答えなかった歩で落ちる
    let mut nt2 = nt.clone();
    nt2["skip"] = json!([]);
    assert!(run(&good, &nt2).unwrap_err().contains("答えなかった歩"), "skip を消す");
    // 流さない歩を窓が答えたら落ちる（skip が古い）・表に無い歩を skip に書いても落ちる
    let mut more = good.to_vec();
    more.push(("posix_only", json!({"status": 200, "json": {}})));
    assert!(run(&more, &nt).unwrap_err().contains("流さない歩"), "skip の歩を答えた");
    let mut nt3 = nt.clone();
    nt3["skip"] = json!(["posix_only", "無い歩"]);
    assert!(run(&good, &nt3).unwrap_err().contains("表に無い歩: 無い歩"), "skip に知らない歩");
    // 札が measure の本は Windows の形で比べない（測るだけ）・範囲を宣言して焼き直す形も表とは比べない（焼く形。Windows では焼かない）
    std::fs::write(&ntf, nt.to_string()).unwrap();
    for (mode, status) in [(Mode::Baked, "measure"), (Mode::BlessScope, "table")] {
        let mut bk = Bake::with("selftest", "selftest", mode, vec![], Some(t.clone()), &base);
        bk.apply_os("nt", &ntf, status);
        assert!(!bk.check && bk.nt.is_some(), "{mode:?} {status}");
    }
    // nt の表が無い本（違う歩の無い札 table の本）は posix の答えと比べる
    let mut bk = Bake::with("selftest", "selftest", Mode::Baked, vec![], Some(t.clone()), &base);
    bk.apply_os("nt", &base.join("無い.json"), "table");
    assert!(bk.check && bk.nt.is_none());
    // posix の形（Linux）は nt を見ない: 同じ答えで posix の答えと比べる
    let mut bk = Bake::with("selftest", "selftest", Mode::Baked, vec![], Some(t.clone()), &base);
    bk.apply_os("posix", &ntf, "table");
    bk.nt = Some(nt.clone());
    bk.check = true;
    for (k, v) in &good {
        bk.note(k, "GET /x", v);
    }
    assert!(finished(bk).is_err(), "posix の形で Windows の答えは落ちる");
    // Windows の形で焼かない（posix の表を Windows の答えで書き換えない）
    let mut bk = Bake::with("selftest", "selftest", Mode::BlessScope, vec!["all".into()], Some(t.clone()), &base);
    bk.apply_os("nt", &ntf, "table");
    assert!(finished(bk).unwrap_err().contains("Windows では焼きません"));
}

/// Windows で作れない場面の物（unmade）は nt の表と同じ並び: Linux は宣言のどれも作れるので、nt の表に 1 つ書くと「減った」で落ちる。
/// 測りの記録は違う歩の Windows の答え（got）・作れない物・比べた表の指紋を持つ（tools/bless.py --take-nt が取り込む）
#[test]
fn the_unmade_scene_entries_and_the_windows_answers_are_kept() {
    let base = common::work("bake-nt-unmade");
    let mut t = table(json!({"k": {"status": 200, "json": {"a": "posix"}}}), json!({"k": "GET /k"}));
    t["scene"] = json!({"files": {"a.txt": {"blob": "h"}}, "dirs": {}, "links": {}, "blobs": {"h": {"text": "中身"}}});
    let ntf = base.join("nt.json");
    let run = |unmade: Value| {
        std::fs::create_dir_all(&base).unwrap();
        std::fs::write(&ntf, json!({"answers": {}, "posix": {}, "skip": [], "unmade": unmade}).to_string()).unwrap();
        let mut bk = Bake::with("selftest", "selftest", Mode::Baked, vec![], Some(t.clone()), &base.join("s"));
        bk.apply_os("nt", &ntf, "table");
        let _ = bk.table_oracle();
        bk.note("k", "GET /k", &json!({"status": 200, "json": {"a": "posix"}}));
        finished(bk)
    };
    assert!(run(json!([])).is_ok());
    let e = run(json!(["file a.txt"])).unwrap_err();
    assert!(e.contains("Windows で作れない場面の物") && e.contains("減った"), "{e}");
    // 測りの記録（表と比べない形）: got・unmade・tableSha・ntSha
    let out = base.join("measure");
    let mut bk = Bake::with("selftest", "measured-nt", Mode::Baked, vec![], Some(t.clone()), &base.join("m"));
    bk.apply_os("nt", &base.join("無い.json"), "measure");
    bk.measure = Some(out.clone());
    let _ = bk.table_oracle();
    bk.note("k", "GET /k", &json!({"status": 200, "json": {"a": "Windows"}}));
    assert!(finished(bk).is_ok());
    let m: Value = serde_json::from_slice(&std::fs::read(out.join("measured-nt.json")).unwrap()).unwrap();
    assert_eq!(m["differing"][0]["got"], json!({"status": 200, "json": {"a": "Windows"}}), "{m}");
    assert!(m["unmade"].is_array() && m["tableSha"].is_string() && m["ntSha"].is_string(), "{m}");
}

/// Windows で作れない物の決め（版 3.117.3 の作った後の直し・割れ 1）: 権限は持ち主が読めない・書けない物だけ（0o755・0o644 は数えない）・
/// 名前付きパイプ・使えない名前（その下の物も）。os の値で選ぶ（posix は何も数えない）。Linux の上で Windows の形で場面を作ると、
/// 数えた物は作らない
#[test]
fn only_what_windows_cannot_express_is_unmade() {
    use common::bake::{materialize_os, predicted_unmade, windows_bad_name};
    let scene = |files: Value, dirs: Value| json!({"files": files, "dirs": dirs, "links": {}, "blobs": {"h": {"text": "x"}}});
    let ok = scene(
        json!({"a/id": {"blob": "h", "mode": 0o755}, "b.txt": {"blob": "h", "mode": 0o644}, "c": {"blob": "h", "mode": 0o700}}),
        json!({"a": {"mode": 0o755}, "d": {"mode": 0o775}}),
    );
    assert_eq!(predicted_unmade(&ok, "nt"), Vec::<String>::new(), "既定の権限・実行の印だけの場面は 0");
    let bad = scene(
        json!({"z.bin": {"blob": "h", "mode": 0o000}, "ro": {"blob": "h", "mode": 0o444}, "pipe": {"fifo": true}, "改行\nの名前.txt": {"blob": "h"},
               "COM0/x": {"blob": "h"}}),
        json!({"noread": {"mode": 0o000}, "末尾. ": {}}),
    );
    let mut want: Vec<String> = ["mode noread", "dir 末尾. ", "fifo pipe", "file COM0/x", "mode z.bin", "file 改行\nの名前.txt", "mode ro"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    want.sort();
    assert_eq!(predicted_unmade(&bad, "nt"), want, "読めない・書けない権限・名前付きパイプ・使えない名前");
    assert_eq!(predicted_unmade(&bad, "posix"), Vec::<String>::new());
    assert!(
        windows_bad_name("con.txt")
            && windows_bad_name("LPT9")
            && windows_bad_name("a:b")
            && !windows_bad_name("COM10")
            && !windows_bad_name("a b")
    );
    // Windows の形で作ると、数えた物は作らない（Linux の上で）
    let base = common::work("bake-unmade-os");
    let got = materialize_os(&bad, &base, &Ctx::new(&base), "nt");
    assert_eq!(got, predicted_unmade(&bad, "nt"));
    assert!(!base.join("pipe").exists() && !base.join("COM0").exists() && base.join("z.bin").exists());
}

/// 焼いた表の全部の場面を Windows の形の決めで数える: 札が table の本の表はどれも作れない物 0（nt の表が無い本は unmade も空のはず。
/// 版 3.117.3 の作った後の採点の割れ 1: access の 41 件〈0o755〉を数えて、札が table の access が Windows で必ず落ちる形だった）。
/// nt の表がある本は、その unmade と同じ並び
#[test]
fn every_baked_scene_of_a_table_book_is_made_on_windows() {
    use common::bake::{baked_dir, nt_dir, predicted_unmade, unpack_table, windows_status};
    let mut seen = 0;
    for e in std::fs::read_dir(baked_dir()).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(file) = name.strip_suffix(".json") else { continue };
        if ["books", "settle"].contains(&file) {
            continue;
        }
        let book = file.split('.').next().unwrap();
        let t = unpack_table(&common::json_keep(&std::fs::read(e.path()).unwrap()).unwrap());
        let got = predicted_unmade(&t["scene"], "nt");
        let want: Vec<String> = std::fs::read(nt_dir().join(&name))
            .ok()
            .and_then(|b| common::json_keep(&b))
            .and_then(|n| {
                n["unmade"]
                    .as_array()
                    .map(|a| a.iter().filter_map(Value::as_str).filter(|u| !u.starts_with("link ")).map(String::from).collect())
            })
            .unwrap_or_default();
        if windows_status(book) == "table" {
            assert_eq!(got, want, "札が table の {file}: Windows の形で作れない物");
            seen += 1;
        }
    }
    assert!(seen >= 20, "札が table の表 {seen}");
}

/// 写しの様子の比べる形（common::mirror_part）は、写し直したかだけで変わる 2 つの言葉だけをそろえ、ほかの理由はそのまま比べる（版 3.117.3）
#[test]
fn the_mirror_reason_settles_only_whether_this_call_copied() {
    let m = |r: &str| common::mirror_part(&json!({"remote": "x", "stale": false, "unreachable": false, "reason": r}))["reason"].clone();
    assert_eq!(m("写しを更新しました"), m("元ファイルは変わっていません"));
    for other in [
        "",
        "写せませんでした: x",
        "共有の元ファイルへ届かないため、前の写しを使い続けます（a: b）",
        "書き手が公開している途中のため、写すのを見送りました（x）。少し空けて写し直します",
    ] {
        assert_eq!(m(other), json!(other), "{other}");
        assert_ne!(m(other), m("写しを更新しました"), "{other}");
    }
}

/// 道の比べ（common::same_path）: 同じ置き場の書き方は同じ・違う置き場は違う（Linux は字のまま。Windows は「/」「\\」・長い名前も）
#[test]
fn same_path_is_the_same_place_not_the_same_spelling() {
    let base = common::work("bake-same-path");
    let a = base.join("s25").join("share2");
    std::fs::create_dir_all(&a).unwrap();
    let t = a.to_string_lossy().into_owned();
    assert!(common::same_path(&t, &t) && common::same_path(&format!("{t}/"), &t));
    assert!(!common::same_path(&t, &base.join("s25").join("share").to_string_lossy()), "違う置き場（変異）");
    if cfg!(windows) {
        assert!(common::same_path(&t.replace('\\', "/"), &t), "区切りの違い");
    }
}
