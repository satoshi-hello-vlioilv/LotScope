//! 組む所の合わせるデータの所（段 G2c-4i。今の画面の dashboard-editor.js の tabsHtml・linkPick・linkHtml と dashboard-linkedit.js の html）:
//! 札（全体・① 〜 ④・＋ データ）・数える物の 3 つの選び・合わせ方のカード・計算するデータの札と数の入った等式・データの札の頭と足。
//! 決まり（何を出すか・押すと組みがどう変わるか）は model::linkedit が持ち、ここは描いて押した物を Act につなぐ。

use super::compose::{
    check_label, de_row, hint, icon_btn, press, seg, segs_box, Cx, DeAct, LabelLine, DE_LCNAME, DE_LCTEXT, DE_LCUNIT, DE_STITLE,
};
use super::pcalc::small_btn;
use super::Dashboard;
use crate::model::linkedit::{self as le, Act, Band, CalcCard, Card, Part, Seg, Side, Whole};
use crate::model::trend::LC_SIDE;
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{edit_field, hex, line};
use gpui::prelude::*;
use gpui::{div, Div, FontWeight, Window};
use std::time::Duration;

/// 計算の色（dashboard.css の --lc-*）と、役割の色（ROLE_COLOR）。
const LC_TEXT: u32 = 0x80500a;
const LC_EDGE: u32 = 0xd9bd86;
const LC_BAR: u32 = 0xb5822a;
const LC_BAD_EDGE: u32 = 0xd9a5a1;
const LC_BAD: u32 = 0xb3372f;
const LC_BAD_SOFT: u32 = 0xfdf6f5;
const LC_BAD_TEXT: u32 = 0xa2322b;
const LC_MARK: u32 = 0x3f6591;
/// 計算の種類の欄・答えの列の幅（.de-lcl の grid）
const KIND_W: f32 = 114.;
const ANS_W: f32 = 124.;
/// 打っている間、当てるまで待つ時間（今の画面の 250ms）
const TYPE_WAIT: Duration = Duration::from_millis(250);

/// 押せないボタン（.pv-btn:disabled: 枠と塗りを抜いて静かに。字は薄くしない）。
fn off_btn(d: Div) -> Div {
    d.bg(hex(pal::SURFACE_4)).border_color(hex(pal::LINE_SOFT)).text_color(hex(pal::DISABLED)).font_weight(FontWeight::MEDIUM)
}

fn role_color(role: &str) -> u32 {
    crate::model::trend::role_color(role)
}

/// 札の上の端に揃えた、枠の無い字のボタン（組む ›）。
fn go_btn(t: &'static str) -> Div {
    div()
        .flex_none()
        .px(u(4.))
        .py(u(2.))
        .rounded(u(4.))
        .text_size(u(12.))
        .font_weight(FontWeight::BOLD)
        .text_color(hex(LC_MARK))
        .hover(|s| s.bg(hex(pal::INPUT_SOFT)))
        .child(t)
}

/// 角の丸い札（角 10・枠 1）の左の色の帯。丸い板の上に、帯の幅だけ右へずらして札の地を重ねる
/// （細い帯に丸みを付けると、角の丸みが帯の幅で切られて欠けて見えた）。
fn left_bar(ink: u32, w: f32, bg: u32) -> [Div; 2] {
    let at = || div().absolute().top_0().bottom_0().rounded(u(9.));
    [at().left_0().w(u(24.)).bg(hex(ink)), at().left(u(w)).right_0().bg(hex(bg))]
}

