//! 一覧の見方（版 3.129.0）: 人が仕様から書いた事例の表 program/tests/fixtures/view_preset_cases.json と、窓の desktop/src/view_presets.rs の
//! 当てる前の差・当てた後の表示列（plan）・中身の確かめ（clean_body）・前の版の共有の書式と初期設定からの移し方（from_format・format_parts・list）を突き合わせる
use lotscope_core::preset_rows::Who;
use lotscope_core::view_presets::{clean_body, format_parts, from_format, list, plan};
use serde_json::{json, Map, Value};

fn table() -> Value {
    serde_json::from_str(include_str!("../../program/tests/fixtures/view_preset_cases.json")).unwrap()
}

fn names(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|x| x.get("column").or(Some(x)).and_then(Value::as_str).unwrap().to_string()).collect()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect()
}

#[test]
fn plan_matches_the_table() {
    let t = table();
    let mut bad = vec![];
    for c in t["plan"].as_array().unwrap() {
        let name = c["name"].as_str().unwrap();
        let cols = strs(&c["columns"]);
        let tables = c.get("tables").map(strs);
        let (body, _) = clean_body(Some(&c["body"])).unwrap();
        let p = plan(&cols, &c["current"], &body, tables.as_deref(), c.get("sorts"));
        let w = &c["want"];
        let checks: [(&str, Value); 13] = [
            ("hide", p["diff"]["columns"]["hide"].clone()),
            ("show", p["diff"]["columns"]["show"].clone()),
            ("same", p["diff"]["columns"]["same"].clone()),
            ("calcSame", json!(names(&p["diff"]["calc"]["same"]))),
            ("calcAdd", json!(names(&p["diff"]["calc"]["add"]))),
            ("calcKeep", p["diff"]["calc"]["keep"].clone()),
            ("convSame", p["diff"]["conv"]["same"].clone()),
            ("convAdd", p["diff"]["conv"]["add"].clone()),
            ("convKeep", p["diff"]["conv"]["keep"].clone()),
            ("missing", p["diff"]["conv"]["missing"].clone()),
            ("differs", p["differs"].clone()),
            ("sortsSame", p["diff"]["sortsSame"].clone()),
            ("mergedOrder", p["merged"]["order"].clone()),
        ];
        for (k, got) in checks {
            if let Some(want) = w.get(k) {
                if *want != got {
                    bad.push(format!("{name}: {k} = {got}（表は {want}）"));
                }
            }
        }
        for (k, m) in [("mergedHidden", "hidden"), ("mergedFormulas", "formulas"), ("mergedWidths", "widths"), ("mergedAligns", "aligns")] {
            if let Some(want) = w.get(k) {
                if *want != p["merged"][m] {
                    bad.push(format!("{name}: {k} = {}（表は {want}）", p["merged"][m]));
                }
            }
        }
        if let Some(was) = w.get("was").and_then(Value::as_object) {
            for (col, want) in was {
                let got = p["diff"]["calc"]["add"].as_array().unwrap().iter().find(|x| x["column"] == json!(col)).map(|x| x["was"].clone());
                if got.as_ref() != Some(want) {
                    bad.push(format!("{name}: was[{col}] = {got:?}（表は {want}）"));
                }
            }
        }
        // 数（counts）は差の並びの長さと同じ
        for (k, ptr) in [("hide", "/diff/columns/hide"), ("calcKeep", "/diff/calc/keep"), ("missing", "/diff/conv/missing")] {
            if p["counts"][k].as_u64() != Some(p.pointer(ptr).unwrap().as_array().unwrap().len() as u64) {
                bad.push(format!("{name}: counts.{k} が並びの長さと違う"));
            }
        }
    }
    assert!(bad.is_empty(), "差が表と割れる:\n{}", bad.join("\n"));
}

#[test]
fn bad_bodies_are_refused() {
    for c in table()["bad_body"].as_array().unwrap() {
        let got = clean_body(Some(&c["body"])).err();
        assert_eq!(got.as_deref(), c["error"].as_str(), "{}", c["name"]);
    }
}

#[test]
fn formats_move_like_the_table() {
    for c in table()["migrate_format"].as_array().unwrap() {
        let name = c["name"].as_str().unwrap();
        let row = c["row"].as_object().unwrap();
        let w = &c["want"];
        let v = from_format(row);
        assert_eq!(v.is_some(), w["view"].as_bool().unwrap(), "{name}: 見方にするか");
        if let Some((body, _)) = &v {
            assert_eq!(body["columns"]["order"], w["order"], "{name}: 並び");
            assert_eq!(body["sorts"], w["sorts"], "{name}: 並べ替え");
        }
        let parts: Vec<String> = format_parts(row).map(|p| p.as_object().unwrap().keys().cloned().collect()).unwrap_or_default();
        let mut want = strs(&w["parts"]);
        want.sort();
        let mut got = parts;
        got.sort();
        assert_eq!(got, want, "{name}: プリセット側へ移す部品");
    }
}

#[test]
fn list_moves_once_and_stars_the_defaults() {
    for c in table()["list"].as_array().unwrap() {
        let name = c["name"].as_str().unwrap();
        let who = Who { login: c["login"].as_str().unwrap().into(), common_ok: true, default_ok: false, revoked: false };
        let rows: Vec<Map<String, Value>> = c["rows"].as_array().unwrap().iter().map(|r| r.as_object().unwrap().clone()).collect();
        let refs: Vec<&Map<String, Value>> = rows.iter().collect();
        let out = list(
            &who,
            &refs,
            c["formats"].as_array().unwrap(),
            c["defaults"].as_array().unwrap(),
            c["target"].as_str().unwrap(),
            c["source"].as_str().unwrap(),
            c["table"].as_str().unwrap(),
        );
        let ids: Vec<String> = out["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| match &x["id"] {
                Value::String(s) => s.clone(),
                v => v.to_string(),
            })
            .collect();
        assert_eq!(json!(ids), c["want"]["ids"], "{name}: 並び");
        let std = match &out["standardId"] {
            Value::String(s) => s.clone(),
            v => v.to_string(),
        };
        assert_eq!(json!(std), c["want"]["standardId"], "{name}: ★");
    }
}
