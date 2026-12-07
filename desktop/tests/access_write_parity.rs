//! 手順（場面のフォルダ・歩ごとの比べ・delegates・終わった後のファイル）は共通の係 common/store_parity.rs（版 3.147.0 に写しから寄せた）。
mod common;

use common::store_parity::{run, Spec};
use lotscope_core::access;
use lotscope_core::access_write::{handle, route_of, tabs_answer};
use serde_json::{json, Map, Value};

#[test]
fn access_writes_match_the_baked_answers() {
    // 比べるファイルは全部（頭の字の決まり無し）
    let spec = Spec { table: "access_write", work: "access-write", files: &[""], min_steps: 50, seeder: true };
    run(&spec, &|store, me, method, path, query, body, place, at| {
        if let Some((status, kind, msg)) = access::guard(method, path, me) {
            return Some((status, json!({"error": msg, "kind": kind})));
        }
        let tabs = place.rows("tab_access").unwrap();
        if (method, path) == ("GET", "/api/masters/tabaccess") {
            // タブの権限の表の答えは、歩に添えたデータ元の並び（本物の道では窓の束から来る）で組む
            let sources: Vec<Map<String, Value>> =
                at.step["sources"].as_array().unwrap().iter().map(|x| x.as_object().unwrap().clone()).collect();
            return tabs_answer(store, me, &tabs, &sources);
        }
        handle(store, me, route_of(method, path).expect("窓が受ける道"), query, body, &tabs)
    });
}