impl Dashboard {
    /// 合わせるデータの札（題の段のすぐ下）。1 つのデータのパネルでは出さない。
    pub(super) fn de_sidetabs(&mut self, v: &le::Vm, cx: &mut Cx) -> Option<Div> {
        if v.tabs.is_empty() {
            return None;
        }
        let n = v.tabs.len();
        let mut row = Row::new(
            div().flex().flex_none().items_end().px(u(10.)).pt(u(10.)).border_b_1().border_color(hex(pal::LINE_SOFT)).overflow_hidden(),
        );
        for (k, t) in v.tabs.iter().enumerate() {
            let id = probe::id("de-tab", Some(&t.i.map_or("-1".into(), |i| i.to_string())));
            let ink = if t.on { pal::INK } else { pal::H_META };
            let mut small =
                div().flex().max_w(u(150.)).gap(u(4.)).text_size(u(11.)).font_weight(FontWeight::SEMIBOLD).text_color(hex(pal::MUTED));
            small = small.child(line(t.small.clone()));
            if t.bad > 0 {
                small =
                    small.child(div().flex_none().font_weight(FontWeight::BOLD).text_color(hex(LC_BAD_TEXT)).child(format!("⚠ {}", t.bad)));
            }
            let d = div()
                .relative()
                .flex()
                .flex_col()
                .min_w_0()
                .max_w(u(220.))
                .when(k == 0, |d| d.flex_none().rounded_tl(u(8.)))
                .when(k > 0, |d| d.ml(u(-1.)))
                .when(k + 1 == n, |d| d.rounded_tr(u(8.)))
                .px(u(12.))
                .pt(u(7.))
                .pb(u(6.))
                .border_1()
                .border_b_0()
                .border_color(hex(pal::LINE))
                .bg(hex(if t.on { pal::SURFACE } else { pal::SURFACE_2 }))
                .text_size(u(12.5))
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_color(hex(ink))
                .when(!t.on, |d| d.hover(|s| s.text_color(hex(pal::H_INPUT))))
                .when(t.i.is_some(), |d| {
                    // 角の丸い帯: 丸い板の上に、4px 下げて札の地を重ねる（薄い帯のままだと角が欠けて見えた）
                    let bar = div().absolute().left_0().right_0().top_0().h(u(16.)).bg(hex(match (t.color, t.i) {
                        (Some(c), _) => c,
                        (_, Some(i)) if t.calc => LC_SIDE[i],
                        _ => role_color(&t.role),
                    }));
                    let bar = bar.when(k + 1 == n, |d| d.rounded_tr(u(7.)));
                    let cover = div().absolute().left_0().right_0().top(u(4.)).h(u(12.));
                    d.child(bar).child(cover.bg(hex(if t.on { pal::SURFACE } else { pal::SURFACE_2 })))
                })
                .child(line(t.name.clone()))
                .child(small)
                .when(t.on, |d| d.child(div().absolute().left_0().right_0().bottom_0().h(u(3.)).bg(hex(pal::H_INPUT))));
            row = row.child(press(d, &id, DeAct::Link(Act::Tab(t.i)), cx), Some(id));
        }
        if v.more {
            let id = probe::id("de-gadd", None);
            let d = div()
                .flex()
                .flex_none()
                .items_center()
                .self_stretch()
                .ml(u(8.))
                .px(u(12.))
                .rounded_t(u(8.))
                .border_1()
                .border_b_0()
                .border_dashed()
                .border_color(hex(crate::theme::mix(pal::LINE, pal::H_INPUT, 0.45)))
                .text_size(u(12.5))
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_color(hex(pal::H_INPUT))
                .hover(|s| s.bg(hex(pal::INPUT_SOFT)))
                .child(v.add);
            row = row.child(press(d, &id, DeAct::Link(Act::SideAdd), cx), Some(id));
        } else {
            // 足せないときも札を残し、訳を言う（前は理由なく消えた）
            let d = div()
                .flex()
                .flex_none()
                .items_center()
                .self_stretch()
                .gap(u(6.))
                .ml(u(8.))
                .px(u(12.))
                .text_size(u(12.5))
                .font_weight(FontWeight::EXTRA_BOLD);
            let d = d.rounded_t(u(8.)).border_1().border_b_0().border_dashed().border_color(hex(pal::LINE)).text_color(hex(pal::MUTED));
            row = row.child(d.child(v.add).child(div().text_size(u(11.5)).font_weight(FontWeight::SEMIBOLD).child("4 つまで")), None);
        }
        Some(row.done())
    }

