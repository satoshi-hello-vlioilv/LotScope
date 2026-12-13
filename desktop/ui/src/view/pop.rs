//! スライサーの面（設備…・日付の暦・スライサー ▾）。中身は見せる値（model::pop）で決まっていて、ここは描いて、押した物を
//! ダッシュボードの操作（PopAct）につなぐだけ。押せる物には今の画面の data-* の印と同じ名前を付ける（probe。評価関数が押す）。

use super::dash::{Dashboard, PopAct};
use crate::model::pop::{CalPop, CfgPop, Pick, Pop};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{checkbox, ghost_btn, hex, line, link_btn, pop_acts, pop_box, pop_head, primary_btn, switch};
use gpui::prelude::*;
use gpui::{div, Context, Div, FontWeight, SharedString, Window};

type Cx<'a> = Context<'a, Dashboard>;

/// 札の中のチェック（ブラウザーのチェック箱の既定の余白 上下 3・右 3・左 4 と同じ）。
fn boxed(c: Div) -> Div {
    c.ml(u(4.)).mr(u(3.)).my(u(3.))
}

/// 押した物を操作につなぐ（名前の付いた押せる物）。
pub(super) fn press(d: Div, id: SharedString, a: PopAct, cx: &mut Cx) -> gpui::Stateful<Div> {
    d.id(id)
        .cursor_pointer()
        .on_click(cx.listener(move |me: &mut Dashboard, _: &gpui::ClickEvent, w: &mut Window, cx| me.pop_act(a.clone(), w, cx)))
}

/// 面の中身（幅は今の画面の .db-slicepop 420・.db-calpop 300・.db-cfgpop 340）。
pub fn render(p: &Pop, win_w: f32, cx: &mut Cx) -> Div {
    match p {
        Pop::Board(b) => super::boards::render(b, win_w, cx),
        Pop::PickWait => pop_box(420.).child(div().text_color(hex(pal::MUTED)).child("設備を数えています…")),
        Pop::Pick(k) => pick(k, cx),
        Pop::Date(c) => date(c, cx),
        Pop::Cfg(c) => cfg(c, cx),
    }
}

fn pick(k: &Pick, cx: &mut Cx) -> Div {
    let mut list = div().flex().flex_col().gap(u(8.)).p(u(2.));
    for g in &k.groups {
        let names: Vec<String> = g.members.iter().map(|m| m.0.clone()).collect();
        let mut ms = Row::new(div().flex().flex_wrap().gap_x(u(12.)).gap_y(u(4.)).pt(u(6.)).pb(u(2.)).pl(u(if g.name.is_empty() {
            0.
        } else {
            24.
        })));
        for (m, on) in &g.members {
            let id = probe::id("ds-eq", Some(m));
            let item = div().flex().items_center().gap(u(5.)).text_size(u(13.)).child(boxed(checkbox(*on, false, false))).child(m.clone());
            ms = ms.child(press(item, id.clone(), PopAct::Eq(vec![m.clone()], !on), cx), Some(id));
        }
        let mut gd = div().flex().flex_col();
        if !g.name.is_empty() {
            let id = probe::id("ds-gck", Some(&g.name));
            let head = div()
                .flex()
                .items_center()
                .gap(u(8.))
                .text_size(u(13.))
                .child(boxed(checkbox(g.all, g.mixed, false)))
                .child(div().font_weight(FontWeight::BOLD).child(g.name.clone()))
                .child(div().ml_auto().text_size(u(12.)).text_color(hex(pal::MUTED)).child(g.count.clone()));
            gd = Row::new(gd).child(press(head, id.clone(), PopAct::Eq(names, !g.all), cx), Some(id)).done();
            gd = gd.border_1().border_color(hex(pal::LINE_SOFT)).rounded(u(8.)).px(u(8.)).py(u(6.));
        }
        list = list.child(gd.child(ms.done()));
    }
    let acts = Row::new(pop_acts())
        .child(press(link_btn("すべての設備に戻す"), probe::id("ds-all", None), PopAct::All, cx), Some(probe::id("ds-all", None)))
        .child(div().flex_1(), None)
        .child(press(primary_btn("閉じる"), probe::id("ds-done", None), PopAct::Close, cx), Some(probe::id("ds-done", None)))
        .done();
    let mut sets = Row::new(div().flex().flex_wrap().items_center().gap(u(4.)).text_size(u(12.)).text_color(hex(pal::H_META)));
    if !k.sets.is_empty() {
        sets = sets.child(div().mr(u(4.)).child("まとめ方"), None);
        for n in &k.sets {
            let id = probe::id("ds-set", Some(n));
            sets = sets.child(press(crate::widgets::chip(n.clone(), *n == k.set), id.clone(), PopAct::Set(n.clone()), cx), Some(id));
        }
    }
    pop_box(420.)
        .max_h(u(560.))
        .child(pop_head("設備で絞る", "選んだ設備だけを数えます（どれも選ばなければ、すべての設備）"))
        .children((!k.sets.is_empty()).then(|| sets.done()))
        .child(div().id("ds-list").flex_1().min_h_0().overflow_y_scroll().child(list))
        .child(acts)
}

