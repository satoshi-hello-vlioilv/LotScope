//! 合わせた表（dashboard.css の .db-table・.db-boardhead）。字の大きさ・行の余白（model::board::Fit）と、
//! 列の幅・狭い形（model::board::Widths。普段は設備 110・直 68・計 90・棒の欄は残り全部）は見せる値で決まっていて、ここは描くだけ。
//! 字と線の色はパネルの枠の色（夜の枠は暗い地に明るい字。今の画面は --ink・--muted・--line を枠が替える）。

use super::look::Ink;
use super::panel::Nums;
use crate::model::board::{chunks, Board, Cell, Fit, Part, Row, Widths};
use crate::probe::Row as Probe;
use crate::theme::{dash as dc, pal, u};
use crate::widgets::{alpha, hex, icon, line, Icon};
use gpui::prelude::*;
use gpui::{div, AnyElement, Div, FontWeight};

/// 押せる数のホバーの色（今の画面の #e0a030）。
const DR_HOVER: u32 = 0xe0a030;

pub fn render(b: &Board, f: &Fit, ws: &[Widths], ink: Ink, nums: &mut Nums) -> AnyElement {
    let mut top = div().flex().flex_none().items_center().gap(u(10.)).min_h(u(22.)).mb(u(4.)).overflow_hidden().whitespace_nowrap();
    for (head, names) in &b.flags {
        top = top.child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(u(6.))
                .text_size(u(12.5))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(dc::ZERO_INK))
                .child(div().px(u(8.)).rounded(u(999.)).bg(hex(dc::ZERO_BG)).child(head.clone()))
                .child(names.clone()),
        );
    }
    top = top.child(div().flex_1()).child(line(b.meta.clone()).text_size(u(12.)).text_color(hex(ink.muted)));
    let mut flow = div().flex().gap(u(10.)).overflow_hidden();
    for (i, (chunk, w)) in chunks(b, f).iter().zip(ws).enumerate() {
        let t = table(b, chunk, f, w, ink, nums).overflow_hidden();
        let t = if i > 0 { t.border_l(u(2.)).border_color(hex(ink.line)).pl(u(10.)) } else { t };
        flow = flow.child(t.flex_1().min_w_0());
    }
    div().size_full().flex().flex_col().child(top).child(flow).into_any_element()
}

/// セルの決まり（幅・横の余白・下の線）。
fn cell(w: &Widths, width: f32, ink: Ink) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .w(u(width))
        .px(u(w.ph))
        .border_b_1()
        .border_color(hex(ink.line))
        .whitespace_nowrap()
        .overflow_hidden()
}

/// まとまりの左の線（2 つ目のまとまりから）。
fn group_edge(d: Div, gi: usize, ink: Ink) -> Div {
    if gi > 0 {
        d.border_l(u(2.)).border_color(hex(ink.line))
    } else {
        d
    }
}

