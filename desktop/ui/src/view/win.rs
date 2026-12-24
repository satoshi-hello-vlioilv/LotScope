//! 稼働のガントの、題の横の札（全体の稼働率・区間なし）と、添え書きの行の右の横の範囲の札・範囲を決める面（段 G2c-4f）。
//! 見せる物は model::win が決めていて、ここは描いて、押した札の名前を渡すだけ。

use super::dash::{Dashboard, Fields, PopAct};
use super::pop::{press, MonthKey};
use crate::model::win::{Badge, Bar, Chip, Item, WinPop, GAP, LEFT, ROW_H};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{chip_box, hex, icon, line, pop_box, select_box, select_list, select_opt, text_field, Icon};
use gpui::prelude::*;
use gpui::{div, relative, AnyElement, Context, Div, FontWeight, SharedString};

/// 札の地・枠・字（.og-badge・.og-nbadge）
const RATE: (u32, u32, u32) = (0xeef1f3, 0xc9d1d6, 0x4a5a63);
const NO_END: (u32, u32, u32) = (0xfdf0dc, 0xd9a55a, 0x7a4310);
/// 静かな小札（.og-nbadge.is-plain: --plain-soft・--line・--plain-ink）
const PLAIN: (u32, u32, u32) = (pal::PLAIN_SOFT, pal::LINE, pal::PLAIN_INK);

/// 題の横の札。
pub fn badges(b: &Badge) -> Vec<Div> {
    let pill = |c: (u32, u32, u32)| {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(u(6.))
            .h(u(22.))
            .px(u(10.))
            .rounded(u(999.))
            .border_1()
            .border_color(hex(c.1))
            .bg(hex(c.0))
            .text_size(u(12.))
            .text_color(hex(c.2))
            .whitespace_nowrap()
    };
    let [_, rate, sum, _] = &b.rate;
    let mut out = vec![pill(RATE)
        .child(div().text_color(hex(pal::MUTED)).child(b.name().to_string()))
        .child(div().text_size(u(16.)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::INK)).child(rate.clone()))
        .when(!b.short.0, |d| d.child(sum.clone()))];
    if let Some([n, who, _]) = &b.no_end {
        out.push(
            pill(NO_END).ml(u(4.)).child(div().font_weight(FontWeight::BOLD).child(n.clone())).when(!b.short.1, |d| d.child(who.clone())),
        );
    }
    // ロットの流れの注意の小札。数えていないことの知らせだけの札は静かな色で
    for w in &b.warns {
        let c = if w.plain { PLAIN } else { NO_END };
        out.push(pill(c).ml(u(4.)).font_weight(FontWeight::BOLD).child(b.warn_text(w).to_string()));
    }
    out
}

/// 札 1 つ（.ow-chips .ds-chip: 高さ 24・左右の余白 8・字 12）。
fn chip(c: &Chip, px: f32) -> Div {
    let d = chip_box(c.on).h(u(24.)).px(u(px)).text_size(u(12.)).child(c.text.clone());
    let d = if c.caret { d.child(div().ml(u(5.)).font_weight(FontWeight::NORMAL).child("▾")) } else { d };
    // 面が開いている札（藍緑の枠を 2px に）
    if c.open {
        let ring = gpui::BoxShadow {
            color: hex(pal::H_INPUT),
            offset: gpui::point(gpui::px(0.), gpui::px(0.)),
            blur_radius: gpui::px(0.),
            spread_radius: u(if c.on { 2. } else { 1. }),
            inset: false,
        };
        let d = d.shadow(vec![ring]);
        // 選んだ札は同じ藍で（白い 1 本を挟んで、押した形と見分ける）
        return if c.on { d.border_color(hex(pal::SURFACE)) } else { d.border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)) };
    }
    d
}

/// 添え書きの行（左に添え書き・右に横の範囲の札）。press は押せるようにする係（札・名前）。
pub fn row(meta: &str, bar: &Bar, ink: u32, mut press: impl FnMut(Div, &str) -> (AnyElement, SharedString)) -> Div {
    let word = |t: &str| div().flex_none().font_weight(FontWeight::BOLD).child(t.to_string());
    let mut chips = div().flex().flex_none().items_center().gap(u(6.));
    for i in &bar.items {
        chips = chips.child(match i {
            Item::Label(t, _) => word(t),
            Item::Sep => div().flex_none().w(u(1.)).h(u(16.)).mx(u(4.)).bg(hex(pal::LINE)),
            Item::Chips(cs) => {
                let mut r = Row::new(div().flex().flex_none().gap(u(3.)));
                for c in cs {
                    let (el, id) = press(chip(c, 8.), &c.key);
                    r = r.child(el, Some(id));
                }
                r.done()
            }
        });
    }
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(GAP))
        .ml(u(LEFT))
        .h(u(ROW_H - 4.))
        .mb(u(4.))
        .text_size(u(12.))
        .text_color(hex(ink))
        .child(line(meta.to_string()).flex_shrink(1.))
        .child(chips)
}

