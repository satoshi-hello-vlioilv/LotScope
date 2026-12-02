//! 配布の置き場を変える 3 本（src/release_place.rs の handle・plan・Mover）が Python の道（前の版の settings の
//! POST /api/release/place/check・move・GET progress と 前の版の release_place）と同じ答えか（版 3.95.0）。
//! 前の版の答え合わせ役 release_place が場面ごとに同じ中身のフォルダを 3 つ（py・rs・pd）作り、py に Python の道で問い合わせの並びを当てる。
//! ここでは rs に同じ並びを窓の道（Lot::release_route と同じ順: ?engine=python → 道 → move は門番 gate → plan → 写す係）で当て、
//! 1 歩ごとの答え（状態・本文。断る言葉も 1 字まで）と、写し終えた後の進み具合（final）、終わった後のフォルダの中身
//! （ファイルの中身・大きさ・更新時刻〈copy2 と同じく元の時刻〉・権限）を突き合わせる。写しかけの一時フォルダが残らないことも見る。
//! 窓が答えない（製品では 503）歩（delegates）は、窓が答えないことを見る。
//! 比べない所: 道の字の場面のフォルダ（@ROOT にそろえる）・時刻（started・finished・elapsed）・一時フォルダの名前の pid と秒・
//! 権限を読めない理由（Python の例外の字。言葉の形は比べる）・Windows の OS の言葉（Python は errno と WinError で書き分ける）。
//! 権限の場面（読めないファイル・読めないフォルダ・書けない上のフォルダ・中を読めない置き場）は、root で流すと意味を持たない
//! （root は権限を見ずに読み書きできるので、写せる答えどうしを比べる）。CI は root でない利用者で動くので、そこでは Python の
//! PermissionError の答え（進み具合の error の字）と写しかけの片付けを必ず突き合わせる: oracle の "root" が偽なら、
//! Permission denied の答えを 3 つ以上比べたことを確かめる（版 3.95.0 の CI で、手元の root では一度も比べていなかったと分かった）。

mod common;

use da_core::access::Gate;
use da_core::release_place::{handle, join_for, py_oserror, py_path_for, route_of, settings_answer, Mover, Route};
use serde_json::{json, Map, Value};
use std::path::Path;

/// 比べる形へ: 場面のフォルダ → @ROOT・時刻を外す・一時フォルダの名前の pid と秒を伏せる・権限を読めない理由を伏せる
fn norm(v: &Value, root: &str) -> Value {
    match v {
        Value::String(s) => {
            // 場面のフォルダはどの書き方も（Windows の表だけの形: 宣言の「/」の道と窓の「\」・長い名前。common::mark_path）
            let s = common::mark_path(s, root, "@ROOT");
            let s = common::re(r"\.copying-\d+-\d+").replace_all(&s, ".copying-<pid>-<t>").into_owned();
            let s = common::re(r"権限を読めないので、置き場を変えられません（.*）。")
                .replace_all(&s, "権限を読めないので、置き場を変えられません（<理由>）。")
                .into_owned();
            if cfg!(windows) && s.starts_with("写せませんでした: ") && !s.ends_with("is a named pipe") {
                return json!("写せませんでした: <OS の言葉>");
            }
            json!(s)
        }
        Value::Object(o) => Value::Object(
            o.iter()
                .filter(|(k, _)| !matches!(k.as_str(), "started" | "finished" | "elapsed"))
                // 名乗りの「権限を読めない」理由は Python の例外の字（窓は窓の言葉）。あることと形を比べる
                .map(|(k, x)| (k.clone(), if k == "error" && o.contains_key("canRelease") { json!("<理由>") } else { norm(x, root) }))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(|x| norm(x, root)).collect()),
        _ => v.clone(),
    }
}