fn table(b: &Board, rows: &[&Row], f: &Fit, w: &Widths, ink: Ink, nums: &mut Nums) -> Div {
    let fs = w.fs;
    let hf = fs * 0.92;
    let hl = hf * 1.4;
    let line_h = fs * 1.4;
    let tall = b.heads.iter().any(|h| !h.cols.is_empty());
    // 見出し 1 段目（題・計）と 2 段目（列の札）の高さ
    let h1 = hl * 2. + 2. * f.pv + 1.;
    let h2 = if tall { hl + 2. * f.pv + 1. } else { 0. };
    let full = h1 + h2;
    // 見出しは今の画面の th（ブラウザの既定で太字。.db-table thead th は色と大きさだけを替える）
    let head_text = |d: Div| d.text_size(u(hf)).line_height(u(hl)).font_weight(FontWeight::BOLD).text_color(hex(ink.muted));
    let mut head = div().flex().flex_none();
    head = head.child(head_text(cell(w, w.name, ink).h(u(full))).child(b.row_name.clone()));
    for (gi, (g, cols)) in b.heads.iter().zip(&w.groups).enumerate() {
        let total = line(g.total.clone()).font_weight(FontWeight::BOLD).text_color(hex(ink.ink));
        // 計の数（押すと、そのまとまりの全部の明細）
        let title = match &g.dr {
            Some(k) => {
                let total = total
                    .flex_none()
                    .cursor_pointer()
                    .hover(|s| s.text_color(hex(pal::WARN_INK)).underline().text_decoration_color(hex(DR_HOVER)));
                let (el, id) = nums.wrap(total, k.clone(), g.total.clone(), b.row_name.clone());
                Probe::new(div().flex().flex_col().min_w_0().items_start()).child(line(g.title.clone()), None).child(el, Some(id)).done()
            }
            None => div().flex().flex_col().min_w_0().child(line(g.title.clone())).child(total),
        };
        let span: f32 = cols.iter().sum();
        let mut grp = group_edge(div().flex().flex_col().flex_none(), gi, ink);
        if g.cols.is_empty() {
            grp = grp.child(head_text(cell(w, span, ink).h(u(full))).child(title));
        } else {
            let mut sub = div().flex();
            for (c, cw) in g.cols.iter().map(String::as_str).chain(g.sum.then_some("計")).zip(cols) {
                sub = sub.child(head_text(cell(w, *cw, ink).h(u(h2)).justify_end()).child(c.to_string()));
            }
            grp = grp.child(head_text(cell(w, span, ink).h(u(h1))).child(title)).child(sub);
        }
        head = head.child(grp);
    }
    let mut t = div().flex().flex_col().text_size(u(fs)).line_height(u(line_h)).text_color(hex(ink.ink)).child(head);
    for r in rows {
        let heat = r.parts.iter().any(|p| matches!(p, Part::Cells(c) if c.iter().any(|c| matches!(c, Cell::Heat { .. }))));
        let rh = line_h + 2. * f.pv + 1. + if heat || tall { 2. } else { 0. };
        let mut row = div().flex().flex_none().h(u(rh));
        row = row.child(cell(w, w.name, ink).h_full().font_weight(FontWeight::BOLD).child(r.name.clone()));
        for (gi, ((g, part), cols)) in b.heads.iter().zip(&r.parts).zip(&w.groups).enumerate() {
            let keys = r.dr.get(gi).map(Vec::as_slice).unwrap_or(&[]);
            let span: f32 = cols.iter().sum();
            let note = |d: Div| group_edge(d, gi, ink).h_full().text_size(u(12.)).text_color(hex(dc::ZERO_INK));
            row = row.child(match part {
                Part::Error(e) => note(cell(w, span, ink)).child(line(e.clone())),
                Part::Failed(why) => {
                    note(cell(w, span, ink)).gap(u(6.)).child(icon(Icon::Warn, 14., hex(dc::ZERO_INK))).child(line(why.clone()))
                }
                Part::NotIn(t) => group_edge(cell(w, span, ink), gi, ink).h_full().text_color(hex(dc::NOTE_INK)).child(line(t.clone())),
                Part::Cells(cells) => {
                    let mut grp = Probe::new(group_edge(div().flex().flex_none().h_full(), gi, ink));
                    for (ci, (c, cw)) in cells.iter().zip(cols).enumerate() {
                        let v = value(c, g.color, w, *cw, ink);
                        grp = match keys.get(ci).cloned().flatten() {
                            Some(k) => {
                                // 押せるセル（指の形・ホバーで橙の内の縁と淡い橙の地。今の画面の td[data-dr]:hover）
                                let edge = gpui::BoxShadow {
                                    color: hex(DR_HOVER),
                                    offset: gpui::point(gpui::px(0.), gpui::px(0.)),
                                    blur_radius: gpui::px(0.),
                                    spread_radius: gpui::px(1.5),
                                    inset: true,
                                };
                                let v = v.cursor_pointer().hover(move |s| s.bg(hex(0xfff7e6)).shadow(vec![edge.clone()]));
                                let (el, id) = nums.wrap(v, k, c.text(), r.name.clone());
                                grp.child(el, Some(id))
                            }
                            None => grp.child(v, None),
                        };
                    }
                    grp.done()
                }
            });
        }
        t = t.child(row);
    }
    t
}

fn value(c: &Cell, color: u32, w: &Widths, width: f32, ink: Ink) -> Div {
    let fs = w.fs;
    let num = || cell(w, width, ink).h_full().justify_end();
    match c {
        Cell::Bar { frac, text } => cell(w, width, ink)
            .h_full()
            .gap(u(w.bar_gap))
            .child(
                div()
                    .flex_1()
                    .h(u(fs * 0.85))
                    .rounded(u(4.))
                    .bg(hex(pal::SURFACE_4))
                    .overflow_hidden()
                    .child(div().h_full().w(gpui::relative(frac.clamp(0., 1.))).rounded(u(4.)).bg(hex(color))),
            )
            .child(div().flex_none().w(u(fs * 3.6)).text_right().font_weight(FontWeight::BOLD).child(text.clone())),
        Cell::Heat { text, alpha: a } => num().child(
            div().min_w(u(fs * w.heat_em)).px(u(w.heat_pad)).py(u(1.)).rounded(u(4.)).bg(alpha(color, *a)).text_right().child(text.clone()),
        ),
        // 今の画面の td.is-zero・is-na の灰（#5f6e7c）は、後の規則 .db-table td.num{color:var(--dp-nc,inherit)} に負けて本文と同じ字の色
        Cell::Zero => num().child("0"),
        Cell::Na => num().child("–"),
        Cell::Plain { text } => num().child(text.clone()),
        Cell::Sum { text, flag } => {
            let d = num().font_weight(FontWeight::BOLD).child(text.clone());
            match flag {
                Some(fl) => d.child(
                    div()
                        .ml(u(w.flag_ml))
                        .px(u(w.flag_pad))
                        .rounded(u(999.))
                        .bg(hex(dc::ZERO_BG))
                        .text_color(hex(dc::ZERO_INK))
                        .text_size(u(11.5))
                        .child(fl.clone()),
                ),
                None => d,
            }
        }
    }
}
