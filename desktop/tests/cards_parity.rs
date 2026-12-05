//! カードの設計の道（src/card_forms.rs）が Python の道（前の版の dashboard のカードの設計の 4 本）と同じ答えか（版 3.80.0）。
//! 前の版の答え合わせ役 cards が場面ごとに同じ中身のフォルダを 2 つ作り、片方に Python の道で問い合わせの並びを当てる。
//! ここではもう片方に同じ並びを窓の道（card_forms::answer。書く係は master_store）で当て、1 歩ごとの答えと、終わった後のファイル
//! （中身の字まで）を突き合わせる。delegates の歩（窓が読めない本文・Python の int()・str() と同じにできない項目・置き場の行の形が違う・
//! ASCII でない id の道）は、窓が答えないこと（答えない（製品では 503））を確かめる
mod common;

use common::store_parity::{run, Spec};
use da_core::card_forms::{answer, route_of};

#[test]
fn cards_match_python() {
    let spec = Spec { table: "cards", work: "cards", files: &["dashboards"], min_steps: 121, guard: false };
    run(&spec, &|store, me, method, path, query, body, place| answer(store, me, route_of(method, path)?, query, body, place));
}
