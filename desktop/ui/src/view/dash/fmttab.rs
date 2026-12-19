//! 組む所の書式のタブ（段 G2c-3b・3c。今の画面の dashboard-editor.js の fmtHtml・numFmtHtml・alignHtml）: 表示形式（見本の表 → 数字の単位 →
//! 分類の札 → 分類ごとの欄）と、数字・表の配置と字、グラフの数値と軸・凡例と基準線・系列。
//! 欄の並びは今の画面の .de-ngrid（名前 70・欄・名前 48・欄。2 つ目の名前の列は 1 つ目の欄の幅の最大でそろえる）。
//! 決まり（何を出すか・押すと p.fmt がどう変わるか）は model::fmttab が持ち、ここは描いて押した物を DeAct につなぐ。

use super::compose::{check_label, hint, hint_small, press, seg, segs_box, Cx, DeAct};
use super::design::{sec, swatch_box};
use super::Dashboard;
use crate::model::fmttab::{AlignSec, ChartSec, NumChange, NumSec, RefChange, SerChange, SerRow, CODE_EXAMPLES, SER_WAIT};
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
/// グラフの節（数値と軸・凡例と基準線）の行の間（Web は .de-row を間なしで積む。欄の高さ 30 がそのまま行の送り）
const SEC_ROW_GAP: f32 = 0.;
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
/// 縦軸・基準線の値の欄（.de-n2 84）と基準線の名前の欄（150）・基準線の色の札（20）・系列の名前の箱（.de-scol: 高さ 28）。
const N2: f32 = 84.;
const REFL_W: f32 = 150.;
const SW: f32 = 20.;
const SCOL_H: f32 = 28.;
/// 系列の札の組の見出し（.de-sgrp small: 11px）と押した札の縁（.de-ser .de-seg.on: #3f6591）。
const SER_ON: u32 = 0x3f6591;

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
    segs_at(name, None, list, act, cx)
}

