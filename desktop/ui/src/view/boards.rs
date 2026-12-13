//! ダッシュボードを選ぶ面（今の画面の .db-pickpop: 上に「いま開いている」・左に ① セット・右に ② ダッシュボード）。
//! 中身は見せる値（model::boards::BoardPop）で決まっていて、ここは描いて、押した物の名前（data-* の印と同じ字）を
//! Dashboard::pop_act（PopAct::Key）に渡すだけ。

use super::dash::{Dashboard, PopAct};
use super::pop::press;
use crate::model::boards::{BoardPop, Btn, Group, Line};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{hex, icon, line, pop_acts, pop_box, pop_head, Icon};
use gpui::prelude::*;
use gpui::{div, Context, Div, FontWeight};

type Cx<'a> = Context<'a, Dashboard>;

/// 面の幅（.db-pickpop:has(> .db-pcol): min(780px, 100vw − 24px)）。
pub fn width(win_w: f32) -> f32 {
    780_f32.min(win_w - 24.)
}

pub fn render(b: &BoardPop, win_w: f32, cx: &mut Cx) -> Div {
    let now = div()
        .flex()
        .items_center()
        .gap(u(8.))
        .mt(u(-2.))
        .mb(u(10.))
        .px(u(10.))
        .py(u(6.))
        .rounded(u(8.))
        .bg(hex(pal::INPUT_SOFT))
        .text_size(u(12.5))
        .text_color(hex(pal::MUTED))
        .child("いま開いている")
        .child(div().text_size(u(14.)).font_weight(FontWeight::BOLD).text_color(hex(pal::INK)).child(b.now_set.clone()))
        .child(div().text_color(hex(pal::FAINT)).child("›"))
        .child(div().text_size(u(14.)).font_weight(FontWeight::BOLD).text_color(hex(pal::INK)).child(b.now_name.clone()));

    // ① セット
    let mut left =
        div().flex().flex_col().gap(u(8.)).flex_1().min_w_0().child(pop_head("① セット（束）", "束にして、道具の行のタブで切り替えます"));
    for g in &b.sets {
        left = left.child(group(g, cx));
    }
    if !b.set_acts.is_empty() {
        let mut acts = Row::new(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(u(6.))
                .px(u(8.))
                .py(u(6.))
                .rounded(u(8.))
                .border_1()
                .border_color(hex(pal::LINE_SOFT))
                .bg(hex(pal::SURFACE_2)),
        );
        if !b.set_for.is_empty() {
            acts = acts.child(div().w_full().text_size(u(12.5)).font_weight(FontWeight::BOLD).child(b.set_for.clone()), None);
        }
        for x in &b.set_acts {
            acts = acts.child(button(x, true, cx), x.on.then(|| x.key.clone().into()));
        }
        left = left.child(acts.done());
    }
    let save = Btn { key: "db-setsave".into(), label: "＋ セットとして保存…".into(), on: true, danger: false, armed: false };
    left = left.child(Row::new(pop_acts()).child(button(&save, false, cx), Some(probe::id("db-setsave", None))).done());

    // ② ダッシュボード
    let mut right = div()
        .flex()
        .flex_col()
        .gap(u(8.))
        .flex_1()
        .min_w_0()
        .pl(u(16.))
        .border_l_1()
        .border_color(hex(pal::LINE_SOFT))
        .child(pop_head(b.title.clone(), "★＝最初に開く物（先にある★が勝ちます）"));
    for g in &b.boards {
        right = right.child(group(g, cx));
    }
    let mut acts = Row::new(pop_acts());
    for x in &b.acts {
        acts = acts.child(button(x, false, cx), Some(x.key.clone().into()));
    }
    right = right.child(acts.done());
    if !b.hidden.is_empty() {
        let mut hid = Row::new(div().flex().flex_col().gap(u(3.))).child(scope_label("外した組み込み"), None);
        for h in &b.hidden {
            let back = Btn { key: format!("db-unhide={}", h.id), label: "戻す".into(), on: h.ok, danger: false, armed: false };
            let row = div()
                .flex()
                .items_center()
                .gap(u(8.))
                .px(u(8.))
                .py(u(4.))
                .child(div().text_size(u(13.)).font_weight(FontWeight::BOLD).child(h.name.clone()))
                .child(div().flex_1().text_size(u(12.)).text_color(hex(pal::MUTED)).child(h.from.clone()))
                .child(Row::new(div()).child(button(&back, false, cx), h.ok.then(|| back.key.clone().into())).done());
            hid = hid.child(row, None);
        }
        right = right.child(hid.done());
    }

    pop_box(width(win_w)).gap(u(0.)).child(now).child(div().flex().items_start().gap(u(18.)).child(left).child(right))
}

