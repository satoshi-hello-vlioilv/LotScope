//! 手順（場面のフォルダ・歩ごとの比べ・delegates・終わった後のファイル）は共通の係 common/store_parity.rs（版 3.147.0 に写しから寄せた）。
mod common;

use common::store_parity::{run, Spec};
use lotscope_core::access;
use lotscope_core::settings_write::{put, route_of, Route, NAME};
use serde_json::json;

#[test]
fn path_settings_writes_match_the_baked_answers() {
    // 置き場を、種をまく係として覚えさせない
    let spec = Spec { table: "settings_write", work: "settings-write", files: &["path_settings"], min_steps: 85, ..Default::default() };
    run(&spec, &|store, me, method, path, query, body, place, _| {
        // Lot と同じ順: 道 → 門番 → 部品
        let Route::Put(key) = route_of(method, path)? else { panic!("書く道だけ") };
        if let Some((status, kind, msg)) = access::guard(method, path, me) {
            return Some((status, json!({"error": msg, "kind": kind})));
        }
        if place.share_absent(NAME) {
            return None;
        }
        let rows = place.rows(NAME).ok()?;
        put(store, &key, query, body, &rows)
    });
}
