//! 「参照…」の 2 本（src/folder_browse.rs の handle・browse・places）が Python の道（前の版の settings の POST /api/fs/browse・
//! GET /api/fs/places と 前の版の folder_browse）と同じ答えか（版 3.101.0）。前の版の答え合わせ役 fs が 1 つのフォルダの木
//! （自然な並びの名前・隠し・記号リンク・目的ごとの印・400 を超える数・読めないフォルダ）に Python の道で問い合わせの並びを当て、
//! ここでは同じフォルダに同じ並びを窓の道で当て、答え（状態・本文。断る言葉も 1 字まで）を突き合わせる。窓が答えない（製品では 503）歩
//! （delegates）は、窓が答えないことを見る。字の整え（tidy: ntpath・posixpath の normpath）と区切り（crumbs: Path の anchor・parts）は、
//! POSIX と Windows の両方の決まりを 1 つの PC で事例の表（前の版の答え合わせ役 fs --tables）と突き合わせる。

mod common;

use da_core::access::Gate;
use da_core::folder_browse::{crumbs_for, handle, route_of, tidy_for};
use serde_json::{json, Value};
use std::path::Path;

fn unlock(dir: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir.join("tree").join("locked"), std::fs::Permissions::from_mode(0o755));
    }
    let _ = dir;
}

#[test]
fn tidy_and_crumbs_match_python() {
    let base = common::work("fs-tables");
    let mut bk = common::bake::Bake::open_part("fs", "tables", &base);
    (bk.strip, bk.strip_in) = (vec!["tidy".into(), "crumbs".into()], vec!["text"]);
    let t = bk.table_oracle();
    let mut bad = vec![];
    for c in t["tidy"].as_array().unwrap() {
        let (s, win) = (c["text"].as_str().unwrap(), c["win"].as_bool().unwrap());
        let key = format!("{s:?} win={win}");
        let w = bk.want(&key, || json!({"tidy": c["tidy"], "crumbs": c["crumbs"]}));
        let got = tidy_for(s, win);
        let cr = json!(crumbs_for(&got, win));
        bk.note(&key, "tidy", &json!({"tidy": got, "crumbs": cr}), &w);
        let (w, got, cr) = (bk.s(&w), bk.s(&json!(got)).as_str().unwrap().to_string(), bk.s(&cr));
        if Some(got.as_str()) != w["tidy"].as_str() {
            bad.push(format!("tidy {s:?} win={win}: Python {} / 窓 {got:?}", w["tidy"]));
            continue;
        }
        if cr != w["crumbs"] {
            bad.push(format!("crumbs {:?} win={win}: Python {} / 窓 {cr}", w["tidy"], w["crumbs"]));
        }
    }
    assert!(t["tidy"].as_array().unwrap().len() >= 40);
    bk.finish(&bad);
    let _ = std::fs::remove_dir_all(&base);
    assert!(bad.is_empty(), "{} 件:\n{}", bad.len(), bad.join("\n"));
}