fn date(c: &CalPop, cx: &mut Cx) -> Div {
    // 300 の面の中身 276 を 7 列に（間 2）
    let col = (300. - 24. - 2. - 6. * 2.) / 7.;
    let step = |t: &'static str, n: i64, cx: &mut Cx| {
        let id = probe::id("ds-calm", Some(&n.to_string()));
        let d = div()
            .flex()
            .items_center()
            .justify_center()
            .size(u(24.))
            .rounded(u(6.))
            .text_size(u(11.))
            .text_color(hex(pal::H_META))
            .child(t);
        (press(d.hover(|s| s.bg(hex(pal::INPUT_SOFT))), id.clone(), PopAct::Month(n), cx), id)
    };
    let (prev, pid) = step("◀", -1, cx);
    let (next, nid) = step("▶", 1, cx);
    let head = Row::new(div().flex().items_center().justify_between().mt(u(2.)).mb(u(6.)))
        .child(prev, Some(pid))
        .child(div().text_size(u(13.5)).font_weight(FontWeight::BOLD).child(c.title.clone()), None)
        .child(next, Some(nid))
        .done();
    let mut grid = Row::new(div().flex().flex_wrap().gap(u(2.)));
    for w in ["日", "月", "火", "水", "木", "金", "土"] {
        grid = grid.child(
            div().w(u(col)).h(u(20.)).text_center().text_size(u(11.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(w),
            None,
        );
    }
    for _ in 0..c.first {
        grid = grid.child(div().w(u(col)).h(u(30.)), None);
    }
    for d in &c.days {
        let id = probe::id("ds-day", Some(&d.date));
        let mut cell = div().flex().items_center().justify_center().w(u(col)).h(u(30.)).rounded(u(6.)).text_size(u(13.));
        cell = if d.end {
            cell.bg(hex(pal::H_INPUT)).text_color(hex(pal::ON_FILL)).font_weight(FontWeight::EXTRA_BOLD)
        } else if d.inside {
            cell.bg(hex(0xdbe6f2)).text_color(hex(0x183a5c))
        } else {
            cell.text_color(hex(pal::INK)).hover(|s| s.bg(hex(pal::INPUT_SOFT)).text_color(hex(pal::H_INPUT)))
        };
        if d.today {
            cell = cell.border(u(1.5)).border_color(hex(0x9db6cc));
        }
        grid = grid.child(press(cell.child(d.n.to_string()), id.clone(), PopAct::Day(d.date.clone()), cx), Some(id));
    }
    let mut acts = Row::new(pop_acts());
    if c.range {
        acts = acts.child(
            press(link_btn("日付を外す"), probe::id("ds-dateclear", None), PopAct::DateClear, cx),
            Some(probe::id("ds-dateclear", None)),
        );
    }
    let acts = acts
        .child(div().flex_1(), None)
        .child(press(ghost_btn("閉じる"), probe::id("ds-done", None), PopAct::Close, cx), Some(probe::id("ds-done", None)))
        .done();
    pop_box(300.)
        .child(pop_head("日付で絞る", "期間を組んだパネルを、選んだ日付で数えます"))
        .child(head)
        .child(grid.done())
        .child(div().my(u(6.)).min_h(u(12. * 2.6)).text_size(u(12.)).text_color(hex(pal::H_META)).child(c.say.clone()))
        .child(
            div()
                .flex()
                .items_center()
                .gap(u(6.))
                .text_size(u(12.))
                .text_color(hex(pal::H_META))
                .child(date_box("から", &c.from, "ds-from", cx))
                .child(div().pt(u(14.)).child("〜"))
                .child(date_box("まで", &c.to, "ds-to", cx)),
        )
        .child(acts)
}

/// 暦の打つ欄（.ds-calin input: 122×26・枠 --edit-line・地 --edit-field・字 12.5。日付は 2026/10/01 の形・空なら「年/月/日」）。
/// 打つ所は値で絞る面（段 G2a-4）の入力欄の部品と一緒に移す。それまでは押すと、道具の段でそう知らせる。
fn date_box(label: &'static str, v: &str, id: &'static str, cx: &mut Cx) -> Div {
    let shown = if v.len() >= 10 { v.replace('-', "/") } else { "年/月/日".into() };
    let field = div()
        .flex()
        .items_center()
        .w(u(122.))
        .h(u(26.))
        .px(u(4.))
        .border_1()
        .border_color(hex(pal::EDIT_LINE))
        .rounded(u(6.))
        .bg(hex(pal::EDIT_FIELD))
        .text_size(u(12.5))
        .text_color(hex(if v.is_empty() { pal::MUTED } else { pal::INK }))
        .child(shown);
    div().flex().flex_col().gap(u(2.)).child(label).child(press(field, id.into(), PopAct::Typed, cx))
}

fn cfg(c: &CfgPop, cx: &mut Cx) -> Div {
    let sw = div()
        .flex()
        .items_center()
        .gap(u(10.))
        .px(u(10.))
        .py(u(8.))
        .border_1()
        .border_color(hex(pal::LINE_SOFT))
        .rounded(u(8.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(u(2.))
                .flex_1()
                .child(div().text_size(u(13.)).font_weight(FontWeight::BOLD).child("帯のスライサー"))
                .child(div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(c.state.clone())),
        )
        .child(switch(c.on));
    // 小見出し（.ds-ph: 上 12・下 4 の余白。面の間 8 に足す）
    let ph = |t: &'static str, small: String| {
        div()
            .flex()
            .items_baseline()
            .gap(u(8.))
            .mt(u(12.))
            .mb(u(4.))
            .text_size(u(12.))
            .font_weight(FontWeight::EXTRA_BOLD)
            .text_color(hex(pal::H_META))
            .child(t)
            .child(div().text_size(u(10.)).font_weight(FontWeight::SEMIBOLD).text_color(hex(pal::MUTED)).child(small))
    };
    let mut body = Row::new(pop_box(340.))
        .child(pop_head("スライサー", c.note.clone()), None)
        .child(press(sw, probe::id("ds-on", None), PopAct::On(!c.on), cx), Some(probe::id("ds-on", None)))
        .child(ph("出す物", String::new()), None);
    for (k, name, what, on) in &c.parts {
        let id = probe::id("ds-part", Some(k));
        let row = div()
            .flex()
            .items_center()
            .gap(u(6.))
            .h(u(28.))
            .text_size(u(13.))
            .child(div().w(u(18.)).child(checkbox(*on, false, !c.on)))
            .child(div().w(u(13. * 3.2)).font_weight(FontWeight::BOLD).child(name.clone()))
            .child(line(what.clone()).flex_1().text_size(u(12.)).text_color(hex(pal::MUTED)));
        // 帯を出していない間は、出す物を選べない（今の画面の disabled・薄く）
        body = if c.on {
            body.child(press(row, id.clone(), PopAct::Part(k.clone(), !on), cx), Some(id))
        } else {
            body.child(row.opacity(0.55), None)
        };
    }
    let add = div()
        .flex()
        .items_center()
        .justify_center()
        .h(u(30.))
        .rounded(u(8.))
        .border_1()
        .border_dashed()
        .border_color(hex(0x8aa0b6))
        .bg(hex(pal::SURFACE))
        .text_size(u(12.5))
        .font_weight(FontWeight::BOLD)
        .text_color(hex(pal::H_INPUT))
        .hover(|s| s.bg(hex(pal::INPUT_SOFT)))
        .child("＋ 列の値で絞るパネルを足す…");
    body.child(ph("パネルのスライサー", c.slicers_text.clone()), None)
        .child(
            div()
                .mb(u(6.))
                .text_size(u(12.))
                .line_height(u(18.))
                .text_color(hex(pal::MUTED))
                .child("列の値（仕掛区分・品種など）の札を並べたパネル。押した値で、同じデータのほかのパネルを絞ります。"),
            None,
        )
        .child(press(add, probe::id("ds-addpanel", None), PopAct::AddPanel, cx), Some(probe::id("ds-addpanel", None)))
        .child(
            Row::new(pop_acts())
                .child(div().flex_1(), None)
                .child(press(ghost_btn("閉じる"), probe::id("ds-done", None), PopAct::Close, cx), Some(probe::id("ds-done", None)))
                .done(),
            None,
        )
        .done()
}
