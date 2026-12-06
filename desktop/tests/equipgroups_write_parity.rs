//! 設備グループの道（src/equipgroups_write.rs）が前の版と同じ答えか、焼いた表（tests/baked/equipgroups.json）と突き合わせる（版 3.94.0）。
//! 焼いた表は場面ごとの中身の置き場（py は焼いた側・rs は窓の側）と問い合わせの並び・前の版の答えを持つ。ここでは rs に
//! 同じ並びを本物の窓の道（Lot::handle_body → equipgroups_route。門番・書く係・選べる設備を数えるダッシュボードの数え方）で当て、
//! 1 歩ごとの答え（状態・本文。断る言葉も 1 字まで。選べる設備の出どころと件数も）と、終わった後のファイル（共有・同梱の data/ の
//! 設備グループ）を焼いた答えと突き合わせる。窓が答えない（製品では 503）歩（delegates）は、窓が答えないことを見る。
//! ファイルの比べは共有（share）と同梱の data/ だけで、この PC の写し（local/master_cache）は比べない（窓は数えるために読んだマスタの写しを置かず、
//! 直すの誤りや錠では設備グループの写しも置かない。これまでの窓の道と同じ扱い）。共有・data/ のマスタのファイルの名前は全部の場面で比べ、
//! 任せる歩では窓が何も置かないことを見る。共有にまだ無い数える材料（作業実績・設備マスタ・データ元）は、版 3.105.0 から窓も前の版と
//! 同じ最初の版を置く（種まき。置いた中身も突き合わせる）。
//!
//! 版 3.117.0: 窓の答えを焼いた表（tests/baked/equipgroups.json）に持つ。表だけの形では、場面を表の宣言から作り、
//! 作り物の CM3 は app を import しない台本（program/tests/fakes_serve.py equipgroups）を起こしたままにして、焼いた答えと比べる。
//! 場面の配った設定の中の作り物の URL（流すたびに変わるポート）は、表では名前つきの印 @URL(cm3)。
//! 場面ごとの手順（Lot を起こす・歩を当てる・ファイルを比べる）は common::lot_parity（版 3.147.0）。

mod common;

use common::lot_parity as lp;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// この道が読むマスタ（設備グループと、選べる設備を数える作業実績・設備マスタ・データ元）。権限の係が読むマスタ（tab_access など）は
/// どの道でも門番が読むので、ここでは比べない（これまでの窓の道と同じ扱い）
const READS: [&str; 4] = ["equipment_groups.json", "work_log_files.json", "equipment_master.json", "data_sources.json"];

/// 共有・同梱の data/ にある、この道が読むマスタのファイルの名前
fn names(root: &Path) -> Vec<String> {
    let mut out = vec![];
    for d in ["share", "base/data"] {
        for f in READS {
            if root.join(d).join(f).exists() {
                out.push(format!("{d}/{f}"));
            }
        }
    }
    out
}

/// 答えの選べる設備（seen）に、出どころ（from）が src の設備があるか
fn seen_from(seen: &Value, src: &str) -> bool {
    seen.as_array().into_iter().flatten().any(|x| x["from"].as_array().is_some_and(|f| f.contains(&json!(src))))
}

