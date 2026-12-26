//! 稼働のガントの図（段 G2c-4f。今の画面の DashOps.gantt）。置き場と字は model::gantt が決め、ここは描くだけ。

use super::look::Ink;
use super::panel::{note, Nums, HALO};
use crate::model::gantt::{At, Fill, Gantt, Item, Mark, Role, Rule, FOOT_H, WORK};
use crate::theme::{pal, u};
use crate::widgets::{alpha, hex, rect, text_at, Align};
use gpui::prelude::*;
use gpui::{canvas, div, point, px, Bounds, ContentMask, Div, FontWeight, Hsla, PathBuilder};

/// 勤務の外の斜線（.og-off。地 #f3f4f5 に #dde1e4）・勤務時間の地（.og-on と 1 行おき）
const OFF: (u32, u32) = (0xf3f4f5, 0xdde1e4);
const ON: [u32; 2] = [0xedf4f3, 0xe3eeec];
const SHIFT: u32 = 0x8fa9a5;
const DAY: u32 = 0x5f6f76;
const NOW: (u32, u32) = (0xc9564a, 0xa3322a);
/// 稼働率の細い棒（量なので墨の濃淡。作業の棒の青緑と分ける）
const RATE: (u32, u32) = (0xe6e9eb, 0x5b6770);
/// 区間の分からない作業の札（地・縁・字）・知らせの字
const NO_END: (u32, u32, u32) = (0xfdf0dc, 0xd9a55a, 0x7a4310);
const WARN: u32 = 0x8a4b0f;
const MSG: u32 = 0x55636b;
const UNIT: u32 = 0x66737a;

/// 箱の中に斜めの縞を描く（長さは窓の px）
pub(super) fn paint_stripes(b: Bounds<gpui::Pixels>, step: f32, width: f32, color: Hsla, window: &mut gpui::Window) {
    let (dx, sw) = (step * std::f32::consts::SQRT_2, width * std::f32::consts::SQRT_2);
    let (x0, y0) = (f32::from(b.origin.x), f32::from(b.origin.y));
    let (bw, bh) = (f32::from(b.size.width), f32::from(b.size.height));
    let mut path = PathBuilder::fill();
    let mut x = 0.;
    let mut any = false;
    while x < bw + bh {
        let p = |x: f32, y: f32| point(px(x0 + x), px(y0 + y));
        path.move_to(p(x, 0.));
        path.line_to(p(x + sw, 0.));
        path.line_to(p(x + sw - bh, bh));
        path.line_to(p(x - bh, bh));
        path.close();
        any = true;
        x += dx;
    }
    if let Some(path) = any.then(|| path.build().ok()).flatten() {
        window.with_content_mask(Some(ContentMask { bounds: b }), |window| window.paint_path(path, color));
    }
}

/// 斜めの縞（右上がり）。step … 縞と縞の間（縞に直角）・width … 縞の太さ
pub(super) fn stripes(w: f32, h: f32, step: f32, width: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b: Bounds<gpui::Pixels>, _, window, _| {
            let k = f32::from(b.size.width) / w.max(0.1);
            paint_stripes(b, step * k, width * k, color, window);
        },
    )
    .absolute()
    .left_0()
    .top_0()
    .w(u(w))
    .h(u(h))
}

/// 端の「続く」の印（‹・›）
fn cut(x: f32, y: f32, h: f32, left: bool) -> impl IntoElement {
    let color = hex(0xffffff);
    canvas(
        |_, _, _| (),
        move |b: Bounds<gpui::Pixels>, _, window, _| {
            let k = f32::from(b.size.width) / 6.;
            let p = |x: f32, y: f32| point(b.origin.x + px(x * k), b.origin.y + px(y * k));
            let (tip, open) = if left { (1.5, 5.) } else { (4.5, 1.) };
            let mut line = PathBuilder::stroke(px(1.6 * k));
            line.move_to(p(open, 2.));
            line.line_to(p(tip, h / 2.));
            line.line_to(p(open, h - 2.));
            if let Ok(path) = line.build() {
                window.paint_path(path, color);
            }
        },
    )
    .absolute()
    .left(u(if left { x } else { x - 6. }))
    .top(u(y))
    .w(u(6.))
    .h(u(h))
}

