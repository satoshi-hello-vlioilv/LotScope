//! ロットの流れの下の段から開く面（段 G2c-4h-3）: ロットの一覧と色分けの面。

use super::dash::Dashboard;
use crate::model::lotflow::face::{Colors, Face, List, Way};
use crate::model::lotflow::pick::Press;
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{hex, line, pop_box};
use gpui::prelude::*;
use gpui::{div, Context, Div, FontWeight, SharedString};

type Cx<'a> = Context<'a, Dashboard>;

/// 面の中で押した物
#[derive(Clone, Debug)]
enum Go {
    Lot(String),
    Color(String),
    /// 区分の列を式で作る（組む所を開き、計算列を作る面も開く）
    Calc,
}

fn press(d: Div, id: SharedString, go: Go, cx: &mut Cx) -> gpui::Stateful<Div> {
    d.id(id).cursor_pointer().on_click(cx.listener(move |me: &mut Dashboard, _: &gpui::ClickEvent, _, cx| {
        let Some((panel, _)) = me.lot_face_close(cx) else { return };
        match &go {
            Go::Lot(k) => me.lot_press(&panel, Press::One(k.clone()), cx),
            Go::Color(c) => me.lot_color(&panel, c, cx),
            Go::Calc => me.lot_calc(&panel, cx),
        }
    }))
}

pub fn render(f: &Face, cx: &mut Cx) -> Div {
    match f {
        Face::List(l) => list(l, cx),
        Face::Color(c) => colors(c, cx),
    }
}

fn list(l: &List, cx: &mut Cx) -> Div {
    let mut rows = Row::new(div().flex().flex_col().px(u(4.)).py(u(4.)));
    for r in &l.rows {
        let d = div().flex().flex_none().items_center().gap(u(8.)).h(u(24.)).px(u(6.)).rounded(u(4.));
        let d = d.hover(|s| s.bg(hex(pal::SURFACE_4))).child(div().flex_none().size(u(10.)).rounded(u(2.)).bg(hex(r.color)));
        let d = d.child(div().flex_1().min_w_0().font_weight(FontWeight::BOLD).child(line(r.name.clone())));
        let d = d.child(div().flex_none().text_size(u(11.)).text_color(hex(pal::MUTED)).child(r.lt.clone()));
        // 行はキーで名指す（何番目かは、入る札の数＝PC の字体で替わる）
        let id = probe::id("lg-row", Some(&r.key.replace('\u{1f}', " ")));
        rows = rows.child(press(d, id.clone(), Go::Lot(r.key.clone()), cx), Some(id));
    }
    // 高さは 9 行と 3 分の 2: のぞく行が、続きのあることを言う
    let head = div().px(u(10.)).py(u(6.)).border_b_1().border_color(hex(pal::LINE)).font_weight(FontWeight::BOLD);
    let body = div().id("lg-rows").max_h(u(236.)).overflow_y_scroll().child(rows.done());
    // 影と角は今の画面の .lg-rest（すぐ下に札の段があるので、ほかの面より狭い影）
    let shade = crate::widgets::drop_shadow(0., 6., 18., crate::widgets::alpha(0x0c2230, 0.22));
    pop_box(340.).p_0().gap_0().rounded(u(6.)).shadow(vec![shade]).text_size(u(12.5)).child(head.child(l.head.clone())).child(body)
}

