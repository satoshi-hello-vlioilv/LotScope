//! ロットの流れのパネルを GPUI で描く試作（純 Rust 化の足がかり）。
//!
//! 組み立て（どこに何を描くか）は lotflow-model（画面の dashboard-ops.js を写した物）。ここは描くこと・触れる／押すこと・測ることだけ。
//!
//!   lotflow-gpui --fixture fixtures/scene.json [--size 1200x560] [--pick 5] [--bench out.json --repaint 60]
//!
//! 測る決まりは比べる相手（ref-view: 今の画面を WebView で描く物）と同じ。tools/compare.py が両方を同じ手順で走らせる。

use gpui::{
    App, Bounds, Context, Font, FontFallbacks, FontWeight, Hsla, MouseButton, MouseDownEvent,
    MouseMoveEvent, PathBuilder, Pixels, Point, SharedString, TextAlign, TextRun, Window,
    WindowBounds, WindowDecorations, WindowOptions, canvas, div, font, pattern_slash, point,
    prelude::*, px, quad, size,
};
use gpui_platform::application;
use lotflow_model::answer::Answer;
use lotflow_model::flow::{self, Anchor, Foot, Frame, Measure, Pick, Prim, Rgba};
use std::cell::RefCell;
use std::io::Write as _;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

/// 画面の字体の並び（app.css の body と同じ順）。無い字体は飛ばす。クラウドでは tools/fonts.conf で Noto Sans CJK JP に寄せる
const FAMILIES: [&str; 5] = [
    "Yu Gothic UI",
    "Meiryo UI",
    "Meiryo",
    "Segoe UI",
    "Noto Sans CJK JP",
];

fn hsla(c: Rgba) -> Hsla {
    gpui::Rgba {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
    .into()
}

fn font_of(family: &SharedString, weight: u16) -> Font {
    Font {
        weight: FontWeight(weight as f32),
        fallbacks: Some(FontFallbacks::from_fonts(
            FAMILIES.iter().map(|s| s.to_string()).collect(),
        )),
        ..font(family.clone())
    }
}

/// 字の幅を GPUI の字の組みで測る（画面の textW ＝ canvas の measureText と同じ役）
struct Meas<'a> {
    win: &'a Window,
    family: &'a SharedString,
}

impl Measure for Meas<'_> {
    fn width(&self, text: &str, size: f32, weight: u16) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let run = TextRun {
            len: text.len(),
            font: font_of(self.family, weight),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        f32::from(
            self.win
                .text_system()
                .shape_line(SharedString::from(text.to_string()), px(size), &[run], None)
                .width,
        )
    }
}

#[derive(Default)]
struct Bench {
    out: String,
    n: usize,
    phase: usize,
    i: usize,
    /// 状態を替えた時刻（この後に描き終えるまでを測る）
    t_set: Option<Instant>,
    last_frame: Option<Instant>,
    /// 1 回ずつ: (状態を替えてから描く物を出し終えるまでの CPU の時間 ms, 前の描き終わりからの間 ms)
    pick: Vec<(f64, f64)>,
    width: Vec<(f64, f64)>,
    build_ms: Vec<f64>,
}

struct LotFlow {
    d: Arc<Answer>,
    family: SharedString,
    w: f64,
    h: f64,
    base_w: f64,
    pick: Pick,
    hover: Option<String>,
    frame: Rc<RefCell<Frame>>,
    started: Instant,
    first: bool,
    bench: Option<Bench>,
    /// 描き終えた時刻（paint の最後。bench が読む）
    painted: Rc<RefCell<Option<Instant>>>,
}

