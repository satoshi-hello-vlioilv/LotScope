//! 組む所の書式のタブ（段 G2c-3b。今の画面の dashboard-editor.js の fmtHtml・numFmtHtml・alignHtml）: 表示形式（見本の表 → 数字の単位 →
//! 分類の札 → 分類ごとの欄）と、数字・表の配置と字。グラフの数値と軸・凡例と基準線・系列は後の段（G2c-3c）の知らせ。
//! 欄の並びは今の画面の .de-ngrid（名前 70・欄・名前 48・欄。2 つ目の名前の列は 1 つ目の欄の幅の最大でそろえる）。
//! 決まり（何を出すか・押すと p.fmt がどう変わるか）は model::fmttab が持ち、ここは描いて押した物を DeAct につなぐ。

use super::compose::{check_label, hint, hint_small, press, seg, segs_box, Cx, DeAct};
use super::design::{sec, swatch_box};
use super::Dashboard;
use crate::model::fmttab::{AlignSec, NumChange, NumSec, CODE_EXAMPLES};
use crate::model::look::Chip;
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{edit_field, hex};
use gpui::prelude::*;
use gpui::{div, AnyElement, Div, FontWeight, SharedString};
use gpui_component::color_picker::ColorPicker;
use gpui_component::Sizable;

/// 名前の列（.de-gl: 84 と 48。今の画面の節の中は 70 で「千・万で割る」が欄に触れるので、節の外の 84 にする）と間（8）・
/// 前後の字の欄の幅（.de-ntx 132）・数字の単位の欄の幅（空のときの案内「（表示形式の字を使っています）」が切れない 216。今の画面は 150 で切れる）・欄の字の大きさ。
const GL: f32 = 84.;
const GL2: f32 = 48.;
const GAP: f32 = 8.;
const NTX: f32 = 132.;
const UNIT_W: f32 = 216.;
const FS: f32 = 13.;
/// 読めない書式コードの知らせの字の色（.de-nwarn）と、見本の表の見出しの色（.de-nstbl th）。
const WARN: u32 = 0xa33a2c;
const TH: u32 = 0x4b5a68;
/// 見本の数と単位の行の高さ（GPUI は行の中の基線で並べないので、同じ高さの箱に入れて単位を下げて基線を合わせる）。
const SAMPLE_LH: f32 = 22.;
/// 負の数の赤の札の字（.de-seg.is-red）
const NEG_RED: u32 = 0xc62828;

/// 名前（.de-gl: 12.5px 800・折り返さない）。
fn gl(t: &str, w: f32) -> Div {
    div()
        .flex_none()
        .w(u(w))
        .text_size(u(12.5))
        .font_weight(FontWeight::EXTRA_BOLD)
        .text_color(hex(pal::H_META))
        .whitespace_nowrap()
        .child(t.to_string())
}

/// 札の並び（選んだ札の鍵を押すと act）。
fn segs(name: &str, list: &[Chip], act: impl Fn(&str) -> DeAct, cx: &mut Cx) -> Div {
    let mut row = Row::new(segs_box());
    for (i, c) in list.iter().enumerate() {
        let id = probe::id(name, Some(&c.key));
        row = row.child(press(seg(&c.name, c.on, i > 0).px(u(6.)).whitespace_nowrap(), &id, act(&c.key), cx), Some(id));
    }
    row.done()
}

/// 押す字（.de-link: 12px・藍・下線）。
fn link(t: &str) -> Div {
    div().flex_none().text_size(u(12.)).text_color(hex(pal::H_INPUT)).underline().child(t.to_string())
}

/// 小さな枠の押す物（.pv-btn）。
fn btn(t: &str) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(26.))
        .px(u(10.))
        .rounded(u(6.))
        .border_1()
        .border_color(hex(pal::LINE))
        .bg(hex(pal::SURFACE))
        .text_size(u(12.))
        .font_weight(FontWeight::BOLD)
        .text_color(hex(pal::INK))
        .child(t.to_string())
}

