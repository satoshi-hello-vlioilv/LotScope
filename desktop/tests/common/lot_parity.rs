//! 本物の Lot を起こして書く道を当てる突き合わせの共通（版 3.147.0。採点「リファクタリング計画の見直し」（program/docs/SCORING_RECORDS.md の行）の T1）。
//! conversions_write・equipgroups_write・sources_write・worklog_write の 4 本が写していた手順（場面ごとに環境を置いて Lot を起こす・
//! 答えの中の場面のフォルダを焼いた表の側の名前にそろえる・終わった後のファイルを焼いた答えと比べて、窓が残した錠と書きかけを探す）を 1 か所に。
//! 歩ごとの比べ方（ファイルID・大きな整数・数える材料）は試験ごとに違うので、各試験に残す
use lotscope_core::bundle::{Builder, Env};
use lotscope_core::lot::Lot;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// 時刻を伏せる（比べるのは形と中身）。断る言葉の中の「（年-月-日 時:分）」も伏せる（焼いた答えと窓が分の境をまたぐと字が違う）
pub fn norm(v: &Value) -> Value {
    norm_with(v, &|_, _| None)
}

/// norm に、欄ごとのそろえ（field が欄の名と値から替える値を返す。None なら norm のまま）を足した物
pub fn norm_with(v: &Value, field: &dyn Fn(&str, &Value) -> Option<Value>) -> Value {
    match v {
        Value::String(s) => json!(super::re(r"（[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}）").replace_all(s, "（<t>）")),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| {
                    let v = match field(k, x) {
                        Some(v) => v,
                        None if k == "updated_at" && x.as_str().is_some_and(|s| !s.is_empty()) => json!("<t>"),
                        None => norm_with(x, field),
                    };
                    (k.clone(), v)
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(|x| norm_with(x, field)).collect()),
        _ => v.clone(),
    }
}

/// 場面の環境（env の base・program・local・config）で束を組む係を持つ Lot を起こす。配った設定の置き場は環境変数で渡す
/// （GET /api/settings の config_file と同じ置き場。試験の終わりに done で外す）
pub fn lot_of(sc: &Value) -> Lot {
    let e = &sc["env"];
    let p = |k: &str| PathBuf::from(e[k].as_str().unwrap());
    // SAFETY: この試験の糸だけが環境を変える
    unsafe { std::env::set_var("LOTSCOPE_CONFIG", e["config"].as_str().unwrap()) };
    let lot = Lot::new(p("local").join("db_cache"));
    lot.set_bundle(Builder::new(Env { base: p("base"), program: p("program"), local: p("local"), config: p("config"), now: None }));
    lot
}

/// 足す行・元のキーを焼いた表と同じ並び（k001, k002, …）にする
pub fn numbered_keys(lot: &Lot) {
    let n = Arc::new(AtomicUsize::new(0));
    lot.set_new_key(Arc::new(move || format!("k{:03}", n.fetch_add(1, Ordering::SeqCst) + 1)));
}

/// 試験の終わり: 配った設定の置き場の環境変数を外す
pub fn done() {
    // SAFETY: この試験の糸だけが環境を変える
    unsafe { std::env::remove_var("LOTSCOPE_CONFIG") };
}

/// 答えの字の中の場面のフォルダ（rs。どの書き方も）を焼いた表の側（py）の名前にそろえる（JSON の字の中の形どうしで置き換える）
pub fn swap(sc: &Value, text: &str) -> String {
    super::swap_path_json(text, sc["rs"].as_str().unwrap(), sc["py"].as_str().unwrap())
}

/// 置き場のファイル（共有・同梱の data/ の names。無いファイルは入れない）を、そろえる係 norm を通して読む
pub fn files(root: &Path, names: &[&str], norm: impl Fn(&Value) -> Value) -> Map<String, Value> {
    let mut out = Map::new();
    for d in ["share", "base/data"] {
        for f in names {
            if let Ok(b) = std::fs::read(root.join(d).join(f)) {
                out.insert(format!("{d}/{f}"), norm(&super::file_value(&b)));
            }
        }
    }
    out
}

