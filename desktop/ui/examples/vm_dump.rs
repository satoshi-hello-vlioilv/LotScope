//! 見せる値の書き出し（窓を出さずに画面を起こし、読み込みが済んだ見出し帯とダッシュボードの見せる値を JSON に書く）。
//! Web の画面との突き合わせ（program/tools/gpui-vm-check.mjs）が読む。あわせて、画面が中身の答えの字を読み直す時間を測る。
//!
//!     cd desktop && cargo build --example ui_serve && cargo run -p lotscope-ui --example vm_dump -- <出力.json> [--sizes 1728x1152,1536x864,1280x720]
//!
//! 場面は撮影（examples/shoot.rs）と同じ物（examples/common/scene.rs）。字の幅は見積もり（model::screen::estimate）で測る
//! （字体によらず同じ値になる。突き合わせは字と並びを比べ、幅は比べない）。
//! 出力: {"sizes": {"<幅>x<高さ>": {"head": …, "dash": …}}, "parse": [{"what", "bytes", "ms"}]}。読み込みの失敗・時間切れは終了コード 1。
//!
//! 読み直しの時間（program/docs/GPUI_PLAN.md の「画面と中身の間は字で渡す」）: 中身の答えの字（バイト）を serde_json::Value に読み直す
//! 時間を、大きな答え（一覧の全部の行・ダッシュボードの問い合わせ）で 20 回測り、中央の値を書く。

#[path = "common/scene.rs"]
mod scene;

use gpui::{px, size, HeadlessAppContext};
use ls_ui::model::screen::estimate;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

fn parse_size(s: &str) -> Option<(f32, f32)> {
    let (w, h) = s.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// 答えの字を Value に読み直す時間（20 回の中央の値。ms）。
fn parse_ms(bytes: &[u8]) -> f64 {
    let mut t: Vec<f64> = (0..20)
        .map(|_| {
            let at = Instant::now();
            let v: Value = serde_json::from_slice(bytes).expect("答えが JSON ではありません");
            std::hint::black_box(v);
            at.elapsed().as_secs_f64() * 1000.
        })
        .collect();
    t.sort_by(f64::total_cmp);
    t[t.len() / 2]
}

/// 大きな答えを中身から取り、読み直しの時間を測る。
fn parse_times(b: &dyn ls_ui::Backend) -> Vec<Value> {
    let mut out = Vec::new();
    let mut take = |what: &str, method: &str, path: &str, query: &str, body: &[u8]| {
        let r = b.call(method, path, query, body);
        assert!(r.status < 400, "{what}: {} {}", r.status, String::from_utf8_lossy(&r.body));
        out.push(json!({"what": what, "bytes": r.body.len(), "ms": (parse_ms(&r.body) * 1000.).round() / 1000.}));
        r.body
    };
    take("品質の一覧（全部の行）", "GET", "/api/lotlist", "page_size=100000", b"");
    let list: Value = serde_json::from_slice(&take("ダッシュボードの一覧", "GET", "/api/dashboards", "", b"")).unwrap_or_default();
    let item = list["items"].as_array().and_then(|a| a.iter().find(|x| x["id"] == list["standardId"]).or(a.first())).cloned();
    for p in item.as_ref().and_then(|x| x["body"]["panels"].as_array()).into_iter().flatten() {
        let body = serde_json::to_vec(&json!({"panel": p})).unwrap();
        take(
            &format!("パネル {}（{}）", p["id"].as_str().unwrap_or(""), p["visual"].as_str().unwrap_or("")),
            "POST",
            "/api/dashboard/query",
            "",
            &body,
        );
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = PathBuf::from(args.get(1).cloned().unwrap_or_else(|| "vm.json".into()));
    let arg = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let sizes: Vec<(f32, f32)> =
        arg("--sizes").unwrap_or_else(|| "1728x1152,1536x864,1280x720".into()).split(',').filter_map(parse_size).collect();
    let sc = scene::Scene::start();
    let font = ls_ui::theme::ui_font();
    let mut by_size = serde_json::Map::new();
    let mut failed = 0;
    for &(w, h) in &sizes {
        let tag = format!("{}x{}", w as u32, h as u32);
        let ts = Arc::new(gpui_wgpu::CosmicTextSystem::new(&font));
        let mut cx = HeadlessAppContext::with_platform(ts, Arc::new(ls_ui::Assets), gpui_platform::current_headless_renderer);
        let b = sc.backend.clone();
        let frame = std::rc::Rc::new(std::cell::RefCell::new(None));
        let slot = frame.clone();
        cx.open_window(size(px(w), px(h)), move |window, cx| {
            ls_ui::install(cx, b);
            let (f, root) = ls_ui::frame_view(window, cx);
            *slot.borrow_mut() = Some(f);
            root
        })
        .expect("窓を作れません");
        let errors = scene::settle(&mut cx);
        if !errors.is_empty() {
            eprintln!("{tag}: {}", errors.join(" / "));
            failed += 1;
            continue;
        }
        let f = frame.borrow().clone().expect("画面がありません");
        let vm = cx.update(|cx| {
            let me = f.read(cx);
            let dash = me.dash.read(cx).view_model(w, h, &estimate);
            json!({"head": me.head(), "dash": dash})
        });
        by_size.insert(tag, vm);
    }
    let parse = parse_times(sc.backend.as_ref());
    drop(sc);
    let doc = json!({"sizes": by_size, "parse": parse});
    std::fs::write(&out, serde_json::to_string_pretty(&doc).unwrap()).expect("書けません");
    println!("{}", out.display());
    for p in &parse {
        println!("読み直し {}: {} バイト・{} ms", p["what"].as_str().unwrap_or(""), p["bytes"], p["ms"]);
    }
    if failed > 0 {
        std::process::exit(1);
    }
}