/// 札の並び（at … 系列・基準線の番号。印は「名前=番号:鍵」）。
fn segs_at(name: &str, at: Option<usize>, list: &[Chip], act: impl Fn(&str) -> DeAct, cx: &mut Cx) -> Div {
    let mut row = Row::new(segs_box());
    for (i, c) in list.iter().enumerate() {
        let key = at.map(|n| format!("{n}:{}", c.key)).unwrap_or_else(|| c.key.clone());
        let id = probe::id(name, Some(&key));
        let mut s = seg(&c.name, c.on, i > 0).px(u(6.)).whitespace_nowrap();
        if at.is_some() {
            s = s.h(u(26.));
            if c.on {
                s = s.font_weight(FontWeight::EXTRA_BOLD).border_1().border_color(hex(SER_ON));
            }
        }
        row = row.child(press(s, &id, act(&c.key), cx), Some(id));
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
/// 行の間は、表示形式の格子（.de-ngrid: 8px）と、グラフの節の行（.de-row を間なしで積む: 0）で違う。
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

fn grid(lines: Vec<Line>, c2w: f32, row_gap: f32) -> Div {
    let mut col = div().flex().flex_col().gap(u(row_gap));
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
        let num = sec("表示形式", "数の形・単位・桁").child(self.fmt_num(&f.num, cx));
        let Some(ch) = &f.chart else {
            let mut out = vec![num];
            if let Some(a) = &f.align {
                out.push(sec("配置と字", "そろえ・大きさ・色").child(self.fmt_align(a, cx)));
            }
            return out;
        };
        // グラフ: 数値と軸 → 表示形式 → 凡例と基準線 → 系列（今の画面の並び）
        vec![
            sec("数値と軸", &format!("数値ラベル・{}・{}（系列ごとの数値は下の「系列」で）", ch.axes[0], ch.axes[1]))
                .child(self.fmt_axis(ch, cx)),
            num,
            sec("凡例と基準線", "凡例・字の大きさ・目標や規格の線").child(self.fmt_refs(ch, cx)),
            sec("系列", "系列ごとの色・数値・線・形").child(self.fmt_series(ch, cx)),
        ]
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
        col = col.child(grid(lines, c2w.max(NTX), GAP));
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
        grid(vec![l, line("字", row.done(), None)], 0., GAP)
    }
}

impl Dashboard {
    /// 数値と軸: 数値ラベルの札・項目の軸（日付の形の選ぶ欄と字の向きの札）・値の軸（最小・最大の欄と補助線）。軸の名前はグラフの向き（ChartSec の axes）。
    fn fmt_axis(&mut self, c: &ChartSec, cx: &mut Cx) -> Div {
        let fmt = |k: &'static str| move |v: &str| DeAct::Fmt(k, v.to_string());
        let xd = self.de_select("de-fxdate", &c.xdate, self.sel_w("de-fxdate", 120.), cx);
        let mut x = Row::new(div().flex().flex_wrap().items_center().gap(u(GAP))).child(xd, Some(probe::id("de-fxdate", None)));
        if !c.xrots.is_empty() {
            x = x.child(segs("de-fxrot", &c.xrots, fmt("xrot"), cx), None);
        }
        let x = x.done();
        let de = &self.fields.de;
        let (lo, hi) = (de.ymin.clone(), de.ymax.clone());
        let small = |t: &str| div().flex_none().text_size(u(12.5)).text_color(hex(pal::H_META)).child(t.to_string());
        let gid = probe::id("de-fgrid", None);
        let y = Row::new(div().flex().flex_wrap().items_center().gap(u(6.)))
            .child(small("最小"), None)
            .child(self.fmt_text(&lo, N2), Some(probe::id("de-fymin", None)))
            .child(small("最大").ml(u(4.)), None)
            .child(self.fmt_text(&hi, N2), Some(probe::id("de-fymax", None)))
            .child(press(check_label(c.grid, "補助線").ml(u(6.)), &gid, DeAct::Grid(!c.grid), cx), Some(gid))
            .done();
        grid(
            vec![line("数値", segs("de-flabels", &c.labels, fmt("labels"), cx), None), line(c.axes[0], x, None), line(c.axes[1], y, None)],
            0.,
            SEC_ROW_GAP,
        )
    }

    /// 凡例と基準線: 凡例と字の大きさの札・基準線の行（値・名前・色の札・×）と「＋ 基準線（目標・規格）」（4 本まで）。
    fn fmt_refs(&mut self, c: &ChartSec, cx: &mut Cx) -> Div {
        let fmt = |k: &'static str| move |v: &str| DeAct::Fmt(k, v.to_string());
        let lg = Row::new(div().flex().flex_wrap().items_center().gap(u(GAP)))
            .child(segs("de-flegend", &c.legends, fmt("legend"), cx), None)
            .child(gl("字", GL2).ml(u(2.)).text_center(), None)
            .child(segs("de-fsize", &c.sizes, fmt("size"), cx), None)
            .done();
        let mut refs = Row::new(div().flex().flex_col().items_start().gap(u(6.)).flex_1().min_w_0());
        for (i, r) in c.refs.iter().enumerate() {
            let (vs, ls) = (self.fields.de.refv[i].clone(), self.fields.de.refl[i].clone());
            let mut sws = Row::new(div().flex().items_center().gap(u(4.)));
            for (k, (col, on)) in r.colors.iter().enumerate() {
                let id = probe::id("de-refc", Some(&format!("{i}:{k}")));
                let mut sw =
                    div().size(u(SW)).rounded(u(6.)).bg(hex(*col)).border_2().border_color(if *on { hex(pal::INK) } else { hex(*col) });
                if *on {
                    sw = sw.child(div().size_full().rounded(u(4.)).border_2().border_color(hex(pal::SURFACE)));
                }
                sws = sws.child(press(sw, &id, DeAct::Ref(RefChange::Color(i, *col)), cx), Some(id));
            }
            let xid = probe::id("de-refdel", Some(&i.to_string()));
            let row = Row::new(div().flex().flex_wrap().items_center().gap(u(6.)))
                .child(self.fmt_text(&vs, N2), Some(probe::id("de-refv", Some(&i.to_string()))))
                .child(self.fmt_text(&ls, REFL_W), Some(probe::id("de-refl", Some(&i.to_string()))))
                .child(sws.done(), None)
                .child(press(icon_x(), &xid, DeAct::Ref(RefChange::Del(i)), cx), Some(xid))
                .done();
            refs = refs.child(row, None);
        }
        let aid = probe::id("de-refadd", None);
        let add = btn("＋ 基準線（目標・規格）");
        let add: AnyElement = if c.add_ok {
            press(add, &aid, DeAct::Ref(RefChange::Add), cx).into_any_element()
        } else {
            add.opacity(0.45).into_any_element()
        };
        refs = refs.child(add, Some(aid));
        let top = div()
            .flex()
            .items_start()
            .gap(u(GAP))
            .child(gl("基準線", GL).mt(u(if c.refs.is_empty() { 5. } else { 7. })))
            .child(refs.done());
        div().flex().flex_col().gap(u(SEC_ROW_GAP)).child(grid(vec![line("凡例", lg, None)], 0., SEC_ROW_GAP)).child(top)
    }

    /// 系列: 系列ごとの行（色と名前の箱〈組み合わせはいまの形と目盛りの印〉・形・目盛り・数値・線の札・決めた物を戻す ×）。数える前は知らせ。
    fn fmt_series(&mut self, c: &ChartSec, cx: &mut Cx) -> Div {
        if c.series.is_empty() {
            return div().child(hint(SER_WAIT));
        }
        let mut col = Row::new(div().flex().flex_col().gap(u(4.)));
        for (i, s) in c.series.iter().enumerate() {
            col = col.child(self.fmt_ser(i, s, cx), None);
        }
        col.done()
    }

    fn fmt_ser(&mut self, i: usize, s: &SerRow, cx: &mut Cx) -> Div {
        let n = s.name.clone();
        let mut name = Row::new(
            div()
                .flex()
                .items_center()
                .gap(u(6.))
                .w_full()
                .h(u(SCOL_H))
                .px(u(4.))
                .rounded(u(6.))
                .border_1()
                .border_color(hex(if s.set { pal::H_INPUT } else { pal::LINE }))
                .bg(hex(pal::SURFACE))
                .text_size(u(12.5))
                .min_w_0(),
        );
        if let Some(st) = self.fields.scol.get(i) {
            let picker = ColorPicker::new(st).small().accessibility_label(format!("「{n}」の色"));
            name = name.child(div().flex_none().child(picker), Some(probe::id("de-scol", Some(&i.to_string()))));
        }
        name = name.child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(n.clone()), None);
        if let Some((k, t)) = &s.now {
            let now = div()
                .flex()
                .flex_none()
                .items_center()
                .gap(u(5.))
                .pl(u(10.))
                .text_color(hex(pal::INK))
                .font_weight(FontWeight::BOLD)
                .whitespace_nowrap()
                .child(ser_icon(k, s.color))
                .child(t.clone());
            name = name.child(now, None);
        }
        let grp = |t: &str, d: Div| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(u(4.))
                .child(div().min_w(u(24.)).text_size(u(11.)).font_weight(FontWeight::BOLD).text_color(hex(pal::MUTED)).child(t.to_string()))
                .child(d)
        };
        let mut row = Row::new(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(u(8.))
                .gap_y(u(4.))
                .py(u(3.))
                .pr(u(4.))
                .rounded(u(7.))
                .when(s.set, |d| d.bg(hex(pal::INPUT_SOFT))),
        )
        .child(name.done(), None);
        let n2 = n.clone();
        if let Some(ks) = &s.kinds {
            let n = n.clone();
            row =
                row.child(grp("形", segs_at("de-skind", Some(i), ks, move |k| DeAct::Ser(SerChange::Kind(n.clone(), k.into())), cx)), None);
        }
        if let Some(xs) = &s.axes {
            let n = n.clone();
            row = row.child(
                grp("目盛り", segs_at("de-saxis", Some(i), xs, move |k| DeAct::Ser(SerChange::Axis(n.clone(), k.into())), cx)),
                None,
            );
        }
        let lab = grp("数値", segs_at("de-slab", Some(i), &s.labels, move |k| DeAct::Ser(SerChange::Label(n2.clone(), k.into())), cx));
        // 最後の組と戻しの × は 1 つの折れない塊にする（× だけが次の段へ 1 つで折れて、どの行の × か分からなくならないように）
        let last = match &s.dash {
            Some(ds) => {
                row = row.child(lab, None);
                let n = n.clone();
                grp("線", segs_at("de-sdash", Some(i), ds, move |k| DeAct::Ser(SerChange::Dash(n.clone(), !k.is_empty())), cx))
            }
            None => lab,
        };
        let mut tail = Row::new(div().flex().flex_none().items_center().gap(u(8.))).child(last, None);
        if s.set {
            let id = probe::id("de-serx", Some(&i.to_string()));
            tail = tail.child(press(icon_x().size(u(24.)), &id, DeAct::Ser(SerChange::Reset(n)), cx), Some(id));
        }
        row.child(tail.done(), None).done()
    }
}