#[test]
fn folder_browse_matches_python() {
    let base = common::work("fs");
    let mut bk = common::bake::Bake::open("fs", &base);
    let oracle = bk.table_oracle();
    let root = oracle["root"].as_str().unwrap().to_string();
    let esc = serde_json::to_string(&root).unwrap();
    let app_paths: Vec<(String, String, String)> = oracle["appPaths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| (a[0].as_str().unwrap().into(), a[1].as_str().unwrap().into(), a[2].as_str().unwrap().into()))
        .collect();
    let conf = oracle["conf"].clone();
    let answer = |st: &Value| {
        let (method, path) = (st["method"].as_str().unwrap(), st["path"].as_str().unwrap());
        let route = route_of(method, path).expect("参照… の道");
        let mut c = conf.clone();
        let (login, pc) = (st["who"][0].as_str().unwrap(), st["who"][1].as_str().unwrap());
        c["who"]["login"] = json!(login);
        c["who"]["pc"] = json!(pc);
        c["who"]["key"] = json!(da_core::bundle::terminal_key(login, pc));
        let pdir = Path::new(c["place"]["presence"].as_str().unwrap()).to_path_buf();
        let revoke = pdir.join(format!("{}.revoke.json", da_core::bundle::terminal_key("c1", "PC-4")));
        if st["revoke"] == true {
            std::fs::create_dir_all(&pdir).unwrap();
            let at = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
            std::fs::write(&revoke, json!({"by": "boss", "byPc": "PC-1", "reason": "点検", "at": at}).to_string()).unwrap();
        }
        let me = || Gate::default().me(&c);
        let paths = || Some(app_paths.clone());
        let body = st["body"].as_str().unwrap_or("");
        // Windows の表だけの形（版 3.117.3）: 宣言の「file://@ROOT」は posix の根（/ で始まる）の書き方。Windows の根（C:/…）では
        // 「file://C:/…」がサーバー名 C: になる（Windows の Python と比べる形も同じ答えで、場面の作り方の割れ）ので、Windows の file の URL の
        // 書き方（file:///C:/…・file://localhost/C:/…）にする。Python と比べる形は書き直さない（版 3.117.3 の 1 回目の Windows の CI の直し:
        // Python と比べる形でも書き直し、答え合わせ役の Python と窓に違う字を渡して [24][25][26] が食い違った）
        let body = if cfg!(windows) {
            common::re(r"(?i)(file://(?:localhost)?)@ROOT").replace_all(body, "${1}/@ROOT").into_owned()
        } else {
            body.to_string()
        };
        let body = body.replace("@ROOT", &esc[1..esc.len() - 1]);
        // 書く道の本文の門（版 3.104.0。本物の道 Lot::handle_body と同じく部品より先）
        let r = match common::gate(st["method"].as_str().unwrap(), st["path"].as_str().unwrap(), body.as_bytes()) {
            Err(a) => Some(a),
            // 前の版の比べる口（?engine=python）は窓の入口の 1 か所の決め（lot::old_engine・refuses_old_engine。版 3.131.0）で断る
            Ok(_)
                if da_core::lot::old_engine(st["query"].as_str().unwrap_or(""))
                    && da_core::lot::refuses_old_engine(st["method"].as_str().unwrap(), st["path"].as_str().unwrap()) =>
            {
                None
            }
            Ok(b) => handle(route, &b, &me, &paths),
        };
        if st["revoke"] == true {
            let _ = std::fs::remove_file(&revoke);
        }
        r
    };
    let mut bad = vec![];
    let (mut steps, mut delegated) = (0, 0);
    for (i, st) in oracle["steps"].as_array().unwrap().iter().enumerate() {
        // その場の OS で決まる歩（/ の中身・~nobody の家）は焼かない（事例の表 ospath_cases が見る）。Python と比べるときだけ見る
        // Windows（版 3.117.3 の 1 回目の CI の取り込みで見つけた）: 「~名前」は Windows では C:\Users\名前 になり、届いた所として
        // その PC の C:\Users の中（runner の利用者のフォルダ）を答える。Linux の ~nobody と同じく流す PC で決まる歩なので表と比べない
        let body_text = st["body"].as_str().unwrap_or("");
        // 同じく Windows の本物のドライブの根（「C:」「\\\\?\\C:\\x」の届いた所 C:\\。版 3.117.3 の 3 回目の CI: runner の C:\\ の中身 35 件と
        // 更新時刻を表に持ち、次の runner で落ちた）も流す PC で決まる。場面の中（@ROOT）でない、ドライブで始まる道の歩は表と比べない
        let path_of =
            serde_json::from_str::<Value>(body_text).ok().and_then(|b| b["path"].as_str().map(str::to_string)).unwrap_or_default();
        let drive = common::re(r"^(?:\\\\\?\\)?[A-Za-z]:").is_match(&path_of) && !path_of.contains("@ROOT");
        let os_bound =
            ["\"/\"", "~nobody"].iter().any(|b| body_text.contains(b)) || (cfg!(windows) && (body_text.contains("\"~") || drive));
        if os_bound {
            continue;
        }
        steps += 1;
        let Some((status, got)) = answer(st) else {
            bad.push(format!("[{i}] 窓が答えない: {} {}", st["path"], st["body"]));
            continue;
        };
        let key = format!("#{i:02}");
        let w = bk.want_step(&key, st);
        if !os_bound {
            bk.note_step(&key, st, status, &got, &w);
        }
        let (mut want, mut got) = (bk.s(&w.1), bk.s(&got));
        if os_bound {
            // その場の OS の「/」の中身は、Python と窓が答える間に /tmp などの更新時刻が分の境をまたぐと揺れる（作った後の採点で見つかった前からの形）。
            // 更新時刻は比べない（名前・種類・道は比べる）
            for v in [&mut want, &mut got] {
                for e in v["entries"].as_array_mut().into_iter().flatten() {
                    if let Some(o) = e.as_object_mut() {
                        o.remove("mtime");
                    }
                }
            }
        }
        if status as i64 != w.0 || common::diff(&want, &got, "").is_some() {
            bad.push(format!(
                "[{i}] {} {}: {}\n  Python {} {}\n  窓     {status} {got}",
                st["path"],
                st["body"],
                common::diff(&want, &got, "").unwrap_or_default(),
                w.0,
                want
            ));
        }
    }
    for st in oracle["delegates"].as_array().unwrap() {
        delegated += 1;
        if let Some((status, got)) = answer(st) {
            bad.push(format!("窓が答えた（答えない（製品では 503）はず） {} {}: 窓 {status} {got}", st["path"], st["body"]));
        }
    }
    eprintln!("歩 {steps}・Python に任せた歩 {delegated}");
    // 版 3.105.0: 任せた歩の下限は置かない（任せる歩は 0 へ減らしていく数で、減らすたびに落ちる。任せるはずの歩を窓が答えないことは歩ごとの確かめが、上限は予算〈common::check_budget〉が見る）
    assert!(steps >= 30, "歩が少ない: {steps}・{delegated}");
    bk.finish(&bad);
    unlock(&base.join("fs"));
    let _ = std::fs::remove_dir_all(&base);
    assert!(bad.is_empty(), "{} 件の食い違い:\n{}", bad.len(), bad.join("\n"));
}
