//! 置き場（master_store）に書く道の突き合わせの手順（版 3.143.0。cards・sets・dashboards・presets・formats の 5 本の試験が同じ手順を
//! 写していたのを 1 か所に。採点「リファクタリングの計画」の案 G の段 4）。焼いた表の場面ごとに、同じ中身のフォルダへ問い合わせの並びを
//! 窓の道で当て、1 歩ごとの答えと、終わった後のマスタのファイル（中身の字まで）を焼いた答えと突き合わせる。delegates の歩（窓が読めない本文・
//! 前の版の int()・str() の字と同じにできない項目・置き場の行の形が違う・ASCII でない id の道）は、窓が答えないこと（製品では 503）を確かめる。
//! 試験ごとに違うのは Spec（表・比べるファイル・歩の下限・種をまく係）と、道の部品（route_of で受けると決めてから
//! answer。門番が要る道は部品の中で当てる）だけ。版 3.147.0 に、写しで持っていた 5 本（access_write・equip_rows・shifts・settings_write・
//! ui_defaults）も寄せた（採点「リファクタリング計画の見直し」（program/docs/SCORING_RECORDS.md の行）の T1）
use lotscope_core::access;
use lotscope_core::master_store::{Config, Store};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

/// 試験ごとの違い
#[derive(Default)]
pub struct Spec {
    /// 焼いた表の名（tests/baked/<table>.json）
    pub table: &'static str,
    /// 作業場所の名（common::work）
    pub work: &'static str,
    /// 比べるマスタのファイルの名の頭（前の版は権限を読むとき、ほかのマスタの共有のファイルも作った〈読みの副作用〉ので、道のマスタだけを比べる）
    pub files: &'static [&'static str],
    /// 歩の下限（焼いた表の歩が減っていないこと）
    pub min_steps: usize,
    /// 置き場を、共有にまだ無いマスタを読むときに種をまく係として覚えさせる（版 3.105.0。本物の窓は Lot::store_for）
    pub seeder: bool,
}

/// 道の部品が焼いた表から読む物（1 歩の全体と表の全体。歩に添えた値〈access_write の sources〉・表の頭の値〈ui_defaults の profileKeys〉を読む部品のため）
pub struct At<'a> {
    pub step: &'a Value,
    pub oracle: &'a Value,
}

/// 道の部品: (置き場, me, 方法, 道, 問い, 本文, 置き場の決め, 焼いた表の歩と表) → 答え。None は窓が答えない（製品では 503）
pub type Route<'a> = &'a dyn Fn(&Store, &Value, &str, &str, &str, &[u8], &access::Place, &At) -> Option<(u16, Value)>;

/// 時刻を伏せる（比べるのは形と中身）。断る言葉の中の「（年-月-日 時:分）」も伏せる（焼いた答えを作った分と、窓が答えた分が
/// 分の境をまたぐと字が違う。CI で 02:58 と 02:59 に分かれて落ちた）
pub fn norm(v: &Value) -> Value {
    if let Value::String(s) = v {
        let re = super::re(r"（\d{4}-\d{2}-\d{2} \d{2}:\d{2}）");
        return json!(re.replace_all(s, "（<t>）"));
    }
    match v {
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| {
                    let t = (k == "updated_at" || k == "updatedAt") && x.as_str().is_some_and(|s| !s.is_empty());
                    (k.clone(), if t { json!("<t>") } else { norm(x) })
                })
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
        _ => v.clone(),
    }
}