/// × の押す物（#dbEditor .icon-btn: 枠・角 6）。
fn icon_x() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(u(22.))
        .rounded(u(6.))
        .border_1()
        .border_color(hex(pal::LINE))
        .bg(hex(pal::SURFACE))
        .text_size(u(12.))
        .text_color(hex(pal::H_META))
        .hover(|s| s.border_color(hex(pal::H_INPUT)))
        .child("×")
}

/// 系列の形の印（今の画面の SER_ICON: 14×12 の棒 3 本・折れ線・面）。
fn ser_icon(kind: &str, color: u32) -> gpui::AnyElement {
    let c = hex(color);
    match kind {
        "bar" => {
            let bar = |x: f32, y: f32, w: f32| div().absolute().left(u(x)).top(u(y)).w(u(w)).h(u(12. - y)).bg(c);
            div()
                .relative()
                .flex_none()
                .w(u(14.))
                .h(u(12.))
                .child(bar(1., 4., 3.))
                .child(bar(6., 1., 3.))
                .child(bar(11., 6., 2.))
                .into_any_element()
        }
        k => {
            let area = k == "area";
            gpui::canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let o = b.origin;
                    let p = |x: f32, y: f32| gpui::point(o.x + gpui::px(x), o.y + gpui::px(y));
                    let pts = [(1., 10.), (5., 5.), (8., 8.), (13., 2.)];
                    if area {
                        let mut f = gpui::PathBuilder::fill();
                        f.move_to(p(1., 12.));
                        for (x, y) in pts {
                            f.line_to(p(x, y));
                        }
                        f.line_to(p(13., 12.));
                        f.close();
                        if let Ok(path) = f.build() {
                            window.paint_path(path, c);
                        }
                    } else {
                        let style = gpui::PathStyle::Stroke(gpui::StrokeOptions {
                            line_width: 2.4,
                            line_cap: gpui::LineCap::Round,
                            line_join: gpui::LineJoin::Round,
                            ..Default::default()
                        });
                        let mut l = gpui::PathBuilder::stroke(gpui::px(2.4)).with_style(style);
                        l.move_to(p(pts[0].0, pts[0].1));
                        for (x, y) in &pts[1..] {
                            l.line_to(p(*x, *y));
                        }
                        if let Ok(path) = l.build() {
                            window.paint_path(path, c);
                        }
                    }
                },
            )
            .w(u(14.))
            .h(u(12.))
            .flex_none()
            .into_any_element()
        }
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
