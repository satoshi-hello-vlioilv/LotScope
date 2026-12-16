//! 値の計算の段（今の画面の pivot-calc.js の .pc-band）と、割る数・基準の数の面（dashboard-editor.js の .cp-pop の引き出し）・
//! 値の札の決める数（.de-par: p%点の p・Cpk の規格の下限と上限）。段 G2c-2b-2。
//! 見せる値と直し方は model::pcalc が持ち、ここは描いて、押した物・打った字を model の関数につなぐ。
//!
//! 段は ② の文の下: 値ごとに 名前・式の欄・変わり方（前 → 後）・よく使う計算・小数の桁・割る数（÷ 基準 ▾）・単位・見出しに式を出すか。
//! 面は右の欄に幅と高さいっぱいに重ねる（題・やめる・当てる・カラムの欄は覆わない）。基準の数ごとに例（いちばん上の設備）と総計を数えて並べ、
//! 押すと割る数か値にする。作った数（換算稼働日など）は、ここで作る・直す（ダッシュボードで共通）。
//! 打つ欄: 式は読める字になったらすぐ当て、読めない字は 0.6 秒待つか Enter・欄を出たときに理由を出す（打っている途中は責めない）。
//! 単位・p・規格は Enter か欄を出たときに当てる（今の画面の change）。

use super::compose::{press, Cx, DeAct, DE_EXPR, DE_LSL, DE_OWN, DE_P, DE_UNIT, DE_USL, PV_VAL};
use super::Dashboard;
use crate::api::api;
use crate::model::compose::{self as mc, BASE_FIXED};
use crate::model::pcalc::{Band, FormVm, Item, Nums, Out, PopItem, PopVm, DECS, QUICK};
use crate::probe::{self, Row};
use crate::theme::{pal, u};
use crate::widgets::{alpha, checkbox, edit_field, hex, line, plain_field, primary_btn};
use gpui::prelude::*;
use gpui::{div, point, px, AnyElement, BoxShadow, Div, Entity, FontWeight, SharedString, Stateful, Window};
use gpui_component::input::InputState;
use serde_json::Value;
use std::time::Duration;

/// 値の段の色（lotlist-pivot.css: 地 --pv-val-bg・枠・見出しの茶・区切りの破線・小数と見出しの選んだ濃い灰・読めない式の赤）。
const BAND_BG: u32 = 0xfbf3e4;
const BAND_LINE: u32 = 0xecdcbc;
const BAND_INK: u32 = 0x6b4a10;
const BAND_RULE: u32 = 0xe2cfa6;
const SEG_ON: u32 = 0x41525f;
const LABEL: u32 = 0x56616b;
const BAD_LINE: u32 = 0xc9564a;
const BAD_BG: u32 = 0xfdf1ef;
const BAD_INK: u32 = 0xa5372c;
/// 割る数の札（.pc-per: 破線の茶の枠・選んだら実線と淡い琥珀の地）
const PER_LINE: u32 = 0xc9a96a;
const PER_ON_BG: u32 = 0xfff7e6;
/// 面の行（.cp-it: 選んだ行の淡い琥珀・指を置いた行・印の丸・数の字・値にある行の淡い字と札）
const IT_ON: u32 = 0xfff4dc;
const IT_HOVER: u32 = 0xf3f6f9;
const DOT_LINE: u32 = 0x8a96a2;
const NUM_INK: u32 = 0x38434d;
const HAVE_INK: u32 = 0x8a96a2;
const HAVE_DOT: u32 = 0xc3cbd3;
const HAVE_BG: u32 = 0xe6ebf0;
/// 読めない式を知らせるまでの待ち（今の画面の setTimeout 600）
const BAD_WAIT: Duration = Duration::from_millis(600);

