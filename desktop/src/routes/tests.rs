//! 道の表の静的な突き合わせ（版 3.144.0）: 表の行ごとに、門番・本文の門・道の門・振り分けの層の宣言が実の決めと同じか、
//! 前の版の Flask の道の一覧が表に含まれるかを見る。行動（本物の Lot に当てる）は src/lot/tests.rs の routes_table_*
use super::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// src のファイルの字（改行は LF にそろえる: Windows の取り出しは CRLF で、関数の終わり "\n}\n" や腕の字下げの読みが外れる）
fn src(name: &str) -> String {
    std::fs::read_to_string(root().join("src").join(name)).unwrap().replace("\r\n", "\n")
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
        // 門番が見るマスタの名と表の名が同じ（"<name>" は見本の道の data_sources）。名の取り違え（rolls を equipment_master と書く）を止める
        let name = match d.perm {
            Perm::Guarded("<name>") => Some("data_sources"),
            Perm::Guarded(n) => Some(n),
            _ => None,
        };
        for q in [p.clone(), encoded(&p)] {
            assert_eq!(crate::access::guarded_master(d.method, &q).as_deref(), name, "{} {q}: 表は {:?}", d.method, d.perm);
        }
        if let Some(name) = name {
            let msg = crate::access::guard(d.method, &p, &ro).unwrap().2;
            let admin = crate::access::master_scope(name) == "admin";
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
    // 道の門（path_gate::fields_of。表 path_routes.json）と表の fields が同じ
    for d in ROUTES {
        let has = !crate::path_gate::fields_of(d.method, d.rule).is_empty();
        assert_eq!(has, d.fields == Fields::Gated, "{} {}", d.method, d.rule);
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
            assert!(d.is_some_and(|d| d.fields == Fields::Gated), "{f} が道の門へ渡す {m} {r} は、表の道の欄のある行でない: {d:?}");
            named.insert((m.to_string(), r.to_string()));
        }
    }
    for d in ROUTES.iter().filter(|d| d.fields == Fields::Gated) {
        assert!(named.contains(&(d.method.to_string(), d.rule.to_string())), "道の欄のある {} {} を渡す受け口が無い", d.method, d.rule);
    }
}

/// match の腕の頭を読む → (方法, 道) の並びと腕の中身。頭は ("GET", "/x")・("GET" | "HEAD", "/x")・(method @ ("GET" | "HEAD"), path @ ("/a" | "/b"))
/// の形（方法〈HEAD は GET の写しなので数えない〉× 道の字）。頭が 2 行にわたる腕・道の字を持たない頭は読めないので落とす（読み落とした腕は
/// 表と腕の両方から消えても合ってしまう）。腕の中身は次の頭までの字
fn arms(body: &str) -> Vec<(Vec<(String, String)>, String)> {
    let head = regex::Regex::new(r#"^\s*\((?:"|method\b|[a-z_]+ @)"#).unwrap();
    let quoted = regex::Regex::new(r#""([^"]*)""#).unwrap();
    let mut out: Vec<(Vec<(String, String)>, String)> = vec![];
    for line in body.lines() {
        if head.is_match(line) {
            let h = line.split("=>").next().unwrap();
            assert!(line.contains("=>"), "腕の頭が 2 行にわたる（読めない）: {line}");
            let words: Vec<String> = quoted.captures_iter(h).map(|c| c[1].to_string()).collect();
            let methods: Vec<&String> = words.iter().filter(|w| ["GET", "POST", "PUT", "DELETE"].contains(&w.as_str())).collect();
            let pairs: Vec<(String, String)> =
                words.iter().filter(|w| w.starts_with('/')).flat_map(|p| methods.iter().map(move |m| (m.to_string(), p.clone()))).collect();
            assert!(!pairs.is_empty(), "方法と道の字を読めない腕の頭: {line}");
            out.push((pairs, line.to_string()));
        } else if let Some(last) = out.last_mut() {
            last.1.push('\n');
            last.1.push_str(line);
        }
    }
    out
}

/// 腕の頭の数（最初の腕と同じ字下げで、注・`_ =>`・閉じかっこでない行。頭が 2 行にわたる腕も 1 行目を数える）。arms が読めた数と比べて、
/// 読み落とした腕を見つける
fn arm_heads(body: &str, first: &str) -> usize {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let want = indent(first);
    body.lines()
        .filter(|l| indent(l) == want && !l.trim().is_empty())
        .map(str::trim)
        .filter(|l| !l.starts_with("//") && !l.starts_with("_ =>") && !l.starts_with('}') && !l.starts_with(')'))
        .count()
}

/// 関数の中身（頭の行から、行頭の } まで）
fn fn_body<'a>(text: &'a str, head: &str) -> &'a str {
    let from = text.find(head).unwrap_or_else(|| panic!("{head} が無い"));
    &text[from..from + text[from..].find("\n}\n").unwrap()]
}

