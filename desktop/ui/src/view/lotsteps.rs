//! 選んだロットの工程表（段 G2c-4h-2。今の画面の stepsOf・lgDrawer・lotSteps）。字と幅は model::lotflow::steps が決め、ここは描くだけ。

use super::look::Ink;
use super::panel::{Hit, Nums};
use crate::model::lotflow::pick::Press;
use crate::model::lotflow::steps::{Drawer, Sheet, Steps, Tabs, COLS, HEAD, NOTE, PANEL_SUB, ROW, SPLIT};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{alpha, hex};
use gpui::prelude::*;
use gpui::{div, point, px, BoxShadow, Div, FontWeight, ScrollHandle, SharedString};

/// 待ちの帯・印の灰（.lg-tw の --lg-grid・--lg-gray）
const WAIT: u32 = 0xe3e7e9;
const GRAY: u32 = 0x5a6f77;
const HEADS: [&str; 5] = ["工程", "開始", "終了", "作業", "待ち"];
/// 時間の内訳の棒の高さ
const BAR: f32 = 9.;

fn warn(ink: Ink) -> gpui::Hsla {
    hex(if ink.night() { pal::AMBER_LINE } else { pal::WARN_INK })
}

fn bold(t: impl Into<SharedString>) -> Div {
    div().flex_none().font_weight(FontWeight::BOLD).child(t.into())
}

/// 選んだロットを外す ×
pub fn unpick(nums: &mut Nums, row: Row, ink: Ink, at: &str) -> Row {
    let d = div().flex().flex_none().items_center().justify_center().w(u(24.)).h(u(22.)).pb(u(2.)).rounded(u(999.)).text_size(u(16.));
    let id = probe::id("lg-unpick", Some(&format!("{}{at}", nums.panel)));
    let d = d.text_color(hex(ink.ink)).hover(|s| s.bg(alpha(pal::MUTED, 0.14))).child("×");
    let el = (nums.hook)(d, Hit::Pick(Press::Clear), &id);
    row.child(el, Some(id))
}

/// 斜線の入った、作業中の帯
fn work(w: f32, h: f32, color: u32, run: bool) -> Div {
    let d = div().flex_none().relative().w(u(w)).h(u(h)).overflow_hidden().rounded_r(u(2.)).bg(hex(color));
    d.when(run, |d| d.child(super::gantt::stripes(w, h, 5., 2., alpha(0xffffff, 0.55))))
}

/// 頭の凡例（待ち・長い待ち▲〈工程の平均より長い〉・作業）
fn key(color: u32, note: bool, z: f32, ink: Ink) -> Div {
    let sw = |c: u32| div().flex_none().ml(u(6.)).w(u(14.)).h(u(8.)).rounded(u(2.)).bg(hex(c));
    let d = div().flex().flex_none().items_center().gap(u(4.)).text_size(u(z)).text_color(hex(ink.muted));
    d.child(sw(WAIT))
        .child("待ち")
        .child(sw(pal::AMBER_LINE))
        .child("長い待ち")
        .child(bold("▲").text_color(warn(ink)))
        .when(note, |d| d.child(NOTE))
        .child(sw(color))
        .child("作業")
}

fn who(st: &Steps, lt: bool, ink: Ink) -> Div {
    let name = div().flex_none().text_size(u(16.)).font_weight(FontWeight::EXTRA_BOLD).child(st.name.clone());
    let d = div().flex().flex_none().items_center().gap(u(8.)).text_color(hex(ink.ink));
    d.child(div().flex_none().size(u(12.)).rounded(u(3.)).bg(hex(st.color)))
        .child(name)
        .when(lt, |d| d.child(div().flex_none().text_size(u(12.)).text_color(hex(ink.muted)).child(st.lt.clone())))
        .when(st.split, |d| d.child(bold(SPLIT).ml(u(6.)).text_size(u(13.)).text_color(warn(ink))))
}

/// 長い待ちの工程の数と、その待ちの和
fn sum(st: &Steps, ink: Ink) -> Div {
    let d = div().flex().flex_none().items_center().gap(u(4.)).text_size(u(12.5)).text_color(hex(ink.muted));
    match &st.long {
        Some((n, t)) => {
            let b = |t: String| bold(t).text_color(warn(ink));
            d.child("長い待ち").child(b(n.to_string())).child("工程・計").child(b(t.clone()))
        }
        None => d.child("長い待ちなし"),
    }
}

