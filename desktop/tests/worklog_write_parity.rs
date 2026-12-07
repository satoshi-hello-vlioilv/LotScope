//! 作業実績の登録の道（src/worklog_write.rs。6 本）が前の版と同じ答えか（版 3.91.0）。焼いた表（desktop/tests/baked/worklog_write.json）の
//! 場面ごとに置き場（rs。実績のファイルのフォルダは共にする）を作り、問い合わせの並びを本物の窓の道（Lot::handle_body → worklog_route。門番・書く係・フォルダの覚え）で当て、
//! 1 歩ごとの答え（状態・本文。断る言葉も 1 字まで）と、終わった後のファイル（共有・同梱の data/）を突き合わせる。
//! 窓が答えない（製品では 503）歩（delegates）は、窓が答えないことを見る。足す行のキー（Lot::set_new_key）と古さを測る時刻（Lot::set_clock）は
//! 焼いた表と同じに差し替える。ファイルID は前の版と窓で書き方（装置の番号の幅・作った時刻の有無）が違ってよいので、
//! 同じファイルを指す ID（same_fid）を「<fid:ファイル名>」にそろえて比べる。
//! 場面ごとの手順（Lot を起こす・歩を当てる・ファイルを比べる）は common::lot_parity（版 3.147.0）。

mod common;

use common::lot_parity as lp;
use lotscope_core::lists::same_fid;
use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::Arc;

/// 欄が「ファイルID」で、焼いた表のファイル（fids）のどれかと同じファイルを指すなら「<fid:ファイル名>」
fn fid(fids: &Map<String, Value>, k: &str, x: &Value) -> Option<Value> {
    let f = x.as_str().filter(|_| k == "ファイルID")?;
    let (_, name) = fids.iter().find(|(p, _)| same_fid(p, f))?;
    Some(json!(format!("<fid:{}>", name.as_str().unwrap_or(""))))
}

/// ファイルID だけを「<fid:ファイル名>」にそろえる（焼いた表に記す形。時刻は焼く係のそろえる決まりが伏せる）
fn fid_only(v: &Value, fids: &Map<String, Value>) -> Value {
    match v {
        Value::Object(o) => {
            Value::Object(o.iter().map(|(k, x)| (k.clone(), fid(fids, k, x).unwrap_or_else(|| fid_only(x, fids)))).collect())
        }
        Value::Array(a) => Value::Array(a.iter().map(|x| fid_only(x, fids)).collect()),
        _ => v.clone(),
    }
}

#[test]
fn work_log_registration_matches_table() {
    let base = common::work("worklog-write");
    let mut bk = common::bake::Bake::open("worklog_write", &base);
    let oracle = bk.table_oracle();
    let mut bad = vec![];
    let (mut steps, mut delegated) = (0, 0);
    let fids = oracle["fids"].as_object().unwrap().clone();
    let now = oracle["now"].as_f64().unwrap();
    let norm = |v: &Value| lp::norm_with(v, &|k, x| fid(&fids, k, x));
    for sc in oracle["scenarios"].as_array().unwrap() {
        let lot = lp::lot_of(sc);
        lp::numbered_keys(&lot);
        lot.set_clock(Arc::new(move || now));
        // ファイルID は「<fid:ファイル名>」にそろえてから記す（作り直した場面では装置と inode が変わる）
        let (s, d) = lp::walk(&mut bk, sc, &lot, &mut bad, &|v| fid_only(v, &fids), &norm, |_, _| {});
        (steps, delegated) = (steps + s, delegated + d);
        let rs = Path::new(sc["rs"].as_str().unwrap());
        let fr = lp::files(rs, &["work_log_files.json"], norm);
        lp::check_files(&mut bk, sc["name"].as_str().unwrap(), rs, fr, |_, _| false, &mut bad);
    }
    lp::done();
    eprintln!("歩 {steps}・任せた歩 {delegated}");
    // 版 3.105.0: 任せた歩の下限は置かない（任せる歩は 0 へ減らしていく数で、減らすたびに落ちる。任せるはずの歩を窓が答えないことは歩ごとの確かめが見る）
    assert!(steps >= 75, "歩が少ない: {steps}・{delegated}");
    bk.finish();
    assert!(bad.is_empty(), "{} 件の食い違い:\n{}", bad.len(), bad.join("\n"));
}
