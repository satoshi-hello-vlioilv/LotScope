//! ABC 分析の図と表（段 G2c-4g。今の画面の DashOps.abc・pareto）。置き場と字は model::abc が決め、ここは描くだけ。

use super::look::Ink;
use super::panel::{note, Hit, Nums};
use crate::model::abc::{
    Abc, Anchor, Badge, Cell, Foot, FootKind, Pareto, Part, CUM_BAR, CUM_N, FOOT_FS, FOOT_H, FS, HEAD_FS, HEAD_H, NOTE_H, PAD, TAB_H,
};
use crate::probe::Row;
use crate::theme::{pal, u};
use crate::widgets::{alpha, drop_list, hex, line, rect, select_box, select_list, select_opt, text_at, Align};
use gpui::prelude::*;
use gpui::{canvas, div, point, px, Bounds, Div, FontWeight, PathBuilder};

/// 選んだ設備の札（青緑）・累積の線・軸の線・累積の帯の地
const TAB_ON: u32 = 0x2f7d78;
const LINE: (u32, u32) = (0x3d4a52, 0xdbe3ea);
const AXIS: u32 = 0x9aa7ad;
const TRACK: u32 = 0xe3e8ea;
/// 負荷が本数より重い・係数が離れた・区間なしの字（夜の枠では明るく）
const WARM: (u32, u32) = (0x7a4310, 0xe9b67a);
const COOL: (u32, u32) = (0x24446a, 0xa9c4e6);
const GREY: u32 = 0x5a6f77;
const LEAD_LINE: u32 = 0x9fb0c6;

fn by(ink: Ink, (day, night): (u32, u32)) -> gpui::Hsla {
    hex(if ink.night() { night } else { day })
}

/// 段の札（.oa-rank: 角丸 4・太字）
fn rank(b: &Badge, w: f32, fs: f32) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(u(w))
        .h(u(16.))
        .px(u(3.))
        .rounded(u(4.))
        .bg(hex(b.1))
        .text_color(hex(b.2))
        .text_size(u(fs))
        .line_height(u(16.))
        .font_weight(FontWeight::BOLD)
        .child(b.0.clone())
}

/// 組む所の線の札の段の札
pub fn rank_badge(b: &Badge) -> Div {
    rank(b, 20., HEAD_FS)
}

/// 図と表・設備の札・下の段。w・h … 中身の幅と高さ
pub fn abc(t: &Abc, w: f32, h: f32, ink: Ink, nums: &mut Nums) -> Div {
    if !t.empty.is_empty() {
        return note(&t.empty, ink);
    }
    let mut g = div().absolute().top_0().left_0().w(u(w)).h(u(h)).overflow_hidden();
    if !t.tabs.is_empty() {
        g = g.child(if t.select { select(t, ink, nums) } else { tabs(t, w, ink, nums) });
    }
    if !t.note.is_empty() {
        let y = t.top - NOTE_H - 4.;
        g = g.child(div().absolute().left_0().top(u(y)).h(u(NOTE_H)).child(omitted(&t.note, ink)));
    }
    if let Some(p) = &t.chart {
        let chart = nums.tips(div().relative().w(u(p.w)).h(u(p.h)).child(pareto(p, ink)), p.tips.clone());
        g = g.child(div().absolute().left_0().top(u(t.top)).w(u(p.w)).h(u(p.h)).child(chart));
    }
    g = g.child(table(t, ink));
    if !t.foot.is_empty() {
        let mut row = div().absolute().left_0().top(u(h - FOOT_H)).w(u(w)).h(u(FOOT_H)).overflow_hidden().flex().items_center().gap(u(16.));
        for x in &t.foot {
            row = row.child(foot(x, ink));
        }
        g = g.child(row);
    }
    g
}

fn tabs(t: &Abc, w: f32, ink: Ink, nums: &mut Nums) -> Div {
    let mut row = Row::new(div().absolute().left_0().top(u(2.)).w(u(w)).h(u(TAB_H - 2.)).flex().gap(u(4.)));
    for x in &t.tabs {
        let d = div()
            .flex()
            .flex_none()
            .items_center()
            .h(u(TAB_H - 2.))
            .px(u(10.))
            .rounded(u(999.))
            .border_1()
            .text_size(u(12.))
            .whitespace_nowrap()
            .child(x.label.clone());
        let d = if x.on {
            d.bg(hex(TAB_ON)).border_color(hex(TAB_ON)).text_color(hex(0xffffff)).font_weight(FontWeight::BOLD)
        } else {
            d.bg(hex(ink.surface)).border_color(hex(ink.line)).text_color(hex(ink.ink)).hover(|s| s.border_color(hex(0x8fb8b3)))
        };
        let id = crate::probe::id("oa-eq", Some(&x.key));
        row = row.child((nums.hook)(d, Hit::Eq(x.key.clone()), &id), Some(id));
    }
    row.done()
}

