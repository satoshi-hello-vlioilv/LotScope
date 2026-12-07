//! 手順（場面のフォルダ・歩ごとの比べ・delegates・終わった後のファイル）は共通の係 common/store_parity.rs（版 3.147.0 に写しから寄せた）。
mod common;

use common::store_parity::{run, Spec};
use lotscope_core::access;
use lotscope_core::shifts_write::{handle, route_of, Read, NAME};
use serde_json::json;

#[test]
fn shift_masters_match_the_baked_answers() {
    let spec = Spec { table: "shifts", work: "shifts-write", files: &["shift_patterns"], min_steps: 45, seeder: true };
    run(&spec, &|store, me, method, path, query, body, place, _| {
        if let Some((status, kind, msg)) = access::guard(method, path, me) {
            return Some((status, json!({"error": msg, "kind": kind})));
        }
        let route = route_of(method, path).expect("窓が受ける道");
        let read = || {
            Some(Read {
                shifts: place.rows_all(NAME).ok()?,
                work_logs: place.rows("work_log_files").ok()?,
                unreadable: place.share_problem(NAME),
            })
        };
        handle(store, me, route, query, body, &read().unwrap(), &read)
    });
}
