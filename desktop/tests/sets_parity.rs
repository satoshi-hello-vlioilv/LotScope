//! ダッシュボードのセットの道（src/dash_sets.rs と行の部品 src/preset_rows.rs。4 本）が前の版と同じ答えか（版 3.79.0）。
//! 焼いた表（desktop/tests/baked/sets.json）の場面ごとにフォルダを作り、問い合わせの並びを窓の道（dash_sets::handle。書く係は master_store）で当て、
//! 1 歩ごとの答えと、終わった後のファイルを焼いた答えと突き合わせる。
//! delegates の歩（窓が読めない本文・前の版の str() と同じ字にできない項目・置き場の行の形が違う・ASCII でない id の道）は、
//! 窓が答えないこと（答えない（製品では 503））を確かめる。切断の指示は窓の me と同じく置き場から読む（access::revocation）

mod common;

use common::store_parity::{run, Spec};
use lotscope_core::dash_sets::{answer, route_of};

#[test]
fn dashboard_sets_match_the_baked_answers() {
    let spec = Spec { table: "sets", work: "dash-sets", files: &["dashboards"], min_steps: 114, ..Default::default() };
    run(&spec, &|store, me, method, path, query, body, place, _| answer(store, me, route_of(method, path)?, query, body, place));
}