/// 終わった後のファイルを焼いた答えと比べ、共有・同梱の data/ に窓が残した錠と書きかけ（場面が置いた物と placed が言う物は除く）を探す。
/// 食い違いは bad に足す
pub fn check_files(
    bk: &mut super::bake::Bake,
    name: &str,
    rs: &Path,
    fr: Map<String, Value>,
    placed: impl Fn(&str, &str) -> bool,
    bad: &mut Vec<String>,
) {
    let fkey = format!("{name} ファイル");
    let fp = bk.want(&fkey);
    bk.note_files(&fkey, &Value::Object(fr.clone()));
    let fp = bk.s(&fp).as_object().cloned().unwrap_or_default();
    let fr: Map<String, Value> = bk.s(&Value::Object(fr)).as_object().cloned().unwrap();
    for (k, v) in &fp {
        if let Some(d) = super::diff(v, fr.get(k).unwrap_or(&Value::Null), k) {
            bad.push(format!("{name}: ファイル {d}"));
        }
    }
    for k in fr.keys().filter(|k| !fp.contains_key(*k)) {
        bad.push(format!("{name}: 窓だけのファイル {k}"));
    }
    for d in ["share", "base/data"] {
        for e in std::fs::read_dir(rs.join(d)).into_iter().flatten().flatten() {
            let f = e.file_name().to_string_lossy().into_owned();
            // 場面が置いたほかの PC の錠（焼いた表の側にも同じ物がある）は窓が残した物ではない
            let left = !bk.in_scene(&rs.join(d).join(&f)) && !placed(d, &f);
            if left && (f.ends_with(".lock.json") || f.contains(".tmp") || f.contains(".gone")) {
                bad.push(format!("{name}: 窓が残した {d}/{f}"));
            }
        }
    }
}

/// 場面の歩を窓の道（common::step）に当て、1 歩ごとの答え（状態・本文。断る言葉も 1 字まで）を焼いた答えと比べ、続けて
/// 窓が答えない（製品では 503）歩（delegates。書く前に断る＝ファイルは変わらない）を見る。返すのは（答えた歩, 任せた歩）。
/// 答えは窓が画面へ返す字（held::reply_bytes: 持っている NaN は null）を、大きな整数は桁のまま読む（common::json_keep）。
/// note は焼いた表に記す形へのそろえ（多くは何もしない）、norm は比べる前のそろえ、each は歩ごとに焼いた答えを見る係（数える材料など）
pub fn walk(
    bk: &mut super::bake::Bake,
    sc: &Value,
    lot: &Lot,
    bad: &mut Vec<String>,
    note: &dyn Fn(&Value) -> Value,
    norm: &dyn Fn(&Value) -> Value,
    mut each: impl FnMut(usize, &Value),
) -> (usize, usize) {
    let name = sc["name"].as_str().unwrap();
    let mut steps = 0;
    for (i, st) in sc["steps"].as_array().unwrap().iter().enumerate() {
        steps += 1;
        let Some((status, got)) = super::step(lot, st) else {
            bad.push(format!("{name} [{i}] 窓が答えない: {} {} {}", st["method"], st["path"], st["body"]));
            continue;
        };
        let text = String::from_utf8(lotscope_core::held::reply_bytes(&got)).unwrap();
        let got = super::json_keep(swap(sc, &text).as_bytes()).unwrap();
        let key = format!("{name} #{i}");
        let w = bk.want_step(&key);
        bk.note_step(&key, st, status, &note(&got));
        let want = bk.s(&w.1);
        each(i, &want);
        let (want, got) = (norm(&want), norm(&bk.s(&got)));
        let d = super::diff(&want, &got, "");
        if status as i64 != w.0 || d.is_some() {
            bad.push(format!(
                "{name} [{i}] {} {}?{} {}: 焼いた答え {} {} / 窓 {status} {}",
                st["method"].as_str().unwrap(),
                st["path"].as_str().unwrap(),
                st["query"].as_str().unwrap(),
                st["body"],
                w.0,
                d.unwrap_or_default(),
                got.to_string().chars().take(300).collect::<String>()
            ));
        }
    }
    let delegated = super::delegates(name, &sc["delegates"], bad, |st| super::step(lot, st));
    (steps, delegated)
}
