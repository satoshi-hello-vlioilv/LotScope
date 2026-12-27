//! スライサーの面（設備…・日付の暦・スライサー ▾）。中身は見せる値（model::pop）で決まっていて、ここは描いて、押した物を
//! ダッシュボードの操作（PopAct）につなぐだけ。押せる物には今の画面の data-* の印と同じ名前を付ける（probe。評価関数が押す）。

use super::dash::{Dashboard, Fields, PopAct};
use crate::model::boards::{SaveAs, ScopeOpt, SetSave};
use crate::model::pop::{CalPop, CfgPop, Pick, Pop};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{
    checkbox, ghost_btn, hex, icon, line, link_btn, pop_acts, pop_box, pop_head, primary_btn, radio, switch, text_field, Icon,
};
use gpui::prelude::*;
use gpui::{div, Context, Div, Entity, FontWeight, SharedString, Window};
use gpui_component::input::InputState;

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
pub fn render(p: &Pop, win_w: f32, win_h: f32, f: &Fields, cx: &mut Cx) -> Div {
    match p {
        Pop::Board(b) => super::boards::render(b, win_w, cx),
        Pop::PickWait => pop_box(420.).child(div().text_color(hex(pal::MUTED)).child("設備を数えています…")),
        Pop::Pick(k) => pick(k, win_h, cx),
        Pop::Date(c) => date(c, f, cx),
        Pop::SetSave(v) => set_save(v, f, cx),
        Pop::SaveAs(v) => save_as(v, f, cx),
        Pop::Filter(v) => super::dfilter::render(v, f, win_h, cx),
        Pop::Vf(v) => super::dfilter::vf_pop(v, &super::dfilter::typed(f), win_h, cx),
        Pop::Lots(v) => super::lotface::render(v, cx),
        Pop::Win(v) => super::win::pop(v, f, cx),
        Pop::Cfg(c) => cfg(c, cx),
        Pop::Title(v) => title(v, f, cx),
    }
}

fn pick(k: &Pick, win_h: f32, cx: &mut Cx) -> Div {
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
        .max_h(u((win_h - 16.).min(560.)))
        .child(pop_head("設備で絞る", "選んだ設備だけを数えます（どれも選ばなければ、すべての設備）"))
        .children((!k.sets.is_empty()).then(|| sets.done()))
        .child(div().id("ds-list").flex_1().min_h_0().overflow_y_scroll().child(list))
        .child(acts)
}

/// 暦の中の押せる物: 月を送る札（先へ何か月）・日（年-月-日）
pub(super) enum MonthKey<'a> {
    Step(i64),
    Day(&'a str),
}

/// 暦の月の名と日の並び（日付で絞る面・稼働のガントの日の欄・組む所の日の欄）。送る札と日の、名前と動きは使う所が付ける（wire）。
pub(super) fn month(c: &CalPop, wire: impl Fn(Div, MonthKey, &mut Cx) -> (gpui::Stateful<Div>, SharedString), cx: &mut Cx) -> [Div; 2] {
    // 300 の面の中身 276 を 7 列に（間 2）
    let col = (300. - 24. - 2. - 6. * 2.) / 7.;
    let step = |t: &'static str, n: i64, cx: &mut Cx| {
        let d = div()
            .flex()
            .items_center()
            .justify_center()
            .size(u(24.))
            .rounded(u(6.))
            .text_size(u(11.))
            .text_color(hex(pal::H_META))
            .child(t);
        wire(d.hover(|s| s.bg(hex(pal::INPUT_SOFT))), MonthKey::Step(n), cx)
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
        let (cell, id) = wire(cell.child(d.n.to_string()), MonthKey::Day(&d.date), cx);
        grid = grid.child(cell, Some(id));
    }
    [head, grid.done()]
}

fn date(c: &CalPop, f: &Fields, cx: &mut Cx) -> Div {
    let [head, grid] = month(
        c,
        |d, k, cx: &mut Cx| {
            let (id, act) = match k {
                MonthKey::Step(n) => (probe::id("ds-calm", Some(&n.to_string())), PopAct::Month(n)),
                MonthKey::Day(day) => (probe::id("ds-day", Some(day)), PopAct::Day(day.to_string())),
            };
            (press(d, id.clone(), act, cx), id)
        },
        cx,
    );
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
        .child(grid)
        .child(div().my(u(6.)).min_h(u(12. * 2.6)).text_size(u(12.)).text_color(hex(pal::H_META)).child(c.say.clone()))
        .child(
            Row::new(div().flex().items_center().gap(u(6.)).text_size(u(12.)).text_color(hex(pal::H_META)))
                .child(date_box("から", &f.from, f.ring(&f.from)), Some(probe::id("ds-from", None)))
                .child(div().pt(u(14.)).child("〜"), None)
                .child(date_box("まで", &f.to, f.ring(&f.to)), Some(probe::id("ds-to", None)))
                .done(),
        )
        .child(acts)
}

