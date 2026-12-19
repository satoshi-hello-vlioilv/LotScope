//! 組む所の ④ 置き方（段 G2c-3b。今の画面の dashboard-editor.js の kpiLayHtml と .de-kth の見本）: 値の並べ方（主と添え・左右に 2 つ・
//! 上下に 2 つ）と期間・元の置き場（期間を下・期間を上・横 1 列）を、小さな見本の札で 1 つずつ選ぶ。選んだ置き方がパネルに入りきらないときは、
//! 直し方の知らせ（.de-knote）。決まり（札・知らせの字）は model::kpilay が持ち、ここは描いて押した物を DeAct につなぐ。

use super::compose::{hint_small, press, Cx, DeAct};
use super::Dashboard;
use crate::model::kpilay::KLay;
use crate::model::look::Chip;
use crate::probe::{self, Row};
use crate::theme::u;
use crate::widgets::{alpha, hex};
use gpui::prelude::*;
use gpui::{div, AnyElement, Div, FontWeight};

/// 札の縁・選んだ札の縁と外の輪（.de-kth: #c9d4de・.on: #3f6591 と 2px の #c9dbef）・字（#24384d）。
const TH_LINE: u32 = 0xc9d4de;
const TH_ON: u32 = 0x3f6591;
const TH_RING: u32 = 0xc9dbef;
const TH_INK: u32 = 0x24384d;
/// 見本の地（.de-kmini: #f3f6f9）・添えの字（#5d6b78）・左右の仕切り（#b9c5d0）。
const MINI_BG: u32 = 0xf3f6f9;
const MINI_SUB: u32 = 0x5d6b78;
const MINI_RULE: u32 = 0xb9c5d0;
/// 段の名前（.de-kcap: 12px・#3b4652・太め）。
const CAP: u32 = 0x3b4652;
/// きつい形の知らせ（.de-knote: 地 #fff6e0・縁 #e8c77a・字 #5b4310）。
const NOTE_BG: u32 = 0xfff6e0;
const NOTE_LINE: u32 = 0xe8c77a;
const NOTE_INK: u32 = 0x5b4310;

/// 見本の中の主の数（b: 15px 太字）と添えの字（i: 11px）。
fn b(t: &str) -> Div {
    div().text_size(u(15.)).line_height(u(15.)).font_weight(FontWeight::BOLD).child(t.to_string())
}
fn i(t: &str) -> Div {
    div().text_size(u(11.)).line_height(u(13.)).text_color(hex(MINI_SUB)).child(t.to_string())
}

/// 見本の絵（段の鍵 k と札の鍵 v ごと。今の画面の .de-kth-<k>-<v> .de-kmini）。
fn mini(k: &str, v: &str) -> Div {
    let m = div().flex().items_center().justify_center().w_full().h(u(40.)).rounded(u(4.)).bg(hex(MINI_BG));
    match (k, v) {
        ("kpair", "side") => m.gap(u(6.)).child(b("88")).child(b("12").pl(u(8.)).border_l_1().border_color(hex(MINI_RULE))),
        ("kpair", "stack") => m.flex_col().gap(u(1.)).child(b("88")).child(b("12")),
        ("kpair", _) => m.gap(u(6.)).child(b("88")).child(i("12").self_end().mb(u(9.))),
        ("kmeta", "top") => m.flex_col().gap(u(1.)).child(i("期間")).child(b("88")),
        ("kmeta", "row") => m.gap(u(6.)).child(b("88")).child(i("期間")),
        _ => m.flex_col().gap(u(1.)).child(b("88")).child(i("期間")),
    }
}

impl Dashboard {
    /// ④ の中身: 段の名前・3 つの札（2 段）・きつい形の知らせ。
    pub(super) fn de_klay(&mut self, k: &KLay, cx: &mut Cx) -> Div {
        let cap = |t: &str, sub: Option<&str>| {
            div()
                .flex()
                .items_baseline()
                .gap(u(4.))
                .mt(u(2.))
                .mb(u(4.))
                .text_size(u(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(hex(CAP))
                .child(t.to_string())
                .when_some(sub, |d, s| d.child(hint_small(s)))
        };
        let mut out = div()
            .flex()
            .flex_col()
            .child(cap("値の並べ方", (!k.two).then_some("（値が 2 つ以上のとき）")))
            .child(self.klay_row("kpair", &k.pair, !k.two, cx))
            .child(cap("期間・元の置き場", None))
            .child(self.klay_row("kmeta", &k.meta, false, cx));
        if !k.note.is_empty() {
            out = out.child(
                div()
                    .id("deKNote")
                    .mt(u(-2.))
                    .mb(u(8.))
                    .px(u(8.))
                    .py(u(6.))
                    .rounded(u(6.))
                    .border_1()
                    .border_color(hex(NOTE_LINE))
                    .bg(hex(NOTE_BG))
                    .text_size(u(12.))
                    .line_height(u(12. * 1.45))
                    .text_color(hex(NOTE_INK))
                    .child(k.note.clone()),
            );
        }
        out
    }

    /// 1 段の札（.de-kthumbs: 3 つを同じ幅で・間 8・下 8）。two_only の段は、主と添え〈鍵 ""〉の他を押せない（値が 1 つのとき。
    /// 今の画面の札の title〈kpilay::NEED_TWO〉の代わりに、段の名前の添え書きが理由を見せる）。
    fn klay_row(&mut self, key: &'static str, chips: &[Chip], two_only: bool, cx: &mut Cx) -> AnyElement {
        let mut row = Row::new(div().flex().gap(u(8.)).mb(u(8.)));
        for c in chips {
            let off = two_only && !c.key.is_empty();
            let th = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(u(4.))
                .p(u(6.))
                .rounded(u(8.))
                .border_1()
                .border_color(hex(if c.on { TH_ON } else { TH_LINE }))
                .bg(hex(0xffffff))
                .text_color(hex(TH_INK))
                .when(c.on, |d| {
                    d.shadow(vec![gpui::BoxShadow {
                        color: alpha(TH_RING, 1.),
                        offset: gpui::point(u(0.), u(0.)),
                        blur_radius: u(0.),
                        spread_radius: u(2.),
                        inset: false,
                    }])
                })
                .when(off, |d| d.opacity(0.45))
                .child(mini(key, &c.key))
                .child(div().text_size(u(12.)).whitespace_nowrap().child(c.name.clone()));
            let id = probe::id(&format!("de-{key}"), Some(if c.key.is_empty() { "def" } else { &c.key }));
            let el: AnyElement = if off {
                th.into_any_element()
            } else {
                press(th.hover(|s| s.border_color(hex(TH_ON))), &id, DeAct::Fmt(key, c.key.clone()), cx).into_any_element()
            };
            row = row.child(el, Some(id));
        }
        row.done().into_any_element()
    }
}
