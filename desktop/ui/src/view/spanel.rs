//! パネルのスライサーを描く（.sp-*: 頭の数と「× 選びを外す」・値の札の並び・効く先の 1 行）。値と大きさは model::spanel が決める。

use super::look::Ink;
use super::panel::{Hit, Nums};
use crate::model::spanel::{Card, Spanel, GAP};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{hex, line};
use gpui::prelude::*;
use gpui::{div, relative, Div, FontWeight, SharedString};

/// 札の線・地・量の棒（.sp-v の #c9d6e2・.sp-v.is-out の #f6f8fa・.sp-v i の #9db6cc と、選んだ札の棒 #9fc0df・数 #e4ecf4）
const LINE: u32 = 0xc9d6e2;
const OUT_BG: u32 = 0xf6f8fa;
const BAR: u32 = 0x9db6cc;
const ON_BAR: u32 = 0x9fc0df;
const ON_NUM: u32 = 0xe4ecf4;

fn card(c: &Card, h: f32) -> Div {
    let (bg, edge, ink, num, bar) = match (c.on, c.out) {
        (true, _) => (pal::H_INPUT, pal::H_INPUT, pal::ON_FILL, ON_NUM, ON_BAR),
        (_, true) => (OUT_BG, LINE, pal::H_META, pal::H_META, BAR),
        _ => (pal::SURFACE, LINE, pal::INK, pal::H_META, BAR),
    };
    div()
        .relative()
        .flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(u(8.))
        .h(u(h))
        .px(u(10.))
        .rounded(u(7.))
        .border_1()
        .border_color(hex(edge))
        .bg(hex(bg))
        .text_size(u(13.))
        .text_color(hex(ink))
        .overflow_hidden()
        .hover(|s| s.border_color(hex(pal::H_INPUT)))
        .child(line(c.label.clone()).flex_1())
        .child(div().flex_none().text_color(hex(num)).child(c.num.clone()))
        .child(
            div()
                .absolute()
                .left_0()
                .bottom_0()
                .h(u(3.))
                .w(relative(c.pct / 100.))
                .bg(hex(bar))
                .rounded_bl(u(6.))
                .when(c.pct > 99., |d| d.rounded_br(u(6.))),
        )
}

pub fn render(v: &Spanel, ink: Ink, nums: &mut Nums) -> Div {
    let id = nums.panel.to_string();
    if v.cards.is_empty() {
        return super::panel::note("値がありません（データ・条件を見直してください）", ink);
    }
    // 夜の枠では藍の字が沈むので、枠の字の色で
    let link = if ink.surface == pal::SURFACE { pal::H_INPUT } else { ink.ink };
    let (n, rest) = v.head();
    let mut head = Row::new(div().flex().flex_none().items_center().h(u(20.)).text_size(u(12.)).text_color(hex(ink.meta)))
        .child(div().flex_none().font_weight(FontWeight::BOLD).text_color(hex(link)).child(n), None)
        .child(line(rest), None)
        .child(div().flex_1(), None);
    if v.picked > 0 {
        let name = probe::id("db-spclear", Some(&id));
        let b = div()
            .flex_none()
            .px(u(4.))
            .py(u(2.))
            .font_weight(FontWeight::BOLD)
            .text_color(hex(link))
            .hover(|s| s.underline())
            .child("× 選びを外す");
        head = head.child((nums.hook)(b, Hit::Spv(None), &name), Some(name));
    }
    let mut list =
        div().id(SharedString::from(format!("sp-list-{id}"))).flex().flex_col().flex_shrink(1.).min_h_0().gap(u(GAP)).overflow_y_scroll();
    for cs in v.cards.chunks(v.cols) {
        let mut row = Row::new(div().flex().flex_none().gap(u(GAP)));
        for c in cs {
            let name = probe::id("db-spv", Some(&format!("{id}:{}", c.value)));
            // 押せる枠（札の幅いっぱい）
            let el = (nums.hook)(div().flex().flex_1().min_w_0().child(card(c, v.h)), Hit::Spv(Some(c.value.clone())), &name);
            row = row.child(el, Some(name));
        }
        if cs.len() < v.cols {
            row = row.child(div().flex_1(), None);
        }
        list = list.child(row.done());
    }
    let out = div().flex().flex_col().size_full().gap(u(GAP)).child(head.done()).child(list);
    if v.foot.is_empty() {
        return out;
    }
    out.child(line(v.foot.clone()).flex_none().mt_auto().h(u(16.)).line_height(u(16.)).text_size(u(12.)).text_color(hex(ink.muted)))
}