/// 格子の 1 行（名前・欄、あれば 2 つ目の名前・欄）。c2w … 1 つ目の欄の列の幅（2 つ目の名前の列をそろえる）。
struct Line {
    label: &'static str,
    first: (AnyElement, Option<SharedString>),
    second: Option<(&'static str, AnyElement, Option<SharedString>)>,
}

fn line(label: &'static str, el: impl IntoElement, id: Option<SharedString>) -> Line {
    Line { label, first: (el.into_any_element(), id), second: None }
}

impl Line {
    fn and(mut self, label: &'static str, el: impl IntoElement, id: Option<SharedString>) -> Self {
        self.second = Some((label, el.into_any_element(), id));
        self
    }
}

fn grid(lines: Vec<Line>, c2w: f32) -> Div {
    let mut col = div().flex().flex_col().gap(u(GAP));
    for l in lines {
        let wide = l.second.is_none();
        let first = div().flex().items_center().gap(u(GAP)).min_w_0();
        let first = if wide { first.flex_1().flex_wrap() } else { first.flex_none().w(u(c2w)) };
        let first = Row::new(first).child(l.first.0, l.first.1).done();
        let mut row = Row::new(div().flex().items_center().gap(u(GAP))).child(gl(l.label, GL), None).child(first, None);
        if let Some((label, el, id)) = l.second {
            row = row.child(gl(label, GL2), None).child(Row::new(div().flex().items_center().min_w_0()).child(el, id).done(), None);
        }
        col = col.child(row.done());
    }
    col
}

impl Dashboard {
    /// 書式のタブの節。
    pub(super) fn de_fmt(&mut self, v: &crate::model::compose::Vm, cx: &mut Cx) -> Vec<Div> {
        let Some(f) = v.fmt.clone() else { return Vec::new() };
        let mut out = vec![sec("表示形式", "数の形・単位・桁").child(self.fmt_num(&f.num, cx))];
        if let Some(a) = &f.align {
            out.push(sec("配置と字", "そろえ・大きさ・色").child(self.fmt_align(a, cx)));
        }
        if !f.later.is_empty() {
            out.push(sec("グラフの書式", "数値と軸・凡例と基準線・系列").child(hint(&f.later)));
        }
        out
    }

    fn sel_w(&self, name: &str, min: f32) -> f32 {
        self.de_sel_w.get(name).copied().unwrap_or(0.).max(min)
    }

