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
//! - 画像に写す（段 G3-8。Windows だけ）: 画面の全部をファイルへ（結果の JSON の隣に置く）・パネル 1 枚をクリップボードへ・ほかの窓を上に重ねてもう 1 度。
//!   大きさが窓×拡大率と同じ・見出し帯の色が写っている・重ねた窓と、写す直前に下げた知らせが写り込まない・クリップボードから同じ大きさで読み戻せる、を見る
//!
//! 結果は JSON（ok・ms・font・scale_factor・shot・errors）。読み込みの失敗・時間切れ（60 秒）・字体が無い・絵を描かなかったときは終了コード 1。

#[path = "common/scene.rs"]
mod scene;

use gpui::{px, size, AnyWindowHandle, App, AppContext, AsyncApp, Bounds, ClipboardEntry, WindowBounds, WindowOptions};
use ls_ui::{save, shot};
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

/// 上に重ねる窓（真っ赤）。
struct Cover;

impl gpui::Render for Cover {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        use gpui::Styled;
        gpui::div().size_full().bg(gpui::rgb(0xff0000))
    }
}

/// 1 度写して終わるまで待つ。→ かかった ms
async fn take(cx: &mut AsyncApp, win: AnyWindowHandle, to: shot::To, panel: Option<&str>) -> f64 {
    let begin = Instant::now();
    let panel = panel.map(|id| (id.to_string(), id.to_string()));
    cx.update(|cx| {
        shot::take(shot::Ask { to, panel, still: false }, "LotScope", "自己診断", win, cx);
    });
    while begin.elapsed() < LIMIT {
        cx.background_executor().timer(Duration::from_millis(5)).await;
        if cx.update(|cx| ls_ui::api::api(cx).settled()) {
            break;
        }
    }
    ms(begin.elapsed())
}

/// 置いた画像（置けなければ訳）。
fn placed(cx: &App) -> Result<image::RgbaImage, String> {
    match save::note(cx) {
        Some(save::Note::Done { path, .. }) => image::open(path).map(|i| i.to_rgba8()).map_err(|e| e.to_string()),
        Some(save::Note::Fail { words, .. }) => Err(words),
        _ => Err("画像を置いた知らせがありません".into()),
    }
}

/// 画像に写す所の診断。→ 結果と、だめだった訳
async fn shots(cx: &mut AsyncApp, win: AnyWindowHandle, bounds: Bounds<gpui::Pixels>) -> (Value, Vec<String>) {
    let mut errs = Vec::new();
    let file_ms = take(cx, win, shot::To::File, None).await;
    let whole = cx.update(|cx| placed(cx)).map_err(|e| errs.push(format!("画面を画像にできません: {e}"))).ok();
    let want = win
        .update(cx, |_, w, _| {
            let (s, k) = (w.viewport_size(), w.scale_factor());
            [s.width, s.height].map(|v| (v.as_f32() * k).round() as i64)
        })
        .unwrap_or_default();
    let clip_ms = take(cx, win, shot::To::Clip, Some("workDays")).await;
    let clip = cx.update(|cx| cx.read_from_clipboard()).into_iter().flat_map(|c| c.into_entries());
    let clip = clip.into_iter().find_map(|e| if let ClipboardEntry::Image(i) = e { image::load_from_memory(&i.bytes).ok() } else { None });
    if clip.is_none() {
        errs.push(format!("パネルの画像がクリップボードにありません（{:?}）", cx.update(|cx| save::note(cx))));
    }
    let options = WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() };
    if cx.update(|cx| cx.open_window(options, |_, cx| cx.new(|_| Cover))).await.is_err() {
        errs.push("重ねる窓を作れません".into());
    }
    // 右下に知らせを出してから写す（写す前に下げて描き直すので、画像には残らない。窓を出さない形は、試しの仕組みがひとりでに描き直すので見られない）
    cx.update(|cx| save::wrong(cx, "写る前に下がる知らせ".into()));
    cx.background_executor().timer(Duration::from_millis(500)).await;
    take(cx, win, shot::To::File, None).await;
    let under = cx.update(|cx| placed(cx)).map_err(|e| errs.push(format!("ほかの窓の下の画面を画像にできません: {e}"))).ok();
    let mut reds = 0;
    for (what, img) in [("画面", &whole), ("ほかの窓の下の画面", &under)] {
        let Some(img) = img else { continue };
        if [img.width() as i64, img.height() as i64].iter().zip(want).any(|(a, b)| (a - b).abs() > 1) {
            errs.push(format!("{what}の画像の大きさが窓と違います（{}×{}・窓 {want:?}）", img.width(), img.height()));
        }
        // 左上の角の内側は見出し帯（紺）
        let p = img.get_pixel(3, 3).0;
        if p[0] > 90 || p[2] < p[0] {
            errs.push(format!("{what}の画像の左上が見出し帯の色ではありません（{p:?}）"));
        }
        reds += img.pixels().filter(|p| p.0[..3] == [255, 0, 0]).count();
    }
    if let (Some(a), Some(b)) = (&whole, &under) {
        let k = a.width() as f32 / 1280.;
        let (x, y) = (a.width() - (440. * k) as u32, a.height() - (70. * k) as u32);
        let spot = |i: &image::RgbaImage| image::imageops::crop_imm(i, x, y, (380. * k) as u32, (40. * k) as u32).to_image();
        if a.dimensions() != b.dimensions() || spot(a) != spot(b) {
            errs.push("写す前に下げた知らせが、画像に残っています".into());
        }
    }
    if reds > 0 {
        errs.push(format!("重ねた窓が {reds} 画素写り込んでいます"));
    }
    // パネルの画像は、画面のパネルの大きさ×拡大率（端の丸めで 2px まで）
    let clip = clip.map(|i| [i.width() as i64, i.height() as i64]);
    let k = win.update(cx, |_, w, _| w.scale_factor()).unwrap_or(1.);
    let panel = cx.update(|cx| cx.global::<ls_ui::probe::Probes>().0.get(shot::area("workDays").as_ref()).copied());
    let panel = panel.map(|b| [b.size.width, b.size.height].map(|v| (v.as_f32() * k).round() as i64));
    if clip.zip(panel).is_none_or(|(a, b)| a.iter().zip(b).any(|(a, b)| (a - b).abs() > 2)) {
        errs.push(format!("クリップボードの画像の大きさがパネルと違います（{clip:?}・パネル {panel:?}）"));
    }
    (json!({"window": want, "clip": clip, "panel": panel, "file_ms": file_ms, "clip_ms": clip_ms}), errs)
}