/// 範囲を決める面（.ow-pop: 幅 440・余白 12 と 14・間 9）。変えるとすぐ効く。
pub fn pop(v: &WinPop, f: &Fields, cx: &mut Context<Dashboard>) -> Div {
    let label = |t: &str| {
        div().flex_none().w(u(84.)).text_size(u(12.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(t.to_string())
    };
    let chips = |cs: &[Chip], px: f32, cx: &mut Context<Dashboard>| {
        let mut r = Row::new(div().flex().gap(u(3.)));
        for c in cs {
            let id = probe::id("ow-pop", Some(&c.key));
            r = r.child(press(chip(c, px), id.clone(), PopAct::Win(c.key.clone()), cx), Some(id));
        }
        r.done()
    };
    let mut body = pop_box(440.).px(u(14.)).py(u(12.)).gap(u(9.)).child(
        div()
            .flex()
            .items_center()
            .gap(u(10.))
            .child(div().text_size(u(14.)).font_weight(FontWeight::BOLD).child(v.title))
            .child(div().text_size(u(12.)).text_color(hex(pal::MUTED)).child("この PC の見え方（保存しません）")),
    );
    for (name, cs) in &v.rows {
        body = body.child(div().flex().items_center().gap(u(8.)).min_h(u(30.)).child(label(name)).child(chips(cs, 8., cx)));
    }
    for e in &v.edges {
        let st = if e.key == "from" { &f.from } else { &f.to };
        let (did, hid) = (probe::id("ow-d", Some(e.key)), probe::id("ow-hh", Some(e.key)));
        let cal_id = probe::id("ow-cal", Some(e.key));
        // 日の欄の右の端に暦を開く絵（打っても、暦から選んでもよい）
        let sch = div()
            .absolute()
            .right(u(3.))
            .top(u(3.))
            .flex()
            .items_center()
            .justify_center()
            .size(u(22.))
            .rounded(u(5.))
            .when(e.cal.is_some(), |d| d.bg(hex(pal::INPUT_SOFT)))
            .hover(|s| s.bg(hex(pal::INPUT_SOFT)))
            .child(icon(Icon::Sch, 15., hex(pal::H_INPUT)));
        let sch = press(sch, cal_id.clone(), PopAct::Win(cal_id.to_string()), cx);
        let date = Row::new(div().relative().flex_none())
            .child(text_field(st, 28., 13., f.focused == Some(st.entity_id())).w(u(130.)), None)
            .child(sch, Some(cal_id))
            .done();
        let hour = press(
            select_box(e.time.clone(), e.open)
                .h(u(28.))
                .border_color(hex(if e.open { pal::H_XFER } else { pal::EDIT_LINE }))
                .bg(hex(pal::EDIT_FIELD)),
            hid.clone(),
            PopAct::Win(hid.to_string()),
            cx,
        );
        let mut col = Row::new(div().flex().flex_col().gap(u(4.)).w(u(84.))).child(hour, Some(hid.clone()));
        if e.open {
            let mut list = Row::new(div().flex().flex_col());
            for h in 0..24 {
                let id: SharedString = format!("opt:{hid}|{h}").into();
                let opt = press(select_opt(format!("{h}:00"), e.time == format!("{h}:00")), id.clone(), PopAct::Win(id.to_string()), cx);
                list = list.child(opt, Some(id));
            }
            let list = select_list().id("ow-hours").max_h(u(200.)).overflow_y_scroll().child(list.done());
            col = col.child(list, None);
        }
        let inputs = Row::new(div().flex().items_start().gap(u(8.))).child(date, Some(did)).child(col.done(), None).done();
        body = body.child(
            div()
                .flex()
                .items_start()
                .gap(u(8.))
                .child(label(e.name).mt(u(5.)))
                .child(div().flex().flex_col().gap(u(5.)).child(inputs).child(chips(&e.steps, 7., cx))),
        );
        if let Some(c) = &e.cal {
            let wire = |d: Div, k: MonthKey, cx: &mut Context<Dashboard>| {
                let id = match k {
                    MonthKey::Step(n) => probe::id("ow-calm", Some(&n.to_string())),
                    MonthKey::Day(day) => probe::id("ow-day", Some(day)),
                };
                (press(d, id.clone(), PopAct::Win(id.to_string()), cx), id)
            };
            let [head, grid] = super::pop::month(c, wire, cx);
            body = body.child(div().ml(u(92.)).w(u(276.)).child(head).child(grid));
        }
    }
    // 見本の帯: 範囲の中の「いま」の位置
    // 「いま」の印は帯の枠より上に描く（枠の子にすると、枠の線が印を切る）
    let track = div().size_full().rounded(u(4.)).border_1().border_color(hex(pal::LINE)).bg(hex(pal::LINE_SOFT));
    let mut bar = div().relative().h(u(8.)).child(track);
    if let Some(at) = v.at {
        bar = bar.child(div().absolute().top(u(-5.)).bottom(u(-5.)).left(relative(at as f32)).ml(u(-1.)).w(u(2.)).bg(hex(pal::DANGER)));
    }
    body.child(
        div()
            .flex()
            .flex_col()
            .gap(u(6.))
            .pt(u(4.))
            .child(bar)
            .child(div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(v.say.clone())),
    )
}