fn colors(c: &Colors, cx: &mut Cx) -> Div {
    let soft = hex(pal::LINE_SOFT);
    let way = |w: &Way, cx: &mut Cx| {
        let on = w.on;
        let dot = div().flex_none().size(u(12.)).rounded(u(999.));
        let dot = if on { dot.border(u(4.)).border_color(hex(pal::INFO_INK)) } else { dot.border(u(1.5)).border_color(hex(pal::MUTED)) };
        let name = div().flex_1().min_w_0().line_height(u(17.)).when(on, |d| d.font_weight(FontWeight::BOLD)).child(w.name.clone());
        let name = name.when(!w.sub.is_empty(), |d| {
            d.child(div().text_size(u(11.5)).font_weight(FontWeight::NORMAL).text_color(hex(pal::MUTED)).child(w.sub))
        });
        let mut d = div().flex().flex_none().items_center().gap(u(8.)).min_h(u(28.)).px(u(14.)).py(u(3.));
        d = d.hover(|s| s.bg(hex(pal::SURFACE_4))).child(dot).child(name);
        if !w.colors.is_empty() {
            let sw = w.colors.iter().map(|c| div().size(u(10.)).rounded(u(2.)).bg(hex(*c)));
            d = d.child(div().flex().flex_none().gap(u(2.)).children(sw));
        }
        let id = probe::id("lc-pick", Some(&w.v));
        (press(d, id.clone(), Go::Color(w.v.clone()), cx), Some(id))
    };
    let head = |t: &str| {
        div().px(u(14.)).pb(u(4.)).text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(t.to_string())
    };
    let sec = || div().flex().flex_col().pt(u(7.)).pb(u(5.));
    let fill = |d: Div, title: &str, ws: &[Way], cx: &mut Cx| {
        let mut r = Row::new(d);
        if !title.is_empty() {
            r = r.child(head(title), None);
        }
        for w in ws {
            let (el, id) = way(w, cx);
            r = r.child(el, id);
        }
        r.done()
    };
    let mut top = Row::new(div().flex().items_center().px(u(14.)).pt(u(2.)).pb(u(7.)).border_b_1().border_color(soft))
        .child(div().flex_1().text_size(u(13.5)).font_weight(FontWeight::BOLD).child("ロットの色分け"), None);
    if let Some((v, t)) = &c.back {
        let d = div().flex_none().text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(pal::INFO_INK));
        let d = d.hover(|s| s.underline()).child(t.clone());
        top = top.child(press(d, "lc-back".into(), Go::Color(v.clone()), cx), Some("lc-back".into()));
    }
    let left = div().flex().flex_col().flex_1().min_w_0();
    let left = left.child(fill(sec().border_b_1().border_color(soft), "キーと工程", &c.keys, cx));
    let left = left.child(fill(sec(), "ロットの状態", &c.state, cx));
    let note = |t: &'static str| div().px(u(14.)).py(u(3.)).text_color(hex(pal::MUTED)).child(t);
    let cols = match &c.cols {
        None => note("列を読んでいます…"),
        Some(x) if x.is_empty() => note("値の種類が 60 までの列がありません"),
        Some(x) => {
            let d = fill(div().flex().flex_col(), "", x, cx);
            div().child(div().id("lc-cols").size_full().overflow_y_scroll().child(d))
        }
    };
    // 列の値の所の高さは決めておく（読み終えたとき・列の数で面の高さが変わると、上に開いた面の行が指の下からずれる）
    let cols = cols.h(u(236.));
    let right = sec().child(head("列の値")).flex_1().min_w_0().border_l_1().border_color(soft).child(cols);
    let calc = div().flex_none().font_weight(FontWeight::BOLD).text_color(hex(pal::INFO_INK)).hover(|s| s.underline());
    let calc = press(calc.child("＋ 区分の列を式で作る…"), "lc-calc".into(), Go::Calc, cx);
    let foot = Row::new(div().flex().flex_col().items_start().gap(u(2.)).px(u(14.)).pt(u(8.)).pb(u(2.)).border_t_1().border_color(soft));
    let example = div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(crate::model::fcalc::EG_SPLIT.1);
    let foot = foot.child(calc, Some("lc-calc".into())).child(example, None);
    pop_box(520.)
        .px_0()
        .pt(u(8.))
        .pb(u(6.))
        .gap_0()
        .text_size(u(12.5))
        .child(top.done())
        .child(div().flex().child(left).child(right))
        .child(foot.done())
}