/// 縦の線（on 引いて off 空ける。off 0 は実線）
pub(super) fn vline(x: f32, (y0, y1): (f32, f32), w: f32, (on, off): (f32, f32), color: Hsla) -> Vec<Div> {
    if off == 0. {
        return vec![rect(x - w / 2., y0, w, y1 - y0, color)];
    }
    let mut out = vec![];
    let mut y = y0;
    while y < y1 {
        out.push(rect(x - w / 2., y, w, on.min(y1 - y), color));
        y += on + off;
    }
    out
}

fn text_color(r: Role, ink: Ink) -> Hsla {
    hex(match r {
        Role::Tick | Role::Head | Role::HeadSub | Role::RateSub => ink.muted,
        Role::Unit if ink.night() => ink.muted,
        Role::Unit => UNIT,
        Role::Day | Role::Name | Role::Rate => ink.ink,
        Role::Now if ink.night() => 0xf0a199,
        Role::Now => NOW.1,
        Role::Bar | Role::BarRun => 0xffffff,
        // 勤務の地は夜の枠でも明るいので、行の中の字は同じ色
        Role::Msg => MSG,
        Role::Warn => WARN,
        Role::NameErr if ink.night() => NO_END.1,
        Role::NameErr => WARN,
        Role::NoEnd => NO_END.2,
    })
}

/// 棒の左端と幅: 前の棒の左端から、棒 1 本（1）と白い縁 1 本の分は離す（縁や重なりで、前の棒が丸ごと消えた）。
fn apart(prev: Option<f32>, x: f32, w: f32, edge: f32) -> (f32, f32) {
    let nx = prev.map_or(x, |p| x.max(p + 1. + 1.2 * edge));
    (nx, (x + w - nx).max(1.))
}

