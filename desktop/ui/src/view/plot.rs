//! 図の下絵（model::plot）を描く。どの形も同じ係 1 つで、印を並びの順に置く。

use super::look::{mark, polygon, polyline, snap, Ink};
use super::panel::{dashed, dashed_v, dr_rect, note, ref_label, with_legend, Nums, HALO, THIN};
use crate::model::plot::{At, Mark, Plot, Tone, Word};
use crate::model::{drill, look::mix, trend::LEGEND_H};
use crate::theme::{dash as dc, u, zoom};
use crate::widgets::{alpha, hex, rot_text, text_at, Align};
use gpui::prelude::*;
use gpui::{div, Div, FontWeight, Hsla, Window};

fn tone(t: Tone, ink: Ink) -> Hsla {
    match t {
        Tone::Raw(c) => hex(c),
        Tone::Grid => alpha(dc::GRID_LINE, ink.rule),
        Tone::Base => alpha(dc::BASE_LINE, ink.rule),
        Tone::Axis => hex(ink.axis),
        Tone::Value => hex(ink.value),
        Tone::Ink => hex(ink.ink),
        Tone::Surface => hex(ink.surface),
        Tone::Over(_) => gpui::white(),
    }
}

/// 字 1 つ。塗った色の上の字には、その色を濃くした縁・値の字には地の色の縁を付ける（棒や線に掛かっても読める）。
fn word(x: &Word, ink: Ink) -> Vec<gpui::AnyElement> {
    let color = tone(x.tone, ink);
    if x.rot > 0 {
        return vec![rot_text(&x.text, x.x, x.y, x.rot, x.fs, color)];
    }
    let al = match x.at {
        At::Start => Align::Start,
        At::Middle => Align::Middle,
        At::End => Align::End,
    };
    let one = |dx: f32, dy: f32, c: Hsla| {
        let t = text_at(x.text.clone(), x.x + dx, x.y + dy, x.fs, x.w, al).text_color(c);
        if x.bold { t.font_weight(FontWeight::BOLD) } else { t }.into_any_element()
    };
    let edge = match x.tone {
        Tone::Over(c) => Some(hex(mix(c, 0, 0.67))),
        Tone::Value => Some(hex(ink.surface)),
        _ => None,
    };
    let halo = edge.into_iter().flat_map(|c| HALO.iter().map(move |(dx, dy)| (dx * THIN, dy * THIN, c)));
    halo.chain([(0., 0., color)]).map(|(dx, dy, c)| one(dx, dy, c)).collect()
}

/// 図（凡例の段と、下絵）。
pub(super) fn plot(t: &Plot, w: f32, window: &Window, ink: Ink, style: &str, nums: &mut Nums) -> Div {
    let legs = LEGEND_H * t.legend.len() as f32;
    let g = div().flex_none().w_full().h(u(t.h - legs)).relative();
    if !t.empty.is_empty() {
        return g.child(note(&t.empty, ink));
    }
    let scale = window.scale_factor() * zoom();
    let mut g = crate::probe::Row::new(g);
    for m in &t.marks {
        g = match m {
            Mark::Box { x, y, w, h, r, tone: c, op, key, title, styled } => {
                let (x, y, w, h) = snap((*x, *y, *w, *h), scale);
                let b = match c {
                    Tone::Raw(c) => mark(x, y, w, h, *c, *op, if *styled { style } else { "" }),
                    c => crate::widgets::rect(x, y, w, h, tone(*c, ink).opacity(*op)),
                };
                let b = if *r > 0. { b.rounded(u(*r)) } else { b };
                match key {
                    Some(k) => {
                        let (el, id) = nums.wrap(
                            dr_rect(b),
                            drill::key(None, &drill::strs(&k.r), &drill::strs(&k.c), k.m),
                            title.clone(),
                            String::new(),
                        );
                        g.child(el, Some(id))
                    }
                    None => g.child(b, None),
                }
            }
            Mark::Area { pts, tone: c, op } => {
                g.child(div().absolute().size_full().child(polygon(pts.clone(), tone(*c, ink).opacity(*op))), None)
            }
            // 縦と横の細い線は四角で（画素にそろい、ぼけない）
            Mark::Line { pts, tone: c, width } if pts.len() == 2 && (pts[0].0 == pts[1].0 || pts[0].1 == pts[1].1) => {
                let ((ax, ay), (bx, by)) = (pts[0], pts[1]);
                let (w, h) = ((bx - ax).abs().max(*width), (by - ay).abs().max(*width));
                // 太い線は、真ん中を値の高さに置く
                let half = ((*width - 1.) / 2.).max(0.).floor();
                let (dx, dy) = if ax == bx { (half, 0.) } else { (0., half) };
                g.child(crate::widgets::rect(ax.min(bx) - dx, ay.min(by) - dy, w, h, tone(*c, ink)), None)
            }
            Mark::Line { pts, tone: c, width } => {
                g.child(div().absolute().size_full().child(polyline(pts.clone(), *width, tone(*c, ink))), None)
            }
            Mark::Word(x) => word(x, ink).into_iter().fold(g, |g, el| g.child(el, None)),
        };
    }
    for (refs, up) in [(&t.refs, false), (&t.vrefs, true)] {
        for r in refs {
            for &(a, b) in &r.segs {
                let line = if up { dashed_v(r.at, a, b, hex(r.color)) } else { dashed(a, b, r.at, hex(r.color)) };
                g = line.into_iter().fold(g, |g, el| g.child(el, None));
            }
            g = g.child(ref_label(r, r.tx, r.ty, crate::model::panel::AX_FS, if up { Align::Start } else { Align::End }, ink), None);
        }
    }
    let chart = nums.tips(g.done(), t.zones.clone());
    t.legend.iter().rev().fold(chart, |c, l| with_legend(c, l, t.legend_below, "", w, window, ink))
}