/// 表の見出し（送っても上に残す）
fn heads(cols: &[f32; 5], pad: (f32, f32), h: f32, wide: bool, ink: Ink) -> Div {
    let cell = |i: usize| {
        let d = div().flex_none().w(u(cols[i])).pl(u(pad.0)).pr(u(pad.1)).child(HEADS[i]);
        d.when(i > 2, |d| d.text_right())
    };
    let last = div().flex().flex_1().min_w_0().overflow_hidden().pl(u(pad.0)).gap(u(6.)).child("時間の内訳");
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(h))
        .border_b_1()
        .border_color(hex(ink.line))
        .text_size(u(12.))
        .font_weight(FontWeight::BOLD)
        .text_color(hex(ink.muted))
        .children((0..5).map(cell))
        .child(last.when(wide, |d| d.child(div().font_weight(FontWeight::NORMAL).child("（このロットで最も長い行＝全幅）"))))
}

/// 表の行（w … 表の幅・h … 行の高さ）
fn rows(st: &Steps, w: f32, h: f32, ink: Ink, nums: &mut Nums) -> Div {
    let (cols, pad) = (st.cols, st.pad);
    let room = (w - cols.iter().sum::<f32>() - pad.0 - pad.1).max(20.);
    let mut out = div().flex().flex_col().flex_none();
    for (k, r) in st.rows.iter().enumerate() {
        let cell = |i: usize| div().flex().flex_none().items_center().h_full().w(u(cols[i])).pl(u(pad.0)).pr(u(pad.1));
        let mut name = Row::new(cell(0).font_weight(FontWeight::BOLD)).child(div().flex_none().child(r.name.clone()), None);
        if r.n > 1 {
            let id = probe::id("lg-batch", Some(&format!("{}:{k}", nums.panel)));
            let d = div().flex().flex_none().items_center().ml(u(6.)).h(u(15.)).px(u(6.)).rounded(u(3.)).bg(hex(st.color));
            // 押せる物の輪（棒の色の札だけだと、押せると分からない）
            let ring = |c: u32, w: f32| {
                let offset = point(px(0.), px(0.));
                vec![BoxShadow { color: hex(c), offset, blur_radius: px(0.), spread_radius: u(w), inset: false }]
            };
            let d = d.border_1().border_color(hex(ink.surface)).shadow(ring(GRAY, 1.));
            let d = d.text_size(u(11.5)).text_color(hex(pal::ON_FILL)).hover(|s| s.shadow(ring(ink.ink, 2.))).child(format!("×{}", r.n));
            let el = (nums.hook)(d, Hit::Pick(Press::Batch(r.batch.clone())), &id);
            name = name.child(el, Some(id));
        }
        let muted = |d: Div, on: bool| d.when(on, |d| d.text_color(hex(ink.muted)));
        let wait = cell(4).justify_end().when(r.long, |d| {
            let bg = if ink.night() { alpha(pal::AMBER_LINE, 0.2) } else { hex(pal::AMBER_SOFT) };
            d.bg(bg).font_weight(FontWeight::BOLD).text_color(warn(ink)).child(div().flex_none().mr(u(4.)).child("▲"))
        });
        // 短い待ち・作業も、あることが見えるように 1px は出す
        let part = |x: f32| if x > 0. { (x * room).max(1.) } else { 0. };
        let long = if r.long { pal::AMBER_LINE } else { WAIT };
        let bars = div().flex().flex_1().min_w_0().items_center().h_full().pl(u(pad.0));
        let bars = bars.child(div().flex_none().w(u(part(r.bar.0))).h(u(BAR)).rounded_l(u(2.)).bg(hex(long))).child(work(
            part(r.bar.1),
            BAR,
            st.color,
            r.run,
        ));
        let row = div().flex().flex_none().items_center().h(u(h)).border_b_1().border_color(hex(ink.line));
        let row = row
            .child(name.done())
            .child(cell(1).child(r.cells[0].clone()))
            .child(cell(2).child(r.cells[1].clone()))
            .child(muted(cell(3).justify_end(), r.no_work).child(r.cells[2].clone()))
            .child(muted(wait, r.first).child(r.cells[3].clone()));
        out = out.child(row.child(bars));
    }
    out.text_size(u(13.)).text_color(hex(ink.ink)).whitespace_nowrap()
}