/// 図と下の段（記号の凡例・色の凡例）。
pub fn gantt(t: &Gantt, w: f32, ink: Ink, nums: &mut Nums) -> Div {
    if !t.empty.is_empty() {
        return note(&t.empty, ink);
    }
    let mut g = div().flex_none().w(u(w)).h(u(t.h)).relative();
    // 前の棒の (行の y, 左端): 隣の棒が、前の棒を白い縁や自分の下に隠さないように
    let mut prev = (f32::NAN, 0.);
    let mut badge_h = 0.;
    for it in &t.items {
        g = match it {
            Item::Rect { x, y, w, h, r, fill, .. } => {
                let one = |c: u32| rect(*x, *y, *w, *h, hex(c)).rounded(u(*r));
                g.child(match fill {
                    Fill::Off => one(OFF.0).overflow_hidden().child(stripes(*w, *h, 6., 1., hex(OFF.1))),
                    Fill::On(alt) => one(ON[usize::from(*alt)]),
                    // 白い縁は棒の外に敷く（内側に付く枠では、細い棒が白く潰れ、広い棒だけ低くなる）。角の丸みは幅の 1/3 まで
                    Fill::Bar(c) => {
                        let e = 0.8;
                        let (x, w) = &apart((prev.0 == *y).then_some(prev.1), *x, *w, e);
                        prev = (*y, *x);
                        let r = r.min(*w / 3.);
                        rect(*x - e, *y - e, *w + 2. * e, *h + 2. * e, hex(0xffffff))
                            .rounded(u(r + e))
                            .child(rect(e, e, *w, *h, hex(*c)).rounded(u(r)))
                    }
                    Fill::Run => rect(*x, *y, *w, *h, alpha(0, 0.)).child(stripes(*w, *h, 7., 1.5, alpha(0xffffff, 0.4))),
                    Fill::NoEnd => {
                        badge_h = *h;
                        one(NO_END.0).border_1().border_color(hex(NO_END.1))
                    }
                    Fill::RateTrack => one(RATE.0),
                    Fill::RateFill if ink.night() => one(0x9fb0bd),
                    Fill::RateFill => one(RATE.1),
                })
            }
            Item::Rule { x, y0, y1, kind, .. } => {
                let (lw, dash, c) = match kind {
                    Rule::Shift => (1., (0., 0.), hex(SHIFT)),
                    Rule::Day => (1., (3., 2.), hex(DAY)),
                    Rule::OwnDay => (1., (3., 2.), alpha(DAY, 0.7)),
                    Rule::Now => (1.4, (4., 3.), hex(NOW.0)),
                };
                g.children(vline(*x, (*y0, *y1), lw, dash, c))
            }
            Item::Cut { x, y, h, left } => g.child(cut(*x, *y, *h, *left)),
            Item::Text { x, y, at, role, text, .. } => {
                let (fs, bold) = role.font();
                let al = match at {
                    At::Start => Align::Start,
                    At::Middle => Align::Middle,
                    At::End => Align::End,
                };
                // 字は model が入る幅を決めた後なので、箱は広めに（切らない）
                // 低い札の中では、字の下の余りの分だけ上げて縦の中央に
                let up = match role {
                    Role::NoEnd if badge_h < 16. => 0.8,
                    Role::Rate => 0.4,
                    _ => 0.,
                };
                let one = |dx: f32, dy: f32| text_at(text.clone(), x + dx, y + dy - up, fs, 900., al);
                if *role == Role::BarRun {
                    g = g.children(HALO.iter().map(|(dx, dy)| one(*dx, *dy).text_color(alpha(0, 0.4))));
                }
                g.child(one(0., 0.).text_color(text_color(*role, ink)).when(bold, |d| d.font_weight(FontWeight::BOLD)))
            }
        };
    }
    let item = |(m, name): &(Mark, String)| {
        let sw = |c: u32| div().flex_none().relative().w(u(12.)).h(u(9.)).rounded(u(2.)).overflow_hidden().bg(hex(c));
        let mark = match m {
            Mark::On => Some(sw(ON[0]).border_1().border_color(hex(0xc9d6d4))),
            Mark::Off => Some(sw(OFF.0).border_1().border_color(hex(OFF.1)).child(stripes(12., 9., 5., 2., hex(OFF.1)))),
            Mark::Run => Some(sw(WORK).child(stripes(12., 9., 5., 2., hex(0x8bbab6)))),
            Mark::Color(c) => Some(sw(*c)),
            Mark::None => None,
        };
        div().flex().flex_none().items_center().gap(u(4.)).children(mark).child(name.clone())
    };
    let group = |xs: &[(Mark, String)]| div().flex().flex_none().items_center().gap(u(10.)).children(xs.iter().map(item));
    let foot = div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(u(FOOT_H))
        .flex()
        .items_center()
        .gap(u(16.))
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(u(12.))
        .text_color(hex(if ink.night() { ink.muted } else { pal::MUTED }))
        .child(group(&t.keys))
        .when(!t.legend.is_empty(), |d| d.child(group(&t.legend)));
    let g = nums.tips(g, crate::model::tip::gantt(t));
    div().relative().size_full().child(g).child(foot)
}

#[cfg(test)]
mod tests {
    use super::apart;

    #[test]
    fn a_bar_never_hides_the_one_before_it() {
        assert_eq!(apart(None, 10., 5., 0.6), (10., 5.));
        assert_eq!(apart(Some(4.), 10., 5., 0.6), (10., 5.), "離れていれば動かさない");
        let (x, w) = apart(Some(10.), 10.3, 5., 0.6);
        assert!(x - 0.6 - 10. >= 1. && (x + w - 15.3).abs() < 1e-3, "前の棒が 1 は見え、終わりは動かない");
        assert_eq!(apart(Some(10.), 10.3, 1., 0.6).1, 1., "細い棒も 1 は残る");
    }
}