/// 道の字の @ROOT → 場面のフォルダ
/// 写せなかった時の進み具合（done・files）は、フォルダの中を読む順で決まる（読めないファイル・名前付きパイプに当たるまでに写した量）。
/// 読む順はファイル系の決めで、Python（os.scandir）と窓（read_dir）は同じフォルダなら同じ順だが、PC が違えば違う（ext4 は名前の
/// ハッシュの順でファイル系ごとに種が違い、tmpfs は作った順の逆）。版 3.115.0 の PR #115 の CI の直し: 手元で焼いた表の done 20・40・0 が
/// CI では 222・41・20 になって落ちた（TMPDIR を tmpfs〈/dev/shm〉にして再現。0・1・222 になる）。
/// 焼いた表に記す・表と比べるときだけ、state が failed の進み具合の done・files を「<読む順で変わる>」にする。Python と比べるとき
/// （同じファイル系の上）は数のまま比べる。失敗の言葉（どのファイルで止まったか）・total・totalFiles・state はどちらでも比べる
fn order_free(v: &Value) -> Value {
    match v {
        Value::Object(o) => {
            let failed = o.get("state").is_some_and(|s| s == "failed");
            Value::Object(
                o.iter()
                    .map(|(k, x)| {
                        let v = if failed && (k == "done" || k == "files") && x.is_number() {
                            json!("<読む順で変わる>")
                        } else {
                            order_free(x)
                        };
                        (k.clone(), v)
                    })
                    .collect(),
            )
        }
        Value::Array(a) => Value::Array(a.iter().map(order_free).collect()),
        _ => v.clone(),
    }
}

fn sub(x: &str, root: &str) -> String {
    x.replace("@ROOT", root)
}

/// 本文（JSON の字）の @ROOT → 場面のフォルダ（JSON の字として逃がす）
fn sub_json(x: &str, root: &str) -> String {
    let esc = serde_json::to_string(root).unwrap();
    x.replace("@ROOT", &esc[1..esc.len() - 1])
}

/// 権限の場面で落とした権限を戻す（root でない利用者でも作業フォルダを消せるように）
fn unlock(dir: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755));
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            unlock(&e.path());
        }
    }
}

/// 写し終えるまで待つ
fn wait_done(m: &Mover) -> Value {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while std::time::Instant::now() < end && m.progress()["state"] == "running" {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    m.progress()
}

/// 窓の道で 1 歩答える。None は窓が答えない（答えない（製品では 503））。GET /api/update/settings は窓の me から who を組み、
/// source は Python の答えの字を使う（効いている設定の重ね方は page_parity が突き合わせる）
fn answer(conf: &Value, st: &Value, root: &str, mover: &Mover, source: &str) -> Option<(u16, Value)> {
    let (method, path) = (st["method"].as_str().unwrap(), st["path"].as_str().unwrap());
    let route = route_of(method, path).expect("配布の置き場の道");
    let mut c = conf.clone();
    let (login, pc) = (st["who"][0].as_str().unwrap(), st["who"][1].as_str().unwrap());
    c["who"]["login"] = json!(login);
    c["who"]["pc"] = json!(pc);
    c["who"]["key"] = json!(da_core::bundle::terminal_key(login, pc));
    let me = || Gate::default().me(&c);
    if route == Route::Settings {
        return Some((200, settings_answer(source, &me(), c["place"]["shareDir"].as_str().unwrap_or(""))));
    }
    let body = sub_json(st["body"].as_str().unwrap_or(""), root);
    if st["hold"] == true {
        mover.hold(true);
    }
    // 書く道の本文の門（版 3.104.0。本物の道 Lot::handle_body と同じく部品より先）
    let r = match common::gate(method, path, body.as_bytes()) {
        Err(a) => Some(a),
        // 前の版の比べる口（?engine=python）は窓の入口の 1 か所の決め（lot::old_engine・refuses_old_engine。版 3.131.0）で断る
        Ok(_) if da_core::lot::old_engine(st["query"].as_str().unwrap_or("")) && da_core::lot::refuses_old_engine(method, path) => None,
        Ok(b) => handle(route, &b, &me, mover, &common::program()),
    };
    if st["hold"] == true {
        mover.hold(false);
    }
    r
}

/// 権限（oct(st_mode & 0o777)。Windows は比べない）
fn mode_of(m: &std::fs::Metadata) -> Option<String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Some(format!("0o{:o}", m.permissions().mode() & 0o777))
    }
    #[cfg(not(unix))]
    {
        let _ = m;
        None
    }
}