/// 縦に送れる表（見出しは残す）と、隠れた行の知らせ。(w, h) … 表の幅・見出しと行の見える高さ・行の高さ
fn table(st: &Steps, (w, h, row): (f32, f32, f32), wide: bool, scroll: Option<&ScrollHandle>, ink: Ink, nums: &mut Nums) -> Div {
    let k = f32::from(u(1.)).max(0.01);
    let view = (h - row).max(0.);
    let all = row * st.rows.len() as f32;
    let top = scroll.map_or(0., |s| (-f32::from(s.offset().y) / k).clamp(0., (all - view).max(0.)));
    let body = div().id(SharedString::from(format!("lg-tab={}", nums.panel))).flex().flex_col().flex_none().h(u(view)).overflow_y_scroll();
    let body = match scroll {
        Some(s) => body.track_scroll(s),
        None => body,
    };
    let body = body.child(rows(st, w, row, ink, nums));
    // 見えていない行（下の端が 2px より下に出る行）と、その中の長い待ち
    let hid: Vec<_> = st.rows.iter().enumerate().filter(|(i, _)| (*i as f32 + 1.) * row > top + view + 2.).collect();
    let up = hid.iter().filter(|(_, r)| r.long).count();
    let mut out = Row::new(div().relative().flex().flex_col().flex_none().w(u(w)).h(u(h)).overflow_hidden())
        .child(heads(&st.cols, st.pad, row, wide, ink), None)
        .child(body, None);
    if !hid.is_empty() {
        let id = probe::id("lg-more", Some(nums.panel));
        let d = div().absolute().right(u(10.)).bottom(u(3.)).flex().items_center().h(u(22.)).px(u(10.)).rounded(u(999.)).border_1();
        let d = d.border_color(hex(ink.line)).bg(hex(ink.surface)).text_size(u(12.)).font_weight(FontWeight::BOLD).text_color(hex(ink.ink));
        let d = d.hover(|s| s.border_color(hex(GRAY))).child(format!("▼ あと {} 工程", hid.len()));
        let d = d.when(up > 0, |d| d.child(div().text_color(warn(ink)).child(format!("・▲ {up}"))));
        let el = (nums.hook)(d, Hit::StepsEnd, &id);
        out = out.child(el, Some(id));
    }
    out.done()
}

/// 図の下の引き出し
pub fn drawer(t: &Drawer, w: f32, scroll: Option<&ScrollHandle>, ink: Ink, nums: &mut Nums) -> Div {
    let [note, keys, total] = t.show;
    let st = &t.steps;
    let head = div().flex().flex_none().items_center().gap(u(14.)).h(u(HEAD - 3.)).px(u(6.)).whitespace_nowrap().overflow_hidden();
    let mut head = Row::new(head).child(who(st, true, ink), None);
    if total {
        head = head.child(sum(st, ink), None);
    }
    head = head.child(div().flex_1(), None);
    if keys {
        head = head.child(key(st.color, note, 11.5, ink), None);
    }
    let head = unpick(nums, head, ink, ":det").done();
    let tab = table(st, (w, t.h - HEAD + 2., ROW), w > 820., scroll, ink, nums);
    let d = div().absolute().left_0().bottom_0().w(u(w)).h(u(t.h)).flex().flex_col().border_t_1().border_color(hex(ink.line));
    d.bg(hex(ink.surface)).child(head).child(tab)
}