/// 暦の打つ欄（.ds-calin input: 122×26・字 12.5）。2026-10-01 か 2026/10/01 の形で打つ（月と日が 2 桁そろうと効く。Enter では 1 桁も）。
fn date_box(label: &'static str, st: &Entity<InputState>, focused: bool) -> Div {
    div().flex().flex_col().gap(u(2.)).child(label).child(text_field(st, 26., 12.5, focused).w(u(122.)).px(u(4.)))
}

/// 置き場の 3 つの札（今の画面の scopeField: 名前と、だれに見えて・だれが直せるか。書けない置き場は押せない）。name は押す名前の頭
/// （セット db-setscope・名前を付けて保存 db-scope）。
fn scope_cards(opts: &[ScopeOpt], name: &str, cx: &mut Cx) -> Div {
    let mut scopes = Row::new(div().flex().gap(u(8.)));
    for o in opts {
        let icon_kind = match o.key.as_str() {
            "me" => Icon::Me,
            "all" => Icon::All,
            _ => Icon::Lock,
        };
        let ink = if o.ok { pal::INK } else { pal::FAINT };
        let small = |k: &'static str, t: &str| {
            div()
                .flex()
                .gap(u(4.))
                .text_size(u(12.))
                .child(div().font_weight(FontWeight::BOLD).text_color(hex(pal::H_META)).child(k))
                .child(div().text_color(hex(if o.ok { pal::MUTED } else { pal::FAINT })).child(t.to_string()))
        };
        let mut card = div()
            .flex()
            .flex_col()
            .gap(u(6.))
            .flex_1()
            .min_w_0()
            .p(u(10.))
            .rounded(u(8.))
            .border_1()
            .border_color(hex(if o.on { pal::H_XFER } else { pal::LINE }))
            .bg(hex(if o.on { pal::LL_PALE } else { pal::SURFACE }))
            .text_color(hex(ink))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(u(6.))
                    .child(radio(o.on, !o.ok))
                    .child(icon(icon_kind, 15., hex(ink)))
                    .child(div().text_size(u(13.5)).font_weight(FontWeight::BOLD).child(o.name.clone())),
            )
            .child(div().flex().flex_col().gap(u(1.)).child(small("見える", &o.see)).child(small("直せる", &o.edit)));
        let id = probe::id(name, Some(&o.key));
        if o.ok {
            card = card.hover(|s| s.border_color(hex(pal::H_INPUT)));
            scopes = scopes.child(press(card, id.clone(), PopAct::SaveScope(o.key.clone()), cx), Some(id));
        } else {
            scopes = scopes.child(card, None);
        }
    }
    scopes.done()
}

/// 面の欄の見出し（.db-field の字）。
fn field(label: &'static str) -> Div {
    div().text_size(u(12.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_META)).child(label)
}

/// 名前の欄（今の画面の .db-field input は font:inherit で見出しの太字を引き継ぐ）。
fn name_field(f: &Fields, probe_name: &str) -> Div {
    Row::new(div().flex().flex_col().gap(u(4.)))
        .child(field("名前"), None)
        .child(text_field(&f.name, 30., 13.5, f.ring(&f.name)).font_weight(FontWeight::BOLD), Some(probe::id(probe_name, None)))
        .done()
}

/// チェックの行（★ 最初に開く…）。
fn check_row(on: bool, label: &str, name: &str, a: PopAct, cx: &mut Cx) -> Div {
    let d = div()
        .flex()
        .items_center()
        .gap(u(6.))
        .text_size(u(13.))
        .text_color(hex(pal::INK))
        .child(checkbox(on, false, false))
        .child(label.to_string());
    Row::new(div().flex()).child(press(d, probe::id(name, None), a, cx), Some(probe::id(name, None))).done()
}