/// フォルダの中身（前の版の答え合わせ役 release_place の listing と同じ形）
fn listing(root: &Path) -> Map<String, Value> {
    let mut out = Map::new();
    fn walk(dir: &Path, root: &Path, out: &mut Map<String, Value>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let rel = p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            if ["app", "local", "share"].iter().any(|x| rel == *x || rel.starts_with(&format!("{x}/"))) {
                continue;
            }
            let lm = std::fs::symlink_metadata(&p).unwrap();
            if lm.file_type().is_symlink() {
                out.insert(rel, json!({"type": "link"}));
            } else if lm.is_dir() {
                out.insert(rel, json!({"type": "dir"}));
                walk(&p, root, out);
            } else if !lm.is_file() {
                out.insert(rel, json!({"type": "special"})); // 名前付きパイプなど（読むと止まる）
            } else {
                let mt = lm.modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
                // 権限の無いファイル（root でない利用者。CI）は中身を比べず印にする（oracle の listing と同じ）
                let sha = std::fs::read(&p).map(|d| da_core::bundle::sha1_hex(&d)).unwrap_or_else(|_| "<読めない>".into());
                let mut f = json!({"type": "file", "size": lm.len(), "mtimeNs": mt.to_string(), "sha1": sha});
                if let Some(m) = mode_of(&lm) {
                    f["mode"] = json!(m);
                }
                out.insert(rel, f);
            }
        }
    }
    walk(root, root, &mut out);
    out
}

/// str(Path(上のフォルダ) / 名前) の事例の表（POSIX と Windows の決まりを 1 つの PC で）
#[test]
fn joined_paths_match_python() {
    let base = common::work("release-tables");
    let mut bk = common::bake::Bake::open_part("release_place", "tables", &base);
    (bk.strip, bk.strip_in) = (["posix", "win", "posixBase", "winBase", "str"].map(String::from).to_vec(), vec!["parent", "errno"]);
    let oracle = bk.table_oracle();
    let mut bad = vec![];
    for (n, c) in oracle["joins"].as_array().unwrap().iter().enumerate() {
        let up = da_core::pyfmt::strip(c["parent"].as_str().unwrap()).trim_matches('"').to_string();
        let name = c["name"].as_str().unwrap();
        let key = format!("join #{n:02}");
        let w = bk.want(&key, || json!({"posix": c["posix"], "win": c["win"], "posixBase": c["posixBase"], "winBase": c["winBase"]}));
        let mut g = json!({});
        for (win, key, bkey) in [(false, "posix", "posixBase"), (true, "win", "winBase")] {
            let b = py_path_for(&up, win);
            let got = join_for(&b, name, win);
            if bk.s(&json!(b)) != bk.s(&w[bkey]) || bk.s(&json!(got)) != bk.s(&w[key]) {
                bad.push(format!("{key} {:?} / {name}: Python {} {} / 窓 {b} {got}", c["parent"], w[bkey], w[key]));
            }
            (g[key], g[bkey]) = (json!(got), json!(b));
        }
        bk.note(&key, "join", &g, &w);
    }
    // OSError の str（Linux の errno と文。Windows では表が空）。Windows の表だけの形（版 3.117.3）は表の宣言（posix の errno と文）を
    // 読むが、Windows の OS の文は errno の番号でも別の文になるので流さない（Windows の Python と比べる形と同じく 0 歩。nt の表の skip）
    let oserrors = if cfg!(windows) { vec![] } else { oracle["oserrors"].as_array().unwrap().clone() };
    for (k, c) in oserrors.iter().enumerate() {
        let n = c["errno"].as_i64().unwrap() as i32;
        let text = std::io::Error::from_raw_os_error(n).to_string();
        let msg = text.rsplit_once(" (os error ").map(|(m, _)| m.to_string()).unwrap_or(text);
        let got = py_oserror(Some(n), &msg, c["a"].as_str(), c["b"].as_str());
        let key = format!("oserror #{k:02}");
        let w = bk.want(&key, || c["str"].clone());
        bk.note(&key, "oserror", &json!(got), &w);
        if got != w {
            bad.push(format!("OSError: Python {w} / 窓 {got}"));
        }
    }
    assert!(oracle["joins"].as_array().unwrap().len() >= 40, "事例が少ない");
    bk.finish(&bad);
    let _ = std::fs::remove_dir_all(&base);
    assert!(bad.is_empty(), "{} 件の食い違い:\n{}", bad.len(), bad.join("\n"));
}

