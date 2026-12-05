//! 道の表の静的な突き合わせ（版 3.144.0）: 表の行ごとに、門番・本文の門・道の門・振り分けの層の宣言が実の決めと同じか、
//! 前の版の Flask の道の一覧が表に含まれるかを見る。行動（本物の Lot に当てる）は src/lot/tests.rs の routes_table_*
use super::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn src(name: &str) -> String {
    std::fs::read_to_string(root().join("src").join(name)).unwrap()
}

/// 書く道（GET・HEAD 以外）
fn writes(d: &Decl) -> bool {
    !matches!(d.method, "GET" | "HEAD")
}

#[test]
fn every_row_is_one_route_and_its_sample_finds_itself() {
    let mut seen = BTreeSet::new();
    for d in ROUTES {
        assert!(seen.insert((d.method, d.rule)), "同じ道が 2 行: {} {}", d.method, d.rule);
        let got = find(d.method, &sample(d.rule));
        assert_eq!(got, Some(d), "見本の道 {} {} が別の行に当たる: {got:?}", d.method, sample(d.rule));
        assert_eq!(writes(d), d.perm != Perm::Read, "読む道だけが Read: {} {}", d.method, d.rule);
    }
    assert!(ROUTES.len() >= 170, "道が少ない: {}", ROUTES.len());
    assert!(rule_matches("/api/masters/worklog/<int:item_id>", "/api/masters/worklog/１２"), "全角の数字も数の段");
    assert!(!rule_matches("/api/masters/worklog/<int:item_id>", "/api/masters/worklog/order"));
    assert!(rule_matches("/api/settings/<path:key>", "/api/settings/a/b"));
    assert_eq!(encoded("/api/sources/s3"), "/api/%73ources/s3");
}