/// 印刷の診断（Windows だけ）: 紙の代わりの絵に描いて、置き場・向き・色・見出しの字を見る。PC に「PDF に印刷」があれば、そこへも送る。→ 結果と、だめだった訳
#[cfg(windows)]
fn printing(out: &std::path::Path) -> (Value, Vec<String>) {
    use ls_ui::print::{fit, win, Paper, Sheet};
    let mut errs = Vec::new();
    // 左上の 4 分の 1 だけ赤い、青い画面
    let img =
        image::RgbaImage::from_fn(1601, 1001, |x, y| image::Rgba(if x < 800 && y < 500 { [200, 30, 30, 255] } else { [20, 90, 200, 255] }));
    let size = [img.width(), img.height()];
    let sheet = Sheet { img, left: "LotScope　品質異常".into(), right: "2027/01/02 09:05 に印刷".into() };
    let a4 = Paper { size: [1754, 1240], edge: [24, 24], room: [1706, 1192], dpi: [150, 150] };
    match (win::proof(&a4, &sheet), fit(&a4, size)) {
        (Ok(page), Some(at)) => {
            let ink = |x: std::ops::Range<i32>, y: std::ops::Range<i32>| {
                x.flat_map(|x| y.clone().map(move |y| (x, y))).filter(|(x, y)| page.get_pixel(*x as u32, *y as u32).0[0] < 128).count()
            };
            let [l, t, r, b] = at.img;
            for (what, x, y, want) in
                [("左上", l + 9, t + 9, [200, 30, 30]), ("右下", r - 9, b - 9, [20, 90, 200]), ("左下", l + 9, b - 9, [20, 90, 200])]
            {
                let p = page.get_pixel(x as u32, y as u32).0;
                if p.iter().zip(want).any(|(a, b)| a.abs_diff(b) > 12) {
                    errs.push(format!("印刷の絵の{what}の色が違います（{p:?}・{want:?}）"));
                }
            }
            let [tl, tt, tr, tb] = at.text;
            let words = [ink(tl..tl + 200, tt..tb), ink(tr - 200..tr, tt..tb), ink(0..tl, 0..a4.room[1]), ink(0..a4.room[0], tb..t)];
            if words[0] < 60 || words[1] < 60 || words[2] + words[3] > 0 {
                errs.push(format!("印刷の見出しの字が左と右に無いか、はみ出しています（{words:?}）"));
            }
            let _ = page.save(out.with_file_name("print.png"));
        }
        (page, _) => errs.push(format!("印刷の絵を描けません: {:?}", page.err())),
    }
    let pdf = out.with_file_name("print.pdf");
    let sent = win::to_file("Microsoft Print to PDF", &pdf, &sheet);
    if let Some(Err(e)) = &sent {
        errs.push(format!("「PDF に印刷」へ送れません: {e}"));
    }
    (json!({"pdf": sent.map(|r| r.is_ok())}), errs)
}

#[cfg(not(windows))]
fn printing(_: &std::path::Path) -> (Value, Vec<String>) {
    (Value::Null, Vec::new())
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
        save::install(cx, Some(std::path::absolute(&out).ok().and_then(|p| p.parent().map(PathBuf::from)).expect("置く所がありません")));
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
            // 本物の窓の絵を読み戻す口は、GPUI では Windows だけにある（Linux は窓を出さない描き手で、撮影と vm_dump が見る）
            let (shot, mut wrong) =
                if settled.is_some() && cfg!(windows) { shots(cx, win.into(), bounds).await } else { (Value::Null, Vec::new()) };
            let (print, mut bad) = printing(&out);
            wrong.append(&mut bad);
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
                errs.append(&mut wrong);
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
                    "shot": shot,
                    "print": print,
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
