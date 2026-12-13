//! パネル（枠と中身）。枠は dashboard.css の .db-p（白い面・角丸 10・枠 1・影・題の段・添え書き・下の知らせ）、中身は形ごと
//! （数字・横棒・時の縦棒・合わせた表）。置き場と値は見せる値（model::screen::Panel）で決まっていて、ここは描くだけ。

use super::table;
use crate::model::panel::{BarLayout, Bars, Kpi, Trend};
use crate::model::screen::{Body, Panel};
use crate::theme::{dash as dc, fs, pal, u};
use crate::widgets::{alpha, hex, icon, line, rect, shadow_sm, text_at, text_w, Align, Icon};
use gpui::prelude::*;
use gpui::{div, AnyElement, Div, FontWeight, Window};

/// スライサーが効いている印（.db-sbadge: 題の横の破線の札）。畳むか（絵だけ）は見せる値が決める（model::screen の head_fit）。
fn slice_badge(p: &Panel) -> Div {
    let d = div()
        .flex()
        .flex_shrink(1.)
        .min_w_0()
        .items_center()
        .h(u(20.))
        .rounded(u(999.))
        .border_1()
        .border_dashed()
        .border_color(hex(0x9db5d2))
        .bg(hex(pal::INPUT_SOFT))
        .text_color(hex(pal::H_INPUT))
        .text_size(u(11.5))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap()
        .overflow_hidden();
    if p.badge_icon {
        d.px(u(5.)).child(icon(Icon::Filter, 12., hex(pal::H_INPUT)))
    } else {
        d.gap(u(3.)).px(u(7.)).child(icon(Icon::Filter, 11., hex(pal::H_INPUT))).child(line(p.badge.clone()))
    }
}

