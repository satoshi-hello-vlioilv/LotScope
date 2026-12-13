//! 画面の撮影（窓を出さずに描いて PNG にする。採点・見比べ・Web の画面との突き合わせに使う）。
//!
//!     cd desktop && cargo build --example ui_serve && cargo run -p lotscope-ui --example shoot -- <出力フォルダ> \
//!         [--sizes 1728x1152,1536x864,1280x720] [--states dash] [--variant 案.json]
//!
//! 場面は今の画面の撮影（program/tools/ui-harness.mjs）と同じ物（examples/common/scene.rs）。読み込みが済むまで（問い合わせが全部
//! 答え、写している間の引き直しも済むまで。上限 30 秒）待って撮り、時間切れ・失敗の答えがあれば終了コード 1。
//! 大きさは利用者の PC と同じ（2160×1440・125% → 論理 1728×1152 を 1.25 倍で描く）。撮った画像は `<状態>-<幅>x<高さ>.png`。
//! --variant は案の口（ls_ui::variant。案の値の JSON を画面に渡す。改良の案を GPUI の現物で撮る。program/docs/GPUI_PLAN.md）。

#[path = "common/scene.rs"]
mod scene;

use gpui::{px, size, HeadlessAppContext};
use std::path::PathBuf;
use std::sync::Arc;

fn parse_size(s: &str) -> Option<(f32, f32)> {
    let (w, h) = s.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// 撮る状態（段 G1 はダッシュボード〈最初の画面〉だけ）。
const STATES: [&str; 1] = ["dash"];

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = PathBuf::from(args.get(1).cloned().unwrap_or_else(|| "shots".into()));
    let arg = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let sizes: Vec<(f32, f32)> =
        arg("--sizes").unwrap_or_else(|| "1728x1152,1536x864,1280x720".into()).split(',').filter_map(parse_size).collect();
    let states: Vec<String> = arg("--states").unwrap_or_else(|| STATES.join(",")).split(',').map(str::to_string).collect();
    if let Some(bad) = states.iter().find(|s| !STATES.contains(&s.as_str())) {
        eprintln!("知らない状態です: {bad}（撮れる状態: {}）", STATES.join("・"));
        std::process::exit(2);
    }
    let variant =
        arg("--variant").map(|p| ls_ui::variant::Variant::read(&PathBuf::from(p)).unwrap_or_else(|e| panic!("案を読めません: {e}")));
    std::fs::create_dir_all(&out).expect("出力フォルダを作れません");
    let sc = scene::Scene::start();
    let font = ls_ui::theme::ui_font();
    let mut failed = 0;
    for state in &states {
        for &(w, h) in &sizes {
            let ts = Arc::new(gpui_wgpu::CosmicTextSystem::new(&font));
            let mut cx = HeadlessAppContext::with_platform(ts, Arc::new(ls_ui::Assets), gpui_platform::current_headless_renderer);
            let (b, v) = (sc.backend.clone(), variant.clone());
            let win = cx
                .open_window(size(px(w), px(h)), move |window, cx| {
                    ls_ui::install(cx, b);
                    if let Some(v) = v {
                        cx.set_global(v);
                    }
                    ls_ui::root_view(window, cx)
                })
                .expect("窓を作れません");
            cx.simulate_window_scale_factor_change(win.into(), 1.25);
            let tag = format!("{state}-{}x{}", w as u32, h as u32);
            let errors = scene::settle(&mut cx);
            if !errors.is_empty() {
                eprintln!("{tag}: {}", errors.join(" / "));
                failed += 1;
                continue;
            }
            match cx.capture_screenshot(win.into()) {
                Ok(img) => {
                    let f = out.join(format!("{tag}.png"));
                    img.save(&f).expect("画像を書けません");
                    println!("{}", f.display());
                }
                Err(e) => {
                    eprintln!("{tag}: 撮れません: {e}");
                    failed += 1;
                }
            }
        }
    }
    drop(sc);
    if failed > 0 {
        std::process::exit(1);
    }
}