/// 札が入らないときの「設備 ▾」。並びは開いているときだけ
fn select(t: &Abc, ink: Ink, nums: &mut Nums) -> Div {
    let now = t.tabs.iter().find(|x| x.on).map(|x| x.label.clone()).unwrap_or_default();
    let sel = select_box(now, t.open).h(u(24.)).px(u(6.)).rounded(u(6.)).text_size(u(12.5));
    let sel = (nums.hook)(sel, Hit::EqOpen, "oa-sel");
    let mut wrap = Row::new(
        div().absolute().left_0().top_0().h(u(TAB_H)).flex().items_center().gap(u(6.)).text_size(u(12.)).font_weight(FontWeight::BOLD),
    )
    .child(div().text_color(hex(ink.muted)).child("設備"), None)
    .child(sel, Some("oa-sel".into()));
    if t.open {
        let mut rows = Row::new(div().flex().flex_col());
        for x in &t.tabs {
            let id: gpui::SharedString = format!("opt:oa-sel|{}", x.key).into();
            rows = rows.child((nums.hook)(select_opt(x.label.clone(), x.on), Hit::Eq(x.key.clone()), &id), Some(id));
        }
        let list = select_list().font_weight(FontWeight::NORMAL).min_w(u(120.)).child(rows.done());
        let list = (nums.hook)(list, Hit::EqList, "oa-sel-list");
        wrap = wrap.child(div().absolute().top(u(TAB_H + 1.)).left(u(30.)).child(drop_list(24., list, 4)), None);
    }
    wrap.done()
}

fn omitted(t: &str, ink: Ink) -> Div {
    let d = div().flex().flex_none().items_center().text_size(u(FOOT_FS)).whitespace_nowrap().text_color(hex(if ink.night() {
        ink.muted
    } else {
        GREY
    }));
    d.child(div().child("ⓘ ")).child(div().font_weight(FontWeight::BOLD).child(t.to_string()))
}

fn foot(x: &Foot, ink: Ink) -> Div {
    if x.kind == FootKind::Omitted {
        return omitted(&x.text(), ink);
    }
    let d = div().flex().flex_none().items_center().text_size(u(FOOT_FS)).whitespace_nowrap().text_color(hex(ink.muted));
    let mut d = match x.kind {
        FootKind::Lead => d
            .h(u(FOOT_H - 2.))
            .line_height(u(16.))
            .px(u(8.))
            .rounded(u(999.))
            .border_1()
            .border_color(hex(LEAD_LINE))
            .text_color(by(ink, COOL))
            .font_weight(FontWeight::BOLD),
        FootKind::Ref => d.text_color(by(ink, COOL)),
        FootKind::NoEnd => d.text_color(by(ink, WARM)).font_weight(FontWeight::BOLD),
        _ => d,
    };
    for p in &x.parts {
        d = match p {
            Part::Text(t) => d.child(t.clone()),
            Part::Bold(t) => d.child(div().font_weight(FontWeight::BOLD).text_color(hex(ink.ink)).child(t.clone())),
            Part::Badge(b) => d.child(rank(b, 16., 11.).mr(u(3.))),
        };
    }
    d
}