/// 場面の置き場の決め（conf.place）と書く人（who）→ 窓の置き場
pub fn store_of(conf: &Value, who: &Value) -> Store {
    let p = &conf["place"];
    let path = |k: &str| p[k].as_str().filter(|s| !s.is_empty()).map(PathBuf::from);
    let cache = path("cache").unwrap();
    Store::new(Config {
        data: path("data").unwrap(),
        defaults: path("defaults").unwrap(),
        share_dir: path("shareDir"),
        shared: p["shared"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect(),
        local_root: cache.parent().unwrap().to_path_buf(),
        cache,
        pc: who["pc"].as_str().unwrap_or("").into(),
        login: who["login"].as_str().unwrap_or("").into(),
        role: "rs".into(),
        lock_ttl: 20.0,
    })
}

/// 窓の道。None は窓が答えない（製品では 503）
fn ask(route: Route, store: &Store, conf: &Value, step: &Value, oracle: &Value) -> Option<(u16, Value)> {
    let (method, path) = (step["method"].as_str().unwrap(), step["path"].as_str().unwrap());
    // 書く道の本文の門（版 3.104.0）: 本物の道（Lot::handle_body）と同じく、門番・部品より先
    let gated = match super::gate(method, path, step["body"].as_str().unwrap_or("").as_bytes()) {
        Ok(b) => b,
        Err(a) => return Some(a),
    };
    let mut c = conf.clone();
    c["who"]["login"] = step["who"][0].clone();
    c["who"]["pc"] = step["who"][1].clone();
    let key = format!("{}@{}", step["who"][1].as_str().unwrap(), step["who"][0].as_str().unwrap());
    c["who"]["key"] = json!(key);
    let place = access::Place::from_json(&c["place"]);
    let revoked = access::revocation(place.presence.as_deref(), &key, chrono::Local::now().naive_local());
    let me = access::me(&c, revoked).expect("me");
    route(store, &me, method, path, step["query"].as_str().unwrap_or(""), &gated, &place, &At { step, oracle })
}

/// 置き場のマスタのファイル（共有・同梱の data/・写し。錠と書きかけの残りは無いこと）
fn files(spec: &Spec, root: &Path) -> Map<String, Value> {
    let mut out = Map::new();
    for d in ["share", "app/data", "local/master_cache"] {
        let Ok(rd) = std::fs::read_dir(root.join(d)) else { continue };
        let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        for n in names.into_iter().filter(|n| spec.files.iter().any(|p| n.starts_with(p))) {
            let b = std::fs::read(root.join(d).join(&n)).unwrap();
            out.insert(format!("{d}/{n}"), norm(&super::file_value(&b)));
        }
    }
    out
}

/// 焼いた表の全部の場面を窓の道で当て、食い違いを全部集めてから落とす
pub fn run(spec: &Spec, route: Route) {
    let base = super::work(spec.work);
    let mut bk = super::bake::Bake::open(spec.table, &base);
    let oracle = bk.table_oracle();
    let mut bad = vec![];
    let (mut steps, mut delegated) = (0, 0);
    for sc in oracle["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let store = std::sync::Arc::new(store_of(&sc["conf"], &sc["storeWho"]));
        if spec.seeder {
            lotscope_core::master_store::remember_seeder(&store);
        }
        for (i, st) in sc["steps"].as_array().unwrap().iter().enumerate() {
            steps += 1;
            let Some((status, got)) = ask(route, &store, &sc["conf"], st, &oracle) else {
                bad.push(format!("{name} [{i}] 窓が答えない: {} {} {}", st["method"], st["path"], st["body"]));
                continue;
            };
            let key = format!("{name} #{i}");
            let w = bk.want_step(&key);
            bk.note_step(&key, st, status, &got);
            let got = bk.s(&got);
            let want = &bk.s(&w.1);
            // 断る言葉も、前の版の思いがけない失敗（kind: error）の言葉も 1 字まで比べる（版 3.147.0。前は種類と状態だけ比べる試験があったが、
            // 言葉まで比べても全部の歩が同じだった）
            let same = super::diff(&norm(want), &norm(&got), "").is_none();
            if status as i64 != w.0 || !same {
                bad.push(format!(
                    "{name} [{i}] {} {}?{}: 焼いた答え {} {} / 窓 {status} {}",
                    st["method"].as_str().unwrap(),
                    st["path"].as_str().unwrap(),
                    st["query"].as_str().unwrap(),
                    w.0,
                    norm(want),
                    norm(&got)
                ));
            }
        }
        // 窓が答えない（製品では 503）歩（書く前に断る＝窓のファイルは変わらない）
        delegated += super::delegates(name, &sc["delegates"], &mut bad, |st| ask(route, &store, &sc["conf"], st, &oracle));
        // 終わった後のファイル: 共有と data/ は同じ。写しは窓が書いた物だけ（前の版は読むたびに写しを取り直した）が焼いた答えと同じ
        let fr = files(spec, Path::new(sc["rs"].as_str().unwrap()));
        check_files(&mut bk, name, fr, &mut bad);
    }
    // 版 3.105.0: 任せた歩の下限は置かない（任せる歩は 0 へ減らしていく数で、減らすたびに落ちる。任せるはずの歩を窓が答えないことは歩ごとの
    // 確かめが見る）
    eprintln!("{}: 歩 {steps}・任せた歩 {delegated}", spec.table);
    assert!(steps >= spec.min_steps, "歩が少ない: {steps}・{delegated}");
    bk.finish();
    assert!(bad.is_empty(), "{} 件の食い違い:\n{}", bad.len(), bad.join("\n"));
}

/// 終わった後のマスタのファイルを焼いた答えと比べる（共有と data/ は同じ。写しは窓が書いた物だけが同じ。錠と書きかけの残りは無いこと）。
/// 食い違いは bad に足す（置き場に書く道の突き合わせの試験の共通。版 3.143.0）
pub fn check_files(bk: &mut super::bake::Bake, name: &str, fr: Map<String, Value>, bad: &mut Vec<String>) {
    let fkey = format!("{name} ファイル");
    let fp = bk.want(&fkey);
    bk.note_files(&fkey, &Value::Object(fr.clone()));
    let fp = bk.s(&fp).as_object().cloned().unwrap_or_default();
    let fr: Map<String, Value> = bk.s(&Value::Object(fr)).as_object().cloned().unwrap();
    for (k, v) in &fr {
        if k.ends_with(".lock.json") || k.contains(".tmp") || k.contains(".gone") {
            bad.push(format!("{name}: 窓が残した {k}"));
        }
        if let Some(d) = super::diff(fp.get(k).unwrap_or(&Value::Null), v, k) {
            bad.push(format!("{name}: ファイル {d}"));
        }
    }
    for k in fp.keys().filter(|k| !k.starts_with("local/")) {
        if !fr.contains_key(k) {
            bad.push(format!("{name}: 窓に無いファイル {k}"));
        }
    }
}