/// 置き場の見出し（.tpa-sch: 印と名前・「直せる」人）。名前が空なら見出しなし。
fn group(g: &Group, cx: &mut Cx) -> Div {
    let mut d = Row::new(div().flex().flex_col().gap(u(3.)));
    if !g.scope.is_empty() {
        let mark = match g.scope.as_str() {
            "me" => Icon::Me,
            "all" => Icon::All,
            _ => Icon::Lock,
        };
        let head = div()
            .flex()
            .items_baseline()
            .gap(u(10.))
            .px(u(2.))
            .pt(u(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(u(5.))
                    .text_size(u(12.))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .text_color(hex(pal::H_META))
                    .child(icon(mark, 15., hex(pal::H_META)))
                    .child(g.name.clone()),
            )
            .child(
                div()
                    .flex()
                    .gap(u(4.))
                    .text_size(u(11.5))
                    .text_color(hex(pal::MUTED))
                    .child(div().font_weight(FontWeight::BOLD).text_color(hex(pal::H_META)).child("直せる"))
                    .child(g.edit.clone()),
            );
        d = d.child(head, None);
    }
    for r in &g.rows {
        d = d.child(row(r, cx), Some(r.key.clone().into()));
    }
    d.done()
}

fn scope_label(t: &'static str) -> Div {
    div().px(u(2.)).pt(u(2.)).text_size(u(11.5)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::MUTED)).child(t)
}

/// 行（.db-li: 高さ 32・選んでいる物は薄い藍の地と枠。セットは中のダッシュボードの名前を 2 段目に）。
fn row(r: &Line, cx: &mut Cx) -> gpui::Stateful<Div> {
    let mut top = div()
        .flex()
        .items_center()
        .gap(u(8.))
        .w_full()
        .child(line(r.name.clone()).text_size(u(13.5)).font_weight(FontWeight::BOLD).flex_shrink(1.));
    if !r.star.is_empty() {
        let c = if r.star_off { pal::DISABLED } else { pal::WARN_INK };
        top = top.child(div().flex_none().text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(c)).child(r.star.clone()));
    }
    if r.swap {
        top = top.child(
            div()
                .flex_none()
                .ml(u(6.))
                .px(u(7.))
                .rounded(u(999.))
                .border_1()
                .border_color(hex(0x9fb0c6))
                .text_size(u(11.5))
                .font_weight(FontWeight::BOLD)
                .line_height(u(18.))
                .text_color(hex(0x24446a))
                .child("組み込みと入れ替え"),
        );
    }
    if r.inset {
        top = top.child(
            div()
                .flex_none()
                .ml(u(6.))
                .px(u(5.))
                .rounded(u(4.))
                .border_1()
                .border_color(hex(0xb7c7da))
                .bg(hex(0xe6edf5))
                .text_size(u(11.))
                .font_weight(FontWeight::BOLD)
                .line_height(u(16.))
                .text_color(hex(0x24446a))
                .child("タブ"),
        );
    }
    top = top.child(div().ml_auto().flex_none().text_size(u(12.)).text_color(hex(pal::MUTED)).child(r.small.clone()));
    let mut d =
        div().flex().flex_col().justify_center().min_h(u(32.)).px(u(8.)).rounded(u(7.)).border_1().text_color(hex(pal::INK)).child(top);
    if !r.inner.is_empty() {
        d = d.py(u(4.)).child(line(r.inner.clone()).text_size(u(11.5)).text_color(hex(pal::MUTED)));
    }
    d = if r.on {
        d.bg(hex(pal::INPUT_SOFT)).border_color(hex(0xb9cde2))
    } else {
        d.border_color(gpui::transparent_black()).hover(|s| s.bg(hex(pal::SURFACE_3)))
    };
    press(d, r.key.clone().into(), PopAct::Key(r.key.clone()), cx)
}

/// 面のボタン（.pv-btn: 高さ 28・枠・角 7・字 12.5 太字。消す物は下線の赤い字〈確かめの段は赤い地〉・押せない物は静か）。
/// quiet: セットの操作の段（押せない物は薄く〈.db-setacts .pv-btn[disabled]〉）。
fn button(b: &Btn, quiet: bool, cx: &mut Cx) -> gpui::AnyElement {
    let base = div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(28.))
        .px(u(10.))
        .rounded(u(7.))
        .text_size(u(12.5))
        .font_weight(FontWeight::BOLD)
        .child(b.label.clone());
    let d = if b.danger && !b.armed {
        base.ml_auto().text_size(u(13.)).underline().text_color(hex(0xa3322a))
    } else if b.danger {
        base.border_1().border_color(hex(0xc0392b)).bg(hex(0xfbe7e3)).text_color(hex(0x8a2a1c))
    } else if !b.on {
        let d = base
            .border_1()
            .border_color(hex(pal::LINE_SOFT))
            .bg(hex(pal::SURFACE_4))
            .font_weight(FontWeight::MEDIUM)
            .text_color(hex(pal::DISABLED));
        if quiet {
            d.opacity(0.45)
        } else {
            d
        }
    } else {
        base.border_1()
            .border_color(hex(pal::LINE))
            .bg(hex(pal::SURFACE))
            .hover(|s| s.border_color(hex(pal::H_INPUT)).text_color(hex(pal::H_INPUT)))
    };
    if b.on {
        press(d, b.key.clone().into(), PopAct::Key(b.key.clone()), cx).into_any_element()
    } else {
        d.into_any_element()
    }
}