#[test]
fn the_flask_route_list_is_in_the_table() {
    // 前の版の Python の道の一覧（tests/baked/settings.bundle.json の oracle.routes。版 3.117 の create_app の道）は全部が表にあり、
    // 表で "py" と書いた行は一覧にある（一覧に無い道は足した版を書く）
    let b: Value = serde_json::from_slice(&std::fs::read(root().join("tests/baked/settings.bundle.json")).unwrap()).unwrap();
    let flask: BTreeSet<(String, String)> = b["oracle"]["routes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["method"].as_str().unwrap().into(), r["rule"].as_str().unwrap().into()))
        .collect();
    assert!(flask.len() >= 130, "{}", flask.len());
    for (m, r) in &flask {
        assert!(ROUTES.iter().any(|d| d.method == m && d.rule == r), "表に無い Flask の道: {m} {r}");
    }
    for d in ROUTES {
        let inflask = flask.contains(&(d.method.to_string(), d.rule.to_string()));
        assert_eq!(inflask, d.since == "py", "{} {}: since {}（Flask の一覧に {}）", d.method, d.rule, d.since, inflask);
    }
}

#[test]
fn the_guard_is_what_the_table_says() {
    // 門番は Guarded の道だけを、閲覧のみの PC で断る（符号で書いた道も同じ。版 3.143.1）
    let ro = json!({"flags": {"role": "一般ユーザー", "masterEdit": "閲覧のみ"}, "revoked": null});
    // NoWrite の道は見ない: 門番を呼ぶかは受け口が決め、書かない道は呼ばない（/api/sources/json/probe・preview は接頭辞では
    // データ元に当たるが、読むだけなので閲覧のみの PC も使える。版 3.120.0）。呼ばないことは lot/tests.rs の行動の試験が見る
    for d in ROUTES.iter().filter(|d| d.layer != Layer::Native && d.perm != Perm::NoWrite) {
        let p = sample(d.rule);
        let want = matches!(d.perm, Perm::Guarded(_));
        for q in [p.clone(), encoded(&p)] {
            let got = crate::access::guard(d.method, &q, &ro);
            assert_eq!(got.is_some(), want, "{} {q}: 表は {:?}・門番 {got:?}", d.method, d.perm);
        }
        if let Perm::Guarded(name) = d.perm {
            let msg = crate::access::guard(d.method, &p, &ro).unwrap().2;
            let admin = crate::access::master_scope(if name == "<name>" { "data_sources" } else { name }) == "admin";
            assert_eq!(msg.contains("管理のマスタ"), admin, "{} {}: マスタ {name} の言葉 {msg}", d.method, d.rule);
        }
    }
}

#[test]
fn the_body_gate_is_what_the_table_says() {
    // 本文の門（body::mode_of。表 body_routes.json の need・read・skip）と表の Body が同じ。書く道で表に無い（Off）物は理由がある
    let table: Value = serde_json::from_str(include_str!("../body_routes.json")).unwrap();
    let skip: BTreeSet<(String, String)> = table["rules"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|r| {
            let rule = r["rule"].as_str().unwrap().to_string();
            r["modes"].as_object().unwrap().iter().filter(|(_, v)| *v == "skip").map(move |(m, _)| (m.clone(), rule.clone()))
        })
        .collect();
    for d in ROUTES.iter().filter(|d| d.layer != Layer::Native) {
        let got = crate::body::mode_of(d.method, &sample(d.rule));
        let want = match d.body {
            Body::Need => Some("need"),
            Body::Read => Some("read"),
            Body::Skip | Body::Off(_) => None,
        };
        assert_eq!(got, want, "{} {}: 表は {:?}", d.method, d.rule, d.body);
        let skipped = skip.contains(&(d.method.to_string(), d.rule.to_string()));
        assert_eq!(skipped, d.body == Body::Skip, "{} {}: 表は {:?}・body_routes の skip {skipped}", d.method, d.rule, d.body);
        if let Body::Off(why) = d.body {
            assert!(!writes(d) || !why.is_empty(), "書く道で本文の門が無いなら理由を書く: {} {}", d.method, d.rule);
        }
    }
}

#[test]
fn the_path_gate_is_what_the_table_says_and_receivers_name_table_rules() {
    // 道の門（path_gate::fields_of。表 path_routes.json）と表の path_fields が同じ
    for d in ROUTES {
        let has = !crate::path_gate::fields_of(d.method, d.rule).is_empty();
        assert_eq!(has, d.path_fields, "{} {}", d.method, d.rule);
    }
    // 受け口は道の字を手で渡す（字を書き違えると fields_of が空を返し、黙って門が外れる）: 渡す字は表の path_fields の道と同じ
    let re = regex::Regex::new(r#"(?:path_gate::apply\("(\w+)", "([^"]+)"|gated\([^;]*?, "(/api/[^"]+)")"#).unwrap();
    let mut named = BTreeSet::new();
    for f in ["folder_browse.rs", "master_place.rs", "release_place.rs"] {
        let text = src(f);
        for c in re.captures_iter(&text) {
            let (m, r) = match (c.get(1), c.get(2), c.get(3)) {
                (Some(m), Some(r), _) => (m.as_str(), r.as_str()),
                (_, _, Some(r)) => ("POST", r.as_str()),
                _ => unreachable!(),
            };
            let d = ROUTES.iter().find(|d| d.method == m && d.rule == r);
            assert!(d.is_some_and(|d| d.path_fields), "{f} が道の門へ渡す {m} {r} は、表の道の欄のある行でない: {d:?}");
            named.insert((m.to_string(), r.to_string()));
        }
    }
    for d in ROUTES.iter().filter(|d| d.path_fields) {
        assert!(named.contains(&(d.method.to_string(), d.rule.to_string())), "道の欄のある {} {} を渡す受け口が無い", d.method, d.rule);
    }
}

#[test]
fn native_rows_are_the_window_arms() {
    // 窓そのものの道（main.rs の window_reads と native の腕）と表の Native の行が同じ
    let main = src("main.rs");
    let from = main.find("fn window_reads(").unwrap();
    let to = main[from..].find("\n}\n\n/// ").map(|i| from + i).unwrap();
    let body = &main[from..main[to + 3..].find("\n}\n").map(|i| to + 3 + i).unwrap()];
    let re = regex::Regex::new(r#"\("(GET|POST|PUT|DELETE)", "(/[^"]*)"\)"#).unwrap();
    let arms: BTreeSet<(String, String)> = re.captures_iter(body).map(|c| (c[1].to_string(), c[2].to_string())).collect();
    let rows: BTreeSet<(String, String)> =
        ROUTES.iter().filter(|d| d.layer == Layer::Native).map(|d| (d.method.to_string(), d.rule.to_string())).collect();
    assert_eq!(arms, rows, "main.rs の腕と表の Native の行");
    assert!(rows.len() >= 20, "{}", rows.len());
}

#[test]
fn shell_rows_are_the_shell_arms() {
    // shell::answer の腕（Lot の受け口より先に答える道）と表の Shell の行が同じ。腕の頭は
    // （"GET", "/api/health"）・（method @ ("GET" | "HEAD"), path @ ("/a" | "/b")）の形: 方法（HEAD は GET の写し）× 道の字
    let shell = src("shell.rs");
    let from = shell.find("pub fn answer(").unwrap();
    let body = &shell[from..from + shell[from..].find("\n}\n").unwrap()];
    let quoted = regex::Regex::new(r#""([^"]*)""#).unwrap();
    let mut arms = BTreeSet::new();
    for line in body.lines().map(str::trim).filter(|l| l.starts_with('(') && l.contains("=>")) {
        let head = &line[..line.find("=>").unwrap()];
        let words: Vec<String> = quoted.captures_iter(head).map(|c| c[1].to_string()).collect();
        let methods: Vec<&String> = words.iter().filter(|w| ["GET", "POST", "PUT", "DELETE"].contains(&w.as_str())).collect();
        for p in words.iter().filter(|w| w.starts_with('/')) {
            for m in &methods {
                arms.insert((m.to_string(), p.clone()));
            }
        }
    }
    let rows: BTreeSet<(String, String)> =
        ROUTES.iter().filter(|d| d.layer == Layer::Shell).map(|d| (d.method.to_string(), d.rule.to_string())).collect();
    assert_eq!(arms, rows, "shell.rs の腕と表の Shell の行");
    assert!(rows.len() >= 10, "{}", rows.len());
}