/// 読む順で変わるのは、写せなかった時の done・files だけ（版 3.115.0 の PR #115 の CI の直し）。失敗の言葉・total・totalFiles・state と、
/// 写し終えた答えの done・files は伏せない
#[test]
fn only_the_progress_of_a_failed_copy_is_free_of_the_reading_order() {
    let failed = json!({"final": {"state": "failed", "done": 20, "files": 1, "total": 2275, "totalFiles": 8, "error": "写せませんでした: x"}, "status": 200});
    let f = order_free(&failed);
    assert_eq!(f["final"]["done"], "<読む順で変わる>");
    assert_eq!(f["final"]["files"], "<読む順で変わる>");
    assert_eq!(
        order_free(
            &json!({"final": {"state": "failed", "done": 222, "files": 3, "total": 2275, "totalFiles": 8, "error": "写せませんでした: x"}, "status": 200})
        ),
        f
    );
    for (k, v) in [("total", json!(1)), ("totalFiles", json!(9)), ("error", json!("写せませんでした: y")), ("state", json!("done"))]
    {
        let mut other = failed.clone();
        other["final"][k] = v;
        assert_ne!(order_free(&other), f, "{k} は比べる");
    }
    let done = json!({"state": "done", "done": 2275, "files": 8});
    assert_eq!(order_free(&done), done, "写し終えた答えは数のまま");
    assert_eq!(order_free(&json!([{"state": "failed", "done": 1}]))[0]["done"], "<読む順で変わる>");
}

