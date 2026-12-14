//! 稼働（ガントチャート）・ABC 分析と換算係数（版 3.63.0）: 窓（src/operation.rs・src/dashboard.rs の稼働の道）が POST /api/dashboard/query の
//! gantt・abc のパネルに、前の版と同じ答え・同じ失敗を返すか。場面は台本 tests/ui_scene.py の ops_bench・ops_base・ops_added
//! （9 つの書き方の設備に、区間を出せない理由のすべて・棒の上限を超える設備・読めない設備・品種と量の列・勤務体系の違う設備を足した物）で、
//! ガントと ABC の選び方ごとの答えは焼いた表 tests/baked/ops.json（版 3.119.0 から答え合わせ役は無い）と突き合わせる。設定を替えて問い直す段も
//! （足した設備〈値の書き方・勤務体系の形・上限の両側〉・いまを替える〈答えの控えを残したまま。組ごとに設定を持つ〉・勤務体系が無い）。
//! 段の始めと、設定を持つ組の前で一覧の設定を尋ね直す（Lot::invalidate。答えの控えは消さない）。
//! 写しの様子（mirrors）は元の場所・間隔・古さのしきい・写したか・古いか・届かないか・理由を比べ（common::mirror_part）、かかった時間は比べない。
//! 版 3.117.2 から窓の答えを焼いた表（tests/baked/ops.json。詰めた形）にも持つ。場面は作業フォルダの下で、SQLite は標準の部品だけの台本
//! （program/tests/ui_scene.py の ops。前は 前の版の道具 ops-bench が /tmp/tpa-ops-* に作った）が作り、表は指紋だけを持つ。

mod common;

use lotscope_core::lot::Lot;
use serde_json::{json, Value};

fn strip(v: &mut Value) {
    match v {
        Value::Object(o) => {
            o.remove("timing");
            // 写している途中の済んだバイト・速さ・残り秒は、問い合わせた時に写しの糸がどこまで進んでいたかで決まる（版 3.111.0。
            // Windows の CI で、窓だけが写しの途中の bytes を持つ形が出た）。数え方そのものは dashboard::tests の
            // copying_is_counted_within_one_data_source が決まった数で確かめるので、ここでは何台写したか（done・total・name）だけを比べる
            if let Some(Value::Object(c)) = o.get_mut("copy") {
                for k in ["bytes", "rate", "leftSec"] {
                    c.remove(k);
                }
            }
            if let Some(Value::Array(ms)) = o.get_mut("mirrors") {
                for m in ms.iter_mut() {
                    *m = common::mirror_part(m);
                }
            }
            o.values_mut().for_each(strip);
        }
        Value::Array(a) => a.iter_mut().for_each(strip),
        _ => {}
    }
}

/// 1 つの組を窓に尋ね、比べる相手（焼いた表）と比べる → 比べる相手の答え（窓が答えなければ None）
fn check(bk: &mut common::bake::Bake, lot: &Lot, settings: &Value, c: &Value, label: &str, bad: &mut Vec<String>) -> Option<Value> {
    let ask = || Ok(settings.clone());
    let body = serde_json::to_vec(&json!({"panel": c["panel"]})).unwrap();
    let Some((status, mut got)) = lot.handle_body_with("POST", "/api/dashboard/query", "", &body, &ask) else {
        bad.push(format!("{label}: 窓が答えません（Python に回した）"));
        return None;
    };
    strip(&mut got);
    let got = json!({"status": status, "body": got});
    let want = bk.want(label);
    bk.note(label, "POST /api/dashboard/query", &got);
    let (w, g) = (bk.s(&want), bk.s(&got));
    if g["status"] != w["status"] {
        bad.push(format!(
            "{label}: 状態 {} / Python {}（窓 {} / Python {}）",
            g["status"], w["status"], g["body"]["error"], w["body"]["error"]
        ));
    } else if let Some(d) = common::diff(&w, &g, "") {
        bad.push(format!("{label}: {d}"));
    }
    Some(want)
}

