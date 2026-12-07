//! ダッシュボードの道（src/dashboards_write.rs。中身の確かめは src/layout_clean.rs）が前の版と同じ答えか、焼いた表（tests/baked/dashboards.json）と突き合わせる（版 3.82.0）。
//! 焼いた表は場面ごとの中身のフォルダと問い合わせの並び・前の版の答えを持つ。
//! ここでは場面のフォルダに同じ並びを窓の道（dashboards_write::answer。書く係は master_store）で当て、1 歩ごとの答えと、終わった後のファイル
//! （ダッシュボードと前の版の条件のマスタの中身の字まで）を焼いた答えと突き合わせる。delegates の歩（窓が読めない本文・前の版が落ちる置き場・まだ無いファイルの最初の読み・
//! ASCII でない id の道）は、窓が答えないこと（答えない（製品では 503））を確かめる
mod common;

use common::store_parity::{run, Spec};
use lotscope_core::dashboards_write::{answer, route_of};

#[test]
fn dashboards_match_the_baked_answers() {
    let spec = Spec {
        table: "dashboards",
        work: "dashboards",
        files: &["dashboards", "dashboard_settings"],
        min_steps: 131,
        ..Default::default()
    };
    run(&spec, &|store, me, method, path, query, body, place, _| answer(store, me, route_of(method, path)?, query, body, place));
}
