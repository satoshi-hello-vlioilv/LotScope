//! 共有の書式の道（src/formats_write.rs と送った順の木 src/jsontree.rs）が前の版と同じ答えか、焼いた表（tests/baked/formats.json）と突き合わせる（版 3.80.0）。
//! 焼いた表は場面ごとの中身のフォルダと問い合わせの並び・前の版の答えを持つ。
//! ここでは場面のフォルダに同じ並びを窓の道（門番 access::guard と formats_write::answer。書く係は master_store）で当て、1 歩ごとの答えと、終わった後のファイル
//! （中身の字＝送った順の json.dumps まで）を焼いた答えと突き合わせる。
//! delegates の歩（窓が読めない本文・Python の str() と同じ字にできない項目・置き場の行の形が違う・ASCII でない id の道）は、
//! 窓が答えないこと（答えない（製品では 503））を確かめる。切断の指示は窓の me と同じく置き場から読む（access::revocation）

mod common;

use common::store_parity::{run, Spec};
use lotscope_core::access;
use lotscope_core::formats_write::{answer, route_of};
use serde_json::json;

#[test]
fn formats_match_the_baked_answers() {
    let spec = Spec { table: "formats", work: "formats", files: &["display_formats"], min_steps: 89, ..Default::default() };
    // 本物の道（Lot::handle_body → formats_route）と同じ順: route_of で受けると決めてから、me_for の門番（access::guard）→ 部品
    run(&spec, &|store, me, method, path, query, body, place, _| {
        let route = route_of(method, path)?;
        if let Some((status, kind, msg)) = access::guard(method, path, me) {
            return Some((status, json!({"error": msg, "kind": kind})));
        }
        answer(store, me, route, query, body, place)
    });
}
