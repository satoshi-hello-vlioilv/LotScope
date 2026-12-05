//! ダッシュボードの道（src/dashboards_write.rs。中身の確かめは src/layout_clean.rs）が Python の道（前の版の dashboard の 5 本）と同じ答えか（版 3.82.0）。
//! 前の版の答え合わせ役 dashboards が場面ごとに同じ中身のフォルダを 2 つ作り、片方に Python の道で問い合わせの並びを当てる。
//! ここではもう片方に同じ並びを窓の道（dashboards_write::answer。書く係は master_store）で当て、1 歩ごとの答えと、終わった後のファイル
//! （ダッシュボードと前の版の条件のマスタの中身の字まで）を突き合わせる。delegates の歩（窓が読めない本文・Python が落ちる置き場・まだ無いファイルの最初の読み・
//! ASCII でない id の道）は、窓が答えないこと（答えない（製品では 503））を確かめる
mod common;

use common::store_parity::{run, Spec};
use da_core::dashboards_write::{answer, route_of};

#[test]
fn dashboards_match_python() {
    let spec = Spec { table: "dashboards", work: "dashboards", files: &["dashboards", "dashboard_settings"], min_steps: 131, guard: false };
    run(&spec, &|store, me, method, path, query, body, place| answer(store, me, route_of(method, path)?, query, body, place));
}