/// 値の計算の段と面で押した物。
#[derive(Clone, Debug, PartialEq)]
pub enum PcAct {
    /// よく使う計算（値・計算）・小数（値・桁）・見出しに式を出さないか（値・出さない）・すべての値で式を出すか
    Quick(usize, &'static str),
    Dec(usize, Option<u64>),
    Head(usize, bool),
    AllHead(bool),
    /// 割る数の札（値）・「＋ 基準の数を値に ▾」: 面を開く／閉じる
    Per(usize),
    AddBase,
    /// 面の行（基準の数の名前。空は「なし（割らない）」）・閉じる
    Pick(String),
    Close,
    /// 作った数を作る・直す（名前）・並びへ戻る・作る／直す・式に名前を差し込む・設備ごとに足す
    New,
    Edit(String),
    Back,
    Save,
    Ins(&'static str),
    Each(bool),
}

fn own_of(me: &Dashboard) -> Value {
    me.input.edit.as_ref().map(|e| mc::own_list(&e.layout)).unwrap_or_else(mc::own_default)
}

impl Dashboard {
    /// 値の計算の段と面で押した物。
    pub(super) fn pc_act(&mut self, a: PcAct, window: &mut Window, cx: &mut Cx) {
        let own = own_of(self);
        self.pc_back = None;
        let Some(c) = self.de() else { return };
        let mut msg = None;
        match a {
            PcAct::Quick(i, q) => {
                c.quick(i, q, &own);
            }
            PcAct::Dec(i, d) => c.set_dec(i, d),
            PcAct::Head(i, hide) => c.set_head(i, hide),
            PcAct::AllHead(show) => c.set_all_head(show),
            PcAct::Per(_) | PcAct::AddBase => {
                let at = if let PcAct::Per(i) = a { Some(i) } else { None };
                let load = c.pop_toggle(at, &own);
                let open = c.per_pop.is_some();
                if load {
                    self.pc_nums(cx);
                }
                // 焦点は面へ（Esc で閉じる）
                if open {
                    window.focus(&self.pc_focus, cx);
                }
                cx.notify();
                return;
            }
            PcAct::Pick(name) => {
                let Some(pp) = c.per_pop.take() else { return };
                match pp.i {
                    Some(i) => c.set_per(i, &name, &own),
                    None => msg = c.add_base(&name, &own).err(),
                }
            }
            PcAct::Close => {
                c.per_pop = None;
                cx.notify();
                return;
            }
            PcAct::New | PcAct::Edit(_) => {
                let was = if let PcAct::Edit(n) = &a { n.as_str() } else { "" };
                let (n, e, un) = c.form_open(was, &own);
                let f = &self.fields.de;
                let sts = [f.oname.clone(), f.oexpr.clone(), f.ounit.clone()];
                for (st, v) in sts.iter().zip([n, e, un]) {
                    st.update(cx, |s, cx| s.set_value(v, window, cx));
                }
                sts[0].update(cx, |s, cx| s.focus(window, cx));
                cx.notify();
                return;
            }
            PcAct::Back => {
                if let Some(p) = c.per_pop.as_mut() {
                    p.form = None;
                }
                window.focus(&self.pc_focus, cx);
                cx.notify();
                return;
            }
            PcAct::Each(on) => {
                if let Some(f) = c.per_pop.as_mut().and_then(|p| p.form.as_mut()) {
                    f.each = on;
                }
                cx.notify();
                return;
            }
            PcAct::Ins(name) => {
                let st = self.fields.de.oexpr.clone();
                st.update(cx, |s, cx| {
                    s.insert(format!("[{name}]"), window, cx);
                    s.focus(window, cx);
                });
                let v = st.read(cx).value().to_string();
                if let Some(c) = self.de() {
                    c.form_typed(&v);
                }
                cx.notify();
                return;
            }
            PcAct::Save => {
                let f = &self.fields.de;
                let [n, e, un] = [&f.oname, &f.oexpr, &f.ounit].map(|s| s.read(cx).value().to_string());
                let Some(c) = self.de() else { return };
                let new = c.per_pop.as_ref().and_then(|p| p.form.as_ref()).is_some_and(|f| f.was.is_empty());
                let Ok((list, ren)) = c.form_save(&n, &e, &un, &own) else {
                    cx.notify();
                    return;
                };
                let Some(ed) = self.input.edit.as_mut() else { return };
                msg = Some(ed.set_bases(list, ren));
                if new {
                    // 作った数は並びの最後に足る: 面の下端で切れないよう、その行まで送る
                    self.pc_scroll.scroll_to_bottom();
                }
                self.pc_nums(cx);
                window.focus(&self.pc_focus, cx);
            }
        }
        self.de_changed(cx);
        self.de_sync(window, cx);
        if let Some(m) = msg {
            self.say(&m, cx);
        }
        cx.notify();
    }

    /// 値の計算の打つ欄が変わった（i は Field::De の番号。enter は Enter を押した）。
    pub(super) fn pc_field(&mut self, i: usize, enter: bool, window: &mut Window, cx: &mut Cx) {
        let v = self.fields.de.all()[i].read(cx).value().to_string();
        if i >= DE_OWN {
            // 作った数を作る所: 式は打つ間に読めるかを言う。Enter は作る／直す
            if i == DE_OWN + 1 {
                if let Some(c) = self.de() {
                    c.form_typed(&v);
                }
            }
            if enter {
                self.pc_act(PcAct::Save, window, cx);
            }
            cx.notify();
            return;
        }
        if i < DE_UNIT {
            self.pc_expr(i - DE_EXPR, &v, enter, cx);
        } else if enter {
            self.pc_apply(i, &v, window, cx);
        }
    }

    /// 欄を出た（単位・p・規格は出たときに当てる。式は読めなければ理由を出す）。
    pub(super) fn pc_blur(&mut self, i: usize, window: &mut Window, cx: &mut Cx) {
        if !(DE_EXPR..DE_OWN).contains(&i) || self.input.edit.as_ref().and_then(|e| e.compose.as_ref()).is_none() {
            return;
        }
        let v = self.fields.de.all()[i].read(cx).value().to_string();
        if i < DE_UNIT {
            self.pc_expr(i - DE_EXPR, &v, true, cx);
        } else {
            self.pc_apply(i, &v, window, cx);
        }
    }

    /// 式の欄（j は値の番号）。読める字はすぐ当てる。読めない字は now（Enter・出た）ならすぐ、打っている間は待ってから理由を出す
    /// （前から理由が出ていれば、字に合わせてすぐ直す）。
    fn pc_expr(&mut self, j: usize, v: &str, now: bool, cx: &mut Cx) {
        self.pc_wait = None;
        let own = own_of(self);
        let Some(c) = self.de() else { return };
        let had = c.pc_bad.contains_key(&j);
        match c.set_expr(j, v, &own) {
            Ok(true) => self.de_changed(cx),
            Ok(false) => {}
            Err(_) if now || had => {}
            Err(_) => {
                c.pc_bad.remove(&j);
                let v = v.to_string();
                self.pc_wait = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(BAD_WAIT).await;
                    let _ = this.update(cx, |me, cx| {
                        let own = own_of(me);
                        if let Some(c) = me.de() {
                            let _ = c.set_expr(j, &v, &own);
                        }
                        cx.notify();
                    });
                }));
            }
        }
        cx.notify();
    }

    /// 単位・p・規格の欄を当てる（i は Field::De の番号）。規格の割れ（下限か上限が要る・下限 < 上限）は知らせだけ（引き直さない）。
    fn pc_apply(&mut self, i: usize, v: &str, window: &mut Window, cx: &mut Cx) {
        let Some(c) = self.de() else { return };
        let j = (i - DE_EXPR) % 6;
        let r = if i < DE_P {
            Ok(c.set_unit(j, v.trim()))
        } else {
            let k = match i {
                x if x < DE_LSL => "p",
                x if x < DE_USL => "lsl",
                _ => "usl",
            };
            c.set_par(j, k, v)
        };
        match r {
            Ok(true) => {
                self.de_changed(cx);
                self.de_sync(window, cx);
            }
            Ok(false) => {}
            Err(m) => self.say(&m, cx),
        }
        cx.notify();
    }

    /// 基準の数ごとの例と総計を数える（loadBaseNums: 6 つずつ順に。組みが替わっていたら捨てる）。
    pub(super) fn pc_nums(&mut self, cx: &mut Cx) {
        let own = own_of(self);
        let Some(c) = self.de() else { return };
        let key = c.nums_key(&own);
        c.nums = Nums { key: key.clone(), busy: true, ..Default::default() };
        let asks = c.nums_asks(&own);
        let tasks: Vec<_> = asks
            .into_iter()
            .map(|(names, body)| (names, api(cx).send_keep(cx, "POST", "/api/dashboard/query", String::new(), body)))
            .collect();
        cx.spawn(async move |this, cx| {
            let mut got = Vec::new();
            for (names, t) in tasks {
                got.push((names, t.await));
            }
            let _ = this.update(cx, |me, cx| {
                if let Some(c) = me.de() {
                    c.nums_take(&key, got);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 値の計算の段（.pc-band）。open は面を開いている札（Some(Some(値の番号))・Some(None) は足す面）。
    pub(super) fn pc_band(&mut self, b: &Band, open: Option<Option<usize>>, cx: &mut Cx) -> Div {
        let mut d = Row::new(
            div()
                .flex()
                .flex_col()
                .gap(u(6.))
                .px(u(10.))
                .py(u(7.))
                .rounded(u(10.))
                .border_1()
                .border_color(hex(BAND_LINE))
                .bg(hex(BAND_BG))
                .text_size(u(12.5)),
        )
        .child(div().text_size(u(12.)).font_weight(FontWeight::EXTRA_BOLD).text_color(hex(BAND_INK)).child("値の計算"), None);
        for it in &b.items {
            d = d.child(self.pc_item(it, open == Some(Some(it.i)), cx), None);
        }
        if let Some(on) = b.all_head {
            let ck = div()
                .flex()
                .items_center()
                .gap(u(6.))
                .text_color(hex(LABEL))
                .child(checkbox(on, false, false))
                .child("すべての値で見出しに式を出す");
            let all = Row::new(div().flex().pt(u(5.)).border_t_1().border_dashed().border_color(hex(BAND_RULE)))
                .child(press(ck, "pc-allhead", DeAct::Pc(PcAct::AllHead(!on)), cx), Some(probe::id("pc-allhead", None)))
                .done();
            d = d.child(all, None);
        }
        if b.note {
            d = d.child(
                div()
                    .text_size(u(12.))
                    .text_color(hex(LABEL))
                    .child("灰の札（基準の数を値にした物）は、その数をそのまま出します（割る数は選べません）"),
                None,
            );
        }
        d.done()
    }

    /// 値 1 つの段（.pc-item: 組む所が狭いと折り返す。札のまとまり〈よく使う計算・小数・割る数・単位と見出し〉は切らない）。
    fn pc_item(&mut self, it: &Item, open: bool, cx: &mut Cx) -> Div {
        let i = it.i;
        let (ex_st, un_st) = (self.fields.de.mexpr[i].clone(), self.fields.de.munit[i].clone());
        let (ex_ring, un_ring) = (self.fields.ring(&ex_st), self.fields.ring(&un_st));
        let mut r = Row::new(div().flex().flex_wrap().items_center().gap_x(u(8.)).gap_y(u(4.)));
        r = r.child(div().flex_none().font_weight(FontWeight::EXTRA_BOLD).text_color(hex(pal::INK)).child(it.name.clone()), None);
        let mut ex = edit_field(&ex_st, 26., 13., ex_ring, false).w(u(92.)).flex_none();
        if it.bad.is_some() {
            ex = ex.border_color(hex(BAD_LINE)).bg(hex(BAD_BG));
        }
        r = r.child(ex, Some(probe::id("pc-in", Some(&i.to_string()))));
        if let Some(e) = &it.bad {
            r = r.child(div().flex_none().font_weight(FontWeight::BOLD).text_color(hex(BAD_INK)).child(e.clone()), None);
        } else if let Some(o) = &it.out {
            r = r.child(out_pill(o), None);
        }
        // よく使う計算（押すと当てる・当てている札をもう一度押すと外す）
        let mut qs = Row::new(div().flex().flex_none().gap(u(4.)));
        for q in QUICK {
            let on = it.quick.as_deref() == Some(q);
            let id = probe::id("pc-q", Some(&format!("{i}:{q}")));
            qs = qs.child(press(quick_btn(q, on), &id, DeAct::Pc(PcAct::Quick(i, q)), cx), Some(id));
        }
        r = r.child(qs.done(), None);
        // 小数の桁（自動・整数・1桁・2桁・3桁）
        let mut decs = Row::new(seg_box());
        for (k, (dg, t)) in DECS.iter().enumerate() {
            let key = dg.map(|d| d.to_string()).unwrap_or_default();
            let id = probe::id("pc-dec", Some(&format!("{i}:{key}")));
            decs = decs.child(press(seg_btn(t, it.dec == *dg, k, DECS.len()), &id, DeAct::Pc(PcAct::Dec(i, *dg)), cx), Some(id));
        }
        let dg = div().flex().flex_none().items_center().gap(u(6.)).child(div().text_color(hex(LABEL)).child("小数")).child(decs.done());
        r = r.child(dg, None);
        if let Some(per) = &it.per {
            let id = probe::id("de-per", Some(&i.to_string()));
            r = r.child(press(per_btn(per, open || self.pc_back == Some(Some(i))), &id, DeAct::Pc(PcAct::Per(i)), cx), Some(id));
        }
        // 単位（空のときは、いま付いている単位を薄く）と見出し（式のある値だけ）
        let empty = un_st.read(cx).value().is_empty();
        let unit = div().relative().w(u(7.4 * 12.5)).flex_none().child(edit_field(&un_st, 26., 12.5, un_ring, false)).when(empty, |d| {
            d.child(div().absolute().left(u(9.)).top(u(5.)).text_size(u(12.5)).text_color(hex(pal::FAINT)).child(it.unit_ph.clone()))
        });
        let mut ug = Row::new(div().flex().flex_none().items_center().gap(u(6.)))
            .child(div().text_color(hex(LABEL)).child("単位"), None)
            .child(unit, Some(probe::id("pc-unit", Some(&i.to_string()))));
        if let Some(hide) = it.head {
            let mut segs = Row::new(seg_box());
            for (k, t) in ["式を出す", "出さない"].into_iter().enumerate() {
                let id = probe::id("pc-head", Some(&format!("{i}:{k}")));
                segs = segs.child(press(seg_btn(t, hide == (k == 1), k, 2), &id, DeAct::Pc(PcAct::Head(i, k == 1)), cx), Some(id));
            }
            ug = ug.child(div().text_color(hex(LABEL)).child("見出し"), None).child(segs.done(), None);
        }
        r.child(ug.done(), None).done()
    }

    /// 割る数の面・基準の数を値にする面（右の欄に重ねる引き出し。外を押すか Esc で閉じる）。大きさは呼ぶ側が付ける。
    pub(super) fn pc_pop(&mut self, v: &PopVm, cx: &mut Cx) -> Stateful<Div> {
        let (close, close_id) = if v.form.is_some() { (PcAct::Back, "cp-back") } else { (PcAct::Close, "cp-close") };
        let head = Row::new(div().flex().flex_none().items_center().gap(u(8.)).pl(u(8.)).pr(u(12.)).pt(u(4.)).pb(u(6.)))
            .child(
                press(small_btn("← 戻る").font_weight(FontWeight::BOLD), close_id, DeAct::Pc(close), cx),
                Some(probe::id(close_id, None)),
            )
            .child(line(v.title.clone()).flex_1().min_w_0().text_size(u(13.5)).font_weight(FontWeight::EXTRA_BOLD), None)
            .done();
        let body = div()
            .id("cp-pop")
            .absolute()
            .flex()
            .flex_col()
            .bg(hex(pal::SURFACE))
            .border_1()
            .border_color(hex(pal::POP_LINE))
            .rounded_b(u(10.))
            .shadow(vec![BoxShadow {
                color: alpha(0x142332, 0.18),
                offset: point(px(-6.), px(10.)),
                blur_radius: px(24.),
                spread_radius: px(0.),
                inset: false,
            }])
            .pt(u(6.))
            .pb(u(8.))
            .text_size(u(13.))
            .text_color(hex(pal::INK))
            .occlude()
            .track_focus(&self.pc_focus)
            .on_key_down(cx.listener(|me: &mut Dashboard, e: &gpui::KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" {
                    cx.stop_propagation();
                    let pp = me.de().and_then(|c| c.per_pop.as_ref()).map(|p| (p.form.is_some(), p.i));
                    let Some((form, at)) = pp else { return };
                    me.pc_act(if form { PcAct::Back } else { PcAct::Close }, w, cx);
                    if !form {
                        // 閉じたら、開いた札に焦点の輪を戻す（どこから開いたかを探させない）
                        me.pc_back = Some(at);
                    }
                }
            }))
            .on_mouse_down_out(cx.listener(|me: &mut Dashboard, e: &gpui::MouseDownEvent, w, cx| {
                // 割る数の札・足す札の上の押下は、札の側（開く／閉じる・別の値の面へ替える）に任せる
                let on_btn = cx
                    .try_global::<probe::Probes>()
                    .is_some_and(|p| p.0.iter().any(|(k, b)| (k.starts_with("de-per=") || k == "de-addbase") && b.contains(&e.position)));
                if !on_btn {
                    me.pc_act(PcAct::Close, w, cx);
                }
            }))
            // 上の端の 2px の藍（.cp-pop の border-top: 2px solid --h-input）
            .child(div().absolute().top_0().left_0().right_0().h(u(2.)).bg(hex(pal::H_INPUT)))
            .child(head);
        if let Some(f) = &v.form {
            return body.child(self.pc_form(f, cx));
        }
        let hd = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(u(8.))
            .px(u(12.))
            .pb(u(3.))
            .border_b_1()
            .border_color(hex(pal::LINE_SOFT))
            .text_size(u(11.5))
            .font_weight(FontWeight::BOLD)
            .text_color(hex(LABEL))
            .child(div().w(u(14.)).flex_none())
            .child(line("基準の数（行ごとに数える）").flex_1().min_w_0())
            .child(div().w(u(52.)).flex_none().flex().justify_end().child(line(v.ex_head.clone())))
            .child(div().w(u(58.)).flex_none().flex().justify_end().child("総計"))
            .child(div().w(u(22.)).flex_none());
        let mut list = Row::new(div().flex().flex_col().py(u(4.)));
        for it in &v.fixed {
            list = list.child(self.pc_row(it, cx), Some(probe::id("cp-pick", Some(&it.name))));
        }
        list = list.child(
            div()
                .mx(u(12.))
                .mt(u(8.))
                .mb(u(2.))
                .text_size(u(11.5))
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_color(hex(LABEL))
                .child("作った数（このダッシュボードで共通）"),
            None,
        );
        for it in &v.own {
            list = list.child(self.pc_row(it, cx), Some(probe::id("cp-pick", Some(&it.name))));
        }
        if let Some(n) = &v.note {
            list = list.child(div().mx(u(12.)).mt(u(6.)).text_size(u(12.)).text_color(hex(LABEL)).child(n.clone()), None);
        }
        let scroll = div().id("cp-list").min_h_0().overflow_y_scroll().track_scroll(&self.pc_scroll).child(list.done());
        let mut ft = Row::new(
            div().flex().flex_none().justify_between().gap(u(8.)).px(u(12.)).pt(u(8.)).border_t_1().border_color(hex(pal::LINE_SOFT)),
        );
        let none_id = probe::id("cp-pick", Some(""));
        ft = match v.none {
            Some(true) => {
                ft.child(press(small_btn("なし（割らない）"), &none_id, DeAct::Pc(PcAct::Pick(String::new())), cx), Some(none_id))
            }
            Some(false) => ft.child(small_btn("なし（割らない）").opacity(0.5), None),
            None => ft.child(div(), None),
        };
        ft = ft.child(press(small_btn("＋ 基準の数を作る…"), "cp-new", DeAct::Pc(PcAct::New), cx), Some(probe::id("cp-new", None)));
        body.child(hd).child(scroll).child(ft.done())
    }

    /// 面の 1 行（印の丸・名前と数え方・例・総計・✎）。使えない行・もう値にある行は押せない。
    fn pc_row(&mut self, it: &PopItem, cx: &mut Cx) -> AnyElement {
        let ink = |c: u32| hex(if it.had { HAVE_INK } else { c });
        let ring = if it.on {
            PV_VAL
        } else if it.had {
            HAVE_DOT
        } else {
            DOT_LINE
        };
        let dot = div()
            .w(u(14.))
            .flex_none()
            .flex()
            .justify_center()
            .child(div().size(u(10.)).rounded(u(999.)).border(u(1.5)).border_color(hex(ring)).when(it.on, |d| d.bg(hex(PV_VAL))));
        let mut name = div()
            .flex()
            .items_center()
            .gap(u(8.))
            .min_w_0()
            .font_weight(FontWeight::EXTRA_BOLD)
            .text_color(ink(pal::INK))
            .child(line(it.name.clone()));
        if it.had {
            name = name.child(
                div()
                    .flex_none()
                    .px(u(6.))
                    .rounded(u(999.))
                    .bg(hex(HAVE_BG))
                    .text_size(u(11.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(hex(LABEL))
                    .child("値にあります"),
            );
        }
        let mid = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .line_height(u(17.))
            .child(name)
            .child(line(it.how.clone()).text_size(u(12.)).line_height(u(16.)).text_color(ink(LABEL)));
        let num = |w: f32, t: &str| div().w(u(w)).flex_none().flex().justify_end().text_color(ink(NUM_INK)).child(t.to_string());
        let mut row = Row::new(
            div().flex().items_center().gap(u(8.)).px(u(12.)).py(u(3.)).when(it.on, |d| d.bg(hex(IT_ON))).when(it.off, |d| d.opacity(0.55)),
        )
        .child(dot, None)
        .child(mid, None)
        .child(num(52., &it.ex), None)
        .child(num(58., &it.tot), None);
        row = if it.edit {
            let ed = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(u(22.))
                .rounded(u(5.))
                .text_color(hex(LABEL))
                .hover(|s| s.bg(hex(0xe6ecf1)).text_color(hex(pal::INK)))
                .child("✎");
            // ✎ は押せる行の中にある: 押下を行（選ぶ）へ伝えない
            let (id, name) = (probe::id("cp-edit", Some(&it.name)), it.name.clone());
            let ed = ed.id(id.clone()).cursor_pointer().on_click(cx.listener(
                move |me: &mut Dashboard, _: &gpui::ClickEvent, w: &mut Window, cx| {
                    cx.stop_propagation();
                    me.pc_act(PcAct::Edit(name.clone()), w, cx);
                },
            ));
            row.child(ed, Some(id))
        } else {
            row.child(div().w(u(22.)).flex_none(), None)
        };
        let d = row.done();
        if it.off || it.had {
            return d.into_any_element();
        }
        let id = format!("cp-it={}", it.name);
        press(d.hover(|s| s.bg(hex(IT_HOVER))), &id, DeAct::Pc(PcAct::Pick(it.name.clone())), cx).into_any_element()
    }

    /// 作った数を作る・直す所（名前・式〈決まった数を差し込む札〉・設備ごとに足す・単位・知らせ・作る／直す）。
    fn pc_form(&mut self, f: &FormVm, cx: &mut Cx) -> Stateful<Div> {
        let fd = &self.fields.de;
        let sts = [fd.oname.clone(), fd.oexpr.clone(), fd.ounit.clone()];
        let rings = [self.fields.ring(&sts[0]), self.fields.ring(&sts[1]), self.fields.ring(&sts[2])];
        let lab = |t: &str, st: &Entity<InputState>, ring: bool| {
            div()
                .flex()
                .items_center()
                .gap(u(8.))
                .text_size(u(12.5))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(pal::H_META))
                .child(div().w(u(3. * 12.5)).flex_none().child(t.to_string()))
                .child(edit_field(st, 28., 13., ring, false).flex_1().min_w_0().font_weight(FontWeight::NORMAL))
        };
        let mut ins = Row::new(div().flex().flex_wrap().gap(u(4.)).pl(u(3. * 12.5 + 8.)));
        for (name, _, _) in BASE_FIXED {
            let id = probe::id("cp-ins", Some(name));
            ins = ins.child(press(quick_btn(name, false), &id, DeAct::Pc(PcAct::Ins(name)), cx), Some(id));
        }
        let each = div()
            .flex()
            .items_center()
            .gap(u(6.))
            .text_size(u(12.5))
            .text_color(hex(pal::H_META))
            .child(checkbox(f.each, false, false))
            .child("設備ごとに計算して足す（総計・設備グループ）");
        let form = Row::new(div().flex().flex_col().gap(u(8.)).px(u(12.)).pt(u(6.)))
            .child(lab("名前", &sts[0], rings[0]), Some(probe::id("cp-oname", None)))
            .child(lab("式", &sts[1], rings[1]), Some(probe::id("cp-oexpr", None)))
            .child(ins.done(), None)
            .child(press(each, "cp-oeach", DeAct::Pc(PcAct::Each(!f.each)), cx), Some(probe::id("cp-oeach", None)))
            .child(lab("単位", &sts[2], rings[2]), Some(probe::id("cp-ounit", None)))
            .done();
        let msg = div()
            .flex_1()
            .min_w_0()
            .text_size(u(12.))
            .text_color(hex(if f.bad { BAD_INK } else { LABEL }))
            .when(f.bad, |d| d.font_weight(FontWeight::BOLD))
            .child(f.msg.clone());
        // 知らせと作る／直すを打つ欄のすぐ下の 1 段に（作るは右の端で、知らせの長さで動かない。今の画面は面の底の帯で欄から離れる）。
        // 戻るは頭の「← 戻る」の 1 つ（今の画面は上と下に 2 つ）
        let ft = Row::new(div().flex().flex_none().items_start().gap(u(12.)).px(u(12.)).pt(u(8.)))
            .child(msg, None)
            .child(press(primary_btn(f.save.clone()), "cp-osave", DeAct::Pc(PcAct::Save), cx), Some(probe::id("cp-osave", None)))
            .done();
        div().id("cp-form").flex().flex_col().min_h_0().overflow_y_scroll().child(form).child(ft)
    }
}

/// 変わり方の丸薬（.pc-out: 前 → 後・前が分からなければ「計 後」）。
fn out_pill(o: &Out) -> Div {
    let p = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(u(5.))
        .px(u(10.))
        .py(u(2.))
        .rounded(u(999.))
        .bg(hex(pal::LL_PALE))
        .text_color(hex(pal::LL_TEAL_DARK))
        .font_weight(FontWeight::BOLD);
    match &o.before {
        Some(b) => p.child(b.clone()).child(div().font_weight(FontWeight::NORMAL).text_color(hex(LABEL)).child("→")).child(o.after.clone()),
        None => p.child(format!("計 {}", o.after)),
    }
}

/// よく使う計算の札（.pc-q: 丸薬・高さ 24・当てている札は琥珀の地）。作った数の式に名前を差し込む札も同じ形。
fn quick_btn(t: &str, on: bool) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(24.))
        .px(u(8.))
        .rounded(u(999.))
        .border_1()
        .border_color(hex(if on { PV_VAL } else { pal::LINE }))
        .bg(hex(if on { PV_VAL } else { pal::SURFACE }))
        .font_family(crate::theme::mono_font())
        .text_size(u(12.))
        .text_color(hex(if on { pal::ON_FILL } else { pal::INK }))
        .when(!on, |d| d.hover(|s| s.border_color(hex(PV_VAL)).text_color(hex(BAND_INK))))
        .child(t.to_string())
}

/// 選びの並び（.pc-dec・.pc-head: 枠・角 7）。枠で子を切らない（切ると、送る箱の外にある子の押す所の切り抜きが空になる）。
/// 角は端の子が丸める（seg_btn）。
fn seg_box() -> Div {
    div().flex().flex_none().rounded(u(7.)).border_1().border_color(hex(pal::LINE)).bg(hex(pal::SURFACE))
}

/// 選びの並びの k 番目（n 個のうち。高さ 24・12px・太くしない・選んだ札は濃い灰）。左の線は 2 つ目から・端の子は枠の内の角で丸める。
fn seg_btn(t: &str, on: bool, k: usize, n: usize) -> Div {
    const IN: f32 = 6.;
    div()
        .when(k == 0, |d| d.rounded_l(u(IN)))
        .when(k + 1 == n, |d| d.rounded_r(u(IN)))
        .flex()
        .items_center()
        .h(u(24.))
        .px(u(7.))
        .text_size(u(12.))
        .bg(hex(if on { SEG_ON } else { pal::SURFACE }))
        .text_color(hex(if on { pal::ON_FILL } else { pal::H_META }))
        .when(k > 0, |d| d.border_l_1().border_color(hex(pal::LINE)))
        .when(!on, |d| d.hover(|s| s.bg(hex(pal::SURFACE_1))))
        .child(t.to_string())
}

/// 割る数の札（.pc-per: ÷ 名前 ▾。割っていなければ破線の「基準」。面を開いている間は藍の輪）。
/// 開いている・焦点の戻った札の藍の輪（枠を藍に・淡い藍の 3px の輪）。
pub(super) fn focus_ring(b: Div) -> Div {
    b.border_color(hex(pal::H_INPUT)).shadow(vec![BoxShadow {
        color: alpha(pal::H_INPUT, 0.22),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: u(3.),
        inset: false,
    }])
}

fn per_btn(per: &str, open: bool) -> Div {
    let on = !per.is_empty();
    let mut b = div().flex().flex_none().items_center().gap(u(4.)).h(u(26.)).px(u(8.)).rounded(u(7.)).border_1().text_color(hex(BAND_INK));
    b = if on {
        b.border_color(hex(PV_VAL)).bg(hex(PER_ON_BG))
    } else {
        b.border_dashed().border_color(hex(PER_LINE)).bg(hex(pal::SURFACE))
    };
    if open {
        b = focus_ring(b);
    }
    let name = if on { per.to_string() } else { "基準".into() };
    b.child("÷")
        .child(div().font_weight(FontWeight::EXTRA_BOLD).text_color(hex(if on { BAND_INK } else { LABEL })).child(name))
        .child(div().text_size(u(10.)).child("▾"))
}

/// 面の中の小さなボタン（.cp-back・.cp-ft button: 高さ 28・白い地・枠）。
fn small_btn(t: &str) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(u(28.))
        .px(u(10.))
        .rounded(u(7.))
        .border_1()
        .border_color(hex(pal::LINE))
        .bg(hex(pal::SURFACE))
        .text_size(u(12.5))
        .text_color(hex(pal::INK))
        .hover(|s| s.border_color(hex(pal::H_INPUT)))
        .child(t.to_string())
}

/// 値の札の決める数（.de-par: p%点は p・Cpk は 下限・上限。札の上の白い小さな打つ欄）。→ 要素と名前（突き合わせの印）。
pub(super) fn par_fields(me: &Dashboard, i: usize, labels: &[&'static str]) -> Vec<(AnyElement, SharedString)> {
    let f = &me.fields.de;
    labels
        .iter()
        .map(|l| {
            let (st, key) = match *l {
                "p" => (f.mp[i].clone(), "de-mp"),
                "下限" => (f.mlsl[i].clone(), "de-mlsl"),
                _ => (f.musl[i].clone(), "de-musl"),
            };
            let ring = me.fields.ring(&st);
            let d = div()
                .flex()
                .flex_none()
                .items_center()
                .gap(u(3.))
                .text_size(u(11.5))
                .font_weight(FontWeight::BOLD)
                .text_color(hex(pal::ON_FILL))
                .child(l.to_string())
                .child(plain_field(&st, 22., 12., ring).w(u(58.)).font_weight(FontWeight::NORMAL));
            (d.into_any_element(), probe::id(key, Some(&i.to_string())))
        })
        .collect()
}
