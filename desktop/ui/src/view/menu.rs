//! 右クリックのメニュー（今の画面の .tpa-menu）。中身は見せる値（model::menu::Menu）で、押した項目は Dashboard::menu_act に渡す。
//! 押せる項目には `menu=<字>` の名前を付ける（probe。評価関数が押す）。

use super::dash::Dashboard;
use crate::model::menu::{step, Menu, Row as MRow};
use crate::probe::{self, Row};
use crate::theme::{fs, pal, u};
use crate::widgets::{alpha, glyph_icon, hex, icon, line};
use gpui::prelude::*;
use gpui::{anchored, deferred, div, point, px, AnyElement, Context, Div, FontWeight, Window};
use gpui_component::tooltip::Tooltip;
use serde_json::{json, Value};

pub fn render(m: &Menu, cx: &mut Context<Dashboard>) -> Div {
    if m.more {
        more(m, cx)
    } else {
        rows(m, None, |me: &mut Dashboard, a, w, cx| me.menu_act(a, w, cx), cx)
    }
}

/// 項目の並び（hot はキーで選んでいる項目。押せる項目だけを数えた番号）。押した項目は act に渡す（ダッシュボードのほかの画面も同じ形で使う）。
pub fn rows<V: 'static, A: Clone + 'static>(
    m: &Menu<A>,
    hot: Option<usize>,
    act: fn(&mut V, A, &mut Window, &mut Context<V>),
    cx: &mut Context<V>,
) -> Div {
    let mut d = Row::new(
        div()
            .flex()
            .flex_col()
            .min_w(u(230.))
            .max_w(u(340.))
            .p(u(5.))
            .bg(hex(pal::SURFACE))
            .border_1()
            .border_color(hex(pal::POP_LINE))
            .rounded(u(10.))
            .shadow(vec![crate::widgets::drop_shadow(0., 18., 44., alpha(0x0c2230, 0.22))])
            .text_size(u(13.))
            .text_color(hex(pal::INK)),
    );
    let has_head = !m.head.is_empty();
    let mut nth = 0;
    if has_head {
        d = d.child(line(m.head.clone()).mx(u(8.)).mt(u(4.)).mb(u(5.)).font_weight(FontWeight::EXTRA_BOLD), None);
    }
    for (i, r) in m.rows.iter().enumerate() {
        match r {
            MRow::Group(g) => {
                // 見出しのすぐ下のまとまりには線を引かない（.tm-head + .tm-group）
                let first = i == 0 && has_head;
                let mut x =
                    div().mx(u(8.)).mt(u(6.)).mb(u(2.)).text_size(u(12.)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::MUTED));
                if !first {
                    x = x.pt(u(6.)).border_t_1().border_color(hex(pal::LINE_SOFT));
                }
                d = d.child(x.child(g.clone()), None);
            }
            MRow::Sep => d = d.child(div().mx(u(6.)).my(u(5.)).h(px(1.)).bg(hex(pal::LINE_SOFT)), None),
            MRow::Foot(t) => {
                let x = div().mx(u(8.)).mt(u(2.)).mb(u(4.)).pl(u(24.)).text_size(u(fs::XS)).line_height(u(17.)).text_color(hex(pal::MUTED));
                d = d.child(x.children(t.iter().map(|t| line(t.clone()))), None);
            }
            MRow::Item(it) => {
                let ink = if it.disabled {
                    pal::DISABLED
                } else if it.danger {
                    0xb42318
                } else {
                    pal::INK
                };
                let ico = if it.disabled {
                    pal::DISABLED
                } else if it.danger {
                    0xb42318
                } else {
                    pal::MUTED
                };
                let mut text = div().flex().flex_col().flex_1().min_w_0().child(line(it.label.clone()));
                if it.disabled && !it.why.is_empty() {
                    text = text.child(div().text_size(u(11.5)).line_height(u(11.5 * 1.35)).text_color(hex(0x6b7782)).child(it.why.clone()));
                }
                let mut b = div()
                    .flex()
                    .items_center()
                    .gap(u(8.))
                    .w_full()
                    .min_h(u(30.))
                    .pl(u(6.))
                    .pr(u(10.))
                    .py(u(4.))
                    .rounded(u(6.))
                    .text_color(hex(ink))
                    .child(match glyph_icon(&it.icon) {
                        Some(k) => div().flex_none().w(u(18.)).flex().justify_center().child(icon(k, 14., hex(ico))),
                        None => div().flex_none().w(u(18.)).text_center().text_size(u(13.)).text_color(hex(ico)).child(it.icon.clone()),
                    })
                    .child(text);
                if !it.key.is_empty() {
                    b = b.child(div().flex_none().text_size(u(12.)).text_color(hex(pal::MUTED)).child(it.key.clone()));
                }
                let id = probe::id("menu", Some(&it.label));
                if it.disabled {
                    d = d.child(b, None);
                } else {
                    let hover = if it.danger { 0xfdecea } else { pal::LL_PALE };
                    let a = it.act.clone();
                    let on = hot == Some(nth);
                    nth += 1;
                    let why = it.why.clone();
                    let b = b
                        .id(id.clone())
                        .when(!why.is_empty(), |b| b.tooltip(move |w, cx| Tooltip::new(why.clone()).build(w, cx)))
                        .when(on, |s| s.bg(hex(hover)))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hex(hover)))
                        .on_click(cx.listener(move |me: &mut V, _: &gpui::ClickEvent, w, cx| act(me, a.clone(), w, cx)));
                    d = d.child(b, Some(id));
                }
            }
        }
    }
    d.done()
}