    /// 表示形式: 見本 → 数字の単位 → 分類の札 → 分類ごとの欄。
    fn fmt_num(&mut self, n: &NumSec, cx: &mut Cx) -> Div {
        let mut lines = Vec::new();
        if let Some(uf) = &n.unit {
            let st = self.fields.de.utext.clone();
            let ring = self.fields.ring(&st);
            let field = div().flex_none().w(u(UNIT_W)).child(edit_field(&st, 30., FS, ring, false));
            let side: AnyElement = if uf.set {
                let id = probe::id("de-futextx", None);
                Row::new(div().flex()).child(press(link("自動に戻す"), &id, DeAct::UtextAuto, cx), Some(id)).done().into_any_element()
            } else {
                hint_small("自動").into_any_element()
            };
            let el = div().flex().flex_wrap().items_center().gap(u(6.)).child(field).child(side);
            lines.push(line("単位", el, Some(probe::id("de-futext", None))));
        }
        lines.push(line("表示形式", segs("de-fncat", &n.cats, |k| DeAct::Num(NumChange::Cat(k.into())), cx), None));
        let mut c2w: f32 = 0.;
        if let (Some(units), Some(digits)) = (&n.units, &n.digits) {
            c2w = self.sel_w("de-funit", 120.);
            let a = self.de_select("de-funit", units, c2w, cx);
            let b = self.de_select("de-fdigits", digits, 90., cx);
            lines.push(line("単位", a, Some(probe::id("de-funit", None))).and("小数", b, Some(probe::id("de-fdigits", None))));
        }
        if let Some(d) = &n.div {
            c2w = self.sel_w("de-fdiv", 110.);
            let a = self.de_select("de-fdiv", d, c2w, cx);
            let mut l = line("千・万で割る", a, Some(probe::id("de-fdiv", None)));
            if let Some(dec) = &n.dec {
                let b = self.de_select("de-fndec", dec, 80., cx);
                l = l.and("小数", b, Some(probe::id("de-fndec", None)));
            }
            lines.push(l);
        }
        if n.code.is_some() {
            lines.push(line("コード", self.fmt_code(cx), None));
        }
        if let Some(on) = n.sep {
            let id = probe::id("de-nsep", None);
            let el = Row::new(div().flex())
                .child(press(check_label(on, "1,234 のように区切る"), &id, DeAct::Num(NumChange::Sep(!on)), cx), Some(id))
                .done();
            lines.push(line("桁区切り", el, None));
        }
        if !n.negs.is_empty() {
            let mut row = Row::new(segs_box());
            for (i, x) in n.negs.iter().enumerate() {
                let id = probe::id("de-fnneg", Some(&x.key));
                let mut s = seg(&x.text, x.on, i > 0).px(u(6.)).whitespace_nowrap();
                if x.red {
                    s = s.text_color(hex(NEG_RED)).child(div().ml(u(3.)).text_size(u(11.)).child("赤"));
                }
                row = row.child(press(s, &id, DeAct::Num(NumChange::Neg(x.key.clone())), cx), Some(id));
            }
            lines.push(line("負の数", row.done(), None));
        }
        if n.pre.is_some() {
            let pre = self.fmt_text(&self.fields.de.npre.clone(), NTX);
            let mut l = line("前に", pre, Some(probe::id("de-npre", None)));
            if n.suf.is_some() {
                let suf = self.fmt_text(&self.fields.de.nsuf.clone(), NTX);
                l = l.and("後ろに", suf, Some(probe::id("de-nsuf", None)));
                c2w = c2w.max(NTX);
            }
            lines.push(l);
        }
        let mut col = div().flex().flex_col().gap(u(8.)).child(sample(n));
        col = col.child(grid(lines, c2w.max(NTX)));
        col
    }

    fn fmt_text(&self, st: &gpui::Entity<gpui_component::input::InputState>, w: f32) -> Div {
        let ring = self.fields.ring(st);
        div().flex_none().w(u(w)).child(edit_field(st, 30., FS, ring, false))
    }

    /// ユーザー定義: コード（幅いっぱい）・例の札（押すとそのコード）・書き方の案内。
    fn fmt_code(&mut self, cx: &mut Cx) -> Div {
        let st = self.fields.de.ncode.clone();
        let ring = self.fields.ring(&st);
        let mut ex = Row::new(div().flex().flex_wrap().gap(u(4.)));
        for (i, c) in CODE_EXAMPLES.iter().enumerate() {
            let id = probe::id("de-nex", Some(&i.to_string()));
            let chip = div()
                .flex()
                .items_center()
                .h(u(24.))
                .px(u(8.))
                .rounded(u(999.))
                .border_1()
                .border_color(hex(pal::LINE))
                .bg(hex(pal::SURFACE))
                .text_size(u(12.))
                .font_family(crate::theme::mono_font())
                .text_color(hex(pal::H_INPUT))
                .hover(|s| s.border_color(hex(pal::H_INPUT)).bg(hex(pal::INPUT_SOFT)))
                .child(c.to_string());
            ex = ex.child(press(chip, &id, DeAct::Num(NumChange::Code(c.to_string())), cx), Some(id));
        }
        let code = Row::new(div().w_full()).child(edit_field(&st, 30., FS, ring, false), Some(probe::id("de-ncode", None))).done();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(u(6.))
            .child(code)
            .child(ex.done())
            .child(hint("Excel と同じ書き方: 正;負;0;文字 の区分・0 # ? , . % E+00・\"字\"・[赤] [青]・[>=100] の条件"))
    }

