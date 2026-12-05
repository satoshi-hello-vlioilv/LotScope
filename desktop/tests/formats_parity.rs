//! 共有の書式の道（src/formats_write.rs と送った順の木 src/jsontree.rs）が Python の道（前の版の formats の 4 本と門番）と同じ答えか（版 3.80.0）。
//! 前の版の答え合わせ役 formats が場面ごとに同じ中身のフォルダを 2 つ作り、片方に Python の道で問い合わせの並びを当てる。
//! ここではもう片方に同じ並びを窓の道（門番 access::guard と formats_write::answer。書く係は master_store）で当て、1 歩ごとの答えと、終わった後のファイル
//! （中身の字＝送った順の json.dumps まで）を突き合わせる。
//! delegates の歩（窓が読めない本文・Python の str() と同じ字にできない項目・置き場の行の形が違う・ASCII でない id の道）は、
//! 窓が答えないこと（答えない（製品では 503））を確かめる。切断の指示は窓の me と同じく置き場から読む（access::revocation）

mod common;

use common::store_parity::{run, Spec};
use da_core::formats_write::{answer, route_of};

#[test]
fn formats_match_python() {
    let spec = Spec { table: "formats", work: "formats", files: &["display_formats"], min_steps: 89, guard: true };
    run(&spec, &|store, me, method, path, query, body, place| answer(store, me, route_of(method, path)?, query, body, place));
}