fn table(t: &Abc, ink: Ink) -> Div {
    let right = t.cols.last().map_or(0., |c| c.x + c.w);
    let rule = |y: f32, c: gpui::Hsla| rect(t.left, y - 1., right - t.left, 1., c);
    let soft = if ink.night() { alpha(ink.line, 0.6) } else { hex(pal::LINE_SOFT) };
    // セルの箱（中の字は縦の真ん中・左右の余白 6）
    let cell = |i: usize, y: f32, h: f32, fs: f32| {
        let c = &t.cols[i];
        let d = div().absolute().left(u(c.x)).top(u(y)).w(u(c.w)).h(u(h)).px(u(PAD)).flex().items_center();
        (if c.left { d } else { d.justify_end() }).text_size(u(fs)).line_height(u(15.)).whitespace_nowrap()
    };
    let mut g = div().absolute().left_0().top(u(t.top)).w(u(right)).h_full();
    for (i, c) in t.cols.iter().enumerate() {
        let color = if i == 0 { ink.ink } else { ink.muted };
        g = g.child(cell(i, 0., HEAD_H - 1., HEAD_FS).font_weight(FontWeight::BOLD).text_color(hex(color)).child(line(c.head.clone())));
    }
    g = g.child(rule(HEAD_H, hex(ink.line)));
    if t.none {
        return g.child(div().absolute().left(u(t.left)).top(u(HEAD_H)).child(note("当たる作業がありません", ink)));
    }
    for (r, xs) in t.rows.iter().enumerate() {
        let y = HEAD_H + r as f32 * t.row_h;
        for (i, x) in xs.iter().enumerate() {
            let d = cell(i, y, t.row_h - 1., FS).text_color(hex(ink.ink));
            g = g.child(match x {
                Cell::Key(s) if i == 0 => d.font_weight(FontWeight::BOLD).child(line(s.clone())),
                Cell::Key(s) => d.child(line(s.clone())),
                Cell::Num(s) => d.child(s.clone()),
                Cell::Up(s) | Cell::Far(s) => d.font_weight(FontWeight::BOLD).text_color(by(ink, WARM)).child(s.clone()),
                Cell::Missing(s) => d.text_color(if ink.night() { hex(ink.muted) } else { hex(GREY) }).child(s.clone()),
                Cell::Rank(b) => d.child(rank_badge(b).h(u((t.row_h - 3.).min(16.)))),
                Cell::Cum(s, bar) => {
                    let d = match bar {
                        Some((f, c)) => d.child(
                            div()
                                .flex_none()
                                .w(u(CUM_BAR.0))
                                .h(u(6.))
                                .mr(u(CUM_BAR.1))
                                .rounded(u(3.))
                                .overflow_hidden()
                                .bg(hex(TRACK))
                                .child(div().w(u(CUM_BAR.0 * f)).h_full().rounded(u(3.)).bg(hex(*c))),
                        ),
                        None => d,
                    };
                    d.child(div().flex().flex_none().justify_end().min_w(u(CUM_N)).child(s.clone()))
                }
            });
        }
        g = g.child(rule(y + t.row_h, soft));
    }
    g
}

/// パレート図
fn pareto(p: &Pareto, ink: Ink) -> Div {
    let (x0, x1, base) = p.axis;
    let mut g = div().absolute().inset_0();
    for y in &p.lims {
        let mut x = x0;
        while x < x1 {
            g = g.child(rect(x, y - 0.5, 4f32.min(x1 - x), 1., hex(AXIS)));
            x += 7.;
        }
    }
    for &(x, y, w, h, c) in &p.bars {
        // 夜の地に沈む濃い段は、細い縁で形を見せる
        let b = rect(x, y, w, h, hex(c)).rounded(u(1.5));
        g = g.child(if ink.night() { b.border(u(0.8)).border_color(hex(ink.line)) } else { b });
    }
    g = g.child(rect(x0, base - 0.5, x1 - x0, 1., hex(AXIS)));
    let (halo, color) = (alpha(ink.surface, 0.8), by(ink, LINE));
    let (pts, w0) = (p.line.clone(), p.w);
    // 線は、濃い棒の上でも読めるように地の色で縁取る
    g = g.child(
        canvas(
            |_, _, _| (),
            move |b: Bounds<gpui::Pixels>, _, window, _| {
                let k = f32::from(b.size.width) / w0;
                for (sw, c) in [(4.6, halo), (1.6, color)] {
                    let mut path = PathBuilder::stroke(px(sw * k));
                    for (i, (x, y)) in pts.iter().enumerate() {
                        let at = point(b.origin.x + px(x * k), b.origin.y + px(y * k));
                        if i == 0 {
                            path.move_to(at);
                        } else {
                            path.line_to(at);
                        }
                    }
                    if let Some(path) = (pts.len() > 1).then(|| path.build().ok()).flatten() {
                        window.paint_path(path, c);
                    }
                }
            },
        )
        .absolute()
        .inset_0(),
    );
    for (x, y) in &p.line {
        // 半径 2.6 の点と、外へ 0.7 の縁
        let d = div().absolute().left(u(x - 3.3)).top(u(y - 3.3)).size(u(6.6)).rounded(u(999.)).bg(hex(ink.surface));
        g = g.child(d.child(div().absolute().left(u(1.)).top(u(1.)).size(u(4.6)).rounded(u(999.)).bg(color)));
    }
    for t in &p.texts {
        let al = match t.anchor {
            Anchor::Start => Align::Start,
            Anchor::Middle => Align::Middle,
            Anchor::End => Align::End,
        };
        g = g.child(text_at(t.text.clone(), t.x, t.y, 11., 320., al).text_color(hex(if t.name { ink.ink } else { ink.muted })));
    }
    g
}