/// 答えの控え: 同じ組でも、作業実績の写しが新しくなれば数え直す（控えの鍵に写しのファイルの印）。足した設備 TXT の元から 1 行消して写し直す
fn recount_after_refresh(lot: &Lot, o: &Value, bad: &mut Vec<String>) {
    let settings = o["phases"][0]["settings"].clone();
    let ask = || Ok(settings.clone());
    lot.invalidate();
    let body =
        serde_json::to_vec(&json!({"panel": {"id": "g1", "visual": "gantt", "source": "work", "equips": ["TXT"], "ops": {}}})).unwrap();
    let count =
        || lot.handle_body_with("POST", "/api/dashboard/query", "", &body, &ask).and_then(|(_, v)| v["equips"][0]["count"].as_i64());
    let before = count();
    if before != count() {
        bad.push("写しが同じなのに答えが変わりました（控え）".into());
    }
    let db = rusqlite::Connection::open(std::path::Path::new(o["workFolder"].as_str().unwrap()).join("実績_TXT.sqlite3")).unwrap();
    db.execute("DELETE FROM 実績 WHERE ロット番号 = 'T002'", []).unwrap();
    drop(db);
    let rows = settings["lists"]["work"]["rows"].as_array().cloned().unwrap_or_default();
    let key = rows.iter().find(|r| r["設備名"] == "TXT").and_then(|r| r["キー"].as_str()).unwrap_or("").to_string();
    let r = lot.handle_with("POST", "/api/worklog/refresh", &format!("equip={key}"), &ask).expect("写し直しは窓が答える");
    if r.1["result"]["updated"] != true {
        bad.push(format!("TXT を写し直せません: {}", r.1));
    }
    let after = count();
    if after != before.map(|n| n - 1) {
        bad.push(format!("写しが新しくなったのに数え直しません（前 {before:?}・後 {after:?}）"));
    }
}

/// ガントの見る窓（版 3.159.0。ops.win）: ① 窓を前日の見る範囲（view）と同じにすると、その設備の稼働・勤務の分は前日の答えと同じ
/// ② 狭い窓では、どの設備も view が窓・勤務時間と棒が窓に掛かる・勤務の分は窓の中だけ ③ いまの置き場（now）は「いま」から決まる
fn window_answers(lot: &Lot, o: &Value, bad: &mut Vec<String>) {
    let settings = o["settings"].clone();
    let ask = || Ok(settings.clone());
    let q = |ops: Value| {
        let body = serde_json::to_vec(&json!({"panel": {"id": "w1", "visual": "gantt", "source": "work", "ops": ops}})).unwrap();
        lot.handle_body_with("POST", "/api/dashboard/query", "", &body, &ask).map(|x| x.1).unwrap_or(Value::Null)
    };
    let base = q(json!({}));
    let Some(e0) = base["equips"].as_array().and_then(|a| a.iter().find(|e| e["view"].is_array() && e["pattern"] != "")) else {
        bad.push(format!("窓: 前日の答えに勤務体系のある設備がありません: {}", base.to_string().chars().take(300).collect::<String>()));
        return;
    };
    let (v0, v1) = (e0["view"][0].as_str().unwrap().to_string(), e0["view"][1].as_str().unwrap().to_string());
    let fix = |a: &str, b: &str| json!({"win": {"mode": "fix", "from": &a[..16], "to": &b[..16]}});
    let same = q(fix(&v0, &v1));
    let e1 = same["equips"].as_array().and_then(|a| a.iter().find(|e| e["name"] == e0["name"])).cloned().unwrap_or(Value::Null);
    for k in ["shiftMin", "busyMin", "rate"] {
        if e1[k] != e0[k] {
            bad.push(format!("窓 ①: {} の {k} が前日と違います（前日 {}・窓 {}）", e0["name"], e0[k], e1[k]));
        }
    }
    // ② 前日の見る範囲の真ん中の 6 時間
    let t = |s: &str| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap();
    let mid = t(&v0) + (t(&v1) - t(&v0)) / 2;
    let (a, b) = (mid - chrono::Duration::hours(3), mid + chrono::Duration::hours(3));
    let fmt = |x: chrono::NaiveDateTime| x.format("%Y-%m-%d %H:%M:%S").to_string();
    let narrow = q(fix(&fmt(a), &fmt(b)));
    if narrow["window"] != json!([fmt(a), fmt(b)]) {
        bad.push(format!("窓 ②: 答えの window が違います: {}", narrow["window"]));
    }
    for e in narrow["equips"].as_array().cloned().unwrap_or_default().iter().filter(|e| e.get("error").is_none()) {
        if e["view"] != json!([fmt(a), fmt(b)]) {
            bad.push(format!("窓 ②: {} の view が窓でありません: {}", e["name"], e["view"]));
        }
        let inside = |x: &Value| t(x[0].as_str().unwrap()) < b && t(x[1].as_str().unwrap()) > a;
        let wins = e["windows"].as_array().cloned().unwrap_or_default();
        if !wins.iter().all(|w| inside(w) && t(w[0].as_str().unwrap()) >= a && t(w[1].as_str().unwrap()) <= b) {
            bad.push(format!("窓 ②: {} の勤務時間が窓の外に出ます", e["name"]));
        }
        if !e["ops"].as_array().cloned().unwrap_or_default().iter().all(inside) {
            bad.push(format!("窓 ②: {} に窓に掛からない棒があります", e["name"]));
        }
        if e["shiftMin"].as_f64().unwrap_or(0.0) > 360.0 + 1e-9 {
            bad.push(format!("窓 ②: {} の勤務の分が窓（360 分）を超えます: {}", e["name"], e["shiftMin"]));
        }
    }
    // ③ いまを右の端に置いた 12 時間
    let now = q(json!({"win": {"mode": "now", "h": 12, "at": 1}}));
    let n = t(now["now"].as_str().unwrap_or("2000-01-01 00:00:00"));
    let end = n.date().and_hms_opt(n.format("%H").to_string().parse().unwrap(), n.format("%M").to_string().parse().unwrap(), 0).unwrap();
    if now["window"] != json!([fmt(end - chrono::Duration::hours(12)), fmt(end)]) {
        bad.push(format!("窓 ③: いま {} の 12 時間の窓が違います: {}", now["now"], now["window"]));
    }
}

