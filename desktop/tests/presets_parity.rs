//! 集計表・グラフの組み方のプリセットの道（src/pivot_presets.rs）が Python の道（前の版の presets の 5 本）と同じ答えか（版 3.81.0）。
//! 前の版の答え合わせ役 presets が場面ごとに同じ中身のフォルダを 2 つ作り、片方に Python の道で問い合わせの並びを当てる。
//! ここではもう片方に同じ並びを窓の道（pivot_presets::answer。書く係は master_store）で当て、1 歩ごとの答えと、終わった後のファイル
//! （組み方とすぐに見るの中身の字まで）を突き合わせる。delegates の歩（窓が読めない本文・Python の int()・str()・isdigit と同じにできない項目・
//! 置き場の行の形が違う・ASCII でない id の道）は、窓が答えないこと（答えない（製品では 503））を確かめる
mod common;

use common::store_parity::{run, Spec};
use da_core::pivot_presets::{answer, route_of};

#[test]
fn presets_match_python() {
    let spec = Spec { table: "presets", work: "presets", files: &["pivot_presets", "pivot_quick"], min_steps: 147, guard: false };
    run(&spec, &|store, me, method, path, query, body, place| answer(store, me, route_of(method, path)?, query, body, place));
}
