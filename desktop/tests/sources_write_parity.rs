//! データ元の書く道（src/sources_write.rs。7 本）が前の版と同じ答えか（版 3.90.0）。
//! 焼いた表（desktop/tests/baked/sources_write.json）の場面ごとにフォルダ（rs）を作り、問い合わせの並びを本物の窓の道（Lot::handle_body → sources_write_route。材料は窓の束の材料・門番・書く係）で当て、
//! 1 歩ごとの答え（状態・本文。断る言葉も 1 字まで）と、終わった後のファイル（共有・同梱の data/）を突き合わせる。
//! 窓が答えない（製品では 503）歩（delegates）は、窓が答えないこと（書く前に断る＝ファイルは変わらない）を見る。
//! 足す元のキーは焼いた表と同じ並び（k001, k002, …）に差し替える（Lot::set_new_key）。
//! 場面ごとの手順（Lot を起こす・歩を当てる・ファイルを比べる）は common::lot_parity（版 3.147.0）。

mod common;

use common::lot_parity as lp;
use serde_json::Value;
use std::path::Path;

#[test]
fn data_source_writes_match_the_baked_answers() {
    let base = common::work("sources-write");
    let mut bk = common::bake::Bake::open("sources_write", &base);
    let oracle = bk.table_oracle();
    let mut bad = vec![];
    let (mut steps, mut delegated) = (0, 0);
    for sc in oracle["scenarios"].as_array().unwrap() {
        let lot = lp::lot_of(sc);
        lp::numbered_keys(&lot);
        let (s, d) = lp::walk(&mut bk, sc, &lot, &mut bad, &Value::clone, &lp::norm, |_, _| {});
        (steps, delegated) = (steps + s, delegated + d);
        let rs = Path::new(sc["rs"].as_str().unwrap());
        let fr = lp::files(rs, &["data_sources.json", "path_settings.json"], lp::norm);
        lp::check_files(&mut bk, sc["name"].as_str().unwrap(), rs, fr, |_, _| false, &mut bad);
    }
    lp::done();
    eprintln!("歩 {steps}・任せた歩 {delegated}");
    // 版 3.105.0: 任せた歩の下限は置かない（任せる歩は 0 へ減らしていく数で、減らすたびに落ちる。任せるはずの歩を窓が答えないことは歩ごとの確かめが見る）
    assert!(steps >= 92, "歩が少ない: {steps}・{delegated}");
    bk.finish();
    assert!(bad.is_empty(), "{} 件の食い違い:\n{}", bad.len(), bad.join("\n"));
}