#[test]
fn operation_answers_match_the_baked_answers() {
    let work = common::work("ops");
    let mut bk = common::bake::Bake::open("ops", &work);
    bk.script = Some(("ui_scene.py", vec![work.to_string_lossy().into_owned(), "ops".into()]));
    let o = bk.table_oracle();
    let settings = o["settings"].clone();
    let lot = Lot::new(work.join("db_cache"));
    let mut bad = vec![];
    let (mut total, mut gantt, mut abc, mut fails, mut phased) = (0, 0, 0, 0, 0);
    for (i, c) in o["cases"].as_array().unwrap().iter().enumerate() {
        total += 1;
        let label = format!("#{i} {}", c["name"].as_str().unwrap());
        if let Some(w) = check(&mut bk, &lot, &settings, c, &label, &mut bad) {
            gantt += (w["body"]["kind"] == "gantt") as usize;
            abc += (w["body"]["kind"] == "abc") as usize;
            fails += (w["status"] != 200) as usize;
        }
    }
    for ph in o["phases"].as_array().unwrap() {
        lot.invalidate();
        for (i, c) in ph["cases"].as_array().unwrap().iter().enumerate() {
            total += 1;
            phased += 1;
            let settings = match c.get("settings") {
                Some(s) => {
                    lot.invalidate();
                    s
                }
                None => &ph["settings"],
            };
            let label = format!("{} #{i} {}", ph["name"].as_str().unwrap(), c["name"].as_str().unwrap());
            check(&mut bk, &lot, settings, c, &label, &mut bad);
        }
    }
    recount_after_refresh(&lot, &o, &mut bad);
    window_answers(&lot, &o, &mut bad);
    assert!(
        total >= 150 && gantt >= 15 && abc >= 20 && fails >= 6 && phased >= 100,
        "組が足りません: {total} 通り・ガント {gantt}・ABC {abc}・失敗 {fails}・段の中 {phased}"
    );
    bk.finish();
    assert!(bad.is_empty(), "{} / {total} 通りが食い違いました:\n{}", bad.len(), bad.join("\n"));
}
