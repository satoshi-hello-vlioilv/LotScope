//! カードの設計の道（src/card_forms.rs）が焼いた表（desktop/tests/baked/cards.json。前の版のカードの設計の 4 本の答え）と同じ答えか（版 3.80.0）。
//! 焼いた表の場面ごとに、宣言から中身のフォルダを作る（共通の係は common/store_parity.rs）。
//! そこに同じ並びを窓の道（card_forms::answer。書く係は master_store）で当て、1 歩ごとの答えと、終わった後のファイル
//! （中身の字まで）を突き合わせる。delegates の歩（窓が読めない本文・前の版の int()・str() の字と同じにできない項目・置き場の行の形が違う・
//! ASCII でない id の道）は、窓が答えないこと（製品では 503）を確かめる
mod common;

use common::store_parity::{run, Spec};
use lotscope_core::card_forms::{answer, route_of};

#[test]
fn cards_match_the_baked_answers() {
    let spec = Spec { table: "cards", work: "cards", files: &["dashboards"], min_steps: 121, ..Default::default() };
    run(&spec, &|store, me, method, path, query, body, place, _| answer(store, me, route_of(method, path)?, query, body, place));
}