/// パネルを描く（x・y は窓の座標）。
/// radius は面の角の丸み（案の口 panel.radius。既定は CSS の --radius 10）。
pub fn render(p: &Panel, radius: f32, window: &Window) -> AnyElement {
    let r = p.rect;
    let mut head = div().flex().flex_none().items_center().gap(u(8.)).min_h(u(26.)).h(u(26.)).overflow_hidden();
    if let Some(c) = p.dot {
        head = head.child(div().flex_none().size(u(9.)).rounded(u(999.)).bg(hex(c)));
    }
    // スライサーで替えた題の期間の言葉は淡い藍の地（.db-tsw）
    let title = gpui::StyledText::new(p.title.clone()).with_highlights(p.title_mark.clone().map(|r| {
        (r, gpui::HighlightStyle { background_color: Some(hex(pal::INPUT_SOFT)), color: Some(hex(pal::H_INPUT)), ..Default::default() })
    }));
    head = head.child(
        div()
            .flex_shrink(1.)
            .min_w(u(fs::MD * 3.))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(u(fs::MD))
            .line_height(u(19.6))
            .font_weight(FontWeight::BOLD)
            .text_color(hex(pal::INK))
            .child(title),
    );
    if !p.badge.is_empty() {
        head = head.child(slice_badge(p));
    }
    head = head.child(div().flex_1());
    if let Some(w) = &p.warn {
        let mut b = div()
            .flex()
            .flex_shrink(1.)
            .min_w_0()
            .max_w(u((r.w * 0.6).min(12. * 26.)))
            .items_center()
            .gap(u(5.))
            .h(u(22.))
            .pl(u(7.))
            .pr(u(9.))
            .rounded(u(999.))
            .bg(hex(pal::AMBER_SOFT))
            .text_color(hex(pal::AMBER_INK))
            .text_size(u(12.))
            .font_weight(FontWeight::BOLD)
            .hover(|s| s.bg(hex(pal::AMBER_PALE)))
            .child(icon(Icon::Warn, 14., hex(pal::AMBER_INK)));
        // 絵と件数に畳んだ札は縮めない（.db-warnb.is-count）
        b = if w.head.is_empty() { b.flex_none().child(w.count.to_string()) } else { b.child(line(w.head.clone())) };
        if !w.more.is_empty() {
            b = b.child(div().flex_none().font_weight(FontWeight::NORMAL).child(w.more.clone()));
        }
        head = head.child(b);
    }
    let pbtn = |label: &'static str, quiet: bool| {
        let d = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(u(4.))
            .h(u(24.))
            .px(u(9.))
            .rounded(u(6.))
            .border_1()
            .text_size(u(12.))
            .font_weight(FontWeight::BOLD)
            .text_color(hex(pal::H_META))
            .whitespace_nowrap();
        if quiet {
            d.border_color(gpui::transparent_black()).hover(|s| s.border_color(hex(pal::LINE)).bg(hex(pal::SURFACE))).child(label)
        } else {
            d.border_color(hex(pal::LINE))
                .bg(hex(pal::SURFACE))
                .opacity(0.75)
                .hover(|s| s.opacity(1.))
                .child(icon(Icon::Filter, 13., hex(pal::H_META)))
                .child(label)
        }
    };
    head = head.child(pbtn("絞る", false)).child(pbtn("組む", true));

    let mut card = div()
        .absolute()
        .left(u(r.x))
        .top(u(r.y))
        .w(u(r.w))
        .h(u(r.h))
        .flex()
        .flex_col()
        .px(u(12.))
        .py(u(8.))
        .bg(hex(pal::SURFACE))
        .rounded(u(radius))
        .border_1()
        .border_color(hex(pal::LINE_SOFT))
        .shadow(shadow_sm())
        .overflow_hidden();
    if p.emph {
        card = card.child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(u(4.))
                .rounded_tl(u(radius - 1.))
                .rounded_tr(u(radius - 1.))
                .bg(hex(dc::EMPH_BAR)),
        );
    }
    card = card.child(head);
    if !p.sub.is_empty() {
        card = card.child(
            line(p.sub.clone())
                .flex_none()
                .mt(u(-2.))
                .mb(u(2.))
                .ml(u(17.))
                .h(u(16.8))
                .text_size(u(12.))
                .line_height(u(16.8))
                .text_color(hex(pal::MUTED)),
        );
    }
    let body = div().relative().flex_1().min_h_0().overflow_hidden();
    let body = match &p.body {
        Body::Wait => body.child(note("数えています…")),
        Body::Error(e) => body.child(note(&format!("読めませんでした: {e}")).text_color(hex(pal::DANGER))),
        Body::Later(v) => body.child(note(&format!("この形（{v}）は後の段で移します"))),
        Body::Kpi(k) => body.child(kpi(k, p.body_w, p.body_h, window)),
        Body::Bars(b, l) => body.child(bars(b, l)),
        Body::Trend(t) => body.child(trend(t, p.body_w, p.body_h)),
        Body::Board(b, f, ws) => body.child(table::render(b, f, ws)),
    };
    card = card.child(body);
    if !p.foot.is_empty() {
        card = card.child(line(p.foot.clone()).flex_none().text_size(u(fs::XS)).text_color(hex(pal::H_META)));
    }
    card.into_any_element()
}

fn note(t: &str) -> Div {
    div().p(u(8.)).text_size(u(fs::SM)).text_color(hex(pal::MUTED)).child(t.to_string())
}

/// 数字: 数（入るまで 1px ずつ縮める）・単位・添え書き（数の横に 2 行まで）。
fn kpi(k: &Kpi, w: f32, h: f32, window: &Window) -> Div {
    let unit_size = |z: f32| (z * 0.32).max(12.);
    let width = |z: f32| {
        text_w(window, &k.text, z, true)
            + if k.unit.is_empty() { 0. } else { text_w(window, &k.unit, unit_size(z), true) + unit_size(z) * 0.18 }
    };
    let mut z = k.size;
    let (limit_w, limit_h) = if k.row { (w * 0.62, h + 1.) } else { (w - 8., h - if k.meta.is_empty() { 0. } else { 22. } + 1.) };
    // 高さは今の画面と同じく行の高さで見る（.dp-num の line-height: 横に並べる形 1・縦 1.05）。字体の上下の幅〈ascent + descent〉で見ると、
    // Noto Sans CJK JP は 1.45em あり、1280 の 1 段のパネル〈中身の高さ 18.75px〉で数が Web より 4px 小さくなった
    let line_h = if k.row { 1. } else { 1.05 };
    while z > 12. && (width(z) > limit_w || z * line_h > limit_h) {
        z -= 1.;
    }
    let num = div()
        .flex()
        .flex_none()
        .items_baseline()
        .child(
            div()
                .text_size(u(z))
                .line_height(u(z * line_h))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(if k.emph { dc::EMPH_NUM } else { pal::INK }))
                .child(k.text.clone()),
        )
        .when(!k.unit.is_empty(), |d| {
            d.child(
                div()
                    .ml(u(unit_size(z) * 0.18))
                    .text_size(u(unit_size(z)))
                    .font_weight(FontWeight::BOLD)
                    .text_color(hex(pal::MUTED))
                    .child(k.unit.clone()),
            )
        });
    let meta =
        div().flex_1().min_w_0().text_size(u(12.)).line_height(u(16.2)).text_color(hex(pal::MUTED)).line_clamp(2).child(k.meta.clone());
    let box_ = div().size_full().flex();
    if k.row {
        box_.flex_row().items_center().gap(u(14.)).child(num).when(!k.meta.is_empty(), |d| d.child(meta))
    } else {
        box_.flex_col().justify_center().child(num).when(!k.meta.is_empty(), |d| d.child(meta))
    }
}

