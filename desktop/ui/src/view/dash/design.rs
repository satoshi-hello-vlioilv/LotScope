//! 組む所のデザインのタブ（段 G2c-3a。今の画面の dashboard-editor.js の #deTheme・#deLook・#deDesign）: テーマ（見せ方・スタイル・色の組を
//! 一度に）→ 見せ方（パネルの枠と地 9 つ）と数字の形（数・目標までの棒・メーター。棒とメーターは目標の欄）→ スタイル（棒・線・点の描き方）→
//! 色の組（カラフル・自分の色・単色の濃淡）。デザインと書式のタブは左のカラムを畳んで全幅（is-pane-wide: 節の余白 12 16 14・見出し 14px）。
//! 決まり（何を選べるか・押すと組みがどう変わるか）は model::look が持ち、ここは描いて押した物を DeAct につなぐ。

use super::compose::{press, Cx, DeAct};
use super::Dashboard;
use crate::model::look::{Chip, Design, PalChip, PalGroup, Theme};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::view::look::{frame_icon, style_icon, swatches, theme_mini};
use crate::widgets::{alpha, edit_field, hex};
use gpui::prelude::*;
use gpui::{div, Div, FontWeight, SharedString, Stateful};
use gpui_component::color_picker::ColorPicker;
use gpui_component::Sizable;

/// 節の地（.de-sec: color-mix(surface 70%, #f4f7fa)）と縁（--line-soft の既定 #e3e8ee）。
const SEC_BG: u32 = 0xfcfdfe;
const SEC_LINE: u32 = 0xe3e8ee;
/// 節の左右の余白と枠（全幅のとき 16・枠 1）
const SEC_PAD: f32 = 16.;
/// 自分の色の札の数の上限（model::look::CUSTOM_MAX）
use crate::model::look::CUSTOM_MAX;

/// 選ぶ札の地・縁・字（選んでいる札は淡い藍の地と藍の縁と字。ほかは編集の琥珀の淡い地と縁）。
fn pick(d: Div, on: bool) -> Div {
    let (bg, line, ink) = if on { (pal::INPUT_SOFT, pal::H_INPUT, pal::H_INPUT) } else { (pal::EDIT_FIELD, pal::EDIT_LINE, pal::H_META) };
    d.border_1().border_color(hex(line)).bg(hex(bg)).text_color(hex(ink)).hover(|s| s.border_color(hex(pal::H_INPUT)))
}

/// 節（.de-sec: 枠・角 10・余白 12 16 14・見出し 14px 800 と小さな説明 12px）。
pub(super) fn sec(title: &str, small: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(u(10.))
        .px(u(SEC_PAD))
        .pt(u(12.))
        .pb(u(14.))
        .rounded(u(10.))
        .border_1()
        .border_color(hex(SEC_LINE))
        .bg(hex(SEC_BG))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(u(8.))
                .child(div().text_size(u(14.)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::INK)).child(title.to_string()))
                .child(div().text_size(u(12.)).font_weight(FontWeight::SEMIBOLD).text_color(hex(pal::MUTED)).child(small.to_string())),
        )
}

/// 格子（cols 列・間 gap。最後の段は空きの升で埋めて幅をそろえる）。押す物は名前と一緒に渡す。
fn grid(items: Vec<(Stateful<Div>, SharedString)>, cols: usize, gap: f32) -> Div {
    let cols = cols.max(1);
    let mut col = div().flex().flex_col().gap(u(gap));
    let mut it = items.into_iter().peekable();
    while it.peek().is_some() {
        let mut row = Row::new(div().flex().gap(u(gap)));
        let mut n = 0;
        for (el, id) in it.by_ref().take(cols) {
            // 升は余白の無い箱にし、札はその幅いっぱい（札の余白と枠が伸びる量に入らない。空きの升と同じ幅になる）
            row = row.child(div().flex_1().flex_basis(gpui::relative(0.)).min_w_0().child(el.w_full()), Some(id));
            n += 1;
        }
        for _ in n..cols {
            row = row.child(div().flex_1().flex_basis(gpui::relative(0.)), None);
        }
        col = col.child(row.done());
    }
    col
}

/// 幅 w に最小の幅 min の升が入るだけの列（CSS の repeat(auto-fill, minmax(min, 1fr))）。
fn fill_cols(w: f32, min: f32, gap: f32) -> usize {
    (((w + gap) / (min + gap)).floor() as usize).max(1)
}