    /// 選びの札の並び（name は今の画面のラジオの名前〈de- を付けた物〉）。h は札の高さ（カードの中は低い）。
    fn lk_segs(&mut self, name: &str, xs: &[Seg], h: f32, act: impl Fn(&'static str) -> Act, cx: &mut Cx) -> Div {
        let mut r = Row::new(segs_box());
        for (i, (k, t, on)) in xs.iter().enumerate() {
            let id = probe::id(name, Some(k));
            let d = seg(t, *on, (i, xs.len())).h(u(h)).when(h < 28., |d| d.px(u(9.)).text_size(u(12.)));
            r = r.child(press(d, &id, DeAct::Link(act(k)), cx), Some(id));
        }
        r.done()
    }

    /// 数える物の 3 つの選び。
    pub(super) fn de_linkpick(&mut self, xs: &[Seg], cx: &mut Cx) -> Div {
        let segs = self.lk_segs("de-linkmode", xs, 28., Act::Mode, cx);
        de_row("数える物", div().items_center()).child(segs, None).done()
    }

    /// 「全体」の札の中身（main_w … 右の欄の中身の幅）。
    pub(super) fn de_whole(&mut self, v: &Whole, main_w: f32, cx: &mut Cx) -> Div {
        let col = div().flex().flex_col().gap(u(10.));
        match v {
            Whole::Link { cards, diff, rate, both } => {
                let mut box_ = div().flex().flex_col().gap(u(6.));
                for pair in cards.chunks(2).enumerate() {
                    let mut r = div().flex().items_stretch().gap(u(8.));
                    for (k, c) in pair.1.iter().enumerate() {
                        r = r.child(self.lk_card(pair.0 * 2 + k, c, cx).flex_1());
                    }
                    if pair.1.len() == 1 {
                        r = r.child(div().flex_1());
                    }
                    box_ = box_.child(r);
                }
                box_ =
                    box_.child(hint("軸の値（日・年月・設備名・字）が同じ行をそろえます。「組む ›」で、そのデータの元・軸・値を組みます"));
                let mut extra = de_row("足す値", div().items_center().gap(u(12.)));
                for (k, t, on) in [("diff", "差（実績−目標）", *diff), ("rate", "達成率（実績÷目標 %）", *rate)] {
                    let d = check_label(on, t);
                    if *both {
                        let id = probe::id("de-extra", Some(k));
                        extra = extra.child(press(d, &id, DeAct::Link(Act::Extra(k)), cx), Some(id));
                    } else {
                        extra = extra.child(d.opacity(0.5), None);
                    }
                }
                if !both {
                    extra = extra.child(hint("目標と実績を 1 つずつ決めると使えます"), None);
                }
                col.child(de_row("合わせ方", div()).line(LabelLine::Top).child(box_.w_full(), None).done()).child(extra.done())
            }
            Whole::Calc { cards, axis, bands, full, only, fixed, graph } => {
                let mut box_ = div().flex().flex_col().gap(u(8.));
                for pair in cards.chunks(2).enumerate() {
                    let mut r = div().flex().items_stretch().gap(u(8.));
                    for (k, c) in pair.1.iter().enumerate() {
                        r = r.child(self.lk_calc_card(pair.0 * 2 + k, c, cx).flex_1());
                    }
                    if pair.1.len() == 1 {
                        r = r.child(div().flex_1());
                    }
                    box_ = box_.child(r);
                }
                if let Some((t, cut)) = axis {
                    let mut r = Row::new(div().flex().flex_wrap().items_center().gap(u(10.)))
                        .child(div().text_size(u(12.5)).font_weight(FontWeight::BOLD).text_color(hex(LC_TEXT)).child(t.clone()), None);
                    if let Some((k, n)) = cut {
                        let id = probe::id("lc-cut", Some(k));
                        r = r.child(press(small_btn(&format!("{n}にそろえる")), &id, DeAct::Link(Act::Cut(k)), cx), Some(id));
                    }
                    box_ = box_.child(r.done());
                }
                let mut list = div().flex().flex_col().gap(u(8.));
                for (i, b) in bands.iter().enumerate() {
                    list = list.child(self.lk_band(i, b, cards, bands.len() > 1, main_w - 60., cx));
                }
                let mut foot = Row::new(div().flex().flex_wrap().items_center().gap(u(7.)))
                    .child(div().text_size(u(12.5)).font_weight(FontWeight::BOLD).child("＋ 足す"), None);
                for (k, n) in le::KINDS {
                    let d = self.lk_key(n, 9., 12.5, LC_MARK).border_dashed().border_color(hex(crate::theme::mix(
                        pal::LINE,
                        pal::H_INPUT,
                        0.45,
                    )));
                    if *full {
                        foot = foot.child(d.opacity(0.5), None);
                    } else {
                        let id = probe::id("lc-add", Some(k));
                        foot = foot.child(press(d, &id, DeAct::Link(Act::Add(k)), cx), Some(id));
                    }
                }
                list = list.child(foot.done());
                let xs = [("only", "計算だけ", *only), ("", "元の数も", !*only)];
                let segs = if *fixed {
                    // 効かない形では、いまの描き方だけを淡く見せる
                    xs.iter().enumerate().fold(segs_box(), |r, (i, (_, t, on))| {
                        let d = seg(t, false, (i, 2)).h(u(28.)).cursor_default();
                        r.child(if *on { d.bg(hex(pal::SURFACE_4)) } else { d })
                    })
                } else {
                    self.lk_segs("de-lconly", &xs, 28., |k| Act::Only(k == "only"), cx)
                };
                col.child(de_row("データ", div()).line(LabelLine::Top).child(box_.w_full(), None).done())
                    .child(de_row("計算", div()).line(LabelLine::Top).child(list.w_full(), None).done())
                    .child(de_row("グラフ", div().items_center()).child(segs, None).child(hint(graph), None).done())
            }
        }
    }

    /// 押すと足す・差し込む小さな札（.de-lckeys button・.de-lcadd: 高さ 28・角 7）。
    fn lk_key(&self, t: &str, px: f32, size: f32, ink: u32) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(u(28.))
            .min_w(u(30.))
            .px(u(px))
            .rounded(u(7.))
            .border_1()
            .border_color(hex(pal::LINE))
            .bg(hex(pal::SURFACE))
            .text_size(u(size))
            .font_weight(FontWeight::BOLD)
            .text_color(hex(ink))
            .hover(|s| s.border_color(hex(LC_MARK)).bg(hex(pal::INPUT_SOFT)))
            .child(t.to_string())
    }