/// 何本も選んだときの、表に出すロットの札と、前後へ送る口
fn tabs(t: &Tabs, mut row: Row, ink: Ink, nums: &mut Nums) -> Row {
    if !t.word.is_empty() {
        row = row.child(div().flex_none().text_size(u(12.)).text_color(hex(ink.muted)).child(t.word.clone()), None);
    }
    for (i, (key, name, on)) in t.tabs.iter().enumerate() {
        let id = probe::id("lg-focus", Some(&format!("{}:{i}", nums.panel)));
        let c = if *on { ink.ink } else { ink.muted };
        let d = div().flex().flex_none().items_center().h(u(18.)).px(u(6.)).border_b_2().text_size(u(12.)).font_weight(FontWeight::BOLD);
        let d = d.border_color(if *on { hex(c) } else { alpha(0, 0.) }).text_color(hex(c)).hover(|s| s.text_color(hex(ink.ink)));
        let el = (nums.hook)(d.child(name.clone()), Hit::Pick(Press::Focus(key.clone())), &id);
        row = row.child(el, Some(id));
    }
    let Some((prev, at, n, next)) = &t.go else { return row };
    let mut go = Row::new(
        div()
            .flex()
            .flex_none()
            .items_center()
            .h(u(26.))
            .border_1()
            .border_color(hex(GRAY))
            .rounded(u(6.))
            .bg(hex(ink.surface))
            .overflow_hidden(),
    );
    for (word, key, dir) in [("‹", prev, "prev"), ("›", next, "next")] {
        let id = probe::id("lg-step", Some(&format!("{}:{dir}", nums.panel)));
        let d =
            div().flex().flex_none().items_center().justify_center().size(u(24.)).pb(u(3.)).text_size(u(18.)).font_weight(FontWeight::BOLD);
        let d = d.text_color(hex(ink.ink)).hover(|s| s.bg(alpha(pal::MUTED, 0.14))).child(word);
        let el = (nums.hook)(d, Hit::Pick(Press::Focus(key.clone())), &id);
        go = go.child(el, Some(id));
        if dir == "prev" {
            let d = div().flex().flex_none().items_center().h_full().px(u(7.)).border_l_1().border_r_1().border_color(hex(ink.line));
            go = go.child(d.text_size(u(13.)).font_weight(FontWeight::BOLD).child(format!("{at}／{n}")), None);
        }
    }
    row.child(go.done(), None)
}

/// 工程表のパネル
pub fn sheet(t: &Sheet, w: f32, h: f32, scroll: Option<&ScrollHandle>, ink: Ink, nums: &mut Nums) -> Div {
    if !t.empty.is_empty() {
        return super::panel::note(&t.empty, ink);
    }
    let frame = div().relative().size_full().flex().flex_col();
    let Some(st) = &t.steps else {
        // 選ぶ前も表の見出しを出す（どんな表が出るかを先に見せる）
        let (say, more) = &t.say;
        let say = div().text_size(u(13.)).text_color(hex(ink.muted)).text_center().child(say.clone());
        let more = div().text_size(u(12.)).text_color(hex(ink.muted)).text_center().child(more.clone());
        let empty = div().flex().flex_col().flex_1().min_h_0().items_center().justify_center().gap(u(3.)).px(u(12.)).child(say).child(more);
        return frame.child(heads(&COLS, (10., 14.), 20., t.wide, ink)).child(empty);
    };
    let [note, keys, total] = t.show;
    let head = div().flex().flex_none().items_center().gap(u(14.)).h(u(t.head)).px(u(10.)).whitespace_nowrap().overflow_hidden();
    let mut head = Row::new(head).child(who(st, t.lt && !t.sub, ink), None);
    if total && !t.sub {
        head = head.child(sum(st, ink), None);
    }
    if let Some(x) = &t.tabs {
        let set = tabs(x, Row::new(div().flex().flex_none().items_center().gap(u(4.))), ink, nums).done();
        head = head.child(set, None);
    }
    head = head.child(div().flex_1(), None);
    if keys && !t.sub {
        head = head.child(key(st.color, note, 12., ink), None);
    }
    let sub = t.sub.then(|| {
        let d = div().flex().flex_none().items_center().gap(u(14.)).h(u(PANEL_SUB)).px(u(10.)).whitespace_nowrap().overflow_hidden();
        let d = d.child(div().flex_none().text_size(u(12.)).text_color(hex(ink.muted)).child(st.lt.clone())).child(sum(st, ink));
        d.child(div().flex_1()).when(keys, |d| d.child(key(st.color, note, 12., ink)))
    });
    let top = t.head + if t.sub { PANEL_SUB } else { 0. };
    let row = 16. + 2. * t.pad;
    let tab_h = (row * (st.rows.len() + 1) as f32).min(h - top);
    frame.child(head.done()).children(sub).child(table(st, (w, tab_h, row), t.wide, scroll, ink, nums))
}