impl Dashboard {
    /// デザインのタブの節（w … 組む所の中身の幅）。
    pub(super) fn de_design(&mut self, d: &Design, w: f32, cx: &mut Cx) -> Vec<Div> {
        let inner = w - SEC_PAD * 2. - 2.;
        let mut out = Vec::new();
        if !d.themes.is_empty() {
            let items = d.themes.iter().enumerate().map(|(i, t)| theme_btn(i, t, cx)).collect();
            out.push(sec("テーマ", "見せ方・スタイル・色の組を一度に当てる").child(grid(items, 4, 5.)));
        }
        let frames = d.frames.iter().map(|f| frame_btn(f, cx)).collect();
        out.push(sec("見せ方", "パネルの枠と地").child(grid(frames, 3, 5.)));
        if let Some(k) = &d.kpi {
            out.push(self.de_kpi_look(k, cx));
        }
        if !d.styles.is_empty() {
            let items = d.styles.iter().map(|s| style_btn(s, d.style_color, cx)).collect();
            out.push(sec("スタイル", "棒・線・点の描き方").child(grid(items, fill_cols(inner, 140., 5.), 5.)));
        }
        if !d.pals.is_empty() {
            let mut box_ = div().flex().flex_col().gap(u(6.));
            for g in &d.pals {
                box_ = box_.child(pal_group(g, inner, cx));
                // 自分の色の並び（カラフルの格子の下。小さい窓でも送らずに届く）
                if !g.mono {
                    if let Some(own) = &d.own {
                        box_ = box_.child(self.de_own(own, cx));
                    }
                }
            }
            out.push(sec("色の組", "系列・項目の色").child(box_));
        }
        out
    }

