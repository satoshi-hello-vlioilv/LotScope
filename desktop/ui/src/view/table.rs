//! 合わせた表（dashboard.css の .db-table・.db-boardhead）。字の大きさ・行の余白（model::board::Fit）と、
//! 列の幅・狭い形（model::board::Widths。普段は設備 110・直 68・計 90・棒の欄は残り全部）は見せる値で決まっていて、ここは描くだけ。
//! 字と線の色はパネルの枠の色（夜の枠は暗い地に明るい字。今の画面は --ink・--muted・--line を枠が替える）。

use super::look::{polyline, Ink};
use super::panel::Nums;
use crate::model::abc::on_fill;
use crate::model::board::{chunks, head_fs, Board, Cell, Fit, Fold, Head, Kind, Part, Row, Widths, DOT_ML, INDENT, LIM_ML, SPARK};
use crate::probe::Row as Probe;
use crate::theme::{dash as dc, pal, u};
use crate::widgets::{alpha, hex, icon, line, Icon};
use gpui::prelude::*;
use gpui::{div, AnyElement, Div, FontWeight};
use std::borrow::Cow;

/// 設備グループの見出しの行の上の線（.db-gtr）。
const GROUP_LINE: u32 = 0xc7d5e6;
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
                .text_color(hex(ink.alert))
                .child(div().px(u(8.)).rounded(u(999.)).bg(hex(dc::ZERO_BG)).text_color(hex(dc::ZERO_INK)).child(head.clone()))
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

