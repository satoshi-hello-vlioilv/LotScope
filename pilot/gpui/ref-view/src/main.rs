//! 比べる相手: 今の画面のロットの流れ（PR #162 の dashboard-ops.js の lotgantt と、その CSS）を、窓と同じ WebView で描いて測る。
//!
//!   lotflow-ref --fixture fixtures/scene.json [--size 1200x560] [--pick 5] [--bench out.json --repaint 60]
//!
//! 測る決まりは GPUI の試作（lotflow-gpui）と同じ。ロットを押すのは本物の道（[data-lg-lot] を押す → setPick → dash:repaint → 描き直し）。

use std::io::Write as _;
use std::time::Instant;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

const CSS: [&str; 2] = [
    include_str!(concat!(env!("OUT_DIR"), "/app.css")),
    include_str!(concat!(env!("OUT_DIR"), "/dashboard.css")),
];
const JS: [&str; 3] = [
    include_str!(concat!(env!("OUT_DIR"), "/shared.js")),
    include_str!(concat!(env!("OUT_DIR"), "/lotlist-pivot-charts.js")),
    include_str!(concat!(env!("OUT_DIR"), "/dashboard-ops.js")),
];

/// 測る手順（GPUI の after_paint と同じ: 0 ロットを押す・外す、1 パネルの幅を替える）
const BENCH_JS: &str = r#"
(function () {
  const box = document.getElementById("box"), d = window.FIX, p = { id: "p1", visual: "lotgantt", ops: {} };
  let w = CFG.w;
  const draw = () => DashOps.lotgantt(box, p, d, w, CFG.h);
  box.addEventListener("dash:repaint", draw);
  const post = (m) => window.ipc.postMessage(m);
  const clickLot = (k) => { const g = [...box.querySelectorAll("[data-lg-lot]")].find((e) => e.dataset.lgLot === k); if (g) g.dispatchEvent(new MouseEvent("click", { bubbles: true })); };
  if (CFG.measure) { post("MEASURE " + JSON.stringify(MEASURE.map(([t, px, wt]) => [t, px, wt, +window.LotListPivotCharts.textW(t, px, wt).toFixed(3)]))); return; }
  draw();
  if (CFG.pick >= 0 && d.lots[CFG.pick]) clickLot(d.lots[CFG.pick].key);
  requestAnimationFrame(() => requestAnimationFrame(() => { post("FIRST"); if (CFG.n > 0) requestAnimationFrame(step); }));
  const rec = { app: "webview", pick_work_ms: [], pick_frame_ms: [], width_work_ms: [], width_frame_ms: [] };
  const drawn = [...box.querySelectorAll("[data-lg-lot]")].map((e) => e.dataset.lgLot);
  let phase = 0, i = 0, last = null, setAt = false, cur = "";
  function step() {
    const now = performance.now();
    if (setAt) rec[phase === 0 ? "pick_frame_ms" : "width_frame_ms"].push(now - last);
    last = now;
    if (i >= CFG.n) { phase++; i = 0; if (cur) { clickLot(cur); cur = ""; } w = CFG.w; box.style.width = w + "px"; draw(); }
    if (phase >= 2) { post("DONE " + JSON.stringify(rec)); return; }
    const t0 = performance.now();
    if (phase === 0) {
      if (i % 2 === 1) { clickLot(cur); cur = ""; } else { cur = drawn[(i * 7) % drawn.length]; clickLot(cur); }
    } else {
      w = i % 2 === 0 ? Math.round(CFG.w * 0.7) : CFG.w; box.style.width = w + "px"; draw();
    }
    rec[phase === 0 ? "pick_work_ms" : "width_work_ms"].push(performance.now() - t0);
    setAt = true; i++;
    requestAnimationFrame(step);
  }
})();
"#;

/// 字の幅を比べる字（--measure）。GPUI の試作も同じ物を測る
const MEASURE_SET: &str = r#"[["K26-117",11,700],["K26-101",11,700],["HOT",12.5,700],["12/4(金)",12,700],["18",12,400],["×3",11,700],["ロットを押すと選び",12,400],["平均の作業",11,700]]"#;

fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter()
        .position(|x| x == name)
        .and_then(|i| a.get(i + 1).cloned())
}

enum Msg {
    Ipc(String),
}

fn main() -> wry::Result<()> {
    let started = Instant::now();
    let fixture = arg("--fixture").unwrap_or_else(|| "fixtures/scene.json".into());
    let (w, h): (u32, u32) = arg("--size")
        .and_then(|s| {
            s.split_once('x')
                .map(|(a, b)| (a.parse().unwrap_or(1200), b.parse().unwrap_or(560)))
        })
        .unwrap_or((1200, 560));
    let bench = arg("--bench");
    let n: usize = if bench.is_some() {
        arg("--repaint").and_then(|s| s.parse().ok()).unwrap_or(60)
    } else {
        0
    };
    let measure = std::env::args().any(|a| a == "--measure");
    let pick: i64 = arg("--pick").and_then(|s| s.parse().ok()).unwrap_or(-1);
    let fix = std::fs::read_to_string(&fixture).expect("fixture");
    let html = format!(
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\"><style>{}\n{}\n#box{{position:absolute;left:0;top:0;width:{w}px;height:{h}px;background:var(--surface)}}</style></head>\
         <body><div id=\"box\"></div><script>window.FIX={fix};const CFG={{w:{w},h:{h},n:{n},pick:{pick},measure:{measure}}};const MEASURE={MEASURE_SET};</script><script>{}\n{}\n{}</script><script>{BENCH_JS}</script></body></html>",
        CSS[0], CSS[1], JS[0], JS[1], JS[2]
    );
    let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let window = WindowBuilder::new()
        .with_title("lotflow-ref")
        .with_inner_size(tao::dpi::LogicalSize::new(w, h))
        .with_position(tao::dpi::LogicalPosition::new(0, 0))
        .with_decorations(false)
        .build(&event_loop)
        .unwrap();
    let builder = WebViewBuilder::new().with_html(html).with_ipc_handler(
        move |req: wry::http::Request<String>| {
            let _ = proxy.send_event(Msg::Ipc(req.body().clone()));
        },
    );
    #[cfg(target_os = "linux")]
    let _webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().unwrap())?
    };
    #[cfg(not(target_os = "linux"))]
    let _webview = builder.build(&window)?;
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(Msg::Ipc(m)) => {
                if let Some(j) = m.strip_prefix("MEASURE ") {
                    println!("{j}");
                    *flow = ControlFlow::Exit;
                } else if m == "FIRST" {
                    println!(
                        "FIRST_PAINT {:.1}",
                        started.elapsed().as_secs_f64() * 1000.0
                    );
                } else if let Some(j) = m.strip_prefix("DONE ") {
                    if let Some(out) = &bench {
                        std::fs::write(out, j).unwrap();
                    }
                    println!("DONE");
                    let _ = std::io::stdout().flush();
                    *flow = ControlFlow::Exit;
                }
                let _ = std::io::stdout().flush();
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => *flow = ControlFlow::Exit,
            _ => {}
        }
    });
}