/// 「名前を付けて保存…」（.db-savepop 540: 名前・置き場・★・行き先の帯・保存。今の画面の saveAsHtml と paintSavePlan）。
fn save_as(v: &SaveAs, f: &Fields, cx: &mut Cx) -> Div {
    let mut b = pop_box(540.)
        .child(pop_head(v.title.clone(), v.note.clone()))
        .child(name_field(f, "db-savename"))
        .child(div().flex().flex_col().gap(u(4.)).child(field("置き場")).child(scope_cards(&v.scopes, "db-scope", cx)))
        .child(check_row(v.std, "★ 最初に開く物にする", "db-savestdck", PopAct::SaveStd(!v.std), cx));
    // 行き先の帯（.db-saveplan: 書けない名前・負ける★のときだけ）
    if !v.no.is_empty() || v.unstar.is_some() {
        let mut band = div()
            .flex()
            .flex_col()
            .gap(u(4.))
            .px(u(8.))
            .py(u(6.))
            .rounded(u(7.))
            .bg(hex(0xfbf3e4))
            .text_size(u(12.5))
            .text_color(hex(pal::INK));
        if !v.no.is_empty() {
            band = band.child(div().font_weight(FontWeight::BOLD).text_color(hex(0xa3322a)).child(v.no.clone()));
        }
        if let Some((label, small, on, ok)) = &v.unstar {
            let row = div().flex().gap(u(6.)).child(checkbox(*on, false, !ok)).child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().font_weight(FontWeight::BOLD).child(label.clone()))
                    .child(div().text_size(u(12.)).text_color(hex(pal::MUTED)).child(small.clone())),
            );
            let id = probe::id("db-unstar", None);
            band = if *ok {
                band.child(Row::new(div().flex()).child(press(row, id.clone(), PopAct::KeepStar(*on), cx), Some(id)).done())
            } else {
                band.child(row)
            };
        }
        b = b.child(band);
    }
    let id = probe::id("db-dosave", None);
    let mut acts = Row::new(pop_acts().pt(u(10.)).border_t_1().border_color(hex(pal::LINE_SOFT))).child(div().flex_1(), None);
    acts = if v.ok {
        acts.child(press(primary_btn(v.button.clone()), id.clone(), PopAct::SaveAsGo, cx), Some(id))
    } else {
        acts.child(crate::widgets::primary_btn_off(v.button.clone()), None)
    };
    b = b.child(acts.done());
    if !v.err.is_empty() {
        b = b.child(div().text_size(u(12.5)).text_color(hex(0xa3322a)).child(v.err.clone()));
    }
    b
}

/// パネルの題を変える（題の欄・やめる・題を変える。Enter でも決まる）。空の欄には、組みから付ける題を淡く見せる
fn title(v: &crate::model::pop::TitlePop, f: &Fields, cx: &mut Cx) -> Div {
    let go = probe::id("db-dotitle", None);
    pop_box(360.)
        .child(pop_head(v.head.clone(), v.note.clone()))
        .child(
            Row::new(div())
                .child(text_field(&f.title, 30., 13.5, f.ring(&f.title)).font_weight(FontWeight::BOLD), Some(probe::id("db-title", None)))
                .done(),
        )
        .child(
            Row::new(pop_acts())
                .child(div().flex_1(), None)
                .child(press(ghost_btn("やめる"), probe::id("db-notitle", None), PopAct::Close, cx), Some(probe::id("db-notitle", None)))
                .child(press(primary_btn("題を変える"), go.clone(), PopAct::TitleGo, cx), Some(go))
                .done(),
        )
}

/// 「セットとして保存…」（.db-savepop 540: 名前・置き場の 3 つの札・★・保存。今の画面の setSaveHtml）。
fn set_save(v: &SetSave, f: &Fields, cx: &mut Cx) -> Div {
    let scopes = scope_cards(&v.scopes, "db-setscope", cx);
    let std = check_row(v.std, "★ 最初に開くセットにする", "db-setstdck", PopAct::SaveStd(!v.std), cx);
    let acts = Row::new(pop_acts().pt(u(10.)).border_t_1().border_color(hex(pal::LINE_SOFT)))
        .child(div().flex_1(), None)
        .child(press(primary_btn("保存"), probe::id("db-dosetsave", None), PopAct::SaveSet, cx), Some(probe::id("db-dosetsave", None)))
        .done();
    let mut b = pop_box(540.)
        .child(pop_head(v.title.clone(), v.note.clone()))
        .child(name_field(f, "db-setname"))
        .child(div().flex().flex_col().gap(u(4.)).child(field("置き場")).child(scopes))
        .child(std)
        .child(acts);
    if !v.err.is_empty() {
        b = b.child(div().text_size(u(12.5)).text_color(hex(0xa3322a)).child(v.err.clone()));
    }
    b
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