#[test]
fn native_rows_are_the_window_arms() {
    // 窓そのものの道（main.rs の window_reads と native の腕）と表の Native の行が同じ。腕の頭の数と読めた頭の数も同じ（読み落としが無い）。
    // native の頭の or_else の中の match だけを読む（その前の行は window_reads を呼ぶ形）
    let main = src("main.rs");
    let (wr, nat) = (fn_body(&main, "fn window_reads("), fn_body(&main, "fn native("));
    let nat = &nat[nat.find("match (req.method, req.path)").unwrap()..];
    let (a, b) = (arms(wr), arms(nat));
    assert_eq!(a.len(), arm_heads(&wr[wr.find("match").unwrap()..], &a[0].1), "window_reads の腕の頭の数と読めた頭の数");
    assert_eq!(b.len(), arm_heads(nat, &b[0].1), "native の腕の頭の数と読めた頭の数");
    let got: Vec<_> = a.into_iter().chain(b).collect();
    let mut arm_rows = BTreeSet::new();
    for (pairs, text) in &got {
        // 更新の係の書く道（設定を読んで Updater の place・distribute・set_masters・set_recommended・remove を呼ぶ腕）は表で Checked(Updater)。
        // GET /__desktop/release も設定を読むが、読む道なので Read
        let reads_settings = text.contains("update_settings(&lot)");
        for (m, p) in pairs {
            let updater = reads_settings && m != "GET";
            arm_rows.insert((m.clone(), p.clone()));
            let d = ROUTES.iter().find(|d| d.method == m && d.rule == p);
            assert_eq!(d.map(|d| d.perm == Perm::Checked(Gate::Updater)), Some(updater), "{m} {p}: 表 {d:?}・腕が更新の係を呼ぶ {updater}");
        }
    }
    let rows: BTreeSet<(String, String)> =
        ROUTES.iter().filter(|d| d.layer == Layer::Native).map(|d| (d.method.to_string(), d.rule.to_string())).collect();
    assert_eq!(arm_rows, rows, "main.rs の腕と表の Native の行");
    assert!(rows.len() >= 20, "{}", rows.len());
    // 腕は道の字の完全一致で当てる（符号で書いた道は当たらない）ので、Native の行はどれも Decode::No
    for d in ROUTES.iter().filter(|d| d.layer == Layer::Native) {
        assert_eq!(d.decode, Decode::No, "{} {}", d.method, d.rule);
    }
}

#[test]
fn shell_rows_are_the_shell_arms() {
    // shell::answer の腕（Lot の受け口より先に答える道）と表の Shell の行が同じ。腕の頭の数と読めた頭の数も同じ（最後の (method, path) は
    // handle_body へ回す腕で、道の字を持たないので、その前までを読む）
    let shell = src("shell.rs");
    let body = fn_body(&shell, "pub fn answer(");
    let body = &body[..body.find("(method, path) =>").unwrap()];
    let got = arms(body);
    assert_eq!(got.len(), arm_heads(body, &got[0].1), "腕の頭の数と読めた頭の数");
    let arm_rows: BTreeSet<(String, String)> = got.into_iter().flat_map(|(p, _)| p).collect();
    let rows: BTreeSet<(String, String)> =
        ROUTES.iter().filter(|d| d.layer == Layer::Shell).map(|d| (d.method.to_string(), d.rule.to_string())).collect();
    assert_eq!(arm_rows, rows, "shell.rs の腕と表の Shell の行");
    assert!(rows.len() >= 10, "{}", rows.len());
    // 先の層が答える道は、表にその層の行がある
    for (m, p, why) in SHADOWED {
        assert!(ROUTES.iter().any(|d| d.method == *m && d.rule == *p && d.layer != Layer::Lot), "{m} {p}（{why}）");
    }
}