    /// 配置と字: 横（数字は縦も 1 行に）・字の大きさ・太字・色（と色を戻す）。
    fn fmt_align(&mut self, a: &AlignSec, cx: &mut Cx) -> Div {
        let fmt = |k: &'static str| move |v: &str| DeAct::Fmt(k, v.to_string());
        // 横と縦は 1 行（縦の名前は横の札のすぐ後。今の画面の 1 行の格子と同じ見え方）
        let mut al =
            Row::new(div().flex().flex_wrap().items_center().gap(u(GAP))).child(segs("de-falign", &a.aligns, fmt("align"), cx), None);
        if let Some(vs) = &a.valigns {
            al = al.child(gl("縦", GL2).ml(u(2.)).text_center(), None).child(segs("de-fvalign", vs, fmt("valign"), cx), None);
        }
        let l = line("配置 横", al.done(), None);
        let bid = probe::id("de-fbold", None);
        let bold = press(check_label(a.bold, "太字"), &bid, DeAct::Fmt("bold", if a.bold { "off" } else { "" }.into()), cx);
        let picker = ColorPicker::new(&self.fields.ncolor).small().accessibility_label("数の字の色");
        let color = div()
            .flex()
            .items_center()
            .gap(u(4.))
            .text_size(u(12.5))
            .text_color(hex(pal::MUTED))
            .child(swatch_box().child(div().flex().items_center().justify_center().w(u(26.)).h(u(24.)).child(picker)))
            .child("色");
        let mut row = Row::new(div().flex().flex_wrap().items_center().gap(u(8.)))
            .child(segs("de-fnsize", &a.nsizes, fmt("nsize"), cx), None)
            .child(bold, Some(bid))
            .child(color, Some(probe::id("de-fncolor", None)));
        if a.ncolor.is_some() {
            let id = probe::id("de-fncolorx", None);
            row = row.child(press(btn("色を戻す"), &id, DeAct::Fmt("ncolor", String::new()), cx), Some(id));
        }
        grid(vec![l, line("字", row.done(), None)], 0.)
    }
}

/// 見本（.de-nsbox: 「見本」と、いまの数・負の数・0 の表。読めないコードの知らせ）。
fn sample(n: &NumSec) -> Div {
    let mut tbl = div().flex().items_end();
    for c in &n.sample {
        let mut td = div()
            .flex()
            .items_start()
            .whitespace_nowrap()
            .line_height(u(SAMPLE_LH))
            .text_size(u(16.))
            .font_weight(FontWeight::EXTRA_BOLD)
            .text_color(hex(c.color.unwrap_or(pal::INK)))
            .child(c.text.clone());
        if !c.unit.is_empty() {
            td = td.child(
                div()
                    .ml(u(2.))
                    .mt(u(2.5))
                    .text_size(u(12.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(hex(pal::MUTED))
                    .child(c.unit.clone()),
            );
        }
        tbl = tbl.child(
            div()
                .flex()
                .flex_col()
                .pr(u(18.))
                .child(div().pb(u(2.)).text_size(u(12.)).font_weight(FontWeight::SEMIBOLD).text_color(hex(TH)).child(c.head.clone()))
                .child(td),
        );
    }
    let row = div()
        .flex()
        .items_center()
        .gap(u(14.))
        .child(div().flex_none().text_size(u(12.5)).font_weight(FontWeight::BOLD).text_color(hex(pal::H_META)).child("見本"))
        .child(tbl);
    let mut b = div()
        .id("de-nsbox")
        .flex()
        .flex_col()
        .gap(u(2.))
        .py(u(8.))
        .px(u(12.))
        .rounded(u(8.))
        .border_1()
        .border_color(hex(pal::LINE))
        .bg(hex(pal::SURFACE_2))
        .child(row);
    if !n.warn.is_empty() {
        b = b.child(div().w_full().text_size(u(12.)).text_color(hex(WARN)).child(n.warn.clone()));
    }
    div().child(b)
}
