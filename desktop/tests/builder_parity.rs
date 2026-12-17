//! 組む所の読み 7 本（src/builder.rs）が焼いた表（desktop/tests/baked/builder.json。前の版の dashboard_fields・data_columns・
//! sources_columns・sources_check・sources_join_preview・sources_conn_check の答え）と同じ答えか（版 3.99.0）。
//! 焼いた表の場面ごとに、宣言から中身のフォルダを作る。
//! そこに同じ並びを本物の窓の道（Lot::handle_body → builder_route。材料は窓の束の材料・門番）で当て、1 歩ごとの答え
//! （状態・本文。確かめるの ms・更新時刻の小数・SQLite の英語の字だけ伏せる）を突き合わせる。窓が答えない（製品では 503）歩（delegates）は、
//! 窓が答えないことを見る。独立の答え（tools/builder-truth.py の答え。焼いた表の "truth"）とも窓の答えを比べる（焼いた答えと窓が同じ誤りを
//! 持っていても見つかる）。決め（焼いた表の決めと src/builder.rs の定数）も突き合わせる。

mod common;

use lotscope_core::bundle::{Builder, Env};
use lotscope_core::lot::Lot;
use serde_json::{json, Value};
use std::path::PathBuf;

/// 伏せる: 確かめるの ms・SQLite の誤りの字（焼いた PC の sqlite3 と rusqlite で英語の字が違いうる。疑い 4: 答えは変えない）・更新時刻の小数・
/// 写しの係が元を見に行った時刻（checkedAt。見に行った瞬間で違う）
fn norm(v: &Value) -> Value {
    match v {
        Value::String(s) => {
            let re = common::re(r"・\d+ ms");
            let s = re.replace_all(s, "・<ms> ms").to_string();
            let re = common::re(r"SQLite のファイルとして開けません（.*?）。");
            json!(re.replace_all(&s, "SQLite のファイルとして開けません（<e>）。"))
        }
        Value::Object(o) => Value::Object(
            o.iter().filter(|(k, _)| !["mtime", "checkedAt"].contains(&k.as_str())).map(|(k, x)| (k.clone(), norm(x))).collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
        _ => v.clone(),
    }
}

fn lot_of(e: &Value) -> Lot {
    let p = |k: &str| PathBuf::from(e[k].as_str().unwrap());
    let lot = Lot::new(p("local").join("db_cache"));
    lot.set_bundle(Builder::new(Env { base: p("base"), program: p("program"), local: p("local"), config: p("config"), now: None }));
    lot
}

/// 窓の答えの札 → {列: (kinds, many, numeric, blankOnly)}・元の列の並び（計算列と流れの列〈flow.rs。ファイルに無く窓が足す〉は並びに入れない。
/// 流れの列は flow_cases の試験と焼いた表が見る）
fn fields_of(v: &Value) -> (Vec<String>, std::collections::HashMap<String, Value>) {
    let mut order = vec![];
    let mut m = std::collections::HashMap::new();
    for f in v["fields"].as_array().into_iter().flatten() {
        let c = f["column"].as_str().unwrap().to_string();
        if f.get("calc") != Some(&json!(true)) && f.get("flow") != Some(&json!(true)) {
            order.push(c.clone());
        }
        m.insert(
            c,
            json!({"kinds": f["kinds"], "many": f["many"], "numeric": f["numeric"], "blankOnly": f.get("blankOnly") == Some(&json!(true))}),
        );
    }
    (order, m)
}

#[test]
fn builder_reads_match_the_baked_answers_and_the_truth() {
    let base = common::work("builder");
    let mut bk = common::bake::Bake::open("builder", &base);
    // 作り物の CM3 とプロキシ（http・https・中継・断る・認証。版 3.117.1 の作った後の直し・割れ 2）は app を import しない台本
    // （program/tests/fakes_serve.py builder）。窓の試験がその台本を起こしたままにする。URL は名前つきの @URL(名前)
    bk.fakes = Some(("fakes_serve.py", vec!["builder".to_string()]));
    let (live, o) = bk.live_table();
    common::trust_test_ca();
    let mut bad = vec![];
    // 決め（主のセッションの決め 1〜7）が焼いた表と窓で同じ値
    if o["decisions"] != lotscope_core::builder::decisions() {
        bad.push(format!("決め: Python {} / 窓 {}", o["decisions"], lotscope_core::builder::decisions()));
    }
    let (mut steps, mut delegated) = (0, 0);
    let mut first: Vec<(String, Value)> = vec![];
    for sc in o["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        // SAFETY: この試験の糸だけが環境を変える
        unsafe { std::env::set_var("LOTSCOPE_CONFIG", sc["env"]["config"].as_str().unwrap()) };
        let lot = lot_of(&sc["env"]);
        // 場面の環境変数（プロキシ。配った設定の schedule.use_system_proxy が真の場面だけが読む）
        let _env = common::ProxyEnv::set(&sc["proxyEnv"]);
        // 場面の rs のフォルダの道（どの書き方も。common::swap_path_json）を py に
        let swap = |t: &str| common::swap_path_json(t, sc["rs"].as_str().unwrap(), sc["py"].as_str().unwrap());
        for (i, st) in sc["steps"].as_array().unwrap().iter().enumerate() {
            steps += 1;
            let Some((status, got)) = common::step(&lot, st) else {
                bad.push(format!("{name} [{i}] 窓が答えない: {} {}?{} {}", st["method"], st["path"], st["query"], st["body"]));
                continue;
            };
            let got: Value = serde_json::from_str(&swap(&got.to_string())).unwrap();
            let key = format!("{name} #{i}");
            let w = bk.want_step(&key);
            bk.note_step(&key, st, status, &got);
            let want = &bk.s(&w.1);
            let gs = bk.s(&got);
            if status as i64 != w.0 || common::diff(&norm(want), &norm(&gs), "").is_some() {
                let got = &gs;
                let d = common::diff(&norm(want), &norm(got), "").unwrap_or_default();
                bad.push(format!(
                    "{name} [{i}] {} {}?{} {}: Python {} / 窓 {status}: {d}\n  Python {}\n  窓     {}",
                    st["method"].as_str().unwrap(),
                    st["path"].as_str().unwrap(),
                    st["query"].as_str().unwrap(),
                    st["body"],
                    w.0,
                    norm(want).to_string().chars().take(600).collect::<String>(),
                    norm(got).to_string().chars().take(600).collect::<String>()
                ));
            }
            if first.is_empty() || name == o["scenarios"][0]["name"] {
                first.push((
                    format!(
                        "{} {}?{} {}",
                        st["method"].as_str().unwrap(),
                        st["path"].as_str().unwrap(),
                        st["query"].as_str().unwrap(),
                        st["body"].as_str().unwrap_or("")
                    ),
                    got,
                ));
            }
        }
        delegated += common::delegates(name, &sc["delegates"], &mut bad, |st| common::step(&lot, st));
    }
    // 独立の答え（tools/builder-truth.py。焼いた表の truth）と窓の答え
    let t = &o["truth"];
    let ans = |head: &str| first.iter().find(|(k, _)| k.starts_with(head)).map(|(_, v)| v.clone()).unwrap_or(Value::Null);
    for (head, key) in [
        ("GET /api/dashboard/fields?source=work ", "workFields"),
        ("GET /api/dashboard/fields?source=lot ", "lotFields"),
        ("GET /api/dashboard/fields?source=src%3Awip ", "wipFields"),
    ] {
        let (order, got) = fields_of(&ans(head));
        let want = &t[key];
        if json!(order) != want["order"] {
            bad.push(format!("独立の答え {key} の列の並び: {} / 窓 {}", want["order"], json!(order)));
        }
        for (c, w) in want["fields"].as_object().unwrap() {
            if got.get(c) != Some(w) {
                bad.push(format!("独立の答え {key}.{c}: {w} / 窓 {:?}", got.get(c)));
            }
        }
    }
    let wc = ans("GET /api/sources/work/columns");
    if wc["columns"] != t["workColumns"] || wc["rows"] != t["workRows"] {
        bad.push(format!("独立の答え 作業実績の列と行: {} {} / 窓 {} {}", t["workColumns"], t["workRows"], wc["columns"], wc["rows"]));
    }
    let jp = ans(r#"POST /api/sources/join/preview? {"key": "work""#);
    let st = &jp["stats"][0];
    let tw = &t["workJoin"];
    if json!({"rows": st["rows"], "hit": st["hit"], "miss": st["miss"], "counted": jp["counted"]})
        != json!({"rows": tw["rows"], "hit": tw["hit"], "miss": tw["miss"], "counted": tw["counted"]})
    {
        bad.push(format!("独立の答え 作業実績の試す: {} / 窓 {}", t["workJoin"], st));
    }
    // 1 台（CAL）にだけある鍵の列で「試す」: その設備で数え、ほかの設備は数えず名前と理由を言う（作った後の採点。前は全体が 400）
    let jc = ans(r#"POST /api/sources/join/preview? {"key": "work", "joins": [{"with": "wip", "on": [["CALだけ""#);
    let w = &t["workJoinCal"];
    let st = &jc["stats"][0];
    let joinfail = jc["failed"].as_array().map(|a| a.iter().filter(|f| f["kind"] == "join").count()).unwrap_or(0);
    if json!({"rows": st["rows"], "hit": st["hit"], "counted": jc["counted"]})
        != json!({"rows": w["rows"], "hit": w["hit"], "counted": w["counted"]})
        || joinfail != w["skipped"].as_array().map(|a| a.len()).unwrap_or(99)
    {
        bad.push(format!("独立の答え 1 台だけの鍵の列: {w} / 窓 {jc}"));
    }
    if ans("GET /api/sources/m1/columns")["samples"] != t["m1Samples"] {
        bad.push(format!("独立の答え マスタの見本: {} / 窓 {}", t["m1Samples"], ans("GET /api/sources/m1/columns")["samples"]));
    }
    unsafe { std::env::remove_var("LOTSCOPE_CONFIG") };
    drop(live);
    bk.finish();
    // 版 3.105.0: 任せた歩の下限は置かない（任せる歩は 0 へ減らしていく数で、減らすたびに落ちる。任せるはずの歩を窓が答えないことは歩ごとの確かめが見る）
    assert!(steps >= 60, "歩が少ない: {steps}・{delegated}");
    assert!(bad.is_empty(), "{} 件の食い違い:\n{}", bad.len(), bad.join("\n"));
}