impl LotFlow {
    fn after_paint(&mut self, cx: &mut Context<Self>) {
        let done = self.painted.borrow_mut().take();
        if self.first {
            self.first = false;
            println!(
                "FIRST_PAINT {:.1}",
                self.started.elapsed().as_secs_f64() * 1000.0
            );
            let _ = std::io::stdout().flush();
        }
        let Some(b) = self.bench.as_mut() else { return };
        let now = Instant::now();
        if let (Some(t0), Some(t1)) = (b.t_set.take(), done) {
            let gap = b
                .last_frame
                .map(|p| (now - p).as_secs_f64() * 1000.0)
                .unwrap_or(0.0);
            let rec = ((t1 - t0).as_secs_f64() * 1000.0, gap);
            if b.phase == 0 {
                b.pick.push(rec)
            } else {
                b.width.push(rec)
            }
        }
        b.last_frame = Some(now);
        // 次の状態へ（0: ロットを押す・外すを替える 1: パネルの幅を替える 2: 終わり）
        if b.i >= b.n {
            b.phase += 1;
            b.i = 0;
            self.pick = Pick::default();
            self.w = self.base_w;
        }
        if b.phase >= 2 {
            let col = |v: &Vec<(f64, f64)>, k: usize| -> Vec<f64> {
                v.iter().map(|r| if k == 0 { r.0 } else { r.1 }).collect()
            };
            let j = serde_json::json!({
                "app": "gpui",
                "pick_work_ms": col(&b.pick, 0), "pick_frame_ms": col(&b.pick, 1),
                "width_work_ms": col(&b.width, 0), "width_frame_ms": col(&b.width, 1),
                "build_ms": b.build_ms,
            });
            std::fs::write(&b.out, serde_json::to_string_pretty(&j).unwrap()).unwrap();
            println!("DONE");
            let _ = std::io::stdout().flush();
            cx.quit();
            return;
        }
        let drawn = self.frame.borrow().drawn.clone();
        if b.phase == 0 {
            let k = &drawn[(b.i * 7) % drawn.len().max(1)];
            self.pick = if b.i % 2 == 1 {
                Pick::default()
            } else {
                flow::pick_one(&Pick::default(), k)
            };
        } else {
            self.w = if b.i % 2 == 0 {
                (self.base_w * 0.7).round()
            } else {
                self.base_w
            };
        }
        b.i += 1;
        b.t_set = Some(Instant::now());
        cx.notify();
    }
}

