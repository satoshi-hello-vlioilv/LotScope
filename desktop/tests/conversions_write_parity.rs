//! 変換表の道（src/conversions_write.rs）が前の版と同じ答えか、焼いた表（tests/baked/conversions.json）と突き合わせる（版 3.93.0）。
//! 焼いた表は場面ごとの中身の置き場（py は焼いた側・rs は窓の側）と問い合わせの並び・前の版の答えを持つ。ここでは rs に
//! 同じ並びを本物の窓の道（Lot::handle_body → conversions_route。門番・書く係）で当て、1 歩ごとの答え（状態・本文。断る言葉も 1 字まで）と、
//! 終わった後のファイル（共有・同梱の data/ の変換表と標準）を焼いた答えと突き合わせる。窓が答えない（製品では 503）歩（delegates）は、窓が答えないことを見る。
//! 取り込みで標準にもする 2 回の書き込みの間に錠を置く場面は、conversions_write::set_between_writes で焼いた場面と同じ錠のファイルを置く。
//! 場面ごとの手順（Lot を起こす・歩を当てる・ファイルを比べる）は common::lot_parity（版 3.147.0）。

mod common;

use common::lot_parity as lp;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn conversion_tables_match_the_baked_answers() {
    let base = common::work("conversions-write");
    // 版 3.116.0: 窓の答えと終わった後のファイルを焼いた表（tests/baked/conversions.json。詰めた形）にも持つ
    let mut bk = common::bake::Bake::open("conversions", &base);
    let oracle = bk.table_oracle();
    let mut bad = vec![];
    let (mut steps, mut delegated) = (0, 0);
    for sc in oracle["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let lot = lp::lot_of(sc);
        let rs = PathBuf::from(sc["rs"].as_str().unwrap());
        let hook = sc["between"].as_str().map(|lock| {
            let (file, lock) = (rs.join("share").join("master.lock.json"), lock.to_string());
            Arc::new(move || std::fs::write(&file, &lock).unwrap()) as Arc<dyn Fn() + Send + Sync>
        });
        lotscope_core::conversions_write::set_between_writes(hook);
        let (s, d) = lp::walk(&mut bk, sc, &lot, &mut bad, &Value::clone, &lp::norm, |_, _| {});
        (steps, delegated) = (steps + s, delegated + d);
        lotscope_core::conversions_write::set_between_writes(None);
        let fr = lp::files(&rs, &["conversions.json", "conversion_defaults.json"], lp::norm);
        // 書き込みの間に置く錠（between。焼いた側にも同じ錠が残る）は窓が残した物ではない
        let between = sc["between"].is_string();
        lp::check_files(&mut bk, name, &rs, fr, |d, f| between && d == "share" && f == "master.lock.json", &mut bad);
    }
    lp::done();
    eprintln!("歩 {steps}・任せた歩 {delegated}");
    // 版 3.105.0: 任せた歩の下限は置かない（任せる歩は 0 へ減らしていく数で、減らすたびに落ちる。任せるはずの歩を窓が答えないことは歩ごとの確かめが見る）
    assert!(steps >= 243, "歩が少ない: {steps}・{delegated}");
    bk.finish();
    assert!(bad.is_empty(), "{} 件の食い違い:\n{}", bad.len(), bad.join("\n"));
}