/// メニューを開いている間のキーの働き。
pub enum Pressed<A> {
    Shut,
    /// 選ぶ項目（押せる項目だけを数えた番号）
    Move(usize),
    Do(A),
    None,
}

/// 開いているメニューのキー（↑ ↓ で選び、Enter か Space で押し、Esc で閉じる）。
pub fn key<A: Clone>(m: &Menu<A>, hot: Option<usize>, k: &str) -> Pressed<A> {
    let mut acts = m.acts();
    match k {
        "escape" => Pressed::Shut,
        "enter" | "space" => hot.filter(|h| *h < acts.len()).map_or(Pressed::None, |h| Pressed::Do(acts.swap_remove(h))),
        _ => step(acts.len(), hot, k).map_or(Pressed::None, Pressed::Move),
    }
}

/// 窓からはみ出さない所に浮かべる。
pub fn float<A>(m: &Menu<A>, body: impl InteractiveElement + IntoElement) -> AnyElement {
    let at = anchored().position(point(px(m.x), px(m.y))).snap_to_window_with_margin(px(8.)).child(body.occlude());
    deferred(at).with_priority(4).into_any_element()
}

/// 項目の字（突き合わせの道具: 名・✓ か・押せないか・訳・キー）。
pub fn words<A>(r: &MRow<A>) -> Option<Value> {
    Some(match r {
        MRow::Sep => return None,
        MRow::Group(g) => json!(g),
        MRow::Foot(t) => json!(t),
        MRow::Item(i) => json!([i.label, i.icon == "✓", i.disabled, i.why, i.key]),
    })
}

/// 狭いパネルの「⋯」の面（今の画面の .db-pop.db-morepop: 幅 200・余白 6。行は .db-li〈高さ 32・角丸 7・字 13.5 太字・キーは右に 12〉。
/// 消すは赤い字で、1 回押した後は淡い赤の地〈.is-armed〉）。押す所の名前は右クリックのメニューと同じ `menu=<字>`。
fn more(m: &Menu, cx: &mut Context<Dashboard>) -> Div {
    let mut d = Row::new(
        div()
            .flex()
            .flex_col()
            // 今の画面の .db-morepop は幅 200 で、2 回目の「もう一度押すと消えます」が「もう一度押すと消…」と切れた。
            // GPUI は 200 を下限に、字の幅まで広げる（作った後の採点の切れ。GPUI_PLAN の段 G2c-1）
            .min_w(u(200.))
            .p(u(6.))
            // 行の間は今の画面の .db-pop の gap 8（行の高さ 32 は .db-li と同じ）
            .gap(u(8.))
            .bg(hex(pal::SURFACE))
            .border_1()
            .border_color(hex(pal::POP_LINE))
            .rounded(u(10.))
            .shadow(vec![crate::widgets::drop_shadow(0., 18., 44., alpha(0x0c2230, 0.22))])
            .text_color(hex(pal::INK)),
    );
    for r in &m.rows {
        let MRow::Item(it) = r else { continue };
        let armed = it.armed;
        let mut b = div()
            .flex()
            .items_center()
            .gap(u(8.))
            .h(u(32.))
            .px(u(8.))
            .rounded(u(7.))
            .border_1()
            .border_color(gpui::transparent_black())
            .when(armed, |b| b.bg(hex(0xfbe7e3)))
            .child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .child(it.label.clone())
                    .text_size(u(13.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(hex(if it.danger { 0xa3322a } else { pal::INK })),
            );
        if !it.key.is_empty() {
            b = b.child(div().flex_1()).child(div().flex_none().text_size(u(12.)).text_color(hex(pal::MUTED)).child(it.key.clone()));
        }
        let id = probe::id("menu", Some(&it.label));
        let a = it.act.clone();
        let b = b
            .id(id.clone())
            .cursor_pointer()
            .when(!armed, |b| b.hover(|s| s.bg(hex(pal::SURFACE_3))))
            .on_click(cx.listener(move |me: &mut Dashboard, _: &gpui::ClickEvent, w, cx| me.menu_act(a.clone(), w, cx)));
        d = d.child(b, Some(id));
    }
    d.done()
}