/// 1 つの字（tspan の並び）を描く。anchor・縁取り（halo）は SVG と同じ意味
#[allow(clippy::too_many_arguments)]
fn paint_text(
    window: &mut Window,
    cx: &mut App,
    family: &SharedString,
    origin: Point<Pixels>,
    x: f32,
    y: f32,
    runs: &[flow::Run],
    anchor: Anchor,
    halo: Option<(Rgba, f32)>,
) {
    let shape = |window: &Window, r: &flow::Run, color: Hsla| {
        let run = TextRun {
            len: r.text.len(),
            font: font_of(family, r.weight),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window
            .text_system()
            .shape_line(SharedString::from(r.text.clone()), px(r.px), &[run], None)
    };
    let lines: Vec<_> = runs
        .iter()
        .filter(|r| !r.text.is_empty())
        .map(|r| (r, shape(window, r, hsla(r.color))))
        .collect();
    let total: f32 = lines.iter().map(|(r, l)| r.dx + f32::from(l.width)).sum();
    let mut cx0 = match anchor {
        Anchor::Start => x,
        Anchor::Middle => x - total / 2.0,
        Anchor::End => x - total,
    };
    for (r, line) in &lines {
        cx0 += r.dx;
        let lh = line.ascent + line.descent;
        let o = point(origin.x + px(cx0), origin.y + px(y) - line.ascent);
        if let Some((hc, w)) = halo {
            let hl = shape(window, r, hsla(hc));
            let d = w / 2.0;
            for (dx, dy) in [
                (d, 0.0),
                (-d, 0.0),
                (0.0, d),
                (0.0, -d),
                (d * 0.7, d * 0.7),
                (-d * 0.7, d * 0.7),
                (d * 0.7, -d * 0.7),
                (-d * 0.7, -d * 0.7),
            ] {
                let _ = hl.paint(
                    point(o.x + px(dx), o.y + px(dy)),
                    lh,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
        }
        let _ = line.paint(o, lh, TextAlign::Left, None, window, cx);
        cx0 += f32::from(line.width);
    }
}

fn paint_prims(
    window: &mut Window,
    cx: &mut App,
    family: &SharedString,
    o: Point<Pixels>,
    prims: &[Prim],
) {
    let p = |x: f32, y: f32| point(o.x + px(x), o.y + px(y));
    for pr in prims {
        match pr {
            Prim::Rect {
                x,
                y,
                w,
                h,
                r,
                fill,
                stroke,
                stripes,
            } => {
                let (bw, bc) = stroke
                    .map(|(c, w)| (w, hsla(c)))
                    .unwrap_or((0.0, gpui::transparent_black()));
                // SVG の線は形の線の上に半分ずつ出る。GPUI の縁は内側なので、縁の半分だけ外へ広げる
                let b = Bounds {
                    origin: p(x - bw / 2.0, y - bw / 2.0),
                    size: size(px(w + bw), px(h + bw)),
                };
                window.paint_quad(quad(
                    b,
                    px(r + bw / 2.0),
                    hsla(*fill),
                    px(bw),
                    bc,
                    gpui::BorderStyle::Solid,
                ));
                if *stripes {
                    // SVG の模様（userSpaceOnUse）は図の原点にそろう。GPUI の模様は四角の原点にそろうので、図の原点から敷いて棒の形で切る
                    let sb = Bounds {
                        origin: p(*x, *y),
                        size: size(px(*w), px(*h)),
                    };
                    let all = Bounds {
                        origin: o,
                        size: size(px(x + w), px(y + h)),
                    };
                    let stripe = Rgba {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: 0.4 * fill.a,
                    };
                    window.with_content_mask(Some(gpui::ContentMask { bounds: sb }), |window| {
                        window.paint_quad(quad(
                            all,
                            px(0.0),
                            pattern_slash(hsla(stripe), 4.24, 5.66),
                            px(0.0),
                            gpui::transparent_black(),
                            gpui::BorderStyle::Solid,
                        ));
                    });
                }
            }
            Prim::Line {
                x1,
                y1,
                x2,
                y2,
                color,
                width,
                dash,
            } => {
                let mut b = PathBuilder::stroke(px(*width));
                if let Some((a, g)) = dash {
                    b = b.dash_array(&[px(*a), px(*g)]);
                }
                b.move_to(p(*x1, *y1));
                b.line_to(p(*x2, *y2));
                if let Ok(path) = b.build() {
                    window.paint_path(path, hsla(*color));
                }
            }
            Prim::Diamond {
                cx: x,
                cy: y,
                r,
                fill,
                stroke,
                width,
            } => {
                let pts = [p(*x, y - r), p(x + r, *y), p(*x, y + r), p(x - r, *y)];
                let mut f = PathBuilder::fill();
                f.move_to(pts[0]);
                for q in &pts[1..] {
                    f.line_to(*q);
                }
                f.close();
                if let Ok(path) = f.build() {
                    window.paint_path(path, hsla(*fill));
                }
                let mut s = PathBuilder::stroke(px(*width));
                s.move_to(pts[0]);
                for q in &pts[1..] {
                    s.line_to(*q);
                }
                s.close();
                if let Ok(path) = s.build() {
                    window.paint_path(path, hsla(*stroke));
                }
            }
            Prim::Text {
                x,
                y,
                runs,
                anchor,
                halo,
            } => paint_text(window, cx, family, o, *x, *y, runs, *anchor, *halo),
        }
    }
}

const MUTED: u32 = 0x5d6b77;
const INK: u32 = 0x1b2733;
const LINE: u32 = 0xdbe3e9;
const GRAY: u32 = 0x5a6f77;
/// 探す欄の薄い字（placeholder）は WebView の既定の色: WebView2（Chromium）は #757575、WebKitGTK は darkgray
#[cfg(windows)]
const PLACEHOLDER: u32 = 0x757575;
#[cfg(not(windows))]
const PLACEHOLDER: u32 = 0xa9a9a9;

fn rgb(v: u32) -> Hsla {
    gpui::rgb(v).into()
}

/// 凡例の 1 つ（12×9 の印と言葉。og-key span）
fn key_item(icon: gpui::Div, word: &'static str) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .child(icon)
        .child(word)
}

/// 下の段（og-foot）。探す欄は形だけ（打って探す働きは試作に入れていない）
fn foot_el(f: &Foot) -> gpui::Div {
    let mut row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(16.0))
        .h(px(20.0))
        .text_size(px(12.0))
        .text_color(rgb(MUTED))
        .overflow_hidden()
        .whitespace_nowrap()
        .mt_auto();
    row = row.child(
        div()
            .flex_none()
            .w(px(118.0))
            .h(px(20.0))
            .px(px(6.0))
            .border_1()
            .border_color(rgb(LINE))
            .rounded(px(4.0))
            .bg(gpui::white())
            .flex()
            .items_center()
            .text_color(rgb(PLACEHOLDER))
            .child("キーで探す"),
    );
    if let Some((c, name, lt)) = &f.pill {
        row = row.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .h(px(20.0))
                .pl(px(8.0))
                .pr(px(4.0))
                .rounded_full()
                .border_1()
                .border_color(hsla(*c))
                .text_color(rgb(INK))
                .child(div().w(px(10.0)).h(px(10.0)).rounded(px(2.0)).bg(hsla(*c)))
                .child(div().font_weight(FontWeight(700.0)).child(name.clone()))
                .child(lt.clone())
                .child(
                    div()
                        .px(px(4.0))
                        .text_size(px(13.0))
                        .text_color(rgb(MUTED))
                        .child("×"),
                ),
        );
    } else if let Some((word, mem)) = &f.set {
        let mut s = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .h(px(20.0))
            .pl(px(8.0))
            .pr(px(4.0))
            .rounded_full()
            .border_1()
            .border_color(rgb(GRAY))
            .text_color(rgb(INK))
            .child(div().font_weight(FontWeight(700.0)).child(word.clone()));
        for (m, on) in mem {
            s = s.child(
                div()
                    .h(px(16.0))
                    .px(px(6.0))
                    .border_1()
                    .border_color(if *on { rgb(INK) } else { rgb(0xb9ccd4) })
                    .rounded(px(3.0))
                    .bg(rgb(0xf1f5f8))
                    .text_size(px(11.5))
                    .font_weight(FontWeight(700.0))
                    .child(m.clone()),
            );
        }
        row = row.child(
            s.child(
                div()
                    .px(px(4.0))
                    .text_size(px(13.0))
                    .text_color(rgb(MUTED))
                    .child("×"),
            ),
        );
    } else {
        row = row.child("ロットを押すと選び、ほかの工程の同じロットも浮きます");
    }
    let mut keys = div().flex().items_center().gap(px(10.0));
    keys = keys.child(key_item(
        div().w(px(12.0)).h(px(9.0)).rounded(px(2.0)).bg(rgb(GRAY)),
        "工程の作業",
    ));
    keys = keys.child(key_item(
        div()
            .w(px(12.0))
            .h(px(9.0))
            .flex()
            .items_center()
            .child(div().w_full().h(px(1.5)).bg(rgb(GRAY).opacity(0.5))),
        "待ち（次の工程まで）",
    ));
    if f.any_run {
        keys = keys.child(key_item(
            div()
                .w(px(12.0))
                .h(px(9.0))
                .rounded(px(2.0))
                .bg(rgb(0x2f7d78))
                .child(
                    div()
                        .size_full()
                        .bg(pattern_slash(rgb(0x8bbab6), 2.0, 2.24)),
                ),
            "作業中",
        ));
    }
    if f.any_open {
        // 9×9 の枠を 45° 回した菱形（lg-k-open）。div は回せないので、線で描く
        let open = canvas(
            |_, _, _| (),
            |b, _, window, _| {
                let c = b.center();
                let r = 9.0 * std::f32::consts::FRAC_1_SQRT_2;
                let pts = [
                    point(c.x, c.y - px(r)),
                    point(c.x + px(r), c.y),
                    point(c.x, c.y + px(r)),
                    point(c.x - px(r), c.y),
                ];
                let (mut f, mut s) = (PathBuilder::fill(), PathBuilder::stroke(px(2.0)));
                let ri = r - std::f32::consts::SQRT_2;
                let inner = [
                    point(c.x, c.y - px(ri)),
                    point(c.x + px(ri), c.y),
                    point(c.x, c.y + px(ri)),
                    point(c.x - px(ri), c.y),
                ];
                f.move_to(pts[0]);
                pts[1..].iter().for_each(|q| f.line_to(*q));
                f.close();
                s.move_to(inner[0]);
                inner[1..].iter().for_each(|q| s.line_to(*q));
                s.close();
                if let Ok(path) = f.build() {
                    window.paint_path(path, gpui::white());
                }
                if let Ok(path) = s.build() {
                    window.paint_path(path, rgb(GRAY));
                }
            },
        );
        keys = keys.child(key_item(
            div().w(px(12.0)).h(px(9.0)).child(open.size_full()),
            "終了の記録なし",
        ));
    }
    if f.dense {
        keys = keys.child("重ねて表示");
    }
    row = row.child(keys);
    if let Some(s) = &f.shown {
        row = row.child(
            div()
                .ml_auto()
                .text_color(rgb(INK))
                .font_weight(FontWeight(700.0))
                .child(s.clone()),
        );
    }
    row
}

impl Render for LotFlow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::env::args().any(|a| a == "--measure") {
            // 字の幅を比べる（ref-view の --measure と同じ字。窓の字の組みで測る）
            let m = Meas {
                win: window,
                family: &self.family,
            };
            let set: Vec<(&str, f32, u16)> = vec![
                ("K26-117", 11.0, 700),
                ("K26-101", 11.0, 700),
                ("HOT", 12.5, 700),
                ("12/4(金)", 12.0, 700),
                ("18", 12.0, 400),
                ("×3", 11.0, 700),
                ("ロットを押すと選び", 12.0, 400),
                ("平均の作業", 11.0, 700),
            ];
            let out: Vec<_> = set
                .iter()
                .map(|(t, p, w)| {
                    serde_json::json!([t, p, w, (m.width(t, *p, *w) * 1000.0).round() / 1000.0])
                })
                .collect();
            println!("{}", serde_json::Value::Array(out));
            cx.quit();
        }
        let t = Instant::now();
        let frame = flow::frame(
            &self.d,
            self.w,
            self.h,
            &self.pick,
            self.hover.as_deref(),
            &Meas {
                win: window,
                family: &self.family,
            },
        );
        if let Some(b) = self.bench.as_mut()
            && b.t_set.is_some()
        {
            b.build_ms.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        let foot = foot_el(&frame.foot);
        let svg_h = frame.svg_h;
        let prims = Arc::new(frame.prims.clone());
        *self.frame.borrow_mut() = frame;
        let family = self.family.clone();
        let painted = self.painted.clone();
        let this = cx.entity();
        window.on_next_frame(move |_, cx| this.update(cx, |v, cx| v.after_paint(cx)));
        let hit = self.frame.clone();
        div()
            .size_full()
            .bg(gpui::white())
            .font_family(self.family.clone())
            .flex()
            .flex_col()
            .child(
                div()
                    .w(px(self.w as f32))
                    .h(px(svg_h))
                    .flex_none()
                    .on_mouse_move(cx.listener(move |v, e: &MouseMoveEvent, _w, cx| {
                        let h = flow::hover_at(
                            &hit.borrow(),
                            f32::from(e.position.x),
                            f32::from(e.position.y),
                        );
                        if h != v.hover {
                            v.hover = h;
                            cx.notify();
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|v, e: &MouseDownEvent, _w, cx| {
                            let f = v.frame.borrow().clone();
                            v.pick = flow::click(
                                &v.d,
                                &f,
                                &v.pick,
                                f32::from(e.position.x),
                                f32::from(e.position.y),
                            );
                            cx.notify();
                        }),
                    )
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |b, _, window, cx| {
                                paint_prims(window, cx, &family, b.origin, &prims);
                                *painted.borrow_mut() = Some(Instant::now());
                            },
                        )
                        .size_full(),
                    ),
            )
            .child(
                div()
                    .w(px(self.w as f32))
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(foot),
            )
    }
}

fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter()
        .position(|x| x == name)
        .and_then(|i| a.get(i + 1).cloned())
}

fn main() {
    let started = Instant::now();
    let fixture = arg("--fixture").unwrap_or_else(|| "fixtures/scene.json".into());
    let (w, h) = arg("--size")
        .and_then(|s| {
            s.split_once('x')
                .map(|(a, b)| (a.parse().unwrap_or(1200.0), b.parse().unwrap_or(560.0)))
        })
        .unwrap_or((1200.0, 560.0));
    let text = std::fs::read_to_string(&fixture).expect("fixture");
    let d = Arc::new(Answer::from_json(&text).expect("answer"));
    let bench = arg("--bench").map(|out| Bench {
        out,
        n: arg("--repaint").and_then(|s| s.parse().ok()).unwrap_or(60),
        ..Default::default()
    });
    let pick_at: Option<usize> = arg("--pick").and_then(|s| s.parse().ok());
    application().run(move |cx: &mut App| {
        let names = cx.text_system().all_font_names();
        let family: SharedString = FAMILIES
            .iter()
            .find(|f| names.iter().any(|n| n == *f))
            .map(|f| f.to_string())
            .unwrap_or_else(|| ".SystemUIFont".into())
            .into();
        eprintln!("font: {family}");

        let pick = match pick_at {
            Some(i) if i < d.lots.len() => flow::pick_one(&Pick::default(), &d.lots[i].key),
            _ => Pick::default(),
        };
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(0.0), px(0.0)),
                size: size(px(w as f32), px(h as f32)),
            })),
            titlebar: None,
            window_decorations: Some(WindowDecorations::Server),
            ..Default::default()
        };
        cx.open_window(opts, move |_, cx| {
            cx.new(|_| LotFlow {
                d,
                family,
                w,
                h,
                base_w: w,
                pick,
                hover: None,
                frame: Rc::new(RefCell::new(Frame::default())),
                started,
                first: true,
                bench,
                painted: Rc::new(RefCell::new(None)),
            })
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
