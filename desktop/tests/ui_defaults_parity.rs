//! 手順（場面のフォルダ・歩ごとの比べ・delegates・終わった後のファイル）は共通の係 common/store_parity.rs（版 3.147.0 に写しから寄せた）。
mod common;

use common::store_parity::{run, Spec};
use lotscope_core::ui_defaults::{handle, route_of, NAME};

#[test]
fn ui_defaults_match_the_baked_answers() {
    let spec = Spec { table: "ui_defaults", work: "ui-defaults", files: &["ui_defaults"], min_steps: 39, seeder: true };
    run(&spec, &|store, me, method, path, _, body, place, at| {
        let profile: Vec<String> = at.oracle["profileKeys"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
        let route = route_of(method, path).expect("窓が受ける道");
        let rows = place.rows(NAME).unwrap();
        handle(store, me, route, body, &rows, &profile)
    });
}
