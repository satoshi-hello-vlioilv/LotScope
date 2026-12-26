//! 一覧の速さ（作る間の道具。段 G3-1）: 2 回描く時間（中央の値・遅い 1 割）と、
//! いちばん下へ飛ぶ・並べ替える時間（問い合わせと、届いて描くまで。待ちの刻み 数十 ms を含む）を書く。
//!
//!     cd desktop && cargo run --release -p lotscope-ui --example list_speed
#[path = "common/scene.rs"]
mod scene;
use gpui::{px, size, HeadlessAppContext};
use std::sync::Arc;

fn main() {
    let sc = scene::Scene::start();
    scene::reset_ui_state(sc.backend.as_ref());
    let ts = Arc::new(gpui_wgpu::CosmicTextSystem::new(&ls_ui::theme::ui_font()));
    let mut cx = HeadlessAppContext::with_platform(ts, Arc::new(ls_ui::Assets), gpui_platform::current_headless_renderer);
    let b = sc.backend.clone();
    let win = cx
        .open_window(size(px(1728.), px(1152.)), move |window, cx| {
            ls_ui::install(cx, b);
            ls_ui::frame_view(window, cx).1
        })
        .expect("窓を作れません");
    scene::settle(&mut cx);
    scene::click(&mut cx, win.into(), "tab=list").expect("一覧を開けません");
    let took = |cx: &mut HeadlessAppContext, what: &str, step: &str| {
        let at = std::time::Instant::now();
        scene::click(cx, win.into(), step).unwrap_or_else(|e| panic!("{what}: {e}"));
        println!("{what}: {:.0} ms", at.elapsed().as_secs_f64() * 1000.);
    };
    took(&mut cx, "いちばん下へ", "dnd:ll-vbar>y+3000");
    took(&mut cx, "並べ替え", "lh=重量");
    took(&mut cx, "並べ替えて、いちばん下へ", "dnd:ll-vbar>y+3000");
    let mut ms: Vec<f64> = Vec::new();
    for _ in 0..200 {
        let at = std::time::Instant::now();
        scene::redraw(&mut cx, win.into());
        ms.push(at.elapsed().as_secs_f64() * 1000.);
    }
    ms.sort_by(f64::total_cmp);
    println!("2 回描く: 中央 {:.2} ms・遅い 1 割 {:.2} ms", ms[100], ms[180]);
}