#[test]
fn equipment_groups_match_the_baked_answers() {
    let base = common::work("equipgroups-write");
    let mut bk = common::bake::Bake::open("equipgroups", &base);
    // 作り物の CM3 は窓が問い合わせる間も起こしておく（版 3.96.0 から窓がスケジュールの係）。起こしたままの相手の台本を起こす
    bk.fakes = Some(("fakes_serve.py", vec!["equipgroups".to_string()]));
    let (live, oracle) = bk.live_table();
    let mut bad = vec![];
    let (mut steps, mut delegated, mut seen, mut placed_same, mut cm3_cases) = (0, 0, 0, 0, 0);
    for sc in oracle["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let lot = lp::lot_of(sc);
        let rs = PathBuf::from(sc["rs"].as_str().unwrap());
        // 一覧（最初の歩）の答えで、スケジュールの設備を数えたか（下の CM3 の場面の確かめ）
        let mut first_seen = Value::Null;
        let (s, d) = lp::walk(&mut bk, sc, &lot, &mut bad, &Value::clone, &lp::norm, |i, want| {
            if i == 0 {
                first_seen = want["seen"].clone();
            }
            // データ元の設備の列から数えた設備（出どころが場面のデータ元）がある答えを数える（数え方の突き合わせが空振りしていないか）
            if seen_from(&want["seen"], "仕掛") {
                seen += 1;
            }
        });
        (steps, delegated) = (steps + s, delegated + d);
        // 置かれたマスタのファイル: 窓（答えた歩＋任せた歩）と焼いた答え（答えた歩）で同じ名前。任せた歩で前の版が最初の版を置くマスタは、窓は置かない
        let nr = names(&rs);
        let nkey = format!("{name} 置かれたファイルの名前");
        let np = bk.want(&nkey);
        bk.note_files(&nkey, &json!(nr));
        let np: Vec<String> = np.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
        if np != nr {
            let only = |a: &[String], b: &[String]| a.iter().filter(|x| !b.contains(x)).cloned().collect::<Vec<_>>();
            bad.push(format!("{name}: 置かれたファイル 焼いた答えだけ {:?} / 窓だけ {:?}", only(&np, &nr), only(&nr, &np)));
        }
        // 共有にまだ無いマスタ（数える材料）の場面（版 3.105.0）: 窓も前の版と同じ最初の版を置く（種まき）。中身（版・行・置いた人）も同じ
        // （写しがあれば写し、写しも data/ も無ければ最初の中身〈program/app/master_defaults〉か空の版 1。時刻は伏せる）
        if let Some(absent) = sc["absent"].as_str() {
            let f = format!("share/{absent}.json");
            // 中身の場面のフォルダ（データ元の場所など）は焼いた側（py）の名前にそろえる
            let mine = std::fs::read(rs.join(&f))
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .and_then(|v| serde_json::from_str::<Value>(&lp::swap(sc, &v.to_string())).ok());
            let akey = format!("{name} 置いた最初の版");
            let want = bk.want(&akey);
            bk.note_files(&akey, mine.as_ref().unwrap_or(&Value::Null));
            match (bk.s(&want), mine.map(|m| bk.s(&m))) {
                (Value::Null, _) => bad.push(format!("{name}: {f} を焼いた答えが置かない")),
                (_, None) => bad.push(format!("{name}: {f} を窓が置かない")),
                (want, Some(got)) => match common::diff(&lp::norm(&want), &lp::norm(&got), &f) {
                    Some(d) => bad.push(format!("{name}: 置いた最初の版 {d}")),
                    None => placed_same += 1,
                },
            }
        }
        // スケジュールの元がある場面（版 3.94.0。CI の自己診断で見つけた）: 選べる設備は CM3 に届くかで変わる（届けばスケジュールの設備も数える）。
        // 版 3.96.0 から窓がスケジュールの係なので、一覧も書ける歩も窓が答え、上で焼いた答えと同じ答え。ここでは数えたかが場面どおりかを見る
        if let Some(cm3) = sc["cm3"].as_str() {
            let counted = seen_from(&first_seen, "スケジュール");
            if counted == (cm3 == "up") {
                cm3_cases += 1;
            } else {
                bad.push(format!("{name}: CM3 {cm3} で焼いた答えがスケジュールの設備を数えた {counted}"));
            }
        }
        let fr = lp::files(&rs, &["equipment_groups.json"], lp::norm);
        // 場面の写しは窓が答える前に取ってある（場面が置いた錠は check_files が除く）
        lp::check_files(&mut bk, name, &rs, fr, |_, _| false, &mut bad);
    }
    lp::done();
    drop(live);
    eprintln!("答えた歩 {steps}・任せた歩 {delegated}・データ元の設備を数えた答え {seen}・共有に無い数える材料を窓も同じに置いた場面 {placed_same}");
    // 版 3.105.0: 任せた歩の下限は置かない（任せる歩は 0 へ減らしていく数で、減らすたびに落ちる。任せるはずの歩を窓が答えないことは歩ごとの確かめが見る）
    assert!(steps >= 288, "歩が少ない: {steps}・{delegated}");
    assert!(placed_same >= 6, "共有にまだ無いマスタを窓と焼いた答えが同じに置く場面が空振り: {placed_same}");
    assert!(cm3_cases >= 2, "スケジュールの元の場面が空振り: {cm3_cases}");
    assert!(seen >= 40, "データ元の設備の列から数えた答えが少ない: {seen}");
    bk.finish();
    assert!(
        bad.is_empty(),
        "{} 件の食い違い:
{}",
        bad.len(),
        bad.join(
            "
"
        )
    );
}