    /// 数字の形（数・目標までの棒・メーター）と、棒・メーターのときの目標の欄・空のときの知らせ。
    fn de_kpi_look(&mut self, k: &crate::model::look::KpiLook, cx: &mut Cx) -> Div {
        let mut segs = Row::new(super::compose::segs_box());
        for (i, c) in k.segs.iter().enumerate() {
            let id = probe::id("de-kpilook", Some(&c.key));
            segs =
                segs.child(press(super::compose::seg(&c.name, c.on, (i, k.segs.len())), &id, DeAct::KpiLook(c.key.clone()), cx), Some(id));
        }
        let mut row = Row::new(div().flex().flex_wrap().items_center().gap(u(8.)))
            .child(
                div()
                    .flex_none()
                    .w(u(52.))
                    .text_size(u(12.5))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .text_color(hex(pal::H_META))
                    .child("数字"),
                None,
            )
            .child(segs.done(), None);
        if let Some(has) = k.target {
            let st = &self.fields.de.target;
            let ring = self.fields.ring(st);
            row = row
                .child(div().flex_none().text_size(u(12.5)).text_color(hex(pal::H_META)).child("目標"), None)
                .child(div().flex_none().w(u(84.)).child(edit_field(st, 30., 13., ring, false)), Some(probe::id("de-target", None)));
            if !has {
                row = row.child(
                    div()
                        .flex_none()
                        .text_size(u(12.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(hex(pal::WARN_INK))
                        .child("目標を入れると出ます"),
                    None,
                );
            }
        }
        row.done()
    }

    /// 自分の色の並び（色の見本を押して直す〈色を選ぶ面〉・× で外す〈1 色のときは外せない〉・＋ 色〈10 色まで〉）。
    fn de_own(&mut self, own: &[u32], cx: &mut Cx) -> Div {
        let mut row = Row::new(div().flex().flex_wrap().items_center().gap(u(6.)))
            .child(div().text_size(u(11.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child("自分の色"), None);
        for (i, _) in own.iter().enumerate() {
            let Some(st) = self.fields.own.get(i) else { break };
            let picker = ColorPicker::new(st).small().accessibility_label(format!("{} 番目の色", i + 1));
            let alone = own.len() <= 1;
            let x = div()
                .flex()
                .items_center()
                .justify_center()
                .w(u(18.))
                .h(u(24.))
                .text_size(u(13.))
                .text_color(alpha(pal::MUTED, if alone { 0.3 } else { 1. }))
                .child("×");
            let xid = probe::id("de-palx", Some(&i.to_string()));
            let x: gpui::AnyElement = if alone { x.into_any_element() } else { press(x, &xid, DeAct::PalX(i), cx).into_any_element() };
            let pc = Row::new(swatch_box())
                .child(
                    div().flex().items_center().justify_center().w(u(26.)).h(u(24.)).child(picker),
                    Some(probe::id("de-palc", Some(&i.to_string()))),
                )
                .child(x, Some(xid));
            row = row.child(pc.done(), None);
        }
        let full = own.len() >= CUSTOM_MAX;
        let add = div()
            .flex()
            .items_center()
            .h(u(28.))
            .px(u(10.))
            .rounded(u(7.))
            .border_1()
            .border_color(hex(pal::LINE))
            .bg(hex(pal::SURFACE))
            .text_size(u(12.5))
            .font_weight(FontWeight::BOLD)
            .text_color(alpha(pal::INK, if full { 0.4 } else { 1. }))
            .child("＋ 色");
        let id = probe::id("de-paladd", None);
        row = if full { row.child(add, Some(id)) } else { row.child(press(add, &id, DeAct::PalAdd, cx), Some(id)) };
        row.done()
    }
}

/// テーマの札（.de-theme: 縦に見本の絵と名前・角 9）。
fn theme_btn(i: usize, t: &Theme, cx: &mut Cx) -> (Stateful<Div>, SharedString) {
    let d = div()
        .flex()
        .flex_col()
        .items_center()
        .gap(u(2.))
        .pt(u(4.))
        .px(u(3.))
        .pb(u(3.))
        .rounded(u(9.))
        .text_size(u(12.))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap()
        .child(theme_mini(&t.colors, &t.style, &t.frame))
        .child(t.name.clone());
    let id = probe::id("de-theme", Some(&i.to_string()));
    (press(pick(d, t.on), &id, DeAct::Theme(i), cx), id)
}

/// 見せ方の札（.de-frame: 枠の絵と名前・高さ 30・角 7・左寄せ）。
fn frame_btn(f: &Chip, cx: &mut Cx) -> (Stateful<Div>, SharedString) {
    let d = div()
        .flex()
        .items_center()
        .gap(u(6.))
        .h(u(30.))
        .px(u(9.))
        .rounded(u(7.))
        .text_size(u(12.5))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap()
        .child(frame_icon(&f.key))
        .child(f.name.clone());
    let id = probe::id("de-frame", Some(&f.key));
    (press(pick(d, f.on), &id, DeAct::Frame(f.key.clone()), cx), id)
}

/// スタイルの札（.de-sty: 縦に絵〈系列の色の頭で描く〉と名前・角 8）。
fn style_btn(s: &Chip, c: u32, cx: &mut Cx) -> (Stateful<Div>, SharedString) {
    let d = div()
        .flex()
        .flex_col()
        .items_center()
        .gap(u(2.))
        .pt(u(5.))
        .px(u(6.))
        .pb(u(4.))
        .rounded(u(8.))
        .text_size(u(12.))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap()
        .child(style_icon(c, &s.key))
        .child(s.name.clone());
    let id = probe::id("de-sty", Some(&s.key));
    (press(pick(d, s.on), &id, DeAct::Sty(s.key.clone()), cx), id)
}

/// 色の組のまとまり（.de-palg: 小さな見出しと格子。カラフルは 150px からの格子・単色の濃淡は 5 列で見本は 4 色）。
fn pal_group(g: &PalGroup, w: f32, cx: &mut Cx) -> Div {
    let items = g.chips.iter().map(|c| pal_btn(c, g.mono, cx)).collect();
    let cols = if g.mono { 5 } else { fill_cols(w, 150., 4.) };
    div()
        .flex()
        .flex_col()
        .gap(u(3.))
        .child(div().text_size(u(11.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(g.name.clone()))
        .child(grid(items, cols, 4.))
}

/// 色の組の札（.de-pal: 見本の色の帯と名前・高さ 30〈単色の濃淡は 28〉・角 7）。
fn pal_btn(c: &PalChip, mono: bool, cx: &mut Cx) -> (Stateful<Div>, SharedString) {
    let cs: Vec<u32> = c.colors.iter().take(if mono { 4 } else { 6 }).copied().collect();
    let d = div()
        .flex()
        .items_center()
        .gap(u(6.))
        .h(u(if mono { 28. } else { 30. }))
        .pl(u(if mono { 5. } else { 6. }))
        .pr(u(if mono { 6. } else { 9. }))
        .rounded(u(7.))
        .text_size(u(12.5))
        .font_weight(FontWeight::BOLD)
        .whitespace_nowrap()
        .overflow_hidden()
        .child(swatches(&cs))
        .child(c.name.clone());
    let id = probe::id("de-pal", Some(&c.key));
    (press(pick(d, c.on), &id, DeAct::Pal(c.key.clone()), cx), id)
}

/// 色の見本を包む箱（自分の色と、書式のタブの数の字の色で同じ形）。
pub(super) fn swatch_box() -> Div {
    div().flex().items_center().p(u(2.)).rounded(u(7.)).border_1().border_color(hex(pal::EDIT_LINE)).bg(hex(pal::EDIT_FIELD))
}
