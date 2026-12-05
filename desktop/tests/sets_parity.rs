//! ダッシュボードのセットの道（src/dash_sets.rs と行の部品 src/preset_rows.rs）が Python の道（前の版の dashboard のセットの 4 本）と
//! 同じ答えか（版 3.79.0）。前の版の答え合わせ役 sets が場面ごとに同じ中身のフォルダを 2 つ作り、片方に Python の道で問い合わせの並びを当てる。
//! ここではもう片方に同じ並びを窓の道（dash_sets::handle。書く係は master_store）で当て、1 歩ごとの答えと、終わった後のファイルを突き合わせる。
//! delegates の歩（窓が読めない本文・Python の str() と同じ字にできない項目・置き場の行の形が違う・ASCII でない id の道）は、
//! 窓が答えないこと（答えない（製品では 503））を確かめる。切断の指示は窓の me と同じく置き場から読む（access::revocation）

mod common;

use common::store_parity::{run, Spec};
use da_core::dash_sets::{answer, route_of};

#[test]
fn dashboard_sets_match_python() {
    let spec = Spec { table: "sets", work: "dash-sets", files: &["dashboards"], min_steps: 114, guard: false };
    run(&spec, &|store, me, method, path, query, body, place| answer(store, me, route_of(method, path)?, query, body, place));
}