/// 押せるセルの見た目（指の形・ホバーで橙の内の縁と淡い橙の地）。表だけの形（ptable）でも同じ。
pub(super) fn press_look(d: Div) -> Div {
    let edge = gpui::BoxShadow {
        color: hex(DR_HOVER),
        offset: gpui::point(gpui::px(0.), gpui::px(0.)),
        blur_radius: gpui::px(0.),
        spread_radius: gpui::px(1.5),
        inset: true,
    };
    d.cursor_pointer().hover(move |s| s.bg(hex(0xfff7e6)).text_color(hex(pal::INK)).shadow(vec![edge.clone()]))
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

fn table(b: &Board, rows: &[Cow<Row>], f: &Fit, w: &Widths, ink: Ink, nums: &mut Nums) -> Div {
    let fs = w.fs;
    let hf = head_fs(fs);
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
        let total = div().flex().child(line(g.total.clone()).font_weight(FontWeight::BOLD).text_color(hex(ink.ink)));
        let total = total.when(!g.lim.is_empty(), |d| {
            // しきい値は計の一部に見せない（細く・薄く・離す）
            d.child(line(g.lim.clone()).flex_none().ml(u(LIM_ML)).font_weight(FontWeight::NORMAL))
        });
        // 数だけのまとまり（列の段も棒も無い）の見出しは、数と同じ右寄せ（今の画面の th.num）
        let right = g.cols.is_empty() && !g.bar;
        // 計の数（押すと、そのまとまりの全部の明細）
        let title = match &g.dr {
            Some(k) => {
                let total = total
                    .flex_none()
                    .cursor_pointer()
                    .hover(|s| s.text_color(hex(pal::WARN_INK)).underline().text_decoration_color(hex(DR_HOVER)));
                let (el, id) = nums.wrap(total, k.clone(), g.total.clone(), b.row_name.clone());
                Probe::new(div().flex().flex_col().min_w_0().map(|d| if right { d.items_end() } else { d.items_start() }))
                    .child(line(g.title.clone()), None)
                    .child(el, Some(id))
                    .done()
            }
            None => div().flex().flex_col().min_w_0().when(right, |d| d.items_end()).child(line(g.title.clone())).child(total),
        };
        let span: f32 = cols.iter().sum();
        // 幅を決めて置く（中の列の丸めが段で違い、線が 2px ほどずれた）
        let edge = if gi > 0 { 2. } else { 0. };
        let mut grp = group_edge(div().flex().flex_col().flex_none().w(u(span + edge)), gi, ink);
        if g.cols.is_empty() {
            grp = grp.child(head_text(cell(w, span, ink).h(u(full))).when(right, |d| d.justify_end()).child(title));
        } else {
            let mut sub = div().flex();
            if let Some(fold) = &g.fold {
                sub = sub.child(head_text(cell(w, cols[0], ink).h(u(h2))).child(key(fold, g)));
            }
            for (c, cw) in g.cols.iter().map(String::as_str).chain(g.sum.then_some("計")).zip(cols).skip(usize::from(g.fold.is_some())) {
                sub = sub.child(head_text(cell(w, *cw, ink).h(u(h2)).justify_end()).child(c.to_string()));
            }
            grp = grp.child(head_text(cell(w, span, ink).h(u(h1))).child(title)).child(sub);
        }
        head = head.child(grp);
    }
    let mut t = div().flex().flex_col().text_size(u(fs)).line_height(u(line_h)).text_color(hex(ink.ink)).child(head);
    if rows.is_empty() {
        let all = w.name + w.groups.iter().flatten().sum::<f32>();
        return t.child(cell(w, all, ink).py(u(f.pv)).text_color(hex(ink.muted)).child("当たる行がありません。"));
    }
    for r in rows {
        let rh = r.h().height(fs, f.pv);
        if let Some(g) = &r.group {
            t = t.child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(u(8.))
                    .h(u(rh))
                    .px(u(w.ph))
                    .bg(hex(ink.head))
                    .border_t(u(1.5))
                    .border_b_1()
                    .border_color(hex(if ink.night() { ink.line } else { GROUP_LINE }))
                    .text_size(u(hf))
                    .line_height(u(hl))
                    .whitespace_nowrap()
                    .child(
                        div()
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .text_color(hex(if g.none { ink.muted } else { ink.ink }))
                            .child(r.name.clone()),
                    )
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_color(hex(ink.muted)).child(g.count.clone())),
            );
            continue;
        }
        let mut row = div().flex().flex_none().h(u(rh));
        let name = cell(w, w.name, ink).h_full().font_weight(FontWeight::BOLD);
        row = row.child(if r.inner { name.pl(u(INDENT)) } else { name }.child(r.name.clone()));
        for (gi, ((g, part), cols)) in b.heads.iter().zip(&r.parts).zip(&w.groups).enumerate() {
            let span: f32 = cols.iter().sum();
            // 数だけのまとまりでは、訳も数の側へ寄せる
            let right = g.cols.is_empty() && !g.bar;
            // まとまりの線（2）は列の幅の外: 列をまたぐ 1 つのセルも、数の行と同じ所に線が来る
            let span = span + if gi > 0 { 2. } else { 0. };
            let note = |d: Div| group_edge(d, gi, ink).h_full().text_size(u(12.)).text_color(hex(ink.alert));
            row = row.child(match part {
                Part::Error(e) => note(cell(w, span, ink)).child(line(e.clone())),
                Part::Failed(why) => note(cell(w, span, ink))
                    .when(right, |d| d.justify_end())
                    .gap(u(6.))
                    .child(icon(Icon::Warn, 14., hex(ink.alert)))
                    .child(line(why.clone())),
                Part::NotIn(t) => group_edge(cell(w, span, ink), gi, ink)
                    .h_full()
                    .when(right, |d| d.justify_end())
                    .text_color(hex(ink.note))
                    .child(line(t.clone())),
                Part::Cells(cells) => {
                    let mut grp = Probe::new(group_edge(div().flex().flex_none().w(u(span)).h_full(), gi, ink));
                    for (c, cw) in cells.iter().zip(cols) {
                        let v = value(b, c, g.color, w, (*cw, w.num[gi]), ink);
                        grp = match c.dr.clone() {
                            Some(k) => {
                                // 押せるセル（指の形・ホバーで橙の内の縁と淡い橙の地。今の画面の td[data-dr]:hover）
                                let (el, id) = nums.wrap(press_look(v), k, c.text.clone(), r.name.clone());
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

/// 列の段を 1 つの絵にまとめた列の札（積み上げ帯は色と札・小さな線は「始め → 終わり」）。
fn key(fold: &Fold, g: &Head) -> Div {
    match fold {
        Fold::Stack(x) => div().flex().gap(u(10.)).font_weight(FontWeight::SEMIBOLD).children(x.iter().map(|(c, t)| {
            div().flex().flex_none().items_center().gap(u(4.)).child(div().size(u(9.)).rounded(u(2.)).bg(hex(*c))).child(t.clone())
        })),
        Fold::Spark => div().font_weight(FontWeight::SEMIBOLD).child(g.cols[0].clone()),
    }
}

/// 棒（地の上に、長さの割合だけ色を塗る）。
fn bar(frac: f32, h: f32, r: f32, color: u32, track: u32) -> Div {
    let on = div().h_full().w(gpui::relative(frac.clamp(0., 1.))).rounded(u(r)).bg(hex(color));
    div().h(u(h)).rounded(u(r)).bg(hex(track)).overflow_hidden().child(on)
}

/// 0 本の印。
fn flag_chip(t: &str, w: &Widths) -> Div {
    let d = div().flex_none().px(u(w.flag_pad)).rounded(u(999.)).bg(hex(dc::ZERO_BG)).text_color(hex(dc::ZERO_INK));
    d.text_size(u(11.5)).font_weight(FontWeight::BOLD).child(t.to_string())
}

fn value(b: &Board, c: &Cell, color: u32, w: &Widths, (width, num_w): (f32, f32), ink: Ink) -> Div {
    let fs = w.fs;
    let text = || {
        let d = div().child(c.text.clone());
        match c.color.or(b.ncolor) {
            Some(x) => d.text_color(hex(x)),
            None => d,
        }
    };
    // 印の後の数（棒・点・信号）: まとまりのいちばん長い数の幅で右寄せ
    let lined = || text().flex_none().min_w(u(num_w)).text_right();
    let base = cell(w, width, ink).h_full();
    // 数のセルは書式の配置に従う（既定は右）
    let num = || {
        let d = cell(w, width, ink).h_full();
        match b.align.as_str() {
            "left" => d.justify_start(),
            "center" => d.justify_center(),
            _ => d.justify_end(),
        }
    };
    match &c.kind {
        Kind::Bar(frac) => {
            let n = div().flex_none().w(u(fs * 3.6)).text_right().child(c.text.clone());
            let n = if b.thin { n } else { n.font_weight(FontWeight::BOLD) };
            let n = match c.color {
                Some(x) => n.text_color(hex(x)),
                None => n,
            };
            base.gap(u(w.bar_gap)).child(bar(*frac, fs * 0.85, 4., color, ink.track).flex_1()).child(n)
        }
        Kind::NoBar(fl) => {
            let n = div().flex_none().w(u(fs * 3.6)).text_right().font_weight(FontWeight::BOLD).child(c.text.clone());
            base.gap(u(w.bar_gap)).child(div().flex().flex_1().justify_end().child(flag_chip(fl, w))).child(n)
        }
        Kind::Heat(a) => {
            num().child(text().min_w(u(fs * w.heat_em)).px(u(w.heat_pad)).py(u(1.)).rounded(u(4.)).bg(alpha(color, *a)).text_right())
        }
        Kind::Mini(frac) => num().child(bar(*frac, fs * 0.55, 3., color, ink.track).flex_none().w(u(fs * 2.4)).mr(u(6.))).child(lined()),
        Kind::Dot(frac) => num()
            .child(
                div()
                    .relative()
                    .flex_none()
                    .w(u(w.dot))
                    .h(u(2.))
                    .ml(u(DOT_ML))
                    .mr(u(12.))
                    .bg(hex(ink.line))
                    .child(div().absolute().top(u(-3.5)).left(u(w.dot * frac - 4.5)).size(u(9.)).rounded_full().bg(hex(color))),
            )
            .child(lined()),
        Kind::Sig(l) => {
            let (m, x) = l.mark();
            let x = if ink.night() { crate::theme::mix(x, ink.ink, 0.45) } else { x };
            let m =
                div().flex_none().w(u(fs * 1.3)).mr(u(4.)).text_center().font_weight(FontWeight::EXTRA_BOLD).text_color(hex(x)).child(m);
            num().child(m).child(lined())
        }
        Kind::Stack(segs) => {
            let mut d = div().flex().w_full().h(u(fs * 1.35)).rounded(u(4.)).bg(hex(ink.track)).overflow_hidden().gap(u(2.));
            // 数 → 列の名の順に、幅に入る分だけ（入らない物は 2 段目へ折れて隠れる）。色だけで見分けさせない
            let t = (fs * 0.85).max(11.);
            let full = segs.iter().map(|x| x.0).sum::<f32>() > 0.995;
            for (i, (f, x, n, name)) in segs.iter().enumerate() {
                let word = |t: &String| div().flex_none().h_full().whitespace_nowrap().child(t.clone());
                let seg = div().h_full().flex_shrink(1.).min_w_0().w(gpui::relative(*f)).bg(hex(*x)).overflow_hidden();
                let seg = seg.when(i == 0, |d| d.rounded_l(u(4.))).when(full && i + 1 == segs.len(), |d| d.rounded_r(u(4.)));
                let seg = seg.text_size(u(t)).line_height(u(fs * 1.35)).text_color(hex(on_fill(*x)));
                let seg = seg.flex().flex_row_reverse().flex_wrap().justify_center().gap_x(u(3.));
                d = d.child(
                    seg.child(div().w_0().h_full().ml(u(-3.)))
                        .child(word(n).font_weight(FontWeight::BOLD))
                        .child(word(name).font_weight(FontWeight::NORMAL)),
                );
            }
            base.child(d)
        }
        Kind::Spark(vs) => {
            let (sw, sh) = SPARK;
            let step = if vs.len() > 1 { sw / (vs.len() - 1) as f32 } else { 0. };
            // 勤務体系に無い直（None）で線を切る（続きの点が 1 つだけなら短い横の線）
            let mut runs: Vec<Vec<(f32, f32)>> = vec![vec![]];
            for (i, v) in vs.iter().enumerate() {
                match (v, runs.last_mut()) {
                    (Some(v), Some(q)) => q.push((i as f32 * step, sh - 2. - v * (sh - 4.))),
                    _ => runs.push(vec![]),
                }
            }
            runs.retain(|q| !q.is_empty());
            let (x, y) = runs.last().and_then(|q| q.last()).copied().unwrap_or((0., sh - 2.));
            let lines = runs.into_iter().map(|q| match q[..] {
                [(x, y)] => polyline(vec![(x - 2., y), (x + 2., y)], 1.8, hex(color)),
                _ => polyline(q, 1.8, hex(color)),
            });
            // 終わりの点は絵の右の端に掛かる（今の画面の svg は右半分が切れる）
            let dot = div().absolute().left(u(x - 2.4)).top(u(y - 2.4)).size(u(4.8)).rounded_full().bg(hex(color));
            base.child(div().relative().flex_none().w(u(sw)).h(u(sh)).children(lines).child(dot))
        }
        // 今の画面の td.is-zero・is-na の灰（#5f6e7c）は、後の規則 .db-table td.num{color:var(--dp-nc,inherit)} に負けて本文と同じ字の色
        Kind::Na | Kind::Plain => num().child(text()),
        Kind::Sum(flag) => {
            let d = num().font_weight(FontWeight::BOLD).child(text());
            match flag {
                Some(fl) => d.child(flag_chip(fl, w).ml(u(w.flag_ml))),
                None => d,
            }
        }
    }
}