/// 横棒: 名前（右寄せ・入らなければ「…」）・棒・値の札。
fn bars(b: &Bars, l: &BarLayout) -> Div {
    let mut g = div().size_full().relative();
    if b.empty {
        return g.child(note("当たる行がありません（条件・期間を見直してください）"));
    }
    for (i, r) in b.rows.iter().enumerate() {
        let mid = l.pt + l.rh * (i as f32 + 0.5);
        g = g.child(text_at(r.name.clone(), l.pl - 8., mid + 4., 11., l.pl - 10., Align::End).text_color(hex(dc::AXIS)));
        let bw = l.iw * (r.v / b.max) as f32;
        let by = l.pt + l.rh * i as f32 + (l.rh - l.bh) / 2.;
        g = g.child(rect(l.pl, by, bw, l.bh, hex(r.color)));
        let lab = text_at(r.text.clone(), l.pl + bw + 6., by + l.bh - 2., 11., l.pr + 40., Align::Start);
        g = g.child(if b.strong {
            lab.font_weight(FontWeight::BOLD).text_color(hex(dc::VALUE_INK))
        } else {
            lab.text_color(hex(dc::AXIS))
        });
    }
    g
}

/// 時の縦棒: 縦の目盛りと補助線・棒（不透明度 .82）・底の線・横の札・値の札。
fn trend(t: &Trend, w: f32, h: f32) -> Div {
    let mut g = div().size_full().relative();
    if t.empty {
        return g.child(note("描く行がありません。"));
    }
    let l = t.layout;
    let n = t.days.len();
    let base = l.pt + l.ih;
    for (f, label) in &t.ticks {
        let y = l.pt + l.ih * (1. - f);
        g = g.child(rect(l.pl, y, w - 56. - l.pl, 1., hex(dc::GRID_LINE)));
        g = g.child(text_at(label.clone(), l.pl - 6., y + 4., 11., l.pl - 8., Align::End).text_color(hex(dc::AXIS)));
    }
    let slot = l.iw / n.max(1) as f32;
    let every = t.days.iter().skip(1).position(|d| !d.tick.is_empty()).map(|i| i + 1).unwrap_or(n.max(1));
    for (i, d) in t.days.iter().enumerate() {
        let x = l.x(i, n);
        if d.v != 0. {
            let y = l.pt + l.ih * (1. - (d.v / t.max) as f32);
            g = g.child(rect(x - l.bw / 2., y, l.bw, base - y, alpha(t.color, 0.82)));
            if !d.label.is_empty() {
                let lw = d.label.chars().count() as f32 * 6.4 + 4.;
                g = g.child(
                    text_at(d.label.clone(), x, y - 5., 11., lw + 8., Align::Middle)
                        .font_weight(FontWeight::BOLD)
                        .text_color(hex(dc::VALUE_INK)),
                );
            }
        }
        if !d.tick.is_empty() {
            g = g.child(
                text_at(d.tick.clone(), x, h - l.pb + 16., 11., (slot * every as f32 - 4.).max(8.), Align::Middle)
                    .text_color(hex(dc::AXIS)),
            );
        }
    }
    g.child(rect(l.pl, base, w - l.pr - l.pl, 1., hex(dc::BASE_LINE)))
}