#[test]
fn release_place_matches_python() {
    let base = common::work("release");
    let mut bk = common::bake::Bake::open("release_place", &base);
    bk.strip = ["status", "json", "final", "files", "filesPd"].map(String::from).to_vec();
    bk.strip_in = vec!["method", "sync", "roots"];
    bk.drop = vec!["rootUser", "root"];
    let oracle = bk.table_oracle();
    let mut bad = vec![];
    // 焼いた表と比べる流し方（Python 無し）では、表の答え（読む順で変わる数を伏せてある）と同じ形にして比べる。Python と比べるときは数のまま
    let cmp = order_free;
    let (mut steps, mut delegated, mut copied, mut denied) = (0, 0, 0, 0);
    for sc in oracle["scenarios"].as_array().unwrap() {
        let name = sc["name"].as_str().unwrap();
        let (py, rs) = (sc["roots"]["py"].as_str().unwrap(), sc["roots"]["rs"].as_str().unwrap());
        let mover = Mover::new(None);
        for (i, st) in sc["steps"].as_array().unwrap().iter().enumerate() {
            steps += 1;
            if let Some(s) = st.get("sync") {
                // 写す係をその場で動かす（2 つの PC が同じ置き場を写す形）
                let got = Mover::new(None).run_sync(&sub(s["src"].as_str().unwrap(), rs), &sub(s["dest"].as_str().unwrap(), rs));
                let key = format!("{name} #{i}");
                let w = bk.want(&key, || norm(&st["json"], py));
                bk.note(&key, "sync", &order_free(&norm(&got, rs)), &order_free(&w));
                denied += w.to_string().contains("Permission denied") as usize;
                if let Some(d) = common::diff(&bk.s(&w), &bk.s(&cmp(&norm(&got, rs))), "") {
                    bad.push(format!("{name} [{i}] 写す係: {d}"));
                }
                continue;
            }
            let key = format!("{name} #{i}");
            let w = bk.want(&key, || {
                let f = if st["wait"] == true { norm(&st["final"], py) } else { Value::Null };
                json!({"status": st["status"], "json": norm(&st["json"], py), "final": f})
            });
            let Some((status, got)) = answer(&sc["conf"], st, rs, &mover, w["json"]["source"].as_str().unwrap_or("")) else {
                bad.push(format!("{name} [{i}] 窓が答えない: {} {} {}", st["method"], st["path"], st["body"]));
                continue;
            };
            let (want, gotn) = (bk.s(&w["json"]), bk.s(&cmp(&norm(&got, rs))));
            let mut g = json!({"status": status, "json": norm(&got, rs), "final": null});
            if status as i64 != w["status"].as_i64().unwrap_or(0) || common::diff(&want, &gotn, "").is_some() {
                bad.push(format!(
                    "{name} [{i}] {} {} {}: Python {} {want} / 窓 {status} {gotn}",
                    st["method"].as_str().unwrap(),
                    st["path"].as_str().unwrap(),
                    st["body"],
                    w["status"]
                ));
            }
            if st["wait"] == true {
                copied += 1;
                let fin = wait_done(&mover);
                g["final"] = norm(&fin, rs);
                denied += w["final"].to_string().contains("Permission denied") as usize;
                if let Some(d) = common::diff(&bk.s(&w["final"]), &bk.s(&cmp(&norm(&fin, rs))), "") {
                    bad.push(format!("{name} [{i}] 写し終えた後の進み具合: {d}\n  Python {}\n  窓     {}", w["final"], norm(&fin, rs)));
                }
            }
            bk.note(&key, &common::bake::route_of(st), &order_free(&g), &order_free(&w));
        }
        for st in sc["delegates"].as_array().unwrap() {
            delegated += 1;
            if let Some((status, got)) = answer(&sc["conf"], st, rs, &mover, "") {
                bad.push(format!(
                    "{name}: 窓が答えた（答えない（製品では 503）はず） {} {} {}: 窓 {status} {got}",
                    st["method"], st["path"], st["body"]
                ));
            }
        }
        // 終わった後のフォルダ: 写した物の中身・時刻・権限まで Python と同じ。写しかけの一時フォルダが残らない
        let got = listing(Path::new(rs));
        let fkey = format!("{name} ファイル");
        let w = bk.want(&fkey, || sc["files"].clone());
        bk.note(&fkey, "files", &Value::Object(got.clone()), &w);
        let (w, got) = (bk.s(&w), bk.s(&Value::Object(got)).as_object().cloned().unwrap());
        let want = w.as_object().unwrap();
        for k in got.keys().filter(|k| k.contains(".copying-")) {
            bad.push(format!("{name}: 写しかけが残った {k}"));
        }
        for k in want.keys().chain(got.keys()) {
            if let Some(d) = common::diff(want.get(k).unwrap_or(&Value::Null), got.get(k).unwrap_or(&Value::Null), k) {
                bad.push(format!("{name}: フォルダの中身 {d}"));
            }
        }
    }
    eprintln!(
        "歩 {steps}・写し終えるまで見た歩 {copied}・Python に任せた歩 {delegated}・権限の答え（Permission denied）を比べた歩 {denied}"
    );
    // 任せた歩には下限を置かない（版 3.104.0。段 ① から 0 へ減らしていく数で、Windows では 9 になり落ちた）。任せるはずの歩を窓が
    // 答えないことは上の歩ごとに、任せる歩の上限は予算（common::check_budget）が見る
    assert!(steps >= 70 && copied >= 2, "歩が少ない: {steps}・{copied}");
    if cfg!(unix) && common::bake::variant() == "user" {
        assert!(denied >= 3, "root でないのに権限の答え（Permission denied）を比べた歩が少ない: {denied}");
    }
    bk.finish(&bad);
    unlock(&base);
    let _ = std::fs::remove_dir_all(&base);
    assert!(bad.is_empty(), "{} 件の食い違い:\n{}", bad.len(), bad.join("\n"));
}
