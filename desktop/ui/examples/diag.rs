//! GPUI の画面の自己診断（開発用。配らない。段 G1 から Windows の CI〈.github/workflows/desktop.yml の gpui-dev〉が流す）。
//!
//!     cd desktop && cargo build --example ui_serve && cargo run -p lotscope-ui --release --example diag -- <結果.json>
//!
//! 本物の窓を出し（Windows は DirectX・Linux は X11／Wayland）、撮影と同じ場面（examples/common/scene.rs）で画面を起こして、測って閉じる:
//! - 起動の速さ: 場面の支度・画面の支度・最初の絵を描いた・窓を開く仕事が答えた・問い合わせが全部答えた、の時刻（main の頭からの ms）
//! - 字: 画面の字体（Windows は Yu Gothic UI）が入っているか・普通と太字の字の幅（太字の書体が無いと同じ幅になる。
//!   GPUI〈cosmic-text〉は太字を合成しない。Windows の DirectWrite は合成する）
//! - 拡大率: 窓の拡大率（利用者の PC は 125%。CI の機械の画面は 100% で、125% は撮影〈窓を出さずに 1.25 倍で描く〉が見る）
//!
//! 結果は JSON（ok・ms・font・scale_factor・errors）。読み込みの失敗・時間切れ（60 秒）・字体が無い・絵を描かなかったときは終了コード 1。

#[path = "common/scene.rs"]
mod scene;

use gpui::{px, size, App, Bounds, WindowBounds, WindowOptions};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// 問い合わせが全部答えるのを待つ上限。
const LIMIT: Duration = Duration::from_secs(60);

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 10_000.).round() / 10.
}

fn main() {
    let start = Instant::now();
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "diag.json".into()));
    let sc = scene::Scene::start();
    let backend = sc.backend.clone();
    let scene_ms = ms(start.elapsed());
    let first = Rc::new(RefCell::new(None::<(f64, f32)>));
    gpui_platform::application().with_assets(ls_ui::Assets).run(move |cx: &mut App| {
        ls_ui::install(cx, backend);
        let app_ms = ms(start.elapsed());
        let bounds = Bounds::centered(None, size(px(1280.), px(720.)), cx);
        let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
        let seen = first.clone();
        let opening = cx.open_window(options, move |window, cx| {
            window.on_next_frame(move |window, _| *seen.borrow_mut() = Some((ms(start.elapsed()), window.scale_factor())));
            ls_ui::root_view(window, cx)
        });
        cx.spawn(async move |cx| {
            let win = opening.await.expect("窓を作れません");
            let window_ms = ms(start.elapsed());
            let begin = Instant::now();
            let mut settled = None;
            while begin.elapsed() < LIMIT {
                cx.background_executor().timer(Duration::from_millis(50)).await;
                if cx.update(|cx| ls_ui::api::api(cx).settled()) && first.borrow().is_some() {
                    settled = Some(ms(start.elapsed()));
                    break;
                }
            }
            let family = ls_ui::theme::ui_font().to_string();
            let report = cx.update(|cx| {
                let installed = cx.text_system().all_font_names().contains(&family);
                let errors = ls_ui::api::api(cx).errors();
                let widths = win
                    .update(cx, |_, window, _| {
                        let w = |bold| ls_ui::widgets::text_w(window, "ダッシュボード 1,200 ロット", 14., bold);
                        (w(false), w(true))
                    })
                    .ok();
                let (frame_ms, scale) = first.borrow().map_or((None, None), |(t, s)| (Some(t), Some(s)));
                let mut errs: Vec<String> = errors;
                if settled.is_none() {
                    errs.push(format!("{} 秒たっても読み込みが済みません", LIMIT.as_secs()));
                }
                if !installed {
                    errs.push(format!("画面の字体がありません: {family}"));
                }
                if frame_ms.is_none() {
                    errs.push("絵を 1 度も描きませんでした".into());
                }
                json!({
                    "ok": errs.is_empty(),
                    "ms": {"scene": scene_ms, "app": app_ms, "window": window_ms, "first_frame": frame_ms, "settled": settled},
                    "font": {"family": family, "installed": installed, "regular_w": widths.map(|w| w.0), "bold_w": widths.map(|w| w.1)},
                    "scale_factor": scale,
                    "os": std::env::consts::OS,
                    "errors": errs,
                })
            });
            let ok = report["ok"] == Value::Bool(true);
            std::fs::write(&out, serde_json::to_string_pretty(&report).unwrap()).expect("結果を書けません");
            println!("{}", serde_json::to_string_pretty(&report).unwrap());
            // 場面（台本の子のプロセス）は、この窓が終わると標準入力が閉じて片づく
            std::process::exit(if ok { 0 } else { 1 });
        })
        .detach();
    });
    drop(sc);
}
