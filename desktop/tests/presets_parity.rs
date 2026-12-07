//! 集計表・グラフの組み方のプリセットの道（src/pivot_presets.rs。5 本）が前の版と同じ答えか（版 3.81.0）。焼いた表
//! （desktop/tests/baked/presets.json）の場面ごとにフォルダを作り、問い合わせの並びを窓の道（pivot_presets::answer。書く係は master_store）で当て、
//! 1 歩ごとの答えと、終わった後のファイル（組み方とすぐに見るの中身の字まで）を焼いた答えと突き合わせる。delegates の歩（窓が読めない本文・
//! 前の版の int()・str()・isdigit の読み方と同じにできない項目・
//! 置き場の行の形が違う・ASCII でない id の道）は、窓が答えないこと（答えない（製品では 503））を確かめる
mod common;

use common::store_parity::{run, Spec};
use lotscope_core::pivot_presets::{answer, route_of};

#[test]
fn presets_match_the_baked_answers() {
    let spec = Spec { table: "presets", work: "presets", files: &["pivot_presets", "pivot_quick"], min_steps: 147, ..Default::default() };
    run(&spec, &|store, me, method, path, query, body, place, _| answer(store, me, route_of(method, path)?, query, body, place));
}
