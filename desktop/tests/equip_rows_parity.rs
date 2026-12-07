//! 手順（場面のフォルダ・歩ごとの比べ・delegates・終わった後のファイル）は共通の係 common/store_parity.rs（版 3.147.0 に写しから寄せた）。
mod common;

use common::store_parity::{run, Spec};
use lotscope_core::access;
use lotscope_core::equip_write::{handle, route_of};
use lotscope_core::master_rows::{rows_delete, rows_route_of};
use serde_json::json;

#[test]
fn equipment_and_roll_masters_match_the_baked_answers() {
    let spec = Spec { table: "equip_rows", work: "equip-write", files: &["equipment_master", "roll_master"], min_steps: 99, seeder: true };
    run(&spec, &|store, me, method, path, query, body, place, _| {
        if let Some((status, kind, msg)) = access::guard(method, path, me) {
            return Some((status, json!({"error": msg, "kind": kind})));
        }
        if let Some((_, name, row)) = rows_route_of(method, path) {
            return rows_delete(store, &name, &row, query);
        }
        let route = route_of(method, path).expect("窓が受ける道");
        let rows = place.rows(route.kind().name()).unwrap();
        handle(store, route, query, body, &rows)
    });
}