    /// 合わせ方のカード 1 枚（.de-lnkcard: 左に役割の色の帯・役割・軸と値・作り方・グラフのどこに出るか）。
    fn lk_card(&mut self, i: usize, c: &Card, cx: &mut Cx) -> Div {
        let rc = role_color(&c.role);
        let go = probe::id("de-tab", Some(&i.to_string()));
        // 組む口は、計算するデータの札と同じ「組む ›」（前は名を押す形で、押せると分かりにくかった）
        let name = Row::new(div().flex().items_center().gap(u(7.)).w_full().min_w_0())
            .child(line(c.title.clone()).flex_1().min_w_0().text_size(u(13.5)).font_weight(FontWeight::BOLD), None)
            .child(press(go_btn("組む ›"), &go, DeAct::Link(Act::Tab(Some(i))), cx), Some(probe::id("de-lnkgo", Some(&i.to_string()))))
            .done();
        let kv = |k: &'static str, t: &str| {
            div()
                .flex()
                .gap(u(8.))
                .text_size(u(12.5))
                .child(div().flex_none().text_color(hex(pal::MUTED)).child(k))
                .child(line(t.to_string()).min_w_0().font_weight(FontWeight::BOLD))
        };
        let roles = self.lk_segs(&format!("de-role-{i}"), &c.roles, 26., move |k| Act::Role(i, k), cx);
        let builds = self.lk_segs(&format!("de-build-{i}"), &c.builds, 26., move |k| Act::Build(i, k), cx);
        let inner = Row::new(div().flex().flex_col().items_start().gap(u(6.)).min_w_0().py(u(9.)).pl(u(14.)).pr(u(10.)))
            .child(name, None)
            .child(roles, None)
            .child(div().flex().flex_col().gap(u(2.)).max_w_full().child(kv("軸", &c.axis)).child(kv("値", &c.val)), None)
            .child(builds, None)
            .child(
                div()
                    .flex()
                    .text_size(u(12.5))
                    .font_weight(FontWeight::BOLD)
                    .child(c.place.0.clone())
                    .child(div().text_color(hex(rc)).child(c.place.1.clone())),
                None,
            )
            .done();
        div()
            .relative()
            .min_w_0()
            .rounded(u(10.))
            .border_1()
            .border_color(hex(pal::LINE))
            .children(left_bar(rc, 5., crate::theme::mix(pal::SURFACE, rc, 0.05)))
            .child(inner)
    }

    /// 計算するデータの札（.de-lccard）。
    fn lk_calc_card(&mut self, i: usize, c: &CalcCard, cx: &mut Cx) -> Div {
        let go = probe::id("de-tab", Some(&i.to_string()));
        let head = Row::new(div().flex().items_center().gap(u(7.)).min_w_0())
            .child(div().flex_none().text_size(u(17.)).font_weight(FontWeight::BOLD).text_color(hex(LC_SIDE[i])).child(c.no), None)
            .child(line(c.name.clone()).flex_1().min_w_0().text_size(u(13.5)).font_weight(FontWeight::BOLD), None)
            .child(press(go_btn("組む ›"), &go, DeAct::Link(Act::Tab(Some(i))), cx), Some(probe::id("de-lnkgo", Some(&i.to_string()))))
            .done();
        let builds = self.lk_segs(&format!("de-build-{i}"), &c.builds, 24., move |k| Act::Build(i, k), cx);
        let total = div()
            .flex()
            .flex_none()
            .items_baseline()
            .gap(u(6.))
            .child(div().text_size(u(16.)).font_weight(FontWeight::BOLD).child(c.total.clone()))
            .child(
                div()
                    .relative()
                    .bottom(u(1.2))
                    .text_size(u(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(hex(pal::MUTED))
                    .child(c.whole.clone()),
            );
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(u(5.))
            .min_w_0()
            .pl(u(15.))
            .pr(u(11.))
            .py(u(8.))
            .rounded(u(10.))
            .border_1()
            .border_color(hex(pal::LINE))
            // 左の帯は図の線・棒の色
            .children(left_bar(LC_SIDE[i], 5., pal::SURFACE))
            .child(head)
            .child(line(c.meta.clone()).text_size(u(12.)).text_color(hex(pal::MUTED)))
            .child(div().flex().flex_wrap().items_center().justify_between().gap(u(6.)).child(total).child(builds))
    }

    /// 計算 1 つ（.de-lcb: 数の入った等式。選ぶ欄の下に、計に使った数）。inner … 帯の外の幅。
    fn lk_band(&mut self, i: usize, b: &Band, cards: &[CalcCard], can_del: bool, inner: f32, cx: &mut Cx) -> Div {
        let at = i.to_string();
        let del = 22.;
        // 欄の幅（.de-lcl: 前・種類・後ろ・＝・答え・×。間 6）
        let rest = inner - 29. - KIND_W - ANS_W - del - 18. - 6. * 5.;
        let data_w = (rest / 2.).clamp(80., 150.);
        let under = |t: &str| div().min_h(u(20.)).line_height(u(24.)).text_size(u(15.)).font_weight(FontWeight::BOLD).child(t.to_string());
        let kind_name = le::KINDS.iter().find(|k| k.0 == b.kind).map_or("", |k| k.1);
        let kid = format!("lc-kind={at}");
        let kind = self.de_select(&kid, kind_name, KIND_W, cx).font_weight(FontWeight::BOLD);
        let kind = Row::new(div().flex().flex_none()).child(kind, Some(kid.into())).done();
        let mut eq = Row::new(div().flex().items_start().gap(u(6.)));
        if let Some((x, y)) = &b.parts {
            let mut part = |k: usize, p: &Part, cx: &mut Cx| {
                let id = format!("lc-side={at}:{k}");
                let bad = p.at.is_none();
                let sel = self
                    .de_select(&id, &p.label, data_w, cx)
                    .bg(hex(pal::SURFACE))
                    .text_size(u(12.5))
                    .font_weight(FontWeight::BOLD)
                    .border_color(hex(if bad { LC_BAD } else { LC_MARK }))
                    .when(bad, |d| d.border_2().text_color(hex(LC_BAD_TEXT)));
                let sel = Row::new(div().flex()).child(sel, Some(id.into())).done();
                div().flex().flex_col().flex_none().items_center().gap(u(3.)).w(u(data_w)).child(sel).child(under(&p.num))
            };
            let (a, c) = (part(0, x, cx), part(1, y, cx));
            eq = eq.child(a, None).child(kind, None).child(c, None);
        } else if let Some((_, sum)) = &b.raw {
            let st = self.fields.de.lctext[i].clone();
            let ring = self.fields.ring(&st);
            let f = edit_field(&st, 30., 13., ring, false)
                .font_weight(FontWeight::BOLD)
                .when(b.error, |d| d.border_2().border_color(hex(LC_BAD)));
            let f = Row::new(div().w_full()).child(f, Some(format!("lc-text={at}").into())).done();
            eq = eq
                .child(kind, None)
                .child(div().flex().flex_col().flex_1().min_w_0().items_center().gap(u(3.)).child(f).child(under(sum)), None);
        }
        let eq_sign = div()
            .flex()
            .flex_none()
            .h(u(30.))
            .min_w(u(18.))
            .items_center()
            .justify_center()
            .text_size(u(18.))
            .text_color(hex(LC_TEXT))
            .child("＝");
        let st = self.fields.de.lcname[i].clone();
        let ring = self.fields.ring(&st);
        let name = Row::new(div().w_full())
            .child(edit_field(&st, 30., 13., ring, false).w_full().font_weight(FontWeight::BOLD), Some(format!("lc-name={at}").into()))
            .done();
        let ans = div()
            .flex()
            .items_baseline()
            .gap(u(4.))
            .text_size(u(21.))
            .line_height(u(24.))
            .font_weight(FontWeight::EXTRA_BOLD)
            .text_color(hex(LC_TEXT))
            .whitespace_nowrap()
            .child(b.ans.clone())
            .when(!b.ans_unit.is_empty(), |d| d.child(div().relative().bottom(u(0.6)).text_size(u(14.)).child(b.ans_unit.clone())));
        let did = probe::id("lc-del", Some(&at));
        let x = icon_btn("×", del, 22., 13., can_del);
        let x = if can_del { press(x, &did, DeAct::Link(Act::Del(i)), cx).into_any_element() } else { x.into_any_element() };
        eq = eq
            .child(if b.parts.is_some() { eq_sign.flex_1() } else { eq_sign }, None)
            .child(div().flex().flex_col().flex_none().items_end().gap(u(3.)).w(u(ANS_W)).child(name).child(ans), None)
            .child(div().mt(u(4.)).child(x), can_del.then_some(did));

        let mut d = div()
            .relative()
            .flex()
            .flex_col()
            .gap(u(6.))
            .py(u(9.))
            .pl(u(15.))
            .pr(u(12.))
            .rounded(u(10.))
            .border_1()
            .border_color(hex(if b.bad { LC_BAD_EDGE } else { LC_EDGE }))
            .children(if b.bad {
                left_bar(LC_BAD, 4., LC_BAD_SOFT)
            } else {
                left_bar(LC_BAR, 4., crate::theme::mix(pal::SURFACE, LC_BAR, 0.05))
            })
            .child(eq.done());
        if b.raw.is_some() {
            let mut ks = Row::new(div().flex().flex_wrap().items_center().gap(u(7.)))
                .child(div().text_size(u(12.)).text_color(hex(pal::MUTED)).child("式に入れる"), None);
            for k in le::keys(cards.len()) {
                let id = probe::id("lc-key", Some(&format!("{at}:{k}")));
                let key = self.lk_key(k, 6., 14., pal::INK);
                ks = ks.child(super::dnd::keep_down(press(key, &id, DeAct::LinkKey(i, k), cx)), Some(id));
            }
            d = d.child(ks.done());
        }
        // 足の段: 知らせ・数か %・単位・小数の桁
        let why = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(u(6.))
            .flex_auto()
            .min_w_0()
            .text_size(u(12.))
            .text_color(hex(pal::MUTED))
            .when(!b.warn.is_empty(), |d| {
                d.child(div().min_w_0().text_size(u(12.5)).font_weight(FontWeight::BOLD).text_color(hex(LC_BAD_TEXT)).child(b.warn.clone()))
            })
            .when(!b.why.is_empty(), |d| d.child(div().min_w_0().child(b.why.clone())));
        let mut foot = Row::new(
            // 知らせは語の途中で折らず、入らなければ 1 行を使う
            div().flex().flex_wrap().items_center().justify_end().gap_x(u(8.)).gap_y(u(4.)).min_h(u(26.)).pr(u(28.)),
        )
        .child(why, None);
        // 数の書き方の欄は 1 つのまとまりで折り返す（ばらすと「単位」の字と欄が別の段に分かれた）
        let mut set = Row::new(div().flex().flex_none().items_center().gap(u(8.)));
        if b.raw.is_some() {
            let segs = self.lk_segs(
                &format!("de-lcpct-{at}"),
                &[("", "数", !b.pct), ("pct", "%", b.pct)],
                26.,
                move |k| Act::Pct(i, k == "pct"),
                cx,
            );
            set = set.child(segs, None);
        }
        if !b.pct {
            let st = self.fields.de.lcunit[i].clone();
            let ring = self.fields.ring(&st);
            set = set
                .child(div().flex_none().text_size(u(12.)).text_color(hex(pal::MUTED)).child("単位"), None)
                .child(edit_field(&st, 26., 12.5, ring, false).flex_none().w(u(76.)), Some(format!("lc-unit={at}").into()));
        }
        let did = format!("lc-dec={at}");
        let dec = self.de_select(&did, &le::dec_text(b.dec), 92., cx).h(u(26.)).text_size(u(12.5)).font_weight(FontWeight::BOLD);
        foot = foot.child(set.child(dec, Some(did.into())).done(), None);
        d.child(foot.done())
    }

    /// データの札の頭（役割か名前・作り方）。
    pub(super) fn de_side(&mut self, v: &Side, cx: &mut Cx) -> Div {
        let i = v.i;
        let st = self.fields.de.stitle.clone();
        let ring = self.fields.ring(&st);
        let empty = st.read(cx).value().is_empty();
        let f = div().relative().flex_1().min_w(u(120.)).child(edit_field(&st, 30., 13., ring, false)).when(empty, |d| {
            let ph =
                line(v.placeholder.clone()).absolute().left(u(9.)).right(u(9.)).top(u(6.)).text_size(u(13.)).text_color(hex(pal::FAINT));
            d.child(ph)
        });
        let id = Some(probe::id("de-stitle", None));
        let head = if v.calc {
            de_row("名前", div().items_center()).child(f, id)
        } else {
            let roles = self.lk_segs(&format!("de-role-{i}"), &v.roles, 28., move |k| Act::Role(i, k), cx);
            de_row("役割", div().items_center())
                .child(roles, None)
                .child(div().ml(u(6.)).text_size(u(12.5)).text_color(hex(pal::H_META)).child("名前"), None)
                .child(f, id)
        };
        let builds = self.lk_segs(&format!("de-build-{i}"), &v.builds, 28., move |k| Act::Build(i, k), cx);
        div()
            .flex()
            .flex_col()
            .gap(u(10.))
            .child(head.done())
            .child(de_row("作り方", div().items_center()).child(builds, None).child(hint(v.hint), None).done())
    }

    /// データの札の足（左右へ動かす・外す）。
    /// on は（左へ・右へ・外す）の順に押せるか。
    pub(super) fn de_sidefoot(&mut self, on: (bool, bool, bool), board: bool, cx: &mut Cx) -> Div {
        let mut r = de_row("", div().items_center());
        for (id, t, on, a) in [
            (probe::id("de-gmove", Some("-1")), "← 左へ".into(), on.0, Act::SideMove(-1)),
            (probe::id("de-gmove", Some("1")), "右へ →".into(), on.1, Act::SideMove(1)),
            (probe::id("de-gdel", None), super::boardedit::del_word(board), on.2, Act::SideDel),
        ] {
            let d = small_btn(&t).when(on && a == Act::SideDel, |d| d.text_color(hex(LC_BAD_TEXT)));
            r = if on { r.child(press(d, &id, DeAct::Link(a), cx), Some(id)) } else { r.child(off_btn(d), None) };
        }
        div().pt(u(8.)).border_t_1().border_color(hex(pal::LINE)).child(r.done())
    }

    /* ---- 手 ---- */

    pub(super) fn link_act(&mut self, a: Act, window: &mut Window, cx: &mut Cx) {
        self.lc_flush(window, cx);
        let srcs = super::compose::sources(self);
        let Some(c) = self.de() else { return };
        // 組む物が替わる手は、右の欄を頭から見せる
        let top = matches!(a, Act::Tab(_) | Act::Mode(_) | Act::SideAdd | Act::SideDel);
        let d = c.link_act(a, &srcs);
        if top {
            self.de_scroll.set_offset(gpui::point(gpui::px(0.), gpui::px(0.)));
        }
        self.after_de(d.msg, d.changed, d.reload, window, cx);
    }

    /// 式の欄に札（データの番号・演算子）を差し込む。焦点が無ければ終わりに足す。
    pub(super) fn link_key(&mut self, i: usize, k: &'static str, window: &mut Window, cx: &mut Cx) {
        let st = self.fields.de.lctext[i].clone();
        let had = gpui::Focusable::focus_handle(st.read(cx), cx).is_focused(window);
        st.update(cx, |s, cx| {
            if !had {
                // 字を入れ直すと、入れる所は終わりに来る
                let v = s.value().to_string();
                s.set_value(format!("{v}{k}"), window, cx);
                s.focus(window, cx);
            } else {
                s.insert(k, window, cx);
            }
        });
        self.link_field(DE_LCTEXT + i, false, window, cx);
    }

    /// 計算の欄・データの名前に打った（now … Enter・欄を出た: 待たずに当てて、式は読みやすい形に直す）。
    pub(super) fn link_field(&mut self, i: usize, now: bool, window: &mut Window, cx: &mut Cx) {
        self.lc_wait = None;
        if now {
            self.link_put(i, cx);
            self.de_sync(window, cx);
            return;
        }
        // 待つ間は問い合わせの口に「待っている」と控える（撮影の道具が、効かせ終わるまで待つ）
        let hold = crate::api::api(cx).hold();
        self.lc_wait = Some((
            i,
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(TYPE_WAIT).await;
                let _ = this.update(cx, |me, cx| {
                    me.lc_wait = None;
                    me.link_put(i, cx);
                });
                drop(hold);
            }),
        ));
    }

    /// 待っている字があれば、いま当てる（ほかの物を押す前に）。
    pub(super) fn lc_flush(&mut self, window: &mut Window, cx: &mut Cx) {
        if let Some((i, _)) = self.lc_wait.take() {
            self.link_field(i, true, window, cx);
        }
    }

    fn link_put(&mut self, i: usize, cx: &mut Cx) {
        let v = self.fields.de.all()[i].read(cx).value().to_string();
        let Some(c) = self.de() else { return };
        let was = c.p["link"].clone();
        match i {
            DE_STITLE => c.set_side_title(&v),
            i if i >= DE_LCUNIT => c.link_type("unit", i - DE_LCUNIT, &v),
            i if i >= DE_LCTEXT => c.link_type("text", i - DE_LCTEXT, &v),
            i => c.link_type("name", i - DE_LCNAME, &v),
        }
        if c.p["link"] != was {
            self.de_changed(cx);
        }
        cx.notify();
    }

    /// 打つ欄を組みの字にそろえる（読めない式を直している欄はそのまま）。
    pub(super) fn link_sync(&mut self, window: &mut Window, cx: &mut Cx) {
        let Some(c) = self.input.edit.as_ref().and_then(|e| e.compose.as_ref()) else { return };
        let title = c.side_at().and_then(|i| c.p["link"]["sides"][i]["title"].as_str()).unwrap_or("").to_string();
        let de = &self.fields.de;
        let mut want = vec![(de.stitle.clone(), title)];
        for i in 0..crate::model::link::MAX {
            let k = c.link.calcs.get(i).cloned().unwrap_or_default();
            want.push((de.lcname[i].clone(), k.name));
            want.push((de.lcunit[i].clone(), k.unit));
            let text = if k.error.is_empty() { crate::model::link::show(&k.text) } else { k.text };
            want.push((de.lctext[i].clone(), text));
        }
        for (st, v) in want {
            if st.read(cx).value() != v.as_str() {
                Self::set_field(&st, &v, window, cx);
            }
        }
    }
}