#[test]
fn the_table_is_in_its_stated_order_and_gone_rows_say_why() {
    // 並び（頭のコメント）: Native の行が先、その後は層によらず道の字の順・同じ道は GET・POST・PUT・DELETE の順
    let rank = |m: &str| ["GET", "POST", "PUT", "DELETE"].iter().position(|x| *x == m).unwrap();
    let key = |d: &Decl| (d.layer != Layer::Native, d.rule, rank(d.method));
    for w in ROUTES.windows(2) {
        assert!(key(&w[0]) < key(&w[1]), "並びが違う: {} {} → {} {}", w[0].method, w[0].rule, w[1].method, w[1].rule);
    }
    let gone: Vec<&Decl> = ROUTES.iter().filter(|d| matches!(d.layer, Layer::Gone(_))).collect();
    assert!(!gone.is_empty());
    for d in gone {
        let Layer::Gone(why) = d.layer else { unreachable!() };
        assert!(why.chars().count() >= 10, "答えない道は理由を書く: {} {}", d.method, d.rule);
    }
}

/// 表の 4 つの口の共通の振り分け（版 3.147.0 で 6 つの係の同じ形を 1 か所に）: 頭の GET・POST、頭/<int:id> の PUT・DELETE だけに答える。
/// id は \d+（全角・アラビア文字などの数字も）で、i64 に入らない桁もそのまま。似た道（頭の続き・区切りの無い字・数でない id）には答えない
#[test]
fn crud_answers_only_the_four_table_routes() {
    use crate::routes::{crud, Crud};
    let id = |s: &str| crate::pyfmt::path_int(s).unwrap();
    let h = "/api/dashboard-sets";
    assert_eq!(crud("GET", h, h), Some(Crud::List));
    assert_eq!(crud("POST", h, h), Some(Crud::Create));
    assert_eq!(crud("PUT", "/api/dashboard-sets/12", h), Some(Crud::Update(id("12"))));
    assert_eq!(crud("DELETE", "/api/dashboard-sets/１２", h), Some(Crud::Delete(id("12"))), "全角の数字");
    assert_eq!(crud("PUT", "/api/dashboard-sets/٣", h), Some(Crud::Update(id("3"))), "アラビア文字の数字");
    let big = "99999999999999999999999";
    assert_eq!(crud("PUT", &format!("{h}/{big}"), h), Some(Crud::Update(id(big))), "i64 に入らない桁");
    for (m, p) in [
        ("GET", "/api/dashboard-sets/12"),
        ("POST", "/api/dashboard-sets/12"),
        ("DELETE", "/api/dashboard-sets"),
        ("PUT", "/api/dashboard-sets/"),
        ("PUT", "/api/dashboard-sets/1a"),
        ("PUT", "/api/dashboard-sets/-1"),
        ("PUT", "/api/dashboard-sets12"),
        ("GET", "/api/dashboard-sets-hidden"),
        ("GET", "/api/dashboard-set"),
        ("PATCH", "/api/dashboard-sets/1"),
    ] {
        assert_eq!(crud(m, p, h), None, "{m} {p}");
    }
    // 4 つの口のほかの口を持つ係の型へ
    #[derive(Debug, PartialEq)]
    enum R {
        L,
        C,
        U(crate::pyfmt::PyInt),
        D(crate::pyfmt::PyInt),
    }
    assert_eq!(Crud::Update(id("5")).to(R::L, R::C, R::U, R::D), R::U(id("5")));
    assert_eq!(Crud::Delete(id("5")).to(R::L, R::C, R::U, R::D), R::D(id("5")));
    assert_eq!(Crud::List.to(R::L, R::C, R::U, R::D), R::L);
    assert_eq!(Crud::Create.to(R::L, R::C, R::U, R::D), R::C);
}
